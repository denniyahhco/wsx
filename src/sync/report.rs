//! The two forms of a sync run's report: the human one, diagnostic lines
//! for stderr and the verdict line, and the payload of the JSON object.
//!
//! Every byte value in prose goes through `git::c_quote`, so a control byte
//! in a branch name or a path never reaches the terminal raw; in the JSON
//! payload every byte value goes through `json::bytes` instead. A printed
//! command appears only when `git::shell_word` (or, for a worktree path,
//! `git::shell_path`) renders its operand. Neither
//! form holds a remote's URL, which can carry credentials.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{Local, LocalStatus, Outcome, Refusal, Report};
use crate::git::{ObjectId, PendingOperation, c_quote, safe_diagnostic, shell_path, shell_word};
use crate::json::{self, Value};

/// The prefix of every sync line on stderr and of the verdict.
const PREFIX: &str = "wsx sync: ";

/// The reflog subject of the override printed when the record already
/// holds the tip: one word `shell_word` prints bare, and not sync's own.
const OVERRIDE_REASON: &str = "wsx-sync-override";

/// A sync run's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: what happened to the local integration branch, or a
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

/// The worktree the report names, quoted, or nothing when there is none.
fn worktree_name(report: &Report) -> String {
    report
        .worktree
        .as_deref()
        .map(quoted_path)
        .unwrap_or_default()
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
        Refusal::IntegrationRewritten { recorded, tip } => {
            let workspace = quoted(&report.workspace_branch);
            let mut lines = vec![
                format!(
                    "{} was rewritten: its tip {tip} does not descend from {recorded}, the \
                     integration commit wsx sync last merged into {workspace}.",
                    integration_name(report)
                ),
                format!(
                    "Merging it would bring a second lineage into {workspace}, which later PR \
                     cuts would replay, so nothing was merged."
                ),
            ];
            let override_line = format!("If {workspace} should take the new history anyway");
            // A record already at the tip was carried over an unrecorded
            // merge; rewriting the value it holds appends no reflog entry,
            // so the override appends one that is not sync's.
            let marks = report.previous_record.as_ref() == Some(tip);
            let action = if marks {
                "add a reflog entry of your own to the record"
            } else {
                "record the new tip"
            };
            match shell_word(&report.record_ref) {
                Some(word) => {
                    let command = if marks {
                        format!("git reflog write {word} {tip} {tip} {OVERRIDE_REASON}")
                    } else {
                        format!("git update-ref {word} {tip}")
                    };
                    lines.push(format!(
                        "{override_line}, {action}, then run wsx sync again:"
                    ));
                    lines.push(format!("\t{command}"));
                    (lines, Some(command))
                }
                None => {
                    lines.push(format!(
                        "{override_line}, {action} by hand, then run wsx sync again."
                    ));
                    (lines, None)
                }
            }
        }
        Refusal::DirtyWorktree { paths } => {
            let mut lines = vec![format!(
                "{} has uncommitted changes in {}:",
                quoted(&report.workspace_branch),
                worktree_name(report)
            )];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            lines.push(format!(
                "Commit or stash them there, then run wsx sync again; {}",
                closing(report)
            ));
            (lines, None)
        }
        Refusal::OperationInProgress { operation } => {
            let worktree = worktree_name(report);
            let line = match operation {
                PendingOperation::Sequencer => format!(
                    "{worktree} is in the middle of a cherry-pick or revert; finish it with git \
                     cherry-pick --continue or git revert --continue, or undo it with --abort, \
                     then run wsx sync again; {}",
                    closing(report)
                ),
                PendingOperation::Am => format!(
                    "{worktree} is in the middle of git am; finish it with git am --continue, or \
                     undo it with git am --abort, then run wsx sync again; {}",
                    closing(report)
                ),
                _ => {
                    let op = operation.word();
                    format!(
                        "{worktree} is in the middle of a {op}; finish it with git {op} \
                         --continue or undo it with git {op} --abort, then run wsx sync again; {}",
                        closing(report)
                    )
                }
            };
            (vec![line], None)
        }
        Refusal::MergeConflict { paths, aborted } => conflict_lines(report, paths, *aborted),
        Refusal::UntrackedWouldBeOverwritten { paths, stderr } => {
            let mut lines = vec![format!(
                "merging {} into {} in {} would overwrite untracked files:",
                integration_name(report),
                quoted(&report.workspace_branch),
                worktree_name(report)
            )];
            lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
            lines.push(format!(
                "Move or remove them, then run wsx sync again; git left them as they were and \
                 did not move {}, so nothing was merged.",
                quoted(&report.workspace_branch)
            ));
            lines.extend(git_said(stderr));
            (lines, None)
        }
        Refusal::MergeNotCommitted { aborted, stderr } => {
            not_committed_lines(report, *aborted, stderr)
        }
        Refusal::SyncInProgress { lock } => (
            vec![format!(
                "another wsx sync is running in this repository and holds the lock on {}; run \
                 wsx sync again once it has finished",
                quoted_path(lock)
            )],
            None,
        ),
    }
}

