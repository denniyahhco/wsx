//! git's own view of where each branch is checked out, through one
//! `git worktree list --porcelain -z` child: never by reading
//! `.git/worktrees`, and never through `Repo::siblings`, which fails on any
//! unrelated stale worktree.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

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
    use std::path::{Path, PathBuf};

    use super::super::testing::{self, Scratch, git_ok};
    use super::super::{Git, Repo};
    use super::{WorktreeEntry, parse_worktree_list};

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
