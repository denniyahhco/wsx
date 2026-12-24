//! CLI boundary tests: the binary's observable output (stdout, stderr and exit
//! code) is the contract under test, not any function inside it. Each test
//! spawns the real `wsx` executable that cargo built for this test run.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Path to the `wsx` binary cargo built alongside these tests.
fn wsx_bin() -> &'static str {
    env!("CARGO_BIN_EXE_wsx")
}

fn run_wsx(args: &[&str]) -> Output {
    Command::new(wsx_bin())
        .args(args)
        .output()
        .expect("spawn the wsx binary")
}

#[test]
fn version_flag_prints_package_version() {
    let output = run_wsx(&["--version"]);

    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    let expected = format!("wsx {}\n", env!("CARGO_PKG_VERSION"));

    assert_eq!(stdout, expected, "`wsx --version` stdout");
    assert_eq!(stderr, "", "`wsx --version` must not write to stderr");
    assert_eq!(output.status.code(), Some(0), "`wsx --version` exit code");
}

#[test]
fn missing_argument_exits_with_usage() {
    let output = run_wsx(&[]);

    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");

    assert!(
        stderr.contains("usage: wsx --version"),
        "`wsx` with no argument must print usage on stderr, got {stderr:?}"
    );
    assert_eq!(
        stdout, "",
        "`wsx` with no argument must not write to stdout"
    );
    assert_eq!(
        output.status.code(),
        Some(2),
        "`wsx` with no argument exit code"
    );
}

#[test]
fn check_with_an_extra_argument_exits_with_usage() {
    let output = run_wsx(&["check", "extra"]);

    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");

    assert!(
        stderr.contains("usage: wsx check"),
        "`wsx check extra` must print usage on stderr, got {stderr:?}"
    );
    assert_eq!(stdout, "", "`wsx check extra` must not write to stdout");
    assert_eq!(output.status.code(), Some(2), "`wsx check extra` exit code");
}

/// `output`'s stdout as one JSON object followed by one newline.
fn one_object(output: &Output) -> serde_json::Map<String, serde_json::Value> {
    let shown = output.stdout.escape_ascii().to_string();
    assert!(
        output.stdout.ends_with(b"\n")
            && output.stdout.iter().filter(|byte| **byte == b'\n').count() == 1,
        "stdout is not one line ending in a newline: {shown}"
    );
    match serde_json::from_slice(&output.stdout) {
        Ok(serde_json::Value::Object(object)) => object,
        Ok(other) => panic!("stdout is JSON but not an object: {other}"),
        Err(err) => panic!("stdout is not one JSON value ({err}): {shown}"),
    }
}

/// `object` is check's usage failure: `error.kind` usage, exit code 2.
fn assert_usage_object(object: &serde_json::Map<String, serde_json::Value>) {
    assert_eq!(object["command"], serde_json::json!("check"));
    assert_eq!(object["schema_version"], serde_json::json!(1));
    assert_eq!(object["error"]["kind"], serde_json::json!("usage"));
    assert_eq!(object["error"]["exit_code"], serde_json::json!(2));
}

/// Every entry under `dir`, recursively, keyed by its path relative to `dir`:
/// a directory's mode, a file's mode and bytes, a symlink's target. Two equal
/// inventories mean nothing under `dir` was created, removed or rewritten.
fn inventory(dir: &Path) -> BTreeMap<PathBuf, (u32, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, entries: &mut BTreeMap<PathBuf, (u32, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let metadata = fs::symlink_metadata(&path).unwrap();
            let mode = metadata.permissions().mode();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if metadata.file_type().is_symlink() {
                let target = fs::read_link(&path).unwrap();
                entries.insert(relative, (mode, target.as_os_str().as_bytes().to_vec()));
            } else if metadata.is_dir() {
                entries.insert(relative, (mode, Vec::new()));
                walk(root, &path, entries);
            } else {
                entries.insert(relative, (mode, fs::read(&path).unwrap()));
            }
        }
    }
    let mut entries = BTreeMap::new();
    walk(dir, dir, &mut entries);
    entries
}

