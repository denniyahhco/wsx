//! The two forms of each lifecycle command's report: the human one,
//! diagnostic lines for stderr and the verdict line, and the payload of the
//! JSON object.
//!
//! Every byte value in prose goes through `git::c_quote`; in the JSON
//! payload every byte value goes through `json::bytes`.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::new::{self, SyncOutcome, SyncSummary};
use crate::git::{ObjectId, c_quote};
use crate::json::{self, Value};

/// The prefix of every `wsx new` line on stderr and of its verdict.
const NEW_PREFIX: &str = "wsx new: ";

/// A command's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: sync's lines and the warnings.
    pub diagnostics: Vec<String>,
    /// The one-line verdict, when the run has one.
    pub verdict: Option<String>,
}

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// `path` quoted as `quoted` does.
fn quoted_path(path: &Path) -> String {
    quoted(path.as_os_str().as_bytes())
}

/// `id`'s hex, or `null`.
fn nullable_id(id: Option<&ObjectId>) -> Value {
    id.map_or(Value::Null, |id| Value::Str(id.to_string()))
}

/// `path`'s bytes through `json::bytes`, or `null`.
fn nullable_path(path: Option<&Path>) -> Value {
    path.map_or(Value::Null, |path| json::bytes(path.as_os_str().as_bytes()))
}

/// The human form of a `wsx new` report: sync's own lines, then, when sync
/// refused, the warning that new went on without it, then the verdict.
pub fn new_human(report: &new::Report) -> Human {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    let mut diagnostics = Vec::new();
    if let Some(sync) = &report.sync {
        diagnostics.extend(sync.lines.iter().cloned());
        if let SyncOutcome::Refused { kind, .. } = &sync.outcome {
            diagnostics.push(format!(
                "{NEW_PREFIX}sync refused ({kind}), so {branch} starts from {workspace} as it \
                 stands"
            ));
        }
    }
    let verdict = match &report.outcome {
        new::Outcome::Created => Some(format!(
            "{NEW_PREFIX}created {branch} at {} in {}",
            report
                .tip
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            report
                .worktree
                .as_deref()
                .map(quoted_path)
                .unwrap_or_default()
        )),
    };
    Human {
        diagnostics,
        verdict,
    }
}

/// The `sync` member: what sync did, its refusal kind and the warning.
fn sync_json(sync: &SyncSummary) -> Value {
    let (outcome, kind, message) = match &sync.outcome {
        SyncOutcome::Merged => ("merged", Value::Null, Value::Null),
        SyncOutcome::UpToDate => ("up_to_date", Value::Null, Value::Null),
        SyncOutcome::Refused { kind, message } => (
            "refused",
            Value::Str((*kind).to_owned()),
            Value::Str(message.clone()),
        ),
    };
    Value::Object(vec![
        ("outcome", Value::Str(outcome.to_owned())),
        ("kind", kind),
        ("message", message),
    ])
}

/// New's payload for the JSON object: every member present whatever the
/// outcome, `null` where it does not apply (D-18).
pub fn new_json(report: &new::Report) -> Vec<(&'static str, Value)> {
    let outcome = match &report.outcome {
        new::Outcome::Created => "created",
    };
    vec![
        ("outcome", Value::Str(outcome.to_owned())),
        ("branch", json::bytes(&report.branch)),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("worktree", nullable_path(report.worktree.as_deref())),
        ("tip", nullable_id(report.tip.as_ref())),
        ("record_ref", json::bytes(&report.record_ref)),
        ("record", nullable_id(report.record.as_ref())),
        ("branch_state", Value::Null),
        ("sync", report.sync.as_ref().map_or(Value::Null, sync_json)),
        ("refusal", Value::Null),
    ]
}
