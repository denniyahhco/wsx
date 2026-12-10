//! `wsx update <branch>` (WTREE-03): brings a started branch up to date by
//! merging the workspace branch into it, in the branch's own worktree,
//! through sync's merge step (D-11).
//!
//! Order: the repository model first (`model::resolve`, D-20); the
//! workspace or the integration branch's own name is refused; then the
//! branch, read only as `refs/heads/<branch>` (absent, a same-named tag
//! included, is refused); then git's worktree list and
//! the checks of the worktree holding the branch (`sync::holder_checks`):
//! none is refused naming `wsx new <branch>`, an operation in progress or
//! uncommitted changes to tracked files there are refused as dirty before
//! anything moves, and a stale or twice-checked-out branch is sync's error.
//! A branch that already contains the workspace tip is up to date. A branch
//! the workspace tip contains is fast-forwarded there with `git merge
//! --ff-only` (D-29) only when it has no commits since its record, its tip
//! equal to the record read before the fast-forward, or, without a record,
//! always (D-31); the fast-forward moves that record to the workspace tip
//! (D-30), and update never writes a record it did not read. A recorded
//! branch whose tip is not its record is a started branch even when the
//! workspace branch already contains it (after `wsx land`), and gets the
//! merge below. Otherwise the merge of the workspace tip with the fixed message `chore: sync
//! <workspace-branch> into <branch>` (D-19), whose conflict, or a commit a
//! hook or a signer stopped, is left in git's state in the branch's
//! worktree, wherever wsx runs from: wsx resolves nothing.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::git::{self, Git, ObjectId, Repo};
use crate::model;
use crate::sync::{self, ConflictPolicy, MergeStep};

use super::{advance_record, is_protected, record_ref};

/// What one `wsx update` run did, and what it read to decide it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The branch, as given.
    pub branch: Vec<u8>,
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The worktree holding the branch, once found.
    pub worktree: Option<PathBuf>,
    /// The branch's tip before the run; `None` when there is no such branch
    /// or the name was refused as protected before it was read.
    pub previous_tip: Option<ObjectId>,
    /// The workspace tip the run merges.
    pub workspace_tip: ObjectId,
    /// The branch's tip after the run; `None` as for `previous_tip`.
    pub tip: Option<ObjectId>,
    /// What the run did.
    pub outcome: Outcome,
}

impl Report {
    /// Whether update refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }

    /// The merge commit the run made, when it made one.
    pub fn merge_commit(&self) -> Option<&ObjectId> {
        match &self.outcome {
            Outcome::Merged { commit } => Some(commit),
            _ => None,
        }
    }
}

/// What a `wsx update` run did to the branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The workspace tip was merged; `commit` is the branch's new tip.
    Merged { commit: ObjectId },
    /// The branch had no commits since its record (without a record: none
    /// the workspace branch lacks) and was fast-forwarded to the workspace
    /// tip (D-31).
    FastForwarded,
    /// The branch already contains the workspace tip.
    UpToDate,
    /// Update refused, and merged nothing.
    Refused(Refusal),
}

impl Outcome {
    /// The outcome as the JSON output writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Merged { .. } => "merged",
            Outcome::FastForwarded => "fast_forwarded",
            Outcome::UpToDate => "up_to_date",
            Outcome::Refused(_) => "refused",
        }
    }
}

/// Why update refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No branch of that name exists (`refs/heads/<branch>`).
    NoSuchBranch,
    /// The branch is the workspace or the integration branch.
    ProtectedBranch,
    /// No worktree has the branch checked out.
    NotCheckedOut,
    /// The branch's worktree has uncommitted changes to tracked files, the
    /// raw `paths` git lists.
    DirtyWorktree { paths: Vec<Vec<u8>> },
    /// The branch's worktree is in the middle of `operation`, refused as
    /// dirty.
    OperationInProgress { operation: git::PendingOperation },
    /// The merge conflicts on `paths`; it is left in git's state in the
    /// branch's worktree (`aborted` is false).
    MergeConflict { paths: Vec<Vec<u8>>, aborted: bool },
    /// The merge stopped before its commit with nothing unmerged (a hook or
    /// a failing signer); left in git's state there. `stderr` is git's.
    MergeNotCommitted { aborted: bool, stderr: Vec<u8> },
    /// git refused the merge before changing anything, because it would
    /// overwrite the untracked `paths`; `stderr` is git's.
    UntrackedWouldBeOverwritten {
        paths: Vec<Vec<u8>>,
        stderr: Vec<u8>,
    },
}

