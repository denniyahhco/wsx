//! The pushed range and each of its commits' paths, read through the git
//! binary as git sees them (D-06), so every repository setting applies as git
//! applies it; no gix walk or tree diff is involved. Grafts and a shallow
//! boundary are the exception: the guard refuses a repository that has
//! either before it reads a range, and the range children run with
//! `GIT_GRAFT_FILE` and `GIT_SHALLOW_FILE` naming paths that cannot exist,
//! so one written after that check cannot shorten the range (D-06 as
//! amended); below a real shallow boundary the read then fails.
//!
//! Each read is one git child that leads with `--no-replace-objects` and
//! `--no-lazy-fetch`, as every model child does (D-13, D-22). It takes only
//! validated hex ids: the range's ids follow `--end-of-options` on argv, and
//! the commits whose paths are read go on stdin, one per line, so no ref name
//! or path is ever an argument. The range is LF-framed (one full hex id per
//! line) and the paths NUL-framed (`-z`), raw bytes, never quoted. Every
//! caller reads these after `model::resolve` has named the commits (05-01's
//! read order).
//!
//! The paths are git's raw diff of each commit against its first parent
//! (`--diff-merges=first-parent`; a root commit against the empty tree),
//! with no rename or copy detection (D-07): a rename lists both its old and
//! its new path. `-t` lists tree entries too, so an empty tree a commit adds
//! or removes is seen.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use super::repo::Repo;
use super::trees::MODE_TREE;
use super::{Error, Git, NO_LAZY_FETCH, NO_REPLACE_OBJECTS, ObjectId};

/// The paths of one commit in a range: each path, raw, with whether it is a
/// tree, as `guard::judged_paths` takes them.
pub type CommitPaths = (ObjectId, Vec<(Vec<u8>, bool)>);

/// The argv of the range child, before the tip and the exclusions.
const RANGE_ARGS: [&str; 4] = [
    NO_REPLACE_OBJECTS,
    NO_LAZY_FETCH,
    "rev-list",
    "--end-of-options",
];

/// The argv of the paths child: commit ids on stdin, every input id printed
/// (`--always`, so an empty commit is a header with nothing after it), each
/// change as a raw record and its one path, NUL-terminated, trees included,
/// against the first parent, with no rename, copy, relative, external diff,
/// textconv or submodule ignore behaviour that config could turn on (D-07);
/// `--ignore-submodules=none` overrides `submodule.<name>.ignore` from
/// `.gitmodules` or config, which would otherwise drop a gitlink's add or
/// delete from the output.
const PATHS_ARGS: [&str; 16] = [
    NO_REPLACE_OBJECTS,
    NO_LAZY_FETCH,
    "diff-tree",
    "--stdin",
    "--always",
    "-z",
    "-r",
    "-t",
    "--root",
    "--no-renames",
    "--no-relative",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=none",
    "--raw",
    "--diff-merges=first-parent",
];

/// The variable naming the graft file git reads in place of `info/grafts`.
pub(super) const GRAFT_FILE_VAR: &str = "GIT_GRAFT_FILE";

/// The variable naming the shallow file git reads in place of `shallow`.
pub(super) const SHALLOW_FILE_VAR: &str = "GIT_SHALLOW_FILE";

/// The argv of the shallow child.
const SHALLOW_ARGS: [&str; 4] = [
    NO_REPLACE_OBJECTS,
    NO_LAZY_FETCH,
    "rev-parse",
    "--is-shallow-repository",
];

/// The argv of the ahead/behind child before its one `<ours>...<theirs>`
/// operand.
const AHEAD_BEHIND_ARGS: [&str; 5] = [
    NO_REPLACE_OBJECTS,
    NO_LAZY_FETCH,
    "rev-list",
    "--left-right",
    "--count",
];

/// The argv of the presence child: ids on stdin, each answered with its id
/// alone when the object is present and `<id> missing` when it is not.
const PRESENCE_ARGS: [&str; 4] = [
    NO_REPLACE_OBJECTS,
    NO_LAZY_FETCH,
    "cat-file",
    "--batch-check=%(objectname)",
];

impl Repo {
    /// The commits reachable from `tip` and from none of `exclude`, in
    /// `git rev-list`'s order (newest first): one
    /// `git --no-replace-objects --no-lazy-fetch rev-list --end-of-options
    /// <tip> ^<exclusion>...` child, with `no_history_files` set on it.
    /// Nothing printed is no commit. The child's
    /// failure (an exclusion git does not hold, say) is `Error::GitFailed`;
    /// output that is not LF-terminated full hex ids is `Error::GitBadOutput`
    /// with the argv.
    pub fn range_commits(
        &self,
        git: &Git,
        tip: &ObjectId,
        exclude: &[ObjectId],
    ) -> Result<Vec<ObjectId>, Error> {
        let mut argv: Vec<OsString> = RANGE_ARGS.iter().map(OsString::from).collect();
        argv.push(tip.to_string().into());
        argv.extend(exclude.iter().map(|id| format!("^{id}").into()));
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        let stdout = git.run_setting_vars(cwd, &argv, None, &vars)?;
        parse_range(&stdout).map_err(|problem| Error::GitBadOutput { argv, problem })
    }

    /// The commits reachable from `tip` and from none of `exclude`, each with
    /// its parents in order, in `git rev-list`'s order (newest first): one
    /// `git --no-replace-objects --no-lazy-fetch rev-list --parents
    /// [--first-parent] --end-of-options <tip> ^<exclusion>...` child with
    /// `no_history_files` set on it, as `range_commits` runs. With
    /// `first_parent` the walk follows only first parents, but git still
    /// prints every parent, so a merge's first parent is its first listed.
    /// The child's failure is `Error::GitFailed`;
    /// a line that is not space-separated full hex ids is
    /// `Error::GitBadOutput` with the argv.
    pub(crate) fn commits_with_parents(
        &self,
        git: &Git,
        tip: &ObjectId,
        exclude: &[ObjectId],
        first_parent: bool,
    ) -> Result<Vec<(ObjectId, Vec<ObjectId>)>, Error> {
        let mut options = vec!["--parents"];
        if first_parent {
            options.push("--first-parent");
        }
        let argv = range_argv(&options, tip, exclude, None);
        let stdout = self.run_range(git, &argv)?;
        parse_parents(&stdout).map_err(|problem| Error::GitBadOutput { argv, problem })
    }

    /// The non-merge commits on `tip`'s first-parent line, outside every
    /// `exclude`, that change `path` against their first parent, newest
    /// first: one `git --no-replace-objects --no-lazy-fetch rev-list
    /// --first-parent --no-merges --end-of-options <tip> ^<exclusion>... --
    /// :(literal)<path>` child with `no_history_files` set on it, run at the
    /// worktree root so the pathspec names a top-level path. Errors as
    /// `range_commits`.
    pub(crate) fn first_parent_changes(
        &self,
        git: &Git,
        tip: &ObjectId,
        exclude: &[ObjectId],
        path: &[u8],
    ) -> Result<Vec<ObjectId>, Error> {
        let argv = range_argv(&["--first-parent", "--no-merges"], tip, exclude, Some(path));
        let stdout = self.run_range(git, &argv)?;
        parse_range(&stdout).map_err(|problem| Error::GitBadOutput { argv, problem })
    }

