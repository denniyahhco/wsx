//! Replay a source branch onto the integration tip and publish a clean PR ref.
//!
//! Read and write order:
//! 1. Resolve and require the repository model with replacement objects off.
//! 2. Read the current worktree and its source branch.
//! 3. Use the PR name validated by the CLI or append `-pr` to the source name.
//!    Reject a name equal to the source, workspace or integration branch.
//! 4. Gate A (PRCUT-09): read the tree diff from the local integration tip
//!    to the workspace tip and refuse when the workspace adds a path that is
//!    not personal, `only` or covered by a `shared` entry, before any write
//!    or network operation.
//! 5. Sweep leftover cut worktrees before any other write.
//! 6. Refuse a detached source, a PR branch a worktree holds (D-04) or a
//!    nested PR name. An existing PR branch is replaced only when it is the
//!    exact recorded result of an earlier cut of this source (D-01); any
//!    other existing branch refuses (D-02), unless `--force` overrides one
//!    of the five forcible reasons. A holder and an unknown record version
//!    refuse even with `--force`. Upstream configuration refuses only a
//!    create (D-17). Then check the source's pending operation and tracked
//!    changes.
//! 7. Fetch the base or use the model's local integration tip.
//! 8. Walk commits outside the base history, parents first. Exclude the
//!    workspace history for unscoped cuts, or match the requested scope.
//! 9. Classify merges, personal-only and empty commits before making a
//!    temporary worktree. Refuse a move out of a personal path or an empty cut.
//!    Then fidelity check 1 (PRCUT-05, D-05): refuse a scoped cut that
//!    leaves out a commit since the fork from the workspace branch whose
//!    non-personal change a trial replay on the fetched base does not prove
//!    landed.
//! 10. Reserve a name with a held owner lock, then create its detached
//!     worktree below the common git directory.
//! 11. Pick the selected changes, strip personal paths and commit the rest,
//!     skipping picks whose resulting index matches HEAD.
//! 12. Audit git's base..tip range for personal paths and refuse if any
//!     commit changes one, before writing the record blob.
//! 13. Gate B (D-13): refuse when the PR tip adds over the fetched base a
//!     non-personal path no trusted `shared` entry authorizes, before the
//!     record blob and with no override.
//! 14. Fidelity check 2 (PRCUT-05, D-07, D-15): refuse when the PR tip
//!     changes over the fetched base a non-personal path that no picked
//!     source commit changed and that is not the base's `-M` rename of a
//!     path one changed, with no override.
//! 15. Remove stale records blocking the PR name, then publish the PR branch
//!     and its blob record together in a separate ref transaction: two
//!     creates, on a replace two updates from the recorded values, or on a
//!     forced cut an update of the branch, an update or create of the
//!     record and a create of the backup ref at the old tip (D-03). Once
//!     prepared, refuse a holder or (on a create) upstream configuration
//!     that appeared meanwhile. If the commit's reply is lost, read the
//!     refs: all at the new values is success; otherwise refuse by name.
//! 16. Remove the temporary worktree and return the report.

mod backup;
pub(crate) mod record;
pub(crate) mod report;
pub mod scope;
mod shared;

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::git::{
    AutomaticMerge, Error, Git, ObjectId, PathMove, PendingOperation, RefUpdate, Repo, trial_lands,
};
use crate::sync::{branch_ref, read_ref, worktree_dir_exists};
use crate::{check, model};

const RECORD_REASON: &[u8] = b"wsx cut: create the PR branch and its record";
const REPLACE_REASON: &[u8] = b"wsx cut: replace the PR branch and its record";
const FORCE_REASON: &[u8] = b"wsx cut: force the PR branch, its record and a backup";
const STALE_RECORD_REASON: &[u8] = b"wsx cut: remove a stale record";

/// The inputs to a cut after its usage validation.
pub(crate) struct Request {
    /// The short PR branch name supplied on the command line.
    pub(crate) pr_branch: Option<Vec<u8>>,
    /// Whether to proceed from a dirty source using only its commits.
    pub(crate) allow_dirty: bool,
    /// A literal scope for filtering commit subjects.
    pub(crate) scope: Option<Vec<u8>>,
    /// Whether `--force` replaces an existing PR branch that would refuse
    /// for one of the five forcible reasons (D-02), keeping its old tip
    /// under a backup ref (D-03).
    pub(crate) force: bool,
    /// The `--allow-incomplete` reason: a scoped cut leaves out the gaps
    /// fidelity check 1 finds instead of refusing, recording this reason
    /// beside each (D-06). Validated as not blank before the cut runs.
    pub(crate) allow_incomplete: Option<Vec<u8>>,
    /// The clock reading a forced cut stamps its backup ref with.
    pub(crate) now: SystemTime,
}

/// Why a valid branch operand cannot name the PR branch in this repository.
pub(crate) struct UsageProblem(pub(crate) String);

/// One source commit and the corresponding Git-created commit.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Replayed {
    pub(crate) source: ObjectId,
    pub(crate) commit: ObjectId,
}

/// The repository state observed by a cut and its result.
pub(crate) struct Report {
    /// The short source branch, if attached.
    pub(crate) source_branch: Option<Vec<u8>>,
    /// The source's original tip.
    pub(crate) source_tip: Option<ObjectId>,
    /// The model's workspace branch.
    pub(crate) workspace_branch: Vec<u8>,
    /// The requested or derived PR branch, absent when there is no name.
    pub(crate) pr_branch: Option<Vec<u8>>,
    /// The published PR branch tip.
    pub(crate) pr_tip: Option<ObjectId>,
    /// The integration ref the base came from.
    pub(crate) base_ref: Vec<u8>,
    /// The commit where replay starts.
    pub(crate) base: Option<ObjectId>,
    /// Whether this cut fetched the base.
    pub(crate) fetched: bool,
    /// A literal commit scope, when requested.
    pub(crate) scope: Option<Vec<u8>>,
    /// The ref name for the cut record when a PR branch name is known.
    pub(crate) record_ref: Option<Vec<u8>>,
    /// The published record blob ID.
    pub(crate) record: Option<ObjectId>,
    /// The source and replayed commits in order.
    pub(crate) replayed: Vec<Replayed>,
    /// Source commits dropped as personal-only.
    pub(crate) dropped: Vec<ObjectId>,
    /// Source commits whose changes were already applied.
    pub(crate) already_applied: Vec<ObjectId>,
    /// Human diagnostics for dropped and already-applied commits.
    skipped_diagnostics: Vec<String>,
    /// Merge commits skipped by selection.
    pub(crate) skipped_merges: Vec<ObjectId>,
    /// Modified paths and the source commits that changed them.
    pub(crate) modified_changes: Vec<(ObjectId, Vec<u8>)>,
    /// Tracked paths changed in the source worktree.
    pub(crate) dirty_paths: Vec<Vec<u8>>,
    /// A pending source operation.
    pub(crate) dirty_operation: Option<PendingOperation>,
    /// Stale cut records removed before publication.
    pub(crate) stale_records_removed: Vec<Vec<u8>>,
    /// Temporary worktrees cleaned up at startup.
    pub(crate) leftovers_removed: u32,
    /// The PR branch tip a re-cut or forced cut replaced.
    pub(crate) replaced_tip: Option<ObjectId>,
    /// The backup ref a forced cut wrote.
    pub(crate) backup_ref: Option<Vec<u8>>,
    /// Commits a forced cut discards: reachable from the replaced tip only.
    pub(crate) discarded: Vec<ObjectId>,
    /// Source commits a scoped cut left out under `--allow-incomplete`.
    pub(crate) left_out: Vec<ObjectId>,
    /// Left-out source commits whose change is proven on the fetched base.
    pub(crate) landed: Vec<ObjectId>,
    /// The `--allow-incomplete` reason when `left_out` is not empty.
    pub(crate) incomplete_reason: Option<Vec<u8>>,
    /// The verdict.
    pub(crate) outcome: Outcome,
}

impl Report {
    fn new(model: &model::Model, pr_branch: Option<Vec<u8>>, scope: Option<Vec<u8>>) -> Self {
        Self::blank(
            model.workspace_branch.clone(),
            model.integration.full_ref.clone(),
            pr_branch,
            scope,
        )
    }

    /// A report before any read, from the model's two names.
    fn blank(
        workspace_branch: Vec<u8>,
        base_ref: Vec<u8>,
        pr_branch: Option<Vec<u8>>,
        scope: Option<Vec<u8>>,
    ) -> Self {
        Self {
            source_branch: None,
            source_tip: None,
            workspace_branch,
            record_ref: pr_branch.as_deref().map(record::record_ref),
            pr_branch,
            pr_tip: None,
            base_ref,
            base: None,
            fetched: false,
            scope,
            record: None,
            replayed: Vec::new(),
            dropped: Vec::new(),
            already_applied: Vec::new(),
            skipped_diagnostics: Vec::new(),
            skipped_merges: Vec::new(),
            modified_changes: Vec::new(),
            dirty_paths: Vec::new(),
            dirty_operation: None,
            stale_records_removed: Vec::new(),
            leftovers_removed: 0,
            replaced_tip: None,
            backup_ref: None,
            discarded: Vec::new(),
            left_out: Vec::new(),
            landed: Vec::new(),
            incomplete_reason: None,
            outcome: Outcome::Refused(Refusal::DetachedSource),
        }
    }

    /// Whether the command found a known refusal.
    pub(crate) fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }

    fn source_is_dirty(&self) -> bool {
        self.dirty_operation.is_some() || !self.dirty_paths.is_empty()
    }

    fn refuse(mut self, reason: Refusal) -> Self {
        self.outcome = Outcome::Refused(reason);
        self
    }

    fn nothing_to_replay(self, dropped: usize, applied: usize) -> Self {
        self.refuse(Refusal::NothingToReplay { dropped, applied })
    }
}

