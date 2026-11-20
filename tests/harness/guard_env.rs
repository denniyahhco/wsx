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

// ------------------------------------- command-scoped config (D-09)

/// What wsx prints refusing the workspace branch, whose tip carries
/// `.planning`.
const WORKSPACE_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/workspace/dev would carry personal paths:\n";

/// wsx's verdict for a push of the workspace branch to its push remote:
/// exempt, so no ref is checked.
const WORKSPACE_EXEMPT_VERDICT: &[u8] = b"wsx pre-push: no personal path in 0 checked refs";

/// Another bare repository, beside the fixture's remotes.
const OTHER_REMOTE: &str = "remotes/other.git";

/// Fixture step: `workspace/dev` in `work` gains a commit adding
/// `.planning/ahead.md`, so it is one commit ahead of
/// `origin/workspace/dev` and git hands the hook a non-empty ref line for a
/// push of it. Fails unless `git rev-list --count` then prints 1.
fn workspace_one_ahead(fixture: &mut Fixture) -> Result<(), String> {
    fixture.write("work", b".planning/ahead.md", b"ahead\n")?;
    fixture.git_ok("work", ["add", "--", ".planning/ahead.md"])?;
    fixture.git_tick(
        "work",
        ["commit", "--quiet", "-m", "chore(ws): add ahead.md"],
    )?;
    let count = fixture.git_ok(
        "work",
        ["rev-list", "--count", "origin/workspace/dev..workspace/dev"],
    )?;
    if count != b"1\n" {
        return Err(format!(
            "workspace/dev is {} commits ahead of origin/workspace/dev, not 1",
            count.escape_ascii()
        ));
    }
    Ok(())
}

/// The path of `OTHER_REMOTE` in `fixture`, as UTF-8 text.
fn other_remote_path(fixture: &Fixture) -> Result<String, String> {
    let path = fixture.root.join(OTHER_REMOTE);
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{} is not UTF-8", path.display()))
}

/// Fixture step: an empty bare repository at `<root>/remotes/other.git`.
/// Fails if that path holds a single quote, since it is quoted into
/// `GIT_CONFIG_PARAMETERS`.
fn other_remote(fixture: &mut Fixture) -> Result<(), String> {
    let path = other_remote_path(fixture)?;
    if path.contains('\'') {
        return Err(format!("{path} holds a single quote"));
    }
    fixture.git_ok("work", ["init", "--quiet", "--bare", path.as_str()])?;
    Ok(())
}

/// Fixture step: the guard's hook installed in `work`'s local config, so the
/// adapter adds no `GIT_CONFIG_COUNT` pairs and passes the action's own
/// through.
fn local_hook(fixture: &mut Fixture) -> Result<(), String> {
    let hook = crate::rust::hook_command(fixture)?;
    fixture.git_ok(
        "work",
        ["config", "--local", "hook.wsxguard.command", hook.as_str()],
    )?;
    fixture.git_ok(
        "work",
        ["config", "--local", "hook.wsxguard.event", "pre-push"],
    )?;
    Ok(())
}

/// git in `work` with the fixture environment plus `vars`; its stdout, or an
/// error unless it exits 0.
fn git_in_work_with(
    fixture: &Fixture,
    vars: Vec<(OsString, OsString)>,
    args: &[&str],
) -> Result<Vec<u8>, String> {
    let mut env = fixture.env.clone();
    env.extend(vars);
    let output = command("git", &fixture.checkout("work"), &env)
        .args(args)
        .output()
        .map_err(|err| format!("spawn git {}: {err}", args.join(" ")))?;
    if !output.status.success() {
        return Err(format!(
            "git {} exited {:?}: {}",
            args.join(" "),
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim_end()
        ));
    }
    Ok(output.stdout)
}

