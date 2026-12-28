//! git's own view of where each branch is checked out, through one
//! `git worktree list --porcelain -z` child: never by reading
//! `.git/worktrees`, and never through `Repo::siblings`, which fails on any
//! unrelated stale worktree.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Output;

use super::files::read_regular;
use super::merge::{LOCALE_VAR, MERGE_DEADLINE, UNTRACKED_ARGS};
use super::replay::{parse_staged_paths, replay_child};
use super::repo::Repo;
use super::spawn::CHILD_DEADLINE;
use super::{Error, Git, NO_LAZY_FETCH, NO_REPLACE_OBJECTS, ObjectId};

/// One worktree git lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorktreeEntry {
    /// The worktree's path, as git printed it.
    pub path: PathBuf,
    /// The full ref of the branch checked out there; `None` for a detached
    /// or bare entry.
    pub branch: Option<Vec<u8>>,
    /// Whether git marks the entry prunable (its directory is gone).
    pub prunable: bool,
    /// Whether the entry is locked, which keeps `git worktree prune` from
    /// removing it (git marks a locked entry whose directory is gone
    /// `locked`, not `prunable`).
    pub locked: bool,
    /// Whether git says neither which branch the entry is on nor that it is
    /// detached or bare: its HEAD, or the ref of the branch HEAD names, holds
    /// text git cannot read, so `branch` is `None` though one may be checked
    /// out.
    pub unreadable: bool,
}

/// The argv of the listing child.
const WORKTREE_LIST_ARGS: [&str; 4] = ["worktree", "list", "--porcelain", "-z"];

/// The argv of the worktree-adding child, before the branch, path and start.
const WORKTREE_ADD_ARGS: [&str; 3] = ["worktree", "add", "--quiet"];

/// The argv of the worktree-removing child, before `--force` when the
/// caller discards work and the path.
const WORKTREE_REMOVE_ARGS: [&str; 2] = ["worktree", "remove"];

/// The argv of the child listing a worktree's ignored entries.
const IGNORED_ARGS: [&str; 6] = [
    "ls-files",
    "--others",
    "--ignored",
    "--exclude-standard",
    "--directory",
    "-z",
];

/// The argv of the child listing every tracked entry with its tag, which
/// marks assume-unchanged (lowercase) and skip-worktree (`S`) entries.
const TAGGED_ARGS: [&str; 3] = ["ls-files", "-v", "-z"];

/// The argv of the child listing every index entry with its mode.
const STAGED_ARGS: [&str; 3] = ["ls-files", "-s", "-z"];

/// The mode git gives a submodule's entry (a gitlink).
const GITLINK_MODE: &[u8] = b"160000";