/// Whether a cut published its branch and record.
pub(crate) enum Outcome {
    Cut,
    Refused(Refusal),
}

/// Reasons for refusing a cut before writing either of its refs.
pub(crate) enum Refusal {
    DetachedSource,
    DirtySource,
    NothingToReplay {
        dropped: usize,
        applied: usize,
    },
    AlreadyInWorkspace,
    /// The PR branch exists and is not the exact recorded result of an
    /// earlier cut of this source (D-02), or appeared or moved while the cut
    /// ran; `tip` is the branch tip read, when one was.
    PrBranchExists {
        existing: Existing,
        tip: Option<ObjectId>,
    },
    PrBranchBlocked {
        blocker: Vec<u8>,
    },
    /// The PR branch's cut record has a version line this wsx does not
    /// read (D-02, 09 D-01).
    UnknownRecordVersion {
        version: Vec<u8>,
    },
    PrBranchHasUpstreamConfig,
    /// A worktree holds the PR branch (D-04): checked out there, being
    /// rebased or bisected there, or listed by a prunable entry.
    PrBranchCheckedOut {
        worktree: PathBuf,
    },
    UnsupportedMerge {
        in_workspace_history: bool,
        commit: ObjectId,
        subject: Vec<u8>,
        parents: usize,
    },
    MergeResolutionChanges {
        in_workspace_history: bool,
        commit: ObjectId,
        subject: Vec<u8>,
        paths: Vec<Vec<u8>>,
    },
    PersonalRename {
        commit: ObjectId,
        renames: Vec<PathMove>,
    },
    UnresolvedConflict {
        commit: ObjectId,
        subject: Vec<u8>,
        paths: Vec<Vec<u8>>,
        stderr: Vec<u8>,
    },
    /// The replayed range changes personal paths: each commit and path, in
    /// rev-list order of git's `base..tip`, then diff-tree order (D-08).
    PersonalPathLeak {
        leaks: Vec<(ObjectId, Vec<u8>)>,
    },
    /// Gate A (D-12): the paths the workspace tip adds over the local
    /// integration tip that no built-in, `only` or `shared` entry
    /// classifies, in diff order; `behind` when the workspace tip does not
    /// contain the integration tip, so a path may be one upstream deleted
    /// and syncing removes it (research Pitfall 3).
    UnclassifiedPath {
        paths: Vec<Vec<u8>>,
        behind: bool,
    },
    /// Gate B (D-13): the non-personal paths the PR tip adds over the
    /// fetched base that no trusted `shared` entry authorizes, in diff
    /// order.
    UnauthorizedPath {
        paths: Vec<Vec<u8>>,
    },
    /// Fidelity check 1 (PRCUT-05, D-05): the commits a scoped cut leaves
    /// out whose non-personal change is not proven on the fetched base, each
    /// with its subject, in `replay_range` order.
    IncompleteCut {
        commits: Vec<(ObjectId, Vec<u8>)>,
    },
    /// Fidelity check 2 (PRCUT-05, D-07, D-15): the non-personal paths the
    /// PR tip changes over the fetched base that no replayed commit touched
    /// and that are not the base's rename of a path one touched, in diff
    /// order. No flag overrides it.
    UnexplainedPath {
        paths: Vec<Vec<u8>>,
    },
}

/// What holds an existing PR branch name the cut does not replace (D-02),
/// or how the name changed while the cut ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Existing {
    /// The branch exists and no cut record names it.
    NoRecord,
    /// The `recorded` PR tip is an ancestor of the branch tip.
    CommitsOnTop { recorded: ObjectId },
    /// The branch tip neither is nor descends from the `recorded` PR tip,
    /// the recorded tip's objects are gone (research Pitfall 2), or the
    /// name became a symbolic ref.
    Rewritten { recorded: ObjectId },
    /// The record names another source branch.
    OtherSource { source: Vec<u8> },
    /// The record does not parse: the line `record::parse` names, or `None`
    /// when the record ref is symbolic or names no blob.
    MalformedRecord { line: Option<usize> },
    /// The branch appeared while a creating cut ran.
    AppearedDuringCut,
    /// The branch or its record moved while a replacing cut ran.
    ChangedDuringCut,
}

impl Existing {
    /// The JSON name.
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Self::NoRecord => "no_record",
            Self::CommitsOnTop { .. } => "commits_on_top",
            Self::Rewritten { .. } => "rewritten",
            Self::OtherSource { .. } => "other_source",
            Self::MalformedRecord { .. } => "malformed_record",
            Self::AppearedDuringCut => "appeared_during_cut",
            Self::ChangedDuringCut => "changed_during_cut",
        }
    }
}

/// How the publish transaction writes the PR branch and its record.
enum Publish {
    /// Both are absent: create them.
    Create,
    /// The branch is the exact recorded result of an earlier cut of this
    /// source (D-01): move both from the values read.
    Replace {
        old_tip: ObjectId,
        old_record: ObjectId,
    },
    /// `--force` overrides a forcible refusal (D-02): move the branch from
    /// the tip read, move the record from the id read or create it, and
    /// create a backup ref at the old tip, all in one transaction (D-03).
    Force {
        old_tip: ObjectId,
        old_record: Option<ObjectId>,
    },
}

impl Existing {
    /// Whether `--force` overrides this refusal (D-02).
    fn forcible(&self) -> bool {
        matches!(
            self,
            Self::NoRecord
                | Self::CommitsOnTop { .. }
                | Self::Rewritten { .. }
                | Self::OtherSource { .. }
                | Self::MalformedRecord { .. }
        )
    }
}

impl Refusal {
    /// The refusal's JSON name.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::DetachedSource => "detached_source",
            Self::DirtySource => "dirty_source",
            Self::NothingToReplay { .. } | Self::AlreadyInWorkspace => "nothing_to_replay",
            Self::PrBranchExists { .. } => "pr_branch_exists",
            Self::UnknownRecordVersion { .. } => "unknown_record_version",
            Self::PrBranchBlocked { .. } | Self::PrBranchHasUpstreamConfig => "pr_branch_blocked",
            Self::PrBranchCheckedOut { .. } => "pr_branch_checked_out",
            Self::UnsupportedMerge { .. } => "unsupported_merge",
            Self::MergeResolutionChanges { .. } => "merge_resolution_changes",
            Self::PersonalRename { .. } => "personal_rename",
            Self::UnresolvedConflict { .. } => "unresolved_conflict",
            Self::PersonalPathLeak { .. } => "personal_path_leak",
            Self::UnclassifiedPath { .. } => "unclassified_path",
            Self::UnauthorizedPath { .. } => "unauthorized_path",
            Self::IncompleteCut { .. } => "incomplete_cut",
            Self::UnexplainedPath { .. } => "unexplained_path",
        }
    }
}

