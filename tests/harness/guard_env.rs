//! Pre-push guard scenarios under the push's environment (plan 06-03).
//!
//! Each scenario runs the guard as the config-based pre-push hook of a real
//! `git push --dry-run` whose environment carries variables of its own
//! (`Case::action_env`): the named bypass `WSX_SKIP` (D-03), the variables
//! that make `Repo::discover` refuse before any model exists (D-04), and
//! command-scoped config that must not move the workspace exemption (D-09).
//! Every scenario carries a known-positive control the guard must refuse and a
//! clean control it must pass (HARN-05), run on the same side as its subject.
//!
//! Every scenario is Rust-only: devflow's hook reads no `wsx.sourceBranch` and
//! no `WSX_SKIP`, so no case here has an oracle counterpart.
//!
//! Fixture rules, as in `guard`: feature branches are made from `develop` in
//! the integration checkout `work/.worktrees/develop`, and pushes of them run
//! from that checkout. This module builds its own steps rather than sharing
//! `guard`'s.
//!
//! Isolation: every scenario builds its fixture in its own
//! `harness-guard_env-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the
//! hermetic environment.

use std::ffi::OsString;

use crate::action::{Action, PushUpdate};
use crate::fixture::{Fixture, RepoConfig};
use crate::outcome::{FilesExpect, Outcome, RefsExpect};
use crate::scenario::{ActionEnvFn, Case, FixtureFn, OracleSide, Role, Scenario};

/// A checkout of the integration branch, beside the workspace checkout.
const DEVELOP_CHECKOUT: &str = "work/.worktrees/develop";

/// Why no case here has an oracle side.
const NO_ORACLE: &str = "devflow's pre-push hook reads no wsx.sourceBranch and no WSX_SKIP, \
     so a push's environment has no oracle counterpart";

/// What wsx prints refusing `feature/leak` for `.planning/x.md`.
const LEAK_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/leak would carry personal paths:\n  \
      .planning/x.md (in the pushed tip's tree)\n";

/// The one line a run skipped by `WSX_SKIP=1` prints (`guard::report::SKIP_LINE`).
const SKIP_LINE: &[u8] = b"wsx pre-push: WSX_SKIP=1 is set, so the guard checked nothing";

/// Fixture step: a checkout of `develop` at `work/.worktrees/develop`.
fn develop_checkout(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        "work",
        [
            "worktree",
            "add",
            "--quiet",
            ".worktrees/develop",
            "develop",
        ],
    )?;
    Ok(())
}

/// Fixture step: in the develop checkout, `branch` made from `develop` with
/// one commit writing `path`; the checkout is left on `develop`.
fn branch_from_develop(
    fixture: &mut Fixture,
    branch: &str,
    path: &[u8],
    content: &[u8],
) -> Result<(), String> {
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "-b", branch])?;
    fixture.write(DEVELOP_CHECKOUT, path, content)?;
    fixture.commit(DEVELOP_CHECKOUT, format!("feat: {branch}\n").as_bytes())?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "develop"])?;
    Ok(())
}

/// Fixture steps: the develop checkout and two branches made there from
/// `develop`: `feature/clean`, whose one commit touches only
/// `src/clean.txt`, and `feature/leak`, whose one commit adds
/// `.planning/x.md`.
fn branches_from_develop(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    branch_from_develop(fixture, "feature/clean", b"src/clean.txt", b"clean\n")?;
    branch_from_develop(fixture, "feature/leak", b".planning/x.md", b"x\n")
}

/// The guard run from `checkout` for a push of local `branch` to the same
/// branch on `remote`, in a fixture of `config` built by `steps`.
fn push_to(
    config: RepoConfig,
    steps: FixtureFn,
    checkout: &str,
    remote: &str,
    branch: &str,
) -> Case {
    let name = format!("refs/heads/{branch}");
    Case::new(
        config,
        steps,
        Action::PrePush {
            checkout: checkout.to_owned(),
            remote: remote.to_owned(),
            updates: vec![PushUpdate {
                local_ref: name.clone(),
                remote_ref: name,
            }],
        },
    )
}

