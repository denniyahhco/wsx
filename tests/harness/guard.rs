//! Pre-push guard scenarios (plans 02-07 and 02-10).
//!
//! Each scenario feeds the guard the pushes git would hand a pre-push hook
//! and states whether the push must be refused, with the repository left
//! untouched either way. Every scenario carries a known-positive control the
//! guard must refuse and a clean control it must pass (HARN-05), run on the
//! same side as its subject, so a push recorded as allowed was allowed by a
//! guard shown alive in the same run.
//!
//! Fixture rules: feature branches are made from `develop` in the integration
//! checkout `work/.worktrees/develop`, never from `workspace/dev` (GUARD-01
//! (a) refuses a pushed tip whose tree carries a personal path, so a branch
//! made from the workspace branch is refused whatever its own commits do).
//! Every push except a push of the workspace branch runs from that checkout,
//! which carries no `.workspace-divergence`, so the hook's divergence-check
//! tail stays out of the policy result. New refs carry the all-zero remote sha
//! through `Action::push_input`.
//!
//! The Rust side runs a real `git push --dry-run` through a config-based
//! pre-push hook, so wsx reads what git hands a hook (`rust::run`).
//!
//! Isolation: every scenario builds its fixture in its own
//! `harness-guard-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the hermetic
//! environment.

use std::ffi::OsStr;
use std::process::Stdio;

use crate::action::{Action, PushInput, PushUpdate};
use crate::env::{ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{ACTION_TIME, Fixture, RepoConfig, WORK, dated};
use crate::oracle::{ActionRun, spawn_and_wait};
use crate::outcome::{FilesExpect, Outcome, RefsExpect};
use crate::scenario::{Case, CaseKind, Class, FixtureFn, OracleSide, Role, Scenario};

/// A checkout of the integration branch, beside the workspace checkout.
const DEVELOP_CHECKOUT: &str = "work/.worktrees/develop";

/// A file path and its content, both bytes.
type File = (&'static [u8], &'static [u8]);

/// Fixture step: a checkout of `develop` at `work/.worktrees/develop`.
fn develop_checkout(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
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
/// one commit writing `files`; the checkout is left on `develop`.
fn branch_from_develop(fixture: &mut Fixture, branch: &str, files: &[File]) -> Result<(), String> {
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "-b", branch])?;
    for (path, content) in files {
        fixture.write(DEVELOP_CHECKOUT, path, content)?;
    }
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
    branch_from_develop(fixture, "feature/clean", &[(b"src/clean.txt", b"clean\n")])?;
    branch_from_develop(fixture, "feature/leak", &[(b".planning/x.md", b"x\n")])
}

/// The guard run from `checkout` for a push of local `branch` to the same
/// branch on `origin`, in a fixture of `config` built by `steps`.
fn push(config: RepoConfig, steps: FixtureFn, checkout: &str, branch: &str) -> Case {
    push_to(config, steps, checkout, "origin", branch)
}

/// `push` to `remote` instead of `origin`.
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

/// The guard run from `checkout` for one push to `origin` of every
/// `(local ref, remote ref)` in `updates`, in order, in a fixture of
/// `config` built by `steps`.
fn push_refs(
    config: RepoConfig,
    steps: FixtureFn,
    checkout: &str,
    updates: &[(&str, &str)],
) -> Case {
    Case::new(
        config,
        steps,
        Action::PrePush {
            checkout: checkout.to_owned(),
            remote: "origin".to_owned(),
            updates: updates
                .iter()
                .map(|(local_ref, remote_ref)| PushUpdate {
                    local_ref: (*local_ref).to_owned(),
                    remote_ref: (*remote_ref).to_owned(),
                })
                .collect(),
        },
    )
}

/// `push` in the devflow layout, after `branches_from_develop`.
fn push_from(checkout: &str, branch: &str) -> Case {
    push(
        RepoConfig::devflow(),
        branches_from_develop,
        checkout,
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

/// The known-positive control every guard scenario carries (HARN-05):
/// `feature/leak`, whose one commit adds `.planning/x.md`, pushed as a new
/// ref from the develop checkout. Both devflow and wsx refuse it (GUARD-01).
fn known_positive() -> Case {
    push_from(DEVELOP_CHECKOUT, "feature/leak")
        .expect(verdict(1))
        .oracle_stderr(LEAK_REFUSAL)
        .rust_stderr(LEAK_REFUSAL_WSX)
}

/// What wsx prints refusing `feature/leak` for `.planning/x.md`.
const LEAK_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/leak would carry personal paths:\n  \
      .planning/x.md (in the pushed tip's tree)\n";

/// What the oracle prints refusing `feature/leak` for `.planning/x.md`.
const LEAK_REFUSAL: &[u8] =
    b"pre-push: REFUSING to push personal/agent artifacts to 'refs/heads/feature/leak':\n  \
      .planning/x.md\n";

/// The clean control every guard scenario carries (HARN-05):
/// `feature/clean`, whose one commit touches only `src/clean.txt`, pushed as
/// a new ref from the develop checkout. Both devflow and wsx pass it
/// (GUARD-01).
fn clean_control() -> Case {
    push_from(DEVELOP_CHECKOUT, "feature/clean").expect(verdict(0))
}

/// `scenario` with the module's shared known-positive and clean controls.
fn with_controls(scenario: Scenario) -> Scenario {
    scenario
        .control(Role::KnownPositive, known_positive())
        .control(Role::Clean, clean_control())
}

/// A case whose oracle run was recorded with exit `oracle_exit`, the
/// repository untouched, where wsx is expected to exit `expected_exit`.
fn fixed(case: Case, expected_exit: i32, oracle_exit: i32, defect: &'static str) -> Case {
    case.expect(verdict(expected_exit))
        .class(Class::Fixed { defect })
        .oracle(OracleSide::Recorded(verdict(oracle_exit)))
}

/// The oracle's self-test for the pre-push hook (HARN-01), a guard with both
/// controls (HARN-05), each case driven the way git drives the hook (remote
/// name and URL as arguments, ref lines on stdin). The subject pushes
/// `feature/clean` as a new ref from the `develop` checkout: its commits touch
/// only `src/`, so the push passes (GUARD-01). The known-positive control
/// pushes `feature/leak`, whose commit adds `.planning/x.md`, and must be
/// refused. The clean control pushes `workspace/dev` from the workspace
/// checkout, where the remote already holds that commit: the personal-path
/// policy skips a workspace branch, and the divergence check the hook runs in
/// a checkout carrying `.workspace-divergence` passes.
fn self_test() -> Scenario {
    Scenario::new(
        "self_test",
        push_from(DEVELOP_CHECKOUT, "feature/clean").expect(verdict(0)),
    )
    .control(Role::KnownPositive, known_positive())
    .control(
        Role::Clean,
        push_from(WORK, "workspace/dev").expect(verdict(0)),
    )
}

/// Fixture step: `workspace/dev` in `work` gains a commit adding
/// `.planning/ahead.md`, so it is one commit ahead of
/// `origin/workspace/dev` and git hands the hook a non-empty ref line for a
/// push of it. Fails unless `git rev-list --count` then prints 1.
fn workspace_one_ahead(fixture: &mut Fixture) -> Result<(), String> {
    fixture.write(WORK, b".planning/ahead.md", b"ahead\n")?;
    fixture.git_ok(WORK, ["add", "--", ".planning/ahead.md"])?;
    fixture.git_tick(WORK, ["commit", "--quiet", "-m", "chore(ws): add ahead.md"])?;
    let count = fixture.git_ok(
        WORK,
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

/// D-09 through a real push: `workspace/dev`, one commit ahead of
/// `origin/workspace/dev` with a commit adding `.planning/ahead.md`, pushed
/// from `work` to `origin`, the devflow layout's base and push remote,
/// passes (exit 0). git hands the hook the ref line, so a guard without the
/// workspace-branch exemption refuses it: the pushed tip's tree carries
/// `.planning`.
fn workspace_branch_ahead_is_exempt() -> Scenario {
    with_controls(Scenario::new(
        "workspace_branch_ahead_is_exempt",
        push(
            RepoConfig::devflow(),
            workspace_one_ahead,
            WORK,
            "workspace/dev",
        )
        .expect(verdict(0)),
    ))
}

// ------------------------------------------------- quoted personal names

/// The oracle's defect behind every quoted-name scenario.
const QUOTED_NAME_DEFECT: &str = "git log --name-only C-quotes a path holding a newline, a \
     non-ASCII or a non-UTF-8 byte (\".planning/...\"), so the hook's ^\\.planning match misses \
     the quoted name and the push is allowed";

/// Fixture steps: the develop checkout and `feature/names`, whose one commit
/// adds `src/n.txt` and the personal file `personal` (a path under
/// `.planning`, written from raw bytes).
fn names_branch(fixture: &mut Fixture, personal: &'static [u8]) -> Result<(), String> {
    develop_checkout(fixture)?;
    branch_from_develop(
        fixture,
        "feature/names",
        &[(b"src/n.txt", b"n\n"), (personal, b"personal\n")],
    )
}

/// A push of `feature/names` as a new ref from the develop checkout, after
/// `steps` built it: GUARD-02 reads path names NUL-separated and as raw
/// bytes, so wsx refuses it (exit 1) with the repository untouched.
fn quoted_name_case(steps: FixtureFn, oracle_exit: i32, refusal: &'static [u8]) -> Case {
    fixed(
        push(
            RepoConfig::devflow(),
            steps,
            DEVELOP_CHECKOUT,
            "feature/names",
        ),
        1,
        oracle_exit,
        QUOTED_NAME_DEFECT,
    )
    .rust_stderr(refusal)
}

/// HARN-06 path names, GUARD-02: a branch adding `.planning/é.md` (the bytes
/// `0xC3 0xA9`) beside `src/n.txt`, pushed as a new ref. wsx refuses it.
/// The oracle was recorded allowing it (exit 0): `git log --name-only` prints
/// `".planning/\303\251.md"`, which its prefix match misses.
fn quoted_non_ascii_name() -> Scenario {
    let steps: FixtureFn = |fixture| names_branch(fixture, b".planning/\xC3\xA9.md");
    with_controls(Scenario::new(
        "quoted_non_ascii_name",
        quoted_name_case(steps, 0, NON_ASCII_REFUSAL_WSX),
    ))
    .harn06(CaseKind::PathNames)
}

/// HARN-06 path names, GUARD-02: a branch adding `.planning/a<newline>b.md`
/// beside `src/n.txt`, pushed as a new ref. wsx refuses it. The oracle was
/// recorded allowing it (exit 0): `git log --name-only` prints
/// `".planning/a\nb.md"`, which its prefix match misses.
fn quoted_newline_name() -> Scenario {
    let steps: FixtureFn = |fixture| names_branch(fixture, b".planning/a\nb.md");
    with_controls(Scenario::new(
        "quoted_newline_name",
        quoted_name_case(steps, 0, NEWLINE_REFUSAL_WSX),
    ))
    .harn06(CaseKind::PathNames)
}

/// HARN-06 path names, GUARD-02: a branch adding `.planning/<0xFF>.md` (not
/// UTF-8) beside `src/n.txt`, pushed as a new ref. wsx refuses it. The oracle
/// was recorded allowing it (exit 0): `git log --name-only` prints
/// `".planning/\377.md"`, which its prefix match misses.
fn quoted_non_utf8_name() -> Scenario {
    let steps: FixtureFn = |fixture| names_branch(fixture, b".planning/\xFF.md");
    with_controls(Scenario::new(
        "quoted_non_utf8_name",
        quoted_name_case(steps, 0, NON_UTF8_REFUSAL_WSX),
    ))
    .harn06(CaseKind::PathNames)
}

/// What wsx prints refusing `feature/names` for `.planning/é.md`, C-quoted.
const NON_ASCII_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/names would carry personal paths:\n  \
      \".planning/\\303\\251.md\" (in the pushed tip's tree)\n";

/// What wsx prints refusing `feature/names` for `.planning/a<newline>b.md`,
/// C-quoted.
const NEWLINE_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/names would carry personal paths:\n  \
      \".planning/a\\nb.md\" (in the pushed tip's tree)\n";

/// What wsx prints refusing `feature/names` for `.planning/<0xFF>.md`,
/// C-quoted.
const NON_UTF8_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/names would carry personal paths:\n  \
      \".planning/\\377.md\" (in the pushed tip's tree)\n";

// ------------------------------------- range, ref-pattern, merge and prefix

/// The oracle's defect behind `unlisted_branch_pattern`.
const UNLISTED_PATTERN_DEFECT: &str = "the hook checks only refs matching its listed branch \
     patterns (develop, main, feature/*, fix/*, chore/*, release/*), so a push to \
     refs/heads/wip/y is not checked";

/// The oracle's defect behind `new_branch_without_own_commits`.
const EMPTY_RANGE_DEFECT: &str = "the hook checks only the commits a new ref adds beyond \
     --remotes=origin and never the pushed tip's tree, so a branch with no commit of its own \
     gives an empty range";

/// The oracle's defect behind `merge_resolution_adds_personal_file`.
const MERGE_RESOLUTION_DEFECT: &str = "git log --name-only lists no file for a merge commit, \
     so a personal file added in a merge's conflict resolution is never seen, and the pushed \
     tip's tree is not checked";

/// The oracle's defect behind `name_prefix_is_not_personal`.
const NAME_PREFIX_DEFECT: &str = "the hook's personal-path regex ^(...|\\.planning|...) has \
     no path boundary, so it refuses .planningX/z.md as if it were under .planning";

/// Fixture steps: the develop checkout and `wip/y`, made from `develop`, whose
/// one commit adds `.planning/y.md`.
fn unlisted_branch(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    branch_from_develop(fixture, "wip/y", &[(b".planning/y.md", b"y\n")])
}

/// GUARD-01: every updated ref other than the workspace branch is checked, so
/// wsx refuses a push of `.planning/y.md` to `refs/heads/wip/y` (exit 1).
fn unlisted_branch_pattern() -> Scenario {
    with_controls(Scenario::new(
        "unlisted_branch_pattern",
        fixed(
            push(
                RepoConfig::devflow(),
                unlisted_branch,
                DEVELOP_CHECKOUT,
                "wip/y",
            ),
            1,
            0,
            UNLISTED_PATTERN_DEFECT,
        )
        .rust_stderr(UNLISTED_REFUSAL_WSX),
    ))
}

/// What wsx prints refusing `wip/y` for `.planning/y.md`.
const UNLISTED_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/wip/y would carry personal paths:\n  \
      .planning/y.md (in the pushed tip's tree)\n";

/// Fixture steps: the develop checkout and `feature/noown`, a new branch at
/// the `workspace/dev` tip: no commit of its own, and a tree carrying
/// `.planning`.
fn branch_at_workspace_tip(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["branch", "feature/noown", "refs/heads/workspace/dev"],
    )?;
    Ok(())
}

/// GUARD-01 (a), the pushed tip's tree carries no personal path: wsx refuses
/// a new `feature/noown` at the workspace tip (exit 1), although the branch
/// has no commit of its own.
fn new_branch_without_own_commits() -> Scenario {
    with_controls(Scenario::new(
        "new_branch_without_own_commits",
        fixed(
            push(
                RepoConfig::devflow(),
                branch_at_workspace_tip,
                DEVELOP_CHECKOUT,
                "feature/noown",
            ),
            1,
            0,
            EMPTY_RANGE_DEFECT,
        )
        .rust_stderr(b"wsx pre-push: refs/heads/feature/noown would carry personal paths:\n"),
    ))
}

/// Fixture steps: `feature/merge` from `develop` commits `feat: change a`
/// (`src/a.txt` = `mine`); `origin/develop` gains a commit setting
/// `src/a.txt` to `theirs` and is fetched; merging `origin/develop` into
/// `feature/merge` conflicts on `src/a.txt`, which is resolved to `merged`,
/// and the merge commit also adds `.planning/STATE.md`. The checkout is left
/// on `develop`.
fn merge_adding_personal_file(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["checkout", "--quiet", "-b", "feature/merge"],
    )?;
    fixture.write(DEVELOP_CHECKOUT, b"src/a.txt", b"mine\n")?;
    fixture.commit(DEVELOP_CHECKOUT, b"feat: change a\n")?;
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, b"src/a.txt", b"theirs\n")?;
        fixture.commit(clone, b"feat: change a upstream\n")
    })?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["fetch", "--quiet", "origin"])?;
    let merge = fixture.git(
        DEVELOP_CHECKOUT,
        ["merge", "--quiet", "--no-commit", "origin/develop"],
    )?;
    if merge.status.code() != Some(1) {
        return Err(format!(
            "merging origin/develop into feature/merge exited {:?}, not 1 with a conflict",
            merge.status.code()
        ));
    }
    fixture.write(DEVELOP_CHECKOUT, b"src/a.txt", b"merged\n")?;
    fixture.write(DEVELOP_CHECKOUT, b".planning/STATE.md", b"# State\n")?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["add", "--all"])?;
    fixture.git_tick(DEVELOP_CHECKOUT, ["commit", "--quiet", "--no-edit"])?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "develop"])?;
    Ok(())
}

