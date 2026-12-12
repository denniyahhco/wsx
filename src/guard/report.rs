//! The two forms of a guard run's report: the human one, diagnostic lines
//! for stderr and the verdict line, and the payload of the JSON object.
//!
//! Every byte value in prose goes through `git::c_quote`, so a control byte
//! in a path or a ref name never reaches the terminal raw; in the JSON
//! payload every byte value goes through `json::bytes` instead. Neither form
//! holds the remote's URL, which can carry credentials.

use super::{Hit, Outcome, RefReport, RefStatus, Report};
use crate::git::{ObjectId, c_quote};
use crate::json::{self, Value};
use crate::model::SOURCE_BRANCH;

/// The one line a run skipped by `WSX_SKIP=1` prints (D-03).
pub const SKIP_LINE: &str = "wsx pre-push: WSX_SKIP=1 is set, so the guard checked nothing";

/// The last diagnostic line of every pre-push run that exits non-zero once
/// its arguments are accepted: how to push anyway (GUARD-03).
pub const BYPASS_HINT: &str =
    "wsx pre-push: to push anyway, run the push again with WSX_SKIP=1 set";

/// A guard run's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: the cannot-read line when the saved push URLs could not
    /// be read, then each refused ref's header and one line per hit.
    pub diagnostics: Vec<String>,
    /// The one-line verdict, when the run has one.
    pub verdict: Option<String>,
}

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// `count` and `noun`, plural unless `count` is 1.
fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("{count} {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// The human form of `outcome`.
pub fn human(outcome: &Outcome) -> Human {
    match outcome {
        Outcome::Skipped => Human {
            diagnostics: vec![SKIP_LINE.to_owned()],
            verdict: None,
        },
        Outcome::NotConfigured => Human {
            diagnostics: Vec::new(),
            verdict: Some(format!(
                "wsx pre-push: not configured for wsx (no {SOURCE_BRANCH} in local config), \
                 so nothing was checked"
            )),
        },
        Outcome::Checked(report) => checked_human(report),
    }
}

/// The human form of a checked push.
fn checked_human(report: &Report) -> Human {
    let mut diagnostics = Vec::new();
    if report.push_urls_unread {
        diagnostics.push(format!(
            "wsx pre-push: cannot read the saved push URLs of {}, so {} is checked like any \
             other ref",
            quoted(report.push_remote.as_deref().unwrap_or_default()),
            quoted(&[b"refs/heads/".as_slice(), &report.workspace_branch].concat())
        ));
    }
    let refused: Vec<&RefReport> = report
        .refs
        .iter()
        .filter(|judged| !judged.hits.is_empty())
        .collect();
    for judged in &refused {
        diagnostics.push(format!(
            "wsx pre-push: {} would carry personal paths:",
            quoted(&judged.remote_ref)
        ));
        diagnostics.extend(judged.hits.iter().map(hit_line));
    }
    let verdict = if refused.is_empty() {
        let checked = report
            .refs
            .iter()
            .filter(|judged| judged.status == RefStatus::Checked)
            .count();
        format!(
            "wsx pre-push: no personal path in {}",
            counted(checked, "checked ref")
        )
    } else {
        format!(
            "wsx pre-push: refusing the push: personal paths in {}",
            counted(refused.len(), "ref")
        )
    };
    Human {
        diagnostics,
        verdict: Some(verdict),
    }
}

/// The line reporting `hit`, indented under its ref's header.
fn hit_line(hit: &Hit) -> String {
    match &hit.commit {
        None => format!("  {} (in the pushed tip's tree)", quoted(&hit.path)),
        Some(commit) => format!("  {} (touched by commit {commit})", quoted(&hit.path)),
    }
}

/// `id`'s hex, or `null`.
fn nullable_id(id: Option<&ObjectId>) -> Value {
    id.map_or(Value::Null, |id| Value::Str(id.to_string()))
}

/// The guard's payload for the JSON object: `outcome`, then for a checked
/// push the workspace branch, the integration branch (`null` when none was
/// resolved) and every ref in git's order, empty arrays present.
pub fn json(outcome: &Outcome) -> Vec<(&'static str, Value)> {
    match outcome {
        Outcome::Skipped => vec![("outcome", Value::Str("skipped".to_owned()))],
        Outcome::NotConfigured => vec![("outcome", Value::Str("not_configured".to_owned()))],
        Outcome::Checked(report) => vec![
            ("outcome", Value::Str("checked".to_owned())),
            ("workspace_branch", json::bytes(&report.workspace_branch)),
            (
                "integration",
                report
                    .integration
                    .as_ref()
                    .map_or(Value::Null, |integration| {
                        Value::Object(vec![
                            ("branch", json::bytes(&integration.branch)),
                            ("full_ref", json::bytes(&integration.full_ref)),
                            ("tip", Value::Str(integration.tip.to_string())),
                        ])
                    }),
            ),
            (
                "refs",
                Value::Array(report.refs.iter().map(ref_json).collect()),
            ),
        ],
    }
}

/// One ref in the JSON payload.
fn ref_json(judged: &RefReport) -> Value {
    Value::Object(vec![
        ("remote_ref", json::bytes(&judged.remote_ref)),
        ("new", nullable_id(judged.new.as_ref())),
        ("old", nullable_id(judged.old.as_ref())),
        ("tip", nullable_id(judged.tip.as_ref())),
        ("status", Value::Str(judged.status.name().to_owned())),
        (
            "hits",
            Value::Array(
                judged
                    .hits
                    .iter()
                    .map(|hit| {
                        Value::Object(vec![
                            ("path", json::bytes(&hit.path)),
                            ("commit", nullable_id(hit.commit.as_ref())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An id of 40 `digit`s.
    fn id(digit: char) -> ObjectId {
        ObjectId::for_test(&digit.to_string().repeat(40))
    }

    /// A ref of `status` with `hits`.
    fn judged(remote_ref: &[u8], status: RefStatus, hits: Vec<Hit>) -> RefReport {
        RefReport {
            remote_ref: remote_ref.to_vec(),
            new: Some(id('a')),
            old: None,
            tip: (status == RefStatus::Checked).then(|| id('a')),
            status,
            hits,
        }
    }

    /// A checked push of `refs`.
    fn report_of(refs: Vec<RefReport>, push_urls_unread: bool) -> Report {
        Report {
            workspace_branch: b"workspace/dev".to_vec(),
            push_remote: Some(b"origin".to_vec()),
            integration: None,
            refs,
            push_urls_unread,
        }
    }

    /// A hit on `path`.
    fn hit(path: &[u8], commit: Option<ObjectId>) -> Hit {
        Hit {
            path: path.to_vec(),
            commit,
        }
    }

    /// The verdict of a checked push of `refs`.
    fn verdict_of(refs: Vec<RefReport>) -> String {
        human(&Outcome::Checked(report_of(refs, false)))
            .verdict
            .expect("a checked push has a verdict")
    }

    #[test]
    fn human_lists_each_refused_ref_and_hit() {
        let report = report_of(
            vec![
                judged(
                    b"refs/heads/a",
                    RefStatus::Checked,
                    vec![hit(b"notes/x", None), hit(b"notes/y", Some(id('b')))],
                ),
                judged(b"refs/heads/clean", RefStatus::Checked, Vec::new()),
                judged(
                    b"refs/heads/b",
                    RefStatus::Checked,
                    vec![hit(b"scratch/\n", Some(id('c')))],
                ),
            ],
            false,
        );
        let commit_b = id('b');
        let commit_c = id('c');
        assert_eq!(
            human(&Outcome::Checked(report)).diagnostics,
            [
                "wsx pre-push: refs/heads/a would carry personal paths:".to_owned(),
                "  notes/x (in the pushed tip's tree)".to_owned(),
                format!("  notes/y (touched by commit {commit_b})"),
                "wsx pre-push: refs/heads/b would carry personal paths:".to_owned(),
                format!("  \"scratch/\\n\" (touched by commit {commit_c})"),
            ]
        );
    }

    #[test]
    fn verdict_counts_checked_refs() {
        let clean = |name: &[u8]| judged(name, RefStatus::Checked, Vec::new());
        let leak = |name: &[u8]| judged(name, RefStatus::Checked, vec![hit(b"notes/x", None)]);
        assert_eq!(
            verdict_of(vec![judged(
                b"refs/heads/workspace/dev",
                RefStatus::Workspace,
                Vec::new()
            )]),
            "wsx pre-push: no personal path in 0 checked refs"
        );
        assert_eq!(
            verdict_of(vec![clean(b"refs/heads/a")]),
            "wsx pre-push: no personal path in 1 checked ref"
        );
        assert_eq!(
            verdict_of(vec![clean(b"refs/heads/a"), clean(b"refs/heads/b")]),
            "wsx pre-push: no personal path in 2 checked refs"
        );
        assert_eq!(
            verdict_of(vec![clean(b"refs/heads/a"), leak(b"refs/heads/b")]),
            "wsx pre-push: refusing the push: personal paths in 1 ref"
        );
        assert_eq!(
            verdict_of(vec![leak(b"refs/heads/a"), leak(b"refs/heads/b")]),
            "wsx pre-push: refusing the push: personal paths in 2 refs"
        );
    }

    #[test]
    fn the_not_configured_verdict_names_the_source_branch_key() {
        let verdict = human(&Outcome::NotConfigured).verdict.expect("a verdict");
        assert!(verdict.contains("wsx.sourceBranch"), "{verdict}");
    }

    /// The user documentation of the guard.
    const GUARD_DOC: &str = include_str!("../../docs/guard.md");

    /// The sentence of the guard's documentation on `git push --no-verify`.
    const NO_VERIFY_SENTENCE: &str =
        "git push --no-verify disables every pre-push hook at once, this guard included.";

    /// Whether `doc` names both bypasses (GUARD-03): `WSX_SKIP=1`, and
    /// `--no-verify` disabling every pre-push hook.
    fn names_both_bypasses(doc: &str) -> bool {
        ["WSX_SKIP=1", "--no-verify", "every pre-push hook"]
            .iter()
            .all(|needle| doc.contains(needle))
    }

    #[test]
    fn guard_doc_names_both_bypasses() {
        assert!(names_both_bypasses(GUARD_DOC), "docs/guard.md");
        assert!(
            GUARD_DOC.contains(NO_VERIFY_SENTENCE),
            "docs/guard.md lacks the --no-verify sentence"
        );
        let without = GUARD_DOC.replace(NO_VERIFY_SENTENCE, "");
        assert!(
            !names_both_bypasses(&without),
            "docs/guard.md without its --no-verify sentence still names both bypasses"
        );
    }

    #[test]
    fn unread_push_urls_are_said() {
        let refs = || {
            vec![judged(
                b"refs/heads/workspace/dev",
                RefStatus::Checked,
                vec![hit(b"notes/x", None)],
            )]
        };
        let unread = human(&Outcome::Checked(report_of(refs(), true))).diagnostics;
        assert_eq!(
            unread[0],
            "wsx pre-push: cannot read the saved push URLs of origin, so \
             refs/heads/workspace/dev is checked like any other ref"
        );
        let read = human(&Outcome::Checked(report_of(refs(), false))).diagnostics;
        assert!(
            read.iter()
                .all(|line| !line.contains("cannot read the saved push URLs")),
            "{read:?}"
        );
    }
}
