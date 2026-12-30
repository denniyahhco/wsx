//! The forms doctor's findings take in output: lines for stderr and a verdict
//! for stdout (D-21), and the payload of the JSON object. The line and the
//! object of a conflicting hook record are also the ones `wsx install-hooks`
//! refuses with.
//!
//! Every value that comes from outside wsx goes through `git::c_quote` in
//! prose and `json::bytes` or a JSON string in the payload, so no control
//! byte reaches the terminal raw.

use super::{Finding, Report};
use crate::check::report::{
    hooks_json, hooks_line, problem_json, problem_line, sync_first_line, unconfigured_line,
};
use crate::git::{self, GitRequirement, HOOK_NAMES, RegistrationState, c_quote};
use crate::json::{self, Value};

/// The command that registers the hooks.
const INSTALL_HOOKS: &str = "wsx install-hooks";

/// The command that diagnoses again.
const DOCTOR: &str = "wsx doctor";

/// What doctor says of `WSX_SKIP=1`, with what to do about it in words: how a
/// variable is unset depends on the shell and on what sets it (D-43).
const GUARD_BYPASSED: &str = "WSX_SKIP=1 is set here, so wsx pre-push checks nothing on any push; \
     take WSX_SKIP out of this environment, where it was set, then run wsx doctor again";

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// The command that fetches `remote`, or `None` without a remote or with a name
/// that cannot safely be an argument: one no shell quoting carries, or one git
/// would read as an option, which is `git::shell_word`'s rule for every
/// printed command (T-13-23, D-36).
fn fetch_command(remote: Option<&[u8]>) -> Option<String> {
    Some(format!("git fetch {}", git::shell_word(remote?)?))
}

/// `count` of `noun`, plural unless 1.
fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}

/// The first version that meets `requirement`, as Git writes versions.
pub(super) fn required(requirement: &GitRequirement) -> String {
    let (major, minor) = requirement.minimum;
    format!("{major}.{minor}")
}

/// One record that blocks the hook registration, in prose: its key, scope,
/// origin and why it blocks, never its value, which `HookRecord` does not
/// hold.
pub(crate) fn record_line(record: &git::HookRecord) -> String {
    format!(
        "{} ({}, {}): {}",
        quoted(&record.key),
        quoted(&record.scope),
        quoted(&record.origin),
        record.conflict.reason()
    )
}

/// The advice that goes before `ConflictSteps::lines`.
pub(crate) const CONFLICT_ADVICE: &str = "to let wsx own the names, do these in order: what a \
     line below says to do by hand, then the indented commands, after which wsx doctor gives \
     any further steps; to keep a hook of your own, first rename its section with git config \
     --rename-section";

/// What resolves a hook conflict: sentences for the reader and the block of
/// commands, kept apart so that no sentence is printed where a line is
/// pasted from (D-38). A sentence names a file or a scope in display
/// quoting, which leaves shell syntax live, and a `#` in front of it is no
/// protection: interactive zsh runs such a line.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ConflictSteps {
    /// What the reader does or should know, one sentence each; never pasted.
    pub(crate) sentences: Vec<String>,
    /// The commands, in order, each a line a shell reads as written.
    pub(crate) commands: Vec<String>,
}

impl ConflictSteps {
    /// The lines of a report by `program`: each sentence as a line of its
    /// own after the program's name, then the commands, indented.
    pub(crate) fn lines(&self, program: &str) -> Vec<String> {
        let sentences = self
            .sentences
            .iter()
            .map(|text| format!("{program}: {text}"));
        let commands = self.commands.iter().map(|command| format!("  {command}"));
        sentences.chain(commands).collect()
    }
}

/// What resolves a conflict in `sections`.
///
/// When a section is in a file no safe command can name, the steps are only
/// what the reader has to do by hand, one sentence per such section, and then
/// `wsx doctor` as the one command: no removal is printed until it is known
/// to help, so pasting the block never takes out a registration that works
/// (D-32, D-35). Doctor gives the next steps once that is done.
///
/// Otherwise the commands take each section out of the file it is in, once
/// however many scopes read that file, and end with `retry`; a sentence says
/// so when a file is not only this repository's. Done in order in the same
/// directory, they leave no record in the way (WR-04).
pub(crate) fn conflict_steps(sections: &[git::HookSection], retry: &str) -> ConflictSteps {
    let mut by_hand = Vec::new();
    let mut shared = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    for section in sections {
        let (origin, scope) = (quoted(&section.origin), quoted(&section.scope));
        let Some(command) = remove_section(section) else {
            let name = quoted(&section.name);
            by_hand.push(format!(
                "by hand, take every {name} record out of {origin} ({scope})"
            ));
            continue;
        };
        if commands.contains(&command) {
            continue;
        }
        if matches!(section.scope.as_slice(), b"global" | b"system") {
            shared.push(format!(
                "the removal from {origin} ({scope}) holds for every repository that reads it"
            ));
        }
        commands.push(command);
    }
    if !by_hand.is_empty() {
        return ConflictSteps {
            sentences: by_hand,
            commands: vec![DOCTOR.to_owned()],
        };
    }
    commands.push(retry.to_owned());
    ConflictSteps {
        sentences: shared,
        commands,
    }
}

