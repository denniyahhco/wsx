//! The one constructor of `git` child processes.
//!
//! `Git` owns an explicit environment snapshot instead of reading the process
//! environment per call, so what a child sees is decided in one place and can
//! be tested without mutating the process. Every child starts from an empty
//! environment plus that snapshot and runs in an explicit working directory.
//! Every child but `run_with_input`'s reads stdin from `/dev/null`; that one
//! gets a fixed buffer and then EOF, so no git child can stop to wait for
//! input. Every child is killed once it runs past `CHILD_DEADLINE`, so no
//! read can hang the run.
//! Arguments pass through `Command::args`, never through a shell.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::repo::Repo;
use super::{Error, render_argv};

/// Git 2.55 is the first release with event-wide suppression for configured
/// hooks during cut replay. Check the runtime floor on the first Git spawn.
const MIN_GIT_VERSION: (u32, u32) = (2, 55);

/// What wsx needs from Git for some of its commands.
#[derive(Debug)]
pub struct GitRequirement {
    /// The stable name a report gives the requirement.
    pub name: &'static str,
    /// The first (major, minor) that meets it.
    pub minimum: (u32, u32),
    /// The commands that fail without it.
    pub affects: &'static str,
}

impl GitRequirement {
    /// Whether `version` meets it; one that could not be parsed meets none.
    fn met_by(&self, version: &GitVersion) -> bool {
        version.parsed.is_some_and(|pair| pair >= self.minimum)
    }
}

/// The floor below which no Git child but `git --version` runs.
pub const RUNTIME_FLOOR: GitRequirement = GitRequirement {
    name: "git_runtime",
    minimum: MIN_GIT_VERSION,
    affects: "every Git-backed command",
};

/// Git 2.54 is the first release that runs hooks named in its configuration.
pub const CONFIG_HOOKS: GitRequirement = GitRequirement {
    name: "git_config_hooks",
    minimum: (2, 54),
    affects: "wsx install-hooks",
};

/// Every requirement, in the order reports list them.
pub const GIT_REQUIREMENTS: [GitRequirement; 2] = [RUNTIME_FLOOR, CONFIG_HOOKS];

/// The variables in which git hands one command's configuration to its
/// children: `git -c` writes the first, and a caller sets the second with
/// its `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>` pairs.
const COMMAND_CONFIG_VARS: [&str; 2] = ["GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT"];

/// How long one git child may run before wsx kills it and fails with
/// `Error::GitTimedOut`, so a read git itself would block on (a fifo where a
/// ref or config file it opens should be) stops the run instead of hanging
/// it (D-39, the operator, 2026-11-18). `Repo::discover` holds gix's
/// in-process open of the repository to the same limit.
pub(super) const CHILD_DEADLINE: Duration = Duration::from_secs(10);

/// How often `collect` looks for the exit of a child that has closed its
/// output: git exits as it closes them, so a short interval adds no time a
/// spawn notices (1 ms added about 0.8 ms per child on the host, 2026-11-18).
const EXIT_POLL: Duration = Duration::from_micros(50);

/// The first line of `output`, trimmed, lossily decoded.
fn first_line(output: &[u8]) -> String {
    String::from_utf8_lossy(output)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// One dot-separated version part as a number: ASCII digits only.
fn version_part(part: Option<&str>) -> Option<u32> {
    let part = part?;
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// The (major, minor) of `git --version` output: the first line's token after
/// `git version `, its first two dot-separated parts. Anything after them
/// (`.windows.1`, ` (Apple Git-155)`) is ignored. `None` when the output does
/// not have that shape.
fn parse_git_version(output: &[u8]) -> Option<(u32, u32)> {
    let line = first_line(output);
    let token = line
        .strip_prefix("git version ")?
        .split_whitespace()
        .next()?;
    let mut parts = token.split('.');
    Some((version_part(parts.next())?, version_part(parts.next())?))
}

/// What a refusal names as the version found, including a vendor suffix.
fn reported_version(output: &[u8]) -> String {
    let line = first_line(output);
    match line.strip_prefix("git version ") {
        Some(token) => token.to_owned(),
        None => line,
    }
}

/// The version a `git` binary reported, not judged.
#[derive(Clone, Debug)]
pub struct GitVersion {
    /// The version as printed, vendor suffix included; the whole first line
    /// when it is not a version.
    pub reported: String,
    /// Its (major, minor), or `None` when the text has none.
    pub parsed: Option<(u32, u32)>,
}

impl GitVersion {
    /// The version in `output`, the stdout of `git --version`.
    fn read(output: &[u8]) -> GitVersion {
        GitVersion {
            reported: reported_version(output),
            parsed: parse_git_version(output),
        }
    }

    /// The requirements this version misses, in table order.
    pub fn unmet(&self) -> Vec<&'static GitRequirement> {
        GIT_REQUIREMENTS
            .iter()
            .filter(|requirement| !requirement.met_by(self))
            .collect()
    }
}

/// The error that stops every other Git child, when `version` misses the
/// runtime floor.
fn refusal(version: &GitVersion) -> Option<Error> {
    if RUNTIME_FLOOR.met_by(version) {
        return None;
    }
    Some(Error::GitTooOld {
        found: version.reported.clone(),
        required: RUNTIME_FLOOR.minimum,
    })
}

/// Runs `command` (whose arguments are `argv`) in `worktree` and returns its
/// stdout. A child that cannot be started is `Error::Io`; one that does not
/// exit 0, a signal-killed one included, is `Error::GitFailed` carrying its
/// argv, exit code (`None` for a signal) and stderr; one still running after
/// `deadline` is killed and is `Error::GitTimedOut`.
fn finish(
    command: Command,
    argv: Vec<OsString>,
    worktree: &Path,
    deadline: Duration,
) -> Result<Vec<u8>, Error> {
    let finished = collect(command, &argv, worktree, deadline, None)?;
    exited_zero(finished.output, argv)
}

/// What `collect` saw of a child that ended within its deadline.
struct Finished {
    /// The child's exit status, stdout and stderr.
    output: Output,
    /// How writing its stdin went; `Ok` when it was given none.
    written: std::io::Result<()>,
}

/// Which pipe a reader thread drained.
enum Stream {
    Stdout,
    Stderr,
}

/// Starts `command` with stdout and stderr piped and, when `input` is given,
/// its bytes on stdin followed by EOF, and waits at most `deadline` for the
/// child to exit. Each pipe is drained on its own thread, so no output size
/// can block the child against the wait. A child still running at the
/// deadline is killed and reaped and is `Error::GitTimedOut`; a child that
/// cannot be started, read or waited on is `Error::Io` naming `argv`.
fn collect(
    mut command: Command,
    argv: &[OsString],
    worktree: &Path,
    deadline: Duration,
    input: Option<Vec<u8>>,
) -> Result<Finished, Error> {
    let started = Instant::now();
    let io_failed = |what: &str, source: std::io::Error| Error::Io {
        what: format!("{what} git {} in {}", render_argv(argv), worktree.display()),
        source,
    };
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|source| io_failed("spawn", source))?;
    let writer = match input {
        Some(bytes) => {
            let Some(mut pipe) = child.stdin.take() else {
                return Err(io_failed(
                    "open the stdin of",
                    std::io::Error::other("the child has no stdin pipe"),
                ));
            };
            // The pipe moves into the writer and drops when it returns,
            // which closes the child's stdin.
            Some(thread::spawn(move || pipe.write_all(&bytes)))
        }
        None => None,
    };
    let (sender, drained) = mpsc::channel();
    if let Some(mut pipe) = child.stdout.take() {
        let sender = sender.clone();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = pipe.read_to_end(&mut bytes).map(|_| bytes);
            let _ = sender.send((Stream::Stdout, read));
        });
    }
    if let Some(mut pipe) = child.stderr.take() {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = pipe.read_to_end(&mut bytes).map(|_| bytes);
            let _ = sender.send((Stream::Stderr, read));
        });
    }
    let timed_out = |child: &mut Child| {
        // Best effort: the child may have exited since the last look, and
        // either way the run fails with the limit.
        let _ = child.kill();
        let _ = child.wait();
        Error::GitTimedOut {
            argv: argv.to_vec(),
            after: deadline,
        }
    };
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        let left = deadline.saturating_sub(started.elapsed());
        match drained.recv_timeout(left) {
            Ok((stream, read)) => {
                let bytes = read.map_err(|source| io_failed("read the output of", source))?;
                match stream {
                    Stream::Stdout => stdout = bytes,
                    Stream::Stderr => stderr = bytes,
                }
            }
            Err(RecvTimeoutError::Timeout) => return Err(timed_out(&mut child)),
            Err(RecvTimeoutError::Disconnected) => {
                return Err(io_failed(
                    "read the output of",
                    std::io::Error::other("an output reader panicked"),
                ));
            }
        }
    }
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|source| io_failed("wait for", source))?
        {
            break status;
        }
        if started.elapsed() >= deadline {
            return Err(timed_out(&mut child));
        }
        thread::sleep(EXIT_POLL);
    };
    let written = match writer.map(thread::JoinHandle::join) {
        None | Some(Ok(Ok(()))) => Ok(()),
        Some(Ok(Err(source))) => Err(source),
        Some(Err(_)) => Err(std::io::Error::other("the stdin writer panicked")),
    };
    Ok(Finished {
        output: Output {
            status,
            stdout,
            stderr,
        },
        written,
    })
}

/// The stdout of a child that exited 0; any other exit, a signal-killed one
/// included, is `Error::GitFailed` carrying `argv`, the exit code (`None`
/// for a signal) and stderr.
fn exited_zero(output: Output, argv: Vec<OsString>) -> Result<Vec<u8>, Error> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(Error::GitFailed {
            argv,
            status: output.status.code(),
            stderr: output.stderr,
        })
    }
}

/// A `git` child for `args` in `worktree`: an empty environment plus `env`,
/// `worktree` as its working directory, stdin from `/dev/null`.
fn child<'a>(
    worktree: &Path,
    args: &[OsString],
    env: impl Iterator<Item = &'a (OsString, OsString)>,
) -> Command {
    let mut command = Command::new("git");
    command
        .env_clear()
        .envs(env.map(|(key, value)| (key, value)))
        .current_dir(worktree)
        .stdin(Stdio::null())
        .args(args);
    command
}

