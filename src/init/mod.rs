//! `wsx init`'s preview (INIT-01, INIT-02): what a new workspace's manifest
//! and settings would be, judged by the divergence check's rules.
//!
//! The preview resolves the settings (`model::resolve_init`), then reads one
//! tree diff from the integration tip to the workspace tip, NUL-framed path
//! lookups and tree listings, all by the ids the settings recorded. It never
//! reads HEAD, the index or the working tree, and it writes nothing (D-01).

mod apply;
pub mod presets;
pub mod propose;
pub mod report;

use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::check::{self, HookStatus, Problem, ProblemKind};
use crate::git::{
    self, ChangeKind, Git, KeyRecord, MODE_TREE, ObjectId, Repo, RootEntry, TreeChange, shell_path,
    shell_word,
};
use crate::model::manifest::{self, Entry, EntryKind, Manifest, covers};
use crate::model::{
    self, BASE_REF, BASE_REMOTE, InitOverrides, InitSettings, PUSH_REMOTE, SOURCE_BRANCH, Setting,
    Settings,
};

use presets::Preset;
use propose::{Declarations, Invalid, ManifestDifference, Proposal};

/// How many paths an entry would hide are listed; the rest are counted.
const HIDDEN_SHOWN: usize = 20;

/// The next command when a tip's own manifest has check problems.
const CHECK_NEXT: &str = "wsx check";

/// What `wsx init` was asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// The settings the flags give.
    pub overrides: InitOverrides,
    /// The declared paths.
    pub declarations: Declarations,
    /// The presets `--preset` names, in argv order, each once (D-21).
    pub presets: Vec<Preset>,
    /// The `--manifest` file's path and bytes: an edited proposal, given
    /// instead of every declaration flag (D-10).
    pub manifest: Option<(PathBuf, Vec<u8>)>,
    /// The value flags as given, in argv order, for the next command.
    pub flags: Vec<(&'static str, Vec<u8>)>,
    /// Whether `--dry-run` was given.
    pub dry_run: bool,
    /// Whether `--apply` was given: write what the preview shows (D-01).
    pub apply: bool,
    /// Whether `--accept-existing-manifest` was given: the user accepts the
    /// workspace tip's manifest, which this run did not write (D-31).
    pub accept_existing_manifest: bool,
}

impl Request {
    /// Whether the run declares paths: any `--only`, `--modified` or
    /// `--preset` value, or `--manifest` (D-29).
    pub fn declares(&self) -> bool {
        !self.declarations.only.is_empty()
            || !self.declarations.modified.is_empty()
            || !self.presets.is_empty()
            || self.manifest.is_some()
    }
}

/// Whether a run previews or writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Without `--apply`: nothing is written.
    #[default]
    Preview,
    /// With `--apply`.
    Apply,
}

impl Mode {
    /// The mode's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Preview => "preview",
            Mode::Apply => "apply",
        }
    }
}

/// Why the arguments are not accepted, found once they are read: exit 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageProblem(pub String);

/// How the workspace branch differs at a path (D-17): a retyped path is
/// reported as modified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Only the workspace branch has it.
    Added,
    /// Both have it and it differs.
    Modified,
    /// Only the integration branch has it.
    Deleted,
}

impl Status {
    /// The status's name as the output writes it.
    pub fn name(self) -> &'static str {
        match self {
            Status::Added => "added",
            Status::Modified => "modified",
            Status::Deleted => "deleted",
        }
    }
}

/// A manifest on the workspace tip that this run did not write and cannot
/// confirm (D-31): it parses, some key is missing, and the run gives no
/// declaration flag and no `--accept-existing-manifest`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unconfirmed {
    /// The commit that added `.wsx.conf`, along the workspace branch's
    /// first parents (`Repo::path_added_by`); `None` when a shallow clone
    /// ends before it.
    pub commit: Option<ObjectId>,
    /// The apply command with `--accept-existing-manifest`, when `next` is
    /// another command (the merge an unmerged integration needs first,
    /// D-24) or none, so the warning still gives it; not a JSON member.
    pub accept: Option<String>,
}

/// What makes a difference allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Classification {
    /// The `only` entry with this path covers it.
    Only(Vec<u8>),
    /// The `modified` entry with this path names it.
    Modified(Vec<u8>),
    /// A built-in personal path covers it.
    Builtin,
    /// Nothing does.
    Unclassified,
}

impl Classification {
    /// The classification's name as the output writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Classification::Only(_) => "only",
            Classification::Modified(_) => "modified",
            Classification::Builtin => "builtin",
            Classification::Unclassified => "unclassified",
        }
    }

    /// The entry's path, for `Only` and `Modified`.
    pub fn entry(&self) -> Option<&[u8]> {
        match self {
            Classification::Only(path) | Classification::Modified(path) => Some(path),
            Classification::Builtin | Classification::Unclassified => None,
        }
    }
}

/// One path the two tips differ at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// The path, raw bytes from the tree root.
    pub path: Vec<u8>,
    /// How it differs.
    pub status: Status,
    /// What allows it.
    pub classification: Classification,
    /// For an unclassified path, the flag and path that would declare it,
    /// when the path has a shell form and does not start with `-`.
    pub suggestion: Option<String>,
}

/// What applying would do with one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyState {
    /// The key is unset and would be written.
    Write,
    /// The key already holds the value.
    Keep,
    /// The key holds another value.
    Conflict,
    /// The setting resolves to nothing, so the key is not written.
    Unresolved,
    /// The key was unset and this run wrote it.
    Written,
}

impl KeyState {
    /// The state's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            KeyState::Write => "write",
            KeyState::Keep => "keep",
            KeyState::Conflict => "conflict",
            KeyState::Unresolved => "unresolved",
            KeyState::Written => "written",
        }
    }
}

/// One of the four keys init writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The key's name.
    pub key: &'static str,
    /// The value init resolved for it.
    pub value: Option<Vec<u8>>,
    /// The repository's own value of it.
    pub existing: Option<Vec<u8>>,
    /// What applying would do.
    pub state: KeyState,
    /// For a Conflict, every record of the key in git's order, each with
    /// its scope and origin; empty otherwise.
    pub records: Vec<KeyRecord>,
}

