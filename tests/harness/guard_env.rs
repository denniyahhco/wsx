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
use std::process::Stdio;

use crate::action::{Action, PushUpdate};
use crate::env::{ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{ACTION_TIME, Fixture, RepoConfig, dated};
use crate::oracle::spawn_and_wait;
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

// ---------------------------------------------- discover refusals (D-04)

/// wsx's verdict for a repository with no `wsx.sourceBranch`, on git push's
/// stdout.
const NOT_CONFIGURED: &[u8] = b"wsx pre-push: not configured for wsx";

/// Fixture step: `wsx.sourceBranch` removed from `work`'s local config.
/// Fails unless `git config --get wsx.sourceBranch` then exits 1.
fn unset_source_branch(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok("work", ["config", "--local", "--unset", "wsx.sourceBranch"])?;
    let left = fixture.git("work", ["config", "--get", "wsx.sourceBranch"])?;
    if left.status.code() != Some(1) {
        return Err(format!(
            "git config --get wsx.sourceBranch exited {:?} after the unset",
            left.status.code()
        ));
    }
    Ok(())
}

/// Fixture steps: `branches_from_develop`, then `unset_source_branch`.
fn branches_unconfigured(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    unset_source_branch(fixture)
}

/// Fixture steps: `branches_from_develop`, then an untracked
/// `work/d/keep.txt`, so the directory `work/d` exists.
fn subdirectory(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    fixture.write("work", b"d/keep.txt", b"keep\n")
}

/// Fixture steps: `subdirectory`, then `unset_source_branch`.
fn subdirectory_unconfigured(fixture: &mut Fixture) -> Result<(), String> {
    subdirectory(fixture)?;
    unset_source_branch(fixture)
}

/// Fixture steps: `work` migrated to reftable refs before any linked
/// worktree exists (git refuses to migrate a repository with worktrees), then
/// `branches_from_develop`. Fails unless `git rev-parse --show-ref-format`
/// then prints `reftable`.
fn reftable_branches(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok("work", ["refs", "migrate", "--ref-format=reftable"])?;
    let format = fixture.git_ok("work", ["rev-parse", "--show-ref-format"])?;
    if format != b"reftable\n" {
        return Err(format!(
            "work's ref format is {}, not reftable",
            format.escape_ascii()
        ));
    }
    branches_from_develop(fixture)
}

/// Fixture steps: `reftable_branches`, then `unset_source_branch`.
fn reftable_unconfigured(fixture: &mut Fixture) -> Result<(), String> {
    reftable_branches(fixture)?;
    unset_source_branch(fixture)
}

/// Fixture steps: `branches_from_develop`, then the develop checkout's
/// `config.worktree` setting `core.worktree` to its own absolute path, with
/// `extensions.worktreeConfig` on in `work`. git gives that checkout's hook
/// `GIT_DIR=<common dir>/worktrees/develop` and no `GIT_WORK_TREE`. Fails
/// unless `git config --worktree --get core.worktree` there prints the path.
fn worktree_config_branches(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    fixture.git_ok(
        "work",
        ["config", "--local", "extensions.worktreeConfig", "true"],
    )?;
    let path = fixture.checkout(DEVELOP_CHECKOUT);
    let path = path
        .to_str()
        .ok_or_else(|| format!("{} is not UTF-8", path.display()))?
        .to_owned();
    fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["config", "--worktree", "core.worktree", path.as_str()],
    )?;
    let read = fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["config", "--worktree", "--get", "core.worktree"],
    )?;
    if read != format!("{path}\n").as_bytes() {
        return Err(format!(
            "config.worktree's core.worktree is {}, not {path}",
            read.escape_ascii()
        ));
    }
    Ok(())
}

/// Fixture steps: `worktree_config_branches`, then `unset_source_branch`.
fn worktree_config_unconfigured(fixture: &mut Fixture) -> Result<(), String> {
    worktree_config_branches(fixture)?;
    unset_source_branch(fixture)
}

