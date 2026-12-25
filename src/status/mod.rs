//! `wsx status`: a repository's resolved state, as one report (STAT-01).
//!
//! It resolves the model once, before any other read, and judges it with the
//! evaluation `wsx check` runs (`check::run_on`), so the two commands cannot
//! disagree about a repository (D-02, D-23). It adds how far the workspace
//! and integration tips have moved apart, as git counts it (D-03). Every read
//! is local: nothing is fetched, written or locked.

pub mod report;

use crate::check;
use crate::git::{Git, Repo};
use crate::model::{self, RepoModel};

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
/// refs off (`Git::with_replace_objects_off`). Divergence is part of the
/// report, never an error (D-04).
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let resolved = model::resolve(repo, git)?;
    let configured = matches!(resolved, RepoModel::Configured(_));
    let model = resolved.require()?;
    // Read from what git reads, never from a child that failed: a walk fails
    // only when it reaches the boundary, so the answer would change as the
    // branches grow.
    let history = History {
        shallow: repo.is_shallow(git)?,
        grafted: repo.graft_file()?.is_some(),
    };
    let check = check::run_on(repo, git, configured, &model)?;
    let counts = repo.count_ahead_behind(git, &model.workspace_tip, &model.integration.tip)?;
    Ok(Report {
        check,
        base_remote: model.base_remote,
        push_remote: model.push_remote,
        ahead: counts.ahead,
        behind: counts.behind,
        history,
    })
}
