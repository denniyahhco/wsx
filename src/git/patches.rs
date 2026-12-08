//! The landed check's git children (08 D-16): which commits are a branch's
//! own, which paths they change, and their patch-ids. Each is plumbing
//! (`rev-list`, `diff-tree`, `patch-id`), never `git diff` or `git show`,
//! whose output the user's `diff.*` configuration changes. Every child that
//! reads history runs as `Repo::history_read` runs it: no replace objects,
//! and the graft and shallow files pointed where none can exist. Ids are
//! validated hex; the commits a `diff-tree` reads go on its stdin, and paths
//! go on argv after `--` under `--literal-pathspecs`.

use std::collections::BTreeSet;
use std::ffi::OsString;

use super::merge::{ids_on_lines, shown};
use super::range::{GRAFT_FILE_VAR, SHALLOW_FILE_VAR};
use super::repo::Repo;
use super::{Error, Git, NO_REPLACE_OBJECTS, ObjectId};

impl Repo {
    /// The first-parent line of `tip` down to, not into, `not`, newest
    /// first: one `git rev-list --first-parent <tip> --not <not>` child.
    /// Plumbing, so the line is git's own walk with no log formatting.
    pub fn first_parent_line(
        &self,
        git: &Git,
        tip: &ObjectId,
        not: &ObjectId,
    ) -> Result<Vec<ObjectId>, Error> {
        self.rev_list(git, &["--first-parent"], tip, std::slice::from_ref(not))
    }

    /// Each merge on the first-parent line of `tip` down to, not into,
    /// `not`, newest first, with its parents in order: one `git rev-list
    /// --first-parent --merges --parents <tip> --not <not>` child, each line
    /// the merge then its parents.
    pub fn first_parent_merges(
        &self,
        git: &Git,
        tip: &ObjectId,
        not: &ObjectId,
    ) -> Result<Vec<(ObjectId, Vec<ObjectId>)>, Error> {
        let args = rev_list_args(
            &["--first-parent", "--merges", "--parents"],
            tip,
            std::slice::from_ref(not),
        );
        let (argv, output) = self.history_read(git, args)?;
        let stdout = succeeded(argv.clone(), output)?;
        let bad = |problem: String| Error::GitBadOutput {
            argv: argv.clone(),
            problem,
        };
        let Some(body) = stdout.strip_suffix(b"\n") else {
            return if stdout.is_empty() {
                Ok(Vec::new())
            } else {
                Err(bad(format!("{} has no final newline", shown(&stdout))))
            };
        };
        body.split(|byte| *byte == b'\n')
            .map(|line| {
                let ids: Option<Vec<ObjectId>> = line
                    .split(|byte| *byte == b' ')
                    .map(ObjectId::from_hex)
                    .collect();
                match ids {
                    Some(mut ids) if ids.len() > 2 => {
                        let merge = ids.remove(0);
                        Ok((merge, ids))
                    }
                    _ => Err(bad(format!(
                        "{} is not a merge and its parents",
                        shown(line)
                    ))),
                }
            })
            .collect()
    }

    /// The non-merge commits reachable from `tip` and from none of `not`,
    /// newest first: one `git rev-list --no-merges <tip> --not <not>...`
    /// child.
    pub fn own_commits(
        &self,
        git: &Git,
        tip: &ObjectId,
        not: &[ObjectId],
    ) -> Result<Vec<ObjectId>, Error> {
        self.rev_list(git, &["--no-merges"], tip, not)
    }

    /// The paths `commits` change against their first parents (a root
    /// commit against the empty tree), deduplicated in byte order: one `git
    /// diff-tree --stdin --root --no-commit-id -r --no-renames --name-only
    /// -z` child fed the ids. Plumbing, so no rename detection or `diff.*`
    /// setting changes the list. No commit spawns no child.
    pub fn changed_paths(&self, git: &Git, commits: &[ObjectId]) -> Result<Vec<Vec<u8>>, Error> {
        if commits.is_empty() {
            return Ok(Vec::new());
        }
        let args = [
            "diff-tree",
            "--stdin",
            "--root",
            "--no-commit-id",
            "-r",
            "--no-renames",
            "--name-only",
            "-z",
        ];
        let stdout = self.fed_history_read(git, &os_args(&args), &id_lines(commits))?;
        let paths: BTreeSet<Vec<u8>> = stdout
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(<[u8]>::to_vec)
            .collect();
        Ok(paths.into_iter().collect())
    }

    /// One `git rev-list <flags> <tip> --not <not>...` child read as
    /// `history_read` reads, its LF-terminated ids.
    fn rev_list(
        &self,
        git: &Git,
        flags: &[&str],
        tip: &ObjectId,
        not: &[ObjectId],
    ) -> Result<Vec<ObjectId>, Error> {
        let (argv, output) = self.history_read(git, rev_list_args(flags, tip, not))?;
        let stdout = succeeded(argv.clone(), output)?;
        ids_on_lines(&stdout).ok_or_else(|| Error::GitBadOutput {
            problem: format!("{} is not one id per line", shown(&stdout)),
            argv,
        })
    }

    /// Runs `git --no-replace-objects <args>` with `input` on its stdin and
    /// the graft and shallow files of `history_read`, and returns its
    /// stdout; a non-zero exit is `Error::GitFailed`.
    fn fed_history_read(
        &self,
        git: &Git,
        args: &[OsString],
        input: &[u8],
    ) -> Result<Vec<u8>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let mut argv: Vec<OsString> = vec![NO_REPLACE_OBJECTS.into()];
        argv.extend(args.iter().cloned());
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        git.run_setting_vars(cwd, &argv, Some(input), &vars)
    }
}

/// The argv of `git rev-list <flags> <tip> --not <not>...`.
fn rev_list_args(flags: &[&str], tip: &ObjectId, not: &[ObjectId]) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["rev-list".into()];
    args.extend(flags.iter().map(OsString::from));
    args.push(tip.to_string().into());
    args.push("--not".into());
    args.extend(not.iter().map(|id| OsString::from(id.to_string())));
    args
}

/// `output`'s stdout when it exited 0, else `Error::GitFailed` with `argv`.
fn succeeded(argv: Vec<OsString>, output: std::process::Output) -> Result<Vec<u8>, Error> {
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

/// `args` as an argv.
fn os_args(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

/// Each of `ids` and an LF: a `--stdin` child's input.
fn id_lines(ids: &[ObjectId]) -> Vec<u8> {
    ids.iter()
        .flat_map(|id| [id.to_string().as_bytes(), b"\n"].concat())
        .collect()
}