/// A devflow push to `origin` of `branch` from the develop checkout, after
/// `steps`.
fn push_from_develop(steps: FixtureFn, branch: &str) -> Case {
    push_to(
        RepoConfig::devflow(),
        steps,
        DEVELOP_CHECKOUT,
        "origin",
        branch,
    )
}

/// The guard's verdict with the repository left as it was.
fn verdict(exit: i32) -> Outcome {
    Outcome {
        exit,
        refs: RefsExpect::Unchanged,
        new_commits: Vec::new(),
        files: FilesExpect::Unchanged,
    }
}

/// `case`, which the oracle cannot run, expecting exit `exit`.
fn rust_only(case: Case, exit: i32) -> Case {
    case.expect(verdict(exit))
        .oracle(OracleSide::NotImplemented { why: NO_ORACLE })
}

/// `case` run with the variables `vars` builds, expecting exit `exit`.
fn with_env(case: Case, vars: ActionEnvFn, exit: i32) -> Case {
    rust_only(case.action_env(vars), exit)
}

/// The known-positive control every scenario here carries (HARN-05):
/// `feature/leak`, whose one commit adds `.planning/x.md`, pushed as a new
/// ref from the develop checkout, refused (GUARD-01).
fn known_positive() -> Case {
    rust_only(push_from_develop(branches_from_develop, "feature/leak"), 1)
        .rust_stderr(LEAK_REFUSAL_WSX)
}

/// The clean control every scenario here carries (HARN-05):
/// `feature/clean`, whose one commit touches only `src/clean.txt`, pushed
/// as a new ref from the develop checkout, passes (GUARD-01).
fn clean_control() -> Case {
    rust_only(push_from_develop(branches_from_develop, "feature/clean"), 0)
        .rust_stdout(CLEAN_VERDICT)
}

/// wsx's verdict for one checked ref with no personal path, on git push's
/// stdout.
const CLEAN_VERDICT: &[u8] = b"wsx pre-push: no personal path in 1 checked ref\n";

/// `scenario` with the module's shared known-positive and clean controls.
fn with_controls(scenario: Scenario) -> Scenario {
    scenario
        .control(Role::KnownPositive, known_positive())
        .control(Role::Clean, clean_control())
}

/// One variable, for an `ActionEnvFn`.
fn var(key: &str, value: impl Into<OsString>) -> (OsString, OsString) {
    (key.into(), value.into())
}

// ------------------------------------------------------------- the bypass

/// The action env `WSX_SKIP=1`.
fn skip(_: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("WSX_SKIP", "1")]
}

/// The action env `WSX_SKIP=0`, one step from the one value that skips.
fn skip_zero(_: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("WSX_SKIP", "0")]
}

/// The action env `WSX_SKIP=1` with `GIT_NAMESPACE` set, which makes
/// `Repo::discover` refuse.
fn skip_with_namespace(_: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("WSX_SKIP", "1"), var("GIT_NAMESPACE", "wsx-test")]
}

/// D-03 through a real git push: with `WSX_SKIP=1` the guard lets
/// `feature/leak`, which it otherwise refuses, through (exit 0) and says it
/// checked nothing. Counterparts: `WSX_SKIP=0` refuses the same push (only
/// the value 1 skips), and `WSX_SKIP=1` with `GIT_NAMESPACE` set in the
/// configured repository still exits 0, because the skip is read before
/// discovery, which that variable makes refuse.
fn skip_bypasses_the_guard() -> Scenario {
    let leak = || push_from_develop(branches_from_develop, "feature/leak");
    with_controls(
        Scenario::new(
            "skip_bypasses_the_guard",
            with_env(leak(), skip, 0).rust_stderr(SKIP_LINE),
        )
        .control(
            Role::Counterpart,
            with_env(leak(), skip_zero, 1).rust_stderr(LEAK_REFUSAL_WSX),
        )
        .control(
            Role::Counterpart,
            with_env(leak(), skip_with_namespace, 0).rust_stderr(SKIP_LINE),
        ),
    )
}

scenarios! {
    skip_bypasses_the_guard: rust_only, rust_enabled;
}
