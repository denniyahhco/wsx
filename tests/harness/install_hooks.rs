//! Config-transaction tests for `wsx install-hooks` (plan 11-03, HOOK-01,
//! D-02): which records under the two reserved hook names the installer may
//! own, judged from every config origin git reads in the invoking worktree.
//!
//! Black box: each test drives the built `wsx` and real git. Git writes and
//! inspects the config rows; wsx's JSON names each blocking record by key,
//! scope and origin, and neither stream may show a value a test wrote under
//! a reserved name that is not wsx's own (every such value carries
//! `FOREIGN`). A failed comparison of config files shows their length and a
//! hash, never their bytes.
//!
//! Isolation: every test builds its fixture in its own
//! `harness-install_hooks-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the
//! hermetic environment; a test that changes a child's environment does it
//! with `Command::env` on that child alone.

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use crate::env::{Env, ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{Fixture, RepoConfig, WORK};

/// The `wsx` binary cargo built for this test run.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

/// The four records `wsx install-hooks` owns, in the order it writes them
/// and `git config --get-regexp` prints them.
const REGISTRATION: [(&str, &str); 4] = [
    ("hook.wsx-pre-commit.command", "wsx pre-commit"),
    ("hook.wsx-pre-commit.event", "pre-commit"),
    ("hook.wsx-pre-push.command", "wsx pre-push"),
    ("hook.wsx-pre-push.event", "pre-push"),
];

/// The read that lists every record under the two reserved names, from every
/// scope and origin git reads where it runs.
const RESERVED_READ: [&str; 6] = [
    "config",
    "-z",
    "--show-scope",
    "--show-origin",
    "--get-regexp",
    r"^hook\.wsx-pre-(commit|push)\.",
];

/// The marker every value a test writes under a reserved name, and is not
/// wsx's own, carries; wsx's output must never contain it.
const FOREIGN: &str = "FOREIGN-VALUE";

/// The origin git prints for a record of `work`'s own config.
const OWN_ORIGIN: &str = "file:.git/config";

/// A linked worktree that is neither configured per worktree nor matched by
/// the conditional include.
const SIBLING: &str = "sibling";
/// A linked worktree whose branch the conditional include matches.
const TRIGGER: &str = "trigger";
/// The branch `TRIGGER` has checked out.
const TRIGGER_BRANCH: &str = "wt/trigger";
/// A linked worktree with its own `config.worktree`.
const WTCONF: &str = "wtconf";

/// A fixture and the scenario tree holding it, removed when this is dropped
/// (fields drop in order, so the fixture goes first).
struct Lab {
    fixture: Fixture,
    /// The common dir every worktree shares, absolute, as git printed it
    /// once the fixture was built: read once, so a test can still find it
    /// after it breaks the config.
    common: PathBuf,
    /// How many wrapped installer runs this lab has started, so each gets
    /// its own wrapper state directory.
    runs: Cell<u32>,
    _dirs: ScenarioDirs,
}

/// The no-GSD preset in its own `harness-install_hooks-<name>-` tree.
fn lab(name: &str) -> Lab {
    let dirs = ScenarioDirs::new("install_hooks", name).unwrap_or_else(|err| panic!("{err}"));
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture =
        Fixture::new(&dirs, env, RepoConfig::no_gsd()).unwrap_or_else(|err| panic!("{err}"));
    let common = fixture
        .git_ok(
            WORK,
            ["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    let common = PathBuf::from(OsStr::from_bytes(common.strip_suffix(b"\n").unwrap()));
    Lab {
        fixture,
        common,
        runs: Cell::new(0),
        _dirs: dirs,
    }
}

/// `base` without the keys in `remove`, then with `add` appended.
fn env_with(base: &Env, remove: &[&str], add: &[(&str, &OsStr)]) -> Env {
    let mut env: Env = base
        .iter()
        .filter(|(key, _)| !remove.iter().any(|name| key == OsStr::new(name)))
        .cloned()
        .collect();
    env.extend(
        add.iter()
            .map(|(key, value)| (OsString::from(key), value.to_os_string())),
    );
    env
}

/// `output`'s stderr, for assertions on prose.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The whole of `output`'s stdout as one JSON object on one line.
fn one_object(output: &Output) -> Map<String, Value> {
    let newlines = output.stdout.iter().filter(|byte| **byte == b'\n').count();
    assert!(
        output.stdout.ends_with(b"\n") && newlines == 1,
        "stdout is not one line: {}",
        output.stdout.escape_ascii()
    );
    match serde_json::from_slice::<Value>(&output.stdout) {
        Ok(Value::Object(object)) => object,
        other => panic!("stdout is not one JSON object: {other:?}"),
    }
}

/// A 64-bit FNV-1a hash, so a failed comparison names a file's bytes
/// without printing them.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A file's identity, mode and bytes, read through any symlink.
#[derive(PartialEq, Eq)]
struct FileState {
    dev: u64,
    ino: u64,
    mode: u32,
    bytes: Vec<u8>,
}

impl std::fmt::Debug for FileState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "FileState {{ dev: {}, ino: {}, mode: {:o}, {} bytes, fnv {:016x} }}",
            self.dev,
            self.ino,
            self.mode,
            self.bytes.len(),
            fnv(&self.bytes)
        )
    }
}

/// `path`'s state now.
fn file_state(path: &Path) -> FileState {
    let metadata =
        fs::metadata(path).unwrap_or_else(|err| panic!("stat {}: {err}", path.display()));
    FileState {
        dev: metadata.dev(),
        ino: metadata.ino(),
        mode: metadata.mode() & 0o7777,
        bytes: fs::read(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display())),
    }
}

/// One record git read under a reserved name. The value is the test's own
/// knowledge and is never compared against wsx's output.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    scope: String,
    origin: String,
    key: String,
    value: Option<String>,
}

/// The installer change a run asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Install,
    Uninstall,
}

impl Change {
    /// The command line after `wsx`.
    fn argv(self) -> &'static [&'static str] {
        match self {
            Change::Install => &["install-hooks", "--json"],
            Change::Uninstall => &["install-hooks", "--uninstall", "--json"],
        }
    }

    /// The JSON `action`.
    fn action(self) -> &'static str {
        match self {
            Change::Install => "install",
            Change::Uninstall => "uninstall",
        }
    }

    /// The rerun the conflict diagnostic tells the user to make.
    fn rerun(self) -> &'static str {
        match self {
            Change::Install => "\n  wsx install-hooks\n",
            Change::Uninstall => "\n  wsx install-hooks --uninstall\n",
        }
    }
}

/// One finished installer run: its output and its JSON object.
struct Run {
    output: Output,
    object: Map<String, Value>,
}

impl Lab {
    /// Runs git in `checkout` with `env`; its whole output.
    fn git_env(&self, checkout: &str, args: &[&str], env: &Env) -> Output {
        command("git", &self.fixture.checkout(checkout), env)
            .args(args)
            .output()
            .expect("spawn git")
    }

    /// Runs git in `checkout` in the fixture's environment and returns its
    /// stdout; a failing git fails the test.
    fn git(&self, checkout: &str, args: &[&str]) -> Vec<u8> {
        let output = self.git_env(checkout, args, &self.fixture.env);
        assert!(
            output.status.success(),
            "git {args:?} in {checkout}: {}",
            stderr(&output)
        );
        output.stdout
    }

    /// The common dir every worktree shares, absolute.
    fn common_dir(&self) -> PathBuf {
        self.common.clone()
    }

    /// The repository's own config file.
    fn config(&self) -> PathBuf {
        self.common_dir().join("config")
    }

    /// Adds a linked worktree `name`, beside `work` under the scenario root,
    /// on a new `branch`.
    fn add_worktree(&self, name: &str, branch: &str) {
        let path = self.fixture.checkout(name);
        let path = path.to_str().expect("a UTF-8 scenario root");
        self.git(WORK, &["worktree", "add", "--quiet", "-b", branch, path]);
    }

    /// Appends `text` to the repository's own config, as a user would edit
    /// it.
    fn append_config(&self, text: &str) {
        let path = self.config();
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend_from_slice(text.as_bytes());
        fs::write(&path, bytes).unwrap();
    }

