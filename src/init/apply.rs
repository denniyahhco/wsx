//! `wsx init --apply` (INIT-03): the preview recomputed from scratch, with
//! no state saved from an earlier run (D-12), then the refusals that keep
//! anything from being written: on a tip without a manifest, an unmerged
//! integration branch (D-24), unclassified paths and invalid declarations
//! (D-11); on a tip with a manifest, declarations that differ from it
//! (D-29) and, with no declaration flag, a manifest the user has not
//! accepted while some key is missing (D-31); on either tip, a key record that
//! blocks the write, or the config's lock while some key is to be written
//! (D-13).
//!
//! On a tip without a manifest whose branch one worktree holds, the
//! manifest is written and committed there alone (D-14): after the
//! worktree is found free of an operation in progress and of any
//! `.wsx.conf` of its own, and the tip re-read, init creates the file,
//! stages that one path and commits it with `git commit --only`, so every
//! other staged change, unstaged edit and untracked file stays as it was.
//! The commit is verified as on the temporary path (D-26, D-28).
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

use std::ffi::OsStr;
use std::fmt::Display;
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{
    Classification, KeyState, Leftover, Mode, Outcome, Refusal, Report, Request, UsageProblem,
    bounded_stderr,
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

/// This run's `GIT_REFLOG_ACTION` for its one `git commit --only` child: a
/// value no earlier run can have logged (D-33). It is `wsx init `, this
/// process's id in hex, `-`, and the nanoseconds since the Unix epoch in
/// hex (0 when the clock reads before the epoch). git logs init's commit
/// as `<this value>: <subject>`, and `made_by_this_run` accepts only that
/// subject.
fn reflog_action() -> String {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("wsx init {:x}-{nanos:x}", std::process::id())
}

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
    let mut report = match super::preview(repo, git, cwd, request)? {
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
        // A NotReady preview on a tip with a manifest is a manifest
        // difference, an unparsable `--manifest` line or a conflicting key,
        // each of which `refusal` has refused; nothing else reaches here.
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
/// tip without a manifest, an integration branch the workspace branch has
/// not merged, then unclassified paths, then invalid declarations; on a
/// tip with a valid manifest, a difference between it and the run's
/// declarations (D-29), then a manifest the run cannot confirm (D-31),
/// then a `--manifest` line that does not parse (the
/// paths the manifest leaves unclassified and an unmerged integration are
/// information there); then a blocking record of a key init would write;
/// then the config's lock, only when some key is to be written.
fn refusal(git: &Git, cwd: &Path, report: &Report) -> Result<Option<Refusal>, model::Error> {
    if report.existing_manifest.is_some() {
        if let Some(difference) = &report.manifest_difference {
            return Ok(Some(Refusal::ManifestDiffers {
                paths: difference.paths(),
            }));
        }
        if let Some(unconfirmed) = &report.unconfirmed_manifest {
            return Ok(Some(Refusal::ExistingManifestUnconfirmed {
                commit: unconfirmed.commit.clone(),
            }));
        }
        if !report.invalid.is_empty() {
            return Ok(Some(Refusal::InvalidDeclaration {
                invalid: report.invalid.clone(),
            }));
        }
    } else {
        if !report.integration_merged {
            return Ok(Some(Refusal::IntegrationNotMerged {
                integration: super::merge_target(&report.settings),
            }));
        }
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
        return apply_in_holder(repo, git, cwd, report, &workspace_ref, &worktree);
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
    // On a detached tip no other writer can move, Moved is a hook's doing.
    if verify_commit(repo, git, &tip, &commit, &proposal)? != Verdict::Verified {
        finish(temp);
        return Ok(refused(
            report,
            Refusal::HookChangedCommit {
                commit: Some(commit),
                on_branch: false,
            },
        ));
    }
    #[cfg(test)]
    tests::inject(tests::Stage::BeforePublish);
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
    let path = manifest_path(worktree);
    write_new(&path, proposal).map_err(|source| git::Error::Io {
        what: format!("create {}", path.display()),
        source,
    })?;
    repo.stage_new_path(git, worktree, MANIFEST)?;
    match repo.commit_staged(git, worktree, MESSAGE) {
        Ok(()) => {}
        Err(git::Error::GitFailed { stderr, .. }) => {
            return Ok(Err(Refusal::CommitFailed {
                stderr: bounded_stderr(&stderr),
                left: None,
            }));
        }
        Err(error) => return Err(error.into()),
    }
    Ok(Ok(repo.worktree_head(git, worktree)?))
}

/// `.wsx.conf` in `worktree`.
fn manifest_path(worktree: &Path) -> PathBuf {
    worktree.join(OsStr::from_bytes(MANIFEST))
}

/// The identity of a file init created: its device, its inode and, where
/// the file system records it, its birth time, so a file created later at a
/// reused inode is not taken for it. A hook that edits the file in place
/// keeps all three; one that replaces it changes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileIdentity {
    /// The device holding the file.
    dev: u64,
    /// Its inode.
    ino: u64,
    /// Its birth time, when the file system records one.
    born: Option<SystemTime>,
}

impl FileIdentity {
    /// The identity `metadata` describes.
    fn of(metadata: &std::fs::Metadata) -> FileIdentity {
        FileIdentity {
            dev: metadata.dev(),
            ino: metadata.ino(),
            born: metadata.created().ok(),
        }
    }
}

/// Creates `path`, which must not exist, holding `bytes`, and returns the
/// created file's identity; a file this call created but could not fill or
/// read the identity of is removed again.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<FileIdentity> {
    let mut file = std::fs::File::create_new(path)?;
    let filled = file
        .metadata()
        .map(|metadata| FileIdentity::of(&metadata))
        .and_then(|identity| file.write_all(bytes).map(|()| identity));
    if filled.is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
    }
    filled
}

/// The refusal the holder worktree `holder` earns before init writes
/// anything there, in order (D-14, D-26, D-28): an operation in progress
/// (sync's markers, then a bisect), a `.wsx.conf` of any type on disk or
/// in its index, and last the workspace branch no longer at `tip`. That
/// re-check is the last read before init's own three steps (create the
/// file, stage it, commit it), none of which reads or moves the branch; a
/// move after it is caught by `verify_commit` (D-28).
fn holder_refusal(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    workspace_ref: &[u8],
    tip: &ObjectId,
) -> Result<Option<Refusal>, model::Error> {
    if let Some(operation) = repo.pending_operation(git, holder)? {
        return Ok(Some(Refusal::OperationInProgress {
            operation: operation.word(),
        }));
    }
    if repo.bisect_in_progress(git, holder)? {
        return Ok(Some(Refusal::OperationInProgress {
            operation: "bisect",
        }));
    }
    let path = manifest_path(holder);
    match std::fs::symlink_metadata(&path) {
        Ok(_) => return Ok(Some(Refusal::WorktreeManifestExists { path })),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(source) => {
            return Err(git::Error::Io {
                what: format!("read {}", path.display()),
                source,
            }
            .into());
        }
    }
    if repo.index_has_path(git, holder, MANIFEST)? {
        return Ok(Some(Refusal::WorktreeManifestExists { path }));
    }
    #[cfg(test)]
    tests::inject(tests::Stage::BeforeCommit);
    if ref_target(repo, git, workspace_ref)?.as_ref() != Some(tip) {
        return Ok(Some(Refusal::WorkspaceMoved {
            expected: tip.clone(),
            commit: None,
            committed: false,
        }));
    }
    Ok(None)
}

/// Commits the proposal in `holder`, the one worktree holding the
/// workspace branch, touching nothing else there (D-14): first this run's
/// reflog action (`reflog_action`), built once, which the commit is logged
/// with and which alone lets `made_by_this_run` tell this run's commit
/// from any other (D-33); then the preconditions of `holder_refusal`, then
/// `.wsx.conf` created and staged, the holder's HEAD checked to still name
/// the workspace branch (WR-05), the file committed alone with `git commit
/// --only` under that action, then `settle_holder_commit`, which judges
/// the workspace branch before the holder's HEAD (CR-04), and the keys
/// written when the branch holds init's verified commit. No reflog is read
/// before the commit.
fn apply_in_holder(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    report: Report,
    workspace_ref: &[u8],
    holder: &Path,
) -> Result<Report, model::Error> {
    let action = reflog_action();
    let tip = report.settings.workspace_tip.clone();
    if let Some(refusal) = holder_refusal(repo, git, holder, workspace_ref, &tip)? {
        return Ok(refused(report, refusal));
    }
    let proposal = report.proposal.clone().unwrap_or_default();
    let path = manifest_path(holder);
    let own = match write_new(&path, &proposal) {
        Ok(identity) => identity,
        // Another creator won the race since the check (T-12-19).
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            return Ok(refused(report, Refusal::WorktreeManifestExists { path }));
        }
        Err(source) => {
            return Err(git::Error::Io {
                what: format!("create {}", path.display()),
                source,
            }
            .into());
        }
    };
    let mine = Mine {
        path: &path,
        proposal: &proposal,
        identity: own,
    };
    if let Err(error) = repo.stage_new_path(git, holder, MANIFEST) {
        if let Some(Leftover::UndoFailed { error: undo }) = remove_own_file(&mine) {
            warn("remove", &path, &undo);
        }
        return Err(error.into());
    }
    // The blob init staged: the undo removes the entry only while it still
    // holds this blob (T-12-37).
    let staged = repo.staged_blob(git, holder, MANIFEST)?;
    #[cfg(test)]
    tests::inject(tests::Stage::InHolderWindow);
    // The last HEAD read before the commit: a worktree switched off the
    // workspace branch would take init's commit to the other branch (WR-05).
    let on = repo.head_branch(git, holder)?;
    if on.as_deref() != Some(workspace_ref) {
        let left = undo(
            repo,
            git,
            holder,
            workspace_ref,
            &tip,
            staged.as_ref(),
            &mine,
        );
        return Ok(refused(
            report,
            Refusal::HolderSwitched {
                worktree: holder.to_path_buf(),
                from: workspace_ref.to_vec(),
                branch: on,
                commit: None,
                committed: false,
                left,
            },
        ));
    }
    #[cfg(test)]
    tests::inject(tests::Stage::AfterHeadCheck);
    match repo.commit_only(git, holder, MANIFEST, MESSAGE, &action) {
        Ok(()) => {
            #[cfg(test)]
            tests::inject(tests::Stage::AfterHolderCommit);
        }
        Err(git::Error::GitFailed { stderr, .. }) => {
            // git left HEAD and the path staged; the undo never fails the
            // run, so the refusal always carries git's stderr (T-12-39).
            let left = undo(
                repo,
                git,
                holder,
                workspace_ref,
                &tip,
                staged.as_ref(),
                &mine,
            );
            return Ok(refused(
                report,
                Refusal::CommitFailed {
                    stderr: bounded_stderr(&stderr),
                    left,
                },
            ));
        }
        Err(error) => return Err(error.into()),
    }
    match settle_holder_commit(repo, git, holder, workspace_ref, &tip, &proposal, &action)? {
        Ok(commit) => {
            let mut report = report;
            report.commit = Some(commit);
            write_keys(git, cwd, report)
        }
        Err(refusal) => Ok(refused(report, refusal)),
    }
}

