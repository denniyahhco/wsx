//! The pre-commit guard (GUARD-04, GUARD-05): git runs `wsx pre-commit` as a
//! pre-commit hook, and the guard refuses a commit made directly on a
//! protected branch, or one carrying a personal path onto a branch that must
//! not have it, while the change is still staged.
//!
//! Read order: the branch the worktree's HEAD names (`git symbolic-ref -q
//! HEAD`, so a detached HEAD has none and an unborn branch has its name),
//! then the repository's own config. The protected-branch decision is made
//! first (D-04): `wsx.protectedBranches`, else the integration branch and the
//! base remote's cached default (`model::protected_set`); it needs no
//! workspace manifest and no staged path, and a protected refusal is the
//! only one reported. Only when the branch is not protected does the
//! personal-path rule run, and only with `wsx.sourceBranch` set: it applies
//! to the integration branch, `main` and a branch with a valid cut record
//! named exactly `refs/wsx/cut/<branch>` (whatever its tip is now); there
//! the workspace-tip manifest is resolved and the paths of the index git is
//! committing are read and matched byte for byte. A record that exists but
//! cannot be read refuses rather than counting as absent. The guard writes
//! nothing, so a refusal leaves HEAD, the persistent index and the working
//! tree as git left them.

use std::path::Path;

use crate::cut::record;
use crate::git::{ExactRef, Git, Repo, c_quote};
use crate::json::{self, Value};
use crate::model::{self, CutRecordProblem};

/// The prefix of a local branch's full ref.
const BRANCH_PREFIX: &[u8] = b"refs/heads/";

/// The one branch the personal-path rule names literally (GUARD-04).
const MAIN: &[u8] = b"main";

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// Why the personal-path rule applies to a branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonalRule {
    /// The branch is the integration branch.
    Integration,
    /// The branch is `main`.
    Main,
    /// The branch has a valid cut record: a PR branch `wsx cut` made.
    CutRecord,
}

/// What one pre-commit run found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The local branch HEAD names, short; `None` for a detached HEAD.
    pub branch: Option<Vec<u8>>,
    /// Whether the branch is in the active protected set.
    pub protected: bool,
    /// Why the personal-path rule applied, when it was checked.
    pub personal_rule: Option<PersonalRule>,
    /// The staged personal paths the commit would carry onto the branch, in
    /// git's order; empty when the rule did not apply or found none.
    pub personal_paths: Vec<Vec<u8>>,
}

impl Outcome {
    /// An outcome that checked only the branch rule.
    fn branch_only(branch: Option<Vec<u8>>, protected: bool) -> Outcome {
        Outcome {
            branch,
            protected,
            personal_rule: None,
            personal_paths: Vec::new(),
        }
    }

    /// Whether the commit is refused.
    pub fn refuses(&self) -> bool {
        self.protected || !self.personal_paths.is_empty()
    }
}

/// Runs the guard for a commit in `repo`'s worktree. A bare repository has
/// no worktree to commit from and is allowed with no branch.
pub fn run(repo: &Repo, git: &Git) -> Result<Outcome, model::Error> {
    let Some(worktree) = repo.worktree() else {
        return Ok(Outcome::branch_only(None, false));
    };
    let branch = head_branch(repo, git, worktree)?;
    let config = repo.read_config(git)?;
    let Some(branch) = branch else {
        // No branch, no branch rule; the list is still read so a broken one
        // fails here as on every branch.
        model::protected_branches(&config)?;
        return Ok(Outcome::branch_only(None, false));
    };
    if model::protected_set(repo, git, &config)?.contains(&branch) {
        return Ok(Outcome::branch_only(Some(branch), true));
    }
    let Some(rule) = personal_rule(repo, git, &config, &branch)? else {
        return Ok(Outcome::branch_only(Some(branch), false));
    };
    let model = model::resolve(repo, git)?.require()?;
    let personal_paths = repo
        .commit_staged_paths(git, worktree)?
        .into_iter()
        .filter(|path| model.is_personal(path))
        .collect();
    Ok(Outcome {
        branch: Some(branch),
        protected: false,
        personal_rule: Some(rule),
        personal_paths,
    })
}