/// Runs the `git` binary with a fixed environment snapshot.
///
/// A child aimed at wsx's own worktree gets the whole snapshot, so inside a
/// hook it sees the hook's `GIT_DIR` and `GIT_INDEX_FILE` exactly as git set
/// them. A child aimed at any other worktree loses every variable
/// `git rev-parse --local-env-vars` lists, so a hook's repository and index
/// never redirect it. The helper adds nothing to what the caller asked for:
/// no hook-skipping flag and no signing override.
///
/// The git version check and the `--local-env-vars` list are cached per
/// helper, not per process: each helper resolves `git` through its own
/// snapshot's PATH, so two helpers may run two different binaries, and what
/// one of them learned says nothing about the other. Production builds one
/// helper per process (`Git::from_process`), so there each runs once per
/// process, as CONTEXT decides.
pub struct Git {
    /// The complete environment every child gets, as ordered key/value pairs.
    env: Vec<(OsString, OsString)>,
    /// wsx's own worktree, canonical; `None` counts every target as another
    /// worktree.
    own_worktree: Option<PathBuf>,
    /// Whether children aimed at another worktree lose git's
    /// `--local-env-vars` list; always `true` outside the leak control.
    remove_local_env: bool,
    /// What `git --version` printed, fetched on first need and not judged.
    version: OnceLock<GitVersion>,
    /// The names `git rev-parse --local-env-vars` printed, fetched on first
    /// need.
    local_env_vars: OnceLock<Vec<OsString>>,
    /// How long one child may run; `CHILD_DEADLINE` outside the tests.
    deadline: Duration,
    /// Whether every child gets `GIT_NO_REPLACE_OBJECTS=1`, set after the
    /// scrub: git lists the variable in `--local-env-vars`, so a snapshot
    /// pair would be stripped from every child aimed at another worktree.
    /// git passes it on to the hooks and nested git calls of its children.
    replace_objects_off: bool,
    /// Whether every child gets `GIT_NO_LAZY_FETCH=1`, set after the scrub
    /// as the variable above is and passed on in the same way.
    lazy_fetch_off: bool,
}

impl Git {
    /// A helper whose children see exactly `env`.
    pub fn new(env: Vec<(OsString, OsString)>) -> Git {
        Git {
            env,
            own_worktree: None,
            remove_local_env: true,
            version: OnceLock::new(),
            local_env_vars: OnceLock::new(),
            deadline: CHILD_DEADLINE,
            replace_objects_off: false,
            lazy_fetch_off: false,
        }
    }

    /// This helper with replace refs off: every child it builds, aimed at
    /// any worktree, the version check and the `--local-env-vars` query
    /// included, runs with `GIT_NO_REPLACE_OBJECTS=1` in its environment, so
    /// a replace ref written while wsx runs changes nothing git reads or
    /// writes for it. The variable is set on each child after the
    /// local-env scrub, never added to the snapshot, which that scrub would
    /// strip from children aimed at another worktree. The snapshot, own
    /// worktree, removal switch, deadline and the cached version check and
    /// variable list carry over: both depend only on the snapshot's PATH,
    /// which is unchanged.
    pub fn with_replace_objects_off(&self) -> Git {
        Git {
            env: self.env.clone(),
            own_worktree: self.own_worktree.clone(),
            remove_local_env: self.remove_local_env,
            version: self.version.clone(),
            local_env_vars: self.local_env_vars.clone(),
            deadline: self.deadline,
            replace_objects_off: true,
            lazy_fetch_off: self.lazy_fetch_off,
        }
    }

    /// This helper with lazy fetching off: every child it builds, aimed at any
    /// worktree, runs with `GIT_NO_LAZY_FETCH=1` in its environment, so in a
    /// partial clone a missing object fails the child instead of being fetched
    /// from the promisor remote (D-29). It holds for the children that do not
    /// pass `--no-lazy-fetch` themselves and for git's own nested calls.
    /// Everything else carries over, as in `with_replace_objects_off`.
    pub fn with_lazy_fetch_off(&self) -> Git {
        Git {
            lazy_fetch_off: true,
            replace_objects_off: self.replace_objects_off,
            ..self.with_replace_objects_off()
        }
    }

    /// Whether this helper's children fetch nothing (`with_lazy_fetch_off`).
    pub(super) fn lazy_fetch_is_off(&self) -> bool {
        self.lazy_fetch_off
    }

    /// This helper with `GIT_INDEX_FILE` dropped from its snapshot, so every
    /// child it builds uses the standard index of the worktree it runs in.
    /// The own worktree keeps the whole snapshot otherwise, and `git worktree
    /// add` run there would fill the caller's index in place of the new
    /// worktree's. Everything else carries over, as in
    /// `with_replace_objects_off`.
    pub fn with_standard_index(&self) -> Git {
        Git {
            env: self
                .env
                .iter()
                .filter(|(key, _)| key != "GIT_INDEX_FILE")
                .cloned()
                .collect(),
            own_worktree: self.own_worktree.clone(),
            remove_local_env: self.remove_local_env,
            version: self.version.clone(),
            local_env_vars: self.local_env_vars.clone(),
            deadline: self.deadline,
            replace_objects_off: self.replace_objects_off,
            lazy_fetch_off: self.lazy_fetch_off,
        }
    }

    /// `command` with `GIT_NO_REPLACE_OBJECTS=1` added when this helper has
    /// replace refs off and `GIT_NO_LAZY_FETCH=1` when it has lazy fetching
    /// off; applied after the snapshot or its scrub.
    fn object_settings(&self, mut command: Command) -> Command {
        if self.replace_objects_off {
            command.env("GIT_NO_REPLACE_OBJECTS", "1");
        }
        if self.lazy_fetch_off {
            command.env("GIT_NO_LAZY_FETCH", "1");
        }
        command
    }

    /// A helper whose children see exactly `env`, with `repo`'s worktree
    /// (when it has one) as wsx's own worktree. When `env` sets
    /// `GIT_WORK_TREE` without `GIT_DIR`, `GIT_DIR` is added as `repo`'s git
    /// dir: git found that git dir from wsx's start directory, while a child
    /// runs in the worktree and would find the repository there instead.
    pub fn for_repo(mut env: Vec<(OsString, OsString)>, repo: &Repo) -> Git {
        let set = |name: &str| env.iter().any(|(key, _)| key == name);
        if set("GIT_WORK_TREE") && !set("GIT_DIR") {
            env.push(("GIT_DIR".into(), repo.git_dir().into()));
        }
        let git = Git::new(env);
        match repo.worktree() {
            Some(worktree) => git.with_own_worktree(worktree.to_path_buf()),
            None => git,
        }
    }

    /// The production helper: a snapshot of the process environment, taken
    /// once, here, with `repo`'s worktree (when it has one) as wsx's own
    /// worktree. Inside a hook the snapshot carries the hook's `GIT_DIR` and
    /// `GIT_INDEX_FILE`, which children aimed at that worktree keep and
    /// children aimed at any other worktree lose.
    pub fn from_process(repo: &Repo) -> Git {
        Git::for_repo(std::env::vars_os().collect(), repo)
    }

    /// This helper with `worktree` as wsx's own worktree, whose children keep
    /// the whole snapshot. `worktree` is expected canonical (`Repo::worktree()`
    /// is) and must be a worktree root: own-versus-other is exact canonical
    /// equality, so a subdirectory of the own worktree counts as another
    /// worktree and loses the hook's environment (the safe direction). Without
    /// an own worktree every child counts as aimed at another worktree.
    pub fn with_own_worktree(self, worktree: PathBuf) -> Git {
        Git {
            own_worktree: Some(worktree),
            ..self
        }
    }

    /// Whether `worktree` is wsx's own worktree: `worktree` canonicalised
    /// (`Error::Io` on failure, as `command` reports it) and compared for
    /// exact equality with the own worktree, the same rule the spawner's
    /// scrub uses, so a subdirectory of the own worktree is another worktree.
    /// Without an own worktree it is `false`.
    pub fn is_own_worktree(&self, worktree: &Path) -> Result<bool, Error> {
        let target = std::fs::canonicalize(worktree).map_err(|source| Error::Io {
            what: format!("canonicalize {}", worktree.display()),
            source,
        })?;
        Ok(self.own_worktree.as_deref() == Some(target.as_path()))
    }

    /// This helper with the removal switched off, so every child keeps the
    /// whole snapshot. It exists only for the leak control that proves the
    /// hook tests detect a leak, and is not in the shipped binary.
    #[cfg(test)]
    pub fn with_removal_disabled(self) -> Git {
        Git {
            remove_local_env: false,
            ..self
        }
    }

    /// This helper with `deadline` in place of `CHILD_DEADLINE`, so the
    /// tests of the limit need not wait ten seconds. Not in the shipped
    /// binary.
    #[cfg(test)]
    pub fn with_deadline(self, deadline: Duration) -> Git {
        Git { deadline, ..self }
    }

    /// A child for `args` in `worktree` with the whole snapshot: an empty
    /// environment plus every snapshot pair, `worktree` as its working
    /// directory, stdin from `/dev/null`; plus `object_settings`.
    fn base_command(&self, worktree: &Path, args: &[OsString]) -> Command {
        self.object_settings(child(worktree, args, self.env.iter()))
    }

    /// The names `git rev-parse --local-env-vars` prints, queried through
    /// `base_command` in `worktree` on first need and cached. A query that
    /// cannot be started is `Error::Io`; a non-zero exit or a signal is
    /// `Error::GitFailed` naming this query's argv, and an exit 0 that prints
    /// no name (nothing, or only whitespace) is `Error::GitEmptyOutput`, so no
    /// child aimed at another worktree is built without the list. Git 2.54
    /// always prints the list, so an empty one means a broken or substituted
    /// git, and removing nothing would let a hook's variables through.
    fn removal_list(&self, worktree: &Path) -> Result<&[OsString], Error> {
        if let Some(names) = self.local_env_vars.get() {
            return Ok(names);
        }
        let argv: Vec<OsString> = ["rev-parse", "--local-env-vars"]
            .into_iter()
            .map(OsString::from)
            .collect();
        let stdout = finish(
            self.base_command(worktree, &argv),
            argv.clone(),
            worktree,
            self.deadline,
        )?;
        let names: Vec<OsString> = stdout
            .split(u8::is_ascii_whitespace)
            .filter(|name| !name.is_empty())
            .map(|name| OsStr::from_bytes(name).to_os_string())
            .collect();
        if names.is_empty() {
            return Err(Error::GitEmptyOutput {
                argv,
                expected: "variable names",
            });
        }
        Ok(self.local_env_vars.get_or_init(|| names))
    }

    /// The child for `args` in `worktree`: program `git`, `args` exactly as
    /// given, `worktree` as passed for its working directory, stdin from
    /// `/dev/null`, and an empty environment plus the snapshot. `worktree`
    /// must be a worktree root: it is canonicalised (`Error::Io` on failure)
    /// and compared for exact equality with the own worktree, so a
    /// subdirectory of the own worktree counts as another worktree. A target
    /// that is not the own worktree gets the snapshot without every name on
    /// git's `--local-env-vars` list; never a prefix test, because wsx nests
    /// sibling worktrees inside its own worktree directory. `object_settings`
    /// come after that removal.
    fn command(&self, worktree: &Path, args: &[OsString]) -> Result<Command, Error> {
        let target = std::fs::canonicalize(worktree).map_err(|source| Error::Io {
            what: format!("canonicalize {}", worktree.display()),
            source,
        })?;
        if !self.remove_local_env || self.own_worktree.as_deref() == Some(target.as_path()) {
            return Ok(self.base_command(worktree, args));
        }
        let removed = self.removal_list(worktree)?;
        let kept = self.env.iter().filter(|(key, _)| !removed.contains(key));
        Ok(self.object_settings(child(worktree, args, kept)))
    }

    /// The version of the `git` this helper runs, read with one `git
    /// --version` in `worktree` on first need and cached. It refuses no
    /// version, so a caller can report one that `run` refuses. A child that
    /// cannot start, fails or times out is the error `finish` gives, and is
    /// not cached.
    pub fn version(&self, worktree: &Path) -> Result<&GitVersion, Error> {
        if let Some(version) = self.version.get() {
            return Ok(version);
        }
        let argv = vec![OsString::from("--version")];
        let stdout = finish(
            self.base_command(worktree, &argv),
            argv,
            worktree,
            self.deadline,
        )?;
        Ok(self.version.get_or_init(|| GitVersion::read(&stdout)))
    }