/// Fails unless `args` run in `work` prints `with` under `vars` and
/// `without` with no extra variable: the command-scoped override is live.
fn override_is_live(
    fixture: &Fixture,
    vars: ActionEnvFn,
    args: &[&str],
    with: &str,
    without: &str,
) -> Result<(), String> {
    for (extra, expected) in [(vars(fixture), with), (Vec::new(), without)] {
        let printed = git_in_work_with(fixture, extra, args)?;
        if printed != format!("{expected}\n").as_bytes() {
            return Err(format!(
                "git {} printed {}, not {expected}",
                args.join(" "),
                printed.escape_ascii()
            ));
        }
    }
    Ok(())
}

/// origin's saved URL in `fixture`, as UTF-8 text.
fn origin_path(fixture: &Fixture) -> Result<String, String> {
    let path = fixture.root.join("remotes/origin.git");
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{} is not UTF-8", path.display()))
}

/// The action env `GIT_CONFIG_PARAMETERS='remote.origin.pushurl'='<other>'`,
/// what `git -c remote.origin.pushurl=<other>` writes.
fn one_off_push_url(fixture: &Fixture) -> Vec<(OsString, OsString)> {
    let other = fixture.root.join(OTHER_REMOTE);
    vec![var(
        "GIT_CONFIG_PARAMETERS",
        format!("'remote.origin.pushurl'='{}'", other.display()),
    )]
}

/// The action env setting `remote.origin.pushurl` to `<other>` through
/// `GIT_CONFIG_COUNT`.
fn config_count_push_url(fixture: &Fixture) -> Vec<(OsString, OsString)> {
    vec![
        var("GIT_CONFIG_COUNT", "1"),
        var("GIT_CONFIG_KEY_0", "remote.origin.pushurl"),
        var("GIT_CONFIG_VALUE_0", fixture.root.join(OTHER_REMOTE)),
    ]
}

/// The action env `GIT_CONFIG_PARAMETERS='wsx.pushRemote'='upstream'`.
fn one_off_push_remote(_: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("GIT_CONFIG_PARAMETERS", "'wsx.pushRemote'='upstream'")]
}

/// Fixture steps for `one_off_push_url_is_checked`: the develop checkout and
/// branches, `workspace_one_ahead`, `other_remote`, then a check that the
/// one-off push URL is live.
fn one_off_push_url_steps(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    workspace_one_ahead(fixture)?;
    other_remote(fixture)?;
    override_is_live(
        fixture,
        one_off_push_url,
        &["remote", "get-url", "--push", "origin"],
        &other_remote_path(fixture)?,
        &origin_path(fixture)?,
    )
}

/// Fixture steps for `config_count_push_url_is_checked`: as
/// `one_off_push_url_steps` with `local_hook`, the override carried by
/// `GIT_CONFIG_COUNT`.
fn config_count_push_url_steps(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    workspace_one_ahead(fixture)?;
    other_remote(fixture)?;
    local_hook(fixture)?;
    override_is_live(
        fixture,
        config_count_push_url,
        &["remote", "get-url", "--push", "origin"],
        &other_remote_path(fixture)?,
        &origin_path(fixture)?,
    )
}

/// Fixture steps for `one_off_push_remote_is_ignored`, in the fork layout:
/// the develop checkout, `workspace_one_ahead`, then a check that the
/// one-off `wsx.pushRemote` is live.
fn one_off_push_remote_steps(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    workspace_one_ahead(fixture)?;
    override_is_live(
        fixture,
        one_off_push_remote,
        &["config", "--get", "wsx.pushRemote"],
        "upstream",
        "origin",
    )
}

/// The fork layout: `develop` comes from `upstream`, the workspace branch is
/// pushed to `origin`, and `origin` holds no `develop`.
fn fork() -> RepoConfig {
    RepoConfig::devflow().with_remotes("upstream", "origin")
}

/// `workspace/dev` pushed from `work` to `remote` in a fixture of `config`
/// built by `steps`.
fn workspace_push(config: RepoConfig, steps: FixtureFn, remote: &str) -> Case {
    push_to(config, steps, "work", remote, "workspace/dev")
}

