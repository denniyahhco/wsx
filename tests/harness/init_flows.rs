//! D-19's disposable-repository checks for `wsx init` (plan 12-09, INIT-04):
//! a user's whole first session, from a read-only preview through the apply
//! to a passing `wsx check`, installed hooks and guarded pushes and commits,
//! on fixtures shaped like gsd-core (a fork: integration on `upstream`, the
//! workspace pushed to `origin`) and gsd-pi (one remote, `origin/main`), plus a
//! signed manifest commit.
//!
//! Black box: each test drives the built `wsx` and real git, and reads only
//! wsx's exit code, stdout and stderr and git's own view of the repositories.
//! Every refusal sits beside an active control in the same test showing the
//! opposite outcome.
//!
//! Isolation: every fixture is built in its own `harness-init_flows-<name>-`
//! tree under `CARGO_TARGET_TMPDIR`, in the hermetic environment, from the
//! harness presets alone: no real workspace's file is read or copied. A
//! child's environment is changed only through the fixture's own environment
//! or `Command::env` on that child.

use std::fs;
use std::path::PathBuf;
use std::process::Output;

use serde_json::{Map, Value};

use crate::env::{ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{Fixture, RepoConfig, WORK};

/// The `wsx` binary cargo built for this test run.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

/// The workspace branch both repository shapes use.
const WORKSPACE: &str = "personal/workspace";

/// A fixture and the scenario tree holding it, removed when this is dropped
/// (fields drop in order, so the fixture goes first).
struct Lab {
    fixture: Fixture,
    _dirs: ScenarioDirs,
}

/// `config` built in its own `harness-init_flows-<name>-` tree.
fn lab(name: &str, config: RepoConfig) -> Lab {
    let dirs = ScenarioDirs::new("init_flows", name).unwrap_or_else(|err| panic!("{err}"));
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture = Fixture::new(&dirs, env, config).unwrap_or_else(|err| panic!("{err}"));
    Lab {
        fixture,
        _dirs: dirs,
    }
}

/// Everything the preview must leave alone, read without git's optional
/// locks: the refs with their targets, the repository's config file, the
/// index file and the staged entries, the status with ignored and untracked
/// files, and whether `<common>/wsx/init` exists.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    refs: String,
    config: Vec<u8>,
    index: Vec<u8>,
    staged: String,
    status: String,
    init_dir: bool,
}

impl Lab {
    /// Runs git in `checkout` and returns its output, whatever its exit.
    fn try_git(&self, checkout: &str, args: &[&str]) -> Output {
        self.fixture
            .git(checkout, args)
            .unwrap_or_else(|err| panic!("{err}"))
    }

    /// Runs git in `checkout` and returns its stdout; a failing git fails
    /// the test.
    fn git(&self, checkout: &str, args: &[&str]) -> Vec<u8> {
        self.fixture
            .git_ok(checkout, args)
            .unwrap_or_else(|err| panic!("{err}"))
    }

    /// `args` run by git in `checkout`, its stdout as text.
    fn text(&self, checkout: &str, args: &[&str]) -> String {
        String::from_utf8(self.git(checkout, args)).expect("git prints UTF-8 here")
    }

    /// The commit `rev` names in `work`, as hex.
    fn tip(&self, rev: &str) -> String {
        self.text(WORK, &["rev-parse", "--verify", rev])
            .trim_end()
            .to_owned()
    }

    /// The commit `full_ref` names in the bare repository of `remote`,
    /// read with `git for-each-ref`, or `None` when it is absent.
    fn remote_ref(&self, remote: &str, full_ref: &str) -> Option<String> {
        let bare = format!("remotes/{remote}.git");
        let listed = self.text(&bare, &["for-each-ref", "--format=%(objectname)", full_ref]);
        let listed = listed.trim_end();
        (!listed.is_empty()).then(|| listed.to_owned())
    }

    /// Runs the built `wsx` with `args` in `work`, in the fixture's
    /// environment.
    fn wsx(&self, args: &[&str]) -> Output {
        command(WSX, &self.fixture.checkout(WORK), &self.fixture.env)
            .args(args)
            .output()
            .expect("spawn the wsx binary")
    }