/// Why init refuses outright.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The workspace tip has a `.wsx.conf` this wsx cannot read (D-27).
    ExistingManifestInvalid {
        /// What is wrong with it.
        problem: String,
    },
    /// `--apply` on a tip without a manifest, with paths no declaration
    /// classifies (D-11).
    UnclassifiedPaths {
        /// The unclassified paths, in path byte order.
        paths: Vec<Vec<u8>>,
    },
    /// `--apply` with declarations init cannot accept (D-11).
    InvalidDeclaration {
        /// Every declaration init cannot accept.
        invalid: Vec<Invalid>,
    },
    /// A record of a key init would write blocks the write (D-13).
    ConfigConflict {
        /// Each blocking record.
        records: Vec<KeyRecord>,
    },
    /// The config's lock file exists while a key is to be written (D-13).
    ConfigLocked {
        /// The lock file.
        lock: PathBuf,
    },
    /// git rejected the manifest commit: a hook or signing failed (D-14).
    CommitFailed {
        /// git's stderr, at most `STDERR_SHOWN` bytes of it.
        stderr: String,
        /// On the holder path, what init's undo had to leave (D-26); `None`
        /// when nothing was left, and always `None` on the temporary path.
        left: Option<Leftover>,
        /// The holder root, when this commit ran in a checked-out worktree.
        worktree: Option<PathBuf>,
    },
    /// The commit git made is not the tip plus `.wsx.conf` alone, so a hook
    /// changed it; nothing was published (D-26).
    HookChangedCommit {
        /// Init's commit as a hook changed it. On the holder path it is
        /// named only when its message carries this run's `Wsx-Init-Run`
        /// line (WR-10, D-34); `None` when the workspace branch moved from the tip
        /// init revalidated to a commit init cannot attribute to itself
        /// (holder path only, CR-04, WR-11).
        commit: Option<ObjectId>,
        /// The commit is on the workspace branch: the holder path, where
        /// `git commit --only` moved the branch itself (D-15, D-26).
        on_branch: bool,
    },
    /// The workspace branch no longer holds the tip the preview read (D-12).
    WorkspaceMoved {
        /// The tip the preview read.
        expected: ObjectId,
        /// On the holder path, init's commit on top of the other writer's
        /// commit (D-28), named only when its message carries this run's
        /// `Wsx-Init-Run` line (WR-10, D-34); `None` otherwise.
        commit: Option<ObjectId>,
        /// True on the holder path after `git commit --only` succeeded: git
        /// made init's commit and the branch had moved. False when the move
        /// was caught before anything was committed, and on the temporary
        /// path, which publishes nothing.
        committed: bool,
    },
    /// The worktree holding the workspace branch was not on it when init
    /// read its HEAD (WR-05, D-32), or, after git committed, the workspace
    /// branch does not contain init's commit. Before the commit, nothing
    /// was committed and init undid its own staging. After it, `commit` is
    /// init's commit when the worktree's HEAD holds a commit that verifies
    /// as init's and its message carries this run's line, and `None` when
    /// init cannot tell which commit is its own (CR-04, WR-10, WR-11).
    HolderSwitched {
        /// The worktree that held the workspace branch.
        worktree: PathBuf,
        /// The workspace branch, as a full ref.
        from: Vec<u8>,
        /// The full ref the worktree's HEAD names now, which may be `from`;
        /// `None` for a detached HEAD.
        branch: Option<Vec<u8>>,
        /// Init's commit, when the worktree's HEAD holds it, it verifies as
        /// init's and its message carries this run's line; `None` otherwise.
        commit: Option<ObjectId>,
        /// True when git made init's commit before the switch was seen,
        /// read after `commit --only`; false when the HEAD read before it
        /// caught the switch and nothing was committed.
        committed: bool,
        /// Before the commit, what init's undo had to leave; `None` when
        /// nothing was left, and always `None` after the commit.
        left: Option<Leftover>,
    },
    /// Git committed in the holder before its state could be settled.
    /// Keep the verified workspace observation without assuming a holder
    /// destination. The external kind stays `holder_switched`.
    HolderSettlementUncertain {
        worktree: PathBuf,
        workspace_ref: Vec<u8>,
        verified_workspace: bool,
        commit: Option<ObjectId>,
        diagnostic: String,
    },
    /// The worktree holding the workspace branch is in the middle of an
    /// operation: a merge, rebase, cherry-pick, revert, sequencer, am or
    /// bisect (D-26).
    OperationInProgress {
        /// The operation, as git names it.
        operation: &'static str,
    },
    /// The worktree holding the workspace branch already has a
    /// `.wsx.conf`, untracked, ignored or only staged (D-14).
    WorktreeManifestExists {
        /// The file, in that worktree.
        path: PathBuf,
    },
    /// A worktree holds the workspace branch (D-14).
    WorkspaceCheckedOut {
        /// The worktree.
        worktree: PathBuf,
    },
    /// `--apply` on a tip without a manifest whose branch has not merged
    /// the integration branch (D-24): a manifest built now would record the
    /// integration's own changes as the workspace's.
    IntegrationNotMerged {
        /// The merge that has to come first.
        merge: Merge,
    },
    /// `--apply` on a tip with a manifest whose entries differ from the
    /// proposal the run's declarations give (D-29).
    ManifestDiffers {
        /// Every path only one side has an entry for, in path byte order.
        paths: Vec<Vec<u8>>,
    },
    /// `--apply` with no declaration flag and no `--accept-existing-manifest`
    /// on a tip whose manifest this run did not write, while some key is
    /// missing (D-31).
    ExistingManifestUnconfirmed {
        /// The commit that added the manifest, when it was found.
        commit: Option<ObjectId>,
    },
}

/// What init's undo left after git rejected the commit on the holder path
/// (D-26): the undo removes only init's own index entry and file, and
/// names anything else instead of touching it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leftover {
    /// The revalidated direct workspace tip could not be confirmed, so
    /// rollback did not touch the manifest path or index.
    BranchMoved,
    /// The holder's HEAD tracks the manifest, so rollback left the path
    /// and index untouched.
    TrackedManifest,
    /// The index holds an entry init cannot show to be its own: another
    /// writer staged `.wsx.conf` with another blob, mode or stage, or staged
    /// it again after init's removal, so init left that entry and the file.
    Restaged,
    /// No index entry remained after the check and cleanup. The path held a
    /// different or non-regular file, which init left in place.
    OtherFile,
    /// A step of the undo failed; the entry or the file may remain.
    UndoFailed {
        /// What failed, git's message when git refused.
        error: String,
    },
}

impl Leftover {
    /// What init left, for a refusal's message.
    fn message(&self) -> String {
        match self {
            Leftover::BranchMoved => "init could not confirm the previously checked direct \
                workspace tip, so rollback left the manifest path and index untouched"
                .to_owned(),
            Leftover::TrackedManifest => "the current checkout tracks .wsx.conf, so rollback \
                left the manifest path and index untouched"
                .to_owned(),
            Leftover::Restaged => "the index holds an entry for .wsx.conf that init cannot \
                confirm as its own, so init left that entry and the working file as found"
                .to_owned(),
            Leftover::OtherFile => "init left a different or non-regular file at .wsx.conf. \
                There was no staged entry for that path after the index check and cleanup"
                .to_owned(),
            Leftover::UndoFailed { error } => format!(
                "init could not complete rollback ({error}), so .wsx.conf or its index entry may remain"
            ),
        }
    }
}

/// How much of git's stderr a `CommitFailed` keeps, from its start.
const STDERR_SHOWN: usize = 4096;

