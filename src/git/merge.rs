//! Sync's git children: the fetch of the integration branch, the ancestry
//! read, the ref update and the merge. Each takes ids already validated and
//! names the model validated. Ancestry is read by the git binary, never by
//! gix's merge_base (D-14). A child aimed at the workspace worktree is given
//! that worktree's root, so the spawner drops git's local variables unless
//! it is wsx's own worktree; the repository-wide children run in this
//! repository's worktree (its git dir when bare).

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Output;

use super::range::{GRAFT_FILE_VAR, SHALLOW_FILE_VAR};
use super::repo::Repo;
use super::spawn::CHILD_DEADLINE;
use super::{Error, Git, ObjectId};

impl Repo {
    /// Fetches `branch` from `remote` into `tracking` and returns the
    /// integration tip this run's fetch wrote there: sync merges that id,
    /// never a later read of the ref, which an orphaned fetch of a killed
    /// sync can still move.
    pub fn fetch_branch(
        &self,
        git: &Git,
        remote: &[u8],
        branch: &[u8],
        tracking: &[u8],
    ) -> Result<ObjectId, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let argv: Vec<OsString> = vec![
            "fetch".into(),
            "--end-of-options".into(),
            OsStr::from_bytes(remote).into(),
            OsStr::from_bytes(branch).into(),
        ];
        git.run(cwd, &argv)?;
        self.list_refs(git, &[tracking.to_vec()])?
            .into_iter()
            .find(|record| record.name == tracking)
            .map(|record| record.id)
            .ok_or_else(|| Error::GitBadOutput {
                argv,
                problem: format!(
                    "the fetch left no ref {}",
                    String::from_utf8_lossy(tracking)
                ),
            })
    }

    /// Whether `ancestor` is an ancestor of `descendant` (or the same
    /// commit), from one `git merge-base --is-ancestor` child: exit 0 is
    /// true, 1 false, anything else `Error::GitFailed`, so an id naming no
    /// commit (128) is an error, never "no". The child reads with no grafts
    /// and no shallow file (`no_history_files`), as the range children do,
    /// so a graft written after the up-front refusal of a grafted repository
    /// cannot change the answer, and a real shallow boundary fails closed.
    pub fn is_ancestor(
        &self,
        git: &Git,
        ancestor: &ObjectId,
        descendant: &ObjectId,
    ) -> Result<bool, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let argv: Vec<OsString> = vec![
            "merge-base".into(),
            "--is-ancestor".into(),
            ancestor.to_string().into(),
            descendant.to_string().into(),
        ];
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        let output = git.run_output_within(cwd, &argv, &[], &vars, CHILD_DEADLINE)?;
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
        let argv: Vec<OsString> = vec![
            "update-ref".into(),
            "--no-deref".into(),
            "-m".into(),
            reason.into(),
            OsStr::from_bytes(name).into(),
            new.to_string().into(),
            old.map(ToString::to_string).unwrap_or_default().into(),
        ];
        git.run(cwd, argv).map(|_| ())
    }

    /// Merges the commit `tip` into the branch checked out in `worktree`
    /// (the workspace branch, short name `branch`) with `message`, and
    /// returns the child's `Output` whatever its exit. It takes an object
    /// id, never a ref name, so no other ref of that name can be merged.
    /// What D-09 guarantees is the message wsx passes to git (`-m` with
    /// `--no-edit`): a commit-msg hook is the user's and can change the
    /// final message, which wsx neither prevents nor checks.
    pub fn merge_in(
        &self,
        git: &Git,
        worktree: &Path,
        branch: &[u8],
        message: &[u8],
        tip: &ObjectId,
    ) -> Result<Output, Error> {
        let _ = branch;
        let argv: Vec<OsString> = vec![
            "merge".into(),
            "--no-edit".into(),
            "-m".into(),
            OsStr::from_bytes(message).into(),
            tip.to_string().into(),
        ];
        git.run_without_vars(worktree, argv, &[])
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};
    use super::super::{Error, Git, ObjectId, Repo};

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
}