#[test]
fn git_compatibility_refuses_before_effects() {
    let scratch =
        tempfile::TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).expect("make a scratch directory");
    let root = scratch.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    let git = ["/usr/local/bin/git", "/usr/bin/git", "/bin/git"]
        .into_iter()
        .find(|path| fs::metadata(path).is_ok())
        .expect("Git on the hermetic test PATH");
    let initialized = Command::new(git)
        .args(["init", "--quiet", "--initial-branch=develop"])
        .current_dir(&repo)
        .env_clear()
        .env("HOME", root)
        .output()
        .unwrap();
    assert!(initialized.status.success(), "{initialized:?}");

    let probe = root.join("git");
    fs::write(
        &probe,
        r#"#!/bin/sh
printf '%s\n' "$*" >> "$WSX_TEST_GIT_LOG"
if [ "$#" -eq 1 ] && [ "$1" = --version ]; then
    printf '%s\n' "$WSX_TEST_GIT_VERSION"
    exit 0
fi
exec "$WSX_TEST_REAL_GIT" "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).unwrap();
    let log = root.join("git-calls");
    let run_in = |cwd: &Path, version: &str, arguments: &[&str]| {
        fs::write(&log, "").unwrap();
        let output = Command::new(wsx_bin())
            .current_dir(cwd)
            .env_clear()
            .env("HOME", root)
            .env("PATH", root)
            .env("WSX_TEST_REAL_GIT", git)
            .env("WSX_TEST_GIT_LOG", &log)
            .env("WSX_TEST_GIT_VERSION", version)
            .args(arguments)
            .output()
            .unwrap();
        (output, fs::read_to_string(&log).unwrap())
    };
    let run = |version: &str, arguments: &[&str]| run_in(&repo, version, arguments);
    let refused_in = |cwd: &Path, version: &str, arguments: &[&str], required: &str| {
        let (output, calls) = run_in(cwd, version, arguments);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(6), "{arguments:?}: {stderr}");
        let object = one_object(&output);
        assert_eq!(object["command"], arguments[0]);
        assert_eq!(object["error"]["kind"], "git_too_old", "{stderr}");
        let reported = version.strip_prefix("git version ").unwrap_or(version);
        assert!(stderr.contains(reported), "{stderr}");
        assert!(stderr.contains(required), "{stderr}");
        let message = object["error"]["message"].as_str().unwrap();
        assert!(message.contains(reported), "{message}");
        assert!(message.contains(required), "{message}");
        assert_eq!(calls, "--version\n", "{arguments:?}");
    };
    let refused = |version: &str, arguments: &[&str], required: &str| {
        refused_in(&repo, version, arguments, required)
    };

    refused(
        "git version 2.54.0 (Distribution Git)",
        &["cut", "--json"],
        "2.55",
    );
    for arguments in [
        ["check", "--json"].as_slice(),
        &["pre-push", "origin", "test-remote", "--json"],
        &["sync", "--json"],
        &["new", "feature/probe", "--json"],
        &["new", "--no-sync", "feature/probe", "--json"],
        &["update", "feature/probe", "--json"],
        &["land", "feature/probe", "--json"],
        &["rm", "feature/probe", "--json"],
        &["init", "--json"],
        &["init", "--apply", "--json"],
    ] {
        refused("git version 2.54.0.vendor.1", arguments, "2.55");
    }
    refused("unreadable Git version", &["cut", "--json"], "2.55");

    for command in ["check", "cut"] {
        let (output, calls) = run("git version 2.55.0", &[command, "--json"]);
        let object = one_object(&output);
        assert_ne!(object["error"]["kind"], "git_too_old");
        assert!(calls.contains("config"), "{command}: {calls:?}");
        assert_eq!(calls.lines().filter(|line| *line == "--version").count(), 1);
    }
    let (usage, calls) = run("git version 2.54.0", &["cut", "--scope"]);
    assert_eq!(usage.status.code(), Some(2));
    assert!(calls.is_empty());

    // HOOK-03: both installer forms refuse on the rejected lane before any
    // effect, with no registration and with a real one, from the main
    // worktree and a linked one. The repository has a commit, a staged
    // change under an unstaged edit, an untracked file and a linked
    // worktree with its own edit, so a stray index, ref, lock, hook, config
    // or worktree write shows in the before/after controls.
    let real = |cwd: &Path, arguments: &[&str]| {
        let output = Command::new(git)
            .args([
                "-c",
                "user.name=wsx test",
                "-c",
                "user.email=wsx@test.invalid",
            ])
            .args(arguments)
            .current_dir(cwd)
            .env_clear()
            .env("HOME", root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {arguments:?}: {output:?}");
        output.stdout
    };
    let linked = root.join("linked");
    fs::write(repo.join("tracked.txt"), "one\n").unwrap();
    real(&repo, &["add", "tracked.txt"]);
    real(&repo, &["commit", "--quiet", "-m", "base"]);
    real(
        &repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feature/linked",
            "../linked",
        ],
    );
    fs::write(repo.join("tracked.txt"), "two\n").unwrap();
    real(&repo, &["add", "tracked.txt"]);
    fs::write(repo.join("tracked.txt"), "three\n").unwrap();
    fs::write(repo.join("untracked.txt"), "untracked\n").unwrap();
    fs::write(linked.join("tracked.txt"), "linked\n").unwrap();
    let status = ["status", "--porcelain=v1", "-z", "--untracked-files=all"];
    let state = || {
        (
            inventory(&repo),
            inventory(&linked),
            real(&repo, &status),
            real(&linked, &status),
        )
    };
    let refused_unchanged = |cwd: &Path, arguments: &[&str]| {
        let before = state();
        refused_in(
            cwd,
            "git version 2.54.0.vendor.1",
            arguments,
            "2.55 or newer",
        );
        assert!(
            before == state(),
            "{arguments:?} in {} changed the repository",
            cwd.display()
        );
    };
    let install = ["install-hooks", "--json"].as_slice();
    let uninstall = ["install-hooks", "--uninstall", "--json"].as_slice();
    for cwd in [&repo, &linked] {
        refused_unchanged(cwd, install);
        refused_unchanged(cwd, uninstall);
    }

    // The supported lane installs for real: the version probe runs once and
    // git's common dir is the first question after it.
    let (output, calls) = run_in(&linked, "git version 2.55.0", install);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(one_object(&output)["outcome"], "installed");
    let mut lines = calls.lines();
    assert_eq!(lines.next(), Some("--version"), "{calls:?}");
    assert!(
        lines.next().is_some_and(|line| line.ends_with("rev-parse --path-format=absolute --git-common-dir")),
        "{calls:?}"
    );
    assert_eq!(calls.lines().filter(|line| *line == "--version").count(), 1);
    let registered = real(
        &repo,
        &["config", "--local", "--get-regexp", "^hook\\.wsx-"],
    );
    assert_eq!(
        registered
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .count(),
        4
    );

    for cwd in [&repo, &linked] {
        refused_unchanged(cwd, uninstall);
        refused_unchanged(cwd, install);
    }
    assert_eq!(
        real(
            &repo,
            &["config", "--local", "--get-regexp", "^hook\\.wsx-"]
        ),
        registered
    );
}

