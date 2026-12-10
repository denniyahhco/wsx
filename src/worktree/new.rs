//! `wsx new <branch>` (WTREE-01, WTREE-02, WTREE-05, CONF-06).
//!
//! Order: the repository model first (`model::resolve`), before any other
//! repository read (D-20); then the branch and its record, each read by its
//! exact name. Then sync, unless `--no-sync` was given, before every
//! refusal (D-07). A sync refusal is a warning: new goes on
//! from the workspace tip as it stands (D-07), and so is a sync error that
//! is the fetch child's own failure (`sync::fetch_failed`, D-25); every
//! other sync error stops new. When sync ran, the model is resolved again
//! for the workspace tip it left. The workspace or integration branch's
//! own name is refused, and so is a record whose branch is gone (a stale
//! record). A workspace tip with no tracked file
//! under a declared `only` path besides the built-ins is refused (WTREE-02,
//! D-09), and so is anything at the worktree's path. Every refusal comes
//! before anything is created. Then git's worktree list: a worktree holding
//! the branch (`sync::sole_holder_of`) makes the run a re-run (D-10), which
//! reports that worktree and moves the branch only by a fast-forward, only
//! when its tip is its record (without a record: when the workspace tip
//! contains it), and only in its own worktree (`existing`); a recorded
//! branch whose tip is not its record is started even when the workspace
//! branch already contains it (D-31). Otherwise the main worktree's path, then one `git worktree
//! add`: for a branch that exists, its worktree (attach); else the branch
//! and its worktree. The record, written only where none exists (D-04), at
//! the workspace tip for a created branch and at the merge base of the
//! branch and the workspace tip for an attached one, is prepared in a ref
//! transaction (`Repo::prepare_ref_transaction`) before that `git worktree
//! add` and committed after it: a record name git cannot lock fails before
//! anything is created, and a failed `git worktree add` aborts it. An
//! existing branch's record, when it has none, is written at the merge base
//! of the branch and the workspace tip. A
//! re-run's fast-forward, which only a branch with no commits since its
//! record gets (D-31), moves the record to the workspace tip, or first
//! writes it there (D-30). wsx
//! never runs `git branch`, never reads a ref through git's name
//! resolution, and gives git the start as an object id.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::exit;
use crate::git::{self, Git, ObjectId, RefUpdate, Repo, WorktreeEntry};
use crate::model::manifest::{EntryKind, covers};
use crate::model::{self, Model};
use crate::sync;

use super::{RECORD_MOVE_REASON, advance_record, is_protected, record_ref, worktree_path};

/// The reflog reason of the record's write.
const RECORD_REASON: &str = "wsx new: record the workspace commit the branch was made from";

/// What one `wsx new` run did, and what it read to decide it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The branch, as given.
    pub branch: Vec<u8>,
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The branch's worktree.
    pub worktree: Option<PathBuf>,
    /// The branch's tip after the run.
    pub tip: Option<ObjectId>,
    /// The ref recording that wsx made the branch.
    pub record_ref: Vec<u8>,
    /// The record's target after the run.
    pub record: Option<ObjectId>,
    /// What the sync run first did; `None` under `--no-sync`.
    pub sync: Option<SyncSummary>,
    /// What the run did.
    pub outcome: Outcome,
}

impl Report {
    /// Whether new refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }
}

/// What a `wsx new` run did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The branch, its worktree and its record were created.
    Created,
    /// The branch existed without a worktree; its worktree was added and
    /// its record kept or written.
    Attached,
    /// The branch already had its worktree; what new did with the branch.
    Existing(BranchState),
    /// New refused, and created nothing.
    Refused(Refusal),
}

/// What a re-run did with a branch that already had its worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BranchState {
    /// The branch's tip is the workspace tip.
    UpToDate,
    /// The branch had no commits since its record (without a record: none
    /// the workspace branch lacks) and was fast-forwarded to the workspace
    /// tip in its worktree (D-31).
    FastForwarded,
    /// The branch has commits since its record (without a record: commits
    /// the workspace branch lacks) and was left as it is; a recorded branch
    /// whose tip is not its record counts as started even when the
    /// workspace branch already contains it (D-31).
    Started,
    /// The branch had no commits since its record (without a record: none
    /// the workspace branch lacks), but the fast-forward did not run or git
    /// refused it; `reason` says why. The branch was left as it is.
    NotFastForwarded { reason: String },
}

impl BranchState {
    /// The state as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            BranchState::UpToDate => "up_to_date",
            BranchState::FastForwarded => "fast_forwarded",
            BranchState::Started => "started",
            BranchState::NotFastForwarded { .. } => "not_fast_forwarded",
        }
    }
}

