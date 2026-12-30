//! Reads of the repository's config: wsx's keys, the remotes it defines,
//! and git's effective `core.hooksPath`. Keys and remotes come from one
//! `git config` child per call, filtered to this repository's own file
//! (keys) or its local and worktree scopes (remotes); the hooks path from
//! one `git config --get` child, as git's hook runner sees it. What wsx
//! reads is what git reads, as fresh as the call.
//!
//! It also owns the one config write wsx makes: `wsx install-hooks`
//! registering or removing its two config hooks in the common config, under
//! git's own lock, as a single publication (`Git::register_hooks`).

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::Error;
use super::remerge::ScratchRepo;
use super::repo::Repo;
use super::spawn::{CHILD_DEADLINE, Git};

/// What one `git config` child says about this repository: the `wsx.*`
/// values its own config file holds, and the remotes it defines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigRead {
    /// Each kept `wsx.<var>` record as (lowercased key, raw value), in the
    /// order git printed them. The value is `None` for a key written with no
    /// `=` (git's boolean form, printed with no LF), and `Some` of its bytes,
    /// empty for `key =`, otherwise.
    values: Vec<(Vec<u8>, Option<Vec<u8>>)>,
    /// The names of the remotes this repository defines.
    remotes: BTreeSet<Vec<u8>>,
}

/// The local config key listing the branches the pre-commit guard protects
/// (GUARD-05): one bare branch name per record.
pub const PROTECTED_BRANCHES: &str = "wsx.protectedBranches";

impl ConfigRead {
    /// Every value of `key` (compared lowercased, as git prints keys), in
    /// file order, as raw bytes; empty when the key is unset. A key written
    /// with no `=` reads as an empty value here, as `key =` does.
    pub fn values(&self, key: &str) -> Vec<Vec<u8>> {
        self.present_values(key)
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect()
    }

    /// Every `wsx.protectedBranches` record in file order, telling git's
    /// framing apart: `None` for the valueless boolean form (`key` with no
    /// `=`), `Some` of zero bytes for an explicit empty assignment (`key =`),
    /// and `Some` of the raw bytes for a name.
    pub fn protected_branch_values(&self) -> Vec<Option<Vec<u8>>> {
        self.present_values(PROTECTED_BRANCHES)
    }

    /// Every record of `key` with its value's presence, in file order.
    fn present_values(&self, key: &str) -> Vec<Option<Vec<u8>>> {
        let key = key.to_ascii_lowercase();
        self.values
            .iter()
            .filter(|(found, _)| found.as_slice() == key.as_bytes())
            .map(|(_, value)| value.clone())
            .collect()
    }

    /// Whether this repository defines the remote `name`.
    pub fn defines_remote(&self, name: &[u8]) -> bool {
        self.remotes.contains(name)
    }

    /// This read with every record of `key` replaced by one record holding
    /// `value`, as if the repository's own config set it once: how a
    /// `wsx init` flag stands in for its key before the model's own
    /// validation runs on it. The remotes are unchanged.
    pub fn with_value(&self, key: &str, value: Vec<u8>) -> ConfigRead {
        let key = key.to_ascii_lowercase().into_bytes();
        let mut values: Vec<(Vec<u8>, Option<Vec<u8>>)> = self
            .values
            .iter()
            .filter(|(found, _)| *found != key)
            .cloned()
            .collect();
        values.push((key, Some(value)));
        ConfigRead {
            values,
            remotes: self.remotes.clone(),
        }
    }
}

impl Repo {
    /// This repository's `wsx.*` values and the remotes it defines, from one
    /// `git config -z --show-scope --show-origin --get-regexp '^(wsx|remote)\.'`
    /// child run through `git` in the worktree root (the git dir of a bare
    /// repository).
    ///
    /// A `wsx.<var>` value is kept only from a record of scope `local` whose
    /// origin is the common dir's `config`, the repository's own file: a
    /// global, system, `include.path`, `config.worktree` or command-line
    /// value never configures the repository or names its workspace branch
    /// (D-01). Every kept value stays, raw and in file order, so a repeated
    /// key is still seen as repeated (D-18). A remote is defined by any
    /// `remote.<name>.<var>` record of scope `local` or `worktree`, from any
    /// origin, includes too: the set `git remote add` refuses with exit 3
    /// (D-36, A2).
    ///
    /// git's exit 1 with nothing on stdout or stderr means no key matched and
    /// is an empty read; any other failure is `Error::GitFailed`, and output that does
    /// not parse is `Error::GitBadOutput`, never fewer keys (CONF-07). The
    /// read is as fresh as the call: unlike gix's config snapshot, frozen when
    /// `Repo::discover` opened the repository, a value set later is seen.
    ///
    /// The child runs without `GIT_CONFIG` even in wsx's own worktree:
    /// `git config` alone honours it and then reads only that file, as scope
    /// `command`, so a configured repository would read as not configured
    /// while `git push`, `git remote add` and every other command read the
    /// repository's config (04-17, the operator).
    pub fn read_config(&self, git: &Git) -> Result<ConfigRead, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let output = git.run_without_var(cwd, READ_ARGS, "GIT_CONFIG")?;
        let nothing_matched =
            output.status.code() == Some(1) && output.stderr.is_empty() && output.stdout.is_empty();
        if nothing_matched {
            return Ok(ConfigRead::default());
        }
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv: READ_ARGS.iter().map(OsString::from).collect(),
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        let stdout = output.stdout;
        let own = self.common_dir().join("config");
        // No file of its own (git works without one) means no record is the
        // repository's own, so every `wsx` key is unset.
        let own_config = match std::fs::canonicalize(&own) {
            Ok(path) => Some(path),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(source) => {
                return Err(Error::Io {
                    what: format!("canonicalize {}", own.display()),
                    source,
                });
            }
        };
        parse_config_z(&stdout, cwd, own_config.as_deref()).map_err(|problem| Error::GitBadOutput {
            argv: READ_ARGS.iter().map(OsString::from).collect(),
            problem,
        })
    }
}

/// The variables that carry command-scoped config into a child: `git -c`
/// writes `GIT_CONFIG_PARAMETERS`, and a hook inherits both. Without
/// `GIT_CONFIG_COUNT` git reads no `GIT_CONFIG_KEY_<n>`.
const CONFIG_SCOPED_VARS: [&str; 2] = ["GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT"];

impl Repo {
    /// The push URLs `git push <remote>` would use, with command-scoped
    /// config dropped: one `git remote get-url --push --all <remote>` child,
    /// run in the worktree root (the git dir of a bare repository) without
    /// `GIT_CONFIG_PARAMETERS` and `GIT_CONFIG_COUNT`, so a one-off `-c` or
    /// environment value of `remote.<remote>.pushurl` is not among them
    /// (D-09). Each URL is a line of its stdout, raw bytes, in git's order:
    /// every saved `pushurl`, else the `url`, a saved `pushInsteadOf`
    /// applied as git applies it to the hook's argument. The guard prints
    /// neither the URLs nor this child's stderr.
    ///
    /// Exit 0 with stdout ending in LF is the list; exit 0 otherwise, or an
    /// empty line, is `Error::GitBadOutput`; any other exit is
    /// `Error::GitFailed`. A remote name git's option parser takes for an
    /// option fails the read, so the guard checks the ref.
    pub fn push_urls(&self, git: &Git, remote: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
        let argv: Vec<OsString> = ["remote", "get-url", "--push", "--all"]
            .iter()
            .map(OsString::from)
            .chain([OsStr::from_bytes(remote).to_os_string()])
            .collect();
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let output = git.run_without_vars(cwd, &argv, &CONFIG_SCOPED_VARS)?;
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        let bad = |problem: &str| Error::GitBadOutput {
            argv: argv.clone(),
            problem: problem.to_owned(),
        };
        let body = output
            .stdout
            .strip_suffix(b"\n")
            .ok_or_else(|| bad("its output does not end in a newline"))?;
        let urls: Vec<Vec<u8>> = body
            .split(|byte| *byte == b'\n')
            .map(<[u8]>::to_vec)
            .collect();
        if urls.iter().any(Vec::is_empty) {
            return Err(bad("it printed an empty line"));
        }
        Ok(urls)
    }

    /// git's effective `core.hooksPath` (D-03, phase 4 D-23): the value
    /// `git config -z --type=path --get core.hooksPath` prints, from any
    /// scope git reads, `~` expanded as git expands it, raw bytes; `None`
    /// when it is unset. The child runs in the worktree root (the git dir of
    /// a bare repository) without `GIT_CONFIG`, as `read_config` does:
    /// `git config` alone honours that variable, and git's hook runner reads
    /// `core.hooksPath` from the repository's config, so dropping it gives the
    /// directory git's hooks actually run from.
    ///
    /// git's exit 1 with nothing on stdout or stderr is unset; any other
    /// failure is `Error::GitFailed`, and an exit 0 whose stdout does not end
    /// in exactly one NUL is `Error::GitBadOutput`.
    pub fn hooks_path(&self, git: &Git) -> Result<Option<Vec<u8>>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let output = git.run_without_var(cwd, HOOKS_PATH_ARGS, "GIT_CONFIG")?;
        let argv = || HOOKS_PATH_ARGS.iter().map(OsString::from).collect();
        let unset =
            output.status.code() == Some(1) && output.stderr.is_empty() && output.stdout.is_empty();
        if unset {
            return Ok(None);
        }
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv: argv(),
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        match output.stdout.strip_suffix(b"\0") {
            Some(value) if !value.contains(&0) => Ok(Some(value.to_vec())),
            _ => Err(Error::GitBadOutput {
                argv: argv(),
                problem: "the value does not end in exactly one NUL".to_owned(),
            }),
        }
    }
}

impl Git {
    /// Whether `key` is set in the repository's own config file, for the
    /// repository git finds from `cwd`, read without a `Repo`: the guard's
    /// answer when `Repo::discover` refused (D-04). One
    /// `git config --local -z --get-all <key>` child without `GIT_CONFIG`,
    /// which `git config` alone honours: `--local` reads only the repository's
    /// own file, includes off, so command-line config, `GIT_CONFIG_COUNT` and
    /// `config.worktree` cannot answer, and `--get-all` answers a key set
    /// twice rather than failing. The key comes from the caller.
    ///
    /// git's exit 1 with nothing on stdout or stderr is unset; an exit 0
    /// whose stdout ends in NUL is set, an empty value included; an exit 0
    /// otherwise is `Error::GitBadOutput`; any other exit is
    /// `Error::GitFailed`.
    pub fn local_config_is_set(&self, cwd: &Path, key: &str) -> Result<bool, Error> {
        self.config_is_set(
            cwd,
            ["config", "--local", "-z", "--get-all", key]
                .into_iter()
                .map(OsString::from)
                .collect(),
        )
    }

    /// A merge setting can activate tracking as soon as this branch exists.
    /// Read effective config, including includes and worktree settings.
    pub(crate) fn branch_has_merge_config(&self, cwd: &Path, branch: &[u8]) -> Result<bool, Error> {
        let key = [b"branch.".as_slice(), branch, b".merge"].concat();
        self.config_is_set(
            cwd,
            ["config", "-z", "--get-all", "--"]
                .into_iter()
                .map(OsString::from)
                .chain([OsStr::from_bytes(&key).to_owned()])
                .collect(),
        )
    }

    fn config_is_set(&self, cwd: &Path, argv: Vec<OsString>) -> Result<bool, Error> {
        let output = self.run_without_var(cwd, &argv, "GIT_CONFIG")?;
        let unset =
            output.status.code() == Some(1) && output.stderr.is_empty() && output.stdout.is_empty();
        if unset {
            return Ok(false);
        }
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        if output.stdout.ends_with(b"\0") {
            Ok(true)
        } else {
            Err(Error::GitBadOutput {
                argv,
                problem: "the values do not end in NUL".to_owned(),
            })
        }
    }
}

/// The argv of the `core.hooksPath` read: git's effective value from every
/// scope, `~` expanded as git expands a path, NUL-terminated.
const HOOKS_PATH_ARGS: [&str; 5] = ["config", "-z", "--type=path", "--get", "core.hooksPath"];

/// The argv of the one config read: every `wsx.*` and `remote.*` record
/// from every source, NUL-separated, each with its scope and origin.
const READ_ARGS: [&str; 6] = [
    "config",
    "-z",
    "--show-scope",
    "--show-origin",
    "--get-regexp",
    r"^(wsx|remote)\.",
];

/// The `ConfigRead` of `git config -z --show-scope --show-origin` output
/// read in `cwd`, `own_config` being the repository's own file, canonical,
/// or `None` when it has none.
/// Each record is `scope NUL origin NUL key [LF value] NUL`; a key with no LF
/// is a value-less record (`None`), a key with an LF a value, empty or not.
/// Records `read_config` does not keep are skipped. A
/// last record that is not a full triple, or output not ending in NUL, is
/// `Err` naming the problem.
fn parse_config_z(
    stdout: &[u8],
    cwd: &Path,
    own_config: Option<&Path>,
) -> Result<ConfigRead, String> {
    let Some(body) = stdout.strip_suffix(b"\0") else {
        return Err("the output does not end in NUL, so its last record is incomplete".to_owned());
    };
    let fields: Vec<&[u8]> = body.split(|byte| *byte == 0).collect();
    let (records, partial) = fields.as_chunks::<3>();
    if !partial.is_empty() {
        let last = if partial.len() == 1 {
            "scope"
        } else {
            "origin"
        };
        return Err(format!(
            "record {} ends after its {last}",
            records.len() + 1
        ));
    }
    let mut read = ConfigRead::default();
    for (index, &[scope, origin, entry]) in records.iter().enumerate() {
        let number = index + 1;
        if !GIT_SCOPES.contains(&scope) {
            return Err(format!(
                "record {number} has scope {}, which git does not print",
                scope.escape_ascii()
            ));
        }
        let (key, value) = split_record(entry);
        if let Some(var) = key.strip_prefix(b"wsx.") {
            if !var.contains(&b'.') && scope == b"local" {
                let own = is_own_file(origin, cwd, own_config).ok_or_else(|| {
                    format!(
                        "record {number} has origin {}, not a config file that can be resolved",
                        origin.escape_ascii()
                    )
                })?;
                if own {
                    read.values.push((key.to_vec(), value.map(<[u8]>::to_vec)));
                }
            }
        } else if let Some(name) = remote_name(key)
            && (scope == b"local" || scope == b"worktree")
        {
            read.remotes.insert(name.to_vec());
        }
    }
    Ok(read)
}

/// A record's `key [LF value]` field split at its first LF: the key and its
/// value, or `None` for a key git printed with no LF (a value-less key).
fn split_record(entry: &[u8]) -> (&[u8], Option<&[u8]>) {
    match entry.iter().position(|byte| *byte == b'\n') {
        Some(at) => (&entry[..at], Some(&entry[at + 1..])),
        None => (entry, None),
    }
}

/// The remote a `remote.<name>.<var>` key names: everything between
/// `remote.` and the last dot, so a name may hold dots. A two-part key such
/// as `remote.pushdefault` names none.
fn remote_name(key: &[u8]) -> Option<&[u8]> {
    let rest = key.strip_prefix(b"remote.")?;
    let dot = rest.iter().rposition(|byte| *byte == b'.')?;
    Some(&rest[..dot]).filter(|name| !name.is_empty())
}

/// The scopes `git config --show-scope` prints.
const GIT_SCOPES: [&[u8]; 7] = [
    b"system",
    b"global",
    b"local",
    b"worktree",
    b"command",
    b"submodule",
    b"unknown",
];

/// Whether `origin` is `file:<path>` and `<path>`, resolved against `cwd`
/// when relative, canonicalises to `own_config` (never, when that is `None`);
/// `None` when `origin` is not
/// `file:` or its path cannot be canonicalised, so the caller cannot tell
/// whose key it is.
fn is_own_file(origin: &[u8], cwd: &Path, own_config: Option<&Path>) -> Option<bool> {
    let path = origin.strip_prefix(b"file:")?;
    let found = cwd.join(OsStr::from_bytes(path)).canonicalize().ok()?;
    Some(own_config == Some(found.as_path()))
}

/// Whether `origin`, read at scope `worktree`, is the `config.worktree` of
/// the worktree with the git dir `git_dir`, the one `git config --worktree`
/// changes, rather than a file that one includes, which can be the
/// `config.worktree` of another worktree (ER-10). `None` when `origin` is no
/// file whose directory can be resolved.
fn is_worktree_file(origin: &[u8], cwd: &Path, git_dir: &Path) -> Option<bool> {
    let path = cwd.join(OsStr::from_bytes(origin.strip_prefix(b"file:")?));
    let dir = path.parent()?.canonicalize().ok()?;
    Some(path.file_name()? == "config.worktree" && dir == git_dir.canonicalize().ok()?)
}

// ------------------------------------------------------------ hook registration

/// The four records `wsx install-hooks` owns (HOOK-01, D-02, D-03), as
/// `git config` prints their canonical keys: two friendly names, each with a
/// plain command git starts through its runtime PATH, appending its own
/// arguments, and the event it runs on.
pub const HOOK_RECORDS: [(&str, &str); 4] = [
    ("hook.wsx-pre-commit.command", "wsx pre-commit"),
    ("hook.wsx-pre-commit.event", "pre-commit"),
    ("hook.wsx-pre-push.command", "wsx pre-push"),
    ("hook.wsx-pre-push.event", "pre-push"),
];

/// The two reserved hook names, as messages name them.
pub const HOOK_NAMES: &str = "hook.wsx-pre-commit and hook.wsx-pre-push";

/// The argv of every classifying read, before its key regexp: each matching
/// record from every scope and origin git reads in the invoking directory,
/// NUL-separated, with its scope and origin.
const CLASSIFYING_READ_ARGS: [&str; 5] = [
    "config",
    "-z",
    "--show-scope",
    "--show-origin",
    "--get-regexp",
];

/// The key regexp of the read that classifies the registration: every record
/// under the two reserved names.
const HOOK_READ_REGEXP: &str = r"^hook\.wsx-pre-(commit|push)\.[^.]+$";

/// The argv of the installer's first repository read: the common dir, whose
/// `config` every worktree of the repository shares.
const COMMON_DIR_ARGS: [&str; 3] = ["rev-parse", "--path-format=absolute", "--git-common-dir"];

const CONFIG_PREFIX_ARGS: [&str; 2] = ["rev-parse", "--show-prefix"];

/// What `wsx install-hooks` was asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookChange {
    /// Add the four records.
    Install,
    /// Remove the four records (`--uninstall`).
    Uninstall,
}

/// Why a record under a reserved name blocks the installer (D-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookConflict {
    /// A key under a reserved name that is not one of the four, or one of the
    /// four with another value.
    Foreign,
    /// One of the four set anywhere but the repository's own config file: a
    /// global, system, include, worktree or command-line record.
    OtherOrigin,
    /// One of the four set more than once.
    Repeated,
    /// One of the four, exact, while another of them is missing.
    Partial,
}

