//! The landed check's git children (08 D-16): which commits are a branch's
//! own, which paths they change, and their patch-ids. Each is plumbing
//! (`rev-list`, `diff-tree`, `patch-id`), never `git diff` or `git show`,
//! whose output the user's `diff.*` configuration changes. Every child that
//! reads history runs as `Repo::history_read` runs it: no replace objects,
//! and the graft and shallow files pointed where none can exist. Ids are
//! validated hex; the commits a `diff-tree` reads go on its stdin, and paths
//! go on argv after `--` under `--literal-pathspecs`. Every `diff-tree` also
//! gets `EVERY_SUBMODULE`, which the argv quoted below leave out.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::time::Duration;

use super::merge::{TERMINAL_PROMPT_VAR, ids_on_lines, shown};
use super::range::{GRAFT_FILE_VAR, SHALLOW_FILE_VAR};
use super::remerge::named_paths;
use super::repo::Repo;
use super::{Error, Git, NO_REPLACE_OBJECTS, ObjectId};

/// Has `diff-tree` show every change of a submodule. Without it the user's
/// `submodule.<name>.ignore`, also in `.gitmodules`, leaves one out, and the
/// landed check would not know of a change that has not landed (#147).
pub(super) const EVERY_SUBMODULE: &str = "--ignore-submodules=none";

