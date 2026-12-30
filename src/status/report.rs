//! The two forms of a status report: the lines for a person and the payload of
//! the JSON object. Both come from the same `Report`.
//!
//! What check reports too is rendered by `check::report`, so the two commands
//! print it alike (D-02). Every branch, ref and remote in the lines goes
//! through `git::c_quote`, so no control byte in a name reaches the terminal
//! raw; in the payload every byte value goes through `json::bytes`.

use super::{Cut, History, Judgement, NotJudged, Operation, Report, Worktree, cut_from, cuts_of};
use crate::check;
use crate::git::c_quote;
use crate::json::{self, Value};
use crate::worktree::landed::Landed;

/// `bytes` in git's C-style quoting, for prose.
pub(super) fn quoted(bytes: &[u8]) -> String {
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
        (worktree.paused == Some(Operation::Rebase), "rebasing"),
        (worktree.paused == Some(Operation::Bisect), "bisecting"),
        (worktree.locked, "locked"),
        (worktree.prunable, "prunable"),
        (worktree.missing == Ok(true), "directory missing"),
        (worktree.missing.is_err(), "directory not readable"),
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
        None if worktree.judgement == Judgement::NotJudged(NotJudged::NoBranch) => {
            "no branch".to_owned()
        }
        None => "branch not known".to_owned(),
    };
    let words = if words.is_empty() {
        String::new()
    } else {
        format!(" ({})", words.join(", "))
    };
    format!("  {}: {branch}{words}", quoted(&worktree.path))
}

/// What a line says of a branch's work: whether it is merged into the
/// workspace branch and landed on the integration branch, or why neither was
/// judged.
fn judgement_text(judgement: Judgement) -> String {
    match judgement {
        Judgement::Judged { merged, landed } => {
            let merged = if merged { "merged" } else { "not merged" };
            let landed = match landed {
                None => "not landed".to_owned(),
                // Nothing landed: there was nothing to land (D-07).
                Some(Landed::NoChanges) => "no changes of its own".to_owned(),
                Some(method) => format!("landed ({})", method.kind()),
            };
            format!("{merged}, {landed}")
        }
        Judgement::NotJudged(reason) => {
            let reason = match reason {
                NotJudged::NoBranch => "no branch is checked out",
                NotJudged::Unborn => "the branch has no commit yet",
                NotJudged::Unrecorded => "wsx has no record of the branch",
                NotJudged::ShallowHistory => "the history is shallow",
                NotJudged::TimedOut => "a check ran into its time limit",
                NotJudged::MissingObjects => {
                    "objects the check needs are not in this clone: it is partial, or damaged"
                }
                NotJudged::WorktreeUnreadable => "wsx cannot read the worktree",
            };
            format!("not judged: {reason}")
        }
    }
}

/// What a line says of `cut` after its source: the PR branch, whether it is
/// gone, and whether the source has moved.
fn cut_text(cut: &Cut) -> String {
    let mut text = format!("cut to {}", quoted(&cut.pr_branch));
    if !cut.pr_branch_exists {
        text.push_str(", PR branch gone");
    }
    if cut.source_moved == Some(true) {
        text.push_str(", source moved since the cut");
    }
    text
}

/// The line of one worktree, then one for what became of its branch's work,
/// one for the source the branch was cut from and one per cut of it.
fn worktree_lines(worktree: &Worktree, cuts: &[Cut]) -> Vec<String> {
    let judgement = judgement_text(worktree.judgement);
    let mut lines = vec![worktree_line(worktree), format!("    {judgement}")];
    if let Some(branch) = &worktree.branch {
        let source = cut_from(cuts, branch);
        lines.extend(source.map(|source| format!("    cut from {}", quoted(source))));
        let cuts = cuts_of(cuts, branch).into_iter();
        lines.extend(cuts.map(|cut| format!("    {}", cut_text(cut))));
    }
    lines
}

