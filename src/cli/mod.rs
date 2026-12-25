//! The command line: parses argv against the command table, runs the
//! command, renders its output and errors, and turns the result into the
//! exit code (D-06, `docs/exit-codes.md`).
//!
//! Grammar: `wsx --version`, alone, or `wsx <name> <flags> <operands>
//! [--json]` for a name in `commands::COMMANDS`: `--json` and each of the
//! command's own flags at most once, anywhere after the name, except the
//! value flags the command's spec marks repeatable, kept in argv order. Value flags
//! consume the next argument. Other arguments are operands in order, with every required operand
//! present and any optional operand last. Anything else is a usage error, exit 2: the problem
//! and the usage lines on stderr, and nothing on stdout, unless the first
//! argument names a command and `--json` is among the arguments after it,
//! when stdout carries that command's failure object (D-08). wsx never
//! prompts; only pre-push reads stdin, and only once the repository is
//! configured. Two commands are git hooks: pre-push and pre-commit;
//! `install-hooks` registers both in the repository's config.
//!
//! `Sinks` decides where each line goes: diagnostics to stderr, the verdict
//! to stdout, or to stderr with `--json`, and the JSON object to stdout,
//! once, last. Status's result is its report, so the whole report goes where
//! another command's verdict does (D-21).

pub mod commands;

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

use crate::check::{self, report};
use crate::cut;
use crate::doctor;
use crate::exit::{self, ExitClass};
use crate::git::{self, Git, HOOK_NAMES, Repo};
use crate::guard;
use crate::init;
use crate::json::Value;
use crate::model;
use crate::status;
use crate::sync;
use crate::worktree;

use commands::{
    ACCEPT_EXISTING_MANIFEST_FLAG, ALLOW_DIRTY_FLAG, ALLOW_INCOMPLETE_FLAG, APPLY_FLAG,
    BASE_REF_FLAG, BASE_REMOTE_FLAG, COMMANDS, CommandId, CommandSpec, DRY_RUN_FLAG, FORCE_FLAG,
    MANIFEST_FLAG, MODIFIED_FLAG, NO_SYNC_FLAG, ONLY_FLAG, PRESET_FLAG, PUSH_REMOTE_FLAG,
    SCOPE_FLAG, UNINSTALL_FLAG, WORKSPACE_FLAG,
};

/// The flag that asks for the JSON object on stdout.
const JSON_FLAG: &str = "--json";

/// Runs wsx with `args`, the arguments after the program name.
pub fn run(args: Vec<OsString>) -> ExitCode {
    match parse(&args) {
        Ok(Parsed::Version) => {
            match stdout_line("the version", &format!("wsx {}", env!("CARGO_PKG_VERSION"))) {
                Ok(()) => ExitCode::SUCCESS,
                Err(code) => code,
            }
        }
        Ok(Parsed::Command {
            spec,
            json,
            flags,
            values,
            operands,
        }) => {
            let sinks = Sinks { json };
            match (spec.id, operands.as_slice()) {
                (CommandId::Check, _) => run_check(spec, &sinks),
                (CommandId::Status, _) => run_status(spec, &sinks),
                (CommandId::Doctor, _) => run_doctor(spec, &sinks),
                (CommandId::PreCommit, _) => run_pre_commit(spec, &sinks),
                (CommandId::InstallHooks, _) => {
                    let change = if flags.contains(&UNINSTALL_FLAG) {
                        git::HookChange::Uninstall
                    } else {
                        git::HookChange::Install
                    };
                    run_install_hooks(spec, &sinks, change)
                }
                (CommandId::PrePush, [remote, url]) => run_pre_push(spec, &sinks, remote, url),
                (CommandId::Sync, _) => run_sync(spec, &sinks),
                (CommandId::New, [branch]) => {
                    run_new(spec, &sinks, branch, !flags.contains(&NO_SYNC_FLAG))
                }
                (CommandId::Update, [branch]) => run_update(spec, &sinks, branch),
                (CommandId::Land, [branch]) => run_land(spec, &sinks, branch),
                (CommandId::Rm, [branch]) => {
                    run_rm(spec, &sinks, branch, flags.contains(&FORCE_FLAG))
                }
                (CommandId::Cut, [] | [_]) => {
                    let value = |wanted: &str| {
                        values.iter().find_map(|(flag, value)| {
                            (*flag == wanted).then_some(value.as_os_str())
                        })
                    };
                    run_cut(
                        spec,
                        &sinks,
                        CutArgs {
                            branch: operands.first().map(OsString::as_os_str),
                            allow_dirty: flags.contains(&ALLOW_DIRTY_FLAG),
                            force: flags.contains(&FORCE_FLAG),
                            scope: value(SCOPE_FLAG),
                            allow_incomplete: value(ALLOW_INCOMPLETE_FLAG),
                        },
                    )
                }
                (CommandId::Init, []) => {
                    let mode = InitMode {
                        dry_run: flags.contains(&DRY_RUN_FLAG),
                        apply: flags.contains(&APPLY_FLAG),
                        accept_existing_manifest: flags.contains(&ACCEPT_EXISTING_MANIFEST_FLAG),
                    };
                    run_init(spec, &sinks, &values, mode)
                }
                // parse() refuses any other count, so this is that refusal.
                (
                    CommandId::PrePush
                    | CommandId::New
                    | CommandId::Update
                    | CommandId::Land
                    | CommandId::Rm
                    | CommandId::Cut
                    | CommandId::Init,
                    _,
                ) => usage_error(&Usage {
                    problem: operand_count_problem(spec, operands.len()),
                    json_for: json.then_some(spec),
                }),
            }
        }
        Err(usage) => usage_error(&usage),
    }
}