/// What init's commit in `holder` settled into, read right after
/// `git commit --only` succeeded: `Ok` with the workspace branch's new
/// commit when it is init's verified commit, so the keys are written, or
/// the refusal. A refusal names a commit only when it is init's (CR-04),
/// and a holder-path commit is init's only when `made_by_this_run` holds
/// for it: init's commit is logged with `action`, this run's reflog
/// action, and an entry of the reflog git reads as the holder's HEAD's
/// names that commit with exactly `<action>: ` plus init's commit subject
/// (WR-10, D-33). A commit's shape alone is never that evidence, and
/// neither is an entry written before this run.
///
/// In order, each step deciding only when the earlier ones did not:
/// 1. The workspace ref. When it names a commit other than `tip`,
///    `verify_commit` judges it: Verified means init's commit is on the
///    workspace branch (D-26), whatever the holder's HEAD names now, since
///    a switch after git committed there (a post-commit hook, or another
///    actor right after the commit) moved no commit; it needs no reflog,
///    because `applied` advises no revert and that tree is the one init
///    would have written. Moved means the branch holds `.wsx.conf` alone
///    on another commit: `workspace_moved` (D-28), naming the commit only
///    when `made_by_this_run` holds. Reading the holder's HEAD first would
///    name the commit the worktree switched to, another branch's, as
///    init's.
/// 2. The holder's HEAD, off the workspace branch: `holder_switched`
///    naming its commit when `is_init_commit` holds for it (D-32). This
///    runs before step 3, so a switch plus another writer's move names
///    init's commit on the other branch, never the other writer's.
/// 3. A workspace ref moved to a Changed commit: `hook_changed_commit`,
///    naming that commit only when `is_changed_init_commit` holds for it:
///    init's commit as a hook changed it, on the tip or on another
///    writer's commit (D-26, WR-11). Any other commit there is one init
///    cannot attribute to itself.
/// 4. Otherwise `holder_switched` with no commit, pointing at git reflog.
///
/// When the holder's HEAD keeps no reflog of its own, git reads the
/// current branch's reflog in its place; no entry written before the run
/// can carry `action`, so a copy recorded there is never named, and init's
/// own commit still is when that log records it. With no usable log (the
/// HEAD keeps none and neither does the branch it is on), a failed reflog
/// read, init's entry expired or deleted before the read, or a commit-msg
/// or prepare-commit-msg hook that changes the subject, no step names a
/// commit, and each keeps its kind.
fn settle_holder_commit(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    workspace_ref: &[u8],
    tip: &ObjectId,
    proposal: &[u8],
    action: &str,
) -> Result<Result<ObjectId, Refusal>, model::Error> {
    let mut changed = None;
    if let Some(target) = ref_target(repo, git, workspace_ref)?
        && target != *tip
    {
        match verify_commit(repo, git, tip, &target, proposal)? {
            Verdict::Verified => return Ok(Ok(target)),
            Verdict::Moved => {
                let commit = made_by_this_run(repo, git, holder, action, &target).then_some(target);
                return Ok(Err(Refusal::WorkspaceMoved {
                    expected: tip.clone(),
                    commit,
                    committed: true,
                }));
            }
            Verdict::Changed => changed = Some(target),
        }
    }
    let on = repo.head_branch(git, holder)?;
    let switched = |commit: Option<ObjectId>| Refusal::HolderSwitched {
        worktree: holder.to_path_buf(),
        from: workspace_ref.to_vec(),
        branch: on.clone(),
        commit,
        committed: true,
        left: None,
    };
    if on.as_deref() != Some(workspace_ref) {
        let head = repo.worktree_head(git, holder)?;
        if is_init_commit(repo, git, holder, action, tip, &head, proposal)? {
            return Ok(Err(switched(Some(head))));
        }
    }
    if let Some(changed) = changed {
        let commit =
            is_changed_init_commit(repo, git, holder, action, &changed)?.then_some(changed);
        return Ok(Err(Refusal::HookChangedCommit {
            commit,
            on_branch: true,
        }));
    }
    Ok(Err(switched(None)))
}

/// Whether `commit` is the commit this run's `git commit --only` made in
/// `holder`: some entry of the reflog git reads as the holder's HEAD's
/// names `commit` with exactly the subject `<action>: ` plus the first line
/// of `MESSAGE`, where `action` is this run's reflog action (WR-10, D-33).
/// The log is read here, after the commit, and never before it. The id
/// ties the entry to the commit; the subject ties it to this run, since no
/// entry written before the run can carry `action`. That holds whichever
/// log git reads: when the holder's HEAD keeps no reflog of its own, it is
/// the current branch's. The match is exact over the whole list, never a
/// prefix: a hook of the commit inherits `action`, so its `git reset`
/// logs `<action>: updating HEAD` and its `git switch` logs `<action>`
/// alone, each naming a commit init did not make. No usable log, a failed
/// read, an expired or deleted entry, or a commit-msg or
/// prepare-commit-msg hook that changes the subject is false, which names
/// no commit (fail-safe).
fn made_by_this_run(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    action: &str,
    commit: &ObjectId,
) -> bool {
    let Ok(log) = repo.head_log(git, holder) else {
        return false;
    };
    let first_line = MESSAGE
        .split(|byte| *byte == b'\n')
        .next()
        .unwrap_or(MESSAGE);
    let subject = [action.as_bytes(), b": ", first_line].concat();
    log.iter()
        .any(|(id, logged_subject)| id == commit && *logged_subject == subject)
}

/// Whether `commit`, the holder's HEAD, is init's commit on the holder
/// path: not `tip`, made by this run (`made_by_this_run` with this run's
/// reflog `action`, checked first so a commit without that evidence costs
/// no tree diff), and `verify_commit` finds exactly an added regular
/// `.wsx.conf` holding `proposal` on its one parent (Verified or Moved).
/// Shape plus provenance: the one gate for naming the holder's HEAD
/// (CR-04, WR-10, D-33).
fn is_init_commit(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    action: &str,
    tip: &ObjectId,
    commit: &ObjectId,
    proposal: &[u8],
) -> Result<bool, git::Error> {
    Ok(commit != tip
        && made_by_this_run(repo, git, holder, action, commit)
        && matches!(
            verify_commit(repo, git, tip, commit, proposal)?,
            Verdict::Verified | Verdict::Moved
        ))
}

/// Whether `commit` is init's commit as a hook changed it, on the tip or
/// on another writer's commit: a reflog entry logged with this run's
/// `action` identifies it (`made_by_this_run`, checked first), and it has
/// one parent P and adds `.wsx.conf` to P. Provenance identifies the
/// commit, so its parent need not be the tip (WR-11); the shape check
/// keeps a commit that is not a manifest commit unnamed. The one gate for
/// naming a holder-path `hook_changed_commit` (D-26, checker W2, WR-10,
/// D-33).
fn is_changed_init_commit(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    action: &str,
    commit: &ObjectId,
) -> Result<bool, git::Error> {
    if !made_by_this_run(repo, git, holder, action, commit) {
        return Ok(false);
    }
    let parents = repo.commit_parents(git, commit)?;
    let [parent] = parents.as_slice() else {
        return Ok(false);
    };
    Ok(repo
        .tree_diff(parent, commit)?
        .iter()
        .any(|change| change.kind == ChangeKind::Added && change.path == MANIFEST))
}

/// The `.wsx.conf` init created in the holder: where, with what bytes, and
/// the created file's identity.
struct Mine<'a> {
    /// The file.
    path: &'a Path,
    /// The bytes init wrote.
    proposal: &'a [u8],
    /// The identity of the file `write_new` created.
    identity: FileIdentity,
}

/// Undoes init's staging and file after git rejected the commit on the
/// holder path (D-26), touching only what is init's own, and returns what it
/// left; it never fails, so the refusal keeps git's message (T-12-39). In
/// order: a branch no longer at `tip` leaves everything (BranchMoved); an
/// index entry holding another blob than `staged` is another writer's and
/// is left with the file (Restaged, T-12-37); otherwise init's entry is
/// force-removed and the file removed when it is still init's
/// (`remove_own_file`, T-12-38). A failed read or removal is UndoFailed.
fn undo(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    workspace_ref: &[u8],
    tip: &ObjectId,
    staged: Option<&ObjectId>,
    mine: &Mine<'_>,
) -> Option<Leftover> {
    let failed = |error: &dyn Display| Leftover::UndoFailed {
        error: crate::cut::report::safe_diagnostic(&bounded_stderr(error.to_string().as_bytes())),
    };
    match ref_target(repo, git, workspace_ref) {
        Ok(target) if target.as_ref() == Some(tip) => {}
        Ok(_) => return Some(Leftover::BranchMoved),
        Err(error) => return Some(failed(&error)),
    }
    match repo.staged_blob(git, holder, MANIFEST) {
        // Nothing staged at the path any more: only the file can be left.
        Ok(None) => {}
        Ok(Some(now)) if Some(&now) == staged => {
            if let Err(error) = repo.force_unstage_path(git, holder, MANIFEST) {
                return Some(failed(&error));
            }
        }
        Ok(Some(_)) => return Some(Leftover::Restaged),
        Err(error) => return Some(failed(&error)),
    }
    remove_own_file(mine)
}

/// Removes init's `.wsx.conf` when it is still init's: a regular file whose
/// bytes are the proposal, or the very file init created (same identity),
/// even with bytes a hook changed in place. Any other file there, or a
/// symlink, is OtherFile and stays; a missing file is nothing left; a failed
/// read or removal is UndoFailed.
fn remove_own_file(mine: &Mine<'_>) -> Option<Leftover> {
    let failed = |action: &str, error: std::io::Error| Leftover::UndoFailed {
        error: crate::cut::report::safe_diagnostic(&format!(
            "could not {action} {}: {error}",
            mine.path.display()
        )),
    };
    let metadata = match std::fs::symlink_metadata(mine.path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return None,
        Err(error) => return Some(failed("read", error)),
    };
    if !metadata.file_type().is_file() {
        return Some(Leftover::OtherFile);
    }
    let ours = FileIdentity::of(&metadata) == mine.identity
        || std::fs::read(mine.path).is_ok_and(|bytes| bytes == mine.proposal);
    if !ours {
        return Some(Leftover::OtherFile);
    }
    std::fs::remove_file(mine.path)
        .err()
        .map(|error| failed("remove", error))
}

/// What `verify_commit` found init's commit to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// The tip plus `.wsx.conf` alone.
    Verified,
    /// `.wsx.conf` alone on another commit than the tip.
    Moved,
    /// Anything else.
    Changed,
}

