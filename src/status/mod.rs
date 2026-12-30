//! `wsx status`: a repository's resolved state, as one report (STAT-01).
//!
//! It resolves the model once, before any other read, and judges it with the
//! evaluation `wsx check` runs (`check::run_on`), so the two commands cannot
//! disagree about a repository (D-02, D-23). It adds how far the workspace
//! and integration tips have moved apart, as git counts it (D-03), and every
//! worktree git lists with its branch (D-05). Whether wsx made a branch comes
//! from its record under `refs/wsx/new/`, never from its name (D-06). A cut
//! belongs to the branch its record under `refs/wsx/cut/` names as its source,
//! whatever the PR branch is called (D-08), and a cut record that cannot be
//! read fails the run rather than leave its cut out (D-09). A branch wsx made
//! is judged merged and landed by the two checks `wsx rm` asks, and one that
//! is not judged says why (D-07, D-28). Every read is local: nothing is
//! fetched, from a partial clone's promisor remote either (D-29), nothing is
//! locked, and nothing is changed: the landed check has git make a merge
//! again in a scratch repository of wsx's own, outside this one, and no program
//! the user configured runs for it (D-44). Only the
//! child that finds the rebase or bisect a worktree is detached for runs in
//! another worktree, and a directory that is missing or may not be read costs
//! that worktree's line alone (D-25, D-30, D-32).

pub mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use crate::check;
use crate::cut::record::{self, RecordedCut};
use crate::git::{self, ExactRef, Git, ObjectId, Paused, Repo, WorktreeEntry};
use crate::model::{self, Model, NEW_RECORD_PREFIX, RepoModel};
use crate::worktree::landed::{self, IntegrationPatches, Landed, Verdict};
use crate::{sync, worktree};

/// The prefix of a branch's full ref name.
const BRANCH_PREFIX: &[u8] = b"refs/heads/";

/// What one status run found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The check's judgement of the same model: the branches, their tips,
    /// the staleness, the hooks and the problems.
    pub check: check::Report,
    /// The remote the integration branch is read from, or `None`.
    pub base_remote: Option<Vec<u8>>,
    /// The remote PR branches are pushed to, or `None`.
    pub push_remote: Option<Vec<u8>>,
    /// The commits the workspace tip has that the integration tip lacks.
    pub ahead: i64,
    /// The commits the integration tip has that the workspace tip lacks.
    pub behind: i64,
    /// What makes the two counts differ from the complete history's.
    pub history: History,
    /// Every worktree git lists, in its order: the main one first.
    pub worktrees: Vec<Worktree>,
    /// Every cut record, in byte order of the PR branch.
    pub cuts: Vec<Cut>,
}

/// One worktree git lists (D-05).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    /// Its path, as git printed it.
    pub path: Vec<u8>,
    /// Whether it is the main worktree.
    pub main: bool,
    /// The short name of the branch checked out there, or that `paused` took
    /// HEAD off; `None` for a detached or bare entry.
    pub branch: Option<Vec<u8>>,
    /// What there holds the branch with HEAD detached (D-30, D-32).
    pub paused: Option<Operation>,
    /// The branch's tip; `None` without a branch and for one with no commit
    /// yet.
    pub tip: Option<ObjectId>,
    /// Whether it is locked.
    pub locked: bool,
    /// Whether git calls it prunable, which it never does for a locked one.
    pub prunable: bool,
    /// Whether its directory is gone, whatever git calls it (D-25), or the
    /// system's reason wsx cannot tell (D-30).
    pub missing: Result<bool, String>,
    /// Whether the branch has a `wsx new` record. A corrupt record, which git
    /// leaves out of its listing, reads as none, as `wsx rm` reads it.
    pub recorded: bool,
    /// Whether the branch's work is merged and landed, or why that was not
    /// judged; the same for every worktree on one branch.
    pub judgement: Judgement,
}

/// What git detaches HEAD from a branch for, until it is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// A rebase, which is rewriting the branch.
    Rebase,
    /// A bisect, which started on the branch.
    Bisect,
}

/// What status says of a branch's work. The two halves are judged together or
/// not at all (D-28).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judgement {
    /// Both checks ran.
    Judged {
        /// Whether the workspace tip contains the branch's tip.
        merged: bool,
        /// How the branch's own changes were found on the integration ref;
        /// `None` when they are not all there.
        landed: Option<Landed>,
    },
    /// Neither half is known.
    NotJudged(NotJudged),
}

impl Judgement {
    /// Whether the branch is merged, when it was judged.
    pub fn merged(self) -> Option<bool> {
        match self {
            Judgement::Judged { merged, .. } => Some(merged),
            Judgement::NotJudged(_) => None,
        }
    }

    /// The name of the method that found the branch landed, or `not_landed`,
    /// when it was judged.
    pub fn landed(self) -> Option<&'static str> {
        match self {
            Judgement::Judged { landed, .. } => Some(landed.map_or("not_landed", Landed::kind)),
            Judgement::NotJudged(_) => None,
        }
    }

    /// Why the branch was not judged, when it was not.
    pub fn not_judged(self) -> Option<NotJudged> {
        match self {
            Judgement::Judged { .. } => None,
            Judgement::NotJudged(reason) => Some(reason),
        }
    }
}