    /// Checks the common floor before running a Git child, on the version
    /// `version` read, so a recovery path that tries another read using this
    /// helper runs no second `--version`.
    fn ensure_version(&self, worktree: &Path) -> Result<(), Error> {
        match refusal(self.version(worktree)?) {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Runs `git <args>` in `worktree` and returns its stdout. `worktree` must
    /// be a worktree root: a child aimed anywhere but wsx's own worktree
    /// (exact canonical equality, so a subdirectory of it counts as another
    /// worktree) loses git's repo-local variables. The first run on a helper
    /// checks the git version first, and a refused check spawns nothing else.
    /// A child that cannot be started is `Error::Io`; one that does not exit 0
    /// is `Error::GitFailed` carrying its argv, exit code and stderr.
    pub fn run<I, S>(&self, worktree: &Path, args: I) -> Result<Vec<u8>, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let argv: Vec<OsString> = args
            .into_iter()
            .map(|arg| arg.as_ref().to_os_string())
            .collect();
        self.ensure_version(worktree)?;
        let command = self.command(worktree, &argv)?;
        finish(command, argv, worktree, self.deadline)
    }

    /// Runs `git <args>` in `worktree` as `run` does, with `var` removed
    /// from the child's environment even when `worktree` is wsx's own
    /// worktree, whose children otherwise keep the whole snapshot. It exists
    /// for three children, all `git config` reads that drop `GIT_CONFIG`,
    /// which `git config` alone honours and which would make it read only
    /// that file, while every other git command, `git push` included, reads
    /// the repository's config (04-17, the operator): `Repo::read_config`;
    /// `Git::local_config_is_set`, the guard's read of `wsx.sourceBranch`
    /// when discovery refused (D-04); and `Repo::hooks_path`, whose `core.hooksPath` git's hook runner
    /// (`git push`, `git commit`) reads from the repository's config as
    /// every other command does, so the value read is the one git's hooks
    /// use. No other child loses a variable its target would keep, but for
    /// `run_without_vars`'s one.
    ///
    /// It returns the child's whole `Output`, whatever its exit, so the
    /// caller can tell git's exit 1 for "no key matched" (nothing printed)
    /// from an exit 1 after records; only a refused version check or a child
    /// that cannot be started is `Err`.
    pub fn run_without_var<I, S>(
        &self,
        worktree: &Path,
        args: I,
        var: &str,
    ) -> Result<Output, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let argv: Vec<OsString> = args
            .into_iter()
            .map(|arg| arg.as_ref().to_os_string())
            .collect();
        self.ensure_version(worktree)?;
        let mut command = self.command(worktree, &argv)?;
        command.env_remove(var);
        Ok(collect(command, &argv, worktree, self.deadline, None)?.output)
    }

    /// Runs `git <args>` in `worktree` as `run_without_var` does, with every
    /// name in `vars` removed from the child's environment, through
    /// `run_output_within` with this helper's deadline. Its one child is
    /// `Repo::push_urls`'s `git remote get-url --push --all`, which drops
    /// `GIT_CONFIG_PARAMETERS` and `GIT_CONFIG_COUNT` so a one-off `-c` or
    /// environment value cannot change the push URLs it reads.
    pub fn run_without_vars<I, S>(
        &self,
        worktree: &Path,
        args: I,
        vars: &[&str],
    ) -> Result<Output, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_output_within(worktree, args, vars, &[], self.deadline)
    }

    /// Runs `git <args>` in `worktree` as `run` does, with every name in
    /// `removed` dropped from the child's environment even when `worktree`
    /// is wsx's own worktree, and each pair in `set` set on that one child
    /// through `Command::env`, after the snapshot, never on wsx's own
    /// process (clippy.toml bans `std::env::set_var`). It waits at most
    /// `deadline` and returns the child's whole `Output`, whatever its exit;
    /// a refused version check, a child that cannot be started, or one past
    /// `deadline` (`Error::GitTimedOut`) is `Err`. At the deadline it kills
    /// the git child only and returns, even while a process that child
    /// started still holds its output pipes. Its callers: `run_without_vars`
    /// (`Repo::push_urls`), `Repo::is_ancestor`, `Repo::fetch_branch` and
    /// `Repo::merge_in`.
    pub fn run_output_within<I, S>(
        &self,
        worktree: &Path,
        args: I,
        removed: &[&str],
        set: &[(&str, &OsStr)],
        deadline: Duration,
    ) -> Result<Output, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let argv: Vec<OsString> = args
            .into_iter()
            .map(|arg| arg.as_ref().to_os_string())
            .collect();
        self.ensure_version(worktree)?;
        let command = self.command_within(worktree, &argv, removed, set)?;
        Ok(collect(command, &argv, worktree, deadline, None)?.output)
    }

    /// The child `run_output_within` runs: `command`'s, with each name in
    /// `removed` dropped and each pair in `set` set on it.
    fn command_within(
        &self,
        worktree: &Path,
        argv: &[OsString],
        removed: &[&str],
        set: &[(&str, &OsStr)],
    ) -> Result<Command, Error> {
        let mut command = self.command(worktree, argv)?;
        for name in removed {
            command.env_remove(name);
        }
        for (name, value) in set {
            command.env(name, value);
        }
        Ok(command)
    }

    /// The snapshot's values of `COMMAND_CONFIG_VARS`, the two variables in
    /// which git carries configuration given for one command, for a read to
    /// set again on its child with `run_output_within`. Both are on git's
    /// `--local-env-vars` list, so `command` drops them from a child aimed
    /// anywhere but wsx's own worktree: right for another worktree's hooks
    /// and index, wrong for a read that must answer what git resolves in the
    /// repository wsx was started in, which in a bare repository has no own
    /// worktree (D-37). The keys and values `GIT_CONFIG_COUNT` counts are not
    /// on that list and stay in every child. Nothing that names a repository
    /// or an index is returned.
    pub(super) fn command_config(&self) -> Vec<(&'static str, &OsStr)> {
        COMMAND_CONFIG_VARS
            .into_iter()
            .filter_map(|name| {
                let (_, value) = self.env.iter().rev().find(|(key, _)| key == name)?;
                Some((name, value.as_os_str()))
            })
            .collect()
    }

    /// The value of `name` a child aimed at `worktree` would inherit from
    /// the snapshot: `None` when the snapshot lacks it or, for a target that
    /// is not wsx's own worktree, when git's `--local-env-vars` list drops
    /// it. Read from the child `command` builds, so it cannot disagree with
    /// the scrub.
    pub(super) fn inherited_var(
        &self,
        worktree: &Path,
        name: &str,
    ) -> Result<Option<OsString>, Error> {
        let command = self.command(worktree, &[])?;
        Ok(command
            .get_envs()
            .find(|(key, _)| *key == OsStr::new(name))
            .and_then(|(_, value)| value.map(OsStr::to_os_string)))
    }

    /// Starts `git <argv>` in `worktree`, built as every other child is
    /// (`command`: the snapshot or its scrub, and replace refs off when this
    /// helper has them off), after the version check, with stdin, stdout and
    /// stderr piped, and hands the running child to the caller, which must
    /// reap it. Its one caller is `Repo::prepare_ref_transaction`, whose
    /// `git update-ref --stdin` child is held open between `prepare` and
    /// `commit`. A child that cannot be started is `Error::Io` naming the
    /// argv.
    pub(super) fn spawn_piped(&self, worktree: &Path, argv: &[OsString]) -> Result<Child, Error> {
        self.ensure_version(worktree)?;
        let mut command = self.command(worktree, argv)?;
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.spawn().map_err(|source| Error::Io {
            what: format!("spawn git {} in {}", render_argv(argv), worktree.display()),
            source,
        })
    }

    /// Runs `git <args>` in `worktree` as `run` does, with `input` on its
    /// stdin: the only child whose stdin is not `/dev/null` (D-33). The
    /// buffer is written whole and the pipe closed, so git reads EOF after it
    /// and never waits for more. The write runs on its own thread while the
    /// child's output is read, so no buffer size can deadlock against a
    /// child that writes before it has read everything.
    ///
    /// A child that cannot be started or waited on is `Error::Io` naming the
    /// argv; one that does not exit 0 is `Error::GitFailed` exactly as `run`
    /// reports it; a failed write with an exit 0 is `Error::Io` naming the
    /// argv; one past the deadline is `Error::GitTimedOut`, as for `run`.
    pub fn run_with_input<I, S>(
        &self,
        worktree: &Path,
        args: I,
        input: &[u8],
    ) -> Result<Vec<u8>, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_with_input_within(worktree, args, input, &[], self.deadline)
    }

    /// Feed stdin to a child with per-call environment settings and a deadline.
    pub(super) fn run_with_input_within<I, S>(
        &self,
        worktree: &Path,
        args: I,
        input: &[u8],
        set: &[(&str, &OsStr)],
        deadline: Duration,
    ) -> Result<Vec<u8>, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let argv: Vec<OsString> = args
            .into_iter()
            .map(|arg| arg.as_ref().to_os_string())
            .collect();
        self.ensure_version(worktree)?;
        let command = self.command_within(worktree, &argv, &[], set)?;
        finish_fed(command, argv, worktree, deadline, input)
    }

    /// Runs `git <args>` in `worktree` as `run_with_input` does, with the names
    /// in `removed` dropped and the pairs in `set` set on that one child, and
    /// takes an error git reports on stderr as a failure even when it exits 0:
    /// `Error::GitFailed` with that exit code (D-44). The child runs in the C
    /// locale, since git translates the word `error`. Its one caller is
    /// `Repo::remerge_paths`: git exits 0 when it cannot write what its re-merge
    /// needs. It is no rule for every child, because git also reports an error
    /// it then works around, such as a damaged commit graph.
    pub(super) fn run_reporting_errors(
        &self,
        worktree: &Path,
        argv: &[OsString],
        input: &[u8],
        removed: &[&str],
        set: &[(&str, &OsStr)],
    ) -> Result<Vec<u8>, Error> {
        self.ensure_version(worktree)?;
        let mut command = self.command_within(worktree, argv, removed, set)?;
        command.env("LC_ALL", "C");
        let input = Some(input.to_vec());
        let finished = collect(command, argv, worktree, self.deadline, input)?;
        if reports_an_error(&finished.output.stderr) {
            return Err(Error::GitFailed {
                argv: argv.to_vec(),
                status: finished.output.status.code(),
                stderr: finished.output.stderr,
            });
        }
        exited_zero(finished.output, argv.to_vec())
    }

    /// Runs `git <args>` in `worktree` as `run` does when `input` is `None`
    /// and as `run_with_input` does when it is `Some`, with each of `vars`
    /// set on that one child through `Command::env`, after the snapshot,
    /// never on wsx's own process (clippy.toml bans `std::env::set_var`).
    /// Its two uses are `Repo::range_commits` and `Repo::commit_paths`,
    /// whose children get `GIT_GRAFT_FILE` and `GIT_SHALLOW_FILE` naming
    /// paths that cannot exist, so a graft or shallow file written after the
    /// guard checked for one cannot shorten the range (D-06).
    pub fn run_setting_vars<I, S>(
        &self,
        worktree: &Path,
        args: I,
        input: Option<&[u8]>,
        vars: &[(&str, &OsStr)],
    ) -> Result<Vec<u8>, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let argv: Vec<OsString> = args
            .into_iter()
            .map(|arg| arg.as_ref().to_os_string())
            .collect();
        self.ensure_version(worktree)?;
        let mut command = self.command(worktree, &argv)?;
        for (name, value) in vars {
            command.env(name, value);
        }
        match input {
            None => finish(command, argv, worktree, self.deadline),
            Some(input) => finish_fed(command, argv, worktree, self.deadline, input),
        }
    }
}

