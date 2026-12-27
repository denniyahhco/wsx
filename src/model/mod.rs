//! The repository model: the one resolved view of a repository that every
//! wsx command reads. It names the workspace branch and its tip, the
//! integration branch, the base and push remotes, and the personal-path list
//! read from `.wsx.conf` at the workspace tip in the object database.
//!
//! No gix type appears here: every read goes through `crate::git`, and paths
//! and names are raw bytes.
//!
//! Every refusal names its cause and the fix: an `Error` renders a message a
//! user can act on without reading wsx's source.

pub mod manifest;

use std::collections::BTreeSet;
use std::fmt;

use crate::git::{
    self, ConfigRead, Git, ObjectId, RefRecord, Repo, RootEntry, ShellWord, TipObjects,
};

use manifest::{EntryKind, Manifest, ParseError, Problem, covers};

/// The local config key that makes a repository configured (D-15).
pub const SOURCE_BRANCH: &str = "wsx.sourceBranch";

/// The local config key naming the remote shared branches are read from
/// (D-02).
pub const BASE_REMOTE: &str = "wsx.baseRemote";

/// The local config key naming the remote PR branches are pushed to (D-02).
pub const PUSH_REMOTE: &str = "wsx.pushRemote";

/// The local config key naming the integration branch outright, a bare
/// branch name on the base remote, with no fallback to the chain (D-08).
pub const BASE_REF: &str = "wsx.baseRef";

/// The remote a base or push remote defaults to when its key is unset (D-02).
pub const DEFAULT_REMOTE: &[u8] = b"origin";

/// The local config key naming the directory feature worktrees live in,
/// relative to the worktree root (D-20).
pub const WORKTREE_DIR: &str = "wsx.worktreeDir";

/// The worktree directory when `wsx.worktreeDir` is unset (D-20).
pub const DEFAULT_WORKTREE_DIR: &[u8] = b".worktrees";

/// The manifest's name in the workspace tip's root tree.
pub const MANIFEST_NAME: &[u8] = b".wsx.conf";

/// The local config key listing the branches a direct commit is refused on
/// (GUARD-05): one bare branch name per record, or one empty assignment to
/// protect none.
pub const PROTECTED_BRANCHES: &str = git::PROTECTED_BRANCHES;

/// Why `wsx.protectedBranches` cannot be read as a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectedListProblem {
    /// A record written with no `=`, git's boolean form, which names no branch.
    Valueless,
    /// More than one empty assignment.
    RepeatedEmpty,
    /// An empty assignment beside branch names.
    MixedEmpty,
}

/// Why an existing cut record cannot be read (`Error::CutRecordInvalid`).
#[derive(Debug)]
pub enum CutRecordProblem {
    /// git could not read the ref or its object: broken ref text, an object
    /// missing locally, a failed child.
    Unreadable(git::Error),
    /// The record ref is symbolic, naming this ref, which may not exist.
    Symbolic(Vec<u8>),
    /// The object the record names is not in the repository.
    Missing,
    /// The object the record names is not a blob.
    NotABlob,
    /// The blob is not a version 1 record: this line is malformed.
    Malformed(usize),
    /// The blob is a record of this version, which this wsx cannot read.
    UnknownVersion(Vec<u8>),
    /// The name is no record but a symbolic link to a directory. git reads the
    /// refs behind it and leaves out a corrupt one, which wsx would not see.
    LinkedDirectory,
}

impl fmt::Display for CutRecordProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CutRecordProblem::Unreadable(err) => {
                f.write_str("cannot be read: ")?;
                fmt::Display::fmt(err, f)
            }
            CutRecordProblem::Symbolic(target) => {
                write!(
                    f,
                    "is a symbolic ref naming {}, not a record",
                    shown(target)
                )
            }
            CutRecordProblem::Missing => {
                write!(f, "names an object this repository does not have")
            }
            CutRecordProblem::NotABlob => write!(f, "names an object that is not a record blob"),
            CutRecordProblem::Malformed(line) => {
                write!(f, "is not a valid record (line {line} is malformed)")
            }
            CutRecordProblem::LinkedDirectory => write!(f, "is a symbolic link to a directory"),
            CutRecordProblem::UnknownVersion(version) => write!(
                f,
                "is a record of version {}, which this wsx cannot read",
                shown(version)
            ),
        }
    }
}

/// The branch shared work is integrated on, and the commit it was read at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Integration {
    /// The bare branch name, such as `develop`.
    pub branch: Vec<u8>,
    /// The full ref it was read from, such as `refs/remotes/origin/develop`.
    pub full_ref: Vec<u8>,
    /// The commit that ref held when the model was resolved.
    pub tip: ObjectId,
}

/// A resolved repository: every answer a command needs, read once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The commit `refs/heads/<workspace_branch>` held; the manifest was
    /// read from this commit's tree.
    pub workspace_tip: ObjectId,
    /// The integration branch.
    pub integration: Integration,
    /// The remote shared branches are read from, or `None` (D-04).
    pub base_remote: Option<Vec<u8>>,
    /// The remote PR branches are pushed to, or `None` (D-04).
    pub push_remote: Option<Vec<u8>>,
    /// The directory feature worktrees live in, relative to the worktree root.
    pub worktree_dir: Vec<u8>,
    /// The manifest at the workspace tip.
    pub manifest: Manifest,
}

/// What `resolve` found: a configured repository, or one that is not
/// configured, with the model wsx could infer for it or why it could not.
#[derive(Debug)]
pub enum RepoModel {
    /// Local config sets `wsx.sourceBranch`, and the model resolved.
    Configured(Box<Model>),
    /// Local config does not set `wsx.sourceBranch` (D-15, D-16).
    NotConfigured {
        /// The model from the one inferred workspace branch, or why there is
        /// none.
        inferred: Result<Box<Model>, Error>,
    },
}

impl RepoModel {
    /// The model for a command that needs a workspace branch: the
    /// configured one, or the inferred one in a repository that is not
    /// configured (D-15, D-16).
    ///
    /// A manifest that is missing, not a blob, unreadable or invalid on the
    /// inferred branch is `Error::NotConfigured` with that failure as its
    /// reason, which renders the failure and says run `wsx init` (D-16). So
    /// is a refusal of the replace refs (`git::Error::is_replacement_refusal`),
    /// which stops a configured repository (D-22) and leaves one with no key
    /// not configured. A tree a partial clone lacks passes through
    /// (`git::Error::PartialCloneTreesMissing`): the manifest may be in it, so
    /// wsx cannot say that there is none (D-16 as amended).
    /// Every other error passes through unchanged, so zero or several
    /// candidates stay the list `Error::WorkspaceCandidates` renders
    /// (D-21). Whether a repository is configured is read from the variant,
    /// not from this: a caller that must tell the states apart, such as the
    /// push guard, matches on `RepoModel`.
    pub fn require(self) -> Result<Box<Model>, Error> {
        match self {
            RepoModel::Configured(model) => Ok(model),
            RepoModel::NotConfigured { inferred } => inferred.map_err(|err| match err {
                err @ (Error::ManifestMissing { .. }
                | Error::ManifestNotABlob { .. }
                | Error::ManifestUnreadable { .. }
                | Error::ManifestInvalid { .. }) => Error::NotConfigured {
                    reason: Box::new(err),
                },
                Error::Git(inner) if inner.is_replacement_refusal() => Error::NotConfigured {
                    reason: Box::new(Error::Git(inner)),
                },
                other => other,
            }),
        }
    }
}

/// Why the model could not be resolved.
#[derive(Debug)]
#[cfg_attr(test, derive(strum::EnumCount))]
pub enum Error {
    /// Returned when a read in the git layer fails.
    Git(git::Error),
    /// Returned when local config sets `key` more than once.
    KeyRepeated {
        key: &'static str,
        values: Vec<Vec<u8>>,
    },
    /// Returned when local config sets `key` to an empty value.
    KeyEmpty { key: &'static str },
    /// Returned when `key`'s value is not a valid branch name.
    NotABranchName { key: &'static str, value: Vec<u8> },
    /// Returned when `wsx.protectedBranches` is not a list of branch names or
    /// one empty assignment.
    ProtectedBranchesInvalid { problem: ProtectedListProblem },
    /// Returned when the base remote `remote`'s cached HEAD `full_ref` does
    /// not name one of that remote's branches: `target` is the ref it names,
    /// `None` when it holds an object id.
    RemoteDefaultInvalid {
        remote: Vec<u8>,
        full_ref: Vec<u8>,
        target: Option<Vec<u8>>,
    },
    /// Returned when the cut record `record_ref` of `branch` exists but
    /// cannot be read as a record, so whether the branch is a PR branch
    /// `wsx cut` made is unknown.
    CutRecordInvalid {
        branch: Vec<u8>,
        record_ref: Vec<u8>,
        problem: Box<CutRecordProblem>,
    },
    /// Returned when HEAD is symbolic but names `target`, which is not a
    /// local branch, so no branch rule can be applied to the commit.
    HeadNotABranch { target: Vec<u8> },
    /// Returned when `key` names a remote this repository does not define.
    NoSuchRemote { key: &'static str, remote: Vec<u8> },
    /// Returned when the ref `tried`, which `wsx.baseRef = value` names, is absent.
    /// `remote` is the base remote the bare name was resolved on, `None` for
    /// a local integration branch.
    BaseRefMissing {
        value: Vec<u8>,
        tried: Vec<u8>,
        remote: Option<Vec<u8>>,
    },
    /// Returned when no ref in `tried` names an integration branch.
    NoIntegrationBranch {
        remote: Option<Vec<u8>>,
        tried: Vec<Vec<u8>>,
    },
    /// Returned when the integration ref `full_ref` is symbolic, naming `target`.
    IntegrationRefSymbolic { full_ref: Vec<u8>, target: Vec<u8> },
    /// Returned when `refs/heads/<branch>` for `wsx.sourceBranch` does not exist.
    WorkspaceBranchMissing { branch: Vec<u8> },
    /// Returned when the workspace branch `branch` is also the integration
    /// branch, whose ref is `integration_ref`: sync would merge a branch into
    /// itself, check would diff it against itself, and the guard's exemption
    /// for the workspace branch would cover the integration branch.
    WorkspaceIsIntegration {
        branch: Vec<u8>,
        integration_ref: Vec<u8>,
    },
    /// Returned when `wsx init`'s workspace branch `branch` is one the commit
    /// guard protects (`protected_set`): `listed` when `wsx.protectedBranches`
    /// names it, otherwise it is a default member, the base remote's default
    /// branch. Init never writes a shared branch.
    WorkspaceProtected { branch: Vec<u8>, listed: bool },
    /// Returned when `wsx.protectedBranches` is unset, the base remote
    /// `remote`'s default branch is unknown, and `wsx init`'s workspace
    /// branch `branch` may be it, which init cannot rule out. Init never
    /// writes a shared branch. `named_by_head` when
    /// `refs/remotes/<remote>/HEAD` is symbolic and names
    /// `refs/remotes/<remote>/<branch>`, which does not exist (D-36);
    /// otherwise `refs/remotes/<remote>/<branch>` exists and the HEAD is
    /// absent or names another missing branch (D-35).
    WorkspaceMayBeDefault {
        branch: Vec<u8>,
        remote: Vec<u8>,
        named_by_head: bool,
    },
    /// Returned when `wsx.sourceBranch` is unset and not exactly one branch qualifies.
    WorkspaceCandidates { candidates: Vec<Vec<u8>> },
    /// Returned when the tip of `branch` has no `.wsx.conf`.
    ManifestMissing { branch: Vec<u8> },
    /// Returned when `.wsx.conf` at the tip of `branch` is a `kind`, not a blob.
    ManifestNotABlob { branch: Vec<u8>, kind: &'static str },
    /// Returned when reading `.wsx.conf` at the tip of `branch` fails.
    ManifestUnreadable { branch: Vec<u8>, source: git::Error },
    /// Returned when `.wsx.conf` at the tip of `branch` does not parse.
    ManifestInvalid { branch: Vec<u8>, source: ParseError },
    /// Returned when `wsx.worktreeDir`'s value cannot name a directory in a tree.
    WorktreeDirInvalid { value: Vec<u8>, problem: Problem },
    /// Returned when a command needs a model and the repository is not configured.
    NotConfigured { reason: Box<Error> },
    /// Returned when a push needs its range bounded by
    /// `<base-remote>/<integration>` and the model has no base remote, so its
    /// integration branch is the local `full_ref` (finding 6, D-11). Only the
    /// guard returns it, and only for a push with a checked ref.
    NoBaseRemote { full_ref: Vec<u8> },
}

impl Error {
    /// Whether this is the integration ref missing, `BaseRefMissing` or
    /// `NoIntegrationBranch`, and nothing else: the one resolve error the
    /// guard holds until a checked ref needs the range bound (D-10, D-11), so
    /// a symbolic integration ref and every config error still refuse before
    /// stdin.
    pub fn is_missing_integration(&self) -> bool {
        matches!(
            self,
            Error::BaseRefMissing { .. } | Error::NoIntegrationBranch { .. }
        )
    }

    /// The integration ref `branch` names when this is a missing
    /// integration ref (`is_missing_integration`) and `branch` is a rung it
    /// tried, else `None`. `build` refuses the workspace branch as the
    /// integration branch only once the rung is read, so a guard holding this
    /// error asks here before it exempts the workspace branch: a branch named
    /// like a missing rung may be the integration branch itself.
    pub fn missing_rung(&self, branch: &[u8]) -> Option<Vec<u8>> {
        let (remote, tried) = match self {
            Error::BaseRefMissing { remote, tried, .. } => (remote, std::slice::from_ref(tried)),
            Error::NoIntegrationBranch { remote, tried } => (remote, tried.as_slice()),
            _ => return None,
        };
        let rung = [rung_prefix(remote.as_deref()).as_slice(), branch].concat();
        tried.contains(&rung).then_some(rung)
    }
}

impl From<git::Error> for Error {
    fn from(err: git::Error) -> Error {
        Error::Git(err)
    }
}

/// `bytes` for prose in a message: git's C-style quoting, so a control byte
/// from a blob or a config value never reaches the terminal raw.
fn shown(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&git::c_quote(bytes)).into_owned()
}

/// `bytes` as an argument in a command line a message prints for the user to
/// paste: `shell_word`'s form, or `placeholder` when no shell quoting can
/// carry the bytes. Display quoting would leave a command substitution held
/// in a ref name live. `None` for a name git would read as an option
/// (`git::reads_as_option`): the message then prints no command for it and
/// says in prose what to do (`NO_COMMAND`; D-36, issue #140).
fn command_word(bytes: &[u8], placeholder: &'static str) -> Option<ShellWord> {
    if git::reads_as_option(bytes) {
        return None;
    }
    Some(git::shell_word(bytes).unwrap_or_else(|| ShellWord::placeholder(placeholder)))
}

/// `command_word` for a full ref name, which starts with `refs/` wherever
/// wsx builds one, so the placeholder also stands for a name that is none.
fn ref_word(full_ref: &[u8], placeholder: &'static str) -> ShellWord {
    command_word(full_ref, placeholder).unwrap_or_else(|| ShellWord::placeholder(placeholder))
}

/// Why a message prints no command for a remote or a branch.
const NO_COMMAND: &str =
    "its name starts with -, which git would read as an option, so wsx prints no command for it";

/// `items` for a message, each `shown`, `, `-separated.
pub(crate) fn listed(items: &[Vec<u8>]) -> String {
    items
        .iter()
        .map(|item| shown(item))
        .collect::<Vec<_>>()
        .join(", ")
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Git(err) => fmt::Display::fmt(err, f),
            Error::KeyRepeated { key, values } => write!(
                f,
                "{key} is set {} times in this repository's config ({}); it must be set once.\n\
                 To keep one value, run:\n\
                 \tgit config --local --replace-all {key} <value>",
                values.len(),
                listed(values)
            ),
            Error::KeyEmpty { key } => write!(
                f,
                "{key} is set but empty in this repository's config.\n\
                 Set it or remove it:\n\
                 \tgit config --local {key} <value>\n\
                 \tgit config --local --unset {key}"
            ),
            Error::NotABranchName { key, value } => {
                write!(f, "{key} = {} is not a valid branch name", shown(value))
            }
            Error::ProtectedBranchesInvalid { problem } => {
                let what = match problem {
                    ProtectedListProblem::Valueless => {
                        "is written without a value (a line with no `=`), which names no branch"
                    }
                    ProtectedListProblem::RepeatedEmpty => "is set empty more than once",
                    ProtectedListProblem::MixedEmpty => "mixes an empty value with branch names",
                };
                write!(
                    f,
                    "{PROTECTED_BRANCHES} {what} in this repository's config.\n\
                     List one branch name per record, or set it empty once to protect no branch:\n\
                     \tgit config --local --replace-all {PROTECTED_BRANCHES} <branch>\n\
                     \tgit config --local --add {PROTECTED_BRANCHES} <branch>\n\
                     \tgit config --local --replace-all {PROTECTED_BRANCHES} ''"
                )
            }
            Error::RemoteDefaultInvalid {
                remote,
                full_ref,
                target,
            } => {
                let holds = match target {
                    Some(target) => format!("names {}", shown(target)),
                    None => "holds an object id".to_owned(),
                };
                writeln!(
                    f,
                    "{} {holds}, not a branch of the remote {}, so wsx cannot tell which \
                     branch is that remote's default, and refuses rather than guess.",
                    shown(full_ref),
                    shown(remote),
                )?;
                match command_word(remote, "<remote>") {
                    Some(remote) => write!(
                        f,
                        "Point it at the remote's default branch:\n\
                         \tgit remote set-head {remote} --auto"
                    ),
                    None => write!(
                        f,
                        "Point it at the remote's default branch by hand: {NO_COMMAND}."
                    ),
                }
            }
            Error::CutRecordInvalid {
                record_ref,
                problem,
                ..
            } if matches!(**problem, CutRecordProblem::LinkedDirectory) => write!(
                f,
                "{} {problem}, so wsx cannot tell which cut records are behind it, and refuses \
                 rather than guess.\n\
                 In the repository's common git directory, replace the link with the directory it \
                 names, or remove the link if the records behind it are not this repository's.",
                shown(record_ref)
            ),
            Error::CutRecordInvalid {
                branch,
                record_ref,
                problem,
            } => {
                // The problem ends inside a sentence, so no line of it can be a
                // command to paste.
                let problem = if f.alternate() {
                    format!("{problem:#}")
                } else {
                    git::relayed(&problem.to_string())
                };
                write!(
                    f,
                    "the cut record {} {problem}, so wsx cannot tell whether {} is a PR branch \
                     `wsx cut` made, and refuses rather than guess.\n\
                     Inspect it:\n\
                     \tgit cat-file -p {}\n\
                     If {} is not a PR branch, remove the record:\n\
                     \tgit update-ref -d --no-deref {}\n",
                    shown(record_ref),
                    shown(branch),
                    ref_word(record_ref, "<record ref>"),
                    shown(branch),
                    ref_word(record_ref, "<record ref>"),
                )?;
                match command_word(branch, "<branch>") {
                    Some(branch) => write!(
                        f,
                        "If it is, cut it again from its source branch:\n\
                         \twsx cut --force {branch}"
                    ),
                    None => write!(
                        f,
                        "If it is, cut it again from its source branch with wsx cut --force and \
                         the branch, by hand: {NO_COMMAND}."
                    ),
                }
            }
            Error::HeadNotABranch { target } => write!(
                f,
                "HEAD names {}, which is not a local branch, so wsx cannot tell which \
                 branch the commit goes on.\n\
                 Switch to a branch first:\n\
                 \tgit switch <branch>",
                shown(target)
            ),
            Error::NoSuchRemote { key, remote } => {
                writeln!(
                    f,
                    "{key} names the remote {}, which this repository does not define.",
                    shown(remote)
                )?;
                match command_word(remote, "<remote>") {
                    Some(remote) => write!(
                        f,
                        "Add it, or change the key:\n\
                         \tgit remote add {remote} <url>\n\
                         \tgit config --local {key} <remote>"
                    ),
                    None => write!(
                        f,
                        "Change the key, or add the remote by hand ({NO_COMMAND}):\n\
                         \tgit config --local {key} <remote>"
                    ),
                }
            }
            Error::BaseRefMissing {
                value,
                tried,
                remote,
            } => {
                write!(
                    f,
                    "wsx.baseRef = {}, but {} does not exist, and wsx does not fall back to another branch.\n\
                     wsx.baseRef is a bare branch name resolved on the base remote \
                     (wsx.baseRemote, default origin), so origin/develop means a branch literally named that.",
                    shown(value),
                    shown(tried)
                )?;
                match remote.as_deref().map(|remote| command_word(remote, "<remote>")) {
                    Some(Some(remote)) => write!(
                        f,
                        "\nIf the branch exists there, fetch it:\n\
                         \tgit fetch {remote}"
                    ),
                    Some(None) => write!(
                        f,
                        "\nIf the branch exists there, fetch the remote by hand: {NO_COMMAND}."
                    ),
                    None => Ok(()),
                }
            }
            Error::NoIntegrationBranch { remote, tried } => {
                writeln!(
                    f,
                    "no integration branch: none of {} names an integration branch.",
                    listed(tried)
                )?;
                match remote.as_deref().map(|remote| command_word(remote, "<remote>")) {
                    Some(Some(remote)) => write!(
                        f,
                        "Fix it with one of:\n\
                         \tgit fetch {remote}\n\
                         \tgit remote set-head {remote} --auto\n\
                         \tgit config --local wsx.baseRef <branch>"
                    ),
                    Some(None) => write!(
                        f,
                        "Fetch the remote or set its default branch by hand ({NO_COMMAND}), or \
                         name the branch with:\n\
                         \tgit config --local wsx.baseRef <branch>"
                    ),
                    None => f.write_str(
                        "Name it with:\n\
                         \tgit config --local wsx.baseRef <branch>",
                    ),
                }
            }
            Error::IntegrationRefSymbolic { full_ref, target } => write!(
                f,
                "{} is a symbolic ref to {}, so it could move the base away from where the \
                 integration branch lives; wsx reads the base only from a ref that holds a commit.\n\
                 Remove it, or name the branch to use:\n\
                 \tgit update-ref --no-deref -d {}\n\
                 \tgit config --local wsx.baseRef <branch>",
                shown(full_ref),
                shown(target),
                ref_word(full_ref, "<ref>")
            ),
            Error::WorkspaceBranchMissing { branch } => write!(
                f,
                "wsx.sourceBranch = {branch}, but refs/heads/{branch} does not exist in this repository.\n\
                 Create or fetch the branch, or change wsx.sourceBranch.",
                branch = shown(branch)
            ),
            Error::WorkspaceIsIntegration {
                branch,
                integration_ref,
            } => write!(
                f,
                "the workspace branch {} is also the integration branch ({}); wsx needs them to be \
                 different branches.\n\
                 Name another workspace branch or another integration branch:\n\
                 \tgit config --local wsx.sourceBranch <branch>\n\
                 \tgit config --local wsx.baseRef <branch>",
                shown(branch),
                shown(integration_ref)
            ),
            Error::WorkspaceProtected { branch, listed } => write!(
                f,
                "the workspace branch {} is a branch the commit guard protects ({}); wsx init \
                 writes only a personal workspace branch, never a shared one.\n\
                 Pass another --workspace, or change wsx.protectedBranches.",
                shown(branch),
                if *listed {
                    "it is listed in wsx.protectedBranches"
                } else {
                    "wsx.protectedBranches is unset, so the integration branch and the base \
                     remote's default branch are protected"
                }
            ),
            Error::WorkspaceMayBeDefault {
                branch,
                remote,
                named_by_head,
            } => {
                // The remote is rendered three ways: display quoting in the
                // prose, inside each full ref quoted as one unit, and as a
                // shell word in the command.
                let prefix = rung_prefix(Some(remote));
                let head = shown(&[prefix.as_slice(), b"HEAD"].concat());
                let (branch_shown, remote_shown) = (shown(branch), shown(remote));
                if *named_by_head {
                    let full_ref = shown(&[prefix.as_slice(), branch.as_slice()].concat());
                    write!(
                        f,
                        "the workspace branch {branch_shown} may be the base remote \
                         {remote_shown}'s shared default branch, which wsx init never writes: \
                         {head} names {full_ref}, which does not exist, and \
                         wsx.protectedBranches is unset."
                    )?;
                } else {
                    write!(
                        f,
                        "the workspace branch {branch_shown} also exists on the base remote \
                         {remote_shown}, whose default branch is unknown because {head} is \
                         missing or names no existing branch, and wsx.protectedBranches is \
                         unset, so it may be the remote's shared default branch, which wsx init \
                         never writes."
                    )?;
                }
                let set_head = match command_word(remote, "<remote>") {
                    Some(remote) => format!("Run git remote set-head {remote} --auto"),
                    None => format!("Set the remote's default branch by hand ({NO_COMMAND})"),
                };
                write!(
                    f,
                    "\n{set_head}, or set wsx.protectedBranches to \
                     list the remote's default branch (the list replaces the default protected \
                     branches, so name every branch to protect), then run wsx init again; or \
                     pass another --workspace."
                )
            }
            Error::WorkspaceCandidates { candidates } if candidates.is_empty() => f.write_str(
                "no workspace branch: wsx.sourceBranch is not set and there is no local workspace/* or personal/* branch.\n\
                 Run wsx init.",
            ),
            Error::WorkspaceCandidates { candidates } => write!(
                f,
                "cannot choose a workspace branch: wsx.sourceBranch is not set and several branches qualify: {}.\n\
                 Name one with:\n\
                 \tgit config --local wsx.sourceBranch <branch>",
                listed(candidates)
            ),
            Error::ManifestMissing { branch } => write!(
                f,
                "{branch} has no .wsx.conf at its tip, so wsx cannot tell which paths are personal.\n\
                 Commit one on {branch}, or run wsx init.",
                branch = shown(branch)
            ),
            Error::ManifestNotABlob { branch, kind } => write!(
                f,
                ".wsx.conf at the tip of {} is a {kind}, not a regular file, \
                 so wsx cannot read it as a manifest.",
                shown(branch)
            ),
            Error::ManifestUnreadable { branch, source } => {
                write!(
                    f,
                    ".wsx.conf at the tip of {} cannot be read: ",
                    shown(branch)
                )?;
                fmt::Display::fmt(source, f)
            }
            Error::ManifestInvalid { branch, source } => {
                write!(f, ".wsx.conf at the tip of {}: {source}", shown(branch))
            }
            Error::WorktreeDirInvalid { value, problem } => write!(
                f,
                "wsx.worktreeDir = {} cannot name a directory in a git tree: {problem}",
                shown(value)
            ),
            Error::NotConfigured { reason } => {
                f.write_str("this repository is not configured for wsx: ")?;
                fmt::Display::fmt(reason.as_ref(), f)?;
                f.write_str("\nRun wsx init.")
            }
            Error::NoBaseRemote { full_ref } => write!(
                f,
                "no base remote is set ({BASE_REMOTE} is unset and this repository defines no \
                 origin), so the integration branch is the local {}, and wsx cannot bound the push \
                 by <base-remote>/<integration>: commits only on the local branch would go \
                 unchecked.\n\
                 Set the base remote, then push again:\n\
                 \tgit config --local {BASE_REMOTE} <remote>",
                shown(full_ref)
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Resolves the model of `repo`. A branch with a record under
/// `NEW_RECORD_PREFIX` or `CUT_RECORD_PREFIX` is excluded from workspace
/// branch inference. With `wsx.sourceBranch` unset the records are read in one
/// listing, before any other read, and the recorded set is their names with
/// the prefix stripped; a record names its branch by short name only, so a
/// record without its branch changes no candidate (D-06). With
/// `wsx.sourceBranch` set no record is listed.
///
/// `Err` means exactly that the repository is configured and the model
/// fails closed; a repository that is not configured is a value. With
/// `wsx.sourceBranch` unset, the only candidate is inferred, and every
/// failure on the way, zero or several candidates included, stays in
/// `inferred` (D-15, D-16, D-21).
///
/// What a resolve reads, and when. It writes nothing to the repository.
/// Every ref comes from one `git for-each-ref` child (`Repo::list_refs`,
/// D-23, D-29): the workspace branch, or with `wsx.sourceBranch` unset the
/// two candidate prefixes and the records, and every integration rung, listed once and never
/// read by name. A pattern is a glob and a prefix, so each decision reads the
/// record whose name is exactly the ref it wants. A ref git does not list is
/// absent: a missing, corrupt or badly named ref (D-35), a dangling symbolic
/// ref (D-30), a fifo, a symlink git resolves only by name, a linked
/// worktree's private ref and a chain git does not resolve (D-29). Each tip
/// is peeled from the id that listing printed, so the ref checked is the ref
/// whose commit is used. The workspace tip, its manifest and the
/// integration tip come from one `git cat-file --batch` child
/// (`Repo::read_tips`, D-23) over the ids that listing printed, so
/// `workspace_tip` and the manifest always come from one commit
/// (`tip_read_stays_on_the_id_it_was_given` moves the branch between the
/// listing and the read). Each tip is a value its ref held when the listing
/// ran. `refuse_replace_refs` runs before the batch, the one object read;
/// git applies or ignores replace refs itself, so the guard stands for the
/// gix reads by id later phases make (D-24). Later reads in a command use
/// the ids recorded here.
///
/// A resolve aimed at wsx's own worktree spawns four git children:
/// `git --version` (once per helper), the config read, the listing and the
/// batch. With zero or several candidates `build` never runs, so there are
/// three; aimed at another worktree, `git rev-parse --local-env-vars` makes
/// one more (D-26, D-31).
///
/// Every `wsx.*` key and the remote list come from one `git config` child
/// run through `git` (`Repo::read_config`), read once here and handed down;
/// nothing in the model reads config any other way. Config that git itself
/// cannot read fails `resolve` with `Error::Git` even in a repository that
/// is not configured, since every git command fails there too. A listing
/// that fails is `Err` in a configured repository and stays in `inferred`
/// in one that is not.
pub fn resolve(repo: &Repo, git: &Git) -> Result<RepoModel, Error> {
    let config = repo.read_config(git)?;
    let source = single(&config, SOURCE_BRANCH)?;
    if let Some(branch) = &source
        // 03.1 D-04: after this check the branch is read only as the one
        // full ref `refs/heads/<branch>`, never through a DWIM ladder.
        && !git::is_branch_name(branch)
    {
        return Err(Error::NotABranchName {
            key: SOURCE_BRANCH,
            value: branch.clone(),
        });
    }
    let mut patterns = workspace_patterns(source.as_deref());
    patterns.extend(listed_rungs(&config));
    let listing = repo.list_refs(git, &patterns);
    match source {
        Some(branch) => Ok(RepoModel::Configured(Box::new(build(
            repo, git, &config, &listing?, branch,
        )?))),
        None => {
            let inferred = listing.map_err(Error::Git).and_then(|listing| {
                let mut names = candidates(&listing);
                if names.len() != 1 {
                    return Err(Error::WorkspaceCandidates { candidates: names });
                }
                build(repo, git, &config, &listing, names.remove(0))
            });
            Ok(RepoModel::NotConfigured {
                inferred: inferred.map(Box::new),
            })
        }
    }
}

/// What decides the guard's workspace exemption (D-09): the workspace
/// branch's short name and the push remote, read as `resolve` reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    /// The short name `wsx.sourceBranch` gives.
    pub workspace_branch: Vec<u8>,
    /// The push remote `wsx.pushRemote` names, else `origin` when this
    /// repository defines it.
    pub push_remote: Option<Vec<u8>>,
}

/// The exemption inputs of `repo` without a model, from one
/// `Repo::read_config` child: `Ok(None)` when `wsx.sourceBranch` is unset;
/// otherwise the branch, checked as `resolve` checks it
/// (`Error::NotABranchName`), and the push remote, read as `build` reads
/// it. Only the guard calls it, and only after `resolve` returned a missing
/// integration ref (`Error::is_missing_integration`), so a delete and the
/// workspace branch pushed to its push remote can still pass (D-10, D-11).
pub fn destination(repo: &Repo, git: &Git) -> Result<Option<Destination>, Error> {
    let config = repo.read_config(git)?;
    let Some(branch) = single(&config, SOURCE_BRANCH)? else {
        return Ok(None);
    };
    let workspace_branch = branch_name(SOURCE_BRANCH, branch)?;
    let push_remote = remote(&config, PUSH_REMOTE)?;
    Ok(Some(Destination {
        workspace_branch,
        push_remote,
    }))
}

/// The workspace branch `resolve` would read, without building a model:
/// `wsx.sourceBranch` when it is set and a valid branch name, `None` when it
/// is set but invalid, and otherwise the single candidate `resolve` would
/// infer from the same listing patterns, records included, else `None`. Sync
/// asks for it after `resolve` failed, so it can refuse a symbolic
/// workspace branch before reporting that failure.
pub fn workspace_branch(repo: &Repo, git: &Git) -> Result<Option<Vec<u8>>, Error> {
    let config = repo.read_config(git)?;
    if let Some(branch) = single(&config, SOURCE_BRANCH)? {
        return Ok(git::is_branch_name(&branch).then_some(branch));
    }
    let listing = repo.list_refs(git, &workspace_patterns(None))?;
    let mut names = candidates(&listing);
    Ok((names.len() == 1).then(|| names.remove(0)))
}

/// The prefixes a workspace-branch candidate is listed under, each with its
/// trailing slash, since a prefix without one also matches `workspace-x`.
const CANDIDATE_PREFIXES: [&[u8]; 2] = [b"refs/heads/workspace/", b"refs/heads/personal/"];

/// Where `wsx new` records each branch it creates or attaches, one ref per
/// branch named by the branch's short name (D-04). The trailing slash is
/// part of the prefix.
pub const NEW_RECORD_PREFIX: &[u8] = b"refs/wsx/new/";

/// Where `wsx cut` records each PR branch it creates, keyed by that
/// branch's short name. The trailing slash is part of the prefix.
pub const CUT_RECORD_PREFIX: &[u8] = b"refs/wsx/cut/";

const RECORD_PREFIXES: [&[u8]; 2] = [NEW_RECORD_PREFIX, CUT_RECORD_PREFIX];

/// The listing patterns for the workspace branch: `refs/heads/<source>` when
/// `wsx.sourceBranch` names it (already a valid branch name, so it holds no
/// glob byte), else the two `CANDIDATE_PREFIXES` and the new and cut record
/// prefixes.
fn workspace_patterns(source: Option<&[u8]>) -> Vec<Vec<u8>> {
    match source {
        Some(branch) => vec![branch_ref(branch)],
        None => CANDIDATE_PREFIXES
            .iter()
            .chain(&RECORD_PREFIXES)
            .map(|prefix| prefix.to_vec())
            .collect(),
    }
}

/// The record named exactly `full` in `listing`, if git listed one.
fn exact<'a>(listing: &'a [RefRecord], full: &[u8]) -> Option<&'a RefRecord> {
    listing.iter().find(|record| record.name == full)
}

/// The local branches directly under `workspace/` or `personal/` in
/// `listing`, as short names in byte order across both prefixes, less those
/// `listing` records under `NEW_RECORD_PREFIX` or `CUT_RECORD_PREFIX`, byte
/// for byte. Remote-tracking branches and nested names are
/// not candidates, and the checked-out branch gets no preference. A ref git
/// does not list, a corrupt one included, is no candidate (D-35).
fn candidates(listing: &[RefRecord]) -> Vec<Vec<u8>> {
    let recorded: BTreeSet<&[u8]> = listing
        .iter()
        .filter_map(|record| {
            RECORD_PREFIXES
                .iter()
                .find_map(|prefix| record.name.strip_prefix(*prefix))
        })
        .collect();
    let mut names: Vec<Vec<u8>> = listing
        .iter()
        .filter(|record| {
            CANDIDATE_PREFIXES.iter().any(|prefix| {
                record
                    .name
                    .strip_prefix(*prefix)
                    .is_some_and(|rest| !rest.is_empty() && !rest.contains(&b'/'))
            })
        })
        .filter_map(|record| record.name.strip_prefix(BRANCH_PREFIX))
        .filter(|short| !recorded.contains(*short))
        .map(<[u8]>::to_vec)
        .collect();
    names.sort();
    names
}

/// The one value of `key` in this repository's own config, or `None` when
/// it is unset. A key set more than once is `Error::KeyRepeated` with every
/// value, not git's last-one-wins, and a single empty value (`key =`, or a
/// key line with no `=`) is `Error::KeyEmpty` (D-18). Only `key` is read:
/// another `wsx.*` key, empty or repeated, is not this read's concern
/// (GUARD-05 turns a guard off with an empty `wsx.protectedBranches`).
fn single(config: &ConfigRead, key: &'static str) -> Result<Option<Vec<u8>>, Error> {
    let mut values = config.values(key);
    match values.len() {
        0 => Ok(None),
        1 => {
            let value = values.remove(0);
            if value.is_empty() {
                return Err(Error::KeyEmpty { key });
            }
            Ok(Some(value))
        }
        _ => Err(Error::KeyRepeated { key, values }),
    }
}

/// The prefix of a local branch's full ref.
const BRANCH_PREFIX: &[u8] = b"refs/heads/";

/// `refs/heads/<branch>`.
fn branch_ref(branch: &[u8]) -> Vec<u8> {
    [BRANCH_PREFIX, branch].concat()
}

/// The remote a base or push remote resolves to: `origin` when this
/// repository defines it, else none (D-02, D-04).
fn default_remote(config: &ConfigRead) -> Option<Vec<u8>> {
    config
        .defines_remote(DEFAULT_REMOTE)
        .then(|| DEFAULT_REMOTE.to_vec())
}

/// The remote `key` (`wsx.baseRemote` or `wsx.pushRemote`) names, read on
/// its own (D-02). A named remote this repository does not define is
/// `Error::NoSuchRemote`, with no fallback to `origin` (D-03); an unset key
/// is `default_remote`. Nothing else is consulted: not git's
/// `remote.pushDefault`, which says where any `git push` goes, and not an
/// `upstream` remote (D-05), since pushing personal history to a remote the
/// owner did not name cannot be undone.
fn remote(config: &ConfigRead, key: &'static str) -> Result<Option<Vec<u8>>, Error> {
    match single(config, key)? {
        Some(name) if config.defines_remote(&name) => Ok(Some(name)),
        Some(remote) => Err(Error::NoSuchRemote { key, remote }),
        None => Ok(default_remote(config)),
    }
}

/// The model with `branch` as the workspace branch. The manifest comes from
/// the root tree of the commit `refs/heads/<branch>` held in `listing`, read
/// from the object database, so neither an uncommitted edit nor the
/// checked-out branch changes which paths are personal.
///
/// The branch exists only as a record named exactly `refs/heads/<branch>`;
/// a symbolic one is accepted, its tip the object its chain ends at. A
/// refusal of the replace refs, from the guard `build` runs before it reads
/// any object, stays `Error::Git`: it does not know whether a replace ref
/// touches the manifest, so its message blames the replace refs and does
/// not say `.wsx.conf` cannot be read (D-22).
///
/// A workspace branch that is also the integration branch is
/// `Error::WorkspaceIsIntegration`, raised before any object is read: for
/// `wsx.baseRef`, from the configured name before its ref is looked up, so
/// a missing tracking ref cannot turn it into `Error::BaseRefMissing`
/// (which the pre-push guard holds); otherwise once the rung is chosen.
/// `Integration.branch` is the short name in every rung, so one comparison
/// covers a base remote's tracking ref and a local branch.
///
/// The batch runs only after the rung is chosen, and its answers are raised
/// in the order the reads had before they were batched (research G6): the
/// batch child's own failure and then the rung's peel, both `Error::Git`;
/// `wsx.worktreeDir`; the workspace tip, then its manifest entry, either
/// failing as `Error::ManifestUnreadable`, since both are reads of the
/// manifest. One failure of the entry is not that: the tip's tree left out
/// of a partial clone is `git::Error::PartialCloneTreesMissing` (D-39).
fn build(
    repo: &Repo,
    git: &Git,
    config: &ConfigRead,
    listing: &[RefRecord],
    branch: Vec<u8>,
) -> Result<Model, Error> {
    let read = read_workspace(repo, git, config, listing, branch)?;
    let branch = read.workspace_branch;
    let manifest = match read.root {
        RootEntry::Absent => return Err(Error::ManifestMissing { branch }),
        RootEntry::NotABlob { kind } => return Err(Error::ManifestNotABlob { branch, kind }),
        RootEntry::Blob(bytes) => match manifest::parse(&bytes) {
            Ok(manifest) => manifest,
            Err(source) => return Err(Error::ManifestInvalid { branch, source }),
        },
    };
    Ok(Model {
        workspace_branch: branch,
        workspace_tip: read.workspace_tip,
        integration: read.integration,
        base_remote: read.base_remote,
        push_remote: read.push_remote,
        worktree_dir: read.worktree_dir,
        manifest,
    })
}

/// What `build` reads before it parses the manifest: every model field but
/// the manifest, and the entry the manifest name has at the workspace tip.
struct WorkspaceRead {
    workspace_branch: Vec<u8>,
    workspace_tip: ObjectId,
    integration: Integration,
    base_remote: Option<Vec<u8>>,
    push_remote: Option<Vec<u8>>,
    worktree_dir: Vec<u8>,
    root: RootEntry,
}

/// `build`'s reads, in `build`'s order and with its errors, up to the
/// manifest entry at the workspace tip, which is returned as it is rather
/// than parsed: `build` turns it into the manifest, and `resolve_init`
/// keeps it, since a workspace `wsx init` previews has none yet.
fn read_workspace(
    repo: &Repo,
    git: &Git,
    config: &ConfigRead,
    listing: &[RefRecord],
    branch: Vec<u8>,
) -> Result<WorkspaceRead, Error> {
    let Some(workspace) = exact(listing, &branch_ref(&branch)) else {
        return Err(Error::WorkspaceBranchMissing { branch });
    };
    repo.refuse_replace_refs()?;
    let base_remote = remote(config, BASE_REMOTE)?;
    let push_remote = remote(config, PUSH_REMOTE)?;
    // A configured rung names its branch before any ref is read, so the
    // equality holds whether or not that ref exists; the guard holds a
    // missing integration ref, never this error.
    if let Some(value) = single(config, BASE_REF)?
        && branch_name(BASE_REF, value)? == branch
    {
        return Err(Error::WorkspaceIsIntegration {
            integration_ref: [rung_prefix(base_remote.as_deref()).as_slice(), &branch].concat(),
            branch,
        });
    }
    let mut integration = integration(config, listing, base_remote.as_deref())?;
    if integration.branch == branch {
        return Err(Error::WorkspaceIsIntegration {
            branch,
            integration_ref: integration.full_ref,
        });
    }
    let TipObjects {
        workspace_tip,
        manifest,
        integration_tip,
    } = repo.read_tips(git, &workspace.id, MANIFEST_NAME, &integration.tip)?;
    integration.tip = integration_tip?;
    let worktree_dir = worktree_dir(config)?;
    let unreadable = |source: git::Error| Error::ManifestUnreadable {
        branch: branch.clone(),
        source,
    };
    let workspace_tip = workspace_tip.map_err(unreadable)?;
    let root = match manifest {
        Ok(root) => root,
        // The tip is there and its tree is not: in a partial clone that
        // left the tree out, the refusal names the command that fetches it
        // (D-39). When that cannot be told, the manifest is unreadable.
        Err(git::Error::ObjectMissing { request })
            if request.ends_with(b"^{tree}")
                && repo
                    .lacks_tree_in_partial_clone(git, &workspace_tip)
                    .unwrap_or(false) =>
        {
            let detail = git::Error::ObjectMissing { request }.to_string();
            return Err(Error::Git(git::Error::PartialCloneTreesMissing {
                full_ref: branch_ref(&branch),
                detail,
            }));
        }
        Err(source) => return Err(unreadable(source)),
    };
    Ok(WorkspaceRead {
        workspace_branch: branch,
        workspace_tip,
        integration,
        base_remote,
        push_remote,
        worktree_dir,
        root,
    })
}

/// The values `wsx init` gives its flags (D-02): each stands in for its key
/// before the same validation runs, as if the repository's own config set
/// it once, so an undefined `--base-remote` is `Error::NoSuchRemote` as an
/// undefined `wsx.baseRemote` is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InitOverrides {
    /// `--workspace`, for `wsx.sourceBranch`.
    pub workspace_branch: Option<Vec<u8>>,
    /// `--base-ref`, for `wsx.baseRef`.
    pub base_ref: Option<Vec<u8>>,
    /// `--base-remote`, for `wsx.baseRemote`.
    pub base_remote: Option<Vec<u8>>,
    /// `--push-remote`, for `wsx.pushRemote`.
    pub push_remote: Option<Vec<u8>>,
}

/// Where a setting `wsx init` resolved came from (D-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingSource {
    /// The flag gave it.
    Flag,
    /// The repository's own config sets the key.
    Config,
    /// Read from the repository: the one candidate workspace branch, or the
    /// integration chain's rung or the base remote's `HEAD`.
    Inferred,
    /// A remote that fell back to `origin`.
    Default,
    /// A remote that resolves to nothing: no flag, no key and no `origin`.
    None,
}

