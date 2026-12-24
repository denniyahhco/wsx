//! Read queries answered by gix; callers never hold a gix type.
//! Each read takes object ids, never a name. The commit queries
//! (`merge_base`, `ahead_behind`, `range_walk`) peel their ids to commits
//! with `Repo::peel_commit`, and `tree_diff` peels its ids to trees, so no
//! read resolves a name or passes one to gix's revspec parser. The
//! `&ObjectId` signatures are the guard against a name reaching that parser;
//! the clippy ban in `clippy.toml` and its pin test in `repo.rs`
//! (`banned_gix_revspec_parsers_read_a_describe_shaped_ref_as_another_object`)
//! keep it that way.

use std::collections::BTreeSet;

use super::repo::Repo;
use super::{Error, ObjectId};

/// How far two revisions have diverged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// `cfg_attr(not(test), ...)` on each item no command reaches yet: the
// tests use it, so on the test target the expectation would be
// unfulfilled. The reason is short so rustfmt keeps it on one line.
#[cfg_attr(not(test), expect(dead_code, reason = "first caller in phase 13"))]
pub struct AheadBehind {
    /// Commits reachable from the first revision and not from the second
    /// (`git rev-list --count second..first`).
    pub ahead: usize,
    /// Commits reachable from the second revision and not from the first
    /// (`git rev-list --count first..second`).
    pub behind: usize,
}

/// How a path differs between two trees.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeKind {
    /// The path exists only in the second tree.
    Added,
    /// The path exists only in the first tree.
    Deleted,
    /// The path's content or executable bit changed, its entry kind did not.
    Modified,
    /// The path's entry kind changed between blob (plain or executable,
    /// which count as one kind), symlink and submodule commit, as git's `T`.
    TypeChanged,
}

/// One changed file between two trees: what changed and at which path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TreeChange {
    /// How the path changed.
    pub kind: ChangeKind,
    /// The path from the tree root, as raw bytes with `/` separators.
    pub path: Vec<u8>,
}