/// The command that removes `section` from the file it is in, or `None` when
/// that is no file, a path relative to a directory the user need not be in, or
/// one no shell word can carry.
fn remove_section(section: &git::HookSection) -> Option<String> {
    let file = match section.file {
        git::HookFile::Own => "--local".to_owned(),
        git::HookFile::Worktree => "--worktree".to_owned(),
        git::HookFile::Other => {
            let path = section.origin.strip_prefix(b"file:")?;
            let path = Some(path).filter(|path| path.starts_with(b"/"))?;
            format!("--file {}", git::shell_path(path)?)
        }
    };
    let name = git::shell_word(&section.name)?;
    Some(format!("git config {file} --remove-section {name}"))
}

/// The command that turns the event of `off` on again, or `None` when no
/// command wsx can name does. The deciding record is the last boolean git
/// reads, so one set after it wins: in the repository's own file for a record
/// there or in a global or system file, which git reads before it, and in the
/// worktree's `config.worktree` for a record there. A record in an included
/// file or given for one command only has no such place.
fn enable_event(off: &git::HookEventOff) -> Option<String> {
    let file = match (off.scope.as_slice(), off.file) {
        (b"local", git::HookFile::Own) | (b"global" | b"system", _) => "--local",
        (b"worktree", git::HookFile::Worktree) => "--worktree",
        _ => return None,
    };
    Some(format!("git config {file} --replace-all {} true", off.key))
}

/// One record that blocks the hook registration, with what `record_line`
/// names.
pub(crate) fn record_json(record: &git::HookRecord) -> Value {
    Value::Object(vec![
        ("key", json::bytes(&record.key)),
        ("scope", json::bytes(&record.scope)),
        ("origin", json::bytes(&record.origin)),
        ("conflict", Value::Str(record.conflict.name().to_owned())),
    ])
}

/// What check notes about the repository that is no problem, in its words: that
/// the repository is not configured, and that `core.hooksPath` was not judged.
fn notices(report: &Report) -> Vec<String> {
    let unconfigured = report.configured == Some(false);
    let branch = quoted(report.workspace_branch.as_deref().unwrap_or_default());
    let unconfigured = unconfigured.then(|| unconfigured_line(&branch));
    let hooks = report.hooks.as_ref().and_then(hooks_line);
    unconfigured.into_iter().chain(hooks).collect()
}

/// The human output of `report`: for stderr, check's notices, one line per
/// finding, with one
/// more per record of a hook conflict or per further line of a missing
/// integration ref's message, then one per skipped check; and the verdict for
/// stdout. Check's advice to sync first comes before the differences it is
/// about. A healthy report has no line for stderr but the notices (D-17).
pub fn human(report: &Report) -> (Vec<String>, String) {
    let integration = quoted(report.integration.as_deref().unwrap_or_default());
    let mut lines: Vec<String> = notices(report)
        .into_iter()
        .map(|notice| format!("wsx doctor: {notice}"))
        .collect();
    let mut behind = report.integration_merged == Some(false);
    for finding in &report.findings {
        if behind && matches!(finding, Finding::Divergence(_)) {
            let branch = quoted(report.workspace_branch.as_deref().unwrap_or_default());
            let advice = sync_first_line(&branch, &integration);
            lines.push(format!("wsx doctor: {advice}"));
            behind = false;
        }
        lines.push(format!(
            "wsx doctor: {}",
            finding_line(finding, &integration)
        ));
        match finding {
            Finding::HooksConflict(conflicts) => {
                let records = conflicts.records.iter().map(record_line);
                // After the program's name, never indented: the indent is
                // the commands', and a record's line holds a raw origin.
                lines.extend(records.map(|line| format!("wsx doctor: {line}")));
                lines.push(format!("wsx doctor: {CONFLICT_ADVICE}:"));
                let steps = conflict_steps(&conflicts.sections, INSTALL_HOOKS);
                lines.extend(steps.lines("wsx doctor"));
            }
            Finding::BaseRefMissing { detail, .. } => {
                let rest = detail.lines().skip(1);
                lines.extend(rest.map(|line| line.replace('\t', "  ")));
            }
            _ => {}
        }
    }
    lines.extend(report.skipped.iter().map(|skip| {
        format!(
            "wsx doctor: {} was not checked: {}",
            skip.check, skip.reason
        )
    }));
    (lines, format!("wsx doctor: {}", verdict(report)))
}