impl Refusal {
    /// The refusal's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::ExistingManifestInvalid { .. } => "existing_manifest_invalid",
            Refusal::UnclassifiedPaths { .. } => "unclassified_paths",
            Refusal::InvalidDeclaration { .. } => "invalid_declaration",
            Refusal::ConfigConflict { .. } => "config_conflict",
            Refusal::ConfigLocked { .. } => "config_locked",
            Refusal::CommitFailed { .. } => "commit_failed",
            Refusal::HookChangedCommit { .. } => "hook_changed_commit",
            Refusal::WorkspaceMoved { .. } => "workspace_moved",
            Refusal::WorkspaceCheckedOut { .. } => "workspace_checked_out",
            Refusal::HolderSwitched { .. } | Refusal::HolderSettlementUncertain { .. } => {
                "holder_switched"
            }
            Refusal::OperationInProgress { .. } => "operation_in_progress",
            Refusal::WorktreeManifestExists { .. } => "worktree_manifest_exists",
            Refusal::IntegrationNotMerged { .. } => "integration_not_merged",
            Refusal::ManifestDiffers { .. } => "manifest_differs",
            Refusal::ExistingManifestUnconfirmed { .. } => "existing_manifest_unconfirmed",
        }
    }

    /// The document that explains the fix.
    pub fn docs(&self) -> Option<&'static str> {
        match self {
            Refusal::ExistingManifestInvalid { .. } => Some(LEGACY_DOCS),
            _ => None,
        }
    }

    /// The commit the refusal names: the one a hook changed, init's own
    /// commit on a moved or switched branch, or the one that added an
    /// unconfirmed manifest.
    pub fn commit(&self) -> Option<&ObjectId> {
        match self {
            Refusal::HookChangedCommit {
                commit: Some(commit),
                ..
            } => Some(commit),
            Refusal::ExistingManifestUnconfirmed {
                commit: Some(commit),
            } => Some(commit),
            Refusal::WorkspaceMoved {
                commit: Some(commit),
                ..
            } => Some(commit),
            Refusal::HolderSwitched {
                commit: Some(commit),
                ..
            } => Some(commit),
            Refusal::HolderSettlementUncertain {
                verified_workspace: true,
                commit,
                ..
            } => commit.as_ref(),
            _ => None,
        }
    }

    /// The refusal's message.
    pub fn message(&self) -> String {
        match self {
            Refusal::ExistingManifestInvalid { problem } => format!(
                "the workspace tip's .wsx.conf is not a manifest this wsx reads ({problem}); \
                 see {LEGACY_DOCS} to convert it"
            ),
            Refusal::UnclassifiedPaths { paths } => format!(
                "{} path(s) the workspace branch changes are not declared; declare each as the \
                 differences above suggest and run again",
                paths.len()
            ),
            Refusal::InvalidDeclaration { invalid } => format!(
                "{} declaration(s) cannot be accepted, as listed above; correct them and run again",
                invalid.len()
            ),
            Refusal::ConfigConflict { records } => format!(
                "{} config record(s) block the wsx keys init writes; unset or correct each and \
                 run again",
                records.len()
            ),
            Refusal::ConfigLocked { lock } => format!(
                "the config lock {} exists: another git process is changing the config, or a \
                 crashed one left the lock; remove it once no git runs and run again",
                shown_path(lock)
            ),
            Refusal::CommitFailed { stderr, left, .. } => {
                let left = left
                    .as_ref()
                    .map_or_else(|| "nothing was left behind".to_owned(), Leftover::message);
                format!(
                    "git rejected the manifest commit (a hook or signing failed); {left}: {stderr}"
                )
            }
            Refusal::HookChangedCommit {
                commit: Some(commit),
                on_branch: true,
            } => format!(
                "the manifest commit {commit} is not the workspace tip plus .wsx.conf alone, so a \
                 hook changed it; the commit is on the workspace branch and no wsx key was written"
            ),
            Refusal::HookChangedCommit {
                commit: Some(commit),
                on_branch: false,
            } => format!(
                "the manifest commit {commit} is not the workspace tip plus .wsx.conf alone, so a \
                 hook changed it; nothing was published"
            ),
            Refusal::HookChangedCommit { commit: None, .. } => {
                "after git committed, the workspace branch moved from the tip init revalidated to \
                 a commit init cannot attribute to itself, so init names no commit; no wsx key \
                 was written"
                    .to_owned()
            }
            Refusal::WorkspaceMoved {
                expected,
                commit: Some(commit),
                ..
            } => format!(
                "the workspace branch moved from {expected} while init committed, so init's \
                 commit {commit} sits on another writer's commit; no wsx key was written"
            ),
            Refusal::WorkspaceMoved {
                expected,
                commit: None,
                committed: false,
            } => format!(
                "the workspace branch moved from {expected} while init ran; nothing was \
                 published, run init again"
            ),
            Refusal::WorkspaceMoved {
                expected,
                commit: None,
                committed: true,
            } => format!(
                "after git committed, the workspace branch moved from {expected} to a commit \
                 that adds only .wsx.conf, with this run's proposal, on top of another commit; \
                 init has no record that this run made it, so init names no commit; \
                 no wsx key was written"
            ),
            Refusal::WorkspaceCheckedOut { worktree } => format!(
                "the workspace branch is checked out in {}; this wsx commits the manifest only on \
                 a workspace branch no worktree holds",
                shown_path(worktree)
            ),
            Refusal::HolderSwitched {
                worktree,
                from,
                branch,
                commit,
                committed,
                left,
            } => {
                let back = branch.as_deref() == Some(from.as_slice());
                let worktree = shown_path(worktree);
                let from = shown_name(from);
                let to = branch
                    .as_deref()
                    .map_or_else(|| "a detached HEAD".to_owned(), shown_name);
                match commit {
                    None if !committed => {
                        let left = left
                            .as_ref()
                            .map_or_else(String::new, |left| format!("; {}", left.message()));
                        format!(
                            "before init's commit, the worktree {worktree} had {to} as its \
                             immediate HEAD instead of {from}; nothing was committed and no wsx \
                             key was written{left}"
                        )
                    }
                    None if back => format!(
                        "after git committed, the worktree {worktree} is on {from}, which does \
                         not contain init's commit, and init \
                         cannot tell which commit is its own (look for it with git reflog in \
                         that worktree); no wsx key was written"
                    ),
                    None => format!(
                        "after git committed, the worktree {worktree} is on {to}, not {from}; \
                         {from} does not contain init's commit, and init \
                         cannot tell which commit is its own (look for it with git reflog in \
                         that worktree); no wsx key was written"
                    ),
                    Some(commit) => format!(
                        "the worktree {worktree} switched from {from} to {to} while init \
                         committed, so init's commit {commit} is on {to}, not on {from}; no wsx \
                         key was written"
                    ),
                }
            }
            Refusal::HolderSettlementUncertain {
                worktree,
                workspace_ref,
                verified_workspace,
                diagnostic,
                ..
            } => {
                let holder = shown_path(worktree);
                let workspace = shown_name(workspace_ref);
                let evidence = match self.commit() {
                    Some(commit) => format!(
                        "Init verified its commit {commit} with a matching manifest on {workspace}"
                    ),
                    None if *verified_workspace => format!(
                        "Init observed a matching manifest on {workspace} without proof of the commit's origin"
                    ),
                    None => {
                        format!("Init could not verify a manifest commit on {workspace}")
                    }
                };
                format!(
                    "after git committed, init could not confirm HEAD in {holder}. {evidence}. No wsx key was written. ({diagnostic})"
                )
            }
            Refusal::OperationInProgress { operation } => format!(
                "the worktree holding the workspace branch is in the middle of git {operation}; \
                 finish or abort it and run again; nothing was written"
            ),
            Refusal::WorktreeManifestExists { path } => format!(
                "{} already exists in the worktree holding the workspace branch (untracked, \
                 ignored or staged); init never overwrites it: move it away, unstage it if it is \
                 staged, and run again; nothing was written",
                shown_path(path)
            ),
            Refusal::IntegrationNotMerged { merge } => {
                let target = shown_name(&merge.target);
                let how = merge.command().map_or_else(
                    || merge.by_hand().to_owned(),
                    |command| format!("({command})"),
                );
                format!(
                    "the workspace branch has not merged {target}; merge it first {how}, then \
                     run init again; nothing was written"
                )
            }
            Refusal::ManifestDiffers { .. } => "this run's declarations differ from the workspace \
                tip's .wsx.conf, as listed above; nothing was written"
                .to_owned(),
            Refusal::ExistingManifestUnconfirmed { commit } => {
                let added = commit
                    .as_ref()
                    .map_or_else(String::new, |commit| format!(", added by {commit},"));
                format!(
                    "the workspace tip's .wsx.conf{added} was not written by this run, so init \
                     cannot confirm it is the manifest you intended; nothing was written; to \
                     resume an interrupted apply, rerun with its original declaration flags or \
                     with {ACCEPT_FLAG}"
                )
            }
        }
    }
}

