//! Black-box tests for `wsx init`'s preview (plan 12-01, INIT-01, INIT-02):
//! a workspace branch with no `.wsx.conf` is previewed from argv to the
//! human report and the init.v1 JSON object, writing nothing.
//!
//! Black box: each test drives the built `wsx` and real git, and reads only
//! wsx's exit code, stdout and stderr and git's own view of the repository.
//!
//! Isolation: every test builds its fixture in its own
//! `harness-init-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the hermetic
//! environment; a child's environment is changed only with `Command::env` on
//! that child.

use std::process::Output;

use serde_json::{Map, Value, json};

use crate::env::{ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{Fixture, RepoConfig, WORK};

/// The `wsx` binary cargo built for this test run.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

/// A fixture and the scenario tree holding it, removed when this is dropped
/// (fields drop in order, so the fixture goes first).
struct Lab {
    fixture: Fixture,
    _dirs: ScenarioDirs,
}

/// `config` in its own `harness-init-<name>-` tree. Every caller passes an
/// uninitialized preset: init's subject is a workspace with no manifest.
fn lab(name: &str, config: RepoConfig) -> Lab {
    let dirs = ScenarioDirs::new("init", name).unwrap_or_else(|err| panic!("{err}"));
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture = Fixture::new(&dirs, env, config).unwrap_or_else(|err| panic!("{err}"));
    Lab {
        fixture,
        _dirs: dirs,
    }
}

impl Lab {
    /// Runs git in `checkout` and returns its stdout; a failing git fails
    /// the test.
    fn git(&self, checkout: &str, args: &[&str]) -> Vec<u8> {
        self.fixture
            .git_ok(checkout, args)
            .unwrap_or_else(|err| panic!("{err}"))
    }

    /// The commit `full_ref` names, as hex.
    fn tip(&self, full_ref: &str) -> String {
        let out = self.git(WORK, &["rev-parse", "--verify", full_ref]);
        String::from_utf8(out)
            .expect("rev-parse prints hex")
            .trim_end()
            .to_owned()
    }
}

/// Runs the built `wsx` with `args` in `checkout`, in the fixture's
/// environment.
fn run_plain(lab: &Lab, checkout: &str, args: &[&str]) -> Output {
    command(WSX, &lab.fixture.checkout(checkout), &lab.fixture.env)
        .args(args)
        .output()
        .expect("spawn the wsx binary")
}

/// Runs the built `wsx` with `args`, which hold `--json`, in `checkout`,
/// and reads its stdout as one JSON object on one line.
fn run(lab: &Lab, checkout: &str, args: &[&str]) -> (Output, Map<String, Value>) {
    let output = run_plain(lab, checkout, args);
    let object = one_object(&output);
    (output, object)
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
        "stdout is not one line: {}; stderr: {}",
        output.stdout.escape_ascii(),
        stderr(output)
    );
    match serde_json::from_slice::<Value>(&output.stdout) {
        Ok(Value::Object(object)) => object,
        other => panic!("stdout is not one JSON object: {other:?}"),
    }
}

/// The workspace branch of `lab` gains `scratch/notes.md`, changes
/// `src/a.txt` and deletes `README.md` in one commit, beside the
/// layout's own added `notes/todo.md`.
fn diverge(lab: &mut Lab) {
    let fixture = &mut lab.fixture;
    fixture
        .write(WORK, b"scratch/notes.md", b"scratch\n")
        .unwrap_or_else(|err| panic!("{err}"));
    fixture
        .write(WORK, b"src/a.txt", b"a, changed on the workspace\n")
        .unwrap_or_else(|err| panic!("{err}"));
    fixture
        .remove(WORK, b"README.md")
        .unwrap_or_else(|err| panic!("{err}"));
    fixture
        .commit(WORK, b"chore(ws): diverge\n")
        .unwrap_or_else(|err| panic!("{err}"));
}

/// The declarations the first preview run gives.
const DECLARED: [&str; 6] = [
    "--push-remote",
    "origin",
    "--only",
    "scratch",
    "--modified",
    "src/a.txt",
];

/// The suggestions the first run names, in difference order.
const SUGGESTED: [&str; 4] = ["--modified", "README.md", "--only", "notes/todo.md"];