impl Repo {
    /// The merge-base of the commits the object ids `one` and `two` name,
    /// or `None` when they share no history. Each id is peeled to its commit
    /// (an annotated tag to the commit it points to) with `Repo::peel_commit`.
    /// On a criss-cross history with several best bases, this is the one gix
    /// picks first; the tests pin that it equals `git merge-base`'s on one
    /// such history, which shows gix can match git there, not that it always
    /// does.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "no caller in phase 7: sync reads ancestry through the git binary (07 D-14)"
        )
    )]
    pub fn merge_base(&self, one: &ObjectId, two: &ObjectId) -> Result<Option<ObjectId>, Error> {
        let one_id = self.commit_id(one)?;
        let two_id = self.commit_id(two)?;
        let base = self
            .repo
            .merge_base(one_id, two_id)
            .map_err(|err| Error::Gix {
                what: format!("merge-base {one} {two}"),
                message: err.to_string(),
            })?;
        Ok(base.map(|id| ObjectId::from_gix(&id)))
    }

    /// How many commits `first` has that `second` lacks, and the reverse.
    /// Takes object ids, each peeled to its commit as `range_walk` peels
    /// them. gix has no ahead/behind query, so each side is a walk from one
    /// commit with the other hidden, as `git rev-list --count` counts.
    #[cfg_attr(not(test), expect(dead_code, reason = "first caller in phase 13"))]
    pub fn ahead_behind(&self, first: &ObjectId, second: &ObjectId) -> Result<AheadBehind, Error> {
        let (first, second) = (std::slice::from_ref(first), std::slice::from_ref(second));
        Ok(AheadBehind {
            ahead: self.range_walk(first, second)?.len(),
            behind: self.range_walk(second, first)?.len(),
        })
    }

    /// Every commit reachable from one of `tips` and from none of `hidden`
    /// (`git rev-list <tips> --not <hidden>`). The result is a set: no walk
    /// order is promised (gix walks breadth-first topologically, git
    /// reverse-chronologically). Takes object ids, each peeled to its commit
    /// (an annotated tag to the commit it points to) with
    /// `Repo::peel_commit`. Every id is peeled before any walk, so an id
    /// that does not peel is refused even with no tips, as git refuses it;
    /// no tips is otherwise the empty set, without a walk.
    #[cfg_attr(not(test), expect(dead_code, reason = "first caller in phase 13"))]
    pub fn range_walk(
        &self,
        tips: &[ObjectId],
        hidden: &[ObjectId],
    ) -> Result<BTreeSet<ObjectId>, Error> {
        let tip_ids = self.commit_ids(tips)?;
        let hidden_ids = self.commit_ids(hidden)?;
        if tip_ids.is_empty() {
            return Ok(BTreeSet::new());
        }
        let failed = |message: String| Error::Gix {
            what: format!("walk {} --not {}", render_ids(tips), render_ids(hidden)),
            message,
        };
        let walk = self
            .repo
            .rev_walk(tip_ids)
            .with_hidden(hidden_ids)
            .all()
            .map_err(|err| failed(err.to_string()))?;
        walk.map(|info| {
            info.map(|info| ObjectId::from_gix(&info.id))
                .map_err(|err| failed(err.to_string()))
        })
        .collect()
    }

    /// The files that differ between the trees of `from` and `to`, sorted by
    /// path bytes, then kind, as `git diff-tree -r --no-renames` lists them:
    /// no rename detection (a rename is a deletion plus an addition) and no
    /// directory entries. Takes object ids, each peeled to its tree as
    /// `tree_of` peels it.
    pub fn tree_diff(&self, from: &ObjectId, to: &ObjectId) -> Result<Vec<TreeChange>, Error> {
        use gix::prelude::FindExt;

        let failed = |message: String| Error::Gix {
            what: format!("diff {from} {to}"),
            message,
        };
        let from_tree = self.tree_of(from)?;
        let to_tree = self.tree_of(to)?;
        let (mut from_buf, mut to_buf) = (Vec::new(), Vec::new());
        let from_iter = self
            .repo
            .objects
            .find_tree_iter(&from_tree, &mut from_buf)
            .map_err(|err| failed(err.to_string()))?;
        let to_iter = self
            .repo
            .objects
            .find_tree_iter(&to_tree, &mut to_buf)
            .map_err(|err| failed(err.to_string()))?;
        let mut recorder = gix::diff::tree::Recorder::default();
        gix::diff::tree(
            from_iter,
            to_iter,
            gix::diff::tree::State::default(),
            &self.repo.objects,
            &mut recorder,
        )
        .map_err(|err| failed(err.to_string()))?;

        let mut changes: Vec<TreeChange> = recorder
            .records
            .into_iter()
            .filter_map(file_change)
            .collect();
        changes.sort_by(|one, two| one.path.cmp(&two.path).then(one.kind.cmp(&two.kind)));
        Ok(changes)
    }

    /// The commit that added the top-level entry `path` (one name, no `/`)
    /// to the history of `tip`, along first parents only (D-31): walking
    /// from `tip` through each commit's first parent, the first commit
    /// whose tree has `path` while its first parent's tree does not, or the
    /// root commit when its tree has it. A merge that brings `path` in from
    /// a side branch is the commit named, since it is the commit that
    /// brought `path` onto the first-parent line. `None` when the tree of
    /// `tip` lacks `path`, or when the walk reaches a shallow clone's
    /// boundary with `path` still present, so the adding commit is not in
    /// this repository. `tip` is peeled with `Repo::peel_commit`; every
    /// read is a gix object read, with no git child, no revspec parsing and
    /// no config, so nothing the user configures shapes the answer.
    pub fn path_added_by(&self, tip: &ObjectId, path: &[u8]) -> Result<Option<ObjectId>, Error> {
        let failed = |message: String| Error::Gix {
            what: format!(
                "find the commit that added {} from {tip}",
                String::from_utf8_lossy(path)
            ),
            message,
        };
        let shallow = self
            .repo
            .shallow_commits()
            .map_err(|err| failed(err.to_string()))?;
        let mut current = self.commit_id(tip)?;
        if !self.commit_has(current, path).map_err(failed)? {
            return Ok(None);
        }
        loop {
            // A shallow boundary's parents are named but absent.
            if shallow
                .as_ref()
                .is_some_and(|commits| commits.iter().any(|id| *id == current))
            {
                return Ok(None);
            }
            let commit = self
                .repo
                .find_commit(current)
                .map_err(|err| failed(err.to_string()))?;
            let Some(parent) = commit.parent_ids().next().map(gix::Id::detach) else {
                return Ok(Some(ObjectId::from_gix(&current)));
            };
            if !self.commit_has(parent, path).map_err(failed)? {
                return Ok(Some(ObjectId::from_gix(&current)));
            }
            current = parent;
        }
    }

    /// Whether the tree of the commit `id` has the top-level entry `name`;
    /// the error is gix's message.
    fn commit_has(&self, id: gix::ObjectId, name: &[u8]) -> Result<bool, String> {
        let commit = self.repo.find_commit(id).map_err(|err| err.to_string())?;
        let tree = commit.tree().map_err(|err| err.to_string())?;
        Ok(tree.find_entry(name).is_some())
    }

    /// The tree the object id `id` peels to: a tree is itself, a commit or
    /// an annotated tag peels to its tree. That is a tree-ish, as
    /// `git diff-tree` takes one, where the commit reads peel their ids to a
    /// commit through `Repo::peel_commit` instead. An id of the other hash
    /// kind is `ObjectId::to_gix`'s refusal; an object that is missing or
    /// does not peel to a tree is `Error::Gix` naming the id.
    fn tree_of(&self, id: &ObjectId) -> Result<gix::ObjectId, Error> {
        let gix_id = id.to_gix(self.repo.object_hash())?;
        self.repo
            .find_object(gix_id)
            .map_err(|err| err.to_string())
            .and_then(|object| object.peel_to_tree().map_err(|err| err.to_string()))
            .map(|tree| tree.id)
            .map_err(|message| Error::Gix {
                what: format!("tree of {id}"),
                message,
            })
    }

    /// The commits the object ids `ids` name, in order, as gix's ids: each
    /// through `commit_id`.
    #[cfg_attr(not(test), expect(dead_code, reason = "first caller in phase 13"))]
    fn commit_ids(&self, ids: &[ObjectId]) -> Result<Vec<gix::ObjectId>, Error> {
        ids.iter().map(|id| self.commit_id(id)).collect()
    }

    /// The commit the object id `id` names, as gix's id: `id` peeled with
    /// `Repo::peel_commit`, then decoded.
    fn commit_id(&self, id: &ObjectId) -> Result<gix::ObjectId, Error> {
        self.peel_commit(id)?.to_gix(self.repo.object_hash())
    }
}

/// The file change a gix tree-diff record stands for, or `None` for a
/// directory entry (git's `-r` lists files only). gix reports a change of
/// entry mode as a modification; it is a type change when the entry kind
/// differs.
fn file_change(record: gix::diff::tree::recorder::Change) -> Option<TreeChange> {
    use gix::diff::tree::recorder::Change;

    let (kind, mode, path) = match record {
        Change::Addition {
            entry_mode, path, ..
        } => (ChangeKind::Added, entry_mode, path),
        Change::Deletion {
            entry_mode, path, ..
        } => (ChangeKind::Deleted, entry_mode, path),
        Change::Modification {
            previous_entry_mode,
            entry_mode,
            path,
            ..
        } => {
            let kind = if entry_class(previous_entry_mode) == entry_class(entry_mode) {
                ChangeKind::Modified
            } else {
                ChangeKind::TypeChanged
            };
            (kind, entry_mode, path)
        }
    };
    (!mode.is_tree()).then(|| TreeChange {
        kind,
        path: path.into(),
    })
}

/// An entry's kind for type-change purposes: a plain and an executable blob
/// are the same kind, as in git.
fn entry_class(mode: gix::object::tree::EntryMode) -> gix::object::tree::EntryKind {
    match mode.kind() {
        gix::object::tree::EntryKind::BlobExecutable => gix::object::tree::EntryKind::Blob,
        kind => kind,
    }
}

