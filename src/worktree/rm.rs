//! `wsx rm <branch>` (WTREE-04, WTREE-05): removes a branch wsx made, with
//! its worktree and its record, once its work is safe: merged into the
//! workspace branch and every non-personal change of its own on the local
//! integration ref (D-14, D-15, D-16 as amended by D-22).
//!
//! Order: the repository model first (`model::resolve`, D-20); the
//! workspace and integration branches are refused as protected. The
//! branch, read only as `refs/heads/<branch>`, and its record
//! `refs/wsx/new/<branch>`, each by exact name: a record without its
//! branch is stale and deleted (D-06), neither is no such branch, and a
//! branch without a record is refused as unrecorded (D-14). Then the
//! worktrees holding the branch, from git's worktree list: one whose
//! directory is gone, or that git marks prunable, is stale and refused as
//! sync refuses it (`sync::refuse_stale_holders`); the main
//! worktree or more than one is refused as checked out elsewhere, a locked
//! one as locked, and one holding work as dirty: tracked changes, an
//! operation in progress or untracked files (D-29). A branch tip the
//! workspace tip does not contain is refused as not merged. Then the
//! landed check (`landed::check`) on the model, the branch tip and the
//! record's target, reading only local refs: nothing is fetched, so a
//! stale integration ref can only refuse (D-15). Then the ignored entries
//! of the branch's worktree are counted (D-23), the worktree is removed
//! with `git worktree remove` run in the main worktree, and the branch and
//! the record are deleted together. All three happen inside one prepared
//! ref transaction (`Repo::prepare_ref_transaction`), run in the main
//! worktree since the current directory may be the worktree just removed:
//! taken after the checks, it holds the integration ref and the workspace
//! ref locked at the values the checks read, and the branch and the record
//! locked at theirs, from before the worktree removal until the branch and
//! record deletes commit after it. Under it the worktree list is re-read,
//! and a worktree no longer holding the branch fails with
//! `Error::WorktreeChanged` before anything is removed. A ref moved before
//! the transaction fails its prepare, and any failure before the commit
//! aborts it, so nothing is removed and no ref changes.
//!
//! `--force` overrides the unrecorded, dirty, not merged and not landed
//! refusals only, never protected, checked out elsewhere or locked, and
//! reports what it discards (D-17): the dirty and not-landed paths, and the
//! commits not on the workspace branch, else the own commits not landed.
//! The worktree is removed with `git worktree remove --force` only then,
//! and only when it was dirty. Without a record the landed check takes the
//! integration fork, and only the branch is deleted.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::git::{self, Git, ObjectId, PendingOperation, RefUpdate, Repo, WorktreeEntry};
use crate::model;
use crate::sync;

use super::landed::{self, Landed, Verdict};
use super::{is_protected, record_ref};

/// What one `wsx rm` run did, and what it read to decide it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The branch, as given.
    pub branch: Vec<u8>,
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The full ref the integration branch was read from, such as
    /// `refs/remotes/origin/develop`.
    pub integration: Vec<u8>,
    /// The worktree holding the branch, once found; `None` when none does.
    /// In a `CheckedOutElsewhere` refusal, the first holder in git's
    /// listing order: the main worktree when it holds the branch.
    pub worktree: Option<PathBuf>,
    /// The branch's tip, as read before anything was removed.
    pub branch_tip: Option<ObjectId>,
    /// The branch's record ref, `refs/wsx/new/<branch>`.
    pub record_ref: Vec<u8>,
    /// The record's target before the run; `None` without a record.
    pub record: Option<ObjectId>,
    /// Whether `--force` was given.
    pub force: bool,
    /// How the landed check found the branch's own changes, once it ran
    /// and found them landed.
    pub(crate) landed: Option<Landed>,
    /// What `--force` discarded; empty unless it discarded something.
    pub discarded: Discarded,
    /// The ignored entries the removed worktree held, in git's order;
    /// `None` when no worktree was removed.
    pub ignored_removed: Option<Vec<Vec<u8>>>,
    /// What the run did.
    pub outcome: Outcome,
}

impl Report {
    /// Whether rm refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }
}

/// What `wsx rm --force` discarded (D-17).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Discarded {
    /// The dirty paths and, when not landed, the branch's own paths not on
    /// the integration ref: raw bytes, sorted by bytes, without duplicates.
    pub paths: Vec<Vec<u8>>,
    /// The commits not on the workspace branch, else, when not landed, the
    /// branch's own commits not on the integration ref; newest first.
    pub commits: Vec<ObjectId>,
    /// One line per commit of `commits`, in their order: the abbreviated id
    /// and the subject, as raw bytes.
    pub commit_lines: Vec<Vec<u8>>,
}

/// What a `wsx rm` run did to the branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The branch, its worktree when it had one, and its record are gone.
    Removed,
    /// No branch of the name existed, and its stale record is gone (D-06).
    RecordRemoved,
    /// rm refused, and removed nothing.
    Refused(Refusal),
}