/// Why a worktree's branch was not judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotJudged {
    /// No branch is checked out there.
    NoBranch,
    /// The branch has no commit yet.
    Unborn,
    /// The branch has no `wsx new` record, so its fork is not known (D-06).
    Unrecorded,
    /// The repository is shallow, so neither check was run (D-24).
    ShallowHistory,
    /// A git child of one of the checks, or the one that asks which branch a
    /// detached worktree holds, ran into its time limit.
    TimedOut,
    /// The checks need an object that is not in this partial clone: one the
    /// clone left out, or one lost to damage, which wsx does not tell apart
    /// (D-29, D-32).
    MissingObjects,
    /// No branch is checked out there by git's listing, and wsx may not read
    /// whether a rebase or a bisect there detached HEAD from one (D-30), or the
    /// directory is no longer this repository's worktree.
    WorktreeUnreadable,
}

impl NotJudged {
    /// The reason as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            NotJudged::NoBranch => "no_branch",
            NotJudged::Unborn => "unborn",
            NotJudged::Unrecorded => "unrecorded",
            NotJudged::ShallowHistory => "shallow_history",
            NotJudged::TimedOut => "timed_out",
            NotJudged::MissingObjects => "missing_objects",
            NotJudged::WorktreeUnreadable => "worktree_unreadable",
        }
    }
}

/// One recorded cut (D-08). Branch names are short.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    /// The PR branch the record is for.
    pub pr_branch: Vec<u8>,
    /// Whether that branch still exists.
    pub pr_branch_exists: bool,
    /// The branch it was cut from.
    pub source: Vec<u8>,
    /// The source's tip when it was cut. A record keeps no commit alive, so
    /// the commit itself may be gone.
    pub source_tip: ObjectId,
    /// Whether the source still exists.
    pub source_exists: bool,
    /// Whether the source's tip is another commit now; `None` when the source
    /// is gone.
    pub source_moved: Option<bool>,
}

/// The cuts recorded as made from `branch`, compared byte for byte, in the
/// order of `cuts`.
pub fn cuts_of<'a>(cuts: &'a [Cut], branch: &[u8]) -> Vec<&'a Cut> {
    cuts.iter().filter(|cut| cut.source == branch).collect()
}

/// The source `branch` was cut from, when it is a recorded PR branch.
pub fn cut_from<'a>(cuts: &'a [Cut], branch: &[u8]) -> Option<&'a [u8]> {
    let cut = cuts.iter().find(|cut| cut.pr_branch == branch)?;
    Some(&cut.source)
}

/// Why git's counts may not be those of the complete history (D-24). Both
/// can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct History {
    /// The repository is shallow: commits below its boundary are not there
    /// to count.
    pub shallow: bool,
    /// The repository has a graft file, which gives commits other parents.
    pub grafted: bool,
}

/// Reports on `repo`. The model comes first (D-01), so its replace-ref guard
/// stands for every read after it, and every git child of the run has replace
/// refs off (`Git::with_replace_objects_off`) and lazy fetching off
/// (`Git::with_lazy_fetch_off`), so nothing is fetched (D-29). Divergence is
/// part of the report, never an error (D-04).
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off().with_lazy_fetch_off();
    // The refs are read after the model, so a commit made meanwhile would give
    // the workspace branch, or a local integration branch, a second tip in its
    // worktree's line. The whole is read again until both say the same (ER-17);
    // that the refs hold what they held the round before proves nothing (RR-06).
    for _ in 0..READS {
        let resolved = model::resolve(repo, git)?;
        let configured = matches!(resolved, RepoModel::Configured(_));
        let model = resolved.require()?;
        // Read from what git reads, never from a child that failed: a walk
        // fails only when it reaches the boundary, so the answer would change
        // as the branches grow.
        let history = History {
            shallow: repo.is_shallow(git)?,
            grafted: repo.graft_file_for(git)?.is_some(),
        };
        let check = check::run_on(repo, git, configured, &model)?;
        let counts = repo.count_ahead_behind(git, &model.workspace_tip, &model.integration.tip)?;
        let reading = read(repo, git)?;
        let workspace = sync::branch_ref(&model.workspace_branch);
        let integration = &model.integration;
        // A ref to an annotated tag has the tag's id, which the model peeled.
        let agrees = |name: &Vec<u8>, told: &ObjectId| {
            reading.refs.get(name).is_some_and(|id| {
                id == told || repo.peel_commit(id).is_ok_and(|commit| commit == *told)
            })
        };
        let listed = integration.full_ref.starts_with(BRANCH_PREFIX);
        if agrees(&workspace, &model.workspace_tip)
            && (!listed || agrees(&integration.full_ref, &integration.tip))
        {
            return report(repo, git, *model, history, check, counts, reading);
        }
    }
    Err(moving().into())
}

