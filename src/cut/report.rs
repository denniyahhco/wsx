//! Human and machine-readable cut output.

use std::fmt::Write;
use std::io::Write as _;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use crate::git::{Error, Git, ObjectId, PendingOperation, Repo, c_quote, prose_path};
use crate::json::{Value, bytes};

use super::{Existing, Outcome, Refusal, Report, record};

const PREFIX: &str = "wsx cut: ";

/// The end of each refusal `--force` overrides (D-02, D-03).
const FORCE_HINT: &str = "; use --force to replace it, keeping its commits under refs/wsx/backup/";

pub(super) fn quoted(raw: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(raw)).into_owned()
}

/// Preserve line breaks and readable text while escaping terminal controls.
pub(crate) fn safe_diagnostic(text: &str) -> String {
    escaped(text, false)
}

/// `safe_diagnostic` for a message of wsx's own, which keeps a tab that
/// starts a line: it is the indent of a command to paste, and an escaped
/// `\t` in front would break the command (issue #142).
pub(crate) fn safe_message(text: &str) -> String {
    escaped(text, true)
}

/// `text` with its controls escaped but the line breaks, and with `indent`
/// a tab at the start of a line.
fn escaped(text: &str, indent: bool) -> String {
    let mut safe = String::new();
    let mut line_start = true;
    for ch in text.chars() {
        let kept = ch == '\n' || (indent && line_start && ch == '\t');
        if !kept && ch.is_control() {
            safe.extend(ch.escape_default());
        } else {
            safe.push(ch);
        }
        line_start = ch == '\n';
    }
    safe
}

pub(super) fn warn_worktree(action: &str, path: &Path, error: &dyn std::fmt::Display) {
    let path = quoted(path.as_os_str().as_bytes());
    let error = safe_diagnostic(&error.to_string());
    let _ = writeln!(
        std::io::stderr().lock(),
        "{PREFIX}warning: could not {action} {path}: {error}"
    );
}

fn quoted_pr_branch(report: &Report) -> String {
    quoted(
        report
            .pr_branch
            .as_deref()
            .expect("this verdict names a PR branch"),
    )
}

/// The lines for the cut command's output sinks.
pub(crate) struct Human {
    pub(crate) verdict: Option<String>,
    pub(crate) diagnostics: Vec<String>,
}

/// Read subjects for the skipped source commits before publishing a cut.
pub(super) fn skipped_commits(
    repo: &Repo,
    git: &Git,
    entries: &[record::Entry],
) -> Result<Vec<String>, Error> {
    let skipped: Vec<_> = entries.iter().filter_map(record::Entry::skipped).collect();
    let ids: Vec<_> = skipped.iter().map(|(id, _)| (*id).clone()).collect();
    let lines = repo.commit_lines(git, &ids)?;
    Ok(skipped
        .into_iter()
        .zip(lines)
        .map(|((id, kind), line)| {
            let subject = line
                .splitn(2, |byte| *byte == b' ')
                .nth(1)
                .unwrap_or_default();
            format!("{PREFIX}{kind} {id} {}", quoted(subject))
        })
        .collect())
}

/// One line per commit a scoped cut leaves out under `--allow-incomplete`
/// (D-06), in check-1 order: the commit, its subject C-quoted and the
/// reason with terminal controls and line breaks escaped, never raw.
pub(super) fn left_out_commits(gaps: &[(ObjectId, Vec<u8>)], reason: &[u8]) -> Vec<String> {
    let reason = safe_diagnostic(&String::from_utf8_lossy(reason)).replace('\n', "\\n");
    gaps.iter()
        .map(|(id, subject)| format!("{PREFIX}left out {id} {}: {reason}", quoted(subject)))
        .collect()
}