impl Outcome {
    /// The outcome as the JSON output writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Removed => "removed",
            Outcome::RecordRemoved => "record_removed",
            Outcome::Refused(_) => "refused",
        }
    }
}

/// Why rm refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Neither the branch nor its record exists.
    NoSuchBranch,
    /// The branch is the workspace or the integration branch; never
    /// overridden.
    ProtectedBranch,
    /// The branch has no `refs/wsx/new/` record: wsx did not make it.
    Unrecorded,
    /// The main worktree holds the branch, or more than one worktree does
    /// (`worktrees`, in git's order); never overridden.
    CheckedOutElsewhere { worktrees: Vec<PathBuf> },
    /// The branch's worktree is locked; never overridden, since removing it
    /// takes `git worktree remove -f -f`, which wsx never runs.
    LockedWorktree,
    /// The branch's worktree holds work: the raw `paths` with tracked
    /// changes or untracked, in byte order, and the `operation` in
    /// progress there, when one is (D-29).
    DirtyWorktree {
        paths: Vec<Vec<u8>>,
        operation: Option<PendingOperation>,
    },
    /// The workspace tip does not contain the branch's tip.
    NotMerged,
    /// Some of the branch's own non-personal changes are not on the local
    /// integration ref: the raw `paths` whose content differs there.
    NotLanded { paths: Vec<Vec<u8>> },
}

impl Refusal {
    /// The refusal's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::NoSuchBranch => "no_such_branch",
            Refusal::ProtectedBranch => "protected_branch",
            Refusal::Unrecorded => "unrecorded",
            Refusal::CheckedOutElsewhere { .. } => "checked_out_elsewhere",
            Refusal::LockedWorktree => "locked_worktree",
            Refusal::DirtyWorktree { .. } => "dirty_worktree",
            Refusal::NotMerged => "not_merged",
            Refusal::NotLanded { .. } => "not_landed",
        }
    }
}

/// Runs `wsx rm` for `branch` in `repo`, in the order the module doc
/// gives; `force` is reported. A failure after the ref transaction is
/// prepared and before it commits leaves every ref as it was. Every git
/// child runs with replace refs off
/// (`Git::with_replace_objects_off`).
pub fn run(repo: &Repo, git: &Git, branch: &[u8], force: bool) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
    let record_name = record_ref(branch);
    let mut report = Report {
        branch: branch.to_vec(),
        workspace_branch: model.workspace_branch.clone(),
        integration: model.integration.full_ref.clone(),
        worktree: None,
        branch_tip: None,
        record_ref: record_name.clone(),
        record: None,
        force,
        landed: None,
        discarded: Discarded::default(),
        ignored_removed: None,
        outcome: Outcome::Refused(Refusal::ProtectedBranch),
    };
    if is_protected(&model, branch) {
        return Ok(report);
    }
    let branch_ref = sync::branch_ref(branch);
    let tip = sync::read_ref(repo, git, &branch_ref)?;
    let record = sync::read_ref(repo, git, &record_name)?;
    report.branch_tip.clone_from(&tip);
    report.record.clone_from(&record);
    let Some(tip) = tip else {
        report.outcome = match record {
            Some(record) => {
                repo.delete_ref(git, &record_name, &record)?;
                Outcome::RecordRemoved
            }
            None => Outcome::Refused(Refusal::NoSuchBranch),
        };
        return Ok(report);
    };
    if record.is_none() && !force {
        report.outcome = Outcome::Refused(Refusal::Unrecorded);
        return Ok(report);
    }
    let worktrees = repo.worktree_list(git)?;
    let holders = holders(repo, git, &worktrees, &branch_ref)?;
    if let Some(refusal) = holder_refusal(&worktrees, &holders) {
        report.worktree = holders.first().map(|entry| entry.path.clone());
        report.outcome = Outcome::Refused(refusal);
        return Ok(report);
    }
    let holder = holders.first().copied();
    report.worktree = holder.map(|entry| entry.path.clone());
    let mut paths = BTreeSet::new();
    let mut dirty = false;
    if let Some(holder) = holder {
        if holder.locked {
            report.outcome = Outcome::Refused(Refusal::LockedWorktree);
            return Ok(report);
        }
        if let Some(held) = dirt(repo, git, &holder.path)? {
            if !force {
                report.outcome = Outcome::Refused(Refusal::DirtyWorktree {
                    paths: held.paths,
                    operation: held.operation,
                });
                return Ok(report);
            }
            paths.extend(held.paths);
            dirty = true;
        }
    }
    let mut commits = Vec::new();
    if !repo.is_ancestor(git, &tip, &model.workspace_tip)? {
        if !force {
            report.outcome = Outcome::Refused(Refusal::NotMerged);
            return Ok(report);
        }
        commits = repo.commits_not_on(git, &tip, std::slice::from_ref(&model.workspace_tip))?;
    }
    match landed::check(repo, git, &model, &tip, record.as_ref())? {
        Verdict::Landed(landed) => report.landed = Some(landed),
        Verdict::NotLanded {
            paths: unlanded,
            commits: own,
        } => {
            if !force {
                report.outcome = Outcome::Refused(Refusal::NotLanded { paths: unlanded });
                return Ok(report);
            }
            paths.extend(unlanded);
            if commits.is_empty() {
                commits = own;
            }
        }
    }
    report.discarded = Discarded {
        paths: paths.into_iter().collect(),
        commit_lines: repo.commit_lines(git, &commits)?,
        commits,
    };
    let main = worktrees
        .first()
        .map_or(repo.common_dir(), |entry| entry.path.as_path());
    let mut updates = vec![
        RefUpdate::Verify {
            name: model.integration.full_ref.clone(),
            old: model.integration.tip.clone(),
        },
        RefUpdate::Verify {
            name: sync::branch_ref(&model.workspace_branch),
            old: model.workspace_tip.clone(),
        },
        RefUpdate::Delete {
            name: branch_ref.clone(),
            old: tip.clone(),
        },
    ];
    if let Some(record) = &record {
        updates.push(RefUpdate::Delete {
            name: record_name.clone(),
            old: record.clone(),
        });
    }
    let transaction = repo.prepare_ref_transaction(git, main, None, &updates)?;
    if let Some(worktree) = &report.worktree {
        let ignored = repo.ignored_entries(git, worktree)?;
        require_still_held(repo, git, worktree, &branch_ref)?;
        repo.worktree_remove(git, main, worktree, force && dirty)?;
        report.ignored_removed = Some(ignored);
    }
    transaction.commit()?;
    report.outcome = Outcome::Removed;
    Ok(report)
}