    /// Every record under the reserved names git reads in `checkout` with
    /// `env`, from one `git config` call: exit 1 with nothing printed is
    /// none, anything else but success fails the test.
    fn reserved(&self, checkout: &str, env: &Env) -> Vec<Row> {
        let output = self.git_env(checkout, &RESERVED_READ, env);
        if output.status.code() == Some(1) && output.stdout.is_empty() && output.stderr.is_empty() {
            return Vec::new();
        }
        assert!(output.status.success(), "{}", stderr(&output));
        let body = output
            .stdout
            .strip_suffix(b"\0")
            .expect("records end in NUL");
        let fields: Vec<String> = body
            .split(|byte| *byte == 0)
            .map(|field| String::from_utf8(field.to_vec()).unwrap())
            .collect();
        assert_eq!(fields.len() % 3, 0, "an incomplete record");
        fields
            .chunks(3)
            .map(|record| {
                let (key, value) = match record[2].split_once('\n') {
                    Some((key, value)) => (key.to_owned(), Some(value.to_owned())),
                    None => (record[2].clone(), None),
                };
                Row {
                    scope: record[0].clone(),
                    origin: record[1].clone(),
                    key,
                    value,
                }
            })
            .collect()
    }

    /// Every record of the repository's own config file outside the reserved
    /// names, as `git config --local --list -z` prints them.
    fn other_local_records(&self) -> Vec<Vec<u8>> {
        self.git(WORK, &["config", "--local", "--list", "-z"])
            .split(|byte| *byte == 0)
            .filter(|record| {
                !record.is_empty()
                    && !record.starts_with(b"hook.wsx-pre-commit.")
                    && !record.starts_with(b"hook.wsx-pre-push.")
            })
            .map(<[u8]>::to_vec)
            .collect()
    }

    /// `wsx install-hooks` for `change` in `checkout` with `env`.
    fn run(&self, checkout: &str, change: Change, env: &Env) -> Run {
        let output = command(WSX, &self.fixture.checkout(checkout), env)
            .args(change.argv())
            .output()
            .expect("spawn the wsx binary");
        checked_run(output, change, checkout)
    }

    /// Entries of the config file's directory that only an installer run
    /// owns: its lock and its candidates.
    fn owned_leftovers(&self) -> Vec<String> {
        leftovers_in(&self.common_dir())
    }
}

/// The entries of `dir` that only an installer run owns: the config lock
/// and its candidates.
fn leftovers_in(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name == "config.lock" || name.contains(".wsx-candidate-"))
        .collect();
    found.sort();
    found
}

#[test]
fn registration_works_with_owner_execute_masked() {
    let lab = lab("owner_execute_masked");
    let config = lab.config();
    let mode = fs::metadata(&config).unwrap().mode();
    let other_records = lab.other_local_records();

    for (change, outcome, registered) in [
        (Change::Install, "installed", true),
        (Change::Uninstall, "uninstalled", false),
    ] {
        let output = command("/bin/sh", &lab.fixture.checkout(WORK), &lab.fixture.env)
            .args(["-c", "umask 0177; exec \"$@\"", "wsx-umask-test", WSX])
            .args(change.argv())
            .output()
            .expect("run wsx with umask 0177");
        let run = checked_run(output, change, WORK);
        assert_outcome(&run, outcome, "umask 0177");
        assert_eq!(lab.registered(WORK, outcome), registered);
        assert_eq!(fs::metadata(&config).unwrap().mode(), mode);
        assert_eq!(lab.other_local_records(), other_records);
        assert!(lab.owned_leftovers().is_empty());
    }
}

#[test]
fn absent_registration_works_with_git_tracing() {
    let lab = lab("trace_absent_registration");
    for (change, outcome) in [
        (Change::Uninstall, "not_installed"),
        (Change::Install, "installed"),
    ] {
        let output = command(WSX, &lab.fixture.checkout(WORK), &lab.fixture.env)
            .env("GIT_TRACE", "1")
            .env("GIT_TRACE2", "1")
            .args(change.argv())
            .output()
            .expect("run wsx with Git tracing");
        assert_outcome(&checked_run(output, change, WORK), outcome, "Git tracing");
        assert!(lab.owned_leftovers().is_empty());
    }
    assert!(lab.registered(WORK, "Git tracing"));
}

/// The finished run of `change` in `checkout`: neither stream shows a
/// foreign value, stdout is one JSON object, and an outcome names the
/// action asked for.
fn checked_run(output: Output, change: Change, checkout: &str) -> Run {
    let shown = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        stderr(&output)
    );
    assert!(
        !shown.contains(FOREIGN),
        "{change:?} in {checkout} printed a foreign value"
    );
    let object = one_object(&output);
    if object.contains_key("outcome") {
        assert_eq!(object["action"], change.action(), "{checkout}");
    }
    Run { output, object }
}

/// The exact registration as git prints it from `origin`, scope `local`.
fn exact_rows(origin: &str) -> Vec<Row> {
    REGISTRATION
        .iter()
        .map(|(key, value)| Row {
            scope: "local".to_owned(),
            origin: origin.to_owned(),
            key: (*key).to_owned(),
            value: Some((*value).to_owned()),
        })
        .collect()
}

/// `run` exited 0 with `outcome`.
fn assert_outcome(run: &Run, outcome: &str, case: &str) {
    assert_eq!(
        run.output.status.code(),
        Some(0),
        "{case}: {}",
        stderr(&run.output)
    );
    assert_eq!(run.object["outcome"], outcome, "{case}");
}

/// A blocking record wsx must name: key, scope, origin and conflict.
type Blocked = (String, String, String, &'static str);

/// `key` blocking for `conflict` from `scope` and `origin`.
fn blocked(key: &str, scope: &str, origin: &str, conflict: &'static str) -> Blocked {
    (
        key.to_owned(),
        scope.to_owned(),
        origin.to_owned(),
        conflict,
    )
}

/// `run` refused `change` as a conflict naming exactly `expected`, in git's
/// read order, with an actionable resolution and no value.
fn assert_conflict(run: &Run, change: Change, expected: &[Blocked], case: &str) {
    let shown = stderr(&run.output);
    assert_eq!(run.output.status.code(), Some(1), "{case}: {shown}");
    assert_eq!(run.object["outcome"], "refused", "{case}");
    let refusal = &run.object["refusal"];
    assert_eq!(refusal["kind"], "conflict", "{case}");
    assert_eq!(refusal["lock"], Value::Null, "{case}");
    let named: Vec<Blocked> = refusal["records"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: no records array"))
        .iter()
        .map(|record| {
            let text = |field: &str| record[field].as_str().unwrap().to_owned();
            let conflict = match record["conflict"].as_str().unwrap() {
                "foreign" => "foreign",
                "other_origin" => "other_origin",
                "repeated" => "repeated",
                "partial" => "partial",
                other => panic!("{case}: unknown conflict {other}"),
            };
            (text("key"), text("scope"), text("origin"), conflict)
        })
        .collect();
    assert_eq!(named, expected, "{case}: the blocking records");
    for (key, _, _, _) in expected {
        assert!(
            shown.contains(key.as_str()),
            "{case}: {key} not named: {shown}"
        );
    }
    // D-35: with a step to do by hand, the steps end in `wsx doctor` and
    // hold no command of the installer's; otherwise they end in the rerun.
    let by_hand = shown.contains("\nwsx install-hooks: by hand, take every ");
    assert!(
        !shown.lines().any(|line| line.trim_start().starts_with('#')),
        "{case}: a # line, which zsh runs: {shown}"
    );
    let last = if by_hand {
        "\n  wsx doctor\n"
    } else {
        change.rerun()
    };
    for hint in ["to let wsx own the names, do these in order", last] {
        assert!(shown.contains(hint), "{case}: no {hint:?}: {shown}");
    }
    if by_hand {
        for command in ["\n  git config ", "\n  wsx install-hooks"] {
            assert!(!shown.contains(command), "{case}: {command:?} in {shown}");
        }
    }
}

/// One way the four records can be partial or customized in `work`'s own
/// config: the `git config --local` edits that make it, or literal text, and
/// the records wsx must name as blocking.
struct LocalCase {
    name: &'static str,
    edits: Vec<Vec<&'static str>>,
    literal: &'static str,
    blocking: Vec<(&'static str, &'static str)>,
}

/// `git config --local --add` of one record.
fn add(key: &'static str, value: &'static str) -> Vec<&'static str> {
    vec!["config", "--local", "--add", key, value]
}

/// The four exact records, each added once, with `replace` swapping the
/// value of one key.
fn four_with(replace: Option<(&'static str, &'static str)>) -> Vec<Vec<&'static str>> {
    REGISTRATION
        .iter()
        .map(|(key, value)| match replace {
            Some((wanted, other)) if wanted == *key => add(key, other),
            _ => add(key, value),
        })
        .collect()
}

