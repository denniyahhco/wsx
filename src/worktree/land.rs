//! `wsx land <branch>` (WTREE-06): merges a finished branch back into the
//! workspace branch, in the worktree holding the workspace branch, through
//! sync's merge step, once the branch is proven to come from the workspace
//! branch (D-12, D-13).
//!
//! Order: the repository model first (`model::resolve`, D-20); the
//! workspace or the integration branch's own name is refused; then the
//! branch, read only as `refs/heads/<branch>` (absent, a same-named tag
//! included, is refused); then git's worktree list and
//! the checks of the worktree holding the workspace branch
//! (`sync::holder_checks`): none is refused, an operation in progress or
//! uncommitted changes to tracked files there are refused as dirty before
//! anything moves, and a stale or twice-checked-out branch is sync's error.
//! Then the origin proof, by ancestry only: some merge base of the branch
//! and the workspace tip (`git merge-base --all`) must not be reachable
//! from the integration tip; no such base, or none at all, is refused as
//! not from the workspace. A branch tip the workspace tip already contains
//! is up to date. Otherwise the `--no-ff` merge of the branch tip
//! with the fixed message `chore: land <branch> into <workspace-branch>`
//! (D-19), whose conflict, or a commit a hook or a signer stopped, is left
//! in git's state when wsx runs in the workspace worktree and aborted and
//! proven aborted when it runs elsewhere, as sync does (07.1).

use std::path::PathBuf;

use crate::git::{self, Git, ObjectId, Repo};
use crate::model;
use crate::sync::{self, ConflictPolicy, MergeStep};

use super::is_protected;

/// What one `wsx land` run did, and what it read to decide it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The branch, as given.
    pub branch: Vec<u8>,
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The full ref the integration branch was read from, such as
    /// `refs/remotes/origin/develop`.
    pub integration: Vec<u8>,
    /// The worktree holding the workspace branch, once found.
    pub worktree: Option<PathBuf>,
    /// The branch's tip; `None` when there is no such branch or the name
    /// was refused as protected before it was read.
    pub branch_tip: Option<ObjectId>,
    /// The workspace tip before the run.
    pub previous_tip: ObjectId,
    /// The workspace tip after the run.
    pub tip: ObjectId,
    /// What the run did.
    pub outcome: Outcome,
}

impl Report {
    /// Whether land refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }

    /// The merge commit the run made, when it made one.
    pub fn merge_commit(&self) -> Option<&ObjectId> {
        match &self.outcome {
            Outcome::Merged { commit } => Some(commit),
            Outcome::UpToDate | Outcome::Refused(_) => None,
        }
    }
}

/// What a `wsx land` run did to the workspace branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The branch was merged; `commit` is the workspace branch's new tip.
    Merged { commit: ObjectId },
    /// The workspace branch already contains the branch's tip.
    UpToDate,
    /// Land refused, and merged nothing.
    Refused(Refusal),
}

impl Outcome {
    /// The outcome as the JSON output writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Merged { .. } => "merged",
            Outcome::UpToDate => "up_to_date",
            Outcome::Refused(_) => "refused",
        }
    }
}

