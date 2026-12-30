//! The landed check `wsx rm` asks before it deletes a branch (WTREE-04):
//! whether every non-personal change the branch made since its fork from
//! the workspace branch is on the local integration ref (D-16 as amended by
//! D-22). Only local refs are read; nothing is fetched (D-15).

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::git::{self, Git, ObjectId, Patch, Repo};
use crate::model::Model;

/// Whether the branch's own changes are on the integration ref.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Every own non-personal change is on the integration ref, found as
    /// the `Landed` names.
    Landed(Landed),
    /// Some own non-personal change is not on the integration ref.
    NotLanded {
        /// The own non-personal paths whose content differs between the
        /// branch tip and the integration tip, in byte order.
        paths: Vec<Vec<u8>>,
        /// The own commits not on the integration ref, newest first, as
        /// `git rev-list` lists them: the non-merge commits and the merges
        /// carrying a change of their own.
        commits: Vec<ObjectId>,
    },
}

/// How the branch's own changes were found on the integration ref.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Landed {
    /// The branch changed no non-personal path of its own.
    NoChanges,
    /// Every own non-personal path is identical at the integration tip.
    Content,
    /// The combined patch of the own paths since the squash base matches an
    /// integration commit's patch-id and diff text: a squash merge.
    Squash,
    /// Each own commit not on the integration ref matches an integration
    /// commit's patch-id and diff text on the own paths, one of its own for
    /// each: a rebase merge.
    Commits,
    /// Every own commit is on the integration ref: a merge landed them,
    /// and a later integration edit changed an own path (D-32).
    Merge,
}

impl Landed {
    /// The name `wsx rm`'s JSON payload gives this method.
    pub(crate) fn kind(self) -> &'static str {
        match self {
            Landed::NoChanges => "no_changes",
            Landed::Content => "content",
            Landed::Squash => "squash",
            Landed::Commits => "commits",
            Landed::Merge => "merge",
        }
    }
}

/// `check_sharing` for one branch, with integration patches of its own.
pub(crate) fn check(
    repo: &Repo,
    git: &Git,
    model: &Model,
    tip: &ObjectId,
    target: Option<&ObjectId>,
) -> Result<Verdict, git::Error> {
    let mut patches = IntegrationPatches::default();
    check_sharing(repo, git, model, tip, target, &mut patches)
}

/// The integration side's patches, shared by the branches one run judges:
/// diffing that range is the check's dominant cost, and it depends only on
/// the integration tip and its merge-base with the branch (D-07).
#[derive(Default)]
pub(crate) struct IntegrationPatches {
    /// Keyed by the integration tip and the merge-base. A range since an
    /// older base holds patches a newer branch started from, so it could
    /// call a branch landed that is not.
    read: HashMap<(ObjectId, ObjectId), PatchTexts>,
}

/// Whether branch tip `tip`'s own non-personal changes are on `model`'s
/// integration tip `I`, the local `<base-remote>/<integration>` ref, never
/// fetched (D-15); `target` is the branch's record, `None` without one.
///
/// The fork `F` is `target` when it is an ancestor of `tip`, else the
/// merge-base of `I` and `tip`, which counts workspace-only changes as the
/// branch's own and so can only refuse; no fork is not landed. The branch's
/// own commits are its non-merge commits since `F` less what it absorbed
/// from the workspace branch (`absorbed`): a merge on the workspace's line
/// whole, though what its other parents brought in stays the branch's own
/// (`Absorbed::kept`), and an update merge only what that merge brought in (D-31), so a
/// change of the branch's own that the workspace branch already held,
/// through `wsx land`, stays its own and is still judged. A merge of its
/// own counts too when it carries a change of its own (`carrying_merges`),
/// such as a conflict resolved in `wsx update`'s merge. `P`, the
/// non-personal paths the own commits and carrying merges change, empty is
/// `Landed::NoChanges`; every `P`
/// path identical at `I` is `Landed::Content`; the patch-id of the change
/// to `P` from the squash base (the newest absorbed entry from which none
/// of the own commits is reachable, else the next older one, else `F`,
/// because a `wsx land` merge an update merge brought in already holds own
/// commits, and a base holding one would leave that change out of the
/// combined patch, D-16: the change since the fork) among those of `I`'s
/// non-merge commits since its merge-base with `tip` that `tip` does not hold itself, as often as the own commits have it (`vouched`, D-49), is `Landed::Squash`; every own commit
/// and carrying merge on `I` is `Landed::Merge` (D-32); every non-empty `P`-limited patch-id of the own
/// commits not on `I` among them, as often as all own commits have it and not counting commits `tip` holds
/// itself (D-49), with no carrying merge off `I`, is `Landed::Commits` (RESEARCH Pattern 5's
/// order, D-16 as amended by D-22); otherwise not landed with the `P` paths
/// that differ and the own commits not on `I`, which `wsx rm --force` lists
/// as discarded (D-17). The integration patches are read into `patches`
/// the first time a merge-base needs them.
pub(crate) fn check_sharing(
    repo: &Repo,
    git: &Git,
    model: &Model,
    tip: &ObjectId,
    target: Option<&ObjectId>,
    patches: &mut IntegrationPatches,
) -> Result<Verdict, git::Error> {
    let integration = &model.integration.tip;
    let Some(fork) = fork(repo, git, integration, tip, target)? else {
        return Ok(Verdict::NotLanded {
            paths: Vec::new(),
            commits: Vec::new(),
        });
    };
    let absorbed = absorbed(repo, git, &model.workspace_tip, tip, &fork)?;
    let not: Vec<ObjectId> = std::iter::once(fork.clone())
        .chain(absorbed.whole.iter().cloned())
        .collect();
    let own = own_commits(repo, git, tip, &fork, &not, &absorbed)?;
    let (carrying, merge_paths) = carrying_merges(repo, git, model, tip, &fork, &not, &absorbed)?;
    let paths: Vec<Vec<u8>> = repo
        .changed_paths(git, &own)?
        .into_iter()
        .filter(|path| !model.is_personal(path))
        .chain(merge_paths)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if paths.is_empty() {
        return Ok(Verdict::Landed(Landed::NoChanges));
    }
    let differing_paths = differing(repo, tip, integration, &paths)?;
    if differing_paths.is_empty() {
        return Ok(Verdict::Landed(Landed::Content));
    }
    let landed = integration_patch_ids(repo, git, integration, tip, patches)?;
    let own_and_carrying: Vec<ObjectId> = own.iter().chain(&carrying).cloned().collect();
    let bases = squash_bases(repo, git, &fork, &absorbed, &own_and_carrying)?;
    let base = bases[0];
    let theirs: HashSet<ObjectId> = repo
        .commits_not_on(git, integration, std::slice::from_ref(tip))?
        .into_iter()
        .collect();
    let own_patches = repo.patch_ids(git, &own, &paths)?;
    let each: Vec<&Patch> = own_patches.iter().map(|(_, patch)| patch).collect();
    if let Some(combined) = repo.patch_id_of(git, base, tip, &paths)?
        && vouched(landed, &combined, &each, 0, &theirs)
    {
        let alike: HashSet<_> = own_patches
            .iter()
            .filter(|(_, patch)| *patch == combined)
            .map(|(commit, _)| commit)
            .collect();
        // An arrival at the final state and an alike patch can be different
        // commits. Only arrivals already counted as alike share their copy.
        let candidates = own_and_carrying
            .iter()
            .filter(|commit| !alike.contains(commit));
        let matches_final_patch = |commit: &ObjectId| -> Result<bool, git::Error> {
            let mut historical_base = &fork;
            for earlier_base in &bases[..bases.len() - 1] {
                if repo.is_ancestor(git, earlier_base, commit)? {
                    historical_base = earlier_base;
                    break;
                }
            }
            if historical_base == base {
                return Ok(differing(repo, commit, tip, &paths)?.is_empty());
            }
            let patch = repo.patch_id_of(git, historical_base, commit, &paths)?;
            Ok(patch.as_ref() == Some(&combined))
        };
        let extra = arrivals(repo, git, candidates, matches_final_patch)?;
        if vouched(landed, &combined, &each, extra, &theirs) {
            return Ok(Verdict::Landed(Landed::Squash));
        }
    }
    let carrying: HashSet<ObjectId> = carrying.into_iter().collect();
    let own_and_carrying: HashSet<ObjectId> = own_and_carrying.into_iter().collect();
    let unlanded: Vec<ObjectId> = repo
        .commits_not_on(git, tip, &[integration.clone(), fork.clone()])?
        .into_iter()
        .filter(|commit| own_and_carrying.contains(commit))
        .collect();
    if unlanded.is_empty() {
        return Ok(Verdict::Landed(Landed::Merge));
    }
    if !unlanded.iter().any(|commit| carrying.contains(commit)) {
        let landed_each = own_patches
            .iter()
            .filter(|(commit, _)| unlanded.contains(commit))
            .all(|(_, patch)| vouched(landed, patch, &each, 0, &theirs));
        if landed_each {
            return Ok(Verdict::Landed(Landed::Commits));
        }
    }
    Ok(Verdict::NotLanded {
        paths: differing_paths,
        commits: unlanded,
    })
}