/// Every partial or customized registration the matrix covers.
fn local_cases() -> Vec<LocalCase> {
    let [commit_command, commit_event, push_command, push_event] = REGISTRATION.map(|(key, _)| key);
    let with = |mut edits: Vec<Vec<&'static str>>, extra: Vec<&'static str>| {
        edits.push(extra);
        edits
    };
    vec![
        LocalCase {
            name: "one record",
            edits: vec![add(commit_command, "wsx pre-commit")],
            literal: "",
            blocking: vec![(commit_command, "partial")],
        },
        LocalCase {
            name: "three records",
            edits: four_with(None).into_iter().take(3).collect(),
            literal: "",
            blocking: vec![
                (commit_command, "partial"),
                (commit_event, "partial"),
                (push_command, "partial"),
            ],
        },
        LocalCase {
            name: "altered command",
            edits: four_with(Some((commit_command, "FOREIGN-VALUE-altered"))),
            literal: "",
            blocking: vec![(commit_command, "foreign")],
        },
        LocalCase {
            name: "empty event",
            edits: four_with(Some((push_event, ""))),
            literal: "",
            blocking: vec![(push_event, "foreign")],
        },
        LocalCase {
            name: "valueless event",
            edits: four_with(None).into_iter().take(3).collect(),
            literal: "[hook \"wsx-pre-push\"]\n\tevent\n",
            blocking: vec![(push_event, "foreign")],
        },
        LocalCase {
            name: "duplicate exact event",
            edits: with(four_with(None), add(commit_event, "pre-commit")),
            literal: "",
            blocking: vec![(commit_event, "repeated")],
        },
        LocalCase {
            name: "extra event",
            edits: with(four_with(None), add(commit_event, "pre-push")),
            literal: "",
            blocking: vec![(commit_event, "foreign")],
        },
        LocalCase {
            name: "enabled",
            edits: with(four_with(None), add("hook.wsx-pre-push.enabled", "false")),
            literal: "",
            blocking: vec![("hook.wsx-pre-push.enabled", "foreign")],
        },
        LocalCase {
            name: "parallel",
            edits: with(four_with(None), add("hook.wsx-pre-commit.parallel", "true")),
            literal: "",
            blocking: vec![("hook.wsx-pre-commit.parallel", "foreign")],
        },
    ]
}

