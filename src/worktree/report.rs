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
use super::{land, rm, update};
use crate::git::{ObjectId, PendingOperation, c_quote, safe_diagnostic, shell_path, shell_word};
use crate::json::{self, Value};

/// The prefix of every `wsx new` line on stderr and of its verdict.
const NEW_PREFIX: &str = "wsx new: ";

/// The prefix of every `wsx update` line on stderr and of its verdict.
const UPDATE_PREFIX: &str = "wsx update: ";

/// The prefix of every `wsx land` line on stderr and of its verdict.
const LAND_PREFIX: &str = "wsx land: ";

/// The prefix of every `wsx rm` line on stderr and of its verdict.
const RM_PREFIX: &str = "wsx rm: ";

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
        Refusal::NoPersonalPath { declared } if declared.is_empty() => (
            vec![format!(
                "{workspace}'s .wsx.conf declares no personal path (an only line besides \
                 .wsx.conf and the worktree directory), so {branch} was not made from it; add \
                 an only line to .wsx.conf and commit a file under it"
            )],
            None,
        ),
        Refusal::NoPersonalPath { declared } => {
            let paths: Vec<String> = declared.iter().map(|path| quoted(path)).collect();
            (
                vec![format!(
                    "{workspace} tracks no file under the personal paths its .wsx.conf \
                     declares ({}), so {branch} was not made from it; commit a file under one \
                     of them",
                    paths.join(", ")
                )],
                None,
            )
        }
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
                        vec![format!("{first}; remove it with:"), format!("\t{command}")],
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
                            format!("\t{command}"),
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
                    "{NEW_PREFIX}{branch} was not fast-forwarded to {workspace}: {}",
                    safe_diagnostic(reason)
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