/// What `human` says about `finding`, with what to do about it;
/// `integration` is the integration ref, quoted.
fn finding_line(finding: &Finding, integration: &str) -> String {
    match finding {
        Finding::GitRequirement { requirement, found } => format!(
            "Git {} or newer is required for {}; found {}",
            required(requirement),
            requirement.affects,
            quoted(found.as_bytes())
        ),
        Finding::HooksNotInstalled => {
            format!("{HOOK_NAMES} are not registered; run {INSTALL_HOOKS}")
        }
        Finding::HooksConflict(_) => {
            "records under wsx's reserved hook names are not its registration:".to_owned()
        }
        Finding::HookEventOff(off) => {
            let fix = match enable_event(off) {
                Some(command) => format!("run {command}, then {DOCTOR} again"),
                None => {
                    format!("set it to true or take it out there by hand, then run {DOCTOR} again")
                }
            };
            format!(
                "Git runs no {} hook here, so wsx's does not run: {} is off ({}, {}); to turn \
                 the event on, {fix}",
                off.event,
                off.key,
                quoted(&off.scope),
                quoted(&off.origin)
            )
        }
        Finding::GuardBypassed => GUARD_BYPASSED.to_owned(),
        Finding::BaseRefMissing { detail, .. } => {
            detail.lines().next().unwrap_or_default().to_owned()
        }
        Finding::Divergence(problem) => problem_line(problem, integration),
    }
}

/// The verdict of `report`, which says healthy only when `Report::healthy`
/// does and the repository is configured: in one that is not, the guards
/// check nothing, so the verdict says only that no problems were found and
/// that it is not configured (D-34).
fn verdict(report: &Report) -> String {
    if report.healthy() && report.configured == Some(false) {
        return "no problems found; this repository is not configured for wsx".to_owned();
    }
    if report.healthy() {
        return "healthy, no problems found".to_owned();
    }
    let problems = counted(report.findings.len(), "problem");
    if report.skipped.is_empty() {
        return problems;
    }
    format!(
        "{problems}, {} skipped",
        counted(report.skipped.len(), "check")
    )
}

/// The payload of the JSON object, in the contract's key order. `problems`
/// and `skipped` are present and empty when there are none; what was not
/// read is `null`.
pub fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let registration = match &report.registration {
        None => Value::Null,
        Some(RegistrationState::Absent) => Value::Str("absent".to_owned()),
        Some(RegistrationState::Exact) => Value::Str("exact".to_owned()),
        Some(RegistrationState::Conflict(_)) => Value::Str("conflict".to_owned()),
    };
    let skipped = report.skipped.iter().map(|skip| {
        Value::Object(vec![
            ("check", Value::Str(skip.check.to_owned())),
            ("blocked_by", Value::Str(skip.blocked_by.to_owned())),
            ("reason", Value::Str(skip.reason.clone())),
        ])
    });
    vec![
        (
            "configured",
            report.configured.map_or(Value::Null, Value::Bool),
        ),
        (
            "git",
            Value::Object(vec![("version", Value::Str(report.version.clone()))]),
        ),
        ("registration", registration),
        (
            "hooks",
            report.hooks.as_ref().map_or(Value::Null, hooks_json),
        ),
        (
            "problems",
            Value::Array(report.findings.iter().map(finding_json).collect()),
        ),
        ("skipped", Value::Array(skipped.collect())),
    ]
}

