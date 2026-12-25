//! The forms doctor's findings take in output: lines for stderr and a verdict
//! for stdout (D-21), and the payload of the JSON object. The line and the
//! object of a conflicting hook record are also the ones `wsx install-hooks`
//! refuses with.
//!
//! Every value that comes from outside wsx goes through `git::c_quote` in
//! prose and `json::bytes` or a JSON string in the payload, so no control
//! byte reaches the terminal raw.

use super::Report;
use crate::git;
use crate::json::{self, Value};

/// One record that blocks the hook registration: its key, where git read it
/// and why it blocks. Its value is never shown; `HookRecord` does not hold it.
pub(crate) fn record_json(record: &git::HookRecord) -> Value {
    Value::Object(vec![
        ("key", json::bytes(&record.key)),
        ("scope", json::bytes(&record.scope)),
        ("origin", json::bytes(&record.origin)),
        ("conflict", Value::Str(record.conflict.name().to_owned())),
    ])
}

/// The lines for stderr and the verdict for stdout.
pub fn human(_report: &Report) -> (Vec<String>, String) {
    (Vec::new(), String::new())
}

/// The payload of the JSON object.
pub fn json(_report: &Report) -> Vec<(&'static str, Value)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::tests::{input, property_config};
    use super::super::{Finding, Report, Skipped};
    use super::*;
    use crate::check::{HookStatus, Problem, ProblemKind};
    use crate::git::{HookConflict, HookRecord, RUNTIME_FLOOR, RegistrationState};

    /// The payload of `report`, read back by serde_json.
    fn parsed(report: &Report) -> serde_json::Value {
        let rendered = Value::Object(json(report)).render();
        serde_json::from_str(&rendered)
            .unwrap_or_else(|err| panic!("serde_json rejects {rendered:?}: {err}"))
    }

    proptest! {
        #![proptest_config(property_config())]

        /// D-16: the verdict says healthy exactly when the report is, and a
        /// report that is not names every skipped check. No output line
        /// holds a control character, and the JSON has every finding in
        /// order.
        #[test]
        fn the_outputs_follow_the_report(input in input()) {
            let report = input.report();
            let (lines, verdict) = human(&report);
            prop_assert_eq!(verdict.contains("healthy"), report.healthy(), "{}", verdict);
            prop_assert_eq!(lines.is_empty(), report.healthy(), "{:?}", lines);
            for skip in &report.skipped {
                prop_assert!(lines.iter().any(|line| line.contains(skip.check)), "{:?}", lines);
            }
            for line in lines.iter().chain([&verdict]) {
                prop_assert!(!line.contains(char::is_control), "{:?}", line);
            }
            let object = parsed(&report);
            let kinds: Vec<&str> = object["problems"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|problem| problem["kind"].as_str())
                .collect();
            let findings: Vec<&str> = report.findings.iter().map(Finding::kind).collect();
            prop_assert_eq!(kinds, findings);
            let skipped = object["skipped"].as_array().map(Vec::len);
            prop_assert_eq!(skipped, Some(report.skipped.len()));
        }
    }

    /// Both outputs of one finding of each shape and one skipped check. The
    /// report is one no run gives, so that it holds them all.
    #[test]
    fn each_finding_is_named_in_both_outputs() {
        let record = HookRecord {
            scope: b"global".to_vec(),
            origin: b"file:/home/\x1bme/.gitconfig".to_vec(),
            key: b"hook.wsx-pre-push.command".to_vec(),
            conflict: HookConflict::Foreign,
        };
        let report = Report {
            version: "2.54.0.vendor.1".to_owned(),
            configured: Some(false),
            registration: Some(RegistrationState::Conflict(vec![record.clone()])),
            integration: Some(b"refs/remotes/origin/develop".to_vec()),
            hooks: Some(HookStatus::NotChecked {
                value: b"/hooks".to_vec(),
                reason: "absolute".to_owned(),
            }),
            findings: vec![
                Finding::GitRequirement {
                    requirement: &RUNTIME_FLOOR,
                    found: "2.54.0.vendor.1".to_owned(),
                },
                Finding::HooksNotInstalled,
                Finding::HooksConflict(vec![record]),
                Finding::Divergence(Problem {
                    kind: ProblemKind::StaleOnly,
                    path: b"notes.md".to_vec(),
                    detail: None,
                }),
            ],
            skipped: vec![Skipped {
                check: "divergence",
                blocked_by: "git_runtime",
                reason: "a reason".to_owned(),
            }],
        };
        let (lines, verdict) = human(&report);
        assert_eq!(
            lines,
            [
                "wsx doctor: Git 2.55 or newer is required for every Git-backed command; found \
                 2.54.0.vendor.1",
                "wsx doctor: hook.wsx-pre-commit and hook.wsx-pre-push are not registered; run \
                 wsx install-hooks",
                "wsx doctor: records under wsx's reserved hook names are not its registration; \
                 remove or rename each one where its origin says (git config --unset-all <key>), \
                 then run wsx install-hooks:",
                "  hook.wsx-pre-push.command (global, \"file:/home/\\033me/.gitconfig\"): not one of \
                 wsx's records under its reserved name",
                "wsx doctor: stale declaration: only notes.md, but refs/remotes/origin/develop \
                 carries it",
                "wsx doctor: divergence was not checked: a reason",
            ]
        );
        assert_eq!(verdict, "wsx doctor: 4 problems, 1 check skipped");
        assert_eq!(
            parsed(&report),
            serde_json::json!({
                "configured": false,
                "git": {"version": "2.54.0.vendor.1"},
                "registration": "conflict",
                "hooks": {"path": "/hooks", "checked": false, "reason": "absolute"},
                "problems": [
                    {
                        "kind": "git_runtime",
                        "found": "2.54.0.vendor.1",
                        "required": "2.55",
                        "affects": "every Git-backed command",
                    },
                    {"kind": "hooks_not_installed", "fix": "wsx install-hooks"},
                    {
                        "kind": "hooks_conflict",
                        "records": [{
                            "key": "hook.wsx-pre-push.command",
                            "scope": "global",
                            "origin": "file:/home/\u{1b}me/.gitconfig",
                            "conflict": "foreign",
                        }],
                    },
                    {"kind": "stale_only", "path": "notes.md", "detail": null},
                ],
                "skipped": [
                    {"check": "divergence", "blocked_by": "git_runtime", "reason": "a reason"},
                ],
            })
        );
    }
}
