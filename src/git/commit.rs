//! The git children of the manifest commit (D-14, D-26): staging one new
//! path, committing what is staged or only that path, undoing the staging of
//! a path, and looking a path up in the index. Each is one `git` child run
//! in the worktree it is given, so no command module builds a git argv.
//!
//! Every path follows `--` under `--literal-pathspecs`, so a glob or a
//! pathspec magic word names a file of that name and nothing else. A
//! message goes to `git commit -F -` on stdin, never in argv. The commits go
//! through the git binary with no hook- or signing-skipping flag, so the
//! user's hooks and signing apply; a rejected commit is `Error::GitFailed`
//! carrying git's stderr, and git leaves HEAD where it was.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::merge::MERGE_DEADLINE;
use super::repo::Repo;
use super::spawn::Git;
use super::{Error, ObjectId};

/// `git add` of one path, even one an ignore rule matches.
const STAGE_ARGS: [&str; 4] = ["--literal-pathspecs", "add", "--force", "--"];

/// `git commit` of the whole index, the message on stdin.
const COMMIT_STAGED_ARGS: [&str; 4] = ["commit", "--quiet", "-F", "-"];

/// `git commit --only` of one path, the message on stdin.
const COMMIT_ONLY_ARGS: [&str; 7] = [
    "--literal-pathspecs",
    "commit",
    "--only",
    "--quiet",
    "-F",
    "-",
    "--",
];

/// `git rm --cached --force` of one path, its file left in the worktree:
/// forced, so git removes the entry even when it differs from both the file
/// and HEAD, as after a hook edited the file. The caller compares the staged
/// blob first (`staged_blob`); the force is no guard of its own.
const UNSTAGE_FORCE_ARGS: [&str; 7] = [
    "--literal-pathspecs",
    "rm",
    "--cached",
    "--force",
    "--quiet",
    "--ignore-unmatch",
    "--",
];

/// `git ls-files --stage` of one path in the index, NUL-terminated, without
/// taking the index lock.
const STAGE_LOOKUP_ARGS: [&str; 6] = [
    "--no-optional-locks",
    "--literal-pathspecs",
    "ls-files",
    "--stage",
    "-z",
    "--",
];

/// `git ls-files` of one path in the index, NUL-terminated, without taking
/// the index lock.
const INDEX_LOOKUP_ARGS: [&str; 6] = [
    "--no-optional-locks",
    "--literal-pathspecs",
    "ls-files",
    "-z",
    "--cached",
    "--",
];

/// `git rev-parse --verify HEAD`: the commit a worktree's HEAD names.
const HEAD_ARGS: [&str; 3] = ["rev-parse", "--verify", "HEAD"];

/// `git log -g ... HEAD --`: a worktree's HEAD reflog, newest first, one
/// `<new id>NUL<subject>` line per entry. The trailing `--` keeps a file
/// named `HEAD` in the worktree from making the revision ambiguous (git
/// exits 128 without it); `--encoding=none` keeps `i18n.logOutputEncoding`
/// from re-encoding the subject bytes.
const HEAD_LOG_ARGS: [&str; 9] = [
    "log",
    "-g",
    "--no-color",
    "--no-show-signature",
    "--encoding=none",
    "--format=%H%x00%gs",
    "--end-of-options",
    "HEAD",
    "--",
];

/// The variable whose value git puts before the `: ` of a reflog subject it
/// writes, in place of its own word for the command (`commit`).
const REFLOG_ACTION_VAR: &str = "GIT_REFLOG_ACTION";

/// `args` followed by `path`, raw.
fn with_path(args: &[&str], path: &[u8]) -> Vec<OsString> {
    args.iter()
        .map(OsString::from)
        .chain([OsStr::from_bytes(path).to_os_string()])
        .collect()
}

impl Repo {
    /// Stages `path` in `worktree` from one `git --literal-pathspecs add
    /// --force -- <path>` child run there; `--force` so an ignore rule
    /// matching the path cannot keep it out of the commit. A failed child is
    /// `Error::GitFailed`.
    pub fn stage_new_path(&self, git: &Git, worktree: &Path, path: &[u8]) -> Result<(), Error> {
        git.run(worktree, with_path(&STAGE_ARGS, path)).map(|_| ())
    }