/// What argv asks for.
enum Parsed {
    /// `wsx --version`.
    Version,
    /// A command from the table, with or without `--json`, the flags of
    /// its own given, and its operands in order.
    Command {
        spec: &'static CommandSpec,
        json: bool,
        flags: Vec<&'static str>,
        values: Vec<(&'static str, OsString)>,
        operands: Vec<OsString>,
    },
}

/// Why argv is not accepted.
struct Usage {
    /// The problem, for the message.
    problem: String,
    /// The command whose failure object stdout carries: set when the first
    /// argument names a command and `--json` follows it.
    json_for: Option<&'static CommandSpec>,
}

/// `arg` for a usage message, C-quoted so no control byte reaches the
/// terminal raw; C-quoting leaves only ASCII, so nothing is lost.
fn shown(arg: &OsStr) -> String {
    String::from_utf8_lossy(&git::c_quote(arg.as_encoded_bytes())).into_owned()
}

/// Parses `args` per the grammar, or says why they are not accepted.
fn parse(args: &[OsString]) -> Result<Parsed, Usage> {
    let plain = |problem: String| Usage {
        problem,
        json_for: None,
    };
    let Some((first, rest)) = args.split_first() else {
        return Err(plain("no command given".to_owned()));
    };
    if first == "--version" && rest.is_empty() {
        return Ok(Parsed::Version);
    }
    let spec = COMMANDS
        .iter()
        .find(|spec| first == spec.name)
        .ok_or_else(|| plain(format!("unknown command {}", shown(first))))?;
    let json = rest.iter().any(|arg| arg == JSON_FLAG);
    let refused = |problem: String| Usage {
        problem,
        json_for: json.then_some(spec),
    };
    let mut seen = false;
    let mut flags: Vec<&'static str> = Vec::new();
    let mut values = Vec::new();
    let mut operands = Vec::new();
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        if arg == JSON_FLAG {
            if seen {
                return Err(refused(format!("{JSON_FLAG} is given more than once")));
            }
            seen = true;
        } else if let Some(flag) = spec.flags.iter().find(|flag| arg == **flag) {
            if flags.contains(flag) {
                return Err(refused(format!("{flag} is given more than once")));
            }
            flags.push(flag);
        } else if let Some(&(flag, _)) = spec.value_flags.iter().find(|(flag, _)| {
            arg.as_bytes().split(|byte| *byte == b'=').next() == Some(flag.as_bytes())
        }) {
            if arg != flag {
                return Err(refused(format!("unknown flag {}", shown(arg))));
            }
            if !spec.repeatable.contains(&flag) && values.iter().any(|(seen, _)| *seen == flag) {
                return Err(refused(format!("{flag} is given more than once")));
            }
            let value = rest
                .next()
                .filter(|value| !value.as_bytes().starts_with(b"-"))
                .ok_or_else(|| refused(format!("{flag} takes a value")))?;
            values.push((flag, value.clone()));
        } else if spec.operands.is_empty() && spec.optional_operand.is_none() {
            return Err(refused(format!(
                "{} takes no argument but {JSON_FLAG}, got {}",
                spec.name,
                shown(arg)
            )));
        } else {
            operands.push(arg.clone());
        }
    }
    let required = spec.operands.len();
    let maximum = required + usize::from(spec.optional_operand.is_some());
    if !(required..=maximum).contains(&operands.len()) {
        return Err(refused(operand_count_problem(spec, operands.len())));
    }
    Ok(Parsed::Command {
        spec,
        json,
        flags,
        values,
        operands,
    })
}

/// `spec`'s value flags followed by its boolean flags, as usage writes them;
/// a repeatable flag is followed by `...`.
fn flag_names(spec: &CommandSpec) -> String {
    spec.value_flags
        .iter()
        .map(|(flag, value)| {
            let more = if spec.repeatable.contains(flag) {
                "..."
            } else {
                ""
            };
            format!(" [{flag} <{value}>]{more}")
        })
        .chain(spec.flags.iter().map(|flag| format!(" [{flag}]")))
        .collect()
}

/// `spec`'s required operands followed by its optional operand, if any.
fn operand_names(spec: &CommandSpec) -> String {
    spec.operands
        .iter()
        .map(|operand| format!(" <{operand}>"))
        .chain(
            spec.optional_operand
                .map(|operand| format!(" [<{operand}>]")),
        )
        .collect()
}

/// The problem of a run of `spec`, a command with operands, given `count`
/// of them.
fn operand_count_problem(spec: &CommandSpec, count: usize) -> String {
    let noun = if count == 1 { "argument" } else { "arguments" };
    format!(
        "{} takes{} besides {JSON_FLAG}, got {count} {noun}",
        spec.name,
        operand_names(spec)
    )
}

/// Reports `usage`: the problem and the usage lines on stderr, then, when
/// `--json` was asked for after a command, its failure object; exit 2.
fn usage_error(usage: &Usage) -> ExitCode {
    stderr_line(&format!("wsx: {}", usage.problem));
    stderr_line("usage: wsx --version");
    for spec in COMMANDS {
        stderr_line(&format!(
            "usage: wsx {}{}{} [{JSON_FLAG}]",
            spec.name,
            flag_names(spec),
            operand_names(spec)
        ));
    }
    let class = ExitClass::Usage;
    match usage.json_for {
        Some(spec) => Sinks { json: true }.finish(class, || {
            failure(spec, "usage", usage.problem.clone(), class)
        }),
        None => ExitCode::from(class.code()),
    }
}