/// The report on `model` and `reading`, which agree on the tips they both have.
fn report(
    repo: &Repo,
    git: &Git,
    model: Model,
    history: History,
    check: check::Report,
    counts: git::CommitCounts,
    reading: Reading,
) -> Result<Report, model::Error> {
    let Reading {
        entries,
        looks,
        recorded,
        refs,
    } = reading;
    let mut patches = IntegrationPatches::default();
    let judgements = judgements(&entries, &refs, |tip, record| {
        // Both checks read history, and what is below the boundary could
        // turn either answer (D-24). They look past grafts by themselves.
        if history.shallow {
            return Ok(Judgement::NotJudged(NotJudged::ShallowHistory));
        }
        match merged_and_landed(repo, git, &model, tip, record, &mut patches) {
            Err(err) if repo.lacks_object_in_partial_clone(git, &err)? => {
                Ok(Judgement::NotJudged(NotJudged::MissingObjects))
            }
            judged => judged,
        }
    })?;
    let worktrees = entries
        .into_iter()
        .zip(looks)
        .zip(judgements)
        .enumerate()
        .map(|(index, ((entry, look), judgement))| {
            worktree(entry, look, index == 0, &refs, judgement)
        })
        .collect();
    let cuts = recorded
        .into_iter()
        .map(|recorded| cut(recorded, &refs))
        .collect();
    Ok(Report {
        check,
        base_remote: model.base_remote,
        push_remote: model.push_remote,
        ahead: counts.ahead,
        behind: counts.behind,
        history,
        worktrees,
        cuts,
    })
}

/// The worktrees, what `look` found in each, the cut records and the refs, all
/// read while other processes may change them.
struct Reading {
    entries: Vec<WorktreeEntry>,
    looks: Vec<Look>,
    recorded: Vec<RecordedCut>,
    refs: BTreeMap<Vec<u8>, ObjectId>,
}

/// How often `read` starts again before it gives up.
const READS: usize = 3;

/// One reading that holds together. The refs come last, so a branch made with a
/// worktree or a cut record read here is in them. One removed meanwhile is not,
/// so a worktree is taken to be on a branch with no commit only when a second
/// listing still has it there; otherwise everything is read again.
fn read(repo: &Repo, git: &Git) -> Result<Reading, model::Error> {
    for _ in 0..READS {
        let (mut entries, mut looks) = worktrees(repo, git)?;
        let recorded = record::read_all(repo, git)?;
        let refs = refs_of(repo, git, &entries, &recorded)?;
        let gone = |entry: &WorktreeEntry| {
            let branch = entry.branch.as_ref();
            branch.is_some_and(|branch| !refs.contains_key(branch))
        };
        if entries.iter().any(gone) {
            let again: Vec<(WorktreeEntry, Look)> = {
                let (entries, looks) = worktrees(repo, git)?;
                entries.into_iter().zip(looks).collect()
            };
            let still = |entry: &WorktreeEntry, look: &Look| {
                again.iter().any(|(listed, found)| {
                    listed.path == entry.path
                        && listed.branch == entry.branch
                        && found.paused == look.paused
                })
            };
            if !entries
                .iter()
                .zip(&looks)
                .all(|(entry, look)| !gone(entry) || still(entry, look))
            {
                continue;
            }
            // HEAD is a commit there, and the branch it came off is deleted.
            for (entry, look) in entries.iter_mut().zip(&mut looks) {
                if gone(entry) && look.paused.take().is_some() {
                    entry.branch = None;
                }
            }
        }
        return Ok(Reading {
            entries,
            looks,
            recorded,
            refs,
        });
    }
    Err(moving().into())
}

/// The error of a repository that changed on every one of `READS` readings.
fn moving() -> git::Error {
    git::Error::GitBadOutput {
        argv: vec!["worktree".into(), "list".into()],
        problem: format!(
            "the worktrees and their branches changed each of the {READS} times wsx read them; \
             run it again"
        ),
    }
}

/// Every worktree git lists, with what `look` finds there.
fn worktrees(repo: &Repo, git: &Git) -> Result<(Vec<WorktreeEntry>, Vec<Look>), git::Error> {
    let mut entries = repo.worktree_list(git)?;
    let looks = entries
        .iter_mut()
        .enumerate()
        .map(|(index, entry)| look(repo, git, entry, index == 0))
        .collect::<Result<_, _>>()?;
    Ok((entries, looks))
}

