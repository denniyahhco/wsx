//! `wsx init --apply` (INIT-03): the preview recomputed from scratch, with
//! no state saved from an earlier run (D-12), then the refusals that keep
//! anything from being written: on a tip without a manifest, unclassified
//! paths and invalid declarations (D-11); on either tip, a key record that
//! blocks the write, or the config's lock while some key is to be written
//! (D-13).
//!
//! On a tip without a manifest whose branch no worktree holds, the manifest
//! is committed in a detached temporary worktree under `<common>/wsx/init`,
//! with the user's hooks and signing in effect; the commit is verified to be
//! the tip plus `.wsx.conf` alone (D-26) and published by one ref
//! transaction from the tip the preview read (D-14). Only then are the keys
//! written, through the locked writer (D-13). On a tip that already has a
//! valid manifest, only the missing keys are written (D-15).
//!
//! Every git child runs through src/git: this module builds no git argv.

use std::fmt::Display;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{
    Classification, KeyState, Mode, Outcome, Refusal, Report, Request, UsageProblem, bounded_stderr,
};
use crate::git::{
    self, ChangeKind, Git, KeyRecord, KeysOutcome, MODE_BLOB, ObjectId, RefUpdate, Repo,
    TempWorktree, c_quote, sweep_leftovers,
};
use crate::model;

/// The manifest's path in the tree.
const MANIFEST: &[u8] = b".wsx.conf";

/// The manifest commit's message.
const MESSAGE: &[u8] =
    b"chore(wsx): add workspace manifest\n\nWritten by wsx init: the workspace's personal paths.\n";

/// The reflog reason of the workspace branch's move.
const REFLOG: &[u8] = b"wsx init: add workspace manifest";

/// The temporary worktrees' root under the common dir.
const INIT_ROOT: &str = "wsx/init";

/// The next command after a published manifest (D-17).
const APPLIED_NEXT: &str = "wsx install-hooks";

/// Reports a failure init survives, on stderr, so `--json` stdout stays one
/// object.
fn warn(action: &str, path: &Path, error: &dyn Display) {
    let path = String::from_utf8_lossy(&c_quote(path.as_os_str().as_bytes())).into_owned();
    let error = crate::cut::report::safe_diagnostic(&error.to_string());
    let _ = writeln!(
        std::io::stderr().lock(),
        "wsx init: warning: could not {action} {path}: {error}"
    );
}

/// Runs `wsx init --apply` in `repo` from `cwd`.
pub(crate) fn apply(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    request: &Request,
) -> Result<Result<Report, UsageProblem>, model::Error> {
    let mut report = match super::preview(repo, git, request)? {
        Ok(report) => report,
        Err(problem) => return Ok(Err(problem)),
    };
    report.mode = Mode::Apply;
    report.next = None;
    if matches!(report.outcome, Outcome::Refused(_)) {
        return Ok(Ok(report));
    }
    if let Some(refusal) = refusal(git, cwd, &report)? {
        return Ok(Ok(refused(report, refusal)));
    }
    match report.outcome {
        // A valid manifest is on the tip: never a second one (D-15).
        Outcome::AlreadyInitialized => Ok(Ok(report)),
        Outcome::KeysMissing => write_keys(git, cwd, report).map(Ok),
        Outcome::Ready => commit_manifest(repo, git, cwd, report).map(Ok),
        // A NotReady preview on a tip with a manifest is a conflicting key,
        // which `refusal` has refused; nothing else reaches here.
        _ => Ok(Ok(report)),
    }
}

/// `report` ending in `refusal`.
fn refused(mut report: Report, refusal: Refusal) -> Report {
    report.outcome = Outcome::Refused(refusal);
    report.next = None;
    report
}

/// The keys of `report` that resolve to a value, each with that value: the
/// keys the config is judged for.
fn resolved_keys(report: &Report) -> Vec<(&'static str, Vec<u8>)> {
    report
        .keys
        .iter()
        .filter_map(|key| key.value.clone().map(|value| (key.key, value)))
        .collect()
}

/// The keys of `report` init writes: those in state Write, never an
/// unresolved remote.
fn keys_to_write(report: &Report) -> Vec<(&'static str, Vec<u8>)> {
    report
        .keys
        .iter()
        .filter(|key| key.state == KeyState::Write)
        .filter_map(|key| key.value.clone().map(|value| (key.key, value)))
        .collect()
}