/// The cuts whose source no worktree has checked out, under a heading of
/// their own, or nothing when there is none.
fn other_cut_lines(report: &Report) -> Vec<String> {
    let held = |source: &[u8]| {
        let mut branches = report.worktrees.iter().map(|worktree| &worktree.branch);
        branches.any(|branch| branch.as_deref() == Some(source))
    };
    let mut lines = Vec::new();
    for cut in report.cuts.iter().filter(|cut| !held(&cut.source)) {
        if lines.is_empty() {
            lines.push("cuts of branches in no worktree:".to_owned());
        }
        let gone = if cut.source_exists {
            ""
        } else {
            " (branch gone)"
        };
        let source = quoted(&cut.source);
        lines.push(format!("  {source}{gone}: {}", cut_text(cut)));
    }
    lines
}

/// The report for a person: one line per fact, then the worktrees, each with
/// its branch's cuts, then the cuts no worktree shows.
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
    for worktree in &report.worktrees {
        lines.extend(worktree_lines(worktree, &report.cuts));
    }
    lines.extend(other_cut_lines(report));
    lines
}

/// `worktree` as an element of the payload's `worktrees`, its cuts named by
/// their PR branch, the key into the payload's `cuts`.
fn worktree_json(worktree: &Worktree, cuts: &[Cut]) -> Value {
    let tip = worktree.tip.as_ref();
    let text = |name: Option<&str>| name.map_or(Value::Null, |name| Value::Str(name.to_owned()));
    let judgement = worktree.judgement;
    let missing = worktree.missing.as_ref();
    let branch = worktree.branch.as_deref();
    let of = branch.map_or_else(Vec::new, |branch| cuts_of(cuts, branch));
    let names = of.into_iter().map(|cut| json::bytes(&cut.pr_branch));
    Value::Object(vec![
        ("path", json::bytes(&worktree.path)),
        ("main", Value::Bool(worktree.main)),
        ("branch", nullable(branch)),
        (
            "rebasing",
            Value::Bool(worktree.paused == Some(Operation::Rebase)),
        ),
        (
            "bisecting",
            Value::Bool(worktree.paused == Some(Operation::Bisect)),
        ),
        (
            "tip",
            tip.map_or(Value::Null, |tip| Value::Str(tip.to_string())),
        ),
        ("locked", Value::Bool(worktree.locked)),
        ("prunable", Value::Bool(worktree.prunable)),
        (
            "missing",
            missing.map_or(Value::Null, |gone| Value::Bool(*gone)),
        ),
        ("missing_reason", text(missing.err().map(String::as_str))),
        ("recorded", Value::Bool(worktree.recorded)),
        (
            "merged",
            judgement.merged().map_or(Value::Null, Value::Bool),
        ),
        ("landed", text(judgement.landed())),
        (
            "not_judged",
            text(judgement.not_judged().map(NotJudged::name)),
        ),
        ("cuts", Value::Array(names.collect())),
        (
            "cut_from",
            nullable(branch.and_then(|branch| cut_from(cuts, branch))),
        ),
    ])
}

/// `cut` as an element of the payload's `cuts`.
fn cut_json(cut: &Cut) -> Value {
    Value::Object(vec![
        ("pr_branch", json::bytes(&cut.pr_branch)),
        ("pr_branch_exists", Value::Bool(cut.pr_branch_exists)),
        ("source", json::bytes(&cut.source)),
        ("source_tip", Value::Str(cut.source_tip.to_string())),
        ("source_exists", Value::Bool(cut.source_exists)),
        (
            "source_moved",
            cut.source_moved.map_or(Value::Null, Value::Bool),
        ),
    ])
}

/// `name` as a byte value, or `null` for none.
fn nullable(name: Option<&[u8]>) -> Value {
    name.map_or(Value::Null, json::bytes)
}

/// The status payload for the JSON object: check's own fields, then the
/// remotes (`null` for none), the commit counts, the history they come from,
/// the worktrees and every cut.
pub fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let cuts = &report.cuts;
    let worktrees = report.worktrees.iter();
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
            Value::Array(worktrees.map(|entry| worktree_json(entry, cuts)).collect()),
        ),
        ("cuts", Value::Array(cuts.iter().map(cut_json).collect())),
    ]);
    payload
}