/// A merge stopped before its commit: aborted in another worktree, or left
/// in this one.
fn not_committed_lines(
    report: &Report,
    aborted: bool,
    stderr: &[u8],
) -> (Vec<String>, Option<String>) {
    let workspace = quoted(&report.workspace_branch);
    let integration = integration_name(report);
    let first = if aborted {
        format!(
            "git did not commit the merge of {integration} into {workspace} in {}.",
            worktree_name(report)
        )
    } else {
        format!("git did not commit the merge of {integration} into {workspace}.")
    };
    let mut lines = vec![first];
    lines.extend(git_said(stderr));
    if !aborted {
        lines.push(
            "The merge is left in progress in this worktree: fix what stopped the commit, then \
             run git merge --continue, or undo the merge with git merge --abort."
                .to_owned(),
        );
        return (lines, Some("git merge --continue".to_owned()));
    }
    let aborted_line = "wsx aborted the merge there, so no checkout is left mid-merge; nothing was \
                        merged. Fix what stopped the commit, then run";
    let word = report
        .worktree
        .as_deref()
        .and_then(|path| shell_path(path.as_os_str().as_bytes()));
    match word {
        Some(word) => {
            let command = format!("cd {word} && wsx sync");
            lines.push(format!("{aborted_line} the sync in that worktree:"));
            lines.push(format!("\t{command}"));
            (lines, Some(command))
        }
        None => {
            lines.push(format!("{aborted_line} wsx sync in that worktree."));
            (lines, None)
        }
    }
}

/// git's `stderr`, made safe, without its trailing newline, after a `git
/// said:` line with each of its lines indented two spaces; nothing when it is
/// empty.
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

/// A merge conflict's lines and command: aborted in another worktree, or
/// left in this one.
fn conflict_lines(
    report: &Report,
    paths: &[Vec<u8>],
    aborted: bool,
) -> (Vec<String>, Option<String>) {
    let workspace = quoted(&report.workspace_branch);
    let integration = integration_name(report);
    let first = if aborted {
        format!(
            "merging {integration} into {workspace} in {} conflicts in:",
            worktree_name(report)
        )
    } else {
        format!("merging {integration} into {workspace} conflicts in:")
    };
    let mut lines = vec![first];
    lines.extend(paths.iter().map(|path| format!("  {}", quoted(path))));
    if !aborted {
        lines.push(
            "The merge is left in progress in this worktree, and wsx resolves nothing: resolve \
             the files, then run git merge --continue, or undo the merge with git merge --abort."
                .to_owned(),
        );
        return (lines, Some("git merge --continue".to_owned()));
    }
    let aborted_line = "wsx aborted the merge there, so no checkout is left mid-merge; nothing was \
                        merged. To resolve the conflicts,";
    let word = report
        .worktree
        .as_deref()
        .and_then(|path| shell_path(path.as_os_str().as_bytes()));
    match word {
        Some(word) => {
            let command = format!("cd {word} && wsx sync");
            lines.push(format!("{aborted_line} run the sync in that worktree:"));
            lines.push(format!("\t{command}"));
            (lines, Some(command))
        }
        None => {
            lines.push(format!("{aborted_line} run wsx sync in that worktree."));
            (lines, None)
        }
    }
}

/// The diagnostic line for the local integration branch, when it moved or
/// was left stale or diverged. A refusal other than a refused merge hides
/// only the fast-forward, which its closing clause names instead.
fn local_line(report: &Report) -> Option<String> {
    // A refused merge's lines have no closing clause, so the move is named
    // here.
    let conflict = matches!(
        report.outcome,
        Outcome::Refused(
            Refusal::MergeConflict { .. }
                | Refusal::UntrackedWouldBeOverwritten { .. }
                | Refusal::MergeNotCommitted { .. }
        )
    );
    let local = report.local.as_ref()?;
    if report.refuses() && !conflict && local.status == LocalStatus::FastForwarded {
        return None;
    }
    match local.status {
        LocalStatus::FastForwarded => Some(format!(
            "{PREFIX}fast-forwarded {} to {}",
            quoted(&local.branch),
            integration_name(report)
        )),
        LocalStatus::StaleCheckedOut { ref worktree } => Some(format!(
            "{PREFIX}local {} is stale: it is checked out in {}, so wsx did not fast-forward it \
             to {}",
            quoted(&local.branch),
            quoted_path(worktree),
            integration_name(report)
        )),
        LocalStatus::Diverged => Some(format!(
            "{PREFIX}local {} has commits {} does not, so wsx left it alone; wsx never \
             force-moves a branch",
            quoted(&local.branch),
            integration_name(report)
        )),
        LocalStatus::UpToDate => None,
    }
}

/// The line saying this run had no earlier record to judge a rewrite by,
/// when it merged or was up to date (D-02).
fn first_sync_line(report: &Report) -> Option<String> {
    if report.refuses() || report.previous_record.is_some() {
        return None;
    }
    Some(format!(
        "{PREFIX}no earlier sync of {} was recorded, so {} could not be checked for a rewrite \
         this time; recorded {} in {}",
        quoted(&report.workspace_branch),
        integration_name(report),
        report.integration.tip,
        quoted(&report.record_ref)
    ))
}