/// One patch: its `git patch-id --stable` id and its diff text. The id
/// ignores whitespace, line numbers and how a new file's path is spaced;
/// the text keeps all three apart from hunk positions, so a match needs
/// both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    /// The patch-id `git patch-id --stable` prints, hex.
    pub id: String,
    /// The patch's diff text as `normalized` leaves it.
    pub text: Vec<u8>,
}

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

    /// The merge commits reachable from `tip` and from none of `not`,
    /// newest first: one `git rev-list --merges <tip> --not <not>...` child.
    pub fn own_merges(
        &self,
        git: &Git,
        tip: &ObjectId,
        not: &[ObjectId],
    ) -> Result<Vec<ObjectId>, Error> {
        self.rev_list(git, &["--merges"], tip, not)
    }

    /// The paths `merge` changed itself, deduplicated in byte order. For a
    /// two-parent merge, the paths where it differs from git's automatic
    /// re-merge of its parents, which is what the merge itself changed (a
    /// conflict resolution or any other edit made in it), and those a merge
    /// driver of the user's would have merged (`remerge_paths`); a clean merge
    /// has none otherwise. git does not re-merge a merge of more parents, so
    /// such a merge counts every path it changed
    /// against its first parent, which includes what its other parents
    /// brought and can only refuse more: one `git diff-tree -r --no-renames
    /// --name-only -z <first parent> <merge>` child. A commit of one parent
    /// counts its change against it, a root commit its whole tree. Plumbing
    /// for the reason the module doc gives.
    pub fn merge_own_paths(&self, git: &Git, merge: &ObjectId) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = match self.commit_parents(git, merge)?.as_slice() {
            [first, second] => {
                let paths = self.remerge_paths(git, merge, [first, second])?;
                return Ok(paths.into_iter().collect());
            }
            [first, ..] => {
                let mut args = os_args(&["diff-tree", "-r", "--no-renames", "--name-only", "-z"]);
                args.push(EVERY_SUBMODULE.into());
                args.extend([first.to_string().into(), merge.to_string().into()]);
                let (argv, output) = self.history_read(git, no_fsmonitor(args))?;
                succeeded(argv, output)?
            }
            [] => return self.changed_paths(git, std::slice::from_ref(merge)),
        };
        let paths: BTreeSet<Vec<u8>> = stdout
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(<[u8]>::to_vec)
            .collect();
        Ok(paths.into_iter().collect())
    }

    /// Every commit reachable from `tip` and from none of `not`, merges
    /// included, newest first: one `git rev-list <tip> --not <not>...`
    /// child.
    pub fn commits_not_on(
        &self,
        git: &Git,
        tip: &ObjectId,
        not: &[ObjectId],
    ) -> Result<Vec<ObjectId>, Error> {
        self.rev_list(git, &[], tip, not)
    }

    /// One line per commit of `commits`, in their order: the abbreviated id
    /// and the subject, as raw bytes. Feed ids on stdin to bound argv, and
    /// check each returned full id before handing the line to the caller.
    pub fn commit_lines(&self, git: &Git, commits: &[ObjectId]) -> Result<Vec<Vec<u8>>, Error> {
        if commits.is_empty() {
            return Ok(Vec::new());
        }
        let args = os_args(&[
            "log",
            "--no-walk=unsorted",
            "--stdin",
            "--no-color",
            "--no-show-signature",
            "--format=%H %h %s",
            "-z",
        ]);
        let stdout = self.fed_history_read(git, &args, &id_lines(commits))?;
        let bad_output = |problem| Error::GitBadOutput {
            argv: args.clone(),
            problem,
        };
        let framed = stdout
            .strip_suffix(b"\0")
            .ok_or_else(|| bad_output("expected NUL-terminated log entries".to_owned()))?;
        let mut lines = framed.split(|byte| *byte == 0);
        let mut result = Vec::with_capacity(commits.len());
        for id in commits {
            let id = id.to_string();
            let line = lines
                .next()
                .and_then(|line| line.strip_prefix(id.as_bytes()))
                .and_then(|line| line.strip_prefix(b" "))
                .ok_or_else(|| bad_output(format!("expected a log entry for {id}")))?;
            result.push(line.to_vec());
        }
        if lines.next().is_some() {
            return Err(bad_output("unexpected extra log entry".to_owned()));
        }
        Ok(result)
    }

    /// The paths `commits` change against their first parents (a root
    /// commit against the empty tree), deduplicated in byte order: one `git
    /// diff-tree --stdin --always --root -r --no-renames --name-only -z` child
    /// fed the ids, which must name each of them (`named_paths`); git names no
    /// merge here, so `commits` holds none. Plumbing, so
    /// no rename detection or `diff.*` setting changes the list. No commit
    /// spawns no child.
    pub fn changed_paths(&self, git: &Git, commits: &[ObjectId]) -> Result<Vec<Vec<u8>>, Error> {
        if commits.is_empty() {
            return Ok(Vec::new());
        }
        let args = [
            "diff-tree",
            "--stdin",
            "--always",
            "--root",
            "-r",
            "--no-renames",
            "--name-only",
            "-z",
            EVERY_SUBMODULE,
        ];
        let stdout = self.fed_history_read(git, &os_args(&args), &id_lines(commits))?;
        let paths = named_paths(&stdout, commits).map_err(|problem| Error::GitBadOutput {
            argv: os_args(&args),
            problem,
        })?;
        Ok(paths.into_iter().collect())
    }

    /// The patch of each of `commits` whose change against its first
    /// parent (a root commit against the empty tree), limited to `paths`
    /// when any are given, is not empty, in input order, with its commit: one `git
    /// --literal-pathspecs diff-tree --stdin --always -p --root --no-renames
    /// [-- <paths>...]` child fed the ids, its stdout fed to one `git patch-id
    /// --stable` child. An id it does not print is an error: git skips a
    /// commit it cannot read with exit 0, which would read as no change. Plumbing `diff-tree` because `git diff` and `git
    /// show` text follows `diff.*` configuration; `patch-id` ignores
    /// whitespace and line numbers, the text does not. Each patch's text is
    /// the diff `diff-tree` prints after that commit's id line. No commit,
    /// or no change, spawns no `patch-id` child; a change `patch-id` names no id
    /// for is an error.
    pub fn patch_ids(
        &self,
        git: &Git,
        commits: &[ObjectId],
        paths: &[Vec<u8>],
    ) -> Result<Vec<(ObjectId, Patch)>, Error> {
        if commits.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = os_args(&[
            "--literal-pathspecs",
            "diff-tree",
            "--stdin",
            "--always",
            "-p",
            "--root",
            "--no-renames",
            EVERY_SUBMODULE,
        ]);
        if !paths.is_empty() {
            args.extend(path_args(paths));
        }
        let patches = self.fed_history_read(git, &args, &id_lines(commits))?;
        let sections = commit_sections(&patches);
        if let Some(skipped) = commits
            .iter()
            .find(|id| !sections.contains_key(id.to_string().as_bytes()))
        {
            return Err(Error::GitBadOutput {
                argv: args,
                problem: format!("nothing for {skipped}, so what it changed is not known"),
            });
        }
        if sections.values().all(Vec::is_empty) {
            return Ok(Vec::new());
        }
        let ids = self.patch_ids_of(git, &patches)?;
        let named: HashSet<&[u8]> = ids.iter().map(|(_, commit)| commit.as_slice()).collect();
        let lost = sections
            .iter()
            .find(|(commit, section)| !section.is_empty() && !named.contains(commit.as_slice()));
        if let Some((commit, _)) = lost {
            return Err(Error::GitBadOutput {
                problem: format!(
                    "patch-id gave no id for {}, so its change is not known",
                    shown(commit)
                ),
                argv: args,
            });
        }
        ids.into_iter()
            .map(
                |(id, commit)| match (ObjectId::from_hex(&commit), sections.get(&commit)) {
                    (Some(named), Some(section)) => {
                        let text = normalized(section);
                        Ok((named, Patch { id, text }))
                    }
                    _ => Err(Error::GitBadOutput {
                        problem: format!(
                            "patch-id names {}, which diff-tree printed no diff for",
                            shown(&commit)
                        ),
                        argv: args.clone(),
                    }),
                },
            )
            .collect()
    }

    /// The patch of the change from `base` to `tip` limited to `paths`,
    /// or `None` when there is none: one `git --literal-pathspecs diff-tree
    /// -p --no-renames <base> <tip> -- <paths>...` child read as
    /// `history_read` reads, its stdout fed to one `git patch-id --stable`
    /// child, the whole stdout its text. Plumbing for the reason
    /// `patch_ids` gives.
    pub fn patch_id_of(
        &self,
        git: &Git,
        base: &ObjectId,
        tip: &ObjectId,
        paths: &[Vec<u8>],
    ) -> Result<Option<Patch>, Error> {
        let mut args = os_args(&["--literal-pathspecs", "diff-tree", "-p", "--no-renames"]);
        args.push(EVERY_SUBMODULE.into());
        args.extend([base.to_string().into(), tip.to_string().into()]);
        args.extend(path_args(paths));
        let (argv, output) = self.history_read(git, no_fsmonitor(args))?;
        let patch = succeeded(argv, output)?;
        Ok(self.patch_ids_of(git, &patch)?.pop().map(|(id, _)| Patch {
            id,
            text: normalized(&patch),
        }))
    }

    /// The patch-ids `git patch-id --stable` prints for `patches`, in order,
    /// each with the commit id on its line as hex (all zeros for a patch
    /// with no commit line). Empty `patches` spawns no child.
    fn patch_ids_of(&self, git: &Git, patches: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Error> {
        if patches.is_empty() {
            return Ok(Vec::new());
        }
        const ARGS: [&str; 2] = ["patch-id", "--stable"];
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let stdout = git.run_with_input(cwd, ARGS, patches)?;
        let bad = |problem: String| Error::GitBadOutput {
            argv: os_args(&ARGS),
            problem,
        };
        let Some(body) = stdout.strip_suffix(b"\n") else {
            return Err(bad(format!(
                "{} is not LF-terminated lines",
                shown(&stdout)
            )));
        };
        body.split(|byte| *byte == b'\n')
            .map(|line| {
                let mut words = line.split(|byte| *byte == b' ');
                match (words.next(), words.next(), words.next()) {
                    (Some(patch_id), Some(commit), None)
                        if ObjectId::from_hex(patch_id).is_some()
                            && ObjectId::from_hex(commit).is_some() =>
                    {
                        Ok((
                            String::from_utf8_lossy(patch_id).into_owned(),
                            commit.to_vec(),
                        ))
                    }
                    _ => Err(bad(format!(
                        "{} is not a patch-id and a commit",
                        shown(line)
                    ))),
                }
            })
            .collect()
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

    /// `fed_history_read` for a child that may fetch: it may take `deadline`
    /// and asks for nothing on the terminal, as `fetch_branch`'s child.
    pub(super) fn fetching_history_read(
        &self,
        git: &Git,
        args: &[OsString],
        input: &[u8],
        deadline: Duration,
    ) -> Result<Vec<u8>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let mut argv = os_args(&[NO_REPLACE_OBJECTS]);
        argv.extend(no_fsmonitor(args.iter().cloned()));
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
            (TERMINAL_PROMPT_VAR, OsStr::new("0")),
        ];
        git.run_with_input_within(cwd, &argv, input, &vars, deadline)
    }

    /// Runs `git --no-replace-objects <args>` with `input` on its stdin and
    /// the graft and shallow files of `history_read`, and returns its
    /// stdout; a non-zero exit is `Error::GitFailed`.
    pub(super) fn fed_history_read(
        &self,
        git: &Git,
        args: &[OsString],
        input: &[u8],
    ) -> Result<Vec<u8>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let mut argv = os_args(&[NO_REPLACE_OBJECTS]);
        argv.extend(no_fsmonitor(args.iter().cloned()));
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        git.run_setting_vars(cwd, &argv, Some(input), &vars)
    }
}