/// The refusal `report` earns before anything is written, in order: on a
/// tip without a manifest, unclassified paths, then invalid declarations
/// (on a tip with a valid manifest, the paths it leaves unclassified are
/// information); then a blocking record of a key init would write; then
/// the config's lock, only when some key is to be written.
fn refusal(git: &Git, cwd: &Path, report: &Report) -> Result<Option<Refusal>, model::Error> {
    if report.existing_manifest.is_none() {
        let paths: Vec<Vec<u8>> = report
            .differences
            .iter()
            .filter(|difference| difference.classification == Classification::Unclassified)
            .map(|difference| difference.path.clone())
            .collect();
        if !paths.is_empty() {
            return Ok(Some(Refusal::UnclassifiedPaths { paths }));
        }
        if !report.invalid.is_empty() {
            return Ok(Some(Refusal::InvalidDeclaration {
                invalid: report.invalid.clone(),
            }));
        }
    }
    let scan = git.classify_workspace_keys(cwd, &resolved_keys(report))?;
    // The preview's Conflict reads the same config; should the two reads
    // disagree, every record of a key the preview saw conflict still blocks.
    let conflicting: Vec<String> = report
        .keys
        .iter()
        .filter(|key| key.state == KeyState::Conflict)
        .map(|key| key.key.to_ascii_lowercase())
        .collect();
    let records: Vec<KeyRecord> = scan
        .records
        .iter()
        .filter(|record| {
            record.conflict.is_some()
                || conflicting
                    .iter()
                    .any(|key| key.as_bytes() == record.key.as_slice())
        })
        .cloned()
        .collect();
    if !records.is_empty() || !conflicting.is_empty() {
        return Ok(Some(Refusal::ConfigConflict { records }));
    }
    if !keys_to_write(report).is_empty()
        && let Some(lock) = scan.locked
    {
        return Ok(Some(Refusal::ConfigLocked { lock }));
    }
    Ok(None)
}

/// Writes the keys of `report` in state Write through the locked writer:
/// written keys are reported `written`, and the outcome is `Applied` when
/// `report.commit` names a published manifest, else `KeysCompleted`, or
/// `AlreadyInitialized` when nothing was left to write. A conflict or a
/// lock found here lost a race with the pre-check and refuses, with the
/// manifest commit still named, so a rerun completes the keys (D-15).
fn write_keys(git: &Git, cwd: &Path, mut report: Report) -> Result<Report, model::Error> {
    let wanted = keys_to_write(&report);
    let published = report.commit.is_some();
    let outcome = if wanted.is_empty() {
        KeysOutcome::Unchanged
    } else {
        git.write_workspace_keys(cwd, &wanted)?.outcome
    };
    match outcome {
        KeysOutcome::Written(written) => {
            for key in &mut report.keys {
                if written.contains(&key.key) {
                    key.state = KeyState::Written;
                }
            }
            report.outcome = if published {
                Outcome::Applied
            } else {
                Outcome::KeysCompleted
            };
        }
        KeysOutcome::Unchanged => {
            report.outcome = if published {
                Outcome::Applied
            } else {
                Outcome::AlreadyInitialized
            };
        }
        KeysOutcome::Conflict(records) => {
            return Ok(refused(report, Refusal::ConfigConflict { records }));
        }
        KeysOutcome::Locked(lock) => return Ok(refused(report, Refusal::ConfigLocked { lock })),
    }
    if published {
        report.next = Some(APPLIED_NEXT.to_owned());
    }
    Ok(report)
}

/// Commits the proposal on a workspace branch no worktree holds, verifies
/// and publishes the commit, then writes the keys.
fn commit_manifest(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    report: Report,
) -> Result<Report, model::Error> {
    let init_root = repo.common_dir().join(INIT_ROOT);
    sweep_leftovers(repo, git, cwd, &init_root, warn);
    let workspace_ref = [b"refs/heads/".as_slice(), &report.settings.workspace_branch].concat();
    if let Some(worktree) = holder(repo, git, &workspace_ref)? {
        return Ok(refused(report, Refusal::WorkspaceCheckedOut { worktree }));
    }
    let tip = report.settings.workspace_tip.clone();
    let proposal = report.proposal.clone().unwrap_or_default();
    let temp = TempWorktree::create(repo, git, cwd, &init_root, &tip, warn)?;
    let commit = match commit_in(repo, git, temp.path(), &proposal)? {
        Ok(commit) => commit,
        Err(refusal) => {
            finish(temp);
            return Ok(refused(report, refusal));
        }
    };
    if !verified(repo, git, &tip, &commit, &proposal)? {
        finish(temp);
        return Ok(refused(report, Refusal::HookChangedCommit { commit }));
    }
    if let Some(refusal) = publish(repo, git, cwd, &workspace_ref, &tip, &commit)? {
        finish(temp);
        return Ok(refused(report, refusal));
    }
    finish(temp);
    let mut report = report;
    report.commit = Some(commit);
    write_keys(git, cwd, report)
}

/// The worktree holding `workspace_ref`, as sync judges holders: a stale
/// holder or a branch held twice is the existing error.
fn holder(
    repo: &Repo,
    git: &Git,
    workspace_ref: &[u8],
) -> Result<Option<std::path::PathBuf>, git::Error> {
    let list = repo.worktree_list(git)?;
    Ok(
        crate::sync::sole_holder_of(repo, git, &list, workspace_ref)?
            .map(|entry| entry.path.clone()),
    )
}

