//! Scenarios, the `scenarios!` registry macro, the scenario rules and the
//! runner.
//!
//! A scenario is a subject case (repo config, fixture steps, an abstract
//! action and an explicit expected outcome) under a name, plus control cases.
//! `scenarios!` turns a module's list of scenario functions into one test
//! module per scenario, holding `oracle()` and `rust()`, plus a `registry()` of
//! every scenario it declares. A disabled Rust side is generated with
//! `#[ignore = "<reason>"]`, so nextest reports it as skipped and a filter
//! selecting only it fails with "no tests to run" instead of passing over zero
//! tests.
//!
//! The runner validates the scenario against the scenario rules, then, for
//! the subject and each control, builds the case's scratch tree, environment
//! and fixture, snapshots, runs the side's adapter at the action instant,
//! snapshots again, and judges the run. A failure fails the test with the
//! differences in plain words, and the observed outcome in scenario syntax.

use std::ffi::OsString;
use std::fmt;

use crate::action::Action;
use crate::env::{Env, ScenarioDirs, hermetic_env, inherited_env};
use crate::fixture::{ACTION_TIME, Fixture, RepoConfig, dated};
use crate::oracle::{self, ActionRun, OracleCopy};
use crate::outcome::{
    Field, FilesExpect, Mismatch, Outcome, RefExpect, RefsExpect, Snapshot, Tip, compare, observe,
    observed, with_rust_refs,
};
use crate::rust;

/// Fixture steps run after the preset is built.
pub type FixtureFn = fn(&mut Fixture) -> Result<(), String>;

/// Variables a case adds to its action's environment, built from the built
/// fixture (paths under its root, for example).
pub type ActionEnvFn = fn(&Fixture) -> Vec<(OsString, OsString)>;

/// How a case's expected outcome relates to what the oracle does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    /// The oracle does what wsx is expected to do.
    Parity,
    /// The oracle has a defect wsx fixes: its run differs from the expected
    /// outcome, and the case records what it does instead.
    Fixed { defect: &'static str },
    /// wsx refuses on purpose: the expected outcome is a refusal.
    Regression { reason: &'static str },
}

/// What the oracle side of a case is judged against.
#[derive(Clone, Debug, PartialEq)]
pub enum OracleSide {
    /// The expected outcome. Legal only beside an explicit `.expect(..)`.
    SameAsExpected,
    /// What the oracle was observed to do, for a `fixed:` or `regression:`
    /// case. It survives the oracle's deletion as the evidence of the defect.
    Recorded(Outcome),
    /// The oracle has no counterpart for this case; only a Rust-only scenario
    /// may say so.
    NotImplemented { why: &'static str },
}

/// One fixture, action and expected outcome.
pub struct Case {
    pub config: RepoConfig,
    pub fixture: FixtureFn,
    pub action: Action,
    /// Required: `validate` rejects a case without one.
    pub expected: Option<Outcome>,
    pub class: Class,
    pub oracle: OracleSide,
    /// Bytes the oracle's stderr must contain: the reason it refuses. An exit
    /// code alone matches every failure with the same code, so `validate`
    /// requires one wherever the oracle side is judged against a non-zero
    /// exit. Checked on the oracle side only: wsx words its own messages, and
    /// `rust_stderr` pins those.
    pub oracle_stderr: Option<&'static [u8]>,
    /// Bytes wsx's stderr must contain: its reason for refusing, checked on
    /// the Rust side. `validate_entry` requires one for every case expecting
    /// a non-zero exit once the scenario's Rust side is enabled.
    pub rust_stderr: Option<&'static [u8]>,
    /// Bytes wsx's stdout must contain, checked on the Rust side: wsx prints
    /// its verdict on stdout, and git push hands a config-based pre-push
    /// hook's stdout to its own stdout, so a verdict pinned on stderr would
    /// never match.
    pub rust_stdout: Option<&'static [u8]>,
    /// Variables added to the action's environment on both sides, after the
    /// action instant's dates; the fixture build never sees them.
    pub action_env: Option<ActionEnvFn>,
    /// Refs only wsx writes, such as sync's record ref: judged on the Rust
    /// side only, each replacing the expected entry of its name or added
    /// beside the list. The oracle side never sees them.
    pub rust_refs: Vec<RefExpect>,
}

impl Case {
    pub fn new(config: RepoConfig, fixture: FixtureFn, action: Action) -> Case {
        Case {
            config,
            fixture,
            action,
            expected: None,
            class: Class::Parity,
            oracle: OracleSide::SameAsExpected,
            oracle_stderr: None,
            rust_stderr: None,
            rust_stdout: None,
            action_env: None,
            rust_refs: Vec::new(),
        }
    }

    /// States the outcome the action must produce.
    pub fn expect(mut self, outcome: Outcome) -> Case {
        self.expected = Some(outcome);
        self
    }

    /// States how the expected outcome relates to the oracle's (default
    /// Parity).
    pub fn class(mut self, class: Class) -> Case {
        self.class = class;
        self
    }

    /// States what the oracle side is judged against (default
    /// SameAsExpected).
    pub fn oracle(mut self, oracle: OracleSide) -> Case {
        self.oracle = oracle;
        self
    }

    /// States bytes the oracle's stderr must contain, byte for byte.
    pub fn oracle_stderr(mut self, reason: &'static [u8]) -> Case {
        self.oracle_stderr = Some(reason);
        self
    }

    /// States bytes wsx's stderr must contain, byte for byte.
    pub fn rust_stderr(mut self, reason: &'static [u8]) -> Case {
        self.rust_stderr = Some(reason);
        self
    }

    /// States bytes wsx's stdout must contain, byte for byte: where wsx's
    /// verdict goes, and so, through a config-based pre-push hook, git push's
    /// stdout.
    pub fn rust_stdout(mut self, verdict: &'static [u8]) -> Case {
        self.rust_stdout = Some(verdict);
        self
    }

    /// Adds the variables `vars` builds to the action's environment only.
    pub fn action_env(mut self, vars: ActionEnvFn) -> Case {
        self.action_env = Some(vars);
        self
    }

    /// States refs only wsx writes, expected on the Rust side only.
    pub fn rust_refs(mut self, refs: Vec<RefExpect>) -> Case {
        self.rust_refs = refs;
        self
    }
}

/// What a control case is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// A case a guard must refuse: shows the guard can fail.
    KnownPositive,
    /// A case a guard must let through: shows the guard can pass.
    Clean,
    /// A HARN-06 case's counterpart: the same situation without the property
    /// under test, which must come out differently.
    Counterpart,
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Role::KnownPositive => write!(f, "known-positive"),
            Role::Clean => write!(f, "clean"),
            Role::Counterpart => write!(f, "counterpart"),
        }
    }
}

/// The HARN-06 case kinds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CaseKind {
    Merges,
    SquashMerged,
    ForkLayout,
    ScopedAndUnscoped,
    NoGsd,
    PathNames,
    ExistingPrBranch,
}

impl fmt::Display for CaseKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = match self {
            CaseKind::Merges => "merge commits",
            CaseKind::SquashMerged => "squash-merged PRs",
            CaseKind::ForkLayout => "fork layout",
            CaseKind::ScopedAndUnscoped => "scoped and unscoped commits in one cut",
            CaseKind::NoGsd => "no-GSD repo",
            CaseKind::PathNames => "non-ASCII, newline and non-UTF-8 path names",
            CaseKind::ExistingPrBranch => "existing PR branch with extra commits",
        };
        write!(f, "{words}")
    }
}

/// A control case and its role.
pub struct Control {
    pub role: Role,
    pub case: Case,
}

/// A named subject case with its controls.
pub struct Scenario {
    pub name: &'static str,
    pub subject: Case,
    pub controls: Vec<Control>,
    /// The HARN-06 case kind the scenario covers, if any.
    pub harn06: Option<CaseKind>,
}

