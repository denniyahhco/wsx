//! The two forms of a status report: the lines for a person and the payload of
//! the JSON object. Both come from the same `Report`.
//!
//! What check reports too is rendered by `check::report`, so the two commands
//! print it alike (D-02). Every branch, ref and remote in the lines goes
//! through `git::c_quote`, so no control byte in a name reaches the terminal
//! raw; in the payload every byte value goes through `json::bytes`.

use super::Report;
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

/// The report for a person, one line per fact.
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
    vec![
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
            "commits: {} ahead of {integration}, {} behind",
            report.ahead, report.behind
        ),
        check::report::staleness_line(&check.staleness, &integration),
        format!("divergence: {divergence}"),
    ]
}

/// The status payload for the JSON object: check's own fields, then the
/// remotes (`null` for none) and the commit counts.
pub fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let remote = |name: &Option<Vec<u8>>| name.as_deref().map_or(Value::Null, json::bytes);
    let mut payload = check::report::json(&report.check);
    payload.extend([
        ("base_remote", remote(&report.base_remote)),
        ("push_remote", remote(&report.push_remote)),
        ("ahead", Value::Int(report.ahead)),
        ("behind", Value::Int(report.behind)),
    ]);
    payload
}