/// The action env `GIT_OBJECT_DIRECTORY=<root>/work/.git/objects`.
fn object_directory(fixture: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var(
        "GIT_OBJECT_DIRECTORY",
        fixture.root.join("work/.git/objects"),
    )]
}

/// The action env `GIT_NAMESPACE=wsx-test`.
fn namespace(_: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("GIT_NAMESPACE", "wsx-test")]
}

/// The action env `GIT_REPLACE_REF_BASE=refs/wsx-replace/`.
fn replace_base(_: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("GIT_REPLACE_REF_BASE", "refs/wsx-replace/")]
}

/// The action env `GIT_DIR=<root>/work/.git` with `GIT_WORK_TREE=..`, for a
/// push run from `work/d`.
fn relative_work_tree(fixture: &Fixture) -> Vec<(OsString, OsString)> {
    vec![
        var("GIT_DIR", fixture.root.join("work/.git")),
        var("GIT_WORK_TREE", ".."),
    ]
}

/// One discover refusal through a real git push, both ways (D-04): with the
/// trigger (`steps`, and `vars` when the trigger is in the environment),
/// `feature/clean` pushed from `checkout` exits 5 with `refusal`, the
/// opening of the refusal's text; the counterpart, the same trigger with
/// `wsx.sourceBranch` unset (`unconfigured`), exits 0 with the
/// not-configured verdict on git push's stdout. With the module's controls.
fn discover_refusal(
    name: &'static str,
    steps: FixtureFn,
    unconfigured: FixtureFn,
    checkout: &str,
    vars: Option<ActionEnvFn>,
    refusal: &'static [u8],
) -> Scenario {
    let case = |steps| {
        let case = push_to(
            RepoConfig::devflow(),
            steps,
            checkout,
            "origin",
            "feature/clean",
        );
        match vars {
            Some(vars) => case.action_env(vars),
            None => case,
        }
    };
    with_controls(
        Scenario::new(name, rust_only(case(steps), 5).rust_stderr(refusal)).control(
            Role::Counterpart,
            rust_only(case(unconfigured), 0).rust_stdout(NOT_CONFIGURED),
        ),
    )
}

/// `GIT_OBJECT_DIRECTORY` set on the push (`git::Error::ObjectStoreEnv`).
fn object_store_env_refusal() -> Scenario {
    discover_refusal(
        "object_store_env_refusal",
        branches_from_develop,
        branches_unconfigured,
        DEVELOP_CHECKOUT,
        Some(object_directory),
        b"refusing GIT_OBJECT_DIRECTORY=",
    )
}

/// `GIT_NAMESPACE` set on the push (`git::Error::RefsNamespace`).
fn refs_namespace_refusal() -> Scenario {
    discover_refusal(
        "refs_namespace_refusal",
        branches_from_develop,
        branches_unconfigured,
        DEVELOP_CHECKOUT,
        Some(namespace),
        b"refusing the ref namespace",
    )
}

/// `GIT_REPLACE_REF_BASE` set to another base on the push
/// (`git::Error::ReplaceBaseSet`).
fn replace_base_refusal() -> Scenario {
    discover_refusal(
        "replace_base_refusal",
        branches_from_develop,
        branches_unconfigured,
        DEVELOP_CHECKOUT,
        Some(replace_base),
        b"refusing GIT_REPLACE_REF_BASE=refs/wsx-replace/",
    )
}

/// `GIT_WORK_TREE=..` beside an absolute `GIT_DIR`, the push run from
/// `work/d` (`git::Error::RelativeRepoEnv`).
fn relative_work_tree_refusal() -> Scenario {
    discover_refusal(
        "relative_work_tree_refusal",
        subdirectory,
        subdirectory_unconfigured,
        "work/d",
        Some(relative_work_tree),
        b"refusing GIT_WORK_TREE=..: a relative path is ambiguous",
    )
}