/// `path` for prose, never for a command: `git::prose_path`.
fn shown_path(path: &Path) -> String {
    git::prose_path(path.as_os_str().as_bytes())
}

/// A name such as a ref for prose, never for a command: `git::prose_word`.
fn shown_name(raw: &[u8]) -> String {
    git::prose_word(raw)
}

/// The first `STDERR_SHOWN` bytes of git's `stderr`, as text.
fn bounded_stderr(stderr: &[u8]) -> String {
    let kept = &stderr[..stderr.len().min(STDERR_SHOWN)];
    String::from_utf8_lossy(kept).trim_end().to_owned()
}

/// The manifest's name at the root of the workspace tip's tree.
const MANIFEST_NAME: &[u8] = b".wsx.conf";

/// The flag that accepts an existing manifest (D-31).
const ACCEPT_FLAG: &str = crate::cli::commands::ACCEPT_EXISTING_MANIFEST_FLAG;

/// The document a workspace from the Python wsx is converted by.
const LEGACY_DOCS: &str = "docs/legacy-wsx.md";

/// What the preview concluded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Every difference is classified, every declaration valid and no key
    /// conflicts: applying would succeed.
    Ready,
    /// Something above is not so.
    NotReady,
    /// The workspace tip has a manifest and some key is still unset.
    KeysMissing,
    /// The workspace tip has a manifest and every key holds its value.
    AlreadyInitialized,
    /// `--apply` committed the manifest and wrote the keys.
    Applied,
    /// `--apply` on a tip with a manifest wrote the missing keys.
    KeysCompleted,
    /// Init refuses outright.
    Refused(Refusal),
}

impl Outcome {
    /// The outcome's name as the JSON output writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Ready => "ready",
            Outcome::NotReady => "not_ready",
            Outcome::KeysMissing => "keys_missing",
            Outcome::AlreadyInitialized => "already_initialized",
            Outcome::Applied => "applied",
            Outcome::KeysCompleted => "keys_completed",
            Outcome::Refused(_) => "refused",
        }
    }
}

/// What one run found and did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Whether the run previews or writes.
    pub mode: Mode,
    /// The resolved settings.
    pub settings: InitSettings,
    /// Every difference, in path byte order.
    pub differences: Vec<Difference>,
    /// Every declaration init cannot accept.
    pub invalid: Vec<Invalid>,
    /// The proposed manifest's bytes, when there is no manifest yet.
    pub proposal: Option<Vec<u8>>,
    /// The workspace tip's manifest, when it has one that parses.
    pub existing_manifest: Option<Vec<u8>>,
    /// How the run's proposal differs from the tip's manifest, when the
    /// run declares paths on a tip with one and they differ (D-29).
    pub manifest_difference: Option<ManifestDifference>,
    /// The tip's manifest when this run cannot confirm it is the one the
    /// user intended (D-31); `None` with a declaration flag, with
    /// `--accept-existing-manifest`, or when no key is missing.
    pub unconfirmed_manifest: Option<Unconfirmed>,
    /// The four keys.
    pub keys: Vec<Key>,
    /// The hooks status and problems, information only (D-23).
    pub hooks: (HookStatus, Vec<Problem>),
    /// Whether the workspace tip contains the integration tip, read as
    /// `wsx check` reads it.
    pub integration_merged: bool,
    /// The merge that comes first when `integration_merged` is false.
    pub merge: Option<Merge>,
    /// The conclusion.
    pub outcome: Outcome,
    /// The command to run next, when there is one.
    pub next: Option<String>,
    /// The `--manifest` file's path, raw bytes, when one was given.
    pub manifest_file: Option<Vec<u8>>,
    /// The manifest commit `--apply` published.
    pub commit: Option<ObjectId>,
    /// The config's lock file when the preview's read saw it: information
    /// only, since the preview takes no lock (D-13).
    pub config_lock: Option<PathBuf>,
}

impl Report {
    /// Whether the run exits 1.
    pub fn blocks(&self) -> bool {
        matches!(self.outcome, Outcome::NotReady | Outcome::Refused(_))
    }
}

