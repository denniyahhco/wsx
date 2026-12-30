//! Hook command scenarios (plan 11-01): `wsx pre-commit` and `wsx
//! install-hooks` run in a repository with no GSD, devflow or agent files,
//! each against its devflow-layout counterpart (IF-02, D-15).
//!
//! Both are Rust-only: devflow has no pre-commit guard and no command that
//! registers config hooks. The real-Git installed-hook behaviour is pinned by
//! the contract tests (`contract::installed_hook_refuses_a_protected_commit`);
//! these scenarios show the commands read no agent file.
//!
//! Isolation: every scenario builds its fixture in its own
//! `harness-hooks-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the hermetic
//! environment.

use crate::action::Action;
use crate::fixture::{Fixture, RepoConfig, WORK};
use crate::outcome::{FilesExpect, Outcome, RefExpect, RefsExpect, Tip, config_entry};
use crate::scenario::{Case, CaseKind, OracleSide, Role, Scenario};
use crate::sync::no_change;

/// Why no hook scenario records the oracle.
const NO_ORACLE_HOOKS: &str = "devflow has no pre-commit guard and no command that registers \
                               config hooks";

/// A branch no default or configured rule protects or keeps personal paths
/// off.
const FEATURE_BRANCH: &str = "feature/hook-probe";

/// Every ref the work repository holds once `feature_branch` has run, in both
/// layouts.
const REFS: [&str; 6] = [
    "refs/heads/develop",
    "refs/heads/feature/hook-probe",
    "refs/heads/workspace/dev",
    "refs/remotes/origin/HEAD",
    "refs/remotes/origin/develop",
    "refs/remotes/origin/workspace/dev",
];

/// The four records `wsx install-hooks` registers (HOOK-01, D-02).
pub const REGISTRATION: [(&str, &str); 4] = [
    ("hook.wsx-pre-commit.command", "wsx pre-commit"),
    ("hook.wsx-pre-commit.event", "pre-commit"),
    ("hook.wsx-pre-push.command", "wsx pre-push"),
    ("hook.wsx-pre-push.event", "pre-push"),
];

/// An install that added exactly the four records: exit 0, every ref
/// unchanged, no commit and no worktree file touched.
fn installed() -> Outcome {
    Outcome {
        exit: 0,
        refs: RefsExpect::Exactly {
            refs: REFS
                .iter()
                .map(|name| RefExpect {
                    name: (*name).to_owned(),
                    tip: Tip::Unchanged,
                })
                .collect(),
            config_added: REGISTRATION
                .iter()
                .map(|(key, value)| config_entry(key, value))
                .collect(),
        },
        new_commits: Vec::new(),
        files: FilesExpect::Unchanged,
    }
}

/// Fixture step: `feature/hook-probe` checked out in the workspace checkout,
/// from its current tip.
fn feature_branch(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["checkout", "--quiet", "-b", FEATURE_BRANCH])?;
    Ok(())
}

/// The pre-commit guard on an unprotected feature branch with nothing
/// staged, in a repo with no GSD, devflow or agent files. The expectation
/// comes from GUARD-05 and IF-02: no rule applies to the branch, so the
/// commit may go on (exit 0), nothing moves and no agent file is read.
/// Rust-only: devflow has no pre-commit guard.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn pre_commit_no_gsd_repo() -> Scenario {
    let guard = |config: RepoConfig| {
        Case::new(
            config,
            feature_branch,
            Action::PreCommit {
                checkout: WORK.to_owned(),
            },
        )
        .expect(no_change(0))
        .rust_stdout(b"is not a protected branch, so the commit may go on")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_HOOKS,
        })
    };
    Scenario::new("pre_commit_no_gsd_repo", guard(RepoConfig::no_gsd()))
        .control(Role::Counterpart, guard(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}

/// Installing the hooks in a repo with no GSD, devflow or agent files. The
/// expectation comes from HOOK-01 and IF-02: the registration is absent, so
/// the installer adds exactly its four records to the repository's own
/// config (exit 0), moving no ref and touching no worktree file, and reads no
/// agent file. Rust-only: devflow has no command that registers config hooks.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn install_hooks_no_gsd_repo() -> Scenario {
    let install = |config: RepoConfig| {
        Case::new(
            config,
            feature_branch,
            Action::InstallHooks {
                checkout: WORK.to_owned(),
                uninstall: false,
            },
        )
        .expect(installed())
        .rust_stdout(b"registered hook.wsx-pre-commit and hook.wsx-pre-push")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_HOOKS,
        })
    };
    Scenario::new("install_hooks_no_gsd_repo", install(RepoConfig::no_gsd()))
        .control(Role::Counterpart, install(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}

scenarios! {
    pre_commit_no_gsd_repo: rust_only, rust_enabled;
    install_hooks_no_gsd_repo: rust_only, rust_enabled;
}