/// D-09 through a real push: `workspace/dev`, one commit ahead and
/// carrying `.planning`, pushed to `origin` with a one-off
/// `remote.origin.pushurl` naming another repository (`git -c`, carried as
/// `GIT_CONFIG_PARAMETERS`), is checked and refused (exit 1): git hands the
/// hook origin's name and the other URL, and the ref would land there.
/// Counterpart: the same push without the variable keeps the exemption
/// (exit 0). A guard comparing only the remote name passes the subject, and
/// so does one that reads the push URLs with command-scoped config kept,
/// since that read then answers the other repository.
fn one_off_push_url_is_checked() -> Scenario {
    let push = || workspace_push(RepoConfig::devflow(), one_off_push_url_steps, "origin");
    with_controls(
        Scenario::new(
            "one_off_push_url_is_checked",
            with_env(push(), one_off_push_url, 1).rust_stderr(WORKSPACE_REFUSAL_WSX),
        )
        .control(
            Role::Counterpart,
            rust_only(push(), 0).rust_stdout(WORKSPACE_EXEMPT_VERDICT),
        ),
    )
}

/// `one_off_push_url_is_checked` with the override carried by
/// `GIT_CONFIG_COUNT` and the hook in local config: refused (exit 1);
/// counterpart, the same push without it, exempt (exit 0).
fn config_count_push_url_is_checked() -> Scenario {
    let push = || workspace_push(RepoConfig::devflow(), config_count_push_url_steps, "origin");
    with_controls(
        Scenario::new(
            "config_count_push_url_is_checked",
            with_env(push(), config_count_push_url, 1).rust_stderr(WORKSPACE_REFUSAL_WSX),
        )
        .control(
            Role::Counterpart,
            rust_only(push(), 0).rust_stdout(WORKSPACE_EXEMPT_VERDICT),
        ),
    )
}

/// A one-off `wsx.pushRemote` cannot move the exemption: in the fork layout,
/// with `GIT_CONFIG_PARAMETERS='wsx.pushRemote'='upstream'`, `workspace/dev`
/// pushed to `upstream` is checked and refused (exit 1), and the same push
/// to `origin`, the saved push remote, keeps the exemption (exit 0). A guard
/// that read `wsx.pushRemote` with command-scoped config kept would exempt
/// the subject and check the counterpart, so each case fails one wrong
/// guard.
fn one_off_push_remote_is_ignored() -> Scenario {
    let push = |remote| workspace_push(fork(), one_off_push_remote_steps, remote);
    with_controls(
        Scenario::new(
            "one_off_push_remote_is_ignored",
            with_env(push("upstream"), one_off_push_remote, 1).rust_stderr(WORKSPACE_REFUSAL_WSX),
        )
        .control(
            Role::Counterpart,
            with_env(push("origin"), one_off_push_remote, 0).rust_stdout(WORKSPACE_EXEMPT_VERDICT),
        ),
    )
}

// ----------------------------------------- grafts and shallow history (D-06)

/// Why the history cases have no oracle side.
const HISTORY_NO_ORACLE: &str = "devflow's pre-push hook reads no wsx.sourceBranch, and the \
     adversarial review measured its range read letting the hidden commit through under the same \
     graft";

/// `case`, which the oracle cannot run, expecting exit `exit`.
fn history_case(case: Case, exit: i32) -> Case {
    case.expect(verdict(exit))
        .oracle(OracleSide::NotImplemented {
            why: HISTORY_NO_ORACLE,
        })
}

/// What wsx prints refusing a push from a repository with grafts.
const GRAFTS_REFUSAL_WSX: &[u8] = b"refusing to check a push from a repository with grafts";

/// What wsx prints refusing a push from a shallow repository.
const SHALLOW_REFUSAL_WSX: &[u8] = b"refusing to check a push from a shallow repository";

