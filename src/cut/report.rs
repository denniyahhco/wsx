//! Human and machine-readable cut output.

use crate::git::{ObjectId, PendingOperation, c_quote};
use crate::json::{Value, bytes};

use super::{Outcome, Refusal, Report};

const PREFIX: &str = "wsx cut: ";

pub(super) fn quoted(raw: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(raw)).into_owned()
}

/// The lines for the cut command's output sinks.
pub(crate) struct Human {
    pub(crate) verdict: Option<String>,
    pub(crate) diagnostics: Vec<String>,
}

/// Format a verdict for success or diagnostics for a refusal.
pub(crate) fn human(report: &Report) -> Human {
    match &report.outcome {
        Outcome::Cut => Human {
            verdict: Some(format!(
                "{PREFIX}created {} from {}: {} replayed, {} dropped, {} already applied",
                quoted(&report.pr_branch),
                report
                    .source_branch
                    .as_deref()
                    .map_or_else(String::new, quoted),
                report.replayed.len(),
                report.dropped.len(),
                report.already_applied.len(),
            )),
            diagnostics: Vec::new(),
        },
        Outcome::Refused(refusal) => Human {
            verdict: None,
            diagnostics: vec![format!("{PREFIX}{}", message(report, refusal))],
        },
    }
}

fn message(report: &Report, refusal: &Refusal) -> String {
    match refusal {
        Refusal::DetachedSource => "source is not a checked-out branch".to_owned(),
        Refusal::DirtySource => format!(
            "source has tracked changes: {}",
            report
                .dirty_paths
                .iter()
                .map(|path| quoted(path))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Refusal::NothingToReplay => "nothing to replay".to_owned(),
    }
}

fn id(value: &ObjectId) -> Value {
    Value::Str(value.to_string())
}

fn byte_list(values: &[Vec<u8>]) -> Value {
    Value::Array(values.iter().map(|value| bytes(value)).collect())
}

fn id_list(values: &[ObjectId]) -> Value {
    Value::Array(values.iter().map(id).collect())
}

/// The cut payload behind the command table's versioned envelope.
pub(crate) fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let (outcome, refusal) = match &report.outcome {
        Outcome::Cut => ("cut", Value::Null),
        Outcome::Refused(refusal) => {
            let paths = if matches!(refusal, Refusal::DirtySource) {
                report.dirty_paths.as_slice()
            } else {
                &[]
            };
            (
                "refused",
                Value::Object(vec![
                    ("kind", Value::Str(refusal.kind().to_owned())),
                    ("message", Value::Str(message(report, refusal))),
                    ("commit", Value::Null),
                    ("paths", byte_list(paths)),
                    ("renames", Value::Array(Vec::new())),
                    ("aborted", Value::Null),
                    ("fix", Value::Null),
                ]),
            )
        }
    };
    let maybe_bytes = |value: Option<&[u8]>| value.map_or(Value::Null, bytes);
    let maybe_id = |value: Option<&ObjectId>| value.map_or(Value::Null, id);
    let replayed = report
        .replayed
        .iter()
        .map(|pick| {
            Value::Object(vec![
                ("source", id(&pick.source)),
                ("commit", id(&pick.commit)),
            ])
        })
        .collect();
    let modified = report
        .modified_changes
        .iter()
        .map(|(commit, path)| Value::Object(vec![("commit", id(commit)), ("path", bytes(path))]))
        .collect();
    vec![
        ("outcome", Value::Str(outcome.to_owned())),
        (
            "source_branch",
            maybe_bytes(report.source_branch.as_deref()),
        ),
        ("source_tip", maybe_id(report.source_tip.as_ref())),
        ("workspace_branch", bytes(&report.workspace_branch)),
        ("pr_branch", bytes(&report.pr_branch)),
        ("pr_tip", maybe_id(report.pr_tip.as_ref())),
        ("base_ref", bytes(&report.base_ref)),
        ("base", maybe_id(report.base.as_ref())),
        ("fetched", Value::Bool(report.fetched)),
        ("scope", maybe_bytes(report.scope.as_deref())),
        ("record_ref", bytes(&report.record_ref)),
        ("record", maybe_id(report.record.as_ref())),
        ("replayed", Value::Array(replayed)),
        ("dropped", id_list(&report.dropped)),
        ("already_applied", id_list(&report.already_applied)),
        ("skipped_merges", id_list(&report.skipped_merges)),
        ("modified_changes", Value::Array(modified)),
        ("dirty_paths", byte_list(&report.dirty_paths)),
        (
            "dirty_operation",
            report
                .dirty_operation
                .map_or(Value::Null, |op: PendingOperation| {
                    Value::Str(op.word().to_owned())
                }),
        ),
        (
            "stale_records_removed",
            byte_list(&report.stale_records_removed),
        ),
        (
            "leftovers_removed",
            Value::Int(i64::from(report.leftovers_removed)),
        ),
        ("refusal", refusal),
    ]
}