/// The squash step uses the newest of `absorbed`'s entries from which
/// none of `own` (the own commits and the carrying merges) is reachable,
/// else `fork`. An entry that holds an own
/// commit, such as a `wsx land` merge an update merge brought in, would
/// leave that commit's change out of the combined patch, so it is skipped.
/// Keep earlier eligible bases so a later update cannot erase an arrival.
fn squash_bases<'a>(
    repo: &Repo,
    git: &Git,
    fork: &'a ObjectId,
    absorbed: &'a Absorbed,
    own: &[ObjectId],
) -> Result<Vec<&'a ObjectId>, git::Error> {
    let own: HashSet<&ObjectId> = own.iter().collect();
    let mut bases = Vec::new();
    for entry in &absorbed.entries {
        let reached = repo.commits_not_on(git, entry, std::slice::from_ref(fork))?;
        if !reached.iter().any(|commit| own.contains(commit)) {
            bases.push(entry);
        }
    }
    bases.push(fork);
    Ok(bases)
}

/// Patch-ids, each with the diff texts of the commits carrying it and, for
/// each text, those commits.
type PatchTexts = HashMap<String, HashMap<Vec<u8>, HashSet<ObjectId>>>;

/// The patch-ids of the non-merge integration commits since the
/// merge-base of `integration` and `tip`, each mapped to the texts of the
/// commits carrying it (`Patch`); `None` without a merge-base. Read once
/// per merge-base into `patches`; a failed read stores nothing.
fn integration_patch_ids<'a>(
    repo: &Repo,
    git: &Git,
    integration: &ObjectId,
    tip: &ObjectId,
    patches: &'a mut IntegrationPatches,
) -> Result<Option<&'a PatchTexts>, git::Error> {
    let Some(base) = repo.git_merge_base(git, integration, tip)? else {
        return Ok(None);
    };
    match patches.read.entry((integration.clone(), base.clone())) {
        Entry::Occupied(read) => Ok(Some(read.into_mut())),
        Entry::Vacant(unread) => {
            let commits = repo.own_commits(git, integration, &[base])?;
            let mut landed = PatchTexts::new();
            for (commit, patch) in repo.patch_ids(git, &commits, &[])? {
                let texts = landed.entry(patch.id).or_default();
                texts.entry(patch.text).or_default().insert(commit);
            }
            Ok(Some(unread.insert(landed)))
        }
    }
}

/// Whether the integration commits in `landed` vouch for `patch`, a change of
/// the branch or of one of its commits: those with its patch-id and text, since
/// the patch-id ignores whitespace and a new file's path spacing. Only the
/// commits of `theirs`, those the branch does not hold itself, vouch for
/// anything: with several merge-bases the range `landed` was read from can hold
/// a commit of the branch.
///
/// As many have to as `own`, the patches of all the branch's commits, holds the
/// patch, and at least one (D-49, #146). A rebase puts one there for each
/// commit, and one that is there may be the copy of an earlier commit: of one
/// that a merge put there too, or of one whose change was taken back since.
///
/// Where in its file a commit made the change is not compared, so a commit
/// that made it in another, alike place vouches too (docs/worktree.md).
fn vouched(
    landed: Option<&PatchTexts>,
    patch: &Patch,
    own: &[&Patch],
    extra: usize,
    theirs: &HashSet<ObjectId>,
) -> bool {
    let alike = own.iter().filter(|other| **other == patch).count();
    let needed = (alike + extra).max(1);
    let commits = landed
        .and_then(|landed| landed.get(&patch.id))
        .and_then(|texts| texts.get(&patch.text));
    commits.is_some_and(|commits| commits.intersection(theirs).count() >= needed)
}

/// A commit that keeps a parent's matching patch carries the same arrival forward.
fn arrivals<'a>(
    repo: &Repo,
    git: &Git,
    own: impl Iterator<Item = &'a ObjectId>,
    mut matches: impl FnMut(&ObjectId) -> Result<bool, git::Error>,
) -> Result<usize, git::Error> {
    let mut count = 0;
    for commit in own {
        if !matches(commit)? {
            continue;
        }
        let mut same = false;
        for parent in repo.commit_parents(git, commit)? {
            if matches(&parent)? {
                same = true;
                break;
            }
        }
        if !same {
            count += 1;
        }
    }
    Ok(count)
}

/// The branch's fork from the workspace branch: `target` when it is an
/// ancestor of `tip`, else `git merge-base <integration> <tip>`.
fn fork(
    repo: &Repo,
    git: &Git,
    integration: &ObjectId,
    tip: &ObjectId,
    target: Option<&ObjectId>,
) -> Result<Option<ObjectId>, git::Error> {
    if let Some(target) = target
        && repo.is_ancestor(git, target, tip)?
    {
        return Ok(Some(target.clone()));
    }
    repo.git_merge_base(git, integration, tip)
}

/// What a branch absorbed from the workspace branch since its fork.
struct Absorbed {
    /// Newest first in the branch's first-parent order: each merge on the
    /// workspace's line, and each update merge's parents on that line.
    entries: Vec<ObjectId>,
    /// The merges on the workspace's line, absorbed whole with everything
    /// they reach.
    whole: Vec<ObjectId>,
    /// The commits the update merges brought in: those reachable from a
    /// workspace-line parent and not from the merge's first parent.
    brought: HashSet<ObjectId>,
    /// What a workspace-line merge on the branch's first-parent line
    /// brought in through its other parents: the commits reachable from
    /// such a parent and from none of the merge's first parent and the
    /// fork. They stay the branch's own, since a fast-forward made outside
    /// wsx (D-30 moves the record on wsx's own) can reach the land of the
    /// branch's own commits or another feature's, and the two look alike.
    kept: Vec<ObjectId>,
}

/// What the branch at `tip` absorbed from the workspace branch since
/// `fork`. `WL` is the workspace's first-parent line since `fork`. For each
/// merge on the branch's first-parent line since `fork`: the merge itself,
/// whole, when it is in `WL` (the branch was fast-forwarded onto a
/// workspace merge, D-29; under D-31 only an unrecorded branch or a
/// fast-forward wsx did not make reaches it), with what its other parents
/// brought in `kept` as the branch's own, so only its first-parent side is
/// absorbed, else, for each of its other
/// parents in `WL` (a `wsx update` merge, D-11), only what that merge
/// brought in: the commits reachable from that parent and not from the
/// merge's first parent (D-31). A change of the branch's own that the
/// workspace branch already held stays its own. A merge of any other
/// branch absorbs nothing, so that branch's commits stay the branch's own
/// and can only refuse.
fn absorbed(
    repo: &Repo,
    git: &Git,
    workspace: &ObjectId,
    tip: &ObjectId,
    fork: &ObjectId,
) -> Result<Absorbed, git::Error> {
    let line: HashSet<ObjectId> = repo
        .first_parent_line(git, workspace, fork)?
        .into_iter()
        .collect();
    let mut absorbed = Absorbed {
        entries: Vec::new(),
        whole: Vec::new(),
        brought: HashSet::new(),
        kept: Vec::new(),
    };
    for (merge, parents) in repo.first_parent_merges(git, tip, fork)? {
        let Some((first, others)) = parents.split_first() else {
            continue;
        };
        if line.contains(&merge) {
            for parent in others {
                let kept = repo.commits_not_on(git, parent, &[first.clone(), fork.clone()])?;
                absorbed.kept.extend(kept);
            }
            absorbed.entries.push(merge.clone());
            absorbed.whole.push(merge);
            continue;
        }
        for parent in others.iter().filter(|id| line.contains(*id)) {
            let brought = repo.commits_not_on(git, parent, std::slice::from_ref(first))?;
            absorbed.brought.extend(brought);
            absorbed.entries.push(parent.clone());
        }
    }
    Ok(absorbed)
}

/// The non-merge commits reachable from `tip` and from none of `not`,
/// joined with those of `absorbed.kept`, less the commits `absorbed`'s
/// update merges brought in, newest first in `git rev-list <tip> --not
/// <fork>` order; the merges that carry a change of their own are
/// `carrying_merges`.
fn own_commits(
    repo: &Repo,
    git: &Git,
    tip: &ObjectId,
    fork: &ObjectId,
    not: &[ObjectId],
    absorbed: &Absorbed,
) -> Result<Vec<ObjectId>, git::Error> {
    let since_fork = repo.own_commits(git, tip, std::slice::from_ref(fork))?;
    let today = repo.own_commits(git, tip, not)?;
    Ok(own_of(since_fork, &today, absorbed))
}

/// `since_fork`, in order, less those in neither `today` nor
/// `absorbed.kept` and those `absorbed.brought` holds.
fn own_of(since_fork: Vec<ObjectId>, today: &[ObjectId], absorbed: &Absorbed) -> Vec<ObjectId> {
    let today: HashSet<&ObjectId> = today.iter().collect();
    since_fork
        .into_iter()
        .filter(|commit| today.contains(commit) || absorbed.kept.contains(commit))
        .filter(|commit| !absorbed.brought.contains(commit))
        .collect()
}

