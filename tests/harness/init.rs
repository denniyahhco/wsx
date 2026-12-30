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

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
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

fn run_holder_inspection(
    lab: &Lab,
    rendered: &str,
    holder: &str,
    decoy: &str,
    args: &[&str],
) -> Output {
    let path = lab.fixture.checkout(holder);
    let path = path.to_str().expect("UTF-8 holder");
    let quoted = format!("'{}'", path.replace('\'', r"'\''"));
    let args = args.join(" ");
    let (git_start, end) = [quoted.as_str(), path]
        .into_iter()
        .find_map(|word| {
            let command = format!("git -C {word} {args}");
            rendered
                .find(&command)
                .map(|start| (start, start + command.len()))
        })
        .unwrap_or_else(|| panic!("missing holder command for {args}: {rendered}"));
    let prefix = &rendered[..git_start];
    let start = prefix
        .rfind("env -u ")
        .filter(|&at| {
            let words: Vec<_> = prefix[at..].split_ascii_whitespace().skip(1).collect();
            let (options, remainder) = words.as_chunks::<2>();
            remainder.is_empty()
                && options
                    .iter()
                    .all(|[flag, name]| *flag == "-u" && name.starts_with("GIT_"))
        })
        .unwrap_or(git_start);
    let actual = &rendered[start..end];
    let decoy_path = lab.fixture.checkout(decoy);
    let git_dir = String::from_utf8(lab.git(decoy, &["rev-parse", "--absolute-git-dir"]))
        .expect("decoy git dir");
    let git_dir = Path::new(git_dir.trim_end());
    let mut child = command("/bin/sh", &decoy_path, &lab.fixture.env);
    child.args(["-c", actual]);
    let control = child.output().expect("run the rendering without overrides");
    let actual = child
        .env("GIT_DIR", git_dir)
        .env("GIT_WORK_TREE", &decoy_path)
        .env("GIT_INDEX_FILE", git_dir.join("index"))
        .output()
        .expect("run the rendering under caller overrides");
    assert_eq!(
        actual.status.code(),
        control.status.code(),
        "caller overrides changed the inspection result"
    );
    assert_eq!(
        actual.stdout, control.stdout,
        "caller overrides redirected the holder inspection"
    );
    actual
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

/// A 64-bit FNV-1a hash, so a failed comparison names a file's bytes
/// without printing them.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Every entry under `dir`, recursively, keyed by its path relative to
/// `dir`: `None` for a directory, a file's length and FNV hash otherwise
/// (a symlink's target bytes for a symlink).
fn inventory(dir: &Path) -> BTreeMap<PathBuf, Option<(usize, u64)>> {
    fn walk(root: &Path, dir: &Path, entries: &mut BTreeMap<PathBuf, Option<(usize, u64)>>) {
        let listing =
            fs::read_dir(dir).unwrap_or_else(|err| panic!("list {}: {err}", dir.display()));
        for entry in listing {
            let path = entry.expect("a directory entry").path();
            let relative = path
                .strip_prefix(root)
                .expect("under the root")
                .to_path_buf();
            let metadata = fs::symlink_metadata(&path)
                .unwrap_or_else(|err| panic!("stat {}: {err}", path.display()));
            if metadata.file_type().is_symlink() {
                let target = fs::read_link(&path).expect("read a symlink");
                let bytes = target.as_os_str().as_encoded_bytes();
                entries.insert(relative, Some((bytes.len(), fnv(bytes))));
            } else if metadata.is_dir() {
                entries.insert(relative, None);
                walk(root, &path, entries);
            } else {
                let bytes =
                    fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
                entries.insert(relative, Some((bytes.len(), fnv(&bytes))));
            }
        }
    }
    let mut entries = BTreeMap::new();
    walk(dir, dir, &mut entries);
    entries
}

/// Everything a write by `wsx init` could change, read without git's
/// optional locks: the refs with their targets, every file under the common
/// directory, and for each worktree its index bytes, its staged entries and
/// its status, ignored and untracked files included.
/// Byte outputs are kept escaped and file bytes as length and FNV hash, so a
/// failed comparison reads as text.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    refs: String,
    common: BTreeMap<PathBuf, Option<(usize, u64)>>,
    worktrees: Vec<WorktreeState>,
}

/// One worktree's index file (length and FNV hash), staged entries and
/// status, the outputs escaped.
#[derive(Debug, PartialEq, Eq)]
struct WorktreeState {
    index: (usize, u64),
    staged: String,
    status: String,
}

/// `bytes` escaped as ASCII.
fn escaped(bytes: &[u8]) -> String {
    bytes.escape_ascii().to_string()
}

impl Lab {
    /// The repository's common directory, absolute.
    fn common_dir(&self) -> PathBuf {
        let out = self.git(
            WORK,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        );
        PathBuf::from(String::from_utf8(out).expect("a UTF-8 path").trim_end())
    }

    /// The snapshot of `checkouts` and the repository they share.
    fn snapshot(&self, checkouts: &[&str]) -> Snapshot {
        let refs = self.git(
            WORK,
            &[
                "--no-optional-locks",
                "for-each-ref",
                "--format=%(objectname) %(refname) %(symref)",
            ],
        );
        let worktrees = checkouts
            .iter()
            .map(|checkout| {
                let index = self.git(
                    checkout,
                    &["rev-parse", "--path-format=absolute", "--git-path", "index"],
                );
                let index =
                    PathBuf::from(String::from_utf8(index).expect("a UTF-8 path").trim_end());
                let bytes = fs::read(&index)
                    .unwrap_or_else(|err| panic!("read {}: {err}", index.display()));
                WorktreeState {
                    index: (bytes.len(), fnv(&bytes)),
                    staged: escaped(
                        &self.git(checkout, &["--no-optional-locks", "ls-files", "-s", "-z"]),
                    ),
                    status: escaped(&self.git(
                        checkout,
                        &[
                            "--no-optional-locks",
                            "status",
                            "--porcelain=v2",
                            "--ignored",
                            "--untracked-files=all",
                            "-z",
                        ],
                    )),
                }
            })
            .collect();
        Snapshot {
            refs: escaped(&refs),
            common: inventory(&self.common_dir()),
            worktrees,
        }
    }

    /// Fails the test if the common directory holds a lock file or any path
    /// under `wsx/init`.
    fn assert_no_lock_or_init_path(&self, after: &str) {
        let found: Vec<PathBuf> = inventory(&self.common_dir())
            .into_keys()
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "lock")
                    || path.to_string_lossy().contains("wsx/init")
            })
            .collect();
        assert!(found.is_empty(), "after {after}: {found:?}");
    }
}

/// The checkout the linked worktree of `preview_writes_nothing` lives in.
const LINKED: &str = "linked";