impl Scenario {
    pub fn new(name: &'static str, subject: Case) -> Scenario {
        Scenario {
            name,
            subject,
            controls: Vec::new(),
            harn06: None,
        }
    }

    /// Adds a control case, run after the subject on the same side.
    pub fn control(mut self, role: Role, case: Case) -> Scenario {
        self.controls.push(Control { role, case });
        self
    }

    /// Tags the scenario with the HARN-06 case kind it covers.
    pub fn harn06(mut self, kind: CaseKind) -> Scenario {
        self.harn06 = Some(kind);
        self
    }
}

/// Which implementation runs the action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Oracle,
    Rust,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Side::Oracle => write!(f, "oracle"),
            Side::Rust => write!(f, "Rust"),
        }
    }
}

/// How a scenario is registered: with an oracle test, or Rust-only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Oracle,
    RustOnly,
}

/// One registered scenario, as `scenarios!` records it.
pub struct Entry {
    /// The module that declares it, e.g. `sync`.
    pub module: &'static str,
    pub name: &'static str,
    /// Why the Rust side is disabled, or `None` once it is enabled.
    pub rust_disabled: Option<&'static str>,
    pub kind: Kind,
    pub build: fn() -> Scenario,
}

/// Which case of a scenario a rejection concerns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CaseRef {
    Subject,
    /// The n-th control, counting from 1.
    Control(usize),
}

impl fmt::Display for CaseRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaseRef::Subject => write!(f, "the subject"),
            CaseRef::Control(n) => write!(f, "control {n}"),
        }
    }
}

/// A rule of success criterion 4 or HARN-05 that a scenario breaks.
#[derive(Clone, Debug, PartialEq)]
pub enum Rejection {
    NoExplicitExpectation(CaseRef),
    FixedWithoutRecordedOracle(CaseRef),
    FixedRecordMatchesExpected(CaseRef),
    RegressionNotARefusal(CaseRef),
    RecordedWithoutDifferenceClass(CaseRef),
    GuardWithoutKnownPositive,
    GuardWithoutCleanControl,
    KnownPositiveNotRefused(CaseRef),
    CleanControlRefused(CaseRef),
    OracleKindWithoutOracleSide { case: CaseRef, why: &'static str },
    RustOnlyWithOracleSide(CaseRef),
    Harn06WithoutControl(CaseKind),
    OracleRefusalWithoutReason(CaseRef),
    RustRefusalWithoutReason(CaseRef),
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::NoExplicitExpectation(case) => write!(
                f,
                "{case} states no expected outcome; every case needs an explicit \
                 .expect(Outcome {{ .. }}), so none passes by agreeing with the oracle alone"
            ),
            Rejection::FixedWithoutRecordedOracle(case) => write!(
                f,
                "{case} is fixed: but records no oracle outcome; a fixed: case must record \
                 what the oracle actually does, with .oracle(OracleSide::Recorded(..))"
            ),
            Rejection::FixedRecordMatchesExpected(case) => write!(
                f,
                "{case} is fixed: but its recorded oracle outcome equals its expected outcome; \
                 a fixed: case must record what the oracle actually does, and that must differ \
                 from what wsx is expected to do"
            ),
            Rejection::RegressionNotARefusal(case) => write!(
                f,
                "{case} is regression: but does not expect a refusal; a regression: case must \
                 expect a non-zero exit, refs unchanged, no new commit and no rust_refs"
            ),
            Rejection::RecordedWithoutDifferenceClass(case) => write!(
                f,
                "{case} records an oracle outcome but is a parity case; only a fixed: or \
                 regression: case may record one"
            ),
            Rejection::GuardWithoutKnownPositive => write!(
                f,
                "the subject runs a guard, but no known-positive control shows the guard \
                 refusing"
            ),
            Rejection::GuardWithoutCleanControl => write!(
                f,
                "the subject runs a guard, but no clean control shows the guard letting a \
                 clean case through"
            ),
            Rejection::KnownPositiveNotRefused(case) => write!(
                f,
                "{case} is a known-positive control expected to pass; it must expect a refusal \
                 (a non-zero exit)"
            ),
            Rejection::CleanControlRefused(case) => write!(
                f,
                "{case} is a clean control expected to refuse; it must expect exit 0"
            ),
            Rejection::OracleKindWithoutOracleSide { case, why } => write!(
                f,
                "{case} has no oracle side ({why}), but the scenario is registered with an \
                 oracle test; register it rust_only"
            ),
            Rejection::RustOnlyWithOracleSide(case) => write!(
                f,
                "{case} claims an oracle side, but the scenario is registered rust_only; its \
                 oracle side must be OracleSide::NotImplemented"
            ),
            Rejection::Harn06WithoutControl(kind) => write!(
                f,
                "the scenario covers the HARN-06 case \"{kind}\" but has no control; a HARN-06 \
                 case needs at least one"
            ),
            Rejection::OracleRefusalWithoutReason(case) => write!(
                f,
                "{case}'s oracle side is judged against a non-zero exit but states no reason; \
                 an exit code matches every failure with the same code, so pin the oracle's \
                 stderr with .oracle_stderr(b\"..\")"
            ),
            Rejection::RustRefusalWithoutReason(case) => write!(
                f,
                "{case} expects a non-zero exit but states no reason for the enabled Rust \
                 side; an exit code matches every failure with the same code, so pin wsx's \
                 stderr with .rust_stderr(b\"..\")"
            ),
        }
    }
}

/// Whether `action` is a guard, which must be shown both refusing and passing.
pub fn is_guard(action: &Action) -> bool {
    matches!(action, Action::Check { .. } | Action::PrePush { .. })
}

/// A scenario's cases, subject first, each with its control role.
fn cases_of(scenario: &Scenario) -> Vec<(CaseRef, Option<Role>, &Case)> {
    let controls = scenario
        .controls
        .iter()
        .enumerate()
        .map(|(index, control)| {
            (
                CaseRef::Control(index + 1),
                Some(control.role),
                &control.case,
            )
        });
    std::iter::once((CaseRef::Subject, None, &scenario.subject))
        .chain(controls)
        .collect()
}

/// A refusal: non-zero exit, refs unchanged and no new commit.
fn is_refusal(outcome: &Outcome) -> bool {
    outcome.exit != 0 && outcome.refs == RefsExpect::Unchanged && outcome.new_commits.is_empty()
}

/// The rules on one case's expectation, class and oracle record.
fn outcome_rules(which: CaseRef, case: &Case) -> Vec<Rejection> {
    let mut found = Vec::new();
    let expected = case.expected.as_ref();
    if expected.is_none() {
        found.push(Rejection::NoExplicitExpectation(which));
    }
    match (&case.class, &case.oracle) {
        (Class::Fixed { .. }, OracleSide::Recorded(record)) => {
            if expected == Some(record) {
                found.push(Rejection::FixedRecordMatchesExpected(which));
            }
        }
        (Class::Fixed { .. }, _) => found.push(Rejection::FixedWithoutRecordedOracle(which)),
        (Class::Regression { .. }, _) => {
            if expected.is_some_and(|outcome| !is_refusal(outcome) || !case.rust_refs.is_empty()) {
                found.push(Rejection::RegressionNotARefusal(which));
            }
        }
        (Class::Parity, OracleSide::Recorded(_)) => {
            found.push(Rejection::RecordedWithoutDifferenceClass(which));
        }
        (Class::Parity, _) => {}
    }
    found
}

/// A guard subject's missing control roles, matched by role, not position.
fn guard_rules(scenario: &Scenario) -> Vec<Rejection> {
    if !is_guard(&scenario.subject.action) {
        return Vec::new();
    }
    let has = |role| scenario.controls.iter().any(|control| control.role == role);
    let mut found = Vec::new();
    if !has(Role::KnownPositive) {
        found.push(Rejection::GuardWithoutKnownPositive);
    }
    if !has(Role::Clean) {
        found.push(Rejection::GuardWithoutCleanControl);
    }
    found
}