/// Removes every record under the reserved names from `work`'s own config
/// with git, and checks none is left.
fn clear_reserved(lab: &Lab) {
    for section in ["hook.wsx-pre-commit", "hook.wsx-pre-push"] {
        let output = lab.git_env(
            WORK,
            &["config", "--local", "--remove-section", section],
            &lab.fixture.env,
        );
        assert!(
            matches!(output.status.code(), Some(0 | 128)),
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(lab.reserved(WORK, &lab.fixture.env), Vec::new());
}

#[test]
fn registration_from_nested_main_worktree() {
    let lab = lab("nested_main_worktree");
    let nested = "work/sub/deep";
    fs::create_dir_all(lab.fixture.checkout(nested)).unwrap();
    let env = &lab.fixture.env;
    let config = lab.config();
    let others = lab.other_local_records();

    for checkout in [WORK, nested] {
        let run = lab.run(checkout, Change::Install, env);
        assert_outcome(&run, "installed", checkout);
        assert_eq!(lab.reserved(checkout, env), exact_rows(OWN_ORIGIN));
        let installed = file_state(&config);
        let run = lab.run(checkout, Change::Install, env);
        assert_outcome(&run, "already_installed", checkout);
        assert_eq!(
            file_state(&config),
            installed,
            "{checkout}: reinstall wrote config"
        );
        let run = lab.run(checkout, Change::Uninstall, env);
        assert_outcome(&run, "uninstalled", checkout);
        assert!(lab.reserved(checkout, env).is_empty());
        assert_eq!(lab.other_local_records(), others);
        assert!(lab.owned_leftovers().is_empty());
    }

    // An identical hook command from a relative include remains foreign.
    let include = Source::Include.enable(&lab);
    let before = file_state(&config);
    let included = file_state(&include.files[0]);
    for change in [Change::Install, Change::Uninstall] {
        let run = lab.run(nested, change, &include.env);
        assert_conflict(&run, change, std::slice::from_ref(&include.blocked), nested);
        assert_eq!(file_state(&config), before);
        assert_eq!(file_state(&include.files[0]), included);
        assert!(lab.owned_leftovers().is_empty());
    }
}

/// Where a record under a reserved name comes from, other than `work`'s own
/// config file.
#[derive(Clone, Copy, Debug)]
enum Source {
    /// A file `work`'s config includes by a relative path.
    Include,
    /// The global config.
    Global,
    /// A system config the invoking environment enables.
    System,
    /// `GIT_CONFIG_COUNT` in the invoking environment.
    CommandCount,
    /// `GIT_CONFIG_PARAMETERS` in the invoking environment, with a foreign
    /// value.
    CommandParameters,
    /// The invoking linked worktree's `config.worktree`.
    WorktreeConfig,
    /// A file included only when the invoking worktree's branch matches,
    /// with a foreign value.
    ConditionalInclude,
}

/// What a source adds and where: the worktree that sees it, the environment
/// to run with, the files it added and the record wsx must name.
struct Origin {
    checkout: &'static str,
    /// A worktree that does not see the record, when the source depends on
    /// the invoking worktree.
    control: Option<&'static str>,
    env: Env,
    files: Vec<PathBuf>,
    blocked: Blocked,
}

impl Source {
    const ALL: [Source; 7] = [
        Source::Include,
        Source::Global,
        Source::System,
        Source::CommandCount,
        Source::CommandParameters,
        Source::WorktreeConfig,
        Source::ConditionalInclude,
    ];

    /// Adds this source's record.
    fn enable(self, lab: &Lab) -> Origin {
        let common = lab.common_dir();
        let push_command = "hook.wsx-pre-push.command";
        let section = "[hook \"wsx-pre-push\"]\n\tcommand = wsx pre-push\n";
        let file_origin = |path: &Path| format!("file:{}", path.display());
        let base = lab.fixture.env.clone();
        match self {
            Source::Include => {
                let file = common.join("wsx-extra.inc");
                fs::write(&file, section).unwrap();
                lab.git(
                    WORK,
                    &["config", "--local", "include.path", "wsx-extra.inc"],
                );
                Origin {
                    checkout: WORK,
                    control: None,
                    env: base,
                    files: vec![file],
                    blocked: blocked(
                        push_command,
                        "local",
                        "file:.git/wsx-extra.inc",
                        "other_origin",
                    ),
                }
            }
            Source::Global => {
                let file = lab.fixture.root.join("home/.gitconfig");
                let mut bytes = fs::read(&file).unwrap();
                bytes.extend_from_slice(section.as_bytes());
                fs::write(&file, bytes).unwrap();
                Origin {
                    checkout: WORK,
                    control: None,
                    env: base,
                    blocked: blocked(push_command, "global", &file_origin(&file), "other_origin"),
                    files: vec![file],
                }
            }
            Source::System => {
                let file = lab.fixture.root.join("system-hooks.gitconfig");
                fs::write(&file, section).unwrap();
                Origin {
                    checkout: WORK,
                    control: None,
                    env: env_with(
                        &base,
                        &["GIT_CONFIG_NOSYSTEM", "GIT_CONFIG_SYSTEM"],
                        &[("GIT_CONFIG_SYSTEM", file.as_os_str())],
                    ),
                    blocked: blocked(push_command, "system", &file_origin(&file), "other_origin"),
                    files: vec![file],
                }
            }
            Source::CommandCount => Origin {
                checkout: WORK,
                control: None,
                env: env_with(
                    &base,
                    &[],
                    &[
                        ("GIT_CONFIG_COUNT", OsStr::new("1")),
                        ("GIT_CONFIG_KEY_0", OsStr::new(push_command)),
                        ("GIT_CONFIG_VALUE_0", OsStr::new("wsx pre-push")),
                    ],
                ),
                files: Vec::new(),
                blocked: blocked(push_command, "command", "command line:", "other_origin"),
            },
            Source::CommandParameters => Origin {
                checkout: WORK,
                control: None,
                env: env_with(
                    &base,
                    &[],
                    &[(
                        "GIT_CONFIG_PARAMETERS",
                        OsStr::new("'hook.wsx-pre-commit.enabled'='FOREIGN-VALUE-parameters'"),
                    )],
                ),
                files: Vec::new(),
                blocked: blocked(
                    "hook.wsx-pre-commit.enabled",
                    "command",
                    "command line:",
                    "foreign",
                ),
            },
            Source::WorktreeConfig => {
                lab.git(
                    WTCONF,
                    &["config", "--worktree", push_command, "wsx pre-push"],
                );
                let file = common
                    .join("worktrees")
                    .join(WTCONF)
                    .join("config.worktree");
                Origin {
                    checkout: WTCONF,
                    control: Some(SIBLING),
                    env: base,
                    blocked: blocked(
                        push_command,
                        "worktree",
                        &file_origin(&file),
                        "other_origin",
                    ),
                    files: vec![file],
                }
            }
            Source::ConditionalInclude => {
                let file = common.join("wsx-cond.inc");
                fs::write(
                    &file,
                    "[hook \"wsx-pre-commit\"]\n\tcommand = FOREIGN-VALUE-conditional\n",
                )
                .unwrap();
                lab.git(
                    WORK,
                    &[
                        "config",
                        "--local",
                        &format!("includeIf.onbranch:{TRIGGER_BRANCH}.path"),
                        "wsx-cond.inc",
                    ],
                );
                Origin {
                    checkout: TRIGGER,
                    control: Some(SIBLING),
                    env: base,
                    blocked: blocked(
                        "hook.wsx-pre-commit.command",
                        "local",
                        &file_origin(&file),
                        "foreign",
                    ),
                    files: vec![file],
                }
            }
        }
    }

    /// Removes this source's record again.
    fn disable(self, lab: &Lab, origin: &Origin) {
        match self {
            Source::Include => {
                lab.git(WORK, &["config", "--local", "--unset", "include.path"]);
                fs::remove_file(&origin.files[0]).unwrap();
            }
            Source::Global => {
                let file = &origin.files[0];
                let bytes = fs::read(file).unwrap();
                let section = b"[hook \"wsx-pre-push\"]\n\tcommand = wsx pre-push\n";
                let kept = bytes.strip_suffix(section).expect("the appended section");
                fs::write(file, kept).unwrap();
            }
            Source::System => fs::remove_file(&origin.files[0]).unwrap(),
            Source::CommandCount | Source::CommandParameters => {}
            Source::WorktreeConfig => {
                lab.git(
                    WTCONF,
                    &[
                        "config",
                        "--worktree",
                        "--unset",
                        "hook.wsx-pre-push.command",
                    ],
                );
            }
            Source::ConditionalInclude => {
                lab.git(
                    WORK,
                    &[
                        "config",
                        "--local",
                        "--unset",
                        &format!("includeIf.onbranch:{TRIGGER_BRANCH}.path"),
                    ],
                );
                fs::remove_file(&origin.files[0]).unwrap();
            }
        }
    }
}

/// HOOK-01, D-02 (11-03 Task 1): the installer owns the two reserved hook
/// names only when they hold exactly its four records, once each, in the
/// repository's own config, as git reads them in the invoking worktree.
///
/// - Absent: install, then reinstall a no-op with the config file's bytes,
///   inode and mode intact, from `work` and a linked worktree; uninstall,
///   then a second uninstall a no-op. A third-party hook, Git's event-level
///   `hook.pre-commit.enabled`, a distinct case-sensitive subsection and
///   native edits made after installation all survive.
/// - Git's normalization of the outer section and variable case makes a
///   differently cased exact registration exact.
/// - Every partial or customized local state (missing keys, altered, empty
///   and valueless values, a duplicate exact record, an extra event, extra
///   `enabled` and `parallel` variables) refuses both verbs, naming each
///   blocking key, its scope and origin, never its value, with the config
///   file unchanged.
/// - A relative include, the global, system and command scopes (both
///   environment forms), the invoking linked worktree's `config.worktree` and
///   a conditional include matching the invoking worktree each contribute a
///   conflicting record, from an absent and an installed registration; an
///   ordinary sibling worktree that does not see the worktree or
///   conditional record makes the no-op it would make anyway, and every
///   origin file is preserved.
/// - A malformed included file is a git failure (exit 6), not an absent
///   registration, and leaves nothing behind.
#[test]
fn registration_respects_exact_keys_and_origins() {
    assert_dotted_sibling_lifecycle("standalone", "pre-commit");
    assert_dotted_sibling_lifecycle("wsx-pre-commit.lint", "pre-commit");
    assert_dotted_sibling_lifecycle("standalone", "pre-push");
    assert_dotted_sibling_lifecycle("wsx-pre-push.audit", "pre-push");

    let lab = lab("exact_keys_and_origins");
    let env = lab.fixture.env.clone();
    let config = lab.config();
    lab.add_worktree(SIBLING, "wt/sibling");
    lab.add_worktree(TRIGGER, TRIGGER_BRANCH);
    lab.add_worktree(WTCONF, "wt/wtconf");
    lab.git(
        WORK,
        &["config", "--local", "extensions.worktreeConfig", "true"],
    );
    lab.git(
        WORK,
        &["config", "--local", "hook.linter.command", "lint-probe"],
    );
    lab.git(
        WORK,
        &["config", "--local", "hook.linter.event", "pre-commit"],
    );
    lab.git(
        WORK,
        &["config", "--local", "hook.pre-commit.enabled", "false"],
    );
    lab.append_config("[hook \"WSX-pre-commit\"]\n\tcommand = FOREIGN-VALUE-case\n");

    // Absent: install, then reinstall is an exact no-op from either worktree.
    assert_eq!(lab.reserved(WORK, &env), Vec::new());
    let others = lab.other_local_records();
    let run = lab.run(WORK, Change::Install, &env);
    assert_outcome(&run, "installed", "first install");
    assert_eq!(lab.reserved(WORK, &env), exact_rows(OWN_ORIGIN));
    assert_eq!(
        lab.other_local_records(),
        others,
        "install changed another record"
    );
    let installed = file_state(&config);
    for checkout in [WORK, SIBLING] {
        let run = lab.run(checkout, Change::Install, &env);
        assert_outcome(&run, "already_installed", checkout);
        assert_eq!(
            file_state(&config),
            installed,
            "{checkout}: reinstall wrote config"
        );
    }

    // Native edits after installation survive uninstall, as do the
    // third-party hook, the event switch and the distinct subsection.
    lab.git(
        WORK,
        &[
            "config",
            "--local",
            "--add",
            "hook.linter.event",
            "pre-push",
        ],
    );
    lab.git(WORK, &["config", "--local", "wsx-probe.note", "kept"]);
    let others = lab.other_local_records();
    let run = lab.run(WORK, Change::Uninstall, &env);
    assert_outcome(&run, "uninstalled", "uninstall");
    assert_eq!(lab.reserved(WORK, &env), Vec::new());
    assert_eq!(
        lab.other_local_records(),
        others,
        "uninstall lost a native edit"
    );
    for record in [
        &b"hook.linter.event\npre-push"[..],
        b"hook.pre-commit.enabled\nfalse",
        b"hook.WSX-pre-commit.command\nFOREIGN-VALUE-case",
        b"wsx-probe.note\nkept",
    ] {
        assert!(
            others.iter().any(|kept| kept == record),
            "{}",
            record.escape_ascii()
        );
    }
    let absent = file_state(&config);
    for checkout in [WORK, SIBLING] {
        let run = lab.run(checkout, Change::Uninstall, &env);
        assert_outcome(&run, "not_installed", checkout);
        assert_eq!(
            file_state(&config),
            absent,
            "{checkout}: uninstall wrote config"
        );
    }

    // Git normalizes the outer section and the variable case: a differently
    // cased exact registration is exact, and uninstall removes it.
    lab.append_config(
        "[HOOK \"wsx-pre-commit\"]\n\tCOMMAND = wsx pre-commit\n\tEvent = pre-commit\n\
         [Hook \"wsx-pre-push\"]\n\tCommand = wsx pre-push\n\tEVENT = pre-push\n",
    );
    assert_eq!(lab.reserved(WORK, &env), exact_rows(OWN_ORIGIN));
    let cased = file_state(&config);
    let run = lab.run(WORK, Change::Install, &env);
    assert_outcome(&run, "already_installed", "cased registration");
    assert_eq!(file_state(&config), cased, "a cased reinstall wrote config");
    let others = lab.other_local_records();
    let run = lab.run(WORK, Change::Uninstall, &env);
    assert_outcome(&run, "uninstalled", "cased uninstall");
    assert_eq!(lab.reserved(WORK, &env), Vec::new());
    assert_eq!(
        lab.other_local_records(),
        others,
        "cased uninstall lost a record"
    );

    // Every partial or customized local state refuses both verbs unchanged.
    for case in local_cases() {
        for edit in &case.edits {
            lab.git(WORK, edit);
        }
        lab.append_config(case.literal);
        let expected: Vec<Blocked> = case
            .blocking
            .iter()
            .map(|(key, conflict)| blocked(key, "local", OWN_ORIGIN, conflict))
            .collect();
        let before = file_state(&config);
        for change in [Change::Install, Change::Uninstall] {
            let run = lab.run(WORK, change, &env);
            let name = format!("{} ({change:?})", case.name);
            assert_conflict(&run, change, &expected, &name);
            assert_eq!(file_state(&config), before, "{name}: config changed");
            assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "{name}");
        }
        clear_reserved(&lab);
    }

    // Every other origin conflicts from an absent and an installed
    // registration; a worktree that does not see it makes its no-op.
    for installed in [false, true] {
        if installed {
            assert_outcome(&lab.run(WORK, Change::Install, &env), "installed", "base");
        }
        let base_rows = lab.reserved(WORK, &env);
        for source in Source::ALL {
            let origin = source.enable(&lab);
            let before = file_state(&config);
            let files: Vec<FileState> = origin.files.iter().map(|file| file_state(file)).collect();
            for change in [Change::Install, Change::Uninstall] {
                let name = format!("{source:?} (installed {installed}, {change:?})");
                let run = lab.run(origin.checkout, change, &origin.env);
                assert_conflict(&run, change, std::slice::from_ref(&origin.blocked), &name);
                assert_eq!(file_state(&config), before, "{name}: config changed");
                assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "{name}");
            }
            if let Some(control) = origin.control {
                let (change, outcome) = if installed {
                    (Change::Install, "already_installed")
                } else {
                    (Change::Uninstall, "not_installed")
                };
                let run = lab.run(control, change, &origin.env);
                assert_outcome(&run, outcome, &format!("{source:?} control in {control}"));
                assert_eq!(file_state(&config), before, "{source:?}: the control wrote");
            }
            let after: Vec<FileState> = origin.files.iter().map(|file| file_state(file)).collect();
            assert_eq!(after, files, "{source:?}: an origin file changed");
            source.disable(&lab, &origin);
            assert_eq!(
                lab.reserved(WORK, &env),
                base_rows,
                "{source:?}: not removed"
            );
        }
    }

    // A malformed included file is git failing, never an absent
    // registration, and leaves the config and directory as they were.
    let broken = lab.common_dir().join("wsx-broken.inc");
    fs::write(&broken, "[hook \"wsx-pre-push\"\n").unwrap();
    lab.git(
        WORK,
        &["config", "--local", "include.path", "wsx-broken.inc"],
    );
    let before = file_state(&config);
    for change in [Change::Install, Change::Uninstall] {
        let run = lab.run(WORK, change, &env);
        let shown = stderr(&run.output);
        assert_eq!(run.output.status.code(), Some(6), "{change:?}: {shown}");
        assert_eq!(run.object["error"]["kind"], "git_failed", "{change:?}");
        assert!(shown.contains("wsx-broken.inc"), "{change:?}: {shown}");
        assert_eq!(file_state(&config), before, "{change:?}: config changed");
        assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "{change:?}");
    }
}

