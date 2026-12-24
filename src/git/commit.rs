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
use super::quote::c_quote;
use super::repo::Repo;
use super::spawn::Git;
use super::trees::MODE_BLOB;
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

/// `git hash-object` of the bytes on stdin, filtered as the path that
/// follows would be, written to the object database.
const WRITE_BLOB_ARGS: [&str; 4] = ["hash-object", "-w", "--stdin", "--path"];

/// `git apply` of a patch on stdin to the index alone. git reads the entry's
/// blob and hashes it again, so no replace ref may stand in for it, and a
/// blob a partial clone lacks fails the patch rather than being fetched.
const APPLY_CACHED_ARGS: [&str; 5] = [
    "--no-replace-objects",
    "--no-lazy-fetch",
    "apply",
    "--cached",
    "-",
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

/// `args` followed by `path`, raw.
fn with_path(args: &[&str], path: &[u8]) -> Vec<OsString> {
    args.iter()
        .map(OsString::from)
        .chain([OsStr::from_bytes(path).to_os_string()])
        .collect()
}

/// One index entry: its mode, blob and conflict stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexEntry {
    /// The mode, as in a tree.
    pub mode: u32,
    /// The blob.
    pub id: ObjectId,
    /// The conflict stage, 0 for an ordinary entry.
    pub stage: u8,
}

/// What an index patch does to its one path.
#[derive(Clone, Copy)]
enum PatchKind {
    /// Creates an entry where there is none.
    Create,
    /// Deletes the entry that holds the blob.
    Delete,
}

