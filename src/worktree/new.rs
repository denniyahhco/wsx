//! `wsx new <branch>` (WTREE-01, WTREE-02, WTREE-05, CONF-06).
//!
//! Order: the repository model first (`model::resolve`), before any other
//! repository read (D-20); then sync, unless `--no-sync` was given. A sync
//! refusal is a warning: new goes on from the workspace tip as it stands
//! (D-07, D-25); a sync error stops new. When sync ran, the model is
//! resolved again for the workspace tip it left. Then the main worktree's
//! path from git's worktree list, the branch and its worktree from one
//! `git worktree add`, and last the record, written only where none exists
//! (D-04). wsx never runs `git branch`, never reads a ref through git's
//! name resolution, and gives git the start as an object id.

use std::path::PathBuf;

use crate::git::{Git, ObjectId, Repo};
use crate::model;
use crate::sync;

use super::{record_ref, worktree_path};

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

/// What a `wsx new` run did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The branch, its worktree and its record were created.
    Created,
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
}

/// Runs `wsx new` for `branch` in `repo`, syncing first when `sync` is set,
/// in the order the module doc gives. Every git child runs with replace
/// refs off (`Git::with_replace_objects_off`).
pub fn run(repo: &Repo, git: &Git, branch: &[u8], sync: bool) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let mut model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
    let sync = if sync {
        let summary = SyncSummary::of(&sync::run(repo, git)?);
        model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
        Some(summary)
    } else {
        None
    };
    let main_root = repo.main_worktree(git)?;
    let path = worktree_path(&main_root, &model, branch);
    let start = model.workspace_tip.clone();
    repo.worktree_add(git, &main_root, &path, branch, &start)?;
    let record_ref = record_ref(branch);
    repo.update_ref_logged(git, &record_ref, &start, None, RECORD_REASON)?;
    Ok(Report {
        branch: branch.to_vec(),
        workspace_branch: model.workspace_branch.clone(),
        worktree: Some(path),
        tip: Some(start.clone()),
        record_ref,
        record: Some(start),
        sync,
        outcome: Outcome::Created,
    })
}
