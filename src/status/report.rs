//! The two forms of a status report: the lines for a person and the payload of
//! the JSON object. Both come from the same `Report`.
//!
//! What check reports too is rendered by `check::report`, so the two commands
//! print it alike (D-02). Every branch, ref and remote in the lines goes
//! through `git::c_quote`, so no control byte in a name reaches the terminal
//! raw; in the payload every byte value goes through `json::bytes`.

use super::{History, Report, Worktree};
use crate::check;
use crate::git::c_quote;
use crate::json::{self, Value};

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// A remote's name for prose, or `none`.
fn remote_text(remote: Option<&Vec<u8>>) -> String {
    remote.map_or_else(|| "none".to_owned(), |name| quoted(name))
}

/// What a reader of the counts must know about the history they come from, in
/// parentheses, or nothing for a complete one (D-24).
fn history_note(history: History) -> String {
    let mut notes = Vec::new();
    if history.shallow {
        notes.push("the history is shallow, so only the commits present are counted");
    }
    if history.grafted {
        notes.push("grafts change the history, and with it the count");
    }
    if notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", notes.join("; "))
    }
}

/// The line of one worktree: its path, its branch, and in parentheses what
/// holds of it.
fn worktree_line(worktree: &Worktree) -> String {
    let mut words = Vec::new();
    for (holds, word) in [
        (worktree.main, "main"),
        (worktree.locked, "locked"),
        (worktree.prunable, "prunable"),
        (worktree.missing, "directory missing"),
    ] {
        if holds {
            words.push(word);
        }
    }
    let branch = match &worktree.branch {
        Some(branch) => {
            words.push(if worktree.recorded {
                "made by wsx"
            } else {
                "not recorded"
            });
            quoted(branch)
        }
        None => "no branch".to_owned(),
    };
    let words = if words.is_empty() {
        String::new()
    } else {
        format!(" ({})", words.join(", "))
    };
    format!("  {}: {branch}{words}", quoted(&worktree.path))
}

/// The report for a person: one line per fact, then one per worktree.
pub fn human(report: &Report) -> Vec<String> {
    let check = &report.check;
    let integration = quoted(&check.integration.full_ref);
    let inferred = if check.configured {
        ""
    } else {
        " (inferred: wsx.sourceBranch is not set; run wsx init to configure this repository)"
    };
    let divergence = match check.problems.len() {
        0 => "none".to_owned(),
        1 => "1 problem; run wsx check".to_owned(),
        count => format!("{count} problems; run wsx check"),
    };
    let mut lines = vec![
        format!(
            "workspace branch: {} at {}{inferred}",
            quoted(&check.workspace_branch),
            check.workspace_tip
        ),
        format!(
            "integration branch: {integration} at {}",
            check.integration.tip
        ),
        format!("base remote: {}", remote_text(report.base_remote.as_ref())),
        format!("push remote: {}", remote_text(report.push_remote.as_ref())),
        format!(
            "commits: {} ahead of {integration}, {} behind{}",
            report.ahead,
            report.behind,
            history_note(report.history)
        ),
        check::report::staleness_line(&check.staleness, &integration),
        format!("divergence: {divergence}"),
        "worktrees:".to_owned(),
    ];
    lines.extend(report.worktrees.iter().map(worktree_line));
    lines
}

/// `worktree` as an element of the payload's `worktrees`.
fn worktree_json(worktree: &Worktree) -> Value {
    let tip = worktree.tip.as_ref();
    Value::Object(vec![
        ("path", json::bytes(&worktree.path)),
        ("main", Value::Bool(worktree.main)),
        ("branch", nullable(worktree.branch.as_deref())),
        (
            "tip",
            tip.map_or(Value::Null, |tip| Value::Str(tip.to_string())),
        ),
        ("locked", Value::Bool(worktree.locked)),
        ("prunable", Value::Bool(worktree.prunable)),
        ("missing", Value::Bool(worktree.missing)),
        ("recorded", Value::Bool(worktree.recorded)),
    ])
}

/// `name` as a byte value, or `null` for none.
fn nullable(name: Option<&[u8]>) -> Value {
    name.map_or(Value::Null, json::bytes)
}

/// The status payload for the JSON object: check's own fields, then the
/// remotes (`null` for none), the commit counts, the history they come from
/// and the worktrees.
pub fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let mut payload = check::report::json(&report.check);
    payload.extend([
        ("base_remote", nullable(report.base_remote.as_deref())),
        ("push_remote", nullable(report.push_remote.as_deref())),
        ("ahead", Value::Int(report.ahead)),
        ("behind", Value::Int(report.behind)),
        (
            "history",
            Value::Object(vec![
                ("shallow", Value::Bool(report.history.shallow)),
                ("grafted", Value::Bool(report.history.grafted)),
            ]),
        ),
        (
            "worktrees",
            Value::Array(report.worktrees.iter().map(worktree_json).collect()),
        ),
    ]);
    payload
}