    /// Runs the built `wsx` with `args`, which hold `--json`, and reads
    /// its stdout as one JSON object on one line.
    fn wsx_json(&self, args: &[&str]) -> (Output, Map<String, Value>) {
        let output = self.wsx(args);
        let object = one_object(&output);
        (output, object)
    }

    /// Puts a `wsx` that is the built binary first on the PATH every child
    /// of the fixture gets, so the hooks `wsx install-hooks` registers find it
    /// when git runs them (Phase 11, docs/guard.md).
    fn put_wsx_on_path(&mut self) {
        let bin = self.fixture.root.join("wsx-bin");
        fs::create_dir_all(&bin).unwrap_or_else(|err| panic!("create {}: {err}", bin.display()));
        std::os::unix::fs::symlink(WSX, bin.join("wsx")).expect("link the wsx binary");
        let entry = self
            .fixture
            .env
            .iter_mut()
            .find(|(key, _)| key == "PATH")
            .expect("the fixture environment sets PATH");
        let mut path = bin.into_os_string();
        path.push(":");
        path.push(&entry.1);
        entry.1 = path;
    }

    /// The repository's common directory, absolute.
    fn common_dir(&self) -> PathBuf {
        let out = self.text(
            WORK,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        );
        PathBuf::from(out.trim_end())
    }

    /// The snapshot of `work` and its repository.
    fn snapshot(&self) -> Snapshot {
        let common = self.common_dir();
        let read = |path: PathBuf| {
            fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
        };
        let escaped = |args: &[&str]| self.git(WORK, args).escape_ascii().to_string();
        Snapshot {
            refs: escaped(&[
                "--no-optional-locks",
                "for-each-ref",
                "--format=%(objectname) %(refname) %(symref)",
            ]),
            config: read(common.join("config")),
            index: read(common.join("index")),
            staged: escaped(&["--no-optional-locks", "ls-files", "-s", "-z"]),
            status: escaped(&[
                "--no-optional-locks",
                "status",
                "--porcelain=v2",
                "--ignored",
                "--untracked-files=all",
                "-z",
            ]),
            init_dir: common.join("wsx/init").exists(),
        }
    }

    /// `git commit --quiet -m <message>` in `work`, through every installed
    /// hook, whatever its exit.
    fn commit(&self, message: &str) -> Output {
        self.try_git(WORK, &["commit", "--quiet", "-m", message])
    }

    /// The paths staged in `work`, one per line.
    fn staged(&self) -> String {
        self.text(WORK, &["diff", "--cached", "--name-only"])
    }

    /// Writes `content` to `path` in `work` and stages it.
    fn stage(&self, path: &str, content: &str) {
        self.fixture
            .write(WORK, path.as_bytes(), content.as_bytes())
            .unwrap_or_else(|err| panic!("{err}"));
        self.git(WORK, &["add", "--", path]);
    }
}

/// The stderr of `output`, for assertions on prose.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The whole stdout of `output` as one JSON object on one line.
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

/// Steps (3) to (5) of both flows, after a ready preview with `flags`: the
/// same flags with `--apply` commit the manifest on the workspace branch
/// (`applied`), `wsx check` passes on it and `wsx install-hooks` installs
/// the guard. Returns the manifest commit.
fn apply_check_install(lab: &Lab, flags: &[&str]) -> String {
    let before = lab.tip(&format!("refs/heads/{WORKSPACE}"));
    let mut apply = vec!["init", "--apply", "--json"];
    apply.extend(flags);
    let (output, object) = lab.wsx_json(&apply);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "applied", "{object:?}");
    let commit = object["commit"].as_str().expect("a commit id").to_owned();
    assert_eq!(lab.tip(&format!("refs/heads/{WORKSPACE}")), commit);
    assert_eq!(
        lab.text(WORK, &["rev-list", "--parents", "-n", "1", &commit]),
        format!("{commit} {before}\n")
    );

    let output = lab.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));

    let (output, object) = lab.wsx_json(&["install-hooks", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "installed");
    commit
}