    /// Runs a rev-list `argv` as `range_commits` does: at the worktree (or
    /// the git directory), with `no_history_files` set.
    fn run_range(&self, git: &Git, argv: &[OsString]) -> Result<Vec<u8>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        git.run_setting_vars(cwd, argv, None, &vars)
    }

    /// Each of `ids`, in order, with the paths it changes against its first
    /// parent and whether each is a tree, from one
    /// `git --no-replace-objects --no-lazy-fetch diff-tree --stdin ...` child
    /// (`PATHS_ARGS`) fed each id and an LF, with `no_history_files` set on
    /// it.
    /// No id spawns no child. The child's failure is `Error::GitFailed`;
    /// output `parse_commit_paths` refuses is `Error::GitBadOutput` with
    /// `PATHS_ARGS` as the argv.
    pub fn commit_paths(&self, git: &Git, ids: &[ObjectId]) -> Result<Vec<CommitPaths>, Error> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = Vec::new();
        for id in ids {
            input.extend_from_slice(id.to_string().as_bytes());
            input.push(b'\n');
        }
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        let stdout = git.run_setting_vars(cwd, PATHS_ARGS, Some(&input), &vars)?;
        parse_commit_paths(&stdout, ids).map_err(|problem| Error::GitBadOutput {
            argv: PATHS_ARGS.iter().map(OsString::from).collect(),
            problem,
        })
    }

    /// Whether this repository has each of `ids`, in order, from one
    /// `git --no-replace-objects --no-lazy-fetch cat-file
    /// --batch-check=%(objectname)` child (`PRESENCE_ARGS`) fed each id and
    /// an LF through `Git::run_with_input`. `--no-lazy-fetch` keeps a partial
    /// clone from fetching a missing object, so an absent id is `false`, never
    /// a network call (D-11). No id spawns no child. The child's failure is
    /// `Error::GitFailed`; an answer `parse_presence` refuses is
    /// `Error::GitBadOutput` with `PRESENCE_ARGS` as the argv.
    pub fn objects_present(&self, git: &Git, ids: &[ObjectId]) -> Result<Vec<bool>, Error> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = Vec::new();
        for id in ids {
            input.extend_from_slice(id.to_string().as_bytes());
            input.push(b'\n');
        }
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let stdout = git.run_with_input(cwd, PRESENCE_ARGS, &input)?;
        parse_presence(&stdout, ids).map_err(|problem| Error::GitBadOutput {
            argv: PRESENCE_ARGS.iter().map(OsString::from).collect(),
            problem,
        })
    }

    /// Whether `err` is a read in a partial clone that failed for an object that
    /// is not there: the message git or gix gave names a full object id that
    /// `objects_present` finds missing here. The object may be one the clone
    /// left out or one lost to damage; this does not tell them apart (D-32).
    /// Any other failure is `false`: one that names no id, one whose ids are
    /// all present, and every failure in a repository that is no partial clone,
    /// where a missing object can only be damage.
    /// The ids are the evidence rather than the wording, which git translates.
    pub fn lacks_object_in_partial_clone(&self, git: &Git, err: &Error) -> Result<bool, Error> {
        let message = match err {
            Error::GitFailed { stderr, .. } => stderr.as_slice(),
            Error::Gix { message, .. } => message.as_bytes(),
            Error::ObjectMissing { request } => request,
            _ => return Ok(false),
        };
        if !self.is_partial_clone() {
            return Ok(false);
        }
        let present = self.objects_present(git, &ids_in(message))?;
        Ok(present.contains(&false))
    }
}

/// Every full object id `text` holds as a word of its own, in order.
fn ids_in(text: &[u8]) -> Vec<ObjectId> {
    text.split(|byte| !byte.is_ascii_alphanumeric())
        .filter_map(ObjectId::from_hex)
        .collect()
}

/// How many commits each of two commits has that the other lacks, as git
/// counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitCounts {
    /// The commits only the first has.
    pub ahead: i64,
    /// The commits only the second has.
    pub behind: i64,
}

impl Repo {
    /// How many commits `ours` has that `theirs` lacks, and the reverse, from
    /// one `git --no-replace-objects --no-lazy-fetch rev-list --left-right
    /// --count <ours>...<theirs>` child (`AHEAD_BEHIND_ARGS`) run where the
    /// range children run. It keeps git's own graft and shallow files, unlike
    /// those, so the answer is the one git gives in this repository (D-03).
    /// The child's failure is `Error::GitFailed`; an answer
    /// `parse_left_right` refuses is `Error::GitBadOutput` with the argv.
    pub fn count_ahead_behind(
        &self,
        git: &Git,
        ours: &ObjectId,
        theirs: &ObjectId,
    ) -> Result<CommitCounts, Error> {
        let mut argv: Vec<OsString> = AHEAD_BEHIND_ARGS.iter().map(OsString::from).collect();
        argv.push(format!("{ours}...{theirs}").into());
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let stdout = git.run(cwd, &argv)?;
        parse_left_right(&stdout).map_err(|problem| Error::GitBadOutput { argv, problem })
    }

    /// Whether this repository is shallow, from one
    /// `git --no-replace-objects --no-lazy-fetch rev-parse
    /// --is-shallow-repository` child (`SHALLOW_ARGS`) run where the range
    /// children run. It reads the shallow file it checks for, so it keeps
    /// git's own. The child's failure is `Error::GitFailed`; an answer
    /// `parse_shallow` refuses is `Error::GitBadOutput` with `SHALLOW_ARGS`.
    pub fn is_shallow(&self, git: &Git) -> Result<bool, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let stdout = git.run(cwd, SHALLOW_ARGS)?;
        parse_shallow(&stdout).map_err(|problem| Error::GitBadOutput {
            argv: SHALLOW_ARGS.iter().map(OsString::from).collect(),
            problem,
        })
    }

    /// The paths the range children's `GIT_GRAFT_FILE` and
    /// `GIT_SHALLOW_FILE` name: `<common dir>/HEAD/wsx-no-grafts` and
    /// `<common dir>/HEAD/wsx-no-shallow`, below the regular file `HEAD`,
    /// where no file can exist, so git reads no grafts and no shallow file
    /// there (D-06 as amended). Measured with git 2.56.1: a graft that hides
    /// a commit leaves rev-list its whole count under the variable, with
    /// nothing on stderr, and in a real depth-1 clone the variable makes
    /// rev-list and diff-tree exit 128 on the missing parent, failing closed.
    /// `--no-replace-objects` does not cover grafts. `list_tree` and
    /// `objects_present` follow no parent link, which is all a graft or a
    /// shallow file changes, so they keep git's.
    pub(super) fn no_history_files(&self) -> (PathBuf, PathBuf) {
        let head = self.common_dir().join("HEAD");
        (head.join("wsx-no-grafts"), head.join("wsx-no-shallow"))
    }
}

/// The answer of `git rev-parse --is-shallow-repository`: exactly `true`
/// and an LF is true, exactly `false` and an LF false; anything else is an
/// error naming it.
fn parse_shallow(stdout: &[u8]) -> Result<bool, String> {
    match stdout {
        b"true\n" => Ok(true),
        b"false\n" => Ok(false),
        other => Err(format!("{} is neither true nor false", shown(other))),
    }
}

/// The answer of the ahead/behind child: exactly digits, a tab, digits and an
/// LF, the left side's count first, each within `i64`. Anything else is an
/// error naming it, never a count of zero.
fn parse_left_right(stdout: &[u8]) -> Result<CommitCounts, String> {
    let refused = || format!("{} is not a pair of counts", shown(stdout));
    let count = |digits: &str| -> Option<i64> {
        // `parse` alone would take a sign.
        if digits.bytes().all(|byte| byte.is_ascii_digit()) {
            digits.parse().ok()
        } else {
            None
        }
    };
    let (ahead, behind) = std::str::from_utf8(stdout)
        .ok()
        .and_then(|text| text.strip_suffix('\n'))
        .and_then(|line| line.split_once('\t'))
        .ok_or_else(refused)?;
    match (count(ahead), count(behind)) {
        (Some(ahead), Some(behind)) => Ok(CommitCounts { ahead, behind }),
        _ => Err(refused()),
    }
}

/// The answers of a presence child over `ids`: one LF-terminated line per
/// id, in order, `<id>` for an object present and `<id> missing` for one
/// absent. Another line, another id, or another count is an error naming it.
fn parse_presence(stdout: &[u8], ids: &[ObjectId]) -> Result<Vec<bool>, String> {
    let body = stdout
        .strip_suffix(b"\n")
        .ok_or_else(|| "the output does not end in LF".to_owned())?;
    let lines: Vec<&[u8]> = body.split(|byte| *byte == b'\n').collect();
    if lines.len() != ids.len() {
        return Err(format!("{} answers for {} ids", lines.len(), ids.len()));
    }
    lines
        .iter()
        .zip(ids)
        .map(|(line, id)| {
            let hex = id.to_string();
            if *line == hex.as_bytes() {
                Ok(true)
            } else if *line == format!("{hex} missing").as_bytes() {
                Ok(false)
            } else {
                Err(format!("{} is not the answer for {hex}", shown(line)))
            }
        })
        .collect()
}

/// The ids of a `rev-list` answer: nothing, or LF-terminated full hex ids.
/// `RANGE_ARGS` with `options` before its `--end-of-options`, then the tip,
/// each exclusion as `^<id>`, and `-- :(literal)<path>` when a path is given.
fn range_argv(
    options: &[&str],
    tip: &ObjectId,
    exclude: &[ObjectId],
    path: Option<&[u8]>,
) -> Vec<OsString> {
    let (end, prefix) = RANGE_ARGS.split_last().expect("RANGE_ARGS is not empty");
    let mut argv: Vec<OsString> = prefix.iter().map(OsString::from).collect();
    argv.extend(options.iter().map(OsString::from));
    argv.push(OsString::from(end));
    argv.push(tip.to_string().into());
    argv.extend(exclude.iter().map(|id| format!("^{id}").into()));
    if let Some(path) = path {
        argv.push("--".into());
        argv.push(OsString::from_vec([b":(literal)", path].concat()));
    }
    argv
}

