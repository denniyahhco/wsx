//! `wsx doctor`: what is wrong with a repository's wsx setup (STAT-02).
//!
//! It reads the Git version first. Below the runtime floor that is the only
//! git child (D-20). Otherwise it classifies the hook registration, reads
//! whether git has either hook event turned off (D-33), resolves
//! the model once and judges it with the evaluation `wsx check` runs
//! (`check::run_on`), so a clean doctor implies a clean check (D-11, D-23).
//! A missing integration ref is a finding that skips that evaluation (D-14).
//! Every read is local: nothing is fetched, from a partial clone's promisor
//! remote either (D-29), written or locked.
//!
//! `assemble` makes every decision about what is a finding, in what order,
//! and what was skipped.

pub mod report;

use crate::check;
use crate::git::{self, Git, GitVersion, RegistrationState, Repo};
use crate::model::{self, RepoModel};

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
    HooksConflict(git::HookConflicts),
    /// Git has the event turned off, so it runs none of its hooks, wsx's
    /// included (D-33).
    HookEventOff(git::HookEventOff),
    /// `WSX_SKIP=1` is set where doctor runs, so `wsx pre-push` checks
    /// nothing there (D-43).
    GuardBypassed,
    /// The integration ref does not exist here, so there is nothing to compare
    /// the workspace branch with (D-14).
    BaseRefMissing {
        /// The full name of every ref looked for.
        tried: Vec<Vec<u8>>,
        /// The base remote to fetch from, or `None` for a local branch.
        remote: Option<Vec<u8>>,
        /// The model's own message, which says what to do.
        detail: String,
    },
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
            Finding::HookEventOff(_) => "hook_event_disabled",
            Finding::GuardBypassed => "guard_bypassed",
            Finding::BaseRefMissing { .. } => "base_ref_missing",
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
    /// The workspace branch's short name.
    pub workspace_branch: Option<Vec<u8>>,
    /// The integration branch's full ref, which divergence lines name.
    pub integration: Option<Vec<u8>>,
    /// Whether the workspace tip contains the integration tip, as check says
    /// it (`check::Report::integration_merged`). When it does not, a
    /// divergence may be the integration branch's own change.
    pub integration_merged: Option<bool>,
    /// What the check made of `core.hooksPath`. One it cannot judge is noted
    /// here and is no finding (D-12).
    pub hooks: Option<check::HookStatus>,
    /// Every finding, in D-10's order.
    pub findings: Vec<Finding>,
    /// Every check that did not run.
    pub skipped: Vec<Skipped>,
}

impl Report {
    /// Whether the repository is healthy: nothing was found and every check
    /// ran (D-16). The verdict and the exit code both read this.
    pub fn healthy(&self) -> bool {
        self.findings.is_empty() && self.skipped.is_empty()
    }
}

/// The checks that need more of Git than its version, in the order they are
/// listed when it is too old.
const CHECKS: [&str; 4] = ["hook_registration", "base_ref", "divergence", "hook_modes"];

/// The checks that need the integration ref, in the order they are listed when
/// it is missing.
const BASE_REF_CHECKS: [&str; 2] = ["divergence", "hook_modes"];

/// What a run reads once Git meets the runtime floor.
struct Readings {
    /// The hook registration, as `wsx install-hooks` would judge it.
    registration: RegistrationState,
    /// The hook events git has turned off, in `git::HOOK_EVENT_KEYS`' order.
    events_off: Vec<git::HookEventOff>,
    /// The check's judgement of the one resolved model, or the finding that
    /// left no model to judge.
    check: Result<check::Report, Finding>,
}