/// A known-positive control must expect a refusal, a clean one exit 0.
fn control_direction(which: CaseRef, role: Option<Role>, case: &Case) -> Option<Rejection> {
    let exit = case.expected.as_ref()?.exit;
    match role? {
        Role::KnownPositive if exit == 0 => Some(Rejection::KnownPositiveNotRefused(which)),
        Role::Clean if exit != 0 => Some(Rejection::CleanControlRefused(which)),
        _ => None,
    }
}

/// A case whose oracle side is judged against a non-zero exit must pin the
/// oracle's reason with a non-empty `oracle_stderr`.
fn reason_rule(which: CaseRef, case: &Case) -> Option<Rejection> {
    if matches!(case.oracle, OracleSide::NotImplemented { .. }) || case.expected.is_none() {
        return None;
    }
    let refuses = oracle_target(case).exit != 0;
    let pinned = case.oracle_stderr.is_some_and(|reason| !reason.is_empty());
    (refuses && !pinned).then_some(Rejection::OracleRefusalWithoutReason(which))
}

/// Once the Rust side is enabled, a case expecting a non-zero exit must pin
/// wsx's reason with a non-empty `rust_stderr`.
fn rust_reason_rule(which: CaseRef, case: &Case) -> Option<Rejection> {
    let refuses = case.expected.as_ref()?.exit != 0;
    let pinned = case.rust_stderr.is_some_and(|reason| !reason.is_empty());
    (refuses && !pinned).then_some(Rejection::RustRefusalWithoutReason(which))
}

/// A case's oracle side must match how the scenario is registered.
fn kind_rule(kind: Kind, which: CaseRef, case: &Case) -> Option<Rejection> {
    match (kind, &case.oracle) {
        (Kind::Oracle, OracleSide::NotImplemented { why }) => {
            Some(Rejection::OracleKindWithoutOracleSide { case: which, why })
        }
        (Kind::RustOnly, OracleSide::SameAsExpected | OracleSide::Recorded(_)) => {
            Some(Rejection::RustOnlyWithOracleSide(which))
        }
        _ => None,
    }
}

/// Checks `scenario`, registered as `kind`, against the scenario rules
/// (success criterion 4 and HARN-05), and returns every rejection found, in
/// rule order.
pub fn validate(kind: Kind, scenario: &Scenario) -> Result<(), Vec<Rejection>> {
    let cases = cases_of(scenario);
    let mut rejections: Vec<Rejection> = cases
        .iter()
        .flat_map(|&(which, _, case)| outcome_rules(which, case))
        .collect();
    rejections.extend(guard_rules(scenario));
    rejections.extend(
        cases
            .iter()
            .filter_map(|&(which, role, case)| control_direction(which, role, case)),
    );
    rejections.extend(
        cases
            .iter()
            .filter_map(|&(which, _, case)| kind_rule(kind, which, case)),
    );
    if let Some(case_kind) = scenario.harn06
        && scenario.controls.is_empty()
    {
        rejections.push(Rejection::Harn06WithoutControl(case_kind));
    }
    rejections.extend(
        cases
            .iter()
            .filter_map(|&(which, _, case)| reason_rule(which, case)),
    );
    if rejections.is_empty() {
        Ok(())
    } else {
        Err(rejections)
    }
}

/// Checks `scenario`, registered as `entry`, against `validate`'s rules and,
/// when `entry`'s Rust side is enabled (`rust_enabled` in `scenarios!`), the
/// Rust side's: every case expecting a non-zero exit pins wsx's reason.
pub fn validate_entry(entry: &Entry, scenario: &Scenario) -> Result<(), Vec<Rejection>> {
    let mut rejections = validate(entry.kind, scenario).err().unwrap_or_default();
    if entry.rust_disabled.is_none() {
        rejections.extend(
            cases_of(scenario)
                .iter()
                .filter_map(|&(which, _, case)| rust_reason_rule(which, case)),
        );
    }
    if rejections.is_empty() {
        Ok(())
    } else {
        Err(rejections)
    }
}

/// The outcome a case's oracle run is compared with: the expected outcome
/// for a parity case, the recorded one for a `fixed:` case, and for a
/// `regression:` case the recorded one when there is one (the oracle may share
/// a deliberate refusal), else the expected outcome.
pub fn oracle_target(case: &Case) -> &Outcome {
    match (&case.class, &case.oracle) {
        (Class::Fixed { .. } | Class::Regression { .. }, OracleSide::Recorded(record)) => record,
        _ => expected_of(case),
    }
}

/// A validated case's expected outcome.
fn expected_of(case: &Case) -> &Outcome {
    case.expected
        .as_ref()
        .expect("validate rejects a case without an expected outcome before it runs")
}

/// The snapshots around one action and the action's own run.
pub struct CaseRun {
    pub before: Snapshot,
    pub after: Snapshot,
    pub run: ActionRun,
}

/// Why a case's run fails.
#[derive(Debug)]
pub enum CaseFailure {
    /// The run differs from the outcome the side is judged against.
    Mismatches(Vec<Mismatch>),
    /// A `fixed:` case's oracle run meets its expected outcome.
    FixedPassesOnOracle,
}

impl fmt::Display for CaseFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaseFailure::Mismatches(mismatches) => {
                write!(
                    f,
                    "the run differs from the outcome it is judged against ({} differences):",
                    mismatches.len()
                )?;
                for (index, mismatch) in mismatches.iter().enumerate() {
                    write!(f, "\n  {}. {mismatch}", index + 1)?;
                }
                Ok(())
            }
            CaseFailure::FixedPassesOnOracle => write!(
                f,
                "the oracle's run meets the expected outcome, so it does not show this fixed: \
                 case's defect; a fixed: case must fail on the oracle"
            ),
        }
    }
}

/// Judges `case`'s `run` on `side`. The Rust side is compared with the
/// expected outcome plus the case's `rust_refs`, its stderr must contain the case's `rust_stderr` and
/// its stdout the case's `rust_stdout`.
/// On the oracle side a `fixed:` case's run is compared with
/// the expected outcome first: if that comparison is clean the oracle already
/// does what wsx is expected to do, and the case fails whatever its record
/// holds. Otherwise, and for every other case, the oracle run is compared with
/// `oracle_target`, and its stderr must contain the case's `oracle_stderr`.
pub fn judge(side: Side, case: &Case, run: &CaseRun) -> Result<(), CaseFailure> {
    let against = |target: &Outcome| compare(target, &run.before, &run.after, run.run.exit);
    let rust_target;
    let target = match side {
        Side::Rust => {
            rust_target = with_rust_refs(expected_of(case), &case.rust_refs, &run.before);
            &rust_target
        }
        Side::Oracle => {
            if matches!(case.class, Class::Fixed { .. }) && against(expected_of(case)).is_empty() {
                return Err(CaseFailure::FixedPassesOnOracle);
            }
            oracle_target(case)
        }
    };
    let mut mismatches = against(target);
    let reason = match side {
        Side::Oracle => case.oracle_stderr,
        Side::Rust => case.rust_stderr,
    };
    if let Some(reason) = reason
        && !contains(&run.run.stderr, reason)
    {
        mismatches.push(Mismatch {
            field: Field::Stderr,
            expected: format!("containing \"{}\"", reason.escape_ascii()),
            got: format!("\"{}\"", run.run.stderr.escape_ascii()),
        });
    }
    if side == Side::Rust
        && let Some(verdict) = case.rust_stdout
        && !contains(&run.run.stdout, verdict)
    {
        mismatches.push(Mismatch {
            field: Field::Stdout,
            expected: format!("containing \"{}\"", verdict.escape_ascii()),
            got: format!("\"{}\"", run.run.stdout.escape_ascii()),
        });
    }
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(CaseFailure::Mismatches(mismatches))
    }
}

/// Whether `haystack` holds `needle` as a contiguous run of bytes.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty()
        || haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

