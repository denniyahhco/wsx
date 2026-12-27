//! Sync (WSYNC-01): merges the integration branch into the workspace branch,
//! in the worktree that has the workspace branch checked out, from whichever
//! worktree wsx runs in.
//!
//! Read order: the repository model first (`model::resolve`), before any
//! other repository read; then a graft file or a shallow history, either
//! refused (D-14); then the sync record as it stands. Then sync takes the
//! repository's sync lock, `<git common dir>/wsx/sync.lock`, without
//! waiting, and holds it to the end of the run: when another sync holds it,
//! sync refuses at once and reads nothing more. Then git's
//! worktree list, whose non-prunable entry on the workspace branch is where
//! the merge runs. With no such entry (a detached HEAD at the same commit
//! included; a detached worktree whose rebase is rewriting the branch holds
//! it) sync refuses before any fetch. A holder whose directory is gone is a
//! stale worktree (D-12); one in the middle of a merge, rebase, cherry-pick
//! or revert, or with uncommitted changes to tracked files, is refused as
//! dirty before any fetch (D-07, D-12). With a base remote the
//! integration branch is fetched into its tracking ref, and the tip that
//! fetch wrote is the one sync merges; with none nothing is fetched and the
//! model's integration tip is merged. The worktree list and the holder's
//! checks are read again once the fetch returns, and so is the record. A symbolic record, or a symbolic local integration branch, is
//! refused: moving it would move the ref it points at. A recorded commit
//! the tip does not descend from means the integration branch was
//! rewritten, and sync refuses before anything else moves (D-03). git is
//! then asked, writing nothing, whether the record can be written; a kept
//! record whose name lies inside or around it is refused with its delete
//! printed, never deleted. A local integration branch is then
//! fast-forwarded to the tip only when no worktree holds it and the tip
//! descends from it, by `update-ref` with the old value sync read, never by
//! a forced refspec (D-06, D-11).
//! The fast-forward judges a worktree list read after the record probe.
//! After it, the worktree list, the holder's checks and the workspace tip
//! are read again, and a tip the workspace branch already contains is up to
//! date; otherwise, once the holder's HEAD is read once more as the
//! workspace branch, it is merged there by id with a fixed message (D-09). A conflict in the merge this run made is aborted there, and the
//! abort proven, when wsx runs in another worktree, and left in git's state
//! when wsx runs in that worktree; so is one a hook or a failing signer
//! stopped before its commit. A merge stopped at its deadline names the
//! recovery and wsx resets nothing. A merge git refused because it would
//! overwrite untracked files is refused naming them (D-07); a refused merge
//! writes no record, and so does a merge that exited 0 unless the workspace
//! branch then holds a commit whose parents are exactly the tip it merged
//! on and the integration tip (D-10); wsx undoes nothing.
//! Last, the record is set to the tip, by `update-ref` with the old value sync read
//! (empty when there was none), unless it already holds it (D-01, D-10).

pub mod report;

use std::path::{Path, PathBuf};
use std::process::Output;

use crate::git::{self, Git, ObjectId, Repo, WorktreeEntry};
use crate::model;

/// Where sync keeps its record of each workspace branch (D-01).
pub const RECORD_PREFIX: &[u8] = b"refs/wsx/synced/";

/// The reflog reason of the local integration branch's fast-forward.
const FAST_FORWARD_REASON: &str = "wsx sync: fast-forward";

/// The exit of `git merge` refusing to overwrite untracked files, before
/// it changes anything (measured on git 2.56.1).
const UNTRACKED_REFUSAL_EXIT: i32 = 2;

/// The reflog reason of the record's write. Sync's entry appends
/// `BOUND_SEPARATOR` and the workspace tip at the write (`sync_entry`).
const RECORD_REASON: &str = "wsx sync: record the merged integration commit";

/// What separates `RECORD_REASON` from the bound in sync's reflog entry.
const BOUND_SEPARATOR: &str = " at ";

/// The ref holding sync's record for `workspace_branch` (D-01).
pub fn record_ref(workspace_branch: &[u8]) -> Vec<u8> {
    [RECORD_PREFIX, workspace_branch].concat()
}

/// The message of the sync merge (D-09):
/// `chore: sync <integration> into <workspace>`.
pub fn merge_message(integration_branch: &[u8], workspace_branch: &[u8]) -> Vec<u8> {
    [
        b"chore: sync ".as_slice(),
        integration_branch,
        b" into ",
        workspace_branch,
    ]
    .concat()
}

/// What one sync run did, and what it read to decide it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The worktree that has the workspace branch checked out, where the
    /// merge runs; `None` when no worktree has it.
    pub worktree: Option<PathBuf>,
    /// The remote the integration branch is fetched from, or `None`.
    pub base_remote: Option<Vec<u8>>,
    /// The integration branch, its tip the one sync judged: the tip this
    /// run's fetch wrote when one ran, else the model's.
    pub integration: model::Integration,
    /// The workspace tip as this run last read it: the model's, or once the
    /// local fast-forward has run, the read the merge is judged on.
    pub previous_tip: ObjectId,
    /// The ref holding sync's record for the workspace branch.
    pub record_ref: Vec<u8>,
    /// The record as this run last read it: right after the model, then
    /// again after the fetch; `None` when none existed at that read.
    pub previous_record: Option<ObjectId>,
    /// Whether this run's fetch of the integration branch succeeded.
    pub fetched: bool,
    /// The local integration branch, when there is a base remote and the
    /// branch exists.
    pub local: Option<Local>,
    /// What the run did.
    pub outcome: Outcome,
}

impl Report {
    /// Whether sync refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }
}

/// What a sync run did to the workspace branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The integration tip was merged; `commit` is the workspace branch's
    /// new tip.
    Merged { commit: ObjectId },
    /// The workspace branch already contains the integration tip.
    UpToDate,
    /// Sync refused, and merged nothing.
    Refused(Refusal),
}

/// Why sync refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No worktree has the workspace branch checked out (D-12).
    NotCheckedOut,
    /// The integration tip does not descend from the recorded integration
    /// commit: the integration branch was rewritten since the last sync
    /// (D-03).
    IntegrationRewritten { recorded: ObjectId, tip: ObjectId },
    /// The workspace worktree has uncommitted changes to tracked files, the
    /// raw `paths` git lists (D-07).
    DirtyWorktree { paths: Vec<Vec<u8>> },
    /// The workspace worktree is in the middle of `operation`, refused as
    /// dirty (D-12).
    OperationInProgress { operation: git::PendingOperation },
    /// The merge this run started conflicts on `paths`, raw as git's `-z`
    /// output gives them. `aborted`: wsx ran from another worktree and
    /// aborted the merge there; otherwise it is left in git's state.
    MergeConflict { paths: Vec<Vec<u8>>, aborted: bool },
    /// git refused the merge before changing anything, because it would
    /// overwrite the untracked `paths` (D-07); `stderr` is git's.
    UntrackedWouldBeOverwritten {
        paths: Vec<Vec<u8>>,
        stderr: Vec<u8>,
    },
    /// The merge this run started stopped before its commit, with nothing
    /// unmerged: a hook or a failing signer refused it; `stderr` is git's.
    /// `aborted`: wsx ran from another worktree and aborted the merge there;
    /// otherwise it is left in git's state.
    MergeNotCommitted { aborted: bool, stderr: Vec<u8> },
    /// Another wsx sync holds the sync lock `lock` of this repository, so
    /// this run read nothing more and moved nothing.
    SyncInProgress { lock: PathBuf },
}

impl Refusal {
    /// The refusal's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::NotCheckedOut => "not_checked_out",
            Refusal::IntegrationRewritten { .. } => "integration_rewritten",
            Refusal::DirtyWorktree { .. } | Refusal::OperationInProgress { .. } => "dirty_worktree",
            Refusal::MergeConflict { .. } => "merge_conflict",
            Refusal::UntrackedWouldBeOverwritten { .. } => "untracked_would_be_overwritten",
            Refusal::MergeNotCommitted { .. } => "merge_not_committed",
            Refusal::SyncInProgress { .. } => "sync_in_progress",
        }
    }
}

/// The local integration branch and what sync did with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    /// The branch's short name, such as `develop`.
    pub branch: Vec<u8>,
    /// What sync did with it.
    pub status: LocalStatus,
    /// The commit it names afterwards.
    pub tip: ObjectId,
}

/// What sync did with the local integration branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalStatus {
    /// Moved forward to the fetched tip.
    FastForwarded,
    /// Already at the fetched tip.
    UpToDate,
    /// Behind the fetched tip but checked out in `worktree`, so not moved.
    StaleCheckedOut { worktree: PathBuf },
    /// The fetched tip does not descend from it, so not moved (D-06).
    Diverged,
}

impl LocalStatus {
    /// The status's name as the JSON output writes it.
    pub fn name(&self) -> &'static str {
        match self {
            LocalStatus::FastForwarded => "fast_forwarded",
            LocalStatus::UpToDate => "up_to_date",
            LocalStatus::StaleCheckedOut { .. } => "stale_checked_out",
            LocalStatus::Diverged => "diverged",
        }
    }
}

/// `refs/heads/<branch>`.
pub(crate) fn branch_ref(branch: &[u8]) -> Vec<u8> {
    [b"refs/heads/".as_slice(), branch].concat()
}

/// The id the ref named exactly `name` holds, or `None` when there is none.
pub(crate) fn read_ref(
    repo: &Repo,
    git: &Git,
    name: &[u8],
) -> Result<Option<ObjectId>, git::Error> {
    Ok(repo
        .list_refs(git, &[name.to_vec()])?
        .into_iter()
        .find(|record| record.name == name)
        .map(|record| record.id))
}

/// Runs sync in `repo`, in the order the module doc gives. Every git child
/// it spawns, `model::resolve`'s and those aimed at another worktree
/// included, runs through `git` with replace refs off
/// (`Git::with_replace_objects_off`), whatever helper the caller passed, so
/// a replace ref written during the run changes nothing sync reads or
/// writes.
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let model = match model::resolve(repo, git).and_then(model::RepoModel::require) {
        // A symbolic workspace branch fails resolve when its target cannot
        // be read (dangling, in a cycle, or holding no readable manifest),
        // and may fail it for another reason (a missing base ref, a replace
        // ref) once the branch is known. Whenever the branch can be named,
        // it is refused as the symbolic ref it is, before any other error,
        // as a readable one is below. The read moves nothing, so it needs
        // no lock.
        Err(err) => {
            let branch = match workspace_branch_of(&err) {
                Some(branch) => Some(branch.to_vec()),
                None => model::workspace_branch(repo, git).ok().flatten(),
            };
            if let Some(branch) = branch {
                refuse_symbolic(repo, git, &branch_ref(&branch), true)?;
            }
            return Err(err);
        }
        Ok(model) => model,
    };
    // D-14: a graft or a shallow file changes what git calls an ancestor, so
    // the rewrite check could pass a rewrite; refused before any other read.
    if let Some(path) = repo.graft_file()? {
        return Err(git::Error::GraftsPresent {
            path,
            during: git::HistoryUse::Sync,
        }
        .into());
    }
    if repo.is_shallow(git)? {
        return Err(git::Error::ShallowRepository {
            during: git::HistoryUse::Sync,
        }
        .into());
    }
    let record_ref = record_ref(&model.workspace_branch);
    let record_before = read_ref(repo, git, &record_ref)?;
    let workspace_ref = branch_ref(&model.workspace_branch);
    let report = |integration: model::Integration,
                  worktree: Option<PathBuf>,
                  previous_record: Option<ObjectId>,
                  fetched: bool,
                  local: Option<Local>,
                  outcome: Outcome| Report {
        workspace_branch: model.workspace_branch.clone(),
        worktree,
        base_remote: model.base_remote.clone(),
        integration,
        previous_tip: model.workspace_tip.clone(),
        record_ref: record_ref.clone(),
        previous_record,
        fetched,
        local,
        outcome,
    };
    // Step 1b: one sync at a time per repository. The lock is held until
    // run returns; the kernel releases it if the process dies.
    let _lock = match take_lock(repo)? {
        Ok(file) => file,
        Err(lock) => {
            return Ok(report(
                model.integration.clone(),
                None,
                record_before,
                false,
                None,
                Outcome::Refused(Refusal::SyncInProgress { lock }),
            ));
        }
    };
    // A merge moves the workspace branch, so a symbolic one would move its target.
    refuse_symbolic(repo, git, &workspace_ref, true)?;
    let worktrees = repo.worktree_list(git)?;
    // Step 2: a refusal here returns before any fetch.
    if let Err(Refused { refusal, worktree }) =
        holder_checks(repo, git, &worktrees, &workspace_ref)?
    {
        return Ok(report(
            model.integration.clone(),
            worktree,
            record_before,
            false,
            None,
            Outcome::Refused(refusal),
        ));
    }
    let (tip, fetched) = match &model.base_remote {
        Some(remote) => {
            let integration = &model.integration;
            let fetched =
                repo.fetch_branch(git, remote, &integration.branch, &integration.full_ref)?;
            (fetched, true)
        }
        None => (model.integration.tip.clone(), false),
    };
    // Step 4: the fetch can take minutes, so the workspace worktree is
    // judged again as it is now; nothing has moved but the tracking ref.
    let worktrees = repo.worktree_list(git)?;
    let holder = match holder_checks(repo, git, &worktrees, &workspace_ref)? {
        Ok(holder) => holder,
        Err(Refused { refusal, worktree }) => {
            let integration = model::Integration {
                tip,
                ..model.integration.clone()
            };
            return Ok(report(
                integration,
                worktree,
                record_before,
                fetched,
                None,
                Outcome::Refused(refusal),
            ));
        }
    };
    let previous_record = read_ref(repo, git, &record_ref)?;
    refuse_symbolic(repo, git, &record_ref, false)?;
    if model.base_remote.is_some() {
        refuse_symbolic(repo, git, &branch_ref(&model.integration.branch), false)?;
    }
    // The rewrite check judges the record carried over the workspace
    // branch's sync merges that no record names (an interrupted run's).
    let judged = match &previous_record {
        Some(recorded) => Some(carried_record(
            repo,
            git,
            &workspace_ref,
            &record_ref,
            recorded,
            &merge_message(&model.integration.branch, &model.workspace_branch),
        )?),
        None => None,
    };
    if let Some(recorded) = judged
        && recorded != tip
        && !repo.is_ancestor(git, &recorded, &tip)?
    {
        let refusal = Refusal::IntegrationRewritten {
            recorded,
            tip: tip.clone(),
        };
        let integration = model::Integration {
            tip,
            ..model.integration.clone()
        };
        return Ok(report(
            integration,
            Some(holder.clone()),
            previous_record,
            fetched,
            None,
            Outcome::Refused(refusal),
        ));
    }
    if previous_record.as_ref() != Some(&tip) {
        probe_record(repo, git, &record_ref, &tip, previous_record.as_ref())?;
    }
    // Step 5: the fast-forward judges a worktree list read after the probe,
    // so a checkout of the branch made meanwhile is never moved under it.
    let local = match model.base_remote {
        Some(_) => {
            let worktrees = repo.worktree_list(git)?;
            move_local(repo, git, &model.integration.branch, &worktrees, &tip)?
        }
        None => None,
    };
    // The local integration branch this run moved, named by a failure after
    // it, since the report that would name it is dropped on an error.
    let fast_forwarded = match &local {
        Some(Local {
            branch,
            status: LocalStatus::FastForwarded,
            ..
        }) => Some(Box::<[u8]>::from(branch.as_slice())),
        _ => None,
    };
    let integration = model::Integration {
        tip: tip.clone(),
        ..model.integration.clone()
    };
    let refused = |worktree: Option<PathBuf>, previous_tip: &ObjectId, refusal: Refusal| Report {
        previous_tip: previous_tip.clone(),
        ..report(
            integration.clone(),
            worktree,
            previous_record.clone(),
            fetched,
            local.clone(),
            Outcome::Refused(refusal),
        )
    };
    // Step 6: the holder, its checks and the workspace tip are read again
    // after the fast-forward; the merge runs in the holder found here.
    let worktrees = repo.worktree_list(git)?;
    let holder = match holder_checks(repo, git, &worktrees, &workspace_ref)? {
        Ok(holder) => holder,
        Err(Refused { refusal, worktree }) => {
            return Ok(refused(worktree, &model.workspace_tip, refusal));
        }
    };
    let Some(fresh_tip) = read_ref(repo, git, &workspace_ref)? else {
        return Ok(refused(None, &model.workspace_tip, Refusal::NotCheckedOut));
    };
    let outcome = if repo.is_ancestor(git, &tip, &fresh_tip)? {
        Outcome::UpToDate
    } else {
        // Step 7b: the holder's HEAD is the last read before the merge.
        if repo.head_branch(git, &holder)?.as_deref() != Some(workspace_ref.as_slice()) {
            return Ok(refused(None, &fresh_tip, Refusal::NotCheckedOut));
        }
        merge(
            repo,
            git,
            &holder,
            &model.workspace_branch,
            &merge_message(&model.integration.branch, &model.workspace_branch),
            &tip,
            &fresh_tip,
            ConflictPolicy::AbortElsewhere,
        )
        .map(Outcome::from)
        .map_err(|err| match (err, &fast_forwarded) {
            (git::Error::MergeUnverified { worktree, problem }, Some(branch)) => {
                let branch = String::from_utf8_lossy(&git::c_quote(branch)).into_owned();
                git::Error::MergeUnverified {
                    worktree,
                    problem: format!(
                        "{problem} (wsx had fast-forwarded {branch} to {tip} before the merge)"
                    ),
                }
            }
            (other, _) => other,
        })?
    };
    // D-10: a refused merge writes no record. Every other run leaves sync's
    // own bounded entry newest in the record's reflog: a moved record is
    // written with it, and a record already at the tip gets it appended
    // unless its newest entry is one already (`mark_record`).
    if !matches!(outcome, Outcome::Refused(_)) {
        let merge_commit = match &outcome {
            Outcome::Merged { commit } => Some(Box::new(commit.clone())),
            _ => None,
        };
        let bound = merge_commit.as_deref().unwrap_or(&fresh_tip);
        let reason = format!("{RECORD_REASON}{BOUND_SEPARATOR}{bound}");
        let written = if previous_record.as_ref() == Some(&tip) {
            mark_record(repo, git, &record_ref, &tip, &reason)
        } else {
            repo.update_ref_logged(git, &record_ref, &tip, previous_record.as_ref(), &reason)
        };
        written.map_err(|err| git::Error::RecordNotWritten {
            record: record_ref.clone(),
            tip: tip.clone(),
            merge_commit,
            fast_forwarded: fast_forwarded.clone(),
            problem: format!("{err:#}"),
        })?;
    }
    Ok(Report {
        previous_tip: fresh_tip,
        ..report(
            integration,
            Some(holder),
            previous_record,
            fetched,
            local,
            outcome,
        )
    })
}

/// The record the rewrite check judges: the second parent of the newest
/// sync merge on `workspace_ref` past `record` (`message` its exact
/// subject), when it strictly descends from `record`, since such a merge
/// brought integration commits in that no record names; else `record`.
/// The carry-over applies only when the newest reflog entry of
/// `record_ref` is sync's own (`sync_entry`): only sync's own last write
/// can leave an unrecorded merge behind it, while a record the user wrote
/// (either override D-03 prints) is judged as written. Sync's entry names
/// its bound, the workspace tip when it was written, and only merges past
/// that bound are searched, so a merge already on the branch when sync last
/// wrote or marked the record is never carried. An entry with the bare
/// reason (written before the bound existed), or a bound that no longer
/// names a commit, searches past `record` alone. A record with no reflog is
/// judged as stored.
fn carried_record(
    repo: &Repo,
    git: &Git,
    workspace_ref: &[u8],
    record_ref: &[u8],
    record: &ObjectId,
    message: &[u8],
) -> Result<ObjectId, git::Error> {
    let subject = repo.newest_log_subject(git, record_ref)?;
    let Some(bound) = subject.as_deref().and_then(sync_entry) else {
        return Ok(record.clone());
    };
    let bound = bound.filter(|bound| repo.peel_commit(bound).ok().as_ref() == Some(bound));
    match repo.newest_sync_merge(git, workspace_ref, record, bound.as_ref(), message)? {
        Some(merged) if &merged != record && repo.is_ancestor(git, record, &merged)? => Ok(merged),
        _ => Ok(record.clone()),
    }
}

/// Whether a reflog subject is sync's own record entry: `None` when it is
/// not, `Some(None)` for the bare `RECORD_REASON`, and `Some(Some(bound))`
/// for `RECORD_REASON`, `BOUND_SEPARATOR` and a full hex id.
fn sync_entry(subject: &[u8]) -> Option<Option<ObjectId>> {
    let rest = subject.strip_prefix(RECORD_REASON.as_bytes())?;
    if rest.is_empty() {
        return Some(None);
    }
    let hex = rest.strip_prefix(BOUND_SEPARATOR.as_bytes())?;
    ObjectId::from_hex(hex).map(Some)
}

/// Makes sync's bounded entry `reason` the newest of `record_ref`, which
/// already holds `tip`: nothing when the newest entry is a bounded sync
/// entry, else one `Repo::reflog_write` append, since rewriting the value
/// a ref holds appends no entry.
fn mark_record(
    repo: &Repo,
    git: &Git,
    record_ref: &[u8],
    tip: &ObjectId,
    reason: &str,
) -> Result<(), git::Error> {
    let subject = repo.newest_log_subject(git, record_ref)?;
    if matches!(subject.as_deref().and_then(sync_entry), Some(Some(_))) {
        return Ok(());
    }
    repo.reflog_write(git, record_ref, tip, reason)
}

/// The sync lock of `repo`, `<git common dir>/wsx/sync.lock`, opened (and
/// created when absent, never truncated) and locked without waiting:
/// `Ok(Ok(file))` holds the lock until `file` is dropped, `Ok(Err(path))`
/// means another process holds it. A filesystem that cannot lock is an
/// error: sync never runs unlocked.
fn take_lock(repo: &Repo) -> Result<Result<std::fs::File, PathBuf>, git::Error> {
    let lock = repo.common_dir().join("wsx/sync.lock");
    let opened = lock
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&lock)
        });
    let file = opened.map_err(|source| git::Error::Io {
        what: format!("open the sync lock {}", lock.display()),
        source,
    })?;
    match file.try_lock() {
        Ok(()) => Ok(Ok(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(Err(lock)),
        Err(std::fs::TryLockError::Error(source)) => Err(git::Error::Io {
            what: format!("lock {}", lock.display()),
            source,
        }),
    }
}

/// A refusal of the workspace worktree, and the worktree it names (`None`
/// when no worktree holds the workspace branch).
pub(crate) struct Refused {
    pub(crate) refusal: Refusal,
    pub(crate) worktree: Option<PathBuf>,
}

/// The checks of the worktree in `list` holding `workspace_ref`, in order.
/// The holders are the entries on it and the detached entries, not
/// prunable and with their directory present, whose rebase is rewriting it
/// (git detaches HEAD while it rebases a branch). A holder whose directory
/// is gone or that git marks prunable is `Error::StaleWorktree`, the first
/// such in listing order; more than one holder left is
/// `Error::CheckedOutTwice`, since a merge in one would move the branch
/// under the others; none is `NotCheckedOut`; then an operation in
/// progress in the holder, then uncommitted changes to tracked files there.
/// `Ok(Ok(path))` is the holder, `Ok(Err(_))` a refusal.
pub(crate) fn holder_checks(
    repo: &Repo,
    git: &Git,
    list: &[WorktreeEntry],
    workspace_ref: &[u8],
) -> Result<Result<PathBuf, Refused>, git::Error> {
    let Some(holder) = sole_holder_of(repo, git, list, workspace_ref)? else {
        return Ok(Err(Refused {
            refusal: Refusal::NotCheckedOut,
            worktree: None,
        }));
    };
    let unclean = match repo.pending_operation(git, &holder.path)? {
        Some(operation) => Some(Refusal::OperationInProgress { operation }),
        None => {
            let paths = repo.tracked_changes(git, &holder.path)?;
            (!paths.is_empty()).then_some(Refusal::DirtyWorktree { paths })
        }
    };
    Ok(match unclean {
        Some(refusal) => Err(Refused {
            refusal,
            worktree: Some(holder.path.clone()),
        }),
        None => Ok(holder.path.clone()),
    })
}

/// The one worktree in `list` holding the branch `full_ref`: the entries
/// on it and the detached entries rebasing it (`is_rebasing`). A holder
/// whose directory is gone or that git marks prunable is
/// `Error::StaleWorktree`, the first such in listing order
/// (`refuse_stale_holders`); more than one
/// holder is `Error::CheckedOutTwice`; none is `None`.
pub(crate) fn sole_holder_of<'a>(
    repo: &Repo,
    git: &Git,
    list: &'a [WorktreeEntry],
    full_ref: &[u8],
) -> Result<Option<&'a WorktreeEntry>, git::Error> {
    let mut holders: Vec<&WorktreeEntry> = Vec::new();
    for entry in list {
        if entry.branch.as_deref() == Some(full_ref) || is_rebasing(repo, git, entry, full_ref)? {
            holders.push(entry);
        }
    }
    refuse_stale_holders(repo, &holders)?;
    if holders.len() > 1 {
        return Err(git::Error::CheckedOutTwice {
            branch: full_ref.to_vec(),
            worktrees: holders.iter().map(|holder| holder.path.clone()).collect(),
        });
    }
    Ok(holders.first().copied())
}

