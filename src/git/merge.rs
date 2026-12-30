//! Sync's git children: the fetch of the integration branch, the ancestry
//! read, the ref update and the merge. Each takes ids already validated and
//! names the model validated. Ancestry is read by the git binary, never by
//! gix's merge_base (D-14). A child aimed at the workspace worktree is given
//! that worktree's root, so the spawner drops git's local variables unless
//! it is wsx's own worktree; the repository-wide children run in this
//! repository's worktree (its git dir when bare).

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::process::Output;
use std::time::Duration;

use super::range::{GRAFT_FILE_VAR, SHALLOW_FILE_VAR};
use super::repo::Repo;
use super::spawn::CHILD_DEADLINE;
use super::{Error, Git, NO_REPLACE_OBJECTS, ObjectId};

/// Git's automatic merge tree and the paths it could not merge cleanly.
pub(crate) struct AutomaticMerge {
    pub(crate) tree: ObjectId,
    pub(crate) conflicted_paths: Vec<Vec<u8>>,
}

/// D-05's proof that a trial pick found its change already on the base: no
/// conflicted path and no path differing between the base and the trial
/// tree, ignoring every path `is_personal` accepts. Conflicts alone never
/// prove it: a change landed and then reverted upstream replays cleanly.
pub(crate) fn trial_lands(
    conflicted: &[Vec<u8>],
    differing: &[Vec<u8>],
    is_personal: impl Fn(&[u8]) -> bool,
) -> bool {
    conflicted
        .iter()
        .chain(differing)
        .all(|path| is_personal(path))
}