/// `refs_by_name` and, for each branch `entries` or `recorded` names that the
/// listing leaves out, what its exact ref says (D-31): git's listing skips a
/// ref it cannot read, so only a confirmed absence leaves the branch out here.
/// A ref that cannot be read, or that names no commit, is an error naming it,
/// and so is a listed one a cut record names whose object is not here: git
/// lists a ref without looking for its object, and nothing else would notice
/// (ER-08).
fn refs_of(
    repo: &Repo,
    git: &Git,
    entries: &[WorktreeEntry],
    recorded: &[RecordedCut],
) -> Result<BTreeMap<Vec<u8>, ObjectId>, git::Error> {
    if let Some(entry) = entries.iter().find(|entry| entry.unreadable) {
        return Err(git::Error::GitBadOutput {
            argv: vec!["worktree".into(), "list".into()],
            problem: format!(
                "it names neither a branch nor a detached HEAD for {}, so that worktree's HEAD, \
                 or the ref of the branch it is on, cannot be read",
                report::quoted(entry.path.as_os_str().as_bytes())
            ),
        });
    }
    let mut refs = refs_by_name(repo, git)?;
    let checked_out = entries.iter().filter_map(|entry| entry.branch.clone());
    let cut = recorded
        .iter()
        .flat_map(|cut| [&cut.source, &cut.pr_branch])
        .map(|branch| sync::branch_ref(branch));
    let named: BTreeSet<Vec<u8>> = checked_out.chain(cut).collect();
    for name in omitted(&refs, named) {
        match repo.exact_ref(git, &name)? {
            ExactRef::Absent => {}
            ExactRef::Direct(id) => {
                refs.insert(name, id);
            }
            ExactRef::Symbolic(target) => {
                return Err(git::Error::GitBadOutput {
                    argv: vec!["for-each-ref".into(), "refs/heads/".into()],
                    problem: format!(
                        "it leaves out {}, a symbolic ref to {}, which names no commit",
                        report::quoted(&name),
                        report::quoted(&target)
                    ),
                });
            }
        }
    }
    let of_cuts: Vec<(&Vec<u8>, &ObjectId)> = recorded
        .iter()
        .flat_map(|cut| [&cut.source, &cut.pr_branch])
        .filter_map(|branch| refs.get_key_value(&sync::branch_ref(branch)))
        .collect();
    let ids: Vec<ObjectId> = of_cuts.iter().map(|(_, id)| (*id).clone()).collect();
    let present = repo.objects_present(git, &ids)?;
    if let Some(((name, id), _)) = of_cuts.iter().zip(present).find(|(_, here)| !here) {
        return Err(git::Error::GitBadOutput {
            argv: vec!["for-each-ref".into(), "refs/heads/".into()],
            problem: format!(
                "{} names {id}, which is not in this repository",
                report::quoted(name)
            ),
        });
    }
    // A ref to an annotated tag has the tag's id, and the report's tips are
    // commits (TR-05). One that names no commit stays as it is.
    let sources = recorded.iter().map(|cut| sync::branch_ref(&cut.source));
    let checked_out = entries.iter().filter_map(|entry| entry.branch.clone());
    for name in checked_out.chain(sources) {
        if let Some(id) = refs.get_mut(&name)
            && let Ok(commit) = repo.peel_commit(id)
        {
            *id = commit;
        }
    }
    Ok(refs)
}

/// The names of `named` that `refs` does not hold and that could be a ref all
/// the same. A name git allows no ref to have, which a cut record can hold,
/// cannot, nor can a name below one `refs` holds; git fails when asked for
/// either.
fn omitted(refs: &BTreeMap<Vec<u8>, ObjectId>, named: BTreeSet<Vec<u8>>) -> Vec<Vec<u8>> {
    let below = |name: &[u8]| {
        let slashes = name.iter().enumerate().filter(|(_, byte)| **byte == b'/');
        slashes
            .into_iter()
            .any(|(end, _)| refs.contains_key(&name[..end]))
    };
    named
        .into_iter()
        .filter(|name| {
            !refs.contains_key(name) && !below(name) && git::check_full_ref_name(name).is_ok()
        })
        .collect()
}

/// Every branch and every `wsx new` record with the object it names, by full
/// ref name, from one listing.
fn refs_by_name(repo: &Repo, git: &Git) -> Result<BTreeMap<Vec<u8>, ObjectId>, git::Error> {
    let patterns = [BRANCH_PREFIX.to_vec(), NEW_RECORD_PREFIX.to_vec()];
    let listed = repo.list_refs(git, &patterns)?;
    Ok(listed
        .into_iter()
        .map(|record| (record.name, record.id))
        .collect())
}

/// The short name of the branch checked out at `entry`.
fn short_branch(entry: &WorktreeEntry) -> Option<&[u8]> {
    entry.branch.as_deref()?.strip_prefix(BRANCH_PREFIX)
}

/// The judgement of each of `entries`, in their order. `check`, given a
/// branch's tip and its record, runs once per distinct branch that has both,
/// at the first worktree holding it.
fn judgements(
    entries: &[WorktreeEntry],
    refs: &BTreeMap<Vec<u8>, ObjectId>,
    mut check: impl FnMut(&ObjectId, &ObjectId) -> Result<Judgement, git::Error>,
) -> Result<Vec<Judgement>, git::Error> {
    let mut judged: BTreeMap<&[u8], Judgement> = BTreeMap::new();
    let mut judgements = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(branch) = short_branch(entry) else {
            judgements.push(Judgement::NotJudged(NotJudged::NoBranch));
            continue;
        };
        let judgement = match judged.get(branch) {
            Some(judgement) => *judgement,
            None => judge(branch, refs, &mut check)?,
        };
        judged.insert(branch, judgement);
        judgements.push(judgement);
    }
    Ok(judgements)
}