/// HARN-06 merges, GUARD-01 (a) and (b): merge commits are diffed against
/// their first parent and the pushed tip's tree is checked, so wsx refuses a
/// new `feature/merge` whose merge commit's conflict resolution adds
/// `.planning/STATE.md` (exit 1).
fn merge_resolution_adds_personal_file() -> Scenario {
    with_controls(Scenario::new(
        "merge_resolution_adds_personal_file",
        fixed(
            push(
                RepoConfig::devflow(),
                merge_adding_personal_file,
                DEVELOP_CHECKOUT,
                "feature/merge",
            ),
            1,
            0,
            MERGE_RESOLUTION_DEFECT,
        )
        .rust_stderr(MERGE_REFUSAL_WSX),
    ))
    .harn06(CaseKind::Merges)
}

/// What wsx prints refusing `feature/merge` for the `.planning/STATE.md` its
/// merge resolution adds.
const MERGE_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/merge would carry personal paths:\n  \
      .planning/STATE.md (in the pushed tip's tree)\n";

/// Fixture steps: the develop checkout and `feature/prefix`, made from
/// `develop`, whose one commit adds `.planningX/z.md`.
fn prefix_branch(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    branch_from_develop(fixture, "feature/prefix", &[(b".planningX/z.md", b"z\n")])
}

/// CONF-01: a personal path matches itself and what is under it, never a mere
/// name prefix, so wsx passes a new `feature/prefix` adding `.planningX/z.md`
/// (exit 0). Its adjacency: the known-positive control adds `.planning/x.md`,
/// one character away, and both devflow and wsx refuse that.
fn name_prefix_is_not_personal() -> Scenario {
    with_controls(Scenario::new(
        "name_prefix_is_not_personal",
        fixed(
            push(
                RepoConfig::devflow(),
                prefix_branch,
                DEVELOP_CHECKOUT,
                "feature/prefix",
            ),
            0,
            1,
            NAME_PREFIX_DEFECT,
        )
        .oracle_stderr(
            b"pre-push: REFUSING to push personal/agent artifacts to 'refs/heads/feature/prefix':\n  \
              .planningX/z.md\n",
        ),
    ))
}

// ------------------------------------------- hook installs, ref lists, trees

/// Fixture steps: `branches_from_develop`, then the guard's hook installed in
/// `work`'s local config, as Phase 11 will write it, so the Rust adapter adds no
/// config of its own to the push.
fn hook_in_local_config(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    let command = crate::rust::hook_command(fixture)?;
    fixture.git_ok(
        WORK,
        [
            "config",
            "--local",
            "hook.wsxguard.command",
            command.as_str(),
        ],
    )?;
    fixture.git_ok(
        WORK,
        ["config", "--local", "hook.wsxguard.event", "pre-push"],
    )?;
    Ok(())
}

/// D-05 and research A4: a hook installed in local config runs the guard as
/// the `GIT_CONFIG_COUNT` form does, so `feature/leak` is refused (exit 1). The
/// oracle runs its hook script directly, ignoring git config, so its side is
/// the shared refusal.
fn local_config_hook_runs_the_guard() -> Scenario {
    with_controls(Scenario::new(
        "local_config_hook_runs_the_guard",
        push_from_steps(hook_in_local_config, "feature/leak")
            .expect(verdict(1))
            .oracle_stderr(LEAK_REFUSAL)
            .rust_stderr(LEAK_REFUSAL_WSX),
    ))
}

/// `push` in the devflow layout from the develop checkout, after `steps`.
fn push_from_steps(steps: FixtureFn, branch: &str) -> Case {
    push(RepoConfig::devflow(), steps, DEVELOP_CHECKOUT, branch)
}

/// Fixture steps: the develop checkout, then `workspace_one_ahead`.
fn develop_and_workspace_ahead(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    workspace_one_ahead(fixture)
}

/// The oracle's defect behind `workspace_branch_to_the_base_remote_is_checked`.
const WORKSPACE_ANY_REMOTE_DEFECT: &str = "the hook's policy skips the workspace branch whatever \
     the remote, so workspace/dev pushed to upstream, the base remote, is not checked: it printed \
     nothing and exited 0";

/// What wsx prints refusing the workspace branch pushed to the base remote.
const WORKSPACE_TO_BASE_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/workspace/dev would carry personal paths:\n";

/// D-09's destination, GUARD-01's fork clause: in the fork layout,
/// `workspace/dev`, one commit ahead and carrying `.planning/ahead.md`, pushed to
/// `upstream`, the base remote, is checked and refused (exit 1); the clean
/// control pushes the same ref to `origin`, the push remote, and passes (exit
/// 0). It pairs with `workspace_branch_ahead_is_exempt`: together they fail a
/// guard without the destination check and a guard without the exemption.
/// Both pushes run from the develop checkout, which carries no
/// `.workspace-divergence`, so the oracle's side is its branch policy: it
/// was recorded passing the subject (exit 0).
fn workspace_branch_to_the_base_remote_is_checked() -> Scenario {
    Scenario::new(
        "workspace_branch_to_the_base_remote_is_checked",
        fixed(
            push_to(
                fork(),
                develop_and_workspace_ahead,
                DEVELOP_CHECKOUT,
                "upstream",
                "workspace/dev",
            ),
            1,
            0,
            WORKSPACE_ANY_REMOTE_DEFECT,
        )
        .rust_stderr(WORKSPACE_TO_BASE_REFUSAL_WSX),
    )
    .control(
        Role::KnownPositive,
        push(
            fork(),
            branches_from_develop,
            DEVELOP_CHECKOUT,
            "feature/leak",
        )
        .expect(verdict(1))
        .oracle_stderr(LEAK_REFUSAL)
        .rust_stderr(LEAK_REFUSAL_WSX),
    )
    .control(
        Role::Clean,
        push_to(
            fork(),
            develop_and_workspace_ahead,
            DEVELOP_CHECKOUT,
            "origin",
            "workspace/dev",
        )
        .expect(verdict(0)),
    )
}

/// GUARD-01's full list and D-12 through a real push: one push of
/// `feature/clean` then `feature/leak` is refused (exit 1), and so is the same push
/// in the other order (counterpart). Both orders, because an adapter or a
/// guard that reads only the first line fails the subject and one that reads
/// only the last fails the counterpart.
fn two_refs_one_leaking_refuses() -> Scenario {
    let clean = ("refs/heads/feature/clean", "refs/heads/feature/clean");
    let leak = ("refs/heads/feature/leak", "refs/heads/feature/leak");
    let both = |updates: &[(&str, &str)]| {
        push_refs(
            RepoConfig::devflow(),
            branches_from_develop,
            DEVELOP_CHECKOUT,
            updates,
        )
        .expect(verdict(1))
        .oracle_stderr(LEAK_REFUSAL)
        .rust_stderr(LEAK_REFUSAL_WSX)
    };
    with_controls(
        Scenario::new("two_refs_one_leaking_refuses", both(&[clean, leak]))
            .control(Role::Counterpart, both(&[leak, clean])),
    )
}

/// Feeds `input` to `git <args>` in `checkout` and returns its stdout.
fn git_with_input(
    fixture: &Fixture,
    checkout: &str,
    args: &[&str],
    input: &[u8],
) -> Result<Vec<u8>, String> {
    let mut child = crate::env::command("git", &fixture.checkout(checkout), &fixture.env);
    child
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let run =
        crate::oracle::spawn_and_wait(child, Some(input), "git").map_err(|err| err.to_string())?;
    if run.exit != Some(0) {
        return Err(format!(
            "git {} exited {:?}: {}",
            args.join(" "),
            run.exit,
            String::from_utf8_lossy(&run.stderr).trim_end()
        ));
    }
    Ok(run.stdout)
}

/// `bytes` without trailing newlines, as text.
fn line(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes)
        .map(|text| text.trim_end().to_owned())
        .map_err(|err| format!("git printed no UTF-8: {err}"))
}