/// Whether git's untranslated `stderr` reports a failure: a line of its own
/// that starts with one of the prefixes git gives an error. A warning or a hint
/// is none, and neither is an alternate object directory that is gone: git
/// goes on without it, and fails by itself when an object it needs was there.
fn reports_an_error(stderr: &[u8]) -> bool {
    stderr.split(|byte| *byte == b'\n').any(|line| {
        let error = [&b"error: "[..], b"fatal: ", b"BUG: "]
            .iter()
            .any(|prefix| line.starts_with(prefix));
        error && !line.starts_with(b"error: object directory ")
    })
}

/// Runs `command`, whose argv is `argv`, with `input` written whole to its
/// stdin, and returns its stdout as `Git::run_with_input` reports it: a
/// child that does not exit 0 is `Error::GitFailed`, and a failed write with
/// an exit 0 is `Error::Io` naming the argv.
fn finish_fed(
    command: Command,
    argv: Vec<OsString>,
    worktree: &Path,
    deadline: Duration,
    input: &[u8],
) -> Result<Vec<u8>, Error> {
    let finished = collect(command, &argv, worktree, deadline, Some(input.to_vec()))?;
    let stdout = exited_zero(finished.output, argv.clone())?;
    finished.written.map_err(|source| Error::Io {
        what: format!(
            "write stdin to git {} in {}",
            render_argv(&argv),
            worktree.display()
        ),
        source,
    })?;
    Ok(stdout)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};
    use std::time::{Duration, Instant};

    use proptest::prelude::*;
    use proptest::test_runner::Config;

    use super::super::Error;
    use super::super::repo::Repo;
    use super::super::testing::{
        self, Env, Scratch, Worktrees, fake_git, fake_git_log, real_git, sh_quote,
    };
    use super::{Git, GitVersion, MIN_GIT_VERSION, parse_git_version, refusal};

    /// Proptest's own default is 256.
    const PROPERTY_CASES: u32 = 2048;

    /// A fake body that answers `--version` with `answer` and execs the real
    /// git for every other call.
    fn version_answer(answer: &str) -> String {
        format!(
            "if [ \"$*\" = \"--version\" ]; then echo '{answer}'; exit 0; fi\nexec {} \"$@\"",
            sh_quote(&real_git())
        )
    }

    /// A fake body that SIGKILLs itself when its arguments are exactly
    /// `argv` and execs the real git otherwise.
    fn kill_on(argv: &str) -> String {
        format!(
            "if [ \"$*\" = \"{argv}\" ]; then kill -KILL $$; fi\nexec {} \"$@\"",
            sh_quote(&real_git())
        )
    }

    /// `git init -q <root>/repo` in the scratch, returning that path.
    fn init_repo(scratch: &Scratch) -> PathBuf {
        let repo = scratch.root.join("repo");
        testing::git_ok(
            scratch,
            &scratch.root,
            [OsString::from("init"), "-q".into(), repo.clone().into()],
        )
        .expect("git init");
        repo
    }

    #[test]
    fn git_version_output_parses_leniently() {
        assert_eq!(parse_git_version(b"git version 2.56.0\n"), Some((2, 56)));
        assert_eq!(
            parse_git_version(b"git version 2.54.0.windows.1\n"),
            Some((2, 54))
        );
        assert_eq!(
            parse_git_version(b"git version 2.55.1 (Apple Git-155)\n"),
            Some((2, 55))
        );
        assert_eq!(parse_git_version(b"git version 2\n"), None);
        assert_eq!(parse_git_version(b"nonsense\n"), None);
    }

    #[test]
    fn git_version_with_a_signed_part_is_refused() {
        assert_eq!(parse_git_version(b"git version 2.+54.0\n"), None);
    }

    #[test]
    fn old_git_refused() {
        let scratch = Scratch::new("old-git").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &version_answer("git version 2.54.0"));
        let result = Git::new(env).run(&repo, ["rev-parse", "--absolute-git-dir"]);
        match result {
            Err(Error::GitTooOld { found, required }) => {
                assert_eq!(found, "2.54.0");
                assert_eq!(required, (2, 55));
            }
            other => panic!("git 2.54.0 must be refused as GitTooOld, got {other:?}"),
        }
        assert_eq!(fake_git_log(&scratch), ["--version"]);
    }

    #[test]
    fn git_2_55_is_accepted() {
        let scratch = Scratch::new("git-2-55").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &version_answer("git version 2.55.0"));
        let stdout = Git::new(env)
            .run(&repo, ["rev-parse", "--absolute-git-dir"])
            .expect("git 2.55.0 is accepted");
        assert_eq!(
            String::from_utf8_lossy(&stdout).trim_end(),
            repo.join(".git").to_string_lossy()
        );
        let lines = fake_git_log(&scratch);
        assert_eq!(lines.first().map(String::as_str), Some("--version"));
        assert_eq!(
            lines.last().map(String::as_str),
            Some("rev-parse --absolute-git-dir")
        );
        let without_list: Vec<&str> = lines
            .iter()
            .map(String::as_str)
            .filter(|line| *line != "rev-parse --local-env-vars")
            .collect();
        assert_eq!(without_list, ["--version", "rev-parse --absolute-git-dir"]);
    }

    #[test]
    fn unparseable_git_version_is_refused() {
        let scratch = Scratch::new("git-nonsense").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &version_answer("nonsense"));
        let result = Git::new(env).run(&repo, ["rev-parse", "--absolute-git-dir"]);
        match result {
            Err(Error::GitTooOld { found, required }) => {
                assert_eq!(found, "nonsense");
                assert_eq!(required, MIN_GIT_VERSION);
            }
            other => panic!("an unreadable version must be refused as GitTooOld, got {other:?}"),
        }
        assert!(
            !fake_git_log(&scratch)
                .iter()
                .any(|line| line == "rev-parse --absolute-git-dir"),
            "the requested command ran after a refused version check"
        );
    }

    #[test]
    fn version_is_checked_once_per_helper() {
        let scratch = Scratch::new("git-version-once").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &format!("exec {} \"$@\"", sh_quote(&real_git())));
        let version_lines = || {
            fake_git_log(&scratch)
                .iter()
                .filter(|line| *line == "--version")
                .count()
        };

        let git = Git::new(env.clone());
        git.run(&repo, ["rev-parse", "--absolute-git-dir"])
            .expect("first run");
        git.run(&repo, ["rev-parse", "--absolute-git-dir"])
            .expect("second run");
        assert_eq!(version_lines(), 1, "one helper checks the version once");

        Git::new(env)
            .run(&repo, ["rev-parse", "--absolute-git-dir"])
            .expect("run on a second helper");
        assert_eq!(version_lines(), 2, "a second helper checks again");
    }

    /// The names of the requirements `version` misses, in the order given.
    fn unmet_names(version: &GitVersion) -> Vec<&'static str> {
        version.unmet().iter().map(|unmet| unmet.name).collect()
    }

    #[test]
    fn each_git_version_has_its_own_diagnoses() {
        let runtime = ("git_runtime", (2, 55), "every Git-backed command");
        let hooks = ("git_config_hooks", (2, 54), "wsx install-hooks");
        let (both, floor) = (vec![runtime, hooks], vec![runtime]);
        for (output, reported, unmet) in [
            ("git version 2.53.0\n", "2.53.0", &both[..]),
            ("git version 2.54.0\n", "2.54.0", &floor),
            ("git version 2.54.9\n", "2.54.9", &floor),
            ("git version 2.54.0.vendor.1\n", "2.54.0.vendor.1", &floor),
            ("git version 2.55.0\n", "2.55.0", &[]),
            ("git version 2.55.0.rc1\n", "2.55.0.rc1", &[]),
            ("git version 2.100.0\n", "2.100.0", &[]),
            ("git version 3.0.0\n", "3.0.0", &[]),
            ("nonsense\n", "nonsense", &both),
            ("", "", &both),
        ] {
            let version = GitVersion::read(output.as_bytes());
            assert_eq!(version.reported, reported, "{output:?}");
            let diagnoses: Vec<_> = version
                .unmet()
                .iter()
                .map(|missed| (missed.name, missed.minimum, missed.affects))
                .collect();
            assert_eq!(diagnoses, unmet, "{output:?}");
        }
    }

    #[test]
    fn version_probe_reports_without_refusing() {
        let scratch = Scratch::new("git-version-probe").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &version_answer("git version 2.54.0"));
        let git = Git::new(env);
        let version = git.version(&repo).expect("the probe refuses nothing");
        assert_eq!(version.reported, "2.54.0");
        assert_eq!(version.parsed, Some((2, 54)));
        for (helper, name) in [
            (&git, "the probed helper"),
            (&git.with_replace_objects_off(), "with replace refs off"),
            (&git.with_standard_index(), "with the standard index"),
            (&git.with_lazy_fetch_off(), "with lazy fetching off"),
        ] {
            let refused = helper.run(&repo, ["rev-parse", "--absolute-git-dir"]);
            assert!(
                matches!(refused, Err(Error::GitTooOld { .. })),
                "{name}: {refused:?}"
            );
        }
        assert_eq!(fake_git_log(&scratch), ["--version"]);
    }

    /// A (major, minor), often beside the two minimums.
    fn version_pair() -> impl Strategy<Value = (u32, u32)> {
        prop_oneof![(0u32..=5, 0u32..=200), (Just(2u32), 52u32..=57)]
    }

    /// What follows the minor version: a patch level, then maybe a vendor's
    /// text.
    fn version_rest() -> &'static str {
        r"\.[0-9]{1,4}([.+ (-][ -~]{0,20})?"
    }

    /// A word that names no (major, minor).
    fn unreadable_version() -> impl Strategy<Value = String> {
        prop_oneof![
            r"[a-z]{1,8}(\.[0-9]{1,3}){0,2}",
            r"[0-9]{1,3}\.?",
            r"[0-9]{1,3}\.[+-][0-9]{1,3}",
        ]
    }

    /// The expected sets are spelled with the two released minimums, not read
    /// from the table, so a changed row fails here.
    #[test]
    fn requirements_are_monotonic() {
        let config = Config {
            cases: PROPERTY_CASES,
            failure_persistence: None,
            ..Config::default()
        };
        proptest!(config, |(
            mut pairs in [version_pair(), version_pair()],
            rests in [version_rest(), version_rest()],
            unreadable in unreadable_version(),
            prefix in prop_oneof![Just("git version "), Just("")],
        )| {
            pairs.sort_unstable();
            let mut unmet = Vec::new();
            for ((major, minor), rest) in pairs.into_iter().zip(&rests) {
                let text = format!("{major}.{minor}{rest}");
                let version = GitVersion::read(format!("git version {text}\n").as_bytes());
                let names = unmet_names(&version);
                let mut expected = Vec::new();
                if major < 2 || (major == 2 && minor < 55) {
                    expected.push("git_runtime");
                }
                if major < 2 || (major == 2 && minor < 54) {
                    expected.push("git_config_hooks");
                }
                prop_assert_eq!(&names, &expected, "{}", text);
                prop_assert_eq!(version.reported.as_str(), text.trim_end());
                prop_assert_eq!(names.contains(&"git_runtime"), refusal(&version).is_some());
                unmet.push(names);
            }
            prop_assert!(
                unmet[1].iter().all(|name| unmet[0].contains(name)),
                "{:?} misses {:?}, the lower {:?} only {:?}",
                pairs[1], unmet[1], pairs[0], unmet[0]
            );

            let version = GitVersion::read(format!("{prefix}{unreadable}\n").as_bytes());
            prop_assert_eq!(unmet_names(&version), ["git_runtime", "git_config_hooks"]);
            prop_assert_eq!(&version.reported, &unreadable);
            prop_assert!(refusal(&version).is_some());
        });
    }

    #[test]
    fn failing_child_reports_argv_status_and_stderr() {
        let scratch = Scratch::new("git-failing-child").expect("scratch");
        let repo = init_repo(&scratch);
        let result =
            Git::new(scratch.env.clone()).run(&repo, ["rev-parse", "--verify", "refs/heads/nope"]);
        match result {
            Err(Error::GitFailed {
                argv,
                status,
                stderr,
            }) => {
                assert_eq!(argv, ["rev-parse", "--verify", "refs/heads/nope"]);
                assert_eq!(status, Some(128));
                assert!(
                    stderr.starts_with(b"fatal: "),
                    "stderr: {}",
                    String::from_utf8_lossy(&stderr)
                );
            }
            other => panic!("a non-zero exit must be GitFailed, got {other:?}"),
        }
    }

    #[test]
    fn signal_killed_child_is_a_failure() {
        let scratch = Scratch::new("git-killed-child").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &kill_on("rev-parse --absolute-git-dir"));
        let result = Git::new(env).run(&repo, ["rev-parse", "--absolute-git-dir"]);
        match result {
            Err(Error::GitFailed { argv, status, .. }) => {
                assert_eq!(argv, ["rev-parse", "--absolute-git-dir"]);
                assert_eq!(status, None, "a signal-killed child has no exit code");
            }
            other => panic!("a signal-killed child must be GitFailed, got {other:?}"),
        }
    }

    /// The planted variables of a hook running in wt1, at the fixture's real
    /// paths.
    fn hook_vars(worktrees: &Worktrees) -> Env {
        let git_dir = worktrees.main.join(".git/worktrees/wt1");
        vec![
            ("GIT_DIR".into(), git_dir.clone().into()),
            ("GIT_INDEX_FILE".into(), git_dir.join("index").into()),
            ("GIT_WORK_TREE".into(), worktrees.wt1.clone().into()),
            ("GIT_PREFIX".into(), OsString::new()),
            ("GIT_CONFIG_PARAMETERS".into(), "'core.abbrev'='12'".into()),
        ]
    }

    /// The scratch environment plus a wt1 hook's variables.
    fn hook_snapshot(scratch: &Scratch, worktrees: &Worktrees) -> Env {
        let mut env = scratch.env.clone();
        env.extend(hook_vars(worktrees));
        env
    }

    /// git's repo-local variable names, queried independently of the helper,
    /// with every planted hook name asserted on it so a vacuous list cannot
    /// pass a removal test.
    fn local_env_var_list(scratch: &Scratch, worktrees: &Worktrees) -> BTreeSet<OsString> {
        let stdout = testing::git_ok(scratch, &scratch.root, ["rev-parse", "--local-env-vars"])
            .expect("git rev-parse --local-env-vars");
        let names: BTreeSet<OsString> = String::from_utf8(stdout)
            .expect("the list is ASCII")
            .split_ascii_whitespace()
            .map(OsString::from)
            .collect();
        for (name, _) in hook_vars(worktrees) {
            assert!(names.contains(&name), "{name:?} is not on {names:?}");
        }
        names
    }

    /// `env` as a key-to-value map: environment order carries no meaning.
    fn env_map(env: &Env) -> BTreeMap<OsString, OsString> {
        env.iter().cloned().collect()
    }

    /// The environment a built command sets, as a map. Panics on a removal
    /// entry: after `env_clear` the helper only ever adds pairs.
    fn command_env(command: &std::process::Command) -> BTreeMap<OsString, OsString> {
        command
            .get_envs()
            .map(|(key, value)| {
                let value = value.unwrap_or_else(|| panic!("{key:?} is marked for removal"));
                (key.to_os_string(), value.to_os_string())
            })
            .collect()
    }

    /// `snapshot` without the names on `removed`.
    fn without(snapshot: &Env, removed: &BTreeSet<OsString>) -> BTreeMap<OsString, OsString> {
        env_map(snapshot)
            .into_iter()
            .filter(|(key, _)| !removed.contains(key))
            .collect()
    }

    #[test]
    fn sibling_target_removes_local_env_vars() {
        let scratch = Scratch::new("env-sibling").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).expect("linked worktrees");
        let snapshot = hook_snapshot(&scratch, &worktrees);
        let removed = local_env_var_list(&scratch, &worktrees);
        let git = Git::new(snapshot.clone()).with_own_worktree(worktrees.wt1.clone());

        let command = git
            .command(&worktrees.wt2, &["status".into()])
            .expect("build the child");
        let env = command_env(&command);
        for name in &removed {
            assert!(
                !env.contains_key(name),
                "{name:?} reached a sibling's child"
            );
        }
        assert_eq!(env, without(&snapshot, &removed));
    }

    #[test]
    fn own_target_through_a_symlink_keeps_the_env() {
        let scratch = Scratch::new("env-own-symlink").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).expect("linked worktrees");
        let link = scratch.root.join("wt1-link");
        std::os::unix::fs::symlink(&worktrees.wt1, &link).expect("symlink wt1-link -> wt1");
        let snapshot = hook_snapshot(&scratch, &worktrees);
        let git = Git::new(snapshot.clone()).with_own_worktree(worktrees.wt1.clone());

        let command = git
            .command(&link, &["status".into()])
            .expect("build the child");
        assert_eq!(command.get_current_dir(), Some(link.as_path()));
        let env = command_env(&command);
        assert!(env.contains_key(&OsString::from("GIT_DIR")));
        assert_eq!(env, env_map(&snapshot));
    }

    #[test]
    fn is_own_worktree_compares_canonical_roots() {
        let scratch = Scratch::new("own-worktree").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).expect("linked worktrees");
        let link = scratch.root.join("wt1-link");
        std::os::unix::fs::symlink(&worktrees.wt1, &link).expect("symlink wt1-link -> wt1");
        let subdir = worktrees.wt1.join("sub");
        fs::create_dir_all(&subdir).expect("create wt1/sub");
        let git = Git::new(scratch.env.clone()).with_own_worktree(worktrees.wt1.clone());
        let own = |path: &Path| {
            git.is_own_worktree(path)
                .unwrap_or_else(|err| panic!("is_own_worktree {}: {err}", path.display()))
        };
        assert!(own(&link), "the own root through a symlink");
        assert!(!own(&subdir), "a subdirectory of the own root");
        assert!(!own(&worktrees.main), "a sibling worktree");
    }

    #[test]
    fn nested_sibling_counts_as_another_worktree() {
        let scratch = Scratch::new("env-nested").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).expect("linked worktrees");
        assert!(
            worktrees.wt2.starts_with(&worktrees.main),
            "wt2 {} must be nested in main {}",
            worktrees.wt2.display(),
            worktrees.main.display()
        );
        let snapshot = hook_snapshot(&scratch, &worktrees);
        let removed = local_env_var_list(&scratch, &worktrees);
        let git = Git::new(snapshot.clone()).with_own_worktree(worktrees.main.clone());

        let command = git
            .command(&worktrees.wt2, &["status".into()])
            .expect("build the child");
        let env = command_env(&command);
        for name in &removed {
            assert!(
                !env.contains_key(name),
                "{name:?} reached a nested sibling's child"
            );
        }
        assert_eq!(env, without(&snapshot, &removed));
    }

    #[test]
    fn child_gets_exact_argv_cwd_and_no_bypass() {
        let scratch = Scratch::new("env-exact").expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).expect("linked worktrees");
        let snapshot = hook_snapshot(&scratch, &worktrees);
        let removed = local_env_var_list(&scratch, &worktrees);
        let git = Git::new(snapshot.clone()).with_own_worktree(worktrees.wt1.clone());
        let args: Vec<OsString> = ["commit", "-q", "-m", "message"]
            .into_iter()
            .map(OsString::from)
            .collect();

        for (target, expected_env) in [
            (&worktrees.wt2, without(&snapshot, &removed)),
            (&worktrees.wt1, env_map(&snapshot)),
        ] {
            let command = git.command(target, &args).expect("build the child");
            assert_eq!(command.get_program(), "git");
            assert_eq!(command.get_args().collect::<Vec<_>>(), args);
            assert_eq!(command.get_current_dir(), Some(target.as_path()));
            assert_eq!(
                command_env(&command),
                expected_env,
                "env for {}",
                target.display()
            );
        }
    }

    #[test]
    fn killed_list_query_is_a_failure_naming_its_argv() {
        let scratch = Scratch::new("env-list-killed").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &kill_on("rev-parse --local-env-vars"));
        let result = Git::new(env).run(&repo, ["rev-parse", "--absolute-git-dir"]);
        match result {
            Err(Error::GitFailed { argv, status, .. }) => {
                assert_eq!(argv, ["rev-parse", "--local-env-vars"]);
                assert_eq!(status, None, "a signal-killed child has no exit code");
            }
            other => panic!("a killed list query must be GitFailed naming it, got {other:?}"),
        }
        assert!(
            !fake_git_log(&scratch)
                .iter()
                .any(|line| line == "rev-parse --absolute-git-dir"),
            "the requested command ran without the removal list"
        );
    }

    /// The empty blob's id: what `git hash-object --stdin` prints for a
    /// stdin that holds nothing, `/dev/null` included.
    const EMPTY_BLOB: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

    /// The bytes a parent feeds its re-executed child's stdin.
    const STDIN_MARKER: &[u8] = b"wsx-stdin-marker\n";

    /// The value of the child's `key` marker after asserting it exited 0;
    /// either failure prints both of the child's streams.
    fn child_fact(output: &Output, key: &str) -> String {
        assert_eq!(
            output.status.code(),
            Some(0),
            "the child failed\n--- stdout ---\n{}\n--- stderr ---\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        testing::marker(output, key).unwrap_or_else(|err| panic!("{err}"))
    }

    #[test]
    fn children_get_null_stdin() {
        let scratch = Scratch::new("null-stdin").expect("scratch");
        let repo = init_repo(&scratch);
        let output = testing::reexec(
            "git::spawn::tests::null_stdin_child",
            &scratch.env,
            &repo,
            STDIN_MARKER,
        )
        .expect("re-execute the child");
        assert_eq!(child_fact(&output, "stdin_blob"), EMPTY_BLOB);
    }

    #[test]
    #[ignore = "child half of children_get_null_stdin; runs only when re-executed"]
    fn null_stdin_child() {
        let cwd = std::env::current_dir().expect("read the working directory");
        let repo = Repo::discover(&cwd).expect("discover the child's repository");
        let worktree = repo.worktree().expect("the repository has a worktree");
        let stdout = Git::from_process(&repo)
            .run(worktree, ["hash-object", "--stdin"])
            .expect("git hash-object --stdin through the helper");
        testing::child_print("stdin_blob", String::from_utf8_lossy(&stdout).trim());
    }

    /// The buffer `input_child` hands `run_with_input`.
    const INPUT: &[u8] = b"wsx-input\n";

    /// How long `input_child` may run: a child left waiting on an open stdin
    /// is killed, so a hang fails the test instead of the suite.
    const INPUT_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

    /// The id `git hash-object` prints for a file `<root>/<name>` holding
    /// `bytes`.
    fn hash_of(scratch: &Scratch, name: &str, bytes: &[u8]) -> String {
        let file = scratch.root.join(name);
        testing::write(&file, bytes).expect("write the file to hash");
        let id = testing::git_ok(
            scratch,
            &scratch.root,
            [OsString::from("hash-object"), file.into()],
        )
        .expect("git hash-object <file>");
        String::from_utf8_lossy(&id).trim().to_owned()
    }

    /// `run_without_var` hides exactly the variable it names from a child
    /// aimed at wsx's own worktree, which otherwise keeps the whole snapshot:
    /// the fake git's `env` lacks `GIT_CONFIG` and still holds
    /// `WSX_TEST_KEEP`. Control: through `run` the same child shows both.
    #[test]
    fn run_without_var_hides_only_that_variable() {
        let scratch = Scratch::new("run-without-var").expect("scratch");
        let mut env = fake_git(
            &scratch,
            "if [ \"$*\" = \"--version\" ]; then echo 'git version 2.55.0'; exit 0; fi\nenv",
        );
        env.push(("GIT_CONFIG".into(), "x".into()));
        env.push(("WSX_TEST_KEEP".into(), "1".into()));
        let git = Git::new(env).with_own_worktree(scratch.root.clone());
        let lines = |stdout: Vec<u8>| -> BTreeSet<String> {
            String::from_utf8_lossy(&stdout)
                .lines()
                .map(str::to_owned)
                .collect()
        };

        let without = lines(
            git.run_without_var(&scratch.root, ["status"], "GIT_CONFIG")
                .unwrap_or_else(|err| panic!("run_without_var: {err}"))
                .stdout,
        );
        assert!(
            !without.iter().any(|line| line.starts_with("GIT_CONFIG=")),
            "the child of run_without_var(GIT_CONFIG) saw GIT_CONFIG: {without:?}"
        );
        assert!(
            without.contains("WSX_TEST_KEEP=1"),
            "the child of run_without_var(GIT_CONFIG) lost WSX_TEST_KEEP: {without:?}"
        );

        let with = lines(
            git.run(&scratch.root, ["status"])
                .unwrap_or_else(|err| panic!("run: {err}")),
        );
        assert!(
            with.contains("GIT_CONFIG=x") && with.contains("WSX_TEST_KEEP=1"),
            "the child of run lacks GIT_CONFIG=x or WSX_TEST_KEEP=1: {with:?}"
        );
    }

    /// `run_without_vars`, now through `run_output_within`, still removes
    /// each name it is given from a child aimed at wsx's own worktree, which
    /// otherwise keeps the whole snapshot, and keeps every other name.
    #[test]
    fn run_without_vars_still_removes_its_names() {
        let scratch = Scratch::new("run-without-vars").expect("scratch");
        let mut env = fake_git(
            &scratch,
            "if [ \"$*\" = \"--version\" ]; then echo 'git version 2.55.0'; exit 0; fi\nenv",
        );
        env.push(("GIT_CONFIG_PARAMETERS".into(), "'a.b'='c'".into()));
        env.push(("GIT_CONFIG_COUNT".into(), "0".into()));
        env.push(("WSX_TEST_KEEP".into(), "1".into()));
        let git = Git::new(env).with_own_worktree(scratch.root.clone());

        let output = git
            .run_without_vars(
                &scratch.root,
                ["remote"],
                &["GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT"],
            )
            .unwrap_or_else(|err| panic!("run_without_vars: {err}"));
        let lines: BTreeSet<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        for name in ["GIT_CONFIG_PARAMETERS=", "GIT_CONFIG_COUNT="] {
            assert!(
                !lines.iter().any(|line| line.starts_with(name)),
                "the child saw {name}: {lines:?}"
            );
        }
        assert!(
            lines.contains("WSX_TEST_KEEP=1"),
            "the child lost WSX_TEST_KEEP: {lines:?}"
        );
    }

    /// The deadline the limit tests give the helper.
    const TEST_DEADLINE: Duration = Duration::from_millis(500);
    /// Well under the fake git's sleep, well over `TEST_DEADLINE`.
    const STOPPED_WITHIN: Duration = Duration::from_secs(3);

    /// A fake git that passes the version check and then sleeps for five
    /// seconds, far past `TEST_DEADLINE`, before exiting 0.
    fn sleeping_git(scratch: &Scratch) -> Vec<(OsString, OsString)> {
        fake_git(
            scratch,
            "if [ \"$*\" = \"--version\" ]; then echo 'git version 2.55.0'; exit 0; fi\nexec sleep 5",
        )
    }

    /// Fails unless `result` is `Error::GitTimedOut` for `args` after
    /// `TEST_DEADLINE`, returned within `STOPPED_WITHIN` of `started`.
    fn assert_timed_out<T: std::fmt::Debug>(
        result: Result<T, Error>,
        args: &[&str],
        started: Instant,
    ) {
        let elapsed = started.elapsed();
        match result {
            Err(Error::GitTimedOut { argv, after }) => {
                let expected: Vec<OsString> = args.iter().map(OsString::from).collect();
                assert_eq!(argv, expected, "GitTimedOut names the wrong argv");
                assert_eq!(after, TEST_DEADLINE, "GitTimedOut names the wrong limit");
            }
            other => panic!("expected GitTimedOut for {args:?}, got {other:?}"),
        }
        assert!(
            elapsed < STOPPED_WITHIN,
            "the child was stopped after {elapsed:?}, not near {TEST_DEADLINE:?}"
        );
    }

    /// A child that runs past the deadline is killed and the run fails,
    /// never waits for it.
    #[test]
    fn run_stops_a_child_past_its_deadline() {
        let scratch = Scratch::new("run-deadline").expect("scratch");
        let git = Git::new(sleeping_git(&scratch))
            .with_own_worktree(scratch.root.clone())
            .with_deadline(TEST_DEADLINE);
        let started = Instant::now();
        assert_timed_out(git.run(&scratch.root, ["status"]), &["status"], started);
    }

    /// The config read's runner stops a child past the deadline as `run`
    /// does.
    #[test]
    fn run_without_var_stops_a_child_past_its_deadline() {
        let scratch = Scratch::new("run-without-var-deadline").expect("scratch");
        let git = Git::new(sleeping_git(&scratch))
            .with_own_worktree(scratch.root.clone())
            .with_deadline(TEST_DEADLINE);
        let started = Instant::now();
        assert_timed_out(
            git.run_without_var(&scratch.root, ["config"], "GIT_CONFIG"),
            &["config"],
            started,
        );
    }

    /// The batch runner stops a child past the deadline as `run` does, even
    /// one that never reads its stdin.
    #[test]
    fn run_with_input_stops_a_child_past_its_deadline() {
        let scratch = Scratch::new("run-with-input-deadline").expect("scratch");
        let git = Git::new(sleeping_git(&scratch))
            .with_own_worktree(scratch.root.clone())
            .with_deadline(TEST_DEADLINE);
        let started = Instant::now();
        assert_timed_out(
            git.run_with_input(&scratch.root, ["cat-file", "--batch"], b"HEAD\n"),
            &["cat-file", "--batch"],
            started,
        );
    }

    /// Control: a child that finishes within the deadline returns its
    /// output.
    #[test]
    fn run_keeps_a_child_within_its_deadline() {
        let scratch = Scratch::new("run-within-deadline").expect("scratch");
        let env = fake_git(
            &scratch,
            "if [ \"$*\" = \"--version\" ]; then echo 'git version 2.55.0'; exit 0; fi\necho done",
        );
        let git = Git::new(env)
            .with_own_worktree(scratch.root.clone())
            .with_deadline(TEST_DEADLINE);
        let stdout = git
            .run(&scratch.root, ["status"])
            .unwrap_or_else(|err| panic!("run: {err}"));
        assert_eq!(stdout, b"done\n");
    }

    /// `run_output_within` stops a child at the deadline it is given, not
    /// the helper's.
    #[test]
    fn run_output_within_stops_a_child_past_its_deadline() {
        let scratch = Scratch::new("within-deadline").expect("scratch");
        let git = Git::new(sleeping_git(&scratch)).with_own_worktree(scratch.root.clone());
        let started = Instant::now();
        assert_timed_out(
            git.run_output_within(&scratch.root, ["fetch"], &[], &[], TEST_DEADLINE),
            &["fetch"],
            started,
        );
    }

    /// A child that fails comes back whole: its status and git's stderr.
    #[test]
    fn run_output_within_returns_a_failing_child_whole() {
        let scratch = Scratch::new("within-failing").expect("scratch");
        let repo = init_repo(&scratch);
        let git = Git::new(scratch.env.clone());
        let output = git
            .run_output_within(
                &repo,
                ["rev-parse", "--verify", "refs/heads/missing"],
                &[],
                &[],
                STOPPED_WITHIN,
            )
            .unwrap_or_else(|err| panic!("run_output_within: {err}"));
        assert_ne!(output.status.code(), Some(0));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("fatal:"),
            "git's stderr is missing: {output:?}"
        );
    }

    /// A pair in `set` reaches the built child and never wsx's own process.
    #[test]
    fn run_output_within_sets_vars_on_the_child_only() {
        let scratch = Scratch::new("within-set").expect("scratch");
        let git = Git::new(scratch.env.clone()).with_own_worktree(scratch.root.clone());
        let before = std::env::var_os("GIT_TERMINAL_PROMPT");
        let command = git
            .command_within(
                &scratch.root,
                &["fetch".into()],
                &[],
                &[("GIT_TERMINAL_PROMPT", OsStr::new("0"))],
            )
            .expect("build the child");
        assert_eq!(
            command_env(&command).get(OsStr::new("GIT_TERMINAL_PROMPT")),
            Some(&OsString::from("0"))
        );
        assert_eq!(std::env::var_os("GIT_TERMINAL_PROMPT"), before);
    }

    /// Whether process `pid` is still running. A zombie counts as gone: it
    /// has exited and only its reaping is pending, which an init that does not
    /// reap orphans (a CI job container's PID 1) never does.
    fn alive(pid: &str) -> bool {
        proc_state(pid).is_some_and(|state| state != 'Z')
    }

    /// The state letter of process `pid` from `/proc/<pid>/stat`, read after
    /// the last `)` since the command name may hold spaces or parentheses.
    fn proc_state(pid: &str) -> Option<char> {
        let stat = fs::read_to_string(Path::new("/proc").join(pid).join("stat")).ok()?;
        stat.rsplit_once(')')?.1.trim_start().chars().next()
    }

    /// A child that exited but was not waited for (a zombie) reads as gone.
    #[test]
    fn alive_reads_an_unreaped_exited_child_as_gone() {
        let mut child = Command::new("true").spawn().expect("spawn true");
        let pid = child.id().to_string();
        let deadline = Instant::now() + Duration::from_secs(5);
        while proc_state(&pid) != Some('Z') && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            proc_state(&pid),
            Some('Z'),
            "child {pid} never became a zombie"
        );
        let reads_alive = alive(&pid);
        child.wait().expect("reap the child");
        assert!(!reads_alive, "the zombie {pid} read as alive");
    }

    /// A running child reads as alive.
    #[test]
    fn alive_reads_a_running_child_as_alive() {
        let mut child = Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("spawn sleep");
        let pid = child.id().to_string();
        let reads_alive = alive(&pid);
        child.kill().expect("kill sleep");
        child.wait().expect("reap sleep");
        assert!(reads_alive, "the running child {pid} read as gone");
    }

    /// wsx stops waiting at the deadline even while a process the git child
    /// started still holds its output pipes; that process is the test's to
    /// kill, and it does.
    #[test]
    fn run_output_within_returns_while_a_grandchild_holds_the_pipes() {
        let scratch = Scratch::new("within-grandchild").expect("scratch");
        let pid_file = scratch.root.join("grandchild.pid");
        let body = format!(
            "if [ \"$*\" = \"--version\" ]; then echo 'git version 2.55.0'; exit 0; fi\n\
             sleep 30 &\necho $! > {}\nexec sleep 30",
            sh_quote(&pid_file)
        );
        let git = Git::new(fake_git(&scratch, &body)).with_own_worktree(scratch.root.clone());
        let started = Instant::now();
        let result = git.run_output_within(&scratch.root, ["fetch"], &[], &[], TEST_DEADLINE);
        let elapsed = started.elapsed();
        let pid = fs::read_to_string(&pid_file).expect("the fake git wrote the pid");
        let pid = pid.trim();
        let killed = Command::new("kill").arg(pid).status().expect("run kill");
        assert!(killed.success(), "kill {pid} failed");
        let deadline = Instant::now() + Duration::from_secs(5);
        while alive(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!alive(pid), "the grandchild {pid} outlived the test");
        assert!(
            matches!(result, Err(Error::GitTimedOut { after, .. }) if after == TEST_DEADLINE),
            "expected GitTimedOut after {TEST_DEADLINE:?}, got {result:?}"
        );
        assert!(
            elapsed < TEST_DEADLINE + Duration::from_secs(5),
            "wsx waited {elapsed:?} for the grandchild's pipes"
        );
    }

    #[test]
    fn run_with_input_feeds_exactly_the_buffer_then_eof() {
        let scratch = Scratch::new("input-stdin").expect("scratch");
        let repo = init_repo(&scratch);
        let expected = hash_of(&scratch, "input", INPUT);
        assert_ne!(
            expected, EMPTY_BLOB,
            "the input's id against the empty blob"
        );
        assert_ne!(
            expected,
            hash_of(&scratch, "stdin-marker", STDIN_MARKER),
            "the input's id against the parent's own stdin"
        );

        let output = testing::reexec_within(
            "git::spawn::tests::input_child",
            &scratch.env,
            &repo,
            STDIN_MARKER,
            INPUT_LIMIT,
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            child_fact(&output, "stdin_blob"),
            expected,
            "the blob git hashed from run_with_input's stdin"
        );
    }

    #[test]
    #[ignore = "child half of run_with_input_feeds_exactly_the_buffer_then_eof; runs only when re-executed"]
    fn input_child() {
        let cwd = std::env::current_dir().expect("read the working directory");
        let repo = Repo::discover(&cwd).expect("discover the child's repository");
        let worktree = repo.worktree().expect("the repository has a worktree");
        let stdout = Git::from_process(&repo)
            .run_with_input(worktree, ["hash-object", "--stdin"], INPUT)
            .expect("git hash-object --stdin through run_with_input");
        testing::child_print("stdin_blob", String::from_utf8_lossy(&stdout).trim());
    }

    #[test]
    fn piped_stdin_reaches_an_unmanaged_child() {
        let scratch = Scratch::new("piped-stdin").expect("scratch");
        let repo = init_repo(&scratch);
        let file = scratch.root.join("stdin-marker");
        testing::write(&file, STDIN_MARKER).expect("write the marker file");
        let expected = testing::git_ok(
            &scratch,
            &scratch.root,
            [OsString::from("hash-object"), file.into()],
        )
        .expect("git hash-object <marker file>");
        let expected = String::from_utf8_lossy(&expected).trim().to_owned();
        assert_ne!(expected, EMPTY_BLOB);

        let output = testing::reexec(
            "git::spawn::tests::piped_stdin_child",
            &scratch.env,
            &repo,
            STDIN_MARKER,
        )
        .expect("re-execute the child");
        assert_eq!(child_fact(&output, "stdin_blob"), expected);
    }

    #[test]
    #[ignore = "child half of piped_stdin_reaches_an_unmanaged_child; runs only when re-executed"]
    fn piped_stdin_child() {
        let cwd = std::env::current_dir().expect("read the working directory");
        // `output()` defaults stdin to null; inherit it so the child's own
        // piped stdin reaches git.
        let output = Command::new("git")
            .args(["hash-object", "--stdin"])
            .current_dir(&cwd)
            .stdin(Stdio::inherit())
            .output()
            .expect("spawn git hash-object --stdin");
        assert!(
            output.status.success(),
            "git hash-object --stdin exited {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
        testing::child_print("stdin_blob", String::from_utf8_lossy(&output.stdout).trim());
    }

    /// The hooks `signing_repo` installs; each appends its own name to the
    /// hook log.
    const LOGGED_HOOKS: [&str; 3] = ["pre-commit", "commit-msg", "pre-merge-commit"];

    /// A repository whose own local config signs every commit, with logging
    /// hooks, built in `<root>/repo`; returns it and the hook log path
    /// `<root>/hooks.log`.
    ///
    /// `main` holds `a.txt` at `T0` and `side` adds `side.txt` at `T0 + TICK`,
    /// both committed unsigned before any hook exists; `main` is checked out.
    /// Then a throwaway ed25519 key (`<root>/signkey`, no passphrase), an
    /// `allowed_signers` file naming it for the scratch identity, and local
    /// config `gpg.format=ssh`, `user.signingkey`, `commit.gpgsign=true` and
    /// `gpg.ssh.allowedSignersFile` (without that file `%G?` cannot print
    /// `G`). Last, executable `/bin/sh` hooks for every `LOGGED_HOOKS` name.
    fn signing_repo(scratch: &Scratch) -> Result<(PathBuf, PathBuf), String> {
        let root = &scratch.root;
        let repo = root.join("repo");
        fs::create_dir_all(&repo).map_err(|err| format!("create {}: {err}", repo.display()))?;
        testing::git_ok(scratch, &repo, ["init", "-q", "-b", "main"])?;
        testing::write(&repo.join("a.txt"), b"a\n")?;
        testing::commit_all(scratch, &repo, "base", testing::T0)?;
        testing::git_ok(scratch, &repo, ["branch", "side"])?;
        testing::git_ok(scratch, &repo, ["switch", "-q", "side"])?;
        testing::write(&repo.join("side.txt"), b"side\n")?;
        testing::commit_all(scratch, &repo, "side", testing::T0 + testing::TICK)?;
        testing::git_ok(scratch, &repo, ["switch", "-q", "main"])?;

        let key = root.join("signkey");
        let keygen = [
            OsStr::new("-q"),
            OsStr::new("-t"),
            OsStr::new("ed25519"),
            OsStr::new("-N"),
            OsStr::new(""),
            OsStr::new("-C"),
            OsStr::new("unit"),
            OsStr::new("-f"),
            key.as_os_str(),
        ];
        let output = testing::command("ssh-keygen", root, &scratch.env)
            .args(keygen)
            .output()
            .map_err(|err| format!("spawn ssh-keygen: {err}"))?;
        if !output.status.success() {
            return Err(format!(
                "ssh-keygen exited {:?}; stderr: {}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr).trim_end()
            ));
        }
        let public_path = root.join("signkey.pub");
        let public = fs::read(&public_path)
            .map_err(|err| format!("read {}: {err}", public_path.display()))?;
        let fields: Vec<&[u8]> = public
            .split(u8::is_ascii_whitespace)
            .filter(|field| !field.is_empty())
            .collect();
        let [kind, base64, ..] = fields[..] else {
            return Err(format!(
                "unexpected public key \"{}\"",
                public.escape_ascii()
            ));
        };
        let mut allowed = b"unit@example.invalid namespaces=\"git\" ".to_vec();
        allowed.extend_from_slice(kind);
        allowed.push(b' ');
        allowed.extend_from_slice(base64);
        allowed.push(b'\n');
        let allowed_path = root.join("allowed_signers");
        testing::write(&allowed_path, &allowed)?;
        let signing_config = [
            ("gpg.format", OsStr::new("ssh")),
            ("user.signingkey", key.as_os_str()),
            ("commit.gpgsign", OsStr::new("true")),
            ("gpg.ssh.allowedSignersFile", allowed_path.as_os_str()),
        ];
        for (name, value) in signing_config {
            testing::git_ok(
                scratch,
                &repo,
                [
                    OsStr::new("config"),
                    OsStr::new("--local"),
                    OsStr::new(name),
                    value,
                ],
            )?;
        }

        let log = root.join("hooks.log");
        for name in LOGGED_HOOKS {
            let hook = repo.join(".git/hooks").join(name);
            let script = format!("#!/bin/sh\nprintf '%s\\n' {name} >> {}\n", sh_quote(&log));
            testing::write(&hook, script.as_bytes())?;
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))
                .map_err(|err| format!("make {} executable: {err}", hook.display()))?;
        }
        Ok((repo, log))
    }

    /// `git log --format=%G? -2` in `repo`: the signature state of HEAD and
    /// the commit before it, one letter each.
    fn last_two_signatures(scratch: &Scratch, repo: &Path) -> Vec<String> {
        let stdout = testing::git_ok(scratch, repo, ["log", "--format=%G?", "-2"])
            .expect("git log --format=%G? -2");
        String::from_utf8_lossy(&stdout)
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// How often each hook name appears in the hook log; empty when no hook
    /// ever wrote it.
    fn hook_runs(log: &Path) -> BTreeMap<String, usize> {
        let content = match fs::read_to_string(log) {
            Ok(content) => content,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(err) => panic!("read {}: {err}", log.display()),
        };
        let mut runs = BTreeMap::new();
        for line in content.lines() {
            *runs.entry(line.to_owned()).or_insert(0) += 1;
        }
        runs
    }

    /// Asserts HEAD in `repo` is a merge commit (two parents).
    fn assert_head_is_a_merge(scratch: &Scratch, repo: &Path) {
        let stdout = testing::git_ok(scratch, repo, ["rev-list", "--parents", "-1", "HEAD"])
            .expect("git rev-list --parents -1 HEAD");
        let ids = String::from_utf8_lossy(&stdout).split_whitespace().count();
        assert_eq!(ids, 3, "HEAD is not a two-parent merge");
    }

    #[test]
    fn commit_and_merge_run_hooks_and_sign() {
        let scratch = Scratch::new("hooks-sign").expect("scratch");
        let (repo, log) = signing_repo(&scratch).expect("signing fixture");
        let git = Git::new(scratch.env.clone()).with_own_worktree(repo.clone());
        testing::write(&repo.join("c.txt"), b"c\n").expect("write c.txt");
        testing::git_ok(&scratch, &repo, ["add", "c.txt"]).expect("stage c.txt");

        git.run(&repo, ["commit", "-m", "c"])
            .expect("commit through the helper");
        git.run(&repo, ["merge", "--no-ff", "--no-edit", "side"])
            .expect("merge through the helper");

        assert_head_is_a_merge(&scratch, &repo);
        assert_eq!(last_two_signatures(&scratch, &repo), ["G", "G"]);
        let expected: BTreeMap<String, usize> = [
            ("commit-msg".to_owned(), 2),
            ("pre-commit".to_owned(), 1),
            ("pre-merge-commit".to_owned(), 1),
        ]
        .into();
        assert_eq!(hook_runs(&log), expected);
    }

    #[test]
    fn explicit_bypass_skips_hooks_and_signing() {
        let scratch = Scratch::new("hooks-bypass").expect("scratch");
        let (repo, log) = signing_repo(&scratch).expect("signing fixture");
        let git = Git::new(scratch.env.clone()).with_own_worktree(repo.clone());
        testing::write(&repo.join("c.txt"), b"c\n").expect("write c.txt");
        testing::git_ok(&scratch, &repo, ["add", "c.txt"]).expect("stage c.txt");

        git.run(
            &repo,
            [
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--no-verify",
                "-m",
                "c",
            ],
        )
        .expect("bypassing commit through the helper");
        git.run(
            &repo,
            [
                "-c",
                "commit.gpgsign=false",
                "merge",
                "--no-verify",
                "--no-ff",
                "--no-edit",
                "side",
            ],
        )
        .expect("bypassing merge through the helper");

        assert_head_is_a_merge(&scratch, &repo);
        assert_eq!(last_two_signatures(&scratch, &repo), ["N", "N"]);
        assert_eq!(hook_runs(&log), BTreeMap::new());
    }

    /// A fake body that answers `rev-parse --local-env-vars` with the
    /// `printf` format `answer` and execs the real git for every other call.
    fn list_answer(answer: &str) -> String {
        format!(
            "if [ \"$*\" = \"rev-parse --local-env-vars\" ]; then printf '{answer}'; exit 0; fi\nexec {} \"$@\"",
            sh_quote(&real_git())
        )
    }

    /// Runs `rev-parse --absolute-git-dir` aimed at wt2 through a helper whose
    /// own worktree is wt1 and whose git answers the list query with `answer`.
    fn sibling_run_with_list(
        name: &str,
        answer: &str,
    ) -> (Scratch, Worktrees, Result<Vec<u8>, Error>) {
        let scratch = Scratch::new(name).expect("scratch");
        let worktrees = testing::linked_worktrees(&scratch).expect("linked worktrees");
        let env = fake_git(&scratch, &list_answer(answer));
        let result = Git::new(env)
            .with_own_worktree(worktrees.wt1.clone())
            .run(&worktrees.wt2, ["rev-parse", "--absolute-git-dir"]);
        (scratch, worktrees, result)
    }

    /// Asserts `result` refuses the empty list under the list query's argv,
    /// that the query did run through the fake, and that the requested
    /// command never did.
    fn assert_list_refused(scratch: &Scratch, result: Result<Vec<u8>, Error>) {
        match result {
            Err(Error::GitEmptyOutput { argv, expected }) => {
                assert_eq!(argv, ["rev-parse", "--local-env-vars"]);
                assert_eq!(expected, "variable names");
            }
            other => panic!("an empty removal list must fail closed, got {other:?}"),
        }
        let lines = fake_git_log(scratch);
        assert!(
            lines
                .iter()
                .any(|line| line == "rev-parse --local-env-vars"),
            "the list query never reached the fake git: {lines:?}"
        );
        assert!(
            !lines
                .iter()
                .any(|line| line == "rev-parse --absolute-git-dir"),
            "the requested command ran with an empty removal list: {lines:?}"
        );
    }

    #[test]
    fn empty_list_query_fails_closed_before_the_command() {
        let (scratch, _worktrees, result) = sibling_run_with_list("env-list-empty", "");
        assert_list_refused(&scratch, result);
    }

    #[test]
    fn whitespace_only_list_query_fails_closed_before_the_command() {
        let (scratch, _worktrees, result) = sibling_run_with_list("env-list-blank", " \\n\\t\\n");
        assert_list_refused(&scratch, result);
    }

    #[test]
    fn one_name_list_query_lets_the_command_run() {
        let (scratch, worktrees, result) = sibling_run_with_list("env-list-one", "GIT_DIR\\n");
        let stdout = result.expect("a one-name list lets the sibling's command run");
        assert_eq!(
            String::from_utf8_lossy(&stdout).trim_end(),
            worktrees.main.join(".git/worktrees/wt2").to_string_lossy()
        );
        assert_eq!(
            fake_git_log(&scratch).last().map(String::as_str),
            Some("rev-parse --absolute-git-dir")
        );
    }

    /// The trimmed stdout of `git <args>` run in `dir` through `helper`.
    fn helper_line(helper: &Git, dir: &Path, args: &[&str]) -> String {
        let stdout = helper
            .run(dir, args)
            .unwrap_or_else(|err| panic!("git {args:?} in {}: {err}", dir.display()));
        String::from_utf8(stdout)
            .expect("git printed UTF-8")
            .trim_end()
            .to_owned()
    }

    /// The canonical git dir git reports in `dir` through `helper`:
    /// `rev-parse --absolute-git-dir`, which `GIT_DIR` redirects.
    fn helper_git_dir(helper: &Git, dir: &Path) -> String {
        let reported = PathBuf::from(helper_line(
            helper,
            dir,
            &["rev-parse", "--absolute-git-dir"],
        ));
        reported
            .canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", reported.display()))
            .display()
            .to_string()
    }

    /// The index git reports in `dir` through `helper`: `rev-parse
    /// --git-path index`, which `GIT_INDEX_FILE` redirects, a relative answer
    /// taken against `dir`, its parent directory canonicalised.
    fn helper_index(helper: &Git, dir: &Path) -> String {
        let reported = PathBuf::from(helper_line(
            helper,
            dir,
            &["rev-parse", "--git-path", "index"],
        ));
        testing::canonical_parent(dir, &reported)
            .unwrap_or_else(|err| panic!("{err}"))
            .display()
            .to_string()
    }

    /// The hook's own index, from the raw `GIT_INDEX_FILE` the child printed,
    /// asserted to be a partial commit's `next-index-*` file in wt1's git dir.
    fn hook_index(output: &Output, worktrees: &Worktrees) -> String {
        let raw =
            testing::marker(output, "env_GIT_INDEX_FILE").unwrap_or_else(|err| panic!("{err}"));
        let index = testing::canonical_parent(&worktrees.wt1, Path::new(&raw))
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            index.parent(),
            Some(worktrees.main.join(".git/worktrees/wt1").as_path())
        );
        let name = index.file_name().expect("the index has a file name");
        assert!(
            name.to_string_lossy().starts_with("next-index-"),
            "a partial commit's hook index is a next-index-* file, got {}",
            index.display()
        );
        index.display().to_string()
    }

    /// wt1's partial commit with its pre-commit hook running
    /// `linked_hook_spawn_child`; the worktrees and the commit's output.
    fn spawn_hook_commit(name: &str) -> (Scratch, Worktrees, Output) {
        let scratch = Scratch::new(name).expect("scratch");
        let (worktrees, output) =
            testing::linked_hook_commit(&scratch, "git::spawn::tests::linked_hook_spawn_child")
                .unwrap_or_else(|err| panic!("{err}"));
        (scratch, worktrees, output)
    }

    /// From inside wt1's pre-commit hook, a child aimed at wt2 through
    /// `Git::from_process` reports wt2's git dir and wt2's index.
    #[test]
    fn sibling_child_env_scrubbed() {
        let (_scratch, worktrees, output) = spawn_hook_commit("hook-scrubbed");
        let wt2_git_dir = worktrees.main.join(".git/worktrees/wt2");
        assert_eq!(
            testing::marker(&output, "scrubbed_git_dir").unwrap_or_else(|err| panic!("{err}")),
            wt2_git_dir.display().to_string()
        );
        assert_eq!(
            testing::marker(&output, "scrubbed_index").unwrap_or_else(|err| panic!("{err}")),
            wt2_git_dir.join("index").display().to_string()
        );
    }

    /// The control for `sibling_child_env_scrubbed`: the same two commands
    /// through the same helper with the removal disabled report wt1's git dir
    /// and the hook's index, so the hook test detects a leak.
    #[test]
    fn sibling_child_leaks_without_removal() {
        let (_scratch, worktrees, output) = spawn_hook_commit("hook-leaked");
        assert_eq!(
            testing::marker(&output, "leaked_git_dir").unwrap_or_else(|err| panic!("{err}")),
            worktrees
                .main
                .join(".git/worktrees/wt1")
                .display()
                .to_string()
        );
        assert_eq!(
            testing::marker(&output, "leaked_index").unwrap_or_else(|err| panic!("{err}")),
            hook_index(&output, &worktrees)
        );
    }

    /// From the same hook, a child aimed at wt1 itself keeps the hook's
    /// environment and reports the partial commit's `next-index-*` index.
    #[test]
    fn own_worktree_child_keeps_hook_index() {
        let (_scratch, worktrees, output) = spawn_hook_commit("hook-own");
        assert_eq!(
            testing::marker(&output, "own_index").unwrap_or_else(|err| panic!("{err}")),
            hook_index(&output, &worktrees)
        );
    }

    #[test]
    #[ignore = "child half of the hook spawn tests; runs only when re-executed"]
    fn linked_hook_spawn_child() {
        let cwd = std::env::current_dir().expect("read the working directory");
        let repo = Repo::discover(&cwd).expect("discover the hook's repository");
        let wt1 = repo
            .worktree()
            .expect("the hooked repository has a worktree");
        let wt2 = PathBuf::from(
            std::env::var_os(testing::SIBLING_VAR).expect("the parent set the sibling path"),
        );
        let git = Git::from_process(&repo);
        let leaky = Git::from_process(&repo).with_removal_disabled();
        testing::child_print("scrubbed_git_dir", helper_git_dir(&git, &wt2));
        testing::child_print("scrubbed_index", helper_index(&git, &wt2));
        testing::child_print("leaked_git_dir", helper_git_dir(&leaky, &wt2));
        testing::child_print("leaked_index", helper_index(&leaky, &wt2));
        testing::child_print("own_index", helper_index(&git, wt1));
        testing::child_print(
            "env_GIT_INDEX_FILE",
            testing::env_or_unset("GIT_INDEX_FILE"),
        );
    }
}