impl HookConflict {
    /// The conflict's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            HookConflict::Foreign => "foreign",
            HookConflict::OtherOrigin => "other_origin",
            HookConflict::Repeated => "repeated",
            HookConflict::Partial => "partial",
        }
    }

    /// Why the record blocks the installer, in words.
    pub fn reason(self) -> &'static str {
        match self {
            HookConflict::Foreign => "not one of wsx's records under its reserved name",
            HookConflict::OtherOrigin => {
                "one of wsx's records, set outside this repository's own config"
            }
            HookConflict::Repeated => "one of wsx's records, set more than once",
            HookConflict::Partial => "part of an incomplete registration",
        }
    }
}

/// One record under a reserved name that blocks the installer: where git
/// read it and its key, never its value, which may be anything a user wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRecord {
    /// The scope `git config --show-scope` printed.
    pub scope: Vec<u8>,
    /// The origin `git config --show-origin` printed.
    pub origin: Vec<u8>,
    /// The canonical key.
    pub key: Vec<u8>,
    /// Why it blocks.
    pub conflict: HookConflict,
}

/// One section under a reserved name, in one file git read, which holds at least
/// one record, blocking or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookSection {
    /// The section as git commands name it, such as `hook.wsx-pre-commit`.
    pub name: Vec<u8>,
    /// The scope and origin of its records, as `HookRecord` gives them.
    pub scope: Vec<u8>,
    pub origin: Vec<u8>,
    /// Which file the origin is.
    pub file: HookFile,
}

/// The config file a hook section is in, by the option that has git edit it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookFile {
    /// The repository's own config file: `--local`.
    Own,
    /// The `config.worktree` of the worktree the read ran in: `--worktree`.
    Worktree,
    /// Any other origin, which only its path names, if anything does.
    Other,
}

/// What stops the installer, and what must go before it can register: a
/// registration is added only where no record is left, so one blocking record
/// takes the intact ones beside it along (WR-04).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookConflicts {
    /// Every blocking record, in git's order.
    pub records: Vec<HookRecord>,
    /// The sections under the reserved names to take out before an install,
    /// blocking or not, once per scope and origin. Those of the repository's
    /// own file are left out when it holds exactly the registration, which
    /// stands once the others are gone (D-32).
    pub sections: Vec<HookSection>,
}

/// What one installer run found and did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistrationOutcome {
    /// The four records were absent and are now registered.
    Installed,
    /// The four records were already registered exactly; nothing was written.
    AlreadyInstalled,
    /// The four records were registered exactly and are now removed.
    Uninstalled,
    /// No record was registered; nothing was written.
    NotInstalled,
    /// Records under the reserved names are partial or customized, so
    /// nothing was written.
    Conflict(HookConflicts),
    /// The config's lock file exists: another process is changing the
    /// config, or a crashed one left the lock. Nothing was read or written.
    Locked(PathBuf),
}

/// One installer run: the common config it judged and the outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registration {
    /// The repository's own config file, as the common dir names it.
    pub config: PathBuf,
    /// What was found and done.
    pub outcome: RegistrationOutcome,
}

/// One record of a classifying read: where git read it, its key and value,
/// and whether its origin is the repository's own config file.
struct ConfigRecord {
    scope: Vec<u8>,
    origin: Vec<u8>,
    key: Vec<u8>,
    value: Option<Vec<u8>>,
    own: bool,
    /// Whether the origin is the `config.worktree` of the reading worktree.
    worktree: bool,
}

/// The registration state the reserved records make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistrationState {
    /// No record under a reserved name: an install would add the four.
    Absent,
    /// The four records, once each, in the repository's own config file.
    Exact,
    /// Anything else, with what blocks the installer.
    Conflict(HookConflicts),
}

impl Git {
    /// Installs or removes wsx's hook registration (HOOK-01) in the common
    /// config of the repository git finds from `cwd`, as one transaction.
    ///
    /// This helper's own worktree must be `cwd`, canonical, so every child
    /// keeps the invocation's environment. The first child is git's version
    /// check (HOOK-03), cached per helper, before any lock or file is
    /// created; the next is `git rev-parse --path-format=absolute
    /// --git-common-dir`, whose `config` is the file changed. Its symlinks are
    /// followed as git's lock does, and `<target>.lock` is created exclusively
    /// before the classifying read, so a native `git config` writer and this
    /// run never interleave (T-11-01); an existing lock is
    /// `RegistrationOutcome::Locked`, with nothing read or written.
    ///
    /// Under the lock, one `git config -z --show-scope --show-origin
    /// --get-regexp` read without `GIT_CONFIG` classifies every record under
    /// the reserved names (D-02): none is absent, the four exactly once in the
    /// repository's own file is exact, and anything else is a conflict
    /// naming each blocking key, its scope and origin. An install of an exact
    /// registration and an uninstall of an absent one write nothing. A
    /// change copies the target into a private candidate beside it, lets
    /// `git config --file <candidate> --no-includes` make the four edits, then
    /// gives the candidate the target's mode and renames it onto the target
    /// while holding the lock. Any failure
    /// before that rename removes the candidate and the lock this run created,
    /// and leaves the config as it was.
    pub fn register_hooks(&self, cwd: &Path, change: HookChange) -> Result<Registration, Error> {
        let config = self.common_dir(cwd)?.join("config");
        let target = lock_target(&config)?;
        let lock_path = with_suffix(&target, ".lock");
        let Some(lock) = OwnedLock::acquire(&lock_path)? else {
            return Ok(Registration {
                config,
                outcome: RegistrationOutcome::Locked(lock_path),
            });
        };
        let records = self.reserved_hook_records(cwd, &config)?;
        let outcome = match (change, classify_registration(&records)) {
            (_, RegistrationState::Conflict(conflicts)) => RegistrationOutcome::Conflict(conflicts),
            (HookChange::Install, RegistrationState::Exact) => {
                RegistrationOutcome::AlreadyInstalled
            }
            (HookChange::Uninstall, RegistrationState::Absent) => RegistrationOutcome::NotInstalled,
            (HookChange::Install, RegistrationState::Absent) => {
                self.publish_registration(cwd, &target, &lock, change)?;
                RegistrationOutcome::Installed
            }
            (HookChange::Uninstall, RegistrationState::Exact) => {
                self.publish_registration(cwd, &target, &lock, change)?;
                RegistrationOutcome::Uninstalled
            }
        };
        Ok(Registration { config, outcome })
    }

    /// The registration state `register_hooks` would judge, read with its
    /// reader and its rule but with no lock taken and nothing written (D-13).
    ///
    /// As for `register_hooks`, this helper's own worktree must be `cwd`,
    /// canonical, and the first child is git's version check. The answer is
    /// for that directory: another worktree may see other records through its
    /// own config or a conditional include. Reading without the lock is safe
    /// because the installer publishes by rename, so git reads the whole old
    /// file or the whole new one.
    pub fn classify_hooks(&self, cwd: &Path) -> Result<RegistrationState, Error> {
        let config = self.common_dir(cwd)?.join("config");
        let records = self.reserved_hook_records(cwd, &config)?;
        Ok(classify_registration(&records))
    }