/// An uninitialized workspace previewed from argv to JSON: every added,
/// modified and deleted path between the integration tip and the workspace
/// tip, in path byte order with its status and classification, each
/// setting with its source, the integration ref and commit compared, the
/// proposal bytes and the next command. Not ready (exit 1) while two paths
/// are unclassified; ready (exit 0) once their suggestions are added. The
/// human runs give the same exits and print the proposal bytes and one line
/// per differing path.
#[test]
fn preview_lists_every_difference() {
    let mut lab = lab(
        "preview_lists_every_difference",
        RepoConfig::no_gsd()
            .uninitialized()
            .with_local_config("wsx.baseRemote", "origin"),
    );
    diverge(&mut lab);
    let develop = lab.tip("refs/remotes/origin/develop");
    let workspace = lab.tip("refs/heads/workspace/dev");

    let mut first: Vec<&str> = vec!["init", "--json"];
    first.extend(DECLARED);
    let (output, object) = run(&lab, WORK, &first);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["command"], "init");
    assert_eq!(object["mode"], "preview");
    assert_eq!(object["outcome"], "not_ready");
    assert_eq!(
        object["settings"],
        json!({
            "workspace_branch": {"value": "workspace/dev", "source": "inferred"},
            "base_ref": {"value": "develop", "source": "inferred"},
            "base_remote": {"value": "origin", "source": "config"},
            "push_remote": {"value": "origin", "source": "flag"},
        })
    );
    assert_eq!(
        object["integration"],
        json!({"branch": "develop", "ref": "refs/remotes/origin/develop", "tip": develop})
    );
    assert_eq!(
        object["workspace"],
        json!({"branch": "workspace/dev", "tip": workspace})
    );
    assert_eq!(
        object["differences"],
        json!([
            {"path": "README.md", "status": "deleted", "classification": "unclassified",
             "entry": null, "suggestion": "--modified README.md"},
            {"path": "notes/todo.md", "status": "added", "classification": "unclassified",
             "entry": null, "suggestion": "--only notes/todo.md"},
            {"path": "scratch/notes.md", "status": "added", "classification": "only",
             "entry": "scratch", "suggestion": null},
            {"path": "src/a.txt", "status": "modified", "classification": "modified",
             "entry": "src/a.txt", "suggestion": null},
        ])
    );
    assert_eq!(object["invalid"], json!([]));
    assert_eq!(object["proposal"], "only scratch\nmodified src/a.txt\n");
    assert_eq!(object["existing_manifest"], Value::Null);
    assert_eq!(
        object["next"],
        "wsx init --push-remote origin --only scratch --modified src/a.txt --modified README.md \
         --only notes/todo.md"
    );

    let mut second = first.clone();
    second.extend(SUGGESTED);
    let (output, object) = run(&lab, WORK, &second);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    assert_eq!(object["invalid"], json!([]));
    let differences = object["differences"].as_array().expect("an array");
    assert_eq!(differences.len(), 4, "{differences:?}");
    assert!(
        differences
            .iter()
            .all(|difference| difference["classification"] != "unclassified"),
        "{differences:?}"
    );
    assert_eq!(
        object["proposal"],
        "only notes/todo.md\nonly scratch\nmodified README.md\nmodified src/a.txt\n"
    );

    let mut human: Vec<&str> = vec!["init"];
    human.extend(DECLARED);
    let output = run_plain(&lab, WORK, &human);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "stderr: {text}");
    assert!(
        text.contains("\nonly scratch\nmodified src/a.txt\n"),
        "the proposal bytes: {text}"
    );
    for line in [
        "wsx init:   deleted README.md: unclassified (declare: --modified README.md)",
        "wsx init:   added notes/todo.md: unclassified (declare: --only notes/todo.md)",
        "wsx init:   added scratch/notes.md: only scratch",
        "wsx init:   modified src/a.txt: modified src/a.txt",
    ] {
        assert_eq!(
            text.lines().filter(|seen| *seen == line).count(),
            1,
            "{line:?} once in: {text}"
        );
    }
    human.extend(SUGGESTED);
    let output = run_plain(&lab, WORK, &human);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
}