/// The own merges carrying a change of their own, newest first, and the
/// non-personal paths they carry: the merges reachable from `tip` and from
/// none of `not`, joined with those of `absorbed.kept`, less those an
/// update merge brought in (`absorbed`), each
/// with `Repo::merge_own_paths` less personal paths, kept when any is left.
/// Such a merge has no per-commit patch, so while one is not on the
/// integration ref the commits step cannot vouch for the branch.
fn carrying_merges(
    repo: &Repo,
    git: &Git,
    model: &Model,
    tip: &ObjectId,
    fork: &ObjectId,
    not: &[ObjectId],
    absorbed: &Absorbed,
) -> Result<(Vec<ObjectId>, Vec<Vec<u8>>), git::Error> {
    let since_fork = repo.own_merges(git, tip, std::slice::from_ref(fork))?;
    let today = repo.own_merges(git, tip, not)?;
    let mut carrying = Vec::new();
    let mut paths = Vec::new();
    for merge in own_of(since_fork, &today, absorbed) {
        let own: Vec<Vec<u8>> = repo
            .merge_own_paths(git, &merge)?
            .into_iter()
            .filter(|path| !model.is_personal(path))
            .collect();
        if !own.is_empty() {
            carrying.push(merge);
            paths.extend(own);
        }
    }
    Ok((carrying, paths))
}