/// Why new refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The workspace tip tracks no file under a declared `only` path other
    /// than the built-ins (WTREE-02, D-09).
    NoPersonalPath {
        /// The `only` paths besides the built-ins the manifest declares, in
        /// its order; empty when it declares none.
        declared: Vec<Vec<u8>>,
    },
    /// The branch is the workspace or the integration branch.
    ProtectedBranch,
    /// The branch's record exists and the branch does not (D-06).
    StaleRecord,
    /// Something already exists at the worktree's path.
    WorktreePathExists,
}

impl Refusal {
    /// The refusal's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::NoPersonalPath { .. } => "no_personal_path",
            Refusal::ProtectedBranch => "protected_branch",
            Refusal::StaleRecord => "stale_record",
            Refusal::WorktreePathExists => "worktree_path_exists",
        }
    }
}

/// The sync `wsx new` ran first, as new reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncSummary {
    /// What sync did.
    pub outcome: SyncOutcome,
    /// Sync's own human lines, its diagnostics then its verdict, for stderr.
    pub lines: Vec<String>,
}

/// What the sync `wsx new` ran first did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncOutcome {
    /// Sync merged the integration tip into the workspace branch.
    Merged,
    /// The workspace branch already held the integration tip.
    UpToDate,
    /// Sync refused with `kind` and `message`, as its own JSON writes them;
    /// new went on from the workspace tip as it stood.
    Refused { kind: &'static str, message: String },
    /// Sync's fetch failed with `kind` and `message`, as its error writes
    /// them; new went on from the workspace tip as it stood (D-25).
    Failed { kind: &'static str, message: String },
}

impl SyncSummary {
    /// The summary of `report`, the sync run's.
    fn of(report: &sync::Report) -> SyncSummary {
        let outcome = match &report.outcome {
            sync::Outcome::Merged { .. } => SyncOutcome::Merged,
            sync::Outcome::UpToDate => SyncOutcome::UpToDate,
            sync::Outcome::Refused(refusal) => SyncOutcome::Refused {
                kind: refusal.kind(),
                message: sync::report::refusal_message(report).unwrap_or_default(),
            },
        };
        let human = sync::report::human(report);
        let mut lines = human.diagnostics;
        lines.extend(human.verdict);
        SyncSummary { outcome, lines }
    }

    /// The summary of `err`, a failed sync fetch (`sync::fetch_failed`):
    /// its kind and its text, which is also its one human line, prefixed
    /// as sync prefixes its own.
    fn failed(err: &model::Error) -> SyncSummary {
        let message = err.to_string();
        SyncSummary {
            lines: vec![format!("wsx sync: {message}")],
            outcome: SyncOutcome::Failed {
                kind: exit::classify(err).kind,
                message,
            },
        }
    }
}

/// Runs `wsx new` for `branch` in `repo`, syncing first when `sync` is set,
/// before any refusal, in the order the module doc gives. A created branch's
/// record is prepared before its worktree is added and committed after, so
/// a record that cannot be written leaves nothing created. Every git child
/// runs with replace refs off (`Git::with_replace_objects_off`).
pub fn run(repo: &Repo, git: &Git, branch: &[u8], sync: bool) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let mut model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
    let record_ref = record_ref(branch);
    let branch_ref = [b"refs/heads/".as_slice(), branch].concat();
    let refs = repo.list_refs(git, &[branch_ref.clone(), record_ref.clone()])?;
    let read = |name: &[u8]| {
        refs.iter()
            .find(|record| record.name == name)
            .map(|record| record.id.clone())
    };
    let mut report = Report {
        branch: branch.to_vec(),
        workspace_branch: model.workspace_branch.clone(),
        worktree: None,
        tip: read(&branch_ref),
        record: read(&record_ref),
        record_ref,
        sync: None,
        outcome: Outcome::Created,
    };
    if sync {
        report.sync = Some(match sync::run(repo, git) {
            Ok(synced) => SyncSummary::of(&synced),
            Err(err) if sync::fetch_failed(&err) => SyncSummary::failed(&err),
            Err(err) => return Err(err),
        });
        model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
        report.workspace_branch = model.workspace_branch.clone();
    }
    if is_protected(&model, branch) {
        return Ok(refused(report, Refusal::ProtectedBranch));
    }
    if report.record.is_some() && report.tip.is_none() {
        return Ok(refused(report, Refusal::StaleRecord));
    }
    if let Some(declared) = untracked_personal_paths(repo, git, &model)? {
        return Ok(refused(report, Refusal::NoPersonalPath { declared }));
    }
    let worktrees = repo.worktree_list(git)?;
    if let Some(holder) = sync::sole_holder_of(repo, git, &worktrees, &branch_ref)? {
        return existing(repo, git, &model, report, holder, &branch_ref);
    }
    let main_root = repo.main_worktree(git)?;
    let path = worktree_path(&main_root, &model, branch);
    if exists(&path)? {
        report.worktree = Some(path);
        return Ok(refused(report, Refusal::WorktreePathExists));
    }
    if let Some(tip) = read_ref(repo, git, &branch_ref)? {
        return attach(repo, git, &model, report, &main_root, path, &tip);
    }
    let start = model.workspace_tip.clone();
    let record = repo.prepare_ref_transaction(
        git,
        &main_root,
        Some(RECORD_REASON.as_bytes()),
        &[create_record(&report.record_ref, &start)],
    )?;
    repo.worktree_add(git, &main_root, &path, branch, Some(&start))?;
    record.commit()?;
    report.worktree = Some(path);
    report.tip = Some(start.clone());
    report.record = Some(start);
    Ok(report)
}

