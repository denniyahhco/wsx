//! A ref transaction held open between `prepare` and `commit`: one `git
//! update-ref --stdin` child, fed `start`, its updates and `prepare`, then
//! kept waiting while the caller works, so every ref it names stays locked
//! at the value given until the caller commits or aborts it. `wsx rm` holds
//! one across `git worktree remove`, so nothing it checked can move before
//! its deletes apply.

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Child, ChildStdin};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::merge::MERGE_DEADLINE;
use super::{Error, Git, ObjectId, Repo};

/// One line of a prepared transaction, each run with `option no-deref`, so
/// a symbolic ref is locked and changed itself, never its target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefUpdate {
    /// `name` must hold `old`; its lock is held, so no other writer can
    /// move it until the transaction ends.
    Verify { name: Vec<u8>, old: ObjectId },
    /// `name` must be absent throughout the prepared transaction.
    VerifyAbsent { name: Vec<u8> },
    /// `name` is deleted at commit, and must hold `old` until then.
    Delete { name: Vec<u8>, old: ObjectId },
    /// `name` is created at `new` at commit, and must not exist until then.
    Create { name: Vec<u8>, new: ObjectId },
    /// `name` is moved to `new` at commit, and must hold `old` until then.
    Update {
        name: Vec<u8>,
        new: ObjectId,
        old: ObjectId,
    },
}

impl RefUpdate {
    /// The update's lines on git's stdin: `option no-deref`, then the
    /// command, each LF-terminated.
    fn lines(&self) -> Vec<u8> {
        let (command, name, ids) = match self {
            RefUpdate::Verify { name, old } => ("verify", name, [Some(old), None]),
            RefUpdate::VerifyAbsent { name } => ("verify", name, [None, None]),
            RefUpdate::Delete { name, old } => ("delete", name, [Some(old), None]),
            RefUpdate::Create { name, new } => ("create", name, [Some(new), None]),
            RefUpdate::Update { name, new, old } => ("update", name, [Some(new), Some(old)]),
        };
        let mut lines = format!("option no-deref\n{command} ").into_bytes();
        lines.extend_from_slice(name);
        for id in ids.into_iter().flatten() {
            lines.extend_from_slice(format!(" {id}").as_bytes());
        }
        lines.push(b'\n');
        lines
    }
}

/// A prepared ref transaction: git holds the lock of every ref its updates
/// name, each at the value given, until `commit` applies them all or
/// `abort` (or `Drop`) releases them with nothing changed. git's
/// reference-transaction hook sees it prepared, then committed or aborted.
/// A wsx killed meanwhile closes the child's stdin, and git aborts a
/// started transaction whose input ends without a commit.
pub struct RefTransaction {
    /// The `git update-ref --stdin` child.
    child: Child,
    /// Its stdin; `None` once closed.
    stdin: Option<ChildStdin>,
    /// Its stdout, one line per message, from a reader thread; disconnected
    /// at EOF.
    replies: Receiver<std::io::Result<Vec<u8>>>,
    /// The thread reading its whole stderr; `None` once joined.
    stderr: Option<JoinHandle<Vec<u8>>>,
    /// The child's argv, without the program name.
    argv: Vec<OsString>,
    /// How long one reply may take.
    deadline: Duration,
    /// Set once committed, aborted or failed, so `Drop` does nothing more.
    finished: bool,
}