#[test]
fn check_json_usage_error_is_one_object() {
    let output = run_wsx(&["check", "--bogus", "--json"]);

    let stderr = String::from_utf8(output.stderr.clone()).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "exit code, stderr: {stderr}");
    assert_usage_object(&one_object(&output));
    assert!(
        stderr.contains("usage: wsx check [--json]"),
        "usage lines on stderr, got {stderr:?}"
    );
}

#[test]
fn unknown_command_with_json_prints_no_json() {
    let output = run_wsx(&["bogus", "--json"]);

    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    assert_eq!(stdout, "", "an unknown command has no JSON contract");
    assert_eq!(
        output.status.code(),
        Some(2),
        "`wsx bogus --json` exit code"
    );
}

#[test]
fn unknown_command_is_named_c_quoted_on_stderr() {
    let output = run_wsx(&["bo\tgus"]);

    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert!(
        stderr.contains(r#"unknown command "bo\tgus""#),
        "the refusal names the command C-quoted, got {stderr:?}"
    );
    assert_eq!(output.status.code(), Some(2), "`wsx bo<TAB>gus` exit code");
}

#[test]
fn duplicate_json_flag_is_a_usage_error() {
    let output = run_wsx(&["check", "--json", "--json"]);

    assert_eq!(
        output.status.code(),
        Some(2),
        "`wsx check --json --json` exit code"
    );
    assert_usage_object(&one_object(&output));
}

/// Asserts `wsx pre-push <args>` is a usage error naming `count` and the
/// pre-push usage line, with nothing on stdout. None of these runs reaches
/// discovery, so the checkout the tests run in is never read.
fn assert_pre_push_usage(args: &[&str], count: &str) {
    let output = run_wsx(args);

    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "exit code, stderr: {stderr}");
    assert_eq!(stdout, "", "a usage error without --json writes no stdout");
    assert!(
        stderr.contains(&format!(
            "pre-push takes <remote> <url> besides --json, got {count}"
        )),
        "the problem names the count, got {stderr:?}"
    );
    assert!(
        stderr.contains("usage: wsx pre-push <remote> <url> [--json]"),
        "the pre-push usage line, got {stderr:?}"
    );
}