/// `Error::StaleWorktree` for the first of `holders`, in their order, that
/// git marks prunable or whose directory is gone; `Ok` when every one is
/// there. Sync's `sole_holder_of` and rm's holders both refuse through it,
/// so a registered worktree whose directory is gone is never read as if it
/// were there.
pub(crate) fn refuse_stale_holders(
    repo: &Repo,
    holders: &[&WorktreeEntry],
) -> Result<(), git::Error> {
    for holder in holders {
        if holder.prunable || !worktree_dir_exists(&holder.path)? {
            return Err(git::Error::StaleWorktree {
                worktree: holder.path.clone(),
                git_dir: repo.common_dir().to_path_buf(),
                locked: holder.locked,
            });
        }
    }
    Ok(())
}

/// The worktree holding the branch `full_ref`: the entry git lists on it,
/// else a detached entry rebasing it (`is_rebasing`).
fn holder_of<'a>(
    repo: &Repo,
    git: &Git,
    worktrees: &'a [WorktreeEntry],
    full_ref: &[u8],
) -> Result<Option<&'a WorktreeEntry>, git::Error> {
    if let Some(entry) = worktrees
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(full_ref))
    {
        return Ok(Some(entry));
    }
    for entry in worktrees {
        if is_rebasing(repo, git, entry, full_ref)? {
            return Ok(Some(entry));
        }
    }
    Ok(None)
}

/// Whether `entry` is a detached entry, not prunable and with its
/// directory present, whose rebase is rewriting the branch `full_ref` (git
/// detaches HEAD while it rebases a branch). An entry whose directory is
/// gone is never asked: git cannot start there.
pub(crate) fn is_rebasing(
    repo: &Repo,
    git: &Git,
    entry: &WorktreeEntry,
    full_ref: &[u8],
) -> Result<bool, git::Error> {
    Ok(entry.branch.is_none()
        && !entry.prunable
        && worktree_dir_exists(&entry.path)?
        && repo.rebasing_branch(git, &entry.path)?.as_deref() == Some(full_ref))
}

/// Whether `path` is a directory, following symlinks, so a broken symlink
/// counts as missing. Any failure but `NotFound` is `Error::Io`.
pub(crate) fn worktree_dir_exists(path: &Path) -> Result<bool, git::Error> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(source) => Err(git::Error::Io {
            what: format!("read the worktree directory {}", path.display()),
            source,
        }),
    }
}

/// The workspace branch a `model::resolve` error names when the error
/// comes from reading that branch: it is missing, or its manifest is
/// missing, not a blob, unreadable or invalid. Any other resolve error
/// names none; `run` then asks `model::workspace_branch`.
fn workspace_branch_of(err: &model::Error) -> Option<&[u8]> {
    match err {
        model::Error::WorkspaceBranchMissing { branch }
        | model::Error::ManifestMissing { branch }
        | model::Error::ManifestNotABlob { branch, .. }
        | model::Error::ManifestUnreadable { branch, .. }
        | model::Error::ManifestInvalid { branch, .. } => Some(branch),
        _ => None,
    }
}

/// Whether `err` is the fetch child's own failure: `GitFailed` or
/// `GitTimedOut` whose argv, after any leading global options wsx adds,
/// starts with the fetch options (`git::FETCH_ARGS`). Only then may `wsx
/// new` go on from the workspace tip as it stands (D-25): the fetch moved
/// nothing but, at most, the tracking ref. Exit 6 also covers
/// `merge_not_aborted`, `merge_unverified`, `merge_timed_out`,
/// `record_not_written` and `worktree_state_unreadable`, and a merge
/// child's own `GitFailed`; each can leave the workspace in a state new must
/// not build on, so each is false.
pub(crate) fn fetch_failed(err: &model::Error) -> bool {
    match err {
        model::Error::Git(
            git::Error::GitFailed { argv, .. } | git::Error::GitTimedOut { argv, .. },
        ) => {
            let mut words = argv
                .iter()
                .skip_while(|word| word.as_encoded_bytes().starts_with(b"-"));
            git::FETCH_ARGS
                .iter()
                .all(|option| words.next().is_some_and(|word| word == option))
        }
        _ => false,
    }
}

/// `Error::SymbolicRef` when `name` is a symbolic ref, dangling or not:
/// moving it would move the ref it points at. Its advice deletes `name`,
/// except for the workspace branch (`workspace`), which it never deletes:
/// it is made a regular branch at the commit its target peels to, or, when
/// the target is dangling or does not peel to a commit, pointed at a commit
/// the user chooses. The peel runs only when the replace-ref check passes,
/// so it cannot read through a replacement; a failed check or peel costs
/// only the more specific advice.
fn refuse_symbolic(repo: &Repo, git: &Git, name: &[u8], workspace: bool) -> Result<(), git::Error> {
    let Some(target) = repo.symbolic_target(git, name)? else {
        return Ok(());
    };
    let fix = if !workspace {
        git::SymbolicFix::Delete
    } else if let Some(id) = read_ref(repo, git, &target)?
        && repo.refuse_replace_refs().is_ok()
        && repo.peel_commit(&id).is_ok()
    {
        git::SymbolicFix::Keep
    } else {
        git::SymbolicFix::Repoint
    };
    Err(git::Error::SymbolicRef {
        name: name.to_vec(),
        target,
        fix,
    })
}

/// Whether the ref name `inner` lies inside `outer` (`<outer>/...`).
fn lies_inside(inner: &[u8], outer: &[u8]) -> bool {
    inner
        .strip_prefix(outer)
        .is_some_and(|rest| rest.first() == Some(&b'/'))
}

/// Asks git whether the record can be set to `tip` from `old`, before
/// anything moves. A failed probe is `Error::RecordBlocked` when another
/// record lies inside or around the record's name (the first such in
/// listing order), and git's own failure otherwise: a record moved since it
/// was read, or a blocker the listing cannot see.
fn probe_record(
    repo: &Repo,
    git: &Git,
    record_ref: &[u8],
    tip: &ObjectId,
    old: Option<&ObjectId>,
) -> Result<(), git::Error> {
    let failed = match repo.probe_ref_update(git, record_ref, tip, old) {
        Err(failed @ git::Error::GitFailed { .. }) => failed,
        other => return other,
    };
    let blocker = repo
        .list_refs(git, &[RECORD_PREFIX.to_vec()])?
        .into_iter()
        .map(|record| record.name)
        .find(|name| lies_inside(record_ref, name) || lies_inside(name, record_ref));
    match blocker {
        Some(blocker) => Err(git::Error::RecordBlocked {
            record: record_ref.to_vec(),
            blocker,
        }),
        None => Err(failed),
    }
}

/// The local integration branch `branch` judged against the fetched `tip`:
/// diverged when `tip` does not descend from it, whether or not a worktree
/// holds it; else moved only when no worktree holds it (`holder_of`, so a
/// rebase rewriting it counts); `None` when the branch does not exist.
fn move_local(
    repo: &Repo,
    git: &Git,
    branch: &[u8],
    worktrees: &[WorktreeEntry],
    tip: &ObjectId,
) -> Result<Option<Local>, git::Error> {
    let name = branch_ref(branch);
    let Some(old) = read_ref(repo, git, &name)? else {
        return Ok(None);
    };
    let local = |status: LocalStatus, at: &ObjectId| Local {
        branch: branch.to_vec(),
        status,
        tip: at.clone(),
    };
    if &old == tip {
        return Ok(Some(local(LocalStatus::UpToDate, &old)));
    }
    if !repo.is_ancestor(git, &old, tip)? {
        return Ok(Some(local(LocalStatus::Diverged, &old)));
    }
    if let Some(entry) = holder_of(repo, git, worktrees, &name)? {
        let worktree = entry.path.clone();
        return Ok(Some(local(LocalStatus::StaleCheckedOut { worktree }, &old)));
    }
    repo.update_ref(git, &name, tip, Some(&old), FAST_FORWARD_REASON)?;
    Ok(Some(local(LocalStatus::FastForwarded, tip)))
}

/// What to do with a conflict, or a merge stopped before its commit, that
/// the merge step left in another worktree than wsx's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConflictPolicy {
    /// Leave it in git's state wherever it is, for the user (`wsx update`).
    LeaveInPlace,
    /// Abort it there and prove the abort; one in wsx's own worktree is
    /// left (sync, 07.1).
    AbortElsewhere,
}

/// What the merge step did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MergeStep {
    /// The merge was committed; `commit` is the branch's new tip.
    Merged { commit: ObjectId },
    /// The merge this run started conflicts on `paths`, raw as git's `-z`
    /// output gives them; `aborted` as `ConflictPolicy` decided.
    Conflict { paths: Vec<Vec<u8>>, aborted: bool },
    /// The merge this run started stopped before its commit with nothing
    /// unmerged (a hook or a failing signer); `stderr` is git's.
    NotCommitted { aborted: bool, stderr: Vec<u8> },
    /// git refused the merge before changing anything, because it would
    /// overwrite the untracked `paths`; `stderr` is git's.
    UntrackedInTheWay {
        paths: Vec<Vec<u8>>,
        stderr: Vec<u8>,
    },
    /// The worktree is in the middle of `operation`, not proven this run's,
    /// and was left as it is.
    OperationInProgress { operation: git::PendingOperation },
    /// The worktree no longer had the branch checked out when the merge was
    /// about to start (another process switched it); nothing was merged.
    NotCheckedOut,
}

impl From<MergeStep> for Outcome {
    /// Sync's outcome for the merge step's result.
    fn from(step: MergeStep) -> Outcome {
        match step {
            MergeStep::Merged { commit } => Outcome::Merged { commit },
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
        }
    }
}

/// The full ref of the branch git's worktree list shows checked out at
/// `worktree`, from one `worktree_list` read: `None` when that entry is
/// detached or no entry is at `worktree`. Another process can switch a
/// worktree while wsx runs, so the merge step reads it again around its git
/// child.
pub(crate) fn checked_out_at(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
) -> Result<Option<Vec<u8>>, git::Error> {
    Ok(repo
        .worktree_list(git)?
        .into_iter()
        .find(|entry| entry.path == worktree)
        .and_then(|entry| entry.branch))
}

/// `Ok` when `worktree` still has `branch_ref` checked out after a merge
/// or fast-forward child git ran there (`checked_out_at`). Otherwise
/// another process switched it, and git may have merged into whatever it
/// found: `Error::MergeUnverified` naming the ref found (or that none
/// was), with nothing undone; a failed read is `MergeUnverified` too.
pub(crate) fn still_checked_out(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
    branch_ref: &[u8],
) -> Result<(), git::Error> {
    let found = checked_out_at(repo, git, worktree).map_err(|err| git::Error::MergeUnverified {
        worktree: worktree.to_path_buf(),
        problem: format!("wsx could not read which branch the worktree had checked out: {err:#}"),
    })?;
    if found.as_deref() == Some(branch_ref) {
        return Ok(());
    }
    let quoted = |name: &[u8]| String::from_utf8_lossy(&git::c_quote(name)).into_owned();
    let had = found.as_deref().map_or_else(
        || "no branch (a detached HEAD, or no worktree there)".to_owned(),
        quoted,
    );
    Err(git::Error::MergeUnverified {
        worktree: worktree.to_path_buf(),
        problem: format!(
            "the worktree had {had} checked out when git finished, not {}, so git may have \
             merged there",
            quoted(branch_ref)
        ),
    })
}

/// Merges `tip` into `branch` (its short name) in `worktree`, the worktree
/// that has it checked out at `previous_tip`, with `message`. The caller
/// found no operation in progress there, but the user can start one
/// before the merge runs, so `failed_merge` takes a stopped merge as this
/// one's only from what this merge left there. Under `AbortElsewhere`, a
/// stopped merge of this run's in another worktree than wsx's own is
/// aborted there and the abort proven; under `LeaveInPlace` none is.
/// Just before the merge it reads the branch checked out in `worktree`
/// again (`checked_out_at`): another branch there, or none, is
/// `NotCheckedOut` with nothing merged, since git merges into whatever
/// the worktree has checked out. Just after the merge child, whatever its
/// exit, it reads it once more (`still_checked_out`): another branch there
/// is `Error::MergeUnverified` naming it, nothing aborted or undone.
#[expect(
    clippy::too_many_arguments,
    reason = "the merge needs the worktree, the branch, the message, both tips and the \
              conflict policy besides the repository and its git"
)]
pub(crate) fn merge(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
    branch: &[u8],
    message: &[u8],
    tip: &ObjectId,
    previous_tip: &ObjectId,
    policy: ConflictPolicy,
) -> Result<MergeStep, git::Error> {
    let branch_ref = branch_ref(branch);
    // Read before the merge, so its failure can only come before any merge.
    let elsewhere = match policy {
        ConflictPolicy::AbortElsewhere => !git.is_own_worktree(worktree)?,
        ConflictPolicy::LeaveInPlace => false,
    };
    if checked_out_at(repo, git, worktree)?.as_deref() != Some(branch_ref.as_slice()) {
        return Ok(MergeStep::NotCheckedOut);
    }
    let output = repo
        .merge_in(git, worktree, branch, message, tip)
        .map_err(|err| merge_error(repo, git, err, worktree, &branch_ref, previous_tip))?;
    still_checked_out(repo, git, worktree, &branch_ref)?;
    let argv = git::merge_argv(message, tip);
    if !output.status.success() {
        return failed_merge(
            repo,
            git,
            worktree,
            elsewhere,
            &output,
            tip,
            message,
            previous_tip,
            &branch_ref,
            argv,
        );
    }
    let commit = verified_merge(repo, git, worktree, &branch_ref, previous_tip, tip)?;
    Ok(MergeStep::Merged { commit })
}

/// The workspace branch's tip after the sync merge of `tip` in `worktree`
/// exited 0: the exact `workspace_ref` record, accepted only when its
/// parents are exactly `[previous_tip, tip]`; anything else, an absent
/// branch included, is `Error::MergeUnverified` naming what was found
/// (D-10), and so is a failed read of the branch or of its parents, which
/// leaves what the merge made unknown. Parents only: 07-02 pins the merge
/// strategy at its source.
pub(crate) fn verified_merge(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
    workspace_ref: &[u8],
    previous_tip: &ObjectId,
    tip: &ObjectId,
) -> Result<ObjectId, git::Error> {
    let branch = String::from_utf8_lossy(&git::c_quote(workspace_ref)).into_owned();
    let unread = |err: git::Error| git::Error::MergeUnverified {
        worktree: worktree.to_path_buf(),
        problem: format!("wsx could not read what the merge left: {err:#}"),
    };
    let problem = match read_ref(repo, git, workspace_ref).map_err(unread)? {
        None => format!("{branch} no longer exists"),
        Some(at) if &at == previous_tip => format!("{branch} is still at {at}"),
        Some(at) => {
            let parents = repo.commit_parents(git, &at).map_err(unread)?;
            if parents == [previous_tip.clone(), tip.clone()] {
                return Ok(at);
            }
            let listed: Vec<String> = parents.iter().map(ToString::to_string).collect();
            let listed = if listed.is_empty() {
                "none".to_owned()
            } else {
                listed.join(", ")
            };
            format!(
                "{branch} is at {at}, whose parents are {listed}, not {previous_tip} then {tip}"
            )
        }
    };
    Err(git::Error::MergeUnverified {
        worktree: worktree.to_path_buf(),
        problem,
    })
}

/// The error `merge_in` returned for the merge in `worktree`, as sync
/// reports it: a merge stopped at its deadline is `MergeTimedOut`, unmoved
/// only when a re-read of the exact `workspace_ref` after the kill gives
/// `previous_tip` (a moved or absent branch, or a failed re-read, is not);
/// every other error is returned unchanged. wsx never resets anything.
pub(crate) fn merge_error(
    repo: &Repo,
    git: &Git,
    err: git::Error,
    worktree: &Path,
    workspace_ref: &[u8],
    previous_tip: &ObjectId,
) -> git::Error {
    match err {
        git::Error::GitTimedOut { after, .. } => {
            // Only a re-read proving the branch still at `previous_tip`
            // makes `git reset --merge` safe advice: git commits before its
            // post-merge hook runs.
            let unmoved = matches!(
                read_ref(repo, git, workspace_ref),
                Ok(Some(at)) if &at == previous_tip
            );
            git::Error::MergeTimedOut {
                worktree: worktree.to_path_buf(),
                after,
                unmoved,
            }
        }
        other => other,
    }
}

/// Classifies the sync merge of `tip` with `message` that exited non-zero
/// in `holder` (`output`, run with `argv`); `elsewhere` says whether
/// `holder` is another worktree than wsx's own, read before the merge. It
/// is this run's merge only when this run's `git merge` did not refuse to
/// start (`refused_to_start`), `MERGE_HEAD` in `holder` names exactly `tip`
/// and the first line of its `MERGE_MSG` is exactly `message`: git writes
/// `MERGE_MSG`, `-m` first, only once its merge has started (a conflict, a
/// refusing pre-merge-commit hook, a failing signer). A merge that refuses
/// to start beside a pending one writes nothing and says so, so the user's
/// own merge of the same tip is never taken as this run's, whatever its
/// message. When ownership is not proven the merge is the user's: any
/// operation found there is refused with `holder` untouched. A merge of this
/// run's with unmerged paths is a conflict: from another worktree it is
/// aborted and the abort proven (`abort_and_verify`), and a failed read of
/// `MERGE_HEAD` or of the pending operation there is
/// `Error::MergeNotAborted` saying no abort ran, the merge left as git made
/// it. When the merge there is not proven this run's (git refused to start
/// it, refused it for untracked files, or another operation such as a
/// cherry-pick is in progress), a failed read of the pending operation there
/// is `Error::WorktreeStateUnreadable` instead, since no merge of sync's is
/// known to be left. A failed listing of its unmerged paths there is still
/// aborted and proven, then stays git's failure. In wsx's own worktree it is left as git
/// made it, a failed listing stays git's failure, and nothing else runs
/// there. Such a merge
/// with nothing unmerged stopped before its commit (a hook or a failing
/// signer) and is handled the same way, as not committed. With no
/// operation in progress, an exit of 2 (git's refusal to overwrite untracked
/// files) with the workspace branch still at `previous_tip` is refused
/// naming the untracked files in the merge's way, when there are any.
/// Anything else is git's failure with `argv`.
#[expect(
    clippy::too_many_arguments,
    reason = "the classification needs the holder and whether it is another worktree, the \
              merge's output and argv, the tip and message it merged and the workspace \
              branch's ref and previous tip"
)]
pub(crate) fn failed_merge(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    elsewhere: bool,
    output: &Output,
    tip: &ObjectId,
    message: &[u8],
    previous_tip: &ObjectId,
    workspace_ref: &[u8],
    argv: Vec<std::ffi::OsString>,
) -> Result<MergeStep, git::Error> {
    let unread = |err: git::Error| {
        if elsewhere {
            git::Error::MergeNotAborted {
                worktree: holder.to_path_buf(),
                aborted: false,
                problem: format!("it could not read what the merge left: {err:#}"),
            }
        } else {
            err
        }
    };
    let own = !refused_to_start(output)
        && repo.merge_head(git, holder).map_err(unread)?.as_ref() == Some(tip)
        && repo
            .merge_message_head(git, holder)
            .map_err(unread)?
            .as_deref()
            == Some(message);
    // Elsewhere, unless the merge there is proven sync's, a failed read
    // names the worktree's state, not an abort.
    let pending = repo.pending_operation(git, holder).map_err(|err| {
        if elsewhere && !own {
            git::Error::WorktreeStateUnreadable {
                worktree: holder.to_path_buf(),
                problem: format!("{err:#}"),
            }
        } else {
            unread(err)
        }
    })?;
    if let Some(operation) = pending
        && !(own && operation == git::PendingOperation::Merge)
    {
        return Ok(MergeStep::OperationInProgress { operation });
    }
    if own && pending == Some(git::PendingOperation::Merge) {
        let unmerged = match repo.unmerged_paths(git, holder) {
            Ok(unmerged) => unmerged,
            // Elsewhere the merge is proven this run's, so it is aborted
            // without the list; once the abort proves clean, the listing's
            // failure stands.
            Err(err) => {
                if elsewhere {
                    abort_and_verify(repo, git, holder, previous_tip, workspace_ref)?;
                }
                return Err(err);
            }
        };
        // In wsx's own worktree the merge is the user's to finish, so git's
        // state is left as the merge made it.
        let aborted = elsewhere;
        if aborted {
            abort_and_verify(repo, git, holder, previous_tip, workspace_ref)?;
        }
        // Nothing unmerged: a hook or a failing signer stopped the commit.
        return Ok(if unmerged.is_empty() {
            MergeStep::NotCommitted {
                aborted,
                stderr: output.stderr.clone(),
            }
        } else {
            MergeStep::Conflict {
                paths: unmerged,
                aborted,
            }
        });
    }
    // Only git's refusal to overwrite untracked files exits 2; any other
    // failure with an untracked file in the way stays git's failure.
    if pending.is_none()
        && output.status.code() == Some(UNTRACKED_REFUSAL_EXIT)
        && read_ref(repo, git, workspace_ref)?.as_ref() == Some(previous_tip)
    {
        let paths = repo.untracked_overwrites(git, holder, previous_tip, tip)?;
        if !paths.is_empty() {
            return Ok(MergeStep::UntrackedInTheWay {
                paths,
                stderr: output.stderr.clone(),
            });
        }
    }
    Err(git::Error::GitFailed {
        argv,
        status: output.status.code(),
        stderr: output.stderr.clone(),
    })
}

/// Whether the sync merge's `output` is git refusing to start it beside a
/// pending merge: exit 128 with `git::MERGE_REFUSED_TO_START` in its
/// stderr, which the child prints in the C locale (`Repo::merge_in`). A
/// hook runs only once a merge has started, so a match can only make a
/// stopped merge of this run's count as the user's, which aborts nothing.
fn refused_to_start(output: &Output) -> bool {
    output.status.code() == Some(128)
        && output
            .stderr
            .windows(git::MERGE_REFUSED_TO_START.len())
            .any(|window| window == git::MERGE_REFUSED_TO_START)
}

