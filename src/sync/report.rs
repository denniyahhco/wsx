//! The two forms of a sync run's report: the human one, diagnostic lines
//! for stderr and the verdict line, and the payload of the JSON object.
//!
//! Every byte value in prose goes through `git::c_quote`, so a control byte
//! in a branch name or a path never reaches the terminal raw; in the JSON
//! payload every byte value goes through `json::bytes` instead. A printed
//! command appears only when `git::shell_word` renders its operand. Neither
//! form holds a remote's URL, which can carry credentials.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{Local, LocalStatus, Outcome, Refusal, Report};
use crate::git::{ObjectId, c_quote, shell_word};
use crate::json::{self, Value};

/// The prefix of every sync line on stderr and of the verdict.
const PREFIX: &str = "wsx sync: ";

/// A sync run's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: what happened to the local integration branch, then a
    /// refusal's lines.
    pub diagnostics: Vec<String>,
    /// The one-line verdict, when the run has one (a refusal has none).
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

/// The integration branch as prose names it: its full ref with a leading
/// `refs/remotes/` or `refs/heads/` removed, such as `origin/develop`.
fn integration_name(report: &Report) -> String {
    let full_ref = report.integration.full_ref.as_slice();
    let short = full_ref
        .strip_prefix(b"refs/remotes/".as_slice())
        .or_else(|| full_ref.strip_prefix(b"refs/heads/".as_slice()))
        .unwrap_or(full_ref);
    quoted(short)
}

/// The closing clause of a refusal: what moved before sync refused.
fn closing(report: &Report) -> String {
    if !report.fetched {
        return "nothing was fetched or merged.".to_owned();
    }
    let integration = integration_name(report);
    match &report.local {
        Some(Local {
            branch,
            status: LocalStatus::FastForwarded,
            ..
        }) => format!(
            "{integration} was fetched and {} fast-forwarded to it, but nothing was merged.",
            quoted(branch)
        ),
        _ => format!("{integration} was fetched, but nothing was merged."),
    }
}

/// A refusal's lines, without the prefix, and the command it prints, if
/// any.
fn refusal_lines(report: &Report, refusal: &Refusal) -> (Vec<String>, Option<String>) {
    match refusal {
        Refusal::NotCheckedOut => {
            let workspace = quoted(&report.workspace_branch);
            let first = format!(
                "{workspace} is not checked out in any worktree, so there is nowhere to merge \
                 {} into; {}",
                integration_name(report),
                closing(report)
            );
            match shell_word(&report.workspace_branch) {
                Some(word) => {
                    let command = format!("git switch {word}");
                    let lines = vec![
                        first,
                        "Check it out in a worktree, then run wsx sync again:".to_owned(),
                        format!("\t{command}"),
                    ];
                    (lines, Some(command))
                }
                None => (
                    vec![
                        first,
                        "Check it out in a worktree, then run wsx sync again.".to_owned(),
                    ],
                    None,
                ),
            }
        }
    }
}

/// The diagnostic line for the local integration branch, when it moved.
fn local_line(report: &Report) -> Option<String> {
    let local = report.local.as_ref()?;
    match local.status {
        LocalStatus::FastForwarded => Some(format!(
            "{PREFIX}fast-forwarded {} to {}",
            quoted(&local.branch),
            integration_name(report)
        )),
        _ => None,
    }
}

/// The human form of `report`.
pub fn human(report: &Report) -> Human {
    let mut diagnostics: Vec<String> = local_line(report).into_iter().collect();
    let workspace = quoted(&report.workspace_branch);
    let integration = integration_name(report);
    let verdict = match &report.outcome {
        Outcome::Merged { .. } => Some(format!(
            "{PREFIX}merged {integration} into {workspace} in {}",
            report
                .worktree
                .as_deref()
                .map(quoted_path)
                .unwrap_or_default()
        )),
        Outcome::UpToDate => Some(format!(
            "{PREFIX}{workspace} is already up to date with {integration}"
        )),
        Outcome::Refused(refusal) => {
            let (lines, _) = refusal_lines(report, refusal);
            let mut lines = lines.into_iter();
            diagnostics.extend(lines.next().map(|first| format!("{PREFIX}{first}")));
            diagnostics.extend(lines);
            None
        }
    };
    Human {
        diagnostics,
        verdict,
    }
}

/// `id`'s hex, or `null`.
fn nullable_id(id: Option<&ObjectId>) -> Value {
    id.map_or(Value::Null, |id| Value::Str(id.to_string()))
}

/// `path`'s bytes through `json::bytes`, or `null`.
fn nullable_path(path: Option<&Path>) -> Value {
    path.map_or(Value::Null, |path| json::bytes(path.as_os_str().as_bytes()))
}

/// The refusal member: kind, message (the refusal's lines joined with a
/// newline, without the prefix), paths, aborted and the printed command.
fn refusal_json(report: &Report, refusal: &Refusal) -> Value {
    let (lines, command) = refusal_lines(report, refusal);
    Value::Object(vec![
        ("kind", Value::Str(refusal.kind().to_owned())),
        ("message", Value::Str(lines.join("\n"))),
        ("paths", Value::Array(Vec::new())),
        ("aborted", Value::Null),
        (
            "fix",
            command.map_or(Value::Null, |command| json::bytes(command.as_bytes())),
        ),
    ])
}

/// The local integration branch's member.
fn local_json(local: &Local) -> Value {
    let worktree = match &local.status {
        LocalStatus::StaleCheckedOut { worktree } => Some(worktree.as_path()),
        _ => None,
    };
    Value::Object(vec![
        ("branch", json::bytes(&local.branch)),
        ("status", Value::Str(local.status.name().to_owned())),
        ("worktree", nullable_path(worktree)),
        ("tip", Value::Str(local.tip.to_string())),
    ])
}

/// Sync's payload for the JSON object: every member present whatever the
/// outcome, `null` or empty where it does not apply (D-13, D-15).
pub fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let (outcome, merge_commit, refusal) = match &report.outcome {
        Outcome::Merged { commit } => ("merged", Some(commit), Value::Null),
        Outcome::UpToDate => ("up_to_date", None, Value::Null),
        Outcome::Refused(refusal) => ("refused", None, refusal_json(report, refusal)),
    };
    vec![
        ("outcome", Value::Str(outcome.to_owned())),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("worktree", nullable_path(report.worktree.as_deref())),
        (
            "base_remote",
            report
                .base_remote
                .as_deref()
                .map_or(Value::Null, json::bytes),
        ),
        (
            "integration",
            Value::Object(vec![
                ("branch", json::bytes(&report.integration.branch)),
                ("full_ref", json::bytes(&report.integration.full_ref)),
                ("tip", Value::Str(report.integration.tip.to_string())),
            ]),
        ),
        ("previous_tip", Value::Str(report.previous_tip.to_string())),
        ("merge_commit", nullable_id(merge_commit)),
        ("record_ref", json::bytes(&report.record_ref)),
        (
            "previous_record",
            nullable_id(report.previous_record.as_ref()),
        ),
        (
            "local_integration",
            Value::Array(report.local.iter().map(local_json).collect()),
        ),
        ("refusal", refusal),
    ]
}