/// The four keys in the order init writes them, each with what applying
/// would do, and the config's lock when the read saw one. One lock-free
/// classifying read covers every scope and origin git reads in `cwd`
/// (`Git::classify_workspace_keys`, D-13, INIT-04), never the local-only
/// `ConfigRead`: a key with any conflicting record is Conflict, carrying
/// its records; one own record holding the value is Keep; no record is
/// Write. A setting that resolves to nothing is Unresolved and is not
/// asked for. `Setting.configured` only names the setting's source.
fn keys(
    git: &Git,
    cwd: &Path,
    settings: &Settings,
) -> Result<(Vec<Key>, Option<PathBuf>), git::Error> {
    let named: [(&'static str, &Setting); 4] = [
        (SOURCE_BRANCH, &settings.workspace_branch),
        (BASE_REF, &settings.base_ref),
        (BASE_REMOTE, &settings.base_remote),
        (PUSH_REMOTE, &settings.push_remote),
    ];
    let wanted: Vec<(&'static str, Vec<u8>)> = named
        .iter()
        .filter_map(|(name, setting)| setting.value.clone().map(|value| (*name, value)))
        .collect();
    let scan = git.classify_workspace_keys(cwd, &wanted)?;
    let keys = named
        .into_iter()
        .map(|(name, setting)| {
            let lower = name.to_ascii_lowercase();
            let records: Vec<KeyRecord> = scan
                .records
                .iter()
                .filter(|record| setting.value.is_some() && record.key == lower.as_bytes())
                .cloned()
                .collect();
            let conflicting = records.iter().find(|record| record.conflict.is_some());
            let state = match (&setting.value, records.first(), conflicting) {
                (None, _, _) => KeyState::Unresolved,
                (Some(_), None, _) => KeyState::Write,
                (Some(_), Some(_), Some(_)) => KeyState::Conflict,
                (Some(_), Some(_), None) => KeyState::Keep,
            };
            let existing = conflicting
                .or(records.first())
                .map_or_else(|| setting.configured.clone(), |record| record.value.clone());
            Key {
                key: name,
                value: setting.value.clone(),
                existing,
                state,
                records: if state == KeyState::Conflict {
                    records
                } else {
                    Vec::new()
                },
            }
        })
        .collect();
    Ok((keys, scan.locked))
}

/// Runs `wsx init` in `repo` from `cwd`: the preview, or with `--apply`
/// the write (`apply::apply`), which recomputes the preview first (D-12).
pub fn run(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    request: Request,
) -> Result<Result<Report, UsageProblem>, model::Error> {
    if request.apply {
        apply::apply(repo, git, cwd, &request)
    } else {
        preview(repo, git, cwd, &request)
    }
}

/// The preview in `repo`: reads only, writes nothing (D-01).
fn preview(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    request: &Request,
) -> Result<Result<Report, UsageProblem>, model::Error> {
    let settings = match model::resolve_init(repo, git, &request.overrides) {
        Ok(settings) => settings,
        Err(err) => {
            if err.is_missing_integration()
                && let Some(value) = &request.overrides.base_ref
                && let Some(problem) = remote_prefixed_base_ref(repo, git, value, &err)
            {
                return Ok(Err(problem));
            }
            return Err(err);
        }
    };
    let manifest_file = request
        .manifest
        .as_ref()
        .map(|(path, _)| path.as_os_str().as_bytes().to_vec());
    // The preview takes no lock: a lock it sees is information only.
    let (keys, config_lock) = keys(git, cwd, &settings.settings)?;
    let conflict = keys.iter().any(|key| key.state == KeyState::Conflict);
    let existing = match &settings.root {
        RootEntry::Absent => None,
        RootEntry::Blob(bytes) => Some(
            manifest::parse(bytes)
                .map(|manifest| (bytes.clone(), manifest))
                .map_err(|err| err.to_string()),
        ),
        RootEntry::NotABlob { kind } => Some(Err(format!("it is a {kind}, not a file"))),
    };
    // Always read, never assumed (CR-01): a failing read is a git error.
    let integration_merged =
        repo.is_ancestor(git, &settings.integration.tip, &settings.workspace_tip)?;
    let merge = if integration_merged {
        None
    } else {
        Some(merge_first(repo, git, &settings)?)
    };
    if let Some(existing) = existing {
        let mut invalid = Vec::new();
        let mut proposal = None;
        let mut manifest_difference = None;
        let mut unconfirmed_manifest = None;
        let (outcome, existing_manifest, manifest, changes) = match existing {
            Ok((bytes, manifest)) => {
                let changes = repo.tree_diff(&settings.integration.tip, &settings.workspace_tip)?;
                // A run that declares paths is compared with the tip's
                // manifest, entry set against entry set (D-29); a run with
                // none judges the tip's manifest alone (D-15).
                if request.declares() {
                    let built = match build_proposal(repo, git, request, &settings, &changes)? {
                        Ok(built) => built,
                        Err(problem) => return Ok(Err(problem)),
                    };
                    invalid = propose::unparsable(&built);
                    manifest_difference = propose::difference(&manifest.entries, &built.entries);
                    if manifest_difference.is_some() || !invalid.is_empty() {
                        proposal = Some(built.bytes);
                    }
                }
                // A missing key with no declaration flag would adopt a
                // manifest this run did not write: only the user can accept
                // it, with the flag (D-31). The outcome stays D-15's.
                let missing = keys.iter().any(|key| key.state == KeyState::Write);
                if missing && !request.declares() && !request.accept_existing_manifest {
                    unconfirmed_manifest = Some(Unconfirmed {
                        commit: repo.path_added_by(&settings.workspace_tip, MANIFEST_NAME)?,
                        accept: None,
                    });
                }
                let writable = keys.iter().filter(|key| key.state != KeyState::Unresolved);
                let outcome = if conflict || manifest_difference.is_some() || !invalid.is_empty() {
                    Outcome::NotReady
                } else if writable.clone().all(|key| key.state == KeyState::Keep) {
                    Outcome::AlreadyInitialized
                } else {
                    Outcome::KeysMissing
                };
                (outcome, Some(bytes), manifest, changes)
            }
            Err(problem) => (
                Outcome::Refused(Refusal::ExistingManifestInvalid { problem }),
                None,
                Manifest {
                    entries: Vec::new(),
                },
                Vec::new(),
            ),
        };
        let model = settings.model_with(manifest);
        // Init does not own an existing manifest ([auto], Research Open
        // Question 2): the paths it leaves unclassified and its other check
        // problems are information pointing to `wsx check`, never a block,
        // and never change D-15's outcome.
        let (differences, problems_found) = if existing_manifest.is_some() {
            let carried = check::carried_only_paths(repo, git, &model)?;
            let problems = check::evaluate(&model, &changes, &carried);
            let differences = changes
                .iter()
                .map(|change| classify(&model, change))
                .collect();
            (differences, !problems.is_empty())
        } else {
            (Vec::new(), false)
        };
        // A conflicting key or a manifest difference (`NotReady`) and an
        // invalid manifest name no init command: the report says what to
        // correct (WR-01), and only the user can say which side of a
        // difference is right (D-29).
        // With no declaration flag, completing the keys needs the
        // acceptance (D-31), so the next command carries it.
        let accepting = apply_command(request).map(|command| format!("{command} {ACCEPT_FLAG}"));
        let mut next = match &outcome {
            Outcome::KeysMissing if !request.declares() => accepting.clone(),
            Outcome::KeysMissing => apply_command(request),
            Outcome::AlreadyInitialized => problems_found.then(|| CHECK_NEXT.to_owned()),
            _ => None,
        };
        // An unmerged integration branch comes before any init command on
        // every outcome (D-24), without changing the outcome (D-15). This is
        // the branch's last assignment to `next`, so nothing set above can
        // drop the merge.
        if let Some(merge) = &merge {
            next = merge.command();
        }
        // When `next` is not the acceptance itself, the warning names it
        // (D-31 with D-24): the merge comes first, then the acceptance.
        if let Some(unconfirmed) = &mut unconfirmed_manifest
            && next != accepting
        {
            unconfirmed.accept = accepting;
        }
        let hooks = check::check_hooks(repo, git, &model)?;
        return Ok(Ok(Report {
            mode: Mode::Preview,
            settings,
            differences,
            invalid,
            proposal,
            existing_manifest,
            manifest_difference,
            unconfirmed_manifest,
            keys,
            hooks,
            integration_merged,
            merge,
            outcome,
            next,
            manifest_file,
            commit: None,
            config_lock,
        }));
    }
    // With no manifest on the tip there is nothing to accept (D-31, [auto]).
    if request.accept_existing_manifest {
        return Ok(Err(UsageProblem(format!(
            "{ACCEPT_FLAG} accepts the .wsx.conf on the workspace tip, and {} has none; there is \
             no existing manifest to accept",
            shown_name(&settings.workspace_branch)
        ))));
    }
    let changes = repo.tree_diff(&settings.integration.tip, &settings.workspace_tip)?;
    let proposal = match build_proposal(repo, git, request, &settings, &changes)? {
        Ok(proposal) => proposal,
        Err(problem) => return Ok(Err(problem)),
    };
    let candidate = settings.model_with(Manifest {
        entries: proposal.entries.clone(),
    });
    let carried = check::carried_only_paths(repo, git, &candidate)?;
    let problems = check::evaluate(&candidate, &changes, &carried);
    let listing = if problems
        .iter()
        .any(|problem| problem.kind == ProblemKind::StaleOnly)
    {
        repo.list_tree(git, &settings.integration.tip)?
    } else {
        Vec::new()
    };
    let hidden = |entry: &[u8]| {
        let paths: Vec<&[u8]> = listing
            .iter()
            .filter(|listed| listed.mode != MODE_TREE && covers(entry, &listed.path))
            .map(|listed| listed.path.as_slice())
            .collect();
        let total = paths.len();
        let shown = paths
            .into_iter()
            .take(HIDDEN_SHOWN)
            .map(<[u8]>::to_vec)
            .collect();
        (shown, total)
    };
    let invalid = propose::judge(&proposal, &changes, &problems, &hidden);
    let differences: Vec<Difference> = changes
        .iter()
        .map(|change| classify(&candidate, change))
        .collect();
    let hooks = check::check_hooks(repo, git, &candidate)?;
    let unclassified: Vec<&Difference> = differences
        .iter()
        .filter(|difference| difference.classification == Classification::Unclassified)
        .collect();
    // An unmerged integration blocks readiness (CR-01): a manifest built
    // against it would record the integration's own changes as the
    // workspace's `modified` entries, stale once the workspace merges it.
    let ready = integration_merged && unclassified.is_empty() && invalid.is_empty() && !conflict;
    // An unmerged integration branch comes first (D-24): `wsx sync` needs
    // the keys init writes, so the merge is the plain git command. Flag
    // suggestions cannot be combined with `--manifest`, so with a file there
    // is no init command to name; the report says which lines to add.
    let next = if let Some(merge) = &merge {
        merge.command()
    } else if ready {
        apply_command(request)
    } else if request.manifest.is_some() {
        None
    } else {
        (!unclassified.is_empty()
            && unclassified
                .iter()
                .all(|difference| difference.suggestion.is_some()))
        .then(|| next_command(request, &unclassified))
        .flatten()
    };
    Ok(Ok(Report {
        mode: Mode::Preview,
        settings,
        differences,
        invalid,
        proposal: Some(proposal.bytes),
        existing_manifest: None,
        manifest_difference: None,
        unconfirmed_manifest: None,
        keys,
        hooks,
        integration_merged,
        merge,
        outcome: if ready {
            Outcome::Ready
        } else {
            Outcome::NotReady
        },
        next,
        manifest_file,
        commit: None,
        config_lock,
    }))
}

/// The proposal `request` gives over `changes`, the diff from the
/// integration tip to the workspace tip: the `--manifest` file's, or the
/// declarations' with each preset's names joined to the `--only` ones, so a
/// collision with an explicit flag is judged (redundant or overlap), never
/// merged away. A declaration that does not normalize is a usage problem.
fn build_proposal(
    repo: &Repo,
    git: &Git,
    request: &Request,
    settings: &InitSettings,
    changes: &[TreeChange],
) -> Result<Result<Proposal, UsageProblem>, model::Error> {
    if let Some((_, bytes)) = &request.manifest {
        return Ok(Ok(propose::from_manifest(bytes)));
    }
    let integration_has = |names: &[&[u8]]| -> Result<Vec<bool>, git::Error> {
        Ok(repo
            .lookup_paths(git, &settings.integration.tip, names)?
            .into_iter()
            .map(|entry| entry.is_some())
            .collect())
    };
    let mut declarations = request.declarations.clone();
    declarations.only.extend(presets::expand(
        &request.presets,
        changes,
        &integration_has,
    )?);
    Ok(propose::build(&declarations))
}

/// `init`'s own message for `Error::WorkspaceCandidates` (D-02): the
/// model's text names `git config --local wsx.sourceBranch`, which every
/// other command still prints, while init takes the branch as a flag.
pub fn candidates_message(candidates: &[Vec<u8>]) -> String {
    let problem = if candidates.is_empty() {
        "no workspace branch: wsx.sourceBranch is not set and there is no local workspace/* or \
         personal/* branch."
            .to_owned()
    } else {
        format!(
            "cannot choose a workspace branch: wsx.sourceBranch is not set and several branches \
             qualify: {}.",
            model::listed(candidates)
        )
    };
    format!(
        "{problem}\nName one with:\n\twsx init {} <branch>",
        crate::cli::commands::WORKSPACE_FLAG
    )
}

/// The usage problem for a `--base-ref` value `value` that names a branch
/// with its remote in front (D-03), or `None`. `err`, the missing
/// integration ref, is reinterpreted only when `value` splits at its first
/// `/` into a remote this repository defines and a rest whose exact
/// `refs/remotes/<remote>/<rest>` exists, read as one NUL-framed exact ref;
/// a branch literally named `value` never gets here, since its ref exists.
/// A failed read, or a name no shell word carries, leaves `err` as it is.
fn remote_prefixed_base_ref(
    repo: &Repo,
    git: &Git,
    value: &[u8],
    err: &model::Error,
) -> Option<UsageProblem> {
    let model::Error::BaseRefMissing { tried, .. } = err else {
        return None;
    };
    let slash = value.iter().position(|byte| *byte == b'/')?;
    let (remote, rest) = (&value[..slash], &value[slash + 1..]);
    if rest.is_empty() || !repo.read_config(git).ok()?.defines_remote(remote) {
        return None;
    }
    let full = [b"refs/remotes/".as_slice(), remote, b"/", rest].concat();
    git::check_full_ref_name(&full).ok()?;
    let listing = repo.list_refs(git, std::slice::from_ref(&full)).ok()?;
    if !listing.iter().any(|record| record.name == full) {
        return None;
    }
    Some(UsageProblem(format!(
        "{flag} takes a bare branch name: {} does not exist, but {} does; use {} {} {flag} {}",
        shell_word(tried)?,
        shell_word(&full)?,
        crate::cli::commands::BASE_REMOTE_FLAG,
        shell_word(remote)?,
        shell_word(rest)?,
        flag = crate::cli::commands::BASE_REF_FLAG,
    )))
}

/// How `change` differs and what in `model` allows it, by check's rules: a
/// built-in covers any path; an added path needs an `only` entry covering
/// it; any other path a `modified` entry naming exactly it.
fn classify(model: &model::Model, change: &TreeChange) -> Difference {
    let status = match change.kind {
        ChangeKind::Added => Status::Added,
        ChangeKind::Modified | ChangeKind::TypeChanged => Status::Modified,
        ChangeKind::Deleted => Status::Deleted,
    };
    let path = &change.path;
    let entry = |wanted: EntryKind, matches: &dyn Fn(&Entry) -> bool| {
        model
            .manifest
            .entries
            .iter()
            .find(|entry| entry.kind == wanted && matches(entry))
            .map(|entry| entry.path.clone())
    };
    let classification = if model.builtins().iter().any(|builtin| covers(builtin, path)) {
        Classification::Builtin
    } else if status == Status::Added {
        entry(EntryKind::Only, &|entry| covers(&entry.path, path))
            .map_or(Classification::Unclassified, Classification::Only)
    } else {
        entry(EntryKind::Modified, &|entry| entry.path == *path)
            .map_or(Classification::Unclassified, Classification::Modified)
    };
    let needs_declaration = classification == Classification::Unclassified
        && (status != Status::Added || !model.is_shared(path));
    let suggestion = needs_declaration
        .then(|| suggestion(status, path))
        .flatten();
    Difference {
        path: path.clone(),
        status,
        classification,
        suggestion,
    }
}

/// The flag that declares an undeclared `path` of `status`, with the path as
/// one shell word; `None` when no word carries it.
fn suggestion(status: Status, path: &[u8]) -> Option<String> {
    let shown = shell_path(path)?;
    let flag = if status == Status::Added {
        crate::cli::commands::ONLY_FLAG
    } else {
        crate::cli::commands::MODIFIED_FLAG
    };
    Some(format!("{flag} {shown}"))
}

/// The merge an integration branch the workspace branch has not merged needs
/// before init goes on (D-24).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merge {
    /// What is merged: the integration branch's full ref, since a branch or a
    /// tag can be named `origin/develop` and git takes it first (RR-07).
    pub target: Vec<u8>,
    /// Where the workspace branch is checked out, which is where the merge has
    /// to run.
    pub holder: Holder,
}

/// The worktree that holds the workspace branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holder {
    /// It is at this path, and git run there acts on the branch.
    At(PathBuf),
    /// None, or more than one.
    Nowhere,
    /// Its directory is not where git has it recorded, and git still counts
    /// the branch as checked out.
    Missing {
        /// Whether it is locked, so that `git worktree remove` keeps it.
        locked: bool,
    },
    /// What is at its path has no `.git` file, so git counts it as gone, and
    /// still counts the branch as checked out. It may be the worktree, or
    /// something else that is there now.
    Unlinked {
        /// Whether it is locked, so that `git worktree remove` keeps it.
        locked: bool,
    },
    /// git, run at the path it has recorded, does not answer for it: another
    /// repository is there, or git refuses to work in it.
    Unanswered,
    /// None, but a rebase there detached HEAD from it.
    Rebasing,
    /// None, but a bisect there detached HEAD from it.
    Bisecting,
}