/// What `commit` is against `tip` (D-26, D-28): Verified when its only
/// parent is `tip` and its tree differs from that parent's only by an
/// added `.wsx.conf`, a regular file whose bytes are `proposal`; Moved
/// when the same holds against its one parent P but P is not `tip`, which
/// on the holder path is another writer's commit; Changed otherwise.
fn verify_commit(
    repo: &Repo,
    git: &Git,
    tip: &ObjectId,
    commit: &ObjectId,
    proposal: &[u8],
) -> Result<Verdict, git::Error> {
    let changed = Ok(Verdict::Changed);
    let parents = repo.commit_parents(git, commit)?;
    let [parent] = parents.as_slice() else {
        return changed;
    };
    let changes = repo.tree_diff(parent, commit)?;
    let [change] = changes.as_slice() else {
        return changed;
    };
    if change.kind != ChangeKind::Added || change.path != MANIFEST {
        return changed;
    }
    let Some(Some(entry)) = repo.lookup_paths(git, commit, &[MANIFEST])?.pop() else {
        return changed;
    };
    if entry.mode != MODE_BLOB {
        return changed;
    }
    let blob = repo.read_blobs(git, std::slice::from_ref(&entry.id))?.pop();
    Ok(if blob != Some(Some(proposal.to_vec())) {
        Verdict::Changed
    } else if parent == tip {
        Verdict::Verified
    } else {
        Verdict::Moved
    })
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
                    commit: None,
                    committed: false,
                })),
                _ => Err(error.into()),
            };
        }
    };
    #[cfg(test)]
    tests::inject(tests::Stage::AfterPrepare);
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use super::{MESSAGE, Verdict, apply, made_by_this_run, verify_commit};
    use crate::git::testing::Env;
    use crate::git::testing::{
        self, Scratch, T0, TICK, commit_all, git_in_env, git_ok, object_id, write,
    };
    use crate::git::{Git, ObjectId, Repo};
    use crate::init::propose::Declarations;
    use crate::init::{Leftover, Outcome, Refusal, Report, Request};

    /// The proposal the commits below add.
    const PROPOSAL: &[u8] = b"only notes\n";

    /// The points apply calls `inject` at, in test builds only.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Stage {
        /// On the holder path, after the operation and manifest
        /// preconditions, just before the last tip re-check.
        BeforeCommit,
        /// On the holder path, after `.wsx.conf` is staged and before
        /// the holder's HEAD check: D-28's window.
        InHolderWindow,
        /// On the holder path, after the HEAD check and before
        /// `commit --only` (D-32's window).
        AfterHeadCheck,
        /// On the holder path, right after `commit --only` succeeds and
        /// before `settle_holder_commit` reads the workspace ref.
        AfterHolderCommit,
        /// On the temporary path, after verification and before the ref
        /// transaction is prepared.
        BeforePublish,
        /// On the temporary path, after the transaction is prepared and
        /// before the worktree listing.
        AfterPrepare,
    }

    type Hook = Box<dyn FnMut(Stage)>;

    thread_local! {
        static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
    }

    /// Runs the test's hook, when one is set, at `stage`.
    pub(super) fn inject(stage: Stage) {
        HOOK.with_borrow_mut(|hook| {
            if let Some(hook) = hook {
                hook(stage);
            }
        });
    }

    /// Sets this thread's hook.
    fn set_hook(hook: impl FnMut(Stage) + 'static) {
        HOOK.set(Some(Box::new(hook)));
    }

    /// The workspace branch every apply below commits on.
    const WORKSPACE_REF: &str = "refs/heads/workspace/dev";

    /// A repository with `develop` at a base commit and `workspace/dev`
    /// adding `notes/todo.md` on it; HEAD stays on `workspace/dev` when
    /// `held`, else returns to `develop`, so no worktree holds the branch.
    fn fixture(scratch: &Scratch, held: bool) -> PathBuf {
        let work = scratch.root.join("work");
        std::fs::create_dir(&work).unwrap_or_else(|err| panic!("create work: {err}"));
        let git =
            |args: &[&str]| git_ok(scratch, &work, args).unwrap_or_else(|err| panic!("{err}"));
        git(&["init", "-q", "-b", "develop"]);
        write(&work.join("a.txt"), b"a\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(scratch, &work, "base", T0).unwrap_or_else(|err| panic!("{err}"));
        git(&["switch", "-q", "-c", "workspace/dev"]);
        write(&work.join("notes/todo.md"), b"todo\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(scratch, &work, "workspace", T0 + TICK).unwrap_or_else(|err| panic!("{err}"));
        if !held {
            git(&["switch", "-q", "develop"]);
        }
        work
    }

    /// `wsx init --apply --only notes` in `work`: the report, or a failed
    /// test.
    fn run_apply(scratch: &Scratch, work: &Path) -> Report {
        let repo = Repo::discover(work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let request = Request {
            declarations: Declarations {
                only: vec![b"notes".to_vec()],
                modified: Vec::new(),
            },
            apply: true,
            ..Request::default()
        };
        apply(&repo, &git, work, &request)
            .unwrap_or_else(|err| panic!("apply: {err}"))
            .unwrap_or_else(|problem| panic!("usage: {}", problem.0))
    }

    /// The refusal `report` ends in; fails the test on any other outcome.
    fn refusal_of(report: &Report) -> &Refusal {
        match &report.outcome {
            Outcome::Refused(refusal) => refusal,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    /// `git <args>` in `dir` with `env`; fails the test unless git exits 0.
    fn git_env(env: &Env, dir: &Path, args: &[&str]) -> String {
        let output = git_in_env(env, dir, args).unwrap_or_else(|err| panic!("{err}"));
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned()
    }

    /// Moves the workspace branch from `tip` to a new commit on it with
    /// the same tree, as another writer would; returns that commit.
    fn move_branch(env: &Env, dir: &Path, tip: &str) -> String {
        let tree = format!("{tip}^{{tree}}");
        let moved = git_env(
            env,
            dir,
            &["commit-tree", &tree, "-p", tip, "-m", "another writer"],
        );
        git_env(env, dir, &["update-ref", WORKSPACE_REF, &moved, tip]);
        moved
    }

    /// Fails the test if `work`'s local config holds a wsx key.
    fn assert_no_wsx_key(scratch: &Scratch, work: &Path) {
        let output = testing::git(
            scratch,
            work,
            ["config", "--local", "--get-regexp", "^wsx\\."],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            output.stdout.is_empty(),
            "a wsx key was written: {}",
            String::from_utf8_lossy(&output.stdout)
        );
    }

    /// Fails the test if a worktree, or any directory, remains under
    /// `<common>/wsx/init`.
    fn assert_no_init_worktree(scratch: &Scratch, work: &Path) {
        let root = work.join(".git/wsx/init");
        if root.exists() {
            let left: Vec<PathBuf> = std::fs::read_dir(&root)
                .unwrap_or_else(|err| panic!("list {}: {err}", root.display()))
                .map(|entry| entry.expect("an entry").path())
                .collect();
            assert!(left.is_empty(), "left under wsx/init: {left:?}");
        }
        let listed = git_ok(scratch, work, ["worktree", "list", "--porcelain"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            !String::from_utf8_lossy(&listed).contains("wsx/init"),
            "a wsx/init worktree is registered: {}",
            String::from_utf8_lossy(&listed)
        );
    }

    /// The commit `full_ref` names in `work`, as hex.
    fn tip_of(scratch: &Scratch, work: &Path, full_ref: &str) -> String {
        object_id(scratch, work, full_ref)
            .unwrap_or_else(|err| panic!("{err}"))
            .to_string()
    }

    /// The control every test below runs: with no hook, the same apply in a
    /// fresh fixture is `applied`.
    fn control(name: &str, held: bool) {
        let scratch = Scratch::new(name).expect("scratch");
        let work = fixture(&scratch, held);
        let report = run_apply(&scratch, &work);
        assert_eq!(report.outcome, Outcome::Applied, "control: {report:?}");
    }

    /// A workspace branch moved before publication on the temporary path
    /// (D-12): `workspace_moved`, the branch holds the other writer's
    /// commit, no worktree remains under `wsx/init` and no key is set.
    /// Control: with no hook, `applied`.
    #[test]
    fn moved_workspace_refuses_publish() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-moved-publish-control", false);
        let scratch = Scratch::new("init-moved-publish").expect("scratch");
        let work = fixture(&scratch, false);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let moved = std::rc::Rc::new(RefCell::new(None));
        let (env, dir, seen, hook_tip) = (
            scratch.env.clone(),
            work.clone(),
            moved.clone(),
            tip.clone(),
        );
        set_hook(move |stage| {
            if stage == Stage::BeforePublish {
                seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
            }
        });
        let report = run_apply(&scratch, &work);
        let moved = moved.borrow().clone().expect("the hook ran");
        assert!(
            matches!(
                refusal_of(&report),
                Refusal::WorkspaceMoved { commit: None, .. }
            ),
            "{report:?}"
        );
        assert_eq!(
            tip_of(&scratch, &work, WORKSPACE_REF),
            moved,
            "the other writer's commit"
        );
        assert_eq!(report.commit, None);
        assert_no_init_worktree(&scratch, &work);
        assert_no_wsx_key(&scratch, &work);
    }

    /// A workspace branch moved in its holder before the last tip re-check
    /// (D-12, D-28): `workspace_moved`, no `.wsx.conf` on disk or in the
    /// holder's index, no key set. Control: with no hook, `applied`.
    #[test]
    fn moved_holder_branch_refuses_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-moved-holder-control", true);
        let scratch = Scratch::new("init-moved-holder").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::BeforeCommit {
                write(&dir.join("other.txt"), b"other\n").unwrap_or_else(|err| panic!("{err}"));
                git_env(&env, &dir, &["add", "other.txt"]);
                git_env(&env, &dir, &["commit", "--quiet", "-m", "another writer"]);
            }
        });
        let report = run_apply(&scratch, &work);
        assert!(
            matches!(
                refusal_of(&report),
                Refusal::WorkspaceMoved { commit: None, .. }
            ),
            "{report:?}"
        );
        let now = tip_of(&scratch, &work, WORKSPACE_REF);
        assert_ne!(now, tip, "the hook moved the branch");
        assert_eq!(
            git_ok(
                &scratch,
                &work,
                ["rev-list", "--parents", "-n", "1", now.as_str()]
            )
            .map(|out| String::from_utf8_lossy(&out).into_owned())
            .unwrap_or_else(|err| panic!("{err}")),
            format!("{now} {tip}\n"),
            "the hook's commit is the tip, not init's"
        );
        assert!(!work.join(".wsx.conf").exists(), ".wsx.conf on disk");
        let staged = git_ok(&scratch, &work, ["ls-files", "--cached", "--", ".wsx.conf"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert!(staged.is_empty(), ".wsx.conf in the index");
        assert_no_wsx_key(&scratch, &work);
    }

    /// A branch checked out in a linked worktree after the transaction is
    /// prepared (D-12, D-14, T-12-30): `workspace_checked_out` naming that
    /// worktree, the branch still at T, nothing staged there, no worktree
    /// left under `wsx/init`, no key set. Control: with no hook, `applied`.
    #[test]
    fn checked_out_after_prepare_refuses_publish() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-checked-out-control", false);
        let scratch = Scratch::new("init-checked-out").expect("scratch");
        let work = fixture(&scratch, false);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let linked = scratch.root.join("linked");
        let linked_arg = linked.to_str().expect("a UTF-8 scratch path");
        git_ok(
            &scratch,
            &work,
            [
                "worktree",
                "add",
                "--quiet",
                "--detach",
                linked_arg,
                tip.as_str(),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let (env, dir) = (scratch.env.clone(), linked.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterPrepare {
                git_env(&env, &dir, &["switch", "--quiet", "workspace/dev"]);
            }
        });
        let report = run_apply(&scratch, &work);
        match refusal_of(&report) {
            Refusal::WorkspaceCheckedOut { worktree } => assert_eq!(worktree, &linked),
            other => panic!("expected workspace_checked_out, got {other:?}"),
        }
        assert_eq!(
            tip_of(&scratch, &work, WORKSPACE_REF),
            tip,
            "the branch moved"
        );
        let staged = git_ok(
            &scratch,
            &linked,
            ["--no-optional-locks", "diff", "--cached", "--name-only"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            staged.is_empty(),
            "staged in the linked worktree: {}",
            String::from_utf8_lossy(&staged)
        );
        assert_no_init_worktree(&scratch, &work);
        assert_no_wsx_key(&scratch, &work);
    }

    /// A move inside D-28's window, between the last tip re-check and
    /// `commit --only`: `workspace_moved` naming the branch tip N, whose
    /// only parent is the other writer's commit P and whose tree adds
    /// exactly `.wsx.conf` with the proposal; no key set; the human report
    /// names `git reset` and `git revert`. Control: with no hook, `applied`.
    #[test]
    fn move_inside_the_holder_window_is_caught_after_the_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-holder-window-control", true);
        let scratch = Scratch::new("init-holder-window").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let moved = std::rc::Rc::new(RefCell::new(None));
        let (env, dir, seen, hook_tip) = (
            scratch.env.clone(),
            work.clone(),
            moved.clone(),
            tip.clone(),
        );
        set_hook(move |stage| {
            if stage == Stage::InHolderWindow {
                seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
            }
        });
        let report = run_apply(&scratch, &work);
        let moved = moved.borrow().clone().expect("the hook ran");
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "workspace_moved", "{report:?}");
        let commit = tip_of(&scratch, &work, WORKSPACE_REF);
        assert_eq!(
            refusal.commit().map(ToString::to_string).as_deref(),
            Some(commit.as_str()),
            "the refusal names the branch tip"
        );
        let text = |args: &[&str]| {
            git_ok(&scratch, &work, args)
                .map(|out| String::from_utf8_lossy(&out).into_owned())
                .unwrap_or_else(|err| panic!("{err}"))
        };
        assert_eq!(
            text(&["rev-list", "--parents", "-n", "1", &commit]),
            format!("{commit} {moved}\n")
        );
        assert_eq!(
            text(&[
                "diff-tree",
                "--no-commit-id",
                "-r",
                "--name-status",
                &moved,
                &commit
            ]),
            "A\t.wsx.conf\n"
        );
        assert_eq!(
            text(&["cat-file", "blob", &format!("{commit}:.wsx.conf")]).as_bytes(),
            PROPOSAL
        );
        assert_no_wsx_key(&scratch, &work);
        let human = crate::init::report::human(&report);
        let shown = format!("{}\n{}", human.diagnostics.join("\n"), human.verdict);
        for wanted in ["git reset", "git revert"] {
            assert!(shown.contains(wanted), "{wanted:?} in: {shown}");
        }
    }

    /// The holder worktree switched to `develop` inside D-28's window, before
    /// the HEAD check (WR-05): `holder_switched` naming `refs/heads/develop`
    /// and no commit; `develop` and the workspace branch keep their tips;
    /// init's staged entry and file are gone; no key set. Control: with no
    /// hook, `applied`.
    #[test]
    fn holder_switch_before_commit_refuses() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-holder-switch-control", true);
        let scratch = Scratch::new("init-holder-switch").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let develop = tip_of(&scratch, &work, "refs/heads/develop");
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::InHolderWindow {
                git_env(&env, &dir, &["switch", "-q", "develop"]);
            }
        });
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
        assert_eq!(refusal.commit(), None, "nothing was committed");
        match refusal {
            Refusal::HolderSwitched {
                worktree,
                branch,
                committed,
                left,
                ..
            } => {
                assert!(!committed, "the switch was caught before the commit");
                assert_eq!(worktree, &work);
                assert_eq!(branch.as_deref(), Some(&b"refs/heads/develop"[..]));
                assert_eq!(left, &None, "init's staging was undone");
            }
            other => panic!("expected holder_switched, got {other:?}"),
        }
        assert!(
            refusal.message().contains("refs/heads/develop"),
            "the branch is named: {}",
            refusal.message()
        );
        assert_eq!(tip_of(&scratch, &work, "refs/heads/develop"), develop);
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
        assert_eq!(
            text(
                &scratch,
                &work,
                &["ls-files", "--cached", "--", ".wsx.conf"]
            ),
            "",
            ".wsx.conf in the index"
        );
        assert!(!work.join(".wsx.conf").exists(), ".wsx.conf on disk");
        assert_no_wsx_key(&scratch, &work);
    }

    /// The holder worktree switched to `develop` after the HEAD check and
    /// before `commit --only` (D-32's window): git commits on `develop`, and
    /// init refuses `holder_switched` naming `refs/heads/develop` and that
    /// commit C, whose only parent is `develop`'s old tip and which adds
    /// exactly `.wsx.conf` with the proposal; the workspace branch keeps its
    /// tip; no key set. Control: with no hook, `applied`.
    #[test]
    fn holder_switch_inside_the_window_names_the_branch_committed_to() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-holder-switch-window-control", true);
        let scratch = Scratch::new("init-holder-switch-window").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let develop = tip_of(&scratch, &work, "refs/heads/develop");
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterHeadCheck {
                git_env(&env, &dir, &["switch", "-q", "develop"]);
            }
        });
        let report = run_apply(&scratch, &work);
        let commit = tip_of(&scratch, &work, "refs/heads/develop");
        assert_ne!(commit, develop, "git committed on develop");
        match refusal_of(&report) {
            Refusal::HolderSwitched {
                branch,
                commit: named,
                committed,
                ..
            } => {
                assert_eq!(branch.as_deref(), Some(&b"refs/heads/develop"[..]));
                assert!(committed, "git made init's commit");
                assert_eq!(
                    named.as_ref().map(ToString::to_string).as_deref(),
                    Some(commit.as_str()),
                    "the refusal names the commit on develop"
                );
            }
            other => panic!("expected holder_switched, got {other:?}"),
        }
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &commit]
            ),
            format!("{commit} {develop}")
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "-r",
                    "--name-status",
                    &develop,
                    &commit
                ]
            ),
            "A\t.wsx.conf"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["cat-file", "blob", &format!("{commit}:.wsx.conf")]
            )
            .as_bytes(),
            PROPOSAL.trim_ascii_end()
        );
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
        assert_no_wsx_key(&scratch, &work);
        let human = crate::init::report::human(&report);
        let shown = format!("{}\n{}", human.diagnostics.join("\n"), human.verdict);
        for wanted in [
            "git revert",
            "git reset",
            "refs/heads/develop",
            commit.as_str(),
        ] {
            assert!(shown.contains(wanted), "{wanted:?} in: {shown}");
        }
    }

    /// The holder worktree switched to `develop` after the HEAD check and
    /// back to the workspace branch right after the commit: the workspace
    /// branch never received a verified commit, so init refuses
    /// `holder_switched` and writes no key, and the refusal never names the
    /// workspace tip as init's commit. Control: with no hook, `applied`.
    #[test]
    fn holder_switch_and_back_inside_the_window_writes_no_key() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-holder-switch-back-control", true);
        let scratch = Scratch::new("init-holder-switch-back").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| match stage {
            Stage::AfterHeadCheck => {
                git_env(&env, &dir, &["switch", "-q", "develop"]);
            }
            Stage::AfterHolderCommit => {
                git_env(&env, &dir, &["switch", "-q", "workspace/dev"]);
            }
            _ => {}
        });
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
        assert_ne!(
            refusal.commit().map(ToString::to_string).as_deref(),
            Some(tip.as_str()),
            "the workspace tip is not init's commit"
        );
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
        assert_no_wsx_key(&scratch, &work);
    }

    /// A detached HEAD in the holder is a switch at either read: detached
    /// before the HEAD check, `holder_switched` with no branch and no
    /// commit, init's staging undone; detached after it, `holder_switched`
    /// with no branch and the detached commit, whose parent is the tip. The
    /// workspace branch keeps its tip and no key is set in both.
    #[test]
    fn detached_holder_is_a_switch_at_either_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        for stage in [Stage::InHolderWindow, Stage::AfterHeadCheck] {
            let scratch = Scratch::new("init-holder-detached").expect("scratch");
            let work = fixture(&scratch, true);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let (env, dir) = (scratch.env.clone(), work.clone());
            set_hook(move |now| {
                if now == stage {
                    git_env(&env, &dir, &["switch", "-q", "--detach"]);
                }
            });
            let report = run_apply(&scratch, &work);
            let refusal = refusal_of(&report);
            let Refusal::HolderSwitched { branch, commit, .. } = refusal else {
                panic!("{stage:?}: expected holder_switched, got {refusal:?}");
            };
            assert_eq!(branch, &None, "{stage:?}");
            assert!(
                refusal.message().contains("a detached HEAD"),
                "{stage:?}: {}",
                refusal.message()
            );
            let head = tip_of(&scratch, &work, "HEAD");
            if stage == Stage::InHolderWindow {
                assert_eq!(commit, &None, "nothing was committed");
                assert_eq!(head, tip);
                assert!(!work.join(".wsx.conf").exists(), ".wsx.conf on disk");
            } else {
                assert_eq!(
                    commit.as_ref().map(ToString::to_string).as_deref(),
                    Some(head.as_str()),
                    "the detached commit"
                );
                assert_eq!(
                    text(&scratch, &work, &["rev-parse", &format!("{head}^")]),
                    tip
                );
            }
            assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip, "{stage:?}");
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// Fails the test if a line of `report`'s human output names `commit`,
    /// other than the line saying which base the preview compared with.
    fn assert_named_only_as_the_base(report: &Report, commit: &str) {
        let human = crate::init::report::human(report);
        let texts = human.diagnostics.iter().chain([&human.verdict]);
        for line in texts.flat_map(|text| text.lines()) {
            assert!(
                !line.contains(commit) || line.starts_with("wsx init: compared "),
                "{commit} named: {line}"
            );
        }
    }

    /// The holder worktree switched to `develop` right after git committed
    /// init's verified commit N on the workspace branch, as a post-commit
    /// hook would (CR-04): `applied`, `report.commit` is N, whose only parent
    /// is the old tip T and which adds exactly `.wsx.conf` with the proposal;
    /// `develop` keeps its tip and is named nowhere; the holder stays on
    /// `develop`; the keys are written. Control: with no hook, `applied`.
    #[test]
    fn holder_switch_after_the_commit_writes_the_keys() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-holder-switch-after-control", true);
        let scratch = Scratch::new("init-holder-switch-after").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let develop = tip_of(&scratch, &work, "refs/heads/develop");
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterHolderCommit {
                git_env(&env, &dir, &["switch", "-q", "develop"]);
            }
        });
        let report = run_apply(&scratch, &work);
        assert_eq!(report.outcome, Outcome::Applied, "{report:?}");
        let commit = tip_of(&scratch, &work, WORKSPACE_REF);
        assert_ne!(commit, tip, "git committed on the workspace branch");
        assert_eq!(
            report.commit.as_ref().map(ToString::to_string).as_deref(),
            Some(commit.as_str()),
            "the report names the workspace branch's new tip"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &commit]
            ),
            format!("{commit} {tip}")
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "-r",
                    "--name-status",
                    &tip,
                    &commit
                ]
            ),
            "A\t.wsx.conf"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["cat-file", "blob", &format!("{commit}:.wsx.conf")]
            )
            .as_bytes(),
            PROPOSAL.trim_ascii_end()
        );
        assert_eq!(tip_of(&scratch, &work, "refs/heads/develop"), develop);
        assert_ne!(commit, develop, "develop's tip is not init's commit");
        assert_eq!(
            text(&scratch, &work, &["symbolic-ref", "HEAD"]),
            "refs/heads/develop",
            "init did not switch the holder back"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["config", "--local", "--get", "wsx.sourceBranch"]
            ),
            "workspace/dev"
        );
        assert_named_only_as_the_base(&report, &develop);
    }

    /// Another writer moved the workspace branch inside D-28's window and
    /// the holder switched to `develop` after the commit (CR-04, D-28): the
    /// workspace ref is judged first, so the refusal is `workspace_moved`
    /// naming the branch tip N, whose only parent is the other writer's
    /// commit F and which adds exactly `.wsx.conf`; `develop` keeps its tip
    /// and is not named; no key set. Control: with no hook, `applied`.
    #[test]
    fn move_then_switch_after_the_commit_names_init_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-move-then-switch-control", true);
        let scratch = Scratch::new("init-move-then-switch").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let develop = tip_of(&scratch, &work, "refs/heads/develop");
        let moved = std::rc::Rc::new(RefCell::new(None));
        let (env, dir, seen, hook_tip) = (
            scratch.env.clone(),
            work.clone(),
            moved.clone(),
            tip.clone(),
        );
        set_hook(move |stage| match stage {
            Stage::InHolderWindow => {
                seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
            }
            Stage::AfterHolderCommit => {
                git_env(&env, &dir, &["switch", "-q", "develop"]);
            }
            _ => {}
        });
        let report = run_apply(&scratch, &work);
        let moved = moved.borrow().clone().expect("the hook ran");
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "workspace_moved", "{report:?}");
        let commit = tip_of(&scratch, &work, WORKSPACE_REF);
        assert_eq!(
            refusal.commit().map(ToString::to_string).as_deref(),
            Some(commit.as_str()),
            "the refusal names init's commit on the workspace branch"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &commit]
            ),
            format!("{commit} {moved}")
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "-r",
                    "--name-status",
                    &moved,
                    &commit
                ]
            ),
            "A\t.wsx.conf"
        );
        assert_eq!(tip_of(&scratch, &work, "refs/heads/develop"), develop);
        assert_named_only_as_the_base(&report, &develop);
        assert_no_wsx_key(&scratch, &work);
    }

    /// The lines of `report`'s human output, diagnostics then verdict.
    fn human_lines(report: &Report) -> Vec<String> {
        let human = crate::init::report::human(report);
        human
            .diagnostics
            .iter()
            .chain([&human.verdict])
            .flat_map(|text| text.lines())
            .map(str::to_owned)
            .collect()
    }

    /// The holder worktree switched to `develop` after the HEAD check, so
    /// git committed init's change there, and then to `side` after the
    /// commit, for `side` at `develop`'s old tip B and at the workspace tip
    /// T (CR-04): the workspace branch never received init's commit and
    /// `side`'s tip is not init's, so `holder_switched` names `side` and no
    /// commit, its message and advice point at `git reflog`, no revert or
    /// reset line names `side`'s tip, B or T, and no key is set. Control:
    /// with no hook, `applied`.
    #[test]
    fn holder_switch_after_a_switch_names_no_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-switch-after-switch-control", true);
        for at_develop in [true, false] {
            let scratch = Scratch::new("init-switch-after-switch").expect("scratch");
            let work = fixture(&scratch, true);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let develop = tip_of(&scratch, &work, "refs/heads/develop");
            let start = if at_develop {
                develop.clone()
            } else {
                tip.clone()
            };
            git_env(&scratch.env, &work, &["branch", "side", &start]);
            let (env, dir) = (scratch.env.clone(), work.clone());
            set_hook(move |stage| match stage {
                Stage::AfterHeadCheck => {
                    git_env(&env, &dir, &["switch", "-q", "develop"]);
                }
                Stage::AfterHolderCommit => {
                    git_env(&env, &dir, &["switch", "-q", "side"]);
                }
                _ => {}
            });
            let report = run_apply(&scratch, &work);
            let refusal = refusal_of(&report);
            assert_eq!(refusal.kind(), "holder_switched", "{start}: {report:?}");
            assert_eq!(refusal.commit(), None, "{start}: no commit is init's");
            let Refusal::HolderSwitched {
                branch, committed, ..
            } = refusal
            else {
                panic!("{start}: expected holder_switched, got {refusal:?}");
            };
            assert_eq!(branch.as_deref(), Some(&b"refs/heads/side"[..]));
            assert!(committed, "{start}: git made init's commit");
            let message = refusal.message();
            assert!(message.contains("git reflog"), "{start}: {message}");
            assert!(!message.contains(&start), "{start}: {message}");
            let lines = human_lines(&report);
            let shown = lines.join("\n");
            for wanted in [
                "find init's commit with git reflog in",
                "git switch workspace/dev",
            ] {
                assert!(shown.contains(wanted), "{start}: {wanted:?} in: {shown}");
            }
            for line in &lines {
                if line.contains("git revert") || line.contains("git reset") {
                    for named in [&start, &develop, &tip] {
                        assert!(!line.contains(named.as_str()), "{named} in: {line}");
                    }
                }
            }
            assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
            assert_eq!(tip_of(&scratch, &work, "refs/heads/side"), start);
            assert_ne!(
                tip_of(&scratch, &work, "refs/heads/develop"),
                develop,
                "git committed on develop"
            );
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// The subject of init's commit message, which a copy made in the holder
    /// before the run carries too.
    const INIT_SUBJECT: &str = "chore(wsx): add workspace manifest";

    /// A copy of a manifest commit: the branch `name` made from `base`, its
    /// tip adding `files` (path, bytes), and HEAD back on the workspace
    /// branch. With `in_holder` false the copy comes from `commit_on`
    /// (message `commit`), as another clone would make it; with it true it
    /// is committed in the holder with init's message before the run, so
    /// the holder's HEAD reflog holds an older entry naming the copy with
    /// init's subject (WR-10). Returns the copy's hex.
    fn copy_on(
        scratch: &Scratch,
        work: &Path,
        name: &str,
        base: &str,
        files: &[(&str, &[u8])],
        in_holder: bool,
    ) -> String {
        if in_holder {
            git_env(&scratch.env, work, &["switch", "-q", "-c", name, base]);
            for (path, bytes) in files {
                write(&work.join(path), bytes).unwrap_or_else(|err| panic!("{err}"));
            }
            commit_all(scratch, work, INIT_SUBJECT, T0 + 2 * TICK)
                .unwrap_or_else(|err| panic!("{err}"));
        } else {
            let base = object_id(scratch, work, base).unwrap_or_else(|err| panic!("{err}"));
            let copy = commit_on(scratch, work, &base, files, T0 + 2 * TICK).to_string();
            git_env(&scratch.env, work, &["branch", name, &copy]);
        }
        git_env(&scratch.env, work, &["switch", "-q", "workspace/dev"]);
        tip_of(scratch, work, &format!("refs/heads/{name}"))
    }

    /// A post-commit reset drops init's commit and a switch then takes the
    /// holder to `other`, whose tip O adds a `.wsx.conf` byte-identical to
    /// the proposal on `develop`'s commit (WR-10): O is not init's commit,
    /// made outside the run or in the holder with init's message before
    /// it, so `holder_switched` names `refs/heads/other` and no commit, git
    /// having committed; no human line names O; `other` keeps O, the
    /// workspace branch keeps its tip and no key is set. Control: with no
    /// hook, `applied`.
    #[test]
    fn reset_then_switch_to_a_copied_manifest_names_no_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-copied-switch-control", true);
        for in_holder in [false, true] {
            let scratch = Scratch::new("init-copied-switch").expect("scratch");
            let work = fixture(&scratch, true);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let copy = copy_on(
                &scratch,
                &work,
                "other",
                "develop",
                &[(".wsx.conf", PROPOSAL)],
                in_holder,
            );
            let (env, dir) = (scratch.env.clone(), work.clone());
            set_hook(move |stage| {
                if stage == Stage::AfterHolderCommit {
                    git_env(&env, &dir, &["reset", "-q", "--hard", "HEAD~1"]);
                    git_env(&env, &dir, &["switch", "-q", "other"]);
                }
            });
            let report = run_apply(&scratch, &work);
            let case = format!("copy made in the holder: {in_holder}");
            let refusal = refusal_of(&report);
            assert_eq!(refusal.kind(), "holder_switched", "{case}: {report:?}");
            assert_eq!(refusal.commit(), None, "{case}: {copy} is not init's");
            let Refusal::HolderSwitched {
                branch, committed, ..
            } = refusal
            else {
                panic!("{case}: expected holder_switched, got {refusal:?}");
            };
            assert_eq!(branch.as_deref(), Some(&b"refs/heads/other"[..]), "{case}");
            assert!(committed, "{case}: git made init's commit");
            for line in human_lines(&report) {
                assert!(!line.contains(&copy), "{case}: {copy} in: {line}");
            }
            assert_eq!(tip_of(&scratch, &work, "refs/heads/other"), copy);
            assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// The holder keeps neither a HEAD reflog nor a workspace branch reflog
    /// (`core.logAllRefUpdates` false, both log files removed), while
    /// `other` keeps its branch reflog, whose newest entry names O: a copy
    /// committed in the holder with init's message before the run, adding a
    /// `.wsx.conf` byte-identical to the proposal on `develop`'s commit
    /// (CR-05, D-33). A post-commit reset drops init's commit and a switch
    /// takes the holder to `other`, so git reads `other`'s reflog in HEAD's
    /// place. O is not this run's commit: `holder_switched` names
    /// `refs/heads/other` and no commit, git having committed; no human
    /// line names O; `other` keeps O, the workspace branch keeps its tip
    /// and no key is set. After the run the holder still has no HEAD log
    /// file and `git log -g -n 1 HEAD` prints O, so the run did read
    /// `other`'s log as HEAD's. Control: with no hook, `applied`.
    #[test]
    fn branch_log_read_as_head_log_names_no_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-branch-log-control", true);
        let scratch = Scratch::new("init-branch-log").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let copy = copy_on(
            &scratch,
            &work,
            "other",
            "develop",
            &[(".wsx.conf", PROPOSAL)],
            true,
        );
        git_env(
            &scratch.env,
            &work,
            &["config", "core.logAllRefUpdates", "false"],
        );
        let logs = work.join(".git/logs");
        let head_log = logs.join("HEAD");
        for log in [&head_log, &logs.join("refs/heads/workspace/dev")] {
            std::fs::remove_file(log)
                .unwrap_or_else(|err| panic!("remove {}: {err}", log.display()));
        }
        assert!(
            logs.join("refs/heads/other").is_file(),
            "other's branch reflog is kept"
        );
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterHolderCommit {
                git_env(&env, &dir, &["reset", "-q", "--hard", "HEAD~1"]);
                git_env(&env, &dir, &["switch", "-q", "other"]);
            }
        });
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
        assert_eq!(refusal.commit(), None, "{copy} is not init's");
        let Refusal::HolderSwitched {
            branch, committed, ..
        } = refusal
        else {
            panic!("expected holder_switched, got {refusal:?}");
        };
        assert_eq!(branch.as_deref(), Some(&b"refs/heads/other"[..]));
        assert!(committed, "git made init's commit");
        for line in human_lines(&report) {
            assert!(!line.contains(&copy), "{copy} in: {line}");
        }
        assert_eq!(tip_of(&scratch, &work, "refs/heads/other"), copy);
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
        assert!(!head_log.exists(), "the holder got a HEAD reflog");
        assert_eq!(
            text(
                &scratch,
                &work,
                &["log", "-g", "-n", "1", "--format=%H", "HEAD", "--"]
            ),
            copy,
            "git did not read other's reflog as HEAD's"
        );
        assert_no_wsx_key(&scratch, &work);
    }

    /// A post-commit `git reset -q --hard` takes the workspace branch to a
    /// copy init did not make (WR-10, the step 1 and step 3 cases), made
    /// outside the run or in the holder with init's message before it: O
    /// on `other`, `.wsx.conf` alone with the proposal on `develop`'s
    /// commit, which `verify_commit` calls Moved, gives `workspace_moved`;
    /// X on `copy`, `.wsx.conf` and `extra.txt` on the tip T, gives
    /// `hook_changed_commit`. Neither names the copy, in the refusal or any
    /// human line; the copy's branch keeps it, the workspace branch holds
    /// it and no key is set. Control: with no hook, `applied`.
    #[test]
    fn reset_onto_a_copied_commit_names_no_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-copied-reset-control", true);
        for (moved, in_holder) in [(true, false), (true, true), (false, false), (false, true)] {
            let scratch = Scratch::new("init-copied-reset").expect("scratch");
            let work = fixture(&scratch, true);
            let (name, copy) = if moved {
                let files: &[(&str, &[u8])] = &[(".wsx.conf", PROPOSAL)];
                (
                    "other",
                    copy_on(&scratch, &work, "other", "develop", files, in_holder),
                )
            } else {
                let files: &[(&str, &[u8])] = &[(".wsx.conf", PROPOSAL), ("extra.txt", b"extra\n")];
                let copy = copy_on(&scratch, &work, "copy", "workspace/dev", files, in_holder);
                ("copy", copy)
            };
            let (env, dir) = (scratch.env.clone(), work.clone());
            set_hook(move |stage| {
                if stage == Stage::AfterHolderCommit {
                    git_env(&env, &dir, &["reset", "-q", "--hard", name]);
                }
            });
            let report = run_apply(&scratch, &work);
            let case = format!("{name}, made in the holder: {in_holder}");
            let refusal = refusal_of(&report);
            let kind = if moved {
                "workspace_moved"
            } else {
                "hook_changed_commit"
            };
            assert_eq!(refusal.kind(), kind, "{case}: {report:?}");
            assert_eq!(refusal.commit(), None, "{case}: {copy} is not init's");
            if moved {
                assert!(
                    matches!(
                        refusal,
                        Refusal::WorkspaceMoved {
                            committed: true,
                            ..
                        }
                    ),
                    "{case}: git committed: {refusal:?}"
                );
            }
            for line in human_lines(&report) {
                assert!(!line.contains(&copy), "{case}: {copy} in: {line}");
            }
            assert_eq!(tip_of(&scratch, &work, &format!("refs/heads/{name}")), copy);
            assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), copy, "{case}");
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// A holder with no usable reflog (`core.logAllRefUpdates` false and
    /// every log file removed, HEAD's and each branch's) gives init no
    /// evidence of its commit, because no log git reads records this run's
    /// entry (WR-10 fallback, D-33): a switch to `develop` after the HEAD
    /// check, so git commits init's change there, is `holder_switched`
    /// naming `refs/heads/develop` and no commit, git having committed; a
    /// move to F inside D-28's window is `workspace_moved` naming no
    /// commit, though the workspace tip is init's change on F. Each keeps
    /// its kind, and no key is set. Control: with no hook, `applied`.
    #[test]
    fn holder_commit_without_a_reflog_names_no_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-no-reflog-control", true);
        for switch in [true, false] {
            let scratch = Scratch::new("init-no-reflog").expect("scratch");
            let work = fixture(&scratch, true);
            git_env(
                &scratch.env,
                &work,
                &["config", "core.logAllRefUpdates", "false"],
            );
            let logs = work.join(".git/logs");
            std::fs::remove_dir_all(&logs)
                .unwrap_or_else(|err| panic!("remove {}: {err}", logs.display()));
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let develop = tip_of(&scratch, &work, "refs/heads/develop");
            let moved = std::rc::Rc::new(RefCell::new(None));
            let (env, dir, seen, hook_tip) = (
                scratch.env.clone(),
                work.clone(),
                moved.clone(),
                tip.clone(),
            );
            set_hook(move |stage| match stage {
                Stage::AfterHeadCheck if switch => {
                    git_env(&env, &dir, &["switch", "-q", "develop"]);
                }
                Stage::InHolderWindow if !switch => {
                    seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
                }
                _ => {}
            });
            let report = run_apply(&scratch, &work);
            let refusal = refusal_of(&report);
            if switch {
                assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
                assert_eq!(refusal.commit(), None, "no reflog, no commit named");
                let Refusal::HolderSwitched {
                    branch, committed, ..
                } = refusal
                else {
                    panic!("expected holder_switched, got {refusal:?}");
                };
                assert_eq!(branch.as_deref(), Some(&b"refs/heads/develop"[..]));
                assert!(committed, "git made init's commit");
                assert_ne!(
                    tip_of(&scratch, &work, "refs/heads/develop"),
                    develop,
                    "git committed on develop"
                );
            } else {
                assert_eq!(refusal.kind(), "workspace_moved", "{report:?}");
                assert_eq!(refusal.commit(), None, "no reflog, no commit named");
                assert!(
                    matches!(
                        refusal,
                        Refusal::WorkspaceMoved {
                            committed: true,
                            ..
                        }
                    ),
                    "git committed: {refusal:?}"
                );
                let moved = moved.borrow().clone().expect("the hook ran");
                let commit = tip_of(&scratch, &work, WORKSPACE_REF);
                assert_eq!(
                    text(
                        &scratch,
                        &work,
                        &["rev-list", "--parents", "-n", "1", &commit]
                    ),
                    format!("{commit} {moved}")
                );
                assert_eq!(
                    text(
                        &scratch,
                        &work,
                        &[
                            "diff-tree",
                            "--no-commit-id",
                            "-r",
                            "--name-status",
                            &moved,
                            &commit
                        ]
                    ),
                    "A\t.wsx.conf"
                );
            }
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// A holder with no reflog at all (`core.logAllRefUpdates` false and
    /// every log file removed, HEAD's and each branch's) still names init's
    /// own commit, since its message carries this run's line and init reads
    /// no reflog (D-34's accepted consequence, D-28, D-32): a switch to
    /// `develop` after the HEAD check, so git commits init's change there,
    /// is `holder_switched` naming `refs/heads/develop` and develop's new
    /// tip D, whose one parent is develop's old tip; a move to F inside
    /// D-28's window is `workspace_moved` naming the workspace tip N, whose
    /// one parent is F. Each named commit adds exactly `.wsx.conf`, git
    /// committed, no HEAD log file appears and no key is set. Control: with
    /// no hook, `applied`.
    #[test]
    fn holder_commit_without_a_reflog_names_this_runs_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-no-reflog-named-control", true);
        for switch in [true, false] {
            let scratch = Scratch::new("init-no-reflog-named").expect("scratch");
            let work = fixture(&scratch, true);
            git_env(
                &scratch.env,
                &work,
                &["config", "core.logAllRefUpdates", "false"],
            );
            let logs = work.join(".git/logs");
            std::fs::remove_dir_all(&logs)
                .unwrap_or_else(|err| panic!("remove {}: {err}", logs.display()));
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let develop = tip_of(&scratch, &work, "refs/heads/develop");
            let moved = std::rc::Rc::new(RefCell::new(None));
            let (env, dir, seen, hook_tip) = (
                scratch.env.clone(),
                work.clone(),
                moved.clone(),
                tip.clone(),
            );
            set_hook(move |stage| match stage {
                Stage::AfterHeadCheck if switch => {
                    git_env(&env, &dir, &["switch", "-q", "develop"]);
                }
                Stage::InHolderWindow if !switch => {
                    seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
                }
                _ => {}
            });
            let report = run_apply(&scratch, &work);
            let refusal = refusal_of(&report);
            let (named, parent) = if switch {
                assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
                let Refusal::HolderSwitched {
                    branch, committed, ..
                } = refusal
                else {
                    panic!("expected holder_switched, got {refusal:?}");
                };
                assert_eq!(branch.as_deref(), Some(&b"refs/heads/develop"[..]));
                assert!(committed, "git made init's commit");
                (
                    tip_of(&scratch, &work, "refs/heads/develop"),
                    develop.clone(),
                )
            } else {
                assert_eq!(refusal.kind(), "workspace_moved", "{report:?}");
                assert!(
                    matches!(
                        refusal,
                        Refusal::WorkspaceMoved {
                            committed: true,
                            ..
                        }
                    ),
                    "git committed: {refusal:?}"
                );
                let moved = moved.borrow().clone().expect("the hook ran");
                (tip_of(&scratch, &work, WORKSPACE_REF), moved)
            };
            let case = if switch {
                "switch: develop's new tip"
            } else {
                "move: the workspace tip"
            };
            assert_eq!(
                refusal.commit().map(ToString::to_string).as_deref(),
                Some(named.as_str()),
                "{case} is named with no reflog at all"
            );
            assert_eq!(
                text(
                    &scratch,
                    &work,
                    &["rev-list", "--parents", "-n", "1", &named]
                ),
                format!("{named} {parent}"),
                "{case} has one parent"
            );
            assert_eq!(
                text(
                    &scratch,
                    &work,
                    &[
                        "diff-tree",
                        "--no-commit-id",
                        "-r",
                        "--name-status",
                        &parent,
                        &named
                    ]
                ),
                "A\t.wsx.conf",
                "{case} adds .wsx.conf alone"
            );
            assert!(
                !logs.join("HEAD").exists(),
                "{case}: the run created a HEAD log"
            );
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// Both commit paths end init's message with this run's line: an
    /// `applied` run on the holder path, then one on the temporary path,
    /// each in a fresh fixture. The workspace tip's message, trailing
    /// newlines trimmed, is `MESSAGE`'s text, a blank line, and the last
    /// line `Wsx-Init-Run: <p>-<n>`, where `<p>` is this process's id in
    /// hex and `<n>` is non-empty lowercase hex, and it has exactly one
    /// line starting with `Wsx-Init-Run:`. On the holder path the holder's
    /// newest HEAD reflog subject is git's own `commit: chore(wsx): add
    /// workspace manifest`, as init sets no reflog action. The two runs'
    /// lines differ.
    #[test]
    fn both_commit_paths_carry_this_runs_line() {
        if testing::rerun_scrubbed() {
            return;
        }
        let line_of = |name: &str, held: bool| {
            let scratch = Scratch::new(name).expect("scratch");
            let work = fixture(&scratch, held);
            let report = run_apply(&scratch, &work);
            assert_eq!(report.outcome, Outcome::Applied, "held {held}: {report:?}");
            let message = text(
                &scratch,
                &work,
                &["log", "-1", "--format=%B", WORKSPACE_REF],
            );
            let expected_start = String::from_utf8_lossy(MESSAGE).into_owned();
            let line = message
                .strip_prefix(expected_start.as_str())
                .and_then(|rest| rest.strip_prefix('\n'))
                .unwrap_or_else(|| panic!("held {held}: not MESSAGE, a blank line: {message:?}"));
            assert!(
                !line.contains('\n'),
                "held {held}: not one last line: {message:?}"
            );
            assert_eq!(
                message
                    .lines()
                    .filter(|each| each.starts_with("Wsx-Init-Run:"))
                    .count(),
                1,
                "held {held}: {message:?}"
            );
            let id = line
                .strip_prefix("Wsx-Init-Run: ")
                .unwrap_or_else(|| panic!("held {held}: not the run line: {line:?}"));
            let (pid, nanos) = id
                .split_once('-')
                .unwrap_or_else(|| panic!("held {held}: no pid and time in: {line:?}"));
            assert_eq!(pid, format!("{:x}", std::process::id()), "held {held}");
            assert!(
                !nanos.is_empty()
                    && nanos
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
                "held {held}: the time is not lowercase hex: {line:?}"
            );
            if held {
                assert_eq!(
                    text(
                        &scratch,
                        &work,
                        &["log", "-g", "-n", "1", "--format=%gs", "HEAD", "--"]
                    ),
                    "commit: chore(wsx): add workspace manifest",
                    "the holder commit's reflog subject"
                );
            }
            line.to_owned()
        };
        let held = line_of("init-run-line-held", true);
        let temporary = line_of("init-run-line-temporary", false);
        assert_ne!(held, temporary, "two runs carry the same line");
    }

    /// A holder whose HEAD keeps no reflog of its own while its branches
    /// keep theirs (`core.logAllRefUpdates` false and only the HEAD log
    /// file removed, so `git reflog exists HEAD` fails): git reads the
    /// reflog of the branch the worktree is on in HEAD's place, and init's
    /// own commit is still named through it, since that log records this
    /// run's entry (12-21 truth 3's literal precondition; D-28, D-32,
    /// D-33). A switch to `develop` after the HEAD check, so git commits
    /// init's change there, is `holder_switched` naming
    /// `refs/heads/develop` and develop's new tip D, whose one parent is
    /// develop's old tip and which adds exactly `.wsx.conf`. A move to F
    /// inside D-28's window is `workspace_moved` naming the workspace tip
    /// N, whose one parent is F and which adds exactly `.wsx.conf`. Neither
    /// run creates a HEAD log file, and no key is set. Control: with no
    /// hook, `applied`.
    #[test]
    fn holder_without_a_head_reflog_names_this_runs_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-no-head-reflog-control", true);
        for switch in [true, false] {
            let scratch = Scratch::new("init-no-head-reflog").expect("scratch");
            let work = fixture(&scratch, true);
            git_env(
                &scratch.env,
                &work,
                &["config", "core.logAllRefUpdates", "false"],
            );
            let logs = work.join(".git/logs");
            let head_log = logs.join("HEAD");
            std::fs::remove_file(&head_log)
                .unwrap_or_else(|err| panic!("remove {}: {err}", head_log.display()));
            for kept in ["refs/heads/workspace/dev", "refs/heads/develop"] {
                assert!(logs.join(kept).is_file(), "{kept} lost its reflog");
            }
            let exists = testing::git(&scratch, &work, ["reflog", "exists", "HEAD"])
                .unwrap_or_else(|err| panic!("{err}"));
            assert!(!exists.status.success(), "HEAD still has a reflog");
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let develop = tip_of(&scratch, &work, "refs/heads/develop");
            let moved = std::rc::Rc::new(RefCell::new(None));
            let (env, dir, seen, hook_tip) = (
                scratch.env.clone(),
                work.clone(),
                moved.clone(),
                tip.clone(),
            );
            set_hook(move |stage| match stage {
                Stage::AfterHeadCheck if switch => {
                    git_env(&env, &dir, &["switch", "-q", "develop"]);
                }
                Stage::InHolderWindow if !switch => {
                    seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
                }
                _ => {}
            });
            let report = run_apply(&scratch, &work);
            let refusal = refusal_of(&report);
            let (named, parent) = if switch {
                assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
                let Refusal::HolderSwitched {
                    branch, committed, ..
                } = refusal
                else {
                    panic!("expected holder_switched, got {refusal:?}");
                };
                assert_eq!(branch.as_deref(), Some(&b"refs/heads/develop"[..]));
                assert!(committed, "git made init's commit");
                (
                    tip_of(&scratch, &work, "refs/heads/develop"),
                    develop.clone(),
                )
            } else {
                assert_eq!(refusal.kind(), "workspace_moved", "{report:?}");
                assert!(
                    matches!(
                        refusal,
                        Refusal::WorkspaceMoved {
                            committed: true,
                            ..
                        }
                    ),
                    "git committed: {refusal:?}"
                );
                let moved = moved.borrow().clone().expect("the hook ran");
                (tip_of(&scratch, &work, WORKSPACE_REF), moved)
            };
            let case = if switch {
                "switch: develop's new tip"
            } else {
                "move: the workspace tip"
            };
            assert_eq!(
                refusal.commit().map(ToString::to_string).as_deref(),
                Some(named.as_str()),
                "{case} is named through the branch log"
            );
            assert_eq!(
                text(
                    &scratch,
                    &work,
                    &["rev-list", "--parents", "-n", "1", &named]
                ),
                format!("{named} {parent}"),
                "{case} has one parent"
            );
            assert_eq!(
                text(
                    &scratch,
                    &work,
                    &[
                        "diff-tree",
                        "--no-commit-id",
                        "-r",
                        "--name-status",
                        &parent,
                        &named
                    ]
                ),
                "A\t.wsx.conf",
                "{case} adds .wsx.conf alone"
            );
            assert!(!head_log.exists(), "{case}: the run created a HEAD log");
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// `made_by_this_run` needs an entry with this run's exact reflog
    /// subject and the commit's id. N is committed by `commit_only` under
    /// the action `wsx init test-a`; a `git reset -q --hard HEAD~1` run
    /// with that action in its environment then logs `wsx init test-a:
    /// updating HEAD` naming the tip T; M is the same change committed with
    /// init's message and git's default `commit: ` subject. With `wsx init
    /// test-a`, N is this run's. It is not with another run's value (`wsx
    /// init test-b`) or with a prefix of the value (`wsx init test`). T is
    /// not, though its entry starts with the value, and M is not, though it
    /// has init's subject after git's own action.
    #[test]
    fn made_by_this_run_needs_this_runs_action() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init-made-by-this-run").expect("scratch");
        let work = fixture(&scratch, true);
        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let tip = object_id(&scratch, &work, "HEAD").unwrap_or_else(|err| panic!("{err}"));
        write(&work.join(".wsx.conf"), PROPOSAL).unwrap_or_else(|err| panic!("{err}"));
        repo.stage_new_path(&git, &work, b".wsx.conf")
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        repo.commit_only(&git, &work, b".wsx.conf", MESSAGE, "wsx init test-a")
            .unwrap_or_else(|err| panic!("commit_only: {err}"));
        let init = object_id(&scratch, &work, "HEAD").unwrap_or_else(|err| panic!("{err}"));
        let mut hook_env = scratch.env.clone();
        hook_env.push(("GIT_REFLOG_ACTION".into(), "wsx init test-a".into()));
        git_env(&hook_env, &work, &["reset", "-q", "--hard", "HEAD~1"]);
        assert_eq!(
            text(
                &scratch,
                &work,
                &["log", "-g", "-n", "1", "--format=%H %gs", "HEAD", "--"]
            ),
            format!("{tip} wsx init test-a: updating HEAD"),
            "the reset entry starts with the value and names T"
        );
        write(&work.join(".wsx.conf"), PROPOSAL).unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &work, INIT_SUBJECT, T0 + 2 * TICK)
            .unwrap_or_else(|err| panic!("{err}"));
        let other = object_id(&scratch, &work, "HEAD").unwrap_or_else(|err| panic!("{err}"));
        assert_ne!(other, init, "M is another commit than N");
        let made = |action, commit| made_by_this_run(&repo, &git, &work, action, commit);
        assert!(made("wsx init test-a", &init), "N is this run's");
        assert!(!made("wsx init test-b", &init), "another run's value");
        assert!(!made("wsx init test", &init), "a prefix of the value");
        assert!(
            !made("wsx init test-a", &tip),
            "T's entry only starts with the value"
        );
        assert!(
            !made("wsx init test-a", &other),
            "M has git's default subject"
        );
    }

    /// init's holder commit is logged with this run's reflog action: after
    /// an `applied` run, the newest subject of the holder's HEAD reflog and
    /// of the workspace branch's reflog is `wsx init <p>-<n>: chore(wsx):
    /// add workspace manifest`, where `<p>` is this process's id in hex and
    /// `<n>` is lowercase hex. A second run, in a fresh fixture, logs
    /// another `<n>`.
    #[test]
    fn holder_commit_is_logged_with_this_runs_action() {
        if testing::rerun_scrubbed() {
            return;
        }
        let logged = |name: &str| {
            let scratch = Scratch::new(name).expect("scratch");
            let work = fixture(&scratch, true);
            let report = run_apply(&scratch, &work);
            assert_eq!(report.outcome, Outcome::Applied, "{report:?}");
            let subject = |reference: &str| {
                text(
                    &scratch,
                    &work,
                    &["log", "-g", "-n", "1", "--format=%gs", reference, "--"],
                )
            };
            let head = subject("HEAD");
            assert_eq!(subject(WORKSPACE_REF), head, "the branch's newest entry");
            let action = head
                .strip_suffix(": chore(wsx): add workspace manifest")
                .unwrap_or_else(|| panic!("not init's subject: {head}"))
                .to_owned();
            let id = action
                .strip_prefix("wsx init ")
                .unwrap_or_else(|| panic!("not init's action: {action}"));
            let (pid, nanos) = id
                .split_once('-')
                .unwrap_or_else(|| panic!("no pid and time in: {action}"));
            assert_eq!(pid, format!("{:x}", std::process::id()), "{action}");
            assert!(
                !nanos.is_empty()
                    && nanos
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
                "the time is not lowercase hex: {action}"
            );
            action
        };
        let first = logged("init-reflog-action-first");
        let second = logged("init-reflog-action-second");
        assert_ne!(first, second, "two runs logged the same value");
    }

    /// A post-commit `git reset -q --hard develop` takes the workspace
    /// branch to `develop`'s root B, so init's commit is in no branch's
    /// history (WR-11 item 1): `hook_changed_commit` names no commit, and
    /// its message says only that the branch moved from the tip to a commit
    /// init cannot attribute to itself, claiming no commit on top and no
    /// place in the branch's history; no revert or reset line names B or the
    /// tip T; no key is set. Control: with no hook, `applied`.
    #[test]
    fn reset_onto_develop_after_the_commit_claims_no_location() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-reset-onto-develop-control", true);
        let scratch = Scratch::new("init-reset-onto-develop").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let develop = tip_of(&scratch, &work, "refs/heads/develop");
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterHolderCommit {
                git_env(&env, &dir, &["reset", "-q", "--hard", "develop"]);
            }
        });
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "hook_changed_commit", "{report:?}");
        assert_eq!(refusal.commit(), None, "{report:?}");
        let message = refusal.message();
        assert!(message.contains("cannot attribute to itself"), "{message}");
        for claim in [
            "committed on top of it",
            "in the workspace branch's history",
            "moved on after",
        ] {
            assert!(!message.contains(claim), "{claim:?} in: {message}");
        }
        for line in human_lines(&report) {
            assert!(
                !line.contains("in the workspace branch's history"),
                "a history claim: {line}"
            );
            if line.contains("git revert") || line.contains("git reset") {
                for named in [&develop, &tip] {
                    assert!(!line.contains(named.as_str()), "{named} in: {line}");
                }
            }
        }
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), develop);
        assert_no_wsx_key(&scratch, &work);
    }

    /// A pre-commit hook points the holder's HEAD at `side`, a branch at the
    /// tip T, and stages `extra.txt`, so git commits init's change, as the
    /// hook changed it, on `side` (WR-11 item 2): `holder_switched` names
    /// `refs/heads/side` and no commit, git having committed, and `side`'s
    /// tip moved off T; the message says init cannot tell which commit is
    /// its own and points at git reflog, and claims nothing about `side`'s
    /// tip; no key is set.
    #[test]
    fn pre_commit_switch_claims_nothing_about_the_branch_tip() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init-pre-commit-symref").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        git_env(&scratch.env, &work, &["branch", "side", &tip]);
        install_pre_commit(
            &work,
            b"git symbolic-ref HEAD refs/heads/side\nprintf 'extra\\n' > extra.txt\ngit add extra.txt\n",
        );
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
        assert_eq!(refusal.commit(), None, "{report:?}");
        let Refusal::HolderSwitched {
            branch, committed, ..
        } = refusal
        else {
            panic!("expected holder_switched, got {refusal:?}");
        };
        assert_eq!(branch.as_deref(), Some(&b"refs/heads/side"[..]));
        assert!(committed, "git made init's commit");
        assert_ne!(tip_of(&scratch, &work, "refs/heads/side"), tip);
        let message = refusal.message();
        for wanted in ["cannot tell which commit is its own", "git reflog"] {
            assert!(message.contains(wanted), "{wanted:?} in: {message}");
        }
        assert!(!message.contains("does not end in"), "{message}");
        assert_no_wsx_key(&scratch, &work);
    }

    /// A post-commit `git reset -q --hard HEAD~1` that never switches
    /// (WR-11 item 3): `holder_switched` names the workspace branch and no
    /// commit, git having committed; the message says init cannot tell
    /// which commit is its own and describes no switch and no return; no
    /// human line says where the commit landed; no key is set. Control: with
    /// no hook, `applied`.
    #[test]
    fn reset_after_the_commit_claims_no_switch() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-reset-only-control", true);
        let scratch = Scratch::new("init-reset-only").expect("scratch");
        let work = fixture(&scratch, true);
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterHolderCommit {
                git_env(&env, &dir, &["reset", "-q", "--hard", "HEAD~1"]);
            }
        });
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
        assert_eq!(refusal.commit(), None, "{report:?}");
        let Refusal::HolderSwitched {
            branch, committed, ..
        } = refusal
        else {
            panic!("expected holder_switched, got {refusal:?}");
        };
        assert_eq!(branch.as_deref(), Some(WORKSPACE_REF.as_bytes()));
        assert!(committed, "git made init's commit");
        let message = refusal.message();
        assert!(
            message.contains("cannot tell which commit is its own"),
            "{message}"
        );
        for claim in ["came back", "switched"] {
            assert!(!message.contains(claim), "{claim:?} in: {message}");
        }
        for line in human_lines(&report) {
            assert!(!line.contains("landed on"), "a location claim: {line}");
        }
        assert_no_wsx_key(&scratch, &work);
    }

    /// Another writer moves the workspace branch to F inside D-28's window
    /// and a pre-commit hook adds `extra.txt`, so git commits init's change,
    /// as the hook changed it, on F (WR-11 item 1): this run's reflog entry
    /// shows the workspace tip N is init's commit, so `hook_changed_commit`
    /// names N, whose one parent is F and which adds `.wsx.conf` and
    /// `extra.txt`; every revert line names N and neither F nor the tip T;
    /// no key is set. Control: with no hook, `applied`.
    #[test]
    fn move_and_rewriting_hook_names_init_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-move-rewrite-control", true);
        let scratch = Scratch::new("init-move-rewrite").expect("scratch");
        let work = fixture(&scratch, true);
        add_path_on_commit(&work);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let moved = std::rc::Rc::new(RefCell::new(None));
        let (env, dir, seen, hook_tip) = (
            scratch.env.clone(),
            work.clone(),
            moved.clone(),
            tip.clone(),
        );
        set_hook(move |stage| {
            if stage == Stage::InHolderWindow {
                seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
            }
        });
        let report = run_apply(&scratch, &work);
        let moved = moved.borrow().clone().expect("the hook ran");
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "hook_changed_commit", "{report:?}");
        let commit = tip_of(&scratch, &work, WORKSPACE_REF);
        assert_eq!(
            refusal.commit().map(ToString::to_string).as_deref(),
            Some(commit.as_str()),
            "the refusal names init's rewritten commit"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &commit]
            ),
            format!("{commit} {moved}")
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "-r",
                    "--name-status",
                    &moved,
                    &commit
                ]
            ),
            "A\t.wsx.conf\nA\textra.txt"
        );
        let lines = human_lines(&report);
        assert!(
            lines.iter().any(|line| line.contains("git revert")),
            "a revert line: {lines:?}"
        );
        for line in lines.iter().filter(|line| line.contains("git revert")) {
            assert!(line.contains(&commit), "{commit} not in: {line}");
            for named in [&moved, &tip] {
                assert!(!line.contains(named.as_str()), "{named} in: {line}");
            }
        }
        assert_no_wsx_key(&scratch, &work);
    }

    /// Installs a pre-commit hook in `work` that writes and stages
    /// `extra.txt`, so git's commit carries a path init did not add.
    fn add_path_on_commit(work: &Path) {
        install_pre_commit(work, b"printf 'extra\\n' > extra.txt\ngit add extra.txt\n");
    }

    /// Installs `body` as the pre-commit hook of `work`, a shell script.
    fn install_pre_commit(work: &Path, body: &[u8]) {
        use std::os::unix::fs::PermissionsExt;
        let hook = work.join(".git/hooks/pre-commit");
        write(&hook, &[b"#!/bin/sh\n".as_slice(), body].concat())
            .unwrap_or_else(|err| panic!("{err}"));
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|err| panic!("chmod {}: {err}", hook.display()));
    }

    /// A pre-commit hook added a path to init's commit N' on the workspace
    /// branch and the holder's HEAD moved to `develop` after the commit
    /// (D-26, CR-04): N' is init's commit as the hook changed it (one parent,
    /// the tip T, an added `.wsx.conf`), so `hook_changed_commit` names N',
    /// never `develop`'s tip; every revert line names N'; no key is set.
    /// HEAD moves with `symbolic-ref`: the hook leaves `extra.txt` staged as
    /// deleted and untracked, which `git switch` refuses to overwrite.
    #[test]
    fn hook_changed_commit_then_switch_names_the_workspace_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-hook-changed-switch-control", true);
        let scratch = Scratch::new("init-hook-changed-switch").expect("scratch");
        let work = fixture(&scratch, true);
        add_path_on_commit(&work);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let develop = tip_of(&scratch, &work, "refs/heads/develop");
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterHolderCommit {
                git_env(&env, &dir, &["symbolic-ref", "HEAD", "refs/heads/develop"]);
            }
        });
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "hook_changed_commit", "{report:?}");
        let commit = tip_of(&scratch, &work, WORKSPACE_REF);
        assert_eq!(
            refusal.commit().map(ToString::to_string).as_deref(),
            Some(commit.as_str()),
            "the refusal names the hook-changed commit on the workspace branch"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &commit]
            ),
            format!("{commit} {tip}")
        );
        assert_eq!(tip_of(&scratch, &work, "refs/heads/develop"), develop);
        assert_ne!(commit, develop);
        let lines = human_lines(&report);
        assert!(
            lines.iter().any(|line| line.contains("git revert")),
            "a revert line: {lines:?}"
        );
        for line in lines.iter().filter(|line| line.contains("git revert")) {
            assert!(line.contains(&commit), "{commit} not in: {line}");
            assert!(!line.contains(&develop), "{develop} in: {line}");
        }
        assert_no_wsx_key(&scratch, &work);
    }

    /// A post-commit hook commits again on the workspace branch (checker
    /// W2, CR-04): the branch tip N2 is not init's commit N but sits on it,
    /// so `hook_changed_commit` names no commit; its advice says to find
    /// init's commit in the branch's history and gives no `git reset`, and
    /// no revert line names N2 or T; no key is set. Control: with no hook,
    /// `applied`.
    #[test]
    fn committing_hook_after_the_commit_names_no_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        control("init-committing-hook-control", true);
        let scratch = Scratch::new("init-committing-hook").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::AfterHolderCommit {
                git_env(
                    &env,
                    &dir,
                    &[
                        "commit",
                        "-q",
                        "--allow-empty",
                        "-m",
                        "a hook commits again",
                    ],
                );
            }
        });
        let report = run_apply(&scratch, &work);
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "hook_changed_commit", "{report:?}");
        assert_eq!(refusal.commit(), None, "the tip is not init's commit");
        assert!(
            matches!(
                refusal,
                Refusal::HookChangedCommit {
                    commit: None,
                    on_branch: true
                }
            ),
            "{refusal:?}"
        );
        let on_top = tip_of(&scratch, &work, WORKSPACE_REF);
        let init = text(&scratch, &work, &["rev-parse", &format!("{on_top}^")]);
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &on_top]
            ),
            format!("{on_top} {init}")
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &init]
            ),
            format!("{init} {tip}")
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "-r",
                    "--name-status",
                    &tip,
                    &init
                ]
            ),
            "A\t.wsx.conf"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["cat-file", "blob", &format!("{init}:.wsx.conf")]
            )
            .as_bytes(),
            PROPOSAL.trim_ascii_end()
        );
        let message = refusal.message();
        for named in [&on_top, &init] {
            assert!(!message.contains(named.as_str()), "{named} in: {message}");
        }
        let lines = human_lines(&report);
        let shown = lines.join("\n");
        for wanted in [
            "find init's commit (chore(wsx): add workspace manifest)",
            "--accept-existing-manifest",
            "git revert",
        ] {
            assert!(shown.contains(wanted), "{wanted:?} in: {shown}");
        }
        for line in &lines {
            assert!(!line.contains("git reset"), "a reset: {line}");
            if line.contains("git revert") {
                for named in [&on_top, &tip] {
                    assert!(!line.contains(named.as_str()), "{named} in: {line}");
                }
            }
        }
        assert_no_wsx_key(&scratch, &work);
    }

    /// The holder switched to `develop` after the HEAD check and another
    /// writer moved the workspace branch to F (T-12-56): git committed
    /// init's change C on `develop`, and the holder-HEAD step, which runs
    /// before the hook-changed step, names C in `holder_switched`, never F.
    /// The workspace tip is F; no key is set.
    #[test]
    fn switch_and_foreign_move_names_the_holder_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init-switch-and-move").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let develop = tip_of(&scratch, &work, "refs/heads/develop");
        let moved = std::rc::Rc::new(RefCell::new(None));
        let (env, dir, seen, hook_tip) = (
            scratch.env.clone(),
            work.clone(),
            moved.clone(),
            tip.clone(),
        );
        set_hook(move |stage| {
            if stage == Stage::AfterHeadCheck {
                git_env(&env, &dir, &["switch", "-q", "develop"]);
                seen.replace(Some(move_branch(&env, &dir, &hook_tip)));
            }
        });
        let report = run_apply(&scratch, &work);
        let moved = moved.borrow().clone().expect("the hook ran");
        let refusal = refusal_of(&report);
        assert_eq!(refusal.kind(), "holder_switched", "{report:?}");
        let commit = tip_of(&scratch, &work, "refs/heads/develop");
        let Refusal::HolderSwitched {
            branch, committed, ..
        } = refusal
        else {
            panic!("expected holder_switched, got {refusal:?}");
        };
        assert_eq!(branch.as_deref(), Some(&b"refs/heads/develop"[..]));
        assert!(committed, "git made init's commit");
        assert_eq!(
            refusal.commit().map(ToString::to_string).as_deref(),
            Some(commit.as_str()),
            "the refusal names init's commit on develop"
        );
        assert_ne!(commit, moved, "the other writer's commit is not named");
        assert_eq!(
            text(
                &scratch,
                &work,
                &["rev-list", "--parents", "-n", "1", &commit]
            ),
            format!("{commit} {develop}")
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "-r",
                    "--name-status",
                    &develop,
                    &commit
                ]
            ),
            "A\t.wsx.conf"
        );
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), moved);
        assert_no_wsx_key(&scratch, &work);
    }

    /// Installs a pre-commit hook in `work` that rejects every commit.
    fn reject_commits(work: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let hook = work.join(".git/hooks/pre-commit");
        write(&hook, b"#!/bin/sh\necho rejected >&2\nexit 1\n")
            .unwrap_or_else(|err| panic!("{err}"));
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|err| panic!("chmod {}: {err}", hook.display()));
    }

    /// Another writer restaging `.wsx.conf` with other bytes inside D-28's
    /// window, before a rejected commit (T-12-37): `commit_failed` with
    /// `left` Restaged, the index entry still the restaged blob and the file
    /// still the other bytes. Failing control: the same rejected run with no
    /// injection leaves nothing, `left` None.
    #[test]
    fn restaged_manifest_is_left_and_named() {
        if testing::rerun_scrubbed() {
            return;
        }
        let other: &[u8] = b"only other\n";
        let scratch = Scratch::new("init-restaged-control").expect("scratch");
        let work = fixture(&scratch, true);
        reject_commits(&work);
        let report = run_apply(&scratch, &work);
        match refusal_of(&report) {
            Refusal::CommitFailed { stderr, left } => {
                assert_eq!(left, &None, "control: {report:?}");
                assert!(stderr.contains("rejected"), "{stderr}");
            }
            other => panic!("control: expected commit_failed, got {other:?}"),
        }
        assert!(
            !work.join(".wsx.conf").exists(),
            "control: .wsx.conf on disk"
        );
        assert_eq!(
            text(
                &scratch,
                &work,
                &["ls-files", "--cached", "--", ".wsx.conf"]
            ),
            "",
            "control: .wsx.conf in the index"
        );

        let scratch = Scratch::new("init-restaged").expect("scratch");
        let work = fixture(&scratch, true);
        reject_commits(&work);
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::InHolderWindow {
                write(&dir.join(".wsx.conf"), other).unwrap_or_else(|err| panic!("{err}"));
                git_env(&env, &dir, &["add", ".wsx.conf"]);
            }
        });
        let report = run_apply(&scratch, &work);
        match refusal_of(&report) {
            Refusal::CommitFailed { left, .. } => {
                assert_eq!(left, &Some(Leftover::Restaged), "{report:?}");
            }
            other => panic!("expected commit_failed, got {other:?}"),
        }
        assert_eq!(
            std::fs::read(work.join(".wsx.conf")).unwrap_or_else(|err| panic!("read: {err}")),
            other,
            "the other writer's file"
        );
        assert_eq!(
            text(&scratch, &work, &["rev-parse", ":.wsx.conf"]),
            text(&scratch, &work, &["hash-object", ".wsx.conf"]),
            "the restaged entry"
        );
        assert_no_wsx_key(&scratch, &work);
    }

    /// `git <args>` in `dir`, its stdout as text without the trailing LF.
    fn text(scratch: &Scratch, dir: &Path, args: &[&str]) -> String {
        let stdout = git_ok(scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8_lossy(&stdout).trim_end().to_owned()
    }

    /// A commit on `base` writing `files` (path, bytes), made on a
    /// detached HEAD in `work` at `epoch`.
    fn commit_on(
        scratch: &Scratch,
        work: &Path,
        base: &ObjectId,
        files: &[(&str, &[u8])],
        epoch: i64,
    ) -> ObjectId {
        let base = base.to_string();
        git_ok(scratch, work, ["checkout", "-q", "--detach", base.as_str()])
            .unwrap_or_else(|err| panic!("{err}"));
        for (path, bytes) in files {
            write(&work.join(path), bytes).unwrap_or_else(|err| panic!("{err}"));
        }
        commit_all(scratch, work, "commit", epoch).unwrap_or_else(|err| panic!("{err}"));
        object_id(scratch, work, "HEAD").unwrap_or_else(|err| panic!("{err}"))
    }

    /// A commit with `tree` and the one parent `parent`, from `git commit-tree`.
    fn commit_tree(scratch: &Scratch, work: &Path, tree: &str, parent: &ObjectId) -> ObjectId {
        let parent = parent.to_string();
        let id = text(
            scratch,
            work,
            &["commit-tree", tree, "-p", parent.as_str(), "-m", "rebuilt"],
        );
        ObjectId::from_hex(id.as_bytes()).unwrap_or_else(|| panic!("not an id: {id}"))
    }

    /// `verify_commit` tells init's own change on another commit (a race,
    /// Moved) from a commit a hook changed (Changed), D-26 and D-28. On tip
    /// T: the proposal alone is Verified; the proposal alone on P, an empty
    /// commit on T, is Moved; other bytes, or the proposal with another path,
    /// are Changed. Control: the Verified commit's tree rebuilt on P is Moved.
    #[test]
    fn verify_commit_tells_a_race_from_a_rewrite() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init-verify-commit").expect("scratch");
        let work: PathBuf = scratch.root.join("work");
        std::fs::create_dir(&work).unwrap_or_else(|err| panic!("create work: {err}"));
        git_ok(&scratch, &work, ["init", "-q", "-b", "main"]).unwrap_or_else(|err| panic!("{err}"));
        write(&work.join("a.txt"), b"a\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &work, "tip", T0).unwrap_or_else(|err| panic!("{err}"));
        let tip = object_id(&scratch, &work, "HEAD").unwrap_or_else(|err| panic!("{err}"));
        let tip_tree = format!("{tip}^{{tree}}");
        let other = commit_tree(&scratch, &work, &tip_tree, &tip);

        let verified = commit_on(&scratch, &work, &tip, &[(".wsx.conf", PROPOSAL)], T0 + TICK);
        let moved = commit_on(
            &scratch,
            &work,
            &other,
            &[(".wsx.conf", PROPOSAL)],
            T0 + 2 * TICK,
        );
        let other_bytes = commit_on(
            &scratch,
            &work,
            &tip,
            &[(".wsx.conf", b"only other\n")],
            T0 + 3 * TICK,
        );
        let extra_path = commit_on(
            &scratch,
            &work,
            &tip,
            &[(".wsx.conf", PROPOSAL), ("b.txt", b"b\n")],
            T0 + 4 * TICK,
        );
        let swapped = commit_tree(&scratch, &work, &format!("{verified}^{{tree}}"), &other);

        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let verdict = |commit: &ObjectId| {
            verify_commit(&repo, &git, &tip, commit, PROPOSAL)
                .unwrap_or_else(|err| panic!("verify_commit {commit}: {err}"))
        };
        assert_eq!(verdict(&verified), Verdict::Verified, "the proposal on T");
        assert_eq!(verdict(&moved), Verdict::Moved, "the proposal on P");
        assert_eq!(verdict(&other_bytes), Verdict::Changed, "other bytes on T");
        assert_eq!(verdict(&extra_path), Verdict::Changed, "an extra path on T");
        assert_eq!(verdict(&swapped), Verdict::Moved, "the Verified tree on P");
    }
}
