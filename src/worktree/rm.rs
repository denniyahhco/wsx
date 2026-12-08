//! `wsx rm <branch>` (WTREE-04, WTREE-05): removes a branch wsx made, with
//! its worktree and its record, once its work is safe: merged into the
//! workspace branch and every non-personal change of its own on the local
//! integration ref (D-14, D-15, D-16 as amended by D-22).
//!
//! Order: the repository model first (`model::resolve`, D-20); the branch,
//! read only as `refs/heads/<branch>`, and its record
//! `refs/wsx/new/<branch>`, each by exact name; a branch without a record
//! is refused as unrecorded (D-14). Then the worktree holding the branch,
//! from git's worktree list. A branch tip the workspace tip does not
//! contain is refused as not merged. Then the landed check
//! (`landed::check`) on the model, the branch tip and the record's target,
//! reading only local refs: nothing is fetched, so a stale integration ref
//! can only refuse (D-15). Then the ignored entries of the branch's
//! worktree are counted (D-23), the worktree is removed with `git worktree
//! remove` run in the main worktree, and the branch and then the record
//! are deleted, each only while it still names the commit read
//! (`Repo::delete_ref`): a ref moved since is left alone and its refusal
//! is git's error.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use crate::git::{self, Git, ObjectId, Repo};
use crate::model;
use crate::sync;

use super::landed::{self, Landed, Verdict};
use super::record_ref;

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
    /// How many ignored entries the removed worktree held; `None` when no
    /// worktree was removed.
    pub ignored_removed: Option<usize>,
    /// What the run did.
    pub outcome: Outcome,
}

impl Report {
    /// Whether rm refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }
}

/// What a `wsx rm` run did to the branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The branch, its worktree when it had one, and its record are gone.
    Removed,
    /// rm refused, and removed nothing.
    Refused(Refusal),
}

impl Outcome {
    /// The outcome as the JSON output writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Removed => "removed",
            Outcome::Refused(_) => "refused",
        }
    }
}

/// Why rm refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The branch has no `refs/wsx/new/` record: wsx did not make it.
    Unrecorded,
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
            Refusal::Unrecorded => "unrecorded",
            Refusal::NotMerged => "not_merged",
            Refusal::NotLanded { .. } => "not_landed",
        }
    }
}

/// Runs `wsx rm` for `branch` in `repo`, in the order the module doc
/// gives; `force` is reported. Every git child runs with replace refs off
/// (`Git::with_replace_objects_off`).
pub fn run(repo: &Repo, git: &Git, branch: &[u8], force: bool) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
    let branch_ref = sync::branch_ref(branch);
    let tip = required_ref(repo, git, &branch_ref)?;
    let record_name = record_ref(branch);
    let record = sync::read_ref(repo, git, &record_name)?;
    let mut report = Report {
        branch: branch.to_vec(),
        workspace_branch: model.workspace_branch.clone(),
        integration: model.integration.full_ref.clone(),
        worktree: None,
        branch_tip: Some(tip.clone()),
        record_ref: record_name.clone(),
        record: record.clone(),
        force,
        landed: None,
        ignored_removed: None,
        outcome: Outcome::Refused(Refusal::Unrecorded),
    };
    let Some(record) = record else {
        return Ok(report);
    };
    let worktrees = repo.worktree_list(git)?;
    let main = worktrees.first().map(|entry| entry.path.clone());
    report.worktree = worktrees
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(branch_ref.as_slice()))
        .map(|entry| entry.path.clone());
    if !repo.is_ancestor(git, &tip, &model.workspace_tip)? {
        report.outcome = Outcome::Refused(Refusal::NotMerged);
        return Ok(report);
    }
    match landed::check(repo, git, &model, &tip, Some(&record))? {
        Verdict::Landed(landed) => report.landed = Some(landed),
        Verdict::NotLanded { paths } => {
            report.outcome = Outcome::Refused(Refusal::NotLanded { paths });
            return Ok(report);
        }
    }
    if let Some(worktree) = &report.worktree {
        let ignored = repo.ignored_entries(git, worktree)?;
        let cwd = main.as_deref().unwrap_or(worktree);
        repo.worktree_remove(git, cwd, worktree)?;
        report.ignored_removed = Some(ignored.len());
    }
    repo.delete_ref(git, &branch_ref, &tip)?;
    repo.delete_ref(git, &record_name, &record)?;
    report.outcome = Outcome::Removed;
    Ok(report)
}

/// The id the ref named exactly `name` holds. None is the error `git
/// show-ref --verify <name>` gives for it.
fn required_ref(repo: &Repo, git: &Git, name: &[u8]) -> Result<ObjectId, git::Error> {
    if let Some(id) = sync::read_ref(repo, git, name)? {
        return Ok(id);
    }
    let argv: Vec<OsString> = vec![
        "show-ref".into(),
        "--verify".into(),
        OsStr::from_bytes(name).into(),
    ];
    let cwd = repo.worktree().unwrap_or(repo.git_dir());
    git.run(cwd, &argv)?;
    Err(git::Error::GitBadOutput {
        argv,
        problem: "the ref exists, though reading it a moment earlier found none".to_owned(),
    })
}
