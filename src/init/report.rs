//! The two forms of an init preview's report (D-17): diagnostic lines for
//! stderr and the verdict line, and the payload of the JSON object.
//!
//! Every path in prose goes through `git::shell_path`, so a suggested flag
//! can be pasted; `shell_path` has no form for an empty value, a control or
//! non-ASCII byte or `\`, and such a path falls back to `git::c_quote`, as
//! cut's report does, so it stays visible and never reaches the terminal
//! raw. In the JSON payload every byte value goes through `json::bytes`.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::propose::{Invalid, ManifestDifference};
use super::{Difference, Key, Leftover, Mode, Outcome, Refusal, Report, Unconfirmed};
use crate::check::report::{hooks_json, problem_json, problem_line};
use crate::cli::commands::{
    ACCEPT_EXISTING_MANIFEST_FLAG, BASE_REF_FLAG, BASE_REMOTE_FLAG, MANIFEST_FLAG,
    PUSH_REMOTE_FLAG, WORKSPACE_FLAG,
};
use crate::git::{KeyRecord, ObjectId, prose_path, relayed, shell_path, shell_word};
use crate::json::{self, Value};
use crate::model::manifest::{self, encode_path};
use crate::model::{Setting, manifest::Entry};

/// An init preview's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: the settings, the refs compared, one line per difference,
    /// the invalid declarations, the keys, the proposal and the next command.
    pub diagnostics: Vec<String>,
    /// The one-line verdict.
    pub verdict: String,
}

/// The prefix of every line.
const PREFIX: &str = "wsx init:";

/// `raw` for prose, never for a command: `prose_path`.
fn shown(raw: &[u8]) -> String {
    prose_path(raw)
}

/// A setting's line: its value and its source, or for a setting that
/// resolves to nothing, that its key is not written and `flag` names one.
fn setting_line(name: &str, setting: &Setting, flag: &str) -> String {
    match setting.value.as_deref() {
        Some(value) => format!(
            "{PREFIX} {name} {} ({})",
            shown(value),
            setting.source.name()
        ),
        None => format!("{PREFIX} {name} none (not written; name one with {flag})"),
    }
}

/// A difference's line, indented under the header.
fn difference_line(difference: &Difference) -> String {
    let what = match (&difference.classification, &difference.suggestion) {
        (classification, _) if classification.entry().is_some() => format!(
            "{} {}",
            classification.name(),
            shown(classification.entry().unwrap_or_default())
        ),
        (super::Classification::Builtin, _) => "built-in".to_owned(),
        (_, Some(suggestion)) => format!("unclassified (declare: {suggestion})"),
        (_, None) => "unclassified".to_owned(),
    };
    format!(
        "{PREFIX}   {} {}: {what}",
        difference.status.name(),
        shown(&difference.path)
    )
}