impl Merge {
    /// `git -C <worktree> merge <target>`, which merges into the workspace
    /// branch from whatever directory it is pasted in (ER-19), or `None`
    /// without a worktree or when no shell word carries one of the two, so
    /// only the prose remains (T-12-06, D-36, #140).
    pub fn command(&self) -> Option<String> {
        let Holder::At(worktree) = &self.holder else {
            return None;
        };
        let worktree = shell_path(worktree.as_os_str().as_bytes())?;
        let target = shell_word(&self.target)?;
        Some(format!("git -C {worktree} merge {target}"))
    }

    /// What to do without `command`, after "merge it first".
    pub fn by_hand(&self) -> &'static str {
        match self.holder {
            Holder::At(_) => {
                "by hand, in the worktree that holds the workspace branch: wsx prints no command \
                 for a name or a path that no shell quoting carries"
            }
            Holder::Nowhere => {
                "by hand, in a worktree where you have checked the workspace branch out"
            }
            Holder::Missing { locked: false } => {
                "by hand: the directory of the worktree that holds the workspace branch is missing. \
                 If it was moved, run git worktree repair with its new path and merge there; if it \
                 was deleted, run git worktree remove with its old path (what was staged there goes \
                 with it), check the branch out in a worktree and merge there"
            }
            Holder::Missing { locked: true } => {
                "by hand: the directory of the worktree that holds the workspace branch is missing. \
                 If it was moved, run git worktree repair with its new path and merge there; if it \
                 was deleted, run git worktree unlock and then git worktree remove, both with its \
                 old path (what was staged there goes with it), check the branch out in a worktree \
                 and merge there"
            }
            Holder::Unlinked { locked: false } => {
                "by hand: what is at the path of the worktree that holds the workspace branch has no \
                 .git file. If it is still that worktree, run git worktree repair, which writes the \
                 file again, and merge there. If it is something else, move it away first; then, if \
                 the worktree was moved, run git worktree repair with its new path and merge there; \
                 if it was deleted, run git worktree remove with its old path (what was staged there \
                 goes with it), check the branch out in a worktree and merge there"
            }
            Holder::Unlinked { locked: true } => {
                "by hand: what is at the path of the worktree that holds the workspace branch has no \
                 .git file. If it is still that worktree, run git worktree repair, which writes the \
                 file again, and merge there. If it is something else, move it away first; then, if \
                 the worktree was moved, run git worktree repair with its new path and merge there; \
                 if it was deleted, run git worktree unlock and then git worktree remove, both with \
                 its old path (what was staged there goes with it), check the branch out in a \
                 worktree and merge there"
            }
            Holder::Unanswered => {
                "by hand, in the worktree that holds the workspace branch: git does not find it at \
                 the path it has recorded, which git worktree list shows (if it was moved, run git \
                 worktree repair with its new path)"
            }
            Holder::Rebasing => {
                "by hand, once the rebase that holds the workspace branch is finished or aborted \
                 (git worktree list shows its worktree with a detached HEAD): then merge in a \
                 worktree where the branch is checked out"
            }
            Holder::Bisecting => {
                "by hand, once the bisect that holds the workspace branch is ended with git bisect \
                 reset (git worktree list shows its worktree with a detached HEAD): then merge in \
                 a worktree where the branch is checked out"
            }
        }
    }
}

