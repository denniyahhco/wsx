//! Replay a source branch onto the integration tip and publish a clean PR ref.
//!
//! Read and write order:
//! 1. Resolve and require the repository model with replacement objects off.
//! 2. Read the current worktree and its source branch.
//! 3. Use the PR name validated by the CLI or append `-pr` to the source name.
//!    Reject a name equal to the source, workspace or integration branch.
//! 4. The leftover sweep will run here before any other write.
//! 5. Refuse a detached source or a taken or nested PR name, then check
//!    the source's pending operation and tracked changes.
//! 6. Fetch the base or use the model's local integration tip.
//! 7. Select commits outside the workspace and base histories, parents first.
//! 8. Refuse an empty range before making a temporary worktree.
//! 9. Create a detached worktree below the common git directory.
//! 10. Pick the selected changes, strip personal paths and commit the rest.
//! 11. Publish the PR branch and its blob record in one ref transaction.
//! 12. Remove the temporary worktree and return the report.

pub(crate) mod record;
pub(crate) mod report;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::git::{Error, Git, ObjectId, PendingOperation, RefUpdate, Repo};
use crate::model;
use crate::sync::{branch_ref, read_ref};

const RECORD_REASON: &[u8] = b"wsx cut: create the PR branch and its record";

/// The inputs to a cut after its usage validation.
pub(crate) struct Request {
    /// The short PR branch name supplied on the command line.
    pub(crate) pr_branch: Option<Vec<u8>>,
    /// Whether to proceed from a dirty source using only its commits.
    pub(crate) allow_dirty: bool,
}

/// Why a valid branch operand cannot name the PR branch in this repository.
pub(crate) struct UsageProblem(pub(crate) String);

/// One source commit and the corresponding Git-created commit.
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
    /// The verdict.
    pub(crate) outcome: Outcome,
}