#[test]
fn pre_push_without_operands_exits_with_usage() {
    assert_pre_push_usage(&["pre-push"], "0 arguments");
}

#[test]
fn pre_push_with_one_operand_exits_with_usage() {
    assert_pre_push_usage(&["pre-push", "origin"], "1 argument");
}

#[test]
fn pre_push_with_three_operands_exits_with_usage() {
    assert_pre_push_usage(
        &["pre-push", "origin", "/srv/origin.git", "extra"],
        "3 arguments",
    );
}

#[test]
fn pre_push_usage_error_with_json_prints_the_failure_object() {
    let output = run_wsx(&["pre-push", "--json"]);

    let stderr = String::from_utf8(output.stderr.clone()).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "exit code, stderr: {stderr}");
    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    assert_eq!(stdout.lines().count(), 1, "one line, got {stdout:?}");
    assert!(stdout.contains("\"command\":\"pre-push\""), "{stdout}");
    assert!(stdout.contains("\"kind\":\"usage\""), "{stdout}");
}

/// `command` run with its stdout a pipe whose read end is already closed,
/// so its first write to stdout fails with EPIPE.
fn run_with_closed_stdout(command: &mut Command) -> Output {
    let (reader, writer) = std::io::pipe().expect("create a pipe");
    drop(reader);
    command
        .stdout(writer)
        .output()
        .expect("spawn the wsx binary")
}

#[test]
fn version_to_a_closed_stdout_exits_git_failed() {
    let output = run_with_closed_stdout(Command::new(wsx_bin()).arg("--version"));

    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert!(
        stderr.contains("wsx: cannot write the version to stdout: "),
        "the failed write is reported on stderr, got {stderr:?}"
    );
    assert!(!stderr.contains("panicked"), "wsx panicked: {stderr:?}");
    assert_eq!(output.status.code(), Some(6), "exit code, stderr: {stderr}");
}

/// The usage line of `wsx new`.
const NEW_USAGE: &str = "usage: wsx new [--no-sync] <branch> [--json]";
const CUT_USAGE: &str = "usage: wsx cut [--scope <scope>] [--allow-incomplete <reason>] [--allow-dirty] [--force] [<pr-branch>] [--json]";

/// Runs `wsx <args>` in a fresh empty directory under the test's scratch
/// root, with git's ceiling at its parent, so a run that reached discovery
/// would find no repository rather than the checkout the tests run in.
fn run_wsx_outside_a_repo<S: AsRef<OsStr>>(args: &[S]) -> Output {
    let scratch =
        tempfile::TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).expect("make a scratch directory");
    let ceiling = scratch
        .path()
        .parent()
        .expect("the scratch directory has a parent");
    Command::new(wsx_bin())
        .args(args)
        .current_dir(scratch.path())
        .env("GIT_CEILING_DIRECTORIES", ceiling)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_CONFIG")
        .env_remove("GIT_PREFIX")
        .output()
        .expect("spawn the wsx binary")
}

#[test]
fn cut_with_two_names_exits_with_usage() {
    let output = run_wsx_outside_a_repo(&["cut", "a", "b"]);
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.lines().any(|line| line == CUT_USAGE), "{stderr}");
}

#[test]
fn cut_with_allow_dirty_twice_exits_with_usage() {
    let output = run_wsx_outside_a_repo(&["cut", "--allow-dirty", "--allow-dirty"]);
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(output.stdout.is_empty());
    assert!(
        stderr.contains("--allow-dirty is given more than once"),
        "{stderr}"
    );
    assert!(stderr.lines().any(|line| line == CUT_USAGE), "{stderr}");
}

fn assert_cut_scope_usage(args: &[&str], problem: &str) {
    let output = run_wsx_outside_a_repo(args);
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.lines().any(|line| line == CUT_USAGE), "{stderr}");
    assert!(stderr.contains(problem), "{stderr}");
}

#[test]
fn cut_with_scope_and_no_value_exits_with_usage() {
    assert_cut_scope_usage(&["cut", "--scope"], "--scope takes a value");
}

#[test]
fn cut_with_scope_followed_by_a_flag_exits_with_usage() {
    assert_cut_scope_usage(
        &["cut", "--scope", "--allow-dirty"],
        "--scope takes a value",
    );
}

#[test]
fn cut_with_scope_twice_exits_with_usage() {
    assert_cut_scope_usage(
        &["cut", "--scope", "7", "--scope", "8"],
        "--scope is given more than once",
    );
}

