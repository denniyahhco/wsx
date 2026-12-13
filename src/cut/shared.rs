//! Gate B (D-13): every non-personal path the replayed PR tip adds over the
//! fetched base needs a `shared` entry that trusted workspace history
//! introduced. With `S` the source tip, `B` the fetched base and `W` the
//! workspace tip:
//!
//! - `G` is `rev-list --parents S ^B`, the source's commits outside the base.
//! - `T` is `rev-list --first-parent --parents W`, the workspace tip's full
//!   first-parent line with no exclusion (A-10-05-1), in order from `W`.
//! - The fork point `P` is the first commit of `T` the source contains that
//!   no pick is an ancestor-or-self of. With none, nothing is authorized:
//!   there is no merge-base or whole-range fallback.
//! - The cut range `R` is `G` less the ancestors-or-self of `P`, plus every
//!   selected commit (picked, dropped or already applied).
//! - A candidate is a non-merge commit on `T` outside the base that changes
//!   `.wsx.conf`; it introduces `shared E` when its manifest has `E` and its
//!   first parent's does not. A manifest that does not parse, or cannot be
//!   read, introduces nothing.
//! - `E` authorizes a path when there is a fork point, `E` is a shared entry
//!   of the workspace tip's manifest, `E` covers the path and a candidate
//!   outside `R` introduced `E`.
//!
//! The decision is made by the pure functions below; `read_trust` does the
//! git reads.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::git::{Error, Git, MODE_GITLINK, MODE_SYMLINK, MODE_TREE, ObjectId, Repo};
use crate::model::Model;
use crate::model::manifest::{self, EntryKind, Manifest, covers};

/// The path whose first-parent history introduces shared entries.
const MANIFEST: &[u8] = b".wsx.conf";

/// Commits and their parents, as `rev-list --parents` prints them.
type Graph = BTreeMap<ObjectId, Vec<ObjectId>>;

/// A candidate on the workspace line and the shared entries it introduced.
type Introduction = (ObjectId, Vec<Vec<u8>>);

/// A commit's `.wsx.conf` as Gate B reads it.
enum Recorded {
    /// The commit holds no `.wsx.conf`: a manifest with no entries.
    Absent,
    /// The commit's `.wsx.conf` parsed.
    Parsed(Manifest),
    /// The commit's `.wsx.conf` is not a regular file, its blob is missing
    /// or it does not parse: it introduces nothing, and a commit whose
    /// first parent records it introduces nothing either (fail closed).
    Refused,
}

impl Recorded {
    /// A `.wsx.conf` blob: parsed, or refused when `manifest::parse` refuses.
    fn from_blob(bytes: &[u8]) -> Self {
        manifest::parse(bytes).map_or(Self::Refused, Self::Parsed)
    }
}

/// What a fork point lets Gate B trust: the cut range and the introductions.
struct Trust {
    range: BTreeSet<ObjectId>,
    introductions: Vec<Introduction>,
}

/// The non-personal paths the PR tip `tip` adds over the fetched base `base`
/// that no shared entry authorizes, in diff order. Empty means Gate B passes.
#[expect(
    clippy::too_many_arguments,
    reason = "the three tips, the cut's two commit lists and the reads they need are \
              Gate B's whole input; a struct would only rename them"
)]
pub(super) fn unauthorized_paths(
    repo: &Repo,
    git: &Git,
    model: &Model,
    source_tip: &ObjectId,
    base: &ObjectId,
    tip: &ObjectId,
    selected: &[ObjectId],
    picks: &[ObjectId],
) -> Result<Vec<Vec<u8>>, Error> {
    let new = new_paths(repo, git, model, base, tip)?;
    if new.is_empty() {
        return Ok(new);
    }
    let trust = read_trust(repo, git, model, source_tip, base, selected, picks)?;
    Ok(new
        .into_iter()
        .filter(|path| authorizing(&model.manifest, path, trust.as_ref()).is_none())
        .collect())
}

/// The paths that differ between `base` and `tip`, that `base` holds no
/// entry at and that are not personal, in diff order.
fn new_paths(
    repo: &Repo,
    git: &Git,
    model: &Model,
    base: &ObjectId,
    tip: &ObjectId,
) -> Result<Vec<Vec<u8>>, Error> {
    let changed = repo.differing_tree_paths(git, base, tip)?;
    let lookups: Vec<&[u8]> = changed.iter().map(Vec::as_slice).collect();
    let at_base = repo.lookup_paths(git, base, &lookups)?;
    Ok(changed
        .iter()
        .zip(at_base)
        .filter(|(path, entry)| entry.is_none() && !model.is_personal(path))
        .map(|(path, _)| path.clone())
        .collect())
}