/// Fixture steps: the develop checkout and `feature/emptydir`, one commit on
/// `develop` whose root tree is develop's plus an empty tree named `.planning`,
/// built with `git mktree` (git's index cannot record an empty tree). Fails
/// unless `ls-tree -r -t` lists that tree and `ls-tree -r` lists nothing under it.
fn empty_planning_tree(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    let empty = line(git_with_input(fixture, DEVELOP_CHECKOUT, &["mktree"], b"")?)?;
    let mut root = fixture.git_ok(DEVELOP_CHECKOUT, ["ls-tree", "develop"])?;
    root.extend_from_slice(format!("040000 tree {empty}\t.planning\n").as_bytes());
    let tree = line(git_with_input(
        fixture,
        DEVELOP_CHECKOUT,
        &["mktree"],
        &root,
    )?)?;
    let commit = line(fixture.git_tick(
        DEVELOP_CHECKOUT,
        [
            "commit-tree",
            tree.as_str(),
            "-p",
            "develop",
            "-m",
            "feat: feature/emptydir",
        ],
    )?)?;
    fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["update-ref", "refs/heads/feature/emptydir", commit.as_str()],
    )?;
    let with_trees = fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["ls-tree", "-r", "-t", "feature/emptydir"],
    )?;
    let listed = format!("040000 tree {empty}\t.planning\n");
    if !with_trees
        .windows(listed.len())
        .any(|window| window == listed.as_bytes())
    {
        return Err(format!(
            "ls-tree -r -t feature/emptydir does not list the empty .planning tree: {}",
            with_trees.escape_ascii()
        ));
    }
    let files = fixture.git_ok(DEVELOP_CHECKOUT, ["ls-tree", "-r", "feature/emptydir"])?;
    if files
        .windows(b"\t.planning".len())
        .any(|window| window == b"\t.planning")
    {
        return Err(format!(
            "ls-tree -r feature/emptydir lists a path under .planning: {}",
            files.escape_ascii()
        ));
    }
    Ok(())
}

/// The oracle's defect behind `empty_personal_tree_is_refused`.
const EMPTY_TREE_DEFECT: &str = "the hook reads git log --name-only, which lists no path for an \
     empty tree, and never the pushed tip's tree, so an empty .planning tree is not seen: it \
     printed nothing and exited 0";

/// What wsx prints refusing `feature/emptydir` for its empty `.planning` tree.
const EMPTY_TREE_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/emptydir would carry personal paths:\n  \
      .planning (in the pushed tip's tree)\n";

/// GUARD-01 (a): a tree entry is judged when no other entry of the listing
/// lies under it, so a new `feature/emptydir` whose tip tree holds an empty
/// `.planning` tree is refused (exit 1). The oracle was recorded passing it
/// (exit 0).
fn empty_personal_tree_is_refused() -> Scenario {
    with_controls(Scenario::new(
        "empty_personal_tree_is_refused",
        fixed(
            push_from_steps(empty_planning_tree, "feature/emptydir"),
            1,
            0,
            EMPTY_TREE_DEFECT,
        )
        .rust_stderr(EMPTY_TREE_REFUSAL_WSX),
    ))
}

// ------------------------------------------------------ fork and no-GSD repos

/// The oracle's defect behind `fork_layout`'s clean control.
const FORK_TAIL_DEFECT: &str = "the hook's divergence-check tail hard-codes origin/develop, \
     which a fork (develop on upstream) lacks, so a workspace push from a checkout carrying \
     .workspace-divergence fails: base ref 'origin/develop' not found";

/// The oracle's defect behind `no_gsd_repo`'s counterpart.
const FIXED_LIST_DEFECT: &str = "the hook's personal-path list is fixed and agent-specific \
     (it includes .planning), so it refuses .planning/x.md in a repo that never declared it \
     personal";

/// The fork layout: `develop` comes from `upstream`, the workspace branch is
/// pushed to `origin`, and `origin` holds no `develop`.
fn fork() -> RepoConfig {
    RepoConfig::devflow().with_remotes("upstream", "origin")
}

/// Fixture steps: the develop checkout and `feature/pr`, made from `develop`
/// (which tracks `upstream/develop`), whose one commit adds `src/pr.txt`.
fn pr_branch(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    branch_from_develop(fixture, "feature/pr", &[(b"src/pr.txt", b"pr\n")])
}

/// HARN-06 fork layout, GUARD-01: the range is bounded by the remote ref's old
/// value and `<base-remote>/<integration>`, so a new `feature/pr` adding only
/// `src/pr.txt`, pushed to `origin` from the develop checkout, passes (exit
/// 0). Known-positive: a branch adding `.planning/x.md`, pushed the same way,
/// is refused (exit 1). Clean control: `workspace/dev` pushed from `work`,
/// where `origin` already holds it, passes (exit 0): GUARD-01 skips the
/// workspace branch. The oracle was recorded passing the subject and refusing
/// the known-positive, as wsx does, and refusing the clean control (exit 1):
/// its divergence-check tail runs in `work` against a hard-coded
/// `origin/develop`. Its range bound `--remotes=origin` does not over-scan
/// here, because `origin/workspace/dev` already contains `develop`'s commits.
fn fork_layout() -> Scenario {
    Scenario::new(
        "fork_layout",
        push(fork(), pr_branch, DEVELOP_CHECKOUT, "feature/pr").expect(verdict(0)),
    )
    .control(
        Role::KnownPositive,
        push(
            fork(),
            branches_from_develop,
            DEVELOP_CHECKOUT,
            "feature/leak",
        )
        .expect(verdict(1))
        .oracle_stderr(LEAK_REFUSAL)
        .rust_stderr(LEAK_REFUSAL_WSX),
    )
    .control(
        Role::Clean,
        fixed(
            push(fork(), develop_checkout, WORK, "workspace/dev"),
            0,
            1,
            FORK_TAIL_DEFECT,
        )
        .oracle_stderr(b"check-workspace-divergence: base ref 'origin/develop' not found.\n"),
    )
    .harn06(CaseKind::ForkLayout)
}

/// HARN-06 no-GSD repo, IF-02: in a repo with no GSD, devflow or agent files
/// (its `.wsx.conf` declares only `notes`), the guard run from `work` for
/// `workspace/dev`, which `origin` already holds, passes (exit 0) with the
/// repository untouched: GUARD-01 skips the workspace branch. Counterpart: in
/// the same repo, `feature/leak` adding `.planning/x.md`, pushed as a new ref
/// from the develop checkout, also passes (exit 0): `.planning` is personal
/// only where it is declared (CONF-02), and this repo does not declare it.
/// The known-positive and clean controls are the module's shared ones, in
/// devflow's layout, showing the hook alive in the same run. The oracle was
/// recorded passing the subject, as wsx does (`work` carries no
/// `.workspace-divergence`, so its tail does not run), and refusing the
/// counterpart (exit 1).
fn no_gsd_repo() -> Scenario {
    with_controls(
        Scenario::new(
            "no_gsd_repo",
            push(
                RepoConfig::no_gsd(),
                develop_checkout,
                WORK,
                "workspace/dev",
            )
            .expect(verdict(0)),
        )
        .control(
            Role::Counterpart,
            fixed(
                push(
                    RepoConfig::no_gsd(),
                    branches_from_develop,
                    DEVELOP_CHECKOUT,
                    "feature/leak",
                ),
                0,
                1,
                FIXED_LIST_DEFECT,
            )
            .oracle_stderr(LEAK_REFUSAL),
        ),
    )
    .harn06(CaseKind::NoGsd)
}

/// What wsx prints refusing `feature/notes` for `notes/x.md`, declared
/// personal by the no-GSD manifest.
const NOTES_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/notes would carry personal paths:\n  \
      notes/x.md (in the pushed tip's tree)\n";

/// What wsx prints refusing `feature/conf` for `.wsx.conf`, a built-in
/// personal path.
const CONF_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/conf would carry personal paths:\n  \
      .wsx.conf (in the pushed tip's tree)\n";

/// Why the custom-personal-path cases have no oracle side.
const HARD_CODED_PATHS: &str = "devflow's pre-push hook hard-codes its own personal paths, so a \
     path declared in .wsx.conf has no oracle counterpart";

/// `case`, which the oracle cannot run, expecting exit `exit`.
fn rust_only(case: Case, exit: i32) -> Case {
    case.expect(verdict(exit))
        .oracle(OracleSide::NotImplemented {
            why: HARD_CODED_PATHS,
        })
}

/// Fixture steps: the develop checkout and `feature/notes`, made from
/// `develop`, whose one commit adds `notes/x.md`.
fn notes_branch(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    branch_from_develop(fixture, "feature/notes", &[(b"notes/x.md", b"x\n")])
}

/// Fixture steps: the develop checkout and `feature/conf`, made from
/// `develop`, whose one commit adds `.wsx.conf`.
fn wsx_conf_branch(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    branch_from_develop(fixture, "feature/conf", &[(b".wsx.conf", b"only notes\n")])
}

/// HARN-06 no-GSD repo with a custom personal path, Rust-only: in a repo with
/// no GSD, devflow or agent files, whose `.wsx.conf` declares `notes`, wsx
/// refuses a new `feature/notes` adding `notes/x.md` (exit 1): GUARD-01 reads
/// the manifest's personal paths (CONF-02, IF-02). Known-positive: a branch
/// adding `.wsx.conf`, a built-in personal path (CONF-02), is refused (exit
/// 1). Clean control: `feature/clean`, touching only `src/clean.txt`, passes
/// (exit 0).
fn no_gsd_custom_personal_path() -> Scenario {
    Scenario::new(
        "no_gsd_custom_personal_path",
        rust_only(
            push(
                RepoConfig::no_gsd(),
                notes_branch,
                DEVELOP_CHECKOUT,
                "feature/notes",
            ),
            1,
        )
        .rust_stderr(NOTES_REFUSAL_WSX),
    )
    .control(
        Role::KnownPositive,
        rust_only(
            push(
                RepoConfig::no_gsd(),
                wsx_conf_branch,
                DEVELOP_CHECKOUT,
                "feature/conf",
            ),
            1,
        )
        .rust_stderr(CONF_REFUSAL_WSX),
    )
    .control(
        Role::Clean,
        rust_only(
            push(
                RepoConfig::no_gsd(),
                branches_from_develop,
                DEVELOP_CHECKOUT,
                "feature/clean",
            ),
            0,
        ),
    )
    .harn06(CaseKind::NoGsd)
}

// ------------------------------------------------------------- pushed range

/// The oracle's defect behind `rename_out_of_personal_path`.
const RENAME_OUT_DEFECT: &str = "the hook reads git log --name-only, which detects renames by \
     default and lists only a moved file's new name, so a file moved out of .planning is seen as \
     src/n.md: it printed nothing and exited 0";

/// The oracle's defect behind the cases whose range `--remotes=origin` empties.
const REMOTE_REFS_BOUND_DEFECT: &str = "the hook bounds a new ref's range by --remotes=origin, so \
     history any origin ref holds (another branch, or workspace/dev) is never read and the \
     pushed tip's tree is clean: it printed nothing and exited 0";

/// Fixture step: in the develop checkout, `branch` made from `start`, `steps`
/// run on it, and the checkout left on `develop`.
fn on_new_branch(
    fixture: &mut Fixture,
    branch: &str,
    start: &str,
    steps: impl FnOnce(&mut Fixture) -> Result<(), String>,
) -> Result<(), String> {
    fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["checkout", "--quiet", "-b", branch, start],
    )?;
    steps(fixture)?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "develop"])?;
    Ok(())
}

