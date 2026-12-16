//! The pre-commit guard (GUARD-05): git runs `wsx pre-commit` as a
//! pre-commit hook, and the guard refuses a commit made directly on a
//! protected branch while the change is still staged.
//!
//! Read order: the branch the worktree's HEAD names (`git symbolic-ref -q
//! HEAD`, so a detached HEAD has none and an unborn branch has its name),
//! then `wsx.protectedBranches` from the repository's own config. The
//! protected-branch decision is made before anything else is read (D-04): it
//! needs no workspace manifest and no staged path. The guard writes nothing,
//! so a refusal leaves HEAD, the persistent index and the working tree as git
//! left them.

use crate::git::{Git, Repo, c_quote};
use crate::json::{self, Value};
use crate::model;

/// The prefix of a local branch's full ref.
const BRANCH_PREFIX: &[u8] = b"refs/heads/";

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// What one pre-commit run found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The local branch HEAD names, short; `None` for a detached HEAD.
    pub branch: Option<Vec<u8>>,
    /// Whether the branch is in the active protected set.
    pub protected: bool,
}

impl Outcome {
    /// Whether the commit is refused.
    pub fn refuses(&self) -> bool {
        self.protected
    }
}

/// Runs the guard for a commit in `repo`'s worktree. A bare repository has
/// no worktree to commit from and is allowed with no branch.
pub fn run(repo: &Repo, git: &Git) -> Result<Outcome, model::Error> {
    let Some(worktree) = repo.worktree() else {
        return Ok(Outcome {
            branch: None,
            protected: false,
        });
    };
    let branch = head_branch(repo, git, worktree)?;
    let config = repo.read_config(git)?;
    let Some(branch) = branch else {
        // No branch, no branch rule; the list is still read so a broken one
        // fails here as on every branch.
        model::protected_branches(&config)?;
        return Ok(Outcome {
            branch: None,
            protected: false,
        });
    };
    let protected = model::protected_set(repo, git, &config)?.contains(&branch);
    Ok(Outcome {
        branch: Some(branch),
        protected,
    })
}

/// The short name of the local branch `worktree`'s HEAD names: `None` for a
/// detached HEAD, the name for a symbolic HEAD, born or unborn, naming a
/// valid `refs/heads/<name>`, and `model::Error::HeadNotABranch` for one
/// naming anything else, which no branch rule can judge.
fn head_branch(
    repo: &Repo,
    git: &Git,
    worktree: &std::path::Path,
) -> Result<Option<Vec<u8>>, model::Error> {
    let Some(full) = repo.head_branch(git, worktree)? else {
        return Ok(None);
    };
    match full.strip_prefix(BRANCH_PREFIX) {
        Some(short) if crate::git::is_branch_name(short) => Ok(Some(short.to_vec())),
        _ => Err(model::Error::HeadNotABranch { target: full }),
    }
}

/// A pre-commit run's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: the refusal's reason, what was kept and the recovery.
    pub diagnostics: Vec<String>,
    /// The one-line verdict.
    pub verdict: String,
}

/// The human form of `outcome`. A refusal names the branch, says nothing
/// was committed and the changes are kept, points at `git status` for what
/// is staged (a `git commit -a` stages nothing that outlives the refusal),
/// and shows the `git switch -c <branch>` recovery.
pub fn human(outcome: &Outcome) -> Human {
    match (&outcome.branch, outcome.protected) {
        (Some(branch), true) => Human {
            diagnostics: vec![
                format!(
                    "wsx pre-commit: {} is a protected branch, so wsx refuses direct commits on it",
                    quoted(branch)
                ),
                "wsx pre-commit: nothing was committed and your changes are preserved; run \
                 `git status` to check what is staged"
                    .to_owned(),
                "wsx pre-commit: to commit them on a new branch, run: git switch -c <branch>"
                    .to_owned(),
            ],
            verdict: format!(
                "wsx pre-commit: refusing the commit on protected branch {}",
                quoted(branch)
            ),
        },
        (Some(branch), false) => Human {
            diagnostics: Vec::new(),
            verdict: format!(
                "wsx pre-commit: {} is not a protected branch, so the commit may go on",
                quoted(branch)
            ),
        },
        (None, _) => Human {
            diagnostics: Vec::new(),
            verdict: "wsx pre-commit: HEAD is detached, so no branch rule applies".to_owned(),
        },
    }
}

/// The guard's payload for the JSON object: the outcome, the branch (`null`
/// for a detached HEAD), whether it is protected, and the personal paths the
/// commit would carry, none while only the branch rule is checked.
pub fn json(outcome: &Outcome) -> Vec<(&'static str, Value)> {
    let name = if outcome.refuses() {
        "protected_branch"
    } else {
        "allowed"
    };
    vec![
        ("outcome", Value::Str(name.to_owned())),
        (
            "branch",
            outcome.branch.as_deref().map_or(Value::Null, json::bytes),
        ),
        ("protected", Value::Bool(outcome.protected)),
        ("paths", Value::Array(Vec::new())),
    ]
}
