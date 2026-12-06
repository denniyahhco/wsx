//! git's own view of where each branch is checked out, through one
//! `git worktree list --porcelain -z` child: never by reading
//! `.git/worktrees`, and never through `Repo::siblings`, which fails on any
//! unrelated stale worktree.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::repo::Repo;
use super::{Error, Git, ObjectId};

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
}

/// The argv of the listing child.
const WORKTREE_LIST_ARGS: [&str; 4] = ["worktree", "list", "--porcelain", "-z"];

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
}

/// The argv of the status child: porcelain v2 records, NUL-terminated, no
/// untracked files, no rename pairing and no stash header. A submodule
/// counts when its checkout moved, never for untracked content inside it;
/// `--ignore-submodules=untracked` is passed explicitly so a
/// `submodule.<name>.ignore=all` setting cannot hide a moved submodule.
const STATUS_ARGS: [&str; 8] = [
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
}

/// The records of `git worktree list --porcelain -z`: each field ends in a
/// NUL and an empty field ends a record, so non-empty output ends in that
/// terminator. A record's first field is `worktree <path>`; later fields are
/// `HEAD <hex>` (checked, not kept), `branch <full ref>`, `detached`, `bare`,
/// `prunable` with or without a reason and `locked` with or without one; any
/// other field is ignored. A field before `worktree`, a second `worktree`, a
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
            entries.push(record.entry);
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
                },
                detached: false,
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
    } else if field == b"prunable" || field.starts_with(b"prunable ") {
        record.entry.prunable = true;
    }
    Ok(())
}

/// `bytes` for a message: lossily as text, quoted and escaped.
fn shown(bytes: &[u8]) -> String {
    format!("{:?}", String::from_utf8_lossy(bytes))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use super::super::testing::{self, Scratch, T0, TICK, commit_all, git_ok, write};
    use super::super::{Git, Repo};
    use super::{WorktreeEntry, parse_status_paths, parse_worktree_list};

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
            "worktree /m\0HEAD {id}\0branch refs/heads/main\0\0worktree /d\0HEAD {id}\0detached\0prunable gitdir file points to non-existent location\0\0"
        );
        assert_eq!(
            parse_worktree_list(good.as_bytes()),
            Ok(vec![
                WorktreeEntry {
                    path: PathBuf::from("/m"),
                    branch: Some(b"refs/heads/main".to_vec()),
                    prunable: false,
                },
                WorktreeEntry {
                    path: PathBuf::from("/d"),
                    branch: None,
                    prunable: true,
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
}
