//! wsx's git layer: repository resolution and reads through gix, history
//! changes through the `git` binary.
//!
//! wsx opens a repository only through `Repo::discover`, the single place gix
//! is asked to find one. It honours `GIT_DIR` and `GIT_INDEX_FILE` the way git
//! does, so wsx resolves the same repository inside a hook as git would, and
//! canonicalises the worktree, git dir and common dir once, there.
//!
//! Every history change goes through `Git`, which runs the real `git` binary,
//! so the user's hooks, signing, merge drivers and credentials apply exactly
//! as they would to a git command the user typed.
//!
//! gix types never leave this module: callers get wsx's own types (`ObjectId`,
//! raw-byte paths), and a gix error crosses the boundary only as its message.
//!
//! Every refusal names its cause: an `Error` renders a message a user can act
//! on without reading wsx's source.

mod commit;
mod config;
mod files;
mod merge;
mod objects;
mod patches;
mod push;
mod quote;
mod range;
mod reads;
mod refs;
mod remerge;
mod replay;
mod repo;
mod spawn;
mod staleness;
mod temp_worktree;
#[cfg(test)]
pub(crate) mod testing;
mod transaction;
mod trees;
mod worktrees;

pub use commit::IndexEntry;
pub use config::{
    ConfigRead, HOOK_NAMES, HookChange, HookConflicts, HookEventOff, HookFile, HookRecord,
    HookSection, KeyRecord, KeysOutcome, PROTECTED_BRANCHES, Registration, RegistrationOutcome,
    RegistrationState,
};
#[cfg(test)]
pub use config::{HOOK_EVENT_KEYS, HookConflict};
pub(crate) use files::open_without_waiting;
pub(crate) use merge::{AutomaticMerge, FETCH_ARGS, trial_lands};
pub use merge::{MERGE_REFUSED_TO_START, merge_argv};
pub use objects::{RootEntry, TipObjects};
pub use patches::Patch;
pub use push::PushUpdate;
#[cfg(test)]
pub use quote::{MARKED_NAME, unsafe_command_word};
pub use quote::{ShellWord, prose_path, prose_word, reads_as_option, shell_path, shell_word};
pub use quote::{c_quote, c_unquote, relayed, safe_diagnostic};
pub use range::CommitCounts;
pub use reads::{ChangeKind, TreeChange};
pub use refs::{ExactRef, RefRecord, check_full_ref_name, is_branch_name};
pub(crate) use replay::PathMove;
pub use repo::Repo;
pub use spawn::{Git, GitRequirement, GitVersion, RUNTIME_FLOOR};
pub(crate) use staleness::epoch_seconds;
pub use temp_worktree::{TempWorktree, sweep_leftovers};
pub use transaction::RefUpdate;
pub(crate) use trees::BlobRead;
pub use trees::{ListedEntry, MODE_BLOB, MODE_EXECUTABLE, MODE_GITLINK, MODE_SYMLINK, MODE_TREE};
pub use worktrees::{Paused, PendingOperation, WorktreeEntry};

use std::ffi::OsString;
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// git's global option that turns off fetching a missing object from a
/// promisor remote. Every model child that could read an object passes it
/// first (research G3), so a read never reaches the network.
const NO_LAZY_FETCH: &str = "--no-lazy-fetch";

/// git's global option that turns off replace refs for the child. A read by
/// id after the model's replace-ref guard (D-22) passes it, so a replace ref
/// made after the guard ran changes nothing that read returns.
const NO_REPLACE_OBJECTS: &str = "--no-replace-objects";

/// What a fix line names for a remote that has no name to print: a push to a
/// URL, or a name no shell quoting can carry.
const REMOTE_PLACEHOLDER: &str = "<the remote you push to>";

/// A git object id as lowercase hex, independent of the hash kind.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(String);

impl ObjectId {
    /// The wsx form of a gix object id: its lowercase hex.
    fn from_gix(id: &gix::oid) -> ObjectId {
        ObjectId(id.to_hex().to_string())
    }

    /// The id a git child printed as `hex`: `Some` only for 40 or 64 bytes of
    /// lowercase hex, the full SHA-1 and SHA-256 forms git prints, else
    /// `None`. Nothing is resolved: the bytes are the id.
    pub(crate) fn from_hex(hex: &[u8]) -> Option<ObjectId> {
        let full_length = hex.len() == 40 || hex.len() == 64;
        let lower_hex = hex
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        (full_length && lower_hex).then(|| ObjectId(String::from_utf8_lossy(hex).into_owned()))
    }

    /// The id `hex` names, for a test that builds a model by hand; panics
    /// unless `hex` is a full-length lowercase hex id.
    #[cfg(test)]
    pub(crate) fn for_test(hex: &str) -> ObjectId {
        ObjectId::from_hex(hex.as_bytes())
            .unwrap_or_else(|| panic!("{hex:?} is not a full lowercase hex object id"))
    }