/// Attaches `report`'s branch, at `tip` and held by no worktree, in a new
/// worktree at `path` from `main_root`. When it has no record, read before
/// the worktree is added, its record at the merge base of `tip` and the
/// workspace tip is prepared before the worktree is added and committed
/// after, so a record that cannot be written leaves no worktree.
fn attach(
    repo: &Repo,
    git: &Git,
    model: &Model,
    mut report: Report,
    main_root: &Path,
    path: PathBuf,
    tip: &ObjectId,
) -> Result<Report, model::Error> {
    let record = match report.record {
        Some(_) => None,
        None => {
            let target = record_target(repo, git, tip, &model.workspace_tip)?;
            let transaction = repo.prepare_ref_transaction(
                git,
                main_root,
                Some(RECORD_REASON.as_bytes()),
                &[create_record(&report.record_ref, &target)],
            )?;
            Some((transaction, target))
        }
    };
    repo.worktree_add(git, main_root, &path, &report.branch, None)?;
    if let Some((transaction, target)) = record {
        transaction.commit()?;
        report.record = Some(target);
    }
    report.worktree = Some(path);
    report.tip = Some(tip.clone());
    report.outcome = Outcome::Attached;
    Ok(report)
}

/// The update creating `record_ref` at `target`; it must not exist until
/// its transaction commits.
fn create_record(record_ref: &[u8], target: &ObjectId) -> RefUpdate {
    RefUpdate::Create {
        name: record_ref.to_vec(),
        new: target.clone(),
    }
}

/// The re-run of `report`'s branch, `branch_ref`, which `holder` holds: the
/// branch's tip and its fork, the record or, when it has none, the record's
/// target, the merge base of the tip and the workspace tip, both read
/// before anything moves (RESEARCH A1). Then the branch state: up to date
/// at the workspace tip; fast-forwarded in `holder` when the fork is the
/// tip read and the workspace tip contains it (D-31), never moved by
/// `update-ref`, since the holder's index would not follow; started
/// otherwise, so a recorded branch whose tip is not its record is started
/// even when the workspace branch already contains it. Without a record
/// the fork is the merge base, which is the tip whenever the workspace tip
/// contains it, so an unrecorded branch keeps the earlier rule. Last the
/// record: a fast-forwarded branch has its record moved to the workspace
/// tip, or first written there, with `RECORD_MOVE_REASON` (D-30); otherwise
/// it is written at the fork only when there was none, and a record is
/// left as it is.
fn existing(
    repo: &Repo,
    git: &Git,
    model: &Model,
    mut report: Report,
    holder: &WorktreeEntry,
    branch_ref: &[u8],
) -> Result<Report, model::Error> {
    let workspace = &model.workspace_tip;
    let tip = read_ref(repo, git, branch_ref)?.ok_or_else(|| git::Error::GitEmptyOutput {
        argv: for_each_ref_argv(branch_ref),
        expected: "the tip of the branch a worktree has checked out",
    })?;
    let recorded = report.record.is_some();
    let fork = match &report.record {
        Some(record) => record.clone(),
        None => record_target(repo, git, &tip, workspace)?,
    };
    let state = if &tip == workspace {
        BranchState::UpToDate
    } else if fork == tip && repo.is_ancestor(git, &tip, workspace)? {
        fast_forward(
            repo,
            git,
            holder,
            &report.branch,
            branch_ref,
            &tip,
            workspace,
        )?
    } else {
        BranchState::Started
    };
    if state == BranchState::FastForwarded {
        if recorded {
            advance_record(repo, git, &report.branch, &fork, workspace)?;
        } else {
            repo.update_ref_logged(git, &report.record_ref, workspace, None, RECORD_MOVE_REASON)?;
        }
        report.record = Some(workspace.clone());
    } else if !recorded {
        repo.update_ref_logged(git, &report.record_ref, &fork, None, RECORD_REASON)?;
        report.record = Some(fork);
    }
    report.tip = Some(if state == BranchState::FastForwarded {
        workspace.clone()
    } else {
        tip
    });
    report.worktree = Some(holder.path.clone());
    report.outcome = Outcome::Existing(state);
    Ok(report)
}