/// The module that declares a generated scenario module, from the generated
/// module's `module_path!()` (`harness::sync::self_test` gives `sync`).
pub fn declaring_module(path: &'static str) -> &'static str {
    path.rsplit("::").nth(1).unwrap_or(path)
}

/// Declares scenarios. Each `name: oracle, rust = "<reason>";` generates
/// `pub mod name` with `#[test] fn oracle()` and an ignored `#[test] fn rust()`;
/// `name: oracle, rust_enabled;` generates both tests unignored, and
/// `name: rust_only, rust = "<reason>";` generates only the ignored `rust()`.
/// `name` must also be a `fn name() -> Scenario` in the invoking module. Every
/// generated test validates its scenario with `validate_entry` before running
/// it; under `rust_enabled` that also requires a `rust_stderr` reason on every
/// case expecting a non-zero exit. The invocation
/// also defines `registry()`, listing every scenario it declares; `scenarios! {}`
/// declares none.
macro_rules! scenarios {
    (@kind oracle) => {
        crate::scenario::Kind::Oracle
    };
    (@kind rust_only) => {
        crate::scenario::Kind::RustOnly
    };
    (@oracle oracle) => {
        #[test]
        fn oracle() {
            crate::scenario::run(crate::scenario::Side::Oracle, &entry());
        }
    };
    (@oracle rust_only) => {};
    (@disabled rust $why:literal) => {
        Some($why)
    };
    (@disabled rust_enabled) => {
        None
    };
    (@rust rust $why:literal) => {
        #[test]
        #[ignore = $why]
        fn rust() {
            crate::scenario::run(crate::scenario::Side::Rust, &entry());
        }
    };
    (@rust rust_enabled) => {
        #[test]
        fn rust() {
            crate::scenario::run(crate::scenario::Side::Rust, &entry());
        }
    };
    ($($name:ident : $kind:ident, $rust:ident $(= $why:literal)? ;)*) => {
        $(
            pub mod $name {
                pub fn entry() -> crate::scenario::Entry {
                    crate::scenario::Entry {
                        module: crate::scenario::declaring_module(module_path!()),
                        name: stringify!($name),
                        rust_disabled: scenarios!(@disabled $rust $($why)?),
                        kind: scenarios!(@kind $kind),
                        build: super::$name,
                    }
                }

                scenarios!(@oracle $kind);
                scenarios!(@rust $rust $($why)?);
            }
        )*

        /// Every scenario this module declares.
        pub fn registry() -> Vec<crate::scenario::Entry> {
            vec![$($name::entry()),*]
        }
    };
}

/// Runs `entry`'s scenario on `side` in the hermetic environment built from
/// the test process's own environment.
pub fn run(side: Side, entry: &Entry) {
    run_with_env(side, entry, &|dirs| hermetic_env(&inherited_env(), dirs));
}

/// Runs `entry`'s scenario on `side` with the environment `make_env` builds,
/// and panics with `try_run_with_env`'s report unless every case passes.
pub fn run_with_env(side: Side, entry: &Entry, make_env: &dyn Fn(&ScenarioDirs) -> Env) {
    if let Err(report) = try_run_with_env(side, entry, make_env) {
        panic!("{report}");
    }
}

/// The report's name for a case: `subject` or `<role> control <n>`.
fn case_name(which: CaseRef, role: Option<Role>) -> String {
    match (which, role) {
        (CaseRef::Control(n), Some(role)) => format!("{role} control {n}"),
        _ => "subject".to_owned(),
    }
}

/// The report's class label: empty for Parity.
fn class_label(class: Class) -> String {
    match class {
        Class::Parity => String::new(),
        Class::Fixed { defect } => format!(" (fixed: {defect})"),
        Class::Regression { reason } => format!(" (regression: {reason})"),
    }
}

/// One failing case's report entry.
fn failure_entry(label: &str, case: &Case, failure: &CaseFailure, run: &CaseRun) -> String {
    match failure {
        CaseFailure::FixedPassesOnOracle => format!("{label}: {failure}"),
        CaseFailure::Mismatches(_) => format!(
            "{label}: {failure}\n\naction: {action}\nstdout of the action:\n{stdout}\n\
             stderr of the action:\n{stderr}\nobserved outcome, in scenario syntax:\n{observed:#?}",
            action = case.action,
            stdout = String::from_utf8_lossy(&run.run.stdout),
            stderr = String::from_utf8_lossy(&run.run.stderr),
            observed = observed(&run.before, &run.after, run.run.exit),
        ),
    }
}

/// Validates `entry`'s scenario, then runs its subject and each control, each
/// in its own scratch tree, on `side` with the environment `make_env` builds.
/// Returns the rejections, or a report with one entry per failing case,
/// instead of panicking: `<module>::<name>, <case><class>: <failure>`.
pub fn try_run_with_env(
    side: Side,
    entry: &Entry,
    make_env: &dyn Fn(&ScenarioDirs) -> Env,
) -> Result<(), String> {
    let id = format!("{}::{}", entry.module, entry.name);
    let scenario = (entry.build)();
    if scenario.name != entry.name {
        return Err(format!(
            "{id}: its function builds a scenario named {:?}",
            scenario.name
        ));
    }
    validate_entry(entry, &scenario).map_err(|rejections| {
        let listed: Vec<String> = rejections
            .iter()
            .map(|rejection| format!("  - {rejection}"))
            .collect();
        format!("{id} breaks the scenario rules:\n{}", listed.join("\n"))
    })?;
    let failures: Vec<String> = cases_of(&scenario)
        .into_iter()
        .filter_map(|(which, role, case)| {
            let label = format!(
                "{id}, {}{}",
                case_name(which, role),
                class_label(case.class)
            );
            match run_case(side, entry, case, make_env) {
                Err(err) => Some(format!("{label}: {err}")),
                Ok(run) => judge(side, case, &run)
                    .err()
                    .map(|failure| failure_entry(&label, case, &failure, &run)),
            }
        })
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n\n"))
    }
}

/// Builds `case`'s scratch tree (named after `entry`), environment and fixture,
/// runs `side`'s adapter at the action instant and observes before and after.
/// Does not compare; returns the error a fixture step or the adapter hit.
pub fn run_case(
    side: Side,
    entry: &Entry,
    case: &Case,
    make_env: &dyn Fn(&ScenarioDirs) -> Env,
) -> Result<CaseRun, String> {
    let dirs = ScenarioDirs::new(entry.module, entry.name)?;
    let env = make_env(&dirs);
    let mut fixture = Fixture::new(&dirs, env.clone(), case.config.clone())
        .map_err(|err| format!("building the fixture preset failed: {err}"))?;
    (case.fixture)(&mut fixture).map_err(|err| format!("a fixture step failed: {err}"))?;
    let copy = match side {
        Side::Oracle => Some(OracleCopy::prepare(&dirs, &env)?),
        Side::Rust => None,
    };
    let before = observe(&fixture, None)?;
    let vars = case.action_env.map(|vars| vars(&fixture));
    let action_env = with_action_vars(dated(&env, ACTION_TIME), vars);
    let run = match &copy {
        Some(copy) => oracle::run(&case.action, &fixture, copy, &action_env),
        None => rust::run(&case.action, &fixture, &action_env),
    }
    .map_err(|err| format!("the {side} adapter produced no run: {err}"))?;
    let after = observe(&fixture, Some(&before))?;
    Ok(CaseRun { before, after, run })
}

/// `env` followed by the case's action variables, when it has any.
fn with_action_vars(mut env: Env, vars: Option<Vec<(OsString, OsString)>>) -> Env {
    env.extend(vars.into_iter().flatten());
    env
}