/// The block a forced cut prints before its publish transaction (D-03):
/// a header naming how many commits it discards from the PR branch, then
/// each one, in `discarded`'s order, with its subject. Empty when nothing
/// is discarded.
pub(super) fn discard_block(
    repo: &Repo,
    git: &Git,
    pr_branch: &[u8],
    discarded: &[ObjectId],
) -> Result<Vec<String>, Error> {
    if discarded.is_empty() {
        return Ok(Vec::new());
    }
    let count = discarded.len();
    let noun = if count == 1 { "commit" } else { "commits" };
    let mut block = vec![format!(
        "{PREFIX}--force discards {count} {noun} from {}:",
        quoted(pr_branch)
    )];
    for (id, line) in discarded.iter().zip(repo.commit_lines(git, discarded)?) {
        let subject = line
            .splitn(2, |byte| *byte == b' ')
            .nth(1)
            .unwrap_or_default();
        block.push(format!("{PREFIX}  {id} {}", quoted(subject)));
    }
    Ok(block)
}

/// Writes `lines` to stderr, each LF-terminated, in one write.
pub(super) fn print_diagnostics(lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    let _ = std::io::stderr().lock().write_all(text.as_bytes());
}

/// Format a verdict for success or diagnostics for a refusal.
pub(crate) fn human(report: &Report) -> Human {
    let mut human = match &report.outcome {
        Outcome::Cut => Human {
            verdict: Some(cut_verdict(report)),
            diagnostics: {
                let mut diagnostics = Vec::new();
                if report.source_is_dirty() {
                    diagnostics.push(format!(
                        "{PREFIX}proceeding with --allow-dirty: {}",
                        dirty_source(report)
                    ));
                }
                diagnostics.extend(report.skipped_diagnostics.iter().cloned());
                diagnostics
            },
        },
        Outcome::Refused(refusal) => {
            let mut diagnostics = vec![format!("{PREFIX}{}", message(report, refusal))];
            if let Refusal::UnresolvedConflict { stderr, .. } = refusal {
                let text = safe_diagnostic(&String::from_utf8_lossy(stderr));
                let text = text.strip_suffix('\n').unwrap_or(&text);
                if !text.is_empty() {
                    diagnostics.push("git said:".to_owned());
                    diagnostics.extend(text.split('\n').map(|line| format!("  {line}")));
                }
            }
            Human {
                verdict: None,
                diagnostics,
            }
        }
    };
    if report.leftovers_removed > 0 {
        let count = report.leftovers_removed;
        let plural = if count == 1 { "" } else { "s" };
        let line = format!("{PREFIX}removed {count} leftover worktree{plural}");
        if let Some(verdict) = &mut human.verdict {
            verdict.push('\n');
            verdict.push_str(&line);
        } else {
            human.verdict = Some(line);
        }
    }
    human
}

fn cut_verdict(report: &Report) -> String {
    let mut verdict = format!(
        "{PREFIX}{} {} from {}: {} replayed, {} dropped, {} already applied{}",
        if report.replaced_tip.is_some() {
            "replaced"
        } else {
            "created"
        },
        quoted_pr_branch(report),
        report
            .source_branch
            .as_deref()
            .map_or_else(String::new, quoted),
        report.replayed.len(),
        report.dropped.len(),
        report.already_applied.len(),
        match report.skipped_merges.len() {
            0 => String::new(),
            count => format!(
                ", skipped {count} merge{}",
                if count == 1 { "" } else { "s" }
            ),
        },
    );
    if let (Some(old), Some(new)) = (&report.replaced_tip, &report.pr_tip) {
        write!(
            verdict,
            "\n{PREFIX}{} moved from {old} to {new}",
            quoted_pr_branch(report)
        )
        .expect("writing to a String");
    }
    if let (Some(backup), Some(old)) = (&report.backup_ref, &report.replaced_tip) {
        write!(
            verdict,
            "\n{PREFIX}backup {} holds the old tip {old}",
            quoted(backup)
        )
        .expect("writing to a String");
    }
    for (commit, path) in &report.modified_changes {
        write!(verdict, "\n{PREFIX}modified {commit} {}", quoted(path))
            .expect("writing to a String");
    }
    for reference in &report.stale_records_removed {
        write!(
            verdict,
            "\n{PREFIX}removed stale cut record {}",
            quoted(reference)
        )
        .expect("writing to a String");
    }
    verdict
}