/// Runs `git merge --abort` in `worktree`, then proves what it left: no
/// operation in progress, no unmerged path and `workspace_ref` exactly at
/// `previous_tip`. A failed abort or a failed check is
/// `Error::MergeNotAborted` naming it, never a claim that the merge was
/// aborted.
pub(crate) fn abort_and_verify(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
    previous_tip: &ObjectId,
    workspace_ref: &[u8],
) -> Result<(), git::Error> {
    repo.merge_abort(git, worktree)
        .map_err(|err| git::Error::MergeNotAborted {
            worktree: worktree.to_path_buf(),
            aborted: true,
            problem: format!("git merge --abort failed: {err:#}"),
        })?;
    let unproven = |err: git::Error| git::Error::MergeNotAborted {
        worktree: worktree.to_path_buf(),
        aborted: true,
        problem: format!("wsx could not check what the abort left: {err:#}"),
    };
    let problem = if repo
        .pending_operation(git, worktree)
        .map_err(unproven)?
        .is_some()
    {
        Some("an operation is still in progress there".to_owned())
    } else if !repo
        .unmerged_paths(git, worktree)
        .map_err(unproven)?
        .is_empty()
    {
        Some("unmerged paths remain".to_owned())
    } else {
        match read_ref(repo, git, workspace_ref).map_err(unproven)? {
            Some(at) if &at == previous_tip => None,
            Some(at) => Some(format!("the workspace branch moved to {at}")),
            None => Some("the workspace branch no longer exists".to_owned()),
        }
    };
    match problem {
        None => Ok(()),
        Some(problem) => Err(git::Error::MergeNotAborted {
            worktree: worktree.to_path_buf(),
            aborted: true,
            problem,
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::exit;
    use crate::git::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};

    /// The record of `workspace/dev`.
    const RECORD: &str = "refs/wsx/synced/workspace/dev";

    /// The message sync's merge of `develop` into `workspace/dev` is given.
    const SYNC_MESSAGE: &str = "chore: sync develop into workspace/dev";

    /// Fails the test with `err`.
    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }

    /// `Repo::discover(path)` and a helper with the scratch environment.
    fn open(scratch: &Scratch, path: &Path) -> (Repo, Git) {
        let repo =
            Repo::discover(path).unwrap_or_else(|err| panic!("discover {}: {err}", path.display()));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (repo, git)
    }

    /// `<root>/source` on `develop` with `a.txt`, and `<root>/work`, its
    /// clone, whose `workspace/dev` (from `origin/develop`) commits
    /// `notes/todo.md` and `.wsx.conf` = `only notes`, with
    /// `wsx.sourceBranch` set. Local `develop` is checked out nowhere. The
    /// model must resolve. Canonical.
    fn workspace_repo(scratch: &Scratch) -> PathBuf {
        let source = scratch.root.join("source");
        std::fs::create_dir_all(&source)
            .unwrap_or_else(|err| panic!("create {}: {err}", source.display()));
        ok(git_ok(scratch, &source, ["init", "-q", "-b", "develop"]));
        ok(write(&source.join("a.txt"), b"a\n"));
        ok(commit_all(scratch, &source, "develop", T0));
        ok(git_ok(
            scratch,
            &scratch.root,
            ["clone", "-q", "source", "work"],
        ));
        let work = scratch.root.join("work");
        ok(git_ok(
            scratch,
            &work,
            ["switch", "-q", "-c", "workspace/dev", "origin/develop"],
        ));
        ok(write(&work.join("notes/todo.md"), b"todo\n"));
        ok(write(&work.join(".wsx.conf"), b"only notes\n"));
        ok(commit_all(scratch, &work, "workspace", T0 + TICK));
        ok(git_ok(
            scratch,
            &work,
            ["config", "--local", "wsx.sourceBranch", "workspace/dev"],
        ));
        let work = work
            .canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", work.display()));
        let (repo, git) = open(scratch, &work);
        let resolved = model::resolve(&repo, &git).and_then(|model| model.require());
        assert!(resolved.is_ok(), "the fixture's model: {resolved:?}");
        work
    }

    /// The source's `develop` gains `b.txt`.
    fn advance_source(scratch: &Scratch) {
        let source = scratch.root.join("source");
        ok(write(&source.join("b.txt"), b"b\n"));
        ok(commit_all(scratch, &source, "advance", T0 + 2 * TICK));
    }

    /// Makes `name` in `work` a symbolic ref to `target`, then fails unless
    /// `git symbolic-ref -q` prints that target.
    fn symref(scratch: &Scratch, work: &Path, name: &str, target: &str) {
        ok(git_ok(scratch, work, ["symbolic-ref", name, target]));
        let printed = ok(git_ok(scratch, work, ["symbolic-ref", "-q", name]));
        assert_eq!(
            printed,
            format!("{target}\n").into_bytes(),
            "git does not see {name} as a symbolic ref to {target}"
        );
    }

    /// Writes the plain ref `name` in `work` at `workspace/dev`'s tip, then
    /// fails unless git reads it there.
    fn kept_record(scratch: &Scratch, work: &Path, name: &str) {
        let tip = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        ok(git_ok(
            scratch,
            work,
            ["update-ref", name, &tip.to_string()],
        ));
        assert_eq!(
            ok(object_id(scratch, work, name)),
            tip,
            "{name} after update-ref"
        );
    }

    /// Whether `name` names an object in `work`.
    fn exists(scratch: &Scratch, work: &Path, name: &str) -> bool {
        ok(testing::git(
            scratch,
            work,
            ["rev-parse", "--verify", "--quiet", name],
        ))
        .status
        .success()
    }

    /// The tips of local `develop` and `workspace/dev` in `work`.
    fn branch_tips(scratch: &Scratch, work: &Path) -> (ObjectId, ObjectId) {
        (
            ok(object_id(scratch, work, "refs/heads/develop")),
            ok(object_id(scratch, work, "refs/heads/workspace/dev")),
        )
    }

    /// The error `run` returns in `work`, panicking with the report on Ok.
    fn refused(scratch: &Scratch, work: &Path) -> model::Error {
        let (repo, git) = open(scratch, work);
        match run(&repo, &git) {
            Err(err) => err,
            Ok(report) => panic!("sync returned Ok: {:?}", report.outcome),
        }
    }

    /// Runs sync in a workspace repository after `setup` and the source's
    /// advance; fails unless it errs with `kind`, leaving local `develop`
    /// and `workspace/dev` where they were. Returns the error.
    fn refused_before_moving(
        name: &str,
        kind: &str,
        setup: impl FnOnce(&Scratch, &Path),
    ) -> Option<(model::Error, Scratch, PathBuf)> {
        if testing::rerun_scrubbed() {
            return None;
        }
        let scratch = Scratch::new(name).expect("scratch");
        let work = workspace_repo(&scratch);
        setup(&scratch, &work);
        advance_source(&scratch);
        let before = branch_tips(&scratch, &work);
        let err = refused(&scratch, &work);
        assert_eq!(exit::classify(&err).kind, kind, "{err}");
        assert_eq!(
            branch_tips(&scratch, &work),
            before,
            "develop and workspace/dev moved"
        );
        Some((err, scratch, work))
    }

    #[test]
    fn workspace_repo_syncs() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-control").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let (repo, git) = open(&scratch, &work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
        assert_eq!(
            report.local.map(|local| local.status),
            Some(LocalStatus::FastForwarded)
        );
    }

    #[test]
    fn symbolic_record_is_refused() {
        refused_before_moving("sync-symbolic-record", "symbolic_ref", |scratch, work| {
            symref(scratch, work, RECORD, "refs/heads/develop");
        });
    }

    #[test]
    fn dangling_symbolic_record_is_refused() {
        refused_before_moving("sync-dangling-record", "symbolic_ref", |scratch, work| {
            symref(scratch, work, RECORD, "refs/heads/nope");
        });
    }

    #[test]
    fn symbolic_local_integration_branch_is_refused() {
        let mut keep = None;
        let refused =
            refused_before_moving("sync-symbolic-develop", "symbolic_ref", |scratch, work| {
                ok(git_ok(scratch, work, ["branch", "keep", "develop"]));
                keep = Some(ok(object_id(scratch, work, "refs/heads/keep")));
                symref(scratch, work, "refs/heads/develop", "refs/heads/keep");
            });
        if let Some((_, scratch, work)) = refused {
            assert_eq!(
                Some(ok(object_id(&scratch, &work, "refs/heads/keep"))),
                keep,
                "keep moved"
            );
        }
    }

    #[test]
    fn dangling_symbolic_workspace_branch_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-dangling-symbolic-workspace").expect("scratch");
        let work = workspace_repo(&scratch);
        symref(
            &scratch,
            &work,
            "refs/heads/workspace/dev",
            "refs/heads/missing",
        );
        let err = refused(&scratch, &work);
        let classified = exit::classify(&err);
        assert_eq!(classified.kind, "symbolic_ref", "{err}");
        assert_eq!(classified.class.code(), 5, "{err}");
        let shown = err.to_string();
        assert!(
            shown.ends_with("\tgit update-ref --no-deref refs/heads/workspace/dev <commit>"),
            "{shown}"
        );
    }

    #[test]
    fn symbolic_workspace_branch_advice_keeps_the_branch() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-symbolic-workspace-advice").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "other", "workspace/dev"],
        ));
        let commit = ok(object_id(&scratch, &work, "refs/heads/other"));
        symref(
            &scratch,
            &work,
            "refs/heads/workspace/dev",
            "refs/heads/other",
        );
        let err = refused(&scratch, &work);
        assert_eq!(exit::classify(&err).kind, "symbolic_ref", "{err}");
        let shown = err.to_string();
        let advice = shown
            .lines()
            .find_map(|line| line.strip_prefix('\t'))
            .unwrap_or_else(|| panic!("no printed command in {shown}"));
        let output = testing::command("sh", &work, &scratch.env)
            .args(["-c", advice])
            .output()
            .unwrap_or_else(|err| panic!("run {advice}: {err}"));
        assert!(
            output.status.success(),
            "{}",
            testing::failed_run(advice, &output)
        );
        assert!(
            exists(&scratch, &work, "refs/heads/workspace/dev"),
            "the advice {advice:?} removed the workspace branch"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            commit,
            "the workspace branch after {advice:?}"
        );
        let still = ok(testing::git(
            &scratch,
            &work,
            ["symbolic-ref", "-q", "refs/heads/workspace/dev"],
        ));
        assert_eq!(still.status.code(), Some(1), "still a symbolic ref");
        synced(&scratch, &work);
    }

    #[test]
    fn symbolic_workspace_branch_to_an_annotated_tag_advice_keeps_the_branch() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-symbolic-workspace-tag").expect("scratch");
        let work = workspace_repo(&scratch);
        let commit = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        ok(git_ok(
            &scratch,
            &work,
            ["tag", "-a", "-m", "v1", "v1", "workspace/dev"],
        ));
        symref(&scratch, &work, "refs/heads/workspace/dev", "refs/tags/v1");
        let err = refused(&scratch, &work);
        assert_eq!(exit::classify(&err).kind, "symbolic_ref", "{err}");
        let shown = err.to_string();
        let advice = shown
            .lines()
            .find_map(|line| line.strip_prefix('\t'))
            .unwrap_or_else(|| panic!("no printed command in {shown}"));
        let output = testing::command("sh", &work, &scratch.env)
            .args(["-c", advice])
            .output()
            .unwrap_or_else(|err| panic!("run {advice}: {err}"));
        assert!(
            output.status.success(),
            "{}",
            testing::failed_run(advice, &output)
        );
        let still = ok(testing::git(
            &scratch,
            &work,
            ["symbolic-ref", "-q", "refs/heads/workspace/dev"],
        ));
        assert_eq!(still.status.code(), Some(1), "still a symbolic ref");
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            commit,
            "the workspace branch after {advice:?}"
        );
        synced(&scratch, &work);
    }

    /// Fails unless sync in `work` refuses `symbolic_ref`, exit 5.
    fn refused_as_symbolic(scratch: &Scratch, work: &Path) -> String {
        let err = refused(scratch, work);
        let classified = exit::classify(&err);
        assert_eq!(classified.kind, "symbolic_ref", "{err}");
        assert_eq!(classified.class.code(), 5, "{err}");
        err.to_string()
    }

    #[test]
    fn symbolic_workspace_branch_to_a_blob_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-symbolic-workspace-blob").expect("scratch");
        let work = workspace_repo(&scratch);
        let content = scratch.root.join("blob.txt");
        ok(write(&content, b"blob\n"));
        let content = content
            .to_str()
            .unwrap_or_else(|| panic!("{} is not UTF-8", content.display()));
        let blob = ok(git_ok(&scratch, &work, ["hash-object", "-w", content]));
        let blob = String::from_utf8_lossy(&blob);
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", "refs/tags/myblob", blob.trim_end()],
        ));
        symref(
            &scratch,
            &work,
            "refs/heads/workspace/dev",
            "refs/tags/myblob",
        );
        let shown = refused_as_symbolic(&scratch, &work);
        assert!(
            shown.ends_with("\tgit update-ref --no-deref refs/heads/workspace/dev <commit>"),
            "{shown}"
        );
    }

    /// Fails unless git reads `workspace/dev` in `work` as a symbolic ref
    /// whose immediate target is `target`, and sync refuses it as
    /// `symbolic_ref`, exit 5, with the advice to point it at a commit.
    fn cycle_refused_with_repoint(scratch: &Scratch, work: &Path, target: &str) {
        let printed = ok(git_ok(
            scratch,
            work,
            [
                "symbolic-ref",
                "--no-recurse",
                "-q",
                "refs/heads/workspace/dev",
            ],
        ));
        assert_eq!(
            printed,
            format!("{target}\n").into_bytes(),
            "git does not see workspace/dev as a symbolic ref to {target}"
        );
        let shown = refused_as_symbolic(scratch, work);
        assert!(
            shown.ends_with("\tgit update-ref --no-deref refs/heads/workspace/dev <commit>"),
            "{shown}"
        );
    }

    #[test]
    fn symbolic_workspace_branch_to_itself_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-symbolic-workspace-self").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            [
                "symbolic-ref",
                "refs/heads/workspace/dev",
                "refs/heads/workspace/dev",
            ],
        ));
        cycle_refused_with_repoint(&scratch, &work, "refs/heads/workspace/dev");
    }

    #[test]
    fn symbolic_workspace_branch_in_a_two_ref_cycle_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-symbolic-workspace-cycle").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["symbolic-ref", "refs/heads/a", "refs/heads/workspace/dev"],
        ));
        ok(git_ok(
            &scratch,
            &work,
            ["symbolic-ref", "refs/heads/workspace/dev", "refs/heads/a"],
        ));
        cycle_refused_with_repoint(&scratch, &work, "refs/heads/a");
    }

    /// Makes `workspace/dev` in `work` a symbolic ref to the new branch
    /// `ws-target` at its tip and sets `wsx.baseRef` to the missing branch
    /// `nope`, then fails unless sync refuses `symbolic_ref`, exit 5, with
    /// the advice to keep the branch at the commit it points at.
    fn refused_as_symbolic_before_a_missing_base_ref(scratch: &Scratch, work: &Path) {
        ok(git_ok(
            scratch,
            work,
            ["branch", "ws-target", "workspace/dev"],
        ));
        symref(
            scratch,
            work,
            "refs/heads/workspace/dev",
            "refs/heads/ws-target",
        );
        ok(git_ok(
            scratch,
            work,
            ["config", "--local", "wsx.baseRef", "nope"],
        ));
        let shown = refused_as_symbolic(scratch, work);
        assert!(
            shown.ends_with(
                "\tgit update-ref --no-deref refs/heads/workspace/dev \
                 'refs/heads/ws-target^{commit}'"
            ),
            "{shown}"
        );
    }

    #[test]
    fn symbolic_workspace_branch_is_refused_before_a_missing_base_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-symbolic-workspace-base-ref").expect("scratch");
        let work = workspace_repo(&scratch);
        refused_as_symbolic_before_a_missing_base_ref(&scratch, &work);
    }

    #[test]
    fn inferred_symbolic_workspace_branch_is_refused_before_a_missing_base_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-inferred-symbolic-base-ref").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["config", "--local", "--unset", "wsx.sourceBranch"],
        ));
        refused_as_symbolic_before_a_missing_base_ref(&scratch, &work);
    }

    #[test]
    fn symbolic_workspace_branch_to_a_branch_without_a_manifest_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-symbolic-workspace-no-manifest").expect("scratch");
        let work = workspace_repo(&scratch);
        let commit = ok(git_ok(
            &scratch,
            &work,
            ["commit-tree", "-m", "nomani", "origin/develop^{tree}"],
        ));
        let commit = String::from_utf8_lossy(&commit);
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", "refs/heads/nomani", commit.trim_end()],
        ));
        symref(
            &scratch,
            &work,
            "refs/heads/workspace/dev",
            "refs/heads/nomani",
        );
        refused_as_symbolic(&scratch, &work);
    }

    /// The control of the test above: a regular workspace branch whose tip
    /// has no manifest stays `manifest_missing`.
    #[test]
    fn workspace_branch_without_a_manifest_is_not_a_symbolic_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-workspace-no-manifest").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(&scratch, &work, ["rm", "-q", ".wsx.conf"]));
        ok(commit_all(&scratch, &work, "no manifest", T0 + 2 * TICK));
        let err = refused(&scratch, &work);
        assert_eq!(exit::classify(&err).kind, "manifest_missing", "{err}");
    }

    /// The control of the test above: a workspace branch that is simply
    /// gone stays `workspace_branch_missing`.
    #[test]
    fn missing_workspace_branch_is_not_a_symbolic_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-missing-workspace").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(&scratch, &work, ["switch", "-q", "--detach"]));
        ok(git_ok(&scratch, &work, ["branch", "-D", "workspace/dev"]));
        let err = refused(&scratch, &work);
        assert_eq!(
            exit::classify(&err).kind,
            "workspace_branch_missing",
            "{err}"
        );
    }

    #[test]
    fn symbolic_workspace_branch_is_refused() {
        let refused = refused_before_moving(
            "sync-symbolic-workspace",
            "symbolic_ref",
            |scratch, work| {
                ok(git_ok(scratch, work, ["branch", "other", "workspace/dev"]));
                symref(
                    scratch,
                    work,
                    "refs/heads/workspace/dev",
                    "refs/heads/other",
                );
            },
        );
        let Some((err, scratch, work)) = refused else {
            return;
        };
        match &err {
            model::Error::Git(git::Error::SymbolicRef { name, target, .. }) => {
                assert_eq!(name.as_slice(), b"refs/heads/workspace/dev", "{err}");
                assert_eq!(target.as_slice(), b"refs/heads/other", "{err}");
            }
            other => panic!("expected Git(SymbolicRef), got {other:?}"),
        }
        let source = scratch.root.join("source");
        assert_ne!(
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
            ok(object_id(&scratch, &source, "refs/heads/develop")),
            "sync fetched the source's develop"
        );
    }

    #[test]
    fn workspace_branch_equal_to_the_integration_branch_is_refused() {
        refused_before_moving(
            "sync-workspace-is-integration",
            "workspace_is_integration",
            |scratch, work| {
                ok(git_ok(
                    scratch,
                    work,
                    ["branch", "-f", "develop", "workspace/dev"],
                ));
                ok(git_ok(
                    scratch,
                    work,
                    ["config", "--local", "wsx.sourceBranch", "develop"],
                ));
            },
        );
    }

    /// A kept record named `blocker` blocks the record: the refusal names it
    /// and its delete, and the record is not written.
    fn kept_record_blocks(name: &str, blocker: &'static str) {
        let refused = refused_before_moving(name, "record_blocked", |scratch, work| {
            kept_record(scratch, work, blocker);
        });
        if let Some((err, scratch, work)) = refused {
            let shown = err.to_string();
            assert!(shown.contains(blocker), "{shown}");
            assert!(shown.contains("git update-ref --no-deref -d"), "{shown}");
            assert!(!exists(&scratch, &work, RECORD), "the record was written");
        }
    }

    #[test]
    fn kept_record_inside_the_record_name_is_refused() {
        kept_record_blocks("sync-kept-inside", "refs/wsx/synced/workspace/dev/old");
    }

    #[test]
    fn kept_record_around_the_record_name_is_refused() {
        kept_record_blocks("sync-kept-around", "refs/wsx/synced/workspace");
    }

    #[test]
    fn record_of_an_unrelated_branch_does_not_block() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-unrelated-record").expect("scratch");
        let work = workspace_repo(&scratch);
        kept_record(&scratch, &work, "refs/wsx/synced/workspace/old");
        advance_source(&scratch);
        let (repo, git) = open(&scratch, &work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
        assert_eq!(
            ok(object_id(&scratch, &work, RECORD)),
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop"))
        );
    }

    /// The scratch path `name`, as git lists a worktree there.
    fn at_root(scratch: &Scratch, name: &str) -> PathBuf {
        scratch.root.join(name)
    }

    /// Adds the linked worktree `<root>/<name>` in `work` with `options`
    /// before the path and `commit` after it, and returns its path.
    fn linked(
        scratch: &Scratch,
        work: &Path,
        name: &str,
        options: &[&str],
        commit: Option<&str>,
    ) -> PathBuf {
        let path = at_root(scratch, name);
        let mut argv: Vec<&std::ffi::OsStr> =
            vec!["worktree".as_ref(), "add".as_ref(), "-q".as_ref()];
        argv.extend(options.iter().map(std::ffi::OsStr::new));
        argv.push(path.as_os_str());
        argv.extend(commit.map(std::ffi::OsStr::new));
        ok(git_ok(scratch, work, argv));
        path
    }

    /// Locks the linked worktree at `path` and removes its directory.
    fn lock_and_remove(scratch: &Scratch, work: &Path, path: &Path) {
        ok(git_ok(
            scratch,
            work,
            ["worktree".as_ref(), "lock".as_ref(), path.as_os_str()] as [&std::ffi::OsStr; 3],
        ));
        std::fs::remove_dir_all(path)
            .unwrap_or_else(|err| panic!("remove {}: {err}", path.display()));
    }

    /// The fields of the record `git worktree list --porcelain -z` prints
    /// for `path` in `work`; fails when there is none.
    fn listed_fields(scratch: &Scratch, work: &Path, path: &Path) -> Vec<Vec<u8>> {
        let stdout = ok(git_ok(
            scratch,
            work,
            ["worktree", "list", "--porcelain", "-z"],
        ));
        let first = [b"worktree ".as_slice(), path.as_os_str().as_encoded_bytes()].concat();
        stdout
            .split(|byte| *byte == 0)
            .collect::<Vec<_>>()
            .split(|field| field.is_empty())
            .find(|record| record.first() == Some(&first.as_slice()))
            .map(|record| record.iter().map(|field| field.to_vec()).collect())
            .unwrap_or_else(|| panic!("git does not list {}", path.display()))
    }

    /// Fails unless git lists `path` locked and not prunable, and detached
    /// when `detached`.
    fn assert_locked_not_prunable(scratch: &Scratch, work: &Path, path: &Path, detached: bool) {
        let fields = listed_fields(scratch, work, path);
        let has = |name: &[u8]| {
            fields
                .iter()
                .any(|field| field == name || field.starts_with(&[name, b" "].concat()))
        };
        assert!(has(b"locked"), "not locked: {fields:?}");
        assert!(!has(b"prunable"), "prunable: {fields:?}");
        assert_eq!(has(b"detached"), detached, "detached: {fields:?}");
    }

    /// Commits `notes/todo.md` = `side` on the new branch `side` from
    /// `origin/develop` in `work`, then switches back to `workspace/dev`,
    /// whose `notes/todo.md` conflicts with it.
    fn side_branch(scratch: &Scratch, work: &Path) {
        ok(git_ok(
            scratch,
            work,
            ["switch", "-q", "-c", "side", "origin/develop"],
        ));
        ok(write(&work.join("notes/todo.md"), b"side\n"));
        ok(commit_all(scratch, work, "side", T0 + 3 * TICK));
        ok(git_ok(scratch, work, ["switch", "-q", "workspace/dev"]));
    }

    /// Runs git's `args` in `work`, failing unless it stops (exits non-zero).
    fn stops(scratch: &Scratch, work: &Path, args: &[&str]) {
        let output = ok(testing::git(scratch, work, args));
        assert!(!output.status.success(), "git {args:?} did not stop");
    }

    /// Runs sync in `work` after the source's advance, fails unless it
    /// refuses with `refusal` and leaves `refs/remotes/origin/develop`
    /// unmoved.
    fn refused_with(scratch: &Scratch, work: &Path, refusal: Refusal) {
        advance_source(scratch);
        let tracking = ok(object_id(scratch, work, "refs/remotes/origin/develop"));
        let (repo, git) = open(scratch, work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert_eq!(report.outcome, Outcome::Refused(refusal));
        assert_eq!(
            ok(object_id(scratch, work, "refs/remotes/origin/develop")),
            tracking,
            "the tracking ref moved"
        );
    }

    #[test]
    fn rebase_in_progress_is_refused_by_name() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-rebasing").expect("scratch");
        let work = workspace_repo(&scratch);
        side_branch(&scratch, &work);
        stops(&scratch, &work, &["rebase", "side"]);
        refused_with(
            &scratch,
            &work,
            Refusal::OperationInProgress {
                operation: git::PendingOperation::Rebase,
            },
        );
    }

    #[test]
    fn cherry_pick_in_progress_is_refused_by_name() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-cherry-picking").expect("scratch");
        let work = workspace_repo(&scratch);
        side_branch(&scratch, &work);
        stops(&scratch, &work, &["cherry-pick", "side"]);
        refused_with(
            &scratch,
            &work,
            Refusal::OperationInProgress {
                operation: git::PendingOperation::CherryPick,
            },
        );
    }

    /// Fails unless sync in `work` errs with kind `stale_worktree`, naming
    /// `path`; returns the error's text.
    fn stale_holder(scratch: &Scratch, work: &Path, path: &Path) -> String {
        advance_source(scratch);
        let err = refused(scratch, work);
        assert_eq!(exit::classify(&err).kind, "stale_worktree", "{err}");
        let shown = err.to_string();
        assert!(shown.contains(&path.display().to_string()), "{shown}");
        shown
    }

    #[test]
    fn missing_holder_is_stale_worktree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-missing-holder").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(&scratch, &work, ["switch", "-q", "-c", "other"]));
        let held = linked(&scratch, &work, "held", &[], Some("workspace/dev"));
        std::fs::remove_dir_all(&held)
            .unwrap_or_else(|err| panic!("remove {}: {err}", held.display()));
        let shown = stale_holder(&scratch, &work, &held);
        assert!(shown.contains("(git lists it as prunable)"), "{shown}");
    }

    #[test]
    fn workspace_branch_rebased_in_another_worktree_is_checked_out_twice() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-workspace-rebasing-elsewhere").expect("scratch");
        let work = workspace_repo(&scratch);
        let onto = linked(
            &scratch,
            &work,
            "onto",
            &["-b", "onto"],
            Some("origin/develop"),
        );
        ok(write(&onto.join("a.txt"), b"onto\n"));
        ok(commit_all(&scratch, &onto, "onto", T0 + 3 * TICK));
        ok(git_ok(&scratch, &work, ["switch", "-q", "-c", "other"]));
        let rebasing = linked(&scratch, &work, "rebasing", &[], Some("workspace/dev"));
        ok(git_ok(
            &scratch,
            &rebasing,
            [
                "-c",
                "sequence.editor=printf 'break\\n' >",
                "rebase",
                "-i",
                "onto",
            ],
        ));
        let head = ok(testing::git(
            &scratch,
            &rebasing,
            ["symbolic-ref", "-q", "HEAD"],
        ));
        assert!(!head.status.success(), "HEAD in rebasing is not detached");
        let held = linked(&scratch, &work, "held", &["--force"], Some("workspace/dev"));
        advance_source(&scratch);
        let err = refused(&scratch, &work);
        assert_eq!(exit::classify(&err).kind, "checked_out_twice", "{err}");
        let shown = err.to_string();
        assert!(shown.contains(&held.display().to_string()), "{shown}");
        assert!(shown.contains(&rebasing.display().to_string()), "{shown}");
    }

    #[test]
    fn stale_second_holder_is_stale_worktree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-stale-second-holder").expect("scratch");
        let work = workspace_repo(&scratch);
        let gone = linked(&scratch, &work, "gone", &["--force"], Some("workspace/dev"));
        std::fs::remove_dir_all(&gone)
            .unwrap_or_else(|err| panic!("remove {}: {err}", gone.display()));
        let shown = stale_holder(&scratch, &work, &gone);
        assert!(shown.contains("git worktree prune"), "{shown}");
    }

    #[test]
    fn workspace_branch_checked_out_twice_is_an_error() {
        let mut twice = PathBuf::new();
        let refused = refused_before_moving(
            "sync-checked-out-twice",
            "checked_out_twice",
            |scratch, work| {
                twice = linked(scratch, work, "twice", &["--force"], Some("workspace/dev"));
                let listed = ok(git_ok(scratch, work, ["worktree", "list", "--porcelain"]));
                let holders = listed
                    .split(|byte| *byte == b'\n')
                    .filter(|line| *line == b"branch refs/heads/workspace/dev")
                    .count();
                assert_eq!(holders, 2, "workspace/dev is not checked out twice");
            },
        );
        let Some((err, scratch, work)) = refused else {
            return;
        };
        let shown = err.to_string();
        assert!(shown.contains(&work.display().to_string()), "{shown}");
        assert!(shown.contains(&twice.display().to_string()), "{shown}");
        let source = scratch.root.join("source");
        assert_ne!(
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
            ok(object_id(&scratch, &source, "refs/heads/develop")),
            "sync fetched the source's develop"
        );
    }

    #[test]
    fn locked_holder_whose_directory_is_gone_is_stale_worktree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-locked-holder").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(&scratch, &work, ["switch", "-q", "-c", "other"]));
        let held = linked(&scratch, &work, "held", &[], Some("workspace/dev"));
        lock_and_remove(&scratch, &work, &held);
        assert_locked_not_prunable(&scratch, &work, &held, false);
        let shown = stale_holder(&scratch, &work, &held);
        assert!(shown.contains("git worktree unlock"), "{shown}");
    }

    /// Fails unless sync in `work` merges after the source's advance.
    fn merges(scratch: &Scratch, work: &Path) {
        advance_source(scratch);
        let (repo, git) = open(scratch, work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
    }

    #[test]
    fn locked_detached_worktree_whose_directory_is_gone_is_passed_over() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-locked-detached").expect("scratch");
        let work = workspace_repo(&scratch);
        let gone = linked(&scratch, &work, "gone", &["--detach"], None);
        lock_and_remove(&scratch, &work, &gone);
        assert_locked_not_prunable(&scratch, &work, &gone, true);
        merges(&scratch, &work);
    }

    #[test]
    fn locked_detached_worktree_behind_a_broken_symlink_is_passed_over() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-broken-symlink").expect("scratch");
        let work = workspace_repo(&scratch);
        let gone = linked(&scratch, &work, "gone", &["--detach"], None);
        lock_and_remove(&scratch, &work, &gone);
        std::os::unix::fs::symlink(at_root(&scratch, "nowhere"), &gone)
            .unwrap_or_else(|err| panic!("symlink {}: {err}", gone.display()));
        assert!(
            std::fs::symlink_metadata(&gone).is_ok(),
            "{} is not a symlink",
            gone.display()
        );
        let followed = std::fs::metadata(&gone)
            .map(|_| ())
            .map_err(|err| err.kind());
        assert_eq!(
            followed,
            Err(std::io::ErrorKind::NotFound),
            "the symlink resolves"
        );
        assert_locked_not_prunable(&scratch, &work, &gone, true);
        merges(&scratch, &work);
    }

    /// Local `develop`, checked out in a linked worktree, gains a commit of
    /// its own, so the fetched tip does not descend from it: sync reports it
    /// diverged, not merely checked out, and leaves it alone.
    #[test]
    fn checked_out_diverged_local_integration_is_diverged() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-checked-out-diverged").expect("scratch");
        let work = workspace_repo(&scratch);
        let dev = linked(&scratch, &work, "dev", &[], Some("develop"));
        ok(write(&dev.join("local.txt"), b"local\n"));
        ok(commit_all(&scratch, &dev, "local", T0 + 3 * TICK));
        let own = ok(object_id(&scratch, &work, "refs/heads/develop"));
        advance_source(&scratch);
        let (repo, git) = open(&scratch, &work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
        assert_eq!(
            report.local.map(|local| local.status),
            Some(LocalStatus::Diverged)
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            own,
            "develop moved"
        );
    }

    /// Local `develop` is only behind the fetched tip, so sync could
    /// fast-forward it; only the rebase of it stopped in a linked worktree,
    /// with HEAD detached there, keeps sync from moving it.
    #[test]
    fn integration_branch_being_rebased_is_not_moved() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-develop-rebasing").expect("scratch");
        let work = workspace_repo(&scratch);
        let onto = linked(
            &scratch,
            &work,
            "onto",
            &["-b", "onto"],
            Some("origin/develop"),
        );
        ok(write(&onto.join("a.txt"), b"onto\n"));
        ok(commit_all(&scratch, &onto, "onto", T0 + 3 * TICK));
        let dev = linked(&scratch, &work, "dev", &[], Some("develop"));
        let before = ok(object_id(&scratch, &work, "refs/heads/develop"));
        ok(git_ok(
            &scratch,
            &dev,
            [
                "-c",
                "sequence.editor=printf 'break\\n' >",
                "rebase",
                "-i",
                "onto",
            ],
        ));
        let head = ok(testing::git(&scratch, &dev, ["symbolic-ref", "-q", "HEAD"]));
        assert!(!head.status.success(), "HEAD in dev is not detached");
        let head_name = ok(git_ok(
            &scratch,
            &dev,
            ["rev-parse", "--git-path", "rebase-merge/head-name"],
        ));
        let head_name = dev.join(String::from_utf8_lossy(&head_name).trim_end());
        assert_eq!(
            std::fs::read(&head_name)
                .unwrap_or_else(|err| panic!("read {}: {err}", head_name.display())),
            b"refs/heads/develop\n",
            "the rebase in dev is not rewriting develop"
        );
        assert_eq!(
            before,
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
            "develop is not at origin/develop"
        );
        advance_source(&scratch);
        let (repo, git) = open(&scratch, &work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert_eq!(
            report.local.map(|local| local.status),
            Some(LocalStatus::StaleCheckedOut { worktree: dev })
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            before,
            "develop moved"
        );
    }

    /// Whether plain `git merge-base --is-ancestor ancestor descendant`
    /// exits 0 in `work`; any exit but 0 and 1 fails the test.
    fn git_says_ancestor(scratch: &Scratch, work: &Path, ancestor: &str, descendant: &str) -> bool {
        let output = ok(testing::git(
            scratch,
            work,
            ["merge-base", "--is-ancestor", ancestor, descendant],
        ));
        match output.status.code() {
            Some(0) => true,
            Some(1) => false,
            other => panic!("git merge-base --is-ancestor exited {other:?}"),
        }
    }

    /// Writes `content` as the graft file in the common dir of `work`.
    fn write_grafts(work: &Path, content: &str) {
        ok(write(&work.join(".git/info/grafts"), content.as_bytes()));
    }

    #[test]
    fn graft_makes_a_rewrite_look_descended() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-graft-positive").expect("scratch");
        let work = workspace_repo(&scratch);
        let recorded = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        let root = ok(git_ok(
            &scratch,
            &work,
            [
                "commit-tree",
                "-m",
                "rewritten",
                "refs/remotes/origin/develop^{tree}",
            ],
        ));
        let rewritten = String::from_utf8(root).expect("hex").trim_end().to_owned();
        let (x, y) = (recorded.to_string(), rewritten.clone());
        assert!(
            !git_says_ancestor(&scratch, &work, &x, &y),
            "without grafts, git says the root commit descends from the record"
        );
        write_grafts(&work, &format!("{y} {x}\n"));
        assert!(
            git_says_ancestor(&scratch, &work, &x, &y),
            "the graft does not make git call the rewrite descended"
        );
        let (repo, git) = open(&scratch, &work);
        let tip = ok(object_id(&scratch, &work, &y));
        let judged = repo.is_ancestor(&git, &recorded, &tip);
        assert!(
            matches!(judged, Ok(false)),
            "Repo::is_ancestor must read without the graft: {judged:?}"
        );
    }

    #[test]
    fn grafted_repo_is_refused() {
        let refused = refused_before_moving("sync-grafted", "grafts_present", |scratch, work| {
            let develop = ok(object_id(scratch, work, "refs/remotes/origin/develop"));
            write_grafts(work, &format!("{develop}\n"));
        });
        if let Some((_, scratch, work)) = refused {
            assert_eq!(
                ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
                ok(object_id(&scratch, &work, "refs/heads/develop")),
                "the tracking ref moved: something was fetched"
            );
        }
    }

    #[test]
    fn shallow_repo_is_refused() {
        let refused =
            refused_before_moving("sync-shallow", "shallow_repository", |scratch, work| {
                let develop = ok(object_id(scratch, work, "refs/remotes/origin/develop"));
                ok(write(
                    &work.join(".git/shallow"),
                    format!("{develop}\n").as_bytes(),
                ));
                assert_eq!(
                    ok(git_ok(
                        scratch,
                        work,
                        ["rev-parse", "--is-shallow-repository"]
                    )),
                    b"true\n",
                    "git does not see the repository as shallow"
                );
            });
        if let Some((_, scratch, work)) = refused {
            assert_eq!(
                ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
                ok(object_id(&scratch, &work, "refs/heads/develop")),
                "the tracking ref moved: something was fetched"
            );
        }
    }

    /// An `Output` that exited `code`, with nothing printed.
    fn exited(code: i32) -> Output {
        use std::os::unix::process::ExitStatusExt;
        Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    }

    /// A workspace repository whose `work` is left mid-merge of `side`
    /// (`side_branch`) by the argv sync's merge runs (`git::merge_argv`
    /// with `SYNC_MESSAGE`), which must stop with `MERGE_HEAD` at `side`'s
    /// tip; and the linked worktree `<root>/w2` on the new branch `other`.
    /// Returns `work`, `w2` and `side`'s tip.
    fn mid_merge_of_side(scratch: &Scratch) -> (PathBuf, PathBuf, ObjectId) {
        let work = workspace_repo(scratch);
        side_branch(scratch, &work);
        let side = ok(object_id(scratch, &work, "refs/heads/side"));
        let output = ok(testing::git(
            scratch,
            &work,
            git::merge_argv(SYNC_MESSAGE.as_bytes(), &side),
        ));
        assert!(
            !output.status.success(),
            "the sync-shaped merge did not stop"
        );
        assert_eq!(
            ok(object_id(scratch, &work, "MERGE_HEAD")),
            side,
            "the sync-shaped merge left another MERGE_HEAD"
        );
        let w2 = linked(
            scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        (work, w2, side)
    }

    /// `failed_merge` of `tip` in `work`, run from `w2`, given `output` and
    /// `workspace/dev`'s current tip as the previous tip.
    fn classify_from(
        scratch: &Scratch,
        work: &Path,
        w2: &Path,
        output: &Output,
        tip: &ObjectId,
    ) -> Result<Outcome, git::Error> {
        let previous = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        let (repo, git) = open(scratch, w2);
        failed_merge(
            &repo,
            &git,
            work,
            true,
            output,
            tip,
            SYNC_MESSAGE.as_bytes(),
            &previous,
            b"refs/heads/workspace/dev",
            git::merge_argv(SYNC_MESSAGE.as_bytes(), tip),
        )
        .map(Outcome::from)
    }

    /// The operation `work` is in the middle of, read from `w2`.
    fn pending_in(scratch: &Scratch, work: &Path, w2: &Path) -> Option<git::PendingOperation> {
        let (repo, git) = open(scratch, w2);
        repo.pending_operation(&git, work)
            .unwrap_or_else(|err| panic!("pending_operation: {err}"))
    }

    #[test]
    fn a_merge_wsx_did_not_start_is_never_aborted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-not-own-merge").expect("scratch");
        let (work, w2, side) = mid_merge_of_side(&scratch);
        let tip = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        let outcome = classify_from(&scratch, &work, &w2, &exited(1), &tip)
            .unwrap_or_else(|err| panic!("failed_merge: {err}"));
        assert_eq!(
            outcome,
            Outcome::Refused(Refusal::OperationInProgress {
                operation: git::PendingOperation::Merge
            })
        );
        assert_eq!(ok(object_id(&scratch, &work, "MERGE_HEAD")), side);
    }

    /// The control for the two tests above it: a merge of `tip` itself, with
    /// an unmerged path, made in `work` and judged from `w2` with exit
    /// `code`, is aborted there.
    fn own_conflict_is_aborted(name: &str, code: i32) {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new(name).expect("scratch");
        let (work, w2, side) = mid_merge_of_side(&scratch);
        let outcome = classify_from(&scratch, &work, &w2, &exited(code), &side)
            .unwrap_or_else(|err| panic!("failed_merge: {err}"));
        assert_eq!(
            outcome,
            Outcome::Refused(Refusal::MergeConflict {
                paths: vec![b"notes/todo.md".to_vec()],
                aborted: true,
            })
        );
        assert_eq!(pending_in(&scratch, &work, &w2), None);
    }

    /// The user's own merge of `side`'s tip is in progress in `work`, its
    /// conflict resolved and staged, when sync's merge of that same tip runs
    /// there from the sibling `w2`: git refuses to start it beside the
    /// pending merge, and sync leaves the user's merge as it was.
    #[test]
    fn merge_refused_beside_a_user_merge_of_the_tip_is_left_alone() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-user-merge-of-tip").expect("scratch");
        let work = workspace_repo(&scratch);
        side_branch(&scratch, &work);
        let tip = ok(object_id(&scratch, &work, "refs/heads/side"));
        stops(&scratch, &work, &["merge", "--no-edit", "side"]);
        ok(write(&work.join("notes/todo.md"), b"resolved\n"));
        ok(git_ok(&scratch, &work, ["add", "notes/todo.md"]));
        let w2 = linked(
            &scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        let previous = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, git) = open(&scratch, &w2);
        let model = model::resolve(&repo, &git)
            .and_then(|model| model.require())
            .unwrap_or_else(|err| panic!("the fixture's model: {err}"));
        let outcome = merge(
            &repo,
            &git,
            &work,
            &model.workspace_branch,
            &merge_message(&model.integration.branch, &model.workspace_branch),
            &tip,
            &previous,
            ConflictPolicy::AbortElsewhere,
        )
        .map(Outcome::from)
        .unwrap_or_else(|err| panic!("merge: {err}"));
        assert_eq!(
            outcome,
            Outcome::Refused(Refusal::OperationInProgress {
                operation: git::PendingOperation::Merge
            })
        );
        assert_eq!(ok(object_id(&scratch, &work, "MERGE_HEAD")), tip);
        assert_eq!(
            ok(git_ok(&scratch, &work, ["show", ":0:notes/todo.md"])),
            b"resolved\n",
            "the staged resolution"
        );
    }

    /// The branch `name` made in `work` from `start` with `a.txt` set to
    /// `content`, committed at `epoch`; `work` is left on `workspace/dev`.
    /// Returns the branch's tip.
    fn branch_changing_a(
        scratch: &Scratch,
        work: &Path,
        name: &str,
        start: &str,
        content: &[u8],
        epoch: i64,
    ) -> ObjectId {
        ok(git_ok(scratch, work, ["switch", "-q", "-c", name, start]));
        ok(write(&work.join("a.txt"), content));
        ok(commit_all(scratch, work, name, epoch));
        ok(git_ok(scratch, work, ["switch", "-q", "workspace/dev"]));
        ok(object_id(scratch, work, &format!("refs/heads/{name}")))
    }

    /// The merge step's merge of `tip` into `workspace/dev` in `work`,
    /// under `LeaveInPlace`, through a fake git that switches `work` to the
    /// branch `other` just before the merge child (after the check before
    /// it) and counts merge children in `<root>/count`.
    fn merged_after_a_switch_to_other(
        scratch: &Scratch,
        work: &Path,
        tip: &ObjectId,
    ) -> Result<MergeStep, git::Error> {
        let previous = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        let argv = git::merge_argv(SYNC_MESSAGE.as_bytes(), tip)
            .iter()
            .map(|word| word.to_str().expect("a UTF-8 argv").to_owned())
            .collect::<Vec<_>>()
            .join(" ");
        let real = testing::sh_quote(&testing::real_git());
        let body = at_occurrence(
            &argv,
            &scratch.root.join("count"),
            1,
            &format!(
                "(unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR \
                 GIT_OBJECT_DIRECTORY\n\
                 {real} -C {work} switch -q other) >&2",
                work = testing::sh_quote(work),
            ),
        );
        let (repo, _) = open(scratch, work);
        let git = Git::for_repo(testing::fake_git(scratch, &body), &repo);
        merge(
            &repo,
            &git,
            work,
            b"workspace/dev",
            SYNC_MESSAGE.as_bytes(),
            tip,
            &previous,
            ConflictPolicy::LeaveInPlace,
        )
    }

    /// `work` on `workspace/dev`, a branch `other` at its tip, and `side`
    /// changing `a.txt` from `origin/develop`: when another process switches
    /// `work` to `other` just before git's merge child, git merges `side`
    /// into `other`, and the merge step is `MergeUnverified` naming
    /// `refs/heads/other`.
    #[test]
    fn merge_names_the_branch_it_found_checked_out_after_the_merge() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-merge-switched-at-child").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "other", "workspace/dev"],
        ));
        let tip = branch_changing_a(
            &scratch,
            &work,
            "side",
            "origin/develop",
            b"side\n",
            T0 + 3 * TICK,
        );
        match merged_after_a_switch_to_other(&scratch, &work, &tip) {
            Err(git::Error::MergeUnverified { problem, .. }) => {
                assert!(problem.contains("refs/heads/other"), "{problem}");
            }
            other => panic!("merge: {other:?}"),
        }
        counted(&scratch.root.join("count"), 1);
    }

    /// The same switch with `other` holding a commit that conflicts with
    /// `side` on `a.txt`: git's merge stops on `other` with the conflict,
    /// the merge step is `MergeUnverified` naming `refs/heads/other`, and
    /// the merge is left in `work` (`MERGE_HEAD` at `side`'s tip).
    #[test]
    fn merge_stopped_on_another_branch_is_unverified_and_left_in_place() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-merge-stopped-on-other").expect("scratch");
        let work = workspace_repo(&scratch);
        branch_changing_a(
            &scratch,
            &work,
            "other",
            "workspace/dev",
            b"other\n",
            T0 + 3 * TICK,
        );
        let tip = branch_changing_a(
            &scratch,
            &work,
            "side",
            "origin/develop",
            b"side\n",
            T0 + 4 * TICK,
        );
        match merged_after_a_switch_to_other(&scratch, &work, &tip) {
            Err(git::Error::MergeUnverified { problem, .. }) => {
                assert!(problem.contains("refs/heads/other"), "{problem}");
            }
            other => panic!("merge: {other:?}"),
        }
        assert_eq!(
            ok(object_id(&scratch, &work, "MERGE_HEAD")),
            tip,
            "the merge left in work"
        );
        counted(&scratch.root.join("count"), 1);
    }

    /// The user's own merge of `side`'s tip with sync's exact message is in
    /// progress in `work`, resolved and staged, when sync's merge of that tip
    /// runs there from `w2` under a German locale: git refuses to start it,
    /// and sync leaves the user's merge as it was, though its `MERGE_HEAD`
    /// and `MERGE_MSG` are what sync's own merge would have left.
    #[test]
    fn merge_refused_beside_a_user_merge_with_the_sync_message_is_left_alone() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-user-merge-sync-message").expect("scratch");
        let work = workspace_repo(&scratch);
        side_branch(&scratch, &work);
        let tip = ok(object_id(&scratch, &work, "refs/heads/side"));
        stops(
            &scratch,
            &work,
            &["merge", "--no-ff", "-m", SYNC_MESSAGE, "side"],
        );
        ok(write(&work.join("notes/todo.md"), b"resolved\n"));
        ok(git_ok(&scratch, &work, ["add", "notes/todo.md"]));
        let w2 = linked(
            &scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        let previous = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, _) = open(&scratch, &w2);
        let mut env: testing::Env = scratch
            .env
            .iter()
            .filter(|(key, _)| key != "LC_ALL")
            .cloned()
            .collect();
        env.push(("LC_ALL".into(), "de_DE.UTF-8".into()));
        let git = Git::for_repo(env, &repo);
        let model = model::resolve(&repo, &git)
            .and_then(|model| model.require())
            .unwrap_or_else(|err| panic!("the fixture's model: {err}"));
        let outcome = merge(
            &repo,
            &git,
            &work,
            &model.workspace_branch,
            &merge_message(&model.integration.branch, &model.workspace_branch),
            &tip,
            &previous,
            ConflictPolicy::AbortElsewhere,
        )
        .map(Outcome::from)
        .unwrap_or_else(|err| panic!("merge: {err}"));
        assert_eq!(
            outcome,
            Outcome::Refused(Refusal::OperationInProgress {
                operation: git::PendingOperation::Merge
            }),
            "the user's merge was not left alone"
        );
        assert_eq!(ok(object_id(&scratch, &work, "MERGE_HEAD")), tip);
        assert_eq!(
            ok(git_ok(&scratch, &work, ["show", ":0:notes/todo.md"])),
            b"resolved\n",
            "the staged resolution"
        );
    }

    #[test]
    fn own_conflict_elsewhere_is_aborted() {
        own_conflict_is_aborted("sync-own-conflict", 1);
    }

    #[test]
    fn own_merge_is_judged_by_what_its_merge_left_not_by_exit_code() {
        own_conflict_is_aborted("sync-own-conflict-128", 128);
    }

    /// A merge aborted before its judgement leaves no operation, so whoever
    /// owned it, nothing is judged and the merge's failure is git's.
    #[test]
    fn merge_gone_before_its_judgement_is_git_failure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-own-merge-gone").expect("scratch");
        let (work, _, side) = mid_merge_of_side(&scratch);
        let previous = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let aborted = scratch.root.join("aborted");
        let count = scratch.root.join("count");
        let real = testing::sh_quote(&testing::real_git());
        // The second git-dir read is pending_operation's, after
        // merge_message_head read MERGE_MSG. With no merge pending at the
        // judgement, the ownership proof is never consulted.
        let body = at_occurrence(
            "rev-parse --absolute-git-dir",
            &count,
            2,
            &format!(
                ": > {aborted}\n\
                 (unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR \
                 GIT_OBJECT_DIRECTORY\n\
                 {real} -C {work} merge --abort) >&2",
                aborted = testing::sh_quote(&aborted),
                work = testing::sh_quote(&work),
            ),
        );
        let (repo, _) = open(&scratch, &work);
        let git = Git::for_repo(testing::fake_git(&scratch, &body), &repo);
        let result = failed_merge(
            &repo,
            &git,
            &work,
            false,
            &exited(1),
            &side,
            SYNC_MESSAGE.as_bytes(),
            &previous,
            b"refs/heads/workspace/dev",
            git::merge_argv(SYNC_MESSAGE.as_bytes(), &side),
        );
        assert!(aborted.exists(), "the git wrapper did not abort the merge");
        match result {
            Err(git::Error::GitFailed { argv, .. }) => {
                assert_eq!(argv, git::merge_argv(SYNC_MESSAGE.as_bytes(), &side));
            }
            other => panic!("failed_merge: {other:?}"),
        }
        counted(&count, 2);
    }

    #[test]
    fn merge_proven_own_stays_own_when_replaced_before_its_judgement() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-own-merge-replaced").expect("scratch");
        let (work, _, side) = mid_merge_of_side(&scratch);
        let previous = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let count = scratch.root.join("count");
        let real = testing::sh_quote(&testing::real_git());
        // The second git-dir read is pending_operation's, after
        // merge_message_head read MERGE_MSG: the merge is proven own, then
        // replaced by the user's merge of the same tip, still pending.
        let body = at_occurrence(
            "rev-parse --absolute-git-dir",
            &count,
            2,
            &format!(
                "(unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR \
                 GIT_OBJECT_DIRECTORY\n\
                 {real} -C {work} merge --abort\n\
                 {real} -C {work} merge --no-edit -m 'user merge' {side} || :) >&2",
                work = testing::sh_quote(&work),
            ),
        );
        let (repo, _) = open(&scratch, &work);
        let git = Git::for_repo(testing::fake_git(&scratch, &body), &repo);
        let result = failed_merge(
            &repo,
            &git,
            &work,
            false,
            &exited(1),
            &side,
            SYNC_MESSAGE.as_bytes(),
            &previous,
            b"refs/heads/workspace/dev",
            git::merge_argv(SYNC_MESSAGE.as_bytes(), &side),
        )
        .map(Outcome::from);
        match result {
            Ok(Outcome::Refused(Refusal::MergeConflict {
                paths,
                aborted: false,
            })) => assert!(!paths.is_empty(), "no unmerged paths"),
            other => panic!("failed_merge: {other:?}"),
        }
        assert_eq!(
            ok(object_id(&scratch, &work, "MERGE_HEAD")),
            side,
            "the user's merge in work"
        );
        let message = std::fs::read_to_string(work.join(".git/MERGE_MSG"))
            .unwrap_or_else(|err| panic!("read MERGE_MSG: {err}"));
        assert_eq!(message.lines().next(), Some("user merge"), "{message}");
        counted(&count, 2);
    }

    /// `failed_merge` of `side`'s tip, given `output`, in `work` left
    /// mid-merge by `mid_merge_of_side`, judged from `w2` through a fake git
    /// running `body`. Returns `work`, `side`'s tip, `workspace/dev`'s tip
    /// before the judgement and the result.
    fn judged_from_w2_through(
        scratch: &Scratch,
        output: &Output,
        body: &str,
    ) -> (PathBuf, ObjectId, ObjectId, Result<Outcome, git::Error>) {
        let (work, w2, side) = mid_merge_of_side(scratch);
        let previous = ok(object_id(scratch, &work, "refs/heads/workspace/dev"));
        let (repo, _) = open(scratch, &w2);
        let git = Git::for_repo(testing::fake_git(scratch, body), &repo);
        let result = failed_merge(
            &repo,
            &git,
            &work,
            true,
            output,
            &side,
            SYNC_MESSAGE.as_bytes(),
            &previous,
            b"refs/heads/workspace/dev",
            git::merge_argv(SYNC_MESSAGE.as_bytes(), &side),
        )
        .map(Outcome::from);
        (work, side, previous, result)
    }

    #[test]
    fn unmerged_listing_failure_elsewhere_aborts_the_merge() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-unmerged-listing-fails-once").expect("scratch");
        let count = scratch.root.join("count");
        let body = at_occurrence(
            "diff --name-only --diff-filter=U -z",
            &count,
            1,
            "echo 'fatal: the unmerged listing failed' >&2\nexit 128",
        );
        let (work, _, previous, result) = judged_from_w2_through(&scratch, &exited(1), &body);
        match result {
            Err(git::Error::GitFailed {
                argv,
                status,
                stderr,
            }) => {
                assert_eq!(
                    argv,
                    ["diff", "--name-only", "--diff-filter=U", "-z"].map(std::ffi::OsString::from)
                );
                let err = model::Error::Git(git::Error::GitFailed {
                    argv,
                    status,
                    stderr,
                });
                assert_eq!(exit::classify(&err).kind, "git_failed", "{err}");
            }
            other => panic!("failed_merge: {other:?}"),
        }
        let w2 = at_root(&scratch, "w2");
        assert_eq!(pending_in(&scratch, &work, &w2), None, "the merge in work");
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            previous,
            "workspace/dev moved"
        );
        counted(&count, 2);
    }

    #[test]
    fn unmerged_listing_failure_elsewhere_is_merge_not_aborted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-unmerged-listing-fails").expect("scratch");
        let real = testing::sh_quote(&testing::real_git());
        let body = format!(
            "case \" $* \" in *' --diff-filter=U '*)\n\
             echo 'fatal: the unmerged listing failed' >&2\n\
             exit 128;;\n\
             esac\n\
             exec {real} \"$@\""
        );
        let (work, _, _, result) = judged_from_w2_through(&scratch, &exited(1), &body);
        match result {
            Err(err @ git::Error::MergeNotAborted { .. }) => says_aborted(&err),
            other => panic!("failed_merge: {other:?}"),
        }
        assert!(
            !exists(&scratch, &work, "MERGE_HEAD"),
            "the merge in work was not aborted"
        );
    }

    /// Fails unless `err` names `work` and its message says wsx did not run
    /// `git merge --abort` there, because `cause`, and never that it ran it.
    fn says_not_aborted(err: &git::Error, work: &Path, cause: &str) {
        let shown = err.to_string();
        assert!(
            shown.starts_with(&format!(
                "wsx did not run git merge --abort in {}, because {cause}",
                work.display()
            )),
            "{shown}"
        );
        assert!(!shown.contains("wsx ran git merge --abort"), "{shown}");
    }

    /// Fails unless `err`'s message says wsx ran `git merge --abort`.
    fn says_aborted(err: &git::Error) {
        let shown = err.to_string();
        assert!(
            shown.starts_with("wsx ran git merge --abort in "),
            "{shown}"
        );
        assert!(!shown.contains("did not run git merge --abort"), "{shown}");
    }

    /// A fake git body that appends a line to `count` for each child whose
    /// argv is exactly `argv` and, at the `occurrence`th such child, runs
    /// `action` before the real git (which it may replace by exiting).
    fn at_occurrence(argv: &str, count: &Path, occurrence: usize, action: &str) -> String {
        let real = testing::sh_quote(&testing::real_git());
        let count = testing::sh_quote(count);
        format!(
            "if [ \"$*\" = '{argv}' ]; then\n\
             echo x >> {count}\n\
             n=$(wc -l < {count})\n\
             if [ $n -eq {occurrence} ]; then\n\
             {action}\n\
             fi\n\
             fi\n\
             exec {real} \"$@\""
        )
    }

    /// Fails unless `count` holds exactly `expected` lines: the fake git saw
    /// exactly that many children of the counted argv.
    fn counted(count: &Path, expected: usize) {
        let lines = std::fs::read_to_string(count)
            .unwrap_or_else(|err| panic!("read {}: {err}", count.display()))
            .lines()
            .count();
        assert_eq!(lines, expected, "children of the counted argv");
    }

    /// `failed_merge` judged from `w2` through a fake git that fails, exit
    /// 128, the `occurrence`th child whose argv is exactly `failing`, and
    /// counts them, is `MergeNotAborted` naming `work`, with `work`'s merge
    /// left as git made it; exactly `occurrence` such children ran, so a
    /// later reader of the same argv fails the test. In `failed_merge`,
    /// `rev-parse -q --verify MERGE_HEAD` is read once, by `merge_head`;
    /// `rev-parse --absolute-git-dir` first by `merge_message_head`, then
    /// by `pending_operation`.
    fn failed_read_elsewhere_is_merge_not_aborted(
        scratch_name: &str,
        failing: &str,
        occurrence: usize,
    ) {
        let scratch = Scratch::new(scratch_name).expect("scratch");
        let count = scratch.root.join("count");
        let body = at_occurrence(
            failing,
            &count,
            occurrence,
            "echo 'fatal: the read failed' >&2\nexit 128",
        );
        let (work, side, _, result) = judged_from_w2_through(&scratch, &exited(1), &body);
        match result {
            Err(err @ git::Error::MergeNotAborted { .. }) => {
                says_not_aborted(&err, &work, "it could not read what the merge left: ");
            }
            other => panic!("failed_merge: {other:?}"),
        }
        assert_eq!(
            ok(object_id(&scratch, &work, "MERGE_HEAD")),
            side,
            "the merge in work was not left as git made it"
        );
        counted(&count, occurrence);
    }

    #[test]
    fn merge_head_read_failure_elsewhere_is_merge_not_aborted() {
        if testing::rerun_scrubbed() {
            return;
        }
        failed_read_elsewhere_is_merge_not_aborted(
            "sync-merge-head-read-fails",
            "rev-parse -q --verify MERGE_HEAD",
            1,
        );
    }

    #[test]
    fn pending_operation_read_failure_elsewhere_is_merge_not_aborted() {
        if testing::rerun_scrubbed() {
            return;
        }
        failed_read_elsewhere_is_merge_not_aborted(
            "sync-pending-read-fails",
            "rev-parse --absolute-git-dir",
            2,
        );
    }

    #[test]
    fn pending_operation_read_failure_beside_a_refused_merge_is_unreadable_state() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-refused-pending-read-fails").expect("scratch");
        let count = scratch.root.join("count");
        // Beside a refused merge, pending_operation is the only git-dir reader.
        let body = at_occurrence(
            "rev-parse --absolute-git-dir",
            &count,
            1,
            "echo 'fatal: the read failed' >&2\nexit 128",
        );
        let mut refused = exited(128);
        refused.stderr = git::MERGE_REFUSED_TO_START.to_vec();
        let (work, side, _, result) = judged_from_w2_through(&scratch, &refused, &body);
        let err = match result {
            Err(err) => model::Error::Git(err),
            Ok(outcome) => panic!("failed_merge: Ok({outcome:?})"),
        };
        let classified = exit::classify(&err);
        assert_eq!(classified.kind, "worktree_state_unreadable", "{err}");
        assert_eq!(classified.class.code(), 6, "{err}");
        let shown = err.to_string();
        assert!(
            shown.starts_with(&format!(
                "wsx could not read the state of the worktree {}",
                work.display()
            )),
            "{shown}"
        );
        assert!(!shown.contains("merge --abort"), "{shown}");
        assert_eq!(
            ok(object_id(&scratch, &work, "MERGE_HEAD")),
            side,
            "the merge in work was not left as git made it"
        );
        counted(&count, 1);
    }

    /// `failed_merge` of `origin/develop`'s tip in `work`, judged from `w2`
    /// with `output` through a fake git that fails, exit 128, the first
    /// `rev-parse --absolute-git-dir` child: fails unless the result is
    /// `worktree_state_unreadable`, exit 6, naming `work` and saying nothing
    /// of an abort, after exactly one such child. With no merge of that tip
    /// in `work`, the only git-dir read is the pending operation's.
    fn unreadable_from_w2(scratch: &Scratch, work: &Path, w2: &Path, output: &Output) {
        let count = scratch.root.join("count");
        let body = at_occurrence(
            "rev-parse --absolute-git-dir",
            &count,
            1,
            "echo 'fatal: the read failed' >&2\nexit 128",
        );
        let tip = ok(object_id(scratch, work, "refs/remotes/origin/develop"));
        let previous = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        let (repo, _) = open(scratch, w2);
        let git = Git::for_repo(testing::fake_git(scratch, &body), &repo);
        let result = failed_merge(
            &repo,
            &git,
            work,
            true,
            output,
            &tip,
            SYNC_MESSAGE.as_bytes(),
            &previous,
            b"refs/heads/workspace/dev",
            git::merge_argv(SYNC_MESSAGE.as_bytes(), &tip),
        );
        let err = match result {
            Err(err) => model::Error::Git(err),
            Ok(outcome) => panic!("failed_merge: Ok({outcome:?})"),
        };
        let classified = exit::classify(&err);
        assert_eq!(classified.kind, "worktree_state_unreadable", "{err}");
        assert_eq!(classified.class.code(), 6, "{err}");
        let shown = err.to_string();
        assert!(
            shown.starts_with(&format!(
                "wsx could not read the state of the worktree {}",
                work.display()
            )),
            "{shown}"
        );
        assert!(!shown.contains("merge --abort"), "{shown}");
        counted(&count, 1);
    }

    #[test]
    fn pending_operation_read_failure_after_an_untracked_refusal_elsewhere_is_unreadable_state() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-untracked-pending-read-fails").expect("scratch");
        let work = workspace_repo(&scratch);
        let w2 = linked(
            &scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        unreadable_from_w2(&scratch, &work, &w2, &exited(UNTRACKED_REFUSAL_EXIT));
    }

    #[test]
    fn pending_operation_read_failure_beside_a_cherry_pick_elsewhere_is_unreadable_state() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-cherry-pick-pending-read-fails").expect("scratch");
        let work = workspace_repo(&scratch);
        side_branch(&scratch, &work);
        let side = ok(object_id(&scratch, &work, "refs/heads/side"));
        stops(&scratch, &work, &["cherry-pick", "side"]);
        let w2 = linked(
            &scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        let mut refused = exited(128);
        refused.stderr = b"error: You have not concluded your cherry-pick (CHERRY_PICK_HEAD \
                           exists).\nfatal: Exiting because of unfinished cherry-pick.\n"
            .to_vec();
        unreadable_from_w2(&scratch, &work, &w2, &refused);
        assert_eq!(
            ok(object_id(&scratch, &work, "CHERRY_PICK_HEAD")),
            side,
            "the cherry-pick in work was not left as git made it"
        );
    }

    #[test]
    fn failed_check_after_the_abort_is_merge_not_aborted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-check-after-abort-fails").expect("scratch");
        let real = testing::sh_quote(&testing::real_git());
        let marker = scratch.root.join("aborted");
        let body = format!(
            "case \"$*\" in *'merge --abort'*)\n\
             {real} \"$@\"\n\
             status=$?\n\
             : > {marker}\n\
             exit $status;;\n\
             esac\n\
             if [ -e {marker} ]; then\n\
             case \" $* \" in *' --diff-filter=U '*)\n\
             echo 'fatal: the unmerged listing failed' >&2\n\
             exit 128;;\n\
             esac\n\
             fi\n\
             exec {real} \"$@\"",
            marker = testing::sh_quote(&marker),
        );
        let (_, _, _, result) = judged_from_w2_through(&scratch, &exited(1), &body);
        assert!(marker.exists(), "the git wrapper did not run the abort");
        match result {
            Err(err @ git::Error::MergeNotAborted { .. }) => {
                says_aborted(&err);
                assert!(
                    err.to_string()
                        .contains(", but wsx could not check what the abort left: "),
                    "{err}"
                );
            }
            other => panic!("failed_merge: {other:?}"),
        }
    }

    #[test]
    fn abort_that_leaves_another_tip_is_merge_not_aborted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-abort-tip").expect("scratch");
        let (work, w2, _) = mid_merge_of_side(&scratch);
        let elsewhere = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        let (repo, git) = open(&scratch, &w2);
        let result = abort_and_verify(&repo, &git, &work, &elsewhere, b"refs/heads/workspace/dev");
        match result {
            Err(err @ git::Error::MergeNotAborted { .. }) => {
                says_aborted(&err);
                let shown = err.to_string();
                assert!(shown.contains("the workspace branch moved to"), "{shown}");
            }
            other => panic!("abort_and_verify: {other:?}"),
        }
    }

    /// When git refuses `git merge --abort` in the other worktree, here
    /// because another process holds its index lock, sync fails as
    /// `merge_not_aborted` naming that worktree and leaves git's state as it
    /// found it. Its control is `own_conflict_elsewhere_is_aborted`: the same
    /// merge and judgement with no lock held.
    #[test]
    fn failed_abort_elsewhere_is_merge_not_aborted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-abort-fails").expect("scratch");
        let (work, w2, side) = mid_merge_of_side(&scratch);
        // `work` is the clone's main worktree, so its git directory is
        // `work/.git`.
        let lock = work.join(".git/index.lock");
        ok(write(&lock, b""));
        stops(&scratch, &work, &["merge", "--abort"]);
        assert_eq!(
            ok(object_id(&scratch, &work, "MERGE_HEAD")),
            side,
            "git's own abort went through under the lock"
        );
        let err = match classify_from(&scratch, &work, &w2, &exited(1), &side) {
            Ok(outcome) => panic!("failed_merge: {outcome:?}"),
            Err(err) => model::Error::from(err),
        };
        assert_eq!(exit::classify(&err).kind, "merge_not_aborted", "{err}");
        match &err {
            model::Error::Git(git::Error::MergeNotAborted {
                worktree, problem, ..
            }) => {
                assert_eq!(worktree, &work);
                assert!(
                    problem.starts_with("git merge --abort failed: git merge --abort exited 128"),
                    "{problem}"
                );
                assert!(problem.contains("index.lock"), "{problem}");
                // git's own message is shown whole between the two fixed
                // parts; its wording after the first line is git's and
                // differs by version, so it is pinned no further.
                let shown = err.to_string();
                assert!(
                    shown.contains(&format!(
                        ", but {problem}, so that worktree may still be mid-merge; check it"
                    )),
                    "{shown}"
                );
                let model::Error::Git(inner) = &err else {
                    unreachable!("matched above");
                };
                says_aborted(inner);
            }
            other => panic!("failed_merge: {other:?}"),
        }
        assert_eq!(ok(object_id(&scratch, &work, "MERGE_HEAD")), side);
        assert_eq!(
            pending_in(&scratch, &work, &w2),
            Some(git::PendingOperation::Merge)
        );
        assert!(lock.exists(), "wsx removed a lock it does not hold");
    }

    /// A reference-transaction hook for the common hooks directory of
    /// `work`: on its first `committed` call whose stdin names
    /// `refs/remotes/origin/develop`, it creates `marker`, drops git's
    /// repo-local variables and merges that line's new id in `work`.
    fn merge_on_fetch_hook(work: &Path, marker: &Path) -> String {
        format!(
            "#!/bin/sh\n\
             input=$(cat)\n\
             [ \"$1\" = committed ] || exit 0\n\
             [ -e {marker} ] && exit 0\n\
             line=$(printf '%s\\n' \"$input\" | grep ' refs/remotes/origin/develop$') || exit 0\n\
             : > {marker}\n\
             new=$(printf '%s\\n' \"$line\" | cut -d ' ' -f 2)\n\
             unset $(git rev-parse --local-env-vars)\n\
             git -C {work} merge --no-edit \"$new\" >/dev/null 2>&1\n\
             exit 0\n",
            marker = testing::sh_quote(marker),
            work = testing::sh_quote(work),
        )
    }

    #[test]
    fn pending_merge_of_the_tip_is_refused_before_merge_in() {
        use std::os::unix::fs::PermissionsExt;
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-pending-tip").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(write(&work.join("a.txt"), b"workspace\n"));
        ok(commit_all(&scratch, &work, "ws a", T0 + 3 * TICK));
        let source = scratch.root.join("source");
        ok(write(&source.join("a.txt"), b"source\n"));
        ok(commit_all(&scratch, &source, "source a", T0 + 4 * TICK));
        let w2 = linked(
            &scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        let marker = scratch.root.join("marker");
        let hook = work.join(".git/hooks/reference-transaction");
        ok(write(&hook, merge_on_fetch_hook(&work, &marker).as_bytes()));
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|err| panic!("chmod {}: {err}", hook.display()));
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, git) = open(&scratch, &w2);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::OperationInProgress {
                operation: git::PendingOperation::Merge
            })
        );
        assert!(marker.exists(), "the hook never merged");
        let tip = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        assert_eq!(ok(object_id(&scratch, &work, "MERGE_HEAD")), tip);
        assert_eq!(
            repo.unmerged_paths(&git, &work)
                .unwrap_or_else(|err| panic!("unmerged_paths: {err}")),
            vec![b"a.txt".to_vec()]
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
    }

    /// The source's `develop` gains `path` = `theirs`, and `work` holds the
    /// untracked `untracked` = `mine`.
    fn untracked_against(scratch: &Scratch, work: &Path, path: &str, untracked: &str) {
        let source = scratch.root.join("source");
        ok(write(&source.join(path), b"theirs\n"));
        ok(commit_all(scratch, &source, "advance", T0 + 2 * TICK));
        ok(write(&work.join(untracked), b"mine\n"));
    }

    /// Fails unless `work`'s `untracked` still holds `mine` and
    /// `workspace/dev` is at `before`.
    fn untouched(scratch: &Scratch, work: &Path, untracked: &str, before: &ObjectId) {
        assert_eq!(
            std::fs::read(work.join(untracked))
                .unwrap_or_else(|err| panic!("read {untracked}: {err}")),
            b"mine\n",
            "{untracked} was overwritten"
        );
        assert_eq!(
            &ok(object_id(scratch, work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
    }

    /// The paths of `outcome`, which must be an untracked-overwrite refusal.
    fn untracked_paths(outcome: Outcome) -> Vec<Vec<u8>> {
        match outcome {
            Outcome::Refused(Refusal::UntrackedWouldBeOverwritten { paths, .. }) => paths,
            other => panic!("not an untracked-overwrite refusal: {other:?}"),
        }
    }

    #[test]
    fn untracked_file_where_the_merge_needs_a_directory_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-untracked-dir").expect("scratch");
        let work = workspace_repo(&scratch);
        untracked_against(&scratch, &work, "src/d/x.txt", "src/d");
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, git) = open(&scratch, &work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert_eq!(untracked_paths(report.outcome), vec![b"src/d".to_vec()]);
        untouched(&scratch, &work, "src/d", &before);
    }

    #[test]
    fn untracked_file_in_a_nested_repository_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-untracked-nested").expect("scratch");
        let work = workspace_repo(&scratch);
        untracked_against(&scratch, &work, "sub/x.txt", "sub/x.txt");
        ok(git_ok(&scratch, &work, ["init", "-q", "sub"]));
        let listed = ok(git_ok(
            &scratch,
            &work,
            ["ls-files", "--others", "--exclude-standard", "-z"],
        ));
        assert_eq!(
            listed, b"sub/\0",
            "fixture: git lists the nested repository as one entry"
        );
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, git) = open(&scratch, &work);
        match run(&repo, &git) {
            Ok(report) => assert_eq!(untracked_paths(report.outcome), vec![b"sub/".to_vec()]),
            Err(err) => panic!("sync failed as {}: {err}", exit::classify(&err).kind),
        }
        untouched(&scratch, &work, "sub/x.txt", &before);
    }

    /// The source's `develop` gains `sub/dir/f.txt`; `work` holds the
    /// untracked nested repository `sub/` whose `dir` is a symlink to
    /// `<root>/<target>` (an empty directory when `target_is_dir`, else
    /// nothing). Fails unless sync refuses listing exactly `sub/`, the
    /// symlink and `workspace/dev` unchanged.
    fn symlink_in_nested_repository_is_refused(scratch_name: &str, target_is_dir: bool) {
        let scratch = Scratch::new(scratch_name).expect("scratch");
        let work = workspace_repo(&scratch);
        let source = scratch.root.join("source");
        ok(write(&source.join("sub/dir/f.txt"), b"theirs\n"));
        ok(commit_all(&scratch, &source, "advance", T0 + 2 * TICK));
        ok(git_ok(&scratch, &work, ["init", "-q", "sub"]));
        let target = scratch.root.join("target");
        if target_is_dir {
            std::fs::create_dir(&target)
                .unwrap_or_else(|err| panic!("create {}: {err}", target.display()));
        }
        let link = work.join("sub/dir");
        std::os::unix::fs::symlink(&target, &link)
            .unwrap_or_else(|err| panic!("symlink {}: {err}", link.display()));
        let listed = ok(git_ok(
            &scratch,
            &work,
            ["ls-files", "--others", "--exclude-standard", "-z"],
        ));
        assert_eq!(
            listed, b"sub/\0",
            "fixture: git lists the nested repository as one entry"
        );
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, git) = open(&scratch, &work);
        match run(&repo, &git) {
            Ok(report) => assert_eq!(untracked_paths(report.outcome), vec![b"sub/".to_vec()]),
            Err(err) => panic!("sync failed as {}: {err}", exit::classify(&err).kind),
        }
        assert_eq!(
            std::fs::read_link(&link).unwrap_or_else(|err| panic!("read_link: {err}")),
            target,
            "the symlink changed"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
    }

    #[test]
    fn symlinked_directory_in_an_untracked_nested_repository_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        symlink_in_nested_repository_is_refused("sync-nested-symlink-dir", true);
    }

    #[test]
    fn dangling_symlink_in_an_untracked_nested_repository_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        symlink_in_nested_repository_is_refused("sync-nested-symlink-dangling", false);
    }

    /// The premise of the test below: git writes `sub/new.txt` into an
    /// untracked nested repository `sub/` that does not hold it, so sync
    /// merges.
    #[test]
    fn untracked_nested_repository_holding_no_written_path_is_merged_into() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-untracked-nested-merged").expect("scratch");
        let work = workspace_repo(&scratch);
        untracked_against(&scratch, &work, "sub/new.txt", "sub/own.txt");
        ok(git_ok(&scratch, &work, ["init", "-q", "sub"]));
        let (repo, git) = open(&scratch, &work);
        match run(&repo, &git) {
            Ok(report) => assert!(
                matches!(report.outcome, Outcome::Merged { .. }),
                "{:?}",
                report.outcome
            ),
            Err(err) => panic!("sync failed as {}: {err}", exit::classify(&err).kind),
        }
        assert_eq!(
            std::fs::read(work.join("sub/new.txt"))
                .unwrap_or_else(|err| panic!("read sub/new.txt: {err}")),
            b"theirs\n"
        );
    }

    #[test]
    fn untracked_nested_repository_holding_no_written_path_is_not_listed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-untracked-nested-unlisted").expect("scratch");
        let work = workspace_repo(&scratch);
        let source = scratch.root.join("source");
        ok(write(&source.join("top.txt"), b"theirs\n"));
        ok(write(&source.join("sub/new.txt"), b"theirs\n"));
        ok(commit_all(&scratch, &source, "advance", T0 + 2 * TICK));
        ok(write(&work.join("top.txt"), b"mine\n"));
        ok(write(&work.join("sub/own.txt"), b"mine\n"));
        ok(git_ok(&scratch, &work, ["init", "-q", "sub"]));
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, git) = open(&scratch, &work);
        match run(&repo, &git) {
            Ok(report) => assert_eq!(untracked_paths(report.outcome), vec![b"top.txt".to_vec()]),
            Err(err) => panic!("sync failed as {}: {err}", exit::classify(&err).kind),
        }
        untouched(&scratch, &work, "top.txt", &before);
    }

    /// The control of the test below: without `merge.verifySignatures`, the
    /// same untracked `src/b.txt` is an untracked-overwrite refusal.
    fn untracked_b_is_refused(scratch: &Scratch, work: &Path) {
        let before = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        let (repo, git) = open(scratch, work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert_eq!(untracked_paths(report.outcome), vec![b"src/b.txt".to_vec()]);
        untouched(scratch, work, "src/b.txt", &before);
    }

    #[test]
    fn merge_refused_for_another_reason_is_not_an_untracked_refusal() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-untracked-other").expect("scratch");
        let work = workspace_repo(&scratch);
        untracked_against(&scratch, &work, "src/b.txt", "src/b.txt");
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        ok(git_ok(
            &scratch,
            &work,
            ["config", "--local", "merge.verifySignatures", "true"],
        ));
        let err = refused(&scratch, &work);
        assert_eq!(exit::classify(&err).kind, "git_failed", "{err}");
        match &err {
            model::Error::Git(git::Error::GitFailed { status, stderr, .. }) => {
                assert_eq!(*status, Some(128), "{err}");
                assert!(!stderr.is_empty(), "git's stderr is not carried: {err}");
            }
            other => panic!("not GitFailed: {other:?}"),
        }
        untouched(&scratch, &work, "src/b.txt", &before);
        ok(git_ok(
            &scratch,
            &work,
            ["config", "--local", "--unset", "merge.verifySignatures"],
        ));
        untracked_b_is_refused(&scratch, &work);
    }

    /// Writes `path` with `script`, mode 0755.
    fn executable(path: &Path, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        ok(write(path, script.as_bytes()));
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|err| panic!("chmod {}: {err}", path.display()));
    }

    /// The pre-merge-commit hook in the common directory of `work`'s
    /// repository: it prints `refused by hook` and exits 1.
    fn refusing_hook(scratch: &Scratch, work: &Path) {
        let (repo, _) = open(scratch, work);
        executable(
            &repo.common_dir().join("hooks/pre-merge-commit"),
            "#!/bin/sh\necho refused by hook >&2\nexit 1\n",
        );
    }

    /// Sets `commit.gpgsign` and `gpg.program` = `signer` in `dir`.
    fn sign_with(scratch: &Scratch, dir: &Path, signer: &Path) {
        ok(git_ok(
            scratch,
            dir,
            ["config", "--local", "commit.gpgsign", "true"],
        ));
        ok(git_ok(
            scratch,
            dir,
            [
                "config".as_ref(),
                "--local".as_ref(),
                "gpg.program".as_ref(),
                signer.as_os_str(),
            ] as [&std::ffi::OsStr; 4],
        ));
    }

    /// A signer that prints `refused by signer` and exits 1, configured in
    /// `work`. Fails unless a plain `git merge --no-edit --no-ff` of the
    /// source's develop, in a throwaway clone of `work` with the same
    /// config, exits 128 and leaves `MERGE_HEAD`.
    fn failing_signer(scratch: &Scratch, work: &Path) {
        let signer = scratch.root.join("signer");
        executable(&signer, "#!/bin/sh\necho refused by signer >&2\nexit 1\n");
        sign_with(scratch, work, &signer);
        ok(git_ok(
            scratch,
            &scratch.root,
            ["clone", "-q", "work", "probe"],
        ));
        let probe = scratch.root.join("probe");
        sign_with(scratch, &probe, &signer);
        let source = scratch.root.join("source");
        ok(git_ok(
            scratch,
            &probe,
            [
                "fetch".as_ref(),
                "-q".as_ref(),
                source.as_os_str(),
                "develop".as_ref(),
            ] as [&std::ffi::OsStr; 4],
        ));
        let merged = ok(testing::git(
            scratch,
            &probe,
            ["merge", "--no-edit", "--no-ff", "FETCH_HEAD"],
        ));
        assert_eq!(
            merged.status.code(),
            Some(128),
            "{}",
            testing::failed_run("the probe's signed merge", &merged)
        );
        assert!(
            exists(scratch, &probe, "MERGE_HEAD"),
            "the probe's signed merge left no MERGE_HEAD"
        );
    }

    /// A workspace repository whose source's develop advanced, after
    /// `setup`, with the linked worktree `<root>/w2` on the new branch
    /// `other`. Returns `work`, `w2` and `workspace/dev`'s tip.
    fn advanced_with_sibling(
        scratch: &Scratch,
        setup: fn(&Scratch, &Path),
    ) -> (PathBuf, PathBuf, ObjectId) {
        let work = workspace_repo(scratch);
        advance_source(scratch);
        setup(scratch, &work);
        let w2 = linked(
            scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        let before = ok(object_id(scratch, &work, "refs/heads/workspace/dev"));
        (work, w2, before)
    }

    /// Runs sync from `from`, failing unless it refuses with
    /// `MergeNotCommitted` whose stderr holds `said`; returns `aborted`.
    fn not_committed_from(scratch: &Scratch, from: &Path, said: &str) -> bool {
        let (repo, git) = open(scratch, from);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        match report.outcome {
            Outcome::Refused(Refusal::MergeNotCommitted { aborted, stderr }) => {
                let stderr = String::from_utf8_lossy(&stderr);
                assert!(stderr.contains(said), "git's stderr: {stderr:?}");
                aborted
            }
            other => panic!("not MergeNotCommitted: {other:?}"),
        }
    }

    /// The not-committed merge `setup` causes, run from a sibling worktree:
    /// aborted there, `work` left with no pending operation and
    /// `workspace/dev` at its previous tip.
    fn not_committed_is_aborted_in_sibling(name: &str, setup: fn(&Scratch, &Path), said: &str) {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new(name).expect("scratch");
        let (work, w2, before) = advanced_with_sibling(&scratch, setup);
        assert!(not_committed_from(&scratch, &w2, said), "not aborted");
        assert_eq!(pending_in(&scratch, &work, &w2), None);
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
    }

    /// The not-committed merge `setup` causes, run from `work` itself: left
    /// in progress, `MERGE_HEAD` the integration tip.
    fn not_committed_is_left_in_own_worktree(name: &str, setup: fn(&Scratch, &Path), said: &str) {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new(name).expect("scratch");
        let (work, w2, _) = advanced_with_sibling(&scratch, setup);
        assert!(!not_committed_from(&scratch, &work, said), "aborted");
        assert_eq!(
            pending_in(&scratch, &work, &w2),
            Some(git::PendingOperation::Merge)
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "MERGE_HEAD")),
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
            "MERGE_HEAD is not the integration tip"
        );
    }

    #[test]
    fn hook_refused_merge_is_aborted_in_sibling() {
        not_committed_is_aborted_in_sibling("sync-hook-sibling", refusing_hook, "refused by hook");
    }

    #[test]
    fn hook_refused_merge_is_left_in_own_worktree() {
        not_committed_is_left_in_own_worktree("sync-hook-own", refusing_hook, "refused by hook");
    }

    #[test]
    fn failing_signer_merge_is_aborted_in_sibling() {
        not_committed_is_aborted_in_sibling(
            "sync-signer-sibling",
            failing_signer,
            "refused by signer",
        );
    }

    #[test]
    fn failing_signer_merge_is_left_in_own_worktree() {
        not_committed_is_left_in_own_worktree(
            "sync-signer-own",
            failing_signer,
            "refused by signer",
        );
    }

    /// The error `merge_in` returns for a merge killed at its deadline.
    fn merge_killed() -> git::Error {
        git::Error::GitTimedOut {
            argv: vec!["merge".into()],
            after: std::time::Duration::from_secs(600),
        }
    }

    /// `merge_error` of `err` for the merge in `work`, run there, whose
    /// workspace branch started at `previous`.
    fn mapped(scratch: &Scratch, work: &Path, err: git::Error, previous: &ObjectId) -> git::Error {
        let (repo, git) = open(scratch, work);
        merge_error(
            &repo,
            &git,
            err,
            work,
            b"refs/heads/workspace/dev",
            previous,
        )
    }

    /// `unmoved` of `err`, which must be `MergeTimedOut` in `work` after
    /// `merge_killed`'s 600 s.
    fn unmoved_of(err: &git::Error, work: &Path) -> bool {
        match err {
            git::Error::MergeTimedOut {
                worktree,
                after,
                unmoved,
            } => {
                assert_eq!(worktree, work, "worktree");
                assert_eq!(*after, std::time::Duration::from_secs(600), "after");
                *unmoved
            }
            other => panic!("not MergeTimedOut: {other:?}"),
        }
    }

    #[test]
    fn merge_timeout_becomes_merge_timed_out() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-merge-timeout").expect("scratch");
        let work = workspace_repo(&scratch);
        let previous = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let err = mapped(&scratch, &work, merge_killed(), &previous);
        assert!(unmoved_of(&err, &work), "{err}");
        let failed = git::Error::GitFailed {
            argv: vec!["merge".into()],
            status: Some(1),
            stderr: b"failed\n".to_vec(),
        };
        match mapped(&scratch, &work, failed, &previous) {
            git::Error::GitFailed {
                status: Some(1),
                stderr,
                ..
            } => assert_eq!(stderr, b"failed\n"),
            other => panic!("GitFailed was not returned unchanged: {other:?}"),
        }
    }

    #[test]
    fn merge_timeout_after_the_branch_moved_names_no_reset() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-merge-timeout-moved").expect("scratch");
        let work = workspace_repo(&scratch);
        let previous = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        advance_source(&scratch);
        ok(git_ok(&scratch, &work, ["fetch", "-q", "origin"]));
        ok(git_ok(
            &scratch,
            &work,
            ["merge", "-q", "--no-ff", "--no-edit", "origin/develop"],
        ));
        assert_ne!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            previous,
            "the merge did not move workspace/dev"
        );
        let err = mapped(&scratch, &work, merge_killed(), &previous);
        assert!(!unmoved_of(&err, &work), "{err}");
        let shown = err.to_string();
        assert!(
            shown.contains("run wsx sync again to record the merge"),
            "{shown}"
        );
        assert!(shown.contains("log --oneline --graph -3"), "{shown}");
        assert!(!shown.contains("reset --merge"), "{shown}");
        ok(git_ok(&scratch, &work, ["switch", "-q", "-c", "elsewhere"]));
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "-q", "-D", "workspace/dev"],
        ));
        assert!(
            !exists(&scratch, &work, "refs/heads/workspace/dev"),
            "workspace/dev still exists"
        );
        let err = mapped(&scratch, &work, merge_killed(), &previous);
        assert!(!unmoved_of(&err, &work), "{err}");
    }

    #[test]
    fn checked_out_local_at_the_tip_is_up_to_date() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-checked-out-at-tip").expect("scratch");
        let work = workspace_repo(&scratch);
        let dev = linked(&scratch, &work, "dev", &[], Some("develop"));
        advance_source(&scratch);
        ok(git_ok(&scratch, &dev, ["fetch", "-q", "origin"]));
        ok(git_ok(
            &scratch,
            &dev,
            ["merge", "-q", "--ff-only", "origin/develop"],
        ));
        let (repo, git) = open(&scratch, &work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert_eq!(
            report.local.as_ref().map(|local| &local.status),
            Some(&LocalStatus::UpToDate)
        );
        let lines = report::human(&report).diagnostics;
        assert!(
            lines.iter().all(|line| !line.contains("is stale")),
            "{lines:?}"
        );
    }

    #[test]
    fn diverged_local_integration_is_left_alone() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-diverged-local").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(&scratch, &work, ["switch", "-q", "develop"]));
        ok(write(&work.join("local.txt"), b"local\n"));
        ok(commit_all(&scratch, &work, "local", T0 + 3 * TICK));
        ok(git_ok(&scratch, &work, ["switch", "-q", "workspace/dev"]));
        let own = ok(object_id(&scratch, &work, "refs/heads/develop"));
        advance_source(&scratch);
        let (repo, git) = open(&scratch, &work);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
        assert_eq!(
            report.local.map(|local| local.status),
            Some(LocalStatus::Diverged)
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            own,
            "develop moved"
        );
    }

    /// Makes every fetch from `work`'s `origin` run `body` (`/bin/sh`, with
    /// git's repo-local variables dropped and `N` exported as the wrapper's
    /// invocation number, its stdout sent to stderr so the protocol stream
    /// stays clean) before git's own upload-pack: writes
    /// `<scratch root>/upload-pack-wrapper` and sets
    /// `remote.origin.uploadpack` to it. Returns the marker the wrapper
    /// creates after `body`.
    fn during_fetch(scratch: &Scratch, work: &Path, body: &str) -> PathBuf {
        let wrapper = scratch.root.join("upload-pack-wrapper");
        let invocations = testing::sh_quote(&scratch.root.join("invocations"));
        let marker = scratch.root.join("wrapper-ran");
        executable(
            &wrapper,
            &format!(
                "#!/bin/sh\n\
                 unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR \
                 GIT_OBJECT_DIRECTORY\n\
                 echo run >> {invocations}\n\
                 N=$(wc -l < {invocations})\n\
                 export N\n\
                 {{\n{body}\n}} >&2\n\
                 : > {marker}\n\
                 exec git upload-pack \"$@\"\n",
                marker = testing::sh_quote(&marker),
            ),
        );
        let wrapper = wrapper
            .to_str()
            .unwrap_or_else(|| panic!("{} is not UTF-8", wrapper.display()));
        ok(git_ok(
            scratch,
            work,
            ["config", "--local", "remote.origin.uploadpack", wrapper],
        ));
        marker
    }

    /// Fails unless the upload-pack wrapper's `marker` exists.
    fn wrapper_ran(marker: &Path) {
        assert!(marker.exists(), "the upload-pack wrapper did not run");
    }

    /// `git -C <work> ` as a `/bin/sh` prefix.
    fn git_in(work: &Path) -> String {
        format!("git -C {}", testing::sh_quote(work))
    }

    /// Runs sync in `work`, panicking on an error.
    fn synced(scratch: &Scratch, work: &Path) -> Report {
        let (repo, git) = open(scratch, work);
        run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"))
    }

    #[test]
    fn branch_switched_during_the_fetch_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-switch-during-fetch").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let marker = during_fetch(
            &scratch,
            &work,
            &format!("{} switch -q -c elsewhere", git_in(&work)),
        );
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/elsewhere")),
            before,
            "refs/heads/elsewhere moved"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
        assert!(!exists(&scratch, &work, RECORD), "the record was written");
        assert_eq!(report.outcome, Outcome::Refused(Refusal::NotCheckedOut));
    }

    #[test]
    fn fetch_with_no_change_during_it_merges() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-fetch-no-change").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let marker = during_fetch(&scratch, &work, "true");
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
    }

    #[test]
    fn replace_ref_written_during_the_fetch_does_not_change_the_merge() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-replace-during-fetch").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["switch", "-q", "-c", "replacement", "origin/develop"],
        ));
        ok(write(&work.join("replaced.txt"), b"replaced\n"));
        ok(commit_all(&scratch, &work, "replacement", T0 + 2 * TICK));
        let replacement = ok(object_id(&scratch, &work, "refs/heads/replacement"));
        ok(git_ok(&scratch, &work, ["switch", "-q", "workspace/dev"]));
        advance_source(&scratch);
        let tip = ok(object_id(
            &scratch,
            &scratch.root.join("source"),
            "refs/heads/develop",
        ));
        let marker = during_fetch(
            &scratch,
            &work,
            &format!(
                "{} update-ref refs/replace/{tip} {replacement}",
                git_in(&work)
            ),
        );
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        assert_eq!(
            ok(object_id(&scratch, &work, &format!("refs/replace/{tip}"))),
            replacement,
            "the replace ref written during the fetch"
        );
        let Outcome::Merged { commit } = &report.outcome else {
            panic!("not merged: {:?}", report.outcome);
        };
        let listed = ok(git_ok(
            &scratch,
            &work,
            [
                "--no-replace-objects",
                "ls-tree",
                "-r",
                "--name-only",
                &commit.to_string(),
            ],
        ));
        let listed = String::from_utf8_lossy(&listed);
        assert!(listed.lines().any(|path| path == "b.txt"), "{listed}");
        assert!(
            !listed.lines().any(|path| path == "replaced.txt"),
            "{listed}"
        );
    }

    /// Commits, on a branch `replacement` from `workspace/dev`, the
    /// workspace tip's tree plus `path` = `content`, switches back to
    /// `workspace/dev` and makes every fetch write `refs/replace/<workspace
    /// tip>` to that commit. Returns the workspace tip, the replacement and
    /// the wrapper's marker.
    fn replace_tip_during_fetch(
        scratch: &Scratch,
        work: &Path,
        path: &str,
        content: &[u8],
    ) -> (ObjectId, ObjectId, PathBuf) {
        let tip = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        ok(git_ok(
            scratch,
            work,
            ["switch", "-q", "-c", "replacement", "workspace/dev"],
        ));
        ok(write(&work.join(path), content));
        ok(commit_all(scratch, work, "replacement", T0 + 2 * TICK));
        let replacement = ok(object_id(scratch, work, "refs/heads/replacement"));
        ok(git_ok(scratch, work, ["switch", "-q", "workspace/dev"]));
        let marker = during_fetch(
            scratch,
            work,
            &format!(
                "{} update-ref refs/replace/{tip} {replacement}",
                git_in(work)
            ),
        );
        (tip, replacement, marker)
    }

    #[test]
    fn replace_ref_written_during_the_fetch_does_not_dirty_the_worktree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-replace-status").expect("scratch");
        let work = workspace_repo(&scratch);
        let (tip, replacement, marker) =
            replace_tip_during_fetch(&scratch, &work, "extra.txt", b"extra\n");
        advance_source(&scratch);
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        assert_eq!(
            ok(object_id(&scratch, &work, &format!("refs/replace/{tip}"))),
            replacement,
            "the replace ref written during the fetch"
        );
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
    }

    #[test]
    fn replace_ref_written_during_the_fetch_does_not_hide_an_untracked_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-replace-untracked").expect("scratch");
        let work = workspace_repo(&scratch);
        let (tip, replacement, marker) = replace_tip_during_fetch(&scratch, &work, "b.txt", b"b\n");
        ok(write(&work.join("b.txt"), b"mine\n"));
        advance_source(&scratch);
        let (repo, git) = open(&scratch, &work);
        let result = run(&repo, &git);
        wrapper_ran(&marker);
        assert_eq!(
            ok(object_id(&scratch, &work, &format!("refs/replace/{tip}"))),
            replacement,
            "the replace ref written during the fetch"
        );
        match result {
            Ok(report) => assert_eq!(untracked_paths(report.outcome), vec![b"b.txt".to_vec()]),
            Err(err) => panic!("sync failed as {}: {err}", exit::classify(&err).kind),
        }
        untouched(&scratch, &work, "b.txt", &tip);
    }

    /// `workspace_repo` synced once (the record and its reflog entry
    /// written), then the source's develop commits `notes/todo.md` =
    /// `theirs`, which conflicts with the workspace's, and `work` gains the
    /// linked worktree `<root>/w2` on the new branch `other`. Returns `work`
    /// and `w2`.
    fn conflicting_advance_beside_w2(scratch: &Scratch) -> (PathBuf, PathBuf) {
        let work = workspace_repo(scratch);
        synced(scratch, &work);
        let source = scratch.root.join("source");
        ok(write(&source.join("notes/todo.md"), b"theirs\n"));
        ok(commit_all(scratch, &source, "theirs", T0 + 3 * TICK));
        let w2 = linked(
            scratch,
            &work,
            "w2",
            &["-b", "other"],
            Some("origin/develop"),
        );
        (work, w2)
    }

    /// A fake git that appends `<GIT_NO_REPLACE_OBJECTS or unset>\t<argv>`
    /// to `log` for each child wsx spawned, then runs the real git. git's
    /// own nested git calls inherit the exported marker and are not
    /// recorded.
    fn recording_git(scratch: &Scratch, log: &Path) -> testing::Env {
        let real = testing::sh_quote(&testing::real_git());
        testing::fake_git(
            scratch,
            &format!(
                "if [ -z \"${{SYNC_CHILD_RECORDED-}}\" ]; then\n\
                 printf '%s\\t%s\\n' \"${{GIT_NO_REPLACE_OBJECTS-unset}}\" \"$*\" >> {log}\n\
                 fi\n\
                 SYNC_CHILD_RECORDED=1\n\
                 export SYNC_CHILD_RECORDED\n\
                 exec {real} \"$@\"",
                log = testing::sh_quote(log),
            ),
        )
    }

    /// A blob written in `work`'s object store, as hex.
    fn blob_in(scratch: &Scratch, work: &Path) -> String {
        let content = scratch.root.join("blob.txt");
        ok(write(&content, b"blob\n"));
        let content = content
            .to_str()
            .unwrap_or_else(|| panic!("{} is not UTF-8", content.display()));
        let blob = ok(git_ok(scratch, work, ["hash-object", "-w", content]));
        String::from_utf8_lossy(&blob).trim_end().to_owned()
    }

    #[test]
    fn every_sync_git_child_runs_with_replace_objects_off() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-children-replace-off").expect("scratch");
        let (_, w2) = conflicting_advance_beside_w2(&scratch);
        let log = scratch.root.join("children.log");
        let (repo, _) = open(&scratch, &w2);
        let git = Git::for_repo(recording_git(&scratch, &log), &repo);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(
            matches!(
                report.outcome,
                Outcome::Refused(Refusal::MergeConflict { aborted: true, .. })
            ),
            "{:?}",
            report.outcome
        );
        let recorded = std::fs::read_to_string(&log)
            .unwrap_or_else(|err| panic!("read {}: {err}", log.display()));
        let children: Vec<(&str, String)> = recorded
            .lines()
            .map(|line| {
                let (value, argv) = line
                    .split_once('\t')
                    .unwrap_or_else(|| panic!("unrecorded line: {line}"));
                // Global options such as --no-replace-objects lead some argvs.
                let command: Vec<&str> = argv
                    .split(' ')
                    .skip_while(|word| word.starts_with("--"))
                    .collect();
                (value, command.join(" "))
            })
            .collect();
        for reached in ["merge --abort", "log -g", "update-ref"] {
            assert!(
                children.iter().any(|(_, argv)| argv.starts_with(reached)),
                "no git child ran {reached}: {recorded}"
            );
        }
        let without: Vec<&String> = children
            .iter()
            .filter(|(value, _)| *value != "1")
            .map(|(_, argv)| argv)
            .collect();
        assert!(
            without.is_empty(),
            "git children without GIT_NO_REPLACE_OBJECTS=1: {without:?}"
        );
    }

    #[test]
    fn replace_ref_of_the_workspace_tip_written_during_the_fetch_does_not_change_the_abort() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-replace-abort").expect("scratch");
        let (work, w2) = conflicting_advance_beside_w2(&scratch);
        let (tip, replacement, marker) =
            replace_tip_during_fetch(&scratch, &work, "poisoned.txt", b"poisoned\n");
        let (repo, git) = open(&scratch, &w2);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        wrapper_ran(&marker);
        assert!(
            matches!(
                report.outcome,
                Outcome::Refused(Refusal::MergeConflict { aborted: true, .. })
            ),
            "{:?}",
            report.outcome
        );
        assert_eq!(
            ok(object_id(&scratch, &work, &format!("refs/replace/{tip}"))),
            replacement,
            "the replace ref written during the fetch"
        );
        assert_eq!(pending_in(&scratch, &work, &w2), None, "the merge in work");
        let staged = ok(git_ok(&scratch, &work, ["ls-files", "--", "poisoned.txt"]));
        assert!(
            staged.is_empty(),
            "the abort staged poisoned.txt: {}",
            String::from_utf8_lossy(&staged)
        );
    }

    #[test]
    fn replace_ref_of_the_record_written_during_the_fetch_does_not_hide_the_rewrite() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-replace-record").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, t1) = interrupted_sync(&scratch, &work);
        let t2 = rewrite_source(&scratch, &t0);
        let blob = blob_in(&scratch, &work);
        let marker = during_fetch(
            &scratch,
            &work,
            &format!("{} update-ref refs/replace/{t0} {blob}", git_in(&work)),
        );
        let report = synced(&scratch, &work);
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::IntegrationRewritten {
                recorded: t1,
                tip: t2
            })
        );
        wrapper_ran(&marker);
        let replaced = ok(git_ok(
            &scratch,
            &work,
            ["rev-parse", "--verify", &format!("refs/replace/{t0}")],
        ));
        assert_eq!(
            String::from_utf8_lossy(&replaced).trim_end(),
            blob,
            "the replace ref written during the fetch"
        );
    }

    #[test]
    fn replace_ref_of_the_fetched_tip_written_during_the_fetch_does_not_stop_the_fast_forward() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-replace-fetched-tip").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let t1 = ok(object_id(
            &scratch,
            &scratch.root.join("source"),
            "refs/heads/develop",
        ));
        let blob = blob_in(&scratch, &work);
        let marker = during_fetch(
            &scratch,
            &work,
            &format!("{} update-ref refs/replace/{t1} {blob}", git_in(&work)),
        );
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        assert_eq!(
            report.local.map(|local| local.status),
            Some(LocalStatus::FastForwarded)
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            t1,
            "develop after the fast-forward"
        );
    }

    #[test]
    fn dirty_during_the_fetch_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-dirty-during-fetch").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let todo = testing::sh_quote(&work.join("notes/todo.md"));
        let marker = during_fetch(&scratch, &work, &format!("echo dirty > {todo}"));
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::DirtyWorktree {
                paths: vec![b"notes/todo.md".to_vec()]
            })
        );
        assert_eq!(
            report.integration.tip,
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
            "Report.integration.tip is not the fetched tip"
        );
        let lines = report::human(&report).diagnostics;
        assert!(
            lines.last().is_some_and(|line| {
                line.ends_with("origin/develop was fetched, but nothing was merged.")
            }),
            "{lines:?}"
        );
    }

    #[test]
    fn merge_started_during_the_fetch_is_left_alone() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-merge-during-fetch").expect("scratch");
        let work = workspace_repo(&scratch);
        side_branch(&scratch, &work);
        let side = ok(object_id(&scratch, &work, "refs/heads/side"));
        advance_source(&scratch);
        let marker = during_fetch(
            &scratch,
            &work,
            &format!("{} merge --no-edit side || true", git_in(&work)),
        );
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::OperationInProgress {
                operation: git::PendingOperation::Merge
            })
        );
        assert_eq!(ok(object_id(&scratch, &work, "MERGE_HEAD")), side);
    }

    /// Writes the reference-transaction hook in the common hooks directory
    /// of `work`'s repository: on its first call in `state` whose stdin
    /// names `name`, it creates `<scratch root>/<marker>`, drops git's
    /// repo-local variables and runs `action` (`/bin/sh`, stdout sent to
    /// stderr). Returns the marker.
    fn on_ref_transaction(
        scratch: &Scratch,
        work: &Path,
        state: &str,
        name: &str,
        marker: &str,
        action: &str,
    ) -> PathBuf {
        let (repo, _) = open(scratch, work);
        let marker = scratch.root.join(marker);
        executable(
            &repo.common_dir().join("hooks/reference-transaction"),
            &format!(
                "#!/bin/sh\n\
                 input=$(cat)\n\
                 [ \"$1\" = {state} ] || exit 0\n\
                 [ -e {quoted} ] && exit 0\n\
                 printf '%s\\n' \"$input\" | grep -q -- ' {name}$' || exit 0\n\
                 : > {quoted}\n\
                 unset $(git rev-parse --local-env-vars)\n\
                 {{\n{action}\n}} >&2\n\
                 exit 0\n",
                quoted = testing::sh_quote(&marker),
            ),
        );
        marker
    }

    /// The first line `report::human` gives for `report`.
    fn first_diagnostic(report: &Report) -> String {
        report::human(report)
            .diagnostics
            .first()
            .cloned()
            .unwrap_or_else(|| panic!("no diagnostic for {:?}", report.outcome))
    }

    #[test]
    fn branch_switched_during_the_fast_forward_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-switch-during-ff").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let marker = on_ref_transaction(
            &scratch,
            &work,
            "committed",
            "refs/heads/develop",
            "ff-marker",
            &format!("{} switch -q -c elsewhere", git_in(&work)),
        );
        let report = synced(&scratch, &work);
        assert!(marker.exists(), "the hook never switched the branch");
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/elsewhere")),
            before,
            "refs/heads/elsewhere moved"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
            "develop is not at the integration tip"
        );
        assert!(!exists(&scratch, &work, RECORD), "the record was written");
        assert_eq!(report.outcome, Outcome::Refused(Refusal::NotCheckedOut));
        assert_eq!(
            report.local.as_ref().map(|local| &local.status),
            Some(&LocalStatus::FastForwarded)
        );
        let first = first_diagnostic(&report);
        assert!(
            first.ends_with(
                "origin/develop was fetched and develop fast-forwarded to it, but nothing was \
                 merged."
            ),
            "{first}"
        );
    }

    #[test]
    fn commit_during_the_fetch_is_merged_on_the_fresh_tip() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-commit-during-fetch").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let late_id = scratch.root.join("late-id");
        let git = git_in(&work);
        let marker = during_fetch(
            &scratch,
            &work,
            &format!(
                "echo late > {late} && {git} add notes/late.md && {git} commit -q -m late && \
                 {git} rev-parse HEAD > {late_id}",
                late = testing::sh_quote(&work.join("notes/late.md")),
                late_id = testing::sh_quote(&late_id),
            ),
        );
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        let late = std::fs::read_to_string(&late_id)
            .unwrap_or_else(|err| panic!("read {}: {err}", late_id.display()));
        let late = ok(object_id(&scratch, &work, late.trim_end()));
        let Outcome::Merged { commit } = &report.outcome else {
            panic!("not merged: {:?}", report.outcome);
        };
        assert_eq!(
            ok(object_id(&scratch, &work, &format!("{commit}^1"))),
            late,
            "the merge's first parent"
        );
        assert_eq!(report.previous_tip, late, "Report.previous_tip");
    }

    #[test]
    fn record_moved_during_the_fetch_is_judged_fresh() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-record-during-fetch").expect("scratch");
        let work = workspace_repo(&scratch);
        synced(&scratch, &work);
        let recorded = ok(object_id(&scratch, &work, RECORD));
        side_branch(&scratch, &work);
        let side = ok(object_id(&scratch, &work, "refs/heads/side"));
        advance_source(&scratch);
        let before = branch_tips(&scratch, &work);
        let marker = during_fetch(
            &scratch,
            &work,
            &format!("{} update-ref {RECORD} {side} {recorded}", git_in(&work)),
        );
        let report = synced(&scratch, &work);
        wrapper_ran(&marker);
        let tip = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::IntegrationRewritten {
                recorded: side,
                tip
            })
        );
        assert_eq!(
            branch_tips(&scratch, &work),
            before,
            "develop and workspace/dev moved"
        );
    }

    #[test]
    fn branch_switched_after_the_holder_checks_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-switch-after-checks").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let armed = scratch.root.join("armed");
        let switched = scratch.root.join("switched");
        on_ref_transaction(
            &scratch,
            &work,
            "committed",
            "refs/heads/develop",
            "armed",
            "true",
        );
        let real = testing::sh_quote(&testing::real_git());
        let body = format!(
            "if [ \"$1\" = --no-replace-objects ] && [ \"$2\" = --no-optional-locks ] \
             && [ \"$3\" = status ] && [ -e {armed} ] \
             && [ ! -e {switched} ]; then\n\
             : > {switched}\n\
             (unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR \
             GIT_OBJECT_DIRECTORY\n\
             {real} -C {work} update-ref refs/heads/elsewhere refs/heads/workspace/dev && \
             {real} -C {work} symbolic-ref HEAD refs/heads/elsewhere) >&2\n\
             fi\n\
             exec {real} \"$@\"",
            armed = testing::sh_quote(&armed),
            switched = testing::sh_quote(&switched),
            work = testing::sh_quote(&work),
        );
        let (repo, _) = open(&scratch, &work);
        let git = Git::for_repo(testing::fake_git(&scratch, &body), &repo);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(
            switched.exists(),
            "the git wrapper did not switch the branch"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/elsewhere")),
            before,
            "refs/heads/elsewhere moved"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
        assert!(!exists(&scratch, &work, RECORD), "the record was written");
        assert_eq!(report.outcome, Outcome::Refused(Refusal::NotCheckedOut));
        assert_eq!(
            report.local.map(|local| local.status),
            Some(LocalStatus::FastForwarded)
        );
    }

    #[test]
    fn commit_and_switch_after_the_holder_checks_reports_the_fresh_tip() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-commit-switch-after-checks").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let armed = scratch.root.join("armed");
        let switched = scratch.root.join("switched");
        let late_id = scratch.root.join("late-id");
        on_ref_transaction(
            &scratch,
            &work,
            "committed",
            "refs/heads/develop",
            "armed",
            "true",
        );
        let real = testing::sh_quote(&testing::real_git());
        let body = format!(
            "if [ \"$1\" = --no-replace-objects ] && [ \"$2\" = --no-optional-locks ] \
             && [ \"$3\" = status ] && [ -e {armed} ] \
             && [ ! -e {switched} ]; then\n\
             : > {switched}\n\
             (unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR \
             GIT_OBJECT_DIRECTORY\n\
             new=$({real} -C {work} -c user.name=wsx-test -c user.email=wsx-test@example.invalid \
             commit-tree --no-gpg-sign -p refs/heads/workspace/dev -m late \
             'refs/heads/workspace/dev^{{tree}}') && \
             {real} -C {work} update-ref refs/heads/workspace/dev \"$new\" && \
             {real} -C {work} update-ref refs/heads/elsewhere \"$new\" && \
             {real} -C {work} symbolic-ref HEAD refs/heads/elsewhere && \
             printf '%s\\n' \"$new\" > {late_id}) >&2\n\
             fi\n\
             exec {real} \"$@\"",
            armed = testing::sh_quote(&armed),
            switched = testing::sh_quote(&switched),
            late_id = testing::sh_quote(&late_id),
            work = testing::sh_quote(&work),
        );
        let (repo, _) = open(&scratch, &work);
        let git = Git::for_repo(testing::fake_git(&scratch, &body), &repo);
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        let late = std::fs::read_to_string(&late_id)
            .unwrap_or_else(|err| panic!("read {}: {err}", late_id.display()));
        let late = ok(object_id(&scratch, &work, late.trim_end()));
        assert_eq!(report.outcome, Outcome::Refused(Refusal::NotCheckedOut));
        assert_eq!(report.previous_tip, late, "Report.previous_tip");
    }

    #[test]
    fn worktree_directory_under_a_file_is_an_io_error() {
        let scratch = Scratch::new("sync-dir-under-file").expect("scratch");
        let file = scratch.root.join("file");
        ok(write(&file, b""));
        match worktree_dir_exists(&file.join("worktree")) {
            Err(git::Error::Io { .. }) => {}
            other => panic!("worktree_dir_exists: {other:?}"),
        }
    }

    #[test]
    fn sibling_record_name_does_not_lie_inside() {
        assert!(!lies_inside(
            b"refs/wsx/synced/workspace/dev",
            b"refs/wsx/synced/workspace/old"
        ));
    }

    #[test]
    fn integration_branch_checked_out_during_the_record_probe_is_not_moved() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-checkout-during-probe").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let develop = ok(object_id(&scratch, &work, "refs/heads/develop"));
        let late = scratch.root.join("late");
        let marker = on_ref_transaction(
            &scratch,
            &work,
            "aborted",
            RECORD,
            "probe-marker",
            &format!(
                "{} worktree add -q {} develop",
                git_in(&work),
                testing::sh_quote(&late)
            ),
        );
        let report = synced(&scratch, &work);
        assert!(marker.exists(), "the hook never added the worktree");
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            develop,
            "refs/heads/develop moved"
        );
        assert_eq!(
            ok(git_ok(&scratch, &late, ["status", "--porcelain"])),
            b"",
            "the late checkout is not clean"
        );
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
        assert_eq!(
            report.local.map(|local| local.status),
            Some(LocalStatus::StaleCheckedOut { worktree: late })
        );
    }

    #[test]
    fn refusal_without_a_base_remote_says_nothing_was_fetched() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-no-remote-refusal").expect("scratch");
        let work = workspace_repo(&scratch);
        ok(git_ok(&scratch, &work, ["remote", "remove", "origin"]));
        let tree = ok(object_id(&scratch, &work, "refs/heads/develop^{tree}"));
        let advanced = ok(git_ok(
            &scratch,
            &work,
            [
                "commit-tree",
                &tree.to_string(),
                "-p",
                "refs/heads/develop",
                "-m",
                "advance",
            ],
        ));
        let advanced = String::from_utf8(advanced).expect("commit-tree prints hex");
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", "refs/heads/develop", advanced.trim_end()],
        ));
        let (repo, git) = open(&scratch, &work);
        let model = model::resolve(&repo, &git)
            .and_then(|model| model.require())
            .unwrap_or_else(|err| panic!("the fixture's model: {err}"));
        assert_eq!(model.base_remote, None, "the fixture has a base remote");
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let marker = on_ref_transaction(
            &scratch,
            &work,
            "aborted",
            RECORD,
            "probe-marker",
            &format!("{} switch -q -c elsewhere", git_in(&work)),
        );
        let report = run(&repo, &git).unwrap_or_else(|err| panic!("sync: {err}"));
        assert!(marker.exists(), "the hook never switched the branch");
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
        assert_eq!(report.outcome, Outcome::Refused(Refusal::NotCheckedOut));
        assert!(!report.fetched, "the report says something was fetched");
        let first = first_diagnostic(&report);
        assert!(first.ends_with("nothing was fetched or merged."), "{first}");
    }

    /// `refs/heads/workspace/dev`.
    const WORKSPACE_REF: &[u8] = b"refs/heads/workspace/dev";

    /// A workspace repository whose `origin/develop` has advanced and been
    /// fetched: the workspace tip and the integration tip.
    fn fetched_ahead(scratch: &Scratch) -> (PathBuf, ObjectId, ObjectId) {
        let work = workspace_repo(scratch);
        advance_source(scratch);
        ok(git_ok(scratch, &work, ["fetch", "-q", "origin"]));
        let previous = ok(object_id(scratch, &work, "refs/heads/workspace/dev"));
        let tip = ok(object_id(scratch, &work, "refs/remotes/origin/develop"));
        (work, previous, tip)
    }

    /// `verified_merge` in `work` for the merge of `tip` on `previous`.
    fn verify(
        scratch: &Scratch,
        work: &Path,
        previous: &ObjectId,
        tip: &ObjectId,
    ) -> Result<ObjectId, git::Error> {
        let (repo, git) = open(scratch, work);
        verified_merge(&repo, &git, work, WORKSPACE_REF, previous, tip)
    }

    /// The Display of a `MergeUnverified`, failing on anything else.
    fn unverified(result: Result<ObjectId, git::Error>) -> String {
        match result {
            Err(err @ git::Error::MergeUnverified { .. }) => err.to_string(),
            other => panic!("verified_merge: {other:?}"),
        }
    }

    #[test]
    fn verified_merge_accepts_its_own_merge() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-verified-own").expect("scratch");
        let (work, previous, tip) = fetched_ahead(&scratch);
        let (repo, git) = open(&scratch, &work);
        let message = merge_message(b"develop", b"workspace/dev");
        let output = repo
            .merge_in(&git, &work, b"workspace/dev", &message, &tip)
            .unwrap_or_else(|err| panic!("merge_in: {err}"));
        assert!(output.status.success(), "merge_in: {output:?}");
        let merged = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        assert_eq!(
            verify(&scratch, &work, &previous, &tip).unwrap_or_else(|err| panic!("{err}")),
            merged
        );
    }

    #[test]
    fn verified_merge_refuses_a_branch_that_did_not_move() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-verified-unmoved").expect("scratch");
        let (work, previous, tip) = fetched_ahead(&scratch);
        let shown = unverified(verify(&scratch, &work, &previous, &tip));
        assert!(shown.contains("is still at"), "{shown}");
    }

    #[test]
    fn verified_merge_refuses_other_parents() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-verified-other").expect("scratch");
        let (work, previous, tip) = fetched_ahead(&scratch);
        let tree = ok(object_id(&scratch, &work, "refs/heads/develop^{tree}"));
        let other = ok(git_ok(
            &scratch,
            &work,
            [
                "commit-tree",
                &tree.to_string(),
                "-p",
                "refs/heads/develop",
                "-m",
                "other",
            ],
        ));
        let other = String::from_utf8(other).expect("commit-tree prints hex");
        let other = ok(object_id(&scratch, &work, other.trim_end()));
        assert_ne!(other, tip, "the fixture's other commit is the tip");
        ok(git_ok(
            &scratch,
            &work,
            ["merge", "-q", "--no-edit", &other.to_string()],
        ));
        let shown = unverified(verify(&scratch, &work, &previous, &tip));
        assert!(shown.contains(&other.to_string()), "{shown}");
    }

    #[test]
    fn verified_merge_refuses_an_absent_workspace_branch() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-verified-absent").expect("scratch");
        let (work, previous, tip) = fetched_ahead(&scratch);
        ok(git_ok(&scratch, &work, ["switch", "-q", "-c", "other"]));
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "-q", "-D", "workspace/dev"],
        ));
        let shown = unverified(verify(&scratch, &work, &previous, &tip));
        assert!(shown.contains("no longer exists"), "{shown}");
    }

    #[test]
    fn branch_moved_back_after_the_merge_is_unverified() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-moved-back").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let (repo, _) = open(&scratch, &work);
        let marker = scratch.root.join("post-merge-ran");
        executable(
            &repo.common_dir().join("hooks/post-merge"),
            &format!(
                "#!/bin/sh\n\
                 [ -e {marker} ] && exit 0\n\
                 : > {marker}\n\
                 unset $(git rev-parse --local-env-vars)\n\
                 git -C {work} update-ref refs/heads/workspace/dev HEAD^1 HEAD >&2\n\
                 exit 0\n",
                marker = testing::sh_quote(&marker),
                work = testing::sh_quote(&work),
            ),
        );
        let err = refused(&scratch, &work);
        assert!(marker.exists(), "the post-merge hook did not run");
        assert_eq!(exit::classify(&err).kind, "merge_unverified", "{err}");
        assert!(err.to_string().contains("is still at"), "{err}");
        assert!(!exists(&scratch, &work, RECORD), "the record was written");
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
    }

    #[test]
    fn unreadable_merge_is_merge_unverified() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-unreadable-merge").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let tip = ok(object_id(
            &scratch,
            &scratch.root.join("source"),
            "refs/heads/develop",
        ));
        executable(
            &hook_path(&scratch, &work).with_file_name("post-merge"),
            &format!(
                "#!/bin/sh\n\
                 unset $(git rev-parse --local-env-vars)\n\
                 head=$(git -C {work} rev-parse HEAD) || exit 1\n\
                 fan=$(printf '%s' \"$head\" | cut -c1-2)\n\
                 rest=$(printf '%s' \"$head\" | cut -c3-)\n\
                 loose=$(git -C {work} rev-parse --path-format=absolute \
                 --git-path \"objects/$fan/$rest\") || exit 1\n\
                 rm -f \"$loose\"\n\
                 exit 0\n",
                work = testing::sh_quote(&work),
            ),
        );
        let err = refused(&scratch, &work);
        let head = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let present = ok(testing::git(
            &scratch,
            &work,
            ["cat-file", "-e", &head.to_string()],
        ));
        assert!(
            !present.status.success(),
            "the post-merge hook did not delete the merge commit"
        );
        assert_eq!(exit::classify(&err).kind, "merge_unverified", "{err}");
        let shown = err.to_string();
        assert!(
            shown.contains("wsx could not read what the merge left: "),
            "{shown}"
        );
        assert!(
            shown.contains(&format!(
                "(wsx had fast-forwarded develop to {tip} before the merge)"
            )),
            "{shown}"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            tip,
            "develop was not fast-forwarded"
        );
        assert!(!exists(&scratch, &work, RECORD), "the record was written");
    }

    /// The sync lock of `work`'s repository, `<git common dir>/wsx/sync.lock`.
    fn sync_lock(scratch: &Scratch, work: &Path) -> PathBuf {
        let (repo, _) = open(scratch, work);
        repo.common_dir().join("wsx/sync.lock")
    }

    /// Opens the sync lock of `work`'s repository, creating it, and takes it
    /// without waiting, panicking when it is not taken. Returns its path and
    /// the file holding it.
    fn hold_lock(scratch: &Scratch, work: &Path) -> (PathBuf, std::fs::File) {
        let lock = sync_lock(scratch, work);
        if let Some(parent) = lock.parent() {
            std::fs::create_dir_all(parent)
                .unwrap_or_else(|err| panic!("create {}: {err}", parent.display()));
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&lock)
            .unwrap_or_else(|err| panic!("open {}: {err}", lock.display()));
        file.try_lock()
            .unwrap_or_else(|err| panic!("lock {}: {err}", lock.display()));
        (lock, file)
    }

    #[test]
    fn held_lock_refuses_a_second_sync() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-held-lock").expect("scratch");
        let work = workspace_repo(&scratch);
        synced(&scratch, &work);
        let recorded = ok(object_id(&scratch, &work, RECORD));
        advance_source(&scratch);
        let tracking = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        let before = branch_tips(&scratch, &work);
        let (lock, _held) = hold_lock(&scratch, &work);
        let report = synced(&scratch, &work);
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::SyncInProgress { lock })
        );
        assert!(!report.fetched, "Report.fetched");
        assert_eq!(report.previous_record, Some(recorded.clone()));
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/remotes/origin/develop")),
            tracking,
            "refs/remotes/origin/develop moved"
        );
        assert_eq!(
            branch_tips(&scratch, &work),
            before,
            "develop and workspace/dev moved"
        );
        assert_eq!(
            ok(object_id(&scratch, &work, RECORD)),
            recorded,
            "the record moved"
        );
    }

    #[test]
    fn one_sync_alone_takes_and_releases_the_lock() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-lock-alone").expect("scratch");
        let work = workspace_repo(&scratch);
        advance_source(&scratch);
        let report = synced(&scratch, &work);
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
        let lock = sync_lock(&scratch, &work);
        assert!(lock.exists(), "{} does not exist", lock.display());
        let (_, _held) = hold_lock(&scratch, &work);
    }

    /// The reference-transaction hook git runs in `work`: the path `git
    /// rev-parse --git-path hooks/reference-transaction` names there.
    fn hook_path(scratch: &Scratch, work: &Path) -> PathBuf {
        let hook = ok(git_ok(
            scratch,
            work,
            [
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                "hooks/reference-transaction",
            ],
        ));
        let hook = String::from_utf8(hook).expect("a UTF-8 hook path");
        PathBuf::from(hook.trim_end())
    }

    /// Writes `script` as the reference-transaction hook git runs in `work`
    /// (`hook_path`).
    fn ref_hook(scratch: &Scratch, work: &Path, script: &str) {
        executable(&hook_path(scratch, work), script);
    }

    #[test]
    fn merge_uses_the_tip_its_own_fetch_wrote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-fetched-tip").expect("scratch");
        let work = workspace_repo(&scratch);
        let before = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        advance_source(&scratch);
        let tip = ok(object_id(
            &scratch,
            &scratch.root.join("source"),
            "refs/heads/develop",
        ));
        let marker = scratch.root.join("moved-back");
        ref_hook(
            &scratch,
            &work,
            &format!(
                "#!/bin/sh\n\
                 [ \"$1\" = committed ] && [ ! -e {marker} ] || {{ cat >/dev/null; exit 0; }}\n\
                 while read -r old new ref; do\n\
                 \x20 if [ \"$ref\" = refs/remotes/origin/develop ] && [ ! -e {marker} ]; then\n\
                 \x20   : > {marker}\n\
                 \x20   git update-ref refs/remotes/origin/develop \"$old\" || exit 1\n\
                 \x20 fi\n\
                 done\n",
                marker = testing::sh_quote(&marker)
            ),
        );
        let report = synced(&scratch, &work);
        assert!(
            marker.exists()
                && ok(object_id(&scratch, &work, "refs/remotes/origin/develop")) == before,
            "the hook did not move the tracking ref back"
        );
        let Outcome::Merged { commit } = &report.outcome else {
            panic!("not merged: {:?}", report.outcome);
        };
        assert_eq!(
            ok(object_id(&scratch, &work, &format!("{commit}^2"))),
            tip,
            "the merge's second parent"
        );
        assert_eq!(report.integration.tip, tip, "Report.integration.tip");
        assert_eq!(ok(object_id(&scratch, &work, RECORD)), tip, "the record");
    }

    /// A child process that is killed and reaped when this is dropped, every
    /// error ignored; `release`, when given, is written first, so an
    /// upload-pack wrapper the child's fetch left polling for it proceeds at
    /// once.
    struct KillOnDrop {
        child: std::process::Child,
        release: Option<PathBuf>,
    }

    impl Drop for KillOnDrop {
        fn drop(&mut self) {
            if let Some(release) = &self.release {
                let _ = std::fs::write(release, b"");
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    /// The variable naming the repository `lock_holder_child` syncs.
    const HOLDER_REPO: &str = "WSX_TEST_LOCK_HOLDER_REPO";

    /// How long `lock_left_by_a_killed_run_is_released` waits for its child
    /// to reach the fetch.
    const HOLDER_DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

    /// `/bin/sh` that waits, 300 polls of 0.1 s at most, until `condition`
    /// holds, and exits 1 past that.
    fn wait_until(condition: &str) -> String {
        format!(
            "i=0; until {condition}; do i=$((i + 1)); [ \"$i\" -le 300 ] || exit 1; sleep 0.1; \
             done"
        )
    }

    #[test]
    fn lock_left_by_a_killed_run_is_released() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-killed-holder").expect("scratch");
        let work = workspace_repo(&scratch);
        let source = scratch.root.join("source");
        advance_source(&scratch);
        let first = ok(object_id(&scratch, &source, "refs/heads/develop"));
        let writes = scratch.root.join("tracking-writes");
        ref_hook(
            &scratch,
            &work,
            &format!(
                "#!/bin/sh\n\
                 [ \"$1\" = committed ] || {{ cat >/dev/null; exit 0; }}\n\
                 grep ' refs/remotes/origin/develop$' >> {writes}\n\
                 exit 0\n",
                writes = testing::sh_quote(&writes)
            ),
        );
        let (ready, release) = (scratch.root.join("ready"), scratch.root.join("release"));
        let (ready_q, release_q, writes_q) = (
            testing::sh_quote(&ready),
            testing::sh_quote(&release),
            testing::sh_quote(&writes),
        );
        during_fetch(
            &scratch,
            &work,
            &format!(
                "if [ \"$N\" = 1 ]; then\n\
                 : > {ready_q}\n\
                 {wait_release}\n\
                 else\n\
                 : > {release_q}\n\
                 {wait_write}\n\
                 git -C {source} commit -q --allow-empty -m second\n\
                 fi",
                wait_release = wait_until(&format!("[ -e {release_q} ]")),
                wait_write = wait_until(&format!(
                    "[ -e {writes_q} ] && [ \"$(wc -l < {writes_q})\" -ge 1 ]"
                )),
                source = testing::sh_quote(&source),
            ),
        );
        let mut env = scratch.env.clone();
        env.push((HOLDER_REPO.into(), work.clone().into()));
        let child = testing::spawn_child("sync::tests::lock_holder_child", &env, &work)
            .unwrap_or_else(|err| panic!("{err}"));
        let mut holder = KillOnDrop {
            child,
            release: Some(release.clone()),
        };
        let started = std::time::Instant::now();
        while !ready.exists() {
            if let Ok(Some(status)) = holder.child.try_wait() {
                panic!("the lock holder exited before its fetch: {status}");
            }
            assert!(
                started.elapsed() < HOLDER_DEADLINE,
                "the lock holder never reached its fetch"
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let lock = sync_lock(&scratch, &work);
        let probe = std::fs::OpenOptions::new()
            .write(true)
            .open(&lock)
            .unwrap_or_else(|err| panic!("open {}: {err}", lock.display()));
        assert!(
            matches!(probe.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
            "the lock holder does not hold {}",
            lock.display()
        );
        drop(probe);
        holder.child.kill().expect("kill the lock holder");
        holder.child.wait().expect("reap the lock holder");
        let report = synced(&scratch, &work);
        let second = ok(object_id(&scratch, &source, "refs/heads/develop"));
        let Outcome::Merged { commit } = &report.outcome else {
            panic!("not merged: {:?}", report.outcome);
        };
        assert_eq!(
            ok(object_id(&scratch, &work, &format!("{commit}^2"))),
            second,
            "the merge's second parent"
        );
        assert_eq!(report.integration.tip, second, "Report.integration.tip");
        assert_eq!(ok(object_id(&scratch, &work, RECORD)), second, "the record");
        let written = std::fs::read_to_string(&writes)
            .unwrap_or_else(|err| panic!("read {}: {err}", writes.display()));
        let new_ids: Vec<&str> = written
            .lines()
            .map(|line| line.split(' ').nth(1).unwrap_or(line))
            .collect();
        assert_eq!(
            new_ids,
            [first.to_string(), second.to_string()],
            "the tracking ref's writes, in order: {written}"
        );
    }

    /// Syncs the repository `HOLDER_REPO` names, as the child
    /// `lock_left_by_a_killed_run_is_released` kills during its fetch.
    #[test]
    #[ignore = "child half of lock_left_by_a_killed_run_is_released; runs only when re-executed"]
    fn lock_holder_child() {
        let Some(work) = std::env::var_os(HOLDER_REPO) else {
            return;
        };
        let repo = Repo::discover(Path::new(&work))
            .unwrap_or_else(|err| panic!("discover {}: {err}", work.display()));
        let env: testing::Env = std::env::vars_os()
            .filter(|(key, _)| key != HOLDER_REPO)
            .collect();
        let git = Git::for_repo(env, &repo);
        let _ = run(&repo, &git);
    }

    /// Installs a reference-transaction hook in `work` that rejects the
    /// second prepared transaction naming the record (07-04's probe is the
    /// first, the record write the second) and counts each one, a line per
    /// prepare, in the file it returns.
    fn reject_second_record_write(scratch: &Scratch, work: &Path) -> PathBuf {
        let count = scratch.root.join("record-prepares");
        let prepares = testing::sh_quote(&count);
        ref_hook(
            scratch,
            work,
            &format!(
                "#!/bin/sh\n\
                 input=$(cat)\n\
                 [ \"$1\" = prepared ] || exit 0\n\
                 printf '%s\\n' \"$input\" | grep -q ' {RECORD}$' || exit 0\n\
                 echo prepared >> {prepares}\n\
                 [ \"$(wc -l < {prepares})\" -eq 2 ] && exit 1\n\
                 exit 0\n"
            ),
        );
        count
    }

    /// Builds the state a sync killed between its merge and its record write
    /// leaves in `work`: a first sync records T0; the source's develop
    /// advances to T1; `reject_second_record_write` makes the next sync
    /// fast-forward develop, merge T1 and then fail with
    /// `record_not_written`, saying the merge stands. Removes the hook and
    /// returns (T0, T1).
    fn interrupted_sync(scratch: &Scratch, work: &Path) -> (ObjectId, ObjectId) {
        synced(scratch, work);
        let t0 = ok(object_id(scratch, work, "refs/remotes/origin/develop"));
        assert_eq!(ok(object_id(scratch, work, RECORD)), t0, "the first record");
        advance_source(scratch);
        let t1 = ok(object_id(
            scratch,
            &scratch.root.join("source"),
            "refs/heads/develop",
        ));
        let previous = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        reject_second_record_write(scratch, work);
        let err = refused(scratch, work);
        assert_eq!(
            ok(object_id(scratch, work, "refs/heads/develop")),
            t1,
            "the interrupted run did not fast-forward develop"
        );
        assert_eq!(exit::classify(&err).kind, "record_not_written", "{err}");
        let shown = err.to_string();
        assert!(
            shown.contains("The merge stands; run wsx sync again to record it."),
            "{shown}"
        );
        assert!(shown.contains(&t1.to_string()), "{shown}");
        assert!(
            shown.contains(&format!("wsx also fast-forwarded develop to {t1}")),
            "{shown}"
        );
        let (repo, git) = open(scratch, work);
        let head = ok(object_id(scratch, work, "refs/heads/workspace/dev"));
        let parents = repo
            .commit_parents(&git, &head)
            .unwrap_or_else(|err| panic!("commit_parents: {err}"));
        assert!(
            parents == [previous, t1.clone()] && ok(object_id(scratch, work, RECORD)) == t0,
            "the interrupted run did not leave its merge without its record"
        );
        std::fs::remove_file(hook_path(scratch, work))
            .unwrap_or_else(|err| panic!("remove the hook: {err}"));
        (t0, t1)
    }

    #[test]
    fn record_write_failure_after_a_merge_is_record_not_written() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-record-after-merge").expect("scratch");
        let work = workspace_repo(&scratch);
        interrupted_sync(&scratch, &work);
    }

    #[test]
    fn record_write_failure_when_up_to_date_is_record_not_written() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-record-up-to-date").expect("scratch");
        let work = workspace_repo(&scratch);
        let tip = ok(object_id(&scratch, &work, "refs/remotes/origin/develop"));
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/develop")),
            tip,
            "develop is not at origin/develop before the run"
        );
        let before = ok(object_id(&scratch, &work, "refs/heads/workspace/dev"));
        let count = reject_second_record_write(&scratch, &work);
        let err = refused(&scratch, &work);
        let prepares = std::fs::read_to_string(&count)
            .unwrap_or_else(|err| panic!("read {}: {err}", count.display()));
        assert_eq!(prepares.lines().count(), 2, "the prepares the hook saw");
        assert_eq!(exit::classify(&err).kind, "record_not_written", "{err}");
        let shown = err.to_string();
        assert!(
            shown.contains("Nothing was merged; run wsx sync again to record it."),
            "{shown}"
        );
        assert!(!shown.contains("fast-forwarded"), "{shown}");
        assert!(!exists(&scratch, &work, RECORD), "the record was written");
        assert_eq!(
            ok(object_id(&scratch, &work, "refs/heads/workspace/dev")),
            before,
            "workspace/dev moved"
        );
    }

    /// The source's develop reset to `base`.
    fn roll_back_source(scratch: &Scratch, base: &ObjectId) {
        let source = scratch.root.join("source");
        ok(git_ok(
            scratch,
            &source,
            ["reset", "-q", "--hard", &base.to_string()],
        ));
    }

    /// The source's develop reset to `base` and given one new commit, which
    /// it returns.
    fn rewrite_source(scratch: &Scratch, base: &ObjectId) -> ObjectId {
        let source = scratch.root.join("source");
        roll_back_source(scratch, base);
        ok(write(&source.join("c.txt"), b"c\n"));
        ok(commit_all(scratch, &source, "rewrite", T0 + 3 * TICK));
        ok(object_id(scratch, &source, "refs/heads/develop"))
    }

    /// The source's develop gains `d.txt`; returns its new tip.
    fn advance_source_again(scratch: &Scratch) -> ObjectId {
        let source = scratch.root.join("source");
        ok(write(&source.join("d.txt"), b"d\n"));
        ok(commit_all(scratch, &source, "advance again", T0 + 4 * TICK));
        ok(object_id(scratch, &source, "refs/heads/develop"))
    }

    /// The second parent of `report`'s merge in `work`, panicking unless it
    /// merged.
    fn merged_second_parent(scratch: &Scratch, work: &Path, report: &Report) -> ObjectId {
        let Outcome::Merged { commit } = &report.outcome else {
            panic!("not merged: {:?}", report.outcome);
        };
        ok(object_id(scratch, work, &format!("{commit}^2")))
    }

    #[test]
    fn interrupted_sync_then_a_rewrite_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-interrupted-rewrite").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, t1) = interrupted_sync(&scratch, &work);
        let t2 = rewrite_source(&scratch, &t0);
        let before = branch_tips(&scratch, &work);
        let report = synced(&scratch, &work);
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::IntegrationRewritten {
                recorded: t1,
                tip: t2.clone()
            })
        );
        assert_eq!(
            report.integration.tip, t2,
            "Report.integration.tip is not the fetched tip"
        );
        assert_eq!(
            branch_tips(&scratch, &work),
            before,
            "develop and workspace/dev moved"
        );
        assert_eq!(ok(object_id(&scratch, &work, RECORD)), t0, "the record");
    }

    #[test]
    fn interrupted_sync_then_an_ordinary_advance_merges() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-interrupted-advance").expect("scratch");
        let work = workspace_repo(&scratch);
        interrupted_sync(&scratch, &work);
        let t3 = advance_source_again(&scratch);
        let report = synced(&scratch, &work);
        assert_eq!(merged_second_parent(&scratch, &work, &report), t3);
        assert_eq!(ok(object_id(&scratch, &work, RECORD)), t3, "the record");
    }

    #[test]
    fn override_after_an_interrupted_sync_merges() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-interrupted-override").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, _) = interrupted_sync(&scratch, &work);
        let t2 = rewrite_source(&scratch, &t0);
        let refusal = synced(&scratch, &work).outcome;
        assert!(
            matches!(
                refusal,
                Outcome::Refused(Refusal::IntegrationRewritten { .. })
            ),
            "the run before the override: {refusal:?}"
        );
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", RECORD, &t2.to_string()],
        ));
        let report = synced(&scratch, &work);
        assert_eq!(merged_second_parent(&scratch, &work, &report), t2);
        assert_eq!(ok(object_id(&scratch, &work, RECORD)), t2, "the record");
    }

    /// Builds the state a rollback of the integration branch to an ancestor
    /// leaves in `work`: a first sync records T0; the source's develop
    /// advances to T1, which the next sync merges and records; the source's
    /// develop is reset to T0, and the next sync refuses it as a rewrite.
    /// Returns (T0, T1).
    fn rolled_back_to_an_ancestor(scratch: &Scratch, work: &Path) -> (ObjectId, ObjectId) {
        synced(scratch, work);
        let t0 = ok(object_id(scratch, work, "refs/remotes/origin/develop"));
        assert_eq!(ok(object_id(scratch, work, RECORD)), t0, "the first record");
        advance_source(scratch);
        let t1 = ok(object_id(
            scratch,
            &scratch.root.join("source"),
            "refs/heads/develop",
        ));
        let report = synced(scratch, work);
        assert_eq!(merged_second_parent(scratch, work, &report), t1);
        assert_eq!(
            ok(object_id(scratch, work, RECORD)),
            t1,
            "the second record"
        );
        roll_back_source(scratch, &t0);
        assert_eq!(
            synced(scratch, work).outcome,
            Outcome::Refused(Refusal::IntegrationRewritten {
                recorded: t1.clone(),
                tip: t0.clone()
            }),
            "the run before the override"
        );
        (t0, t1)
    }

    #[test]
    fn override_to_an_ancestor_unblocks_sync() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-override-ancestor").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, _) = rolled_back_to_an_ancestor(&scratch, &work);
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", RECORD, &t0.to_string()],
        ));
        assert_eq!(synced(&scratch, &work).outcome, Outcome::UpToDate);
        assert_eq!(ok(object_id(&scratch, &work, RECORD)), t0, "the record");
    }

    #[test]
    fn override_to_an_ancestor_then_an_advance_merges() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-override-ancestor-advance").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, _) = rolled_back_to_an_ancestor(&scratch, &work);
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", RECORD, &t0.to_string()],
        ));
        let t2 = advance_source_again(&scratch);
        let report = synced(&scratch, &work);
        assert_eq!(merged_second_parent(&scratch, &work, &report), t2);
        assert_eq!(ok(object_id(&scratch, &work, RECORD)), t2, "the record");
    }

    #[test]
    fn override_written_with_the_sync_reason_is_still_carried() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-override-sync-reason").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, t1) = rolled_back_to_an_ancestor(&scratch, &work);
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", "-m", RECORD_REASON, RECORD, &t0.to_string()],
        ));
        assert_eq!(
            synced(&scratch, &work).outcome,
            Outcome::Refused(Refusal::IntegrationRewritten {
                recorded: t1,
                tip: t0
            })
        );
    }

    #[test]
    fn record_without_a_log_is_judged_as_stored() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-record-without-log").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, _) = interrupted_sync(&scratch, &work);
        let log = ok(git_ok(
            &scratch,
            &work,
            [
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                &format!("logs/{RECORD}"),
            ],
        ));
        let log = PathBuf::from(
            String::from_utf8(log)
                .unwrap_or_else(|err| panic!("the log path: {err}"))
                .trim_end(),
        );
        assert!(log.is_file(), "the record has no log at {}", log.display());
        std::fs::remove_file(&log).unwrap_or_else(|err| panic!("remove {}: {err}", log.display()));
        let t2 = rewrite_source(&scratch, &t0);
        let report = synced(&scratch, &work);
        assert_eq!(merged_second_parent(&scratch, &work, &report), t2);
    }

    /// Runs, with `sh -c` in `work`, the command `report`'s human rendering
    /// prints on its own tab-indented line, failing unless it exits 0.
    fn run_printed_fix(scratch: &Scratch, work: &Path, report: &Report) {
        let lines = report::human(report).diagnostics;
        let command = lines
            .iter()
            .find_map(|line| line.strip_prefix('\t'))
            .unwrap_or_else(|| panic!("no printed command in {lines:?}"));
        let output = testing::command("sh", work, &scratch.env)
            .args(["-c", command])
            .output()
            .unwrap_or_else(|err| panic!("run {command}: {err}"));
        assert!(
            output.status.success(),
            "{}",
            testing::failed_run(command, &output)
        );
    }

    /// The subject of the record's newest reflog entry in `work`.
    fn newest_record_subject(scratch: &Scratch, work: &Path) -> String {
        let subject = ok(git_ok(
            scratch,
            work,
            ["log", "-g", "-n", "1", "--format=%gs", RECORD],
        ));
        String::from_utf8_lossy(&subject).trim_end().to_owned()
    }

    #[test]
    fn printed_override_unblocks_a_rollback_to_the_recorded_tip() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-override-recorded-tip").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, t1) = interrupted_sync(&scratch, &work);
        roll_back_source(&scratch, &t0);
        let report = synced(&scratch, &work);
        assert_eq!(
            report.outcome,
            Outcome::Refused(Refusal::IntegrationRewritten {
                recorded: t1,
                tip: t0
            }),
            "the run before the override"
        );
        run_printed_fix(&scratch, &work, &report);
        assert_eq!(
            synced(&scratch, &work).outcome,
            Outcome::UpToDate,
            "the run after the printed override"
        );
        assert_eq!(
            synced(&scratch, &work).outcome,
            Outcome::UpToDate,
            "the run after that"
        );
    }

    #[test]
    fn sync_after_an_override_restores_the_carry_over() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-override-carry-over").expect("scratch");
        let work = workspace_repo(&scratch);
        let (t0, _) = rolled_back_to_an_ancestor(&scratch, &work);
        let report = synced(&scratch, &work);
        run_printed_fix(&scratch, &work, &report);
        assert_eq!(synced(&scratch, &work).outcome, Outcome::UpToDate);
        let subject = newest_record_subject(&scratch, &work);
        assert!(
            subject.starts_with(RECORD_REASON),
            "the record's newest reflog subject after the sync: {subject:?}"
        );
        let t2 = advance_source_again(&scratch);
        reject_second_record_write(&scratch, &work);
        let err = refused(&scratch, &work);
        assert_eq!(exit::classify(&err).kind, "record_not_written", "{err}");
        std::fs::remove_file(hook_path(&scratch, &work))
            .unwrap_or_else(|err| panic!("remove the hook: {err}"));
        let rewritten = rewrite_source(&scratch, &t0);
        assert_eq!(
            synced(&scratch, &work).outcome,
            Outcome::Refused(Refusal::IntegrationRewritten {
                recorded: t2,
                tip: rewritten
            })
        );
    }

    #[test]
    fn syncs_after_an_override_stay_unblocked() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-override-stays").expect("scratch");
        let work = workspace_repo(&scratch);
        rolled_back_to_an_ancestor(&scratch, &work);
        let report = synced(&scratch, &work);
        run_printed_fix(&scratch, &work, &report);
        assert_eq!(
            synced(&scratch, &work).outcome,
            Outcome::UpToDate,
            "the run after the printed override"
        );
        assert_eq!(
            synced(&scratch, &work).outcome,
            Outcome::UpToDate,
            "the run after that"
        );
    }

    #[test]
    fn merge_with_another_subject_is_not_read_as_a_sync() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-other-merge").expect("scratch");
        let work = workspace_repo(&scratch);
        synced(&scratch, &work);
        let t0 = ok(object_id(&scratch, &work, RECORD));
        ok(git_ok(
            &scratch,
            &work,
            ["switch", "-q", "-c", "topic", &t0.to_string()],
        ));
        ok(write(&work.join("f.txt"), b"f\n"));
        ok(commit_all(&scratch, &work, "topic", T0 + 2 * TICK));
        ok(git_ok(&scratch, &work, ["switch", "-q", "workspace/dev"]));
        ok(git_ok(
            &scratch,
            &work,
            [
                "merge",
                "-q",
                "--no-ff",
                "-m",
                "Merge branch 'topic'",
                "topic",
            ],
        ));
        advance_source(&scratch);
        let report = synced(&scratch, &work);
        assert!(
            matches!(report.outcome, Outcome::Merged { .. }),
            "{:?}",
            report.outcome
        );
    }

    /// `fetch_failed` is true only for the fetch child's own `GitFailed` or
    /// `GitTimedOut`, and false for a merge child's `GitFailed` and for each
    /// other exit-6 error, which can leave the workspace mid-change.
    #[test]
    fn fetch_failed_is_only_the_fetch_child() {
        let fetch: Vec<std::ffi::OsString> = git::FETCH_ARGS
            .iter()
            .map(std::ffi::OsString::from)
            .chain([
                "origin".into(),
                "+refs/heads/develop:refs/remotes/origin/develop".into(),
            ])
            .collect();
        let tip = git::ObjectId::from_hex(&[b'a'; 40]).expect("a full-length id");
        let after = std::time::Duration::from_secs(600);
        let worktree = PathBuf::from("/work");
        let failed = |argv: Vec<std::ffi::OsString>| git::Error::GitFailed {
            argv,
            status: Some(128),
            stderr: Vec::new(),
        };
        let fetch_errors = [
            failed(fetch.clone()),
            git::Error::GitTimedOut { argv: fetch, after },
        ];
        for err in fetch_errors {
            assert!(fetch_failed(&model::Error::Git(err)), "a fetch failure");
        }
        let others = [
            failed(git::merge_argv(SYNC_MESSAGE.as_bytes(), &tip)),
            git::Error::MergeNotAborted {
                worktree: worktree.clone(),
                aborted: true,
                problem: "MERGE_HEAD exists".to_owned(),
            },
            git::Error::MergeUnverified {
                worktree: worktree.clone(),
                problem: "no merge".to_owned(),
            },
            git::Error::MergeTimedOut {
                worktree: worktree.clone(),
                after,
                unmoved: true,
            },
            git::Error::RecordNotWritten {
                record: RECORD.as_bytes().to_vec(),
                tip,
                merge_commit: None,
                fast_forwarded: None,
                problem: "locked".to_owned(),
            },
            git::Error::WorktreeStateUnreadable {
                worktree,
                problem: "unreadable".to_owned(),
            },
        ];
        for err in others {
            let err = model::Error::Git(err);
            assert!(!fetch_failed(&err), "not a fetch failure: {err}");
        }
    }
}