/// `ids` as one space-separated line of hex for a message.
#[cfg_attr(not(test), expect(dead_code, reason = "first caller in phase 13"))]
fn render_ids(ids: &[ObjectId]) -> String {
    ids.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::super::spawn::Git;
    use super::super::testing::{self, Scratch, T0, TICK, commit_all, criss_cross, git_ok, write};
    use super::super::{Error, ObjectId};
    use super::{AheadBehind, ChangeKind, Repo, TreeChange};

    /// The first line of a git command's stdout, without its newline.
    fn line(stdout: Vec<u8>) -> String {
        String::from_utf8(stdout)
            .expect("git printed UTF-8")
            .trim_end()
            .to_owned()
    }

    /// Runs `git <args>` in `dir` through wsx's own spawn helper.
    fn git_line(scratch: &Scratch, dir: &Path, args: &[&str]) -> String {
        let git = Git::new(scratch.env.clone());
        let stdout = git
            .run(dir, args)
            .unwrap_or_else(|err| panic!("git {args:?} in {}: {err}", dir.display()));
        line(stdout)
    }

    /// The whole stdout of `git <args>` in `dir`, run through wsx's spawn
    /// helper.
    fn git_stdout(scratch: &Scratch, dir: &Path, args: &[&str]) -> Vec<u8> {
        Git::new(scratch.env.clone())
            .run(dir, args)
            .unwrap_or_else(|err| panic!("git {args:?} in {}: {err}", dir.display()))
    }

    /// git's ahead/behind for `first` against `second`: the left and right
    /// counts of `git rev-list --left-right --count first...second`.
    fn git_ahead_behind(scratch: &Scratch, dir: &Path, first: &str, second: &str) -> AheadBehind {
        let range = format!("{first}...{second}");
        let printed = git_line(
            scratch,
            dir,
            &["rev-list", "--left-right", "--count", range.as_str()],
        );
        let counts: Vec<usize> = printed
            .split('\t')
            .map(|count| {
                count
                    .parse()
                    .unwrap_or_else(|err| panic!("count {count:?} in {printed:?}: {err}"))
            })
            .collect();
        assert_eq!(
            counts.len(),
            2,
            "rev-list --left-right --count {range} printed {printed:?}"
        );
        AheadBehind {
            ahead: counts[0],
            behind: counts[1],
        }
    }

    /// The ids a git command prints, one hex id per line.
    fn git_ids(scratch: &Scratch, dir: &Path, args: &[&str]) -> BTreeSet<String> {
        String::from_utf8(git_stdout(scratch, dir, args))
            .expect("git printed UTF-8")
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// git's file changes from `from` to `to`, parsed from
    /// `git diff-tree -r --no-renames --name-status -z` and sorted by path,
    /// then kind. A status letter other than A, D, M or T fails the test.
    fn git_tree_diff(scratch: &Scratch, dir: &Path, from: &str, to: &str) -> Vec<TreeChange> {
        let raw = git_stdout(
            scratch,
            dir,
            &[
                "diff-tree",
                "-r",
                "--no-renames",
                "--name-status",
                "-z",
                from,
                to,
            ],
        );
        let mut fields: Vec<&[u8]> = raw.split(|byte| *byte == 0).collect();
        if fields.last() == Some(&&b""[..]) {
            fields.pop();
        }
        assert_eq!(
            fields.len() % 2,
            0,
            "diff-tree {from} {to} printed an odd field count: {:?}",
            String::from_utf8_lossy(&raw)
        );
        let mut changes: Vec<TreeChange> = fields
            .chunks(2)
            .map(|pair| {
                let kind = match pair[0] {
                    b"A" => ChangeKind::Added,
                    b"D" => ChangeKind::Deleted,
                    b"M" => ChangeKind::Modified,
                    b"T" => ChangeKind::TypeChanged,
                    other => panic!(
                        "diff-tree {from} {to}: status {:?} in {:?}",
                        String::from_utf8_lossy(other),
                        String::from_utf8_lossy(&raw)
                    ),
                };
                TreeChange {
                    kind,
                    path: pair[1].to_vec(),
                }
            })
            .collect();
        changes.sort_by(|one, two| one.path.cmp(&two.path).then(one.kind.cmp(&two.kind)));
        changes
    }

    /// A `TreeChange` for the test's expected lists.
    fn change(kind: ChangeKind, path: &str) -> TreeChange {
        TreeChange {
            kind,
            path: path.as_bytes().to_vec(),
        }
    }

    /// The object id git names for `rev` in `dir`, from
    /// `testing::object_id` (`git rev-parse --verify`), never from gix.
    fn id(scratch: &Scratch, dir: &Path, rev: &str) -> ObjectId {
        testing::object_id(scratch, dir, rev).unwrap_or_else(|err| panic!("{err}"))
    }

    /// wsx's ids as the hex strings git prints.
    fn hex(ids: &BTreeSet<ObjectId>) -> BTreeSet<String> {
        ids.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn merge_base_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-base").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let canonical = repo_dir.canonicalize().expect("canonicalize fixture");
        let dot_git = canonical.join(".git");

        let repo = Repo::discover(&repo_dir.join("f")).expect("discover from f");
        assert_eq!(
            repo.worktree(),
            Some(canonical.as_path()),
            "worktree resolved from {}/f",
            repo_dir.display()
        );
        assert_eq!(
            repo.git_dir(),
            dot_git,
            "git dir against {}",
            dot_git.display()
        );
        assert_eq!(
            repo.common_dir(),
            dot_git,
            "common dir against {}",
            dot_git.display()
        );

        let from_git = git_line(&scratch, &repo_dir, &["merge-base", "main", "feat"]);
        let from_gix = repo
            .merge_base(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix merge-base main feat")
            .map(|id| id.to_string());
        assert_eq!(
            from_gix,
            Some(from_git.clone()),
            "gix merge-base main feat against git's {from_git}"
        );

        let all = git_line(
            &scratch,
            &repo_dir,
            &["merge-base", "--all", "main", "feat"],
        );
        let candidates: Vec<&str> = all.lines().collect();
        assert_eq!(
            candidates.len(),
            2,
            "git merge-base --all main feat printed {candidates:?}"
        );
        assert!(
            candidates.contains(&from_git.as_str()),
            "{from_git} is not among git merge-base --all's {candidates:?}"
        );
    }

    #[test]
    fn merge_base_moves_with_the_pair() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("merge-base-moves").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let f1 = git_line(&scratch, &repo_dir, &["rev-parse", "feat~3"]);
        let from_git = git_line(&scratch, &repo_dir, &["merge-base", "main", "feat~3"]);
        let moved = repo
            .merge_base(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat~3"),
            )
            .expect("gix merge-base main feat~3")
            .map(|id| id.to_string());
        assert_eq!(
            moved,
            Some(from_git.clone()),
            "gix merge-base main feat~3 against git's {from_git}"
        );
        assert_eq!(from_git, f1, "git merge-base main feat~3 against F1 {f1}");

        // git's single base for main/feat is also F1 (the newer of the two
        // criss-cross bases), so the answer must be moved by a pair below the
        // cross: main~2 is C1, an ancestor of feat, so the base becomes C1.
        let c1 = git_line(&scratch, &repo_dir, &["rev-parse", "main~2"]);
        let from_git_c1 = git_line(&scratch, &repo_dir, &["merge-base", "main~2", "feat"]);
        let other = repo
            .merge_base(
                &id(&scratch, &repo_dir, "main~2"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix merge-base main~2 feat")
            .map(|id| id.to_string());
        assert_eq!(
            other,
            Some(from_git_c1.clone()),
            "gix merge-base main~2 feat against git's {from_git_c1}"
        );
        assert_eq!(
            from_git_c1, c1,
            "git merge-base main~2 feat against C1 {c1}"
        );
        assert_ne!(
            moved, other,
            "merge-base main feat~3 {moved:?} against main~2 feat {other:?}"
        );
    }

    #[test]
    fn ahead_behind_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("ahead-behind").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        for (first, second) in [("main", "feat"), ("feat", "main"), ("main~1", "feat~2")] {
            let from_git = git_ahead_behind(&scratch, &repo_dir, first, second);
            let from_gix = repo
                .ahead_behind(
                    &id(&scratch, &repo_dir, first),
                    &id(&scratch, &repo_dir, second),
                )
                .unwrap_or_else(|err| panic!("gix ahead/behind {first} {second}: {err}"));
            assert_eq!(
                from_gix, from_git,
                "ahead/behind {first} {second}: gix {from_gix:?} against git {from_git:?}"
            );
        }

        let main_feat = repo
            .ahead_behind(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix ahead/behind main feat");
        assert_eq!(
            main_feat,
            AheadBehind {
                ahead: 2,
                behind: 3
            },
            "ahead/behind main feat: main-only M1, C2; feat-only F2, F3, F4"
        );
    }

    #[test]
    fn ahead_behind_changes_with_the_pair() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("ahead-behind-moves").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_git = git_ahead_behind(&scratch, &repo_dir, "main", "feat~3");
        let moved = repo
            .ahead_behind(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat~3"),
            )
            .expect("gix ahead/behind main feat~3");
        assert_eq!(
            moved, from_git,
            "ahead/behind main feat~3: gix {moved:?} against git {from_git:?}"
        );
        assert_eq!(
            moved,
            AheadBehind {
                ahead: 3,
                behind: 0
            },
            "ahead/behind main feat~3: F1 is an ancestor of main"
        );

        let main_feat = repo
            .ahead_behind(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix ahead/behind main feat");
        assert_ne!(
            moved, main_feat,
            "ahead/behind main feat~3 {moved:?} against main feat {main_feat:?}"
        );
    }

    #[test]
    fn range_walk_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-walk").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let walked = hex(&repo
            .range_walk(
                &[id(&scratch, &repo_dir, "feat")],
                &[id(&scratch, &repo_dir, "main")],
            )
            .expect("gix walk feat --not main"));
        let from_git = git_ids(&scratch, &repo_dir, &["rev-list", "feat", "--not", "main"]);
        assert_eq!(
            walked, from_git,
            "walk feat --not main: gix against git rev-list"
        );

        let subjects: BTreeSet<String> = walked
            .iter()
            .map(|id| git_line(&scratch, &repo_dir, &["log", "-1", "--format=%s", id]))
            .collect();
        let expected: BTreeSet<String> = ["f2 merge main", "f3 skewed", "f4 feat"]
            .map(str::to_owned)
            .into();
        assert_eq!(
            subjects, expected,
            "subjects of walk feat --not main {walked:?}"
        );
    }

    #[test]
    fn range_walk_changes_with_the_hidden_tip() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("range-walk-moves").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let moved = hex(&repo
            .range_walk(
                &[id(&scratch, &repo_dir, "feat")],
                &[id(&scratch, &repo_dir, "feat~3")],
            )
            .expect("gix walk feat --not feat~3"));
        let from_git = git_ids(
            &scratch,
            &repo_dir,
            &["rev-list", "feat", "--not", "feat~3"],
        );
        assert_eq!(
            moved, from_git,
            "walk feat --not feat~3: gix against git rev-list"
        );
        let c1 = git_line(&scratch, &repo_dir, &["rev-parse", "main~2"]);
        let mut expected = git_ids(&scratch, &repo_dir, &["rev-list", "feat", "--not", "main"]);
        expected.insert(c1);
        assert_eq!(moved, expected, "walk feat --not feat~3 is C1, F2, F3, F4");

        let walked = hex(&repo
            .range_walk(
                &[id(&scratch, &repo_dir, "feat")],
                &[id(&scratch, &repo_dir, "main")],
            )
            .expect("gix walk feat --not main"));
        assert_ne!(
            moved, walked,
            "walk feat --not feat~3 against feat --not main"
        );
    }

    /// `Repo::path_added_by` follows first parents (D-31): `.wsx.conf`
    /// added in C2 and modified in C3 is C2's from C3; removed in C4 it is
    /// none from C4; added again in C5 it is C5's; a path a merged side
    /// branch brings is the merge commit's, while the merge keeps C5 for
    /// `.wsx.conf`; a path in the root commit is the root's; a tip without
    /// the path gives none.
    #[test]
    fn path_added_by_follows_first_parents() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("path-added-by").expect("create scratch");
        let dir = scratch.root.join("repo");
        std::fs::create_dir(&dir).unwrap_or_else(|err| panic!("create repo: {err}"));
        let git = |args: &[&str]| {
            git_ok(&scratch, &dir, args).unwrap_or_else(|err| panic!("{err}"));
        };
        let commit = |path: &str, content: Option<&[u8]>, epoch: i64| -> ObjectId {
            match content {
                Some(content) => {
                    write(&dir.join(path), content).unwrap_or_else(|err| panic!("{err}"))
                }
                None => std::fs::remove_file(dir.join(path))
                    .unwrap_or_else(|err| panic!("remove {path}: {err}")),
            }
            commit_all(&scratch, &dir, path, epoch).unwrap_or_else(|err| panic!("{err}"));
            id(&scratch, &dir, "HEAD")
        };
        let manifest: &[u8] = b".wsx.conf";
        git(&["init", "-q", "-b", "main"]);
        let c1 = commit("root.txt", Some(b"root\n"), T0);
        let c2 = commit(".wsx.conf", Some(b"only notes\n"), T0 + TICK);
        let c3 = commit(
            ".wsx.conf",
            Some(b"only notes\nonly scratch\n"),
            T0 + 2 * TICK,
        );
        let c4 = commit(".wsx.conf", None, T0 + 3 * TICK);
        let c5 = commit(".wsx.conf", Some(b"only notes\n"), T0 + 4 * TICK);
        git(&["switch", "-q", "-c", "side"]);
        commit("side.txt", Some(b"side\n"), T0 + 5 * TICK);
        git(&["switch", "-q", "main"]);
        commit("main.txt", Some(b"main\n"), T0 + 6 * TICK);
        git(&["merge", "-q", "--no-ff", "--no-edit", "side"]);
        let merge = id(&scratch, &dir, "HEAD");

        let repo = Repo::discover(&dir).expect("discover fixture");
        let added = |tip: &ObjectId, path: &[u8]| {
            repo.path_added_by(tip, path)
                .unwrap_or_else(|err| panic!("path_added_by {tip}: {err}"))
        };
        assert_eq!(added(&c3, manifest), Some(c2.clone()), "modified in C3");
        assert_eq!(added(&c2, manifest), Some(c2.clone()), "added in C2");
        assert_eq!(added(&c4, manifest), None, "removed in C4");
        assert_eq!(added(&c5, manifest), Some(c5.clone()), "added again in C5");
        assert_eq!(added(&merge, b"side.txt"), Some(merge.clone()), "the merge");
        assert_eq!(added(&merge, manifest), Some(c5), "the merge keeps C5's");
        assert_eq!(added(&c3, b"root.txt"), Some(c1.clone()), "the root commit");
        assert_eq!(added(&c1, manifest), None, "the root lacks it");
    }

    /// `Repo::path_added_by` stops at a shallow clone's boundary: in a
    /// four-commit history whose `.wsx.conf` was added by the second, a
    /// depth-3 clone ends at that commit, whose parent is absent, so whether
    /// it added the file cannot be told and the answer is none, not an error
    /// over the absent parent. Control: a depth-4 clone, which holds the
    /// parent, names the commit.
    #[test]
    fn path_added_by_stops_at_a_shallow_boundary() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("path-added-by-shallow").expect("create scratch");
        let origin = scratch.root.join("origin");
        std::fs::create_dir(&origin).unwrap_or_else(|err| panic!("create origin: {err}"));
        git_ok(&scratch, &origin, ["init", "-q", "-b", "main"])
            .unwrap_or_else(|err| panic!("{err}"));
        let files: [(&str, &[u8]); 4] = [
            ("root.txt", b"root\n"),
            (".wsx.conf", b"only notes\n"),
            ("a.txt", b"a\n"),
            ("b.txt", b"b\n"),
        ];
        for (step, (path, content)) in (0_i64..).zip(files) {
            write(&origin.join(path), content).unwrap_or_else(|err| panic!("{err}"));
            commit_all(&scratch, &origin, path, T0 + step * TICK)
                .unwrap_or_else(|err| panic!("{err}"));
        }
        let added = id(&scratch, &origin, "HEAD~2");
        let url = format!("file://{}", origin.display());
        let clone = |name: &str, depth: &str| {
            git_ok(
                &scratch,
                &scratch.root,
                ["clone", "-q", "--depth", depth, url.as_str(), name],
            )
            .unwrap_or_else(|err| panic!("{err}"));
            let dir = scratch.root.join(name);
            let repo = Repo::discover(&dir).expect("discover clone");
            let tip = id(&scratch, &dir, "HEAD");
            repo.path_added_by(&tip, b".wsx.conf")
                .unwrap_or_else(|err| panic!("path_added_by in {name}: {err}"))
        };
        assert_eq!(clone("shallow", "3"), None, "the boundary hides the parent");
        assert_eq!(
            clone("deep", "4"),
            Some(added),
            "the parent is in the clone"
        );
    }

    #[test]
    fn tree_diff_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_gix = repo
            .tree_diff(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix diff main feat");
        let from_git = git_tree_diff(&scratch, &repo_dir, "main", "feat");
        assert_eq!(
            from_gix, from_git,
            "diff main feat: gix against git diff-tree --no-renames"
        );

        // The rename f/x -> f/z is a deletion plus an addition, and the file
        // p replaced by a symlink is a type change.
        let expected = vec![
            change(ChangeKind::Modified, "b.txt"),
            change(ChangeKind::Deleted, "f/x"),
            change(ChangeKind::Added, "f/z"),
            change(ChangeKind::Deleted, "new/y"),
            change(ChangeKind::TypeChanged, "p"),
            change(ChangeKind::Added, "q"),
        ];
        assert_eq!(
            from_gix, expected,
            "diff main feat against the fixture's changes"
        );
    }

    #[test]
    fn tree_diff_changes_with_the_pair() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff-moves").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let moved = repo
            .tree_diff(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat~3"),
            )
            .expect("gix diff main feat~3");
        let from_git = git_tree_diff(&scratch, &repo_dir, "main", "feat~3");
        assert_eq!(
            moved, from_git,
            "diff main feat~3: gix against git diff-tree --no-renames"
        );
        assert!(!moved.is_empty(), "diff main feat~3 is empty");

        let main_feat = repo
            .tree_diff(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix diff main feat");
        assert_ne!(
            moved, main_feat,
            "diff main feat~3 {moved:?} against main feat {main_feat:?}"
        );
    }

    #[test]
    fn tree_diff_of_a_revision_with_itself_is_empty() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff-self").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_gix = repo
            .tree_diff(
                &id(&scratch, &repo_dir, "feat"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix diff feat feat");
        assert_eq!(
            from_gix,
            Vec::<TreeChange>::new(),
            "diff feat feat from gix"
        );
        let raw = git_stdout(
            &scratch,
            &repo_dir,
            &[
                "diff-tree",
                "-r",
                "--no-renames",
                "--name-status",
                "-z",
                "feat",
                "feat",
            ],
        );
        assert_eq!(
            String::from_utf8_lossy(&raw),
            "",
            "git diff-tree feat feat printed something"
        );
    }

    /// A commit made in a fresh repository `<root>/other`, checked with
    /// `git cat-file -e` to be missing from `repo_dir`.
    fn missing_commit(scratch: &Scratch, repo_dir: &Path) -> ObjectId {
        let other_dir = scratch.root.join("other");
        std::fs::create_dir_all(&other_dir)
            .unwrap_or_else(|err| panic!("create {}: {err}", other_dir.display()));
        git_ok(scratch, &other_dir, ["init", "-q", "-b", "main"]).expect("git init other");
        write(&other_dir.join("x.txt"), b"x\n").expect("write x.txt");
        commit_all(scratch, &other_dir, "other", T0).expect("commit in other");
        let missing = id(scratch, &other_dir, "HEAD");
        let hex = missing.to_string();
        let present = testing::git(scratch, repo_dir, ["cat-file", "-e", hex.as_str()])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_ne!(
            present.status.code(),
            Some(0),
            "{hex} from <root>/other exists in {}",
            repo_dir.display()
        );
        missing
    }

    /// `git diff-tree -r <from> <to>` in `dir` refuses the pair; returns
    /// git's stderr for a failure message.
    fn git_refuses_diff_tree(scratch: &Scratch, dir: &Path, from: &str, to: &str) -> String {
        let output = testing::git(scratch, dir, ["diff-tree", "-r", from, to])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_ne!(
            output.status.code(),
            Some(0),
            "git diff-tree -r {from} {to} accepted the pair, printing {:?}",
            String::from_utf8_lossy(&output.stdout)
        );
        String::from_utf8_lossy(&output.stderr)
            .trim_end()
            .to_owned()
    }

    /// The rendering of `tree_diff(from, to)`'s `Error::Gix`; fails the
    /// test on success or another error variant.
    fn tree_diff_refusal(repo: &Repo, from: &ObjectId, to: &ObjectId, git: &str) -> String {
        match repo.tree_diff(from, to) {
            Err(err @ Error::Gix { .. }) => err.to_string(),
            other => panic!(
                "tree_diff({from}, {to}): expected Error::Gix, got {other:?}; git refused with {git}"
            ),
        }
    }

    /// Asserts `rendered` is `tree of <hex>: ` followed by gix's message.
    fn assert_tree_of_refusal(rendered: &str, hex: &str) {
        let prefix = format!("tree of {hex}: ");
        assert!(
            rendered
                .strip_prefix(prefix.as_str())
                .is_some_and(|message| !message.is_empty()),
            "tree_diff rendered {rendered:?}, not {prefix:?} and gix's message"
        );
    }

    /// A tree id is its own tree, as `git diff-tree <tree> <commit>` takes it.
    #[test]
    fn tree_diff_from_a_tree_id_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff-tree-id").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let tree = id(&scratch, &repo_dir, "main^{tree}");
        let from_git = git_tree_diff(&scratch, &repo_dir, &tree.to_string(), "feat");
        assert!(!from_git.is_empty(), "git diff-tree {tree} feat is empty");
        let from_wsx = repo
            .tree_diff(&tree, &id(&scratch, &repo_dir, "feat"))
            .unwrap_or_else(|err| panic!("tree_diff from tree {tree}: {err}"));
        assert_eq!(
            from_wsx, from_git,
            "diff {tree} feat: wsx against git diff-tree --no-renames"
        );
    }

    /// An annotated tag peels to its commit's tree, as `git diff-tree <tag>
    /// <commit>` peels it.
    #[test]
    fn tree_diff_from_an_annotated_tag_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff-tag").expect("create scratch");
        let repo_dir = tagged_criss_cross(&scratch);
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let tag = id(&scratch, &repo_dir, "v1");
        let from_git = git_tree_diff(&scratch, &repo_dir, &tag.to_string(), "feat");
        assert!(!from_git.is_empty(), "git diff-tree v1 feat is empty");
        let from_wsx = repo
            .tree_diff(&tag, &id(&scratch, &repo_dir, "feat"))
            .unwrap_or_else(|err| panic!("tree_diff from tag v1 {tag}: {err}"));
        assert_eq!(
            from_wsx, from_git,
            "diff v1 feat: wsx against git diff-tree --no-renames"
        );
    }

    #[test]
    fn tree_diff_refuses_a_blob_as_git_does() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff-blob").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let blob = id(&scratch, &repo_dir, "main:a.txt");
        let hex = blob.to_string();
        let git = git_refuses_diff_tree(&scratch, &repo_dir, &hex, "feat");
        let rendered = tree_diff_refusal(&repo, &blob, &id(&scratch, &repo_dir, "feat"), &git);
        assert_tree_of_refusal(&rendered, &hex);
    }

    #[test]
    fn tree_diff_refuses_a_missing_object_as_git_does() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff-missing").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let missing = missing_commit(&scratch, &repo_dir);
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let hex = missing.to_string();
        let git = git_refuses_diff_tree(&scratch, &repo_dir, &hex, "feat");
        let rendered = tree_diff_refusal(&repo, &missing, &id(&scratch, &repo_dir, "feat"), &git);
        assert_tree_of_refusal(&rendered, &hex);
    }

    #[test]
    fn tree_diff_refuses_a_sha1_id_in_a_sha256_repository() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tree-diff-sha1-in-sha256").expect("create scratch");
        let sha1_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let sha256_dir = scratch.root.join("sha256");
        let sha256_arg = sha256_dir.to_str().expect("UTF-8 scratch path");
        git_ok(
            &scratch,
            &scratch.root,
            [
                "init",
                "-q",
                "-b",
                "main",
                "--object-format=sha256",
                sha256_arg,
            ],
        )
        .expect("git init --object-format=sha256");
        write(&sha256_dir.join("a.txt"), b"a\n").expect("write a.txt");
        commit_all(&scratch, &sha256_dir, "first", T0).expect("commit in sha256");
        let repo = Repo::discover(&sha256_dir).expect("discover the SHA-256 fixture");

        let sha1 = id(&scratch, &sha1_dir, "main");
        let head = id(&scratch, &sha256_dir, "HEAD");
        assert_eq!(head.to_string().len(), 64, "{head} is not a SHA-256 id");
        let git = git_refuses_diff_tree(&scratch, &sha256_dir, &sha1.to_string(), "HEAD");
        assert_eq!(
            tree_diff_refusal(&repo, &sha1, &head, &git),
            format!("read object id {sha1}: a sha1 id in a sha256 repository")
        );
    }

    #[test]
    fn a_commit_with_itself_is_its_own_merge_base_and_level() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("self-pair").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let f4 = git_line(&scratch, &repo_dir, &["rev-parse", "feat"]);
        let from_git = git_line(&scratch, &repo_dir, &["merge-base", "feat", "feat"]);
        let from_gix = repo
            .merge_base(
                &id(&scratch, &repo_dir, "feat"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix merge-base feat feat")
            .map(|id| id.to_string());
        assert_eq!(
            from_gix,
            Some(from_git.clone()),
            "merge-base feat feat: gix against git's {from_git}"
        );
        assert_eq!(from_git, f4, "git merge-base feat feat against F4 {f4}");

        let level_git = git_ahead_behind(&scratch, &repo_dir, "feat", "feat");
        let level = repo
            .ahead_behind(
                &id(&scratch, &repo_dir, "feat"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix ahead/behind feat feat");
        assert_eq!(
            level, level_git,
            "ahead/behind feat feat: gix {level:?} against git {level_git:?}"
        );
        assert_eq!(
            level,
            AheadBehind {
                ahead: 0,
                behind: 0
            },
            "ahead/behind feat feat"
        );
    }

    #[test]
    fn parent_and_child_share_the_parent_as_merge_base() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("parent-child").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let parent = git_line(&scratch, &repo_dir, &["rev-parse", "main~1"]);
        let from_git = git_line(&scratch, &repo_dir, &["merge-base", "main~1", "main"]);
        let from_gix = repo
            .merge_base(
                &id(&scratch, &repo_dir, "main~1"),
                &id(&scratch, &repo_dir, "main"),
            )
            .expect("gix merge-base main~1 main")
            .map(|id| id.to_string());
        assert_eq!(
            from_gix,
            Some(from_git.clone()),
            "merge-base main~1 main: gix against git's {from_git}"
        );
        assert_eq!(
            from_git, parent,
            "git merge-base main~1 main against main~1 {parent}"
        );

        let step_git = git_ahead_behind(&scratch, &repo_dir, "main", "main~1");
        let step = repo
            .ahead_behind(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "main~1"),
            )
            .expect("gix ahead/behind main main~1");
        assert_eq!(
            step, step_git,
            "ahead/behind main main~1: gix {step:?} against git {step_git:?}"
        );
        assert_eq!(
            step,
            AheadBehind {
                ahead: 1,
                behind: 0
            },
            "ahead/behind main main~1"
        );
    }

    #[test]
    fn unrelated_histories_have_no_merge_base() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("unrelated").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        git_ok(&scratch, &repo_dir, ["switch", "-q", "--orphan", "lone"])
            .expect("switch to orphan branch lone");
        write(&repo_dir.join("lone.txt"), b"lone\n").expect("write lone.txt");
        commit_all(&scratch, &repo_dir, "l1 lone", T0 + 7 * TICK).expect("commit on lone");
        git_ok(&scratch, &repo_dir, ["switch", "-q", "main"]).expect("switch back to main");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_gix = repo
            .merge_base(
                &id(&scratch, &repo_dir, "main"),
                &id(&scratch, &repo_dir, "lone"),
            )
            .expect("gix merge-base main lone");
        assert_eq!(from_gix, None, "merge-base main lone from gix");

        let from_git = Git::new(scratch.env.clone()).run(&repo_dir, ["merge-base", "main", "lone"]);
        match from_git {
            Err(Error::GitFailed {
                status: Some(1),
                ref stderr,
                ..
            }) => assert_eq!(
                String::from_utf8_lossy(stderr),
                "",
                "git merge-base main lone stderr"
            ),
            other => panic!("git merge-base main lone: expected exit 1, got {other:?}"),
        }
    }

    #[test]
    fn range_walk_with_every_tip_hidden_is_empty() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("walk-hidden").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let walked = repo
            .range_walk(
                &[id(&scratch, &repo_dir, "feat")],
                &[id(&scratch, &repo_dir, "feat")],
            )
            .expect("gix walk feat --not feat");
        assert_eq!(walked, BTreeSet::new(), "walk feat --not feat from gix");
        let from_git = git_stdout(&scratch, &repo_dir, &["rev-list", "feat", "--not", "feat"]);
        assert_eq!(
            String::from_utf8_lossy(&from_git),
            "",
            "git rev-list feat --not feat printed something"
        );
    }

    #[test]
    fn range_walk_without_tips_is_empty() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("walk-no-tips").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let walked = repo
            .range_walk(&[], &[id(&scratch, &repo_dir, "main")])
            .expect("gix walk --not main");
        assert_eq!(walked, BTreeSet::new(), "walk --not main from gix");
        let from_git = git_stdout(&scratch, &repo_dir, &["rev-list", "--not", "main"]);
        assert_eq!(
            String::from_utf8_lossy(&from_git),
            "",
            "git rev-list --not main printed something"
        );
    }

    /// With no tips, a hidden id that names no object is still refused, as
    /// `git rev-list --not <id>` refuses it, rather than read as the empty
    /// walk.
    #[test]
    fn range_walk_without_tips_refuses_a_missing_hidden_id() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("walk-no-tips-missing").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let missing = missing_commit(&scratch, &repo_dir);
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let hex = missing.to_string();
        let from_git = testing::git(&scratch, &repo_dir, ["rev-list", "--not", hex.as_str()])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_ne!(
            from_git.status.code(),
            Some(0),
            "git rev-list --not {hex} accepted the missing id, printing {:?}",
            String::from_utf8_lossy(&from_git.stdout)
        );

        let prefix = format!("peel {hex} to a commit: ");
        match repo.range_walk(&[], std::slice::from_ref(&missing)) {
            Err(err @ Error::Gix { .. }) => {
                let rendered = err.to_string();
                assert!(
                    rendered
                        .strip_prefix(prefix.as_str())
                        .is_some_and(|message| !message.is_empty()),
                    "walk --not {hex} rendered {rendered:?}, not {prefix:?} and gix's message"
                );
            }
            other => panic!(
                "walk --not {hex}: expected Error::Gix, got {other:?}; git refused with {}",
                String::from_utf8_lossy(&from_git.stderr).trim_end()
            ),
        }
    }

    /// The criss-cross fixture with the annotated tag `v1` on `main`,
    /// checked by git to be a tag object, not a commit.
    fn tagged_criss_cross(scratch: &Scratch) -> std::path::PathBuf {
        let repo_dir = criss_cross(scratch).expect("build criss-cross fixture");
        git_ok(scratch, &repo_dir, ["tag", "-a", "v1", "-m", "v1", "main"])
            .expect("git tag -a v1 main");
        assert_eq!(
            git_line(scratch, &repo_dir, &["cat-file", "-t", "v1"]),
            "tag",
            "v1 must be an annotated tag object"
        );
        repo_dir
    }

    /// An annotated tag as the hidden revision hides the commit it points
    /// to, as in `git rev-list feat --not v1`. Control: git's answer differs
    /// from the walk with nothing hidden, so a hidden tag silently ignored
    /// cannot pass.
    #[test]
    fn range_walk_hides_an_annotated_tag_like_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("walk-hidden-tag").expect("create scratch");
        let repo_dir = tagged_criss_cross(&scratch);
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_git = git_ids(&scratch, &repo_dir, &["rev-list", "feat", "--not", "v1"]);
        let unhidden = git_ids(&scratch, &repo_dir, &["rev-list", "feat"]);
        assert_ne!(
            from_git, unhidden,
            "git rev-list feat --not v1 must hide commits"
        );
        let walked = hex(&repo
            .range_walk(
                &[id(&scratch, &repo_dir, "feat")],
                &[id(&scratch, &repo_dir, "v1")],
            )
            .expect("gix walk feat --not v1"));
        assert_eq!(
            walked, from_git,
            "walk feat --not v1: gix against git rev-list"
        );
    }

    /// An annotated tag as a tip walks from the commit it points to, as
    /// `git rev-list v1` does.
    #[test]
    fn range_walk_from_an_annotated_tag_matches_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("walk-tag-tip").expect("create scratch");
        let repo_dir = tagged_criss_cross(&scratch);
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_git = git_ids(&scratch, &repo_dir, &["rev-list", "v1"]);
        let walked = hex(&repo
            .range_walk(&[id(&scratch, &repo_dir, "v1")], &[])
            .expect("gix walk v1"));
        assert_eq!(walked, from_git, "walk v1: gix against git rev-list");
    }

    /// An annotated tag is peeled for merge-base and ahead/behind, giving
    /// git's answers.
    #[test]
    fn merge_base_and_ahead_behind_peel_an_annotated_tag_like_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tag-merge-base").expect("create scratch");
        let repo_dir = tagged_criss_cross(&scratch);
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_git = git_line(&scratch, &repo_dir, &["merge-base", "v1", "feat"]);
        let from_gix = repo
            .merge_base(
                &id(&scratch, &repo_dir, "v1"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix merge-base v1 feat")
            .map(|id| id.to_string());
        assert_eq!(
            from_gix,
            Some(from_git.clone()),
            "merge-base v1 feat: gix against git's {from_git}"
        );

        let level_git = git_ahead_behind(&scratch, &repo_dir, "v1", "feat");
        let level = repo
            .ahead_behind(
                &id(&scratch, &repo_dir, "v1"),
                &id(&scratch, &repo_dir, "feat"),
            )
            .expect("gix ahead/behind v1 feat");
        assert_eq!(
            level, level_git,
            "ahead/behind v1 feat: gix {level:?} against git {level_git:?}"
        );
    }

    #[test]
    fn an_executable_bit_change_is_a_modification() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("exec-bit").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let a_txt = repo_dir.join("a.txt");
        std::fs::set_permissions(&a_txt, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap_or_else(|err| panic!("chmod 755 {}: {err}", a_txt.display()));
        commit_all(&scratch, &repo_dir, "c3 exec", T0 + 7 * TICK).expect("commit the mode change");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let from_gix = repo
            .tree_diff(
                &id(&scratch, &repo_dir, "main~1"),
                &id(&scratch, &repo_dir, "main"),
            )
            .expect("gix diff main~1 main");
        let from_git = git_tree_diff(&scratch, &repo_dir, "main~1", "main");
        assert_eq!(
            from_gix, from_git,
            "diff main~1 main: gix against git diff-tree --no-renames"
        );
        assert_eq!(
            from_gix,
            vec![change(ChangeKind::Modified, "a.txt")],
            "diff main~1 main after chmod +x a.txt"
        );
    }

    #[test]
    fn repeated_reads_return_equal_values() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("repeated").expect("create scratch");
        let repo_dir = criss_cross(&scratch).expect("build criss-cross fixture");
        let repo = Repo::discover(&repo_dir).expect("discover fixture");

        let (main, feat) = (
            id(&scratch, &repo_dir, "main"),
            id(&scratch, &repo_dir, "feat"),
        );
        let base = || {
            repo.merge_base(&main, &feat)
                .expect("gix merge-base main feat")
        };
        let (first, second) = (base(), base());
        assert_eq!(
            first, second,
            "merge-base main feat twice: {first:?} then {second:?}"
        );

        let level = || {
            repo.ahead_behind(&main, &feat)
                .expect("gix ahead/behind main feat")
        };
        let (first, second) = (level(), level());
        assert_eq!(
            first, second,
            "ahead/behind main feat twice: {first:?} then {second:?}"
        );

        let walk = || {
            repo.range_walk(std::slice::from_ref(&feat), std::slice::from_ref(&main))
                .expect("gix walk feat --not main")
        };
        let (first, second) = (walk(), walk());
        assert_eq!(
            first, second,
            "walk feat --not main twice: {first:?} then {second:?}"
        );

        let diff = || repo.tree_diff(&main, &feat).expect("gix diff main feat");
        let (first, second) = (diff(), diff());
        assert_eq!(
            first, second,
            "diff main feat twice: {first:?} then {second:?}"
        );
    }
}