/// `work`'s refs in reftable storage (`git::Error::Reftable`).
fn reftable_refusal() -> Scenario {
    discover_refusal(
        "reftable_refusal",
        reftable_branches,
        reftable_unconfigured,
        DEVELOP_CHECKOUT,
        None,
        b"'reftable' storage format",
    )
}

/// A linked worktree whose `config.worktree` sets `core.worktree`: git gives
/// its hook `GIT_DIR` and no `GIT_WORK_TREE`
/// (`git::Error::ImplicitWorkTree`).
fn implicit_work_tree_refusal() -> Scenario {
    discover_refusal(
        "implicit_work_tree_refusal",
        worktree_config_branches,
        worktree_config_unconfigured,
        DEVELOP_CHECKOUT,
        None,
        b"without GIT_WORK_TREE: config.worktree sets core.worktree or core.bare",
    )
}

/// The `wsx` binary under test.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

/// The last diagnostic line of every refused pre-push run
/// (`guard::report::BYPASS_HINT`).
const BYPASS_HINT: &str = "wsx pre-push: to push anyway, run the push again with WSX_SKIP=1 set";

/// D-04's third state: when `Repo::discover` refuses and the fallback read
/// of `wsx.sourceBranch` itself fails, the guard refuses with the read's own
/// class, `git_failed` (exit 6), after printing the discover refusal; it
/// never reads a failed read as unconfigured. Not a scenario: the fixture's
/// observer reads the config the case breaks.
#[test]
fn unreadable_config_after_a_discover_refusal_refuses() {
    let dirs =
        ScenarioDirs::new("guard_env", "unreadable_config").unwrap_or_else(|err| panic!("{err}"));
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture = Fixture::new(&dirs, env, RepoConfig::devflow())
        .unwrap_or_else(|err| panic!("building the fixture preset failed: {err}"));
    let url = fixture
        .git_ok("work", ["remote", "get-url", "origin"])
        .unwrap_or_else(|err| panic!("{err}"));
    let url = OsString::from(String::from_utf8_lossy(&url).trim_end());
    let config = fixture.checkout("work/.git/config");
    let mut text = std::fs::read(&config).unwrap_or_else(|err| panic!("read config: {err}"));
    text.extend_from_slice(b"[bad\n");
    std::fs::write(&config, text).unwrap_or_else(|err| panic!("write config: {err}"));
    let listed = fixture
        .git("work", ["config", "--local", "--list"])
        .unwrap_or_else(|err| panic!("{err}"));
    assert!(
        !listed.status.success(),
        "control: git cannot read the malformed config"
    );

    let mut child_env = dated(&fixture.env, ACTION_TIME);
    child_env.push(var("GIT_REPLACE_REF_BASE", "refs/wsx-replace/"));
    let mut child = command(WSX, &fixture.checkout("work"), &child_env);
    child
        .args([OsString::from("pre-push"), OsString::from("origin"), url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let run = spawn_and_wait(child, Some(b""), "wsx").unwrap_or_else(|err| panic!("{err}"));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(
        run.exit,
        Some(6),
        "the failed read refuses; stderr: {stderr}"
    );
    assert!(
        stderr.contains("refusing GIT_REPLACE_REF_BASE=refs/wsx-replace/"),
        "the discover refusal is printed: {stderr}"
    );
    assert!(
        stderr.contains("--get-all wsx.sourceBranch"),
        "the failed read is named: {stderr}"
    );
    assert!(
        stderr.trim_end().ends_with(BYPASS_HINT),
        "the refusal ends with the bypass hint: {stderr}"
    );
}

scenarios! {
    skip_bypasses_the_guard: rust_only, rust_enabled;
    object_store_env_refusal: rust_only, rust_enabled;
    refs_namespace_refusal: rust_only, rust_enabled;
    replace_base_refusal: rust_only, rust_enabled;
    relative_work_tree_refusal: rust_only, rust_enabled;
    reftable_refusal: rust_only, rust_enabled;
    implicit_work_tree_refusal: rust_only, rust_enabled;
}