/// The git reads behind the rule: `G`, `T`, the `T` commits outside the
/// source, and, only when there is a fork point, the candidates and their
/// manifests. No fork point is no trust, with no fallback.
fn read_trust(
    repo: &Repo,
    git: &Git,
    model: &Model,
    source_tip: &ObjectId,
    base: &ObjectId,
    selected: &[ObjectId],
    picks: &[ObjectId],
) -> Result<Option<Trust>, Error> {
    let workspace = &model.workspace_tip;
    let graph: Graph = repo
        .commits_with_parents(git, source_tip, std::slice::from_ref(base), false)?
        .into_iter()
        .collect();
    let trusted = repo.commits_with_parents(git, workspace, &[], true)?;
    let outside_source: BTreeSet<ObjectId> = repo
        .commits_with_parents(git, workspace, std::slice::from_ref(source_tip), true)?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let line: Vec<ObjectId> = trusted.iter().map(|(id, _)| id.clone()).collect();
    let fork = fork_point(&line, &outside_source, &graph, picks);
    let introductions = if fork.is_some() {
        let candidates =
            repo.first_parent_changes(git, workspace, std::slice::from_ref(base), MANIFEST)?;
        let mut commits = BTreeSet::new();
        for (id, parents) in &trusted {
            if candidates.contains(id) {
                commits.insert(id.clone());
                commits.extend(parents.first().cloned());
            }
        }
        let manifests = recorded_manifests(repo, git, &commits)?;
        introductions(&candidates, &trusted, &manifests)
    } else {
        Vec::new()
    };
    Ok(trust(fork, &graph, selected, introductions))
}

/// Each of `commits` with its `.wsx.conf`: one lookup per commit and one
/// blob read for them all.
fn recorded_manifests(
    repo: &Repo,
    git: &Git,
    commits: &BTreeSet<ObjectId>,
) -> Result<BTreeMap<ObjectId, Recorded>, Error> {
    let mut manifests = BTreeMap::new();
    let mut blobs = Vec::new();
    for commit in commits {
        let found = repo.lookup_paths(git, commit, &[MANIFEST])?;
        match found.into_iter().next().flatten() {
            None => {
                manifests.insert(commit.clone(), Recorded::Absent);
            }
            Some(entry) if matches!(entry.mode, MODE_TREE | MODE_GITLINK | MODE_SYMLINK) => {
                manifests.insert(commit.clone(), Recorded::Refused);
            }
            Some(entry) => blobs.push((commit.clone(), entry.id)),
        }
    }
    let ids: Vec<ObjectId> = blobs.iter().map(|(_, id)| id.clone()).collect();
    for ((commit, _), bytes) in blobs.into_iter().zip(repo.read_blobs(git, &ids)?) {
        let recorded = bytes.map_or(Recorded::Refused, |bytes| Recorded::from_blob(&bytes));
        manifests.insert(commit, recorded);
    }
    Ok(manifests)
}

/// The fork point: the first of `trusted` (`T`, in order from `W`) that is
/// not in `outside_source` and is not a descendant-or-self of any pick, as
/// `graph` (`G`) records descent; `None` when no commit qualifies.
fn fork_point(
    trusted: &[ObjectId],
    outside_source: &BTreeSet<ObjectId>,
    graph: &Graph,
    picks: &[ObjectId],
) -> Option<ObjectId> {
    let after_picks = descendants(graph, picks);
    trusted
        .iter()
        .find(|commit| !outside_source.contains(*commit) && !after_picks.contains(*commit))
        .cloned()
}

/// `roots` and every commit of `graph` that descends from one of them.
fn descendants(graph: &Graph, roots: &[ObjectId]) -> BTreeSet<ObjectId> {
    let mut children: BTreeMap<&ObjectId, Vec<&ObjectId>> = BTreeMap::new();
    for (commit, parents) in graph {
        for parent in parents {
            children.entry(parent).or_default().push(commit);
        }
    }
    let mut seen: BTreeSet<ObjectId> = roots.iter().cloned().collect();
    let mut queue: VecDeque<&ObjectId> = roots.iter().collect();
    while let Some(commit) = queue.pop_front() {
        for child in children.get(commit).into_iter().flatten() {
            if seen.insert((*child).clone()) {
                queue.push_back(child);
            }
        }
    }
    seen
}