    /// Commits the index of `worktree` with `message`, from one `git commit
    /// --quiet -F -` child run there with the message on stdin: for a
    /// temporary worktree whose index holds only the caller's change. The
    /// child waits up to `MERGE_DEADLINE` rather than the ordinary child
    /// deadline, because pre-commit and commit-msg hooks and signing run
    /// inside it, as they do inside sync's merge. A rejected commit is
    /// `Error::GitFailed` with git's stderr; HEAD does not move.
    pub fn commit_staged(&self, git: &Git, worktree: &Path, message: &[u8]) -> Result<(), Error> {
        git.run_with_input_within(worktree, COMMIT_STAGED_ARGS, message, &[], MERGE_DEADLINE)
            .map(|_| ())
    }

    /// The commit HEAD names in `worktree`, from one `git rev-parse --verify
    /// HEAD` child run there: the commit `commit_staged` just made. Output
    /// that is not one id and a newline is `Error::GitBadOutput`; a failed
    /// child `Error::GitFailed`.
    pub fn worktree_head(&self, git: &Git, worktree: &Path) -> Result<ObjectId, Error> {
        let stdout = git.run(worktree, HEAD_ARGS)?;
        stdout
            .strip_suffix(b"\n")
            .and_then(ObjectId::from_hex)
            .ok_or_else(|| Error::GitBadOutput {
                argv: HEAD_ARGS.iter().map(OsString::from).collect(),
                problem: format!("expected one object id, got {}", stdout.escape_ascii()),
            })
    }