/// What wsx prints refusing `feature/pr` for the `.planning/secret.md` a
/// commit in its range added and removed.
const SECRET_IN_RANGE_WSX: &[u8] = b"wsx pre-push: refs/heads/feature/pr would carry personal \
      paths:\n  .planning/secret.md (touched by commit ";

/// wsx's verdict when every update is a delete or the exempt workspace
/// branch.
const NOTHING_CHECKED: &[u8] = b"wsx pre-push: no personal path in 0 checked refs";

/// The guard run from `checkout` for one push to `origin` of `local_ref`
/// (empty for a delete) to `remote_ref`, in the devflow layout after
/// `steps`.
fn push_ref(steps: FixtureFn, checkout: &str, local_ref: &str, remote_ref: &str) -> Case {
    Case::new(
        RepoConfig::devflow(),
        steps,
        Action::PrePush {
            checkout: checkout.to_owned(),
            remote: "origin".to_owned(),
            updates: vec![PushUpdate {
                local_ref: local_ref.to_owned(),
                remote_ref: remote_ref.to_owned(),
            }],
        },
    )
}

/// The bytes of `git <args>` in `checkout` as one trimmed line.
fn git_line(fixture: &Fixture, checkout: &str, args: &[&str]) -> Result<String, String> {
    let stdout = fixture.git_ok(checkout, args)?;
    String::from_utf8(stdout)
        .map(|text| text.trim_end().to_owned())
        .map_err(|err| format!("git {} printed no UTF-8: {err}", args.join(" ")))
}

/// Fails unless `git <args>` in `checkout` prints `expected` and a newline.
fn expect_line(
    fixture: &Fixture,
    checkout: &str,
    args: &[&str],
    expected: &str,
) -> Result<(), String> {
    let printed = git_line(fixture, checkout, args)?;
    if printed == expected {
        Ok(())
    } else {
        Err(format!(
            "git {} printed {printed:?}, not {expected:?}",
            args.join(" ")
        ))
    }
}

/// Fixture steps: the develop checkout and `branch` from `develop` there:
/// commit B adding `.planning/secret.md`, commit C removing it and adding
/// `src/c.txt`; pushed to `origin` with a plain git push (no hook runs in
/// the fixture). Returns the ids of B and C.
fn secret_branch(fixture: &mut Fixture, branch: &str) -> Result<(String, String), String> {
    develop_checkout(fixture)?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "-b", branch])?;
    fixture.write(DEVELOP_CHECKOUT, b".planning/secret.md", b"secret\n")?;
    fixture.commit(DEVELOP_CHECKOUT, b"feat: add secret\n")?;
    let b = git_line(fixture, DEVELOP_CHECKOUT, &["rev-parse", "HEAD"])?;
    fixture.remove(DEVELOP_CHECKOUT, b".planning/secret.md")?;
    fixture.write(DEVELOP_CHECKOUT, b"src/c.txt", b"c\n")?;
    fixture.commit(DEVELOP_CHECKOUT, b"feat: remove secret, add c\n")?;
    let c = git_line(fixture, DEVELOP_CHECKOUT, &["rev-parse", "HEAD"])?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "develop"])?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["push", "--quiet", "origin", branch])?;
    Ok((b, c))
}

/// Fixture steps: `secret_branch` for `feature/graft`, then the graft line
/// `<C> <develop tip>` written to `path` (relative to the scenario root),
/// which hides B. Fails unless `git cat-file -p feature/graft` names B as
/// its parent, the real commit a push sends.
fn graft_into(fixture: &mut Fixture, path: &str) -> Result<(), String> {
    let (b, c) = secret_branch(fixture, "feature/graft")?;
    let develop = git_line(fixture, "work", &["rev-parse", "refs/heads/develop"])?;
    let file = fixture.root.join(path);
    std::fs::write(&file, format!("{c} {develop}\n"))
        .map_err(|err| format!("write {}: {err}", file.display()))?;
    let commit = fixture.git_ok("work", ["cat-file", "-p", "feature/graft"])?;
    if !commit
        .split(|byte| *byte == b'\n')
        .any(|line| line == format!("parent {b}").as_bytes())
    {
        return Err(format!(
            "feature/graft's commit does not name {b} as its parent: {}",
            commit.escape_ascii()
        ));
    }
    Ok(())
}