/// Why land refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No branch of that name exists (`refs/heads/<branch>`).
    NoSuchBranch,
    /// The branch is the workspace or the integration branch.
    ProtectedBranch,
    /// Every merge base of the branch and the workspace tip is on the
    /// integration branch, or there is none: nothing proves the branch was
    /// made from the workspace branch.
    NotFromWorkspace,
    /// No worktree has the workspace branch checked out.
    NotCheckedOut,
    /// The workspace worktree has uncommitted changes to tracked files, the
    /// raw `paths` git lists.
    DirtyWorktree { paths: Vec<Vec<u8>> },
    /// The workspace worktree is in the middle of `operation`, refused as
    /// dirty.
    OperationInProgress { operation: git::PendingOperation },
    /// The merge conflicts on `paths`; left in git's state when `aborted`
    /// is false, aborted in the workspace worktree when it is true.
    MergeConflict { paths: Vec<Vec<u8>>, aborted: bool },
    /// The merge stopped before its commit with nothing unmerged (a hook or
    /// a failing signer); left or aborted as a conflict is. `stderr` is
    /// git's.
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
            Refusal::NotFromWorkspace => "not_from_workspace",
            Refusal::NotCheckedOut => "not_checked_out",
            Refusal::DirtyWorktree { .. } | Refusal::OperationInProgress { .. } => "dirty_worktree",
            Refusal::MergeConflict { .. } => "merge_conflict",
            Refusal::MergeNotCommitted { .. } => "merge_not_committed",
            Refusal::UntrackedWouldBeOverwritten { .. } => "untracked_would_be_overwritten",
        }
    }

    /// Land's refusal for `refusal`, one `sync::holder_checks` returned: it
    /// refuses only these three.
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

    /// Land's refusal for the merge step's `step`, one that merged nothing.
    fn of_step(step: MergeStep) -> Refusal {
        match step {
            MergeStep::Conflict { paths, aborted } => Refusal::MergeConflict { paths, aborted },
            MergeStep::NotCommitted { aborted, stderr } => {
                Refusal::MergeNotCommitted { aborted, stderr }
            }
            MergeStep::UntrackedInTheWay { paths, stderr } => {
                Refusal::UntrackedWouldBeOverwritten { paths, stderr }
            }
            MergeStep::OperationInProgress { operation } => {
                Refusal::OperationInProgress { operation }
            }
            MergeStep::NotCheckedOut => Refusal::NotCheckedOut,
            MergeStep::Merged { .. } => unreachable!("a merge that committed is no refusal"),
        }
    }
}

/// The message of land's merge (D-19): `chore: land <branch> into
/// <workspace-branch>`, the bare names byte for byte.
pub fn merge_message(branch: &[u8], workspace_branch: &[u8]) -> Vec<u8> {
    [
        b"chore: land ".as_slice(),
        branch,
        b" into ",
        workspace_branch,
    ]
    .concat()
}

/// Runs `wsx land` for `branch` in `repo`, in the order the module doc
/// gives. Every git child runs with replace refs off
/// (`Git::with_replace_objects_off`).
pub fn run(repo: &Repo, git: &Git, branch: &[u8]) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
    let workspace = model.workspace_tip.clone();
    let mut report = Report {
        branch: branch.to_vec(),
        workspace_branch: model.workspace_branch.clone(),
        integration: model.integration.full_ref.clone(),
        worktree: None,
        branch_tip: None,
        previous_tip: workspace.clone(),
        tip: workspace.clone(),
        outcome: Outcome::Refused(Refusal::ProtectedBranch),
    };
    if is_protected(&model, branch) {
        return Ok(report);
    }
    let Some(branch_tip) = sync::read_ref(repo, git, &sync::branch_ref(branch))? else {
        report.outcome = Outcome::Refused(Refusal::NoSuchBranch);
        return Ok(report);
    };
    report.branch_tip = Some(branch_tip.clone());
    let worktrees = repo.worktree_list(git)?;
    let workspace_ref = sync::branch_ref(&model.workspace_branch);
    let holder = match sync::holder_checks(repo, git, &worktrees, &workspace_ref)? {
        Ok(holder) => holder,
        Err(refused) => {
            report.worktree = refused.worktree;
            report.outcome = Outcome::Refused(Refusal::of_holder(refused.refusal));
            return Ok(report);
        }
    };
    report.worktree = Some(holder.clone());
    let bases = repo.merge_bases(git, &branch_tip, &workspace)?;
    if bases.is_empty()
        || repo
            .first_commit_not_in(git, &bases, &model.integration.tip)?
            .is_none()
    {
        report.outcome = Outcome::Refused(Refusal::NotFromWorkspace);
        return Ok(report);
    }
    if repo.is_ancestor(git, &branch_tip, &workspace)? {
        report.outcome = Outcome::UpToDate;
        return Ok(report);
    }
    let message = merge_message(branch, &model.workspace_branch);
    let step = sync::merge(
        repo,
        git,
        &holder,
        &model.workspace_branch,
        &message,
        &branch_tip,
        &workspace,
        ConflictPolicy::AbortElsewhere,
    )?;
    report.outcome = match step {
        MergeStep::Merged { commit } => {
            report.tip = commit.clone();
            Outcome::Merged { commit }
        }
        other => Outcome::Refused(Refusal::of_step(other)),
    };
    Ok(report)
}