#[test]
fn cut_with_an_empty_scope_exits_with_usage() {
    assert_cut_scope_usage(&["cut", "--scope", ""], "invalid scope");
}

#[test]
fn cut_with_a_parenthesis_in_the_scope_exits_with_usage() {
    assert_cut_scope_usage(&["cut", "--scope", "7)"], "invalid scope");
}

#[test]
fn cut_with_an_empty_allow_incomplete_reason_exits_with_usage() {
    assert_cut_scope_usage(
        &["cut", "--scope", "7", "--allow-incomplete", ""],
        "wsx: invalid --allow-incomplete reason",
    );
}

#[test]
fn cut_with_a_whitespace_allow_incomplete_reason_exits_with_usage() {
    assert_cut_scope_usage(
        &["cut", "--scope", "7", "--allow-incomplete", " \t "],
        "wsx: invalid --allow-incomplete reason",
    );
}

#[test]
fn cut_with_a_vertical_tab_allow_incomplete_reason_exits_with_usage() {
    assert_cut_scope_usage(
        &["cut", "--scope", "7", "--allow-incomplete", "\x0b"],
        "wsx: invalid --allow-incomplete reason",
    );
}

#[test]
fn cut_with_an_ideographic_space_allow_incomplete_reason_exits_with_usage() {
    assert_cut_scope_usage(
        &["cut", "--scope", "7", "--allow-incomplete", "\u{3000}"],
        "wsx: invalid --allow-incomplete reason",
    );
}

#[test]
fn cut_with_a_no_break_space_allow_incomplete_reason_exits_with_usage() {
    assert_cut_scope_usage(
        &["cut", "--scope", "7", "--allow-incomplete", "\u{00a0}"],
        "wsx: invalid --allow-incomplete reason",
    );
}

#[test]
fn cut_with_a_mixed_unicode_whitespace_allow_incomplete_reason_exits_with_usage() {
    assert_cut_scope_usage(
        &[
            "cut",
            "--scope",
            "7",
            "--allow-incomplete",
            " \u{3000}\x0b\u{a0}\t",
        ],
        "wsx: invalid --allow-incomplete reason",
    );
}

/// Asserts a nonblank `--allow-incomplete` reason passes the D-06 check and
/// reaches repository discovery, which finds none and exits 3.
fn assert_cut_reason_reaches_discovery(reason: &OsStr) {
    let args: [&OsStr; 5] = [
        OsStr::new("cut"),
        OsStr::new("--scope"),
        OsStr::new("7"),
        OsStr::new("--allow-incomplete"),
        reason,
    ];
    let output = run_wsx_outside_a_repo(&args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "stderr: {stderr}");
    assert!(
        !stderr.contains("invalid --allow-incomplete reason"),
        "{stderr}"
    );
}

#[test]
fn cut_with_an_ordinary_allow_incomplete_reason_is_not_a_usage_error() {
    assert_cut_reason_reaches_discovery(OsStr::new("real reason"));
}

#[test]
fn cut_with_a_unicode_padded_allow_incomplete_reason_is_not_a_usage_error() {
    assert_cut_reason_reaches_discovery(OsStr::new("\u{3000}ok\u{3000}"));
}

#[test]
fn cut_with_a_non_utf8_allow_incomplete_reason_is_not_a_usage_error() {
    use std::os::unix::ffi::OsStrExt;
    assert_cut_reason_reaches_discovery(OsStr::from_bytes(b"\xffx"));
}

#[test]
fn cut_with_no_name_outside_a_repository_is_not_a_usage_error() {
    let output = run_wsx_outside_a_repo(&["cut"]);
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(3), "stderr: {stderr}");
}

/// Asserts `wsx <args>` is a usage error whose problem line holds `problem`,
/// with the usage line of new on stderr and nothing on stdout.
fn assert_new_usage(args: &[&str], problem: &str) {
    let output = run_wsx_outside_a_repo(args);
    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "exit code, stderr: {stderr}");
    assert_eq!(stdout, "", "a usage error without --json writes no stdout");
    assert!(
        stderr
            .lines()
            .any(|line| line.starts_with("wsx: ") && line.contains(problem)),
        "a problem line holding {problem:?}, got {stderr:?}"
    );
    assert!(
        stderr.lines().any(|line| line == NEW_USAGE),
        "the new usage line, got {stderr:?}"
    );
}

#[test]
fn new_with_an_empty_name_exits_with_usage() {
    assert_new_usage(&["new", ""], "got ''");
}