/// The judgement of `branch`, from `check` when it has a tip and a record in
/// `refs`. A check that ran into a child's time limit leaves this branch not
/// judged, whichever half it was in; any other failure is the run's (D-28).
fn judge(
    branch: &[u8],
    refs: &BTreeMap<Vec<u8>, ObjectId>,
    check: &mut impl FnMut(&ObjectId, &ObjectId) -> Result<Judgement, git::Error>,
) -> Result<Judgement, git::Error> {
    let Some(tip) = refs.get(&sync::branch_ref(branch)) else {
        return Ok(Judgement::NotJudged(NotJudged::Unborn));
    };
    let Some(record) = refs.get(&worktree::record_ref(branch)) else {
        return Ok(Judgement::NotJudged(NotJudged::Unrecorded));
    };
    match check(tip, record) {
        Err(git::Error::GitTimedOut { .. }) => Ok(Judgement::NotJudged(NotJudged::TimedOut)),
        judged => judged,
    }
}

/// The two checks `wsx rm` asks of a branch at `tip` with the record
/// `record`, in its order. Both run whatever the first says: a branch can
/// have landed without being merged into the workspace branch (D-07).
fn merged_and_landed(
    repo: &Repo,
    git: &Git,
    model: &Model,
    tip: &ObjectId,
    record: &ObjectId,
    patches: &mut IntegrationPatches,
) -> Result<Judgement, git::Error> {
    let merged = repo.is_ancestor(git, tip, &model.workspace_tip)?;
    let landed = match landed::check_sharing(repo, git, model, tip, Some(record), patches)? {
        Verdict::Landed(landed) => Some(landed),
        Verdict::NotLanded { .. } => None,
    };
    Ok(Judgement::Judged { merged, landed })
}

/// `entry` joined with what `look` found there, with the ref and the record of
/// its branch in `refs`, each by its exact full name, and with its
/// `judgement`.
fn worktree(
    entry: WorktreeEntry,
    look: Look,
    main: bool,
    refs: &BTreeMap<Vec<u8>, ObjectId>,
    judgement: Judgement,
) -> Worktree {
    let branch = short_branch(&entry);
    let tip = branch.and_then(|branch| refs.get(&sync::branch_ref(branch)));
    let recorded = branch.is_some_and(|branch| refs.contains_key(&worktree::record_ref(branch)));
    Worktree {
        path: entry.path.as_os_str().as_bytes().to_vec(),
        main,
        branch: branch.map(<[u8]>::to_vec),
        paused: look.paused,
        tip: tip.cloned(),
        locked: entry.locked,
        prunable: entry.prunable,
        missing: look.missing,
        recorded,
        judgement: look.unknown.map_or(judgement, Judgement::NotJudged),
    }
}

/// `recorded` joined with its two branches in `refs`. The source's tip is
/// compared with the recorded one by id, so no commit is read.
fn cut(recorded: RecordedCut, refs: &BTreeMap<Vec<u8>, ObjectId>) -> Cut {
    let source_now = refs.get(&sync::branch_ref(&recorded.source));
    Cut {
        pr_branch_exists: refs.contains_key(&sync::branch_ref(&recorded.pr_branch)),
        source_exists: source_now.is_some(),
        source_moved: source_now.map(|tip| *tip != recorded.source_tip),
        pr_branch: recorded.pr_branch,
        source: recorded.source,
        source_tip: recorded.source_tip,
    }
}

/// What `look` found in a worktree's directory.
struct Look {
    /// As `Worktree::missing`.
    missing: Result<bool, String>,
    /// As `Worktree::paused`.
    paused: Option<Operation>,
    /// Why wsx cannot say which branch the entry holds, when the listing has
    /// none and a rebase or bisect there may have detached it from one.
    unknown: Option<NotJudged>,
}

/// Looks into the directory of `entry`, and puts it on the branch a rebase or a
/// bisect there took HEAD off: `wsx rm` counts a worktree mid-rebase, and
/// `wsx cut` one in either, as holding it (D-30, D-32). A directory wsx may
/// not read costs only what it would have said, never the run.
fn look(repo: &Repo, git: &Git, entry: &mut WorktreeEntry, main: bool) -> Result<Look, git::Error> {
    let mut look = Look {
        missing: is_missing(&entry.path),
        paused: None,
        unknown: None,
    };
    if entry.branch.is_some() || entry.unreadable || look.missing == Ok(true) {
        return Ok(look);
    }
    let paused = match &look.missing {
        Ok(_) => paused(repo, git, &entry.path, main).or_else(not_known),
        Err(_) => Ok(Err(NotJudged::WorktreeUnreadable)),
    };
    match paused {
        Ok(Ok(Paused::Rebase(branch))) => {
            look.paused = Some(Operation::Rebase);
            entry.branch = Some(branch);
        }
        Ok(Ok(Paused::Bisect(branch))) => {
            look.paused = Some(Operation::Bisect);
            entry.branch = Some(branch);
        }
        Ok(Ok(Paused::No)) => {}
        Ok(Ok(Paused::OtherRepository)) => look.unknown = Some(NotJudged::WorktreeUnreadable),
        Ok(Err(reason)) => look.unknown = Some(reason),
        // Removed since the first question.
        Err(_) if is_missing(&entry.path) == Ok(true) => look.missing = Ok(true),
        Err(err) => return Err(err),
    }
    Ok(look)
}