impl SettingSource {
    /// The source's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            SettingSource::Flag => "flag",
            SettingSource::Config => "config",
            SettingSource::Inferred => "inferred",
            SettingSource::Default => "default",
            SettingSource::None => "none",
        }
    }
}

/// One setting `wsx init` resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    /// The value the model resolves to, or `None` for a remote that
    /// resolves to nothing.
    pub value: Option<Vec<u8>>,
    /// Where the value came from.
    pub source: SettingSource,
    /// The repository's own local value of the key, from the same config
    /// read, whatever the flag says.
    pub configured: Option<Vec<u8>>,
}

/// The four settings `wsx init` writes as keys, each with its source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `wsx.sourceBranch`.
    pub workspace_branch: Setting,
    /// `wsx.baseRef`: the integration branch's bare name.
    pub base_ref: Setting,
    /// `wsx.baseRemote`.
    pub base_remote: Setting,
    /// `wsx.pushRemote`.
    pub push_remote: Setting,
}

/// What `resolve_init` read: the settings with their sources, and every
/// model field but the manifest, with the entry the manifest name has at the
/// workspace tip in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitSettings {
    /// The four settings.
    pub settings: Settings,
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The commit `refs/heads/<workspace_branch>` held.
    pub workspace_tip: ObjectId,
    /// The integration branch.
    pub integration: Integration,
    /// The base remote, or `None`.
    pub base_remote: Option<Vec<u8>>,
    /// The push remote, or `None`.
    pub push_remote: Option<Vec<u8>>,
    /// The worktree directory.
    pub worktree_dir: Vec<u8>,
    /// What the workspace tip's root tree holds under `.wsx.conf`.
    pub root: RootEntry,
}

impl InitSettings {
    /// The model these settings give with `manifest` as its manifest.
    pub fn model_with(&self, manifest: Manifest) -> Model {
        Model {
            workspace_branch: self.workspace_branch.clone(),
            workspace_tip: self.workspace_tip.clone(),
            integration: self.integration.clone(),
            base_remote: self.base_remote.clone(),
            push_remote: self.push_remote.clone(),
            worktree_dir: self.worktree_dir.clone(),
            manifest,
        }
    }
}

/// The settings `wsx init` previews, resolved as `resolve` resolves a model
/// and from the same helpers, with each override standing in for its key:
/// one config read, the workspace branch from `--workspace`,
/// `wsx.sourceBranch` or the one candidate (zero or several stay
/// `Error::WorkspaceCandidates`), then `build`'s reads up to the manifest
/// entry, which is returned instead of `Error::ManifestMissing`. Init never
/// fetches (D-04): a missing remote-tracking ref stays `build`'s error.
///
/// A key set more than once or set empty in the repository's own config is
/// `Error::KeyRepeated` or `Error::KeyEmpty` even when its flag is given,
/// since init would write beside it.
pub fn resolve_init(
    repo: &Repo,
    git: &Git,
    overrides: &InitOverrides,
) -> Result<InitSettings, Error> {
    let read = repo.read_config(git)?;
    let mut config = read.clone();
    for (key, value) in [
        (SOURCE_BRANCH, &overrides.workspace_branch),
        (BASE_REF, &overrides.base_ref),
        (BASE_REMOTE, &overrides.base_remote),
        (PUSH_REMOTE, &overrides.push_remote),
    ] {
        if let Some(value) = value {
            config = config.with_value(key, value.clone());
        }
    }
    let source = single(&config, SOURCE_BRANCH)?;
    if let Some(branch) = &source
        && !git::is_branch_name(branch)
    {
        return Err(Error::NotABranchName {
            key: SOURCE_BRANCH,
            value: branch.clone(),
        });
    }
    let mut patterns = workspace_patterns(source.as_deref());
    patterns.extend(listed_rungs(&config));
    let listing = repo.list_refs(git, &patterns)?;
    let (branch, workspace_source) = match source {
        Some(branch) if overrides.workspace_branch.is_some() => (branch, SettingSource::Flag),
        Some(branch) => (branch, SettingSource::Config),
        None => {
            let mut names = candidates(&listing);
            if names.len() != 1 {
                return Err(Error::WorkspaceCandidates { candidates: names });
            }
            (names.remove(0), SettingSource::Inferred)
        }
    };
    let workspace_ref = branch_ref(&branch);
    if let Some(target) = exact(&listing, &workspace_ref).and_then(|record| record.symref.clone()) {
        return Err(git::Error::SymbolicRef {
            name: workspace_ref,
            target,
            fix: git::SymbolicFix::Keep,
        }
        .into());
    }
    let workspace = read_workspace(repo, git, &config, &listing, branch)?;
    // The remote tracking ref can be valid even when its branch suffix
    // cannot be written as wsx.baseRef. An explicit protected list need
    // not consult the remote default, so init validates it here.
    if let Some(remote) = &workspace.base_remote
        && !git::is_branch_name(&workspace.integration.branch)
    {
        return Err(Error::RemoteDefaultInvalid {
            remote: remote.clone(),
            full_ref: [rung_prefix(Some(remote)).as_slice(), b"HEAD"].concat(),
            target: Some(workspace.integration.full_ref),
        });
    }
    refuse_protected(repo, git, &config, &workspace)?;
    let configured = [
        single(&read, SOURCE_BRANCH)?,
        single(&read, BASE_REF)?,
        single(&read, BASE_REMOTE)?,
        single(&read, PUSH_REMOTE)?,
    ];
    let [
        workspace_key,
        base_ref_key,
        base_remote_key,
        push_remote_key,
    ] = configured;
    let base_ref_source = if overrides.base_ref.is_some() {
        SettingSource::Flag
    } else if base_ref_key.is_some() {
        SettingSource::Config
    } else {
        SettingSource::Inferred
    };
    let remote_setting = |given: bool, configured: Option<Vec<u8>>, value: &Option<Vec<u8>>| {
        let source = if given {
            SettingSource::Flag
        } else if configured.is_some() {
            SettingSource::Config
        } else if value.is_some() {
            SettingSource::Default
        } else {
            SettingSource::None
        };
        Setting {
            value: value.clone(),
            source,
            configured,
        }
    };
    let settings = Settings {
        workspace_branch: Setting {
            value: Some(workspace.workspace_branch.clone()),
            source: workspace_source,
            configured: workspace_key,
        },
        base_ref: Setting {
            value: Some(workspace.integration.branch.clone()),
            source: base_ref_source,
            configured: base_ref_key,
        },
        base_remote: remote_setting(
            overrides.base_remote.is_some(),
            base_remote_key,
            &workspace.base_remote,
        ),
        push_remote: remote_setting(
            overrides.push_remote.is_some(),
            push_remote_key,
            &workspace.push_remote,
        ),
    };
    Ok(InitSettings {
        settings,
        workspace_branch: workspace.workspace_branch,
        workspace_tip: workspace.workspace_tip,
        integration: workspace.integration,
        base_remote: workspace.base_remote,
        push_remote: workspace.push_remote,
        worktree_dir: workspace.worktree_dir,
        root: workspace.root,
    })
}

/// `Error::WorkspaceProtected` when the workspace branch `workspace` read is
/// in the commit guard's `protected_set` (CR-03): the set the guard reads
/// once init has written its keys, so `config`, which already carries the
/// flags, with the base remote init resolved standing in for an unset
/// `wsx.baseRemote`. Raised after `read_workspace`, so the integration
/// branch stays `Error::WorkspaceIsIntegration`, and before the preview
/// diffs a tree or apply chooses a commit path. Membership is exact; an
/// invalid `wsx.protectedBranches` fails here as it fails the guard.
///
/// Then `Error::WorkspaceMayBeDefault` when the set cannot hold the base
/// remote's default branch and the workspace branch may be it, checked
/// cheapest first: `wsx.protectedBranches` is unset, the base remote's
/// default is unknown (`remote_default` is None), and either
/// `refs/remotes/<base>/HEAD` is symbolic and names
/// `refs/remotes/<base>/<workspace branch>`, which does not exist, the one
/// positive sign that the branch is the default (D-36, `named_by_head`), or
/// `refs/remotes/<base>/<workspace branch>` exists (D-35). A branch neither
/// on the base remote nor named by its HEAD is unaffected; `protected_set`
/// itself guesses no branch.
fn refuse_protected(
    repo: &Repo,
    git: &Git,
    config: &ConfigRead,
    workspace: &WorkspaceRead,
) -> Result<(), Error> {
    let guard_config = match (single(config, BASE_REMOTE)?, &workspace.base_remote) {
        (None, Some(base)) => config.with_value(BASE_REMOTE, base.clone()),
        _ => config.clone(),
    };
    if protected_set(repo, git, &guard_config)?.contains(&workspace.workspace_branch) {
        return Err(Error::WorkspaceProtected {
            branch: workspace.workspace_branch.clone(),
            listed: protected_branches(config)?.is_some(),
        });
    }
    if protected_branches(config)?.is_none()
        && let Some(base) = remote(&guard_config, BASE_REMOTE)?
        && remote_default(repo, git, &base)?.is_none()
    {
        let prefix = rung_prefix(Some(&base));
        let full_ref = [prefix.as_slice(), &workspace.workspace_branch].concat();
        let head = [prefix.as_slice(), b"HEAD"].concat();
        let named_by_head = matches!(
            repo.exact_ref(git, &head)?,
            git::ExactRef::Symbolic(target) if target == full_ref
        );
        if named_by_head || repo.exact_ref(git, &full_ref)? != git::ExactRef::Absent {
            return Err(Error::WorkspaceMayBeDefault {
                branch: workspace.workspace_branch.clone(),
                remote: base,
                named_by_head,
            });
        }
    }
    Ok(())
}

/// The worktree directory: `wsx.worktreeDir`, read once (D-18) and put
/// through the path rules of a manifest line (`manifest::normalize_path`,
/// D-14), so one trailing `/` is stripped and an absolute path, an empty
/// component or a `.` or `..` component is `Error::WorktreeDirInvalid`
/// (D-20); `DEFAULT_WORKTREE_DIR` when the key is unset.
fn worktree_dir(config: &ConfigRead) -> Result<Vec<u8>, Error> {
    match single(config, WORKTREE_DIR)? {
        Some(value) => manifest::normalize_path(&value)
            .map_err(|problem| Error::WorktreeDirInvalid { value, problem }),
        None => Ok(DEFAULT_WORKTREE_DIR.to_vec()),
    }
}

/// The branches `wsx.protectedBranches` names in the repository's own config
/// (GUARD-05): `None` when the key is unset; `Some` of no branch for one
/// explicit empty assignment (`key =`), which turns protection off; else
/// `Some` of every record, in file order, each a valid branch name. A record
/// with no `=` (git's boolean form), more than one empty assignment, or an
/// empty assignment beside names is `Error::ProtectedBranchesInvalid`, and a
/// name git refuses is `Error::NotABranchName`.
pub fn protected_branches(config: &ConfigRead) -> Result<Option<Vec<Vec<u8>>>, Error> {
    let records = config.protected_branch_values();
    if records.is_empty() {
        return Ok(None);
    }
    let invalid = |problem| Error::ProtectedBranchesInvalid { problem };
    let mut names = Vec::with_capacity(records.len());
    for record in records.iter().cloned() {
        names.push(record.ok_or(invalid(ProtectedListProblem::Valueless))?);
    }
    let empties = names.iter().filter(|name| name.is_empty()).count();
    match (empties, names.len()) {
        (0, _) => names
            .into_iter()
            .map(|name| branch_name(PROTECTED_BRANCHES, name))
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        (1, 1) => Ok(Some(Vec::new())),
        (count, total) if count == total => Err(invalid(ProtectedListProblem::RepeatedEmpty)),
        _ => Err(invalid(ProtectedListProblem::MixedEmpty)),
    }
}

/// The branches a direct commit is refused on (GUARD-05), with no workspace
/// manifest read: `wsx.protectedBranches` when the repository's own config
/// sets it (`protected_branches`), which replaces the defaults; otherwise
/// the integration branch (`integration_name`) and, as a separate read, the
/// branch the base remote's cached HEAD names (`remote_default`), each when
/// known, in that order, once each. With neither known the set is empty: no
/// branch is guessed.
pub fn protected_set(repo: &Repo, git: &Git, config: &ConfigRead) -> Result<Vec<Vec<u8>>, Error> {
    if let Some(listed) = protected_branches(config)? {
        return Ok(listed);
    }
    let mut set = Vec::new();
    if let Some(integration) = integration_name(repo, git, config)? {
        set.push(integration);
    }
    if let Some(base) = remote(config, BASE_REMOTE)?
        && let Some(default) = remote_default(repo, git, &base)?
        && !set.contains(&default)
    {
        set.push(default);
    }
    Ok(set)
}

/// Whether the repository's own config sets `wsx.sourceBranch`, which turns
/// on the commit guard's personal-path rule (GUARD-04): read as `resolve`
/// reads it, so a repeated or empty key is an error here too.
pub fn personal_policy_configured(config: &ConfigRead) -> Result<bool, Error> {
    Ok(single(config, SOURCE_BRANCH)?.is_some())
}

/// The integration branch's short name without a model: `wsx.baseRef` when
/// it is set, a valid branch name whether or not its tracking ref exists;
/// otherwise read `develop`, `next`, then the base remote's cached `HEAD`
/// in order. Only an absent rung allows falling through. An unreadable
/// ref prevents the guard from safely judging the commit.
pub fn integration_name(
    repo: &Repo,
    git: &Git,
    config: &ConfigRead,
) -> Result<Option<Vec<u8>>, Error> {
    let base = remote(config, BASE_REMOTE)?;
    if let Some(value) = single(config, BASE_REF)? {
        return branch_name(BASE_REF, value).map(Some);
    }
    let prefix = rung_prefix(base.as_deref());
    for branch in CHAIN {
        let full_ref = [prefix.as_slice(), branch].concat();
        match repo.exact_ref(git, &full_ref)? {
            git::ExactRef::Absent => {}
            git::ExactRef::Direct(_) => return Ok(Some(branch.to_vec())),
            git::ExactRef::Symbolic(target) => {
                return Err(Error::IntegrationRefSymbolic { full_ref, target });
            }
        }
    }
    match base {
        Some(base) => remote_default(repo, git, &base),
        None => Ok(None),
    }
}

/// The branch `refs/remotes/<base>/HEAD` names, read by its exact name
/// whatever the integration chain chose: `None` when the ref is absent or
/// its target is (a dangling HEAD); the branch when it is symbolic and
/// names an existing `refs/remotes/<base>/<branch>` with a valid branch
/// name. A HEAD holding an id, naming a ref of another remote, a name that
/// is not a branch, or a symbolic target is `Error::RemoteDefaultInvalid`;
/// a ref git cannot read is `Error::Git`.
fn remote_default(repo: &Repo, git: &Git, base: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    let prefix = rung_prefix(Some(base));
    let head = [prefix.as_slice(), b"HEAD"].concat();
    let invalid = |target: Option<Vec<u8>>| Error::RemoteDefaultInvalid {
        remote: base.to_vec(),
        full_ref: head.clone(),
        target,
    };
    let target = match repo.exact_ref(git, &head)? {
        git::ExactRef::Absent => return Ok(None),
        git::ExactRef::Direct(_) => return Err(invalid(None)),
        git::ExactRef::Symbolic(target) => target,
    };
    let Some(branch) = target
        .strip_prefix(prefix.as_slice())
        .filter(|branch| git::is_branch_name(branch))
        .map(<[u8]>::to_vec)
    else {
        return Err(invalid(Some(target)));
    };
    match repo.exact_ref(git, &target)? {
        git::ExactRef::Absent => Ok(None),
        git::ExactRef::Direct(_) => Ok(Some(branch)),
        git::ExactRef::Symbolic(_) => Err(invalid(Some(target))),
    }
}

/// The integration branches the chain tries, in order, before the base
/// remote's default (D-06, D-07).
const CHAIN: [&[u8]; 2] = [b"develop", b"next"];

/// `value` of `key` when it is a valid branch name, else
/// `Error::NotABranchName`. After this check the value is read only as one
/// exact full ref, never through git's DWIM ladder (03.1 D-04).
fn branch_name(key: &'static str, value: Vec<u8>) -> Result<Vec<u8>, Error> {
    if git::is_branch_name(&value) {
        Ok(value)
    } else {
        Err(Error::NotABranchName { key, value })
    }
}

/// The prefix of a rung's full ref: `refs/remotes/<base>/`, or with no base
/// remote `refs/heads/`.
fn rung_prefix(base: Option<&[u8]>) -> Vec<u8> {
    match base {
        Some(remote) => [b"refs/remotes/".as_slice(), remote, b"/".as_slice()].concat(),
        None => BRANCH_PREFIX.to_vec(),
    }
}

/// The full refs the integration chain reads, in order: `<prefix><base_ref>`
/// alone when `wsx.baseRef` is set (D-08), else `<prefix>develop`,
/// `<prefix>next` and, with a base remote, `<prefix>HEAD` (D-06, D-07).
fn rung_names(base: Option<&[u8]>, base_ref: Option<&[u8]>) -> Vec<Vec<u8>> {
    let prefix = rung_prefix(base);
    let full = |branch: &[u8]| [prefix.as_slice(), branch].concat();
    match base_ref {
        Some(value) => vec![full(value)],
        None => {
            let mut names: Vec<Vec<u8>> = CHAIN.iter().map(|branch| full(branch)).collect();
            if base.is_some() {
                names.push(full(b"HEAD"));
            }
            names
        }
    }
}

/// The rung names `resolve` lists: `rung_names` for the configured base
/// remote and `wsx.baseRef`, less each name that is not a valid full ref
/// name, which `integration` refuses at its turn rather than lists. Errors
/// reading either key are not raised here but at their turn in `build`, so
/// the error order does not change; with one, no rung is listed, since
/// `build` stops before it reads a rung.
fn listed_rungs(config: &ConfigRead) -> Vec<Vec<u8>> {
    let (Ok(base), Ok(base_ref)) = (remote(config, BASE_REMOTE), single(config, BASE_REF)) else {
        return Vec::new();
    };
    rung_names(base.as_deref(), base_ref.as_deref())
        .into_iter()
        .filter(|full| git::check_full_ref_name(full).is_ok())
        .collect()
}

/// The integration branch, from `listing`. `wsx.baseRef`, when set, is a
/// bare branch name read on the base remote (locally with no base remote),
/// and a missing ref is `Error::BaseRefMissing` with no fallback to the
/// chain (D-08). Otherwise `develop`, then `next`, then the branch the base
/// remote's `HEAD` names, each read from the base remote's tracking refs;
/// with no base remote, the local `develop`, then the local `next` (D-06,
/// D-07). Nothing else is tried: no `main` or `master`, no network call
/// (D-09), and a stale `<remote>/HEAD` is used as it is (D-10).
///
/// Every rung is the record named exactly its full ref, after the name
/// passes `git::check_full_ref_name` at its turn, so a name that cannot be a
/// ref, such as one from a remote named `o*`, is an error there and never a
/// glob. A rung git does not list is absent and the chain moves on (D-30).
/// A symbolic rung is `Error::IntegrationRefSymbolic` naming the ref its
/// chain ends at, never followed and never skipped, since following it can
/// land on a local commit (D-06). The chosen rung's `tip` is its listed id,
/// not yet peeled: `build` peels it in its batch, and a ref that does not
/// peel to a commit is an error there, with no fall-through.
/// `<remote>/HEAD` is the default only when its chain ends under the
/// remote's prefix: the branch is the rest of that target, `full_ref` the
/// target and the tip HEAD's own listed id (D-34).
fn integration(
    config: &ConfigRead,
    listing: &[RefRecord],
    base: Option<&[u8]>,
) -> Result<Integration, Error> {
    let prefix = rung_prefix(base);
    let full = |branch: &[u8]| [prefix.as_slice(), branch].concat();
    let listed = |full_ref: &[u8]| -> Result<Option<&RefRecord>, Error> {
        git::check_full_ref_name(full_ref)?;
        Ok(exact(listing, full_ref))
    };
    let found = |branch: &[u8]| -> Result<Option<Integration>, Error> {
        let full_ref = full(branch);
        match listed(&full_ref)? {
            None => Ok(None),
            Some(RefRecord {
                symref: Some(target),
                ..
            }) => Err(Error::IntegrationRefSymbolic {
                full_ref,
                target: target.clone(),
            }),
            Some(record) => Ok(Some(Integration {
                branch: branch.to_vec(),
                tip: record.id.clone(),
                full_ref,
            })),
        }
    };
    if let Some(value) = single(config, BASE_REF)? {
        let value = branch_name(BASE_REF, value)?;
        let tried = full(&value);
        return match found(&value)? {
            Some(integration) => Ok(integration),
            None => Err(Error::BaseRefMissing {
                value,
                tried,
                remote: base.map(<[u8]>::to_vec),
            }),
        };
    }
    let mut tried = Vec::new();
    for branch in CHAIN {
        if let Some(integration) = found(branch)? {
            return Ok(integration);
        }
        tried.push(full(branch));
    }
    if base.is_some() {
        // The remote default counts only as a symbolic ref whose chain ends
        // under the base remote; an object id, a target elsewhere and a ref
        // git does not list each leave it in `tried`.
        let head = full(b"HEAD");
        if let Some(record) = listed(&head)?
            && let Some(target) = &record.symref
            && let Some(branch) = target.strip_prefix(prefix.as_slice())
        {
            return Ok(Integration {
                branch: branch.to_vec(),
                full_ref: target.clone(),
                tip: record.id.clone(),
            });
        }
        tried.push(head);
    }
    Err(Error::NoIntegrationBranch {
        remote: base.map(<[u8]>::to_vec),
        tried,
    })
}

impl Model {
    /// The built-in personal paths, which no manifest line needs to declare:
    /// `MANIFEST_NAME`, then the worktree directory.
    pub fn builtins(&self) -> [&[u8]; 2] {
        [MANIFEST_NAME, self.worktree_dir.as_slice()]
    }

    /// The paths that never reach a shared branch: `.wsx.conf`, then the
    /// worktree directory, then each `only` path in file order, duplicates
    /// kept. A `modified` path is shared, so it is not listed.
    pub fn personal_paths(&self) -> Vec<&[u8]> {
        let mut paths = self.builtins().to_vec();
        paths.extend(
            self.manifest
                .entries
                .iter()
                .filter(|entry| entry.kind == EntryKind::Only)
                .map(|entry| entry.path.as_slice()),
        );
        paths
    }

    /// Whether some entry of `personal_paths()` covers `path`.
    pub fn is_personal(&self, path: &[u8]) -> bool {
        self.personal_paths()
            .into_iter()
            .any(|entry| covers(entry, path))
    }

    /// Whether a `modified` manifest entry covers this shared path.
    pub fn is_modified(&self, path: &[u8]) -> bool {
        self.manifest
            .entries
            .iter()
            .any(|entry| entry.kind == EntryKind::Modified && covers(&entry.path, path))
    }

    /// Whether a `shared` manifest entry covers `path` and nothing makes it
    /// personal: a personal path (a built-in or one an `only` entry covers)
    /// always stays personal, whatever `shared` entry also covers it (D-11).
    pub fn is_shared(&self, path: &[u8]) -> bool {
        !self.is_personal(path)
            && self
                .manifest
                .entries
                .iter()
                .any(|entry| entry.kind == EntryKind::Shared && covers(&entry.path, path))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};
    use std::process::Output;

    use crate::git::testing::{self, Scratch, T0, TICK, commit_all, git_ok, write};

    use crate::git::{self, Git, Repo};

    use super::manifest::{EntryKind, ParseError, Problem};
    use proptest::prelude::Strategy as _;

    use super::{
        BASE_REF, BASE_REMOTE, CutRecordProblem, Error, Integration, Model, PUSH_REMOTE, RepoModel,
        WORKTREE_DIR, resolve,
    };