/// The merge `settings` call for, with the worktree to run it in. Without one
/// there is no command, since the preview is no place to refuse it.
fn merge_first(repo: &Repo, git: &Git, settings: &InitSettings) -> Result<Merge, git::Error> {
    Ok(Merge {
        target: settings.integration.full_ref.clone(),
        holder: holder(
            repo,
            git,
            &crate::sync::branch_ref(&settings.workspace_branch),
        )?,
    })
}

/// Where `workspace`, a full ref, is checked out, from one `git worktree list`
/// child and what is at the path it names now.
fn holder(repo: &Repo, git: &Git, workspace: &[u8]) -> Result<Holder, git::Error> {
    let (mut holders, others): (Vec<_>, Vec<_>) = repo
        .worktree_list(git)?
        .into_iter()
        .partition(|entry| entry.branch.as_deref() == Some(workspace));
    let only = match (holders.pop(), holders.is_empty()) {
        (Some(only), true) => only,
        (Some(_), false) => return Ok(Holder::Nowhere),
        (None, _) => return Ok(paused_holder(repo, git, workspace, &others)),
    };
    // git, too, takes a worktree without its `.git` for gone. The one init runs
    // in is there, though GIT_WORK_TREE can give it without one.
    let here = repo.worktree() == Some(only.path.as_path());
    let gone = |path: &Path| {
        // Any other failure, such as a directory that may not be read, does not
        // say that it is gone.
        path.symlink_metadata()
            .is_err_and(|err| matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory))
    };
    if !here && gone(&only.path.join(".git")) {
        let locked = only.locked;
        return Ok(if gone(&only.path) {
            Holder::Missing { locked }
        } else {
            Holder::Unlinked { locked }
        });
    }
    Ok(match repo.is_worktree_on(git, &only.path, workspace) {
        Ok(Some(true)) => Holder::At(only.path),
        // It left the branch since the listing.
        Ok(Some(false)) => Holder::Nowhere,
        // git cannot even be started in a directory that may not be read.
        Ok(None) | Err(git::Error::Io { .. }) => Holder::Unanswered,
        Err(err) => return Err(err),
    })
}

/// The rebase or bisect in one of `entries` that detached HEAD from
/// `workspace`, a full ref: git lists no branch there and still checks it out
/// nowhere else. A worktree that cannot be asked is passed over, since it is
/// no part of what init does.
fn paused_holder(
    repo: &Repo,
    git: &Git,
    workspace: &[u8],
    entries: &[git::WorktreeEntry],
) -> Holder {
    let detached = entries
        .iter()
        .filter(|entry| entry.branch.is_none() && entry.path.join(".git").exists());
    for entry in detached {
        match repo.paused_branch(git, &entry.path) {
            Ok(git::Paused::Rebase(branch)) if branch == workspace => return Holder::Rebasing,
            Ok(git::Paused::Bisect(branch)) if branch == workspace => return Holder::Bisecting,
            _ => {}
        }
    }
    Holder::Nowhere
}

/// `wsx init --apply` with `request`'s value flags in argv order, for a
/// ready preview (D-17): `--dry-run` is left out, since `--apply` cannot
/// be combined with it; `None` when a value has no shell form.
fn apply_command(request: &Request) -> Option<String> {
    let mut command = format!("wsx init {}", crate::cli::commands::APPLY_FLAG);
    for (flag, value) in &request.flags {
        command.push_str(&format!(" {flag} {}", shell_path(value)?));
    }
    Some(command)
}