/// Writes `line` and a newline to stdout in one write and flushes it. A
/// failed write, such as to a closed pipe, is reported on stderr naming
/// `what` was written, and is the exit code of the operating-system failure
/// it is, never a panic.
fn stdout_line(what: &str, line: &str) -> Result<(), ExitCode> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(format!("{line}\n").as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|err| {
            stderr_line(&format!("wsx: cannot write {what} to stdout: {err}"));
            ExitCode::from(ExitClass::GitFailed.code())
        })
}

/// Writes `line` and a newline to stderr. A failed write is dropped, never a
/// panic: stderr is where it would be reported, and the exit code still
/// says how the run ended.
fn stderr_line(line: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}

/// Where each line of a run goes (D-08).
struct Sinks {
    /// Whether the run prints its JSON object.
    json: bool,
}

impl Sinks {
    /// A diagnostic line: stderr.
    fn diagnostic(&self, line: &str) {
        stderr_line(line);
    }

    /// The verdict line: stdout, or stderr when stdout carries the object.
    /// A failed write to stdout is the exit code `stdout_line` gives.
    fn verdict(&self, line: &str) -> Result<(), ExitCode> {
        if self.json {
            stderr_line(line);
            Ok(())
        } else {
            stdout_line("the verdict", line)
        }
    }

    /// The lines of a command whose result is its report (D-21): stdout, in
    /// one write, or stderr when stdout carries the object. A failed write to
    /// stdout is the exit code `stdout_line` gives.
    fn report(&self, lines: &[String]) -> Result<(), ExitCode> {
        if self.json {
            for line in lines {
                stderr_line(line);
            }
            Ok(())
        } else {
            stdout_line("the report", &lines.join("\n"))
        }
    }

    /// Ends the run as `class`; with `--json`, first writes `object`'s
    /// rendering and a newline to stdout in one write. A failed write is
    /// reported on stderr and exits as the operating-system failure it is.
    fn finish(&self, class: ExitClass, object: impl FnOnce() -> Value) -> ExitCode {
        if self.json
            && let Err(code) = stdout_line("the JSON object", &object().render())
        {
            return code;
        }
        ExitCode::from(class.code())
    }
}