/// The human output of `report`.
pub fn human(report: &Report) -> Human {
    let settings = &report.settings;
    let branch = shown(&settings.workspace_branch);
    let integration = shown(&settings.integration.full_ref);
    let mut diagnostics = vec![
        setting_line(
            "workspace branch",
            &settings.settings.workspace_branch,
            WORKSPACE_FLAG,
        ),
        setting_line("base ref", &settings.settings.base_ref, BASE_REF_FLAG),
        setting_line(
            "base remote",
            &settings.settings.base_remote,
            BASE_REMOTE_FLAG,
        ),
        setting_line(
            "push remote",
            &settings.settings.push_remote,
            PUSH_REMOTE_FLAG,
        ),
        format!(
            "{PREFIX} compared {integration} at {} with {branch} at {}",
            settings.integration.tip, settings.workspace_tip
        ),
    ];
    if report.existing_manifest.is_some() {
        diagnostics.push(format!("{PREFIX} {branch} already has .wsx.conf"));
    }
    if !report.differences.is_empty() {
        diagnostics.push(format!("{PREFIX} {branch} differs from {integration} at:"));
        diagnostics.extend(report.differences.iter().map(difference_line));
    }
    if !report.integration_merged {
        let merge = report.merge.as_ref().map_or_else(String::new, |merge| {
            merge.command().map_or_else(
                || format!(" {}", merge.by_hand()),
                |command| format!(": {command}"),
            )
        });
        // On a tip with a manifest init may have run already.
        let why = if report.existing_manifest.is_none() {
            "wsx sync cannot run before init, so "
        } else {
            ""
        };
        diagnostics.push(format!(
            "{PREFIX} {branch} has not merged {integration}; {why}merge it first{merge}"
        ));
    }
    if let Some(difference) = &report.manifest_difference {
        diagnostics.push(format!(
            "{PREFIX} this run's declarations differ from the .wsx.conf on {branch}:"
        ));
        diagnostics.extend(difference_lines(difference));
        if report.mode == Mode::Preview {
            diagnostics.push(format!("{PREFIX} to proceed: {MANIFEST_DIFFERS_ADVICE}"));
        }
    }
    for invalid in &report.invalid {
        diagnostics.push(format!(
            "{PREFIX} invalid declaration: {}",
            relayed(&invalid.detail)
        ));
        diagnostics.extend(
            invalid
                .hidden
                .iter()
                .map(|path| format!("{PREFIX}   hides {}", shown(path))),
        );
        let more = invalid.hidden_total.saturating_sub(invalid.hidden.len());
        if more > 0 {
            diagnostics.push(format!("{PREFIX}   and {more} more"));
        }
    }
    // A config_conflict refusal lists the same records below.
    let refused_conflict = matches!(
        report.outcome,
        Outcome::Refused(Refusal::ConfigConflict { .. })
    );
    for key in &report.keys {
        diagnostics.push(key_line(key));
        if !refused_conflict {
            diagnostics.extend(key.records.iter().map(record_line));
        }
    }
    // Hook problems are information only (D-23): the verdict never counts
    // them and they never change the outcome. So is a config lock the
    // preview saw: it takes no lock and refuses nothing for it (D-13).
    let (_, hook_problems) = &report.hooks;
    let mut information: Vec<String> = hook_problems
        .iter()
        .map(|problem| format!("{PREFIX}   {}", problem_line(problem, &integration)))
        .collect();
    if report.mode == Mode::Preview
        && let Some(lock) = &report.config_lock
    {
        information.push(format!(
            "{PREFIX}   the config lock {} exists; --apply refuses while it does and a key is \
             to be written",
            shown(lock.as_os_str().as_bytes())
        ));
    }
    if !information.is_empty() {
        diagnostics.push(format!("{PREFIX} information (does not block init):"));
        diagnostics.extend(information);
    }
    match &report.proposal {
        Some(proposal) if proposal.is_empty() => {
            diagnostics.push(format!("{PREFIX} proposal: empty manifest (0 bytes)"));
        }
        Some(proposal) => {
            diagnostics.push(format!("{PREFIX} proposed .wsx.conf:"));
            diagnostics.extend(
                proposal
                    .split(|byte| *byte == b'\n')
                    .filter(|line| !line.is_empty())
                    .map(|line| relayed(&String::from_utf8_lossy(line))),
            );
        }
        None => {}
    }
    if let Some(file) = &report.manifest_file {
        let missing: Vec<String> = report
            .differences
            .iter()
            .filter(|difference| difference.classification == super::Classification::Unclassified)
            .map(|difference| {
                let keyword = if difference.status == super::Status::Added {
                    "only"
                } else {
                    "modified"
                };
                let path = String::from_utf8_lossy(&encode_path(&difference.path)).into_owned();
                format!("{PREFIX}   {keyword} {path}")
            })
            .collect();
        if !missing.is_empty() {
            diagnostics.push(format!(
                "{PREFIX} add these lines to {} (flags cannot be combined with {MANIFEST_FLAG}):",
                shown(file)
            ));
            diagnostics.extend(missing);
        }
    }
    if let Some(unconfirmed) = &report.unconfirmed_manifest {
        diagnostics.extend(unconfirmed_lines(
            unconfirmed,
            report.existing_manifest.as_deref(),
            report.integration_merged,
        ));
    }
    if let Outcome::Refused(refusal) = &report.outcome {
        diagnostics.push(format!("{PREFIX} refusal: {}", refusal.kind()));
        if let Refusal::ConfigConflict { records } = refusal {
            diagnostics.extend(records.iter().map(record_line));
        }
        if let Some(advice) = advice(refusal) {
            diagnostics.push(format!("{PREFIX} to proceed: {advice}"));
        }
    }
    if report.outcome == Outcome::Applied {
        diagnostics.push(format!(
            "{PREFIX} run wsx check to confirm the workspace passes the divergence check"
        ));
    }
    if let Some(next) = &report.next {
        diagnostics.push(format!("{PREFIX} next: {next}"));
    }
    Human {
        diagnostics,
        verdict: verdict(report, &branch, &integration),
    }
}

/// The warning about a manifest this run did not write (D-31), printed by
/// the preview and repeated by the apply that refuses: the commit that
/// added it, one line per entry of `manifest` or that it has none, then,
/// when `next` is another command, the acceptance command, after the merge
/// when the integration branch is not `merged` (D-24).
fn unconfirmed_lines(
    unconfirmed: &Unconfirmed,
    manifest: Option<&[u8]>,
    merged: bool,
) -> Vec<String> {
    let added = unconfirmed.commit.as_ref().map_or_else(
        || "the commit that added it is not in this repository (a shallow clone)".to_owned(),
        |commit| format!("{commit} added it"),
    );
    let mut lines = vec![format!(
        "{PREFIX} warning: the workspace tip's .wsx.conf was not written by this run; {added}"
    )];
    let entries = manifest
        .and_then(|bytes| manifest::parse(bytes).ok())
        .map(|manifest| manifest.entries)
        .unwrap_or_default();
    if entries.is_empty() {
        lines.push(format!("{PREFIX}   the manifest has no entries"));
    }
    lines.extend(
        entries
            .iter()
            .map(|entry| format!("{PREFIX}   {}", entry_line(entry))),
    );
    if let Some(accept) = &unconfirmed.accept {
        let when = if merged { "" } else { " after the merge" };
        lines.push(format!("{PREFIX}   accept it{when} with: {accept}"));
    }
    lines
}

/// How to proceed when a run's declarations differ from the tip's manifest
/// (D-29): only the user can say which side is right.
const MANIFEST_DIFFERS_ADVICE: &str = "rerun with declarations that match the tip's .wsx.conf, \
    or change .wsx.conf with a commit of your own, or rerun without declaration flags to judge \
    the tip's .wsx.conf alone";