/// `rev-list --parents` output: one LF-terminated line per commit, its full
/// hex id then each parent's, space-separated. Nothing printed is no commit.
fn parse_parents(stdout: &[u8]) -> Result<Vec<(ObjectId, Vec<ObjectId>)>, String> {
    if stdout.is_empty() {
        return Ok(Vec::new());
    }
    let body = stdout
        .strip_suffix(b"\n")
        .ok_or_else(|| "the output does not end in LF".to_owned())?;
    body.split(|byte| *byte == b'\n')
        .enumerate()
        .map(|(index, line)| {
            let mut ids = line.split(|byte| *byte == b' ').map(|hex| {
                ObjectId::from_hex(hex).ok_or_else(|| {
                    format!("line {}: {} is not a full object id", index + 1, shown(hex))
                })
            });
            let commit = ids.next().expect("split yields at least one field")?;
            Ok((commit, ids.collect::<Result<Vec<_>, _>>()?))
        })
        .collect()
}

fn parse_range(stdout: &[u8]) -> Result<Vec<ObjectId>, String> {
    if stdout.is_empty() {
        return Ok(Vec::new());
    }
    let body = stdout
        .strip_suffix(b"\n")
        .ok_or_else(|| "the output does not end in LF".to_owned())?;
    body.split(|byte| *byte == b'\n')
        .enumerate()
        .map(|(index, line)| {
            ObjectId::from_hex(line).ok_or_else(|| {
                format!(
                    "line {}: {} is not a full object id",
                    index + 1,
                    shown(line)
                )
            })
        })
        .collect()
}

/// The commits of a `diff-tree --stdin --always -z --raw` stream over `ids`,
/// read by position, never by content (adversarial review finding 1). The
/// stream must end in NUL; split on NUL, the one empty slice after that NUL
/// is no token. A token that begins with `:` is a record, and the token after
/// it is its path, raw, whatever bytes it holds (a file named like a commit
/// id, or beginning with `:`, is still a path). Any other token must be the
/// next of `ids`, and starts that commit. A record before the first commit,
/// a record with no path, a rename or copy record, a token that is none of
/// these, or a stream that ends before every id started is an error naming
/// it. A path is a tree when both its record's modes are a tree's or none.
fn parse_commit_paths(stdout: &[u8], ids: &[ObjectId]) -> Result<Vec<CommitPaths>, String> {
    let body = stdout
        .strip_suffix(b"\0")
        .ok_or_else(|| "the output does not end in NUL".to_owned())?;
    let mut commits: Vec<CommitPaths> = Vec::new();
    let mut tokens = body.split(|byte| *byte == 0);
    while let Some(token) = tokens.next() {
        if token.first() == Some(&b':') {
            let current = commits
                .last_mut()
                .ok_or_else(|| format!("record {} comes before the first commit", shown(token)))?;
            let tree = record_is_tree(token)?;
            let path = tokens
                .next()
                .ok_or_else(|| format!("record {} has no path after it", shown(token)))?;
            current.1.push((path.to_vec(), tree));
            continue;
        }
        let expected = ids.get(commits.len()).ok_or_else(|| {
            format!(
                "{} follows the last commit and is not a record",
                shown(token)
            )
        })?;
        if token != expected.to_string().as_bytes() {
            return Err(format!(
                "{} is neither a record, a record's path nor the next commit {expected}",
                shown(token)
            ));
        }
        commits.push((expected.clone(), Vec::new()));
    }
    match ids.get(commits.len()) {
        Some(missing) => Err(format!("the output ends before commit {missing}")),
        None => Ok(commits),
    }
}

/// Whether the raw record `token` (`:<old mode> <new mode> <old id> <new id>
/// <status>`) is a tree's: each mode `040000` or `000000`. A record without
/// those five fields, with a mode that is not octal, or with a rename or
/// copy status is an error naming it.
fn record_is_tree(token: &[u8]) -> Result<bool, String> {
    let fields: Vec<&[u8]> = token[1..].split(|byte| *byte == b' ').collect();
    let bad = |why: &str| format!("record {} {why}", shown(token));
    let [old_mode, new_mode, _, _, status] = fields[..] else {
        return Err(bad("does not hold two modes, two ids and a status"));
    };
    if matches!(status.first(), Some(b'R' | b'C')) {
        return Err(bad("is a rename or copy, which --no-renames rules out"));
    }
    let treeish = |mode: &[u8]| -> Result<bool, String> {
        let value = std::str::from_utf8(mode)
            .ok()
            .filter(|text| text.len() == 6)
            .and_then(|text| u32::from_str_radix(text, 8).ok())
            .ok_or_else(|| bad("has a mode that is not six octal digits"))?;
        Ok(value == MODE_TREE || value == 0)
    };
    Ok(treeish(old_mode)? && treeish(new_mode)?)
}

