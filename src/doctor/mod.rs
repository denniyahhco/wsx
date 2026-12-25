//! `wsx doctor`: what is wrong with a repository's wsx setup (STAT-02).
//!
//! It reads the Git version first. Below the runtime floor that is the only
//! git child (D-20). Otherwise it classifies the hook registration, resolves
//! the model once and judges it with the evaluation `wsx check` runs
//! (`check::run_on`), so a clean doctor implies a clean check (D-11, D-23).
//! Every read is local: nothing is fetched, written or locked.
//!
//! `assemble` makes every decision about what is a finding, in what order,
//! and what was skipped.

pub mod report;

use crate::check;
use crate::git::{self, Git, GitVersion, RegistrationState, Repo};
use crate::model;

/// One thing wrong with the repository or its environment.
#[derive(Debug)]
pub enum Finding {
    /// The installed Git misses a requirement (D-18).
    GitRequirement {
        /// The requirement missed.
        requirement: &'static git::GitRequirement,
        /// The version as Git printed it, vendor suffix included.
        found: String,
    },
    /// No hook is registered; `wsx install-hooks` fixes it.
    HooksNotInstalled,
    /// Records under the reserved hook names that `wsx install-hooks` would
    /// refuse to touch.
    HooksConflict(Vec<git::HookRecord>),
    /// A problem `wsx check` reports, unchanged (D-11).
    Divergence(check::Problem),
}

impl Finding {
    /// The finding's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Finding::GitRequirement { requirement, .. } => requirement.name,
            Finding::HooksNotInstalled => "hooks_not_installed",
            Finding::HooksConflict(_) => "hooks_conflict",
            Finding::Divergence(problem) => problem.kind.name(),
        }
    }
}

/// A check that did not run because of a finding (D-16).
#[derive(Debug)]
pub struct Skipped {
    /// The check's name.
    pub check: &'static str,
    /// The kind of the finding that stopped it.
    pub blocked_by: &'static str,
    /// Why that finding stops it.
    pub reason: String,
}

/// What one doctor run found. A field is `None` when its read did not run.
#[derive(Debug)]
pub struct Report {
    /// The Git version as printed, vendor suffix included.
    pub version: String,
    /// Whether local config names the workspace branch.
    pub configured: Option<bool>,
    /// The hook registration.
    pub registration: Option<RegistrationState>,
    /// The integration branch's full ref, which divergence lines name.
    pub integration: Option<Vec<u8>>,
    /// What the check made of `core.hooksPath`. One it cannot judge is noted
    /// here and is no finding (D-12).
    pub hooks: Option<check::HookStatus>,
    /// Every finding, in D-10's order.
    pub findings: Vec<Finding>,
    /// Every check that did not run.
    pub skipped: Vec<Skipped>,
}

impl Report {
    /// Whether the repository is healthy.
    pub fn healthy(&self) -> bool {
        true
    }
}

/// What a run reads once Git meets the runtime floor.
struct Readings {
    registration: RegistrationState,
    check: check::Report,
}

/// Diagnoses `repo`.
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let dir = repo.worktree().unwrap_or(repo.git_dir());
    git.classify_hooks(dir)?;
    assemble(git.version(dir)?, || unreachable!("the stub reads nothing"))
}