/// `wsx init` with `request`'s value flags in argv order, then
/// `--dry-run` when given, then each suggestion in difference order; `None`
/// when a value has no shell form.
fn next_command(request: &Request, unclassified: &[&Difference]) -> Option<String> {
    let mut command = String::from("wsx init");
    for (flag, value) in &request.flags {
        command.push_str(&format!(" {flag} {}", shell_path(value)?));
    }
    if request.dry_run {
        command.push_str(&format!(" {}", crate::cli::commands::DRY_RUN_FLAG));
    }
    for difference in unclassified {
        command.push(' ');
        command.push_str(difference.suggestion.as_deref()?);
    }
    Some(command)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use proptest::test_runner::{Config, TestRunner};

    use super::{
        Classification, Difference, Leftover, Request, Status, apply_command, next_command,
        remote_prefixed_base_ref, suggestion,
    };
    use crate::git::testing::{self, Scratch, git_ok, sh_invocations};
    use crate::git::{self, Git, Repo};
    use crate::model;

    /// A name with a marker, as `git::MARKED_NAME` gives it, or a plain one.
    fn names() -> impl Strategy<Value = String> {
        prop_oneof![git::MARKED_NAME, Just("feature/x".to_owned())]
    }

    proptest! {
        #![proptest_config(Config { cases: 96, failure_persistence: None, ..Config::default() })]

        /// #140, D-41: whatever a flag's value and an undeclared path are, each
        /// on its own, the
        /// command the preview gives as `next`, with `--apply` or without,
        /// is one `/bin/sh` reads as exactly `wsx init` with those values, and
        /// it is not given at all when a value has no shell form.
        #[test]
        fn no_next_command_holds_an_unsafe_value(
            name in names(),
            path in names(),
            dry_run in any::<bool>(),
            added in any::<bool>(),
        ) {
            let (raw, path) = (name.as_bytes(), path.as_bytes());
            let request = Request {
                flags: vec![("--workspace", raw.to_vec()), ("--base-remote", raw.to_vec())],
                dry_run,
                ..Request::default()
            };
            let status = if added { Status::Added } else { Status::Modified };
            let difference = Difference {
                path: path.to_vec(),
                status,
                classification: Classification::Unclassified,
                // The one production prints.
                suggestion: suggestion(status, path),
            };
            let word = |text: &str| text.as_bytes().to_vec();
            let flags = [word("--workspace"), raw.to_vec(), word("--base-remote"), raw.to_vec()];
            let mut apply = vec![word("wsx"), word("init"), word("--apply")];
            apply.extend(flags.clone());
            let mut next = vec![word("wsx"), word("init")];
            next.extend(flags);
            if dry_run {
                next.push(word("--dry-run"));
            }
            next.extend([word(if added { "--only" } else { "--modified" }), path.to_vec()]);
            // The flag values and the path each need a shell form of their own.
            let value = git::shell_path(raw).is_some();
            let both = value && git::shell_path(path).is_some();
            let commands = [
                (apply_command(&request), apply, value),
                (next_command(&request, &[&difference]), next, both),
            ];
            for (command, meant, formed) in commands {
                match (formed, command) {
                    (false, command) => prop_assert_eq!(command, None, "no shell form"),
                    (true, None) => prop_assert!(false, "no command for {:?}", name),
                    (true, Some(command)) => {
                        prop_assert_eq!(sh_invocations(&command), vec![meant], "{}", command);
                    }
                }
            }
        }
    }

    /// #140, D-41: the hint for a `--base-ref` value with its remote in
    /// front names the refs and the two flag values as shell words, whatever
    /// the remote is called, and is not given for a remote no shell word
    /// carries. Each case defines the remote and its branch in a repository
    /// of its own. Control: a remote that is not defined gets no hint.
    #[test]
    fn the_base_ref_hint_holds_no_unsafe_name() {
        if testing::rerun_scrubbed() {
            return;
        }
        // Bytes a ref name may hold, shell syntax among them.
        let remotes = prop_oneof![
            "-?zq[!\"#$%&'()+,.;<=>@_`{|}-]{0,8}qz",
            Just("fork".to_owned()),
        ];
        let config = Config {
            cases: 32,
            failure_persistence: None,
            ..Config::default()
        };
        let hints = std::cell::Cell::new(0);
        let outcome = TestRunner::new(config).run(&remotes, |remote| {
            let raw = remote.as_bytes();
            let value = [raw, b"/develop"].concat();
            let full = [b"refs/remotes/".as_slice(), &value].concat();
            prop_assume!(git::check_full_ref_name(&full).is_ok());
            let scratch = Scratch::new("base-ref-hint").expect("scratch");
            let work = scratch.root.join("work");
            std::fs::create_dir(&work).expect("create the repository's directory");
            git_ok(&scratch, &work, ["init", "-q", "-b", "main"]).expect("git init");
            let commit = ["commit", "-q", "--allow-empty", "-m", "one"];
            git_ok(&scratch, &work, commit).expect("a commit");
            let err = model::Error::BaseRefMissing {
                value: value.clone(),
                tried: [b"refs/heads/".as_slice(), &value].concat(),
                remote: None,
            };
            let hint = |defined: bool| {
                let repo = Repo::discover(&work).expect("discover");
                let git = Git::for_repo(scratch.env.clone(), &repo);
                let hint = remote_prefixed_base_ref(&repo, &git, &value, &err);
                (defined, hint.map(|problem| problem.0))
            };
            let full_text = String::from_utf8_lossy(&full).into_owned();
            git_ok(&scratch, &work, ["update-ref", &full_text, "HEAD"]).expect("the branch");
            prop_assert_eq!(hint(false), (false, None), "control: no such remote");
            let key = format!("remote.{remote}.url");
            git_ok(&scratch, &work, ["config", "--local", &key, "/nowhere"]).expect("the remote");
            let (_, hint) = hint(true);
            let Some(_) = git::shell_word(raw) else {
                prop_assert_eq!(hint, None, "{:?} has no shell word", remote);
                return Ok(());
            };
            let text = hint.expect("a hint for a remote with a shell word");
            prop_assert_eq!(git::unsafe_command_word(&text, raw), None, "{}", text);
            let (_, rest) = text.split_once(": ").expect("the colon");
            // No name here holds a space, so the words are the pieces.
            let pieces: Vec<&str> = rest.split(' ').collect();
            prop_assert_eq!(pieces.len(), 12, "{}", text);
            let line = format!(
                "wsx {} {} {} {} {} {}",
                pieces[0], pieces[5], pieces[8], pieces[9], pieces[10], pieces[11]
            );
            let word = |text: &str| text.as_bytes().to_vec();
            let meant = vec![
                word("wsx"),
                [b"refs/heads/".as_slice(), &value].concat(),
                full.clone(),
                word("--base-remote"),
                raw.to_vec(),
                word("--base-ref"),
                word("develop"),
            ];
            prop_assert_eq!(sh_invocations(&line), vec![meant], "{}", text);
            hints.set(hints.get() + 1);
            Ok(())
        });
        outcome.unwrap_or_else(|err| panic!("{err}"));
        let hints = hints.get();
        assert!(hints > 8, "control: only {hints} cases gave a hint");
    }

    #[test]
    fn tracked_manifest_rollback_reports_untouched_paths() {
        let message = Leftover::TrackedManifest.message();
        assert_eq!(
            message,
            "the current checkout tracks .wsx.conf, so rollback left the manifest path and index untouched"
        );
    }
}