/// The message of `report`'s refusal as its JSON object writes it (the
/// refusal's lines joined with a newline, without the prefix); `None` when
/// sync did not refuse.
pub fn refusal_message(report: &Report) -> Option<String> {
    match &report.outcome {
        Outcome::Refused(refusal) => Some(refusal_lines(report, refusal).0.join("\n")),
        Outcome::Merged { .. } | Outcome::UpToDate => None,
    }
}

/// The human form of `report`.
pub fn human(report: &Report) -> Human {
    let mut diagnostics: Vec<String> = local_line(report).into_iter().collect();
    diagnostics.extend(first_sync_line(report));
    let workspace = quoted(&report.workspace_branch);
    let integration = integration_name(report);
    let verdict = match &report.outcome {
        Outcome::Merged { .. } => Some(format!(
            "{PREFIX}merged {integration} into {workspace} in {}",
            worktree_name(report)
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
    let paths: Vec<Value> = match refusal {
        Refusal::DirtyWorktree { paths }
        | Refusal::MergeConflict { paths, .. }
        | Refusal::UntrackedWouldBeOverwritten { paths, .. } => {
            paths.iter().map(|path| json::bytes(path)).collect()
        }
        Refusal::SyncInProgress { lock } => vec![json::bytes(lock.as_os_str().as_bytes())],
        _ => Vec::new(),
    };
    let aborted = match refusal {
        Refusal::MergeConflict { aborted, .. } | Refusal::MergeNotCommitted { aborted, .. } => {
            Value::Bool(*aborted)
        }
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::Integration;
    use crate::sync::record_ref;

    /// An id of 40 `digit`s.
    fn id(digit: char) -> ObjectId {
        ObjectId::for_test(&digit.to_string().repeat(40))
    }

    /// A run on `workspace/dev` in `/scratch/work` with `outcome`, after a
    /// fetch from `origin` and with a record of id `c`.
    fn report_of(outcome: Outcome) -> Report {
        Report {
            workspace_branch: b"workspace/dev".to_vec(),
            worktree: Some(PathBuf::from("/scratch/work")),
            base_remote: Some(b"origin".to_vec()),
            integration: Integration {
                branch: b"develop".to_vec(),
                full_ref: b"refs/remotes/origin/develop".to_vec(),
                tip: id('a'),
            },
            previous_tip: id('b'),
            record_ref: record_ref(b"workspace/dev"),
            previous_record: Some(id('c')),
            fetched: true,
            local: None,
            outcome,
        }
    }

    /// The refusal sync returns before any fetch: no worktree has the
    /// workspace branch checked out.
    fn not_checked_out() -> Report {
        Report {
            worktree: None,
            fetched: false,
            ..report_of(Outcome::Refused(Refusal::NotCheckedOut))
        }
    }

    /// Local `develop` fast-forwarded to the fetched tip.
    fn fast_forwarded() -> Option<Local> {
        Some(Local {
            branch: b"develop".to_vec(),
            status: LocalStatus::FastForwarded,
            tip: id('a'),
        })
    }

    /// Local `develop` left stale because it is checked out elsewhere.
    fn stale_local() -> Option<Local> {
        Some(Local {
            branch: b"develop".to_vec(),
            status: LocalStatus::StaleCheckedOut {
                worktree: PathBuf::from("/scratch/work/.worktrees/develop"),
            },
            tip: id('b'),
        })
    }

    /// The line naming `stale_local()`.
    const STALE_LINE: &str = "wsx sync: local develop is stale: it is checked out in \
                              /scratch/work/.worktrees/develop, so wsx did not fast-forward it \
                              to origin/develop";

    /// Local `develop` with commits the fetched tip does not have.
    fn diverged_local() -> Option<Local> {
        Some(Local {
            branch: b"develop".to_vec(),
            status: LocalStatus::Diverged,
            tip: id('b'),
        })
    }

    /// The line naming `diverged_local()`.
    const DIVERGED_LINE: &str = "wsx sync: local develop has commits origin/develop does not, \
                                 so wsx left it alone; wsx never force-moves a branch";

    /// The first diagnostic line of `report`.
    fn first_line(report: &Report) -> String {
        human(report)
            .diagnostics
            .first()
            .cloned()
            .expect("a refusal has a diagnostic")
    }

    /// The `refusal` member of `report`'s payload.
    fn refusal_member(report: &Report) -> Value {
        json(report)
            .into_iter()
            .find(|(key, _)| *key == "refusal")
            .map(|(_, value)| value)
            .expect("the payload has a refusal member")
    }

    /// The `fix` member of `report`'s refusal.
    fn fix_of(report: &Report) -> Value {
        let Value::Object(members) = refusal_member(report) else {
            panic!("the refusal member is an object");
        };
        members
            .into_iter()
            .find(|(key, _)| *key == "fix")
            .map(|(_, value)| value)
            .expect("the refusal has a fix member")
    }

    #[test]
    fn merged_verdict_names_the_worktree() {
        let human = human(&report_of(Outcome::Merged { commit: id('d') }));
        assert_eq!(
            human,
            Human {
                diagnostics: Vec::new(),
                verdict: Some(
                    "wsx sync: merged origin/develop into workspace/dev in /scratch/work"
                        .to_owned()
                ),
            }
        );
    }

    #[test]
    fn first_sync_says_no_record_existed() {
        let report = Report {
            previous_record: None,
            ..report_of(Outcome::Merged { commit: id('d') })
        };
        assert_eq!(
            human(&report).diagnostics,
            vec![format!(
                "wsx sync: no earlier sync of workspace/dev was recorded, so origin/develop could \
                 not be checked for a rewrite this time; recorded {} in \
                 refs/wsx/synced/workspace/dev",
                "a".repeat(40)
            )]
        );
    }

    #[test]
    fn a_recorded_sync_prints_no_first_sync_line() {
        let report = report_of(Outcome::Merged { commit: id('d') });
        assert_eq!(human(&report).diagnostics, Vec::<String>::new());
    }

    #[test]
    fn up_to_date_verdict_names_the_integration() {
        let human = human(&report_of(Outcome::UpToDate));
        assert_eq!(
            human,
            Human {
                diagnostics: Vec::new(),
                verdict: Some(
                    "wsx sync: workspace/dev is already up to date with origin/develop".to_owned()
                ),
            }
        );
    }

    #[test]
    fn not_checked_out_names_git_switch() {
        assert_eq!(
            human(&not_checked_out()),
            Human {
                diagnostics: vec![
                    "wsx sync: workspace/dev is not checked out in any worktree, so there is \
                     nowhere to merge origin/develop into; nothing was fetched or merged."
                        .to_owned(),
                    "Check it out in a worktree, then run wsx sync again:".to_owned(),
                    "\tgit switch workspace/dev".to_owned(),
                ],
                verdict: None,
            }
        );
    }

    #[test]
    fn not_checked_out_without_a_shell_word_prints_no_command() {
        let report = Report {
            workspace_branch: b"workspace/d\xc3\xa9v".to_vec(),
            ..not_checked_out()
        };
        let first = "\"workspace/d\\303\\251v\" is not checked out in any worktree, so there \
                     is nowhere to merge origin/develop into; nothing was fetched or merged.";
        assert_eq!(
            human(&report),
            Human {
                diagnostics: vec![
                    format!("wsx sync: {first}"),
                    "Check it out in a worktree, then run wsx sync again.".to_owned(),
                ],
                verdict: None,
            }
        );
        assert_eq!(
            refusal_member(&report),
            Value::Object(vec![
                ("kind", Value::Str("not_checked_out".to_owned())),
                (
                    "message",
                    Value::Str(format!(
                        "{first}\nCheck it out in a worktree, then run wsx sync again."
                    ))
                ),
                ("paths", Value::Array(Vec::new())),
                ("aborted", Value::Null),
                ("fix", Value::Null),
            ])
        );
    }

    #[test]
    fn fast_forward_is_reported() {
        let report = Report {
            local: fast_forwarded(),
            ..report_of(Outcome::Merged { commit: id('d') })
        };
        assert_eq!(
            human(&report).diagnostics,
            vec!["wsx sync: fast-forwarded develop to origin/develop".to_owned()]
        );
    }

    /// The refusal of `origin/develop` rewritten: tip `a`, record `c`.
    fn rewritten() -> Report {
        report_of(Outcome::Refused(Refusal::IntegrationRewritten {
            recorded: id('c'),
            tip: id('a'),
        }))
    }

    #[test]
    fn rewrite_refusal_names_both_commits_and_the_override() {
        let (tip, recorded) = ("a".repeat(40), "c".repeat(40));
        let report = rewritten();
        assert_eq!(
            human(&report),
            Human {
                diagnostics: vec![
                    format!(
                        "wsx sync: origin/develop was rewritten: its tip {tip} does not descend \
                         from {recorded}, the integration commit wsx sync last merged into \
                         workspace/dev."
                    ),
                    "Merging it would bring a second lineage into workspace/dev, which later PR \
                     cuts would replay, so nothing was merged."
                        .to_owned(),
                    "If workspace/dev should take the new history anyway, record the new tip, \
                     then run wsx sync again:"
                        .to_owned(),
                    format!("\tgit update-ref refs/wsx/synced/workspace/dev {tip}"),
                ],
                verdict: None,
            }
        );
        assert_eq!(
            fix_of(&report),
            Value::Str(format!(
                "git update-ref refs/wsx/synced/workspace/dev {tip}"
            ))
        );
    }

    #[test]
    fn rewrite_refusal_with_the_record_at_the_tip_appends_a_reflog_entry() {
        let tip = "a".repeat(40);
        let report = Report {
            previous_record: Some(id('a')),
            ..rewritten()
        };
        let command =
            format!("git reflog write refs/wsx/synced/workspace/dev {tip} {tip} wsx-sync-override");
        let lines = human(&report).diagnostics;
        assert_eq!(
            lines[2..],
            [
                "If workspace/dev should take the new history anyway, add a reflog entry of \
                 your own to the record, then run wsx sync again:"
                    .to_owned(),
                format!("\t{command}"),
            ]
        );
        assert_eq!(fix_of(&report), Value::Str(command));
    }

    #[test]
    fn rewrite_refusal_without_a_shell_word_prints_no_command() {
        let (tip, recorded) = ("a".repeat(40), "c".repeat(40));
        let report = Report {
            workspace_branch: b"workspace/d\xc3\xa9v".to_vec(),
            record_ref: record_ref(b"workspace/d\xc3\xa9v"),
            ..rewritten()
        };
        let workspace = "\"workspace/d\\303\\251v\"";
        assert_eq!(
            human(&report),
            Human {
                diagnostics: vec![
                    format!(
                        "wsx sync: origin/develop was rewritten: its tip {tip} does not descend \
                         from {recorded}, the integration commit wsx sync last merged into \
                         {workspace}."
                    ),
                    format!(
                        "Merging it would bring a second lineage into {workspace}, which later \
                         PR cuts would replay, so nothing was merged."
                    ),
                    format!(
                        "If {workspace} should take the new history anyway, record the new tip \
                         by hand, then run wsx sync again."
                    ),
                ],
                verdict: None,
            }
        );
        assert_eq!(fix_of(&report), Value::Null);
    }

    #[test]
    fn json_of_a_refusal_has_kind_message_and_fix() {
        let message = "workspace/dev is not checked out in any worktree, so there is nowhere \
                       to merge origin/develop into; nothing was fetched or merged.\n\
                       Check it out in a worktree, then run wsx sync again:\n\
                       \tgit switch workspace/dev";
        assert_eq!(
            Value::Object(json(&not_checked_out())),
            Value::Object(vec![
                ("outcome", Value::Str("refused".to_owned())),
                ("workspace_branch", Value::Str("workspace/dev".to_owned())),
                ("worktree", Value::Null),
                ("base_remote", Value::Str("origin".to_owned())),
                (
                    "integration",
                    Value::Object(vec![
                        ("branch", Value::Str("develop".to_owned())),
                        (
                            "full_ref",
                            Value::Str("refs/remotes/origin/develop".to_owned())
                        ),
                        ("tip", Value::Str("a".repeat(40))),
                    ])
                ),
                ("previous_tip", Value::Str("b".repeat(40))),
                ("merge_commit", Value::Null),
                (
                    "record_ref",
                    Value::Str("refs/wsx/synced/workspace/dev".to_owned())
                ),
                ("previous_record", Value::Str("c".repeat(40))),
                ("local_integration", Value::Array(Vec::new())),
                (
                    "refusal",
                    Value::Object(vec![
                        ("kind", Value::Str("not_checked_out".to_owned())),
                        ("message", Value::Str(message.to_owned())),
                        ("paths", Value::Array(Vec::new())),
                        ("aborted", Value::Null),
                        ("fix", Value::Str("git switch workspace/dev".to_owned())),
                    ])
                ),
            ])
        );
    }

    #[test]
    fn refusal_after_the_fetch_says_what_was_fetched() {
        let report = Report {
            fetched: true,
            ..not_checked_out()
        };
        let first = first_line(&report);
        assert!(
            first.ends_with("; origin/develop was fetched, but nothing was merged."),
            "{first}"
        );
    }

    #[test]
    fn refusal_after_a_fast_forward_names_it() {
        let report = Report {
            fetched: true,
            local: fast_forwarded(),
            ..not_checked_out()
        };
        let first = first_line(&report);
        assert!(
            first.ends_with(
                "; origin/develop was fetched and develop fast-forwarded to it, but nothing \
                 was merged."
            ),
            "{first}"
        );
    }

    /// A refusal after the fetch that left local `develop` as `local`.
    fn refusal_with_local(local: Option<Local>) -> Report {
        Report {
            fetched: true,
            local,
            ..not_checked_out()
        }
    }

    #[test]
    fn refusal_keeps_a_stale_local_line() {
        let diagnostics = human(&refusal_with_local(stale_local())).diagnostics;
        assert!(
            diagnostics.iter().any(|line| line == STALE_LINE),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn refusal_keeps_a_diverged_local_line() {
        let diagnostics = human(&refusal_with_local(diverged_local())).diagnostics;
        assert!(
            diagnostics.iter().any(|line| line == DIVERGED_LINE),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn refusal_prints_no_separate_fast_forward_line() {
        let diagnostics = human(&refusal_with_local(fast_forwarded())).diagnostics;
        assert!(
            !diagnostics
                .iter()
                .any(|line| line.starts_with(&format!("{PREFIX}fast-forwarded"))),
            "{diagnostics:?}"
        );
        assert!(
            diagnostics
                .iter()
                .any(|line| line.contains("develop fast-forwarded to it")),
            "{diagnostics:?}"
        );
    }

    /// The refusal of a dirty workspace worktree before any fetch, listing
    /// `paths`.
    fn dirty(paths: &[&[u8]]) -> Report {
        Report {
            fetched: false,
            ..report_of(Outcome::Refused(Refusal::DirtyWorktree {
                paths: paths.iter().map(|path| path.to_vec()).collect(),
            }))
        }
    }

    /// The `paths` member of `report`'s refusal.
    fn paths_of(report: &Report) -> Value {
        let Value::Object(members) = refusal_member(report) else {
            panic!("the refusal member is an object");
        };
        members
            .into_iter()
            .find(|(key, _)| *key == "paths")
            .map(|(_, value)| value)
            .expect("the refusal has a paths member")
    }

    #[test]
    fn dirty_refusal_lists_the_paths() {
        let report = dirty(&[b"src/a.txt", b"odd\tname"]);
        assert_eq!(
            human(&report),
            Human {
                diagnostics: vec![
                    "wsx sync: workspace/dev has uncommitted changes in /scratch/work:".to_owned(),
                    "  src/a.txt".to_owned(),
                    "  \"odd\\tname\"".to_owned(),
                    "Commit or stash them there, then run wsx sync again; nothing was fetched or \
                     merged."
                        .to_owned(),
                ],
                verdict: None,
            }
        );
        assert_eq!(
            paths_of(&report),
            Value::Array(vec![
                Value::Str("src/a.txt".to_owned()),
                Value::Str("odd\tname".to_owned()),
            ])
        );
        assert_eq!(fix_of(&report), Value::Null);
    }

    /// The refusal of a workspace worktree in the middle of `operation`,
    /// before any fetch.
    fn in_progress(operation: PendingOperation) -> Report {
        Report {
            fetched: false,
            ..report_of(Outcome::Refused(Refusal::OperationInProgress { operation }))
        }
    }

    #[test]
    fn in_progress_refusal_names_continue_and_abort() {
        assert_eq!(
            human(&in_progress(PendingOperation::Rebase)).diagnostics,
            vec![
                "wsx sync: /scratch/work is in the middle of a rebase; finish it with git rebase \
                 --continue or undo it with git rebase --abort, then run wsx sync again; nothing \
                 was fetched or merged."
                    .to_owned()
            ]
        );
        let sequencer = in_progress(PendingOperation::Sequencer);
        assert_eq!(
            human(&sequencer).diagnostics,
            vec![
                "wsx sync: /scratch/work is in the middle of a cherry-pick or revert; finish it \
                 with git cherry-pick --continue or git revert --continue, or undo it with \
                 --abort, then run wsx sync again; nothing was fetched or merged."
                    .to_owned()
            ]
        );
        assert_eq!(paths_of(&sequencer), Value::Array(Vec::new()));
        assert_eq!(fix_of(&sequencer), Value::Null);
    }

    #[test]
    fn am_in_progress_names_git_am() {
        let diagnostics = human(&in_progress(PendingOperation::Am)).diagnostics;
        assert!(
            diagnostics.iter().any(|line| line.contains(
                "is in the middle of git am; finish it with git am --continue, or undo it with \
                 git am --abort, then run wsx sync again"
            )),
            "{diagnostics:?}"
        );
        assert!(
            !diagnostics.iter().any(|line| line.contains("rebase")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn dirty_refusal_after_the_fetch_says_what_was_fetched() {
        let report = Report {
            fetched: true,
            ..dirty(&[b"src/a.txt"])
        };
        let last = human(&report)
            .diagnostics
            .pop()
            .expect("a refusal has lines");
        assert_eq!(
            last,
            "Commit or stash them there, then run wsx sync again; origin/develop was fetched, \
             but nothing was merged."
        );
    }

    /// A conflict on `src/a.txt` and `odd\nname` found merging after the fetch
    /// and develop's fast-forward, in `worktree`, `aborted` or not.
    fn conflict(worktree: &str, aborted: bool) -> Report {
        Report {
            worktree: Some(PathBuf::from(worktree)),
            local: fast_forwarded(),
            ..report_of(Outcome::Refused(Refusal::MergeConflict {
                paths: vec![b"src/a.txt".to_vec(), b"odd\nname".to_vec()],
                aborted,
            }))
        }
    }

    /// The `aborted` member of `report`'s refusal.
    fn aborted_of(report: &Report) -> Value {
        let Value::Object(members) = refusal_member(report) else {
            panic!("the refusal member is an object");
        };
        members
            .into_iter()
            .find(|(key, _)| *key == "aborted")
            .map(|(_, value)| value)
            .expect("the refusal has an aborted member")
    }

    #[test]
    fn conflict_aborted_names_the_files_and_the_command() {
        let report = conflict("/scratch/My work", true);
        assert_eq!(
            human(&report),
            Human {
                diagnostics: vec![
                    "wsx sync: fast-forwarded develop to origin/develop".to_owned(),
                    "wsx sync: merging origin/develop into workspace/dev in /scratch/My work \
                     conflicts in:"
                        .to_owned(),
                    "  src/a.txt".to_owned(),
                    "  \"odd\\nname\"".to_owned(),
                    "wsx aborted the merge there, so no checkout is left mid-merge; nothing was \
                     merged. To resolve the conflicts, run the sync in that worktree:"
                        .to_owned(),
                    "\tcd '/scratch/My work' && wsx sync".to_owned(),
                ],
                verdict: None,
            }
        );
        assert_eq!(
            fix_of(&report),
            Value::Str("cd '/scratch/My work' && wsx sync".to_owned())
        );
        assert_eq!(aborted_of(&report), Value::Bool(true));
        assert_eq!(
            paths_of(&report),
            Value::Array(vec![
                Value::Str("src/a.txt".to_owned()),
                Value::Str("odd\nname".to_owned()),
            ])
        );
    }

    #[test]
    fn conflict_aborted_without_a_shell_word_prints_no_command() {
        let report = conflict("/scratch/w\u{e9}rk", true);
        assert_eq!(
            human(&report).diagnostics,
            vec![
                "wsx sync: fast-forwarded develop to origin/develop".to_owned(),
                "wsx sync: merging origin/develop into workspace/dev in \"/scratch/w\\303\\251rk\" \
                 conflicts in:"
                    .to_owned(),
                "  src/a.txt".to_owned(),
                "  \"odd\\nname\"".to_owned(),
                "wsx aborted the merge there, so no checkout is left mid-merge; nothing was \
                 merged. To resolve the conflicts, run wsx sync in that worktree."
                    .to_owned(),
            ]
        );
        assert_eq!(fix_of(&report), Value::Null);
    }

    #[test]
    fn conflict_left_names_continue_and_abort() {
        let report = conflict("/scratch/work", false);
        assert_eq!(
            human(&report).diagnostics,
            vec![
                "wsx sync: fast-forwarded develop to origin/develop".to_owned(),
                "wsx sync: merging origin/develop into workspace/dev conflicts in:".to_owned(),
                "  src/a.txt".to_owned(),
                "  \"odd\\nname\"".to_owned(),
                "The merge is left in progress in this worktree, and wsx resolves nothing: \
                 resolve the files, then run git merge --continue, or undo the merge with git \
                 merge --abort."
                    .to_owned(),
            ]
        );
        assert_eq!(
            fix_of(&report),
            Value::Str("git merge --continue".to_owned())
        );
        assert_eq!(aborted_of(&report), Value::Bool(false));
    }

    /// An untracked-overwrite refusal of `paths` with git's `stderr`, after
    /// the fetch and develop's fast-forward.
    fn untracked(paths: &[&[u8]], stderr: &[u8]) -> Report {
        Report {
            local: fast_forwarded(),
            ..report_of(Outcome::Refused(Refusal::UntrackedWouldBeOverwritten {
                paths: paths.iter().map(|path| path.to_vec()).collect(),
                stderr: stderr.to_vec(),
            }))
        }
    }

    /// #143: git's tabs and other controls are printed escaped.
    #[test]
    fn git_said_escapes_controls() {
        let said = git_said(b"error: a\tb\n\ttouch x\x1b\n");
        assert_eq!(said, ["git said:", "  error: a\\tb", "  \\ttouch x\\u{1b}"]);
    }

    #[test]
    fn untracked_refusal_lists_the_paths_and_git_said() {
        let report = untracked(
            &[b"src/b.txt", b"odd\nname"],
            b"error: untracked files in the way\nAborting\n",
        );
        assert_eq!(
            human(&report),
            Human {
                diagnostics: vec![
                    "wsx sync: fast-forwarded develop to origin/develop".to_owned(),
                    "wsx sync: merging origin/develop into workspace/dev in /scratch/work would \
                     overwrite untracked files:"
                        .to_owned(),
                    "  src/b.txt".to_owned(),
                    "  \"odd\\nname\"".to_owned(),
                    "Move or remove them, then run wsx sync again; git left them as they were \
                     and did not move workspace/dev, so nothing was merged."
                        .to_owned(),
                    "git said:".to_owned(),
                    "  error: untracked files in the way".to_owned(),
                    "  Aborting".to_owned(),
                ],
                verdict: None,
            }
        );
        assert_eq!(fix_of(&report), Value::Null);
        assert_eq!(aborted_of(&report), Value::Null);
        assert_eq!(
            paths_of(&report),
            Value::Array(vec![
                Value::Str("src/b.txt".to_owned()),
                Value::Str("odd\nname".to_owned()),
            ])
        );
    }

    #[test]
    fn untracked_refusal_without_git_output_has_no_git_said() {
        let report = untracked(&[b"src/b.txt"], b"");
        assert_eq!(
            human(&report).diagnostics,
            vec![
                "wsx sync: fast-forwarded develop to origin/develop".to_owned(),
                "wsx sync: merging origin/develop into workspace/dev in /scratch/work would \
                 overwrite untracked files:"
                    .to_owned(),
                "  src/b.txt".to_owned(),
                "Move or remove them, then run wsx sync again; git left them as they were and \
                 did not move workspace/dev, so nothing was merged."
                    .to_owned(),
            ]
        );
    }

    /// A merge a hook stopped before its commit, after the fetch and
    /// develop's fast-forward, in `worktree`, `aborted` or not.
    fn not_committed(worktree: &str, aborted: bool) -> Report {
        Report {
            worktree: Some(PathBuf::from(worktree)),
            local: fast_forwarded(),
            ..report_of(Outcome::Refused(Refusal::MergeNotCommitted {
                aborted,
                stderr: b"refused by hook\n".to_vec(),
            }))
        }
    }

    #[test]
    fn not_committed_aborted_names_the_command() {
        let report = not_committed("/scratch/My work", true);
        assert_eq!(
            human(&report).diagnostics,
            vec![
                "wsx sync: fast-forwarded develop to origin/develop".to_owned(),
                "wsx sync: git did not commit the merge of origin/develop into workspace/dev in \
                 /scratch/My work."
                    .to_owned(),
                "git said:".to_owned(),
                "  refused by hook".to_owned(),
                "wsx aborted the merge there, so no checkout is left mid-merge; nothing was \
                 merged. Fix what stopped the commit, then run the sync in that worktree:"
                    .to_owned(),
                "\tcd '/scratch/My work' && wsx sync".to_owned(),
            ]
        );
        assert_eq!(
            fix_of(&report),
            Value::Str("cd '/scratch/My work' && wsx sync".to_owned())
        );
        assert_eq!(aborted_of(&report), Value::Bool(true));
        assert_eq!(paths_of(&report), Value::Array(Vec::new()));
    }

    #[test]
    fn not_committed_left_names_continue() {
        let report = not_committed("/scratch/work", false);
        assert_eq!(
            human(&report).diagnostics,
            vec![
                "wsx sync: fast-forwarded develop to origin/develop".to_owned(),
                "wsx sync: git did not commit the merge of origin/develop into workspace/dev."
                    .to_owned(),
                "git said:".to_owned(),
                "  refused by hook".to_owned(),
                "The merge is left in progress in this worktree: fix what stopped the commit, \
                 then run git merge --continue, or undo the merge with git merge --abort."
                    .to_owned(),
            ]
        );
        assert_eq!(
            fix_of(&report),
            Value::Str("git merge --continue".to_owned())
        );
        assert_eq!(aborted_of(&report), Value::Bool(false));
        assert_eq!(paths_of(&report), Value::Array(Vec::new()));
    }

    #[test]
    fn stale_local_names_its_worktree() {
        let report = Report {
            local: stale_local(),
            ..report_of(Outcome::Merged { commit: id('d') })
        };
        assert_eq!(human(&report).diagnostics, vec![STALE_LINE.to_owned()]);
    }

    #[test]
    fn diverged_local_is_warned() {
        let report = Report {
            local: diverged_local(),
            ..report_of(Outcome::Merged { commit: id('d') })
        };
        assert_eq!(human(&report).diagnostics, vec![DIVERGED_LINE.to_owned()]);
    }

    #[test]
    fn sync_in_progress_names_the_lock() {
        let lock = "/scratch/work/.git/wsx/sync.lock";
        let report = Report {
            worktree: None,
            fetched: false,
            ..report_of(Outcome::Refused(Refusal::SyncInProgress {
                lock: PathBuf::from(lock),
            }))
        };
        let message = format!(
            "another wsx sync is running in this repository and holds the lock on {lock}; run \
             wsx sync again once it has finished"
        );
        assert_eq!(
            human(&report),
            Human {
                diagnostics: vec![format!("wsx sync: {message}")],
                verdict: None,
            }
        );
        assert_eq!(
            refusal_member(&report),
            Value::Object(vec![
                ("kind", Value::Str("sync_in_progress".to_owned())),
                ("message", Value::Str(message)),
                ("paths", Value::Array(vec![Value::Str(lock.to_owned())])),
                ("aborted", Value::Null),
                ("fix", Value::Null),
            ])
        );
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 1024,
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        /// #140, at the level of what is printed: whatever the workspace
        /// branch is named, no command in sync's refusals holds the name
        /// unless it is single-quoted where it needs to be and its word does
        /// not start with `-`. Control: a name `shell_word` carries is in
        /// the `git switch` line, and one it does not carry gets no such line.
        #[test]
        fn no_printed_command_holds_an_unsafe_name(name in crate::git::MARKED_NAME) {
            let raw = name.as_bytes();
            let absent = Report {
                workspace_branch: raw.to_vec(),
                ..not_checked_out()
            };
            let rewritten = Report {
                workspace_branch: raw.to_vec(),
                record_ref: record_ref(raw),
                ..rewritten()
            };
            for report in [&absent, &rewritten] {
                let text = human(report).diagnostics.join("\n");
                proptest::prop_assert_eq!(
                    crate::git::unsafe_command_word(&text, raw), None, "{}", text
                );
            }
            let text = human(&absent).diagnostics.join("\n");
            match shell_word(raw) {
                Some(word) => proptest::prop_assert!(
                    text.contains(&format!("\tgit switch {word}")), "{}", text
                ),
                None => proptest::prop_assert!(!text.contains("git switch"), "{}", text),
            }
        }
    }
}
