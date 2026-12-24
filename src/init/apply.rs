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
use std::io::{ErrorKind, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{
    Classification, KeyState, Leftover, Mode, Outcome, Refusal, Report, Request, UsageProblem,
    bounded_stderr,
};
use crate::git::{
    self, ChangeKind, ExactRef, Git, IndexEntry, KeyRecord, KeysOutcome, MODE_BLOB, ObjectId,
    RefUpdate, Repo, TempWorktree, c_quote, sweep_leftovers,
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

/// The start of the line that proves a commit is this run's (D-34): every
/// manifest commit init makes ends with `Wsx-Init-Run: <id>`, this run's
/// id, as its own last paragraph, a git trailer. The id is 32 lowercase hex
/// digits, 128 random bits (D-36), so no earlier run's pushed commit can
/// carry this run's line.
const RUN_TRAILER: &[u8] = b"Wsx-Init-Run: ";

/// The source of the run id's random bytes (D-36).
const RANDOM_DEVICE: &str = "/dev/urandom";

/// The run id's length in random bytes: 128 bits (D-36).
const RUN_ID_BYTES: usize = 16;

/// Where `run_id` reads its random bytes: `RANDOM_DEVICE`, or in test
/// builds this thread's override when one is set.
fn random_source() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = tests::random_source() {
        return path;
    }
    PathBuf::from(RANDOM_DEVICE)
}

/// This run's id, built once per apply (D-36, amending D-34): the
/// `RUN_ID_BYTES` bytes read from `random_source()`, each as two lowercase
/// hex digits. The read fails closed: a source that cannot be opened or
/// gives fewer bytes is `git::Error::Io` naming it, and no fixed or partial
/// id stands in, so no copy made before the run and no earlier run's commit
/// can carry it.
fn run_id() -> Result<String, git::Error> {
    let path = random_source();
    let mut bytes = [0u8; RUN_ID_BYTES];
    std::fs::File::open(&path)
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|source| git::Error::Io {
            what: format!("read {RUN_ID_BYTES} random bytes from {}", path.display()),
            source,
        })?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The line `Wsx-Init-Run: <run>`, without a newline: the one line
/// `made_by_this_run` accepts for the run `run`.
fn run_line(run: &str) -> Vec<u8> {
    [RUN_TRAILER, run.as_bytes()].concat()
}

/// The message both commit paths commit for the run `run`: `MESSAGE`, a
/// blank line, then `run_line(run)` and a newline, so the line stands as
/// the message's own last paragraph (D-34).
fn init_message(run: &str) -> Vec<u8> {
    [MESSAGE, b"\n", &run_line(run), b"\n"].concat()
}

/// Reports a failure init survives, on stderr, so `--json` stdout stays one
/// object.
fn warn(action: &str, path: &Path, error: &dyn Display) {
    let path = String::from_utf8_lossy(&c_quote(path.as_os_str().as_bytes())).into_owned();
    let error = crate::cut::report::safe_diagnostic(&error.to_string());
    let line = format!("wsx init: warning: could not {action} {path}: {error}");
    #[cfg(test)]
    tests::warned(&line);
    let _ = writeln!(std::io::stderr().lock(), "{line}");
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
        // The caller's GIT_INDEX_FILE is not init's to stage in: with it, the
        // worktree's own index would miss the committed manifest (#132).
        Outcome::Ready => commit_manifest(repo, &git.with_standard_index(), cwd, report).map(Ok),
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

/// Rechecks all resolved keys at publication. When the preview needed no
/// writes, keep the lock-free path if every key still matches. Otherwise
/// the locked writer checks the complete set before writing any key.
fn write_keys(git: &Git, cwd: &Path, mut report: Report) -> Result<Report, model::Error> {
    let wanted = resolved_keys(&report);
    let outcome = if keys_to_write(&report).is_empty() {
        let scan = git.classify_workspace_keys(cwd, &wanted)?;
        let conflicts: Vec<KeyRecord> = scan
            .records
            .iter()
            .filter(|record| record.conflict.is_some())
            .cloned()
            .collect();
        if !conflicts.is_empty() {
            KeysOutcome::Conflict(conflicts)
        } else if scan.records.len() == wanted.len() {
            KeysOutcome::Unchanged
        } else {
            git.write_workspace_keys(cwd, &wanted)?.outcome
        }
    } else {
        git.write_workspace_keys(cwd, &wanted)?.outcome
    };
    let written = match outcome {
        KeysOutcome::Written(written) => written,
        KeysOutcome::Unchanged => Vec::new(),
        KeysOutcome::Conflict(records) => {
            return Ok(refused(report, Refusal::ConfigConflict { records }));
        }
        KeysOutcome::Locked(lock) => return Ok(refused(report, Refusal::ConfigLocked { lock })),
    };
    for key in report.keys.iter_mut().filter(|key| key.value.is_some()) {
        if written.contains(&key.key) {
            key.state = KeyState::Written;
            key.existing = None;
        } else {
            key.state = KeyState::Keep;
            key.existing.clone_from(&key.value);
        }
    }
    report.outcome = if report.commit.is_some() {
        report.next = Some(APPLIED_NEXT.to_owned());
        Outcome::Applied
    } else if written.is_empty() {
        Outcome::AlreadyInitialized
    } else {
        Outcome::KeysCompleted
    };
    Ok(report)
}

/// Commits the proposal on the workspace branch, then writes the keys:
/// in the one worktree holding the branch (`apply_in_holder`), or, when no
/// worktree holds it, in a temporary worktree whose commit is verified and
/// published. This run's id is built first, once, and both paths commit
/// `init_message` with it, so init's commit ends with this run's line
/// (D-34). A failed random read returns its `git::Error::Io` before any
/// sweep, file write, commit or key write (D-36).
fn commit_manifest(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    report: Report,
) -> Result<Report, model::Error> {
    let run = run_id()?;
    let init_root = repo.common_dir().join(INIT_ROOT);
    sweep_leftovers(repo, git, cwd, &init_root, warn);
    let workspace_ref = [b"refs/heads/".as_slice(), &report.settings.workspace_branch].concat();
    if let Some(worktree) = holder(repo, git, &workspace_ref)? {
        return apply_in_holder(repo, git, cwd, report, &workspace_ref, &worktree, &run);
    }
    let tip = report.settings.workspace_tip.clone();
    let proposal = report.proposal.clone().unwrap_or_default();
    let temp = TempWorktree::create(repo, git, cwd, &init_root, &tip, warn)?;
    let commit = match commit_in(repo, git, temp.path(), &proposal, &init_message(&run))? {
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
/// stages and commits it there with `message`, init's message ending with
/// this run's line, under the user's hooks and signing: the new commit, or
/// `CommitFailed` with git's bounded stderr when git rejects it.
fn commit_in(
    repo: &Repo,
    git: &Git,
    worktree: &Path,
    proposal: &[u8],
    message: &[u8],
) -> Result<Result<ObjectId, Refusal>, model::Error> {
    let path = manifest_path(worktree);
    write_new(&path, proposal).map_err(|source| git::Error::Io {
        what: format!("create {}", path.display()),
        source,
    })?;
    repo.stage_new_path(git, worktree, MANIFEST)?;
    match repo.commit_staged(git, worktree, message) {
        Ok(()) => {}
        Err(git::Error::GitFailed { stderr, .. }) => {
            return Ok(Err(Refusal::CommitFailed {
                stderr: bounded_stderr(&stderr),
                left: None,
                worktree: None,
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
/// in its index, and finally whether the workspace branch still names
/// `tip`. The holder's immediate HEAD is checked separately before staging
/// and again before the commit. A workspace move after revalidation is
/// caught by `verify_commit` (D-28).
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
/// workspace branch, touching nothing else there (D-14): the preconditions
/// of `holder_refusal`, then `.wsx.conf` created and staged, the holder's
/// HEAD checked to still name the workspace branch (WR-05), the file
/// committed alone with `git commit --only` and `init_message(run)`, whose
/// last line is this run's and alone lets `made_by_this_run` tell this
/// run's commit from any other (D-34), then `settle_holder_commit`, which
/// judges the workspace branch before the holder's HEAD (CR-04), and the
/// keys written when the branch holds init's verified commit. No reflog is
/// read and no environment variable is set for git.
fn apply_in_holder(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    report: Report,
    workspace_ref: &[u8],
    holder: &Path,
    run: &str,
) -> Result<Report, model::Error> {
    let tip = report.settings.workspace_tip.clone();
    if let Some(refusal) = holder_refusal(repo, git, holder, workspace_ref, &tip)? {
        return Ok(refused(report, refusal));
    }
    let switched = |branch, left| Refusal::HolderSwitched {
        worktree: holder.to_path_buf(),
        from: workspace_ref.to_vec(),
        branch,
        commit: None,
        committed: false,
        left,
    };
    // A live branch alias can resolve to the workspace yet fail settlement.
    // Check the same immediate branch before touching the manifest.
    let on = repo.immediate_head_branch(git, holder)?;
    if on.as_deref() != Some(workspace_ref) {
        return Ok(refused(report, switched(on, None)));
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
    let mut mine = Mine {
        path: &path,
        proposal: &proposal,
        identity: own,
        blob: None,
    };
    // Undoes the staging after a failed step; the step's error stands, and
    // what the undo leaves is reported beside it (WR-09).
    let abandon = |mine: &Mine, error: git::Error| -> model::Error {
        if let Some(left) = undo(repo, git, holder, workspace_ref, &tip, mine) {
            let left = super::report::leftover_warning(&left, holder);
            warn("undo the staging of", &path, &left);
        }
        error.into()
    };
    // init stages a blob it wrote itself, and only where no entry is, so it
    // knows its own entry without reading the index and replaces no other
    // writer's (#135).
    match repo.write_blob_as(git, holder, MANIFEST, &proposal) {
        Ok(blob) => mine.blob = Some(blob),
        Err(error) => return Err(abandon(&mine, error)),
    }
    if let Some(blob) = &mine.blob
        && let Err(error) = repo.stage_blob(git, holder, MANIFEST, blob)
    {
        // Unless git was stopped midway, init staged nothing: an entry there
        // is another writer's even with init's blob.
        if !may_have_staged(&error) {
            mine.blob = None;
        }
        return Err(abandon(&mine, error));
    }
    #[cfg(test)]
    tests::inject(tests::Stage::InHolderWindow);
    // The last HEAD read before the commit: a worktree switched off the
    // workspace branch would take init's commit to the other branch (WR-05).
    let on = match repo.immediate_head_branch(git, holder) {
        Ok(on) => on,
        Err(error) => return Err(abandon(&mine, error)),
    };
    if on.as_deref() != Some(workspace_ref) {
        let left = undo(repo, git, holder, workspace_ref, &tip, &mine);
        return Ok(refused(report, switched(on, left)));
    }
    #[cfg(test)]
    tests::inject(tests::Stage::AfterHeadCheck);
    let message = init_message(run);
    let committed = repo.commit_only(git, holder, MANIFEST, &message);
    #[cfg(test)]
    let committed = tests::commit_result(committed);
    match committed {
        Ok(()) => {
            #[cfg(test)]
            tests::inject(tests::Stage::AfterHolderCommit);
        }
        Err(git::Error::GitFailed { stderr, .. }) => {
            // git left HEAD and the path staged; the undo never fails the
            // run, so the refusal always carries git's stderr (T-12-39).
            let left = undo(repo, git, holder, workspace_ref, &tip, &mine);
            return Ok(refused(
                report,
                Refusal::CommitFailed {
                    stderr: bounded_stderr(&stderr),
                    left,
                    worktree: Some(holder.to_path_buf()),
                },
            ));
        }
        // git may have been stopped after it moved the branch: the undo then
        // finds another tip and touches nothing.
        Err(error) => return Err(abandon(&mine, error)),
    }
    match settle_holder_commit(repo, git, holder, workspace_ref, &tip, &proposal, run)? {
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
/// for it: init's commit message ends with this run's line,
/// `Wsx-Init-Run: <run>`, and the commit's own message must carry exactly
/// that line (WR-10, D-34). A commit's shape alone is never that evidence,
/// and no copy made before the run, nor any earlier run's commit, can
/// carry the line, whatever a hook does with it.
///
/// Judge the workspace ref's shape, then check a switched holder for this
/// run's commit. A proven holder commit takes precedence over a matching
/// workspace commit without this run's line, or a Changed workspace
/// commit. Otherwise the workspace verdict controls: Verified writes keys
/// without requiring the run line (D-26), Moved refuses without naming an
/// unproven commit (D-28), and Changed names only a proven manifest
/// commit. A proven unborn HEAD contributes no holder commit. If holder
/// evidence cannot be read consistently, keep any verified workspace
/// evidence for recovery and leave config alone. If neither location
/// settles the result, refuse without a commit.
///
/// Reflogs play no part: init names its own commit with no reflog at
/// all, and an entry a hook logs names nothing. A commit-msg or
/// prepare-commit-msg hook that drops the line, or a failed read of the
/// commit, names no commit (fail-safe), and each step keeps its kind.
fn settle_holder_commit(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    workspace_ref: &[u8],
    tip: &ObjectId,
    proposal: &[u8],
    run: &str,
) -> Result<Result<ObjectId, Refusal>, model::Error> {
    let workspace = match ref_target(repo, git, workspace_ref)? {
        Some(target) if target != *tip => {
            let verdict = verify_commit(repo, git, tip, &target, proposal)?;
            Some((target, verdict))
        }
        _ => None,
    };
    let uncertain = |problem: String| {
        let verified = workspace
            .as_ref()
            .and_then(|(target, verdict)| (*verdict == Verdict::Verified).then_some(target));
        Refusal::HolderSettlementUncertain {
            worktree: holder.to_path_buf(),
            workspace_ref: workspace_ref.to_vec(),
            verified_workspace: verified.is_some(),
            commit: verified
                .filter(|target| made_by_this_run(repo, git, run, target))
                .cloned(),
            diagnostic: crate::cut::report::safe_diagnostic(&bounded_stderr(problem.as_bytes())),
        }
    };
    let (on, head) = match settled_holder_head(repo, git, holder) {
        Ok(state) => state,
        Err(problem) => return Ok(Err(uncertain(problem))),
    };
    let switched = |commit: Option<ObjectId>| Refusal::HolderSwitched {
        worktree: holder.to_path_buf(),
        from: workspace_ref.to_vec(),
        branch: on.clone(),
        commit,
        committed: true,
        left: None,
    };
    if on.as_deref() != Some(workspace_ref)
        && let Some(head) = head
    {
        let own = match is_init_commit(repo, git, run, tip, &head, proposal) {
            Ok(own) => own,
            Err(error) => return Ok(Err(uncertain(error.to_string()))),
        };
        if own
            && workspace.as_ref().is_none_or(|(target, verdict)| {
                *verdict == Verdict::Changed || !made_by_this_run(repo, git, run, target)
            })
        {
            return Ok(Err(switched(Some(head))));
        }
    }
    match workspace {
        Some((target, Verdict::Verified)) => Ok(Ok(target)),
        Some((target, Verdict::Moved)) => {
            let commit = made_by_this_run(repo, git, run, &target).then_some(target);
            Ok(Err(Refusal::WorkspaceMoved {
                expected: tip.clone(),
                commit,
                committed: true,
            }))
        }
        Some((target, Verdict::Changed)) => {
            let commit = is_changed_init_commit(repo, git, run, &target)?.then_some(target);
            Ok(Err(Refusal::HookChangedCommit {
                commit,
                on_branch: true,
            }))
        }
        None => Ok(Err(switched(None))),
    }
}

/// The immediate holder branch and its commit. An unborn branch has no
/// commit. A symbolic branch alias or a change during the probes leaves
/// holder state uncertain. These reads sample the holder twice without
/// locking HEAD or its branch.
fn settled_holder_head(
    repo: &Repo,
    git: &Git,
    holder: &Path,
) -> Result<(Option<Vec<u8>>, Option<ObjectId>), String> {
    let branch = repo
        .immediate_head_branch(git, holder)
        .map_err(|error| error.to_string())?;
    let head = || {
        repo.worktree_head(git, holder)
            .map_err(|error| error.to_string())
    };
    let branch_commit = |full: &[u8]| match repo
        .exact_ref(git, full)
        .map_err(|error| error.to_string())?
    {
        ExactRef::Absent => Ok(None),
        ExactRef::Direct(id) => Ok(Some(id)),
        ExactRef::Symbolic(_) => Err("the immediate HEAD target is itself symbolic".to_owned()),
    };
    let commit = if let Some(full) = branch.as_deref() {
        if !full
            .strip_prefix(b"refs/heads/")
            .is_some_and(git::is_branch_name)
        {
            return Err("the immediate HEAD target is not a valid local branch".to_owned());
        }
        let commit = branch_commit(full)?;
        if let Some(expected) = &commit
            && head()? != *expected
        {
            return Err("the holder's HEAD commit changed during settlement".to_owned());
        }
        commit
    } else {
        Some(head()?)
    };
    if repo
        .immediate_head_branch(git, holder)
        .map_err(|error| error.to_string())?
        != branch
    {
        return Err("the holder's immediate HEAD changed during settlement".to_owned());
    }
    let confirmed = match branch.as_deref() {
        Some(full) => branch_commit(full)?,
        None => Some(head()?),
    };
    if confirmed != commit {
        return Err("the holder's HEAD commit or ref state changed during settlement".to_owned());
    }
    Ok((branch, commit))
}

/// Whether `commit` was made by this run: one line of its own message,
/// read from the commit object after the commit (`Repo::commit_message`,
/// no replace ref, graft or shallow file), equals `run_line(run)` exactly
/// (D-34). No prefix match, no trimming and no subject check: another
/// run's id, a prefix of this one, or a line that only starts with this
/// run's line is not it. No copy made before the run and no earlier run's
/// commit can carry the line, whatever a hook does with it (cherry-pick,
/// `commit -C`, amend, `am`). A message without the line, as after a
/// commit-msg or prepare-commit-msg hook that drops it, and a failed read
/// are false, which names no commit (fail-safe). Reflogs play no part.
fn made_by_this_run(repo: &Repo, git: &Git, run: &str, commit: &ObjectId) -> bool {
    let Ok(message) = repo.commit_message(git, commit) else {
        return false;
    };
    let line = run_line(run);
    message
        .split(|byte| *byte == b'\n')
        .any(|each| each == line.as_slice())
}

/// Whether `commit`, the holder's HEAD, is init's commit on the holder
/// path: not `tip`, made by this run (`made_by_this_run`: its message
/// carries this run's line, checked first so a commit without that
/// evidence costs no tree diff), and `verify_commit` finds exactly an
/// added regular `.wsx.conf` holding `proposal` on its one parent
/// (Verified or Moved). Shape plus provenance: the one gate for naming the
/// holder's HEAD (CR-04, WR-10, D-34).
fn is_init_commit(
    repo: &Repo,
    git: &Git,
    run: &str,
    tip: &ObjectId,
    commit: &ObjectId,
    proposal: &[u8],
) -> Result<bool, git::Error> {
    Ok(commit != tip
        && made_by_this_run(repo, git, run, commit)
        && matches!(
            verify_commit(repo, git, tip, commit, proposal)?,
            Verdict::Verified | Verdict::Moved
        ))
}

/// Whether `commit` is init's commit as a hook changed it, on the tip or
/// on another writer's commit: its message carries this run's line
/// (`made_by_this_run`, checked first), and it has one parent P and adds
/// `.wsx.conf` to P. Provenance identifies the commit, so its parent need
/// not be the tip (WR-11); the shape check keeps a commit that is not a
/// manifest commit unnamed. The one gate for naming a holder-path
/// `hook_changed_commit` (D-26, checker W2, WR-10, D-34).
fn is_changed_init_commit(
    repo: &Repo,
    git: &Git,
    run: &str,
    commit: &ObjectId,
) -> Result<bool, git::Error> {
    if !made_by_this_run(repo, git, run, commit) {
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
    /// The blob init staged, once it may have staged one.
    blob: Option<ObjectId>,
}

/// Whether a staging child that failed with `error` can have written the
/// index: only one stopped by a signal or the time limit, as in a hook. One
/// that exited, or never ran, staged nothing.
fn may_have_staged(error: &git::Error) -> bool {
    matches!(
        error,
        git::Error::GitTimedOut { .. } | git::Error::GitFailed { status: None, .. }
    )
}

impl Mine<'_> {
    /// Whether `entry` is the one init staged: an ordinary file at stage 0
    /// with init's blob. An entry with that blob and another mode or stage is
    /// another writer's.
    fn owns(&self, entry: &IndexEntry) -> bool {
        entry.mode == MODE_BLOB && entry.stage == 0 && self.blob.as_ref() == Some(&entry.id)
    }
}

/// Undoes init's staging and file after git rejected the commit, or a step
/// before its verdict failed, on the holder path (D-26), touching only what
/// is init's own, and returns what it left; it never fails, so the run's own
/// error or refusal keeps its message (T-12-39). In order: a branch no longer at `tip` leaves everything (BranchMoved); an
/// existing manifest tracked by the current HEAD is left with its index; an
/// index entry `mine` does not own is another writer's and is left with
/// the file (Restaged, T-12-37); otherwise init's entry is removed by a
/// child that compares its blob under the index lock (`unstage_blob`), and
/// the index read again, because the entry can have changed before the lock
/// and a hook can stage the path again after it (#135): any entry found then
/// is left with the file, Restaged. Last, the file is removed when it is
/// still init's (`remove_own_file`, T-12-38). A failed read or removal is
/// UndoFailed.
fn undo(
    repo: &Repo,
    git: &Git,
    holder: &Path,
    workspace_ref: &[u8],
    tip: &ObjectId,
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
    // A switch can turn the staged blob into a clean tracked entry with
    // identical contents. Compare against the current checkout before cleanup.
    let tracked = repo.worktree_head(git, holder).and_then(|head| {
        repo.lookup_paths(git, &head, &[MANIFEST])
            .map(|entries| entries.into_iter().flatten().next().is_some())
    });
    match tracked {
        Ok(true) => return Some(Leftover::TrackedManifest),
        Ok(false) => {}
        Err(error) => return Some(failed(&error)),
    }
    let entry = match repo.staged_entry(git, holder, MANIFEST) {
        Ok(entry) => entry,
        Err(error) => return Some(failed(&error)),
    };
    // With nothing staged at the path any more, only the file can be left.
    if let Some(entry) = entry {
        if !mine.owns(&entry) {
            return Some(Leftover::Restaged);
        }
        let removed = repo.unstage_blob(git, holder, MANIFEST, &entry.id);
        // A failed removal is reported even when no entry is left: a git
        // stopped in a hook leaves a hook that can still stage the path.
        match (removed, repo.staged_entry(git, holder, MANIFEST)) {
            (Ok(()), Ok(None)) => {}
            (Err(error), Ok(Some(now))) if mine.owns(&now) => return Some(failed(&error)),
            (_, Ok(Some(_))) => return Some(Leftover::Restaged),
            (Err(error), _) | (Ok(()), Err(error)) => return Some(failed(&error)),
        }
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

/// Moves the direct, unheld `workspace_ref` from `tip` to `commit` in one
/// ref transaction. Rechecks the exact ref and worktree holders while Git
/// holds the prepared lock.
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
            if let Ok(observed) = repo.exact_ref(git, workspace_ref)
                && let Some(refusal) = check_publication_ref(observed, workspace_ref, tip)?
            {
                return Ok(Some(refusal));
            }
            return Err(error.into());
        }
    };
    #[cfg(test)]
    tests::inject(tests::Stage::AfterPrepare);
    let checks = || {
        let observed = repo.exact_ref(git, workspace_ref)?;
        if let Some(refusal) = check_publication_ref(observed, workspace_ref, tip)? {
            return Ok(Some(refusal));
        }
        // The prepared lock does not stop a checkout elsewhere (D-14).
        Ok(holder(repo, git, workspace_ref)?
            .map(|worktree| Refusal::WorkspaceCheckedOut { worktree }))
    };
    match checks() {
        Ok(None) => {}
        blocked => {
            transaction.abort();
            return blocked;
        }
    }
    if let Err(error) = transaction.commit() {
        // Git can publish before losing its reply. Keep the original
        // transaction error unless a fresh read proves the intended direct tip.
        if !matches!(repo.exact_ref(git, workspace_ref), Ok(ExactRef::Direct(id)) if &id == commit)
        {
            return Err(error.into());
        }
    }
    Ok(None)
}

/// Classifies the exact workspace ref for temporary publication.
fn check_publication_ref(
    observed: ExactRef,
    workspace_ref: &[u8],
    tip: &ObjectId,
) -> Result<Option<Refusal>, git::Error> {
    match observed {
        ExactRef::Direct(id) if &id == tip => Ok(None),
        ExactRef::Symbolic(target) => Err(git::Error::SymbolicRef {
            name: workspace_ref.to_vec(),
            target,
            fix: git::SymbolicFix::Keep,
        }),
        ExactRef::Absent | ExactRef::Direct(_) => Ok(Some(Refusal::WorkspaceMoved {
            expected: tip.clone(),
            commit: None,
            committed: false,
        })),
    }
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
    use std::cell::{Cell, RefCell};
    use std::path::{Path, PathBuf};

    use proptest::prelude::*;

    use super::{
        FileIdentity, MESSAGE, Mine, REFLOG, Verdict, apply, check_publication_ref, init_message,
        made_by_this_run, may_have_staged, verify_commit,
    };
    use crate::git::testing::Env;
    use crate::git::testing::{
        self, Scratch, T0, TICK, commit_all, git_in_env, git_ok, object_id, write,
    };
    use crate::git::{
        self, ExactRef, Git, IndexEntry, MODE_BLOB, MODE_EXECUTABLE, MODE_SYMLINK, ObjectId, Repo,
    };
    use crate::init::propose::Declarations;
    use crate::init::{Leftover, Outcome, Refusal, Report, Request, UsageProblem};
    use crate::model;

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

    thread_local! {
        static WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// Keeps a warning this thread's apply printed.
    pub(super) fn warned(line: &str) {
        WARNINGS.with_borrow_mut(|lines| lines.push(line.to_owned()));
    }

    /// Sets this thread's hook.
    fn set_hook(hook: impl FnMut(Stage) + 'static) {
        HOOK.set(Some(Box::new(hook)));
    }

    thread_local! {
        static RANDOM_SOURCE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    /// Points this thread's applies at `path` for the run id's random
    /// bytes, in place of `/dev/urandom`.
    fn set_random_source(path: &Path) {
        RANDOM_SOURCE.set(Some(path.to_path_buf()));
    }

    /// This thread's random source override, when one is set.
    pub(super) fn random_source() -> Option<PathBuf> {
        RANDOM_SOURCE.with_borrow(Clone::clone)
    }

    thread_local! {
        static COMMIT_TIMES_OUT: Cell<bool> = const { Cell::new(false) };
    }

    /// `result` of the holder's commit, or a timeout in its place when this
    /// thread's test asked for one: what the commit did stands, as when git
    /// is killed in a hook.
    pub(super) fn commit_result(result: Result<(), git::Error>) -> Result<(), git::Error> {
        if COMMIT_TIMES_OUT.get() {
            return Err(git::Error::GitTimedOut {
                argv: vec!["commit".into()],
                after: std::time::Duration::from_secs(1),
            });
        }
        result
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

    /// `wsx init --apply --only notes` in `work`: `apply`'s result.
    fn try_apply(
        scratch: &Scratch,
        work: &Path,
    ) -> Result<Result<Report, UsageProblem>, model::Error> {
        try_apply_with_env(scratch.env.clone(), work)
    }

    fn try_apply_with_env(
        env: Env,
        work: &Path,
    ) -> Result<Result<Report, UsageProblem>, model::Error> {
        let repo = Repo::discover(work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(env, &repo);
        let request = Request {
            declarations: Declarations {
                only: vec![b"notes".to_vec()],
                modified: Vec::new(),
            },
            apply: true,
            ..Request::default()
        };
        apply(&repo, &git, work, &request)
    }

    /// `wsx init --apply --only notes` in `work`: the report, or a failed
    /// test.
    fn run_apply(scratch: &Scratch, work: &Path) -> Report {
        try_apply(scratch, work)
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

    #[test]
    fn temporary_publish_checks_the_ref_after_prepare() {
        if testing::rerun_scrubbed() {
            return;
        }
        for fail_read in [false, true] {
            let scratch = Scratch::new("init prepared workspace read").expect("scratch");
            let work = fixture(&scratch, false);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let config = work.join(".git/config");
            let original_config = std::fs::read(&config).expect("read original config");
            let prepared = scratch.root.join("prepared");
            let marker = scratch.root.join("locked-read");
            let lock = work.join(format!(".git/{WORKSPACE_REF}.lock"));
            let failure = if fail_read {
                "echo 'prepared workspace ref unreadable' >&2\nexit 19"
            } else {
                ""
            };
            let env = testing::fake_git(
                &scratch,
                &format!(
                    "if [ -f {} ] && [ -f {} ] && [ \"$#\" -eq 4 ] && \
                     [ \"$1\" = '--no-lazy-fetch' ] && [ \"$2\" = show-ref ] && \
                     [ \"$3\" = --exists ] && [ \"$4\" = '{WORKSPACE_REF}' ]; then\n\
                     printf 'read locked workspace ref\\n' > {}\n\
                     {failure}\nfi\nexec {} \"$@\"",
                    testing::sh_quote(&prepared),
                    testing::sh_quote(&lock),
                    testing::sh_quote(&marker),
                    testing::sh_quote(&testing::real_git()),
                ),
            );
            let prepared_marker = prepared.clone();
            let prepared_lock = lock.clone();
            set_hook(move |stage| {
                if stage == Stage::AfterPrepare {
                    assert!(
                        prepared_lock.is_file(),
                        "Git locked the expected workspace ref"
                    );
                    write(&prepared_marker, b"").expect("mark prepared");
                }
            });
            let result = try_apply_with_env(env, &work);
            assert!(prepared.is_file(), "the transaction reached prepare");
            assert!(!lock.exists(), "the prepared ref lock must be released");
            assert_eq!(
                std::fs::read(&marker).ok().as_deref(),
                Some(b"read locked workspace ref\n".as_slice()),
                "the exact workspace read must run while the prepared lock is held"
            );
            assert_no_init_worktree(&scratch, &work);
            if fail_read {
                let Err(model::Error::Git(git::Error::GitFailed { status, stderr, .. })) = result
                else {
                    panic!("expected a typed read error before commit, got {result:?}");
                };
                assert_eq!(status, Some(19));
                assert_eq!(stderr, b"prepared workspace ref unreadable\n");
                assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
                assert_eq!(std::fs::read(config).expect("read config"), original_config);
                assert_no_wsx_key(&scratch, &work);
            } else {
                let report = result.expect("apply").expect("usage");
                assert_eq!(report.outcome, Outcome::Applied, "{report:?}");
                assert_ne!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
                assert_ne!(std::fs::read(config).expect("read config"), original_config);
            }
        }
    }

    #[test]
    fn temporary_publish_refuses_a_symbolic_observation() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init prepared workspace kind").expect("scratch");
        let work = fixture(&scratch, false);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let target = "refs/heads/sibling";
        git_env(&scratch.env, &work, &["update-ref", target, &tip]);
        let ref_path = work.join(format!(".git/{WORKSPACE_REF}"));
        let config = work.join(".git/config");
        let original_ref = std::fs::read(&ref_path).expect("read original ref");
        let original_config = std::fs::read(&config).expect("read original config");
        let lock = work.join(format!(".git/{WORKSPACE_REF}.lock"));
        let marker = scratch.root.join("symbolic-read");
        // Substitute an observation while Git holds the real ref lock.
        let env = testing::fake_git(
            &scratch,
            &format!(
                "if [ -f {} ] && [ \"$#\" -eq 5 ] && \
                 [ \"$1\" = '--no-lazy-fetch' ] && [ \"$2\" = symbolic-ref ] && \
                 [ \"$3\" = -q ] && [ \"$4\" = --no-recurse ] && [ \"$5\" = '{WORKSPACE_REF}' ]; then\n\
                 printf '%s\\n' '{target}' | tee {}\n\
                 exit 0\nfi\nexec {} \"$@\"",
                testing::sh_quote(&lock),
                testing::sh_quote(&marker),
                testing::sh_quote(&testing::real_git()),
            ),
        );
        let result = try_apply_with_env(env, &work);
        assert!(
            !lock.exists(),
            "symbolic refusal must release the prepared lock"
        );
        assert_eq!(
            std::fs::read_to_string(marker).expect("read kind while prepared"),
            format!("{target}\n")
        );
        assert!(matches!(
            result,
            Err(model::Error::Git(git::Error::SymbolicRef {
                name,
                target: actual_target,
                fix: git::SymbolicFix::Keep,
            })) if name == WORKSPACE_REF.as_bytes() && actual_target == target.as_bytes()
        ));
        assert_eq!(std::fs::read(ref_path).expect("read ref"), original_ref);
        assert_eq!(tip_of(&scratch, &work, target), tip);
        assert_eq!(std::fs::read(config).expect("read config"), original_config);
        assert_no_init_worktree(&scratch, &work);
    }

    #[test]
    fn lost_publish_reply_requires_direct_new_tip() {
        if testing::rerun_scrubbed() {
            return;
        }
        for symbolic_observation in [false, true] {
            let scratch = Scratch::new("init lost publication reply").expect("scratch");
            let work = fixture(&scratch, false);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            git_env(&scratch.env, &work, &["remote", "add", "origin", "."]);
            git_env(
                &scratch.env,
                &work,
                &["update-ref", "refs/remotes/origin/develop", "develop"],
            );
            git_env(
                &scratch.env,
                &work,
                &[
                    "symbolic-ref",
                    "refs/remotes/origin/HEAD",
                    "refs/remotes/origin/develop",
                ],
            );
            let config = work.join(".git/config");
            let original_config = std::fs::read(&config).expect("read original config");
            let landed = scratch.root.join("git-committed");
            let marker = scratch.root.join("symbolic-read");
            let symbol = if symbolic_observation {
                format!(
                    "if [ -f {} ] && [ \"$#\" -eq 5 ] && \
                     [ \"$1\" = '--no-lazy-fetch' ] && [ \"$2\" = symbolic-ref ] && \
                     [ \"$3\" = -q ] && [ \"$4\" = --no-recurse ] && [ \"$5\" = '{WORKSPACE_REF}' ]; then\n\
                     printf '%s\\n' refs/heads/sibling | tee {}\n\
                     exit 0\nfi",
                    testing::sh_quote(&landed),
                    testing::sh_quote(&marker),
                )
            } else {
                String::new()
            };
            // Only the publication child loses its reply. Closing the
            // forwarded input at commit lets the real Git child finish.
            let real = testing::sh_quote(&testing::real_git());
            let reflog = std::str::from_utf8(REFLOG).expect("REFLOG is UTF-8");
            let env = testing::fake_git(
                &scratch,
                &format!(
                    "if [ \"$#\" -eq 5 ] && [ \"$1\" = update-ref ] && \
                     [ \"$2\" = --create-reflog ] && [ \"$3\" = -m ] && \
                     [ \"$4\" = '{reflog}' ] && [ \"$5\" = --stdin ]; then\n\
                     while IFS= read -r line; do\n\
                         printf '%s\\n' \"$line\"\n\
                         case \"$line\" in commit|abort) break;; esac\n\
                     done | {real} \"$@\" | while IFS= read -r line; do\n\
                         if [ \"$line\" = 'commit: ok' ]; then\n\
                             printf '%s\\n' \"$line\" > {}\n\
                         else\n\
                             printf '%s\\n' \"$line\"\n\
                         fi\n\
                     done\n\
                     exit 0\nfi\n{symbol}\nexec {real} \"$@\"",
                    testing::sh_quote(&landed),
                ),
            );
            let result = try_apply_with_env(env, &work);
            assert_eq!(
                std::fs::read_to_string(landed).expect("Git ack was consumed"),
                "commit: ok\n"
            );
            let lock = work.join(format!(".git/{WORKSPACE_REF}.lock"));
            assert!(
                !lock.exists(),
                "Git must release the lock after the lost reply"
            );
            let published = tip_of(&scratch, &work, WORKSPACE_REF);
            assert_ne!(published, tip);
            assert_eq!(
                git_env(
                    &scratch.env,
                    &work,
                    &["rev-parse", &format!("{published}^")]
                ),
                tip
            );
            assert_eq!(
                git_ok(&scratch, &work, ["show", &format!("{published}:.wsx.conf")])
                    .expect("manifest bytes"),
                PROPOSAL
            );
            assert_no_init_worktree(&scratch, &work);
            if symbolic_observation {
                let Err(model::Error::Git(git::Error::GitFailed { argv, .. })) = result else {
                    panic!("expected the original publication error, got {result:?}");
                };
                assert_eq!(argv.first().expect("transaction command"), "update-ref");
                assert_eq!(
                    std::fs::read_to_string(marker).expect("read kind after commit attempt"),
                    "refs/heads/sibling\n"
                );
                assert_eq!(std::fs::read(config).expect("read config"), original_config);
                assert_no_wsx_key(&scratch, &work);
            } else {
                let report = result.expect("apply").expect("usage");
                assert_eq!(report.outcome, Outcome::Applied, "{report:?}");
                assert_eq!(
                    report.commit.expect("published commit").to_string(),
                    published
                );
                for (key, value) in [
                    ("wsx.sourceBranch", "workspace/dev"),
                    ("wsx.baseRef", "develop"),
                    ("wsx.baseRemote", "origin"),
                    ("wsx.pushRemote", "origin"),
                ] {
                    assert_eq!(
                        git_env(&scratch.env, &work, &["config", "--local", "--get", key]),
                        value,
                        "{key}"
                    );
                }
                assert!(!marker.exists());
            }
        }
    }

    /// The publication decision takes the kind of the exact ref into account
    /// independently of the names and of any resolved object ID.
    #[test]
    fn temporary_publication_requires_a_direct_expected_ref() {
        let tip = ObjectId::from_hex(b"1111111111111111111111111111111111111111").expect("tip ID");
        let other =
            ObjectId::from_hex(b"2222222222222222222222222222222222222222").expect("other ID");
        let config = ProptestConfig {
            cases: 32,
            failure_persistence: None,
            ..ProptestConfig::default()
        };
        proptest!(config, |(branch in "[a-z]{1,16}", sibling in "[a-z]{1,16}")| {
            let workspace_ref = format!("refs/heads/workspace/{branch}");
            let name = workspace_ref.as_bytes();
            prop_assert!(matches!(
                check_publication_ref(ExactRef::Direct(tip.clone()), name, &tip),
                Ok(None)
            ));
            for observed in [ExactRef::Direct(other.clone()), ExactRef::Absent] {
                let moved = check_publication_ref(observed, name, &tip);
                let expected = match moved {
                    Ok(Some(Refusal::WorkspaceMoved {
                        expected, commit: None, committed: false,
                    })) => expected,
                    other => panic!("expected workspace_moved, got {other:?}"),
                };
                prop_assert_eq!(&expected, &tip);
            }
            for namespace in ["sibling", "missing"] {
                let target = format!("refs/heads/{namespace}/{sibling}").into_bytes();
                let result = check_publication_ref(ExactRef::Symbolic(target.clone()), name, &tip);
                let (reported_name, reported_target) = match result {
                    Err(git::Error::SymbolicRef { name, target, fix: git::SymbolicFix::Keep }) => {
                        (name, target)
                    }
                    other => panic!("expected symbolic_ref, got {other:?}"),
                };
                prop_assert_eq!(reported_name, name);
                prop_assert_eq!(reported_target, target);
            }
        });
    }

    /// The `.wsx.conf` entry of `work`'s standard index, empty when none.
    fn manifest_entry(scratch: &Scratch, work: &Path) -> String {
        git_env(
            &scratch.env,
            work,
            &["ls-files", "--stage", "--", ".wsx.conf"],
        )
    }

    /// A git that, while `mark` exists, runs `before` and fails each child
    /// whose arguments contain `wanted`; with `once`, only the first one.
    fn failing_git(scratch: &Scratch, mark: &Path, wanted: &str, before: &str, once: bool) -> Env {
        let spent = if once {
            format!("rm -f {}", testing::sh_quote(mark))
        } else {
            ":".to_owned()
        };
        testing::fake_git(
            scratch,
            &format!(
                "if [ -f {} ]; then case \" $* \" in *' {wanted} '*)\n\
                 {before}\n{spent}\necho 'fault injected by fixture' >&2\nexit 19;;\nesac; fi\n\
                 exec {} \"$@\"",
                testing::sh_quote(mark),
                testing::sh_quote(&testing::real_git()),
            ),
        )
    }

    /// The error `wsx init --apply` ends in; fails the test on a report.
    fn apply_error(env: Env, work: &Path) -> String {
        match try_apply_with_env(env, work) {
            Err(error) => error.to_string(),
            Ok(Ok(report)) => panic!("expected an error, got {:?}", report.outcome),
            Ok(Err(problem)) => panic!("usage: {}", problem.0),
        }
    }

    /// The undo owns an index entry only when its blob, mode and stage are all
    /// those of the entry init staged.
    #[test]
    fn staged_entry_is_owned_only_on_proof() {
        let config = ProptestConfig {
            failure_persistence: None,
            ..ProptestConfig::default()
        };
        proptest!(config, |(
            mine in "[0-9a-f]{40}", other in "[0-9a-f]{40}", same in any::<bool>(),
            mode in prop_oneof![
                3 => Just(MODE_BLOB), 1 => Just(MODE_EXECUTABLE), 1 => Just(MODE_SYMLINK)
            ],
            stage in prop_oneof![3 => Just(0u8), 1 => 1u8..4],
        )| {
            let blob = ObjectId::for_test(&mine);
            let id = if same { blob.clone() } else { ObjectId::for_test(&other) };
            let expected = id == blob && mode == MODE_BLOB && stage == 0;
            let own = Mine {
                path: Path::new(".wsx.conf"),
                proposal: PROPOSAL,
                identity: FileIdentity { dev: 0, ino: 0, born: None },
                blob: Some(blob.clone()),
            };
            let entry = IndexEntry { mode, id, stage };
            prop_assert_eq!(own.owns(&entry), expected);
            prop_assert!(!Mine { blob: None, ..own }.owns(&entry), "nothing was staged");
        });
    }

    /// A child that fails before the commit (WR-09): the original error comes
    /// back, and init's file and entry are gone, so the same apply then
    /// succeeds. Covers the blob write after the file is created and the last
    /// HEAD read after it is staged.
    #[test]
    fn failed_step_before_the_commit_is_undone() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (wanted, late) in [("hash-object -w", false), ("symbolic-ref", true)] {
            let scratch = Scratch::new("init-post-stage-read").expect("scratch");
            let work = fixture(&scratch, true);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let mark = scratch.root.join("fail-reads");
            if late {
                let armed = mark.clone();
                set_hook(move |stage| {
                    if stage == Stage::InHolderWindow {
                        write(&armed, b"").expect("arm the fault");
                    }
                });
            } else {
                write(&mark, b"").expect("arm the fault");
            }
            let env = failing_git(&scratch, &mark, wanted, ":", true);
            let error = apply_error(env, &work);
            HOOK.set(None);
            assert!(error.contains("fault injected by fixture"), "{error}");
            assert!(!mark.exists(), "{wanted}: the fault was never reached");
            assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip, "{wanted}");
            assert_eq!(manifest_entry(&scratch, &work), "", "{wanted}: index entry");
            assert!(!work.join(".wsx.conf").exists(), "{wanted}: file");
            assert_no_wsx_key(&scratch, &work);
            assert_eq!(run_apply(&scratch, &work).outcome, Outcome::Applied);
        }
    }

    /// An entry the undo cannot read is unproven: it stays, with the file, and
    /// the refusal carries both git's rejection and the failed read (T-12-37).
    #[test]
    fn unread_entry_keeps_what_init_cannot_prove() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init-unread-entry").expect("scratch");
        let work = fixture(&scratch, true);
        reject_commits(&work);
        let mark = scratch.root.join("fail-reads");
        write(&mark, b"").expect("arm the fault");
        let env = failing_git(&scratch, &mark, "ls-files --stage", ":", false);
        let report = apply_report(env, &work);
        match refusal_of(&report) {
            Refusal::CommitFailed {
                stderr,
                left: Some(Leftover::UndoFailed { error }),
                ..
            } => {
                assert!(stderr.contains("rejected"), "{stderr}");
                assert!(error.contains("fault injected by fixture"), "{error}");
            }
            other => panic!("expected commit_failed with a failed undo, got {other:?}"),
        }
        assert!(!manifest_entry(&scratch, &work).is_empty(), "index entry");
        assert!(work.join(".wsx.conf").is_file(), "file");
        assert_no_wsx_key(&scratch, &work);
    }

    /// The report of `wsx init --apply` with `env`; fails the test on an error.
    fn apply_report(env: Env, work: &Path) -> Report {
        try_apply_with_env(env, work)
            .unwrap_or_else(|err| panic!("apply: {err}"))
            .unwrap_or_else(|problem| panic!("usage: {}", problem.0))
    }

    /// Another writer stages the path between init's check and its staging
    /// (#135): git refuses init's entry, or finds the index locked, and the
    /// other one stays with the file, even when it holds init's own blob.
    #[test]
    fn entry_staged_before_init_stages_is_kept() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (same, locked) in [(false, false), (true, false), (true, true)] {
            WARNINGS.take();
            let scratch = Scratch::new("init-stage-race").expect("scratch");
            let work = fixture(&scratch, true);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let git = testing::sh_quote(&testing::real_git());
            // Once only: the undo's own removal runs the real git.
            let raced = testing::sh_quote(&scratch.root.join("raced"));
            let blob = if same {
                format!("$({git} hash-object -w .wsx.conf)")
            } else {
                tip_of(&scratch, &work, "HEAD:a.txt")
            };
            let run = if locked {
                format!(
                    ": > .git/index.lock; {git} \"$@\"; code=$?; rm -f .git/index.lock; exit $code"
                )
            } else {
                format!("exec {git} \"$@\"")
            };
            let env = testing::fake_git(
                &scratch,
                &format!(
                    "case \" $* \" in *' apply --cached '*) if [ ! -f {raced} ]; then : > {raced}; {git} update-index --add \
                     --cacheinfo 100644,{blob},.wsx.conf || exit 2\n{run}; fi;; esac\nexec {git} \"$@\""
                ),
            );
            let error = apply_error(env, &work);
            let refusal = if locked {
                "index.lock"
            } else {
                "already exists in index"
            };
            assert!(error.contains(refusal), "{error}");
            let staged = if same {
                git_env(&scratch.env, &work, &["hash-object", ".wsx.conf"])
            } else {
                blob
            };
            assert_eq!(
                manifest_entry(&scratch, &work),
                format!("100644 {staged} 0\t.wsx.conf"),
                "same {same}, locked {locked}: entry"
            );
            assert!(work.join(".wsx.conf").is_file(), "same {same}: file");
            let warnings = WARNINGS.take().join("\n");
            assert!(
                warnings.contains("cannot confirm as its own")
                    && warnings.contains("ls-files --stage -- .wsx.conf"),
                "{warnings}"
            );
            assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// Only a git stopped midway leaves open whether it staged init's entry:
    /// one that exited with any code, or never started, did not (#135).
    #[test]
    fn only_a_stopped_git_may_have_staged() {
        let failed = |status| git::Error::GitFailed {
            argv: vec!["apply".into()],
            status,
            stderr: Vec::new(),
        };
        proptest!(|(code in any::<i32>())| {
            prop_assert!(!may_have_staged(&failed(Some(code))));
        });
        assert!(may_have_staged(&failed(None)));
        assert!(may_have_staged(&git::Error::GitTimedOut {
            argv: vec!["apply".into()],
            after: std::time::Duration::from_secs(1),
        }));
        assert!(!may_have_staged(&git::Error::Io {
            what: "spawn git apply".to_owned(),
            source: std::io::ErrorKind::WouldBlock.into(),
        }));
    }

    /// Attributes only the index holds, a clean filter that never repeats
    /// itself and one that needs the file on disk: init still knows its own
    /// entry, so a rejected commit leaves nothing (#135).
    #[test]
    fn filtered_manifest_is_still_undone() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (clean, in_index_only) in [
            ("tr a-z A-Z", true),
            ("cat; date +%N", false),
            ("test -f %f && cat", false),
        ] {
            let scratch = Scratch::new("init-filtered-undo").expect("scratch");
            let work = fixture(&scratch, true);
            let attributes = work.join(".gitattributes");
            write(&attributes, b".wsx.conf filter=f\n").expect("write the attributes");
            for args in [
                ["config", "filter.f.clean", clean].as_slice(),
                &["config", "filter.f.required", "true"],
                &["add", ".gitattributes"],
            ] {
                git_env(&scratch.env, &work, args);
            }
            if in_index_only {
                std::fs::remove_file(&attributes).expect("remove the attributes");
            }
            reject_commits(&work);
            let report = run_apply(&scratch, &work);
            match refusal_of(&report) {
                Refusal::CommitFailed { stderr, left, .. } => {
                    assert!(stderr.contains("rejected"), "{clean}: {stderr}");
                    assert_eq!(left, &None, "{clean}");
                }
                other => panic!("{clean}: expected commit_failed, got {other:?}"),
            }
            assert_eq!(manifest_entry(&scratch, &work), "", "{clean}: entry");
            assert!(!work.join(".wsx.conf").exists(), "{clean}: file");
        }
    }

    /// The undo's removal, or its read after the removal, fails: the refusal
    /// carries the failed step and the file stays, even with no entry left.
    #[test]
    fn failed_undo_step_is_reported() {
        if testing::rerun_scrubbed() {
            return;
        }
        // Whether the removal runs before its child fails, and which child fails.
        for (removed, wanted, entry_stays) in [
            (true, "apply --cached", false),
            (false, "apply --cached", true),
            (true, "ls-files --stage", false),
        ] {
            let scratch = Scratch::new("init-undo-step-fails").expect("scratch");
            let work = fixture(&scratch, true);
            let armed = scratch.root.join("armed");
            let done = scratch.root.join("removed");
            let (armed, done) = (testing::sh_quote(&armed), testing::sh_quote(&done));
            install_pre_commit(
                &work,
                format!(": > {armed}\necho rejected >&2\nexit 1\n").as_bytes(),
            );
            let git = testing::sh_quote(&testing::real_git());
            let fault = "echo 'fault injected by fixture' >&2; exit 19";
            let on_apply = match (wanted, removed) {
                ("apply --cached", true) => format!("{git} \"$@\" || exit 2; {fault}"),
                ("apply --cached", false) => fault.to_owned(),
                _ => format!(": > {done}; exec {git} \"$@\""),
            };
            let env = testing::fake_git(
                &scratch,
                &format!(
                    "if [ -f {armed} ]; then case \" $* \" in\n\
                     *' apply --cached '*) {on_apply};;\n\
                     *' ls-files --stage '*) [ ! -f {done} ] || {{ {fault}; }};;\n\
                     esac; fi\nexec {git} \"$@\""
                ),
            );
            let report = apply_report(env, &work);
            match refusal_of(&report) {
                Refusal::CommitFailed {
                    left: Some(Leftover::UndoFailed { error }),
                    ..
                } => assert!(error.contains("fault injected by fixture"), "{error}"),
                other => panic!("{wanted} {removed}: expected a failed undo, got {other:?}"),
            }
            assert_eq!(
                !manifest_entry(&scratch, &work).is_empty(),
                entry_stays,
                "{wanted} {removed}: entry"
            );
            assert!(work.join(".wsx.conf").is_file(), "{wanted} {removed}: file");
        }
    }

    /// Another writer changes the entry in a window around the undo of a
    /// rejected commit (#135): right after init stages it, between the
    /// undo's check and its removal, or right after the removal. Each time the
    /// other entry and the file stay and the refusal says so. Control: the
    /// same hooks with no change leave nothing.
    #[test]
    fn rollback_keeps_an_entry_changed_in_any_window() {
        if testing::rerun_scrubbed() {
            return;
        }
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Window {
            Control,
            AfterAdd,
            AfterAddMode,
            BeforeRemoval,
            AfterRemoval,
            AfterRemovalSameBlob,
        }
        for window in [
            Window::Control,
            Window::AfterAdd,
            Window::AfterAddMode,
            Window::BeforeRemoval,
            Window::AfterRemoval,
            Window::AfterRemovalSameBlob,
        ] {
            let scratch = Scratch::new("init-undo-window").expect("scratch");
            let work = fixture(&scratch, true);
            let other = tip_of(&scratch, &work, "HEAD:a.txt");
            write(&scratch.root.join("proposal"), PROPOSAL).expect("write the proposal");
            let own = scratch.root.join("proposal");
            let own = git_env(
                &scratch.env,
                &work,
                &["hash-object", "-w", own.to_str().expect("a UTF-8 path")],
            );
            let mark = scratch.root.join("armed");
            write(&mark, b"").expect("arm the writer");
            let armed = testing::sh_quote(&mark);
            let rejected = testing::sh_quote(&scratch.root.join("rejected"));
            install_pre_commit(
                &work,
                format!(": > {rejected}\necho rejected >&2\nexit 1\n").as_bytes(),
            );
            let git = testing::sh_quote(&testing::real_git());
            let put = |mode: &str, blob: &str| {
                format!(
                    "rm -f {armed}; {git} update-index --add --cacheinfo {mode},{blob},.wsx.conf"
                )
            };
            let gone = format!("[ -z \"$({git} ls-files --stage -- .wsx.conf)\" ] || exit 0\n");
            let (hook, expected) = match window {
                Window::Control => (":".to_owned(), None),
                Window::AfterAdd => (put("100644", &other), Some(("100644", &other))),
                Window::AfterAddMode => (put("100755", &own), Some(("100755", &own))),
                Window::BeforeRemoval => (":".to_owned(), Some(("100644", &other))),
                Window::AfterRemoval => (gone + &put("100644", &other), Some(("100644", &other))),
                Window::AfterRemovalSameBlob => {
                    (gone + &put("100644", &own), Some(("100644", &own)))
                }
            };
            install_hook(
                &work,
                "post-index-change",
                format!("[ -f {armed} ] || exit 0\n{hook}\n").as_bytes(),
            );
            let env = if window == Window::BeforeRemoval {
                testing::fake_git(
                    &scratch,
                    &format!(
                        "case \" $* \" in *' apply --cached '*) if [ -f {rejected} ]; then {} || exit 2; fi;; esac\nexec {git} \"$@\"",
                        put("100644", &other)
                    ),
                )
            } else {
                scratch.env.clone()
            };
            let report = apply_report(env, &work);
            match refusal_of(&report) {
                Refusal::CommitFailed { stderr, left, .. } => {
                    assert!(stderr.contains("rejected"), "{window:?}: {stderr}");
                    let named = expected.map(|_| Leftover::Restaged);
                    assert_eq!(left, &named, "{window:?}");
                }
                other => panic!("{window:?}: expected commit_failed, got {other:?}"),
            }
            assert_eq!(
                mark.exists(),
                window == Window::Control,
                "{window:?}: the writer ran"
            );
            let entry = expected
                .map(|(mode, blob)| format!("{mode} {blob} 0\t.wsx.conf"))
                .unwrap_or_default();
            assert_eq!(manifest_entry(&scratch, &work), entry, "{window:?}: entry");
            assert_eq!(
                work.join(".wsx.conf").is_file(),
                expected.is_some(),
                "{window:?}: file"
            );
            if expected.is_some() {
                assert_holder_inspection(&report, &work);
            }
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// A commit that times out (WR-09). A git that ended without a commit
    /// has its staging undone. One that committed keeps the branch, entry
    /// and file. One killed in its pre-commit hook leaves its index lock,
    /// so the undo cannot remove the entry and leaves it with the file.
    #[test]
    fn timed_out_commit_undoes_only_an_uncommitted_manifest() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (hook, committed, stays) in [
            (Some("exit 1\n"), false, false),
            (None, true, true),
            (Some("kill -9 $PPID\n"), false, true),
        ] {
            let scratch = Scratch::new("init-commit-timeout").expect("scratch");
            let work = fixture(&scratch, true);
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            if let Some(body) = hook {
                install_pre_commit(&work, format!("#!/bin/sh\n{body}").as_bytes());
            }
            COMMIT_TIMES_OUT.set(true);
            let result = try_apply(&scratch, &work);
            COMMIT_TIMES_OUT.set(false);
            assert!(
                matches!(
                    result,
                    Err(model::Error::Git(git::Error::GitTimedOut { .. }))
                ),
                "{hook:?}: expected the timeout"
            );
            assert_eq!(
                tip_of(&scratch, &work, WORKSPACE_REF) != tip,
                committed,
                "{hook:?}: the fixture's commit"
            );
            assert_eq!(
                work.join(".git/index.lock").exists(),
                !committed && stays,
                "{hook:?}: the killed git's lock"
            );
            assert_eq!(
                !manifest_entry(&scratch, &work).is_empty(),
                stays,
                "{hook:?}: index entry"
            );
            assert_eq!(work.join(".wsx.conf").is_file(), stays, "{hook:?}: file");
            assert_no_wsx_key(&scratch, &work);
        }
    }

    /// A staging child killed after it wrote the index, as one stopped in a
    /// post-index-change hook does: the entry and the file are both undone.
    #[test]
    fn failed_add_that_staged_is_undone() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init-add-fails-late").expect("scratch");
        let work = fixture(&scratch, true);
        let mark = scratch.root.join("fail-add");
        write(&mark, b"").expect("arm the fault");
        let before = format!(
            "{} \"$@\" || exit 2\nrm -f {}\necho 'fault injected by fixture' >&2\nkill -9 $$",
            testing::sh_quote(&testing::real_git()),
            testing::sh_quote(&mark)
        );
        let env = failing_git(&scratch, &mark, "apply --cached", &before, true);
        let error = apply_error(env, &work);
        assert!(error.contains("fault injected by fixture"), "{error}");
        assert_eq!(manifest_entry(&scratch, &work), "", "index entry");
        assert!(!work.join(".wsx.conf").exists(), "file");
        assert_eq!(run_apply(&scratch, &work).outcome, Outcome::Applied);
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

    #[test]
    fn holder_alias_added_after_staging_refuses_before_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        const ALIAS: &str = "refs/heads/holder-alias";
        let scratch = Scratch::new("init late holder alias").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let config = work.join(".git/config");
        let original_config = std::fs::read(&config).expect("read config");
        let (env, dir) = (scratch.env.clone(), work.clone());
        set_hook(move |stage| {
            if stage == Stage::InHolderWindow {
                git_env(&env, &dir, &["symbolic-ref", ALIAS, WORKSPACE_REF]);
                git_env(&env, &dir, &["symbolic-ref", "HEAD", ALIAS]);
                assert_eq!(
                    git_env(&env, &dir, &["symbolic-ref", "HEAD"]),
                    WORKSPACE_REF
                );
            }
        });
        let report = run_apply(&scratch, &work);
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip, "{report:?}");
        assert!(matches!(
            refusal_of(&report),
            Refusal::HolderSwitched { branch: Some(branch), committed: false, left: None, .. }
                if branch == ALIAS.as_bytes()
        ));
        assert_eq!(
            git_env(
                &scratch.env,
                &work,
                &["symbolic-ref", "--no-recurse", "HEAD"]
            ),
            ALIAS
        );
        assert!(
            git_env(
                &scratch.env,
                &work,
                &["ls-files", "--stage", "--", ".wsx.conf"]
            )
            .is_empty()
        );
        assert!(!work.join(".wsx.conf").exists());
        assert_eq!(std::fs::read(config).expect("read config"), original_config);
        assert_no_wsx_key(&scratch, &work);
    }

    #[test]
    fn holder_rollback_preserves_a_checkout_tracking_the_same_manifest() {
        if testing::rerun_scrubbed() {
            return;
        }
        for reject in [false, true] {
            let scratch = Scratch::new("init-rollback-tracked-manifest").expect("scratch");
            let work = fixture(&scratch, true);
            git_env(&scratch.env, &work, &["switch", "-qc", "other"]);
            write(&work.join(".wsx.conf"), PROPOSAL).expect("write manifest");
            commit_all(&scratch, &work, "other manifest", T0 + 2 * TICK).expect("commit manifest");
            git_env(&scratch.env, &work, &["switch", "-q", "workspace/dev"]);
            if reject {
                reject_commits(&work);
            }
            let (env, dir) = (scratch.env.clone(), work.clone());
            let before = std::rc::Rc::new(RefCell::new(None));
            let seen = before.clone();
            let snapshot = |env: &Env, dir: &Path| {
                (
                    git_env(env, dir, &["symbolic-ref", "HEAD"]),
                    git_env(env, dir, &["rev-parse", "HEAD"]),
                    git_env(env, dir, &["ls-files", "--stage"]),
                    std::fs::read(dir.join(".wsx.conf")),
                    git_env(env, dir, &["status", "--porcelain"]),
                )
            };
            set_hook(move |stage| {
                if stage
                    == if reject {
                        Stage::AfterHeadCheck
                    } else {
                        Stage::InHolderWindow
                    }
                {
                    git_env(&env, &dir, &["switch", "-q", "other"]);
                    let switched = snapshot(&env, &dir);
                    assert_eq!(switched.0, "refs/heads/other");
                    assert!(
                        switched.4.is_empty(),
                        "switch should leave a clean checkout"
                    );
                    seen.replace(Some(switched));
                }
            });
            let report = run_apply(&scratch, &work);
            let refusal = refusal_of(&report);
            assert_eq!(
                refusal.kind(),
                if reject {
                    "commit_failed"
                } else {
                    "holder_switched"
                }
            );
            let (branch, head, index, bytes, status) =
                before.borrow_mut().take().expect("switch ran");
            let after = snapshot(&scratch.env, &work);
            assert_eq!(after.0, branch);
            assert_eq!(after.1, head);
            assert_eq!(
                after.2, index,
                "rollback changed the other checkout's index"
            );
            assert_eq!(
                after.3.expect("preserved file"),
                bytes.expect("tracked file")
            );
            assert_eq!(after.4, status);
            assert_no_wsx_key(&scratch, &work);
            assert!(
                refusal
                    .message()
                    .contains("current checkout tracks .wsx.conf")
            );
            assert!(!human_lines(&report).join("\n").contains("git rm --cached"));
            match refusal {
                Refusal::HolderSwitched { left, .. } | Refusal::CommitFailed { left, .. } => {
                    assert_eq!(left, &Some(Leftover::TrackedManifest));
                }
                other => panic!("unexpected refusal: {other:?}"),
            }
        }
    }

    /// The holder has its own tracked copy of the same manifest bytes.
    fn rollback_destination(scratch: &Scratch) -> PathBuf {
        let work = fixture(scratch, true);
        git_env(&scratch.env, &work, &["switch", "-qc", "other"]);
        write(&work.join(".wsx.conf"), PROPOSAL).expect("write manifest");
        commit_all(scratch, &work, "other manifest", T0 + 2 * TICK).expect("commit manifest");
        git_env(&scratch.env, &work, &["switch", "-q", "workspace/dev"]);
        work
    }

    #[derive(Debug, PartialEq, Eq)]
    struct RollbackState {
        branch: String,
        head: String,
        index: String,
        status: String,
        manifest: Vec<u8>,
        unrelated: Vec<u8>,
        workspace_ref: String,
        config: Vec<u8>,
    }

    fn rollback_state(env: &Env, work: &Path) -> RollbackState {
        let read = |path| std::fs::read(work.join(path)).expect("read fixture");
        RollbackState {
            branch: git_env(env, work, &["symbolic-ref", "HEAD"]),
            head: git_env(env, work, &["rev-parse", "HEAD"]),
            index: git_env(env, work, &["ls-files", "--stage"]),
            status: git_env(env, work, &["--no-optional-locks", "status", "--porcelain"]),
            manifest: read(".wsx.conf"),
            unrelated: read("a.txt"),
            workspace_ref: git_env(
                env,
                work,
                &[
                    "for-each-ref",
                    "--format=%(objectname) %(symref)",
                    WORKSPACE_REF,
                ],
            ),
            config: read(".git/config"),
        }
    }

    fn assert_holder_inspection(report: &Report, work: &Path) {
        let lines = human_lines(report);
        let advice = lines
            .iter()
            .find_map(|line| line.strip_prefix("wsx init: to proceed: "))
            .unwrap_or_else(|| panic!("missing recovery advice: {lines:?}"));
        let path = git::shell_path(work.as_os_str().as_encoded_bytes()).expect("quotable path");
        assert!(
            advice.starts_with("inspect ")
                && [
                    "--no-optional-locks status --short --branch",
                    "ls-files --stage -- .wsx.conf",
                    "ls-tree HEAD -- .wsx.conf",
                ]
                .iter()
                .all(|args| advice.contains(&format!("git -C {path} {args}"))),
            "expected read-only inspection of the holder, got {advice}"
        );
    }

    #[test]
    fn holder_rollback_moved_ref_is_inspection_only() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut guidance = Vec::new();
        for reject in [false, true] {
            for change in ["unchanged", "different", "absent", "symbolic"] {
                let scratch = Scratch::new("init holder's rollback").expect("scratch");
                let work = rollback_destination(&scratch);
                let original = tip_of(&scratch, &work, WORKSPACE_REF);
                let (env, dir) = (scratch.env.clone(), work.clone());
                let before = std::rc::Rc::new(RefCell::new(None));
                let seen = before.clone();
                let stage_to_switch = if reject {
                    reject_commits(&work);
                    Stage::AfterHeadCheck
                } else {
                    Stage::InHolderWindow
                };
                set_hook(move |stage| {
                    if stage != stage_to_switch {
                        return;
                    }
                    git_env(&env, &dir, &["switch", "-q", "other"]);
                    assert!(
                        rollback_state(&env, &dir).status.is_empty(),
                        "switched checkout"
                    );
                    match change {
                        "different" => {
                            git_env(&env, &dir, &["update-ref", WORKSPACE_REF, "HEAD"]);
                        }
                        "absent" => {
                            git_env(&env, &dir, &["update-ref", "-d", WORKSPACE_REF]);
                        }
                        "symbolic" => {
                            git_env(&env, &dir, &["branch", "original", &original]);
                            git_env(
                                &env,
                                &dir,
                                &["symbolic-ref", WORKSPACE_REF, "refs/heads/original"],
                            );
                            assert_eq!(
                                git_env(&env, &dir, &["rev-parse", WORKSPACE_REF]),
                                original
                            );
                        }
                        _ => {}
                    }
                    write(&dir.join("a.txt"), b"other staged bytes\n")
                        .expect("write unrelated file");
                    git_env(&env, &dir, &["add", "a.txt"]);
                    seen.replace(Some(rollback_state(&env, &dir)));
                });
                let report = run_apply(&scratch, &work);
                let refusal = refusal_of(&report);
                assert_eq!(
                    refusal.kind(),
                    if reject {
                        "commit_failed"
                    } else {
                        "holder_switched"
                    }
                );
                let left = match refusal {
                    Refusal::HolderSwitched { left, .. } | Refusal::CommitFailed { left, .. } => {
                        left
                    }
                    other => panic!("unexpected refusal: {other:?}"),
                };
                assert_eq!(
                    left,
                    &Some(if change == "unchanged" {
                        Leftover::TrackedManifest
                    } else {
                        Leftover::BranchMoved
                    }),
                    "{change}, rejected commit: {reject}"
                );
                assert_eq!(
                    rollback_state(&scratch.env, &work),
                    before.take().expect("switch ran"),
                    "{change}, rejected commit: {reject}"
                );
                assert_no_wsx_key(&scratch, &work);
                if change == "unchanged" {
                    assert!(
                        refusal
                            .message()
                            .contains("current checkout tracks .wsx.conf")
                    );
                } else {
                    let path = git::shell_path(work.as_os_str().as_encoded_bytes())
                        .expect("quotable holder path");
                    guidance.push((
                        change,
                        reject,
                        refusal.message(),
                        human_lines(&report),
                        path,
                    ));
                }
            }
        }
        for (change, reject, message, lines, path) in guidance {
            assert!(
                message.contains("could not confirm the previously checked direct workspace tip")
                    && lines
                        .iter()
                        .any(|line| line.starts_with("wsx init: to proceed: inspect ")
                            && line.contains(&format!(
                                "git -C {path} --no-optional-locks status --short --branch"
                            ))),
                "{change}, rejected commit: {reject}: {message}; {lines:?}"
            );
        }
    }

    #[test]
    fn holder_rollback_unreadable_ref_is_inspection_only() {
        if testing::rerun_scrubbed() {
            return;
        }
        for fail in [false, true] {
            let scratch = Scratch::new("init unreadable holder's rollback").expect("scratch");
            let work = rollback_destination(&scratch);
            let mark = scratch.root.join("fail-rollback");
            let hit = scratch.root.join("failed-child");
            let env = testing::fake_git(
                &scratch,
                &format!(
                    "if [ -f {} ] && [ \"$#\" -eq 4 ] && \
                     [ \"$1\" = '--no-lazy-fetch' ] && [ \"$2\" = for-each-ref ] && \
                     [ \"$3\" = '--format=%(refname)%00%(objectname)%00%(symref)' ] && \
                     [ \"$4\" = '{WORKSPACE_REF}' ]; then\n\
                     printf 'failed exact workspace ref read\\n' > {}\n\
                     echo 'rollback ref read refused by fixture' >&2\n\
                     exit 19\nfi\nexec {} \"$@\"",
                    testing::sh_quote(&mark),
                    testing::sh_quote(&hit),
                    testing::sh_quote(&testing::real_git()),
                ),
            );
            let before = std::rc::Rc::new(RefCell::new(None));
            let seen = before.clone();
            let (real, dir) = (scratch.env.clone(), work.clone());
            set_hook(move |stage| {
                if stage == Stage::InHolderWindow {
                    git_env(&real, &dir, &["switch", "-q", "other"]);
                    seen.replace(Some(rollback_state(&real, &dir)));
                    if fail {
                        write(&mark, b"").expect("activate fake child failure");
                    }
                }
            });
            let repo = Repo::discover(&work).expect("discover");
            let git = Git::for_repo(env, &repo);
            let request = Request {
                declarations: Declarations {
                    only: vec![b"notes".to_vec()],
                    modified: Vec::new(),
                },
                apply: true,
                ..Request::default()
            };
            let report = apply(&repo, &git, &work, &request)
                .expect("apply")
                .expect("usage");
            let refusal = refusal_of(&report);
            assert_eq!(refusal.kind(), "holder_switched");
            assert_eq!(
                rollback_state(&scratch.env, &work),
                before.take().expect("switch ran")
            );
            assert_no_wsx_key(&scratch, &work);
            if fail {
                assert_eq!(
                    std::fs::read_to_string(hit).expect("fake ref child failed"),
                    "failed exact workspace ref read\n"
                );
                let Refusal::HolderSwitched {
                    left: Some(Leftover::UndoFailed { error }),
                    ..
                } = refusal
                else {
                    panic!("expected bounded rollback error: {refusal:?}")
                };
                assert!(
                    error.contains("rollback ref read refused by fixture"),
                    "{error}"
                );
                let message = refusal.message();
                assert!(
                    message.contains("rollback ref read refused by fixture"),
                    "{message}"
                );
                assert_holder_inspection(&report, &work);
                assert!(message.contains("could not complete rollback"), "{message}");
            } else {
                assert!(!hit.exists(), "control should read the ref");
                assert!(
                    refusal
                        .message()
                        .contains("current checkout tracks .wsx.conf")
                );
            }
        }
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

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum WorkspaceAfterCommit {
        Moved,
        Reset,
        HookChanged,
    }

    #[test]
    fn unborn_holder_preserves_workspace_moved() {
        if !testing::rerun_scrubbed() {
            check_unborn_holder_refusal(WorkspaceAfterCommit::Moved, "workspace_moved");
        }
    }

    #[test]
    fn unborn_holder_preserves_unattributed_holder_switch() {
        if !testing::rerun_scrubbed() {
            check_unborn_holder_refusal(WorkspaceAfterCommit::Reset, "holder_switched");
        }
    }

    #[test]
    fn unborn_holder_preserves_hook_changed_commit() {
        if !testing::rerun_scrubbed() {
            check_unborn_holder_refusal(WorkspaceAfterCommit::HookChanged, "hook_changed_commit");
        }
    }

    fn commit_inputs(env: &Env, work: &Path, commit: &str, parent: &str, paths: &str) -> String {
        assert_eq!(
            git_env(env, work, &["rev-list", "--parents", "-n", "1", commit]),
            format!("{commit} {parent}")
        );
        assert_eq!(
            git_env(
                env,
                work,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "-r",
                    "--name-status",
                    parent,
                    commit
                ]
            ),
            paths
        );
        assert_eq!(
            git_env(
                env,
                work,
                &["cat-file", "blob", &format!("{commit}:.wsx.conf")]
            ),
            "only notes"
        );
        git_env(env, work, &["show", "-s", "--format=%B", commit])
    }

    fn settlement_snapshot(env: &Env, work: &Path) -> (String, Vec<u8>) {
        (
            git_env(
                env,
                work,
                &[
                    "for-each-ref",
                    "--format=%(refname) %(objectname) %(symref)",
                ],
            ),
            std::fs::read(work.join(".git/config")).expect("read local config"),
        )
    }

    fn report_payload(report: &Report) -> serde_json::Value {
        serde_json::from_str(
            &crate::json::Value::Object(crate::init::report::json(report)).render(),
        )
        .expect("parse init JSON")
    }

    fn check_unborn_holder_refusal(case: WorkspaceAfterCommit, kind: &str) {
        for destination in ["refs/heads/develop", "refs/heads/unborn"] {
            let scratch = Scratch::new("init-unborn-holder-verdict").expect("scratch");
            let work = fixture(&scratch, true);
            if case == WorkspaceAfterCommit::HookChanged {
                add_path_on_commit(&work);
            }
            let tip = tip_of(&scratch, &work, WORKSPACE_REF);
            let develop = tip_of(&scratch, &work, "refs/heads/develop");
            let (env, dir, original) = (scratch.env.clone(), work.clone(), tip.clone());
            let before = std::rc::Rc::new(RefCell::new(None));
            let seen = before.clone();
            let mut moved = None;
            set_hook(move |stage| match stage {
                Stage::InHolderWindow if case == WorkspaceAfterCommit::Moved => {
                    moved = Some(move_branch(&env, &dir, &original));
                }
                Stage::AfterHolderCommit => {
                    let commit = git_env(&env, &dir, &["rev-parse", WORKSPACE_REF]);
                    let paths = if case == WorkspaceAfterCommit::HookChanged {
                        "A\t.wsx.conf\nA\textra.txt"
                    } else {
                        "A\t.wsx.conf"
                    };
                    let message = commit_inputs(
                        &env,
                        &dir,
                        &commit,
                        moved.as_deref().unwrap_or(&original),
                        paths,
                    );
                    assert!(
                        message
                            .lines()
                            .any(|line| line.starts_with("Wsx-Init-Run: ")),
                        "{message}"
                    );
                    if case == WorkspaceAfterCommit::Reset {
                        git_env(&env, &dir, &["reset", "-q", "--hard", &original]);
                        assert_eq!(git_env(&env, &dir, &["rev-parse", WORKSPACE_REF]), original);
                    }
                    git_env(&env, &dir, &["symbolic-ref", "HEAD", destination]);
                    assert_eq!(
                        git_env(&env, &dir, &["symbolic-ref", "--no-recurse", "HEAD"]),
                        destination
                    );
                    let exists = git_in_env(&env, &dir, ["show-ref", "--exists", destination])
                        .expect("check exact destination ref");
                    assert_eq!(
                        exists.status.code(),
                        Some(if destination.ends_with("unborn") {
                            2
                        } else {
                            0
                        })
                    );
                    seen.replace(Some((commit, settlement_snapshot(&env, &dir))));
                }
                _ => {}
            });
            let result = try_apply(&scratch, &work);
            let (commit, snapshot) = before.take().expect("git committed and fixture event ran");
            assert_eq!(settlement_snapshot(&scratch.env, &work), snapshot);
            assert_eq!(tip_of(&scratch, &work, "refs/heads/develop"), develop);
            let report = result
                .unwrap_or_else(|err| panic!("{destination} settlement for {kind}: {err}"))
                .expect("valid apply request");
            let refusal = refusal_of(&report);
            let payload = report_payload(&report);
            assert_eq!(refusal.kind(), kind, "{destination}: {report:?}");
            let expected = if case == WorkspaceAfterCommit::Reset {
                assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), tip);
                assert!(refusal.message().contains(destination), "{refusal:?}");
                serde_json::Value::Null
            } else {
                assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), commit);
                serde_json::json!(commit)
            };
            assert_eq!(payload["commit"], serde_json::Value::Null);
            assert_eq!(payload["refusal"]["commit"], expected);
            assert_eq!(
                payload["refusal"]["committed"],
                if case == WorkspaceAfterCommit::HookChanged {
                    serde_json::Value::Null
                } else {
                    serde_json::json!(true)
                }
            );
            assert_no_wsx_key(&scratch, &work);
            eprintln!(
                "{destination} produced {kind} with expected commit evidence and no key writes"
            );
        }
    }

    #[test]
    fn holder_settlement_rechecks_the_ref_or_detached_object() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut missed = Vec::new();
        for mode in ["absent", "direct", "detached"] {
            for changed in [false, true] {
                let scratch = Scratch::new("holder-settlement-samples").expect("scratch");
                let work = fixture(&scratch, true);
                let original = tip_of(&scratch, &work, WORKSPACE_REF);
                let develop = tip_of(&scratch, &work, "refs/heads/develop");
                let marker = testing::sh_quote(&scratch.root.join("first-head-read"));
                let second = scratch.root.join("second-head-read");
                let second_marker = testing::sh_quote(&second);
                let env = testing::fake_git(
                    &scratch,
                    &format!(
                        "case \"$*\" in\n\
                     'symbolic-ref -q --no-recurse HEAD')\n\
                       if [ -f {marker} ]; then : > {second_marker}; else : > {marker}; fi\n\
                       if [ {mode} = detached ]; then exit 1; fi\n\
                       printf 'refs/heads/destination\\n'; exit 0;;\n\
                     '--no-lazy-fetch show-ref --exists refs/heads/destination')\n\
                       if [ {mode} = absent ] && {{ [ {changed} = false ] || [ ! -f {second_marker} ]; }}; then exit 2; fi\n\
                       exit 0;;\n\
                     '--no-lazy-fetch symbolic-ref -q --no-recurse refs/heads/destination') exit 1;;\n\
                     '--no-lazy-fetch show-ref --verify refs/heads/destination')\n\
                       if [ {changed} = true ] && [ -f {second_marker} ]; then oid={original}; else oid={develop}; fi\n\
                       printf '%s refs/heads/destination\\n' \"$oid\"; exit 0;;\n\
                     'rev-parse --verify HEAD')\n\
                       if [ {changed} = true ] && [ -f {second_marker} ]; then printf '%s\\n' {original}; else printf '%s\\n' {develop}; fi\n\
                       exit 0;;\n\
                     esac\nexec {} \"$@\"",
                        testing::sh_quote(&testing::real_git()),
                    ),
                );
                let repo = Repo::discover(&work).expect("discover fixture");
                let git = Git::for_repo(env, &repo);
                let original = ObjectId::for_test(&original);
                let refusal = super::settle_holder_commit(
                    &repo,
                    &git,
                    &work,
                    WORKSPACE_REF.as_bytes(),
                    &original,
                    PROPOSAL,
                    "fixture",
                )
                .expect("successful settlement call")
                .expect_err("there is no workspace candidate");
                assert!(second.exists(), "{mode}: the second HEAD sample was taken");
                if changed {
                    if !matches!(refusal, Refusal::HolderSettlementUncertain { .. }) {
                        missed.push(mode);
                    }
                } else {
                    assert!(
                        matches!(
                            refusal,
                            Refusal::HolderSwitched {
                                committed: true,
                                commit: None,
                                ..
                            }
                        ),
                        "{mode}: {refusal:?}"
                    );
                }
                assert_no_wsx_key(&scratch, &work);
            }
        }
        assert!(
            missed.is_empty(),
            "holder settlement missed changed samples: {missed:?}"
        );
    }

    #[test]
    fn holder_read_failure_keeps_workspace_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut generic_failures = Vec::new();
        for (label, probe) in [
            (
                "symbolic HEAD",
                "[ \"$*\" = 'symbolic-ref -q --no-recurse HEAD' ]",
            ),
            ("HEAD object", "[ \"$*\" = 'rev-parse --verify HEAD' ]"),
        ] {
            for (verified, owned, fail) in [
                (true, true, false),
                (true, true, true),
                (true, false, true),
                (false, true, true),
            ] {
                let case = format!("{label}, verified={verified}, owned={owned}, fail={fail}");
                let scratch = Scratch::new("init-holder-read-failure").expect("scratch");
                let work = fixture(&scratch, true);
                let original = tip_of(&scratch, &work, WORKSPACE_REF);
                let develop = tip_of(&scratch, &work, "refs/heads/develop");
                let mark = scratch.root.join("fail-after-commit");
                let hit = scratch.root.join("failed-read");
                let env = testing::fake_git(
                    &scratch,
                    &format!(
                        "if [ -f {} ] && [ ! -f {} ] && {probe}; then\n\
                     printf '%s\\n' \"$*\" > {}\n\
                     printf 'holder read refused by fixture: \\033[31m' >&2\n\
                     printf '%6000s' '' | tr ' ' x >&2\n\
                     printf 'TRUNCATE-ME\\n' >&2\n\
                     exit 19\nfi\nexec {} \"$@\"",
                        testing::sh_quote(&mark),
                        testing::sh_quote(&hit),
                        testing::sh_quote(&hit),
                        testing::sh_quote(&testing::real_git()),
                    ),
                );
                let source = scratch.root.join("random");
                write(&source, &[0x2a; 16]).expect("write fixed run source");
                set_random_source(&source);
                if !owned {
                    let hook = work.join(".git/hooks/commit-msg");
                    write(
                        &hook,
                        b"#!/bin/sh\nprintf 'manifest without run line\\n' > \"$1\"\n",
                    )
                    .expect("write commit-msg hook");
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(hook, std::fs::Permissions::from_mode(0o755))
                        .expect("chmod commit-msg hook");
                }
                let before = std::rc::Rc::new(RefCell::new(None));
                let seen = before.clone();
                let (real, dir) = (scratch.env.clone(), work.clone());
                let (parent, destination) = (original.clone(), develop.clone());
                set_hook(move |stage| {
                    if stage != Stage::AfterHolderCommit {
                        return;
                    }
                    let commit = git_env(&real, &dir, &["rev-parse", WORKSPACE_REF]);
                    let message = commit_inputs(&real, &dir, &commit, &parent, "A\t.wsx.conf");
                    let line = "Wsx-Init-Run: 2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a";
                    assert_eq!(message.lines().any(|each| each == line), owned);
                    if !verified {
                        git_env(&real, &dir, &["reset", "-q", "--hard", &parent]);
                        assert_eq!(git_env(&real, &dir, &["rev-parse", WORKSPACE_REF]), parent);
                    }
                    git_env(&real, &dir, &["switch", "-q", "develop"]);
                    assert_eq!(
                        git_env(&real, &dir, &["rev-parse", "--verify", "HEAD"]),
                        destination
                    );
                    seen.replace(Some((commit, settlement_snapshot(&real, &dir))));
                    if fail {
                        write(&mark, b"").expect("enable post-commit failure");
                    }
                });
                let repo = Repo::discover(&work).expect("discover");
                let git = Git::for_repo(env, &repo);
                let request = Request {
                    declarations: Declarations {
                        only: vec![b"notes".to_vec()],
                        modified: Vec::new(),
                    },
                    apply: true,
                    ..Request::default()
                };
                let result = apply(&repo, &git, &work, &request);
                let (commit, snapshot) = before.take().expect("git already committed");
                if !fail {
                    assert!(!hit.exists(), "{case}");
                    let report = result
                        .expect("control reads succeeded")
                        .expect("valid request");
                    assert_eq!(report.outcome, Outcome::Applied, "{case}");
                    assert_eq!(
                        report.commit.as_ref().map(ToString::to_string).as_deref(),
                        Some(commit.as_str())
                    );
                    assert_eq!(settlement_snapshot(&scratch.env, &work).0, snapshot.0);
                    eprintln!("{case}: applied with the verified workspace commit");
                    continue;
                }
                assert!(
                    hit.is_file(),
                    "{case}: selected post-commit read did not fail"
                );
                assert_eq!(settlement_snapshot(&scratch.env, &work), snapshot, "{case}");
                assert_no_wsx_key(&scratch, &work);
                let report = match result {
                    Ok(report) => report.expect("valid request"),
                    Err(err) => {
                        generic_failures.push(format!(
                            "{case}: {}",
                            err.to_string().chars().take(180).collect::<String>()
                        ));
                        continue;
                    }
                };
                assert!(report.blocks(), "{case}: refusal must exit 1");
                let refusal = refusal_of(&report);
                let payload = report_payload(&report);
                assert_eq!(refusal.kind(), "holder_switched", "{case}");
                assert_eq!(payload["refusal"]["committed"], true, "{case}");
                let expected = if verified && owned {
                    serde_json::json!(commit)
                } else {
                    serde_json::Value::Null
                };
                assert_eq!(payload["commit"], expected, "{case}");
                assert_eq!(payload["refusal"]["commit"], expected, "{case}");
                let human = human_lines(&report).join("\n");
                let message = refusal.message();
                assert_eq!(
                    human.contains(&commit),
                    verified && owned,
                    "{case}: {human}"
                );
                assert_eq!(
                    human.contains("matching manifest"),
                    verified,
                    "{case}: {human}"
                );
                assert!(
                    human.contains(WORKSPACE_REF) && human.contains("inspect"),
                    "{case}: {human}"
                );
                assert!(
                    message.contains("holder read refused by fixture")
                        && message.contains("\\u{1b}"),
                    "{case}: {message}"
                );
                assert!(
                    message.len() < 4600
                        && !message.contains("TRUNCATE-ME")
                        && !message.contains('\x1b'),
                    "{case}: unbounded or unsafe diagnostic"
                );
                for unsupported in [
                    "refs/heads/develop",
                    "switched from",
                    "git revert",
                    "git reset",
                    "discard",
                ] {
                    assert!(!message.contains(unsupported), "{case}: {message}");
                }
                for destructive in ["git revert", "git reset", "discard"] {
                    assert!(!human.contains(destructive), "{case}: {human}");
                }
            }
        }
        assert!(
            generic_failures.is_empty(),
            "expected structured recovery after git committed:\n{}",
            generic_failures.join("\n")
        );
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
    /// committed in the holder with init's subject before the run, adding a
    /// `.wsx.conf` byte-identical to the proposal on `develop`'s commit
    /// (CR-05). A post-commit reset drops init's commit and a switch takes
    /// the holder to `other`, so git reads `other`'s reflog in HEAD's
    /// place. O carries no line of this run, so it is not this run's commit
    /// (D-34), whatever the reflogs hold: `holder_switched` names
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
    /// line `Wsx-Init-Run: <id>`, where `<id>` is 32 lowercase hex digits,
    /// 128 random bits (D-36), and it has exactly one line starting with
    /// `Wsx-Init-Run:`. On the holder path the holder's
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
            assert!(
                id.len() == 32
                    && id
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
                "held {held}: the id is not 32 lowercase hex digits: {line:?}"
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

    /// The run id is the lowercase hex of the first 16 bytes the random
    /// source gives (D-36, IN-23): with the source a file holding the bytes
    /// 0x00 to 0x0f and then four 0xff bytes, which prove only 16 are read,
    /// an `applied` run on the holder path and one on the temporary path
    /// each end the workspace tip's message with the line
    /// `Wsx-Init-Run: 000102030405060708090a0b0c0d0e0f`.
    #[test]
    fn run_id_is_the_hex_of_sixteen_bytes_from_the_random_source() {
        if testing::rerun_scrubbed() {
            return;
        }
        for held in [true, false] {
            let scratch = Scratch::new(&format!("init-run-id-random-{held}")).expect("scratch");
            let work = fixture(&scratch, held);
            let source = scratch.root.join("random");
            let bytes: Vec<u8> = (0..16).chain([0xff; 4]).collect();
            std::fs::write(&source, bytes).unwrap_or_else(|err| panic!("write source: {err}"));
            set_random_source(&source);
            let report = run_apply(&scratch, &work);
            assert_eq!(report.outcome, Outcome::Applied, "held {held}: {report:?}");
            let message = text(
                &scratch,
                &work,
                &["log", "-1", "--format=%B", WORKSPACE_REF],
            );
            assert_eq!(
                message.lines().last(),
                Some("Wsx-Init-Run: 000102030405060708090a0b0c0d0e0f"),
                "held {held}: {message:?}"
            );
        }
    }

    /// A random read that fails commits nothing (D-36, IN-23): with the
    /// source a missing path, or a file of 15 bytes, `apply` on the holder
    /// path and on the temporary path returns `git::Error::Io` naming the
    /// source, the workspace tip is unchanged, no wsx key is written and no
    /// `.wsx.conf` exists in the work tree. No fixed id stands in.
    ///
    /// On the temporary path the read also fails before the sweep and before
    /// the temporary worktree (IN-32): a stale leftover seeded under
    /// `<common>/wsx/init`, a plain directory with an owner lock nobody
    /// holds, which a sweep removes, is still there with its file, nothing
    /// new is beside it, and `work` is the only registered worktree.
    #[test]
    fn failed_random_read_commits_nothing() {
        if testing::rerun_scrubbed() {
            return;
        }
        for held in [true, false] {
            for short in [false, true] {
                let case = format!("held {held}, short {short}");
                let scratch =
                    Scratch::new(&format!("init-run-id-failed-{held}-{short}")).expect("scratch");
                let work = fixture(&scratch, held);
                let source = scratch.root.join("random");
                if short {
                    let bytes: Vec<u8> = (0..15).collect();
                    std::fs::write(&source, bytes)
                        .unwrap_or_else(|err| panic!("write source: {err}"));
                }
                set_random_source(&source);
                let init_root = work.join(".git/wsx/init");
                let left = init_root.join("4242-0/left.txt");
                if !held {
                    write(&left, b"left\n").unwrap_or_else(|err| panic!("{case}: {err}"));
                    write(&init_root.join("4242-0.lock"), b"")
                        .unwrap_or_else(|err| panic!("{case}: {err}"));
                    assert_eq!(
                        worktree_records(&scratch, &work),
                        [work.as_path()],
                        "{case}: a worktree other than work is registered before the apply"
                    );
                }
                let before = text(&scratch, &work, &["rev-parse", WORKSPACE_REF]);
                match try_apply(&scratch, &work) {
                    Err(model::Error::Git(git::Error::Io { what, .. })) => {
                        let shown = source.display().to_string();
                        assert!(what.contains(&shown), "{case}: {shown} not in {what}");
                    }
                    other => panic!("{case}: expected an io error, got {other:?}"),
                }
                assert_eq!(
                    text(&scratch, &work, &["rev-parse", WORKSPACE_REF]),
                    before,
                    "{case}: the workspace tip moved"
                );
                assert_no_wsx_key(&scratch, &work);
                assert!(
                    !work.join(".wsx.conf").exists(),
                    "{case}: .wsx.conf was created"
                );
                if !held {
                    assert_eq!(
                        worktree_records(&scratch, &work),
                        [work.as_path()],
                        "{case}: a worktree other than work is registered after the failed read"
                    );
                    let mut names: Vec<std::ffi::OsString> = std::fs::read_dir(&init_root)
                        .unwrap_or_else(|err| panic!("{case}: list {}: {err}", init_root.display()))
                        .map(|entry| {
                            entry
                                .unwrap_or_else(|err| panic!("{case}: an entry: {err}"))
                                .file_name()
                        })
                        .collect();
                    names.sort();
                    assert_eq!(
                        names,
                        ["4242-0", "4242-0.lock"],
                        "{case}: the failed read swept the stale leftover under wsx/init, or \
                         left something new there"
                    );
                    assert_eq!(
                        std::fs::read(&left)
                            .unwrap_or_else(|err| panic!("{case}: read {}: {err}", left.display())),
                        b"left\n",
                        "{case}: the stale leftover's file changed"
                    );
                }
            }
        }
    }

    /// The `worktree ` records of `git worktree list --porcelain` in `work`,
    /// in git's order, the main work tree included.
    fn worktree_records(scratch: &Scratch, work: &Path) -> Vec<PathBuf> {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let stdout = git_ok(scratch, work, ["worktree", "list", "--porcelain"])
            .unwrap_or_else(|err| panic!("{err}"));
        stdout
            .split(|byte| *byte == b'\n')
            .filter_map(|line| line.strip_prefix(b"worktree "))
            .map(|path| PathBuf::from(OsStr::from_bytes(path)))
            .collect()
    }

    /// A holder whose HEAD keeps no reflog of its own while its branches
    /// keep theirs (`core.logAllRefUpdates` false and only the HEAD log
    /// file removed, so `git reflog exists HEAD` fails): init's own commit
    /// is still named, by the line of this run its message carries, and no
    /// reflog is read (12-21 truth 3's literal precondition; D-28, D-32,
    /// D-34). A switch to `develop` after the HEAD check, so git commits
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
                "{case} is named by this run's line"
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

    /// `made_by_this_run` needs one line of the commit's own message to be
    /// exactly this run's line. N is committed by `commit_only` with
    /// `init_message("test-a")`; M, S and P are the same change committed
    /// after a reset, with init's subject and the line `Wsx-Init-Run:
    /// test-a-b` (M), an edited subject and the line `Wsx-Init-Run: test-a`
    /// (S), and `MESSAGE` alone (P). N is this run's with `test-a`, and not
    /// with another run's id (`test-b`) or a prefix of the id (`test`). M is
    /// not, its line only starting with this run's line; S is, since only
    /// the line counts (D-34); P is not, having no line. An id no object
    /// has is not, a failed read being fail-safe.
    #[test]
    fn made_by_this_run_needs_this_runs_line() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("init-made-by-this-run").expect("scratch");
        let work = fixture(&scratch, true);
        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let commit = |message: &[u8]| {
            write(&work.join(".wsx.conf"), PROPOSAL).unwrap_or_else(|err| panic!("{err}"));
            repo.stage_new_path(&git, &work, b".wsx.conf")
                .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
            repo.commit_only(&git, &work, b".wsx.conf", message)
                .unwrap_or_else(|err| panic!("commit_only: {err}"));
            let made = object_id(&scratch, &work, "HEAD").unwrap_or_else(|err| panic!("{err}"));
            git_env(&scratch.env, &work, &["reset", "-q", "--hard", "HEAD~1"]);
            made
        };
        let init = commit(&init_message("test-a"));
        let longer = commit(b"chore(wsx): add workspace manifest\n\nWsx-Init-Run: test-a-b\n");
        let edited = commit(b"edited subject\n\nWsx-Init-Run: test-a\n");
        let plain = commit(MESSAGE);
        let made = |run, commit| made_by_this_run(&repo, &git, run, commit);
        assert!(made("test-a", &init), "N is this run's");
        assert!(!made("test-b", &init), "another run's id");
        assert!(!made("test", &init), "a prefix of the id");
        assert!(
            !made("test-a", &longer),
            "M's line only starts with this run's line"
        );
        assert!(made("test-a", &edited), "S: only the line counts");
        assert!(!made("test-a", &plain), "P has no line");
        let zero = ObjectId::from_hex(&[b'0'; 40]).expect("forty hex digits");
        assert!(!made("test-a", &zero), "a failed read names nothing");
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

    #[test]
    fn switch_and_foreign_manifest_on_original_tip_names_holder_commit() {
        if !testing::rerun_scrubbed() {
            switch_with_foreign_manifest(false);
        }
    }

    #[test]
    fn switch_and_foreign_manifest_on_moved_tip_names_holder_commit() {
        if !testing::rerun_scrubbed() {
            switch_with_foreign_manifest(true);
        }
    }

    fn switch_with_foreign_manifest(moved_parent: bool) {
        let scratch = Scratch::new("init-switch-and-foreign-manifest").expect("scratch");
        let work = fixture(&scratch, true);
        let tip = tip_of(&scratch, &work, WORKSPACE_REF);
        let parent = if moved_parent {
            git_env(
                &scratch.env,
                &work,
                &[
                    "commit-tree",
                    &format!("{tip}^{{tree}}"),
                    "-p",
                    &tip,
                    "-m",
                    "move",
                ],
            )
        } else {
            tip.clone()
        };
        let foreign = copy_on(
            &scratch,
            &work,
            "foreign",
            &parent,
            &[(".wsx.conf", PROPOSAL)],
            false,
        );
        let (env, dir, before, published) = (
            scratch.env.clone(),
            work.clone(),
            tip.clone(),
            foreign.clone(),
        );
        set_hook(move |stage| match stage {
            Stage::AfterHeadCheck => {
                git_env(&env, &dir, &["switch", "-q", "develop"]);
            }
            Stage::AfterHolderCommit => {
                git_env(
                    &env,
                    &dir,
                    &["update-ref", WORKSPACE_REF, &published, &before],
                );
            }
            _ => {}
        });
        let report = run_apply(&scratch, &work);
        let holder = tip_of(&scratch, &work, "refs/heads/develop");
        assert_eq!(tip_of(&scratch, &work, WORKSPACE_REF), foreign);
        assert_ne!(holder, foreign);
        let holder_message = text(&scratch, &work, &["show", "-s", "--format=%B", &holder]);
        let foreign_message = text(&scratch, &work, &["show", "-s", "--format=%B", &foreign]);
        let run_line = holder_message
            .lines()
            .find(|line| line.starts_with("Wsx-Init-Run: "))
            .expect("holder commit has a run line");
        assert!(!foreign_message.lines().any(|line| line == run_line));
        let Refusal::HolderSwitched {
            branch,
            commit,
            committed,
            ..
        } = refusal_of(&report)
        else {
            panic!("expected holder_switched, got {:?}", report.outcome);
        };
        assert_eq!(branch.as_deref(), Some(&b"refs/heads/develop"[..]));
        assert_eq!(
            commit.as_ref().map(ToString::to_string).as_deref(),
            Some(holder.as_str())
        );
        assert!(committed);
        assert_no_wsx_key(&scratch, &work);
    }

    /// Installs a pre-commit hook in `work` that writes and stages
    /// `extra.txt`, so git's commit carries a path init did not add.
    fn add_path_on_commit(work: &Path) {
        install_pre_commit(work, b"printf 'extra\\n' > extra.txt\ngit add extra.txt\n");
    }

    /// Installs `body` as the pre-commit hook of `work`, a shell script.
    fn install_pre_commit(work: &Path, body: &[u8]) {
        install_hook(work, "pre-commit", body);
    }

    /// Installs `body` as the hook `name` of `work`, a shell script.
    fn install_hook(work: &Path, name: &str, body: &[u8]) {
        use std::os::unix::fs::PermissionsExt;
        let hook = work.join(".git/hooks").join(name);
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
            Refusal::CommitFailed { stderr, left, .. } => {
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
        let message = refusal_of(&report).message();
        assert!(message.contains("cannot confirm as its own"), "{message}");
        assert_holder_inspection(&report, &work);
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