impl Report {
    fn new(model: &model::Model, pr_branch: Option<Vec<u8>>) -> Self {
        Self {
            source_branch: None,
            source_tip: None,
            workspace_branch: model.workspace_branch.clone(),
            record_ref: pr_branch.as_deref().map(record::record_ref),
            pr_branch,
            pr_tip: None,
            base_ref: model.integration.full_ref.clone(),
            base: None,
            fetched: false,
            scope: None,
            record: None,
            replayed: Vec::new(),
            dropped: Vec::new(),
            already_applied: Vec::new(),
            skipped_merges: Vec::new(),
            modified_changes: Vec::new(),
            dirty_paths: Vec::new(),
            dirty_operation: None,
            stale_records_removed: Vec::new(),
            leftovers_removed: 0,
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
    NothingToReplay,
    PrBranchExists,
    PrBranchBlocked {
        blocker: Vec<u8>,
    },
    UnresolvedConflict {
        commit: ObjectId,
        subject: Vec<u8>,
        paths: Vec<Vec<u8>>,
        stderr: Vec<u8>,
    },
}

impl Refusal {
    /// The refusal's JSON name.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::DetachedSource => "detached_source",
            Self::DirtySource => "dirty_source",
            Self::NothingToReplay => "nothing_to_replay",
            Self::PrBranchExists => "pr_branch_exists",
            Self::PrBranchBlocked { .. } => "pr_branch_blocked",
            Self::UnresolvedConflict { .. } => "unresolved_conflict",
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
    let mut report = Report::new(&model, pr_branch);
    let (Some(worktree), Some(source), Some(source_tip)) = (worktree, source, source_tip) else {
        return Ok(Ok(report));
    };
    report.source_branch = Some(source.to_vec());
    report.source_tip = Some(source_tip.clone());

    let pr_ref = branch_ref(
        report
            .pr_branch
            .as_deref()
            .expect("an attached source has a PR name"),
    );
    if let Some(reason) = preflight_branch(repo, git, &pr_ref)? {
        return Ok(Ok(report.refuse(reason)));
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
    let selected = repo.replay_range(git, &source_tip, &[&model.workspace_tip, &base])?;
    if selected.is_empty() {
        return Ok(Ok(report.refuse(Refusal::NothingToReplay)));
    }

    let cwd = repo.main_worktree(git)?;
    let temp = TempWorktree::create(repo, git, &cwd, &base)?;
    let mut replayed = Vec::with_capacity(selected.len());
    for selected in selected {
        // All parents are retained by the range listing for classification.
        // In the tracer Git alone handles the commit, including unsupported merges.
        let _parents = selected.parents;
        let pick = repo.cherry_pick(git, &temp.path, &selected.id)?;
        let personal: Vec<_> = repo
            .staged_paths(git, &temp.path)?
            .into_iter()
            .filter(|path| model.is_personal(path))
            .collect();
        repo.unstage_paths(git, &temp.path, &personal)?;
        if let Err(Error::GitFailed { stderr, .. }) = pick.into_result() {
            let paths = repo.unmerged_paths(git, &temp.path)?;
            if !paths.is_empty() {
                let lines = repo.commit_lines(git, std::slice::from_ref(&selected.id))?;
                let subject = lines[0]
                    .splitn(2, |byte| *byte == b' ')
                    .nth(1)
                    .unwrap_or_default()
                    .to_vec();
                return Ok(Ok(report.refuse(Refusal::UnresolvedConflict {
                    commit: selected.id,
                    subject,
                    paths,
                    stderr,
                })));
            }
        }
        let commit = repo.commit_like(git, &temp.path, &selected.id)?;
        repo.reset_and_clean(git, &temp.path)?;
        replayed.push(Replayed {
            source: selected.id,
            commit,
        });
    }

    let tip = replayed
        .last()
        .expect("a non-empty range replayed")
        .commit
        .clone();
    let record = repo.write_replay_blob(
        git,
        &cwd,
        &record::encode(source, &source_tip, &tip, &base, &replayed),
    )?;
    let updates = [
        RefUpdate::Create {
            name: pr_ref,
            new: tip.clone(),
        },
        RefUpdate::Create {
            name: report
                .record_ref
                .clone()
                .expect("a named PR has a record ref"),
            new: record.clone(),
        },
    ];
    repo.prepare_ref_transaction(git, &cwd, Some(RECORD_REASON), &updates)?
        .commit()?;

    temp.finish()?;
    report.outcome = Outcome::Cut;
    report.pr_tip = Some(tip);
    report.record = Some(record);
    report.replayed = replayed;
    Ok(Ok(report))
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

fn preflight_branch(repo: &Repo, git: &Git, pr_ref: &[u8]) -> Result<Option<Refusal>, Error> {
    if read_ref(repo, git, pr_ref)?.is_some() {
        return Ok(Some(Refusal::PrBranchExists));
    }
    for record in repo.list_refs(git, &[b"refs/heads/".to_vec()])? {
        if lies_inside(&record.name, pr_ref) || lies_inside(pr_ref, &record.name) {
            let blocker = record
                .name
                .strip_prefix(b"refs/heads/")
                .unwrap_or(&record.name);
            return Ok(Some(Refusal::PrBranchBlocked {
                blocker: blocker.to_vec(),
            }));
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

struct TempWorktree<'a> {
    repo: &'a Repo,
    git: &'a Git,
    cwd: &'a Path,
    path: PathBuf,
    finished: bool,
}

impl<'a> TempWorktree<'a> {
    fn create(repo: &'a Repo, git: &'a Git, cwd: &'a Path, base: &ObjectId) -> Result<Self, Error> {
        let root = repo.common_dir().join("wsx/cut");
        let pid = std::process::id();
        for index in 0_u64.. {
            let path = root.join(format!("{pid}-{index}"));
            match path.symlink_metadata() {
                Ok(_) => continue,
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(Error::Io {
                        what: format!("inspect {}", path.display()),
                        source,
                    });
                }
            }
            repo.worktree_add_detached(git, cwd, &path, base)?;
            return Ok(Self {
                repo,
                git,
                cwd,
                path,
                finished: false,
            });
        }
        unreachable!("a cut cannot use every temporary worktree name")
    }

    fn finish(mut self) -> Result<(), Error> {
        self.repo
            .worktree_remove(self.git, self.cwd, &self.path, true)?;
        self.finished = true;
        Ok(())
    }
}

impl Drop for TempWorktree<'_> {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self
                .repo
                .worktree_remove(self.git, self.cwd, &self.path, true);
        }
    }
}