    /// Sets wsx's workspace keys (`wsx.sourceBranch`, `wsx.baseRef`,
    /// `wsx.baseRemote`, `wsx.pushRemote`) that `wanted` names and git does
    /// not hold yet, in the common config of the repository git finds from
    /// `cwd`, as one transaction (D-13). Each pair of `wanted` is a key in the
    /// exact case it is written with, one of those four, and its value.
    ///
    /// The lock and the publication are `register_hooks`'s: the first child
    /// is git's version check, then `git rev-parse --path-format=absolute
    /// --git-common-dir`; `<target>.lock` is created exclusively before
    /// anything is read, and an existing lock is `KeysOutcome::Locked`, with
    /// nothing read or written. Under the lock, one classifying read
    /// (`classify_workspace_records`) judges every record of a wanted key:
    /// any conflict is `KeysOutcome::Conflict` naming each blocking record,
    /// with nothing written; a key whose one record already holds its value
    /// in the repository's own file is left alone, and with every wanted key
    /// so, the outcome is `KeysOutcome::Unchanged`. Otherwise the target is
    /// copied into a private candidate, `git config --file <candidate>
    /// --no-includes <key> <value>` sets each absent key in the order asked,
    /// and the candidate takes the target's mode and is renamed onto it while
    /// the lock is held. Any failure before that rename removes the candidate
    /// and the lock and leaves the config as it was.
    pub fn write_workspace_keys(
        &self,
        cwd: &Path,
        wanted: &[(&'static str, Vec<u8>)],
    ) -> Result<KeysWrite, Error> {
        debug_assert!(
            wanted.iter().all(|(key, _)| is_workspace_key(key)),
            "only the four workspace keys are classified before a write"
        );
        let config = self.common_dir(cwd)?.join("config");
        let target = lock_target(&config)?;
        let lock_path = with_suffix(&target, ".lock");
        let Some(lock) = OwnedLock::acquire(&lock_path)? else {
            return Ok(KeysWrite {
                config,
                outcome: KeysOutcome::Locked(lock_path),
            });
        };
        let records = self.workspace_key_records(cwd, &config, wanted)?;
        let conflicts: Vec<KeyRecord> = records
            .iter()
            .filter(|record| record.conflict.is_some())
            .cloned()
            .collect();
        if !conflicts.is_empty() {
            return Ok(KeysWrite {
                config,
                outcome: KeysOutcome::Conflict(conflicts),
            });
        }
        let absent: Vec<&(&'static str, Vec<u8>)> = wanted
            .iter()
            .filter(|(key, _)| {
                let key = key.to_ascii_lowercase();
                !records.iter().any(|record| record.key == key.as_bytes())
            })
            .collect();
        if absent.is_empty() {
            return Ok(KeysWrite {
                config,
                outcome: KeysOutcome::Unchanged,
            });
        }
        self.publish_workspace_keys(cwd, &target, &lock, &absent)?;
        Ok(KeysWrite {
            config,
            outcome: KeysOutcome::Written(absent.iter().map(|(key, _)| *key).collect()),
        })
    }

    /// The records `write_workspace_keys` would judge for `wanted`, read
    /// the same way but with no lock taken and nothing written, plus the
    /// config's lock file when it exists at the time of the read (judged by
    /// `symlink_metadata`, so a dangling link counts): the preview's key
    /// states, and apply's check for a held lock before it commits.
    pub fn classify_workspace_keys(
        &self,
        cwd: &Path,
        wanted: &[(&'static str, Vec<u8>)],
    ) -> Result<KeyScan, Error> {
        let config = self.common_dir(cwd)?.join("config");
        let lock_path = with_suffix(&lock_target(&config)?, ".lock");
        let records = self.workspace_key_records(cwd, &config, wanted)?;
        let locked = match std::fs::symlink_metadata(&lock_path) {
            Ok(_) => Some(lock_path),
            Err(err) if err.kind() == ErrorKind::NotFound => None,
            Err(source) => {
                return Err(Error::Io {
                    what: format!("check the config lock {}", lock_path.display()),
                    source,
                });
            }
        };
        Ok(KeyScan { records, locked })
    }

    /// Every record of a key in `wanted` git reads in `cwd`, classified.
    fn workspace_key_records(
        &self,
        cwd: &Path,
        config: &Path,
        wanted: &[(&'static str, Vec<u8>)],
    ) -> Result<Vec<KeyRecord>, Error> {
        let records = self.read_config_records(cwd, config, WORKSPACE_KEYS_REGEXP)?;
        Ok(classify_workspace_records(&records, wanted))
    }

    /// The repository's common dir, from `git rev-parse
    /// --path-format=absolute --git-common-dir` in `cwd`: its stdout without
    /// exactly one trailing LF, which must be an absolute path.
    fn common_dir(&self, cwd: &Path) -> Result<PathBuf, Error> {
        let stdout = self.run(cwd, COMMON_DIR_ARGS)?;
        match stdout.strip_suffix(b"\n") {
            Some(path) if Path::new(OsStr::from_bytes(path)).is_absolute() => {
                Ok(PathBuf::from(OsStr::from_bytes(path)))
            }
            _ => Err(Error::GitBadOutput {
                argv: COMMON_DIR_ARGS.iter().map(OsString::from).collect(),
                problem: "it did not print one absolute path and a newline".to_owned(),
            }),
        }
    }

    /// Every record under the reserved names git reads in `cwd`, with whether
    /// its origin is `config`, the repository's own file
    /// (`read_config_records`).
    fn reserved_hook_records(&self, cwd: &Path, config: &Path) -> Result<Vec<ConfigRecord>, Error> {
        self.read_config_records(cwd, config, HOOK_READ_REGEXP)
    }

    /// Every record whose key matches `regexp` that git reads in `cwd`, from
    /// one `git config -z --show-scope --show-origin --get-regexp <regexp>`
    /// child without `GIT_CONFIG` and with git's tracing off, each with
    /// whether its origin is `config`, the repository's own file. git's exit
    /// 1 with nothing printed is no record; any other failure is
    /// `Error::GitFailed` and output that does not parse
    /// `Error::GitBadOutput`. The hook registration and the workspace keys
    /// both classify through it.
    fn read_config_records(
        &self,
        cwd: &Path,
        config: &Path,
        regexp: &str,
    ) -> Result<Vec<ConfigRecord>, Error> {
        self.read_config_records_setting(cwd, config, regexp, &[])
    }

    /// `read_config_records`, with each pair of `set` set on the child after
    /// the snapshot or its scrub.
    fn read_config_records_setting(
        &self,
        cwd: &Path,
        config: &Path,
        regexp: &str,
        set: &[(&str, &OsStr)],
    ) -> Result<Vec<ConfigRecord>, Error> {
        let args: Vec<&str> = CLASSIFYING_READ_ARGS.into_iter().chain([regexp]).collect();
        let argv = || args.iter().map(OsString::from).collect();
        // No-match and read errors differ by the child's output. Keep Git
        // tracing out of this probe's stderr without hiding diagnostics.
        let trace_off = [
            "GIT_TRACE",
            "GIT_TRACE_SETUP",
            "GIT_TRACE_PERFORMANCE",
            "GIT_TRACE_REFS",
            "GIT_TRACE2",
            "GIT_TRACE2_EVENT",
            "GIT_TRACE2_PERF",
        ]
        .map(|name| (name, OsStr::new("0")));
        let set: Vec<(&str, &OsStr)> = trace_off.iter().chain(set).copied().collect();
        let output = self.run_output_within(cwd, &args, &["GIT_CONFIG"], &set, CHILD_DEADLINE)?;
        let nothing_matched =
            output.status.code() == Some(1) && output.stderr.is_empty() && output.stdout.is_empty();
        if nothing_matched {
            return Ok(Vec::new());
        }
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv: argv(),
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        let own_config = match std::fs::canonicalize(config) {
            Ok(path) => Some(path),
            Err(err) if err.kind() == ErrorKind::NotFound => None,
            Err(source) => {
                return Err(Error::Io {
                    what: format!("canonicalize {}", config.display()),
                    source,
                });
            }
        };
        let bad = |problem: String| Error::GitBadOutput {
            argv: argv(),
            problem,
        };
        let body = output
            .stdout
            .strip_suffix(b"\0")
            .ok_or_else(|| bad("the output does not end in NUL".to_owned()))?;
        let fields: Vec<&[u8]> = body.split(|byte| *byte == 0).collect();
        let (triples, partial) = fields.as_chunks::<3>();
        if !partial.is_empty() {
            return Err(bad(format!("record {} is incomplete", triples.len() + 1)));
        }
        let origin_base = if triples.iter().any(|[_, origin, _]| {
            origin
                .strip_prefix(b"file:")
                .is_some_and(|path| Path::new(OsStr::from_bytes(path)).is_relative())
        }) {
            self.config_origin_base(cwd)?
        } else {
            cwd
        };
        let git_dir = if triples.iter().any(|[scope, ..]| *scope == b"worktree") {
            Some(self.git_dir_of(cwd)?)
        } else {
            None
        };
        triples
            .iter()
            .enumerate()
            .map(|(index, &[scope, origin, entry])| {
                if !GIT_SCOPES.contains(&scope) {
                    return Err(bad(format!(
                        "record {} has scope {}, which git does not print",
                        index + 1,
                        scope.escape_ascii()
                    )));
                }
                let (key, value) = split_record(entry);
                Ok(ConfigRecord {
                    scope: scope.to_vec(),
                    origin: origin.to_vec(),
                    key: key.to_vec(),
                    value: value.map(<[u8]>::to_vec),
                    own: is_own_file(origin, origin_base, own_config.as_deref()).unwrap_or(false),
                    worktree: scope == b"worktree"
                        && git_dir
                            .as_deref()
                            .and_then(|git_dir| is_worktree_file(origin, origin_base, git_dir))
                            .unwrap_or(false),
                })
            })
            .collect()
    }

    /// Git resolves relative config paths after repository setup. Its prefix
    /// describes how far setup moved up from the invocation directory. It is
    /// empty when setup stays in place, including in a bare repository.
    fn config_origin_base<'a>(&self, cwd: &'a Path) -> Result<&'a Path, Error> {
        let stdout = self.run(cwd, CONFIG_PREFIX_ARGS)?;
        let bad = || Error::GitBadOutput {
            argv: CONFIG_PREFIX_ARGS.iter().map(OsString::from).collect(),
            problem: "it did not print a prefix matching the invocation directory".to_owned(),
        };
        let prefix = stdout.strip_suffix(b"\n").ok_or_else(bad)?;
        let prefix = Path::new(OsStr::from_bytes(prefix));
        if prefix.is_absolute() || !cwd.ends_with(prefix) {
            return Err(bad());
        }
        cwd.ancestors()
            .nth(prefix.components().count())
            .ok_or_else(bad)
    }

    /// Makes `change` to a private copy of `target` with git, then publishes
    /// the copy while holding `lock`.
    fn publish_registration(
        &self,
        cwd: &Path,
        target: &Path,
        lock: &OwnedLock,
        change: HookChange,
    ) -> Result<(), Error> {
        let (bytes, mode) = target_contents(target)?;
        let candidate = Candidate::create(target, &bytes)?;
        for (key, value) in HOOK_RECORDS {
            let mut argv = candidate.edit_argv();
            match change {
                HookChange::Install => argv.extend([key.into(), value.into()]),
                HookChange::Uninstall => argv.extend(["--unset".into(), key.into()]),
            }
            self.edit_candidate(cwd, argv)?;
        }
        candidate.publish(mode, target, lock)
    }

    /// Sets each of `absent` in a private copy of `target` with git, in
    /// order, then publishes the copy while holding `lock`.
    fn publish_workspace_keys(
        &self,
        cwd: &Path,
        target: &Path,
        lock: &OwnedLock,
        absent: &[&(&'static str, Vec<u8>)],
    ) -> Result<(), Error> {
        let (bytes, mode) = target_contents(target)?;
        let candidate = Candidate::create(target, &bytes)?;
        for (key, value) in absent {
            let mut argv = candidate.edit_argv();
            argv.extend([(*key).into(), OsStr::from_bytes(value).to_os_string()]);
            self.edit_candidate(cwd, argv)?;
        }
        candidate.publish(mode, target, lock)
    }

    /// Runs one `git config --file <candidate> --no-includes` edit, `argv`,
    /// without `GIT_CONFIG`; a non-zero exit is `Error::GitFailed`.
    fn edit_candidate(&self, cwd: &Path, argv: Vec<OsString>) -> Result<(), Error> {
        let output = self.run_without_var(cwd, &argv, "GIT_CONFIG")?;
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
}

/// The bytes of `target` and its permission bits; no bytes and no mode when
/// it does not exist (git works without a config file).
fn target_contents(target: &Path) -> Result<(Vec<u8>, Option<u32>), Error> {
    match std::fs::read(target) {
        Ok(bytes) => {
            let mode = std::fs::metadata(target)
                .map_err(|source| Error::Io {
                    what: format!("read the mode of {}", target.display()),
                    source,
                })?
                .permissions()
                .mode()
                & 0o7777;
            Ok((bytes, Some(mode)))
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Ok((Vec::new(), None)),
        Err(source) => Err(Error::Io {
            what: format!("read {}", target.display()),
            source,
        }),
    }
}

/// The state `records` make (D-02): no record is absent; each of the four
/// exactly once, with its value, in the repository's own file at scope
/// `local` is exact; anything else is a conflict naming every blocking record,
/// or every present record when the only problem is a missing one.
fn classify_registration(records: &[ConfigRecord]) -> RegistrationState {
    if records.is_empty() {
        return RegistrationState::Absent;
    }
    let mut seen = [0_usize; HOOK_RECORDS.len()];
    let mut conflicts = Vec::new();
    for record in records {
        let wanted = HOOK_RECORDS
            .iter()
            .position(|(key, _)| key.as_bytes() == record.key.as_slice());
        let conflict = match wanted {
            Some(at) if record.value.as_deref() == Some(HOOK_RECORDS[at].1.as_bytes()) => {
                if record.scope != b"local" || !record.own {
                    Some(HookConflict::OtherOrigin)
                } else {
                    seen[at] += 1;
                    (seen[at] > 1).then_some(HookConflict::Repeated)
                }
            }
            _ => Some(HookConflict::Foreign),
        };
        if let Some(conflict) = conflict {
            conflicts.push(blocking(record, conflict));
        }
    }
    if conflicts.is_empty() && seen.iter().all(|count| *count == 1) {
        return RegistrationState::Exact;
    }
    if conflicts.is_empty() {
        conflicts = records
            .iter()
            .map(|record| blocking(record, HookConflict::Partial))
            .collect();
    }
    // Each of the four once in the own file and nothing else there.
    let intact = seen.iter().all(|count| *count == 1)
        && records.iter().filter(|record| record.own).count() == HOOK_RECORDS.len();
    let in_the_way = records.iter().filter(|record| !(intact && record.own));
    RegistrationState::Conflict(HookConflicts {
        records: conflicts,
        sections: sections_of(in_the_way),
    })
}

/// The sections `records` are in, each once per origin, in their order. A
/// key's section is all but its last dotted part.
fn sections_of<'a>(records: impl Iterator<Item = &'a ConfigRecord>) -> Vec<HookSection> {
    let mut sections: Vec<HookSection> = Vec::new();
    for record in records {
        let end = record.key.iter().rposition(|byte| *byte == b'.');
        let section = HookSection {
            name: record.key[..end.unwrap_or(record.key.len())].to_vec(),
            scope: record.scope.clone(),
            origin: record.origin.clone(),
            file: file_of(record),
        };
        if !sections.contains(&section) {
            sections.push(section);
        }
    }
    sections
}

/// Which file `record` was read from.
fn file_of(record: &ConfigRecord) -> HookFile {
    match record {
        ConfigRecord { own: true, .. } => HookFile::Own,
        ConfigRecord { worktree: true, .. } => HookFile::Worktree,
        _ => HookFile::Other,
    }
}

/// `record` reported as blocking for `conflict`, without its value.
fn blocking(record: &ConfigRecord, conflict: HookConflict) -> HookRecord {
    HookRecord {
        scope: record.scope.clone(),
        origin: record.origin.clone(),
        key: record.key.clone(),
        conflict,
    }
}

// ------------------------------------------------------------ hook events

/// The two events wsx's hooks run on, each with the key by which git turns
/// every hook of that event off (D-33).
pub const HOOK_EVENT_KEYS: [(&str, &str); 2] = [
    ("pre-commit", "hook.pre-commit.enabled"),
    ("pre-push", "hook.pre-push.enabled"),
];

/// The key regexp of the read that finds an event turned off. git prints a
/// key with its section and variable in lower case and its subsection as
/// written, and reads the event name the same way: measured on git 2.56.1,
/// `[hook "PRE-COMMIT"] enabled = false` turns nothing off.
const EVENT_READ_REGEXP: &str = r"^hook\.pre-(commit|push)\.enabled$";

/// A Git event that is off in effect, so git runs none of its hooks, with the
/// record that decides it: the last one git reads that holds a boolean.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookEventOff {
    /// The event, `pre-commit` or `pre-push`.
    pub event: &'static str,
    /// The key that turns it off.
    pub key: &'static str,
    /// The scope and origin of the deciding record, as `HookRecord` gives
    /// them.
    pub scope: Vec<u8>,
    pub origin: Vec<u8>,
    /// Which file the origin is.
    pub file: HookFile,
}

impl Git {
    /// The events of `HOOK_EVENT_KEYS` that are off in effect in `cwd`, in
    /// that order, read as `classify_hooks` reads: over every scope and
    /// origin git reads there, with no lock taken and nothing written (D-33).
    /// For each key the last record Git accepts as a boolean decides. Some
    /// Git versions accept a valueless record as true. Git versions that
    /// reject it leave the previous diagnostic and its provenance intact.
    /// The answer is for that directory, as git's own is: the read keeps a
    /// value given for one command through git's environment where the
    /// spawner would drop it, in a bare repository, because git skips the
    /// hooks on such a value there too (D-37). Only this read does: the
    /// registration is what the repository's files say, and no other child
    /// gains a variable by it.
    pub fn hook_events_off(&self, cwd: &Path) -> Result<Vec<HookEventOff>, Error> {
        let config = self.common_dir(cwd)?.join("config");
        let records = self.read_config_records_setting(
            cwd,
            &config,
            EVENT_READ_REGEXP,
            &self.command_config(),
        )?;
        let mut events = Vec::new();
        let mut accepts_valueless = None;
        for (event, key) in HOOK_EVENT_KEYS {
            let of_key = records.iter().rev();
            for record in of_key.filter(|record| record.key == key.as_bytes()) {
                let enabled = match record.value.as_deref() {
                    Some(value) => self.reads_as_bool(cwd, value)?,
                    None => {
                        let accepted = match accepts_valueless {
                            Some(accepted) => accepted,
                            None => {
                                let accepted = self.accepts_valueless_hook_event(cwd)?;
                                accepts_valueless = Some(accepted);
                                accepted
                            }
                        };
                        accepted.then_some(true)
                    }
                };
                let Some(enabled) = enabled else {
                    continue;
                };
                if !enabled {
                    events.push(HookEventOff {
                        event,
                        key,
                        scope: record.scope.clone(),
                        origin: record.origin.clone(),
                        file: file_of(record),
                    });
                }
                break;
            }
        }
        Ok(events)
    }

    /// Ask the hook parser itself. `git config --type=bool` accepts implicit
    /// true even on versions whose hook parser rejects it. A private repository
    /// keeps the decision independent of the user's other hook settings.
    fn accepts_valueless_hook_event(&self, cwd: &Path) -> Result<bool, Error> {
        let scratch = ScratchRepo::with_config(
            b"[hook \"probe\"]\n\tcommand = :\n\tevent = pre-push\n\
              [hook \"pre-push\"]\n\tenabled = false\n\tenabled\n",
        )?;
        let mut env = vec![
            ("GIT_CONFIG_GLOBAL".into(), "/dev/null".into()),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ("LC_ALL".into(), "C".into()),
        ];
        if let Some(path) = self.inherited_var(cwd, "PATH")? {
            env.push(("PATH".into(), path));
        }
        let git = Git::new(env);
        let args = ["hook", "list", "pre-push"];
        let output = git.run_output_within(&scratch.path, args, &[], &[], CHILD_DEADLINE)?;
        match (output.status.code(), output.stdout.as_slice()) {
            (Some(0), b"probe\n") => Ok(true),
            (Some(0), b"event-disabled\tprobe\n") => Ok(false),
            (Some(128), b"")
                if output
                    .stderr
                    .split(|&byte| byte == b'\n')
                    .any(|line| line == b"error: missing value for 'hook.pre-push.enabled'") =>
            {
                Ok(false)
            }
            (status, _) => Err(Error::GitFailed {
                argv: args.into_iter().map(OsString::from).collect(),
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// `value` as this git reads a boolean, or `None` when it is none, from one
    /// `git config --file /dev/null --type=bool --default=<value>` child, two
    /// when it is none. The value is the default of a key the empty file lacks,
    /// so no key of the user's configuration is read in its place (RR-03).
    /// git is asked because its answer is not wsx's to compute: a number goes
    /// through the C library git was built with, and a recent one reads `0b0`
    /// as zero where an older one reads no number (ER-03). git exits 128 for a
    /// value that is no boolean and for any other failure, so the same child
    /// has to read `true` before the first counts as an answer.
    fn reads_as_bool(&self, cwd: &Path, value: &[u8]) -> Result<Option<bool>, Error> {
        const KEY: &str = "wsx.boolean";
        let ask = |value: &[u8]| {
            let mut default = OsString::from("--default=");
            default.push(OsStr::from_bytes(value));
            let mut argv: Vec<OsString> = ["config", "--file", "/dev/null", "--type=bool"]
                .map(OsString::from)
                .to_vec();
            argv.extend([default, "--get".into(), KEY.into()]);
            let output = self.run_without_var(cwd, &argv, "GIT_CONFIG")?;
            match (output.status.code(), output.stdout.as_slice()) {
                (Some(0), b"true\n") => Ok(true),
                (Some(0), b"false\n") => Ok(false),
                (status, _) => Err(Error::GitFailed {
                    argv,
                    status,
                    stderr: output.stderr,
                }),
            }
        };
        match ask(value) {
            Ok(enabled) => Ok(Some(enabled)),
            Err(Error::GitFailed {
                status: Some(128), ..
            }) => ask(b"true").map(|_| None),
            Err(err) => Err(err),
        }
    }
}

// ------------------------------------------------------------ workspace keys

/// The read that classifies wsx's four workspace keys: every record of
/// them from every scope and origin git reads in the invoking directory.
/// git lowercases section and key names, so the names match lowercased.
const WORKSPACE_KEYS_REGEXP: &str = r"^wsx\.(sourcebranch|baseref|baseremote|pushremote)$";

/// Why a record of a wanted workspace key blocks a write (D-13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyConflict {
    /// The repository's own file holds the key with another value, or as
    /// git's value-less boolean form.
    OtherValue,
    /// The key is set in a scope other than `local`: global, system,
    /// worktree or command line.
    OtherScope,
    /// The key is set at scope `local` in a file that is not the
    /// repository's own config, an `include.path` file.
    OtherOrigin,
    /// The key is set more than once.
    Repeated,
}

impl KeyConflict {
    /// The conflict's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            KeyConflict::OtherValue => "other_value",
            KeyConflict::OtherScope => "other_scope",
            KeyConflict::OtherOrigin => "other_origin",
            KeyConflict::Repeated => "repeated",
        }
    }
}

/// One record of a wanted workspace key, as git printed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRecord {
    /// The key as git prints it, lowercased.
    pub key: Vec<u8>,
    /// The value: `None` for git's value-less boolean form.
    pub value: Option<Vec<u8>>,
    /// The scope `git config --show-scope` printed.
    pub scope: Vec<u8>,
    /// The origin `git config --show-origin` printed.
    pub origin: Vec<u8>,
    /// Why it blocks a write; `None` for the one record in the
    /// repository's own file that already holds the wanted value.
    pub conflict: Option<KeyConflict>,
}

/// What one write of the workspace keys found and did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeysOutcome {
    /// These keys, absent before, are now set, in the order they were asked
    /// for.
    Written(Vec<&'static str>),
    /// Every wanted key already held its value; nothing was written.
    Unchanged,
    /// These records block the write, so nothing was written.
    Conflict(Vec<KeyRecord>),
    /// The config's lock file exists: another process is changing the
    /// config, or a crashed one left the lock. Nothing was read or written.
    Locked(PathBuf),
}

/// One write of the workspace keys: the common config it judged and the
/// outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeysWrite {
    /// The repository's own config file, as the common dir names it.
    pub config: PathBuf,
    /// What was found and done.
    pub outcome: KeysOutcome,
}

/// The lock-free classification of the workspace keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyScan {
    /// Every record of a wanted key, in the order git printed them.
    pub records: Vec<KeyRecord>,
    /// The config's lock file when it existed at the time of the read.
    pub locked: Option<PathBuf>,
}

/// Whether `key` is one of the four workspace keys the classifying read
/// matches, compared lowercased as git prints keys.
fn is_workspace_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "wsx.sourcebranch" | "wsx.baseref" | "wsx.baseremote" | "wsx.pushremote"
    )
}

/// The records of `records` whose key `wanted` names, in git's order, each
/// with its conflict (D-13): a scope other than `local` is `OtherScope`; a
/// `local` record outside the repository's own file is `OtherOrigin`,
/// judged as `classify_registration` judges it; an own record with another
/// value, or git's value-less form, is `OtherValue`; and an own record with
/// the wanted value is `Repeated` when its key has any other record, else no
/// conflict. A record of a key `wanted` does not name is left out.
fn classify_workspace_records(
    records: &[ConfigRecord],
    wanted: &[(&'static str, Vec<u8>)],
) -> Vec<KeyRecord> {
    let wanted_value = |key: &[u8]| {
        wanted
            .iter()
            .find(|(name, _)| name.to_ascii_lowercase().as_bytes() == key)
            .map(|(_, value)| value)
    };
    records
        .iter()
        .filter_map(|record| {
            let value = wanted_value(&record.key)?;
            let repeated = records
                .iter()
                .filter(|other| other.key == record.key)
                .count()
                > 1;
            let conflict = if record.scope != b"local" {
                Some(KeyConflict::OtherScope)
            } else if !record.own {
                Some(KeyConflict::OtherOrigin)
            } else if record.value.as_ref() != Some(value) {
                Some(KeyConflict::OtherValue)
            } else if repeated {
                Some(KeyConflict::Repeated)
            } else {
                None
            };
            Some(KeyRecord {
                key: record.key.clone(),
                value: record.value.clone(),
                scope: record.scope.clone(),
                origin: record.origin.clone(),
                conflict,
            })
        })
        .collect()
}

/// The file git's lock for `config` protects: `config` with its symlinks
/// followed, at most five deep, a relative link resolved against its link's
/// directory, as git's lockfile does. A path that is not a symlink, or does
/// not exist, is its own target.
fn lock_target(config: &Path) -> Result<PathBuf, Error> {
    let mut path = config.to_path_buf();
    for _ in 0..5 {
        match std::fs::read_link(&path) {
            Ok(link) => {
                path = match path.parent() {
                    Some(parent) if link.is_relative() => parent.join(link),
                    _ => link,
                };
            }
            Err(err) if matches!(err.kind(), ErrorKind::InvalidInput | ErrorKind::NotFound) => {
                break;
            }
            Err(source) => {
                return Err(Error::Io {
                    what: format!("read the link {}", path.display()),
                    source,
                });
            }
        }
    }
    Ok(path)
}

/// `path` with `suffix` appended to its last component.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// The config lock this run created: removed on drop if the path still
/// names our file. The open file keeps its identity alive through cleanup.
struct OwnedLock {
    path: PathBuf,
    _file: std::fs::File,
    identity: (u64, u64),
}

impl OwnedLock {
    /// Creates `path` exclusively, as git creates its lock; `None` when it
    /// already exists.
    fn acquire(path: &Path) -> Result<Option<OwnedLock>, Error> {
        let io = |source| Error::Io {
            what: format!("create the config lock {}", path.display()),
            source,
        };
        let file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
        {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::AlreadyExists => return Ok(None),
            Err(source) => return Err(io(source)),
        };
        let metadata = file.metadata().map_err(io)?;
        Ok(Some(OwnedLock {
            path: path.to_path_buf(),
            _file: file,
            identity: (metadata.dev(), metadata.ino()),
        }))
    }

    fn still_owned(&self) -> std::io::Result<bool> {
        let metadata = std::fs::symlink_metadata(&self.path)?;
        Ok((metadata.dev(), metadata.ino()) == self.identity)
    }

    fn verify_owned(&self) -> Result<(), Error> {
        let owned = self.still_owned().map_err(|source| Error::Io {
            what: format!("verify ownership of {}", self.path.display()),
            source,
        })?;
        if !owned {
            return Err(Error::Io {
                what: format!("publish with {}", self.path.display()),
                source: std::io::Error::other("the config lock was replaced"),
            });
        }
        Ok(())
    }
}

impl Drop for OwnedLock {
    fn drop(&mut self) {
        if self.still_owned().unwrap_or(false) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// The copy Git edits, in an owner-only directory on the target filesystem.
struct Candidate {
    directory: PathBuf,
    path: PathBuf,
}

impl Candidate {
    /// The argv of a git edit of this candidate, before its key: the
    /// candidate file alone, includes off.
    fn edit_argv(&self) -> Vec<OsString> {
        vec![
            "config".into(),
            "--file".into(),
            self.path.clone().into_os_string(),
            "--no-includes".into(),
        ]
    }

    /// Creates the candidate holding `bytes`.
    fn create(target: &Path, bytes: &[u8]) -> Result<Candidate, Error> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let directory = with_suffix(
            target,
            &format!(".wsx-candidate-{}-{nanos}", std::process::id()),
        );
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .map_err(|source| Error::Io {
                what: format!("create the candidate directory {}", directory.display()),
                source,
            })?;
        let candidate = Candidate {
            path: directory.join("config"),
            directory,
        };
        // The caller's umask can mask even the owner's search permission.
        std::fs::set_permissions(&candidate.directory, std::fs::Permissions::from_mode(0o700))
            .map_err(|source| Error::Io {
                what: format!("set the mode of {}", candidate.directory.display()),
                source,
            })?;
        let io = |source| Error::Io {
            what: format!("write the candidate {}", candidate.path.display()),
            source,
        };
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&candidate.path)
            .map_err(io)?;
        file.write_all(bytes).map_err(io)?;
        Ok(candidate)
    }

    fn publish(&self, mode: Option<u32>, target: &Path, lock: &OwnedLock) -> Result<(), Error> {
        let io = |operation: &str, source| Error::Io {
            what: format!("{operation} the candidate {}", self.path.display()),
            source,
        };
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&self.path)
            .map_err(|source| io("open", source))?;
        if let Some(mode) = mode {
            file.set_permissions(std::fs::Permissions::from_mode(mode))
                .map_err(|source| io("set the mode of", source))?;
        }
        file.sync_all().map_err(|source| io("sync", source))?;
        lock.verify_owned()?;
        std::fs::rename(&self.path, target).map_err(|source| Error::Io {
            what: format!("rename {} to {}", self.path.display(), target.display()),
            source,
        })
    }
}

impl Drop for Candidate {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_file(with_suffix(&self.path, ".lock"));
        let _ = std::fs::remove_dir(&self.directory);
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::process::Output;
    use std::time::{Duration, Instant};

    use gix::bstr::ByteSlice;

    use super::super::Error;
    use super::super::spawn::Git;
    use super::super::testing::{self, Env, Scratch, T0, commit_all, git_ok, write};
    use super::{
        ConfigRead, HOOK_EVENT_KEYS, HookChange, HookConflict, HookConflicts, HookEventOff,
        HookFile, HookRecord, HookSection, KeyConflict, KeyRecord, KeyScan, KeysOutcome,
        RegistrationOutcome, RegistrationState, Repo, parse_config_z,
    };

    /// The key every test here reads.
    const KEY: &str = "wsx.sourceBranch";

    /// The variable a parent hands `count_child` and `remote_child`: the
    /// directory it discovers from.
    const START_VAR: &str = "WSX_TEST_START";

    /// The variable a parent hands `remote_child`: the remote name it asks
    /// `defines_remote` about.
    const REMOTE_VAR: &str = "WSX_TEST_REMOTE";

    /// The full libtest path of a child half in this module.
    fn child_path(name: &str) -> String {
        format!("git::config::tests::{name}")
    }

    /// A one-commit repository at `<root>/<name>` on `main`, canonical.
    fn one_commit_repo(scratch: &Scratch, name: &str) -> PathBuf {
        let dir = scratch.root.join(name);
        std::fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("create {name}: {err}"));
        git_ok(scratch, &dir, ["init", "-q", "-b", "main"]).unwrap_or_else(|err| panic!("{err}"));
        write(&dir.join("a.txt"), b"a\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(scratch, &dir, name, T0).unwrap_or_else(|err| panic!("{err}"));
        dir.canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {name}: {err}"))
    }

    /// Appends `text` to `<repo>/.git/config`.
    fn append_config(repo: &Path, text: &[u8]) {
        let path = repo.join(".git/config");
        let mut config =
            std::fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
        config.extend_from_slice(text);
        write(&path, &config).unwrap_or_else(|err| panic!("{err}"));
    }

    /// git in `repo` with the scratch environment, panicking only when git
    /// cannot be started.
    fn git(scratch: &Scratch, repo: &Path, args: &[&str]) -> Output {
        testing::git(scratch, repo, args).unwrap_or_else(|err| panic!("{err}"))
    }

    /// The values a `git config --get` or `--get-all` run printed, one per
    /// line, after checking it exited 0.
    fn printed_values(what: &str, output: &Output) -> Vec<Vec<u8>> {
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            testing::failed_run(what, output)
        );
        let stdout = output
            .stdout
            .strip_suffix(b"\n")
            .unwrap_or_else(|| panic!("{what} printed no newline: {:?}", output.stdout));
        stdout
            .split(|byte| *byte == b'\n')
            .map(<[u8]>::to_vec)
            .collect()
    }

    /// Asserts `git config <args>` exits 1, git's answer for a key it does
    /// not find.
    fn assert_git_finds_nothing(scratch: &Scratch, repo: &Path, args: &[&str]) {
        let output = git(scratch, repo, args);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{}",
            testing::failed_run(&format!("git {}", args.join(" ")), &output)
        );
    }

    /// `Repo::read_config` on a fresh `Repo::discover(repo)`, with a helper
    /// whose children see the scratch environment; fails the test on `Err`.
    fn read_of(scratch: &Scratch, repo: &Path) -> ConfigRead {
        let found =
            Repo::discover(repo).unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        found
            .read_config(&Git::for_repo(scratch.env.clone(), &found))
            .unwrap_or_else(|err| panic!("read_config {}: {err}", repo.display()))
    }

    /// The values of `key` that `read_of(scratch, repo)` holds.
    fn local_values(scratch: &Scratch, repo: &Path, key: &str) -> Vec<Vec<u8>> {
        read_of(scratch, repo).values(key)
    }

    /// The scope and origin lines `git config --show-scope --show-origin
    /// --get-all KEY` prints with includes followed: the control that git
    /// itself sees the value the read leaves out.
    fn git_sees(scratch: &Scratch, repo: &Path) -> String {
        let all = git(
            scratch,
            repo,
            &["config", "--show-scope", "--show-origin", "--get-all", KEY],
        );
        assert_eq!(
            all.status.code(),
            Some(0),
            "{}",
            testing::failed_run("git config --show-scope --get-all", &all)
        );
        String::from_utf8_lossy(&all.stdout).into_owned()
    }

    /// The scratch environment plus `START_VAR=<repo>`.
    fn child_env(scratch: &Scratch, repo: &Path) -> Env {
        let mut env = scratch.env.clone();
        env.push((START_VAR.into(), repo.into()));
        env
    }

    /// Runs `count_child` with `env` and returns its `count` marker,
    /// failing with the child's output when it printed `error`.
    fn child_count(scratch: &Scratch, env: &Env) -> String {
        let child = testing::reexec(&child_path("count_child"), env, &scratch.root, b"")
            .unwrap_or_else(|err| panic!("{err}"));
        testing::marker(&child, "count").unwrap_or_else(|err| panic!("{err}"))
    }

    /// A value in an `include.path` file is not this repository's own config:
    /// `git config --local` sees it only with `--includes`, and a tracked
    /// include would be read live from whatever branch is checked out.
    #[test]
    fn included_key_is_not_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-include").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        write(
            &repo.join(".git/extra.conf"),
            b"[wsx]\n\tsourceBranch = workspace/dev\n",
        )
        .unwrap_or_else(|err| panic!("{err}"));
        append_config(&repo, b"[include]\n\tpath = extra.conf\n");

        let included = git(
            &scratch,
            &repo,
            &["config", "--local", "--includes", "--get", KEY],
        );
        assert_eq!(
            printed_values("git config --local --includes --get", &included),
            [b"workspace/dev".to_vec()]
        );
        assert_git_finds_nothing(&scratch, &repo, &["config", "--local", "--get", KEY]);
        assert_eq!(
            git_sees(&scratch, &repo),
            "local\tfile:.git/extra.conf\tworkspace/dev\n",
            "git does not list the included value, so this test shows nothing"
        );
        assert_eq!(local_values(&scratch, &repo, KEY), Vec::<Vec<u8>>::new());
    }