/// The line of a worktree in the middle of `operation`, refused as dirty
/// by `wsx <command>`.
fn operation_line(worktree: &str, operation: PendingOperation, command: &str) -> String {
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
        "{worktree} is in the middle of a {}; {how}, then run wsx {command} again; nothing \
         was merged",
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
            (vec![operation_line(&worktree, *operation, "update")], None)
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

/// git's `stderr`, made safe, without its trailing newline, after a `git
/// said:` line with each of its lines indented two spaces; nothing when it
/// is empty.
fn git_said(stderr: &[u8]) -> Vec<String> {
    let text = safe_diagnostic(&String::from_utf8_lossy(stderr));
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

/// The worktree of `report`, quoted for prose; empty when none was found.
fn land_worktree(report: &land::Report) -> String {
    report
        .worktree
        .as_deref()
        .map(quoted_path)
        .unwrap_or_default()
}

/// The integration ref of `report`, short (`origin/develop`) and quoted.
fn land_integration(report: &land::Report) -> String {
    quoted_short_ref(&report.integration)
}

/// `full_ref` without `refs/remotes/` or `refs/heads/` (`origin/develop`),
/// quoted.
fn quoted_short_ref(full_ref: &[u8]) -> String {
    let short = full_ref
        .strip_prefix(b"refs/remotes/".as_slice())
        .or_else(|| full_ref.strip_prefix(b"refs/heads/".as_slice()))
        .unwrap_or(full_ref);
    quoted(short)
}

/// After a merge left in this worktree: how to finish or undo it, after
/// `first`, and `git merge --continue` as the fix.
fn land_left_here(first: &str) -> (Vec<String>, Option<String>) {
    (
        vec![format!(
            "{first}, then run git merge --continue, or undo the merge with git merge --abort."
        )],
        Some("git merge --continue".to_owned()),
    )
}

/// After a merge wsx aborted in the workspace worktree: `first`, then the
/// command that runs the land there, `cd <worktree> && wsx land <branch>`,
/// as the fix; in prose when either operand cannot be quoted.
fn land_aborted_there(report: &land::Report, first: &str) -> (Vec<String>, Option<String>) {
    let path = report
        .worktree
        .as_deref()
        .and_then(|path| shell_path(path.as_os_str().as_bytes()));
    match (path, shell_word(&report.branch)) {
        (Some(path), Some(branch)) => {
            let command = format!("cd {path} && wsx land {branch}");
            (
                vec![
                    format!("{first} run the land in that worktree:"),
                    format!("\t{command}"),
                ],
                Some(command),
            )
        }
        _ => (
            vec![format!(
                "{first} run wsx land in that worktree, giving the branch name as its operand."
            )],
            None,
        ),
    }
}

/// The lines of `refusal`, without the prefix, and the command printed as
/// its fix, when one is.
fn land_refusal_lines(
    report: &land::Report,
    refusal: &land::Refusal,
) -> (Vec<String>, Option<String>) {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    let worktree = land_worktree(report);
    match refusal {
        land::Refusal::NoSuchBranch => (
            vec![format!(
                "no branch {branch} exists (wsx land reads only {}), so there is nothing to land",
                quoted(&[b"refs/heads/".as_slice(), &report.branch].concat())
            )],
            None,
        ),
        land::Refusal::ProtectedBranch => {
            let role = if report.branch == report.workspace_branch {
                "the workspace branch"
            } else {
                "the integration branch"
            };
            (
                vec![format!(
                    "{branch} is {role}, which wsx land never merges into {workspace}; give the \
                     name of a branch made from {workspace}"
                )],
                None,
            )
        }
        land::Refusal::NotFromWorkspace => (
            vec![format!(
                "{branch} shares no commit with {workspace} that is not on {}, so nothing \
                 shows it was made from the workspace branch; wsx land merges only such a \
                 branch, and nothing was merged",
                land_integration(report)
            )],
            None,
        ),
        land::Refusal::NotCheckedOut => (
            vec![format!(
                "no worktree has {workspace} checked out, so wsx land has nowhere to merge \
                 {branch} into it; check {workspace} out in a worktree, then run wsx land again"
            )],
            None,
        ),
        land::Refusal::DirtyWorktree { paths } => {
            let mut lines = vec![format!(
                "{workspace} has uncommitted changes in {worktree}:"
            )];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            lines.push(
                "Commit or stash them there, then run wsx land again; nothing was merged."
                    .to_owned(),
            );
            (lines, None)
        }
        land::Refusal::OperationInProgress { operation } => {
            (vec![operation_line(&worktree, *operation, "land")], None)
        }
        land::Refusal::MergeConflict { paths, aborted } => {
            let mut lines = vec![if *aborted {
                format!("merging {branch} into {workspace} in {worktree} conflicts in:")
            } else {
                format!("merging {branch} into {workspace} conflicts in:")
            }];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            let (rest, command) = if *aborted {
                land_aborted_there(
                    report,
                    "wsx aborted the merge there, so no checkout is left mid-merge; nothing \
                     was merged. To resolve the conflicts,",
                )
            } else {
                land_left_here(
                    "The merge is left in progress in this worktree, and wsx resolves \
                     nothing: resolve the files",
                )
            };
            lines.extend(rest);
            (lines, command)
        }
        land::Refusal::MergeNotCommitted { aborted, stderr } => {
            let mut lines = vec![if *aborted {
                format!("git did not commit the merge of {branch} into {workspace} in {worktree}.")
            } else {
                format!("git did not commit the merge of {branch} into {workspace}.")
            }];
            lines.extend(git_said(stderr));
            let (rest, command) = if *aborted {
                land_aborted_there(
                    report,
                    "wsx aborted the merge there; nothing was merged. Fix what stopped the \
                     commit, then",
                )
            } else {
                land_left_here(
                    "The merge is left in progress in this worktree: fix what stopped the commit",
                )
            };
            lines.extend(rest);
            (lines, command)
        }
        land::Refusal::UntrackedWouldBeOverwritten { paths, stderr } => {
            let mut lines = vec![format!(
                "merging {branch} into {workspace} in {worktree} would overwrite untracked files:"
            )];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            lines.push(format!(
                "Move or remove them, then run wsx land again; git left them as they were and \
                 did not move {workspace}, so nothing was merged."
            ));
            lines.extend(git_said(stderr));
            (lines, None)
        }
    }
}

/// The human form of a `wsx land` report: the verdict, or for a refusal
/// its lines.
pub fn land_human(report: &land::Report) -> Human {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    match &report.outcome {
        land::Outcome::Merged { commit } => Human {
            diagnostics: Vec::new(),
            verdict: Some(format!(
                "{LAND_PREFIX}merged {branch} into {workspace} in {}: {commit}",
                land_worktree(report)
            )),
        },
        land::Outcome::UpToDate => Human {
            diagnostics: Vec::new(),
            verdict: Some(format!(
                "{LAND_PREFIX}{workspace} already contains {branch}'s tip {}",
                report
                    .branch_tip
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            )),
        },
        land::Outcome::Refused(refusal) => {
            let (lines, _) = land_refusal_lines(report, refusal);
            let mut lines = lines.into_iter();
            let mut diagnostics: Vec<String> = lines
                .next()
                .map(|first| format!("{LAND_PREFIX}{first}"))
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
/// newline, without the prefix), paths, aborted (a bool for the merge
/// kinds, else null) and the printed command.
fn land_refusal_json(report: &land::Report, refusal: &land::Refusal) -> Value {
    let (lines, command) = land_refusal_lines(report, refusal);
    let paths: Vec<Value> = match refusal {
        land::Refusal::DirtyWorktree { paths }
        | land::Refusal::MergeConflict { paths, .. }
        | land::Refusal::UntrackedWouldBeOverwritten { paths, .. } => {
            paths.iter().map(|path| json::bytes(path)).collect()
        }
        _ => Vec::new(),
    };
    let aborted = match refusal {
        land::Refusal::MergeConflict { aborted, .. }
        | land::Refusal::MergeNotCommitted { aborted, .. } => Value::Bool(*aborted),
        land::Refusal::UntrackedWouldBeOverwritten { .. } => Value::Bool(false),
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

/// Land's payload for the JSON object: every member present whatever the
/// outcome, `null` where it does not apply (D-18).
pub fn land_json(report: &land::Report) -> Vec<(&'static str, Value)> {
    let refusal = match &report.outcome {
        land::Outcome::Refused(refusal) => land_refusal_json(report, refusal),
        _ => Value::Null,
    };
    vec![
        ("outcome", Value::Str(report.outcome.name().to_owned())),
        ("branch", json::bytes(&report.branch)),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("worktree", nullable_path(report.worktree.as_deref())),
        ("branch_tip", nullable_id(report.branch_tip.as_ref())),
        ("previous_tip", Value::Str(report.previous_tip.to_string())),
        ("tip", Value::Str(report.tip.to_string())),
        ("merge_commit", nullable_id(report.merge_commit())),
        ("refusal", refusal),
    ]
}

/// The lines of `refusal`, without the prefix, and the command printed as
/// its fix, when one is.
fn rm_refusal_lines(report: &rm::Report, refusal: &rm::Refusal) -> (Vec<String>, Option<String>) {
    let branch = quoted(&report.branch);
    let workspace = quoted(&report.workspace_branch);
    let worktree = report.worktree.as_deref();
    match refusal {
        rm::Refusal::NoSuchBranch => (
            vec![format!(
                "no branch {branch} exists (wsx rm reads only {}) and no record {} names it, \
                 so there is nothing to remove",
                quoted(&[b"refs/heads/".as_slice(), &report.branch].concat()),
                quoted(&report.record_ref)
            )],
            None,
        ),
        rm::Refusal::ProtectedBranch => {
            let role = if report.branch == report.workspace_branch {
                "the workspace branch"
            } else {
                "the integration branch"
            };
            (
                vec![format!(
                    "{branch} is {role}, which wsx rm never removes, even with --force; nothing \
                     was removed"
                )],
                None,
            )
        }
        rm::Refusal::CheckedOutElsewhere { worktrees } => {
            let mut lines = vec![format!(
                "{branch} is checked out in the main worktree or in more than one worktree, and \
                 wsx rm removes a branch only with the one worktree wsx new made for it, even \
                 with --force; nothing was removed. It is checked out in:"
            )];
            lines.extend(
                worktrees
                    .iter()
                    .map(|path| format!("  {}", quoted_path(path))),
            );
            lines.push(format!(
                "Switch each of them but the one wsx new made to another branch, such as \
                 {workspace}, then run wsx rm again."
            ));
            (lines, None)
        }
        rm::Refusal::LockedWorktree => {
            let path = worktree.map(quoted_path).unwrap_or_default();
            let first = format!(
                "{branch}'s worktree {path} is locked, and wsx rm never removes a locked \
                 worktree, even with --force; nothing was removed"
            );
            match worktree.and_then(|path| shell_path(path.as_os_str().as_bytes())) {
                Some(word) => {
                    let command = format!("git worktree unlock {word}");
                    (
                        vec![
                            format!("{first}. Unlock it, then run wsx rm again:"),
                            format!("\t{command}"),
                        ],
                        Some(command),
                    )
                }
                None => (
                    vec![format!(
                        "{first}. Unlock it with git worktree unlock, giving the worktree's \
                         path as its operand, then run wsx rm again."
                    )],
                    None,
                ),
            }
        }
        rm::Refusal::DirtyWorktree { paths, operation } => {
            let path = worktree.map(quoted_path).unwrap_or_default();
            let mut lines = Vec::new();
            if let Some(operation) = operation {
                lines.push(format!(
                    "{path} is in the middle of a {}; finish or abort it there.",
                    operation.word()
                ));
            }
            if !paths.is_empty() {
                lines.push(format!(
                    "{branch} has uncommitted or untracked work in {path}:"
                ));
                lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            }
            lines.push(
                "Commit, stash or remove it there, then run wsx rm again, or run wsx rm with \
                 --force to discard it; nothing was removed."
                    .to_owned(),
            );
            (lines, None)
        }
        rm::Refusal::Unrecorded => (
            vec![format!(
                "{branch} has no record {}, so wsx did not make it; wsx rm removes only \
                 branches wsx new made, and nothing was removed",
                quoted(&report.record_ref)
            )],
            None,
        ),
        rm::Refusal::NotMerged => match shell_word(&report.branch) {
            Some(word) => {
                let command = format!("wsx land {word}");
                (
                    vec![
                        format!(
                            "{branch} is not merged into {workspace}, so removing it would lose \
                             its work; nothing was removed. Land it, then run wsx rm again:"
                        ),
                        format!("\t{command}"),
                    ],
                    Some(command),
                )
            }
            None => (
                vec![format!(
                    "{branch} is not merged into {workspace}, so removing it would lose its \
                     work; nothing was removed. Land it with wsx land, giving the branch name \
                     as its operand, then run wsx rm again."
                )],
                None,
            ),
        },
        rm::Refusal::NotLanded { paths } => {
            let integration = quoted_short_ref(&report.integration);
            let mut lines = vec![format!(
                "{branch}'s own changes to these paths are not on {integration}:"
            )];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            lines.push(format!(
                "wsx rm reads {integration} as last fetched and never fetches; nothing was \
                 removed. If the pull request was merged recently, fetch it, then run wsx rm \
                 again:"
            ));
            let command = "wsx sync".to_owned();
            lines.push(format!("\t{command}"));
            (lines, Some(command))
        }
    }
}

/// How many of the ignored entries a removal deleted its verdict names.
const NAMED_IGNORED: usize = 3;

/// The verdict of a removal: the branch, its worktree with the count of
/// ignored entries deleted there and the first `NAMED_IGNORED` of them,
/// and its record.
fn rm_removed_verdict(report: &rm::Report) -> String {
    let branch = quoted(&report.branch);
    let record = quoted(&report.record_ref);
    match (&report.worktree, &report.ignored_removed) {
        (Some(worktree), Some(entries)) => {
            let count = entries.len();
            let noun = if count == 1 { "path" } else { "paths" };
            format!(
                "{RM_PREFIX}removed {branch}, its worktree {} with the {count} ignored {noun} \
                 in it{}, and its record {record}",
                quoted_path(worktree),
                ignored_list(entries)
            )
        }
        _ => format!("{RM_PREFIX}removed {branch} and its record {record}; it had no worktree"),
    }
}

/// ` (a, b, c, and N more)`: the first `NAMED_IGNORED` of `entries`
/// quoted, and how many more there are; empty when there are none.
fn ignored_list(entries: &[Vec<u8>]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let mut names: Vec<String> = entries
        .iter()
        .take(NAMED_IGNORED)
        .map(|entry| quoted(entry))
        .collect();
    if entries.len() > NAMED_IGNORED {
        names.push(format!("and {} more", entries.len() - NAMED_IGNORED));
    }
    format!(" ({})", names.join(", "))
}

/// The lines listing what `--force` discarded, under a heading; none when
/// it discarded nothing.
fn rm_discard_lines(report: &rm::Report) -> Vec<String> {
    let discarded = &report.discarded;
    if discarded.paths.is_empty() && discarded.commits.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![format!(
        "{RM_PREFIX}--force discarded this work of {}:",
        quoted(&report.branch)
    )];
    lines.extend(
        discarded
            .paths
            .iter()
            .map(|path| format!("  {}", quoted(path))),
    );
    lines.extend(
        discarded
            .commit_lines
            .iter()
            .map(|line| safe_diagnostic(&String::from_utf8_lossy(line)))
            .map(|line| format!("  commit {line}")),
    );
    lines
}

/// The human form of a `wsx rm` report: the discards and the verdict, or
/// for a refusal its lines.
pub fn rm_human(report: &rm::Report) -> Human {
    match &report.outcome {
        rm::Outcome::Removed => Human {
            diagnostics: rm_discard_lines(report),
            verdict: Some(rm_removed_verdict(report)),
        },
        rm::Outcome::RecordRemoved => Human {
            diagnostics: Vec::new(),
            verdict: Some(format!(
                "{RM_PREFIX}no branch {} exists, so removed its stale record {}, which named {}",
                quoted(&report.branch),
                quoted(&report.record_ref),
                report
                    .record
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            )),
        },
        rm::Outcome::Refused(refusal) => {
            let (lines, _) = rm_refusal_lines(report, refusal);
            let mut lines = lines.into_iter();
            let mut diagnostics: Vec<String> = lines
                .next()
                .map(|first| format!("{RM_PREFIX}{first}"))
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
/// newline, without the prefix), paths, aborted (always null) and the
/// printed command.
fn rm_refusal_json(report: &rm::Report, refusal: &rm::Refusal) -> Value {
    let (lines, command) = rm_refusal_lines(report, refusal);
    let paths: Vec<Value> = match refusal {
        rm::Refusal::NotLanded { paths } | rm::Refusal::DirtyWorktree { paths, .. } => {
            paths.iter().map(|path| json::bytes(path)).collect()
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

/// Rm's payload for the JSON object: every member present whatever the
/// outcome, `null` where it does not apply (D-18); `discarded` holds two
/// empty lists unless `--force` discarded something.
pub fn rm_json(report: &rm::Report) -> Vec<(&'static str, Value)> {
    let refusal = match &report.outcome {
        rm::Outcome::Refused(refusal) => rm_refusal_json(report, refusal),
        rm::Outcome::Removed | rm::Outcome::RecordRemoved => Value::Null,
    };
    let ignored_removed = report
        .ignored_removed
        .as_ref()
        .map_or(Value::Null, |entries| {
            Value::Int(i64::try_from(entries.len()).unwrap_or(i64::MAX))
        });
    vec![
        ("outcome", Value::Str(report.outcome.name().to_owned())),
        ("branch", json::bytes(&report.branch)),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("worktree", nullable_path(report.worktree.as_deref())),
        ("branch_tip", nullable_id(report.branch_tip.as_ref())),
        ("record_ref", json::bytes(&report.record_ref)),
        ("record", nullable_id(report.record.as_ref())),
        ("force", Value::Bool(report.force)),
        (
            "landed",
            report
                .landed
                .map_or(Value::Null, |landed| Value::Str(landed.kind().to_owned())),
        ),
        (
            "discarded",
            Value::Object(vec![
                (
                    "paths",
                    Value::Array(
                        report
                            .discarded
                            .paths
                            .iter()
                            .map(|path| json::bytes(path))
                            .collect(),
                    ),
                ),
                (
                    "commits",
                    Value::Array(
                        report
                            .discarded
                            .commits
                            .iter()
                            .map(|id| Value::Str(id.to_string()))
                            .collect(),
                    ),
                ),
            ]),
        ),
        ("ignored_removed", ignored_removed),
        ("refusal", refusal),
    ]
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use proptest::prelude::*;

    use super::*;
    use crate::git::MARKED_NAME;
    use crate::git::testing::sh_invocations;
    use crate::worktree::rm::Discarded;

    /// An object id of forty `digit`s.
    fn id(digit: char) -> ObjectId {
        let hex: String = std::iter::repeat_n(digit, 40).collect();
        ObjectId::from_hex(hex.as_bytes()).expect("a full hex id")
    }

    /// #143: git's tabs and other controls are printed escaped.
    #[test]
    fn git_said_escapes_controls() {
        let said = git_said(b"error: a\tb\n\ttouch x\x1b\n");
        assert_eq!(said, ["git said:", "  error: a\\tb", "  \\ttouch x\\u{1b}"]);
    }

    /// #143: git's reason for not fast-forwarding, and the subject of a
    /// discarded commit, are printed with their controls escaped.
    #[test]
    fn relayed_lines_of_new_and_rm_escape_controls() {
        let existing = new::Report {
            branch: b"feature/x".to_vec(),
            workspace_branch: b"workspace/dev".to_vec(),
            worktree: Some(PathBuf::from("/w")),
            tip: Some(id('1')),
            record_ref: b"refs/wsx/new/feature/x".to_vec(),
            record: Some(id('1')),
            sync: None,
            outcome: new::Outcome::Existing(BranchState::NotFastForwarded {
                reason: "a\tb\x1b".to_owned(),
            }),
        };
        let text = new_human(&existing).diagnostics.join("\n");
        assert!(text.ends_with(": a\\tb\\u{1b}"), "{text}");
        let removed = rm::Report {
            branch: b"feature/x".to_vec(),
            workspace_branch: b"workspace/dev".to_vec(),
            integration: b"refs/remotes/origin/develop".to_vec(),
            worktree: None,
            branch_tip: Some(id('1')),
            record_ref: b"refs/wsx/new/feature/x".to_vec(),
            record: None,
            force: true,
            landed: None,
            discarded: Discarded {
                commits: vec![id('1')],
                commit_lines: vec![b"1111111 a\tb\x1b".to_vec()],
                ..Discarded::default()
            },
            ignored_removed: None,
            outcome: rm::Outcome::Removed,
        };
        let lines = rm_human(&removed).diagnostics;
        assert_eq!(lines[1..], ["  commit 1111111 a\\tb\\u{1b}"]);
    }

    /// Every refusal of the four commands for `branch` with its worktree at
    /// `path`: the diagnostics joined into one text, and the command the
    /// JSON payload gives as the fix.
    fn refusals(branch: &[u8], path: &Path) -> Vec<(String, Human, Option<String>)> {
        let path = path.to_path_buf();
        let workspace = b"workspace/dev".to_vec();
        let integration = b"refs/remotes/origin/develop".to_vec();
        let record_ref = [b"refs/wsx/new/", branch].concat();
        let mut found = Vec::new();
        for refusal in [
            Refusal::ProtectedBranch,
            Refusal::StaleRecord,
            Refusal::WorktreePathExists,
        ] {
            let report = new::Report {
                branch: branch.to_vec(),
                workspace_branch: workspace.clone(),
                worktree: Some(path.clone()),
                tip: None,
                record_ref: record_ref.clone(),
                record: Some(id('1')),
                sync: None,
                outcome: new::Outcome::Refused(refusal.clone()),
            };
            let (_, command) = new_refusal_lines(&report, &refusal);
            found.push((
                format!("new {}", refusal.kind()),
                new_human(&report),
                command,
            ));
        }
        let merges = |aborted| {
            [
                update::Refusal::MergeConflict {
                    paths: vec![b"a".to_vec()],
                    aborted,
                },
                update::Refusal::MergeNotCommitted {
                    aborted,
                    stderr: b"hook".to_vec(),
                },
            ]
        };
        let updates = [
            update::Refusal::NoSuchBranch,
            update::Refusal::ProtectedBranch,
            update::Refusal::NotCheckedOut,
            update::Refusal::DirtyWorktree {
                paths: vec![b"a".to_vec()],
            },
            update::Refusal::OperationInProgress {
                operation: PendingOperation::Merge,
            },
            update::Refusal::UntrackedWouldBeOverwritten {
                paths: vec![b"a".to_vec()],
                stderr: Vec::new(),
            },
        ];
        for refusal in updates.into_iter().chain(merges(false)).chain(merges(true)) {
            let report = update::Report {
                branch: branch.to_vec(),
                workspace_branch: workspace.clone(),
                worktree: Some(path.clone()),
                previous_tip: Some(id('1')),
                workspace_tip: id('2'),
                tip: Some(id('1')),
                outcome: update::Outcome::Refused(refusal.clone()),
            };
            let (_, command) = update_refusal_lines(&report, &refusal);
            found.push((
                format!("update {}", refusal.kind()),
                update_human(&report),
                command,
            ));
        }
        let land_merges = |aborted| {
            [
                land::Refusal::MergeConflict {
                    paths: vec![b"a".to_vec()],
                    aborted,
                },
                land::Refusal::MergeNotCommitted {
                    aborted,
                    stderr: b"hook".to_vec(),
                },
            ]
        };
        let lands = [
            land::Refusal::NoSuchBranch,
            land::Refusal::ProtectedBranch,
            land::Refusal::NotFromWorkspace,
            land::Refusal::NotCheckedOut,
            land::Refusal::DirtyWorktree {
                paths: vec![b"a".to_vec()],
            },
            land::Refusal::OperationInProgress {
                operation: PendingOperation::Merge,
            },
            land::Refusal::UntrackedWouldBeOverwritten {
                paths: vec![b"a".to_vec()],
                stderr: Vec::new(),
            },
        ];
        for refusal in lands
            .into_iter()
            .chain(land_merges(false))
            .chain(land_merges(true))
        {
            let report = land::Report {
                branch: branch.to_vec(),
                workspace_branch: workspace.clone(),
                integration: integration.clone(),
                worktree: Some(path.clone()),
                branch_tip: Some(id('1')),
                previous_tip: id('2'),
                tip: id('2'),
                outcome: land::Outcome::Refused(refusal.clone()),
            };
            let (_, command) = land_refusal_lines(&report, &refusal);
            found.push((
                format!("land {}", refusal.kind()),
                land_human(&report),
                command,
            ));
        }
        for refusal in [
            rm::Refusal::NoSuchBranch,
            rm::Refusal::ProtectedBranch,
            rm::Refusal::Unrecorded,
            rm::Refusal::CheckedOutElsewhere {
                worktrees: vec![path.clone()],
            },
            rm::Refusal::LockedWorktree,
            rm::Refusal::DirtyWorktree {
                paths: vec![b"a".to_vec()],
                operation: None,
            },
            rm::Refusal::NotMerged,
            rm::Refusal::NotLanded {
                paths: vec![b"a".to_vec()],
            },
        ] {
            let report = rm::Report {
                branch: branch.to_vec(),
                workspace_branch: workspace.clone(),
                integration: integration.clone(),
                worktree: Some(path.clone()),
                branch_tip: Some(id('1')),
                record_ref: record_ref.clone(),
                record: Some(id('1')),
                force: false,
                landed: None,
                discarded: Discarded::default(),
                ignored_removed: None,
                outcome: rm::Outcome::Refused(refusal.clone()),
            };
            let (_, command) = rm_refusal_lines(&report, &refusal);
            found.push((format!("rm {}", refusal.kind()), rm_human(&report), command));
        }
        found
    }

    /// The lines of `human` set apart as commands: the tab-indented ones.
    fn command_lines(human: &Human) -> Vec<&str> {
        let lines = human.diagnostics.iter();
        lines.filter_map(|line| line.strip_prefix('\t')).collect()
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 48,
            failure_persistence: None,
            ..ProptestConfig::default()
        })]

        /// D-41 (W5, #140): whatever a branch or its worktree's directory is
        /// named, a name that starts with `-` and one with shell syntax
        /// included, every command the four lifecycle reports print is read
        /// by `/bin/sh` as exactly a command that was meant, with the name
        /// as one argument that does not start with `-`, and runs nothing
        /// else; the command in the JSON payload is held to the same. A name
        /// with no shell word is in no command at all. Control: an ordinary
        /// name is in each of the commands that take one. The shell reads the
        /// commands here, where `git::unsafe_command_word` would take the
        /// sentence "wsx update reads only <ref>" for one.
        #[test]
        fn no_printed_command_holds_an_unsafe_name(
            name in prop_oneof![MARKED_NAME, Just("feature/x".to_owned())]
        ) {
            let raw = name.as_bytes();
            let word = |text: &str| text.as_bytes().to_vec();
            for path in [PathBuf::from(&name), PathBuf::from(format!("/w/{name}"))] {
                let dir = path.as_os_str().as_bytes().to_vec();
                // What each printed command may be, as the shell reads it.
                let meant: Vec<Vec<Vec<Vec<u8>>>> = vec![
                    vec![vec![word("wsx"), word("rm"), raw.to_vec()]],
                    vec![vec![word("rmdir"), dir.clone()]],
                    vec![vec![word("wsx"), word("new"), raw.to_vec()]],
                    vec![
                        vec![word("cd"), dir.clone()],
                        vec![word("git"), word("merge"), word("--continue")],
                    ],
                    vec![
                        vec![word("cd"), dir.clone()],
                        vec![word("git"), word("merge"), word("--abort")],
                    ],
                    vec![
                        vec![word("cd"), dir.clone()],
                        vec![word("wsx"), word("land"), raw.to_vec()],
                    ],
                    vec![vec![word("git"), word("worktree"), word("unlock"), dir.clone()]],
                    vec![vec![word("wsx"), word("land"), raw.to_vec()]],
                    // Run in the worktree wsx was started in: no name.
                    vec![vec![word("git"), word("merge"), word("--continue")]],
                    vec![vec![word("wsx"), word("sync")]],
                ];
                let mut seen = vec![false; meant.len()];
                for (case, human, command) in refusals(raw, &path) {
                    let text = human.diagnostics.join("\n");
                    let lines = command_lines(&human);
                    // On a line of its own that starts with a tab (ER-12). The
                    // steps of a merge that stopped in this worktree hold no
                    // name and are said in the sentence.
                    if let Some(command) = &command {
                        let here = command.starts_with("git merge --");
                        let shown = lines.contains(&command.as_str())
                            || here && text.contains(command.as_str());
                        prop_assert!(shown, "{}: {}", case, text);
                    }
                    for line in lines.into_iter().chain(command.as_deref()) {
                        let ran = sh_invocations(line);
                        let at = meant.iter().position(|commands| *commands == ran);
                        prop_assert!(at.is_some(), "{}: {:?} in {}", case, line, text);
                        seen[at.expect("checked above")] = true;
                        for argument in ran.iter().flat_map(|command| command.iter().skip(1)) {
                            let option = argument.starts_with(b"-");
                            let own = argument == b"--continue" || argument == b"--abort";
                            prop_assert!(!option || own, "{}: {:?}", case, line);
                        }
                    }
                }
                if name == "feature/x" && path.is_absolute() {
                    prop_assert!(seen.iter().all(|seen| *seen), "control: {:?}", seen);
                }
            }
        }
    }
}
