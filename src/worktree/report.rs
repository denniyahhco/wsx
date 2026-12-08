//! The two forms of each lifecycle command's report: the human one,
//! diagnostic lines for stderr and the verdict line, and the payload of the
//! JSON object.
//!
//! Every byte value in prose goes through `git::c_quote`; in the JSON
//! payload every byte value goes through `json::bytes`. A printed command
//! appears only when `git::shell_word` (for a branch) or `git::shell_path`
//! (for a path) renders its operand, with a prose fallback otherwise.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::new::{self, BranchState, Refusal, SyncOutcome, SyncSummary};
use super::update;
use crate::git::{ObjectId, PendingOperation, c_quote, shell_path, shell_word};
use crate::json::{self, Value};

/// The prefix of every `wsx new` line on stderr and of its verdict.
const NEW_PREFIX: &str = "wsx new: ";

/// The prefix of every `wsx update` line on stderr and of its verdict.
const UPDATE_PREFIX: &str = "wsx update: ";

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

/// The lines of `refusal`, without the prefix, and the command printed as
/// its fix, when one is.
fn new_refusal_lines(report: &new::Report, refusal: &Refusal) -> (Vec<String>, Option<String>) {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    match refusal {
        Refusal::NoPersonalPath => (
            vec![format!(
                "{workspace} tracks no file under a personal path its .wsx.conf declares (an \
                 only line besides .wsx.conf and the worktree directory), so {branch} was not \
                 made from it; declare one there and commit a file under it"
            )],
            None,
        ),
        Refusal::ProtectedBranch => {
            let role = if report.branch == report.workspace_branch {
                "the workspace branch"
            } else {
                "the integration branch"
            };
            (
                vec![format!(
                    "{branch} is {role}, which wsx new never makes or records; choose another \
                     branch name"
                )],
                None,
            )
        }
        Refusal::StaleRecord => {
            let record = report.record.as_ref().map(ToString::to_string);
            let first = format!(
                "{} records {branch} at {}, but no branch {branch} exists, so the record is \
                 stale and wsx new writes nothing over it",
                quoted(&report.record_ref),
                record.unwrap_or_default()
            );
            match shell_word(&report.branch) {
                Some(word) => {
                    let command = format!("wsx rm {word}");
                    (
                        vec![format!("{first}; remove it with:"), command.clone()],
                        Some(command),
                    )
                }
                None => (
                    vec![format!(
                        "{first}; remove it with wsx rm, giving the branch name as its operand"
                    )],
                    None,
                ),
            }
        }
        Refusal::WorktreePathExists => {
            let path = report.worktree.as_deref();
            let first = format!(
                "{} already exists where {branch}'s worktree would go, and wsx new never builds \
                 into an existing path; move it aside",
                path.map(quoted_path).unwrap_or_default()
            );
            match path.and_then(|path| shell_path(path.as_os_str().as_bytes())) {
                Some(word) => {
                    let command = format!("rmdir {word}");
                    (
                        vec![
                            format!("{first}, or, when it is an empty directory, remove it with:"),
                            command.clone(),
                        ],
                        Some(command),
                    )
                }
                None => (
                    vec![format!(
                        "{first}, or remove it when it is an empty directory"
                    )],
                    None,
                ),
            }
        }
    }
}