impl Refusal {
    /// The refusal's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::NoSuchBranch => "no_such_branch",
            Refusal::ProtectedBranch => "protected_branch",
            Refusal::NotCheckedOut => "not_checked_out",
            Refusal::DirtyWorktree { .. } | Refusal::OperationInProgress { .. } => "dirty_worktree",
            Refusal::MergeConflict { .. } => "merge_conflict",
            Refusal::MergeNotCommitted { .. } => "merge_not_committed",
            Refusal::UntrackedWouldBeOverwritten { .. } => "untracked_would_be_overwritten",
        }
    }

    /// Update's refusal for `refusal`, one `sync::holder_checks` returned:
    /// it refuses only these three.
    fn of_holder(refusal: sync::Refusal) -> Refusal {
        match refusal {
            sync::Refusal::NotCheckedOut => Refusal::NotCheckedOut,
            sync::Refusal::DirtyWorktree { paths } => Refusal::DirtyWorktree { paths },
            sync::Refusal::OperationInProgress { operation } => {
                Refusal::OperationInProgress { operation }
            }
            other => unreachable!("holder_checks refused with {}", other.kind()),
        }
    }
}

/// Runs `wsx update` for `branch` in `repo`, in the order the module doc
/// gives. Every git child runs with replace refs off
/// (`Git::with_replace_objects_off`).
pub fn run(repo: &Repo, git: &Git, branch: &[u8]) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
    let mut report = Report {
        branch: branch.to_vec(),
        workspace_branch: model.workspace_branch.clone(),
        worktree: None,
        previous_tip: None,
        workspace_tip: model.workspace_tip.clone(),
        tip: None,
        outcome: Outcome::Refused(Refusal::ProtectedBranch),
    };
    if is_protected(&model, branch) {
        return Ok(report);
    }
    let branch_ref = sync::branch_ref(branch);
    let Some(previous_tip) = sync::read_ref(repo, git, &branch_ref)? else {
        report.outcome = Outcome::Refused(Refusal::NoSuchBranch);
        return Ok(report);
    };
    report.previous_tip = Some(previous_tip.clone());
    report.tip = Some(previous_tip.clone());
    let worktrees = repo.worktree_list(git)?;
    let holder = match sync::holder_checks(repo, git, &worktrees, &branch_ref)? {
        Ok(holder) => holder,
        Err(refused) => {
            report.worktree = refused.worktree;
            report.outcome = Outcome::Refused(Refusal::of_holder(refused.refusal));
            return Ok(report);
        }
    };
    report.worktree = Some(holder.clone());
    let workspace = &model.workspace_tip;
    if repo.is_ancestor(git, workspace, &previous_tip)? {
        report.outcome = Outcome::UpToDate;
        return Ok(report);
    }
    let record = sync::read_ref(repo, git, &record_ref(branch))?;
    let no_own_commits = record.as_ref().is_none_or(|record| record == &previous_tip);
    if no_own_commits && repo.is_ancestor(git, &previous_tip, workspace)? {
        fast_forward(repo, git, &holder, branch, &branch_ref, workspace)?;
        if let Some(record) = record {
            advance_record(repo, git, branch, &record, workspace)?;
        }
        report.tip = Some(workspace.clone());
        report.outcome = Outcome::FastForwarded;
        return Ok(report);
    }
    let message = sync::merge_message(&model.workspace_branch, branch);
    let step = sync::merge(
        repo,
        git,
        &holder,
        branch,
        &message,
        &model.workspace_tip,
        &previous_tip,
        ConflictPolicy::LeaveInPlace,
    )?;
    report.outcome = match step {
        MergeStep::Merged { commit } => {
            report.tip = Some(commit.clone());
            Outcome::Merged { commit }
        }
        MergeStep::Conflict { paths, aborted } => {
            Outcome::Refused(Refusal::MergeConflict { paths, aborted })
        }
        MergeStep::NotCommitted { aborted, stderr } => {
            Outcome::Refused(Refusal::MergeNotCommitted { aborted, stderr })
        }
        MergeStep::UntrackedInTheWay { paths, stderr } => {
            Outcome::Refused(Refusal::UntrackedWouldBeOverwritten { paths, stderr })
        }
        MergeStep::OperationInProgress { operation } => {
            Outcome::Refused(Refusal::OperationInProgress { operation })
        }
        MergeStep::NotCheckedOut => Outcome::Refused(Refusal::NotCheckedOut),
    };
    Ok(report)
}

/// Fast-forwards `branch` (`branch_ref`) to `workspace` in `holder`, its
/// worktree, with `git merge --ff-only` (D-29), and proves it from the tip
/// read again: anything but `workspace` is `Error::GitFailed` with git's
/// exit and stderr. First, `holder` must still have the branch checked out
/// after the child (`sync::still_checked_out`): another branch there is
/// `Error::MergeUnverified` naming it.
fn fast_forward(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    branch: &[u8],
    branch_ref: &[u8],
    workspace: &ObjectId,
) -> Result<(), git::Error> {
    let output = repo.fast_forward_in(git, holder, branch, workspace)?;
    sync::still_checked_out(repo, git, holder, branch_ref)?;
    if sync::read_ref(repo, git, branch_ref)?.as_ref() == Some(workspace) {
        return Ok(());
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
