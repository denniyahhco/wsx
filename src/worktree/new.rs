//! `wsx new <branch>` (WTREE-01, WTREE-02, WTREE-05, CONF-06).
//!
//! Order: the repository model first (`model::resolve`), before any other
//! repository read (D-20); then the branch and its record, each read by its
//! exact name. The workspace or integration branch's own name is refused,
//! and so is a record whose branch is gone (a stale record). Then sync,
//! unless `--no-sync` was given. A sync refusal is a warning: new goes on
//! from the workspace tip as it stands (D-07), and so is a sync error that
//! is the fetch child's own failure (`sync::fetch_failed`, D-25); every
//! other sync error stops new. When sync ran, the model is resolved again
//! for the workspace tip it left. A workspace tip with no tracked file
//! under a declared `only` path besides the built-ins is refused (WTREE-02,
//! D-09), and so is anything at the worktree's path. Every refusal comes
//! before anything is created. Then the main worktree's path from git's worktree list, the branch and
//! its worktree from one `git worktree add`, and last the record, written
//! only where none exists (D-04). wsx never runs `git branch`, never reads a ref through git's
//! name resolution, and gives git the start as an object id.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::exit;
use crate::git::{self, Git, ObjectId, Repo};
use crate::model::manifest::{EntryKind, covers};
use crate::model::{self, Model};
use crate::sync;

use super::{is_protected, record_ref, worktree_path};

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
    /// New refused, and created nothing.
    Refused(Refusal),
}

/// Why new refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The workspace tip tracks no file under a declared `only` path other
    /// than the built-ins (WTREE-02, D-09).
    NoPersonalPath,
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
            Refusal::NoPersonalPath => "no_personal_path",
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
/// in the order the module doc gives. Every git child runs with replace
/// refs off (`Git::with_replace_objects_off`).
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
    if is_protected(&model, branch) {
        return Ok(refused(report, Refusal::ProtectedBranch));
    }
    if report.record.is_some() && report.tip.is_none() {
        return Ok(refused(report, Refusal::StaleRecord));
    }
    if sync {
        report.sync = Some(match sync::run(repo, git) {
            Ok(synced) => SyncSummary::of(&synced),
            Err(err) if sync::fetch_failed(&err) => SyncSummary::failed(&err),
            Err(err) => return Err(err),
        });
        model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
        report.workspace_branch = model.workspace_branch.clone();
    }
    if !tracks_a_personal_path(repo, git, &model)? {
        return Ok(refused(report, Refusal::NoPersonalPath));
    }
    let main_root = repo.main_worktree(git)?;
    let path = worktree_path(&main_root, &model, branch);
    if exists(&path)? {
        report.worktree = Some(path);
        return Ok(refused(report, Refusal::WorktreePathExists));
    }
    let start = model.workspace_tip.clone();
    repo.worktree_add(git, &main_root, &path, branch, &start)?;
    repo.update_ref_logged(git, &report.record_ref, &start, None, RECORD_REASON)?;
    report.worktree = Some(path);
    report.tip = Some(start.clone());
    report.record = Some(start);
    Ok(report)
}

/// `report` refused with `refusal`.
fn refused(report: Report, refusal: Refusal) -> Report {
    Report {
        outcome: Outcome::Refused(refusal),
        ..report
    }
}

/// Whether the workspace tip tracks a file under a declared `only` path no
/// built-in covers (D-09): one listing of its tree, and none when the
/// manifest declares no such path. The filter is the check's
/// (`check::carried_only_paths`).
fn tracks_a_personal_path(repo: &Repo, git: &Git, model: &Model) -> Result<bool, git::Error> {
    let builtins = model.builtins();
    let personal: Vec<&[u8]> = model
        .manifest
        .entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Only)
        .map(|entry| entry.path.as_slice())
        .filter(|path| !builtins.iter().any(|builtin| covers(builtin, path)))
        .collect();
    if personal.is_empty() {
        return Ok(false);
    }
    Ok(repo
        .list_tree(git, &model.workspace_tip)?
        .iter()
        .any(|entry| personal.iter().any(|path| covers(path, &entry.path))))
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