/// Fixture steps: `graft_into` `work/.git/info/grafts`, the common dir's
/// graft file. Fails unless `git rev-list --count
/// refs/heads/develop..feature/graft` then prints 1: the graft is live.
fn grafted_branch(fixture: &mut Fixture) -> Result<(), String> {
    graft_into(fixture, "work/.git/info/grafts")?;
    expect_line(
        fixture,
        "work",
        &["rev-list", "--count", "refs/heads/develop..feature/graft"],
        "1",
    )
}

/// The graft file `GIT_GRAFT_FILE` names in `graft_file_branch`.
const NAMED_GRAFTS: &str = "grafts";

/// The count `git rev-list --count refs/heads/develop..feature/graft`
/// prints in `work` with `vars` set on that child alone.
fn graft_count_with(fixture: &Fixture, vars: Vec<(OsString, OsString)>) -> Result<String, String> {
    let stdout = git_in_work_with(
        fixture,
        vars,
        &["rev-list", "--count", "refs/heads/develop..feature/graft"],
    )?;
    Ok(String::from_utf8_lossy(&stdout).trim_end().to_owned())
}

/// The action env `GIT_GRAFT_FILE=<root>/grafts`.
fn named_graft_file(fixture: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("GIT_GRAFT_FILE", fixture.root.join(NAMED_GRAFTS))]
}

/// The action env `GIT_GRAFT_FILE=` (empty), under which git reads no
/// grafts at all.
fn empty_graft_file(_: &Fixture) -> Vec<(OsString, OsString)> {
    vec![var("GIT_GRAFT_FILE", "")]
}

/// Fixture steps: `graft_into` `<root>/grafts`, with no `info/grafts`.
/// Fails unless the rev-list count is 1 with `GIT_GRAFT_FILE` naming that
/// file on the child.
fn graft_file_branch(fixture: &mut Fixture) -> Result<(), String> {
    graft_into(fixture, NAMED_GRAFTS)?;
    let count = graft_count_with(fixture, named_graft_file(fixture))?;
    if count != "1" {
        return Err(format!(
            "under GIT_GRAFT_FILE the range counts {count}, not 1"
        ));
    }
    Ok(())
}

/// Fixture steps: `grafted_branch`, then `unset_source_branch`.
fn grafted_unconfigured(fixture: &mut Fixture) -> Result<(), String> {
    grafted_branch(fixture)?;
    unset_source_branch(fixture)
}

/// Fixture steps: `grafted_branch`. Fails unless the rev-list count is 2
/// with `GIT_GRAFT_FILE` empty on the child: git then reads no grafts.
fn grafted_under_an_empty_variable(fixture: &mut Fixture) -> Result<(), String> {
    grafted_branch(fixture)?;
    let count = graft_count_with(fixture, empty_graft_file(fixture))?;
    if count != "2" {
        return Err(format!(
            "under an empty GIT_GRAFT_FILE the range counts {count}, not 2"
        ));
    }
    Ok(())
}

/// A push of `feature/graft` to the new ref `refs/heads/feature/pr` from
/// the develop checkout, after `steps`.
fn graft_push(steps: FixtureFn) -> Case {
    push_ref(
        steps,
        DEVELOP_CHECKOUT,
        "refs/heads/feature/graft",
        "refs/heads/feature/pr",
    )
}