/// Which branch a rebase or a bisect detached HEAD from in the worktree
/// `path`, or why it is not known. git answers for the repository around a
/// directory that has no `.git`, so it is not asked there; a bare repository, a
/// main entry, has none and neither operation. A `.git` wsx may not read is an
/// access failure here, where the system says so, rather than one git words.
fn paused(
    repo: &Repo,
    git: &Git,
    path: &Path,
    main: bool,
) -> Result<Result<Paused, NotJudged>, git::Error> {
    let dot_git = path.join(".git");
    match git::open_without_waiting(&dot_git) {
        Ok(_) => repo.paused_branch(git, path).map(Ok),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(if main {
            Ok(Paused::No)
        } else {
            Err(NotJudged::WorktreeUnreadable)
        }),
        Err(source) => Err(git::Error::Io {
            what: format!("open {}", dot_git.display()),
            source,
        }),
    }
}

/// The reason a worktree's branch is not known after `err`: wsx may not read
/// there (D-30), or the child ran into its time limit (D-28). Every other
/// failure is the run's.
fn not_known(err: git::Error) -> Result<Result<Paused, NotJudged>, git::Error> {
    match err {
        git::Error::Io { source, .. } if source.kind() == ErrorKind::PermissionDenied => {
            Ok(Err(NotJudged::WorktreeUnreadable))
        }
        git::Error::GitTimedOut { .. } => Ok(Err(NotJudged::TimedOut)),
        err => Err(err),
    }
}

