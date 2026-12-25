//! The status scenario (plan 13-01): `wsx status` runs in a repository with no
//! GSD, devflow or agent files, against its devflow-layout counterpart
//! (STAT-01, IF-02).
//!
//! It is Rust-only: devflow has no command that reports a repository's state.
//! What the report says is pinned by the contract tests
//! (`contract::status_reports_the_resolved_model`); this scenario shows the
//! command changes nothing and needs no agent file.
//!
//! Isolation: the scenario builds its fixture in its own
//! `harness-status-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the hermetic
//! environment.

use crate::action::Action;
use crate::fixture::{RepoConfig, WORK};
use crate::scenario::{Case, CaseKind, OracleSide, Role, Scenario};
use crate::sync::no_change;

/// Why no status scenario records the oracle.
const NO_ORACLE_STATUS: &str = "devflow has no command that reports a repository's state";

/// Status in a repo with no GSD, devflow or agent files. The expectation
/// comes from STAT-01 and IF-02: the report names the configured workspace
/// branch (exit 0), and no ref, config entry or file changes.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn status_no_gsd_repo() -> Scenario {
    let status = |config: RepoConfig| {
        Case::new(
            config,
            |_| Ok(()),
            Action::Status {
                checkout: WORK.to_owned(),
            },
        )
        .expect(no_change(0))
        .rust_stdout(b"workspace branch: workspace/dev at ")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_STATUS,
        })
    };
    Scenario::new("status_no_gsd_repo", status(RepoConfig::no_gsd()))
        .control(Role::Counterpart, status(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}

scenarios! {
    status_no_gsd_repo: rust_only, rust_enabled;
}
