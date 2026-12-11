//! Git children for the cut's isolated worktree and commit range.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Output;

use super::merge::{LOCALE_VAR, MERGE_DEADLINE, ids_on_lines};
use super::{Error, Git, ObjectId, Repo};

/// A pick either stages its changes or stops with git's original output.
pub(crate) enum Pick {
    Picked,
    Stopped {
        argv: Vec<OsString>,
        stderr: Vec<u8>,
    },
}

impl Pick {
    /// A stopped pick that the caller cannot continue.
    pub(crate) fn into_result(self) -> Result<(), Error> {
        match self {
            Self::Picked => Ok(()),
            Self::Stopped { argv, stderr } => Err(Error::GitFailed {
                argv,
                status: Some(1),
                stderr,
            }),
        }
    }
}

/// A commit followed by its parent IDs in git's original order.
pub(crate) struct ReplayCommit {
    pub(crate) id: ObjectId,
    pub(crate) parents: Vec<ObjectId>,
}

impl Repo {
    /// The commits reachable only from `source`, with parents first.
    /// `history_read` excludes replacement objects, graft files and shallow boundaries.
    pub(crate) fn replay_range(
        &self,
        git: &Git,
        source: &ObjectId,
        excluded: &[&ObjectId],
    ) -> Result<Vec<ReplayCommit>, Error> {
        let mut args = os_args(&["rev-list", "--topo-order", "--reverse", "--parents"]);
        args.push(source.to_string().into());
        args.extend(excluded.iter().map(|id| format!("^{id}").into()));
        let (argv, output) = self.history_read(git, args)?;
        let stdout = require_success(argv.clone(), output)?;
        let body = stdout.strip_suffix(b"\n").unwrap_or(&stdout);
        if body.is_empty() {
            return Ok(Vec::new());
        }
        body.split(|byte| *byte == b'\n')
            .map(|line| {
                let mut fields = line.split(|byte| *byte == b' ');
                let bad = || Error::GitBadOutput {
                    argv: argv.clone(),
                    problem: format!("invalid commit and parents: {}", line.escape_ascii()),
                };
                let id = fields.next().and_then(ObjectId::from_hex).ok_or_else(bad)?;
                let parents = fields
                    .map(|field| ObjectId::from_hex(field).ok_or_else(bad))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(ReplayCommit { id, parents })
            })
            .collect()
    }

    /// Stage one commit with git's merge drivers and rerere configuration.
    pub(crate) fn cherry_pick(
        &self,
        git: &Git,
        worktree: &Path,
        id: &ObjectId,
    ) -> Result<Pick, Error> {
        let mut argv = os_args(&["cherry-pick", "--no-commit"]);
        argv.push(id.to_string().into());
        let output = replay_child(git, worktree, &argv)?;
        match output.status.code() {
            Some(0) => Ok(Pick::Picked),
            Some(1) => Ok(Pick::Stopped {
                argv,
                stderr: output.stderr,
            }),
            _ => Err(git_failed(argv, output)),
        }
    }

    /// Commit the staged changes with the source's author and verbatim message.
    pub(crate) fn commit_like(
        &self,
        git: &Git,
        worktree: &Path,
        source: &ObjectId,
    ) -> Result<ObjectId, Error> {
        let argv = os_args(&[
            "commit",
            "-q",
            "-C",
            &source.to_string(),
            "--no-verify",
            "--cleanup=verbatim",
        ]);
        require_success(argv.clone(), replay_child(git, worktree, &argv)?)?;
        let argv = os_args(&["rev-parse", "--verify", "HEAD"]);
        let stdout = require_success(argv.clone(), replay_child(git, worktree, &argv)?)?;
        one_id(argv, &stdout)
    }

    /// Prepare the detached cut worktree for the next pick.
    pub(crate) fn reset_and_clean(&self, git: &Git, worktree: &Path) -> Result<(), Error> {
        for args in [
            &["reset", "-q", "--hard", "HEAD"][..],
            &["clean", "-fdxq"][..],
        ] {
            let argv = os_args(args);
            require_success(argv.clone(), replay_child(git, worktree, &argv)?)?;
        }
        Ok(())
    }

    /// Write a blob and return its new object ID.
    pub(crate) fn write_replay_blob(
        &self,
        git: &Git,
        cwd: &Path,
        bytes: &[u8],
    ) -> Result<ObjectId, Error> {
        let argv = os_args(&["hash-object", "-w", "--stdin"]);
        let stdout = git.run_with_input(cwd, &argv, bytes)?;
        one_id(argv, &stdout)
    }
}

fn replay_child(git: &Git, cwd: &Path, argv: &[OsString]) -> Result<Output, Error> {
    let locale = [(LOCALE_VAR, OsStr::new("C"))];
    git.run_output_within(cwd, argv, &[], &locale, MERGE_DEADLINE)
}

fn os_args(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn one_id(argv: Vec<OsString>, stdout: &[u8]) -> Result<ObjectId, Error> {
    if let Some(ids) = ids_on_lines(stdout)
        && let [id] = ids.as_slice()
    {
        return Ok(id.clone());
    }
    Err(Error::GitBadOutput {
        argv,
        problem: format!("expected one object ID, got {}", stdout.escape_ascii()),
    })
}

fn require_success(argv: Vec<OsString>, output: Output) -> Result<Vec<u8>, Error> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(git_failed(argv, output))
    }
}

fn git_failed(argv: Vec<OsString>, output: Output) -> Error {
    Error::GitFailed {
        argv,
        status: output.status.code(),
        stderr: output.stderr,
    }
}