/// D-06 as amended: a graft hides B, which adds `.planning/secret.md`, from
/// the range git would list, while the pushed ref still carries it, so in a
/// configured repository a push of `feature/graft` to `feature/pr`
/// refuses (exit 5, kind `grafts_present`). Counterparts: the same graft
/// named by `GIT_GRAFT_FILE` refuses the same way; in an unconfigured
/// repository the push passes (exit 0, the not-configured verdict); and
/// with `GIT_GRAFT_FILE` empty, under which git reads no grafts, the push
/// is judged through its range and refused for the secret (exit 1), not for
/// grafts.
fn grafts_refused() -> Scenario {
    with_controls(
        Scenario::new(
            "grafts_refused",
            history_case(graft_push(grafted_branch), 5).rust_stderr(GRAFTS_REFUSAL_WSX),
        )
        .control(
            Role::Counterpart,
            history_case(
                graft_push(graft_file_branch).action_env(named_graft_file),
                5,
            )
            .rust_stderr(GRAFTS_REFUSAL_WSX),
        )
        .control(
            Role::Counterpart,
            history_case(graft_push(grafted_unconfigured), 0).rust_stdout(NOT_CONFIGURED),
        )
        .control(
            Role::Counterpart,
            history_case(
                graft_push(grafted_under_an_empty_variable).action_env(empty_graft_file),
                1,
            )
            .rust_stderr(SECRET_IN_RANGE_WSX),
        ),
    )
}

/// D-06 scope, D-10: a delete reads no range, so in a grafted repository the
/// delete of `feature/graft` on `origin` passes (exit 0) with the verdict
/// on stdout. A guard that checked grafts before stdin exits 5 here.
fn grafted_repo_passes_a_delete() -> Scenario {
    with_controls(Scenario::new(
        "grafted_repo_passes_a_delete",
        history_case(
            push_ref(
                grafted_branch,
                DEVELOP_CHECKOUT,
                "",
                "refs/heads/feature/graft",
            ),
            0,
        )
        .rust_stdout(NOTHING_CHECKED),
    ))
}

/// Fixture steps: `grafted_branch`, then `workspace_one_ahead`.
fn grafted_workspace_ahead(fixture: &mut Fixture) -> Result<(), String> {
    grafted_branch(fixture)?;
    workspace_one_ahead(fixture)
}

/// D-06 scope, D-09: the workspace branch pushed to its push remote reads no
/// range, so in a grafted repository `workspace/dev`, one commit ahead,
/// pushed from `work` to `origin` passes (exit 0) with the verdict on
/// stdout. A guard that checked grafts before stdin exits 5 here.
fn grafted_repo_passes_the_workspace_branch() -> Scenario {
    with_controls(Scenario::new(
        "grafted_repo_passes_the_workspace_branch",
        history_case(
            push_ref(
                grafted_workspace_ahead,
                "work",
                "refs/heads/workspace/dev",
                "refs/heads/workspace/dev",
            ),
            0,
        )
        .rust_stdout(NOTHING_CHECKED),
    ))
}

/// The depth-1 clone `shallow_clone` makes, beside `work`.
const SHALLOW: &str = "shallow";