/// `diff-tree --stdin` output split at the id line it prints before each
/// commit's diff: each commit id as hex, and the diff lines after it. No
/// diff line is a bare id: each starts with a header word or with ` `,
/// `+`, `-`, `@` or `\`.
fn commit_sections(output: &[u8]) -> HashMap<Vec<u8>, Vec<u8>> {
    let mut sections: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
    let mut current: Option<Vec<u8>> = None;
    for line in output.split_inclusive(|byte| *byte == b'\n') {
        let bare = line.strip_suffix(b"\n").unwrap_or(line);
        if ObjectId::from_hex(bare).is_some() {
            sections.entry(bare.to_vec()).or_default();
            current = Some(bare.to_vec());
        } else if let Some(section) = current.as_ref().and_then(|id| sections.get_mut(id)) {
            section.extend_from_slice(line);
        }
    }
    sections
}

/// `patch` with each line starting `index ` dropped and each line
/// starting `@@ ` cut to `@@`, every other byte kept. An `index` line
/// names the blobs before and after, which equal text makes equal. A hunk
/// header holds the hunk's line numbers and function context, which an
/// integration edit above the hunk changes while the hunk's own lines stay
/// (D-22). Inside a hunk every line starts with ` `, `+`, `-` or `\`, so
/// neither rule touches a changed or context line, and the `diff --git`,
/// mode, `---` and `+++` lines, with their paths, stay byte-exact.
fn normalized(patch: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(patch.len());
    for line in patch.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(b"index ") {
            continue;
        }
        if line.starts_with(b"@@ ") {
            text.extend_from_slice(b"@@\n");
        } else {
            text.extend_from_slice(line);
        }
    }
    text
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
pub(super) fn succeeded(
    argv: Vec<OsString>,
    output: std::process::Output,
) -> Result<Vec<u8>, Error> {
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

/// `args`, a `diff-tree` or `check-attr` argv, with the user's file system
/// monitor off for that child: both read the index, and reading it starts
/// the program `core.fsmonitor` names, or git's own daemon, though neither
/// looks at a file of the worktree (D-44).
pub(super) fn no_fsmonitor(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut argv = os_args(&["-c", "core.fsmonitor=false"]);
    argv.extend(args);
    argv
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

/// `--` and then `paths`, the argv tail of a path-limited child.
fn path_args(paths: &[Vec<u8>]) -> impl Iterator<Item = OsString> + '_ {
    std::iter::once(OsString::from("--")).chain(
        paths
            .iter()
            .map(|path| OsStr::from_bytes(path).to_os_string()),
    )
}