/// The object every `--json` run prints: the command's name and schema
/// version from its `COMMANDS` entry, then `payload`.
fn envelope(spec: &CommandSpec, payload: Vec<(&'static str, Value)>) -> Value {
    let mut members = vec![
        ("command", Value::Str(spec.name.to_owned())),
        ("schema_version", Value::Int(i64::from(spec.schema_version))),
    ];
    members.extend(payload);
    Value::Object(members)
}

/// `spec`'s failure object: `error` with the error's `kind`, its `message`
/// and the exit code of `class`.
fn failure(spec: &CommandSpec, kind: &str, message: String, class: ExitClass) -> Value {
    envelope(
        spec,
        vec![(
            "error",
            Value::Object(vec![
                ("kind", Value::Str(kind.to_owned())),
                ("message", Value::Str(message)),
                ("exit_code", Value::Int(i64::from(class.code()))),
            ]),
        )],
    )
}

/// Runs `wsx check` in the current directory's repository: diagnostics and
/// errors to stderr, the verdict through `sinks`, then the object with
/// `--json`; exits with the outcome's class.
fn run_check(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match check_here() {
        Ok(report) => {
            let human = report::human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Err(code) = sinks.verdict(&human.verdict) {
                return code;
            }
            let class = if report.problems.is_empty() {
                ExitClass::Success
            } else {
                ExitClass::Problems
            };
            sinks.finish(class, || envelope(spec, report::json(&report)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// The check's report for the repository containing the current directory.
fn check_here() -> Result<check::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    check::run(&repo, &git)
}

/// Runs `wsx status` in the current directory's repository: the report
/// through `sinks`, errors to stderr, then the object with `--json`. A run
/// that could report exits 0, divergence included (D-04); otherwise the exit
/// is the error's class.
fn run_status(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match status_here() {
        Ok(report) => {
            if let Err(code) = sinks.report(&status::report::human(&report)) {
                return code;
            }
            sinks.finish(ExitClass::Success, || {
                envelope(spec, status::report::json(&report))
            })
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// Status's report for the repository containing the current directory.
fn status_here() -> Result<status::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    status::run(&repo, &git)
}

/// Runs `wsx doctor` in the current directory's repository: the findings,
/// the skipped checks and errors to stderr, the verdict through `sinks`, then
/// the object with `--json`. The exit is 0 only for a healthy report (D-10,
/// D-16), which the verdict calls healthy unless the repository is not
/// configured (D-34); an error that stopped the
/// diagnosis keeps its class (D-15).
fn run_doctor(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match doctor_here() {
        Ok(report) => {
            let (lines, verdict) = doctor::report::human(&report);
            for line in &lines {
                sinks.diagnostic(line);
            }
            if let Err(code) = sinks.verdict(&verdict) {
                return code;
            }
            let class = if report.healthy() {
                ExitClass::Success
            } else {
                ExitClass::Problems
            };
            sinks.finish(class, || envelope(spec, doctor::report::json(&report)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// Doctor's report for the repository containing the current directory.
fn doctor_here() -> Result<doctor::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    doctor::run(&repo, &git)
}

/// Runs `wsx sync` in the current directory's repository: diagnostics and
/// errors to stderr, the verdict through `sinks`, then the object with
/// `--json`; exits 1 when sync refused, 0 when it merged or found the
/// workspace branch up to date, and the error's class when it could not run.
fn run_sync(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match sync_here() {
        Ok(report) => {
            let human = sync::report::human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            let class = if report.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || envelope(spec, sync::report::json(&report)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// Sync's report for the repository containing the current directory.
fn sync_here() -> Result<sync::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    sync::run(&repo, &git)
}

/// Runs `wsx new [--no-sync] <branch>` in the current directory's
/// repository: diagnostics and errors to stderr, the verdict through
/// `sinks`, then the object with `--json`; exits 1 when new refused, 0 when
/// the branch and its worktree were made, and the error's class when new
/// could not run. A `branch` git would refuse as a branch name
/// (`git::is_branch_name`: the empty name, `@{-1}`, `HEAD`, a leading `-`)
/// is a usage error before any repository read (D-28).
fn run_new(spec: &'static CommandSpec, sinks: &Sinks, branch: &OsStr, sync: bool) -> ExitCode {
    if !git::is_branch_name(branch.as_bytes()) {
        return usage_error(&Usage {
            problem: format!(
                "{} takes a branch name git accepts, got '{}'",
                spec.name,
                shown(branch)
            ),
            json_for: sinks.json.then_some(spec),
        });
    }
    match new_here(branch.as_bytes(), sync) {
        Ok(report) => {
            let human = worktree::report::new_human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            let class = if report.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || {
                envelope(spec, worktree::report::new_json(&report))
            })
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// New's report for `branch` in the repository containing the current
/// directory, syncing first when `sync` is set.
fn new_here(branch: &[u8], sync: bool) -> Result<worktree::new::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    worktree::new::run(&repo, &git, branch, sync)
}

/// Runs `wsx update <branch>` in the current directory's repository:
/// diagnostics and errors to stderr, the verdict through `sinks`, then the
/// object with `--json`; exits 1 when update refused, 0 when it brought the
/// branch up to date, and the error's class when it could not run. A
/// `branch` git would refuse as a branch name (`git::is_branch_name`) is a
/// usage error before any repository read, as for `wsx new`.
fn run_update(spec: &'static CommandSpec, sinks: &Sinks, branch: &OsStr) -> ExitCode {
    if !git::is_branch_name(branch.as_bytes()) {
        return usage_error(&Usage {
            problem: format!(
                "{} takes a branch name git accepts, got '{}'",
                spec.name,
                shown(branch)
            ),
            json_for: sinks.json.then_some(spec),
        });
    }
    match update_here(branch.as_bytes()) {
        Ok(report) => {
            let human = worktree::report::update_human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            let class = if report.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || {
                envelope(spec, worktree::report::update_json(&report))
            })
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// Update's report for `branch` in the repository containing the current
/// directory.
fn update_here(branch: &[u8]) -> Result<worktree::update::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    worktree::update::run(&repo, &git, branch)
}

/// The operand and flags of one `wsx cut` run, as parsed.
struct CutArgs<'a> {
    branch: Option<&'a OsStr>,
    allow_dirty: bool,
    force: bool,
    scope: Option<&'a OsStr>,
    allow_incomplete: Option<&'a OsStr>,
}

/// Validate the name before discovering the repository, then route the
/// cut verdict and refusals through the command's usual output sinks.
fn run_cut(spec: &'static CommandSpec, sinks: &Sinks, args: CutArgs<'_>) -> ExitCode {
    let CutArgs {
        branch,
        allow_dirty,
        force,
        scope,
        allow_incomplete,
    } = args;
    if let Some(scope) = scope
        && (scope.is_empty()
            || scope
                .as_bytes()
                .iter()
                .any(|byte| byte.is_ascii_control() || matches!(byte, b'(' | b')')))
    {
        return usage_error(&Usage {
            problem: format!("invalid scope '{}'", shown(scope)),
            json_for: sinks.json.then_some(spec),
        });
    }
    // D-06: a reason must say something. One starting with `-` is already
    // refused by the parser, which takes it for a flag. Whitespace means
    // Unicode whitespace; a reason that is not UTF-8 falls back to its bytes,
    // where ASCII whitespace and vertical tab count as blank.
    if let Some(reason) = allow_incomplete
        && match reason.to_str() {
            Some(text) => text.chars().all(char::is_whitespace),
            None => reason
                .as_bytes()
                .iter()
                .all(|byte| byte.is_ascii_whitespace() || *byte == b'\x0b'),
        }
    {
        return usage_error(&Usage {
            problem: format!("invalid {ALLOW_INCOMPLETE_FLAG} reason '{}'", shown(reason)),
            json_for: sinks.json.then_some(spec),
        });
    }
    if let Some(branch) = branch
        && !git::is_branch_name(branch.as_bytes())
    {
        return usage_error(&Usage {
            problem: format!(
                "{} takes a branch name git accepts, got '{}'",
                spec.name,
                shown(branch)
            ),
            json_for: sinks.json.then_some(spec),
        });
    }
    match cut_here(cut::Request {
        pr_branch: branch.map(|branch| branch.as_bytes().to_vec()),
        allow_dirty,
        scope: scope.map(|scope| scope.as_bytes().to_vec()),
        force,
        allow_incomplete: allow_incomplete.map(|reason| reason.as_bytes().to_vec()),
        now: std::time::SystemTime::now(),
    }) {
        Ok(Ok(report)) => {
            let human = cut::report::human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            let class = if report.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || envelope(spec, cut::report::json(&report)))
        }
        Ok(Err(cut::UsageProblem(problem))) => usage_error(&Usage {
            problem,
            json_for: sinks.json.then_some(spec),
        }),
        Err(err) => {
            let message = err.to_string();
            let diagnostic = match &err {
                model::Error::Git(_) => cut::report::safe_diagnostic(&message),
                _ => message.clone(),
            };
            sinks.diagnostic(&format!("wsx {}: {diagnostic}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, message, classified.class)
            })
        }
    }
}

/// Runs `wsx init`'s preview in the current directory's repository with the
/// value flags `values`, in argv order: diagnostics and errors to stderr, the
/// verdict through `sinks`, then the object with `--json`; exits 1 when the
/// preview is not ready or refuses, 0 otherwise, and the error's class when
/// it could not run. A `--workspace` or `--base-ref` value git would refuse
/// as a branch name, a `--preset` name that is unknown or given twice,
/// `--manifest` beside a declaration flag and a `--manifest` file that
/// cannot be read are usage errors before any repository read; the file is
/// read here, whole, and nothing ever opens an editor or prompts (D-10).
/// `--apply` with `--dry-run` is a usage error before any repository read
/// (D-01); `--apply` alone writes (`init::apply`).
/// `--accept-existing-manifest` beside a declaration flag is a usage error
/// before any repository read too (D-31): it accepts the tip's manifest,
/// while declarations are compared with it.
fn run_init(
    spec: &'static CommandSpec,
    sinks: &Sinks,
    values: &[(&'static str, OsString)],
    mode: InitMode,
) -> ExitCode {
    if mode.apply && mode.dry_run {
        return usage_error(&Usage {
            problem: format!("{APPLY_FLAG} cannot be combined with {DRY_RUN_FLAG}"),
            json_for: sinks.json.then_some(spec),
        });
    }
    if mode.accept_existing_manifest
        && let Some((other, _)) = values.iter().find(|(flag, _)| {
            matches!(
                *flag,
                ONLY_FLAG | MODIFIED_FLAG | PRESET_FLAG | MANIFEST_FLAG
            )
        })
    {
        return usage_error(&Usage {
            problem: format!("{ACCEPT_EXISTING_MANIFEST_FLAG} cannot be combined with {other}"),
            json_for: sinks.json.then_some(spec),
        });
    }
    let mut request = init::Request {
        dry_run: mode.dry_run,
        apply: mode.apply,
        accept_existing_manifest: mode.accept_existing_manifest,
        ..init::Request::default()
    };
    for (flag, value) in values {
        let bytes = value.as_bytes().to_vec();
        if matches!(*flag, WORKSPACE_FLAG | BASE_REF_FLAG) && !git::is_branch_name(&bytes) {
            return usage_error(&Usage {
                problem: format!(
                    "{flag} takes a branch name git accepts, got '{}'",
                    shown(value)
                ),
                json_for: sinks.json.then_some(spec),
            });
        }
        if *flag == PRESET_FLAG {
            let preset = value.to_str().and_then(init::presets::Preset::parse);
            let problem = match preset {
                None => Some(format!(
                    "unknown preset {}; presets: {}",
                    shown(value),
                    init::presets::PRESETS
                        .map(init::presets::Preset::name)
                        .join(", ")
                )),
                Some(preset) if request.presets.contains(&preset) => Some(format!(
                    "{PRESET_FLAG} {} is given more than once",
                    preset.name()
                )),
                Some(preset) => {
                    request.presets.push(preset);
                    None
                }
            };
            if let Some(problem) = problem {
                return usage_error(&Usage {
                    problem,
                    json_for: sinks.json.then_some(spec),
                });
            }
        }
        let overrides = &mut request.overrides;
        match *flag {
            WORKSPACE_FLAG => overrides.workspace_branch = Some(bytes.clone()),
            BASE_REF_FLAG => overrides.base_ref = Some(bytes.clone()),
            BASE_REMOTE_FLAG => overrides.base_remote = Some(bytes.clone()),
            PUSH_REMOTE_FLAG => overrides.push_remote = Some(bytes.clone()),
            ONLY_FLAG => request.declarations.only.push(bytes.clone()),
            MODIFIED_FLAG => request.declarations.modified.push(bytes.clone()),
            _ => {}
        }
        request.flags.push((flag, bytes));
    }
    if let Some((_, path)) = values.iter().find(|(flag, _)| *flag == MANIFEST_FLAG) {
        let declared = values
            .iter()
            .find(|(flag, _)| matches!(*flag, ONLY_FLAG | MODIFIED_FLAG | PRESET_FLAG));
        let read = match declared {
            Some((other, _)) => Err(format!("{MANIFEST_FLAG} cannot be combined with {other}")),
            None => std::fs::read(path).map_err(|err| {
                format!(
                    "cannot read the {MANIFEST_FLAG} file {}: {err}",
                    shown(path)
                )
            }),
        };
        match read {
            Ok(bytes) => request.manifest = Some((std::path::PathBuf::from(path), bytes)),
            Err(problem) => {
                return usage_error(&Usage {
                    problem,
                    json_for: sinks.json.then_some(spec),
                });
            }
        }
    }
    match init_here(request) {
        Ok(Ok(report)) => {
            let human = init::report::human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Err(code) = sinks.verdict(&human.verdict) {
                return code;
            }
            let class = if report.blocks() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || envelope(spec, init::report::json(&report)))
        }
        Ok(Err(init::UsageProblem(problem))) => usage_error(&Usage {
            problem,
            json_for: sinks.json.then_some(spec),
        }),
        Err(err) => {
            // init names its own flag for the workspace branch; the model's
            // text, which other commands print, names the config key.
            let message = match &err {
                model::Error::WorkspaceCandidates { candidates } => {
                    init::candidates_message(candidates)
                }
                model::Error::Git(git::Error::SymbolicRef { name, target, .. }) => format!(
                    "workspace ref {} is symbolic to {}; choose a direct branch with {WORKSPACE_FLAG} or make the workspace ref a direct branch",
                    shown(OsStr::from_bytes(name)),
                    shown(OsStr::from_bytes(target))
                ),
                model::Error::KeyEmpty { key } => values
                    .iter()
                    .find_map(|(flag, value)| {
                        (value.is_empty()
                            && matches!(
                                (*key, *flag),
                                (model::BASE_REMOTE, BASE_REMOTE_FLAG)
                                    | (model::PUSH_REMOTE, PUSH_REMOTE_FLAG)
                            ))
                        .then(|| format!("{flag} requires a nonempty remote name"))
                    })
                    .unwrap_or_else(|| err.to_string()),
                _ => err.to_string(),
            };
            let diagnostic = match &err {
                model::Error::Git(_) => cut::report::safe_diagnostic(&message),
                _ => message.clone(),
            };
            sinks.diagnostic(&format!("wsx {}: {diagnostic}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, message, classified.class)
            })
        }
    }
}

/// The boolean flags of `wsx init`: the two that choose between a preview
/// and a write, and the acceptance of an existing manifest (D-31).
#[derive(Clone, Copy, Debug)]
struct InitMode {
    /// Whether `--dry-run` was given.
    dry_run: bool,
    /// Whether `--apply` was given.
    apply: bool,
    /// Whether `--accept-existing-manifest` was given.
    accept_existing_manifest: bool,
}

fn init_here(
    request: init::Request,
) -> Result<Result<init::Report, init::UsageProblem>, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    init::run(&repo, &git, &cwd, request)
}

fn cut_here(request: cut::Request) -> Result<Result<cut::Report, cut::UsageProblem>, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    cut::run(&repo, &git, request)
}

/// Runs `wsx land <branch>` in the current directory's repository:
/// diagnostics and errors to stderr, the verdict through `sinks`, then the
/// object with `--json`; exits 1 when land refused, 0 when the workspace
/// branch holds the branch, and the error's class when it could not run.
/// A `branch` git would refuse as a branch name (`git::is_branch_name`) is
/// a usage error before any repository read, as for `wsx update`.
fn run_land(spec: &'static CommandSpec, sinks: &Sinks, branch: &OsStr) -> ExitCode {
    if !git::is_branch_name(branch.as_bytes()) {
        return usage_error(&Usage {
            problem: format!(
                "{} takes a branch name git accepts, got '{}'",
                spec.name,
                shown(branch)
            ),
            json_for: sinks.json.then_some(spec),
        });
    }
    match land_here(branch.as_bytes()) {
        Ok(report) => {
            let human = worktree::report::land_human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            let class = if report.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || {
                envelope(spec, worktree::report::land_json(&report))
            })
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// Land's report for `branch` in the repository containing the current
/// directory.
fn land_here(branch: &[u8]) -> Result<worktree::land::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    worktree::land::run(&repo, &git, branch)
}

/// Runs `wsx rm [--force] <branch>` in the current directory's
/// repository: diagnostics and errors to stderr, the verdict through
/// `sinks`, then the object with `--json`; exits 1 when rm refused, 0 when
/// it removed the branch, and the error's class when it could not run. A
/// `branch` git would refuse as a branch name (`git::is_branch_name`) is a
/// usage error before any repository read, as for `wsx land`.
fn run_rm(spec: &'static CommandSpec, sinks: &Sinks, branch: &OsStr, force: bool) -> ExitCode {
    if !git::is_branch_name(branch.as_bytes()) {
        return usage_error(&Usage {
            problem: format!(
                "{} takes a branch name git accepts, got '{}'",
                spec.name,
                shown(branch)
            ),
            json_for: sinks.json.then_some(spec),
        });
    }
    match rm_here(branch.as_bytes(), force) {
        Ok(report) => {
            let human = worktree::report::rm_human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            let class = if report.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || envelope(spec, worktree::report::rm_json(&report)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// Rm's report for `branch` in the repository containing the current
/// directory.
fn rm_here(branch: &[u8], force: bool) -> Result<worktree::rm::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    worktree::rm::run(&repo, &git, branch, force)
}

/// `dir` made canonical; a failure is `git::Error::Io`.
fn canonical(dir: &std::path::Path) -> Result<std::path::PathBuf, git::Error> {
    dir.canonicalize().map_err(|source| git::Error::Io {
        what: format!("canonicalize {}", dir.display()),
        source,
    })
}

/// The guard's outcome when `Repo::discover` refused in `cwd` (D-04): no
/// model exists, so `wsx.sourceBranch` in the repository's own config alone
/// says whether wsx manages it. Unset, the repository is not configured and
/// the push goes on; set, the push is refused with `discover`; a read that
/// cannot answer refuses with its own error after printing `discover`, so a
/// failed read is never taken for unconfigured. The child keeps the hook's
/// environment (`GIT_DIR` and the rest) and runs in the current directory,
/// where git runs the hook, so it answers for the repository being pushed
/// from. Every discover error takes this path alike: no arm names a
/// `git::Error` variant, so a refusal no push can trigger here (a foreign
/// owner, a ceiling, a timeout) is treated as the ones a push can.
fn discover_refused(
    sinks: &Sinks,
    cwd: &std::path::Path,
    discover: git::Error,
) -> Result<guard::Outcome, model::Error> {
    let configured = canonical(cwd).and_then(|own| {
        Git::new(std::env::vars_os().collect())
            .with_own_worktree(own.clone())
            .local_config_is_set(&own, model::SOURCE_BRANCH)
    });
    match configured {
        Ok(false) => Ok(guard::Outcome::NotConfigured),
        Ok(true) => Err(model::Error::Git(discover)),
        Err(read) => {
            sinks.diagnostic(&format!("wsx pre-push: {discover}"));
            Err(model::Error::Git(read))
        }
    }
}

/// Runs `wsx pre-push <remote> <url>` as git's pre-push hook in the current
/// directory's repository, with git's ref lines on stdin: diagnostics and
/// errors to stderr, the verdict through `sinks`, then the object with
/// `--json`; exits 1 when the push is refused, 0 when it may go on, and the
/// error's class when the guard cannot tell. Neither operand is printed or
/// put in the object: the URL can carry credentials.
fn run_pre_push(spec: &CommandSpec, sinks: &Sinks, remote: &OsStr, url: &OsStr) -> ExitCode {
    // Read before the current directory, discovery or stdin: the bypass
    // works whatever state the repository is in (D-03).
    let outcome = if std::env::var_os("WSX_SKIP").is_some_and(|value| value == "1") {
        Ok(guard::Outcome::Skipped)
    } else {
        pre_push_here(sinks, remote, url)
    };
    match outcome {
        Ok(outcome) => {
            let human = guard::report::human(&outcome);
            let class = match &outcome {
                guard::Outcome::Checked(report) if report.refuses() => ExitClass::Problems,
                _ => ExitClass::Success,
            };
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if class != ExitClass::Success {
                sinks.diagnostic(guard::report::BYPASS_HINT);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            sinks.finish(class, || envelope(spec, guard::report::json(&outcome)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            sinks.diagnostic(guard::report::BYPASS_HINT);
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// The guard's outcome for the repository containing the current directory.
/// git names a push to a URL by that URL in both arguments, so the remote
/// reaches the guard only when it differs from the URL (D-09).
fn pre_push_here(
    sinks: &Sinks,
    remote: &OsStr,
    url: &OsStr,
) -> Result<guard::Outcome, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = match Repo::discover(&cwd) {
        Ok(repo) => repo,
        Err(discover) => return discover_refused(sinks, &cwd, discover),
    };
    let git = Git::from_process(&repo);
    let (remote, url) = (remote.as_bytes(), url.as_bytes());
    let remote = (remote != url).then_some(remote);
    guard::run(&repo, &git, remote, url, &mut std::io::stdin().lock())
}

/// Runs `wsx pre-commit` as git's pre-commit hook in the current directory's
/// repository: diagnostics and errors to stderr, the verdict through `sinks`,
/// then the object with `--json`; exits 1 when the commit is refused, 0 when
/// it may go on, and the error's class when the guard cannot tell. git runs
/// it with no argument and the index it is committing as `GIT_INDEX_FILE`,
/// which the guard's children keep.
fn run_pre_commit(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match pre_commit_here() {
        Ok(outcome) => {
            let human = guard::pre_commit::human(&outcome);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Err(code) = sinks.verdict(&human.verdict) {
                return code;
            }
            let class = if outcome.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || envelope(spec, guard::pre_commit::json(&outcome)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// The pre-commit guard's outcome for the repository containing the current
/// directory.
fn pre_commit_here() -> Result<guard::pre_commit::Outcome, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    guard::pre_commit::run(&repo, &git)
}

/// Runs `wsx install-hooks [--uninstall]` for the repository containing the
/// current directory: diagnostics and errors to stderr, the verdict through
/// `sinks`, then the object with `--json`; exits 0 when the registration is
/// in the asked state, 1 when a conflicting record or a held lock refuses
/// the change, and the error's class when it could not run. No config value
/// is printed: a record under a reserved name is named by its key, scope and
/// origin only.
fn run_install_hooks(spec: &CommandSpec, sinks: &Sinks, change: git::HookChange) -> ExitCode {
    match install_hooks_here(change) {
        Ok(registration) => {
            let (diagnostics, verdict) = install_hooks_human(&registration, change);
            for line in &diagnostics {
                sinks.diagnostic(line);
            }
            if let Err(code) = sinks.verdict(&verdict) {
                return code;
            }
            let class = match registration.outcome {
                git::RegistrationOutcome::Conflict(_) | git::RegistrationOutcome::Locked(_) => {
                    ExitClass::Problems
                }
                git::RegistrationOutcome::Installed
                | git::RegistrationOutcome::AlreadyInstalled
                | git::RegistrationOutcome::Uninstalled
                | git::RegistrationOutcome::NotInstalled => ExitClass::Success,
            };
            sinks.finish(class, || {
                envelope(spec, install_hooks_json(&registration, change))
            })
        }
        Err(err) => {
            let err = model::Error::Git(err);
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}

/// The registration change for the repository git finds from the current
/// directory. One snapshot of the process environment drives every child,
/// with the canonical current directory as wsx's own location, so a child
/// keeps the environment git would see there. The first child is git's
/// version check, before any lock or file is created (HOOK-03).
fn install_hooks_here(change: git::HookChange) -> Result<git::Registration, git::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let cwd = canonical(&cwd)?;
    let git = Git::new(std::env::vars_os().collect()).with_own_worktree(cwd.clone());
    git.register_hooks(&cwd, change)
}

/// The installer's diagnostics and verdict for `registration`.
fn install_hooks_human(
    registration: &git::Registration,
    change: git::HookChange,
) -> (Vec<String>, String) {
    let config = shown(registration.config.as_os_str());
    let (action, retry) = match change {
        git::HookChange::Install => ("install", "wsx install-hooks"),
        git::HookChange::Uninstall => ("uninstall", "wsx install-hooks --uninstall"),
    };
    match &registration.outcome {
        git::RegistrationOutcome::Installed => (
            Vec::new(),
            format!("wsx install-hooks: registered {HOOK_NAMES} in {config}"),
        ),
        git::RegistrationOutcome::AlreadyInstalled => (
            Vec::new(),
            format!(
                "wsx install-hooks: {HOOK_NAMES} are already registered in {config}; nothing changed"
            ),
        ),
        git::RegistrationOutcome::Uninstalled => (
            Vec::new(),
            format!("wsx install-hooks: removed {HOOK_NAMES} from {config}"),
        ),
        git::RegistrationOutcome::NotInstalled => (
            Vec::new(),
            format!(
                "wsx install-hooks: {HOOK_NAMES} are not registered in {config}; nothing changed"
            ),
        ),
        git::RegistrationOutcome::Conflict(conflicts) => {
            let records = &conflicts.records;
            let mut diagnostics: Vec<String> = records
                .iter()
                .map(|record| format!("wsx install-hooks: {}", doctor::report::record_line(record)))
                .collect();
            diagnostics.push(format!(
                "wsx install-hooks: wsx owns {HOOK_NAMES} and changes them only when they hold \
                 exactly its four records in {config} or nothing; {}:",
                doctor::report::CONFLICT_ADVICE
            ));
            let steps = doctor::report::conflict_steps(&conflicts.sections, retry);
            diagnostics.extend(steps.into_iter().map(|step| format!("  {step}")));
            (
                diagnostics,
                format!(
                    "wsx install-hooks: refusing to {action}: {} under the reserved hook names",
                    counted_records(records.len())
                ),
            )
        }
        git::RegistrationOutcome::Locked(lock) => (
            vec![format!(
                "wsx install-hooks: {} exists: a Git writer or another WSX installer may be \
                 changing this config. Run {retry} again once it finishes. Before removing a \
                 stale lock, check for active Git writers and WSX installers in this repository.",
                shown(lock.as_os_str())
            )],
            format!("wsx install-hooks: refusing to {action}: the config is locked"),
        ),
    }
}

/// `count` records, plural unless 1.
fn counted_records(count: usize) -> String {
    if count == 1 {
        "1 conflicting record".to_owned()
    } else {
        format!("{count} conflicting records")
    }
}

/// The installer's payload for the JSON object: the outcome, the action
/// asked for, the config judged and, for a refusal, why.
fn install_hooks_json(
    registration: &git::Registration,
    change: git::HookChange,
) -> Vec<(&'static str, Value)> {
    let action = match change {
        git::HookChange::Install => "install",
        git::HookChange::Uninstall => "uninstall",
    };
    let outcome = match registration.outcome {
        git::RegistrationOutcome::Installed => "installed",
        git::RegistrationOutcome::AlreadyInstalled => "already_installed",
        git::RegistrationOutcome::Uninstalled => "uninstalled",
        git::RegistrationOutcome::NotInstalled => "not_installed",
        git::RegistrationOutcome::Conflict(_) | git::RegistrationOutcome::Locked(_) => "refused",
    };
    let mut payload = vec![
        ("outcome", Value::Str(outcome.to_owned())),
        ("action", Value::Str(action.to_owned())),
        (
            "config",
            crate::json::bytes(registration.config.as_os_str().as_bytes()),
        ),
    ];
    let refusal = match &registration.outcome {
        git::RegistrationOutcome::Conflict(conflicts) => {
            let records = conflicts.records.iter().map(doctor::report::record_json);
            Some(Value::Object(vec![
                ("kind", Value::Str("conflict".to_owned())),
                ("lock", Value::Null),
                ("records", Value::Array(records.collect())),
            ]))
        }
        git::RegistrationOutcome::Locked(lock) => Some(Value::Object(vec![
            ("kind", Value::Str("locked".to_owned())),
            ("lock", crate::json::bytes(lock.as_os_str().as_bytes())),
            ("records", Value::Array(Vec::new())),
        ])),
        git::RegistrationOutcome::Installed
        | git::RegistrationOutcome::AlreadyInstalled
        | git::RegistrationOutcome::Uninstalled
        | git::RegistrationOutcome::NotInstalled => None,
    };
    if let Some(refusal) = refusal {
        payload.push(("refusal", refusal));
    }
    payload
}