/// An entry as its manifest line writes it: the keyword, one space and the
/// path as `encode_path` writes it.
fn entry_line(entry: &Entry) -> String {
    format!(
        "{} {}",
        entry.kind.keyword(),
        String::from_utf8_lossy(&encode_path(&entry.path))
    )
}

/// One line per entry only one side of `difference` has, naming that side.
fn difference_lines(difference: &ManifestDifference) -> Vec<String> {
    let tip = difference.tip_only.iter().map(|entry| {
        format!(
            "{PREFIX}   {}: in the tip's .wsx.conf, not in this run's declarations",
            entry_line(entry)
        )
    });
    let proposal = difference.proposal_only.iter().map(|entry| {
        format!(
            "{PREFIX}   {}: in this run's declarations, not in the tip's .wsx.conf",
            entry_line(entry)
        )
    });
    tip.chain(proposal).collect()
}

/// The opening of the advice for a holder whose commit init cannot name
/// after git committed: init's commit is looked for in that worktree's
/// reflog, which records it whatever branch holds it now (CR-04, WR-11).
const FIND_IN_REFLOG: &str = "find init's commit with git reflog in";

/// The opening of the advice for a workspace branch that holds a commit
/// init cannot attribute to itself: where init's commit may be found,
/// claiming no place that holds it (CR-04, WR-10).
const FIND_IN_HISTORY: &str = "find init's commit (chore(wsx): add workspace manifest) in the workspace branch's reflog or history";

/// The advice for a refusal on the workspace branch that names no commit
/// although git made init's commit: find it first, and revert it only on a
/// branch that still holds it. No `git reset`, which could drop commits
/// that are not init's (WR-10).
fn unnamed_commit_advice() -> String {
    format!(
        "{FIND_IN_HISTORY} (git reflog or git log on that branch); when the branch still holds \
         it, revert it (git revert) and run init again, or run init again with the same flags, \
         which writes the keys when the tip's .wsx.conf matches this run's declarations (a \
         rerun without declaration flags needs {ACCEPT_EXISTING_MANIFEST_FLAG})"
    )
}

/// Build a holder command with Git's repository-local environment cleared.
/// `-C` changes only the directory. The explicit list shields the inspection
/// from the Git context of the caller or a hook.
fn holder_git_command(worktree: &Path) -> Option<String> {
    let word = shell_path(worktree.as_os_str().as_bytes())?;
    Some(format!(
        "env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE -u GIT_COMMON_DIR \
         -u GIT_OBJECT_DIRECTORY -u GIT_ALTERNATE_OBJECT_DIRECTORIES -u GIT_NAMESPACE \
         -u GIT_IMPLICIT_WORK_TREE -u GIT_GRAFT_FILE -u GIT_NO_REPLACE_OBJECTS \
         -u GIT_REPLACE_REF_BASE -u GIT_SHALLOW_FILE -u GIT_PREFIX -u GIT_CONFIG \
         -u GIT_CONFIG_PARAMETERS -u GIT_CONFIG_COUNT git -C {word}"
    ))
}

/// Read-only recovery when rollback left a path or its ownership is unresolved.
fn inspect_leftover_manifest(worktree: Option<&Path>) -> String {
    let prose = "inspect the current branch or detached status, the index entry for .wsx.conf, \
                 and whether the current HEAD tracks .wsx.conf";
    let limits = "These commands inspect the standard index, the only one init stages in. If \
                  HEAD cannot be read, tracked status is unresolved.";
    let Some(worktree) = worktree else {
        return format!("{prose} in the worktree where init attempted the commit. {limits}");
    };
    let Some(git) = holder_git_command(worktree) else {
        return format!(
            "{prose} in worktree {}. {limits}",
            shown(worktree.as_os_str().as_bytes())
        );
    };
    format!(
        "{prose} in the holder worktree with {git} --no-optional-locks status --short \
         --branch, {git} ls-files --stage -- .wsx.conf, and, if HEAD is readable, \
         {git} ls-tree HEAD -- .wsx.conf. {limits}"
    )
}

/// What a failed run's rollback left in `worktree`, and how to inspect it,
/// for the warning printed beside the run's own error.
pub(super) fn leftover_warning(left: &Leftover, worktree: &Path) -> String {
    format!(
        "{}. To proceed: {}",
        left.message(),
        inspect_leftover_manifest(Some(worktree))
    )
}