    /// The gix form of this id in a repository whose objects are hashed
    /// with `kind`: hex decoding only, never revspec parsing, so no ref is
    /// read and no prefix or describe output is expanded. Anything but a
    /// full-length hex id is refused, naming the id. An id of another hash
    /// kind is refused here too, as git refuses it, because gix-odb would
    /// `debug_assert` on it (and, in a release build, read it as missing).
    fn to_gix(&self, kind: gix::hash::Kind) -> Result<gix::ObjectId, Error> {
        let failed = |message: String| Error::Gix {
            what: format!("read object id {self}"),
            message,
        };
        let id =
            gix::ObjectId::from_hex(self.0.as_bytes()).map_err(|err| failed(err.to_string()))?;
        if id.kind() == kind {
            Ok(id)
        } else {
            Err(failed(format!("a {} id in a {kind} repository", id.kind())))
        }
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What wsx refused to read a repository's history for, when grafts or a
/// shallow file would make git's answer wrong.
/// The advice `Error::SymbolicRef` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolicFix {
    /// Delete the ref: the record or the local integration branch, which
    /// sync recreates or does without.
    Delete,
    /// Replace the workspace branch with a regular branch at the commit its
    /// target peels to: `git update-ref --no-deref <name> '<target>^{commit}'`,
    /// so a target that is an annotated tag still gives a branch a commit.
    Keep,
    /// The workspace branch's target holds no commit (it is dangling, or
    /// names an object that does not peel to one): point the branch at a
    /// commit the user chooses, never delete it.
    Repoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryUse {
    /// Checking the range a push would carry (the pre-push guard).
    Push,
    /// Judging whether the integration branch was rewritten (sync).
    Sync,
}

/// Why the git layer could not answer.
#[derive(Debug)]
#[cfg_attr(test, derive(strum::EnumCount))]
pub enum Error {
    /// No repository was found from `start`; `reason` is gix's explanation.
    NotARepo { start: PathBuf, reason: String },
    /// The repository at `path` is owned by another user and no global or
    /// system `safe.directory` trusts it; git refuses it too.
    ForeignOwner { path: PathBuf },
    /// The repository at `path` stores its refs in the `format` backend
    /// (`extensions.refStorage`), which this version of wsx cannot read.
    Reftable { path: PathBuf, format: String },
    /// The `git` binary reports version `found`, older than `required`
    /// (major, minor).
    GitTooOld { found: String, required: (u32, u32) },
    /// A `git` child exited unsuccessfully. `argv` excludes the program name;
    /// `status` is `None` when a signal killed the child.
    GitFailed {
        argv: Vec<OsString>,
        status: Option<i32>,
        stderr: Vec<u8>,
    },
    /// A `git` child ran past `after`, wsx's limit for one child, and was
    /// killed; `argv` excludes the program name.
    GitTimedOut {
        argv: Vec<OsString>,
        after: Duration,
    },
    /// Opening the repository from `start` ran past `after`, wsx's limit, and
    /// was abandoned: a file read while opening it (its config or
    /// `packed-refs`, say) blocked, as a fifo there does.
    OpenTimedOut { start: PathBuf, after: Duration },
    /// A `git` child exited 0 but printed nothing usable where wsx needs
    /// output; `expected` names what it should have printed.
    GitEmptyOutput {
        argv: Vec<OsString>,
        expected: &'static str,
    },
    /// A `git` child exited 0 but printed output wsx cannot parse; `problem`
    /// says what is wrong with it. wsx fails rather than read fewer records.
    GitBadOutput {
        argv: Vec<OsString>,
        problem: String,
    },
    /// The repository-path variable `name` holds the relative path `value`
    /// while wsx runs in `cwd`, below the worktree root `worktree`. gix
    /// resolves such a value against `cwd`, and git against the worktree
    /// root (or takes `cwd` as the worktree of a relative `GIT_DIR`), so
    /// wsx's reads and its git children would use different files.
    RelativeRepoEnv {
        name: &'static str,
        value: PathBuf,
        cwd: PathBuf,
        worktree: PathBuf,
    },
    /// The object-store variable `name` (`GIT_OBJECT_DIRECTORY`,
    /// `GIT_ALTERNATE_OBJECT_DIRECTORIES` or `GIT_COMMON_DIR`) is set to
    /// `value`. gix ignores it and git honours it, so wsx's reads and its git
    /// children would use different object stores.
    ObjectStoreEnv { name: &'static str, value: PathBuf },
    /// gix applies the ref namespace `namespace` (`refs/namespaces/<ns>/`),
    /// set by `GIT_NAMESPACE` or `gitoxide.core.refsNamespace`, which git's
    /// own reads ignore. wsx lists refs through git, but gix would apply the
    /// namespace to its object reads by id and to the replacement map it
    /// builds when it opens the repository, reading replace refs from inside
    /// the namespace while git reads them outside it.
    RefsNamespace { namespace: Vec<u8> },
    /// `GIT_DIR` is `git_dir` without `GIT_WORK_TREE`, and `reason` names
    /// what keeps wsx from deciding the worktree as git does (a setting in
    /// `config.worktree`, or a `core.bare` or `GIT_IMPLICIT_WORK_TREE` that
    /// is not a boolean), so wsx and git could see different worktrees.
    ImplicitWorkTree { git_dir: PathBuf, reason: String },
    /// The linked worktree `worktree`, registered in `git_dir`, no longer
    /// exists: `git worktree list` shows it as prunable, or as `locked` when
    /// it is locked, which `git worktree prune` leaves alone.
    StaleWorktree {
        worktree: PathBuf,
        git_dir: PathBuf,
        locked: bool,
    },
    /// The branch `branch`, which sync merges into, is checked out in every
    /// worktree of `worktrees` (git allows it only by force), so a merge in
    /// one would move it under the others.
    CheckedOutTwice {
        branch: Vec<u8>,
        worktrees: Vec<PathBuf>,
    },
    /// A ref sync moves or records is a symbolic ref, so moving it would
    /// move the ref it points at; `fix` is the advice printed for it.
    SymbolicRef {
        name: Vec<u8>,
        target: Vec<u8>,
        fix: SymbolicFix,
    },
    /// A ref in wsx's record namespace lies inside or around the record's
    /// name, so git cannot create the record beside it.
    RecordBlocked { record: Vec<u8>, blocker: Vec<u8> },
    /// A merge sync stopped in `worktree` may still be in progress there:
    /// with `aborted`, `git merge --abort` ran but did not prove the state
    /// before the merge, `problem` naming what was found; without it, wsx
    /// did not run the abort, `problem` saying why.
    MergeNotAborted {
        worktree: PathBuf,
        aborted: bool,
        problem: String,
    },
    /// sync's merge failed in another worktree `worktree` and sync could not
    /// prove a merge there its own (git refused to start it beside a merge
    /// in progress, refused it for untracked files, or found another
    /// operation), so wsx changed nothing there, but it could not read that
    /// worktree's state afterwards: `problem` says why.
    WorktreeStateUnreadable { worktree: PathBuf, problem: String },
    /// `git merge` in `worktree` exited 0 but the workspace branch does not
    /// hold wsx's merge, so the record was not written; `problem` names
    /// what was found.
    MergeUnverified { worktree: PathBuf, problem: String },
    /// `wsx rm` re-read git's worktree list under its ref transaction and
    /// found `worktree` no longer holding `branch` (a full ref): it was
    /// switched to another branch while wsx ran, so wsx removed nothing.
    WorktreeChanged { worktree: PathBuf, branch: Vec<u8> },
    /// Sync left the workspace branch holding `tip`, merged as
    /// `merge_commit` or already there (`None`), but writing the sync record
    /// `record` failed with `problem`; `fast_forwarded` names the local
    /// integration branch this run fast-forwarded to `tip` (`None` when it
    /// did not move it); the next sync records it. The two optional fields
    /// are boxed to keep `Error` within clippy's `result_large_err` limit.
    RecordNotWritten {
        record: Vec<u8>,
        tip: ObjectId,
        merge_commit: Option<Box<ObjectId>>,
        fast_forwarded: Option<Box<[u8]>>,
        problem: String,
    },
    /// The sync merge in `worktree` ran past `after`, wsx's limit, and was
    /// stopped. A merge killed in a pre-merge-commit or commit-msg hook
    /// leaves a staged half-merge with no `MERGE_HEAD`, which `git merge
    /// --abort` cannot undo (research Pitfall 1); and git commits before its
    /// post-merge hook runs, so a merge killed there is already committed.
    /// `unmoved`: a re-read after the kill found the workspace branch exactly
    /// at the commit the merge started from, so `git reset --merge` undoes
    /// it; otherwise wsx names no reset.
    MergeTimedOut {
        worktree: PathBuf,
        after: Duration,
        unmoved: bool,
    },
    /// An operating-system call failed; `what` names the call and its subject.
    Io {
        what: String,
        source: std::io::Error,
    },
    /// A gix operation failed; `what` names the operation, `message` is gix's.
    Gix { what: String, message: String },
    /// `git cat-file --batch` answered `missing` for `request`: the object
    /// is not in this repository, or does not peel to the type asked for.
    ObjectMissing { request: Vec<u8> },
    /// The ref lines git handed the pre-push hook on stdin do not parse:
    /// `line` is the 1-based number of the first that does not, `problem`
    /// says why.
    PushInputInvalid { line: usize, problem: String },
    /// The push sets `remote_ref` to `id`, which does not peel to a commit
    /// (a tree, a blob, or a tag of one); `reason` is the peel error's
    /// message. wsx cannot tell what such a push would carry, so it refuses
    /// it (D-10).
    PushedNotACommit {
        remote_ref: Vec<u8>,
        id: ObjectId,
        reason: String,
    },
    /// The remote's `remote_ref` is at `id`, which this repository does not
    /// have (a commit pushed from elsewhere and never fetched, say), so wsx
    /// cannot read the commits the push would add. `remote` is the remote
    /// git named, or `None` for a push to a URL, which the fix never prints
    /// (D-09, D-11).
    RemoteObjectMissing {
        remote_ref: Vec<u8>,
        id: ObjectId,
        remote: Option<Vec<u8>>,
    },
    /// A read failed in a partial clone for a tree the clone does not hold:
    /// the trees the check compares (`Repo::lacks_object_in_partial_clone`),
    /// or the workspace tip's own, which the manifest is read from
    /// (`Repo::lacks_tree_in_partial_clone`): a treeless clone after a fetch,
    /// say (D-39, issue #142). `full_ref` is the ref whose trees the printed
    /// command fetches, the integration ref or the workspace branch's, and
    /// `detail` what the read said. wsx fetches nothing itself (D-29).
    PartialCloneTreesMissing { full_ref: Vec<u8>, detail: String },
    /// The repository has a graft file at `path` (`info/grafts` in the common
    /// dir, or the file `GIT_GRAFT_FILE` names): it rewrites parent links,
    /// so git would leave commits out of a push's range while the real
    /// commits still reach the remote. The guard refuses a push with a checked
    /// ref from such a repository (D-06 as amended), and sync refuses to run
    /// in one (D-14); `during` says which.
    GraftsPresent { path: PathBuf, during: HistoryUse },
    /// The repository is shallow: git stops a push's range at the shallow
    /// boundary, so commits below it would go unchecked while the pushed ref
    /// still carries them. The guard refuses a push with a checked ref from
    /// such a repository (D-06 as amended), and sync refuses to run in one
    /// (D-14); `during` says which.
    ShallowRepository { during: HistoryUse },
    /// Something is stored where git keeps replace refs: `path` is the
    /// common dir's `refs/replace` directory or a linked worktree's own
    /// `refs/replace` directory, either holding an entry, or, when `packed`,
    /// the common dir's `packed-refs` file, which holds the text
    /// `refs/replace/`. wsx reads no object while it is there.
    ReplaceRefsPresent { path: PathBuf, packed: bool },
    /// The replace base setting `name`, the variable `GIT_REPLACE_REF_BASE`
    /// or the key `gitoxide.objects.replaceRefBase`, is `value`, not git's
    /// default `refs/replace/`. wsx reads no object while it is set so.
    ReplaceBaseSet { name: &'static str, value: Vec<u8> },
    /// Reading `path`, where git keeps replace refs, failed with `source`,
    /// so wsx cannot tell whether replace refs exist and reads no object.
    ReplaceRefsUnreadable {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl Error {
    /// Whether this is one of the refusals of the replace refs:
    /// `ReplaceRefsPresent`, `ReplaceBaseSet` or `ReplaceRefsUnreadable`.
    /// Every caller that treats those apart from other failures reads this
    /// one list.
    pub fn is_replacement_refusal(&self) -> bool {
        matches!(
            self,
            Error::ReplaceRefsPresent { .. }
                | Error::ReplaceBaseSet { .. }
                | Error::ReplaceRefsUnreadable { .. }
        )
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Text wsx relays is made safe here, where it enters the message, so an
        // indented line is always a command wsx wrote (#143). The alternate form
        // is the text as it came, for the `message` of a JSON object.
        let raw = f.alternate();
        let text = |text: &str| {
            if raw { text.to_owned() } else { relayed(text) }
        };
        let place = |path: &Path| {
            if raw {
                path.display().to_string()
            } else {
                shown(path.as_os_str().as_bytes())
            }
        };
        let command = |argv: &[OsString]| text(&render_argv(argv));
        match self {
            Error::NotARepo { start, reason } => {
                write!(
                    f,
                    "not a git repository: {} ({})",
                    place(start),
                    text(reason)
                )
            }
            // The fix line is git's own: a global `safe.directory` is the one
            // both git and gix honour (gix ignores `-c safe.directory`).
            Error::ForeignOwner { path } => {
                writeln!(
                    f,
                    "refusing {}: it is owned by another user, and git refuses such a repository too",
                    place(path)
                )?;
                match shell_path(path.as_os_str().as_bytes()) {
                    Some(word) => write!(
                        f,
                        "To trust it, run:\n\tgit config --global --add safe.directory {word}"
                    ),
                    None => write!(
                        f,
                        "To trust it, add the repository's path to safe.directory in your global git config."
                    ),
                }
            }
            Error::Reftable { path, format } => write!(
                f,
                "refusing {}: its refs use the '{format}' storage format (extensions.refStorage); \
                 this version of wsx reads only the files backend and cannot read {format} repositories",
                place(path),
                format = place(Path::new(format))
            ),
            Error::GitTooOld {
                found,
                required: (major, minor),
            } => write!(
                f,
                "git {} is too old: wsx needs git {major}.{minor} or newer",
                text(found)
            ),
            Error::GitFailed {
                argv,
                status,
                stderr,
            } => {
                let command = command(argv);
                match status {
                    Some(code) => write!(f, "git {command} exited {code}")?,
                    None => write!(f, "git {command} was killed by a signal")?,
                }
                let stderr = String::from_utf8_lossy(stderr);
                let stderr = stderr.trim_end();
                if stderr.is_empty() {
                    Ok(())
                } else {
                    write!(f, ": {}", text(stderr))
                }
            }
            Error::GitTimedOut { argv, after } => write!(
                f,
                "git {} ran past wsx's limit of {after:?} for one git child and was stopped",
                command(argv)
            ),
            Error::OpenTimedOut { start, after } => write!(
                f,
                "opening the repository from {} ran past wsx's limit of {after:?} and was stopped: \
                 a file read while opening it, such as its config or packed-refs, did not answer \
                 (a fifo there blocks git too)",
                place(start)
            ),
            Error::GitEmptyOutput { argv, expected } => write!(
                f,
                "git {} exited 0 but printed no {expected}",
                command(argv)
            ),
            Error::GitBadOutput { argv, problem } => write!(
                f,
                "git {} printed output wsx cannot read: {}",
                command(argv),
                text(problem)
            ),
            Error::RelativeRepoEnv {
                name,
                value,
                cwd,
                worktree,
            } => write!(
                f,
                "refusing {name}={value}: a relative path is ambiguous in {cwd}, below the worktree root {worktree}; \
                 make it absolute or run wsx from {worktree}",
                value = place(value),
                cwd = place(cwd),
                worktree = place(worktree)
            ),
            Error::ObjectStoreEnv { name, value } => write!(
                f,
                "refusing {name}={value}: this version of wsx reads objects through gix, which ignores {name}, \
                 so it would not read the objects git reads; run wsx without {name}",
                value = place(value)
            ),
            // The command line holds no byte field, so it is safe to paste.
            Error::RefsNamespace { namespace } => write!(
                f,
                "refusing the ref namespace {namespace}: wsx reads refs through gix, which reads every ref \
                 inside the namespace that GIT_NAMESPACE or gitoxide.core.refsNamespace sets, replace refs \
                 included, while git's own reads of this repository, such as git show-ref, read them \
                 outside it, so wsx would not read the refs git reads.\n\
                 Run wsx without GIT_NAMESPACE, and remove gitoxide.core.refsNamespace from the config \
                 file that sets it; this shows where it is set:\n\
                 \tgit config --show-origin --get-all gitoxide.core.refsNamespace",
                namespace = String::from_utf8_lossy(&c_quote(namespace))
            ),
            Error::ImplicitWorkTree { git_dir, reason } => write!(
                f,
                "refusing GIT_DIR={} without GIT_WORK_TREE: {}; \
                 set GIT_WORK_TREE to the worktree git should use",
                place(git_dir),
                text(reason)
            ),
            Error::StaleWorktree {
                worktree,
                git_dir,
                locked: false,
            } => write!(
                f,
                "worktree {} is missing, but {} still registers it (git lists it as prunable)\n\
                 If it is gone for good, run:\n\
                 \tgit worktree prune",
                place(worktree),
                place(git_dir)
            ),
            Error::StaleWorktree {
                worktree,
                git_dir,
                locked: true,
            } => write!(
                f,
                "worktree {} is missing, but {} still registers it, locked, so git worktree prune \
                 keeps it\n\
                 If it is gone for good, unlock it with git worktree unlock and its path, then \
                 run:\n\
                 \tgit worktree prune",
                place(worktree),
                place(git_dir)
            ),
            Error::CheckedOutTwice { branch, worktrees } => write!(
                f,
                "refusing to sync: {} is checked out in {} worktrees ({}), and a merge in one \
                 would move the branch under the others; switch all but one of them to another \
                 branch",
                shown(branch),
                worktrees.len(),
                worktrees
                    .iter()
                    .map(|path| place(path))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Error::SymbolicRef { name, target, fix } => {
                writeln!(
                    f,
                    "refusing to sync: {} is a symbolic ref to {}, so moving it would move {}; \
                     wsx sync moves and records only refs that hold a commit id.",
                    shown(name),
                    shown(target),
                    shown(target)
                )?;
                let (advice, command) = match fix {
                    SymbolicFix::Delete => (
                        "Remove it",
                        shell_word(name).map(|word| format!("git update-ref --no-deref -d {word}")),
                    ),
                    SymbolicFix::Keep => (
                        "Make it a regular branch at the commit it points at",
                        shell_word(name)
                            .zip(shell_word(&[target.as_slice(), b"^{commit}"].concat()))
                            .map(|(word, at)| format!("git update-ref --no-deref {word} {at}")),
                    ),
                    SymbolicFix::Repoint => (
                        "It points at no commit; point it at a commit you choose",
                        shell_word(name)
                            .map(|word| format!("git update-ref --no-deref {word} <commit>")),
                    ),
                };
                match command {
                    Some(command) => {
                        write!(f, "{advice}, then run wsx sync again:\n\t{command}")
                    }
                    None => write!(f, "{advice} by hand, then run wsx sync again."),
                }
            }
            Error::RecordBlocked { record, blocker } => {
                writeln!(
                    f,
                    "refusing to sync: git cannot create {}, wsx sync's record for this workspace \
                     branch, because {} exists and one of the two names lies inside the other; {} \
                     records a branch that cannot exist beside this one, so it is left from a \
                     deleted branch.",
                    shown(record),
                    shown(blocker),
                    shown(blocker)
                )?;
                match shell_word(blocker) {
                    Some(word) => write!(
                        f,
                        "Delete it, then run wsx sync again:\n\tgit update-ref --no-deref -d {word}"
                    ),
                    None => write!(f, "Delete it by hand, then run wsx sync again."),
                }
            }
            Error::MergeNotAborted {
                worktree,
                aborted,
                problem,
            } => {
                let problem = text(problem);
                let bytes = worktree.as_os_str().as_bytes();
                if *aborted {
                    write!(
                        f,
                        "wsx ran git merge --abort in {}, but {problem}, so that worktree may \
                         still be mid-merge; check it",
                        shown(bytes)
                    )?;
                } else {
                    write!(
                        f,
                        "wsx did not run git merge --abort in {}, because {problem}, so that \
                         worktree may still be mid-merge; check it",
                        shown(bytes)
                    )?;
                }
                match shell_path(bytes) {
                    Some(word) => write!(f, ":\n\tgit -C {word} status"),
                    None => write!(f, " with git status in that worktree."),
                }
            }
            Error::WorktreeStateUnreadable { worktree, problem } => {
                let problem = text(problem);
                let bytes = worktree.as_os_str().as_bytes();
                write!(
                    f,
                    "wsx could not read the state of the worktree {}: {problem}; sync could not \
                     prove a merge there its own, so wsx changed nothing in that worktree; check \
                     it",
                    shown(bytes)
                )?;
                match shell_path(bytes) {
                    Some(word) => write!(f, ":\n\tgit -C {word} status"),
                    None => write!(f, " with git status in that worktree."),
                }
            }
            Error::MergeUnverified { worktree, problem } => {
                let problem = text(problem);
                let bytes = worktree.as_os_str().as_bytes();
                write!(
                    f,
                    "wsx ran git merge in {}, but {problem}, so wsx wrote no sync record and \
                     undid nothing; check that worktree's branch and its last commits",
                    shown(bytes)
                )?;
                match shell_path(bytes) {
                    Some(word) => write!(f, ":\n\tgit -C {word} log --oneline --graph -3"),
                    None => write!(f, "; check them with git log in that worktree."),
                }
            }
            Error::WorktreeChanged { worktree, branch } => write!(
                f,
                "the worktree {} no longer has {} checked out: it changed while wsx ran, so wsx \
                 removed nothing; run wsx rm again",
                shown(worktree.as_os_str().as_bytes()),
                shown(branch)
            ),
            Error::RecordNotWritten {
                record,
                tip,
                merge_commit,
                fast_forwarded,
                problem,
            } => {
                let (record, problem) = (shown(record), text(problem));
                match merge_commit {
                    Some(commit) => write!(
                        f,
                        "wsx merged {tip} as {commit}, but could not write the sync record \
                         {record}: {problem}. The merge stands; run wsx sync again to record it."
                    )?,
                    None => write!(
                        f,
                        "the workspace branch already holds {tip}, but wsx could not write the \
                         sync record {record}: {problem}. Nothing was merged; run wsx sync again \
                         to record it."
                    )?,
                }
                match fast_forwarded {
                    Some(branch) => {
                        write!(f, " wsx also fast-forwarded {} to {tip}.", shown(branch))
                    }
                    None => Ok(()),
                }
            }
            Error::MergeTimedOut {
                worktree,
                after,
                unmoved,
            } => {
                let bytes = worktree.as_os_str().as_bytes();
                let head = format!(
                    "git merge in {} ran past wsx's limit of {after:?} and was stopped",
                    shown(bytes)
                );
                let word = shell_path(bytes);
                if *unmoved {
                    write!(
                        f,
                        "{head}; that worktree may hold a half-made merge with no MERGE_HEAD, \
                         which git merge --abort cannot undo. Check it, and to undo the merge run"
                    )?;
                    match word {
                        Some(word) => write!(f, ":\n\tgit -C {word} reset --merge"),
                        None => write!(f, " git reset --merge in that worktree."),
                    }
                } else {
                    write!(
                        f,
                        "{head}, and wsx could not confirm that the workspace branch still holds \
                         the commit the merge started from, so the merge may have been committed \
                         before a hook that runs after the commit was stopped. wsx wrote no sync \
                         record and undid nothing. Check that worktree's branch and its last \
                         commits, then run wsx sync again to record the merge"
                    )?;
                    match word {
                        Some(word) => write!(f, ":\n\tgit -C {word} log --oneline --graph -3"),
                        None => write!(f, "; check them with git log in that worktree."),
                    }
                }
            }
            Error::Io { what, source } => {
                write!(f, "{}: {}", text(what), text(&source.to_string()))
            }
            Error::Gix { what, message } => write!(f, "{}: {}", text(what), text(message)),
            Error::ObjectMissing { request } => write!(
                f,
                "git cat-file --batch has no object for {}: it is not in this repository, \
                 or does not peel to the type asked for, and wsx does not fetch it",
                shown(request)
            ),
            Error::PushInputInvalid { line, problem } => write!(
                f,
                "the refs git gave the pre-push hook cannot be read: line {line}: {}, \
                 so wsx cannot tell what the push would update",
                text(problem)
            ),
            Error::PushedNotACommit {
                remote_ref,
                id,
                reason,
            } => write!(
                f,
                "the push sets {} to {id}, which does not peel to a commit ({}), so wsx \
                 cannot check what it would carry; push a commit or a tag of one",
                shown(remote_ref),
                text(reason)
            ),
            Error::GraftsPresent {
                path,
                during: HistoryUse::Push,
            } => write!(
                f,
                "refusing to check a push from a repository with grafts: {} rewrites parent \
                 links, so git would leave commits out of the range wsx checks while the real \
                 commits still reach the remote.\n\
                 Remove the grafts (delete the file, or unset GIT_GRAFT_FILE), or turn them into \
                 real history, then push again",
                place(path)
            ),
            Error::GraftsPresent {
                path,
                during: HistoryUse::Sync,
            } => write!(
                f,
                "refusing to sync a repository with grafts: {} rewrites parent links, so git \
                 could judge a rewritten integration branch to descend from the commit wsx sync \
                 last merged.\n\
                 Remove the grafts (delete the file, or unset GIT_GRAFT_FILE), or turn them into \
                 real history, then run wsx sync again",
                place(path)
            ),
            Error::ShallowRepository {
                during: HistoryUse::Sync,
            } => f.write_str(
                "refusing to sync a shallow repository: history below the shallow boundary is \
                 missing, so an ordinary advance of the integration branch could look like a \
                 rewrite.\n\
                 Fetch the full history, then run wsx sync again:\n\
                 \tgit fetch --unshallow",
            ),
            Error::ShallowRepository {
                during: HistoryUse::Push,
            } => f.write_str(
                "refusing to check a push from a shallow repository: git stops the range at the \
                 shallow boundary, so commits below it would leave unchecked while the pushed \
                 ref still carries them to the remote.\n\
                 Fetch the full history, then push again:\n\
                 \tgit fetch --unshallow",
            ),
            Error::PartialCloneTreesMissing { full_ref, detail } => {
                write!(
                    f,
                    "this repository is a partial clone that does not hold a tree wsx has to \
                     read ({}), and wsx fetches nothing itself.\n\
                     Fetch the trees of {} with git, then run this again",
                    text(detail),
                    shown(full_ref)
                )?;
                match shell_word(full_ref) {
                    Some(word) => {
                        write!(f, ":\n\tgit ls-tree --full-tree -r -t {word} >/dev/null")
                    }
                    None => write!(
                        f,
                        ": git ls-tree --full-tree -r -t reads them all, given that ref as its \
                         operand."
                    ),
                }
            }
            // The remote is a command word, never the URL: a push to a URL has
            // no remote name, and its URL can carry credentials.
            Error::RemoteObjectMissing {
                remote_ref,
                id,
                remote,
            } => write!(
                f,
                "the remote's {} is at {id}, which this repository does not have, so wsx cannot \
                 read the commits this push would add.\n\
                 Fetch it, then push again:\n\
                 \tgit fetch {}",
                shown(remote_ref),
                remote
                    .as_deref()
                    .and_then(shell_word)
                    .unwrap_or_else(|| ShellWord::placeholder(REMOTE_PLACEHOLDER))
            ),
            Error::ReplaceRefsPresent { path, packed } => {
                if *packed {
                    write!(
                        f,
                        "refusing the replace refs: {} holds the text refs/replace/, git's \
                         replace base, and while it does, wsx reads no object, whether or not \
                         git would apply a replace ref there.",
                        place(path)
                    )?;
                } else {
                    write!(
                        f,
                        "refusing the replace refs: {} is not empty, and while anything is under \
                         git's replace base refs/replace/, wsx reads no object, whether or not \
                         git would apply it.",
                        place(path)
                    )?;
                }
                f.write_str(
                    "\nTo go on, remove them: git replace -l lists them, git replace -d <object> \
                     removes one, and anything else under refs/replace/ or naming it in \
                     packed-refs goes by hand. To keep the history they give instead, rewrite it \
                     with git filter-repo, which makes replacements permanent, and then remove \
                     any that remain.",
                )
            }
            Error::ReplaceBaseSet { name, value } => {
                write!(
                    f,
                    "refusing {name}={}: wsx looks for replace refs only under git's default \
                     base refs/replace/, so it refuses another base rather than compare how git \
                     and wsx's reader each read replace refs under it.",
                    shown(value)
                )?;
                if *name == refs::REPLACE_BASE_VAR {
                    write!(f, "\nRun wsx with {name} unset.")
                } else {
                    write!(
                        f,
                        "\nRemove {name} from the config file that sets it; this shows where it \
                         is set:\n\
                         \tgit config --show-origin --get-all {name}"
                    )
                }
            }
            Error::ReplaceRefsUnreadable { path, source } => write!(
                f,
                "refusing the replace refs: wsx failed to read {}, so it cannot tell whether \
                 replace refs exist, and reads no object: {}",
                place(path),
                text(&source.to_string())
            ),
        }
    }
}

/// `bytes` for prose in a message: git's C-style quoting, then lossy UTF-8,
/// so a control byte in a ref name never reaches the terminal raw.
fn shown(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

impl std::error::Error for Error {}

/// `argv` as one line for a message: each argument lossily, single spaces.
fn render_argv(argv: &[OsString]) -> String {
    argv.iter()
        .map(|arg| arg.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::{Error, HistoryUse, SymbolicFix};

    fn argv(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn symbolic_ref_names_the_target_and_the_fix() {
        let plain = Error::SymbolicRef {
            name: b"refs/wsx/synced/workspace/dev".to_vec(),
            target: b"refs/heads/develop".to_vec(),
            fix: SymbolicFix::Delete,
        };
        assert_eq!(
            plain.to_string(),
            "refusing to sync: refs/wsx/synced/workspace/dev is a symbolic ref to \
             refs/heads/develop, so moving it would move refs/heads/develop; wsx sync moves and \
             records only refs that hold a commit id.\n\
             Remove it, then run wsx sync again:\n\
             \tgit update-ref --no-deref -d refs/wsx/synced/workspace/dev"
        );
        let unquotable = Error::SymbolicRef {
            name: b"refs/heads/d\xffv".to_vec(),
            target: b"refs/heads/keep".to_vec(),
            fix: SymbolicFix::Delete,
        };
        assert_eq!(
            unquotable.to_string(),
            "refusing to sync: \"refs/heads/d\\377v\" is a symbolic ref to refs/heads/keep, so \
             moving it would move refs/heads/keep; wsx sync moves and records only refs that hold \
             a commit id.\n\
             Remove it by hand, then run wsx sync again."
        );
        let kept = Error::SymbolicRef {
            name: b"refs/heads/workspace/dev".to_vec(),
            target: b"refs/heads/other".to_vec(),
            fix: SymbolicFix::Keep,
        };
        assert!(
            kept.to_string().ends_with(
                "\nMake it a regular branch at the commit it points at, then run wsx sync \
                 again:\n\tgit update-ref --no-deref refs/heads/workspace/dev \
                 'refs/heads/other^{commit}'"
            ),
            "{kept}"
        );
        let repointed = Error::SymbolicRef {
            name: b"refs/heads/workspace/dev".to_vec(),
            target: b"refs/heads/missing".to_vec(),
            fix: SymbolicFix::Repoint,
        };
        assert!(
            repointed.to_string().ends_with(
                "\nIt points at no commit; point it at a commit you choose, then run wsx sync \
                 again:\n\tgit update-ref --no-deref refs/heads/workspace/dev <commit>"
            ),
            "{repointed}"
        );
    }

    #[test]
    fn record_blocked_names_the_blocker_and_the_fix() {
        let plain = Error::RecordBlocked {
            record: b"refs/wsx/synced/workspace/dev".to_vec(),
            blocker: b"refs/wsx/synced/workspace".to_vec(),
        };
        assert_eq!(
            plain.to_string(),
            "refusing to sync: git cannot create refs/wsx/synced/workspace/dev, wsx sync's record \
             for this workspace branch, because refs/wsx/synced/workspace exists and one of the \
             two names lies inside the other; refs/wsx/synced/workspace records a branch that \
             cannot exist beside this one, so it is left from a deleted branch.\n\
             Delete it, then run wsx sync again:\n\
             \tgit update-ref --no-deref -d refs/wsx/synced/workspace"
        );
        let unquotable = Error::RecordBlocked {
            record: b"refs/wsx/synced/workspace/dev".to_vec(),
            blocker: b"refs/wsx/synced/workspace/dev/\xff".to_vec(),
        };
        assert_eq!(
            unquotable.to_string(),
            "refusing to sync: git cannot create refs/wsx/synced/workspace/dev, wsx sync's record \
             for this workspace branch, because \"refs/wsx/synced/workspace/dev/\\377\" exists \
             and one of the two names lies inside the other; \
             \"refs/wsx/synced/workspace/dev/\\377\" records a branch that cannot exist beside \
             this one, so it is left from a deleted branch.\n\
             Delete it by hand, then run wsx sync again."
        );
    }

    /// A `MergeTimedOut` in `worktree` after 600 s, `unmoved` or not.
    fn timed_out(worktree: &[u8], unmoved: bool) -> String {
        Error::MergeTimedOut {
            worktree: PathBuf::from(std::ffi::OsStr::from_bytes(worktree)),
            after: Duration::from_secs(600),
            unmoved,
        }
        .to_string()
    }

    #[test]
    fn merge_timed_out_names_reset_merge() {
        assert_eq!(
            timed_out(b"/home/me/My Projects/ws", true),
            "git merge in /home/me/My Projects/ws ran past wsx's limit of 600s and was stopped; \
             that worktree may hold a half-made merge with no MERGE_HEAD, which git merge --abort \
             cannot undo. Check it, and to undo the merge run:\n\
             \tgit -C '/home/me/My Projects/ws' reset --merge"
        );
        assert_eq!(
            timed_out(b"/home/me/w\xffs", true),
            "git merge in \"/home/me/w\\377s\" ran past wsx's limit of 600s and was stopped; \
             that worktree may hold a half-made merge with no MERGE_HEAD, which git merge --abort \
             cannot undo. Check it, and to undo the merge run git reset --merge in that worktree."
        );
    }

    #[test]
    fn merge_timed_out_after_a_move_names_git_log() {
        let rendered = timed_out(b"/home/me/My Projects/ws", false);
        assert_eq!(
            rendered,
            "git merge in /home/me/My Projects/ws ran past wsx's limit of 600s and was stopped, \
             and wsx could not confirm that the workspace branch still holds the commit the merge \
             started from, so the merge may have been committed before a hook that runs after \
             the commit was stopped. wsx wrote no sync record and undid nothing. Check that \
             worktree's branch and its last commits, then run wsx sync again to record the \
             merge:\n\
             \tgit -C '/home/me/My Projects/ws' log --oneline --graph -3"
        );
        let unquotable = timed_out(b"/home/me/w\xffs", false);
        assert_eq!(
            unquotable,
            "git merge in \"/home/me/w\\377s\" ran past wsx's limit of 600s and was stopped, \
             and wsx could not confirm that the workspace branch still holds the commit the merge \
             started from, so the merge may have been committed before a hook that runs after \
             the commit was stopped. wsx wrote no sync record and undid nothing. Check that \
             worktree's branch and its last commits, then run wsx sync again to record the \
             merge; check them with git log in that worktree."
        );
        assert!(!rendered.contains("reset"), "{rendered}");
        assert!(!unquotable.contains("reset"), "{unquotable}");
    }

    #[test]
    fn merge_unverified_names_git_log() {
        let spaced = Error::MergeUnverified {
            worktree: PathBuf::from("/home/me/My Projects/ws"),
            problem: "refs/heads/workspace/dev no longer exists".to_owned(),
        };
        assert_eq!(
            spaced.to_string(),
            "wsx ran git merge in /home/me/My Projects/ws, but refs/heads/workspace/dev no \
             longer exists, so wsx wrote no sync record and undid nothing; check that worktree's \
             branch and its last commits:\n\
             \tgit -C '/home/me/My Projects/ws' log --oneline --graph -3"
        );
        let unquotable = Error::MergeUnverified {
            worktree: PathBuf::from(std::ffi::OsStr::from_bytes(b"/home/me/w\xffs")),
            problem: "refs/heads/w is still at 1cba77ad309ce1479759a61e4927bea744ebfd62".to_owned(),
        };
        assert_eq!(
            unquotable.to_string(),
            "wsx ran git merge in \"/home/me/w\\377s\", but refs/heads/w is still at \
             1cba77ad309ce1479759a61e4927bea744ebfd62, so wsx wrote no sync record and undid \
             nothing; check that worktree's branch and its last commits; check them with git log \
             in that worktree."
        );
    }

    #[test]
    fn record_not_written_after_a_merge_says_the_merge_stands() {
        let err = Error::RecordNotWritten {
            record: b"refs/wsx/synced/workspace/dev".to_vec(),
            tip: super::ObjectId::for_test("1cba77ad309ce1479759a61e4927bea744ebfd62"),
            merge_commit: Some(Box::new(super::ObjectId::for_test(
                "e76d0c4f2d2a1b0d4f0e7a2c1b9d8e7f6a5b4c3d",
            ))),
            fast_forwarded: Some(Box::from(&b"develop"[..])),
            problem: "the hook refused it".to_owned(),
        };
        assert_eq!(
            err.to_string(),
            "wsx merged 1cba77ad309ce1479759a61e4927bea744ebfd62 as \
             e76d0c4f2d2a1b0d4f0e7a2c1b9d8e7f6a5b4c3d, but could not write the sync record \
             refs/wsx/synced/workspace/dev: the hook refused it. The merge stands; run wsx sync \
             again to record it. wsx also fast-forwarded develop to \
             1cba77ad309ce1479759a61e4927bea744ebfd62."
        );
    }

    #[test]
    fn record_not_written_when_up_to_date_says_nothing_was_merged() {
        let err = Error::RecordNotWritten {
            record: b"refs/wsx/synced/workspace/dev".to_vec(),
            tip: super::ObjectId::for_test("1cba77ad309ce1479759a61e4927bea744ebfd62"),
            merge_commit: None,
            fast_forwarded: None,
            problem: "the hook refused it".to_owned(),
        };
        assert_eq!(
            err.to_string(),
            "the workspace branch already holds 1cba77ad309ce1479759a61e4927bea744ebfd62, but wsx \
             could not write the sync record refs/wsx/synced/workspace/dev: the hook refused it. \
             Nothing was merged; run wsx sync again to record it."
        );
    }

    #[test]
    fn merge_not_aborted_names_git_status() {
        let spaced = Error::MergeNotAborted {
            worktree: PathBuf::from("/home/me/My Projects/ws"),
            aborted: true,
            problem: "unmerged paths remain".to_owned(),
        };
        assert_eq!(
            spaced.to_string(),
            "wsx ran git merge --abort in /home/me/My Projects/ws, but unmerged paths remain, so \
             that worktree may still be mid-merge; check it:\n\
             \tgit -C '/home/me/My Projects/ws' status"
        );
        let unquotable = Error::MergeNotAborted {
            worktree: PathBuf::from(std::ffi::OsStr::from_bytes(b"/home/me/w\xffs")),
            aborted: true,
            problem: "an operation is still in progress there".to_owned(),
        };
        assert_eq!(
            unquotable.to_string(),
            "wsx ran git merge --abort in \"/home/me/w\\377s\", but an operation is still in \
             progress there, so that worktree may still be mid-merge; check it with git status in \
             that worktree."
        );
        let not_run = Error::MergeNotAborted {
            worktree: PathBuf::from("/home/me/ws"),
            aborted: false,
            problem: "it could not read what the merge left: git rev-parse exited 128".to_owned(),
        };
        assert_eq!(
            not_run.to_string(),
            "wsx did not run git merge --abort in /home/me/ws, because it could not read what the \
             merge left: git rev-parse exited 128, so that worktree may still be mid-merge; check \
             it:\n\tgit -C /home/me/ws status"
        );
    }

    #[test]
    fn worktree_state_unreadable_names_git_status() {
        let spaced = Error::WorktreeStateUnreadable {
            worktree: PathBuf::from("/home/me/My Projects/ws"),
            problem: "git rev-parse exited 128".to_owned(),
        };
        assert_eq!(
            spaced.to_string(),
            "wsx could not read the state of the worktree /home/me/My Projects/ws: git rev-parse \
             exited 128; sync could not prove a merge there its own, so wsx changed nothing in \
             that worktree; check it:\n\
             \tgit -C '/home/me/My Projects/ws' status"
        );
        let unquotable = Error::WorktreeStateUnreadable {
            worktree: PathBuf::from(std::ffi::OsStr::from_bytes(b"/home/me/w\xffs")),
            problem: "git rev-parse exited 128".to_owned(),
        };
        assert_eq!(
            unquotable.to_string(),
            "wsx could not read the state of the worktree \"/home/me/w\\377s\": git rev-parse \
             exited 128; sync could not prove a merge there its own, so wsx changed nothing in \
             that worktree; check it with git status in that worktree."
        );
    }

    #[test]
    fn foreign_owner_without_a_shell_form_says_the_fix_in_prose() {
        let foreign = Error::ForeignOwner {
            path: PathBuf::from(std::ffi::OsStr::from_bytes(b"/home/me/r\xff")),
        };
        assert_eq!(
            foreign.to_string(),
            "refusing \"/home/me/r\\377\": it is owned by another user, and git refuses such a \
             repository too\n\
             To trust it, add the repository's path to safe.directory in your global git config."
        );
    }

    #[test]
    fn error_messages_name_their_cause() {
        let not_a_repo = Error::NotARepo {
            start: PathBuf::from("/s"),
            reason: "r".to_owned(),
        };
        assert_eq!(not_a_repo.to_string(), "not a git repository: /s (r)");

        let foreign = Error::ForeignOwner {
            path: PathBuf::from("/my repos/r"),
        };
        assert_eq!(
            foreign.to_string(),
            "refusing /my repos/r: it is owned by another user, and git refuses such a repository too\n\
             To trust it, run:\n\
             \tgit config --global --add safe.directory '/my repos/r'"
        );

        let reftable = Error::Reftable {
            path: PathBuf::from("/r"),
            format: "reftable".to_owned(),
        };
        assert_eq!(
            reftable.to_string(),
            "refusing /r: its refs use the 'reftable' storage format (extensions.refStorage); \
             this version of wsx reads only the files backend and cannot read reftable repositories"
        );

        let too_old = Error::GitTooOld {
            found: "2.54.0".to_owned(),
            required: (2, 55),
        };
        assert_eq!(
            too_old.to_string(),
            "git 2.54.0 is too old: wsx needs git 2.55 or newer"
        );

        let failed = Error::GitFailed {
            argv: argv(&["merge-base", "a", "b"]),
            status: Some(128),
            stderr: b"fatal: x\n".to_vec(),
        };
        assert_eq!(
            failed.to_string(),
            "git merge-base a b exited 128: fatal: x"
        );

        let failed_quietly = Error::GitFailed {
            argv: argv(&["merge-base", "a", "b"]),
            status: Some(1),
            stderr: Vec::new(),
        };
        assert_eq!(failed_quietly.to_string(), "git merge-base a b exited 1");

        let killed = Error::GitFailed {
            argv: argv(&["merge-base", "a", "b"]),
            status: None,
            stderr: b"y\n".to_vec(),
        };
        assert_eq!(
            killed.to_string(),
            "git merge-base a b was killed by a signal: y"
        );

        let timed_out = Error::GitTimedOut {
            argv: argv(&["config", "-z"]),
            after: Duration::from_secs(10),
        };
        assert_eq!(
            timed_out.to_string(),
            "git config -z ran past wsx's limit of 10s for one git child and was stopped"
        );

        let open_timed_out = Error::OpenTimedOut {
            start: PathBuf::from("/w"),
            after: Duration::from_secs(10),
        };
        assert_eq!(
            open_timed_out.to_string(),
            "opening the repository from /w ran past wsx's limit of 10s and was stopped: a file read \
             while opening it, such as its config or packed-refs, did not answer (a fifo there \
             blocks git too)"
        );

        let relative = Error::RelativeRepoEnv {
            name: "GIT_INDEX_FILE",
            value: PathBuf::from("i"),
            cwd: PathBuf::from("/w/s"),
            worktree: PathBuf::from("/w"),
        };
        assert_eq!(
            relative.to_string(),
            "refusing GIT_INDEX_FILE=i: a relative path is ambiguous in /w/s, below the worktree root /w; \
             make it absolute or run wsx from /w"
        );

        let object_store = Error::ObjectStoreEnv {
            name: "GIT_OBJECT_DIRECTORY",
            value: PathBuf::from("/q"),
        };
        assert_eq!(
            object_store.to_string(),
            "refusing GIT_OBJECT_DIRECTORY=/q: this version of wsx reads objects through gix, \
             which ignores GIT_OBJECT_DIRECTORY, so it would not read the objects git reads; \
             run wsx without GIT_OBJECT_DIRECTORY"
        );

        let implicit = Error::ImplicitWorkTree {
            git_dir: PathBuf::from("/w/.git"),
            reason: "r".to_owned(),
        };
        assert_eq!(
            implicit.to_string(),
            "refusing GIT_DIR=/w/.git without GIT_WORK_TREE: r; \
             set GIT_WORK_TREE to the worktree git should use"
        );

        let stale = Error::StaleWorktree {
            worktree: PathBuf::from("/w"),
            git_dir: PathBuf::from("/m/.git/worktrees/w"),
            locked: false,
        };
        assert_eq!(
            stale.to_string(),
            "worktree /w is missing, but /m/.git/worktrees/w still registers it (git lists it as prunable)\n\
             If it is gone for good, run:\n\
             \tgit worktree prune"
        );
        let locked = Error::StaleWorktree {
            worktree: PathBuf::from("/w"),
            git_dir: PathBuf::from("/m/.git"),
            locked: true,
        };
        assert_eq!(
            locked.to_string(),
            "worktree /w is missing, but /m/.git still registers it, locked, so git worktree \
             prune keeps it\n\
             If it is gone for good, unlock it with git worktree unlock and its path, then run:\n\
             \tgit worktree prune"
        );

        let io = Error::Io {
            what: "canonicalize /m".to_owned(),
            source: io::Error::new(io::ErrorKind::NotFound, "gone"),
        };
        assert_eq!(io.to_string(), "canonicalize /m: gone");

        let gix = Error::Gix {
            what: "resolve x".to_owned(),
            message: "m".to_owned(),
        };
        assert_eq!(gix.to_string(), "resolve x: m");
    }

    #[test]
    fn refs_namespace_message_names_it_and_the_fix() {
        let namespace = Error::RefsNamespace {
            namespace: b"refs/namespaces/foo/".to_vec(),
        };
        assert_eq!(
            namespace.to_string(),
            "refusing the ref namespace refs/namespaces/foo/: wsx reads refs through gix, which reads \
             every ref inside the namespace that GIT_NAMESPACE or gitoxide.core.refsNamespace sets, \
             replace refs included, while git's own reads of this repository, such as git show-ref, \
             read them outside it, so wsx would not read the refs git reads.\n\
             Run wsx without GIT_NAMESPACE, and remove gitoxide.core.refsNamespace from the config \
             file that sets it; this shows where it is set:\n\
             \tgit config --show-origin --get-all gitoxide.core.refsNamespace"
        );
    }

    #[test]
    fn checked_out_twice_names_the_worktrees_and_the_fix() {
        let twice = Error::CheckedOutTwice {
            branch: b"refs/heads/workspace/dev".to_vec(),
            worktrees: vec![PathBuf::from("/w"), PathBuf::from("/w2")],
        };
        assert_eq!(
            twice.to_string(),
            "refusing to sync: refs/heads/workspace/dev is checked out in 2 worktrees (/w, /w2), \
             and a merge in one would move the branch under the others; switch all but one of \
             them to another branch"
        );
    }

    #[test]
    fn object_missing_message_names_the_request() {
        let missing = Error::ObjectMissing {
            request: b"abc:.wsx.conf".to_vec(),
        };
        assert_eq!(
            missing.to_string(),
            "git cat-file --batch has no object for abc:.wsx.conf: it is not in this repository, \
             or does not peel to the type asked for, and wsx does not fetch it"
        );
    }

    #[test]
    fn remote_object_missing_names_the_fetch() {
        let missing = |remote: Option<&[u8]>| {
            Error::RemoteObjectMissing {
                remote_ref: b"refs/heads/feature/x".to_vec(),
                id: super::ObjectId::for_test(&"a".repeat(40)),
                remote: remote.map(<[u8]>::to_vec),
            }
            .to_string()
        };
        assert_eq!(
            missing(Some(b"origin")),
            format!(
                "the remote's refs/heads/feature/x is at {}, which this repository does not \
                 have, so wsx cannot read the commits this push would add.\n\
                 Fetch it, then push again:\n\
                 \tgit fetch origin",
                "a".repeat(40)
            )
        );
        assert!(
            missing(None).ends_with("\n\tgit fetch <the remote you push to>"),
            "{}",
            missing(None)
        );
        assert!(
            missing(Some(b"it's")).ends_with("\n\tgit fetch 'it'\\''s'"),
            "{}",
            missing(Some(b"it's"))
        );
        assert!(
            missing(Some(b"")).ends_with("\n\tgit fetch <the remote you push to>"),
            "{}",
            missing(Some(b""))
        );
    }

    #[test]
    fn grafts_present_names_the_file_and_the_fix() {
        let grafts = Error::GraftsPresent {
            path: PathBuf::from("/r/.git/info/grafts"),
            during: HistoryUse::Push,
        };
        assert_eq!(
            grafts.to_string(),
            "refusing to check a push from a repository with grafts: /r/.git/info/grafts \
             rewrites parent links, so git would leave commits out of the range wsx checks while \
             the real commits still reach the remote.\n\
             Remove the grafts (delete the file, or unset GIT_GRAFT_FILE), or turn them into real \
             history, then push again"
        );
    }

    #[test]
    fn shallow_repository_names_the_unshallow_fetch() {
        let shallow = Error::ShallowRepository {
            during: HistoryUse::Push,
        }
        .to_string();
        assert!(
            shallow.starts_with("refusing to check a push from a shallow repository: "),
            "{shallow}"
        );
        assert!(
            shallow
                .ends_with("\nFetch the full history, then push again:\n\tgit fetch --unshallow"),
            "{shallow}"
        );
    }

    #[test]
    fn grafts_during_sync_names_wsx_sync() {
        let grafts = Error::GraftsPresent {
            path: PathBuf::from("/r/.git/info/grafts"),
            during: HistoryUse::Sync,
        };
        assert_eq!(
            grafts.to_string(),
            "refusing to sync a repository with grafts: /r/.git/info/grafts rewrites parent \
             links, so git could judge a rewritten integration branch to descend from the commit \
             wsx sync last merged.\n\
             Remove the grafts (delete the file, or unset GIT_GRAFT_FILE), or turn them into real \
             history, then run wsx sync again"
        );
    }

    #[test]
    fn shallow_during_sync_names_unshallow() {
        let shallow = Error::ShallowRepository {
            during: HistoryUse::Sync,
        };
        assert_eq!(
            shallow.to_string(),
            "refusing to sync a shallow repository: history below the shallow boundary is \
             missing, so an ordinary advance of the integration branch could look like a \
             rewrite.\n\
             Fetch the full history, then run wsx sync again:\n\
             \tgit fetch --unshallow"
        );
    }

    #[test]
    fn replacement_refusals_are_recognised() {
        let refusals = [
            Error::ReplaceRefsPresent {
                path: PathBuf::from(LOOSE_REPLACE_REFS),
                packed: false,
            },
            Error::ReplaceBaseSet {
                name: "GIT_REPLACE_REF_BASE",
                value: b"refs/other/".to_vec(),
            },
            Error::ReplaceRefsUnreadable {
                path: PathBuf::from(LOOSE_REPLACE_REFS),
                source: io::Error::other("gone"),
            },
        ];
        for refusal in &refusals {
            assert!(refusal.is_replacement_refusal(), "{refusal:?}");
        }
        let gix = Error::Gix {
            what: "read x".to_owned(),
            message: "m".to_owned(),
        };
        assert!(!gix.is_replacement_refusal(), "{gix:?}");
        let io_failure = Error::Io {
            what: "read x".to_owned(),
            source: io::Error::other("gone"),
        };
        assert!(!io_failure.is_replacement_refusal(), "{io_failure:?}");
    }

    /// The common dir's replace-ref stores in a repository at `/r`.
    const LOOSE_REPLACE_REFS: &str = "/r/.git/refs/replace";
    const PACKED_REFS: &str = "/r/.git/packed-refs";

    /// The second line of both `ReplaceRefsPresent` messages.
    const REPLACE_REFS_REMEDY: &str = "To go on, remove them: git replace -l lists them, git \
         replace -d <object> removes one, and anything else under refs/replace/ or naming it in \
         packed-refs goes by hand. To keep the history they give instead, rewrite it with git \
         filter-repo, which makes replacements permanent, and then remove any that remain.";

    #[test]
    fn loose_replace_refs_message_names_the_directory_and_the_fix() {
        let present = Error::ReplaceRefsPresent {
            path: PathBuf::from(LOOSE_REPLACE_REFS),
            packed: false,
        };
        assert_eq!(
            present.to_string(),
            format!(
                "refusing the replace refs: /r/.git/refs/replace is not empty, and while anything \
                 is under git's replace base refs/replace/, wsx reads no object, whether or not \
                 git would apply it.\n{REPLACE_REFS_REMEDY}"
            )
        );
    }

    #[test]
    fn packed_replace_refs_message_names_the_file_and_the_fix() {
        let present = Error::ReplaceRefsPresent {
            path: PathBuf::from(PACKED_REFS),
            packed: true,
        };
        assert_eq!(
            present.to_string(),
            format!(
                "refusing the replace refs: /r/.git/packed-refs holds the text refs/replace/, \
                 git's replace base, and while it does, wsx reads no object, whether or not git \
                 would apply a replace ref there.\n{REPLACE_REFS_REMEDY}"
            )
        );
    }

    #[test]
    fn replace_base_variable_message_names_only_the_variable() {
        let set = Error::ReplaceBaseSet {
            name: "GIT_REPLACE_REF_BASE",
            value: b"refs/other/".to_vec(),
        };
        assert_eq!(
            set.to_string(),
            "refusing GIT_REPLACE_REF_BASE=refs/other/: wsx looks for replace refs only under \
             git's default base refs/replace/, so it refuses another base rather than compare how \
             git and wsx's reader each read replace refs under it.\n\
             Run wsx with GIT_REPLACE_REF_BASE unset."
        );
    }

    #[test]
    fn replace_base_set_message_names_the_setting_and_the_fix() {
        let set = Error::ReplaceBaseSet {
            name: "gitoxide.objects.replaceRefBase",
            value: b"refs/other/".to_vec(),
        };
        assert_eq!(
            set.to_string(),
            "refusing gitoxide.objects.replaceRefBase=refs/other/: wsx looks for replace refs \
             only under git's default base refs/replace/, so it refuses another base rather than \
             compare how git and wsx's reader each read replace refs under it.\n\
             Remove gitoxide.objects.replaceRefBase from the config file that sets it; this shows \
             where it is set:\n\
             \tgit config --show-origin --get-all gitoxide.objects.replaceRefBase"
        );
    }

    #[test]
    fn unreadable_replace_refs_message_names_the_store() {
        let unreadable = Error::ReplaceRefsUnreadable {
            path: PathBuf::from(LOOSE_REPLACE_REFS),
            source: io::Error::other("gone"),
        };
        assert_eq!(
            unreadable.to_string(),
            "refusing the replace refs: wsx failed to read /r/.git/refs/replace, so it cannot \
             tell whether replace refs exist, and reads no object: gone"
        );
    }

    #[test]
    fn empty_output_message_names_the_query() {
        let empty = Error::GitEmptyOutput {
            argv: argv(&["rev-parse", "--local-env-vars"]),
            expected: "variable names",
        };
        assert_eq!(
            empty.to_string(),
            "git rev-parse --local-env-vars exited 0 but printed no variable names"
        );
    }

    #[test]
    fn bad_output_message_names_the_query_and_the_problem() {
        let bad = Error::GitBadOutput {
            argv: argv(&["config", "-z"]),
            problem: "a record ends after its origin".to_owned(),
        };
        assert_eq!(
            bad.to_string(),
            "git config -z printed output wsx cannot read: a record ends after its origin"
        );
    }

    /// Every error whose message prints a command, for the ref or remote
    /// `name` and the worktree or repository `path`.
    fn errors_with_commands(name: &[u8], path: &std::path::Path) -> Vec<Error> {
        let path = path.to_path_buf();
        let id = super::ObjectId::from_hex(&[b'1'; 40]).expect("a full hex id");
        let symbolic = |fix| Error::SymbolicRef {
            name: name.to_vec(),
            target: name.to_vec(),
            fix,
        };
        let not_aborted = |aborted| Error::MergeNotAborted {
            worktree: path.clone(),
            aborted,
            problem: "a problem".to_owned(),
        };
        let timed_out = |unmoved| Error::MergeTimedOut {
            worktree: path.clone(),
            after: Duration::from_secs(600),
            unmoved,
        };
        vec![
            Error::ForeignOwner { path: path.clone() },
            symbolic(SymbolicFix::Delete),
            symbolic(SymbolicFix::Keep),
            symbolic(SymbolicFix::Repoint),
            Error::RecordBlocked {
                record: name.to_vec(),
                blocker: name.to_vec(),
            },
            not_aborted(true),
            not_aborted(false),
            Error::WorktreeStateUnreadable {
                worktree: path.clone(),
                problem: "a problem".to_owned(),
            },
            Error::MergeUnverified {
                worktree: path.clone(),
                problem: "a problem".to_owned(),
            },
            timed_out(true),
            timed_out(false),
            Error::RemoteObjectMissing {
                remote_ref: name.to_vec(),
                id,
                remote: Some(name.to_vec()),
            },
            Error::PartialCloneTreesMissing {
                full_ref: name.to_vec(),
                detail: "a tree is not there".to_owned(),
            },
        ]
    }

    /// Every error whose message holds text wsx only relays, with `text` in
    /// each such place. The worktree a printed command names is `/w`.
    fn relaying_errors(text: &str) -> Vec<Error> {
        let own = || text.to_owned();
        let path = || PathBuf::from(format!("/{text}"));
        let args = || vec![OsString::from(text)];
        let id = || super::ObjectId::from_hex(&[b'1'; 40]).expect("a full hex id");
        let io = || std::io::Error::other(text.to_owned());
        let grafts = |during| Error::GraftsPresent {
            path: path(),
            during,
        };
        let replaced = |packed| Error::ReplaceRefsPresent {
            path: path(),
            packed,
        };
        let stale = |locked| Error::StaleWorktree {
            worktree: path(),
            git_dir: path(),
            locked,
        };
        let not_aborted = |aborted| Error::MergeNotAborted {
            worktree: PathBuf::from("/w"),
            aborted,
            problem: own(),
        };
        let not_recorded = |merge_commit| Error::RecordNotWritten {
            record: b"refs/wsx/synced/dev".to_vec(),
            tip: id(),
            merge_commit,
            fast_forwarded: None,
            problem: own(),
        };
        vec![
            Error::NotARepo {
                start: path(),
                reason: "a reason".to_owned(),
            },
            Error::NotARepo {
                start: PathBuf::from("/w"),
                reason: own(),
            },
            // The control byte keeps the path out of the command.
            Error::ForeignOwner {
                path: PathBuf::from(format!("/\x01{text}")),
            },
            Error::Reftable {
                path: path(),
                format: "reftable".to_owned(),
            },
            Error::Reftable {
                path: PathBuf::from("/w"),
                format: own(),
            },
            Error::GitTooOld {
                found: own(),
                required: (2, 54),
            },
            Error::GitFailed {
                argv: args(),
                status: Some(1),
                stderr: Vec::new(),
            },
            Error::GitFailed {
                argv: Vec::new(),
                status: None,
                stderr: format!("fatal: {text}.").into_bytes(),
            },
            Error::GitTimedOut {
                argv: args(),
                after: Duration::from_secs(1),
            },
            Error::OpenTimedOut {
                start: path(),
                after: Duration::from_secs(1),
            },
            Error::GitEmptyOutput {
                argv: args(),
                expected: "id",
            },
            Error::GitBadOutput {
                argv: args(),
                problem: "a problem".to_owned(),
            },
            Error::GitBadOutput {
                argv: Vec::new(),
                problem: own(),
            },
            Error::RelativeRepoEnv {
                name: "GIT_DIR",
                value: path(),
                cwd: PathBuf::from("/w"),
                worktree: PathBuf::from("/w"),
            },
            Error::RelativeRepoEnv {
                name: "GIT_DIR",
                value: PathBuf::from("w"),
                cwd: path(),
                worktree: PathBuf::from("/w"),
            },
            Error::RelativeRepoEnv {
                name: "GIT_DIR",
                value: PathBuf::from("w"),
                cwd: PathBuf::from("/w"),
                worktree: path(),
            },
            Error::ObjectStoreEnv {
                name: "GIT_COMMON_DIR",
                value: path(),
            },
            Error::ImplicitWorkTree {
                git_dir: path(),
                reason: "a reason".to_owned(),
            },
            Error::ImplicitWorkTree {
                git_dir: PathBuf::from("/w"),
                reason: own(),
            },
            stale(false),
            stale(true),
            Error::CheckedOutTwice {
                branch: b"dev".to_vec(),
                worktrees: vec![PathBuf::from("/w"), path()],
            },
            not_aborted(true),
            not_aborted(false),
            Error::WorktreeStateUnreadable {
                worktree: PathBuf::from("/w"),
                problem: own(),
            },
            Error::MergeUnverified {
                worktree: PathBuf::from("/w"),
                problem: own(),
            },
            not_recorded(None),
            not_recorded(Some(Box::new(id()))),
            Error::Io {
                what: own(),
                source: std::io::Error::other("a cause"),
            },
            Error::Io {
                what: "read".to_owned(),
                source: io(),
            },
            Error::Gix {
                what: own(),
                message: "a cause".to_owned(),
            },
            Error::Gix {
                what: "read".to_owned(),
                message: own(),
            },
            Error::PushInputInvalid {
                line: 1,
                problem: own(),
            },
            Error::PushedNotACommit {
                remote_ref: b"refs/heads/x".to_vec(),
                id: id(),
                reason: own(),
            },
            Error::PartialCloneTreesMissing {
                full_ref: b"refs/heads/dev".to_vec(),
                detail: own(),
            },
            grafts(HistoryUse::Push),
            grafts(HistoryUse::Sync),
            replaced(false),
            replaced(true),
            Error::ReplaceRefsUnreadable {
                path: path(),
                source: std::io::Error::other("a cause"),
            },
            Error::ReplaceRefsUnreadable {
                path: PathBuf::from("/w"),
                source: io(),
            },
        ]
    }

    /// The lines of `message` that start with an indent of a command: a tab,
    /// or the two spaces of doctor's report. (One space can follow a relayed
    /// text that ends in a line break.)
    fn indented(message: &str) -> Vec<&str> {
        message
            .split('\n')
            .filter(|line| line.starts_with('\t') || line.starts_with("  "))
            .collect()
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 512,
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        /// #143, D-40: whatever text git, gix, the system or a path hands
        /// wsx, the indented lines of a message are the commands wsx wrote:
        /// those the same error prints for the plain text `x`. No control
        /// but a line break and the indent of such a command is printed. The
        /// alternate form, which JSON carries, holds the text as it came.
        #[test]
        fn a_relayed_line_is_never_indented(
            text in proptest::prop_oneof![
                "(?s).{0,24}",
                "[\n\t \r\x1b\u{a0}a;$]{0,24}",
                // ER-14: the bidirectional controls and marks.
                "[a \n\u{61c}\u{200e}\u{200f}\u{202a}-\u{202e}\u{2066}-\u{2069}]{0,24}",
            ]
        ) {
            for (error, plain) in relaying_errors(&text).iter().zip(relaying_errors("x")) {
                let (message, plain) = (error.to_string(), plain.to_string());
                let commands = indented(&plain);
                proptest::prop_assert!(commands.iter().all(|line| line.starts_with("\tgit ")));
                proptest::prop_assert_eq!(indented(&message), commands, "{:?}", message);
                let tabs = message.matches('\t').count();
                proptest::prop_assert_eq!(tabs, plain.matches('\t').count(), "{:?}", message);
                let bidi = |ch: char| {
                    "\u{61c}\u{200e}\u{200f}".contains(ch)
                        || ('\u{202a}'..='\u{202e}').contains(&ch)
                        || ('\u{2066}'..='\u{2069}').contains(&ch)
                };
                let control = message
                    .chars()
                    .find(|ch| bidi(*ch) || ch.is_control() && !"\n\t".contains(*ch));
                proptest::prop_assert_eq!(control, None, "{:?}", message);
                let raw = format!("{error:#}");
                proptest::prop_assert!(raw.contains(&text), "{:?}", raw);
            }
        }
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 48,
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        /// D-41 (W5, #140): whatever a ref, a remote or a worktree's directory
        /// is named, a name that starts with `-` and one with shell syntax
        /// included, every command a git error prints on a line of its own is
        /// read by `/bin/sh` as exactly a command that was meant, with the
        /// name as one argument, and runs nothing else; no argument starts
        /// with `-` but the options wsx writes itself. A `<placeholder>` is
        /// read as a word here; pasted as it is, the shell refuses it.
        /// Control: an ordinary name is in every one of the commands.
        #[test]
        fn no_printed_command_holds_an_unsafe_name(
            name in proptest::prop_oneof![
                super::MARKED_NAME,
                proptest::strategy::Just("origin".to_owned()),
            ]
        ) {
            const OWN: [&str; 13] = [
                "--global", "--add", "--no-deref", "-d", "-C", "--oneline", "--graph", "-3",
                "--merge", "--abort", "--full-tree", "-r", "-t",
            ];
            let raw = name.as_bytes();
            let words = |words: &[&[u8]]| -> Vec<Vec<u8>> {
                words.iter().map(|word| word.to_vec()).collect()
            };
            for path in [PathBuf::from(&name), PathBuf::from(format!("/w/{name}"))] {
                let dir = path.as_os_str().as_bytes();
                let peeled = [raw, b"^{commit}"].concat();
                let meant = [
                    words(&[b"git", b"config", b"--global", b"--add", b"safe.directory", dir]),
                    words(&[b"git", b"update-ref", b"--no-deref", b"-d", raw]),
                    words(&[b"git", b"update-ref", b"--no-deref", raw, &peeled]),
                    words(&[b"git", b"update-ref", b"--no-deref", raw, b"PLACEHOLDER"]),
                    words(&[b"git", b"-C", dir, b"status"]),
                    words(&[b"git", b"-C", dir, b"log", b"--oneline", b"--graph", b"-3"]),
                    words(&[b"git", b"-C", dir, b"reset", b"--merge"]),
                    words(&[b"git", b"fetch", raw]),
                    words(&[b"git", b"fetch", b"PLACEHOLDER"]),
                    words(&[b"git", b"ls-tree", b"--full-tree", b"-r", b"-t", raw]),
                ];
                let mut seen = [false; 10];
                for error in errors_with_commands(raw, &path) {
                    let message = error.to_string();
                    for line in message.lines().filter_map(|line| line.strip_prefix('\t')) {
                        // The listing is discarded, and so would the report be.
                        let line = line.strip_suffix(" >/dev/null").unwrap_or(line);
                        let placeholders = [" <commit>", " <the remote you push to>"];
                        let command = placeholders.iter().find_map(|end| line.strip_suffix(end));
                        let filled = match command {
                            Some(command) => format!("{command} PLACEHOLDER"),
                            None => line.to_owned(),
                        };
                        let ran = super::testing::sh_invocations(&filled);
                        proptest::prop_assert_eq!(ran.len(), 1, "{:?} in {}", line, message);
                        let at = meant.iter().position(|command| *command == ran[0]);
                        proptest::prop_assert!(at.is_some(), "{:?} in {}", line, message);
                        seen[at.expect("checked above")] = true;
                        for argument in &ran[0][1..] {
                            let own = OWN.iter().any(|own| own.as_bytes() == argument.as_slice());
                            proptest::prop_assert!(
                                !argument.starts_with(b"-") || own, "{:?} in {}", line, message
                            );
                        }
                    }
                }
                if name == "origin" && path.is_absolute() {
                    // The two placeholder lines belong to names with no word.
                    let named = [0, 1, 2, 4, 5, 6, 7, 9];
                    proptest::prop_assert!(named.iter().all(|at| seen[*at]), "control: {:?}", seen);
                }
            }
        }
    }
}