impl Repo {
    /// Every worktree of this repository, in git's order, from one
    /// `git worktree list --porcelain -z` child run in the worktree (the git
    /// dir of a bare repository). The child's failure is `Error::GitFailed`;
    /// output `parse_worktree_list` refuses is `Error::GitBadOutput` with
    /// `WORKTREE_LIST_ARGS`.
    pub fn worktree_list(&self, git: &Git) -> Result<Vec<WorktreeEntry>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let stdout = git.run(cwd, WORKTREE_LIST_ARGS)?;
        parse_worktree_list(&stdout).map_err(|problem| Error::GitBadOutput {
            argv: WORKTREE_LIST_ARGS.iter().map(OsString::from).collect(),
            problem,
        })
    }

    /// The main worktree's path: the first entry `worktree_list` gives. No
    /// entry at all is `Error::GitBadOutput` with `WORKTREE_LIST_ARGS`.
    pub fn main_worktree(&self, git: &Git) -> Result<PathBuf, Error> {
        self.worktree_list(git)?
            .into_iter()
            .next()
            .map(|entry| entry.path)
            .ok_or_else(|| Error::GitBadOutput {
                argv: WORKTREE_LIST_ARGS.iter().map(OsString::from).collect(),
                problem: "no worktree is listed".to_owned(),
            })
    }

    /// With `start`, creates `branch` at `start` and checks it out in a new
    /// worktree at `path`, from one `git worktree add --quiet -b <branch>
    /// <path> <start>` child run in `cwd`, the main worktree; the start is
    /// an object id, so git sets up no upstream and resolves no name.
    /// Without it, checks the existing `branch` out there (attach), from
    /// `git worktree add --quiet <path> <branch>`: git takes a name that is
    /// a local branch as that branch, before a tag or a remote-tracking
    /// branch of the same name. The child gets
    /// `LC_ALL=C` and the merge child's deadline, since checking out a large
    /// tree can outlive the default one. A non-zero exit is
    /// `Error::GitFailed`.
    pub fn worktree_add(
        &self,
        git: &Git,
        cwd: &Path,
        path: &Path,
        branch: &[u8],
        start: Option<&ObjectId>,
    ) -> Result<(), Error> {
        let mut argv: Vec<OsString> = WORKTREE_ADD_ARGS.iter().map(OsString::from).collect();
        match start {
            Some(start) => argv.extend([
                "-b".into(),
                OsStr::from_bytes(branch).into(),
                path.as_os_str().into(),
                start.to_string().into(),
            ]),
            None => argv.extend([path.as_os_str().into(), OsStr::from_bytes(branch).into()]),
        }
        worktree_change(git, cwd, argv)
    }

    /// Check out an exact object ID in the cut's detached worktree.
    pub(crate) fn worktree_add_detached(
        &self,
        git: &Git,
        cwd: &Path,
        path: &Path,
        start: &ObjectId,
    ) -> Result<(), Error> {
        let mut argv: Vec<OsString> = WORKTREE_ADD_ARGS.iter().map(OsString::from).collect();
        argv.extend([
            "--detach".into(),
            path.as_os_str().into(),
            start.to_string().into(),
        ]);
        let output = replay_child(git, cwd, &argv)?;
        check_worktree_change(argv, output)
    }

    /// Removes the worktree at `path`, its directory with every ignored file
    /// in it, from one `git worktree remove <path>` child run in `cwd`, the
    /// main worktree: without `discard`, git itself refuses a worktree with
    /// untracked files or changes to tracked ones, so nothing unsaved goes;
    /// with it, one `--force` removes those too. Either way git refuses a
    /// locked worktree (that takes `--force` twice, never given) and the
    /// main one, and git's administrative files go with the directory.
    /// The child gets `LC_ALL=C` and the merge child's deadline, as
    /// `worktree_add` does. A non-zero exit is `Error::GitFailed`.
    pub fn worktree_remove(
        &self,
        git: &Git,
        cwd: &Path,
        path: &Path,
        discard: bool,
    ) -> Result<(), Error> {
        worktree_change(git, cwd, worktree_remove_args(path, discard))
    }

    /// Discard the cut's own detached worktree with replay hooks silenced.
    pub(crate) fn worktree_remove_replay(
        &self,
        git: &Git,
        cwd: &Path,
        path: &Path,
    ) -> Result<(), Error> {
        let argv = worktree_remove_args(path, true);
        let output = replay_child(git, cwd, &argv)?;
        check_worktree_change(argv, output)
    }

    /// The ignored entries of `worktree`, as raw bytes in git's order, from
    /// one `git ls-files --others --ignored --exclude-standard --directory
    /// -z` child run there: an ignored directory is one entry ending in
    /// `/`. These are what `worktree_remove` deletes without asking, so
    /// `wsx rm` counts them first (D-23).
    pub fn ignored_entries(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, IGNORED_ARGS)?;
        Ok(stdout
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    }

    /// The untracked, not ignored files of `worktree`, as raw bytes in
    /// git's order, from one `git ls-files --others --exclude-standard -z`
    /// child run there (the listing sync reads, `UNTRACKED_ARGS`).
    /// `worktree_remove` refuses these, and `wsx rm` counts them as dirty
    /// (D-29).
    pub fn untracked_paths(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, UNTRACKED_ARGS)?;
        Ok(stdout
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    }

    /// The tracked entries of `worktree` marked assume-unchanged or
    /// skip-worktree whose path exists there (`symlink_metadata`), as raw
    /// bytes in git's order, from one `git ls-files -v -z` child run there.
    /// git status hides edits to these, so a flagged file present on disk
    /// counts as dirty whether or not it was edited. A missing path is
    /// skipped; any other error reading it is `Error::Io`. A record that is
    /// not a tag, a space and a path is `Error::GitBadOutput`.
    pub fn flagged_paths(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, TAGGED_ARGS)?;
        let mut paths = Vec::new();
        for record in stdout
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let (tag, path) = match record {
                [tag, b' ', path @ ..] if !path.is_empty() => (*tag, path),
                _ => {
                    return Err(Error::GitBadOutput {
                        argv: TAGGED_ARGS.iter().map(OsString::from).collect(),
                        problem: format!("{} is not a tag, a space and a path", shown(record)),
                    });
                }
            };
            if !(tag.is_ascii_lowercase() || tag == b'S') {
                continue;
            }
            let full = worktree.join(OsStr::from_bytes(path));
            match std::fs::symlink_metadata(&full) {
                Ok(_) => paths.push(path.to_vec()),
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(source) => return Err(io_error("read", &full, source)),
            }
        }
        Ok(paths)
    }

    /// The submodule entries (gitlinks, mode `160000`) of `worktree` whose
    /// directory there holds any entry, an initialised submodule's `.git`
    /// included, as raw bytes in git's order, from one `git ls-files -s -z`
    /// child run there. git status and ls-files --others do not see files
    /// in such a directory; `git worktree remove` deletes an uninitialised
    /// one's files without --force and refuses an initialised one without
    /// it. A missing path or one that is not a directory is skipped; any
    /// other error reading it is `Error::Io`. A record that is not mode,
    /// object, stage, tab and path is `Error::GitBadOutput`.
    pub fn filled_gitlinks(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, STAGED_ARGS)?;
        let mut paths = Vec::new();
        for record in stdout
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let Some((mode, path)) = parse_staged_record(record) else {
                return Err(Error::GitBadOutput {
                    argv: STAGED_ARGS.iter().map(OsString::from).collect(),
                    problem: format!("{} is not mode, object, stage, tab and path", shown(record)),
                });
            };
            if mode != GITLINK_MODE {
                continue;
            }
            let full = worktree.join(OsStr::from_bytes(path));
            let first = match std::fs::read_dir(&full) {
                Ok(mut entries) => entries.next(),
                Err(err)
                    if matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
                {
                    continue;
                }
                Err(source) => return Err(io_error("read", &full, source)),
            };
            match first {
                Some(Ok(_)) => paths.push(path.to_vec()),
                Some(Err(source)) => return Err(io_error("read", &full, source)),
                None => {}
            }
        }
        Ok(paths)
    }

    /// The paths of `worktree` whose tracked content differs from HEAD,
    /// staged or not, including a submodule whose checkout moved, as raw
    /// bytes in git's order, from one `git status` child run in `worktree`
    /// with `STATUS_ARGS`. Untracked and ignored files never count.
    /// Output `parse_status_paths` refuses is `Error::GitBadOutput`.
    pub fn tracked_changes(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, STATUS_ARGS)?;
        parse_status_paths(&stdout).map_err(|problem| Error::GitBadOutput {
            argv: STATUS_ARGS.iter().map(OsString::from).collect(),
            problem,
        })
    }

    /// The paths the commit being made in `worktree` changes against HEAD,
    /// as raw bytes in git's order, from one ordinary bounded `git diff
    /// --cached` child (`COMMIT_STAGED_ARGS`) run at `worktree`, which must
    /// be the worktree root. Aimed at wsx's own worktree, the child keeps
    /// the `GIT_INDEX_FILE` git gave its hook, so it reads the index git is
    /// committing (a path-limited commit's temporary one included), not the
    /// persistent one. The flags fix what config could change: no rename
    /// pairing, so both sides of a staged move are listed; no relative paths;
    /// no external diff or textconv; every submodule change. An unborn
    /// branch diffs against the empty tree. A failed child is
    /// `Error::GitFailed` and output `parse_staged_paths` refuses is
    /// `Error::GitBadOutput`, never fewer paths.
    pub fn commit_staged_paths(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, COMMIT_STAGED_ARGS)?;
        parse_staged_paths(&stdout).map_err(|problem| Error::GitBadOutput {
            argv: COMMIT_STAGED_ARGS.iter().map(OsString::from).collect(),
            problem,
        })
    }

    /// The operation `worktree` is in the middle of: the first of
    /// `PENDING_MARKERS` present (by `symlink_metadata`) in its own git
    /// directory, every marker being a per-worktree path.
    pub fn pending_operation(
        &self,
        git: &Git,
        worktree: &Path,
    ) -> Result<Option<PendingOperation>, Error> {
        let git_dir = self.worktree_git_dir(git, worktree)?;
        for (marker, operation) in PENDING_MARKERS {
            let path = git_dir.join(marker);
            match std::fs::symlink_metadata(&path) {
                Ok(_) => return Ok(Some(operation)),
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(source) => return Err(io_error("read", &path, source)),
            }
        }
        Ok(None)
    }

    /// The full ref of the branch a rebase in `worktree` is rewriting (git
    /// detaches HEAD while it rebases): the content, without its trailing
    /// LF, of the first of `rebase-merge/head-name` and
    /// `rebase-apply/head-name` present in its git directory; `None` when
    /// neither is.
    pub fn rebasing_branch(&self, git: &Git, worktree: &Path) -> Result<Option<Vec<u8>>, Error> {
        rebased_ref(&self.worktree_git_dir(git, worktree)?)
    }

    /// Whether `git_dir` is one of this repository's: its own, or a linked
    /// worktree's.
    fn has_git_dir(&self, git_dir: &Path) -> Result<bool, Error> {
        let found = git_dir
            .canonicalize()
            .map_err(|source| io_error("canonicalize", git_dir, source))?;
        let common = self.common_dir();
        Ok(found == common || found.parent() == Some(common.join("worktrees").as_path()))
    }

    /// Whether `worktree` has `branch`, a full ref, checked out; `None` when
    /// git, run there, does not act on this repository. A listed path can hold
    /// something else by now: git keeps the entry of a worktree that was moved
    /// away and finds another clone there no reason to prune it (RR-08). A
    /// directory git refuses to work in gives no answer either.
    pub fn is_worktree_on(
        &self,
        git: &Git,
        worktree: &Path,
        branch: &[u8],
    ) -> Result<Option<bool>, Error> {
        let own = |git_dir: PathBuf| self.has_git_dir(&git_dir);
        match self.worktree_git_dir(git, worktree).and_then(own) {
            Ok(true) => Ok(Some(
                self.head_branch(git, worktree)?.as_deref() == Some(branch),
            )),
            Ok(false) | Err(Error::GitFailed { .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Which branch a rebase or a bisect detached HEAD from in `worktree`, from
    /// one child (`rev-parse --absolute-git-dir`) and the files
    /// `rebasing_branch` and `bisecting_branch` read; a rebase counts first. A
    /// rebase or bisect that began on a detached HEAD holds no branch. Nothing
    /// is read from a git directory that is not one of this repository's, which
    /// another clone in the worktree's place has.
    pub fn paused_branch(&self, git: &Git, worktree: &Path) -> Result<Paused, Error> {
        let git_dir = self.worktree_git_dir(git, worktree)?;
        if !self.has_git_dir(&git_dir)? {
            return Ok(Paused::OtherRepository);
        }
        let on_branch = |name: &Vec<u8>| name.starts_with(b"refs/heads/");
        if let Some(branch) = rebased_ref(&git_dir)?.filter(on_branch) {
            return Ok(Paused::Rebase(branch));
        }
        // git refuses to make a branch whose name is an object id.
        let started = bisected_from(&git_dir)?.filter(|name| ObjectId::from_hex(name).is_none());
        Ok(started.map_or(Paused::No, |name| {
            Paused::Bisect([b"refs/heads/".as_slice(), &name].concat())
        }))
    }

    /// The full ref of the branch a bisect in `worktree` started on:
    /// `refs/heads/` and the content of `BISECT_START` in its git directory,
    /// without its trailing LF; `None` when the file is absent. git writes
    /// the short branch name there, or an object id for a bisect started
    /// detached, which never equals a branch ref once prefixed. Any other
    /// read failure is `Error::Io`.
    pub fn bisecting_branch(&self, git: &Git, worktree: &Path) -> Result<Option<Vec<u8>>, Error> {
        let started = bisected_from(&self.worktree_git_dir(git, worktree)?)?;
        Ok(started.map(|name| [b"refs/heads/".as_slice(), &name].concat()))
    }

    /// Whether a bisect is in progress in `worktree`: its own git directory
    /// holds `BISECT_START` (`bisecting_branch` reads it). Bisect is not a
    /// `PendingOperation`, so sync's refusals stay as they are; init refuses
    /// it on its own (D-26). A read failure other than absence is
    /// `Error::Io`.
    pub fn bisect_in_progress(&self, git: &Git, worktree: &Path) -> Result<bool, Error> {
        Ok(self.bisecting_branch(git, worktree)?.is_some())
    }

    /// The first line of `MERGE_MSG` in `worktree`'s git directory, without
    /// its LF: the message a merge that started there was given. `None`
    /// when the file is absent; any other read failure is `Error::Io`.
    pub fn merge_message_head(&self, git: &Git, worktree: &Path) -> Result<Option<Vec<u8>>, Error> {
        let path = self.worktree_git_dir(git, worktree)?.join("MERGE_MSG");
        match std::fs::read(&path) {
            Ok(content) => Ok(Some(
                content
                    .split(|byte| *byte == b'\n')
                    .next()
                    .unwrap_or_default()
                    .to_vec(),
            )),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
            Err(source) => Err(io_error("read", &path, source)),
        }
    }

    /// The full ref `worktree`'s HEAD names, from one `git symbolic-ref -q
    /// HEAD` child run there: exit 0 is its stdout without its one trailing
    /// LF (none is `Error::GitBadOutput`), exit 1 `None` (a detached HEAD),
    /// anything else `Error::GitFailed`.
    pub fn head_branch(&self, git: &Git, worktree: &Path) -> Result<Option<Vec<u8>>, Error> {
        read_head_branch(git, worktree, &HEAD_BRANCH_ARGS)
    }

    /// The immediate ref HEAD names in `worktree`, preserving a branch
    /// alias even when it points to a missing ref. The exit and output
    /// rules are the same as for `head_branch`.
    pub fn immediate_head_branch(
        &self,
        git: &Git,
        worktree: &Path,
    ) -> Result<Option<Vec<u8>>, Error> {
        read_head_branch(git, worktree, &IMMEDIATE_HEAD_BRANCH_ARGS)
    }

    /// The git directory of `worktree`, from one `rev-parse
    /// --absolute-git-dir` child run there: its stdout without exactly one
    /// trailing LF, as raw bytes, so a newline inside the path survives.
    /// Empty output or output without that LF is `Error::GitBadOutput`.
    fn worktree_git_dir(&self, git: &Git, worktree: &Path) -> Result<PathBuf, Error> {
        git.git_dir_of(worktree)
    }
}

impl Git {
    /// `Repo::worktree_git_dir`, for a caller with no `Repo`.
    pub(super) fn git_dir_of(&self, worktree: &Path) -> Result<PathBuf, Error> {
        let stdout = self.run(worktree, GIT_DIR_ARGS)?;
        match stdout.strip_suffix(b"\n") {
            Some(path) if !path.is_empty() => Ok(PathBuf::from(OsStr::from_bytes(path))),
            _ => Err(Error::GitBadOutput {
                argv: GIT_DIR_ARGS.iter().map(OsString::from).collect(),
                problem: format!("{} is not a path ending in a newline", shown(&stdout)),
            }),
        }
    }
}

/// What `Repo::paused_branch` finds. Branches are full refs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paused {
    /// Neither a rebase nor a bisect holds a branch there.
    No,
    /// A rebase there is rewriting this branch.
    Rebase(Vec<u8>),
    /// A bisect there started on this branch.
    Bisect(Vec<u8>),
    /// The directory belongs to another repository.
    OtherRepository,
}

/// The most `read_line` reads of a file that holds one ref name or object id,
/// far more than a path the system takes.
const LINE_LIMIT: u64 = 64 * 1024;

/// The content of `path` without its trailing LF, or `None` with no such file.
/// Anything but a regular file of at most `LINE_LIMIT` bytes is an error, never
/// a wait (ER-07).
fn read_line(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    match read_regular(path, LINE_LIMIT) {
        Ok(mut content) => {
            if content.last() == Some(&b'\n') {
                content.pop();
            }
            Ok(Some(content))
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(io_error("read", path, source)),
    }
}

/// What the rebase in progress in the git directory `git_dir` says it rewrites.
fn rebased_ref(git_dir: &Path) -> Result<Option<Vec<u8>>, Error> {
    for name in REBASE_HEAD_NAMES {
        if let Some(name) = read_line(&git_dir.join(name))? {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// What HEAD was when the bisect in progress in `git_dir` started: a short
/// branch name, or an object id when it was detached.
fn bisected_from(git_dir: &Path) -> Result<Option<Vec<u8>>, Error> {
    read_line(&git_dir.join("BISECT_START"))
}

fn read_head_branch(git: &Git, worktree: &Path, args: &[&str]) -> Result<Option<Vec<u8>>, Error> {
    let argv: Vec<OsString> = args.iter().map(OsString::from).collect();
    let output = git.run_output_within(worktree, &argv, &[], &[], CHILD_DEADLINE)?;
    match output.status.code() {
        Some(0) => match output.stdout.strip_suffix(b"\n") {
            Some(name) => Ok(Some(name.to_vec())),
            None => Err(Error::GitBadOutput {
                argv,
                problem: format!("{} does not end in a newline", shown(&output.stdout)),
            }),
        },
        Some(1) => Ok(None),
        status => Err(Error::GitFailed {
            argv,
            status,
            stderr: output.stderr,
        }),
    }
}

/// The argv of the child that lists the paths a commit changes
/// (`Repo::commit_staged_paths`).
const COMMIT_STAGED_ARGS: [&str; 11] = [
    NO_LAZY_FETCH,
    "diff",
    "--cached",
    "--name-status",
    "-z",
    "--no-renames",
    "--no-ext-diff",
    "--no-textconv",
    "--no-relative",
    "--ignore-submodules=none",
    "--",
];

/// The argv of the child that names the branch a worktree's HEAD names.
const HEAD_BRANCH_ARGS: [&str; 3] = ["symbolic-ref", "-q", "HEAD"];

/// The same lookup without resolution beyond HEAD's own target.
const IMMEDIATE_HEAD_BRANCH_ARGS: [&str; 4] = ["symbolic-ref", "-q", "--no-recurse", "HEAD"];

/// The argv of the child that names a worktree's own git directory.
const GIT_DIR_ARGS: [&str; 2] = ["rev-parse", "--absolute-git-dir"];

/// The files naming the branch a rebase rewrites, in the order they are
/// read: the merge backend's, then the apply backend's.
const REBASE_HEAD_NAMES: [&str; 2] = ["rebase-merge/head-name", "rebase-apply/head-name"];

/// The mode and path of one `git ls-files -s` record (`mode object
/// stage\tpath`), or `None` when it does not have that shape.
fn parse_staged_record(record: &[u8]) -> Option<(&[u8], &[u8])> {
    let tab = record.iter().position(|byte| *byte == b'\t')?;
    let (fields, path) = (&record[..tab], &record[tab + 1..]);
    let mut fields = fields.split(|byte| *byte == b' ');
    let (mode, object, stage) = (fields.next()?, fields.next()?, fields.next()?);
    let shaped = fields.next().is_none()
        && !mode.is_empty()
        && !object.is_empty()
        && !stage.is_empty()
        && !path.is_empty();
    shaped.then_some((mode, path))
}

/// `Error::Io` for `what` (a verb) failing on `path`.
fn io_error(what: &str, path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        what: format!("{what} {}", path.display()),
        source,
    }
}

/// An operation a worktree is in the middle of, which sync must not merge
/// over (D-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingOperation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    /// A multi-commit cherry-pick or revert, known only by its sequencer
    /// directory.
    Sequencer,
    /// A git am session, known by rebase-apply/applying; git rebase --apply
    /// writes rebasing there instead.
    Am,
}

impl PendingOperation {
    /// The operation as prose and git name it.
    pub fn word(self) -> &'static str {
        match self {
            PendingOperation::Merge => "merge",
            PendingOperation::Rebase => "rebase",
            PendingOperation::CherryPick => "cherry-pick",
            PendingOperation::Revert => "revert",
            PendingOperation::Sequencer => "cherry-pick or revert",
            PendingOperation::Am => "am",
        }
    }
}

/// The files and directories whose presence in a worktree's git directory
/// means an operation is in progress, in the order they are looked for:
/// rebase-apply/applying comes before rebase-apply, so a git am session is
/// not read as the rebase whose directory it shares.
const PENDING_MARKERS: [(&str, PendingOperation); 8] = [
    ("rebase-merge", PendingOperation::Rebase),
    ("rebase-apply/applying", PendingOperation::Am),
    ("rebase-apply", PendingOperation::Rebase),
    ("REBASE_HEAD", PendingOperation::Rebase),
    ("MERGE_HEAD", PendingOperation::Merge),
    ("CHERRY_PICK_HEAD", PendingOperation::CherryPick),
    ("REVERT_HEAD", PendingOperation::Revert),
    ("sequencer", PendingOperation::Sequencer),
];

/// The argv of the status child: porcelain v2 records, NUL-terminated, no
/// untracked files, no rename pairing and no stash header. A submodule
/// counts when its checkout moved, never for untracked content inside it;
/// `--ignore-submodules=untracked` is passed explicitly so a
/// `submodule.<name>.ignore=all` setting cannot hide a moved submodule.
/// Replace refs are off, as for the merge, so a replace ref of HEAD written
/// after sync's up-front refusal cannot make a clean worktree dirty.
const STATUS_ARGS: [&str; 9] = [
    NO_REPLACE_OBJECTS,
    "--no-optional-locks",
    "status",
    "--porcelain=v2",
    "-z",
    "--untracked-files=no",
    "--ignore-submodules=untracked",
    "--no-renames",
    "--no-show-stash",
];

/// The space-separated fields before the path of an ordinary changed entry
/// (`1 XY sub mH mI mW hH hI`).
const ORDINARY_FIELDS: usize = 8;

/// The space-separated fields before the path of an unmerged entry
/// (`u XY sub m1 m2 m3 mW h1 h2 h3`).
const UNMERGED_FIELDS: usize = 10;

/// The paths of the NUL-terminated porcelain v2 records in `stdout`, raw.
/// A record beginning `1 ` or `u ` carries its path after its fixed fields;
/// one beginning `# ` is a header and is skipped (git-status(1): parsers
/// ignore headers they do not recognise). Any other record (`2`, `?`, `!`),
/// which `STATUS_ARGS` never print, a record without a path or output not
/// ending in a NUL is an error naming it.
fn parse_status_paths(stdout: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    if stdout.is_empty() {
        return Ok(Vec::new());
    }
    let Some(body) = stdout.strip_suffix(b"\0") else {
        return Err(format!("{} does not end in a NUL", shown(stdout)));
    };
    let mut paths = Vec::new();
    for record in body.split(|byte| *byte == 0) {
        let fields = if record.starts_with(b"# ") {
            continue;
        } else if record.starts_with(b"1 ") {
            ORDINARY_FIELDS
        } else if record.starts_with(b"u ") {
            UNMERGED_FIELDS
        } else {
            return Err(format!("an unexpected record {}", shown(record)));
        };
        match record.splitn(fields + 1, |byte| *byte == b' ').nth(fields) {
            Some(path) if !path.is_empty() => paths.push(path.to_vec()),
            _ => return Err(format!("the record {} has no path", shown(record))),
        }
    }
    Ok(paths)
}

/// The entry a record builds up field by field.
struct Record {
    entry: WorktreeEntry,
    detached: bool,
    bare: bool,
}

/// The records of `git worktree list --porcelain -z`: each field ends in a
/// NUL and an empty field ends a record, so non-empty output ends in that
/// terminator. A record's first field is `worktree <path>`; later fields are
/// `HEAD <hex>` (checked, not kept), `branch <full ref>`, `detached`, `bare`,
/// `prunable` with or without a reason and `locked` with or without one; any
/// other field is ignored. A record with none of `branch`, `detached` and
/// `bare` is `unreadable`. A field before `worktree`, a second `worktree`, a
/// bad id, a record holding both `branch` and `detached`, or an unterminated
/// record is an error naming it.
fn parse_worktree_list(stdout: &[u8]) -> Result<Vec<WorktreeEntry>, String> {
    if stdout.is_empty() {
        return Ok(Vec::new());
    }
    let Some(body) = stdout.strip_suffix(b"\0") else {
        return Err(format!("{} does not end in a NUL", shown(stdout)));
    };
    let mut entries = Vec::new();
    let mut open: Option<Record> = None;
    for field in body.split(|byte| *byte == 0) {
        if field.is_empty() {
            let record = open.take().ok_or("an empty record")?;
            entries.push(WorktreeEntry {
                unreadable: record.entry.branch.is_none() && !record.detached && !record.bare,
                ..record.entry
            });
            continue;
        }
        if let Some(path) = field.strip_prefix(b"worktree ") {
            if open.is_some() {
                return Err(format!("a second worktree field {}", shown(field)));
            }
            open = Some(Record {
                entry: WorktreeEntry {
                    path: PathBuf::from(OsStr::from_bytes(path)),
                    branch: None,
                    prunable: false,
                    locked: false,
                    unreadable: false,
                },
                detached: false,
                bare: false,
            });
            continue;
        }
        let Some(record) = open.as_mut() else {
            return Err(format!("the field {} comes before worktree", shown(field)));
        };
        read_field(record, field)?;
    }
    match open {
        Some(record) => Err(format!(
            "the record of {} is not terminated",
            record.entry.path.display()
        )),
        None => Ok(entries),
    }
}

/// Applies one field after `worktree` to `record`.
fn read_field(record: &mut Record, field: &[u8]) -> Result<(), String> {
    let both = || {
        format!(
            "the record of {} is both on a branch and detached",
            record.entry.path.display()
        )
    };
    if let Some(hex) = field.strip_prefix(b"HEAD ") {
        ObjectId::from_hex(hex).ok_or_else(|| format!("a bad HEAD id {}", shown(hex)))?;
    } else if let Some(branch) = field.strip_prefix(b"branch ") {
        if record.detached {
            return Err(both());
        }
        record.entry.branch = Some(branch.to_vec());
    } else if field == b"detached" {
        if record.entry.branch.is_some() {
            return Err(both());
        }
        record.detached = true;
    } else if field == b"bare" {
        record.bare = true;
    } else if field == b"prunable" || field.starts_with(b"prunable ") {
        record.entry.prunable = true;
    } else if field == b"locked" || field.starts_with(b"locked ") {
        record.entry.locked = true;
    }
    Ok(())
}

/// `bytes` for a message: lossily as text, quoted and escaped.
fn shown(bytes: &[u8]) -> String {
    format!("{:?}", String::from_utf8_lossy(bytes))
}

fn worktree_remove_args(path: &Path, discard: bool) -> Vec<OsString> {
    let mut argv: Vec<OsString> = WORKTREE_REMOVE_ARGS.iter().map(OsString::from).collect();
    if discard {
        argv.push("--force".into());
    }
    argv.push(path.as_os_str().into());
    argv
}

fn worktree_change(git: &Git, cwd: &Path, argv: Vec<OsString>) -> Result<(), Error> {
    let locale = [(LOCALE_VAR, OsStr::new("C"))];
    let output = git.run_output_within(cwd, &argv, &[], &locale, MERGE_DEADLINE)?;
    check_worktree_change(argv, output)
}

fn check_worktree_change(argv: Vec<OsString>, output: Output) -> Result<(), Error> {
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::GitFailed {
            argv,
            status: output.status.code(),
            stderr: output.stderr,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Paused;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use super::super::testing::{self, Scratch, T0, TICK, commit_all, git_ok, write};
    use super::super::{Error, Git, Repo};
    use super::{
        PENDING_MARKERS, PendingOperation, WorktreeEntry, bisected_from, parse_status_paths,
        parse_worktree_list, rebased_ref,
    };

    /// Fails the test with `err`.
    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }

    /// `<root>/<name>`, a repository on `main` with `a.txt` and `b.txt`
    /// committed.
    fn status_repo(scratch: &Scratch, name: &str) -> PathBuf {
        let dir = scratch.root.join(name);
        ok(write(&dir.join("a.txt"), b"a\n"));
        ok(write(&dir.join("b.txt"), b"b\n"));
        ok(git_ok(scratch, &dir, ["init", "-q", "-b", "main"]));
        ok(commit_all(scratch, &dir, "base", T0));
        dir
    }

    /// `tracked_changes` of `dir`, read through the repository found there.
    fn changes(scratch: &Scratch, dir: &Path) -> Vec<Vec<u8>> {
        let repo = Repo::discover(dir).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        repo.tracked_changes(&git, dir)
            .unwrap_or_else(|err| panic!("tracked_changes: {err}"))
    }

    /// The NUL-terminated records of `stdout`.
    fn nul_records(stdout: &[u8]) -> Vec<&[u8]> {
        stdout
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .collect()
    }

    #[test]
    fn untracked_paths_lists_untracked_files_and_skips_ignored_ones() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-paths").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(write(&dir.join(".git/info/exclude"), b"build/\n"));
        ok(write(&dir.join("build/out.o"), b"object\n"));
        ok(write(&dir.join("notes.txt"), b"mine\n"));
        ok(write(&dir.join("a.txt"), b"a, edited\n"));
        let repo = Repo::discover(&dir).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let untracked = repo
            .untracked_paths(&git, &dir)
            .unwrap_or_else(|err| panic!("untracked_paths: {err}"));
        assert_eq!(untracked, vec![b"notes.txt".to_vec()]);
    }

    #[test]
    fn untracked_only_is_clean() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-untracked").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(write(&dir.join("scratch.txt"), b"scratch\n"));
        assert_eq!(changes(&scratch, &dir), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn unstaged_change_is_listed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-unstaged").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(write(&dir.join("a.txt"), b"changed\n"));
        assert_eq!(changes(&scratch, &dir), vec![b"a.txt".to_vec()]);
    }

    #[test]
    fn staged_change_is_listed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-staged").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(write(&dir.join("b.txt"), b"changed\n"));
        ok(git_ok(&scratch, &dir, ["add", "b.txt"]));
        assert_eq!(changes(&scratch, &dir), vec![b"b.txt".to_vec()]);
    }

    #[test]
    fn staged_rename_lists_both_paths() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-rename").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(git_ok(&scratch, &dir, ["mv", "a.txt", "c.txt"]));
        let mut listed = changes(&scratch, &dir);
        listed.sort();
        assert_eq!(listed, vec![b"a.txt".to_vec(), b"c.txt".to_vec()]);
    }

    /// `status_repo` named `repo` with the repository `<root>/subsrc` added
    /// as the submodule `sub` and committed.
    fn with_submodule(scratch: &Scratch) -> PathBuf {
        let source = status_repo(scratch, "subsrc");
        let dir = status_repo(scratch, "repo");
        ok(git_ok(
            scratch,
            &dir,
            [
                OsStr::new("-c"),
                OsStr::new("protocol.file.allow=always"),
                OsStr::new("submodule"),
                OsStr::new("add"),
                OsStr::new("-q"),
                source.as_os_str(),
                OsStr::new("sub"),
            ],
        ));
        ok(commit_all(scratch, &dir, "add sub", T0 + TICK));
        dir
    }

    #[test]
    fn moved_submodule_is_listed_despite_ignore_all() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-submodule").expect("scratch");
        let dir = with_submodule(&scratch);
        let sub = dir.join("sub");
        ok(write(&sub.join("c.txt"), b"c\n"));
        ok(commit_all(&scratch, &sub, "move", T0 + 2 * TICK));
        ok(git_ok(
            &scratch,
            &dir,
            ["config", "--local", "submodule.sub.ignore", "all"],
        ));
        let plain = ok(git_ok(&scratch, &dir, ["status", "--porcelain=v2"]));
        assert!(
            !plain.windows(3).any(|window| window == b"sub"),
            "git status lists the submodule despite ignore=all: {:?}",
            String::from_utf8_lossy(&plain)
        );
        assert_eq!(changes(&scratch, &dir), vec![b"sub".to_vec()]);
    }

    #[test]
    fn untracked_content_in_a_submodule_is_clean() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-submodule-untracked").expect("scratch");
        let dir = with_submodule(&scratch);
        ok(write(&dir.join("sub/scratch.txt"), b"scratch\n"));
        assert_eq!(changes(&scratch, &dir), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn status_paths_are_raw_bytes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let name: &[u8] = b"new\nline\xff.txt";
        let scratch = Scratch::new("status-raw").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        let file = dir.join(OsStr::from_bytes(name));
        ok(write(&file, b"one\n"));
        ok(commit_all(&scratch, &dir, "odd name", T0 + TICK));
        ok(write(&file, b"two\n"));
        assert_eq!(changes(&scratch, &dir), vec![name.to_vec()]);
    }

    #[test]
    fn parse_refuses_an_untracked_record() {
        let problem = parse_status_paths(b"? x\0").expect_err("an untracked record is refused");
        assert!(problem.contains("? x"), "{problem}");
    }

    #[test]
    fn parse_refuses_a_record_with_an_empty_path() {
        let id = "a".repeat(40);
        let stdout = format!("1 .M N... 100644 100644 100644 {id} {id} \0");
        let problem = parse_status_paths(stdout.as_bytes()).expect_err("an empty path is refused");
        assert!(problem.contains("has no path"), "{problem}");
    }

    #[test]
    fn stash_with_show_stash_is_clean() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-stash").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(git_ok(
            &scratch,
            &dir,
            ["config", "--local", "status.showStash", "true"],
        ));
        ok(write(&dir.join("a.txt"), b"changed\n"));
        ok(git_ok(&scratch, &dir, ["stash", "push", "-q"]));
        let shown = ok(git_ok(&scratch, &dir, ["status", "--porcelain=v2", "-z"]));
        assert!(
            nul_records(&shown)
                .iter()
                .any(|record| record.starts_with(b"# stash 1")),
            "git status prints no stash header under status.showStash: {:?}",
            String::from_utf8_lossy(&shown)
        );
        assert_eq!(changes(&scratch, &dir), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn parse_skips_a_header_record() {
        let id = "a".repeat(40);
        let stdout = format!("# stash 1\x001 .M N... 100644 100644 100644 {id} {id} src/a b.txt\0");
        assert_eq!(
            parse_status_paths(stdout.as_bytes()),
            Ok(vec![b"src/a b.txt".to_vec()])
        );
    }

    /// The trimmed stdout of git's `args` in `dir`.
    fn line(scratch: &Scratch, dir: &Path, args: &[&str]) -> Vec<u8> {
        let mut stdout = git_ok(scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
        while stdout.last() == Some(&b'\n') {
            stdout.pop();
        }
        stdout
    }

    #[test]
    fn worktree_list_finds_the_branch_of_each_worktree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("worktree-list").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let repo = Repo::discover(&worktrees.main).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);

        let mut listed = repo
            .worktree_list(&git)
            .unwrap_or_else(|err| panic!("worktree_list: {err}"));

        let mut expected: Vec<WorktreeEntry> = [&worktrees.main, &worktrees.wt1, &worktrees.wt2]
            .into_iter()
            .map(|dir| {
                let top = line(&scratch, dir, &["rev-parse", "--show-toplevel"]);
                WorktreeEntry {
                    path: PathBuf::from(String::from_utf8(top).expect("a UTF-8 path")),
                    branch: Some(line(&scratch, dir, &["symbolic-ref", "HEAD"])),
                    prunable: false,
                    locked: false,
                    unreadable: false,
                }
            })
            .collect();
        // git lists the main worktree first and the linked ones by path.
        listed.sort_by(|a, b| a.path.cmp(&b.path));
        expected.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(listed, expected);
    }

    #[test]
    fn parse_worktree_list_refuses_malformed_records() {
        let id = "a".repeat(40);
        let good = format!(
            "worktree /m\0HEAD {id}\0branch refs/heads/main\0locked\0\0worktree /d\0HEAD {id}\0detached\0prunable gitdir file points to non-existent location\0locked held\0\0worktree /u\0HEAD {id}\0\0worktree /b\0bare\0\0"
        );
        assert_eq!(
            parse_worktree_list(good.as_bytes()),
            Ok(vec![
                WorktreeEntry {
                    path: PathBuf::from("/m"),
                    branch: Some(b"refs/heads/main".to_vec()),
                    prunable: false,
                    locked: true,
                    unreadable: false,
                },
                WorktreeEntry {
                    path: PathBuf::from("/d"),
                    branch: None,
                    prunable: true,
                    locked: true,
                    unreadable: false,
                },
                WorktreeEntry {
                    path: PathBuf::from("/u"),
                    branch: None,
                    prunable: false,
                    locked: false,
                    unreadable: true,
                },
                WorktreeEntry {
                    path: PathBuf::from("/b"),
                    branch: None,
                    prunable: false,
                    locked: false,
                    unreadable: false,
                },
            ])
        );
        for (bad, named) in [
            (format!("HEAD {id}\0worktree /m\0\0"), "before worktree"),
            ("worktree /m\0HEAD 12\0\0".to_owned(), "a bad HEAD id"),
            (
                "worktree /m\0branch refs/heads/x\0detached\0\0".to_owned(),
                "both on a branch and detached",
            ),
            ("worktree /m\0\0worktree /n\0".to_owned(), "not terminated"),
            (
                "worktree /m\0\0worktree /n".to_owned(),
                "does not end in a NUL",
            ),
        ] {
            let problem =
                parse_worktree_list(bad.as_bytes()).expect_err(&format!("{bad:?} must be refused"));
            assert!(problem.contains(named), "{bad:?}: {problem}");
        }
    }

    /// The path git names for `name` under the git directory of `dir`
    /// (`rev-parse --git-path`), resolved against `dir` when relative; only
    /// the one trailing LF is removed, so a newline inside it survives.
    fn git_path(scratch: &Scratch, dir: &Path, name: &str) -> PathBuf {
        let mut stdout = ok(git_ok(scratch, dir, ["rev-parse", "--git-path", name]));
        assert_eq!(stdout.pop(), Some(b'\n'), "rev-parse ends its line");
        dir.join(OsStr::from_bytes(&stdout))
    }

    /// The repository found at `dir` and a helper with the scratch
    /// environment.
    fn open(scratch: &Scratch, dir: &Path) -> (Repo, Git) {
        let repo = Repo::discover(dir).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (repo, git)
    }

    /// The repository at `dir` and a helper whose git prints `git_dir` and
    /// a LF for `rev-parse --absolute-git-dir` and runs the real git
    /// otherwise.
    fn printing_git_dir(scratch: &Scratch, dir: &Path, git_dir: &Path) -> (Repo, Git) {
        let body = format!(
            "if [ \"$*\" = 'rev-parse --absolute-git-dir' ]; then printf '%s\\n' {}; exit 0; fi\n\
             exec {} \"$@\"",
            testing::sh_quote(git_dir),
            testing::sh_quote(&testing::real_git())
        );
        let repo = Repo::discover(dir).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(testing::fake_git(scratch, &body), &repo);
        (repo, git)
    }

    #[test]
    fn pending_operation_reports_a_marker_it_cannot_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("pending-unreadable").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        let file = scratch.root.join("not-a-directory");
        ok(write(&file, b""));
        let (repo, git) = printing_git_dir(&scratch, &dir, &file);
        match repo.pending_operation(&git, &dir) {
            Err(Error::Io { .. }) => {}
            other => panic!("pending_operation: {other:?}"),
        }
    }

    #[test]
    fn empty_git_dir_line_is_bad_output() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("git-dir-empty").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        let (repo, git) = printing_git_dir(&scratch, &dir, Path::new(""));
        match repo.pending_operation(&git, &dir) {
            Err(Error::GitBadOutput { .. }) => {}
            other => panic!("pending_operation: {other:?}"),
        }
    }

    #[test]
    fn rebasing_branch_reports_a_head_name_it_cannot_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("rebasing-unreadable").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(write(&git_path(&scratch, &dir, "rebase-merge"), b""));
        let (repo, git) = open(&scratch, &dir);
        match repo.rebasing_branch(&git, &dir) {
            Err(Error::Io { .. }) => {}
            other => panic!("rebasing_branch: {other:?}"),
        }
    }

    #[test]
    fn pending_operation_names_each_marker() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("pending-markers").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let (repo, git) = open(&scratch, &worktrees.main);
        let pending = || {
            repo.pending_operation(&git, &worktrees.wt1)
                .unwrap_or_else(|err| panic!("pending_operation: {err}"))
        };
        assert_eq!(pending(), None, "with no marker");
        for (marker, operation) in PENDING_MARKERS {
            let path = git_path(&scratch, &worktrees.wt1, marker);
            let directory = matches!(marker, "rebase-merge" | "rebase-apply" | "sequencer");
            // The nested marker is a file inside its own rebase-apply
            // directory, which is created with it and removed after it.
            let parent = (marker == "rebase-apply/applying")
                .then(|| git_path(&scratch, &worktrees.wt1, "rebase-apply"));
            if let Some(parent) = &parent {
                std::fs::create_dir(parent)
                    .unwrap_or_else(|err| panic!("create {}: {err}", parent.display()));
            }
            if directory {
                std::fs::create_dir(&path)
            } else {
                std::fs::write(&path, b"")
            }
            .unwrap_or_else(|err| panic!("create {}: {err}", path.display()));
            assert_eq!(pending(), Some(operation), "{marker}");
            if directory {
                std::fs::remove_dir(&path)
            } else {
                std::fs::remove_file(&path)
            }
            .unwrap_or_else(|err| panic!("remove {}: {err}", path.display()));
            if let Some(parent) = &parent {
                std::fs::remove_dir(parent)
                    .unwrap_or_else(|err| panic!("remove {}: {err}", parent.display()));
            }
        }
    }

    #[test]
    fn rebasing_branch_reads_head_name() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("rebasing-branch").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(git_ok(&scratch, &dir, ["switch", "-q", "-c", "topic"]));
        ok(write(&dir.join("a.txt"), b"topic\n"));
        ok(commit_all(&scratch, &dir, "topic", T0 + TICK));
        ok(git_ok(&scratch, &dir, ["switch", "-q", "main"]));
        ok(write(&dir.join("a.txt"), b"main\n"));
        ok(commit_all(&scratch, &dir, "main", T0 + 2 * TICK));
        ok(git_ok(&scratch, &dir, ["switch", "-q", "topic"]));
        let (repo, git) = open(&scratch, &dir);
        let rebasing = || {
            repo.rebasing_branch(&git, &dir)
                .unwrap_or_else(|err| panic!("rebasing_branch: {err}"))
        };
        assert_eq!(rebasing(), None, "before the rebase");
        let rebase = ok(testing::git(&scratch, &dir, ["rebase", "main"]));
        assert!(!rebase.status.success(), "the rebase stops on its conflict");
        assert_eq!(rebasing(), Some(b"refs/heads/topic".to_vec()));
    }

    #[test]
    fn bisecting_branch_reads_bisect_start() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("bisecting-branch").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        let (repo, git) = open(&scratch, &dir);
        let bisecting = || {
            repo.bisecting_branch(&git, &dir)
                .unwrap_or_else(|err| panic!("bisecting_branch: {err}"))
        };
        assert_eq!(bisecting(), None, "with no BISECT_START");
        ok(write(
            &git_path(&scratch, &dir, "BISECT_START"),
            b"feature/x\n",
        ));
        assert_eq!(bisecting(), Some(b"refs/heads/feature/x".to_vec()));
    }

    /// ER-07: a FIFO nothing writes to, in place of a file that names the
    /// branch, is an error naming it and never a wait.
    #[test]
    fn a_fifo_in_place_of_a_paused_branch_is_refused_at_once() {
        if testing::rerun_scrubbed() {
            return;
        }
        let names = [
            "BISECT_START",
            "rebase-merge/head-name",
            "rebase-apply/head-name",
        ];
        for (index, name) in names.into_iter().enumerate() {
            let scratch = Scratch::new(&format!("paused-fifo-{index}")).expect("scratch");
            let dir = status_repo(&scratch, "repo");
            let path = git_path(&scratch, &dir, name);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("create it");
            let made = testing::command("mkfifo", &scratch.root, &scratch.env)
                .arg(&path)
                .status()
                .expect("spawn mkfifo");
            assert!(made.success(), "{made}");
            let git_dir = git_path(&scratch, &dir, ".");
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                // What `paused_branch` reads, in its order.
                let read = rebased_ref(&git_dir).and_then(|_| bisected_from(&git_dir));
                let _ = sender.send(read);
            });
            let err = receiver
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap_or_else(|_| panic!("{name}: the read is blocked"))
                .expect_err("a FIFO names no branch");
            let text = format!("{err:#}");
            assert!(matches!(err, Error::Io { .. }), "{name}: {text}");
            assert!(text.contains(name), "{name}: {text}");
            assert!(text.contains("not a regular file"), "{name}: {text}");
        }
    }

    /// `paused_branch` tells a rebase from a bisect, takes the rebase first,
    /// and names no branch for one that began on a detached HEAD.
    #[test]
    fn paused_branch_names_what_head_came_off() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paused-branch").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        let (repo, git) = open(&scratch, &dir);
        let paused = || {
            repo.paused_branch(&git, &dir)
                .unwrap_or_else(|err| panic!("paused_branch: {err}"))
        };
        assert_eq!(paused(), Paused::No, "before either");
        let started = git_path(&scratch, &dir, "BISECT_START");
        ok(write(&started, format!("{}\n", "1".repeat(40)).as_bytes()));
        assert_eq!(paused(), Paused::No, "a bisect of a detached HEAD");
        ok(write(&started, b"feature/x\n"));
        assert_eq!(paused(), Paused::Bisect(b"refs/heads/feature/x".to_vec()));
        let rebase = git_path(&scratch, &dir, "rebase-merge");
        std::fs::create_dir(&rebase).expect("create rebase-merge");
        ok(write(&rebase.join("head-name"), b"detached HEAD\n"));
        assert_eq!(paused(), Paused::Bisect(b"refs/heads/feature/x".to_vec()));
        ok(write(&rebase.join("head-name"), b"refs/heads/topic\n"));
        assert_eq!(paused(), Paused::Rebase(b"refs/heads/topic".to_vec()));
    }

    /// `bisect_in_progress` reads the marker of the worktree it is given: a
    /// bisect started in a linked worktree is in progress there and not in
    /// the main worktree.
    #[test]
    fn bisect_in_progress_reads_the_worktrees_own_marker() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("bisect-in-progress").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        let linked = scratch.root.join("linked");
        ok(git_ok(
            &scratch,
            &dir,
            [
                "worktree".as_ref(),
                "add".as_ref(),
                "-q".as_ref(),
                "--detach".as_ref(),
                linked.as_os_str(),
                "HEAD".as_ref(),
            ],
        ));
        let (repo, git) = open(&scratch, &dir);
        let bisecting = |worktree: &Path| {
            repo.bisect_in_progress(&git, worktree)
                .unwrap_or_else(|err| panic!("bisect_in_progress: {err}"))
        };
        assert!(!bisecting(&linked), "before the bisect");
        ok(git_ok(
            &scratch,
            &linked,
            ["bisect", "start", "--no-checkout"],
        ));
        assert!(bisecting(&linked), "the linked worktree is bisecting");
        assert!(!bisecting(&dir), "the main worktree is not bisecting");
        ok(git_ok(&scratch, &linked, ["bisect", "reset"]));
        assert!(!bisecting(&linked), "after bisect reset");
    }

    #[test]
    fn am_session_is_pending_am() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("pending-am").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(write(&dir.join("a.txt"), b"b\n"));
        ok(commit_all(&scratch, &dir, "b", T0 + TICK));
        let patches = scratch.root.join("patches");
        let mut printed = ok(git_ok(
            &scratch,
            &dir,
            [
                OsStr::new("format-patch"),
                OsStr::new("-1"),
                OsStr::new("-o"),
                patches.as_os_str(),
            ],
        ));
        assert_eq!(printed.pop(), Some(b'\n'), "format-patch ends its line");
        let patch = PathBuf::from(OsStr::from_bytes(&printed));
        ok(git_ok(&scratch, &dir, ["reset", "-q", "--hard", "HEAD~1"]));
        ok(write(&dir.join("a.txt"), b"c\n"));
        ok(commit_all(&scratch, &dir, "c", T0 + 2 * TICK));
        let am = ok(testing::git(
            &scratch,
            &dir,
            [OsStr::new("am"), patch.as_os_str()],
        ));
        assert!(!am.status.success(), "git am stops on its conflict");
        let applying = git_path(&scratch, &dir, "rebase-apply/applying");
        assert!(applying.exists(), "{} exists", applying.display());
        let (repo, git) = open(&scratch, &dir);
        let operation = repo
            .pending_operation(&git, &dir)
            .unwrap_or_else(|err| panic!("pending_operation: {err}"))
            .expect("an operation is in progress");
        assert_eq!(operation.word(), "am");
    }

    #[test]
    fn apply_rebase_is_still_pending_rebase() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("pending-apply-rebase").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        ok(git_ok(&scratch, &dir, ["switch", "-q", "-c", "side"]));
        ok(write(&dir.join("a.txt"), b"d\n"));
        ok(commit_all(&scratch, &dir, "d", T0 + TICK));
        ok(git_ok(&scratch, &dir, ["switch", "-q", "main"]));
        ok(write(&dir.join("a.txt"), b"c\n"));
        ok(commit_all(&scratch, &dir, "c", T0 + 2 * TICK));
        ok(git_ok(&scratch, &dir, ["switch", "-q", "side"]));
        let rebase = ok(testing::git(&scratch, &dir, ["rebase", "--apply", "main"]));
        assert!(!rebase.status.success(), "the rebase stops on its conflict");
        let rebasing = git_path(&scratch, &dir, "rebase-apply/rebasing");
        assert!(rebasing.exists(), "{} exists", rebasing.display());
        let applying = git_path(&scratch, &dir, "rebase-apply/applying");
        assert!(!applying.exists(), "{} is absent", applying.display());
        let (repo, git) = open(&scratch, &dir);
        let operation = repo
            .pending_operation(&git, &dir)
            .unwrap_or_else(|err| panic!("pending_operation: {err}"))
            .expect("an operation is in progress");
        assert_eq!(operation.word(), "rebase");
    }

    #[test]
    fn head_branch_reads_the_worktree_head() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("head-branch").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let (repo, git) = open(&scratch, &worktrees.main);
        let head = |dir: &Path| {
            repo.head_branch(&git, dir)
                .unwrap_or_else(|err| panic!("head_branch {}: {err}", dir.display()))
        };
        for dir in [&worktrees.main, &worktrees.wt1, &worktrees.wt2] {
            let mut printed = ok(git_ok(
                &scratch,
                dir,
                ["rev-parse", "--symbolic-full-name", "HEAD"],
            ));
            assert_eq!(printed.pop(), Some(b'\n'), "rev-parse's trailing LF");
            assert_eq!(head(dir), Some(printed), "{}", dir.display());
        }
        ok(git_ok(
            &scratch,
            &worktrees.wt1,
            ["switch", "-q", "--detach"],
        ));
        assert_eq!(head(&worktrees.wt1), None, "a detached HEAD");
    }

    #[test]
    fn immediate_head_branch_preserves_alias() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("immediate-holder-head").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).expect("linked worktrees");
        let holder = &worktrees.wt1;
        let (repo, git) = open(&scratch, &worktrees.main);
        let alias = "refs/heads/alias";
        let unborn = "refs/heads/unborn";
        ok(git_ok(&scratch, holder, ["symbolic-ref", alias, unborn]));
        for target in [alias, unborn] {
            ok(git_ok(&scratch, holder, ["symbolic-ref", "HEAD", target]));
            assert_eq!(
                repo.immediate_head_branch(&git, holder)
                    .expect("holder HEAD"),
                Some(target.as_bytes().to_vec())
            );
            assert_eq!(
                repo.head_branch(&git, holder).expect("recursive HEAD"),
                Some(unborn.as_bytes().to_vec())
            );
            assert_eq!(
                repo.immediate_head_branch(&git, &worktrees.main)
                    .expect("main HEAD"),
                Some(b"refs/heads/main".to_vec())
            );
        }
        ok(git_ok(
            &scratch,
            holder,
            ["switch", "-q", "--detach", "main"],
        ));
        assert_eq!(
            repo.immediate_head_branch(&git, holder)
                .expect("detached holder HEAD"),
            None
        );
        let env = testing::fake_git(
            &scratch,
            "printf 'fixture cannot read HEAD\\n' >&2\nexit 19",
        );
        let failing = Git::for_repo(env, &repo);
        assert!(matches!(
            repo.immediate_head_branch(&failing, holder),
            Err(Error::GitFailed { status: Some(19), stderr, .. }) if stderr == b"fixture cannot read HEAD\n"
        ));
    }

    #[test]
    fn worktree_list_marks_detached_and_prunable() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("worktree-detached").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).unwrap_or_else(|err| panic!("{err}"));
        ok(git_ok(
            &scratch,
            &worktrees.wt1,
            ["switch", "-q", "--detach"],
        ));
        std::fs::remove_dir_all(&worktrees.wt2)
            .unwrap_or_else(|err| panic!("remove {}: {err}", worktrees.wt2.display()));
        let (repo, git) = open(&scratch, &worktrees.main);
        let listed = repo
            .worktree_list(&git)
            .unwrap_or_else(|err| panic!("worktree_list: {err}"));
        let entry = |path: &Path| {
            listed
                .iter()
                .find(|entry| entry.path == path)
                .unwrap_or_else(|| panic!("{} is not listed: {listed:?}", path.display()))
        };
        assert_eq!(entry(&worktrees.wt1).branch, None, "wt1 is detached");
        assert!(!entry(&worktrees.wt1).prunable, "wt1 still exists");
        assert!(entry(&worktrees.wt2).prunable, "wt2's directory is gone");
    }

    #[test]
    fn worktree_list_reads_raw_path_bytes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("worktree-raw").expect("scratch");
        let dir = status_repo(&scratch, "repo");
        let linked = scratch
            .root
            .join(OsStr::from_bytes(b"linked\nwith\xffbyte"));
        ok(git_ok(
            &scratch,
            &dir,
            [
                OsStr::new("worktree"),
                OsStr::new("add"),
                OsStr::new("-q"),
                OsStr::new("-b"),
                OsStr::new("linked"),
                linked.as_os_str(),
            ],
        ));
        let (repo, git) = open(&scratch, &dir);
        let listed = repo
            .worktree_list(&git)
            .unwrap_or_else(|err| panic!("worktree_list: {err}"));
        assert!(
            listed.iter().any(|entry| entry.path == linked
                && entry.branch.as_deref() == Some(b"refs/heads/linked".as_slice())),
            "{listed:?}"
        );
    }

    #[test]
    fn parse_refuses_a_field_before_worktree() {
        let bad = format!("HEAD {}\0worktree /m\0\0", "a".repeat(40));
        let problem = parse_worktree_list(bad.as_bytes()).expect_err("a field before worktree");
        assert!(problem.contains("HEAD"), "{problem}");
        assert!(problem.contains("before worktree"), "{problem}");
    }

    #[test]
    fn pending_operation_reads_a_git_dir_with_a_newline() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("pending-newline").expect("scratch");
        let parent = scratch.root.join("dir\nwith a newline");
        std::fs::create_dir(&parent)
            .unwrap_or_else(|err| panic!("create {}: {err}", parent.display()));
        let dir = parent.join("repo");
        ok(write(&dir.join("a.txt"), b"a\n"));
        ok(git_ok(&scratch, &dir, ["init", "-q", "-b", "main"]));
        ok(commit_all(&scratch, &dir, "base", T0));
        let (repo, git) = open(&scratch, &dir);

        let merge_head = git_path(&scratch, &dir, "MERGE_HEAD");
        ok(write(&merge_head, b""));
        assert!(
            merge_head.exists(),
            "{} was not written",
            merge_head.display()
        );
        let pending = repo
            .pending_operation(&git, &dir)
            .unwrap_or_else(|err| panic!("pending_operation: {err}"));
        assert_eq!(pending, Some(PendingOperation::Merge));

        let head_name = git_path(&scratch, &dir, "rebase-merge/head-name");
        ok(write(&head_name, b"refs/heads/main\n"));
        assert!(
            head_name.exists(),
            "{} was not written",
            head_name.display()
        );
        let rebasing = repo
            .rebasing_branch(&git, &dir)
            .unwrap_or_else(|err| panic!("rebasing_branch: {err}"));
        assert_eq!(rebasing, Some(b"refs/heads/main".to_vec()));
    }
}