    /// Fails the test with `err` when a fixture step fails.
    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }

    /// `<root>/work`, a clone of `<root>/source`. In `source`, `main`,
    /// `develop` and `next` each hold their own commit, and none holds
    /// `.wsx.conf`. In `work`, `workspace/dev` (from `main`) commits
    /// `.wsx.conf` = `only .planning`, and `main` stays checked out, so the
    /// working tree has no `.wsx.conf`. The clone has
    /// `refs/remotes/origin/{HEAD,main,develop,next}`, `HEAD` symbolic to
    /// `refs/remotes/origin/main`. Canonical, as `Repo` compares paths.
    fn repo_with_remote(scratch: &Scratch) -> PathBuf {
        let source = scratch.root.join("source");
        std::fs::create_dir_all(&source)
            .unwrap_or_else(|err| panic!("create {}: {err}", source.display()));
        ok(git_ok(scratch, &source, ["init", "-q", "-b", "main"]));
        ok(write(&source.join("a.txt"), b"a\n"));
        ok(commit_all(scratch, &source, "main", T0));
        ok(git_ok(scratch, &source, ["switch", "-q", "-c", "develop"]));
        ok(write(&source.join("d.txt"), b"d\n"));
        ok(commit_all(scratch, &source, "develop", T0 + TICK));
        ok(git_ok(
            scratch,
            &source,
            ["switch", "-q", "-c", "next", "main"],
        ));
        ok(write(&source.join("n.txt"), b"n\n"));
        ok(commit_all(scratch, &source, "next", T0 + 2 * TICK));
        ok(git_ok(scratch, &source, ["switch", "-q", "main"]));

        ok(git_ok(
            scratch,
            &scratch.root,
            ["clone", "-q", "source", "work"],
        ));
        let work = scratch.root.join("work");
        ok(git_ok(
            scratch,
            &work,
            ["switch", "-q", "-c", "workspace/dev"],
        ));
        ok(write(&work.join(".wsx.conf"), b"only .planning\n"));
        ok(commit_all(scratch, &work, "manifest", T0 + 3 * TICK));
        ok(git_ok(scratch, &work, ["switch", "-q", "main"]));
        assert!(
            !work.join(".wsx.conf").exists(),
            "the fixture's working tree, on main, holds .wsx.conf"
        );
        work.canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", work.display()))
    }

    /// `git config --local <key> <value>` in `work`. Run it before
    /// `Repo::discover`: a `Repo` keeps the config it was opened with.
    fn set_config(scratch: &Scratch, work: &Path, key: &str, value: &str) {
        ok(git_ok(scratch, work, ["config", "--local", key, value]));
    }

    /// The id `git show-ref --verify <full>` prints in `work`.
    fn tip(scratch: &Scratch, work: &Path, full: &str) -> String {
        let stdout = ok(git_ok(scratch, work, ["show-ref", "--verify", full]));
        String::from_utf8_lossy(&stdout)
            .split_whitespace()
            .next()
            .unwrap_or_else(|| panic!("git show-ref --verify {full} printed no id"))
            .to_owned()
    }

    /// wsx's `Git` for `repo`, discovered in this process: the hermetic
    /// environment of the fixture's scratch, so wsx's children run the same
    /// git with the same global config as the fixture's own git commands.
    fn git_for(repo: &Repo) -> Git {
        Git::for_repo(
            ok(testing::scratch_env_of(
                repo.worktree().unwrap_or(repo.git_dir()),
            )),
            repo,
        )
    }

    /// The configured model `resolve` gives for `work`; fails the test on
    /// any other answer.
    fn configured(work: &Path) -> Model {
        let repo = Repo::discover(work).expect("discover the fixture");
        match resolve(&repo, &git_for(&repo)) {
            Ok(RepoModel::Configured(model)) => *model,
            other => panic!("resolve: expected RepoModel::Configured, got {other:?}"),
        }
    }

    /// `resolve_init`'s four settings for `work` with `overrides`; fails the
    /// test on an error.
    fn init_settings(work: &Path, overrides: &super::InitOverrides) -> super::Settings {
        let repo = Repo::discover(work).expect("discover the fixture");
        match super::resolve_init(&repo, &git_for(&repo), overrides) {
            Ok(init) => init.settings,
            Err(err) => panic!("resolve_init: {err:?}"),
        }
    }

    /// `resolve_init` refuses a workspace branch the commit guard protects
    /// (CR-03), reading the guard's set with the base remote init resolves,
    /// not the one the repository's config names: `origin`'s cached HEAD
    /// names `develop` and `upstream`'s names `main`, so with
    /// `--base-remote upstream` the workspace `main` is
    /// `Error::WorkspaceProtected` with `listed` false. Control: the same
    /// overrides with `--base-remote origin` resolve. With
    /// `wsx.protectedBranches main`, `listed` is true.
    #[test]
    fn resolve_init_refuses_a_protected_workspace_branch() {
        use super::InitOverrides;
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-init-protected").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let source = scratch.root.join("source");
        let source = source.to_str().expect("a UTF-8 scratch path");
        run(
            &scratch,
            &work,
            &["remote", "set-head", "origin", "develop"],
        );
        run(&scratch, &work, &["remote", "add", "upstream", source]);
        run(&scratch, &work, &["fetch", "-q", "upstream"]);
        run(&scratch, &work, &["remote", "set-head", "upstream", "main"]);
        run(
            &scratch,
            &work,
            &["branch", "-q", "--no-track", "develop", "origin/develop"],
        );
        let overrides = |remote: &str| InitOverrides {
            workspace_branch: Some(b"main".to_vec()),
            base_remote: Some(remote.as_bytes().to_vec()),
            ..InitOverrides::default()
        };
        let refused = |remote: &str| {
            let repo = Repo::discover(&work).expect("discover the fixture");
            match super::resolve_init(&repo, &git_for(&repo), &overrides(remote)) {
                Err(Error::WorkspaceProtected { branch, listed }) => (branch, listed),
                other => panic!("base remote {remote}: expected WorkspaceProtected, got {other:?}"),
            }
        };

        assert_eq!(refused("upstream"), (b"main".to_vec(), false));
        let settings = init_settings(&work, &overrides("origin"));
        assert_eq!(settings.base_ref.value, Some(b"develop".to_vec()));
        assert_eq!(settings.workspace_branch.value, Some(b"main".to_vec()));

        set_config(&scratch, &work, "wsx.protectedBranches", "main");
        assert_eq!(refused("origin"), (b"main".to_vec(), true));
    }

    /// `resolve_init` refuses a workspace branch that may be the base
    /// remote's default (D-35): with origin's cached HEAD deleted and
    /// `wsx.protectedBranches` unset, `main`, which is on origin, is
    /// `Error::WorkspaceMayBeDefault` naming `main` and `origin`, and its
    /// message names `git remote set-head origin --auto` and
    /// `wsx.protectedBranches`. Controls: `local-notes`, a local-only
    /// branch, resolves; with `wsx.protectedBranches develop` `main`
    /// resolves; with origin's HEAD set to `develop` `main` resolves; with
    /// it set to `main`, `main` is `WorkspaceProtected` with `listed` false.
    #[test]
    fn resolve_init_refuses_a_workspace_branch_that_may_be_the_remote_default() {
        use super::InitOverrides;
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-init-may-be-default").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(
            &scratch,
            &work,
            &["remote", "set-head", "origin", "--delete"],
        );
        let cached = ok(testing::git(
            &scratch,
            &work,
            [
                "rev-parse",
                "--verify",
                "--quiet",
                "refs/remotes/origin/HEAD",
            ],
        ));
        assert!(!cached.status.success(), "origin's HEAD is still cached");
        run(&scratch, &work, &["branch", "-q", "local-notes", "main"]);
        let overrides = |branch: &str| InitOverrides {
            workspace_branch: Some(branch.as_bytes().to_vec()),
            base_remote: Some(b"origin".to_vec()),
            ..InitOverrides::default()
        };
        let resolved = |branch: &str| {
            let repo = Repo::discover(&work).expect("discover the fixture");
            super::resolve_init(&repo, &git_for(&repo), &overrides(branch))
        };

        match resolved("main") {
            Err(error @ Error::WorkspaceMayBeDefault { .. }) => {
                let Error::WorkspaceMayBeDefault { branch, remote, .. } = &error else {
                    unreachable!("matched above");
                };
                assert_eq!(
                    (branch.as_slice(), remote.as_slice()),
                    (b"main".as_slice(), b"origin".as_slice())
                );
                let message = error.to_string();
                for named in [
                    "git remote set-head origin --auto",
                    "wsx.protectedBranches",
                    "set wsx.protectedBranches to list the remote's default branch",
                ] {
                    assert!(message.contains(named), "{named} not in {message}");
                }
            }
            other => panic!("expected WorkspaceMayBeDefault, got {other:?}"),
        }
        let settings = init_settings(&work, &overrides("local-notes"));
        assert_eq!(
            settings.workspace_branch.value,
            Some(b"local-notes".to_vec())
        );

        set_config(&scratch, &work, "wsx.protectedBranches", "develop");
        assert!(resolved("main").is_ok(), "a set key turns the rule off");
        run(
            &scratch,
            &work,
            &["config", "--local", "--unset", "wsx.protectedBranches"],
        );

        run(
            &scratch,
            &work,
            &["remote", "set-head", "origin", "develop"],
        );
        assert!(resolved("main").is_ok(), "a cached HEAD naming develop");
        run(&scratch, &work, &["remote", "set-head", "origin", "main"]);
        match resolved("main") {
            Err(Error::WorkspaceProtected { branch, listed }) => {
                assert_eq!((branch, listed), (b"main".to_vec(), false));
            }
            other => panic!("expected WorkspaceProtected, got {other:?}"),
        }
    }

    /// `resolve_init` refuses a workspace branch a dangling remote HEAD
    /// names (D-36, WR-17, #114): with `wsx.protectedBranches` unset,
    /// `refs/remotes/origin/HEAD` naming `refs/remotes/origin/main` and that
    /// ref deleted, `main` is `Error::WorkspaceMayBeDefault` naming `main` and
    /// `origin`, and its message says the HEAD names the missing ref and
    /// advises listing the default branch in `wsx.protectedBranches` (WR-18).
    /// Controls: `local-notes`, a local-only branch, resolves; with
    /// `refs/remotes/origin/main` back, `main` is `WorkspaceProtected` with
    /// `listed` false, so `protected_set` is unchanged. IN-28: with the HEAD
    /// naming a deleted `gone` and `main` on origin, the message says the
    /// HEAD is missing or names no existing branch, never that it is unset.
    #[test]
    fn resolve_init_refuses_a_workspace_branch_a_dangling_remote_head_names() {
        use super::InitOverrides;
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-init-dangling-head").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["remote", "set-head", "origin", "main"]);
        run(
            &scratch,
            &work,
            &["branch", "-q", "-r", "-d", "origin/main"],
        );
        assert_eq!(
            run(
                &scratch,
                &work,
                &["symbolic-ref", "refs/remotes/origin/HEAD"]
            ),
            b"refs/remotes/origin/main\n"
        );
        let target = ok(testing::git(
            &scratch,
            &work,
            [
                "rev-parse",
                "--verify",
                "--quiet",
                "refs/remotes/origin/main",
            ],
        ));
        assert!(!target.status.success(), "origin/main still exists");
        run(&scratch, &work, &["branch", "-q", "local-notes", "main"]);
        let overrides = |branch: &str| InitOverrides {
            workspace_branch: Some(branch.as_bytes().to_vec()),
            base_remote: Some(b"origin".to_vec()),
            ..InitOverrides::default()
        };
        let resolved = |branch: &str| {
            let repo = Repo::discover(&work).expect("discover the fixture");
            super::resolve_init(&repo, &git_for(&repo), &overrides(branch))
        };
        let may_be_default = |named: &[&str], absent: &[&str]| match resolved("main") {
            Err(error @ Error::WorkspaceMayBeDefault { .. }) => {
                let Error::WorkspaceMayBeDefault { branch, remote, .. } = &error else {
                    unreachable!("matched above");
                };
                assert_eq!(
                    (branch.as_slice(), remote.as_slice()),
                    (b"main".as_slice(), b"origin".as_slice())
                );
                let message = error.to_string();
                for name in named {
                    assert!(message.contains(name), "{name} not in {message}");
                }
                for name in absent {
                    assert!(!message.contains(name), "{name} in {message}");
                }
            }
            other => panic!("expected WorkspaceMayBeDefault, got {other:?}"),
        };

        may_be_default(
            &[
                "refs/remotes/origin/HEAD names refs/remotes/origin/main",
                "git remote set-head origin --auto",
                "set wsx.protectedBranches to list the remote's default branch",
            ],
            &["also exists on the base remote"],
        );
        let settings = init_settings(&work, &overrides("local-notes"));
        assert_eq!(
            settings.workspace_branch.value,
            Some(b"local-notes".to_vec())
        );

        run(
            &scratch,
            &work,
            &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
        );
        match resolved("main") {
            Err(Error::WorkspaceProtected { branch, listed }) => {
                assert_eq!((branch, listed), (b"main".to_vec(), false));
            }
            other => panic!("expected WorkspaceProtected, got {other:?}"),
        }

        run(
            &scratch,
            &work,
            &["update-ref", "refs/remotes/origin/gone", "refs/heads/main"],
        );
        run(&scratch, &work, &["remote", "set-head", "origin", "gone"]);
        run(
            &scratch,
            &work,
            &["update-ref", "-d", "refs/remotes/origin/gone"],
        );
        may_be_default(
            &[
                "also exists on the base remote origin",
                "is missing or names no existing branch",
                "set wsx.protectedBranches to list the remote's default branch",
            ],
            &["is not set"],
        );
    }

    /// Each setting `wsx init` resolves records where it came from (D-02):
    /// the one candidate workspace branch and the chain's rung are inferred,
    /// an unset remote falls back to `origin` by default; a local key alone
    /// is config; a flag wins over a local key, which stays `configured`;
    /// the base remote's `HEAD` is inferred like a rung; and with no
    /// `origin` and no key a remote resolves to nothing.
    #[test]
    fn init_settings_report_their_sources() {
        use super::{InitOverrides, Setting, SettingSource};
        if testing::rerun_scrubbed() {
            return;
        }
        let setting = |value: &str, source: SettingSource, configured: Option<&str>| Setting {
            value: (!value.is_empty()).then(|| value.as_bytes().to_vec()),
            source,
            configured: configured.map(|text| text.as_bytes().to_vec()),
        };
        let scratch = Scratch::new("model-init-sources").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let develop = tip(&scratch, &work, "refs/remotes/origin/develop");

        // Nothing configured.
        let settings = init_settings(&work, &InitOverrides::default());
        assert_eq!(
            settings.workspace_branch,
            setting("workspace/dev", SettingSource::Inferred, None),
            "the one candidate"
        );
        assert_eq!(
            settings.base_ref,
            setting("develop", SettingSource::Inferred, None),
            "the chain's rung"
        );
        for (name, remote) in [
            ("base", &settings.base_remote),
            ("push", &settings.push_remote),
        ] {
            assert_eq!(
                *remote,
                setting("origin", SettingSource::Default, None),
                "the {name} remote's fallback"
            );
        }

        // Local keys alone.
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, "wsx.baseRef", "next");
        set_config(&scratch, &work, "wsx.pushRemote", "origin");
        let settings = init_settings(&work, &InitOverrides::default());
        assert_eq!(
            settings.workspace_branch,
            setting(
                "workspace/dev",
                SettingSource::Config,
                Some("workspace/dev")
            ),
            "wsx.sourceBranch"
        );
        assert_eq!(
            settings.base_ref,
            setting("next", SettingSource::Config, Some("next")),
            "wsx.baseRef"
        );
        assert_eq!(
            settings.push_remote,
            setting("origin", SettingSource::Config, Some("origin")),
            "wsx.pushRemote"
        );
        assert_eq!(
            settings.base_remote,
            setting("origin", SettingSource::Default, None),
            "the unset base remote"
        );

        // Flags over the local keys, which stay configured.
        ok(git_ok(&scratch, &work, ["branch", "personal/alt"]));
        let overrides = InitOverrides {
            workspace_branch: Some(b"personal/alt".to_vec()),
            base_ref: Some(b"develop".to_vec()),
            base_remote: Some(b"origin".to_vec()),
            push_remote: Some(b"origin".to_vec()),
        };
        let settings = init_settings(&work, &overrides);
        assert_eq!(
            settings.workspace_branch,
            setting("personal/alt", SettingSource::Flag, Some("workspace/dev")),
            "--workspace over wsx.sourceBranch"
        );
        assert_eq!(
            settings.base_ref,
            setting("develop", SettingSource::Flag, Some("next")),
            "--base-ref over wsx.baseRef"
        );
        assert_eq!(
            settings.base_remote,
            setting("origin", SettingSource::Flag, None),
            "--base-remote with no key"
        );
        assert_eq!(
            settings.push_remote,
            setting("origin", SettingSource::Flag, Some("origin")),
            "--push-remote over the same key"
        );

        // The base remote's HEAD, once develop and next are gone.
        ok(git_ok(
            &scratch,
            &work,
            ["config", "--local", "--unset", "wsx.baseRef"],
        ));
        for gone in ["refs/remotes/origin/develop", "refs/remotes/origin/next"] {
            ok(git_ok(&scratch, &work, ["update-ref", "-d", gone]));
        }
        let settings = init_settings(&work, &InitOverrides::default());
        assert_eq!(
            settings.base_ref,
            setting("main", SettingSource::Inferred, None),
            "origin/HEAD"
        );

        // No origin and no key: both remotes resolve to nothing, and the
        // chain reads the local develop.
        ok(git_ok(
            &scratch,
            &work,
            ["config", "--local", "--unset", "wsx.pushRemote"],
        ));
        ok(git_ok(
            &scratch,
            &work,
            ["remote", "rename", "origin", "upstream"],
        ));
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "develop", develop.as_str()],
        ));
        let settings = init_settings(&work, &InitOverrides::default());
        for (name, remote) in [
            ("base", &settings.base_remote),
            ("push", &settings.push_remote),
        ] {
            assert_eq!(
                *remote,
                setting("", SettingSource::None, None),
                "the {name} remote with no origin"
            );
        }
        assert_eq!(
            settings.base_ref,
            setting("develop", SettingSource::Inferred, None),
            "the local rung"
        );
    }

    #[test]
    fn configured_repo_resolves_from_the_object_database() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-configured").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        let develop = tip(&scratch, &work, "refs/remotes/origin/develop");
        let next = tip(&scratch, &work, "refs/remotes/origin/next");
        let main = tip(&scratch, &work, "refs/remotes/origin/main");
        assert!(
            develop != next && next != main && develop != main,
            "the fixture's rungs share a commit: develop {develop}, next {next}, main {main}"
        );

        let model = configured(&work);
        assert_eq!(
            model.workspace_branch,
            b"workspace/dev".to_vec(),
            "workspace branch"
        );
        assert_eq!(
            model.workspace_tip.to_string(),
            tip(&scratch, &work, "refs/heads/workspace/dev"),
            "workspace tip against git show-ref"
        );
        assert_eq!(
            model.integration.branch,
            b"develop".to_vec(),
            "integration branch"
        );
        assert_eq!(
            model.integration.full_ref,
            b"refs/remotes/origin/develop".to_vec(),
            "integration ref"
        );
        let integration_tip = model.integration.tip.to_string();
        assert_eq!(
            integration_tip, develop,
            "integration tip against develop's"
        );
        assert_ne!(integration_tip, next, "integration tip is next's");
        assert_ne!(integration_tip, main, "integration tip is main's");
        assert_eq!(model.base_remote, Some(b"origin".to_vec()), "base remote");
        assert_eq!(model.push_remote, Some(b"origin".to_vec()), "push remote");
        assert_eq!(
            model.personal_paths(),
            vec![&b".wsx.conf"[..], &b".worktrees"[..], &b".planning"[..]],
            "personal paths"
        );
        assert!(
            model.is_personal(b".planning/x"),
            "is_personal(.planning/x)"
        );
        assert!(model.is_personal(b".wsx.conf"), "is_personal(.wsx.conf)");
        assert!(!model.is_personal(b".planningX"), "is_personal(.planningX)");
    }

    #[test]
    fn model_moves_with_the_workspace_tip() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-moves").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        let first = configured(&work);

        ok(git_ok(&scratch, &work, ["switch", "-q", "workspace/dev"]));
        ok(write(&work.join(".wsx.conf"), b"only notes\n"));
        ok(commit_all(&scratch, &work, "notes", T0 + 4 * TICK));
        ok(git_ok(&scratch, &work, ["switch", "-q", "main"]));

        let moved = configured(&work);
        assert_eq!(
            moved.workspace_tip.to_string(),
            tip(&scratch, &work, "refs/heads/workspace/dev"),
            "workspace tip after the commit, against git show-ref"
        );
        assert_ne!(
            moved.workspace_tip, first.workspace_tip,
            "workspace tip before and after the commit"
        );
        assert!(
            !moved.is_personal(b".planning/x"),
            "is_personal(.planning/x) after the manifest dropped it"
        );
        assert!(
            moved.is_personal(b"notes/x"),
            "is_personal(notes/x) after the manifest added it"
        );
    }

    #[test]
    fn no_source_branch_and_no_candidate_is_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-not-configured").expect("create scratch");
        let work = repo_with_remote(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "-q", "-D", "workspace/dev"],
        ));
        let repo = Repo::discover(&work).expect("discover the fixture");
        match resolve(&repo, &git_for(&repo)) {
            Ok(RepoModel::NotConfigured { inferred }) => assert!(
                inferred.is_err(),
                "inferred a model with no candidate branch: {inferred:?}"
            ),
            other => panic!("resolve: expected RepoModel::NotConfigured, got {other:?}"),
        }
    }

    /// A `ParseError` for the line `sync b` at line 2.
    fn unknown_kind() -> ParseError {
        ParseError {
            line: 2,
            text: b"sync b".to_vec(),
            problem: Problem::UnknownKind,
        }
    }

    #[test]
    fn git_failure_renders_the_inner_message() {
        let err = Error::Git(git::Error::Gix {
            what: "read refs/heads/x".to_owned(),
            message: "m".to_owned(),
        });
        assert_eq!(err.to_string(), "read refs/heads/x: m");
    }

    #[test]
    fn repeated_key_message_lists_the_values_and_the_fix() {
        let err = Error::KeyRepeated {
            key: "wsx.sourceBranch",
            values: vec![b"workspace/a".to_vec(), b"workspace/b".to_vec()],
        };
        assert_eq!(
            err.to_string(),
            "wsx.sourceBranch is set 2 times in this repository's config (workspace/a, workspace/b); \
             it must be set once.\n\
             To keep one value, run:\n\
             \tgit config --local --replace-all wsx.sourceBranch <value>"
        );
    }

    #[test]
    fn empty_key_message_names_the_key_and_the_fix() {
        let err = Error::KeyEmpty {
            key: "wsx.baseRemote",
        };
        assert_eq!(
            err.to_string(),
            "wsx.baseRemote is set but empty in this repository's config.\n\
             Set it or remove it:\n\
             \tgit config --local wsx.baseRemote <value>\n\
             \tgit config --local --unset wsx.baseRemote"
        );
    }

    #[test]
    fn not_a_branch_name_message_names_the_key_and_value() {
        let err = Error::NotABranchName {
            key: "wsx.sourceBranch",
            value: b"a..b".to_vec(),
        };
        assert_eq!(
            err.to_string(),
            "wsx.sourceBranch = a..b is not a valid branch name"
        );
    }

    #[test]
    fn no_such_remote_message_names_the_key_and_the_remote() {
        let err = Error::NoSuchRemote {
            key: "wsx.baseRemote",
            remote: b"upstream".to_vec(),
        };
        assert_eq!(
            err.to_string(),
            "wsx.baseRemote names the remote upstream, which this repository does not define.\n\
             Add it, or change the key:\n\
             \tgit remote add upstream <url>\n\
             \tgit config --local wsx.baseRemote <remote>"
        );
    }

    #[test]
    fn base_ref_missing_message_says_bare_branch_name() {
        let err = Error::BaseRefMissing {
            value: b"upstream/next".to_vec(),
            tried: b"refs/remotes/origin/upstream/next".to_vec(),
            remote: Some(b"origin".to_vec()),
        };
        assert_eq!(
            err.to_string(),
            "wsx.baseRef = upstream/next, but refs/remotes/origin/upstream/next does not exist, \
             and wsx does not fall back to another branch.\n\
             wsx.baseRef is a bare branch name resolved on the base remote \
             (wsx.baseRemote, default origin), so origin/develop means a branch literally named that.\n\
             If the branch exists there, fetch it:\n\
             \tgit fetch origin"
        );
    }

    #[test]
    fn no_integration_branch_message_lists_refs_and_every_fix() {
        let err = Error::NoIntegrationBranch {
            remote: Some(b"origin".to_vec()),
            tried: vec![
                b"refs/remotes/origin/develop".to_vec(),
                b"refs/remotes/origin/next".to_vec(),
                b"refs/remotes/origin/HEAD".to_vec(),
            ],
        };
        assert_eq!(
            err.to_string(),
            "no integration branch: none of refs/remotes/origin/develop, refs/remotes/origin/next, \
             refs/remotes/origin/HEAD names an integration branch.\n\
             Fix it with one of:\n\
             \tgit fetch origin\n\
             \tgit remote set-head origin --auto\n\
             \tgit config --local wsx.baseRef <branch>"
        );
    }

    #[test]
    fn base_ref_missing_without_a_remote_names_no_fetch() {
        let err = Error::BaseRefMissing {
            value: b"develop".to_vec(),
            tried: b"refs/heads/develop".to_vec(),
            remote: None,
        };
        assert_eq!(
            err.to_string(),
            "wsx.baseRef = develop, but refs/heads/develop does not exist, \
             and wsx does not fall back to another branch.\n\
             wsx.baseRef is a bare branch name resolved on the base remote \
             (wsx.baseRemote, default origin), so origin/develop means a branch literally named that."
        );
    }

    #[test]
    fn no_base_remote_message_names_the_key() {
        let err = Error::NoBaseRemote {
            full_ref: b"refs/heads/develop".to_vec(),
        };
        let message = err.to_string();
        assert!(
            message.starts_with(
                "no base remote is set (wsx.baseRemote is unset and this repository defines no \
                 origin), so the integration branch is the local refs/heads/develop,"
            ),
            "{message}"
        );
        assert!(
            message.ends_with("\n\tgit config --local wsx.baseRemote <remote>"),
            "{message}"
        );
    }

    #[test]
    fn only_a_missing_integration_ref_is_deferred() {
        let deferred = [
            Error::BaseRefMissing {
                value: b"develop".to_vec(),
                tried: b"refs/remotes/origin/develop".to_vec(),
                remote: Some(b"origin".to_vec()),
            },
            Error::NoIntegrationBranch {
                remote: None,
                tried: vec![b"refs/heads/develop".to_vec()],
            },
        ];
        for err in &deferred {
            assert!(err.is_missing_integration(), "{err:?}");
        }
        let refused = [
            Error::IntegrationRefSymbolic {
                full_ref: b"refs/remotes/origin/develop".to_vec(),
                target: b"refs/remotes/origin/main".to_vec(),
            },
            Error::KeyEmpty { key: BASE_REF },
        ];
        for err in &refused {
            assert!(!err.is_missing_integration(), "control: {err:?}");
        }
    }

    #[test]
    fn missing_rung_names_only_a_tried_rung() {
        let missing = Error::NoIntegrationBranch {
            remote: Some(b"origin".to_vec()),
            tried: vec![
                b"refs/remotes/origin/develop".to_vec(),
                b"refs/remotes/origin/next".to_vec(),
                b"refs/remotes/origin/HEAD".to_vec(),
            ],
        };
        assert_eq!(
            missing.missing_rung(b"develop"),
            Some(b"refs/remotes/origin/develop".to_vec())
        );
        assert_eq!(
            missing.missing_rung(b"workspace/dev"),
            None,
            "control: a branch no rung names"
        );
        let base = Error::BaseRefMissing {
            value: b"main".to_vec(),
            tried: b"refs/heads/main".to_vec(),
            remote: None,
        };
        assert_eq!(
            base.missing_rung(b"main"),
            Some(b"refs/heads/main".to_vec())
        );
        assert_eq!(
            Error::KeyEmpty { key: BASE_REF }.missing_rung(b"develop"),
            None,
            "control: not a missing integration ref"
        );
    }

    #[test]
    fn destination_matches_the_resolved_model() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-destination").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        let model = configured(&work);
        let repo = Repo::discover(&work).expect("discover the fixture");
        assert_eq!(
            super::destination(&repo, &git_for(&repo)).expect("destination"),
            Some(super::Destination {
                workspace_branch: model.workspace_branch,
                push_remote: model.push_remote,
            })
        );

        ok(git_ok(
            &scratch,
            &work,
            ["config", "--local", "--unset", "wsx.sourceBranch"],
        ));
        let repo = Repo::discover(&work).expect("discover the fixture");
        assert_eq!(
            super::destination(&repo, &git_for(&repo)).expect("destination"),
            None,
            "control: with wsx.sourceBranch unset there is no destination"
        );
    }

    #[test]
    fn no_integration_branch_without_a_remote_names_only_base_ref() {
        let err = Error::NoIntegrationBranch {
            remote: None,
            tried: vec![b"refs/heads/develop".to_vec(), b"refs/heads/next".to_vec()],
        };
        assert_eq!(
            err.to_string(),
            "no integration branch: none of refs/heads/develop, refs/heads/next \
             names an integration branch.\n\
             Name it with:\n\
             \tgit config --local wsx.baseRef <branch>"
        );
    }

    #[test]
    fn integration_ref_symbolic_message_names_both_refs_and_the_fixes() {
        let err = Error::IntegrationRefSymbolic {
            full_ref: b"refs/remotes/origin/develop".to_vec(),
            target: b"refs/remotes/origin/main".to_vec(),
        };
        assert_eq!(
            err.to_string(),
            "refs/remotes/origin/develop is a symbolic ref to refs/remotes/origin/main, \
             so it could move the base away from where the integration branch lives; \
             wsx reads the base only from a ref that holds a commit.\n\
             Remove it, or name the branch to use:\n\
             \tgit update-ref --no-deref -d refs/remotes/origin/develop\n\
             \tgit config --local wsx.baseRef <branch>"
        );
    }

    #[test]
    fn workspace_branch_missing_message_names_the_ref() {
        let err = Error::WorkspaceBranchMissing {
            branch: b"workspace/dev".to_vec(),
        };
        assert_eq!(
            err.to_string(),
            "wsx.sourceBranch = workspace/dev, but refs/heads/workspace/dev does not exist \
             in this repository.\n\
             Create or fetch the branch, or change wsx.sourceBranch."
        );
    }

    #[test]
    fn workspace_is_integration_message_names_both_branches_and_the_fix() {
        let err = Error::WorkspaceIsIntegration {
            branch: b"develop".to_vec(),
            integration_ref: b"refs/remotes/origin/develop".to_vec(),
        };
        assert_eq!(
            err.to_string(),
            "the workspace branch develop is also the integration branch \
             (refs/remotes/origin/develop); wsx needs them to be different branches.\n\
             Name another workspace branch or another integration branch:\n\
             \tgit config --local wsx.sourceBranch <branch>\n\
             \tgit config --local wsx.baseRef <branch>"
        );
    }

    #[test]
    fn zero_candidates_message_says_run_init() {
        let err = Error::WorkspaceCandidates {
            candidates: Vec::new(),
        };
        assert_eq!(
            err.to_string(),
            "no workspace branch: wsx.sourceBranch is not set and there is no local \
             workspace/* or personal/* branch.\n\
             Run wsx init."
        );
    }

    #[test]
    fn several_candidates_message_lists_them() {
        let err = Error::WorkspaceCandidates {
            candidates: vec![b"personal/b".to_vec(), b"workspace/a".to_vec()],
        };
        assert_eq!(
            err.to_string(),
            "cannot choose a workspace branch: wsx.sourceBranch is not set and several branches \
             qualify: personal/b, workspace/a.\n\
             Name one with:\n\
             \tgit config --local wsx.sourceBranch <branch>"
        );
    }

    #[test]
    fn manifest_missing_message_names_the_branch() {
        let err = Error::ManifestMissing {
            branch: b"workspace/dev".to_vec(),
        };
        assert_eq!(
            err.to_string(),
            "workspace/dev has no .wsx.conf at its tip, so wsx cannot tell which paths are personal.\n\
             Commit one on workspace/dev, or run wsx init."
        );
    }

    #[test]
    fn manifest_not_a_blob_message_names_the_kind() {
        let err = Error::ManifestNotABlob {
            branch: b"workspace/dev".to_vec(),
            kind: "symlink",
        };
        assert_eq!(
            err.to_string(),
            ".wsx.conf at the tip of workspace/dev is a symlink, not a regular file, \
             so wsx cannot read it as a manifest."
        );
    }

    /// #143: a git error inside a model error keeps git's text off indented
    /// lines, and the alternate form, which JSON carries, gives it as git wrote
    /// it. The one command a cut record's problem could hold ends inside a
    /// sentence, so it is no command line either.
    #[test]
    fn a_nested_git_error_is_relayed_and_raw_in_the_alternate_form() {
        let failed = || git::Error::GitFailed {
            argv: Vec::new(),
            status: Some(1),
            stderr: b"fatal: a\n\ttouch x".to_vec(),
        };
        let stale = git::Error::StaleWorktree {
            worktree: "/w".into(),
            git_dir: "/g".into(),
            locked: false,
        };
        let record = |err| Error::CutRecordInvalid {
            branch: b"feature/x".to_vec(),
            record_ref: b"refs/wsx/cut/feature/x".to_vec(),
            problem: Box::new(CutRecordProblem::Unreadable(err)),
        };
        let unreadable = || Error::ManifestUnreadable {
            branch: b"workspace/dev".to_vec(),
            source: failed(),
        };
        for err in [
            Error::Git(failed()),
            unreadable(),
            Error::NotConfigured {
                reason: Box::new(unreadable()),
            },
            record(failed()),
        ] {
            let text = err.to_string();
            assert!(text.contains("fatal: a\n\\ttouch x"), "{text}");
            let raw = format!("{err:#}");
            assert!(raw.contains("fatal: a\n\ttouch x"), "{raw}");
        }
        let text = record(stale).to_string();
        assert!(!text.contains("\n\tgit worktree prune,"), "{text}");
    }

    #[test]
    fn manifest_unreadable_message_names_the_branch_and_the_cause() {
        let err = Error::ManifestUnreadable {
            branch: b"workspace/dev".to_vec(),
            source: git::Error::Gix {
                what: "read .wsx.conf".to_owned(),
                message: "object missing".to_owned(),
            },
        };
        assert_eq!(
            err.to_string(),
            ".wsx.conf at the tip of workspace/dev cannot be read: read .wsx.conf: object missing"
        );
    }

    #[test]
    fn manifest_invalid_message_names_the_line() {
        let err = Error::ManifestInvalid {
            branch: b"workspace/dev".to_vec(),
            source: unknown_kind(),
        };
        assert_eq!(
            err.to_string(),
            ".wsx.conf at the tip of workspace/dev: line 2: \
             expected a comment or an \"only <path>\", \"modified <path>\" or \"shared <path>\" line: sync b"
        );
    }

    #[test]
    fn worktree_dir_invalid_message_names_the_value() {
        let err = Error::WorktreeDirInvalid {
            value: b"trees".to_vec(),
            problem: Problem::UnknownKind,
        };
        assert_eq!(
            err.to_string(),
            "wsx.worktreeDir = trees cannot name a directory in a git tree: \
             expected a comment or an \"only <path>\", \"modified <path>\" or \"shared <path>\" line"
        );
    }

    #[test]
    fn not_configured_message_wraps_the_reason_and_says_run_init() {
        let err = Error::NotConfigured {
            reason: Box::new(Error::ManifestInvalid {
                branch: b"personal/x".to_vec(),
                source: unknown_kind(),
            }),
        };
        assert_eq!(
            err.to_string(),
            "this repository is not configured for wsx: .wsx.conf at the tip of personal/x: \
             line 2: expected a comment or an \"only <path>\", \"modified <path>\" or \"shared <path>\" line: sync b\n\
             Run wsx init."
        );
    }

    #[test]
    fn escape_bytes_in_a_value_render_quoted() {
        let err = Error::NotABranchName {
            key: "wsx.sourceBranch",
            value: b"a\x1b[31mb".to_vec(),
        };
        let rendered = err.to_string();
        assert!(
            !rendered.contains('\x1b'),
            "a raw ESC byte reached the message: {rendered:?}"
        );
        assert_eq!(
            rendered,
            r#"wsx.sourceBranch = "a\033[31mb" is not a valid branch name"#
        );
    }

    #[test]
    fn command_lines_quote_a_value_for_the_shell() {
        let remote = Error::NoSuchRemote {
            key: "wsx.baseRemote",
            remote: b"$(x)".to_vec(),
        };
        assert_eq!(
            remote.to_string(),
            "wsx.baseRemote names the remote $(x), which this repository does not define.\n\
             Add it, or change the key:\n\
             \tgit remote add '$(x)' <url>\n\
             \tgit config --local wsx.baseRemote <remote>"
        );

        let symbolic = Error::IntegrationRefSymbolic {
            full_ref: b"refs/remotes/origin/a\x1bb".to_vec(),
            target: b"refs/remotes/origin/main".to_vec(),
        };
        let rendered = symbolic.to_string();
        assert!(
            !rendered.contains('\x1b'),
            "a raw ESC byte reached the message: {rendered:?}"
        );
        assert_eq!(
            rendered,
            "\"refs/remotes/origin/a\\033b\" is a symbolic ref to refs/remotes/origin/main, \
             so it could move the base away from where the integration branch lives; \
             wsx reads the base only from a ref that holds a commit.\n\
             Remove it, or name the branch to use:\n\
             \tgit update-ref --no-deref -d <ref>\n\
             \tgit config --local wsx.baseRef <branch>"
        );
    }

    /// WR-19 (#116): the `git remote set-head` command the may-be-default
    /// refusal prints carries the remote as one shell word, in both forms of
    /// the message, so a command substitution held in a remote name is not
    /// live when the advice is pasted. The prose keeps display quoting, a
    /// remote no shell quoting can carry prints `<remote>`, and a remote of
    /// bare characters prints as it is.
    #[test]
    fn may_be_default_advice_quotes_the_remote_for_the_shell() {
        // The message for `remote`, and the one line of it that holds
        // `set-head`.
        let rendered = |remote: &[u8], named_by_head: bool| {
            let message = Error::WorkspaceMayBeDefault {
                branch: b"main".to_vec(),
                remote: remote.to_vec(),
                named_by_head,
            }
            .to_string();
            let lines: Vec<String> = message
                .lines()
                .filter(|line| line.contains("set-head"))
                .map(str::to_owned)
                .collect();
            let [line] = lines.as_slice() else {
                panic!(
                    "named_by_head {named_by_head}: {} lines hold set-head, not one: {message:?}",
                    lines.len()
                );
            };
            (message, line.clone())
        };

        let hostile = "$(touch${IFS}pwned)";
        let quoted = format!("'{hostile}'");
        let command = format!("git remote set-head {quoted} --auto");
        let prose = format!("the base remote {hostile}");
        for named_by_head in [false, true] {
            let (message, line) = rendered(hostile.as_bytes(), named_by_head);
            assert!(
                line.contains(&command),
                "named_by_head {named_by_head}: the set-head line does not hold {command:?}: \
                 {line:?}"
            );
            // The quoted word itself holds `$(`, so it is taken out before
            // the line is searched for a live one.
            let outside = line.replace(&quoted, "");
            assert!(
                !outside.contains("$("),
                "named_by_head {named_by_head}: a `$(` sits outside the quoted word {quoted:?}: \
                 {line:?}"
            );
            assert!(
                message.contains(&prose),
                "named_by_head {named_by_head}: the prose does not hold {prose:?}: {message:?}"
            );
        }

        for named_by_head in [false, true] {
            let (_, line) = rendered(b"caf\xc3\xa9", named_by_head);
            assert!(
                line.contains("git remote set-head <remote> --auto"),
                "named_by_head {named_by_head}: a remote no shell quoting can carry does not \
                 print the placeholder: {line:?}"
            );
        }

        for named_by_head in [false, true] {
            let (_, line) = rendered(b"origin", named_by_head);
            assert!(
                line.contains("git remote set-head origin --auto"),
                "named_by_head {named_by_head}: a remote of bare characters is not printed as \
                 it is: {line:?}"
            );
        }
    }

    /// IN-33: the may-be-default refusal shows `refs/remotes/<remote>/HEAD`
    /// and `refs/remotes/<remote>/<branch>` each as one C-quoted unit, git's
    /// own quoting of the ref, never as a prefix spliced to a separately
    /// quoted part. A branch and remote of bare characters read as before.
    #[test]
    fn may_be_default_message_shows_each_full_ref_whole() {
        let rendered = |branch: &[u8], remote: &[u8], named_by_head: bool| {
            Error::WorkspaceMayBeDefault {
                branch: branch.to_vec(),
                remote: remote.to_vec(),
                named_by_head,
            }
            .to_string()
        };

        let message = rendered(b"caf\xc3\xa9", b"origin", true);
        assert!(
            message.contains(
                r#"refs/remotes/origin/HEAD names "refs/remotes/origin/caf\303\251", which does not exist"#
            ),
            "the branch ref is not one quoted unit: {message:?}"
        );
        assert!(
            !message.contains(r#"refs/remotes/origin/"caf"#),
            "a quoted branch is spliced to the ref prefix: {message:?}"
        );
        assert!(
            message.contains(r#"the workspace branch "caf\303\251""#),
            "the prose does not name the branch with display quoting: {message:?}"
        );

        let message = rendered(b"main", b"caf\xc3\xa9", true);
        assert!(
            message.contains(
                r#""refs/remotes/caf\303\251/HEAD" names "refs/remotes/caf\303\251/main", which does not exist"#
            ),
            "named_by_head true: each ref is not one quoted unit: {message:?}"
        );
        assert!(
            !message.contains(r#"refs/remotes/"caf"#),
            "named_by_head true: a quoted remote is spliced to the ref prefix: {message:?}"
        );

        let message = rendered(b"main", b"caf\xc3\xa9", false);
        assert!(
            message.contains(
                r#"because "refs/remotes/caf\303\251/HEAD" is missing or names no existing branch"#
            ),
            "named_by_head false: the HEAD ref is not one quoted unit: {message:?}"
        );
        assert!(
            !message.contains(r#"refs/remotes/"caf"#),
            "named_by_head false: a quoted remote is spliced to the ref prefix: {message:?}"
        );

        let message = rendered(b"main", b"origin", true);
        assert!(
            message.contains(
                "refs/remotes/origin/HEAD names refs/remotes/origin/main, which does not exist"
            ),
            "a branch and remote of bare characters do not read as before: {message:?}"
        );
    }

    /// The variable a parent hands `state_child`: the directory it discovers
    /// from.
    const START_VAR: &str = "WSX_TEST_START";

    /// The full libtest path of a child half in this module.
    fn child_path(name: &str) -> String {
        format!("model::tests::{name}")
    }

    /// Appends `text` to `<work>/.git/config`. Run it before
    /// `Repo::discover`.
    fn append_config(work: &Path, text: &[u8]) {
        let path = work.join(".git/config");
        let mut config =
            std::fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
        config.extend_from_slice(text);
        ok(write(&path, &config));
    }

    /// What `resolve` answers for `work`, discovered in this process.
    fn resolved(work: &Path) -> Result<RepoModel, Error> {
        let repo = Repo::discover(work).expect("discover the fixture");
        resolve(&repo, &git_for(&repo))
    }

    /// `git config <args>` in `work`: its exit code and stdout.
    fn git_config(scratch: &Scratch, work: &Path, args: &[&str]) -> (Option<i32>, Vec<u8>) {
        let mut argv = vec!["config"];
        argv.extend_from_slice(args);
        let output = ok(testing::git(scratch, work, &argv));
        (output.status.code(), output.stdout)
    }

    /// Runs `state_child` on `work` with the scratch environment.
    fn state_child_output(scratch: &Scratch, work: &Path) -> Output {
        state_child_output_with(scratch, work, &[])
    }

    /// Runs `state_child` on `work` with the scratch environment plus each
    /// `(name, value)` in `extra`.
    fn state_child_output_with(scratch: &Scratch, work: &Path, extra: &[(&str, &str)]) -> Output {
        let mut env = scratch.env.clone();
        env.extend(
            extra
                .iter()
                .map(|(name, value)| ((*name).into(), (*value).into())),
        );
        env.push((START_VAR.into(), work.into()));
        ok(testing::reexec(
            &child_path("state_child"),
            &env,
            &scratch.root,
            b"",
        ))
    }

    /// Runs `state_child` on `work` with the scratch environment and returns
    /// its `state` marker, with its `error` marker when it printed one.
    fn child_state(scratch: &Scratch, work: &Path) -> String {
        child_state_with(scratch, work, &[])
    }

    /// `child_state` with each `(name, value)` in `extra` added to the
    /// child's environment.
    fn child_state_with(scratch: &Scratch, work: &Path, extra: &[(&str, &str)]) -> String {
        let child = state_child_output_with(scratch, work, extra);
        let state = ok(testing::marker(&child, "state"));
        match testing::marker(&child, "error") {
            Ok(error) => format!("{state}: {error}"),
            Err(_) => state,
        }
    }

    /// A repeated `wsx.sourceBranch` is refused, naming every value in order,
    /// rather than resolved by git's last-one-wins (D-18): the key is set, so
    /// the repository is configured (D-15) and the refusal is an `Err`.
    #[test]
    fn repeated_source_branch_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-key-repeated").expect("create scratch");
        let work = repo_with_remote(&scratch);
        for value in ["workspace/other", "workspace/dev"] {
            ok(git_ok(
                &scratch,
                &work,
                ["config", "--local", "--add", "wsx.sourceBranch", value],
            ));
        }
        match resolved(&work) {
            Err(Error::KeyRepeated { key, values }) => {
                assert_eq!(key, "wsx.sourceBranch");
                assert_eq!(
                    values,
                    [b"workspace/other".to_vec(), b"workspace/dev".to_vec()]
                );
            }
            other => panic!("resolve: expected Err(KeyRepeated), got {other:?}"),
        }
    }

    /// `wsx.sourceBranch=` is refused as empty (D-18), not read as unset.
    #[test]
    fn empty_source_branch_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-key-empty").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "");
        match resolved(&work) {
            Err(Error::KeyEmpty { key }) => assert_eq!(key, "wsx.sourceBranch"),
            other => panic!("resolve: expected Err(KeyEmpty), got {other:?}"),
        }
    }

    /// A `sourceBranch` line with no `=` under `[wsx]` is the same empty
    /// value, as `git config --local --get` prints it, and is refused alike.
    #[test]
    fn source_branch_without_a_value_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-key-no-value").expect("create scratch");
        let work = repo_with_remote(&scratch);
        append_config(&work, b"[wsx]\n\tsourceBranch\n");
        assert_eq!(
            git_config(&scratch, &work, &["--local", "--get", "wsx.sourceBranch"]),
            (Some(0), b"\n".to_vec())
        );
        match resolved(&work) {
            Err(Error::KeyEmpty { key }) => assert_eq!(key, "wsx.sourceBranch"),
            other => panic!("resolve: expected Err(KeyEmpty), got {other:?}"),
        }
    }

    /// D-18 applies to each key this phase reads, not to the `wsx` section:
    /// an empty `wsx.protectedBranches` (GUARD-05's way to turn that guard
    /// off) and a repeated `wsx.other`, both present as git reads them,
    /// leave a configured repository configured.
    #[test]
    fn keys_this_phase_does_not_read_are_not_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-other-keys").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, "wsx.protectedBranches", "");
        for value in ["a", "b"] {
            ok(git_ok(
                &scratch,
                &work,
                ["config", "--local", "--add", "wsx.other", value],
            ));
        }
        assert_eq!(
            git_config(
                &scratch,
                &work,
                &["--local", "--get-all", "wsx.protectedBranches"]
            ),
            (Some(0), b"\n".to_vec())
        );
        assert_eq!(
            git_config(&scratch, &work, &["--local", "--get-all", "wsx.other"]),
            (Some(0), b"a\nb\n".to_vec())
        );
        configured(&work);
    }

    /// `wsx.sourceBranch` in global config leaves the repository not
    /// configured (D-01): plain `git config --get` returns it and
    /// `--local --get` does not, and `resolve` in a child with the scratch
    /// environment reports `NotConfigured`.
    #[test]
    fn global_source_branch_does_not_configure() {
        let scratch = Scratch::new("model-global-key").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let global = scratch.home.join(".gitconfig");
        let mut config = std::fs::read(&global).expect("read the scratch global config");
        config.extend_from_slice(b"[wsx]\n\tsourceBranch = workspace/dev\n");
        ok(write(&global, &config));

        assert_eq!(
            git_config(&scratch, &work, &["--get", "wsx.sourceBranch"]),
            (Some(0), b"workspace/dev\n".to_vec())
        );
        assert_eq!(
            git_config(&scratch, &work, &["--local", "--get", "wsx.sourceBranch"]),
            (Some(1), Vec::new())
        );
        assert_eq!(child_state(&scratch, &work), "not-configured");
    }

    /// The control for the child: the same child reports `configured` for
    /// the value set in the repository's own config.
    #[test]
    fn local_source_branch_configures_the_same_child() {
        let scratch = Scratch::new("model-local-key-child").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        assert_eq!(child_state(&scratch, &work), "configured");
    }

    /// `wsx.sourceBranch` in an `include.path` file leaves the repository
    /// not configured (D-01, A1), while `git config --local --includes`
    /// returns it.
    #[test]
    fn included_source_branch_does_not_configure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-included-key").expect("create scratch");
        let work = repo_with_remote(&scratch);
        ok(write(
            &work.join(".git/extra.conf"),
            b"[wsx]\n\tsourceBranch = workspace/dev\n",
        ));
        append_config(&work, b"[include]\n\tpath = extra.conf\n");
        assert_eq!(
            git_config(
                &scratch,
                &work,
                &["--local", "--includes", "--get", "wsx.sourceBranch"]
            ),
            (Some(0), b"workspace/dev\n".to_vec())
        );
        match resolved(&work) {
            Ok(RepoModel::NotConfigured { .. }) => {}
            other => panic!("resolve: expected RepoModel::NotConfigured, got {other:?}"),
        }
    }

    /// `remote` as `state_child` prints it: the name, or `<none>`.
    fn remote_marker(remote: Option<&[u8]>) -> String {
        remote.map_or_else(
            || "<none>".to_owned(),
            |name| String::from_utf8_lossy(name).into_owned(),
        )
    }

    /// Adds `upstream`, `<root>/fork-source`, to `work` and fetches it, and
    /// returns `fork-source`'s path. `fork-source` is a clone of `source`
    /// whose `develop` gains one commit of its own, so
    /// `refs/remotes/upstream/develop` and `refs/remotes/origin/develop` hold
    /// different commits, and both differ from `origin/main` and
    /// `origin/next`: a test can tell which remote's and which rung's tip a
    /// resolved base took. Asserts those four tips distinct before it
    /// returns, the control that the fixture can tell them apart.
    fn with_fork(scratch: &Scratch, work: &Path) -> PathBuf {
        ok(git_ok(
            scratch,
            &scratch.root,
            ["clone", "-q", "source", "fork-source"],
        ));
        let fork = scratch.root.join("fork-source");
        ok(git_ok(
            scratch,
            &fork,
            ["switch", "-q", "-c", "develop", "origin/develop"],
        ));
        ok(write(&fork.join("u.txt"), b"u\n"));
        ok(commit_all(
            scratch,
            &fork,
            "upstream develop",
            T0 + 4 * TICK,
        ));
        ok(git_ok(scratch, &fork, ["switch", "-q", "main"]));
        ok(git_ok(
            scratch,
            work,
            [
                OsStr::new("remote"),
                OsStr::new("add"),
                OsStr::new("upstream"),
                fork.as_os_str(),
            ],
        ));
        ok(git_ok(scratch, work, ["fetch", "-q", "upstream"]));

        let refs = [
            "refs/remotes/upstream/develop",
            "refs/remotes/origin/develop",
            "refs/remotes/origin/next",
            "refs/remotes/origin/main",
        ];
        let tips = refs.map(|full| tip(scratch, work, full));
        let distinct: BTreeSet<&String> = tips.iter().collect();
        assert_eq!(
            distinct.len(),
            tips.len(),
            "the fork fixture's candidates share a commit: {refs:?} hold {tips:?}"
        );
        fork
    }

    /// Asserts `integration` is `develop` read from `full_ref`, its tip the
    /// id `git show-ref --verify <full_ref>` prints and not the tip of any
    /// ref in `rejected`, each of which must exist.
    fn assert_integration(
        scratch: &Scratch,
        work: &Path,
        integration: &Integration,
        full_ref: &str,
        rejected: &[&str],
    ) {
        assert_resolved(scratch, work, integration, "develop", full_ref, rejected);
    }

    /// Asserts `integration` is `branch` read from `full_ref`, its tip the
    /// id `git show-ref --verify <full_ref>` prints and not the tip of any
    /// ref in `rejected`, each of which must exist: the candidates the chain
    /// passed over or must ignore, so a right label on a wrong tip fails.
    fn assert_resolved(
        scratch: &Scratch,
        work: &Path,
        integration: &Integration,
        branch: &str,
        full_ref: &str,
        rejected: &[&str],
    ) {
        assert_eq!(
            integration.branch,
            branch.as_bytes().to_vec(),
            "integration branch"
        );
        assert_eq!(
            integration.full_ref,
            full_ref.as_bytes().to_vec(),
            "integration ref"
        );
        let got = integration.tip.to_string();
        assert_eq!(
            got,
            tip(scratch, work, full_ref),
            "integration tip against git show-ref --verify {full_ref}"
        );
        for other in rejected {
            assert_ne!(
                got,
                tip(scratch, work, other),
                "integration tip is {other}'s"
            );
        }
    }

    /// A fork layout: the base from `upstream` and the push remote `origin`,
    /// each from its own key (D-02, D-05), with the integration branch read
    /// from `upstream`'s tracking ref, not `origin`'s.
    #[test]
    fn fork_layout_resolves_each_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-fork-layout").expect("create scratch");
        let work = repo_with_remote(&scratch);
        with_fork(&scratch, &work);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, BASE_REMOTE, "upstream");
        set_config(&scratch, &work, PUSH_REMOTE, "origin");

        let model = configured(&work);
        assert_eq!(model.base_remote, Some(b"upstream".to_vec()), "base remote");
        assert_eq!(model.push_remote, Some(b"origin".to_vec()), "push remote");
        assert_integration(
            &scratch,
            &work,
            &model.integration,
            "refs/remotes/upstream/develop",
            &["refs/remotes/origin/develop", "refs/remotes/upstream/main"],
        );
    }

    /// `wsx.pushRemote` alone moves only the push remote: the base still
    /// defaults to `origin`.
    #[test]
    fn push_remote_can_differ_from_a_default_base() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-push-only").expect("create scratch");
        let work = repo_with_remote(&scratch);
        with_fork(&scratch, &work);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, PUSH_REMOTE, "upstream");

        let model = configured(&work);
        assert_eq!(model.base_remote, Some(b"origin".to_vec()), "base remote");
        assert_eq!(model.push_remote, Some(b"upstream".to_vec()), "push remote");
        assert_integration(
            &scratch,
            &work,
            &model.integration,
            "refs/remotes/origin/develop",
            &[
                "refs/remotes/upstream/develop",
                "refs/remotes/origin/next",
                "refs/remotes/origin/main",
            ],
        );
    }

    /// With neither key set, both remotes are `origin` (D-02).
    #[test]
    fn remotes_default_to_origin() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-remote-defaults").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");

        let model = configured(&work);
        assert_eq!(model.base_remote, Some(b"origin".to_vec()), "base remote");
        assert_eq!(model.push_remote, Some(b"origin".to_vec()), "push remote");
        assert_integration(
            &scratch,
            &work,
            &model.integration,
            "refs/remotes/origin/develop",
            &["refs/remotes/origin/next", "refs/remotes/origin/main"],
        );
    }

    /// `remote.pushDefault` names where any `git push` goes, not where wsx
    /// pushes a PR branch: set to `upstream` in local config, it leaves the
    /// push remote `origin` (D-02).
    #[test]
    fn push_default_is_not_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-push-default").expect("create scratch");
        let work = repo_with_remote(&scratch);
        with_fork(&scratch, &work);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, "remote.pushDefault", "upstream");
        assert_eq!(
            git_config(&scratch, &work, &["--local", "--get", "remote.pushDefault"]),
            (Some(0), b"upstream\n".to_vec())
        );

        let model = configured(&work);
        assert_eq!(model.push_remote, Some(b"origin".to_vec()), "push remote");
        assert_eq!(model.base_remote, Some(b"origin".to_vec()), "base remote");
        assert_integration(
            &scratch,
            &work,
            &model.integration,
            "refs/remotes/origin/develop",
            &["refs/remotes/upstream/develop"],
        );
    }

    /// The `NoSuchRemote` key and remote `resolve` refuses the fixture with
    /// once `key` names the remote `nope`, which it does not define; fails
    /// the test on any other answer. The fixture defines `origin`, so a
    /// fallback to it would resolve.
    fn refused_remote(name: &str, key: &str) -> (&'static str, Vec<u8>) {
        let scratch = Scratch::new(name).expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, key, "nope");
        match resolved(&work) {
            Err(Error::NoSuchRemote { key, remote }) => (key, remote),
            other => panic!("resolve: expected Err(NoSuchRemote), got {other:?}"),
        }
    }

    /// `wsx.baseRemote` naming a remote this repository does not define is
    /// refused by key and name, with no fallback to `origin` (D-03).
    #[test]
    fn missing_base_remote_names_the_key_and_the_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        assert_eq!(
            refused_remote("model-missing-base", BASE_REMOTE),
            ("wsx.baseRemote", b"nope".to_vec())
        );
    }

    /// The same for `wsx.pushRemote`.
    #[test]
    fn missing_push_remote_names_the_key_and_the_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        assert_eq!(
            refused_remote("model-missing-push", PUSH_REMOTE),
            ("wsx.pushRemote", b"nope".to_vec())
        );
    }

    /// With no key and no `origin`, there is no base or push remote, though
    /// the repository has a remote under another name (D-04), and the
    /// integration branch comes from local refs (D-07).
    #[test]
    fn no_origin_means_no_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-no-origin").expect("create scratch");
        let work = repo_with_remote(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "-q", "develop", "refs/remotes/origin/develop"],
        ));
        ok(git_ok(
            &scratch,
            &work,
            ["remote", "rename", "origin", "upstream"],
        ));
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        assert_eq!(
            ok(git_ok(&scratch, &work, ["remote"])),
            b"upstream\n".to_vec(),
            "git remote, the control that another remote exists"
        );

        let model = configured(&work);
        assert_eq!(model.base_remote, None, "base remote");
        assert_eq!(model.push_remote, None, "push remote");
        assert_integration(
            &scratch,
            &work,
            &model.integration,
            "refs/heads/develop",
            &["refs/heads/main"],
        );
    }

    /// With `origin` and `upstream` and no key, the base is `origin` (D-05).
    #[test]
    fn upstream_is_preferred_nowhere() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-upstream-nowhere").expect("create scratch");
        let work = repo_with_remote(&scratch);
        with_fork(&scratch, &work);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");

        let model = configured(&work);
        assert_eq!(model.base_remote, Some(b"origin".to_vec()), "base remote");
        assert_eq!(model.push_remote, Some(b"origin".to_vec()), "push remote");
        assert_integration(
            &scratch,
            &work,
            &model.integration,
            "refs/remotes/origin/develop",
            &[
                "refs/remotes/upstream/develop",
                "refs/remotes/origin/next",
                "refs/remotes/origin/main",
            ],
        );
    }

    /// When only `upstream` holds an integration branch and no key names it,
    /// the refusal names `origin` and every ref tried is `origin`'s: wsx
    /// never turns to another remote (D-05).
    #[test]
    fn upstream_is_not_auto_detected() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-upstream-not-detected").expect("create scratch");
        let work = repo_with_remote(&scratch);
        with_fork(&scratch, &work);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        for full in ["refs/remotes/origin/develop", "refs/remotes/origin/next"] {
            ok(git_ok(&scratch, &work, ["update-ref", "-d", full]));
        }
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", "--no-deref", "-d", "refs/remotes/origin/HEAD"],
        ));
        // Controls: upstream's develop is there to be found, and deleting
        // the symbolic HEAD left the branch it named.
        tip(&scratch, &work, "refs/remotes/upstream/develop");
        tip(&scratch, &work, "refs/remotes/origin/main");

        match resolved(&work) {
            Err(Error::NoIntegrationBranch { remote, tried }) => {
                assert_eq!(remote, Some(b"origin".to_vec()), "remote");
                assert!(!tried.is_empty(), "no ref tried");
                for full in &tried {
                    assert!(
                        full.starts_with(b"refs/remotes/origin/"),
                        "tried a ref that is not origin's: {}",
                        String::from_utf8_lossy(full)
                    );
                }
            }
            other => panic!("resolve: expected Err(NoIntegrationBranch), got {other:?}"),
        }
    }

    /// `wsx.baseRemote` set twice is refused with both values (D-18).
    #[test]
    fn repeated_base_remote_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-base-repeated").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        for value in ["origin", "nope"] {
            ok(git_ok(
                &scratch,
                &work,
                ["config", "--local", "--add", BASE_REMOTE, value],
            ));
        }
        match resolved(&work) {
            Err(Error::KeyRepeated { key, values }) => {
                assert_eq!(key, "wsx.baseRemote");
                assert_eq!(values, [b"origin".to_vec(), b"nope".to_vec()]);
            }
            other => panic!("resolve: expected Err(KeyRepeated), got {other:?}"),
        }
    }

    /// `wsx.pushRemote=` is refused as empty (D-18), not read as unset.
    #[test]
    fn empty_push_remote_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-push-empty").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, PUSH_REMOTE, "");
        match resolved(&work) {
            Err(Error::KeyEmpty { key }) => assert_eq!(key, "wsx.pushRemote"),
            other => panic!("resolve: expected Err(KeyEmpty), got {other:?}"),
        }
    }

    /// A remote named `a/b` resolves its base from `refs/remotes/a/b/`.
    #[test]
    fn remote_name_with_a_slash_resolves() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-slash-remote").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let fork = with_fork(&scratch, &work);
        ok(git_ok(
            &scratch,
            &work,
            [
                OsStr::new("remote"),
                OsStr::new("add"),
                OsStr::new("a/b"),
                fork.as_os_str(),
            ],
        ));
        ok(git_ok(&scratch, &work, ["fetch", "-q", "a/b"]));
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        set_config(&scratch, &work, BASE_REMOTE, "a/b");

        let model = configured(&work);
        assert_eq!(model.base_remote, Some(b"a/b".to_vec()), "base remote");
        assert_integration(
            &scratch,
            &work,
            &model.integration,
            "refs/remotes/a/b/develop",
            &["refs/remotes/origin/develop"],
        );
    }

    /// A global `[remote "origin"]` section in a repository with no origin
    /// does not make one: the base comes from local `develop` (D-04, A2)
    /// rather than failing against a remote this repository lacks. Run in a
    /// child, since the section is global config; `git remote` listing
    /// `origin` is the control that the section is seen.
    #[test]
    fn global_origin_section_does_not_hide_local_branches() {
        let scratch = Scratch::new("model-global-origin").expect("create scratch");
        let work = repo_with_remote(&scratch);
        ok(git_ok(
            &scratch,
            &work,
            ["branch", "-q", "develop", "refs/remotes/origin/develop"],
        ));
        ok(git_ok(&scratch, &work, ["remote", "remove", "origin"]));
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        let global = scratch.home.join(".gitconfig");
        let mut config = std::fs::read(&global).expect("read the scratch global config");
        config.extend_from_slice(b"[remote \"origin\"]\n\tprune = true\n");
        ok(write(&global, &config));
        assert_eq!(
            ok(git_ok(&scratch, &work, ["remote"])),
            b"origin\n".to_vec(),
            "git remote does not list the global section, so this test shows nothing"
        );

        let child = state_child_output(&scratch, &work);
        let state = ok(testing::marker(&child, "state"));
        assert_eq!(
            state,
            "configured",
            "child error: {:?}",
            testing::marker(&child, "error")
        );
        assert_eq!(ok(testing::marker(&child, "base_remote")), "<none>");
        assert_eq!(ok(testing::marker(&child, "push_remote")), "<none>");
    }

    /// `repo_with_remote` with `wsx.sourceBranch=workspace/dev`, so the
    /// repository is configured and resolving it reaches the chain.
    fn chain_repo(scratch: &Scratch) -> PathBuf {
        let work = repo_with_remote(scratch);
        set_config(scratch, &work, "wsx.sourceBranch", "workspace/dev");
        work
    }

    /// `git <args>` in `work`; fails the test when git fails.
    fn run(scratch: &Scratch, work: &Path, args: &[&str]) -> Vec<u8> {
        ok(git_ok(scratch, work, args))
    }

    /// `git <args>` in `work`: its exit code, whatever it is.
    fn exit_code(scratch: &Scratch, work: &Path, args: &[&str]) -> Option<i32> {
        ok(testing::git(scratch, work, args)).status.code()
    }

    /// Deletes each direct ref in `fulls` from `work`.
    fn delete_refs(scratch: &Scratch, work: &Path, fulls: &[&str]) {
        for full in fulls {
            run(scratch, work, &["update-ref", "-d", full]);
        }
    }

    /// The integration branch `resolve` gives for `work`.
    fn integration_of(work: &Path) -> Integration {
        configured(work).integration
    }

    /// The error `resolve` refuses `work` with; fails the test when it
    /// resolves.
    fn refusal(work: &Path) -> Error {
        match resolved(work) {
            Err(err) => err,
            Ok(answer) => panic!("resolve: expected an error, got {answer:?}"),
        }
    }

    /// The `remote` and `tried` of `err`, which must be
    /// `Error::NoIntegrationBranch`.
    fn no_integration(err: &Error) -> (Option<&[u8]>, Vec<String>) {
        match err {
            Error::NoIntegrationBranch { remote, tried } => (
                remote.as_deref(),
                tried
                    .iter()
                    .map(|full| String::from_utf8_lossy(full).into_owned())
                    .collect(),
            ),
            other => panic!("resolve: expected Err(NoIntegrationBranch), got {other:?}"),
        }
    }

    /// Asserts `err` is `Error::IntegrationRefSymbolic` naming `full_ref`
    /// and its `target`.
    fn assert_symbolic(err: &Error, full_ref: &str, target: &str) {
        match err {
            Error::IntegrationRefSymbolic {
                full_ref: got_ref,
                target: got_target,
            } => {
                assert_eq!(
                    String::from_utf8_lossy(got_ref),
                    full_ref,
                    "the symbolic ref named"
                );
                assert_eq!(
                    String::from_utf8_lossy(got_target),
                    target,
                    "the target named"
                );
            }
            other => panic!("resolve: expected Err(IntegrationRefSymbolic), got {other:?}"),
        }
    }

    /// S5: `HEAD` a filesystem symlink to `refs/heads/main` and `origin`
    /// defined only in an `includeIf.onbranch:main` file. git follows the
    /// symlink, applies the include and lists `origin`, so `origin` is the
    /// base remote. Control: with the symlink aimed at another branch, git
    /// lists no remote and the model has no base remote.
    #[test]
    fn onbranch_remote_under_a_symlinked_head_counts_as_git_does() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-onbranch-remote").expect("create scratch");
        let work = chain_repo(&scratch);
        run(
            &scratch,
            &work,
            &["config", "--remove-section", "remote.origin"],
        );
        let include = format!(
            "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
            scratch.root.join("source").display()
        );
        ok(write(&work.join(".git/remote.inc"), include.as_bytes()));
        run(
            &scratch,
            &work,
            &["config", "includeIf.onbranch:main.path", "remote.inc"],
        );
        let head = work.join(".git/HEAD");
        let point_head_at = |target: &str| {
            std::fs::remove_file(&head)
                .unwrap_or_else(|err| panic!("remove {}: {err}", head.display()));
            std::os::unix::fs::symlink(target, &head)
                .unwrap_or_else(|err| panic!("symlink {} -> {target}: {err}", head.display()));
        };
        point_head_at("refs/heads/main");

        assert_eq!(
            run(&scratch, &work, &["symbolic-ref", "HEAD"]),
            b"refs/heads/main\n"
        );
        assert_eq!(run(&scratch, &work, &["remote"]), b"origin\n");
        assert_eq!(
            configured(&work).base_remote.as_deref(),
            Some(b"origin".as_slice())
        );

        point_head_at("refs/heads/workspace/dev");
        assert_eq!(run(&scratch, &work, &["remote"]), b"");
        assert_eq!(no_integration(&refusal(&work)).0, None);
    }

    const ORIGIN_DEVELOP: &str = "refs/remotes/origin/develop";
    const ORIGIN_NEXT: &str = "refs/remotes/origin/next";
    const ORIGIN_MAIN: &str = "refs/remotes/origin/main";
    const ORIGIN_HEAD: &str = "refs/remotes/origin/HEAD";
    const ORIGIN_ALIAS: &str = "refs/remotes/origin/alias";
    const WORKSPACE: &str = "refs/heads/workspace/dev";

    /// D-06: `develop` on the base remote wins over the remote default,
    /// which `git symbolic-ref` shows names `origin/main`.
    #[test]
    fn develop_beats_the_remote_default() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-develop").expect("create scratch");
        let work = chain_repo(&scratch);
        assert_eq!(
            run(&scratch, &work, &["symbolic-ref", ORIGIN_HEAD]),
            b"refs/remotes/origin/main\n".to_vec(),
            "git symbolic-ref {ORIGIN_HEAD}"
        );
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "develop",
            ORIGIN_DEVELOP,
            &[ORIGIN_NEXT, ORIGIN_MAIN],
        );
    }

    /// D-06: with no `develop` tracking ref, `next` is the next rung.
    #[test]
    fn next_follows_develop() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-next").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP]);
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "next",
            ORIGIN_NEXT,
            &[ORIGIN_MAIN],
        );
    }

    /// D-06: with neither, the branch `<remote>/HEAD` names, read from its
    /// own tracking ref; the control that an ordinary remote default
    /// resolves.
    #[test]
    fn remote_default_follows_next() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-default").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "main",
            ORIGIN_MAIN,
            &[WORKSPACE],
        );
    }

    /// D-06: a local `develop` does not stand in for a missing tracking ref
    /// while a base remote exists; neither its label nor its commit is used.
    #[test]
    fn local_develop_does_not_redirect_a_remote_base() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-local-develop").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["branch", "develop", ORIGIN_DEVELOP]);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP]);
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "next",
            ORIGIN_NEXT,
            &["refs/heads/develop", ORIGIN_MAIN],
        );
    }

    /// D-07, the control for the test above: with no remote, the same local
    /// `develop` is the integration branch.
    #[test]
    fn local_branches_count_only_without_a_base_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-local-only").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["branch", "develop", ORIGIN_DEVELOP]);
        run(&scratch, &work, &["remote", "remove", "origin"]);
        let model = configured(&work);
        assert_eq!(model.base_remote, None, "base remote");
        assert_resolved(
            &scratch,
            &work,
            &model.integration,
            "develop",
            "refs/heads/develop",
            &["refs/heads/main"],
        );
    }

    /// D-07: with no remote, a local `develop` beats a local `next`.
    #[test]
    fn local_develop_beats_local_next() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-local-both").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["branch", "develop", ORIGIN_DEVELOP]);
        run(&scratch, &work, &["branch", "next", ORIGIN_NEXT]);
        run(&scratch, &work, &["remote", "remove", "origin"]);
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "develop",
            "refs/heads/develop",
            &["refs/heads/next", "refs/heads/main"],
        );
    }

    /// D-07: with no remote and no local `develop`, the local `next`.
    #[test]
    fn local_next_follows_local_develop() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-local-next").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["branch", "next", ORIGIN_NEXT]);
        run(&scratch, &work, &["remote", "remove", "origin"]);
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "next",
            "refs/heads/next",
            &["refs/heads/main"],
        );
    }

    /// D-09: with no rung present, the error lists the three refs tried, in
    /// order, and names both fixes.
    #[test]
    fn no_integration_branch_lists_the_refs_tried() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-none").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(
            &scratch,
            &work,
            &["update-ref", "--no-deref", "-d", ORIGIN_HEAD],
        );

        let err = refusal(&work);
        let (remote, tried) = no_integration(&err);
        assert_eq!(remote, Some(&b"origin"[..]), "remote");
        assert_eq!(tried, [ORIGIN_DEVELOP, ORIGIN_NEXT, ORIGIN_HEAD], "tried");
        let rendered = err.to_string();
        for fix in ["git remote set-head origin --auto", "wsx.baseRef"] {
            assert!(rendered.contains(fix), "{rendered:?} does not name {fix:?}");
        }
    }

    /// D-09: an existing `origin/main` is never guessed as the default.
    #[test]
    fn main_is_never_guessed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-no-main").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(
            &scratch,
            &work,
            &["update-ref", "--no-deref", "-d", ORIGIN_HEAD],
        );
        tip(&scratch, &work, ORIGIN_MAIN);
        tip(&scratch, &work, "refs/heads/main");

        let (_, tried) = no_integration(&refusal(&work));
        assert!(
            !tried.iter().any(|full| full.ends_with("/main")),
            "tried main: {tried:?}"
        );
    }

    /// D-09: with no remote, an existing local `main` is not guessed either.
    #[test]
    fn local_main_is_never_guessed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-no-local-main").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["remote", "remove", "origin"]);
        tip(&scratch, &work, "refs/heads/main");

        let err = refusal(&work);
        let (remote, tried) = no_integration(&err);
        assert_eq!(remote, None, "remote");
        assert_eq!(tried, ["refs/heads/develop", "refs/heads/next"], "tried");
    }

    /// D-09: a `<remote>/HEAD` naming a deleted branch, which git cannot
    /// resolve, is no default.
    #[test]
    fn dangling_remote_head_is_not_a_default() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-dangling-head").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_HEAD, "refs/remotes/origin/gone"],
        );
        assert_ne!(
            exit_code(&scratch, &work, &["rev-parse", "--verify", ORIGIN_HEAD]),
            Some(0),
            "git rev-parse --verify {ORIGIN_HEAD} resolved the dangling HEAD"
        );

        let (_, tried) = no_integration(&refusal(&work));
        assert!(
            tried.iter().any(|full| full == ORIGIN_HEAD),
            "tried {tried:?}"
        );
    }

    /// D-09: a `<remote>/HEAD` holding an object id names no branch.
    #[test]
    fn object_remote_head_is_not_a_default() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-object-head").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        let main = tip(&scratch, &work, ORIGIN_MAIN);
        run(
            &scratch,
            &work,
            &["update-ref", "--no-deref", ORIGIN_HEAD, main.as_str()],
        );
        assert_ne!(
            exit_code(&scratch, &work, &["symbolic-ref", "-q", ORIGIN_HEAD]),
            Some(0),
            "git symbolic-ref {ORIGIN_HEAD}: HEAD is still symbolic"
        );
        assert_eq!(tip(&scratch, &work, ORIGIN_HEAD), main, "HEAD's id");

        let (_, tried) = no_integration(&refusal(&work));
        assert!(
            tried.iter().any(|full| full == ORIGIN_HEAD),
            "tried {tried:?}"
        );
    }

    /// D-09: a `<remote>/HEAD` naming a local branch is no default, and the
    /// error says none of the refs names an integration branch, never that
    /// this existing `HEAD` does not exist.
    #[test]
    fn remote_head_outside_the_remote_is_not_a_default() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-outside-head").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_HEAD, "refs/heads/main"],
        );
        assert_eq!(
            run(&scratch, &work, &["symbolic-ref", ORIGIN_HEAD]),
            b"refs/heads/main\n".to_vec(),
            "git symbolic-ref {ORIGIN_HEAD}, the control that HEAD exists"
        );

        let err = refusal(&work);
        let (_, tried) = no_integration(&err);
        assert!(
            tried.iter().any(|full| full == ORIGIN_HEAD),
            "tried {tried:?}"
        );
        let rendered = err.to_string();
        assert!(rendered.contains(ORIGIN_HEAD), "{rendered:?}");
        assert!(
            rendered.contains("names an integration branch"),
            "{rendered:?}"
        );
        assert!(
            !rendered.contains("exist"),
            "{rendered:?} says a ref that exists does not"
        );
    }

    /// D-10: a stale `<remote>/HEAD` is used as is. The source renamed its
    /// default to `trunk` and nothing was fetched, so `HEAD` still names
    /// `origin/main`, whose tracking ref exists.
    #[test]
    fn stale_remote_head_is_accepted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-stale-head").expect("create scratch");
        let work = chain_repo(&scratch);
        let source = scratch.root.join("source");
        run(&scratch, &source, &["branch", "-m", "main", "trunk"]);
        assert_eq!(
            run(&scratch, &source, &["symbolic-ref", "HEAD"]),
            b"refs/heads/trunk\n".to_vec(),
            "the source's default"
        );
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        assert_eq!(
            run(&scratch, &work, &["symbolic-ref", ORIGIN_HEAD]),
            b"refs/remotes/origin/main\n".to_vec(),
            "git symbolic-ref {ORIGIN_HEAD} after the rename"
        );

        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "main",
            ORIGIN_MAIN,
            &[WORKSPACE],
        );
    }

    /// D-09: resolution reads only local refs: with the remote's directory
    /// deleted, the remote default resolves to the same answer, tip
    /// included.
    #[test]
    fn resolution_needs_no_remote_to_be_reachable() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-unreachable").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        let before = integration_of(&work);
        let source = scratch.root.join("source");
        std::fs::remove_dir_all(&source)
            .unwrap_or_else(|err| panic!("remove {}: {err}", source.display()));
        assert!(!source.exists(), "the remote's directory is still there");

        let after = integration_of(&work);
        assert_eq!(after, before, "the answer before and after the deletion");
        assert_resolved(&scratch, &work, &after, "main", ORIGIN_MAIN, &[WORKSPACE]);
    }

    /// A rung holding a blob, which git cannot peel to a commit, fails
    /// closed: no fall-through to `next`.
    #[test]
    fn integration_ref_holding_a_blob_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-blob").expect("create scratch");
        let work = chain_repo(&scratch);
        let blob = ok(testing::object_id(&scratch, &work, "refs/heads/main:a.txt"));
        run(
            &scratch,
            &work,
            &["update-ref", ORIGIN_DEVELOP, blob.to_string().as_str()],
        );
        let peel = format!("{ORIGIN_DEVELOP}^{{commit}}");
        assert_ne!(
            exit_code(&scratch, &work, &["rev-parse", "--verify", peel.as_str()]),
            Some(0),
            "git peeled {ORIGIN_DEVELOP}, holding a blob, to a commit"
        );
        tip(&scratch, &work, ORIGIN_NEXT);

        match refusal(&work) {
            Error::Git(_) => {}
            other => panic!("resolve: expected Err(Git), got {other:?}"),
        }
    }

    /// Research G6: batching the object reads keeps the error order. A rung
    /// holding a blob is reported before an invalid `wsx.worktreeDir`, as
    /// when the rung was peeled on its own; the control puts the rung back
    /// at its commit, and the worktree directory is then the refusal.
    #[test]
    fn blob_rung_is_reported_before_an_invalid_worktree_dir() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-order-blob-rung").expect("create scratch");
        let work = chain_repo(&scratch);
        let develop = tip(&scratch, &work, ORIGIN_DEVELOP);
        let blob = ok(testing::object_id(&scratch, &work, "refs/heads/main:a.txt"));
        run(
            &scratch,
            &work,
            &["update-ref", ORIGIN_DEVELOP, blob.to_string().as_str()],
        );
        set_config(&scratch, &work, WORKTREE_DIR, "/abs");
        let peel = format!("{ORIGIN_DEVELOP}^{{commit}}");
        assert_ne!(
            exit_code(&scratch, &work, &["rev-parse", "--verify", peel.as_str()]),
            Some(0),
            "git peeled {ORIGIN_DEVELOP}, holding a blob, to a commit"
        );

        match refusal(&work) {
            Error::Git(_) => {}
            other => panic!("resolve: expected Err(Git) from the rung, got {other:?}"),
        }

        run(
            &scratch,
            &work,
            &["update-ref", ORIGIN_DEVELOP, develop.as_str()],
        );
        match refusal(&work) {
            Error::WorktreeDirInvalid { .. } => {}
            other => panic!("resolve: expected Err(WorktreeDirInvalid), got {other:?}"),
        }
    }

    /// D-34: `HEAD -> alias -> refs/heads/workspace/dev` ends outside the
    /// remote, as git's `%(symref)` shows, so it names no default. `git
    /// rev-parse` following the chain to the workspace tip is the control
    /// that it does reach a local commit. Control: aimed at the remote's
    /// `main`, the chain is the default.
    #[test]
    fn remote_head_chain_into_a_local_branch_is_not_a_default() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-head-alias-local").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(&scratch, &work, &["symbolic-ref", ORIGIN_ALIAS, WORKSPACE]);
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_HEAD, ORIGIN_ALIAS],
        );
        let workspace = tip(&scratch, &work, WORKSPACE);
        assert_eq!(
            ok(testing::object_id(&scratch, &work, ORIGIN_ALIAS)).to_string(),
            workspace,
            "git rev-parse --verify {ORIGIN_ALIAS}"
        );
        assert_eq!(
            listed_field(&scratch, &work, "%(symref)", ORIGIN_HEAD),
            WORKSPACE,
            "git for-each-ref %(symref) {ORIGIN_HEAD}"
        );
        assert_eq!(
            no_integration(&refusal(&work)),
            (
                Some(b"origin".as_slice()),
                vec![
                    ORIGIN_DEVELOP.to_owned(),
                    ORIGIN_NEXT.to_owned(),
                    ORIGIN_HEAD.to_owned()
                ]
            )
        );

        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_ALIAS, ORIGIN_MAIN],
        );
        assert_eq!(
            listed_field(&scratch, &work, "%(symref)", ORIGIN_HEAD),
            ORIGIN_MAIN,
            "git for-each-ref %(symref) {ORIGIN_HEAD} once alias names main"
        );
        assert_eq!(
            String::from_utf8_lossy(&integration_of(&work).branch),
            "main"
        );
    }

    /// D-34: a chain that never leaves the remote ends at the remote's
    /// `main`, as git's `%(symref)` shows, and that branch is the default,
    /// its tip the one HEAD's listing printed. Control: a chain ending at the
    /// local workspace branch names no default.
    #[test]
    fn remote_head_chain_inside_the_remote_resolves() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-head-alias-remote").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_ALIAS, ORIGIN_MAIN],
        );
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_HEAD, ORIGIN_ALIAS],
        );
        assert_eq!(
            listed_field(&scratch, &work, "%(symref)", ORIGIN_HEAD),
            ORIGIN_MAIN,
            "git for-each-ref %(symref) {ORIGIN_HEAD}"
        );
        assert_eq!(
            integration_of(&work),
            Integration {
                branch: b"main".to_vec(),
                full_ref: ORIGIN_MAIN.as_bytes().to_vec(),
                tip: ok(testing::object_id(&scratch, &work, ORIGIN_MAIN)),
            }
        );

        run(&scratch, &work, &["symbolic-ref", ORIGIN_ALIAS, WORKSPACE]);
        assert_eq!(
            listed_field(&scratch, &work, "%(symref)", ORIGIN_HEAD),
            WORKSPACE,
            "git for-each-ref %(symref) {ORIGIN_HEAD} once alias names the workspace"
        );
        no_integration(&refusal(&work));
    }

    /// D-34: a cycle, which git cannot resolve and does not list, names no
    /// default. Control: with the cycle broken at the remote's `main`, the
    /// default is `main`.
    #[test]
    fn remote_head_cycle_is_not_a_default() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-head-cycle").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_ALIAS, ORIGIN_HEAD],
        );
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_HEAD, ORIGIN_ALIAS],
        );
        assert!(
            for_each_ref(&scratch, &work, ORIGIN_HEAD).is_empty(),
            "git for-each-ref {ORIGIN_HEAD} listed the cycle"
        );
        assert_ne!(
            exit_code(&scratch, &work, &["rev-parse", "--verify", ORIGIN_HEAD]),
            Some(0),
            "git rev-parse --verify {ORIGIN_HEAD} resolved the cycle"
        );
        let (_, tried) = no_integration(&refusal(&work));
        assert_eq!(
            tried.last().map(String::as_str),
            Some(ORIGIN_HEAD),
            "tried {tried:?}"
        );

        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_ALIAS, ORIGIN_MAIN],
        );
        assert_eq!(
            String::from_utf8_lossy(&integration_of(&work).branch),
            "main"
        );
    }

    /// D-06: a symbolic `develop` is refused, with no fall-through to the
    /// `next` that is present.
    #[test]
    fn symbolic_develop_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-symbolic-develop").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP]);
        run(
            &scratch,
            &work,
            &["symbolic-ref", ORIGIN_DEVELOP, WORKSPACE],
        );
        tip(&scratch, &work, ORIGIN_NEXT);

        assert_symbolic(&refusal(&work), ORIGIN_DEVELOP, WORKSPACE);
    }

    /// D-06: a symbolic `next` is refused, with no fall-through to the
    /// remote default, which is still usable.
    #[test]
    fn symbolic_next_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-symbolic-next").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(&scratch, &work, &["symbolic-ref", ORIGIN_NEXT, WORKSPACE]);
        assert_eq!(
            run(&scratch, &work, &["symbolic-ref", ORIGIN_HEAD]),
            b"refs/remotes/origin/main\n".to_vec(),
            "git symbolic-ref {ORIGIN_HEAD}"
        );
        tip(&scratch, &work, ORIGIN_MAIN);

        assert_symbolic(&refusal(&work), ORIGIN_NEXT, WORKSPACE);
    }

    /// D-07: the rule holds on local rungs: a local `develop` aliased to
    /// `main` is refused.
    #[test]
    fn symbolic_local_develop_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-symbolic-local").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["remote", "remove", "origin"]);
        run(
            &scratch,
            &work,
            &["symbolic-ref", "refs/heads/develop", "refs/heads/main"],
        );

        assert_symbolic(&refusal(&work), "refs/heads/develop", "refs/heads/main");
    }

    /// D-08: `wsx.baseRef` selects `main` though the chain would take
    /// `develop`, from the base remote's tracking ref.
    #[test]
    fn base_ref_overrides_the_chain() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-overrides").expect("create scratch");
        let work = chain_repo(&scratch);
        set_config(&scratch, &work, BASE_REF, "main");
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "main",
            ORIGIN_MAIN,
            &[ORIGIN_DEVELOP, ORIGIN_NEXT],
        );
    }

    /// D-08: a `wsx.baseRef` with no ref is refused naming the ref tried,
    /// with no fallback to the `develop` that exists.
    #[test]
    fn missing_base_ref_names_the_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-missing").expect("create scratch");
        let work = chain_repo(&scratch);
        set_config(&scratch, &work, BASE_REF, "nope");
        tip(&scratch, &work, ORIGIN_DEVELOP);

        match refusal(&work) {
            Error::BaseRefMissing { value, tried, .. } => {
                assert_eq!(String::from_utf8_lossy(&value), "nope", "value");
                assert_eq!(
                    String::from_utf8_lossy(&tried),
                    "refs/remotes/origin/nope",
                    "tried"
                );
            }
            other => panic!("resolve: expected Err(BaseRefMissing), got {other:?}"),
        }
    }

    /// D-08: `upstream/next` is a branch literally named that on the base
    /// remote `upstream`, not `upstream`'s `next`, which exists.
    #[test]
    fn base_ref_with_a_slash_is_a_literal_branch_name() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-slash").expect("create scratch");
        let work = chain_repo(&scratch);
        let fork = with_fork(&scratch, &work);
        run(&scratch, &fork, &["branch", "next", ORIGIN_NEXT]);
        run(&scratch, &work, &["fetch", "-q", "upstream"]);
        set_config(&scratch, &work, BASE_REMOTE, "upstream");
        set_config(&scratch, &work, BASE_REF, "upstream/next");
        // The control: `upstream`'s `next` exists, so reading the value as
        // a remote and a branch would have resolved.
        tip(&scratch, &work, "refs/remotes/upstream/next");

        let err = refusal(&work);
        match &err {
            Error::BaseRefMissing { value, tried, .. } => {
                assert_eq!(String::from_utf8_lossy(value), "upstream/next", "value");
                assert_eq!(
                    String::from_utf8_lossy(tried),
                    "refs/remotes/upstream/upstream/next",
                    "tried"
                );
            }
            other => panic!("resolve: expected Err(BaseRefMissing), got {other:?}"),
        }
        let rendered = err.to_string();
        assert!(
            rendered.contains("bare branch name"),
            "{rendered:?} does not say wsx.baseRef is a bare branch name"
        );
    }

    /// D-08: with no remote, `wsx.baseRef` reads `refs/heads/<value>`, over
    /// the local `develop` the chain would take.
    #[test]
    fn base_ref_resolves_locally_without_a_base_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-local").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["branch", "trunk", ORIGIN_NEXT]);
        run(&scratch, &work, &["branch", "develop", ORIGIN_DEVELOP]);
        run(&scratch, &work, &["remote", "remove", "origin"]);
        set_config(&scratch, &work, BASE_REF, "trunk");
        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "trunk",
            "refs/heads/trunk",
            &["refs/heads/develop", "refs/heads/main"],
        );
    }

    /// A5: a value `git check-ref-format --branch` refuses is not a branch
    /// name.
    #[test]
    fn invalid_base_ref_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-invalid").expect("create scratch");
        let work = chain_repo(&scratch);
        set_config(&scratch, &work, BASE_REF, "-x");

        match refusal(&work) {
            Error::NotABranchName { key, value } => {
                assert_eq!(key, "wsx.baseRef", "key");
                assert_eq!(value, b"-x".to_vec(), "value");
            }
            other => panic!("resolve: expected Err(NotABranchName), got {other:?}"),
        }
    }

    /// D-18: `wsx.baseRef` set twice is refused with both values.
    #[test]
    fn repeated_base_ref_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-repeated").expect("create scratch");
        let work = chain_repo(&scratch);
        for value in ["main", "next"] {
            run(
                &scratch,
                &work,
                &["config", "--local", "--add", BASE_REF, value],
            );
        }

        match refusal(&work) {
            Error::KeyRepeated { key, values } => {
                assert_eq!(key, "wsx.baseRef", "key");
                assert_eq!(values, [b"main".to_vec(), b"next".to_vec()], "values");
            }
            other => panic!("resolve: expected Err(KeyRepeated), got {other:?}"),
        }
    }

    /// D-18: `wsx.baseRef=` is refused as empty, not read as unset.
    #[test]
    fn empty_base_ref_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-empty").expect("create scratch");
        let work = chain_repo(&scratch);
        set_config(&scratch, &work, BASE_REF, "");

        match refusal(&work) {
            Error::KeyEmpty { key } => assert_eq!(key, "wsx.baseRef", "key"),
            other => panic!("resolve: expected Err(KeyEmpty), got {other:?}"),
        }
    }

    /// D-06, D-08: a `wsx.baseRef` naming a symbolic ref is refused like
    /// every other rung, neither reported missing nor replaced by the
    /// `develop` that exists.
    #[test]
    fn symbolic_base_ref_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("base-ref-symbolic").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["symbolic-ref", ORIGIN_ALIAS, WORKSPACE]);
        set_config(&scratch, &work, BASE_REF, "alias");
        tip(&scratch, &work, ORIGIN_DEVELOP);

        assert_symbolic(&refusal(&work), ORIGIN_ALIAS, WORKSPACE);
    }

    /// The loose file `.git/heads/refs/remotes/origin/develop`, a path gix
    /// tries for that full name and git does not, cannot stand in for the
    /// deleted tracking ref.
    #[test]
    fn ref_under_another_path_does_not_satisfy_a_rung() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-other-path").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP]);
        let workspace = tip(&scratch, &work, WORKSPACE);
        ok(write(
            &work.join(".git/heads").join(ORIGIN_DEVELOP),
            format!("{workspace}\n").as_bytes(),
        ));
        assert_ne!(
            exit_code(&scratch, &work, &["show-ref", "--verify", ORIGIN_DEVELOP]),
            Some(0),
            "git show-ref --verify {ORIGIN_DEVELOP} found the file under .git/heads/"
        );

        assert_resolved(
            &scratch,
            &work,
            &integration_of(&work),
            "next",
            ORIGIN_NEXT,
            &[WORKSPACE, ORIGIN_MAIN],
        );
    }

    /// `inferred` from `resolve(repo)`; fails the test unless the repository
    /// resolves as not configured.
    fn not_configured_in(repo: &Repo) -> Result<Box<Model>, Error> {
        match resolve(repo, &git_for(repo)) {
            Ok(RepoModel::NotConfigured { inferred }) => inferred,
            other => panic!("resolve: expected RepoModel::NotConfigured, got {other:?}"),
        }
    }

    /// `inferred` for `work`.
    fn inferred(work: &Path) -> Result<Box<Model>, Error> {
        let repo = Repo::discover(work).expect("discover the fixture");
        not_configured_in(&repo)
    }

    /// The model inferred for `work`; fails the test on an error.
    fn inferred_model(work: &Path) -> Model {
        match inferred(work) {
            Ok(model) => *model,
            Err(err) => panic!("inferred: expected a model, got {err:?}: {err}"),
        }
    }

    /// `names` as text, for comparing lists of branch names.
    fn texts(names: &[Vec<u8>]) -> Vec<String> {
        names
            .iter()
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect()
    }

    /// The candidates `err` lists; fails the test unless it is
    /// `Error::WorkspaceCandidates`.
    fn listed_candidates(err: &Error) -> Vec<String> {
        match err {
            Error::WorkspaceCandidates { candidates } => texts(candidates),
            other => panic!("expected Err(WorkspaceCandidates), got {other:?}"),
        }
    }

    /// The candidates `inferred` lists for `work`.
    fn candidates_of(work: &Path) -> Vec<String> {
        match inferred(work) {
            Err(err) => listed_candidates(&err),
            Ok(model) => panic!("inferred: expected Err(WorkspaceCandidates), got {model:?}"),
        }
    }

    /// `require` on what `resolve` gives for `work`; fails the test when
    /// `resolve` itself errs.
    fn required(work: &Path) -> Result<Box<Model>, Error> {
        match resolved(work) {
            Ok(answer) => answer.require(),
            Err(err) => panic!("resolve: expected a RepoModel, got {err:?}"),
        }
    }

    /// The reason `require` wraps in `Error::NotConfigured` for `work`, and
    /// the wrapped error's rendering; fails the test on any other answer.
    fn wrapped_reason(work: &Path) -> (Error, String) {
        match required(work) {
            Err(err) => {
                let rendered = err.to_string();
                match err {
                    Error::NotConfigured { reason } => (*reason, rendered),
                    other => panic!("require: expected Err(NotConfigured), got {other:?}"),
                }
            }
            Ok(model) => panic!("require: expected Err(NotConfigured), got {model:?}"),
        }
    }

    /// `workspace/dev`'s tip in `work` commits `.wsx.conf` holding
    /// `content`, or no `.wsx.conf` for `None`; `main` stays checked out.
    fn commit_manifest(scratch: &Scratch, work: &Path, content: Option<&[u8]>) {
        run(scratch, work, &["switch", "-q", "workspace/dev"]);
        let path = work.join(".wsx.conf");
        match content {
            Some(bytes) => ok(write(&path, bytes)),
            None => std::fs::remove_file(&path)
                .unwrap_or_else(|err| panic!("remove {}: {err}", path.display())),
        }
        ok(commit_all(scratch, work, "manifest edit", T0 + 4 * TICK));
        run(scratch, work, &["switch", "-q", "main"]);
    }

    /// Deletes the loose object `.wsx.conf` at `workspace/dev`'s tip names
    /// in `work` and returns its id, which `git cat-file -e` then refuses.
    /// The tree entry stays, so only the object read fails.
    fn delete_manifest_object(scratch: &Scratch, work: &Path) -> String {
        let id = run(
            scratch,
            work,
            &["rev-parse", "refs/heads/workspace/dev:.wsx.conf"],
        );
        let id = String::from_utf8_lossy(&id).trim_end().to_owned();
        let (dir, file) = id.split_at(2);
        let path = work.join(".git/objects").join(dir).join(file);
        assert!(
            path.is_file(),
            "the manifest blob {id} is not the loose object {}",
            path.display()
        );
        std::fs::remove_file(&path)
            .unwrap_or_else(|err| panic!("remove {}: {err}", path.display()));
        assert_ne!(
            exit_code(scratch, work, &["cat-file", "-e", &id]),
            Some(0),
            "git cat-file -e {id} after its object was deleted"
        );
        id
    }

    /// `workspace/dev` renamed to `personal/workspace`, and
    /// `personal/workspace-backup` made from it: two candidates, neither
    /// under `workspace/`.
    fn two_personal_candidates(scratch: &Scratch, work: &Path) {
        run(
            scratch,
            work,
            &["branch", "-m", "workspace/dev", "personal/workspace"],
        );
        run(
            scratch,
            work,
            &["branch", "personal/workspace-backup", "personal/workspace"],
        );
    }

    /// The `git for-each-ref` names in `work` matching `glob`, one per line.
    fn for_each_ref(scratch: &Scratch, work: &Path, glob: &str) -> Vec<Vec<u8>> {
        testing::records(
            &run(
                scratch,
                work,
                &["for-each-ref", "--format=%(refname)", glob],
            ),
            b'\n',
        )
    }

    /// Success Criterion 3: `wsx.sourceBranch` names the workspace branch
    /// with another candidate present. Without the key the same repository
    /// has two candidates, so the key, not inference, picked it.
    #[test]
    fn source_branch_names_the_workspace() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-source-names").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "workspace/other"]);
        assert_eq!(
            candidates_of(&work),
            ["workspace/dev", "workspace/other"],
            "candidates without wsx.sourceBranch"
        );

        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        let model = configured(&work);
        assert_eq!(
            String::from_utf8_lossy(&model.workspace_branch),
            "workspace/dev",
            "workspace branch"
        );
        assert_eq!(
            model.workspace_tip.to_string(),
            tip(&scratch, &work, WORKSPACE),
            "workspace tip against git show-ref"
        );
    }

    /// D-21: the key is a short branch name, and need not be under a
    /// candidate prefix: `main`, carrying its own `.wsx.conf`, is used.
    #[test]
    fn source_branch_may_be_outside_the_candidate_prefixes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-source-main").expect("create scratch");
        let work = repo_with_remote(&scratch);
        ok(write(&work.join(".wsx.conf"), b"only notes\n"));
        ok(commit_all(&scratch, &work, "main manifest", T0 + 4 * TICK));
        set_config(&scratch, &work, "wsx.sourceBranch", "main");

        let model = configured(&work);
        assert_eq!(
            String::from_utf8_lossy(&model.workspace_branch),
            "main",
            "workspace branch"
        );
        assert_eq!(
            model.workspace_tip.to_string(),
            tip(&scratch, &work, "refs/heads/main"),
            "workspace tip against git show-ref"
        );
        assert!(model.is_personal(b"notes/x"), "is_personal(notes/x)");
        assert!(
            !model.is_personal(b".planning/x"),
            "is_personal(.planning/x), which only workspace/dev's manifest lists"
        );
    }

    /// Fails the test unless `err` is `workspace_is_integration` and its
    /// text names the workspace branch `develop` and `integration_ref`.
    fn assert_workspace_is_integration(err: &Error, integration_ref: &str) {
        assert_eq!(
            crate::exit::classify(err).kind,
            "workspace_is_integration",
            "{err}"
        );
        let shown = err.to_string();
        let expected = format!(
            "the workspace branch develop is also the integration branch ({integration_ref})"
        );
        assert!(shown.contains(&expected), "{shown}");
    }

    /// A configured workspace branch that is also the integration branch,
    /// read on the base remote, is refused.
    #[test]
    fn workspace_branch_equal_to_the_integration_branch_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-workspace-is-integration").expect("create scratch");
        let work = ok(testing::develop_as_workspace(&scratch));
        match resolved(&work) {
            Err(err) => assert_workspace_is_integration(&err, "refs/remotes/origin/develop"),
            Ok(model) => panic!("resolve: expected Err(workspace_is_integration), got {model:?}"),
        }
    }

    /// A configured workspace branch named by `wsx.baseRef` is refused
    /// before the integration ref is read, so a missing tracking ref does not
    /// turn the refusal into `base_ref_missing`.
    #[test]
    fn workspace_branch_equal_to_a_missing_base_ref_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-workspace-is-missing-base-ref").expect("create scratch");
        let work = ok(testing::develop_as_workspace(&scratch));
        ok(git_ok(
            &scratch,
            &work,
            ["config", "--local", "wsx.baseRef", "develop"],
        ));
        ok(git_ok(
            &scratch,
            &work,
            ["update-ref", "-d", "refs/remotes/origin/develop"],
        ));
        match resolved(&work) {
            Err(err) => assert_workspace_is_integration(&err, "refs/remotes/origin/develop"),
            Ok(model) => panic!("resolve: expected Err(workspace_is_integration), got {model:?}"),
        }
    }

    /// With no base remote, a configured workspace branch that is also the
    /// local integration branch is refused.
    #[test]
    fn workspace_branch_equal_to_the_local_integration_branch_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-workspace-is-local-integration").expect("create scratch");
        let work = ok(testing::develop_as_workspace(&scratch));
        ok(git_ok(&scratch, &work, ["remote", "remove", "origin"]));
        match resolved(&work) {
            Err(err) => assert_workspace_is_integration(&err, "refs/heads/develop"),
            Ok(model) => panic!("resolve: expected Err(workspace_is_integration), got {model:?}"),
        }
    }

    /// An inferred workspace branch that is also the integration branch is
    /// the same error inside the not-configured model, and `require` passes
    /// it on unchanged.
    #[test]
    fn inferred_workspace_branch_equal_to_the_integration_branch_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch =
            Scratch::new("model-inferred-workspace-is-integration").expect("create scratch");
        let work = ok(testing::develop_as_workspace(&scratch));
        for args in [
            &["config", "--local", "--unset", "wsx.sourceBranch"][..],
            &["branch", "workspace/dev", "develop"],
            &[
                "update-ref",
                "refs/remotes/origin/workspace/dev",
                "refs/heads/workspace/dev",
            ],
            &["config", "--local", "wsx.baseRef", "workspace/dev"],
        ] {
            ok(git_ok(&scratch, &work, args));
        }
        let kind = |err: &Error| crate::exit::classify(err).kind;
        match inferred(&work) {
            Err(err) => assert_eq!(kind(&err), "workspace_is_integration", "{err}"),
            Ok(model) => panic!("inferred: expected Err(workspace_is_integration), got {model:?}"),
        }
        match resolved(&work).and_then(RepoModel::require) {
            Err(err) => assert_eq!(kind(&err), "workspace_is_integration", "{err}"),
            Ok(model) => panic!("require: expected Err(workspace_is_integration), got {model:?}"),
        }
    }

    /// Success Criterion 3: with no key, the only local `workspace/*`
    /// branch is inferred, read from this repository's own tip.
    #[test]
    fn only_candidate_is_inferred() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-only-candidate").expect("create scratch");
        let work = repo_with_remote(&scratch);

        let model = inferred_model(&work);
        assert_eq!(
            String::from_utf8_lossy(&model.workspace_branch),
            "workspace/dev",
            "inferred workspace branch"
        );
        assert_eq!(
            model.workspace_tip.to_string(),
            tip(&scratch, &work, WORKSPACE),
            "inferred tip against git show-ref"
        );
        assert!(
            model.is_personal(b".planning/x"),
            "is_personal(.planning/x) from the inferred manifest"
        );
    }

    /// D-21: a local `personal/*` branch is a candidate too.
    #[test]
    fn personal_branch_is_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-personal-candidate").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(
            &scratch,
            &work,
            &["branch", "-m", "workspace/dev", "personal/dev"],
        );

        let model = inferred_model(&work);
        assert_eq!(
            String::from_utf8_lossy(&model.workspace_branch),
            "personal/dev",
            "inferred workspace branch"
        );
        assert_eq!(
            model.workspace_tip.to_string(),
            tip(&scratch, &work, "refs/heads/personal/dev"),
            "inferred tip against git show-ref"
        );
    }

    /// D-15: a fallback match names the branch and the repository stays not
    /// configured; only the key makes it configured, as the control shows.
    #[test]
    fn no_source_branch_is_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-fallback-not-configured").expect("create scratch");
        let work = repo_with_remote(&scratch);
        match resolved(&work) {
            Ok(RepoModel::NotConfigured {
                inferred: Ok(model),
            }) => assert_eq!(
                String::from_utf8_lossy(&model.workspace_branch),
                "workspace/dev",
                "inferred workspace branch"
            ),
            other => {
                panic!("resolve: expected NotConfigured with an inferred model, got {other:?}")
            }
        }

        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");
        configured(&work);
    }

    /// Success Criterion 3: two candidates are refused, listing both in
    /// order; `personal/workspace` and `personal/workspace-backup` are two
    /// names, not one.
    #[test]
    fn several_candidates_are_listed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-several").expect("create scratch");
        let work = repo_with_remote(&scratch);
        two_personal_candidates(&scratch, &work);

        let err = match inferred(&work) {
            Err(err) => err,
            Ok(model) => panic!("inferred: expected Err(WorkspaceCandidates), got {model:?}"),
        };
        assert_eq!(
            listed_candidates(&err),
            ["personal/workspace", "personal/workspace-backup"],
            "candidates"
        );
        let rendered = err.to_string();
        assert!(
            rendered.contains("personal/workspace, personal/workspace-backup."),
            "{rendered:?} does not name both candidates"
        );
    }

    /// CONF-05: candidates are in byte order across both prefixes, so
    /// `personal/dev` comes before `workspace/dev`, the same on a repeat.
    #[test]
    fn candidates_sort_across_both_prefixes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-candidate-order").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(
            &scratch,
            &work,
            &["branch", "personal/dev", "workspace/dev"],
        );

        let first = candidates_of(&work);
        assert_eq!(first, ["personal/dev", "workspace/dev"], "candidates");
        assert_eq!(candidates_of(&work), first, "candidates on a repeat");
    }

    /// D-05: a record under `personal/` removes that branch from the
    /// candidates as one under `workspace/` does: with `personal/p` recorded,
    /// `workspace/dev` is the one candidate left.
    #[test]
    fn recorded_personal_branch_is_not_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-recorded-personal").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "personal/p"]);
        run(
            &scratch,
            &work,
            &[
                "update-ref",
                "refs/wsx/new/personal/p",
                "refs/heads/personal/p",
            ],
        );

        let model = inferred_model(&work);
        assert_eq!(
            String::from_utf8_lossy(&model.workspace_branch),
            "workspace/dev"
        );
    }

    /// D-06: a record whose branch does not exist changes no candidate:
    /// `refs/wsx/new/workspace/gone` beside `workspace/dev` alone still
    /// infers `workspace/dev`.
    #[test]
    fn record_without_its_branch_changes_no_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-record-without-branch").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(
            &scratch,
            &work,
            &[
                "update-ref",
                "refs/wsx/new/workspace/gone",
                "refs/heads/workspace/dev",
            ],
        );

        let model = inferred_model(&work);
        assert_eq!(
            String::from_utf8_lossy(&model.workspace_branch),
            "workspace/dev"
        );
    }

    fn write_blob_cut_record(scratch: &Scratch, work: &Path) {
        let id = run(scratch, work, &["hash-object", "-w", "--stdin"]);
        let id = std::str::from_utf8(&id).expect("hash-object prints hex");
        let record = "refs/wsx/cut/workspace/dev-x-pr";
        run(scratch, work, &["update-ref", record, id.trim_end()]);
        assert_eq!(run(scratch, work, &["cat-file", "-t", record]), b"blob\n");
    }

    #[test]
    fn cut_recorded_branch_is_not_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-cut-record").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "workspace/dev-x-pr"]);
        write_blob_cut_record(&scratch, &work);

        assert_eq!(inferred_model(&work).workspace_branch, b"workspace/dev");
    }

    #[test]
    fn branch_without_a_cut_record_is_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-no-cut-record").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "workspace/dev-x-pr"]);

        assert_eq!(
            candidates_of(&work),
            ["workspace/dev", "workspace/dev-x-pr"]
        );
    }

    #[test]
    fn cut_record_without_its_branch_changes_no_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-cut-record-without-branch").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let baseline = inferred_model(&work).workspace_branch;
        assert_eq!(baseline, b"workspace/dev");
        write_blob_cut_record(&scratch, &work);

        assert_eq!(inferred_model(&work).workspace_branch, baseline);
    }

    /// Success Criterion 3: with no candidate the error says none exist and
    /// to run `wsx init`. The control: before `workspace/dev` was deleted,
    /// the same repository inferred it.
    #[test]
    fn zero_candidates_are_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-zero").expect("create scratch");
        let work = repo_with_remote(&scratch);
        assert_eq!(
            String::from_utf8_lossy(&inferred_model(&work).workspace_branch),
            "workspace/dev",
            "inferred before the deletion"
        );
        run(&scratch, &work, &["branch", "-q", "-D", "workspace/dev"]);

        let err = match inferred(&work) {
            Err(err) => err,
            Ok(model) => panic!("inferred: expected Err(WorkspaceCandidates), got {model:?}"),
        };
        assert_eq!(listed_candidates(&err), Vec::<String>::new(), "candidates");
        let rendered = err.to_string();
        assert!(
            rendered.ends_with("\nRun wsx init."),
            "{rendered:?} does not say run wsx init"
        );
    }

    /// D-21: several or zero candidates are not a refusal from `resolve`,
    /// which stays `Ok(NotConfigured)` so the guard can read it.
    #[test]
    fn several_candidates_do_not_fail_resolve() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-several-ok").expect("create scratch");
        let work = repo_with_remote(&scratch);
        two_personal_candidates(&scratch, &work);
        match resolved(&work) {
            Ok(RepoModel::NotConfigured { inferred: Err(err) }) => {
                assert_eq!(listed_candidates(&err).len(), 2, "candidates");
            }
            other => panic!("resolve with two candidates: got {other:?}"),
        }

        for branch in ["personal/workspace", "personal/workspace-backup"] {
            run(&scratch, &work, &["branch", "-q", "-D", branch]);
        }
        match resolved(&work) {
            Ok(RepoModel::NotConfigured { inferred: Err(err) }) => {
                assert!(listed_candidates(&err).is_empty(), "candidates");
            }
            other => panic!("resolve with no candidate: got {other:?}"),
        }
    }

    /// D-35: a loose candidate ref holding garbage, which git warns about
    /// and skips, is no candidate, so the one readable candidate is
    /// inferred. Control: the same ref holding a commit is listed by both.
    #[test]
    fn corrupt_candidate_ref_is_skipped_as_git_skips_it() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-corrupt-candidate").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let bad = work.join(".git/refs/heads/workspace/bad");
        ok(write(&bad, b"garbage\n"));
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, "refs/heads/workspace/*")),
            ["refs/heads/workspace/dev"],
            "git for-each-ref skips the corrupt ref"
        );
        assert_eq!(
            String::from_utf8_lossy(&inferred_model(&work).workspace_branch),
            "workspace/dev"
        );

        let main = tip(&scratch, &work, "refs/heads/main");
        ok(write(&bad, format!("{main}\n").as_bytes()));
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, "refs/heads/workspace/*")),
            ["refs/heads/workspace/bad", "refs/heads/workspace/dev"],
            "git for-each-ref once the ref holds a commit"
        );
        assert_eq!(candidates_of(&work), ["workspace/bad", "workspace/dev"]);
    }

    /// D-17, D-05: one repository resolved twice: with nothing recorded
    /// `workspace/dev` and `workspace/feature` are two candidates; with
    /// `refs/wsx/new/workspace/feature` written, `workspace/dev` is inferred.
    #[test]
    fn recorded_branches_are_not_candidates() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-recorded").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "workspace/feature"]);
        let repo = Repo::discover(&work).expect("discover the fixture");

        match not_configured_in(&repo) {
            Err(err) => assert_eq!(
                listed_candidates(&err),
                ["workspace/dev", "workspace/feature"],
                "candidates with nothing recorded"
            ),
            Ok(model) => panic!("inferred with nothing recorded: got {model:?}"),
        }
        run(
            &scratch,
            &work,
            &[
                "update-ref",
                "refs/wsx/new/workspace/feature",
                "refs/heads/workspace/feature",
            ],
        );
        match not_configured_in(&repo) {
            Ok(model) => assert_eq!(
                String::from_utf8_lossy(&model.workspace_branch),
                "workspace/dev",
                "inferred with workspace/feature recorded"
            ),
            Err(err) => panic!("inferred with workspace/feature recorded: got {err:?}"),
        }
    }

    /// A3: `workspace/a/b` is two levels under `workspace/`, so it is no
    /// candidate, as `git for-each-ref 'refs/heads/workspace/*'` agrees,
    /// though the branch exists.
    #[test]
    fn nested_branch_is_not_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-nested").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "-q", "-D", "workspace/dev"]);
        run(&scratch, &work, &["branch", "workspace/a/b"]);
        tip(&scratch, &work, "refs/heads/workspace/a/b");
        assert!(
            for_each_ref(&scratch, &work, "refs/heads/workspace/*").is_empty(),
            "git for-each-ref 'refs/heads/workspace/*' lists the nested branch"
        );

        assert_eq!(candidates_of(&work), Vec::<String>::new(), "candidates");
    }

    /// D-21: a remote-tracking `workspace/*` is no candidate.
    #[test]
    fn remote_only_branch_is_not_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-remote-only").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "-q", "-D", "workspace/dev"]);
        run(
            &scratch,
            &work,
            &["update-ref", "refs/remotes/origin/workspace/x", "HEAD"],
        );
        tip(&scratch, &work, "refs/remotes/origin/workspace/x");

        assert_eq!(candidates_of(&work), Vec::<String>::new(), "candidates");
    }

    /// CONF-05: `workspace-x` only extends the prefix's text; it is no
    /// candidate.
    #[test]
    fn name_extension_is_not_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-name-extension").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "-q", "-D", "workspace/dev"]);
        run(&scratch, &work, &["branch", "workspace-x"]);
        tip(&scratch, &work, "refs/heads/workspace-x");

        assert_eq!(candidates_of(&work), Vec::<String>::new(), "candidates");
    }

    /// D-21: checking out one of two candidates does not choose it.
    #[test]
    fn checked_out_branch_gets_no_preference() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-checked-out").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "workspace/other"]);
        run(&scratch, &work, &["switch", "-q", "workspace/dev"]);
        assert_eq!(
            String::from_utf8_lossy(&run(&scratch, &work, &["symbolic-ref", "HEAD"])).trim_end(),
            WORKSPACE,
            "git symbolic-ref HEAD"
        );

        assert_eq!(
            candidates_of(&work),
            ["workspace/dev", "workspace/other"],
            "candidates with workspace/dev checked out"
        );
    }

    /// D-21: a `wsx.sourceBranch` with no local branch fails closed, with no
    /// fallback to the candidate `workspace/dev` that exists.
    #[test]
    fn missing_source_branch_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-source-missing").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "ghost");
        assert_ne!(
            exit_code(
                &scratch,
                &work,
                &["show-ref", "--verify", "refs/heads/ghost"]
            ),
            Some(0),
            "git show-ref --verify refs/heads/ghost"
        );
        tip(&scratch, &work, WORKSPACE);

        match refusal(&work) {
            Error::WorkspaceBranchMissing { branch } => {
                assert_eq!(String::from_utf8_lossy(&branch), "ghost", "branch");
            }
            other => panic!("resolve: expected Err(WorkspaceBranchMissing), got {other:?}"),
        }
    }

    /// 03.1 D-04: the key is a short name, so `refs/heads/workspace/dev` is
    /// read as `refs/heads/refs/heads/workspace/dev`, which does not exist.
    #[test]
    fn full_ref_as_source_branch_is_not_found() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-source-full-ref").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", WORKSPACE);
        tip(&scratch, &work, WORKSPACE);
        assert_ne!(
            exit_code(
                &scratch,
                &work,
                &[
                    "show-ref",
                    "--verify",
                    "refs/heads/refs/heads/workspace/dev"
                ]
            ),
            Some(0),
            "git show-ref --verify refs/heads/refs/heads/workspace/dev"
        );

        match refusal(&work) {
            Error::WorkspaceBranchMissing { branch } => {
                assert_eq!(String::from_utf8_lossy(&branch), WORKSPACE, "branch");
            }
            other => panic!("resolve: expected Err(WorkspaceBranchMissing), got {other:?}"),
        }
    }

    /// A value `git check-ref-format --branch` refuses is not a branch name.
    #[test]
    fn invalid_source_branch_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-source-invalid").expect("create scratch");
        let work = repo_with_remote(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "-x");

        match refusal(&work) {
            Error::NotABranchName { key, value } => {
                assert_eq!(key, "wsx.sourceBranch", "key");
                assert_eq!(value, b"-x".to_vec(), "value");
            }
            other => panic!("resolve: expected Err(NotABranchName), got {other:?}"),
        }
    }

    /// D-16: an invalid manifest on the inferred branch leaves the
    /// repository not configured; the failure stays in `inferred`.
    #[test]
    fn invalid_inferred_manifest_is_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-inferred-invalid").expect("create scratch");
        let work = repo_with_remote(&scratch);
        commit_manifest(&scratch, &work, Some(b"sync a\n"));

        match inferred(&work) {
            Err(Error::ManifestInvalid { branch, .. }) => {
                assert_eq!(String::from_utf8_lossy(&branch), "workspace/dev", "branch");
            }
            other => panic!("inferred: expected Err(ManifestInvalid), got {other:?}"),
        }
    }

    /// D-16: no manifest on the inferred branch leaves the repository not
    /// configured.
    #[test]
    fn missing_inferred_manifest_is_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-inferred-missing").expect("create scratch");
        let work = repo_with_remote(&scratch);
        commit_manifest(&scratch, &work, None);

        match inferred(&work) {
            Err(Error::ManifestMissing { branch }) => {
                assert_eq!(String::from_utf8_lossy(&branch), "workspace/dev", "branch");
            }
            other => panic!("inferred: expected Err(ManifestMissing), got {other:?}"),
        }
    }

    /// D-16: the manifest's tree entry present and its object gone leaves
    /// the repository not configured, as `ManifestUnreadable` naming the
    /// branch.
    #[test]
    fn unreadable_inferred_manifest_is_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-inferred-unreadable").expect("create scratch");
        let work = repo_with_remote(&scratch);
        delete_manifest_object(&scratch, &work);

        match inferred(&work) {
            Err(Error::ManifestUnreadable { branch, .. }) => {
                assert_eq!(String::from_utf8_lossy(&branch), "workspace/dev", "branch");
            }
            other => panic!("inferred: expected Err(ManifestUnreadable), got {other:?}"),
        }
    }

    /// The control for the D-16 tests: the same invalid manifest with
    /// `wsx.sourceBranch` set fails closed, as `Err` from `resolve`.
    #[test]
    fn invalid_manifest_with_the_key_set_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-key-invalid-manifest").expect("create scratch");
        let work = repo_with_remote(&scratch);
        commit_manifest(&scratch, &work, Some(b"sync a\n"));
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/dev");

        match refusal(&work) {
            Error::ManifestInvalid { branch, .. } => {
                assert_eq!(String::from_utf8_lossy(&branch), "workspace/dev", "branch");
            }
            other => panic!("resolve: expected Err(ManifestInvalid), got {other:?}"),
        }
    }

    #[test]
    fn require_returns_the_configured_model() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-configured").expect("create scratch");
        let work = chain_repo(&scratch);

        match required(&work) {
            Ok(model) => assert_eq!(
                model.workspace_tip.to_string(),
                tip(&scratch, &work, WORKSPACE),
                "workspace tip against git show-ref"
            ),
            Err(err) => panic!("require: expected a model, got {err:?}"),
        }
    }

    #[test]
    fn require_returns_the_inferred_model() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-inferred").expect("create scratch");
        let work = repo_with_remote(&scratch);

        match required(&work) {
            Ok(model) => {
                assert_eq!(
                    String::from_utf8_lossy(&model.workspace_branch),
                    "workspace/dev",
                    "workspace branch"
                );
                assert_eq!(
                    model.workspace_tip.to_string(),
                    tip(&scratch, &work, WORKSPACE),
                    "workspace tip against git show-ref"
                );
            }
            Err(err) => panic!("require: expected the inferred model, got {err:?}"),
        }
    }

    /// D-16: `require` reads an invalid inferred manifest as "not
    /// configured, run `wsx init`", keeping the parse error as the reason.
    #[test]
    fn require_wraps_a_manifest_failure_as_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-invalid").expect("create scratch");
        let work = repo_with_remote(&scratch);
        commit_manifest(&scratch, &work, Some(b"sync a\n"));

        let (reason, rendered) = wrapped_reason(&work);
        assert!(
            matches!(reason, Error::ManifestInvalid { .. }),
            "reason: expected ManifestInvalid, got {reason:?}"
        );
        assert!(
            rendered.contains(": sync a\n") && rendered.ends_with("\nRun wsx init."),
            "{rendered:?} does not carry the parse error and say run wsx init"
        );
    }

    /// D-16: `require` reads a missing inferred manifest as not configured.
    /// The control, still with no key: once `workspace/dev` commits a
    /// manifest again, `require` returns the model.
    #[test]
    fn require_wraps_a_missing_manifest_as_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-missing").expect("create scratch");
        let work = repo_with_remote(&scratch);
        commit_manifest(&scratch, &work, None);

        let (reason, rendered) = wrapped_reason(&work);
        assert!(
            matches!(reason, Error::ManifestMissing { .. }),
            "reason: expected ManifestMissing, got {reason:?}"
        );
        assert!(
            rendered.ends_with("\nRun wsx init."),
            "{rendered:?} does not say run wsx init"
        );

        commit_manifest(&scratch, &work, Some(b"only .planning\n"));
        match required(&work) {
            Ok(model) => assert_eq!(
                String::from_utf8_lossy(&model.workspace_branch),
                "workspace/dev",
                "workspace branch once the manifest is back"
            ),
            Err(err) => panic!("require once the manifest is back: got {err:?}"),
        }
    }

    /// D-16: `require` reads an unreadable inferred manifest as not
    /// configured, and the rendering keeps git's answer, which names the
    /// request it could not answer. The control, still with no key: writing
    /// the same bytes back restores the object under the same id, and
    /// `require` returns the model.
    #[test]
    fn require_wraps_an_unreadable_manifest_as_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-unreadable").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let id = delete_manifest_object(&scratch, &work);
        let request = format!(
            "{}:.wsx.conf",
            tip(&scratch, &work, "refs/heads/workspace/dev")
        );

        let (reason, rendered) = wrapped_reason(&work);
        assert!(
            matches!(reason, Error::ManifestUnreadable { .. }),
            "reason: expected ManifestUnreadable, got {reason:?}"
        );
        assert!(
            rendered.contains(&request) && rendered.ends_with("\nRun wsx init."),
            "{rendered:?} does not name the request {request} and say run wsx init"
        );

        let copy = scratch.root.join("manifest-copy");
        ok(write(&copy, b"only .planning\n"));
        let copy_arg = copy.to_str().expect("UTF-8 scratch path");
        let restored = run(&scratch, &work, &["hash-object", "-w", copy_arg]);
        assert_eq!(
            String::from_utf8_lossy(&restored).trim_end(),
            id,
            "git hash-object -w of the same bytes"
        );
        match required(&work) {
            Ok(model) => assert_eq!(
                String::from_utf8_lossy(&model.workspace_branch),
                "workspace/dev",
                "workspace branch once the object is back"
            ),
            Err(err) => panic!("require once the object is back: got {err:?}"),
        }
    }

    /// D-21: `require` passes the candidate list through, not wrapped.
    #[test]
    fn require_lists_the_candidates() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-candidates").expect("create scratch");
        let work = repo_with_remote(&scratch);
        two_personal_candidates(&scratch, &work);

        match required(&work) {
            Err(err) => assert_eq!(
                listed_candidates(&err),
                ["personal/workspace", "personal/workspace-backup"],
                "candidates"
            ),
            Ok(model) => panic!("require: expected Err(WorkspaceCandidates), got {model:?}"),
        }
    }

    /// `require` passes a failure that is not a manifest read through: an
    /// inferred branch with no integration branch is `NoIntegrationBranch`.
    #[test]
    fn require_passes_other_failures_through() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-other").expect("create scratch");
        let work = repo_with_remote(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        run(
            &scratch,
            &work,
            &["update-ref", "--no-deref", "-d", ORIGIN_HEAD],
        );

        match required(&work) {
            Err(err) => {
                no_integration(&err);
            }
            Ok(model) => panic!("require: expected Err(NoIntegrationBranch), got {model:?}"),
        }
    }

    /// `require` passes a git failure that is not a replacement refusal
    /// through unwrapped: in a repository with one candidate, `develop` on
    /// the base remote holds a blob, which git cannot peel to a commit, and
    /// `require` returns that `Error::Git`, not `NotConfigured` saying run
    /// `wsx init`.
    #[test]
    fn require_passes_a_git_failure_through() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-git").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let blob = ok(testing::object_id(&scratch, &work, "refs/heads/main:a.txt"));
        run(
            &scratch,
            &work,
            &["update-ref", ORIGIN_DEVELOP, blob.to_string().as_str()],
        );
        let peel = format!("{ORIGIN_DEVELOP}^{{commit}}");
        assert!(
            git_cannot_verify(&scratch, &work, &peel),
            "git peeled {ORIGIN_DEVELOP}, holding a blob, to a commit"
        );

        match required(&work) {
            Err(Error::Git(git::Error::ObjectMissing { request })) => assert_eq!(
                String::from_utf8_lossy(&request),
                format!("{blob}^{{commit}}"),
                "the request git could not answer"
            ),
            other => {
                panic!("require: expected Err(Git(ObjectMissing)) from the rung, got {other:?}")
            }
        }
    }

    /// The line `git ls-tree refs/heads/workspace/dev -- .wsx.conf` prints
    /// in `work`, newline trimmed.
    fn workspace_manifest_line(scratch: &Scratch, work: &Path) -> String {
        let stdout = run(
            scratch,
            work,
            &["ls-tree", "refs/heads/workspace/dev", "--", ".wsx.conf"],
        );
        String::from_utf8_lossy(&stdout).trim_end().to_owned()
    }

    /// Fails the test unless `workspace_manifest_line` starts with
    /// `mode_and_type`, such as `120000 blob `.
    fn assert_workspace_mode(scratch: &Scratch, work: &Path, mode_and_type: &str) {
        let line = workspace_manifest_line(scratch, work);
        assert!(
            line.starts_with(mode_and_type),
            "git ls-tree refs/heads/workspace/dev -- .wsx.conf printed {line:?}, \
             not {mode_and_type:?}"
        );
    }

    /// On `workspace/dev` in `work`: `git rm -q .wsx.conf`, then `change` in
    /// the working tree, then `commit_all`; `main` is checked out again with
    /// `git switch -q -f`.
    fn replace_manifest(scratch: &Scratch, work: &Path, change: impl FnOnce(&Path)) {
        run(scratch, work, &["switch", "-q", "workspace/dev"]);
        run(scratch, work, &["rm", "-q", ".wsx.conf"]);
        change(work);
        ok(commit_all(scratch, work, "manifest shape", T0 + 4 * TICK));
        run(scratch, work, &["switch", "-q", "-f", "main"]);
    }

    /// `workspace/dev`'s `.wsx.conf` in `work` becomes a symlink to `a.txt`,
    /// which `git ls-tree` shows as `120000 blob`.
    fn symlink_manifest(scratch: &Scratch, work: &Path) {
        replace_manifest(scratch, work, |work| {
            std::os::unix::fs::symlink("a.txt", work.join(".wsx.conf"))
                .unwrap_or_else(|err| panic!("symlink .wsx.conf: {err}"));
        });
        assert_workspace_mode(scratch, work, "120000 blob ");
    }

    /// The branch and kind of `err`; fails the test unless it is
    /// `Error::ManifestNotABlob`.
    fn not_a_blob(err: &Error) -> (String, &'static str) {
        match err {
            Error::ManifestNotABlob { branch, kind } => {
                (String::from_utf8_lossy(branch).into_owned(), kind)
            }
            other => panic!("expected Err(ManifestNotABlob), got {other:?}"),
        }
    }

    /// The branch `err` names; fails the test unless it is
    /// `Error::ManifestUnreadable`.
    fn unreadable_branch(err: &Error) -> String {
        match err {
            Error::ManifestUnreadable { branch, .. } => {
                String::from_utf8_lossy(branch).into_owned()
            }
            other => panic!("expected Err(ManifestUnreadable), got {other:?}"),
        }
    }

    /// Success Criterion 5: no `.wsx.conf` at the tip of a configured
    /// workspace branch fails closed, naming the branch.
    #[test]
    fn missing_manifest_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-missing-manifest").expect("create scratch");
        let work = chain_repo(&scratch);
        commit_manifest(&scratch, &work, None);
        assert_eq!(
            workspace_manifest_line(&scratch, &work),
            "",
            "git ls-tree refs/heads/workspace/dev -- .wsx.conf"
        );

        let err = refusal(&work);
        let rendered = err.to_string();
        match err {
            Error::ManifestMissing { branch } => {
                assert_eq!(String::from_utf8_lossy(&branch), "workspace/dev", "branch");
            }
            other => panic!("resolve: expected Err(ManifestMissing), got {other:?}"),
        }
        assert!(
            rendered.starts_with("workspace/dev has no .wsx.conf at its tip"),
            "{rendered:?} does not name the branch"
        );
    }

    /// D-19, RESEARCH Pitfall 8: a symlink's link text is never parsed as a
    /// manifest.
    #[test]
    fn symlink_manifest_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-symlink-manifest").expect("create scratch");
        let work = chain_repo(&scratch);
        symlink_manifest(&scratch, &work);

        assert_eq!(
            not_a_blob(&refusal(&work)),
            ("workspace/dev".to_owned(), "symlink"),
            "resolve's refusal"
        );
    }

    #[test]
    fn directory_manifest_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-directory-manifest").expect("create scratch");
        let work = chain_repo(&scratch);
        replace_manifest(&scratch, &work, |work| {
            ok(write(&work.join(".wsx.conf/x"), b"x\n"));
        });
        assert_workspace_mode(&scratch, &work, "040000 tree ");

        assert_eq!(
            not_a_blob(&refusal(&work)),
            ("workspace/dev".to_owned(), "directory"),
            "resolve's refusal"
        );
    }

    /// A real gitlink, added to the index with mode 160000 and committed
    /// without `git add --all`, which would stage its removal.
    #[test]
    fn submodule_manifest_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-submodule-manifest").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["switch", "-q", "workspace/dev"]);
        run(&scratch, &work, &["rm", "-q", ".wsx.conf"]);
        let head = tip(&scratch, &work, "refs/heads/workspace/dev");
        let cacheinfo = format!("160000,{head},.wsx.conf");
        run(
            &scratch,
            &work,
            &["update-index", "--add", "--cacheinfo", &cacheinfo],
        );
        run(&scratch, &work, &["commit", "-q", "-m", "gitlink"]);
        run(&scratch, &work, &["switch", "-q", "-f", "main"]);
        assert_workspace_mode(&scratch, &work, "160000 commit ");
        let kind = run(
            &scratch,
            &work,
            &["cat-file", "-t", "refs/heads/workspace/dev:.wsx.conf"],
        );
        assert_eq!(
            String::from_utf8_lossy(&kind).trim_end(),
            "commit",
            "git cat-file -t refs/heads/workspace/dev:.wsx.conf"
        );

        assert_eq!(
            not_a_blob(&refusal(&work)),
            ("workspace/dev".to_owned(), "submodule"),
            "resolve's refusal"
        );
    }

    /// The tree entry present and its object gone fails closed as
    /// `ManifestUnreadable`, never as a missing manifest.
    #[test]
    fn missing_blob_object_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-missing-blob").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_manifest_object(&scratch, &work);

        assert_eq!(
            unreadable_branch(&refusal(&work)),
            "workspace/dev",
            "resolve's refusal"
        );
    }

    /// `resolve`'s answer for `repo` through `git`, whose PATH holds
    /// `testing::counting_git`'s wrapper, and the git children it spawned,
    /// one logged argv each.
    fn counted(scratch: &Scratch, repo: &Repo, git: &Git) -> (RepoModel, Vec<String>) {
        let answer = resolve(repo, git)
            .unwrap_or_else(|err| panic!("resolve through the counting git: {err}"));
        (answer, testing::fake_git_log(scratch))
    }

    /// Fails the test unless `lines` starts, one line each, with `starts`,
    /// and holds nothing else; the message prints every logged argv.
    fn assert_children(lines: &[String], starts: &[&str]) {
        assert!(
            lines.len() == starts.len()
                && lines
                    .iter()
                    .zip(starts)
                    .all(|(line, start)| line.starts_with(start)),
            "expected {} git children starting {starts:?}, got {}:\n{}",
            starts.len(),
            lines.len(),
            lines.join("\n")
        );
    }

    /// The config read's argv, as the counting wrapper logs it.
    const CONFIG_READ: &str = "config -z --show-scope --show-origin --get-regexp";

    /// The listing's argv, as the counting wrapper logs it.
    const LISTING: &str = "--no-lazy-fetch for-each-ref --format=";

    /// The batch's argv, as the counting wrapper logs it.
    const BATCH: &str = "--no-lazy-fetch cat-file --batch=";

    /// D-26: one resolve aimed at wsx's own worktree spawns four git
    /// children: the version check, the config read, the listing and the
    /// batch.
    #[test]
    fn resolve_spawns_four_git_children_in_its_own_worktree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-count-own").expect("create scratch");
        let work = chain_repo(&scratch);
        let repo = Repo::discover(&work).expect("discover the fixture");
        let git = Git::for_repo(testing::counting_git(&scratch), &repo);

        let (answer, lines) = counted(&scratch, &repo, &git);
        assert!(
            matches!(answer, RepoModel::Configured(_)),
            "resolve: expected Configured, got {answer:?}"
        );
        assert_children(&lines, &["--version", CONFIG_READ, LISTING, BATCH]);
        assert_eq!(lines[0], "--version", "the first child");
    }

    /// D-31: aimed at a worktree that is not wsx's own, the helper first
    /// asks git for its `--local-env-vars`, a fifth child.
    #[test]
    fn resolve_aimed_at_another_worktree_adds_the_env_var_query() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-count-other").expect("create scratch");
        let work = chain_repo(&scratch);
        let repo = Repo::discover(&work).expect("discover the fixture");
        let git = Git::new(testing::counting_git(&scratch));

        let (answer, lines) = counted(&scratch, &repo, &git);
        assert!(
            matches!(answer, RepoModel::Configured(_)),
            "resolve: expected Configured, got {answer:?}"
        );
        assert_children(
            &lines,
            &[
                "--version",
                "rev-parse --local-env-vars",
                CONFIG_READ,
                LISTING,
                BATCH,
            ],
        );
        assert_eq!(lines[1], "rev-parse --local-env-vars", "the second child");
    }

    /// The control that the wrapper logs what runs: with two candidates
    /// `build` never runs, so no batch is spawned and three children are.
    #[test]
    fn resolve_without_one_candidate_skips_the_object_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-count-candidates").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(&scratch, &work, &["branch", "workspace/other"]);
        let repo = Repo::discover(&work).expect("discover the fixture");
        let git = Git::for_repo(testing::counting_git(&scratch), &repo);

        let (answer, lines) = counted(&scratch, &repo, &git);
        match answer {
            RepoModel::NotConfigured {
                inferred: Err(Error::WorkspaceCandidates { .. }),
            } => {}
            other => panic!("resolve: expected NotConfigured(WorkspaceCandidates), got {other:?}"),
        }
        assert_children(&lines, &["--version", CONFIG_READ, LISTING]);
        assert!(
            !lines.iter().any(|line| line.starts_with(BATCH)),
            "a batch ran without one candidate:\n{}",
            lines.join("\n")
        );
    }

    /// D-09, research G3: in a `--filter=blob:none` partial clone the
    /// manifest blob is not local, and resolving fails closed as
    /// `ManifestUnreadable` without fetching it, so resolving never reaches
    /// the network. Git first: with lazy fetch off it cannot read the blob
    /// either. The control, last: a plain `git cat-file -p` fetches it, and
    /// the same repository then resolves.
    #[test]
    fn partial_clone_manifest_is_unreadable_without_a_fetch() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-partial-clone").expect("create scratch");
        let source = scratch.root.join("source");
        std::fs::create_dir_all(&source)
            .unwrap_or_else(|err| panic!("create {}: {err}", source.display()));
        run(&scratch, &source, &["init", "-q", "-b", "main"]);
        ok(write(&source.join("a.txt"), b"a\n"));
        ok(commit_all(&scratch, &source, "main", T0));
        run(&scratch, &source, &["branch", "develop"]);
        run(&scratch, &source, &["switch", "-q", "-c", "workspace/dev"]);
        ok(write(&source.join(".wsx.conf"), b"only .planning\n"));
        ok(commit_all(&scratch, &source, "manifest", T0 + TICK));
        run(&scratch, &source, &["switch", "-q", "main"]);
        set_config(&scratch, &source, "uploadpack.allowFilter", "true");
        let url = format!("file://{}", source.display());
        run(
            &scratch,
            &scratch.root,
            &[
                "clone",
                "-q",
                "--no-checkout",
                "--filter=blob:none",
                &url,
                "pc",
            ],
        );
        let pc = scratch
            .root
            .join("pc")
            .canonicalize()
            .expect("canonicalize pc");
        run(
            &scratch,
            &pc,
            &["branch", "workspace/dev", "origin/workspace/dev"],
        );
        set_config(&scratch, &pc, "wsx.sourceBranch", "workspace/dev");
        let local = |when: &str| {
            assert_ne!(
                exit_code(
                    &scratch,
                    &pc,
                    &[
                        "--no-lazy-fetch",
                        "cat-file",
                        "-e",
                        "workspace/dev:.wsx.conf"
                    ]
                ),
                Some(0),
                "git --no-lazy-fetch cat-file -e workspace/dev:.wsx.conf {when}"
            );
        };
        local("before resolve");

        assert_eq!(
            unreadable_branch(&refusal(&pc)),
            "workspace/dev",
            "resolve's refusal"
        );
        local("after resolve");

        assert_eq!(
            run(
                &scratch,
                &pc,
                &["cat-file", "-p", "workspace/dev:.wsx.conf"]
            ),
            b"only .planning\n",
            "git cat-file -p, which fetches the blob"
        );
        assert_lists(&pc, ".planning");
    }

    /// The tip commit's loose object gone: the ref still holds its id, and
    /// the read of the commit fails closed as `ManifestUnreadable`.
    #[test]
    fn missing_tip_commit_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-missing-tip").expect("create scratch");
        let work = chain_repo(&scratch);
        let id = tip(&scratch, &work, "refs/heads/workspace/dev");
        let (dir, file) = id.split_at(2);
        let path = work.join(".git/objects").join(dir).join(file);
        assert!(
            path.is_file(),
            "the tip commit {id} is not the loose object {}",
            path.display()
        );
        std::fs::remove_file(&path)
            .unwrap_or_else(|err| panic!("remove {}: {err}", path.display()));
        assert_ne!(
            exit_code(&scratch, &work, &["cat-file", "-e", &id]),
            Some(0),
            "git cat-file -e {id} after its object was deleted"
        );

        assert_eq!(
            unreadable_branch(&refusal(&work)),
            "workspace/dev",
            "resolve's refusal"
        );
    }

    #[test]
    fn invalid_manifest_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-invalid-manifest").expect("create scratch");
        let work = chain_repo(&scratch);
        commit_manifest(&scratch, &work, Some(b"only a\nsync a\n"));

        let err = refusal(&work);
        let rendered = err.to_string();
        match err {
            Error::ManifestInvalid { branch, source } => {
                assert_eq!(String::from_utf8_lossy(&branch), "workspace/dev", "branch");
                assert_eq!(source.line, 2, "the refused line");
            }
            other => panic!("resolve: expected Err(ManifestInvalid), got {other:?}"),
        }
        assert!(
            rendered.starts_with(".wsx.conf at the tip of workspace/dev: line 2: ")
                && rendered.ends_with(": sync a"),
            "{rendered:?} does not name line 2 and its text"
        );
    }

    /// The control for the non-blob refusals: an executable file is a
    /// regular file, and resolves.
    #[test]
    fn executable_manifest_resolves() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-executable-manifest").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["switch", "-q", "workspace/dev"]);
        run(
            &scratch,
            &work,
            &["update-index", "--chmod=+x", ".wsx.conf"],
        );
        run(&scratch, &work, &["commit", "-q", "-m", "executable"]);
        run(&scratch, &work, &["switch", "-q", "-f", "main"]);
        assert_workspace_mode(&scratch, &work, "100755 blob ");

        let model = configured(&work);
        assert_eq!(
            model.personal_paths(),
            vec![&b".wsx.conf"[..], &b".worktrees"[..], &b".planning"[..]],
            "personal paths"
        );
    }

    /// Third review, finding 2: a tip whose root tree is out of git's order
    /// fails closed, so a `.wsx.conf` git cannot resolve there reads neither
    /// as present nor as missing.
    #[test]
    fn unsorted_tree_manifest_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-unsorted-tree").expect("create scratch");
        let work = chain_repo(&scratch);
        let (commit, _) = ok(testing::raw_tree_commit(
            &scratch,
            &work,
            &[("z.txt", b"z\n"), (".wsx.conf", b"only .planning\n")],
        ));
        run(
            &scratch,
            &work,
            &[
                "update-ref",
                "refs/heads/workspace/dev",
                &commit.to_string(),
            ],
        );
        assert_ne!(
            exit_code(
                &scratch,
                &work,
                &["cat-file", "blob", "refs/heads/workspace/dev:.wsx.conf"]
            ),
            Some(0),
            "git cat-file blob refs/heads/workspace/dev:.wsx.conf found it"
        );

        match refusal(&work) {
            Error::ManifestUnreadable {
                branch,
                source: git::Error::ObjectMissing { request },
            } => {
                assert_eq!(String::from_utf8_lossy(&branch), "workspace/dev", "branch");
                assert_eq!(
                    String::from_utf8_lossy(&request),
                    format!("{commit}:.wsx.conf"),
                    "the request ObjectMissing names"
                );
            }
            other => {
                panic!("resolve: expected Err(ManifestUnreadable(ObjectMissing)), got {other:?}")
            }
        }
    }

    /// D-16: with no `wsx.sourceBranch`, a symlink manifest on the inferred
    /// branch is `NotConfigured`, and `require` says run `wsx init`. The
    /// variant is asserted, not only the wrapping: link text parsed as a
    /// manifest would be `ManifestInvalid`, which `require` wraps too. The
    /// control, still with no key: a regular `.wsx.conf` committed in its
    /// place, and `require` returns the model.
    #[test]
    fn require_wraps_a_non_blob_manifest_as_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-require-not-a-blob").expect("create scratch");
        let work = repo_with_remote(&scratch);
        symlink_manifest(&scratch, &work);

        match inferred(&work) {
            Err(err) => assert_eq!(
                not_a_blob(&err),
                ("workspace/dev".to_owned(), "symlink"),
                "inferred"
            ),
            Ok(model) => panic!("inferred: expected Err(ManifestNotABlob), got {model:?}"),
        }
        let (reason, rendered) = wrapped_reason(&work);
        assert_eq!(
            not_a_blob(&reason),
            ("workspace/dev".to_owned(), "symlink"),
            "require's reason"
        );
        assert!(
            rendered.ends_with("\nRun wsx init."),
            "{rendered:?} does not say run wsx init"
        );

        replace_manifest(&scratch, &work, |work| {
            ok(write(&work.join(".wsx.conf"), b"only .planning\n"));
        });
        assert_workspace_mode(&scratch, &work, "100644 blob ");
        match required(&work) {
            Ok(model) => assert_eq!(
                String::from_utf8_lossy(&model.workspace_branch),
                "workspace/dev",
                "workspace branch once the manifest is a regular file"
            ),
            Err(err) => panic!("require with a regular manifest: got {err:?}"),
        }
    }

    /// `workspace/dev`'s tip in `work` commits `.wsx.conf` holding `bytes`;
    /// `main` stays checked out.
    fn manifest_on_workspace(scratch: &Scratch, work: &Path, bytes: &[u8]) {
        commit_manifest(scratch, work, Some(bytes));
    }

    /// `chain_repo` with `bytes` as `workspace/dev`'s manifest, resolved.
    fn model_with_manifest(scratch: &Scratch, bytes: &[u8]) -> (PathBuf, Model) {
        let work = chain_repo(scratch);
        manifest_on_workspace(scratch, &work, bytes);
        let model = configured(&work);
        (work, model)
    }

    /// `paths` as text, for comparing personal-path lists.
    fn path_texts(paths: &[&[u8]]) -> Vec<String> {
        paths
            .iter()
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect()
    }

    /// The model `work` resolves to with `wsx.worktreeDir` set to `value`.
    fn worktree_dir_resolved(scratch: &Scratch, work: &Path, value: &str) -> Result<Model, Error> {
        set_config(scratch, work, WORKTREE_DIR, value);
        match resolved(work) {
            Ok(RepoModel::Configured(model)) => Ok(*model),
            Ok(other) => panic!("resolve: expected Configured or an error, got {other:?}"),
            Err(err) => Err(err),
        }
    }

    /// The `value` and `problem` of `err`; fails the test unless it is
    /// `Error::WorktreeDirInvalid`.
    fn worktree_dir_problem(err: Error) -> (String, Problem) {
        match err {
            Error::WorktreeDirInvalid { value, problem } => {
                (String::from_utf8_lossy(&value).into_owned(), problem)
            }
            other => panic!("expected Err(WorktreeDirInvalid), got {other:?}"),
        }
    }

    /// CONF-02: no agent's directory is personal unless declared.
    #[test]
    fn undeclared_path_is_not_personal() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-undeclared").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"");
        assert!(model.manifest.entries.is_empty(), "the manifest's entries");

        assert!(
            !model.is_personal(b".planning/x"),
            "is_personal(.planning/x)"
        );
        assert!(!model.is_personal(b"CLAUDE.md"), "is_personal(CLAUDE.md)");
    }

    /// CONF-02: the same paths are personal once the manifest declares them
    /// `only`, in the same repository, on a fresh resolve.
    #[test]
    fn declared_path_is_personal() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-declared").expect("create scratch");
        let (work, before) = model_with_manifest(&scratch, b"");
        assert!(
            !before.is_personal(b".planning/x") && !before.is_personal(b"CLAUDE.md"),
            "the paths are personal before the manifest declares them"
        );

        manifest_on_workspace(&scratch, &work, b"only .planning\nonly CLAUDE.md\n");
        let after = configured(&work);
        assert!(
            after.is_personal(b".planning/x"),
            "is_personal(.planning/x)"
        );
        assert!(after.is_personal(b"CLAUDE.md"), "is_personal(CLAUDE.md)");
    }

    /// A `modified` line names a shared path, so it is read and not listed.
    #[test]
    fn modified_path_is_not_personal() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-modified").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"modified README.md\n");
        let entries: Vec<_> = model
            .manifest
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.kind.clone(),
                    String::from_utf8_lossy(&entry.path).into_owned(),
                )
            })
            .collect();
        assert_eq!(
            entries,
            [(EntryKind::Modified, "README.md".to_owned())],
            "the manifest's entries"
        );

        assert!(!model.is_personal(b"README.md"), "is_personal(README.md)");
        assert_eq!(
            path_texts(&model.personal_paths()),
            [".wsx.conf", ".worktrees"],
            "personal paths"
        );
    }

    #[test]
    fn modified_entry_covers_paths_below_it() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-modified-directory").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"modified docs\nonly notes\n");

        assert!(model.is_modified(b"docs"));
        assert!(model.is_modified(b"docs/guide.md"));
        assert!(!model.is_modified(b"docs-extra/guide.md"));
        assert!(!model.is_modified(b"notes/guide.md"));
    }

    /// A `shared` entry covers its path and the paths below it, never a
    /// sibling sharing its prefix, and never a personal path: a built-in
    /// stays personal even under a `shared` line (D-11, T-10-03).
    #[test]
    fn is_shared_is_false_for_a_personal_path() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-shared-personal").expect("create scratch");
        let (_, model) = model_with_manifest(
            &scratch,
            b"only notes\nshared notes2\nshared .worktrees/x\n",
        );

        assert!(model.is_shared(b"notes2"));
        assert!(model.is_shared(b"notes2/x"));
        assert!(!model.is_shared(b"notes/x"));
        assert!(!model.is_shared(b".wsx.conf"));
        assert!(!model.is_shared(b"notes2X"));
        assert!(!model.is_shared(b".worktrees/x/y"));
    }

    #[test]
    fn built_ins_are_personal_with_an_empty_manifest() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-built-ins").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"");

        assert!(model.is_personal(b".wsx.conf"), "is_personal(.wsx.conf)");
        assert!(
            model.is_personal(b".worktrees/x"),
            "is_personal(.worktrees/x)"
        );
        assert!(!model.is_personal(b".wsx.confX"), "is_personal(.wsx.confX)");
        assert!(
            !model.is_personal(b".worktreesX"),
            "is_personal(.worktreesX)"
        );
    }

    /// D-20: `wsx.worktreeDir` replaces `.worktrees` in the built-ins.
    #[test]
    fn custom_worktree_dir_replaces_the_default() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-worktree-dir").expect("create scratch");
        let work = chain_repo(&scratch);
        manifest_on_workspace(&scratch, &work, b"only a\n");
        let model = worktree_dir_resolved(&scratch, &work, ".wt")
            .unwrap_or_else(|err| panic!("resolve with wsx.worktreeDir=.wt: {err:?}"));

        assert_eq!(
            path_texts(&model.personal_paths()),
            [".wsx.conf", ".wt", "a"],
            "personal paths"
        );
        assert!(model.is_personal(b".wt/x"), "is_personal(.wt/x)");
        assert!(
            !model.is_personal(b".worktrees/x"),
            "is_personal(.worktrees/x)"
        );
    }

    /// D-20, D-14: one trailing `/` is stripped, as from a manifest path.
    #[test]
    fn worktree_dir_trailing_slash_is_stripped() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-worktree-dir-slash").expect("create scratch");
        let work = chain_repo(&scratch);
        let model = worktree_dir_resolved(&scratch, &work, ".wt/")
            .unwrap_or_else(|err| panic!("resolve with wsx.worktreeDir=.wt/: {err:?}"));

        assert_eq!(model.worktree_dir, b".wt".to_vec(), "worktree dir");
        assert_eq!(
            path_texts(&model.personal_paths()),
            [".wsx.conf", ".wt", ".planning"],
            "personal paths"
        );
    }

    /// D-20, D-14: a `..` component is refused, as in a manifest path.
    #[test]
    fn worktree_dir_with_a_dot_component_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-worktree-dir-dot").expect("create scratch");
        let work = chain_repo(&scratch);
        let err = match worktree_dir_resolved(&scratch, &work, "../x") {
            Err(err) => err,
            Ok(model) => panic!("resolve with wsx.worktreeDir=../x: got {model:?}"),
        };

        assert_eq!(
            worktree_dir_problem(err),
            ("../x".to_owned(), Problem::DotComponent),
            "resolve's refusal"
        );
    }

    #[test]
    fn absolute_worktree_dir_is_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-worktree-dir-absolute").expect("create scratch");
        let work = chain_repo(&scratch);
        let err = match worktree_dir_resolved(&scratch, &work, "/x") {
            Err(err) => err,
            Ok(model) => panic!("resolve with wsx.worktreeDir=/x: got {model:?}"),
        };

        assert_eq!(
            worktree_dir_problem(err),
            ("/x".to_owned(), Problem::AbsolutePath),
            "resolve's refusal"
        );
    }

    /// D-18: a repeated `wsx.worktreeDir` is refused with both values.
    #[test]
    fn repeated_worktree_dir_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-worktree-dir-repeated").expect("create scratch");
        let work = chain_repo(&scratch);
        run(
            &scratch,
            &work,
            &["config", "--local", "--add", WORKTREE_DIR, "a"],
        );
        run(
            &scratch,
            &work,
            &["config", "--local", "--add", WORKTREE_DIR, "b"],
        );

        match refusal(&work) {
            Error::KeyRepeated { key, values } => {
                assert_eq!(key, WORKTREE_DIR, "key");
                assert_eq!(texts(&values), ["a", "b"], "values");
            }
            other => panic!("resolve: expected Err(KeyRepeated), got {other:?}"),
        }
    }

    /// D-18: an empty `wsx.worktreeDir` is refused, not read as unset.
    #[test]
    fn empty_worktree_dir_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-worktree-dir-empty").expect("create scratch");
        let work = chain_repo(&scratch);
        set_config(&scratch, &work, WORKTREE_DIR, "");

        match refusal(&work) {
            Error::KeyEmpty { key } => assert_eq!(key, WORKTREE_DIR, "key"),
            other => panic!("resolve: expected Err(KeyEmpty), got {other:?}"),
        }
    }

    /// D-19's empty edge: a manifest of comments declares nothing, and the
    /// list is exactly the built-ins.
    #[test]
    fn comments_only_manifest_leaves_the_built_ins() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-comments-only").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"# personal paths\n#only x\n");

        assert_eq!(
            path_texts(&model.personal_paths()),
            [".wsx.conf", ".worktrees"],
            "personal paths"
        );
    }

    #[test]
    fn one_line_manifest_adds_one_path() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-one-line").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"only a\n");

        assert_eq!(
            path_texts(&model.personal_paths()),
            [".wsx.conf", ".worktrees", "a"],
            "personal paths"
        );
    }

    /// The list is the built-ins, then each `only` line in file order, and
    /// the same on a repeated call and on a fresh resolve.
    #[test]
    fn personal_list_is_built_ins_then_declarations_in_file_order() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-list-order").expect("create scratch");
        let (work, model) = model_with_manifest(&scratch, b"only z\nmodified m\nonly a\n");
        let first = path_texts(&model.personal_paths());
        assert_eq!(
            first,
            [".wsx.conf", ".worktrees", "z", "a"],
            "personal paths"
        );

        assert_eq!(
            path_texts(&model.personal_paths()),
            first,
            "personal paths on a second call"
        );
        assert_eq!(
            path_texts(&configured(&work).personal_paths()),
            first,
            "personal paths on a fresh resolve"
        );
    }

    /// D-13: duplicate declarations are kept, with no collision.
    #[test]
    fn duplicate_declarations_stay_in_the_list() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-duplicates").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"only a\nonly a\n");

        assert_eq!(
            path_texts(&model.personal_paths()),
            [".wsx.conf", ".worktrees", "a", "a"],
            "personal paths"
        );
        assert!(model.is_personal(b"a/x"), "is_personal(a/x)");
    }

    /// D-13: declaring a built-in is accepted and kept in the manifest with
    /// its line number, and `.wsx.conf` stays personal.
    #[test]
    fn built_in_declaration_stays_in_the_manifest() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-built-in-declared").expect("create scratch");
        let (_, model) = model_with_manifest(&scratch, b"only .wsx.conf\n");
        let entry = model
            .manifest
            .entries
            .first()
            .unwrap_or_else(|| panic!("the manifest has no entries: {:?}", model.manifest));

        assert_eq!(entry.line, 1, "the entry's line");
        assert_eq!(entry.kind, EntryKind::Only, "the entry's kind");
        assert_eq!(entry.path, b".wsx.conf".to_vec(), "the entry's path");
        assert!(model.is_personal(b".wsx.conf"), "is_personal(.wsx.conf)");
    }

    /// `personal_paths()` as `state_child` prints it: each path C-quoted,
    /// joined with commas.
    fn personal_marker(model: &Model) -> String {
        model
            .personal_paths()
            .iter()
            .map(|path| String::from_utf8_lossy(&git::c_quote(path)).into_owned())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// `personal_paths()` of `model` as owned text.
    fn personal_list(model: &Model) -> Vec<String> {
        path_texts(&model.personal_paths())
    }

    /// `path` as a git argument; the scratch root is UTF-8.
    fn arg(path: &Path) -> &str {
        path.to_str().expect("UTF-8 scratch path")
    }

    /// `<work>`'s linked worktree `<root>/linked`, detached at `main`'s
    /// commit, canonical.
    fn linked_worktree(scratch: &Scratch, work: &Path) -> PathBuf {
        let linked = scratch.root.join("linked");
        run(
            scratch,
            work,
            &["worktree", "add", "-q", "--detach", arg(&linked), "main"],
        );
        linked
            .canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", linked.display()))
    }

    /// Success Criterion 4, T-04-23: an uncommitted edit to `.wsx.conf`,
    /// which `git status` sees, changes nothing.
    #[test]
    fn working_tree_edit_changes_nothing() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-dirty-manifest").expect("create scratch");
        let work = chain_repo(&scratch);
        let before = personal_list(&configured(&work));
        run(&scratch, &work, &["switch", "-q", "workspace/dev"]);
        ok(write(&work.join(".wsx.conf"), b"only other\n"));
        let status = run(&scratch, &work, &["status", "--porcelain"]);
        assert_eq!(
            String::from_utf8_lossy(&status),
            " M .wsx.conf\n",
            "git status --porcelain after the edit"
        );

        let after = configured(&work);
        assert_eq!(
            personal_list(&after),
            before,
            "personal paths after the edit"
        );
        assert!(!after.is_personal(b"other/x"), "is_personal(other/x)");
    }

    /// Success Criterion 4: a checkout without the file resolves the list
    /// the workspace branch's checkout does.
    #[test]
    fn clean_checkout_resolves_the_same_list() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-clean-checkout").expect("create scratch");
        let work = chain_repo(&scratch);
        assert!(
            !work.join(".wsx.conf").exists(),
            "main's checkout holds .wsx.conf"
        );
        let from_main = personal_list(&configured(&work));
        run(&scratch, &work, &["switch", "-q", "workspace/dev"]);
        assert!(
            work.join(".wsx.conf").is_file(),
            "workspace/dev's checkout has no .wsx.conf"
        );

        let from_workspace = personal_list(&configured(&work));
        assert_eq!(
            from_main, from_workspace,
            "the list from main against workspace/dev's"
        );
        assert_eq!(
            from_main,
            [".wsx.conf", ".worktrees", ".planning"],
            "personal paths"
        );
    }

    /// CONF-07: a linked worktree resolves the main worktree's model.
    #[test]
    fn linked_worktree_resolves_the_same_list() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-linked-worktree").expect("create scratch");
        let work = chain_repo(&scratch);
        let main = configured(&work);
        let linked = linked_worktree(&scratch, &work);
        assert!(
            !linked.join(".wsx.conf").exists(),
            "the linked worktree holds .wsx.conf"
        );

        let from_linked = configured(&linked);
        assert_eq!(
            personal_list(&from_linked),
            personal_list(&main),
            "the list from the linked worktree against the main one"
        );
        assert_eq!(
            from_linked.workspace_tip, main.workspace_tip,
            "workspace tip"
        );
    }

    /// CONF-07: a bare clone with no remote, configured there, resolves the
    /// same list, its integration branch the local `develop`.
    #[test]
    fn bare_repo_resolves_the_same_model() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-bare").expect("create scratch");
        let work = chain_repo(&scratch);
        let main = configured(&work);
        run(
            &scratch,
            &work,
            &["branch", "develop", "refs/remotes/origin/develop"],
        );
        let bare = scratch.root.join("bare.git");
        run(
            &scratch,
            &scratch.root,
            &["clone", "-q", "--bare", arg(&work), arg(&bare)],
        );
        let bare = bare
            .canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", bare.display()));
        run(&scratch, &bare, &["remote", "remove", "origin"]);
        set_config(&scratch, &bare, "wsx.sourceBranch", "workspace/dev");
        let develop = tip(&scratch, &bare, "refs/heads/develop");

        let model = configured(&bare);
        assert_eq!(
            model.integration.full_ref,
            b"refs/heads/develop".to_vec(),
            "integration ref"
        );
        assert_eq!(
            model.integration.tip.to_string(),
            develop,
            "integration tip"
        );
        assert_eq!(model.base_remote, None, "base remote");
        assert_eq!(
            model.workspace_tip.to_string(),
            tip(&scratch, &bare, "refs/heads/workspace/dev"),
            "workspace tip against git show-ref in the bare repository"
        );
        assert_eq!(
            personal_list(&model),
            personal_list(&main),
            "the list from the bare repository against the clone's"
        );
    }

    /// CONF-07: a SHA-256 repository resolves the same list, its tip a
    /// 64-digit id.
    #[test]
    fn sha256_repo_resolves_the_same_model() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-sha256").expect("create scratch");
        let main = configured(&chain_repo(&scratch));
        let repo_dir = scratch.root.join("sha256");
        run(
            &scratch,
            &scratch.root,
            &[
                "init",
                "-q",
                "-b",
                "main",
                "--object-format=sha256",
                arg(&repo_dir),
            ],
        );
        ok(write(&repo_dir.join("a.txt"), b"a\n"));
        ok(commit_all(&scratch, &repo_dir, "main", T0));
        run(&scratch, &repo_dir, &["branch", "develop"]);
        run(
            &scratch,
            &repo_dir,
            &["switch", "-q", "-c", "workspace/dev"],
        );
        ok(write(&repo_dir.join(".wsx.conf"), b"only .planning\n"));
        ok(commit_all(&scratch, &repo_dir, "manifest", T0 + TICK));
        run(&scratch, &repo_dir, &["switch", "-q", "main"]);
        set_config(&scratch, &repo_dir, "wsx.sourceBranch", "workspace/dev");
        let repo_dir = repo_dir
            .canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", repo_dir.display()));
        let workspace = tip(&scratch, &repo_dir, "refs/heads/workspace/dev");

        let model = configured(&repo_dir);
        let tip_hex = model.workspace_tip.to_string();
        assert_eq!(
            tip_hex.len(),
            64,
            "workspace tip {tip_hex} is not SHA-256 length"
        );
        assert_eq!(tip_hex, workspace, "workspace tip against git show-ref");
        assert_eq!(
            personal_list(&model),
            personal_list(&main),
            "the list from the SHA-256 repository against the SHA-1 one"
        );
    }

    /// CONF-07 from a hook: a real pre-commit hook of a partial commit in a
    /// linked worktree runs `state_child`, with the `GIT_DIR` and
    /// `GIT_INDEX_FILE` git exports to it, and the child resolves the main
    /// worktree's list. The child prints both variables, so the test fails
    /// if git did not export them.
    #[test]
    fn hook_environment_resolves_the_same_list() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-hook").expect("create scratch");
        let work = chain_repo(&scratch);
        let expected = personal_marker(&configured(&work));
        let linked = linked_worktree(&scratch, &work);
        ok(testing::install_hook(
            &work.join(".git/hooks"),
            "pre-commit",
            &child_path("state_child"),
        ));
        ok(write(&linked.join("a.txt"), b"a in linked\n"));
        let mut env = scratch.env.clone();
        env.push((START_VAR.into(), linked.clone().into()));
        let output = ok(testing::git_in_env(
            &env,
            &linked,
            ["commit", "-q", "-m", "x", "a.txt"],
        ));
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            testing::failed_run("the partial commit in the linked worktree", &output)
        );
        let git_dir = work.join(".git/worktrees/linked");
        assert_eq!(
            ok(testing::marker(&output, "env_GIT_DIR")),
            git_dir.display().to_string(),
            "the hook's GIT_DIR"
        );
        let index = PathBuf::from(ok(testing::marker(&output, "env_GIT_INDEX_FILE")));
        let index = ok(testing::canonical_parent(&linked, &index));
        assert_eq!(index.parent(), Some(git_dir.as_path()), "the hook's index");

        assert_eq!(
            ok(testing::marker(&output, "state")),
            "configured",
            "child state; error: {:?}",
            testing::marker(&output, "error")
        );
        assert_eq!(
            ok(testing::marker(&output, "personal")),
            expected,
            "the list in the hook against the main worktree's"
        );
    }

    /// A model is a value: a commit after resolving changes neither its tip
    /// nor its list, and a fresh resolve sees the new ones.
    #[test]
    fn model_is_a_snapshot_of_the_tip_it_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-snapshot").expect("create scratch");
        let work = chain_repo(&scratch);
        let first = configured(&work);
        let first_tip = tip(&scratch, &work, "refs/heads/workspace/dev");
        assert_eq!(first.workspace_tip.to_string(), first_tip, "first tip");

        manifest_on_workspace(&scratch, &work, b"only notes\n");
        let new_tip = tip(&scratch, &work, "refs/heads/workspace/dev");
        assert_ne!(new_tip, first_tip, "the commit moved workspace/dev");
        assert_eq!(
            first.workspace_tip.to_string(),
            first_tip,
            "the first model's tip after the commit"
        );
        assert_eq!(
            personal_list(&first),
            [".wsx.conf", ".worktrees", ".planning"],
            "the first model's list after the commit"
        );

        let fresh = configured(&work);
        assert_eq!(fresh.workspace_tip.to_string(), new_tip, "a fresh tip");
        assert_eq!(
            personal_list(&fresh),
            [".wsx.conf", ".worktrees", "notes"],
            "a fresh list"
        );
    }

    /// Every file under `<work>/.git`, as its path relative to `.git` and its
    /// bytes (a symlink's target), sorted by path; no timestamps or modes.
    fn repository_snapshot(work: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        use std::os::unix::ffi::OsStrExt;

        let root = work.join(".git");
        let mut files = Vec::new();
        let mut pending = vec![root.clone()];
        while let Some(dir) = pending.pop() {
            let entries = std::fs::read_dir(&dir)
                .unwrap_or_else(|err| panic!("read {}: {err}", dir.display()));
            for entry in entries {
                let entry = entry.unwrap_or_else(|err| panic!("read {}: {err}", dir.display()));
                let path = entry.path();
                let kind = entry
                    .file_type()
                    .unwrap_or_else(|err| panic!("stat {}: {err}", path.display()));
                let bytes = if kind.is_dir() {
                    pending.push(path);
                    continue;
                } else if kind.is_symlink() {
                    std::fs::read_link(&path)
                        .unwrap_or_else(|err| panic!("read link {}: {err}", path.display()))
                        .as_os_str()
                        .as_bytes()
                        .to_vec()
                } else {
                    std::fs::read(&path)
                        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
                };
                let relative = path
                    .strip_prefix(&root)
                    .unwrap_or_else(|err| {
                        panic!("{} under {}: {err}", path.display(), root.display())
                    })
                    .to_path_buf();
                files.push((relative, bytes));
            }
        }
        files.sort();
        files
    }

    /// The paths at which `before` and `after` differ.
    fn changed_paths(
        before: &[(PathBuf, Vec<u8>)],
        after: &[(PathBuf, Vec<u8>)],
    ) -> BTreeSet<PathBuf> {
        let before: BTreeSet<_> = before.iter().collect();
        let after: BTreeSet<_> = after.iter().collect();
        before
            .symmetric_difference(&after)
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// D-09, CONF-02's concurrency edge: resolving leaves every file under
    /// `.git` byte-identical, so an interrupted or parallel resolve has
    /// nothing to corrupt.
    #[test]
    fn resolve_changes_nothing_in_the_repository() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-read-only").expect("create scratch");
        let work = chain_repo(&scratch);
        let before = repository_snapshot(&work);
        assert!(
            before
                .iter()
                .any(|(path, _)| path == Path::new("refs/heads/workspace/dev")),
            "the snapshot does not hold refs/heads/workspace/dev"
        );

        configured(&work);
        let after = repository_snapshot(&work);
        assert_eq!(
            changed_paths(&before, &after),
            BTreeSet::new(),
            "files under .git that resolving changed"
        );
    }

    /// The control for the snapshot: a ref update between two snapshots
    /// shows up, so the snapshot is not blind.
    #[test]
    fn repository_snapshot_sees_a_ref_change() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-snapshot-control").expect("create scratch");
        let work = chain_repo(&scratch);
        let before = repository_snapshot(&work);
        run(&scratch, &work, &["update-ref", "refs/heads/x", "HEAD"]);
        let after = repository_snapshot(&work);

        assert!(
            changed_paths(&before, &after).contains(Path::new("refs/heads/x")),
            "the snapshot missed the new ref refs/heads/x: {:?}",
            changed_paths(&before, &after)
        );
    }

    /// The workspace manifest as git names it, read through every
    /// replacement git follows.
    const WORKSPACE_MANIFEST: &str = "refs/heads/workspace/dev:.wsx.conf";

    /// `git rev-parse --verify <rev>` in `work`, as hex. Read every id a
    /// test needs before it adds a replacement, which changes this answer.
    fn rev_id(scratch: &Scratch, work: &Path, rev: &str) -> String {
        let stdout = run(scratch, work, &["rev-parse", "--verify", rev]);
        String::from_utf8_lossy(&stdout).trim_end().to_owned()
    }

    /// On a new branch `name` from `workspace/dev` in `work`, `.wsx.conf`
    /// holding `bytes`, committed, with `main` checked out again by
    /// `git switch -q -f`. Returns the side commit's id: a real commit, with
    /// its tree at `<id>^{tree}` and its manifest blob at `<id>:.wsx.conf`.
    fn side_manifest(scratch: &Scratch, work: &Path, name: &str, bytes: &[u8]) -> String {
        run(
            scratch,
            work,
            &["switch", "-q", "-c", name, "workspace/dev"],
        );
        ok(write(&work.join(".wsx.conf"), bytes));
        ok(commit_all(scratch, work, name, T0 + 5 * TICK));
        run(scratch, work, &["switch", "-q", "-f", "main"]);
        rev_id(scratch, work, name)
    }

    /// One commit's ids: the commit, its root tree and its `.wsx.conf` blob.
    struct Objects {
        commit: String,
        tree: String,
        blob: String,
    }

    /// The `Objects` of the commit `rev` names in `work`.
    fn objects(scratch: &Scratch, work: &Path, rev: &str) -> Objects {
        Objects {
            commit: rev_id(scratch, work, &format!("{rev}^{{commit}}")),
            tree: rev_id(scratch, work, &format!("{rev}^{{tree}}")),
            blob: rev_id(scratch, work, &format!("{rev}:.wsx.conf")),
        }
    }

    /// The workspace tip `a` (`only .planning`) and the side manifests `b`
    /// (`only b`) and `c` (`only c`) in `work`, each read before any
    /// replacement exists.
    struct Sides {
        a: Objects,
        b: Objects,
        c: Objects,
    }

    /// Makes the side manifests `b` and `c` in `work` and reads `Sides`.
    fn sides(scratch: &Scratch, work: &Path) -> Sides {
        let b = side_manifest(scratch, work, "side-b", b"only b\n");
        let c = side_manifest(scratch, work, "side-c", b"only c\n");
        Sides {
            a: objects(scratch, work, "refs/heads/workspace/dev"),
            b: objects(scratch, work, &b),
            c: objects(scratch, work, &c),
        }
    }

    /// What `git cat-file blob refs/heads/workspace/dev:.wsx.conf` answers
    /// in `work` under `env`, whatever its exit status.
    fn git_manifest_in(env: &testing::Env, work: &Path) -> Output {
        ok(testing::git_in_env(
            env,
            work,
            ["cat-file", "blob", WORKSPACE_MANIFEST],
        ))
    }

    /// The bytes git prints for the workspace manifest in `work`; fails the
    /// test, printing git's stderr, when git fails.
    fn git_prints(scratch: &Scratch, work: &Path) -> String {
        let output = git_manifest_in(&scratch.env, work);
        assert_eq!(
            output.status.code(),
            Some(0),
            "git cat-file blob {WORKSPACE_MANIFEST} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// git's stderr for the workspace manifest in `work`; fails the test
    /// when git reads it.
    fn git_refuses(scratch: &Scratch, work: &Path) -> String {
        let output = git_manifest_in(&scratch.env, work);
        assert_ne!(
            output.status.code(),
            Some(0),
            "git cat-file blob {WORKSPACE_MANIFEST} printed {:?}",
            String::from_utf8_lossy(&output.stdout)
        );
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    /// Asserts a fresh `Repo::discover` of `work` resolves `Configured` with
    /// the personal paths the manifest `only <only>` gives.
    fn assert_lists(work: &Path, only: &str) -> Model {
        let model = configured(work);
        assert_eq!(
            personal_list(&model),
            vec![
                ".wsx.conf".to_owned(),
                ".worktrees".to_owned(),
                only.to_owned()
            ],
            "personal paths"
        );
        model
    }

    /// `<work>/.git/refs/replace`, where git keeps loose replace refs.
    fn replace_dir(work: &Path) -> PathBuf {
        work.join(".git/refs/replace")
    }

    /// `<work>/.git/worktrees/linked/refs/replace`, the `refs/replace` of
    /// the private git dir of `linked_worktree`'s worktree, which git never
    /// reads and gix reads when the repository is opened from that worktree.
    fn private_replace_dir(work: &Path) -> PathBuf {
        work.join(".git/worktrees/linked/refs/replace")
    }

    /// Writes the loose replace ref `<a.blob>` holding `<b.blob>` into
    /// `private_replace_dir(work)` and returns its path.
    fn write_private_replace_ref(work: &Path, ids: &Sides) -> PathBuf {
        let dir = private_replace_dir(work);
        std::fs::create_dir_all(&dir)
            .unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
        let entry = dir.join(&ids.a.blob);
        std::fs::write(&entry, format!("{}\n", ids.b.blob))
            .unwrap_or_else(|err| panic!("write {}: {err}", entry.display()));
        entry
    }

    /// Removes the file `entry`.
    fn remove_file(entry: &Path) {
        std::fs::remove_file(entry)
            .unwrap_or_else(|err| panic!("remove {}: {err}", entry.display()));
    }

    /// `<work>/.git/packed-refs`.
    fn packed_refs(work: &Path) -> PathBuf {
        work.join(".git/packed-refs")
    }

    /// The `path` and `packed` of `err`, which must be `Error::Git` wrapping
    /// `git::Error::ReplaceRefsPresent`.
    fn replace_refs_present(err: &Error) -> (PathBuf, bool) {
        match err {
            Error::Git(git::Error::ReplaceRefsPresent { path, packed }) => (path.clone(), *packed),
            other => panic!("expected Err(Git(ReplaceRefsPresent)), got {other:?}"),
        }
    }

    /// `refs/replace/<hex>`.
    fn replace_ref(hex: &str) -> String {
        format!("refs/replace/{hex}")
    }

    /// Asserts `rendered` blames the replace refs and names the ways out,
    /// and does not say `.wsx.conf` cannot be read.
    fn assert_blames_the_replace_refs(rendered: &str) {
        for part in [
            "refusing the replace refs: ",
            "git replace -d <object>",
            "git filter-repo",
        ] {
            assert!(
                rendered.contains(part),
                "{rendered:?} does not hold {part:?}"
            );
        }
        assert!(
            !rendered.contains("cannot be read"),
            "{rendered:?} says the manifest cannot be read"
        );
    }

    /// Asserts `resolve` refuses `work` for what `replace_dir` holds,
    /// blaming the replace refs, and returns the rendered refusal.
    fn assert_refused_as_loose(work: &Path) -> String {
        let err = refusal(work);
        assert_eq!(
            replace_refs_present(&err),
            (replace_dir(work), false),
            "the store the refusal names"
        );
        let rendered = err.to_string();
        assert_blames_the_replace_refs(&rendered);
        rendered
    }

    /// Asserts `resolve` refuses `work` for what `packed_refs` holds,
    /// blaming the replace refs.
    fn assert_refused_as_packed(work: &Path) {
        let err = refusal(work);
        assert_eq!(
            replace_refs_present(&err),
            (packed_refs(work), true),
            "the store the refusal names"
        );
        assert_blames_the_replace_refs(&err.to_string());
    }

    /// Asserts `replace_dir(work)` is a directory with no entry.
    fn assert_replace_dir_empty(work: &Path) {
        let dir = replace_dir(work);
        assert!(dir.is_dir(), "{} is not a directory", dir.display());
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .unwrap_or_else(|err| panic!("read {}: {err}", dir.display()))
            .collect();
        assert!(entries.is_empty(), "{} holds {entries:?}", dir.display());
    }

    /// The `name` and `value` of `err`, which must be `Error::Git` wrapping
    /// `git::Error::ReplaceBaseSet`.
    fn replace_base_set(err: &Error) -> (&'static str, String) {
        match err {
            Error::Git(git::Error::ReplaceBaseSet { name, value }) => {
                (*name, String::from_utf8_lossy(value).into_owned())
            }
            other => panic!("expected Err(Git(ReplaceBaseSet)), got {other:?}"),
        }
    }

    /// Asserts `resolve` refuses `work` for the replace base setting `name`
    /// set to `refs/other/`, naming the command that shows where the key is
    /// set, and not saying `.wsx.conf` cannot be read.
    fn assert_refused_as_base(work: &Path, name: &str) {
        let err = refusal(work);
        assert_eq!(
            replace_base_set(&err),
            (name, OTHER_BASE.to_owned()),
            "the setting the refusal names"
        );
        let rendered = err.to_string();
        for part in [
            format!("refusing {name}={OTHER_BASE}: "),
            "git config --show-origin --get-all gitoxide.objects.replaceRefBase".to_owned(),
        ] {
            assert!(
                rendered.contains(&part),
                "{rendered:?} does not hold {part:?}"
            );
        }
        assert!(
            !rendered.contains("cannot be read"),
            "{rendered:?} says the manifest cannot be read"
        );
    }

    /// The `path` of `err`, which must be `Error::Git` wrapping
    /// `git::Error::ReplaceRefsUnreadable`.
    fn unreadable_replace_refs(err: &Error) -> PathBuf {
        match err {
            Error::Git(git::Error::ReplaceRefsUnreadable { path, .. }) => path.clone(),
            other => panic!("expected Err(Git(ReplaceRefsUnreadable)), got {other:?}"),
        }
    }

    /// The variable that turns replace refs off for git.
    const NO_REPLACE_VAR: &str = "GIT_NO_REPLACE_OBJECTS";

    /// One replacement of the manifest blob, which git applies, is refused.
    #[test]
    fn single_replacement_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-blob").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    #[test]
    fn single_tree_replacement_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-tree").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.tree, &ids.b.tree]);
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    #[test]
    fn single_commit_replacement_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-commit").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.commit, &ids.b.commit]);
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    /// A chain on the manifest blob, which git follows to its end and gix
    /// for one hop, is refused.
    #[test]
    fn replacement_chain_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-chain").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        run(&scratch, &work, &["replace", &ids.b.blob, &ids.c.blob]);
        assert_eq!(git_prints(&scratch, &work), "only c\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    #[test]
    fn replacement_chain_on_the_tip_tree_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-tree-chain").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.tree, &ids.b.tree]);
        run(&scratch, &work, &["replace", &ids.b.tree, &ids.c.tree]);
        assert_eq!(git_prints(&scratch, &work), "only c\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    #[test]
    fn replacement_chain_on_the_tip_commit_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-commit-chain").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.commit, &ids.b.commit]);
        run(&scratch, &work, &["replace", &ids.b.commit, &ids.c.commit]);
        assert_eq!(git_prints(&scratch, &work), "only c\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    #[test]
    fn replacement_cycle_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-cycle").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        run(
            &scratch,
            &work,
            &["update-ref", &replace_ref(&ids.b.blob), &ids.a.blob],
        );
        let stderr = git_refuses(&scratch, &work);
        assert!(
            stderr.contains("replace depth too high"),
            "git's refusal {stderr:?}"
        );

        assert_refused_as_loose(&work);
    }

    #[test]
    fn symbolic_replacement_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-symbolic").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["update-ref", "refs/tags/x", &ids.b.blob]);
        let name = replace_ref(&ids.a.blob);
        run(&scratch, &work, &["symbolic-ref", &name, "refs/tags/x"]);
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    #[test]
    fn replacement_chain_through_an_uppercase_name_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-upper").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let upper = ids.b.blob.to_ascii_uppercase();
        assert_ne!(upper, ids.b.blob, "the id of b has no hex letter");
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        run(
            &scratch,
            &work,
            &["update-ref", &replace_ref(&upper), &ids.c.blob],
        );
        assert_eq!(git_prints(&scratch, &work), "only c\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    #[test]
    fn packed_replacement_chain_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-packed").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        run(&scratch, &work, &["replace", &ids.b.blob, &ids.c.blob]);
        run(&scratch, &work, &["pack-refs", "--all"]);
        assert_replace_dir_empty(&work);
        assert_eq!(git_prints(&scratch, &work), "only c\n", "git's manifest");

        assert_refused_as_packed(&work);
    }

    /// D-22: a chain among objects the manifest read never touches stops
    /// the model too, while git still reads `.wsx.conf`, and the error
    /// blames the replace refs, not the manifest.
    #[test]
    fn replacement_chain_on_an_unrelated_object_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-unrelated").expect("create scratch");
        let work = chain_repo(&scratch);
        let x = side_manifest(&scratch, &work, "side-x", b"only x\n");
        let y = side_manifest(&scratch, &work, "side-y", b"only y\n");
        let z = side_manifest(&scratch, &work, "side-z", b"only z\n");
        let [x, y, z] = [x, y, z].map(|id| rev_id(&scratch, &work, &format!("{id}:.wsx.conf")));
        run(&scratch, &work, &["replace", &x, &y]);
        run(&scratch, &work, &["replace", &y, &z]);
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest"
        );

        let rendered = assert_refused_as_loose(&work);
        assert!(
            !rendered.contains(".wsx.conf"),
            "{rendered:?} names .wsx.conf"
        );
    }

    /// The control for the replacement arm in `build`: a manifest that
    /// really cannot be read, with no replace ref, still says so.
    #[test]
    fn missing_blob_still_renders_cannot_be_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-control").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_manifest_object(&scratch, &work);
        assert_eq!(
            run(&scratch, &work, &["for-each-ref", "refs/replace/"]),
            b"",
            "git for-each-ref refs/replace/"
        );

        let err = refusal(&work);
        let rendered = err.to_string();
        assert_eq!(
            unreadable_branch(&err),
            "workspace/dev",
            "resolve's refusal"
        );
        assert!(
            rendered.contains(".wsx.conf at the tip of") && rendered.contains("cannot be read"),
            "{rendered:?} does not say the manifest cannot be read"
        );
    }

    /// The variable `GIT_REPLACE_REF_BASE` and the base a test sets it to.
    const REPLACE_BASE_VAR: &str = "GIT_REPLACE_REF_BASE";
    const OTHER_BASE: &str = "refs/other/";

    /// With `GIT_REPLACE_REF_BASE` set to another base, under which git
    /// reads a chain, the model is refused for the variable itself; without
    /// it neither reader applies those refs and the model resolves.
    #[test]
    fn replace_base_variable_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-env-base").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let other = |hex: &str| format!("{OTHER_BASE}{hex}");
        run(
            &scratch,
            &work,
            &["update-ref", &other(&ids.a.blob), &ids.b.blob],
        );
        run(
            &scratch,
            &work,
            &["update-ref", &other(&ids.b.blob), &ids.c.blob],
        );
        let mut env = scratch.env.clone();
        env.push((REPLACE_BASE_VAR.into(), OTHER_BASE.into()));
        let under_env = git_manifest_in(&env, &work);
        assert_eq!(
            String::from_utf8_lossy(&under_env.stdout),
            "only c\n",
            "git's manifest under {REPLACE_BASE_VAR}={OTHER_BASE}: {}",
            String::from_utf8_lossy(&under_env.stderr).trim_end()
        );
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest without {REPLACE_BASE_VAR}"
        );

        let state = child_state_with(&scratch, &work, &[(REPLACE_BASE_VAR, OTHER_BASE)]);
        let refused = format!("failed: refusing {REPLACE_BASE_VAR}={OTHER_BASE}: ");
        assert!(
            state.starts_with(&refused),
            "the child under {REPLACE_BASE_VAR}={OTHER_BASE} answered {state:?}, not {refused:?}"
        );
        assert_eq!(
            child_state(&scratch, &work),
            "configured",
            "the child without {REPLACE_BASE_VAR}"
        );
    }

    /// `GIT_REPLACE_REF_BASE` set to git's default, `refs/replace/`, names
    /// the base wsx already reads, so it stops nothing.
    #[test]
    fn replace_base_variable_set_to_the_default_resolves() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-env-default").expect("create scratch");
        let work = chain_repo(&scratch);
        let default_base = "refs/replace/";
        assert_eq!(
            child_state_with(&scratch, &work, &[(REPLACE_BASE_VAR, default_base)]),
            "configured",
            "the child under {REPLACE_BASE_VAR}={default_base}"
        );
    }

    /// A `GIT_REPLACE_REF_BASE` gix cannot open a repository with, an
    /// absolute path, is refused as a replace base, not reported as no
    /// repository, while git reads the original manifest.
    #[test]
    fn replace_base_variable_gix_cannot_open_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-env-absolute").expect("create scratch");
        let work = chain_repo(&scratch);
        let base = format!("{}/replace/", scratch.root.display());
        let mut env = scratch.env.clone();
        env.push((REPLACE_BASE_VAR.into(), base.clone().into()));
        let under_env = git_manifest_in(&env, &work);
        assert_eq!(
            (
                under_env.status.code(),
                String::from_utf8_lossy(&under_env.stdout).into_owned()
            ),
            (Some(0), "only .planning\n".to_owned()),
            "git's manifest under {REPLACE_BASE_VAR}={base}: {}",
            String::from_utf8_lossy(&under_env.stderr).trim_end()
        );

        let state = child_state_with(&scratch, &work, &[(REPLACE_BASE_VAR, &base)]);
        let refused = format!("failed: refusing {REPLACE_BASE_VAR}={base}: ");
        assert!(
            state.starts_with(&refused),
            "the child under {REPLACE_BASE_VAR}={base} answered {state:?}, not {refused:?}"
        );
    }

    /// `GIT_CONFIG` names the one file `git config` reads: git prints only
    /// `command` records from it and none from the repository's
    /// `.git/config`, while every other git command still reads the
    /// repository's config. wsx's config read drops the variable (04-17, the
    /// operator), so a configured repository stays configured under it.
    /// Control: with `wsx.sourceBranch` unset the same child is not
    /// configured, so the alternative file's own `wsx.sourceBranch` is not
    /// what configured it.
    #[test]
    fn git_config_variable_does_not_unconfigure_a_repo() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-git-config-env").expect("create scratch");
        let work = chain_repo(&scratch);
        let alt = scratch.root.join("alt.conf");
        ok(write(&alt, b"[wsx]\n\tsourceBranch = other\n"));
        let alt_text = alt.to_str().expect("the scratch path is UTF-8");
        let mut env = scratch.env.clone();
        env.push(("GIT_CONFIG".into(), alt.clone().into()));
        let read = testing::command("git", &work, &env)
            .args([
                "config",
                "-z",
                "--show-scope",
                "--show-origin",
                "--get-regexp",
                r"^(wsx|remote)\.",
            ])
            .output()
            .unwrap_or_else(|err| panic!("run git config under GIT_CONFIG: {err}"));
        let printed = String::from_utf8_lossy(&read.stdout);
        let scopes: Vec<String> = read
            .stdout
            .split(|byte| *byte == 0)
            .filter(|field| !field.is_empty())
            .step_by(3)
            .map(|scope| String::from_utf8_lossy(scope).into_owned())
            .collect();
        assert!(
            read.status.success() && !scopes.is_empty() && scopes.iter().all(|s| s == "command"),
            "git config under GIT_CONFIG={alt_text} printed scopes {scopes:?}, exit {:?}",
            read.status.code()
        );
        assert!(
            !printed.contains(".git/config"),
            "git config under GIT_CONFIG={alt_text} read the repository's config: {printed:?}"
        );

        assert_eq!(
            child_state_with(&scratch, &work, &[("GIT_CONFIG", alt_text)]),
            "configured",
            "the child under GIT_CONFIG={alt_text}"
        );
        run(
            &scratch,
            &work,
            &["config", "--local", "--unset", "wsx.sourceBranch"],
        );
        assert_eq!(
            child_state_with(&scratch, &work, &[("GIT_CONFIG", alt_text)]),
            "not-configured",
            "the child under GIT_CONFIG={alt_text} once wsx.sourceBranch is unset"
        );
    }

    /// D-16: a replace ref in a repository with no `wsx.sourceBranch` stays
    /// in `inferred`, and `require` reads it as run `wsx init`.
    #[test]
    fn replace_ref_leaves_a_not_configured_repo_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-unconfigured").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        let answer = resolved(&work).expect("resolve a repository with no wsx.sourceBranch");
        let RepoModel::NotConfigured { inferred } = answer else {
            panic!("resolve: expected RepoModel::NotConfigured, got {answer:?}");
        };
        let inferred_err = match &inferred {
            Err(err) => err,
            Ok(model) => panic!("inferred: expected an error, got {model:?}"),
        };
        assert_eq!(
            replace_refs_present(inferred_err),
            (replace_dir(&work), false),
            "the inferred refusal"
        );

        let required = RepoModel::NotConfigured { inferred }.require();
        let err = match required {
            Err(err @ Error::NotConfigured { .. }) => err,
            other => panic!("require: expected Err(NotConfigured), got {other:?}"),
        };
        let rendered = err.to_string();
        assert_blames_the_replace_refs(&rendered);
        assert!(
            rendered.ends_with("Run wsx init."),
            "{rendered:?} does not say run wsx init"
        );
    }

    #[test]
    fn replace_refs_differing_only_in_case_fail_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-case").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let lower = replace_ref(&ids.a.blob);
        let upper = replace_ref(&ids.a.blob.to_ascii_uppercase());
        assert_ne!(upper, lower, "the id of a has no hex letter");
        run(&scratch, &work, &["update-ref", &lower, &ids.b.blob]);
        run(&scratch, &work, &["update-ref", &upper, &ids.c.blob]);
        let stderr = git_refuses(&scratch, &work);
        assert!(
            stderr.contains("duplicate replace ref"),
            "git's refusal {stderr:?}"
        );

        assert_refused_as_loose(&work);
    }

    /// The replace-base key only gix reads.
    const REPLACE_BASE_KEY: &str = "gitoxide.objects.replaceRefBase";

    /// `gitoxide.objects.replaceRefBase` set to `refs/other/` in `work`'s own
    /// config, with no `GIT_REPLACE_REF_BASE`.
    fn set_replace_base_key(scratch: &Scratch, work: &Path) {
        set_config(scratch, work, REPLACE_BASE_KEY, OTHER_BASE);
    }

    #[test]
    fn replace_base_key_git_ignores_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-base-key").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        set_replace_base_key(&scratch, &work);
        let other = format!("{OTHER_BASE}{}", ids.a.blob);
        run(&scratch, &work, &["update-ref", &other, &ids.c.blob]);
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest, which ignores {REPLACE_BASE_KEY}"
        );

        assert_refused_as_base(&work, REPLACE_BASE_KEY);

        run(
            &scratch,
            &work,
            &["config", "--local", "--unset", REPLACE_BASE_KEY],
        );
        assert_lists(&work, ".planning");
    }

    /// The key alone is refused: another base is refused before any ref is
    /// looked at, so no ref under either base is needed.
    #[test]
    fn replace_base_key_alone_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-base-alone").expect("create scratch");
        let work = chain_repo(&scratch);
        set_replace_base_key(&scratch, &work);
        assert_eq!(
            run(
                &scratch,
                &work,
                &["for-each-ref", OTHER_BASE, "refs/replace/"]
            ),
            b"",
            "git for-each-ref {OTHER_BASE} refs/replace/"
        );
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest"
        );

        assert_refused_as_base(&work, REPLACE_BASE_KEY);
    }

    /// A replace ref below a subdirectory of `refs/replace/`, which git
    /// applies, is refused.
    #[test]
    fn nested_replacement_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-nested").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let nested = format!("refs/replace/team/{}", ids.a.blob);
        run(&scratch, &work, &["update-ref", &nested, &ids.b.blob]);
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    /// The nested replace ref, packed: `refs/replace/` is left empty and
    /// `packed-refs` names it.
    #[test]
    fn packed_nested_replacement_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-nested-packed").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let nested = format!("refs/replace/team/{}", ids.a.blob);
        run(&scratch, &work, &["update-ref", &nested, &ids.b.blob]);
        run(&scratch, &work, &["pack-refs", "--all"]);
        let team = replace_dir(&work).join("team");
        assert!(
            !team.exists(),
            "{} is left after git pack-refs --all",
            team.display()
        );
        assert_replace_dir_empty(&work);
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        assert_refused_as_packed(&work);
    }

    /// A replace ref that is a symlink to a file holding the replacement's
    /// id, which git follows, is refused.
    #[test]
    fn symlinked_replace_ref_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-symlink").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let target = scratch.root.join("replace-target");
        ok(write(&target, format!("{}\n", ids.b.blob).as_bytes()));
        let dir = replace_dir(&work);
        std::fs::create_dir_all(&dir)
            .unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
        let link = dir.join(&ids.a.blob);
        std::os::unix::fs::symlink(&target, &link)
            .unwrap_or_else(|err| panic!("symlink {}: {err}", link.display()));
        assert_eq!(git_prints(&scratch, &work), "only b\n", "git's manifest");

        assert_refused_as_loose(&work);
    }

    /// The bytes of `work`'s `packed-refs`.
    fn packed_bytes(work: &Path) -> Vec<u8> {
        let path = packed_refs(work);
        std::fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
    }

    /// A replace record ending in CR LF in `packed-refs`, which makes git
    /// fail, is refused.
    #[test]
    fn crlf_packed_replace_record_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-crlf").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let mut bytes = packed_bytes(&work);
        let first = bytes
            .split(|byte| *byte == b'\n')
            .next()
            .unwrap_or_default();
        assert!(
            first.ends_with(b"sorted "),
            "packed-refs' first line is {:?}",
            String::from_utf8_lossy(first)
        );
        bytes.extend_from_slice(
            format!("{} refs/replace/{}\r\n", ids.b.blob, ids.a.blob).as_bytes(),
        );
        ok(write(&packed_refs(&work), &bytes));
        let stderr = git_refuses(&scratch, &work);
        assert!(stderr.contains("bad file"), "git's refusal {stderr:?}");

        assert_refused_as_packed(&work);
    }

    /// A replace record out of the order `packed-refs` claims, which git's
    /// lookup misses, is refused.
    #[test]
    fn unsorted_packed_replace_record_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-unsorted").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let text = String::from_utf8(packed_bytes(&work)).expect("packed-refs is UTF-8");
        let (first, rest) = text
            .split_once('\n')
            .unwrap_or_else(|| panic!("packed-refs holds no newline: {text:?}"));
        assert!(
            first.contains("sorted"),
            "packed-refs' first line is {first:?}"
        );
        assert!(
            rest.lines()
                .next()
                .is_some_and(|line| line.contains(" refs/remotes/")),
            "packed-refs' second line is not a remote-tracking ref: {rest:?}"
        );
        let record = format!("{} refs/replace/{}\n", ids.b.blob, ids.a.blob);
        ok(write(
            &packed_refs(&work),
            format!("{first}\n{record}{rest}").as_bytes(),
        ));
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest"
        );

        assert_refused_as_packed(&work);
    }

    /// A replace ref is refused where `GIT_NO_REPLACE_OBJECTS` turns replace
    /// refs off for git, and the message says so.
    #[test]
    fn replace_ref_with_replace_objects_off_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-off").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        let mut env = scratch.env.clone();
        env.push((NO_REPLACE_VAR.into(), "1".into()));
        let off = git_manifest_in(&env, &work);
        assert_eq!(
            (
                off.status.code(),
                String::from_utf8_lossy(&off.stdout).into_owned()
            ),
            (Some(0), "only .planning\n".to_owned()),
            "git's manifest under {NO_REPLACE_VAR}=1: {}",
            String::from_utf8_lossy(&off.stderr).trim_end()
        );

        let state = child_state_with(&scratch, &work, &[(NO_REPLACE_VAR, "1")]);
        let refused = format!(
            "failed: refusing the replace refs: {} is not empty",
            replace_dir(&work).display()
        );
        assert!(
            state.starts_with(&refused) && state.contains("whether or not git would apply it"),
            "the child under {NO_REPLACE_VAR}=1 answered {state:?}, not {refused:?}"
        );
    }

    /// A `refs/replace` that cannot be listed, a fifo, is refused as
    /// unreadable replace refs, never blamed on `.wsx.conf`.
    #[test]
    fn unreadable_replace_dir_blames_the_replace_refs() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-fifo").expect("create scratch");
        let work = chain_repo(&scratch);
        let dir = replace_dir(&work);
        assert!(
            std::fs::symlink_metadata(&dir).is_err(),
            "the clone made {}",
            dir.display()
        );
        let status = std::process::Command::new("mkfifo")
            .arg(&dir)
            .status()
            .unwrap_or_else(|err| panic!("run mkfifo: {err}"));
        assert!(status.success(), "mkfifo {} exited {status}", dir.display());
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest"
        );

        let err = refusal(&work);
        assert_eq!(
            unreadable_replace_refs(&err),
            dir,
            "the store the refusal names"
        );
        let rendered = err.to_string();
        let start = format!(
            "refusing the replace refs: wsx failed to read {}",
            dir.display()
        );
        assert!(
            rendered.starts_with(&start),
            "{rendered:?} does not start with {start:?}"
        );
        assert!(
            !rendered.contains("cannot be read"),
            "{rendered:?} says the manifest cannot be read"
        );
    }

    /// A replacement of the workspace tip commit by a blob, which gix meets
    /// when it peels the tip, is refused before the tip is read.
    #[test]
    fn replaced_workspace_commit_is_refused_before_it_is_peeled() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-tip-kind").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(
            &scratch,
            &work,
            &["update-ref", &replace_ref(&ids.a.commit), &ids.b.blob],
        );
        let stderr = git_refuses(&scratch, &work);
        assert!(
            stderr.contains("does not exist in"),
            "git's refusal {stderr:?}"
        );

        assert_refused_as_loose(&work);
    }

    /// The empty `refs/replace/` git leaves after `git replace -d` stops
    /// nothing.
    #[test]
    fn replace_dir_left_empty_resolves() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-emptied").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        run(&scratch, &work, &["replace", "-d", &ids.a.blob]);
        assert_replace_dir_empty(&work);
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest"
        );

        assert_lists(&work, ".planning");
    }

    /// CR-01, D-32: read from a linked worktree, an entry in that
    /// worktree's own `refs/replace`, which git ignores and gix applies, is
    /// refused before any object is read.
    #[test]
    fn private_replace_ref_in_a_linked_worktree_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-private").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let linked = linked_worktree(&scratch, &work);
        let entry = write_private_replace_ref(&work, &ids);
        assert_eq!(
            git_prints(&scratch, &linked),
            "only .planning\n",
            "git's manifest"
        );

        let err = refusal(&linked);
        assert_eq!(
            replace_refs_present(&err),
            (private_replace_dir(&work), false),
            "the store the refusal names"
        );
        assert_blames_the_replace_refs(&err.to_string());

        remove_file(&entry);
        assert_lists(&linked, ".planning");
        write_private_replace_ref(&work, &ids);
        assert_lists(&work, ".planning");
    }

    /// A replace ref in the common dir, read from a linked worktree, is
    /// refused naming the common dir's store.
    #[test]
    fn common_replace_ref_from_a_linked_worktree_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-common-linked").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let linked = linked_worktree(&scratch, &work);
        run(&scratch, &work, &["replace", &ids.a.blob, &ids.b.blob]);
        assert_eq!(git_prints(&scratch, &linked), "only b\n", "git's manifest");

        assert_eq!(
            replace_refs_present(&refusal(&linked)),
            (replace_dir(&work), false),
            "the store the refusal names"
        );

        run(&scratch, &work, &["replace", "-d", &ids.a.blob]);
        assert_eq!(
            git_prints(&scratch, &linked),
            "only .planning\n",
            "git's manifest"
        );
        assert_lists(&linked, ".planning");
    }

    /// A fifo where a linked worktree keeps its own `refs/replace` is
    /// unreadable replace refs, never blamed on `.wsx.conf`.
    #[test]
    fn unreadable_private_replace_dir_blames_the_replace_refs() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-private-fifo").expect("create scratch");
        let work = chain_repo(&scratch);
        let linked = linked_worktree(&scratch, &work);
        let dir = private_replace_dir(&work);
        let parent = dir.parent().expect("refs/replace has a parent");
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|err| panic!("create {}: {err}", parent.display()));
        let status = std::process::Command::new("mkfifo")
            .arg(&dir)
            .status()
            .unwrap_or_else(|err| panic!("run mkfifo: {err}"));
        assert!(status.success(), "mkfifo {} exited {status}", dir.display());
        assert_eq!(
            git_prints(&scratch, &linked),
            "only .planning\n",
            "git's manifest"
        );

        let err = refusal(&linked);
        assert_eq!(
            unreadable_replace_refs(&err),
            dir,
            "the store the refusal names"
        );
        let rendered = err.to_string();
        assert!(
            rendered.starts_with("refusing the replace refs: wsx failed to read"),
            "{rendered:?} does not blame the replace refs"
        );
        assert!(
            !rendered.contains("cannot be read"),
            "{rendered:?} says the manifest cannot be read"
        );

        remove_file(&dir);
        std::fs::create_dir(&dir).unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
        assert_eq!(
            git_prints(&scratch, &linked),
            "only .planning\n",
            "git's manifest"
        );
        assert_lists(&linked, ".planning");
    }

    /// With no `wsx.sourceBranch`, a linked worktree's own replace ref keeps
    /// the repository not configured: the refusal stays in `inferred`, and
    /// `require` reads it as run `wsx init` (D-16).
    #[test]
    fn private_replace_ref_leaves_a_not_configured_repo_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-private-unconfigured").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let ids = sides(&scratch, &work);
        let linked = linked_worktree(&scratch, &work);
        let entry = write_private_replace_ref(&work, &ids);
        assert_eq!(
            git_prints(&scratch, &linked),
            "only .planning\n",
            "git's manifest"
        );

        let answer = resolved(&linked).expect("resolve a repository with no wsx.sourceBranch");
        let RepoModel::NotConfigured { inferred } = answer else {
            panic!("resolve: expected RepoModel::NotConfigured, got {answer:?}");
        };
        let inferred_err = match &inferred {
            Err(err) => err,
            Ok(model) => panic!("inferred: expected an error, got {model:?}"),
        };
        assert_eq!(
            replace_refs_present(inferred_err),
            (private_replace_dir(&work), false),
            "the inferred refusal"
        );
        let err = match required(&linked) {
            Err(err @ Error::NotConfigured { .. }) => err,
            other => panic!("require: expected Err(NotConfigured), got {other:?}"),
        };
        let rendered = err.to_string();
        assert_blames_the_replace_refs(&rendered);
        assert!(
            rendered.ends_with("Run wsx init."),
            "{rendered:?} does not say run wsx init"
        );

        remove_file(&entry);
        assert_eq!(
            personal_list(&inferred_model(&linked)),
            vec![
                ".wsx.conf".to_owned(),
                ".worktrees".to_owned(),
                ".planning".to_owned()
            ],
            "personal paths"
        );
    }

    /// A `packed-refs` holding only branches and remote-tracking refs stops
    /// nothing.
    #[test]
    fn packed_refs_without_a_replace_ref_resolve() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-replace-packed-none").expect("create scratch");
        let work = chain_repo(&scratch);
        run(&scratch, &work, &["pack-refs", "--all"]);
        let text = String::from_utf8_lossy(&packed_bytes(&work)).into_owned();
        for part in ["refs/remotes/origin/", "refs/heads/workspace/dev"] {
            assert!(
                text.contains(part),
                "packed-refs does not hold {part}: {text:?}"
            );
        }
        assert!(
            !text.contains("refs/replace/"),
            "packed-refs holds refs/replace/: {text:?}"
        );
        assert_eq!(
            git_prints(&scratch, &work),
            "only .planning\n",
            "git's manifest"
        );

        assert_lists(&work, ".planning");
    }

    /// The `branch` of `err`, which must be `Error::WorkspaceBranchMissing`.
    fn missing_branch(err: &Error) -> String {
        match err {
            Error::WorkspaceBranchMissing { branch } => {
                String::from_utf8_lossy(branch).into_owned()
            }
            other => panic!("expected Err(WorkspaceBranchMissing), got {other:?}"),
        }
    }

    /// Replaces the file at `link` with a symlink whose target text is
    /// `target`.
    fn relink(link: &Path, target: &str) {
        std::fs::remove_file(link).unwrap_or_else(|err| panic!("remove {}: {err}", link.display()));
        std::os::unix::fs::symlink(target, link)
            .unwrap_or_else(|err| panic!("symlink {} -> {target}: {err}", link.display()));
    }

    /// What `git for-each-ref --format=<format> <full>` prints in `work`,
    /// its trailing newline removed.
    fn listed_field(scratch: &Scratch, work: &Path, format: &str, full: &str) -> String {
        let format = format!("--format={format}");
        let stdout = run(scratch, work, &["for-each-ref", format.as_str(), full]);
        String::from_utf8_lossy(&stdout).trim_end().to_owned()
    }

    /// Whether `git rev-parse --verify -q <rev>` fails in `work`.
    fn git_cannot_verify(scratch: &Scratch, work: &Path, rev: &str) -> bool {
        exit_code(scratch, work, &["rev-parse", "--verify", "-q", rev]) != Some(0)
    }

    /// WR-01, D-27 S2: a branch only in a linked worktree's private ref store,
    /// which git does not list, is no candidate. Control: a branch in the
    /// shared store is listed by git and by the model.
    #[test]
    fn private_branch_in_a_linked_worktree_is_not_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-private-candidate").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let linked = linked_worktree(&scratch, &work);
        let main = tip(&scratch, &work, "refs/heads/main");
        ok(write(
            &work.join(".git/worktrees/linked/refs/heads/workspace/ghost"),
            format!("{main}\n").as_bytes(),
        ));
        assert_eq!(
            texts(&for_each_ref(&scratch, &linked, "refs/heads/workspace/*")),
            ["refs/heads/workspace/dev"],
            "git for-each-ref from the linked worktree"
        );
        assert_eq!(
            String::from_utf8_lossy(&inferred_model(&linked).workspace_branch),
            "workspace/dev"
        );

        run(&scratch, &work, &["branch", "workspace/shared"]);
        assert_eq!(
            texts(&for_each_ref(&scratch, &linked, "refs/heads/workspace/*")),
            ["refs/heads/workspace/dev", "refs/heads/workspace/shared"],
            "git for-each-ref from the linked worktree, with a shared branch"
        );
        assert_eq!(
            candidates_of(&linked),
            ["workspace/dev", "workspace/shared"]
        );
    }

    /// D-27 S3: `wsx.sourceBranch`'s loose ref a symlink to `../side-b`,
    /// a path git reads through: git and the model both take side-b's tip.
    /// Control: retargeted to `../side-c`, both move to side-c.
    #[test]
    fn relative_symlinked_source_branch_resolves_as_git_does() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-relative-symlink").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let link = work.join(".git/refs/heads/workspace/dev");
        for (target, side, only) in [("../side-b", &ids.b, "b"), ("../side-c", &ids.c, "c")] {
            relink(&link, target);
            assert_eq!(
                rev_id(&scratch, &work, WORKSPACE),
                side.commit,
                "git rev-parse --verify {WORKSPACE} through {target}"
            );
            assert_eq!(
                listed_field(&scratch, &work, "%(objectname)", WORKSPACE),
                side.commit,
                "git for-each-ref %(objectname) {WORKSPACE} through {target}"
            );
            let model = assert_lists(&work, only);
            assert_eq!(
                model.workspace_tip.to_string(),
                side.commit,
                "workspace tip"
            );
        }
    }

    /// D-29, D-27 S3: `wsx.sourceBranch`'s loose ref a symlink whose target
    /// text is `refs/heads/side-b`, which git resolves by name and does not
    /// list: the model, which only lists, reads it as missing. Control: the
    /// same target as a symbolic ref is listed and read.
    #[test]
    fn git_style_symlinked_source_branch_reads_as_missing() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-git-style-symlink").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let link = work.join(".git/refs/heads/workspace/dev");
        relink(&link, "refs/heads/side-b");
        assert_eq!(
            rev_id(&scratch, &work, WORKSPACE),
            ids.b.commit,
            "git rev-parse --verify {WORKSPACE} through the symlink"
        );
        assert!(
            for_each_ref(&scratch, &work, WORKSPACE).is_empty(),
            "git for-each-ref {WORKSPACE} listed the symlink"
        );
        assert_eq!(missing_branch(&refusal(&work)), "workspace/dev");

        std::fs::remove_file(&link)
            .unwrap_or_else(|err| panic!("remove {}: {err}", link.display()));
        run(
            &scratch,
            &work,
            &["symbolic-ref", WORKSPACE, "refs/heads/side-b"],
        );
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, WORKSPACE)),
            [WORKSPACE],
            "git for-each-ref {WORKSPACE} as a symbolic ref"
        );
        assert_lists(&work, "b");
    }

    /// D-29, D-09: a loose `<remote>/HEAD` that is a symlink to the remote's
    /// `main`, which git resolves by name and does not list, names no
    /// default, so with no other rung there is no integration branch.
    /// Control: `git remote set-head` writes a symbolic ref the model reads.
    #[test]
    fn symlinked_remote_head_gives_no_integration_branch() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-symlinked-head").expect("create scratch");
        let work = chain_repo(&scratch);
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP, ORIGIN_NEXT]);
        let head = work.join(".git").join(ORIGIN_HEAD);
        relink(&head, ORIGIN_MAIN);
        assert_eq!(
            rev_id(&scratch, &work, ORIGIN_HEAD),
            tip(&scratch, &work, ORIGIN_MAIN),
            "git rev-parse --verify {ORIGIN_HEAD} through the symlink"
        );
        assert!(
            for_each_ref(&scratch, &work, ORIGIN_HEAD).is_empty(),
            "git for-each-ref {ORIGIN_HEAD} listed the symlink"
        );
        assert_eq!(
            no_integration(&refusal(&work)),
            (
                Some(b"origin".as_slice()),
                vec![
                    ORIGIN_DEVELOP.to_owned(),
                    ORIGIN_NEXT.to_owned(),
                    ORIGIN_HEAD.to_owned()
                ]
            )
        );

        std::fs::remove_file(&head)
            .unwrap_or_else(|err| panic!("remove {}: {err}", head.display()));
        run(&scratch, &work, &["remote", "set-head", "origin", "main"]);
        assert_eq!(
            String::from_utf8_lossy(&integration_of(&work).branch),
            "main"
        );
    }

    /// D-27 S4: `wsx.sourceBranch`'s ref symbolic to a `main-worktree/`
    /// alias, a name git refuses as a ref, reads as missing from a linked
    /// worktree. Control: a plain symbolic ref to the same branch resolves.
    #[test]
    fn main_worktree_alias_source_branch_reads_as_missing() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-main-worktree-alias").expect("create scratch");
        let work = chain_repo(&scratch);
        let ids = sides(&scratch, &work);
        let linked = linked_worktree(&scratch, &work);
        ok(write(
            &work.join(".git").join(WORKSPACE),
            b"ref: main-worktree/refs/heads/side-b\n",
        ));
        let peeled = format!("{WORKSPACE}^{{commit}}");
        assert!(
            git_cannot_verify(&scratch, &linked, &peeled),
            "git rev-parse --verify {peeled} resolved the alias from the linked worktree"
        );
        assert!(
            for_each_ref(&scratch, &linked, WORKSPACE).is_empty(),
            "git for-each-ref {WORKSPACE} listed the alias"
        );
        assert_eq!(missing_branch(&refusal(&linked)), "workspace/dev");

        run(
            &scratch,
            &work,
            &["symbolic-ref", WORKSPACE, "refs/heads/side-b"],
        );
        assert_eq!(
            rev_id(&scratch, &linked, &peeled),
            ids.b.commit,
            "git rev-parse"
        );
        assert_eq!(
            listed_field(&scratch, &linked, "%(objectname)", WORKSPACE),
            ids.b.commit,
            "git for-each-ref %(objectname)"
        );
        assert_lists(&linked, "b");
    }

    /// D-27 S6: a symbolic candidate naming a missing branch, which git does
    /// not list, is no candidate. Control: once its target exists, both list
    /// it.
    #[test]
    fn dangling_symref_is_not_a_candidate() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-dangling-candidate").expect("create scratch");
        let work = repo_with_remote(&scratch);
        run(
            &scratch,
            &work,
            &[
                "symbolic-ref",
                "refs/heads/workspace/ghost",
                "refs/heads/nowhere",
            ],
        );
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, "refs/heads/workspace/*")),
            ["refs/heads/workspace/dev"],
            "git for-each-ref skips the dangling symref"
        );
        assert_eq!(
            String::from_utf8_lossy(&inferred_model(&work).workspace_branch),
            "workspace/dev"
        );

        run(&scratch, &work, &["branch", "nowhere", "main"]);
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, "refs/heads/workspace/*")),
            ["refs/heads/workspace/dev", "refs/heads/workspace/ghost"],
            "git for-each-ref once the target exists"
        );
        assert_eq!(candidates_of(&work), ["workspace/dev", "workspace/ghost"]);
    }

    /// D-30: a symbolic `develop` naming a missing ref is absent, as git
    /// does not list it, and the chain moves on to `next`. Control: once its
    /// target exists the rung is listed and refused as symbolic.
    #[test]
    fn dangling_symbolic_rung_is_absent() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-dangling-rung").expect("create scratch");
        let work = chain_repo(&scratch);
        run(
            &scratch,
            &work,
            &[
                "symbolic-ref",
                ORIGIN_DEVELOP,
                "refs/remotes/origin/nowhere",
            ],
        );
        assert!(
            git_cannot_verify(&scratch, &work, ORIGIN_DEVELOP),
            "git rev-parse --verify {ORIGIN_DEVELOP} resolved the dangling rung"
        );
        assert!(
            for_each_ref(&scratch, &work, ORIGIN_DEVELOP).is_empty(),
            "git for-each-ref {ORIGIN_DEVELOP} listed the dangling rung"
        );
        assert_eq!(
            String::from_utf8_lossy(&integration_of(&work).full_ref),
            ORIGIN_NEXT
        );

        let main = tip(&scratch, &work, ORIGIN_MAIN);
        run(
            &scratch,
            &work,
            &["update-ref", "refs/remotes/origin/nowhere", main.as_str()],
        );
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, ORIGIN_DEVELOP)),
            [ORIGIN_DEVELOP],
            "git for-each-ref {ORIGIN_DEVELOP} once its target exists"
        );
        assert_symbolic(
            &refusal(&work),
            ORIGIN_DEVELOP,
            "refs/remotes/origin/nowhere",
        );
    }

    /// G1: `git for-each-ref refs/remotes/origin/develop` also lists
    /// `refs/remotes/origin/develop/x`, which git does not read as
    /// `develop`; the model reads only the exact name, so the chain moves on.
    /// Control: `develop` itself back at its tip is the rung again.
    #[test]
    fn nested_ref_under_a_rung_name_does_not_satisfy_the_rung() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-nested-rung").expect("create scratch");
        let work = chain_repo(&scratch);
        let develop = tip(&scratch, &work, ORIGIN_DEVELOP);
        let main = tip(&scratch, &work, ORIGIN_MAIN);
        let nested = "refs/remotes/origin/develop/x";
        delete_refs(&scratch, &work, &[ORIGIN_DEVELOP]);
        run(&scratch, &work, &["update-ref", nested, main.as_str()]);
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, ORIGIN_DEVELOP)),
            [nested],
            "git for-each-ref {ORIGIN_DEVELOP}"
        );
        assert!(
            git_cannot_verify(&scratch, &work, ORIGIN_DEVELOP),
            "git rev-parse --verify {ORIGIN_DEVELOP} resolved"
        );
        assert_eq!(
            String::from_utf8_lossy(&integration_of(&work).full_ref),
            ORIGIN_NEXT
        );

        delete_refs(&scratch, &work, &[nested]);
        run(
            &scratch,
            &work,
            &["update-ref", ORIGIN_DEVELOP, develop.as_str()],
        );
        assert_eq!(
            String::from_utf8_lossy(&integration_of(&work).full_ref),
            ORIGIN_DEVELOP
        );
    }

    /// F8, G1: a base remote named `o*` makes the rung
    /// `refs/remotes/o*/develop`, a glob `git for-each-ref` matches against
    /// `ox`, and a name git refuses as a ref. The rung is refused by name
    /// at its turn, never listed as a pattern. Control: `origin` resolves.
    #[test]
    fn glob_bytes_in_a_remote_name_are_refused() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("chain-glob-remote").expect("create scratch");
        let work = chain_repo(&scratch);
        let source = scratch.root.join("source");
        append_config(
            &work,
            format!("[remote \"o*\"]\n\turl = {}\n", source.display()).as_bytes(),
        );
        set_config(&scratch, &work, BASE_REMOTE, "o*");
        let main = tip(&scratch, &work, ORIGIN_MAIN);
        run(
            &scratch,
            &work,
            &["update-ref", "refs/remotes/ox/develop", main.as_str()],
        );
        let glob = "refs/remotes/o*/develop";
        assert!(
            texts(&for_each_ref(&scratch, &work, glob))
                .contains(&"refs/remotes/ox/develop".to_owned()),
            "git for-each-ref {glob} does not list refs/remotes/ox/develop"
        );
        assert!(
            git_cannot_verify(&scratch, &work, glob),
            "git rev-parse --verify {glob} resolved"
        );
        match refusal(&work) {
            Error::Git(git::Error::Gix { what, .. }) => assert_eq!(what, format!("read {glob}")),
            other => panic!("resolve: expected Err(Git(Gix)), got {other:?}"),
        }

        set_config(&scratch, &work, BASE_REMOTE, "origin");
        let integration = integration_of(&work);
        assert_eq!(String::from_utf8_lossy(&integration.branch), "develop");
        assert_eq!(
            String::from_utf8_lossy(&integration.full_ref),
            ORIGIN_DEVELOP
        );
    }

    /// How long `fifo_ref_is_skipped_without_hanging` gives git and the model.
    const FIFO_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

    /// Runs `state_child` on `work` within `FIFO_LIMIT`; fails the test
    /// when it does not finish.
    fn state_child_within(scratch: &Scratch, work: &Path) -> Output {
        let mut env = scratch.env.clone();
        env.push((START_VAR.into(), work.into()));
        ok(testing::reexec_within(
            &child_path("state_child"),
            &env,
            &scratch.root,
            b"",
            FIFO_LIMIT,
        ))
    }

    /// D-29, S8: a fifo where a loose ref would be is skipped by git's listing,
    /// and the model, which only lists, neither hangs on it nor counts it:
    /// `workspace/dev` is inferred. Control: naming the fifo as
    /// `wsx.sourceBranch` fails closed as a missing branch, within the limit.
    #[test]
    fn fifo_ref_is_skipped_without_hanging() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-fifo-ref").expect("create scratch");
        let work = repo_with_remote(&scratch);
        let fifo = work.join(".git/refs/heads/workspace/fifo");
        let made = ok(testing::command("mkfifo", &work, &scratch.env)
            .arg(&fifo)
            .output()
            .map_err(|err| format!("mkfifo {}: {err}", fifo.display())));
        assert_eq!(made.status.code(), Some(0), "mkfifo: {made:?}");
        let listed = ok(testing::command("timeout", &work, &scratch.env)
            .args([
                "10",
                "git",
                "for-each-ref",
                "--format=%(refname)",
                "refs/heads/workspace/",
            ])
            .output()
            .map_err(|err| format!("timeout git for-each-ref: {err}")));
        assert_eq!(
            listed.status.code(),
            Some(0),
            "git for-each-ref: {listed:?}"
        );
        assert_eq!(
            String::from_utf8_lossy(&listed.stdout),
            "refs/heads/workspace/dev\n",
            "git for-each-ref refs/heads/workspace/"
        );

        let child = state_child_within(&scratch, &work);
        assert_eq!(ok(testing::marker(&child, "state")), "not-configured");
        assert_eq!(ok(testing::marker(&child, "inferred")), "workspace/dev");

        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/fifo");
        let child = state_child_within(&scratch, &work);
        assert_eq!(ok(testing::marker(&child, "state")), "failed");
        let error = ok(testing::marker(&child, "error"));
        assert!(
            error.starts_with(
                "wsx.sourceBranch = workspace/fifo, but refs/heads/workspace/fifo does not exist"
            ),
            "{error:?}"
        );
    }

    /// D-35: a corrupt loose ref named by `wsx.sourceBranch`, which git
    /// skips, is a missing branch in a configured repository. Control: the
    /// same ref holding the workspace tip is listed and resolves.
    #[test]
    fn corrupt_source_branch_ref_fails_closed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("model-corrupt-source").expect("create scratch");
        let work = chain_repo(&scratch);
        set_config(&scratch, &work, "wsx.sourceBranch", "workspace/bad");
        let bad = work.join(".git/refs/heads/workspace/bad");
        ok(write(&bad, b"garbage\n"));
        assert!(
            for_each_ref(&scratch, &work, "refs/heads/workspace/bad").is_empty(),
            "git for-each-ref listed the corrupt ref"
        );
        assert_eq!(missing_branch(&refusal(&work)), "workspace/bad");

        let workspace = tip(&scratch, &work, WORKSPACE);
        ok(write(&bad, format!("{workspace}\n").as_bytes()));
        assert_eq!(
            texts(&for_each_ref(&scratch, &work, "refs/heads/workspace/bad")),
            ["refs/heads/workspace/bad"],
            "git for-each-ref once the ref holds a commit"
        );
        assert_eq!(
            String::from_utf8_lossy(&configured(&work).workspace_branch),
            "workspace/bad"
        );
    }

    #[test]
    #[ignore = "child half of the model config-source tests; runs only when re-executed"]
    fn state_child() {
        let start = std::env::var_os(START_VAR).expect("the parent set the start directory");
        let answer = Repo::discover(Path::new(&start))
            .map_err(Error::Git)
            .and_then(|repo| resolve(&repo, &Git::from_process(&repo)));
        testing::child_print("env_GIT_DIR", testing::env_or_unset("GIT_DIR"));
        testing::child_print(
            "env_GIT_INDEX_FILE",
            testing::env_or_unset("GIT_INDEX_FILE"),
        );
        match answer {
            Ok(RepoModel::Configured(model)) => {
                testing::child_print("state", "configured");
                testing::child_print("base_remote", remote_marker(model.base_remote.as_deref()));
                testing::child_print("push_remote", remote_marker(model.push_remote.as_deref()));
                testing::child_print("personal", personal_marker(&model));
            }
            Ok(RepoModel::NotConfigured { inferred }) => {
                testing::child_print("state", "not-configured");
                match inferred {
                    Ok(model) => testing::child_print(
                        "inferred",
                        String::from_utf8_lossy(&model.workspace_branch),
                    ),
                    Err(err) => testing::child_print(
                        "inferred",
                        format!("error: {}", err.to_string().replace('\n', "\\n")),
                    ),
                }
            }
            Err(err) => {
                testing::child_print("state", "failed");
                testing::child_print("error", err.to_string().replace('\n', "\\n"));
            }
        }
    }
    /// Each model error that prints a command with a remote or a branch
    /// in it, with `name` as that remote and branch.
    fn named_errors(name: &[u8]) -> Vec<Error> {
        let refs = |prefix: &str| [prefix.as_bytes(), name].concat();
        let name = name.to_vec();
        vec![
            Error::RemoteDefaultInvalid {
                remote: name.clone(),
                full_ref: refs("refs/remotes/x/"),
                target: None,
            },
            Error::CutRecordInvalid {
                branch: name.clone(),
                record_ref: refs("refs/wsx/cut/"),
                problem: Box::new(CutRecordProblem::Missing),
            },
            Error::NoSuchRemote {
                key: BASE_REMOTE,
                remote: name.clone(),
            },
            Error::BaseRefMissing {
                value: name.clone(),
                tried: refs("refs/remotes/x/"),
                remote: Some(name.clone()),
            },
            Error::NoIntegrationBranch {
                remote: Some(name.clone()),
                tried: vec![refs("refs/remotes/x/")],
            },
            Error::IntegrationRefSymbolic {
                full_ref: name.clone(),
                target: name.clone(),
            },
            Error::WorkspaceMayBeDefault {
                branch: name.clone(),
                remote: name.clone(),
                named_by_head: true,
            },
            Error::WorkspaceMayBeDefault {
                branch: name.clone(),
                remote: name.clone(),
                named_by_head: false,
            },
        ]
    }

    /// The words after the program in each command `message` prints for the
    /// reader to run: a tab-indented line, or the sentence that starts with
    /// "Run ".
    fn suggested_words(message: &str) -> Vec<String> {
        let mut words = Vec::new();
        for line in message.lines() {
            let command = match line.strip_prefix('\t') {
                Some(command) => command,
                None => match line.strip_prefix("Run ") {
                    Some(rest) => rest.split(", or ").next().unwrap_or_default(),
                    None => continue,
                },
            };
            words.extend(command.split_whitespace().skip(1).map(str::to_owned));
        }
        words
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 2048,
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        /// D-36 (#140): whatever a remote or a branch is named, no command a
        /// model error prints holds a word that starts with `-`, bare or
        /// quoted, other than the options wsx itself writes there. A name git
        /// would read as an option is described in prose instead, as a step by
        /// hand. Control: an ordinary name is printed in its command.
        #[test]
        fn no_suggested_command_names_an_option(
            name in proptest::prop_oneof![
                "-[\\x21-\\x7e]{0,12}".prop_map(String::into_bytes),
                "[a-z][a-z./-]{0,11}".prop_map(String::into_bytes),
                proptest::collection::vec(proptest::prelude::any::<u8>(), 1..12),
            ]
        ) {
            const OWN_OPTIONS: [&str; 9] = [
                "--auto", "--local", "-d", "--no-deref", "--force", "-p", "--replace-all",
                "--add", "--unset",
            ];
            let own = OWN_OPTIONS.iter().any(|option| option.as_bytes() == name.as_slice());
            proptest::prop_assume!(!own);
            let ordinary = name.iter().all(|byte| byte.is_ascii_lowercase());
            let errors = named_errors(&name);
            for error in &errors {
                let message = error.to_string();
                let words = suggested_words(&message);
                for word in &words {
                    let inner = word.strip_prefix('\'').unwrap_or(word);
                    proptest::prop_assert!(
                        !inner.starts_with('-') || OWN_OPTIONS.contains(&word.as_str()),
                        "{:?} in {:?}", word, message
                    );
                }
                // A full ref is no remote or branch: it gets a placeholder.
                let a_ref = matches!(error, Error::IntegrationRefSymbolic { .. });
                let by_hand = name.starts_with(b"-") && !a_ref;
                proptest::prop_assert_eq!(message.contains("by hand"), by_hand, "{:?}", message);
                if ordinary {
                    let text = String::from_utf8_lossy(&name);
                    proptest::prop_assert!(
                        words.iter().any(|word| word.ends_with(&*text)),
                        "control: {:?} is in no command of {:?}", text, message
                    );
                }
            }
        }

        /// #140, at the level of what is printed: whatever a remote or a
        /// branch is named, no command in a model error's text holds the name
        /// unless it is single-quoted where it needs to be and its word does
        /// not start with `-` (`git::unsafe_command_word`).
        #[test]
        fn no_printed_command_holds_an_unsafe_name(name in git::MARKED_NAME) {
            for error in named_errors(name.as_bytes()) {
                let message = error.to_string();
                proptest::prop_assert_eq!(
                    git::unsafe_command_word(&message, name.as_bytes()),
                    None,
                    "{:?}", message
                );
            }
        }
    }
}