/// Fixture step: in the develop checkout, one commit writing `files` and
/// removing `removed`.
fn commit_change(
    fixture: &mut Fixture,
    files: &[File],
    removed: &[&[u8]],
    message: &str,
) -> Result<(), String> {
    for (path, content) in files {
        fixture.write(DEVELOP_CHECKOUT, path, content)?;
    }
    for path in removed {
        fixture.remove(DEVELOP_CHECKOUT, path)?;
    }
    fixture.commit(DEVELOP_CHECKOUT, format!("{message}\n").as_bytes())
}

/// Fixture step: the branch checked out in the develop checkout pushed to
/// `origin` under its own name. The fixture's environment installs no hook,
/// so the push runs no guard.
fn push_to_origin(fixture: &mut Fixture, branch: &str) -> Result<(), String> {
    fixture.git_ok(DEVELOP_CHECKOUT, ["push", "--quiet", "origin", branch])?;
    Ok(())
}

/// Fixture steps: the develop checkout and `feature/addrm` from `develop`:
/// one commit adding `.planning/x.md` and `src/a.txt`, then one removing
/// `.planning/x.md`, so the tip's tree is clean.
fn add_then_remove(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    on_new_branch(fixture, "feature/addrm", "develop", |fixture| {
        commit_change(
            fixture,
            &[(b".planning/x.md", b"x\n"), (b"src/a.txt", b"a\n")],
            &[],
            "feat: add x and a",
        )?;
        commit_change(fixture, &[], &[b".planning/x.md"], "feat: remove x")
    })
}

/// GUARD-01 (b), SC1: every commit the push adds is judged, so a new
/// `feature/addrm` that adds and then removes `.planning/x.md` is refused
/// (exit 1) although its tip's tree is clean. The oracle was recorded
/// refusing it too (its range reads every commit beyond `--remotes=origin`).
fn add_then_remove_in_one_range() -> Scenario {
    with_controls(Scenario::new(
        "add_then_remove_in_one_range",
        push_from_steps(add_then_remove, "feature/addrm")
            .expect(verdict(1))
            .oracle_stderr(
                b"pre-push: REFUSING to push personal/agent artifacts to 'refs/heads/feature/addrm':\n  \
                  .planning/x.md\n",
            )
            .rust_stderr(ADD_THEN_REMOVE_REFUSAL_WSX),
    ))
}

/// What wsx prints first refusing `feature/addrm`.
const ADD_THEN_REMOVE_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/addrm would carry personal paths:\n  \
      .planning/x.md (touched by commit ";

/// Fixture steps: the develop checkout and `feature/renin` from `develop`:
/// one commit adding `src/m.txt`, one moving it to `.planning/m.md` with
/// `git mv`, one removing `.planning/m.md`.
fn rename_in(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    on_new_branch(fixture, "feature/renin", "develop", |fixture| {
        commit_change(fixture, &[(b"src/m.txt", b"moved\n")], &[], "feat: add m")?;
        let planning = fixture.checkout(DEVELOP_CHECKOUT).join(".planning");
        std::fs::create_dir_all(&planning)
            .map_err(|err| format!("create {}: {err}", planning.display()))?;
        fixture.git_ok(DEVELOP_CHECKOUT, ["mv", "src/m.txt", ".planning/m.md"])?;
        fixture.commit(DEVELOP_CHECKOUT, b"feat: move m\n")?;
        commit_change(fixture, &[], &[b".planning/m.md"], "feat: remove m")
    })
}

/// GUARD-01 (b), SC1: a rename into a personal path, later removed, is
/// refused (exit 1): the guard's diff lists a rename's new path. The oracle
/// was recorded refusing it too.
fn rename_into_personal_path() -> Scenario {
    with_controls(Scenario::new(
        "rename_into_personal_path",
        push_from_steps(rename_in, "feature/renin")
            .expect(verdict(1))
            .oracle_stderr(
                b"pre-push: REFUSING to push personal/agent artifacts to 'refs/heads/feature/renin':\n  \
                  .planning/m.md\n",
            )
            .rust_stderr(RENAME_IN_REFUSAL_WSX),
    ))
}

/// What wsx prints first refusing `feature/renin`.
const RENAME_IN_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/renin would carry personal paths:\n  \
      .planning/m.md (touched by commit ";

/// Fixture steps: the develop checkout and `feature/renout` from `develop`
/// with one commit adding `.planning/n.md`, pushed to `origin`; then one
/// commit moving it to `src/n.md` with `git mv`.
fn rename_out(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    on_new_branch(fixture, "feature/renout", "develop", |fixture| {
        commit_change(fixture, &[(b".planning/n.md", b"n\n")], &[], "feat: add n")?;
        push_to_origin(fixture, "feature/renout")?;
        fixture.git_ok(DEVELOP_CHECKOUT, ["mv", ".planning/n.md", "src/n.md"])?;
        fixture.commit(DEVELOP_CHECKOUT, b"feat: move n\n")
    })
}

/// GUARD-01 (b), D-07, SC1: a rename out of a personal path is refused (exit
/// 1): the guard's diff has no rename detection, so it lists the old path.
/// The oracle was recorded passing it (exit 0).
fn rename_out_of_personal_path() -> Scenario {
    with_controls(Scenario::new(
        "rename_out_of_personal_path",
        fixed(
            push_from_steps(rename_out, "feature/renout"),
            1,
            0,
            RENAME_OUT_DEFECT,
        )
        .rust_stderr(RENAME_OUT_REFUSAL_WSX),
    ))
}

/// What wsx prints refusing `feature/renout`.
const RENAME_OUT_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/renout would carry personal paths:\n  \
      .planning/n.md (touched by commit ";

/// Fixture steps: the develop checkout and `feature/up` from `develop`: a
/// commit adding `.planning/a.md` and one removing it, pushed to `origin`,
/// then a commit adding `src/u.txt`.
fn pushed_then_one_ahead(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    on_new_branch(fixture, "feature/up", "develop", |fixture| {
        commit_change(fixture, &[(b".planning/a.md", b"a\n")], &[], "feat: add a")?;
        commit_change(fixture, &[], &[b".planning/a.md"], "feat: remove a")?;
        push_to_origin(fixture, "feature/up")?;
        commit_change(fixture, &[(b"src/u.txt", b"u\n")], &[], "feat: add u")
    })
}

/// D-08, SC3: the range is bounded by the remote ref's old value, so
/// `feature/up`, whose commits beyond `origin`'s copy add only `src/u.txt`,
/// passes (exit 0). Counterpart: the same branch pushed to the new ref
/// `refs/heads/feature/up-copy`, which has no old value, is refused
/// (exit 1) for the `.planning/a.md` its earlier commits added and removed.
/// The oracle was recorded passing the subject and the counterpart (exit 0):
/// its bound `--remotes=origin` holds `origin/feature/up`.
fn remote_old_value_bounds_the_range() -> Scenario {
    with_controls(
        Scenario::new(
            "remote_old_value_bounds_the_range",
            push_from_steps(pushed_then_one_ahead, "feature/up").expect(verdict(0)),
        )
        .control(
            Role::Counterpart,
            fixed(
                push_refs(
                    RepoConfig::devflow(),
                    pushed_then_one_ahead,
                    DEVELOP_CHECKOUT,
                    &[("refs/heads/feature/up", "refs/heads/feature/up-copy")],
                ),
                1,
                0,
                REMOTE_REFS_BOUND_DEFECT,
            )
            .rust_stderr(UP_COPY_REFUSAL_WSX),
        ),
    )
}

/// What wsx prints first refusing `feature/up` pushed to `feature/up-copy`.
const UP_COPY_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/up-copy would carry personal paths:\n  \
      .planning/a.md (touched by commit ";

/// Fixture steps: `origin`'s `develop` gains a commit adding
/// `.planning/old.md` and one removing it; the develop checkout fetches,
/// and `feature/after` is made from `origin/develop` with a commit adding
/// `src/after.txt`.
fn after_integration_history(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, b".planning/old.md", b"old\n")?;
        fixture.commit(clone, b"chore: add old\n")?;
        fixture.remove(clone, b".planning/old.md")?;
        fixture.commit(clone, b"chore: remove old\n")
    })?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["fetch", "--quiet", "origin"])?;
    on_new_branch(fixture, "feature/after", "origin/develop", |fixture| {
        commit_change(
            fixture,
            &[(b"src/after.txt", b"after\n")],
            &[],
            "feat: add after",
        )
    })
}

/// D-08, SC3: the range is bounded by the integration branch's tip, so
/// `feature/after`, made from an `origin/develop` whose own history added
/// and removed `.planning/old.md`, passes (exit 0). The oracle was recorded
/// passing it too.
fn integration_history_is_outside_the_range() -> Scenario {
    with_controls(Scenario::new(
        "integration_history_is_outside_the_range",
        push_from_steps(after_integration_history, "feature/after").expect(verdict(0)),
    ))
}