/// The patch that creates or deletes the regular file `path` holding the
/// blob `id`: a binary one with both full ids, because git then hashes
/// the entry's blob against the full id and takes a created file's content
/// from the object database.
fn index_patch(kind: PatchKind, path: &[u8], id: &ObjectId) -> Vec<u8> {
    let side = |prefix: &[u8]| c_quote(&[prefix, path].concat());
    let id = id.to_string();
    let absent = "0".repeat(id.len());
    let (word, old, new) = match kind {
        PatchKind::Create => ("new", &absent, &id),
        PatchKind::Delete => ("deleted", &id, &absent),
    };
    [
        b"diff --git ".as_slice(),
        &side(b"a/"),
        b" ",
        &side(b"b/"),
        format!(
            "\n{word} file mode {MODE_BLOB:o}\nindex {old}..{new}\n\
             GIT binary patch\nliteral 0\nHcmV?d00001\n\n"
        )
        .as_bytes(),
    ]
    .concat()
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

    /// Commits only `path` in `worktree` with `message`, from one `git
    /// --literal-pathspecs commit --only --quiet -F - -- <path>` child run
    /// there with the message on stdin and `commit_staged`'s deadline. git
    /// commits that one path from a temporary index and leaves every other
    /// staged entry staged, every unstaged edit and every untracked file as
    /// they were. A rejected commit is `Error::GitFailed` with git's stderr;
    /// HEAD does not move and `path` stays staged (`unstage_blob`
    /// undoes it).
    pub fn commit_only(
        &self,
        git: &Git,
        worktree: &Path,
        path: &[u8],
        message: &[u8],
    ) -> Result<(), Error> {
        let argv = with_path(&COMMIT_ONLY_ARGS, path);
        git.run_with_input_within(worktree, argv, message, &[], MERGE_DEADLINE)
            .map(|_| ())
    }

    /// The raw message of `commit`: the bytes after the first blank line of
    /// its object, from one `git cat-file commit <commit>` child read
    /// through the history fence (`history_read`), so no replace ref,
    /// graft or shallow file can put another commit's message in its
    /// place, as `commit_parents` reads parents. A non-zero exit is
    /// `Error::GitFailed`; an object with no blank line is
    /// `Error::GitBadOutput` naming the argv, never the message.
    pub fn commit_message(&self, git: &Git, commit: &ObjectId) -> Result<Vec<u8>, Error> {
        let (argv, output) = self.history_read(
            git,
            vec![
                "cat-file".into(),
                "commit".into(),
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
        let object = output.stdout;
        match object.windows(2).position(|pair| pair == b"\n\n") {
            Some(at) => Ok(object[at + 2..].to_vec()),
            None => Err(Error::GitBadOutput {
                argv,
                problem: "the commit object has no blank line before a message".to_owned(),
            }),
        }
    }

    /// Writes `bytes` as a blob and returns its id, from one `git hash-object
    /// -w --stdin --path <path>` child run in `worktree`, so the path's clean
    /// filter and line-ending rules apply as far as the attributes are on
    /// disk: unlike `git add`, git reads none that only the index holds. A
    /// failed child is `Error::GitFailed`.
    pub fn write_blob_as(
        &self,
        git: &Git,
        worktree: &Path,
        path: &[u8],
        bytes: &[u8],
    ) -> Result<ObjectId, Error> {
        let argv = with_path(&WRITE_BLOB_ARGS, path);
        let stdout = git.run_with_input(worktree, &argv, bytes)?;
        stdout
            .strip_suffix(b"\n")
            .and_then(ObjectId::from_hex)
            .ok_or_else(|| Error::GitBadOutput {
                argv,
                problem: format!("expected one object id, got {}", stdout.escape_ascii()),
            })
    }

    /// Stages the blob `id` as the regular file `path` in the index of
    /// `worktree` only while no stage-0 entry is there, from one `git apply
    /// --cached -` child run there with a creation patch on stdin. git holds
    /// the index lock from before it reads the index until the new one is
    /// written, so another git's entry is refused, never replaced:
    /// `Error::GitFailed`, the index as it was. git does replace an
    /// intent-to-add entry and the entries of a conflicted path. No ignore
    /// rule is read, and the file on disk is neither read nor needed.
    pub fn stage_blob(
        &self,
        git: &Git,
        worktree: &Path,
        path: &[u8],
        id: &ObjectId,
    ) -> Result<(), Error> {
        let patch = index_patch(PatchKind::Create, path, id);
        git.run_with_input(worktree, APPLY_CACHED_ARGS, &patch)
            .map(|_| ())
    }

    /// Removes `path` from the index of `worktree` only while its entry holds
    /// the blob `id`, its file left in place, from one `git apply --cached -`
    /// child run there with a deletion patch on stdin. git takes the index
    /// lock before it reads the entry and keeps it until the new index is
    /// written, so no other git changes the entry between the comparison and
    /// the removal. Another blob, a symlink, a conflict stage or no entry is
    /// `Error::GitFailed` and leaves the index as it was. git only warns when
    /// the executable bit differs, so a caller compares the mode first, and it
    /// ignores the skip-worktree and assume-unchanged flags. A
    /// post-index-change hook runs after the removal and can stage the path
    /// again: read the entry afterwards.
    pub fn unstage_blob(
        &self,
        git: &Git,
        worktree: &Path,
        path: &[u8],
        id: &ObjectId,
    ) -> Result<(), Error> {
        let patch = index_patch(PatchKind::Delete, path, id);
        git.run_with_input(worktree, APPLY_CACHED_ARGS, &patch)
            .map(|_| ())
    }

    /// The entry the index of `worktree` holds at `path`, from one `git
    /// --no-optional-locks --literal-pathspecs ls-files --stage -z --
    /// <path>` child run there: no output is `None`, and one `<mode> <id>
    /// <stage>\t<path>` record for exactly `path` is that entry. Anything else
    /// (a second record, as for a conflicted path or the files under a
    /// directory of that name, or a record that does not parse) is
    /// `Error::GitBadOutput`. The read takes no index lock.
    pub fn staged_entry(
        &self,
        git: &Git,
        worktree: &Path,
        path: &[u8],
    ) -> Result<Option<IndexEntry>, Error> {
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
            let (Some(mode), Some(id), Some(stage), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return None;
            };
            if named != path {
                return None;
            }
            Some(IndexEntry {
                mode: u32::from_str_radix(std::str::from_utf8(mode).ok()?, 8).ok()?,
                id: ObjectId::from_hex(id)?,
                stage: std::str::from_utf8(stage).ok()?.parse().ok()?,
            })
        });
        match parsed {
            Some(entry) => Ok(Some(entry)),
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

    use proptest::prelude::*;

    use super::super::Error;
    use super::super::ObjectId;
    use super::super::repo::Repo;
    use super::super::spawn::Git;
    use super::super::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};
    use super::super::trees::MODE_BLOB;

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
    /// `unstage_blob` removes it, and the other staged change survives.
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

        let own = repo
            .write_blob_as(&git, &work, MANIFEST, b"only notes\n")
            .unwrap_or_else(|err| panic!("write_blob_as: {err}"));
        repo.unstage_blob(&git, &work, MANIFEST, &own)
            .unwrap_or_else(|err| panic!("unstage_blob: {err}"));
        assert!(!staged(&repo), "the manifest is still staged");
        assert!(
            work.join(".wsx.conf").is_file(),
            "unstage_blob removed the file"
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

    /// `staged_entry` reads the one index entry of a literal path: its mode and
    /// stage and the id `git hash-object` gives the staged bytes, None for a path not in the
    /// index, and None for a glob or pathspec magic that would match the
    /// staged path.
    #[test]
    fn staged_entry_reads_one_literal_entry() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-staged-blob").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        write(&work.join(".wsx.conf"), b"only a\n").unwrap_or_else(|err| panic!("{err}"));
        repo.stage_new_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        let hashed = printed(&scratch, &work, &["hash-object", ".wsx.conf"]);
        let entry = |path: &[u8]| {
            repo.staged_entry(&git, &work, path)
                .unwrap_or_else(|err| panic!("staged_entry {}: {err}", path.escape_ascii()))
        };
        assert_eq!(
            entry(MANIFEST).map(|entry| (entry.mode, entry.id.to_string(), entry.stage)),
            Some((MODE_BLOB, hashed.trim_end().to_owned(), 0))
        );
        for path in [
            b"nope.txt".as_slice(),
            b"*",
            b".wsx.co?",
            b":(top).wsx.conf",
        ] {
            assert_eq!(entry(path), None, "{} matched", path.escape_ascii());
        }
    }

    /// `write_blob_as` applies the path's clean filter, and `stage_blob`
    /// stages exactly that blob, even at an ignored path with no file.
    #[test]
    fn stage_blob_stages_the_written_blob() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-stage-blob").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        write(&work.join(".gitattributes"), b".wsx.conf filter=upper\n")
            .unwrap_or_else(|err| panic!("{err}"));
        write(&work.join(".git/info/exclude"), b".wsx.conf\n")
            .unwrap_or_else(|err| panic!("{err}"));
        printed(
            &scratch,
            &work,
            &["config", "filter.upper.clean", "tr a-z A-Z"],
        );
        let id = repo
            .write_blob_as(&git, &work, MANIFEST, b"only a\n")
            .unwrap_or_else(|err| panic!("write_blob_as: {err}"));
        repo.stage_blob(&git, &work, MANIFEST, &id)
            .unwrap_or_else(|err| panic!("stage_blob: {err}"));
        assert_eq!(
            printed(&scratch, &work, &["ls-files", "--stage", "--", ".wsx.conf"]),
            format!("100644 {id} 0\t.wsx.conf\n")
        );
        assert_eq!(
            printed(&scratch, &work, &["show", ":.wsx.conf"]),
            "ONLY A\n"
        );
        assert!(!work.join(".wsx.conf").exists(), "a file was written");
    }

    /// Whatever the index holds at the path, `stage_blob` adds init's entry
    /// exactly when no stage-0 entry is there, and `unstage_blob` removes a
    /// regular stage-0 entry, whatever its executable bit, exactly when its
    /// blob is the expected one. Each otherwise fails with the index
    /// unchanged. The file and the other staged change always stay.
    #[test]
    fn index_patches_touch_only_the_expected_entry() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-unstage-blob").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        write(&work.join("a.txt"), b"a edited\n").unwrap_or_else(|err| panic!("{err}"));
        git_ok(&scratch, &work, ["add", "a.txt"]).unwrap_or_else(|err| panic!("{err}"));
        write(&work.join(".wsx.conf"), b"the file\n").unwrap_or_else(|err| panic!("{err}"));
        let blob = |bytes: &[u8]| {
            let args = ["hash-object", "-w", "--stdin"];
            let printed = git
                .run_with_input(&work, args, bytes)
                .unwrap_or_else(|err| panic!("hash-object: {err}"));
            ObjectId::from_hex(printed.trim_ascii_end()).expect("a blob id")
        };
        let index = || printed(&scratch, &work, &["ls-files", "--stage"]);
        let config = ProptestConfig {
            cases: 24,
            failure_persistence: None,
            ..ProptestConfig::default()
        };
        let bytes = || proptest::collection::vec(0u8..3, 0..3);
        proptest!(config, |(
            expected in bytes(), held in bytes(), same in any::<bool>(),
            kind in prop_oneof![
                Just(("100644", 0)), Just(("100755", 0)), Just(("120000", 0)), Just(("100644", 2))
            ],
            absent in proptest::bool::weighted(0.3),
        )| {
            let held = if same { expected.clone() } else { held };
            let id = blob(&expected);
            let clear = || {
                printed(&scratch, &work, &["update-index", "--force-remove", ".wsx.conf"]);
                index()
            };
            let (mode, stage) = kind;
            let record = format!("{mode} {} {stage}\t.wsx.conf\n", blob(&held));
            let set_up = || {
                let without = clear();
                if !absent {
                    git.run_with_input(&work, ["update-index", "--index-info"], record.as_bytes())
                        .unwrap_or_else(|err| panic!("update-index: {err}"));
                }
                (without, index())
            };

            let (_, before) = set_up();
            let adds = absent || stage != 0;
            let result = repo.stage_blob(&git, &work, MANIFEST, &id);
            prop_assert_eq!(result.is_ok(), adds, "{:?}", result);
            if adds {
                let own = format!("100644 {id} 0\t.wsx.conf\n");
                prop_assert!(index().contains(&own));
            } else {
                prop_assert_eq!(index(), before);
            }

            let (without, before) = set_up();
            let removes = !absent && stage == 0 && mode != "120000" && held == expected;
            let result = repo.unstage_blob(&git, &work, MANIFEST, &id);
            prop_assert_eq!(result.is_ok(), removes, "{:?}", result);
            prop_assert_eq!(index(), if removes { without } else { before });
            prop_assert_eq!(
                std::fs::read(work.join(".wsx.conf")).expect("the file"),
                b"the file\n"
            );
        });
    }

    /// A replace ref that shows another entry's blob as the expected one does
    /// not get that entry removed. Control: git without the switch reads the
    /// replacement.
    #[test]
    fn unstage_blob_ignores_replace_refs() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-unstage-replaced").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        let own = repo
            .write_blob_as(&git, &work, MANIFEST, b"only a\n")
            .unwrap_or_else(|err| panic!("write_blob_as: {err}"));
        let other = id_of(&scratch, &work, "HEAD:b.txt");
        repo.stage_blob(&git, &work, MANIFEST, &other)
            .unwrap_or_else(|err| panic!("stage_blob: {err}"));
        let (own_hex, other_hex) = (own.to_string(), other.to_string());
        printed(&scratch, &work, &["replace", &other_hex, &own_hex]);
        assert_eq!(
            printed(&scratch, &work, &["cat-file", "blob", &other_hex]),
            "only a\n",
            "control: the replace ref is not in effect"
        );
        assert!(
            repo.unstage_blob(&git, &work, MANIFEST, &own).is_err(),
            "the other entry was removed"
        );
        assert_eq!(
            printed(&scratch, &work, &["ls-files", "--stage", "--", ".wsx.conf"]),
            format!("100644 {other} 0\t.wsx.conf\n")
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

    /// `commit_message` returns the raw message bytes after the object's
    /// first blank line: subject, body and a trailer paragraph, exactly as
    /// `commit_staged` recorded them. It reads through the history fence:
    /// after `git replace <first> <second>`, `git log -1 --format=%B
    /// <first>` prints the second message, while `commit_message` still
    /// returns the first's bytes. An id no object has is an error.
    #[test]
    fn commit_message_reads_the_raw_message() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("commit-message").expect("scratch");
        let (work, repo, git) = work_repo(&scratch);
        write(&work.join(".wsx.conf"), b"only notes\n").unwrap_or_else(|err| panic!("{err}"));
        repo.stage_new_path(&git, &work, MANIFEST)
            .unwrap_or_else(|err| panic!("stage_new_path: {err}"));
        let message = b"subject\n\nbody\n\nWsx-Init-Run: x-1\n";
        repo.commit_staged(&git, &work, message)
            .unwrap_or_else(|err| panic!("commit_staged: {err}"));
        let first = id_of(&scratch, &work, "HEAD");
        let read = |commit: &ObjectId| {
            repo.commit_message(&git, commit)
                .unwrap_or_else(|err| panic!("commit_message {commit}: {err}"))
        };
        assert_eq!(read(&first), message.to_vec());

        write(&work.join("c.txt"), b"c\n").unwrap_or_else(|err| panic!("{err}"));
        commit_all(&scratch, &work, "second", T0 + TICK).unwrap_or_else(|err| panic!("{err}"));
        let second = id_of(&scratch, &work, "HEAD");
        let (first_hex, second_hex) = (first.to_string(), second.to_string());
        git_ok(&scratch, &work, ["replace", &first_hex, &second_hex])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            printed(&scratch, &work, &["log", "-1", "--format=%B", &first_hex]),
            "second\n\n",
            "the replace ref is active for an ordinary read"
        );
        assert_eq!(
            read(&first),
            message.to_vec(),
            "commit_message followed the replace ref"
        );

        let zero = ObjectId::from_hex(&[b'0'; 40]).expect("forty hex digits");
        assert!(
            repo.commit_message(&git, &zero).is_err(),
            "a missing object read as a message"
        );
    }
}