/// How to proceed after a refusal about init's own commit (D-15, D-26,
/// D-28), or `None` for a refusal whose message already says it.
fn advice(refusal: &Refusal) -> Option<String> {
    match refusal {
        Refusal::CommitFailed { left, worktree, .. } => Some(match left {
            Some(_) => inspect_leftover_manifest(worktree.as_deref()),
            None => {
                "fix the hook or the signing setup, or bypass it, and run init again".to_owned()
            }
        }),
        Refusal::HookChangedCommit {
            commit: Some(commit),
            on_branch: true,
        } => Some(format!(
            "inspect {commit} and revert it (git revert, or git reset while it is unpublished), \
             then run init again; a rerun without reverting it writes the keys only when the \
             commit's .wsx.conf matches this run's declarations, and a rerun without declaration \
             flags needs {ACCEPT_EXISTING_MANIFEST_FLAG}"
        )),
        // No git reset: the branch holds a commit init cannot attribute to
        // itself, and a reset could drop commits on it that are not init's.
        Refusal::HookChangedCommit {
            commit: None,
            on_branch: true,
        } => Some(unnamed_commit_advice()),
        Refusal::HookChangedCommit {
            on_branch: false, ..
        } => Some("make the hook leave init's commit as it is, then run init again".to_owned()),
        Refusal::WorkspaceMoved {
            commit: Some(commit),
            ..
        } => Some(format!(
            "undo {commit} with git reset or git revert, or run init again with the same flags, \
             whose declarations then match that commit's .wsx.conf, so it writes the keys"
        )),
        Refusal::WorkspaceMoved {
            commit: None,
            committed: true,
            ..
        } => Some(unnamed_commit_advice()),
        Refusal::HolderSettlementUncertain {
            worktree,
            workspace_ref,
            verified_workspace,
            ..
        } => {
            let holder = worktree.as_os_str().as_bytes();
            let workspace = shown(workspace_ref);
            let inspect = if let Some(git) = holder_git_command(worktree) {
                format!(
                    "inspect the tip of {workspace} and the holder's immediate HEAD ({git} symbolic-ref -q --no-recurse HEAD)"
                )
            } else {
                format!(
                    "inspect the tip of {workspace} and the immediate HEAD in {}",
                    shown(holder)
                )
            };
            let resume = if *verified_workspace {
                format!(
                    "After resolving the holder read problem, if the workspace tip still has the intended .wsx.conf, rerun init with all the original flags (a rerun without declaration flags needs {ACCEPT_EXISTING_MANIFEST_FLAG})"
                )
            } else {
                "Resolve the holder read problem and confirm the workspace tip before rerunning init".to_owned()
            };
            Some(format!("{inspect}. {resume}."))
        }
        Refusal::HolderSwitched {
            worktree,
            from,
            branch,
            commit,
            committed,
            left,
        } => {
            let location = shown(worktree.as_os_str().as_bytes());
            // The command only for a branch name `shell_word` carries
            // (D-36, #140).
            let short = from.strip_prefix(b"refs/heads/").unwrap_or(from);
            let command =
                shell_word(short).map_or_else(String::new, |word| format!(" (git switch {word})"));
            let back = format!(
                "switch {location} back to {}{command}, then run init again",
                shown(from)
            );
            let to = branch
                .as_deref()
                .map_or_else(|| "the detached HEAD".to_owned(), shown);
            // Where init's commit is init did not read, so the remover names
            // no branch: only one that still holds it (WR-11).
            let remove = "remove it from any branch that still holds it (git revert, or git reset \
                          while it is unpublished)";
            Some(match (commit, committed, left) {
                // A commit is printed only when the refusal carries one,
                // which only a commit verifying as init's does (CR-04).
                (Some(commit), _, _) => format!(
                    "inspect {commit} on {to} and remove it (git revert, or git reset while it is \
                     unpublished), {back}"
                ),
                (None, true, _) if branch.as_deref() == Some(from.as_slice()) => {
                    format!("{FIND_IN_REFLOG} {location}, {remove}, then run init again")
                }
                (None, true, _) => format!("{FIND_IN_REFLOG} {location}, {remove}, {back}"),
                (None, false, None) => back,
                (None, false, Some(_)) => inspect_leftover_manifest(Some(worktree)),
            })
        }
        Refusal::IntegrationNotMerged { merge } => Some(match merge.command() {
            Some(command) => format!("{command}, then run init again"),
            None => format!(
                "merge {} into the workspace branch by hand, then run init again",
                shown(&merge.target)
            ),
        }),
        Refusal::ManifestDiffers { .. } => Some(MANIFEST_DIFFERS_ADVICE.to_owned()),
        Refusal::ExistingManifestUnconfirmed { commit } => {
            let inspect = commit.as_ref().map_or_else(
                || "inspect the tip's .wsx.conf".to_owned(),
                |commit| format!("inspect {commit} and its .wsx.conf (git show {commit})"),
            );
            Some(format!(
                "{inspect}; if it is the manifest you intend, accept it with wsx init --apply \
                 {ACCEPT_EXISTING_MANIFEST_FLAG} (with this run's other flags), or rerun with the \
                 original declaration flags; resuming an interrupted apply needs one of the two"
            ))
        }
        _ => None,
    }
}

/// A blocking config record's line: its key, value, scope, origin and why
/// it blocks.
fn record_line(record: &KeyRecord) -> String {
    let value = record
        .value
        .as_deref()
        .map_or("(no value)".to_owned(), shown);
    let why = record
        .conflict
        .map_or("blocks the write", |conflict| conflict.name());
    format!(
        "{PREFIX}   {} {value} (scope {}, origin {}): {why}",
        String::from_utf8_lossy(&record.key),
        String::from_utf8_lossy(&record.scope),
        shown(&record.origin)
    )
}

/// A key's line: what applying would do with it.
fn key_line(key: &Key) -> String {
    let value = key.value.as_deref().map_or("none".to_owned(), shown);
    let existing = key.existing.as_deref().map_or("unset".to_owned(), shown);
    format!(
        "{PREFIX} key {}: {} {value} (now {existing})",
        key.key,
        key.state.name()
    )
}