#[test]
fn new_with_at_minus_one_exits_with_usage() {
    assert_new_usage(&["new", "@{-1}"], "got '@{-1}'");
}

#[test]
fn new_with_head_exits_with_usage() {
    assert_new_usage(&["new", "HEAD"], "got 'HEAD'");
}

#[test]
fn new_with_a_dash_name_exits_with_usage() {
    assert_new_usage(&["new", "-x"], "got '-x'");
}

#[test]
fn new_with_no_sync_twice_exits_with_usage() {
    assert_new_usage(
        &["new", "--no-sync", "--no-sync", "feature/x"],
        "--no-sync is given more than once",
    );
}

#[test]
fn new_without_a_branch_exits_with_usage() {
    assert_new_usage(&["new"], "got 0 arguments");
}

/// Only the value flags init's spec marks repeatable may be given more than
/// once (D-21): two `--only` values are not a usage error, while a second
/// `--workspace`, a second `--dry-run` and, for cut, a second `--scope`
/// still are. Run outside any repository, so a run past the parser fails
/// with some other kind.
#[test]
fn init_repeats_only_its_repeatable_flags() {
    let output = run_wsx_outside_a_repo(&["init", "--only", "a", "--only", "b", "--json"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_ne!(output.status.code(), Some(2), "stderr: {stderr}");
    let object = one_object(&output);
    assert_eq!(object["command"], serde_json::json!("init"));
    assert_ne!(
        object["error"]["kind"],
        serde_json::json!("usage"),
        "{stderr}"
    );

    let output =
        run_wsx_outside_a_repo(&["init", "--workspace", "a", "--workspace", "b", "--json"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("--workspace is given more than once"),
        "{stderr}"
    );
    assert_eq!(
        one_object(&output)["error"]["kind"],
        serde_json::json!("usage")
    );

    let output = run_wsx_outside_a_repo(&["init", "--dry-run", "--dry-run"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("--dry-run is given more than once"),
        "{stderr}"
    );

    let output = run_wsx_outside_a_repo(&["cut", "--scope", "a", "--scope", "b"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("--scope is given more than once"),
        "{stderr}"
    );
}

/// `--accept-existing-manifest` is exclusive with the declaration flags
/// (D-31, [auto]): with `--only`, `--modified`, `--preset` or `--manifest`
/// it is a usage error naming both flags, before any repository is looked
/// for. Control: alone it passes the parser, so a run outside a repository
/// fails with some other kind.
#[test]
fn init_accept_existing_manifest_excludes_declaration_flags() {
    for (other, value) in [
        ("--only", "x"),
        ("--modified", "x"),
        ("--preset", "agents"),
        ("--manifest", "/nonexistent/file"),
    ] {
        let output =
            run_wsx_outside_a_repo(&["init", "--json", "--accept-existing-manifest", other, value]);
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(2), "{other}: stderr: {stderr}");
        assert!(
            stderr.contains(&format!(
                "--accept-existing-manifest cannot be combined with {other}"
            )),
            "{other}: {stderr}"
        );
        assert_eq!(
            one_object(&output)["error"]["kind"],
            serde_json::json!("usage"),
            "{other}"
        );
    }
    let output = run_wsx_outside_a_repo(&["init", "--json", "--accept-existing-manifest"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_ne!(output.status.code(), Some(2), "stderr: {stderr}");
    assert_ne!(
        one_object(&output)["error"]["kind"],
        serde_json::json!("usage"),
        "{stderr}"
    );
}

/// `--manifest` is exclusive with the declaration flags (D-10): with
/// `--only`, `--modified` or `--preset` it is a usage error naming both
/// flags, and an unreadable file is a usage error naming the path, both
/// before any repository is looked for.
#[test]
fn init_manifest_excludes_declaration_flags() {
    for other in ["--only", "--modified", "--preset"] {
        let value = if other == "--preset" { "gsd" } else { "a" };
        let output = run_wsx_outside_a_repo(&["init", "--json", "--manifest", "f", other, value]);
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(2), "{other}: stderr: {stderr}");
        assert!(
            stderr.contains(&format!("--manifest cannot be combined with {other}")),
            "{other}: {stderr}"
        );
        assert_eq!(
            one_object(&output)["error"]["kind"],
            serde_json::json!("usage"),
            "{other}"
        );
    }
    let output = run_wsx_outside_a_repo(&["init", "--manifest", "/nonexistent/file"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(output.stdout.is_empty());
    assert!(
        stderr.contains("cannot read the --manifest file /nonexistent/file"),
        "{stderr}"
    );
}
