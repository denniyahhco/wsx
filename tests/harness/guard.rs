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

use crate::action::{Action, PushUpdate};
use crate::fixture::{Fixture, RepoConfig, WORK};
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
}