    /// A value in global config does not configure the repository: plain
    /// `git config --get` returns it, `--local --get` does not, and a child
    /// with the scratch environment does not read it.
    #[test]
    fn global_key_is_not_read() {
        let scratch = Scratch::new("config-global").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let global = scratch.home.join(".gitconfig");
        let mut config = std::fs::read(&global).expect("read the scratch global config");
        config.extend_from_slice(b"[wsx]\n\tsourceBranch = workspace/dev\n");
        write(&global, &config).expect("append wsx.sourceBranch");

        let plain = git(&scratch, &repo, &["config", "--get", KEY]);
        assert_eq!(
            printed_values("git config --get", &plain),
            [b"workspace/dev".to_vec()]
        );
        assert_git_finds_nothing(&scratch, &repo, &["config", "--local", "--get", KEY]);
        assert_eq!(child_count(&scratch, &child_env(&scratch, &repo)), "0");
    }

    /// The control for the child: the same child returns a value set in the
    /// repository's own config.
    #[test]
    fn local_key_is_read_by_the_same_child() {
        let scratch = Scratch::new("config-local-child").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(&scratch, &repo, ["config", KEY, "workspace/dev"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(child_count(&scratch, &child_env(&scratch, &repo)), "1");
    }

    /// A value in the worktree's `config.worktree` is not the repository's
    /// own config file: plain `git config --get` returns it, `--local --get`
    /// does not.
    #[test]
    fn worktree_config_key_is_not_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-worktree").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        for args in [
            ["config", "core.repositoryformatversion", "1"].as_slice(),
            &["config", "extensions.worktreeConfig", "true"],
            &["config", "--worktree", KEY, "workspace/dev"],
        ] {
            git_ok(&scratch, &repo, args).unwrap_or_else(|err| panic!("{err}"));
        }

        let plain = git(&scratch, &repo, &["config", "--get", KEY]);
        assert_eq!(
            printed_values("git config --get", &plain),
            [b"workspace/dev".to_vec()]
        );
        assert_git_finds_nothing(&scratch, &repo, &["config", "--local", "--get", KEY]);
        assert_eq!(
            git_sees(&scratch, &repo),
            "worktree\tfile:.git/config.worktree\tworkspace/dev\n",
            "git does not list the config.worktree value, so this test shows nothing"
        );
        assert_eq!(local_values(&scratch, &repo, KEY), Vec::<Vec<u8>>::new());
    }