/// The short name of the local branch `worktree`'s HEAD names: `None` for a
/// detached HEAD, the name for a symbolic HEAD, born or unborn, naming a
/// valid `refs/heads/<name>`, and `model::Error::HeadNotABranch` for one
/// naming anything else, which no branch rule can judge.
fn head_branch(repo: &Repo, git: &Git, worktree: &Path) -> Result<Option<Vec<u8>>, model::Error> {
    let Some(full) = repo.head_branch(git, worktree)? else {
        return Ok(None);
    };
    match full.strip_prefix(BRANCH_PREFIX) {
        Some(short) if crate::git::is_branch_name(short) => Ok(Some(short.to_vec())),
        _ => Err(model::Error::HeadNotABranch { target: full }),
    }
}

/// Why the personal-path rule applies to `branch`, or `None`: never without
/// `wsx.sourceBranch`; otherwise `main` by name, the integration branch
/// (`model::integration_name`, not the protected list), then a valid cut
/// record (`cut_recorded`).
fn personal_rule(
    repo: &Repo,
    git: &Git,
    config: &crate::git::ConfigRead,
    branch: &[u8],
) -> Result<Option<PersonalRule>, model::Error> {
    if !model::personal_policy_configured(config)? {
        return Ok(None);
    }
    if branch == MAIN {
        return Ok(Some(PersonalRule::Main));
    }
    if model::integration_name(repo, git, config)?.as_deref() == Some(branch) {
        return Ok(Some(PersonalRule::Integration));
    }
    if cut_recorded(repo, git, branch)? {
        return Ok(Some(PersonalRule::CutRecord));
    }
    Ok(None)
}

/// Whether `branch` has a cut record: the ref named exactly
/// `refs/wsx/cut/<branch>` (`record::record_ref`), read by name with no
/// lazy fetch (`Repo::exact_ref`), holding a blob that parses as a version
/// 1 record. No record of that exact name is `false`, whatever lies below
/// or beside it; a record that exists but is symbolic (dangling or not),
/// unreadable, missing its object, not a blob or not a record it can read
/// is `model::Error::CutRecordInvalid` when Git identifies a defect in the
/// record. Other read failures retain their Git error. The recorded tips are not
/// compared with the branch: a branch stays a PR branch after it moves.
fn cut_recorded(repo: &Repo, git: &Git, branch: &[u8]) -> Result<bool, model::Error> {
    let record_ref = record::record_ref(branch);
    let invalid = |problem| model::Error::CutRecordInvalid {
        branch: branch.to_vec(),
        record_ref: record_ref.clone(),
        problem: Box::new(problem),
    };
    let id = match repo.exact_ref(git, &record_ref) {
        Ok(ExactRef::Absent) => return Ok(false),
        Ok(ExactRef::Symbolic(target)) => return Err(invalid(CutRecordProblem::Symbolic(target))),
        Ok(ExactRef::Direct(id)) => id,
        Err(err) if invalid_record_ref(&err, &record_ref) => {
            return Err(invalid(CutRecordProblem::Unreadable(err)));
        }
        Err(err) => return Err(err.into()),
    };
    let bytes = match repo.read_blob(git, &id)? {
        crate::git::BlobRead::Found(bytes) => bytes,
        crate::git::BlobRead::Missing => return Err(invalid(CutRecordProblem::Missing)),
        crate::git::BlobRead::NotABlob => return Err(invalid(CutRecordProblem::NotABlob)),
    };
    match record::parse(&bytes) {
        Ok(_) => Ok(true),
        Err(record::ParseError::UnknownVersion(version)) => {
            Err(invalid(CutRecordProblem::UnknownVersion(version)))
        }
        Err(record::ParseError::Malformed(line)) => Err(invalid(CutRecordProblem::Malformed(line))),
    }
}