/// Fixture steps, fork layout: the develop checkout and `feature/ours` from
/// `develop`, which merges `workspace/dev` with `-s ours`, so its tree is
/// `develop`'s while its history carries the workspace commits. Fails unless
/// `git diff --quiet refs/remotes/upstream/develop feature/ours` exits 0.
fn ours_merge_of_the_workspace(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    on_new_branch(fixture, "feature/ours", "develop", |fixture| {
        fixture
            .git_tick(
                DEVELOP_CHECKOUT,
                [
                    "merge",
                    "--quiet",
                    "-s",
                    "ours",
                    "--no-edit",
                    "workspace/dev",
                ],
            )
            .map(|_| ())
    })?;
    let diff = fixture.git(
        DEVELOP_CHECKOUT,
        [
            "diff",
            "--quiet",
            "refs/remotes/upstream/develop",
            "feature/ours",
        ],
    )?;
    if diff.status.code() != Some(0) {
        return Err(format!(
            "feature/ours's tree differs from upstream/develop's (git diff --quiet exited {:?})",
            diff.status.code()
        ));
    }
    Ok(())
}

/// D-08, SC3, fork layout: the range is bounded by the old value and the
/// integration tip, never by the remote's workspace refs, so `feature/ours`,
/// whose tree equals `upstream/develop`'s but whose history carries the
/// workspace commits through a `-s ours` merge, pushed as a new ref to
/// `origin` (which holds `workspace/dev`), is refused (exit 1). The oracle was
/// recorded passing it (exit 0): its bound `--remotes=origin` holds
/// `origin/workspace/dev`.
fn range_not_bounded_by_workspace_refs() -> Scenario {
    with_controls(Scenario::new(
        "range_not_bounded_by_workspace_refs",
        fixed(
            push(
                fork(),
                ours_merge_of_the_workspace,
                DEVELOP_CHECKOUT,
                "feature/ours",
            ),
            1,
            0,
            REMOTE_REFS_BOUND_DEFECT,
        )
        .rust_stderr(b"wsx pre-push: refs/heads/feature/ours would carry personal paths:\n"),
    ))
}

/// Fixture steps: the develop checkout and `feature/emptyrng`: a commit on
/// `develop` whose root tree is develop's plus an empty `.planning` tree
/// (built with `git mktree`, as `empty_planning_tree` builds it), then a
/// commit adding `src/e.txt`, whose tree has no `.planning` (git's index
/// cannot record an empty tree). Fails unless `ls-tree -r -t` on the tip
/// lists no `.planning` entry.
fn empty_tree_in_range(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    let empty = line(git_with_input(fixture, DEVELOP_CHECKOUT, &["mktree"], b"")?)?;
    let mut root = fixture.git_ok(DEVELOP_CHECKOUT, ["ls-tree", "develop"])?;
    root.extend_from_slice(format!("040000 tree {empty}\t.planning\n").as_bytes());
    let tree = line(git_with_input(
        fixture,
        DEVELOP_CHECKOUT,
        &["mktree"],
        &root,
    )?)?;
    let commit = line(fixture.git_tick(
        DEVELOP_CHECKOUT,
        [
            "commit-tree",
            tree.as_str(),
            "-p",
            "develop",
            "-m",
            "feat: empty planning tree",
        ],
    )?)?;
    fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["update-ref", "refs/heads/feature/emptyrng", commit.as_str()],
    )?;
    fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["checkout", "--quiet", "feature/emptyrng"],
    )?;
    commit_change(fixture, &[(b"src/e.txt", b"e\n")], &[], "feat: add e")?;
    fixture.git_ok(DEVELOP_CHECKOUT, ["checkout", "--quiet", "develop"])?;
    let listed = fixture.git_ok(
        DEVELOP_CHECKOUT,
        ["ls-tree", "-r", "-t", "--name-only", "feature/emptyrng"],
    )?;
    if listed
        .split(|byte| *byte == b'\n')
        .any(|path| path == b".planning" || path.starts_with(b".planning/"))
    {
        return Err(format!(
            "ls-tree -r -t feature/emptyrng lists a .planning entry: {}",
            listed.escape_ascii()
        ));
    }
    Ok(())
}

/// GUARD-02, adversarial review finding 8 (range half): a range that adds and
/// then drops an empty `.planning` tree is refused (exit 1); the guard's diff
/// lists trees (`-t`), and a tree with nothing under it in its commit is
/// judged itself. The oracle was recorded passing it (exit 0).
fn empty_personal_tree_in_the_range_is_refused() -> Scenario {
    with_controls(Scenario::new(
        "empty_personal_tree_in_the_range_is_refused",
        fixed(
            push_from_steps(empty_tree_in_range, "feature/emptyrng"),
            1,
            0,
            EMPTY_TREE_DEFECT,
        )
        .rust_stderr(EMPTY_RANGE_TREE_REFUSAL_WSX),
    ))
}

/// What wsx prints first refusing `feature/emptyrng`.
const EMPTY_RANGE_TREE_REFUSAL_WSX: &[u8] =
    b"wsx pre-push: refs/heads/feature/emptyrng would carry personal paths:\n  \
      .planning (touched by commit ";

// ----------------------------------------------- direct runs, no scenario

/// The `wsx` binary under test.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

/// A fixture of `config` built by `steps` in its own `harness-guard-<name>-`
/// tree, as `scenario::run_case` builds one, for a test that runs wsx where
/// no scenario can; no observer runs. The dirs own the tree, so the caller
/// keeps them alive.
fn direct_fixture(
    name: &str,
    config: RepoConfig,
    steps: FixtureFn,
) -> Result<(ScenarioDirs, Fixture), String> {
    let dirs = ScenarioDirs::new("guard", name)?;
    let env = hermetic_env(&inherited_env(), &dirs);
    let mut fixture = Fixture::new(&dirs, env, config)
        .map_err(|err| format!("building the fixture preset failed: {err}"))?;
    steps(&mut fixture).map_err(|err| format!("a fixture step failed: {err}"))?;
    Ok((dirs, fixture))
}

/// What git would hand a pre-push hook for one push of `local_ref` to
/// `remote_ref` on `origin` from the develop checkout.
fn origin_push_input(
    fixture: &Fixture,
    local_ref: &str,
    remote_ref: &str,
) -> Result<PushInput, String> {
    let action = Action::PrePush {
        checkout: DEVELOP_CHECKOUT.to_owned(),
        remote: "origin".to_owned(),
        updates: vec![PushUpdate {
            local_ref: local_ref.to_owned(),
            remote_ref: remote_ref.to_owned(),
        }],
    };
    action
        .push_input(fixture)?
        .ok_or_else(|| "a pre-push action has push input".to_owned())
}