/// Whether the worktree directory `path` is gone, or the system's reason it
/// cannot say. One below a path that is now a file is gone too, which
/// `sync::worktree_dir_exists` gives as an error.
fn is_missing(path: &Path) -> Result<bool, String> {
    match sync::worktree_dir_exists(path) {
        Ok(exists) => Ok(!exists),
        Err(git::Error::Io { source, .. }) if source.kind() == ErrorKind::NotADirectory => Ok(true),
        Err(git::Error::Io { source, .. }) => Err(source.to_string()),
        Err(err) => Err(format!("{err:#}")),
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use proptest::test_runner::Config;

    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;
    use crate::git::testing::{self, Scratch, T0, TICK, git_ok};

    /// The cases the property runs.
    const PROPERTY_CASES: u32 = 2048;

    /// The three branches of `judged_with`, each made by wsx.
    const BRANCHES: [&[u8]; 3] = [b"one", b"two", b"three"];

    /// A listed worktree on `branch`.
    fn entry(branch: &[u8]) -> WorktreeEntry {
        WorktreeEntry {
            path: PathBuf::from("/worktree"),
            branch: Some(sync::branch_ref(branch)),
            prunable: false,
            locked: false,
            unreadable: false,
        }
    }

    /// A judgement as its `merged`, `landed` and `not_judged` in the JSON
    /// output.
    type Shown = (Option<bool>, Option<&'static str>, Option<&'static str>);

    /// What `judgements` makes of one worktree per branch of `BRANCHES` when
    /// the check of the second one ends in `error` and finds the first merged
    /// and landed and the third neither.
    fn judged_with(error: git::Error) -> Result<Vec<Shown>, git::Error> {
        let mut refs = BTreeMap::new();
        for (branch, digit) in BRANCHES.into_iter().zip(["1", "2", "3"]) {
            let tip = ObjectId::for_test(&digit.repeat(40));
            refs.insert(sync::branch_ref(branch), tip.clone());
            refs.insert(worktree::record_ref(branch), tip);
        }
        let of = |branch: &[u8]| refs[&sync::branch_ref(branch)].clone();
        let mut error = Some(error);
        let judged = judgements(&BRANCHES.map(entry), &refs, |tip, _| {
            if *tip == of(b"two") {
                return Err(error.take().expect("the second branch is judged once"));
            }
            let first = *tip == of(b"one");
            Ok(Judgement::Judged {
                merged: first,
                landed: first.then_some(Landed::Content),
            })
        })?;
        let shown = judged.into_iter().map(|judgement| {
            let reason = judgement.not_judged().map(NotJudged::name);
            (judgement.merged(), judgement.landed(), reason)
        });
        Ok(shown.collect())
    }

    /// N6: only a refused access and a time limit leave a worktree's branch not
    /// known; every other failure, and its own words, stay the run's.
    #[test]
    fn only_access_and_time_hide_a_branch() {
        let io = |kind: ErrorKind| git::Error::Io {
            what: "read x".to_owned(),
            source: kind.into(),
        };
        let reason = |err| not_known(err).map(|known| known.expect_err("not a branch"));
        assert_eq!(
            reason(io(ErrorKind::PermissionDenied)).expect("access"),
            NotJudged::WorktreeUnreadable
        );
        let timed_out = git::Error::GitTimedOut {
            argv: Vec::new(),
            after: Duration::from_secs(1),
        };
        assert_eq!(reason(timed_out).expect("time"), NotJudged::TimedOut);
        for err in [
            io(ErrorKind::InvalidData),
            io(ErrorKind::NotFound),
            git::Error::GitFailed {
                argv: Vec::new(),
                status: Some(128),
                stderr: b"fatal: Permission denied\n".to_vec(),
            },
            git::Error::GitBadOutput {
                argv: Vec::new(),
                problem: "p".to_owned(),
            },
        ] {
            let said = err.to_string();
            let failed = reason(err).expect_err("the run fails");
            assert_eq!(failed.to_string(), said);
        }
    }

    /// D-28: a check that runs into its time limit costs its own branch the
    /// whole verdict and no other branch anything, and the run goes on.
    #[test]
    fn a_timed_out_check_marks_only_its_branch() {
        let judged = judged_with(git::Error::GitTimedOut {
            argv: vec!["merge-base".into()],
            after: Duration::from_secs(1),
        });
        let landed = Landed::Content.kind();
        assert_eq!(
            judged.map_err(|err| err.to_string()),
            Ok(vec![
                (Some(true), Some(landed), None),
                (None, None, Some("timed_out")),
                (Some(false), Some("not_landed"), None),
            ])
        );
    }

    /// D-28: any other failure of a check is the run's own failure.
    #[test]
    fn another_check_failure_fails_the_run() {
        let judged = judged_with(git::Error::GitFailed {
            argv: vec!["merge-base".into()],
            status: Some(128),
            stderr: b"fatal: broken".to_vec(),
        });
        match judged {
            Err(git::Error::GitFailed { status, stderr, .. }) => {
                assert_eq!((status, stderr), (Some(128), b"fatal: broken".to_vec()));
            }
            other => panic!("expected the check's own GitFailed, got {other:?}"),
        }
    }

    /// D-07: a run that judges two unlanded branches made from one workspace
    /// commit diffs the integration's commits since their merge-base once.
    #[test]
    fn integration_patches_are_read_once() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("status-patches-once").unwrap_or_else(|err| panic!("{err}"));
        let source = scratch.root.join("source");
        let work = scratch.root.join("work");
        let git = |dir: &Path, args: &[&str]| {
            git_ok(&scratch, dir, args).unwrap_or_else(|err| panic!("{err}"));
        };
        let mut epoch = T0;
        let mut commit = |dir: &Path, name: &str| {
            epoch += TICK;
            testing::write(&dir.join(name), b"only .planning\n")
                .and_then(|()| testing::commit_all(&scratch, dir, name, epoch))
                .unwrap_or_else(|err| panic!("{err}"));
        };
        git(&scratch.root, &["init", "-q", "-b", "develop", "source"]);
        commit(&source, "base.txt");
        git(&scratch.root, &["clone", "-q", "source", "work"]);
        git(&work, &["checkout", "-q", "-b", "ws", "origin/develop"]);
        commit(&work, ".wsx.conf");
        for (key, value) in [
            ("wsx.sourceBranch", "ws"),
            ("wsx.baseRemote", "origin"),
            ("wsx.baseRef", "develop"),
        ] {
            git(&work, &["config", "--local", key, value]);
        }
        for branch in ["one", "two"] {
            let dir = scratch.root.join(branch);
            let path = dir.to_str().expect("a UTF-8 scratch path");
            git(&work, &["worktree", "add", "-q", "-b", branch, path, "ws"]);
            git(
                &work,
                &["update-ref", &format!("refs/wsx/new/{branch}"), "ws"],
            );
            commit(&dir, &format!("{branch}.txt"));
        }
        commit(&source, "upstream.txt");
        git(&work, &["fetch", "-q", "origin"]);

        let repo = Repo::discover(&work).unwrap_or_else(|err| panic!("discover: {err}"));
        let counting = Git::for_repo(testing::counting_git(&scratch), &repo);
        let report = run(&repo, &counting).unwrap_or_else(|err| panic!("status: {err}"));
        let judged: Vec<Option<&str>> = report
            .worktrees
            .iter()
            .map(|worktree| worktree.judgement.landed())
            .collect();
        assert_eq!(judged, [None, Some("not_landed"), Some("not_landed")]);
        let whole_range =
            "diff-tree --stdin --always -p --root --no-renames --ignore-submodules=none";
        let calls = testing::fake_git_log(&scratch);
        let diffs = calls.iter().filter(|call| call.ends_with(whole_range));
        assert_eq!(diffs.count(), 1, "whole-range diffs in {calls:#?}");
    }

    /// Branch names one of which is another's prefix, with and without `-pr`,
    /// and names that are not UTF-8, two of which read alike when converted
    /// lossily.
    const NAMES: [&[u8]; 9] = [
        b"feature",
        b"feature/topic",
        b"feature/topic-pr",
        b"feature/topic-pr-pr",
        b"feature/topic2",
        b"topic",
        b"feature/\xfe",
        b"feature/\xff",
        b"feature/\xff-pr",
    ];

    fn name() -> impl Strategy<Value = Vec<u8>> {
        prop::sample::select(NAMES.to_vec()).prop_map(<[u8]>::to_vec)
    }

    /// The cuts `records` (the source by PR branch) give, in the byte order of
    /// the PR branch `record::read_all` gives them in.
    fn cuts(records: &BTreeMap<Vec<u8>, Vec<u8>>) -> Vec<Cut> {
        let recorded = records.iter().map(|(pr_branch, source)| RecordedCut {
            pr_branch: pr_branch.clone(),
            source: source.clone(),
            source_tip: ObjectId::for_test(&"1".repeat(40)),
        });
        recorded
            .map(|record| cut(record, &BTreeMap::new()))
            .collect()
    }

    /// What the refs and the check say of one branch.
    #[derive(Clone, Copy, Debug)]
    enum State {
        Unborn,
        Unrecorded,
        Merged(bool),
        TimedOut,
    }

    fn state() -> impl Strategy<Value = State> {
        prop_oneof![
            Just(State::Unborn),
            Just(State::Unrecorded),
            any::<bool>().prop_map(State::Merged),
            Just(State::TimedOut),
        ]
    }

    proptest! {
        // No failure file: the container mounts the checkout read-only.
        #![proptest_config(Config {
            cases: PROPERTY_CASES,
            failure_persistence: None,
            ..Config::default()
        })]

        /// D-07, D-28: whatever the worktrees and their branches, each entry
        /// has the judgement of its own branch, and the check runs once for
        /// each listed branch with a tip and a record, timed out or not, and
        /// for no other.
        #[test]
        fn each_branch_is_judged_once_and_alone(
            states in prop::array::uniform3(state()),
            listed in prop::collection::vec(prop::option::of(0..BRANCHES.len()), 0..8),
        ) {
            let tips = ["1", "2", "3"].map(|digit| ObjectId::for_test(&digit.repeat(40)));
            let mut refs = BTreeMap::new();
            for ((branch, state), tip) in BRANCHES.into_iter().zip(states).zip(&tips) {
                if !matches!(state, State::Unborn) {
                    refs.insert(sync::branch_ref(branch), tip.clone());
                }
                if !matches!(state, State::Unrecorded) {
                    refs.insert(worktree::record_ref(branch), tip.clone());
                }
            }
            let entries: Vec<WorktreeEntry> = listed
                .iter()
                .map(|index| match index {
                    Some(index) => entry(BRANCHES[*index]),
                    None => WorktreeEntry { branch: None, ..entry(b"") },
                })
                .collect();
            let mut checked = [0; BRANCHES.len()];
            let judged = judgements(&entries, &refs, |tip, _| {
                let index = tips.iter().position(|known| known == tip).expect("a known tip");
                checked[index] += 1;
                match states[index] {
                    State::Merged(merged) => Ok(Judgement::Judged { merged, landed: None }),
                    _ => Err(git::Error::GitTimedOut {
                        argv: Vec::new(),
                        after: Duration::from_secs(1),
                    }),
                }
            });
            let judged = judged.expect("a timeout never fails the run");
            let expected: Vec<Judgement> = listed
                .iter()
                .map(|index| match index.map(|index| states[index]) {
                    None => Judgement::NotJudged(NotJudged::NoBranch),
                    Some(State::Unborn) => Judgement::NotJudged(NotJudged::Unborn),
                    Some(State::Unrecorded) => Judgement::NotJudged(NotJudged::Unrecorded),
                    Some(State::TimedOut) => Judgement::NotJudged(NotJudged::TimedOut),
                    Some(State::Merged(merged)) => Judgement::Judged { merged, landed: None },
                })
                .collect();
            prop_assert_eq!(judged, expected);
            for (index, count) in checked.into_iter().enumerate() {
                let runs = matches!(states[index], State::Merged(_) | State::TimedOut);
                let once = runs && listed.contains(&Some(index));
                prop_assert_eq!(count, u32::from(once), "checks of branch {}", index);
            }
        }

        /// D-31: git is asked for exactly the named branches its listing neither
        /// holds nor rules out by holding one of their parent names, less those
        /// whose name no ref can have.
        #[test]
        fn each_omitted_name_is_asked_for(
            listed in prop::collection::btree_set("[ab]{1,2}(/[ab]{1,2}){0,2}", 0..4),
            named in prop::collection::btree_set("[ab]{1,2}(/[ab]{1,2}|\\.\\.[ab]){0,2}", 0..6),
        ) {
            let id = ObjectId::for_test(&"1".repeat(40));
            let full = |name: &String| sync::branch_ref(name.as_bytes());
            let refs = listed.iter().map(|name| (full(name), id.clone())).collect();
            let asked = omitted(&refs, named.iter().map(full).collect());
            for name in &named {
                let ruled_out = name.contains("..")
                    || listed.iter().any(|held| format!("{name}/").starts_with(&format!("{held}/")));
                prop_assert_eq!(asked.contains(&full(name)), !ruled_out, "{}", name);
            }
            prop_assert!(asked.len() <= named.len());
        }

        /// D-08, D-27: a branch has exactly the cuts whose recorded source is
        /// its name byte for byte, in byte order of the PR branch, and is cut
        /// from the source of the record under its own name, or from none.
        #[test]
        fn cuts_match_exactly_their_source(
            records in prop::collection::btree_map(name(), name(), 0..=NAMES.len()),
            branch in name(),
        ) {
            let cuts = cuts(&records);
            let mut expected = Vec::new();
            for (pr_branch, source) in &records {
                if *source == branch {
                    expected.push(pr_branch.clone());
                }
            }
            let of: Vec<Vec<u8>> = cuts_of(&cuts, &branch)
                .into_iter()
                .map(|cut| cut.pr_branch.clone())
                .collect();
            prop_assert_eq!(of, expected);
            let source = records.get(&branch).map(Vec::as_slice);
            prop_assert_eq!(cut_from(&cuts, &branch), source);
        }
    }
}
