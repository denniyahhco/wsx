//! Init scenarios (plan 12-01): `wsx init`'s preview in a repository with
//! no GSD, devflow or agent files, against its devflow-layout counterpart
//! (IF-02, D-15).
//!
//! Rust-only: devflow has no init command. The preview itself is pinned by
//! the black-box tests in `init`; this scenario shows the command reads no
//! agent file and writes nothing in either layout.
//!
//! Isolation: every scenario builds its fixture in its own
//! `harness-init_scenarios-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the
//! hermetic environment.

use crate::action::Action;
use crate::fixture::{Fixture, RepoConfig, WORK};
use crate::scenario::{Case, CaseKind, OracleSide, Role, Scenario};
use crate::sync::no_change;

/// Why no init scenario records the oracle.
const NO_ORACLE_INIT: &str = "devflow has no command that initializes a workspace";

/// Fixture step: nothing beyond the preset.
fn as_built(_fixture: &mut Fixture) -> Result<(), String> {
    Ok(())
}

/// The preview with nothing declared in an uninitialized repo with no GSD,
/// devflow or agent files. The expectation comes from INIT-01 and IF-02: the
/// layout's own added path is unclassified, so the preview is not ready
/// (exit 1), and it moves no ref, touches no worktree file and reads no
/// agent file. Rust-only: devflow has no init command.
///
/// Counterpart: the same in the uninitialized devflow layout, the same
/// outcome.
fn init_no_gsd_repo() -> Scenario {
    let preview = |config: RepoConfig| {
        Case::new(
            config,
            as_built,
            Action::Init {
                checkout: WORK.to_owned(),
                args: Vec::new(),
            },
        )
        .expect(no_change(1))
        .rust_stdout(b"wsx init: not ready")
        .rust_stderr(b": unclassified (declare: --only ")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_INIT,
        })
    };
    Scenario::new(
        "init_no_gsd_repo",
        preview(RepoConfig::no_gsd().uninitialized()),
    )
    .control(
        Role::Counterpart,
        preview(RepoConfig::devflow().uninitialized()),
    )
    .harn06(CaseKind::NoGsd)
}

scenarios! {
    init_no_gsd_repo: rust_only, rust_enabled;
}