/// The verdict line.
fn verdict(report: &Report, branch: &str, integration: &str) -> String {
    match &report.outcome {
        Outcome::Ready => format!(
            "{PREFIX} ready: every difference between {branch} and {integration} is classified"
        ),
        Outcome::NotReady => {
            let unclassified = report
                .differences
                .iter()
                .filter(|difference| {
                    difference.classification == super::Classification::Unclassified
                })
                .count();
            let conflicts = report
                .keys
                .iter()
                .filter(|key| key.state == super::KeyState::Conflict)
                .count();
            let unmerged = if report.integration_merged {
                String::new()
            } else {
                format!("{branch} has not merged {integration}; ")
            };
            if let Some(difference) = &report.manifest_difference {
                return format!(
                    "{PREFIX} not ready: {unmerged}this run's declarations differ from the \
                     .wsx.conf on {branch} at {} entries, {} invalid, {conflicts} conflicting keys",
                    difference.tip_only.len() + difference.proposal_only.len(),
                    report.invalid.len()
                );
            }
            format!(
                "{PREFIX} not ready: {unmerged}{unclassified} unclassified, {} invalid, \
                 {conflicts} conflicting keys",
                report.invalid.len()
            )
        }
        Outcome::KeysMissing => {
            format!("{PREFIX} {branch} has .wsx.conf; some keys are still unset")
        }
        Outcome::AlreadyInitialized => format!("{PREFIX} {branch} is already initialized"),
        Outcome::Applied => format!(
            "{PREFIX} applied: {branch} has .wsx.conf at {} and its keys are written",
            report
                .commit
                .as_ref()
                .map_or_else(String::new, ToString::to_string)
        ),
        Outcome::KeysCompleted => {
            format!("{PREFIX} {branch} has .wsx.conf; the missing keys are written")
        }
        Outcome::Refused(refusal) => format!("{PREFIX} refused: {}", relayed(&refusal.message())),
    }
}

/// A setting in the JSON payload.
fn setting_json(setting: &Setting) -> Value {
    Value::Object(vec![
        ("value", optional_bytes(setting.value.as_deref())),
        ("source", Value::Str(setting.source.name().to_owned())),
    ])
}

/// `raw` through `json::bytes`, or `null`.
fn optional_bytes(raw: Option<&[u8]>) -> Value {
    raw.map_or(Value::Null, json::bytes)
}

/// An entry in the JSON payload: its kind and path.
fn entry_json(entry: &Entry) -> Value {
    Value::Object(vec![
        ("kind", Value::Str(entry.kind.keyword().to_owned())),
        ("path", json::bytes(&entry.path)),
    ])
}

/// A manifest difference in the JSON payload: each side's entries.
fn manifest_difference_json(difference: &ManifestDifference) -> Value {
    Value::Object(vec![
        (
            "tip_only",
            Value::Array(difference.tip_only.iter().map(entry_json).collect()),
        ),
        (
            "proposal_only",
            Value::Array(difference.proposal_only.iter().map(entry_json).collect()),
        ),
    ])
}

/// An invalid declaration in the JSON payload.
fn invalid_json(invalid: &Invalid) -> Value {
    Value::Object(vec![
        ("kind", Value::Str(invalid.kind.name().to_owned())),
        (
            "entry",
            invalid.entry.as_ref().map_or(Value::Null, entry_json),
        ),
        ("detail", Value::Str(invalid.detail.clone())),
        (
            "hidden",
            Value::Array(
                invalid
                    .hidden
                    .iter()
                    .map(|path| json::bytes(path))
                    .collect(),
            ),
        ),
        (
            "hidden_total",
            Value::Int(i64::try_from(invalid.hidden_total).unwrap_or(i64::MAX)),
        ),
    ])
}

/// A difference in the JSON payload.
fn difference_json(difference: &Difference) -> Value {
    Value::Object(vec![
        ("path", json::bytes(&difference.path)),
        ("status", Value::Str(difference.status.name().to_owned())),
        (
            "classification",
            Value::Str(difference.classification.name().to_owned()),
        ),
        ("entry", optional_bytes(difference.classification.entry())),
        (
            "suggestion",
            difference
                .suggestion
                .clone()
                .map_or(Value::Null, Value::Str),
        ),
    ])
}

/// A key in the JSON payload.
fn key_json(key: &Key) -> Value {
    Value::Object(vec![
        ("key", Value::Str(key.key.to_owned())),
        ("value", optional_bytes(key.value.as_deref())),
        ("existing", optional_bytes(key.existing.as_deref())),
        ("state", Value::Str(key.state.name().to_owned())),
    ])
}

/// A config record a refusal names, in the JSON payload.
fn record_json(record: &KeyRecord) -> Value {
    Value::Object(vec![
        (
            "key",
            Value::Str(String::from_utf8_lossy(&record.key).into_owned()),
        ),
        ("value", optional_bytes(record.value.as_deref())),
        (
            "scope",
            Value::Str(String::from_utf8_lossy(&record.scope).into_owned()),
        ),
        ("origin", json::bytes(&record.origin)),
    ])
}