/// Exercise a user hook in a separate repo whose only variable is its name.
/// Inspect the hook list and all local config rows independently of RESERVED_READ.
fn assert_dotted_sibling_lifecycle(name: &str, event: &str) {
    let lab = lab("sibling_lifecycle");
    let env = &lab.fixture.env;
    let config = lab.config();
    let command_key = format!("hook.{name}.command");
    let event_key = format!("hook.{name}.event");
    lab.git(
        WORK,
        &["config", "--local", &command_key, "user-hook-probe"],
    );
    lab.git(WORK, &["config", "--local", &event_key, event]);

    let local_config = || lab.git(WORK, &["config", "--local", "--list", "-z"]);
    let before = local_config();
    let mut with_registration = before.clone();
    for (key, value) in REGISTRATION {
        with_registration.extend_from_slice(format!("{key}\n{value}\0").as_bytes());
    }
    let assert_user_hook_listed = || {
        let hooks = lab.git(WORK, &["hook", "list", event]);
        assert!(
            hooks
                .split(|byte| *byte == b'\n')
                .any(|line| line == name.as_bytes()),
            "{name}: missing from git hook list {event}"
        );
    };
    assert_user_hook_listed();

    let mut previous = file_state(&config);
    for (change, outcome, expected, no_op) in [
        (Change::Install, "installed", &with_registration, false),
        (
            Change::Install,
            "already_installed",
            &with_registration,
            true,
        ),
        (Change::Uninstall, "uninstalled", &before, false),
        (Change::Uninstall, "not_installed", &before, true),
    ] {
        let case = format!("{name} {outcome}");
        let run = lab.run(WORK, change, env);
        assert_outcome(&run, outcome, &case);
        assert!(
            local_config() == *expected,
            "{case}: unexpected local config rows"
        );
        assert_user_hook_listed();
        assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "{case}");
        let current = file_state(&config);
        if no_op {
            assert_eq!(current, previous, "{case}: rewrote config");
        }
        previous = current;
    }
}

// ------------------------------------------------------ locking and rollback

/// How long a test waits for a barrier, a lock or a child before it kills
/// what it started and fails: past the wrapper's own 8 s barrier limit and
/// wsx's 10 s git-child deadline.
const WATCHDOG: Duration = Duration::from_secs(20);

/// How often a test polls a barrier, a lock or a child.
const POLL: Duration = Duration::from_millis(10);

/// The mode the lanes give the config file, which neither a fresh lock nor
/// a fresh file gets under a usual umask, so a publication that loses it is
/// seen.
const CONFIG_MODE: u32 = 0o640;

/// The linked worktree whose installer runs the lanes hold or fail.
const LANE_A: &str = "lane-a";
/// The sibling linked worktree the competing writers and readers run in.
const LANE_B: &str = "lane-b";

/// The fixture `git` a wrapped installer run gets first on its PATH. It
/// runs the real git (`WSX_TEST_REAL_GIT`) and, from variables only that
/// wsx child sees, never a production switch:
///
/// - `WSX_TEST_PAUSE=discover` holds the common-dir read after git answered
///   it, before wsx sees the answer;
/// - `WSX_TEST_PAUSE=edit2` holds the second candidate edit, after the
///   first has run;
/// - `WSX_TEST_FAIL=edit2` fails the second candidate edit, exit 1;
/// - `WSX_TEST_READ=stderr` makes the classifying read exit 1 with a
///   message, and `WSX_TEST_READ=output` exit 1 with a record and none.
///
/// A held child writes `paused-<barrier>` into `WSX_TEST_STATE` and waits
/// at most 8 s for `release` there. A candidate edit that changes the
/// candidate's bytes logs `edit <n> changed the candidate`; the bytes
/// themselves are recorded nowhere.
const WRAPPER: &str = r#"#!/bin/sh
state=$WSX_TEST_STATE
real=$WSX_TEST_REAL_GIT
hold() {
	: > "$state/paused-$1"
	waited=0
	while [ ! -e "$state/release" ]; do
		waited=$((waited + 1))
		if [ "$waited" -gt 400 ]; then
			echo "git wrapper: the $1 barrier was never released" >&2
			exit 125
		fi
		sleep 0.02
	done
}
case " $* " in
*" --git-common-dir "*)
	out=$("$real" "$@") || exit $?
	if [ "${WSX_TEST_PAUSE-}" = discover ]; then hold discover; fi
	printf '%s\n' "$out"
	exit 0
	;;
*" --get-regexp "*)
	case "${WSX_TEST_READ-}" in
	stderr)
		echo 'git wrapper: the reserved read failed on purpose' >&2
		exit 1
		;;
	output)
		printf 'local\0file:.git/config\0hook.wsx-pre-commit.command\nwsx pre-commit\0'
		exit 1
		;;
	esac
	;;
esac
candidate=
previous=
for arg in "$@"; do
	if [ "$previous" = --file ]; then candidate=$arg; fi
	previous=$arg