/// Step (6) of both flows, pushing to `base` and `push` through the installed
/// pre-push guard: `feature/leak`, made from the workspace tip, carries its
/// personal paths and is refused with the remote ref absent; the control
/// `feature/clean`, made from `<base>/<integration>` with one shared change, is
/// checked and lands on `base`; the workspace branch lands on `push`.
fn guarded_pushes(lab: &Lab, base: &str, push: &str, integration: &str) {
    lab.git(WORK, &["branch", "feature/leak", WORKSPACE]);
    let refused = lab.try_git(WORK, &["push", "--quiet", base, "feature/leak"]);
    let text = stderr(&refused);
    assert_ne!(
        refused.status.code(),
        Some(0),
        "the leak was pushed: {text}"
    );
    assert!(
        text.contains("wsx pre-push: refs/heads/feature/leak would carry personal paths"),
        "the guard refused it: {text}"
    );
    assert_eq!(lab.remote_ref(base, "refs/heads/feature/leak"), None);

    lab.git(
        WORK,
        &[
            "switch",
            "--quiet",
            "-c",
            "feature/clean",
            &format!("{base}/{integration}"),
        ],
    );
    lab.stage("src/clean.txt", "a shared change\n");
    let committed = lab.commit("feat: add a shared change");
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    let clean = lab.tip("refs/heads/feature/clean");
    let pushed = lab.try_git(WORK, &["push", "--quiet", base, "feature/clean"]);
    assert_eq!(pushed.status.code(), Some(0), "{}", stderr(&pushed));
    assert_eq!(
        lab.remote_ref(base, "refs/heads/feature/clean"),
        Some(clean)
    );

    lab.git(WORK, &["switch", "--quiet", WORKSPACE]);
    let workspace = lab.tip(&format!("refs/heads/{WORKSPACE}"));
    let pushed = lab.try_git(WORK, &["push", "--quiet", push, WORKSPACE]);
    assert_eq!(pushed.status.code(), Some(0), "{}", stderr(&pushed));
    assert_eq!(
        lab.remote_ref(push, &format!("refs/heads/{WORKSPACE}")),
        Some(workspace)
    );
}

/// gsd-core's flags as D-18 records them, plus the declarations that make
/// the fork fixture ready: the gsd preset proposes `.planning`, and
/// `.workspace-divergence` is declared `only`.
const GSD_CORE_FLAGS: [&str; 12] = [
    "--workspace",
    WORKSPACE,
    "--base-remote",
    "upstream",
    "--base-ref",
    "next",
    "--push-remote",
    "origin",
    "--preset",
    "gsd",
    "--only",
    ".workspace-divergence",
];

