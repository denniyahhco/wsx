//! The doctor scenario (plan 13-09): `wsx doctor` runs in a repository with
//! no GSD, devflow or agent files, against its devflow-layout counterpart
//! (STAT-02, IF-02).
//!
//! It is Rust-only: devflow has no command that diagnoses a repository's
//! setup. What doctor finds is pinned by the contract tests
//! (`contract::doctor_is_quiet_when_healthy`); this scenario shows the command
//! changes nothing and needs no agent file.
//!
//! Isolation: the scenario builds its fixture in its own
//! `harness-doctor-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the hermetic
//! environment.

use crate::action::Action;
use crate::fixture::{Fixture, RepoConfig, WORK};
use crate::hooks::REGISTRATION;
use crate::scenario::{Case, CaseKind, OracleSide, Role, Scenario};
use crate::sync::no_change;

/// Why no doctor scenario records the oracle.
const NO_ORACLE_DOCTOR: &str = "devflow has no command that diagnoses a repository's setup";

/// Fixture step: the four records `wsx install-hooks` registers, written with
/// git.
fn registered(fixture: &mut Fixture) -> Result<(), String> {
    for (key, value) in REGISTRATION {
        fixture.git_ok(WORK, ["config", "--local", key, value])?;
    }
    Ok(())
}

/// Doctor in a healthy repo with no GSD, devflow or agent files. The
/// expectation comes from STAT-02 and IF-02: with the hooks registered and
/// every difference declared there is nothing to report (exit 0), and no ref,
/// config entry or file changes.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn doctor_no_gsd_repo() -> Scenario {
    let doctor = |config: RepoConfig| {
        Case::new(
            config,
            registered,
            Action::Doctor {
                checkout: WORK.to_owned(),
            },
        )
        .expect(no_change(0))
        .rust_stdout(b"wsx doctor: healthy, no problems found")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_DOCTOR,
        })
    };
    Scenario::new("doctor_no_gsd_repo", doctor(RepoConfig::no_gsd()))
        .control(Role::Counterpart, doctor(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}

scenarios! {
    doctor_no_gsd_repo: rust_only, rust_enabled;
}