/// The `paths` whose content differs between `tip` and `integration`, in
/// byte order.
fn differing(
    repo: &Repo,
    tip: &ObjectId,
    integration: &ObjectId,
    paths: &[Vec<u8>],
) -> Result<Vec<Vec<u8>>, git::Error> {
    let changed: BTreeSet<Vec<u8>> = repo
        .tree_diff(tip, integration)?
        .into_iter()
        .map(|change| change.path)
        .collect();
    Ok(paths
        .iter()
        .filter(|path| changed.contains(*path))
        .cloned()
        .collect())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use std::collections::HashSet;

    use proptest::prelude::*;

    use super::{IntegrationPatches, Landed, PatchTexts, Verdict, check, check_sharing, vouched};
    use crate::git::testing::{self, Env, Scratch, T0, TICK, dated, git_in_env, git_ok, object_id};
    use crate::git::{Error, Git, ObjectId, Patch, Repo};
    use crate::model::{self, Model};

    /// The integration branch's two shared files, ten lines each.
    const SHARED: [&str; 2] = ["a.txt", "b.txt"];
    /// The workspace's manifest: `.planning` is personal.
    const MANIFEST: &[u8] = b"only .planning\n";
    /// An integration edit outside the 3-line context of `a.txt` line 2.
    const FAR_EDIT: (&str, usize, &str) = ("a.txt", 9, "far");

    /// A clone `work` of `source` (whose `develop` is the integration
    /// branch, read as `origin/develop`), with the workspace branch `ws`
    /// and the branch `feat` cut from it, the cut recorded in `target`.
    struct Fixture {
        scratch: Scratch,
        source: PathBuf,
        work: PathBuf,
        target: Option<ObjectId>,
        epoch: i64,
    }

    impl Fixture {
        /// The fixture before `feat` is cut, `work` on `ws`.
        fn new(name: &str) -> Fixture {
            let scratch = Scratch::new(name).unwrap_or_else(|err| panic!("{err}"));
            let source = scratch.root.join("source");
            let work = scratch.root.join("work");
            let mut fixture = Fixture {
                scratch,
                source,
                work,
                target: None,
                epoch: T0,
            };
            fixture.build();
            fixture
        }

        fn build(&mut self) {
            std::fs::create_dir_all(&self.source)
                .unwrap_or_else(|err| panic!("create {}: {err}", self.source.display()));
            self.git_in(&self.source.clone(), &["init", "-q", "-b", "develop"]);
            for name in SHARED {
                let stem = &name[..1];
                let lines: String = (1..=10).map(|line| format!("{stem}{line}\n")).collect();
                self.write_in(&self.source.clone(), name, lines.as_bytes());
            }
            self.commit_in(&self.source.clone(), "develop");
            let root = self.scratch.root.clone();
            self.git_in(&root, &["clone", "-q", "source", "work"]);
            self.git(&["checkout", "-q", "-b", "ws", "origin/develop"]);
            self.write(".wsx.conf", MANIFEST);
            self.write(".planning/p.md", b"p\n");
            self.commit("workspace");
            for (key, value) in [
                ("wsx.sourceBranch", "ws"),
                ("wsx.baseRemote", "origin"),
                ("wsx.baseRef", "develop"),
            ] {
                self.git(&["config", "--local", key, value]);
            }
        }

        /// Cuts `feat` from the workspace tip and records that tip.
        fn cut(&mut self) {
            self.git(&["checkout", "-q", "-b", "feat", "ws"]);
            self.target = Some(self.id("ws"));
        }

        /// c1: `a.txt` line 2 and the personal `.planning/p.md`.
        fn c1(&mut self) {
            self.edit(&self.work.clone(), "a.txt", 2, "A2");
            self.write(".planning/p.md", b"p1\n");
            self.commit("c1");
        }

        /// c2: `b.txt` line 5.
        fn c2(&mut self) {
            self.edit(&self.work.clone(), "b.txt", 5, "B5");
            self.commit("c2");
        }

        /// One integration commit with `edits`, `(file, line, text)`, then
        /// a fetch, so `origin/develop` holds it.
        fn land(&mut self, edits: &[(&str, usize, &str)]) {
            let source = self.source.clone();
            for (file, line, text) in edits {
                self.edit(&source, file, *line, text);
            }
            self.commit_in(&source, "landed");
            self.git(&["fetch", "-q", "origin"]);
        }

        /// One integration commit writing `name` whole with `content`, then
        /// a fetch, so `origin/develop` holds it.
        fn land_file(&mut self, name: &str, content: &[u8]) {
            let source = self.source.clone();
            self.write_in(&source, name, content);
            self.commit_in(&source, "landed");
            self.git(&["fetch", "-q", "origin"]);
        }

        /// The squash of c1 and c2's shared changes.
        fn squash(&mut self) {
            self.land(&[("a.txt", 2, "A2"), ("b.txt", 5, "B5")]);
        }

        /// c1 and c2's shared changes replayed as two integration commits.
        fn rebase_merge(&mut self) {
            self.land(&[("a.txt", 2, "A2")]);
            self.land(&[("b.txt", 5, "B5")]);
        }

        /// The integration merges `feat`: `source` fetches it from `work`
        /// and merges it with `--no-ff` at the next fixture time, then a
        /// fetch, so `origin/develop` holds the merge.
        fn integration_merges_feat(&mut self) {
            let source = self.source.clone();
            let work = self.work.to_string_lossy().into_owned();
            self.git_in(&source, &["fetch", "-q", &work, "feat"]);
            self.epoch += TICK;
            let args = ["merge", "-q", "--no-ff", "--no-edit", "FETCH_HEAD"];
            let output = git_in_env(&dated(&self.scratch.env, self.epoch), &source, args)
                .unwrap_or_else(|err| panic!("{err}"));
            assert!(
                output.status.success(),
                "{}",
                testing::failed_run(&args.join(" "), &output)
            );
            self.git(&["fetch", "-q", "origin"]);
        }

        /// The workspace merges, with `--no-ff`, a branch from its tip that
        /// adds the shared `x.txt`; `work` returns to `back`.
        fn workspace_merges_x(&mut self, back: &str) {
            self.git(&["checkout", "-q", "-b", "other", "ws"]);
            self.write("x.txt", b"x\n");
            self.commit("x");
            self.git(&["checkout", "-q", "ws"]);
            self.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "other"]);
            self.git(&["checkout", "-q", back]);
        }

        /// `wsx update`'s merge: the workspace tip into `feat`, with
        /// `--no-ff`, as wsx update's merge always makes a merge commit
        /// (`MERGE_ARGS`).
        fn update(&mut self) {
            self.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "ws"]);
        }

        /// `wsx land`'s shape: the workspace merges `feat` with `--no-ff`;
        /// `work` returns to `feat`.
        fn workspace_lands_feat(&mut self) {
            self.git(&["checkout", "-q", "ws"]);
            self.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "feat"]);
            self.git(&["checkout", "-q", "feat"]);
        }

        /// One plain workspace commit making `edit`, `(file, line, text)`,
        /// on `ws`; `work` returns to `feat`.
        fn workspace_edits(&mut self, edit: (&str, usize, &str)) {
            let (file, line, text) = edit;
            self.git(&["checkout", "-q", "ws"]);
            self.edit(&self.work.clone(), file, line, text);
            self.commit("ws");
            self.git(&["checkout", "-q", "feat"]);
        }

        /// A conflicting `wsx update` resolved by the user and committed with
        /// `git merge --continue`: wsx update's merge of the workspace tip at
        /// the next fixture time, which must stop on a conflict, then
        /// `resolve`, `git add -A` and the merge commit at the next time.
        fn update_with_conflict(&mut self, resolve: impl FnOnce(&mut Fixture)) {
            self.epoch += TICK;
            let args = ["merge", "--no-ff", "--no-edit", "ws"];
            let output = git_in_env(&dated(&self.scratch.env, self.epoch), &self.work, args)
                .unwrap_or_else(|err| panic!("{err}"));
            assert_eq!(
                output.status.code(),
                Some(1),
                "{}",
                testing::failed_run(&args.join(" "), &output)
            );
            let unmerged = git_ok(&self.scratch, &self.work, ["ls-files", "-u"])
                .unwrap_or_else(|err| panic!("{err}"));
            assert!(!unmerged.is_empty(), "the update merge left no conflict");
            resolve(self);
            self.git(&["add", "-A"]);
            self.git_dated(&["commit", "-q", "--no-edit"]);
        }

        /// `work`, git run in `env`, and the model they resolve to.
        fn resolved(&self, env: Env) -> (Repo, Git, Model) {
            let repo = Repo::discover(&self.work).unwrap_or_else(|err| panic!("discover: {err}"));
            let git = Git::for_repo(env, &repo);
            let model = model::resolve(&repo, &git)
                .and_then(model::RepoModel::require)
                .unwrap_or_else(|err| panic!("model: {err}"));
            (repo, git, *model)
        }

        /// Cuts `name` from the workspace tip and commits `edit`, `(file,
        /// line, text)`, on it.
        fn cut_with(&mut self, name: &str, edit: (&str, usize, &str)) -> Cut {
            let (file, line, text) = edit;
            let target = self.id("ws");
            self.git(&["checkout", "-q", "-b", name, "ws"]);
            self.edit(&self.work.clone(), file, line, text);
            self.commit(name);
            Cut {
                tip: self.id(name),
                target,
            }
        }

        /// The verdict of `check` on `feat` in `work`.
        fn verdict(&self) -> (String, Vec<String>) {
            let (repo, git, model) = self.resolved(self.scratch.env.clone());
            let tip = self.id("feat");
            let verdict = check(&repo, &git, &model, &tip, self.target.as_ref())
                .unwrap_or_else(|err| panic!("check: {err}"));
            shown(&verdict)
        }

        /// A commit on `branch`, checked out in `dir`, that moves the
        /// submodule `sm` to the id made of `digit`: made from the tree, since
        /// git leaves an ignored submodule out of what it commits.
        fn move_submodule(&mut self, dir: &std::path::Path, branch: &str, digit: char) {
            let id = digit.to_string().repeat(40);
            // Without its directory `git add --all` takes it for removed.
            std::fs::create_dir_all(dir.join("sm")).expect("create sm");
            let entry = format!("160000,{id},sm");
            self.git_in(dir, &["update-index", "--add", "--cacheinfo", &entry]);
            let read = |env: &Env, args: &[&str]| {
                let output = git_in_env(env, dir, args).unwrap_or_else(|err| panic!("{err}"));
                assert!(output.status.success(), "{args:?}");
                String::from_utf8(output.stdout)
                    .expect("an id")
                    .trim_end()
                    .to_owned()
            };
            self.epoch += TICK;
            let env = dated(&self.scratch.env, self.epoch);
            let tree = read(&env, &["write-tree"]);
            let made = read(&env, &["commit-tree", "-p", branch, "-m", "move sm", &tree]);
            let held = read(&env, &["ls-tree", &made, "sm"]);
            assert!(held.contains(&id), "control: the commit holds {held}");
            self.git_in(dir, &["reset", "-q", "--soft", &made]);
        }

        fn id(&self, rev: &str) -> ObjectId {
            object_id(&self.scratch, &self.work, rev).unwrap_or_else(|err| panic!("{err}"))
        }

        fn git(&self, args: &[&str]) {
            self.git_in(&self.work, args);
        }

        fn git_in(&self, dir: &std::path::Path, args: &[&str]) {
            git_ok(&self.scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
        }

        /// `git <args>` in `work` at the next fixture time.
        fn git_dated(&mut self, args: &[&str]) {
            self.epoch += TICK;
            let output = git_in_env(&dated(&self.scratch.env, self.epoch), &self.work, args)
                .unwrap_or_else(|err| panic!("{err}"));
            assert!(
                output.status.success(),
                "{}",
                testing::failed_run(&args.join(" "), &output)
            );
        }

        fn write(&self, name: &str, content: &[u8]) {
            self.write_in(&self.work, name, content);
        }

        fn write_in(&self, dir: &std::path::Path, name: &str, content: &[u8]) {
            testing::write(&dir.join(name), content).unwrap_or_else(|err| panic!("{err}"));
        }

        /// `file` in `dir` with line `line` (from 1) replaced by `text`.
        fn edit(&self, dir: &std::path::Path, file: &str, line: usize, text: &str) {
            let path = dir.join(file);
            let old = std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
            let new: String = old
                .lines()
                .enumerate()
                .map(|(index, old_line)| {
                    let kept = if index + 1 == line { text } else { old_line };
                    format!("{kept}\n")
                })
                .collect();
            self.write_in(dir, file, new.as_bytes());
        }

        fn commit(&mut self, message: &str) {
            self.commit_in(&self.work.clone(), message);
        }

        fn commit_in(&mut self, dir: &std::path::Path, message: &str) {
            self.epoch += TICK;
            testing::commit_all(&self.scratch, dir, message, self.epoch)
                .unwrap_or_else(|err| panic!("{err}"));
        }
    }

    /// A branch's tip and the workspace tip it was cut from.
    struct Cut {
        tip: ObjectId,
        target: ObjectId,
    }

    /// `verdict` as its kind (`not_landed` for one not landed) and paths.
    fn shown(verdict: &Verdict) -> (String, Vec<String>) {
        match verdict {
            Verdict::Landed(landed) => (landed.kind().to_owned(), Vec::new()),
            Verdict::NotLanded { paths, .. } => (
                "not_landed".to_owned(),
                paths
                    .iter()
                    .map(|path| String::from_utf8_lossy(path).into_owned())
                    .collect(),
            ),
        }
    }

    /// The expected `shown` value.
    fn expect(kind: &str, paths: &[&str]) -> (String, Vec<String>) {
        (
            kind.to_owned(),
            paths.iter().map(|path| (*path).to_owned()).collect(),
        )
    }

    /// The branch's two commits, cut from the workspace tip.
    fn branch(name: &str) -> Fixture {
        let mut fixture = Fixture::new(name);
        fixture.cut();
        fixture.c1();
        fixture.c2();
        fixture
    }

    #[test]
    fn squash_beside_an_unlanded_workspace_change_merged_by_update_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-update");
        fixture.workspace_merges_x("feat");
        fixture.update();
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    #[test]
    fn a_change_landed_in_the_workspace_before_an_update_merge_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-before-update");
        fixture.workspace_lands_feat();
        fixture.update();
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt", "b.txt"]));
    }

    #[test]
    fn squash_of_a_change_landed_in_the_workspace_before_an_update_merge_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-before-update-squash");
        fixture.workspace_lands_feat();
        fixture.update();
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    #[test]
    fn a_landed_change_under_a_later_personal_commit_and_an_update_merge_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-under-personal");
        fixture.cut();
        fixture.c1();
        fixture.workspace_lands_feat();
        fixture.write(".planning/p.md", b"p2\n");
        fixture.commit("personal");
        fixture.update();
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    #[test]
    fn squash_beside_an_unlanded_workspace_change_at_the_fork_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-at-fork");
        fixture.write("x.txt", b"x\n");
        fixture.commit("x");
        fixture.cut();
        fixture.c1();
        fixture.c2();
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    /// The workspace merges `x.txt`, `feat` fast-forwards onto that merge
    /// and its record moves to the new tip, as `wsx update` moves it (D-30),
    /// then c1, c2 and their squash: content.
    #[test]
    fn squash_after_a_fast_forward_update_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-ff");
        fixture.cut();
        fixture.workspace_merges_x("feat");
        fixture.git(&["merge", "-q", "--ff-only", "ws"]);
        fixture.target = Some(fixture.id("ws"));
        fixture.c1();
        fixture.c2();
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    #[test]
    fn a_merged_feature_branch_counts_as_the_branchs_own_change() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-own-merge");
        fixture.git(&["checkout", "-q", "-b", "other", "ws"]);
        fixture.write("y.txt", b"y\n");
        fixture.commit("y");
        fixture.git(&["checkout", "-q", "feat"]);
        fixture.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "other"]);
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("not_landed", &["y.txt"]));
    }

    #[test]
    fn squash_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-squash");
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    #[test]
    fn rebase_merge_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-rebase");
        fixture.rebase_merge();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    #[test]
    fn nothing_landed_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let fixture = branch("landed-nothing");
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt", "b.txt"]));
    }

    #[test]
    fn half_landed_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-half");
        fixture.land(&[("a.txt", 2, "A2")]);
        assert_eq!(fixture.verdict(), expect("not_landed", &["b.txt"]));
    }

    /// c1, `wsx land`, `wsx update`, c2, `wsx land`, then the integration
    /// gains only c2's change: c1's `a.txt` is not landed, though the
    /// update merge's workspace parent already holds c1.
    #[test]
    fn squash_of_only_the_change_after_a_land_and_an_update_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-later-only");
        fixture.cut();
        fixture.c1();
        fixture.workspace_lands_feat();
        fixture.update();
        fixture.c2();
        fixture.workspace_lands_feat();
        fixture.land(&[("b.txt", 5, "B5")]);
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// The history of
    /// `squash_of_only_the_change_after_a_land_and_an_update_is_not_landed`
    /// with the squash of c1 and c2 on the integration: content.
    #[test]
    fn squash_of_both_changes_around_a_land_and_an_update_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-both-around");
        fixture.cut();
        fixture.c1();
        fixture.workspace_lands_feat();
        fixture.update();
        fixture.c2();
        fixture.workspace_lands_feat();
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    /// c1, a workspace commit editing `a.txt` line 9, `wsx update`, `wsx
    /// land`, `wsx update`, c2, then the squash of c1 and c2: the squash
    /// step reaches past the land merge, which holds c1, to the older
    /// workspace commit, so the squash is found.
    #[test]
    fn squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-older-entry");
        fixture.cut();
        fixture.c1();
        fixture.workspace_edits(FAR_EDIT);
        fixture.update();
        fixture.workspace_lands_feat();
        fixture.update();
        fixture.c2();
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("squash", &[]));
    }

    #[test]
    fn only_personal_changes_are_no_changes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-personal");
        fixture.cut();
        fixture.write(".planning/p.md", b"p1\n");
        fixture.commit("personal");
        assert_eq!(fixture.verdict(), expect("no_changes", &[]));
    }

    #[test]
    fn later_edit_after_squash_is_squash() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-later-edit");
        fixture.squash();
        fixture.land(&[("a.txt", 2, "A2 later")]);
        assert_eq!(fixture.verdict(), expect("squash", &[]));
    }

    #[test]
    fn far_edit_then_squash_is_squash() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-far-edit");
        fixture.land(&[FAR_EDIT]);
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("squash", &[]));
    }

    #[test]
    fn rebase_merge_then_far_edit_is_commits() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-rebase-far");
        fixture.rebase_merge();
        fixture.land(&[FAR_EDIT]);
        assert_eq!(fixture.verdict(), expect("commits", &[]));
    }

    #[test]
    fn a_merge_landed_branch_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-merge");
        fixture.integration_merges_feat();
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    #[test]
    fn a_merge_landed_branch_edited_later_on_the_integration_is_merge() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-merge-far");
        fixture.integration_merges_feat();
        fixture.land(&[FAR_EDIT]);
        assert_eq!(fixture.verdict(), expect("merge", &[]));
    }

    #[test]
    fn far_edit_then_squash_after_update_is_squash() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-far-update");
        fixture.workspace_merges_x("feat");
        fixture.update();
        fixture.land(&[FAR_EDIT]);
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("squash", &[]));
    }

    /// c1 and c2, then one integration commit making b.txt's change and
    /// a.txt's with a space added ("A 2" for "A2"): the patch-ids match,
    /// the text does not, so a.txt is not landed.
    #[test]
    fn a_whitespace_only_difference_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-whitespace");
        fixture.land(&[("a.txt", 2, "A 2"), ("b.txt", 5, "B5")]);
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// feat adds the file `a b` holding "x"; one integration commit adds
    /// `ab` holding "x". The patch-ids match, the path in the text does
    /// not, so `a b` is not landed.
    #[test]
    fn a_new_file_matched_only_by_a_differently_spaced_path_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-spaced-path");
        fixture.cut();
        fixture.write("a b", b"x\n");
        fixture.commit("feat");
        fixture.land_file("ab", b"x\n");
        assert_eq!(fixture.verdict(), expect("not_landed", &["a b"]));
    }

    /// `develop` gains `alike.txt`, where lines 4 and 11 can be changed by
    /// one and the same patch, and `sm`, a submodule whose changes
    /// `.gitmodules` tells git to leave out; the workspace merges both and
    /// `feat` is cut.
    fn alike_and_submodule(name: &str) -> Fixture {
        let mut fixture = Fixture::new(name);
        let source = fixture.source.clone();
        let lines = ["k\n".repeat(14), "z\n".repeat(6)].concat();
        fixture.write_in(&source, "alike.txt", lines.as_bytes());
        let modules = b"[submodule \"sm\"]\n\tpath = sm\n\turl = ./sm\n\tignore = all\n";
        fixture.write_in(&source, ".gitmodules", modules);
        fixture.commit_in(&source, "alike");
        fixture.move_submodule(&source, "develop", 'a');
        fixture.git(&["fetch", "-q", "origin"]);
        fixture.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "origin/develop"]);
        fixture.cut();
        fixture
    }

    /// #146: one integration commit vouches for one commit of the branch, not
    /// for both that make the same change in two alike places. Control: once
    /// the integration made the change twice, both are landed.
    #[test]
    fn a_landed_commit_vouches_for_one_alike_commit() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = alike_and_submodule("landed-alike");
        let work = fixture.work.clone();
        for line in [4, 11] {
            fixture.edit(&work, "alike.txt", line, "on");
            fixture.commit("alike");
        }
        fixture.land(&[("alike.txt", 4, "on")]);
        assert_eq!(fixture.verdict(), expect("not_landed", &["alike.txt"]));
        fixture.land(&[("alike.txt", 11, "on")]);
        fixture.land(&[("alike.txt", 20, "far")]);
        assert_eq!(fixture.verdict(), expect("commits", &[]), "control");
    }

    /// The accepted limit of D-49, which docs/worktree.md states: where a change
    /// was made is not compared, so the same edit the integration made in
    /// another, alike place reads as the branch's.
    #[test]
    fn the_same_edit_in_an_alike_place_reads_as_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = alike_and_submodule("landed-alike-elsewhere");
        fixture.edit(&fixture.work.clone(), "alike.txt", 4, "on");
        fixture.commit("alike");
        fixture.land(&[("alike.txt", 11, "on")]);
        assert_eq!(fixture.verdict(), expect("squash", &[]));
    }

    /// #146: a commit of the branch that a merge put on the integration vouches
    /// for no other commit of the branch. The branch has taken in a newer
    /// integration commit since, so the two have two merge bases, and the
    /// range since the one git names first holds that commit.
    #[test]
    fn a_commit_of_the_branch_itself_vouches_for_no_other() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = alike_and_submodule("landed-alike-merged");
        let work = fixture.work.clone();
        fixture.edit(&work, "alike.txt", 4, "on");
        fixture.commit("first");
        let first = fixture.id("feat");
        fixture.land(&[FAR_EDIT]);
        let newer = fixture.id("origin/develop");
        fixture.git(&["checkout", "-q", "ws"]);
        fixture.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "origin/develop"]);
        fixture.git(&["checkout", "-q", "feat"]);
        fixture.integration_merges_feat();
        fixture.update();
        fixture.edit(&work, "alike.txt", 11, "on");
        fixture.commit("second");
        let args = ["merge-base", "--all", "origin/develop", "feat"];
        let bases = git_ok(&fixture.scratch, &work, args).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            String::from_utf8_lossy(&bases),
            format!("{newer}\n{first}\n"),
            "control: the range since the first base holds the branch's own commit"
        );
        assert_eq!(fixture.verdict(), expect("not_landed", &["alike.txt"]));
    }

    /// #146: neither does it vouch for the branch's combined change. The branch
    /// made a change, took it back and was merged; made again since, on the same
    /// line, the change is not on the integration branch.
    #[test]
    fn a_change_made_again_after_a_merge_is_not_landed_by_the_first() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-made-again");
        fixture.cut();
        let work = fixture.work.clone();
        for text in ["A2", "a2"] {
            fixture.edit(&work, "a.txt", 2, text);
            fixture.commit("change");
        }
        let merged = fixture.id("feat");
        fixture.land(&[("b.txt", 10, "far")]);
        let newer = fixture.id("origin/develop");
        fixture.git(&["checkout", "-q", "ws"]);
        fixture.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "origin/develop"]);
        fixture.git(&["checkout", "-q", "feat"]);
        fixture.integration_merges_feat();
        fixture.update();
        fixture.edit(&work, "a.txt", 2, "A2");
        fixture.commit("again");
        let args = ["merge-base", "--all", "origin/develop", "feat"];
        let bases = git_ok(&fixture.scratch, &work, args).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            String::from_utf8_lossy(&bases),
            format!("{newer}\n{merged}\n"),
            "control: the range since the first base holds the branch's own commits"
        );
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// #146: a copy that landed and was reverted there does not vouch for the
    /// same change made again, on the same line. Control: without the branch's
    /// own revert and new change, what landed once is landed.
    #[test]
    fn a_change_made_again_after_its_copy_was_reverted_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-again-after-revert");
        fixture.cut();
        let work = fixture.work.clone();
        fixture.edit(&work, "a.txt", 2, "A2");
        fixture.commit("change");
        fixture.land(&[("a.txt", 2, "A2")]);
        fixture.land(&[("a.txt", 2, "a2")]);
        assert_eq!(fixture.verdict(), expect("squash", &[]), "control");
        for text in ["a2", "A2"] {
            fixture.edit(&work, "a.txt", 2, text);
            fixture.commit("change");
        }
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// #146: the copy of an earlier state of the branch does not vouch for the
    /// same state reached again by a commit with another patch. Control: as
    /// they landed, the first two commits are landed.
    #[test]
    fn a_state_reached_again_is_not_landed_by_its_first_copy() {
        if testing::rerun_scrubbed() {
            return;
        }
        for update in [false, true] {
            let mut fixture = Fixture::new("landed-state-again");
            fixture.cut();
            let work = fixture.work.clone();
            fixture.edit(&work, "a.txt", 2, "A2");
            fixture.edit(&work, "a.txt", 7, "A7");
            fixture.commit("c0");
            fixture.edit(&work, "a.txt", 2, "a2");
            fixture.commit("c1");
            fixture.land(&[("a.txt", 2, "A2"), ("a.txt", 7, "A7")]);
            fixture.land(&[("a.txt", 2, "a2")]);
            assert_eq!(fixture.verdict(), expect("content", &[]), "control");
            if update {
                fixture.workspace_edits(("b.txt", 10, "workspace"));
                fixture.update();
            }
            fixture.edit(&work, "a.txt", 2, "A2");
            fixture.commit("c2");
            assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
        }
    }

    /// #146: two commits squashed and reverted there, taken back on the branch
    /// one by one and brought back one by one. Control: before that, the squash
    /// is landed.
    #[test]
    fn a_reverted_squash_does_not_vouch_for_its_commits_made_again() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-squash-again");
        fixture.cut();
        let work = fixture.work.clone();
        let step = |fixture: &mut Fixture, file: &str, line: usize, text: &str| {
            fixture.edit(&work, file, line, text);
            fixture.commit("step");
        };
        step(&mut fixture, "a.txt", 2, "A2");
        step(&mut fixture, "b.txt", 5, "B5");
        fixture.land(&[("a.txt", 2, "A2"), ("b.txt", 5, "B5")]);
        fixture.land(&[("a.txt", 2, "a2"), ("b.txt", 5, "b5")]);
        assert_eq!(fixture.verdict(), expect("squash", &[]), "control");
        step(&mut fixture, "b.txt", 5, "b5");
        step(&mut fixture, "a.txt", 2, "a2");
        step(&mut fixture, "a.txt", 2, "A2");
        step(&mut fixture, "b.txt", 5, "B5");
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt", "b.txt"]));
    }

    #[test]
    fn an_update_on_a_shared_path_preserves_an_earlier_squash_arrival() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-arrival-before-update");
        fixture.cut();
        let work = fixture.work.clone();
        let step = |fixture: &mut Fixture, file, line, text| {
            fixture.edit(&work, file, line, text);
            fixture.commit("step");
        };
        step(&mut fixture, "a.txt", 2, "A2");
        step(&mut fixture, "b.txt", 5, "B5");
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("content", &[]), "control");
        fixture.land(&[("a.txt", 2, "a2"), ("b.txt", 5, "b5")]);
        step(&mut fixture, "b.txt", 5, "b5");
        step(&mut fixture, "a.txt", 2, "a2");
        fixture.workspace_edits(("a.txt", 10, "workspace"));
        fixture.update();
        step(&mut fixture, "a.txt", 2, "A2");
        step(&mut fixture, "b.txt", 5, "B5");
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt", "b.txt"]));
    }

    #[test]
    fn an_alike_commit_and_a_separate_arrival_need_distinct_copies() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-separate-arrival");
        fixture.cut();
        let work = fixture.work.clone();
        fixture.edit(&work, "b.txt", 5, "B5");
        fixture.commit("c0");
        fixture.edit(&work, "a.txt", 2, "A2");
        fixture.commit("c1");
        fixture.edit(&work, "a.txt", 2, "a2");
        fixture.commit("c2");
        fixture.land(&[("b.txt", 5, "B5")]);
        fixture.land(&[("a.txt", 2, "A2")]);
        fixture.land(&[("a.txt", 2, "a2")]);
        assert_eq!(fixture.verdict(), expect("content", &[]), "control");
        fixture.edit(&work, "a.txt", 2, "A2");
        fixture.edit(&work, "b.txt", 5, "b5");
        fixture.commit("c3");
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt", "b.txt"]));
    }

    /// #146: a commit that landed by a rebase and by a merge as well leaves its
    /// copy on the integration, which vouches for no other alike commit.
    #[test]
    fn the_copy_of_a_merged_commit_vouches_for_no_other() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = alike_and_submodule("landed-alike-twice");
        let work = fixture.work.clone();
        fixture.edit(&work, "alike.txt", 4, "on");
        fixture.commit("first");
        fixture.land(&[("alike.txt", 4, "on")]);
        fixture.integration_merges_feat();
        fixture.edit(&work, "alike.txt", 11, "on");
        fixture.commit("second");
        assert_eq!(fixture.verdict(), expect("not_landed", &["alike.txt"]));
    }

    /// A commit without a change to judge, a personal one of the branch or an
    /// empty one of the integration, has no patch, and is no failure.
    #[test]
    fn commits_without_a_patch_are_judged() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-personal-after-merge");
        fixture.cut();
        fixture.c1();
        fixture.integration_merges_feat();
        fixture.land(&[("a.txt", 2, "A2 later")]);
        fixture.write(".planning/p.md", b"p2\n");
        fixture.commit("personal");
        assert_eq!(fixture.verdict(), expect("commits", &[]));

        let mut fixture = Fixture::new("landed-empty-commit");
        fixture.cut();
        fixture.c1();
        let args = ["commit", "-q", "--allow-empty", "-m", "empty"];
        fixture.epoch += TICK;
        let env = dated(&fixture.scratch.env, fixture.epoch);
        let made = git_in_env(&env, &fixture.source, args).unwrap_or_else(|err| panic!("{err}"));
        assert!(made.status.success(), "commit --allow-empty");
        fixture.git(&["fetch", "-q", "origin"]);
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// Commits that change nothing under the paths asked about need no `git
    /// patch-id`, which prints nothing for them.
    #[test]
    fn a_batch_without_a_patch_asks_for_no_id() {
        if testing::rerun_scrubbed() {
            return;
        }
        let fixture = branch("landed-no-patch");
        let (repo, git, _) = fixture.resolved(testing::counting_git(&fixture.scratch));
        let commits = [fixture.id("feat")];
        let none = repo.patch_ids(&git, &commits, &[b"a.txt".to_vec()]);
        assert_eq!(none.unwrap_or_else(|err| panic!("{err}")), []);
        let asked = || {
            let calls = testing::fake_git_log(&fixture.scratch);
            calls.iter().any(|call| call.contains("patch-id"))
        };
        assert!(!asked());
        let some = repo.patch_ids(&git, &commits, &[b"b.txt".to_vec()]);
        assert_eq!(some.unwrap_or_else(|err| panic!("{err}")).len(), 1);
        assert!(asked(), "control");
    }

    /// A patch that `git patch-id` gives no id for is a failure, not a commit
    /// without a change. Control: with every id the branch is not landed.
    #[test]
    fn a_patch_without_an_id_is_a_failure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-lost-patch-id");
        fixture.land(&[("a.txt", 2, "A2")]);
        assert_eq!(
            fixture.verdict(),
            expect("not_landed", &["b.txt"]),
            "control"
        );
        let real = testing::sh_quote(&testing::real_git());
        let body = format!(
            "case \"$*\" in *patch-id*) {real} \"$@\" | tail -n 1; exit 0;; esac\n\
             exec {real} \"$@\""
        );
        let (repo, git, model) = fixture.resolved(testing::fake_git(&fixture.scratch, &body));
        let judged = check(
            &repo,
            &git,
            &model,
            &fixture.id("feat"),
            fixture.target.as_ref(),
        );
        assert!(
            matches!(judged, Err(Error::GitBadOutput { .. })),
            "{judged:?}"
        );
    }

    /// #147: `ignore = all` hides no submodule change of the branch, alone or
    /// beside other changes that have landed as a squash or as two commits.
    /// Control: git, asked without the flag, prints nothing for the change.
    #[test]
    fn an_ignored_submodule_change_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        for commits in 0..=2 {
            let mut fixture = alike_and_submodule(&format!("landed-ignored-{commits}"));
            let work = fixture.work.clone();
            fixture.move_submodule(&work, "feat", 'b');
            let args = ["diff-tree", "-r", "--no-commit-id", "feat"];
            let seen = git_ok(&fixture.scratch, &work, args).unwrap_or_else(|err| panic!("{err}"));
            assert_eq!(String::from_utf8_lossy(&seen), "", "control");
            if commits > 0 {
                fixture.c1();
                fixture.land(&[("a.txt", 2, "A2")]);
            }
            if commits > 1 {
                fixture.c2();
                fixture.land(&[("b.txt", 5, "B5")]);
            }
            fixture.land(&[FAR_EDIT]);
            for (rev, digit) in [("feat", "b"), ("origin/develop", "a")] {
                let held = git_ok(&fixture.scratch, &work, ["ls-tree", rev, "sm"]);
                let held = String::from_utf8(held.expect("ls-tree")).expect("text");
                assert!(held.contains(&digit.repeat(40)), "control: {rev}: {held}");
            }
            let paths = [&["a.txt"][..usize::from(commits > 0)], &["sm"]].concat();
            assert_eq!(fixture.verdict(), expect("not_landed", &paths), "{commits}");
        }
    }

    /// c1 and c2, then two integration commits replaying them, the first
    /// with a space added to a.txt's line ("A 2" for "A2"): c1's patch-id
    /// matches, its text does not, so a.txt is not landed.
    #[test]
    fn a_rebase_merge_differing_only_in_whitespace_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-rebase-whitespace");
        fixture.land(&[("a.txt", 2, "A 2")]);
        fixture.land(&[("b.txt", 5, "B5")]);
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// c1 and c2, one integration commit inserting a first line in b.txt,
    /// then the squash with b.txt's change one line lower: only the hunk
    /// header differs from the branch's text, so it is a squash.
    #[test]
    fn squash_after_an_integration_edit_that_shifts_lines_is_squash() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-shifted-squash");
        let shifted: String = (0..=10).map(|line| format!("b{line}\n")).collect();
        fixture.land_file("b.txt", shifted.as_bytes());
        fixture.land(&[("a.txt", 2, "A2"), ("b.txt", 6, "B5")]);
        assert_eq!(fixture.verdict(), expect("squash", &[]));
    }

    #[test]
    fn near_edit_then_squash_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = branch("landed-near-edit");
        fixture.land(&[("a.txt", 3, "near")]);
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// A personal feat commit and a workspace commit editing the same line
    /// of `.planning/p.md`, the update merge's conflict resolved with the
    /// workspace's file and a new `m.txt`, then `wsx land`: `m.txt` exists
    /// only in the merge, the branch's own change, and is not landed.
    #[test]
    fn a_file_added_while_resolving_an_update_conflict_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-merge-added");
        fixture.cut();
        fixture.write(".planning/p.md", b"pfeat\n");
        fixture.commit("personal");
        fixture.workspace_edits((".planning/p.md", 1, "pws"));
        fixture.update_with_conflict(|fixture| {
            fixture.git(&["checkout", "--theirs", "--", ".planning/p.md"]);
            fixture.write("m.txt", b"m\n");
        });
        fixture.workspace_lands_feat();
        assert_eq!(fixture.verdict(), expect("not_landed", &["m.txt"]));
    }

    /// The history of
    /// `a_file_added_while_resolving_an_update_conflict_is_not_landed` with
    /// the resolution taking only the workspace's `.planning/p.md` and
    /// `m.txt` added in an ordinary commit after the merge: not landed.
    #[test]
    fn a_file_added_in_a_commit_after_an_update_merge_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-after-merge-added");
        fixture.cut();
        fixture.write(".planning/p.md", b"pfeat\n");
        fixture.commit("personal");
        fixture.workspace_edits((".planning/p.md", 1, "pws"));
        fixture.update_with_conflict(|fixture| {
            fixture.git(&["checkout", "--theirs", "--", ".planning/p.md"]);
        });
        fixture.write("m.txt", b"m\n");
        fixture.commit("m");
        fixture.workspace_lands_feat();
        assert_eq!(fixture.verdict(), expect("not_landed", &["m.txt"]));
    }

    /// c1, its change squash-landed, a workspace commit setting `a.txt`
    /// line 2 to `A2ws`, the update merge's conflict resolved to `A2 A2ws`,
    /// then `wsx land`: the combined line exists only in the merge, the
    /// branch's own change, and is not landed.
    #[test]
    fn a_conflict_resolution_combining_both_sides_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-merge-combined");
        fixture.cut();
        fixture.c1();
        fixture.land(&[("a.txt", 2, "A2")]);
        fixture.workspace_edits(("a.txt", 2, "A2ws"));
        fixture.update_with_conflict(|fixture| {
            let combined: String = (1..=10)
                .map(|line| match line {
                    2 => "A2 A2ws\n".to_owned(),
                    _ => format!("a{line}\n"),
                })
                .collect();
            fixture.write("a.txt", combined.as_bytes());
        });
        fixture.workspace_lands_feat();
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// D-48: an ordinary branch whose lock file, with `-merge`, the workspace
    /// changed too, updated with `wsx update` and the conflict resolved, is
    /// landed after a merge, a squash or a rebase of it, though the resolution
    /// counts as the branch's own; also when both sides had removed another
    /// such file and added one, and a later integration commit edits elsewhere.
    #[test]
    fn a_lock_file_resolved_in_an_update_merge_is_landed_with_the_branch() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (how, later) in [("merge", "merge"), ("squash", "squash"), ("rebase", "")] {
            let mut fixture = Fixture::new(&format!("landed-lock-{how}"));
            let source = fixture.source.clone();
            fixture.write_in(&source, ".gitattributes", b"*.lock -merge\n");
            fixture.write_in(&source, "a.lock", b"base\n");
            fixture.write_in(&source, "old.lock", b"old\n");
            fixture.commit_in(&source, "locks");
            fixture.git(&["fetch", "-q", "origin"]);
            fixture.git_dated(&["merge", "-q", "--no-edit", "origin/develop"]);
            fixture.cut();
            fixture.write("a.lock", b"feat\n");
            fixture.write("feat.txt", b"feat\n");
            fixture.git(&["rm", "-q", "old.lock"]);
            fixture.commit("feat");
            // The workspace gets the integration's change of the same files.
            fixture.write_in(&source, "a.lock", b"develop\n");
            fixture.write_in(&source, "develop.txt", b"develop\n");
            fixture.git_in(&source, &["rm", "-q", "old.lock"]);
            fixture.commit_in(&source, "develop");
            fixture.git(&["checkout", "-q", "ws"]);
            fixture.git(&["fetch", "-q", "origin"]);
            fixture.git_dated(&["merge", "-q", "--no-edit", "origin/develop"]);
            fixture.git(&["checkout", "-q", "feat"]);
            fixture.update_with_conflict(|fixture| fixture.write("a.lock", b"both\n"));
            fixture.workspace_lands_feat();
            assert_eq!(
                fixture.verdict(),
                expect("not_landed", &["a.lock", "feat.txt"]),
                "{how}: control"
            );
            if how == "merge" {
                fixture.git(&["checkout", "-q", "-b", "pr", "origin/develop"]);
                fixture.git_dated(&["merge", "-q", "--no-commit", "-s", "ours", "feat"]);
                fixture.write("a.lock", b"both\n");
                fixture.write("feat.txt", b"feat\n");
                fixture.commit("merge the branch");
                fixture.git(&["checkout", "-q", "feat"]);
                let work = fixture.work.to_string_lossy().into_owned();
                fixture.git_in(&source, &["fetch", "-q", &work, "pr"]);
                fixture.git_in(&source, &["merge", "-q", "--ff-only", "FETCH_HEAD"]);
            } else {
                fixture.write_in(&source, "feat.txt", b"feat\n");
                if how == "rebase" {
                    fixture.commit_in(&source, "feat");
                }
                fixture.write_in(&source, "a.lock", b"both\n");
                fixture.commit_in(&source, how);
            }
            fixture.git(&["fetch", "-q", "origin"]);
            assert_eq!(fixture.verdict(), expect("content", &[]), "{how}");
            fixture.land_file("a.lock", b"later\n");
            if !later.is_empty() {
                assert_eq!(fixture.verdict(), expect(later, &[]), "{how}, edited later");
            }
        }
    }

    /// Branches `s1` and `s2` from `feat`, each changing only a personal
    /// path, merged into `feat` in one octopus merge that also adds
    /// `evil.txt` when `evil` is set; the merge's three parents asserted.
    fn octopus(name: &str, evil: bool) -> Fixture {
        let mut fixture = Fixture::new(name);
        fixture.cut();
        for side in ["s1", "s2"] {
            fixture.git(&["checkout", "-q", "-b", side, "feat"]);
            fixture.write(&format!(".planning/{side}.md"), side.as_bytes());
            fixture.commit(side);
        }
        fixture.git(&["checkout", "-q", "feat"]);
        fixture.git(&["merge", "-q", "--no-ff", "--no-commit", "s1", "s2"]);
        if evil {
            fixture.write("evil.txt", b"evil\n");
            fixture.git(&["add", "evil.txt"]);
        }
        fixture.git_dated(&["commit", "-q", "--no-edit"]);
        let parents = git_ok(
            &fixture.scratch,
            &fixture.work,
            ["rev-list", "--no-walk", "--parents", "feat"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        let ids = String::from_utf8_lossy(&parents).split_whitespace().count();
        assert_eq!(ids, 4, "the octopus merge and its three parents");
        fixture.workspace_lands_feat();
        fixture
    }

    /// An octopus merge of two personal-only branches that also adds
    /// `evil.txt`, then `wsx land`: `evil.txt` exists only in the merge,
    /// the branch's own change, and is not landed.
    #[test]
    fn a_file_added_in_an_octopus_merge_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let fixture = octopus("landed-octopus-evil", true);
        assert_eq!(fixture.verdict(), expect("not_landed", &["evil.txt"]));
    }

    /// The history of `a_file_added_in_an_octopus_merge_is_not_landed`
    /// without `evil.txt`: only personal paths change, no changes.
    #[test]
    fn an_octopus_merge_of_personal_changes_is_no_changes() {
        if testing::rerun_scrubbed() {
            return;
        }
        let fixture = octopus("landed-octopus-personal", false);
        assert_eq!(fixture.verdict(), expect("no_changes", &[]));
    }

    /// c1 and `wsx land`: c1's `a.txt` is the branch's own and not landed.
    #[test]
    fn a_change_landed_in_the_workspace_is_not_landed_without_a_fast_forward() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-no-ff");
        fixture.cut();
        fixture.c1();
        fixture.workspace_lands_feat();
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// c1, `wsx land`, then `feat` fast-forwarded by hand onto the land
    /// merge with its record left at the cut: c1 stays the branch's own and
    /// `a.txt` is not landed.
    #[test]
    fn a_change_landed_in_the_workspace_then_fast_forwarded_by_hand_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-ff-own");
        fixture.cut();
        fixture.c1();
        fixture.workspace_lands_feat();
        fixture.git(&["merge", "-q", "--ff-only", "ws"]);
        assert_eq!(fixture.verdict(), expect("not_landed", &["a.txt"]));
    }

    /// The history of
    /// `a_change_landed_in_the_workspace_then_fast_forwarded_by_hand_is_not_landed`
    /// with c1's change on the integration: content.
    #[test]
    fn squash_of_a_change_fast_forwarded_by_hand_onto_its_land_is_content() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-ff-own-squash");
        fixture.cut();
        fixture.c1();
        fixture.workspace_lands_feat();
        fixture.git(&["merge", "-q", "--ff-only", "ws"]);
        fixture.land(&[("a.txt", 2, "A2")]);
        assert_eq!(fixture.verdict(), expect("content", &[]));
    }

    /// The workspace merges another feature's `x.txt`, `feat` fast-forwards
    /// onto that merge by hand with its record left at the cut, then c1, c2
    /// and their squash: the graph cannot tell another feature's land from
    /// the branch's own, so `x.txt` counts as the branch's own and is not
    /// landed, a false refusal accepted to keep removals safe.
    #[test]
    fn a_sibling_change_fast_forwarded_by_hand_is_not_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-ff-sibling");
        fixture.cut();
        fixture.workspace_merges_x("feat");
        fixture.git(&["merge", "-q", "--ff-only", "ws"]);
        fixture.c1();
        fixture.c2();
        fixture.squash();
        assert_eq!(fixture.verdict(), expect("not_landed", &["x.txt"]));
    }

    /// D-44: a branch that is not landed is never called landed because an
    /// object cannot be read, whichever it is and whether git still finds the
    /// commit in a commit graph: each loose object in turn is taken away, and
    /// the check then fails or still refuses. The branch has two commits of
    /// its own, one of them on the integration, and in the second case an
    /// update merge with a conflict resolved to text of its own.
    #[test]
    fn no_missing_object_makes_a_branch_landed() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (name, merged, own) in [
            ("landed-missing-object", false, &["a.txt"][..]),
            ("landed-missing-in-merge", true, &["a.txt", "b.txt"][..]),
        ] {
            let mut fixture = branch(name);
            if merged {
                fixture.workspace_edits(("a.txt", 2, "WS"));
                fixture.update_with_conflict(|fixture| {
                    fixture.edit(&fixture.work.clone(), "b.txt", 9, "evil");
                    fixture.write("a.txt", b"resolved\n");
                });
            }
            fixture.land(&[("b.txt", 5, "B5")]);
            fixture.git(&["commit-graph", "write", "--reachable"]);
            let (repo, git, model) = fixture.resolved(fixture.scratch.env.clone());
            let tip = fixture.id("feat");
            let judge = || check(&repo, &git, &model, &tip, fixture.target.as_ref());
            let whole = judge().unwrap_or_else(|err| panic!("check: {err}"));
            assert_eq!(shown(&whole), expect("not_landed", own));
            let mut failed = 0;
            for object in loose_objects(&fixture.work) {
                let away = object.with_extension("away");
                std::fs::rename(&object, &away).expect("take an object away");
                let judged = judge();
                std::fs::rename(&away, &object).expect("put it back");
                match judged {
                    Ok(verdict) => {
                        let kind = shown(&verdict).0;
                        assert_eq!(kind, "not_landed", "{name} without {}", object.display());
                    }
                    Err(_) => failed += 1,
                }
            }
            assert!(failed > 0, "control: some object is needed");
        }
    }

    /// The loose object files of the repository `work`.
    fn loose_objects(work: &std::path::Path) -> Vec<PathBuf> {
        let list = |dir: PathBuf| -> Vec<PathBuf> {
            let entries = std::fs::read_dir(&dir).expect("list a directory");
            entries
                .map(|entry| entry.expect("an entry").path())
                .collect()
        };
        list(work.join(".git/objects"))
            .into_iter()
            .filter(|dir| dir.file_name().is_some_and(|name| name.len() == 2))
            .flat_map(list)
            .collect()
    }

    /// How many logged git calls diffed a whole range: `Repo::patch_ids`
    /// with no path.
    fn whole_range_diffs(scratch: &Scratch) -> usize {
        testing::fake_git_log(scratch)
            .iter()
            .filter(|line| {
                line.ends_with(
                    "diff-tree --stdin --always -p --root --no-renames --ignore-submodules=none",
                )
            })
            .count()
    }

    #[test]
    fn branches_with_one_merge_base_read_the_integration_once() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-shared-once");
        let cuts = [
            fixture.cut_with("one", ("a.txt", 2, "A2")),
            fixture.cut_with("two", ("b.txt", 5, "B5")),
        ];
        fixture.land(&[FAR_EDIT]);
        let (repo, git, model) = fixture.resolved(testing::counting_git(&fixture.scratch));

        for cut in &cuts {
            let verdict = check(&repo, &git, &model, &cut.tip, Some(&cut.target))
                .unwrap_or_else(|err| panic!("check: {err}"));
            assert_eq!(shown(&verdict).0, "not_landed");
        }
        let alone = whole_range_diffs(&fixture.scratch);
        assert_eq!(alone, 2, "control: `check` diffs the range once per call");

        let mut patches = IntegrationPatches::default();
        for cut in &cuts {
            let target = Some(&cut.target);
            let verdict = check_sharing(&repo, &git, &model, &cut.tip, target, &mut patches)
                .unwrap_or_else(|err| panic!("check_sharing: {err}"));
            assert_eq!(shown(&verdict).0, "not_landed");
        }
        assert_eq!(
            whole_range_diffs(&fixture.scratch) - alone,
            1,
            "two branches with one merge base diff the range once"
        );
    }

    /// `older` is cut first; its change lands and is reverted, and the
    /// workspace merges both. From there `squashed` lands and is edited
    /// later, and `redone` makes `older`'s change again, unlanded. So
    /// `older`'s range used for `redone` would call it landed, and the
    /// later range used for `older` would call it not landed.
    #[test]
    fn sharing_gives_each_branch_its_own_verdict() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut fixture = Fixture::new("landed-shared-verdicts");
        let older = fixture.cut_with("older", ("a.txt", 2, "A2"));
        fixture.land(&[("a.txt", 2, "A2")]);
        fixture.land(&[("a.txt", 2, "a2")]);
        fixture.git(&["checkout", "-q", "ws"]);
        fixture.git_dated(&["merge", "-q", "--no-ff", "--no-edit", "origin/develop"]);
        let squashed = fixture.cut_with("squashed", ("b.txt", 5, "B5"));
        let redone = fixture.cut_with("redone", ("a.txt", 2, "A2"));
        fixture.land(&[("b.txt", 5, "B5")]);
        fixture.land(&[("b.txt", 5, "B5 later")]);
        let (repo, git, model) = fixture.resolved(fixture.scratch.env.clone());

        let not_landed = Verdict::NotLanded {
            paths: vec![b"a.txt".to_vec()],
            commits: vec![redone.tip.clone()],
        };
        let mut judged = [
            ("older", older, Verdict::Landed(Landed::Squash)),
            ("squashed", squashed, Verdict::Landed(Landed::Squash)),
            ("redone", redone, not_landed),
        ];
        for (name, cut, expected) in &judged {
            let alone = check(&repo, &git, &model, &cut.tip, Some(&cut.target))
                .unwrap_or_else(|err| panic!("check {name}: {err}"));
            assert_eq!(&alone, expected, "{name} judged alone");
        }
        for order in ["older first", "older last"] {
            let mut patches = IntegrationPatches::default();
            for (name, cut, expected) in &judged {
                let target = Some(&cut.target);
                let shared = check_sharing(&repo, &git, &model, &cut.tip, target, &mut patches)
                    .unwrap_or_else(|err| panic!("check_sharing {name}: {err}"));
                assert_eq!(&shared, expected, "{name} judged with {order}");
            }
            judged.reverse();
        }
    }

    /// One of a few patches, some of which share their id or their text.
    fn patch() -> impl Strategy<Value = Patch> {
        (0..2_u8, 0..2_u8).prop_map(|(id, text)| Patch {
            id: id.to_string(),
            text: vec![text],
        })
    }

    proptest! {
        // No failure file: the container mounts the checkout read-only.
        #![proptest_config(proptest::test_runner::Config {
            cases: 1024,
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        /// D-49, #146: a patch is vouched for exactly when each of the branch's
        /// commits with it and each arrival at the combined change can be
        /// covered by enough distinct integration commits with the same patch-id and
        /// text that the branch does not hold itself.
        #[test]
        fn each_commit_needs_an_integration_commit_of_its_own(
            asked in patch(),
            extra in 0..7usize,
            own in prop::collection::vec(patch(), 0..6),
            integration in prop::collection::vec((patch(), prop::bool::weighted(0.8)), 0..12),
        ) {
            let mut landed = PatchTexts::new();
            let mut theirs = HashSet::new();
            let mut free = Vec::new();
            for (at, (patch, apart)) in integration.into_iter().enumerate() {
                let commit = ObjectId::for_test(&format!("{at:040x}"));
                if apart {
                    theirs.insert(commit.clone());
                    free.push(patch.clone());
                }
                let texts = landed.entry(patch.id).or_default();
                texts.entry(patch.text).or_default().insert(commit);
            }
            let mut take = || {
                let found = free.iter().position(|other| *other == asked);
                found.map(|at| free.swap_remove(at)).is_some()
            };
            let mut each = true;
            let mut alike = 0;
            for _ in own.iter().filter(|patch| **patch == asked) {
                alike += 1;
                each &= take();
            }
            for _ in 0..extra.max(usize::from(alike == 0)) {
                each &= take();
            }
            let own: Vec<&Patch> = own.iter().collect();
            prop_assert_eq!(vouched(Some(&landed), &asked, &own, extra, &theirs), each);
        }
    }
}