/// The gsd-core shape (D-19, D-02, D-18): remotes `upstream` and `origin`,
/// integration `upstream/next`, workspace branches `personal/workspace` and
/// `personal/workspace-backup`. (1) A preview without `--workspace` stops
/// with exit 3 naming both candidates; (2) gsd-core's flags give a ready
/// preview that changes no ref, config, index or status; (3)-(5) the apply,
/// `wsx check` and `wsx install-hooks` succeed; (6) a branch carrying the
/// personal paths is refused on `upstream` while a clean branch lands there
/// and the workspace branch lands on `origin`; (7) with only `release`
/// protected, a commit staging `.planning/leak.md` on `next` is refused by the
/// installed pre-commit guard with `next` unmoved and the path still staged,
/// while a shared-file commit on `next` and the same personal-path commit
/// on the workspace branch go through.
#[test]
fn fork_layout_end_to_end() {
    let mut config = RepoConfig::devflow()
        .uninitialized()
        .with_remotes("upstream", "origin");
    "next".clone_into(&mut config.integration);
    WORKSPACE.clone_into(&mut config.workspace);
    let mut lab = lab("fork_layout_end_to_end", config);
    lab.git(WORK, &["branch", "personal/workspace-backup"]);
    lab.put_wsx_on_path();

    // (1) Two workspace candidates stop the preview.
    let (output, object) = lab.wsx_json(&["init", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    assert_eq!(object["error"]["kind"], "workspace_candidates");
    let message = object["error"]["message"].as_str().expect("a message");
    for wanted in [
        WORKSPACE,
        "personal/workspace-backup",
        "wsx init --workspace",
    ] {
        assert!(message.contains(wanted), "{wanted:?} in: {message}");
    }

    // (2) gsd-core's flags give a ready preview that writes nothing.
    let before = lab.snapshot();
    let mut preview = vec!["init", "--json"];
    preview.extend(GSD_CORE_FLAGS);
    let (output, object) = lab.wsx_json(&preview);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["mode"], "preview");
    assert_eq!(object["outcome"], "ready", "{object:?}");
    assert_eq!(
        object["proposal"],
        "only .planning\nonly .workspace-divergence\n"
    );
    assert_eq!(lab.snapshot(), before, "the preview wrote something");

    // (3)-(5) Apply, check and install the hooks.
    apply_check_install(&lab, &GSD_CORE_FLAGS);
    for (key, value) in [
        ("wsx.sourceBranch", WORKSPACE),
        ("wsx.baseRef", "next"),
        ("wsx.baseRemote", "upstream"),
        ("wsx.pushRemote", "origin"),
    ] {
        assert_eq!(
            lab.text(WORK, &["config", "--local", "--get", key]),
            format!("{value}\n"),
            "{key}"
        );
    }

    // (6) The personal push is refused; the clean pushes land.
    guarded_pushes(&lab, "upstream", "origin", "next");

    // (7) The installed pre-commit guard judges commits by init's manifest
    // and settings. Only `release` is protected, so the protected-branch
    // rule, which docs/guard.md reports first, does not decide on `next`.
    lab.git(
        WORK,
        &["config", "--local", "wsx.protectedBranches", "release"],
    );
    lab.git(WORK, &["switch", "--quiet", "next"]);
    let next = lab.tip("refs/heads/next");
    assert_eq!(next, lab.tip("refs/remotes/upstream/next"));
    lab.stage(".planning/leak.md", "a personal note\n");
    let refused = lab.commit("docs: add a note");
    let text = stderr(&refused);
    assert_ne!(refused.status.code(), Some(0), "the commit went in: {text}");
    for wanted in ["wsx pre-commit:", ".planning/leak.md"] {
        assert!(text.contains(wanted), "{wanted:?} in: {text}");
    }
    assert_eq!(lab.tip("refs/heads/next"), next, "next moved");
    assert_eq!(
        lab.staged(),
        ".planning/leak.md\n",
        "the path is still staged"
    );

    // Control: a shared-file commit on `next` goes through.
    lab.git(WORK, &["restore", "--staged", "--", ".planning/leak.md"]);
    lab.stage("src/a.txt", "a, changed on next\n");
    let committed = lab.commit("feat: change a");
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    assert_eq!(lab.tip("refs/heads/next^"), next);

    // Control: the same personal path commits on the workspace branch.
    lab.git(WORK, &["switch", "--quiet", WORKSPACE]);
    let workspace = lab.tip(&format!("refs/heads/{WORKSPACE}"));
    lab.git(WORK, &["add", "--", ".planning/leak.md"]);
    let committed = lab.commit("docs: add a note");
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    assert_eq!(lab.tip(&format!("refs/heads/{WORKSPACE}^")), workspace);
    assert_eq!(lab.staged(), "");
}

/// The gsd-pi shape (D-19): one remote `origin` whose default branch is the
/// integration branch `main`, and the workspace `personal/workspace` adding
/// `scratch/README.md` and `scripts/ci-mac.sh` beside the layout's
/// `notes/todo.md`. (1) The preview lists the three as added and unclassified
/// (exit 1) and writes nothing; (2) declaring them makes it ready; (3)-(5)
/// the apply in the checked-out workspace, `wsx check` and `wsx install-hooks`
/// succeed; (6) the personal push to `origin` is refused while a clean branch
/// and the workspace branch land there.
#[test]
fn single_remote_end_to_end() {
    let mut config = RepoConfig::no_gsd().uninitialized();
    "main".clone_into(&mut config.integration);
    WORKSPACE.clone_into(&mut config.workspace);
    let mut lab = lab("single_remote_end_to_end", config);
    let fixture = &mut lab.fixture;
    fixture
        .write(WORK, b"scratch/README.md", b"scratch\n")
        .unwrap_or_else(|err| panic!("{err}"));
    fixture
        .write(WORK, b"scripts/ci-mac.sh", b"#!/bin/sh\n")
        .unwrap_or_else(|err| panic!("{err}"));
    fixture
        .commit(WORK, b"chore(ws): add scratch and a mac CI script\n")
        .unwrap_or_else(|err| panic!("{err}"));
    lab.put_wsx_on_path();

    // (1) The preview lists the three personal paths as unclassified.
    let before = lab.snapshot();
    let (output, object) = lab.wsx_json(&["init", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "not_ready", "{object:?}");
    assert_eq!(object["integration"]["ref"], "refs/remotes/origin/main");
    let differences: Vec<(&str, &str, &str)> = object["differences"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|difference| {
            (
                difference["path"].as_str().expect("a UTF-8 path"),
                difference["status"].as_str().expect("a status"),
                difference["classification"].as_str().expect("a class"),
            )
        })
        .collect();
    assert_eq!(
        differences,
        [
            ("notes/todo.md", "added", "unclassified"),
            ("scratch/README.md", "added", "unclassified"),
            ("scripts/ci-mac.sh", "added", "unclassified"),
        ]
    );
    assert_eq!(lab.snapshot(), before, "the preview wrote something");

    // (2) Declaring them makes the preview ready.
    let flags = [
        "--only",
        "scratch",
        "--only",
        "scripts/ci-mac.sh",
        "--only",
        "notes",
    ];
    let mut preview = vec!["init", "--json"];
    preview.extend(flags);
    let (output, object) = lab.wsx_json(&preview);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "ready", "{object:?}");
    assert_eq!(lab.snapshot(), before, "the preview wrote something");

    // (3)-(5) Apply in the checked-out workspace, check, install the hooks.
    let commit = apply_check_install(&lab, &flags);
    assert_eq!(lab.tip("HEAD"), commit, "the apply committed on HEAD");
    assert_eq!(lab.staged(), "");
    assert_eq!(
        lab.text(WORK, &["config", "--local", "--get", "wsx.baseRef"]),
        "main\n"
    );

    // (6) The personal push is refused; the clean pushes land.
    guarded_pushes(&lab, "origin", "origin", "main");
}

/// One signed apply of `apply_commit_is_signed`: in a fresh fixture that
/// signs commits, `--apply` on the workspace branch, checked out in `work`
/// or, with `elsewhere`, checked out nowhere (the temporary-worktree path),
/// gives `applied` with a commit `git verify-commit` accepts under the
/// fixture's allowed signers, while the workspace commit the preset made
/// before signing was enabled is rejected.
fn signed_apply(name: &str, elsewhere: bool) {
    let lab = lab(name, RepoConfig::no_gsd().uninitialized().with_signing());
    let workspace = format!("refs/heads/{}", lab.fixture.config.workspace);
    let unsigned = lab.tip(&workspace);
    if elsewhere {
        lab.git(WORK, &["switch", "--quiet", "develop"]);
    }
    let (output, object) = lab.wsx_json(&["init", "--apply", "--json", "--only", "notes"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(object["outcome"], "applied", "{object:?}");
    let commit = object["commit"].as_str().expect("a commit id").to_owned();
    assert_eq!(lab.tip(&workspace), commit);
    assert_eq!(lab.tip(&format!("{commit}^")), unsigned);
    let head = if elsewhere {
        "refs/heads/develop"
    } else {
        &workspace
    };
    assert_eq!(
        lab.text(WORK, &["symbolic-ref", "HEAD"]).trim_end(),
        head,
        "the apply path ({name})"
    );

    let verified = lab.try_git(WORK, &["verify-commit", &commit]);
    assert_eq!(
        verified.status.code(),
        Some(0),
        "init's commit is signed ({name}): {}",
        stderr(&verified)
    );
    let control = lab.try_git(WORK, &["verify-commit", &unsigned]);
    assert_ne!(
        control.status.code(),
        Some(0),
        "the preset's unsigned commit verified ({name}): {}",
        stderr(&control)
    );
}

/// D-14, D-19: init's manifest commit goes through the git binary, so a
/// repository that signs commits gets a signed manifest commit on both
/// commit paths: the workspace branch checked out in `work`, and checked
/// out nowhere, where init commits in a temporary worktree. Each path's
/// control is the fixture's earlier, unsigned workspace commit, which
/// `git verify-commit` rejects.
#[test]
fn apply_commit_is_signed() {
    signed_apply("apply_commit_is_signed", false);
    signed_apply("apply_commit_is_signed_temp", true);
}