/// Removes the temporary worktree, reporting a failure it survives.
fn finish(temp: TempWorktree<'_>) {
    let path = temp.path().to_path_buf();
    if let Err(error) = temp.finish() {
        warn("remove the temporary worktree", &path, &error);
    }
}

/// Writes `proposal` as `.wsx.conf` in the temporary worktree `worktree`,
/// stages and commits it there with the user's hooks and signing: the new
/// commit, or `CommitFailed` with git's bounded stderr when git rejects it.
fn commit_in(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
    proposal: &[u8],
) -> Result<Result<ObjectId, Refusal>, model::Error> {
    let path = worktree.join(std::ffi::OsStr::from_bytes(MANIFEST));
    let mut file = std::fs::File::create_new(&path).map_err(|source| git::Error::Io {
        what: format!("create {}", path.display()),
        source,
    })?;
    file.write_all(proposal).map_err(|source| git::Error::Io {
        what: format!("write {}", path.display()),
        source,
    })?;
    drop(file);
    repo.stage_new_path(git, worktree, MANIFEST)?;
    match repo.commit_staged(git, worktree, MESSAGE) {
        Ok(()) => {}
        Err(git::Error::GitFailed { stderr, .. }) => {
            return Ok(Err(Refusal::CommitFailed {
                stderr: bounded_stderr(&stderr),
            }));
        }
        Err(error) => return Err(error.into()),
    }
    Ok(Ok(repo.worktree_head(git, worktree)?))
}

/// Whether `commit` is `tip` plus `.wsx.conf` alone (D-26): its only
/// parent is `tip`, its tree differs from the tip's only by an added
/// `.wsx.conf`, a regular file whose bytes are `proposal`.
fn verified(
    repo: &Repo,
    git: &Git,
    tip: &ObjectId,
    commit: &ObjectId,
    proposal: &[u8],
) -> Result<bool, git::Error> {
    if repo.commit_parents(git, commit)? != [tip.clone()] {
        return Ok(false);
    }
    let changes = repo.tree_diff(tip, commit)?;
    let [change] = changes.as_slice() else {
        return Ok(false);
    };
    if change.kind != ChangeKind::Added || change.path != MANIFEST {
        return Ok(false);
    }
    let Some(Some(entry)) = repo.lookup_paths(git, commit, &[MANIFEST])?.pop() else {
        return Ok(false);
    };
    if entry.mode != MODE_BLOB {
        return Ok(false);
    }
    let blob = repo.read_blobs(git, std::slice::from_ref(&entry.id))?.pop();
    Ok(blob == Some(Some(proposal.to_vec())))
}

/// Moves `workspace_ref` from `tip` to `commit` in one ref transaction,
/// every other ref untouched: `WorkspaceMoved` when the ref no longer holds
/// `tip`, and `WorkspaceCheckedOut` when a worktree took the branch while
/// the transaction was prepared, aborting it.
fn publish(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    workspace_ref: &[u8],
    tip: &ObjectId,
    commit: &ObjectId,
) -> Result<Option<Refusal>, model::Error> {
    let update = RefUpdate::Update {
        name: workspace_ref.to_vec(),
        new: commit.clone(),
        old: tip.clone(),
    };
    let transaction = match repo.prepare_ref_transaction(git, cwd, Some(REFLOG), &[update]) {
        Ok(transaction) => transaction,
        Err(error) => {
            return match ref_target(repo, git, workspace_ref) {
                Ok(target) if target.as_ref() != Some(tip) => Ok(Some(Refusal::WorkspaceMoved {
                    expected: tip.clone(),
                })),
                _ => Err(error.into()),
            };
        }
    };
    // The prepared lock does not stop a checkout elsewhere (D-14).
    match holder(repo, git, workspace_ref) {
        Ok(None) => {}
        Ok(Some(worktree)) => {
            transaction.abort();
            return Ok(Some(Refusal::WorkspaceCheckedOut { worktree }));
        }
        Err(error) => {
            transaction.abort();
            return Err(error.into());
        }
    }
    if let Err(error) = transaction.commit() {
        // The child can apply the update before losing its reply.
        if ref_target(repo, git, workspace_ref)?.as_ref() != Some(commit) {
            return Err(error.into());
        }
    }
    Ok(None)
}

/// The commit `full_ref` names, read by its exact name; `None` when it is
/// absent or symbolic.
fn ref_target(repo: &Repo, git: &Git, full_ref: &[u8]) -> Result<Option<ObjectId>, git::Error> {
    Ok(repo
        .list_refs(git, &[full_ref.to_vec()])?
        .into_iter()
        .find(|record| record.name == full_ref && record.symref.is_none())
        .map(|record| record.id))
}