/// Fast-forwards `branch` (`branch_ref`), at `tip`, to `workspace` in
/// `holder` and tells what happened from the tip read again: at
/// `workspace` is `FastForwarded`; still at `tip` after a failed child is
/// `NotFastForwarded` with git's reason; anything else is
/// `Error::GitFailed`. A holder rebasing the branch is not asked: git
/// would move its detached HEAD, not the branch. Before the tip is read,
/// `holder` must still have the branch checked out after the child
/// (`sync::still_checked_out`): another branch there is
/// `Error::MergeUnverified` naming it.
fn fast_forward(
    repo: &Repo,
    git: &Git,
    holder: &WorktreeEntry,
    branch: &[u8],
    branch_ref: &[u8],
    tip: &ObjectId,
    workspace: &ObjectId,
) -> Result<BranchState, git::Error> {
    if holder.branch.as_deref() != Some(branch_ref) {
        return Ok(BranchState::NotFastForwarded {
            reason: "a rebase of it is in progress there".to_owned(),
        });
    }
    let output = repo.fast_forward_in(git, &holder.path, branch, workspace)?;
    sync::still_checked_out(repo, git, &holder.path, branch_ref)?;
    let after = read_ref(repo, git, branch_ref)?;
    if after.as_ref() == Some(workspace) {
        return Ok(BranchState::FastForwarded);
    }
    if after.as_ref() == Some(tip) && !output.status.success() {
        return Ok(BranchState::NotFastForwarded {
            reason: one_line(&output.stderr),
        });
    }
    Err(git::Error::GitFailed {
        argv: ["merge", "--ff-only", "--no-edit"]
            .into_iter()
            .map(OsString::from)
            .chain([OsString::from(workspace.to_string())])
            .collect(),
        status: output.status.code(),
        stderr: output.stderr,
    })
}

/// The record's target for an existing branch at `tip` without a record:
/// the merge base of `tip` and the workspace tip. None, histories that
/// share no commit, is `Error::GitEmptyOutput`: no workspace commit can be
/// the one the branch was made from.
fn record_target(
    repo: &Repo,
    git: &Git,
    tip: &ObjectId,
    workspace: &ObjectId,
) -> Result<ObjectId, git::Error> {
    repo.git_merge_base(git, tip, workspace)?
        .ok_or_else(|| git::Error::GitEmptyOutput {
            argv: [
                "merge-base".to_owned(),
                tip.to_string(),
                workspace.to_string(),
            ]
            .into_iter()
            .map(OsString::from)
            .collect(),
            expected: "a commit the branch shares with the workspace branch",
        })
}

/// The id `full_ref` names, read by its exact name; `None` when it does
/// not exist.
fn read_ref(repo: &Repo, git: &Git, full_ref: &[u8]) -> Result<Option<ObjectId>, git::Error> {
    Ok(repo
        .list_refs(git, &[full_ref.to_vec()])?
        .into_iter()
        .find(|record| record.name == full_ref)
        .map(|record| record.id))
}

/// The argv shape of `read_ref`'s listing, for an error naming it.
fn for_each_ref_argv(full_ref: &[u8]) -> Vec<OsString> {
    vec!["for-each-ref".into(), OsStr::from_bytes(full_ref).into()]
}

/// `stderr`'s lines, trimmed, without empty ones, joined with a space: git's
/// reason on one line.
fn one_line(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `report` refused with `refusal`.
fn refused(report: Report, refusal: Refusal) -> Report {
    Report {
        outcome: Outcome::Refused(refusal),
        ..report
    }
}

/// The declared `only` paths no built-in covers (D-09) when the workspace
/// tip tracks no file under any of them, empty when the manifest declares
/// none; `None` when it tracks one. One listing of its tree, and none when
/// the manifest declares no such path. The filter is the check's
/// (`check::carried_only_paths`).
fn untracked_personal_paths(
    repo: &Repo,
    git: &Git,
    model: &Model,
) -> Result<Option<Vec<Vec<u8>>>, git::Error> {
    let builtins = model.builtins();
    let personal: Vec<&[u8]> = model
        .manifest
        .entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Only)
        .map(|entry| entry.path.as_slice())
        .filter(|path| !builtins.iter().any(|builtin| covers(builtin, path)))
        .collect();
    if !personal.is_empty()
        && repo
            .list_tree(git, &model.workspace_tip)?
            .iter()
            .any(|entry| personal.iter().any(|path| covers(path, &entry.path)))
    {
        return Ok(None);
    }
    Ok(Some(personal.into_iter().map(<[u8]>::to_vec).collect()))
}

/// Whether anything, a dangling symlink included, is at `path`.
fn exists(path: &Path) -> Result<bool, git::Error> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
        Err(source) => Err(git::Error::Io {
            what: format!("read {}", path.display()),
            source,
        }),
    }
}