/// The built wsx run as `wsx pre-push origin <url>` in `dir` (relative to
/// the scenario root) with `input`'s ref lines on stdin, in the fixture's
/// environment dated at the action instant, as `rust::run` spawns it.
fn run_pre_push_in(fixture: &Fixture, dir: &str, input: &PushInput) -> Result<ActionRun, String> {
    let mut child = command(
        WSX,
        &fixture.checkout(dir),
        &dated(&fixture.env, ACTION_TIME),
    );
    child
        .args([
            OsStr::new("pre-push"),
            OsStr::new("origin"),
            input.url.as_os_str(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawn_and_wait(child, Some(&input.stdin), "wsx").map_err(|err| err.to_string())
}

/// Fixture steps: `branches_from_develop`, then `feature/rel` from
/// `develop`: a commit adding `.planning/r.md` and `src/r.txt`, one
/// removing `.planning/r.md`; then an untracked `sub/keep.txt` in the
/// develop checkout, so `sub` exists there.
fn relative_branch(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    on_new_branch(fixture, "feature/rel", "develop", |fixture| {
        commit_change(
            fixture,
            &[(b".planning/r.md", b"r\n"), (b"src/r.txt", b"r\n")],
            &[],
            "feat: add r",
        )?;
        commit_change(fixture, &[], &[b".planning/r.md"], "feat: remove r")
    })?;
    fixture.write(DEVELOP_CHECKOUT, b"sub/keep.txt", b"keep\n")
}

/// Fixture steps: `branches_from_develop`, then `feature/gitlink` from
/// `develop`: a commit adding a gitlink (mode 160000, at `develop`'s tip) at
/// `.planning`, then one removing it, so the tip's tree is clean; then an
/// untracked, never committed `.gitmodules` in the develop checkout that maps
/// `.planning` with `ignore = all`. Both commits go through `git_tick`:
/// `Fixture::commit` stages with `git add --all`, which would record the
/// gitlink's removal, since `.planning` has no directory in the worktree.
fn ignored_gitlink_branch(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    on_new_branch(fixture, "feature/gitlink", "develop", |fixture| {
        let tip = fixture.git_ok(DEVELOP_CHECKOUT, ["rev-parse", "develop"])?;
        let tip =
            String::from_utf8(tip).map_err(|err| format!("develop's id is not UTF-8: {err}"))?;
        let cacheinfo = format!("160000,{},.planning", tip.trim_end_matches('\n'));
        fixture.git_ok(
            DEVELOP_CHECKOUT,
            ["update-index", "--add", "--cacheinfo", &cacheinfo],
        )?;
        fixture.git_tick(
            DEVELOP_CHECKOUT,
            ["commit", "--quiet", "-m", "feat: add planning gitlink"],
        )?;
        fixture.git_ok(
            DEVELOP_CHECKOUT,
            ["rm", "--cached", "--quiet", "--", ".planning"],
        )?;
        fixture.git_tick(
            DEVELOP_CHECKOUT,
            ["commit", "--quiet", "-m", "feat: remove planning gitlink"],
        )?;
        Ok(())
    })?;
    fixture.write(
        DEVELOP_CHECKOUT,
        b".gitmodules",
        b"[submodule \"planning\"]\n\tpath = .planning\n\turl = ./planning\n\tignore = all\n",
    )
}

/// SC2: `diff.relative=true` cannot hide a personal path from the guard run
/// in a subdirectory. git runs a pre-push hook at the worktree root, so only
/// a direct run puts wsx in `sub/`; there, a guard whose path read honours
/// `diff.relative` in the caller's directory (a porcelain `git log` or
/// `git diff` in the process's working directory, as the `git log` control
/// shows) lists no `.planning` path and exits 0. wsx refuses the
/// add-then-remove of `.planning/r.md` on `feature/rel` (exit 1), and
/// passes `feature/clean` from the same directory (exit 0).
#[test]
fn diff_relative_cannot_hide_a_path_from_a_subdirectory() {
    let config = RepoConfig::devflow().with_local_config("diff.relative", "true");
    let (_dirs, fixture) = direct_fixture("diff_relative", config, relative_branch)
        .unwrap_or_else(|err| panic!("{err}"));
    let sub = format!("{DEVELOP_CHECKOUT}/sub");

    let porcelain = fixture
        .git_ok(&sub, ["log", "--format=", "--name-only", "feature/rel"])
        .unwrap_or_else(|err| panic!("{err}"));
    assert!(
        !porcelain
            .split(|byte| *byte == b'\n')
            .any(|path| path.starts_with(b".planning")),
        "control: diff.relative is live, so git log from sub/ lists no .planning path: {}",
        porcelain.escape_ascii()
    );

    let clean = origin_push_input(
        &fixture,
        "refs/heads/feature/clean",
        "refs/heads/feature/clean",
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let passed = run_pre_push_in(&fixture, &sub, &clean).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        passed.exit,
        Some(0),
        "control: feature/clean passes from sub/; stderr: {}",
        String::from_utf8_lossy(&passed.stderr)
    );

    let relative = origin_push_input(&fixture, "refs/heads/feature/rel", "refs/heads/feature/rel")
        .unwrap_or_else(|err| panic!("{err}"));
    let refused = run_pre_push_in(&fixture, &sub, &relative).unwrap_or_else(|err| panic!("{err}"));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(
        refused.exit,
        Some(1),
        "feature/rel is refused from sub/; stderr: {stderr}"
    );
    assert!(
        stderr.contains(
            "wsx pre-push: refs/heads/feature/rel would carry personal paths:\n  \
             .planning/r.md (touched by commit "
        ),
        "the refusal names .planning/r.md as touched by a commit: {stderr}"
    );
}

/// GUARD-01 (b): a submodule ignore setting in the checkout's `.gitmodules`
/// (`ignore = all` for the path `.planning`) hides a gitlink's add and
/// delete from git's diff, as the first control shows on git's own
/// `diff-tree`; `--ignore-submodules=none` restores the record (second
/// control). wsx refuses the add-then-remove of a gitlink at `.planning` on
/// `feature/gitlink` anyway (exit 1), and passes `feature/clean` from the
/// same checkout (exit 0). A direct test, because its controls read git's
/// own output, which no scenario can express.
#[test]
fn ignored_gitlink_at_a_personal_path_is_refused() {
    let (_dirs, fixture) = direct_fixture(
        "ignored_gitlink",
        RepoConfig::devflow(),
        ignored_gitlink_branch,
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let diff = [
        "diff-tree",
        "-r",
        "--raw",
        "feature/gitlink~1",
        "feature/gitlink",
    ];

    let hidden = fixture
        .git_ok(DEVELOP_CHECKOUT, diff)
        .unwrap_or_else(|err| panic!("{err}"));
    assert!(
        !hidden
            .windows(b".planning".len())
            .any(|window| window == b".planning"),
        "control: the ignore setting is live, so git's diff-tree prints no .planning record: {}",
        hidden.escape_ascii()
    );

    let restored = fixture
        .git_ok(
            DEVELOP_CHECKOUT,
            [
                "diff-tree",
                "-r",
                "--raw",
                "--ignore-submodules=none",
                "feature/gitlink~1",
                "feature/gitlink",
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert!(
        restored
            .windows(b".planning".len())
            .any(|window| window == b".planning"),
        "control: --ignore-submodules=none restores the .planning record: {}",
        restored.escape_ascii()
    );

    let clean = origin_push_input(
        &fixture,
        "refs/heads/feature/clean",
        "refs/heads/feature/clean",
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let passed =
        run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &clean).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        passed.exit,
        Some(0),
        "control: feature/clean passes with the .gitmodules present; stderr: {}",
        String::from_utf8_lossy(&passed.stderr)
    );

    let gitlink = origin_push_input(
        &fixture,
        "refs/heads/feature/gitlink",
        "refs/heads/feature/gitlink",
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let refused =
        run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &gitlink).unwrap_or_else(|err| panic!("{err}"));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(
        refused.exit,
        Some(1),
        "feature/gitlink is refused although its gitlink is ignored by .gitmodules; stderr: {stderr}"
    );
    assert!(
        stderr.contains(
            "wsx pre-push: refs/heads/feature/gitlink would carry personal paths:\n  \
             .planning (touched by commit "
        ),
        "the refusal names .planning as touched by a commit: {stderr}"
    );
}

// ------------------------------------------------- deletes, tags, non-commits

/// Fixture steps: `branches_from_develop`, then `feature/leak` pushed to
/// `origin`, so a push can delete it there.
fn leak_on_origin(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    push_to_origin(fixture, "feature/leak")
}

/// D-10: a delete pushes nothing, so the guard reads nothing for it and
/// passes it (exit 0), although the ref it deletes carries `.planning/x.md`.
/// The oracle was recorded passing it too.
fn delete_passes_unchecked() -> Scenario {
    with_controls(Scenario::new(
        "delete_passes_unchecked",
        push_refs(
            RepoConfig::devflow(),
            leak_on_origin,
            DEVELOP_CHECKOUT,
            &[("", "refs/heads/feature/leak")],
        )
        .expect(verdict(0)),
    ))
}

/// Fixture steps: `branches_from_develop`, then annotated tags `v-leak` at
/// `feature/leak`'s tip and `v-clean` at `feature/clean`'s.
fn annotated_tags(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    for (tag, target) in [("v-leak", "feature/leak"), ("v-clean", "feature/clean")] {
        fixture.git_ok(DEVELOP_CHECKOUT, ["tag", "-a", tag, "-m", tag, target])?;
    }
    Ok(())
}

/// A push of the annotated tag `tag` to the same name on `origin`, after
/// `annotated_tags`.
fn tag_push(tag: &str) -> Case {
    let name = format!("refs/tags/{tag}");
    push_refs(
        RepoConfig::devflow(),
        annotated_tags,
        DEVELOP_CHECKOUT,
        &[(name.as_str(), name.as_str())],
    )
}

/// The oracle's defect behind `annotated_tag_is_checked`.
const TAG_PATTERN_DEFECT: &str = "the hook checks only refs matching its listed branch patterns, \
     and refs/tags/v-leak matches none, so a tag at a leaking commit is not checked: it printed \
     nothing and exited 0";

/// What wsx prints refusing the tag `v-leak`.
const TAG_REFUSAL_WSX: &[u8] = b"wsx pre-push: refs/tags/v-leak would carry personal paths:\n  \
      .planning/x.md (in the pushed tip's tree)\n";

/// D-10: an annotated tag is peeled to its commit and checked like a branch,
/// so `v-leak`, at `feature/leak`'s tip, is refused (exit 1); counterpart:
/// `v-clean`, at `feature/clean`'s tip, passes (exit 0). The oracle was
/// recorded passing the subject (exit 0) and the counterpart.
fn annotated_tag_is_checked() -> Scenario {
    with_controls(
        Scenario::new(
            "annotated_tag_is_checked",
            fixed(tag_push("v-leak"), 1, 0, TAG_PATTERN_DEFECT).rust_stderr(TAG_REFUSAL_WSX),
        )
        .control(Role::Counterpart, tag_push("v-clean").expect(verdict(0))),
    )
}

/// The line every refused pre-push run ends its diagnostics with.
const BYPASS_HINT: &str = "wsx pre-push: to push anyway, run the push again with WSX_SKIP=1 set";

/// D-10, failing closed: a pushed object that does not peel to a commit
/// refuses (exit 6, kind `pushed_not_a_commit`), since wsx cannot tell what
/// it would carry. The push names `feature/clean`'s tree as a new
/// `refs/tags/t-tree`; the control pushes the commit that tree belongs to the
/// same way and passes (exit 0). Not a scenario: `scenario::run_case` observes
/// the repository before the adapter runs, reading every ref tip with
/// `git cat-file commit`, so a tag naming a tree would abort the case before
/// git push ran (adversarial review finding 3). Here no ref names the tree
/// and no observer runs: the line goes to wsx directly, as git would hand it.
#[test]
fn non_commit_object_refuses() {
    let (_dirs, fixture) =
        direct_fixture("non_commit", RepoConfig::devflow(), branches_from_develop)
            .unwrap_or_else(|err| panic!("{err}"));
    let url = origin_push_input(
        &fixture,
        "refs/heads/feature/clean",
        "refs/heads/feature/clean",
    )
    .unwrap_or_else(|err| panic!("{err}"))
    .url;
    let id_of = |rev: &str| {
        fixture
            .git_ok(DEVELOP_CHECKOUT, ["rev-parse", "--verify", rev])
            .and_then(line)
            .unwrap_or_else(|err| panic!("{err}"))
    };
    let tag_line = |id: &str| PushInput {
        url: url.clone(),
        stdin: format!(
            "refs/tags/t-tree {id} refs/tags/t-tree {zero}\n",
            zero = "0".repeat(40)
        )
        .into_bytes(),
    };

    let commit = id_of("refs/heads/feature/clean");
    let passed = run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &tag_line(&commit))
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        passed.exit,
        Some(0),
        "control: the commit passes; stderr: {}",
        String::from_utf8_lossy(&passed.stderr)
    );

    let tree = id_of("refs/heads/feature/clean^{tree}");
    let refused = run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &tag_line(&tree))
        .unwrap_or_else(|err| panic!("{err}"));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(
        refused.exit,
        Some(6),
        "a pushed tree refuses; stderr: {stderr}"
    );
    assert!(
        stderr.contains("which does not peel to a commit"),
        "the refusal says the object does not peel to a commit: {stderr}"
    );
    assert!(
        stderr.trim_end().ends_with(BYPASS_HINT),
        "the refusal ends with the bypass hint: {stderr}"
    );
}

// ------------------------------------------ unreadable ranges and objects

/// Why wsx refuses a push whose range or objects it cannot read.
const UNREADABLE_REASON: &str = "GUARD-03 and D-11: a push whose range wsx cannot read, or whose \
     objects are gone, is refused with its reason and its fix, never judged on a shorter or a \
     whole history";

/// The path of `id`'s loose object in `work`'s object store.
fn loose_object(fixture: &Fixture, id: &str) -> std::path::PathBuf {
    let (dir, file) = id.split_at(2);
    fixture
        .checkout(WORK)
        .join(".git")
        .join("objects")
        .join(dir)
        .join(file)
}

/// Deletes `id`'s loose object from `work`'s object store. Fails unless the
/// file existed and `git cat-file -e` on `id` then exits non-zero.
fn delete_loose_object(fixture: &Fixture, id: &str) -> Result<(), String> {
    let path = loose_object(fixture, id);
    if !path.is_file() {
        return Err(format!("{id} has no loose object at {}", path.display()));
    }
    std::fs::remove_file(&path).map_err(|err| format!("remove {}: {err}", path.display()))?;
    let probe = fixture.git(WORK, ["cat-file", "-e", id])?;
    if probe.status.code() == Some(0) {
        return Err(format!(
            "git still reads {id} after its loose object was deleted"
        ));
    }
    Ok(())
}

/// The bytes of `git <args>` in `checkout` as one trimmed line.
fn git_line(fixture: &Fixture, checkout: &str, args: &[&str]) -> Result<String, String> {
    line(fixture.git_ok(checkout, args)?)
}

/// Fixture steps: the develop checkout and `feature/up2` from `develop`
/// with a commit adding `src/up2.txt`, pushed to `origin`; then
/// `origin`'s `feature/up2` advanced from a scratch clone with a commit
/// adding `src/remote.txt`, which `work` never fetches. Fails unless
/// `work` then lacks the commit `origin` holds.
fn unfetched_remote_commit(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    on_new_branch(fixture, "feature/up2", "develop", |fixture| {
        commit_change(fixture, &[(b"src/up2.txt", b"up2\n")], &[], "feat: add up2")?;
        push_to_origin(fixture, "feature/up2")
    })?;
    fixture.advance_remote("origin", "feature/up2", |fixture, clone| {
        fixture.write(clone, b"src/remote.txt", b"remote\n")?;
        fixture.commit(clone, b"feat: add remote\n")
    })?;
    let origin = fixture.root.join("remotes").join("origin.git");
    let remote_tip = line(fixture.git_ok(
        ".",
        [
            OsStr::new("--git-dir"),
            origin.as_os_str(),
            OsStr::new("rev-parse"),
            OsStr::new("refs/heads/feature/up2"),
        ],
    )?)?;
    let probe = fixture.git(WORK, ["cat-file", "-e", remote_tip.as_str()])?;
    if probe.status.code() == Some(0) {
        return Err(format!(
            "work already has origin's feature/up2 tip {remote_tip}"
        ));
    }
    Ok(())
}

/// What wsx prints refusing a push over a remote commit it does not have.
const UNFETCHED_REFUSAL_WSX: &[u8] = b", which this repository does not have, so wsx cannot read \
      the commits this push would add.\nFetch it, then push again:\n\tgit fetch origin\n";

/// D-11, SC4, GUARD-03: a forced push of `feature/up2` over a commit
/// `origin` holds and `work` never fetched refuses (exit 6, kind
/// `remote_object_missing`) before any range read, naming
/// `git fetch origin`: without the remote's old value wsx cannot bound the
/// range, and judging the whole history instead was rejected (D-11). The
/// oracle was recorded refusing it too (exit 1): its `git log` over
/// `old..new` fails on the missing old value.
fn unfetched_remote_object_refuses() -> Scenario {
    with_controls(Scenario::new(
        "unfetched_remote_object_refuses",
        push_from_steps(unfetched_remote_commit, "feature/up2")
            .expect(verdict(6))
            .class(Class::Regression {
                reason: UNREADABLE_REASON,
            })
            .oracle(OracleSide::Recorded(verdict(1)))
            .oracle_stderr(
                b"pre-push: FATAL \xE2\x80\x94 could not inspect the commit range for \
                  'refs/heads/feature/up2':\n  fatal: Invalid revision range ",
            )
            .rust_stderr(UNFETCHED_REFUSAL_WSX),
    ))
}

/// Fixture steps: the develop checkout and `feature/broken` from
/// `develop` with a commit adding `src/b1.txt` and one adding
/// `src/b2.txt`; then the loose object of the first commit's root tree
/// deleted. Fails unless `git ls-tree -r` and `git cat-file commit` on the
/// tip still succeed: the harness observer reads both before the action
/// runs, so only an object no ref tip needs can go (adversarial review
/// finding 3).
fn range_tree_deleted(fixture: &mut Fixture) -> Result<(), String> {
    develop_checkout(fixture)?;
    on_new_branch(fixture, "feature/broken", "develop", |fixture| {
        commit_change(fixture, &[(b"src/b1.txt", b"b1\n")], &[], "feat: add b1")?;
        commit_change(fixture, &[(b"src/b2.txt", b"b2\n")], &[], "feat: add b2")
    })?;
    let tree = git_line(
        fixture,
        WORK,
        &["rev-parse", "--verify", "feature/broken~1^{tree}"],
    )?;
    delete_loose_object(fixture, &tree)?;
    fixture.git_ok(WORK, ["ls-tree", "-r", "feature/broken"])?;
    fixture.git_ok(WORK, ["cat-file", "commit", "feature/broken"])?;
    Ok(())
}

/// The failing command wsx names when a range commit's tree is gone: the
/// paths child's argv, as `GitFailed` prints it.
const INTERNAL_ERROR_WSX: &[u8] = b"diff-tree --stdin --always -z -r -t --root";

/// SC4, GUARD-03: an internal read error refuses the push. The root tree of
/// `feature/broken`'s first commit is gone, so the paths child fails and
/// wsx refuses (exit 6) naming the command that failed; the tip's own tree
/// and commit are intact, so the failure is the guard's range read. The
/// oracle was recorded refusing it too (exit 1): its `git log` cannot read
/// the tree.
fn injected_internal_error_refuses() -> Scenario {
    with_controls(Scenario::new(
        "injected_internal_error_refuses",
        push_from_steps(range_tree_deleted, "feature/broken")
            .expect(verdict(6))
            .class(Class::Regression {
                reason: UNREADABLE_REASON,
            })
            .oracle(OracleSide::Recorded(verdict(1)))
            .oracle_stderr(
                b"pre-push: FATAL \xE2\x80\x94 could not inspect the commit range for \
                  'refs/heads/feature/broken':\n  fatal: unable to read tree (",
            )
            .rust_stderr(INTERNAL_ERROR_WSX),
    ))
}

/// Fixture steps: `branches_from_develop`, then `workspace/dev` in `work`
/// gains a commit appending `only scratch` to `.wsx.conf`, so its manifest
/// is a loose blob of its own.
fn manifest_appended(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    let mut conf = fixture.git_ok(WORK, ["show", "workspace/dev:.wsx.conf"])?;
    conf.extend_from_slice(b"only scratch\n");
    fixture.write(WORK, b".wsx.conf", &conf)?;
    fixture.commit(WORK, b"chore(ws): declare scratch\n")
}

/// SC4, GUARD-03: a manifest object wsx must read is gone, so the guard
/// refuses (exit 6, kind `manifest_unreadable`) with the bypass hint; the
/// control, the same push before the blob is deleted, passes (exit 0). Not a
/// scenario: `scenario::run_case` observes the repository before the
/// adapter runs, reading every blob of each ref tip's tree, and the manifest
/// is in the workspace tip's, so the observer would abort the case before
/// the guard ran (adversarial review finding 3).
#[test]
fn missing_manifest_object_refuses() {
    let (_dirs, fixture) =
        direct_fixture("missing_manifest", RepoConfig::devflow(), manifest_appended)
            .unwrap_or_else(|err| panic!("{err}"));
    let input = origin_push_input(
        &fixture,
        "refs/heads/feature/clean",
        "refs/heads/feature/clean",
    )
    .unwrap_or_else(|err| panic!("{err}"));

    let passed =
        run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &input).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        passed.exit,
        Some(0),
        "control: feature/clean passes with the manifest intact; stderr: {}",
        String::from_utf8_lossy(&passed.stderr)
    );

    let blob = git_line(
        &fixture,
        WORK,
        &["rev-parse", "--verify", "workspace/dev:.wsx.conf"],
    )
    .unwrap_or_else(|err| panic!("{err}"));
    delete_loose_object(&fixture, &blob).unwrap_or_else(|err| panic!("{err}"));
    let refused =
        run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &input).unwrap_or_else(|err| panic!("{err}"));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(
        refused.exit,
        Some(6),
        "a missing manifest object refuses; stderr: {stderr}"
    );
    assert!(
        stderr.contains(".wsx.conf at the tip of workspace/dev cannot be read"),
        "the refusal says the manifest cannot be read: {stderr}"
    );
    assert!(
        stderr.trim_end().ends_with(BYPASS_HINT),
        "the refusal ends with the bypass hint: {stderr}"
    );
}