/// Every registered entry names the module that declares it and the scenario
/// its builder returns, so a later lookup by name finds the right scenario.
/// A scenario module must register at least one scenario
/// (`registry::every_scenario_module_registers_a_scenario`); a scenario
/// function it defines but leaves out of `scenarios!` is unused, which
/// `clippy -D warnings` already rejects.
#[test]
fn registry_entries_match_their_scenarios() {
    let registries = crate::registries();
    let mut registered = 0;
    for (module, entries) in &registries {
        for entry in entries {
            assert_eq!(
                entry.module, *module,
                "scenario {} is registered by module {module}",
                entry.name
            );
            assert_eq!(
                (entry.build)().name,
                entry.name,
                "the builder of {module}::{} returns a scenario of another name",
                entry.name
            );
            registered += 1;
        }
    }
    let all = crate::all_scenarios();
    assert_eq!(
        all.len(),
        registered,
        "all_scenarios() concatenates every registry"
    );
    let entry = |module, name| {
        all.iter()
            .find(|entry| entry.module == module && entry.name == name)
            .unwrap_or_else(|| panic!("{module}::{name} is registered"))
    };
    assert_eq!(entry("cut", "self_test").rust_disabled, None);
    assert_eq!(
        entry("signing", "sync_merge_signed").rust_disabled,
        Some("Rust side not enabled until phase 7")
    );
}

/// A module with no scenarios yet.
mod empty {
    scenarios! {}
}

/// `scenarios! {}` expands, without warnings, to an empty registry.
#[test]
fn an_empty_scenario_list_registers_nothing() {
    assert!(empty::registry().is_empty());
}

// ------------------------------------------------------------ scenario rules
//
// Synthetic scenarios: validation never builds a fixture, so the fixture
// function does nothing and the outcomes are small literals.

/// The defect text of every synthetic and real `fixed:` case below.
const DEFECT: &str = "the oracle leaves the workspace branch behind";

/// Fixture step that does nothing.
fn no_steps(_: &mut Fixture) -> Result<(), String> {
    Ok(())
}

/// Exit 0, nothing changed.
fn passes() -> Outcome {
    Outcome {
        exit: 0,
        refs: RefsExpect::Unchanged,
        new_commits: Vec::new(),
        files: FilesExpect::Unchanged,
    }
}

/// The reason every synthetic refusal pins on its oracle side.
const REASON: &[u8] = b"refused";

/// Exit 1, nothing changed: a refusal.
fn refuses() -> Outcome {
    Outcome {
        exit: 1,
        ..passes()
    }
}

fn sync_case() -> Case {
    Case::new(
        RepoConfig::devflow(),
        no_steps,
        Action::Sync {
            checkout: crate::fixture::WORK.to_owned(),
        },
    )
}

fn pre_push_case() -> Case {
    Case::new(
        RepoConfig::devflow(),
        no_steps,
        Action::PrePush {
            checkout: crate::fixture::WORK.to_owned(),
            remote: "origin".to_owned(),
            updates: Vec::new(),
        },
    )
}

/// A guard scenario's subject: a push the guard lets through.
fn guard_subject() -> Case {
    pre_push_case().expect(passes())
}

#[test]
fn rejects_fixed_matching_expected_on_oracle() {
    let case = sync_case()
        .expect(passes())
        .class(Class::Fixed { defect: DEFECT })
        .oracle(OracleSide::Recorded(passes()));
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("copy", case)),
        Err(vec![Rejection::FixedRecordMatchesExpected(
            CaseRef::Subject
        )])
    );
}

#[test]
fn rejects_scenario_without_explicit_expectation() {
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("bare", sync_case())),
        Err(vec![Rejection::NoExplicitExpectation(CaseRef::Subject)])
    );
}

#[test]
fn rejects_fixed_without_recorded_oracle_outcome() {
    let case = sync_case()
        .expect(passes())
        .class(Class::Fixed { defect: DEFECT });
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("unrecorded", case)),
        Err(vec![Rejection::FixedWithoutRecordedOracle(
            CaseRef::Subject
        )])
    );
}

#[test]
fn rejects_regression_that_is_not_a_refusal() {
    let reason = "wsx refuses a sync onto a dirty checkout";
    let proceeds = sync_case()
        .expect(passes())
        .class(Class::Regression { reason });
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("proceeds", proceeds)),
        Err(vec![Rejection::RegressionNotARefusal(CaseRef::Subject)])
    );
    let refusal = sync_case()
        .expect(refuses())
        .oracle_stderr(REASON)
        .class(Class::Regression { reason });
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("refusal", refusal)),
        Ok(())
    );
}

fn regression_refusal(outcome: Outcome) -> Case {
    sync_case()
        .expect(outcome)
        .oracle_stderr(REASON)
        .rust_stderr(REASON)
        .class(Class::Regression {
            reason: "wsx refuses a sync onto a dirty checkout",
        })
}

#[test]
fn rejects_a_regression_with_a_rust_ref_overlay() {
    let check = |case| validate(Kind::Oracle, &Scenario::new("regression", case));
    let write = case_with_record().rust_refs;
    let mut shared = refuses();
    shared.refs = RefsExpect::exactly(write.clone());
    let rejected = Err(vec![Rejection::RegressionNotARefusal(CaseRef::Subject)]);
    assert_eq!(check(regression_refusal(shared)), rejected);
    assert_eq!(check(regression_refusal(refuses())), Ok(()));
    assert_eq!(
        check(regression_refusal(refuses()).rust_refs(write)),
        rejected
    );
}

#[test]
fn rejects_a_regression_counterpart_with_a_rust_ref_overlay() {
    for disabled in [None, Some("Rust disabled")] {
        let entry = refusal_entry(disabled);
        let check = |control| {
            let scenario = Scenario::new("refusal", sync_case().expect(passes()))
                .control(Role::Counterpart, control);
            validate_entry(&entry, &scenario)
        };
        assert_eq!(check(regression_refusal(refuses())), Ok(()));
        assert_eq!(
            check(regression_refusal(refuses()).rust_refs(case_with_record().rust_refs)),
            Err(vec![Rejection::RegressionNotARefusal(CaseRef::Control(1))])
        );
    }
}

#[test]
fn rejects_recorded_oracle_outcome_under_parity() {
    let case = sync_case()
        .expect(passes())
        .oracle(OracleSide::Recorded(refuses()));
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("recorded", case)),
        Err(vec![Rejection::RecordedWithoutDifferenceClass(
            CaseRef::Subject
        )])
    );
}

#[test]
fn rejects_guard_without_known_positive() {
    let scenario = Scenario::new("guard", guard_subject())
        .control(Role::Clean, pre_push_case().expect(passes()));
    assert_eq!(
        validate(Kind::Oracle, &scenario),
        Err(vec![Rejection::GuardWithoutKnownPositive])
    );
}

#[test]
fn rejects_guard_without_clean_control() {
    let scenario = Scenario::new("guard", guard_subject()).control(
        Role::KnownPositive,
        pre_push_case().expect(refuses()).oracle_stderr(REASON),
    );
    assert_eq!(
        validate(Kind::Oracle, &scenario),
        Err(vec![Rejection::GuardWithoutCleanControl])
    );
}

#[test]
fn guard_with_no_controls_reports_both_missing_roles() {
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("guard", guard_subject())),
        Err(vec![
            Rejection::GuardWithoutKnownPositive,
            Rejection::GuardWithoutCleanControl,
        ])
    );
}

#[test]
fn rejects_known_positive_control_that_passes() {
    let scenario = Scenario::new("guard", guard_subject())
        .control(Role::KnownPositive, pre_push_case().expect(passes()))
        .control(Role::Clean, pre_push_case().expect(passes()));
    assert_eq!(
        validate(Kind::Oracle, &scenario),
        Err(vec![Rejection::KnownPositiveNotRefused(CaseRef::Control(
            1
        ))])
    );
}

#[test]
fn rejects_clean_control_that_refuses() {
    let scenario = Scenario::new("guard", guard_subject())
        .control(
            Role::KnownPositive,
            pre_push_case().expect(refuses()).oracle_stderr(REASON),
        )
        .control(
            Role::Clean,
            pre_push_case().expect(refuses()).oracle_stderr(REASON),
        );
    assert_eq!(
        validate(Kind::Oracle, &scenario),
        Err(vec![Rejection::CleanControlRefused(CaseRef::Control(2))])
    );
}