/// Run a cut without changing the current worktree.
pub(crate) fn run(
    repo: &Repo,
    git: &Git,
    request: Request,
) -> Result<Result<Report, UsageProblem>, model::Error> {
    let git = &git.with_replace_objects_off();
    let model = model::resolve(repo, git)?.require()?;
    let worktree = repo.worktree();
    let source_ref = match worktree {
        Some(worktree) => repo.head_branch(git, worktree)?,
        None => None,
    };
    let source = source_ref
        .as_deref()
        .map(|name| {
            name.strip_prefix(b"refs/heads/")
                .ok_or_else(|| bad_source(name))
        })
        .transpose()?;
    let source_tip = source_ref
        .as_deref()
        .map(|name| read_ref(repo, git, name)?.ok_or_else(|| bad_source(name)))
        .transpose()?;
    let pr_branch = request
        .pr_branch
        .or_else(|| source.map(|source| [source, b"-pr"].concat()));
    if let Some(problem) = pr_branch
        .as_deref()
        .and_then(|branch| protected_name_problem(&model, source, branch))
    {
        return Ok(Err(problem));
    }
    let mut report = Report::new(&model, pr_branch, request.scope);
    // Gate A (D-12): the first gate after model resolution, before the
    // leftover sweep and the fetch, judged by `wsx check`'s rule (D-14).
    let changes = repo.tree_diff(&model.integration.tip, &model.workspace_tip)?;
    let paths = check::unclassified_additions(&model, &changes);
    if !paths.is_empty() {
        // Guidance only: a failed ancestry read counts as behind, so the
        // refusal still names wsx sync.
        let behind = !repo
            .is_ancestor(git, &model.integration.tip, &model.workspace_tip)
            .unwrap_or(false);
        let reason = Refusal::UnclassifiedPath { paths, behind };
        return Ok(Ok(report.refuse(reason)));
    }
    report.leftovers_removed = sweep_leftovers(repo, git, worktree.unwrap_or(repo.git_dir()));
    let (Some(worktree), Some(source), Some(source_tip)) = (worktree, source, source_tip) else {
        return Ok(Ok(report));
    };
    report.source_branch = Some(source.to_vec());
    report.source_tip = Some(source_tip.clone());

    let pr_branch = report
        .pr_branch
        .as_deref()
        .expect("an attached source has a PR name");
    let pr_ref = branch_ref(pr_branch);
    let record_ref = report
        .record_ref
        .clone()
        .expect("a named PR has a record ref");
    let publish = match preflight(repo, git, &pr_ref, &record_ref, source, request.force)? {
        Ok(publish) => publish,
        Err(reason) => return Ok(Ok(report.refuse(reason))),
    };
    // D-17: `git push -u` configures the branch, so only a create refuses.
    if matches!(publish, Publish::Create) && git.branch_has_merge_config(worktree, pr_branch)? {
        return Ok(Ok(report.refuse(Refusal::PrBranchHasUpstreamConfig)));
    }
    report.dirty_operation = repo.pending_operation(git, worktree)?;
    report.dirty_paths = repo.tracked_changes(git, worktree)?;
    if !request.allow_dirty && report.source_is_dirty() {
        return Ok(Ok(report.refuse(Refusal::DirtySource)));
    }

    let base = if let Some(remote) = &model.base_remote {
        let tip = repo.fetch_branch(
            git,
            remote,
            &model.integration.branch,
            &model.integration.full_ref,
        )?;
        report.fetched = true;
        tip
    } else {
        model.integration.tip.clone()
    };
    report.base = Some(base.clone());
    let unscoped_bounds = [&model.workspace_tip, &base];
    let scoped_bounds = [&base];
    let scoped = report.scope.is_some();
    let excluded: &[&ObjectId] = if scoped {
        &scoped_bounds
    } else {
        &unscoped_bounds
    };
    let in_workspace_history = |merge: &ObjectId| -> Result<bool, model::Error> {
        Ok(scoped && repo.is_ancestor(git, merge, &model.workspace_tip)?)
    };
    let range = repo.replay_range(git, &source_tip, excluded)?;
    let mut selected = Vec::with_capacity(range.len());
    let mut skipped_merges = Vec::new();
    for commit in range {
        if commit.parents.len() > 1 {
            let paths = match commit.parents.as_slice() {
                [first, second]
                    if repo.is_ancestor(git, second, &base)?
                        || repo.is_ancestor(git, second, &model.workspace_tip)? =>
                {
                    own_merge_paths(repo, git, &model, &commit.id, first, second)?
                }
                _ => {
                    return Ok(Ok(report.refuse(Refusal::UnsupportedMerge {
                        in_workspace_history: in_workspace_history(&commit.id)?,
                        commit: commit.id,
                        subject: commit.subject,
                        parents: commit.parents.len(),
                    })));
                }
            };
            if !paths.is_empty() {
                return Ok(Ok(report.refuse(Refusal::MergeResolutionChanges {
                    in_workspace_history: in_workspace_history(&commit.id)?,
                    commit: commit.id,
                    subject: commit.subject,
                    paths,
                })));
            }
            skipped_merges.push(commit.id);
            continue;
        }
        if let Some(scope) = report.scope.as_deref()
            && !scope::matches(&commit.subject, scope)
        {
            continue;
        }
        let changed = repo.changed_paths(git, std::slice::from_ref(&commit.id))?;
        let personal: Vec<_> = changed
            .iter()
            .filter(|path| model.is_personal(path))
            .map(Vec::as_slice)
            .collect();
        let drop = personal.len() == changed.len();
        if !drop {
            let renames: Vec<_> = repo
                .renames_and_copies(git, &commit.id)?
                .into_iter()
                .filter(|entry| model.is_personal(&entry.from) && !model.is_personal(&entry.to))
                .collect();
            if !renames.is_empty() {
                return Ok(Ok(report.refuse(Refusal::PersonalRename {
                    commit: commit.id,
                    renames,
                })));
            }
        }
        let missing_personal = !drop
            && repo
                .lookup_paths(git, &base, &personal)?
                .iter()
                .any(Option::is_none);
        let parent = commit.parents.into_iter().next();
        selected.push((commit.id, parent, drop, changed, missing_personal));
    }
    if !scoped
        && selected.is_empty()
        && repo
            .replay_range(git, &source_tip, &scoped_bounds)?
            .iter()
            .any(|commit| commit.parents.len() <= 1)
    {
        return Ok(Ok(report.refuse(Refusal::AlreadyInWorkspace)));
    }
    let dropped = selected.iter().filter(|(_, _, drop, ..)| *drop).count();
    if dropped == selected.len() {
        return Ok(Ok(report.nothing_to_replay(dropped, 0)));
    }
    // Fidelity check 1 (PRCUT-05, D-05), before the replay worktree. An
    // unscoped cut selects the whole range since the fork, so it holds by
    // construction there. `--allow-incomplete` leaves the gaps out with its
    // reason (D-06); it gets past nothing else.
    let (landed, gaps) = if scoped {
        let selected_ids: BTreeSet<&ObjectId> = selected.iter().map(|(id, ..)| id).collect();
        let LeftOut { landed, gaps } =
            left_out(repo, git, &model, &source_tip, &base, &selected_ids)?;
        if !gaps.is_empty() && request.allow_incomplete.is_none() {
            return Ok(Ok(report.refuse(Refusal::IncompleteCut { commits: gaps })));
        }
        (landed, gaps)
    } else {
        (Vec::new(), Vec::new())
    };
    // Nothing is recorded or printed for a reason no gap needed.
    let incomplete_reason = request.allow_incomplete.filter(|_| !gaps.is_empty());

    let cwd = repo.main_worktree(git)?;
    let temp = TempWorktree::create(repo, git, &cwd, &base)?;
    let mut entries = Vec::with_capacity(selected.len());
    let mut modified_changes = Vec::new();
    let mut tip = None;
    let mut applied = 0;
    // Each pick's source parent and the paths its source changed, for
    // fidelity check 2.
    let mut touched = Vec::new();
    for (source, parent, drop, changed, missing_personal) in selected {
        if drop {
            entries.push(record::Entry::Drop(source));
            continue;
        }
        let mut pick = repo.cherry_pick(git, &temp.path, &source, false)?;
        let mut staged = repo.staged_paths(git, &temp.path)?;
        if needs_pick_without_renames(missing_personal, &changed, &staged, |path| {
            model.is_personal(path)
        }) {
            repo.reset_and_clean(git, &temp.path)?;
            pick = repo.cherry_pick(git, &temp.path, &source, true)?;
            staged = repo.staged_paths(git, &temp.path)?;
        }
        let personal: Vec<_> = staged
            .into_iter()
            .filter(|path| model.is_personal(path))
            .collect();
        repo.unstage_paths(git, &temp.path, &personal)?;
        let paths = repo.unmerged_paths(git, &temp.path)?;
        if !paths.is_empty() {
            let stderr = match pick.into_result() {
                Err(Error::GitFailed { stderr, .. }) => stderr,
                _ => Vec::new(),
            };
            let subject = commit_subject(repo, git, &source)?;
            return Ok(Ok(report.refuse(Refusal::UnresolvedConflict {
                commit: source,
                subject,
                paths,
                stderr,
            })));
        }
        let entry = if repo.index_matches_head(git, &temp.path)? {
            applied += 1;
            record::Entry::Applied(source)
        } else {
            modified_changes.extend(
                repo.staged_paths(git, &temp.path)?
                    .into_iter()
                    .filter(|path| model.is_modified(path))
                    .map(|path| (source.clone(), path)),
            );
            let commit = repo.commit_like(git, &temp.path, &source)?;
            #[cfg(test)]
            tests::inject(tests::Stage::AfterReplay);
            tip = Some(commit.clone());
            touched.push((parent, changed));
            record::Entry::Pick(Replayed { source, commit })
        };
        repo.reset_and_clean(git, &temp.path)?;
        entries.push(entry);
    }

    let Some(tip) = tip else {
        temp.finish()?;
        return Ok(Ok(report.nothing_to_replay(dropped, applied)));
    };
    // Tests read and publish a synthetic candidate in place of the replay tip.
    #[cfg(test)]
    let tip = tests::candidate(tip);
    let leaks = audit(repo, git, &model, &tip, &base)?;
    if !leaks.is_empty() {
        return Ok(Ok(report.refuse(Refusal::PersonalPathLeak { leaks })));
    }
    // Gate B (D-13): after the audit and before the record, no override.
    let selected_ids: Vec<ObjectId> = entries.iter().map(record::Entry::source).cloned().collect();
    let pick_ids: Vec<ObjectId> = entries
        .iter()
        .filter_map(|entry| match entry {
            record::Entry::Pick(pick) => Some(pick.source.clone()),
            record::Entry::Drop(_)
            | record::Entry::Applied(_)
            | record::Entry::Landed(_)
            | record::Entry::LeftOut(_) => None,
        })
        .collect();
    let paths = shared::unauthorized_paths(
        repo,
        git,
        &model,
        &source_tip,
        &base,
        &tip,
        &selected_ids,
        &pick_ids,
    )?;
    if !paths.is_empty() {
        return Ok(Ok(report.refuse(Refusal::UnauthorizedPath { paths })));
    }
    // Fidelity check 2 (PRCUT-05, D-07, D-15): after Gate B and before the
    // record; neither `--allow-incomplete` nor `--force` gets past it.
    let paths = unexplained(repo, git, &model, &base, &tip, &touched)?;
    if !paths.is_empty() {
        return Ok(Ok(report.refuse(Refusal::UnexplainedPath { paths })));
    }
    // D-06: each commit left out under `--allow-incomplete` is recorded
    // after the selected ones, in check-1 order; D-05: then each
    // proven-landed commit, in candidate order.
    entries.extend(
        gaps.iter()
            .map(|(id, _)| record::Entry::LeftOut(id.clone())),
    );
    entries.extend(landed.into_iter().map(record::Entry::Landed));
    report.skipped_diagnostics = report::skipped_commits(repo, git, &entries)?;
    if let Some(reason) = &incomplete_reason {
        report
            .skipped_diagnostics
            .extend(report::left_out_commits(&gaps, reason));
    }
    // D-03: what a forced cut discards, read after every gate and printed
    // before the publish transaction.
    let (discarded, discard_block) = match &publish {
        Publish::Force { old_tip, .. } => {
            let discarded = repo.range_commits(git, old_tip, std::slice::from_ref(&tip))?;
            let block = report::discard_block(repo, git, pr_branch, &discarded)?;
            (discarded, block)
        }
        Publish::Create | Publish::Replace { .. } => (Vec::new(), Vec::new()),
    };
    let record = repo.write_replay_blob(
        git,
        &cwd,
        &record::encode(
            source,
            &source_tip,
            &tip,
            &base,
            report.scope.as_deref(),
            incomplete_reason.as_deref(),
            &entries,
        ),
    )?;
    let mut backup_ref = None;
    let (reason, updates) = match &publish {
        Publish::Create => (
            RECORD_REASON,
            vec![
                RefUpdate::Create {
                    name: pr_ref.clone(),
                    new: tip.clone(),
                },
                RefUpdate::Create {
                    name: record_ref.clone(),
                    new: record.clone(),
                },
            ],
        ),
        Publish::Replace {
            old_tip,
            old_record,
        } => (
            REPLACE_REASON,
            vec![
                RefUpdate::Update {
                    name: pr_ref.clone(),
                    new: tip.clone(),
                    old: old_tip.clone(),
                },
                RefUpdate::Update {
                    name: record_ref.clone(),
                    new: record.clone(),
                    old: old_record.clone(),
                },
            ],
        ),
        Publish::Force {
            old_tip,
            old_record,
        } => {
            let taken: Vec<Vec<u8>> = repo
                .list_refs(git, &[backup::BACKUP_PREFIX.to_vec()])?
                .into_iter()
                .map(|reference| reference.name)
                .collect();
            let name = backup::backup_name(pr_branch, &backup::stamp(request.now), &taken);
            backup_ref = Some(name.clone());
            (
                FORCE_REASON,
                vec![
                    RefUpdate::Update {
                        name: pr_ref.clone(),
                        new: tip.clone(),
                        old: old_tip.clone(),
                    },
                    match old_record {
                        Some(old) => RefUpdate::Update {
                            name: record_ref.clone(),
                            new: record.clone(),
                            old: old.clone(),
                        },
                        None => RefUpdate::Create {
                            name: record_ref.clone(),
                            new: record.clone(),
                        },
                    },
                    RefUpdate::Create {
                        name,
                        new: old_tip.clone(),
                    },
                ],
            )
        }
    };
    report.stale_records_removed = remove_stale_records(repo, git, &cwd, &record_ref)?;
    #[cfg(test)]
    tests::inject(tests::Stage::BeforePublish);
    report::print_diagnostics(&discard_block);
    match repo.prepare_ref_transaction(git, &cwd, Some(reason), &updates) {
        Ok(transaction) => {
            // D-04: the prepared locks do not stop a checkout elsewhere.
            if let Some(worktree) = pr_branch_holder(repo, git, &pr_ref)? {
                transaction.abort();
                return Ok(Ok(report.refuse(Refusal::PrBranchCheckedOut { worktree })));
            }
            // A prepared hook may have changed the effective branch config.
            if matches!(publish, Publish::Create)
                && git.branch_has_merge_config(worktree, pr_branch)?
            {
                return Ok(Ok(report.refuse(Refusal::PrBranchHasUpstreamConfig)));
            }
            if let Err(error) = transaction.commit() {
                // The child can apply every update before losing its reply.
                // Read both exact names before deciding what happened.
                let mut names = vec![pr_ref.clone(), record_ref.clone()];
                names.extend(backup_ref.iter().cloned());
                let Ok(refs) = repo.list_refs(git, &names) else {
                    return Err(error.into());
                };
                let at = |name: &[u8], id: &ObjectId| {
                    refs.iter().any(|reference| {
                        reference.name == name && reference.id == *id && reference.symref.is_none()
                    })
                };
                let absent = |name: &[u8]| refs.iter().all(|reference| reference.name != name);
                let backed_up = match (&publish, &backup_ref) {
                    (Publish::Force { old_tip, .. }, Some(name)) => at(name, old_tip),
                    _ => true,
                };
                if !(at(&pr_ref, &tip) && at(&record_ref, &record) && backed_up) {
                    let branch = refs.iter().find(|reference| reference.name == pr_ref);
                    let existing = match &publish {
                        // Nothing applied: the commit failed for its own reason.
                        Publish::Create if branch.is_none() => return Err(error.into()),
                        Publish::Replace {
                            old_tip,
                            old_record,
                        } if at(&pr_ref, old_tip) && at(&record_ref, old_record) => {
                            return Err(error.into());
                        }
                        Publish::Force {
                            old_tip,
                            old_record,
                        } if at(&pr_ref, old_tip)
                            && old_record
                                .as_ref()
                                .map_or(absent(&record_ref), |old| at(&record_ref, old))
                            && backup_ref.as_deref().is_some_and(absent) =>
                        {
                            return Err(error.into());
                        }
                        Publish::Create => Existing::AppearedDuringCut,
                        Publish::Replace { .. } | Publish::Force { .. } => {
                            Existing::ChangedDuringCut
                        }
                    };
                    return Ok(Ok(report.refuse(Refusal::PrBranchExists {
                        existing,
                        tip: branch.map(|reference| reference.id.clone()),
                    })));
                }
            }
        }
        Err(error) => {
            let refs = repo.list_refs(git, &[pr_ref.clone(), record_ref.clone()]);
            let read = |name: &[u8]| {
                refs.as_ref().ok().and_then(|refs| {
                    refs.iter()
                        .find(|reference| reference.name == name)
                        .map(|reference| (reference.id.clone(), reference.symref.is_none()))
                })
            };
            let branch = read(&pr_ref);
            let existing = match &publish {
                Publish::Create if branch.is_some() => Existing::AppearedDuringCut,
                Publish::Replace {
                    old_tip,
                    old_record,
                } if refs.is_ok()
                    && (branch != Some((old_tip.clone(), true))
                        || read(&record_ref) != Some((old_record.clone(), true))) =>
                {
                    Existing::ChangedDuringCut
                }
                Publish::Force {
                    old_tip,
                    old_record,
                } if refs.is_ok()
                    && (branch != Some((old_tip.clone(), true))
                        || read(&record_ref) != old_record.clone().map(|old| (old, true))) =>
                {
                    Existing::ChangedDuringCut
                }
                _ => return Err(error.into()),
            };
            return Ok(Ok(report.refuse(Refusal::PrBranchExists {
                existing,
                tip: branch.map(|(id, _)| id),
            })));
        }
    }

    let temp_path = temp.path.clone();
    if let Err(error) = temp.finish() {
        report::warn_worktree("remove the replay worktree", &temp_path, &error);
    }
    report.outcome = Outcome::Cut;
    match publish {
        Publish::Create => {}
        Publish::Replace { old_tip, .. } | Publish::Force { old_tip, .. } => {
            report.replaced_tip = Some(old_tip);
        }
    }
    report.backup_ref = backup_ref;
    report.discarded = discarded;
    report.pr_tip = Some(tip);
    report.record = Some(record);
    report.skipped_merges = skipped_merges;
    report.modified_changes = modified_changes;
    report.incomplete_reason = incomplete_reason;
    for entry in entries {
        match entry {
            record::Entry::Pick(pick) => report.replayed.push(pick),
            record::Entry::Drop(id) => report.dropped.push(id),
            record::Entry::Applied(id) => report.already_applied.push(id),
            record::Entry::Landed(id) => report.landed.push(id),
            record::Entry::LeftOut(id) => report.left_out.push(id),
        }
    }
    Ok(Ok(report))
}