/// Fixture steps: `secret_branch` for `feature/deep`; then a
/// `git clone --depth 1 --no-single-branch` of `origin` over `file://` at
/// `<root>/shallow`, configured for wsx as `Fixture::build` configures
/// `work`, with `feature/deep` at `origin`'s and `workspace/dev` checked
/// out from `origin/workspace/dev` and one commit ahead of it. Fails unless
/// the clone is shallow, its `feature/deep ^origin/develop` lists 1 commit
/// and its workspace branch is 1 ahead, while `work`, the full clone, lists
/// 2 for the same range: the depth hides B.
fn shallow_clone(fixture: &mut Fixture) -> Result<(), String> {
    secret_branch(fixture, "feature/deep")?;
    let origin = fixture.root.join("remotes/origin.git");
    let url = format!("file://{}", origin.display());
    fixture.git_ok(
        ".",
        [
            "clone",
            "--quiet",
            "--depth",
            "1",
            "--no-single-branch",
            url.as_str(),
            SHALLOW,
        ],
    )?;
    for (key, value) in [
        ("wsx.sourceBranch", "workspace/dev"),
        ("wsx.baseRef", "develop"),
        ("wsx.baseRemote", "origin"),
        ("wsx.pushRemote", "origin"),
        ("commit.gpgsign", "false"),
    ] {
        fixture.git_ok(SHALLOW, ["config", "--local", key, value])?;
    }
    fixture.git_ok(
        SHALLOW,
        [
            "update-ref",
            "refs/heads/feature/deep",
            "refs/remotes/origin/feature/deep",
        ],
    )?;
    fixture.git_ok(
        SHALLOW,
        [
            "checkout",
            "--quiet",
            "-B",
            "workspace/dev",
            "origin/workspace/dev",
        ],
    )?;
    fixture.write(SHALLOW, b".planning/ahead.md", b"ahead\n")?;
    fixture.commit(SHALLOW, b"chore(ws): add ahead.md\n")?;
    expect_line(
        fixture,
        SHALLOW,
        &["rev-parse", "--is-shallow-repository"],
        "true",
    )?;
    let deep = ["rev-list", "--count", "feature/deep", "^origin/develop"];
    expect_line(fixture, SHALLOW, &deep, "1")?;
    expect_line(
        fixture,
        SHALLOW,
        &["rev-list", "--count", "origin/workspace/dev..workspace/dev"],
        "1",
    )?;
    expect_line(fixture, "work", &deep, "2")
}

/// D-06 as amended: a depth-1 clone stops the range at its boundary, so
/// `feature/deep`'s B, which adds `.planning/secret.md`, is never listed
/// while the pushed ref still carries it: from the clone, a push of
/// `feature/deep` to the new ref `feature/pr` refuses (exit 5, kind
/// `shallow_repository`). Counterparts: the same push from the develop
/// checkout of `work`, the full clone, is refused through its range, exit
/// 1 for the secret, so the depth, not the content, decides the subject;
/// from the clone, the delete of `feature/deep` on `origin` and
/// `workspace/dev` pushed to `origin`, the push remote, each pass with exit
/// 0, since neither reads a range.
fn shallow_refused() -> Scenario {
    let deep_to_pr = |checkout| {
        push_ref(
            shallow_clone,
            checkout,
            "refs/heads/feature/deep",
            "refs/heads/feature/pr",
        )
    };
    with_controls(
        Scenario::new(
            "shallow_refused",
            history_case(deep_to_pr(SHALLOW), 5).rust_stderr(SHALLOW_REFUSAL_WSX),
        )
        .control(
            Role::Counterpart,
            history_case(deep_to_pr(DEVELOP_CHECKOUT), 1).rust_stderr(SECRET_IN_RANGE_WSX),
        )
        .control(
            Role::Counterpart,
            history_case(
                push_ref(shallow_clone, SHALLOW, "", "refs/heads/feature/deep"),
                0,
            )
            .rust_stdout(NOTHING_CHECKED),
        )
        .control(
            Role::Counterpart,
            history_case(
                push_ref(
                    shallow_clone,
                    SHALLOW,
                    "refs/heads/workspace/dev",
                    "refs/heads/workspace/dev",
                ),
                0,
            )
            .rust_stdout(NOTHING_CHECKED),
        ),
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
    one_off_push_url_is_checked: rust_only, rust_enabled;
    config_count_push_url_is_checked: rust_only, rust_enabled;
    one_off_push_remote_is_ignored: rust_only, rust_enabled;
    grafts_refused: rust_only, rust_enabled;
    grafted_repo_passes_a_delete: rust_only, rust_enabled;
    grafted_repo_passes_the_workspace_branch: rust_only, rust_enabled;
    shallow_refused: rust_only, rust_enabled;
}