    /// The HEAD reflog of `worktree`, newest first, as (new id, subject)
    /// pairs, from one `git log -g --no-color --no-show-signature
    /// --encoding=none --format=%H%x00%gs --end-of-options HEAD --` child
    /// run there. A linked worktree reads its own HEAD log, never the main
    /// worktree's.
    ///
    /// The entries are not always HEAD's own. A worktree whose HEAD keeps
    /// no reflog of its own (`core.logAllRefUpdates` false and no log file,
    /// or a linked worktree added after it was turned off) makes git read
    /// the current branch's reflog in its place, labelled as HEAD's. The
    /// list is empty only when that branch keeps no log either, or HEAD is
    /// detached. A caller must not take an entry for a move of this
    /// worktree's HEAD: init keys its evidence on a per-run value for that
    /// reason (D-33).
    ///
    /// A subject can be empty: `git update-ref` without `-m` on the branch
    /// HEAD names logs an entry with nothing after the NUL. The subject is
    /// kept as raw bytes for comparison only. A line with no NUL, or whose
    /// id part is not an object id, is `Error::GitBadOutput` naming that id
    /// part, never the subject; a failed child `Error::GitFailed`.
    pub fn head_log(&self, git: &Git, worktree: &Path) -> Result<Vec<(ObjectId, Vec<u8>)>, Error> {
        let stdout = git.run(worktree, HEAD_LOG_ARGS)?;
        let bad = |id: &[u8]| Error::GitBadOutput {
            argv: HEAD_LOG_ARGS.iter().map(OsString::from).collect(),
            problem: format!(
                "expected <object id>NUL<subject>, got the id part {}",
                id.escape_ascii()
            ),
        };
        stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| {
                let Some(nul) = line.iter().position(|byte| *byte == 0) else {
                    return Err(bad(line));
                };
                let (id, subject) = (&line[..nul], &line[nul + 1..]);
                let id = ObjectId::from_hex(id).ok_or_else(|| bad(id))?;
                Ok((id, subject.to_vec()))
            })
            .collect()
    }

    /// Commits only `path` in `worktree` with `message`, from one `git
    /// --literal-pathspecs commit --only --quiet -F - -- <path>` child run
    /// there with the message on stdin and `commit_staged`'s deadline. git
    /// commits that one path from a temporary index and leaves every other
    /// staged entry staged, every unstaged edit and every untracked file as
    /// they were. A rejected commit is `Error::GitFailed` with git's stderr;
    /// HEAD does not move and `path` stays staged (`force_unstage_path`
    /// undoes it).
    ///
    /// The child runs with `GIT_REFLOG_ACTION` set to `reflog_action`, so
    /// git logs the commit as `<reflog_action>: <subject>` in place of
    /// `commit: <subject>` (D-33). The variable is set on this one child
    /// through `Command::env`, never on wsx's own process; the hooks git
    /// runs for the commit inherit it, and a value the caller's environment
    /// holds is overridden for this child only.
    pub fn commit_only(
        &self,
        git: &Git,
        worktree: &Path,
        path: &[u8],
        message: &[u8],
        reflog_action: &str,
    ) -> Result<(), Error> {
        let argv = with_path(&COMMIT_ONLY_ARGS, path);
        let set = [(REFLOG_ACTION_VAR, OsStr::new(reflog_action))];
        git.run_with_input_within(worktree, argv, message, &set, MERGE_DEADLINE)
            .map(|_| ())
    }

    /// Removes `path` from the index of `worktree`, its file left in place,
    /// from one `git --literal-pathspecs rm --cached --force --quiet
    /// --ignore-unmatch -- <path>` child run there: a path not in the index
    /// is no error, and an entry that differs from both the file and HEAD is
    /// removed too. The force is why a caller must first check, with
    /// `staged_blob`, that the entry is the one it staged. A failed child is
    /// `Error::GitFailed`.
    pub fn force_unstage_path(&self, git: &Git, worktree: &Path, path: &[u8]) -> Result<(), Error> {
        git.run(worktree, with_path(&UNSTAGE_FORCE_ARGS, path))
            .map(|_| ())
    }

    /// The blob the index of `worktree` holds at `path`, from one `git
    /// --no-optional-locks --literal-pathspecs ls-files --stage -z --
    /// <path>` child run there: no output is `None`, and one `<mode> <id>
    /// <stage>\t<path>` record for exactly `path` is its id. Anything else
    /// (a second record, as for a conflicted path or the files under a
    /// directory of that name, or a record that does not parse) is
    /// `Error::GitBadOutput`. The read takes no index lock.
    pub fn staged_blob(
        &self,
        git: &Git,
        worktree: &Path,
        path: &[u8],
    ) -> Result<Option<ObjectId>, Error> {
        let argv = with_path(&STAGE_LOOKUP_ARGS, path);
        let stdout = git.run(worktree, &argv)?;
        if stdout.is_empty() {
            return Ok(None);
        }
        let record = stdout
            .strip_suffix(b"\0")
            .filter(|record| !record.contains(&0));
        let parsed = record.and_then(|record| {
            let tab = record.iter().position(|&byte| byte == b'\t')?;
            let (meta, named) = (&record[..tab], &record[tab + 1..]);
            let mut fields = meta.split(|&byte| byte == b' ');
            let (Some(_mode), Some(id), Some(_stage), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return None;
            };
            (named == path).then(|| ObjectId::from_hex(id)).flatten()
        });
        match parsed {
            Some(id) => Ok(Some(id)),
            None => Err(Error::GitBadOutput {
                argv,
                problem: format!(
                    "expected one index record for the path, got {}",
                    stdout.escape_ascii()
                ),
            }),
        }
    }

    /// Whether the index of `worktree` holds `path`, from one `git
    /// --no-optional-locks --literal-pathspecs ls-files -z --cached --
    /// <path>` child run there: no output is `false`, exactly `path` and a
    /// NUL is `true`, and anything else (the files under a directory of that
    /// name, say) is `Error::GitBadOutput`. The read takes no index lock and
    /// does not refresh the index.
    pub fn index_has_path(&self, git: &Git, worktree: &Path, path: &[u8]) -> Result<bool, Error> {
        let argv = with_path(&INDEX_LOOKUP_ARGS, path);
        let stdout = git.run(worktree, &argv)?;
        if stdout.is_empty() {
            return Ok(false);
        }
        match stdout.strip_suffix(b"\0") {
            Some(named) if named == path => Ok(true),
            _ => Err(Error::GitBadOutput {
                argv,
                problem: "it printed something other than the one path and a NUL".to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::Error;
    use super::super::ObjectId;
    use super::super::repo::Repo;
    use super::super::spawn::Git;
    use super::super::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};

    /// The manifest path every test here commits.
    const MANIFEST: &[u8] = b".wsx.conf";

    /// A repository at `<root>/work` on `main` whose one commit holds
    /// `a.txt` and `b.txt`, canonical, with its `Repo` and a helper whose
    /// children see the scratch environment.
    fn work_repo(scratch: &Scratch) -> (PathBuf, Repo, Git) {
        let work = scratch.root.join("work");
        std::fs::create_dir(&work).unwrap_or_else(|err| panic!("create work: {err}"));
        git_ok(scratch, &work, ["init", "-q", "-b", "main"]).unwrap_or_else(|err| panic!("{err}"));
        write(&work.join("a.txt"), b"a\n").unwrap_or_else(|err| panic!("{err}"));
        write(&work.join("b.txt"), b"b\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(scratch, &work, "one", T0).unwrap_or_else(|err| panic!("{err}"));
        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (work, repo, git)
    }

    /// What `git <args>` prints in `dir`, as text, after it exited 0.
    fn printed(scratch: &Scratch, dir: &Path, args: &[&str]) -> String {
        let stdout = git_ok(scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8_lossy(&stdout).into_owned()
    }

    /// The commit HEAD names in `dir`.
    fn head(scratch: &Scratch, dir: &Path) -> String {
        printed(scratch, dir, &["rev-parse", "HEAD"])
    }

    /// The change HEAD makes against its first parent in `dir`.
    fn head_change(scratch: &Scratch, dir: &Path) -> String {
        printed(
            scratch,
            dir,
            &["diff", "--no-renames", "--name-status", "HEAD^", "HEAD"],
        )
    }

    /// With a staged edit, an unstaged edit and an untracked file around it,
    /// `commit_only` commits the new manifest alone and leaves all three as
    /// they were.
    #[test]
    fn commit_only_keeps_other_staged_changes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-only").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        write(&work.join("a.txt"), b"a edited\n").unwrap_or_else(|err| panic!("{err}"));
        git_ok(&scratch, &work, ["add", "a.txt"]).unwrap_or_else(|err| panic!("{err}"));
        write(&work.join("b.txt"), b"b edited\n").unwrap_or_else(|err| panic!("{err}"));
        write(&work.join("new.txt"), b"new\n").unwrap_or_else(|err| panic!("{err}"));
        write(&work.join(".wsx.conf"), b"only notes\n").unwrap_or_else(|err| panic!("{err}"));
        let before = head(&scratch, &work);

        repo.stage_new_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        repo.commit_only(
            &git,
            &work,
            MANIFEST,
            b"chore(wsx): add workspace manifest\n",
            "wsx init test",
        )
        .unwrap_or_else(|err| panic!("commit_only: {err}"));

        assert_ne!(head(&scratch, &work), before, "commit_only made no commit");
        assert_eq!(head_change(&scratch, &work), "A\t.wsx.conf\n");
        assert_eq!(
            printed(
                &scratch,
                &work,
                &["--no-optional-locks", "diff", "--cached", "--name-only"]
            ),
            "a.txt\n"
        );
        assert_eq!(
            printed(
                &scratch,
                &work,
                &["--no-optional-locks", "diff", "--name-only"]
            ),
            "b.txt\n"
        );
        assert_eq!(
            printed(
                &scratch,
                &work,
                &["ls-files", "--others", "--exclude-standard"]
            ),
            "new.txt\n"
        );
    }

    /// In a detached linked worktree, `commit_staged` records exactly the
    /// subject and body it was given, and the commit adds only the manifest.
    #[test]
    fn commit_staged_records_the_message() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-staged").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        let temp = scratch.root.join("temp");
        git_ok(
            &scratch,
            &work,
            [
                "worktree".as_ref(),
                "add".as_ref(),
                "-q".as_ref(),
                "--detach".as_ref(),
                temp.as_os_str(),
                "HEAD".as_ref(),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        write(&temp.join(".wsx.conf"), b"only notes\n").unwrap_or_else(|err| panic!("{err}"));
        let before = head(&scratch, &temp);
        let message = b"chore(wsx): add workspace manifest\n\nWritten by wsx init.\n";

        repo.stage_new_path(&git, &temp, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        repo.commit_staged(&git, &temp, message)
            .unwrap_or_else(|err| panic!("commit_staged: {err}"));

        assert_ne!(
            head(&scratch, &temp),
            before,
            "commit_staged made no commit"
        );
        let object = git_ok(&scratch, &temp, ["cat-file", "commit", "HEAD"])
            .unwrap_or_else(|err| panic!("{err}"));
        let body = object
            .windows(2)
            .position(|pair| pair == b"\n\n")
            .map(|at| &object[at + 2..])
            .unwrap_or_else(|| panic!("no message in {}", String::from_utf8_lossy(&object)));
        assert_eq!(
            String::from_utf8_lossy(body),
            String::from_utf8_lossy(message)
        );
        assert_eq!(head_change(&scratch, &temp), "A\t.wsx.conf\n");
    }

    /// A pre-commit hook that rejects the commit: `commit_only` fails with
    /// git's stderr, HEAD stays, the manifest stays staged until
    /// `force_unstage_path` removes it, and the other staged change survives.
    #[test]
    fn rejected_commit_carries_the_hook_message() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-rejected").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        let hook = work.join(".git/hooks/pre-commit");
        write(&hook, b"#!/bin/sh\necho nope >&2\nexit 1\n").unwrap_or_else(|err| panic!("{err}"));
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
                .unwrap_or_else(|err| panic!("chmod {}: {err}", hook.display()));
        }
        write(&work.join("a.txt"), b"a edited\n").unwrap_or_else(|err| panic!("{err}"));
        git_ok(&scratch, &work, ["add", "a.txt"]).unwrap_or_else(|err| panic!("{err}"));
        write(&work.join(".wsx.conf"), b"only notes\n").unwrap_or_else(|err| panic!("{err}"));
        let before = head(&scratch, &work);

        repo.stage_new_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        match repo.commit_only(
            &git,
            &work,
            MANIFEST,
            b"chore(wsx): add workspace manifest\n",
            "wsx init test",
        ) {
            Err(Error::GitFailed { stderr, .. }) => assert!(
                String::from_utf8_lossy(&stderr).contains("nope"),
                "stderr lacks the hook's message: {}",
                String::from_utf8_lossy(&stderr)
            ),
            other => panic!("commit_only was not rejected: {other:?}"),
        }
        assert_eq!(head(&scratch, &work), before);
        let staged = |repo: &Repo| {
            repo.index_has_path(&git, &work, MANIFEST)
                .unwrap_or_else(|err| panic!("index_has_path: {err}"))
        };
        assert!(
            staged(&repo),
            "the manifest is not staged after the rejection"
        );

        repo.force_unstage_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("force_unstage_path: {err}"));
        assert!(!staged(&repo), "the manifest is still staged");
        assert!(
            work.join(".wsx.conf").is_file(),
            "force_unstage_path removed the file"
        );
        assert_eq!(
            printed(
                &scratch,
                &work,
                &["--no-optional-locks", "diff", "--cached", "--name-only"]
            ),
            "a.txt\n"
        );
    }

    /// `staged_blob` reads the one index entry of a literal path: the id
    /// `git hash-object` gives the staged bytes, None for a path not in the
    /// index, and None for a glob or pathspec magic that would match the
    /// staged path.
    #[test]
    fn staged_blob_reads_one_literal_entry() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-staged-blob").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        write(&work.join(".wsx.conf"), b"only a\n").unwrap_or_else(|err| panic!("{err}"));
        repo.stage_new_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        let hashed = printed(&scratch, &work, &["hash-object", ".wsx.conf"]);
        let blob = |path: &[u8]| {
            repo.staged_blob(&git, &work, path)
                .unwrap_or_else(|err| panic!("staged_blob {}: {err}", path.escape_ascii()))
        };
        assert_eq!(
            blob(MANIFEST).map(|id| id.to_string()),
            Some(hashed.trim_end().to_owned())
        );
        for path in [
            b"nope.txt".as_slice(),
            b"*",
            b".wsx.co?",
            b":(top).wsx.conf",
        ] {
            assert_eq!(blob(path), None, "{} matched", path.escape_ascii());
        }
    }

    /// The forced unstage removes an index entry git's plain `rm --cached`
    /// refuses, one whose blob differs from both the file and HEAD, and
    /// leaves the changed file on disk with its changed bytes. Control: the
    /// plain form refuses that same entry.
    #[test]
    fn force_unstage_removes_an_entry_the_file_no_longer_matches() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-force-unstage").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        let file = work.join(".wsx.conf");
        write(&file, b"only a\n").unwrap_or_else(|err| panic!("{err}"));
        repo.stage_new_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        let changed = b"only a\n# fixed\n";
        write(&file, changed).unwrap_or_else(|err| panic!("{err}"));
        let plain = testing::git(
            &scratch,
            &work,
            ["rm", "--cached", "--quiet", "--", ".wsx.conf"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            !plain.status.success(),
            "control: the plain rm --cached removed the entry"
        );

        repo.force_unstage_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("force_unstage_path: {err}"));
        assert!(
            !repo
                .index_has_path(&git, &work, MANIFEST)
                .unwrap_or_else(|err| panic!("index_has_path: {err}")),
            "the manifest is still staged"
        );
        assert_eq!(
            std::fs::read(&file).unwrap_or_else(|err| panic!("read: {err}")),
            changed
        );
    }

    /// The index lookup names one literal path: a glob or pathspec magic that
    /// would match `a.txt` matches nothing.
    #[test]
    fn index_has_path_matches_one_literal_path() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-index-lookup").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        let has = |path: &[u8]| {
            repo.index_has_path(&git, &work, path)
                .unwrap_or_else(|err| panic!("index_has_path {}: {err}", path.escape_ascii()))
        };
        assert!(has(b"a.txt"), "a.txt is tracked");
        for pattern in [b"*".as_slice(), b"a.tx?", b":(top)a.txt", b"nope.txt"] {
            assert!(!has(pattern), "{} matched", pattern.escape_ascii());
        }
    }

    /// The commit `rev` names in `dir`.
    fn id_of(scratch: &Scratch, dir: &Path, rev: &str) -> ObjectId {
        object_id(scratch, dir, rev).unwrap_or_else(|err| panic!("{err}"))
    }

    /// `head_log` lists the worktree's HEAD moves newest first, as (new id,
    /// subject): an `update-ref` without `-m` on the branch HEAD names, with
    /// an empty subject, then the checkout, the commit and the initial
    /// commit, though an untracked file named `HEAD` sits in the worktree. A
    /// linked worktree reads its own HEAD log: its commit is its newest
    /// entry, the main worktree's checkout is not in it, and the main
    /// worktree's list is unchanged.
    #[test]
    fn head_log_lists_the_worktree_head_moves_newest_first() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-head-log").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        let git_in = |dir: &Path, args: &[&str]| {
            git_ok(&scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
        };
        let one = id_of(&scratch, &work, "HEAD");
        write(&work.join("c.txt"), b"c\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &work, "two", T0 + TICK).unwrap_or_else(|err| panic!("{err}"));
        let two = id_of(&scratch, &work, "HEAD");
        git_in(&work, &["switch", "-q", "-c", "side"]);
        git_in(&work, &["update-ref", "refs/heads/side", &one.to_string()]);
        write(&work.join("HEAD"), b"not a ref\n").unwrap_or_else(|err| panic!("{err}"));
        let log = |dir: &Path| {
            repo.head_log(&git, dir)
                .unwrap_or_else(|err| panic!("head_log {}: {err}", dir.display()))
        };
        let expected: Vec<(ObjectId, Vec<u8>)> = vec![
            (one.clone(), Vec::new()),
            (two.clone(), b"checkout: moving from main to side".to_vec()),
            (two, b"commit: two".to_vec()),
            (one, b"commit (initial): one".to_vec()),
        ];
        assert_eq!(log(&work), expected);

        let linked = scratch.root.join("linked");
        let linked_arg = linked.to_str().expect("a UTF-8 path");
        git_in(
            &work,
            &["worktree", "add", "-q", linked_arg, "-b", "linked"],
        );
        write(&linked.join("d.txt"), b"d\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &linked, "three", T0 + 2 * TICK).unwrap_or_else(|err| panic!("{err}"));
        let three = id_of(&scratch, &linked, "HEAD");
        let linked_log = log(&linked);
        assert_eq!(
            linked_log.first(),
            Some(&(three, b"commit: three".to_vec())),
            "{linked_log:?}"
        );
        assert!(
            !linked_log
                .iter()
                .any(|(_, subject)| subject.starts_with(b"checkout: moving from main")),
            "the main worktree's checkout in the linked log: {linked_log:?}"
        );
        assert_eq!(log(&work), expected, "the main worktree's log changed");
    }

    /// With `core.logAllRefUpdates` false and no log files, a commit logs
    /// nothing, and `head_log` is an empty list, not an error.
    #[test]
    fn head_log_is_empty_without_a_reflog() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-head-log-none").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        git_ok(
            &scratch,
            &work,
            ["config", "core.logAllRefUpdates", "false"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let logs = work.join(".git/logs");
        std::fs::remove_dir_all(&logs)
            .unwrap_or_else(|err| panic!("remove {}: {err}", logs.display()));
        write(&work.join("c.txt"), b"c\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &work, "two", T0 + TICK).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            repo.head_log(&git, &work)
                .unwrap_or_else(|err| panic!("head_log: {err}")),
            Vec::new()
        );
    }

    /// `commit_only` logs its commit under the reflog action it is given:
    /// the newest `head_log` entry is HEAD's id with `<action>: <subject>`,
    /// not git's `commit: <subject>`. The variable reaches that one child
    /// only: this process's `GIT_REFLOG_ACTION` is the same after the call
    /// as before it.
    #[test]
    fn commit_only_logs_the_given_reflog_action() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-reflog-action").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        write(&work.join(".wsx.conf"), b"only notes\n").unwrap_or_else(|err| panic!("{err}"));
        repo.stage_new_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        let before = std::env::var_os(super::REFLOG_ACTION_VAR);

        repo.commit_only(
            &git,
            &work,
            MANIFEST,
            b"chore(wsx): add workspace manifest\n",
            "wsx init test-1",
        )
        .unwrap_or_else(|err| panic!("commit_only: {err}"));

        let log = repo
            .head_log(&git, &work)
            .unwrap_or_else(|err| panic!("head_log: {err}"));
        assert_eq!(
            log.first(),
            Some(&(
                id_of(&scratch, &work, "HEAD"),
                b"wsx init test-1: chore(wsx): add workspace manifest".to_vec()
            )),
            "{log:?}"
        );
        assert_eq!(
            std::env::var_os(super::REFLOG_ACTION_VAR),
            before,
            "commit_only changed this process's environment"
        );
    }

    /// With `core.logAllRefUpdates` false and only the HEAD log file
    /// removed, HEAD keeps no reflog of its own (`git reflog exists HEAD`
    /// fails), and `head_log` returns the current branch's reflog in its
    /// place: `main`'s two commits. A further commit is appended to that
    /// existing branch log and is the newest entry, and no HEAD log file
    /// appears.
    #[test]
    fn head_log_reads_the_branch_log_without_a_head_log() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-head-log-branch").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        let one = id_of(&scratch, &work, "HEAD");
        write(&work.join("c.txt"), b"c\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &work, "two", T0 + TICK).unwrap_or_else(|err| panic!("{err}"));
        let two = id_of(&scratch, &work, "HEAD");
        git_ok(
            &scratch,
            &work,
            ["config", "core.logAllRefUpdates", "false"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let head_file = work.join(".git/logs/HEAD");
        std::fs::remove_file(&head_file)
            .unwrap_or_else(|err| panic!("remove {}: {err}", head_file.display()));
        let exists = testing::git(&scratch, &work, ["reflog", "exists", "HEAD"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert!(!exists.status.success(), "HEAD still has a reflog");
        let log = || {
            repo.head_log(&git, &work)
                .unwrap_or_else(|err| panic!("head_log: {err}"))
        };
        let branch_log: Vec<(ObjectId, Vec<u8>)> = vec![
            (two, b"commit: two".to_vec()),
            (one, b"commit (initial): one".to_vec()),
        ];
        assert_eq!(log(), branch_log, "main's reflog, read as HEAD's");

        write(&work.join("d.txt"), b"d\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &work, "three", T0 + 2 * TICK).unwrap_or_else(|err| panic!("{err}"));
        let three = id_of(&scratch, &work, "HEAD");
        let after = log();
        assert_eq!(
            after.first(),
            Some(&(three, b"commit: three".to_vec())),
            "{after:?}"
        );
        assert_eq!(after[1..], branch_log[..], "the older entries stay");
        assert!(!head_file.exists(), "git created a HEAD log file");
    }
}