/// The cut range: the commits of `graph` that are not ancestors-or-self of
/// `fork`, plus every selected commit. A fork outside `graph` (in the base's
/// history) leaves all of `graph` in the range.
fn cut_range(graph: &Graph, fork: &ObjectId, selected: &[ObjectId]) -> BTreeSet<ObjectId> {
    let mut below = BTreeSet::new();
    let mut stack = vec![fork];
    while let Some(commit) = stack.pop() {
        let Some(parents) = graph.get(commit) else {
            continue;
        };
        if below.insert(commit.clone()) {
            stack.extend(parents);
        }
    }
    graph
        .keys()
        .filter(|commit| !below.contains(*commit))
        .chain(selected)
        .cloned()
        .collect()
}

/// The shared entries `own` has and `parent` does not, in `own`'s order,
/// each once. No `own` manifest introduces nothing; no `parent` manifest has
/// no entries.
fn introduced(own: Option<&Manifest>, parent: Option<&Manifest>) -> Vec<Vec<u8>> {
    let Some(own) = own else {
        return Vec::new();
    };
    let before: BTreeSet<&[u8]> = parent.into_iter().flat_map(shared_entries).collect();
    let mut entries: Vec<Vec<u8>> = Vec::new();
    for entry in shared_entries(own) {
        if !before.contains(entry) && !entries.iter().any(|seen| seen == entry) {
            entries.push(entry.to_vec());
        }
    }
    entries
}

/// What each candidate introduced against its first parent on `trusted`. A
/// candidate `trusted` does not list introduces nothing, and so does one
/// whose own or first parent's manifest is `Recorded::Refused`.
fn introductions(
    candidates: &[ObjectId],
    trusted: &[(ObjectId, Vec<ObjectId>)],
    manifests: &BTreeMap<ObjectId, Recorded>,
) -> Vec<Introduction> {
    let first_parents: BTreeMap<&ObjectId, Option<&ObjectId>> = trusted
        .iter()
        .map(|(commit, parents)| (commit, parents.first()))
        .collect();
    let read = |commit: &ObjectId| -> Option<Option<&Manifest>> {
        match manifests.get(commit) {
            None | Some(Recorded::Refused) => None,
            Some(Recorded::Absent) => Some(None),
            Some(Recorded::Parsed(manifest)) => Some(Some(manifest)),
        }
    };
    candidates
        .iter()
        .filter_map(|commit| {
            let parent = first_parents.get(commit)?;
            let own = read(commit)?;
            let parent = match parent {
                Some(parent) => read(parent)?,
                None => None,
            };
            let entries = introduced(own, parent);
            (!entries.is_empty()).then(|| (commit.clone(), entries))
        })
        .collect()
}

/// The trust a fork point gives; `None` without one (D-13: with none,
/// nothing is authorized).
fn trust(
    fork: Option<ObjectId>,
    graph: &Graph,
    selected: &[ObjectId],
    introductions: Vec<Introduction>,
) -> Option<Trust> {
    let fork = fork?;
    Some(Trust {
        range: cut_range(graph, &fork, selected),
        introductions,
    })
}

/// Whether shared `entry` authorizes `path`: it covers the path and a
/// candidate outside `range` introduced it.
fn authorizes(
    entry: &[u8],
    path: &[u8],
    introductions: &[Introduction],
    range: &BTreeSet<ObjectId>,
) -> bool {
    covers(entry, path)
        && introductions.iter().any(|(commit, entries)| {
            !range.contains(commit) && entries.iter().any(|introduced| introduced == entry)
        })
}

/// The first shared entry of the workspace tip's `manifest` that authorizes
/// `path` under `trust`; none without trust.
fn authorizing<'m>(manifest: &'m Manifest, path: &[u8], trust: Option<&Trust>) -> Option<&'m [u8]> {
    let trust = trust?;
    shared_entries(manifest)
        .find(|entry| authorizes(entry, path, &trust.introductions, &trust.range))
}