/// One finding in the JSON payload: its kind, then the fields of that kind.
/// A divergence problem is the object `wsx check` writes for it.
fn finding_json(finding: &Finding) -> Value {
    let kind = ("kind", Value::Str(finding.kind().to_owned()));
    match finding {
        Finding::GitRequirement { requirement, found } => Value::Object(vec![
            kind,
            ("found", Value::Str(found.clone())),
            ("required", Value::Str(required(requirement))),
            ("affects", Value::Str(requirement.affects.to_owned())),
        ]),
        Finding::HooksNotInstalled => {
            Value::Object(vec![kind, ("fix", Value::Str(INSTALL_HOOKS.to_owned()))])
        }
        Finding::HooksConflict(conflicts) => Value::Object(vec![
            kind,
            (
                "records",
                Value::Array(conflicts.records.iter().map(record_json).collect()),
            ),
        ]),
        Finding::HookEventOff(off) => Value::Object(vec![
            kind,
            ("event", Value::Str(off.event.to_owned())),
            ("key", Value::Str(off.key.to_owned())),
            ("scope", json::bytes(&off.scope)),
            ("origin", json::bytes(&off.origin)),
            ("fix", enable_event(off).map_or(Value::Null, Value::Str)),
        ]),
        Finding::GuardBypassed => Value::Object(vec![
            kind,
            ("detail", Value::Str(GUARD_BYPASSED.to_owned())),
        ]),
        Finding::BaseRefMissing {
            tried,
            remote,
            detail,
        } => Value::Object(vec![
            kind,
            (
                "tried",
                Value::Array(tried.iter().map(|full| json::bytes(full)).collect()),
            ),
            ("remote", remote.as_deref().map_or(Value::Null, json::bytes)),
            (
                "fix",
                fetch_command(remote.as_deref()).map_or(Value::Null, Value::Str),
            ),
            ("detail", Value::Str(detail.clone())),
        ]),
        Finding::Divergence(problem) => problem_json(problem),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;
    use proptest::test_runner::Config;

    use super::super::tests::{input, property_config};
    use super::super::{Finding, Report, Skipped};
    use super::*;
    use crate::check::{HookStatus, Problem, ProblemKind};
    use crate::git::testing::{self, Scratch};
    use crate::git::{
        HookConflict, HookConflicts, HookEventOff, HookFile, HookRecord, HookSection,
        RUNTIME_FLOOR, RegistrationState,
    };

    /// The pre-commit event turned off by a record of `scope` and `origin`.
    fn event_off(scope: &[u8], origin: &[u8], file: HookFile) -> HookEventOff {
        HookEventOff {
            event: "pre-commit",
            key: "hook.pre-commit.enabled",
            scope: scope.to_vec(),
            origin: origin.to_vec(),
            file,
        }
    }

    /// D-33: the fix sets the key true where git reads it after the deciding
    /// record, and there is none where wsx can name no such place.
    #[test]
    fn the_event_fix_goes_where_git_reads_it_last() {
        let local = Some("git config --local --replace-all hook.pre-commit.enabled true");
        let worktree = Some("git config --worktree --replace-all hook.pre-commit.enabled true");
        let rows: [(&[u8], HookFile, Option<&str>); 9] = [
            (b"local", HookFile::Own, local),
            (b"local", HookFile::Other, None),
            (b"global", HookFile::Other, local),
            (b"system", HookFile::Other, local),
            (b"worktree", HookFile::Worktree, worktree),
            (b"worktree", HookFile::Other, None),
            (b"command", HookFile::Other, None),
            (b"submodule", HookFile::Other, None),
            (b"unknown", HookFile::Other, None),
        ];
        for (scope, file, command) in rows {
            let off = event_off(scope, b"file:/x", file);
            assert_eq!(enable_event(&off).as_deref(), command, "{off:?}");
        }
    }

    /// The payload of `report`, read back by serde_json.
    fn parsed(report: &Report) -> serde_json::Value {
        let rendered = Value::Object(json(report)).render();
        serde_json::from_str(&rendered)
            .unwrap_or_else(|err| panic!("serde_json rejects {rendered:?}: {err}"))
    }

    proptest! {
        #![proptest_config(property_config())]

        /// D-35: whatever the sections are, when any needs a step by hand the
        /// steps are those, one per such section, and `wsx doctor`, with no
        /// command that changes a config. Otherwise (WR-04, D-32) each section
        /// has its removal, printed once though two scopes read one file, and
        /// the retry is last.
        #[test]
        fn steps_by_hand_come_alone_and_no_step_twice(
            sections in prop::collection::vec(
                (
                    prop::sample::select(vec!["hook.wsx-pre-commit", "hook.wsx-pre-push"]),
                    prop::sample::select(vec!["global", "system", "local", "worktree", "command"]),
                    prop::sample::select(vec!["file:/a", "file:/b", "file:rel", "command line:"]),
                    prop::sample::select(vec![HookFile::Own, HookFile::Worktree, HookFile::Other]),
                ),
                0..12,
            )
        ) {
            let sections: Vec<HookSection> = sections
                .into_iter()
                .map(|(name, scope, origin, file)| HookSection {
                    name: name.into(),
                    scope: scope.into(),
                    origin: origin.into(),
                    file,
                })
                .collect();
            let steps = conflict_steps(&sections, "retry");
            let unnamed = sections.iter().filter(|section| remove_section(section).is_none());
            let unnamed = unnamed.count();
            if unnamed > 0 {
                prop_assert_eq!(&steps.commands, &["wsx doctor"]);
                prop_assert_eq!(steps.sentences.len(), unnamed, "{:?}", steps);
                for sentence in &steps.sentences {
                    prop_assert!(sentence.starts_with("by hand, "), "{:?}", steps);
                }
                return Ok(());
            }
            let (last, removals) = steps.commands.split_last().expect("the last step");
            prop_assert_eq!(last, "retry");
            prop_assert!(!format!("{steps:?}").contains("by hand"), "{:?}", steps);
            prop_assert!(removals.iter().all(|step| step.starts_with("git ")), "{:?}", steps);
            for section in &sections {
                let Some(command) = remove_section(section) else { continue };
                let found = removals.iter().filter(|step| **step == command).count();
                prop_assert_eq!(found, 1, "{:?}", steps);
            }
        }

        /// D-16, D-34: the verdict says healthy exactly when the report is and
        /// the repository is configured; a healthy report of an unconfigured
        /// one says that no problems were found and that it is not configured.
        /// A report that is not healthy names every skipped check. No output line
        /// holds a control character, and the JSON has every finding in
        /// order.
        #[test]
        fn the_outputs_follow_the_report(input in input()) {
            let report = input.report();
            let (lines, verdict) = human(&report);
            let unconfigured = report.configured == Some(false);
            let says_healthy = report.healthy() && !unconfigured;
            prop_assert_eq!(verdict.contains("healthy"), says_healthy, "{}", verdict);
            let plain = report.healthy() && unconfigured;
            prop_assert_eq!(verdict.contains("no problems found;"), plain, "{}", verdict);
            prop_assert_eq!(verdict.contains("is not configured for wsx"), plain, "{}", verdict);
            // Check ran only when nothing before it stopped it.
            let judged = report.integration.is_some();
            let given = [
                ("wsx.sourceBranch is not set", judged && !input.configured),
                ("is not checked: absolute", judged && !input.hooks_judged),
                ("run wsx sync first", judged && !input.merged && !input.problems.is_empty()),
            ];
            for (text, expected) in given {
                let count = lines.iter().filter(|line| line.contains(text)).count();
                prop_assert_eq!(count, usize::from(expected), "{}: {:?}", text, lines);
            }
            let notices = given[..2].iter().filter(|(_, expected)| *expected).count();
            prop_assert_eq!(lines.len() == notices, report.healthy(), "{:?}", lines);
            for skip in &report.skipped {
                prop_assert!(lines.iter().any(|line| line.contains(skip.check)), "{:?}", lines);
            }
            for line in lines.iter().chain([&verdict]) {
                prop_assert!(!line.contains(char::is_control), "{:?}", line);
            }
            let object = parsed(&report);
            let kinds: Vec<&str> = object["problems"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|problem| problem["kind"].as_str())
                .collect();
            let findings: Vec<&str> = report.findings.iter().map(Finding::kind).collect();
            prop_assert_eq!(kinds, findings);
            let skipped = object["skipped"].as_array().map(Vec::len);
            prop_assert_eq!(skipped, Some(report.skipped.len()));
        }
    }

    /// Sections under the reserved names whose origins are hostile: shell
    /// syntax, a leading dash, a relative path, bytes no shell word carries,
    /// and one that is no file.
    fn hostile_sections() -> impl Strategy<Value = Vec<HookSection>> {
        let origin = prop_oneof![
            "file:/[\\x20-\\x7e]{1,12}".prop_map(String::into_bytes),
            Just(b"file:/tmp/$(touch marker)".to_vec()),
            Just(b"file:/a b/`touch marker`;x'y\"z".to_vec()),
            "file:-?[\\x21-\\x7e]{1,8}".prop_map(String::into_bytes),
            prop::collection::vec(any::<u8>(), 1..8)
                .prop_map(|bytes| [b"file:/", &bytes[..]].concat()),
            Just(b"command line:".to_vec()),
        ];
        prop::collection::vec(
            (
                prop::sample::select(vec!["hook.wsx-pre-commit", "hook.wsx-pre-push"]),
                prop::sample::select(vec!["global", "system", "local", "worktree", "command"]),
                origin,
                prop::sample::select(vec![HookFile::Own, HookFile::Worktree, HookFile::Other]),
            ),
            1..6,
        )
        .prop_map(|sections| {
            sections
                .into_iter()
                .map(|(name, scope, origin, file)| HookSection {
                    name: name.into(),
                    scope: scope.into(),
                    origin,
                    file,
                })
                .collect()
        })
    }

    /// The words `/bin/sh` reads `line` as, in an empty directory, which must
    /// stay empty: nothing on the line may run or write.
    fn read_by_sh(line: &str) -> Vec<Vec<u8>> {
        let scratch = Scratch::new("doctor-block").expect("scratch");
        let dir = scratch.root.join("empty");
        std::fs::create_dir(&dir).expect("create the directory");
        let script = format!("set -- {line}\nprintf '%s\\0' \"$@\"");
        let output = testing::command("/bin/sh", &dir, &scratch.env)
            .args(["-c", &script])
            .output()
            .expect("spawn /bin/sh");
        assert!(output.status.success(), "sh refuses {line:?}: {output:?}");
        let left = std::fs::read_dir(&dir).expect("read the directory").count();
        assert_eq!(left, 0, "{line:?} wrote into the directory");
        let mut words: Vec<Vec<u8>> = output
            .stdout
            .split(|byte| *byte == 0)
            .map(<[u8]>::to_vec)
            .collect();
        assert_eq!(words.pop(), Some(Vec::new()), "{line:?}");
        words
    }

    /// The indented lines after the advice in `lines`: the block of commands.
    fn command_block(lines: &[String]) -> Vec<&str> {
        let advice = lines
            .iter()
            .position(|line| line.contains("do these in order"));
        let after = &lines[advice.expect("the advice") + 1..];
        after
            .iter()
            .filter_map(|line| line.strip_prefix("  "))
            .collect()
    }

    proptest! {
        #![proptest_config(Config { cases: 96, failure_persistence: None, ..Config::default() })]

        /// D-38 (W2): whatever the sections of a hook conflict are, no line of
        /// the report is a `#` line, which interactive zsh would run, and
        /// every indented line, in the block of commands or not, is one `/bin/sh` reads as
        /// exactly a command that was meant: the removal of one of the
        /// sections from the file it is in, the retry, or `wsx doctor`.
        /// A section with no such command has no line in the block, and then
        /// the block is `wsx doctor` alone.
        #[test]
        fn no_line_is_a_comment_and_the_block_holds_only_commands(
            sections in hostile_sections()
        ) {
            // A record for every section, so the report names each origin.
            let records = sections
                .iter()
                .map(|section| HookRecord {
                    scope: section.scope.clone(),
                    origin: section.origin.clone(),
                    key: [&section.name[..], b".command"].concat(),
                    conflict: git::HookConflict::Foreign,
                })
                .collect();
            let conflicts = HookConflicts { sections: sections.clone(), records };
            let report = Report {
                version: "2.56.1".to_owned(),
                configured: Some(true),
                registration: Some(RegistrationState::Conflict(conflicts.clone())),
                workspace_branch: None,
                integration: None,
                integration_merged: None,
                hooks: None,
                findings: vec![Finding::HooksConflict(conflicts)],
                skipped: Vec::new(),
            };
            let word = |text: &str| text.as_bytes().to_vec();
            let removal = |section: &HookSection| -> Vec<Vec<u8>> {
                let file = match section.file {
                    HookFile::Own => vec![word("--local")],
                    HookFile::Worktree => vec![word("--worktree")],
                    HookFile::Other => {
                        let path = section.origin.strip_prefix(b"file:").unwrap_or_default();
                        vec![word("--file"), path.to_vec()]
                    }
                };
                let mut argv = vec![word("git"), word("config")];
                argv.extend(file);
                argv.extend([word("--remove-section"), section.name.clone()]);
                argv
            };
            let meant: BTreeSet<Vec<Vec<u8>>> = sections.iter().map(removal).collect();
            // Doctor's report, and the installer's lines for its refusal.
            let rerun = "wsx install-hooks --uninstall";
            let installer = conflict_steps(&sections, rerun).lines("wsx install-hooks");
            let reports = [
                (human(&report).0, "wsx install-hooks", true),
                (installer, rerun, false),
            ];
            for (lines, retry, advised) in reports {
                for line in &lines {
                    prop_assert!(!line.trim_start().starts_with('#'), "{:?}", lines);
                }
                // Every line with the commands' indent, wherever it is: a
                // record's line, which holds a raw origin, must not have it.
                let block: Vec<&str> =
                    lines.iter().filter_map(|line| line.strip_prefix("  ")).collect();
                if advised {
                    prop_assert_eq!(&block, &command_block(&lines), "{:?}", lines);
                }
                let retry_argv: Vec<Vec<u8>> = retry.split(' ').map(word).collect();
                let mut removed = BTreeSet::new();
                for line in &block {
                    let argv = read_by_sh(line);
                    if argv == [word("wsx"), word("doctor")] || argv == retry_argv {
                        continue;
                    }
                    prop_assert!(meant.contains(&argv), "{:?} in {:?}", line, lines);
                    let file = argv.iter().skip_while(|arg| *arg != b"--file").nth(1);
                    if let Some(file) = file {
                        prop_assert!(file.starts_with(b"/"), "{:?}", line);
                    }
                    removed.insert(argv);
                }
                if removed == meant {
                    prop_assert_eq!(block.last(), Some(&retry), "{:?}", lines);
                } else {
                    prop_assert_eq!(block, ["wsx doctor"], "{:?}", lines);
                }
            }
        }
    }

    /// WR-04, N8: with nothing to do by hand, each section goes with the option
    /// that names its file, a shared file after a comment, and the retry is
    /// last. D-35: one section no command can name leaves only that step and
    /// doctor.
    #[test]
    fn conflict_steps_are_commands_or_steps_by_hand() {
        let section = |name: &[u8], scope: &[u8], origin: &[u8], file: HookFile| HookSection {
            name: name.to_vec(),
            scope: scope.to_vec(),
            origin: origin.to_vec(),
            file,
        };
        let mut sections = vec![
            section(
                b"hook.wsx-pre-commit",
                b"local",
                b"file:.git/config",
                HookFile::Own,
            ),
            section(
                b"hook.wsx-pre-commit",
                b"worktree",
                b"file:.git/config.worktree",
                HookFile::Worktree,
            ),
            section(
                b"hook.wsx-pre-push",
                b"global",
                b"file:/home/a b/;x",
                HookFile::Other,
            ),
        ];
        let steps = conflict_steps(&sections, "wsx install-hooks");
        assert_eq!(
            steps.lines("wsx install-hooks"),
            [
                "wsx install-hooks: the removal from file:/home/a b/;x (global) holds for every \
                 repository that reads it",
                "  git config --local --remove-section hook.wsx-pre-commit",
                "  git config --worktree --remove-section hook.wsx-pre-commit",
                "  git config --file '/home/a b/;x' --remove-section hook.wsx-pre-push",
                "  wsx install-hooks",
            ]
        );
        sections.push(section(
            b"hook.wsx-pre-push",
            b"local",
            b"file:.git/more",
            HookFile::Other,
        ));
        let steps = conflict_steps(&sections, "wsx install-hooks");
        assert_eq!(
            steps.lines("wsx doctor"),
            [
                "wsx doctor: by hand, take every hook.wsx-pre-push record out of file:.git/more \
                 (local)",
                "  wsx doctor",
            ]
        );
    }

    /// T-13-23: the remote is one shell word of the fetch command, and a name
    /// that cannot be one, or that git would read as an option, gives none.
    #[test]
    fn the_fetch_command_quotes_the_remote() {
        let rows: [(Option<&[u8]>, Option<&str>); 7] = [
            (Some(b"origin"), Some("git fetch origin")),
            (Some(b"a;b"), Some("git fetch 'a;b'")),
            (Some(b"$(id)"), Some("git fetch '$(id)'")),
            (Some(b"a\x1bb"), None),
            (Some(b"a b"), None),
            (Some(b"--upload-pack=x"), None),
            (None, None),
        ];
        for (remote, command) in rows {
            assert_eq!(fetch_command(remote).as_deref(), command, "{remote:?}");
        }
    }

    /// Both outputs of one finding of each shape and one skipped check. The
    /// report is one no run gives, so that it holds them all; without its
    /// findings, the skipped check alone keeps it from reading as healthy.
    #[test]
    fn each_finding_is_named_in_both_outputs() {
        let record = HookRecord {
            scope: b"global".to_vec(),
            origin: b"file:/home/\x1bme/.gitconfig".to_vec(),
            key: b"hook.wsx-pre-push.command".to_vec(),
            conflict: HookConflict::Foreign,
        };
        let section = |name: &[u8], scope: &[u8], origin: &[u8], file: HookFile| HookSection {
            name: name.to_vec(),
            scope: scope.to_vec(),
            origin: origin.to_vec(),
            file,
        };
        let conflicts = HookConflicts {
            sections: vec![
                section(
                    b"hook.wsx-pre-commit",
                    b"local",
                    b"file:.git/config",
                    HookFile::Own,
                ),
                section(
                    b"hook.wsx-pre-commit",
                    b"worktree",
                    b"file:.git/config.worktree",
                    HookFile::Worktree,
                ),
                section(
                    b"hook.wsx-pre-push",
                    b"global",
                    b"file:/home/a b/;x",
                    HookFile::Other,
                ),
                section(
                    b"hook.wsx-pre-push",
                    b"global",
                    &record.origin,
                    HookFile::Other,
                ),
                section(
                    b"hook.wsx-pre-push",
                    b"worktree",
                    b"file:.git/more",
                    HookFile::Other,
                ),
                section(
                    b"hook.wsx-pre-push",
                    b"command",
                    b"command line:",
                    HookFile::Other,
                ),
            ],
            records: vec![record],
        };
        let mut report = Report {
            version: "2.54.0.vendor.1".to_owned(),
            configured: Some(false),
            registration: Some(RegistrationState::Conflict(conflicts.clone())),
            workspace_branch: Some(b"workspace/dev".to_vec()),
            integration: Some(b"refs/remotes/origin/develop".to_vec()),
            integration_merged: Some(false),
            hooks: Some(HookStatus::NotChecked {
                value: b"/hooks".to_vec(),
                reason: "absolute".to_owned(),
            }),
            findings: vec![
                Finding::GitRequirement {
                    requirement: &RUNTIME_FLOOR,
                    found: "2.54.0.vendor.1".to_owned(),
                },
                Finding::HooksNotInstalled,
                Finding::HooksConflict(conflicts),
                Finding::HookEventOff(event_off(b"local", b"file:.git/config", HookFile::Own)),
                Finding::HookEventOff(HookEventOff {
                    event: "pre-push",
                    key: "hook.pre-push.enabled",
                    ..event_off(b"command", b"command \x1bline:", HookFile::Other)
                }),
                Finding::BaseRefMissing {
                    tried: vec![b"refs/remotes/fork;x/\xff".to_vec()],
                    remote: Some(b"fork;x".to_vec()),
                    detail: "the first line\nthen:\n\tgit fetch 'fork;x'".to_owned(),
                },
                Finding::Divergence(Problem {
                    kind: ProblemKind::StaleOnly,
                    path: b"notes.md".to_vec(),
                    detail: None,
                }),
            ],
            skipped: vec![Skipped {
                check: "divergence",
                blocked_by: "git_runtime",
                reason: "a reason".to_owned(),
            }],
        };
        let (lines, verdict) = human(&report);
        assert_eq!(
            lines,
            [
                "wsx doctor: wsx.sourceBranch is not set; checked the one workspace branch found, \
                 workspace/dev (run wsx init to configure this repository)",
                "wsx doctor: core.hooksPath /hooks is not checked: absolute",
                "wsx doctor: Git 2.55 or newer is required for every Git-backed command; found \
                 2.54.0.vendor.1",
                "wsx doctor: hook.wsx-pre-commit and hook.wsx-pre-push are not registered; run \
                 wsx install-hooks",
                "wsx doctor: records under wsx's reserved hook names are not its registration:",
                "wsx doctor: hook.wsx-pre-push.command (global, \"file:/home/\\033me/.gitconfig\"): not one of \
                 wsx's records under its reserved name",
                "wsx doctor: to let wsx own the names, do these in order: what a line below says to \
                 do by hand, then the indented commands, after which wsx doctor gives any further \
                 steps; to keep a hook of your own, first rename its section with git config \
                 --rename-section:",
                "wsx doctor: by hand, take every hook.wsx-pre-push record out of \
                 \"file:/home/\\033me/.gitconfig\" (global)",
                "wsx doctor: by hand, take every hook.wsx-pre-push record out of file:.git/more \
                 (worktree)",
                "wsx doctor: by hand, take every hook.wsx-pre-push record out of command line: \
                 (command)",
                "  wsx doctor",
                "wsx doctor: Git runs no pre-commit hook here, so wsx's does not run: \
                 hook.pre-commit.enabled is off (local, file:.git/config); to turn the event on, \
                 run git config --local --replace-all hook.pre-commit.enabled true, then wsx \
                 doctor again",
                "wsx doctor: Git runs no pre-push hook here, so wsx's does not run: \
                 hook.pre-push.enabled is off (command, \"command \\033line:\"); to turn the event \
                 on, set it to true or take it out there by hand, then run wsx doctor again",
                "wsx doctor: the first line",
                "then:",
                "  git fetch 'fork;x'",
                "wsx doctor: workspace/dev has not merged refs/remotes/origin/develop; run wsx sync \
                 first, since a difference below may be a change on refs/remotes/origin/develop \
                 rather than on workspace/dev",
                "wsx doctor: stale declaration: only notes.md, but refs/remotes/origin/develop \
                 carries it",
                "wsx doctor: divergence was not checked: a reason",
            ]
        );
        assert_eq!(verdict, "wsx doctor: 7 problems, 1 check skipped");
        assert_eq!(
            parsed(&report),
            serde_json::json!({
                "configured": false,
                "git": {"version": "2.54.0.vendor.1"},
                "registration": "conflict",
                "hooks": {"path": "/hooks", "checked": false, "reason": "absolute"},
                "problems": [
                    {
                        "kind": "git_runtime",
                        "found": "2.54.0.vendor.1",
                        "required": "2.55",
                        "affects": "every Git-backed command",
                    },
                    {"kind": "hooks_not_installed", "fix": "wsx install-hooks"},
                    {
                        "kind": "hooks_conflict",
                        "records": [{
                            "key": "hook.wsx-pre-push.command",
                            "scope": "global",
                            "origin": "file:/home/\u{1b}me/.gitconfig",
                            "conflict": "foreign",
                        }],
                    },
                    {
                        "kind": "hook_event_disabled",
                        "event": "pre-commit",
                        "key": "hook.pre-commit.enabled",
                        "scope": "local",
                        "origin": "file:.git/config",
                        "fix": "git config --local --replace-all hook.pre-commit.enabled true",
                    },
                    {
                        "kind": "hook_event_disabled",
                        "event": "pre-push",
                        "key": "hook.pre-push.enabled",
                        "scope": "command",
                        "origin": "command \u{1b}line:",
                        "fix": null,
                    },
                    {
                        "kind": "base_ref_missing",
                        "tried": [{"hex": "726566732f72656d6f7465732f666f726b3b782fff"}],
                        "remote": "fork;x",
                        "fix": "git fetch 'fork;x'",
                        "detail": "the first line\nthen:\n\tgit fetch 'fork;x'",
                    },
                    {"kind": "stale_only", "path": "notes.md", "detail": null},
                ],
                "skipped": [
                    {"check": "divergence", "blocked_by": "git_runtime", "reason": "a reason"},
                ],
            })
        );

        report.findings.clear();
        assert!(!report.healthy());
        assert_eq!(human(&report).1, "wsx doctor: 0 problems, 1 check skipped");
    }
}