/// The commits a scoped cut leaves out, by whether their change is proven on
/// the fetched base, each in `replay_range` order.
struct LeftOut {
    landed: Vec<ObjectId>,
    /// Each gap and its subject.
    gaps: Vec<(ObjectId, Vec<u8>)>,
}

/// Fidelity check 1 (PRCUT-05, D-05): the non-merge commits in the source's
/// range since its fork from the workspace branch that the scoped cut did not
/// select and that change a non-personal path, split into those proven on
/// `base` and the gaps (each with its subject), both in `replay_range` order.
///
/// A left-out commit is proven only by a trial replay of it onto `base`
/// against its one parent: the replay must conflict on no non-personal path
/// and leave the base's non-personal tree unchanged. Patch ids never prove
/// one, because a change landed and then reverted upstream keeps its patch
/// id. A commit with no parent is a gap.
fn left_out(
    repo: &Repo,
    git: &Git,
    model: &model::Model,
    source_tip: &ObjectId,
    base: &ObjectId,
    selected: &BTreeSet<&ObjectId>,
) -> Result<LeftOut, Error> {
    let mut landed = Vec::new();
    let mut gaps = Vec::new();
    for commit in repo.replay_range(git, source_tip, &[&model.workspace_tip, base])? {
        if commit.parents.len() > 1 || selected.contains(&commit.id) {
            continue;
        }
        let changed = repo.changed_paths(git, std::slice::from_ref(&commit.id))?;
        if changed.iter().all(|path| model.is_personal(path)) {
            continue;
        }
        let proven = match commit.parents.as_slice() {
            [parent] => {
                let trial = repo.trial_pick(git, base, &commit.id, parent)?;
                let differing = repo.differing_tree_paths(git, base, &trial.tree)?;
                trial_lands(&trial.conflicted_paths, &differing, |path| {
                    model.is_personal(path)
                })
            }
            _ => false,
        };
        if proven {
            landed.push(commit.id);
        } else {
            gaps.push((commit.id, commit.subject));
        }
    }
    Ok(LeftOut { landed, gaps })
}