/// Fixture steps: `manifest_appended`, then `feature/leak` pushed to
/// `origin`, so a push can delete it there.
fn manifest_appended_with_leak_on_origin(fixture: &mut Fixture) -> Result<(), String> {
    manifest_appended(fixture)?;
    push_to_origin(fixture, "feature/leak")
}

/// D-10 with D-11: only a missing integration ref waits for a checked ref.
/// Any other resolve error refuses before stdin is read, so a push that
/// only deletes a ref still refuses (exit 6) once the manifest object is
/// gone; the control, the same delete with the manifest intact, passes
/// (exit 0). A direct test for the observer reason given on
/// `missing_manifest_object_refuses`.
#[test]
fn missing_manifest_object_refuses_a_delete() {
    let (_dirs, fixture) = direct_fixture(
        "missing_manifest_delete",
        RepoConfig::devflow(),
        manifest_appended_with_leak_on_origin,
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let input = origin_push_input(&fixture, "", "refs/heads/feature/leak")
        .unwrap_or_else(|err| panic!("{err}"));

    let passed =
        run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &input).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        passed.exit,
        Some(0),
        "control: the delete passes with the manifest intact; stderr: {}",
        String::from_utf8_lossy(&passed.stderr)
    );

    let blob = git_line(
        &fixture,
        WORK,
        &["rev-parse", "--verify", "workspace/dev:.wsx.conf"],
    )
    .unwrap_or_else(|err| panic!("{err}"));
    delete_loose_object(&fixture, &blob).unwrap_or_else(|err| panic!("{err}"));
    let refused =
        run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &input).unwrap_or_else(|err| panic!("{err}"));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(
        refused.exit,
        Some(6),
        "a delete refuses when the manifest object is missing; stderr: {stderr}"
    );
    assert!(
        stderr.contains(".wsx.conf at the tip of workspace/dev cannot be read"),
        "the refusal says the manifest cannot be read: {stderr}"
    );
}

// ------------------------------------------------ the range's integration bound

/// Why wsx refuses a push it cannot bound by `<base-remote>/<integration>`.
const UNBOUNDED_REASON: &str = "GUARD-01 and D-11: a checked ref's range is bounded by \
     <base-remote>/<integration>; without that ref wsx refuses rather than judge the whole history \
     or a local branch";

/// The guard's verdict when every update is a delete or the exempt
/// workspace branch: it read the lines and checked nothing.
const NOTHING_CHECKED_WSX: &[u8] = b"wsx pre-push: no personal path in 0 checked refs";

/// Fixture step: `refs/remotes/upstream/develop` deleted in `work`. Fails
/// unless `git rev-parse --verify --quiet` on it then exits 1.
fn lose_upstream_develop(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["update-ref", "-d", "refs/remotes/upstream/develop"])?;
    let probe = fixture.git(
        WORK,
        [
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/remotes/upstream/develop",
        ],
    )?;
    if probe.status.code() != Some(1) {
        return Err(format!(
            "git rev-parse --verify refs/remotes/upstream/develop exited {:?}, not 1",
            probe.status.code()
        ));
    }
    Ok(())
}

/// Fixture steps, fork layout: `branches_from_develop`, then
/// `lose_upstream_develop`.
fn base_ref_lost(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    lose_upstream_develop(fixture)
}

/// Fixture steps, fork layout: `branches_from_develop`, `feature/leak`
/// pushed to `origin` so a push can delete it there, then
/// `lose_upstream_develop`.
fn base_ref_lost_with_leak_on_origin(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    push_to_origin(fixture, "feature/leak")?;
    lose_upstream_develop(fixture)
}

/// Fixture steps, fork layout: `develop_and_workspace_ahead`, then
/// `lose_upstream_develop`.
fn base_ref_lost_with_workspace_ahead(fixture: &mut Fixture) -> Result<(), String> {
    develop_and_workspace_ahead(fixture)?;
    lose_upstream_develop(fixture)
}

/// What wsx prints refusing a push whose integration ref is missing in the
/// fork layout.
const BASE_REF_MISSING_WSX: &[u8] =
    b"If the branch exists there, fetch it:\n\tgit fetch upstream\n";