/// The report of `version` and of what `read` gives.
fn assemble<E>(
    version: &GitVersion,
    _read: impl FnOnce() -> Result<Readings, E>,
) -> Result<Report, E> {
    Ok(Report {
        version: version.reported.clone(),
        configured: None,
        registration: None,
        integration: None,
        hooks: None,
        findings: Vec::new(),
        skipped: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::convert::Infallible;
    use std::path::PathBuf;

    use proptest::prelude::*;
    use proptest::test_runner::Config;

    use super::*;
    use crate::check::{HookStatus, Problem, ProblemKind, Staleness};
    use crate::git::testing::{
        self, Scratch, T0, TICK, commit_all, fake_git, fake_git_log, git_ok, real_git, sh_quote,
        write,
    };
    use crate::git::{HookConflict, HookRecord, ObjectId};
    use crate::model::Integration;

    /// The checks a Git below the floor stops, in the order they are listed.
    const CHECKS: [&str; 4] = ["hook_registration", "base_ref", "divergence", "hook_modes"];

    /// The config every property here takes. No failure file: the container
    /// mounts the checkout read-only.
    pub(super) fn property_config() -> Config {
        Config {
            cases: 2048,
            failure_persistence: None,
            ..Config::default()
        }
    }

    /// Everything a diagnosis depends on.
    #[derive(Clone, Debug)]
    pub(super) struct Input {
        pub version: GitVersion,
        pub registration: RegistrationState,
        pub problems: Vec<Problem>,
    }

    impl Input {
        /// The kinds of the Git requirements the version misses, spelled with
        /// the released minimums so a changed table row fails here.
        fn unmet(&self) -> &'static [&'static str] {
            match self.version.parsed {
                Some(pair) if pair >= (2, 55) => &[],
                Some(pair) if pair >= (2, 54) => &["git_runtime"],
                _ => &["git_runtime", "git_config_hooks"],
            }
        }

        /// The diagnosis, and whether it asked for more than the version.
        fn diagnose(&self) -> (Report, bool) {
            let asked = Cell::new(false);
            let full_ref = b"refs/remotes/origin/develop";
            let report = assemble(&self.version, || {
                asked.set(true);
                Ok::<_, Infallible>(Readings {
                    registration: self.registration.clone(),
                    check: check::Report {
                        configured: true,
                        workspace_branch: b"workspace/dev".to_vec(),
                        workspace_tip: ObjectId::for_test(&"1".repeat(40)),
                        integration: Integration {
                            branch: b"develop".to_vec(),
                            full_ref: full_ref.to_vec(),
                            tip: ObjectId::for_test(&"2".repeat(40)),
                        },
                        staleness: Staleness::unread(full_ref, 0),
                        integration_merged: true,
                        hooks: HookStatus::NotSet,
                        problems: self.problems.clone(),
                    },
                })
            });
            let Ok(report) = report;
            (report, asked.get())
        }

        pub(super) fn report(&self) -> Report {
            self.diagnose().0
        }
    }

    /// A Git version, most often beside the two minimums, or a text that is
    /// none, which may hold an escape byte.
    fn version() -> impl Strategy<Value = GitVersion> {
        let pair = prop_oneof![3 => (Just(2u32), 52u32..=57), 1 => (0u32..=5, 0u32..=200)];
        let rest = r"\.[0-9]{1,3}(\.vendor\.[0-9])?";
        prop_oneof![
            6 => (pair, rest).prop_map(|((major, minor), rest)| GitVersion {
                reported: format!("{major}.{minor}{rest}"),
                parsed: Some((major, minor)),
            }),
            1 => "[a-z \x1b]{0,12}".prop_map(|reported| GitVersion {
                reported,
                parsed: None,
            }),
        ]
    }

    /// Bytes as a config key, an origin or a path may hold them.
    fn raw() -> impl Strategy<Value = Vec<u8>> {
        prop_oneof![
            "[a-z./]{1,12}".prop_map(String::into_bytes),
            prop::collection::vec(any::<u8>(), 1..12),
        ]
    }

    fn registration() -> impl Strategy<Value = RegistrationState> {
        let conflict = prop::sample::select(vec![
            HookConflict::Foreign,
            HookConflict::OtherOrigin,
            HookConflict::Repeated,
            HookConflict::Partial,
        ]);
        let record =
            (raw(), raw(), raw(), conflict).prop_map(|(scope, origin, key, conflict)| HookRecord {
                scope,
                origin,
                key,
                conflict,
            });
        prop_oneof![
            2 => Just(RegistrationState::Exact),
            1 => Just(RegistrationState::Absent),
            1 => prop::collection::vec(record, 1..=4).prop_map(RegistrationState::Conflict),
        ]
    }

    /// Check's problems in any order, not only the one check sorts them in.
    fn problems() -> impl Strategy<Value = Vec<Problem>> {
        let kind = prop::sample::select(vec![
            ProblemKind::UndeclaredAdded,
            ProblemKind::UndeclaredModified,
            ProblemKind::UndeclaredDeleted,
            ProblemKind::StaleOnly,
            ProblemKind::StaleModified,
            ProblemKind::RedundantBuiltin,
            ProblemKind::HookNotExecutable,
        ]);
        let problem = (kind, raw(), prop::option::of("[a-z ]{1,12}"))
            .prop_map(|(kind, path, detail)| Problem { kind, path, detail });
        prop_oneof![
            1 => Just(Vec::new()),
            1 => prop::collection::vec(problem, 1..=5),
        ]
    }

    pub(super) fn input() -> impl Strategy<Value = Input> {
        (version(), registration(), problems()).prop_map(|(version, registration, problems)| {
            Input {
                version,
                registration,
                problems,
            }
        })
    }

    proptest! {
        #![proptest_config(property_config())]

        /// D-10: the findings are the ones the input calls for and no other,
        /// each with what it was found on: Git requirements in table order,
        /// the hook registration, then check's problems as check gave them.
        /// Below the floor nothing else is read (D-20).
        #[test]
        fn problems_keep_one_fixed_order(input in input()) {
            let (report, asked) = input.diagnose();
            let mut kinds = input.unmet().to_vec();
            let supported = kinds.is_empty();
            if supported {
                kinds.extend(match input.registration {
                    RegistrationState::Exact => None,
                    RegistrationState::Absent => Some("hooks_not_installed"),
                    RegistrationState::Conflict(_) => Some("hooks_conflict"),
                });
                kinds.extend(input.problems.iter().map(|problem| problem.kind.name()));
            }
            let found: Vec<&str> = report.findings.iter().map(Finding::kind).collect();
            prop_assert_eq!(found, kinds);
            prop_assert_eq!(asked, supported);
            let mut divergence = Vec::new();
            for finding in report.findings {
                match finding {
                    Finding::GitRequirement { found, .. } => {
                        prop_assert_eq!(&found, &input.version.reported);
                    }
                    Finding::HooksNotInstalled => {}
                    Finding::HooksConflict(records) => {
                        let given = RegistrationState::Conflict(records);
                        prop_assert_eq!(&given, &input.registration);
                    }
                    Finding::Divergence(problem) => divergence.push(problem),
                }
            }
            if supported {
                prop_assert_eq!(divergence, input.problems);
            }
        }

        /// D-16, D-17: healthy is decided by the input alone: a supported
        /// Git, an exact registration and no problem. Every check that did
        /// not run is listed with the kind of a finding in the same report.
        #[test]
        fn a_skipped_check_never_reads_as_healthy(input in input()) {
            let report = input.report();
            let supported = input.unmet().is_empty();
            let sound = supported
                && input.registration == RegistrationState::Exact
                && input.problems.is_empty();
            prop_assert_eq!(report.healthy(), sound);
            if report.healthy() {
                prop_assert!(report.findings.is_empty(), "{:?}", report.findings);
                prop_assert!(report.skipped.is_empty(), "{:?}", report.skipped);
            }
            let skipped: Vec<&str> = report.skipped.iter().map(|skip| skip.check).collect();
            prop_assert_eq!(skipped, if supported { &[][..] } else { &CHECKS[..] });
            for skip in &report.skipped {
                prop_assert!(
                    report.findings.iter().any(|finding| finding.kind() == skip.blocked_by),
                    "{skip:?} names no finding"
                );
            }
        }
    }

    /// `<root>/work` with no remote and no hook registration:
    /// `workspace/dev`, checked out, is `develop` with nothing added.
    fn repository(scratch: &Scratch) -> PathBuf {
        let work = scratch.root.join("work");
        let ok = |result: Result<Vec<u8>, String>| result.unwrap_or_else(|err| panic!("{err}"));
        std::fs::create_dir_all(&work).expect("create the repository's directory");
        ok(git_ok(scratch, &work, ["init", "-q", "-b", "develop"]));
        write(&work.join("a.txt"), b"a\n").expect("write a file");
        commit_all(scratch, &work, "develop", T0).expect("commit to develop");
        ok(git_ok(
            scratch,
            &work,
            ["switch", "-q", "-c", "workspace/dev"],
        ));
        write(&work.join(".wsx.conf"), b"").expect("write the manifest");
        commit_all(scratch, &work, "manifest", T0 + TICK).expect("commit the manifest");
        work
    }

    /// `run` in a fresh `repository` whose git answers `version` to
    /// `--version` and is the real one otherwise, with every call it made.
    fn run_on_git(version: &str) -> (Result<Report, model::Error>, Vec<String>) {
        let scratch = Scratch::new("doctor-git").expect("create scratch");
        let work = repository(&scratch);
        let body = format!(
            "if [ \"$*\" = --version ]; then echo 'git version {version}'; exit 0; fi\n\
             exec {} \"$@\"",
            sh_quote(&real_git())
        );
        let env = fake_git(&scratch, &body);
        let repo = Repo::discover(&work).expect("discover the repository");
        let report = run(&repo, &Git::for_repo(env, &repo));
        (report, fake_git_log(&scratch))
    }

    /// D-20: below the floor `--version` is the only git child, and what it
    /// stops is listed. Control: the same repository with a supported Git is
    /// read further and has its own finding.
    #[test]
    fn an_unsupported_git_runs_nothing_else() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (report, calls) = run_on_git("2.54.0.vendor.1");
        assert!(
            matches!(
                &report,
                Ok(Report { findings, .. }) if matches!(
                    findings.as_slice(),
                    [Finding::GitRequirement { requirement, found }]
                        if requirement.name == "git_runtime" && found == "2.54.0.vendor.1"
                )
            ),
            "{report:?}"
        );
        let report = report.expect("matched above");
        let skipped: Vec<(&str, &str)> = report
            .skipped
            .iter()
            .map(|skip| (skip.check, skip.blocked_by))
            .collect();
        assert_eq!(skipped, CHECKS.map(|check| (check, "git_runtime")));
        assert_eq!(
            (report.configured, report.registration, report.hooks),
            (None, None, None)
        );
        assert_eq!(calls, ["--version"]);

        let (report, calls) = run_on_git("2.55.0");
        let report = report.expect("a supported Git is not refused");
        let kinds: Vec<&str> = report.findings.iter().map(Finding::kind).collect();
        assert_eq!(kinds, ["hooks_not_installed"]);
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert!(calls.len() > 1, "control: {calls:?}");
    }
}