/// The human form of a `wsx new` report: sync's own lines, then, when sync
/// refused or its fetch failed, the warning that new went on without it,
/// then the verdict, or for a refusal its lines.
pub fn new_human(report: &new::Report) -> Human {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    let mut diagnostics = Vec::new();
    if let Some(sync) = &report.sync {
        diagnostics.extend(sync.lines.iter().cloned());
        match &sync.outcome {
            SyncOutcome::Refused { kind, .. } => diagnostics.push(format!(
                "{NEW_PREFIX}sync refused ({kind}), so {branch} starts from {workspace} as it \
                 stands"
            )),
            SyncOutcome::Failed { kind, .. } => diagnostics.push(format!(
                "{NEW_PREFIX}sync's fetch failed ({kind}), so {branch} starts from {workspace} \
                 as it stands"
            )),
            SyncOutcome::Merged | SyncOutcome::UpToDate => {}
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
        new::Outcome::Attached => Some(format!(
            "{NEW_PREFIX}attached {branch} at {} in {}",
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
        new::Outcome::Existing(state) => {
            if let BranchState::NotFastForwarded { reason } = state {
                diagnostics.push(format!(
                    "{NEW_PREFIX}{branch} was not fast-forwarded to {workspace}: {reason}"
                ));
            }
            Some(existing_verdict(report, state))
        }
        new::Outcome::Refused(refusal) => {
            let (lines, _) = new_refusal_lines(report, refusal);
            let mut lines = lines.into_iter();
            diagnostics.extend(lines.next().map(|first| format!("{NEW_PREFIX}{first}")));
            diagnostics.extend(lines);
            None
        }
    };
    Human {
        diagnostics,
        verdict,
    }
}

/// The verdict of a re-run that found the branch's worktree in `state`.
fn existing_verdict(report: &new::Report, state: &BranchState) -> String {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    let tip = report
        .tip
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    let worktree = report
        .worktree
        .as_deref()
        .map(quoted_path)
        .unwrap_or_default();
    let what = match state {
        BranchState::UpToDate => format!("at {workspace}'s tip {tip}"),
        BranchState::FastForwarded => format!("fast-forwarded to {workspace}'s tip {tip}"),
        BranchState::Started => format!("left at {tip}: it has commits of its own"),
        BranchState::NotFastForwarded { .. } => {
            format!("left at {tip}: it was not fast-forwarded")
        }
    };
    format!("{NEW_PREFIX}{branch} already has its worktree in {worktree}, {what}")
}

/// The `sync` member: what sync did, its refusal or failure kind and the
/// warning.
fn sync_json(sync: &SyncSummary) -> Value {
    let (outcome, kind, message) = match &sync.outcome {
        SyncOutcome::Merged => ("merged", Value::Null, Value::Null),
        SyncOutcome::UpToDate => ("up_to_date", Value::Null, Value::Null),
        SyncOutcome::Refused { kind, message } => (
            "refused",
            Value::Str((*kind).to_owned()),
            Value::Str(message.clone()),
        ),
        SyncOutcome::Failed { kind, message } => (
            "failed",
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

/// The refusal member: kind, message (the refusal's lines joined with a
/// newline, without the prefix), paths, aborted (always null) and the
/// printed command; the same members as sync's.
fn new_refusal_json(report: &new::Report, refusal: &Refusal) -> Value {
    let (lines, command) = new_refusal_lines(report, refusal);
    let paths: Vec<Value> = match (refusal, report.worktree.as_deref()) {
        (Refusal::WorktreePathExists, Some(path)) => {
            vec![json::bytes(path.as_os_str().as_bytes())]
        }
        _ => Vec::new(),
    };
    Value::Object(vec![
        ("kind", Value::Str(refusal.kind().to_owned())),
        ("message", Value::Str(lines.join("\n"))),
        ("paths", Value::Array(paths)),
        ("aborted", Value::Null),
        (
            "fix",
            command.map_or(Value::Null, |command| json::bytes(command.as_bytes())),
        ),
    ])
}

/// New's payload for the JSON object: every member present whatever the
/// outcome, `null` where it does not apply (D-18).
pub fn new_json(report: &new::Report) -> Vec<(&'static str, Value)> {
    let (outcome, branch_state, refusal) = match &report.outcome {
        new::Outcome::Created => ("created", Value::Null, Value::Null),
        new::Outcome::Attached => ("attached", Value::Null, Value::Null),
        new::Outcome::Existing(state) => {
            ("existing", Value::Str(state.kind().to_owned()), Value::Null)
        }
        new::Outcome::Refused(refusal) => {
            ("refused", Value::Null, new_refusal_json(report, refusal))
        }
    };
    vec![
        ("outcome", Value::Str(outcome.to_owned())),
        ("branch", json::bytes(&report.branch)),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("worktree", nullable_path(report.worktree.as_deref())),
        ("tip", nullable_id(report.tip.as_ref())),
        ("record_ref", json::bytes(&report.record_ref)),
        ("record", nullable_id(report.record.as_ref())),
        ("branch_state", branch_state),
        ("sync", report.sync.as_ref().map_or(Value::Null, sync_json)),
        ("refusal", refusal),
    ]
}

/// The worktree of `report`, quoted for prose; empty when none was found.
fn update_worktree(report: &update::Report) -> String {
    report
        .worktree
        .as_deref()
        .map(quoted_path)
        .unwrap_or_default()
}

/// The lines naming how to finish or undo the merge left in the branch's
/// worktree, after `first`, and the command printed as the fix: `cd` to the
/// worktree, then `git merge --continue`, and the same with `--abort`; in
/// prose when `shell_path` cannot render the path.
fn left_merge_lines(report: &update::Report, first: &str) -> (Vec<String>, Option<String>) {
    let word = report
        .worktree
        .as_deref()
        .and_then(|path| shell_path(path.as_os_str().as_bytes()));
    match word {
        Some(word) => {
            let resume = format!("cd {word} && git merge --continue");
            (
                vec![
                    format!(
                        "{first}, then run git merge --continue there, or undo the merge with git merge --abort:"
                    ),
                    format!("\t{resume}"),
                    format!("\tcd {word} && git merge --abort"),
                ],
                Some(resume),
            )
        }
        None => (
            vec![format!(
                "{first}, then run git merge --continue in that worktree, or undo the merge \
                 with git merge --abort there."
            )],
            None,
        ),
    }
}

/// The line of a worktree in the middle of `operation`, refused as dirty.
fn operation_line(worktree: &str, operation: PendingOperation) -> String {
    let how = match operation {
        PendingOperation::Sequencer => "finish it with git cherry-pick --continue or git revert \
                                        --continue, or undo it with --abort"
            .to_owned(),
        PendingOperation::Am => {
            "finish it with git am --continue, or undo it with git am --abort".to_owned()
        }
        _ => {
            let op = operation.word();
            format!("finish it with git {op} --continue or undo it with git {op} --abort")
        }
    };
    format!(
        "{worktree} is in the middle of a {}; {how}, then run wsx update again; nothing was \
         merged",
        operation.word()
    )
}

/// The lines of `refusal`, without the prefix, and the command printed as
/// its fix, when one is.
fn update_refusal_lines(
    report: &update::Report,
    refusal: &update::Refusal,
) -> (Vec<String>, Option<String>) {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    let worktree = update_worktree(report);
    match refusal {
        update::Refusal::NoSuchBranch => (
            vec![format!(
                "no branch {branch} exists (wsx update reads only {}), so there is nothing to \
                 update",
                quoted(&[b"refs/heads/".as_slice(), &report.branch].concat())
            )],
            None,
        ),
        update::Refusal::ProtectedBranch => {
            let role = if report.branch == report.workspace_branch {
                "the workspace branch"
            } else {
                "the integration branch"
            };
            (
                vec![format!(
                    "{branch} is {role}, which wsx update never merges into; give the name of a \
                     branch made with wsx new"
                )],
                None,
            )
        }
        update::Refusal::NotCheckedOut => {
            let first = format!(
                "no worktree has {branch} checked out, so wsx update has nowhere to merge \
                 {workspace} into it"
            );
            match shell_word(&report.branch) {
                Some(word) => {
                    let command = format!("wsx new {word}");
                    (
                        vec![format!("{first}; attach it with:"), format!("\t{command}")],
                        Some(command),
                    )
                }
                None => (
                    vec![format!(
                        "{first}; attach it with wsx new, giving the branch name as its operand"
                    )],
                    None,
                ),
            }
        }
        update::Refusal::DirtyWorktree { paths } => {
            let mut lines = vec![format!("{branch} has uncommitted changes in {worktree}:")];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            lines.push(
                "Commit or stash them there, then run wsx update again; nothing was merged."
                    .to_owned(),
            );
            (lines, None)
        }
        update::Refusal::OperationInProgress { operation } => {
            (vec![operation_line(&worktree, *operation)], None)
        }
        update::Refusal::MergeConflict { paths, .. } => {
            let mut lines = vec![format!(
                "merging {workspace} into {branch} in {worktree} conflicts in:"
            )];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            let (rest, command) = left_merge_lines(
                report,
                "The merge is left in progress in that worktree, and wsx resolves nothing: \
                 resolve the files",
            );
            lines.extend(rest);
            (lines, command)
        }
        update::Refusal::MergeNotCommitted { stderr, .. } => {
            let mut lines = vec![format!(
                "git did not commit the merge of {workspace} into {branch} in {worktree}."
            )];
            lines.extend(git_said(stderr));
            let (rest, command) = left_merge_lines(
                report,
                "The merge is left in progress in that worktree: fix what stopped the commit",
            );
            lines.extend(rest);
            (lines, command)
        }
        update::Refusal::UntrackedWouldBeOverwritten { paths, stderr } => {
            let mut lines = vec![format!(
                "merging {workspace} into {branch} in {worktree} would overwrite untracked files:"
            )];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            lines.push(format!(
                "Move or remove them, then run wsx update again; git left them as they were and \
                 did not move {branch}, so nothing was merged."
            ));
            lines.extend(git_said(stderr));
            (lines, None)
        }
    }
}

/// git's `stderr` as lossy UTF-8 without its trailing newline, after a `git
/// said:` line with each of its lines indented two spaces; nothing when it
/// is empty.
fn git_said(stderr: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(stderr);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    if text.is_empty() {
        return Vec::new();
    }
    std::iter::once("git said:".to_owned())
        .chain(text.split('\n').map(|line| format!("  {line}")))
        .collect()
}

/// The human form of a `wsx update` report: the verdict, or for a refusal
/// its lines.
pub fn update_human(report: &update::Report) -> Human {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    let tip = report
        .tip
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    match &report.outcome {
        update::Outcome::Merged { .. } => Human {
            diagnostics: Vec::new(),
            verdict: Some(format!(
                "{UPDATE_PREFIX}merged {workspace} into {branch} in {}: {tip}",
                update_worktree(report)
            )),
        },
        update::Outcome::FastForwarded => Human {
            diagnostics: Vec::new(),
            verdict: Some(format!(
                "{UPDATE_PREFIX}fast-forwarded {branch} to {workspace}'s tip {tip} in {}",
                update_worktree(report)
            )),
        },
        update::Outcome::UpToDate => Human {
            diagnostics: Vec::new(),
            verdict: Some(format!(
                "{UPDATE_PREFIX}{branch} already contains {workspace}'s tip {}",
                report.workspace_tip
            )),
        },
        update::Outcome::Refused(refusal) => {
            let (lines, _) = update_refusal_lines(report, refusal);
            let mut lines = lines.into_iter();
            let mut diagnostics: Vec<String> = lines
                .next()
                .map(|first| format!("{UPDATE_PREFIX}{first}"))
                .into_iter()
                .collect();
            diagnostics.extend(lines);
            Human {
                diagnostics,
                verdict: None,
            }
        }
    }
}

/// The refusal member: kind, message (the refusal's lines joined with a
/// newline, without the prefix), paths, aborted (false for the merge
/// kinds, else null) and the printed command.
fn update_refusal_json(report: &update::Report, refusal: &update::Refusal) -> Value {
    let (lines, command) = update_refusal_lines(report, refusal);
    let paths: Vec<Value> = match refusal {
        update::Refusal::DirtyWorktree { paths }
        | update::Refusal::MergeConflict { paths, .. }
        | update::Refusal::UntrackedWouldBeOverwritten { paths, .. } => {
            paths.iter().map(|path| json::bytes(path)).collect()
        }
        _ => Vec::new(),
    };
    let aborted = match refusal {
        update::Refusal::MergeConflict { aborted, .. }
        | update::Refusal::MergeNotCommitted { aborted, .. } => Value::Bool(*aborted),
        update::Refusal::UntrackedWouldBeOverwritten { .. } => Value::Bool(false),
        _ => Value::Null,
    };
    Value::Object(vec![
        ("kind", Value::Str(refusal.kind().to_owned())),
        ("message", Value::Str(lines.join("\n"))),
        ("paths", Value::Array(paths)),
        ("aborted", aborted),
        (
            "fix",
            command.map_or(Value::Null, |command| json::bytes(command.as_bytes())),
        ),
    ])
}

/// Update's payload for the JSON object: every member present whatever
/// the outcome, `null` where it does not apply (D-18).
pub fn update_json(report: &update::Report) -> Vec<(&'static str, Value)> {
    let refusal = match &report.outcome {
        update::Outcome::Refused(refusal) => update_refusal_json(report, refusal),
        _ => Value::Null,
    };
    vec![
        ("outcome", Value::Str(report.outcome.name().to_owned())),
        ("branch", json::bytes(&report.branch)),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("worktree", nullable_path(report.worktree.as_deref())),
        ("previous_tip", nullable_id(report.previous_tip.as_ref())),
        (
            "workspace_tip",
            Value::Str(report.workspace_tip.to_string()),
        ),
        ("tip", nullable_id(report.tip.as_ref())),
        ("merge_commit", nullable_id(report.merge_commit())),
        ("refusal", refusal),
    ]
}