done
case "$candidate" in
*.wsx-candidate-*)
	edits=$(($(cat "$state/edits" 2>/dev/null || echo 0) + 1))
	echo "$edits" > "$state/edits"
	if [ "$edits" = 2 ]; then
		if [ "${WSX_TEST_PAUSE-}" = edit2 ]; then hold edit2; fi
		if [ "${WSX_TEST_FAIL-}" = edit2 ]; then
			echo 'git wrapper: the second candidate edit failed on purpose' >&2
			exit 1
		fi
	fi
	before=$(cksum < "$candidate")
	"$real" "$@" || exit $?
	after=$(cksum < "$candidate")
	if [ "$before" != "$after" ]; then
		echo "edit $edits changed the candidate" >> "$state/edits.log"
	fi
	exit 0
	;;
esac
exec "$real" "$@"
"#;

/// Where the wrapper holds a wsx run.
#[derive(Clone, Copy, Debug)]
enum Barrier {
    /// After git answered the common-dir read.
    Discover,
    /// Between the first and the second candidate edit.
    Edit2,
}

impl Barrier {
    /// The name the wrapper's marker file carries.
    fn name(self) -> &'static str {
        match self {
            Barrier::Discover => "discover",
            Barrier::Edit2 => "edit2",
        }
    }
}

/// A child the test started in its own process group, stdout and stderr
/// captured: killed with its group and reaped on drop, so a failed
/// assertion leaves no process behind.
struct Proc {
    child: Child,
    name: &'static str,
    root: PathBuf,
    env: Env,
}