/// The entries of `worktrees` holding the branch `full_ref`: on it, or
/// detached while a rebase rewrites it (`sync::is_rebasing`). A holder
/// whose directory is gone or that git marks prunable is
/// `Error::StaleWorktree`, as sync refuses it (`sync::refuse_stale_holders`).
fn holders<'a>(
    repo: &Repo,
    git: &Git,
    worktrees: &'a [WorktreeEntry],
    full_ref: &[u8],
) -> Result<Vec<&'a WorktreeEntry>, git::Error> {
    let mut holders = Vec::new();
    for entry in worktrees {
        if entry.branch.as_deref() == Some(full_ref)
            || sync::is_rebasing(repo, git, entry, full_ref)?
        {
            holders.push(entry);
        }
    }
    sync::refuse_stale_holders(repo, &holders)?;
    Ok(holders)
}

/// `Error::WorktreeChanged` unless git's worktree list, re-read while the
/// ref transaction holds its locks, still has an entry at `worktree` holding
/// `branch_ref` as `holders` counts it: on it, or detached while a rebase
/// rewrites it. A worktree switched to another branch since rm's checks is
/// left in place, and the transaction aborts with nothing changed.
fn require_still_held(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
    branch_ref: &[u8],
) -> Result<(), git::Error> {
    for entry in repo.worktree_list(git)? {
        if entry.path == worktree
            && (entry.branch.as_deref() == Some(branch_ref)
                || sync::is_rebasing(repo, git, &entry, branch_ref)?)
        {
            return Ok(());
        }
    }
    Err(git::Error::WorktreeChanged {
        worktree: worktree.to_path_buf(),
        branch: branch_ref.to_vec(),
    })
}

/// `CheckedOutElsewhere` when the main worktree (the first of
/// `worktrees`) is among `holders`, or more than one worktree holds the
/// branch (RESEARCH Pitfall 3).
fn holder_refusal(worktrees: &[WorktreeEntry], holders: &[&WorktreeEntry]) -> Option<Refusal> {
    let main = worktrees.first().map(|entry| &entry.path);
    let in_main = holders.iter().any(|holder| Some(&holder.path) == main);
    (in_main || holders.len() > 1).then(|| Refusal::CheckedOutElsewhere {
        worktrees: holders.iter().map(|holder| holder.path.clone()).collect(),
    })
}

/// The work a dirty worktree holds (D-29).
struct Dirt {
    /// Its tracked changes, untracked files, tracked files marked
    /// assume-unchanged or skip-worktree (whose edits git status hides) and
    /// submodule directories holding anything, sorted by bytes without
    /// duplicates.
    paths: Vec<Vec<u8>>,
    /// The operation in progress there, when one is.
    operation: Option<PendingOperation>,
}

/// The work `worktree` holds that rm would delete, when it holds any:
/// `Repo::flagged_paths` counts every flagged file on disk, edited or not,
/// and `Repo::filled_gitlinks` every submodule directory that is not empty.
fn dirt(repo: &Repo, git: &Git, worktree: &Path) -> Result<Option<Dirt>, git::Error> {
    let operation = repo.pending_operation(git, worktree)?;
    let paths: BTreeSet<Vec<u8>> = repo
        .tracked_changes(git, worktree)?
        .into_iter()
        .chain(repo.untracked_paths(git, worktree)?)
        .chain(repo.flagged_paths(git, worktree)?)
        .chain(repo.filled_gitlinks(git, worktree)?)
        .collect();
    Ok((operation.is_some() || !paths.is_empty()).then(|| Dirt {
        paths: paths.into_iter().collect(),
        operation,
    }))
}