/// The refusal's `committed` member (WR-12): for `holder_switched` and
/// `workspace_moved`, whether git made init's commit in the worktree holding
/// the workspace branch, true also when no commit is named; `null` for
/// every other kind, where the flag has no meaning.
fn committed_json(refusal: &Refusal) -> Value {
    match refusal {
        Refusal::HolderSwitched { committed, .. } | Refusal::WorkspaceMoved { committed, .. } => {
            Value::Bool(*committed)
        }
        Refusal::HolderSettlementUncertain { .. } => Value::Bool(true),
        _ => Value::Null,
    }
}

/// The workspace commit in the top-level payload. Uncertain holder
/// settlement can name only the workspace commit its own evidence proves.
fn published_commit_json(outcome: &Outcome, published: Option<&ObjectId>) -> Value {
    let commit = match outcome {
        Outcome::Refused(refusal @ Refusal::HolderSettlementUncertain { .. }) => refusal.commit(),
        _ => published,
    };
    commit.map_or(Value::Null, |commit| Value::Str(commit.to_string()))
}

/// The refusal in the JSON payload, or `null`: every member on every kind,
/// as sync's refusal object has, empty or `null` where the kind has none.
fn refusal_json(outcome: &Outcome, published: Option<&ObjectId>) -> Value {
    let Outcome::Refused(refusal) = outcome else {
        return Value::Null;
    };
    let paths = match refusal {
        Refusal::UnclassifiedPaths { paths } | Refusal::ManifestDiffers { paths } => {
            paths.iter().map(|path| json::bytes(path)).collect()
        }
        _ => Vec::new(),
    };
    let records = match refusal {
        Refusal::ConfigConflict { records } => records.iter().map(record_json).collect(),
        _ => Vec::new(),
    };
    let lock = match refusal {
        Refusal::ConfigLocked { lock } => json::bytes(lock.as_os_str().as_bytes()),
        _ => Value::Null,
    };
    Value::Object(vec![
        ("kind", Value::Str(refusal.kind().to_owned())),
        ("message", Value::Str(refusal.message())),
        ("paths", Value::Array(paths)),
        ("records", Value::Array(records)),
        ("lock", lock),
        (
            "commit",
            refusal.commit().map_or_else(
                || published_commit_json(outcome, published),
                |commit| Value::Str(commit.to_string()),
            ),
        ),
        ("committed", committed_json(refusal)),
        (
            "docs",
            refusal
                .docs()
                .map_or(Value::Null, |docs| Value::Str(docs.to_owned())),
        ),
    ])
}