#[test]
fn rejects_oracle_kind_with_unimplemented_oracle_side() {
    let why = "devflow has no remove command";
    let case = sync_case()
        .expect(passes())
        .oracle(OracleSide::NotImplemented { why });
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("unimplemented", case)),
        Err(vec![Rejection::OracleKindWithoutOracleSide {
            case: CaseRef::Subject,
            why
        }])
    );
}

#[test]
fn rejects_rust_only_kind_with_an_oracle_side() {
    assert_eq!(
        validate(
            Kind::RustOnly,
            &Scenario::new("claims", sync_case().expect(passes()))
        ),
        Err(vec![Rejection::RustOnlyWithOracleSide(CaseRef::Subject)])
    );
    let unimplemented = sync_case()
        .expect(passes())
        .oracle(OracleSide::NotImplemented {
            why: "devflow has no remove command",
        });
    assert_eq!(
        validate(Kind::RustOnly, &Scenario::new("rust_only", unimplemented)),
        Ok(())
    );
}

#[test]
fn rejects_harn06_case_without_control() {
    let scenario = Scenario::new("merges", sync_case().expect(passes())).harn06(CaseKind::Merges);
    assert_eq!(
        validate(Kind::Oracle, &scenario),
        Err(vec![Rejection::Harn06WithoutControl(CaseKind::Merges)])
    );
}

#[test]
fn accepts_every_harn06_kind_with_a_counterpart() {
    let kinds = [
        CaseKind::Merges,
        CaseKind::SquashMerged,
        CaseKind::ForkLayout,
        CaseKind::ScopedAndUnscoped,
        CaseKind::NoGsd,
        CaseKind::PathNames,
        CaseKind::ExistingPrBranch,
    ];
    for kind in kinds {
        let with_control = Scenario::new("case", sync_case().expect(passes()))
            .harn06(kind)
            .control(
                Role::Counterpart,
                sync_case().expect(refuses()).oracle_stderr(REASON),
            );
        assert_eq!(
            validate(Kind::Oracle, &with_control),
            Ok(()),
            "{kind} with a counterpart"
        );
        let without = Scenario::new("case", sync_case().expect(passes())).harn06(kind);
        assert_eq!(
            validate(Kind::Oracle, &without),
            Err(vec![Rejection::Harn06WithoutControl(kind)]),
            "{kind} without a control"
        );
    }
}

#[test]
fn accepts_well_formed_parity_scenario() {
    assert_eq!(
        validate(
            Kind::Oracle,
            &Scenario::new("parity", sync_case().expect(passes()))
        ),
        Ok(())
    );
}

#[test]
fn accepts_guard_with_both_controls_in_either_order() {
    let clean_first = Scenario::new("guard", guard_subject())
        .control(Role::Clean, pre_push_case().expect(passes()))
        .control(
            Role::KnownPositive,
            pre_push_case().expect(refuses()).oracle_stderr(REASON),
        );
    assert_eq!(validate(Kind::Oracle, &clean_first), Ok(()));
    let known_positive_first = Scenario::new("guard", guard_subject())
        .control(
            Role::KnownPositive,
            pre_push_case().expect(refuses()).oracle_stderr(REASON),
        )
        .control(Role::Clean, pre_push_case().expect(passes()));
    assert_eq!(validate(Kind::Oracle, &known_positive_first), Ok(()));
}

/// An empty fixture snapshot: no refs, commits or files.
fn empty_snapshot() -> Snapshot {
    Snapshot {
        refs: Default::default(),
        ref_types: Default::default(),
        commits: Default::default(),
        blobs: Default::default(),
        new_commits: Vec::new(),
        files: Default::default(),
        checkouts: Default::default(),
        remote_refs: Default::default(),
        config: Vec::new(),
    }
}

#[test]
fn fixed_case_is_judged_against_its_recorded_oracle_outcome() {
    let case = sync_case()
        .expect(passes())
        .class(Class::Fixed { defect: DEFECT })
        .oracle(OracleSide::Recorded(refuses()));
    let (before, after) = (empty_snapshot(), empty_snapshot());
    // The observed run (exit 0, nothing changed) is exactly the expected one.
    assert!(compare(case.expected.as_ref().unwrap(), &before, &after, Some(0)).is_empty());
    assert_eq!(oracle_target(&case), &refuses());
    assert!(!compare(oracle_target(&case), &before, &after, Some(0)).is_empty());
}

// ------------------------------------------------- fixed: cases on the oracle

/// The subject of the registered scenario `module::name`.
fn registered_subject(module: &str, name: &str) -> Case {
    let entry = crate::all_scenarios()
        .into_iter()
        .find(|entry| entry.module == module && entry.name == name)
        .unwrap_or_else(|| panic!("{module}::{name} is registered"));
    (entry.build)().subject
}

/// `sync::self_test` as a `fixed:` case whose record is its own expected
/// outcome with the ref list reversed.
fn fixed_record_reordered() -> Scenario {
    let subject = registered_subject("sync", "self_test");
    let mut record = subject
        .expected
        .clone()
        .expect("self_test states an outcome");
    let RefsExpect::Exactly { refs, .. } = &mut record.refs else {
        panic!("self_test lists its refs");
    };
    refs.reverse();
    Scenario::new(
        "fixed_record_reordered",
        subject
            .class(Class::Fixed { defect: DEFECT })
            .oracle(OracleSide::Recorded(record)),
    )
}

/// `sync::already_up_to_date` as a `fixed:` case expecting exit
/// `expected_exit` with the devflow preset's five refs listed one by one,
/// recording the registered expectation (refs `Unchanged`) with exit
/// `record_exit`.
fn listed_refs_variant(name: &'static str, expected_exit: i32, record_exit: i32) -> Scenario {
    let subject = registered_subject("sync", "already_up_to_date");
    let registered = subject
        .expected
        .clone()
        .expect("already_up_to_date states an outcome");
    let listed = [
        "refs/heads/develop",
        "refs/heads/workspace/dev",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/develop",
        "refs/remotes/origin/workspace/dev",
    ]
    .map(|name| RefExpect {
        name: name.to_owned(),
        tip: Tip::Unchanged,
    });
    let expected = Outcome {
        exit: expected_exit,
        refs: RefsExpect::exactly(listed.to_vec()),
        ..registered.clone()
    };
    let record = Outcome {
        exit: record_exit,
        ..registered
    };
    Scenario::new(
        name,
        subject
            .expect(expected)
            .class(Class::Fixed { defect: DEFECT })
            .oracle(OracleSide::Recorded(record)),
    )
}

fn fixed_record_unchanged() -> Scenario {
    listed_refs_variant("fixed_record_unchanged", 0, 0)
}

fn fixed_case_differing() -> Scenario {
    listed_refs_variant("fixed_case_differing", 1, 0)
}

/// What the oracle's sync prints on stderr in `sync::already_up_to_date`: its
/// fetch's report line.
const FETCH_REPORT: &[u8] = b"-> FETCH_HEAD\n";

fn fixed_record_drift() -> Scenario {
    let mut scenario = listed_refs_variant("fixed_record_drift", 1, 2);
    scenario.subject = scenario.subject.oracle_stderr(FETCH_REPORT);
    scenario
}

/// An oracle-capable entry in module `scenario`, run on the oracle side only.
fn local_entry(name: &'static str, build: fn() -> Scenario) -> Entry {
    Entry {
        module: "scenario",
        name,
        rust_disabled: Some("a synthetic scenario runs on the oracle side only"),
        kind: Kind::Oracle,
        build,
    }
}

/// The hermetic environment every scenario runs in.
fn hermetic(dirs: &ScenarioDirs) -> Env {
    hermetic_env(&inherited_env(), dirs)
}