impl Repo {
    /// Prepares `updates` in one `git update-ref [--create-reflog -m
    /// <reason>] --stdin` child run in `cwd` and keeps it holding their locks:
    /// it writes `start`, each update and `prepare`, and requires git's
    /// `start: ok` and `prepare: ok` within `MERGE_DEADLINE`. `cwd` must be
    /// a directory that outlives the transaction. Any other reply, an exit or
    /// the deadline is `Error::GitFailed` with git's argv, status and stderr;
    /// the child is killed and waited for, and nothing is changed.
    pub fn prepare_ref_transaction(
        &self,
        git: &Git,
        cwd: &Path,
        reflog: Option<&[u8]>,
        updates: &[RefUpdate],
    ) -> Result<RefTransaction, Error> {
        let mut argv: Vec<OsString> = vec!["update-ref".into()];
        if let Some(reason) = reflog {
            argv.push("--create-reflog".into());
            argv.push("-m".into());
            argv.push(OsStr::from_bytes(reason).into());
        }
        argv.push("--stdin".into());
        let mut child = git.spawn_piped(cwd, &argv)?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take().map(|mut pipe| {
            thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = pipe.read_to_end(&mut bytes);
                bytes
            })
        });
        let (sender, replies) = mpsc::channel();
        if let Some(pipe) = stdout {
            thread::spawn(move || {
                let mut reader = BufReader::new(pipe);
                loop {
                    let mut line = Vec::new();
                    match reader.read_until(b'\n', &mut line) {
                        Ok(0) => break,
                        read => {
                            if sender.send(read.map(|_| line)).is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
        let mut transaction = RefTransaction {
            child,
            stdin,
            replies,
            stderr,
            argv,
            deadline: MERGE_DEADLINE,
            finished: false,
        };
        let mut input = b"start\n".to_vec();
        for update in updates {
            input.extend(update.lines());
        }
        input.extend_from_slice(b"prepare\n");
        transaction.send(&input)?;
        transaction.expect(b"start: ok")?;
        transaction.expect(b"prepare: ok")?;
        Ok(transaction)
    }
}

impl RefTransaction {
    /// Applies every update: writes `commit`, requires `commit: ok`, closes
    /// stdin and requires exit 0; anything else is `Error::GitFailed`.
    pub fn commit(mut self) -> Result<(), Error> {
        self.send(b"commit\n")?;
        self.expect(b"commit: ok")?;
        self.finished = true;
        drop(self.stdin.take());
        let status = self.child.wait().map_err(|source| self.io_failed(source))?;
        let stderr = self.join_stderr();
        if status.success() {
            Ok(())
        } else {
            Err(Error::GitFailed {
                argv: self.argv.clone(),
                status: status.code(),
                stderr,
            })
        }
    }

    /// Releases every lock with nothing changed: writes `abort`, closes
    /// stdin and waits for the child.
    #[cfg_attr(not(test), expect(dead_code, reason = "rm aborts by drop"))]
    pub fn abort(mut self) {
        self.abort_in_place();
    }

    /// `abort` through a borrow, for `Drop`; best effort, since the
    /// transaction is being given up either way.
    fn abort_in_place(&mut self) {
        self.finished = true;
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"abort\n");
        }
        let _ = self.child.wait();
        self.join_stderr();
    }

    /// Writes `bytes` to git's stdin; a failed write is git's failure.
    fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let written = match self.stdin.as_mut() {
            Some(stdin) => stdin.write_all(bytes).and_then(|()| stdin.flush()),
            None => Err(std::io::Error::other("stdin already closed")),
        };
        written.map_err(|_| self.failed(false))
    }

    /// Requires git's next stdout line to be `reply` within the deadline.
    fn expect(&mut self, reply: &[u8]) -> Result<(), Error> {
        match self.replies.recv_timeout(self.deadline) {
            Ok(Ok(line)) if line.strip_suffix(b"\n") == Some(reply) => Ok(()),
            Ok(_) | Err(RecvTimeoutError::Timeout) => Err(self.failed(true)),
            Err(RecvTimeoutError::Disconnected) => Err(self.failed(false)),
        }
    }

    /// Ends a failed transaction: closes stdin, kills the child when
    /// `kill` (it may still be running), waits for it, and returns
    /// `Error::GitFailed` with its argv, exit code and stderr.
    fn failed(&mut self, kill: bool) -> Error {
        self.finished = true;
        drop(self.stdin.take());
        if kill {
            let _ = self.child.kill();
        }
        let status = self.child.wait().ok().and_then(|status| status.code());
        Error::GitFailed {
            argv: self.argv.clone(),
            status,
            stderr: self.join_stderr(),
        }
    }

    /// `Error::Io` for a wait that failed, naming the argv.
    fn io_failed(&self, source: std::io::Error) -> Error {
        Error::Io {
            what: format!("wait for git {}", super::render_argv(&self.argv)),
            source,
        }
    }

    /// The child's whole stderr, once it has exited; empty after the first
    /// call.
    fn join_stderr(&mut self) -> Vec<u8> {
        self.stderr
            .take()
            .and_then(|reader| reader.join().ok())
            .unwrap_or_default()
    }
}

impl Drop for RefTransaction {
    /// Aborts a transaction neither committed nor aborted.
    fn drop(&mut self) {
        if !self.finished {
            self.abort_in_place();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};
    use super::super::{Error, Git, ObjectId, Repo};
    use super::RefUpdate;

    /// Fails the test with `err`.
    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }

    /// A repository on `main` with two commits, and `refs/heads/x` at the
    /// first: its directory, the first commit and the second.
    fn repo_with_x(scratch: &Scratch) -> (PathBuf, ObjectId, ObjectId) {
        ok(git_ok(
            scratch,
            &scratch.root,
            ["init", "-q", "-b", "main", "repo"],
        ));
        let dir = scratch
            .root
            .join("repo")
            .canonicalize()
            .expect("canonicalize");
        ok(write(&dir.join("f"), b"1\n"));
        ok(commit_all(scratch, &dir, "first", T0));
        let first = ok(object_id(scratch, &dir, "HEAD"));
        ok(write(&dir.join("f"), b"2\n"));
        ok(commit_all(scratch, &dir, "second", T0 + TICK));
        let second = ok(object_id(scratch, &dir, "HEAD"));
        ok(git_ok(
            scratch,
            &dir,
            ["update-ref", "refs/heads/x", &first.to_string()],
        ));
        (dir, first, second)
    }

    /// The repository at `dir` and a helper in the scratch environment.
    fn open(scratch: &Scratch, dir: &Path) -> (Repo, Git) {
        let repo =
            Repo::discover(dir).unwrap_or_else(|err| panic!("discover {}: {err}", dir.display()));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (repo, git)
    }

    /// The commit `name` holds in `dir`, or `None` when it does not exist.
    fn value(scratch: &Scratch, dir: &Path, name: &str) -> Option<ObjectId> {
        let output = ok(testing::git(
            scratch,
            dir,
            ["rev-parse", "--verify", "--quiet", name],
        ));
        output
            .status
            .success()
            .then(|| ObjectId::for_test(String::from_utf8_lossy(&output.stdout).trim_end()))
    }

    /// Whether another writer's `git update-ref <name> <new>` succeeds.
    fn concurrent_update(scratch: &Scratch, dir: &Path, name: &str, new: &ObjectId) -> bool {
        ok(testing::git(
            scratch,
            dir,
            ["update-ref", name, &new.to_string()],
        ))
        .status
        .success()
    }

    #[test]
    fn a_prepared_transaction_blocks_a_concurrent_update_of_a_verified_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-blocks").expect("scratch");
        let (dir, first, second) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let verify = RefUpdate::Verify {
            name: b"refs/heads/main".to_vec(),
            old: second.clone(),
        };
        let transaction = repo
            .prepare_ref_transaction(&git, &dir, None, &[verify])
            .expect("prepare");
        assert!(
            !concurrent_update(&scratch, &dir, "refs/heads/main", &first),
            "another writer moved a verified ref"
        );
        transaction.abort();
        assert_eq!(value(&scratch, &dir, "refs/heads/main"), Some(second));
        assert!(
            concurrent_update(&scratch, &dir, "refs/heads/main", &first),
            "control: the update succeeds once the transaction is aborted"
        );
    }

    #[test]
    fn a_prepared_absence_check_blocks_creation_until_stale_delete_commits() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-blocks-creation").expect("scratch");
        let (dir, first, second) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let absent = "refs/heads/absent";
        let updates = [
            RefUpdate::VerifyAbsent {
                name: absent.as_bytes().to_vec(),
            },
            RefUpdate::Delete {
                name: b"refs/heads/x".to_vec(),
                old: first.clone(),
            },
        ];
        let transaction = repo
            .prepare_ref_transaction(&git, &dir, None, &updates)
            .expect("prepare");
        assert!(
            !concurrent_update(&scratch, &dir, absent, &second),
            "another writer created the verified-absent ref"
        );
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), Some(first));
        transaction.commit().expect("commit");
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), None);
        assert!(
            concurrent_update(&scratch, &dir, absent, &second),
            "control: creation succeeds after the stale delete commits"
        );
        assert_eq!(value(&scratch, &dir, absent), Some(second));
    }

    #[test]
    fn aborting_a_prepared_transaction_changes_no_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-abort").expect("scratch");
        let (dir, first, second) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let updates = [
            RefUpdate::Delete {
                name: b"refs/heads/x".to_vec(),
                old: first.clone(),
            },
            RefUpdate::Create {
                name: b"refs/heads/y".to_vec(),
                new: second,
            },
        ];
        repo.prepare_ref_transaction(&git, &dir, None, &updates)
            .expect("prepare")
            .abort();
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), Some(first));
        assert_eq!(value(&scratch, &dir, "refs/heads/y"), None);
    }

    #[test]
    fn committing_a_prepared_transaction_applies_every_update() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-commit").expect("scratch");
        let (dir, first, second) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let updates = [
            RefUpdate::Verify {
                name: b"refs/heads/main".to_vec(),
                old: second.clone(),
            },
            RefUpdate::Delete {
                name: b"refs/heads/x".to_vec(),
                old: first,
            },
            RefUpdate::Create {
                name: b"refs/heads/y".to_vec(),
                new: second.clone(),
            },
        ];
        repo.prepare_ref_transaction(&git, &dir, Some(b"wsx: test"), &updates)
            .expect("prepare")
            .commit()
            .expect("commit");
        assert_eq!(
            value(&scratch, &dir, "refs/heads/main"),
            Some(second.clone())
        );
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), None);
        assert_eq!(value(&scratch, &dir, "refs/heads/y"), Some(second));
    }

    #[test]
    fn an_update_line_names_the_new_and_old_values() {
        let new = ObjectId::for_test(&"1".repeat(40));
        let old = ObjectId::for_test(&"2".repeat(40));
        let update = RefUpdate::Update {
            name: b"refs/heads/x".to_vec(),
            new: new.clone(),
            old: old.clone(),
        };
        assert_eq!(
            update.lines(),
            format!("option no-deref\nupdate refs/heads/x {new} {old}\n").into_bytes()
        );
    }

    #[test]
    fn an_update_fails_prepare_when_the_ref_moved() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-update-moved").expect("scratch");
        let (dir, first, second) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        // refs/heads/x holds `first`; an update expecting `second` is stale.
        let stale = RefUpdate::Update {
            name: b"refs/heads/x".to_vec(),
            new: first.clone(),
            old: second.clone(),
        };
        match repo.prepare_ref_transaction(&git, &dir, None, &[stale]) {
            Err(Error::GitFailed { status, .. }) => assert_eq!(status, Some(128), "status"),
            Err(other) => panic!("prepare gave {other:?}"),
            Ok(_) => panic!("prepare of a stale update succeeded"),
        }
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), Some(first.clone()));
        // Control: the same update with the value the ref holds applies.
        let current = RefUpdate::Update {
            name: b"refs/heads/x".to_vec(),
            new: second.clone(),
            old: first,
        };
        repo.prepare_ref_transaction(&git, &dir, None, &[current])
            .expect("prepare")
            .commit()
            .expect("commit");
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), Some(second));
    }

    #[test]
    fn a_create_inside_an_existing_ref_name_fails_prepare() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-inside").expect("scratch");
        let (dir, first, _) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let create = RefUpdate::Create {
            name: b"refs/heads/x/inside".to_vec(),
            new: first,
        };
        match repo.prepare_ref_transaction(&git, &dir, None, &[create]) {
            Err(Error::GitFailed { status, .. }) => assert_eq!(status, Some(128), "status"),
            Err(other) => panic!("prepare gave {other:?}"),
            Ok(_) => panic!("prepare of a name inside refs/heads/x succeeded"),
        }
        assert_eq!(value(&scratch, &dir, "refs/heads/x/inside"), None);
    }

    #[test]
    fn closing_the_input_of_a_prepared_transaction_releases_its_locks() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-closed").expect("scratch");
        let (dir, first, second) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let delete = RefUpdate::Delete {
            name: b"refs/heads/x".to_vec(),
            old: first.clone(),
        };
        let mut transaction = repo
            .prepare_ref_transaction(&git, &dir, None, &[delete])
            .expect("prepare");
        // What a killed wsx leaves: git's input closed with no commit or abort.
        transaction.finished = true;
        drop(transaction.stdin.take());
        transaction.child.wait().expect("wait for git");
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), Some(first));
        assert!(
            concurrent_update(&scratch, &dir, "refs/heads/x", &second),
            "the lock of refs/heads/x outlived git's input"
        );
    }
}