fn shared_entries(manifest: &Manifest) -> impl Iterator<Item = &[u8]> {
    manifest
        .entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Shared)
        .map(|entry| entry.path.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOOLING_PATH: &[u8] = b"tooling/a.txt";

    fn id(n: u32) -> ObjectId {
        ObjectId::for_test(&format!("{n:040x}"))
    }

    fn graph(edges: &[(u32, &[u32])]) -> Graph {
        edges
            .iter()
            .map(|(commit, parents)| (id(*commit), parents.iter().map(|p| id(*p)).collect()))
            .collect()
    }

    fn ids(ns: &[u32]) -> Vec<ObjectId> {
        ns.iter().map(|n| id(*n)).collect()
    }

    fn set(ns: &[u32]) -> BTreeSet<ObjectId> {
        ns.iter().map(|n| id(*n)).collect()
    }

    fn parsed(text: &[u8]) -> Manifest {
        manifest::parse(text).expect("a valid manifest")
    }

    fn trusted(line: &[(u32, &[u32])]) -> Vec<(ObjectId, Vec<ObjectId>)> {
        line.iter()
            .map(|(commit, parents)| (id(*commit), ids(parents)))
            .collect()
    }

    fn recorded(entries: &[(u32, &[u8])]) -> BTreeMap<ObjectId, Recorded> {
        entries
            .iter()
            .map(|(commit, text)| (id(*commit), Recorded::from_blob(text)))
            .collect()
    }

    #[test]
    fn fork_point_is_the_first_trusted_commit_no_pick_precedes() {
        // b0 is the base; w1 the workspace seed; w2 a scoped workspace pick;
        // w3 a later workspace commit; x a workspace commit after the source.
        let (b0, w1, w2, w3, x) = (1, 2, 3, 4, 5);
        let g = graph(&[(w1, &[b0]), (w2, &[w1]), (w3, &[w2])]);
        let line = ids(&[x, w3, w2, w1, b0]);
        let outside = set(&[x]);
        assert_eq!(fork_point(&line, &outside, &g, &ids(&[w2])), Some(id(w1)));
        assert_eq!(
            fork_point(&line, &outside, &g, &[]),
            Some(id(w3)),
            "control: without picks the first contained commit"
        );
        assert_eq!(
            fork_point(&line, &outside, &g, &ids(&[w1])),
            Some(id(b0)),
            "every contained commit outside the base descends from the pick"
        );
    }

    #[test]
    fn fork_point_in_the_base_leaves_the_whole_source_in_range() {
        let (b0, s1, s2, w1) = (1, 2, 3, 4);
        let g = graph(&[(s1, &[b0]), (s2, &[s1])]);
        let fork = fork_point(&ids(&[w1, b0]), &set(&[w1]), &g, &ids(&[s1, s2]));
        assert_eq!(fork, Some(id(b0)));
        assert_eq!(cut_range(&g, &id(b0), &ids(&[s1, s2])), set(&[s1, s2]));
        assert_eq!(
            cut_range(&g, &id(s1), &ids(&[s2])),
            set(&[s2]),
            "control: a fork inside the source leaves its ancestors out"
        );
    }

    #[test]
    fn a_merge_introduction_never_authorizes() {
        // feature/declare's d declares shared tooling and is landed on the
        // workspace by merge m; git's --no-merges first-parent candidates
        // are [w1]; d, offered anyway, is not on the line.
        let (b0, w1, d, m, s1) = (1, 2, 3, 4, 5);
        let line = trusted(&[(m, &[w1, d]), (w1, &[b0]), (b0, &[])]);
        let manifests = recorded(&[
            (w1, b"shared src\n"),
            (d, b"shared src\nshared tooling\n"),
            (m, b"shared src\nshared tooling\n"),
            (b0, b""),
        ]);
        let found = introductions(&ids(&[d, w1]), &line, &manifests);
        assert_eq!(found, [(id(w1), vec![b"src".to_vec()])]);
        let tip = parsed(b"shared src\nshared tooling\n");
        let trust = Trust {
            range: set(&[s1]),
            introductions: found,
        };
        assert_eq!(authorizing(&tip, TOOLING_PATH, Some(&trust)), None);
        assert_eq!(
            authorizing(&tip, b"src/x", Some(&trust)),
            Some(b"src".as_slice()),
            "control: the direct declaration authorizes"
        );
    }

    #[test]
    fn an_introduction_inside_the_range_never_authorizes() {
        let introductions = vec![(id(7), vec![b"tooling".to_vec()])];
        assert!(!authorizes(
            b"tooling",
            TOOLING_PATH,
            &introductions,
            &set(&[7])
        ));
        assert!(
            authorizes(b"tooling", TOOLING_PATH, &introductions, &set(&[8])),
            "control: the same introduction outside the range authorizes"
        );
    }

    #[test]
    fn an_unparsable_manifest_introduces_nothing() {
        let (parent, own) = (1, 2);
        let line = trusted(&[(own, &[parent]), (parent, &[])]);
        let broken = recorded(&[(own, b"shared tooling\nbogus line\n"), (parent, b"")]);
        assert!(matches!(broken[&id(own)], Recorded::Refused));
        assert_eq!(introductions(&ids(&[own]), &line, &broken), []);
        let broken_parent = recorded(&[(own, b"shared tooling\n"), (parent, b"bogus\n")]);
        assert_eq!(introductions(&ids(&[own]), &line, &broken_parent), []);
        let valid = recorded(&[(own, b"shared tooling\n"), (parent, b"")]);
        assert_eq!(
            introductions(&ids(&[own]), &line, &valid),
            [(id(own), vec![b"tooling".to_vec()])],
            "control: the valid manifest introduces it"
        );
    }

    #[test]
    fn an_entry_missing_from_the_workspace_tip_authorizes_nothing() {
        let trust = Trust {
            range: BTreeSet::new(),
            introductions: vec![(id(1), vec![b"tooling".to_vec()])],
        };
        let tip = parsed(b"shared src\n");
        assert_eq!(authorizing(&tip, TOOLING_PATH, Some(&trust)), None);
        let declared = parsed(b"shared src\nshared tooling\n");
        assert_eq!(
            authorizing(&declared, TOOLING_PATH, Some(&trust)),
            Some(b"tooling".as_slice()),
            "control: the tip's entry authorizes"
        );
    }

    #[test]
    fn no_shared_history_authorizes_nothing() {
        let (s1, s2, w1, w2) = (1, 2, 3, 4);
        let g = graph(&[(s1, &[]), (s2, &[s1])]);
        let fork = fork_point(&ids(&[w2, w1]), &set(&[w2, w1]), &g, &ids(&[s1, s2]));
        assert_eq!(fork, None);
        let introductions = vec![(id(w2), vec![b"tooling".to_vec()])];
        let trust = trust(fork, &g, &ids(&[s1, s2]), introductions);
        assert!(trust.is_none());
        let tip = parsed(b"shared tooling\n");
        assert_eq!(authorizing(&tip, TOOLING_PATH, trust.as_ref()), None);
    }

    #[test]
    fn no_fork_point_on_the_first_parent_line_authorizes_nothing() {
        // The workspace line [d, m, o]: o a root of its own, m a merge whose
        // second parent is the integration tip i, d declaring shared
        // tooling. The source forks from i: i is a merge base of source and
        // workspace, but the source contains none of d, m, o.
        let (i, o, m, d, s1) = (1, 2, 3, 4, 5);
        let g = graph(&[(s1, &[i])]);
        let line = trusted(&[(d, &[m]), (m, &[o, i]), (o, &[])]);
        let line_ids: Vec<ObjectId> = line.iter().map(|(commit, _)| commit.clone()).collect();
        let manifests = recorded(&[(d, b"shared tooling\n"), (m, b""), (o, b"")]);
        let found = introductions(&ids(&[d]), &line, &manifests);
        assert_eq!(found, [(id(d), vec![b"tooling".to_vec()])]);
        let fork = fork_point(&line_ids, &set(&[d, m, o]), &g, &ids(&[s1]));
        assert_eq!(fork, None);
        let tip = parsed(b"shared tooling\n");
        let none = trust(fork, &g, &ids(&[s1]), found.clone());
        assert_eq!(authorizing(&tip, TOOLING_PATH, none.as_ref()), None);
        let with_fork = trust(Some(id(d)), &g, &ids(&[s1]), found);
        assert_eq!(
            authorizing(&tip, TOOLING_PATH, with_fork.as_ref()),
            Some(b"tooling".as_slice()),
            "control: only the missing fork point withholds the entry"
        );
    }
}