/// Diagnoses `repo`. The registration and the hook events are judged where git's hooks run, in
/// the worktree root, or in the git dir of a bare repository. A missing
/// integration ref is a finding (D-14); any other error that stops the model or
/// a read is returned as it is (D-15). `bypassed` is whether the environment
/// turns the push guard off, which the caller reads as `wsx pre-push` does.
pub fn run(repo: &Repo, git: &Git, bypassed: bool) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off().with_lazy_fetch_off();
    let dir = repo.worktree().unwrap_or(repo.git_dir());
    assemble(git.version(dir)?, bypassed, || {
        let registration = git.classify_hooks(dir)?;
        let events_off = git.hook_events_off(dir)?;
        let resolved = model::resolve(repo, git).and_then(|resolved| {
            let configured = matches!(resolved, RepoModel::Configured(_));
            Ok((configured, resolved.require()?))
        });
        let check = match resolved {
            Ok((configured, model)) => Ok(check::run_on(repo, git, configured, &model)?),
            Err(err) if err.is_missing_integration() => Err(missing_base_ref(err)?),
            Err(err) => return Err(err),
        };
        Ok(Readings {
            registration,
            events_off,
            check,
        })
    })
}

/// The finding of `err`, a missing integration ref
/// (`Error::is_missing_integration`), or `err` itself when it is anything else.
fn missing_base_ref(err: model::Error) -> Result<Finding, model::Error> {
    let detail = err.to_string();
    let (tried, remote) = match err {
        model::Error::BaseRefMissing { tried, remote, .. } => (vec![tried], remote),
        model::Error::NoIntegrationBranch { tried, remote } => (tried, remote),
        other => return Err(other),
    };
    Ok(Finding::BaseRefMissing {
        tried,
        remote,
        detail,
    })
}