/// Fidelity check 2 (PRCUT-05, D-07, D-15): the non-personal paths that
/// differ between `base` and `tip`, in diff order, that no pick's source
/// changed and that are not the base's rename of a path one changed. Each
/// pick is its source's first parent, absent for a root, and the paths the
/// source changed; the rename reads run only when a path is left over.
fn unexplained(
    repo: &Repo,
    git: &Git,
    model: &model::Model,
    base: &ObjectId,
    tip: &ObjectId,
    picks: &[(Option<ObjectId>, Vec<Vec<u8>>)],
) -> Result<Vec<Vec<u8>>, Error> {
    let mut explained: BTreeSet<Vec<u8>> = picks
        .iter()
        .flat_map(|(_, changed)| changed.iter().cloned())
        .collect();
    let mut paths: Vec<Vec<u8>> = repo
        .differing_tree_paths(git, base, tip)?
        .into_iter()
        .filter(|path| !model.is_personal(path) && !explained.contains(path))
        .collect();
    if paths.is_empty() {
        return Ok(paths);
    }
    for (parent, changed) in picks {
        if let Some(parent) = parent {
            explained.extend(repo.renamed_from_touched(git, parent, base, changed)?);
        }
    }
    paths.retain(|path| !explained.contains(path));
    Ok(paths)
}

/// The personal paths each commit of git's `base..tip` changes, read with the
/// pre-push guard's raw `-z` diff-tree (D-08). The range is git's, never the
/// list of picks: a hook in the temporary worktree can rewrite any commit.
fn audit(
    repo: &Repo,
    git: &Git,
    model: &model::Model,
    tip: &ObjectId,
    base: &ObjectId,
) -> Result<Vec<(ObjectId, Vec<u8>)>, Error> {
    let commits = repo.range_commits(git, tip, std::slice::from_ref(base))?;
    let mut leaks = Vec::new();
    for (commit, entries) in repo.commit_paths(git, &commits)? {
        leaks.extend(
            crate::guard::judged_paths(entries)
                .into_iter()
                .filter(|path| model.is_personal(path))
                .map(|path| (commit.clone(), path)),
        );
    }
    Ok(leaks)
}

/// Delete the stale records that occupy the requested name, at their read ids.
fn remove_stale_records(
    repo: &Repo,
    git: &Git,
    cwd: &Path,
    record_ref: &[u8],
) -> Result<Vec<Vec<u8>>, Error> {
    let mut removed = Vec::new();
    let mut updates = Vec::new();
    for record in repo.list_refs(git, &[model::CUT_RECORD_PREFIX.to_vec()])? {
        let Some(branch) = record.name.strip_prefix(model::CUT_RECORD_PREFIX) else {
            continue;
        };
        let blocks_name = record.name == record_ref
            || lies_inside(&record.name, record_ref)
            || lies_inside(record_ref, &record.name);
        if !blocks_name {
            continue;
        }
        let branch = branch_ref(branch);
        let refs = repo.list_refs(git, std::slice::from_ref(&branch))?;
        if refs.iter().any(|reference| reference.name == branch) {
            continue;
        }
        // Git's files backend cannot lock an absent ref above a live
        // descendant. Holding the descendant's lock keeps the ancestor absent.
        updates.push(
            match refs.into_iter().find(|r| lies_inside(&r.name, &branch)) {
                Some(descendant) => RefUpdate::Verify {
                    name: descendant.name,
                    old: descendant.id,
                },
                None => RefUpdate::VerifyAbsent { name: branch },
            },
        );
        removed.push(record.name.clone());
        updates.push(RefUpdate::Delete {
            name: record.name,
            old: record.id,
        });
    }
    if !updates.is_empty() {
        repo.prepare_ref_transaction(git, cwd, Some(STALE_RECORD_REASON), &updates)?
            .commit()?;
    }
    Ok(removed)
}

/// When a personal path is absent from the base, an unexpected shared path
/// could contain a redirected personal change. Discard that pick before strip.
/// `changed` is the sorted list from `Repo::changed_paths`.
fn needs_pick_without_renames(
    missing_personal: bool,
    changed: &[Vec<u8>],
    staged: &[Vec<u8>],
    is_personal: impl Fn(&[u8]) -> bool,
) -> bool {
    missing_personal
        && staged
            .iter()
            .any(|path| !is_personal(path) && changed.binary_search(path).is_err())
}

fn commit_subject(repo: &Repo, git: &Git, commit: &ObjectId) -> Result<Vec<u8>, Error> {
    let lines = repo.commit_lines(git, std::slice::from_ref(commit))?;
    Ok(lines[0]
        .splitn(2, |byte| *byte == b' ')
        .nth(1)
        .unwrap_or_default()
        .to_vec())
}

/// Keep non-personal changes from Git's automatic merge. A conflicted path
/// is excused only when the merge's entry matches a parent exactly.
fn own_merge_paths(
    repo: &Repo,
    git: &Git,
    model: &model::Model,
    merge: &ObjectId,
    first: &ObjectId,
    second: &ObjectId,
) -> Result<Vec<Vec<u8>>, Error> {
    let AutomaticMerge {
        tree,
        conflicted_paths,
    } = repo.merge_tree(git, first, second)?;
    let mut own = repo.differing_tree_paths(git, &tree, merge)?;
    own.retain(|path| !model.is_personal(path));
    let conflicts: BTreeSet<_> = conflicted_paths.into_iter().collect();
    if own.iter().any(|path| conflicts.contains(path)) {
        let changes_from = |parent| {
            repo.differing_tree_paths(git, parent, merge)
                .map(|paths| paths.into_iter().collect::<BTreeSet<_>>())
        };
        let from_first = changes_from(first)?;
        let from_second = changes_from(second)?;
        own.retain(|path| {
            !conflicts.contains(path) || (from_first.contains(path) && from_second.contains(path))
        });
    }
    Ok(own)
}

fn protected_name_problem(
    model: &model::Model,
    source: Option<&[u8]>,
    branch: &[u8],
) -> Option<UsageProblem> {
    let role = if Some(branch) == source {
        "source"
    } else if branch == model.workspace_branch {
        "workspace"
    } else if branch == model.integration.branch {
        "integration"
    } else {
        return None;
    };
    Some(UsageProblem(format!(
        "PR branch {} equals the {role} branch",
        report::quoted(branch)
    )))
}

/// The PR preflight, before the fetch: an absent name that no branch nests
/// with is a create, the exact recorded result of an earlier cut of
/// `source` a replace (D-01), and any other existing branch a refusal that
/// says why (D-02), classified in this order: no record, a record that
/// does not parse, another source, the exact match, then the recorded tip
/// gone, an ancestor of the branch tip, or neither. With `force`, each of
/// the five forcible refusals is a forced publish instead; a holder, a
/// nested name and an unknown record version still refuse.
fn preflight(
    repo: &Repo,
    git: &Git,
    pr_ref: &[u8],
    record_ref: &[u8],
    source: &[u8],
    force: bool,
) -> Result<Result<Publish, Refusal>, Error> {
    if let Some(worktree) = pr_branch_holder(repo, git, pr_ref)? {
        return Ok(Err(Refusal::PrBranchCheckedOut { worktree }));
    }
    let refs = repo.list_refs(git, &[pr_ref.to_vec(), record_ref.to_vec()])?;
    let exact = |name: &[u8]| refs.iter().find(|reference| reference.name == name);
    let Some(branch) = exact(pr_ref) else {
        for listed in repo.list_refs(git, &[b"refs/heads/".to_vec()])? {
            if lies_inside(&listed.name, pr_ref) || lies_inside(pr_ref, &listed.name) {
                let blocker = listed
                    .name
                    .strip_prefix(b"refs/heads/")
                    .unwrap_or(&listed.name);
                return Ok(Err(Refusal::PrBranchBlocked {
                    blocker: blocker.to_vec(),
                }));
            }
        }
        return Ok(Ok(Publish::Create));
    };
    let tip = branch.id.clone();
    let old_record = exact(record_ref).map(|recorded| recorded.id.clone());
    // D-02: --force overrides only the five forcible reasons; the holder
    // check above and the unknown version below never reach here.
    let refuse = |existing: Existing| {
        if force && existing.forcible() {
            return Ok(Ok(Publish::Force {
                old_tip: tip.clone(),
                old_record: old_record.clone(),
            }));
        }
        Ok(Err(Refusal::PrBranchExists {
            existing,
            tip: Some(tip.clone()),
        }))
    };
    let Some(recorded) = exact(record_ref) else {
        return refuse(Existing::NoRecord);
    };
    let not_a_record = Existing::MalformedRecord { line: None };
    if recorded.symref.is_some() {
        return refuse(not_a_record);
    }
    // read_blobs answers a missing object `None` and refuses an object that
    // is not a blob as bad output: either way the ref names no record.
    let bytes = match repo.read_blobs(git, std::slice::from_ref(&recorded.id)) {
        Ok(mut blobs) => match blobs.pop().flatten() {
            Some(bytes) => bytes,
            None => return refuse(not_a_record),
        },
        Err(Error::GitBadOutput { .. }) => return refuse(not_a_record),
        Err(error) => return Err(error),
    };
    let record = match record::parse(&bytes) {
        Ok(record) => record,
        Err(record::ParseError::UnknownVersion(version)) => {
            return Ok(Err(Refusal::UnknownRecordVersion { version }));
        }
        Err(record::ParseError::Malformed(line)) => {
            return refuse(Existing::MalformedRecord { line: Some(line) });
        }
    };
    if record.source != source {
        return refuse(Existing::OtherSource {
            source: record.source,
        });
    }
    let recorded_tip = record.pr_tip;
    if recorded_tip == tip && branch.symref.is_none() {
        return Ok(Ok(Publish::Replace {
            old_tip: tip,
            old_record: recorded.id.clone(),
        }));
    }
    // The record keeps no commit alive (09 D-01): a pruned recorded tip is a
    // rewrite, and is never handed to `merge-base`, which fails on it.
    let on_top = recorded_tip != tip
        && repo.objects_present(git, std::slice::from_ref(&recorded_tip))? == [true]
        && repo.is_ancestor(git, &recorded_tip, &tip)?;
    refuse(if on_top {
        Existing::CommitsOnTop {
            recorded: recorded_tip,
        }
    } else {
        Existing::Rewritten {
            recorded: recorded_tip,
        }
    })
}