impl Proc {
    /// Starts `cmd`, which `command` built with `env`, as `name`.
    fn start(mut cmd: Command, name: &'static str, root: &Path, env: &Env) -> Proc {
        let child = cmd
            .process_group(0)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|err| panic!("spawn {name}: {err}"));
        Proc {
            child,
            name,
            root: root.to_path_buf(),
            env: env.clone(),
        }
    }

    /// Whether the child has not exited yet.
    fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// The child's output once it exits, within `WATCHDOG`.
    fn finish(mut self) -> Output {
        let deadline = Instant::now() + WATCHDOG;
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("poll a child") {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "{} did not exit within {WATCHDOG:?}",
                self.name
            );
            std::thread::sleep(POLL);
        };
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        if let Some(mut pipe) = self.child.stdout.take() {
            pipe.read_to_end(&mut stdout).unwrap();
        }
        if let Some(mut pipe) = self.child.stderr.take() {
            pipe.read_to_end(&mut stderr).unwrap();
        }
        Output {
            status,
            stdout,
            stderr,
        }
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        if self.running() {
            let group = format!("-{}", self.child.id());
            let _ = command("kill", &self.root, &self.env)
                .args(["-s", "KILL", "--", &group])
                .status();
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// A wrapped installer run in flight, with its wrapper state directory.
struct InFlight {
    proc: Proc,
    state: PathBuf,
    change: Change,
    checkout: &'static str,
}

impl InFlight {
    /// Waits until the wrapper holds wsx at `barrier`; wsx exiting first,
    /// or not arriving within `WATCHDOG`, fails the test.
    fn wait_held(&mut self, barrier: Barrier) {
        let marker = self.state.join(format!("paused-{}", barrier.name()));
        let deadline = Instant::now() + WATCHDOG;
        while !marker.exists() {
            assert!(
                self.proc.running(),
                "wsx exited before the {} barrier",
                barrier.name()
            );
            assert!(
                Instant::now() < deadline,
                "wsx never reached the {} barrier",
                barrier.name()
            );
            std::thread::sleep(POLL);
        }
    }

    /// Lets the held child go on.
    fn release(&self) {
        fs::write(self.state.join("release"), b"").unwrap();
    }

    /// What the wrapper logged of the candidate edits so far.
    fn edits_log(&self) -> String {
        fs::read_to_string(self.state.join("edits.log")).unwrap_or_default()
    }

    /// The finished run.
    fn finish(self) -> Run {
        let output = self.proc.finish();
        checked_run(output, self.change, self.checkout)
    }
}

/// The device and inode `path` names itself, not following a symlink, or
/// `None` when nothing is there.
fn lock_identity(path: &Path) -> Option<(u64, u64)> {
    fs::symlink_metadata(path)
        .ok()
        .map(|metadata| (metadata.dev(), metadata.ino()))
}

/// What no installer run may change: the hidden and tracked hook files,
/// `LANE_A`'s `config.worktree` and `work`'s status.
#[derive(Debug, PartialEq, Eq)]
struct Surroundings {
    files: Vec<(PathBuf, FileState)>,
    status: Vec<u8>,
}

impl Lab {
    /// The wrapper's directory, written on first use.
    fn wrapper_dir(&self) -> PathBuf {
        let dir = self.fixture.root.join("git-wrapper");
        let script = dir.join("git");
        if !script.exists() {
            fs::create_dir_all(&dir).unwrap();
            fs::write(&script, WRAPPER).unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        dir
    }

    /// A fresh wrapper state directory and the environment of a wrapped
    /// run: the wrapper first on PATH, its state, the real git and `vars`.
    fn wrapped_env(&self, vars: &[(&str, &str)]) -> (PathBuf, Env) {
        let run = self.runs.get() + 1;
        self.runs.set(run);
        let state = self.fixture.root.join(format!("wrapper-state-{run}"));
        fs::create_dir(&state).unwrap();
        let exec_path = self.git(WORK, &["--exec-path"]);
        let real = Path::new(OsStr::from_bytes(exec_path.trim_ascii_end())).join("git");
        let path = self
            .fixture
            .env
            .iter()
            .find(|(key, _)| key == "PATH")
            .map(|(_, value)| value.clone())
            .expect("the fixture sets PATH");
        let mut search = self.wrapper_dir().into_os_string();
        search.push(":");
        search.push(&path);
        let mut add: Vec<(&str, &OsStr)> = vec![
            ("PATH", &search),
            ("WSX_TEST_STATE", state.as_os_str()),
            ("WSX_TEST_REAL_GIT", real.as_os_str()),
        ];
        add.extend(vars.iter().map(|(key, value)| (*key, OsStr::new(value))));
        let env = env_with(&self.fixture.env, &["PATH"], &add);
        (state, env)
    }

    /// Starts a wrapped `wsx install-hooks` for `change` in `checkout`.
    fn start(&self, checkout: &'static str, change: Change, vars: &[(&str, &str)]) -> InFlight {
        let (state, env) = self.wrapped_env(vars);
        let mut cmd = command(WSX, &self.fixture.checkout(checkout), &env);
        cmd.args(change.argv());
        InFlight {
            proc: Proc::start(cmd, "wsx install-hooks", &self.fixture.root, &env),
            state,
            change,
            checkout,
        }
    }

    /// Whether the records under the reserved names, from one `git config`
    /// read in `checkout`, are the registration: `false` for none, `true`
    /// for exactly the four, once each, at scope `local`. Any other
    /// snapshot, a partial registration in particular, fails the test.
    fn registered(&self, checkout: &str, case: &str) -> bool {
        let rows = self.reserved(checkout, &self.fixture.env);
        if rows.is_empty() {
            return false;
        }
        let seen: Vec<(&str, Option<&str>, &str)> = rows
            .iter()
            .map(|row| (row.key.as_str(), row.value.as_deref(), row.scope.as_str()))
            .collect();
        let expected: Vec<(&str, Option<&str>, &str)> = REGISTRATION
            .iter()
            .map(|(key, value)| (*key, Some(*value), "local"))
            .collect();
        assert_eq!(
            seen, expected,
            "{case}: a snapshot that is neither the whole registration nor none"
        );
        true
    }

    /// A native `git config --local <key> <value>` in `checkout`.
    fn native_set(&self, checkout: &str, key: &str, value: &str) -> Output {
        self.git_env(
            checkout,
            &["config", "--local", key, value],
            &self.fixture.env,
        )
    }

    /// Runs the plain installer in `work` when the registration is not
    /// already `wanted`.
    fn ensure_registered(&self, wanted: bool) {
        if self.registered(LANE_B, "ensure") != wanted {
            let (change, outcome) = if wanted {
                (Change::Install, "installed")
            } else {
                (Change::Uninstall, "uninstalled")
            };
            assert_outcome(
                &self.run(WORK, change, &self.fixture.env),
                outcome,
                "ensure",
            );
        }
    }

    /// What no installer run may change, now.
    fn surroundings(&self) -> Surroundings {
        let common = self.common_dir();
        let files = [
            common.join("hooks/pre-commit"),
            self.fixture.checkout(WORK).join(".githooks/pre-commit"),
            common
                .join("worktrees")
                .join(LANE_A)
                .join("config.worktree"),
        ];
        Surroundings {
            files: files
                .into_iter()
                .map(|path| {
                    let state = file_state(&path);
                    (path, state)
                })
                .collect(),
            status: self.git(
                WORK,
                &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
            ),
        }
    }
}

/// `run` refused because `lock` exists, with the retry advice.
fn assert_locked(run: &Run, lock: &Path, change: Change, case: &str) {
    let shown = stderr(&run.output);
    assert_eq!(run.output.status.code(), Some(1), "{case}: {shown}");
    assert_eq!(run.object["outcome"], "refused", "{case}");
    assert_eq!(run.object["refusal"]["kind"], "locked", "{case}");
    assert_eq!(
        run.object["refusal"]["lock"],
        lock.to_str().unwrap(),
        "{case}"
    );
    let retry = match change {
        Change::Install => "Run wsx install-hooks again once it finishes",
        Change::Uninstall => "Run wsx install-hooks --uninstall again once it finishes",
    };
    for hint in [retry, "check for active Git writers and WSX installers"] {
        assert!(shown.contains(hint), "{case}: no {hint:?}: {shown}");
    }
}

/// WSX holds the lock: for an install from absent, then an uninstall, a
/// wrapped run in `LANE_A` is held between its candidate edits after the
/// first edit changed the candidate. The live config at `target` is
/// untouched and a one-read snapshot from `LANE_B` still shows the old
/// complete state; a native `git config --local` from `LANE_B` refuses
/// against `lock` without taking it. Released, wsx publishes, the lock is
/// gone, the mode is kept, and the native writer's retry succeeds and its
/// edit survives.
fn wsx_wins_over_native(lab: &Lab, target: &Path, lock: &Path, tag: &str) {
    let around = lab.surroundings();
    for (change, outcome, was) in [
        (Change::Install, "installed", false),
        (Change::Uninstall, "uninstalled", true),
    ] {
        let case = format!("{tag} {change:?}");
        assert_eq!(lab.registered(LANE_B, &case), was, "{case}: preflight");
        let before = file_state(target);
        let mut wsx = lab.start(LANE_A, change, &[("WSX_TEST_PAUSE", "edit2")]);
        wsx.wait_held(Barrier::Edit2);
        assert_eq!(wsx.edits_log(), "edit 1 changed the candidate\n", "{case}");
        let held = lock_identity(lock).unwrap_or_else(|| panic!("{case}: no lock is held"));
        assert_eq!(
            fs::metadata(lock).unwrap().mode() & 0o077,
            0,
            "{case}: lock is accessible to others"
        );
        assert_eq!(
            lab.registered(LANE_B, &case),
            was,
            "{case}: between the candidate edits"
        );
        assert_eq!(file_state(target), before, "{case}: published early");
        let key = format!("wsx-native.{}", change.action());
        let refused = lab.native_set(LANE_B, &key, "kept");
        assert_ne!(
            refused.status.code(),
            Some(0),
            "{case}: the native writer was not refused"
        );
        assert!(
            stderr(&refused).contains("could not lock config file"),
            "{case}: {}",
            stderr(&refused)
        );
        assert_eq!(lock_identity(lock), Some(held), "{case}: the lock changed");
        wsx.release();
        assert_outcome(&wsx.finish(), outcome, &case);
        assert_eq!(lab.registered(LANE_B, &case), !was, "{case}: published");
        assert_ne!(
            lock_identity(target),
            Some(held),
            "{case}: published the public lock inode"
        );
        assert_eq!(lock_identity(lock), None, "{case}: the lock outlived wsx");
        assert_eq!(
            fs::metadata(target).unwrap().mode() & 0o7777,
            CONFIG_MODE,
            "{case}: the config's mode"
        );
        assert_eq!(
            leftovers_in(target.parent().unwrap()),
            Vec::<String>::new(),
            "{case}"
        );
        let retried = lab.native_set(LANE_B, &key, "kept");
        assert_eq!(
            retried.status.code(),
            Some(0),
            "{case}: the native retry: {}",
            stderr(&retried)
        );
        assert_eq!(
            lab.registered(LANE_B, &case),
            !was,
            "{case}: after the retry"
        );
    }
    for action in ["install", "uninstall"] {
        let key = format!("wsx-native.{action}");
        assert_eq!(
            lab.git(LANE_A, &["config", "--get", &key]),
            b"kept\n",
            "{tag}: {key} was lost"
        );
    }
    assert_eq!(lab.surroundings(), around, "{tag}");
}

/// A native writer holds the lock: wsx is held after its common-dir read,
/// the config becomes a FIFO, and git's section writer on that target takes
/// its lock and blocks opening the file. wsx, released, refuses at once
/// without touching the native lock. The writer, fed the original bytes,
/// publishes a regular file with the FIFO's mode, and a fresh wsx run then
/// installs and keeps the native edit.
fn native_wins_over_wsx(lab: &Lab) {
    let case = "native wins";
    let config = lab.config();
    let lock = lab.common_dir().join("config.lock");
    let root = &lab.fixture.root;
    let env = &lab.fixture.env;
    lab.git(
        WORK,
        &["config", "--local", "wsx-probe.section-key", "moved"],
    );
    assert!(!lab.registered(LANE_B, case), "{case}: preflight");
    let saved = root.join("config.original");
    fs::write(&saved, fs::read(&config).unwrap()).unwrap();

    let mut wsx = lab.start(LANE_A, Change::Install, &[("WSX_TEST_PAUSE", "discover")]);
    wsx.wait_held(Barrier::Discover);
    fs::remove_file(&config).unwrap();
    let made = command("mkfifo", root, env)
        .args(["-m", "640"])
        .arg(&config)
        .status()
        .unwrap();
    assert!(made.success(), "{case}: mkfifo");
    let mut writer = command("git", root, env);
    writer.args(["config", "--file"]).arg(&config).args([
        "--rename-section",
        "wsx-probe",
        "wsx-probe-renamed",
    ]);
    let mut native = Proc::start(writer, "git config --rename-section", root, env);
    let deadline = Instant::now() + WATCHDOG;
    let held = loop {
        if let Some(identity) = lock_identity(&lock) {
            break identity;
        }
        assert!(native.running(), "{case}: git exited before locking");
        assert!(Instant::now() < deadline, "{case}: git never locked");
        std::thread::sleep(POLL);
    };

    wsx.release();
    let started = Instant::now();
    let run = wsx.finish();
    let waited = started.elapsed();
    assert_locked(&run, &lock, Change::Install, case);
    assert!(
        waited < Duration::from_secs(5),
        "{case}: the refusal took {waited:?}"
    );
    assert_eq!(
        lock_identity(&lock),
        Some(held),
        "{case}: wsx touched the lock"
    );
    assert!(native.running(), "{case}: git did not wait for its input");

    let mut feed = command("sh", root, env);
    feed.args(["-c", r#"exec cat -- "$1" > "$2""#, "sh"])
        .arg(&saved)
        .arg(&config);
    let fed = Proc::start(feed, "the FIFO writer", root, env).finish();
    assert!(fed.status.success(), "{case}: {}", stderr(&fed));
    let renamed = native.finish();
    assert_eq!(
        renamed.status.code(),
        Some(0),
        "{case}: {}",
        stderr(&renamed)
    );
    let metadata = fs::symlink_metadata(&config).unwrap();
    assert!(metadata.file_type().is_file(), "{case}: not a regular file");
    assert_eq!(metadata.mode() & 0o7777, CONFIG_MODE, "{case}: mode");
    assert_eq!(lock_identity(&lock), None, "{case}: git left its lock");
    let moved = ["config", "--get", "wsx-probe-renamed.section-key"];
    assert_eq!(lab.git(WORK, &moved), b"moved\n", "{case}: the rename");

    assert_outcome(&lab.run(LANE_A, Change::Install, env), "installed", case);
    assert!(lab.registered(LANE_B, case), "{case}: the retry");
    assert_eq!(lab.git(WORK, &moved), b"moved\n", "{case}: the native edit");
    assert_eq!(
        fs::metadata(&config).unwrap().mode() & 0o7777,
        CONFIG_MODE,
        "{case}: the retry's mode"
    );
}

/// Two installer runs from sibling worktrees: the first, held between its
/// candidate edits, wins; the second refuses on its lock without touching
/// it and sees the old complete state; the winner publishes, and the
/// loser's retry then makes its own change, or its no-op.
fn wsx_races(lab: &Lab) {
    let config = lab.config();
    let lock = lab.common_dir().join("config.lock");
    let env = &lab.fixture.env;
    for (case, was, winner, won, loser, retried) in [
        (
            "uninstall first",
            true,
            Change::Uninstall,
            "uninstalled",
            Change::Install,
            "installed",
        ),
        (
            "install first",
            false,
            Change::Install,
            "installed",
            Change::Uninstall,
            "uninstalled",
        ),
        (
            "duplicate install",
            false,
            Change::Install,
            "installed",
            Change::Install,
            "already_installed",
        ),
    ] {
        lab.ensure_registered(was);
        assert_eq!(lab.registered(LANE_B, case), was, "{case}: preflight");
        let mut first = lab.start(LANE_A, winner, &[("WSX_TEST_PAUSE", "edit2")]);
        first.wait_held(Barrier::Edit2);
        let held = lock_identity(&lock).unwrap_or_else(|| panic!("{case}: no lock"));
        let second = lab.run(LANE_B, loser, env);
        assert_locked(&second, &lock, loser, case);
        assert_eq!(lock_identity(&lock), Some(held), "{case}: the loser's lock");
        assert_eq!(lab.registered(LANE_B, case), was, "{case}: between edits");
        first.release();
        assert_outcome(&first.finish(), won, case);
        let now = winner == Change::Install;
        assert_eq!(
            lab.registered(LANE_B, case),
            now,
            "{case}: winner published"
        );
        let published = file_state(&config);
        assert_outcome(&lab.run(LANE_B, loser, env), retried, case);
        assert_eq!(
            lab.registered(LANE_B, case),
            loser == Change::Install,
            "{case}: the retry"
        );
        if retried == "already_installed" {
            assert_eq!(file_state(&config), published, "{case}: the no-op wrote");
        }
        assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "{case}");
    }
}

/// A candidate edit failing after the first changed the candidate, for an
/// uninstall and an install, exits 6 with the live config's bytes, inode
/// and mode, the registration and the surroundings unchanged and no owned
/// lock or candidate left. A foreign lock is refused and kept byte for
/// byte until its holder removes it. A classifying read that exits 1 with
/// a message or with output is git failing, never an absent registration.
fn rollback(lab: &Lab) {
    let config = lab.config();
    let lock = lab.common_dir().join("config.lock");
    let env = &lab.fixture.env;
    for (change, was) in [(Change::Uninstall, true), (Change::Install, false)] {
        let case = format!("failed {change:?}");
        lab.ensure_registered(was);
        let before = file_state(&config);
        let around = lab.surroundings();
        let flight = lab.start(LANE_A, change, &[("WSX_TEST_FAIL", "edit2")]);
        let state = flight.state.clone();
        let run = flight.finish();
        let shown = stderr(&run.output);
        assert_eq!(run.output.status.code(), Some(6), "{case}: {shown}");
        assert_eq!(run.object["error"]["kind"], "git_failed", "{case}");
        assert!(
            shown.contains("the second candidate edit failed on purpose"),
            "{case}: {shown}"
        );
        assert_eq!(
            fs::read_to_string(state.join("edits.log")).unwrap(),
            "edit 1 changed the candidate\n",
            "{case}"
        );
        assert_eq!(file_state(&config), before, "{case}: the live config");
        assert_eq!(lab.registered(LANE_B, &case), was, "{case}");
        assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "{case}");
        assert_eq!(lab.surroundings(), around, "{case}");
    }

    let case = "foreign lock";
    fs::write(&lock, b"held by another process\n").unwrap();
    let held = (lock_identity(&lock), fs::read(&lock).unwrap());
    let before = file_state(&config);
    for change in [Change::Install, Change::Uninstall] {
        assert_locked(&lab.run(LANE_A, change, env), &lock, change, case);
        assert_eq!(
            (lock_identity(&lock), fs::read(&lock).unwrap()),
            held,
            "{case}: {change:?} touched the lock"
        );
        assert_eq!(file_state(&config), before, "{case}: {change:?}");
    }
    fs::remove_file(&lock).unwrap();
    assert_outcome(&lab.run(LANE_A, Change::Install, env), "installed", case);

    for mode in ["stderr", "output"] {
        let case = format!("classifying read {mode}");
        let before = file_state(&config);
        let run = lab
            .start(LANE_A, Change::Install, &[("WSX_TEST_READ", mode)])
            .finish();
        let shown = stderr(&run.output);
        assert_eq!(run.output.status.code(), Some(6), "{case}: {shown}");
        assert_eq!(run.object["error"]["kind"], "git_failed", "{case}");
        assert_eq!(file_state(&config), before, "{case}: config changed");
        assert!(lab.registered(LANE_B, &case), "{case}");
        assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "{case}");
    }
}

/// HOOK-01, D-02 (11-03 Task 2): the installer and git's own config writers
/// serialize on git's lock for the common config, from linked worktrees,
/// and a reader never sees a partial registration.
///
/// - WSX wins, both verbs: held between its candidate edits, wsx keeps the
///   lock; a real `git config --local` from a sibling worktree refuses and
///   succeeds on retry once wsx publishes, its edit kept.
/// - Native wins: git's section writer holds the lock while blocked on a
///   FIFO config; wsx refuses at once, leaves that lock alone, and its
///   retry installs over git's published edit.
/// - WSX races: install first, uninstall first and a duplicate install
///   from sibling worktrees resolve in winner/loser order, each snapshot
///   whole or empty.
/// - Rollback: a failed second candidate edit, for each verb, leaves the
///   live config's bytes, inode and mode, the hook files, worktree config
///   and status, and no owned lock or candidate; a foreign lock is kept;
///   a failed classifying read is git failing.
/// - The WSX-wins lane again over a symlinked common config: the lock is
///   the target's, and the symlink stays a symlink to the same target.
#[test]
fn registration_serializes_and_rolls_back() {
    let mut lab = lab("serializes_and_rolls_back");
    lab.fixture
        .write(WORK, b".githooks/pre-commit", b"#!/bin/sh\nexit 0\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore: add a tracked hook\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.add_worktree(LANE_A, "wt/lane-a");
    lab.add_worktree(LANE_B, "wt/lane-b");
    let common = lab.common_dir();
    let hidden = common.join("hooks/pre-commit");
    fs::write(&hidden, b"#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o755)).unwrap();
    lab.git(
        WORK,
        &["config", "--local", "extensions.worktreeConfig", "true"],
    );
    lab.git(
        LANE_A,
        &["config", "--worktree", "wsx-probe.worktree", "kept"],
    );
    let config = lab.config();
    fs::set_permissions(&config, fs::Permissions::from_mode(CONFIG_MODE)).unwrap();
    assert!(!lab.registered(LANE_B, "fixture"));

    let lock = common.join("config.lock");
    wsx_wins_over_native(&lab, &config, &lock, "plain");

    let before = file_state(&config);
    let mut wsx = lab.start(LANE_A, Change::Install, &[("WSX_TEST_PAUSE", "edit2")]);
    wsx.wait_held(Barrier::Edit2);
    fs::remove_file(&lock).unwrap();
    fs::write(&lock, b"replacement lock\n").unwrap();
    let replacement = file_state(&lock);
    wsx.release();
    let refused = wsx.finish();
    let shown = stderr(&refused.output);
    assert_eq!(refused.output.status.code(), Some(6), "{shown}");
    assert!(shown.contains("the config lock was replaced"), "{shown}");
    assert_eq!(file_state(&config), before);
    assert_eq!(file_state(&lock), replacement);
    fs::remove_file(&lock).unwrap();
    assert!(lab.owned_leftovers().is_empty());

    native_wins_over_wsx(&lab);
    wsx_races(&lab);
    rollback(&lab);

    lab.ensure_registered(false);
    let shared = lab.fixture.root.join("shared-config");
    fs::create_dir(&shared).unwrap();
    let target = shared.join("config");
    fs::rename(&config, &target).unwrap();
    std::os::unix::fs::symlink(&target, &config).unwrap();
    wsx_wins_over_native(&lab, &target, &shared.join("config.lock"), "symlinked");
    let link = fs::symlink_metadata(&config).unwrap();
    assert!(link.file_type().is_symlink(), "the symlink was replaced");
    assert_eq!(fs::read_link(&config).unwrap(), target);
    assert_eq!(lab.owned_leftovers(), Vec::<String>::new(), "symlinked");
}