/// `bytes` for a message: lossily as text, quoted and escaped.
fn shown(bytes: &[u8]) -> String {
    format!("{:?}", String::from_utf8_lossy(bytes))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::io::Write;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::process::Stdio;

    use proptest::prelude::*;
    use proptest::test_runner::Config;

    use super::super::Error;
    use super::super::testing::{
        self, Scratch, T0, TICK, commit_all, git_in_env, git_ok, object_id, write,
    };
    use super::super::{Git, ObjectId, Repo};
    use super::{
        CommitCounts, PATHS_ARGS, ids_in, parse_commit_paths, parse_left_right, parse_presence,
        parse_shallow,
    };

    /// The cases each property runs.
    const PROPERTY_CASES: u32 = 2048;

    /// The config every `proptest!` block here takes: `PROPERTY_CASES`
    /// cases and no failure file, since the container mounts the checkout
    /// read-only.
    fn property_config() -> Config {
        Config {
            cases: PROPERTY_CASES,
            failure_persistence: None,
            ..Config::default()
        }
    }

    /// The flags D-07 requires in `PATHS_ARGS`.
    const D07_FLAGS: [&str; 10] = [
        "--no-renames",
        "--no-relative",
        "--no-ext-diff",
        "--no-textconv",
        "--diff-merges=first-parent",
        "-z",
        "-r",
        "-t",
        "--raw",
        "--ignore-submodules=none",
    ];

    /// The prefixes of the rename and copy detection flags D-07 forbids.
    const DETECTION_FLAGS: [&str; 4] = ["-M", "-C", "--find-renames", "--find-copies"];

    /// A fresh repository at `<scratch root>/repo`, canonical.
    fn init(scratch: &Scratch) -> PathBuf {
        let repo = scratch.root.join("repo");
        git_ok(scratch, &scratch.root, ["init", "--quiet", "repo"])
            .unwrap_or_else(|err| panic!("{err}"));
        repo.canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize repo: {err}"))
    }

    /// Writes `content` to `path` in `repo` and commits everything as `message`
    /// at `T0 + step * TICK`; returns the commit's id.
    fn commit_file(
        scratch: &Scratch,
        repo: &Path,
        path: &[u8],
        content: &[u8],
        step: i64,
    ) -> ObjectId {
        write(&repo.join(OsStr::from_bytes(path)), content).unwrap_or_else(|err| panic!("{err}"));
        commit(scratch, repo, step)
    }

    /// Commits everything in `repo` at `T0 + step * TICK`; returns HEAD.
    fn commit(scratch: &Scratch, repo: &Path, step: i64) -> ObjectId {
        let message = format!("commit {step}");
        commit_all(scratch, repo, &message, T0 + step * TICK).unwrap_or_else(|err| panic!("{err}"));
        head(scratch, repo)
    }

    /// git's id of HEAD in `repo`.
    fn head(scratch: &Scratch, repo: &Path) -> ObjectId {
        object_id(scratch, repo, "HEAD").unwrap_or_else(|err| panic!("{err}"))
    }

    /// `Repo::discover(repo)` and a helper whose children see the scratch
    /// environment.
    fn open(scratch: &Scratch, repo: &Path) -> (Repo, Git) {
        let found =
            Repo::discover(repo).unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let git = Git::for_repo(scratch.env.clone(), &found);
        (found, git)
    }

    /// The stdout of git's own `args` in `dir` with `input` on stdin; fails
    /// the test unless it exits 0.
    fn git_fed(scratch: &Scratch, dir: &Path, args: &[&str], input: &[u8]) -> Vec<u8> {
        let mut child = testing::command("git", dir, &scratch.env)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|err| panic!("spawn git {args:?}: {err}"));
        child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(input)
            .unwrap_or_else(|err| panic!("write git {args:?}'s stdin: {err}"));
        let output = child
            .wait_with_output()
            .unwrap_or_else(|err| panic!("wait for git {args:?}: {err}"));
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            testing::failed_run(&format!("git {args:?}"), &output)
        );
        output.stdout
    }

    /// `ids` as diff-tree's stdin: each id and an LF.
    fn id_lines(ids: &[&ObjectId]) -> Vec<u8> {
        ids.iter()
            .map(|id| format!("{id}\n"))
            .collect::<String>()
            .into_bytes()
    }

    /// The ids `git rev-list <args>` prints in `dir`, in order.
    fn git_rev_list(scratch: &Scratch, dir: &Path, args: &[&str]) -> Vec<ObjectId> {
        let stdout = git_ok(scratch, dir, ["rev-list"].iter().chain(args))
            .unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8(stdout)
            .expect("rev-list printed UTF-8")
            .lines()
            .map(ObjectId::for_test)
            .collect()
    }

    /// `Repo::range_commits` in `repo`, panicking on an error.
    fn range(
        scratch: &Scratch,
        repo: &Path,
        tip: &ObjectId,
        exclude: &[ObjectId],
    ) -> Vec<ObjectId> {
        let (found, git) = open(scratch, repo);
        found
            .range_commits(&git, tip, exclude)
            .unwrap_or_else(|err| panic!("range_commits: {err}"))
    }

    /// `Repo::commit_paths` in `repo`, panicking on an error.
    fn paths_of(scratch: &Scratch, repo: &Path, ids: &[ObjectId]) -> Vec<super::CommitPaths> {
        let (found, git) = open(scratch, repo);
        found
            .commit_paths(&git, ids)
            .unwrap_or_else(|err| panic!("commit_paths: {err}"))
    }

    /// One commit's expected paths.
    fn entry(id: &ObjectId, paths: &[(&[u8], bool)]) -> super::CommitPaths {
        (
            id.clone(),
            paths
                .iter()
                .map(|(path, tree)| (path.to_vec(), *tree))
                .collect(),
        )
    }

    /// `stdout` split into its NUL-terminated tokens, lossily as text.
    fn tokens(stdout: &[u8]) -> Vec<String> {
        let body = stdout.strip_suffix(b"\0").unwrap_or(stdout);
        body.split(|byte| *byte == 0)
            .map(|token| String::from_utf8_lossy(token).into_owned())
            .collect()
    }

    /// The D-07 flags missing from `args`, then the detection flags in it.
    fn d07_problems(args: &[&str]) -> Vec<String> {
        let missing = D07_FLAGS
            .iter()
            .filter(|flag| !args.contains(flag))
            .map(|flag| format!("missing {flag}"));
        let forbidden = args
            .iter()
            .filter(|arg| DETECTION_FLAGS.iter().any(|flag| arg.starts_with(flag)))
            .map(|arg| format!("forbidden {arg}"));
        missing.chain(forbidden).collect()
    }

    /// A raw record of an added file.
    fn added_record() -> String {
        format!(":000000 100644 {} {} A", "0".repeat(40), "e".repeat(40))
    }

    #[test]
    fn range_commits_matches_git_rev_list() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-rev-list").expect("scratch");
        let repo = init(&scratch);
        let root = commit_file(&scratch, &repo, b"code", b"0\n", 0);
        commit_file(&scratch, &repo, b"code", b"1\n", 1);
        git_ok(&scratch, &repo, ["checkout", "--quiet", "-b", "side"])
            .unwrap_or_else(|err| panic!("{err}"));
        commit_file(&scratch, &repo, b"side", b"s\n", 2);
        git_ok(&scratch, &repo, ["checkout", "--quiet", "main"])
            .unwrap_or_else(|err| panic!("{err}"));
        commit_file(&scratch, &repo, b"code", b"3\n", 3);
        let env = testing::dated(&scratch.env, T0 + 4 * TICK);
        let merged = git_in_env(&env, &repo, ["merge", "--quiet", "--no-edit", "side"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            merged.status.code(),
            Some(0),
            "{}",
            testing::failed_run("git merge", &merged)
        );
        let tip = commit_file(&scratch, &repo, b"code", b"5\n", 5);

        let expected = git_rev_list(&scratch, &repo, &[&tip.to_string(), &format!("^{root}")]);
        assert_eq!(expected.len(), 5, "git's range: {expected:?}");
        assert_eq!(range(&scratch, &repo, &tip, &[root]), expected);
    }

    #[test]
    fn range_commits_excludes_the_bound_and_includes_its_child() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-bound").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"code", b"a\n", 0);
        let bound = commit_file(&scratch, &repo, b"code", b"b\n", 1);
        let child = commit_file(&scratch, &repo, b"code", b"c\n", 2);
        let tip = commit_file(&scratch, &repo, b"code", b"d\n", 3);
        let ids = range(&scratch, &repo, &tip, std::slice::from_ref(&bound));
        assert!(
            ids.contains(&child),
            "the bound's child is in the range: {ids:?}"
        );
        assert!(
            !ids.contains(&bound),
            "the bound is outside the range: {ids:?}"
        );
        assert_eq!(ids, [tip, child]);
    }

    #[test]
    fn range_commits_of_a_tip_at_the_bound_is_empty() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-at-bound").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"code", b"a\n", 0);
        let tip = commit_file(&scratch, &repo, b"code", b"b\n", 1);
        assert_eq!(
            range(&scratch, &repo, &tip, std::slice::from_ref(&tip)),
            Vec::<ObjectId>::new()
        );
        assert_eq!(
            range(&scratch, &repo, &tip, &[]).len(),
            2,
            "control: unbounded, both commits"
        );
    }

    #[test]
    fn commit_paths_lists_a_merge_against_its_first_parent() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-merge").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"f.txt", b"base\n", 0);
        git_ok(&scratch, &repo, ["checkout", "--quiet", "-b", "other"])
            .unwrap_or_else(|err| panic!("{err}"));
        commit_file(&scratch, &repo, b"f.txt", b"other\n", 1);
        git_ok(&scratch, &repo, ["checkout", "--quiet", "main"])
            .unwrap_or_else(|err| panic!("{err}"));
        commit_file(&scratch, &repo, b"f.txt", b"main\n", 2);
        let conflicted = testing::git(&scratch, &repo, ["merge", "--quiet", "other"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            conflicted.status.code(),
            Some(1),
            "{}",
            testing::failed_run("git merge", &conflicted)
        );
        write(&repo.join("f.txt"), b"resolved\n").unwrap_or_else(|err| panic!("{err}"));
        let merge = commit_file(&scratch, &repo, b"notes/merged.txt", b"m\n", 3);

        let plain = git_fed(
            &scratch,
            &repo,
            &["diff-tree", "--stdin", "-z", "-r", "--name-only"],
            &id_lines(&[&merge]),
        );
        assert!(
            !tokens(&plain)
                .iter()
                .any(|token| token == "notes/merged.txt"),
            "control: without --diff-merges git lists no path for the merge: {:?}",
            tokens(&plain)
        );
        assert_eq!(
            paths_of(&scratch, &repo, std::slice::from_ref(&merge)),
            [entry(
                &merge,
                &[
                    (b"f.txt", false),
                    (b"notes", true),
                    (b"notes/merged.txt", false)
                ]
            )]
        );
    }

    #[test]
    fn commit_paths_lists_both_sides_of_a_rename() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-rename").expect("scratch");
        let repo = init(&scratch);
        write(&repo.join("src/keep.txt"), b"keep\n").unwrap_or_else(|err| panic!("{err}"));
        commit_file(&scratch, &repo, b"notes/a.txt", b"moved content\n", 0);
        git_ok(&scratch, &repo, ["mv", "notes/a.txt", "src/a.txt"])
            .unwrap_or_else(|err| panic!("{err}"));
        let rename = commit(&scratch, &repo, 1);

        let detected = git_ok(
            &scratch,
            &repo,
            [
                "diff-tree",
                "-M",
                "-r",
                "--no-commit-id",
                "--name-only",
                rename.to_string().as_str(),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            String::from_utf8_lossy(&detected),
            "src/a.txt\n",
            "control: with -M git lists only the new name"
        );
        assert_eq!(
            paths_of(&scratch, &repo, std::slice::from_ref(&rename)),
            [entry(
                &rename,
                &[
                    (b"notes", true),
                    (b"notes/a.txt", false),
                    (b"src", true),
                    (b"src/a.txt", false)
                ]
            )]
        );
    }

    #[test]
    fn commit_paths_reads_raw_bytes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-raw").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"code", b"0\n", 0);
        write(&repo.join(OsStr::from_bytes(b"a\nb")), b"newline\n")
            .unwrap_or_else(|err| panic!("{err}"));
        let added = commit_file(&scratch, &repo, b"x\xff", b"high byte\n", 1);
        assert_eq!(
            paths_of(&scratch, &repo, std::slice::from_ref(&added)),
            [entry(&added, &[(b"a\nb", false), (b"x\xff", false)])]
        );
    }

    #[test]
    fn commit_paths_keeps_an_empty_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-empty-commit").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"code", b"0\n", 0);
        let code = commit_file(&scratch, &repo, b"code", b"1\n", 1);
        let env = testing::dated(&scratch.env, T0 + 2 * TICK);
        let made = git_in_env(
            &env,
            &repo,
            ["commit", "--quiet", "--allow-empty", "-m", "empty"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            made.status.code(),
            Some(0),
            "{}",
            testing::failed_run("git commit", &made)
        );
        let empty = head(&scratch, &repo);

        let names = git_fed(
            &scratch,
            &repo,
            &[
                "diff-tree",
                "--stdin",
                "--always",
                "-z",
                "-r",
                "--name-only",
            ],
            &id_lines(&[&empty, &code]),
        );
        assert_eq!(
            String::from_utf8_lossy(&names),
            format!("{empty}\0{code}\0code\0"),
            "control: the --name-only stream a header-matching parser misreads"
        );
        assert_eq!(
            paths_of(&scratch, &repo, &[empty.clone(), code.clone()]),
            [entry(&empty, &[]), entry(&code, &[(b"code", false)])]
        );
    }

    #[test]
    fn commit_paths_lists_only_the_changed_path_of_each_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-each").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"code", b"0\n", 0);
        let first = commit_file(&scratch, &repo, b"code", b"1\n", 1);
        let second = commit_file(&scratch, &repo, b"code", b"2\n", 2);
        let found = paths_of(&scratch, &repo, &[second.clone(), first.clone()]);
        assert_eq!(
            found,
            [
                entry(&second, &[(b"code", false)]),
                entry(&first, &[(b"code", false)])
            ]
        );
        let ids = [first.to_string(), second.to_string()];
        assert!(
            found
                .iter()
                .flat_map(|(_, paths)| paths)
                .all(|(path, _)| !ids.iter().any(|id| id.as_bytes() == path.as_slice())),
            "no path is a commit id: {found:?}"
        );
    }

    #[test]
    fn commit_paths_judges_a_file_named_like_the_next_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-id-name").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"code", b"0\n", 0);
        let previous = commit_file(&scratch, &repo, b"code", b"1\n", 1);
        let name = previous.to_string();
        let next = commit_file(
            &scratch,
            &repo,
            name.as_bytes(),
            b"named like a commit\n",
            2,
        );

        let names = git_fed(
            &scratch,
            &repo,
            &[
                "diff-tree",
                "--stdin",
                "--always",
                "-z",
                "-r",
                "--name-only",
            ],
            &id_lines(&[&next, &previous]),
        );
        assert_eq!(
            tokens(&names),
            [
                next.to_string(),
                name.clone(),
                name.clone(),
                "code".to_owned()
            ],
            "control: the --name-only stream holds the id twice in a row"
        );
        assert_eq!(
            paths_of(&scratch, &repo, &[next.clone(), previous.clone()]),
            [
                entry(&next, &[(name.as_bytes(), false)]),
                entry(&previous, &[(b"code", false)])
            ]
        );
    }

    #[test]
    fn commit_paths_marks_an_empty_tree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-empty-tree").expect("scratch");
        let repo = init(&scratch);
        let base = commit_file(&scratch, &repo, b"code", b"0\n", 0);
        let empty_tree = String::from_utf8(git_fed(&scratch, &repo, &["mktree"], b""))
            .expect("mktree printed UTF-8");
        let listing = git_ok(&scratch, &repo, ["ls-tree", base.to_string().as_str()])
            .unwrap_or_else(|err| panic!("{err}"));
        let mut entries = listing;
        entries.extend_from_slice(
            format!("040000 tree {}\tnotes\n", empty_tree.trim_end()).as_bytes(),
        );
        let tree = String::from_utf8(git_fed(&scratch, &repo, &["mktree"], &entries))
            .expect("mktree printed UTF-8");
        let env = testing::dated(&scratch.env, T0 + TICK);
        let made = git_in_env(
            &env,
            &repo,
            [
                "commit-tree",
                tree.trim_end(),
                "-p",
                base.to_string().as_str(),
                "-m",
                "empty notes",
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            made.status.code(),
            Some(0),
            "{}",
            testing::failed_run("git commit-tree", &made)
        );
        let commit = ObjectId::for_test(String::from_utf8_lossy(&made.stdout).trim_end());

        let without_t = git_ok(
            &scratch,
            &repo,
            [
                "diff-tree",
                "-r",
                "--no-commit-id",
                "--name-only",
                commit.to_string().as_str(),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            String::from_utf8_lossy(&without_t),
            "",
            "control: without -t git lists no path for an empty tree"
        );
        assert_eq!(
            paths_of(&scratch, &repo, std::slice::from_ref(&commit)),
            [entry(&commit, &[(b"notes", true)])]
        );
    }

    #[test]
    fn paths_args_pin_the_d07_flags() {
        assert_eq!(d07_problems(&PATHS_ARGS), Vec::<String>::new());
        let without: Vec<&str> = PATHS_ARGS
            .iter()
            .copied()
            .filter(|arg| *arg != "--no-relative")
            .collect();
        assert_eq!(
            d07_problems(&without),
            ["missing --no-relative"],
            "control: the check names a removed flag"
        );
        let mut detecting = PATHS_ARGS.to_vec();
        detecting.push("-M");
        assert_eq!(
            d07_problems(&detecting),
            ["forbidden -M"],
            "control: the check names an added rename flag"
        );
    }

    #[test]
    fn commit_paths_lists_a_root_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-root").expect("scratch");
        let repo = init(&scratch);
        write(&repo.join("a"), b"a\n").unwrap_or_else(|err| panic!("{err}"));
        let root = commit_file(&scratch, &repo, b"d/b", b"b\n", 0);
        assert_eq!(
            paths_of(&scratch, &repo, std::slice::from_ref(&root)),
            [entry(
                &root,
                &[(b"a", false), (b"d", true), (b"d/b", false)]
            )]
        );
    }

    #[test]
    fn commit_paths_ignores_diff_relative() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-relative").expect("scratch");
        let repo = init(&scratch);
        commit_file(&scratch, &repo, b"sub/keep.txt", b"keep\n", 0);
        write(&repo.join("top.txt"), b"top\n").unwrap_or_else(|err| panic!("{err}"));
        let added = commit_file(&scratch, &repo, b"sub/s.txt", b"s\n", 1);
        git_ok(&scratch, &repo, ["config", "diff.relative", "true"])
            .unwrap_or_else(|err| panic!("{err}"));
        let sub = repo.join("sub");

        let porcelain = git_ok(
            &scratch,
            &sub,
            [
                "log",
                "--format=",
                "--name-only",
                "-1",
                added.to_string().as_str(),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            !String::from_utf8_lossy(&porcelain).contains("top.txt"),
            "control: diff.relative is live for git log: {:?}",
            String::from_utf8_lossy(&porcelain)
        );
        let plumbing = git_fed(&scratch, &sub, &PATHS_ARGS, &id_lines(&[&added]));
        assert!(
            tokens(&plumbing).iter().any(|token| token == "top.txt"),
            "PATHS_ARGS from sub/ lists the root-level path: {:?}",
            tokens(&plumbing)
        );
    }

    #[test]
    fn commit_paths_spawns_nothing_for_no_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-no-commit").expect("scratch");
        let repo = init(&scratch);
        let one = commit_file(&scratch, &repo, b"code", b"0\n", 0);
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let git = Git::for_repo(testing::counting_git(&scratch), &found);
        let log = scratch.root.join("git.log");

        let none = found
            .commit_paths(&git, &[])
            .unwrap_or_else(|err| panic!("commit_paths: {err}"));
        assert!(none.is_empty(), "no id, no commit: {none:?}");
        assert!(
            !log.exists(),
            "no id spawns no git: {:?}",
            std::fs::read_to_string(&log)
        );

        found
            .commit_paths(&git, &[one])
            .unwrap_or_else(|err| panic!("commit_paths: {err}"));
        assert!(
            testing::fake_git_log(&scratch)
                .iter()
                .any(|line| line.contains("diff-tree")),
            "control: one id spawns diff-tree through the counting git"
        );
    }

    #[test]
    fn parse_refuses_a_path_without_its_record() {
        let id = ObjectId::for_test(&"a".repeat(40));
        let stream = format!("{id}\0code\0");
        let problem = parse_commit_paths(stream.as_bytes(), std::slice::from_ref(&id))
            .expect_err("a bare path after a header");
        assert!(
            problem.contains("code"),
            "the problem names the token: {problem}"
        );
    }

    #[test]
    fn parse_refuses_output_that_stops_early() {
        let (first, second) = (
            ObjectId::for_test(&"a".repeat(40)),
            ObjectId::for_test(&"b".repeat(40)),
        );
        let stream = format!("{first}\0{}\0code\0", added_record());
        let problem = parse_commit_paths(stream.as_bytes(), &[first, second.clone()])
            .expect_err("output naming only the first id");
        assert!(
            problem.contains(&second.to_string()),
            "the problem names the missing id: {problem}"
        );
    }

    #[test]
    fn parse_refuses_output_without_its_final_nul() {
        let id = ObjectId::for_test(&"a".repeat(40));
        let stream = format!("{id}\0{}\0code", added_record());
        parse_commit_paths(stream.as_bytes(), std::slice::from_ref(&id))
            .expect_err("a stream without its final NUL");
        let whole = format!("{stream}\0");
        assert_eq!(
            parse_commit_paths(whole.as_bytes(), std::slice::from_ref(&id)),
            Ok(vec![entry(&id, &[(b"code", false)])]),
            "control: with its final NUL the stream parses"
        );
    }
    /// The exit of `git cat-file -e <id>` in `repo`.
    fn cat_file_exit(scratch: &Scratch, repo: &Path, id: &ObjectId) -> Option<i32> {
        let hex = id.to_string();
        testing::git(scratch, repo, ["cat-file", "-e", hex.as_str()])
            .unwrap_or_else(|err| panic!("{err}"))
            .status
            .code()
    }

    #[test]
    fn objects_present_matches_git_cat_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("presence-cat-file").expect("scratch");
        let repo = init(&scratch);
        let present = commit_file(&scratch, &repo, b"code", b"0\n", 0);
        let absent = ObjectId::for_test(&"a".repeat(40));
        assert_eq!(
            cat_file_exit(&scratch, &repo, &present),
            Some(0),
            "control: git has the commit"
        );
        assert_ne!(
            cat_file_exit(&scratch, &repo, &absent),
            Some(0),
            "control: git lacks {absent}"
        );
        let (found, git) = open(&scratch, &repo);
        let answers = found
            .objects_present(&git, &[present, absent])
            .unwrap_or_else(|err| panic!("objects_present: {err}"));
        assert_eq!(answers, [true, false]);
    }

    #[test]
    fn objects_present_spawns_nothing_for_no_id() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("presence-no-id").expect("scratch");
        let repo = init(&scratch);
        let one = commit_file(&scratch, &repo, b"code", b"0\n", 0);
        let found = Repo::discover(&repo)
            .unwrap_or_else(|err| panic!("discover {}: {err}", repo.display()));
        let git = Git::for_repo(testing::counting_git(&scratch), &found);
        let log = scratch.root.join("git.log");

        let none = found
            .objects_present(&git, &[])
            .unwrap_or_else(|err| panic!("objects_present: {err}"));
        assert!(none.is_empty(), "no id, no answer: {none:?}");
        assert!(
            !log.exists(),
            "no id spawns no git: {:?}",
            std::fs::read_to_string(&log)
        );

        found
            .objects_present(&git, &[one])
            .unwrap_or_else(|err| panic!("objects_present: {err}"));
        assert!(
            testing::fake_git_log(&scratch)
                .iter()
                .any(|line| line.contains("cat-file")),
            "control: one id spawns cat-file through the counting git"
        );
    }

    #[test]
    fn parse_presence_refuses_an_unexpected_answer() {
        let (first, second) = (
            ObjectId::for_test(&"a".repeat(40)),
            ObjectId::for_test(&"b".repeat(40)),
        );
        let other = format!("{second}\n");
        parse_presence(other.as_bytes(), std::slice::from_ref(&first))
            .expect_err("an answer naming another id");
        let one = format!("{first}\n");
        parse_presence(one.as_bytes(), &[first.clone(), second.clone()])
            .expect_err("one answer for two ids");
        let both = format!("{first}\n{second} missing\n");
        assert_eq!(
            parse_presence(both.as_bytes(), &[first, second]),
            Ok(vec![true, false]),
            "control: one answer per id, in order, parses"
        );
    }
    /// A history in `<root>/repo`: A adding `a.txt`, then B adding
    /// `notes/secret`, then C removing it and adding `c.txt`; their ids.
    fn secret_history(scratch: &Scratch) -> (PathBuf, [ObjectId; 3]) {
        let repo = init(scratch);
        let a = commit_file(scratch, &repo, b"a.txt", b"a\n", 0);
        let b = commit_file(scratch, &repo, b"notes/secret", b"s\n", 1);
        std::fs::remove_file(repo.join("notes/secret"))
            .unwrap_or_else(|err| panic!("remove notes/secret: {err}"));
        let c = commit_file(scratch, &repo, b"c.txt", b"c\n", 2);
        (repo, [a, b, c])
    }

    /// `git rev-list --count <tip>` in `dir`, as text.
    fn count(scratch: &Scratch, dir: &Path, tip: &ObjectId) -> String {
        let hex = tip.to_string();
        let stdout = git_ok(scratch, dir, ["rev-list", "--count", hex.as_str()])
            .unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8_lossy(&stdout).trim_end().to_owned()
    }

    /// The paths plain `git diff-tree --stdin -z -r --root --name-only`
    /// lists for `tip` in `dir`, after the commit id it echoes.
    fn plain_paths(scratch: &Scratch, dir: &Path, tip: &ObjectId) -> Vec<String> {
        let stdout = git_fed(
            scratch,
            dir,
            &["diff-tree", "--stdin", "-z", "-r", "--root", "--name-only"],
            &id_lines(&[tip]),
        );
        tokens(&stdout).into_iter().skip(1).collect()
    }

    /// What `commit_paths` lists for C of `secret_history` against its real
    /// parent B.
    fn c_against_b(c: &ObjectId) -> super::CommitPaths {
        entry(
            c,
            &[
                (b"c.txt", false),
                (b"notes", true),
                (b"notes/secret", false),
            ],
        )
    }

    /// A `git clone --depth 1` over `file://` of `repo` at
    /// `<root>/shallow`, canonical.
    fn depth_one_clone(scratch: &Scratch, repo: &Path) -> PathBuf {
        let url = format!("file://{}", repo.display());
        git_ok(
            scratch,
            &scratch.root,
            ["clone", "--quiet", "--depth", "1", url.as_str(), "shallow"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        scratch
            .root
            .join("shallow")
            .canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize shallow: {err}"))
    }

    #[test]
    fn is_shallow_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("shallow-answer").expect("scratch");
        let (repo, _) = secret_history(&scratch);
        let clone = depth_one_clone(&scratch, &repo);
        let (found, git) = open(&scratch, &clone);
        assert!(
            found
                .is_shallow(&git)
                .unwrap_or_else(|err| panic!("is_shallow: {err}")),
            "a depth-1 clone is shallow"
        );
        let (full, git) = open(&scratch, &repo);
        assert!(
            !full
                .is_shallow(&git)
                .unwrap_or_else(|err| panic!("is_shallow: {err}")),
            "control: the full repository is not"
        );
    }

    #[test]
    fn parse_shallow_refuses_an_unexpected_answer() {
        parse_shallow(b"yes\n").expect_err("an answer that is not true or false");
        parse_shallow(b"true").expect_err("true without its newline");
        assert_eq!(parse_shallow(b"true\n"), Ok(true));
        assert_eq!(parse_shallow(b"false\n"), Ok(false));
    }

    /// Three commits on `main` and one on `side` after a shared base, in
    /// `<root>/repo`; the base and the two tips, `main`'s first.
    fn diverged_history(scratch: &Scratch) -> (PathBuf, [ObjectId; 3]) {
        let repo = init(scratch);
        git_ok(scratch, &repo, ["checkout", "--quiet", "-B", "main"])
            .unwrap_or_else(|err| panic!("{err}"));
        let base = commit_file(scratch, &repo, b"base.txt", b"base\n", 0);
        for step in 1..=3 {
            let path = format!("main-{step}.txt");
            commit_file(scratch, &repo, path.as_bytes(), b"main\n", step);
        }
        let main = head(scratch, &repo);
        let hex = base.to_string();
        git_ok(
            scratch,
            &repo,
            ["checkout", "--quiet", "-b", "side", hex.as_str()],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let side = commit_file(scratch, &repo, b"side.txt", b"side\n", 4);
        (repo, [base, main, side])
    }

    /// `git <options> rev-list --count` in `dir`, in each direction: what
    /// `ours` has that `theirs` lacks, then the reverse.
    fn git_counts(
        scratch: &Scratch,
        dir: &Path,
        options: &[&str],
        ours: &ObjectId,
        theirs: &ObjectId,
    ) -> CommitCounts {
        let one_way = |from: &ObjectId, to: &ObjectId| -> i64 {
            let range = format!("{from}..{to}");
            let args = options.iter().copied();
            let args = args.chain(["rev-list", "--count", range.as_str()]);
            let stdout = git_ok(scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
            let text = String::from_utf8_lossy(&stdout);
            text.trim_end()
                .parse()
                .unwrap_or_else(|err| panic!("git counted {text:?}: {err}"))
        };
        CommitCounts {
            ahead: one_way(theirs, ours),
            behind: one_way(ours, theirs),
        }
    }

    /// `count_ahead_behind` in the repository at `dir`.
    fn wsx_counts(
        scratch: &Scratch,
        dir: &Path,
        ours: &ObjectId,
        theirs: &ObjectId,
    ) -> CommitCounts {
        let (repo, git) = open(scratch, dir);
        repo.count_ahead_behind(&git, ours, theirs)
            .unwrap_or_else(|err| panic!("count_ahead_behind {ours} {theirs}: {err}"))
    }

    #[test]
    fn ahead_behind_counts_match_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let counts = |ahead, behind| CommitCounts { ahead, behind };
        let scratch = Scratch::new("left-right").expect("scratch");
        let (repo, [base, main, side]) = diverged_history(&scratch);
        for (case, ours, theirs, expected) in [
            ("equal", &main, &main, counts(0, 0)),
            ("diverged", &main, &side, counts(3, 1)),
            ("diverged, swapped", &side, &main, counts(1, 3)),
            ("parent and child", &base, &side, counts(0, 1)),
            ("child and parent", &side, &base, counts(1, 0)),
        ] {
            let from_git = git_counts(&scratch, &repo, &[], ours, theirs);
            assert_eq!(from_git, expected, "control: git's own count, {case}");
            assert_eq!(
                wsx_counts(&scratch, &repo, ours, theirs),
                from_git,
                "{case}"
            );
        }

        // The clone has the tips alone, so git counts one commit a side.
        let url = format!("file://{}", repo.display());
        git_ok(
            &scratch,
            &scratch.root,
            [
                "clone",
                "--quiet",
                "--depth",
                "1",
                "--no-single-branch",
                url.as_str(),
                "shallow",
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let shallow = scratch.root.join("shallow");
        let from_git = git_counts(&scratch, &shallow, &[], &main, &side);
        assert_eq!(from_git, counts(1, 1), "control: the shallow file is live");
        assert_eq!(
            wsx_counts(&scratch, &shallow, &main, &side),
            from_git,
            "beside a shallow file"
        );

        // The graft makes the base the parent of main's tip, which hides
        // the two commits between them.
        let (found, _) = open(&scratch, &repo);
        write(
            &found.common_dir().join("info/grafts"),
            format!("{main} {base}\n").as_bytes(),
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let from_git = git_counts(&scratch, &repo, &[], &main, &side);
        assert_eq!(from_git, counts(1, 1), "control: the graft is live");
        assert_eq!(
            wsx_counts(&scratch, &repo, &main, &side),
            from_git,
            "beside a graft"
        );
    }

    /// A replace ref changes plain git's count and not wsx's (T-13-26).
    #[test]
    fn ahead_behind_counts_ignore_a_replace_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("left-right-replace").expect("scratch");
        let (repo, [base, main, side]) = diverged_history(&scratch);
        let (tip, parent) = (main.to_string(), base.to_string());
        git_ok(
            &scratch,
            &repo,
            ["replace", "--graft", tip.as_str(), parent.as_str()],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let real = git_counts(&scratch, &repo, &["--no-replace-objects"], &main, &side);
        assert_ne!(
            git_counts(&scratch, &repo, &[], &main, &side),
            real,
            "control: the replace ref is live"
        );
        assert_eq!(wsx_counts(&scratch, &repo, &main, &side), real);
    }

    /// A count git can print, both limits included.
    fn a_count() -> impl Strategy<Value = i64> {
        prop_oneof![Just(0), Just(i64::MAX), 0..=i64::MAX, 0..1000_i64]
    }

    /// Whether `bytes` is digits, a tab, digits and a newline, each number
    /// within `i64`: the form `parse_left_right` accepts, read one byte at a
    /// time rather than split as the parser does.
    fn is_left_right(bytes: &[u8]) -> bool {
        let (mut value, mut digits, mut field) = (0_i64, 0, 0);
        for byte in bytes {
            match byte {
                b'0'..=b'9' if field < 2 => {
                    let next = value
                        .checked_mul(10)
                        .and_then(|value| value.checked_add(i64::from(byte - b'0')));
                    let Some(next) = next else { return false };
                    value = next;
                    digits += 1;
                }
                b'\t' if field == 0 && digits > 0 => (value, digits, field) = (0, 0, 1),
                b'\n' if field == 1 && digits > 0 => field = 2,
                _ => return false,
            }
        }
        field == 2
    }

    /// The ids of a message are its full lowercase hex words, whatever
    /// surrounds them; a longer word that holds one, a shorter one and an
    /// uppercase one are none.
    #[test]
    fn ids_in_a_message_are_its_full_hex_words() {
        let id = || prop_oneof!["[0-9a-f]{40}", "[0-9a-f]{64}"];
        let other = prop_oneof![
            "[g-z]{1,8}",
            "[0-9a-f]{1,39}",
            "[0-9a-f]{41,63}",
            "[0-9a-f]{40}[g-z]",
            "[A-F]{40}",
        ];
        let word = prop_oneof![
            id().prop_map(|word| (word, true)),
            other.prop_map(|word| (word, false)),
        ];
        let words = proptest::collection::vec((word, "[ :,.'\n(é]{1,3}"), 0..6);
        proptest!(property_config(), |(words in words)| {
            let text: String = words
                .iter()
                .map(|((word, _), between)| format!("{word}{between}"))
                .collect();
            let expected: Vec<&str> = words
                .iter()
                .filter(|((_, id), _)| *id)
                .map(|((word, _), _)| word.as_str())
                .collect();
            let found: Vec<String> = ids_in(text.as_bytes()).iter().map(ToString::to_string).collect();
            prop_assert_eq!(found, expected, "{:?}", text);
        });
    }

    /// D-29: an error is a missing object of a partial clone only when the repository
    /// has a promisor remote and the message names an id it lacks.
    #[test]
    fn an_object_missing_in_a_partial_clone_is_told_by_its_id() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-partial").expect("scratch");
        let repo = init(&scratch);
        write(&repo.join("f"), b"text\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &repo, "one", T0).unwrap_or_else(|err| panic!("{err}"));
        let here = object_id(&scratch, &repo, "HEAD").unwrap_or_else(|err| panic!("{err}"));
        let gone = ObjectId::for_test(&"ab".repeat(20));
        let failed = |message: String| Error::GitFailed {
            argv: Vec::new(),
            status: Some(128),
            stderr: message.into_bytes(),
        };
        let lacks = |err: &Error| {
            let (found, git) = open(&scratch, &repo);
            found
                .lacks_object_in_partial_clone(&git, err)
                .unwrap_or_else(|err| panic!("lacks_object_in_partial_clone: {err}"))
        };
        let names_gone = failed(format!(
            "fatal: could not fetch {gone} from promisor remote\n"
        ));
        assert!(!lacks(&names_gone), "no promisor remote");
        for (key, value, partial) in [
            ("remote.origin.promisor", "false", false),
            ("remote.origin.promisor", "true", true),
            ("extensions.partialClone", "origin", true),
        ] {
            git_ok(
                &scratch,
                &repo,
                ["config", "--unset-all", "remote.origin.promisor"],
            )
            .ok();
            git_ok(&scratch, &repo, ["config", key, value]).unwrap_or_else(|err| panic!("{err}"));
            assert_eq!(lacks(&names_gone), partial, "{key} {value}");
        }
        for (err, missing) in [
            (failed(format!("fatal: bad {here}, then {gone}")), true),
            (failed(format!("fatal: unable to read {here}")), false),
            (failed("fatal: broken".to_owned()), false),
            (
                Error::Gix {
                    what: "read".to_owned(),
                    message: format!("An object with id {gone} could not be found"),
                },
                true,
            ),
            (
                Error::GitTimedOut {
                    argv: vec![gone.to_string().into()],
                    after: std::time::Duration::from_secs(1),
                },
                false,
            ),
        ] {
            assert_eq!(lacks(&err), missing, "{err}");
        }
    }

    #[test]
    fn left_right_counts_round_trip() {
        proptest!(property_config(), |(ahead in a_count(), behind in a_count())| {
            let line = format!("{ahead}\t{behind}\n");
            prop_assert_eq!(
                parse_left_right(line.as_bytes()),
                Ok(CommitCounts { ahead, behind })
            );
            let past = i128::from(i64::MAX) + 1 + i128::from(ahead);
            for bad in [
                format!("+{ahead}\t{behind}\n"),
                format!("-{ahead}\t{behind}\n"),
                format!("{ahead}\t+{behind}\n"),
                format!("{ahead}\t-{behind}\n"),
                format!("{ahead} {behind}\n"),
                format!(" {ahead}\t{behind}\n"),
                format!("{ahead}\t {behind}\n"),
                format!("{ahead}\t{behind} \n"),
                format!("{ahead}\t{behind}"),
                format!("{ahead}\t{behind}\r\n"),
                format!("{ahead}\t{behind}\n\n"),
                format!("{ahead}\t{behind}\t0\n"),
                format!("{ahead}\t\n"),
                format!("\t{behind}\n"),
                format!("{ahead}\n"),
                format!("{past}\t{behind}\n"),
                format!("{ahead}\t{past}\n"),
            ] {
                prop_assert!(parse_left_right(bad.as_bytes()).is_err(), "{:?} parsed", bad);
            }
        });
        // Bytes near the form, so both answers come up, then any bytes.
        let near = prop::collection::vec(prop::sample::select(b"059\t\n+- ".to_vec()), 0..7);
        let any = prop::collection::vec(any::<u8>(), 0..24);
        proptest!(property_config(), |(bytes in prop_oneof![near, any])| {
            prop_assert_eq!(parse_left_right(&bytes).is_ok(), is_left_right(&bytes));
        });
    }

    #[test]
    fn range_commits_ignores_a_graft_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-graft").expect("scratch");
        let (repo, [a, b, c]) = secret_history(&scratch);
        let (found, git) = open(&scratch, &repo);
        write(
            &found.common_dir().join("info/grafts"),
            format!("{c} {a}\n").as_bytes(),
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            count(&scratch, &repo, &c),
            "2",
            "control: the graft is live"
        );
        let ids = found
            .range_commits(&git, &c, &[])
            .unwrap_or_else(|err| panic!("range_commits: {err}"));
        assert_eq!(ids, [c, b, a]);
    }

    #[test]
    fn commit_paths_ignores_a_graft_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-graft").expect("scratch");
        let (repo, [a, _, c]) = secret_history(&scratch);
        let (found, git) = open(&scratch, &repo);
        write(
            &found.common_dir().join("info/grafts"),
            format!("{c} {a}\n").as_bytes(),
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            plain_paths(&scratch, &repo, &c),
            ["c.txt"],
            "control: under the graft git diffs C against A"
        );
        let paths = found
            .commit_paths(&git, std::slice::from_ref(&c))
            .unwrap_or_else(|err| panic!("commit_paths: {err}"));
        assert_eq!(paths, [c_against_b(&c)]);
    }

    #[test]
    fn range_commits_ignores_a_shallow_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-shallow-file").expect("scratch");
        let (repo, [a, b, c]) = secret_history(&scratch);
        let (found, git) = open(&scratch, &repo);
        write(
            &found.common_dir().join("shallow"),
            format!("{b}\n").as_bytes(),
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            count(&scratch, &repo, &c),
            "2",
            "control: the shallow marker is live"
        );
        let answer = git_ok(&scratch, &repo, ["rev-parse", "--is-shallow-repository"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            answer, b"true\n",
            "control: git reads the repository as shallow"
        );
        let ids = found
            .range_commits(&git, &c, &[])
            .unwrap_or_else(|err| panic!("range_commits: {err}"));
        assert_eq!(ids, [c, b, a]);
    }

    #[test]
    fn commit_paths_ignores_a_shallow_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("paths-shallow-file").expect("scratch");
        let (repo, [_, _, c]) = secret_history(&scratch);
        let (found, git) = open(&scratch, &repo);
        write(
            &found.common_dir().join("shallow"),
            format!("{c}\n").as_bytes(),
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            plain_paths(&scratch, &repo, &c),
            ["a.txt", "c.txt"],
            "control: with C marked shallow git diffs C as a root"
        );
        let paths = found
            .commit_paths(&git, std::slice::from_ref(&c))
            .unwrap_or_else(|err| panic!("commit_paths: {err}"));
        assert_eq!(paths, [c_against_b(&c)]);
    }

    #[test]
    fn range_commits_fails_below_a_shallow_boundary() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-below-shallow").expect("scratch");
        let (repo, [_, _, c]) = secret_history(&scratch);
        let clone = depth_one_clone(&scratch, &repo);
        assert_eq!(
            git_rev_list(&scratch, &clone, &[&c.to_string()]),
            std::slice::from_ref(&c),
            "control: the clone's git lists one commit"
        );
        let (found, git) = open(&scratch, &clone);
        match found.range_commits(&git, &c, &[]) {
            Err(Error::GitFailed { argv, .. }) => assert!(
                argv.iter().any(|arg| arg == "rev-list"),
                "the failure names rev-list: {argv:?}"
            ),
            other => panic!("expected Err(GitFailed) from rev-list, got {other:?}"),
        }
    }

    /// A main line `root`, `c1` (adds `f`), `c3`, a `--no-ff` merge of a side
    /// branch whose `s2` changes `f`, then `tip`; returns those ids.
    fn merged_history(scratch: &Scratch, repo: &Path) -> [ObjectId; 6] {
        let root = commit_file(scratch, repo, b"code", b"0\n", 0);
        let c1 = commit_file(scratch, repo, b"f", b"1\n", 1);
        git_ok(scratch, repo, ["checkout", "--quiet", "-b", "side"])
            .unwrap_or_else(|err| panic!("{err}"));
        let s2 = commit_file(scratch, repo, b"f", b"side\n", 2);
        git_ok(scratch, repo, ["checkout", "--quiet", "main"])
            .unwrap_or_else(|err| panic!("{err}"));
        commit_file(scratch, repo, b"code", b"3\n", 3);
        let env = testing::dated(&scratch.env, T0 + 4 * TICK);
        let merged = git_in_env(
            &env,
            repo,
            ["merge", "--quiet", "--no-ff", "--no-edit", "side"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            merged.status.code(),
            Some(0),
            "{}",
            testing::failed_run("git merge", &merged)
        );
        let merge = head(scratch, repo);
        let tip = commit_file(scratch, repo, b"code", b"5\n", 5);
        let c3 = object_id(scratch, repo, "HEAD~1^1").unwrap_or_else(|err| panic!("{err}"));
        [root, c1, s2, c3, merge, tip]
    }

    /// What `git rev-list --parents <args>` prints in `dir`, each line split
    /// into its commit and parents.
    fn git_rev_list_parents(
        scratch: &Scratch,
        dir: &Path,
        args: &[&str],
    ) -> Vec<(ObjectId, Vec<ObjectId>)> {
        let stdout = git_ok(scratch, dir, ["rev-list", "--parents"].iter().chain(args))
            .unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8(stdout)
            .expect("rev-list printed UTF-8")
            .lines()
            .map(|line| {
                let mut ids = line.split(' ').map(ObjectId::for_test);
                (ids.next().expect("a commit"), ids.collect())
            })
            .collect()
    }

    #[test]
    fn commits_with_parents_matches_git_rev_list() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-parents").expect("scratch");
        let repo = init(&scratch);
        let [root, _, s2, c3, merge, tip] = merged_history(&scratch, &repo);
        let (found, git) = open(&scratch, &repo);

        let all = found
            .commits_with_parents(&git, &tip, std::slice::from_ref(&root), false)
            .unwrap_or_else(|err| panic!("commits_with_parents: {err}"));
        let expected =
            git_rev_list_parents(&scratch, &repo, &[&tip.to_string(), &format!("^{root}")]);
        assert_eq!(expected.len(), 5, "git's range: {expected:?}");
        assert_eq!(all, expected);
        let merge_parents = all.iter().find(|(id, _)| *id == merge).map(|(_, p)| p);
        assert_eq!(merge_parents, Some(&vec![c3.clone(), s2.clone()]));

        let line = found
            .commits_with_parents(&git, &tip, &[], true)
            .unwrap_or_else(|err| panic!("commits_with_parents: {err}"));
        let expected_line =
            git_rev_list_parents(&scratch, &repo, &["--first-parent", &tip.to_string()]);
        assert_eq!(line, expected_line);
        assert!(
            line.iter().all(|(id, _)| *id != s2),
            "the side commit is off the first-parent line: {line:?}"
        );
        let merge_parents = line.iter().find(|(id, _)| *id == merge).map(|(_, p)| p);
        assert_eq!(
            merge_parents,
            Some(&vec![c3, s2]),
            "git lists every parent even on the first-parent walk"
        );
    }

    #[test]
    fn first_parent_changes_skips_merges() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-first-parent-changes").expect("scratch");
        let repo = init(&scratch);
        let [_, c1, _, _, merge, tip] = merged_history(&scratch, &repo);
        assert_eq!(
            git_rev_list(
                &scratch,
                &repo,
                &["--first-parent", &tip.to_string(), "--", "f"]
            ),
            [merge, c1.clone()],
            "control: without --no-merges git lists the merge that changes f"
        );
        let (found, git) = open(&scratch, &repo);
        let changes = |exclude: &[ObjectId], path: &[u8]| {
            found
                .first_parent_changes(&git, &tip, exclude, path)
                .unwrap_or_else(|err| panic!("first_parent_changes: {err}"))
        };
        assert_eq!(changes(&[], b"f"), std::slice::from_ref(&c1));
        assert_eq!(
            changes(std::slice::from_ref(&c1), b"f"),
            Vec::<ObjectId>::new()
        );
        assert_eq!(
            changes(&[], b"*"),
            Vec::<ObjectId>::new(),
            "the pathspec is literal: * matches no path"
        );
    }
}