fn message(report: &Report, refusal: &Refusal) -> String {
    match refusal {
        Refusal::DetachedSource => "source is not a checked-out branch".to_owned(),
        Refusal::DirtySource => format!(
            "{}. Use --allow-dirty to cut the committed state.",
            dirty_source(report)
        ),
        Refusal::NothingToReplay {
            dropped: 0,
            applied: 0,
        } => "nothing to replay".to_owned(),
        Refusal::NothingToReplay { dropped, applied } => {
            format!("nothing to replay ({dropped} dropped, {applied} already applied)")
        }
        Refusal::AlreadyInWorkspace => {
            "nothing to replay: the branch's commits are already in the workspace branch. \
             Use --scope SCOPE to cut them by scope."
                .to_owned()
        }
        Refusal::PrBranchExists { existing, .. } => existing_message(report, existing),
        Refusal::UnknownRecordVersion { version } => format!(
            "the cut record of {} has version {}, which this wsx does not read",
            quoted_pr_branch(report),
            quoted(version),
        ),
        Refusal::PrBranchBlocked { blocker } => format!(
            "PR branch {} is blocked by branch {}",
            quoted_pr_branch(report),
            quoted(blocker),
        ),
        Refusal::PrBranchCheckedOut { worktree } => format!(
            "PR branch {} is checked out in {}",
            quoted_pr_branch(report),
            quoted(worktree.as_os_str().as_bytes()),
        ),
        Refusal::PrBranchHasUpstreamConfig => format!(
            "PR branch {} has upstream configuration. Choose a different PR branch name.",
            quoted_pr_branch(report),
        ),
        Refusal::UnsupportedMerge {
            in_workspace_history,
            commit,
            subject,
            parents,
        } => {
            let rule = if *parents > 2 {
                "merges with more than two parents are not supported"
            } else {
                "the second parent is outside the integration and workspace histories"
            };
            format!(
                "cannot replay merge {commit} {}{}: {rule}",
                quoted(subject),
                workspace_history_note(*in_workspace_history),
            )
        }
        Refusal::MergeResolutionChanges {
            in_workspace_history,
            commit,
            subject,
            paths,
        } => format!(
            "cannot replay merge {commit} {}{}: its resolution changes {}",
            quoted(subject),
            workspace_history_note(*in_workspace_history),
            paths
                .iter()
                .map(|path| quoted(path))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Refusal::PersonalRename { commit, renames } => format!(
            "cannot replay {commit}: {}",
            renames
                .iter()
                .map(|entry| format!(
                    "{} from personal path {} to shared path {}",
                    entry.action,
                    quoted(&entry.from),
                    quoted(&entry.to),
                ))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Refusal::UnresolvedConflict {
            commit,
            subject,
            paths,
            ..
        } => format!(
            "cannot replay {commit} {}: unresolved conflict in {}",
            quoted(subject),
            paths
                .iter()
                .map(|path| quoted(path))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Refusal::PersonalPathLeak { leaks } => personal_path_leak(leaks),
        Refusal::UnclassifiedPath { paths, behind } => {
            let mut message = format!(
                "the workspace branch adds paths no .wsx.conf entry classifies: {}; declare \
                 each as only <path> to keep it personal or shared <path> to publish it",
                paths
                    .iter()
                    .map(|path| quoted(path))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            if *behind {
                write!(
                    message,
                    "; the workspace branch is behind {}: run wsx sync first",
                    quoted(&report.base_ref)
                )
                .expect("writing to a String");
            }
            message
        }
        Refusal::UnauthorizedPath { paths } => format!(
            "the PR adds paths no trusted shared entry authorizes: {}; declare each root as \
             shared <path> in a commit made directly on {} before the work that adds it",
            paths
                .iter()
                .map(|path| quoted(path))
                .collect::<Vec<_>>()
                .join(", "),
            quoted(&report.workspace_branch),
        ),
        Refusal::UnexplainedPath { paths } => format!(
            "the PR changes paths no replayed commit explains: {}; nothing was published",
            paths
                .iter()
                .map(|path| quoted(path))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Refusal::IncompleteCut { commits } => format!(
            "the scoped cut leaves out commits whose change is not on {}: {}; pass \
             --allow-incomplete <reason> to cut without them",
            quoted(&report.base_ref),
            commits
                .iter()
                .map(|(commit, subject)| format!("{commit} {}", quoted(subject)))
                .collect::<Vec<_>>()
                .join(", "),
        ),
    }
}

/// Why an existing PR branch name refuses, naming the branch; a refusal
/// `--force` overrides ends with the hint that says so.
fn existing_message(report: &Report, existing: &Existing) -> String {
    let pr = quoted_pr_branch(report);
    let mut message = match existing {
        Existing::NoRecord => format!("PR branch {pr} already exists and has no cut record"),
        Existing::CommitsOnTop { recorded } => {
            format!("PR branch {pr} has commits on top of the recorded cut {recorded}")
        }
        Existing::Rewritten { recorded } => {
            format!("PR branch {pr} was rewritten since the recorded cut {recorded}")
        }
        Existing::OtherSource { source } => format!(
            "PR branch {pr} was cut from {}, not from {}",
            quoted(source),
            report
                .source_branch
                .as_deref()
                .map_or_else(String::new, quoted),
        ),
        Existing::MalformedRecord { line: Some(line) } => {
            format!("the cut record of {pr} is malformed at line {line}")
        }
        Existing::MalformedRecord { line: None } => {
            format!("the cut record of {pr} is not a cut record")
        }
        Existing::AppearedDuringCut => format!("PR branch {pr} appeared while the cut ran"),
        Existing::ChangedDuringCut => format!("PR branch {pr} changed while the cut ran"),
    };
    if existing.forcible() {
        message.push_str(FORCE_HINT);
    }
    message
}

/// Each leaked commit and path in input order, the path as a shell word when
/// `shell_path` accepts it and C-quoted otherwise, never raw.
fn personal_path_leak(leaks: &[(ObjectId, Vec<u8>)]) -> String {
    format!(
        "the replayed commits carry personal paths: {}; nothing was published",
        leaks
            .iter()
            .map(|(commit, path)| {
                let path = prose_path(path);
                format!("{commit} {path}")
            })
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn workspace_history_note(in_workspace_history: bool) -> &'static str {
    if in_workspace_history {
        " in the workspace history"
    } else {
        ""
    }
}

fn dirty_source(report: &Report) -> String {
    let paths = || {
        report
            .dirty_paths
            .iter()
            .map(|path| quoted(path))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match report.dirty_operation {
        Some(operation) if report.dirty_paths.is_empty() => {
            format!("{} in progress in the source", operation.word())
        }
        Some(operation) => format!(
            "{} in progress in the source with tracked changes: {}",
            operation.word(),
            paths()
        ),
        None => format!("source has tracked changes: {}", paths()),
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
            let (commit, paths) = match refusal {
                Refusal::DirtySource => (Value::Null, report.dirty_paths.as_slice()),
                Refusal::UnresolvedConflict { commit, paths, .. }
                | Refusal::MergeResolutionChanges { commit, paths, .. } => {
                    (id(commit), paths.as_slice())
                }
                Refusal::UnsupportedMerge { commit, .. }
                | Refusal::PersonalRename { commit, .. } => (id(commit), [].as_slice()),
                Refusal::PrBranchExists { tip, .. } => {
                    (tip.as_ref().map_or(Value::Null, id), [].as_slice())
                }
                Refusal::UnclassifiedPath { paths, .. }
                | Refusal::UnauthorizedPath { paths }
                | Refusal::UnexplainedPath { paths } => (Value::Null, paths.as_slice()),
                _ => (Value::Null, [].as_slice()),
            };
            let paths = match refusal {
                Refusal::PersonalPathLeak { leaks } => {
                    let mut distinct: Vec<Vec<u8>> = Vec::new();
                    for (_, path) in leaks {
                        if !distinct.contains(path) {
                            distinct.push(path.clone());
                        }
                    }
                    distinct
                }
                _ => paths.to_vec(),
            };
            let leaks = match refusal {
                Refusal::PersonalPathLeak { leaks } => leaks
                    .iter()
                    .map(|(commit, path)| {
                        Value::Object(vec![("commit", id(commit)), ("path", bytes(path))])
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let (existing, recorded_source, record_line) = match refusal {
                Refusal::PrBranchExists { existing, .. } => (
                    Value::Str(existing.word().to_owned()),
                    match existing {
                        Existing::OtherSource { source } => bytes(source),
                        _ => Value::Null,
                    },
                    match existing {
                        Existing::MalformedRecord { line: Some(line) } => {
                            Value::Int(i64::try_from(*line).unwrap_or(i64::MAX))
                        }
                        _ => Value::Null,
                    },
                ),
                _ => (Value::Null, Value::Null, Value::Null),
            };
            let renames = match refusal {
                Refusal::PersonalRename { renames, .. } => renames
                    .iter()
                    .map(|entry| {
                        Value::Object(vec![("from", bytes(&entry.from)), ("to", bytes(&entry.to))])
                    })
                    .collect(),
                _ => Vec::new(),
            };
            (
                "refused",
                Value::Object(vec![
                    ("kind", Value::Str(refusal.kind().to_owned())),
                    ("message", Value::Str(message(report, refusal))),
                    ("commit", commit),
                    ("paths", byte_list(&paths)),
                    ("renames", Value::Array(renames)),
                    ("aborted", Value::Null),
                    ("fix", Value::Null),
                    (
                        "commits",
                        match refusal {
                            Refusal::IncompleteCut { commits } => {
                                Value::Array(commits.iter().map(|(commit, _)| id(commit)).collect())
                            }
                            _ => Value::Array(Vec::new()),
                        },
                    ),
                    ("leaks", Value::Array(leaks)),
                    ("existing", existing),
                    ("recorded_source", recorded_source),
                    ("record_line", record_line),
                    (
                        "record_version",
                        match refusal {
                            Refusal::UnknownRecordVersion { version } => bytes(version),
                            _ => Value::Null,
                        },
                    ),
                    (
                        "worktree",
                        match refusal {
                            Refusal::PrBranchCheckedOut { worktree } => {
                                bytes(worktree.as_os_str().as_bytes())
                            }
                            _ => Value::Null,
                        },
                    ),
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
        ("pr_branch", maybe_bytes(report.pr_branch.as_deref())),
        ("pr_tip", maybe_id(report.pr_tip.as_ref())),
        ("base_ref", bytes(&report.base_ref)),
        ("base", maybe_id(report.base.as_ref())),
        ("fetched", Value::Bool(report.fetched)),
        ("scope", maybe_bytes(report.scope.as_deref())),
        ("record_ref", maybe_bytes(report.record_ref.as_deref())),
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
        ("replaced_tip", maybe_id(report.replaced_tip.as_ref())),
        ("backup_ref", maybe_bytes(report.backup_ref.as_deref())),
        ("discarded", id_list(&report.discarded)),
        ("left_out", id_list(&report.left_out)),
        ("landed", id_list(&report.landed)),
        (
            "incomplete_reason",
            maybe_bytes(report.incomplete_reason.as_deref()),
        ),
        ("refusal", refusal),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::cli::commands::{COMMANDS, CommandId};
    use crate::json::Value;

    use super::{Existing, ObjectId, Outcome, Refusal, Report, json, personal_path_leak};

    const CUT_DOC: &str = include_str!("../../docs/cut.md");
    const CUT_SCHEMA: &str = include_str!("../../docs/json/cut.v2.schema.json");

    #[test]
    fn cut_doc_names_every_refusal_kind() {
        let commit = ObjectId::for_test(&"1".repeat(40));
        let kinds: BTreeSet<_> = [
            Refusal::DetachedSource,
            Refusal::DirtySource,
            Refusal::NothingToReplay {
                dropped: 0,
                applied: 0,
            },
            Refusal::AlreadyInWorkspace,
            Refusal::PrBranchExists {
                existing: Existing::NoRecord,
                tip: None,
            },
            Refusal::PrBranchBlocked {
                blocker: Vec::new(),
            },
            Refusal::PrBranchHasUpstreamConfig,
            Refusal::UnsupportedMerge {
                in_workspace_history: false,
                commit: commit.clone(),
                subject: Vec::new(),
                parents: 3,
            },
            Refusal::MergeResolutionChanges {
                in_workspace_history: false,
                commit: commit.clone(),
                subject: Vec::new(),
                paths: Vec::new(),
            },
            Refusal::PersonalRename {
                commit: commit.clone(),
                renames: Vec::new(),
            },
            Refusal::UnresolvedConflict {
                commit: commit.clone(),
                subject: Vec::new(),
                paths: Vec::new(),
                stderr: Vec::new(),
            },
            Refusal::UnclassifiedPath {
                paths: Vec::new(),
                behind: false,
            },
            Refusal::UnauthorizedPath { paths: Vec::new() },
            Refusal::PersonalPathLeak { leaks: Vec::new() },
            Refusal::IncompleteCut {
                commits: vec![(commit, Vec::new())],
            },
            Refusal::UnexplainedPath { paths: Vec::new() },
            Refusal::PrBranchCheckedOut {
                worktree: std::path::PathBuf::new(),
            },
            Refusal::UnknownRecordVersion {
                version: b"2".to_vec(),
            },
        ]
        .iter()
        .map(Refusal::kind)
        .collect();
        let schema: serde_json::Value = serde_json::from_str(CUT_SCHEMA).unwrap();
        let schema_kinds: BTreeSet<_> = schema["$defs"]["refusal"]["properties"]["kind"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|kind| kind.as_str().unwrap())
            .collect();
        assert_eq!(kinds, schema_kinds);

        let missing = |doc: &str| {
            kinds
                .iter()
                .copied()
                .filter(|kind| !doc.contains(&format!("`{kind}`")))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            missing(CUT_DOC),
            Vec::<&str>::new(),
            "docs/cut.md is missing refusal kinds"
        );
        assert_eq!(
            missing(&CUT_DOC.replace("`personal_rename`", "")),
            ["personal_rename"]
        );
    }

    #[test]
    fn personal_path_leak_message_quotes_each_path() {
        let first = ObjectId::for_test(&"a".repeat(40));
        let second = ObjectId::for_test(&"b".repeat(40));
        let leaks = [
            (first.clone(), b"notes/plain.md".to_vec()),
            (second.clone(), "notes/café.md".as_bytes().to_vec()),
        ];
        assert_eq!(
            personal_path_leak(&leaks),
            format!(
                "the replayed commits carry personal paths: {first} notes/plain.md, \
                 {second} \"notes/caf\\303\\251.md\"; nothing was published"
            )
        );
    }

    /// A leak refusal through the production JSON payload, behind the
    /// envelope members the command table gives cut, validated against the
    /// schema at cut's current version.
    #[test]
    fn cut_json_names_each_personal_path_leak() {
        let first = ObjectId::for_test(&"a".repeat(40));
        let second = ObjectId::for_test(&"b".repeat(40));
        let cafe = "notes/café.md".as_bytes().to_vec();
        let mut report = Report::blank(
            b"workspace/dev".to_vec(),
            b"refs/heads/develop".to_vec(),
            Some(b"feature/topic-pr".to_vec()),
            None,
        );
        report.outcome = Outcome::Refused(Refusal::PersonalPathLeak {
            leaks: vec![
                (second.clone(), cafe.clone()),
                (first.clone(), b"notes/plain.md".to_vec()),
                (first.clone(), cafe),
            ],
        });
        let spec = COMMANDS
            .iter()
            .find(|spec| spec.id == CommandId::Cut)
            .expect("cut is in the command table");
        let mut members = vec![
            ("command", Value::Str(spec.name.to_owned())),
            ("schema_version", Value::Int(i64::from(spec.schema_version))),
        ];
        members.extend(json(&report));
        let object: serde_json::Value =
            serde_json::from_str(&Value::Object(members).render()).unwrap();

        assert_eq!(object["schema_version"], 2, "{object}");
        let refusal = &object["refusal"];
        assert_eq!(refusal["kind"], "personal_path_leak", "{object}");
        assert_eq!(
            refusal["leaks"],
            serde_json::json!([
                {"commit": second.to_string(), "path": "notes/café.md"},
                {"commit": first.to_string(), "path": "notes/plain.md"},
                {"commit": first.to_string(), "path": "notes/café.md"},
            ]),
            "{object}"
        );
        assert_eq!(
            refusal["paths"],
            serde_json::json!(["notes/café.md", "notes/plain.md"]),
            "{object}"
        );
        assert_eq!(refusal["existing"], serde_json::Value::Null, "{object}");
        assert_eq!(refusal["commits"], serde_json::json!([]), "{object}");
        assert_eq!(object["left_out"], serde_json::json!([]), "{object}");
        assert_eq!(object["discarded"], serde_json::json!([]), "{object}");

        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/json/cut.v2.schema.json");
        let schema: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        let errors: Vec<_> = validator
            .iter_errors(&object)
            .map(|error| format!("at {:?}: {error}", error.instance_path().as_str()))
            .collect();
        assert_eq!(errors, Vec::<String>::new(), "{object}");
    }

    /// A fidelity check 2 refusal through the production JSON payload and
    /// human message, validated against the schema at cut's current version.
    #[test]
    fn cut_json_names_each_unexplained_path() {
        let cafe = "src/café.txt".as_bytes().to_vec();
        let mut report = Report::blank(
            b"workspace/dev".to_vec(),
            b"refs/heads/develop".to_vec(),
            Some(b"feature/topic-pr".to_vec()),
            None,
        );
        report.outcome = Outcome::Refused(Refusal::UnexplainedPath {
            paths: vec![b"moved".to_vec(), cafe],
        });
        let spec = COMMANDS
            .iter()
            .find(|spec| spec.id == CommandId::Cut)
            .expect("cut is in the command table");
        let mut members = vec![
            ("command", Value::Str(spec.name.to_owned())),
            ("schema_version", Value::Int(i64::from(spec.schema_version))),
        ];
        members.extend(json(&report));
        let object: serde_json::Value =
            serde_json::from_str(&Value::Object(members).render()).unwrap();

        let refusal = &object["refusal"];
        assert_eq!(object["outcome"], "refused", "{object}");
        assert_eq!(refusal["kind"], "unexplained_path", "{object}");
        assert_eq!(
            refusal["paths"],
            serde_json::json!(["moved", "src/café.txt"]),
            "{object}"
        );
        assert_eq!(
            refusal["message"],
            "the PR changes paths no replayed commit explains: moved, \
             \"src/caf\\303\\251.txt\"; nothing was published",
            "{object}"
        );
        assert_eq!(refusal["leaks"], serde_json::json!([]), "{object}");
        assert_eq!(refusal["commits"], serde_json::json!([]), "{object}");

        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/json/cut.v2.schema.json");
        let schema: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        let errors: Vec<_> = validator
            .iter_errors(&object)
            .map(|error| format!("at {:?}: {error}", error.instance_path().as_str()))
            .collect();
        assert_eq!(errors, Vec::<String>::new(), "{object}");
    }

    #[test]
    fn cut_doc_describes_upstream_configuration_under_its_shared_kind() {
        let kind = Refusal::PrBranchHasUpstreamConfig.kind();
        let row_start = format!("| `{kind}` |");
        let row = CUT_DOC
            .lines()
            .find(|line| line.starts_with(&row_start))
            .expect("refusal kind has a row in the guide");
        assert!(row.contains("upstream configuration"), "{row}");
    }
}
