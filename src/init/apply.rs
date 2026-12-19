//! `wsx init --apply` (INIT-03): the preview recomputed from scratch, with
//! no state saved from an earlier run (D-12), then the refusals that keep
//! anything from being written: on a tip without a manifest, unclassified
//! paths and invalid declarations (D-11); on either tip, a key record that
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
use std::path::{Path, PathBuf};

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
                commit,
                on_branch: false,
            },
        ));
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
                manifest_left: false,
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

/// Creates `path`, which must not exist, holding `bytes`; a file this
/// call created but could not fill is removed again.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::File::create_new(path)?;
    if let Err(error) = file.write_all(bytes) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(())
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
    if ref_target(repo, git, workspace_ref)?.as_ref() != Some(tip) {
        return Ok(Some(Refusal::WorkspaceMoved {
            expected: tip.clone(),
            commit: None,
        }));
    }
    Ok(None)
}

/// Commits the proposal in `holder`, the one worktree holding the
/// workspace branch, touching nothing else there (D-14): the preconditions
/// of `holder_refusal`, then `.wsx.conf` created, staged and committed
/// alone with `git commit --only`, the commit verified, the keys written.
fn apply_in_holder(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    report: Report,
    workspace_ref: &[u8],
    holder: &Path,
) -> Result<Report, model::Error> {
    let tip = report.settings.workspace_tip.clone();
    if let Some(refusal) = holder_refusal(repo, git, holder, workspace_ref, &tip)? {
        return Ok(refused(report, refusal));
    }
    let proposal = report.proposal.clone().unwrap_or_default();
    let path = manifest_path(holder);
    match write_new(&path, &proposal) {
        Ok(()) => {}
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
    }
    if let Err(error) = repo.stage_new_path(git, holder, MANIFEST) {
        remove_own_file(&path, &proposal);
        return Err(error.into());
    }
    match repo.commit_only(git, holder, MANIFEST, MESSAGE) {
        Ok(()) => {}
        Err(git::Error::GitFailed { stderr, .. }) => {
            // Undo only init's own staging and file, and only while the
            // branch is unmoved (D-26): git left HEAD and the path staged.
            let unmoved = ref_target(repo, git, workspace_ref)?.as_ref() == Some(&tip);
            if unmoved {
                repo.unstage_path(git, holder, MANIFEST)?;
                remove_own_file(&path, &proposal);
            }
            return Ok(refused(
                report,
                Refusal::CommitFailed {
                    stderr: bounded_stderr(&stderr),
                    manifest_left: !unmoved,
                },
            ));
        }
        Err(error) => return Err(error.into()),
    }
    let commit = repo.worktree_head(git, holder)?;
    match verify_commit(repo, git, &tip, &commit, &proposal)? {
        Verdict::Verified => {}
        // Another writer committed inside D-28's window, between the last
        // tip re-check and `commit --only`; init's commit stays on top.
        Verdict::Moved => {
            return Ok(refused(
                report,
                Refusal::WorkspaceMoved {
                    expected: tip,
                    commit: Some(commit),
                },
            ));
        }
        Verdict::Changed => {
            return Ok(refused(
                report,
                Refusal::HookChangedCommit {
                    commit,
                    on_branch: true,
                },
            ));
        }
    }
    let mut report = report;
    report.commit = Some(commit);
    write_keys(git, cwd, report)
}

/// Removes `path` when its bytes are still `proposal`: the file init
/// wrote, never one someone else put there since.
fn remove_own_file(path: &Path, proposal: &[u8]) {
    if std::fs::read(path).is_ok_and(|bytes| bytes == proposal)
        && let Err(error) = std::fs::remove_file(path)
    {
        warn("remove", path, &error);
    }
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

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Verdict, verify_commit};
    use crate::git::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};
    use crate::git::{Git, ObjectId, Repo};

    /// The proposal the commits below add.
    const PROPOSAL: &[u8] = b"only notes\n";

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