/// Git's exact-ref commands return these diagnostics in the C locale for
/// bad loose-ref contents and an unresolved object, respectively.
fn invalid_record_ref(err: &crate::git::Error, record_ref: &[u8]) -> bool {
    let crate::git::Error::GitFailed {
        argv,
        status,
        stderr,
    } = err
    else {
        return false;
    };
    let mut lines = stderr.split(|byte| *byte == b'\n');
    match (argv.get(2).and_then(|arg| arg.to_str()), status) {
        (Some("--exists"), Some(1)) => {
            lines.any(|line| line == b"error: failed to look up reference: Invalid argument")
        }
        (Some("--verify"), Some(128)) => {
            let prefix = [
                b"fatal: git show-ref: bad ref ".as_slice(),
                record_ref,
                b" (",
            ]
            .concat();
            lines.any(|line| line.starts_with(&prefix))
        }
        _ => false,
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

/// What every refusal says about the change: nothing was committed, the
/// changes are kept, and `git status` shows what is staged (a `git commit
/// -a` stages nothing that outlives the refusal).
const KEPT: &str = "wsx pre-commit: nothing was committed and your changes are preserved; run \
                    `git status` to check what is staged";

/// The human form of `outcome`. A protected refusal names the branch and
/// shows the `git switch -c <branch>` recovery; a personal-path refusal
/// names the branch, why the rule applies and each path, and shows how to
/// unstage one. Both say nothing was committed and point at `git status`.
pub fn human(outcome: &Outcome) -> Human {
    let Some(branch) = &outcome.branch else {
        return Human {
            diagnostics: Vec::new(),
            verdict: "wsx pre-commit: HEAD is detached, so no branch rule applies".to_owned(),
        };
    };
    if outcome.protected {
        return Human {
            diagnostics: vec![
                format!(
                    "wsx pre-commit: {} is a protected branch, so wsx refuses direct commits on it",
                    quoted(branch)
                ),
                KEPT.to_owned(),
                "wsx pre-commit: to commit them on a new branch, run: git switch -c <branch>"
                    .to_owned(),
            ],
            verdict: format!(
                "wsx pre-commit: refusing the commit on protected branch {}",
                quoted(branch)
            ),
        };
    }
    if !outcome.personal_paths.is_empty() {
        let why = match outcome.personal_rule {
            Some(PersonalRule::Main) | None => "is main",
            Some(PersonalRule::Integration) => "is the integration branch",
            Some(PersonalRule::CutRecord) => "is a PR branch `wsx cut` made",
        };
        let mut diagnostics = vec![format!(
            "wsx pre-commit: {} {why}, which must not carry personal paths, so wsx refuses \
             the commit:",
            quoted(branch)
        )];
        diagnostics.extend(
            outcome
                .personal_paths
                .iter()
                .map(|path| format!("wsx pre-commit:   personal path {}", quoted(path))),
        );
        diagnostics.push(KEPT.to_owned());
        diagnostics.push(
            "wsx pre-commit: to leave a path out, unstage it with: git restore --staged -- \
             <path>. Before the first commit on an unborn branch, use git rm --cached -- <path>. \
             To keep it in a commit, use your workspace branch."
                .to_owned(),
        );
        return Human {
            diagnostics,
            verdict: format!(
                "wsx pre-commit: refusing the commit on {}: it carries {} personal path(s)",
                quoted(branch),
                outcome.personal_paths.len()
            ),
        };
    }
    let carried = if outcome.personal_rule.is_some() {
        " and the commit carries no personal path"
    } else {
        ""
    };
    Human {
        diagnostics: Vec::new(),
        verdict: format!(
            "wsx pre-commit: {} is not a protected branch{carried}, so the commit may go on",
            quoted(branch)
        ),
    }
}

/// The guard's payload for the JSON object: the outcome, the branch (`null`
/// for a detached HEAD), whether it is protected, and the staged personal
/// paths the commit would carry, none for a protected refusal, which is
/// decided before any path is read.
pub fn json(outcome: &Outcome) -> Vec<(&'static str, Value)> {
    let name = if outcome.protected {
        "protected_branch"
    } else if outcome.refuses() {
        "personal_paths"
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
        (
            "paths",
            Value::Array(
                outcome
                    .personal_paths
                    .iter()
                    .map(|path| json::bytes(path))
                    .collect(),
            ),
        ),
    ]
}