impl Repo {
    /// Fetches `branch` from `remote` into `tracking` and returns the
    /// integration tip this run's fetch wrote there: sync merges that id,
    /// never a later read of the ref, which an orphaned fetch of a killed
    /// sync can still move. One `git fetch --porcelain --verbose --no-tags
    /// --refmap= --end-of-options <remote> +refs/heads/<branch>:<tracking>`
    /// child (`FETCH_ARGS`) with `GIT_TERMINAL_PROMPT=0` and nothing else
    /// set, so a GUI askpass or the ssh tty prompt the user configured still
    /// works (D-19), waited on for `FETCH_DEADLINE`.
    ///
    /// `--no-tags`: only the integration branch is fetched (D-04), and git
    /// otherwise auto-follows tags on the fetched history. `--refmap=`: git
    /// otherwise also applies the remote's configured fetch refspecs, which
    /// can force-move a local branch past the rewrite guard. `+` moves only
    /// the tracking ref; the no-force rule is the local branch's (D-11).
    /// `--porcelain --verbose`: the new id comes from this fetch's own line
    /// for `tracking`, printed even when nothing changed.
    ///
    /// A non-zero exit is `Error::GitFailed`; output `parse_fetch_porcelain`
    /// refuses is `Error::GitBadOutput`, both with the argv.
    pub fn fetch_branch(
        &self,
        git: &Git,
        remote: &[u8],
        branch: &[u8],
        tracking: &[u8],
    ) -> Result<ObjectId, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let mut refspec = b"+refs/heads/".to_vec();
        refspec.extend_from_slice(branch);
        refspec.push(b':');
        refspec.extend_from_slice(tracking);
        let mut argv: Vec<OsString> = FETCH_ARGS.iter().map(OsString::from).collect();
        argv.push(OsStr::from_bytes(remote).into());
        argv.push(OsStr::from_bytes(&refspec).into());
        let prompt_off = [(TERMINAL_PROMPT_VAR, OsStr::new("0"))];
        let output = git.run_output_within(cwd, &argv, &[], &prompt_off, FETCH_DEADLINE)?;
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        parse_fetch_porcelain(&output.stdout, tracking)
            .map_err(|problem| Error::GitBadOutput { argv, problem })
    }

    /// Whether `ancestor` is an ancestor of `descendant` (or the same
    /// commit), from one `git merge-base --is-ancestor` child: exit 0 is
    /// true, 1 false, anything else `Error::GitFailed`, so an id naming no
    /// commit (128) is an error, never "no". The child is a `history_read`:
    /// no replace refs, no grafts and no shallow file, as the range children
    /// read, so a graft or replace ref written after the up-front refusals
    /// cannot change the answer, and a real shallow boundary fails closed.
    pub fn is_ancestor(
        &self,
        git: &Git,
        ancestor: &ObjectId,
        descendant: &ObjectId,
    ) -> Result<bool, Error> {
        let (argv, output) = self.history_read(
            git,
            vec![
                "merge-base".into(),
                "--is-ancestor".into(),
                ancestor.to_string().into(),
                descendant.to_string().into(),
            ],
        )?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// The best common ancestor of the commits `a` and `b`, from one `git
    /// merge-base <a> <b>` child read as `is_ancestor` reads: exit 0 is the
    /// id on its one line, exit 1 with no output `None` (no common
    /// ancestor), anything else `Error::GitFailed` and an unreadable id
    /// `Error::GitBadOutput`. Named apart from the gix `merge_base`, which
    /// no command calls (07 D-14).
    pub fn git_merge_base(
        &self,
        git: &Git,
        a: &ObjectId,
        b: &ObjectId,
    ) -> Result<Option<ObjectId>, Error> {
        let (argv, output) = self.history_read(
            git,
            vec![
                "merge-base".into(),
                a.to_string().into(),
                b.to_string().into(),
            ],
        )?;
        match output.status.code() {
            Some(1) if output.stdout.is_empty() => Ok(None),
            Some(0) => output
                .stdout
                .strip_suffix(b"\n")
                .and_then(ObjectId::from_hex)
                .map(Some)
                .ok_or_else(|| Error::GitBadOutput {
                    problem: format!("{} is not one id on one line", shown(&output.stdout)),
                    argv,
                }),
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// Every best common ancestor of the commits `a` and `b`, from one `git
    /// merge-base --all <a> <b>` child read as `is_ancestor` reads: exit 0
    /// is one id per line, exit 1 with no output none (no common ancestor),
    /// anything else `Error::GitFailed` and an unreadable line
    /// `Error::GitBadOutput`. A criss-cross history has more than one.
    pub fn merge_bases(
        &self,
        git: &Git,
        a: &ObjectId,
        b: &ObjectId,
    ) -> Result<Vec<ObjectId>, Error> {
        let (argv, output) = self.history_read(
            git,
            vec![
                "merge-base".into(),
                "--all".into(),
                a.to_string().into(),
                b.to_string().into(),
            ],
        )?;
        match output.status.code() {
            Some(1) if output.stdout.is_empty() => Ok(Vec::new()),
            Some(0) => ids_on_lines(&output.stdout).ok_or_else(|| Error::GitBadOutput {
                problem: format!("{} is not one id per line", shown(&output.stdout)),
                argv,
            }),
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// The first commit `git rev-list -n 1 <commits> --not <excluded>`
    /// lists: one reachable from `commits` but not from `excluded`, or
    /// `None` when every one is, read as `is_ancestor` reads. A non-zero
    /// exit is `Error::GitFailed`, an unreadable id `Error::GitBadOutput`.
    pub fn first_commit_not_in(
        &self,
        git: &Git,
        commits: &[ObjectId],
        excluded: &ObjectId,
    ) -> Result<Option<ObjectId>, Error> {
        let mut args: Vec<OsString> = vec!["rev-list".into(), "-n".into(), "1".into()];
        args.extend(commits.iter().map(|id| OsString::from(id.to_string())));
        args.extend(["--not".into(), excluded.to_string().into()]);
        let (argv, output) = self.history_read(git, args)?;
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        match ids_on_lines(&output.stdout).as_deref() {
            Some([]) => Ok(None),
            Some([id]) => Ok(Some(id.clone())),
            _ => Err(Error::GitBadOutput {
                problem: format!("{} is not at most one id", shown(&output.stdout)),
                argv,
            }),
        }
    }

    /// Sets `name` to `new` only while it holds `old` (`None`: only while it
    /// does not exist), from one `git update-ref --no-deref -m <reason>`
    /// child. `--no-deref` because a symbolic ref would otherwise move the
    /// ref it points at; the model refuses a symbolic record before this
    /// runs, so this is the second line of defence.
    pub fn update_ref(
        &self,
        git: &Git,
        name: &[u8],
        new: &ObjectId,
        old: Option<&ObjectId>,
        reason: &str,
    ) -> Result<(), Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        git.run(cwd, update_ref_argv(name, new, old, reason, false))
            .map(|_| ())
    }

    /// `update_ref` that also creates `name`'s reflog, so the reason of each
    /// write can be read back (`newest_log_subject`); sync writes its record
    /// with it.
    pub fn update_ref_logged(
        &self,
        git: &Git,
        name: &[u8],
        new: &ObjectId,
        old: Option<&ObjectId>,
        reason: &str,
    ) -> Result<(), Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        git.run(cwd, update_ref_argv(name, new, old, reason, true))
            .map(|_| ())
    }

    /// Deletes `name` only while it holds `old`, from one `git update-ref
    /// --no-deref -d <name> <old>` child: a ref another writer moved since
    /// `old` was read is left alone and the child's refusal is
    /// `Error::GitFailed`. Plumbing, not `git branch -d`, whose own merged
    /// check reads the branch's upstream or HEAD, not the workspace branch;
    /// `--no-deref` as for `update_ref`.
    pub fn delete_ref(&self, git: &Git, name: &[u8], old: &ObjectId) -> Result<(), Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        self.delete_ref_in(git, cwd, name, old)
    }

    /// `delete_ref` with its child run in `cwd`, which must be a directory
    /// that outlives the call: `wsx rm` passes the main worktree, since the
    /// worktree the repository was discovered from may be the one it just
    /// removed.
    pub fn delete_ref_in(
        &self,
        git: &Git,
        cwd: &Path,
        name: &[u8],
        old: &ObjectId,
    ) -> Result<(), Error> {
        let mut argv = update_ref_head();
        argv.extend([
            "-d".into(),
            OsStr::from_bytes(name).into(),
            old.to_string().into(),
        ]);
        git.run(cwd, argv).map(|_| ())
    }

    /// Appends one entry to `name`'s reflog, from `value` to `value` with
    /// subject `reason`, without moving `name`: one `git reflog write <name>
    /// <value> <value> <reason>` child (git 2.52 and later, below
    /// `MIN_GIT_VERSION`). Used where `update_ref_logged` would write the
    /// value `name` already holds, which appends no entry. A non-zero exit
    /// is `Error::GitFailed`.
    pub fn reflog_write(
        &self,
        git: &Git,
        name: &[u8],
        value: &ObjectId,
        reason: &str,
    ) -> Result<(), Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let value: OsString = value.to_string().into();
        let argv: Vec<OsString> = vec![
            "reflog".into(),
            "write".into(),
            OsStr::from_bytes(name).into(),
            value.clone(),
            value,
            reason.into(),
        ];
        git.run(cwd, argv).map(|_| ())
    }

    /// The subject of `name`'s newest reflog entry, from one `git log -g -n 1
    /// --encoding=none --format=%gs --end-of-options <name>` child in this
    /// repository's worktree, so `i18n.logOutputEncoding` cannot re-encode
    /// the bytes written: `None` when the child exits 0 and prints nothing, which a
    /// ref with no reflog and one whose log was emptied (`git reflog expire`)
    /// both do; else the subject without its trailing newline. A write
    /// without `-m` (a plain `git update-ref`) appends an entry with an
    /// empty subject once the log exists, even under
    /// `core.logAllRefUpdates=false`; a write of the value already held
    /// appends none. Any other exit is `Error::GitFailed`.
    pub fn newest_log_subject(&self, git: &Git, name: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let argv: Vec<OsString> = vec![
            "log".into(),
            "-g".into(),
            "-n".into(),
            "1".into(),
            "--no-color".into(),
            "--no-show-signature".into(),
            "--encoding=none".into(),
            "--format=%gs".into(),
            "--end-of-options".into(),
            OsStr::from_bytes(name).into(),
        ];
        let output = git.run_output_within(cwd, &argv, &[], &[], CHILD_DEADLINE)?;
        match output.status.code() {
            Some(0) if output.stdout.is_empty() => Ok(None),
            Some(0) => {
                let mut subject = output.stdout;
                if subject.last() == Some(&b'\n') {
                    subject.pop();
                }
                Ok(Some(subject))
            }
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// The parents of `commit`, in order, from one `git rev-list --parents
    /// -n 1 <commit>` child in this repository's worktree (its git dir when
    /// bare): one LF-terminated line of space-separated hex ids whose first
    /// is `commit`; anything else is `Error::GitBadOutput`, and a non-zero
    /// exit `Error::GitFailed`. Ancestry is read by the git binary (D-14),
    /// as `is_ancestor` reads it: no replace refs, grafts or shallow file.
    pub fn commit_parents(&self, git: &Git, commit: &ObjectId) -> Result<Vec<ObjectId>, Error> {
        let (argv, output) = self.history_read(
            git,
            vec![
                "rev-list".into(),
                "--parents".into(),
                "-n".into(),
                "1".into(),
                commit.to_string().into(),
            ],
        )?;
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        let stdout = output.stdout;
        let bad = |problem: String| Error::GitBadOutput {
            argv: argv.clone(),
            problem,
        };
        let line = stdout
            .strip_suffix(b"\n")
            .filter(|line| !line.contains(&b'\n'))
            .ok_or_else(|| bad("the output is not one line ending in a newline".to_owned()))?;
        let mut ids = line.split(|byte| *byte == b' ').map(|hex| {
            ObjectId::from_hex(hex).ok_or_else(|| {
                bad(format!(
                    "{:?} is not a full hex id",
                    String::from_utf8_lossy(hex)
                ))
            })
        });
        match ids.next().transpose()? {
            Some(first) if &first == commit => ids.collect(),
            _ => Err(bad(format!("the line does not start with {commit}"))),
        }
    }

    /// The second parent of the newest sync merge on `workspace_ref` past
    /// `record` (and past `bound`, when given): the first commit, newest
    /// first, of one `git rev-list --first-parent --merges
    /// --no-commit-header --encoding=none --format=%P%x09%s --fixed-strings
    /// --grep=<message> --end-of-options <workspace_ref> ^<record>
    /// [^<bound>]` child whose subject is exactly `message` and that has two
    /// parents (`parse_sync_merges`); `None` when there is none. `--grep`
    /// only pre-filters: it matches anywhere in a message. The child reads
    /// with no grafts and no shallow file, as `is_ancestor` does.
    /// A non-zero exit is `Error::GitFailed`; output `parse_sync_merges`
    /// refuses is `Error::GitBadOutput`, both with the argv.
    pub fn newest_sync_merge(
        &self,
        git: &Git,
        workspace_ref: &[u8],
        record: &ObjectId,
        bound: Option<&ObjectId>,
        message: &[u8],
    ) -> Result<Option<ObjectId>, Error> {
        let mut grep = b"--grep=".to_vec();
        grep.extend_from_slice(message);
        let mut args: Vec<OsString> = vec![
            "rev-list".into(),
            "--first-parent".into(),
            "--merges".into(),
            "--no-commit-header".into(),
            "--encoding=none".into(),
            "--format=%P%x09%s".into(),
            "--fixed-strings".into(),
            OsStr::from_bytes(&grep).into(),
            "--end-of-options".into(),
            OsStr::from_bytes(workspace_ref).into(),
            format!("^{record}").into(),
        ];
        args.extend(bound.map(|bound| format!("^{bound}").into()));
        let (argv, output) = self.history_read(git, args)?;
        match output.status.code() {
            Some(0) => parse_sync_merges(&output.stdout, message)
                .map_err(|problem| Error::GitBadOutput { argv, problem }),
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// Runs one git child that reads history: the argv is
    /// `NO_REPLACE_OBJECTS` followed by `args`, the graft and shallow files
    /// are pointed at `no_history_files`, and the deadline is
    /// `CHILD_DEADLINE`; returns the argv, for errors, and the output. Every
    /// ancestry read after the up-front graft, shallow and replace-ref
    /// refusals goes through here, so a graft, shallow file or replace ref
    /// written mid-run cannot change an answer.
    pub(super) fn history_read(
        &self,
        git: &Git,
        args: Vec<OsString>,
    ) -> Result<(Vec<OsString>, Output), Error> {
        self.history_read_with(git, args, CHILD_DEADLINE, &[])
    }

    fn history_read_with(
        &self,
        git: &Git,
        args: Vec<OsString>,
        deadline: Duration,
        extra_vars: &[(&str, &OsStr)],
    ) -> Result<(Vec<OsString>, Output), Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let mut argv: Vec<OsString> = vec![NO_REPLACE_OBJECTS.into()];
        argv.extend(args);
        let (grafts, shallow) = self.no_history_files();
        let mut vars = vec![
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        vars.extend_from_slice(extra_vars);
        let output = git.run_output_within(cwd, &argv, &[], &vars, deadline)?;
        Ok((argv, output))
    }

    /// Read Git's automatic merge through the history fence, without a ref
    /// update or checkout. Exit 1 yields a tree and its conflicted paths.
    pub(crate) fn merge_tree(
        &self,
        git: &Git,
        first: &ObjectId,
        second: &ObjectId,
    ) -> Result<AutomaticMerge, Error> {
        let args = vec![
            "merge-tree".into(),
            "--write-tree".into(),
            "--no-messages".into(),
            "-z".into(),
            "--name-only".into(),
            first.to_string().into(),
            second.to_string().into(),
        ];
        self.automatic_merge(git, args)
    }

    /// Trial-replay `commit` onto `base` without a ref update or checkout
    /// (D-05): Git's automatic merge of `base` and `commit` with `parent` as
    /// the merge base, read through the history fence. `-X no-renames`
    /// keeps an upstream rename from carrying the change to a path it never
    /// touched, whatever `merge.renames` says. Exit 1 yields a tree and its
    /// conflicted paths.
    pub(crate) fn trial_pick(
        &self,
        git: &Git,
        base: &ObjectId,
        commit: &ObjectId,
        parent: &ObjectId,
    ) -> Result<AutomaticMerge, Error> {
        let args = vec![
            "merge-tree".into(),
            "--write-tree".into(),
            "--no-messages".into(),
            "-z".into(),
            "--name-only".into(),
            "-X".into(),
            "no-renames".into(),
            format!("--merge-base={parent}").into(),
            base.to_string().into(),
            commit.to_string().into(),
        ];
        self.automatic_merge(git, args)
    }

    /// Run one `git merge-tree --write-tree -z --name-only` child and read
    /// its result tree and conflicted paths: exit 0 is a clean merge, 1 a
    /// merge with conflicts, anything else a git failure.
    fn automatic_merge(&self, git: &Git, args: Vec<OsString>) -> Result<AutomaticMerge, Error> {
        let (argv, output) =
            self.history_read_with(git, args, MERGE_DEADLINE, &[(LOCALE_VAR, OsStr::new("C"))])?;
        let conflicted = match output.status.code() {
            Some(0) => false,
            Some(1) => true,
            status => {
                return Err(Error::GitFailed {
                    argv,
                    status,
                    stderr: output.stderr,
                });
            }
        };
        let parsed = nul_fields(&output.stdout).and_then(|mut fields| {
            let tree = ObjectId::from_hex(fields.next()?)?;
            let conflicted_paths: Vec<_> = fields.map(<[u8]>::to_vec).collect();
            (conflicted || conflicted_paths.is_empty()).then_some(AutomaticMerge {
                tree,
                conflicted_paths,
            })
        });
        parsed.ok_or_else(|| Error::GitBadOutput {
            argv,
            problem: format!("invalid merge tree and paths: {}", shown(&output.stdout)),
        })
    }

    /// The raw names that differ between two tree-ish ids, in Git's order.
    pub(crate) fn differing_tree_paths(
        &self,
        git: &Git,
        from: &ObjectId,
        to: &ObjectId,
    ) -> Result<Vec<Vec<u8>>, Error> {
        let args = vec![
            "diff-tree".into(),
            "-r".into(),
            "-z".into(),
            "--no-renames".into(),
            "--no-relative".into(),
            "--ignore-submodules=none".into(),
            "--name-only".into(),
            from.to_string().into(),
            to.to_string().into(),
            "--".into(),
        ];
        let (argv, output) =
            self.history_read_with(git, args, CHILD_DEADLINE, &[(LOCALE_VAR, OsStr::new("C"))])?;
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        let fields = nul_fields(&output.stdout).ok_or_else(|| Error::GitBadOutput {
            argv,
            problem: format!("invalid tree diff paths: {}", shown(&output.stdout)),
        })?;
        Ok(fields.map(<[u8]>::to_vec).collect())
    }

    /// The ref the symbolic ref `name` points at directly, not the end of a
    /// chain, or `None` when `name` is not a symbolic ref or does not exist,
    /// from one `git symbolic-ref --no-recurse -q <name>` child in this
    /// repository's worktree: exit 0 is the target (stdout without its
    /// trailing newline), 1 `None`, anything else `Error::GitFailed`. A
    /// dangling symbolic ref or one in a cycle (to itself or through other
    /// refs), both of which `list_refs` skips, is found here.
    pub fn symbolic_target(&self, git: &Git, name: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let argv: Vec<OsString> = vec![
            "symbolic-ref".into(),
            "--no-recurse".into(),
            "-q".into(),
            OsStr::from_bytes(name).into(),
        ];
        let output = git.run_output_within(cwd, &argv, &[], &[], CHILD_DEADLINE)?;
        match output.status.code() {
            Some(0) => {
                let mut target = output.stdout;
                if target.last() == Some(&b'\n') {
                    target.pop();
                }
                Ok(Some(target))
            }
            Some(1) => Ok(None),
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// Asks git whether `name` can be set to `new` while it holds `old`
    /// (`None`: while it does not exist), writing nothing: one `git
    /// update-ref --stdin` child fed `option no-deref`, `start`, the update
    /// (or create), `prepare` and `abort`, each line LF-terminated. git
    /// takes and checks the ref's lock as the real write would, then
    /// releases it. A name inside or around an existing ref, a dangling
    /// symbolic ref or a stale `old` fails `prepare`: `Error::GitFailed`. A
    /// reference-transaction hook sees the probe as a prepared, then
    /// aborted, transaction.
    pub fn probe_ref_update(
        &self,
        git: &Git,
        name: &[u8],
        new: &ObjectId,
        old: Option<&ObjectId>,
    ) -> Result<(), Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let command: &[u8] = if old.is_some() {
            b"update "
        } else {
            b"create "
        };
        let mut input = b"option no-deref\nstart\n".to_vec();
        input.extend_from_slice(command);
        input.extend_from_slice(name);
        input.extend_from_slice(format!(" {new}").as_bytes());
        if let Some(old) = old {
            input.extend_from_slice(format!(" {old}").as_bytes());
        }
        input.extend_from_slice(b"\nprepare\nabort\n");
        git.run_with_input(cwd, ["update-ref", "--stdin"], &input)
            .map(|_| ())
    }

    /// Merges the commit `tip` into the branch checked out in `worktree`
    /// (the workspace branch, short name `branch`) with `message`, and
    /// returns the child's `Output` whatever its exit. It takes an object
    /// id, never a ref name, so no other ref of that name can be merged.
    /// What D-09 guarantees is the message wsx passes to git (`-m` with
    /// `--no-edit`): a commit-msg hook is the user's and can change the
    /// final message, which wsx neither prevents nor checks.
    ///
    /// One `git merge` child with `MERGE_ARGS`, `-m <message>` and the tip's
    /// hex, nothing removed from its environment and `MERGE_DEADLINE` to
    /// finish; no hook-skipping or signing override. `--strategy=ort` beats
    /// `pull.twohead`, but git tries a strategy from
    /// `branch.<branch>.mergeOptions` before the argv's, so the child is
    /// also given that key emptied: as the last `GIT_CONFIG_COUNT` entry
    /// after the ones it would inherit, and as the last
    /// `GIT_CONFIG_PARAMETERS` entry after the value it would inherit, which
    /// git reads after `GIT_CONFIG_COUNT`. The key ends empty whichever of
    /// the two git reads last. Branch merge options are thereby ignored by
    /// the sync merge as a whole, since any option there could reshape the
    /// merge D-09 fixes. A child aimed at a sibling worktree inherits neither
    /// variable (both are on git's `--local-env-vars` list). The child also
    /// runs with `LC_ALL=C`, so its refusal to start beside a pending merge
    /// reads the same in every locale (`MERGE_REFUSED_TO_START`).
    pub fn merge_in(
        &self,
        git: &Git,
        worktree: &Path,
        branch: &[u8],
        message: &[u8],
        tip: &ObjectId,
    ) -> Result<Output, Error> {
        self.merge_child(git, worktree, branch, merge_argv(message, tip))
    }

    /// Fast-forwards the branch checked out in `worktree` (short name
    /// `branch`) to the commit `tip`, from one `git merge --ff-only
    /// --no-edit <tip>` child run there with `merge_in`'s environment and
    /// deadline, and returns the child's `Output` whatever its exit: git
    /// refuses a fast-forward that would overwrite a local change, and the
    /// caller reads the branch's tip again to tell what happened.
    pub fn fast_forward_in(
        &self,
        git: &Git,
        worktree: &Path,
        branch: &[u8],
        tip: &ObjectId,
    ) -> Result<Output, Error> {
        let mut argv: Vec<OsString> = vec![NO_REPLACE_OBJECTS.into()];
        argv.extend(FAST_FORWARD_ARGS.iter().map(OsString::from));
        argv.push(tip.to_string().into());
        self.merge_child(git, worktree, branch, argv)
    }

    /// Runs the merge child `argv` in `worktree`, the worktree of the branch
    /// `branch`, with `LC_ALL=C`, `branch.<branch>.mergeOptions` emptied and
    /// `MERGE_DEADLINE`, as `merge_in` documents.
    fn merge_child(
        &self,
        git: &Git,
        worktree: &Path,
        branch: &[u8],
        argv: Vec<OsString>,
    ) -> Result<Output, Error> {
        let mut key = b"branch.".to_vec();
        key.extend_from_slice(branch);
        key.extend_from_slice(b".mergeOptions");
        let inherited_count = git
            .inherited_var(worktree, CONFIG_COUNT_VAR)?
            .and_then(|count| count.to_str()?.parse::<usize>().ok())
            .unwrap_or(0);
        let count = (inherited_count + 1).to_string();
        let key_var = format!("GIT_CONFIG_KEY_{inherited_count}");
        let value_var = format!("GIT_CONFIG_VALUE_{inherited_count}");
        let mut parameters = git
            .inherited_var(worktree, CONFIG_PARAMETERS_VAR)?
            .map(OsString::into_vec)
            .unwrap_or_default();
        if !parameters.is_empty() {
            parameters.push(b' ');
        }
        parameters.extend(config_parameter_entry(&key));
        let set = [
            (CONFIG_COUNT_VAR, OsStr::new(&count)),
            (key_var.as_str(), OsStr::from_bytes(&key)),
            (value_var.as_str(), OsStr::new("")),
            (CONFIG_PARAMETERS_VAR, OsStr::from_bytes(&parameters)),
            (LOCALE_VAR, OsStr::new("C")),
        ];
        git.run_output_within(worktree, argv, &[], &set, MERGE_DEADLINE)
    }

    /// The commit a merge in progress in `worktree` is merging, from one
    /// `git rev-parse -q --verify MERGE_HEAD` child run there: exit 1 with
    /// empty stdout is `None` (no merge in progress), exit 0 the id on its one
    /// line, anything else `Error::GitFailed` and an unreadable id
    /// `Error::GitBadOutput`.
    pub fn merge_head(&self, git: &Git, worktree: &Path) -> Result<Option<ObjectId>, Error> {
        let argv: Vec<OsString> = MERGE_HEAD_ARGS.iter().map(OsString::from).collect();
        let output = git.run_output_within(worktree, &argv, &[], &[], CHILD_DEADLINE)?;
        match output.status.code() {
            Some(1) if output.stdout.is_empty() => Ok(None),
            Some(0) => output
                .stdout
                .strip_suffix(b"\n")
                .and_then(ObjectId::from_hex)
                .map(Some)
                .ok_or_else(|| Error::GitBadOutput {
                    problem: format!("{} is not one id on one line", shown(&output.stdout)),
                    argv,
                }),
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }

    /// The unmerged paths of `worktree`, as raw bytes in git's order, each
    /// once, from one `git diff --name-only --diff-filter=U -z` child run
    /// there: empty output is none; otherwise it must end in NUL and each
    /// NUL-terminated token is one path. Other output is
    /// `Error::GitBadOutput`.
    pub fn unmerged_paths(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, UNMERGED_ARGS)?;
        if stdout.is_empty() {
            return Ok(Vec::new());
        }
        let Some(body) = stdout.strip_suffix(b"\0") else {
            return Err(Error::GitBadOutput {
                argv: UNMERGED_ARGS.iter().map(OsString::from).collect(),
                problem: format!("{} does not end in NUL", shown(&stdout)),
            });
        };
        Ok(body.split(|byte| *byte == 0).map(<[u8]>::to_vec).collect())
    }

    /// Aborts the merge in progress in `worktree`, from one `git merge
    /// --abort` child run there. The caller proves what it left.
    pub fn merge_abort(&self, git: &Git, worktree: &Path) -> Result<(), Error> {
        git.run(worktree, ["merge", "--abort"]).map(|_| ())
    }

    /// The untracked files of `worktree`, ignored ones excluded (D-07), that
    /// a merge of `theirs` into `ours` would overwrite, each once, in
    /// `git ls-files` order. The paths the merge writes or removes are the
    /// 3-way result of `git merge-tree --write-tree` diffed against `ours`
    /// by plumbing `git diff-tree`, which reads no `diff.*` config, so an
    /// added submodule is never hidden; both run with replace refs off, as
    /// the merge does, so a replace ref of `ours` written after sync's
    /// up-front refusal cannot hide a written path. An untracked path is in the way when
    /// it equals a written path, lies under a directory the merge replaces
    /// with a file, or is a file where the merge needs a directory; an
    /// untracked nested repository only when something on disk blocks a
    /// path written under it (`blocker`) and the outer repository does not
    /// ignore that blocker (`ignored`): git treats an ignored path as
    /// expendable and replaces it (`collides`). No stderr is parsed, so the
    /// answer does not depend on git's locale.
    pub fn untracked_overwrites(
        &self,
        git: &Git,
        worktree: &Path,
        ours: &ObjectId,
        theirs: &ObjectId,
    ) -> Result<Vec<Vec<u8>>, Error> {
        let tree = merged_tree(git, worktree, ours, theirs)?;
        let written = git.run(
            worktree,
            [
                NO_REPLACE_OBJECTS,
                "diff-tree",
                "-r",
                "--name-only",
                "-z",
                "--no-renames",
                "--ignore-submodules=none",
                &ours.to_string(),
                &tree.to_string(),
            ],
        )?;
        let written = nul_terminated(&written);
        let untracked = git.run(worktree, UNTRACKED_ARGS)?;
        let mut in_the_way = Vec::new();
        for path in nul_terminated(&untracked) {
            for written in &written {
                let blocked = |path: &[u8]| match blocker(worktree, path) {
                    Some(blocker) => Ok(!ignored(git, worktree, blocker)?),
                    None => Ok(false),
                };
                if collides(path, written, blocked)? {
                    in_the_way.push(path.to_vec());
                    break;
                }
            }
        }
        Ok(in_the_way)
    }
}

/// The argv of the child that reads `MERGE_HEAD`.
const MERGE_HEAD_ARGS: [&str; 4] = ["rev-parse", "-q", "--verify", "MERGE_HEAD"];

/// The argv of the child that lists unmerged paths.
const UNMERGED_ARGS: [&str; 4] = ["diff", "--name-only", "--diff-filter=U", "-z"];

/// The argv of the child that lists untracked files, ignored ones excluded.
pub(super) const UNTRACKED_ARGS: [&str; 4] = ["ls-files", "--others", "--exclude-standard", "-z"];

/// The tree `git --no-replace-objects merge-tree --write-tree <ours>
/// <theirs>` writes in `worktree`: the same ort merge `git merge` makes,
/// replace refs off as they are for it (`merge_argv`). Exit 0 (clean) and 1
/// (conflicted) both print the tree's id as the first line; any other exit
/// is `Error::GitFailed` and an unreadable id `Error::GitBadOutput`.
fn merged_tree(
    git: &Git,
    worktree: &Path,
    ours: &ObjectId,
    theirs: &ObjectId,
) -> Result<ObjectId, Error> {
    let argv: Vec<OsString> = vec![
        NO_REPLACE_OBJECTS.into(),
        "merge-tree".into(),
        "--write-tree".into(),
        ours.to_string().into(),
        theirs.to_string().into(),
    ];
    let output = git.run_output_within(worktree, &argv, &[], &[], CHILD_DEADLINE)?;
    match output.status.code() {
        Some(0 | 1) => output
            .stdout
            .split(|byte| *byte == b'\n')
            .next()
            .and_then(ObjectId::from_hex)
            .ok_or_else(|| Error::GitBadOutput {
                problem: format!("{} does not start with a tree id", shown(&output.stdout)),
                argv,
            }),
        status => Err(Error::GitFailed {
            argv,
            status,
            stderr: output.stderr,
        }),
    }
}

/// The NUL-terminated tokens of `stdout`.
fn nul_terminated(stdout: &[u8]) -> Vec<&[u8]> {
    stdout
        .split(|byte| *byte == 0)
        .filter(|token| !token.is_empty())
        .collect()
}

/// Split complete nonempty fields, permitting an empty list.
fn nul_fields(stdout: &[u8]) -> Option<impl Iterator<Item = &[u8]>> {
    let body = if stdout.is_empty() {
        stdout
    } else {
        let body = stdout.strip_suffix(b"\0")?;
        if body.split(|byte| *byte == 0).any(<[u8]>::is_empty) {
            return None;
        }
        body
    };
    Some(
        body.split(|byte| *byte == 0)
            .filter(|field| !field.is_empty()),
    )
}

/// Whether the untracked path `untracked` is in the way of the merge
/// writing `written`: the same path, a file where the merge needs a
/// directory, or a path under a directory the merge replaces with a file.
/// git lists an untracked directory it does not descend into (a nested
/// repository) as one entry ending in `/`; git writes into such a directory
/// a path it does not hold, so a path written under it is in the way only
/// when `blocked` says so for that path: something not ignored is already
/// there or stands on the way to it. `blocked` runs only for such a path,
/// and its error is returned. The directory itself, or the directory under
/// a path the merge writes as a file, is in the way regardless.
fn collides(
    untracked: &[u8],
    written: &[u8],
    mut blocked: impl FnMut(&[u8]) -> Result<bool, Error>,
) -> Result<bool, Error> {
    let nested = untracked.strip_suffix(b"/");
    let untracked = nested.unwrap_or(untracked);
    let under = |inner: &[u8], outer: &[u8]| {
        inner.len() > outer.len() && inner.starts_with(outer) && inner[outer.len()] == b'/'
    };
    if untracked == written || under(untracked, written) {
        return Ok(true);
    }
    if !under(written, untracked) {
        return Ok(false);
    }
    match nested {
        None => Ok(true),
        Some(_) => blocked(written),
    }
}

/// What in `worktree` is at `path` or in the way of it, following no
/// symlink: each leading component of `path` is read in turn with `lstat`.
/// An absent component (`ENOENT`) ends the walk with `None`, since git
/// creates the rest; a real directory continues it; a symlink, a file or an
/// unreadable component is the blocker, returned as the prefix of `path`
/// up to and including it, as is `path` itself present in any form.
fn blocker<'a>(worktree: &Path, path: &'a [u8]) -> Option<&'a [u8]> {
    let mut at = worktree.to_path_buf();
    let mut end = 0;
    let mut components = path.split(|byte| *byte == b'/').peekable();
    while let Some(component) = components.next() {
        end += component.len();
        at.push(OsStr::from_bytes(component));
        match std::fs::symlink_metadata(&at) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
            Ok(metadata) if metadata.is_dir() && components.peek().is_some() => end += 1,
            _ => return Some(&path[..end]),
        }
    }
    Some(path)
}

/// Whether the outer repository of `worktree` ignores `path`, from one `git
/// check-ignore -q -- <path>` child there: exit 0 is ignored, 1 not, anything
/// else `Error::GitFailed`. `path` must be the blocker `blocker` found, never
/// a path beyond a symlink, which git refuses with exit 128.
fn ignored(git: &Git, worktree: &Path, path: &[u8]) -> Result<bool, Error> {
    let argv: Vec<OsString> = vec![
        "check-ignore".into(),
        "-q".into(),
        "--".into(),
        OsStr::from_bytes(path).into(),
    ];
    let output = git.run_output_within(worktree, &argv, &[], &[], CHILD_DEADLINE)?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        status => Err(Error::GitFailed {
            argv,
            status,
            stderr: output.stderr,
        }),
    }
}

/// The argv `Repo::merge_in` runs: `NO_REPLACE_OBJECTS`, `MERGE_ARGS`,
/// `-m <message>` and the tip's hex. A caller reporting a failed merge
/// names it with this. With replace refs off, a replace ref written after
/// the up-front refusal cannot change what is merged, as it cannot change
/// the ancestry reads (`history_read`); git exports the setting to the
/// merge's hooks as `GIT_NO_REPLACE_OBJECTS`.
pub fn merge_argv(message: &[u8], tip: &ObjectId) -> Vec<OsString> {
    let mut argv: Vec<OsString> = vec![NO_REPLACE_OBJECTS.into()];
    argv.extend(MERGE_ARGS.iter().map(OsString::from));
    argv.push("-m".into());
    argv.push(OsStr::from_bytes(message).into());
    argv.push(tip.to_string().into());
    argv
}

/// How long sync waits for its fetch, in place of spawn's 10 s
/// `git update-ref --no-deref`, the start of every update-ref argv.
fn update_ref_head() -> Vec<OsString> {
    vec!["update-ref".into(), "--no-deref".into()]
}

/// The argv of `git update-ref --no-deref [--create-reflog] -m <reason>
/// <name> <new> <old>`; an empty `<old>` (`None`) means `name` must not
/// exist.
fn update_ref_argv(
    name: &[u8],
    new: &ObjectId,
    old: Option<&ObjectId>,
    reason: &str,
    create_reflog: bool,
) -> Vec<OsString> {
    let mut argv = update_ref_head();
    if create_reflog {
        argv.push("--create-reflog".into());
    }
    argv.extend([
        "-m".into(),
        reason.into(),
        OsStr::from_bytes(name).into(),
        new.to_string().into(),
        old.map(ToString::to_string).unwrap_or_default().into(),
    ]);
    argv
}

/// `CHILD_DEADLINE` for one git child: twelve times that local limit, because
/// Linux gives up on an unreachable host only after about 127 s with
/// `tcp_syn_retries` at 6 (research picks it; not configurable, D-11). It
/// also bounds a credential helper wsx cannot silence (D-19), but only wsx's
/// wait: `collect` kills the git child alone, so a helper it started (ssh,
/// an askpass window) can outlive it. wsx does not move the fetch into its
/// own process group to kill those too, because a child outside the
/// terminal's foreground group is stopped by SIGTTIN on the ssh tty prompt
/// D-19 keeps reachable.
pub(super) const FETCH_DEADLINE: Duration = Duration::from_secs(120);

/// The one variable the fetch child is given: prompts on the terminal off.
pub(super) const TERMINAL_PROMPT_VAR: &str = "GIT_TERMINAL_PROMPT";

/// The empty `--refmap=`: git then applies none of the remote's configured
/// fetch refspecs alongside the one on the command line.
const NO_REFMAP: &str = "--refmap=";

/// The fetch's options, before the remote and the refspec.
pub(crate) const FETCH_ARGS: [&str; 6] = [
    "fetch",
    "--porcelain",
    "--verbose",
    "--no-tags",
    NO_REFMAP,
    "--end-of-options",
];

/// How long sync waits for its merge, in place of spawn's 10 s
/// `CHILD_DEADLINE`: pre-merge-commit and commit-msg hooks may run test
/// suites. A merge killed mid-hook leaves a staged half-merge with no
/// MERGE_HEAD (research Pitfall 1); 07-07 reports the recovery.
pub(super) const MERGE_DEADLINE: Duration = Duration::from_secs(600);

/// The variable counting git's environment config entries.
const CONFIG_COUNT_VAR: &str = "GIT_CONFIG_COUNT";

/// The variable holding `git -c` entries, read after `GIT_CONFIG_COUNT`.
const CONFIG_PARAMETERS_VAR: &str = "GIT_CONFIG_PARAMETERS";

/// The locale variable the merge child gets as `C`.
pub(super) const LOCALE_VAR: &str = "LC_ALL";

/// What `git merge` prints, under `LC_ALL=C`, when it refuses to start
/// beside a pending merge (`MERGE_HEAD` exists), exiting 128 before it
/// writes anything (measured on git 2.56.1).
pub const MERGE_REFUSED_TO_START: &[u8] =
    b"fatal: You have not concluded your merge (MERGE_HEAD exists).";

/// The sync merge's options, before `-m <message> <tip>` (D-09).
/// The arguments of `Repo::fast_forward_in`'s child before the tip.
const FAST_FORWARD_ARGS: [&str; 3] = ["merge", "--ff-only", "--no-edit"];

const MERGE_ARGS: [&str; 8] = [
    "merge",
    "--no-edit",
    "--no-ff",
    "--no-log",
    "--no-squash",
    "--commit",
    "--no-autostash",
    "--strategy=ort",
];

/// The `GIT_CONFIG_PARAMETERS` entry setting `key` to the empty value,
/// `'<key>'=''`, the key quoted as git's sq_quote does: wrapped in single
/// quotes, each `'` written `'\''` and each `!` written `'\!'`, which git's
/// sq_dequote reads back.
fn config_parameter_entry(key: &[u8]) -> Vec<u8> {
    let mut entry = vec![b'\''];
    for &byte in key {
        match byte {
            b'\'' => entry.extend_from_slice(b"'\\''"),
            b'!' => entry.extend_from_slice(b"'\\!'"),
            _ => entry.push(byte),
        }
    }
    entry.extend_from_slice(b"'=''");
    entry
}

/// The new id of the one line for `tracking` in a `git fetch --porcelain
/// --verbose` stdout (git-fetch(1) OUTPUT): LF-terminated lines
/// `<flag> <old-id> <new-id> <local ref>`, the flag one byte from the
/// allowlist a successful fetch of one ref prints: a space (fast-forward),
/// `+` (forced), `*` (new) or `=` (up to date, printed under `--verbose`).
/// No line, two lines, a line for another ref (none can occur with
/// `--refmap=`), another flag or a bad id is an error naming it.
fn parse_fetch_porcelain(stdout: &[u8], tracking: &[u8]) -> Result<ObjectId, String> {
    let tracking_shown = shown(tracking);
    if stdout.is_empty() {
        return Err(format!("no line for {tracking_shown}"));
    }
    let Some(body) = stdout.strip_suffix(b"\n") else {
        return Err(format!("{} is not LF-terminated", shown(stdout)));
    };
    let mut found = None;
    for line in body.split(|byte| *byte == b'\n') {
        let (flag, fields) = match line {
            [flag, b' ', fields @ ..] => (*flag, fields),
            _ => return Err(format!("the line {} has no flag", shown(line))),
        };
        let mut fields = fields.splitn(3, |byte| *byte == b' ');
        let (Some(old), Some(new), Some(name)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(format!("the line {} has too few fields", shown(line)));
        };
        if name != tracking {
            return Err(format!("a line for another ref {}", shown(line)));
        }
        if !matches!(flag, b' ' | b'+' | b'*' | b'=') {
            return Err(format!("the flag {} in {}", shown(&[flag]), shown(line)));
        }
        let new = ObjectId::from_hex(new)
            .filter(|_| ObjectId::from_hex(old).is_some())
            .ok_or_else(|| format!("a bad id in {}", shown(line)))?;
        if found.replace(new).is_some() {
            return Err(format!("two lines for {tracking_shown}"));
        }
    }
    found.ok_or_else(|| format!("no line for {tracking_shown}"))
}

/// The second parent of the first line of `stdout` (LF-terminated lines,
/// newest first, each the space-separated parent ids, a TAB, then the
/// subject) whose subject is `subject` byte for byte and which has exactly
/// two parents; `None` when no line does. A line without a TAB or with a bad
/// id is an error naming it.
fn parse_sync_merges(stdout: &[u8], subject: &[u8]) -> Result<Option<ObjectId>, String> {
    if stdout.is_empty() {
        return Ok(None);
    }
    let lines = stdout
        .strip_suffix(b"\n")
        .ok_or_else(|| format!("{} is not LF-terminated", shown(stdout)))?;
    for line in lines.split(|byte| *byte == b'\n') {
        let tab = line
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or_else(|| format!("{} has no TAB", shown(line)))?;
        let (parents, line_subject) = (&line[..tab], &line[tab + 1..]);
        let parents = parents
            .split(|byte| *byte == b' ')
            .map(|hex| {
                ObjectId::from_hex(hex).ok_or_else(|| format!("a bad id in {}", shown(line)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if line_subject == subject
            && let [_, second] = parents.as_slice()
        {
            return Ok(Some(second.clone()));
        }
    }
    Ok(None)
}

/// The ids of `stdout`, one per newline-terminated line; `None` when any
/// line is not one id or the last line has no newline.
pub(super) fn ids_on_lines(stdout: &[u8]) -> Option<Vec<ObjectId>> {
    if stdout.is_empty() {
        return Some(Vec::new());
    }
    stdout
        .strip_suffix(b"\n")?
        .split(|byte| *byte == b'\n')
        .map(ObjectId::from_hex)
        .collect()
}

/// `bytes` for a message: lossily as text, quoted and escaped.
pub(super) fn shown(bytes: &[u8]) -> String {
    format!("{:?}", String::from_utf8_lossy(bytes))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::testing::{
        self, Env, Scratch, T0, TICK, commit_all, git_ok, object_id, write,
    };
    use super::super::{Error, Git, ObjectId, Repo};
    use super::{
        FETCH_ARGS, MERGE_ARGS, NO_REFMAP, collides, config_parameter_entry, parse_fetch_porcelain,
        trial_lands,
    };

    /// The integration branch every fixture fetches.
    const DEVELOP: &[u8] = b"develop";
    /// Its tracking ref.
    const TRACKING: &[u8] = b"refs/remotes/origin/develop";
    /// The workspace branch.
    const WORKSPACE: &[u8] = b"workspace/dev";
    /// The message sync gives the merge.
    const MESSAGE: &str = "chore: sync develop into workspace/dev";

    /// Fails the test with `err`.
    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }

    /// Writes `path` with `content` in `dir` and commits everything at
    /// `T0 + step * TICK`; returns HEAD.
    fn commit_file(
        scratch: &Scratch,
        dir: &Path,
        path: &str,
        content: &str,
        step: i64,
    ) -> ObjectId {
        ok(write(&dir.join(path), content.as_bytes()));
        ok(commit_all(
            scratch,
            dir,
            &format!("commit {step}"),
            T0 + step * TICK,
        ));
        ok(object_id(scratch, dir, "HEAD"))
    }

    /// A source repository on develop and a clone `work` of it whose
    /// workspace/dev carries its own commit and whose local develop is
    /// checked out nowhere; the source's develop then advances. Returns
    /// (source, work), both canonical.
    fn source_and_clone(scratch: &Scratch, work: &str) -> (PathBuf, PathBuf) {
        let source = scratch.root.join("source");
        if !source.exists() {
            ok(git_ok(
                scratch,
                &scratch.root,
                ["init", "-q", "-b", "develop", "source"],
            ));
            commit_file(scratch, &source, "src/x.txt", "base\n", 0);
        }
        let work_dir = clone(scratch, work, &[]);
        ok(git_ok(
            scratch,
            &work_dir,
            ["checkout", "-q", "-b", "workspace/dev"],
        ));
        commit_file(scratch, &work_dir, "w.txt", "workspace\n", 1);
        (source, work_dir)
    }

    /// `git clone -q <extra> source <name>` in the scratch, canonical.
    fn clone(scratch: &Scratch, name: &str, extra: &[&str]) -> PathBuf {
        let mut args = vec!["clone", "-q"];
        args.extend(extra);
        args.extend(["source", name]);
        ok(git_ok(scratch, &scratch.root, &args));
        scratch
            .root
            .join(name)
            .canonicalize()
            .expect("canonicalize the clone")
    }

    /// `Repo::discover(dir)` and a helper with `dir` as its own worktree.
    fn open(scratch: &Scratch, dir: &Path) -> (Repo, Git) {
        let repo =
            Repo::discover(dir).unwrap_or_else(|err| panic!("discover {}: {err}", dir.display()));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (repo, git)
    }

    /// `rev` in `dir`, by git.
    fn id(scratch: &Scratch, dir: &Path, rev: &str) -> ObjectId {
        ok(object_id(scratch, dir, rev))
    }

    /// The parents of HEAD in `dir`, in order.
    fn parents(scratch: &Scratch, dir: &Path) -> Vec<ObjectId> {
        let stdout = ok(git_ok(scratch, dir, ["log", "-1", "--format=%P"]));
        String::from_utf8(stdout)
            .expect("hex")
            .split_whitespace()
            .map(ObjectId::for_test)
            .collect()
    }

    /// The raw message of HEAD in `dir`.
    fn message(scratch: &Scratch, dir: &Path) -> String {
        let raw = String::from_utf8(ok(git_ok(scratch, dir, ["cat-file", "commit", "HEAD"])))
            .expect("a UTF-8 commit");
        let (_, message) = raw.split_once("\n\n").expect("a commit has a message");
        message.to_owned()
    }

    /// Fails unless `output` exited 0.
    fn assert_exited_zero(what: &str, output: &std::process::Output) {
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            testing::failed_run(what, output)
        );
    }

    #[test]
    fn children_merge_a_fetched_tip_into_its_holder() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("sync-children").expect("scratch");
        let (source, work) = source_and_clone(&scratch, "work");
        let tip = commit_file(&scratch, &source, "src/x.txt", "develop\n", 2);
        let old_develop = id(&scratch, &work, "refs/heads/develop");
        let workspace_tip = id(&scratch, &work, "HEAD");
        let (repo, git) = open(&scratch, &work);

        let listed = repo
            .worktree_list(&git)
            .unwrap_or_else(|err| panic!("{err}"));
        let holder = listed
            .iter()
            .find(|entry| entry.branch.as_deref() == Some(b"refs/heads/workspace/dev".as_slice()))
            .unwrap_or_else(|| panic!("no worktree holds workspace/dev in {listed:?}"));
        assert_eq!(holder.path, work);

        let fetched = repo
            .fetch_branch(&git, b"origin", DEVELOP, TRACKING)
            .unwrap_or_else(|err| panic!("fetch_branch: {err}"));
        assert_eq!(fetched, tip);
        assert_eq!(id(&scratch, &work, "refs/remotes/origin/develop"), tip);

        assert_eq!(repo.is_ancestor(&git, &old_develop, &tip).ok(), Some(true));
        repo.update_ref(
            &git,
            b"refs/heads/develop",
            &tip,
            Some(&old_develop),
            "sync: fast-forward develop",
        )
        .unwrap_or_else(|err| panic!("update_ref: {err}"));
        assert_eq!(id(&scratch, &work, "refs/heads/develop"), tip);
        assert_eq!(
            repo.is_ancestor(&git, &tip, &workspace_tip).ok(),
            Some(false)
        );

        let merged = repo
            .merge_in(&git, &work, WORKSPACE, MESSAGE.as_bytes(), &tip)
            .unwrap_or_else(|err| panic!("merge_in: {err}"));
        assert_exited_zero("merge_in", &merged);
        assert_eq!(parents(&scratch, &work), vec![workspace_tip, tip]);
        assert_eq!(message(&scratch, &work), format!("{MESSAGE}\n"));
    }

    #[test]
    fn is_ancestor_reports_a_bad_object_as_an_error() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("ancestor-bad-object").expect("scratch");
        let (_, work) = source_and_clone(&scratch, "work");
        let (repo, git) = open(&scratch, &work);
        let head = id(&scratch, &work, "HEAD");
        let missing = ObjectId::for_test(&"1".repeat(head.to_string().len()));

        match repo.is_ancestor(&git, &missing, &head) {
            Err(Error::GitFailed { status, .. }) => assert_eq!(status, Some(128)),
            other => panic!("a missing object must be GitFailed with 128, got {other:?}"),
        }
    }

    #[test]
    fn is_ancestor_ignores_grafts() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("ancestor-grafts").expect("scratch");
        ok(git_ok(&scratch, &scratch.root, ["init", "-q", "repo"]));
        let dir = scratch
            .root
            .join("repo")
            .canonicalize()
            .expect("canonicalize");
        let parent = commit_file(&scratch, &dir, "f", "p\n", 0);
        let child = commit_file(&scratch, &dir, "f", "b\n", 1);
        let tree = format!("{parent}^{{tree}}");
        let unrelated = ObjectId::for_test(
            String::from_utf8(ok(git_ok(
                &scratch,
                &dir,
                ["commit-tree", &tree, "-m", "unrelated"],
            )))
            .expect("hex")
            .trim_end(),
        );
        ok(write(
            &dir.join(".git/info/grafts"),
            format!("{child} {unrelated}\n").as_bytes(),
        ));
        let plain = |ancestor: &ObjectId| {
            let output = ok(testing::git(
                &scratch,
                &dir,
                [
                    "merge-base",
                    "--is-ancestor",
                    &ancestor.to_string(),
                    &child.to_string(),
                ],
            ));
            output.status.code()
        };
        assert_eq!(
            plain(&unrelated),
            Some(0),
            "control: the graft fools plain git"
        );
        assert_eq!(
            plain(&parent),
            Some(1),
            "control: the graft hides the real parent"
        );

        let (repo, git) = open(&scratch, &dir);
        assert_eq!(repo.is_ancestor(&git, &unrelated, &child).ok(), Some(false));
        assert_eq!(repo.is_ancestor(&git, &parent, &child).ok(), Some(true));
    }

    /// A repository `<root>/repo` with commits `parent` and `child`, and a
    /// root commit `unrelated` made from `parent`'s tree. Returns (dir,
    /// parent, child, unrelated).
    fn parent_child_unrelated(scratch: &Scratch) -> (PathBuf, ObjectId, ObjectId, ObjectId) {
        ok(git_ok(scratch, &scratch.root, ["init", "-q", "repo"]));
        let dir = scratch
            .root
            .join("repo")
            .canonicalize()
            .expect("canonicalize");
        let parent = commit_file(scratch, &dir, "f", "p\n", 0);
        let child = commit_file(scratch, &dir, "f", "b\n", 1);
        let tree = format!("{parent}^{{tree}}");
        let unrelated = ObjectId::for_test(
            String::from_utf8(ok(git_ok(
                scratch,
                &dir,
                ["commit-tree", &tree, "-m", "unrelated"],
            )))
            .expect("hex")
            .trim_end(),
        );
        (dir, parent, child, unrelated)
    }

    /// Fails unless plain `git rev-list --parents -n 1 <child>` in `dir`
    /// names `unrelated` as `child`'s only parent.
    fn plain_git_reads_unrelated_as_the_parent(
        scratch: &Scratch,
        dir: &Path,
        child: &ObjectId,
        unrelated: &ObjectId,
    ) {
        let child_hex = child.to_string();
        let plain = ok(git_ok(
            scratch,
            dir,
            ["rev-list", "--parents", "-n", "1", &child_hex],
        ));
        assert_eq!(
            plain,
            format!("{child} {unrelated}\n").into_bytes(),
            "control: plain git reads the substituted parent"
        );
    }

    #[test]
    fn commit_parents_ignores_grafts() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-parents-grafts").expect("scratch");
        let (dir, parent, child, unrelated) = parent_child_unrelated(&scratch);
        ok(write(
            &dir.join(".git/info/grafts"),
            format!("{child} {unrelated}\n").as_bytes(),
        ));
        plain_git_reads_unrelated_as_the_parent(&scratch, &dir, &child, &unrelated);
        let (repo, git) = open(&scratch, &dir);
        let parents = repo
            .commit_parents(&git, &child)
            .unwrap_or_else(|err| panic!("commit_parents: {err}"));
        assert_eq!(parents, vec![parent]);
    }

    #[test]
    fn commit_parents_ignores_replace_refs() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-parents-replace").expect("scratch");
        let (dir, parent, child, unrelated) = parent_child_unrelated(&scratch);
        ok(git_ok(
            &scratch,
            &dir,
            [
                "replace",
                "--graft",
                &child.to_string(),
                &unrelated.to_string(),
            ],
        ));
        plain_git_reads_unrelated_as_the_parent(&scratch, &dir, &child, &unrelated);
        let (repo, git) = open(&scratch, &dir);
        let parents = repo
            .commit_parents(&git, &child)
            .unwrap_or_else(|err| panic!("commit_parents: {err}"));
        assert_eq!(parents, vec![parent]);
    }

    #[test]
    fn is_ancestor_ignores_replace_refs() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("ancestor-replace").expect("scratch");
        let (dir, _, child, unrelated) = parent_child_unrelated(&scratch);
        ok(git_ok(
            &scratch,
            &dir,
            [
                "replace",
                "--graft",
                &child.to_string(),
                &unrelated.to_string(),
            ],
        ));
        let plain = ok(testing::git(
            &scratch,
            &dir,
            [
                "merge-base",
                "--is-ancestor",
                &unrelated.to_string(),
                &child.to_string(),
            ],
        ));
        assert_eq!(
            plain.status.code(),
            Some(0),
            "control: the replace ref fools plain git"
        );
        let (repo, git) = open(&scratch, &dir);
        assert_eq!(repo.is_ancestor(&git, &unrelated, &child).ok(), Some(false));
    }

    #[test]
    fn update_ref_never_moves_the_target_of_a_symbolic_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("update-ref-symref").expect("scratch");
        ok(git_ok(
            &scratch,
            &scratch.root,
            ["init", "-q", "-b", "main", "repo"],
        ));
        let dir = scratch
            .root
            .join("repo")
            .canonicalize()
            .expect("canonicalize");
        let old = commit_file(&scratch, &dir, "f", "1\n", 0);
        ok(git_ok(&scratch, &dir, ["branch", "other"]));
        let new = commit_file(&scratch, &dir, "f", "2\n", 1);
        for name in ["refs/wsx/synced/x", "refs/wsx/synced/y"] {
            ok(git_ok(
                &scratch,
                &dir,
                ["symbolic-ref", name, "refs/heads/other"],
            ));
        }
        let (repo, git) = open(&scratch, &dir);

        let result = repo.update_ref(&git, b"refs/wsx/synced/x", &new, Some(&old), "sync: record");
        assert_eq!(
            id(&scratch, &dir, "refs/heads/other"),
            old,
            "update_ref moved the symref's target (it returned {result:?})"
        );

        ok(git_ok(
            &scratch,
            &dir,
            [
                "update-ref",
                "refs/wsx/synced/y",
                &new.to_string(),
                &old.to_string(),
            ],
        ));
        assert_eq!(
            id(&scratch, &dir, "refs/heads/other"),
            new,
            "control: a plain update-ref through a symref moves its target"
        );
    }

    /// A repository `repo` in the scratch with two commits; returns its
    /// canonical path and the two commits' ids, oldest first.
    fn two_commits(scratch: &Scratch) -> (PathBuf, ObjectId, ObjectId) {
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
        let first = commit_file(scratch, &dir, "f", "1\n", 0);
        let second = commit_file(scratch, &dir, "f", "2\n", 1);
        (dir, first, second)
    }

    /// The stderr of a `GitFailed`, as text; panics on anything else.
    fn failed_stderr(result: Result<(), Error>) -> String {
        match result {
            Err(Error::GitFailed { stderr, .. }) => String::from_utf8_lossy(&stderr).into_owned(),
            other => panic!("expected GitFailed, got {other:?}"),
        }
    }

    #[test]
    fn update_ref_creates_only_when_absent() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("update-ref-create").expect("scratch");
        let (dir, first, second) = two_commits(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let name = b"refs/wsx/synced/workspace/dev";

        let created = repo.update_ref(&git, name, &first, None, "sync: record");
        assert!(created.is_ok(), "the first create failed: {created:?}");
        assert_eq!(id(&scratch, &dir, "refs/wsx/synced/workspace/dev"), first);

        let stderr = failed_stderr(repo.update_ref(&git, name, &second, None, "sync: record"));
        assert!(stderr.contains("reference already exists"), "{stderr}");
        assert_eq!(id(&scratch, &dir, "refs/wsx/synced/workspace/dev"), first);
    }

    #[test]
    fn update_ref_refuses_a_stale_old_value() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("update-ref-stale").expect("scratch");
        let (dir, first, second) = two_commits(&scratch);
        ok(git_ok(
            &scratch,
            &dir,
            [
                "update-ref",
                "refs/wsx/synced/workspace/dev",
                &first.to_string(),
            ],
        ));
        let (repo, git) = open(&scratch, &dir);

        let stale = repo.update_ref(
            &git,
            b"refs/wsx/synced/workspace/dev",
            &second,
            Some(&second),
            "sync: record",
        );
        let stderr = failed_stderr(stale);
        assert!(stderr.contains("but expected"), "{stderr}");
        assert_eq!(id(&scratch, &dir, "refs/wsx/synced/workspace/dev"), first);
    }

    #[test]
    fn delete_ref_leaves_a_ref_that_moved_since_it_was_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("delete-ref-stale").expect("scratch");
        let (dir, first, second) = two_commits(&scratch);
        ok(git_ok(
            &scratch,
            &dir,
            ["update-ref", "refs/wsx/new/feature/x", &first.to_string()],
        ));
        let (repo, git) = open(&scratch, &dir);

        let stale = repo.delete_ref(&git, b"refs/wsx/new/feature/x", &second);
        let stderr = failed_stderr(stale);
        assert!(stderr.contains("but expected"), "{stderr}");
        assert_eq!(id(&scratch, &dir, "refs/wsx/new/feature/x"), first);
    }

    /// A record ref outside the refs git logs by default.
    const LOGGED: &str = "refs/wsx/synced/x";

    #[test]
    fn logged_update_records_its_reason() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("update-ref-logged").expect("scratch");
        let (dir, first, _) = two_commits(&scratch);
        let (repo, git) = open(&scratch, &dir);
        repo.update_ref_logged(&git, LOGGED.as_bytes(), &first, None, "r1")
            .unwrap_or_else(|err| panic!("update_ref_logged: {err}"));
        let subject = ok(git_ok(
            &scratch,
            &dir,
            ["log", "-g", "-n", "1", "--format=%gs", LOGGED],
        ));
        assert_eq!(subject, b"r1\n", "the newest reflog subject");
    }

    #[test]
    fn newest_log_subject_is_none_without_a_log() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("newest-log-subject-none").expect("scratch");
        let (dir, first, _) = two_commits(&scratch);
        ok(git_ok(
            &scratch,
            &dir,
            ["update-ref", LOGGED, &first.to_string()],
        ));
        assert_eq!(id(&scratch, &dir, LOGGED), first, "the ref");
        let (repo, git) = open(&scratch, &dir);
        let subject = repo
            .newest_log_subject(&git, LOGGED.as_bytes())
            .unwrap_or_else(|err| panic!("newest_log_subject: {err}"));
        assert_eq!(subject, None);
    }

    #[test]
    fn newest_log_subject_reads_the_newest_entry() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("newest-log-subject-newest").expect("scratch");
        let (dir, first, second) = two_commits(&scratch);
        let (repo, git) = open(&scratch, &dir);
        repo.update_ref_logged(&git, LOGGED.as_bytes(), &first, None, "r1")
            .unwrap_or_else(|err| panic!("update_ref_logged: {err}"));
        ok(git_ok(
            &scratch,
            &dir,
            ["update-ref", LOGGED, &second.to_string()],
        ));
        let subject = repo
            .newest_log_subject(&git, LOGGED.as_bytes())
            .unwrap_or_else(|err| panic!("newest_log_subject: {err}"));
        assert_eq!(subject, Some(Vec::new()));
    }

    #[test]
    fn newest_log_subject_ignores_the_log_output_encoding() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("newest-log-subject-encoding").expect("scratch");
        let (dir, first, _) = two_commits(&scratch);
        ok(git_ok(
            &scratch,
            &dir,
            ["config", "i18n.logOutputEncoding", "UTF-16"],
        ));
        let (repo, git) = open(&scratch, &dir);
        repo.update_ref_logged(&git, LOGGED.as_bytes(), &first, None, "r1")
            .unwrap_or_else(|err| panic!("update_ref_logged: {err}"));
        let subject = repo
            .newest_log_subject(&git, LOGGED.as_bytes())
            .unwrap_or_else(|err| panic!("newest_log_subject: {err}"));
        assert_eq!(
            subject,
            Some(b"r1".to_vec()),
            "the subject bytes as written"
        );
    }

    #[test]
    fn symbolic_target_sees_a_dangling_symbolic_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("symbolic-target").expect("scratch");
        let (dir, _, _) = two_commits(&scratch);
        let dangling = "refs/wsx/synced/workspace/dev";
        ok(git_ok(
            &scratch,
            &dir,
            ["symbolic-ref", dangling, "refs/heads/nope"],
        ));
        let (repo, git) = open(&scratch, &dir);

        assert_eq!(
            repo.symbolic_target(&git, dangling.as_bytes()).ok(),
            Some(Some(b"refs/heads/nope".to_vec()))
        );
        assert_eq!(
            repo.symbolic_target(&git, b"refs/heads/main").ok(),
            Some(None)
        );
        assert_eq!(
            repo.symbolic_target(&git, b"refs/wsx/synced/absent").ok(),
            Some(None)
        );
        let listed = repo
            .list_refs(&git, &[dangling.as_bytes().to_vec()])
            .expect("list_refs");
        assert_eq!(
            listed,
            Vec::new(),
            "control: list_refs skips a dangling symref"
        );
    }

    #[test]
    fn probe_ref_update_refuses_a_name_inside_or_around_a_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("probe-ref-update").expect("scratch");
        let (dir, first, _) = two_commits(&scratch);
        ok(git_ok(
            &scratch,
            &dir,
            [
                "update-ref",
                "refs/wsx/synced/workspace/dev",
                &first.to_string(),
            ],
        ));
        let (repo, git) = open(&scratch, &dir);

        for blocked in [
            "refs/wsx/synced/workspace/dev/sub",
            "refs/wsx/synced/workspace",
        ] {
            match repo.probe_ref_update(&git, blocked.as_bytes(), &first, None) {
                Err(Error::GitFailed { status, .. }) => {
                    assert_eq!(status, Some(128), "the probe of {blocked}");
                }
                other => panic!("the probe of {blocked} gave {other:?}"),
            }
        }
        let free = "refs/wsx/synced/free";
        let probed = repo.probe_ref_update(&git, free.as_bytes(), &first, None);
        assert!(
            probed.is_ok(),
            "control: the probe of {free} gave {probed:?}"
        );
        assert!(!exists(&scratch, &dir, free), "the probe wrote {free}");
    }

    /// Whether `rev` names an object in `dir`.
    fn exists(scratch: &Scratch, dir: &Path, rev: &str) -> bool {
        ok(testing::git(
            scratch,
            dir,
            ["rev-parse", "--verify", "--quiet", rev],
        ))
        .status
        .success()
    }

    /// `git fetch <args>` in `dir`, by git, whatever its exit.
    fn plain_fetch(scratch: &Scratch, dir: &Path, args: &[&str]) -> std::process::Output {
        let mut argv = vec!["fetch"];
        argv.extend(args);
        ok(testing::git(scratch, dir, &argv))
    }

    /// `fetch_branch(origin, develop, refs/remotes/origin/develop)` in `dir`.
    fn fetch(scratch: &Scratch, dir: &Path) -> Result<ObjectId, Error> {
        let (repo, git) = open(scratch, dir);
        repo.fetch_branch(&git, b"origin", DEVELOP, TRACKING)
    }

    #[test]
    fn fetch_creates_the_tracking_ref_in_a_single_branch_clone() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-single-branch").expect("scratch");
        let (source, _) = source_and_clone(&scratch, "full");
        ok(git_ok(&scratch, &source, ["branch", "other"]));
        let tip = commit_file(&scratch, &source, "src/x.txt", "develop\n", 2);
        let work = clone(&scratch, "work", &["--single-branch", "--branch", "other"]);
        let control = clone(
            &scratch,
            "control",
            &["--single-branch", "--branch", "other"],
        );

        let fetched = fetch(&scratch, &work).unwrap_or_else(|err| panic!("fetch_branch: {err}"));
        assert_eq!(fetched, tip);
        assert_eq!(id(&scratch, &work, "refs/remotes/origin/develop"), tip);

        let output = plain_fetch(&scratch, &control, &["origin", "develop"]);
        assert_exited_zero("control: git fetch origin develop", &output);
        assert!(
            !exists(&scratch, &control, "refs/remotes/origin/develop"),
            "control: a plain fetch in a single-branch clone made the tracking ref"
        );
    }

    #[test]
    fn fetch_moves_the_tracking_ref_after_a_force_push() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-force-push").expect("scratch");
        let (source, work) = source_and_clone(&scratch, "work");
        commit_file(&scratch, &source, "src/x.txt", "first\n", 2);
        let (_, control) = source_and_clone(&scratch, "control");
        fetch(&scratch, &work).unwrap_or_else(|err| panic!("first fetch_branch: {err}"));
        ok(git_ok(
            &scratch,
            &source,
            ["reset", "-q", "--hard", "HEAD~1"],
        ));
        let rewritten = commit_file(&scratch, &source, "src/x.txt", "rewritten\n", 3);

        let fetched = fetch(&scratch, &work).unwrap_or_else(|err| panic!("fetch_branch: {err}"));
        assert_eq!(fetched, rewritten);
        assert_eq!(
            id(&scratch, &work, "refs/remotes/origin/develop"),
            rewritten
        );

        let output = plain_fetch(
            &scratch,
            &control,
            &["origin", "refs/heads/develop:refs/remotes/origin/develop"],
        );
        assert_ne!(
            output.status.code(),
            Some(0),
            "control: a fetch without + moved the ref"
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("non-fast-forward"),
            "{}",
            testing::failed_run("control: git fetch without +", &output)
        );
    }

    #[test]
    fn fetch_turns_terminal_prompts_off() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-prompt").expect("scratch");
        let (_, work) = source_and_clone(&scratch, "work");
        let seen = scratch.root.join("seen");
        let body = format!(
            "if [ \"$*\" = \"--version\" ]; then echo 'git version 2.55.0'; exit 0; fi\n\
             printf 'PROMPT=%s\\nASKPASS=%s\\n' \"${{GIT_TERMINAL_PROMPT-unset}}\" \
             \"${{GIT_ASKPASS-unset}}\" > {}",
            testing::sh_quote(&seen)
        );
        let mut env = testing::fake_git(&scratch, &body);
        // The scratch environment turns prompts off itself; the user's may
        // turn them on.
        env.retain(|(key, _)| key != "GIT_TERMINAL_PROMPT");
        env.push(("GIT_TERMINAL_PROMPT".into(), "1".into()));
        env.push(("GIT_ASKPASS".into(), "/usr/libexec/scratch-askpass".into()));
        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(env, &repo);

        // The fake prints no porcelain line, so the fetch itself fails.
        let _ = repo.fetch_branch(&git, b"origin", DEVELOP, TRACKING);
        let seen = std::fs::read_to_string(&seen).expect("the fake git ran the fetch");
        assert_eq!(seen, "PROMPT=0\nASKPASS=/usr/libexec/scratch-askpass\n");
    }

    #[test]
    fn failed_fetch_names_the_remote() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-missing-remote").expect("scratch");
        let (_, work) = source_and_clone(&scratch, "work");
        let missing = scratch.root.join("missing");
        ok(git_ok(
            &scratch,
            &work,
            [
                std::ffi::OsStr::new("remote"),
                "set-url".as_ref(),
                "origin".as_ref(),
                missing.as_os_str(),
            ],
        ));

        match fetch(&scratch, &work) {
            Err(err @ Error::GitFailed { .. }) => {
                let shown = err.to_string();
                assert!(
                    shown.starts_with(
                        "git fetch --porcelain --verbose --no-tags --refmap= --end-of-options \
                         origin +refs/heads/develop:refs/remotes/origin/develop exited 128"
                    ),
                    "{shown}"
                );
            }
            other => panic!("a missing remote must be GitFailed, got {other:?}"),
        }
    }

    /// A workspace clone whose `remote.origin.fetch` also maps develop onto
    /// the local develop branch.
    fn clone_with_branch_refspec(scratch: &Scratch, name: &str) -> PathBuf {
        let (_, dir) = source_and_clone(scratch, name);
        ok(git_ok(
            scratch,
            &dir,
            [
                "config",
                "--add",
                "remote.origin.fetch",
                "+refs/heads/develop:refs/heads/develop",
            ],
        ));
        dir
    }

    #[test]
    fn fetch_moves_no_branch_through_a_configured_refspec() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-refmap").expect("scratch");
        let work = clone_with_branch_refspec(&scratch, "work");
        let control = clone_with_branch_refspec(&scratch, "control");
        let source = scratch.root.join("source");
        let local = id(&scratch, &work, "refs/heads/develop");
        ok(git_ok(
            &scratch,
            &source,
            ["commit", "-q", "--amend", "-m", "amended"],
        ));
        let amended = id(&scratch, &source, "HEAD");

        fetch(&scratch, &work).unwrap_or_else(|err| panic!("fetch_branch: {err}"));
        assert_eq!(id(&scratch, &work, "refs/heads/develop"), local);
        assert_eq!(id(&scratch, &work, "refs/remotes/origin/develop"), amended);

        let mut argv: Vec<&str> = FETCH_ARGS
            .iter()
            .copied()
            .filter(|arg| *arg != NO_REFMAP)
            .skip(1)
            .collect();
        argv.extend(["origin", "+refs/heads/develop:refs/remotes/origin/develop"]);
        let output = plain_fetch(&scratch, &control, &argv);
        assert_exited_zero("control: the fetch without --refmap=", &output);
        assert_eq!(
            id(&scratch, &control, "refs/heads/develop"),
            amended,
            "control: without --refmap= the configured refspec moves local develop"
        );
    }

    #[test]
    fn fetch_returns_the_tip_it_wrote_when_the_ref_moves_after() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-late-writer").expect("scratch");
        let (source, work) = source_and_clone(&scratch, "work");
        let before = id(&scratch, &work, "refs/remotes/origin/develop");
        let tip = commit_file(&scratch, &source, "src/x.txt", "develop\n", 2);
        let marker = scratch.root.join("moved-back");
        let hook = String::from_utf8(ok(git_ok(
            &scratch,
            &work,
            [
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                "hooks/reference-transaction",
            ],
        )))
        .expect("a UTF-8 path");
        let script = format!(
            "#!/bin/sh\n\
             [ \"$1\" = committed ] && [ ! -e {marker} ] || {{ cat >/dev/null; exit 0; }}\n\
             while read -r old new ref; do\n\
             \x20 if [ \"$ref\" = refs/remotes/origin/develop ] && [ ! -e {marker} ]; then\n\
             \x20   : > {marker}\n\
             \x20   git update-ref refs/remotes/origin/develop \"$old\" || exit 1\n\
             \x20 fi\n\
             done\n",
            marker = testing::sh_quote(&marker)
        );
        let hook = Path::new(hook.trim_end());
        ok(write(hook, script.as_bytes()));
        std::fs::set_permissions(hook, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .expect("chmod the hook");

        let fetched = fetch(&scratch, &work).unwrap_or_else(|err| panic!("fetch_branch: {err}"));
        assert!(
            marker.exists(),
            "the hook never moved the tracking ref back"
        );
        assert_eq!(
            id(&scratch, &work, "refs/remotes/origin/develop"),
            before,
            "control: a read of the ref after the fetch gives the moved-back id"
        );
        assert_eq!(fetched, tip);
    }

    #[test]
    fn fetch_returns_the_tip_when_already_up_to_date() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-up-to-date").expect("scratch");
        let (source, work) = source_and_clone(&scratch, "work");
        let tip = commit_file(&scratch, &source, "src/x.txt", "develop\n", 2);
        let first = fetch(&scratch, &work).unwrap_or_else(|err| panic!("first fetch: {err}"));
        let second = fetch(&scratch, &work).unwrap_or_else(|err| panic!("second fetch: {err}"));
        assert_eq!((first, second), (tip.clone(), tip));
    }

    #[test]
    fn parse_fetch_porcelain_refuses_a_missing_or_doubled_line() {
        let (old, new) = ("a".repeat(40), "b".repeat(40));
        let tracking = TRACKING;
        let line = |flag: char, name: &str| format!("{flag} {old} {new} {name}\n");
        let ours = |flag: char| line(flag, "refs/remotes/origin/develop");
        for flag in [' ', '+', '*', '='] {
            assert_eq!(
                parse_fetch_porcelain(ours(flag).as_bytes(), tracking),
                Ok(ObjectId::for_test(&new)),
                "flag {flag:?}"
            );
        }
        for (stdout, named) in [
            (String::new(), "no line"),
            (ours(' ').repeat(2), "two lines"),
            (ours('!'), "flag"),
            (ours('t'), "flag"),
            (ours('-'), "flag"),
            (line(' ', "refs/heads/develop"), "another ref"),
            (
                format!("  {old} xyz refs/remotes/origin/develop\n"),
                "bad id",
            ),
        ] {
            let problem = parse_fetch_porcelain(stdout.as_bytes(), tracking)
                .expect_err(&format!("{stdout:?} must be refused"));
            assert!(problem.contains(named), "{stdout:?}: {problem}");
        }
    }

    #[test]
    fn parse_fetch_porcelain_quotes_the_line_it_refuses() {
        assert_eq!(
            parse_fetch_porcelain(b"junk\n", TRACKING),
            Err("the line \"junk\" has no flag".to_owned())
        );
    }

    /// A `blocked` that finds every path blocked.
    fn everywhere(_: &[u8]) -> Result<bool, Error> {
        Ok(true)
    }

    /// A `blocked` that finds no path blocked.
    fn nowhere(_: &[u8]) -> Result<bool, Error> {
        Ok(false)
    }

    /// `collides`, panicking on its error.
    fn collides_ok(
        untracked: &[u8],
        written: &[u8],
        blocked: fn(&[u8]) -> Result<bool, Error>,
    ) -> bool {
        collides(untracked, written, blocked).unwrap_or_else(|err| panic!("collides: {err}"))
    }

    #[test]
    fn a_path_sharing_only_a_name_prefix_is_not_in_the_way() {
        assert!(!collides_ok(b"a.txt.orig", b"a.txt", everywhere));
    }

    #[test]
    fn collides_matches_a_path_under_a_listed_directory() {
        assert!(
            collides_ok(b"sub/", b"sub/x.txt", everywhere),
            "a file under sub/"
        );
        assert!(collides_ok(b"sub/", b"sub", nowhere), "sub itself");
    }

    #[test]
    fn collides_passes_a_path_a_listed_directory_does_not_hold() {
        assert!(!collides_ok(b"sub/", b"sub/new.txt", nowhere));
    }

    #[test]
    fn collides_matches_a_listed_directory_where_the_merge_writes_a_file() {
        assert!(collides_ok(b"a/sub/", b"a", nowhere));
    }

    #[test]
    fn collides_keeps_a_listed_directory_apart_from_a_sibling_prefix() {
        assert!(!collides_ok(b"sub/", b"subway.txt", everywhere));
    }

    #[test]
    fn commit_parents_refuses_a_line_for_another_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-parents-other").expect("scratch");
        let (_, work) = source_and_clone(&scratch, "work");
        let (other, parent) = ("b".repeat(40), "c".repeat(40));
        let env = printing_git(&scratch, &format!("echo '{other} {parent}'"));
        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(env, &repo);
        let commit = ObjectId::for_test(&"a".repeat(40));
        match repo.commit_parents(&git, &commit) {
            Err(Error::GitBadOutput { problem, .. }) => {
                assert!(problem.contains("does not start with"), "{problem}");
            }
            other => panic!("commit_parents: {other:?}"),
        }
    }

    #[test]
    fn merge_head_exit_1_with_output_is_git_failure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-head-exit-1").expect("scratch");
        let (_, work) = source_and_clone(&scratch, "work");
        let env = printing_git(&scratch, "echo junk; exit 1");
        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(env, &repo);
        match repo.merge_head(&git, &work) {
            Err(Error::GitFailed {
                status: Some(1), ..
            }) => {}
            other => panic!("merge_head: {other:?}"),
        }
    }

    #[test]
    fn fetch_creates_no_tag() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("fetch-no-tags").expect("scratch");
        let (source, work) = source_and_clone(&scratch, "work");
        let (_, control) = source_and_clone(&scratch, "control");
        commit_file(&scratch, &source, "src/x.txt", "develop\n", 2);
        ok(git_ok(&scratch, &source, ["tag", "scratch-tag"]));

        fetch(&scratch, &work).unwrap_or_else(|err| panic!("fetch_branch: {err}"));
        assert_eq!(ok(git_ok(&scratch, &work, ["tag", "-l"])), b"");

        let output = plain_fetch(
            &scratch,
            &control,
            &["origin", "+refs/heads/develop:refs/remotes/origin/develop"],
        );
        assert_exited_zero("control: a plain fetch", &output);
        assert_eq!(
            ok(git_ok(&scratch, &control, ["tag", "-l"])),
            b"scratch-tag\n",
            "control: a plain fetch auto-follows the tag"
        );
    }

    /// Workspace clones `names` of one source, whose develop then changes
    /// src/x.txt; each clone has fetched it. Returns the clones and the tip.
    fn diverged(scratch: &Scratch, names: &[&str]) -> (Vec<PathBuf>, ObjectId) {
        let clones: Vec<PathBuf> = names
            .iter()
            .map(|name| source_and_clone(scratch, name).1)
            .collect();
        let tip = commit_file(
            scratch,
            &scratch.root.join("source"),
            "src/x.txt",
            "develop\n",
            2,
        );
        for dir in &clones {
            ok(git_ok(scratch, dir, ["fetch", "-q", "origin"]));
        }
        (clones, tip)
    }

    /// Sets `key` to `value` in `dir`'s repository config.
    fn config(scratch: &Scratch, dir: &Path, key: &str, value: &str) {
        ok(git_ok(scratch, dir, ["config", key, value]));
    }

    /// `merge_in(dir, workspace/dev, MESSAGE, tip)` with `env` as the
    /// snapshot and `dir` as wsx's own worktree.
    fn merge_with(env: Env, dir: &Path, tip: &ObjectId) -> std::process::Output {
        let repo = Repo::discover(dir).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(env, &repo);
        repo.merge_in(&git, dir, WORKSPACE, MESSAGE.as_bytes(), tip)
            .unwrap_or_else(|err| panic!("merge_in: {err}"))
    }

    /// `merge_with` the scratch environment, which must exit 0.
    fn merge(scratch: &Scratch, dir: &Path, tip: &ObjectId) {
        let output = merge_with(scratch.env.clone(), dir, tip);
        assert_exited_zero("merge_in", &output);
    }

    /// src/x.txt in HEAD's tree in `dir`.
    fn merged_file(scratch: &Scratch, dir: &Path) -> String {
        String::from_utf8(ok(git_ok(scratch, dir, ["show", "HEAD:src/x.txt"]))).expect("UTF-8")
    }

    /// git's own merge of `tip` in `dir` with `args` before `-m <MESSAGE>
    /// <tip>`, under `env`; must exit 0.
    fn plain_merge(env: &Env, dir: &Path, args: &[&str], tip: &ObjectId) {
        let tip = tip.to_string();
        let mut argv: Vec<&str> = args.to_vec();
        argv.extend(["-m", MESSAGE, &tip]);
        let output = ok(testing::git_in_env(env, dir, &argv));
        assert_exited_zero("control: git merge", &output);
    }

    #[test]
    fn merge_tree_returns_the_clean_merge_tree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("automatic-clean-merge").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work"]);
        let work = &clones[0];
        let first = id(&scratch, work, "HEAD");
        let (repo, git) = open(&scratch, work);
        let automatic = repo.merge_tree(&git, &first, &tip).unwrap();
        assert!(automatic.conflicted_paths.is_empty());
        assert_eq!(id(&scratch, work, "HEAD"), first);
        merge(&scratch, work, &tip);
        let actual = id(&scratch, work, "HEAD^{tree}");
        assert_eq!(automatic.tree, actual);
        assert!(
            repo.differing_tree_paths(&git, &automatic.tree, &actual)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn merge_tree_preserves_a_conflicted_path_with_a_newline() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("automatic-conflicted-merge").expect("scratch");
        let (source, work) = source_and_clone(&scratch, "work");
        let path = "src/line\nbreak.txt";
        let first = commit_file(&scratch, &work, path, "first\n", 2);
        let second = commit_file(&scratch, &source, path, "second\n", 3);
        ok(git_ok(&scratch, &work, ["fetch", "--quiet", "origin"]));
        let (repo, git) = open(&scratch, &work);
        let automatic = repo.merge_tree(&git, &first, &second).unwrap();
        assert_eq!(automatic.conflicted_paths, vec![path.as_bytes().to_vec()]);
        assert!(
            repo.differing_tree_paths(&git, &automatic.tree, &second)
                .unwrap()
                .contains(&path.as_bytes().to_vec())
        );
        assert_eq!(id(&scratch, &work, "HEAD"), first);
    }

    #[test]
    fn commit_parents_lists_parents_in_order() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-parents").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work"]);
        let work = &clones[0];
        let previous = id(&scratch, work, "HEAD");
        merge(&scratch, work, &tip);
        let (repo, git) = open(&scratch, work);
        let parents_of = |commit: &ObjectId| {
            repo.commit_parents(&git, commit)
                .unwrap_or_else(|err| panic!("commit_parents {commit}: {err}"))
        };
        let merged = id(&scratch, work, "HEAD");
        assert_eq!(parents_of(&merged), parents(&scratch, work), "git log %P");
        assert_eq!(parents_of(&merged), vec![previous, tip]);
        let root = String::from_utf8(ok(git_ok(
            &scratch,
            work,
            ["rev-list", "--max-parents=0", "HEAD"],
        )))
        .expect("hex");
        let root = id(&scratch, work, root.trim_end());
        assert_eq!(parents_of(&root), Vec::<ObjectId>::new(), "a root commit");
    }

    #[test]
    fn merge_message_is_exact_under_merge_log() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-log").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work"]);
        config(&scratch, &clones[0], "merge.log", "true");
        merge(&scratch, &clones[0], &tip);
        assert_eq!(message(&scratch, &clones[0]), format!("{MESSAGE}\n"));
    }

    #[test]
    fn merge_is_real_under_merge_ff_only() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-ff-only").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work"]);
        let previous = id(&scratch, &clones[0], "HEAD");
        config(&scratch, &clones[0], "merge.ff", "only");
        merge(&scratch, &clones[0], &tip);
        assert_eq!(parents(&scratch, &clones[0]), vec![previous, tip]);
    }

    #[test]
    fn merge_commits_under_squash_merge_options() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-squash").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work"]);
        let previous = id(&scratch, &clones[0], "HEAD");
        config(
            &scratch,
            &clones[0],
            "branch.workspace/dev.mergeOptions",
            "--squash",
        );
        merge(&scratch, &clones[0], &tip);
        assert_eq!(parents(&scratch, &clones[0]), vec![previous, tip]);
    }

    /// D-09's flags, as the decision lists them.
    const D09_FLAGS: &str =
        "--no-edit --no-ff --no-log --no-squash --commit --no-autostash --strategy=ort";

    /// The D-09 flags `args` lacks.
    fn missing_flags(args: &[&str]) -> Vec<&'static str> {
        D09_FLAGS
            .split(' ')
            .filter(|flag| !args.contains(flag))
            .collect()
    }

    #[test]
    fn merge_args_pin_the_flags() {
        assert_eq!(MERGE_ARGS[0], "merge");
        assert_eq!(missing_flags(&MERGE_ARGS), Vec::<&str>::new());
        let without: Vec<&str> = MERGE_ARGS
            .iter()
            .copied()
            .filter(|arg| *arg != "--no-log")
            .collect();
        assert_eq!(missing_flags(&without), vec!["--no-log"], "control");
    }

    #[test]
    fn merge_keeps_the_integration_changes_under_ours_merge_options() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-options-ours").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work", "control"]);
        for dir in &clones {
            config(
                &scratch,
                dir,
                "branch.workspace/dev.mergeOptions",
                "-s ours",
            );
        }
        merge(&scratch, &clones[0], &tip);
        assert_eq!(merged_file(&scratch, &clones[0]), "develop\n");

        plain_merge(&scratch.env, &clones[1], &MERGE_ARGS, &tip);
        assert_eq!(
            merged_file(&scratch, &clones[1]),
            "base\n",
            "control: the configured strategy beats the argv's"
        );
    }

    #[test]
    fn merge_keeps_the_integration_changes_under_pull_twohead_ours() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-twohead-ours").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work", "control"]);
        for dir in &clones {
            config(&scratch, dir, "pull.twohead", "ours");
        }
        merge(&scratch, &clones[0], &tip);
        assert_eq!(merged_file(&scratch, &clones[0]), "develop\n");

        plain_merge(
            &scratch.env,
            &clones[1],
            &["merge", "--no-edit", "--no-ff"],
            &tip,
        );
        assert_eq!(
            merged_file(&scratch, &clones[1]),
            "base\n",
            "control: pull.twohead=ours drops develop's change"
        );
    }

    /// A fake git that answers the version check, runs the real git for
    /// `rev-parse --local-env-vars`, and otherwise prints `script`'s output.
    fn printing_git(scratch: &Scratch, script: &str) -> Env {
        let body = format!(
            "case \"$*\" in\n\
             --version) echo 'git version 2.55.0'; exit 0;;\n\
             'rev-parse --local-env-vars') exec {} \"$@\";;\n\
             esac\n{script}",
            testing::sh_quote(&testing::real_git())
        );
        testing::fake_git(scratch, &body)
    }

    /// The stdout of `merge_in` aimed at `target` through `env`, with
    /// `own` as wsx's own worktree.
    fn printed(env: Env, own: &Path, target: &Path) -> String {
        let repo = Repo::discover(own).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::new(env).with_own_worktree(own.to_path_buf());
        let tip = ObjectId::for_test(&"a".repeat(40));
        let output = repo
            .merge_in(&git, target, WORKSPACE, MESSAGE.as_bytes(), &tip)
            .unwrap_or_else(|err| panic!("merge_in: {err}"));
        String::from_utf8(output.stdout).expect("UTF-8")
    }

    #[test]
    fn merge_override_keeps_inherited_config_entries() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-config-count").expect("scratch");
        let (_, work) = source_and_clone(&scratch, "work");
        let mut env = printing_git(
            &scratch,
            "printf 'COUNT=%s\\nKEY_0=%s\\nKEY_1=%s\\nVALUE_1=%s\\n' \"$GIT_CONFIG_COUNT\" \
             \"$GIT_CONFIG_KEY_0\" \"$GIT_CONFIG_KEY_1\" \"${GIT_CONFIG_VALUE_1-unset}\"",
        );
        env.extend([
            ("GIT_CONFIG_COUNT".into(), "1".into()),
            ("GIT_CONFIG_KEY_0".into(), "user.name".into()),
            ("GIT_CONFIG_VALUE_0".into(), "scratch".into()),
        ]);
        assert_eq!(
            printed(env, &work, &work),
            "COUNT=2\nKEY_0=user.name\nKEY_1=branch.workspace/dev.mergeOptions\nVALUE_1=\n"
        );
    }

    #[test]
    fn merge_keeps_the_integration_changes_under_inherited_config_parameters() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-config-parameters").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work", "control"]);
        let mut env = scratch.env.clone();
        env.push((
            "GIT_CONFIG_PARAMETERS".into(),
            "'branch.workspace/dev.mergeOptions'='-s ours'".into(),
        ));
        let output = merge_with(env.clone(), &clones[0], &tip);
        assert_exited_zero("merge_in", &output);
        assert_eq!(merged_file(&scratch, &clones[0]), "develop\n");

        env.extend([
            ("GIT_CONFIG_COUNT".into(), "1".into()),
            (
                "GIT_CONFIG_KEY_0".into(),
                "branch.workspace/dev.mergeOptions".into(),
            ),
            ("GIT_CONFIG_VALUE_0".into(), "".into()),
        ]);
        plain_merge(&env, &clones[1], &MERGE_ARGS, &tip);
        assert_eq!(
            merged_file(&scratch, &clones[1]),
            "base\n",
            "control: GIT_CONFIG_PARAMETERS beats an emptied GIT_CONFIG_COUNT entry"
        );
    }

    #[test]
    fn merge_override_appends_to_inherited_config_parameters() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-append-parameters").expect("scratch");
        let (_, work) = source_and_clone(&scratch, "work");
        let (_, sibling) = source_and_clone(&scratch, "sibling");
        let env = printing_git(&scratch, "printf '%s' \"${GIT_CONFIG_PARAMETERS-unset}\"");
        let entry = "'branch.workspace/dev.mergeOptions'=''";
        let mut inherited = env.clone();
        inherited.push((
            "GIT_CONFIG_PARAMETERS".into(),
            "'user.name'='scratch'".into(),
        ));

        assert_eq!(
            printed(inherited.clone(), &work, &work),
            format!("'user.name'='scratch' {entry}")
        );
        assert_eq!(printed(env, &work, &work), entry);
        assert_eq!(printed(inherited, &work, &sibling), entry);
    }

    #[test]
    fn config_parameter_entry_is_read_back_by_git() {
        let scratch = Scratch::new("config-parameter-entry").expect("scratch");
        let branch = "it's!x";
        ok(git_ok(
            &scratch,
            &scratch.root,
            ["check-ref-format", "--branch", branch],
        ));
        let key = format!("branch.{branch}.mergeOptions");
        let entry = config_parameter_entry(key.as_bytes());
        assert_eq!(entry, br"'branch.it'\''s'\!'x.mergeOptions'=''");

        let mut parameters = b"'user.name'='scratch' ".to_vec();
        parameters.extend(&entry);
        let mut env = scratch.env.clone();
        env.push((
            "GIT_CONFIG_PARAMETERS".into(),
            std::os::unix::ffi::OsStringExt::from_vec(parameters),
        ));
        let output = ok(testing::git_in_env(
            &env,
            &scratch.root,
            ["config", "--get", &key],
        ));
        assert_exited_zero("git config --get", &output);
        assert_eq!(output.stdout, b"\n");
    }

    #[test]
    fn merge_in_sibling_ignores_hook_git_dir() {
        if testing::rerun_scrubbed() {
            return;
        }
        let subject = |scratch: &Scratch, dir: &Path| {
            String::from_utf8(ok(git_ok(scratch, dir, ["log", "-1", "--format=%s"])))
                .expect("UTF-8")
        };
        for leak in [false, true] {
            let scratch = Scratch::new("merge-hook-env").expect("scratch");
            let worktrees = ok(testing::linked_worktrees(&scratch));
            let tip = commit_file(&scratch, &worktrees.wt2, "c.txt", "c\n", 1);
            let wt1_git_dir = worktrees.main.join(".git/worktrees/wt1");
            let mut env = scratch.env.clone();
            env.push(("GIT_DIR".into(), wt1_git_dir.clone().into()));
            env.push(("GIT_INDEX_FILE".into(), wt1_git_dir.join("index").into()));
            let repo = Repo::discover(&worktrees.main).unwrap_or_else(|err| panic!("{err}"));
            let git = Git::new(env).with_own_worktree(worktrees.wt1.clone());
            let git = if leak {
                git.with_removal_disabled()
            } else {
                git
            };

            let output = repo
                .merge_in(&git, &worktrees.main, b"main", MESSAGE.as_bytes(), &tip)
                .unwrap_or_else(|err| panic!("merge_in: {err}"));
            assert_exited_zero("merge_in", &output);
            let (landed, spared) = if leak {
                (&worktrees.wt1, &worktrees.main)
            } else {
                (&worktrees.main, &worktrees.wt1)
            };
            assert_eq!(
                subject(&scratch, landed),
                format!("{MESSAGE}\n"),
                "leak {leak}"
            );
            assert_eq!(subject(&scratch, spared), "base\n", "leak {leak}");
        }
    }

    #[test]
    fn merge_is_given_an_id_not_a_name() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-by-id").expect("scratch");
        let (clones, tip) = diverged(&scratch, &["work"]);
        let work = &clones[0];
        ok(git_ok(&scratch, work, ["checkout", "-q", "-b", "side"]));
        commit_file(&scratch, work, "side.txt", "side\n", 3);
        ok(git_ok(&scratch, work, ["checkout", "-q", "workspace/dev"]));
        ok(git_ok(&scratch, work, ["branch", "origin/develop", "side"]));
        let tracking = id(&scratch, work, "refs/remotes/origin/develop");
        assert_eq!(tracking, tip);

        merge(&scratch, work, &tracking);
        assert_eq!(parents(&scratch, work)[1], tracking);
    }

    /// `<root>/conflict` on `main`, where `path` was committed as `base`,
    /// then changed to `side` on the branch `side` and to `main` on `main`,
    /// so merging `side` conflicts on `path`. Returns the directory
    /// (canonical), `side`'s tip and `main`'s tip.
    fn conflicting(scratch: &Scratch, path: &[u8]) -> (PathBuf, ObjectId, ObjectId) {
        use std::os::unix::ffi::OsStrExt;
        let dir = scratch.root.join("conflict");
        std::fs::create_dir_all(&dir).expect("create the conflict repository");
        ok(git_ok(scratch, &dir, ["init", "-q", "-b", "main"]));
        let file = dir.join(std::ffi::OsStr::from_bytes(path));
        ok(write(&file, b"base\n"));
        ok(commit_all(scratch, &dir, "base", T0));
        ok(git_ok(scratch, &dir, ["switch", "-q", "-c", "side"]));
        ok(write(&file, b"side\n"));
        ok(commit_all(scratch, &dir, "side", T0 + TICK));
        let side = id(scratch, &dir, "HEAD");
        ok(git_ok(scratch, &dir, ["switch", "-q", "main"]));
        ok(write(&file, b"main\n"));
        ok(commit_all(scratch, &dir, "main", T0 + 2 * TICK));
        let main = id(scratch, &dir, "HEAD");
        let dir = dir
            .canonicalize()
            .expect("canonicalize the conflict repository");
        (dir, side, main)
    }

    /// `merge_in` of `tip` into `main` in `dir`, failing unless git exits 1
    /// (the conflict).
    fn conflicted_merge(repo: &Repo, git: &Git, dir: &Path, tip: &ObjectId) {
        let output = repo
            .merge_in(git, dir, b"main", b"chore: sync side into main", tip)
            .unwrap_or_else(|err| panic!("merge_in: {err}"));
        assert_eq!(
            output.status.code(),
            Some(1),
            "{}",
            testing::failed_run("merge_in", &output)
        );
    }

    #[test]
    fn conflict_paths_are_raw_bytes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("unmerged-raw").expect("scratch");
        let path: &[u8] = b"odd\nna\xffme";
        let (dir, side, _) = conflicting(&scratch, path);
        let (repo, git) = open(&scratch, &dir);
        conflicted_merge(&repo, &git, &dir, &side);
        assert_eq!(
            repo.unmerged_paths(&git, &dir)
                .unwrap_or_else(|err| panic!("unmerged_paths: {err}")),
            vec![path.to_vec()]
        );
    }

    #[test]
    fn merge_abort_restores_a_clean_worktree() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-abort").expect("scratch");
        let (dir, side, main) = conflicting(&scratch, b"a.txt");
        ok(write(&dir.join("scratch.txt"), b"scratch\n"));
        let (repo, git) = open(&scratch, &dir);
        conflicted_merge(&repo, &git, &dir, &side);
        repo.merge_abort(&git, &dir)
            .unwrap_or_else(|err| panic!("merge_abort: {err}"));
        assert_eq!(
            repo.pending_operation(&git, &dir)
                .unwrap_or_else(|err| panic!("pending_operation: {err}")),
            None
        );
        assert_eq!(
            repo.unmerged_paths(&git, &dir)
                .unwrap_or_else(|err| panic!("unmerged_paths: {err}")),
            Vec::<Vec<u8>>::new()
        );
        assert_eq!(id(&scratch, &dir, "HEAD"), main);
        assert_eq!(
            std::fs::read(dir.join("scratch.txt")).expect("read scratch.txt"),
            b"scratch\n"
        );
    }

    #[test]
    fn merge_head_names_the_merge_in_progress() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-head").expect("scratch");
        let (dir, side, _) = conflicting(&scratch, b"a.txt");
        let (repo, git) = open(&scratch, &dir);
        let read = |what: &str| {
            repo.merge_head(&git, &dir)
                .unwrap_or_else(|err| panic!("merge_head {what}: {err}"))
        };
        assert_eq!(read("before the merge"), None);
        conflicted_merge(&repo, &git, &dir, &side);
        assert_eq!(read("after the merge"), Some(side));
    }

    /// A repository `<root>/sides` on `main` whose base commit holds `base`;
    /// the branch `theirs` from it commits what `change_theirs` staged, and
    /// `main` then commits the tracked changes `change_ours` makes, or
    /// nothing when it is `None`. `main` is checked out. Returns (dir, ours,
    /// theirs).
    fn sides(
        scratch: &Scratch,
        base: &[(&str, &str)],
        change_theirs: impl FnOnce(&Path),
        change_ours: Option<&dyn Fn(&Path)>,
    ) -> (PathBuf, ObjectId, ObjectId) {
        let dir = scratch.root.join("sides");
        std::fs::create_dir_all(&dir).expect("create the sides repository");
        ok(git_ok(scratch, &dir, ["init", "-q", "-b", "main"]));
        for (path, content) in base {
            ok(write(&dir.join(path), content.as_bytes()));
        }
        ok(commit_all(scratch, &dir, "base", T0));
        ok(git_ok(scratch, &dir, ["switch", "-q", "-c", "theirs"]));
        change_theirs(&dir);
        ok(git_ok(scratch, &dir, ["commit", "-q", "-m", "theirs"]));
        let theirs = id(scratch, &dir, "HEAD");
        ok(git_ok(scratch, &dir, ["switch", "-q", "main"]));
        if let Some(change) = change_ours {
            change(&dir);
            ok(git_ok(scratch, &dir, ["commit", "-q", "-a", "-m", "ours"]));
        }
        let ours = id(scratch, &dir, "HEAD");
        let dir = dir
            .canonicalize()
            .expect("canonicalize the sides repository");
        (dir, ours, theirs)
    }

    /// A `change_theirs` that writes and stages each of `files`.
    fn adds<'a>(scratch: &'a Scratch, files: &'static [&'static str]) -> impl FnOnce(&Path) + 'a {
        move |dir: &Path| {
            for path in files {
                ok(write(&dir.join(path), b"theirs\n"));
                ok(git_ok(scratch, dir, ["add", path]));
            }
        }
    }

    /// `untracked_overwrites` of `theirs` into `ours` in `dir`.
    fn in_the_way(
        scratch: &Scratch,
        dir: &Path,
        ours: &ObjectId,
        theirs: &ObjectId,
    ) -> Vec<Vec<u8>> {
        let (repo, git) = open(scratch, dir);
        repo.untracked_overwrites(&git, dir, ours, theirs)
            .unwrap_or_else(|err| panic!("untracked_overwrites: {err}"))
    }

    #[test]
    fn untracked_overwrites_lists_the_path_in_the_way() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-in-the-way").expect("scratch");
        let (dir, ours, theirs) = sides(
            &scratch,
            &[("a.txt", "a\n")],
            adds(&scratch, &["b.txt"]),
            None,
        );
        ok(write(&dir.join("b.txt"), b"mine\n"));
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            vec![b"b.txt".to_vec()]
        );
    }

    #[test]
    fn untracked_overwrites_skips_an_ignored_file() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-ignored").expect("scratch");
        let (dir, ours, theirs) = sides(
            &scratch,
            &[("a.txt", "a\n")],
            adds(&scratch, &["b.txt"]),
            None,
        );
        ok(write(&dir.join(".git/info/exclude"), b"b.txt\n"));
        ok(write(&dir.join("b.txt"), b"mine\n"));
        let ignored = testing::git(&scratch, &dir, ["check-ignore", "-q", "b.txt"]);
        assert_eq!(ok(ignored).status.code(), Some(0), "b.txt is not ignored");
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            Vec::<Vec<u8>>::new()
        );
    }

    #[test]
    fn untracked_overwrites_lists_a_file_where_the_merge_needs_a_directory() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-needs-dir").expect("scratch");
        let (dir, ours, theirs) = sides(
            &scratch,
            &[("a.txt", "a\n")],
            adds(&scratch, &["d/x.txt"]),
            None,
        );
        ok(write(&dir.join("d"), b"mine\n"));
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            vec![b"d".to_vec()]
        );
    }

    #[test]
    fn untracked_overwrites_lists_a_file_under_a_directory_the_merge_replaces() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-under-file").expect("scratch");
        let (dir, ours, theirs) =
            sides(&scratch, &[("a.txt", "a\n")], adds(&scratch, &["e"]), None);
        ok(write(&dir.join("e/y.txt"), b"mine\n"));
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            vec![b"e/y.txt".to_vec()]
        );
    }

    #[test]
    fn untracked_overwrites_ignores_a_path_the_merge_keeps_deleted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-kept-deleted").expect("scratch");
        let delete_p = |dir: &Path| {
            std::fs::remove_file(dir.join("p.txt")).expect("remove p.txt");
        };
        let (dir, ours, theirs) = sides(
            &scratch,
            &[("a.txt", "a\n"), ("p.txt", "p\n")],
            adds(&scratch, &["q.txt"]),
            Some(&delete_p),
        );
        ok(write(&dir.join("p.txt"), b"mine\n"));
        let two_tree = ok(git_ok(
            &scratch,
            &dir,
            [
                "diff",
                "--name-only",
                &ours.to_string(),
                &theirs.to_string(),
            ],
        ));
        assert_eq!(two_tree, b"p.txt\nq.txt\n", "the 2-tree diff of the tips");
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            Vec::<Vec<u8>>::new()
        );
    }

    #[test]
    fn untracked_overwrites_lists_a_file_where_the_merge_adds_a_submodule() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-submodule").expect("scratch");
        let add_gitlink = |dir: &Path| {
            let base = id(&scratch, dir, "HEAD");
            ok(git_ok(
                &scratch,
                dir,
                [
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    &format!("160000,{base},sub"),
                ],
            ));
        };
        let (dir, ours, theirs) = sides(&scratch, &[("a.txt", "a\n")], add_gitlink, None);
        ok(git_ok(
            &scratch,
            &dir,
            ["config", "--local", "diff.ignoreSubmodules", "all"],
        ));
        if dir.join("sub").is_dir() {
            std::fs::remove_dir(dir.join("sub")).expect("remove the empty sub directory");
        }
        ok(write(&dir.join("sub"), b"mine\n"));
        let merged = ok(git_ok(
            &scratch,
            &dir,
            [
                "merge-tree",
                "--write-tree",
                &ours.to_string(),
                &theirs.to_string(),
            ],
        ));
        let tree = String::from_utf8(merged).expect("hex");
        let tree = tree.lines().next().expect("merge-tree prints the tree");
        let porcelain = ok(git_ok(
            &scratch,
            &dir,
            ["diff", "--name-only", &ours.to_string(), tree],
        ));
        assert_eq!(
            porcelain, b"",
            "porcelain git diff under diff.ignoreSubmodules=all"
        );
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            vec![b"sub".to_vec()]
        );
    }

    /// A merge adding `sub/x.txt`, with `nested`/`file` = `mine` in an
    /// untracked repository `nested` that git lists as `<nested>/`. Returns
    /// (dir, ours, theirs).
    fn nested_repository(
        scratch: &Scratch,
        nested: &str,
        file: &str,
    ) -> (PathBuf, ObjectId, ObjectId) {
        let (dir, ours, theirs) = sides(
            scratch,
            &[("a.txt", "a\n")],
            adds(scratch, &["sub/x.txt"]),
            None,
        );
        ok(write(&dir.join(nested).join(file), b"mine\n"));
        ok(git_ok(scratch, &dir, ["init", "-q", nested]));
        let listed = ok(git_ok(
            scratch,
            &dir,
            ["ls-files", "--others", "--exclude-standard", "-z"],
        ));
        assert_eq!(
            listed,
            format!("{nested}/\0").into_bytes(),
            "fixture: git lists the nested repository as one entry"
        );
        (dir, ours, theirs)
    }

    #[test]
    fn untracked_overwrites_lists_a_nested_repository_in_the_way() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-nested-in-the-way").expect("scratch");
        let (dir, ours, theirs) = nested_repository(&scratch, "sub", "x.txt");
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            vec![b"sub/".to_vec()]
        );
    }

    #[test]
    fn untracked_overwrites_skips_an_ignored_symlink_inside_a_nested_repository() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-nested-ignored-symlink").expect("scratch");
        let (dir, ours, theirs) = sides(
            &scratch,
            &[("a.txt", "a\n")],
            adds(&scratch, &["sub/dir/f", "block"]),
            None,
        );
        ok(write(&dir.join("block"), b"mine\n"));
        ok(git_ok(&scratch, &dir, ["init", "-q", "sub"]));
        std::os::unix::fs::symlink("nowhere", dir.join("sub/dir")).expect("symlink sub/dir");
        ok(write(&dir.join(".git/info/exclude"), b"/sub/dir\n"));
        let listed = ok(git_ok(
            &scratch,
            &dir,
            ["ls-files", "--others", "--exclude-standard", "-z"],
        ));
        assert_eq!(listed, b"block\0sub/\0".to_vec(), "fixture: untracked");
        let ignored = testing::git(&scratch, &dir, ["check-ignore", "-q", "--", "sub/dir"]);
        assert_eq!(ok(ignored).status.code(), Some(0), "sub/dir is not ignored");
        let paths: Vec<String> = in_the_way(&scratch, &dir, &ours, &theirs)
            .iter()
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect();
        assert_eq!(paths, ["block"]);
    }

    #[test]
    fn untracked_overwrites_skips_a_nested_repository_out_of_the_way() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("untracked-nested-out-of-the-way").expect("scratch");
        let (dir, ours, theirs) = nested_repository(&scratch, "other", "y.txt");
        assert_eq!(
            in_the_way(&scratch, &dir, &ours, &theirs),
            Vec::<Vec<u8>>::new()
        );
    }

    #[test]
    fn newest_sync_merge_takes_the_newest_exact_subject() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("newest-sync-merge").expect("scratch");
        ok(git_ok(
            &scratch,
            &scratch.root,
            ["init", "-q", "-b", "main", "repo"],
        ));
        let dir = scratch
            .root
            .join("repo")
            .canonicalize()
            .expect("canonicalize");
        let base = commit_file(&scratch, &dir, "f", "base\n", 0);
        ok(git_ok(&scratch, &dir, ["switch", "-q", "-c", "x"]));
        let x = commit_file(&scratch, &dir, "x.txt", "x\n", 1);
        ok(git_ok(&scratch, &dir, ["switch", "-q", "-c", "y", "main"]));
        commit_file(&scratch, &dir, "y.txt", "y\n", 2);
        ok(git_ok(&scratch, &dir, ["switch", "-q", "-c", "w", "main"]));
        ok(git_ok(
            &scratch,
            &dir,
            ["merge", "-q", "--no-ff", "-m", MESSAGE, "x"],
        ));
        let sync_merge = id(&scratch, &dir, "HEAD");
        let by_hand = format!("{MESSAGE} (by hand)");
        ok(git_ok(
            &scratch,
            &dir,
            ["merge", "-q", "--no-ff", "-m", &by_hand, "y"],
        ));
        let (repo, git) = open(&scratch, &dir);
        let newest = |record: &ObjectId, message: &str| {
            repo.newest_sync_merge(&git, b"refs/heads/w", record, None, message.as_bytes())
                .unwrap_or_else(|err| panic!("newest_sync_merge: {err}"))
        };
        assert_eq!(newest(&base, MESSAGE), Some(x), "the exact subject");
        assert_eq!(
            newest(&base, "chore: sync main into workspace/dev"),
            None,
            "control: another message"
        );
        assert_eq!(
            newest(&sync_merge, MESSAGE),
            None,
            "control: the record is the sync merge itself"
        );
    }

    // ------------------------------------------- D-05 trial pick controls

    /// `a` in `P`: ten lines, so an upstream rename of the changed file stays
    /// similar enough for Git's rename detection to follow it.
    const TRIAL_A: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";
    /// `a` after `C` changes its fifth line.
    const TRIAL_A_C: &str = "1\n2\n3\n4\nfive\n6\n7\n8\n9\n10\n";
    /// `a` after upstream edits the line `C` changed further.
    const TRIAL_A_EDITED: &str = "1\n2\n3\n4\nFIVE\n6\n7\n8\n9\n10\n";

    /// Makes `C`'s change in `dir` (line 5 of `a`, adds `n`, deletes
    /// `del`) and commits it at `T0 + step * TICK`.
    fn trial_change(scratch: &Scratch, dir: &Path, step: i64) {
        ok(write(&dir.join("a"), TRIAL_A_C.as_bytes()));
        ok(write(&dir.join("n"), b"n\n"));
        std::fs::remove_file(dir.join("del")).expect("remove del");
        ok(commit_all(
            scratch,
            dir,
            &format!("commit {step}"),
            T0 + step * TICK,
        ));
    }

    /// The trial of research Pattern 4's controls: `P` holds `a` and `del`,
    /// `C` on `P` makes `trial_change`, and `build` makes the base on `P`.
    /// Returns `trial_pick(base, C, P)`'s conflicted paths, the paths
    /// differing between the base and the trial tree, and `trial_lands`'s
    /// verdict on them with no personal path.
    fn trial(
        name: &str,
        build: impl FnOnce(&Scratch, &Path),
    ) -> (Vec<Vec<u8>>, Vec<Vec<u8>>, bool) {
        let scratch = Scratch::new(name).expect("scratch");
        ok(git_ok(
            &scratch,
            &scratch.root,
            ["init", "-q", "-b", "main", "repo"],
        ));
        let dir = scratch
            .root
            .join("repo")
            .canonicalize()
            .expect("canonicalize");
        ok(write(&dir.join("a"), TRIAL_A.as_bytes()));
        ok(write(&dir.join("del"), b"del\n"));
        ok(commit_all(&scratch, &dir, "P", T0));
        let parent = id(&scratch, &dir, "HEAD");
        ok(git_ok(&scratch, &dir, ["checkout", "-q", "-b", "base"]));
        build(&scratch, &dir);
        let base = id(&scratch, &dir, "HEAD");
        ok(git_ok(
            &scratch,
            &dir,
            ["checkout", "-q", "-b", "c", &parent.to_string()],
        ));
        trial_change(&scratch, &dir, 9);
        let commit = id(&scratch, &dir, "HEAD");
        let (repo, git) = open(&scratch, &dir);
        let merge = repo
            .trial_pick(&git, &base, &commit, &parent)
            .unwrap_or_else(|err| panic!("trial_pick: {err}"));
        let differing = repo
            .differing_tree_paths(&git, &base, &merge.tree)
            .unwrap_or_else(|err| panic!("differing_tree_paths: {err}"));
        let lands = trial_lands(&merge.conflicted_paths, &differing, |_| false);
        (merge.conflicted_paths, differing, lands)
    }

    fn paths(names: &[&str]) -> Vec<Vec<u8>> {
        names.iter().map(|name| name.as_bytes().to_vec()).collect()
    }

    #[test]
    fn trial_pick_identical_landed_change_is_accounted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (conflicted, differing, lands) = trial("trial-identical", |scratch, dir| {
            trial_change(scratch, dir, 1);
        });
        assert_eq!(conflicted, paths(&[]));
        assert_eq!(differing, paths(&[]));
        assert!(lands);
    }

    /// The control patch ids fail (D-05): `git cherry` calls this change
    /// landed, and only the tree comparison sees it is gone.
    #[test]
    fn trial_pick_reverted_change_is_a_gap() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (conflicted, differing, lands) = trial("trial-reverted", |scratch, dir| {
            trial_change(scratch, dir, 1);
            ok(write(&dir.join("a"), TRIAL_A.as_bytes()));
            ok(write(&dir.join("del"), b"del\n"));
            std::fs::remove_file(dir.join("n")).expect("remove n");
            ok(commit_all(scratch, dir, "revert", T0 + 2 * TICK));
        });
        assert_eq!(conflicted, paths(&[]), "the revert replays cleanly");
        assert!(!differing.is_empty(), "only the tree comparison sees it");
        assert_eq!(differing, paths(&["a", "del", "n"]));
        assert!(!lands);
    }

    #[test]
    fn trial_pick_partial_change_is_a_gap() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (conflicted, differing, lands) = trial("trial-partial", |scratch, dir| {
            ok(write(&dir.join("a"), TRIAL_A_C.as_bytes()));
            ok(commit_all(scratch, dir, "part", T0 + TICK));
        });
        assert_eq!(conflicted, paths(&[]));
        assert_eq!(differing, paths(&["del", "n"]));
        assert!(!lands);
    }

    #[test]
    fn trial_pick_superseded_change_is_a_gap() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (conflicted, _, lands) = trial("trial-superseded", |scratch, dir| {
            trial_change(scratch, dir, 1);
            ok(write(&dir.join("a"), TRIAL_A_EDITED.as_bytes()));
            ok(commit_all(scratch, dir, "edit", T0 + 2 * TICK));
        });
        assert_eq!(conflicted, paths(&["a"]));
        assert!(!lands);
    }

    /// `-X no-renames` (T-10-27): with Git's default rename detection the
    /// change follows `a` to `a2` and the trial reads clean and unchanged.
    #[test]
    fn trial_pick_upstream_rename_is_a_gap_without_rename_detection() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (conflicted, _, lands) = trial("trial-rename", |scratch, dir| {
            trial_change(scratch, dir, 1);
            ok(git_ok(scratch, dir, ["mv", "a", "a2"]));
            ok(commit_all(scratch, dir, "rename", T0 + 2 * TICK));
        });
        assert_eq!(conflicted, paths(&["a"]), "a modify/delete conflict");
        assert!(!lands);
    }

    #[test]
    fn trial_pick_landed_with_unrelated_upstream_work_is_accounted() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (conflicted, differing, lands) = trial("trial-unrelated", |scratch, dir| {
            trial_change(scratch, dir, 1);
            ok(write(&dir.join("u"), b"u\n"));
            ok(commit_all(scratch, dir, "unrelated", T0 + 2 * TICK));
        });
        assert_eq!(conflicted, paths(&[]));
        assert_eq!(differing, paths(&[]));
        assert!(lands);
    }
}