/// The one-line report of a `fixed:` case of this module whose oracle run
/// meets its expected outcome.
fn passes_on_oracle_report(name: &str) -> String {
    format!(
        "scenario::{name}, subject (fixed: {DEFECT}): {}",
        CaseFailure::FixedPassesOnOracle
    )
}

#[test]
fn fixed_record_reordering_expected_refs_fails_on_oracle() {
    let entry = local_entry("fixed_record_reordered", fixed_record_reordered);
    assert_eq!(validate(Kind::Oracle, &(entry.build)()), Ok(()));
    assert_eq!(
        try_run_with_env(Side::Oracle, &entry, &hermetic),
        Err(passes_on_oracle_report("fixed_record_reordered"))
    );
}

#[test]
fn fixed_record_using_unchanged_for_listed_refs_fails_on_oracle() {
    let entry = local_entry("fixed_record_unchanged", fixed_record_unchanged);
    assert_eq!(validate(Kind::Oracle, &(entry.build)()), Ok(()));
    assert_eq!(
        try_run_with_env(Side::Oracle, &entry, &hermetic),
        Err(passes_on_oracle_report("fixed_record_unchanged"))
    );
}

#[test]
fn fixed_case_differing_on_oracle_passes() {
    let entry = local_entry("fixed_case_differing", fixed_case_differing);
    assert_eq!(validate(Kind::Oracle, &(entry.build)()), Ok(()));
    assert_eq!(try_run_with_env(Side::Oracle, &entry, &hermetic), Ok(()));
}

#[test]
fn fixed_record_drift_fails_on_oracle() {
    let entry = Entry {
        module: "scenario",
        name: "fixed_record_drift",
        rust_disabled: None,
        kind: Kind::Oracle,
        build: fixed_record_drift,
    };
    let scenario = (entry.build)();
    assert_eq!(validate(Kind::Oracle, &scenario), Ok(()));
    let case = &scenario.subject;
    let run = run_case(Side::Oracle, &entry, case, &hermetic).expect("the oracle runs the sync");
    let Err(CaseFailure::Mismatches(mismatches)) = judge(Side::Oracle, case, &run) else {
        panic!("a fixed: case whose oracle run differs from its record fails with mismatches");
    };
    assert!(
        mismatches
            .iter()
            .any(|m| m.field == Field::Exit && m.expected == "2" && m.got == "0"),
        "the exit code is reported as expected 2, observed 0: {mismatches:#?}"
    );
}

/// `sync::already_up_to_date` with a counterpart control that runs the same
/// sync but wrongly expects exit 1.
fn with_failing_control() -> Scenario {
    let subject = registered_subject("sync", "already_up_to_date");
    let control = registered_subject("sync", "already_up_to_date");
    let wrong = Outcome {
        exit: 1,
        ..control
            .expected
            .clone()
            .expect("already_up_to_date states an outcome")
    };
    Scenario::new("with_failing_control", subject).control(
        Role::Counterpart,
        control.expect(wrong).oracle_stderr(FETCH_REPORT),
    )
}

#[test]
fn runner_runs_each_control_and_names_the_failing_one() {
    let entry = local_entry("with_failing_control", with_failing_control);
    let Err(report) = try_run_with_env(Side::Oracle, &entry, &hermetic) else {
        panic!("a scenario whose control fails must fail");
    };
    assert!(
        report.starts_with(
            "scenario::with_failing_control, counterpart control 1: the run differs from the \
             outcome it is judged against (1 differences):\n  1. exit code\n"
        ),
        "{report}"
    );
    assert!(!report.contains(", subject"), "{report}");
}

// ------------------------------------------------- the oracle's refusal reason

#[test]
fn rejects_oracle_refusal_without_reason() {
    let parity = sync_case().expect(refuses());
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("parity", parity)),
        Err(vec![Rejection::OracleRefusalWithoutReason(
            CaseRef::Subject
        )])
    );
    let recorded = sync_case()
        .expect(passes())
        .class(Class::Fixed { defect: DEFECT })
        .oracle(OracleSide::Recorded(refuses()));
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("recorded", recorded)),
        Err(vec![Rejection::OracleRefusalWithoutReason(
            CaseRef::Subject
        )])
    );
    let empty = sync_case().expect(refuses()).oracle_stderr(b"");
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("empty", empty)),
        Err(vec![Rejection::OracleRefusalWithoutReason(
            CaseRef::Subject
        )])
    );
}

#[test]
fn accepts_oracle_refusal_with_reason_and_rust_only_refusal_without() {
    let pinned = sync_case().expect(refuses()).oracle_stderr(REASON);
    assert_eq!(
        validate(Kind::Oracle, &Scenario::new("pinned", pinned)),
        Ok(())
    );
    let rust_only = sync_case()
        .expect(refuses())
        .oracle(OracleSide::NotImplemented {
            why: "devflow has no remove command",
        });
    assert_eq!(
        validate(Kind::RustOnly, &Scenario::new("rust_only", rust_only)),
        Ok(())
    );
}

/// `check::no_gsd_repo`'s known-positive control: the oracle refuses that
/// repository whether or not the planted `scratch/y.md` is there. Run without
/// the planted file, it still exits 1 with refs, commits and checkouts
/// unchanged, so only the pinned stderr tells the two runs apart.
#[test]
fn oracle_refusing_for_another_reason_fails_on_its_stderr() {
    let entry = crate::all_scenarios()
        .into_iter()
        .find(|entry| entry.module == "check" && entry.name == "no_gsd_repo")
        .expect("check::no_gsd_repo is registered");
    let mut scenario = (entry.build)();
    let control = scenario.controls.remove(0);
    assert_eq!(control.role, Role::KnownPositive);
    let planted = control.case;
    let run = run_case(Side::Oracle, &entry, &planted, &hermetic).expect("run with the file");
    assert!(
        judge(Side::Oracle, &planted, &run).is_ok(),
        "the control as registered passes on the oracle"
    );

    let unplanted = Case {
        fixture: no_steps,
        ..planted
    };
    let run = run_case(Side::Oracle, &entry, &unplanted, &hermetic).expect("run without it");
    let Err(CaseFailure::Mismatches(mismatches)) = judge(Side::Oracle, &unplanted, &run) else {
        panic!("a refusal for another reason must fail on the oracle");
    };
    let fields: Vec<Field> = mismatches.into_iter().map(|m| m.field).collect();
    assert_eq!(
        fields,
        [Field::Stderr],
        "only the stderr tells the runs apart"
    );
}

// ------------------------------------------------------ wsx's refusal reason

/// The scenario a synthetic entry builds: `sync::already_up_to_date`, whose
/// subject and a counterpart control each expect wsx to refuse, the control
/// with its reason pinned.
fn enabled_refusal() -> Scenario {
    let subject = registered_subject("sync", "already_up_to_date");
    let control = registered_subject("sync", "already_up_to_date");
    let refusal = |case: Case| {
        let expected = case
            .expected
            .clone()
            .expect("already_up_to_date states an outcome");
        case.expect(Outcome {
            exit: 1,
            ..expected
        })
        // A refusal never writes the successful sync's record.
        .rust_refs(Vec::new())
        .class(Class::Regression { reason: REGRESSION })
        .oracle_stderr(FETCH_REPORT)
    };
    Scenario::new("enabled_refusal", refusal(subject))
        .control(Role::Counterpart, refusal(control).rust_stderr(REASON))
}

/// Why `enabled_refusal` expects a refusal.
const REGRESSION: &str = "wsx refuses here on purpose";

/// `enabled_refusal` as registered with `rust_enabled` or with a disabled
/// Rust side.
fn refusal_entry(rust_disabled: Option<&'static str>) -> Entry {
    Entry {
        module: "scenario",
        name: "enabled_refusal",
        rust_disabled,
        kind: Kind::Oracle,
        build: enabled_refusal,
    }
}