/// The first worktree, in git's listing order, that holds `pr_ref` the way
/// git's own `branch -f` refusal sees it (D-04): an entry on the branch,
/// prunable or not, or a detached entry whose stopped rebase or bisect is
/// on it. An entry whose directory is gone counts by its branch alone, since
/// nothing can rebase or bisect there.
fn pr_branch_holder(repo: &Repo, git: &Git, pr_ref: &[u8]) -> Result<Option<PathBuf>, Error> {
    for entry in repo.worktree_list(git)? {
        let holds = if entry.branch.is_some() {
            entry.branch.as_deref() == Some(pr_ref)
        } else {
            !entry.prunable
                && worktree_dir_exists(&entry.path)?
                && (repo.rebasing_branch(git, &entry.path)?.as_deref() == Some(pr_ref)
                    || repo.bisecting_branch(git, &entry.path)?.as_deref() == Some(pr_ref))
        };
        if holds {
            return Ok(Some(entry.path));
        }
    }
    Ok(None)
}

fn lies_inside(inner: &[u8], outer: &[u8]) -> bool {
    inner
        .strip_prefix(outer)
        .is_some_and(|rest| rest.first() == Some(&b'/'))
}

fn bad_source(source_ref: &[u8]) -> Error {
    Error::Gix {
        what: format!("read source ref {}", report::quoted(source_ref)),
        message: "HEAD does not name a local branch with a tip".to_owned(),
    }
}

fn cut_root(repo: &Repo) -> PathBuf {
    repo.common_dir().join("wsx/cut")
}

/// Only registered worktrees and directories immediately under the cut root.
fn sweep_leftovers(repo: &Repo, git: &Git, cwd: &Path) -> u32 {
    let root = cut_root(repo);
    let listed = match repo.worktree_list(git) {
        Ok(listed) => listed,
        Err(error) => {
            report::warn_worktree("sweep", &root, &error);
            return 0;
        }
    };
    let mut candidates: BTreeSet<_> = listed
        .into_iter()
        .filter(|tree| tree.path.parent() == Some(&root) && tree.path != cwd)
        .map(|tree| tree.path)
        .collect();
    match fs::read_dir(&root) {
        Ok(entries) => {
            for entry in entries {
                let path = match entry {
                    Ok(entry) => entry.path(),
                    Err(error) => {
                        report::warn_worktree("sweep", &root, &error);
                        continue;
                    }
                };
                if path != cwd && path.extension() != Some(OsStr::new("lock")) {
                    match path.symlink_metadata() {
                        Ok(metadata) if metadata.is_dir() => {
                            candidates.insert(path);
                        }
                        Ok(_) => {}
                        Err(error) if error.kind() == ErrorKind::NotFound => {}
                        Err(error) => report::warn_worktree("sweep", &path, &error),
                    }
                }
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => report::warn_worktree("sweep", &root, &error),
    }
    if candidates.is_empty() {
        return 0;
    }
    if let Err(error) = fs::create_dir_all(&root) {
        report::warn_worktree("sweep", &root, &error);
        return 0;
    }
    let mut removed = 0;
    for path in candidates {
        match sweep_worktree(repo, git, cwd, &path) {
            Ok(swept) => removed += u32::from(swept),
            Err(error) => report::warn_worktree("sweep", &path, &error),
        }
    }
    removed
}

fn sweep_worktree(repo: &Repo, git: &Git, cwd: &Path, path: &Path) -> Result<bool, Error> {
    let lock = lock_path(path);
    // Claim a legacy candidate without a lock file through the same pathname.
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock)
        .map_err(|source| cut_io("open owner lock", &lock, source))?;
    let Some(owner) = CutLock::acquire(lock, file)? else {
        return Ok(false);
    };
    // The directory scan may have raced with an owner or another sweeper.
    let registered = repo
        .worktree_list(git)?
        .iter()
        .any(|tree| tree.path == path);
    if registered {
        repo.worktree_remove(git, cwd, path, true)?;
    }
    let removed = remove_cut_directory(path)? || registered;
    owner.remove()?;
    Ok(removed)
}

fn remove_cut_directory(path: &Path) -> Result<bool, Error> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(source) => Err(cut_io("remove cut directory", path, source)),
    }
}

fn cut_io(operation: &str, path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        what: format!(
            "{operation} {}",
            report::quoted(path.as_os_str().as_bytes())
        ),
        source,
    }
}

fn lock_path(worktree: &Path) -> PathBuf {
    let mut lock = worktree.as_os_str().to_os_string();
    lock.push(".lock");
    PathBuf::from(lock)
}

struct CutLock {
    path: PathBuf,
    _file: fs::File,
}

impl CutLock {
    fn acquire(path: PathBuf, file: fs::File) -> Result<Option<Self>, Error> {
        match file.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(source)) => {
                return Err(cut_io("take owner lock", &path, source));
            }
        }

        // A previous holder can unlink the lock before it closes the handle.
        // The acquired inode must still be the one named next to the worktree.
        let opened = file
            .metadata()
            .map_err(|source| cut_io("read owner lock", &path, source))?;
        let linked = match path.symlink_metadata() {
            Ok(linked) => linked,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(cut_io("inspect owner lock", &path, source)),
        };
        Ok(
            (opened.dev() == linked.dev() && opened.ino() == linked.ino())
                .then_some(Self { path, _file: file }),
        )
    }

    fn remove(self) -> Result<(), Error> {
        fs::remove_file(&self.path)
            .map_err(|source| cut_io("remove owner lock", &self.path, source))
    }
}

struct TempWorktree<'a> {
    repo: &'a Repo,
    git: &'a Git,
    cwd: &'a Path,
    path: PathBuf,
    owner: Option<CutLock>,
}

impl<'a> TempWorktree<'a> {
    fn create(repo: &'a Repo, git: &'a Git, cwd: &'a Path, base: &ObjectId) -> Result<Self, Error> {
        let root = cut_root(repo);
        fs::create_dir_all(&root)
            .map_err(|source| cut_io("create cut directory", &root, source))?;
        let pid = std::process::id();
        for index in 0_u64.. {
            let path = root.join(format!("{pid}-{index}"));
            match path.symlink_metadata() {
                Ok(_) => continue,
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(source) => return Err(cut_io("inspect worktree path", &path, source)),
            }
            let lock = lock_path(&path);
            let file = match fs::File::create_new(&lock) {
                Ok(file) => file,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(source) => return Err(cut_io("create owner lock", &lock, source)),
            };
            let Some(owner) = CutLock::acquire(lock, file)? else {
                continue;
            };
            let temp = Self {
                repo,
                git,
                cwd,
                path,
                owner: Some(owner),
            };
            repo.worktree_add_detached(git, cwd, &temp.path, base)?;
            return Ok(temp);
        }
        unreachable!("a cut cannot use every temporary worktree name")
    }

    fn finish(mut self) -> Result<(), Error> {
        self.remove()
    }

    fn remove(&mut self) -> Result<(), Error> {
        if let Err(error) = self
            .repo
            .worktree_remove_replay(self.git, self.cwd, &self.path)
        {
            // An unsuccessful add can leave the name unregistered.
            let Ok(listed) = self.repo.worktree_list(self.git) else {
                return Err(error);
            };
            if listed.iter().any(|tree| tree.path == self.path) {
                return Err(error);
            }
            remove_cut_directory(&self.path)?;
        }
        self.owner
            .take()
            .expect("the worktree lock is held")
            .remove()
    }
}