/// The report of `version` and of what `read` gives, with the findings in
/// D-10's order, an event that is off (D-33) and a bypassed guard (D-43) next
/// to the registration. `read` is called only when `version` meets the runtime
/// floor; below it, every check it would have fed is skipped (D-20).
fn assemble<E>(
    version: &GitVersion,
    bypassed: bool,
    read: impl FnOnce() -> Result<Readings, E>,
) -> Result<Report, E> {
    let unmet = version.unmet();
    let floor = git::RUNTIME_FLOOR;
    let stopped = unmet
        .iter()
        .any(|requirement| requirement.name == floor.name);
    let mut findings: Vec<Finding> = unmet
        .into_iter()
        .map(|requirement| Finding::GitRequirement {
            requirement,
            found: version.reported.clone(),
        })
        .collect();
    if stopped {
        findings.extend(bypassed.then_some(Finding::GuardBypassed));
        let skipped = CHECKS.map(|check| Skipped {
            check,
            blocked_by: floor.name,
            reason: format!(
                "wsx runs only git --version on a Git older than {}",
                report::required(&floor)
            ),
        });
        return Ok(Report {
            version: version.reported.clone(),
            configured: None,
            registration: None,
            workspace_branch: None,
            integration: None,
            integration_merged: None,
            hooks: None,
            findings,
            skipped: skipped.into(),
        });
    }
    let Readings {
        registration,
        events_off,
        check,
    } = read()?;
    match &registration {
        RegistrationState::Absent => findings.push(Finding::HooksNotInstalled),
        RegistrationState::Exact => {}
        RegistrationState::Conflict(conflicts) => {
            findings.push(Finding::HooksConflict(conflicts.clone()));
        }
    }
    findings.extend(events_off.into_iter().map(Finding::HookEventOff));
    findings.extend(bypassed.then_some(Finding::GuardBypassed));
    let check = match check {
        Ok(check) => check,
        Err(finding) => {
            let skipped = BASE_REF_CHECKS.map(|check| Skipped {
                check,
                blocked_by: finding.kind(),
                reason: "it needs the integration ref, which does not exist here".to_owned(),
            });
            findings.push(finding);
            return Ok(Report {
                version: version.reported.clone(),
                configured: None,
                registration: Some(registration),
                workspace_branch: None,
                integration: None,
                integration_merged: None,
                hooks: None,
                findings,
                skipped: skipped.into(),
            });
        }
    };
    findings.extend(check.problems.into_iter().map(Finding::Divergence));
    Ok(Report {
        version: version.reported.clone(),
        configured: Some(check.configured),
        registration: Some(registration),
        workspace_branch: Some(check.workspace_branch),
        integration: Some(check.integration.full_ref),
        integration_merged: Some(check.integration_merged),
        hooks: Some(check.hooks),
        findings,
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
    use crate::git::{
        HOOK_EVENT_KEYS, HookConflict, HookConflicts, HookEventOff, HookFile, HookRecord,
        HookSection, ObjectId,
    };
    use crate::model::Integration;

    /// The checks a Git below the floor stops, spelled apart from the shipped
    /// list.
    const STOPPED: [&str; 4] = ["hook_registration", "base_ref", "divergence", "hook_modes"];

    /// The config every property here takes. No failure file: the container
    /// mounts the checkout read-only.
    pub(super) fn property_config() -> Config {
        Config {
            cases: 2048,
            failure_persistence: None,
            ..Config::default()
        }
    }

    /// The refs tried and the base remote of a missing integration ref.
    #[derive(Clone, Debug)]
    pub(super) struct MissingBase {
        tried: Vec<Vec<u8>>,
        remote: Option<Vec<u8>>,
    }

    /// Everything a diagnosis depends on.
    #[derive(Clone, Debug)]
    pub(super) struct Input {
        pub version: GitVersion,
        pub registration: RegistrationState,
        /// The events git has turned off.
        pub events_off: Vec<HookEventOff>,
        /// Whether `WSX_SKIP=1` is set.
        pub bypassed: bool,
        pub missing_base: Option<MissingBase>,
        pub problems: Vec<Problem>,
        /// Whether the workspace branch is configured, whether check judged
        /// `core.hooksPath`, and whether the integration tip is merged.
        pub configured: bool,
        pub hooks_judged: bool,
        pub merged: bool,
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

        /// The model's error for `missing_base`: one ref tried is the one
        /// `wsx.baseRef` names, several are the refs looked for without it.
        fn model_error(&self) -> Option<model::Error> {
            let MissingBase { tried, remote } = self.missing_base.clone()?;
            Some(match <[Vec<u8>; 1]>::try_from(tried) {
                Ok([tried]) => model::Error::BaseRefMissing {
                    value: b"next".to_vec(),
                    tried,
                    remote,
                },
                Err(tried) => model::Error::NoIntegrationBranch { remote, tried },
            })
        }

        /// The diagnosis, and whether it asked for more than the version.
        fn diagnose(&self) -> (Report, bool) {
            let asked = Cell::new(false);
            let report = assemble(&self.version, self.bypassed, || {
                asked.set(true);
                let missing = self.model_error().map(|err| {
                    missing_base_ref(err).expect("a missing integration ref is a finding")
                });
                Ok::<_, Infallible>(Readings {
                    registration: self.registration.clone(),
                    events_off: self.events_off.clone(),
                    check: missing.map_or_else(|| Ok(self.judged()), Err),
                })
            });
            let Ok(report) = report;
            (report, asked.get())
        }

        /// What check says of a repository whose integration ref exists.
        fn judged(&self) -> check::Report {
            let full_ref = b"refs/remotes/origin/develop";
            check::Report {
                configured: self.configured,
                workspace_branch: b"workspace/dev".to_vec(),
                workspace_tip: ObjectId::for_test(&"1".repeat(40)),
                integration: Integration {
                    branch: b"develop".to_vec(),
                    full_ref: full_ref.to_vec(),
                    tip: ObjectId::for_test(&"2".repeat(40)),
                },
                staleness: Staleness::unread(full_ref, 0),
                integration_merged: self.merged,
                hooks: if self.hooks_judged {
                    HookStatus::NotSet
                } else {
                    HookStatus::NotChecked {
                        value: b"/ho\x1boks".to_vec(),
                        reason: "absolute".to_owned(),
                    }
                },
                problems: self.problems.clone(),
            }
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
        let origin = prop_oneof![raw(), "file:/[a-z ;]{1,8}".prop_map(String::into_bytes)];
        let file = prop::sample::select(vec![HookFile::Own, HookFile::Worktree, HookFile::Other]);
        let section =
            (raw(), raw(), origin, file).prop_map(|(name, scope, origin, file)| HookSection {
                name,
                scope,
                origin,
                file,
            });
        let sections = prop::collection::vec(section, 1..=4);
        prop_oneof![
            2 => Just(RegistrationState::Exact),
            1 => Just(RegistrationState::Absent),
            1 => (prop::collection::vec(record, 1..=4), sections)
                .prop_map(|(records, sections)| HookConflicts { records, sections })
                .prop_map(RegistrationState::Conflict),
        ]
    }

    /// None, one or both events off, each decided by a record anywhere.
    fn events_off() -> impl Strategy<Value = Vec<HookEventOff>> {
        let file = prop::sample::select(vec![HookFile::Own, HookFile::Worktree, HookFile::Other]);
        let scope = prop::sample::select(vec!["system", "global", "local", "worktree", "command"]);
        let record = || (scope.clone(), raw(), file.clone());
        (any::<[bool; 2]>(), [record(), record()]).prop_map(|(off, records)| {
            let events = HOOK_EVENT_KEYS.into_iter().zip(records).zip(off);
            events
                .filter(|(_, off)| *off)
                .map(|(((event, key), (scope, origin, file)), _)| HookEventOff {
                    event,
                    key,
                    scope: scope.into(),
                    origin,
                    file,
                })
                .collect()
        })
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
        let tried = prop::collection::vec(raw(), 1..=3);
        let missing_base = (tried, prop::option::of(raw()))
            .prop_map(|(tried, remote)| MissingBase { tried, remote });
        let missing_base = prop::option::weighted(0.3, missing_base);
        let check = (problems(), any::<[bool; 4]>());
        (version(), registration(), events_off(), missing_base, check).prop_map(
            |(version, registration, events_off, missing_base, (problems, facts))| Input {
                version,
                registration,
                events_off,
                bypassed: facts[3],
                missing_base,
                problems,
                configured: facts[0],
                hooks_judged: facts[1],
                merged: facts[2],
            },
        )
    }

    proptest! {
        #![proptest_config(property_config())]

        /// D-10: the findings are the ones the input calls for and no other,
        /// each with what it was found on: Git requirements in table order,
        /// the hook registration, then a missing integration ref or check's
        /// problems as check gave them. Below the floor nothing else is read
        /// (D-20).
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
                kinds.extend(input.events_off.iter().map(|_| "hook_event_disabled"));
            }
            kinds.extend(input.bypassed.then_some("guard_bypassed"));
            if supported {
                if input.missing_base.is_some() {
                    kinds.push("base_ref_missing");
                } else {
                    kinds.extend(input.problems.iter().map(|problem| problem.kind.name()));
                }
            }
            let found: Vec<&str> = report.findings.iter().map(Finding::kind).collect();
            prop_assert_eq!(found, kinds);
            prop_assert_eq!(asked, supported);
            let (mut divergence, mut events) = (Vec::new(), Vec::new());
            for finding in report.findings {
                match finding {
                    Finding::GitRequirement { found, .. } => {
                        prop_assert_eq!(&found, &input.version.reported);
                    }
                    Finding::HooksNotInstalled | Finding::GuardBypassed => {}
                    Finding::HooksConflict(conflicts) => {
                        let given = RegistrationState::Conflict(conflicts);
                        prop_assert_eq!(&given, &input.registration);
                    }
                    Finding::HookEventOff(off) => events.push(off),
                    Finding::BaseRefMissing { tried, remote, detail } => {
                        let given = input.missing_base.as_ref();
                        prop_assert_eq!(Some(&tried), given.map(|base| &base.tried));
                        prop_assert_eq!(Some(&remote), given.map(|base| &base.remote));
                        let message = input.model_error().map(|err| err.to_string());
                        prop_assert_eq!(Some(detail), message);
                    }
                    Finding::Divergence(problem) => divergence.push(problem),
                }
            }
            if supported {
                prop_assert_eq!(events, input.events_off.clone());
            }
            if supported && input.missing_base.is_none() {
                prop_assert_eq!(divergence, input.problems);
            }
        }

        /// D-16, D-17: healthy is decided by the input alone: a supported
        /// Git, an exact registration, both hook events on, no `WSX_SKIP=1`,
        /// an integration ref and no problem; what check only notes has no part in it (WR-02). Every
        /// check that did not run is listed with the kind of a finding in the
        /// same report.
        #[test]
        fn a_skipped_check_never_reads_as_healthy(input in input()) {
            let report = input.report();
            let supported = input.unmet().is_empty();
            let sound = supported
                && input.registration == RegistrationState::Exact
                && input.events_off.is_empty()
                && !input.bypassed
                && input.missing_base.is_none()
                && input.problems.is_empty();
            prop_assert_eq!(report.healthy(), sound);
            if report.healthy() {
                prop_assert!(report.findings.is_empty(), "{:?}", report.findings);
                prop_assert!(report.skipped.is_empty(), "{:?}", report.skipped);
            }
            let skipped: Vec<&str> = report.skipped.iter().map(|skip| skip.check).collect();
            prop_assert_eq!(skipped, match (supported, &input.missing_base) {
                (false, _) => &STOPPED[..],
                (true, Some(_)) => &["divergence", "hook_modes"],
                (true, None) => &[],
            });
            for skip in &report.skipped {
                prop_assert!(
                    report.findings.iter().any(|finding| finding.kind() == skip.blocked_by),
                    "{skip:?} names no finding"
                );
            }
        }
    }

    proptest! {
        #![proptest_config(property_config())]

        /// D-33: while git has a hook event turned off, the report is never
        /// healthy and the verdict never says so, whatever else is true of
        /// the repository; on a Git wsx can read further with, each such
        /// event is a finding of its own that names the deciding record.
        #[test]
        fn an_event_that_is_off_is_never_healthy(
            input in input().prop_filter("an event is off", |input| !input.events_off.is_empty())
        ) {
            let report = input.report();
            prop_assert!(!report.healthy(), "{:?}", report);
            let verdict = report::human(&report).1;
            prop_assert!(!verdict.contains("healthy"), "{}", verdict);
            if input.unmet().is_empty() {
                let named: Vec<&HookEventOff> = report
                    .findings
                    .iter()
                    .filter_map(|finding| match finding {
                        Finding::HookEventOff(off) => Some(off),
                        _ => None,
                    })
                    .collect();
                prop_assert_eq!(named, input.events_off.iter().collect::<Vec<_>>());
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
        run_on_git_with(version, &[])
    }

    /// `run_on_git`, in a repository whose own config has each pair of
    /// `config` set.
    fn run_on_git_with(
        version: &str,
        config: &[(&str, &str)],
    ) -> (Result<Report, model::Error>, Vec<String>) {
        let scratch = Scratch::new("doctor-git").expect("create scratch");
        let work = repository(&scratch);
        for (key, value) in config {
            git_ok(&scratch, &work, ["config", "--local", key, value])
                .unwrap_or_else(|err| panic!("{err}"));
        }
        let body = format!(
            "if [ \"$*\" = --version ]; then echo 'git version {version}'; exit 0; fi\n\
             exec {} \"$@\"",
            sh_quote(&real_git())
        );
        let env = fake_git(&scratch, &body);
        let repo = Repo::discover(&work).expect("discover the repository");
        let report = run(&repo, &Git::for_repo(env, &repo), false);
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
        assert_eq!(skipped, STOPPED.map(|check| (check, "git_runtime")));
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

    /// D-37: git's docs name `hook.<event>.enabled` from 2.55.0, so with the
    /// key false doctor says the event is off only on a Git at the floor.
    /// Below it the key is not read and no such finding is made.
    #[test]
    fn an_event_is_called_off_only_from_the_floor() {
        if testing::rerun_scrubbed() {
            return;
        }
        let off = [("hook.pre-push.enabled", "false")];
        let kinds = |version: &str| -> Vec<&'static str> {
            let (report, calls) = run_on_git_with(version, &off);
            let report = report.expect("doctor reports on any Git");
            let asked_config = calls.iter().any(|call| call.contains("pre-(commit|push)"));
            assert_eq!(asked_config, version != "2.54.9", "{version}: {calls:?}");
            report.findings.iter().map(Finding::kind).collect()
        };
        assert_eq!(kinds("2.54.9"), ["git_runtime"]);
        assert_eq!(
            kinds("2.55.0"),
            ["hooks_not_installed", "hook_event_disabled"]
        );
    }
}