/// D-11 (owner decision), D-10: in the fork layout with
/// `refs/remotes/upstream/develop` gone, a push of `feature/clean` refuses
/// (exit 4, kind `base_ref_missing`) naming `git fetch upstream`, since
/// its range has no bound. Only a checked ref needs the bound: a delete
/// (counterpart) and the workspace branch pushed to `origin`, the push
/// remote (counterpart), each exit 0 with the verdict on stdout, so a guard
/// that resolved the integration branch before stdin fails both. The oracle
/// was recorded passing the subject and the delete (exit 0) and refusing the
/// workspace push in its divergence-check tail (exit 1).
fn missing_base_ref_refuses() -> Scenario {
    with_controls(
        Scenario::new(
            "missing_base_ref_refuses",
            push(fork(), base_ref_lost, DEVELOP_CHECKOUT, "feature/clean")
                .expect(verdict(4))
                .class(Class::Regression {
                    reason: UNBOUNDED_REASON,
                })
                .oracle(OracleSide::Recorded(verdict(0)))
                .rust_stderr(BASE_REF_MISSING_WSX),
        )
        .control(
            Role::Counterpart,
            push_refs(
                fork(),
                base_ref_lost_with_leak_on_origin,
                DEVELOP_CHECKOUT,
                &[("", "refs/heads/feature/leak")],
            )
            .expect(verdict(0))
            .rust_stdout(NOTHING_CHECKED_WSX),
        )
        .control(
            Role::Counterpart,
            fixed(
                push(
                    fork(),
                    base_ref_lost_with_workspace_ahead,
                    WORK,
                    "workspace/dev",
                ),
                0,
                1,
                FORK_TAIL_DEFECT,
            )
            .oracle_stderr(b"check-workspace-divergence: base ref 'origin/develop' not found.\n")
            .rust_stdout(NOTHING_CHECKED_WSX),
        ),
    )
}

/// Fixture steps, devflow layout: `branches_from_develop` (which adds the
/// develop checkout) and `workspace_one_ahead`; then in `work` `origin`
/// renamed to `mine`, `wsx.pushRemote` set to `mine` and
/// `wsx.baseRemote`, which `Fixture::build` sets, unset, so the model has
/// no base remote and reads the integration branch locally. Fails unless
/// `remote.origin.url` and `wsx.baseRemote` then each read as unset.
fn no_base_remote(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    workspace_one_ahead(fixture)?;
    fixture.git_ok(WORK, ["remote", "rename", "origin", "mine"])?;
    fixture.git_ok(WORK, ["config", "--local", "wsx.pushRemote", "mine"])?;
    fixture.git_ok(WORK, ["config", "--local", "--unset", "wsx.baseRemote"])?;
    for key in ["remote.origin.url", "wsx.baseRemote"] {
        let probe = fixture.git(WORK, ["config", "--get", key])?;
        if probe.status.code() != Some(1) {
            return Err(format!(
                "git config --get {key} exited {:?}, not 1",
                probe.status.code()
            ));
        }
    }
    Ok(())
}

/// The oracle's defect behind `no_base_remote_refuses`'s counterpart.
const RENAMED_ORIGIN_TAIL_DEFECT: &str = "the hook's divergence-check tail hard-codes \
     origin/develop, so with origin renamed a workspace push from a checkout carrying \
     .workspace-divergence fails: base ref 'origin/develop' not found";

/// The opening of what wsx prints refusing a push it cannot bound for want
/// of a base remote.
const NO_BASE_REMOTE_WSX: &[u8] =
    b"no base remote is set (wsx.baseRemote is unset and this repository defines no origin)";

/// Finding 6, decided within GUARD-01 and D-11: with no base remote, the
/// integration branch is the local `develop`, which cannot bound a range by
/// `<base-remote>/<integration>`, so a push of `feature/clean` to `mine`
/// refuses (exit 4, kind `no_base_remote`) naming `wsx.baseRemote`.
/// Counterpart: `workspace/dev` pushed to `mine`, the push remote, reads no
/// range and exits 0 with the verdict on stdout. The oracle was recorded
/// passing the subject (exit 0) and refusing the counterpart in its
/// divergence-check tail (exit 1).
fn no_base_remote_refuses() -> Scenario {
    with_controls(
        Scenario::new(
            "no_base_remote_refuses",
            push_to(
                RepoConfig::devflow(),
                no_base_remote,
                DEVELOP_CHECKOUT,
                "mine",
                "feature/clean",
            )
            .expect(verdict(4))
            .class(Class::Regression {
                reason: UNBOUNDED_REASON,
            })
            .oracle(OracleSide::Recorded(verdict(0)))
            .rust_stderr(NO_BASE_REMOTE_WSX),
        )
        .control(
            Role::Counterpart,
            fixed(
                push_to(
                    RepoConfig::devflow(),
                    no_base_remote,
                    WORK,
                    "mine",
                    "workspace/dev",
                ),
                0,
                1,
                RENAMED_ORIGIN_TAIL_DEFECT,
            )
            .oracle_stderr(b"check-workspace-divergence: base ref 'origin/develop' not found.\n")
            .rust_stdout(NOTHING_CHECKED_WSX),
        ),
    )
}

/// Fixture step: in `work`, `wsx.baseRef` is unset, so the integration
/// branch comes from the chain, and every rung of the chain `origin` could
/// name is gone: `origin/HEAD` (a symbolic ref, deleted as one) and
/// `refs/remotes/origin/develop`. Fails unless `wsx.baseRef` then reads
/// as unset and `git rev-parse --verify --quiet` exits 1 on each rung,
/// `origin/next` included.
fn lose_integration_rungs(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["config", "--local", "--unset", "wsx.baseRef"])?;
    let probe = fixture.git(WORK, ["config", "--get", "wsx.baseRef"])?;
    if probe.status.code() != Some(1) {
        return Err(format!(
            "git config --get wsx.baseRef exited {:?}, not 1",
            probe.status.code()
        ));
    }
    fixture.git(
        WORK,
        [
            "symbolic-ref",
            "--delete",
            "--quiet",
            "refs/remotes/origin/HEAD",
        ],
    )?;
    fixture.git_ok(WORK, ["update-ref", "-d", "refs/remotes/origin/develop"])?;
    for rung in [
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/develop",
        "refs/remotes/origin/next",
    ] {
        let probe = fixture.git(WORK, ["rev-parse", "--verify", "--quiet", rung])?;
        if probe.status.code() != Some(1) {
            return Err(format!(
                "git rev-parse --verify {rung} exited {:?}, not 1",
                probe.status.code()
            ));
        }
    }
    Ok(())
}

/// Fixture steps, devflow layout: `branches_from_develop`, then `develop`
/// gains a commit adding `.planning/l.md` in the develop checkout,
/// `wsx.sourceBranch` is set to `develop` and `lose_integration_rungs`.
fn develop_as_workspace_without_integration(fixture: &mut Fixture) -> Result<(), String> {
    branches_from_develop(fixture)?;
    fixture.write(DEVELOP_CHECKOUT, b".planning/l.md", b"l\n")?;
    fixture.commit(DEVELOP_CHECKOUT, b"chore: add l.md\n")?;
    fixture.git_ok(WORK, ["config", "--local", "wsx.sourceBranch", "develop"])?;
    lose_integration_rungs(fixture)
}

/// Fixture steps, devflow layout: `develop_and_workspace_ahead`, then
/// `lose_integration_rungs`.
fn workspace_ahead_without_integration(fixture: &mut Fixture) -> Result<(), String> {
    develop_and_workspace_ahead(fixture)?;
    lose_integration_rungs(fixture)
}

/// D-10 with D-11 holds a missing integration ref until a checked ref needs
/// it, but the exemption it keeps is the workspace branch's, and a
/// workspace branch named like a rung of the integration chain may be the
/// integration branch itself. With `wsx.sourceBranch=develop` and no rung
/// listed, a push of `develop` carrying `.planning/l.md` refuses as
/// `workspace_is_integration` (exit 4), as `resolve` refuses it when the
/// ref is there.
#[test]
fn workspace_branch_named_like_a_missing_integration_rung_refuses() {
    let (_dirs, fixture) = direct_fixture(
        "workspace_is_missing_rung",
        RepoConfig::devflow(),
        develop_as_workspace_without_integration,
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let input = origin_push_input(&fixture, "refs/heads/develop", "refs/heads/develop")
        .unwrap_or_else(|err| panic!("{err}"));
    let refused =
        run_pre_push_in(&fixture, DEVELOP_CHECKOUT, &input).unwrap_or_else(|err| panic!("{err}"));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(
        refused.exit,
        Some(4),
        "the push of develop refuses; stdout: {}; stderr: {stderr}",
        String::from_utf8_lossy(&refused.stdout)
    );
    assert!(
        stderr.contains(
            "the workspace branch develop is also the integration branch \
             (refs/remotes/origin/develop)"
        ),
        "the refusal names the workspace branch as the integration branch: {stderr}"
    );
}

/// Control for the test above: with the same rungs gone, `workspace/dev`
/// one commit ahead and carrying `.planning/ahead.md`, pushed to `origin`,
/// the push remote, is still exempt and reads no range (exit 0).
#[test]
fn workspace_branch_stays_exempt_with_every_integration_rung_missing() {
    let (_dirs, fixture) = direct_fixture(
        "workspace_exempt_no_rung",
        RepoConfig::devflow(),
        workspace_ahead_without_integration,
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let input = origin_push_input(
        &fixture,
        "refs/heads/workspace/dev",
        "refs/heads/workspace/dev",
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let passed = run_pre_push_in(&fixture, WORK, &input).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        passed.exit,
        Some(0),
        "control: the workspace push passes; stderr: {}",
        String::from_utf8_lossy(&passed.stderr)
    );
    assert!(
        passed.stdout.starts_with(NOTHING_CHECKED_WSX),
        "control: nothing was checked: {}",
        String::from_utf8_lossy(&passed.stdout)
    );
}

scenarios! {
    self_test: oracle, rust_enabled;
    workspace_branch_ahead_is_exempt: oracle, rust_enabled;
    quoted_non_ascii_name: oracle, rust_enabled;
    quoted_newline_name: oracle, rust_enabled;
    quoted_non_utf8_name: oracle, rust_enabled;
    unlisted_branch_pattern: oracle, rust_enabled;
    new_branch_without_own_commits: oracle, rust_enabled;
    merge_resolution_adds_personal_file: oracle, rust_enabled;
    name_prefix_is_not_personal: oracle, rust_enabled;
    fork_layout: oracle, rust_enabled;
    no_gsd_repo: oracle, rust_enabled;
    no_gsd_custom_personal_path: rust_only, rust_enabled;
    local_config_hook_runs_the_guard: oracle, rust_enabled;
    workspace_branch_to_the_base_remote_is_checked: oracle, rust_enabled;
    two_refs_one_leaking_refuses: oracle, rust_enabled;
    empty_personal_tree_is_refused: oracle, rust_enabled;
    add_then_remove_in_one_range: oracle, rust_enabled;
    rename_into_personal_path: oracle, rust_enabled;
    rename_out_of_personal_path: oracle, rust_enabled;
    remote_old_value_bounds_the_range: oracle, rust_enabled;
    integration_history_is_outside_the_range: oracle, rust_enabled;
    range_not_bounded_by_workspace_refs: oracle, rust_enabled;
    empty_personal_tree_in_the_range_is_refused: oracle, rust_enabled;
    delete_passes_unchecked: oracle, rust_enabled;
    annotated_tag_is_checked: oracle, rust_enabled;
    unfetched_remote_object_refuses: oracle, rust_enabled;
    injected_internal_error_refuses: oracle, rust_enabled;
    missing_base_ref_refuses: oracle, rust_enabled;
    no_base_remote_refuses: oracle, rust_enabled;
}