/// The preview writes nothing (INIT-01, D-01): with the workspace branch
/// checked out in a linked worktree that has a staged and an unstaged
/// change, five previews (human, `--dry-run`, `--json`, declared, and from
/// the linked worktree) leave the refs, every file under the common
/// directory, each worktree's index and its status byte for byte as they
/// were, and no lock file or `wsx/init` path appears after any run.
#[test]
fn preview_writes_nothing() {
    let lab = lab(
        "preview_writes_nothing",
        RepoConfig::no_gsd().uninitialized(),
    );
    let linked = lab.fixture.checkout(LINKED);
    let linked = linked.to_str().expect("a UTF-8 scenario path");
    lab.git(WORK, &["checkout", "--quiet", "--detach"]);
    lab.git(
        WORK,
        &["worktree", "add", "--quiet", linked, "workspace/dev"],
    );
    lab.fixture
        .write(LINKED, b"src/a.txt", b"a, staged\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(LINKED, &["add", "src/a.txt"]);
    lab.fixture
        .write(LINKED, b"README.md", b"readme, unstaged\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let checkouts = [WORK, LINKED];
    let before = lab.snapshot(&checkouts);
    lab.assert_no_lock_or_init_path("setup");
    let runs: [(&str, &[&str], i32); 5] = [
        (WORK, &["init"], 1),
        (WORK, &["init", "--dry-run"], 1),
        (WORK, &["init", "--json"], 1),
        (WORK, &["init", "--json", "--only", "notes"], 0),
        (LINKED, &["init", "--json", "--only", "notes"], 0),
    ];
    for (checkout, args, exit) in runs {
        let output = run_plain(&lab, checkout, args);
        assert_eq!(
            output.status.code(),
            Some(exit),
            "{args:?} in {checkout}: stderr: {}",
            stderr(&output)
        );
        lab.assert_no_lock_or_init_path(&format!("{args:?} in {checkout}"));
    }
    assert_eq!(lab.snapshot(&checkouts), before);
}

/// The exit code docs/exit-codes.md gives the error kind `kind`: its row in
/// the Kinds table names a class, and that class's row in the Classes table
/// holds the code.
fn documented_exit(kind: &str) -> i64 {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/exit-codes.md");
    let doc =
        fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let rows: Vec<Vec<&str>> = doc
        .lines()
        .filter(|line| line.starts_with('|'))
        .map(|line| line.trim_matches('|').split('|').map(str::trim).collect())
        .collect();
    let wanted = format!("`{kind}`");
    let class = rows
        .iter()
        .find(|row| row.len() == 2 && row[0] == wanted)
        .map(|row| row[1])
        .unwrap_or_else(|| panic!("docs/exit-codes.md has no row for {wanted}"));
    rows.iter()
        .find(|row| row.len() >= 3 && row[1] == class)
        .and_then(|row| row[0].parse().ok())
        .unwrap_or_else(|| panic!("docs/exit-codes.md has no code for the class {class}"))
}

/// `object`'s error message; fails the test when there is none.
fn error_message(object: &Map<String, Value>) -> String {
    object["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("no error message in {object:?}"))
        .to_owned()
}

/// The workspace candidate boundary (D-02, INIT-01): two candidates, and
/// then none, stop init with exit 3 and kind `workspace_candidates`, a
/// message naming the candidates and `wsx init --workspace`, while
/// `wsx check` keeps the model's own message naming `wsx.sourceBranch`.
/// Control: naming the branch with `--workspace` runs the preview.
#[test]
fn two_candidates_need_workspace_flag() {
    let lab = lab(
        "two_candidates_need_workspace_flag",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(WORK, &["branch", "personal/other"]);
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    assert_eq!(object["error"]["kind"], "workspace_candidates");
    let message = error_message(&object);
    for wanted in ["personal/other", "workspace/dev", "wsx init --workspace"] {
        assert!(message.contains(wanted), "{wanted:?} in: {message}");
    }
    let (output, object) = run(&lab, WORK, &["check", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    let message = error_message(&object);
    assert!(
        message.contains("git config --local wsx.sourceBranch")
            && !message.contains("wsx init --workspace"),
        "check's message: {message}"
    );
    let (output, _) = run(
        &lab,
        WORK,
        &["init", "--json", "--workspace", "workspace/dev"],
    );
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));

    lab.git(WORK, &["branch", "-D", "personal/other"]);
    lab.git(WORK, &["branch", "-m", "workspace/dev", "feature/x"]);
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    assert_eq!(object["error"]["kind"], "workspace_candidates");
    let message = error_message(&object);
    assert!(
        message.contains("wsx init --workspace"),
        "no candidate: {message}"
    );
    let (output, _) = run(&lab, WORK, &["init", "--json", "--workspace", "feature/x"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
}

/// A remote-prefixed `--base-ref` (D-03): with the literal integration ref
/// missing and `refs/remotes/upstream/develop` present, `--base-ref
/// upstream/develop` is a usage error naming the bare form. Control: once a
/// branch literally named `upstream/develop` is fetched, the same flags
/// read it literally.
#[test]
fn remote_prefixed_base_ref_is_a_usage_error() {
    let lab = lab(
        "remote_prefixed_base_ref_is_a_usage_error",
        RepoConfig::no_gsd()
            .uninitialized()
            .with_remotes("upstream", "origin"),
    );
    let args = [
        "init",
        "--json",
        "--base-remote",
        "upstream",
        "--base-ref",
        "upstream/develop",
    ];
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert_eq!(object["error"]["kind"], "usage");
    let message = error_message(&object);
    assert!(
        message.contains("--base-remote upstream --base-ref develop"),
        "the bare form in: {message}"
    );

    lab.git(
        WORK,
        &[
            "push",
            "--quiet",
            "upstream",
            "refs/remotes/upstream/develop:refs/heads/upstream/develop",
        ],
    );
    lab.git(WORK, &["fetch", "--quiet", "upstream"]);
    let (output, object) = run(&lab, WORK, &args);
    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "stderr: {}",
        stderr(&output)
    );
    assert_eq!(
        object["integration"]["ref"],
        "refs/remotes/upstream/upstream/develop"
    );
}

/// Init never fetches (D-04): with `refs/remotes/origin/develop` deleted
/// while the remote still has `develop`, `--base-ref develop` fails with
/// `base_ref_missing` and its documented exit code, and the ref is still
/// absent afterwards.
#[test]
fn missing_integration_ref_fails_without_fetching() {
    let lab = lab(
        "missing_integration_ref_fails_without_fetching",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(WORK, &["update-ref", "-d", "refs/remotes/origin/develop"]);
    let (output, object) = run(&lab, WORK, &["init", "--json", "--base-ref", "develop"]);
    let documented = documented_exit("base_ref_missing");
    assert_eq!(object["error"]["kind"], "base_ref_missing");
    assert_eq!(
        output.status.code().map(i64::from),
        Some(documented),
        "stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["error"]["exit_code"], documented);
    let left = lab.git(WORK, &["for-each-ref", "refs/remotes/origin/develop"]);
    assert!(
        left.is_empty(),
        "refs/remotes/origin/develop came back: {}",
        escaped(&left)
    );
    let remote = lab.git(
        "remotes/origin.git",
        &["for-each-ref", "--format=%(refname)", "refs/heads/develop"],
    );
    assert_eq!(
        remote, b"refs/heads/develop\n",
        "the remote still has develop"
    );
}

/// The key named `name` in `object`'s `keys`; fails the test when absent.
fn key_named<'a>(object: &'a Map<String, Value>, name: &str) -> &'a Value {
    object["keys"]
        .as_array()
        .expect("keys is an array")
        .iter()
        .find(|key| key["key"] == name)
        .unwrap_or_else(|| panic!("no key {name} in {:?}", object["keys"]))
}

/// A workspace branch at the integration tip (INIT-01 adjacency and empty):
/// the preview is ready with exit 0, no difference, no invalid declaration
/// and an empty proposal, which the human output names on its own line.
#[test]
fn preview_with_no_differences() {
    let lab = lab(
        "preview_with_no_differences",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(
        WORK,
        &["branch", "workspace/empty", "refs/remotes/origin/develop"],
    );
    let args = ["init", "--json", "--workspace", "workspace/empty"];
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    assert_eq!(object["workspace"]["tip"], object["integration"]["tip"]);
    assert_eq!(object["differences"], json!([]));
    assert_eq!(object["invalid"], json!([]));
    assert_eq!(object["proposal"], "");
    assert_eq!(
        object["next"],
        "wsx init --apply --workspace workspace/empty"
    );

    let output = run_plain(
        &lab,
        WORK,
        &args[..1]
            .iter()
            .chain(&args[2..])
            .copied()
            .collect::<Vec<_>>(),
    );
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {text}");
    assert_eq!(
        text.lines()
            .filter(|line| *line == "wsx init: proposal: empty manifest (0 bytes)")
            .count(),
        1,
        "the empty proposal's line once in: {text}"
    );
}

/// An integration branch the workspace branch has not merged (D-24): the
/// preview shows the integration's new path as deleted and unclassified,
/// `integration_merged` false, and its next step is a plain git merge of
/// `origin/develop` in the workspace's worktree, which the human report names
/// too. Control:
/// after that merge the path no longer differs and the next step is the
/// flag suggestion again.
#[test]
fn unmerged_integration_names_a_plain_merge() {
    let mut lab = lab(
        "unmerged_integration_names_a_plain_merge",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"src/b.txt", b"b\n")?;
            fixture.commit(scratch, b"feat: add b\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["integration_merged"], false);
    let differences = object["differences"].as_array().expect("an array");
    assert!(
        differences.contains(&json!({"path": "src/b.txt", "status": "deleted",
            "classification": "unclassified", "entry": null,
            "suggestion": "--modified src/b.txt"})),
        "{differences:?}"
    );
    assert_eq!(object["next"], merge_in(&lab, WORK));
    let output = run_plain(&lab, WORK, &["init"]);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "stderr: {text}");
    assert!(
        text.lines()
            .any(|line| line == format!("wsx init: next: {}", merge_in(&lab, WORK))),
        "the merge as the next step in: {text}"
    );
    assert!(
        text.lines()
            .any(|line| line.contains("wsx sync cannot run before init")
                && line.ends_with(&merge_in(&lab, WORK))),
        "the reason to merge first in: {text}"
    );

    lab.fixture
        .git_tick(WORK, ["merge", "--quiet", "--no-edit", "origin/develop"])
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["integration_merged"], true);
    let differences = object["differences"].as_array().expect("an array");
    assert!(
        differences
            .iter()
            .all(|difference| difference["path"] != "src/b.txt"),
        "{differences:?}"
    );
    assert_eq!(object["next"], "wsx init --only notes/todo.md");
    let text = stderr(&run_plain(&lab, WORK, &["init"]));
    assert!(
        !text.contains(" merge "),
        "merge guidance after the merge: {text}"
    );
}

/// The merge of `refs/remotes/origin/develop` that init prints while the workspace branch
/// is checked out in `checkout`.
fn merge_in(lab: &Lab, checkout: &str) -> String {
    let checkout = lab.fixture.checkout(checkout);
    format!(
        "git -C {} merge refs/remotes/origin/develop",
        checkout.display()
    )
}

/// ER-19: init run in a worktree on another branch prints the merge for the
/// worktree that holds the workspace branch, in the preview and in the refusal
/// of `--apply`. Pasted where init ran, it merges into the workspace branch and
/// leaves the other one alone. With the workspace branch checked out nowhere,
/// there is no command, and the fix is in words. A branch and a tag that are
/// named `origin/develop` are not what the command merges (RR-07).
#[test]
fn the_merge_acts_on_the_workspace_branch_wherever_it_is() {
    let mut lab = lab(
        "the_merge_acts_on_the_workspace_branch_wherever_it_is",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"src/b.txt", b"b\n")?;
            fixture.commit(scratch, b"feat: add b\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    let held = "holder";
    lab.git(WORK, &["switch", "--quiet", "-c", "other"]);
    let path = lab.fixture.checkout(held);
    let path = path.to_str().expect("a UTF-8 path");
    lab.git(WORK, &["worktree", "add", "--quiet", path, "workspace/dev"]);
    let preview = [
        &["init", "--json", "--workspace", "workspace/dev"][..],
        &["--push-remote", "origin", "--only", "notes"],
        &["--modified", "src/b.txt"],
    ]
    .concat();
    let apply = [&preview[..], &["--apply"]].concat();
    let tip = |branch: &str| lab.git(WORK, &["rev-parse", branch]);

    let command = merge_in(&lab, held);
    let (_, object) = run(&lab, WORK, &preview);
    assert_eq!(object["next"], command, "{object:?}");
    let refusal = refused_apply(&lab, &apply, "integration_not_merged");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains(&format!("({command})")), "{message}");

    lab.git(WORK, &["switch", "--quiet", "--detach"]);
    lab.git(held, &["switch", "--quiet", "--detach"]);
    let (_, object) = run(&lab, WORK, &preview);
    assert_eq!(object["next"], Value::Null, "{object:?}");
    let refusal = refused_apply(&lab, &apply, "integration_not_merged");
    let message = refusal["message"].as_str().expect("a message");
    let words = "by hand, in a worktree where you have checked the workspace branch out";
    assert!(message.contains(words), "{message}");
    let text = stderr(&run_plain(
        &lab,
        WORK,
        &["init", "--workspace", "workspace/dev"],
    ));
    assert!(text.contains(words), "{text}");
    assert!(!text.contains("git "), "{text}");
    // A bisect of another branch holds that one alone.
    lab.git(held, &["switch", "--quiet", "other"]);
    lab.git(held, &["bisect", "start"]);
    lab.git(held, &["switch", "--quiet", "--detach"]);
    let refusal = refused_apply(&lab, &apply, "integration_not_merged");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains(words), "{message}");
    lab.git(held, &["bisect", "reset"]);
    lab.git(held, &["switch", "--quiet", "--detach"]);
    lab.git(WORK, &["switch", "--quiet", "other"]);
    lab.git(held, &["switch", "--quiet", "workspace/dev"]);

    // A worktree whose directory is gone holds the branch still, and the
    // command would fail there.
    let away = lab.fixture.checkout("away");
    std::fs::rename(lab.fixture.checkout(held), &away).expect("move the worktree away");
    // git checks the branch out nowhere else until the worktree is removed
    // (RR-11), which it does not do to a locked one.
    let said = |words: &[&str]| {
        let (_, object) = run(&lab, WORK, &preview);
        assert_eq!(object["next"], Value::Null, "{object:?}");
        let refusal = refused_apply(&lab, &apply, "integration_not_merged");
        let message = refusal["message"].as_str().expect("a message");
        for word in words {
            assert!(message.contains(word), "{word}: {message}");
        }
        assert_eq!(message.contains("unlock"), words.contains(&"unlock"));
    };
    said(&[
        "is missing",
        "If it was moved, run git worktree repair",
        "run git worktree remove with its old path",
    ]);
    lab.git(WORK, &["worktree", "lock", path]);
    said(&[
        "is missing",
        "git worktree repair",
        "unlock",
        "then git worktree remove",
    ]);
    // Another clone at the path is not the worktree, though it is on a branch
    // of the same name (RR-08), and neither is a directory git refuses.
    lab.git(
        WORK,
        &["clone", "--quiet", "--branch", "workspace/dev", ".", path],
    );
    said(&[
        "does not find it",
        "git worktree list",
        "git worktree repair",
    ]);
    std::fs::remove_dir_all(path).expect("remove the clone");
    std::fs::create_dir(path).expect("create a directory");
    std::fs::write(lab.fixture.checkout(held).join(".git"), "gitdir: /none\n").expect("write .git");
    said(&["does not find it"]);
    std::fs::remove_dir_all(path).expect("remove the directory");
    lab.git(WORK, &["worktree", "unlock", path]);
    let switched = lab.fixture.git(WORK, ["switch", "workspace/dev"]);
    let switched = switched.expect("spawn git switch");
    assert_eq!(switched.status.code(), Some(128), "control: git refuses");
    // The repair the text names gives the moved worktree back, and its command.
    let moved = away.to_str().expect("a UTF-8 path");
    lab.git(WORK, &["worktree", "repair", moved]);
    let (_, object) = run(&lab, WORK, &preview);
    assert_eq!(object["next"], merge_in(&lab, "away"), "{object:?}");
    std::fs::rename(&away, lab.fixture.checkout(held)).expect("put the worktree back");
    lab.git(WORK, &["worktree", "repair", path]);

    // A rebase or a bisect there detaches HEAD and holds the branch still.
    lab.git(held, &["bisect", "start"]);
    lab.git(held, &["switch", "--quiet", "--detach"]);
    said(&["bisect that holds the workspace branch", "git bisect reset"]);
    lab.git(held, &["bisect", "reset"]);
    let stopped = lab
        .fixture
        .git(held, ["rebase", "--exec", "false", "HEAD~1"]);
    assert!(!stopped.expect("spawn git rebase").status.success());
    said(&[
        "rebase that holds the workspace branch",
        "git worktree list",
    ]);
    let switched = lab.fixture.git(WORK, ["switch", "workspace/dev"]);
    let switched = switched.expect("spawn git switch");
    assert_eq!(switched.status.code(), Some(128), "control: git refuses");
    lab.git(held, &["rebase", "--abort"]);

    lab.git(WORK, &["branch", "origin/develop", "workspace/dev"]);
    lab.git(WORK, &["tag", "origin/develop", "workspace/dev"]);
    let other = tip("other");
    let pasted = crate::env::command("sh", &lab.fixture.checkout(WORK), &lab.fixture.env)
        .args(["-ec", &format!("GIT_EDITOR=true {command}")])
        .output()
        .expect("spawn sh");
    assert!(pasted.status.success(), "{}", stderr(&pasted));
    assert_eq!(tip("other"), other, "the branch init ran on");
    lab.git(
        WORK,
        &[
            "merge-base",
            "--is-ancestor",
            "refs/remotes/origin/develop",
            "workspace/dev",
        ],
    );
    let (_, object) = run(&lab, WORK, &preview);
    assert_eq!(object["integration_merged"], true, "{object:?}");
}

/// FR-02: what init says to do about a deleted worktree frees the workspace
/// branch and leaves alone a worktree that was only moved, with what is staged
/// in it. Control: `git worktree prune` would drop that one too. A worktree that
/// lost its `.git` file is not called missing (FR-06), and what init says gives
/// it back.
#[test]
fn the_advice_for_a_deleted_worktree_keeps_a_moved_one() {
    let mut lab = lab(
        "the_advice_for_a_deleted_worktree_keeps_a_moved_one",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"src/b.txt", b"b\n")?;
            fixture.commit(scratch, b"feat: add b\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    lab.git(WORK, &["switch", "--quiet", "-c", "other"]);
    let paths = ["holder", "old", "new"].map(|name| lab.fixture.checkout(name));
    let [holder, old, new] = paths
        .each_ref()
        .map(|path| path.to_str().expect("a UTF-8 path"));
    let add = ["worktree", "add", "--quiet"];
    lab.git(WORK, &[&add[..], &[holder, "workspace/dev"]].concat());
    lab.git(WORK, &[&add[..], &["-b", "moved", old]].concat());
    std::fs::write(paths[1].join("staged.txt"), "staged\n").expect("write a file");
    lab.git("old", &["add", "staged.txt"]);
    let args = [
        &["init", "--json", "--workspace", "workspace/dev"][..],
        &["--push-remote", "origin", "--only", "notes"],
        &["--modified", "src/b.txt", "--apply"],
    ]
    .concat();
    let said = |lab: &Lab, words: &str| {
        let refusal = refused_apply(lab, &args, "integration_not_merged");
        let message = refusal["message"].as_str().expect("a message");
        assert!(message.contains(words), "{message}");
    };

    std::fs::remove_file(paths[0].join(".git")).expect("remove the .git file");
    said(&lab, "has no .git file");
    lab.git(WORK, &["worktree", "repair"]);
    said(&lab, &format!("({})", merge_in(&lab, "holder")));

    // Something else at the path is not called the worktree, and git removes no
    // worktree while it is there.
    let aside = lab.fixture.checkout("aside");
    std::fs::rename(&paths[0], &aside).expect("move the holder away");
    for (file, locked) in [(true, false), (false, true)] {
        if locked {
            lab.git(WORK, &["worktree", "lock", holder]);
        }
        if file {
            std::fs::write(&paths[0], "").expect("write a file at the path");
        } else {
            std::fs::create_dir(&paths[0]).expect("create a directory at the path");
        }
        said(&lab, "If it is something else, move it away first");
        said(
            &lab,
            if locked {
                "run git worktree unlock and then git worktree remove"
            } else {
                "if it was deleted, run git worktree remove"
            },
        );
        let removed = lab.fixture.git(WORK, ["worktree", "remove", holder]);
        let removed = removed.expect("spawn git worktree remove");
        assert_eq!(removed.status.code(), Some(128), "control: git refuses");
        if file {
            std::fs::remove_file(&paths[0]).expect("remove the file");
        } else {
            std::fs::remove_dir(&paths[0]).expect("remove the directory");
        }
        if locked {
            lab.git(WORK, &["worktree", "unlock", holder]);
        }
    }
    // A path that cannot be followed is no failure of init's.
    std::os::unix::fs::symlink(&paths[0], &paths[0]).expect("link the path to itself");
    said(&lab, "git does not find it");
    std::fs::remove_file(&paths[0]).expect("remove the link");
    said(&lab, "is missing");
    std::fs::rename(&aside, &paths[0]).expect("put the holder back");

    std::fs::rename(&paths[1], &paths[2]).expect("move a worktree");
    std::fs::remove_dir_all(&paths[0]).expect("delete the holder");
    let prune = [
        "worktree",
        "prune",
        "--dry-run",
        "--verbose",
        "--expire=now",
    ];
    let pruned = lab.fixture.git(WORK, prune).expect("spawn git");
    let pruned = [pruned.stdout, pruned.stderr].concat();
    let pruned = String::from_utf8_lossy(&pruned);
    assert!(pruned.contains("worktrees/old"), "control: {pruned}");
    said(&lab, "run git worktree remove with its old path");
    lab.git(WORK, &["worktree", "remove", holder]);
    lab.git(WORK, &["switch", "--quiet", "workspace/dev"]);
    lab.git(WORK, &["worktree", "repair", new]);
    let staged = lab.git("new", &["diff", "--cached", "--name-only"]);
    assert_eq!(String::from_utf8_lossy(&staged), "staged.txt\n");
}

/// An integration branch the workspace branch has not merged, with every
/// difference declared (CR-01, D-24, INIT-01, INIT-03): the preview is
/// `not_ready` with exit 1, `integration_merged` false, no invalid
/// declaration, no unclassified difference and the merge of `origin/develop`
/// next; `--apply` with the same flags refuses `integration_not_merged`
/// naming `origin/develop`, writing nothing and no wsx key. Control: after
/// that merge the preview is ready with `integration_merged` true, the
/// apply gives `applied` and `wsx check` passes.
#[test]
fn declared_unmerged_integration_is_not_ready() {
    let mut lab = lab(
        "declared_unmerged_integration_is_not_ready",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"src/b.txt", b"b\n")?;
            fixture.commit(scratch, b"feat: add b\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    let declared: Vec<&str> = holder_preview()
        .into_iter()
        .chain(["--modified", "src/b.txt"])
        .collect();
    let (output, object) = run(&lab, WORK, &declared);
    assert_eq!(output.status.code(), Some(1), "{object:?}");
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(object["integration_merged"], false);
    assert_eq!(object["invalid"], json!([]));
    let differences = object["differences"].as_array().expect("an array");
    assert!(
        differences
            .iter()
            .all(|difference| difference["classification"] != "unclassified"),
        "{differences:?}"
    );
    assert_eq!(object["next"], merge_in(&lab, WORK));

    let apply: Vec<&str> = HOLDER_ARGS
        .iter()
        .copied()
        .chain(["--modified", "src/b.txt"])
        .collect();
    let refusal = refused_apply(&lab, &apply, "integration_not_merged");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains("origin/develop"), "{message}");
    assert!(!has_wsx_key(&lab), "a wsx key was written");

    lab.fixture
        .git_tick(WORK, ["merge", "--quiet", "--no-edit", "origin/develop"])
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &holder_preview());
    assert_eq!(output.status.code(), Some(0), "{object:?}");
    assert_eq!(object["outcome"], "ready", "{object:?}");
    assert_eq!(object["integration_merged"], true);
    lab.applied("merging origin/develop");
    let check = run_plain(&lab, WORK, &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "stderr: {}", stderr(&check));
}

/// D-36 (#140): the `integration_not_merged` refusal and the preview before
/// it print the merge command only with a target that is one quoted shell word and
/// that git would not read as an option, which the full ref never is. With a base remote whose name starts
/// with `-`, or holds shell syntax, no printed line carries the name in a form
/// a shell would act on: each line of both outputs, the message and `next`,
/// pasted into a shell, leaves the marker file unmade. Control: a remote named
/// `upstream` gets the merge of its ref unquoted, and a line with the raw
/// name, as display quoting would print it, makes the file.
#[test]
fn unmerged_integration_prints_no_raw_remote_in_a_command() {
    const DASHED: &str = "-x;touch${IFS}PWNED;";
    const SYNTAX: &str = "x;touch${IFS}PWNED;";
    let cases = [
        (
            "dashed",
            DASHED,
            "merge 'refs/remotes/-x;touch${IFS}PWNED;/develop'",
        ),
        (
            "syntax",
            SYNTAX,
            "merge 'refs/remotes/x;touch${IFS}PWNED;/develop'",
        ),
        ("plain", "upstream", "merge refs/remotes/upstream/develop"),
    ];
    for (case, remote, merge) in cases {
        let mut lab = lab(
            &format!("unmerged_integration_remote_{case}"),
            RepoConfig::no_gsd().uninitialized(),
        );
        lab.fixture
            .advance_remote("origin", "develop", |fixture, scratch| {
                fixture.write(scratch, b"src/b.txt", b"b\n")?;
                fixture.commit(scratch, b"feat: add b\n")
            })
            .unwrap_or_else(|err| panic!("{err}"));
        lab.git(WORK, &["fetch", "--quiet", "origin"]);
        // The same remote under the case's name, as a config file can name it.
        let url = lab.git(WORK, &["remote", "get-url", "origin"]);
        let url = String::from_utf8(url).expect("a UTF-8 url");
        let key = format!("remote.{remote}.url");
        lab.git(WORK, &["config", "--local", &key, url.trim_end()]);
        let develop = format!("refs/remotes/{remote}/develop");
        lab.git(
            WORK,
            &["update-ref", &develop, "refs/remotes/origin/develop"],
        );
        lab.git(WORK, &["config", "--local", "wsx.baseRemote", remote]);
        let flags = ["--push-remote", "origin", "--only", "notes"];
        let declared = ["--modified", "src/b.txt"];
        let args = |first: &[&'static str]| -> Vec<&str> {
            first.iter().copied().chain(flags).chain(declared).collect()
        };

        let (_, preview) = run(&lab, WORK, &args(&["init", "--json"]));
        assert_eq!(
            preview.get("outcome"),
            Some(&json!("not_ready")),
            "{case}: {preview:?}"
        );
        let work = lab.fixture.checkout(WORK);
        let merge = format!("git -C {} {merge}", work.display());
        assert_eq!(preview["next"], json!(merge), "{case}");
        let refusal = refused_apply(
            &lab,
            &args(&["init", "--apply", "--json"]),
            "integration_not_merged",
        );
        let message = refusal["message"].as_str().expect("a message").to_owned();
        let mut printed = vec![message];
        printed.extend(preview["next"].as_str().map(str::to_owned));
        for first in [&["init"][..], &["init", "--apply"]] {
            let text = stderr(&run_plain(&lab, WORK, &args(first)));
            printed.extend(text.lines().map(str::to_owned));
        }
        let merges: Vec<&String> = printed
            .iter()
            .filter(|line| line.contains("git -C ") || line.contains("git merge"))
            .collect();
        assert!(merges.len() >= 3, "{case}: {printed:?}");
        for line in merges {
            assert!(line.contains(&merge), "{case}: {line}");
        }
        let scratch = lab.fixture.root.join("paste");
        std::fs::create_dir_all(&scratch).expect("create the paste directory");
        let paste = |line: &str| {
            command("sh", &scratch, &lab.fixture.env)
                .args(["-c", line])
                .output()
                .expect("spawn sh");
            let made = scratch.join("PWNED").exists();
            let _ = std::fs::remove_file(scratch.join("PWNED"));
            made
        };
        for line in &printed {
            assert!(!paste(line), "{case}: pasting made the file: {line}");
        }
        assert_eq!(
            paste(&format!("git merge {remote}/develop")),
            remote != "upstream",
            "{case}: control"
        );
    }
}

/// A tracked hook that is not executable (D-23) is information only: a
/// fully declared preview stays ready with exit 0, `hooks.problems` holds
/// its `hook_not_executable` entry, and the human report lists it under an
/// information heading. Control: committed executable, the list is empty
/// and the preview is still ready.
#[test]
fn hook_problems_do_not_block_a_ready_preview() {
    use std::os::unix::fs::PermissionsExt;

    let mut lab = lab(
        "hook_problems_do_not_block_a_ready_preview",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .write(WORK, b".githooks/pre-commit", b"#!/bin/sh\nexit 0\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): add a hook\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let mode = lab.git(WORK, &["ls-tree", "HEAD", ".githooks/pre-commit"]);
    assert!(mode.starts_with(b"100644 "), "{}", escaped(&mode));
    lab.git(WORK, &["config", "--local", "core.hooksPath", ".githooks"]);
    let args = ["init", "--json", "--only", ".githooks", "--only", "notes"];
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    let problems = object["hooks"]["problems"].as_array().expect("an array");
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0]["kind"], "hook_not_executable");
    let human: Vec<&str> = args
        .iter()
        .copied()
        .filter(|arg| *arg != "--json")
        .collect();
    let output = run_plain(&lab, WORK, &human);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {text}");
    let heading = text
        .lines()
        .position(|line| line.starts_with("wsx init: information"))
        .unwrap_or_else(|| panic!("no information heading in: {text}"));
    assert!(
        text.lines().nth(heading + 1).is_some_and(
            |line| line.contains("hook not committed executable: .githooks/pre-commit")
        ),
        "the hook under the heading in: {text}"
    );
    let verdict = String::from_utf8_lossy(&output.stdout);
    assert!(
        verdict.starts_with("wsx init: ready:"),
        "the verdict on stdout: {verdict}"
    );

    let hook = lab.fixture.checkout(WORK).join(".githooks/pre-commit");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|err| panic!("chmod {}: {err}", hook.display()));
    lab.fixture
        .commit(WORK, b"chore(ws): make the hook executable\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let mode = lab.git(WORK, &["ls-tree", "HEAD", ".githooks/pre-commit"]);
    assert!(mode.starts_with(b"100755 "), "{}", escaped(&mode));
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    assert_eq!(object["hooks"]["problems"], json!([]));
}

/// Remotes that resolve to nothing ([auto], 12-01): with no `origin` and no
/// key, both remotes show a null value with source `none`, their keys are
/// `unresolved` and the integration branch is the local `develop`; fully
/// declared, the preview is ready, and the human report says how to name
/// each remote. Control: with both remote flags, both sources are `flag`,
/// both keys `write` and the integration ref is the base remote's.
#[test]
fn unresolved_remote_is_shown_and_not_written() {
    let lab = lab(
        "unresolved_remote_is_shown_and_not_written",
        RepoConfig::no_gsd()
            .uninitialized()
            .with_remotes("upstream", "fork"),
    );
    let args = ["init", "--json", "--only", "notes"];
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    for (setting, key) in [
        ("base_remote", "wsx.baseRemote"),
        ("push_remote", "wsx.pushRemote"),
    ] {
        assert_eq!(
            object["settings"][setting],
            json!({"value": null, "source": "none"}),
            "{setting}"
        );
        assert_eq!(key_named(&object, key)["state"], "unresolved", "{key}");
    }
    assert_eq!(object["integration"]["ref"], "refs/heads/develop");
    let output = run_plain(&lab, WORK, &["init", "--only", "notes"]);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {text}");
    for line in [
        "wsx init: base remote none (not written; name one with --base-remote)",
        "wsx init: push remote none (not written; name one with --push-remote)",
    ] {
        assert!(text.lines().any(|seen| seen == line), "{line:?} in: {text}");
    }

    let mut flagged = args.to_vec();
    flagged.extend(["--base-remote", "upstream", "--push-remote", "fork"]);
    let (output, object) = run(&lab, WORK, &flagged);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    for (setting, key) in [
        ("base_remote", "wsx.baseRemote"),
        ("push_remote", "wsx.pushRemote"),
    ] {
        assert_eq!(object["settings"][setting]["source"], "flag", "{setting}");
        assert_eq!(key_named(&object, key)["state"], "write", "{key}");
    }
    assert_eq!(
        object["integration"]["ref"],
        "refs/remotes/upstream/develop"
    );
}

/// The agents and gsd presets (D-09, D-07, D-21): a devflow workspace that
/// adds `.cursor/rules.md` and `AGENTS.md`, and modifies the `CLAUDE.md`
/// the integration branch gained and it merged, previews with both presets:
/// the proposal holds `only` entries for `.cursor`, `.planning` and
/// `AGENTS.md`, never the integration's `CLAUDE.md`, which stays an
/// unclassified modification beside `.workspace-divergence`, and the next
/// command repeats both presets in argv order. A preset named twice, and an
/// unknown preset, are usage errors.
#[test]
fn preset_proposes_only_absent_names() {
    let mut lab = lab(
        "preset_proposes_only_absent_names",
        RepoConfig::devflow().uninitialized(),
    );
    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"CLAUDE.md", b"shared instructions\n")?;
            fixture.commit(scratch, b"docs: add shared instructions\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    lab.fixture
        .git_tick(WORK, ["merge", "--quiet", "--no-edit", "origin/develop"])
        .unwrap_or_else(|err| panic!("{err}"));
    for (path, content) in [
        (&b".cursor/rules.md"[..], &b"rules\n"[..]),
        (b"AGENTS.md", b"agents\n"),
        (b"CLAUDE.md", b"workspace instructions\n"),
    ] {
        lab.fixture
            .write(WORK, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    lab.fixture
        .commit(WORK, b"chore(ws): add agent files\n")
        .unwrap_or_else(|err| panic!("{err}"));

    let args = ["init", "--json", "--preset", "agents", "--preset", "gsd"];
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready");
    assert_eq!(object["integration_merged"], true);
    assert_eq!(object["invalid"], json!([]));
    assert_eq!(
        object["proposal"],
        "only .cursor\nonly .planning\nonly AGENTS.md\n"
    );
    let differences = object["differences"].as_array().expect("an array");
    for expected in [
        json!({"path": ".workspace-divergence", "status": "added",
            "classification": "unclassified", "entry": null,
            "suggestion": "--only .workspace-divergence"}),
        json!({"path": "CLAUDE.md", "status": "modified",
            "classification": "unclassified", "entry": null,
            "suggestion": "--modified CLAUDE.md"}),
        json!({"path": "AGENTS.md", "status": "added", "classification": "only",
            "entry": "AGENTS.md", "suggestion": null}),
        json!({"path": ".cursor/rules.md", "status": "added", "classification": "only",
            "entry": ".cursor", "suggestion": null}),
    ] {
        assert!(
            differences.contains(&expected),
            "{expected} in {differences:?}"
        );
    }
    assert_eq!(
        object["next"],
        "wsx init --preset agents --preset gsd --only .workspace-divergence --modified CLAUDE.md"
    );

    for (args, problem) in [
        (
            &["init", "--preset", "gsd", "--preset", "gsd"][..],
            "--preset gsd is given more than once",
        ),
        (
            &["init", "--preset", "bogus"],
            "unknown preset bogus; presets: agents, gsd",
        ),
    ] {
        let output = run_plain(&lab, WORK, args);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(2), "{args:?}: stderr: {text}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(text.contains(problem), "{problem:?} in: {text}");
    }
}

/// The agents preset and the two agent directories (D-30, D-07): a no-GSD
/// workspace adding `.claude/notes.md`, `.codex/notes.md`,
/// `.claude-notes/x.md` and `AGENTS.md` previews the proposal `only
/// .claude`, `only .codex`, `only AGENTS.md`; `.claude-notes`, which only
/// starts with a preset name, stays unclassified. Control: once the
/// integration branch carries `.claude`, the preset drops it like any
/// shared name.
#[test]
fn agents_preset_proposes_agent_directories() {
    let mut lab = lab(
        "agents_preset_proposes_agent_directories",
        RepoConfig::no_gsd().uninitialized(),
    );
    for (path, content) in [
        (&b".claude/notes.md"[..], &b"claude notes\n"[..]),
        (b".codex/notes.md", b"codex notes\n"),
        (b".claude-notes/x.md", b"not an agent directory\n"),
        (b"AGENTS.md", b"agents\n"),
    ] {
        lab.fixture
            .write(WORK, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    lab.fixture
        .commit(WORK, b"chore(ws): add agent directories\n")
        .unwrap_or_else(|err| panic!("{err}"));

    let args = ["init", "--json", "--preset", "agents"];
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["invalid"], json!([]));
    assert_eq!(
        object["proposal"],
        "only .claude\nonly .codex\nonly AGENTS.md\n"
    );
    let differences = object["differences"].as_array().expect("an array");
    let adjacent = differences
        .iter()
        .find(|difference| difference["path"] == ".claude-notes/x.md")
        .unwrap_or_else(|| panic!(".claude-notes/x.md in {differences:?}"));
    assert_eq!(adjacent["classification"], "unclassified", "{adjacent}");
    assert_eq!(adjacent["entry"], Value::Null, "{adjacent}");

    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b".claude/commands/x.md", b"shared command\n")?;
            fixture.commit(scratch, b"chore: share an agent command\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    lab.fixture
        .git_tick(WORK, ["merge", "--quiet", "--no-edit", "origin/develop"])
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["invalid"], json!([]));
    assert_eq!(object["proposal"], "only .codex\nonly AGENTS.md\n");
}

/// An edited proposal passed back (D-10, D-21): a devflow workspace that
/// also adds `-notes`, which no flag can declare, previews with
/// `--preset gsd`; its proposal, with `only .workspace-divergence` and
/// `only -notes` appended and saved to a file, is ready through
/// `--manifest` (exit 0), proposed byte for byte, with `-notes` classified
/// `only`. Control: without the `-notes` line the preview is not ready,
/// names no next command, and the human report gives the missing line to
/// add to the file.
#[test]
fn edited_manifest_round_trips_to_ready() {
    let mut lab = lab(
        "edited_manifest_round_trips_to_ready",
        RepoConfig::devflow().uninitialized(),
    );
    lab.fixture
        .write(WORK, b"-notes", b"notes\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): add notes\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &["init", "--json", "--preset", "gsd"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let proposal = object["proposal"].as_str().expect("a UTF-8 proposal");
    assert_eq!(proposal, "only .planning\n");

    let short = format!("{proposal}only .workspace-divergence\n");
    let edited = format!("{short}only -notes\n");
    let short_path = lab.fixture.root.join("short.wsx.conf");
    let edited_path = lab.fixture.root.join("edited.wsx.conf");
    fs::write(&short_path, &short).expect("write the short manifest");
    fs::write(&edited_path, &edited).expect("write the edited manifest");
    let edited_arg = edited_path.to_str().expect("a UTF-8 scenario path");
    let (output, object) = run(&lab, WORK, &["init", "--json", "--manifest", edited_arg]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    assert_eq!(object["invalid"], json!([]));
    assert_eq!(object["proposal"], edited.as_str());
    let differences = object["differences"].as_array().expect("an array");
    assert!(
        differences.contains(&json!({"path": "-notes", "status": "added",
            "classification": "only", "entry": "-notes", "suggestion": null})),
        "{differences:?}"
    );

    let short_arg = short_path.to_str().expect("a UTF-8 scenario path");
    let (output, object) = run(&lab, WORK, &["init", "--json", "--manifest", short_arg]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready");
    assert_eq!(object["proposal"], short.as_str());
    assert_eq!(object["next"], Value::Null);
    let output = run_plain(&lab, WORK, &["init", "--manifest", short_arg]);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "stderr: {text}");
    assert!(
        text.lines()
            .any(|line| line.starts_with("wsx init: add these lines to ")
                && line.contains("short.wsx.conf")),
        "the file to edit in: {text}"
    );
    assert!(
        text.lines().any(|line| line == "wsx init:   only -notes"),
        "the missing line in: {text}"
    );
}

/// #143: init prints the lines of a manifest it was handed, and what a hook
/// that rejects its commit says, so that none looks like a command wsx wrote:
/// no line starts with white space, and a tab is escaped. JSON has the hook's
/// text as the hook wrote it.
#[test]
fn declared_and_hook_text_is_not_printed_as_a_command() {
    let lab = lab(
        "declared_and_hook_text_is_not_printed_as_a_command",
        RepoConfig::no_gsd().uninitialized(),
    );
    let path = lab.fixture.root.join("tabbed.wsx.conf");
    fs::write(&path, "only notes\n\ttouch PWNED\nonly a\tb\n").expect("write the manifest");
    let path = path.to_str().expect("a UTF-8 scenario path");
    let text = stderr(&run_plain(&lab, WORK, &["init", "--manifest", path]));
    assert!(text.contains("\n\\ttouch PWNED\n"), "{text}");
    assert!(text.contains("invalid declaration: "), "{text}");
    assert!(!text.contains('\t'), "{text}");

    install_pre_commit(&lab, "printf 'no\\n\\ttouch PWNED\\n' >&2\nexit 1\n");
    let human: Vec<&str> = HOLDER_ARGS
        .iter()
        .copied()
        .filter(|arg| *arg != "--json")
        .collect();
    let output = run_plain(&lab, WORK, &human);
    let text = [output.stdout, output.stderr].concat();
    let text = String::from_utf8_lossy(&text);
    assert!(text.contains("\n\\ttouch PWNED"), "{text}");
    assert!(!text.contains('\t'), "{text}");
    let (_, object) = run(&lab, WORK, &HOLDER_ARGS);
    let message = object["refusal"]["message"].as_str().expect("a message");
    assert!(message.contains("no\n\ttouch PWNED"), "{message}");
}

/// `--apply` with `--dry-run` is a usage error (D-01): exit 2, kind
/// `usage`, a message naming both flags, and nothing in the fixture
/// changes. Control: `--dry-run` alone runs the preview.
#[test]
fn apply_with_dry_run_is_a_usage_error() {
    let lab = lab(
        "apply_with_dry_run_is_a_usage_error",
        RepoConfig::no_gsd().uninitialized(),
    );
    let before = lab.snapshot(&[WORK]);
    let (output, object) = run(
        &lab,
        WORK,
        &["init", "--apply", "--dry-run", "--json", "--only", "notes"],
    );
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert_eq!(object["error"]["kind"], "usage");
    let message = error_message(&object);
    assert!(
        message.contains("--apply") && message.contains("--dry-run"),
        "both flags in: {message}"
    );
    assert_eq!(lab.snapshot(&[WORK]), before);
    lab.assert_no_lock_or_init_path("--apply --dry-run");

    let (output, object) = run(
        &lab,
        WORK,
        &["init", "--dry-run", "--json", "--only", "notes"],
    );
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["mode"], "preview");
}

/// Runs `args` in WORK expecting an apply refused with `kind`: exit 1, mode
/// `apply`, outcome `refused`, and the snapshot of WORK as it was; returns
/// the refusal object.
fn refused_apply(lab: &Lab, args: &[&str], kind: &str) -> Value {
    let before = lab.snapshot(&[WORK]);
    let (output, object) = run(lab, WORK, args);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{args:?}: stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["mode"], "apply", "{args:?}");
    assert_eq!(object["outcome"], "refused", "{args:?}");
    assert_eq!(object["commit"], Value::Null, "{args:?}");
    assert_eq!(object["refusal"]["kind"], kind, "{args:?}: {object:?}");
    assert_eq!(lab.snapshot(&[WORK]), before, "{args:?} wrote something");
    object["refusal"].clone()
}

/// `--apply` recomputes the preview and refuses what it does not accept
/// before any write (D-11, D-12, D-13): an undeclared path is
/// `unclassified_paths` naming it, an `--only src` that hides shared paths
/// `invalid_declaration`, a local `wsx.baseRef` holding another branch than
/// `--base-ref` names `config_conflict` naming the record, and a present
/// `config.lock` `config_locked` naming it; each leaves refs, config,
/// index, worktree and the common directory byte for byte as they were.
#[test]
fn apply_refuses_what_the_preview_does_not_accept() {
    let lab = lab(
        "apply_refuses_what_the_preview_does_not_accept",
        RepoConfig::no_gsd().uninitialized(),
    );
    let refusal = refused_apply(&lab, &["init", "--apply", "--json"], "unclassified_paths");
    assert_eq!(refusal["paths"], json!(["notes/todo.md"]));
    assert_eq!(refusal["records"], json!([]));

    let refusal = refused_apply(
        &lab,
        &[
            "init", "--apply", "--json", "--only", "notes", "--only", "src",
        ],
        "invalid_declaration",
    );
    assert_eq!(refusal["paths"], json!([]));

    lab.git(WORK, &["config", "--local", "wsx.baseRef", "workspace/dev"]);
    let refusal = refused_apply(
        &lab,
        &[
            "init",
            "--apply",
            "--json",
            "--base-ref",
            "develop",
            "--only",
            "notes",
        ],
        "config_conflict",
    );
    let records = refusal["records"].as_array().expect("an array");
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0]["key"], "wsx.baseref");
    assert_eq!(records[0]["value"], "workspace/dev");
    assert_eq!(records[0]["scope"], "local");
    assert!(
        records[0]["origin"]
            .as_str()
            .is_some_and(|origin| origin.ends_with("config")),
        "{records:?}"
    );
    lab.git(WORK, &["config", "--local", "--unset", "wsx.baseRef"]);

    let lock = lab.common_dir().join("config.lock");
    fs::write(&lock, b"").expect("write config.lock");
    let refusal = refused_apply(
        &lab,
        &["init", "--apply", "--json", "--only", "notes"],
        "config_locked",
    );
    assert_eq!(
        refusal["lock"],
        json!(lock.to_str().expect("a UTF-8 scenario path"))
    );
    fs::remove_file(&lock).expect("remove config.lock");
}

/// A ready preview names the apply as its next command (D-17): the same
/// invocation with `--apply` after `init` and every value flag in argv
/// order, `--dry-run` left out since it cannot be combined with `--apply`.
#[test]
fn ready_preview_names_the_apply_command() {
    let lab = lab(
        "ready_preview_names_the_apply_command",
        RepoConfig::no_gsd().uninitialized(),
    );
    let (output, object) = run(
        &lab,
        WORK,
        &[
            "init",
            "--push-remote",
            "origin",
            "--json",
            "--only",
            "notes",
            "--dry-run",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    assert_eq!(
        object["next"],
        "wsx init --apply --push-remote origin --only notes"
    );
    let output = run_plain(
        &lab,
        WORK,
        &["init", "--push-remote", "origin", "--only", "notes"],
    );
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {text}");
    assert!(
        text.lines().any(
            |line| line == "wsx init: next: wsx init --apply --push-remote origin --only notes"
        ),
        "the apply command in: {text}"
    );
}

impl Lab {
    /// `args` run by git in WORK, its stdout as text.
    fn text(&self, args: &[&str]) -> String {
        String::from_utf8(self.git(WORK, args)).expect("git prints UTF-8 here")
    }

    /// The reflog of `full_ref`, one commit id per line, newest first.
    fn reflog(&self, full_ref: &str) -> String {
        self.text(&["reflog", "show", "--format=%H", full_ref, "--"])
    }

    /// Every ref but `except`, with its target, as for-each-ref prints them.
    fn refs_except(&self, except: &str) -> Vec<String> {
        self.text(&[
            "--no-optional-locks",
            "for-each-ref",
            "--format=%(objectname) %(refname) %(symref)",
        ])
        .lines()
        .filter(|line| line.split(' ').nth(1) != Some(except))
        .map(str::to_owned)
        .collect()
    }

    /// The bytes of the repository's own config file.
    fn config_bytes(&self) -> Vec<u8> {
        fs::read(self.common_dir().join("config")).expect("read the config")
    }

    /// The directories under `<common>/wsx/init`, none when it is absent.
    fn init_dirs(&self) -> Vec<PathBuf> {
        let root = self.common_dir().join("wsx/init");
        if !root.exists() {
            return Vec::new();
        }
        inventory(&root)
            .into_iter()
            .filter(|(_, entry)| entry.is_none())
            .map(|(path, _)| path)
            .collect()
    }
}

/// The branch the apply of `apply_without_checkout_uses_a_temp_worktree`
/// commits on.
const WORKSPACE_REF: &str = "refs/heads/workspace/dev";

/// `--apply` on a workspace branch no worktree holds (D-12, D-13, D-14,
/// D-15, D-26): one commit N whose only parent is the old tip T and whose
/// tree adds `.wsx.conf` alone, with the proposal's bytes and the message
/// `chore(wsx): add workspace manifest`, published by one reflog entry;
/// the four keys written; no worktree or `wsx/init` directory left behind;
/// every other ref unchanged; `wsx check` passes. A second apply is
/// `already_initialized` and changes nothing; after one key is unset, an
/// apply is `keys_completed`, writes only that key and leaves the tip at N.
#[test]
fn apply_without_checkout_uses_a_temp_worktree() {
    let lab = lab(
        "apply_without_checkout_uses_a_temp_worktree",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(WORK, &["switch", "--quiet", "develop"]);
    let tip = lab.tip(WORKSPACE_REF);
    let worktrees = lab.text(&["worktree", "list", "--porcelain"]);
    let reflog = lab.reflog(WORKSPACE_REF);
    let others = lab.refs_except(WORKSPACE_REF);
    let args = [
        "init",
        "--apply",
        "--json",
        "--push-remote",
        "origin",
        "--only",
        "notes",
    ];

    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["mode"], "apply");
    assert_eq!(object["outcome"], "applied", "{object:?}");
    assert_eq!(object["refusal"], Value::Null);
    assert_eq!(object["next"], "wsx install-hooks");
    let commit = object["commit"].as_str().expect("a commit id").to_owned();
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
    assert_eq!(
        lab.text(&["rev-list", "--parents", "-n", "1", &commit]),
        format!("{commit} {tip}\n")
    );
    assert_eq!(
        lab.text(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-status",
            &tip,
            &commit
        ]),
        "A\t.wsx.conf\n"
    );
    let proposal = object["proposal"].as_str().expect("a UTF-8 proposal");
    assert_eq!(proposal, "only notes\n");
    assert_eq!(
        lab.text(&["cat-file", "blob", &format!("{commit}:.wsx.conf")]),
        proposal
    );
    assert_eq!(
        lab.text(&["log", "-1", "--format=%s", &commit]),
        "chore(wsx): add workspace manifest\n"
    );
    assert!(
        lab.text(&["log", "-1", "--format=%b", &commit])
            .contains("wsx init"),
        "the body names wsx init"
    );
    assert_eq!(lab.reflog(WORKSPACE_REF), format!("{commit}\n{reflog}"));
    for (key, value) in [
        ("wsx.sourceBranch", "workspace/dev"),
        ("wsx.baseRef", "develop"),
        ("wsx.baseRemote", "origin"),
        ("wsx.pushRemote", "origin"),
    ] {
        assert_eq!(
            lab.text(&["config", "--local", "--get", key]),
            format!("{value}\n"),
            "{key}"
        );
        assert_eq!(key_named(&object, key)["value"], value, "{key}");
        assert_eq!(key_named(&object, key)["state"], "written", "{key}");
    }
    assert_eq!(lab.text(&["worktree", "list", "--porcelain"]), worktrees);
    assert_eq!(lab.init_dirs(), Vec::<PathBuf>::new());
    assert_eq!(lab.refs_except(WORKSPACE_REF), others);
    let human = run_plain(&lab, WORK, &["check", "--json"]);
    assert_eq!(human.status.code(), Some(0), "stderr: {}", stderr(&human));

    let config = lab.config_bytes();
    let reflog = lab.reflog(WORKSPACE_REF);
    let refs = lab.refs_except("");
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["mode"], "apply");
    assert_eq!(object["outcome"], "already_initialized");
    assert_eq!(object["commit"], Value::Null);
    assert_eq!(lab.config_bytes(), config);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
    assert_eq!(lab.refs_except(""), refs);

    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    let (output, object) = run(&lab, WORK, &args);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_completed", "{object:?}");
    assert_eq!(object["commit"], Value::Null);
    assert_eq!(key_named(&object, "wsx.pushRemote")["state"], "written");
    for key in ["wsx.sourceBranch", "wsx.baseRef", "wsx.baseRemote"] {
        assert_eq!(key_named(&object, key)["state"], "keep", "{key}");
    }
    assert_eq!(
        lab.text(&["config", "--local", "--get", "wsx.pushRemote"]),
        "origin\n"
    );
    assert_eq!(lab.config_bytes(), config);
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
}

/// The flags every holder-path apply below runs with: ready, proposing
/// `only notes`.
const HOLDER_ARGS: [&str; 7] = [
    "init",
    "--apply",
    "--json",
    "--push-remote",
    "origin",
    "--only",
    "notes",
];

/// The proposal `HOLDER_ARGS` give.
const HOLDER_PROPOSAL: &[u8] = b"only notes\n";

impl Lab {
    /// The `.wsx.conf` file of `checkout`.
    fn worktree_manifest(&self, checkout: &str) -> PathBuf {
        self.fixture.checkout(checkout).join(".wsx.conf")
    }

    /// Runs `HOLDER_ARGS` in WORK and expects `applied` (exit 0),
    /// returning the commit.
    fn applied(&self, after: &str) -> String {
        let (output, object) = run(self, WORK, &HOLDER_ARGS);
        assert_eq!(
            output.status.code(),
            Some(0),
            "after {after}: stderr: {}",
            stderr(&output)
        );
        assert_eq!(object["outcome"], "applied", "after {after}: {object:?}");
        object["commit"].as_str().expect("a commit id").to_owned()
    }
}

/// `--apply` with the workspace branch checked out in WORK holding a
/// staged edit, an unstaged edit and an untracked file (D-14): the new
/// commit's only parent is the old tip T and it adds `.wsx.conf` alone; the
/// cached and unstaged diffs print what they printed before, the untracked
/// file keeps its bytes, the worktree's `.wsx.conf` is the proposal and
/// clean, and `wsx check` passes. Control: the staged blob of `src/a.txt` is
/// not in the commit.
#[test]
fn apply_preserves_staged_and_working_changes() {
    let lab = lab(
        "apply_preserves_staged_and_working_changes",
        RepoConfig::no_gsd().uninitialized(),
    );
    assert_eq!(
        lab.text(&["symbolic-ref", "HEAD"]),
        format!("{WORKSPACE_REF}\n")
    );
    let tip = lab.tip(WORKSPACE_REF);
    lab.fixture
        .write(WORK, b"src/a.txt", b"a, staged\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["add", "src/a.txt"]);
    lab.fixture
        .write(WORK, b"README.md", b"readme, unstaged\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let scratch_bytes = b"scratch, untracked\n";
    lab.fixture
        .write(WORK, b"scratch.txt", scratch_bytes)
        .unwrap_or_else(|err| panic!("{err}"));
    let staged_blob = lab.text(&["rev-parse", ":src/a.txt"]);
    let cached = lab.text(&["--no-optional-locks", "diff", "--cached", "--raw"]);
    let unstaged = lab.text(&["--no-optional-locks", "diff", "--raw"]);
    let untracked = lab.text(&[
        "--no-optional-locks",
        "ls-files",
        "--others",
        "--exclude-standard",
    ]);
    assert!(cached.contains("src/a.txt"), "{cached}");
    assert!(unstaged.contains("README.md"), "{unstaged}");
    assert_eq!(untracked, "scratch.txt\n");

    let commit = lab.applied("setup");
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
    assert_eq!(
        lab.text(&["rev-list", "--parents", "-n", "1", &commit]),
        format!("{commit} {tip}\n")
    );
    assert_eq!(
        lab.text(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-status",
            &tip,
            &commit
        ]),
        "A\t.wsx.conf\n"
    );
    assert_eq!(
        lab.text(&["--no-optional-locks", "diff", "--cached", "--raw"]),
        cached
    );
    assert_eq!(
        lab.text(&["--no-optional-locks", "diff", "--raw"]),
        unstaged
    );
    assert_eq!(
        lab.text(&[
            "--no-optional-locks",
            "ls-files",
            "--others",
            "--exclude-standard"
        ]),
        untracked
    );
    assert_eq!(
        fs::read(lab.fixture.checkout(WORK).join("scratch.txt")).expect("read scratch.txt"),
        scratch_bytes
    );
    assert_eq!(
        fs::read(lab.worktree_manifest(WORK)).expect("read .wsx.conf"),
        HOLDER_PROPOSAL
    );
    assert_eq!(
        lab.text(&[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--",
            ".wsx.conf"
        ]),
        ""
    );
    assert_ne!(
        lab.text(&["rev-parse", &format!("{commit}:src/a.txt")]),
        staged_blob,
        "the staged src/a.txt went into the commit"
    );
    let check = run_plain(&lab, WORK, &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "stderr: {}", stderr(&check));
}

/// `--apply` refuses `operation_in_progress` while the holder is mid-merge or
/// mid-bisect, naming the operation and writing nothing (D-26). Control:
/// once the merge is aborted, or the bisect reset, the same apply passes.
#[test]
fn operation_in_progress_refuses_apply() {
    let mut lab = lab(
        "operation_in_progress_refuses_apply",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(WORK, &["switch", "--quiet", "-c", "side", "develop"]);
    lab.fixture
        .write(WORK, b"notes/todo.md", b"side\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"side\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["switch", "--quiet", "workspace/dev"]);
    let merge = lab
        .fixture
        .git(WORK, ["merge", "--no-edit", "side"])
        .unwrap_or_else(|err| panic!("{err}"));
    assert!(!merge.status.success(), "the merge stops on its conflict");
    let refusal = refused_apply(&lab, &HOLDER_ARGS, "operation_in_progress");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains("merge"), "{message}");
    lab.git(WORK, &["merge", "--abort"]);
    lab.applied("merge --abort");

    let lab = self::lab(
        "operation_in_progress_refuses_apply_bisect",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(WORK, &["bisect", "start", "--no-checkout"]);
    let refusal = refused_apply(&lab, &HOLDER_ARGS, "operation_in_progress");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains("bisect"), "{message}");
    lab.git(WORK, &["bisect", "reset"]);
    lab.applied("bisect reset");
}

/// `--apply` refuses `worktree_manifest_exists` when the holder already has a
/// `.wsx.conf` that is untracked, ignored through `info/exclude` or only
/// staged, leaving it and the index as they were (D-14). Control: once it
/// is gone, the apply passes.
#[test]
fn existing_worktree_manifest_refuses() {
    let lab = lab(
        "existing_worktree_manifest_refuses",
        RepoConfig::no_gsd().uninitialized(),
    );
    let manifest = lab.worktree_manifest(WORK);
    let mine = b"mine\n";

    fs::write(&manifest, mine).expect("write .wsx.conf");
    let refusal = refused_apply(&lab, &HOLDER_ARGS, "worktree_manifest_exists");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains(".wsx.conf"), "{message}");
    assert_eq!(fs::read(&manifest).expect("read .wsx.conf"), mine);

    let exclude = lab.common_dir().join("info/exclude");
    fs::create_dir_all(exclude.parent().expect("a parent")).expect("create info");
    let mut rules = fs::read(&exclude).unwrap_or_default();
    rules.extend_from_slice(b".wsx.conf\n");
    fs::write(&exclude, rules).expect("write info/exclude");
    lab.git(WORK, &["check-ignore", "--quiet", ".wsx.conf"]);
    refused_apply(&lab, &HOLDER_ARGS, "worktree_manifest_exists");
    assert_eq!(fs::read(&manifest).expect("read .wsx.conf"), mine);

    lab.git(WORK, &["add", "--force", ".wsx.conf"]);
    fs::remove_file(&manifest).expect("remove .wsx.conf");
    refused_apply(&lab, &HOLDER_ARGS, "worktree_manifest_exists");
    assert!(!manifest.exists(), "the refusal wrote .wsx.conf");
    assert!(
        !lab.text(&["ls-files", "--cached", "--", ".wsx.conf"])
            .is_empty(),
        "the refusal unstaged .wsx.conf"
    );

    lab.git(WORK, &["rm", "--cached", "--quiet", "--", ".wsx.conf"]);
    lab.applied("removing .wsx.conf");
}

/// The checkout the second worktree of
/// `branch_checked_out_twice_keeps_the_existing_refusal` lives in.
const SECOND: &str = "second";

/// A workspace branch checked out in two worktrees keeps the existing
/// `checked_out_twice` error with the exit code docs/exit-codes.md gives
/// it, and nothing is written (D-14).
#[test]
fn branch_checked_out_twice_keeps_the_existing_refusal() {
    let lab = lab(
        "branch_checked_out_twice_keeps_the_existing_refusal",
        RepoConfig::no_gsd().uninitialized(),
    );
    let second = lab.fixture.checkout(SECOND);
    let second = second.to_str().expect("a UTF-8 scenario path");
    lab.git(
        WORK,
        &[
            "worktree",
            "add",
            "--quiet",
            "--force",
            second,
            "workspace/dev",
        ],
    );
    let checkouts = [WORK, SECOND];
    let before = lab.snapshot(&checkouts);
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(
        output.status.code().map(i64::from),
        Some(documented_exit("checked_out_twice")),
        "stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["error"]["kind"], "checked_out_twice", "{object:?}");
    assert_eq!(lab.snapshot(&checkouts), before);
    assert!(!lab.worktree_manifest(WORK).exists());
    assert!(!lab.worktree_manifest(SECOND).exists());
}

impl Snapshot {
    /// The snapshot without the files under `objects/`.
    fn without_objects(mut self) -> Snapshot {
        self.common.retain(|path, _| !path.starts_with("objects"));
        self
    }
}

/// Installs `body` as the pre-commit hook of `lab`'s common directory.
fn install_pre_commit(lab: &Lab, body: &str) {
    install_hook(lab, "pre-commit", body);
}

/// Installs `body` as the hook `name` of `lab`'s common directory.
fn install_hook(lab: &Lab, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let hook = lab.common_dir().join("hooks").join(name);
    fs::create_dir_all(hook.parent().expect("a parent")).expect("create hooks");
    fs::write(&hook, format!("#!/bin/sh\n{body}")).expect("write the hook");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("chmod the hook");
}

/// A pre-commit hook that rejects init's commit leaves no trace (D-26):
/// `commit_failed` carrying the hook's message, and the refs, reflogs,
/// config, index bytes, staged entries and working files as they were, with
/// no `.wsx.conf` on disk or in the index; a change staged before stays
/// staged. Control: the hook exiting 0 gives `applied`, the staged change
/// still staged.
#[test]
fn rejecting_hook_leaves_no_trace() {
    let lab = lab(
        "rejecting_hook_leaves_no_trace",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .write(WORK, b"src/a.txt", b"a, staged\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["add", "src/a.txt"]);
    install_pre_commit(&lab, "echo 'pre-commit: no manifests today' >&2\nexit 1\n");
    let reflog = lab.reflog(WORKSPACE_REF);

    // git add writes the blob before the hook runs: unreachable loose
    // objects are the one trace git itself leaves, so the object store is
    // left out of the comparison.
    let before = lab.snapshot(&[WORK]).without_objects();
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused");
    assert_eq!(object["commit"], Value::Null);
    assert_eq!(object["refusal"]["kind"], "commit_failed", "{object:?}");
    assert_eq!(lab.snapshot(&[WORK]).without_objects(), before);
    let message = object["refusal"]["message"].as_str().expect("a message");
    assert!(message.contains("no manifests today"), "{message}");
    assert!(!lab.worktree_manifest(WORK).exists(), "the file is left");
    assert_eq!(lab.text(&["ls-files", "--cached", "--", ".wsx.conf"]), "");
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
    assert_eq!(
        lab.text(&["--no-optional-locks", "diff", "--cached", "--name-only"]),
        "src/a.txt\n"
    );

    install_pre_commit(&lab, "exit 0\n");
    lab.applied("a hook that accepts");
    assert_eq!(
        lab.text(&["--no-optional-locks", "diff", "--cached", "--name-only"]),
        "src/a.txt\n"
    );
}

/// A fixer pre-commit hook that edits `.wsx.conf` in place and then
/// rejects the commit still leaves no trace (D-26, CR-02): exit 1,
/// `commit_failed` carrying the hook's message, no `.wsx.conf` in the index
/// or on disk, the change staged before still staged, the workspace reflog
/// and the local config unchanged and no wsx key. Control: the hook exiting
/// 0 gives `applied`, so nothing the refusal left blocks a rerun.
#[test]
fn fixing_hook_that_rejects_leaves_no_trace() {
    let lab = lab(
        "fixing_hook_that_rejects_leaves_no_trace",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .write(WORK, b"src/a.txt", b"a, staged\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["add", "src/a.txt"]);
    install_pre_commit(
        &lab,
        "printf '# fixed\\n' >> .wsx.conf\necho fixer-failed >&2\nexit 1\n",
    );
    let reflog = lab.reflog(WORKSPACE_REF);
    let config = lab.config_bytes();

    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(object["refusal"]["kind"], "commit_failed", "{object:?}");
    assert_eq!(object["commit"], Value::Null);
    let message = object["refusal"]["message"].as_str().expect("a message");
    assert!(message.contains("fixer-failed"), "{message}");
    assert_eq!(lab.text(&["ls-files", "--cached", "--", ".wsx.conf"]), "");
    assert!(!lab.worktree_manifest(WORK).exists(), "the file is left");
    assert_eq!(
        lab.text(&["--no-optional-locks", "diff", "--cached", "--name-only"]),
        "src/a.txt\n"
    );
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
    assert_eq!(lab.config_bytes(), config);
    assert!(!has_wsx_key(&lab), "a wsx key was written");

    install_pre_commit(&lab, "exit 0\n");
    lab.applied("a fixer hook that rejected");
    assert_eq!(
        lab.text(&["--no-optional-locks", "diff", "--cached", "--name-only"]),
        "src/a.txt\n"
    );
}

/// A pre-commit hook that replaces `.wsx.conf` with a file of its own and
/// rejects the commit (T-12-38): exit 1, `commit_failed`, init's index
/// entry removed, the hook's file left on disk with its bytes, the message
/// naming `.wsx.conf` and giving inspection guidance, and no wsx key.
#[test]
fn replacing_hook_that_rejects_leaves_its_file_named() {
    let body = "printf 'hook bytes\\n' > .wsx.conf.new\nmv .wsx.conf.new .wsx.conf\nexit 1\n";
    let lab = hooked_lab("replacing_hook_that_rejects_leaves_its_file_named", body);
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(object["refusal"]["kind"], "commit_failed", "{object:?}");
    assert_eq!(lab.text(&["ls-files", "--cached", "--", ".wsx.conf"]), "");
    assert_eq!(
        fs::read(lab.worktree_manifest(WORK)).expect("the hook's file"),
        b"hook bytes\n"
    );
    let message = object["refusal"]["message"].as_str().expect("a message");
    assert!(
        message.contains("different or non-regular file")
            && !message.contains("delete")
            && !message.contains("move it"),
        "{message}"
    );
    assert!(!has_wsx_key(&lab), "a wsx key was written");
    fs::remove_file(lab.worktree_manifest(WORK)).expect("reset the fixture for human output");
    let plain: Vec<_> = HOLDER_ARGS
        .into_iter()
        .filter(|arg| *arg != "--json")
        .collect();
    let output = run_plain(&lab, WORK, &plain);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("wsx init: to proceed: inspect "),
        "{}",
        stderr(&output),
    );
    assert_eq!(
        fs::read(lab.worktree_manifest(WORK)).expect("hook's file"),
        b"hook bytes\n"
    );
    assert!(!has_wsx_key(&lab), "a wsx key was written");
}

/// A commit refusal uses the holder root from any invocation location.
#[test]
fn linked_holder_rollback_inspects_the_holder() {
    const HOLDER: &str = "linked holder's copy";
    for caller in [WORK, HOLDER, "linked holder's copy/src"] {
        let lab = lab(
            "linked_holder_rollback",
            RepoConfig::no_gsd().uninitialized(),
        );
        let holder = lab.fixture.checkout(HOLDER);
        let holder = holder.to_str().expect("a UTF-8 scenario path");
        lab.git(WORK, &["switch", "-qc", "other", "develop"]);
        fs::write(lab.worktree_manifest(WORK), b"only caller\n").expect("write caller manifest");
        lab.git(WORK, &["add", ".wsx.conf"]);
        lab.git(WORK, &["commit", "-qm", "caller manifest"]);
        lab.git(
            WORK,
            &["worktree", "add", "--quiet", holder, "workspace/dev"],
        );
        for (checkout, contents) in [
            (WORK, b"caller staged\n".as_slice()),
            (HOLDER, b"holder staged\n"),
        ] {
            lab.fixture
                .write(checkout, b"src/a.txt", contents)
                .expect("write unrelated file");
            lab.git(checkout, &["add", "src/a.txt"]);
        }
        let inspect = |checkout: &str, args: &[&str]| {
            let path = lab.fixture.checkout(checkout);
            let mut argv = vec!["-C", path.to_str().expect("UTF-8 path")];
            argv.extend_from_slice(args);
            lab.git(WORK, &argv)
        };
        let reads: [&[&str]; 3] = [
            &["--no-optional-locks", "status", "--short", "--branch"],
            &["ls-files", "--stage", "--", ".wsx.conf"],
            &["ls-tree", "HEAD", "--", ".wsx.conf"],
        ];
        let config_path = lab.common_dir().join("config");
        let config = fs::read(&config_path).expect("read config");
        let caller_before = reads.map(|args| inspect(WORK, args));
        let holder_staged = lab.git(HOLDER, &["ls-files", "--stage", "--", "src/a.txt"]);
        let caller_head = lab.git(WORK, &["rev-parse", "HEAD"]);
        let holder_head = lab.git(HOLDER, &["rev-parse", "HEAD"]);
        install_pre_commit(
            &lab,
            "printf 'holder replacement\\n' > .wsx.conf.new\n\
             mv .wsx.conf.new .wsx.conf\n\
             echo 'fixture rejected the commit' >&2\n\
             exit 1\n",
        );
        let mut args = HOLDER_ARGS.to_vec();
        args.extend(["--workspace", "workspace/dev"]);
        let (output, object) = run(&lab, caller, &args);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{caller}: {}",
            stderr(&output)
        );
        assert_eq!(object["refusal"]["kind"], "commit_failed", "{object:?}");
        assert_eq!(object["refusal"]["commit"], Value::Null);
        assert!(
            object["refusal"]["message"]
                .as_str()
                .expect("message")
                .contains("fixture rejected the commit")
        );
        assert_eq!(reads.map(|args| inspect(WORK, args)), caller_before);
        assert_eq!(
            lab.git(HOLDER, &["ls-files", "--stage", "--", "src/a.txt"]),
            holder_staged
        );
        assert_eq!(lab.git(WORK, &["rev-parse", "HEAD"]), caller_head);
        assert_eq!(lab.git(HOLDER, &["rev-parse", "HEAD"]), holder_head);
        assert_eq!(
            fs::read(lab.worktree_manifest(WORK)).expect("caller manifest"),
            b"only caller\n"
        );
        assert_eq!(
            fs::read(lab.worktree_manifest(HOLDER)).expect("holder manifest"),
            b"holder replacement\n"
        );
        assert_eq!(fs::read(config_path).expect("preserved config"), config);
        let holder_after = reads.map(|args| inspect(HOLDER, args));
        let status = String::from_utf8_lossy(&holder_after[0]);
        assert!(
            status.contains("## workspace/dev") && status.contains("?? .wsx.conf"),
            "{status}"
        );
        assert!(holder_after[1].is_empty(), "holder index entry");
        assert!(holder_after[2].is_empty(), "holder tree entry");
        for (holder, caller) in holder_after.iter().zip(&caller_before) {
            assert_ne!(holder, caller, "caller and holder inspection should differ");
        }
        let rendered = stderr(&output);
        for (args, expected) in reads.into_iter().zip(&holder_after) {
            let inspected = run_holder_inspection(&lab, &rendered, HOLDER, WORK, args);
            assert!(
                inspected.status.success(),
                "{caller}: {}",
                stderr(&inspected)
            );
            assert_eq!(&inspected.stdout, expected, "{caller}: {args:?}");
        }
    }
}

/// `wsx init --apply` with `GIT_INDEX_FILE` naming an alternate index that
/// holds the caller's staged work, with the workspace branch checked out in
/// the caller's worktree and nowhere: both apply, the alternate index keeps
/// its bytes, and the standard index keeps its own staged edit and shows no
/// change to the manifest. Control: the same run without the variable.
#[test]
fn apply_leaves_an_alternate_index_alone() {
    for held in [true, false] {
        for alternate in [false, true] {
            let case = format!("held {held}, alternate {alternate}");
            let lab = lab(
                "apply_leaves_an_alternate_index_alone",
                RepoConfig::no_gsd().uninitialized(),
            );
            if !held {
                lab.git(WORK, &["switch", "--quiet", "develop"]);
            }
            let dir = lab.fixture.checkout(WORK);
            let index = lab.common_dir().join("caller-index");
            fs::copy(lab.common_dir().join("index"), &index).expect("copy standard index");
            fs::write(dir.join("caller.txt"), b"caller\n").expect("write caller's file");
            let added = command("git", &dir, &lab.fixture.env)
                .env("GIT_INDEX_FILE", &index)
                .args(["add", "--", "caller.txt"])
                .output()
                .expect("stage in the alternate index");
            assert!(added.status.success(), "{}", stderr(&added));
            fs::write(dir.join("src/a.txt"), b"staged edit\n").expect("edit a tracked file");
            lab.git(WORK, &["add", "--", "src/a.txt"]);
            let staged = lab.text(&["diff", "--cached", "--name-status"]);
            assert_eq!(staged, "M\tsrc/a.txt\n", "{case}");
            let before = fs::read(&index).expect("alternate index");

            let mut init = command(WSX, &dir, &lab.fixture.env);
            if alternate {
                init.env("GIT_INDEX_FILE", &index);
            }
            let output = init.args(HOLDER_ARGS).output().expect("run init");
            let object = one_object(&output);
            assert_eq!(object["outcome"], "applied", "{case}: {object:?}");
            assert_eq!(output.status.code(), Some(0), "{case}: {}", stderr(&output));
            assert_eq!(
                lab.text(&["cat-file", "blob", "workspace/dev:.wsx.conf"])
                    .as_bytes(),
                HOLDER_PROPOSAL,
                "{case}"
            );
            assert!(
                fs::read(&index).expect("alternate index") == before,
                "{case}: the alternate index changed"
            );
            assert_eq!(
                lab.text(&["diff", "--cached", "--name-status"]),
                staged,
                "{case}: the standard index"
            );
        }
    }
}

/// A manifest staged only in the standard index refuses an apply whose
/// caller selects an alternate index without it.
#[test]
fn alternate_index_does_not_hide_a_staged_manifest() {
    let lab = lab(
        "alternate_index_does_not_hide_a_staged_manifest",
        RepoConfig::no_gsd().uninitialized(),
    );
    let dir = lab.fixture.checkout(WORK);
    let index = lab.common_dir().join("caller-index");
    fs::copy(lab.common_dir().join("index"), &index).expect("copy standard index");
    let manifest = lab.worktree_manifest(WORK);
    fs::write(&manifest, b"only elsewhere\n").expect("write a manifest");
    lab.git(WORK, &["add", "--force", "--", ".wsx.conf"]);
    fs::remove_file(&manifest).expect("keep only the index entry");
    let entry = lab.git(WORK, &["ls-files", "--stage", "--", ".wsx.conf"]);
    let tip = lab.tip(WORKSPACE_REF);

    let output = command(WSX, &dir, &lab.fixture.env)
        .env("GIT_INDEX_FILE", &index)
        .args(HOLDER_ARGS)
        .output()
        .expect("run init");
    let object = one_object(&output);
    assert_eq!(
        object["refusal"]["kind"], "worktree_manifest_exists",
        "{object:?}"
    );
    assert_eq!(lab.tip(WORKSPACE_REF), tip);
    assert_eq!(
        lab.git(WORK, &["ls-files", "--stage", "--", ".wsx.conf"]),
        entry
    );
}

/// A rollback that leaves the manifest leaves it in the standard index,
/// which the printed commands inspect, whatever index the caller selects.
#[test]
fn rollback_leftover_is_in_the_standard_index() {
    for alternate in [false, true] {
        let lab = hooked_lab(
            "rollback_index_scope",
            "git update-ref refs/heads/workspace/dev refs/heads/develop || exit 2\nexit 1\n",
        );
        let dir = lab.fixture.checkout(WORK);
        let index = lab.common_dir().join("review-index");
        fs::copy(lab.common_dir().join("index"), &index).expect("copy standard index");
        let config = lab.config_bytes();
        let mut init = command(WSX, &dir, &lab.fixture.env);
        if alternate {
            init.env("GIT_INDEX_FILE", &index);
        }
        let output = init.args(HOLDER_ARGS).output().expect("run init");
        let object = one_object(&output);
        assert_eq!(output.status.code(), Some(1), "{object:?}");
        assert_eq!(object["refusal"]["kind"], "commit_failed", "{object:?}");
        assert_eq!(lab.tip(WORKSPACE_REF), lab.tip("refs/heads/develop"));
        assert_eq!(lab.config_bytes(), config);
        assert!(lab.worktree_manifest(WORK).is_file());
        let args = ["ls-files", "--stage", "--", ".wsx.conf"];
        assert!(!lab.git(WORK, &args).is_empty(), "alternate {alternate}");
        let other = command("git", &dir, &lab.fixture.env)
            .env("GIT_INDEX_FILE", &index)
            .args(args)
            .output()
            .expect("read alternate index");
        assert!(other.status.success(), "{}", stderr(&other));
        assert!(other.stdout.is_empty(), "alternate {alternate}");
        let guidance = stderr(&output);
        assert!(guidance.contains("standard index"), "{guidance}");
        assert!(!guidance.contains("alternate index"), "{guidance}");
    }
}

/// A lab named `name` whose pre-commit hook runs `body`.
fn hooked_lab(name: &str, body: &str) -> Lab {
    let lab = lab(name, RepoConfig::no_gsd().uninitialized());
    install_pre_commit(&lab, body);
    lab
}

/// Whether `lab`'s local config holds any wsx key.
fn has_wsx_key(lab: &Lab) -> bool {
    let output = lab
        .fixture
        .git(WORK, ["config", "--local", "--get-regexp", "^wsx\\."])
        .unwrap_or_else(|err| panic!("{err}"));
    !output.stdout.is_empty()
}

/// A pre-commit hook that changes init's commit blocks the key write
/// (D-26, D-15): one that appends the entry `only extra` to `.wsx.conf` and
/// stages it, and one that stages another file, each give
/// `hook_changed_commit` naming the branch tip, with no wsx key in local
/// config; the human report names the commit and says a rerun without
/// reverting it writes the keys only when the commit's `.wsx.conf` matches
/// the run's declarations. D-29's hook case: after the appending hook, the
/// same arguments refuse `manifest_differs` naming `extra` and still write
/// no key, and their preview is `not_ready` with `only extra` on the tip's
/// side. Control: a hook that changes nothing gives `applied`.
#[test]
fn rewriting_hook_blocks_the_config_write() {
    let appending = "printf 'only extra\\n' >> .wsx.conf && git add .wsx.conf\n";
    let hooks = [
        ("rewriting_hook_appends", appending),
        (
            "rewriting_hook_adds_a_path",
            "printf 'extra\\n' > extra.txt && git add extra.txt\n",
        ),
    ];
    for (name, body) in hooks {
        let lab = hooked_lab(name, body);
        let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
        assert_eq!(output.status.code(), Some(1), "{name}: {}", stderr(&output));
        assert_eq!(object["outcome"], "refused", "{name}");
        assert_eq!(object["refusal"]["kind"], "hook_changed_commit", "{name}");
        assert_eq!(
            object["refusal"]["commit"],
            lab.tip(WORKSPACE_REF),
            "{name}: {object:?}"
        );
        assert!(!has_wsx_key(&lab), "{name}: a wsx key was written");
        if name != "rewriting_hook_appends" {
            continue;
        }
        let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
        assert_eq!(output.status.code(), Some(1), "rerun: {}", stderr(&output));
        assert_eq!(object["refusal"]["kind"], "manifest_differs", "{object:?}");
        assert_eq!(object["refusal"]["paths"], json!(["extra"]), "{object:?}");
        assert!(!has_wsx_key(&lab), "the rerun wrote a wsx key");
        let (output, object) = run(&lab, WORK, &holder_preview());
        assert_eq!(
            output.status.code(),
            Some(1),
            "preview: {}",
            stderr(&output)
        );
        assert_eq!(object["outcome"], "not_ready", "{object:?}");
        assert_eq!(
            object["manifest_difference"]["tip_only"],
            json!([{"kind": "only", "path": "extra"}]),
            "{object:?}"
        );
    }

    let lab = hooked_lab("rewriting_hook_human", appending);
    let args: Vec<&str> = HOLDER_ARGS
        .iter()
        .copied()
        .filter(|arg| *arg != "--json")
        .collect();
    let output = run_plain(&lab, WORK, &args);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        stderr(&output)
    );
    assert_eq!(output.status.code(), Some(1), "output: {text}");
    let commit = lab.tip(WORKSPACE_REF);
    assert!(text.contains(&commit), "the commit in: {text}");
    assert!(
        text.contains(
            "writes the keys only when the commit's .wsx.conf matches this run's declarations"
        ),
        "the rerun advice in: {text}"
    );
    assert!(!has_wsx_key(&lab), "a wsx key was written");

    let lab = hooked_lab("rewriting_hook_control", "exit 0\n");
    lab.applied("a hook that changes nothing");
}

impl Lab {
    /// The bytes of `checkout`'s index file.
    fn index_bytes(&self, checkout: &str) -> Vec<u8> {
        let path = self.git(
            checkout,
            &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        );
        let path = PathBuf::from(String::from_utf8(path).expect("a UTF-8 path").trim_end());
        fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
    }

    /// The wsx keys of the local config, as `git config --get-regexp`
    /// prints them; empty when there is none.
    fn wsx_keys(&self) -> String {
        let output = self
            .fixture
            .git(WORK, ["config", "--local", "--get-regexp", "^wsx\\."])
            .unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8(output.stdout).expect("UTF-8 keys")
    }
}

/// `HOLDER_ARGS` without `--apply`: the preview of the same run.
fn holder_preview() -> Vec<&'static str> {
    HOLDER_ARGS
        .iter()
        .copied()
        .filter(|arg| *arg != "--apply")
        .collect()
}

/// A second `--apply` after a successful one (D-15, INIT-03 idempotency):
/// with the same flags it exits 0 with `already_initialized`, `proposal`
/// null and `existing_manifest` the committed bytes, and the ref, its
/// reflog, the config bytes and the index bytes stay as they were; the
/// preview says `already_initialized` too. With other declarations it
/// refuses `manifest_differs` (D-29) and changes none of them.
/// With no `origin` and no remote flag, a fully declared apply writes only
/// `wsx.sourceBranch` and `wsx.baseRef`, and the next preview and apply
/// are `already_initialized` with both remote keys `unresolved`, writing
/// nothing.
#[test]
fn second_apply_is_already_initialized() {
    let lab = lab(
        "second_apply_is_already_initialized",
        RepoConfig::no_gsd().uninitialized(),
    );
    let commit = lab.applied("setup");
    let manifest = lab.text(&["cat-file", "blob", &format!("{commit}:.wsx.conf")]);
    let config = lab.config_bytes();
    let reflog = lab.reflog(WORKSPACE_REF);
    let index = lab.index_bytes(WORK);
    let other: [&str; 9] = [
        "init",
        "--apply",
        "--json",
        "--push-remote",
        "origin",
        "--only",
        "scratch",
        "--modified",
        "src/a.txt",
    ];
    let preview = holder_preview();
    // Other declarations differ from the tip's manifest: D-29 refuses them
    // and still writes nothing.
    let (output, object) = run(&lab, WORK, &other);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["refusal"]["kind"], "manifest_differs", "{object:?}");
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
    assert_eq!(lab.config_bytes(), config);
    assert_eq!(lab.index_bytes(WORK), index);
    for args in [&HOLDER_ARGS[..], &preview[..]] {
        let (output, object) = run(&lab, WORK, args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: stderr: {}",
            stderr(&output)
        );
        assert_eq!(
            object["outcome"], "already_initialized",
            "{args:?}: {object:?}"
        );
        assert_eq!(object["proposal"], Value::Null, "{args:?}");
        assert_eq!(object["existing_manifest"], manifest.as_str(), "{args:?}");
        assert_eq!(object["commit"], Value::Null, "{args:?}");
        assert_eq!(lab.tip(WORKSPACE_REF), commit, "{args:?}");
        assert_eq!(lab.reflog(WORKSPACE_REF), reflog, "{args:?}");
        assert_eq!(lab.config_bytes(), config, "{args:?}");
        assert_eq!(lab.index_bytes(WORK), index, "{args:?}");
    }

    let lab = self::lab(
        "second_apply_unresolved_remotes",
        RepoConfig::no_gsd()
            .uninitialized()
            .with_remotes("upstream", "fork"),
    );
    let apply = ["init", "--apply", "--json", "--only", "notes"];
    let (output, object) = run(&lab, WORK, &apply);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "applied", "{object:?}");
    assert_eq!(
        lab.wsx_keys(),
        "wsx.sourcebranch workspace/dev\nwsx.baseref develop\n"
    );
    let config = lab.config_bytes();
    let reflog = lab.reflog(WORKSPACE_REF);
    for args in [&["init", "--json", "--only", "notes"][..], &apply[..]] {
        let (output, object) = run(&lab, WORK, args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: stderr: {}",
            stderr(&output)
        );
        assert_eq!(
            object["outcome"], "already_initialized",
            "{args:?}: {object:?}"
        );
        for key in ["wsx.baseRemote", "wsx.pushRemote"] {
            assert_eq!(
                key_named(&object, key)["state"],
                "unresolved",
                "{args:?}: {key}"
            );
        }
        assert_eq!(lab.config_bytes(), config, "{args:?}");
        assert_eq!(lab.reflog(WORKSPACE_REF), reflog, "{args:?}");
    }
}

/// An apply interrupted between its commit and its key write (D-15,
/// INIT-03 empty), simulated by unsetting two keys: the preview is
/// `keys_missing` with exactly those two in state `write` and exit 0;
/// `--apply` is `keys_completed`, writes exactly those two and leaves the
/// tip where it was; the next `--apply` is `already_initialized`.
#[test]
fn interrupted_apply_completes_missing_keys() {
    let lab = lab(
        "interrupted_apply_completes_missing_keys",
        RepoConfig::no_gsd().uninitialized(),
    );
    let commit = lab.applied("setup");
    for key in ["wsx.pushRemote", "wsx.baseRemote"] {
        lab.git(WORK, &["config", "--local", "--unset", key]);
    }
    let missing = ["wsx.baseRemote", "wsx.pushRemote"];
    let kept = ["wsx.sourceBranch", "wsx.baseRef"];

    let (output, object) = run(&lab, WORK, &holder_preview());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
    for key in missing {
        assert_eq!(key_named(&object, key)["state"], "write", "{key}");
    }
    for key in kept {
        assert_eq!(key_named(&object, key)["state"], "keep", "{key}");
    }

    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_completed", "{object:?}");
    assert_eq!(object["commit"], Value::Null);
    for key in missing {
        assert_eq!(key_named(&object, key)["state"], "written", "{key}");
        assert_eq!(
            lab.text(&["config", "--local", "--get", key]),
            "origin\n",
            "{key}"
        );
    }
    for key in kept {
        assert_eq!(key_named(&object, key)["state"], "keep", "{key}");
    }
    assert_eq!(lab.tip(WORKSPACE_REF), commit);

    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
}

/// D-31: on a manifest tip with `wsx.pushRemote` unset, a run with no
/// declaration flag cannot confirm the manifest is the one the user meant.
/// The flagless `--apply` refuses `existing_manifest_unconfirmed` with exit
/// 1 and leaves the config bytes as they were; the preview stays
/// `keys_missing` with exit 0 and names the apply with
/// `--accept-existing-manifest` next. Accepted control: that apply is
/// `keys_completed`, writes the key and leaves the tip and its reflog
/// unchanged, and a second one is `already_initialized`.
/// Matching-declaration control: with the key unset again, `HOLDER_ARGS`,
/// whose proposal equals the tip's manifest, completes the keys with no
/// flag (D-29). Ordering: with a conflicting local `wsx.baseRef`, the
/// flagless apply refuses `existing_manifest_unconfirmed`, not
/// `config_conflict`.
#[test]
fn flagless_rerun_needs_explicit_acceptance() {
    let lab = lab(
        "flagless_rerun_needs_explicit_acceptance",
        RepoConfig::no_gsd().uninitialized(),
    );
    let commit = lab.applied("setup");
    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    let reflog = lab.reflog(WORKSPACE_REF);
    let config = lab.config_bytes();
    let accept = "--accept-existing-manifest";

    let (output, object) = run(&lab, WORK, &["init", "--apply", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(
        object["refusal"]["kind"], "existing_manifest_unconfirmed",
        "{object:?}"
    );
    assert_eq!(lab.config_bytes(), config, "a key was written");
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);

    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
    assert_eq!(
        object["next"], "wsx init --apply --accept-existing-manifest",
        "{object:?}"
    );

    let accepted = ["init", "--apply", "--json", accept];
    let (output, object) = run(&lab, WORK, &accepted);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_completed", "{object:?}");
    assert_eq!(key_named(&object, "wsx.pushRemote")["state"], "written");
    assert_eq!(
        lab.text(&["config", "--local", "--get", "wsx.pushRemote"]),
        "origin\n"
    );
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
    let (output, object) = run(&lab, WORK, &accepted);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");

    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_completed", "{object:?}");
    assert_eq!(lab.tip(WORKSPACE_REF), commit);

    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    lab.git(WORK, &["config", "--local", "wsx.baseRef", "main"]);
    let config = lab.config_bytes();
    let (output, object) = run(
        &lab,
        WORK,
        &["init", "--apply", "--json", "--base-ref", "develop"],
    );
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(
        object["refusal"]["kind"], "existing_manifest_unconfirmed",
        "{object:?}"
    );
    assert_eq!(lab.config_bytes(), config, "a key was written");
}

/// The warning line naming the commit that added an unconfirmed manifest
/// (D-31).
fn unconfirmed_warning(commit: &str) -> String {
    format!(
        "wsx init: warning: the workspace tip's .wsx.conf was not written by this run; {commit} \
         added it"
    )
}

/// D-31: an unconfirmed manifest is named by the commit that added it. After
/// an apply at `commit`, a later commit touching another file and
/// `wsx.pushRemote` unset, the preview's `unconfirmed_manifest` is
/// `{"commit": commit}` with `refusal` null, and the human preview's stderr
/// has the warning line naming `commit` and the manifest's entry line
/// `only notes`; the flagless apply's `refusal.commit` is `commit` and its
/// stderr repeats the warning. Empty case: a further commit replacing
/// `.wsx.conf` with one comment line modifies the file and does not add it,
/// so the preview still names `commit` and warns that the manifest has no
/// entries, and the flagless apply still refuses naming `commit`.
/// Control: with every key set, `unconfirmed_manifest` is null and no
/// warning is printed.
#[test]
fn unconfirmed_manifest_names_its_commit() {
    let mut lab = lab(
        "unconfirmed_manifest_names_its_commit",
        RepoConfig::no_gsd().uninitialized(),
    );
    let commit = lab.applied("setup");
    lab.fixture
        .write(WORK, b"notes/later.md", b"later\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): a later note\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    let warning = unconfirmed_warning(&commit);

    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        object.get("unconfirmed_manifest"),
        Some(&json!({"commit": commit})),
        "{object:?}"
    );
    assert_eq!(object["refusal"], Value::Null, "{object:?}");
    let output = run_plain(&lab, WORK, &["init"]);
    let text = stderr(&output);
    assert!(text.lines().any(|line| line == warning), "{text}");
    assert!(
        text.lines().any(|line| line == "wsx init:   only notes"),
        "the entry line in: {text}"
    );
    let (output, object) = run(&lab, WORK, &["init", "--apply", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["refusal"]["commit"], commit.as_str(), "{object:?}");
    assert!(
        stderr(&output).lines().any(|line| line == warning),
        "the apply repeats the warning: {}",
        stderr(&output)
    );

    lab.fixture
        .write(WORK, b".wsx.conf", b"# nothing declared\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): empty the manifest\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        object.get("unconfirmed_manifest"),
        Some(&json!({"commit": commit})),
        "{object:?}"
    );
    let text = stderr(&output);
    assert!(text.lines().any(|line| line == warning), "{text}");
    assert!(
        text.lines()
            .any(|line| line == "wsx init:   the manifest has no entries"),
        "the empty manifest in: {text}"
    );
    let (output, object) = run(&lab, WORK, &["init", "--apply", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(
        object["refusal"]["kind"], "existing_manifest_unconfirmed",
        "{object:?}"
    );
    assert_eq!(object["refusal"]["commit"], commit.as_str(), "{object:?}");

    lab.git(WORK, &["config", "--local", "wsx.pushRemote", "origin"]);
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");
    assert_eq!(
        object.get("unconfirmed_manifest"),
        Some(&Value::Null),
        "{object:?}"
    );
    assert!(
        !stderr(&output).contains("warning: the workspace tip's .wsx.conf"),
        "{}",
        stderr(&output)
    );
}

/// D-24 with D-31: an unconfirmed manifest on a branch that has not merged
/// the integration branch still names the merge next. After an apply,
/// `wsx.pushRemote` unset and `origin/develop` advanced with `src/b.txt`
/// and fetched, the preview exits 0 `keys_missing` with
/// `unconfirmed_manifest` set and `next` the merge of `origin/develop`; the
/// human preview's warning ends with a line naming
/// `wsx init --apply --accept-existing-manifest`; the flagless apply
/// refuses `existing_manifest_unconfirmed` and writes no key. Control:
/// after the merge, the preview's `next` is the acceptance command.
#[test]
fn unconfirmed_manifest_keeps_the_merge_first() {
    let mut lab = lab(
        "unconfirmed_manifest_keeps_the_merge_first",
        RepoConfig::no_gsd().uninitialized(),
    );
    let commit = lab.applied("setup");
    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"src/b.txt", b"b\n")?;
            fixture.commit(scratch, b"feat: add b\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    let accept = "wsx init --apply --accept-existing-manifest";

    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
    assert_eq!(
        object.get("unconfirmed_manifest"),
        Some(&json!({"commit": commit})),
        "{object:?}"
    );
    assert_eq!(object["next"], merge_in(&lab, WORK), "{object:?}");
    let output = run_plain(&lab, WORK, &["init"]);
    let text = stderr(&output);
    let lines: Vec<&str> = text.lines().collect();
    let warned = lines
        .iter()
        .position(|line| *line == unconfirmed_warning(&commit))
        .unwrap_or_else(|| panic!("no warning in: {text}"));
    let accepted = lines
        .iter()
        .position(|line| *line == format!("wsx init:   accept it after the merge with: {accept}"))
        .unwrap_or_else(|| panic!("no acceptance line in: {text}"));
    assert!(warned < accepted, "{text}");

    let config = lab.config_bytes();
    let (output, object) = run(&lab, WORK, &["init", "--apply", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(
        object["refusal"]["kind"], "existing_manifest_unconfirmed",
        "{object:?}"
    );
    assert_eq!(lab.config_bytes(), config, "a key was written");

    lab.fixture
        .git_tick(WORK, ["merge", "--quiet", "--no-edit", "origin/develop"])
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["next"], accept, "{object:?}");
}

/// D-31, [auto]: `--accept-existing-manifest` on a workspace tip without a
/// manifest has nothing to accept, so the preview and the apply are usage
/// errors (exit 2, `error.kind` `usage`) naming the flag, and nothing is
/// written. Control: on an initialized tip with every key set, the flag is
/// accepted and the preview is `already_initialized` with exit 0.
#[test]
fn accept_flag_without_a_manifest_is_a_usage_error() {
    let lab = lab(
        "accept_flag_without_a_manifest_is_a_usage_error",
        RepoConfig::no_gsd().uninitialized(),
    );
    let config = lab.config_bytes();
    for args in [
        &["init", "--json", "--accept-existing-manifest"][..],
        &["init", "--apply", "--json", "--accept-existing-manifest"][..],
    ] {
        let (output, object) = run(&lab, WORK, args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert_eq!(object["error"]["kind"], "usage", "{args:?}: {object:?}");
        assert!(
            stderr(&output).contains("--accept-existing-manifest"),
            "{args:?}: {}",
            stderr(&output)
        );
        assert_eq!(lab.config_bytes(), config, "{args:?}");
    }

    lab.applied("setup");
    let (output, object) = run(
        &lab,
        WORK,
        &["init", "--json", "--accept-existing-manifest"],
    );
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");
}

/// `lab` after a successful holder apply (`only notes`) whose tip then
/// gains `scratch/x.txt` and an `only scratch` line in `.wsx.conf`, both in
/// one commit, with `wsx.pushRemote` unset: a manifest init did not write.
fn edited_manifest_tip(name: &str) -> Lab {
    let mut lab = lab(name, RepoConfig::no_gsd().uninitialized());
    lab.applied("setup");
    lab.fixture
        .write(WORK, b"scratch/x.txt", b"x\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .write(WORK, b".wsx.conf", b"only notes\nonly scratch\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): declare scratch\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    lab
}

/// D-29: a rerun whose declarations (`--only notes`) differ from the tip's
/// manifest (`only notes`, `only scratch`) is `not_ready` with exit 1 and no
/// next command, `manifest_difference` listing `only scratch` as the tip's
/// alone and the human report naming it; its `--apply` refuses
/// `manifest_differs` with exit 1 and `paths` `["scratch"]`, leaving the
/// config bytes, the workspace tip and its reflog as they were.
/// Byte-unchanged control: declarations equal to the manifest
/// (`--only notes --only scratch`) preview `keys_missing` with exit 0 and
/// `manifest_difference` null, and
/// their apply is `keys_completed`, writing the push remote key and leaving
/// the tip, its reflog and the `.wsx.conf` bytes unchanged.
#[test]
fn differing_declarations_on_a_manifest_tip_refuse() {
    let lab = edited_manifest_tip("differing_declarations_on_a_manifest_tip_refuse");
    let tip = lab.tip(WORKSPACE_REF);
    let reflog = lab.reflog(WORKSPACE_REF);
    let config = lab.config_bytes();
    let manifest = lab.git(WORK, &["cat-file", "blob", &format!("{tip}:.wsx.conf")]);

    let (output, object) = run(&lab, WORK, &holder_preview());
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(object["next"], Value::Null, "{object:?}");
    assert_eq!(
        object["manifest_difference"],
        json!({"tip_only": [{"kind": "only", "path": "scratch"}], "proposal_only": []}),
        "{object:?}"
    );
    let human: Vec<&str> = holder_preview()
        .into_iter()
        .filter(|arg| *arg != "--json")
        .collect();
    let output = run_plain(&lab, WORK, &human);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        stderr(&output)
    );
    assert_eq!(output.status.code(), Some(1), "output: {text}");
    assert!(
        text.contains("only scratch: in the tip's .wsx.conf, not in this run's declarations"),
        "the differing entry in: {text}"
    );

    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(object["refusal"]["kind"], "manifest_differs", "{object:?}");
    assert_eq!(object["refusal"]["paths"], json!(["scratch"]), "{object:?}");
    assert_eq!(lab.config_bytes(), config, "a key was written");
    assert_eq!(lab.tip(WORKSPACE_REF), tip);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);

    let matching: Vec<&str> = holder_preview()
        .into_iter()
        .chain(["--only", "scratch"])
        .collect();
    let (output, object) = run(&lab, WORK, &matching);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
    assert_eq!(object["manifest_difference"], Value::Null, "{object:?}");
    let apply: Vec<&str> = HOLDER_ARGS
        .iter()
        .copied()
        .chain(["--only", "scratch"])
        .collect();
    let (output, object) = run(&lab, WORK, &apply);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_completed", "{object:?}");
    assert_eq!(key_named(&object, "wsx.pushRemote")["state"], "written");
    assert_eq!(
        lab.text(&["config", "--local", "--get", "wsx.pushRemote"]),
        "origin\n"
    );
    assert_eq!(lab.tip(WORKSPACE_REF), tip);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
    assert_eq!(
        lab.git(WORK, &["cat-file", "blob", &format!("{tip}:.wsx.conf")]),
        manifest
    );
}

/// Runs `wsx init --json --push-remote origin` with `declared` in WORK and
/// returns the exit code and the object.
fn declared_run(lab: &Lab, declared: &[&str]) -> (Option<i32>, Map<String, Value>) {
    let args: Vec<&str> = ["init", "--json", "--push-remote", "origin"]
        .into_iter()
        .chain(declared.iter().copied())
        .collect();
    let (output, object) = run(lab, WORK, &args);
    (output.status.code(), object)
}

/// D-29, INIT-02: the comparison is of entry sets. On a tip whose
/// `.wsx.conf` reads `# mine`, `only scratch`, `only notes`, with a key
/// unset: `--only notes --only scratch` and `--only notes/ --only scratch`
/// are `keys_missing` with no difference, since comments, order and a
/// trailing `/` do not count; `--modified notes --only scratch` is
/// `not_ready` with `only notes` on the tip's side and `modified notes` on
/// the proposal's; `--preset agents`, which proposes nothing here, is
/// `not_ready` with both entries on the tip's side. With a conflicting local
/// `wsx.baseRef`, the apply refuses `manifest_differs` before
/// `config_conflict`. With the integration branch advanced and unmerged, the
/// difference still names the merge next (D-24).
#[test]
fn manifest_comparison_ignores_order_and_comments() {
    let mut lab = lab(
        "manifest_comparison_ignores_order_and_comments",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.applied("setup");
    lab.fixture
        .write(WORK, b"scratch/x.txt", b"x\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .write(WORK, b".wsx.conf", b"# mine\nonly scratch\nonly notes\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): reorder the manifest\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);

    for declared in [
        &["--only", "notes", "--only", "scratch"][..],
        &["--only", "notes/", "--only", "scratch"][..],
    ] {
        let (code, object) = declared_run(&lab, declared);
        assert_eq!(code, Some(0), "{declared:?}: {object:?}");
        assert_eq!(
            object["outcome"], "keys_missing",
            "{declared:?}: {object:?}"
        );
        assert_eq!(object["manifest_difference"], Value::Null, "{declared:?}");
    }

    let kind_change = ["--modified", "notes", "--only", "scratch"];
    let (code, object) = declared_run(&lab, &kind_change);
    assert_eq!(code, Some(1), "{object:?}");
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(
        object["manifest_difference"],
        json!({"tip_only": [{"kind": "only", "path": "notes"}],
            "proposal_only": [{"kind": "modified", "path": "notes"}]})
    );

    let (code, object) = declared_run(&lab, &["--preset", "agents"]);
    assert_eq!(code, Some(1), "{object:?}");
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(
        object["manifest_difference"],
        json!({"tip_only": [{"kind": "only", "path": "notes"},
            {"kind": "only", "path": "scratch"}], "proposal_only": []})
    );

    lab.git(WORK, &["config", "--local", "wsx.baseRef", "main"]);
    let config = lab.config_bytes();
    let conflicting: Vec<&str> = ["--apply", "--base-ref", "develop"]
        .into_iter()
        .chain(kind_change)
        .collect();
    let (code, object) = declared_run(&lab, &conflicting);
    assert_eq!(code, Some(1), "{object:?}");
    assert_eq!(object["refusal"]["kind"], "manifest_differs", "{object:?}");
    assert_eq!(object["refusal"]["paths"], json!(["notes"]), "{object:?}");
    assert_eq!(lab.config_bytes(), config, "a key was written");

    lab.git(WORK, &["config", "--local", "wsx.baseRef", "develop"]);
    lab.fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"src/b.txt", b"b\n")?;
            fixture.commit(scratch, b"feat: add b\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    let (code, object) = declared_run(&lab, &kind_change);
    assert_eq!(code, Some(1), "{object:?}");
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(object["integration_merged"], false);
    assert_eq!(object["next"], merge_in(&lab, WORK), "{object:?}");
}

/// D-29 with `--manifest`: on a tip whose manifest is `only notes`, with a
/// key unset, a file holding `only notes` and a line that does not parse is
/// compared by its parsable lines, so there is no difference, but the
/// refused line makes the preview `not_ready` with one `unparsable`
/// declaration (exit 1) and the apply refuse `invalid_declaration`, writing
/// no key. Control: the file with a comment instead is `keys_missing`.
#[test]
fn manifest_file_with_an_unparsable_line_on_a_manifest_tip() {
    let lab = lab(
        "manifest_file_with_an_unparsable_line_on_a_manifest_tip",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.applied("setup");
    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    let file = lab.fixture.checkout(WORK).join("edited.conf");
    let path = file.to_str().expect("a UTF-8 path");
    fs::write(&file, b"only notes\nbogus line\n").expect("write the file");
    let config = lab.config_bytes();

    let (code, object) = declared_run(&lab, &["--manifest", path]);
    assert_eq!(code, Some(1), "{object:?}");
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(object["manifest_difference"], Value::Null, "{object:?}");
    assert_eq!(object["invalid"][0]["kind"], "unparsable", "{object:?}");
    assert_eq!(object["invalid"].as_array().map(Vec::len), Some(1));

    let (code, object) = declared_run(&lab, &["--apply", "--manifest", path]);
    assert_eq!(code, Some(1), "{object:?}");
    assert_eq!(
        object["refusal"]["kind"], "invalid_declaration",
        "{object:?}"
    );
    assert_eq!(lab.config_bytes(), config, "a key was written");

    fs::write(&file, b"# mine\nonly notes\n").expect("write the file");
    let (code, object) = declared_run(&lab, &["--manifest", path]);
    assert_eq!(code, Some(0), "{object:?}");
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
}

/// A valid manifest on the tip that leaves an added path undeclared
/// ([auto], Research Open Question 2): its problems are information, never
/// a block. The preview stays `already_initialized` with exit 0, lists the
/// path in `differences` as `unclassified` by the existing manifest, beside
/// the paths it does classify, and names `wsx check` next; `--apply`
/// writes nothing. Control: with the path declared in the manifest,
/// `differences` has no unclassified entry and `next` is null.
#[test]
fn existing_manifest_problems_are_reported_not_blocking() {
    let mut lab = lab(
        "existing_manifest_problems_are_reported_not_blocking",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.applied("setup");
    lab.fixture
        .write(WORK, b"extra/file.txt", b"extra\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): add an undeclared path\n")
        .unwrap_or_else(|err| panic!("{err}"));

    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");
    let differences = object["differences"].as_array().expect("an array");
    let unclassified: Vec<&Value> = differences
        .iter()
        .filter(|difference| difference["classification"] == "unclassified")
        .collect();
    assert_eq!(unclassified.len(), 1, "{differences:?}");
    assert_eq!(unclassified[0]["path"], "extra/file.txt");
    assert_eq!(unclassified[0]["status"], "added");
    assert!(
        differences
            .iter()
            .any(|difference| difference["path"] == "notes/todo.md"
                && difference["classification"] == "only"
                && difference["entry"] == "notes"),
        "the manifest's own entry classifies notes/todo.md: {differences:?}"
    );
    assert_eq!(object["next"], "wsx check");

    let config = lab.config_bytes();
    let reflog = lab.reflog(WORKSPACE_REF);
    let (output, object) = run(&lab, WORK, &["init", "--apply", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");
    assert_eq!(lab.config_bytes(), config);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);

    lab.fixture
        .write(WORK, b".wsx.conf", b"only extra\nonly notes\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): declare extra\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");
    let differences = object["differences"].as_array().expect("an array");
    assert!(
        differences
            .iter()
            .all(|difference| difference["classification"] != "unclassified"),
        "{differences:?}"
    );
    assert_eq!(object["next"], Value::Null);
}

/// A `keys_missing` preview names its next command (WR-01, D-15, D-17):
/// after an apply whose two remote keys are then unset, the preview with
/// the apply's own flags exits 0 `keys_missing` with `next` the apply
/// command carrying those flags. Control:
/// `existing_manifest_problems_are_reported_not_blocking` keeps `wsx check`
/// for an `already_initialized` tip with problems.
#[test]
fn keys_missing_names_the_apply_command() {
    let lab = lab(
        "keys_missing_names_the_apply_command",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.applied("setup");
    for key in ["wsx.pushRemote", "wsx.baseRemote"] {
        lab.git(WORK, &["config", "--local", "--unset", key]);
    }
    let (output, object) = run(&lab, WORK, &holder_preview());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
    assert_eq!(
        object["next"], "wsx init --apply --push-remote origin --only notes",
        "{object:?}"
    );
}

/// An integration branch the workspace branch has not merged, on a tip
/// that already has a manifest (D-24, D-15): `integration_merged` is false
/// and `next` is the merge of `origin/develop` on every outcome, without
/// changing it: `already_initialized` (exit 0), `keys_missing` (exit 0), a
/// conflicting `wsx.baseRef` `not_ready` (exit 1), and on another lab a
/// copy-sync manifest's `existing_manifest_invalid` refusal (exit 1).
/// Control: after the merge the `keys_missing` run reports
/// `integration_merged` true and names the apply command.
#[test]
fn existing_manifest_reports_an_unmerged_integration() {
    let mut lab = lab(
        "existing_manifest_reports_an_unmerged_integration",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.applied("setup");
    let advance = |lab: &mut Lab| {
        lab.fixture
            .advance_remote("origin", "develop", |fixture, scratch| {
                fixture.write(scratch, b"src/b.txt", b"b\n")?;
                fixture.commit(scratch, b"feat: add b\n")
            })
            .unwrap_or_else(|err| panic!("{err}"));
        lab.git(WORK, &["fetch", "--quiet", "origin"]);
    };
    advance(&mut lab);
    let merge = merge_in(&lab, WORK);

    let (output, object) = run(&lab, WORK, &["init", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "already_initialized", "{object:?}");
    assert_eq!(object["integration_merged"], false);
    assert_eq!(object["next"], *merge, "{object:?}");

    lab.git(WORK, &["config", "--local", "--unset", "wsx.pushRemote"]);
    let (output, object) = run(&lab, WORK, &holder_preview());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
    assert_eq!(object["integration_merged"], false);
    assert_eq!(object["next"], *merge, "{object:?}");

    lab.git(WORK, &["config", "--local", "wsx.baseRef", "main"]);
    let conflicting: Vec<&str> = holder_preview()
        .into_iter()
        .chain(["--base-ref", "develop"])
        .collect();
    let (output, object) = run(&lab, WORK, &conflicting);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(object["next"], *merge, "{object:?}");
    lab.git(WORK, &["config", "--local", "wsx.baseRef", "develop"]);

    lab.fixture
        .git_tick(WORK, ["merge", "--quiet", "--no-edit", "origin/develop"])
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &holder_preview());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_missing", "{object:?}");
    assert_eq!(object["integration_merged"], true);
    assert_eq!(
        object["next"], "wsx init --apply --push-remote origin --only notes",
        "{object:?}"
    );

    let mut legacy = self::lab(
        "existing_manifest_reports_an_unmerged_integration_legacy",
        RepoConfig::no_gsd().uninitialized(),
    );
    legacy
        .fixture
        .write(
            WORK,
            b".wsx.conf",
            b"# wsx 0.1.0 copy-sync rules\n[sync]\npaths = notes\n",
        )
        .unwrap_or_else(|err| panic!("{err}"));
    legacy
        .fixture
        .commit(WORK, b"chore(ws): legacy copy-sync rules\n")
        .unwrap_or_else(|err| panic!("{err}"));
    advance(&mut legacy);
    let (output, object) = run(&legacy, WORK, &holder_preview());
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(object["refusal"]["kind"], "existing_manifest_invalid");
    assert_eq!(object["next"], merge_in(&legacy, WORK), "{object:?}");
}

/// A copy-sync `.wsx.conf` in the style of the Python wsx 0.1.0, which
/// `manifest::parse` rejects (D-15, D-27): the preview and `--apply` both
/// exit 1 with `existing_manifest_invalid`, `refusal.docs`
/// `docs/legacy-wsx.md` and a message naming it, and the refs, config and
/// index stay as they were. Control: a valid manifest on the tip gives
/// `already_initialized` or `keys_missing`.
#[test]
fn legacy_manifest_refuses() {
    let mut lab = lab(
        "legacy_manifest_refuses",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.fixture
        .write(
            WORK,
            b".wsx.conf",
            b"# wsx 0.1.0 copy-sync rules\n[sync]\npaths = notes\n[lww]\npaths = state.db\n",
        )
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): legacy copy-sync rules\n")
        .unwrap_or_else(|err| panic!("{err}"));

    let before = lab.snapshot(&[WORK]);
    let preview = holder_preview();
    let (output, object) = run(&lab, WORK, &preview);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["mode"], "preview");
    assert_eq!(object["outcome"], "refused", "{object:?}");
    let refusals = [
        object["refusal"].clone(),
        refused_apply(&lab, &HOLDER_ARGS, "existing_manifest_invalid"),
    ];
    for refusal in refusals {
        assert_eq!(refusal["kind"], "existing_manifest_invalid", "{refusal:?}");
        assert_eq!(refusal["docs"], "docs/legacy-wsx.md", "{refusal:?}");
        let message = refusal["message"].as_str().expect("a message");
        assert!(message.contains("docs/legacy-wsx.md"), "{message}");
    }
    assert_eq!(lab.snapshot(&[WORK]), before);

    lab.fixture
        .write(WORK, b".wsx.conf", b"only notes\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.fixture
        .commit(WORK, b"chore(ws): a manifest wsx reads\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let (output, object) = run(&lab, WORK, &preview);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert!(
        matches!(
            object["outcome"].as_str(),
            Some("already_initialized" | "keys_missing")
        ),
        "{object:?}"
    );
}

/// Runs the built `wsx` with `args`, which hold `--json`, in WORK with
/// `GIT_CONFIG_GLOBAL` at `global` for this child only.
fn run_with_global(lab: &Lab, args: &[&str], global: &Path) -> (Output, Map<String, Value>) {
    let output = command(WSX, &lab.fixture.checkout(WORK), &lab.fixture.env)
        .env("GIT_CONFIG_GLOBAL", global)
        .args(args)
        .output()
        .expect("spawn the wsx binary");
    let object = one_object(&output);
    (output, object)
}

/// The global config file of `lab`'s environment.
fn global_config(lab: &Lab) -> PathBuf {
    lab.fixture
        .env
        .iter()
        .find(|(key, _)| key == "GIT_CONFIG_GLOBAL")
        .map(|(_, value)| PathBuf::from(value))
        .expect("the hermetic environment names GIT_CONFIG_GLOBAL")
}

/// The record of `key` in `refusal`'s `records`; fails the test when absent.
fn record_named<'a>(refusal: &'a Value, key: &str) -> &'a Value {
    refusal["records"]
        .as_array()
        .expect("records is an array")
        .iter()
        .find(|record| record["key"] == key)
        .unwrap_or_else(|| panic!("no record of {key} in {refusal:?}"))
}

/// A wsx key init does not own exactly blocks the write before the commit
/// (D-13, D-15, T-12-22), from any scope: (a) a local `wsx.baseRef` of
/// `main` against `--base-ref develop`; (b) `wsx.pushRemote` in the global
/// file a child is given; (c) after a successful apply, a local
/// `wsx.baseRef` changed to `main` against `--base-ref next`. Each preview
/// shows the key in state `conflict` and exits 1 (`not_ready` in (c), with
/// the existing manifest named), the human report naming the record's scope
/// and origin; each `--apply` exits 1 with `config_conflict` naming the
/// record and writes nothing. Control: without the conflicting entry, the
/// same commands give `ready` and `applied`, and in (c)
/// `already_initialized`.
#[test]
fn config_conflict_refuses_before_writing() {
    let mut preview = holder_preview();
    preview.extend(["--base-ref", "develop"]);
    let mut apply = HOLDER_ARGS.to_vec();
    apply.extend(["--base-ref", "develop"]);

    // (a) A local key with another value.
    let lab = lab(
        "config_conflict_local",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(WORK, &["config", "--local", "wsx.baseRef", "main"]);
    let tip = lab.tip(WORKSPACE_REF);
    let (output, object) = run(&lab, WORK, &preview);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(key_named(&object, "wsx.baseRef")["state"], "conflict");
    assert_eq!(key_named(&object, "wsx.baseRef")["existing"], "main");
    let refusal = refused_apply(&lab, &apply, "config_conflict");
    let record = record_named(&refusal, "wsx.baseref");
    assert_eq!(record["value"], "main", "{record:?}");
    assert_eq!(record["scope"], "local", "{record:?}");
    assert!(
        record["origin"]
            .as_str()
            .is_some_and(|origin| origin.ends_with("config")),
        "{record:?}"
    );
    assert_eq!(lab.tip(WORKSPACE_REF), tip);
    assert!(!lab.worktree_manifest(WORK).exists());
    lab.git(WORK, &["config", "--local", "--unset", "wsx.baseRef"]);
    let (output, object) = run(&lab, WORK, &preview);
    assert_eq!(
        output.status.code(),
        Some(0),
        "control: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "ready", "control: {object:?}");
    let (output, object) = run(&lab, WORK, &apply);
    assert_eq!(
        output.status.code(),
        Some(0),
        "control: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "applied", "control: {object:?}");

    // (b) A key in the global file the child is given.
    let lab = self::lab(
        "config_conflict_global",
        RepoConfig::no_gsd().uninitialized(),
    );
    let mut bytes = fs::read(global_config(&lab)).expect("read the global config");
    bytes.extend_from_slice(b"[wsx]\n\tpushRemote = elsewhere\n");
    let global = global_config(&lab).with_file_name("global-wsx.gitconfig");
    fs::write(&global, bytes).expect("write the global config");
    let global_text = global.to_str().expect("a UTF-8 path");
    let tip = lab.tip(WORKSPACE_REF);
    let (output, object) = run_with_global(&lab, &preview, &global);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(key_named(&object, "wsx.pushRemote")["state"], "conflict");
    assert_eq!(
        key_named(&object, "wsx.pushRemote")["existing"],
        "elsewhere"
    );
    let human: Vec<&str> = preview
        .iter()
        .copied()
        .filter(|arg| *arg != "--json")
        .collect();
    let output = command(WSX, &lab.fixture.checkout(WORK), &lab.fixture.env)
        .env("GIT_CONFIG_GLOBAL", &global)
        .args(&human)
        .output()
        .expect("spawn the wsx binary");
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "stderr: {text}");
    assert!(
        text.lines()
            .any(|line| line.contains("wsx.pushremote elsewhere")
                && line.contains("scope global")
                && line.contains("global-wsx.gitconfig")),
        "the global record under its key in: {text}"
    );
    let before = lab.snapshot(&[WORK]);
    let (output, object) = run_with_global(&lab, &apply, &global);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(object["refusal"]["kind"], "config_conflict", "{object:?}");
    let record = record_named(&object["refusal"], "wsx.pushremote");
    assert_eq!(record["value"], "elsewhere", "{record:?}");
    assert_eq!(record["scope"], "global", "{record:?}");
    assert!(
        record["origin"]
            .as_str()
            .is_some_and(|origin| origin.contains(global_text)),
        "{record:?}"
    );
    assert_eq!(lab.snapshot(&[WORK]), before);
    assert_eq!(lab.tip(WORKSPACE_REF), tip);
    let (output, object) = run(&lab, WORK, &preview);
    assert_eq!(
        output.status.code(),
        Some(0),
        "control: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "ready", "control: {object:?}");
    let (output, object) = run(&lab, WORK, &apply);
    assert_eq!(
        output.status.code(),
        Some(0),
        "control: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "applied", "control: {object:?}");

    // (c) A key changed after a successful apply.
    let lab = self::lab(
        "config_conflict_initialized",
        RepoConfig::no_gsd().uninitialized(),
    );
    let commit = lab.applied("setup");
    lab.git(
        WORK,
        &[
            "update-ref",
            "refs/remotes/origin/next",
            "refs/remotes/origin/develop",
        ],
    );
    lab.git(WORK, &["config", "--local", "wsx.baseRef", "main"]);
    let mut preview = holder_preview();
    preview.extend(["--base-ref", "next"]);
    let mut apply = HOLDER_ARGS.to_vec();
    apply.extend(["--base-ref", "next"]);
    let (output, object) = run(&lab, WORK, &preview);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert!(object["existing_manifest"].is_string(), "{object:?}");
    assert_eq!(key_named(&object, "wsx.baseRef")["state"], "conflict");
    assert_eq!(object["next"], Value::Null);
    let config = lab.config_bytes();
    let reflog = lab.reflog(WORKSPACE_REF);
    let (output, object) = run(&lab, WORK, &apply);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["refusal"]["kind"], "config_conflict", "{object:?}");
    assert_eq!(
        record_named(&object["refusal"], "wsx.baseref")["value"],
        "main"
    );
    assert_eq!(lab.tip(WORKSPACE_REF), commit);
    assert_eq!(lab.reflog(WORKSPACE_REF), reflog);
    assert_eq!(lab.config_bytes(), config);
    lab.git(WORK, &["config", "--local", "wsx.baseRef", "develop"]);
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(
        output.status.code(),
        Some(0),
        "control: {}",
        stderr(&output)
    );
    assert_eq!(
        object["outcome"], "already_initialized",
        "control: {object:?}"
    );
}

#[test]
fn init_rechecks_kept_config_after_commit() {
    for all_keep in [false, true] {
        let lab = lab("recheck_kept_config", RepoConfig::no_gsd().uninitialized());
        lab.git(WORK, &["config", "--local", "wsx.baseRef", "develop"]);
        if all_keep {
            for (key, value) in [
                ("wsx.sourceBranch", "workspace/dev"),
                ("wsx.baseRemote", "origin"),
                ("wsx.pushRemote", "origin"),
            ] {
                lab.git(WORK, &["config", "--local", key, value]);
            }
        }
        install_hook(
            &lab,
            "post-commit",
            "git config --local wsx.baseRef other\n",
        );
        let tip = lab.tip(WORKSPACE_REF);
        let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert_eq!(object["refusal"]["kind"], "config_conflict", "{object:?}");
        let commit = lab.tip(WORKSPACE_REF);
        assert_ne!(commit, tip);
        assert_eq!(object["refusal"]["commit"], commit);
        assert_eq!(
            record_named(&object["refusal"], "wsx.baseref")["value"],
            "other"
        );
        assert_eq!(
            lab.text(&["config", "--local", "--get", "wsx.baseRef"]),
            "other\n"
        );
        if !all_keep {
            let config = lab.text(&[
                "config",
                "--local",
                "--name-only",
                "--get-regexp",
                "^wsx\\.",
            ]);
            assert_eq!(config, "wsx.baseref\n");
        }
    }
}

#[test]
fn init_reports_config_supplied_by_a_hook_as_kept() {
    let lab = lab(
        "config_satisfied_by_hook",
        RepoConfig::no_gsd().uninitialized(),
    );
    install_hook(
        &lab,
        "post-commit",
        "git config --local wsx.sourceBranch workspace/dev\n",
    );
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(object["outcome"], "applied");
    assert_eq!(key_named(&object, "wsx.sourceBranch")["state"], "keep");
    assert_eq!(
        key_named(&object, "wsx.sourceBranch")["existing"],
        "workspace/dev"
    );
    assert_eq!(key_named(&object, "wsx.baseRef")["state"], "written");
}

/// A config lock that appears after the commit (D-13, D-15, INIT-03
/// concurrency): a post-commit hook creates `<common>/config.lock`, so
/// `--apply` exits 1 with `config_locked`, `refusal.lock` naming the lock
/// and `refusal.commit` the branch tip, which carries the new manifest; no
/// wsx key is set. Once the hook and the lock are gone, `--apply` is
/// `keys_completed` with the tip unchanged. Control: with no hook,
/// `applied`.
#[test]
fn locked_config_then_rerun_completes_keys() {
    let lab = lab(
        "locked_config_then_rerun_completes_keys",
        RepoConfig::no_gsd().uninitialized(),
    );
    let lock = lab.common_dir().join("config.lock");
    let lock_text = lock.to_str().expect("a UTF-8 path").to_owned();
    install_hook(&lab, "post-commit", &format!(": > '{lock_text}'\n"));
    let tip = lab.tip(WORKSPACE_REF);
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(object["refusal"]["kind"], "config_locked", "{object:?}");
    assert_eq!(object["refusal"]["lock"], lock_text.as_str());
    let commit = lab.tip(WORKSPACE_REF);
    assert_ne!(commit, tip, "the manifest commit is on the branch");
    assert_eq!(object["refusal"]["commit"], commit.as_str());
    assert_eq!(
        lab.text(&["cat-file", "blob", &format!("{commit}:.wsx.conf")])
            .as_bytes(),
        HOLDER_PROPOSAL
    );
    assert!(lock.exists(), "the hook made the lock");
    fs::remove_file(lab.common_dir().join("hooks/post-commit")).expect("remove the hook");
    fs::remove_file(&lock).expect("remove the lock");
    assert!(!has_wsx_key(&lab), "a wsx key was written");

    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "keys_completed", "{object:?}");
    assert_eq!(lab.tip(WORKSPACE_REF), commit);

    let lab = self::lab(
        "locked_config_control",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.applied("no hook");
}

/// A post-commit hook that switches WORK to `develop` after git committed
/// init's verified commit on the workspace branch (CR-04): `--apply` exits 0
/// with `applied` and no refusal; `commit` is the workspace branch's new
/// tip, whose only parent is the old tip and whose `.wsx.conf` is the
/// proposal; `develop` keeps its tip, which no output names; the keys are
/// written and WORK stays on `develop`.
#[test]
fn post_commit_switch_still_applies() {
    let lab = lab(
        "post_commit_switch_still_applies",
        RepoConfig::no_gsd().uninitialized(),
    );
    install_hook(&lab, "post-commit", "git switch -q develop\n");
    let tip = lab.tip(WORKSPACE_REF);
    let develop = lab.tip("refs/heads/develop");
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{object:?}; stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "applied", "{object:?}");
    assert_eq!(object["refusal"], Value::Null, "{object:?}");
    let commit = object["commit"].as_str().expect("a commit id").to_owned();
    assert_eq!(commit, lab.tip(WORKSPACE_REF));
    assert_ne!(commit, develop, "develop's tip is not init's commit");
    assert_eq!(
        lab.text(&["rev-parse", &format!("{commit}^")]),
        format!("{tip}\n")
    );
    assert_eq!(
        lab.text(&["cat-file", "blob", &format!("{commit}:.wsx.conf")])
            .as_bytes(),
        HOLDER_PROPOSAL
    );
    assert_eq!(lab.tip("refs/heads/develop"), develop);
    assert!(has_wsx_key(&lab), "no wsx key was written");
    assert_eq!(
        lab.text(&["config", "--local", "--get", "wsx.sourceBranch"]),
        "workspace/dev\n"
    );
    assert_eq!(lab.text(&["symbolic-ref", "HEAD"]), "refs/heads/develop\n");
    // develop is also the base the preview compared with: its tip may be
    // named as that, and nowhere else.
    let mut rest = object.clone();
    rest.remove("integration");
    assert!(
        !Value::Object(rest).to_string().contains(&develop),
        "develop's tip outside integration: {object:?}"
    );
    for line in stderr(&output).lines() {
        assert!(
            !line.contains(&develop) || line.starts_with("wsx init: compared "),
            "develop's tip named: {line}"
        );
    }
}

#[test]
fn live_holder_alias_refuses_before_manifest_commit() {
    let lab = lab("live_holder_alias", RepoConfig::no_gsd().uninitialized());
    let alias = "refs/heads/holder-alias";
    lab.git(WORK, &["symbolic-ref", alias, WORKSPACE_REF]);
    lab.git(WORK, &["symbolic-ref", "HEAD", alias]);
    assert_eq!(
        lab.text(&["symbolic-ref", "HEAD"]),
        format!("{WORKSPACE_REF}\n")
    );
    let tip = lab.tip(WORKSPACE_REF);
    let config = lab.config_bytes();
    let index = lab.index_bytes(WORK);
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(
        lab.tip(WORKSPACE_REF),
        tip,
        "a live alias must be refused before the branch advances: {object:?}"
    );
    assert_eq!(output.status.code(), Some(1), "{object:?}");
    assert_eq!(object["refusal"]["kind"], "holder_switched", "{object:?}");
    assert_eq!(object["refusal"]["committed"], false);
    assert_eq!(object["commit"], Value::Null);
    assert_eq!(
        lab.text(&["symbolic-ref", "--no-recurse", "HEAD"]),
        format!("{alias}\n")
    );
    assert_eq!(lab.config_bytes(), config);
    assert_eq!(lab.index_bytes(WORK), index);
    assert!(!lab.worktree_manifest(WORK).exists());

    lab.git(WORK, &["symbolic-ref", "HEAD", WORKSPACE_REF]);
    lab.applied("direct holder");
}

#[test]
fn post_commit_unborn_switch_still_applies() {
    check_post_commit_holder_destination("develop");
    check_post_commit_holder_destination("unborn");
}

#[test]
fn post_commit_dangling_holder_alias_refuses() {
    check_post_commit_holder_destination("alias");
}

fn check_post_commit_holder_destination(destination: &str) {
    let lab = lab(
        &format!("post-commit-holder-{destination}"),
        RepoConfig::no_gsd().uninitialized(),
    );
    let target = format!("refs/heads/{destination}");
    let unborn = "refs/heads/unborn";
    let alias = "refs/heads/alias";
    let switch = match destination {
        "develop" => "git switch -q develop",
        _ => "git switch -q --orphan unborn",
    };
    install_hook(
        &lab,
        "post-commit",
        &format!(
            "set -e\n{switch}\ngit symbolic-ref {alias} {unborn}\n\
             git symbolic-ref HEAD {target}\nprintf 'complete\\n' > .git/wsx-test-switch\n"
        ),
    );
    let config = lab.common_dir().join("config");
    let config_before = fs::read(&config).expect("read config before apply");
    let original = lab.tip(WORKSPACE_REF);
    let develop = lab.tip("refs/heads/develop");
    let output = run_plain(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(
        fs::read(lab.common_dir().join("wsx-test-switch")).expect("post-commit hook completed"),
        b"complete\n"
    );
    assert_eq!(
        lab.text(&["symbolic-ref", "--no-recurse", "HEAD"]),
        format!("{target}\n")
    );
    assert_eq!(
        lab.text(&["symbolic-ref", "HEAD"]),
        format!(
            "{}\n",
            if destination == "develop" {
                &target
            } else {
                unborn
            }
        )
    );
    assert_eq!(
        lab.text(&["symbolic-ref", "--no-recurse", alias]),
        format!("{unborn}\n")
    );
    assert_eq!(
        command("git", &lab.fixture.checkout(WORK), &lab.fixture.env)
            .args(["show-ref", "--exists", unborn])
            .status()
            .expect("check exact absence")
            .code(),
        Some(2)
    );
    let commit = lab.tip(WORKSPACE_REF);
    assert_eq!(lab.tip("refs/heads/develop"), develop);
    assert_eq!(
        lab.text(&["rev-list", "--parents", "-n", "1", &commit]),
        format!("{commit} {original}\n")
    );
    assert_eq!(
        lab.text(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-status",
            &original,
            &commit
        ]),
        "A\t.wsx.conf\n"
    );
    assert_eq!(
        lab.text(&["cat-file", "blob", &format!("{commit}:.wsx.conf")])
            .as_bytes(),
        HOLDER_PROPOSAL
    );

    let diagnostic = stderr(&output);
    if destination == "alias" {
        assert_eq!(
            fs::read(&config).expect("read config after apply"),
            config_before
        );
        assert_eq!(
            output.status.code(),
            Some(1),
            "alias settlement: {diagnostic}"
        );
        let object = one_object(&output);
        assert_eq!(object["outcome"], "refused", "{object:?}");
        assert_eq!(object["refusal"]["kind"], "holder_switched", "{object:?}");
        assert_eq!(object["refusal"]["committed"], true);
        assert_eq!(object["commit"], commit.as_str());
        assert_eq!(object["refusal"]["commit"], commit.as_str());
        assert!(
            diagnostic.contains("symbolic-ref -q --no-recurse HEAD"),
            "{diagnostic}"
        );
        assert!(
            diagnostic
                .contains("a rerun without declaration flags needs --accept-existing-manifest"),
            "{diagnostic}"
        );
        let decoy = "decoy checkout";
        let decoy_path = lab.fixture.checkout(decoy);
        lab.git(
            WORK,
            &[
                "worktree",
                "add",
                "--quiet",
                decoy_path.to_str().expect("decoy path"),
                "develop",
            ],
        );
        let inspection = run_holder_inspection(
            &lab,
            &diagnostic,
            WORK,
            decoy,
            &["symbolic-ref", "-q", "--no-recurse", "HEAD"],
        );
        assert!(inspection.status.success(), "{}", stderr(&inspection));
        assert_eq!(inspection.stdout, format!("{alias}\n").as_bytes());
        let message = object["refusal"]["message"]
            .as_str()
            .expect("refusal message");
        for claim in [
            "switched from",
            " into ",
            " is on refs/heads/alias",
            " is on refs/heads/unborn",
        ] {
            assert!(
                !message.contains(claim),
                "unexpected destination claim: {message}"
            );
        }
    } else {
        assert_eq!(
            output.status.code(),
            Some(0),
            "{destination} settlement: {diagnostic}"
        );
        let object = one_object(&output);
        assert_eq!(object["outcome"], "applied", "{object:?}");
        assert_eq!(object["refusal"], Value::Null);
        assert_eq!(object["commit"], commit.as_str());
        for (key, value) in [
            ("wsx.sourceBranch", "workspace/dev"),
            ("wsx.baseRef", "develop"),
            ("wsx.baseRemote", "origin"),
            ("wsx.pushRemote", "origin"),
        ] {
            assert_eq!(
                lab.text(&["config", "--local", "--get", key]),
                format!("{value}\n")
            );
            assert_eq!(key_named(&object, key)["state"], "written");
        }
    }
}

/// A post-commit hook resets WORK onto O, `other`'s tip, which WORK
/// committed with init's message before the run and which adds a
/// `.wsx.conf` byte-identical to the proposal on `develop`'s commit (WR-10):
/// once resetting to HEAD~1 and switching to `other` (`holder_switched`, the
/// workspace tip unchanged), once resetting the workspace branch to O
/// (`workspace_moved`, the workspace tip O). Both exit 1 refused with a null
/// `refusal.commit` and `commit`; O appears nowhere in the JSON or on
/// stderr; `other` keeps O and no wsx key is written.
#[test]
fn post_commit_reset_to_a_copied_manifest_names_no_commit() {
    let hooks = [
        (
            "git reset -q --hard HEAD~1 && git switch -q other\n",
            "holder_switched",
        ),
        ("git reset -q --hard other\n", "workspace_moved"),
    ];
    for (n, (hook, kind)) in hooks.into_iter().enumerate() {
        let lab = lab(
            &format!("post_commit_reset_copy_{n}"),
            RepoConfig::no_gsd().uninitialized(),
        );
        lab.git(WORK, &["switch", "-q", "-c", "other", "develop"]);
        fs::write(lab.worktree_manifest(WORK), HOLDER_PROPOSAL).expect("write the copy");
        lab.git(WORK, &["add", ".wsx.conf"]);
        lab.git(
            WORK,
            &["commit", "-q", "-m", "chore(wsx): add workspace manifest"],
        );
        let copy = lab.tip("refs/heads/other");
        lab.git(WORK, &["switch", "-q", "workspace/dev"]);
        let tip = lab.tip(WORKSPACE_REF);
        install_hook(&lab, "post-commit", hook);
        let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{kind}: {object:?}; stderr: {}",
            stderr(&output)
        );
        assert_eq!(object["outcome"], "refused", "{kind}: {object:?}");
        assert_eq!(object["refusal"]["kind"], kind, "{object:?}");
        assert_eq!(
            object["refusal"]["commit"],
            Value::Null,
            "{kind}: {object:?}"
        );
        assert_eq!(object["commit"], Value::Null, "{kind}: {object:?}");
        assert!(
            !Value::Object(object.clone()).to_string().contains(&copy),
            "{kind}: {copy} in the JSON: {object:?}"
        );
        let text = stderr(&output);
        assert!(!text.contains(&copy), "{kind}: {copy} on stderr: {text}");
        assert_eq!(lab.tip("refs/heads/other"), copy, "{kind}");
        let expected = if kind == "workspace_moved" {
            &copy
        } else {
            &tip
        };
        assert_eq!(&lab.tip(WORKSPACE_REF), expected, "{kind}");
        assert!(!has_wsx_key(&lab), "{kind}: a wsx key was written");
    }
}

/// Asserts that `output` and `object` are a `holder_switched` refusal after
/// git committed, exit 1, naming no commit, and that none of `hidden`
/// appears in the JSON or on stderr.
fn switched_naming_none(output: &Output, object: &Map<String, Value>, hidden: &[&str]) {
    assert_eq!(
        output.status.code(),
        Some(1),
        "{object:?}; stderr: {}",
        stderr(output)
    );
    assert_eq!(object["outcome"], "refused", "{object:?}");
    assert_eq!(object["refusal"]["kind"], "holder_switched", "{object:?}");
    assert_eq!(object["refusal"]["commit"], Value::Null, "{object:?}");
    assert_eq!(object["refusal"]["committed"], true, "{object:?}");
    assert_eq!(object["commit"], Value::Null, "{object:?}");
    let json = Value::Object(object.clone()).to_string();
    let text = stderr(output);
    for id in hidden {
        assert!(!json.contains(id), "{id} in the JSON: {object:?}");
        assert!(!text.contains(id), "{id} on stderr: {text}");
    }
}

/// Asserts that C, `target`'s tip, is a cherry-pick onto develop's tip D
/// that adds exactly `.wsx.conf`, and returns C's message lines that
/// start with `Wsx-Init-Run:`.
fn picked_run_lines(lab: &Lab, picked: &str, develop: &str) -> Vec<String> {
    assert_eq!(
        lab.text(&["rev-list", "--parents", "-n", "1", picked]),
        format!("{picked} {develop}\n"),
        "C's one parent is develop's tip"
    );
    assert_eq!(
        lab.text(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-status",
            develop,
            picked
        ]),
        "A\t.wsx.conf\n",
        "C adds .wsx.conf alone"
    );
    lab.text(&["log", "-1", "--format=%B", picked])
        .lines()
        .filter(|line| line.starts_with("Wsx-Init-Run:"))
        .map(str::to_owned)
        .collect()
}

/// IN-22, D-34's first required test. O, on `other`, is a copy WORK made
/// before the run: it adds the proposal's `.wsx.conf` on `develop`'s tip D
/// with init's subject. Control, with no hook: `--apply` exits 0
/// `applied`. A post-commit hook then resets to HEAD~1, switches to
/// `target` (made from `develop`) and cherry-picks O there as C, a commit
/// of init's moved shape made during the run: exit 1 refused
/// `holder_switched` with a null `refusal.commit`, `committed` true and a
/// null `commit`, and neither O nor C appears in the JSON or on stderr,
/// since C's message carries no line of this run. C's one parent is D, it
/// adds exactly `.wsx.conf`, and its message has no `Wsx-Init-Run` line;
/// WORK is on `target`, `other` keeps O, the workspace branch keeps its
/// tip and no wsx key is written.
#[test]
fn post_commit_cherry_pick_of_a_copy_names_no_commit() {
    for (n, hooked) in [false, true].into_iter().enumerate() {
        let lab = lab(
            &format!("post_commit_cherry_pick_copy_{n}"),
            RepoConfig::no_gsd().uninitialized(),
        );
        lab.git(WORK, &["switch", "-q", "-c", "other", "develop"]);
        fs::write(lab.worktree_manifest(WORK), HOLDER_PROPOSAL).expect("write the copy");
        lab.git(WORK, &["add", ".wsx.conf"]);
        lab.git(
            WORK,
            &["commit", "-q", "-m", "chore(wsx): add workspace manifest"],
        );
        let copy = lab.tip("refs/heads/other");
        lab.git(WORK, &["branch", "-q", "target", "develop"]);
        lab.git(WORK, &["switch", "-q", "workspace/dev"]);
        let tip = lab.tip(WORKSPACE_REF);
        let develop = lab.tip("refs/heads/develop");
        if !hooked {
            lab.applied("the copy, with no hook");
            continue;
        }
        // The cherry-pick runs with hooks off, so its own commit runs no hook.
        install_hook(
            &lab,
            "post-commit",
            "git reset -q --hard HEAD~1 && git switch -q target && git -c core.hooksPath=/nonexistent cherry-pick other\n",
        );
        let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
        let picked = lab.tip("refs/heads/target");
        switched_naming_none(&output, &object, &[&copy, &picked]);
        assert!(
            picked_run_lines(&lab, &picked, &develop).is_empty(),
            "C carries a run line"
        );
        assert_eq!(lab.text(&["symbolic-ref", "HEAD"]), "refs/heads/target\n");
        assert_eq!(lab.tip("refs/heads/other"), copy);
        assert_eq!(lab.tip(WORKSPACE_REF), tip);
        assert!(!has_wsx_key(&lab), "a wsx key was written");
    }
}

/// IN-22, D-34's second required test. An earlier run applies E on the
/// workspace tip T; E is kept as `earlier`, the workspace branch is reset
/// to T and the wsx keys are removed. A post-commit hook of the next run
/// resets to HEAD~1, switches to `target` (made from `develop`) and
/// cherry-picks E there as C, which carries the earlier run's line: exit 1
/// refused `holder_switched` with a null `refusal.commit`, `committed`
/// true and a null `commit`, and neither E nor C appears in the JSON or on
/// stderr. C's one parent is develop's tip, it adds exactly `.wsx.conf`,
/// and its one `Wsx-Init-Run` line is E's, an earlier run's line that is
/// still not accepted; `earlier` keeps E, the workspace branch keeps T and
/// no wsx key is written.
#[test]
fn post_commit_cherry_pick_of_an_earlier_run_names_no_commit() {
    let lab = lab(
        "post_commit_cherry_pick_earlier",
        RepoConfig::no_gsd().uninitialized(),
    );
    let tip = lab.tip(WORKSPACE_REF);
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(
        output.status.code(),
        Some(0),
        "the earlier run: {object:?}; stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "applied", "{object:?}");
    let earlier = lab.tip(WORKSPACE_REF);
    assert_eq!(object["commit"], earlier.as_str(), "{object:?}");
    lab.git(WORK, &["branch", "-q", "earlier", &earlier]);
    lab.git(WORK, &["reset", "-q", "--hard", "HEAD~1"]);
    lab.git(WORK, &["config", "--local", "--remove-section", "wsx"]);
    lab.git(WORK, &["branch", "-q", "target", "develop"]);
    assert!(!has_wsx_key(&lab), "the earlier run's keys remain");
    assert_eq!(lab.tip(WORKSPACE_REF), tip, "the workspace tip is T");
    let develop = lab.tip("refs/heads/develop");

    // The cherry-pick runs with hooks off, so its own commit runs no hook.
    install_hook(
        &lab,
        "post-commit",
        "git reset -q --hard HEAD~1 && git switch -q target && git -c core.hooksPath=/nonexistent cherry-pick earlier\n",
    );
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    let picked = lab.tip("refs/heads/target");
    switched_naming_none(&output, &object, &[&earlier, &picked]);
    let lines = picked_run_lines(&lab, &picked, &develop);
    let earlier_lines: Vec<String> = lab
        .text(&["log", "-1", "--format=%B", &earlier])
        .lines()
        .filter(|line| line.starts_with("Wsx-Init-Run: "))
        .map(str::to_owned)
        .collect();
    assert_eq!(lines.len(), 1, "C's run lines: {lines:?}");
    assert!(lines[0].starts_with("Wsx-Init-Run: "), "{lines:?}");
    assert_eq!(lines, earlier_lines, "C carries E's line");
    assert_eq!(lab.tip("refs/heads/earlier"), earlier);
    assert_eq!(lab.tip(WORKSPACE_REF), tip);
    assert!(!has_wsx_key(&lab), "a wsx key was written");
}

/// The post-commit hook of the side-switch cases: it moves WORK to a new
/// branch `side` at init's commit N and puts the workspace branch back on
/// its tip T, so git committed and the holder is off the workspace branch.
const SIDE_SWITCH_HOOK: &str = "git switch -q -c side && git branch -f workspace/dev HEAD~1";

/// One side-switch run in a fresh lab `name`: the post-commit hook is
/// `SIDE_SWITCH_HOOK` followed by `post_commit_extra`, and `message_hook`,
/// when given, is installed as (hook name, body). Asserts what every case
/// shares: exit 1 refused `holder_switched` after git committed, its
/// message naming `refs/heads/side`; N, `side`'s tip, has T as its one
/// parent and adds exactly `.wsx.conf`; WORK is on `side`, the workspace
/// branch keeps T and no wsx key is written. Returns the lab, the JSON
/// object, stderr and N.
fn side_switch_run(
    name: &str,
    post_commit_extra: &str,
    message_hook: Option<(&str, &str)>,
) -> (Lab, Map<String, Value>, String, String) {
    let lab = lab(name, RepoConfig::no_gsd().uninitialized());
    let tip = lab.tip(WORKSPACE_REF);
    install_hook(
        &lab,
        "post-commit",
        &format!("{SIDE_SWITCH_HOOK}{post_commit_extra}\n"),
    );
    if let Some((hook, body)) = message_hook {
        install_hook(&lab, hook, body);
    }
    let (output, object) = run(&lab, WORK, &HOLDER_ARGS);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{name}: {object:?}; stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "refused", "{name}: {object:?}");
    assert_eq!(
        object["refusal"]["kind"], "holder_switched",
        "{name}: {object:?}"
    );
    assert_eq!(object["refusal"]["committed"], true, "{name}: {object:?}");
    let message = object["refusal"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("refs/heads/side"),
        "{name}: the refusal does not name side: {message}"
    );
    let named = lab.tip("refs/heads/side");
    assert_eq!(
        lab.text(&["rev-list", "--parents", "-n", "1", &named]),
        format!("{named} {tip}\n"),
        "{name}: N's one parent is T"
    );
    assert_eq!(
        lab.text(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-status",
            &tip,
            &named
        ]),
        "A\t.wsx.conf\n",
        "{name}: N adds .wsx.conf alone"
    );
    assert_eq!(
        lab.text(&["symbolic-ref", "HEAD"]),
        "refs/heads/side\n",
        "{name}"
    );
    assert_eq!(lab.tip(WORKSPACE_REF), tip, "{name}");
    assert!(!has_wsx_key(&lab), "{name}: a wsx key was written");
    let text = stderr(&output);
    (lab, object, text, named)
}

/// The lines of `commit`'s message that start with `Wsx-Init-Run:`.
fn run_lines(lab: &Lab, commit: &str) -> Vec<String> {
    lab.text(&["log", "-1", "--format=%B", commit])
        .lines()
        .filter(|line| line.starts_with("Wsx-Init-Run:"))
        .map(str::to_owned)
        .collect()
}

/// A message hook that drops init's run line names no commit (D-34
/// fail-safe, 12-VALIDATION.md's open-gap row). In each case a
/// post-commit hook switches WORK to a new branch `side` at init's commit
/// N and puts the workspace branch back on T. Control, with no message
/// hook: `holder_switched` names N, whose message has exactly one
/// `Wsx-Init-Run: ` line. With a commit-msg or a prepare-commit-msg hook
/// that removes that line: `holder_switched` with a null `refusal.commit`
/// and `commit`, the kind kept, N in neither the JSON nor stderr, and N's
/// message has no `Wsx-Init-Run:` line, which proves the hook ran.
#[test]
fn run_line_dropped_by_a_message_hook_names_no_commit() {
    let dropping = "grep -v '^Wsx-Init-Run: ' \"$1\" > \"$1.wsx\" && mv \"$1.wsx\" \"$1\"\n";
    let cases = [
        ("control", None),
        ("commit-msg", Some(("commit-msg", dropping))),
        ("prepare-commit-msg", Some(("prepare-commit-msg", dropping))),
    ];
    for (case, message_hook) in cases {
        let (lab, object, text, named) =
            side_switch_run(&format!("run_line_dropped_{case}"), "", message_hook);
        let lines = run_lines(&lab, &named);
        if message_hook.is_none() {
            assert_eq!(
                object["refusal"]["commit"],
                named.as_str(),
                "{case}: {object:?}"
            );
            assert_eq!(lines.len(), 1, "{case}: {lines:?}");
            assert!(lines[0].starts_with("Wsx-Init-Run: "), "{case}: {lines:?}");
            continue;
        }
        assert_eq!(
            object["refusal"]["commit"],
            Value::Null,
            "{case}: {object:?}"
        );
        assert_eq!(object["commit"], Value::Null, "{case}: {object:?}");
        assert!(
            !Value::Object(object.clone()).to_string().contains(&named),
            "{case}: {named} in the JSON: {object:?}"
        );
        assert!(!text.contains(&named), "{case}: {named} on stderr: {text}");
        assert!(lines.is_empty(), "{case}: the hook kept {lines:?}");
    }
}

/// Only the run line counts, and init reads no reflog (D-34,
/// 12-VALIDATION.md's open-gap row): in each case a post-commit hook
/// switches WORK to a new branch `side` at init's commit N and puts the
/// workspace branch back on T, and `holder_switched` names N. With a
/// commit-msg hook that prefixes the subject with `edited: `, N's subject
/// starts with `edited: ` and its message keeps the line. With the
/// post-commit hook also running `git reflog expire --expire=now --all`,
/// `git log -g HEAD` prints nothing afterwards. With it also running
/// `chmod 000 .git/logs/HEAD`, the HEAD log's mode bits are 000
/// afterwards.
#[test]
fn subject_edit_or_reflog_loss_still_names_init_commit() {
    use std::os::unix::fs::PermissionsExt;
    let editing = "{ printf 'edited: '; cat \"$1\"; } > \"$1.wsx\" && mv \"$1.wsx\" \"$1\"\n";
    let cases = [
        ("subject_edited", "", Some(("commit-msg", editing))),
        (
            "reflog_expired",
            " && git reflog expire --expire=now --all",
            None,
        ),
        ("head_log_unreadable", " && chmod 000 .git/logs/HEAD", None),
    ];
    for (case, extra, message_hook) in cases {
        let (lab, object, _, named) =
            side_switch_run(&format!("run_line_{case}"), extra, message_hook);
        assert_eq!(
            object["refusal"]["commit"],
            named.as_str(),
            "{case}: N is named: {object:?}"
        );
        match case {
            "subject_edited" => {
                let subject = lab.text(&["log", "-1", "--format=%s", &named]);
                assert!(subject.starts_with("edited: "), "{case}: {subject}");
                let lines = run_lines(&lab, &named);
                assert_eq!(lines.len(), 1, "{case}: {lines:?}");
                assert!(lines[0].starts_with("Wsx-Init-Run: "), "{case}: {lines:?}");
            }
            "reflog_expired" => {
                assert_eq!(
                    lab.text(&["log", "-g", "--format=%H", "HEAD", "--"]),
                    "",
                    "{case}: the HEAD reflog still has entries"
                );
            }
            _ => {
                let head_log = lab.common_dir().join("logs/HEAD");
                let mode = fs::metadata(&head_log)
                    .unwrap_or_else(|err| panic!("{case}: {}: {err}", head_log.display()))
                    .permissions()
                    .mode();
                assert_eq!(mode & 0o777, 0, "{case}: the HEAD log is readable");
            }
        }
    }
}

/// A linked worktree added after `core.logAllRefUpdates` was turned off
/// holds the workspace branch with neither a HEAD reflog nor a branch
/// reflog, while `other` keeps its reflog, whose newest entry names O: a
/// commit WORK made with init's subject while logs were on, adding a
/// `.wsx.conf` byte-identical to the proposal on `develop`'s commit
/// (CR-05). Control, with no hook: `--apply` in the linked worktree exits
/// 0 `applied`, `commit` is the workspace branch's new tip on the old one,
/// and the keys are written. With a post-commit hook that resets to HEAD~1
/// and switches to `other`, git reads `other`'s reflog as HEAD's, but O
/// carries no line of this run, so it is not this run's commit (D-34),
/// whatever the reflogs hold: exit 1 refused `holder_switched` with a null `refusal.commit`, `committed` true
/// and a null `commit`; O appears nowhere in the JSON or on stderr; `other`
/// keeps O, the workspace branch keeps its tip, the linked worktree is on
/// `other` and no wsx key is written.
#[test]
fn linked_holder_without_reflogs_names_no_copied_commit() {
    for (n, hooked) in [false, true].into_iter().enumerate() {
        let lab = lab(
            &format!("linked_no_reflogs_{n}"),
            RepoConfig::no_gsd().uninitialized(),
        );
        let tip = lab.tip(WORKSPACE_REF);
        lab.git(WORK, &["switch", "-q", "-c", "other", "develop"]);
        fs::write(lab.worktree_manifest(WORK), HOLDER_PROPOSAL).expect("write the copy");
        lab.git(WORK, &["add", ".wsx.conf"]);
        lab.git(
            WORK,
            &["commit", "-q", "-m", "chore(wsx): add workspace manifest"],
        );
        let copy = lab.tip("refs/heads/other");
        lab.git(WORK, &["switch", "-q", "--detach"]);
        lab.git(WORK, &["config", "core.logAllRefUpdates", "false"]);
        lab.git(WORK, &["branch", "-q", "-D", "workspace/dev"]);
        let linked = lab.fixture.checkout(LINKED);
        let linked = linked.to_str().expect("a UTF-8 scenario path");
        lab.git(
            WORK,
            &["worktree", "add", "-q", "-b", "workspace/dev", linked, &tip],
        );
        lab.git(
            WORK,
            &[
                "branch",
                "-q",
                "--set-upstream-to=origin/workspace/dev",
                "workspace/dev",
            ],
        );
        let reflog_exists = |name: &str| {
            lab.fixture
                .git(LINKED, ["reflog", "exists", name])
                .unwrap_or_else(|err| panic!("{err}"))
                .status
                .success()
        };
        assert!(!reflog_exists("HEAD"), "the linked HEAD has a reflog");
        assert!(
            !reflog_exists(WORKSPACE_REF),
            "the workspace branch has a reflog"
        );
        assert!(reflog_exists("refs/heads/other"), "other lost its reflog");
        if hooked {
            install_hook(
                &lab,
                "post-commit",
                "git reset -q --hard HEAD~1 && git switch -q other\n",
            );
        }
        let (output, object) = run(&lab, LINKED, &HOLDER_ARGS);
        if !hooked {
            assert_eq!(
                output.status.code(),
                Some(0),
                "control: {object:?}; stderr: {}",
                stderr(&output)
            );
            assert_eq!(object["outcome"], "applied", "control: {object:?}");
            let commit = object["commit"].as_str().expect("a commit id").to_owned();
            assert_eq!(commit, lab.tip(WORKSPACE_REF), "control");
            assert_eq!(
                lab.text(&["rev-parse", &format!("{commit}^")]),
                format!("{tip}\n"),
                "control"
            );
            assert!(has_wsx_key(&lab), "control: no wsx key was written");
            continue;
        }
        assert_eq!(
            output.status.code(),
            Some(1),
            "{object:?}; stderr: {}",
            stderr(&output)
        );
        assert_eq!(object["outcome"], "refused", "{object:?}");
        assert_eq!(object["refusal"]["kind"], "holder_switched", "{object:?}");
        assert_eq!(object["refusal"]["commit"], Value::Null, "{object:?}");
        assert_eq!(object["refusal"]["committed"], true, "{object:?}");
        assert_eq!(object["commit"], Value::Null, "{object:?}");
        assert!(
            !Value::Object(object.clone()).to_string().contains(&copy),
            "{copy} in the JSON: {object:?}"
        );
        let text = stderr(&output);
        assert!(!text.contains(&copy), "{copy} on stderr: {text}");
        assert_eq!(lab.tip("refs/heads/other"), copy);
        assert_eq!(lab.tip(WORKSPACE_REF), tip);
        assert_eq!(
            String::from_utf8_lossy(&lab.git(LINKED, &["symbolic-ref", "HEAD"])),
            "refs/heads/other\n"
        );
        assert!(!has_wsx_key(&lab), "a wsx key was written");
    }
}

/// Runs `args` in WORK expecting the model refusal `kind`, exit 4, with a
/// message naming each of `named`, and the snapshot of WORK as it was;
/// returns the message.
fn refused_with_kind(lab: &Lab, args: &[&str], kind: &str, named: &[&str]) -> String {
    let before = lab.snapshot(&[WORK]);
    let (output, object) = run(lab, WORK, args);
    assert_eq!(
        output.status.code(),
        Some(4),
        "{args:?}: {object:?}; stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["error"]["kind"], kind, "{args:?}: {object:?}");
    assert_eq!(
        output.status.code().map(i64::from),
        Some(documented_exit(kind))
    );
    let message = error_message(&object);
    for name in named {
        assert!(message.contains(name), "{args:?}: {name} not in {message}");
    }
    assert_eq!(lab.snapshot(&[WORK]), before, "{args:?} wrote something");
    message
}

/// Runs `args` in WORK expecting a ready preview, exit 0.
fn ready_preview(lab: &Lab, args: &[&str]) {
    let (output, object) = run(lab, WORK, args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {object:?}; stderr: {}",
        stderr(&output)
    );
    assert_eq!(object["outcome"], "ready", "{args:?}: {object:?}");
}

/// A workspace branch the commit guard protects (CR-03, INIT-01, T-12-31):
/// with `origin/HEAD` naming `main` and the integration branch `develop`,
/// `--workspace main` refuses `workspace_protected` (exit 4) in the preview
/// and with `--apply`, naming `main` and `wsx.protectedBranches`, and
/// writes nothing. `wsx.protectedBranches workspace/dev` replaces the
/// defaults, so the holder apply of `workspace/dev` refuses the same way.
/// Controls: `main-notes` beside a protected `main` previews ready (exact
/// membership); `develop` keeps `workspace_is_integration` (that check runs
/// first); one empty `wsx.protectedBranches` turns the refusal off; after
/// the key is unset the holder apply succeeds.
#[test]
fn protected_workspace_branch_refuses() {
    let lab = lab(
        "protected_workspace_branch_refuses",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(
        WORK,
        &[
            "push",
            "--quiet",
            "origin",
            "refs/remotes/origin/develop:refs/heads/main",
        ],
    );
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    lab.git(WORK, &["remote", "set-head", "origin", "main"]);
    lab.git(
        WORK,
        &["branch", "--quiet", "--no-track", "main", "origin/main"],
    );
    lab.git(
        WORK,
        &[
            "branch",
            "--quiet",
            "--no-track",
            "main-notes",
            "origin/develop",
        ],
    );
    let main = [
        "init",
        "--json",
        "--workspace",
        "main",
        "--push-remote",
        "origin",
    ];
    let apply_main = [&main[..2], &["--apply"], &main[2..]].concat();

    for args in [&main[..], &apply_main[..]] {
        refused_with_kind(
            &lab,
            args,
            "workspace_protected",
            &["main", "wsx.protectedBranches"],
        );
    }
    ready_preview(
        &lab,
        &[
            "init",
            "--json",
            "--workspace",
            "main-notes",
            "--push-remote",
            "origin",
        ],
    );
    refused_with_kind(
        &lab,
        &[
            "init",
            "--json",
            "--workspace",
            "develop",
            "--push-remote",
            "origin",
        ],
        "workspace_is_integration",
        &["develop"],
    );

    lab.git(WORK, &["config", "--local", "wsx.protectedBranches", ""]);
    ready_preview(&lab, &main);
    lab.git(
        WORK,
        &["config", "--local", "--unset-all", "wsx.protectedBranches"],
    );

    lab.git(
        WORK,
        &[
            "config",
            "--local",
            "wsx.protectedBranches",
            "workspace/dev",
        ],
    );
    refused_with_kind(
        &lab,
        &HOLDER_ARGS,
        "workspace_protected",
        &["workspace/dev", "wsx.protectedBranches"],
    );
    lab.git(
        WORK,
        &["config", "--local", "--unset", "wsx.protectedBranches"],
    );
    lab.applied("unsetting wsx.protectedBranches");
}

/// A workspace branch that may be the base remote's default (WR-07, D-35,
/// INIT-01): with `wsx.protectedBranches` unset and no cached
/// `refs/remotes/origin/HEAD` (`followRemoteHEAD` never, the HEAD deleted),
/// init cannot rule out that a branch on origin is origin's shared
/// default. `--workspace main`, which is on origin, refuses
/// `workspace_may_be_default` (exit 4) in the preview and with `--apply`,
/// naming `main`, `git remote set-head origin --auto` and
/// `wsx.protectedBranches`, and writes nothing; the holder apply of
/// `workspace/dev`, pushed to origin, refuses the same way (D-35's accepted
/// consequence). Controls: `main-notes`, not on origin, previews ready;
/// with `wsx.protectedBranches develop` set, `main` previews ready; with
/// origin's HEAD set to `main`, `main` keeps `workspace_protected`; after
/// the advised `git remote set-head origin --auto` (origin's HEAD names
/// develop), `main` previews ready and the holder apply succeeds.
#[test]
fn workspace_on_a_remote_without_a_cached_head_refuses() {
    let lab = lab(
        "workspace_on_a_remote_without_a_cached_head_refuses",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(
        WORK,
        &[
            "push",
            "--quiet",
            "origin",
            "refs/remotes/origin/develop:refs/heads/main",
        ],
    );
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    lab.git(
        WORK,
        &[
            "config",
            "--local",
            "remote.origin.followRemoteHEAD",
            "never",
        ],
    );
    lab.git(WORK, &["remote", "set-head", "origin", "--delete"]);
    lab.git(
        WORK,
        &["branch", "--quiet", "--no-track", "main", "origin/main"],
    );
    lab.git(
        WORK,
        &[
            "branch",
            "--quiet",
            "--no-track",
            "main-notes",
            "origin/develop",
        ],
    );
    let cached = lab
        .fixture
        .git(
            WORK,
            [
                "rev-parse",
                "--verify",
                "--quiet",
                "refs/remotes/origin/HEAD",
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert!(!cached.status.success(), "origin's HEAD is still cached");
    let main = [
        "init",
        "--json",
        "--workspace",
        "main",
        "--push-remote",
        "origin",
    ];
    let apply_main = [&main[..2], &["--apply"], &main[2..]].concat();

    for args in [&main[..], &apply_main[..]] {
        refused_with_kind(
            &lab,
            args,
            "workspace_may_be_default",
            &[
                "main",
                "git remote set-head origin --auto",
                "wsx.protectedBranches",
                "set wsx.protectedBranches to list the remote's default branch",
                "is missing or names no existing branch",
            ],
        );
    }
    refused_with_kind(
        &lab,
        &HOLDER_ARGS,
        "workspace_may_be_default",
        &[
            "workspace/dev",
            "git remote set-head origin --auto",
            "wsx.protectedBranches",
            "set wsx.protectedBranches to list the remote's default branch",
            "is missing or names no existing branch",
        ],
    );

    ready_preview(
        &lab,
        &[
            "init",
            "--json",
            "--workspace",
            "main-notes",
            "--push-remote",
            "origin",
        ],
    );
    lab.git(
        WORK,
        &["config", "--local", "wsx.protectedBranches", "develop"],
    );
    ready_preview(&lab, &main);
    lab.git(
        WORK,
        &["config", "--local", "--unset", "wsx.protectedBranches"],
    );

    lab.git(WORK, &["remote", "set-head", "origin", "main"]);
    refused_with_kind(
        &lab,
        &main,
        "workspace_protected",
        &["main", "wsx.protectedBranches"],
    );
    lab.git(WORK, &["remote", "set-head", "origin", "--auto"]);
    ready_preview(&lab, &main);
    lab.applied("after git remote set-head origin --auto");
}

/// A workspace branch a dangling remote HEAD names (D-36, WR-17, #114,
/// INIT-01): with `wsx.protectedBranches` unset, `git remote set-head origin
/// main` and then `git branch -r -d origin/main` leave
/// `refs/remotes/origin/HEAD` naming the missing `refs/remotes/origin/main`,
/// the one positive sign that `main` is origin's default. `--workspace main`
/// refuses `workspace_may_be_default` (exit 4) in the preview and with
/// `--apply`, naming the dangling HEAD, `git remote set-head origin --auto`
/// and the advice to list the default branch in `wsx.protectedBranches`
/// (WR-18), and writes no commit and no key. Control: after the advised
/// `git remote set-head origin --auto` (origin's HEAD names develop),
/// `main` previews ready.
#[test]
fn workspace_named_by_a_dangling_remote_head_refuses() {
    let lab = lab(
        "workspace_named_by_a_dangling_remote_head_refuses",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(
        WORK,
        &[
            "push",
            "--quiet",
            "origin",
            "refs/remotes/origin/develop:refs/heads/main",
        ],
    );
    lab.git(WORK, &["fetch", "--quiet", "origin"]);
    lab.git(
        WORK,
        &["branch", "--quiet", "--no-track", "main", "origin/main"],
    );
    lab.git(WORK, &["remote", "set-head", "origin", "main"]);
    lab.git(WORK, &["branch", "-r", "-d", "origin/main"]);
    assert_eq!(
        String::from_utf8_lossy(&lab.git(WORK, &["symbolic-ref", "refs/remotes/origin/HEAD"])),
        "refs/remotes/origin/main\n"
    );
    let target = lab
        .fixture
        .git(
            WORK,
            [
                "rev-parse",
                "--verify",
                "--quiet",
                "refs/remotes/origin/main",
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert!(!target.status.success(), "origin/main still exists");
    let main = [
        "init",
        "--json",
        "--workspace",
        "main",
        "--push-remote",
        "origin",
    ];
    let apply_main = [&main[..2], &["--apply"], &main[2..]].concat();

    for args in [&main[..], &apply_main[..]] {
        refused_with_kind(
            &lab,
            args,
            "workspace_may_be_default",
            &[
                "main",
                "refs/remotes/origin/HEAD names refs/remotes/origin/main",
                "git remote set-head origin --auto",
                "set wsx.protectedBranches to list the remote's default branch",
            ],
        );
    }
    assert!(!has_wsx_key(&lab), "a wsx key was written");

    lab.git(WORK, &["remote", "set-head", "origin", "--auto"]);
    assert_eq!(
        String::from_utf8_lossy(&lab.git(WORK, &["symbolic-ref", "refs/remotes/origin/HEAD"])),
        "refs/remotes/origin/develop\n"
    );
    ready_preview(&lab, &main);
}

#[test]
fn init_rejects_an_invalid_inferred_integration_before_writing() {
    let lab = lab(
        "invalid_remote_default",
        RepoConfig::no_gsd().uninitialized(),
    );
    lab.git(
        WORK,
        &["config", "--local", "wsx.protectedBranches", "main"],
    );
    lab.git(WORK, &["update-ref", "-d", "refs/remotes/origin/develop"]);
    lab.git(WORK, &["update-ref", "-d", "refs/remotes/origin/next"]);
    let mut args = HOLDER_ARGS.to_vec();
    args.extend(["--base-remote", "origin"]);
    for branch in ["-topic", "topic"] {
        let target = format!("refs/remotes/origin/{branch}");
        lab.git(WORK, &["update-ref", &target, "refs/heads/develop"]);
        lab.git(WORK, &["symbolic-ref", "refs/remotes/origin/HEAD", &target]);
        let before = lab.snapshot(&[WORK]);
        let (output, object) = run(&lab, WORK, &args);
        if branch == "-topic" {
            assert_eq!(output.status.code(), Some(5), "{}", stderr(&output));
            assert_eq!(object["error"]["kind"], "remote_default_invalid");
            assert_eq!(lab.snapshot(&[WORK]), before);
            assert!(!lab.worktree_manifest(WORK).exists());
        } else {
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            assert_eq!(object["outcome"], "applied");
            assert_eq!(
                lab.text(&["config", "--local", "--get", "wsx.baseRef"]),
                "topic\n"
            );
            let (output, rerun) = run(&lab, WORK, &args);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            assert_eq!(rerun["outcome"], "already_initialized");
        }
    }
}

#[test]
fn init_preserves_a_symbolic_workspace_ref() {
    let lab = lab("symbolic_workspace", RepoConfig::no_gsd().uninitialized());
    let workspace = lab.tip(WORKSPACE_REF);
    let target = "refs/heads/other";
    lab.git(WORK, &["switch", "--detach", &workspace]);
    lab.git(WORK, &["update-ref", target, &workspace]);
    lab.git(WORK, &["update-ref", "--no-deref", "-d", WORKSPACE_REF]);
    lab.git(WORK, &["symbolic-ref", WORKSPACE_REF, target]);
    let ref_path = lab.common_dir().join(WORKSPACE_REF);
    let alias = fs::read(&ref_path).expect("read workspace alias");
    let worktrees = lab.text(&["worktree", "list", "--porcelain"]);
    let before = lab.snapshot(&[WORK]);
    for mode in ["--dry-run", "--apply"] {
        let (output, object) = run(&lab, WORK, &["init", mode, "--only", "notes", "--json"]);
        assert_eq!(output.status.code(), Some(5), "{}", stderr(&output));
        assert_eq!(object["error"]["kind"], "symbolic_ref");
        assert!(stderr(&output).contains(WORKSPACE_REF));
        assert!(stderr(&output).contains(target));
        assert_eq!(fs::read(&ref_path).expect("read workspace alias"), alias);
        assert_eq!(lab.tip(target), workspace);
        assert_eq!(lab.snapshot(&[WORK]), before);
        assert_eq!(lab.text(&["worktree", "list", "--porcelain"]), worktrees);
        assert!(lab.init_dirs().is_empty());
        assert!(!lab.worktree_manifest(WORK).exists());
    }

    lab.git(
        WORK,
        &["update-ref", "--no-deref", WORKSPACE_REF, &workspace],
    );
    let (output, object) = run(&lab, WORK, &["init", "--only", "notes", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(object["outcome"], "ready");
    lab.applied("direct workspace ref");
    assert_eq!(lab.tip(target), workspace);
}

#[test]
fn init_does_not_suggest_only_for_shared_additions() {
    for (declaration, shared) in [("notes", true), ("notes/todo.md", true), ("other", false)] {
        let mut lab = lab("shared_manifest", RepoConfig::no_gsd().uninitialized());
        lab.fixture
            .write(
                WORK,
                b".wsx.conf",
                format!("shared {declaration}\n").as_bytes(),
            )
            .expect("write manifest");
        lab.fixture
            .commit(WORK, b"existing manifest")
            .expect("commit manifest");

        let (output, object) = run(
            &lab,
            WORK,
            &["init", "--accept-existing-manifest", "--json"],
        );
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let difference = object["differences"]
            .as_array()
            .expect("differences")
            .iter()
            .find(|difference| difference["path"] == "notes/todo.md")
            .expect("added path");
        assert_eq!(difference["classification"], "unclassified");
        assert_eq!(
            difference["suggestion"].as_str(),
            (!shared).then_some("--only notes/todo.md")
        );

        let plain = run_plain(&lab, WORK, &["init", "--accept-existing-manifest"]);
        assert_eq!(plain.status.code(), Some(0), "{}", stderr(&plain));
        assert_eq!(stderr(&plain).contains("--only notes/todo.md"), !shared);
    }
}

#[test]
fn init_distinguishes_empty_remote_flags_from_empty_config() {
    let lab = lab("empty_init_remote", RepoConfig::no_gsd().uninitialized());
    for (flag, key) in [
        ("--base-remote", "wsx.baseRemote"),
        ("--push-remote", "wsx.pushRemote"),
    ] {
        let (output, object) = run(&lab, WORK, &["init", flag, "", "--only", "notes", "--json"]);
        assert_eq!(output.status.code(), Some(4), "{}", stderr(&output));
        assert_eq!(object["error"]["kind"], "key_empty");
        let message = object["error"]["message"].as_str().expect("message");
        assert_eq!(message, format!("{flag} requires a nonempty remote name"));
        assert!(stderr(&output).contains(message));

        let (output, object) = run(
            &lab,
            WORK,
            &["init", flag, "origin", "--only", "notes", "--json"],
        );
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(object["outcome"], "ready");

        lab.git(WORK, &["config", "--local", key, ""]);
        let (output, object) = run(&lab, WORK, &["init", "--only", "notes", "--json"]);
        assert_eq!(output.status.code(), Some(4), "{}", stderr(&output));
        assert_eq!(object["error"]["kind"], "key_empty");
        assert!(stderr(&output).contains(&format!(
            "{key} is set but empty in this repository's config"
        )));
        lab.git(WORK, &["config", "--local", "--unset", key]);
    }
}