    /// A value given through `GIT_CONFIG_COUNT` is not the repository's own
    /// config: git returns it under that environment, and a child with the
    /// same environment does not read it.
    #[test]
    fn command_line_config_key_is_not_read() {
        let scratch = Scratch::new("config-env").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let mut env = child_env(&scratch, &repo);
        env.push(("GIT_CONFIG_COUNT".into(), "1".into()));
        env.push(("GIT_CONFIG_KEY_0".into(), KEY.into()));
        env.push(("GIT_CONFIG_VALUE_0".into(), "workspace/dev".into()));

        let plain = testing::git_in_env(&env, &repo, ["config", "--get", KEY])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            printed_values("git config --get under GIT_CONFIG_COUNT", &plain),
            [b"workspace/dev".to_vec()]
        );
        assert_eq!(child_count(&scratch, &env), "0");
    }

    /// A value given through `GIT_CONFIG_PARAMETERS`, as `git -c` writes it, is
    /// not the repository's own config: git returns it under that variable,
    /// and `read_config` with the same variable on its child does not keep it.
    #[test]
    fn command_line_parameters_key_is_not_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-parameters").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let mut env = scratch.env.clone();
        env.push((
            "GIT_CONFIG_PARAMETERS".into(),
            "'wsx.pushRemote'='upstream'".into(),
        ));

        let plain = testing::git_in_env(&env, &repo, ["config", "--get", "wsx.pushRemote"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            printed_values("git config --get under GIT_CONFIG_PARAMETERS", &plain),
            [b"upstream".to_vec()]
        );
        let found = Repo::discover(&repo).unwrap_or_else(|err| panic!("{err}"));
        let read = found
            .read_config(&Git::for_repo(env, &found))
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(read.values("wsx.pushRemote"), Vec::<Vec<u8>>::new());
    }

    /// `one_commit_repo` with the remote `origin` at `/srv/origin.git`.
    fn repo_with_origin(scratch: &Scratch) -> PathBuf {
        let repo = one_commit_repo(scratch, "repo");
        git_ok(
            scratch,
            &repo,
            ["remote", "add", "origin", "/srv/origin.git"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        repo
    }

    /// `Repo::push_urls` for `origin` on a fresh discovery of `repo`, with
    /// a helper whose children see `env`; fails the test on Err.
    fn origin_push_urls(env: &Env, repo: &Path) -> Vec<Vec<u8>> {
        let found = Repo::discover(repo).unwrap_or_else(|err| panic!("{err}"));
        found
            .push_urls(&Git::for_repo(env.clone(), &found), b"origin")
            .unwrap_or_else(|err| panic!("push_urls: {err}"))
    }

    /// What plain `git remote get-url --push --all origin` prints under `env`:
    /// the control that the variable under test changes git's answer.
    fn plain_push_urls(env: &Env, repo: &Path) -> Vec<Vec<u8>> {
        let output = testing::git_in_env(
            env,
            repo,
            ["remote", "get-url", "--push", "--all", "origin"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        printed_values("git remote get-url --push --all origin", &output)
    }

    /// Every saved `pushurl`, in config order; with none, the remote's `url`.
    #[test]
    fn push_urls_lists_every_saved_push_url() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("push-urls").expect("scratch");
        let repo = repo_with_origin(&scratch);
        assert_eq!(
            origin_push_urls(&scratch.env, &repo),
            [b"/srv/origin.git".to_vec()]
        );
        for url in ["/srv/a.git", "/srv/b.git"] {
            git_ok(
                &scratch,
                &repo,
                ["config", "--local", "--add", "remote.origin.pushurl", url],
            )
            .unwrap_or_else(|err| panic!("{err}"));
        }
        assert_eq!(
            origin_push_urls(&scratch.env, &repo),
            [b"/srv/a.git".to_vec(), b"/srv/b.git".to_vec()]
        );
    }

    /// A one-off `git -c remote.origin.pushurl=...` changes git's push URL but
    /// not the saved ones `push_urls` reads.
    #[test]
    fn push_urls_ignore_config_parameters() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("push-urls-parameters").expect("scratch");
        let repo = repo_with_origin(&scratch);
        let mut env = scratch.env.clone();
        env.push((
            "GIT_CONFIG_PARAMETERS".into(),
            "'remote.origin.pushurl'='/srv/other.git'".into(),
        ));
        assert_eq!(plain_push_urls(&env, &repo), [b"/srv/other.git".to_vec()]);
        assert_eq!(origin_push_urls(&env, &repo), [b"/srv/origin.git".to_vec()]);
    }

    /// The same for `GIT_CONFIG_COUNT` and its key and value pair.
    #[test]
    fn push_urls_ignore_config_count() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("push-urls-count").expect("scratch");
        let repo = repo_with_origin(&scratch);
        let mut env = scratch.env.clone();
        env.push(("GIT_CONFIG_COUNT".into(), "1".into()));
        env.push(("GIT_CONFIG_KEY_0".into(), "remote.origin.pushurl".into()));
        env.push(("GIT_CONFIG_VALUE_0".into(), "/srv/other.git".into()));
        assert_eq!(plain_push_urls(&env, &repo), [b"/srv/other.git".to_vec()]);
        assert_eq!(origin_push_urls(&env, &repo), [b"/srv/origin.git".to_vec()]);
    }

    /// A linked worktree reads the common dir's `config`, the file every
    /// worktree of the repository shares, as `git config --local` does there.
    #[test]
    fn linked_worktree_reads_the_common_config() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-linked").expect("scratch");
        let trees = testing::linked_worktrees(&scratch).unwrap_or_else(|err| panic!("{err}"));
        git_ok(&scratch, &trees.main, ["config", KEY, "workspace/dev"])
            .unwrap_or_else(|err| panic!("{err}"));

        let from_wt1 = git(&scratch, &trees.wt1, &["config", "--local", "--get", KEY]);
        let git_values = printed_values("git -C wt1 config --local --get", &from_wt1);
        assert_eq!(git_values, [b"workspace/dev".to_vec()]);
        assert_eq!(local_values(&scratch, &trees.wt1, KEY), git_values);
    }

    /// Every value of a repeated key, in file order, as `--get-all` prints
    /// them, so the model can tell a repeated key from a single one.
    #[test]
    fn repeated_key_returns_every_value() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-repeated").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        for value in ["workspace/a", "workspace/b"] {
            git_ok(&scratch, &repo, ["config", "--local", "--add", KEY, value])
                .unwrap_or_else(|err| panic!("{err}"));
        }

        let all = git(&scratch, &repo, &["config", "--local", "--get-all", KEY]);
        let git_values = printed_values("git config --local --get-all", &all);
        assert_eq!(
            git_values,
            [b"workspace/a".to_vec(), b"workspace/b".to_vec()]
        );
        assert_eq!(local_values(&scratch, &repo, KEY), git_values);
    }

    /// The same for a key set once in each of two `[wsx]` sections.
    #[test]
    fn key_repeated_across_sections_returns_both() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-sections").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(
            &repo,
            b"[wsx]\n\tsourceBranch = workspace/a\n[wsx]\n\tsourceBranch = workspace/b\n",
        );

        let all = git(&scratch, &repo, &["config", "--local", "--get-all", KEY]);
        let git_values = printed_values("git config --local --get-all", &all);
        assert_eq!(
            git_values,
            [b"workspace/a".to_vec(), b"workspace/b".to_vec()]
        );
        assert_eq!(local_values(&scratch, &repo, KEY), git_values);
    }

    /// A key line with no `=` is one empty value, as git prints it, not an
    /// absent key.
    #[test]
    fn key_without_a_value_reads_as_one_empty_value() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-no-value").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[wsx]\n\tsourceBranch\n");

        let get = git(&scratch, &repo, &["config", "--local", "--get", KEY]);
        assert_eq!(
            get.stdout,
            b"\n",
            "{}",
            testing::failed_run("git config", &get)
        );
        let git_values = printed_values("git config --local --get", &get);
        assert_eq!(git_values, [Vec::<u8>::new()]);
        assert_eq!(local_values(&scratch, &repo, KEY), git_values);
    }

    /// An unset key reads as no values, as git's exit 1 says.
    #[test]
    fn absent_key_reads_as_no_values() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-absent").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        assert_git_finds_nothing(&scratch, &repo, &["config", "--local", "--get", KEY]);
        assert_eq!(local_values(&scratch, &repo, KEY), Vec::<Vec<u8>>::new());
    }

    /// Quotes and comments are read as git reads them: a quoted `#` is part
    /// of the value, an unquoted one starts a comment.
    #[test]
    fn value_is_normalised_as_git_does() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-normalised").expect("scratch");
        for (name, line, expected) in [
            (
                "quoted",
                b"\tsourceBranch = \"a b # c\"\n".as_slice(),
                b"a b # c".as_slice(),
            ),
            ("comment", b"\tsourceBranch = v # comment\n", b"v"),
        ] {
            let repo = one_commit_repo(&scratch, name);
            let mut text = b"[wsx]\n".to_vec();
            text.extend_from_slice(line);
            append_config(&repo, &text);

            let get = git(&scratch, &repo, &["config", "--local", "--get", KEY]);
            let git_values = printed_values("git config --local --get", &get);
            assert_eq!(git_values, [expected.to_vec()], "{name}");
            assert_eq!(local_values(&scratch, &repo, KEY), git_values, "{name}");
        }
    }

    /// A value that is not UTF-8 comes back as git prints it, byte for byte.
    #[test]
    fn non_utf8_value_is_returned_raw() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-non-utf8").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[wsx]\n\tsourceBranch = caf\xe9\n");

        let get = git(&scratch, &repo, &["config", "--local", "--get", KEY]);
        let git_values = printed_values("git config --local --get", &get);
        assert_eq!(git_values, [b"caf\xe9".to_vec()]);
        assert_eq!(local_values(&scratch, &repo, KEY), git_values);
    }

    /// `[wsx "sub"] sourceBranch` is the key `wsx.sub.sourceBranch`, not
    /// `wsx.sourceBranch`: git reads the subsection key under its own name,
    /// and the read does not take it for `wsx.sourceBranch`.
    #[test]
    fn subsection_key_is_not_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-subsection").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[wsx \"sub\"]\n\tsourceBranch = x\n");

        assert_git_finds_nothing(&scratch, &repo, &["config", "--local", "--get", KEY]);
        let sub = git(
            &scratch,
            &repo,
            &["config", "--local", "--get", "wsx.sub.sourceBranch"],
        );
        let git_values = printed_values("git config --local --get wsx.sub.sourceBranch", &sub);
        assert_eq!(
            git_values,
            [b"x".to_vec()],
            "git does not read the subsection key, so this test shows nothing"
        );
        assert_eq!(local_values(&scratch, &repo, KEY), Vec::<Vec<u8>>::new());
    }

    /// Asserts `git <args>` in `repo` exits `code`.
    fn assert_git_exits(scratch: &Scratch, repo: &Path, args: &[&str], code: i32) {
        let output = git(scratch, repo, args);
        assert_eq!(
            output.status.code(),
            Some(code),
            "{}",
            testing::failed_run(&format!("git {}", args.join(" ")), &output)
        );
    }

    /// The names `git remote` lists in `repo`.
    fn git_remotes(scratch: &Scratch, repo: &Path) -> Vec<Vec<u8>> {
        let output = git(scratch, repo, &["remote"]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            testing::failed_run("git remote", &output)
        );
        output
            .stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(<[u8]>::to_vec)
            .collect()
    }

    /// Whether `read_of(scratch, repo)` defines the remote `name`.
    fn configured(scratch: &Scratch, repo: &Path, name: &[u8]) -> bool {
        read_of(scratch, repo).defines_remote(name)
    }

    /// The scope lines `git config --show-scope --get-regexp` prints for
    /// the keys of the remote `name`, with includes followed: the control
    /// that git itself sees a section the read must count or drop.
    fn git_remote_keys(scratch: &Scratch, repo: &Path, name: &str) -> String {
        let pattern = format!("^remote\\.{name}\\.");
        let keys = git(
            scratch,
            repo,
            &["config", "--show-scope", "--get-regexp", &pattern],
        );
        String::from_utf8_lossy(&keys.stdout).into_owned()
    }

    /// Runs `remote_child` on `repo` for the remote `name` with the scratch
    /// environment and returns its `configured` marker.
    fn child_configured(scratch: &Scratch, repo: &Path, name: &str) -> String {
        let mut env = child_env(scratch, repo);
        env.push((REMOTE_VAR.into(), name.into()));
        let child = testing::reexec(&child_path("remote_child"), &env, &scratch.root, b"")
            .unwrap_or_else(|err| panic!("{err}"));
        testing::marker(&child, "configured").unwrap_or_else(|err| panic!("{err}"))
    }

    /// A remote section in global config is not a remote of this
    /// repository: `git remote` lists it, but `git remote add` treats the
    /// name as free, and a child with the scratch environment does not count
    /// it. The child then counts the section `git remote add` wrote, the
    /// control that it can answer `true` for the same name.
    #[test]
    fn global_remote_section_is_not_a_remote() {
        let scratch = Scratch::new("config-remote-global").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let global = scratch.home.join(".gitconfig");
        let mut config = std::fs::read(&global).expect("read the scratch global config");
        config.extend_from_slice(b"[remote \"x\"]\n\tprune = true\n");
        write(&global, &config).expect("append remote.x.prune");

        assert!(
            git_remotes(&scratch, &repo).contains(&b"x".to_vec()),
            "git remote does not list the global section, so this test shows nothing"
        );
        assert_eq!(child_configured(&scratch, &repo, "x"), "false");
        // Last: it writes the repository's config.
        assert_git_exits(&scratch, &repo, &["remote", "add", "x", "/y"], 0);
        assert_eq!(child_configured(&scratch, &repo, "x"), "true");
    }

    /// A local `[remote "empty"]` with no keys is not a remote: git prints no
    /// key for it and `git remote add` treats the name as free. Once that
    /// `git remote add` gives the section keys, the read defines it.
    #[test]
    fn keyless_local_remote_section_is_not_a_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-remote-keyless").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[remote \"empty\"]\n");

        assert_eq!(git_remote_keys(&scratch, &repo, "empty"), "");
        assert!(
            !configured(&scratch, &repo, b"empty"),
            "read_config counts a local remote section with no keys"
        );
        // Last: it writes the repository's config.
        assert_git_exits(&scratch, &repo, &["remote", "add", "empty", "/y"], 0);
        assert!(
            configured(&scratch, &repo, b"empty"),
            "control: git remote add gave the section a key but read_config defines no empty"
        );
    }

    /// A remote `git remote add` wrote is a remote, and a second
    /// `git remote add` of the name refuses with exit 3.
    #[test]
    fn local_remote_is_a_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-remote-local").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(&scratch, &repo, ["remote", "add", "origin", "/x"])
            .unwrap_or_else(|err| panic!("{err}"));

        assert!(configured(&scratch, &repo, b"origin"));
        assert_git_exits(&scratch, &repo, &["remote", "add", "origin", "/y"], 3);
    }

    /// A local remote section with a key but no `url` is a remote, and
    /// `git remote` lists it.
    #[test]
    fn local_remote_without_a_url_is_a_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-remote-no-url").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[remote \"bare\"]\n\tprune = true\n");

        assert!(configured(&scratch, &repo, b"bare"));
        assert!(
            git_remotes(&scratch, &repo).contains(&b"bare".to_vec()),
            "git remote does not list the section"
        );
    }

    /// A remote section from an `include.path` file is a remote:
    /// `git remote add` refuses the name with exit 3, though
    /// `git config --local` without `--includes` does not see its url.
    #[test]
    fn included_remote_is_a_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-remote-include").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        write(
            &repo.join(".git/extra.conf"),
            b"[remote \"inc\"]\n\turl = /x\n",
        )
        .unwrap_or_else(|err| panic!("{err}"));
        append_config(&repo, b"[include]\n\tpath = extra.conf\n");

        assert_git_finds_nothing(
            &scratch,
            &repo,
            &["config", "--local", "--get", "remote.inc.url"],
        );
        assert_eq!(
            git_remote_keys(&scratch, &repo, "inc"),
            "local\tremote.inc.url /x\n"
        );
        assert!(configured(&scratch, &repo, b"inc"));
        assert_git_exits(&scratch, &repo, &["remote", "add", "inc", "/y"], 3);
    }

    /// A remote section in `config.worktree` is a remote: `git remote add`
    /// refuses the name with exit 3.
    #[test]
    fn worktree_config_remote_is_a_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-remote-worktree").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        for args in [
            ["config", "core.repositoryformatversion", "1"].as_slice(),
            &["config", "extensions.worktreeConfig", "true"],
            &["config", "--worktree", "remote.wt.url", "/x"],
        ] {
            git_ok(&scratch, &repo, args).unwrap_or_else(|err| panic!("{err}"));
        }

        assert_git_finds_nothing(
            &scratch,
            &repo,
            &["config", "--local", "--get", "remote.wt.url"],
        );
        assert_eq!(
            git_remote_keys(&scratch, &repo, "wt"),
            "worktree\tremote.wt.url /x\n"
        );
        assert!(configured(&scratch, &repo, b"wt"));
        assert_git_exits(&scratch, &repo, &["remote", "add", "wt", "/y"], 3);
    }

    /// A name no section defines is not a remote, in a repository that has
    /// another remote, which is.
    #[test]
    fn undefined_remote_is_not_a_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-remote-undefined").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(&scratch, &repo, ["remote", "add", "origin", "/x"])
            .unwrap_or_else(|err| panic!("{err}"));

        assert!(!configured(&scratch, &repo, b"nope"));
        assert!(configured(&scratch, &repo, b"origin"), "the control remote");
    }

    /// One `-z` record: scope, origin and entry, each ended by NUL.
    fn record(scope: &[u8], origin: &[u8], entry: &[u8]) -> Vec<u8> {
        [scope, b"\0", origin, b"\0", entry, b"\0"].concat()
    }

    /// `file:<path>`, the origin git prints for a config file.
    fn file_origin(path: &Path) -> Vec<u8> {
        [b"file:".as_slice(), path.as_os_str().as_bytes()].concat()
    }

    /// `parse_config_z` of `stdout` as read from `repo`, whose own config
    /// is `<repo>/.git/config`.
    fn parsed(repo: &Path, stdout: &[u8]) -> Result<ConfigRead, String> {
        let own = repo
            .join(".git/config")
            .canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}/.git/config: {err}", repo.display()));
        parse_config_z(stdout, repo, Some(&own))
    }

    /// `parsed`, failing the test on `Err`.
    fn parsed_ok(repo: &Path, stdout: &[u8]) -> ConfigRead {
        parsed(repo, stdout).unwrap_or_else(|err| panic!("parse_config_z: {err}"))
    }

    /// A `wsx` key counts only from the repository's own file at scope
    /// `local`; a remote counts from any `local` or `worktree` record,
    /// included files too, and never from global config.
    #[test]
    fn parse_config_z_keeps_only_the_own_local_file() {
        let scratch = Scratch::new("config-parse-own").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let inc = repo.join("inc.conf");
        write(&inc, b"").unwrap_or_else(|err| panic!("{err}"));
        let inc = file_origin(&inc);
        let global = file_origin(&scratch.home.join(".gitconfig"));
        let own: &[u8] = b"file:.git/config";
        let worktree: &[u8] = b"file:.git/config.worktree";
        let stdout = [
            record(b"local", own, b"wsx.sourcebranch\ndev"),
            record(b"local", &inc, b"wsx.sourcebranch\ninc"),
            record(b"worktree", worktree, b"wsx.sourcebranch\nwt"),
            record(b"global", &global, b"wsx.sourcebranch\ng"),
            record(b"command", b"command line:", b"wsx.sourcebranch\nc"),
            record(b"local", own, b"remote.origin.url\nu"),
            record(b"worktree", worktree, b"remote.wt.url\nu"),
            record(b"local", &inc, b"remote.inc.url\nu"),
            record(b"global", &global, b"remote.g.url\nu"),
        ]
        .concat();

        let read = parsed_ok(&repo, &stdout);
        assert_eq!(read.values(KEY), [b"dev".to_vec()]);
        assert_eq!(
            [b"origin".as_slice(), b"wt", b"inc", b"g"].map(|name| read.defines_remote(name)),
            [true, true, true, false]
        );
    }

    /// A key printed with no LF (`key` with no `=`) and one printed as
    /// `key LF` (`key =`) are each one empty value.
    #[test]
    fn parse_config_z_bare_key_is_one_empty_value() {
        let scratch = Scratch::new("config-parse-bare").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        for entry in [b"wsx.sourcebranch".as_slice(), b"wsx.sourcebranch\n"] {
            let stdout = record(b"local", b"file:.git/config", entry);
            assert_eq!(
                parsed_ok(&repo, &stdout).values(KEY),
                [Vec::<u8>::new()],
                "{}",
                entry.escape_ascii()
            );
        }
    }

    /// Output that stops inside a record is refused, never read as fewer
    /// keys.
    #[test]
    fn parse_config_z_refuses_a_truncated_record() {
        let scratch = Scratch::new("config-parse-truncated").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let mut stdout = record(b"local", b"file:.git/config", b"wsx.sourcebranch\ndev");
        stdout.extend_from_slice(b"local\0file:.git/config\0");

        match parsed(&repo, &stdout) {
            Err(problem) => assert!(
                problem.contains("record 2") && problem.contains("ends after its origin"),
                "the problem does not name the incomplete record: {problem}"
            ),
            other => panic!("expected Err for a truncated record, got {other:?}"),
        }
    }

    /// A remote name is everything between `remote.` and the last dot, so it
    /// may hold dots; a two-part `remote.*` key names no remote.
    #[test]
    fn parse_config_z_names_a_remote_up_to_the_last_dot() {
        let scratch = Scratch::new("config-parse-dots").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let stdout = [
            record(b"local", b"file:.git/config", b"remote.a.b.url\nu"),
            record(b"local", b"file:.git/config", b"remote.pushdefault\nx"),
        ]
        .concat();

        let read = parsed_ok(&repo, &stdout);
        assert!(read.defines_remote(b"a.b"));
        assert!(!read.defines_remote(b"a"));
        assert!(!read.defines_remote(b"pushdefault"));
        assert!(!read.defines_remote(b""));
    }

    /// A scope git never prints is refused, never read as a record of
    /// another scope and dropped.
    #[test]
    fn parse_config_z_refuses_a_scope_git_does_not_print() {
        let scratch = Scratch::new("config-parse-scope").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let control = record(b"local", b"file:.git/config", b"wsx.sourcebranch\ndev");
        assert_eq!(
            parsed_ok(&repo, &control).values(KEY),
            [b"dev".to_vec()],
            "control: the same record at scope local is read"
        );

        let stdout = record(b"LOCAL", b"file:.git/config", b"wsx.sourcebranch\ndev");
        match parsed(&repo, &stdout) {
            Err(problem) => assert!(
                problem.contains("record 1") && problem.contains("scope"),
                "the problem does not name the record's scope: {problem}"
            ),
            other => panic!("expected Err for scope LOCAL, got {other:?}"),
        }
    }

    /// A `wsx` key at scope `local` whose origin is not a file that can be
    /// resolved is refused, never dropped as a key from another file.
    #[test]
    fn parse_config_z_refuses_a_local_key_whose_origin_cannot_be_resolved() {
        let scratch = Scratch::new("config-parse-origin").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let missing = file_origin(&scratch.root.join("definitely/missing/config"));
        for origin in [missing.as_slice(), b"blob:deadbeef"] {
            let stdout = record(b"local", origin, b"wsx.sourcebranch\ndev");
            match parsed(&repo, &stdout) {
                Err(problem) => assert!(
                    problem.contains("record 1") && problem.contains("origin"),
                    "the problem does not name the record's origin: {problem}"
                ),
                other => panic!(
                    "expected Err for origin {}, got {other:?}",
                    origin.escape_ascii()
                ),
            }
        }
    }

    /// The `--get-regexp` the read runs, for the git-side assertions.
    const REGEXP_ARGS: [&str; 3] = ["config", "--get-regexp", "^(wsx|remote)\\."];

    /// git's exit 1 for "no key matched" is an empty read, not a failure; a
    /// remote set afterwards on the same `Repo` is seen by the next read.
    #[test]
    fn config_read_with_no_keys_is_empty() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-read-empty").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        assert_git_exits(&scratch, &repo, &REGEXP_ARGS, 1);
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let helper = Git::for_repo(scratch.env.clone(), &found);

        let read = found
            .read_config(&helper)
            .unwrap_or_else(|err| panic!("read_config: {err}"));
        assert_eq!(read.values(KEY), Vec::<Vec<u8>>::new());
        assert!(!read.defines_remote(b"origin"));

        let elsewhere = scratch.root.join("elsewhere");
        git_ok(
            &scratch,
            &repo,
            [
                OsStr::new("config"),
                OsStr::new("remote.origin.url"),
                elsewhere.as_os_str(),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let listed = git(&scratch, &repo, &REGEXP_ARGS);
        assert_eq!(
            listed.status.code(),
            Some(0),
            "{}",
            testing::failed_run("git config --get-regexp", &listed)
        );
        assert!(
            listed.stdout.starts_with(b"remote.origin.url "),
            "git config --get-regexp printed {:?}",
            listed.stdout.as_bstr()
        );
        let read = found
            .read_config(&helper)
            .unwrap_or_else(|err| panic!("read_config: {err}"));
        assert!(
            read.defines_remote(b"origin"),
            "control: git lists remote.origin.url but read_config defines no origin"
        );
    }

    /// Only git's exit 1 with nothing on stderr means no key matched; an exit
    /// 1 that prints an error fails the read with git's own failure.
    #[test]
    fn config_read_exit_1_with_an_error_is_a_failure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-read-exit-1-error").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let body = format!(
            "if [ \"$1\" = config ]; then echo 'error: cannot read config' >&2; exit 1; fi\nexec {} \"$@\"",
            testing::sh_quote(&testing::real_git())
        );
        let helper = Git::for_repo(testing::fake_git(&scratch, &body), &found);

        match found.read_config(&helper) {
            Err(Error::GitFailed {
                status: Some(1),
                stderr,
                ..
            }) => assert_eq!(
                stderr.as_bstr(),
                "error: cannot read config\n".as_bytes().as_bstr()
            ),
            Err(other) => panic!("expected GitFailed with exit 1, got {other:?}"),
            Ok(_) => panic!("expected GitFailed with exit 1, got a read"),
        }
    }

    /// An exit 1 with nothing on stderr is an empty read only when git also
    /// printed nothing: records followed by exit 1 fail the read, never read
    /// as no keys.
    #[test]
    fn config_read_exit_1_after_records_is_a_failure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-read-exit-1-records").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[wsx]\n\tsourceBranch = dev\n");
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let real = Git::for_repo(scratch.env.clone(), &found);
        let control = found
            .read_config(&real)
            .unwrap_or_else(|err| panic!("control read_config: {err}"));
        assert_eq!(
            control.values(KEY),
            [b"dev".to_vec()],
            "control: git's own read"
        );

        let real_git = testing::sh_quote(&testing::real_git());
        let body = format!(
            "if [ \"$1\" = config ]; then {real_git} \"$@\"; exit 1; fi\nexec {real_git} \"$@\""
        );
        let helper = Git::for_repo(testing::fake_git(&scratch, &body), &found);

        match found.read_config(&helper) {
            Err(Error::GitFailed {
                status: Some(1),
                stderr,
                ..
            }) => assert!(stderr.is_empty(), "stderr: {:?}", stderr.as_bstr()),
            Err(other) => panic!("expected GitFailed with exit 1, got {other:?}"),
            Ok(read) => panic!("expected GitFailed with exit 1, got a read: {read:?}"),
        }
    }

    /// A fifo where git reads a ref while it evaluates an `includeIf "onbranch:"`
    /// blocks git itself; the read is stopped at the helper's deadline and
    /// fails, never hangs. Control: the same fifo without the include reads.
    #[test]
    fn config_read_stops_on_a_fifo_branch_under_an_onbranch_include() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-read-fifo-onbranch").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[wsx]\n\tsourceBranch = dev\n");
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let deadline = Duration::from_secs(1);
        let helper = Git::for_repo(scratch.env.clone(), &found).with_deadline(deadline);
        let branch = repo.join(".git/refs/heads/main");
        std::fs::remove_file(&branch)
            .unwrap_or_else(|err| panic!("remove {}: {err}", branch.display()));
        let made = testing::command("mkfifo", &repo, &scratch.env)
            .arg(&branch)
            .output()
            .unwrap_or_else(|err| panic!("mkfifo {}: {err}", branch.display()));
        assert_eq!(made.status.code(), Some(0), "mkfifo: {made:?}");
        let control = found
            .read_config(&helper)
            .unwrap_or_else(|err| panic!("control read_config: {err}"));
        assert_eq!(
            control.values(KEY),
            [b"dev".to_vec()],
            "control: no include, the fifo is not read"
        );

        write(&repo.join(".git/include.conf"), b"").unwrap_or_else(|err| panic!("{err}"));
        append_config(
            &repo,
            b"[includeIf \"onbranch:main\"]\n\tpath = include.conf\n",
        );
        let hung = testing::command("timeout", &repo, &scratch.env)
            .args(["3", "git", "config", "--get-regexp", r"^(wsx|remote)\."])
            .output()
            .unwrap_or_else(|err| panic!("timeout git config: {err}"));
        assert_eq!(
            hung.status.code(),
            Some(124),
            "git itself does not block here: {hung:?}"
        );

        let started = Instant::now();
        match found.read_config(&helper) {
            Err(Error::GitTimedOut { after, .. }) => assert_eq!(after, deadline),
            Err(other) => panic!("expected GitTimedOut, got {other:?}"),
            Ok(read) => panic!("expected GitTimedOut, got a read: {read:?}"),
        }
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "the read was stopped after {:?}",
            started.elapsed()
        );
    }

    /// A repository with no `.git/config` of its own, which git still works in,
    /// reads as holding no keys of its own when git prints a global record,
    /// never fails the read. Control: the same global record with the file
    /// present reads the same way.
    #[test]
    fn config_read_without_an_own_config_file_keeps_no_keys() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-read-no-own-file").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let global = scratch.home.join(".gitconfig");
        let mut config = std::fs::read(&global).expect("read the scratch global config");
        config.extend_from_slice(
            b"[wsx]\n\tsourceBranch = workspace/dev\n[remote]\n\tpushDefault = g\n",
        );
        write(&global, &config).expect("append the global keys");
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let helper = Git::for_repo(scratch.env.clone(), &found);
        let control = found
            .read_config(&helper)
            .unwrap_or_else(|err| panic!("control read_config: {err}"));
        assert_eq!(
            control.values(KEY),
            Vec::<Vec<u8>>::new(),
            "control: the global key is not read"
        );

        let own = repo.join(".git/config");
        std::fs::remove_file(&own).unwrap_or_else(|err| panic!("remove {}: {err}", own.display()));
        let status = git(&scratch, &repo, &["status", "--porcelain"]);
        assert_eq!(
            status.status.code(),
            Some(0),
            "git works without its config: {status:?}"
        );
        let listed = git(&scratch, &repo, &REGEXP_ARGS);
        assert_eq!(
            listed.status.code(),
            Some(0),
            "git prints the global records: {listed:?}"
        );

        let read = found
            .read_config(&helper)
            .unwrap_or_else(|err| panic!("read_config without .git/config: {err}"));
        assert_eq!(read.values(KEY), Vec::<Vec<u8>>::new());
        assert!(!read.defines_remote(b"g"));
    }

    /// A `.git/config` that exists but cannot be resolved (a symlink to itself)
    /// fails the read naming it, never reads as a repository with no config
    /// of its own. git refuses such a config itself, so a fake git prints the
    /// one record a real git would have to print for the read to get there.
    #[test]
    fn config_read_with_an_unresolvable_own_config_file_is_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-read-looped-own-file").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let own = repo.join(".git/config");
        std::fs::remove_file(&own).unwrap_or_else(|err| panic!("remove {}: {err}", own.display()));
        std::os::unix::fs::symlink(&own, &own)
            .unwrap_or_else(|err| panic!("symlink {}: {err}", own.display()));
        let body = "if [ \"$1\" = --version ]; then echo 'git version 2.55.0'; exit 0; fi\nprintf 'global\\0file:/g\\0remote.g.url\\nu\\0'";
        let helper = Git::for_repo(testing::fake_git(&scratch, body), &found);

        match found.read_config(&helper) {
            Err(Error::Io { what, .. }) => assert!(
                what.contains(".git/config"),
                "the error does not name the config file: {what}"
            ),
            Err(other) => panic!("expected Io naming .git/config, got {other:?}"),
            Ok(read) => panic!("expected Io naming .git/config, got a read: {read:?}"),
        }
    }

    /// A config file git cannot parse fails the read with git's own failure,
    /// never an empty answer.
    #[test]
    fn config_read_of_a_malformed_file_is_git_failed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-read-malformed").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(&scratch, &repo, ["config", KEY, "dev"]).unwrap_or_else(|err| panic!("{err}"));
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        append_config(&repo, b"[bad\n");
        assert_git_exits(&scratch, &repo, &["config", "--get-all", KEY], 128);

        match found.read_config(&Git::for_repo(scratch.env.clone(), &found)) {
            Err(Error::GitFailed {
                status: Some(128), ..
            }) => {}
            other => panic!("expected Err(GitFailed) with status 128, got {other:?}"),
        }
    }

    /// A repository whose path holds a space and a byte that is not UTF-8
    /// reads its own key: the child's cwd and the own file are handled as
    /// bytes. Once git unsets the key, both answers are empty.
    #[test]
    fn config_read_from_a_path_with_a_space_and_a_non_utf8_byte() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-odd-path").expect("scratch");
        let repo = scratch.root.join(OsStr::from_bytes(b"work dir\xe9"));
        std::fs::create_dir_all(&repo)
            .unwrap_or_else(|err| panic!("create {}: {err}", repo.display()));
        for args in [
            ["init", "-q", "-b", "main"].as_slice(),
            &["config", "--local", KEY, "dev"],
        ] {
            git_ok(&scratch, &repo, args).unwrap_or_else(|err| panic!("{err}"));
        }

        let get = git(&scratch, &repo, &["config", "--local", "--get-all", KEY]);
        let git_values = printed_values("git config --local --get-all", &get);
        assert_eq!(git_values, [b"dev".to_vec()]);
        assert_eq!(local_values(&scratch, &repo, KEY), git_values);

        git_ok(&scratch, &repo, ["config", "--local", "--unset", KEY])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_git_finds_nothing(&scratch, &repo, &["config", "--local", "--get-all", KEY]);
        assert_eq!(local_values(&scratch, &repo, KEY), Vec::<Vec<u8>>::new());
    }

    /// Prints `configured`, what `read_config` through `Git::from_process`
    /// answers for the name in `REMOTE_VAR` on `Repo::discover` of the
    /// directory in `START_VAR`; or `error` when discovery or the read fails.
    #[test]
    #[ignore = "child half of the remote definition tests; runs only when re-executed"]
    fn remote_child() {
        let start = std::env::var_os(START_VAR).expect("the parent set the start directory");
        let name = std::env::var_os(REMOTE_VAR).expect("the parent set the remote name");
        match Repo::discover(Path::new(&start))
            .and_then(|found| found.read_config(&Git::from_process(&found)))
        {
            Ok(read) => {
                testing::child_print("configured", read.defines_remote(name.as_encoded_bytes()));
            }
            Err(err) => testing::child_print("error", err.to_string().replace('\n', "\\n")),
        }
    }

    /// Prints `count`, the number of values of `KEY` that `read_config`
    /// through `Git::from_process` returns on `Repo::discover` of the
    /// directory in `START_VAR`; or `error` when discovery or the read fails.
    #[test]
    #[ignore = "child half of the config scope tests; runs only when re-executed"]
    fn count_child() {
        let start = std::env::var_os(START_VAR).expect("the parent set the start directory");
        match Repo::discover(Path::new(&start))
            .and_then(|found| found.read_config(&Git::from_process(&found)))
        {
            Ok(read) => testing::child_print("count", read.values(KEY).len()),
            Err(err) => testing::child_print("error", err.to_string().replace('\n', "\\n")),
        }
    }

    /// The key the hooks-path tests set.
    const HOOKS_KEY: &str = "core.hooksPath";

    /// `Repo::hooks_path` on a fresh `Repo::discover(repo)`, with a helper
    /// whose children see `env`; fails the test on `Err`.
    fn hooks_path_of(env: &Env, repo: &Path) -> Option<Vec<u8>> {
        let found =
            Repo::discover(repo).unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        found
            .hooks_path(&Git::for_repo(env.clone(), &found))
            .unwrap_or_else(|err| panic!("hooks_path {}: {err}", repo.display()))
    }

    /// Sets `core.hooksPath` to `value` in `repo`'s local config.
    fn set_hooks_path(scratch: &Scratch, repo: &Path, value: &str) {
        git_ok(scratch, repo, ["config", "--local", HOOKS_KEY, value])
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// Unset, a local value, and a value only in the scratch HOME's global
    /// config, which a read of the repository's own scope would miss: its
    /// control is `git config --local --get` finding nothing.
    #[test]
    fn hooks_path_is_the_effective_value() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-hooks-path").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        assert_git_finds_nothing(&scratch, &repo, &["config", "--get", HOOKS_KEY]);
        assert_eq!(hooks_path_of(&scratch.env, &repo), None, "unset");

        set_hooks_path(&scratch, &repo, "scripts/hooks");
        assert_eq!(
            hooks_path_of(&scratch.env, &repo),
            Some(b"scripts/hooks".to_vec()),
            "a local value"
        );

        let global_repo = one_commit_repo(&scratch, "global");
        let global = scratch.home.join(".gitconfig");
        let mut config =
            std::fs::read(&global).unwrap_or_else(|err| panic!("read {}: {err}", global.display()));
        config.extend_from_slice(b"[core]\n\thooksPath = global-hooks\n");
        write(&global, &config).unwrap_or_else(|err| panic!("{err}"));
        assert_git_finds_nothing(
            &scratch,
            &global_repo,
            &["config", "--local", "--get", HOOKS_KEY],
        );
        assert_eq!(
            hooks_path_of(&scratch.env, &global_repo),
            Some(b"global-hooks".to_vec()),
            "a global value"
        );
    }

    #[test]
    fn hooks_path_expands_home_as_git_does() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-hooks-home").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        set_hooks_path(&scratch, &repo, "~/hooks");
        let printed = git_ok(
            &scratch,
            &repo,
            ["config", "-z", "--type=path", "--get", HOOKS_KEY],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let expanded = printed
            .strip_suffix(b"\0")
            .unwrap_or_else(|| panic!("git config -z printed no NUL: {printed:?}"))
            .to_vec();
        assert_eq!(
            expanded,
            scratch.home.join("hooks").as_os_str().as_bytes(),
            "git expands ~ to the scratch HOME"
        );
        assert_eq!(hooks_path_of(&scratch.env, &repo), Some(expanded));
    }

    #[test]
    fn hooks_path_ignores_a_git_config_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-hooks-git-config").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        set_hooks_path(&scratch, &repo, "scripts/hooks");
        let other = scratch.root.join("other.conf");
        write(&other, b"[core]\n\thooksPath = other\n").unwrap_or_else(|err| panic!("{err}"));
        let mut env = scratch.env.clone();
        env.push(("GIT_CONFIG".into(), other.into()));

        let control = testing::git_in_env(&env, &repo, ["config", "--get", HOOKS_KEY])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            printed_values("git config --get with GIT_CONFIG", &control),
            vec![b"other".to_vec()],
            "git config alone reads the GIT_CONFIG file"
        );
        assert_eq!(hooks_path_of(&env, &repo), Some(b"scripts/hooks".to_vec()));
    }

    #[test]
    fn hooks_path_keeps_a_newline_in_the_value() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-hooks-newline").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        set_hooks_path(&scratch, &repo, "a\nb");
        assert_eq!(hooks_path_of(&scratch.env, &repo), Some(b"a\nb".to_vec()));
    }

    /// `Git::local_config_is_set(repo, KEY)` with a helper whose children see
    /// `env`, `repo` its own worktree, as the guard builds it.
    fn local_is_set(env: &Env, repo: &Path) -> Result<bool, Error> {
        Git::new(env.clone())
            .with_own_worktree(repo.to_path_buf())
            .local_config_is_set(repo, KEY)
    }

    /// `local_is_set`, failing the test on `Err`.
    fn local_is_set_ok(env: &Env, repo: &Path) -> bool {
        local_is_set(env, repo).unwrap_or_else(|err| panic!("local_config_is_set: {err}"))
    }

    #[test]
    fn local_config_is_set_is_false_when_unset() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-unset").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        assert_git_finds_nothing(&scratch, &repo, &["config", "--local", "--get", KEY]);
        assert!(!local_is_set_ok(&scratch.env, &repo));
    }

    #[test]
    fn local_config_is_set_is_true_when_set() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-set").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(&scratch, &repo, ["config", KEY, "workspace/dev"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert!(local_is_set_ok(&scratch.env, &repo));
    }

    /// An empty value is a set key: the repository is configured.
    #[test]
    fn local_config_is_set_is_true_for_an_empty_value() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-empty").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(&scratch, &repo, ["config", KEY, ""]).unwrap_or_else(|err| panic!("{err}"));
        let printed = git(
            &scratch,
            &repo,
            &["config", "--local", "-z", "--get-all", KEY],
        );
        assert_eq!(printed.stdout, b"\0", "control: git prints one empty value");
        assert!(local_is_set_ok(&scratch.env, &repo));
    }

    /// A key set twice answers set rather than failing.
    #[test]
    fn local_config_is_set_is_true_for_two_values() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-two").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[wsx]\n\tsourceBranch = a\n\tsourceBranch = b\n");
        let printed = git(
            &scratch,
            &repo,
            &["config", "--local", "-z", "--get-all", KEY],
        );
        assert_eq!(printed.stdout, b"a\0b\0", "control: git prints both values");
        assert!(local_is_set_ok(&scratch.env, &repo));
    }

    /// `GIT_CONFIG` naming a file that sets the key does not make an
    /// unconfigured repository configured: `git config` alone reads that file
    /// in place of the repository's.
    #[test]
    fn local_config_is_set_ignores_git_config_env() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-git-config").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let other = scratch.root.join("other.conf");
        write(&other, b"[wsx]\n\tsourceBranch = workspace/dev\n")
            .unwrap_or_else(|err| panic!("{err}"));
        let mut env = scratch.env.clone();
        env.push(("GIT_CONFIG".into(), other.into()));

        let control = testing::git_in_env(&env, &repo, ["config", "--get-all", KEY])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            printed_values("git config --get-all with GIT_CONFIG", &control),
            vec![b"workspace/dev".to_vec()],
            "git config alone reads the GIT_CONFIG file"
        );
        assert!(!local_is_set_ok(&env, &repo));
    }

    /// Command-line config through `GIT_CONFIG_COUNT` does not make an
    /// unconfigured repository configured.
    #[test]
    fn local_config_is_set_ignores_command_line_config() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-count").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let mut env = scratch.env.clone();
        env.push(("GIT_CONFIG_COUNT".into(), "1".into()));
        env.push(("GIT_CONFIG_KEY_0".into(), KEY.into()));
        env.push(("GIT_CONFIG_VALUE_0".into(), "workspace/dev".into()));

        let control = testing::git_in_env(&env, &repo, ["config", "--get-all", KEY])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            printed_values("git config --get-all under GIT_CONFIG_COUNT", &control),
            vec![b"workspace/dev".to_vec()],
            "git reads the command-line value"
        );
        assert!(!local_is_set_ok(&env, &repo));
    }

    /// A config file git cannot parse fails the read with git's own failure,
    /// never an answer.
    #[test]
    fn local_config_is_set_fails_on_a_malformed_config() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-malformed").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(&scratch, &repo, ["config", KEY, "dev"]).unwrap_or_else(|err| panic!("{err}"));
        append_config(&repo, b"[bad\n");
        assert_git_exits(
            &scratch,
            &repo,
            &["config", "--local", "--get-all", KEY],
            128,
        );
        match local_is_set(&scratch.env, &repo) {
            Err(Error::GitFailed {
                status: Some(128), ..
            }) => {}
            other => panic!("expected Err(GitFailed) with status 128, got {other:?}"),
        }
    }

    /// Where a test puts `wsx.sourceBranch`.
    #[derive(Clone, Copy, Debug)]
    enum Source {
        OwnFile,
        Include,
        WorktreeConfig,
        CommandLine,
        GitConfigFile,
    }

    /// A fresh repository with `wsx.sourceBranch` set through `source`, and
    /// the environment that carries it.
    fn repo_with_key_in(scratch: &Scratch, source: Source) -> (PathBuf, Env) {
        let repo = one_commit_repo(scratch, &format!("{source:?}"));
        let mut env = scratch.env.clone();
        let value = b"[wsx]\n\tsourceBranch = workspace/dev\n";
        match source {
            Source::OwnFile => append_config(&repo, value),
            Source::Include => {
                write(&repo.join(".git/extra.conf"), value).unwrap_or_else(|err| panic!("{err}"));
                append_config(&repo, b"[include]\n\tpath = extra.conf\n");
            }
            Source::WorktreeConfig => {
                for args in [
                    ["config", "core.repositoryformatversion", "1"].as_slice(),
                    &["config", "extensions.worktreeConfig", "true"],
                    &["config", "--worktree", KEY, "workspace/dev"],
                ] {
                    git_ok(scratch, &repo, args).unwrap_or_else(|err| panic!("{err}"));
                }
            }
            Source::CommandLine => {
                env.push(("GIT_CONFIG_COUNT".into(), "1".into()));
                env.push(("GIT_CONFIG_KEY_0".into(), KEY.into()));
                env.push(("GIT_CONFIG_VALUE_0".into(), "workspace/dev".into()));
            }
            Source::GitConfigFile => {
                let other = scratch.root.join("other.conf");
                write(&other, value).unwrap_or_else(|err| panic!("{err}"));
                env.push(("GIT_CONFIG".into(), other.into()));
            }
        }
        (repo, env)
    }

    /// The assumption-delta invariant: the guard's fallback read and the
    /// model's read agree on what makes a repository configured, for every
    /// source git reads `wsx.sourceBranch` from, and only the repository's own
    /// file counts. Each source is live: git's plain read sees the value.
    #[test]
    fn local_config_is_set_agrees_with_read_config_for_every_source() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("config-local-set-agree").expect("scratch");
        for source in [
            Source::OwnFile,
            Source::Include,
            Source::WorktreeConfig,
            Source::CommandLine,
            Source::GitConfigFile,
        ] {
            let (repo, env) = repo_with_key_in(&scratch, source);
            let plain =
                testing::git_in_env(&env, &repo, ["config", "--includes", "--get-all", KEY])
                    .unwrap_or_else(|err| panic!("{err}"));
            assert_eq!(
                printed_values(&format!("git config --get-all from {source:?}"), &plain),
                vec![b"workspace/dev".to_vec()],
                "control: git reads the value set through {source:?}"
            );
            let found = Repo::discover(&repo)
                .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
            let model_reads = !found
                .read_config(&Git::for_repo(env.clone(), &found))
                .unwrap_or_else(|err| panic!("read_config from {source:?}: {err}"))
                .values(KEY)
                .is_empty();
            let fallback_reads = local_is_set_ok(&env, &repo);
            assert_eq!(
                fallback_reads, model_reads,
                "the two readers disagree on {source:?}"
            );
            assert_eq!(
                fallback_reads,
                matches!(source, Source::OwnFile),
                "only the repository's own file configures it ({source:?})"
            );
        }
    }
    // ------------------------------------------------------- workspace keys

    /// The four workspace keys with the values every keys test wants, in
    /// the model's order and exact case.
    fn wanted_keys() -> Vec<(&'static str, Vec<u8>)> {
        vec![
            ("wsx.sourceBranch", b"workspace/dev".to_vec()),
            ("wsx.baseRef", b"main".to_vec()),
            ("wsx.baseRemote", b"origin".to_vec()),
            ("wsx.pushRemote", b"origin".to_vec()),
        ]
    }

    /// A helper whose children see the scratch environment, `repo` its own
    /// worktree, as `wsx init` builds it.
    fn keys_helper(scratch: &Scratch, repo: &Path) -> Git {
        Git::new(scratch.env.clone()).with_own_worktree(repo.to_path_buf())
    }

    /// The bytes of `path`, failing the test when it cannot be read.
    fn bytes_of(path: &Path) -> Vec<u8> {
        std::fs::read(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
    }

    /// The entries of `<repo>/.git` whose names start with `config`, other
    /// than `config` itself: a lock or candidate a run left behind.
    fn config_leftovers(repo: &Path) -> Vec<String> {
        let dir = repo.join(".git");
        let mut found: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|err| panic!("read {}: {err}", dir.display()))
            .map(|entry| {
                entry
                    .unwrap_or_else(|err| panic!("read an entry of {}: {err}", dir.display()))
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name.starts_with("config") && name != "config")
            .collect();
        found.sort();
        found
    }

    /// A record of a workspace key in `repo`'s own config file.
    fn own_record(key: &str, value: &[u8], conflict: Option<KeyConflict>) -> KeyRecord {
        KeyRecord {
            key: key.as_bytes().to_vec(),
            value: Some(value.to_vec()),
            scope: b"local".to_vec(),
            origin: b"file:.git/config".to_vec(),
            conflict,
        }
    }

    /// With one key already equal, a write of all four sets the other three,
    /// in the order asked; a second write is Unchanged and leaves the config
    /// bytes exactly as they were.
    #[test]
    fn workspace_keys_write_only_the_missing_ones() {
        let scratch = Scratch::new("keys-write").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        git_ok(
            &scratch,
            &repo,
            ["config", "wsx.sourceBranch", "workspace/dev"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let helper = keys_helper(&scratch, &repo);
        let config = repo.join(".git/config");

        let first = helper
            .write_workspace_keys(&repo, &wanted_keys())
            .unwrap_or_else(|err| panic!("write_workspace_keys: {err}"));
        assert_eq!(first.config, config);
        assert_eq!(
            first.outcome,
            KeysOutcome::Written(vec!["wsx.baseRef", "wsx.baseRemote", "wsx.pushRemote"])
        );
        for (key, value) in wanted_keys() {
            let output = git(&scratch, &repo, &["config", "--local", "--get-all", key]);
            assert_eq!(printed_values(key, &output), [value], "{key}");
        }
        assert_eq!(config_leftovers(&repo), Vec::<String>::new());

        let before = bytes_of(&config);
        let second = helper
            .write_workspace_keys(&repo, &wanted_keys())
            .unwrap_or_else(|err| panic!("write_workspace_keys: {err}"));
        assert_eq!(second.outcome, KeysOutcome::Unchanged);
        assert_eq!(bytes_of(&config), before);
        assert_eq!(config_leftovers(&repo), Vec::<String>::new());
    }

    /// A key with another value, a key set twice, a key from an included
    /// file and a key in global config each block the write with a record
    /// naming key, value, scope and origin; nothing is written anywhere.
    #[test]
    fn workspace_keys_conflict_names_scope_and_origin() {
        let scratch = Scratch::new("keys-conflict").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        for args in [
            ["config", "wsx.baseRef", "develop"].as_slice(),
            &["config", "--add", "wsx.pushRemote", "origin"],
            &["config", "--add", "wsx.pushRemote", "origin"],
        ] {
            git_ok(&scratch, &repo, args).unwrap_or_else(|err| panic!("{err}"));
        }
        let extra = repo.join(".git/extra.conf");
        write(&extra, b"[wsx]\n\tbaseRemote = origin\n").unwrap_or_else(|err| panic!("{err}"));
        append_config(&repo, b"[include]\n\tpath = extra.conf\n");
        let global = scratch.home.join(".gitconfig");
        let mut global_bytes = bytes_of(&global);
        global_bytes.extend_from_slice(b"[wsx]\n\tsourceBranch = workspace/dev\n");
        write(&global, &global_bytes).unwrap_or_else(|err| panic!("{err}"));
        let config = repo.join(".git/config");
        let (config_before, extra_before) = (bytes_of(&config), bytes_of(&extra));

        let outcome = keys_helper(&scratch, &repo)
            .write_workspace_keys(&repo, &wanted_keys())
            .unwrap_or_else(|err| panic!("write_workspace_keys: {err}"))
            .outcome;
        let global_origin = format!("file:{}", global.display()).into_bytes();
        let expected = vec![
            KeyRecord {
                key: b"wsx.sourcebranch".to_vec(),
                value: Some(b"workspace/dev".to_vec()),
                scope: b"global".to_vec(),
                origin: global_origin,
                conflict: Some(KeyConflict::OtherScope),
            },
            own_record("wsx.baseref", b"develop", Some(KeyConflict::OtherValue)),
            own_record("wsx.pushremote", b"origin", Some(KeyConflict::Repeated)),
            own_record("wsx.pushremote", b"origin", Some(KeyConflict::Repeated)),
            KeyRecord {
                key: b"wsx.baseremote".to_vec(),
                value: Some(b"origin".to_vec()),
                scope: b"local".to_vec(),
                origin: b"file:.git/extra.conf".to_vec(),
                conflict: Some(KeyConflict::OtherOrigin),
            },
        ];
        assert_eq!(outcome, KeysOutcome::Conflict(expected));
        assert_eq!(
            [
                KeyConflict::OtherValue,
                KeyConflict::OtherScope,
                KeyConflict::OtherOrigin,
                KeyConflict::Repeated
            ]
            .map(KeyConflict::name),
            ["other_value", "other_scope", "other_origin", "repeated"]
        );
        assert_eq!(bytes_of(&config), config_before);
        assert_eq!(bytes_of(&extra), extra_before);
        assert_eq!(config_leftovers(&repo), Vec::<String>::new());
    }

    /// A config lock another process holds refuses the write: the outcome
    /// names the lock, whose bytes stay, and the config is unchanged.
    #[test]
    fn workspace_keys_refuse_a_held_lock() {
        let scratch = Scratch::new("keys-locked").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let config = repo.join(".git/config");
        let lock = repo.join(".git/config.lock");
        write(&lock, b"held by another writer\n").unwrap_or_else(|err| panic!("{err}"));
        let before = bytes_of(&config);

        let written = keys_helper(&scratch, &repo)
            .write_workspace_keys(&repo, &wanted_keys())
            .unwrap_or_else(|err| panic!("write_workspace_keys: {err}"));
        assert_eq!(written.outcome, KeysOutcome::Locked(lock.clone()));
        assert_eq!(bytes_of(&lock), b"held by another writer\n");
        assert_eq!(bytes_of(&config), before);
        assert_eq!(config_leftovers(&repo), ["config.lock"]);
    }

    /// The classifier reports the records the writer judges, with the lock
    /// present or not, and never creates or removes a lock.
    #[test]
    fn workspace_keys_classify_without_locking() {
        let scratch = Scratch::new("keys-classify").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        for args in [
            ["config", "wsx.sourceBranch", "workspace/dev"].as_slice(),
            &["config", "wsx.baseRef", "develop"],
        ] {
            git_ok(&scratch, &repo, args).unwrap_or_else(|err| panic!("{err}"));
        }
        let helper = keys_helper(&scratch, &repo);
        let expected = vec![
            own_record("wsx.sourcebranch", b"workspace/dev", None),
            own_record("wsx.baseref", b"develop", Some(KeyConflict::OtherValue)),
        ];

        let scan = helper
            .classify_workspace_keys(&repo, &wanted_keys())
            .unwrap_or_else(|err| panic!("classify_workspace_keys: {err}"));
        assert_eq!(
            scan,
            KeyScan {
                records: expected.clone(),
                locked: None
            }
        );
        assert_eq!(config_leftovers(&repo), Vec::<String>::new());
        let written = helper
            .write_workspace_keys(&repo, &wanted_keys())
            .unwrap_or_else(|err| panic!("write_workspace_keys: {err}"));
        let blocking: Vec<KeyRecord> = expected
            .iter()
            .filter(|record| record.conflict.is_some())
            .cloned()
            .collect();
        assert_eq!(written.outcome, KeysOutcome::Conflict(blocking));

        let lock = repo.join(".git/config.lock");
        write(&lock, b"held\n").unwrap_or_else(|err| panic!("{err}"));
        let held = helper
            .classify_workspace_keys(&repo, &wanted_keys())
            .unwrap_or_else(|err| panic!("classify_workspace_keys: {err}"));
        assert_eq!(
            held,
            KeyScan {
                records: expected,
                locked: Some(lock.clone())
            }
        );
        assert_eq!(bytes_of(&lock), b"held\n");
        assert_eq!(config_leftovers(&repo), ["config.lock"]);
    }

    // ---------------------------------------------------- hook registration

    /// wsx's registration as a user's config file holds it.
    const FOUR_HOOK_RECORDS: &str = "[hook \"wsx-pre-commit\"]\n\
        \tcommand = wsx pre-commit\n\tevent = pre-commit\n\
        [hook \"wsx-pre-push\"]\n\
        \tcommand = wsx pre-push\n\tevent = pre-push\n";

    /// A conflict over `records`, in the sections `names` of one file: the
    /// repository's own, or the one the first record is in when that differs.
    fn hook_conflict(records: Vec<HookRecord>, names: &[&str]) -> RegistrationState {
        let sections = names.iter().map(|name| HookSection {
            name: format!("hook.{name}").into_bytes(),
            scope: records[0].scope.clone(),
            origin: records[0].origin.clone(),
            file: if records[0].scope == b"local" {
                HookFile::Own
            } else {
                HookFile::Other
            },
        });
        let sections = sections.collect();
        RegistrationState::Conflict(HookConflicts { records, sections })
    }

    /// A blocking record in the repository's own config file.
    fn own_hook(key: &str, conflict: HookConflict) -> HookRecord {
        HookRecord {
            scope: b"local".to_vec(),
            origin: b"file:.git/config".to_vec(),
            key: key.as_bytes().to_vec(),
            conflict,
        }
    }

    /// What `classify_hooks` answers in `repo`.
    fn hooks_state(helper: &Git, repo: &Path) -> RegistrationState {
        helper
            .classify_hooks(repo)
            .unwrap_or_else(|err| panic!("classify_hooks: {err}"))
    }

    /// For every registration state the read answers what an install then
    /// does with the same config: it installs an absent one, leaves an exact
    /// one alone, and refuses a conflict over the same records.
    #[test]
    fn hooks_classify_as_the_installer_judges() {
        let scratch = Scratch::new("hooks-classify").expect("scratch");
        let global = scratch.home.join(".gitconfig");
        let one_record = "[hook \"wsx-pre-commit\"]\n\tcommand = wsx pre-commit\n";
        let three = FOUR_HOOK_RECORDS
            .strip_suffix("\tevent = pre-push\n")
            .expect("the last record");
        let altered = FOUR_HOOK_RECORDS.replace("= wsx pre-push", "= other pre-push");
        let with = |extra: &str| format!("{FOUR_HOOK_RECORDS}{extra}");
        // Name, own config, global config, expected state. The global case is
        // last because every later repository would read it too.
        let cases = [
            ("absent", String::new(), "", RegistrationState::Absent),
            ("exact", with(""), "", RegistrationState::Exact),
            (
                "three",
                three.to_owned(),
                "",
                hook_conflict(
                    vec![
                        own_hook("hook.wsx-pre-commit.command", HookConflict::Partial),
                        own_hook("hook.wsx-pre-commit.event", HookConflict::Partial),
                        own_hook("hook.wsx-pre-push.command", HookConflict::Partial),
                    ],
                    &["wsx-pre-commit", "wsx-pre-push"],
                ),
            ),
            (
                "twice",
                with("[hook \"wsx-pre-commit\"]\n\tevent = pre-commit\n"),
                "",
                hook_conflict(
                    vec![own_hook(
                        "hook.wsx-pre-commit.event",
                        HookConflict::Repeated,
                    )],
                    &["wsx-pre-commit", "wsx-pre-push"],
                ),
            ),
            (
                "altered",
                altered,
                "",
                hook_conflict(
                    vec![own_hook("hook.wsx-pre-push.command", HookConflict::Foreign)],
                    &["wsx-pre-commit", "wsx-pre-push"],
                ),
            ),
            (
                "extra-key",
                with("[hook \"wsx-pre-push\"]\n\tenabled = false\n"),
                "",
                hook_conflict(
                    vec![own_hook("hook.wsx-pre-push.enabled", HookConflict::Foreign)],
                    &["wsx-pre-commit", "wsx-pre-push"],
                ),
            ),
            (
                "global",
                String::new(),
                one_record,
                hook_conflict(
                    vec![HookRecord {
                        scope: b"global".to_vec(),
                        origin: format!("file:{}", global.display()).into_bytes(),
                        key: b"hook.wsx-pre-commit.command".to_vec(),
                        conflict: HookConflict::OtherOrigin,
                    }],
                    &["wsx-pre-commit"],
                ),
            ),
        ];

        for (name, own, everywhere, expected) in cases {
            let repo = one_commit_repo(&scratch, name);
            append_config(&repo, own.as_bytes());
            let mut global_bytes = bytes_of(&global);
            global_bytes.extend_from_slice(everywhere.as_bytes());
            write(&global, &global_bytes).unwrap_or_else(|err| panic!("{err}"));
            let helper = keys_helper(&scratch, &repo);

            let state = hooks_state(&helper, &repo);
            assert_eq!(state, expected, "{name}");

            let installed = helper
                .register_hooks(&repo, HookChange::Install)
                .unwrap_or_else(|err| panic!("{name}: register_hooks: {err}"));
            let judged = match state {
                RegistrationState::Absent => RegistrationOutcome::Installed,
                RegistrationState::Exact => RegistrationOutcome::AlreadyInstalled,
                RegistrationState::Conflict(records) => RegistrationOutcome::Conflict(records),
            };
            assert_eq!(installed.outcome, judged, "{name}");
        }
    }

    /// The names in `<repo>/.git`, sorted.
    fn git_dir_names(repo: &Path) -> Vec<std::ffi::OsString> {
        let dir = repo.join(".git");
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap_or_else(|err| panic!("read {}: {err}", dir.display()))
            .map(|entry| {
                entry
                    .unwrap_or_else(|err| panic!("read an entry of {}: {err}", dir.display()))
                    .file_name()
            })
            .collect();
        names.sort();
        names
    }

    /// While another process holds `config.lock`, which stops the installer,
    /// the read still answers, and it changes neither the config nor the lock
    /// and leaves no file behind.
    #[test]
    fn hooks_classify_without_locking() {
        let scratch = Scratch::new("hooks-unlocked").expect("scratch");
        let twice =
            format!("{FOUR_HOOK_RECORDS}[hook \"wsx-pre-push\"]\n\tcommand = wsx pre-push\n");
        for (name, own, expected) in [
            ("exact", FOUR_HOOK_RECORDS, RegistrationState::Exact),
            (
                "conflict",
                twice.as_str(),
                hook_conflict(
                    vec![own_hook(
                        "hook.wsx-pre-push.command",
                        HookConflict::Repeated,
                    )],
                    &["wsx-pre-commit", "wsx-pre-push"],
                ),
            ),
        ] {
            let repo = one_commit_repo(&scratch, name);
            append_config(&repo, own.as_bytes());
            let config = repo.join(".git/config");
            let lock = repo.join(".git/config.lock");
            write(&lock, b"held by another writer\n").unwrap_or_else(|err| panic!("{err}"));
            let (config_before, names_before) = (bytes_of(&config), git_dir_names(&repo));
            let helper = keys_helper(&scratch, &repo);

            assert_eq!(hooks_state(&helper, &repo), expected, "{name}");
            assert_eq!(bytes_of(&config), config_before, "{name}");
            assert_eq!(bytes_of(&lock), b"held by another writer\n", "{name}");
            assert_eq!(git_dir_names(&repo), names_before, "{name}");

            let install = helper
                .register_hooks(&repo, HookChange::Install)
                .unwrap_or_else(|err| panic!("{name}: register_hooks: {err}"));
            assert_eq!(
                install.outcome,
                RegistrationOutcome::Locked(lock),
                "control: the lock stops the installer ({name})"
            );
        }
    }
    /// Whether `git hook list <event>` marks the hooks of `event` as skipped
    /// because the event is off, in `repo` under `env`.
    fn git_skips(env: &Env, repo: &Path, event: &str) -> bool {
        let output = testing::command("git", repo, env)
            .args(["hook", "list", event])
            .output()
            .unwrap_or_else(|err| panic!("spawn git hook list: {err}"));
        let listed = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(
            output.status.success() && listed.contains("wsx-pre-"),
            "git hook list {event}: {listed}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        listed.contains("event-disabled\t")
    }

    /// The events `hook_events_off` answers in `repo` under `env`, through
    /// the helper production builds for it (`Git::for_repo`): a bare
    /// repository has no own worktree there, so its children are scrubbed.
    fn events(env: &Env, repo: &Path) -> Vec<HookEventOff> {
        let found =
            Repo::discover(repo).unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let dir = found.worktree().unwrap_or(found.git_dir()).to_path_buf();
        Git::for_repo(env.clone(), &found)
            .hook_events_off(&dir)
            .unwrap_or_else(|err| panic!("hook_events_off: {err}"))
    }

    /// D-37: a value given for one command through git's environment is read
    /// in a bare repository as git reads it there, in both forms git takes,
    /// and decides over the repository's own file. Each case is checked
    /// against `git hook list`. Control: a variable of a hook that names
    /// another repository still does not reach the read.
    #[test]
    fn a_bare_repository_reads_a_one_command_event_value() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("event-bare-command").expect("scratch");
        git_ok(
            &scratch,
            &scratch.root,
            ["init", "-q", "--bare", "bare.git"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let bare = scratch
            .root
            .join("bare.git")
            .canonicalize()
            .expect("canonicalize the bare repository");
        let config = bare.join("config");
        let mut bytes = bytes_of(&config);
        bytes.extend_from_slice(FOUR_HOOK_RECORDS.as_bytes());
        bytes.extend_from_slice(b"[hook \"pre-commit\"]\n\tenabled = false\n");
        write(&config, &bytes).unwrap_or_else(|err| panic!("{err}"));
        let under = |vars: &[(&str, &str)]| {
            let mut env = scratch.env.clone();
            env.extend(vars.iter().map(|(key, value)| (key.into(), value.into())));
            env
        };
        let named = |env: &Env| -> Vec<(&str, Vec<u8>)> {
            let found = events(env, &bare);
            for (event, _) in HOOK_EVENT_KEYS {
                let off = found.iter().any(|off| off.event == event);
                assert_eq!(off, git_skips(env, &bare, event), "{event}");
            }
            found
                .into_iter()
                .map(|off| (off.event, off.scope))
                .collect()
        };
        let local = ("pre-commit", b"local".to_vec());
        let command = |event| (event, b"command".to_vec());
        assert_eq!(named(&scratch.env), std::slice::from_ref(&local), "control");
        let counted = under(&[
            ("GIT_CONFIG_COUNT", "2"),
            ("GIT_CONFIG_KEY_0", "hook.pre-push.enabled"),
            ("GIT_CONFIG_VALUE_0", "false"),
            ("GIT_CONFIG_KEY_1", "hook.pre-commit.enabled"),
            ("GIT_CONFIG_VALUE_1", "true"),
        ]);
        assert_eq!(named(&counted), [command("pre-push")], "count");
        let parameters = under(&[("GIT_CONFIG_PARAMETERS", "'hook.pre-push.enabled'='0'")]);
        assert_eq!(
            named(&parameters),
            [local.clone(), command("pre-push")],
            "parameters"
        );

        // The read still loses what a hook sets to name its repository.
        let other = one_commit_repo(&scratch, "other");
        append_config(&other, b"[hook \"pre-push\"]\n\tenabled = false\n");
        let other_dir = other.join(".git");
        let redirected = under(&[("GIT_DIR", other_dir.to_str().expect("a UTF-8 path"))]);
        let found = Git::new(redirected)
            .hook_events_off(&bare)
            .unwrap_or_else(|err| panic!("hook_events_off: {err}"));
        let events: Vec<&str> = found.iter().map(|off| off.event).collect();
        assert_eq!(events, ["pre-commit"], "GIT_DIR of another repository");
    }

    /// D-33: each value of `hook.pre-commit.enabled` reads as git reads it.
    /// git's reading is taken from `git hook list` with the value after a
    /// true and after a false one: off both times is false, on both times is
    /// true, and unchanged both times is no boolean, which git skips.
    #[test]
    fn event_values_are_judged_as_git_judges_them() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("event-values").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, FOUR_HOOK_RECORDS.as_bytes());
        let key = "hook.pre-commit.enabled";
        assert!(!git_skips(&scratch.env, &repo, "pre-commit"), "control");
        let values = [
            "false",
            "no",
            "off",
            "0",
            "",
            "FALSE",
            "Off",
            "nO",
            "00",
            "00000",
            "-0",
            "+0",
            " 0",
            "0k",
            "0K",
            "0m",
            "0g",
            "0x0",
            "0X0",
            "true",
            "yes",
            "on",
            "1",
            "tRuE",
            "2",
            "-1",
            "1k",
            "010",
            "0x1",
            "0x",
            "0 ",
            "false ",
            "maybe",
            "0kk",
            "k",
            "0b",
            "0b0",
            "0B0",
            "0b1",
            "0b10",
            "-0b0",
            "0b0k",
            "0b2",
            "0b0x",
            "0o0",
            "0.0",
            "08",
            "fals",
            "n",
            "f",
            "of",
            "0;x",
            "-",
            "+",
            "2147483647",
            "2147483648",
            "-2147483648",
            "-2147483649",
            "2097152k",
            "2097151k",
            "9999999999999999999999",
            "-9999999999999999999999",
            "9223372036854775808",
        ];
        let mut seen = [0_usize; 3];
        for value in values {
            let after = |first: &str| {
                git_ok(
                    &scratch,
                    &repo,
                    ["config", "--local", "--replace-all", key, first],
                )
                .unwrap_or_else(|err| panic!("{err}"));
                git_ok(&scratch, &repo, ["config", "--local", "--add", key, value])
                    .unwrap_or_else(|err| panic!("{err}"));
                let off = git_skips(&scratch.env, &repo, "pre-commit");
                let ours: Vec<&str> = events(&scratch.env, &repo)
                    .iter()
                    .map(|event| event.event)
                    .collect();
                let expected: &[&str] = if off { &["pre-commit"] } else { &[] };
                assert_eq!(ours, expected, "{value:?} after {first}");
                off
            };
            let gits = match (after("true"), after("false")) {
                (true, true) => Some(false),
                (false, false) => Some(true),
                (false, true) => None,
                (true, false) => panic!("{value:?} inverts the value before it"),
            };
            let repo = Repo::discover(&repo).unwrap_or_else(|err| panic!("{err}"));
            let ours = Git::for_repo(scratch.env.clone(), &repo)
                .reads_as_bool(repo.git_dir(), value.as_bytes())
                .unwrap_or_else(|err| panic!("{value:?}: {err}"));
            assert_eq!(ours, gits, "{value:?}");
            seen[gits.map_or(2, usize::from)] += 1;
        }
        assert!(seen.iter().all(|count| *count > 3), "{seen:?}");
    }

    /// RR-03: no key of the user's configuration takes part when git is asked
    /// what a value means, neither one of the name wsx asks by nor a value
    /// given for one command. Control: the same values without them.
    #[test]
    fn a_boolean_is_read_apart_from_the_users_configuration() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("boolean-apart").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let mut env = scratch.env.clone();
        let read = |env: &Env| {
            let found = Repo::discover(&repo).unwrap_or_else(|err| panic!("{err}"));
            let helper = Git::for_repo(env.clone(), &found);
            ["false", "0b0", "yes", "maybe", "--get"].map(|value| {
                let read = helper.reads_as_bool(&repo, value.as_bytes());
                read.map_err(|err| err.to_string())
            })
        };
        let alone = read(&env);
        assert_eq!(alone[0], Ok(Some(false)), "control");
        assert_eq!(alone[2..], [Ok(Some(true)), Ok(None), Ok(None)], "control");
        append_config(&repo, b"[wsx]\n\tboolean = bad\n");
        assert_eq!(read(&env), alone, "a key in the repository's file");
        env.push(("GIT_CONFIG_COUNT".into(), "1".into()));
        env.push(("GIT_CONFIG_KEY_0".into(), "wsx.boolean".into()));
        env.push(("GIT_CONFIG_VALUE_0".into(), "worse".into()));
        assert_eq!(read(&env), alone, "a key given for one command");
    }

    /// ER-10: a `config.worktree` that includes another worktree's is not that
    /// file: the origin of a record in the other one is a file of its own, which
    /// `git config --worktree` run here does not change. Control: the record in
    /// this worktree's own file, and the other one read from its own worktree,
    /// where the option does reach it.
    #[test]
    fn another_worktrees_config_is_not_this_ones() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("other-config-worktree").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        let other = scratch.root.join("other");
        let run = |dir: &Path, args: &[&str]| {
            git_ok(&scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
        };
        let other_arg = other.to_str().expect("a UTF-8 path");
        run(&repo, &["config", "extensions.worktreeConfig", "true"]);
        run(&repo, &["worktree", "add", "-q", "-b", "other", other_arg]);
        let command = "hook.wsx-pre-push.command";
        run(&other, &["config", "--worktree", command, "other"]);
        let theirs = repo.join(".git/worktrees/other/config.worktree");
        let theirs = theirs.to_str().expect("a UTF-8 path");
        run(&repo, &["config", "--worktree", "include.path", theirs]);
        let files = |dir: &Path| {
            let helper = keys_helper(&scratch, dir);
            let RegistrationState::Conflict(found) = hooks_state(&helper, dir) else {
                panic!("a foreign record is a conflict");
            };
            let files = found.sections.into_iter().map(|section| section.file);
            files.collect::<Vec<_>>()
        };
        assert_eq!(files(&repo), [HookFile::Other], "from an included file");
        assert_eq!(files(&other), [HookFile::Worktree], "control: its own");
        run(&repo, &["config", "--worktree", "--unset", "include.path"]);
        run(&repo, &["config", "--worktree", command, "mine"]);
        assert_eq!(files(&repo), [HookFile::Worktree], "control: this one's");
    }

    /// D-33, ER-03: whatever number-like text the key holds, doctor calls the
    /// event off exactly when git skips its hooks.
    #[test]
    fn a_number_turns_an_event_off_exactly_when_git_says_so() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("event-numbers").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, FOUR_HOOK_RECORDS.as_bytes());
        let key = "hook.pre-commit.enabled";
        let config = proptest::test_runner::Config {
            // Each case starts about ten git children.
            cases: 32,
            // No failure file: the container mounts the checkout read-only.
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        };
        proptest::proptest!(config, |(
            before in proptest::prelude::any::<bool>(),
            value in "[ +-]?(0[bBxXo]?)?[0-2]{0,3}[kmgb]?",
        )| {
            for args in [
                ["config", "--local", "--replace-all", key, &before.to_string()],
                ["config", "--local", "--add", key, &value],
            ] {
                git_ok(&scratch, &repo, args).unwrap_or_else(|err| panic!("{err}"));
            }
            let ours = !events(&scratch.env, &repo).is_empty();
            proptest::prop_assert_eq!(ours, git_skips(&scratch.env, &repo, "pre-commit"));
            append_config(&repo, b"\n[hook \"pre-commit\"]\n\tenabled\n");
            let listed = git(&scratch, &repo, &["hook", "list", "pre-commit"]);
            let expected = match listed.status.code() {
                Some(0) => git_skips(&scratch.env, &repo, "pre-commit"),
                Some(128) => ours,
                other => panic!("unexpected git hook list exit: {other:?}"),
            };
            proptest::prop_assert_eq!(!events(&scratch.env, &repo).is_empty(), expected);
        });
    }

    /// D-33: an event is off as git resolves the key over every scope the
    /// directory sees, the last boolean deciding, and the record named is the
    /// deciding one. Each case is checked against `git hook list` for both
    /// events.
    #[test]
    fn an_event_is_off_as_git_resolves_it() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("event-scopes").expect("scratch");
        let global = scratch.home.join(".gitconfig");
        let global_origin = format!("file:{}", global.display()).into_bytes();
        let section = |event: &str, lines: &str| format!("[hook \"{event}\"]\n{lines}");
        let off = |event: &'static str, scope: &[u8], origin: &[u8], file: HookFile| HookEventOff {
            event,
            key: if event == "pre-commit" {
                "hook.pre-commit.enabled"
            } else {
                "hook.pre-push.enabled"
            },
            scope: scope.to_vec(),
            origin: origin.to_vec(),
            file,
        };
        let own = |event| off(event, b"local", b"file:.git/config", HookFile::Own);
        let both = [
            section("pre-commit", "\tenabled = false\n"),
            section("pre-push", "\tenabled = no\n"),
        ]
        .concat();
        let one_off: [(&str, &str); 2] = [
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "hook.pre-push.enabled"),
        ];
        let command_off = [&one_off[..], &[("GIT_CONFIG_VALUE_0", "false")]].concat();
        let command_on = [&one_off[..], &[("GIT_CONFIG_VALUE_0", "true")]].concat();
        // Name, own config, config.worktree, global config, variables, answer.
        // The global cases are last: every later repository reads that file.
        type Case<'a> = (
            &'a str,
            String,
            &'a str,
            &'a str,
            &'a [(&'a str, &'a str)],
            Vec<HookEventOff>,
        );
        let cases: Vec<Case> = vec![
            ("none", String::new(), "", "", &[], vec![]),
            (
                "both",
                both.clone(),
                "",
                "",
                &[],
                vec![own("pre-commit"), own("pre-push")],
            ),
            (
                "on",
                section("pre-commit", "\tenabled = true\n"),
                "",
                "",
                &[],
                vec![],
            ),
            (
                "last-wins",
                section("pre-commit", "\tenabled = true\n\tenabled = false\n")
                    + &section("pre-push", "\tenabled = false\n\tenabled = true\n"),
                "",
                "",
                &[],
                vec![own("pre-commit")],
            ),
            (
                "no-boolean-is-skipped",
                section("pre-commit", "\tenabled = false\n\tenabled = maybe\n"),
                "",
                "",
                &[],
                vec![own("pre-commit")],
            ),
            (
                "variable-in-capitals",
                section("pre-push", "\tENABLED = false\n"),
                "",
                "",
                &[],
                vec![own("pre-push")],
            ),
            (
                "event-in-capitals",
                section("PRE-COMMIT", "\tenabled = false\n")
                    + &section("Pre-Push", "\tenabled = false\n"),
                "",
                "",
                &[],
                vec![],
            ),
            (
                "other-keys",
                "[hook]\n\tenabled = false\n".to_owned()
                    + &section("pre-commit", "\tparallel = false\n"),
                "",
                "",
                &[],
                vec![],
            ),
            (
                "worktree",
                section("pre-commit", "\tenabled = true\n"),
                "[hook \"pre-commit\"]\n\tenabled = false\n",
                "",
                &[],
                vec![off(
                    "pre-commit",
                    b"worktree",
                    b"file:.git/config.worktree",
                    HookFile::Worktree,
                )],
            ),
            (
                "command",
                String::new(),
                "",
                "",
                &command_off,
                vec![off(
                    "pre-push",
                    b"command",
                    b"command line:",
                    HookFile::Other,
                )],
            ),
            (
                "command-on",
                both,
                "",
                "",
                &command_on,
                vec![own("pre-commit")],
            ),
            (
                "global",
                String::new(),
                "",
                "[hook \"pre-push\"]\n\tenabled = false\n",
                &[],
                vec![off("pre-push", b"global", &global_origin, HookFile::Other)],
            ),
            (
                "global-under-local",
                section("pre-push", "\tenabled = true\n"),
                "",
                "",
                &[],
                vec![],
            ),
        ];
        for (name, own_config, worktree_config, everywhere, vars, expected) in cases {
            let repo = one_commit_repo(&scratch, name);
            append_config(&repo, FOUR_HOOK_RECORDS.as_bytes());
            append_config(&repo, own_config.as_bytes());
            if !worktree_config.is_empty() {
                append_config(&repo, b"[extensions]\n\tworktreeConfig = true\n");
                write(
                    &repo.join(".git/config.worktree"),
                    worktree_config.as_bytes(),
                )
                .unwrap_or_else(|err| panic!("{err}"));
            }
            let mut global_bytes = bytes_of(&global);
            global_bytes.extend_from_slice(everywhere.as_bytes());
            write(&global, &global_bytes).unwrap_or_else(|err| panic!("{err}"));
            let mut env = scratch.env.clone();
            env.extend(vars.iter().map(|(key, value)| (key.into(), value.into())));

            let found = events(&env, &repo);
            assert_eq!(found, expected, "{name}");
            for (event, _) in HOOK_EVENT_KEYS {
                let named = found.iter().any(|off| off.event == event);
                assert_eq!(named, git_skips(&env, &repo, event), "{name}: {event}");
            }
        }

        // Git may reject a valueless record or accept it as true.
        let bare = scratch.root.join("bare.git");
        git_ok(
            &scratch,
            &scratch.root,
            ["init", "-q", "--bare", "bare.git"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let bare = bare
            .canonicalize()
            .expect("canonicalize the bare repository");
        let config = bare.join("config");
        let mut bytes = bytes_of(&config);
        bytes.extend_from_slice(FOUR_HOOK_RECORDS.as_bytes());
        bytes.extend_from_slice(b"[hook \"pre-push\"]\n\tenabled = false\n");
        write(&config, &bytes).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            events(&scratch.env, &bare),
            [off("pre-push", b"local", b"file:config", HookFile::Own)]
        );
        assert!(git_skips(&scratch.env, &bare, "pre-push"));
        bytes.extend_from_slice(b"[hook \"pre-push\"]\n\tenabled\n");
        write(&config, &bytes).unwrap_or_else(|err| panic!("{err}"));
        let listed = git(&scratch, &bare, &["hook", "list", "pre-push"]);
        match listed.status.code() {
            Some(0) => assert!(!git_skips(&scratch.env, &bare, "pre-push")),
            Some(128) => (),
            other => panic!("unexpected git hook list exit: {other:?}"),
        }
        assert_eq!(
            events(&scratch.env, &bare).len(),
            usize::from(!listed.status.success())
        );
        // The hook list may be empty on Git that accepts the valueless key.
        git_ok(
            &scratch,
            &bare,
            ["config", "--remove-section", "hook.wsx-pre-push"],
        )
        .unwrap_or_else(|err| panic!("remove registered hook: {err}"));
        assert_eq!(
            events(&scratch.env, &bare).len(),
            usize::from(!listed.status.success())
        );
        let mut unrelated = b"[hook \"extra\"]\n\tcommand\n\tevent = commit-msg\n".to_vec();
        unrelated.extend_from_slice(&bytes_of(&config));
        write(&config, &unrelated).unwrap_or_else(|err| panic!("write unrelated hook: {err}"));
        assert_eq!(
            events(&scratch.env, &bare).len(),
            usize::from(!listed.status.success()),
            "an unrelated malformed hook must not interrupt the diagnostic"
        );
    }

    /// D-33: the read takes no lock and leaves no file, as the registration's
    /// does not: it answers while `config.lock` is held.
    #[test]
    fn hook_events_are_read_without_locking() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("events-unlocked").expect("scratch");
        let repo = one_commit_repo(&scratch, "repo");
        append_config(&repo, b"[hook \"pre-commit\"]\n\tenabled = false\n");
        let (config, lock) = (repo.join(".git/config"), repo.join(".git/config.lock"));
        write(&lock, b"held by another writer\n").unwrap_or_else(|err| panic!("{err}"));
        let (config_before, names_before) = (bytes_of(&config), git_dir_names(&repo));
        let found = events(&scratch.env, &repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(bytes_of(&config), config_before);
        assert_eq!(bytes_of(&lock), b"held by another writer\n");
        assert_eq!(git_dir_names(&repo), names_before);
    }
}
