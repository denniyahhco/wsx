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

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Output;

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
            Change::Install => "then run wsx install-hooks again",
            Change::Uninstall => "then run wsx install-hooks --uninstall again",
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

    /// Entries of the config file's directory that only an installer run
    /// owns: its lock and its candidates.
    fn owned_leftovers(&self) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(self.common_dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name == "config.lock" || name.contains(".wsx-candidate-"))
            .collect();
        found.sort();
        found
    }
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
    for hint in ["git config --unset-all <key>", change.rerun()] {
        assert!(shown.contains(hint), "{case}: no {hint:?}: {shown}");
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