/// The preview's payload for the JSON object: every member on every
/// outcome, in a fixed order, `null` or empty where it does not apply.
pub fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let settings = &report.settings;
    let integration = &settings.integration;
    let (hook_status, hook_problems) = &report.hooks;
    vec![
        ("mode", Value::Str(report.mode.name().to_owned())),
        ("outcome", Value::Str(report.outcome.name().to_owned())),
        (
            "settings",
            Value::Object(vec![
                (
                    "workspace_branch",
                    setting_json(&settings.settings.workspace_branch),
                ),
                ("base_ref", setting_json(&settings.settings.base_ref)),
                ("base_remote", setting_json(&settings.settings.base_remote)),
                ("push_remote", setting_json(&settings.settings.push_remote)),
            ]),
        ),
        (
            "workspace",
            Value::Object(vec![
                ("branch", json::bytes(&settings.workspace_branch)),
                ("tip", Value::Str(settings.workspace_tip.to_string())),
            ]),
        ),
        (
            "integration",
            Value::Object(vec![
                ("branch", json::bytes(&integration.branch)),
                ("ref", json::bytes(&integration.full_ref)),
                ("tip", Value::Str(integration.tip.to_string())),
            ]),
        ),
        ("integration_merged", Value::Bool(report.integration_merged)),
        (
            "differences",
            Value::Array(report.differences.iter().map(difference_json).collect()),
        ),
        (
            "invalid",
            Value::Array(report.invalid.iter().map(invalid_json).collect()),
        ),
        ("proposal", optional_bytes(report.proposal.as_deref())),
        (
            "existing_manifest",
            optional_bytes(report.existing_manifest.as_deref()),
        ),
        (
            "manifest_difference",
            report
                .manifest_difference
                .as_ref()
                .map_or(Value::Null, manifest_difference_json),
        ),
        (
            "unconfirmed_manifest",
            report
                .unconfirmed_manifest
                .as_ref()
                .map_or(Value::Null, |unconfirmed| {
                    Value::Object(vec![(
                        "commit",
                        unconfirmed
                            .commit
                            .as_ref()
                            .map_or(Value::Null, |commit| Value::Str(commit.to_string())),
                    )])
                }),
        ),
        (
            "keys",
            Value::Array(report.keys.iter().map(key_json).collect()),
        ),
        (
            "hooks",
            Value::Object(vec![
                ("status", hooks_json(hook_status)),
                (
                    "problems",
                    Value::Array(hook_problems.iter().map(problem_json).collect()),
                ),
            ]),
        ),
        (
            "commit",
            published_commit_json(&report.outcome, report.commit.as_ref()),
        ),
        (
            "refusal",
            refusal_json(&report.outcome, report.commit.as_ref()),
        ),
        ("next", report.next.clone().map_or(Value::Null, Value::Str)),
    ]
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use proptest::prelude::*;

    use super::{
        advice, committed_json, leftover_warning, published_commit_json, refusal_json, shown,
    };
    use crate::git::ObjectId;
    use crate::init::{Holder, Leftover, Merge, Outcome, Refusal};
    use crate::json::Value;

    proptest! {
        #![proptest_config(ProptestConfig {
            failure_persistence: None,
            ..ProptestConfig::default()
        })]

        /// #140, at the level of what is printed: whatever the base remote
        /// or the workspace branch is named, no command in the
        /// `integration_not_merged` and `holder_switched` refusals, message
        /// or advice, holds the name unless it is single-quoted where it
        /// needs to be and its word does not start with `-`. Control: a name
        /// `shell_word` carries is in `git merge` and `git switch`, and for
        /// one it does not carry neither command is printed.
        #[test]
        fn no_printed_command_holds_an_unsafe_name(
            name in crate::git::MARKED_NAME,
            holder in prop_oneof![
                Just(None),
                Just(Some(Holder::Nowhere)),
                any::<bool>().prop_map(|locked| Some(Holder::Missing { locked })),
                any::<bool>().prop_map(|locked| Some(Holder::Unlinked { locked })),
                Just(Some(Holder::Unanswered)),
                Just(Some(Holder::Rebasing)),
                Just(Some(Holder::Bisecting)),
            ],
        ) {
            let raw = name.as_bytes();
            let worktree = PathBuf::from(format!("/w/{name} x"));
            let target = [b"refs/remotes/", raw, b"/develop"].concat();
            let held = holder.is_none();
            let holder = holder.unwrap_or_else(|| Holder::At(worktree.clone()));
            let unmerged = Refusal::IntegrationNotMerged {
                merge: Merge { target: target.clone(), holder: holder.clone() },
            };
            let switched = Refusal::HolderSwitched {
                worktree: PathBuf::from("/w"),
                from: [b"refs/heads/", raw].concat(),
                branch: Some(b"refs/heads/other".to_vec()),
                commit: None,
                committed: false,
                left: None,
            };
            let text = |refusal: &Refusal| {
                format!("{}\n{}", refusal.message(), advice(refusal).unwrap_or_default())
            };
            for refusal in [&unmerged, &switched] {
                let text = text(refusal);
                prop_assert_eq!(crate::git::unsafe_command_word(&text, raw), None, "{}", text);
            }
            let (merge, switch) = (text(&unmerged), text(&switched));
            let words = crate::git::shell_word(&target)
                .zip(crate::git::shell_path(worktree.as_os_str().as_bytes()))
                .filter(|_| held);
            match words {
                Some((word, path)) => {
                    let command = format!("git -C {path} merge {word}");
                    prop_assert!(merge.contains(&format!("({command}), then")), "{}", merge);
                    prop_assert!(merge.contains(&format!("\n{command}, then")), "{}", merge);
                }
                None => {
                    prop_assert!(!merge.contains(" merge refs/"), "{}", merge);
                    prop_assert!(!merge.contains("git -C"), "{}", merge);
                    prop_assert!(merge.contains("by hand"), "{}", merge);
                }
            }
            match crate::git::shell_word(raw) {
                Some(word) => {
                    prop_assert!(switch.contains(&format!("(git switch {word}), then")), "{}", switch);
                }
                None => prop_assert!(!switch.contains("git switch"), "{}", switch),
            }
        }

        #[test]
        fn uncertain_holder_settlement_keeps_only_proven_commit_evidence(
            verified in any::<bool>(),
            exact_run_line in any::<bool>(),
            sha in "[0-9a-f]{40}",
            branch in "[a-z][a-z0-9/-]{0,16}",
        ) {
            let candidate = ObjectId::for_test(&sha);
            let fallback = ObjectId::for_test("ffffffffffffffffffffffffffffffffffffffff");
            let workspace_ref = format!("refs/heads/{branch}");
            let outcome = Outcome::Refused(Refusal::HolderSettlementUncertain {
                worktree: PathBuf::from("/work/linked holder"),
                workspace_ref: workspace_ref.as_bytes().to_vec(),
                verified_workspace: verified,
                commit: exact_run_line.then_some(candidate),
                diagnostic: "the holder changed while reading HEAD".to_owned(),
            });
            let Outcome::Refused(refusal) = &outcome else { unreachable!() };
            let named = verified && exact_run_line;
            let expected = if named { Value::Str(sha.clone()) } else { Value::Null };
            prop_assert_eq!(published_commit_json(&outcome, Some(&fallback)), expected.clone());
            let payload = refusal_json(&outcome, Some(&fallback));
            let payload: serde_json::Value = serde_json::from_str(&payload.render()).expect("read refusal JSON");
            prop_assert_eq!(&payload["commit"], &serde_json::from_str::<serde_json::Value>(&expected.render()).expect("read commit JSON"));
            prop_assert_eq!(&payload["kind"], "holder_switched");
            prop_assert_eq!(&payload["committed"], true);
            let message = refusal.message();
            let guidance = advice(refusal).expect("settlement recovery guidance");
            prop_assert_eq!(message.contains(&sha), named);
            prop_assert!(message.contains(&workspace_ref), "{message}");
            prop_assert!(guidance.contains(&workspace_ref), "{guidance}");
            prop_assert!(guidance.contains("symbolic-ref -q --no-recurse HEAD"), "{guidance}");
            prop_assert_eq!(guidance.contains("--accept-existing-manifest"), verified);
            // No key was written: a dropped --base-ref would resolve anew.
            prop_assert_eq!(guidance.contains("with all the original flags"), verified);
            for harmful in ["git reset", "git revert", "discard", "git switch"] {
                prop_assert!(!guidance.contains(harmful), "{guidance}");
            }
        }


        #[test]
        fn uncertain_rollback_advice_is_inspection_only(
            path in "[a-zA-Z0-9_-]{1,24}",
            branch in "[a-zA-Z0-9_-]{1,24}",
            diagnostic in "[a-zA-Z0-9 ]{0,80}",
        ) {
            let shell_path = format!("/holder's path/{path}");
            let display_only_path = format!("/holder\npath/{path}");
            let rollback_error = format!("<rollback diagnostic {diagnostic}>");
            let hook_error = "<hook diagnostic delete or move it>".to_owned();
            let cases = [
                (Leftover::BranchMoved, "could not confirm the previously checked direct workspace tip"),
                (Leftover::UndoFailed { error: rollback_error.clone() }, "could not complete rollback"),
                (Leftover::TrackedManifest, "current checkout tracks .wsx.conf"),
                (Leftover::Restaged, "cannot confirm as its own"),
                (Leftover::OtherFile, "different or non-regular file"),
            ];
            for (left, expected) in cases {
                for path in [&shell_path, &display_only_path] {
                    let switched = Refusal::HolderSwitched {
                        worktree: PathBuf::from(path),
                        from: b"refs/heads/workspace/dev".to_vec(),
                        branch: Some(format!("refs/heads/{branch}").into_bytes()),
                        commit: None,
                        committed: false,
                        left: Some(left.clone()),
                    };
                    let rejected = Refusal::CommitFailed {
                        stderr: hook_error.clone(),
                        left: Some(left.clone()),
                        worktree: Some(PathBuf::from(path)),
                    };
                    for refusal in [&switched, &rejected] {
                        let message = refusal.message();
                        if matches!(left, Leftover::UndoFailed { .. }) {
                            prop_assert!(message.contains(&rollback_error), "{message}");
                        }
                        if matches!(refusal, Refusal::CommitFailed { .. }) {
                            prop_assert!(message.contains(&hook_error), "{message}");
                        }
                        let authored = message.replace(&rollback_error, "").replace(&hook_error, "");
                        let advice = advice(refusal).expect("leftover guidance");
                        prop_assert!(authored.contains(expected), "{expected}: {authored}");
                        for directive in ["git rm", "git switch", "unstage", "delete", "move it", "discard"] {
                            prop_assert!(!authored.contains(directive), "{authored}");
                            prop_assert!(!advice.contains(directive), "{advice}");
                        }
                        prop_assert!(advice.starts_with("inspect "), "{advice}");
                        let holder = shown(path.as_bytes());
                        prop_assert!(advice.contains(&holder), "{advice}");
                        if path == &shell_path {
                            for args in [
                                "--no-optional-locks status --short --branch",
                                "ls-files --stage -- .wsx.conf",
                                "ls-tree HEAD -- .wsx.conf",
                            ] {
                                let command = format!("git -C {holder} {args}");
                                prop_assert!(advice.contains(&command), "{advice}");
                            }
                        } else {
                            prop_assert!(!advice.contains("git -C"), "{advice}");
                            prop_assert!(advice.contains("index") && advice.contains("HEAD"), "{advice}");
                        }
                        prop_assert!(advice.contains("standard index"), "{advice}");
                        prop_assert!(!advice.contains("alternate index"), "{advice}");
                        let warning = leftover_warning(&left, Path::new(path));
                        prop_assert!(warning.contains(&left.message()), "{warning}");
                        prop_assert!(warning.ends_with(&advice), "{warning}");
                        prop_assert!(advice.contains("tracked status is unresolved"), "{advice}");
                    }
                }
            }
        }
    }

    /// `committed` is a boolean only for the two kinds where git may have
    /// made init's commit (WR-12): false for `holder_switched` and
    /// `workspace_moved` caught before the commit, true after it with no
    /// commit named, and `null` for `hook_changed_commit` and
    /// `commit_failed`.
    #[test]
    fn committed_is_a_boolean_only_where_git_may_have_committed() {
        let switched = |committed: bool| Refusal::HolderSwitched {
            worktree: PathBuf::from("/work"),
            from: b"refs/heads/workspace/dev".to_vec(),
            branch: Some(b"refs/heads/develop".to_vec()),
            commit: None,
            committed,
            left: None,
        };
        let moved = |committed: bool| Refusal::WorkspaceMoved {
            expected: ObjectId::for_test("1111111111111111111111111111111111111111"),
            commit: None,
            committed,
        };
        assert_eq!(committed_json(&switched(false)), Value::Bool(false));
        assert_eq!(committed_json(&switched(true)), Value::Bool(true));
        assert_eq!(committed_json(&moved(false)), Value::Bool(false));
        assert_eq!(committed_json(&moved(true)), Value::Bool(true));
        let hook_changed = Refusal::HookChangedCommit {
            commit: None,
            on_branch: true,
        };
        assert_eq!(committed_json(&hook_changed), Value::Null);
        let failed = Refusal::CommitFailed {
            stderr: String::new(),
            left: None,
            worktree: None,
        };
        assert_eq!(committed_json(&failed), Value::Null);
    }
}