impl Drop for TempWorktree<'_> {
    fn drop(&mut self) {
        if self.owner.is_some() {
            let _ = self.remove();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use crate::git::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};

    use super::*;

    const PR_REF: &str = "refs/heads/feature/topic-pr";
    const RECORD_REF: &str = "refs/wsx/cut/feature/topic-pr";

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) enum Stage {
        AfterReplay,
        BeforePublish,
    }

    type Hook = Box<dyn FnMut(Stage)>;

    thread_local! {
        static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
        static CANDIDATE: RefCell<Option<ObjectId>> = const { RefCell::new(None) };
    }

    /// The test-only boundary before the pre-publication audit: the replay
    /// tip, or the synthetic candidate a test set, read once.
    pub(super) fn candidate(tip: ObjectId) -> ObjectId {
        CANDIDATE.with_borrow_mut(Option::take).unwrap_or(tip)
    }

    pub(super) fn inject(stage: Stage) {
        HOOK.with_borrow_mut(|hook| {
            if let Some(hook) = hook {
                hook(stage);
            }
        });
    }

    fn set_hook(hook: impl FnMut(Stage) + 'static) {
        HOOK.set(Some(Box::new(hook)));
    }

    fn cut_fixture(scratch: &Scratch) -> PathBuf {
        cut_fixture_with(scratch, &[])
    }

    /// `cut_fixture` with `extra` files beside `base` in develop's first
    /// commit, so they exist on every branch before the fork.
    fn cut_fixture_with(scratch: &Scratch, extra: &[(&str, &[u8])]) -> PathBuf {
        let work = scratch.root.join("work");
        fs::create_dir(&work).unwrap();
        let git = |args: &[&str]| git_ok(scratch, &work, args).unwrap();
        git(&["init", "-q", "-b", "develop"]);
        write(&work.join("base"), b"base\n").unwrap();
        for (name, content) in extra {
            write(&work.join(name), content).unwrap();
        }
        commit_all(scratch, &work, "base", T0).unwrap();
        git(&["switch", "-q", "-c", "workspace/dev"]);
        write(
            &work.join(".wsx.conf"),
            b"only notes\nshared first\nshared second\n",
        )
        .unwrap();
        commit_all(scratch, &work, "workspace", T0 + TICK).unwrap();
        git(&["config", "--local", "wsx.sourceBranch", "workspace/dev"]);
        git(&["switch", "-q", "-c", "feature/topic"]);
        for (index, name) in ["first", "second"].into_iter().enumerate() {
            write(&work.join(name), b"content\n").unwrap();
            commit_all(scratch, &work, name, T0 + (index as i64 + 2) * TICK).unwrap();
        }
        work
    }

    fn cut(repo: &Repo, git: &Git) -> Result<Result<Report, UsageProblem>, model::Error> {
        run(
            repo,
            git,
            Request {
                pr_branch: Some(b"feature/topic-pr".to_vec()),
                allow_dirty: false,
                scope: None,
                force: false,
                allow_incomplete: None,
                now: std::time::SystemTime::UNIX_EPOCH
                    + std::time::Duration::from_secs(1_797_163_200),
            },
        )
    }

    fn assert_no_cut_worktree(scratch: &Scratch, work: &Path) {
        let cut = work.join(".git/wsx/cut");
        assert!(
            cut.read_dir().unwrap().next().is_none(),
            "{} is not empty",
            cut.display()
        );
        let listed = git_ok(scratch, work, ["worktree", "list", "--porcelain", "-z"]).unwrap();
        assert!(!listed.split(|byte| *byte == 0).any(|field| {
            field
                .strip_prefix(b"worktree ")
                .is_some_and(|path| Path::new(OsStr::from_bytes(path)).starts_with(&cut))
        }));
    }

    #[test]
    fn a_panic_between_two_replays_removes_the_worktree_and_writes_no_ref() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-panic").unwrap();
        let work = cut_fixture(&scratch);
        let child_work = work.clone();
        let env = scratch.env.clone();
        let panic = std::thread::spawn(move || {
            let repo = Repo::discover(&child_work).unwrap();
            let git = Git::for_repo(env, &repo);
            set_hook(|stage| {
                assert!(
                    stage != Stage::AfterReplay,
                    "injected panic after the first replay"
                );
            });
            let _ = cut(&repo, &git);
        })
        .join()
        .expect_err("the first replay did not panic");
        assert_eq!(
            panic.downcast_ref::<&str>(),
            Some(&"injected panic after the first replay")
        );
        assert!(
            git_ok(&scratch, &work, ["for-each-ref", PR_REF, RECORD_REF])
                .unwrap()
                .is_empty()
        );
        assert_no_cut_worktree(&scratch, &work);
    }

    fn publish_before_cut(scratch: &Scratch, work: &Path, updates: Vec<RefUpdate>) {
        let work = work.to_owned();
        let env = scratch.env.clone();
        set_hook(move |stage| {
            if stage == Stage::BeforePublish {
                let repo = Repo::discover(&work).unwrap();
                let git = Git::for_repo(env.clone(), &repo);
                repo.prepare_ref_transaction(&git, &work, None, &updates)
                    .unwrap()
                    .commit()
                    .unwrap();
            }
        });
    }

    #[test]
    fn a_cut_that_loses_the_publish_race_refuses_naming_the_branch() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-loses-publish").unwrap();
        let work = cut_fixture(&scratch);
        let winner = object_id(&scratch, &work, "refs/heads/develop").unwrap();
        let winner_record = object_id(&scratch, &work, "workspace/dev:.wsx.conf").unwrap();
        publish_before_cut(
            &scratch,
            &work,
            vec![
                RefUpdate::Create {
                    name: PR_REF.as_bytes().to_vec(),
                    new: winner.clone(),
                },
                RefUpdate::Create {
                    name: RECORD_REF.as_bytes().to_vec(),
                    new: winner_record.clone(),
                },
            ],
        );

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let report = cut(&repo, &git)
            .unwrap_or_else(|error| panic!("expected a publish-race refusal, got {error}"))
            .unwrap_or_else(|problem| panic!("cut usage error: {}", problem.0));
        let Outcome::Refused(ref refusal) = report.outcome else {
            panic!("the losing cut reported success");
        };
        assert_eq!(refusal.kind(), "pr_branch_exists");
        let human = report::human(&report);
        assert!(
            human.diagnostics.iter().any(|line| {
                line.contains("feature/topic-pr") && line.contains("appeared while the cut ran")
            }),
            "{:?}",
            human.diagnostics
        );
        assert_eq!(object_id(&scratch, &work, PR_REF).unwrap(), winner);
        assert_eq!(
            object_id(&scratch, &work, RECORD_REF).unwrap(),
            winner_record
        );
        assert_no_cut_worktree(&scratch, &work);
    }

    #[test]
    fn a_publish_that_fails_for_another_reason_is_a_git_failure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-publish-error").unwrap();
        let work = cut_fixture(&scratch);
        let blocker = object_id(&scratch, &work, "workspace/dev:.wsx.conf").unwrap();
        publish_before_cut(
            &scratch,
            &work,
            vec![RefUpdate::Create {
                name: RECORD_REF.as_bytes().to_vec(),
                new: blocker.clone(),
            }],
        );

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let Err(error) = cut(&repo, &git) else {
            panic!("expected a git failure from the existing record");
        };
        assert_eq!(crate::exit::classify(&error).kind, "git_failed", "{error}");
        assert!(
            git_ok(&scratch, &work, ["for-each-ref", PR_REF])
                .unwrap()
                .is_empty()
        );
        assert_eq!(object_id(&scratch, &work, RECORD_REF).unwrap(), blocker);
        assert_no_cut_worktree(&scratch, &work);
    }

    /// Ordinary commits on a `synthetic` branch from the integration tip, one
    /// per group of paths, in commit order; the checkout returns to the
    /// source branch. Live replay never sees these commits.
    fn synthetic_candidate(scratch: &Scratch, work: &Path, commits: &[&[&[u8]]]) -> Vec<ObjectId> {
        let git = |args: &[&str]| git_ok(scratch, work, args).unwrap();
        git(&["switch", "-q", "-c", "synthetic", "develop"]);
        let mut ids = Vec::new();
        for (index, paths) in commits.iter().enumerate() {
            for path in *paths {
                write(&work.join(OsStr::from_bytes(path)), b"synthetic\n").unwrap();
            }
            commit_all(scratch, work, "synthetic", T0 + (index as i64 + 10) * TICK).unwrap();
            ids.push(object_id(scratch, work, "HEAD").unwrap());
        }
        git(&["switch", "-q", "feature/topic"]);
        ids
    }

    /// Appends `lines` to workspace/dev's `.wsx.conf` in a commit made
    /// directly on it after feature/topic forked (D-13 V1), then returns to
    /// feature/topic.
    fn declare_on_workspace(scratch: &Scratch, work: &Path, lines: &[u8]) {
        let git = |args: &[&str]| git_ok(scratch, work, args).unwrap();
        git(&["switch", "-q", "workspace/dev"]);
        let mut manifest = fs::read(work.join(".wsx.conf")).unwrap();
        manifest.extend_from_slice(lines);
        write(&work.join(".wsx.conf"), &manifest).unwrap();
        commit_all(scratch, work, "declare", T0 + 20 * TICK).unwrap();
        git(&["switch", "-q", "feature/topic"]);
    }

    /// The PR branch, its record and every worktree registration.
    fn publication_state(scratch: &Scratch, work: &Path) -> (Vec<u8>, Vec<u8>) {
        (
            git_ok(scratch, work, ["for-each-ref", PR_REF, RECORD_REF]).unwrap(),
            git_ok(scratch, work, ["worktree", "list", "--porcelain", "-z"]).unwrap(),
        )
    }

    #[test]
    fn audit_refuses_synthetic_personal_path() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-audit-leak").unwrap();
        let work = cut_fixture(&scratch);
        let ids = synthetic_candidate(
            &scratch,
            &work,
            &[
                &[b"shared.txt", b"notes/plain.md"],
                &[b"notes.md", "notes/café.md".as_bytes()],
            ],
        );
        let before = publication_state(&scratch, &work);
        CANDIDATE.set(Some(ids[1].clone()));

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let report = cut(&repo, &git)
            .unwrap_or_else(|error| panic!("expected an audit refusal, got {error}"))
            .unwrap_or_else(|problem| panic!("cut usage error: {}", problem.0));
        let human = report::human(&report);
        let kind = match &report.outcome {
            Outcome::Refused(refusal) => Some(refusal.kind()),
            Outcome::Cut => None,
        };
        assert_eq!(kind, Some("personal_path_leak"), "{:?}", human.diagnostics);
        assert_eq!(
            human.diagnostics,
            [format!(
                "wsx cut: the replayed commits carry personal paths: \
                 {} \"notes/caf\\303\\251.md\", {} notes/plain.md; nothing was published",
                ids[1], ids[0]
            )]
        );
        assert_eq!(publication_state(&scratch, &work), before);
        assert_no_cut_worktree(&scratch, &work);
    }

    /// 10-03 backstop truth (D-08): leaks are listed in the rev-list order of
    /// the range, newer commit first, then in diff-tree byte order inside each
    /// commit. The fixture uses only the operator-approved synthetic-candidate
    /// seam (10-DISCUSSION-LOG.md "Execution approvals", commit c0170bb).
    #[test]
    fn audit_lists_leaks_by_commit_then_byte_order() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-audit-leak-order").unwrap();
        let work = cut_fixture(&scratch);
        let ids = synthetic_candidate(
            &scratch,
            &work,
            &[&[b"notes/b.md", b"notes/a.md"], &[b"notes/c.md"]],
        );
        let before = publication_state(&scratch, &work);
        CANDIDATE.set(Some(ids[1].clone()));

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let report = cut(&repo, &git)
            .unwrap_or_else(|error| panic!("expected an audit refusal, got {error}"))
            .unwrap_or_else(|problem| panic!("cut usage error: {}", problem.0));
        let human = report::human(&report);
        let kind = match &report.outcome {
            Outcome::Refused(refusal) => Some(refusal.kind()),
            Outcome::Cut => None,
        };
        assert_eq!(kind, Some("personal_path_leak"), "{:?}", human.diagnostics);
        assert_eq!(
            human.diagnostics,
            [format!(
                "wsx cut: the replayed commits carry personal paths: \
                 {} notes/c.md, {} notes/a.md, {} notes/b.md; nothing was published",
                ids[1], ids[0], ids[0]
            )]
        );
        assert_eq!(publication_state(&scratch, &work), before);
        assert_no_cut_worktree(&scratch, &work);
    }

    #[test]
    fn audit_passes_a_synthetic_candidate_without_personal_paths() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-audit-clean").unwrap();
        let work = cut_fixture(&scratch);
        // The candidate publishes three new roots; Gate B needs each declared.
        declare_on_workspace(
            &scratch,
            &work,
            b"shared shared.txt\nshared notes.md\nshared notes-public\n",
        );
        // Fidelity check 2 needs each path the candidate changes touched by
        // a replayed commit.
        for path in ["shared.txt", "notes.md", "notes-public/café.md"] {
            write(&work.join(path), b"source\n").unwrap();
        }
        commit_all(&scratch, &work, "touch", T0 + 21 * TICK).unwrap();
        let ids = synthetic_candidate(
            &scratch,
            &work,
            &[&[
                b"shared.txt",
                b"notes.md",
                "notes-public/café.md".as_bytes(),
            ]],
        );
        CANDIDATE.set(Some(ids[0].clone()));

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let report = cut(&repo, &git)
            .unwrap_or_else(|error| panic!("expected a cut, got {error}"))
            .unwrap_or_else(|problem| panic!("cut usage error: {}", problem.0));
        assert!(
            !report.refuses(),
            "{:?}",
            report::human(&report).diagnostics
        );
        assert_eq!(object_id(&scratch, &work, PR_REF).unwrap(), ids[0]);
        assert_no_cut_worktree(&scratch, &work);
    }

    /// Fidelity check 2's fixture (D-07, D-15): feature/topic also edits
    /// `base`; after the fork develop renames that touched `base` to
    /// `renamed` and the untouched `other` to `moved`, and workspace/dev
    /// merges develop, as a sync would, so Gate A sees nothing new.
    fn fidelity_fixture(scratch: &Scratch) -> PathBuf {
        let work = cut_fixture_with(scratch, &[("other", b"other file\n")]);
        let git = |args: &[&str]| git_ok(scratch, &work, args).unwrap();
        write(&work.join("base"), b"source edit\n").unwrap();
        commit_all(scratch, &work, "feat(7): edit base", T0 + 4 * TICK).unwrap();
        git(&["switch", "-q", "develop"]);
        git(&["mv", "--", "base", "renamed"]);
        git(&["mv", "--", "other", "moved"]);
        commit_all(scratch, &work, "upstream renames", T0 + 5 * TICK).unwrap();
        git(&["switch", "-q", "workspace/dev"]);
        git(&["merge", "-q", "--no-edit", "develop"]);
        git(&["switch", "-q", "feature/topic"]);
        work
    }

    /// The candidate changes `renamed`, the base's rename of the touched
    /// `base`, and `moved`, the base's rename of `other`, which no replayed
    /// commit touched: only `moved` is unexplained, and no flag would get
    /// past the refusal.
    #[test]
    fn fidelity_refuses_synthetic_unexplained_path() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-fidelity-unexplained").unwrap();
        let work = fidelity_fixture(&scratch);
        let ids = synthetic_candidate(&scratch, &work, &[&[b"renamed", b"moved"]]);
        let before = publication_state(&scratch, &work);
        CANDIDATE.set(Some(ids[0].clone()));

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let report = cut(&repo, &git)
            .unwrap_or_else(|error| panic!("expected a fidelity refusal, got {error}"))
            .unwrap_or_else(|problem| panic!("cut usage error: {}", problem.0));
        let human = report::human(&report);
        let kind = match &report.outcome {
            Outcome::Refused(refusal) => Some(refusal.kind()),
            Outcome::Cut => None,
        };
        assert_eq!(kind, Some("unexplained_path"), "{:?}", human.diagnostics);
        assert_eq!(
            human.diagnostics,
            [
                "wsx cut: the PR changes paths no replayed commit explains: moved; \
              nothing was published"
            ]
        );
        assert_eq!(publication_state(&scratch, &work), before);
        assert_no_cut_worktree(&scratch, &work);
    }

    /// D-07: no flag gets past check 2. The cut is scoped to 7, so
    /// `--allow-incomplete` leaves out `first` and `second`, the gaps check 1
    /// finds, and `--force` would replace a PR branch that has no record,
    /// keeping a backup; the refusal leaves the branch where it was and
    /// writes no record and no backup ref.
    #[test]
    fn cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-fidelity-no-override").unwrap();
        let work = fidelity_fixture(&scratch);
        git_ok(&scratch, &work, ["branch", "feature/topic-pr", "develop"]).unwrap();
        let ids = synthetic_candidate(&scratch, &work, &[&[b"renamed", b"moved"]]);
        let refs = || git_ok(&scratch, &work, ["for-each-ref", PR_REF, "refs/wsx/"]).unwrap();
        let before = refs();
        let develop = object_id(&scratch, &work, "develop").unwrap();
        assert_eq!(object_id(&scratch, &work, PR_REF).unwrap(), develop);
        CANDIDATE.set(Some(ids[0].clone()));

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let report = run(
            &repo,
            &git,
            Request {
                pr_branch: Some(b"feature/topic-pr".to_vec()),
                allow_dirty: false,
                scope: Some(b"7".to_vec()),
                force: true,
                allow_incomplete: Some(b"first and second ship later".to_vec()),
                now: std::time::SystemTime::UNIX_EPOCH
                    + std::time::Duration::from_secs(1_797_163_200),
            },
        )
        .unwrap_or_else(|error| panic!("expected a fidelity refusal, got {error}"))
        .unwrap_or_else(|problem| panic!("cut usage error: {}", problem.0));
        let human = report::human(&report);
        let kind = match &report.outcome {
            Outcome::Refused(refusal) => Some(refusal.kind()),
            Outcome::Cut => None,
        };
        assert_eq!(kind, Some("unexplained_path"), "{:?}", human.diagnostics);
        assert_eq!(
            human.diagnostics,
            [
                "wsx cut: the PR changes paths no replayed commit explains: moved; \
              nothing was published"
            ]
        );
        assert_eq!(refs(), before);
        assert_eq!(object_id(&scratch, &work, PR_REF).unwrap(), develop);
        assert_no_cut_worktree(&scratch, &work);
    }

    /// The control: a candidate that changes only `renamed`, explained by
    /// the base's rename of the touched `base`, publishes.
    #[test]
    fn fidelity_passes_a_synthetic_upstream_rename() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("cut-fidelity-rename").unwrap();
        let work = fidelity_fixture(&scratch);
        let ids = synthetic_candidate(&scratch, &work, &[&[b"renamed"]]);
        CANDIDATE.set(Some(ids[0].clone()));

        let repo = Repo::discover(&work).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        let report = cut(&repo, &git)
            .unwrap_or_else(|error| panic!("expected a cut, got {error}"))
            .unwrap_or_else(|problem| panic!("cut usage error: {}", problem.0));
        assert!(
            !report.refuses(),
            "{:?}",
            report::human(&report).diagnostics
        );
        assert_eq!(object_id(&scratch, &work, PR_REF).unwrap(), ids[0]);
        assert_no_cut_worktree(&scratch, &work);
    }
}

#[cfg(test)]
mod replay_guard_tests {
    use super::needs_pick_without_renames;

    #[test]
    fn only_unattributed_shared_paths_trigger_the_retry() {
        let changed = vec![b"private/input".to_vec(), b"shared/edit".to_vec()];
        let personal = |path: &[u8]| path.starts_with(b"private/");
        let unexpected = [b"shared/other".to_vec()];

        assert!(needs_pick_without_renames(
            true,
            &changed,
            &unexpected,
            personal
        ));
        assert!(!needs_pick_without_renames(
            false,
            &changed,
            &unexpected,
            personal
        ));
        assert!(!needs_pick_without_renames(
            true, &changed, &changed, personal
        ));
        assert!(!needs_pick_without_renames(
            true,
            &changed,
            &[b"private/other".to_vec()],
            personal
        ));
    }
}