#[test]
fn rejects_enabled_rust_refusal_without_reason() {
    let entry = refusal_entry(None);
    let mut scenario = (entry.build)();
    assert_eq!(
        validate_entry(&entry, &scenario),
        Err(vec![Rejection::RustRefusalWithoutReason(CaseRef::Subject)])
    );
    scenario.subject = scenario.subject.rust_stderr(b"");
    assert_eq!(
        validate_entry(&entry, &scenario),
        Err(vec![Rejection::RustRefusalWithoutReason(CaseRef::Subject)]),
        "an empty pin matches every stderr"
    );
    let Err(report) = try_run_with_env(Side::Rust, &entry, &hermetic) else {
        panic!("the runner validates the entry before running it");
    };
    assert!(
        report.contains(&Rejection::RustRefusalWithoutReason(CaseRef::Subject).to_string()),
        "{report}"
    );
}

#[test]
fn accepts_enabled_rust_refusal_with_reason_and_disabled_without() {
    let entry = refusal_entry(None);
    let mut scenario = (entry.build)();
    scenario.subject = scenario.subject.rust_stderr(REASON);
    assert_eq!(validate_entry(&entry, &scenario), Ok(()));
    let disabled = refusal_entry(Some("Rust side not enabled until phase 5"));
    assert_eq!(validate_entry(&disabled, &(disabled.build)()), Ok(()));
}

/// The Rust side is judged on `rust_stderr`, not on `oracle_stderr`. A real
/// oracle run of `check::no_gsd_repo`'s known-positive control stands in for
/// wsx's run: judged as the Rust side, it passes with its own stderr pinned
/// and fails on the stderr alone with another reason pinned.
#[test]
fn rust_side_is_judged_on_its_own_stderr() {
    let entry = registered_entry("check", "no_gsd_repo");
    let pinned = registered_control_case();
    let reason = pinned
        .oracle_stderr
        .expect("the known-positive control pins the oracle's reason");
    let run = run_case(Side::Oracle, &entry, &pinned, &hermetic).expect("run the control");

    let same = Case {
        rust_stderr: Some(reason),
        ..registered_control_case()
    };
    assert!(
        judge(Side::Rust, &same, &run).is_ok(),
        "the run's own reason, pinned for the Rust side, passes"
    );
    let other = Case {
        rust_stderr: Some(b"error: no .wsx.conf"),
        ..registered_control_case()
    };
    let Err(CaseFailure::Mismatches(mismatches)) = judge(Side::Rust, &other, &run) else {
        panic!("a Rust-side run refusing for another reason must fail");
    };
    let fields: Vec<Field> = mismatches.into_iter().map(|m| m.field).collect();
    assert_eq!(fields, [Field::Stderr], "only the stderr tells them apart");
}

/// The Rust side is judged on `rust_stdout` as well: a real oracle run of
/// `check::no_gsd_repo`'s known-positive control, its stdout replaced by one
/// verdict line, passes judged as the Rust side with that line (and its own
/// stderr) pinned, and fails on the stdout alone with another line pinned.
#[test]
fn rust_side_is_judged_on_its_own_stdout() {
    const VERDICT: &[u8] = b"wsx pre-push: no personal path in 0 checked refs\n";
    let entry = registered_entry("check", "no_gsd_repo");
    let pinned = registered_control_case();
    let reason = pinned
        .oracle_stderr
        .expect("the known-positive control pins the oracle's reason");
    let mut run = run_case(Side::Oracle, &entry, &pinned, &hermetic).expect("run the control");
    run.run.stdout = VERDICT.to_vec();

    let same = Case {
        rust_stderr: Some(reason),
        rust_stdout: Some(VERDICT),
        ..registered_control_case()
    };
    assert!(
        judge(Side::Rust, &same, &run).is_ok(),
        "the run's own stdout, pinned for the Rust side, passes"
    );
    let other = Case {
        rust_stderr: Some(reason),
        rust_stdout: Some(b"wsx pre-push: not configured for wsx"),
        ..registered_control_case()
    };
    let Err(CaseFailure::Mismatches(mismatches)) = judge(Side::Rust, &other, &run) else {
        panic!("a Rust-side run printing another verdict must fail");
    };
    let fields: Vec<Field> = mismatches.into_iter().map(|m| m.field).collect();
    assert_eq!(fields, [Field::Stdout], "only the stdout tells them apart");
}

/// A case's action variables reach the action's environment and nothing
/// else: without them the action env is the dated env, and with them it is
/// the dated env followed by exactly those pairs.
#[test]
fn action_env_reaches_only_the_action() {
    let dated_env: Env = vec![
        ("HOME".into(), "/scratch/home".into()),
        ("GIT_AUTHOR_DATE".into(), "@1 +0000".into()),
    ];
    assert_eq!(with_action_vars(dated_env.clone(), None), dated_env);
    let vars: Vec<(OsString, OsString)> = vec![
        ("WSX_SKIP".into(), "1".into()),
        ("GIT_NAMESPACE".into(), "wsx-test".into()),
    ];
    let mut expected = dated_env.clone();
    expected.extend(vars.clone());
    assert_eq!(with_action_vars(dated_env, Some(vars)), expected);
}

/// The registered entry `module::name`.
fn registered_entry(module: &str, name: &str) -> Entry {
    crate::all_scenarios()
        .into_iter()
        .find(|entry| entry.module == module && entry.name == name)
        .unwrap_or_else(|| panic!("{module}::{name} is registered"))
}

/// `check::no_gsd_repo`'s known-positive control case, freshly built.
fn registered_control_case() -> Case {
    let mut scenario = (registered_entry("check", "no_gsd_repo").build)();
    let control = scenario.controls.remove(0);
    assert_eq!(control.role, Role::KnownPositive);
    control.case
}

/// sync's record ref for the devflow preset's workspace branch.
const RECORD: &str = "refs/wsx/synced/workspace/dev";

/// A sync case expecting nothing changed on either side, plus, on the Rust
/// side, the record at the object `origin/develop` holds.
fn case_with_record() -> Case {
    sync_case().expect(passes()).rust_refs(vec![RefExpect {
        name: RECORD.to_owned(),
        tip: Tip::SameAs("refs/remotes/origin/develop".to_owned()),
    }])
}

/// A run, exit 0, whose snapshots bracket the record written at
/// `origin/develop`, as wsx's sync writes it.
fn run_writing_the_record(name: &str) -> CaseRun {
    let dirs = ScenarioDirs::new("scenario", name).expect("scenario dirs");
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture = Fixture::new(&dirs, env, RepoConfig::devflow()).expect("devflow fixture");
    let before = observe(&fixture, None).expect("observe before");
    fixture
        .git_ok(
            crate::fixture::WORK,
            ["update-ref", RECORD, "refs/remotes/origin/develop"],
        )
        .expect("write the record");
    let after = observe(&fixture, Some(&before)).expect("observe after");
    CaseRun {
        before,
        after,
        run: ActionRun {
            exit: Some(0),
            stdout: Vec::new(),
            stderr: Vec::new(),
        },
    }
}

/// The Rust side is judged with the case's `rust_refs`: the record it
/// writes is expected there.
#[test]
fn rust_refs_pass_the_rust_side() {
    let run = run_writing_the_record("rust_refs_rust_side");
    let verdict = judge(Side::Rust, &case_with_record(), &run);
    assert!(verdict.is_ok(), "{verdict:?}");
}

/// The oracle side never sees `rust_refs`: the same run is a ref the
/// expectation does not list.
#[test]
fn rust_refs_are_not_applied_to_the_oracle_side() {
    let run = run_writing_the_record("rust_refs_oracle_side");
    let Err(CaseFailure::Mismatches(mismatches)) = judge(Side::Oracle, &case_with_record(), &run)
    else {
        panic!("a record the oracle side does not expect must fail it");
    };
    let fields: Vec<Field> = mismatches.into_iter().map(|m| m.field).collect();
    assert_eq!(fields, [Field::RefSet]);
}
