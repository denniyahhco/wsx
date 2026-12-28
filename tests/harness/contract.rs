//! The `--json` contract (D-08, D-09, D-11) over real fixtures: every
//! outcome of a command prints exactly one JSON object on stdout, with the
//! command's name and schema version from the binary's own `COMMANDS`
//! table, and human text goes to stderr.
//!
//! Isolation: every test builds its fixture in its own
//! `harness-contract-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the
//! hermetic environment, and spawns the built `wsx` there.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::check::{fetch_moved_develop, lose_origin};
use crate::commands::{COMMANDS, CommandId, CommandSpec};
use crate::cut::{REWRITE_MESSAGE, install_cut_hook, write_cut_record};
use crate::env::{Env, ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{Fixture, ManifestKind, RepoConfig, WORK};
use crate::provenance::hash_blob;
use crate::sync::{
    B_FILE, advance_develop, advanced_after_sync, cherry_pick_conflict, conflict_held_elsewhere,
    conflicting_develop, develop_checkout_then_advance, hook_refuses_merge, rewritten_after_sync,
    untracked_in_the_way,
};

/// The `wsx` binary cargo built for this test run.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

const CUT_SOURCE: &str = "work/.worktrees/topic";
const CUT_PR: &str = "feature/topic-pr";
const CUT_PR_REF: &str = "refs/heads/feature/topic-pr";
const CUT_RECORD: &str = "refs/wsx/cut/feature/topic-pr";
const CUT_RECORD_CHILD: &str = "refs/wsx/cut/feature/topic-pr/old";
const CUT_UPSTREAM: &str = "refs/remotes/origin/develop";
const CUT_USAGE: &str = "usage: wsx cut [--scope <scope>] [--allow-incomplete <reason>] [--allow-dirty] [--force] [<pr-branch>] [--json]";
const HYPHENATED_SOURCE: &str = "workspace/dev-topic-two";
const DEFAULT_CUT_PR: &str = "workspace/dev-topic-two-pr";
const DEFAULT_CUT_REF: &str = "refs/heads/workspace/dev-topic-two-pr";
const DEFAULT_CUT_RECORD: &str = "refs/wsx/cut/workspace/dev-topic-two-pr";

/// The devflow preset with `shared src` declared, the root every cut
/// fixture publishes (D-11): a base for a cut contract that needs another
/// entry too.
fn cut_repo_config() -> RepoConfig {
    RepoConfig::devflow().with_manifest_entry(ManifestKind::Shared, b"src")
}

/// A devflow contract whose manifest declares `shared src`.
fn cut_contract(name: &str) -> Contract {
    contract_with(name, cut_repo_config())
}

/// Gate A (D-12): the workspace branch adds `tools/x.sh`, which no entry
/// classifies, so the cut refuses before it fetches: `origin/develop` has
/// advanced on the remote and its remote-tracking ref stays where it was.
#[test]
fn cut_refuses_an_unclassified_workspace_path_before_fetching() {
    let mut contract = cut_contract("cut_unclassified_path");
    contract.workspace_commit("tools/x.sh", b"tools\n");
    add_cut_source(&contract);
    cut_commit(&mut contract, &[B_FILE], b"feat: add b\n");
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/d.txt", b"d\n")?;
            fixture.commit(clone, b"feat: add d\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    let upstream = contract.tip(CUT_UPSTREAM);
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["outcome"], "refused");
    assert_eq!(object["refusal"]["kind"], "unclassified_path");
    assert_eq!(object["refusal"]["paths"], json!(["tools/x.sh"]));
    assert_eq!(object["fetched"], false);
    assert_eq!(object["base"], Value::Null);
    assert!(diagnostic.contains("tools/x.sh"), "{diagnostic}");
    assert_eq!(contract.tip(CUT_UPSTREAM), upstream);
}

/// Research Pitfall 3: `git fetch` without `wsx sync` leaves the workspace
/// branch behind an integration ref that deleted the seed's `README.md`, so
/// the workspace appears to add it. The Gate A refusal says to sync first.
#[test]
fn cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref() {
    let mut contract = cut_contract("cut_suggests_sync");
    add_cut_source(&contract);
    cut_commit(&mut contract, &[B_FILE], b"feat: add b\n");
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.remove(clone, b"README.md")?;
            fixture.commit(clone, b"chore: drop readme\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["fetch", "--quiet", "origin"]);
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "unclassified_path");
    assert_eq!(object["refusal"]["paths"], json!(["README.md"]));
    let line = diagnostic
        .lines()
        .find(|line| line.starts_with("wsx cut: the workspace branch adds paths"))
        .unwrap_or_else(|| panic!("no Gate A refusal line: {diagnostic}"));
    assert!(line.ends_with("run wsx sync first"), "{line}");
}

/// The new root the Gate B tests publish or refuse (D-13).
const TOOLING_FILE: (&[u8], &[u8]) = (b"tooling/a.txt", b"tooling\n");

/// How the `shared tooling` line reached workspace/dev before feature/topic
/// forks from it: the one input of `tooling_cut`.
enum SharedTooling {
    /// No commit declares it.
    Undeclared,
    /// One commit made directly on workspace/dev declares it.
    CommittedOnWorkspace,
    /// The same commit, made on feature/declare and landed on workspace/dev
    /// with `git merge --no-ff`: the land merge is the only difference.
    LandedFromFeature,
}

/// Appends `shared tooling` to the `.wsx.conf` of the branch checked out in
/// `work` and commits it as `chore: declare shared tooling`.
fn declare_shared_tooling(contract: &mut Contract) {
    declare_shared_tooling_as(contract, "chore: declare shared tooling");
}

/// Appends `shared tooling` to the `.wsx.conf` of the branch checked out in
/// `work` and commits only that file as `message`.
fn declare_shared_tooling_as(contract: &mut Contract, message: &str) {
    let path = contract.fixture.checkout(WORK).join(".wsx.conf");
    let mut manifest = fs::read(&path).unwrap_or_else(|err| panic!("read .wsx.conf: {err}"));
    manifest.extend_from_slice(b"shared tooling\n");
    contract
        .fixture
        .write(WORK, b".wsx.conf", &manifest)
        .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["add", "--", ".wsx.conf"]);
    contract
        .fixture
        .git_tick(WORK, ["commit", "--quiet", "-m", message])
        .unwrap_or_else(|err| panic!("{err}"));
}

/// A cut contract whose workspace/dev got `shared tooling` as `line` says,
/// then feature/topic forked from it and committed `TOOLING_FILE` as
/// `feat: add tooling`. Every name, path, byte and message is fixed here.
fn tooling_cut(name: &str, line: SharedTooling) -> Contract {
    let mut contract = cut_contract(name);
    match line {
        SharedTooling::Undeclared => {}
        SharedTooling::CommittedOnWorkspace => declare_shared_tooling(&mut contract),
        SharedTooling::LandedFromFeature => {
            contract.git(&["switch", "--quiet", "-c", "feature/declare"]);
            declare_shared_tooling(&mut contract);
            contract.git(&["switch", "--quiet", "workspace/dev"]);
            contract
                .fixture
                .git_tick(
                    WORK,
                    [
                        "merge",
                        "--quiet",
                        "--no-ff",
                        "--no-edit",
                        "feature/declare",
                    ],
                )
                .unwrap_or_else(|err| panic!("{err}"));
        }
    }
    add_cut_source(&contract);
    cut_commit(&mut contract, &[TOOLING_FILE], b"feat: add tooling\n");
    contract
}

/// Where feature/topic forks in `split_root_cut`.
enum ForkSource {
    /// At develop, which the workspace line reaches only through a merge's
    /// second parent.
    Integration,
    /// At the workspace tip.
    Workspace,
}

/// A cut contract whose workspace/dev is rebuilt so that its first-parent
/// line starts at a root commit of its own and reaches develop only through
/// a merge's second parent, with `shared tooling` then committed on it;
/// feature/topic forks as `fork` says and commits `TOOLING_FILE`. Every
/// name, path, byte and message is fixed here.
fn split_root_cut(name: &str, fork: ForkSource) -> Contract {
    let mut contract = cut_contract(name);
    let tree = contract.tip("HEAD^{tree}");
    let commit_tree = |contract: &mut Contract, args: &[&str]| -> String {
        let out = contract
            .fixture
            .git_tick(WORK, ["commit-tree"].iter().chain(args))
            .unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8(out)
            .expect("commit-tree prints hex")
            .trim_end()
            .to_owned()
    };
    let root = commit_tree(
        &mut contract,
        &[&tree, "-m", "chore: start the workspace line"],
    );
    let develop = contract.tip("refs/heads/develop");
    let merge = commit_tree(
        &mut contract,
        &[
            &tree,
            "-p",
            &root,
            "-p",
            &develop,
            "-m",
            "Merge branch 'develop' into workspace/dev",
        ],
    );
    contract.git(&["reset", "--quiet", "--hard", &merge]);
    declare_shared_tooling(&mut contract);
    match fork {
        ForkSource::Workspace => add_cut_source(&contract),
        ForkSource::Integration => {
            contract.git(&[
                "worktree",
                "add",
                "--quiet",
                "-b",
                "feature/topic",
                ".worktrees/topic",
                "develop",
            ]);
        }
    }
    cut_commit(&mut contract, &[TOOLING_FILE], b"feat: add tooling\n");
    contract
}

/// The refusal every strict-rule refusal test expects: exit 1,
/// `unauthorized_path` naming `tooling/a.txt`, nothing published.
fn assert_tooling_refused(contract: &Contract, args: &[&str]) {
    let (object, diagnostic) = contract.cut_with_args(args, 1);
    assert_eq!(
        object["refusal"]["kind"], "unauthorized_path",
        "{diagnostic}"
    );
    assert_eq!(object["refusal"]["paths"], json!(["tooling/a.txt"]));
    assert!(!contract.has_ref(CUT_PR_REF));
    assert!(!contract.has_ref(CUT_RECORD));
    contract.cut_temp_is_empty();
}

/// Direct-only (D-13, f2): `shared tooling` reached workspace/dev only
/// through a landed feature, so it authorizes nothing. The control is
/// `cut_accepts_a_shared_entry_committed_on_the_workspace_branch`.
#[test]
fn cut_refuses_a_shared_entry_that_arrived_through_a_landed_feature() {
    let contract = tooling_cut("cut_shared_landed", SharedTooling::LandedFromFeature);
    assert_tooling_refused(&contract, &[CUT_PR]);
}

/// V1 (D-13): a declaration committed directly on workspace/dev after
/// feature/b forked is outside the source, so it authorizes.
#[test]
fn cut_accepts_a_shared_entry_declared_on_the_workspace_after_the_fork() {
    let mut contract = cut_contract("cut_shared_after_fork");
    add_cut_source(&contract);
    contract.cut_git(&["branch", "-m", "feature/b"]);
    declare_shared_tooling(&mut contract);
    contract
        .fixture
        .write(CUT_SOURCE, b"tooling/b.txt", b"tooling\n")
        .unwrap();
    contract
        .fixture
        .commit(CUT_SOURCE, b"feat: add tooling\n")
        .unwrap();
    let (object, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut", "{diagnostic}");
    assert!(
        !contract
            .git(&["ls-tree", CUT_PR_REF, "--", "tooling/b.txt"])
            .is_empty()
    );
}

/// (c) self-declaration: a scoped workspace commit adds `tooling/a.txt` and
/// declares `shared tooling` itself; the pick is in the cut range.
#[test]
fn cut_refuses_a_shared_entry_a_picked_workspace_commit_declares() {
    let mut contract = cut_contract("cut_shared_self_declared");
    let path = contract.fixture.checkout(WORK).join(".wsx.conf");
    let mut manifest = fs::read(&path).unwrap();
    manifest.extend_from_slice(b"shared tooling\n");
    contract
        .fixture
        .write(WORK, b".wsx.conf", &manifest)
        .unwrap();
    contract
        .fixture
        .write(WORK, TOOLING_FILE.0, TOOLING_FILE.1)
        .unwrap();
    contract
        .fixture
        .commit(WORK, b"feat(7): add tooling\n")
        .unwrap();
    add_cut_source(&contract);
    assert_tooling_refused(&contract, &["--scope", "7", CUT_PR]);
}

/// (c split): the scoped pick adds `tooling/a.txt`, then an unscoped
/// workspace commit declares `shared tooling`; the declaration is after the
/// oldest pick inside the source, so it is in the cut range.
#[test]
fn cut_refuses_a_shared_entry_declared_after_the_oldest_pick() {
    let mut contract = cut_contract("cut_shared_after_pick");
    contract
        .fixture
        .write(WORK, TOOLING_FILE.0, TOOLING_FILE.1)
        .unwrap();
    contract
        .fixture
        .commit(WORK, b"feat(7): add tooling\n")
        .unwrap();
    declare_shared_tooling(&mut contract);
    add_cut_source(&contract);
    assert_tooling_refused(&contract, &["--scope", "7", CUT_PR]);
}

/// (c5): a scoped commit that changes only `.wsx.conf` is selected and
/// dropped; its declaration is in the cut range, so the later scoped pick's
/// `tooling/a.txt` is not authorized.
#[test]
fn cut_refuses_a_shared_entry_a_dropped_scoped_commit_declares() {
    let mut contract = cut_contract("cut_shared_dropped");
    declare_shared_tooling_as(&mut contract, "chore(7): declare shared tooling");
    contract
        .fixture
        .write(WORK, TOOLING_FILE.0, TOOLING_FILE.1)
        .unwrap();
    contract
        .fixture
        .commit(WORK, b"feat(7): add tooling\n")
        .unwrap();
    add_cut_source(&contract);
    assert_tooling_refused(&contract, &["--scope", "7", CUT_PR]);
}

/// D-13, A-10-05-1: the source forks from develop, which the rebuilt
/// workspace line reaches only through a merge's second parent, so no
/// commit on that line is a fork point and nothing authorizes, although the
/// source and the workspace share history.
#[test]
fn cut_refuses_a_new_path_when_no_workspace_commit_is_a_fork_point() {
    let contract = split_root_cut("cut_no_fork_point", ForkSource::Integration);
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(
        object["refusal"]["kind"], "unauthorized_path",
        "{diagnostic}"
    );
    assert_eq!(object["refusal"]["paths"], json!(["tooling/a.txt"]));
    assert!(!contract.has_ref(CUT_PR_REF));
    assert!(!contract.has_ref(CUT_RECORD));
    contract.cut_temp_is_empty();
}

/// The control of `cut_refuses_a_new_path_when_no_workspace_commit_is_a_fork_point`:
/// forked from the rebuilt workspace, the fork point is the declaring commit,
/// outside the cut range, so `tooling/a.txt` publishes.
#[test]
fn cut_accepts_a_new_path_when_the_source_forks_from_the_rebuilt_workspace() {
    let contract = split_root_cut("cut_fork_point_rebuilt", ForkSource::Workspace);
    let (object, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut", "{diagnostic}");
    assert!(
        !contract
            .git(&["ls-tree", CUT_PR_REF, "--", "tooling/a.txt"])
            .is_empty()
    );
}

/// Gate B (D-13): the PR adds `tooling/a.txt`, which no shared entry
/// authorizes, so the cut refuses after the fetch and the replay, naming the
/// path, and writes neither the PR branch nor its record.
#[test]
fn cut_refuses_an_unauthorized_new_path() {
    let contract = tooling_cut("cut_unauthorized_path", SharedTooling::Undeclared);
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["outcome"], "refused");
    assert_eq!(object["refusal"]["kind"], "unauthorized_path");
    assert_eq!(object["refusal"]["paths"], json!(["tooling/a.txt"]));
    assert_eq!(object["fetched"], true);
    assert!(diagnostic.contains("tooling/a.txt"), "{diagnostic}");
    assert!(!contract.has_ref(CUT_PR_REF));
    assert!(!contract.has_ref(CUT_RECORD));
    contract.cut_temp_is_empty();
}

/// The control of `cut_refuses_an_unauthorized_new_path` and of the
/// direct-only test: the same `shared tooling` committed directly on
/// workspace/dev before the fork authorizes `tooling/a.txt`.
#[test]
fn cut_accepts_a_shared_entry_committed_on_the_workspace_branch() {
    let contract = tooling_cut(
        "cut_shared_on_workspace",
        SharedTooling::CommittedOnWorkspace,
    );
    let (object, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut", "{diagnostic}");
    assert!(
        !contract
            .git(&["ls-tree", CUT_PR_REF, "--", "tooling/a.txt"])
            .is_empty(),
        "the PR tree lacks tooling/a.txt"
    );
}

fn cut_fixture(name: &str, own_commit: bool) -> Contract {
    let mut contract = cut_contract(name);
    add_cut_source(&contract);
    if own_commit {
        cut_commit(&mut contract, &[B_FILE], b"feat: add b\n\nCommit body.\n");
    }
    contract
}

fn add_cut_source(contract: &Contract) {
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        "feature/topic",
        ".worktrees/topic",
        "HEAD",
    ]);
}

fn hyphenated_cut_fixture(name: &str) -> Contract {
    let contract = cut_fixture(name, true);
    contract.cut_git(&["branch", "-m", HYPHENATED_SOURCE]);
    contract.git(&[
        "update-ref",
        "refs/wsx/new/workspace/dev-topic-two",
        "refs/heads/workspace/dev",
    ]);
    contract.unset_source_branch();
    contract
}

impl Contract {
    fn cut_git(&self, args: &[&str]) -> Vec<u8> {
        self.fixture
            .git_ok(CUT_SOURCE, args)
            .unwrap_or_else(|err| panic!("{err}"))
    }

    fn cut(&self, branch: &str, exit: i32) -> (Map<String, Value>, String) {
        self.cut_with_args(&[branch], exit)
    }

    fn cut_with_args(&self, args: &[&str], exit: i32) -> (Map<String, Value>, String) {
        let output = command(WSX, &self.fixture.checkout(CUT_SOURCE), &self.fixture.env)
            .args(["cut", "--json"])
            .args(args)
            .output()
            .expect("spawn wsx cut");
        cut_output(&output, exit)
    }

    fn cut_temp_parent(&self) -> PathBuf {
        let common = self.git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]);
        Path::new(OsStr::from_bytes(common.strip_suffix(b"\n").unwrap())).join("wsx/cut")
    }

    fn add_detached_worktree(&self, path: &Path) {
        self.git(&[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            path.to_str().expect("a UTF-8 scratch path"),
            "origin/develop",
        ]);
    }

    fn add_cut_leftover(&self) -> PathBuf {
        let root = self.cut_temp_parent();
        assert!(root.starts_with(self.fixture.checkout(WORK)));
        let path = root.join("99999-0");
        self.add_detached_worktree(&path);
        path
    }

    fn lists_worktree(&self, path: &Path) -> bool {
        self.git(&["worktree", "list", "--porcelain", "-z"])
            .split(|byte| *byte == 0)
            .any(|field| field.strip_prefix(b"worktree ") == Some(path.as_os_str().as_bytes()))
    }

    fn cut_temp_is_empty(&self) {
        let cut = self.cut_temp_parent();
        assert!(
            !cut.exists() || fs::read_dir(&cut).unwrap().next().is_none(),
            "{} is not empty",
            cut.display()
        );
        let listed = self.cut_git(&["worktree", "list", "--porcelain", "-z"]);
        assert!(!listed.split(|byte| *byte == 0).any(|field| {
            field
                .strip_prefix(b"worktree ")
                .is_some_and(|path| Path::new(OsStr::from_bytes(path)).starts_with(&cut))
        }));
    }

    fn cut_publishes_nothing(&self) {
        self.cut_refs_are_absent();
        self.cut_temp_is_empty();
    }

    fn cut_refs_are_absent(&self) {
        assert!(
            self.git(&[
                "for-each-ref",
                "--format=%(refname)",
                CUT_PR_REF,
                CUT_RECORD
            ])
            .is_empty()
        );
    }

    fn cut_source_state(&self) -> [Vec<u8>; 4] {
        [
            self.cut_git(&["symbolic-ref", "HEAD"]),
            self.cut_git(&["rev-parse", "HEAD"]),
            self.cut_git(&["ls-files", "--stage", "-z"]),
            self.cut_git(&["status", "--porcelain", "-z", "--untracked-files=all"]),
        ]
    }

    fn cut_local_refs(&self) -> Vec<u8> {
        self.git(&[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/heads",
            "refs/wsx/cut",
        ])
    }
}

fn cut_output(output: &Output, exit: i32) -> (Map<String, Value>, String) {
    let diagnostic = stderr(output);
    assert_eq!(
        output.status.code(),
        Some(exit),
        "stderr: {diagnostic}\nstdout: {}",
        output.stdout.escape_ascii()
    );
    (one_object(output), diagnostic)
}

#[test]
fn cut_without_a_name_appends_pr_to_the_source_branch() {
    let contract = hyphenated_cut_fixture("cut_default_name");
    let check_workspace = || {
        let output = contract.wsx(&["check", "--json"]);
        assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
        one_object(&output)["workspace"]["branch"].clone()
    };
    let workspace_before = check_workspace();
    assert_eq!(workspace_before, "workspace/dev");
    let (object, _) = contract.cut_with_args(&[], 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["pr_branch"], DEFAULT_CUT_PR);
    assert_eq!(object["record_ref"], DEFAULT_CUT_RECORD);
    assert_eq!(object["record"], contract.tip(DEFAULT_CUT_RECORD));
    let pr_tip = contract.tip(DEFAULT_CUT_REF);
    assert_eq!(
        object["replayed"],
        json!([{"source": contract.tip("refs/heads/workspace/dev-topic-two"), "commit": pr_tip}])
    );
    assert_eq!(
        contract.git(&["rev-list", "--count", &format!("{CUT_UPSTREAM}..{pr_tip}")]),
        b"1\n"
    );
    assert_eq!(check_workspace(), workspace_before);
}

#[test]
fn cut_with_a_name_uses_it() {
    let contract = hyphenated_cut_fixture("cut_given_name");
    let (object, _) = contract.cut("feature/other", 0);
    assert_eq!(object["pr_branch"], "feature/other");
    assert_eq!(object["pr_tip"], contract.tip("refs/heads/feature/other"));
    assert!(!contract.has_ref(DEFAULT_CUT_REF));
}

#[test]
fn cut_without_a_name_on_a_detached_head_refuses() {
    let contract = cut_fixture("cut_detached_default_name", true);
    contract.cut_git(&["checkout", "--quiet", "--detach"]);
    let before = contract.cut_local_refs();
    let (object, _) = contract.cut_with_args(&[], 1);
    assert_eq!(object["refusal"]["kind"], "detached_source");
    assert!(object["pr_branch"].is_null());
    assert!(object["record_ref"].is_null());
    assert_eq!(contract.cut_local_refs(), before);
    contract.cut_temp_is_empty();
}

fn assert_protected_cut_name(fixture: &str, branch: &str) {
    let mut contract = cut_fixture(fixture, true);
    contract.git(&["branch", "--delete", "develop"]);
    assert!(!contract.has_ref("refs/heads/develop"));
    let stale = contract.tip(CUT_UPSTREAM);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/upstream.txt", b"upstream\n")?;
            fixture.commit(clone, b"feat: advance develop\n")
        })
        .unwrap();
    let remote_tip = contract
        .fixture
        .git_ok("remotes/origin.git", ["rev-parse", "refs/heads/develop"])
        .unwrap();
    assert_ne!(remote_tip.trim_ascii_end(), stale.as_bytes());
    let refs = || contract.git(&["for-each-ref", "--format=%(refname) %(objectname)"]);
    let before = refs();

    let (object, diagnostic) = contract.cut(branch, 2);
    assert_eq!(object["error"]["kind"], "usage");
    assert_eq!(object["error"]["exit_code"], 2);
    let message = object["error"]["message"].as_str().unwrap();
    assert!(message.contains(branch), "{message}");
    assert!(
        diagnostic.lines().any(|line| line == CUT_USAGE),
        "{diagnostic}"
    );
    assert_eq!(contract.tip(CUT_UPSTREAM), stale, "the base was fetched");
    assert_eq!(refs(), before, "a ref changed");
    contract.cut_temp_is_empty();
}

#[test]
fn cut_named_for_the_workspace_branch_is_a_usage_error() {
    assert_protected_cut_name("cut_named_workspace", "workspace/dev");
}

#[test]
fn cut_named_for_the_source_branch_is_a_usage_error() {
    assert_protected_cut_name("cut_named_source", "feature/topic");
}

#[test]
fn cut_named_for_the_integration_branch_is_a_usage_error() {
    assert_protected_cut_name("cut_named_integration", "develop");
}

#[test]
fn cut_named_for_a_protected_branch_without_json_prints_only_stderr() {
    let contract = cut_fixture("cut_protected_plain", true);
    contract.cut_git(&["checkout", "--quiet", "--detach"]);
    let output = command(
        WSX,
        &contract.fixture.checkout(CUT_SOURCE),
        &contract.fixture.env,
    )
    .args(["cut", "workspace/dev"])
    .output()
    .expect("spawn wsx cut");
    let diagnostic = stderr(&output);
    assert_eq!(output.status.code(), Some(2), "{diagnostic}");
    assert!(output.stdout.is_empty());
    assert!(
        diagnostic
            .lines()
            .any(|line| line.starts_with("wsx: ") && line.contains("workspace/dev")),
        "{diagnostic}"
    );
    assert!(
        diagnostic.lines().any(|line| line == CUT_USAGE),
        "{diagnostic}"
    );
}

#[test]
fn cut_with_an_invalid_name_is_a_usage_error_before_the_repository_is_read() {
    let contract = contract("cut_invalid_name");
    let outside = contract
        .fixture
        .checkout(WORK)
        .parent()
        .unwrap()
        .to_path_buf();
    let output = command(WSX, &outside, &contract.fixture.env)
        .args(["cut", "--json", "feature/one..two"])
        .env("GIT_CEILING_DIRECTORIES", outside.parent().unwrap())
        .output()
        .expect("spawn wsx cut");
    let diagnostic = stderr(&output);
    assert_eq!(output.status.code(), Some(2), "{diagnostic}");
    let object = one_object(&output);
    assert_eq!(object["error"]["kind"], "usage");
    assert!(diagnostic.contains("takes a branch name git accepts"));
    assert!(
        diagnostic.lines().any(|line| line == CUT_USAGE),
        "{diagnostic}"
    );
}

#[test]
fn cut_replays_the_branch_onto_the_fetched_base() {
    let mut contract = cut_fixture("cut_fetched_base", true);
    let stale = contract.tip(CUT_UPSTREAM);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/upstream.txt", b"upstream\n")?;
            fixture.commit(clone, b"feat: advance develop\n")
        })
        .unwrap();
    let remote_refs = || {
        contract
            .fixture
            .git_ok(
                "remotes/origin.git",
                ["for-each-ref", "--format=%(refname) %(objectname)"],
            )
            .unwrap()
    };
    let remote_before = remote_refs();
    let new_base = contract
        .fixture
        .git_ok("remotes/origin.git", ["rev-parse", "refs/heads/develop"])
        .unwrap();
    let new_base = std::str::from_utf8(new_base.trim_ascii_end()).unwrap();
    assert_ne!(new_base, stale);
    let source = contract.tip("refs/heads/feature/topic");
    let index_before = contract.cut_git(&["ls-files", "--stage", "-z"]);
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["base"], new_base);
    assert_eq!(object["fetched"], true);
    assert_eq!(contract.tip(CUT_UPSTREAM), new_base);
    let pr = contract.tip(CUT_PR_REF);
    assert_eq!(object["pr_tip"], pr);
    assert_eq!(
        contract.git(&["show", "-s", "--format=%P", &pr]),
        format!("{new_base}\n").into_bytes()
    );
    let metadata = |id| contract.git(&["log", "-1", "--format=%an%x00%ae%x00%aI%x00%B", id]);
    assert_eq!(metadata(&source), metadata(&pr));
    assert_eq!(
        object["replayed"],
        json!([{"source": source, "commit": pr}])
    );
    assert_eq!(object["record_ref"], CUT_RECORD);
    assert_eq!(object["record"], contract.tip(CUT_RECORD));
    assert_eq!(contract.git(&["cat-file", "-t", CUT_RECORD]), b"blob\n");
    assert_eq!(contract.git(&["cat-file", "blob", CUT_RECORD]), format!("wsx-cut 1\nsource feature/topic\nsource-tip {source}\npr-tip {pr}\nbase {new_base}\npick {source} {pr}\n").into_bytes());
    let pr_config = contract
        .fixture
        .git(
            WORK,
            ["config", "--get-regexp", "^branch\\.feature/topic-pr\\."],
        )
        .unwrap();
    assert_eq!(pr_config.status.code(), Some(1));
    assert!(pr_config.stdout.is_empty());
    assert_eq!(
        contract.cut_git(&["symbolic-ref", "HEAD"]),
        b"refs/heads/feature/topic\n"
    );
    assert_eq!(contract.tip("refs/heads/feature/topic"), source);
    assert_eq!(
        contract.cut_git(&["ls-files", "--stage", "-z"]),
        index_before
    );
    assert!(
        contract
            .cut_git(&["status", "--porcelain", "--untracked-files=all"])
            .is_empty()
    );
    assert_eq!(remote_refs(), remote_before);
    contract.cut_temp_is_empty();
}

fn cut_commit(contract: &mut Contract, files: &[(&[u8], &[u8])], message: &[u8]) -> String {
    for (path, content) in files {
        contract.fixture.write(CUT_SOURCE, path, content).unwrap();
    }
    contract.fixture.commit(CUT_SOURCE, message).unwrap();
    contract.tip("refs/heads/feature/topic")
}

fn raw_cut_message(contract: &Contract, reference: &str) -> Vec<u8> {
    let raw = contract.git(&["cat-file", "commit", reference]);
    let end = raw.windows(2).position(|bytes| bytes == b"\n\n").unwrap();
    raw[end + 2..].to_vec()
}

#[test]
fn cut_keeps_the_message_under_a_rewriting_prepare_commit_msg_hook() {
    let contract = cut_fixture("cut_keep_hook_message", true);
    let source = raw_cut_message(&contract, "refs/heads/feature/topic");
    assert!(!source.ends_with(b"REWRITTEN BY HOOK\n"));
    install_cut_hook(&contract.fixture, "prepare-commit-msg", REWRITE_MESSAGE).unwrap();
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut");
    let replayed = raw_cut_message(&contract, CUT_PR_REF);
    assert_eq!(
        replayed,
        source,
        "the replayed commit message was {}",
        replayed.escape_ascii()
    );
}

#[test]
fn a_plain_commit_runs_the_rewriting_hook() {
    let mut contract = cut_fixture("cut_plain_commit_hook", true);
    install_cut_hook(&contract.fixture, "prepare-commit-msg", REWRITE_MESSAGE).unwrap();
    let plain = cut_commit(
        &mut contract,
        &[(b"src/plain.txt", b"plain commit\n")],
        b"feat: plain commit\n",
    );
    assert_eq!(
        raw_cut_message(&contract, &plain),
        b"feat: plain commit\n\nREWRITTEN BY HOOK\n"
    );
}

const REPLAY_HOOK_EVENTS: [&str; 4] = [
    "post-checkout",
    "post-index-change",
    "prepare-commit-msg",
    "post-commit",
];

fn cut_hook_log_fixture(name: &str) -> (Contract, PathBuf) {
    let mut contract = cut_fixture(name, true);
    cut_commit(
        &mut contract,
        &[(b"src/c.txt", b"second commit\n")],
        b"feat: second commit\n",
    );
    let log = contract.fixture.root.join("cut-hook-log");
    fs::write(&log, b"").unwrap();
    contract
        .fixture
        .env
        .push(("WSX_TEST_HOOK_LOG".into(), log.as_os_str().into()));
    (contract, log)
}

fn assert_cut_silenced_hooks(contract: &Contract, log: &Path) {
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["replayed"].as_array().unwrap().len(), 2);
    let events = fs::read_to_string(log).unwrap();
    assert!(events.is_empty(), "hooks ran during replay:\n{events}");
}

#[test]
fn cut_runs_no_replay_hooks_from_the_hooks_directory() {
    let (contract, log) = cut_hook_log_fixture("cut_hooks_directory");
    for event in REPLAY_HOOK_EVENTS
        .into_iter()
        .chain(["pre-commit", "commit-msg"])
    {
        let script = format!("#!/bin/sh\nprintf '%s\\n' '{event}' >> \"$WSX_TEST_HOOK_LOG\"\n");
        install_cut_hook(&contract.fixture, event, script.as_bytes()).unwrap();
    }
    assert_cut_silenced_hooks(&contract, &log);
}

#[test]
fn cut_runs_no_replay_hooks_defined_in_configuration() {
    let (mut contract, log) = cut_hook_log_fixture("cut_hooks_config");
    for event in REPLAY_HOOK_EVENTS {
        contract.git(&["config", &format!("hook.log-{event}.event"), event]);
        contract.git(&[
            "config",
            &format!("hook.log-{event}.command"),
            &format!("printf '%s\\n' '{event}' >> \"$WSX_TEST_HOOK_LOG\""),
        ]);
    }
    contract.fixture.env.extend([
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        (
            "GIT_CONFIG_KEY_0".into(),
            "hook.post-checkout.enabled".into(),
        ),
        ("GIT_CONFIG_VALUE_0".into(), "true".into()),
        (
            "GIT_CONFIG_PARAMETERS".into(),
            "'hook.post-checkout.enabled'='true'".into(),
        ),
    ]);
    let config = contract.git(&["config", "--local", "--list", "-z"]);
    assert_cut_silenced_hooks(&contract, &log);
    assert_eq!(contract.git(&["config", "--local", "--list", "-z"]), config);
}

#[test]
fn cut_publish_still_runs_the_reference_transaction_hook() {
    let (contract, log) = cut_hook_log_fixture("cut_publish_hook");
    install_cut_hook(
        &contract.fixture,
        "reference-transaction",
        b"#!/bin/sh\n{ printf 'state %s\\n' \"$1\"; cat; } >> \"$WSX_TEST_HOOK_LOG\"\n",
    )
    .unwrap();
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut");
    let events = fs::read_to_string(log).unwrap();
    assert!(
        events.split("state ").any(|event| {
            event.strip_prefix("committed\n").is_some_and(|refs| {
                let published = |name: &str| {
                    refs.lines()
                        .any(|line| line.rsplit_once(' ').is_some_and(|(_, path)| path == name))
                };
                published(CUT_PR_REF) && published(CUT_RECORD)
            })
        }),
        "no committed transaction included both cut refs:\n{events}"
    );
}

/// The four records `wsx install-hooks` registers, in the order
/// `git config --get-regexp` prints them: two friendly names, each with its
/// plain command and its event (D-02, D-03).
const WSX_HOOK_RECORDS: [(&str, &str); 4] = [
    ("hook.wsx-pre-commit.command", "wsx pre-commit"),
    ("hook.wsx-pre-commit.event", "pre-commit"),
    ("hook.wsx-pre-push.command", "wsx pre-push"),
    ("hook.wsx-pre-push.event", "pre-push"),
];

/// The branch the installed-hook fixture protects.
const PROTECTED: &str = "trunk";

/// What the installer must leave alone in `work`: every hook file with its
/// bytes, the index and the working tree's status.
#[derive(Debug, PartialEq, Eq)]
struct UntouchedState {
    hooks: Vec<(PathBuf, Vec<u8>)>,
    index: Vec<u8>,
    status: Vec<u8>,
}

impl Contract {
    /// Puts a `wsx` that is the built binary first on the PATH every child
    /// of the fixture gets, git's hooks included (D-03), and returns its
    /// directory.
    fn put_wsx_on_path(&mut self) -> PathBuf {
        let bin = self.fixture.root.join("wsx-bin");
        fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink(WSX, bin.join("wsx")).unwrap();
        let mut found = false;
        for (key, value) in &mut self.fixture.env {
            if key == "PATH" {
                let mut path = bin.clone().into_os_string();
                path.push(":");
                path.push(&*value);
                *value = path;
                found = true;
            }
        }
        assert!(found, "the fixture environment sets PATH");
        bin
    }

    /// `work`'s common dir, absolute.
    fn common_dir(&self) -> PathBuf {
        let common = self.git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]);
        PathBuf::from(OsStr::from_bytes(common.strip_suffix(b"\n").unwrap()))
    }

    /// Writes `content` as the loose ref file of `full_ref`, as no git command
    /// would.
    fn write_loose_ref(&self, full_ref: &str, content: &[u8]) {
        let path = self.common_dir().join(full_ref);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Every record under the two reserved hook names, as
    /// (scope, origin, key, value) from one origin-aware read in `work`.
    fn wsx_hook_records(&self) -> Vec<(String, String, String, String)> {
        let output = self
            .fixture
            .git(
                WORK,
                [
                    "config",
                    "-z",
                    "--show-scope",
                    "--show-origin",
                    "--get-regexp",
                    r"^hook\.wsx-pre-(commit|push)\.",
                ],
            )
            .unwrap_or_else(|err| panic!("{err}"));
        if output.status.code() == Some(1) && output.stdout.is_empty() {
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
        fields
            .chunks(3)
            .map(|record| {
                let (key, value) = record[2].split_once('\n').expect("a record with a value");
                (
                    record[0].clone(),
                    record[1].clone(),
                    key.to_owned(),
                    value.to_owned(),
                )
            })
            .collect()
    }

    /// The installer's untouchable state in `work`.
    fn untouched_state(&self) -> UntouchedState {
        let hooks_dir = self.common_dir().join("hooks");
        let mut hooks = Vec::new();
        for entry in fs::read_dir(&hooks_dir).unwrap() {
            let path = entry.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            hooks.push((path, bytes));
        }
        hooks.sort();
        UntouchedState {
            hooks,
            index: self.git(&["ls-files", "--stage", "-z"]),
            status: self.git(&["status", "--porcelain=v1", "-z", "--untracked-files=all"]),
        }
    }

    /// Replaces every `wsx.protectedBranches` record with `lines`, written
    /// literally into a `[wsx]` section of `work`'s own config, so git's own
    /// framing of `key`, `key =` and `key = value` is what wsx reads.
    fn protect_literally(&self, lines: &[&str]) {
        let unset = self
            .fixture
            .git(
                WORK,
                ["config", "--local", "--unset-all", "wsx.protectedBranches"],
            )
            .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            matches!(unset.status.code(), Some(0 | 5)),
            "{}",
            stderr(&unset)
        );
        if lines.is_empty() {
            return;
        }
        let path = self.common_dir().join("config");
        let mut config = fs::read(&path).unwrap();
        config.extend_from_slice(b"[wsx]\n");
        for line in lines {
            config.extend_from_slice(format!("\t{line}\n").as_bytes());
        }
        fs::write(&path, config).unwrap();
    }

    /// A plain `git commit` in `work`, through whatever hooks git runs.
    fn plain_commit(&self, args: &[&str]) -> Output {
        self.fixture
            .git(WORK, ["commit", "--quiet"].iter().chain(args))
            .unwrap_or_else(|err| panic!("{err}"))
    }

    /// Stages a fresh shared file named after `tag` in `work`.
    fn stage_shared(&self, tag: &str) {
        let path = format!("src/{tag}.txt");
        self.fixture
            .write(WORK, path.as_bytes(), format!("{tag}\n").as_bytes())
            .unwrap_or_else(|err| panic!("{err}"));
        self.git(&["add", "--", &path]);
    }

    /// HEAD and the persistent index of `work`.
    fn head_and_index(&self) -> (String, Vec<u8>) {
        (self.tip("HEAD"), self.git(&["ls-files", "--stage", "-z"]))
    }

    /// `wsx pre-commit --json` run directly in `work`.
    fn pre_commit_json(&self) -> (Output, Map<String, Value>) {
        let output = self.wsx(&["pre-commit", "--json"]);
        let object = one_object(&output);
        (output, object)
    }
}

/// `output` is git refusing a commit because the installed pre-commit hook
/// failed with wsx's own diagnostic `expected`, and `before` is still HEAD
/// and the persistent index.
fn assert_commit_refused(
    contract: &Contract,
    output: &Output,
    expected: &str,
    before: &(String, Vec<u8>),
    case: &str,
) {
    let shown = stderr(output);
    assert_eq!(output.status.code(), Some(1), "{case}: {shown}");
    assert!(
        shown.contains(expected),
        "{case}: no {expected:?} in {shown}"
    );
    assert_eq!(
        &contract.head_and_index(),
        before,
        "{case}: HEAD or index moved"
    );
}

/// HOOK-01, HOOK-02, GUARD-05 (11-01 tracer): the public installer
/// registers both config hooks in the repository's own config without
/// writing a hook file or a tracked file; an ordinary `git commit` on an
/// explicitly protected branch then runs `wsx pre-commit` through the
/// fixture's PATH and is refused with the branch, a `git status` hint and
/// the `git switch -c <branch>` recovery, HEAD and staging unchanged; the
/// same staging commits on an allowed branch. Every `wsx.protectedBranches`
/// form git can frame is judged on a real commit, a refused `git commit -a`
/// keeps the unstaged edit without calling it staged, and reinstall and
/// uninstall are exact.
#[test]
fn installed_hook_refuses_a_protected_commit() {
    let mut contract = contract("installed_hook_protected");
    contract.put_wsx_on_path();
    let config_path = contract.common_dir().join("config");
    let untouched = contract.untouched_state();
    let local_before = contract.git(&["config", "--local", "--list", "-z"]);

    let output = contract.wsx(&["install-hooks", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(one_object(&output)["outcome"], "installed");
    let expected: Vec<(String, String, String, String)> = WSX_HOOK_RECORDS
        .iter()
        .map(|(key, value)| {
            (
                "local".to_owned(),
                "file:.git/config".to_owned(),
                (*key).to_owned(),
                (*value).to_owned(),
            )
        })
        .collect();
    assert_eq!(contract.wsx_hook_records(), expected);
    assert_eq!(
        contract.untouched_state(),
        untouched,
        "install wrote a hook or tracked file"
    );
    let local_after = contract.git(&["config", "--local", "--list", "-z"]);
    assert!(
        local_after.starts_with(&local_before),
        "install changed an existing key"
    );

    // An ordinary commit on an explicitly protected branch, with shared
    // content staged, is refused by the installed hook.
    contract.git(&["switch", "--quiet", "-c", PROTECTED]);
    contract.protect_literally(&[&format!("protectedBranches = {PROTECTED}")]);
    contract.stage_shared("shared");
    let before = contract.head_and_index();
    let (direct, object) = contract.pre_commit_json();
    assert_eq!(direct.status.code(), Some(1), "{}", stderr(&direct));
    assert_eq!(object["outcome"], "protected_branch");
    assert_eq!(object["branch"], PROTECTED);
    let refused = contract.plain_commit(&["-m", "feat: shared change"]);
    for expected in [
        "wsx pre-commit",
        PROTECTED,
        "git status",
        "git switch -c <branch>",
    ] {
        assert_commit_refused(&contract, &refused, expected, &before, "protected");
    }

    // The same staging commits once on an allowed branch.
    contract.git(&["switch", "--quiet", "-c", "feature/allowed"]);
    let committed = contract.plain_commit(&["-m", "feat: shared change"]);
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    assert_eq!(
        contract.tip("HEAD^"),
        before.0,
        "the allowed commit's parent is the refused HEAD"
    );

    // A refused `git commit -a` keeps the tracked edit unstaged and does not
    // call it staged.
    contract.git(&["switch", "--quiet", PROTECTED]);
    assert!(
        contract
            .git(&["diff", "--cached", "--name-only"])
            .is_empty()
    );
    contract
        .fixture
        .write(WORK, b"README.md", b"# Fixture, edited in place\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let before = contract.head_and_index();
    let refused = contract.plain_commit(&["-a", "-m", "feat: auto-staged edit"]);
    assert_commit_refused(&contract, &refused, PROTECTED, &before, "commit -a");
    let shown = stderr(&refused);
    for claim in ["remain staged", "still staged", "are staged"] {
        assert!(
            !shown.contains(claim),
            "commit -a: claims {claim:?}: {shown}"
        );
    }
    assert_eq!(
        fs::read(contract.fixture.checkout(WORK).join("README.md")).unwrap(),
        b"# Fixture, edited in place\n"
    );
    contract.git(&["checkout", "--", "README.md"]);

    // Every form of the key, each judged by a direct run and a real commit.
    let invalid: [(&[&str], &str); 4] = [
        (&["protectedBranches"], "protected_branches_invalid"),
        (
            &["protectedBranches =", "protectedBranches ="],
            "protected_branches_invalid",
        ),
        (
            &["protectedBranches =", "protectedBranches = trunk"],
            "protected_branches_invalid",
        ),
        (&["protectedBranches = bad..name"], "not_a_branch_name"),
    ];
    for (index, (lines, kind)) in invalid.into_iter().enumerate() {
        contract.protect_literally(lines);
        contract.stage_shared(&format!("invalid-{index}"));
        let before = contract.head_and_index();
        let (direct, object) = contract.pre_commit_json();
        assert_eq!(
            direct.status.code(),
            Some(4),
            "{lines:?}: {}",
            stderr(&direct)
        );
        assert_eq!(object["error"]["kind"], kind, "{lines:?}");
        let message = object["error"]["message"].as_str().unwrap();
        assert!(
            message.contains("wsx.protectedBranches"),
            "{lines:?}: {message}"
        );
        let refused = contract.plain_commit(&["-m", "feat: invalid list"]);
        assert_commit_refused(
            &contract,
            &refused,
            "wsx.protectedBranches",
            &before,
            &format!("{lines:?}"),
        );
        contract.git(&["reset", "--quiet"]);
    }

    // Two repeated bare names protect both branches.
    contract.protect_literally(&[
        &format!("protectedBranches = {PROTECTED}"),
        "protectedBranches = release",
    ]);
    for branch in [PROTECTED, "release"] {
        contract.git(&["switch", "--quiet", "-C", branch]);
        contract.stage_shared(&format!("two-names-{}", branch.len()));
        let before = contract.head_and_index();
        let refused = contract.plain_commit(&["-m", "feat: on a protected branch"]);
        assert_commit_refused(&contract, &refused, branch, &before, branch);
        contract.git(&["reset", "--quiet"]);
    }

    // One explicit empty assignment turns protection off.
    contract.git(&["switch", "--quiet", PROTECTED]);
    contract.protect_literally(&["protectedBranches ="]);
    contract.stage_shared("unprotected");
    let before = contract.tip("HEAD");
    let (direct, object) = contract.pre_commit_json();
    assert_eq!(direct.status.code(), Some(0), "{}", stderr(&direct));
    assert_eq!(object["outcome"], "allowed");
    let committed = contract.plain_commit(&["-m", "feat: protection off"]);
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    assert_eq!(contract.tip("HEAD^"), before);

    // Reinstall is an exact no-op; uninstall removes exactly the four
    // records, and a second uninstall is a no-op.
    let config = fs::read(&config_path).unwrap();
    let output = contract.wsx(&["install-hooks", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(one_object(&output)["outcome"], "already_installed");
    assert_eq!(
        fs::read(&config_path).unwrap(),
        config,
        "reinstall rewrote config"
    );
    let untouched = contract.untouched_state();
    let output = contract.wsx(&["install-hooks", "--uninstall", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(one_object(&output)["outcome"], "uninstalled");
    assert_eq!(contract.wsx_hook_records(), Vec::new());
    assert_eq!(
        contract.untouched_state(),
        untouched,
        "uninstall wrote a hook or tracked file"
    );
    let without_hooks = contract.git(&["config", "--local", "--list", "-z"]);
    assert!(
        !without_hooks
            .split(|byte| *byte == 0)
            .any(|record| record.starts_with(b"hook.wsx-")),
        "a reserved record survived uninstall"
    );
    let config = fs::read(&config_path).unwrap();
    let output = contract.wsx(&["install-hooks", "--uninstall", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(one_object(&output)["outcome"], "not_installed");
    assert_eq!(
        fs::read(&config_path).unwrap(),
        config,
        "a second uninstall rewrote config"
    );
}

impl Contract {
    /// Puts a logging `wsx` first on the PATH every child of the fixture
    /// gets, git's hooks included: it appends its first argument and the
    /// `GIT_INDEX_FILE` git gave it to the returned log, then runs the built
    /// binary, so a test can tell a commit the installed guard judged from
    /// one it never saw. When `WSX_TEST_PATH_PREFIX` is set it puts that
    /// directory first on wsx's PATH, ahead of the exec path git puts first
    /// for its hooks, so a fixture `git` wrapper reaches wsx's children.
    fn put_logging_wsx_on_path(&mut self) -> PathBuf {
        let bin = self.fixture.root.join("wsx-logged-bin");
        fs::create_dir_all(&bin).unwrap();
        let log = self.fixture.root.join("wsx-calls.log");
        fs::write(&log, b"").unwrap();
        let quote =
            |path: &Path| format!("'{}'", path.display().to_string().replace('\'', r"'\''"));
        let script = format!(
            "#!/bin/sh\nprintf '%s\\t%s\\n' \"$1\" \"${{GIT_INDEX_FILE-<unset>}}\" >> {}\n\
             if [ -n \"${{WSX_TEST_PATH_PREFIX-}}\" ]; then PATH=\"$WSX_TEST_PATH_PREFIX:$PATH\"; fi\n\
             exec {} \"$@\"\n",
            quote(&log),
            quote(Path::new(WSX)),
        );
        let shim = bin.join("wsx");
        fs::write(&shim, script).unwrap();
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).unwrap();
        let mut found = false;
        for (key, value) in &mut self.fixture.env {
            if key == "PATH" {
                let mut path = bin.clone().into_os_string();
                path.push(":");
                path.push(&*value);
                *value = path;
                found = true;
            }
        }
        assert!(found, "the fixture environment sets PATH");
        log
    }

    /// Switches `work` to `branch`, creating it at HEAD when it is absent,
    /// and stages a fresh shared file named after `tag`; returns HEAD and the
    /// persistent index before the commit.
    fn stage_on(&self, branch: &str, tag: &str) -> (String, Vec<u8>) {
        let exists = self
            .fixture
            .git(
                WORK,
                [
                    "show-ref",
                    "--verify",
                    "--quiet",
                    &format!("refs/heads/{branch}"),
                ],
            )
            .unwrap_or_else(|err| panic!("{err}"));
        if exists.status.success() {
            self.git(&["switch", "--quiet", branch]);
        } else {
            self.git(&["switch", "--quiet", "-c", branch]);
        }
        self.stage_shared(tag);
        self.head_and_index()
    }
}

/// The number of `pre-commit` runs `log` (`put_logging_wsx_on_path`) holds.
fn pre_commit_calls(log: &Path) -> usize {
    fs::read_to_string(log)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("pre-commit\t"))
        .count()
}

/// A plain commit in `contract`'s `work`, staged by `stage_on`, must have
/// passed the installed guard: git exits 0, the new HEAD's parent is
/// `before`'s HEAD, and the logging `wsx` saw one more pre-commit run.
fn assert_guarded_commit(contract: &Contract, log: &Path, before: &(String, Vec<u8>), case: &str) {
    let calls = pre_commit_calls(log);
    let committed = contract.plain_commit(&["-m", "feat: shared change"]);
    assert_eq!(
        committed.status.code(),
        Some(0),
        "{case}: {}",
        stderr(&committed)
    );
    assert_eq!(
        contract.tip("HEAD^"),
        before.0,
        "{case}: HEAD did not advance"
    );
    assert_eq!(
        pre_commit_calls(log),
        calls + 1,
        "{case}: the installed guard did not run"
    );
}

/// A plain commit in `contract`'s `work` must be refused by the installed
/// guard with `expected` in git's stderr, HEAD and staging unchanged.
fn assert_guarded_refusal(
    contract: &Contract,
    log: &Path,
    expected: &[&str],
    before: &(String, Vec<u8>),
    case: &str,
) {
    let calls = pre_commit_calls(log);
    let refused = contract.plain_commit(&["-m", "feat: shared change"]);
    for expected in expected {
        assert_commit_refused(contract, &refused, expected, before, case);
    }
    assert_eq!(
        pre_commit_calls(log),
        calls + 1,
        "{case}: the installed guard did not run"
    );
}

/// `wsx pre-commit --json` run directly in `contract`'s `work` fails with
/// `exit` and `kind`, its message naming `named`.
fn assert_pre_commit_fails(contract: &Contract, exit: i32, kind: &str, named: &str, case: &str) {
    let (direct, object) = contract.pre_commit_json();
    assert_eq!(
        direct.status.code(),
        Some(exit),
        "{case}: {}",
        stderr(&direct)
    );
    assert_eq!(object["error"]["kind"], kind, "{case}: {object:?}");
    let message = object["error"]["message"].as_str().unwrap();
    assert!(message.contains(named), "{case}: no {named:?} in {message}");
}

/// The integration branch of `pre_commit_protects_exact_branches`.
const INTEGRATION: &str = "develop";
/// The branch the base remote's cached HEAD names there.
const BASE_DEFAULT: &str = "main";
/// The branch the push remote's cached HEAD names there.
const PUSH_DEFAULT: &str = "forkmain";
/// An ordinary feature branch there.
const FEATURE: &str = "feature/x";

/// GUARD-05 (11-02 Task 1): with `wsx.protectedBranches` unset, the
/// installed guard refuses a shared commit on the integration branch and on
/// the distinct branch the base remote's cached HEAD names, HEAD and staging
/// unchanged, and lets the push remote's default and a feature branch
/// commit, each through the active guard. A list in the repository's own
/// config replaces both defaults; one explicit empty assignment turns
/// protection off; a valueless key, two empties, a mixed list and an invalid
/// name refuse with a config diagnostic. An explicit integration branch stays
/// protected when its tracking ref or the remote HEAD is missing or
/// dangling; a remote HEAD aimed at another remote, an id or unreadable text
/// refuses for its own reason. The chain's remote-default rung protects
/// without `wsx.baseRef`; with nothing known no branch is guessed. A
/// detached HEAD commits, an unborn branch is judged by its name, a HEAD that
/// names no local branch refuses, and a broken manifest does not change the
/// protected refusal. Every case stages shared content only.
#[test]
fn pre_commit_protects_exact_branches() {
    let mut contract = contract_with(
        "pre_commit_exact_branches",
        RepoConfig::devflow().with_remotes("upstream", "fork"),
    );
    let log = contract.put_logging_wsx_on_path();
    wsx_ok(&contract, &["install-hooks"]);
    let tip = contract.tip("HEAD");
    let common = contract.common_dir();
    let base_head = common.join("refs/remotes/upstream/HEAD");
    let set_base_head = |target: &str| {
        contract.git(&["symbolic-ref", "refs/remotes/upstream/HEAD", target]);
    };
    contract.git(&["update-ref", "refs/remotes/upstream/main", &tip]);
    set_base_head("refs/remotes/upstream/main");
    contract.git(&["update-ref", "refs/remotes/fork/forkmain", &tip]);
    contract.git(&[
        "symbolic-ref",
        "refs/remotes/fork/HEAD",
        "refs/remotes/fork/forkmain",
    ]);

    // Defaults: the integration branch and the base remote's default refuse.
    for branch in [INTEGRATION, BASE_DEFAULT] {
        let before = contract.stage_on(branch, &format!("default-{}", branch.len()));
        let (direct, object) = contract.pre_commit_json();
        assert_eq!(
            direct.status.code(),
            Some(1),
            "{branch}: {}",
            stderr(&direct)
        );
        assert_eq!(object["outcome"], "protected_branch", "{branch}");
        assert_eq!(object["branch"], branch);
        assert_guarded_refusal(
            &contract,
            &log,
            &[
                branch,
                "protected branch",
                "git status",
                "git switch -c <branch>",
            ],
            &before,
            branch,
        );
        contract.git(&["reset", "--quiet"]);
    }
    // The push remote's default and a feature branch commit.
    for branch in [PUSH_DEFAULT, FEATURE] {
        let before = contract.stage_on(branch, &format!("allowed-{}", branch.len()));
        assert_guarded_commit(&contract, &log, &before, branch);
    }

    // A list in the repository's own config replaces both defaults.
    contract.protect_literally(&[
        &format!("protectedBranches = {FEATURE}"),
        &format!("protectedBranches = {PUSH_DEFAULT}"),
    ]);
    for branch in [FEATURE, PUSH_DEFAULT] {
        let before = contract.stage_on(branch, &format!("listed-{}", branch.len()));
        assert_guarded_refusal(&contract, &log, &[branch], &before, branch);
        contract.git(&["reset", "--quiet"]);
    }
    for branch in [INTEGRATION, BASE_DEFAULT] {
        let before = contract.stage_on(branch, &format!("replaced-{}", branch.len()));
        assert_guarded_commit(&contract, &log, &before, branch);
    }
    // One explicit empty assignment turns protection off: main commits.
    contract.protect_literally(&["protectedBranches ="]);
    let before = contract.stage_on(BASE_DEFAULT, "empty-list");
    assert_guarded_commit(&contract, &log, &before, "empty list on main");
    // A malformed list refuses on an unprotected branch, nothing published.
    let invalid: [&[&str]; 4] = [
        &["protectedBranches"],
        &["protectedBranches =", "protectedBranches ="],
        &["protectedBranches =", "protectedBranches = trunk"],
        &["protectedBranches = bad..name"],
    ];
    for (index, lines) in invalid.into_iter().enumerate() {
        contract.protect_literally(lines);
        let before = contract.stage_on(FEATURE, &format!("invalid-{index}"));
        assert_guarded_refusal(
            &contract,
            &log,
            &["wsx.protectedBranches"],
            &before,
            &format!("{lines:?}"),
        );
        contract.git(&["reset", "--quiet"]);
    }
    contract.protect_literally(&[]);
    // A list in global config is not the repository's own: ignored.
    contract.git(&["config", "--global", "wsx.protectedBranches", FEATURE]);
    let before = contract.stage_on(FEATURE, "global-list");
    assert_guarded_commit(&contract, &log, &before, "global list");
    contract.git(&["config", "--global", "--unset-all", "wsx.protectedBranches"]);

    // A missing or dangling remote HEAD leaves the integration branch
    // protected and the former default free.
    for (case, dangling) in [
        ("missing remote HEAD", false),
        ("dangling remote HEAD", true),
    ] {
        if dangling {
            set_base_head("refs/remotes/upstream/gone");
        } else {
            contract.git(&[
                "update-ref",
                "--no-deref",
                "-d",
                "refs/remotes/upstream/HEAD",
            ]);
        }
        let before = contract.stage_on(INTEGRATION, &format!("{}-int", case.len()));
        assert_guarded_refusal(&contract, &log, &[INTEGRATION], &before, case);
        contract.git(&["reset", "--quiet"]);
        let before = contract.stage_on(BASE_DEFAULT, &format!("{}-main", case.len()));
        assert_guarded_commit(&contract, &log, &before, case);
    }
    // The explicit integration branch stays protected without its tracking
    // ref.
    contract.git(&["update-ref", "-d", "refs/remotes/upstream/develop"]);
    let before = contract.stage_on(INTEGRATION, "no-tracking-ref");
    assert_guarded_refusal(&contract, &log, &[INTEGRATION], &before, "no tracking ref");
    contract.git(&["reset", "--quiet"]);
    contract.git(&["update-ref", "refs/remotes/upstream/develop", &tip]);

    // A remote HEAD wsx cannot trust refuses for its own reason.
    set_base_head("refs/remotes/fork/forkmain");
    let before = contract.stage_on(FEATURE, "wrong-remote");
    assert_pre_commit_fails(
        &contract,
        5,
        "remote_default_invalid",
        "refs/remotes/upstream/HEAD",
        "wrong remote",
    );
    assert_guarded_refusal(
        &contract,
        &log,
        &["refs/remotes/upstream/HEAD"],
        &before,
        "wrong remote",
    );
    contract.git(&["reset", "--quiet"]);
    contract.git(&[
        "update-ref",
        "--no-deref",
        "refs/remotes/upstream/HEAD",
        &tip,
    ]);
    let before = contract.stage_on(FEATURE, "direct-remote-head");
    assert_pre_commit_fails(
        &contract,
        5,
        "remote_default_invalid",
        "refs/remotes/upstream/HEAD",
        "direct remote HEAD",
    );
    assert_guarded_refusal(
        &contract,
        &log,
        &["refs/remotes/upstream/HEAD"],
        &before,
        "direct remote HEAD",
    );
    contract.git(&["reset", "--quiet"]);
    fs::write(&base_head, b"garbage\n").unwrap();
    let before = contract.stage_on(FEATURE, "garbage-remote-head");
    assert_pre_commit_fails(
        &contract,
        6,
        "git_failed",
        "refs/remotes/upstream/HEAD",
        "unreadable remote HEAD",
    );
    assert_guarded_refusal(
        &contract,
        &log,
        &["refs/remotes/upstream/HEAD"],
        &before,
        "unreadable remote HEAD",
    );
    contract.git(&["reset", "--quiet"]);
    fs::remove_file(&base_head).unwrap();
    set_base_head("refs/remotes/upstream/main");

    // A broken workspace manifest does not change the protected refusal.
    contract.git(&["config", "--local", "wsx.sourceBranch", "workspace/missing"]);
    let before = contract.stage_on(INTEGRATION, "no-manifest");
    assert_guarded_refusal(
        &contract,
        &log,
        &[INTEGRATION, "protected branch"],
        &before,
        "no manifest",
    );
    contract.git(&["reset", "--quiet"]);
    contract.git(&["config", "--local", "wsx.sourceBranch", "workspace/dev"]);

    // A detached HEAD commits; an unborn branch is judged by its name.
    contract.git(&["switch", "--quiet", "--detach", INTEGRATION]);
    contract.stage_shared("detached");
    let before = contract.head_and_index();
    assert_guarded_commit(&contract, &log, &before, "detached HEAD");
    contract.protect_literally(&["protectedBranches"]);
    contract.stage_shared("detached-invalid-config");
    let before = contract.head_and_index();
    assert_guarded_refusal(
        &contract,
        &log,
        &["wsx.protectedBranches"],
        &before,
        "detached HEAD with invalid protected branches",
    );
    contract.git(&["reset", "--quiet"]);
    contract.protect_literally(&["protectedBranches = unborn"]);
    contract.git(&["switch", "--quiet", "--orphan", "unborn"]);
    contract.stage_shared("unborn");
    let index = contract.git(&["ls-files", "--stage", "-z"]);
    let refused = contract.plain_commit(&["-m", "feat: on an unborn branch"]);
    assert_eq!(
        refused.status.code(),
        Some(1),
        "unborn: {}",
        stderr(&refused)
    );
    assert!(stderr(&refused).contains("unborn"), "{}", stderr(&refused));
    assert_eq!(contract.git(&["ls-files", "--stage", "-z"]), index);
    let unborn = contract
        .fixture
        .git(
            WORK,
            ["rev-parse", "--verify", "--quiet", "refs/heads/unborn"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(unborn.status.code(), Some(1), "the unborn branch was born");
    contract.git(&["rm", "-r", "--cached", "--quiet", "."]);
    contract.git(&["switch", "--quiet", "--discard-changes", "-f", FEATURE]);
    contract.protect_literally(&[]);
    // A HEAD that names no local branch refuses.
    let head = common.join("HEAD");
    let saved = fs::read(&head).unwrap();
    fs::write(&head, b"ref: refs/remotes/upstream/main\n").unwrap();
    assert_pre_commit_fails(
        &contract,
        5,
        "head_not_a_branch",
        "refs/remotes/upstream/main",
        "HEAD names a remote-tracking ref",
    );
    fs::write(&head, saved).unwrap();

    // Without `wsx.baseRef` the chain's remote-default rung protects main and
    // leaves develop free; with no rung and no remote HEAD nothing is
    // guessed. `wsx.sourceBranch` is unset first: the personal rule, which
    // would need the model this chain can no longer resolve, is then off,
    // while the protected rule still applies.
    contract.unset_source_branch();
    contract.git(&["config", "--local", "--unset", "wsx.baseRef"]);
    let integration_ref = "refs/remotes/upstream/develop";
    let integration_path = common.join(integration_ref);
    contract.git(&["update-ref", integration_ref, &tip]);
    let before = contract.stage_on(INTEGRATION, "broken-integration-rung");
    assert_guarded_refusal(
        &contract,
        &log,
        &["protected branch"],
        &before,
        "valid integration rung",
    );
    for (contents, case) in [
        ("garbage\n".to_owned(), "unreadable integration rung"),
        (
            format!("{}\n", "1".repeat(tip.len())),
            "missing integration object",
        ),
    ] {
        fs::write(&integration_path, contents).unwrap();
        assert_pre_commit_fails(&contract, 6, "git_failed", integration_ref, case);
        assert_guarded_refusal(&contract, &log, &[integration_ref], &before, case);
    }
    fs::remove_file(&integration_path).unwrap();
    contract.git(&["reset", "--quiet"]);

    contract.protect_literally(&["protectedBranches ="]);
    contract.git(&["config", "--local", "wsx.sourceBranch", "workspace/dev"]);
    let (_, before) = contract.personal_on(FEATURE, &tip, "broken-integration-head");
    fs::remove_file(&base_head).unwrap();
    fs::write(&base_head, b"garbage\n").unwrap();
    assert_pre_commit_fails(
        &contract,
        6,
        "git_failed",
        "refs/remotes/upstream/HEAD",
        "unreadable integration HEAD with override",
    );
    assert_guarded_refusal(
        &contract,
        &log,
        &["refs/remotes/upstream/HEAD"],
        &before,
        "unreadable integration HEAD with override",
    );
    fs::remove_file(&base_head).unwrap();
    set_base_head("refs/remotes/upstream/main");
    contract.git(&["reset", "--quiet"]);
    contract.unset_source_branch();
    contract.protect_literally(&[]);
    contract.git(&["update-ref", "-d", "refs/remotes/upstream/develop"]);
    let before = contract.stage_on(BASE_DEFAULT, "chain-default");
    assert_guarded_refusal(
        &contract,
        &log,
        &[BASE_DEFAULT],
        &before,
        "chain remote default",
    );
    contract.git(&["reset", "--quiet"]);
    let before = contract.stage_on(INTEGRATION, "chain-develop");
    assert_guarded_commit(&contract, &log, &before, "develop off the chain");
    contract.git(&[
        "update-ref",
        "--no-deref",
        "-d",
        "refs/remotes/upstream/HEAD",
    ]);
    for branch in [INTEGRATION, BASE_DEFAULT] {
        let before = contract.stage_on(branch, &format!("nothing-known-{}", branch.len()));
        assert_guarded_commit(&contract, &log, &before, "nothing known");
    }
}

impl Contract {
    /// Stages a fresh personal file (under `.planning`, which the devflow
    /// manifest lists `only`) named after `tag` in `checkout`, and returns
    /// its path.
    fn stage_personal_in(&self, checkout: &str, tag: &str) -> String {
        let path = format!(".planning/{tag}.md");
        self.fixture
            .write(checkout, path.as_bytes(), format!("{tag}\n").as_bytes())
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .git_ok(checkout, ["add", "-f", "--", &path])
            .unwrap_or_else(|err| panic!("{err}"));
        path
    }

    /// Switches `work` to `branch`, creating it at `start` when absent, and
    /// stages a fresh personal file; returns its path and HEAD and the
    /// persistent index before the commit.
    fn personal_on(&self, branch: &str, start: &str, tag: &str) -> (String, (String, Vec<u8>)) {
        let exists = self
            .fixture
            .git(
                WORK,
                [
                    "show-ref",
                    "--verify",
                    "--quiet",
                    &format!("refs/heads/{branch}"),
                ],
            )
            .unwrap_or_else(|err| panic!("{err}"));
        if exists.status.success() {
            self.git(&["switch", "--quiet", branch]);
        } else {
            self.git(&["switch", "--quiet", "-c", branch, start]);
        }
        let path = self.stage_personal_in(WORK, tag);
        (path, self.head_and_index())
    }
}

/// `wsx pre-commit --json` run directly in `contract`'s `work` refuses the
/// staged personal `path` on `branch`.
fn assert_personal_json(contract: &Contract, branch: &str, path: &str, case: &str) {
    let (direct, object) = contract.pre_commit_json();
    assert_eq!(direct.status.code(), Some(1), "{case}: {}", stderr(&direct));
    assert_eq!(object["outcome"], "personal_paths", "{case}: {object:?}");
    assert_eq!(object["branch"], branch, "{case}");
    assert_eq!(object["protected"], false, "{case}");
    assert_eq!(object["paths"], json!([path]), "{case}");
}

/// The diagnostics a personal-path refusal of `path` must carry.
fn personal_refusal(path: &str) -> [&str; 4] {
    [path, "personal path", "git status", "git restore --staged"]
}

/// The first line of a valid version 1 cut record naming `tip` throughout.
fn valid_cut_record(tip: &str) -> Vec<u8> {
    format!("wsx-cut 1\nsource feature/topic\nsource-tip {tip}\npr-tip {tip}\nbase {tip}\n")
        .into_bytes()
}

/// Makes the cut record named by its full ref a broken one.
type BreakRecord = fn(&Contract, &str);

/// Every shape of a cut record that exists and cannot be read. Each is one
/// loose ref file. The symbolic one ends at `CUT_RECORD`, which the fixture
/// must hold. git's own listing leaves out the broken text, the empty file and
/// the dangling one.
const BROKEN_CUT_RECORDS: [(&str, BreakRecord); 8] = [
    ("malformed", |contract, full| {
        write_cut_record(&contract.fixture, full, b"wsx-cut 1\nsource\n").unwrap();
    }),
    ("unknown-version", |contract, full| {
        write_cut_record(&contract.fixture, full, b"wsx-cut 2\n").unwrap();
    }),
    ("not-a-blob", |contract, full| {
        contract.git(&["update-ref", full, "refs/remotes/origin/develop^{tree}"]);
    }),
    ("broken-text", |contract, full| {
        contract.write_loose_ref(full, b"garbage\n");
    }),
    ("empty", |contract, full| {
        contract.write_loose_ref(full, b"")
    }),
    ("missing-object", |contract, full| {
        let digits = contract.tip("refs/remotes/origin/develop").len();
        contract.write_loose_ref(full, format!("{}\n", "1".repeat(digits)).as_bytes());
    }),
    ("symbolic", |contract, full| {
        contract.git(&["symbolic-ref", full, CUT_RECORD]);
    }),
    ("dangling", |contract, full| {
        contract.git(&["symbolic-ref", full, "refs/wsx/cut/nowhere"]);
    }),
];

/// GUARD-04, GUARD-05 (11-02 Task 2): with protection disabled, a staged
/// personal path is refused by the installed guard on the integration
/// branch, on `main` and on a branch with a real cut record, HEAD and
/// staging unchanged; a clean shared commit and an adjacent name pass on
/// the same branches. The PR branch name accepts the path before `wsx cut`
/// records it and refuses after the cut and after a clean commit moves its
/// tip. The workspace branch, a real `wsx new` branch, a similarly named
/// branch and a branch with only a descendant record accept it. A malformed,
/// unknown-version or non-blob record, broken ref text, an empty ref file, a
/// missing object, a symbolic record and a dangling one each refuse naming
/// the record; a record whose object only a promisor remote holds refuses
/// with no fetch, while an unfenced copy of the same fixture does fetch it.
/// With both rules applying the protected refusal alone is reported, and a
/// retry after switching meets the destination's rule.
#[test]
fn pre_commit_refuses_personal_paths_on_shared_and_cut_branches() {
    let mut contract = cut_fixture("pre_commit_personal", true);
    let log = contract.put_logging_wsx_on_path();
    wsx_ok(&contract, &["install-hooks"]);
    contract.protect_literally(&["protectedBranches ="]);
    let develop = contract.tip("refs/remotes/origin/develop");

    // Integration and main refuse a personal path; a clean shared commit
    // and an adjacent name pass there.
    for branch in ["develop", "main"] {
        let (path, before) = contract.personal_on(branch, &develop, &format!("p-{branch}"));
        assert_personal_json(&contract, branch, &path, branch);
        assert_guarded_refusal(&contract, &log, &personal_refusal(&path), &before, branch);
        contract.git(&["reset", "--quiet"]);
        let before = contract.stage_on(branch, &format!("clean-{branch}"));
        assert_guarded_commit(&contract, &log, &before, &format!("clean {branch}"));
        let adjacent = format!(".planningx/{branch}.md");
        contract
            .fixture
            .write(WORK, adjacent.as_bytes(), b"adjacent\n")
            .unwrap_or_else(|err| panic!("{err}"));
        contract.git(&["add", "-f", "--", &adjacent]);
        let before = contract.head_and_index();
        assert_guarded_commit(&contract, &log, &before, &format!("adjacent {branch}"));
    }

    // The PR branch name accepts the path before it is cut ...
    let (_, before) = contract.personal_on(CUT_PR, &develop, "pre-cut");
    assert_guarded_commit(&contract, &log, &before, "before the cut");
    contract.git(&["switch", "--quiet", "workspace/dev"]);
    contract.git(&["branch", "-D", "--quiet", CUT_PR]);
    // ... and refuses it once `wsx cut` recorded the branch, with no guard
    // run during the replay.
    let calls = pre_commit_calls(&log);
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(pre_commit_calls(&log), calls, "the guard ran during replay");
    let (path, before) = contract.personal_on(CUT_PR, &develop, "post-cut");
    let wrapper = contract.guard_read_wrapper();
    for command in ["show-ref", "cat-file"] {
        let refused = contract.commit_in(
            WORK,
            &["-m", "feat: transient read failure"],
            &[
                ("WSX_TEST_PATH_PREFIX", wrapper.as_os_str()),
                ("WSX_TEST_RECORD_READ_FAIL", OsStr::new(command)),
            ],
        );
        let shown = stderr(&refused);
        assert_eq!(refused.status.code(), Some(1), "{shown}");
        assert!(
            shown.contains("cut-record read failed on purpose"),
            "{shown}"
        );
        assert!(!shown.contains("git update-ref -d"), "{shown}");
        assert_eq!(contract.head_and_index(), before);
    }
    assert_personal_json(&contract, CUT_PR, &path, "after the cut");
    assert_guarded_refusal(
        &contract,
        &log,
        &personal_refusal(&path),
        &before,
        "after the cut",
    );
    contract.git(&["reset", "--quiet"]);
    let recorded_tip = contract.tip(CUT_PR_REF);
    let before = contract.stage_on(CUT_PR, "pr-follow-up");
    assert_guarded_commit(&contract, &log, &before, "clean PR follow-up");
    assert_ne!(contract.tip(CUT_PR_REF), recorded_tip);
    let (path, before) = contract.personal_on(CUT_PR, &develop, "post-follow-up");
    assert_guarded_refusal(
        &contract,
        &log,
        &personal_refusal(&path),
        &before,
        "after the tip moved",
    );
    contract.git(&["reset", "--quiet"]);

    // The workspace branch, a similarly named branch and a branch with only
    // a descendant record accept a personal path.
    write_cut_record(
        &contract.fixture,
        "refs/wsx/cut/feature/other/old",
        &valid_cut_record(&develop),
    )
    .unwrap_or_else(|err| panic!("{err}"));
    for (branch, start) in [
        ("workspace/dev", "workspace/dev"),
        ("feature/topic-pr-x", develop.as_str()),
        ("feature/other", develop.as_str()),
    ] {
        let (_, before) = contract.personal_on(branch, start, &format!("ok-{}", branch.len()));
        assert_guarded_commit(&contract, &log, &before, branch);
    }
    // A real `wsx new` branch accepts it in its own worktree.
    contract.git(&["switch", "--quiet", "workspace/dev"]);
    wsx_ok(&contract, &["new", "--no-sync", "feature/new-x"]);
    let new_checkout = "work/.worktrees/feature/new-x";
    contract.stage_personal_in(new_checkout, "new-x");
    let new_before = contract
        .fixture
        .git_ok(new_checkout, ["rev-parse", "HEAD"])
        .unwrap_or_else(|err| panic!("{err}"));
    let calls = pre_commit_calls(&log);
    let committed = contract
        .fixture
        .git(
            new_checkout,
            ["commit", "--quiet", "-m", "chore: personal note"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        committed.status.code(),
        Some(0),
        "wsx new: {}",
        stderr(&committed)
    );
    assert_eq!(
        contract
            .fixture
            .git_ok(new_checkout, ["rev-parse", "HEAD^"])
            .unwrap_or_else(|err| panic!("{err}")),
        new_before
    );
    assert_eq!(
        pre_commit_calls(&log),
        calls + 1,
        "wsx new: guard did not run"
    );

    // A record wsx cannot read refuses the commit, naming the record.
    let common = contract.common_dir();
    for (case, make) in BROKEN_CUT_RECORDS {
        let branch = format!("rec/{case}");
        let full = format!("refs/wsx/cut/{branch}");
        make(&contract, &full);
        let (_, before) = contract.personal_on(&branch, &develop, &format!("rec-{case}"));
        assert_pre_commit_fails(&contract, 5, "cut_record_invalid", &full, case);
        if matches!(case, "broken-text" | "missing-object") {
            let traced = command(WSX, &contract.fixture.checkout(WORK), &contract.fixture.env)
                .env("GIT_TRACE", "1")
                .args(["pre-commit", "--json"])
                .output()
                .unwrap();
            assert_eq!(traced.status.code(), Some(5), "{case}: {}", stderr(&traced));
            let object = one_object(&traced);
            assert_eq!(object["error"]["kind"], "cut_record_invalid");
            assert!(
                object["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("git update-ref -d")
            );
        }
        assert_guarded_refusal(
            &contract,
            &log,
            &[&full, "git update-ref -d"],
            &before,
            case,
        );
        contract.git(&["reset", "--quiet"]);
        let path = common.join(&full);
        fs::remove_file(&path).unwrap();
    }

    // A record object only a promisor remote holds refuses without a fetch.
    promised_record_refuses_without_a_fetch(&contract, &develop);

    // Both rules apply: the protected refusal alone is reported; after a
    // switch the destination's rule decides, with the staging kept.
    contract.protect_literally(&[]);
    let (path, before) = contract.personal_on("develop", &develop, "overlap");
    contract.stage_shared("overlap-shared");
    let before = (before.0, contract.head_and_index().1);
    let (direct, object) = contract.pre_commit_json();
    assert_eq!(direct.status.code(), Some(1), "{}", stderr(&direct));
    assert_eq!(object["outcome"], "protected_branch");
    assert_eq!(object["paths"], json!([]));
    assert_guarded_refusal(
        &contract,
        &log,
        &["develop", "protected branch", "git switch -c <branch>"],
        &before,
        "overlap",
    );
    let shown = stderr(&contract.plain_commit(&["-m", "feat: overlap"]));
    assert!(!shown.contains("personal path"), "overlap: {shown}");
    contract.git(&["switch", "--quiet", "main"]);
    let staged = contract.git(&["diff", "--cached", "--name-only"]);
    assert_eq!(
        staged,
        format!("{path}\nsrc/overlap-shared.txt\n").into_bytes()
    );
    let before = contract.head_and_index();
    assert_guarded_refusal(
        &contract,
        &log,
        &personal_refusal(&path),
        &before,
        "retry on main",
    );
    contract.git(&["switch", "--quiet", "-c", "feature/after-switch"]);
    let before = contract.head_and_index();
    assert_guarded_commit(&contract, &log, &before, "retry on a feature branch");
}

/// In a blob-less partial clone of a copy of `contract`'s origin, a cut
/// record whose blob only the promisor remote holds refuses the commit: the
/// fenced exact read ran, no fetch or upload-pack started, and the object
/// is still absent. A fresh copy of the same clone, read without the fence,
/// fetches the object (the control that the promisor is live).
fn promised_record_refuses_without_a_fetch(contract: &Contract, develop: &str) {
    let root = &contract.fixture.root;
    let env = &contract.fixture.env;
    let run = |cwd: &Path, args: &[&str], extra: &[(&str, &OsStr)]| -> Output {
        let mut git = command("git", cwd, env);
        git.args(args);
        for (key, value) in extra {
            git.env(key, value);
        }
        git.output().expect("spawn git")
    };
    let ok = |cwd: &Path, args: &[&str]| -> Vec<u8> {
        let output = run(cwd, args, &[]);
        assert!(output.status.success(), "git {args:?}: {}", stderr(&output));
        output.stdout
    };
    let server = root.join("promisor.git");
    ok(
        root,
        &[
            "clone",
            "--quiet",
            "--bare",
            root.join("remotes/origin.git").to_str().unwrap(),
            server.to_str().unwrap(),
        ],
    );
    ok(&server, &["config", "uploadpack.allowFilter", "true"]);
    ok(
        &server,
        &["config", "uploadpack.allowAnySHA1InWant", "true"],
    );
    let record_file = root.join("promised-record");
    fs::write(&record_file, valid_cut_record(develop)).unwrap();
    let blob = ok(
        &server,
        &["hash-object", "-w", record_file.to_str().unwrap()],
    );
    let blob = String::from_utf8(blob).unwrap().trim_end().to_owned();
    ok(&server, &["update-ref", "refs/records/promised", &blob]);
    let client = root.join("promisor-client");
    ok(
        root,
        &[
            "clone",
            "--quiet",
            "--filter=blob:none",
            &format!("file://{}", server.display()),
            client.to_str().unwrap(),
        ],
    );
    ok(
        &client,
        &["config", "--local", "wsx.sourceBranch", "workspace/dev"],
    );
    ok(&client, &["config", "--local", "commit.gpgsign", "false"]);
    ok(&client, &["switch", "--quiet", "-c", "rec/promised"]);
    let full = "refs/wsx/cut/rec/promised";
    let loose = client.join(".git").join(full);
    fs::create_dir_all(loose.parent().unwrap()).unwrap();
    fs::write(&loose, format!("{blob}\n")).unwrap();
    let absent = |cwd: &Path| {
        let output = run(
            cwd,
            &["cat-file", "-e", &blob],
            &[("GIT_NO_LAZY_FETCH", OsStr::new("1"))],
        );
        !output.status.success()
    };
    assert!(absent(&client), "the record blob is already local");
    // A fresh copy for the unfenced control, taken before the guarded commit:
    // a file copy keeps the promisor config, the loose record and the
    // missing blob exactly.
    let control = root.join("promisor-control");
    copy_tree(&client, &control);
    let wsx = command(WSX, &client, env)
        .args(["install-hooks"])
        .output()
        .expect("spawn wsx");
    assert_eq!(wsx.status.code(), Some(0), "{}", stderr(&wsx));
    fs::write(client.join("src/promised.txt"), b"shared\n").unwrap();
    ok(&client, &["add", "--", "src/promised.txt"]);
    let head = ok(&client, &["rev-parse", "HEAD"]);
    let trace = root.join("promised-trace.json");
    let refused = run(
        &client,
        &["commit", "--quiet", "-m", "feat: shared"],
        &[("GIT_TRACE2_EVENT", trace.as_os_str())],
    );
    assert_eq!(refused.status.code(), Some(1), "{}", stderr(&refused));
    assert_eq!(ok(&client, &["rev-parse", "HEAD"]), head);
    // No transfer first: a fetched record would read as valid and the
    // refusal would then come from somewhere else.
    let events = fs::read_to_string(&trace).unwrap();
    for traffic in [r#""fetch""#, "upload-pack", r#""index-pack""#] {
        assert!(
            !events.contains(traffic),
            "{traffic} ran during the guarded commit"
        );
    }
    assert!(
        absent(&client),
        "the guarded commit fetched the record blob"
    );
    assert!(
        events.contains(&format!(
            r#""--no-lazy-fetch","show-ref","--verify","{full}""#
        )),
        "the fenced exact read did not run:\n{events}"
    );
    assert!(stderr(&refused).contains(full), "{}", stderr(&refused));
    // Control: the same read without the fence fetches it.
    let control_trace = root.join("promised-control-trace.json");
    let unfenced = run(
        &control,
        &["show-ref", "--verify", full],
        &[("GIT_TRACE2_EVENT", control_trace.as_os_str())],
    );
    assert!(unfenced.status.success(), "{}", stderr(&unfenced));
    let events = fs::read_to_string(&control_trace).unwrap();
    assert!(
        events.contains(r#""fetch""#),
        "no fetch without the fence:\n{events}"
    );
    assert!(
        !absent(&control),
        "the unfenced read did not hydrate the blob"
    );
}

/// Copies the directory tree `from` to `to`, files, directories and
/// symlinks, keeping each file's mode.
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            copy_tree(&entry.path(), &target);
        } else if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path()).unwrap(), &target).unwrap();
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The linked worktree of `pre_commit_checks_gits_selected_index`, relative
/// to the scenario root.
const LINKED: &str = "linked";

impl Contract {
    /// git with byte arguments in `checkout`; its whole output.
    fn git_in(&self, checkout: &str, args: &[&[u8]], env: &[(&str, &OsStr)]) -> Output {
        let mut git = command("git", &self.fixture.checkout(checkout), &self.fixture.env);
        git.args(args.iter().map(|arg| OsStr::from_bytes(arg)));
        for (key, value) in env {
            git.env(key, value);
        }
        git.output().expect("spawn git")
    }

    /// git in the linked worktree; its stdout, failing the test unless it
    /// exits 0.
    fn linked(&self, args: &[&str]) -> Vec<u8> {
        self.fixture
            .git_ok(LINKED, args)
            .unwrap_or_else(|err| panic!("{err}"))
    }

    /// Writes `content` at `path` in the linked worktree and stages it,
    /// ignore rules overridden.
    fn linked_stage(&self, path: &[u8], content: &[u8]) {
        self.fixture
            .write(LINKED, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
        let added = self.git_in(LINKED, &[b"add", b"-f", b"--", path], &[]);
        assert!(added.status.success(), "{}", stderr(&added));
    }

    /// The linked worktree's HEAD (empty while unborn) and its persistent
    /// index, as `git ls-files --stage -z` lists it with no
    /// `GIT_INDEX_FILE`.
    fn linked_state(&self) -> (Vec<u8>, Vec<u8>) {
        let head = self.git_in(
            LINKED,
            &[b"rev-parse", b"--verify", b"--quiet", b"HEAD"],
            &[],
        );
        (head.stdout, self.linked(&["ls-files", "--stage", "-z"]))
    }

    /// A `git commit` with `args` run in `checkout`, with `env` added.
    fn commit_in(&self, checkout: &str, args: &[&str], env: &[(&str, &OsStr)]) -> Output {
        let mut argv: Vec<&[u8]> = vec![b"commit", b"--quiet"];
        argv.extend(args.iter().map(|arg| arg.as_bytes()));
        self.git_in(checkout, &argv, env)
    }

    /// Puts a fixture `git` in its own directory, returned, which fails the
    /// staged-path read the guard makes (a child whose argv holds
    /// `--name-status`) when `WSX_TEST_STAGE_READ` is `fail` (exit 128) or
    /// prints an unframed record for it when that is `malformed`. It can
    /// also fail the cut-record ref or blob read. Other commands use Git.
    fn guard_read_wrapper(&self) -> PathBuf {
        let exec_path = self.git(&["--exec-path"]);
        let real = Path::new(OsStr::from_bytes(exec_path.trim_ascii_end())).join("git");
        let dir = self.fixture.root.join("git-wrapper");
        fs::create_dir_all(&dir).unwrap();
        let script = format!(
            "#!/bin/sh\n\
             case \"$*\" in\n\
             *'show-ref --exists refs/wsx/cut/'*) read=show-ref;;\n\
             *'--no-lazy-fetch cat-file --batch='*) read=cat-file;;\n\
             esac\n\
             if [ -n \"${{read-}}\" ] && [ \"$read\" = \"${{WSX_TEST_RECORD_READ_FAIL-}}\" ]; then\n\
             \techo 'the cut-record read failed on purpose' >&2; exit 128\n\
             fi\n\
             case \"${{WSX_TEST_STAGE_READ-}}\" in fail|malformed)\n\
             \tfor arg in \"$@\"; do\n\
             \t\tif [ \"$arg\" = --name-status ]; then\n\
             \t\t\tif [ \"$WSX_TEST_STAGE_READ\" = fail ]; then\n\
             \t\t\t\techo 'the staged read failed on purpose' >&2; exit 128\n\
             \t\t\tfi\n\
             \t\t\tprintf 'Q\\0path\\0'; exit 0\n\
             \t\tfi\n\
             \tdone;;\n\
             esac\n\
             exec '{}' \"$@\"\n",
            real.display().to_string().replace('\'', r"'\''")
        );
        let wrapper = dir.join("git");
        fs::write(&wrapper, script).unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }
}

/// The `GIT_INDEX_FILE` the last `pre-commit` run in `log` saw.
fn last_selected_index(log: &Path) -> PathBuf {
    let text = fs::read_to_string(log).unwrap();
    let line = text
        .lines()
        .rfind(|line| line.starts_with("pre-commit\t"))
        .expect("a pre-commit run");
    PathBuf::from(&line["pre-commit\t".len()..])
}

/// `output` is a commit in the linked worktree the guard refused for each
/// of `paths` as personal paths, with HEAD and the persistent index
/// `before`.
fn assert_linked_personal_refusal(
    contract: &Contract,
    output: &Output,
    paths: &[&str],
    before: &(Vec<u8>, Vec<u8>),
    case: &str,
) {
    let shown = stderr(output);
    assert_eq!(output.status.code(), Some(1), "{case}: {shown}");
    assert!(shown.contains("personal path"), "{case}: {shown}");
    for path in paths {
        assert!(shown.contains(path), "{case}: no {path} in {shown}");
    }
    assert_eq!(
        &contract.linked_state(),
        before,
        "{case}: HEAD or index moved"
    );
}

/// The names of the files commit `rev` changed in the linked worktree.
fn changed_in(contract: &Contract, rev: &str) -> Vec<u8> {
    contract.linked(&[
        "diff-tree",
        "--no-commit-id",
        "--name-only",
        "-r",
        "--root",
        rev,
    ])
}

/// GUARD-04 (11-02 Task 3): the guard reads the index git is committing.
/// In a linked worktree on `main`, protection off and hostile diff config
/// set: an unborn `main` refuses a cached personal addition; a path-limited
/// commit of shared content commits past a personal path left in
/// persistent staging, and a path-limited commit of a personal path is
/// refused although persistent staging holds only shared content, each with
/// git's temporary index observed; staged-only personal content refuses and
/// an unstaged personal edit does not block shared staging; a rename whose
/// source alone or destination alone is personal refuses naming that side;
/// additions and a deletion with newline and non-UTF-8 bytes refuse in git's
/// order; `git commit -a` of a personal edit refuses with HEAD, index and
/// worktree kept and accurate guidance; a commit from a deep directory and
/// a name that only shares a prefix are judged literally; a failed or
/// unframed staged read refuses with HEAD unmoved.
#[test]
fn pre_commit_checks_gits_selected_index() {
    let mut contract = contract("pre_commit_selected_index");
    let log = contract.put_logging_wsx_on_path();
    wsx_ok(&contract, &["install-hooks"]);
    contract.protect_literally(&["protectedBranches ="]);
    for (key, value) in [
        ("diff.renames", "copies"),
        ("diff.relative", "true"),
        ("diff.external", "false"),
        ("diff.noprefix", "true"),
    ] {
        contract.git(&["config", "--local", key, value]);
    }
    let root = contract.fixture.checkout(LINKED);
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        "--orphan",
        "-b",
        "main",
        root.to_str().unwrap(),
    ]);
    let persistent =
        contract.linked(&["rev-parse", "--path-format=absolute", "--git-path", "index"]);
    let persistent = PathBuf::from(OsStr::from_bytes(persistent.trim_ascii_end()));

    // An unborn main checks its cached additions.
    contract.linked_stage(b".planning/unborn.md", b"unborn\n");
    let before = contract.linked_state();
    assert!(before.0.is_empty(), "main is born");
    let refused = contract.commit_in(LINKED, &["-m", "feat: unborn"], &[]);
    assert_linked_personal_refusal(
        &contract,
        &refused,
        &[".planning/unborn.md"],
        &before,
        "unborn",
    );
    assert!(stderr(&refused).contains("git rm --cached -- <path>"));
    contract.linked(&["rm", "--cached", "--quiet", "--", ".planning/unborn.md"]);
    assert_eq!(
        fs::read(
            contract
                .fixture
                .root
                .join(LINKED)
                .join(".planning/unborn.md")
        )
        .unwrap(),
        b"unborn\n"
    );
    // A clean first commit, with a name that only shares a prefix, passes.
    contract.linked_stage(b"src/a.txt", b"a\n");
    contract.linked_stage(b"src/b.txt", b"b\n");
    contract.linked_stage(b".planning-notes.md", b"adjacent\n");
    let calls = pre_commit_calls(&log);
    let committed = contract.commit_in(LINKED, &["-m", "feat: first"], &[]);
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    assert_eq!(pre_commit_calls(&log), calls + 1);
    // A tracked personal file, committed past the guard for the cases below.
    contract.linked_stage(b".planning/tracked.md", b"tracked\n");
    let setup = contract.commit_in(LINKED, &["--no-verify", "-m", "chore: setup"], &[]);
    assert_eq!(setup.status.code(), Some(0), "{}", stderr(&setup));

    // A path-limited commit of shared content passes with a personal path
    // left in persistent staging, which git keeps staged.
    contract.linked_stage(b".planning/staged.md", b"staged\n");
    contract
        .fixture
        .write(LINKED, b"src/a.txt", b"a, edited\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let head = contract.linked_state().0;
    let committed = contract.commit_in(LINKED, &["-m", "feat: only a", "--", "src/a.txt"], &[]);
    assert_eq!(
        committed.status.code(),
        Some(0),
        "only a: {}",
        stderr(&committed)
    );
    let selected = last_selected_index(&log);
    assert_ne!(selected, persistent, "the guard saw the persistent index");
    assert!(
        selected
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("next-index"),
        "{selected:?} is not git's temporary index"
    );
    assert_eq!(contract.linked(&["rev-parse", "HEAD^"]), head);
    assert_eq!(changed_in(&contract, "HEAD"), b"src/a.txt\n");
    assert_eq!(
        contract.linked(&["diff", "--cached", "--name-only"]),
        b".planning/staged.md\n"
    );
    contract.linked(&["rm", "--cached", "--quiet", "--", ".planning/staged.md"]);

    // A path-limited commit of a personal path is refused although
    // persistent staging holds only shared content.
    contract.linked_stage(b"src/shared.txt", b"shared\n");
    contract
        .fixture
        .write(LINKED, b".planning/tracked.md", b"tracked, edited\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let before = contract.linked_state();
    let refused = contract.commit_in(
        LINKED,
        &["-m", "feat: only personal", "--", ".planning/tracked.md"],
        &[],
    );
    assert_linked_personal_refusal(
        &contract,
        &refused,
        &[".planning/tracked.md"],
        &before,
        "only personal",
    );
    let selected = last_selected_index(&log);
    assert_ne!(selected, persistent, "the guard saw the persistent index");
    // An unstaged personal edit does not block the shared staging.
    let head = contract.linked_state().0;
    let committed = contract.commit_in(LINKED, &["-m", "feat: shared"], &[]);
    assert_eq!(
        committed.status.code(),
        Some(0),
        "unstaged personal: {}",
        stderr(&committed)
    );
    assert_eq!(contract.linked(&["rev-parse", "HEAD^"]), head);
    assert_eq!(changed_in(&contract, "HEAD"), b"src/shared.txt\n");
    assert_eq!(
        fs::read(root.join(".planning/tracked.md")).unwrap(),
        b"tracked, edited\n"
    );

    // `git commit -a` of the tracked personal edit, nothing staged, refuses
    // with HEAD, the persistent index and the edit kept, and does not call
    // the edit staged.
    assert!(
        contract
            .linked(&["diff", "--cached", "--name-only"])
            .is_empty()
    );
    let index_bytes = fs::read(&persistent).unwrap();
    let before = contract.linked_state();
    let refused = contract.commit_in(LINKED, &["-a", "-m", "feat: everything"], &[]);
    assert_linked_personal_refusal(
        &contract,
        &refused,
        &[".planning/tracked.md", "git status"],
        &before,
        "commit -a",
    );
    for claim in ["remain staged", "still staged", "are staged"] {
        assert!(
            !stderr(&refused).contains(claim),
            "commit -a claims {claim:?}"
        );
    }
    assert_eq!(
        fs::read(&persistent).unwrap(),
        index_bytes,
        "commit -a: index bytes"
    );
    assert_eq!(
        fs::read(root.join(".planning/tracked.md")).unwrap(),
        b"tracked, edited\n"
    );
    contract.linked(&["checkout", "--", ".planning/tracked.md"]);

    // Staged-only personal content refuses, from a deep directory too.
    contract.linked_stage(b".planning/new.md", b"new\n");
    fs::create_dir_all(root.join("src/deep/er")).unwrap();
    let before = contract.linked_state();
    let refused = contract.commit_in(LINKED, &["-m", "feat: staged personal"], &[]);
    assert_linked_personal_refusal(
        &contract,
        &refused,
        &[".planning/new.md"],
        &before,
        "staged only",
    );
    let refused = contract.commit_in("linked/src/deep/er", &["-m", "feat: from deep"], &[]);
    assert_linked_personal_refusal(
        &contract,
        &refused,
        &[".planning/new.md"],
        &before,
        "deep directory",
    );
    contract.linked(&["rm", "--cached", "--quiet", "--", ".planning/new.md"]);

    // A rename refuses for its personal side alone: the source, then the
    // destination.
    for (case, from, to, personal) in [
        (
            "rename source",
            ".planning/tracked.md",
            "src/moved.md",
            ".planning/tracked.md",
        ),
        (
            "rename destination",
            "src/b.txt",
            ".planning/moved-in.md",
            ".planning/moved-in.md",
        ),
    ] {
        contract.linked(&["mv", from, to]);
        let before = contract.linked_state();
        let refused = contract.commit_in(LINKED, &["-m", "refactor: move"], &[]);
        assert_linked_personal_refusal(&contract, &refused, &[personal], &before, case);
        let shown = stderr(&refused);
        let other = if personal == from { to } else { from };
        assert!(
            !shown.contains(&format!("personal path {other}")),
            "{case}: {shown}"
        );
        contract.linked(&["reset", "--quiet", "--hard"]);
    }

    // Additions and a deletion with newline and non-UTF-8 bytes refuse,
    // listed raw in git's order.
    let newline: &[u8] = b".planning/new\nline.md";
    let high: &[u8] = b".planning/\xff.md";
    contract.linked_stage(newline, b"newline\n");
    contract.linked_stage(high, b"high\n");
    contract.linked(&["rm", "--quiet", "--", ".planning/tracked.md"]);
    let before = contract.linked_state();
    let direct = command(WSX, &root, &contract.fixture.env)
        .args(["pre-commit", "--json"])
        .output()
        .expect("spawn wsx");
    assert_eq!(direct.status.code(), Some(1), "{}", stderr(&direct));
    let hex: String = high.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(
        one_object(&direct)["paths"],
        json!([".planning/new\nline.md", ".planning/tracked.md", {"hex": hex}])
    );
    let refused = contract.commit_in(LINKED, &["-m", "feat: odd names"], &[]);
    assert_linked_personal_refusal(
        &contract,
        &refused,
        &[
            r#"".planning/new\nline.md""#,
            ".planning/tracked.md",
            r#"".planning/\377.md""#,
        ],
        &before,
        "odd names",
    );
    // `reset --hard` drops the two staged additions from the worktree too.
    contract.linked(&["reset", "--quiet", "--hard"]);
    for path in [newline, high] {
        assert!(!root.join(OsStr::from_bytes(path)).exists());
    }

    // A staged read that fails or is not framed refuses; HEAD stays.
    let wrapper = contract.guard_read_wrapper();
    contract.linked_stage(b"src/read.txt", b"read\n");
    for (mode, expected) in [
        ("fail", "the staged read failed on purpose"),
        ("malformed", "invalid staged path record"),
    ] {
        let before = contract.linked_state();
        let refused = contract.commit_in(
            LINKED,
            &["-m", "feat: unreadable staging"],
            &[
                ("WSX_TEST_PATH_PREFIX", wrapper.as_os_str()),
                ("WSX_TEST_STAGE_READ", OsStr::new(mode)),
            ],
        );
        let shown = stderr(&refused);
        assert_eq!(refused.status.code(), Some(1), "{mode}: {shown}");
        assert!(
            shown.contains(expected),
            "{mode}: no {expected:?} in {shown}"
        );
        assert!(shown.contains("--name-status"), "{mode}: {shown}");
        assert_eq!(
            contract.linked_state(),
            before,
            "{mode}: HEAD or index moved"
        );
    }
    // The same staging commits through the wrapper when it delegates.
    let head = contract.linked_state().0;
    let committed = contract.commit_in(
        LINKED,
        &["-m", "feat: readable staging"],
        &[("WSX_TEST_PATH_PREFIX", wrapper.as_os_str())],
    );
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    assert_eq!(contract.linked(&["rev-parse", "HEAD^"]), head);
}

// ------------------------------- installed hooks beside the user's own (11-04)

/// The scenario's side worktree, on `develop`, `feature/leak` and
/// `feature/clean` in turn.
const SIDE: &str = "work/.worktrees/side";

/// The scratch bare remote ordinary pushes go to, as `work` names it.
const SCRATCH: &str = "scratch";

/// The all-zero object name git gives a ref the remote lacks.
const ZERO_OID: &str = "0000000000000000000000000000000000000000";

/// `path` quoted for a POSIX shell.
fn sh_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

/// Writes `body` to `path` as an executable script, creating its directory.
fn write_script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// An append-only observation log, read in increments: `take` returns the
/// lines appended since the previous `take`.
struct ObservedLog {
    path: PathBuf,
    seen: usize,
}

impl ObservedLog {
    fn new(path: PathBuf) -> ObservedLog {
        fs::write(&path, b"").unwrap();
        ObservedLog { path, seen: 0 }
    }

    /// The lines appended since the last `take`.
    fn take(&mut self) -> Vec<String> {
        let text = fs::read_to_string(&self.path).unwrap();
        let new = text[self.seen..].lines().map(str::to_owned).collect();
        self.seen = text.len();
        new
    }

    /// Empties the log; nothing else is touched.
    fn clear(&mut self) {
        fs::write(&self.path, b"").unwrap();
        self.seen = 0;
    }
}

/// Everything the observing `wsx` logs for one pre-push run: its argument
/// count, both operands and the complete input, `stream`.
fn wsx_push_lines(url: &str, stream: &str) -> Vec<String> {
    let mut lines = vec![
        "wsx pre-push argc=3".to_owned(),
        format!("wsx pre-push operands {SCRATCH} {url}"),
        "wsx pre-push input".to_owned(),
    ];
    lines.extend(stream.lines().map(str::to_owned));
    lines.push("wsx pre-push end".to_owned());
    lines
}

/// Everything the user's marker pre-push logs for one run: its argument
/// count and operands, and the complete input, `stream`.
fn user_push_lines(url: &str, stream: &str) -> Vec<String> {
    let mut lines = vec![
        format!("user pre-push argc=2 operands {SCRATCH} {url}"),
        "user pre-push input".to_owned(),
    ];
    lines.extend(stream.lines().map(str::to_owned));
    lines.push("user pre-push end".to_owned());
    lines
}

impl Contract {
    /// Puts `dir` first on the PATH every child of the fixture gets, git's
    /// hooks included.
    fn prepend_path(&mut self, dir: &Path) {
        let entry = self
            .fixture
            .env
            .iter_mut()
            .find(|(key, _)| key == "PATH")
            .expect("the fixture environment sets PATH");
        let mut path = dir.as_os_str().to_os_string();
        path.push(":");
        path.push(&entry.1);
        entry.1 = path;
    }

    /// Puts an observing `wsx` first on the fixture's PATH and returns its
    /// directory and log. Git starts it by the plain name the registration
    /// holds (D-03). It logs the event and its argument count, for pre-push
    /// also both operands and the complete raw input, then hands the same
    /// argv and input to the built binary with `exec`, so git sees the real
    /// binary's exit.
    fn put_observing_wsx_on_path(&mut self) -> (PathBuf, ObservedLog) {
        let bin = self.fixture.root.join("wsx-runtime-bin");
        let log = self.fixture.root.join("wsx-hook.log");
        let input = self.fixture.root.join("wsx-push-input");
        let wsx = sh_quote(Path::new(WSX));
        let script = format!(
            "#!/bin/sh\n\
             log={log}\n\
             printf 'wsx %s argc=%s\\n' \"$1\" \"$#\" >> \"$log\"\n\
             if [ \"$1\" = pre-push ]; then\n\
             \tprintf 'wsx pre-push operands %s %s\\n' \"$2\" \"$3\" >> \"$log\"\n\
             \tcat > {input}\n\
             \t{{ printf 'wsx pre-push input\\n'; cat {input}; printf 'wsx pre-push end\\n'; }} >> \"$log\"\n\
             \texec {wsx} \"$@\" < {input}\n\
             fi\n\
             exec {wsx} \"$@\"\n",
            log = sh_quote(&log),
            input = sh_quote(&input),
        );
        write_script(&bin.join("wsx"), &script);
        self.prepend_path(&bin);
        (bin, ObservedLog::new(log))
    }

    /// Makes `dir` the global `core.hooksPath` (the hermetic global config)
    /// and fills it with the user's own traditional hooks: the marker
    /// pre-commit and pre-push of `write_user_markers` and a
    /// reference-transaction observer. Returns the user log and the
    /// transaction log.
    fn install_user_hooks(&self, dir: &Path) -> (ObservedLog, ObservedLog) {
        let user = write_user_markers(dir, &self.fixture.root.join("user-hook.log"));
        let refs = self.fixture.root.join("reference-transaction.log");
        write_script(
            &dir.join("reference-transaction"),
            &format!(
                "#!/bin/sh\n{{ printf 'state %s\\n' \"$1\"; cat; }} >> {}\n",
                sh_quote(&refs)
            ),
        );
        let dir = dir.to_str().expect("a UTF-8 scratch path");
        self.git(&["config", "--global", "core.hooksPath", dir]);
        (user, ObservedLog::new(refs))
    }

    /// `wsx install-hooks --json` through the built binary must install the
    /// exact four records in `work`'s own config.
    fn install_wsx_hooks(&self) {
        let output = self.wsx(&["install-hooks", "--json"]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(one_object(&output)["outcome"], "installed");
        let expected: Vec<(String, String, String, String)> = WSX_HOOK_RECORDS
            .iter()
            .map(|(key, value)| {
                (
                    "local".to_owned(),
                    "file:.git/config".to_owned(),
                    (*key).to_owned(),
                    (*value).to_owned(),
                )
            })
            .collect();
        assert_eq!(self.wsx_hook_records(), expected);
    }

    /// `checkout`'s HEAD and persistent index.
    fn state_in(&self, checkout: &str) -> (Vec<u8>, Vec<u8>) {
        let git = |args: &[&str]| {
            self.fixture
                .git_ok(checkout, args)
                .unwrap_or_else(|err| panic!("{err}"))
        };
        (
            git(&["rev-parse", "HEAD"]),
            git(&["ls-files", "--stage", "-z"]),
        )
    }

    /// The commit `full_ref` names in the scratch remote, or `None`.
    fn scratch_ref(&self, full_ref: &str) -> Option<String> {
        let output = self
            .fixture
            .git(
                "remotes/scratch.git",
                ["rev-parse", "--verify", "--quiet", full_ref],
            )
            .unwrap_or_else(|err| panic!("{err}"));
        output.status.success().then(|| {
            String::from_utf8(output.stdout)
                .unwrap()
                .trim_end()
                .to_owned()
        })
    }

    /// Fixture setup made before any hook exists: the side worktree, whose
    /// `feature/leak` adds `.planning/leak.md` to the base remote's
    /// integration tip and which is then left on `develop`, and the scratch
    /// bare remote. Returns the scratch URL as git hands it to a pre-push
    /// hook, and the leaking commit.
    fn side_and_scratch(&mut self) -> (String, String) {
        self.git(&[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feature/leak",
            ".worktrees/side",
            CUT_UPSTREAM,
        ]);
        self.fixture
            .write(SIDE, b".planning/leak.md", b"leak\n")
            .unwrap();
        self.fixture.commit(SIDE, b"chore: leak a note\n").unwrap();
        let leak = self.tip("refs/heads/feature/leak");
        self.fixture
            .git_ok(SIDE, ["switch", "--quiet", INTEGRATION])
            .unwrap();
        let scratch = self.fixture.root.join("remotes/scratch.git");
        self.fixture
            .git_ok(
                ".",
                [
                    OsStr::new("init"),
                    OsStr::new("--quiet"),
                    OsStr::new("--bare"),
                    scratch.as_os_str(),
                ],
            )
            .unwrap();
        let url = scratch.to_str().expect("a UTF-8 scratch path").to_owned();
        self.git(&["remote", "add", SCRATCH, &url]);
        (url, leak)
    }

    /// `git push <args>` from the side worktree, with `env` added.
    fn side_push(&self, args: &[&str], env: &[(&str, &OsStr)]) -> Output {
        let mut argv: Vec<&[u8]> = vec![b"push", b"--quiet"];
        argv.extend(args.iter().map(|arg| arg.as_bytes()));
        self.git_in(SIDE, &argv, env)
    }
}

/// Writes the user's marker `pre-commit` and `pre-push` into `dir` and
/// returns their shared log: each records its argument count, and the
/// pre-push also both operands and its complete input.
fn write_user_markers(dir: &Path, log: &Path) -> ObservedLog {
    let log_q = sh_quote(log);
    write_script(
        &dir.join("pre-commit"),
        &format!("#!/bin/sh\nprintf 'user pre-commit argc=%s\\n' \"$#\" >> {log_q}\n"),
    );
    write_script(
        &dir.join("pre-push"),
        &format!(
            "#!/bin/sh\n\
             printf 'user pre-push argc=%s operands %s %s\\n' \"$#\" \"$1\" \"$2\" >> {log_q}\n\
             {{ printf 'user pre-push input\\n'; cat; printf 'user pre-push end\\n'; }} >> {log_q}\n"
        ),
    );
    ObservedLog::new(log.to_path_buf())
}

/// The ordinary operations every installed-hook scenario runs from the side
/// worktree (`side_and_scratch`, on `develop`), each with both hook
/// families observed: a shared change staged on the protected `develop` is
/// refused by wsx with HEAD and staging kept; `git switch -c feature/clean`
/// keeps the staging and its commit goes through; a push of `feature/leak`
/// is refused by wsx and the scratch remote gains nothing; a push of
/// `feature/clean` reaches the intended ref and tree. Both pre-push
/// families see the same operands and the same full ref stream.
fn assert_ordinary_operations(
    contract: &Contract,
    (url, leak): (&str, &str),
    wsx_log: &mut ObservedLog,
    user_log: &mut ObservedLog,
    case: &str,
) {
    contract
        .fixture
        .write(SIDE, b"src/shared.txt", b"shared\n")
        .unwrap();
    contract
        .fixture
        .git_ok(SIDE, ["add", "--", "src/shared.txt"])
        .unwrap();
    let before = contract.state_in(SIDE);
    let refused = contract.commit_in(SIDE, &["-m", "feat: shared change"], &[]);
    let shown = stderr(&refused);
    assert_eq!(
        refused.status.code(),
        Some(1),
        "{case}: protected commit: {shown}"
    );
    for expected in [
        "wsx pre-commit: ",
        "is a protected branch, so wsx refuses direct commits on it",
        INTEGRATION,
        "git switch -c <branch>",
    ] {
        assert!(
            shown.contains(expected),
            "{case}: protected commit: no {expected:?} in {shown}"
        );
    }
    assert_eq!(
        contract.state_in(SIDE),
        before,
        "{case}: protected commit moved"
    );
    assert_eq!(wsx_log.take(), ["wsx pre-commit argc=1"], "{case}");
    assert_eq!(user_log.take(), ["user pre-commit argc=0"], "{case}");

    // D-04's recovery keeps the staging and commits it on a new branch.
    contract
        .fixture
        .git_ok(SIDE, ["switch", "--quiet", "-c", "feature/clean"])
        .unwrap();
    let committed = contract.commit_in(SIDE, &["-m", "feat: shared change"], &[]);
    assert_eq!(
        committed.status.code(),
        Some(0),
        "{case}: {}",
        stderr(&committed)
    );
    let clean = contract.tip("refs/heads/feature/clean");
    assert_eq!(
        format!("{}\n", contract.tip("refs/heads/feature/clean^")).into_bytes(),
        before.0,
        "{case}: the recovered commit's parent is the refused HEAD"
    );
    assert_eq!(
        contract.git(&["show", "refs/heads/feature/clean:src/shared.txt"]),
        b"shared\n"
    );
    assert_eq!(wsx_log.take(), ["wsx pre-commit argc=1"], "{case}");
    assert_eq!(user_log.take(), ["user pre-commit argc=0"], "{case}");

    // An unsafe push: wsx refuses and the remote gains nothing.
    let refused = contract.side_push(&[SCRATCH, "feature/leak"], &[]);
    let shown = stderr(&refused);
    assert_eq!(
        refused.status.code(),
        Some(1),
        "{case}: unsafe push: {shown}"
    );
    for expected in [
        "wsx pre-push: refs/heads/feature/leak would carry personal paths:",
        ".planning/leak.md",
    ] {
        assert!(
            shown.contains(expected),
            "{case}: unsafe push: no {expected:?} in {shown}"
        );
    }
    assert_eq!(
        contract.scratch_ref("refs/heads/feature/leak"),
        None,
        "{case}"
    );
    let stream = format!("refs/heads/feature/leak {leak} refs/heads/feature/leak {ZERO_OID}\n");
    assert_eq!(wsx_log.take(), wsx_push_lines(url, &stream), "{case}");
    assert_eq!(user_log.take(), user_push_lines(url, &stream), "{case}");

    // A clean push reaches the intended ref with the intended tree.
    let pushed = contract.side_push(&[SCRATCH, "feature/clean"], &[]);
    assert_eq!(pushed.status.code(), Some(0), "{case}: {}", stderr(&pushed));
    assert_eq!(
        contract.scratch_ref("refs/heads/feature/clean").as_deref(),
        Some(clean.as_str()),
        "{case}"
    );
    assert_eq!(
        contract
            .fixture
            .git_ok(
                "remotes/scratch.git",
                ["show", "refs/heads/feature/clean:src/shared.txt"]
            )
            .unwrap(),
        b"shared\n"
    );
    let stream = format!("refs/heads/feature/clean {clean} refs/heads/feature/clean {ZERO_OID}\n");
    assert_eq!(wsx_log.take(), wsx_push_lines(url, &stream), "{case}");
    assert_eq!(user_log.take(), user_push_lines(url, &stream), "{case}");
}

/// D-01, HOOK-01, HOOK-02: one real installation, made by `wsx
/// install-hooks`, runs beside a global traditional pre-commit, pre-push and
/// reference-transaction hook. An ordinary clean commit on the cut source
/// runs both pre-commit families (the active control), and the ordinary
/// operations of `assert_ordinary_operations` run both families with wsx's
/// refusals attributable to wsx. With the same PATH and registration,
/// `wsx cut` then replays both source commits and publishes the PR branch
/// and its record in one committed reference transaction while no
/// pre-commit runs once.
#[test]
fn installed_hooks_coexist_during_commit_push_and_cut() {
    let mut contract = cut_fixture("installed_hooks_coexist", true);
    let base = contract.tip(CUT_UPSTREAM);
    let (url, leak) = contract.side_and_scratch();

    // The hooks: the observing wsx on PATH, the user's global hooks, then
    // the real installer.
    let (_bin, mut wsx_log) = contract.put_observing_wsx_on_path();
    let user_hooks = contract.fixture.root.join("user-hooks");
    let (mut user_log, mut refs_log) = contract.install_user_hooks(&user_hooks);
    contract.install_wsx_hooks();
    assert_eq!(
        contract.git(&["config", "--global", "core.hooksPath"]),
        format!("{}\n", user_hooks.display()).into_bytes(),
        "the installer left the user's hooks path alone"
    );
    wsx_log.take();
    user_log.take();

    // The active control on the cut source: an ordinary clean commit runs
    // the installed guard and the user's hook, and becomes the second
    // commit the cut replays.
    let first = contract.tip("refs/heads/feature/topic");
    contract
        .fixture
        .write(CUT_SOURCE, b"src/c.txt", b"second commit\n")
        .unwrap();
    contract
        .fixture
        .git_ok(CUT_SOURCE, ["add", "--", "src/c.txt"])
        .unwrap();
    let committed = contract.commit_in(CUT_SOURCE, &["-m", "feat: second commit"], &[]);
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    let second = contract.tip("refs/heads/feature/topic");
    assert_eq!(contract.tip("refs/heads/feature/topic^"), first);
    assert_eq!(wsx_log.take(), ["wsx pre-commit argc=1"]);
    assert_eq!(user_log.take(), ["user pre-commit argc=0"]);

    assert_ordinary_operations(
        &contract,
        (&url, &leak),
        &mut wsx_log,
        &mut user_log,
        "global hooks path",
    );

    // The cut, with the same PATH and registration and only the
    // observation logs cleared.
    wsx_log.clear();
    user_log.clear();
    refs_log.clear();
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut");
    let pr = contract.tip(CUT_PR_REF);
    let replayed = object["replayed"].as_array().unwrap();
    assert_eq!(replayed.len(), 2, "{object:?}");
    let picks: Vec<(String, String)> = replayed
        .iter()
        .map(|pick| {
            (
                pick["source"].as_str().unwrap().to_owned(),
                pick["commit"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        picks.iter().map(|(source, _)| source).collect::<Vec<_>>(),
        [&first, &second]
    );
    let mut parent = base.clone();
    for (source, commit) in &picks {
        assert_ne!(commit, source, "the replay made a new commit");
        assert_eq!(
            contract.git(&["show", "-s", "--format=%P", commit]),
            format!("{parent}\n").into_bytes()
        );
        parent = commit.clone();
    }
    assert_eq!(parent, pr, "the last replayed commit is the PR tip");
    assert_eq!(
        contract.git(&["show", &format!("{pr}:src/c.txt")]),
        b"second commit\n"
    );
    assert_eq!(contract.git(&["show", &format!("{pr}:src/b.txt")]), b"b\n");
    assert!(
        contract
            .git(&["ls-tree", "--name-only", &pr, "--", ".planning"])
            .is_empty(),
        "the PR branch carries a personal path"
    );
    let record = contract.tip(CUT_RECORD);
    assert_eq!(object["record"], record);
    assert_eq!(
        cut_record_lines(&contract),
        format!(
            "wsx-cut 1\nsource feature/topic\nsource-tip {second}\npr-tip {pr}\nbase {base}\n\
             pick {first} {}\npick {second} {pr}\n",
            picks[0].1
        )
    );
    assert_eq!(
        wsx_log.take(),
        Vec::<String>::new(),
        "wsx ran during the cut"
    );
    assert_eq!(
        user_log.take(),
        Vec::<String>::new(),
        "a user hook ran during the cut"
    );
    let transactions = fs::read_to_string(&refs_log.path).unwrap();
    let published = transactions.split("state ").any(|event| {
        event.strip_prefix("committed\n").is_some_and(|lines| {
            let updates = |id: &str, name: &str| {
                lines.lines().any(|line| {
                    let fields: Vec<&str> = line.split(' ').collect();
                    fields.len() == 3 && fields[1] == id && fields[2] == name
                })
            };
            updates(&pr, CUT_PR_REF) && updates(&record, CUT_RECORD)
        })
    });
    assert!(
        published,
        "no committed transaction published both cut refs:\n{transactions}"
    );
}

/// The PATH value the fixture environment carries.
fn path_of(contract: &Contract) -> OsString {
    contract
        .fixture
        .env
        .iter()
        .find(|(key, _)| key == "PATH")
        .expect("the fixture environment sets PATH")
        .1
        .clone()
}

/// `sh -c <script>` run in `work` with only `PATH` changed.
fn sh_with_path(contract: &Contract, script: &str, path: &OsStr) -> Output {
    command(
        "sh",
        &contract.fixture.checkout(WORK),
        &contract.fixture.env,
    )
    .args(["-c", script])
    .env("PATH", path)
    .output()
    .expect("spawn sh")
}

/// D-03, HOOK-02, T-11-10: git starts the registered plain `wsx` through
/// its runtime PATH. With the wsx entry removed from a known-only PATH that
/// still holds the same git and shell, no `wsx` resolves, and a clean commit
/// and a clean push the guard would allow both fail at the program lookup,
/// with HEAD, staging and the remote ref unchanged. With the PATH restored,
/// the same literal registration lets the same staging commit and the same
/// push land.
#[test]
fn installed_hooks_require_wsx_on_git_path() {
    let mut contract = contract("installed_hooks_path");
    let (url, _leak) = contract.side_and_scratch();
    let without = path_of(&contract);
    let (bin, mut wsx_log) = contract.put_observing_wsx_on_path();
    let with = path_of(&contract);

    // The two PATHs differ only in the wsx entry: the same git and shell
    // resolve through both, and `wsx` only through the restored one.
    for (path, found) in [(&without, None), (&with, Some(bin.join("wsx")))] {
        let lookup = sh_with_path(&contract, "command -v wsx", path);
        match &found {
            None => assert!(
                !lookup.status.success() && lookup.stdout.is_empty(),
                "wsx resolves without its entry: {}",
                lookup.stdout.escape_ascii()
            ),
            Some(shim) => assert_eq!(
                lookup.stdout,
                format!("{}\n", shim.display()).into_bytes(),
                "{}",
                stderr(&lookup)
            ),
        }
    }
    let identity = |path: &OsStr| {
        sh_with_path(
            &contract,
            "command -v git sh && git --version && git --exec-path",
            path,
        )
        .stdout
    };
    assert_eq!(identity(&without), identity(&with));
    assert!(!identity(&with).is_empty());

    contract.install_wsx_hooks();
    let registration = contract.wsx_hook_records();
    wsx_log.take();

    // A clean-eligible commit on an unprotected branch fails at the lookup.
    contract
        .fixture
        .git_ok(SIDE, ["switch", "--quiet", "-c", "feature/path"])
        .unwrap();
    contract
        .fixture
        .write(SIDE, b"src/path.txt", b"path\n")
        .unwrap();
    contract
        .fixture
        .git_ok(SIDE, ["add", "--", "src/path.txt"])
        .unwrap();
    let before = contract.state_in(SIDE);
    let failed = contract.commit_in(
        SIDE,
        &["-m", "feat: path change"],
        &[("PATH", without.as_os_str())],
    );
    let shown = stderr(&failed);
    assert_ne!(
        failed.status.code(),
        Some(0),
        "committed without wsx: {shown}"
    );
    assert!(
        shown.contains("wsx") && shown.contains("not found"),
        "the failure does not name the missing program: {shown}"
    );
    assert_eq!(contract.state_in(SIDE), before, "HEAD or staging moved");
    assert_eq!(
        contract
            .fixture
            .git_ok(SIDE, ["diff", "--cached", "--name-only"])
            .unwrap(),
        b"src/path.txt\n",
        "the change is no longer staged"
    );
    assert_eq!(wsx_log.take(), Vec::<String>::new());

    // The restored PATH commits the same staging through the guard.
    let committed = contract.commit_in(SIDE, &["-m", "feat: path change"], &[]);
    assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
    assert_eq!(
        format!("{}\n", contract.tip("refs/heads/feature/path^")).into_bytes(),
        before.0
    );
    let tip = contract.tip("refs/heads/feature/path");
    assert_eq!(wsx_log.take(), ["wsx pre-commit argc=1"]);

    // A clean push fails at the lookup, then lands once PATH is restored.
    let failed = contract.side_push(&[SCRATCH, "feature/path"], &[("PATH", without.as_os_str())]);
    let shown = stderr(&failed);
    assert_ne!(failed.status.code(), Some(0), "pushed without wsx: {shown}");
    assert!(
        shown.contains("wsx") && shown.contains("not found"),
        "the failure does not name the missing program: {shown}"
    );
    assert_eq!(contract.scratch_ref("refs/heads/feature/path"), None);
    assert_eq!(wsx_log.take(), Vec::<String>::new());
    let pushed = contract.side_push(&[SCRATCH, "feature/path"], &[]);
    assert_eq!(pushed.status.code(), Some(0), "{}", stderr(&pushed));
    assert_eq!(
        contract.scratch_ref("refs/heads/feature/path").as_deref(),
        Some(tip.as_str())
    );
    let stream = format!("refs/heads/feature/path {tip} refs/heads/feature/path {ZERO_OID}\n");
    assert_eq!(wsx_log.take(), wsx_push_lines(&url, &stream));
    assert_eq!(
        contract.wsx_hook_records(),
        registration,
        "the registration changed between the attempts"
    );
}

/// The Husky release the actual-runtime lane requires.
const HUSKY_VERSION: &str = "9.1.7";

/// The file every Husky hook stub sources, relative to `.husky/_`.
const HUSKY_DISPATCHER: &str = "h";

/// A network-free `.husky/_` in the shape Husky's initializer generates:
/// the dispatcher `h` runs `.husky/<hook>` with git's arguments and input
/// when it exists, and each hook stub sources it. This is a fixture, not
/// Husky; the actual-runtime lane checks the real initializer's output.
fn write_fixture_husky(root: &Path) {
    let generated = root.join(".husky/_");
    write_script(
        &generated.join(HUSKY_DISPATCHER),
        "#!/usr/bin/env sh\n\
         n=$(basename \"$0\")\n\
         s=$(dirname \"$(dirname \"$0\")\")/$n\n\
         [ ! -f \"$s\" ] && exit 0\n\
         sh -e \"$s\" \"$@\"\n\
         c=$?\n\
         [ $c != 0 ] && echo \"husky - $n script failed (code $c)\"\n\
         exit $c\n",
    );
    for hook in ["pre-commit", "pre-push"] {
        write_script(
            &generated.join(hook),
            "#!/usr/bin/env sh\n. \"$(dirname \"$0\")/h\"",
        );
    }
    fs::write(generated.join(".gitignore"), "*").unwrap();
}

/// The `node` the actual-runtime lane runs: `WSX_PHASE11_NODE`, else the
/// first `node` on the test process's own PATH.
fn husky_node() -> PathBuf {
    if let Some(node) = std::env::var_os("WSX_PHASE11_NODE") {
        return PathBuf::from(node);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join("node"))
        .find(|node| node.is_file())
        .expect("the actual Husky lane needs node: set WSX_PHASE11_NODE or put node on PATH")
}

/// Checks the provisioned Husky release in `dir` and extracts it under
/// `into`, returning the package directory. `dir` must hold the registry
/// tarball `husky-<version>.tgz` and `husky-<version>.tgz.sha512`, the
/// SHA-512 recorded when the authorized provisioning checked the tarball
/// against the registry. The tarball must match that digest, and its
/// package metadata must name Husky at the required version with `bin.js`
/// as its entry point and the dispatcher it copies present.
fn verified_husky(dir: &Path, into: &Path, env: &Env) -> PathBuf {
    let tarball = dir.join(format!("husky-{HUSKY_VERSION}.tgz"));
    let digest_file = dir.join(format!("husky-{HUSKY_VERSION}.tgz.sha512"));
    let recorded = fs::read_to_string(&digest_file).unwrap_or_else(|err| {
        panic!(
            "the Husky lane needs {} from the authorized provisioning: {err}",
            digest_file.display()
        )
    });
    let recorded = recorded
        .split_whitespace()
        .next()
        .expect("a recorded SHA-512")
        .to_owned();
    assert_eq!(
        recorded.len(),
        128,
        "the recorded digest is not SHA-512 hex"
    );
    let summed = command("sha512sum", dir, env)
        .arg(&tarball)
        .output()
        .expect("spawn sha512sum");
    assert!(summed.status.success(), "{}", stderr(&summed));
    let actual = String::from_utf8(summed.stdout).unwrap();
    assert_eq!(
        actual.split_whitespace().next(),
        Some(recorded.as_str()),
        "{} does not match its recorded digest",
        tarball.display()
    );
    fs::create_dir_all(into).unwrap();
    let extracted = command("tar", into, env)
        .args([OsStr::new("-xzf"), tarball.as_os_str()])
        .output()
        .expect("spawn tar");
    assert!(extracted.status.success(), "{}", stderr(&extracted));
    let package = into.join("package");
    let metadata: Value =
        serde_json::from_slice(&fs::read(package.join("package.json")).unwrap()).unwrap();
    assert_eq!(metadata["name"], "husky");
    assert_eq!(metadata["version"], HUSKY_VERSION);
    assert_eq!(metadata["bin"]["husky"], "bin.js");
    for file in ["bin.js", "index.js", "husky"] {
        assert!(package.join(file).is_file(), "the release lacks {file}");
    }
    package
}

/// Runs the unmodified initializer of the verified Husky `package` in the
/// side worktree with a scratch `package.json`, then checks what it
/// generated: the relative `core.hooksPath`, both executable hook stubs
/// sourcing the dispatcher, and a dispatcher byte-identical to the release's.
fn init_actual_husky(contract: &Contract, package: &Path) {
    let side = contract.fixture.checkout(SIDE);
    fs::write(side.join("package.json"), "{\n  \"name\": \"scratch\"\n}\n").unwrap();
    let node = husky_node();
    let version = command(&node, &side, &contract.fixture.env)
        .arg("--version")
        .output()
        .expect("spawn node");
    assert!(version.status.success(), "{}", stderr(&version));
    let init = command(&node, &side, &contract.fixture.env)
        .args([package.join("bin.js").as_os_str(), OsStr::new("init")])
        .output()
        .expect("spawn husky init");
    assert!(
        init.status.success(),
        "husky init: {}{}",
        String::from_utf8_lossy(&init.stdout),
        stderr(&init)
    );
    assert_eq!(
        contract
            .fixture
            .git_ok(SIDE, ["config", "core.hooksPath"])
            .unwrap(),
        b".husky/_\n"
    );
    let generated = side.join(".husky/_");
    for hook in ["pre-commit", "pre-push"] {
        let stub = generated.join(hook);
        let mode = fs::metadata(&stub)
            .unwrap_or_else(|err| panic!("husky init made no {hook}: {err}"))
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "{hook} is not executable");
        let text = fs::read_to_string(&stub).unwrap();
        assert!(
            text.contains("$(dirname \"$0\")/h"),
            "{hook} does not source the dispatcher: {text}"
        );
    }
    assert_eq!(
        fs::read(generated.join(HUSKY_DISPATCHER)).unwrap(),
        fs::read(package.join("husky")).unwrap(),
        "the generated dispatcher is not the release's"
    );
}

/// HOOK-01, HOOK-02: with a repository-relative `core.hooksPath` of
/// `.husky/_`, as Husky configures it, ordinary commits and pushes started
/// from a linked worktree run both the user's `.husky/pre-commit` and
/// `.husky/pre-push` and the installed wsx guard, and wsx's refusals stay
/// attributable (`assert_ordinary_operations`). The network-free lane uses a
/// fixture dispatch in Husky's shape. When `WSX_PHASE11_HUSKY_DIR` names a
/// provisioned Husky release, the same operations also run through the
/// dispatch its unmodified initializer generates. In each lane a controlled
/// counterexample removes one user dispatch stub and the user's marker
/// disappears while wsx's stays.
#[test]
fn installed_hooks_coexist_with_relative_husky_hooks() {
    let mut lanes = vec![None];
    if let Some(dir) = std::env::var_os("WSX_PHASE11_HUSKY_DIR") {
        lanes.push(Some(PathBuf::from(dir)));
    }
    for lane in lanes {
        let case = if lane.is_some() {
            "actual Husky"
        } else {
            "fixture dispatch"
        };
        let name = if lane.is_some() {
            "husky_actual"
        } else {
            "husky_fixture"
        };
        let mut contract = contract(name);
        let (url, leak) = contract.side_and_scratch();
        let side = contract.fixture.checkout(SIDE);
        match &lane {
            None => {
                write_fixture_husky(&side);
                contract.git(&["config", "core.hooksPath", ".husky/_"]);
            }
            Some(dir) => {
                let package = verified_husky(
                    dir,
                    &contract.fixture.root.join("husky-release"),
                    &contract.fixture.env,
                );
                init_actual_husky(&contract, &package);
            }
        }
        let mut user_log = write_user_markers(
            &side.join(".husky"),
            &contract.fixture.root.join("user-hook.log"),
        );
        let (_bin, mut wsx_log) = contract.put_observing_wsx_on_path();
        contract.install_wsx_hooks();
        assert_eq!(
            contract
                .fixture
                .git_ok(SIDE, ["config", "core.hooksPath"])
                .unwrap(),
            b".husky/_\n",
            "{case}: the installer changed the hooks path"
        );
        wsx_log.take();
        user_log.take();
        assert_ordinary_operations(&contract, (&url, &leak), &mut wsx_log, &mut user_log, case);

        // The counterexample: without the pre-commit stub the user's
        // marker is gone, so its presence above was the dispatch's doing.
        fs::remove_file(side.join(".husky/_/pre-commit")).unwrap();
        contract
            .fixture
            .write(SIDE, b"src/after.txt", b"after\n")
            .unwrap();
        contract
            .fixture
            .git_ok(SIDE, ["add", "--", "src/after.txt"])
            .unwrap();
        let committed = contract.commit_in(SIDE, &["-m", "feat: after"], &[]);
        assert_eq!(
            committed.status.code(),
            Some(0),
            "{case}: {}",
            stderr(&committed)
        );
        assert_eq!(wsx_log.take(), ["wsx pre-commit argc=1"], "{case}");
        assert_eq!(user_log.take(), Vec::<String>::new(), "{case}");
        if lane.is_some() {
            // Preserve the observed marker streams in the actual-runtime
            // result before the scratch fixture removes the log files.
            for log in [&wsx_log, &user_log] {
                println!(
                    "{case} {}:\n{}",
                    log.path.file_name().unwrap().to_string_lossy(),
                    fs::read_to_string(&log.path).unwrap()
                );
            }
        }
    }
}

/// `wsx <args>` in `contract`'s `work` must exit 0.
fn wsx_ok(contract: &Contract, args: &[&str]) {
    let output = contract.wsx(args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        stderr(&output)
    );
}

/// Appends `text` to `contract`'s common config, as a user would edit it.
fn append_common_config(contract: &Contract, text: &str) {
    let path = contract.common_dir().join("config");
    let mut config = fs::read(&path).unwrap();
    config.extend_from_slice(text.as_bytes());
    fs::write(&path, config).unwrap();
}

/// A case whose object's `outcome` must be `outcome`.
fn outcome_case(contract: Contract, exit: i32, also: fn(&Value)) -> JsonCase {
    JsonCase {
        also: Some(also),
        ..JsonCase::new(contract, exit)
    }
}

/// The init cases of the two exhaustive tests, each on an uninitialized
/// no-GSD fixture, whose workspace branch adds `notes/todo.md`: ready with
/// that path declared (exit 0) and not ready with nothing declared (exit 1);
/// not ready (exit 1) with every difference declared but the integration
/// branch unmerged; applied on the holder and the temporary path,
/// keys_missing, keys_completed and already_initialized in both modes
/// (exit 0), including a flagless rerun's unconfirmed keys_missing preview
/// and its accepted keys_completed apply (D-31); and every refusal a
/// black-box fixture can build (exit 1). holder_switched needs no race:
/// `refused_holder_switched`'s post-commit hook resets the holder and
/// detaches its HEAD, so git committed and the refusal carries `committed`
/// true and no commit (WR-12). workspace_moved and workspace_checked_out
/// still need a race, which apply.rs's injection tests build. The unit
/// tests holder_switch_before_commit_refuses and
/// holder_switch_inside_the_window_names_the_branch_committed_to cover
/// holder_switched before and inside D-32's window,
/// holder_switch_after_a_switch_names_no_commit one with no commit, and
/// committing_hook_after_the_commit_names_no_commit a hook_changed_commit
/// refusal with no commit; init::post_commit_switch_still_applies shows end
/// to end that a switch after init's verified commit is applied (CR-04).
fn init_cases(prefix: &str) -> Vec<NamedCase> {
    let uninitialized = |name: &str| {
        contract_with(
            &format!("{prefix}_init_{name}"),
            RepoConfig::no_gsd().uninitialized(),
        )
    };
    vec![
        (
            "ready",
            JsonCase {
                input: CaseInput {
                    args: vec!["--only".into(), "notes".into()],
                    ..CaseInput::default()
                },
                ..outcome_case(uninitialized("ready"), 0, |object| {
                    assert_eq!(object["outcome"], "ready");
                    assert_eq!(object["proposal"], "only notes\n");
                })
            },
        ),
        (
            "not_ready",
            outcome_case(uninitialized("not_ready"), 1, |object| {
                assert_eq!(object["outcome"], "not_ready");
                assert_eq!(object["next"], "wsx init --only notes/todo.md");
            }),
        ),
        (
            "not_ready_unmerged",
            JsonCase {
                input: init_input(&[&INIT_APPLY[1..], &UNMERGED_DECLARED[..]].concat()),
                ..outcome_case(unmerged(uninitialized("not_ready_unmerged")), 1, |object| {
                    assert_eq!(object["mode"], "preview");
                    assert_eq!(object["outcome"], "not_ready");
                    assert_eq!(object["integration_merged"], false);
                    let next = object["next"].as_str().expect("a command");
                    assert!(next.starts_with("git -C /"), "{next}");
                    assert!(
                        next.ends_with("/work merge refs/remotes/origin/develop"),
                        "{next}"
                    );
                })
            },
        ),
        (
            "refused_integration_not_merged",
            JsonCase {
                input: init_input(&[&INIT_APPLY[..], &UNMERGED_DECLARED[..]].concat()),
                ..outcome_case(
                    unmerged(uninitialized("refused_integration_not_merged")),
                    1,
                    |object| {
                        assert_init_refused(object, "integration_not_merged");
                        assert_eq!(object["integration_merged"], false);
                        assert_eq!(object["commit"], Value::Null);
                    },
                )
            },
        ),
        (
            "usage",
            JsonCase {
                input: CaseInput {
                    args: vec![
                        "--workspace".into(),
                        "a".into(),
                        "--workspace".into(),
                        "b".into(),
                    ],
                    ..CaseInput::default()
                },
                kind: Some("usage"),
                ..JsonCase::new(uninitialized("usage"), 2)
            },
        ),
        ("workspace_candidates", {
            let candidates = uninitialized("workspace_candidates");
            candidates.git(&["branch", "workspace/other", "workspace/dev"]);
            JsonCase {
                kind: Some("workspace_candidates"),
                ..JsonCase::new(candidates, 3)
            }
        }),
        ("applied_holder", {
            let holder = uninitialized("applied_holder");
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(holder, 0, assert_init_applied)
            }
        }),
        ("applied_temporary", {
            let temporary = uninitialized("applied_temporary");
            temporary.git(&["switch", "--quiet", "develop"]);
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(temporary, 0, assert_init_applied)
            }
        }),
        (
            "keys_missing",
            JsonCase {
                input: init_input(&INIT_APPLY[1..]),
                ..outcome_case(keys_unset(uninitialized("keys_missing")), 0, |object| {
                    assert_eq!(object["mode"], "preview");
                    assert_eq!(object["outcome"], "keys_missing");
                    assert_eq!(
                        object["next"],
                        "wsx init --apply --push-remote origin --only notes"
                    );
                })
            },
        ),
        (
            "keys_completed",
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(keys_unset(uninitialized("keys_completed")), 0, |object| {
                    assert_eq!(object["mode"], "apply");
                    assert_eq!(object["outcome"], "keys_completed");
                    assert_eq!(object["commit"], Value::Null);
                })
            },
        ),
        ("already_initialized_preview", {
            let initialized = uninitialized("already_initialized_preview");
            wsx_ok(&initialized, &INIT_APPLY_ARGV);
            JsonCase {
                input: init_input(&INIT_APPLY[1..]),
                ..outcome_case(initialized, 0, |object| {
                    assert_eq!(object["mode"], "preview");
                    assert_eq!(object["outcome"], "already_initialized");
                })
            }
        }),
        ("already_initialized_apply", {
            let initialized = uninitialized("already_initialized_apply");
            wsx_ok(&initialized, &INIT_APPLY_ARGV);
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(initialized, 0, |object| {
                    assert_eq!(object["mode"], "apply");
                    assert_eq!(object["outcome"], "already_initialized");
                    assert_eq!(object["commit"], Value::Null);
                })
            }
        }),
        (
            "keys_missing_unconfirmed",
            outcome_case(
                keys_unset(uninitialized("keys_missing_unconfirmed")),
                0,
                |object| {
                    assert_eq!(object["mode"], "preview");
                    assert_eq!(object["outcome"], "keys_missing");
                    assert!(
                        object["unconfirmed_manifest"]["commit"].is_string(),
                        "{object}"
                    );
                    assert_eq!(
                        object["next"],
                        "wsx init --apply --accept-existing-manifest"
                    );
                },
            ),
        ),
        (
            "refused_existing_manifest_unconfirmed",
            JsonCase {
                input: init_input(&["--apply"]),
                ..outcome_case(
                    keys_unset(uninitialized("refused_existing_manifest_unconfirmed")),
                    1,
                    |object| {
                        assert_init_refused(object, "existing_manifest_unconfirmed");
                        assert_eq!(
                            object["refusal"]["commit"],
                            object["unconfirmed_manifest"]["commit"]
                        );
                        assert!(object["refusal"]["commit"].is_string(), "{object}");
                    },
                )
            },
        ),
        (
            "keys_completed_accepted",
            JsonCase {
                input: init_input(&["--apply", "--accept-existing-manifest"]),
                ..outcome_case(
                    keys_unset(uninitialized("keys_completed_accepted")),
                    0,
                    |object| {
                        assert_eq!(object["mode"], "apply");
                        assert_eq!(object["outcome"], "keys_completed");
                        assert_eq!(object["unconfirmed_manifest"], Value::Null);
                    },
                )
            },
        ),
        ("not_ready_manifest_differs", {
            let initialized = uninitialized("not_ready_manifest_differs");
            wsx_ok(&initialized, &INIT_APPLY_ARGV);
            JsonCase {
                input: init_input(&MANIFEST_DIFFERS[1..]),
                ..outcome_case(initialized, 1, |object| {
                    assert_eq!(object["mode"], "preview");
                    assert_eq!(object["outcome"], "not_ready");
                    assert_eq!(object["next"], Value::Null);
                    assert_eq!(
                        object["manifest_difference"],
                        json!({"tip_only": [{"kind": "only", "path": "notes"}],
                            "proposal_only": [{"kind": "only", "path": "scratch"}]})
                    );
                })
            }
        }),
        ("refused_manifest_differs", {
            let initialized = uninitialized("refused_manifest_differs");
            wsx_ok(&initialized, &INIT_APPLY_ARGV);
            JsonCase {
                input: init_input(&MANIFEST_DIFFERS),
                ..outcome_case(initialized, 1, |object| {
                    assert_init_refused(object, "manifest_differs");
                    assert_eq!(object["refusal"]["paths"], json!(["notes", "scratch"]));
                    assert_eq!(object["commit"], Value::Null);
                })
            }
        }),
        (
            "unclassified_paths",
            JsonCase {
                input: init_input(&["--apply"]),
                ..outcome_case(uninitialized("unclassified_paths"), 1, |object| {
                    assert_init_refused(object, "unclassified_paths");
                    assert_eq!(object["refusal"]["paths"], json!(["notes/todo.md"]));
                })
            },
        ),
        (
            "invalid_declaration",
            JsonCase {
                input: init_input(&["--apply", "--only", "notes", "--only", "src"]),
                ..outcome_case(uninitialized("invalid_declaration"), 1, |object| {
                    assert_init_refused(object, "invalid_declaration");
                    assert_eq!(object["invalid"][0]["kind"], "hides_shared_path");
                })
            },
        ),
        ("existing_manifest_invalid", {
            let mut legacy = uninitialized("existing_manifest_invalid");
            legacy
                .fixture
                .write(WORK, b".wsx.conf", b"[sync]\npaths = notes\n")
                .unwrap_or_else(|err| panic!("{err}"));
            legacy
                .fixture
                .commit(WORK, b"chore(ws): legacy copy-sync rules\n")
                .unwrap_or_else(|err| panic!("{err}"));
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(legacy, 1, |object| {
                    assert_init_refused(object, "existing_manifest_invalid");
                    assert_eq!(object["refusal"]["docs"], "docs/legacy-wsx.md");
                })
            }
        }),
        ("config_conflict", {
            let conflict = uninitialized("config_conflict");
            conflict.git(&["config", "--local", "wsx.baseRef", "main"]);
            let mut args = INIT_APPLY.to_vec();
            args.extend(["--base-ref", "develop"]);
            JsonCase {
                input: init_input(&args),
                ..outcome_case(conflict, 1, |object| {
                    assert_init_refused(object, "config_conflict");
                    assert_eq!(object["refusal"]["records"][0]["key"], "wsx.baseref");
                })
            }
        }),
        ("config_locked", {
            let locked = uninitialized("config_locked");
            fs::write(locked.common_dir().join("config.lock"), b"").unwrap();
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(locked, 1, |object| {
                    assert_init_refused(object, "config_locked");
                    assert!(object["refusal"]["lock"].is_string(), "{object}");
                })
            }
        }),
        ("operation_in_progress", {
            let mut merging = uninitialized("operation_in_progress");
            merging.git(&["switch", "--quiet", "-c", "side", "develop"]);
            merging
                .fixture
                .write(WORK, b"notes/todo.md", b"side\n")
                .unwrap_or_else(|err| panic!("{err}"));
            merging
                .fixture
                .commit(WORK, b"side\n")
                .unwrap_or_else(|err| panic!("{err}"));
            merging.git(&["switch", "--quiet", "workspace/dev"]);
            let merge = merging
                .fixture
                .git(WORK, ["merge", "--no-edit", "side"])
                .unwrap_or_else(|err| panic!("{err}"));
            assert!(!merge.status.success(), "the merge stops on its conflict");
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(merging, 1, |object| {
                    assert_init_refused(object, "operation_in_progress");
                })
            }
        }),
        ("worktree_manifest_exists", {
            let present = uninitialized("worktree_manifest_exists");
            fs::write(present.fixture.checkout(WORK).join(".wsx.conf"), b"mine\n").unwrap();
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(present, 1, |object| {
                    assert_init_refused(object, "worktree_manifest_exists");
                })
            }
        }),
        ("commit_failed", {
            let rejecting = uninitialized("commit_failed");
            install_common_hook(&rejecting, "pre-commit", "exit 1\n");
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(rejecting, 1, |object| {
                    assert_init_refused(object, "commit_failed");
                    assert_eq!(object["commit"], Value::Null);
                    assert_eq!(
                        object["refusal"].get("committed"),
                        Some(&Value::Null),
                        "{object}"
                    );
                })
            }
        }),
        ("hook_changed_commit", {
            let rewriting = uninitialized("hook_changed_commit");
            install_common_hook(
                &rewriting,
                "pre-commit",
                "printf 'extra\\n' >> .wsx.conf && git add .wsx.conf\n",
            );
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(rewriting, 1, |object| {
                    assert_init_refused(object, "hook_changed_commit");
                    assert!(object["refusal"]["commit"].is_string(), "{object}");
                    assert_eq!(
                        object["refusal"].get("committed"),
                        Some(&Value::Null),
                        "{object}"
                    );
                })
            }
        }),
        ("refused_holder_switched", {
            let switching = uninitialized("refused_holder_switched");
            install_common_hook(
                &switching,
                "post-commit",
                "git reset -q --hard HEAD~1 && git switch -q --detach\n",
            );
            JsonCase {
                input: init_input(&INIT_APPLY),
                ..outcome_case(switching, 1, |object| {
                    assert_init_refused(object, "holder_switched");
                    assert_eq!(object["refusal"]["commit"], Value::Null, "{object}");
                    assert_eq!(
                        object["refusal"]["committed"],
                        Value::Bool(true),
                        "{object}"
                    );
                    assert_eq!(object["commit"], Value::Null, "{object}");
                })
            }
        }),
    ]
}

/// The init flags that declare the uninitialized fixture's one difference,
/// `notes/todo.md`, with the push remote named: `--apply` first, so
/// `[1..]` is the same preview.
const INIT_APPLY: [&str; 5] = ["--apply", "--push-remote", "origin", "--only", "notes"];

/// `wsx init` with `INIT_APPLY`, as `wsx_ok` takes it.
const INIT_APPLY_ARGV: [&str; 6] = [
    "init",
    "--apply",
    "--push-remote",
    "origin",
    "--only",
    "notes",
];

/// An apply whose declarations (`only scratch`) differ from the manifest
/// `INIT_APPLY` commits (`only notes`, D-29).
const MANIFEST_DIFFERS: [&str; 5] = ["--apply", "--push-remote", "origin", "--only", "scratch"];

/// `args` as a case's input.
fn init_input(args: &[&str]) -> CaseInput {
    CaseInput {
        args: args.iter().map(OsString::from).collect(),
        ..CaseInput::default()
    }
}

/// `contract` after a successful `INIT_APPLY` with two of its keys unset
/// again, as an apply interrupted between its commit and its keys leaves it.
fn keys_unset(contract: Contract) -> Contract {
    wsx_ok(&contract, &INIT_APPLY_ARGV);
    for key in ["wsx.pushRemote", "wsx.baseRemote"] {
        contract.git(&["config", "--local", "--unset", key]);
    }
    contract
}

/// The declaration of the path `unmerged` adds to the integration branch,
/// so every difference is declared and only the merge is missing.
const UNMERGED_DECLARED: [&str; 2] = ["--modified", "src/b.txt"];

/// `contract` with `origin/develop` advanced by `src/b.txt` and fetched, so
/// the workspace branch has not merged the integration branch (CR-01).
fn unmerged(mut contract: Contract) -> Contract {
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/b.txt", b"b\n")?;
            fixture.commit(clone, b"feat: add b\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["fetch", "--quiet", "origin"]);
    contract
}

/// Installs `body` as the hook `name` of `contract`'s common directory.
fn install_common_hook(contract: &Contract, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let hook = contract.common_dir().join("hooks").join(name);
    fs::create_dir_all(hook.parent().expect("a parent")).unwrap();
    fs::write(&hook, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
}

/// An applied init object: the manifest commit published, the next step
/// named.
fn assert_init_applied(object: &Value) {
    assert_eq!(object["mode"], "apply");
    assert_eq!(object["outcome"], "applied");
    assert!(object["commit"].is_string(), "{object}");
    assert_eq!(object["next"], "wsx install-hooks");
}

/// An init object that refused `--apply` with `kind`.
fn assert_init_refused(object: &Value, kind: &str) {
    assert_eq!(object["mode"], "apply", "{object}");
    assert_eq!(object["outcome"], "refused", "{object}");
    assert_eq!(object["refusal"]["kind"], kind, "{object}");
}

/// The pre-commit cases of the two exhaustive tests: allowed on an
/// unprotected branch and on a detached HEAD, refused on a protected branch
/// and for a staged personal path on the integration branch with protection
/// off, an invalid list (exit 4) and a usage error (exit 2).
fn pre_commit_cases(prefix: &str) -> Vec<NamedCase> {
    let allowed = contract(&format!("{prefix}_pre_commit_allowed"));
    let detached = contract(&format!("{prefix}_pre_commit_detached"));
    detached.git(&["checkout", "--quiet", "--detach"]);
    let protected = contract(&format!("{prefix}_pre_commit_protected"));
    protected.git(&[
        "config",
        "--local",
        "wsx.protectedBranches",
        "workspace/dev",
    ]);
    let personal = contract(&format!("{prefix}_pre_commit_personal"));
    personal.protect_literally(&["protectedBranches ="]);
    personal.git(&["switch", "--quiet", "develop"]);
    personal.stage_personal_in(WORK, "schema");
    let invalid = contract(&format!("{prefix}_pre_commit_invalid"));
    append_common_config(&invalid, "[wsx]\n\tprotectedBranches\n");
    let usage = contract(&format!("{prefix}_pre_commit_usage"));
    vec![
        (
            "allowed",
            outcome_case(allowed, 0, |object| {
                assert_eq!(object["outcome"], "allowed");
                assert_eq!(object["branch"], "workspace/dev");
            }),
        ),
        (
            "detached",
            outcome_case(detached, 0, |object| {
                assert_eq!(object["outcome"], "allowed");
                assert_eq!(object["branch"], Value::Null);
            }),
        ),
        (
            "protected_branch",
            outcome_case(protected, 1, |object| {
                assert_eq!(object["outcome"], "protected_branch");
                assert_eq!(object["protected"], true);
            }),
        ),
        (
            "personal_paths",
            outcome_case(personal, 1, |object| {
                assert_eq!(object["outcome"], "personal_paths");
                assert_eq!(object["branch"], "develop");
                assert_eq!(object["protected"], false);
                assert_eq!(object["paths"], json!([".planning/schema.md"]));
            }),
        ),
        (
            "invalid_list",
            JsonCase {
                kind: Some("protected_branches_invalid"),
                ..JsonCase::new(invalid, 4)
            },
        ),
        (
            "usage",
            JsonCase {
                input: CaseInput {
                    args: vec!["extra".into()],
                    ..CaseInput::default()
                },
                kind: Some("usage"),
                ..JsonCase::new(usage, 2)
            },
        ),
    ]
}

/// The install-hooks cases of the two exhaustive tests: each of the four
/// successful outcomes, a conflicting record and a held lock (exit 1), and a
/// usage error (exit 2).
fn install_hooks_cases(prefix: &str) -> Vec<NamedCase> {
    let uninstall = || CaseInput {
        args: vec!["--uninstall".into()],
        ..CaseInput::default()
    };
    let installed = contract(&format!("{prefix}_install_hooks_installed"));
    let already = contract(&format!("{prefix}_install_hooks_already"));
    wsx_ok(&already, &["install-hooks"]);
    let uninstalled = contract(&format!("{prefix}_install_hooks_uninstalled"));
    wsx_ok(&uninstalled, &["install-hooks"]);
    let not_installed = contract(&format!("{prefix}_install_hooks_not_installed"));
    let conflict = contract(&format!("{prefix}_install_hooks_conflict"));
    conflict.git(&[
        "config",
        "--local",
        "hook.wsx-pre-commit.command",
        "my-own-check",
    ]);
    let locked = contract(&format!("{prefix}_install_hooks_locked"));
    fs::write(locked.common_dir().join("config.lock"), b"").unwrap();
    let usage = contract(&format!("{prefix}_install_hooks_usage"));
    vec![
        (
            "installed",
            outcome_case(installed, 0, |object| {
                assert_eq!(object["outcome"], "installed");
            }),
        ),
        (
            "already_installed",
            outcome_case(already, 0, |object| {
                assert_eq!(object["outcome"], "already_installed");
            }),
        ),
        (
            "uninstalled",
            JsonCase {
                input: uninstall(),
                ..outcome_case(uninstalled, 0, |object| {
                    assert_eq!(object["outcome"], "uninstalled");
                })
            },
        ),
        (
            "not_installed",
            JsonCase {
                input: uninstall(),
                ..outcome_case(not_installed, 0, |object| {
                    assert_eq!(object["outcome"], "not_installed");
                })
            },
        ),
        (
            "conflict",
            outcome_case(conflict, 1, |object| {
                assert_eq!(object["refusal"]["kind"], "conflict");
                assert_eq!(
                    object["refusal"]["records"][0]["key"],
                    "hook.wsx-pre-commit.command"
                );
                assert!(!object.to_string().contains("my-own-check"), "{object}");
            }),
        ),
        (
            "locked",
            outcome_case(locked, 1, |object| {
                assert_eq!(object["refusal"]["kind"], "locked");
            }),
        ),
        (
            "usage",
            JsonCase {
                input: CaseInput {
                    args: vec!["--bogus".into()],
                    ..CaseInput::default()
                },
                kind: Some("usage"),
                ..JsonCase::new(usage, 2)
            },
        ),
    ]
}

fn cut_merge(contract: &mut Contract, parents: &[&str]) -> String {
    let args = ["merge", "--quiet", "--no-ff", "--no-edit"];
    contract
        .fixture
        .git_tick(CUT_SOURCE, args.into_iter().chain(parents.iter().copied()))
        .unwrap();
    contract.tip("refs/heads/feature/topic")
}

fn cut_side_branch(contract: &mut Contract, name: &str, path: &[u8]) {
    let relative = format!(".worktrees/{name}");
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        name,
        &relative,
        "workspace/dev",
    ]);
    let checkout = format!("work/{relative}");
    contract
        .fixture
        .write(&checkout, path, b"side change\n")
        .unwrap();
    contract
        .fixture
        .commit(&checkout, b"feat: add side file\n")
        .unwrap();
}

#[test]
fn cut_skips_a_merge_of_the_integration_branch() {
    let mut contract = cut_fixture("cut_integration_merge", true);
    let first = contract.tip("refs/heads/feature/topic");
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/upstream.txt", b"upstream\n")?;
            fixture.commit(clone, b"feat: advance develop\n")
        })
        .unwrap();
    contract.git(&["fetch", "--quiet", "origin"]);
    let merge = cut_merge(&mut contract, &[CUT_UPSTREAM]);
    let last = cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");

    let (object, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(object["skipped_merges"], json!([merge]));
    assert!(diagnostic.contains("skipped 1 merge"), "{diagnostic}");
    let replayed = object["replayed"].as_array().unwrap();
    assert_eq!(
        replayed
            .iter()
            .map(|pair| &pair["source"])
            .collect::<Vec<_>>(),
        vec![&json!(first), &json!(last)]
    );
    assert_eq!(
        contract.git(&["rev-list", "--count", "origin/develop..feature/topic-pr"]),
        b"2\n"
    );
}

#[test]
fn cut_skips_a_merge_of_the_workspace_branch() {
    let mut contract = cut_fixture("cut_workspace_merge", true);
    let first = contract.tip("refs/heads/feature/topic");
    contract
        .fixture
        .write(WORK, b"src/workspace-only.txt", b"workspace edit\n")
        .unwrap();
    contract.git(&["add", "--", "src/workspace-only.txt"]);
    contract
        .fixture
        .git_tick(WORK, ["commit", "--quiet", "-m", "feat: advance workspace"])
        .unwrap();
    let merge = cut_merge(&mut contract, &["workspace/dev"]);
    let last = cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");

    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["skipped_merges"], json!([merge]));
    let replayed = object["replayed"].as_array().unwrap();
    assert_eq!(
        replayed
            .iter()
            .map(|pair| &pair["source"])
            .collect::<Vec<_>>(),
        vec![&json!(first), &json!(last)]
    );
    assert!(
        contract
            .git(&["ls-tree", "feature/topic-pr", "src/workspace-only.txt"])
            .is_empty()
    );
}

#[test]
fn cut_refuses_a_merge_of_another_branch() {
    let mut contract = cut_fixture("cut_topic_merge", true);
    cut_side_branch(&mut contract, "other", b"src/other.txt");
    let merge = cut_merge(&mut contract, &["other"]);

    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "unsupported_merge");
    assert_eq!(object["refusal"]["commit"], merge);
    assert_eq!(object["refusal"]["paths"], json!([]));
    contract.cut_publishes_nothing();
    assert!(!contract.cut_temp_parent().exists());
}

#[test]
fn cut_refuses_an_octopus_merge() {
    let mut contract = cut_fixture("cut_octopus_merge", true);
    cut_side_branch(&mut contract, "other", b"src/other.txt");
    cut_side_branch(&mut contract, "third", b"src/third.txt");
    let merge = cut_merge(&mut contract, &["other", "third"]);
    let parents = contract.cut_git(&["show", "-s", "--format=%P", &merge]);
    assert_eq!(parents.split(|byte| *byte == b' ').count(), 3);

    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "unsupported_merge");
    assert_eq!(object["refusal"]["commit"], merge);
    contract.cut_publishes_nothing();
    assert!(!contract.cut_temp_parent().exists());
}

fn start_integration_merge(contract: &mut Contract) -> Output {
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/a.txt", b"integration edit\n")?;
            fixture.commit(clone, b"feat: edit a upstream\n")
        })
        .unwrap();
    contract.git(&["fetch", "--quiet", "origin"]);
    contract
        .fixture
        .git(
            CUT_SOURCE,
            ["merge", "--quiet", "--no-ff", "--no-commit", CUT_UPSTREAM],
        )
        .unwrap()
}

fn cut_merge_conflict(name: &str, resolved: &[u8]) -> (Contract, String) {
    let mut contract = cut_fixture(name, false);
    contract
        .fixture
        .write(WORK, b"src/a.txt", b"workspace edit\n")
        .unwrap();
    contract.git(&["add", "--", "src/a.txt"]);
    contract
        .fixture
        .git_tick(
            WORK,
            ["commit", "--quiet", "-m", "feat: edit a in workspace"],
        )
        .unwrap();
    contract.cut_git(&["merge", "--quiet", "--ff-only", "workspace/dev"]);
    cut_commit(&mut contract, &[(b"src/b.txt", b"b\n")], b"feat: add b\n");
    let output = start_integration_merge(&mut contract);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        !contract
            .cut_git(&["ls-files", "--unmerged", "--", "src/a.txt"])
            .is_empty()
    );
    let merge = cut_commit(
        &mut contract,
        &[(b"src/a.txt", resolved)],
        b"Merge develop with a conflict",
    );
    (contract, merge)
}

fn assert_own_merge_change(contract: &Contract, merge: &str, path: &str) {
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    let refusal = &object["refusal"];
    assert_eq!(refusal["kind"], "merge_resolution_changes");
    assert_eq!(refusal["commit"], merge);
    assert_eq!(refusal["paths"], json!([path]));
    assert!(
        diagnostic.contains(merge) && diagnostic.contains(path),
        "{diagnostic}"
    );
    contract.cut_publishes_nothing();
    assert!(!contract.cut_temp_parent().exists());
}

#[test]
fn cut_refuses_a_merge_that_changes_a_cleanly_merged_file() {
    let mut contract = cut_fixture("cut_clean_merge_with_own_change", true);
    let output = start_integration_merge(&mut contract);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(contract.cut_git(&["ls-files", "--unmerged"]).is_empty());
    assert_eq!(
        fs::read(contract.fixture.checkout(CUT_SOURCE).join("src/a.txt")).unwrap(),
        b"integration edit\n"
    );
    // Take the first parent's version of a file Git already merged cleanly.
    let merge = cut_commit(
        &mut contract,
        &[(b"src/a.txt", b"a\n")],
        b"Merge develop and revert a",
    );
    assert_own_merge_change(&contract, &merge, "src/a.txt");
}

#[test]
fn cut_skips_a_merge_that_resolved_a_conflict_by_taking_one_side() {
    let (contract, merge) = cut_merge_conflict("cut_merge_one_side", b"workspace edit\n");
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["skipped_merges"], json!([merge]));
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/a.txt"]),
        b"integration edit\n"
    );
}

#[test]
fn cut_refuses_a_merge_that_resolved_a_conflict_with_new_content() {
    let (contract, merge) = cut_merge_conflict("cut_merge_third_value", b"third version\n");
    assert_own_merge_change(&contract, &merge, "src/a.txt");
}

#[test]
fn cut_skips_a_merge_whose_only_own_change_is_personal() {
    let mut contract = cut_fixture("cut_merge_with_personal_note", true);
    let output = start_integration_merge(&mut contract);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let merge = cut_commit(
        &mut contract,
        &[(b".planning/merge-notes.md", b"personal note\n")],
        b"Merge develop with a personal note",
    );
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["skipped_merges"], json!([merge]));
    assert!(
        contract
            .git(&["ls-tree", "feature/topic-pr", ".planning/merge-notes.md"])
            .is_empty()
    );
}

#[test]
fn cut_strips_personal_paths_from_a_mixed_commit() {
    let mut contract = cut_fixture("cut_strip_mixed", false);
    let source = cut_commit(
        &mut contract,
        &[
            (b"src/b.txt", b"b\n"),
            (b".planning/notes.md", b"private\n"),
        ],
        b"feat: add b\n\nCommit body.\n",
    );
    contract.cut(CUT_PR, 0);
    let tree = contract.git(&["ls-tree", "-r", "--name-only", "-z", CUT_PR_REF]);
    assert!(
        !tree
            .split(|byte| *byte == 0)
            .any(|path| path.starts_with(b".planning/")),
        "PR tree has a personal path: {}",
        tree.escape_ascii()
    );
    assert_eq!(
        contract.git(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-only",
            "-z",
            CUT_PR_REF
        ]),
        b"src/b.txt\0"
    );
    let metadata = |id| contract.git(&["log", "-1", "--format=%an%x00%ae%x00%aI%x00%B", id]);
    assert_eq!(metadata(&source), metadata(CUT_PR_REF));
}

const CUT_PERSONAL_NOTE: &str = ".planning/notes.md";
const CUT_SHARED_NOTE: &str = "docs/notes.md";

fn cut_with_workspace_note(name: &str) -> Contract {
    let mut contract = cut_contract(name);
    contract.add_file(CUT_PERSONAL_NOTE.as_bytes());
    add_cut_source(&contract);
    contract
}

fn cut_with_note_on_both_branches(name: &str) -> Contract {
    let mut contract = cut_with_workspace_note(name);
    let content = fs::read(contract.fixture.checkout(WORK).join(CUT_PERSONAL_NOTE)).unwrap();
    // Keep the rename clean against the fetched base so the refusal test
    // detects a leak independently of Git's rename/delete conflict handling.
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, CUT_PERSONAL_NOTE.as_bytes(), &content)?;
            fixture.commit(clone, b"docs: add the base note\n")
        })
        .unwrap();
    contract
}

fn move_file(contract: &mut Contract, checkout: &str, from: &str, to: &str) -> String {
    let path = contract.fixture.checkout(checkout).join(to);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    contract
        .fixture
        .git_ok(checkout, ["mv", "--", from, to])
        .unwrap();
    contract
        .fixture
        .git_tick(checkout, ["commit", "--quiet", "-m", "docs: move notes"])
        .unwrap();
    contract.tip("refs/heads/feature/topic")
}

fn assert_personal_move_refused(contract: &Contract, source: &str, action: &str) {
    let before = contract.cut_local_refs();
    let output = command(
        WSX,
        &contract.fixture.checkout(CUT_SOURCE),
        &contract.fixture.env,
    )
    .args(["cut", "--json", CUT_PR])
    .output()
    .expect("spawn wsx cut");
    let diagnostic = stderr(&output);
    let leaked = output
        .status
        .success()
        .then(|| contract.git(&["show", "feature/topic-pr:docs/notes.md"]));
    assert_eq!(
        output.status.code(),
        Some(1),
        "{diagnostic}\nPR note: {leaked:?}"
    );
    let report = one_object(&output);
    let refusal = &report["refusal"];
    assert_eq!(refusal["kind"], "personal_rename");
    assert_eq!(refusal["commit"], source);
    assert_eq!(
        refusal["renames"],
        json!([{"from": CUT_PERSONAL_NOTE, "to": CUT_SHARED_NOTE}])
    );
    for field in [source, action, CUT_PERSONAL_NOTE, CUT_SHARED_NOTE] {
        assert!(diagnostic.contains(field), "{diagnostic}");
    }
    assert_eq!(contract.cut_local_refs(), before);
    contract.cut_publishes_nothing();
    assert!(!contract.cut_temp_parent().exists());
}

#[test]
fn cut_refuses_a_rename_from_a_personal_path() {
    let mut contract = cut_with_note_on_both_branches("cut_personal_rename");
    let source = move_file(
        &mut contract,
        CUT_SOURCE,
        CUT_PERSONAL_NOTE,
        CUT_SHARED_NOTE,
    );
    assert_personal_move_refused(&contract, &source, "rename");
}

#[test]
fn cut_refuses_a_copy_of_an_unchanged_personal_file() {
    let mut contract = cut_with_workspace_note("cut_personal_copy");
    let content = fs::read(
        contract
            .fixture
            .checkout(CUT_SOURCE)
            .join(CUT_PERSONAL_NOTE),
    )
    .unwrap();
    let source = cut_commit(
        &mut contract,
        &[(CUT_SHARED_NOTE.as_bytes(), &content)],
        b"docs: copy notes\n",
    );
    assert_eq!(
        contract.cut_git(&["diff-tree", "--no-commit-id", "-r", "--name-only", &source]),
        b"docs/notes.md\n"
    );
    assert_personal_move_refused(&contract, &source, "copy");
}

#[test]
fn cut_refuses_a_personal_rename_whatever_diff_config_says() {
    let mut contract = cut_with_note_on_both_branches("cut_personal_rename_diff_config");
    let source = move_file(
        &mut contract,
        CUT_SOURCE,
        CUT_PERSONAL_NOTE,
        CUT_SHARED_NOTE,
    );
    contract.git(&["config", "--local", "diff.renames", "false"]);
    contract.git(&["config", "--local", "diff.external", "false"]);
    assert_personal_move_refused(&contract, &source, "rename");
}

#[test]
fn cut_replays_a_rename_between_shared_paths() {
    let mut contract = cut_fixture("cut_shared_rename", false);
    let source = move_file(&mut contract, CUT_SOURCE, "src/a.txt", "src/z.txt");
    let (report, _) = contract.cut(CUT_PR, 0);
    assert_eq!(report["replayed"][0]["source"], source);
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/z.txt"]),
        b"a\n"
    );
    assert!(
        contract
            .git(&["ls-tree", CUT_PR_REF, "--", "src/a.txt"])
            .is_empty()
    );
}

#[test]
fn cut_drops_a_rename_between_personal_paths() {
    let mut contract = cut_with_workspace_note("cut_personal_to_personal");
    let personal = move_file(
        &mut contract,
        CUT_SOURCE,
        CUT_PERSONAL_NOTE,
        ".planning/moved-notes.md",
    );
    let shared = cut_commit(&mut contract, &[B_FILE], b"feat: add b\n");
    let (report, _) = contract.cut(CUT_PR, 0);
    assert_eq!(report["dropped"], json!([personal]));
    assert_eq!(report["replayed"][0]["source"], shared);
    assert!(
        contract
            .git(&["ls-tree", CUT_PR_REF, "--", ".planning"])
            .is_empty()
    );
}

const CUT_CHANGED_README: &[u8] = b"# Fixture, changed\n";
const CUT_FINAL_README: &[u8] = b"# Fixture, changed twice\n";

fn cut_modified_fixture(name: &str, declare_modified: bool) -> (Contract, [String; 2]) {
    let mut config = cut_repo_config();
    if declare_modified {
        config = config.with_manifest_entry(ManifestKind::Modified, b"README.md");
    }
    let mut contract = contract_with(name, config);
    add_cut_source(&contract);
    let first = cut_commit(
        &mut contract,
        &[(b"README.md", CUT_CHANGED_README), B_FILE],
        b"feat: change readme and add b\n",
    );
    cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let last = cut_commit(
        &mut contract,
        &[(b"README.md", CUT_FINAL_README)],
        b"docs: change readme again\n",
    );
    (contract, [first, last])
}

#[test]
fn cut_lists_changes_to_modified_paths() {
    let (contract, [first, last]) = cut_modified_fixture("cut_modified_paths", true);
    let (report, _) = contract.cut(CUT_PR, 0);
    assert_eq!(
        report["modified_changes"],
        json!([
            {"commit": first, "path": "README.md"},
            {"commit": last, "path": "README.md"}
        ])
    );
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:README.md"]),
        CUT_FINAL_README
    );

    let output = command(
        WSX,
        &contract.fixture.checkout(CUT_SOURCE),
        &contract.fixture.env,
    )
    .args(["cut", "feature/topic-plain-pr"])
    .output()
    .expect("spawn wsx cut");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    let lines: Vec<_> = stdout
        .lines()
        .filter(|line| line.starts_with("wsx cut: modified "))
        .collect();
    assert_eq!(
        lines,
        [
            format!("wsx cut: modified {first} README.md"),
            format!("wsx cut: modified {last} README.md")
        ]
    );
}

#[test]
fn cut_lists_no_modified_change_without_a_modified_line() {
    let (contract, _) = cut_modified_fixture("cut_undeclared_modified_paths", false);
    let (report, _) = contract.cut(CUT_PR, 0);
    assert_eq!(report["modified_changes"], json!([]));
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:README.md"]),
        CUT_FINAL_README
    );
}

const CUT_PRIVATE_FILE: &str = "docs/private/readme.md";

fn cut_with_private_base(name: &str) -> Contract {
    let config = cut_repo_config().with_manifest_entry(ManifestKind::Only, b"docs/private");
    let mut contract = contract_with(name, config);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, CUT_PRIVATE_FILE.as_bytes(), b"base copy\n")?;
            fixture.commit(clone, b"docs: add private readme upstream\n")
        })
        .unwrap();
    contract.git(&["fetch", "--quiet", "origin", "develop"]);
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        "feature/topic",
        ".worktrees/topic",
        CUT_UPSTREAM,
    ]);
    cut_commit(
        &mut contract,
        &[
            (b"src/b.txt", b"b\n"),
            (CUT_PRIVATE_FILE.as_bytes(), b"source copy\n"),
        ],
        b"feat: add b with a private edit\n",
    );
    contract
}

#[test]
fn cut_keeps_a_base_file_at_a_personal_path() {
    let contract = cut_with_private_base("cut_keep_personal_base");
    let base_entry = contract.git(&["ls-tree", CUT_UPSTREAM, "--", CUT_PRIVATE_FILE]);
    assert!(!base_entry.is_empty());
    contract.cut(CUT_PR, 0);
    assert_eq!(
        contract.git(&["ls-tree", CUT_PR_REF, "--", CUT_PRIVATE_FILE]),
        base_entry,
        "the PR tree must retain the base's personal-path entry"
    );
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/b.txt"]),
        b"b\n"
    );
}

#[test]
fn cut_ignores_a_conflict_confined_to_a_personal_path() {
    let mut contract = cut_with_private_base("cut_personal_conflict");
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, CUT_PRIVATE_FILE.as_bytes(), b"integration copy\n")?;
            fixture.commit(clone, b"docs: edit private readme upstream\n")
        })
        .unwrap();
    contract.cut(CUT_PR, 0);
    assert_eq!(
        contract.git(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-only",
            "-z",
            CUT_PR_REF
        ]),
        b"src/b.txt\0"
    );
    assert_eq!(
        contract.tip(&format!("{CUT_PR_REF}:{CUT_PRIVATE_FILE}")),
        contract.tip(&format!("{CUT_UPSTREAM}:{CUT_PRIVATE_FILE}"))
    );
}

#[test]
fn cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path() {
    let config = cut_repo_config().with_manifest_entry(ManifestKind::Shared, b".planningX");
    let mut contract = contract_with("cut_personal_prefix", config);
    add_cut_source(&contract);
    cut_commit(
        &mut contract,
        &[
            (b".planningX/file", b"shared\n"),
            (b".planning/file", b"private\n"),
        ],
        b"feat: add a shared file and a plan\n",
    );
    contract.cut(CUT_PR, 0);
    assert_eq!(
        contract.git(&[
            "diff-tree",
            "--no-commit-id",
            "-r",
            "--name-only",
            "-z",
            CUT_PR_REF
        ]),
        b".planningX/file\0"
    );
}

#[test]
fn cut_replays_two_commits_that_change_the_same_personal_file() {
    let mut contract = cut_fixture("cut_repeated_personal_path", false);
    let first = cut_commit(
        &mut contract,
        &[(b"src/b.txt", b"b\n"), (b".planning/notes.md", b"draft\n")],
        b"feat: add b\n",
    );
    let second = cut_commit(
        &mut contract,
        &[
            (b"src/c.txt", b"c\n"),
            (b".planning/notes.md", b"revised\n"),
        ],
        b"feat: add c\n",
    );
    let (report, _) = contract.cut(CUT_PR, 0);
    let tip = contract.tip(CUT_PR_REF);
    let parent = contract.tip("feature/topic-pr^");
    assert_eq!(
        report["replayed"],
        json!([
            {"source": first, "commit": parent},
            {"source": second, "commit": tip},
        ])
    );
    for (id, path) in [(&parent, b"src/b.txt\0"), (&tip, b"src/c.txt\0")] {
        assert_eq!(
            contract.git(&["diff-tree", "--no-commit-id", "-r", "--name-only", "-z", id]),
            path
        );
    }
}

fn cut_record_lines(contract: &Contract) -> String {
    String::from_utf8(contract.git(&["cat-file", "blob", CUT_RECORD])).unwrap()
}

/// A signer used only inside the fixture, with a bounded wait on the second call.
const CUT_SIGNER: &[u8] = br#"#!/bin/sh
set -eu
cat >/dev/null
printf 'call\n' >> "$WSX_TEST_SIGNER_CALLS"
if [ "$(wc -l < "$WSX_TEST_SIGNER_CALLS")" -eq 2 ]; then
    if [ -n "${WSX_TEST_SIGNER_READY:-}" ]; then
        : > "$WSX_TEST_SIGNER_READY"
        exec sleep 45
    fi
    printf '%s\n' 'fixture signer rejected its second call' >&2
    exit 1
fi
printf '%s\n' '[GNUPG:] SIG_CREATED D 1 10 00 0 fixture' >&2
printf '%s\n' '-----BEGIN PGP SIGNATURE-----' 'fixture' '-----END PGP SIGNATURE-----'
"#;

fn cut_with_second_signer_failure(name: &str) -> (Contract, PathBuf) {
    let mut contract = cut_fixture(name, true);
    cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    cut_commit(&mut contract, &[(b"src/d.txt", b"d\n")], b"feat: add d\n");
    let signer = contract.fixture.root.join("signer");
    fs::write(&signer, CUT_SIGNER).unwrap();
    fs::set_permissions(&signer, fs::Permissions::from_mode(0o755)).unwrap();
    let calls = contract.fixture.root.join("signer-calls");
    contract
        .fixture
        .env
        .push(("WSX_TEST_SIGNER_CALLS".into(), calls.clone().into()));
    contract.git(&["config", "--local", "gpg.format", "openpgp"]);
    contract.git(&["config", "--local", "gpg.program", signer.to_str().unwrap()]);
    contract.git(&["config", "--local", "commit.gpgsign", "true"]);
    (contract, calls)
}

#[test]
fn cut_whose_second_commit_fails_to_sign_exits_6_and_creates_nothing() {
    let (contract, calls) = cut_with_second_signer_failure("cut_signer_fails_second_commit");
    let source = contract.cut_source_state();
    let (object, diagnostic) = contract.cut(CUT_PR, 6);
    assert_eq!(object["error"]["kind"], "git_failed");
    assert!(
        diagnostic.contains("gpg failed to sign the data"),
        "{diagnostic}"
    );
    assert_eq!(fs::read(calls).unwrap(), b"call\ncall\n");
    contract.cut_publishes_nothing();
    assert_eq!(contract.cut_source_state(), source);
}

#[test]
fn cut_without_a_committer_identity_is_a_git_failure() {
    let contract = cut_fixture("cut_committer_identity_missing", true);
    contract.git(&["config", "--local", "user.useConfigOnly", "true"]);
    contract.git(&["config", "--local", "maintenance.auto", "false"]);
    contract.git(&["config", "--local", "gc.auto", "0"]);
    let output = command(
        WSX,
        &contract.fixture.checkout(CUT_SOURCE),
        &contract.fixture.env,
    )
    .args(["cut", "--json", CUT_PR])
    .env("GIT_CONFIG_GLOBAL", "/dev/null")
    .env_remove("GIT_AUTHOR_NAME")
    .env_remove("GIT_AUTHOR_EMAIL")
    .env_remove("GIT_COMMITTER_NAME")
    .env_remove("GIT_COMMITTER_EMAIL")
    .env_remove("EMAIL")
    .output()
    .unwrap();
    let (object, diagnostic) = cut_output(&output, 6);
    assert_eq!(object["error"]["kind"], "git_failed");
    assert!(
        diagnostic.contains("Committer identity unknown"),
        "{diagnostic}"
    );
    contract.cut_publishes_nothing();
}

#[test]
fn cut_whose_cherry_pick_fails_outright_exits_6_with_gits_error() {
    let mut contract = cut_fixture("cut_smudge_fails_pick", true);
    cut_commit(
        &mut contract,
        &[(b"x.flt", b"filtered input\n")],
        b"feat: add x\n",
    );
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b".gitattributes", b"*.flt filter=boom\n")?;
            fixture.commit(clone, b"build: declare filter\n")
        })
        .unwrap();
    contract.git(&["config", "--local", "filter.boom.clean", "cat"]);
    contract.git(&["config", "--local", "filter.boom.smudge", "false"]);
    contract.git(&["config", "--local", "filter.boom.required", "true"]);
    let source = contract.cut_source_state();
    let (object, diagnostic) = contract.cut(CUT_PR, 6);
    assert_eq!(object["error"]["kind"], "git_failed");
    let message = object["error"]["message"].as_str().unwrap();
    assert!(message.contains("git cherry-pick --no-commit"), "{message}");
    let filter_error = "fatal: x.flt: smudge filter boom failed";
    assert!(message.contains(filter_error), "{message}");
    assert!(diagnostic.contains(filter_error), "{diagnostic}");
    contract.cut_publishes_nothing();
    assert_eq!(contract.cut_source_state(), source);
}

struct CutProcess<'a> {
    child: Child,
    cwd: &'a Path,
    env: &'a Env,
}

impl CutProcess<'_> {
    fn signal(&self, signal: &str) -> std::io::Result<ExitStatus> {
        command("kill", self.cwd, self.env)
            .args(["-s", signal, "--", &format!("-{}", self.child.id())])
            .status()
    }
}

impl Drop for CutProcess<'_> {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.signal("KILL");
            let _ = self.child.kill();
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline && matches!(self.child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

#[test]
fn an_interrupted_cut_writes_no_ref_and_the_next_cut_sweeps_its_worktree() {
    let (contract, calls) = cut_with_second_signer_failure("cut_interrupts_second_commit");
    let ready = contract.fixture.root.join("signer-ready");
    let cwd = contract.fixture.checkout(CUT_SOURCE);
    let env = &contract.fixture.env;
    let child = command(WSX, &cwd, env)
        .args(["cut", "--json", CUT_PR])
        .env("WSX_TEST_SIGNER_READY", &ready)
        .process_group(0)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut cut = CutProcess {
        child,
        cwd: &cwd,
        env,
    };

    let wait = Duration::from_secs(30);
    let poll = Duration::from_millis(20);
    let deadline = Instant::now() + wait;
    while !ready.exists() {
        assert!(
            cut.child.try_wait().unwrap().is_none(),
            "cut exited before its second signing call"
        );
        assert!(
            Instant::now() < deadline,
            "cut never reached its second signing call"
        );
        std::thread::sleep(poll);
    }
    assert_eq!(fs::read(calls).unwrap(), b"call\ncall\n");
    assert!(
        cut.child.try_wait().unwrap().is_none(),
        "cut exited before interruption"
    );
    assert!(
        cut.signal("INT").unwrap().success(),
        "signal the cut process group"
    );
    let deadline = Instant::now() + wait;
    let status = loop {
        if let Some(status) = cut.child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "cut did not exit after SIGINT");
        std::thread::sleep(poll);
    };
    assert_eq!(status.signal(), Some(2), "{status}");

    contract.cut_refs_are_absent();
    let paths: Vec<_> = contract
        .cut_temp_parent()
        .read_dir()
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(
        paths.len(),
        2,
        "expected a worktree and its lock: {paths:?}"
    );
    let leftover = paths.iter().find(|path| path.is_dir()).unwrap();
    assert!(contract.lists_worktree(leftover));
    let lock = fs::OpenOptions::new()
        .write(true)
        .open(leftover.with_extension("lock"))
        .unwrap();
    lock.try_lock().expect("the cut owner lock is still held");
    drop(lock);

    contract.git(&["config", "--local", "commit.gpgsign", "false"]);
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["leftovers_removed"], 1);
    assert!(contract.has_ref(CUT_PR_REF));
    assert!(contract.has_ref(CUT_RECORD));
    contract.cut_temp_is_empty();
}

#[test]
fn cut_removes_a_leftover_whose_owner_is_gone() {
    let contract = cut_fixture("cut_removes_leftover", true);
    let leftover = contract.add_cut_leftover();
    let (object, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(object["leftovers_removed"], 1);
    assert!(!contract.lists_worktree(&leftover));
    assert!(!leftover.exists());
    assert!(
        diagnostic
            .lines()
            .any(|line| line == "wsx cut: removed 1 leftover worktree"),
        "{diagnostic}"
    );
}

#[test]
fn cut_removes_a_leftover_whose_directory_is_missing() {
    let contract = cut_fixture("cut_removes_missing_leftover", true);
    let leftover = contract.add_cut_leftover();
    fs::remove_dir_all(&leftover).unwrap();
    assert!(contract.lists_worktree(&leftover));
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["leftovers_removed"], 1);
    assert!(!contract.lists_worktree(&leftover));
}

#[test]
fn a_refused_cut_still_sweeps_leftovers() {
    let contract = cut_fixture("cut_refusal_sweeps", true);
    let leftover = contract.add_cut_leftover();
    contract.git(&["branch", CUT_PR]);
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_exists");
    assert_eq!(object["leftovers_removed"], 1);
    assert!(!contract.lists_worktree(&leftover));
    assert!(!leftover.exists());
    assert!(
        diagnostic
            .lines()
            .any(|line| line == "wsx cut: removed 1 leftover worktree"),
        "{diagnostic}"
    );
    contract.add_cut_leftover();
    let output = command(
        WSX,
        &contract.fixture.checkout(CUT_SOURCE),
        &contract.fixture.env,
    )
    .args(["cut", CUT_PR])
    .output()
    .expect("spawn wsx cut");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(output.stdout, b"wsx cut: removed 1 leftover worktree\n");
}

#[test]
fn cut_leaves_the_users_own_stale_worktree_registered() {
    let contract = cut_fixture("cut_keeps_user_registration", true);
    let leftover = contract.add_cut_leftover();
    let user_tree = contract.fixture.root.join("user-worktree");
    contract.add_detached_worktree(&user_tree);
    fs::remove_dir_all(&user_tree).unwrap();
    assert!(contract.lists_worktree(&user_tree));
    let (object, _) = contract.cut(CUT_PR, 0);
    assert!(contract.lists_worktree(&user_tree));
    assert_eq!(object["leftovers_removed"], 1);
    assert!(!contract.lists_worktree(&leftover));
}

#[test]
fn cut_with_no_leftover_reports_zero() {
    let contract = cut_fixture("cut_has_no_leftovers", true);
    let (object, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(object["leftovers_removed"], 0);
    assert!(!diagnostic.contains("leftover worktree"), "{diagnostic}");
}

#[test]
fn cut_leaves_a_worktree_whose_owner_is_alive() {
    let contract = cut_fixture("cut_keeps_live_worktree", true);
    let live = contract.add_cut_leftover();
    let lock = live.with_extension("lock");
    let owner = fs::File::create_new(&lock).unwrap();
    owner.try_lock().unwrap();

    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["leftovers_removed"], 0);
    assert!(contract.lists_worktree(&live));
    assert!(live.is_dir());
    assert!(lock.is_file());
}

#[test]
fn cut_removes_a_leftover_whose_lock_is_free() {
    let contract = cut_fixture("cut_sweeps_free_lock", true);
    let leftover = contract.add_cut_leftover();
    let lock = leftover.with_extension("lock");
    fs::write(&lock, b"").unwrap();

    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["leftovers_removed"], 1);
    assert!(!contract.lists_worktree(&leftover));
    assert!(!leftover.exists());
    assert!(!lock.exists());
}

#[test]
fn cut_leaves_no_worktree_and_no_lock_file_behind() {
    let success = cut_fixture("cut_success_cleans_lock", true);
    success.cut(CUT_PR, 0);
    success.cut_temp_is_empty();

    let mut refused = cut_fixture("cut_conflict_cleans_lock", true);
    cut_conflict_changes(&mut refused.fixture, CUT_SOURCE);
    let (object, _) = refused.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "unresolved_conflict");
    refused.cut_temp_is_empty();
}

#[test]
fn two_cuts_use_different_worktrees() {
    let (contract, log) = cut_hook_log_fixture("cut_distinct_worktree");
    let live = contract.add_cut_leftover();
    let owner = fs::File::create_new(live.with_extension("lock")).unwrap();
    owner.try_lock().unwrap();
    install_cut_hook(
        &contract.fixture,
        "reference-transaction",
        b"#!/bin/sh\nif [ \"$1\" = prepared ] && grep -q ' refs/heads/feature/topic-pr$'; then\n    git worktree list --porcelain -z > \"$WSX_TEST_HOOK_LOG\"\nfi\n",
    )
    .unwrap();

    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["leftovers_removed"], 0);
    let cut_root = contract.cut_temp_parent();
    let listed = fs::read(log).unwrap();
    let paths: Vec<_> = listed
        .split(|byte| *byte == 0)
        .filter_map(|field| field.strip_prefix(b"worktree "))
        .map(|path| Path::new(OsStr::from_bytes(path)))
        .filter(|path| path.parent() == Some(cut_root.as_path()))
        .collect();
    assert_eq!(paths.len(), 2, "worktrees during publication: {paths:?}");
    assert!(paths.contains(&live.as_path()), "{paths:?}");
    let replay = paths.into_iter().find(|path| *path != live).unwrap();
    let name = replay.file_name().unwrap().to_str().unwrap();
    let (pid, index) = name.split_once('-').unwrap();
    assert!(
        pid.parse::<u32>().is_ok() && index.parse::<u64>().is_ok(),
        "{name}"
    );
    assert!(!contract.lists_worktree(replay));
    assert!(!replay.with_extension("lock").exists());
}

#[test]
fn cut_record_is_a_blob_outside_the_commit_graph() {
    let contract = cut_fixture("cut_record_is_blob", true);
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(contract.git(&["cat-file", "-t", CUT_RECORD]), b"blob\n");
    let visible = contract.git(&["rev-list", "--branches", "--remotes"]);
    let mut visible_ids: Vec<_> = visible.split(|byte| *byte == b'\n').collect();
    visible_ids.sort_unstable();
    for all in [
        contract.git(&["rev-list", "--all"]),
        contract.git(&["log", "--all", "--format=%H"]),
    ] {
        let mut ids: Vec<_> = all.split(|byte| *byte == b'\n').collect();
        ids.sort_unstable();
        assert_eq!(ids, visible_ids);
    }
    contract.git(&["fsck", "--strict"]);

    let reason = b"wsx cut: create the PR branch and its record\n";
    assert_eq!(
        contract.git(&["reflog", "show", "-1", "--format=%gs", CUT_PR_REF]),
        reason
    );
    let record_at_zero = contract.git(&["rev-parse", &format!("{CUT_RECORD}@{{0}}")]);
    assert_eq!(
        record_at_zero.trim_ascii_end(),
        object["record"].as_str().unwrap().as_bytes()
    );
    let log_path = contract.git(&["rev-parse", "--git-path", &format!("logs/{CUT_RECORD}")]);
    let log = fs::read(
        contract
            .fixture
            .checkout(WORK)
            .join(OsStr::from_bytes(log_path.trim_ascii_end())),
    )
    .unwrap();
    assert_eq!(
        log.split(|byte| *byte == b'\t').next_back(),
        Some(reason.as_slice())
    );
}

#[test]
fn cut_replaces_a_stale_record_of_the_same_name() {
    let contract = cut_fixture("cut_replace_stale_record", true);
    let old = write_cut_record(&contract.fixture, CUT_RECORD, b"old cut record\n").unwrap();
    let (object, _) = contract.cut(CUT_PR, 0);
    let new = contract.tip(CUT_RECORD);
    assert_ne!(new, old);
    assert_eq!(object["record"], new);
    assert_eq!(object["stale_records_removed"], json!([CUT_RECORD]));
}

#[test]
fn cut_deletes_a_stale_record_nested_below_the_name() {
    let contract = cut_fixture("cut_remove_stale_child", true);
    write_cut_record(&contract.fixture, CUT_RECORD_CHILD, b"old cut record\n").unwrap();
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["stale_records_removed"], json!([CUT_RECORD_CHILD]));
    assert!(!contract.has_ref(CUT_RECORD_CHILD));
    assert_eq!(object["record"], contract.tip(CUT_RECORD));
}

#[test]
fn cut_deletes_a_stale_record_the_name_nests_below() {
    let contract = cut_fixture("cut_remove_stale_parent", true);
    let parent = "refs/wsx/cut/feature";
    write_cut_record(&contract.fixture, parent, b"old cut record\n").unwrap();
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["stale_records_removed"], json!([parent]));
    assert!(!contract.has_ref(parent));
    assert_eq!(object["record"], contract.tip(CUT_RECORD));
}

#[test]
fn cut_leaves_unrelated_and_live_records_alone() {
    let contract = cut_fixture("cut_keep_other_records", true);
    let unrelated = "refs/wsx/cut/other/x";
    let live = "refs/wsx/cut/live";
    contract.git(&["branch", "live"]);
    let unrelated_id =
        write_cut_record(&contract.fixture, unrelated, b"unrelated cut record\n").unwrap();
    let live_id = write_cut_record(&contract.fixture, live, b"live cut record\n").unwrap();
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["stale_records_removed"], json!([]));
    assert_eq!(contract.tip(unrelated), unrelated_id);
    assert_eq!(contract.tip(live), live_id);
}

#[test]
fn a_refused_cut_leaves_a_stale_record_in_place() {
    let mut contract = cut_fixture("cut_refusal_keep_stale", true);
    cut_conflict_changes(&mut contract.fixture, CUT_SOURCE);
    let old = write_cut_record(&contract.fixture, CUT_RECORD, b"old cut record\n").unwrap();
    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "unresolved_conflict");
    assert_eq!(object["stale_records_removed"], json!([]));
    assert_eq!(contract.tip(CUT_RECORD), old);
    assert!(!contract.has_ref(CUT_PR_REF));
    contract.cut_temp_is_empty();
}

#[test]
fn cut_whose_publish_is_rejected_has_removed_only_the_stale_record() {
    let contract = cut_fixture("cut_rejected_publish", true);
    let other_refs = contract.cut_local_refs();
    write_cut_record(&contract.fixture, CUT_RECORD, b"old cut record\n").unwrap();
    install_cut_hook(
        &contract.fixture,
        "reference-transaction",
        br#"#!/bin/sh
if [ "$1" = prepared ] && awk '
    $3 == "refs/heads/feature/topic-pr" && $2 ~ /[1-9a-f]/ { reject = 1 }
    END { exit !reject }
'; then
    exit 1
fi
"#,
    )
    .unwrap();
    let (object, diagnostic) = contract.cut(CUT_PR, 6);
    assert_eq!(object["error"]["kind"], "git_failed");
    assert!(diagnostic.contains("hook"), "{diagnostic}");
    assert_eq!(contract.cut_local_refs(), other_refs);
    contract.cut_publishes_nothing();
}

const CUT_WITHOUT_ACK: &str = r#"while IFS= read -r line; do
    case "$line" in
        'create refs/heads/feature/topic-pr '*)
            case "${CUT_TEST_BRANCH:-}" in
                symbolic)
                    printf '%s\n' "create refs/heads/ack-target ${line##* }"
                    line='symref-create refs/heads/feature/topic-pr refs/heads/ack-target' ;;
                ?*) line="create refs/heads/feature/topic-pr $CUT_TEST_BRANCH" ;;
            esac ;;
        'update refs/heads/feature/topic-pr '*)
            if [ -n "${CUT_TEST_BRANCH:-}" ]; then
                line="update refs/heads/feature/topic-pr $CUT_TEST_BRANCH ${line##* }"
            fi ;;
        'create refs/wsx/cut/feature/topic-pr '*)
            if [ -n "${CUT_TEST_OTHER_RECORD:-}" ]; then
                line="create refs/wsx/cut/feature/topic-pr $CUT_TEST_OTHER_RECORD"
            fi ;;
    esac
    printf '%s\n' "$line"
    [ "$line" != commit ] || break
done | "$REAL_GIT" "$@" | while IFS= read -r line; do
    if [ "$line" = "commit: ok" ]; then
        printf '%s\n' 'fixture discarded commit acknowledgment' >&2
    else
        printf '%s\n' "$line"
    fi
done
exit 0"#;

#[test]
fn cut_repair_recovers_a_missing_publication_acknowledgment() {
    let contract = cut_fixture("cut_missing_publish_ack", true);
    let input = contract.git_wrapper(
        "wsx cut: create the PR branch and its record",
        CUT_WITHOUT_ACK,
    );
    let (object, _) = contract.cut_wrapped(&input, &[], 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["pr_tip"], contract.tip(CUT_PR_REF));
    assert_eq!(object["record"], contract.tip(CUT_RECORD));
    contract.cut_temp_is_empty();
}

#[test]
fn cut_repair_requires_the_expected_record_even_when_the_branch_tip_matches() {
    let contract = cut_fixture("cut_mismatched_publish_record", true);
    let other = write_cut_record(
        &contract.fixture,
        "refs/wsx/cut/unrelated",
        b"other record\n",
    )
    .unwrap();
    let mut input = contract.git_wrapper(
        "wsx cut: create the PR branch and its record",
        CUT_WITHOUT_ACK,
    );
    input
        .env
        .push(("CUT_TEST_OTHER_RECORD".into(), other.clone().into()));
    let (object, _) = contract.cut_wrapped(&input, &[], 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_exists");
    assert_eq!(contract.tip(CUT_RECORD), other);
    assert!(contract.has_ref(CUT_PR_REF));
    contract.cut_temp_is_empty();
}

#[test]
fn cut_repair_refuses_a_different_branch_tip_after_losing_the_acknowledgment() {
    let contract = cut_fixture("cut_mismatched_publish_tip", true);
    let other = contract.tip("HEAD");
    let mut input = contract.git_wrapper(
        "wsx cut: create the PR branch and its record",
        CUT_WITHOUT_ACK,
    );
    input
        .env
        .push(("CUT_TEST_BRANCH".into(), other.clone().into()));
    let (object, diagnostic) = contract.cut_wrapped(&input, &[], 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_exists");
    assert!(
        diagnostic.contains("appeared while the cut ran"),
        "{diagnostic}"
    );
    assert_eq!(contract.tip(CUT_PR_REF), other);
    assert!(contract.has_ref(CUT_RECORD));
    contract.cut_temp_is_empty();
}

#[test]
fn cut_repair_refuses_a_symbolic_branch_after_losing_the_acknowledgment() {
    let contract = cut_fixture("cut_symbolic_publish_branch", true);
    let mut input = contract.git_wrapper(
        "wsx cut: create the PR branch and its record",
        CUT_WITHOUT_ACK,
    );
    input
        .env
        .push(("CUT_TEST_BRANCH".into(), "symbolic".into()));
    let (object, diagnostic) = contract.cut_wrapped(&input, &[], 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_exists");
    assert!(
        diagnostic.contains("appeared while the cut ran"),
        "{diagnostic}"
    );
    assert_eq!(
        contract.git(&["symbolic-ref", CUT_PR_REF]).trim_ascii_end(),
        b"refs/heads/ack-target"
    );
    assert!(contract.has_ref(CUT_RECORD));
    contract.cut_temp_is_empty();
}

/// A lost acknowledgment of a replace is recovered by reading both refs:
/// both at their new values is success.
#[test]
fn cut_repair_recovers_a_lost_acknowledgment_of_a_replace() {
    let mut contract = cut_fixture("cut_missing_replace_ack", true);
    contract.cut(CUT_PR, 0);
    cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let input = contract.git_wrapper(
        "wsx cut: replace the PR branch and its record",
        CUT_WITHOUT_ACK,
    );
    let (object, _) = contract.cut_wrapped(&input, &[], 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["pr_tip"], contract.tip(CUT_PR_REF));
    assert_eq!(object["record"], contract.tip(CUT_RECORD));
    contract.cut_temp_is_empty();
}

/// A replace whose acknowledgment was lost and whose PR branch is not at
/// the new tip changed while the cut ran.
#[test]
fn cut_repair_refuses_a_replace_that_lost_its_acknowledgment_and_moved() {
    let mut contract = cut_fixture("cut_moved_replace_ack", true);
    contract.cut(CUT_PR, 0);
    cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let other = contract.tip("HEAD");
    let mut input = contract.git_wrapper(
        "wsx cut: replace the PR branch and its record",
        CUT_WITHOUT_ACK,
    );
    input
        .env
        .push(("CUT_TEST_BRANCH".into(), other.clone().into()));
    let (object, diagnostic) = contract.cut_wrapped(&input, &[], 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_exists");
    assert_eq!(object["refusal"]["existing"], "changed_during_cut");
    assert!(
        diagnostic.contains("changed while the cut ran"),
        "{diagnostic}"
    );
    assert_eq!(contract.tip(CUT_PR_REF), other);
    contract.cut_temp_is_empty();
}

#[test]
fn cut_repair_reports_success_despite_failed_cleanup() {
    let contract = cut_fixture("cut_cleanup_fails_after_publish", true);
    let input = contract.git_wrapper(
        "worktree remove",
        "printf '%s\\n' 'fixture denied removal' >&2; exit 61",
    );
    let (object, diagnostic) = contract.cut_wrapped(&input, &[], 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["pr_tip"], contract.tip(CUT_PR_REF));
    assert_eq!(object["record"], contract.tip(CUT_RECORD));
    assert!(
        diagnostic.contains("fixture denied removal"),
        "{diagnostic}"
    );
    // The second run replaces its own recorded result of the unchanged
    // source (D-01) and sweeps the first run's leftover worktree.
    let (next, _) = contract.cut(CUT_PR, 0);
    assert_eq!(next["outcome"], "cut");
    assert_eq!(next["leftovers_removed"], 1);
    assert_eq!(next["replaced_tip"], object["pr_tip"]);
    contract.cut_temp_is_empty();
}

#[test]
fn cut_repair_keeps_a_name_blocking_record_that_becomes_live() {
    let contract = cut_fixture("cut_live_during_stale_delete", true);
    let old = write_cut_record(&contract.fixture, CUT_RECORD_CHILD, b"old cut record\n").unwrap();
    let input = contract.git_wrapper(
        "wsx cut: remove a stale record",
        r#""$REAL_GIT" update-ref refs/heads/feature/topic-pr/old HEAD || exit 62"#,
    );
    let (object, _) = contract.cut_wrapped(&input, &[], 6);
    assert_eq!(object["error"]["kind"], "git_failed");
    assert_eq!(contract.tip(CUT_RECORD_CHILD), old);
    assert!(contract.has_ref("refs/heads/feature/topic-pr/old"));
    assert!(!contract.has_ref(CUT_PR_REF));
    assert!(!contract.has_ref(CUT_RECORD));
}

fn cut_with_empty_message(name: &str, config: RepoConfig) -> (Contract, String, String) {
    let mut contract = contract_with(name, config);
    add_cut_source(&contract);
    contract
        .fixture
        .write(CUT_SOURCE, b"empty-message.txt", b"content\n")
        .unwrap();
    contract.cut_git(&["add", "--", "empty-message.txt"]);
    contract
        .fixture
        .git_tick(
            CUT_SOURCE,
            ["commit", "-q", "--allow-empty-message", "-m", ""],
        )
        .unwrap();
    let empty = contract.tip("refs/heads/feature/topic");
    assert!(raw_cut_message(&contract, &empty).is_empty());
    let scoped = cut_commit(&mut contract, &[B_FILE], b"feat(repair-01): add b\n");
    (contract, empty, scoped)
}

#[test]
fn cut_repair_scoped_history_walks_past_an_empty_message() {
    // The empty-message commit the scope leaves out is personal, so fidelity
    // check 1 (PRCUT-05) has nothing to account for.
    let config = cut_repo_config().with_manifest_entry(ManifestKind::Only, b"empty-message.txt");
    let (contract, _, scoped) = cut_with_empty_message("cut_scope_past_empty_message", config);
    let (object, _) = contract.cut_with_args(&["--scope", "repair", CUT_PR], 0);
    assert_eq!(object["replayed"].as_array().unwrap().len(), 1);
    assert_eq!(object["replayed"][0]["source"], scoped);
    assert!(
        !contract
            .git(&["ls-tree", CUT_PR_REF, "src/b.txt"])
            .is_empty()
    );
    assert!(
        contract
            .git(&["ls-tree", CUT_PR_REF, "empty-message.txt"])
            .is_empty()
    );
}

#[test]
fn cut_repair_replays_a_file_change_with_an_empty_message() {
    let config = cut_repo_config().with_manifest_entry(ManifestKind::Shared, b"empty-message.txt");
    let (contract, empty, scoped) = cut_with_empty_message("cut_replay_empty_message", config);
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["replayed"][0]["source"], empty);
    assert_eq!(object["replayed"][1]["source"], scoped);
    let replayed = object["replayed"][0]["commit"].as_str().unwrap();
    assert!(raw_cut_message(&contract, replayed).is_empty());
    assert_eq!(
        contract.git(&["show", &format!("{replayed}:empty-message.txt")]),
        b"content\n"
    );
}

fn assert_safe_cut_git_diagnostic(conflict: bool) {
    let mut contract = cut_fixture(
        if conflict {
            "cut_conflict_control_bytes"
        } else {
            "cut_git_error_control_bytes"
        },
        true,
    );
    if conflict {
        cut_conflict_changes(&mut contract.fixture, CUT_SOURCE);
    }
    let injected = r"printf 'fixture first\033\r\007\177\302\233\nfixture second\n' >&2";
    let script = if conflict {
        injected.to_owned()
    } else {
        format!("{injected}; exit 65")
    };
    let input = contract.git_wrapper("cherry-pick --no-commit", &script);
    let (object, diagnostic) = contract.cut_wrapped(&input, &[], if conflict { 1 } else { 6 });
    if conflict {
        assert_eq!(object["refusal"]["kind"], "unresolved_conflict");
        assert!(
            diagnostic.contains("  error: could not apply"),
            "{diagnostic:?}"
        );
    } else {
        assert_eq!(object["error"]["kind"], "git_failed");
    }
    assert!(diagnostic.contains("fixture first"), "{diagnostic:?}");
    assert!(
        diagnostic
            .lines()
            .any(|line| line.trim_start() == "fixture second"),
        "{diagnostic:?}"
    );
    assert!(
        diagnostic.chars().all(|ch| ch == '\n' || !ch.is_control()),
        "{diagnostic:?}"
    );
    contract.cut_publishes_nothing();
}

#[test]
fn cut_repair_escapes_control_characters_in_conflict_diagnostics() {
    assert_safe_cut_git_diagnostic(true);
}

#[test]
fn cut_repair_escapes_control_characters_in_generic_git_diagnostics() {
    assert_safe_cut_git_diagnostic(false);
}

#[test]
fn cut_repair_refuses_preexisting_upstream_config_without_editing_it() {
    let contract = cut_fixture("cut_preconfigured_upstream", true);
    let merge = format!("branch.{CUT_PR}.merge");
    let remote = format!("branch.{CUT_PR}.remote");
    contract.git(&["config", "--local", &remote, "origin"]);
    contract.git(&["config", "--local", &merge, "refs/heads/develop"]);
    let config = contract.common_git_dir().join("config");
    let original = fs::read(&config).unwrap();
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_blocked");
    assert!(diagnostic.contains("upstream"), "{diagnostic}");
    assert_eq!(fs::read(&config).unwrap(), original);
    assert!(!contract.has_ref(CUT_PR_REF));
    assert!(!contract.has_ref(CUT_RECORD));

    contract.git(&["config", "--local", "--unset", &merge]);
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(
        contract.git(&["for-each-ref", "--format=%(upstream)", CUT_PR_REF]),
        b"\n"
    );
    assert_eq!(
        contract.git(&["config", "--local", "--get", &remote]),
        b"origin\n"
    );
}

fn add_already_applied_change(
    contract: &mut Contract,
    path: &'static [u8],
    content: &'static [u8],
) -> String {
    let source = cut_commit(
        contract,
        &[(path, content)],
        b"feat: source shared change\n",
    );
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, path, content)?;
            fixture.commit(clone, b"feat: integration shared change\n")
        })
        .unwrap();
    source
}

#[test]
fn cut_drops_a_personal_only_commit() {
    let mut contract = cut_fixture("cut_drop_personal", false);
    let personal = cut_commit(
        &mut contract,
        &[(b".planning/plan.md", b"private\n")],
        b"docs: add plan\n",
    );
    let shared = cut_commit(&mut contract, &[B_FILE], b"feat: add b\n");
    let (report, diagnostic) = contract.cut(CUT_PR, 0);
    let tip = contract.tip(CUT_PR_REF);
    assert_eq!(report["dropped"], json!([personal]));
    assert_eq!(report["already_applied"], json!([]));
    assert_eq!(
        report["replayed"],
        json!([{"source": shared, "commit": tip}])
    );
    assert!(
        cut_record_lines(&contract).ends_with(&format!("drop {personal}\npick {shared} {tip}\n"))
    );
    assert!(diagnostic.contains(&format!("dropped {personal}")));
    assert!(diagnostic.contains("docs: add plan"));
}

#[test]
fn cut_drops_a_commit_that_changes_no_path() {
    let mut contract = cut_fixture("cut_drop_empty", false);
    let first = cut_commit(&mut contract, &[B_FILE], b"feat: add b\n");
    contract
        .fixture
        .git_tick(
            CUT_SOURCE,
            ["commit", "--quiet", "--allow-empty", "-m", "chore: empty"],
        )
        .unwrap();
    let empty = contract.tip("refs/heads/feature/topic");
    let last = cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let (report, _) = contract.cut(CUT_PR, 0);
    let tip = contract.tip(CUT_PR_REF);
    let parent = contract.tip("feature/topic-pr^");
    assert_eq!(report["dropped"], json!([empty]));
    assert_eq!(
        report["replayed"],
        json!([
            {"source": first, "commit": parent},
            {"source": last, "commit": tip},
        ])
    );
    assert!(cut_record_lines(&contract).ends_with(&format!(
        "pick {first} {parent}\ndrop {empty}\npick {last} {tip}\n"
    )));
}

#[test]
fn cut_lists_a_commit_already_on_the_base_as_applied() {
    let mut contract = cut_fixture("cut_skip_applied", false);
    let applied = add_already_applied_change(&mut contract, B_FILE.0, B_FILE.1);
    let shared = cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let (report, diagnostic) = contract.cut(CUT_PR, 0);
    let tip = contract.tip(CUT_PR_REF);
    assert_eq!(report["already_applied"], json!([applied]));
    assert_eq!(report["dropped"], json!([]));
    assert_eq!(
        report["replayed"],
        json!([{"source": shared, "commit": tip}])
    );
    assert_eq!(
        contract.tip("feature/topic-pr^"),
        contract.tip(CUT_UPSTREAM)
    );
    assert!(
        cut_record_lines(&contract).ends_with(&format!("applied {applied}\npick {shared} {tip}\n"))
    );
    assert!(diagnostic.contains(&format!("already applied {applied}")));
    assert!(diagnostic.contains("feat: source shared change"));
}

#[test]
fn cut_refuses_when_every_commit_is_dropped_or_applied() {
    let mut contract = cut_fixture("cut_accounted_for", false);
    cut_commit(
        &mut contract,
        &[(b".planning/plan.md", b"private\n")],
        b"docs: add plan\n",
    );
    add_already_applied_change(&mut contract, B_FILE.0, B_FILE.1);
    let (report, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(report["refusal"]["kind"], "nothing_to_replay");
    let message = report["refusal"]["message"].as_str().unwrap();
    assert!(
        message.contains("1 dropped, 1 already applied"),
        "{message}"
    );
    assert!(diagnostic.contains(message));
    assert_eq!(report["replayed"], json!([]));
    assert_eq!(report["dropped"], json!([]));
    assert_eq!(report["already_applied"], json!([]));
    contract.cut_publishes_nothing();
}

#[test]
fn cut_refuses_an_all_personal_range_before_creating_a_worktree() {
    let mut contract = cut_fixture("cut_all_personal", false);
    cut_commit(
        &mut contract,
        &[(b".planning/plan.md", b"private\n")],
        b"docs: add plan\n",
    );
    let (report, _) = contract.cut(CUT_PR, 1);
    assert_eq!(report["refusal"]["kind"], "nothing_to_replay");
    assert_eq!(
        report["refusal"]["message"],
        "nothing to replay (1 dropped, 0 already applied)"
    );
    assert!(!contract.common_git_dir().join("wsx/cut").exists());
    contract.cut_publishes_nothing();
}

#[test]
fn cut_lists_commits_in_replay_order() {
    let mut contract = cut_fixture("cut_replay_order", false);
    let first = cut_commit(
        &mut contract,
        &[(b"src/a.txt", b"a2\n")],
        b"feat: change a\n",
    );
    let second = cut_commit(&mut contract, &[B_FILE], b"feat: add b\n");
    let third = cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let (report, _) = contract.cut(CUT_PR, 0);
    let tip = contract.tip(CUT_PR_REF);
    let middle_tip = contract.tip("feature/topic-pr^");
    let first_tip = contract.tip("feature/topic-pr^^");
    assert_eq!(
        report["replayed"],
        json!([
            {"source": first, "commit": first_tip},
            {"source": second, "commit": middle_tip},
            {"source": third, "commit": tip},
        ])
    );
    let range = format!("{CUT_UPSTREAM}..{CUT_PR_REF}");
    assert_eq!(
        contract.git(&["log", "--reverse", "--first-parent", "--format=%s", &range]),
        b"feat: change a\nfeat: add b\nfeat: add c\n"
    );
}

#[test]
fn cut_with_scope_replays_only_commits_of_that_scope() {
    let mut contract = cut_fixture("cut_literal_scope", false);
    let first = cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    // The commits the scope leaves out change only personal paths, so
    // fidelity check 1 (PRCUT-05) has nothing to account for.
    cut_commit(
        &mut contract,
        &[(b".planning/unscoped", b"unscoped\n")],
        b"fix: unscoped code\n",
    );
    let middle = cut_commit(
        &mut contract,
        &[(b"src/c.txt", b"c\n")],
        b"feat(7-02): add c\n",
    );
    cut_commit(
        &mut contract,
        &[(b".planning/other", b"other\n")],
        b"docs(70): other\n",
    );
    cut_commit(
        &mut contract,
        &[(b".planning/padded", b"padded\n")],
        b"feat(07): padded\n",
    );
    cut_commit(
        &mut contract,
        &[(b".planning/word", b"word\n")],
        b"feat(phase-7): word\n",
    );
    let last = cut_commit(
        &mut contract,
        &[(b"src/breaking", b"x\n")],
        b"fix(7)!: breaking\n",
    );
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);

    let (report, _) = contract.cut_with_args(&["--scope", "7", CUT_PR], 0);
    let tip = contract.tip(CUT_PR_REF);
    assert_eq!(report["scope"], "7");
    // A non-matching commit the scope wrongly took would be a drop.
    assert_eq!(report["dropped"], json!([]));
    assert_eq!(
        report["replayed"],
        json!([
            {"source": first, "commit": contract.tip("feature/topic-pr^^")},
            {"source": middle, "commit": contract.tip("feature/topic-pr^")},
            {"source": last, "commit": tip},
        ])
    );
    let range = format!("{CUT_UPSTREAM}..{CUT_PR_REF}");
    assert_eq!(
        contract.git(&["log", "--reverse", "--first-parent", "--format=%s", &range]),
        b"feat(7): add b\nfeat(7-02): add c\nfix(7)!: breaking\n"
    );
    let record = cut_record_lines(&contract);
    assert!(
        record.contains(&format!(
            "base {}\nscope 7\npick {first} ",
            contract.tip(CUT_UPSTREAM)
        )),
        "{record}"
    );
}

/// Fidelity check 1 (PRCUT-05, D-05): a scoped cut that would leave out
/// `fix: unscoped code`, whose change is not on the fetched base, refuses
/// with `incomplete_cut` naming that commit, after the fetch and with
/// nothing published.
#[test]
fn cut_json_names_each_incomplete_commit() {
    let mut contract = cut_fixture("cut_incomplete_commits", false);
    cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    let unscoped = cut_commit(
        &mut contract,
        &[(b"src/c.txt", b"c\n")],
        b"fix: unscoped code\n",
    );
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);

    let (report, _) = contract.cut_with_args(&["--scope", "7", CUT_PR], 1);
    assert_eq!(report["fetched"], true);
    let refusal = &report["refusal"];
    assert_eq!(refusal["kind"], "incomplete_cut");
    assert_eq!(refusal["commits"], json!([unscoped]));
    let message = refusal["message"].as_str().unwrap();
    assert!(
        message.contains(&format!("{unscoped} fix: unscoped code")),
        "{message}"
    );
    contract.cut_publishes_nothing();
}

/// D-06: with `--allow-incomplete REASON`, the scoped cut that
/// `cut_json_names_each_incomplete_commit` refuses publishes instead,
/// lists the gap in `left_out` with the reason in `incomplete_reason`, and
/// prints the reason beside the left-out commit on stderr.
#[test]
fn cut_allow_incomplete_reports_the_reason_beside_each_left_out_commit() {
    let mut contract = cut_fixture("cut_allow_incomplete_reason", false);
    cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    let unscoped = cut_commit(
        &mut contract,
        &[(b"src/c.txt", b"c\n")],
        b"fix: unscoped code\n",
    );
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);

    let (report, diagnostic) = contract.cut_with_args(
        &[
            "--scope",
            "7",
            "--allow-incomplete",
            "fix ships separately",
            CUT_PR,
        ],
        0,
    );
    assert_eq!(report["outcome"], "cut");
    assert_eq!(report["left_out"], json!([unscoped]));
    assert_eq!(report["incomplete_reason"], "fix ships separately");
    assert!(
        diagnostic.lines().any(|line| line
            == format!("wsx cut: left out {unscoped} fix: unscoped code: fix ships separately")),
        "{diagnostic}"
    );
}

/// The cut record accounts for every source commit since the fork that
/// changes a non-personal path (the assumption-delta invariant): the scoped
/// `feat` as a pick, the scoped personal-only `docs` commit as a drop, and
/// the unscoped commit identical to one already on `origin/develop` as
/// landed, each exactly once and in that order; the unscoped personal-only
/// commit has nothing to account for and is not named.
#[test]
fn cut_record_accounts_for_every_source_commit_since_the_fork() {
    assert_cut_record_accounts("cut_record_accounts", false);
    // D-06: with `--allow-incomplete`, an unscoped commit whose change is
    // not on the base is accounted for once, as left-out, after the
    // selected entries and before the landed one.
    assert_cut_record_accounts("cut_record_accounts_left_out", true);
}

/// `cut_record_accounts_for_every_source_commit_since_the_fork` in fixture
/// `name`, with an unlanded `fix: unlanded` commit and `--allow-incomplete`
/// when `left_out` is set.
fn assert_cut_record_accounts(name: &str, left_out: bool) {
    let mut contract = cut_fixture(name, false);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/e.txt", b"e\n")?;
            fixture.commit(clone, b"fix: landed\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    let landed = cut_commit(&mut contract, &[(b"src/e.txt", b"e\n")], b"fix: landed\n");
    let feat = cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    let unlanded =
        left_out.then(|| cut_commit(&mut contract, &[(b"src/f.txt", b"f\n")], b"fix: unlanded\n"));
    let docs = cut_commit(
        &mut contract,
        &[(b".planning/notes.md", b"notes\n")],
        b"docs(7): notes\n",
    );
    let personal = cut_commit(
        &mut contract,
        &[(b".planning/scratch.md", b"scratch\n")],
        b"chore: personal scratch\n",
    );
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);

    let mut args = vec!["--scope", "7"];
    if left_out {
        args.extend(["--allow-incomplete", "f ships later"]);
    }
    args.push(CUT_PR);
    let (report, _) = contract.cut_with_args(&args, 0);
    assert_eq!(report["landed"], json!([landed]));
    assert_eq!(
        report["left_out"],
        json!(unlanded.iter().collect::<Vec<_>>())
    );
    let record = cut_record_lines(&contract);
    let after_scope = record
        .lines()
        .skip_while(|line| !line.starts_with("scope "))
        .skip(1);
    let reason = after_scope
        .clone()
        .next()
        .filter(|line| line.starts_with("reason "));
    assert_eq!(
        reason,
        left_out.then_some("reason f ships later"),
        "{record}"
    );
    let entries: Vec<&str> = after_scope.skip(usize::from(left_out)).collect();
    let mut expected = vec![
        format!("pick {feat} {}", contract.tip(CUT_PR_REF)),
        format!("drop {docs}"),
    ];
    expected.extend(unlanded.iter().map(|id| format!("left-out {id}")));
    expected.push(format!("landed {landed}"));
    assert_eq!(entries, expected, "{record}");
    // The personal-only commit is the source tip, so only the entries are
    // checked for it.
    assert!(
        entries.iter().all(|line| !line.contains(&personal)),
        "{record}"
    );
}

/// The planner settlement at 10-01 (not overruled): `--allow-incomplete` on
/// a scoped cut with no gap is accepted, and nothing is recorded or
/// printed for it.
#[test]
fn cut_allow_incomplete_without_a_gap_records_nothing() {
    let mut contract = cut_fixture("cut_allow_incomplete_no_gap", false);
    cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);

    let (report, diagnostic) =
        contract.cut_with_args(&["--scope", "7", "--allow-incomplete", "x", CUT_PR], 0);
    assert_eq!(report["outcome"], "cut");
    assert_eq!(report["incomplete_reason"], Value::Null);
    assert_eq!(report["left_out"], json!([]));
    let record = cut_record_lines(&contract);
    assert!(
        record.lines().all(|line| !line.starts_with("reason ")),
        "{record}"
    );
    assert!(!diagnostic.contains("left out"), "{diagnostic}");
}

/// A cut fixture on `feature/phase-7` with `feat(7)` on B_FILE, then two
/// unscoped commits whose changes are not on the base, `fix: first
/// unscoped` and `fix: second unscoped`; returns the contract and the two
/// gaps in commit order.
fn two_gap_contract(name: &str) -> (Contract, String, String) {
    let mut contract = cut_fixture(name, false);
    cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    let first = cut_commit(
        &mut contract,
        &[(b"src/c.txt", b"c\n")],
        b"fix: first unscoped\n",
    );
    let second = cut_commit(
        &mut contract,
        &[(b"src/f.txt", b"f\n")],
        b"fix: second unscoped\n",
    );
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);
    (contract, first, second)
}

/// 10-09 backstop truth (D-05): `incomplete_cut` lists its gaps in
/// replay_range order, parents first, in the JSON `commits` array and in
/// the message, with nothing published.
#[test]
fn cut_json_lists_incomplete_commits_in_order() {
    let (contract, first, second) = two_gap_contract("cut_incomplete_order");

    let (report, _) = contract.cut_with_args(&["--scope", "7", CUT_PR], 1);
    let refusal = &report["refusal"];
    assert_eq!(refusal["kind"], "incomplete_cut");
    assert_eq!(refusal["commits"], json!([first, second]));
    let message = refusal["message"].as_str().unwrap();
    let first_at = message
        .find(&first)
        .expect("the message names the first gap");
    let second_at = message
        .find(&second)
        .expect("the message names the second gap");
    assert!(first_at < second_at, "{message}");
    contract.cut_publishes_nothing();
}

/// 10-09 backstop truth (D-06): under `--allow-incomplete`, the report's
/// `left_out` array and the record's `left-out` lines follow replay_range
/// order, parents first.
#[test]
fn cut_record_lists_left_out_commits_in_order() {
    let (contract, first, second) = two_gap_contract("cut_left_out_order");

    let (report, _) = contract.cut_with_args(
        &[
            "--scope",
            "7",
            "--allow-incomplete",
            "fixes ship later",
            CUT_PR,
        ],
        0,
    );
    assert_eq!(report["left_out"], json!([first, second]));
    let record = cut_record_lines(&contract);
    let left_out: Vec<&str> = record
        .lines()
        .filter(|line| line.starts_with("left-out "))
        .collect();
    assert_eq!(
        left_out,
        [format!("left-out {first}"), format!("left-out {second}")],
        "{record}"
    );
}

/// 10-09 backstop truth (D-05): the report's `landed` array and the
/// record's `landed` lines follow replay_range order, parents first, after
/// the selected pick.
#[test]
fn cut_record_lists_landed_commits_in_order() {
    let mut contract = cut_fixture("cut_landed_order", false);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/e.txt", b"e\n")?;
            fixture.write(clone, b"src/g.txt", b"g\n")?;
            fixture.commit(clone, b"fix: landed upstream\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    let first = cut_commit(&mut contract, &[(b"src/e.txt", b"e\n")], b"fix: landed e\n");
    let second = cut_commit(&mut contract, &[(b"src/g.txt", b"g\n")], b"fix: landed g\n");
    let feat = cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);

    let (report, _) = contract.cut_with_args(&["--scope", "7", CUT_PR], 0);
    assert_eq!(report["landed"], json!([first, second]));
    let record = cut_record_lines(&contract);
    let entries: Vec<&str> = record
        .lines()
        .skip_while(|line| !line.starts_with("scope "))
        .skip(1)
        .collect();
    assert_eq!(
        entries,
        [
            format!("pick {feat} {}", contract.tip(CUT_PR_REF)),
            format!("landed {first}"),
            format!("landed {second}"),
        ],
        "{record}"
    );
}

fn cut_scoped_workspace_fixture(name: &str) -> (Contract, String, String) {
    let mut contract = cut_contract(name);
    contract
        .fixture
        .write(WORK, b"src/early", b"early\n")
        .unwrap();
    contract.fixture.commit(WORK, b"feat(7): early\n").unwrap();
    let early = contract.tip("refs/heads/workspace/dev");
    add_cut_source(&contract);
    let own = cut_commit(&mut contract, &[B_FILE], b"feat(7): add b\n");
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);
    (contract, early, own)
}

#[test]
fn cut_with_scope_takes_commits_made_on_the_workspace_branch() {
    let (contract, early, own) = cut_scoped_workspace_fixture("cut_scope_workspace");
    let (report, _) = contract.cut_with_args(&["--scope", "7", CUT_PR], 0);
    assert_eq!(
        report["replayed"],
        json!([
            {"source": early, "commit": contract.tip("feature/topic-pr^")},
            {"source": own, "commit": contract.tip(CUT_PR_REF)},
        ])
    );
}

#[test]
fn cut_with_scope_matching_nothing_refuses() {
    let (contract, _, _) = cut_scoped_workspace_fixture("cut_scope_unmatched");
    let (report, _) = contract.cut_with_args(&["--scope", "9", CUT_PR], 1);
    assert_eq!(report["scope"], "9");
    assert_eq!(report["refusal"]["kind"], "nothing_to_replay");
    contract.cut_publishes_nothing();
}

#[test]
fn unscoped_cut_after_land_suggests_scope() {
    let mut contract = cut_fixture("cut_after_land", true);
    let source = cut_commit(
        &mut contract,
        &[(b"src/c.txt", b"c\n")],
        b"feat(7): add c\n",
    );
    let (landed, _) = contract.land("feature/topic", 0);
    assert_eq!(landed["outcome"], "merged");
    assert_eq!(contract.tip("workspace/dev^2"), source);

    let (report, _) = contract.cut(CUT_PR, 1);
    let refusal = &report["refusal"];
    assert_eq!(refusal["kind"], "nothing_to_replay");
    let message = refusal["message"].as_str().unwrap();
    assert!(
        message.contains("already in the workspace branch"),
        "{message}"
    );
    assert!(message.contains("--scope"), "{message}");
    contract.cut_publishes_nothing();
}

#[test]
fn unscoped_cut_of_a_branch_without_commits_does_not_suggest_scope() {
    let contract = cut_fixture("cut_without_commits", false);
    contract.cut_git(&["switch", "--quiet", "-C", "feature/topic", CUT_UPSTREAM]);
    assert_eq!(contract.tip("feature/topic"), contract.tip(CUT_UPSTREAM));

    let (report, _) = contract.cut(CUT_PR, 1);
    assert_eq!(report["refusal"]["kind"], "nothing_to_replay");
    assert_eq!(report["refusal"]["message"], "nothing to replay");
    contract.cut_publishes_nothing();
}

fn scoped_cut_with_merge_resolution(name: &str, in_workspace: bool) -> (Contract, String) {
    let mut contract = cut_fixture(name, true);
    let output = start_integration_merge(&mut contract);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        fs::read(contract.fixture.checkout(CUT_SOURCE).join("src/a.txt")).unwrap(),
        b"integration edit\n"
    );
    let merge = cut_commit(
        &mut contract,
        &[(b"src/a.txt", b"a\n")],
        b"Merge develop and restore a",
    );
    if in_workspace {
        contract.git(&["merge", "--quiet", "--ff-only", &merge]);
        assert_eq!(contract.tip("workspace/dev"), merge);
    }
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);
    (contract, merge)
}

#[test]
fn scoped_cut_names_a_refused_merge_in_the_workspace_history() {
    let (contract, merge) = scoped_cut_with_merge_resolution("cut_workspace_merge_refused", true);
    let (report, diagnostic) = contract.cut_with_args(&["--scope", "7", CUT_PR], 1);
    let refusal = &report["refusal"];
    assert_eq!(refusal["kind"], "merge_resolution_changes");
    assert_eq!(refusal["commit"], merge);
    let message = refusal["message"].as_str().unwrap();
    assert!(message.contains(&merge), "{message}");
    assert!(message.contains("in the workspace history"), "{message}");
    assert!(
        diagnostic.contains("in the workspace history"),
        "{diagnostic}"
    );
    contract.cut_publishes_nothing();
}

#[test]
fn scoped_cut_does_not_call_a_branch_merge_workspace_history() {
    let (contract, merge) = scoped_cut_with_merge_resolution("cut_branch_merge_refused", false);
    let (report, diagnostic) = contract.cut_with_args(&["--scope", "7", CUT_PR], 1);
    let refusal = &report["refusal"];
    assert_eq!(refusal["kind"], "merge_resolution_changes");
    assert_eq!(refusal["commit"], merge);
    let message = refusal["message"].as_str().unwrap();
    assert!(message.contains(&merge), "{message}");
    assert!(!message.contains("in the workspace history"), "{message}");
    assert!(
        !diagnostic.contains("in the workspace history"),
        "{diagnostic}"
    );
    contract.cut_publishes_nothing();
}

#[test]
fn scoped_cut_skips_sync_and_land_merges_in_the_workspace_history() {
    let mut contract = cut_contract("cut_scope_workspace_merges");
    contract
        .fixture
        .write(WORK, b"src/early", b"early\n")
        .unwrap();
    contract.fixture.commit(WORK, b"feat(7): early\n").unwrap();
    let early = contract.tip("workspace/dev");
    advance_develop(&mut contract.fixture).unwrap();
    contract.synced();
    let sync = contract.tip("workspace/dev");
    assert_eq!(contract.tip("workspace/dev^2"), contract.tip(CUT_UPSTREAM));
    add_cut_source(&contract);
    let own = cut_commit(
        &mut contract,
        &[(b"src/c.txt", b"c\n")],
        b"feat(7): add c\n",
    );
    let (landed, _) = contract.land("feature/topic", 0);
    assert_eq!(landed["outcome"], "merged");
    let land = contract.tip("workspace/dev");
    assert_eq!(contract.tip("workspace/dev^2"), own);
    contract.cut_git(&["merge", "--quiet", "--ff-only", "workspace/dev"]);
    contract.cut_git(&["branch", "-m", "feature/phase-7"]);

    let (report, _) = contract.cut_with_args(&["--scope", "7", CUT_PR], 0);
    assert_eq!(report["skipped_merges"], json!([sync, land]));
    assert_eq!(
        report["replayed"],
        json!([
            {"source": early, "commit": contract.tip("feature/topic-pr^")},
            {"source": own, "commit": contract.tip(CUT_PR_REF)},
        ])
    );
}

#[test]
fn cut_with_scope_matches_raw_commit_bytes_despite_log_encoding() {
    let mut contract = cut_fixture("cut_scope_encoding", false);
    contract.cut_git(&["config", "i18n.commitEncoding", "ISO-8859-1"]);
    contract.cut_git(&["config", "i18n.logOutputEncoding", "UTF-8"]);
    let source = cut_commit(&mut contract, &[B_FILE], b"feat(\xe9): raw scope\n");
    assert_eq!(
        contract.cut_git(&["log", "-1", "--format=%s"]),
        "feat(é): raw scope\n".as_bytes()
    );

    let output = command(
        WSX,
        &contract.fixture.checkout(CUT_SOURCE),
        &contract.fixture.env,
    )
    .args(["cut", "--json", "--scope"])
    .arg(OsStr::from_bytes(b"\xe9"))
    .arg(CUT_PR)
    .output()
    .expect("spawn wsx cut with a raw scope");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = one_object(&output);
    assert_eq!(report["scope"], json!({"hex": "e9"}));
    assert_eq!(report["replayed"][0]["source"], source);
    assert!(
        cut_record_lines(&contract)
            .lines()
            .any(|line| line == r#"scope "\351""#)
    );
}

#[test]
fn cut_refuses_a_dirty_source() {
    let mut contract = cut_fixture("cut_dirty_source", true);
    let stale = contract.tip(CUT_UPSTREAM);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/upstream.txt", b"upstream\n")?;
            fixture.commit(clone, b"feat: advance develop\n")
        })
        .unwrap();
    contract
        .fixture
        .write(CUT_SOURCE, b"src/a.txt", b"dirty\n")
        .unwrap();
    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["outcome"], "refused");
    assert_eq!(object["refusal"]["kind"], "dirty_source");
    assert_eq!(object["dirty_paths"], json!(["src/a.txt"]));
    assert_eq!(object["refusal"]["paths"], object["dirty_paths"]);
    assert!(
        object["refusal"]["message"]
            .as_str()
            .unwrap()
            .contains("--allow-dirty")
    );
    assert_eq!(object["fetched"], false);
    assert_eq!(contract.tip(CUT_UPSTREAM), stale);
    assert_eq!(
        fs::read(contract.fixture.checkout(CUT_SOURCE).join("src/a.txt")).unwrap(),
        b"dirty\n"
    );
    contract.cut_publishes_nothing();
}

#[test]
fn cut_with_allow_dirty_lists_the_dirty_paths_and_proceeds() {
    let mut contract = cut_fixture("cut_allow_dirty", true);
    contract
        .fixture
        .write(CUT_SOURCE, b"src/c.txt", b"committed c\n")
        .unwrap();
    contract
        .fixture
        .commit(CUT_SOURCE, b"feat: add c\n")
        .unwrap();
    contract
        .fixture
        .write(CUT_SOURCE, b"src/a.txt", b"staged edit\n")
        .unwrap();
    contract.cut_git(&["add", "--", "src/a.txt"]);
    contract
        .fixture
        .write(CUT_SOURCE, b"src/c.txt", b"unstaged edit\n")
        .unwrap();
    let status = || contract.cut_git(&["--no-optional-locks", "status", "--porcelain=v1", "-z"]);
    let before = status();
    assert_eq!(before, b"M  src/a.txt\0 M src/c.txt\0");
    let listed = contract.cut_git(&["diff-index", "--name-only", "-z", "HEAD", "--"]);
    assert_eq!(listed, b"src/a.txt\0src/c.txt\0");
    let source = contract.fixture.checkout(CUT_SOURCE);
    let read = |path: &str| fs::read(source.join(path)).unwrap();
    let (a, c) = (read("src/a.txt"), read("src/c.txt"));
    let index_path =
        contract.cut_git(&["rev-parse", "--path-format=absolute", "--git-path", "index"]);
    let index_path = Path::new(OsStr::from_bytes(index_path.strip_suffix(b"\n").unwrap()));
    let index = fs::read(index_path).unwrap();

    let (object, diagnostic) = contract.cut_with_args(&["--allow-dirty", CUT_PR], 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["dirty_paths"], json!(["src/a.txt", "src/c.txt"]));
    assert!(object["dirty_operation"].is_null());
    assert!(diagnostic.contains("src/a.txt, src/c.txt"), "{diagnostic}");
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/a.txt"]),
        b"a\n"
    );
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/c.txt"]),
        b"committed c\n"
    );
    assert_eq!(status(), before);
    assert_eq!(read("src/a.txt"), a);
    assert_eq!(read("src/c.txt"), c);
    assert_eq!(fs::read(index_path).unwrap(), index);
}

#[test]
fn cut_with_allow_dirty_on_a_clean_source_lists_nothing() {
    let contract = cut_fixture("cut_allow_clean", true);
    let (object, diagnostic) = contract.cut_with_args(&["--allow-dirty", CUT_PR], 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["dirty_paths"], json!([]));
    assert!(object["dirty_operation"].is_null());
    assert_eq!(diagnostic.lines().count(), 1, "{diagnostic}");
    assert!(diagnostic.starts_with("wsx cut: created "), "{diagnostic}");
}

/// Leaves a real MERGE_HEAD in the checkout. Both sides added src/b.txt.
fn start_cut_merge(contract: &mut Contract, checkout: &str, conflict: bool) {
    let side = "feature/cut-merge-side";
    contract.branch_with_commit(side, "feature/topic^", b"src/b.txt", b"other b\n");
    let mut args = vec!["merge", "--no-commit", "--no-ff"];
    if !conflict {
        args.extend(["-s", "ours"]);
    }
    args.push(side);
    let merge = contract.fixture.git(checkout, args).unwrap();
    assert_eq!(
        merge.status.code(),
        Some(i32::from(conflict)),
        "stderr: {}",
        stderr(&merge)
    );
    assert!(contract.has_merge_head(checkout), "merge is in progress");
}

#[test]
fn cut_refuses_a_source_with_a_merge_in_progress() {
    let mut contract = cut_fixture("cut_merge_in_progress", true);
    start_cut_merge(&mut contract, CUT_SOURCE, false);
    assert!(
        contract
            .cut_git(&["status", "--porcelain=v1", "--untracked-files=no"])
            .is_empty()
    );
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["outcome"], "refused");
    assert_eq!(object["refusal"]["kind"], "dirty_source");
    assert_eq!(object["dirty_operation"], "merge");
    assert_eq!(object["dirty_paths"], json!([]));
    assert_eq!(object["fetched"], false);
    assert!(diagnostic.contains("merge in progress"), "{diagnostic}");
    assert!(diagnostic.contains("--allow-dirty"), "{diagnostic}");
    assert!(contract.has_merge_head(CUT_SOURCE));
    contract.cut_publishes_nothing();
}

#[test]
fn cut_with_allow_dirty_proceeds_past_a_merge_in_progress() {
    let mut contract = cut_fixture("cut_allow_merge", true);
    start_cut_merge(&mut contract, CUT_SOURCE, false);
    let merge_head = contract.cut_git(&["rev-parse", "--verify", "MERGE_HEAD"]);
    let (object, diagnostic) = contract.cut_with_args(&["--allow-dirty", CUT_PR], 0);
    assert_eq!(object["outcome"], "cut");
    assert_eq!(object["dirty_operation"], "merge");
    assert_eq!(object["dirty_paths"], json!([]));
    assert!(diagnostic.contains("merge in progress"), "{diagnostic}");
    assert_eq!(
        contract.cut_git(&["rev-parse", "--verify", "MERGE_HEAD"]),
        merge_head
    );
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/b.txt"]),
        b"b\n"
    );
    contract.cut_temp_is_empty();
}

#[test]
fn cut_reports_a_conflicted_merge_as_an_operation_and_its_paths() {
    let mut contract = cut_fixture("cut_conflicted_merge", true);
    start_cut_merge(&mut contract, CUT_SOURCE, true);
    let status = || contract.cut_git(&["--no-optional-locks", "status", "--porcelain=v1", "-z"]);
    let before = status();
    assert_eq!(before, b"AA src/b.txt\0");
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["outcome"], "refused");
    assert_eq!(object["refusal"]["kind"], "dirty_source");
    assert_eq!(object["dirty_operation"], "merge");
    assert_eq!(object["dirty_paths"], json!(["src/b.txt"]));
    assert_eq!(object["refusal"]["paths"], object["dirty_paths"]);
    assert!(diagnostic.contains("merge in progress"), "{diagnostic}");
    assert!(diagnostic.contains("src/b.txt"), "{diagnostic}");
    assert!(contract.has_merge_head(CUT_SOURCE));
    assert_eq!(status(), before);
    contract.cut_publishes_nothing();
}

#[test]
fn cut_proceeds_with_only_untracked_files() {
    let contract = cut_fixture("cut_untracked_source", true);
    let exclude = contract.git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "info/exclude",
    ]);
    let exclude = Path::new(OsStr::from_bytes(exclude.strip_suffix(b"\n").unwrap()));
    fs::write(exclude, b"/ignored.txt\n").unwrap();
    contract
        .fixture
        .write(CUT_SOURCE, b"untracked.txt", b"untracked\n")
        .unwrap();
    contract
        .fixture
        .write(CUT_SOURCE, b"ignored.txt", b"ignored\n")
        .unwrap();
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["dirty_paths"], json!([]));
    let path = contract.fixture.checkout(CUT_SOURCE);
    assert_eq!(
        fs::read(path.join("untracked.txt")).unwrap(),
        b"untracked\n"
    );
    assert_eq!(fs::read(path.join("ignored.txt")).unwrap(), b"ignored\n");
    assert!(
        contract
            .git(&["ls-tree", CUT_PR_REF, "--", "untracked.txt", "ignored.txt"])
            .is_empty()
    );
}

#[test]
fn cut_refuses_a_detached_source() {
    let contract = cut_fixture("cut_detached_source", true);
    contract.cut_git(&["checkout", "--quiet", "--detach"]);
    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "detached_source");
    assert!(object["source_branch"].is_null());
    contract.cut_publishes_nothing();
}

#[test]
fn cut_refuses_when_no_commit_would_replay() {
    let contract = cut_fixture("cut_no_commits", false);
    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "nothing_to_replay");
    contract.cut_publishes_nothing();
}

#[test]
fn cut_with_an_undefined_base_remote_is_no_such_remote() {
    let contract = cut_fixture("cut_undefined_base_remote", true);
    assert!(
        !contract
            .git(&["remote"])
            .split(|byte| *byte == b'\n')
            .any(|name| name == b"upstream")
    );
    contract.git(&["config", "--local", "wsx.baseRemote", "upstream"]);
    let ref_list = ["for-each-ref", "--format=%(refname) %(objectname)"];
    let refs = contract.git(&ref_list);

    let (object, diagnostic) = contract.cut(CUT_PR, 4);
    let error = failure(&object);
    assert_eq!(error["kind"], "no_such_remote");
    assert!(
        diagnostic.contains("wsx.baseRemote names the remote upstream"),
        "{diagnostic}"
    );
    assert_eq!(contract.git(&ref_list), refs);
    contract.cut_publishes_nothing();
    assert!(!contract.cut_temp_parent().exists());
}

#[test]
fn cut_with_a_failing_fetch_creates_nothing() {
    let mut contract = cut_fixture("cut_failed_fetch", true);
    lose_origin(&mut contract.fixture).unwrap();
    let (object, _) = contract.cut(CUT_PR, 6);
    assert_eq!(failure(&object)["kind"], "git_failed");
    let message = failure(&object)["message"].as_str().unwrap();
    assert!(
        message.contains("does not appear to be a git repository"),
        "{message}"
    );
    contract.cut_publishes_nothing();
}

#[test]
fn cut_without_a_base_remote_starts_from_the_local_integration_branch() {
    let contract = cut_fixture("cut_no_base_remote", true);
    contract.git(&["remote", "rename", "origin", "mine"]);
    contract.git(&["config", "--local", "wsx.pushRemote", "mine"]);
    contract.git(&["config", "--local", "--unset", "wsx.baseRemote"]);
    let base = contract.tip("refs/heads/develop");
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["fetched"], false);
    assert_eq!(object["base"], base);
    assert_eq!(contract.tip("refs/heads/feature/topic-pr^"), base);
}

fn cut_conflict_changes(fixture: &mut Fixture, checkout: &str) {
    fixture
        .write(checkout, b"src/a.txt", b"source edit\n")
        .unwrap();
    fixture.commit(checkout, b"feat: change a\n").unwrap();
    fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/a.txt", b"integration edit\n")?;
            fixture.commit(clone, b"feat: edit a upstream\n")
        })
        .unwrap();
}

fn cut_with_upstream_shared_rename(name: &str, files: &[(&[u8], &[u8])]) -> (Contract, String) {
    let mut contract = cut_fixture(name, false);
    let source = cut_commit(&mut contract, files, b"feat: edit a\n");
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.git_ok(clone, ["mv", "--", "src/a.txt", "src/renamed.txt"])?;
            fixture.commit(clone, b"refactor: rename a upstream\n")
        })
        .unwrap();
    (contract, source)
}

#[test]
fn cut_follows_an_upstream_rename_of_a_shared_file() {
    let (contract, source) = cut_with_upstream_shared_rename(
        "cut_follows_shared_rename",
        &[(b"src/a.txt", b"source edit\n")],
    );
    let (report, _) = contract.cut(CUT_PR, 0);
    assert_eq!(report["replayed"][0]["source"], source);
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/renamed.txt"]),
        b"source edit\n"
    );
    assert!(
        contract
            .git(&["ls-tree", CUT_PR_REF, "--", "src/a.txt"])
            .is_empty()
    );
}

#[test]
fn cut_refuses_a_followed_rename_when_a_new_personal_path_is_in_the_same_commit() {
    let (contract, source) = cut_with_upstream_shared_rename(
        "cut_retries_shared_rename_with_personal_addition",
        &[
            (b"src/a.txt", b"source edit\n"),
            (b".planning/note.md", b"fixture note\n"),
        ],
    );
    let (report, _) = contract.cut(CUT_PR, 1);
    let refusal = &report["refusal"];
    assert_eq!(refusal["kind"], "unresolved_conflict");
    assert_eq!(refusal["commit"], source);
    assert_eq!(refusal["paths"], json!(["src/a.txt"]));
    contract.cut_publishes_nothing();
    contract.cut_temp_is_empty();
}

fn cut_merge_driver_fixture(name: &str, configure_driver: bool) -> Contract {
    let mut contract = cut_fixture(name, false);
    crate::cut::merge_driver_conflict(&mut contract.fixture, CUT_SOURCE, configure_driver).unwrap();
    contract
}

#[test]
fn cut_succeeds_when_a_merge_driver_resolves_the_conflict() {
    let contract = cut_merge_driver_fixture("cut_merge_driver", true);
    let source = contract.tip("refs/heads/feature/topic");
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["replayed"][0]["source"], source);
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/a.txt"]),
        b"driver result\n"
    );
}

#[test]
fn cut_refuses_the_same_conflict_without_the_driver() {
    let contract = cut_merge_driver_fixture("cut_without_merge_driver", false);
    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "unresolved_conflict");
    assert_eq!(object["refusal"]["paths"], json!(["src/a.txt"]));
    contract.cut_temp_is_empty();
}

fn cut_rerere_fixture(name: &str, autoupdate: bool) -> Contract {
    let mut contract = cut_fixture(name, false);
    cut_conflict_changes(&mut contract.fixture, CUT_SOURCE);
    let source = contract.tip("refs/heads/feature/topic");
    contract.git(&["fetch", "--quiet", "origin"]);
    contract.git(&["config", "rerere.enabled", "true"]);
    contract.git(&["config", "rerere.autoupdate", "false"]);
    let relative = ".worktrees/train-rerere";
    let training = "work/.worktrees/train-rerere";
    contract.git(&[
        "worktree",
        "add",
        "--detach",
        "--quiet",
        relative,
        CUT_UPSTREAM,
    ]);
    let conflict = contract
        .fixture
        .git(training, ["cherry-pick", "--no-commit", &source])
        .unwrap();
    assert_eq!(conflict.status.code(), Some(1), "{}", stderr(&conflict));
    assert_eq!(
        contract
            .fixture
            .git_ok(training, ["diff", "--name-only", "--diff-filter=U", "-z"])
            .unwrap(),
        b"src/a.txt\0"
    );
    contract
        .fixture
        .write(training, b"src/a.txt", b"recorded resolution\n")
        .unwrap();
    contract
        .fixture
        .git_ok(training, ["add", "--", "src/a.txt"])
        .unwrap();
    contract.fixture.git_ok(training, ["rerere"]).unwrap();
    contract.git(&["worktree", "remove", "--force", relative]);
    contract.git(&[
        "config",
        "rerere.autoupdate",
        if autoupdate { "true" } else { "false" },
    ]);
    contract
}

#[test]
fn cut_passes_a_conflict_rerere_resolves_and_stages() {
    let contract = cut_rerere_fixture("cut_rerere_stages", true);
    let source = contract.tip("refs/heads/feature/topic");
    let (object, _) = contract.cut(CUT_PR, 0);
    assert_eq!(object["replayed"][0]["source"], source);
    assert_eq!(
        contract.git(&["show", "feature/topic-pr:src/a.txt"]),
        b"recorded resolution\n"
    );
}

#[test]
fn cut_refuses_a_conflict_rerere_resolves_without_staging() {
    let contract = cut_rerere_fixture("cut_rerere_unstaged", false);
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "unresolved_conflict");
    assert_eq!(object["refusal"]["paths"], json!(["src/a.txt"]));
    assert!(
        diagnostic.contains("using previous resolution"),
        "{diagnostic}"
    );
    contract.cut_temp_is_empty();
}

#[test]
fn cut_refuses_a_conflicting_commit_and_creates_nothing() {
    let mut contract = cut_fixture("cut_conflict", true);
    cut_conflict_changes(&mut contract.fixture, CUT_SOURCE);
    let refs_before = contract.cut_local_refs();
    let source = contract.tip("refs/heads/feature/topic");
    let index_before = contract.cut_git(&["ls-files", "--stage", "-z"]);
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    let refusal = &object["refusal"];
    assert_eq!(object["outcome"], "refused");
    assert_eq!(refusal["kind"], "unresolved_conflict");
    assert_eq!(refusal["commit"], source);
    assert_eq!(refusal["paths"], json!(["src/a.txt"]));
    assert!(
        refusal["message"]
            .as_str()
            .unwrap()
            .contains("feat: change a")
    );
    assert!(
        diagnostic
            .lines()
            .skip_while(|line| *line != "git said:")
            .skip(1)
            .any(|line| line.starts_with("  error: could not apply"))
    );
    assert_eq!(contract.cut_local_refs(), refs_before);
    assert_eq!(
        contract.cut_git(&["symbolic-ref", "HEAD"]),
        b"refs/heads/feature/topic\n"
    );
    assert_eq!(
        contract.cut_git(&["ls-files", "--stage", "-z"]),
        index_before
    );
    assert!(
        contract
            .cut_git(&["status", "--porcelain", "--untracked-files=all"])
            .is_empty()
    );
    contract.cut_temp_is_empty();
}

#[test]
fn cut_refuses_an_existing_pr_branch() {
    let mut contract = cut_fixture("cut_existing_pr", true);
    contract.git(&["branch", CUT_PR, "develop"]);
    let upstream_before = contract.tip(CUT_UPSTREAM);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/upstream.txt", b"new upstream\n")?;
            fixture.commit(clone, b"feat: advance develop\n")
        })
        .unwrap();
    let refs_before = contract.cut_local_refs();
    let (object, _) = contract.cut(CUT_PR, 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_exists");
    assert_eq!(object["refusal"]["existing"], "no_record");
    let message = object["refusal"]["message"].as_str().unwrap();
    assert!(message.contains(CUT_PR), "{message}");
    assert!(message.ends_with(FORCE_HINT), "{message}");
    assert_eq!(contract.tip(CUT_UPSTREAM), upstream_before);
    assert_eq!(contract.cut_local_refs(), refs_before);
    contract.cut_temp_is_empty();
}

/// The checkout path of the worktree `name` the tests below add for the PR
/// branch, canonical as git lists it.
fn pr_worktree(contract: &Contract, name: &str) -> PathBuf {
    contract
        .fixture
        .checkout(WORK)
        .canonicalize()
        .unwrap()
        .join(".worktrees")
        .join(name)
}

/// After a first cut, a worktree at `.worktrees/pr` on the PR branch: its
/// fixture checkout name and path.
fn hold_pr_branch(contract: &Contract) -> (&'static str, PathBuf) {
    contract.cut(CUT_PR, 0);
    contract.git(&["worktree", "add", "--quiet", ".worktrees/pr", CUT_PR]);
    ("work/.worktrees/pr", pr_worktree(contract, "pr"))
}

/// D-04: the cut refuses with pr_branch_checked_out naming `worktree`,
/// before the fetch and with every local ref unchanged.
fn assert_checked_out(contract: &Contract, worktree: &Path) {
    assert_checked_out_with(contract, worktree, &[CUT_PR]);
}

/// `assert_checked_out` for a cut run with `args`.
fn assert_checked_out_with(contract: &Contract, worktree: &Path, args: &[&str]) {
    let refs_before = contract.cut_local_refs();
    let (object, diagnostic) = contract.cut_with_args(args, 1);
    assert_eq!(
        object["refusal"]["kind"], "pr_branch_checked_out",
        "{diagnostic}"
    );
    assert_eq!(
        object["refusal"]["worktree"],
        worktree.to_str().expect("a UTF-8 scratch path")
    );
    assert_eq!(object["fetched"], false);
    assert_eq!(contract.cut_local_refs(), refs_before);
    contract.cut_temp_is_empty();
}

/// D-04, PRCUT-06: the cut never moves a PR branch checked out elsewhere,
/// even its own exact recorded result.
#[test]
fn cut_refuses_a_pr_branch_checked_out_elsewhere() {
    let contract = cut_fixture("cut_pr_checked_out", true);
    let (_, path) = hold_pr_branch(&contract);
    assert_checked_out(&contract, &path);
}

/// D-04, D-02: `--force` never moves a PR branch a worktree holds; it
/// refuses the same way, before the fetch, with every local ref unchanged.
#[test]
fn cut_refuses_a_pr_branch_checked_out_elsewhere_even_with_force() {
    let contract = cut_fixture("cut_pr_checked_out_force", true);
    let (_, path) = hold_pr_branch(&contract);
    assert_checked_out_with(&contract, &path, &["--force", CUT_PR]);
    assert!(backup_refs(&contract).is_empty());
}

/// D-04: a stopped rebase of the PR branch detaches its worktree, and the
/// branch is still held.
#[test]
fn cut_refuses_a_pr_branch_being_rebased() {
    let mut contract = cut_fixture("cut_pr_rebasing", true);
    let (checkout, path) = hold_pr_branch(&contract);
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        "conflict",
        ".worktrees/conflict",
        "develop",
    ]);
    contract
        .fixture
        .write("work/.worktrees/conflict", b"src/b.txt", b"other\n")
        .unwrap();
    contract
        .fixture
        .commit("work/.worktrees/conflict", b"feat: other b\n")
        .unwrap();
    let rebase = contract
        .fixture
        .git(checkout, ["rebase", "conflict"])
        .unwrap();
    assert!(!rebase.status.success(), "the rebase stops on its conflict");
    assert!(
        contract
            .fixture
            .git(checkout, ["symbolic-ref", "-q", "HEAD"])
            .unwrap()
            .stdout
            .is_empty(),
        "the rebase detached HEAD"
    );
    assert_checked_out(&contract, &path);
}

/// D-04: a bisect started on the PR branch holds it even once HEAD is
/// detached.
#[test]
fn cut_refuses_a_pr_branch_being_bisected() {
    let contract = cut_fixture("cut_pr_bisecting", true);
    let (checkout, path) = hold_pr_branch(&contract);
    contract
        .fixture
        .git_ok(checkout, ["bisect", "start"])
        .unwrap();
    contract
        .fixture
        .git_ok(checkout, ["checkout", "--quiet", "--detach"])
        .unwrap();
    assert_checked_out(&contract, &path);
}

/// D-04: a prunable worktree, its directory gone, still holds the branch
/// for git, so it holds it for the cut.
#[test]
fn cut_refuses_a_pr_branch_held_by_a_prunable_worktree() {
    let contract = cut_fixture("cut_pr_prunable_holder", true);
    let (_, path) = hold_pr_branch(&contract);
    fs::remove_dir_all(&path).unwrap();
    assert_checked_out(&contract, &path);
}

/// D-04: a holder that appears after the publish transaction is prepared
/// aborts it, and nothing moves. The prepared lock on the branch stops a
/// `git worktree add` of it (measured: git locks the branch to write the
/// new worktree's HEAD), but not a `git switch` in an existing worktree,
/// which locks only that worktree's HEAD: the hook switches a detached
/// worktree onto the PR branch.
#[test]
fn cut_refuses_a_holder_that_appears_after_prepare() {
    let mut contract = cut_fixture("cut_pr_late_holder", true);
    let (first, _) = contract.cut(CUT_PR, 0);
    cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        "--detach",
        ".worktrees/late",
        "develop",
    ]);
    let late = pr_worktree(&contract, "late");
    let log = late.with_extension("log");
    let hook = format!(
        "#!/bin/sh\nif [ \"$1\" = prepared ] && [ ! -e '{log}' ] && \
         grep -q ' refs/heads/feature/topic-pr$'; then\n    \
         unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE\n    \
         git -C '{late}' switch --quiet feature/topic-pr >'{log}' 2>&1\nfi\nexit 0\n",
        log = log.display(),
        late = late.display(),
    );
    install_cut_hook(&contract.fixture, "reference-transaction", hook.as_bytes()).unwrap();
    let refs_before = contract.cut_local_refs();
    let output = command(
        WSX,
        &contract.fixture.checkout(CUT_SOURCE),
        &contract.fixture.env,
    )
    .args(["cut", "--json", CUT_PR])
    .output()
    .expect("spawn wsx cut");
    let hook_said = fs::read_to_string(&log).unwrap_or_else(|err| format!("no hook log: {err}"));
    assert_eq!(
        contract
            .fixture
            .git_ok("work/.worktrees/late", ["symbolic-ref", "-q", "HEAD"])
            .unwrap(),
        format!("{CUT_PR_REF}\n").into_bytes(),
        "the hook did not switch the worktree: {hook_said}"
    );
    let (object, diagnostic) = cut_output(&output, 1);
    assert_eq!(
        object["refusal"]["kind"], "pr_branch_checked_out",
        "{diagnostic}"
    );
    assert_eq!(
        object["refusal"]["worktree"],
        late.to_str().expect("a UTF-8 scratch path")
    );
    assert_eq!(contract.tip(CUT_PR_REF), first["pr_tip"]);
    assert_eq!(contract.tip(CUT_RECORD), first["record"]);
    assert_eq!(contract.cut_local_refs(), refs_before);
    contract.cut_temp_is_empty();
}

/// D-17: `git push -u` writes upstream configuration for the PR branch, so
/// the upstream refusal applies only when the cut creates the branch; a
/// re-cut replaces it and leaves the configuration alone.
#[test]
fn cut_replaces_a_recorded_pr_branch_that_has_upstream_config() {
    let mut contract = cut_fixture("cut_recut_with_upstream", true);
    let (first, _) = contract.cut(CUT_PR, 0);
    contract.git(&[
        "config",
        "--local",
        &format!("branch.{CUT_PR}.remote"),
        "origin",
    ]);
    contract.git(&[
        "config",
        "--local",
        &format!("branch.{CUT_PR}.merge"),
        "refs/heads/develop",
    ]);
    cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let config = contract.common_git_dir().join("config");
    let original = fs::read(&config).unwrap();
    let (object, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(object["outcome"], "cut", "{diagnostic}");
    assert_eq!(object["replaced_tip"], first["pr_tip"]);
    assert_eq!(object["pr_tip"], contract.tip(CUT_PR_REF));
    assert_eq!(fs::read(&config).unwrap(), original);
    contract.cut_temp_is_empty();
}

/// A commit on `parent` with `parent`'s tree, by the fixture identity: a
/// commit added to a PR branch without checking it out anywhere.
fn commit_on(contract: &Contract, parent: &str, message: &str) -> String {
    let id = contract.git(&[
        "commit-tree",
        &format!("{parent}^{{tree}}"),
        "-p",
        parent,
        "-m",
        message,
    ]);
    String::from_utf8(id.trim_ascii_end().to_vec()).unwrap()
}

/// A cut record of `feature/topic-pr` written by hand: `source`, the source
/// tip, `pr_tip` and develop as the base, with one pick.
fn hand_record(contract: &Contract, source: &str, pr_tip: &str) -> Vec<u8> {
    let source_tip = contract.tip("refs/heads/feature/topic");
    let base = contract.tip("refs/heads/develop");
    format!(
        "wsx-cut 1\nsource {source}\nsource-tip {source_tip}\npr-tip {pr_tip}\nbase {base}\n\
         pick {source_tip} {pr_tip}\n"
    )
    .into_bytes()
}

/// The second cut refuses with pr_branch_exists before the fetch, every
/// local ref unchanged and no cut worktree left: the refusal object.
fn assert_existing_refusal(contract: &Contract, existing: &str) -> Value {
    let refs_before = contract.cut_local_refs();
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    let refusal = &object["refusal"];
    assert_eq!(refusal["kind"], "pr_branch_exists", "{diagnostic}");
    assert_eq!(refusal["existing"], existing, "{diagnostic}");
    assert_eq!(refusal["commit"], contract.tip(CUT_PR_REF).as_str());
    assert_eq!(object["fetched"], false);
    assert_eq!(contract.cut_local_refs(), refs_before);
    contract.cut_temp_is_empty();
    refusal.clone()
}

/// D-02: commits added on top of the recorded PR tip are the reviewer's,
/// so the re-cut refuses instead of discarding them.
#[test]
fn cut_refuses_commits_added_on_top_of_the_recorded_pr_tip() {
    let contract = cut_fixture("cut_commits_on_top", true);
    let (first, _) = contract.cut(CUT_PR, 0);
    let recorded = first["pr_tip"].as_str().unwrap().to_owned();
    let fixup = commit_on(&contract, &recorded, "fix: review fixup");
    contract.git(&["update-ref", CUT_PR_REF, &fixup]);
    let refusal = assert_existing_refusal(&contract, "commits_on_top");
    let message = refusal["message"].as_str().unwrap();
    assert!(message.contains(&recorded), "{message}");
}

/// D-02: a PR branch whose tip no longer descends from the recorded tip was
/// rewritten, and refuses.
#[test]
fn cut_refuses_a_rewritten_pr_branch() {
    let contract = cut_fixture("cut_rewritten_pr", true);
    contract.cut(CUT_PR, 0);
    let rewritten = commit_on(&contract, "refs/heads/develop", "feat: rewritten");
    contract.git(&["update-ref", CUT_PR_REF, &rewritten]);
    assert_existing_refusal(&contract, "rewritten");
}

/// Research Pitfall 2: the record keeps no commit alive, so a recorded tip
/// whose object is gone reads as rewritten, never as a git failure.
#[test]
fn cut_reads_a_pruned_recorded_tip_as_rewritten() {
    let contract = cut_fixture("cut_pruned_recorded_tip", true);
    contract.git(&["branch", CUT_PR, "develop"]);
    let missing = "e".repeat(contract.tip(CUT_PR_REF).len());
    let record = hand_record(&contract, "feature/topic", &missing);
    write_cut_record(&contract.fixture, CUT_RECORD, &record).unwrap();
    assert_existing_refusal(&contract, "rewritten");
}

/// D-02: a record naming another source branch refuses and names it.
#[test]
fn cut_refuses_a_record_naming_another_source() {
    let contract = cut_fixture("cut_record_other_source", true);
    contract.git(&["branch", CUT_PR, "develop"]);
    let record = hand_record(&contract, "workspace/dev-other", &contract.tip(CUT_PR_REF));
    write_cut_record(&contract.fixture, CUT_RECORD, &record).unwrap();
    let refusal = assert_existing_refusal(&contract, "other_source");
    assert_eq!(refusal["recorded_source"], "workspace/dev-other");
}

/// The malformed-record settlement: a record that does not parse refuses
/// as pr_branch_exists naming the line record::parse reports.
#[test]
fn cut_refuses_a_malformed_record_naming_its_line() {
    let contract = cut_fixture("cut_malformed_record", true);
    contract.git(&["branch", CUT_PR, "develop"]);
    write_cut_record(
        &contract.fixture,
        CUT_RECORD,
        b"wsx-cut 1\nsource feature/topic\nbogus\n",
    )
    .unwrap();
    let refusal = assert_existing_refusal(&contract, "malformed_record");
    assert_eq!(refusal["record_line"], 3);
}

/// Assumption A-10-06-1: the replace path requires a direct ref, so a
/// symbolic PR branch that resolves to its recorded tip is not replaced; it
/// reads as rewritten and refuses with the target unchanged.
#[test]
fn cut_refuses_a_symbolic_pr_branch_at_its_recorded_tip() {
    let contract = cut_fixture("cut_symbolic_recorded_branch", true);
    contract.git(&["symbolic-ref", CUT_PR_REF, "refs/heads/develop"]);
    let record = hand_record(&contract, "feature/topic", &contract.tip(CUT_PR_REF));
    write_cut_record(&contract.fixture, CUT_RECORD, &record).unwrap();
    let develop = contract.tip("refs/heads/develop");
    assert_existing_refusal(&contract, "rewritten");
    assert_eq!(
        contract.git(&["symbolic-ref", CUT_PR_REF]).trim_ascii_end(),
        b"refs/heads/develop"
    );
    assert_eq!(contract.tip("refs/heads/develop"), develop);
}

/// A record ref that names no blob is not a cut record: malformed_record
/// with no line.
#[test]
fn cut_refuses_a_record_ref_that_names_no_blob() {
    let contract = cut_fixture("cut_record_not_a_blob", true);
    contract.git(&["branch", CUT_PR, "develop"]);
    contract.git(&["update-ref", CUT_RECORD, "refs/heads/develop"]);
    let refusal = assert_existing_refusal(&contract, "malformed_record");
    assert_eq!(refusal["record_line"], Value::Null);
    let message = refusal["message"].as_str().unwrap();
    assert!(message.contains("is not a cut record;"), "{message}");
}

/// D-02, D-03: the end of every refusal `--force` overrides.
const FORCE_HINT: &str = "; use --force to replace it, keeping its commits under refs/wsx/backup/";

/// D-02: a record version this wsx does not know refuses as
/// unknown_record_version even with `--force`, which never reads past it.
#[test]
fn cut_refuses_an_unknown_record_version_even_with_force() {
    let contract = cut_fixture("cut_unknown_record_version_force", true);
    contract.git(&["branch", CUT_PR, "develop"]);
    write_cut_record(&contract.fixture, CUT_RECORD, b"wsx-cut 9\n").unwrap();
    let refs_before = contract.cut_local_refs();
    let (object, diagnostic) = contract.cut_with_args(&["--force", CUT_PR], 1);
    assert_eq!(
        object["refusal"]["kind"], "unknown_record_version",
        "{diagnostic}"
    );
    assert_eq!(object["refusal"]["record_version"], "9");
    assert!(
        !object["refusal"]["message"]
            .as_str()
            .unwrap()
            .contains("--force"),
        "{diagnostic}"
    );
    assert_eq!(object["fetched"], false);
    assert_eq!(contract.cut_local_refs(), refs_before);
    assert!(backup_refs(&contract).is_empty());
    contract.cut_temp_is_empty();
}

/// D-02 and 09 D-01: a record version this wsx does not know refuses as
/// unknown_record_version naming it, before the fetch.
#[test]
fn cut_refuses_an_unknown_record_version() {
    let contract = cut_fixture("cut_unknown_record_version", true);
    contract.git(&["branch", CUT_PR, "develop"]);
    write_cut_record(&contract.fixture, CUT_RECORD, b"wsx-cut 9\n").unwrap();
    let refs_before = contract.cut_local_refs();
    let (object, diagnostic) = contract.cut(CUT_PR, 1);
    assert_eq!(
        object["refusal"]["kind"], "unknown_record_version",
        "{diagnostic}"
    );
    assert_eq!(object["refusal"]["record_version"], "9");
    assert_eq!(object["refusal"]["existing"], Value::Null);
    assert_eq!(object["fetched"], false);
    assert_eq!(contract.cut_local_refs(), refs_before);
    contract.cut_temp_is_empty();
}

/// D-01: a cut whose PR branch is the exact recorded result of an earlier
/// cut of this source replays again and replaces the branch and its record
/// in one transaction, writes no backup, and names the old and new tips.
#[test]
fn cut_run_twice_replaces_the_recorded_result() {
    let mut contract = cut_fixture("cut_repeat", true);
    let (first, _) = contract.cut(CUT_PR, 0);
    let old_tip = first["pr_tip"].as_str().unwrap().to_owned();
    cut_commit(&mut contract, &[(b"src/c.txt", b"c\n")], b"feat: add c\n");
    let (second, diagnostic) = contract.cut(CUT_PR, 0);
    assert_eq!(second["outcome"], "cut", "{diagnostic}");
    let new_tip = contract.tip(CUT_PR_REF);
    assert_ne!(new_tip, old_tip);
    assert_eq!(second["replaced_tip"], old_tip.as_str());
    assert_eq!(second["pr_tip"], new_tip.as_str());
    assert_eq!(second["record"], contract.tip(CUT_RECORD));
    assert_ne!(second["record"], first["record"]);
    assert_eq!(second["backup_ref"], Value::Null);
    assert_eq!(second["discarded"], json!([]));
    assert_eq!(second["refusal"], Value::Null);
    assert!(
        contract
            .git(&["for-each-ref", "--format=%(refname)", "refs/wsx/backup/"])
            .is_empty(),
        "a re-cut wrote a backup ref"
    );
    assert!(
        diagnostic.contains(&format!("from {old_tip} to {new_tip}")),
        "{diagnostic}"
    );
    contract.cut_temp_is_empty();
}

/// The reflog message of the forced publish transaction, which carries
/// the backup ref (D-03).
const FORCE_REASON: &str = "wsx cut: force the PR branch, its record and a backup";

/// The prefix of every backup ref name a forced cut of `feature/topic-pr`
/// writes (D-03).
const CUT_BACKUP_PREFIX: &str = "refs/wsx/backup/feature/topic-pr@";

/// Whether `stamp` is UTC basic ISO 8601 to the second: 8 digits, `T`, 6
/// digits, `Z` (D-03).
fn is_backup_stamp(stamp: &str) -> bool {
    let bytes = stamp.as_bytes();
    bytes.len() == 16
        && bytes[..8].iter().all(u8::is_ascii_digit)
        && bytes[8] == b'T'
        && bytes[9..15].iter().all(u8::is_ascii_digit)
        && bytes[15] == b'Z'
}

/// Every ref under `refs/wsx/backup/` with its id, in ref order.
fn backup_refs(contract: &Contract) -> Vec<(String, String)> {
    let listed = contract.git(&[
        "for-each-ref",
        "--format=%(refname) %(objectname)",
        "refs/wsx/backup/",
    ]);
    String::from_utf8(listed)
        .unwrap()
        .lines()
        .map(|line| {
            let (name, id) = line.split_once(' ').unwrap();
            (name.to_owned(), id.to_owned())
        })
        .collect()
}

/// D-02, D-03: `--force` replaces a PR branch made by hand, which has no
/// cut record, with the new replay and keeps its old tip under exactly one
/// backup ref named `refs/wsx/backup/<pr-branch>@<YYYYMMDDTHHMMSSZ>`.
#[test]
fn cut_force_replaces_a_branch_and_keeps_a_backup() {
    let contract = cut_fixture("cut_force_backup", true);
    let old_tip = commit_on(&contract, "refs/heads/develop", "feat: made by hand");
    contract.git(&["update-ref", CUT_PR_REF, &old_tip]);
    let (object, diagnostic) = contract.cut_with_args(&["--force", CUT_PR], 0);
    assert_eq!(object["outcome"], "cut", "{diagnostic}");
    let new_tip = contract.tip(CUT_PR_REF);
    assert_ne!(new_tip, old_tip);
    assert_eq!(object["pr_tip"], new_tip.as_str());
    assert_eq!(object["record"], contract.tip(CUT_RECORD));
    assert_eq!(object["replaced_tip"], old_tip.as_str());
    let backups = backup_refs(&contract);
    assert_eq!(backups.len(), 1, "{backups:?}");
    let (name, id) = &backups[0];
    let stamp = name
        .strip_prefix(CUT_BACKUP_PREFIX)
        .unwrap_or_else(|| panic!("{name} is not a backup of {CUT_PR}"));
    assert!(is_backup_stamp(stamp), "{name}");
    assert_eq!(id, &old_tip);
    assert_eq!(object["backup_ref"], name.as_str());
    contract.cut_temp_is_empty();
}

/// The `first` of a `git_wrapper` on the forced publish transaction: fail
/// before git reads the transaction.
const FORCE_TRANSACTION_FAILS: &str =
    "printf '%s\\n' 'fixture failed the transaction' >&2; exit 61";

/// A first cut, then two reviewer commits on top of its PR tip, then the
/// source commit rewritten: its file gets new content and the commit is
/// amended, so the forced replay's commit differs in tree from the first
/// replay's (an unchanged source replayed within the same second would
/// reproduce the old replay id). The ids of the second reviewer commit, the
/// first and the first cut's PR tip, in rev-list order.
fn force_discard_fixture(contract: &mut Contract) -> [String; 3] {
    let (first, _) = contract.cut(CUT_PR, 0);
    let old_replay = first["pr_tip"].as_str().unwrap().to_owned();
    let fixup = commit_on(contract, &old_replay, "fix: review fixup");
    let second = commit_on(contract, &fixup, "fix: second fixup");
    contract.git(&["update-ref", CUT_PR_REF, &second]);
    contract
        .fixture
        .write(CUT_SOURCE, B_FILE.0, b"b rewritten\n")
        .unwrap();
    contract.cut_git(&["commit", "-q", "-a", "--amend", "--no-edit"]);
    [second, fixup, old_replay]
}

/// The stderr block a forced cut prints before its publish transaction,
/// naming each commit reachable from the old tip and not from the new
/// replay, with its subject.
fn force_discard_block(discarded: &[String; 3]) -> String {
    let [second, fixup, old_replay] = discarded;
    format!(
        "wsx cut: --force discards 3 commits from {CUT_PR}:\n\
         wsx cut:   {second} fix: second fixup\n\
         wsx cut:   {fixup} fix: review fixup\n\
         wsx cut:   {old_replay} feat: add b\n"
    )
}

/// D-03: before it publishes, `--force` prints every commit it discards:
/// with the publish transaction failing, the block is already on stderr.
/// The forced cut then reports them in rev-list order in `discarded`, with
/// the backup ref and the replaced tip, and the verdict names the backup.
#[test]
fn cut_force_lists_the_commits_it_discards() {
    let mut contract = cut_fixture("cut_force_discards", true);
    let discarded = force_discard_fixture(&mut contract);
    let block = force_discard_block(&discarded);
    let input = contract.git_wrapper(FORCE_REASON, FORCE_TRANSACTION_FAILS);
    let (failed, diagnostic) = contract.cut_wrapped(&input, &["--force"], 6);
    assert_eq!(failed["error"]["kind"], "git_failed", "{diagnostic}");
    assert!(
        diagnostic.contains(&block),
        "the block precedes the publish transaction:\n{diagnostic}"
    );

    let input = contract.git_wrapper(
        "log --no-walk=unsorted",
        r#"case " $* " in *" --stdin "*) ;; *) exit 62 ;; esac"#,
    );
    let (object, diagnostic) = contract.cut_wrapped(&input, &["--force"], 0);
    assert_eq!(object["outcome"], "cut", "{diagnostic}");
    assert_eq!(object["discarded"], json!(discarded), "{diagnostic}");
    assert_eq!(object["replaced_tip"], discarded[0].as_str());
    let backups = backup_refs(&contract);
    assert_eq!(backups.len(), 1, "{backups:?}");
    let (name, id) = &backups[0];
    assert_eq!(id, &discarded[0]);
    assert_eq!(object["backup_ref"], name.as_str());
    let at = |text: &str| {
        diagnostic
            .find(text)
            .unwrap_or_else(|| panic!("no {text:?} in:\n{diagnostic}"))
    };
    assert!(
        at(&block) < at("wsx cut: replaced "),
        "the block precedes the verdict:\n{diagnostic}"
    );
    at(&format!(
        "wsx cut: backup {name} holds the old tip {}\n",
        discarded[0]
    ));
    contract.cut_temp_is_empty();
}

/// D-03: the backup ref is written in the publish transaction: when that
/// transaction fails, the PR branch and its record keep their values and
/// no ref exists under `refs/wsx/backup/`.
#[test]
fn cut_force_writes_the_backup_in_the_publish_transaction() {
    let mut contract = cut_fixture("cut_force_atomic", true);
    let discarded = force_discard_fixture(&mut contract);
    let record = contract.tip(CUT_RECORD);
    let refs_before = contract.cut_local_refs();
    let input = contract.git_wrapper(FORCE_REASON, FORCE_TRANSACTION_FAILS);
    let (object, diagnostic) = contract.cut_wrapped(&input, &["--force"], 6);
    assert_eq!(object["error"]["kind"], "git_failed", "{diagnostic}");
    assert!(
        diagnostic.contains("fixture failed the transaction"),
        "{diagnostic}"
    );
    assert_eq!(contract.tip(CUT_PR_REF), discarded[0]);
    assert_eq!(contract.tip(CUT_RECORD), record);
    assert_eq!(contract.cut_local_refs(), refs_before);
    assert!(backup_refs(&contract).is_empty(), "{diagnostic}");
}

/// D-01: `--force` on the exact recorded result is the plain replace: it
/// names the replaced tip and writes no backup ref.
#[test]
fn cut_force_on_the_recorded_result_writes_no_backup() {
    let contract = cut_fixture("cut_force_recorded_result", true);
    let (first, _) = contract.cut(CUT_PR, 0);
    let (second, diagnostic) = contract.cut_with_args(&["--force", CUT_PR], 0);
    assert_eq!(second["outcome"], "cut", "{diagnostic}");
    assert_eq!(second["replaced_tip"], first["pr_tip"]);
    assert_eq!(second["backup_ref"], Value::Null);
    assert_eq!(second["discarded"], json!([]));
    assert!(backup_refs(&contract).is_empty());
    assert!(!diagnostic.contains("discards"), "{diagnostic}");
    contract.cut_temp_is_empty();
}

fn assert_cut_branch_blocked(contract: &Contract, name: &str, blocker: &str) {
    let before = contract.cut_local_refs();
    let (object, _) = contract.cut(name, 1);
    assert_eq!(object["refusal"]["kind"], "pr_branch_blocked");
    assert!(
        object["refusal"]["message"]
            .as_str()
            .unwrap()
            .contains(blocker)
    );
    assert_eq!(contract.cut_local_refs(), before);
    contract.cut_temp_is_empty();
}

#[test]
fn cut_refuses_a_name_nested_inside_a_branch() {
    let contract = cut_fixture("cut_blocked_child", true);
    assert_cut_branch_blocked(&contract, "feature/topic/pr", "feature/topic");
}

#[test]
fn cut_refuses_a_name_a_branch_nests_inside() {
    let contract = cut_fixture("cut_blocked_parent", true);
    contract.git(&["branch", "feature/topic-pr/old", "develop"]);
    assert_cut_branch_blocked(&contract, CUT_PR, "feature/topic-pr/old");
}

fn cut_cases(prefix: &str) -> Vec<NamedCase> {
    let mut success = cut_contract(&format!("{prefix}_cut_success"));
    success.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    success.fixture.write(WORK, b"src/b.txt", b"b\n").unwrap();
    success.fixture.commit(WORK, b"feat: add b\n").unwrap();
    let mut leftover = cut_contract(&format!("{prefix}_cut_leftover"));
    leftover.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    leftover.fixture.write(WORK, b"src/b.txt", b"b\n").unwrap();
    leftover.fixture.commit(WORK, b"feat: add b\n").unwrap();
    leftover.add_cut_leftover();
    let mut stale = cut_contract(&format!("{prefix}_cut_stale_record"));
    stale.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    stale.fixture.write(WORK, b"src/b.txt", b"b\n").unwrap();
    stale.fixture.commit(WORK, b"feat: add b\n").unwrap();
    write_cut_record(&stale.fixture, CUT_RECORD_CHILD, b"old cut record\n").unwrap();
    let dirty = cut_contract(&format!("{prefix}_cut_dirty"));
    dirty.fixture.write(WORK, b"src/a.txt", b"dirty\n").unwrap();
    let mut merging = cut_contract(&format!("{prefix}_cut_merging"));
    merging.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    merging.fixture.write(WORK, b"src/b.txt", b"b\n").unwrap();
    merging.fixture.commit(WORK, b"feat: add b\n").unwrap();
    start_cut_merge(&mut merging, WORK, false);
    let mut conflict = cut_contract(&format!("{prefix}_cut_conflicting"));
    conflict.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    cut_conflict_changes(&mut conflict.fixture, WORK);
    let mut unsupported = cut_contract(&format!("{prefix}_cut_unsupported_merge"));
    cut_side_branch(&mut unsupported, "other", b"src/other.txt");
    unsupported.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    unsupported
        .fixture
        .write(WORK, b"src/b.txt", b"b\n")
        .unwrap();
    unsupported.git(&["add", "--", "src/b.txt"]);
    unsupported
        .fixture
        .git_tick(WORK, ["commit", "--quiet", "-m", "feat: add b"])
        .unwrap();
    unsupported
        .fixture
        .git_tick(WORK, ["merge", "--quiet", "--no-ff", "--no-edit", "other"])
        .unwrap();
    let mut skipped = cut_contract(&format!("{prefix}_cut_skipped"));
    skipped.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    skipped
        .fixture
        .write(WORK, b".planning/plan.md", b"private\n")
        .unwrap();
    skipped.fixture.commit(WORK, b"docs: add plan\n").unwrap();
    skipped.fixture.write(WORK, b"src/b.txt", b"b\n").unwrap();
    skipped
        .fixture
        .commit(WORK, b"feat: add b from the source\n")
        .unwrap();
    skipped.fixture.write(WORK, b"src/c.txt", b"c\n").unwrap();
    skipped.fixture.commit(WORK, b"feat: add c\n").unwrap();
    skipped
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/b.txt", b"b\n")?;
            fixture.commit(clone, b"feat: add b from integration\n")
        })
        .unwrap();
    let missing = cut_contract(&format!("{prefix}_cut_missing"));
    missing.unset_source_branch();
    missing.git(&["branch", "-m", "workspace/dev", "dev-notes"]);
    let mut renamed = cut_contract(&format!("{prefix}_cut_personal_rename"));
    renamed.add_file(CUT_PERSONAL_NOTE.as_bytes());
    renamed.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    move_file(&mut renamed, WORK, CUT_PERSONAL_NOTE, CUT_SHARED_NOTE);
    let mut modified = contract_with(
        &format!("{prefix}_cut_modified"),
        cut_repo_config().with_manifest_entry(ManifestKind::Modified, b"README.md"),
    );
    modified.git(&["checkout", "--quiet", "-b", "feature/topic"]);
    modified
        .fixture
        .write(WORK, b"README.md", CUT_CHANGED_README)
        .unwrap();
    modified
        .fixture
        .commit(WORK, b"docs: update readme\n")
        .unwrap();
    [
        ("cut", success, 0),
        ("leftover_removed", leftover, 0),
        ("stale_record_removed", stale, 0),
        ("refused", dirty, 1),
        ("merge_in_progress", merging, 1),
        ("conflicting", conflict, 1),
        ("unsupported_merge", unsupported, 1),
        ("skipped", skipped, 0),
        ("not_configured", missing, 3),
        ("personal_rename", renamed, 1),
        ("modified_path", modified, 0),
    ]
    .into_iter()
    .map(|(name, contract, exit)| {
        (
            name,
            JsonCase {
                input: CaseInput {
                    args: vec![CUT_PR.into()],
                    ..CaseInput::default()
                },
                ..JsonCase::new(contract, exit)
            },
        )
    })
    .collect()
}

/// A fixture and the scenario tree holding it, removed when this is dropped
/// (fields drop in order, so the fixture goes first).
struct Contract {
    fixture: Fixture,
    _dirs: ScenarioDirs,
}

/// The devflow preset in its own `harness-contract-<name>-` tree.
fn contract(name: &str) -> Contract {
    contract_with(name, RepoConfig::devflow())
}

/// `config` in its own `harness-contract-<name>-` tree.
fn contract_with(name: &str, config: RepoConfig) -> Contract {
    let dirs = ScenarioDirs::new("contract", name).unwrap_or_else(|err| panic!("{err}"));
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture = Fixture::new(&dirs, env, config).unwrap_or_else(|err| panic!("{err}"));
    Contract {
        fixture,
        _dirs: dirs,
    }
}

impl Contract {
    /// Runs git in `work` and returns its stdout; a failing git fails the test.
    fn git(&self, args: &[&str]) -> Vec<u8> {
        self.fixture
            .git_ok(WORK, args)
            .unwrap_or_else(|err| panic!("{err}"))
    }

    /// The commit `full_ref` names, as hex.
    fn tip(&self, full_ref: &str) -> String {
        let out = self.git(&["rev-parse", "--verify", full_ref]);
        String::from_utf8(out)
            .expect("rev-parse prints hex")
            .trim_end()
            .to_owned()
    }

    /// The workspace branch gains `path` in a commit of its own.
    fn add_file(&mut self, path: &[u8]) {
        self.fixture
            .write(WORK, path, b"personal\n")
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(WORK, b"chore(ws): add a personal file\n")
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// Unsets `wsx.sourceBranch`, and checks git no longer answers it.
    fn unset_source_branch(&self) {
        self.git(&["config", "--local", "--unset", "wsx.sourceBranch"]);
        let get = self
            .fixture
            .git(WORK, ["config", "--get", "wsx.sourceBranch"])
            .unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            (get.status.code(), get.stdout.escape_ascii().to_string()),
            (Some(1), String::new()),
            "wsx.sourceBranch is still set after --unset"
        );
    }

    /// Sets `wsx.sourceBranch` to `branch`, and checks git answers it.
    fn set_source_branch(&self, branch: &str) {
        self.git(&["config", "--local", "wsx.sourceBranch", branch]);
        let got = self.git(&["config", "--get", "wsx.sourceBranch"]);
        assert_eq!(got, format!("{branch}\n").into_bytes(), "wsx.sourceBranch");
    }

    /// Runs the built `wsx` with `args` in `work`, in the fixture's
    /// environment.
    fn wsx(&self, args: &[&str]) -> Output {
        command(WSX, &self.fixture.checkout(WORK), &self.fixture.env)
            .args(args)
            .output()
            .expect("spawn the wsx binary")
    }

    /// Runs the built `wsx` with `argv` in `work`, in the fixture's
    /// environment, as `run_wsx_in` does.
    fn run_wsx(&self, argv: &[OsString], input: &CaseInput) -> Output {
        run_wsx_in(&self.fixture.checkout(WORK), &self.fixture.env, argv, input)
    }

    /// Runs `wsx <name> <input.args>`, then `--json` when `json`, with
    /// `input`'s stdin and variables (`run_wsx`).
    fn wsx_with(&self, name: &str, input: &CaseInput, json: bool) -> Output {
        let mut argv: Vec<OsString> = vec![name.into()];
        argv.extend(input.args.iter().cloned());
        if json {
            argv.push("--json".into());
        }
        self.run_wsx(&argv, input)
    }

    /// The URL `git remote get-url origin` prints in `work`, as git hands it
    /// to a pre-push hook.
    fn origin_url(&self) -> OsString {
        let mut url = self.git(&["remote", "get-url", "origin"]);
        assert_eq!(url.pop(), Some(b'\n'), "get-url ends in a newline");
        OsString::from_vec(url)
    }

    /// One pre-push stdin line: `local_ref`'s tip pushed to `remote_ref`, a
    /// ref the remote lacks (all zeros).
    fn push_line(&self, local_ref: &str, remote_ref: &str) -> Vec<u8> {
        let tip = self.tip(local_ref);
        let zero = "0".repeat(tip.len());
        format!("{local_ref} {tip} {remote_ref} {zero}\n").into_bytes()
    }

    /// The input of `wsx pre-push origin <url>` for one stdin line pushing
    /// `local_ref` to `remote_ref` as a new ref.
    fn pre_push_input(&self, local_ref: &str, remote_ref: &str) -> CaseInput {
        CaseInput {
            args: vec!["origin".into(), self.origin_url()],
            stdin: self.push_line(local_ref, remote_ref),
            ..CaseInput::default()
        }
    }
}

/// Runs the built `wsx` with `argv` in `cwd`, in `env` plus `input.env` on
/// the child, with `input.stdin` on its stdin, holding the sync lock of
/// `cwd`'s repository until wsx exits when `input.hold_sync_lock` is set. A
/// wsx that exits without reading stdin closes the pipe, which is not a
/// failure.
fn run_wsx_in(cwd: &Path, env: &Env, argv: &[OsString], input: &CaseInput) -> Output {
    let _lock = input.hold_sync_lock.then(|| hold_sync_lock(cwd, env));
    let mut child = command(WSX, cwd, env);
    child
        .args(argv)
        .envs(input.env.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut process = child.spawn().expect("spawn the wsx binary");
    let mut pipe = process.stdin.take().expect("wsx's stdin pipe");
    let stdin = input.stdin.clone();
    let writer = std::thread::spawn(move || match pipe.write_all(&stdin) {
        Err(err) if err.kind() != ErrorKind::BrokenPipe => Err(err),
        _ => Ok(()),
    });
    let output = process.wait_with_output().expect("wait for wsx");
    writer
        .join()
        .expect("the stdin writer panicked")
        .expect("write wsx's stdin");
    output
}

/// Opens `<git common dir>/wsx/sync.lock` of the repository at `cwd`
/// (creating it), the common dir as `git rev-parse --path-format=absolute
/// --git-common-dir` prints it there in `env`, and takes the lock without
/// waiting. Panics naming the path when the common dir is not absolute or
/// the lock is not taken. The lock is held until the file is dropped.
fn hold_sync_lock(cwd: &Path, env: &Env) -> fs::File {
    let output = command("git", cwd, env)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .expect("spawn git rev-parse");
    assert!(
        output.status.success(),
        "git rev-parse --git-common-dir in {}: {}",
        cwd.display(),
        stderr(&output)
    );
    let mut common = output.stdout;
    assert_eq!(common.pop(), Some(b'\n'), "rev-parse ends in a newline");
    let common = PathBuf::from(OsString::from_vec(common));
    assert!(
        common.is_absolute(),
        "the git common dir {} is not absolute",
        common.display()
    );
    let dir = common.join("wsx");
    fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
    let lock = dir.join("sync.lock");
    let file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock)
        .unwrap_or_else(|err| panic!("open {}: {err}", lock.display()));
    file.try_lock()
        .unwrap_or_else(|err| panic!("the sync lock {} was not taken: {err}", lock.display()));
    file
}

/// What one run of wsx gets besides its command name and `--json`.
#[derive(Clone, Debug, Default)]
struct CaseInput {
    /// The arguments after the command name, besides `--json`.
    args: Vec<OsString>,
    /// The bytes on wsx's stdin.
    stdin: Vec<u8>,
    /// Variables set on the child (never on the test process).
    env: Vec<(OsString, OsString)>,
    /// Whether the harness holds the sync lock of the case's repository
    /// while wsx runs (`run_wsx_in`).
    hold_sync_lock: bool,
}

/// The preset whose workspace branch adds the undeclared `notes/todo.md`.
fn with_note(name: &str) -> Contract {
    let mut contract = contract(name);
    contract.add_file(b"notes/todo.md");
    contract
}

/// The preset with `wsx.sourceBranch` unset and a second candidate,
/// `workspace/other`.
fn two_candidates(name: &str) -> Contract {
    let contract = contract(name);
    contract.unset_source_branch();
    contract.git(&["branch", "workspace/other"]);
    contract
}

/// `output`'s stderr, for assertions on prose.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The whole of `output`'s stdout as one JSON object followed by one
/// newline; anything else fails the test, showing stdout escaped.
fn one_object(output: &Output) -> Map<String, Value> {
    let shown = output.stdout.escape_ascii().to_string();
    let newlines = output.stdout.iter().filter(|byte| **byte == b'\n').count();
    assert!(
        output.stdout.ends_with(b"\n") && newlines == 1,
        "stdout is not one line ending in a newline: {shown}"
    );
    match serde_json::from_slice::<Value>(&output.stdout) {
        Ok(Value::Object(object)) => object,
        Ok(other) => panic!("stdout is JSON but not an object: {other}"),
        Err(err) => panic!("stdout is not one JSON value ({err}): {shown}"),
    }
}

/// `object` names `spec` and its schema version.
fn assert_envelope(object: &Map<String, Value>, spec: &CommandSpec) {
    assert_eq!(object.get("command"), Some(&json!(spec.name)), "command");
    assert_eq!(
        object.get("schema_version"),
        Some(&json!(spec.schema_version)),
        "schema_version"
    );
}

/// The `check` entry of `COMMANDS`.
fn check_spec() -> &'static CommandSpec {
    COMMANDS
        .iter()
        .find(|spec| spec.id == CommandId::Check)
        .expect("COMMANDS has check")
}

/// The `pre-push` entry of `COMMANDS`.
fn pre_push_spec() -> &'static CommandSpec {
    COMMANDS
        .iter()
        .find(|spec| spec.id == CommandId::PrePush)
        .expect("COMMANDS has pre-push")
}

/// A failure object: the envelope and `error` only; returns `error`.
fn failure(object: &Map<String, Value>) -> &Map<String, Value> {
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["command", "error", "schema_version"], "failure keys");
    object["error"].as_object().expect("error is an object")
}

/// An undeclared path: exit 1, one object with the D-11 fields and the
/// problem, no `error`; the problem and the verdict go to stderr.
#[test]
fn check_json_reports_problems_as_one_object() {
    let contract = with_note("reports_problems");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_envelope(&object, check_spec());
    assert_eq!(object.get("configured"), Some(&json!(true)));
    assert_eq!(
        object.get("workspace"),
        Some(&json!({
            "branch": "workspace/dev",
            "tip": contract.tip("refs/heads/workspace/dev"),
        }))
    );
    assert_eq!(
        object.get("integration"),
        Some(&json!({
            "branch": "develop",
            "ref": "refs/remotes/origin/develop",
            "tip": contract.tip("refs/remotes/origin/develop"),
        }))
    );
    assert_eq!(
        object.get("problems"),
        Some(&json!([
            {"kind": "undeclared_added", "path": "notes/todo.md", "detail": null}
        ]))
    );
    assert!(!object.contains_key("error"), "a problem is not an error");
    let err = stderr(&output);
    assert!(
        err.contains("undeclared workspace-only path: notes/todo.md"),
        "stderr: {err}"
    );
    assert!(
        err.contains("wsx check: 1 problem between workspace/dev and refs/remotes/origin/develop"),
        "stderr: {err}"
    );
}

/// The preset: exit 0, `problems` present and empty, the verdict on stderr.
#[test]
fn check_json_passes_as_one_object() {
    let contract = contract("passes");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_envelope(&object, check_spec());
    assert_eq!(object.get("problems"), Some(&json!([])));
    assert!(!object.contains_key("error"));
    let err = stderr(&output);
    assert!(
        err.contains(
            "wsx check: every difference between workspace/dev and refs/remotes/origin/develop is declared"
        ),
        "stderr: {err}"
    );
}

/// Without `--json` the verdict goes to stdout: to a pipe whose read end is
/// already closed, the failed write is reported on stderr and exits 6, the
/// operating-system failure it is, never a panic.
#[test]
fn check_verdict_to_a_closed_stdout_exits_git_failed() {
    let contract = contract("closed-stdout");
    let (reader, writer) = std::io::pipe().expect("create a pipe");
    drop(reader);
    let output = command(WSX, &contract.fixture.checkout(WORK), &contract.fixture.env)
        .arg("check")
        .stdout(writer)
        .output()
        .expect("spawn the wsx binary");
    let err = stderr(&output);
    assert!(
        err.contains("wsx: cannot write the verdict to stdout: "),
        "the failed write is reported on stderr, got {err:?}"
    );
    assert!(!err.contains("panicked"), "wsx panicked: {err:?}");
    assert_eq!(output.status.code(), Some(6), "stderr: {err}");
}

/// The hooks object of a run whose stdout is one object.
fn hooks_object(output: &Output) -> Value {
    one_object(output)
        .get("hooks")
        .cloned()
        .unwrap_or_else(|| panic!("no hooks key: {}", output.stdout.escape_ascii()))
}

/// No `core.hooksPath`: exit 0, and the hooks object says it is not set.
#[test]
fn check_json_hooks_not_set() {
    let contract = contract("hooks_not_set");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        hooks_object(&output),
        json!({"path": null, "checked": false, "reason": "core.hooksPath is not set"})
    );
    assert!(
        !stderr(&output).contains("core.hooksPath"),
        "stderr: {}",
        stderr(&output)
    );
}

/// `core.hooksPath` naming a directory at the tip, holding a 100755 hook:
/// exit 0, the hooks object names the directory as checked, and the
/// object writes `hooks` before `problems`.
#[test]
fn check_json_hooks_checked() {
    let mut contract = contract("hooks_checked");
    let hook = b".planning/hooks/pre-push";
    contract
        .fixture
        .write(WORK, hook, b"#!/bin/sh\nexit 0\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let full = contract
        .fixture
        .checkout(WORK)
        .join(".planning/hooks/pre-push");
    fs::set_permissions(&full, fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|err| panic!("chmod {}: {err}", full.display()));
    contract
        .fixture
        .commit(WORK, b"chore(ws): add a pre-push hook\n")
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        contract.git(&[
            "ls-tree",
            "--format=%(objectmode)",
            "HEAD",
            "--",
            ".planning/hooks/pre-push"
        ]),
        b"100755\n"
    );
    contract.git(&["config", "core.hooksPath", ".planning/hooks"]);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        hooks_object(&output),
        json!({"path": ".planning/hooks", "checked": true, "reason": null})
    );
    let text = String::from_utf8_lossy(&output.stdout);
    let hooks_at = text.find("\"hooks\"").expect("hooks key");
    let problems_at = text.find("\"problems\"").expect("problems key");
    assert!(hooks_at < problems_at, "hooks after problems: {text}");
}

/// Deletes the loose object `id` from the fixture's object store, as a
/// partial clone lacks a blob it never checked out, and checks git no longer
/// has it.
fn lose_object(contract: &Contract, id: &str) {
    let objects = contract.git(&["rev-parse", "--git-path", "objects"]);
    let objects = String::from_utf8(objects).expect("a UTF-8 path");
    let loose = contract
        .fixture
        .checkout(WORK)
        .join(objects.trim_end())
        .join(&id[..2])
        .join(&id[2..]);
    fs::remove_file(&loose).unwrap_or_else(|err| panic!("remove {}: {err}", loose.display()));
    let probe = contract
        .fixture
        .git(WORK, ["cat-file", "-e", id])
        .unwrap_or_else(|err| panic!("{err}"));
    assert_ne!(probe.status.code(), Some(0), "git still has {id}");
}

/// `.planning/hooks` as `core.hooksPath` holding a 100755 `pre-push`, the
/// 100755 file `.planning/run`, and the symlink `link` whose link text is
/// `text`, all committed; returns the id of `link`'s blob.
fn hooks_and_a_symlink(contract: &mut Contract, link: &str, text: &str) -> String {
    for path in [".planning/hooks/pre-push", ".planning/run"] {
        contract
            .fixture
            .write(WORK, path.as_bytes(), b"#!/bin/sh\nexit 0\n")
            .unwrap_or_else(|err| panic!("{err}"));
        let full = contract.fixture.checkout(WORK).join(path);
        fs::set_permissions(&full, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|err| panic!("chmod {}: {err}", full.display()));
    }
    let full = contract.fixture.checkout(WORK).join(link);
    std::os::unix::fs::symlink(text, &full)
        .unwrap_or_else(|err| panic!("symlink {}: {err}", full.display()));
    contract
        .fixture
        .commit(WORK, b"chore(ws): add hooks and a symlink\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["config", "core.hooksPath", ".planning/hooks"]);
    let id = contract.git(&["rev-parse", "--verify", &format!("HEAD:{link}")]);
    String::from_utf8(id).expect("hex").trim_end().to_owned()
}

/// A symlink outside the hooks directory whose blob the object store lacks,
/// as in a partial clone: no hook needs its link text, so the check passes
/// with the hooks checked, never `object_missing`.
#[test]
fn check_passes_with_a_missing_symlink_blob_outside_the_hooks() {
    let mut contract = contract("missing_symlink_blob");
    let id = hooks_and_a_symlink(&mut contract, ".planning/link", "run");
    lose_object(&contract, &id);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        hooks_object(&output),
        json!({"path": ".planning/hooks", "checked": true, "reason": null})
    );
}

/// A hook that is a symlink whose blob the object store lacks: that hook is
/// a `hook_not_executable` problem saying its link text was not read, exit 1.
#[test]
fn check_reports_a_hook_symlink_whose_blob_is_missing() {
    let mut contract = contract("missing_hook_symlink_blob");
    let id = hooks_and_a_symlink(&mut contract, ".planning/hooks/pre-commit", "../run");
    lose_object(&contract, &id);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let problems = one_object(&output)
        .get("problems")
        .cloned()
        .expect("a problems key");
    assert_eq!(
        problems[0]["kind"],
        json!("hook_not_executable"),
        "{problems}"
    );
    assert_eq!(
        problems[0]["path"],
        json!(".planning/hooks/pre-commit"),
        "{problems}"
    );
    let detail = problems[0]["detail"].as_str().expect("a detail");
    assert!(
        detail.contains("the link text of .planning/hooks/pre-commit was not read"),
        "{detail}"
    );
    assert_eq!(problems.as_array().map(Vec::len), Some(1), "{problems}");
}

/// `core.hooksPath` relative but naming no directory at the tip: exit 0, the
/// hooks object gives the value and the reason, and stderr says it.
#[test]
fn check_json_hooks_not_in_the_tree() {
    let contract = contract("hooks_not_in_the_tree");
    contract.git(&["config", "core.hooksPath", "missing/hooks"]);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let reason = "missing/hooks is not a directory at the tip of workspace/dev";
    assert_eq!(
        hooks_object(&output),
        json!({"path": "missing/hooks", "checked": false, "reason": reason})
    );
    let err = stderr(&output);
    assert!(
        err.contains(&format!(
            "wsx check: core.hooksPath missing/hooks is not checked: {reason}"
        )),
        "stderr: {err}"
    );
}

/// A path that is not UTF-8 is its hex; a path holding a newline is a JSON
/// string; problems keep path-byte order (`a` before 0xFF).
#[test]
fn check_json_encodes_a_non_utf8_path_as_hex() {
    let mut contract = contract("non_utf8_path");
    contract.add_file(b"\xff.md");
    contract.add_file(b"a\nb.md");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let paths: Vec<&Value> = object["problems"]
        .as_array()
        .expect("problems is an array")
        .iter()
        .map(|problem| &problem["path"])
        .collect();
    assert_eq!(paths, [&json!("a\nb.md"), &json!({"hex": "ff2e6d64"})]);
}

/// Two candidates and no `wsx.sourceBranch`: exit 3, one failure object
/// naming both; the message on stderr.
#[test]
fn check_json_failure_is_one_object() {
    let contract = two_candidates("failure");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_envelope(&object, check_spec());
    let error = failure(&object);
    assert_eq!(error.get("kind"), Some(&json!("workspace_candidates")));
    assert_eq!(error.get("exit_code"), Some(&json!(3)));
    let message = error["message"].as_str().expect("message is a string");
    assert!(message.contains("workspace/dev"), "message: {message}");
    assert!(message.contains("workspace/other"), "message: {message}");
    assert!(
        stderr(&output).starts_with("wsx check: "),
        "stderr: {}",
        stderr(&output)
    );
}

/// D-04: no `wsx.sourceBranch` and one candidate: the check runs against it,
/// reports `configured` false and says so on stderr; with the key set
/// (control) it reports `configured` true and no such line.
#[test]
fn check_in_an_unconfigured_repo_checks_the_one_candidate() {
    let contract = contract("one_candidate");
    contract.unset_source_branch();
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("configured"), Some(&json!(false)));
    assert_eq!(object["workspace"]["branch"], json!("workspace/dev"));
    let err = stderr(&output);
    assert!(err.contains("wsx.sourceBranch is not set"), "stderr: {err}");
    assert!(err.contains("workspace/dev"), "stderr: {err}");
    assert!(err.contains("run wsx init"), "stderr: {err}");

    contract.set_source_branch("workspace/dev");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(one_object(&output).get("configured"), Some(&json!(true)));
    let err = stderr(&output);
    assert!(
        !err.contains("wsx.sourceBranch is not set"),
        "stderr: {err}"
    );
}

/// No `wsx.sourceBranch` and no candidate: exit 3, nothing on stdout
/// without `--json`, and with it one failure object saying to run wsx init.
#[test]
fn check_with_no_workspace_branch_is_not_configured() {
    let contract = contract("no_candidate");
    contract.unset_source_branch();
    contract.git(&["branch", "-m", "workspace/dev", "dev-notes"]);
    let listed = contract.git(&[
        "for-each-ref",
        "refs/heads/workspace/",
        "refs/heads/personal/",
    ]);
    assert_eq!(listed.escape_ascii().to_string(), "", "a candidate is left");

    let plain = contract.wsx(&["check"]);
    assert_eq!(plain.status.code(), Some(3), "stderr: {}", stderr(&plain));
    assert_eq!(
        plain.stdout.escape_ascii().to_string(),
        "",
        "stdout without --json"
    );
    assert!(
        stderr(&plain).starts_with("wsx check: "),
        "stderr: {}",
        stderr(&plain)
    );

    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_envelope(&object, check_spec());
    let error = failure(&object);
    assert_eq!(error.get("kind"), Some(&json!("workspace_candidates")));
    assert_eq!(error.get("exit_code"), Some(&json!(3)));
    let message = error["message"].as_str().expect("message is a string");
    assert!(message.contains("Run wsx init"), "message: {message}");
    assert!(
        stderr(&output).starts_with("wsx check: "),
        "stderr: {}",
        stderr(&output)
    );
}

/// D-05: no `wsx.sourceBranch`, candidates `workspace/dev` and
/// `workspace/other`, and `workspace/other` recorded under `refs/wsx/new/`:
/// the recorded branch is no candidate, so check infers `workspace/dev`.
#[test]
fn check_skips_a_recorded_workspace_branch() {
    let contract = two_candidates("recorded_candidate");
    contract.git(&[
        "update-ref",
        "refs/wsx/new/workspace/other",
        "refs/heads/workspace/other",
    ]);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("configured"), Some(&json!(false)));
    assert_eq!(object["workspace"]["branch"], json!("workspace/dev"));
}

/// No `wsx.sourceBranch`, candidates `workspace/dev` and `workspace/other`
/// and nothing recorded: exit 3, `workspace_candidates` naming both.
#[test]
fn check_lists_an_unrecorded_second_candidate() {
    let contract = two_candidates("unrecorded_candidate");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let error = failure(&object);
    assert_eq!(error.get("kind"), Some(&json!("workspace_candidates")));
    let message = error["message"].as_str().expect("message is a string");
    assert!(message.contains("workspace/dev"), "message: {message}");
    assert!(message.contains("workspace/other"), "message: {message}");
}

#[test]
fn check_skips_a_branch_with_a_cut_record() {
    let contract = contract("cut_record_candidate");
    contract.unset_source_branch();
    let baseline = contract.wsx(&["check", "--json"]);
    assert_eq!(
        baseline.status.code(),
        Some(0),
        "stderr: {}",
        stderr(&baseline)
    );
    let baseline = one_object(&baseline);
    assert_eq!(baseline["workspace"]["branch"], json!("workspace/dev"));

    contract.git(&["branch", "workspace/dev-x-pr"]);
    let id = contract.git(&["hash-object", "-w", "--stdin"]);
    let id = std::str::from_utf8(&id).expect("hash-object prints hex");
    let record = "refs/wsx/cut/workspace/dev-x-pr";
    contract.git(&["update-ref", record, id.trim_end()]);
    assert_eq!(contract.git(&["cat-file", "-t", record]), b"blob\n");

    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object["configured"], json!(false));
    assert_eq!(
        object["workspace"]["branch"],
        baseline["workspace"]["branch"]
    );
}

#[test]
fn check_skips_a_branch_whose_cut_record_has_an_unknown_version() {
    let contract = contract("unknown_cut_record_candidate");
    contract.unset_source_branch();
    contract.git(&["branch", "workspace/dev-x-pr"]);
    let ambiguous = contract.wsx(&["check", "--json"]);
    assert_eq!(
        ambiguous.status.code(),
        Some(3),
        "stderr: {}",
        stderr(&ambiguous)
    );
    assert_eq!(
        one_object(&ambiguous)["error"]["kind"],
        "workspace_candidates"
    );

    write_cut_record(
        &contract.fixture,
        "refs/wsx/cut/workspace/dev-x-pr",
        b"wsx-cut 2\n",
    )
    .unwrap();
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(one_object(&output)["workspace"]["branch"], "workspace/dev");
}

#[test]
fn check_lists_a_second_candidate_without_a_cut_record() {
    let contract = contract("unrecorded_cut_candidate");
    contract.unset_source_branch();
    contract.git(&["branch", "workspace/dev-x-pr"]);

    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let error = failure(&object);
    assert_eq!(error["kind"], json!("workspace_candidates"));
    let message = error["message"].as_str().expect("message is a string");
    assert!(
        message.contains("workspace/dev, workspace/dev-x-pr."),
        "{message}"
    );
}

/// A stale record hiding the only candidate fails closed: no
/// `wsx.sourceBranch`, one candidate `workspace/dev` and
/// `refs/wsx/new/workspace/dev` leave no workspace branch, so check exits 3
/// with `workspace_candidates`. Control:
/// `check_in_an_unconfigured_repo_checks_the_one_candidate`, the same
/// repository without the record.
#[test]
fn check_with_its_only_candidate_recorded_finds_no_workspace_branch() {
    let contract = contract("only_candidate_recorded");
    contract.unset_source_branch();
    contract.git(&[
        "update-ref",
        "refs/wsx/new/workspace/dev",
        "refs/heads/workspace/dev",
    ]);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let error = failure(&object);
    assert_eq!(error.get("kind"), Some(&json!("workspace_candidates")));
    assert_eq!(error.get("exit_code"), Some(&json!(3)));
}

/// The configured `wsx.sourceBranch=workspace/dev` with
/// `refs/wsx/new/workspace/dev` written by hand: the guard still refuses a
/// push of the workspace tip, which carries personal paths.
#[test]
fn pre_push_refuses_a_personal_path_when_the_workspace_branch_has_a_record() {
    let contract = contract("pre_push_record_refuses");
    contract.git(&[
        "update-ref",
        "refs/wsx/new/workspace/dev",
        "refs/heads/workspace/dev",
    ]);
    let leak = contract.pre_push_input("refs/heads/workspace/dev", "refs/heads/feature/leak");
    let output = contract.wsx_with("pre-push", &leak, false);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    assert!(
        stderr(&output).contains("refs/heads/feature/leak would carry personal paths:"),
        "stderr: {}",
        stderr(&output)
    );
}

/// The same configured repository and record: a push of `develop`, which
/// adds no personal path, passes.
#[test]
fn pre_push_passes_a_clean_push_when_the_workspace_branch_has_a_record() {
    let contract = contract("pre_push_record_passes");
    contract.git(&[
        "update-ref",
        "refs/wsx/new/workspace/dev",
        "refs/heads/workspace/dev",
    ]);
    let clean = contract.pre_push_input("refs/heads/develop", "refs/heads/feature/clean");
    let output = contract.wsx_with("pre-push", &clean, false);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
}

/// How many commits `range` holds, as `git rev-list --count` prints it in
/// `work` with `input`'s variables.
fn rev_list_count(contract: &Contract, input: &CaseInput, range: &str) -> i64 {
    let output = command(
        "git",
        &contract.fixture.checkout(WORK),
        &contract.fixture.env,
    )
    .args(["rev-list", "--count", range])
    .envs(input.env.iter().map(|(key, value)| (key, value)))
    .output()
    .expect("spawn git rev-list");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = String::from_utf8(output.stdout).expect("rev-list prints text");
    text.trim_end()
        .parse()
        .unwrap_or_else(|err| panic!("rev-list --count printed {text:?}: {err}"))
}

/// `object`'s `ahead` and `behind` are git's own counts between
/// `workspace/dev` and `integration`, read with `input`'s variables.
/// Returns them.
fn assert_git_counts(
    contract: &Contract,
    input: &CaseInput,
    object: &Map<String, Value>,
    integration: &str,
) -> (i64, i64) {
    let workspace = "refs/heads/workspace/dev";
    let ahead = rev_list_count(contract, input, &format!("{integration}..{workspace}"));
    let behind = rev_list_count(contract, input, &format!("{workspace}..{integration}"));
    assert_eq!(object["ahead"], json!(ahead), "ahead");
    assert_eq!(object["behind"], json!(behind), "behind");
    (ahead, behind)
}

/// STAT-01, D-01 to D-03: with the workspace branch three commits ahead of
/// the fetched `origin/develop` and one behind, one commit adding an
/// undeclared path, status names the branches, tips and remotes git names,
/// counts as git counts, and carries the problems, staleness and hooks check
/// reports. A second fixture reads from `upstream` and pushes to `origin`, so
/// the two remote fields cannot be swapped.
#[test]
fn status_reports_the_resolved_model() {
    let mut contract = fetched("status_model");
    contract.add_file(b"notes/todo.md");
    contract.add_file(b"notes/later.md");
    let output = contract.wsx(&["status", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object["configured"], json!(true));
    assert_eq!(
        object["workspace"],
        json!({
            "branch": "workspace/dev",
            "tip": contract.tip("refs/heads/workspace/dev"),
        })
    );
    assert_eq!(
        object["integration"],
        json!({
            "branch": "develop",
            "ref": "refs/remotes/origin/develop",
            "tip": contract.tip("refs/remotes/origin/develop"),
        })
    );
    assert_eq!(object["base_remote"], json!("origin"));
    assert_eq!(object["push_remote"], json!("origin"));
    let counts = assert_git_counts(
        &contract,
        &CaseInput::default(),
        &object,
        "refs/remotes/origin/develop",
    );
    assert_eq!(counts, (3, 1), "the fixture's own counts");

    let check = contract.wsx(&["check", "--json"]);
    assert_eq!(check.status.code(), Some(1), "stderr: {}", stderr(&check));
    let check = one_object(&check);
    assert_eq!(object["problems"], check["problems"], "problems");
    assert_eq!(object["problems"].as_array().map(Vec::len), Some(2));
    assert_eq!(object["hooks"], check["hooks"], "hooks");
    assert_eq!(object["staleness"]["applies"], json!(true));
    for field in ["applies", "ref_moved_at", "fetched_at"] {
        assert_eq!(
            object["staleness"][field], check["staleness"][field],
            "staleness.{field}"
        );
    }

    let split = contract_with(
        "status_split_remotes",
        RepoConfig::devflow().with_remotes("upstream", "origin"),
    );
    let output = split.wsx(&["status", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object["base_remote"], json!("upstream"));
    assert_eq!(object["push_remote"], json!("origin"));
    assert_eq!(
        object["integration"]["ref"],
        "refs/remotes/upstream/develop"
    );
}

/// D-24: the preset's counts in a shallow repository and under a graft that
/// takes the workspace commit's parent away are git's own there, and the
/// report says which of the two the history is. The plain preset (control)
/// is neither, and its count differs from the grafted one, so the marker
/// stands beside a number the graft did change.
#[test]
fn status_marks_shallow_and_grafted_history() {
    let develop = "refs/remotes/origin/develop";
    let graft = |contract: &Contract| {
        let grafts = contract.fixture.root.join("grafts");
        let workspace = contract.tip("refs/heads/workspace/dev");
        fs::write(&grafts, format!("{workspace}\n")).expect("write the graft file");
        with_var(CaseInput::default(), "GIT_GRAFT_FILE", grafts)
    };
    let plain = contract("status_history_plain");
    let shallow_only = shallow("status_history_shallow");
    let grafted_only = contract("status_history_grafted");
    let grafts = graft(&grafted_only);
    let both = shallow("status_history_both");
    let both_grafts = graft(&both);
    let none = CaseInput::default;
    for (case, contract, input, is_shallow, is_grafted, counts) in [
        ("plain", plain, none(), false, false, (1, 0)),
        ("shallow", shallow_only, none(), true, false, (1, 0)),
        ("grafted", grafted_only, grafts, false, true, (1, 1)),
        ("both", both, both_grafts, true, true, (1, 1)),
    ] {
        let output = contract.wsx_with("status", &input, true);
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(0), "{case}: stderr: {err}");
        let object = one_object(&output);
        assert_eq!(
            object.get("history"),
            Some(&json!({"shallow": is_shallow, "grafted": is_grafted})),
            "{case}: history"
        );
        let git = assert_git_counts(&contract, &input, &object, develop);
        assert_eq!(git, counts, "{case}: the fixture's own counts");
        for (marker, expected) in [
            ("the history is shallow", is_shallow),
            ("grafts change the history", is_grafted),
        ] {
            assert_eq!(err.contains(marker), expected, "{case}: {marker}: {err}");
        }
    }
}

/// ER-09: in a bare repository git's children do not get `GIT_GRAFT_FILE`, so
/// the counts are those of the full history and the report calls it not
/// grafted; `info/grafts` there is read by both. Controls: git by hand does
/// follow the variable there, and a worktree of a normal clone does too
/// (`status_marks_shallow_and_grafted_history`).
#[test]
fn a_bare_repository_is_grafted_only_when_its_counts_are() {
    let contract = contract("status_bare_grafts");
    let bare = "bare.git";
    let work = contract.fixture.checkout(WORK);
    let at = |args: &[&str]| {
        contract
            .fixture
            .git_ok(bare, args)
            .unwrap_or_else(|err| panic!("{err}"))
    };
    let work = work.to_str().expect("a UTF-8 path");
    contract
        .fixture
        .git_ok(".", ["clone", "--quiet", "--bare", work, bare])
        .unwrap_or_else(|err| panic!("{err}"));
    at(&["config", "wsx.sourceBranch", "workspace/dev"]);
    at(&["config", "wsx.baseRef", "develop"]);
    at(&[
        "fetch",
        "--quiet",
        "origin",
        "+refs/remotes/origin/*:refs/remotes/origin/*",
    ]);
    let grafts = contract.fixture.root.join("grafts");
    let text = format!("{}\n", contract.tip("refs/heads/workspace/dev"));
    fs::write(&grafts, &text).expect("write the graft file");
    let input = with_var(CaseInput::default(), "GIT_GRAFT_FILE", &grafts);
    let status = |input: &CaseInput| {
        let argv = ["status".into(), "--json".into()];
        let cwd = contract.fixture.checkout(bare);
        let output = run_wsx_in(&cwd, &contract.fixture.env, &argv, input);
        assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
        let object = one_object(&output);
        let counts = (object["ahead"].clone(), object["behind"].clone());
        (counts, object["history"]["grafted"].clone())
    };
    let plain = ((json!(1), json!(0)), json!(false));
    assert_eq!(status(&CaseInput::default()), plain, "control: no grafts");
    let by_hand = command(
        "git",
        &contract.fixture.checkout(bare),
        &contract.fixture.env,
    )
    .env("GIT_GRAFT_FILE", &grafts)
    .args(["rev-list", "--count", "workspace/dev"])
    .output()
    .expect("spawn git");
    assert_eq!(by_hand.stdout, b"1\n", "control: git follows the variable");
    assert_eq!(status(&input), plain, "with GIT_GRAFT_FILE");
    let info = contract.fixture.checkout(bare).join("info");
    fs::create_dir_all(&info).expect("create info");
    fs::write(info.join("grafts"), &text).expect("write info/grafts");
    let grafted = ((json!(1), json!(1)), json!(true));
    assert_eq!(status(&CaseInput::default()), grafted, "with info/grafts");
}

/// ER-17: a commit made on the workspace branch after status resolved its tip
/// and before it lists the refs does not give the report two tips: the header
/// and the worktree's line both have the new one. A branch that moves every
/// time is refused, after three readings, and not half reported.
#[test]
fn status_names_one_tip_for_a_branch_that_moves() {
    let commit = "-c user.name=a -c user.email=a@x commit -q --allow-empty -m moved";
    for always in [false, true] {
        let contract = contract(&format!("status_one_tip_{always}"));
        let marker = contract.fixture.root.join("moved");
        let marker = sh_quote(&marker);
        let first = format!(
            "if {always} || [ ! -e {marker} ]; then : > {marker}; \
             \"$REAL_GIT\" -C {} {commit} >&2 || exit 99; fi",
            sh_quote(&contract.fixture.checkout(WORK))
        );
        let input = CaseInput {
            args: Vec::new(),
            ..contract.git_wrapper("worktree list", &first)
        };
        let before = contract.tip("refs/heads/workspace/dev");
        let output = contract.wsx_with("status", &input, true);
        let tip = contract.tip("refs/heads/workspace/dev");
        assert_ne!(before, tip, "control: the branch moved");
        let object = one_object(&output);
        if always {
            assert_eq!(output.status.code(), Some(6), "{}", stderr(&output));
            assert_eq!(object["error"]["kind"], json!("git_bad_output"));
            continue;
        }
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(object["workspace"]["tip"], json!(tip), "{object:?}");
        assert_eq!(*worktree_field(&object, "workspace/dev", "tip"), json!(tip));
    }
}

/// RR-06: a workspace branch that is at one commit each time the model is read
/// and at another each time the refs are listed gives no report, although two
/// listings in a row say the same, and neither does a local integration branch
/// that moves so. Control: a local integration branch whose
/// ref holds an annotated tag, which the model reads as the tag's commit, is
/// reported as ever.
#[test]
fn status_takes_no_repeated_listing_for_agreement() {
    let contract = contract("status_two_commits");
    // git moves `branch` to `one` before the model is read, to `two` after.
    let moving = |branch: &str, one: &str, two: &str| {
        let first = format!(
            "case \"$*\" in *--get-regexp*) to={one} ;; *'worktree list'*) to={two} ;; *) to= ;; \
             esac; if [ -n \"$to\" ]; then \"$REAL_GIT\" -C {} update-ref {branch} $to || exit 99; fi",
            sh_quote(&contract.fixture.checkout(WORK))
        );
        let input = CaseInput {
            args: Vec::new(),
            ..contract.git_wrapper("", &first)
        };
        let output = contract.wsx_with("status", &input, true);
        assert_eq!(
            output.status.code(),
            Some(6),
            "{branch}: {}",
            stderr(&output)
        );
        let object = one_object(&output);
        assert_eq!(object["error"]["kind"], json!("git_bad_output"));
    };
    let one = contract.tip("refs/heads/workspace/dev");
    contract.git(&["commit", "--quiet", "--allow-empty", "-m", "another"]);
    let two = contract.tip("refs/heads/workspace/dev");
    moving("refs/heads/workspace/dev", &one, &two);

    let develop = contract.tip("refs/remotes/origin/develop");
    contract.git(&["tag", "-a", "-m", "tag", "tagged", "origin/develop"]);
    let tag = contract.tip("refs/tags/tagged");
    contract.git(&["branch", "--force", "develop", &develop]);
    contract.git(&["config", "--unset", "wsx.baseRemote"]);
    contract.git(&["config", "--unset", "wsx.pushRemote"]);
    contract.git(&["remote", "remove", "origin"]);
    moving("refs/heads/develop", &develop, &one);

    contract.git(&["update-ref", "refs/heads/develop", &develop]);
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        ".worktrees/develop",
        "develop",
    ]);
    let loose = contract.common_dir().join("refs/heads/develop");
    fs::write(&loose, format!("{tag}\n")).expect("write the ref");
    let output = contract.wsx(&["status", "--json"]);
    let object = one_object(&output);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(object["integration"]["ref"], json!("refs/heads/develop"));
    assert_eq!(object["integration"]["tip"], json!(develop), "peeled");
    // TR-05: the worktree on that branch has the same commit.
    assert_eq!(worktree_field(&object, "develop", "tip"), &json!(develop));
}

/// D-04: the same diverged repository makes check exit 1 and status exit 0,
/// and both carry the same one problem.
#[test]
fn status_exits_zero_with_divergence() {
    let contract = with_note("status_exits_zero");
    let status = contract.wsx(&["status", "--json"]);
    let check = contract.wsx(&["check", "--json"]);
    assert_eq!(status.status.code(), Some(0), "stderr: {}", stderr(&status));
    assert_eq!(check.status.code(), Some(1), "stderr: {}", stderr(&check));
    let (status, check) = (one_object(&status), one_object(&check));
    assert_eq!(status["problems"], check["problems"], "problems");
    assert_eq!(status["problems"].as_array().map(Vec::len), Some(1));
}

/// D-21: the report is status's result, so it goes to stdout and stderr
/// stays empty; with `--json` stdout is the object alone and the same lines
/// go to stderr. The fixture has no reflog and no `FETCH_HEAD`, so no line
/// holds an age that could change between the two runs.
#[test]
fn status_prints_its_report_on_stdout() {
    let contract = with_note("status_streams");
    let plain = contract.wsx(&["status"]);
    assert_eq!(plain.status.code(), Some(0), "stderr: {}", stderr(&plain));
    assert_eq!(stderr(&plain), "", "stderr without --json");
    let report = String::from_utf8(plain.stdout).expect("the report is text");
    let lines: Vec<&str> = report.lines().collect();
    assert_eq!(lines.len(), 10, "the report: {report}");
    assert!(
        lines[0].starts_with("workspace branch: workspace/dev at "),
        "the report: {report}"
    );
    assert_eq!(lines[6], "divergence: 1 problem; run wsx check");
    assert_eq!(lines[7], "worktrees:");

    let json = contract.wsx(&["status", "--json"]);
    assert_eq!(json.status.code(), Some(0), "stderr: {}", stderr(&json));
    one_object(&json);
    assert_eq!(stderr(&json), report, "stderr with --json");
}

/// One worktree as `git worktree list --porcelain -z` gives it: its path,
/// its branch, and whether git calls it locked and prunable.
type GitWorktree = (String, Option<String>, bool, bool);

/// The worktrees git lists for `contract`, in its order.
fn git_worktrees(contract: &Contract) -> Vec<GitWorktree> {
    let listed = contract.git(&["worktree", "list", "--porcelain", "-z"]);
    let listed = String::from_utf8(listed).expect("the fixture's names are UTF-8");
    let mut worktrees: Vec<GitWorktree> = Vec::new();
    for field in listed.split('\0') {
        if let Some(path) = field.strip_prefix("worktree ") {
            worktrees.push((path.to_owned(), None, false, false));
            continue;
        }
        let Some(last) = worktrees.last_mut() else {
            panic!("the field {field:?} comes before a worktree");
        };
        if let Some(branch) = field.strip_prefix("branch refs/heads/") {
            last.1 = Some(branch.to_owned());
        } else if field == "locked" || field.starts_with("locked ") {
            last.2 = true;
        } else if field == "prunable" || field.starts_with("prunable ") {
            last.3 = true;
        }
    }
    worktrees
}

/// The worktree directories of `every_worktree` that are gone from disk.
const GONE_WORKTREES: [&str; 3] = ["gone", "gone-locked", "under-a-file/gone"];

/// The devflow preset with one worktree in each state git can list beside
/// the main one: on a branch `wsx new` made, on that branch a second time, on
/// a branch plain git made under a wsx-looking name, detached, unborn and
/// locked, then the three of `GONE_WORKTREES`: a deleted one, a deleted and
/// locked one, and one whose parent directory is now a file. The last,
/// `rebasing`, is stopped in a rebase of `feature/rebasing`, which detaches its
/// HEAD.
fn every_worktree(name: &str) -> Contract {
    let contract = contract(name);
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let dir = |name: &str| {
        let dir = contract.worktree_dir(name);
        dir.to_str().expect("a UTF-8 scratch path").to_owned()
    };
    let add = |args: &[&str]| {
        contract.git(&[&["worktree", "add", "--quiet"], args].concat());
    };
    add(&["--force", &dir("again"), NEW_BRANCH]);
    add(&["-b", "feature/looks-new", &dir("feature/looks-new"), "HEAD"]);
    contract.add_detached_worktree(&contract.worktree_dir("detached"));
    add(&["--orphan", "-b", "feature/unborn", &dir("unborn")]);
    add(&["-b", "feature/locked", &dir("locked"), "HEAD"]);
    contract.git(&["worktree", "lock", &dir("locked")]);
    for gone in GONE_WORKTREES {
        add(&["-b", &format!("feature/{gone}"), &dir(gone), "HEAD"]);
    }
    contract.git(&["worktree", "lock", &dir("gone-locked")]);
    fs::remove_dir_all(dir("gone")).expect("delete a worktree directory");
    fs::remove_dir_all(dir("gone-locked")).expect("delete a worktree directory");
    fs::remove_dir_all(dir("under-a-file")).expect("delete a worktree's parent");
    fs::write(dir("under-a-file"), b"a file\n").expect("write a file in its place");
    add(&["-b", "feature/rebasing", &dir("rebasing"), "HEAD"]);
    contract.stop_in_a_rebase(&contract.worktree_dir("rebasing"));
    contract
}

impl Contract {
    /// Starts a rebase of what `dir` has checked out onto its own parent, which
    /// stops at a failing `--exec` step and leaves HEAD detached there.
    fn stop_in_a_rebase(&self, dir: &Path) {
        let rebase = command("git", dir, &self.fixture.env)
            .args(["rebase", "--quiet", "--exec", "false", "HEAD~1"])
            .output()
            .expect("spawn git rebase");
        assert_ne!(rebase.status.code(), Some(0), "the rebase stopped");
        assert!(stderr(&rebase).contains("exec"), "{}", stderr(&rebase));
    }
}

/// STAT-01, D-05, D-06 and D-25: status exits 0 and lists every worktree git
/// lists, in git's order, the main one first and marked. The locked worktree
/// with no directory is missing though git does not call it prunable. Only
/// the branch `wsx new` made is recorded, in both worktrees holding it; the
/// one plain git made beside it is not, whatever its name. The one in the
/// middle of a rebase is on the branch being rebased, which git's listing does
/// not say (WR-07, D-30).
#[test]
fn status_lists_every_worktree() {
    let contract = every_worktree("status_worktrees");
    let output = contract.wsx(&["status", "--json"]);
    let err = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {err}");
    let object = one_object(&output);
    assert!(object.contains_key("worktrees"), "no worktrees: {object:?}");
    let listed = object["worktrees"].as_array().expect("an array");

    let git = git_worktrees(&contract);
    assert_eq!(git.len(), 11, "the fixture's own worktrees: {git:?}");
    let rebasing = contract.worktree_dir("rebasing");
    let missing: Vec<PathBuf> = GONE_WORKTREES
        .iter()
        .map(|name| contract.worktree_dir(name))
        .collect();
    let mut expected = Vec::new();
    for (index, (path, branch, locked, prunable)) in git.iter().enumerate() {
        let mid_rebase = rebasing == Path::new(path);
        let rebased = mid_rebase.then(|| "feature/rebasing".to_owned());
        let branch = &branch.clone().or(rebased);
        let tip = branch
            .as_ref()
            .filter(|branch| *branch != "feature/unborn")
            .map(|branch| contract.tip(&format!("refs/heads/{branch}")));
        expected.push(json!({
            "path": path,
            "main": index == 0,
            "branch": branch,
            "tip": tip,
            "locked": locked,
            "prunable": prunable,
            "missing": missing.iter().any(|gone| gone == Path::new(path)),
            "missing_reason": null,
            "rebasing": mid_rebase,
            "bisecting": false,
            "recorded": branch.as_deref() == Some(NEW_BRANCH),
        }));
    }
    let shown: Vec<Value> = listed
        .iter()
        .map(|entry| {
            let fields = entry.as_object().expect("a worktree is an object").iter();
            fields
                .filter(|(field, _)| expected[0].get(field.as_str()).is_some())
                .map(|(field, value)| (field.clone(), value.clone()))
                .collect::<Map<_, _>>()
                .into()
        })
        .collect();
    assert_eq!(shown, expected, "the worktrees");

    // What git says of the fixture, so no case above can be empty.
    let states = |name: &str| {
        let path = contract.worktree_dir(name);
        let entry = git.iter().find(|entry| Path::new(&entry.0) == path);
        let entry = entry.unwrap_or_else(|| panic!("git lists no {name}"));
        (entry.1.as_deref(), entry.2, entry.3)
    };
    assert_eq!(Path::new(&git[0].0), contract.fixture.checkout(WORK));
    assert_eq!(states(NEW_BRANCH), (Some(NEW_BRANCH), false, false));
    assert_eq!(states("again"), (Some(NEW_BRANCH), false, false));
    assert_eq!(states("detached"), (None, false, false));
    assert_eq!(states("rebasing"), (None, false, false));
    assert_eq!(states("unborn"), (Some("feature/unborn"), false, false));
    assert_eq!(states("locked"), (Some("feature/locked"), true, false));
    assert_eq!(states("gone"), (Some("feature/gone"), false, true));
    let locked = (Some("feature/gone-locked"), true, false);
    assert_eq!(states("gone-locked"), locked);

    let line = |name: &str| {
        let start = format!("  {}: ", contract.worktree_dir(name).display());
        let line = err.lines().find_map(|line| line.strip_prefix(&start));
        line.unwrap_or_else(|| panic!("no line for {name}: {err}"))
    };
    assert!(err.contains("\nworktrees:\n"), "the heading: {err}");
    assert_eq!(line(NEW_BRANCH), "feature/x (made by wsx)");
    assert_eq!(
        line("feature/looks-new"),
        "feature/looks-new (not recorded)"
    );
    assert_eq!(line("detached"), "no branch");
    assert_eq!(
        line("rebasing"),
        "feature/rebasing (rebasing, not recorded)"
    );
    assert_eq!(line("locked"), "feature/locked (locked, not recorded)");
    assert_eq!(
        line("gone"),
        "feature/gone (prunable, directory missing, not recorded)"
    );
    assert_eq!(
        line("gone-locked"),
        "feature/gone-locked (locked, directory missing, not recorded)"
    );
    let main = format!(
        "  {}: workspace/dev (main, not recorded)",
        contract.fixture.checkout(WORK).display()
    );
    assert!(err.lines().any(|line| line == main), "no {main:?} in {err}");
}

/// WR-07, D-30: while `feature/x` is rebased, status shows it in the worktree
/// `wsx rm` names as holding it, judged and with its cut as before the rebase. A
/// detached HEAD being rebased is still no branch.
#[test]
fn status_names_the_branch_a_rebase_is_rewriting() {
    let mut contract = contract("status_mid_rebase");
    contract.started_feature(RM_FILE.0, RM_FILE.1);
    let tip = contract.tip("refs/heads/feature/x");
    let record =
        format!("wsx-cut 1\nsource {NEW_BRANCH}\nsource-tip {tip}\npr-tip {tip}\nbase {tip}\n");
    write_cut_record(&contract.fixture, CUT_RECORD, record.as_bytes())
        .unwrap_or_else(|err| panic!("{err}"));
    let detached = contract.worktree_dir("detached");
    let add = ["worktree", "add", "--quiet", "--detach"];
    let path = detached.to_str().expect("a UTF-8 scratch path");
    contract.git(&[&add[..], &[path, NEW_BRANCH]].concat());
    let shown = |object: &Map<String, Value>| {
        [
            "path", "tip", "recorded", "merged", "landed", "cuts", "rebasing",
        ]
        .map(|field| worktree_field(object, NEW_BRANCH, field).clone())
    };
    let (object, _) = status_ok(&contract);
    let mut expected = shown(&object);
    assert_eq!(
        expected[3..],
        [
            json!(false),
            json!("not_landed"),
            json!([CUT_PR]),
            json!(false)
        ]
    );

    let dir = contract.worktree_dir(NEW_BRANCH);
    contract.stop_in_a_rebase(&dir);
    contract.stop_in_a_rebase(&detached);
    let (object, text) = status_ok(&contract);
    expected[6] = json!(true);
    assert_eq!(shown(&object), expected, "mid-rebase");
    let line = format!("  {}: feature/x (rebasing, made by wsx)\n", dir.display());
    assert!(text.contains(&line), "no {line:?} in {text}");
    assert!(!text.contains("in no worktree"), "the cut has one: {text}");
    let line = format!("  {}: no branch\n", detached.display());
    assert!(text.contains(&line), "no {line:?} in {text}");
    let (refused, _) = contract.rm(NEW_BRANCH, 1);
    let message = rm_refusal(&refused)["message"].as_str().expect("a message");
    assert!(message.contains(path_text(&dir)), "rm names it: {message}");
}

/// N5, D-32: a worktree in the middle of a bisect is on the branch it started
/// from, with a marker, judged as before; a bisect of a detached HEAD is still
/// on no branch. A paused worktree whose branch is then deleted is on none
/// either: its HEAD is a commit, so the branch is not "no commit yet" (N3).
#[test]
fn status_names_the_branch_a_bisect_started_on() {
    let mut contract = contract("status_mid_bisect");
    contract.started_feature(RM_FILE.0, RM_FILE.1);
    let dir = contract.worktree_dir(NEW_BRANCH);
    let detached = contract.worktree_dir("detached");
    contract.add_detached_worktree(&detached);
    let fields = ["path", "tip", "recorded", "merged", "landed", "rebasing"];
    let shown = |object: &Map<String, Value>| {
        fields.map(|field| worktree_field(object, NEW_BRANCH, field).clone())
    };
    let (object, _) = status_ok(&contract);
    let expected = shown(&object);
    assert_eq!(
        *worktree_field(&object, NEW_BRANCH, "bisecting"),
        json!(false)
    );
    for path in [&dir, &detached] {
        let bisect = ["bisect", "start", "HEAD", "HEAD~1"];
        contract.git(&[&["-C", path_text(path)], &bisect[..]].concat());
        contract.git(&["-C", path_text(path), "checkout", "--quiet", "--detach"]);
    }
    let (object, text) = status_ok(&contract);
    assert_eq!(shown(&object), expected, "mid-bisect");
    assert_eq!(
        *worktree_field(&object, NEW_BRANCH, "bisecting"),
        json!(true)
    );
    let line = format!("  {}: feature/x (bisecting, made by wsx)\n", dir.display());
    assert!(text.contains(&line), "no {line:?} in {text}");
    let none = format!("  {}: no branch\n", detached.display());
    assert!(text.contains(&none), "no {none:?} in {text}");

    contract.git(&["update-ref", "-d", "refs/heads/feature/x"]);
    let (_, text) = status_ok(&contract);
    let none = format!("  {}: no branch\n", dir.display());
    assert!(text.contains(&none), "no {none:?} in {text}");
    assert!(!text.contains("no commit yet"), "{text}");
}

/// N3: `wsx rm` finishing after status lists the worktrees and before it lists
/// the refs leaves no trace of the worktree in the report, rather than one with
/// no record and no commit. The worktree with a branch that really has no commit
/// is the control.
#[test]
fn status_leaves_out_a_worktree_removed_while_it_runs() {
    let contract = contract("status_removed_meanwhile");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let unborn = contract.worktree_dir("unborn");
    let add = ["worktree", "add", "--quiet", "--orphan", "-b"];
    contract.git(&[&add[..], &["feature/unborn", path_text(&unborn)]].concat());
    let rm = format!("rm --json {NEW_BRANCH}");
    let object = status_beside(&contract, "refs/wsx/cut/", WORK, &rm);
    let branches: Vec<&Value> = object["worktrees"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|entry| &entry["branch"])
        .collect();
    assert_eq!(
        branches,
        [&json!("workspace/dev"), &json!("feature/unborn")]
    );
    let reason = worktree_field(&object, "feature/unborn", "not_judged");
    assert_eq!(*reason, json!("unborn"));
}

/// N7: a detached worktree whose directory now holds another clone, itself in
/// the middle of a rebase, is on an unknown branch, never on that clone's. The
/// same directory before that, the control, is on none.
#[test]
fn status_names_no_branch_of_a_clone_in_a_worktrees_place() {
    let mut contract = contract("status_replaced");
    contract.started_feature(RM_FILE.0, RM_FILE.1);
    let dir = contract.worktree_dir("replaced");
    contract.add_detached_worktree(&dir);
    let (_, text) = status_ok(&contract);
    let line = |branch: &str| format!("  {}: {branch}\n", dir.display());
    assert!(text.contains(&line("no branch")), "{text}");
    fs::remove_dir_all(&dir).expect("remove the worktree's directory");
    let work = contract.fixture.checkout(WORK);
    let clone = ["clone", "--quiet", "--branch", NEW_BRANCH];
    contract.git(&[&clone[..], &[path_text(&work), path_text(&dir)]].concat());
    contract.stop_in_a_rebase(&dir);
    let (object, text) = status_ok(&contract);
    assert!(text.contains(&line("branch not known")), "{text}");
    let entries = object["worktrees"].as_array().expect("an array");
    let entry = entries
        .iter()
        .find(|entry| entry["path"] == json!(path_text(&dir)))
        .expect("the replaced worktree");
    assert_eq!(entry["branch"], Value::Null);
    assert_eq!(entry["not_judged"], json!("worktree_unreadable"));
}

/// N6: a detached worktree git cannot read for a reason other than access, here
/// a `.git` file that is no pointer to a repository, fails the run with git's
/// own words instead of passing for one wsx may not read. Control: with the
/// file restored, status exits 0.
#[test]
fn status_fails_on_a_worktree_that_is_broken() {
    let contract = contract("status_broken_worktree");
    let dir = contract.worktree_dir("broken");
    contract.add_detached_worktree(&dir);
    let pointer = dir.join(".git");
    let intact = fs::read(&pointer).expect("read .git");
    fs::write(&pointer, "not a pointer\n").expect("break .git");
    let output = contract.wsx(&["status", "--json"]);
    assert_eq!(output.status.code(), Some(6), "{}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object["error"]["kind"], json!("git_failed"));
    let message = object["error"]["message"].as_str().expect("a message");
    assert!(message.contains(".git"), "{message}");
    fs::write(&pointer, intact).expect("restore .git");
    status_ok(&contract);
}

/// `path` as text.
fn path_text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 scratch path")
}

/// WR-08, D-30: a worktree wsx may not read costs only its own line. Whether a
/// directory is there is unknown, not missing, when a directory above it cannot
/// be entered or its path is a loop of symlinks; and which branch a detached
/// worktree is on is unknown when its directory cannot be entered, its `.git`
/// cannot be read or is gone, where git would answer for the repository around it. Root enters
/// a directory whatever its mode, so what the modes hide is asked of the system.
#[test]
fn status_reports_a_worktree_it_may_not_read() {
    let contract = contract("status_unreadable");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let dir = |name: &str| contract.worktree_dir(name);
    for name in ["closed/branch", "loop/branch"] {
        let branch = format!("feature/{name}");
        contract.git(&[
            "worktree",
            "add",
            "--quiet",
            "-b",
            &branch,
            path_text(&dir(name)),
            "HEAD",
        ]);
    }
    contract.add_detached_worktree(&dir("shut"));
    contract.add_detached_worktree(&dir("no-git"));
    contract.add_detached_worktree(&dir("sealed"));
    let sealed = dir("sealed").join(".git");
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o000)).expect("chmod .git");
    contract.git(&["worktree", "lock", path_text(&dir("no-git"))]);
    fs::remove_file(dir("no-git").join(".git")).expect("remove the worktree's .git");
    fs::remove_dir_all(dir("loop")).expect("remove a worktree's parent");
    std::os::unix::fs::symlink("loop", dir("loop")).expect("link the parent to itself");
    let mode = |mode: u32| {
        for name in ["closed", "shut"] {
            fs::set_permissions(dir(name), fs::Permissions::from_mode(mode)).expect("chmod");
        }
    };
    mode(0);
    let hidden = fs::metadata(dir("closed/branch")).is_err();
    let output = contract.wsx(&["status", "--json"]);
    mode(0o755);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {text}");
    let object = one_object(&output);
    let entry = |name: &str| {
        let entries = object["worktrees"].as_array().expect("an array");
        let mut found = entries
            .iter()
            .filter(|entry| entry["path"] == json!(path_text(&dir(name))));
        found.next().unwrap_or_else(|| panic!("no {name}"))
    };
    let line = |name: &str| {
        let start = format!("  {}: ", dir(name).display());
        let line = text.lines().find_map(|line| line.strip_prefix(&start));
        line.unwrap_or_else(|| panic!("no line for {name}: {text}"))
    };
    for (name, unknown) in [("closed/branch", hidden), ("loop/branch", true)] {
        let missing = if unknown { Value::Null } else { json!(false) };
        assert_eq!(entry(name)["missing"], missing, "{name}");
        assert_eq!(entry(name)["missing_reason"].is_string(), unknown, "{name}");
        assert_eq!(entry(name)["branch"], json!(format!("feature/{name}")));
        assert_eq!(
            line(name).contains("directory not readable"),
            unknown,
            "{name}"
        );
        assert!(!line(name).contains("missing"), "{name}: {}", line(name));
    }
    for (name, unknown) in [("shut", hidden), ("sealed", hidden), ("no-git", true)] {
        assert_eq!(entry(name)["missing"], json!(false), "{name}");
        assert_eq!(entry(name)["branch"], Value::Null, "{name}");
        let (reason, branch) = if unknown {
            ("worktree_unreadable", "branch not known")
        } else {
            ("no_branch", "no branch")
        };
        assert_eq!(entry(name)["not_judged"], json!(reason), "{name}");
        assert!(line(name).starts_with(branch), "{name}: {}", line(name));
    }
    let judged = json!([true, "no_changes", null]);
    assert_eq!(started_branch_verdict(&object), judged, "the readable one");
}

/// `wsx status --json` in `work`, required to exit 0: its object, and the
/// lines for a person, which go to stderr.
fn status_ok(contract: &Contract) -> (Map<String, Value>, String) {
    let output = contract.wsx(&["status", "--json"]);
    let err = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {err}");
    (one_object(&output), err)
}

/// The `field` of the worktree `object` lists on `branch`.
fn worktree_field<'a>(object: &'a Map<String, Value>, branch: &str, field: &str) -> &'a Value {
    let worktrees = object["worktrees"].as_array().expect("an array");
    let entry = worktrees.iter().find(|entry| entry["branch"] == branch);
    &entry.unwrap_or_else(|| panic!("no worktree on {branch}"))[field]
}

/// D-08, D-27 and STAT-01's adjacency: cuts are joined to branches by the
/// source their records hold. `feature/topic` lists both its cuts in byte
/// order, one under an unrelated name, and not the cut of
/// `feature/topic-pr`, a branch that is a PR branch and a source at once.
/// `feature/other-pr` has no record, so its name says nothing. The source has
/// moved only once it gains a commit.
#[test]
fn status_matches_cuts_by_recorded_source() {
    let mut contract = cut_fixture("status_cuts", true);
    let source_tip = contract.tip("refs/heads/feature/topic");
    contract.cut("review/unrelated-name", 0);
    contract.cut(CUT_PR, 0);
    let develop = contract.tip(CUT_UPSTREAM);
    let pr_tip = contract.tip(CUT_PR_REF);
    let third = format!(
        "wsx-cut 1\nsource {CUT_PR}\nsource-tip {pr_tip}\npr-tip {develop}\nbase {develop}\n"
    );
    write_cut_record(
        &contract.fixture,
        "refs/wsx/cut/review/third",
        third.as_bytes(),
    )
    .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["branch", "--no-track", "review/third", &develop]);
    contract.git(&["worktree", "add", "--quiet", ".worktrees/pr", CUT_PR]);
    let other = ["-b", "feature/other-pr", ".worktrees/other", "HEAD"];
    contract.git(&[&["worktree", "add", "--quiet"][..], &other].concat());

    let cut = |pr_branch: &str, source: &str, tip: &str, moved: bool| {
        json!({
            "pr_branch": pr_branch,
            "pr_branch_exists": true,
            "source": source,
            "source_tip": tip,
            "source_exists": true,
            "source_moved": moved,
        })
    };
    let cuts = |moved: bool| {
        json!([
            cut(CUT_PR, "feature/topic", &source_tip, moved),
            cut("review/third", CUT_PR, &pr_tip, false),
            cut("review/unrelated-name", "feature/topic", &source_tip, moved),
        ])
    };
    let (object, err) = status_ok(&contract);
    assert!(object.contains_key("cuts"), "no cuts: {object:?}");
    assert_eq!(object["cuts"], cuts(false), "right after the cut");
    for (branch, cuts, cut_from) in [
        (
            "feature/topic",
            json!([CUT_PR, "review/unrelated-name"]),
            Value::Null,
        ),
        (CUT_PR, json!(["review/third"]), json!("feature/topic")),
        ("feature/other-pr", json!([]), Value::Null),
        ("workspace/dev", json!([]), Value::Null),
    ] {
        assert_eq!(*worktree_field(&object, branch, "cuts"), cuts, "{branch}");
        assert_eq!(
            *worktree_field(&object, branch, "cut_from"),
            cut_from,
            "{branch}"
        );
    }
    assert!(
        err.contains(
            "feature/topic (not recorded)\n    not judged: wsx has no record of the branch\n    \
             cut to feature/topic-pr\n    cut to review/unrelated-name\n"
        ),
        "the source's lines: {err}"
    );
    assert!(
        err.contains(
            "feature/topic-pr (not recorded)\n    \
             not judged: wsx has no record of the branch\n    cut from feature/topic\n    \
             cut to review/third\n"
        ),
        "the PR branch's lines: {err}"
    );
    assert!(
        !err.contains("in no worktree"),
        "every source has one: {err}"
    );

    let moved: (&[u8], &[u8]) = (b"src/c.txt", b"c\n");
    cut_commit(&mut contract, &[moved], b"feat: add c\n");
    let (object, err) = status_ok(&contract);
    assert_eq!(object["cuts"], cuts(true), "after a commit on the source");
    let line = "    cut to feature/topic-pr, source moved since the cut\n";
    assert!(err.contains(line), "the moved source: {err}");
}

/// D-08 and D-27: a cut stays listed once its PR branch is deleted, marked,
/// and once its source is deleted too, when nothing can tell whether the
/// source moved.
#[test]
fn status_lists_a_cut_whose_pr_branch_is_gone() {
    let contract = cut_fixture("status_pr_branch_gone", true);
    let source_tip = contract.tip("refs/heads/feature/topic");
    contract.cut(CUT_PR, 0);
    contract.git(&["branch", "-D", "--quiet", CUT_PR]);
    let cut = |source_exists: bool, moved: Value| {
        json!([{
            "pr_branch": CUT_PR,
            "pr_branch_exists": false,
            "source": "feature/topic",
            "source_tip": source_tip,
            "source_exists": source_exists,
            "source_moved": moved,
        }])
    };
    let (object, err) = status_ok(&contract);
    assert!(object.contains_key("cuts"), "no cuts: {object:?}");
    assert_eq!(object["cuts"], cut(true, json!(false)), "no PR branch");
    assert_eq!(
        *worktree_field(&object, "feature/topic", "cuts"),
        json!([CUT_PR])
    );
    let line = "\n    cut to feature/topic-pr, PR branch gone\n";
    assert!(err.contains(line), "the gone PR branch: {err}");

    contract.git(&["worktree", "remove", "--force", ".worktrees/topic"]);
    contract.git(&["branch", "-D", "--quiet", "feature/topic"]);
    let (object, err) = status_ok(&contract);
    assert_eq!(object["cuts"], cut(false, Value::Null), "no source either");
    assert!(
        err.ends_with(
            "\ncuts of branches in no worktree:\n  \
             feature/topic (branch gone): cut to feature/topic-pr, PR branch gone\n"
        ),
        "the cut no worktree shows: {err}"
    );
}

/// `wsx status --json` in `work` while another process runs `wsx <args>` in
/// `checkout`, once, just before status's first git call holding `fragment`.
/// Status must exit 0.
fn status_beside(
    contract: &Contract,
    fragment: &str,
    checkout: &str,
    args: &str,
) -> Map<String, Value> {
    let marker = contract.fixture.root.join("ran-once");
    let first = format!(
        "if [ ! -e {marker} ]; then : > {marker}; (cd {checkout} && PATH={path} && export PATH && \
         {wsx} {args} > {marker} 2>&1) || exit 99; fi",
        marker = sh_quote(&marker),
        checkout = sh_quote(&contract.fixture.checkout(checkout)),
        path = sh_quote(Path::new(&path_of(contract))),
        wsx = sh_quote(Path::new(WSX)),
    );
    let input = CaseInput {
        args: Vec::new(),
        ..contract.git_wrapper(fragment, &first)
    };
    let output = contract.wsx_with("status", &input, true);
    let ran = fs::read_to_string(&marker).unwrap_or_else(|err| panic!("wsx {args} ran: {err}"));
    let err = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "stderr: {err}\n{ran}");
    one_object(&output)
}

/// WR-06: status is polled while other agents work. A worktree `wsx new` makes
/// just before status lists the worktrees, and a cut `wsx cut` makes just
/// before it reads the cut records, are reported with the refs they came with.
#[test]
fn status_reports_a_branch_made_while_it_runs() {
    let contract = cut_fixture("status_made_meanwhile", true);
    let new = "new --no-sync --json feature/late";
    let object = status_beside(&contract, "worktree list", WORK, new);
    assert_eq!(
        *worktree_field(&object, "feature/late", "recorded"),
        json!(true)
    );
    let tip = json!(contract.tip("refs/heads/feature/late"));
    assert_eq!(*worktree_field(&object, "feature/late", "tip"), tip);
    let judged = json!([true, "no_changes", null]);
    let verdict = ["merged", "landed", "not_judged"]
        .map(|field| worktree_field(&object, "feature/late", field));
    assert_eq!(json!(verdict), judged);

    fs::remove_file(contract.fixture.root.join("ran-once")).expect("remove the marker");
    let cut = format!("cut --json {CUT_PR}");
    let object = status_beside(&contract, "refs/wsx/cut/", CUT_SOURCE, &cut);
    let cuts = object["cuts"].as_array().expect("an array");
    assert_eq!(cuts.len(), 1, "the cut made meanwhile: {cuts:?}");
    assert_eq!(cuts[0]["pr_branch_exists"], json!(true));
}

/// WR-05, D-31: a branch a worktree or a cut record names, whose ref git
/// cannot read, fails the run: it is neither unborn nor gone. A cut's branches
/// are broken in turn by the id of an object that is not there, which must not
/// read as a move, by text that is no id and by a symbolic ref to a branch
/// that is not there, and the error names the ref. For a worktree's branch git
/// does not even say which it is, so the error names the worktree. Controls:
/// with each ref intact, and with it really absent, below another branch's name
/// too, status exits 0.
#[test]
fn status_refuses_a_branch_ref_it_cannot_read() {
    let contract = cut_fixture("status_broken_branch", true);
    let tip = contract.tip("refs/heads/feature/topic");
    for (pr_branch, source) in [
        ("review/pr", "feature/source"),
        ("feature/topic/pr", "feature/topic/source"),
    ] {
        let text =
            format!("wsx-cut 1\nsource {source}\nsource-tip {tip}\npr-tip {tip}\nbase {tip}\n");
        let full = format!("refs/wsx/cut/{pr_branch}");
        write_cut_record(&contract.fixture, &full, text.as_bytes())
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let (object, _) = status_ok(&contract);
    let cuts = object["cuts"].as_array().expect("an array");
    assert_eq!(cuts.len(), 2);
    for cut in cuts {
        assert_eq!(cut["pr_branch_exists"], json!(false), "really absent");
        assert_eq!(cut["source_exists"], json!(false), "really absent");
    }
    let refused = |branch: &str, broken: &str, kind: &str, named: &str| {
        let full = format!("refs/heads/{branch}");
        contract.git(&["update-ref", &full, &tip]);
        status_ok(&contract);
        let path = contract.common_dir().join(&full);
        fs::write(&path, broken).expect("break the ref");
        let output = contract.wsx(&["status", "--json"]);
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(6), "{branch}, {broken:?}: {err}");
        let object = one_object(&output);
        assert_eq!(object["error"]["kind"], json!(kind), "{branch}");
        let message = object["error"]["message"].as_str().expect("a message");
        assert!(message.contains(named), "{branch}, {broken:?}: {message}");
        assert!(!object.contains_key("worktrees"), "{branch}: {object:?}");
        fs::write(&path, format!("{tip}\n")).expect("restore the ref");
    };
    let garbage = "not an id\n";
    let dangling = "ref: refs/heads/nowhere\n";
    // ER-08: git lists a ref that holds a well-formed id of no object.
    let lost = format!("{}\n", "1".repeat(40));
    for branch in ["review/pr", "feature/source"] {
        let full = format!("refs/heads/{branch}");
        refused(branch, &lost, "git_bad_output", &full);
        refused(branch, garbage, "git_failed", &full);
        refused(branch, dangling, "git_bad_output", &full);
    }
    refused("feature/topic", garbage, "git_bad_output", "/topic");
    status_ok(&contract);
}

/// The ten lines of `src/ten.txt`, the numbered ones replaced.
fn ten_lines(edits: &[(usize, &str)]) -> Vec<u8> {
    let line = |number: usize| {
        let edit = edits.iter().find(|(edited, _)| *edited == number);
        edit.map_or_else(
            || format!("line {number}\n"),
            |(_, text)| format!("{text}\n"),
        )
    };
    (1..=10).map(line).collect::<String>().into_bytes()
}

impl Contract {
    /// The remote's develop gains `src/ten.txt` with `edits` made in it, and
    /// `wsx sync` merges it.
    fn ten_lines_land_upstream(&mut self, edits: &[(usize, &str)]) {
        self.squash_lands_upstream_files(&[(b"src/ten.txt", &ten_lines(edits))]);
    }

    /// `feature/x` from a develop holding `src/ten.txt`, changing its line 2,
    /// then adding `LATER_FILE` in a second commit, landed by `wsx land`.
    fn two_commits_landed_in_the_workspace(&mut self) {
        self.ten_lines_land_upstream(&[]);
        self.started_feature(b"src/ten.txt", &ten_lines(&[(2, "two")]));
        let checkout = feature_checkout();
        self.fixture
            .write(&checkout, LATER_FILE.0, LATER_FILE.1)
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(&checkout, b"feat: continue the work\n")
            .unwrap_or_else(|err| panic!("{err}"));
        self.land(NEW_BRANCH, 0);
    }

    /// The remote's develop merges `feature/x`, and `wsx sync` fetches it.
    fn merge_lands_upstream(&mut self) {
        let work = self.fixture.checkout(WORK);
        self.fixture
            .advance_remote("origin", "develop", |fixture, clone| {
                let fetch = ["fetch", "--quiet"].map(OsStr::new);
                let from = [work.as_os_str(), OsStr::new(NEW_BRANCH)];
                fixture.git_ok(clone, [fetch, from].concat())?;
                let merge = ["merge", "--quiet", "--no-ff", "--no-edit", "FETCH_HEAD"];
                fixture.git_tick(clone, merge).map(drop)
            })
            .unwrap_or_else(|err| panic!("{err}"));
        self.synced();
    }
}

/// One history of `feature/x`: its name and steps, what status says of it in
/// `merged` and `landed`, its line for a person, and the kind `wsx rm`
/// refuses with, or `None` where rm removes the branch.
type JudgedHistory = (
    &'static str,
    fn(&mut Contract),
    bool,
    &'static str,
    &'static str,
    Option<&'static str>,
);

/// Every answer the merged and landed checks can give, one history each.
const JUDGED_HISTORIES: [JudgedHistory; 8] = [
    (
        "content",
        Contract::landed_feature,
        true,
        "content",
        "merged, landed (content)",
        None,
    ),
    (
        "squash",
        |contract| {
            contract.landed_in_the_workspace();
            contract.squash_lands_upstream();
            contract.squash_lands_upstream_files(&[(RM_FILE.0, b"n, changed upstream\n")]);
        },
        true,
        "squash",
        "merged, landed (squash)",
        None,
    ),
    (
        "commits",
        |contract| {
            contract.two_commits_landed_in_the_workspace();
            contract.ten_lines_land_upstream(&[(2, "two")]);
            contract.squash_lands_upstream_files(&[LATER_FILE]);
            contract.ten_lines_land_upstream(&[(2, "two"), (9, "far")]);
        },
        true,
        "commits",
        "merged, landed (commits)",
        None,
    ),
    (
        "merge",
        |contract| {
            contract.two_commits_landed_in_the_workspace();
            contract.merge_lands_upstream();
            contract.ten_lines_land_upstream(&[(2, "two"), (9, "far")]);
        },
        true,
        "merge",
        "merged, landed (merge)",
        None,
    ),
    (
        "no_changes",
        |contract| {
            contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
        },
        true,
        "no_changes",
        "merged, no changes of its own",
        None,
    ),
    (
        "workspace_only",
        Contract::landed_in_the_workspace,
        true,
        "not_landed",
        "merged, not landed",
        Some("not_landed"),
    ),
    (
        "started",
        |contract| contract.started_feature(RM_FILE.0, RM_FILE.1),
        false,
        "not_landed",
        "not merged, not landed",
        Some("not_merged"),
    ),
    (
        "upstream_only",
        |contract| {
            contract.started_feature(RM_FILE.0, RM_FILE.1);
            contract.squash_lands_upstream();
        },
        false,
        "content",
        "not merged, landed (content)",
        Some("not_merged"),
    ),
];

/// The line for a person after the one of the worktree at `dir` in `text`.
fn line_after_worktree<'a>(text: &'a str, dir: &Path) -> &'a str {
    let start = format!("  {}: ", dir.display());
    let mut lines = text.lines().skip_while(|line| !line.starts_with(&start));
    lines.nth(1).unwrap_or_else(|| panic!("no {start}: {text}"))
}

/// D-07, D-28: status judges a branch wsx made as `wsx rm` does. For each of
/// `JUDGED_HISTORIES`, status first and then rm on the same fixture: rm
/// removes exactly the branches status calls merged and landed, by the same
/// method, and refuses for the half status denies. The two halves are separate:
/// a branch that landed upstream alone is landed and not merged. What cannot be
/// judged has neither half and one reason, two worktrees on one branch say the
/// same, and the schema refuses an entry with both a verdict and a reason.
#[test]
fn status_landed_agrees_with_rm() {
    for (name, steps, merged, landed, line, refusal) in JUDGED_HISTORIES {
        let mut contract = contract(&format!("status_landed_{name}"));
        steps(&mut contract);
        let (object, text) = status_ok(&contract);
        let judged = |field| worktree_field(&object, NEW_BRANCH, field);
        assert_eq!(judged("merged"), &json!(merged), "{name}: merged");
        assert_eq!(judged("landed"), &json!(landed), "{name}: landed");
        assert_eq!(judged("not_judged"), &Value::Null, "{name}: not_judged");
        let dir = contract.worktree_dir(NEW_BRANCH);
        let shown = line_after_worktree(&text, &dir);
        assert_eq!(shown, format!("    {line}"), "{name}: the line");

        let (rm, _) = contract.rm(NEW_BRANCH, i32::from(refusal.is_some()));
        match refusal {
            None => {
                assert_eq!(rm["outcome"], json!("removed"), "{name}: rm");
                assert_eq!(judged("landed"), &rm["landed"], "{name}: rm's method");
            }
            Some(kind) => assert_eq!(rm_refusal(&rm)["kind"], json!(kind), "{name}: rm"),
        }
    }

    let contract = every_worktree("status_landed_not_judged");
    let (object, text) = status_ok(&contract);
    let entry = |name: &str| {
        let path = json!(contract.worktree_dir(name).to_str());
        let mut entries = object["worktrees"].as_array().expect("an array").iter();
        let entry = entries.find(|entry| entry["path"] == path);
        entry.unwrap_or_else(|| panic!("status lists no {name}"))
    };
    let verdict = |name: &str| ["merged", "landed", "not_judged"].map(|field| &entry(name)[field]);
    let none = Value::Null;
    for (name, reason, line) in [
        (
            "feature/looks-new",
            "unrecorded",
            "wsx has no record of the branch",
        ),
        ("detached", "no_branch", "no branch is checked out"),
        ("unborn", "unborn", "the branch has no commit yet"),
    ] {
        assert_eq!(verdict(name), [&none, &none, &json!(reason)], "{name}");
        let shown = line_after_worktree(&text, &contract.worktree_dir(name));
        assert_eq!(shown, format!("    not judged: {line}"), "{name}");
    }
    let judged = [&json!(true), &json!("no_changes"), &none];
    assert_eq!(verdict(NEW_BRANCH), judged, "{NEW_BRANCH}");
    assert_eq!(
        verdict("again"),
        judged,
        "a second worktree on {NEW_BRANCH}"
    );

    let spec = COMMANDS.iter().find(|spec| spec.name == "status");
    let validator = validator(spec.expect("status is a command"));
    let object = Value::Object(object.clone());
    assert_eq!(schema_errors(&validator, &object), Vec::<String>::new());
    let index = |name: &str| {
        let mut entries = object["worktrees"].as_array().expect("an array").iter();
        entries
            .position(|other| other == entry(name))
            .expect("listed")
    };
    for (case, name, field, value) in [
        (
            "a verdict and a reason",
            NEW_BRANCH,
            "not_judged",
            json!("unrecorded"),
        ),
        ("half a verdict", NEW_BRANCH, "landed", Value::Null),
        (
            "landed with a reason",
            "detached",
            "landed",
            json!("squash"),
        ),
        ("merged with a reason", "detached", "merged", json!(true)),
        ("neither", "detached", "not_judged", Value::Null),
        (
            "an unknown reason",
            "detached",
            "not_judged",
            json!("other"),
        ),
    ] {
        let mut mutated = object.clone();
        mutated["worktrees"][index(name)][field] = value;
        let errors = schema_errors(&validator, &mutated);
        assert!(!errors.is_empty(), "the schema accepts {case}");
    }
}

/// A clone of `origin` over `file://` at the scenario root's `name`, made with
/// `options` too, configured for wsx on its own `workspace/dev`, with
/// `feature/x` made there by `wsx new` and given a commit, and a detached
/// worktree.
fn clone_with_a_started_branch(contract: &mut Contract, name: &str, options: &[&str]) {
    let fixture = &mut contract.fixture;
    let url = format!(
        "file://{}",
        fixture.root.join("remotes/origin.git").display()
    );
    let clone = [&["clone", "--quiet"], options, &[&url, name]].concat();
    let mut steps = vec![(".", clone)];
    for (key, value) in [
        ("wsx.sourceBranch", "workspace/dev"),
        ("wsx.baseRef", "develop"),
        ("wsx.baseRemote", "origin"),
        ("wsx.pushRemote", "origin"),
        ("commit.gpgsign", "false"),
    ] {
        steps.push((name, vec!["config", "--local", key, value]));
    }
    let workspace = "origin/workspace/dev";
    steps.push((
        name,
        vec!["checkout", "--quiet", "-B", "workspace/dev", workspace],
    ));
    steps.push((
        name,
        vec![
            "worktree",
            "add",
            "--quiet",
            "--detach",
            ".worktrees/detached",
        ],
    ));
    for (checkout, args) in steps {
        fixture
            .git_ok(checkout, args)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let new = ["new", "--no-sync", "--json", NEW_BRANCH].map(OsString::from);
    let cwd = fixture.checkout(name);
    let output = run_wsx_in(&cwd, &fixture.env, &new, &CaseInput::default());
    assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
    let checkout = format!("{name}/.worktrees/{NEW_BRANCH}");
    fixture
        .write(&checkout, RM_FILE.0, RM_FILE.1)
        .and_then(|()| {
            fixture
                .commit(&checkout, b"feat: start the work\n")
                .map(drop)
        })
        .unwrap_or_else(|err| panic!("{err}"));
}

/// `clone_with_a_started_branch` made with `depth`: the object of `wsx status
/// --json` there and git's own counts of the commits ahead and behind.
fn status_in_a_clone(
    contract: &mut Contract,
    name: &str,
    depth: &[&str],
) -> (Map<String, Value>, [i64; 2]) {
    clone_with_a_started_branch(contract, name, depth);
    let fixture = &contract.fixture;
    let count = |range: &str| {
        let counted = fixture.git_ok(name, ["rev-list", "--count", range]);
        let text = String::from_utf8(counted.unwrap_or_else(|err| panic!("{err}")));
        let text = text.expect("rev-list prints text");
        text.trim_end().parse().expect("rev-list prints a count")
    };
    let counts = [
        count("origin/develop..workspace/dev"),
        count("workspace/dev..origin/develop"),
    ];
    let output = run_wsx_in(
        &fixture.checkout(name),
        &fixture.env,
        &["status".into(), "--json".into()],
        &CaseInput::default(),
    );
    assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
    (one_object(&output), counts)
}

/// The `merged`, `landed` and `not_judged` of the worktree `object` lists on
/// `feature/x`.
fn started_branch_verdict(object: &Map<String, Value>) -> Value {
    json!(["merged", "landed", "not_judged"].map(|field| worktree_field(object, NEW_BRANCH, field)))
}

/// The scenario root's name of the clone `partial_clone` makes.
const PARTIAL: &str = "partial";

/// The preset with a `blob:none` clone of `origin` at `PARTIAL`, where
/// `feature/x` is recorded and not landed. `origin`'s develop changed one file
/// twice before the clone, so the clone never had the blob in between, which the
/// landed check's diff of the integration commits reads.
fn partial_clone(name: &str) -> Contract {
    let mut contract = contract(name);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            for text in ["one", "two"] {
                fixture.write(clone, b"src/ten.txt", &ten_lines(&[(2, text)]))?;
                fixture.commit(clone, b"feat: change ten\n")?;
            }
            Ok(())
        })
        .and_then(|()| {
            let allow = ["config", "uploadpack.allowFilter", "true"];
            contract.fixture.git_ok("remotes/origin.git", allow)
        })
        .unwrap_or_else(|err| panic!("{err}"));
    clone_with_a_started_branch(&mut contract, PARTIAL, &["--filter=blob:none"]);
    contract
}

/// Runs `wsx <command> --json` in `contract`'s partial clone with `input`,
/// which must start no transfer of any kind, at any depth of nested git calls,
/// and leave every file of the object store as it was.
fn in_partial_clone(contract: &Contract, command: &str, input: CaseInput) -> Output {
    let clone = contract.fixture.checkout(PARTIAL);
    let trace = contract.fixture.root.join("partial-trace.json");
    let _ = fs::remove_file(&trace);
    let objects = clone.join(".git/objects");
    let before = every_file(&objects);
    let output = run_wsx_in(
        &clone,
        &contract.fixture.env,
        &[command.into(), "--json".into()],
        &with_var(input, "GIT_TRACE2_EVENT", &trace),
    );
    let events = fs::read_to_string(&trace).expect("git wrote its trace");
    assert!(events.contains(r#""child_start""#) || events.contains(r#""start""#));
    for traffic in TRANSFERS {
        assert!(!events.contains(traffic), "{command} ran {traffic}");
    }
    assert_unchanged(&before, &objects, command);
    output
}

/// ER-18 (#145): in a `blob:none` clone check, status and doctor report a stale
/// `only` declaration for a file the integration branch carries whether or not
/// its blob is in the clone, and fetch nothing for it. Control: once git has
/// fetched the blob, each gives the same problems.
#[test]
fn a_blob_that_is_not_there_hides_no_stale_declaration() {
    let mut contract = partial_clone("partial_stale_only");
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"mine/notes.txt", b"upstream's own\n")?;
            fixture.commit(clone, b"feat: add notes\n")
        })
        .and_then(|()| {
            contract
                .fixture
                .write(PARTIAL, b".wsx.conf", b"only mine/notes.txt\n")
        })
        .and_then(|()| {
            contract
                .fixture
                .commit(PARTIAL, b"chore: declare a path\n")
                .map(drop)
        })
        .and_then(|()| contract.fixture.git_ok(PARTIAL, ["fetch", "--quiet"]))
        .unwrap_or_else(|err| panic!("{err}"));
    let problems = |command: &str| {
        let output = in_partial_clone(&contract, command, CaseInput::default());
        let object = one_object(&output);
        let list = object.get("problems").or(object.get("divergence"));
        list.unwrap_or_else(|| panic!("{command}: {object:?}"))
            .clone()
    };
    let commands = ["check", "status", "doctor"];
    let without = commands.map(problems);
    for (command, found) in commands.iter().zip(&without) {
        let text = found.to_string();
        assert!(text.contains("stale_only"), "{command}: {text}");
        assert!(text.contains("mine/notes.txt"), "{command}: {text}");
    }
    let blob = ["cat-file", "blob", "origin/develop:mine/notes.txt"];
    contract
        .fixture
        .git_ok(PARTIAL, blob)
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(commands.map(problems), without, "control: with the blob");
}

/// What a trace2 event log holds when git transferred objects.
const TRANSFERS: [&str; 3] = [r#""fetch""#, "upload-pack", r#""index-pack""#];

/// CR-01, D-29: in a `blob:none` clone neither status nor doctor starts a
/// fetch or adds an object. Status exits 0 and does not judge the branch whose
/// landed check needs a blob the clone never had, with the reason. Control: a
/// plain `git log -p` there does fetch, which shows the trace sees a nested
/// fetch, and with the blobs there status judges the branch.
#[test]
fn status_and_doctor_fetch_nothing_in_a_partial_clone() {
    let contract = partial_clone("partial_fetches_nothing");
    let output = in_partial_clone(&contract, "status", CaseInput::default());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let missing = json!([null, null, "missing_objects"]);
    assert_eq!(started_branch_verdict(&one_object(&output)), missing);
    let text = stderr(&output);
    let reason = "    not judged: objects the check needs are not in this clone: it is partial, or \
                  damaged\n";
    assert!(text.contains(reason), "the reason: {text}");

    let output = in_partial_clone(&contract, "doctor", CaseInput::default());
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object["problems"][0]["kind"], json!("hooks_not_installed"));

    let trace = contract.fixture.root.join("control-trace.json");
    let log = command(
        "git",
        &contract.fixture.checkout(PARTIAL),
        &contract.fixture.env,
    )
    .args(["log", "-p", "origin/develop"])
    .env("GIT_TRACE2_EVENT", &trace)
    .output()
    .expect("spawn git log");
    assert!(log.status.success(), "{}", stderr(&log));
    let events = fs::read_to_string(&trace).expect("git wrote its trace");
    assert!(events.contains(TRANSFERS[0]), "control: git log fetched");
    let output = in_partial_clone(&contract, "status", CaseInput::default());
    let judged = json!([false, "not_landed", null]);
    assert_eq!(started_branch_verdict(&one_object(&output)), judged);
}

/// The preset with `feature/x` made by `wsx new` and holding a merge of its
/// own: both its sides change `conf`, the merge resolves that to other text and
/// adds `evil.txt`. develop gets everything but `evil.txt`, fetched, and the
/// workspace branch has the whole branch through `wsx land`, so only that file,
/// which the re-merge of the merge alone shows, is not landed.
fn branch_with_a_merge(name: &str) -> Contract {
    let mut contract = contract(name);
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let feature = format!("{WORK}/.worktrees/{NEW_BRANCH}");
    let fixture = &mut contract.fixture;
    let commit = |fixture: &mut Fixture, path: &[u8], text: &[u8]| {
        fixture
            .write(&feature, path, text)
            .and_then(|()| fixture.commit(&feature, b"feat: change a file\n"))
            .unwrap_or_else(|err| panic!("{err}"));
    };
    commit(fixture, b"conf", b"base\n");
    let git = |fixture: &mut Fixture, args: &[&str]| {
        fixture
            .git_ok(&feature, args.iter().copied())
            .unwrap_or_else(|err| panic!("{err}"));
    };
    git(fixture, &["checkout", "--quiet", "-b", "side"]);
    commit(fixture, b"conf", b"theirs\n");
    git(fixture, &["checkout", "--quiet", NEW_BRANCH]);
    commit(fixture, b"conf", b"ours\n");
    let merge = ["merge", "--quiet", "--no-edit", "side"];
    let stopped = fixture.git(&feature, merge).expect("spawn git merge");
    assert_eq!(stopped.status.code(), Some(1), "the merge conflicts");
    fixture
        .write(&feature, b"evil.txt", b"not landed\n")
        .unwrap_or_else(|err| panic!("{err}"));
    commit(fixture, b"conf", b"merged\n");
    git(fixture, &["branch", "--quiet", "-D", "side"]);
    fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"conf", b"merged\n")?;
            fixture.commit(clone, b"feat: land the file\n").map(drop)
        })
        .and_then(|()| fixture.git_ok(WORK, ["fetch", "--quiet", "origin"]))
        .unwrap_or_else(|err| panic!("{err}"));
    let landed = contract.wsx(&["land", NEW_BRANCH]);
    assert_eq!(landed.status.code(), Some(0), "{}", stderr(&landed));
    contract
}

/// Every key that names a program git may run while it reads, each set in
/// `work` to one that makes `marker`, with the attributes that put the ones
/// that need it on every path.
fn configure_programs(contract: &Contract, marker: &Path) {
    let program = format!("touch '{}'; false", marker.display());
    for key in [
        "merge.evil.driver",
        "merge.default",
        "filter.evil.clean",
        "filter.evil.smudge",
        "filter.evil.process",
        "diff.evil.command",
        "diff.evil.textconv",
        "diff.external",
        "core.fsmonitor",
        "core.pager",
        "pager.log",
        "pager.config",
        "gpg.program",
        "gpg.ssh.program",
        "core.sshCommand",
        "credential.helper",
    ] {
        let value = if key == "merge.default" {
            "evil"
        } else {
            &program
        };
        contract.git(&["config", key, value]);
    }
    for (key, value) in [
        ("merge.renormalize", "true"),
        ("filter.evil.required", "true"),
        ("log.showSignature", "true"),
    ] {
        contract.git(&["config", key, value]);
    }
    let attributes = contract.common_dir().join("info/attributes");
    fs::create_dir_all(attributes.parent().expect("a parent")).expect("create info");
    fs::write(attributes, "* merge=evil filter=evil diff=evil\n").expect("write attributes");
}

/// ER-01, ER-15, D-44: status, doctor and check, on a branch that has a merge
/// of its own, run no program the repository's configuration names and leave
/// every file of its git directory as it was, and the landed check of `wsx rm`
/// refuses the branch without running a merge driver. Control: git's own re-merge there runs one.
#[test]
fn a_branch_with_a_merge_is_judged_with_nothing_run_and_nothing_written() {
    let contract = branch_with_a_merge("merge_read_only");
    let marker = contract.fixture.root.join("program-ran");
    configure_programs(&contract, &marker);
    let _ = fs::remove_file(&marker);
    let git_dir = contract.common_dir();
    let before = every_file(&git_dir);
    for (command, exit) in [("status", 0), ("doctor", 1), ("check", 1)] {
        let output = contract.wsx(&[command, "--json"]);
        assert_eq!(
            output.status.code(),
            Some(exit),
            "{command}: {}",
            stderr(&output)
        );
        if command == "status" {
            let judged = json!([true, "not_landed", null]);
            assert_eq!(started_branch_verdict(&one_object(&output)), judged);
        }
        assert!(!marker.exists(), "{command} ran a configured program");
        assert_unchanged(&before, &git_dir, command);
    }
    // `wsx rm` first asks `git status` whether the worktree is clean, which
    // runs the monitor and the filters as any status the user types does.
    contract.git(&["config", "--unset", "core.fsmonitor"]);
    contract.git(&["config", "--remove-section", "filter.evil"]);
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    assert_eq!(rm_refusal(&object)["kind"], json!("not_landed"));
    assert!(!marker.exists(), "rm ran a configured program");

    let args = ["diff-tree", "--remerge-diff", "-r", NEW_BRANCH];
    let _ = contract.fixture.git(WORK, args);
    assert!(marker.exists(), "control: git's re-merge runs a program");
}

/// RR-01: a conflict resolution that is not on the integration branch keeps the
/// branch from being landed when it reads as the text the stand-in merge driver
/// leaves, the fixed one it once left and the id of a merge with this content's
/// parents included: status says so and `wsx rm` refuses. Everything else of the
/// branch is on the integration, whose own merge resolved the file differently.
#[test]
fn a_resolution_like_the_stand_ins_text_is_not_landed() {
    for (index, resolution) in ["wsx\n", "former id", "mine\n"].into_iter().enumerate() {
        let mut contract = contract(&format!("stand_in_text_{index}"));
        contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
        let attributes = contract.common_dir().join("info/attributes");
        fs::create_dir_all(attributes.parent().expect("a parent")).expect("create info");
        fs::write(attributes, "/conf merge=custom\n").expect("write attributes");
        let feature = format!("{WORK}/.worktrees/{NEW_BRANCH}");
        let base = contract.tip("refs/remotes/origin/develop");
        let fixture = &mut contract.fixture;
        let git = |fixture: &Fixture, args: &[&str]| {
            fixture
                .git_ok(&feature, args.iter().copied())
                .unwrap_or_else(|err| panic!("{err}"));
        };
        let commit = |fixture: &mut Fixture, text: &str| {
            fixture
                .write(&feature, b"conf", text.as_bytes())
                .and_then(|()| fixture.commit(&feature, b"feat: change conf\n"))
                .unwrap_or_else(|err| panic!("{err}"));
        };
        let conflict = |fixture: &Fixture| {
            let merge = ["merge", "--quiet", "--no-edit", "theirs"];
            let stopped = fixture.git(&feature, merge).expect("spawn git merge");
            assert_eq!(stopped.status.code(), Some(1), "the merge conflicts");
        };
        for branch in ["theirs", "ours"] {
            git(fixture, &["checkout", "--quiet", "-b", branch, &base]);
            commit(fixture, &format!("{branch}\n"));
        }
        git(fixture, &["checkout", "--quiet", NEW_BRANCH]);
        git(fixture, &["merge", "--quiet", "--no-edit", "ours"]);
        conflict(fixture);
        if resolution == "former id" {
            commit(fixture, "first\n");
            let id = fixture.git_ok(&feature, ["rev-parse", "HEAD"]);
            let id = id.unwrap_or_else(|err| panic!("{err}"));
            let conf = fixture.checkout(&feature).join("conf");
            fs::write(conf, id).expect("write conf");
            let amend = ["commit", "--quiet", "--all", "--amend", "--no-edit"];
            git(fixture, &amend);
        } else {
            commit(fixture, resolution);
        }
        git(fixture, &["checkout", "--quiet", "-b", "land", "ours"]);
        conflict(fixture);
        commit(fixture, "the integration's\n");
        git(fixture, &["push", "--quiet", "origin", "land:develop"]);
        git(fixture, &["checkout", "--quiet", NEW_BRANCH]);
        git(
            fixture,
            &["branch", "-D", "--quiet", "land", "ours", "theirs"],
        );
        git(fixture, &["fetch", "--quiet", "origin"]);
        let landed = contract.wsx(&["land", NEW_BRANCH]);
        assert_eq!(landed.status.code(), Some(0), "{}", stderr(&landed));

        let status = contract.wsx(&["status", "--json"]);
        let judged = json!([true, "not_landed", null]);
        assert_eq!(
            started_branch_verdict(&one_object(&status)),
            judged,
            "{resolution:?}"
        );
        let (object, _) = contract.rm(NEW_BRANCH, 1);
        let refusal = rm_refusal(&object);
        assert_eq!(refusal["kind"], json!("not_landed"), "{resolution:?}");
        assert_eq!(refusal["paths"], json!(["conf"]), "{resolution:?}");
    }
}

/// TR-01, TR-02, D-48: a merge of the branch's own whose result is not on the
/// integration branch keeps it from being landed when git's re-merge shows no
/// difference there: a file with a driver both sides renamed apart, resolved to
/// git's text merge, and a submodule both sides moved, left at the first
/// parent's commit. Everything else of the branch is on the integration, whose
/// own merge of the two sides ended otherwise. Status says so and `wsx rm`
/// refuses.
#[test]
fn a_merge_result_git_does_not_show_is_not_landed() {
    let body = |first: &str, last: &str| {
        let middle: String = (0..20).map(|line| format!("{line}\n")).collect();
        format!("{first}\n{middle}{last}\n")
    };
    for case in ["rename", "submodule"] {
        let mut contract = contract(&format!("hidden_merge_{case}"));
        contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
        let attributes = contract.common_dir().join("info/attributes");
        fs::create_dir_all(attributes.parent().expect("a parent")).expect("create info");
        fs::write(attributes, "/original merge=custom\n").expect("write attributes");
        let feature = format!("{WORK}/.worktrees/{NEW_BRANCH}");
        let base = contract.tip("refs/remotes/origin/develop");
        let fixture = &mut contract.fixture;
        let root = fixture.checkout(&feature);
        let git = |args: &[&str]| {
            fixture
                .git_ok(&feature, args.iter().copied())
                .unwrap_or_else(|err| panic!("{err}"));
        };
        let put = |path: &str, text: String| {
            fs::write(root.join(path), text).expect("write a file");
            git(&["add", path]);
        };
        let link = |digit: &str| {
            let entry = format!("160000,{},sm", digit.repeat(40));
            git(&["update-index", "--add", "--cacheinfo", &entry]);
        };
        let renames = case == "rename";
        git(&["checkout", "--quiet", "-b", "fork", &base]);
        if renames {
            put("original", body("a", "a"));
        } else {
            link("a");
        }
        git(&["commit", "--quiet", "-m", "fork"]);
        for (side, to, text, digit) in [
            ("one", "left", body("L", "a"), "b"),
            ("two", "right", body("a", "R"), "c"),
        ] {
            git(&["checkout", "--quiet", "-b", side, "fork"]);
            if renames {
                git(&["mv", "original", to]);
                put(to, text);
            } else {
                link(digit);
                put(&format!("{side}.txt"), side.to_owned());
            }
            git(&["commit", "--quiet", "-m", side]);
        }
        let merge = |start: &str, left: String, digit: &str| {
            git(&["checkout", "--quiet", start]);
            git(&["merge", "--quiet", "--no-edit", "one"]);
            let two = ["merge", "--quiet", "--no-commit", "-s", "ours", "two"];
            git(&two);
            if renames {
                put("left", left.clone());
                if left == body("L", "R") {
                    put("right", left);
                }
            } else {
                link(digit);
                put("two.txt", "two".to_owned());
            }
            git(&["commit", "--quiet", "-m", "merge"]);
        };
        git(&["branch", "land", "fork"]);
        merge("land", body("dev", "dev"), "c");
        git(&["push", "--quiet", "origin", "land:develop"]);
        merge(NEW_BRANCH, body("L", "R"), "b");
        git(&["branch", "-D", "--quiet", "land", "fork", "one", "two"]);
        git(&["fetch", "--quiet", "origin"]);
        let landed = contract.wsx(&["land", NEW_BRANCH]);
        assert_eq!(landed.status.code(), Some(0), "{}", stderr(&landed));

        let status = contract.wsx(&["status", "--json"]);
        let judged = json!([true, "not_landed", null]);
        assert_eq!(
            started_branch_verdict(&one_object(&status)),
            judged,
            "{case}"
        );
        let (object, _) = contract.rm(NEW_BRANCH, 1);
        assert_eq!(rm_refusal(&object)["kind"], json!("not_landed"), "{case}");
    }
}

/// RR-02, D-46: in a `blob:none` clone that lacks blobs a merge of the branch
/// needs, status fetches nothing and says that objects are missing, and
/// `wsx rm`, where git may fetch, judges the branch as in a whole clone, with
/// `--force` too. It fetches no ref: the integration branch has moved on the
/// remote, and its ref here has not.
#[test]
fn rm_in_a_partial_clone_judges_a_merge_whose_blobs_are_not_there() {
    let mut contract = branch_with_a_merge("rm_partial_merge");
    let allow = ["uploadpack.allowFilter", "uploadpack.allowAnySHA1InWant"];
    for key in allow {
        contract
            .fixture
            .git_ok("remotes/origin.git", ["config", key, "true"])
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let push = ["push", "--quiet", "origin", NEW_BRANCH, "workspace/dev"];
    contract.git(&push);
    clone_with_a_started_branch(&mut contract, PARTIAL, &["--filter=blob:none"]);
    let feature = format!("{PARTIAL}/.worktrees/{NEW_BRANCH}");
    let theirs = format!("origin/{NEW_BRANCH}");
    contract
        .fixture
        .git_ok(&feature, ["reset", "--quiet", "--hard", &theirs])
        .and_then(|_| {
            contract
                .fixture
                .advance_remote("origin", "develop", |fixture, clone| {
                    fixture.write(clone, b"later", b"later\n")?;
                    fixture.commit(clone, b"feat: go on\n").map(drop)
                })
        })
        .unwrap_or_else(|err| panic!("{err}"));
    let develop = || {
        contract
            .fixture
            .git_ok(PARTIAL, ["rev-parse", "refs/remotes/origin/develop"])
            .unwrap_or_else(|err| panic!("{err}"))
    };
    let before = develop();
    let status = in_partial_clone(&contract, "status", CaseInput::default());
    let judged = started_branch_verdict(&one_object(&status));
    assert_eq!(judged, json!([null, null, "missing_objects"]));
    for (force, exit) in [(false, 1), (true, 0)] {
        let mut argv: Vec<OsString> = ["rm", "--json", NEW_BRANCH].map(Into::into).to_vec();
        argv.extend(force.then(|| "--force".into()));
        let output = run_wsx_in(
            &contract.fixture.checkout(PARTIAL),
            &contract.fixture.env,
            &argv,
            &CaseInput::default(),
        );
        assert_eq!(output.status.code(), Some(exit), "{}", stderr(&output));
        if !force {
            let object = one_object(&output);
            assert_eq!(rm_refusal(&object)["kind"], json!("not_landed"));
        }
        assert_eq!(develop(), before, "rm moved the remote-tracking ref");
    }
}

/// RR-04: with a relative `TMPDIR` or an empty one, status and `wsx rm` judge a
/// branch that has a merge as they do without, and leave nothing in it.
#[test]
fn a_relative_temporary_directory_changes_no_verdict() {
    let contract = branch_with_a_merge("relative_tmpdir");
    let tmp = contract.fixture.root.join("tmp");
    fs::create_dir(&tmp).expect("create a temporary directory");
    let up = contract.fixture.checkout(WORK);
    let up = up
        .strip_prefix(&contract.fixture.root)
        .expect("below the root");
    let relative: PathBuf = up.components().map(|_| "..").chain(["tmp"]).collect();
    for dir in [relative.as_os_str(), OsStr::new("")] {
        let input = with_var(CaseInput::default(), "TMPDIR", dir);
        let status = contract.wsx_with("status", &input, true);
        assert_eq!(status.status.code(), Some(0), "{}", stderr(&status));
        let judged = started_branch_verdict(&one_object(&status));
        assert_eq!(judged, json!([true, "not_landed", null]), "{dir:?}");
        let input = CaseInput {
            args: vec![NEW_BRANCH.into()],
            ..input
        };
        let rm = contract.wsx_with("rm", &input, true);
        assert_eq!(rm.status.code(), Some(1), "{}", stderr(&rm));
        assert_eq!(rm_refusal(&one_object(&rm))["kind"], json!("not_landed"));
        assert_eq!(every_file(&tmp).len(), 0, "{dir:?}: a file is left");
    }
}

/// ER-02, D-44: with an object directory that cannot be written, status still
/// finds what the branch's merge changed and calls it not landed, and `wsx rm`
/// refuses it and removes nothing. As root the mode stops no write, and the
/// test then shows only that both answers are right.
#[test]
fn an_unwritable_object_directory_makes_no_branch_landed() {
    let contract = branch_with_a_merge("merge_unwritable");
    let objects = contract.common_dir().join("objects");
    let mode = |mode| {
        fs::set_permissions(&objects, fs::Permissions::from_mode(mode)).expect("chmod objects");
    };
    mode(0o555);
    let status = contract.wsx(&["status", "--json"]);
    let rm = contract.wsx(&["rm", "--json", NEW_BRANCH]);
    mode(0o755);
    assert_eq!(status.status.code(), Some(0), "{}", stderr(&status));
    let judged = json!([true, "not_landed", null]);
    assert_eq!(started_branch_verdict(&one_object(&status)), judged);
    assert_eq!(rm.status.code(), Some(1), "{}", stderr(&rm));
    let refusal = one_object(&rm);
    assert_eq!(rm_refusal(&refusal)["kind"], json!("not_landed"));
    assert!(
        contract.has_ref("refs/heads/feature/x"),
        "the branch is kept"
    );
}

/// #142, D-39: in a treeless clone (`--filter=tree:0`) that fetched a new
/// integration tip with a plain `git fetch`, check, status and doctor each
/// refuse with a kind of their own and exit 6, naming the cause and the one
/// git command that fetches the trees, and start no transfer themselves. That
/// command, pasted, lets each of them read the repository again. Control:
/// before the fetch, with the trees of the clone's checkout there, none of
/// them fails.
#[test]
fn a_treeless_clone_is_refused_with_the_command_that_fetches_the_trees() {
    let fetch = ["fetch", "--quiet", "origin"];
    treeless_refusal(
        "treeless_refusal",
        "develop",
        &fetch,
        "refs/remotes/origin/develop",
    );
}

/// #142, D-39: the same refusal when the tree that is missing is the
/// workspace tip's own, which the read of the manifest needs before any
/// tree is compared: a fetch moved the branch while it was not checked out.
/// The command names the workspace branch's ref.
#[test]
fn a_treeless_clone_without_the_workspace_tree_is_refused_the_same_way() {
    let fetch = ["fetch", "--quiet", "origin", "workspace/dev:workspace/dev"];
    treeless_refusal(
        "treeless_workspace_tree",
        "workspace/dev",
        &fetch,
        "refs/heads/workspace/dev",
    );
}

/// The other commands that resolve the model, as argv: each can print the
/// refusal of a missing workspace tree. `pre-commit` is not here: with HEAD
/// detached, as in this clone, it applies no branch rule and reads no model.
const OTHER_MODEL_COMMANDS: [&[&str]; 8] = [
    &["init"],
    &["cut", "feature/x"],
    &["sync"],
    &["new", "feature/y"],
    &["update", "feature/x"],
    &["land", "feature/x"],
    &["rm", "feature/x"],
    &["pre-push", "origin", "url"],
];

/// In a treeless clone of the preset with the workspace branch's files and
/// the integration tip's trees there: `advanced` gains a commit on `origin`,
/// `fetch` brings it in, and check, status and doctor must then refuse with
/// `partial_clone_trees_missing` and the command for `full_ref`, which
/// pasted lets each read again. HEAD is detached first, so a fetch may move
/// the workspace branch.
fn treeless_refusal(name: &str, advanced: &str, fetch: &[&str], full_ref: &str) {
    let mut contract = treeless_clone(name);
    let commands = ["check", "status", "doctor"];
    let read = |contract: &Contract, case: &str| {
        for command in commands {
            let output = in_partial_clone(contract, command, CaseInput::default());
            let text = stderr(&output);
            assert_ne!(output.status.code(), Some(6), "{case}, {command}: {text}");
            let object = one_object(&output);
            assert_eq!(object.get("error"), None, "{case}, {command}: {text}");
        }
    };
    read(&contract, "control: before the fetch");

    contract
        .fixture
        .advance_remote("origin", advanced, |fixture, clone| {
            fixture.write(clone, b"src/new/deep.txt", b"upstream\n")?;
            fixture.commit(clone, b"feat: a new directory\n")
        })
        .and_then(|()| contract.fixture.git_ok(PARTIAL, fetch.iter().copied()))
        .unwrap_or_else(|err| panic!("{err}"));
    let repair = format!("git ls-tree --full-tree -r -t {full_ref} >/dev/null");
    let repair = repair.as_str();
    for command in commands {
        let output = in_partial_clone(&contract, command, CaseInput::default());
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(6), "{command}: {text}");
        let error = &one_object(&output)["error"];
        assert_eq!(
            error["kind"],
            json!("partial_clone_trees_missing"),
            "{command}: {text}"
        );
        assert_eq!(error["exit_code"], json!(6), "{command}");
        let message = error["message"].as_str().expect("a message");
        assert_eq!(text, format!("wsx {command}: {message}\n"), "{command}");
        assert!(
            text.contains("partial clone"),
            "{command}: the cause: {text}"
        );
        assert!(text.contains("fetches nothing"), "{command}: {text}");
        let lines: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix('\t'))
            .collect();
        assert_eq!(lines, [repair], "{command}: the one command: {text}");
    }
    // Every other command that resolves the model prints the same refusal,
    // with the command on a line of its own that starts with a tab.
    if full_ref.starts_with("refs/heads/") {
        for args in OTHER_MODEL_COMMANDS {
            let argv: Vec<OsString> = args.iter().chain(&["--json"]).map(OsString::from).collect();
            let clone = contract.fixture.checkout(PARTIAL);
            let output = run_wsx_in(&clone, &contract.fixture.env, &argv, &CaseInput::default());
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(6), "{args:?}: {text}");
            let error = &one_object(&output)["error"];
            let kind = json!("partial_clone_trees_missing");
            assert_eq!(error["kind"], kind, "{args:?}: {text}");
            let lines: Vec<&str> = text
                .lines()
                .filter_map(|line| line.strip_prefix('\t'))
                .collect();
            assert_eq!(lines, [repair], "{args:?}: the one command: {text}");
        }
    }

    // Pasted in a subdirectory, where ls-tree reads only that directory by
    // default (ER-04).
    let inner = contract.fixture.checkout(PARTIAL).join("inner");
    fs::create_dir_all(&inner).expect("create a subdirectory");
    let pasted = command("sh", &inner, &contract.fixture.env)
        .args(["-ec", repair])
        .output()
        .expect("spawn sh");
    assert!(pasted.status.success(), "{}", stderr(&pasted));
    read(&contract, "after the printed command");
}

/// ER-05: the refusal names the ref whose tree is missing. The root trees of
/// both tips are there, so the manifest reads, and a directory's tree is
/// missing on one side only: the command for that side is the one that
/// helps, and the other side's changes nothing.
#[test]
fn a_treeless_refusal_names_the_ref_whose_tree_is_missing() {
    for (branch, full_ref) in [
        ("workspace/dev", "refs/heads/workspace/dev"),
        ("develop", "refs/remotes/origin/develop"),
    ] {
        let mut contract = treeless_clone(&format!("treeless_ref_{}", branch.len()));
        let refspec = format!("{branch}:{full_ref}");
        contract
            .fixture
            .advance_remote("origin", branch, |fixture, clone| {
                fixture.write(clone, b"src/new/deep.txt", b"upstream\n")?;
                fixture.commit(clone, b"feat: a new directory\n")
            })
            .and_then(|()| {
                let fetch = ["fetch", "--quiet", "--filter=tree:1", "origin", &refspec];
                contract.fixture.git_ok(PARTIAL, fetch)
            })
            .unwrap_or_else(|err| panic!("{err}"));
        let repair = format!("git ls-tree --full-tree -r -t {full_ref} >/dev/null");
        for command in ["check", "status", "doctor"] {
            let output = in_partial_clone(&contract, command, CaseInput::default());
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(6), "{branch}, {command}: {text}");
            let lines: Vec<&str> = text
                .lines()
                .filter_map(|line| line.strip_prefix('\t'))
                .collect();
            assert_eq!(lines, [repair.as_str()], "{branch}, {command}: {text}");
        }
        let clone = contract.fixture.checkout(PARTIAL);
        let pasted = command("sh", &clone, &contract.fixture.env)
            .args(["-ec", &repair])
            .output()
            .expect("spawn sh");
        assert!(pasted.status.success(), "{}", stderr(&pasted));
        let output = in_partial_clone(&contract, "check", CaseInput::default());
        assert_ne!(
            output.status.code(),
            Some(6),
            "{branch}: {}",
            stderr(&output)
        );
    }
}

/// A contract whose `PARTIAL` is a configured treeless clone of the preset
/// with the workspace branch's files and the integration tip's trees there,
/// and HEAD detached, so a fetch may move the workspace branch.
fn treeless_clone(name: &str) -> Contract {
    let contract = contract(name);
    let url = format!(
        "file://{}",
        contract.fixture.root.join("remotes/origin.git").display()
    );
    let mut steps: Vec<(&str, Vec<&str>)> = vec![
        (
            "remotes/origin.git",
            vec!["config", "uploadpack.allowFilter", "true"],
        ),
        (
            ".",
            vec!["clone", "--quiet", "--filter=tree:0", &url, PARTIAL],
        ),
    ];
    for (key, value) in [
        ("wsx.sourceBranch", "workspace/dev"),
        ("wsx.baseRef", "develop"),
        ("wsx.baseRemote", "origin"),
    ] {
        steps.push((PARTIAL, vec!["config", "--local", key, value]));
    }
    let workspace = "origin/workspace/dev";
    steps.push((
        PARTIAL,
        vec!["checkout", "--quiet", "-B", "workspace/dev", workspace],
    ));
    // The trees of the integration tip as cloned, which the checkout of the
    // workspace branch did not all need.
    steps.push((PARTIAL, vec!["ls-tree", "-r", "-t", "origin/develop"]));
    steps.push((PARTIAL, vec!["checkout", "--quiet", "--detach"]));
    for (checkout, args) in steps {
        contract
            .fixture
            .git_ok(checkout, args)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    contract
}

/// ER-05: a tree both branches share is not in the diff between them, so only
/// the listing for `core.hooksPath` needs it; when it is missing the refusal is
/// the same. Control: without the key nothing reads it and check answers.
#[test]
fn a_tree_only_the_hook_check_needs_is_refused_the_same_way() {
    let contract = treeless_clone("treeless_hooks");
    let clone = contract.fixture.checkout(PARTIAL);
    fs::remove_dir_all(&clone).expect("remove the clone");
    let origin = contract.fixture.root.join("remotes/origin.git");
    let url = format!("file://{}", origin.display());
    let steps: [(&str, &[&str]); 7] = [
        (
            ".",
            &["clone", "--quiet", "-n", "--filter=tree:1", &url, PARTIAL],
        ),
        (PARTIAL, &["config", "wsx.sourceBranch", "workspace/dev"]),
        (PARTIAL, &["config", "wsx.baseRef", "develop"]),
        (PARTIAL, &["config", "wsx.baseRemote", "origin"]),
        (
            PARTIAL,
            &["branch", "--quiet", "workspace/dev", "origin/workspace/dev"],
        ),
        (PARTIAL, &["cat-file", "-p", "workspace/dev:.wsx.conf"]),
        // Brings the trees that differ, and only those.
        (
            PARTIAL,
            &["diff-tree", "-r", "origin/develop", "workspace/dev"],
        ),
    ];
    for (checkout, args) in steps {
        contract
            .fixture
            .git_ok(checkout, args.iter().copied())
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let check = || in_partial_clone(&contract, "check", CaseInput::default());
    let control = check();
    let text = stderr(&control);
    assert_ne!(control.status.code(), Some(6), "control: {text}");
    contract
        .fixture
        .git_ok(PARTIAL, ["config", "core.hooksPath", "hooks"])
        .unwrap_or_else(|err| panic!("{err}"));
    let output = check();
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(6), "{text}");
    let repair = "\n\tgit ls-tree --full-tree -r -t refs/remotes/origin/develop >/dev/null\n";
    assert!(text.contains(repair), "{text}");
}

/// The operator's amendment of Phase 4's D-16 (2026-12-27, D-42): in a clone
/// that is not configured, a missing tree of the inferred workspace branch is
/// not read as "not configured", because wsx cannot tell whether `.wsx.conf`
/// is in it. The refusal and its command are those of a configured clone, and
/// the push guard still exits 0 there. The printed command brings the real
/// answer: exit 3 when the branch has no manifest, and the inferred model when
/// it has one.
#[test]
fn a_treeless_clone_that_is_not_configured_is_refused_until_its_trees_are_there() {
    for manifest in [false, true] {
        let mut contract = treeless_clone(&format!("treeless_unconfigured_{manifest}"));
        for key in ["wsx.sourceBranch", "wsx.baseRef", "wsx.baseRemote"] {
            contract
                .fixture
                .git_ok(PARTIAL, ["config", "--local", "--unset", key])
                .unwrap_or_else(|err| panic!("{err}"));
        }
        let wsx = |contract: &Contract, args: &[&str]| {
            let argv: Vec<OsString> = args.iter().chain(&["--json"]).map(OsString::from).collect();
            let clone = contract.fixture.checkout(PARTIAL);
            run_wsx_in(&clone, &contract.fixture.env, &argv, &CaseInput::default())
        };
        let control = wsx(&contract, &["check"]);
        let object = one_object(&control);
        assert_eq!(object.get("error"), None, "control: {}", stderr(&control));

        contract
            .fixture
            .advance_remote("origin", "workspace/dev", |fixture, clone| {
                fixture.write(clone, b"src/new/deep.txt", b"upstream\n")?;
                if !manifest {
                    fixture.remove(clone, b".wsx.conf")?;
                }
                fixture.commit(clone, b"feat: a new directory\n")
            })
            .and_then(|()| {
                let fetch = ["fetch", "--quiet", "origin", "workspace/dev:workspace/dev"];
                contract.fixture.git_ok(PARTIAL, fetch)
            })
            .unwrap_or_else(|err| panic!("{err}"));
        let repair = "git ls-tree --full-tree -r -t refs/heads/workspace/dev >/dev/null";
        let reads: [&[&str]; 3] = [&["check"], &["status"], &["doctor"]];
        for args in reads.iter().chain(&OTHER_MODEL_COMMANDS) {
            let output = wsx(&contract, args);
            let text = stderr(&output);
            if args[0] == "pre-push" {
                assert_eq!(output.status.code(), Some(0), "the guard: {text}");
                continue;
            }
            assert_eq!(output.status.code(), Some(6), "{args:?}: {text}");
            let kind = json!("partial_clone_trees_missing");
            assert_eq!(
                one_object(&output)["error"]["kind"],
                kind,
                "{args:?}: {text}"
            );
            let lines: Vec<&str> = text
                .lines()
                .filter_map(|line| line.strip_prefix('\t'))
                .collect();
            assert_eq!(lines, [repair], "{args:?}: the one command: {text}");
        }

        let clone = contract.fixture.checkout(PARTIAL);
        let pasted = command("sh", &clone, &contract.fixture.env)
            .args(["-ec", repair])
            .output()
            .expect("spawn sh");
        assert!(pasted.status.success(), "{}", stderr(&pasted));
        for args in [["check"], ["status"]] {
            let output = wsx(&contract, &args);
            let text = stderr(&output);
            let object = one_object(&output);
            if manifest {
                assert_eq!(object.get("error"), None, "{args:?}: {text}");
            } else {
                assert_eq!(output.status.code(), Some(3), "{args:?}: {text}");
                let kind = json!("not_configured");
                assert_eq!(object["error"]["kind"], kind, "{args:?}: {text}");
            }
        }
    }
}

/// CR-01, D-29: with the promisor remote gone from disk, status still exits 0
/// with the same reason, and doctor diagnoses the clone.
#[test]
fn a_partial_clone_with_no_reachable_remote_is_reported() {
    let contract = partial_clone("partial_unreachable");
    let origin = contract.fixture.root.join("remotes/origin.git");
    fs::rename(&origin, origin.with_extension("moved")).expect("move the remote away");
    let output = in_partial_clone(&contract, "status", CaseInput::default());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let missing = json!([null, null, "missing_objects"]);
    assert_eq!(started_branch_verdict(&one_object(&output)), missing);
    let output = in_partial_clone(&contract, "doctor", CaseInput::default());
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
}

/// D-28, D-29: a failure of the landed check that is not a missing object fails
/// the run, in a partial clone too: a git that fails naming no object, and one
/// that names an object the clone has. An object missing from a full clone, where
/// nothing promised it, is a broken repository and fails the run as well.
#[test]
fn status_fails_when_the_landed_check_fails_for_another_reason() {
    let contract = partial_clone("partial_other_failure");
    let clone = contract.fixture.checkout(PARTIAL);
    let head = contract
        .fixture
        .git_ok(PARTIAL, ["rev-parse", "HEAD"])
        .unwrap_or_else(|err| panic!("{err}"));
    let head = String::from_utf8(head).expect("rev-parse prints hex");
    let git = system_git(&contract.fixture.env);
    for (case, message) in [
        ("no-object", "fatal: broken".to_owned()),
        (
            "present-object",
            format!("fatal: unable to read {}", head.trim_end()),
        ),
    ] {
        let bin = contract.fixture.root.join(case);
        write_script(
            &bin.join("git"),
            &format!(
                "#!/bin/sh\ncase \"$*\" in *'diff-tree --stdin --always -p'*) echo '{message}' >&2; exit 128;; \
                 esac\nexec {} \"$@\"\n",
                sh_quote(Path::new(&git))
            ),
        );
        let mut path = bin.into_os_string();
        path.push(":");
        path.push(path_of(&contract));
        let input = with_var(CaseInput::default(), "PATH", path);
        let output = run_wsx_in(
            &clone,
            &contract.fixture.env,
            &["status".into(), "--json".into()],
            &input,
        );
        assert_eq!(output.status.code(), Some(6), "{case}: {}", stderr(&output));
        assert_eq!(
            one_object(&output)["error"]["kind"],
            json!("git_failed"),
            "{case}"
        );
    }

    let mut full = self::contract("full_missing_object");
    full.started_feature(RM_FILE.0, RM_FILE.1);
    full.ten_lines_land_upstream(&[(2, "one")]);
    let blob = full.tip("refs/remotes/origin/develop:src/ten.txt");
    full.ten_lines_land_upstream(&[(2, "two")]);
    let (object, _) = status_ok(&full);
    let judged = json!([false, "not_landed", null]);
    assert_eq!(started_branch_verdict(&object), judged, "control");
    let loose = full.common_dir().join("objects").join(&blob[..2]);
    fs::remove_file(loose.join(&blob[2..])).expect("the blob is a loose object");
    let output = full.wsx(&["status", "--json"]);
    assert_eq!(output.status.code(), Some(6), "stderr: {}", stderr(&output));
    assert_eq!(one_object(&output)["error"]["kind"], json!("git_failed"));
}

/// D-24, D-28: in a real depth-1 clone status exits 0, marks the history
/// shallow, counts as git counts there, and gives the branch wsx made neither
/// half of a verdict, with the reason. The entries without a branch and
/// without a record keep their own reason. The same steps in a full clone, the
/// control, judge the branch.
#[test]
fn status_in_a_shallow_repo() {
    let mut contract = contract("status_shallow_clone");
    let depth = ["--depth", "1", "--no-single-branch"];
    let verdict = |object: &Map<String, Value>, branch: Value| {
        let mut entries = object["worktrees"].as_array().expect("an array").iter();
        let entry = entries.find(|entry| entry["branch"] == branch);
        let entry = entry.unwrap_or_else(|| panic!("no worktree on {branch}"));
        json!([entry["merged"], entry["landed"], entry["not_judged"]])
    };
    for (name, depth, shallow, judged) in [
        (
            "full",
            &depth[..0],
            false,
            json!([false, "not_landed", null]),
        ),
        (
            "shallow",
            &depth[..],
            true,
            json!([null, null, "shallow_history"]),
        ),
    ] {
        let (object, counts) = status_in_a_clone(&mut contract, name, depth);
        assert_eq!(object["history"]["shallow"], json!(shallow), "{name}");
        assert_eq!(
            json!([object["ahead"], object["behind"]]),
            json!(counts),
            "{name}"
        );
        assert_eq!(verdict(&object, json!(NEW_BRANCH)), judged, "{name}");
        for (branch, reason) in [
            (json!("workspace/dev"), "unrecorded"),
            (Value::Null, "no_branch"),
        ] {
            assert_eq!(
                verdict(&object, branch),
                json!([null, null, reason]),
                "{name}"
            );
        }
    }
}

/// D-09 and D-26: each broken cut record beside an intact one makes status
/// exit 5 naming the record's ref, with no worktree and no cut in the
/// object. With the intact record alone (control), before and after them all,
/// it exits 0 and lists that cut.
#[test]
fn status_refuses_each_broken_cut_record() {
    let contract = contract("status_broken_records");
    let tip = contract.tip("refs/heads/workspace/dev");
    write_cut_record(&contract.fixture, CUT_RECORD, &valid_cut_record(&tip))
        .unwrap_or_else(|err| panic!("{err}"));
    let intact_alone = |when: &str| {
        let (object, _) = status_ok(&contract);
        let cuts = object["cuts"].as_array().expect("an array");
        let branches: Vec<&Value> = cuts.iter().map(|cut| &cut["pr_branch"]).collect();
        assert_eq!(branches, [CUT_PR], "{when}");
    };
    intact_alone("before the broken records");
    for (case, make) in BROKEN_CUT_RECORDS {
        let full = format!("refs/wsx/cut/rec/{case}");
        make(&contract, &full);
        let output = contract.wsx(&["status", "--json"]);
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(5), "{case}: {err}");
        let object = one_object(&output);
        assert_eq!(object["error"]["kind"], "cut_record_invalid", "{case}");
        let message = object["error"]["message"].as_str().expect("a message");
        assert!(message.contains(&full), "{case}: {message}");
        for field in ["worktrees", "cuts"] {
            assert!(!object.contains_key(field), "{case}: {field} in {object:?}");
        }
        fs::remove_file(contract.common_dir().join(&full)).expect("remove the broken record");
    }
    intact_alone("after the broken records");
}

/// IN-04: git reads the records behind a symlinked directory under
/// `refs/wsx/cut` and leaves out a corrupt one there, which wsx would not see
/// either. Status exits 5 naming the link rather than report no such cut, and
/// says to replace the link, not to delete a ref. Controls: the same record in
/// a real directory is refused by its own name, and with neither the intact
/// record alone is reported.
#[test]
fn status_refuses_a_symlinked_cut_record_directory() {
    let contract = contract("status_linked_records");
    let tip = contract.tip("refs/heads/workspace/dev");
    write_cut_record(&contract.fixture, CUT_RECORD, &valid_cut_record(&tip))
        .unwrap_or_else(|err| panic!("{err}"));
    let refused = |named: &str| {
        let output = contract.wsx(&["status", "--json"]);
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(5), "{named}: {err}");
        let object = one_object(&output);
        assert_eq!(object["error"]["kind"], json!("cut_record_invalid"));
        let message = object["error"]["message"].as_str().expect("a message");
        assert!(message.contains(named), "{named}: {message}");
        message.to_owned()
    };
    let real = contract.common_dir().join("refs/wsx/cut/real");
    contract.write_loose_ref("refs/wsx/cut/real/broken", b"garbage\n");
    refused("refs/wsx/cut/real/broken");

    let elsewhere = contract.fixture.root.join("elsewhere");
    fs::rename(&real, &elsewhere).expect("move the records away");
    status_ok(&contract);
    let link = contract.common_dir().join("refs/wsx/cut/linked");
    std::os::unix::fs::symlink(&elsewhere, &link).expect("link the directory");
    let message = refused("refs/wsx/cut/linked is a symbolic link to a directory");
    assert!(!message.contains("update-ref"), "{message}");
    fs::remove_file(&link).expect("remove the link");
    status_ok(&contract);
}

/// The status cases of the two exhaustive tests: a repository without and
/// with divergence, one with a cut and one with only its record left, one
/// whose workspace branch is inferred and one with a worktree in every state
/// (exit 0), two candidates (exit 3), a usage error (exit 2) and a base
/// remote that does not exist (exit 4).
fn status_cases(prefix: &str) -> Vec<NamedCase> {
    let reported = contract(&format!("{prefix}_status_reported"));
    let diverged = with_note(&format!("{prefix}_status_diverged"));
    let inferred = contract(&format!("{prefix}_status_inferred"));
    inferred.unset_source_branch();
    let worktrees = every_worktree(&format!("{prefix}_status_worktrees"));
    let cut = cut_fixture(&format!("{prefix}_status_cut"), true);
    cut.cut(CUT_PR, 0);
    let source_gone = contract(&format!("{prefix}_status_source_gone"));
    let tip = source_gone.tip("refs/heads/workspace/dev");
    write_cut_record(&source_gone.fixture, CUT_RECORD, &valid_cut_record(&tip))
        .unwrap_or_else(|err| panic!("{err}"));
    let candidates = two_candidates(&format!("{prefix}_status_candidates"));
    let usage = contract(&format!("{prefix}_status_usage"));
    let bad_base = bad_base_remote(&format!("{prefix}_status_bad_base_remote"));
    let bogus = CaseInput {
        args: vec!["--bogus".into()],
        ..CaseInput::default()
    };
    vec![
        (
            "reported",
            outcome_case(reported, 0, |object| {
                assert_eq!(object["configured"], json!(true));
                assert_eq!(object["problems"], json!([]));
                assert_eq!(object["worktrees"].as_array().map(Vec::len), Some(1));
                assert_eq!(object["cuts"], json!([]));
            }),
        ),
        (
            "cut",
            outcome_case(cut, 0, |object| {
                assert_eq!(object["cuts"][0]["pr_branch"], json!(CUT_PR));
            }),
        ),
        (
            "source_gone",
            outcome_case(source_gone, 0, |object| {
                assert_eq!(object["cuts"][0]["source_moved"], Value::Null);
            }),
        ),
        (
            "diverged",
            outcome_case(diverged, 0, |object| {
                assert_eq!(object["problems"][0]["kind"], json!("undeclared_added"));
            }),
        ),
        (
            "inferred",
            outcome_case(inferred, 0, |object| {
                assert_eq!(object["configured"], json!(false));
                assert_eq!(object["workspace"]["branch"], json!("workspace/dev"));
            }),
        ),
        (
            "worktrees",
            outcome_case(worktrees, 0, |object| {
                assert_eq!(object["worktrees"].as_array().map(Vec::len), Some(11));
            }),
        ),
        (
            "candidates",
            failing(candidates, CaseInput::default(), 3, "workspace_candidates"),
        ),
        ("usage", failing(usage, bogus, 2, "usage")),
        (
            "bad_base_remote",
            failing(bad_base, CaseInput::default(), 4, "no_such_remote"),
        ),
    ]
}

/// The doctor cases of the two exhaustive tests: a healthy repository (exit
/// 0), one without the hooks, one with a record that is not wsx's, one whose
/// pre-push event git has turned off, one with every
/// kind of divergence, one that never fetched its base ref and one on a Git below
/// both requirements (exit 1), two candidates (exit 3) and a usage
/// error (exit 2).
fn doctor_cases(prefix: &str) -> Vec<NamedCase> {
    let healthy = contract(&format!("{prefix}_doctor_healthy"));
    wsx_ok(&healthy, &["install-hooks"]);
    let no_hooks = contract(&format!("{prefix}_doctor_no_hooks"));
    let conflict = contract(&format!("{prefix}_doctor_conflict"));
    conflict.git(&["config", "hook.wsx-pre-commit.command", "my-own-check"]);
    let event_off = contract(&format!("{prefix}_doctor_event_off"));
    wsx_ok(&event_off, &["install-hooks"]);
    event_off.git(&["config", "hook.pre-push.enabled", "false"]);
    let diverged = all_kinds(&format!("{prefix}_doctor_diverged"));
    let missing_base = unfetched_base(&format!("{prefix}_doctor_missing_base"));
    let old_git = contract(&format!("{prefix}_doctor_old_git"));
    let bin = old_git.fixture.root.join("old-git-bin");
    // Any call but `--version` fails, so the case would lose its exit code.
    write_script(
        &bin.join("git"),
        "#!/bin/sh\n[ \"$*\" = --version ] || exit 97\necho git version 2.53.0.vendor.1\n",
    );
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(path_of(&old_git));
    let candidates = two_candidates(&format!("{prefix}_doctor_candidates"));
    let usage = contract(&format!("{prefix}_doctor_usage"));
    let bogus = CaseInput {
        args: vec!["--bogus".into()],
        ..CaseInput::default()
    };
    vec![
        (
            "healthy",
            outcome_case(healthy, 0, |object| {
                assert_eq!(object["registration"], json!("exact"));
                assert_eq!(object["problems"], json!([]));
            }),
        ),
        (
            "no_hooks",
            outcome_case(no_hooks, 1, |object| {
                assert_eq!(object["problems"][0]["kind"], json!("hooks_not_installed"));
            }),
        ),
        (
            "conflict",
            outcome_case(conflict, 1, |object| {
                assert_eq!(object["registration"], json!("conflict"));
                assert_eq!(object["problems"][0]["kind"], json!("hooks_conflict"));
            }),
        ),
        (
            "event_off",
            outcome_case(event_off, 1, |object| {
                assert_eq!(object["problems"][0]["kind"], json!("hook_event_disabled"));
                assert_eq!(object["problems"][0]["event"], json!("pre-push"));
            }),
        ),
        ("diverged", outcome_case(diverged, 1, assert_all_kinds)),
        (
            "missing_base",
            outcome_case(missing_base, 1, |object| {
                assert_eq!(object["problems"][1]["kind"], json!("base_ref_missing"));
                assert_eq!(object["skipped"].as_array().map(Vec::len), Some(2));
            }),
        ),
        (
            "old_git",
            JsonCase {
                input: with_var(CaseInput::default(), "PATH", path),
                ..outcome_case(old_git, 1, |object| {
                    assert_eq!(object["registration"], Value::Null);
                    assert_eq!(object["problems"].as_array().map(Vec::len), Some(2));
                    assert_eq!(object["skipped"].as_array().map(Vec::len), Some(4));
                })
            },
        ),
        (
            "candidates",
            failing(candidates, CaseInput::default(), 3, "workspace_candidates"),
        ),
        ("usage", failing(usage, bogus, 2, "usage")),
    ]
}

/// Runs doctor without and with `--json`, each of which must exit `exit`: the
/// verdict on stdout and the findings on stderr of the first, and the object of
/// the second, whose stderr holds both texts (D-21).
fn doctor(contract: &Contract, exit: i32) -> (String, String, Map<String, Value>) {
    doctor_in(contract, WORK, &CaseInput::default(), exit)
}

/// `doctor` run in `checkout` of `contract`'s tree, with `input`'s variables.
fn doctor_in(
    contract: &Contract,
    checkout: &str,
    input: &CaseInput,
    exit: i32,
) -> (String, String, Map<String, Value>) {
    let cwd = contract.fixture.checkout(checkout);
    let wsx = |args: &[&str]| {
        let argv: Vec<OsString> = args.iter().map(Into::into).collect();
        run_wsx_in(&cwd, &contract.fixture.env, &argv, input)
    };
    let plain = wsx(&["doctor"]);
    let err = stderr(&plain);
    assert_eq!(plain.status.code(), Some(exit), "stderr: {err}");
    let out = String::from_utf8(plain.stdout).expect("the verdict is text");
    let output = wsx(&["doctor", "--json"]);
    let json_err = stderr(&output);
    assert_eq!(output.status.code(), Some(exit), "stderr: {json_err}");
    assert_eq!(json_err, format!("{err}{out}"), "stderr with --json");
    (out, err, one_object(&output))
}

/// D-43 (ER-06): `WSX_SKIP=1` turns `wsx pre-push` off, so doctor run with it
/// exits 1 with that one problem, what to do in words and no line to paste.
/// Only the value 1 does either: with any other, the controls, doctor is
/// healthy.
#[test]
fn doctor_reports_a_push_guard_turned_off_by_wsx_skip() {
    let contract = contract("doctor_wsx_skip");
    wsx_ok(&contract, &["install-hooks"]);
    let run = |value: &str, exit: i32| {
        let input = with_var(CaseInput::default(), "WSX_SKIP", value);
        doctor_in(&contract, WORK, &input, exit)
    };
    for value in ["", "0", "2", "true", "01", "1 "] {
        let (out, err, object) = run(value, 0);
        assert_eq!(out, "wsx doctor: healthy, no problems found\n", "{value:?}");
        assert_eq!(err, "", "{value:?}");
        assert_eq!(object["problems"], json!([]), "{value:?}");
    }
    let (out, err, object) = run("1", 1);
    assert_eq!(out, "wsx doctor: 1 problem\n");
    let detail = "WSX_SKIP=1 is set here, so wsx pre-push checks nothing on any push; take \
                  WSX_SKIP out of this environment, where it was set, then run wsx doctor again";
    assert_eq!(err, format!("wsx doctor: {detail}\n"));
    assert_eq!(
        object["problems"],
        json!([{"kind": "guard_bypassed", "detail": detail}])
    );
}

/// D-10, D-17, D-21: with the hooks registered and nothing undeclared, doctor
/// exits 0 with its verdict as the only output and two empty lists. The same
/// repository without the registration, the control, exits 1 with that one
/// problem and its fix. With an undeclared path the one problem is the object
/// `wsx check` writes for it.
#[test]
fn doctor_is_quiet_when_healthy() {
    let healthy = contract("doctor_healthy");
    wsx_ok(&healthy, &["install-hooks"]);
    let (out, err, object) = doctor(&healthy, 0);
    assert_eq!(out, "wsx doctor: healthy, no problems found\n");
    assert_eq!(err, "");
    assert_eq!(object["registration"], json!("exact"));
    assert_eq!(object["problems"], json!([]));
    assert_eq!(object["skipped"], json!([]));

    let (out, err, object) = doctor(&contract("doctor_no_hooks"), 1);
    assert_eq!(out, "wsx doctor: 1 problem\n");
    assert_eq!(
        err,
        "wsx doctor: hook.wsx-pre-commit and hook.wsx-pre-push are not registered; run wsx \
         install-hooks\n"
    );
    assert_eq!(object["registration"], json!("absent"));
    assert_eq!(
        object["problems"],
        json!([{"kind": "hooks_not_installed", "fix": "wsx install-hooks"}])
    );
    assert_eq!(object["skipped"], json!([]));

    let diverged = with_note("doctor_diverged");
    wsx_ok(&diverged, &["install-hooks"]);
    let (out, err, object) = doctor(&diverged, 1);
    assert_eq!(out, "wsx doctor: 1 problem\n");
    assert!(err.contains("notes/todo.md"), "stderr: {err}");
    let check = one_object(&diverged.wsx(&["check", "--json"]));
    assert_eq!(object["problems"], check["problems"]);
    assert_eq!(object["problems"].as_array().map(Vec::len), Some(1));
}

/// The lines `wsx check` prints for a person in `contract` that hold `text`,
/// which must be some, as doctor would begin them.
fn check_lines(contract: &Contract, text: &str) -> Vec<String> {
    let err = stderr(&contract.wsx(&["check"]));
    let lines: Vec<String> = err
        .lines()
        .filter(|line| line.contains(text))
        .map(|line| line.replacen("wsx check: ", "wsx doctor: ", 1))
        .collect();
    assert!(!lines.is_empty(), "check says nothing of {text:?}: {err}");
    lines
}

/// WR-02's notices: where check says that the repository is not configured, or
/// that it did not judge `core.hooksPath`, doctor says the same. Neither is a
/// problem, so exit 0 stands. D-34: the verdict of an unconfigured repository
/// does not say healthy in either output's text; it says that no problems were
/// found and that the repository is not configured, and the object keeps its
/// fields, with `configured` false. Control: configured again, the same
/// repository reads healthy.
#[test]
fn doctor_prints_checks_notices() {
    let contract = contract("doctor_notices");
    wsx_ok(&contract, &["install-hooks"]);
    let configured = one_object(&contract.wsx(&["doctor", "--json"]));
    assert_eq!(configured["configured"], json!(true));
    contract.unset_source_branch();
    let mut notices = check_lines(&contract, "wsx.sourceBranch is not set");
    let unconfigured = "wsx doctor: no problems found; this repository is not configured for wsx\n";
    let (out, err, object) = doctor(&contract, 0);
    assert_eq!(out, unconfigured);
    assert_eq!(err.lines().collect::<Vec<_>>(), notices);
    assert!(!format!("{out}{err}").contains("healthy"), "{out}{err}");
    let mut expected = configured.clone();
    expected["configured"] = json!(false);
    assert_eq!(object, expected, "only configured differs");
    assert_eq!(object["problems"], json!([]));
    assert_eq!(object["skipped"], json!([]));
    let fields: Vec<&String> = object.keys().collect();
    assert!(
        !fields.iter().any(|field| field.contains("health")),
        "{fields:?}"
    );

    contract.git(&["config", "core.hooksPath", "missing/hooks"]);
    notices.extend(check_lines(&contract, "core.hooksPath missing/hooks"));
    let (out, err, _) = doctor(&contract, 0);
    assert_eq!(out, unconfigured);
    assert_eq!(err.lines().collect::<Vec<_>>(), notices);

    contract.set_source_branch("workspace/dev");
    let (out, _, object) = doctor(&contract, 0);
    assert_eq!(out, "wsx doctor: healthy, no problems found\n", "control");
    assert_eq!(object["configured"], json!(true));
}

/// D-36 (#140): with a base remote whose name git would read as an option,
/// neither check's refusal nor doctor's finding prints a command holding the
/// name: the fix is in prose, and doctor's `fix` is null. Control: the same
/// repository with the remote named `upstream` gets its `git fetch`.
#[test]
fn no_suggested_command_names_a_remote_like_an_option() {
    for (remote, command) in [
        ("--upload-pack=x", None),
        ("upstream", Some("git fetch upstream")),
    ] {
        let contract = contract(&format!("option_remote_{}", command.is_some()));
        wsx_ok(&contract, &["install-hooks"]);
        append_common_config(
            &contract,
            &format!("[remote \"{remote}\"]\n\turl = nowhere\n"),
        );
        contract.git(&["config", "--local", "wsx.baseRemote", remote]);
        let output = contract.wsx(&["check", "--json"]);
        let refusal = stderr(&output);
        assert_eq!(output.status.code(), Some(4), "{refusal}");
        let message = one_object(&output)["error"]["message"].clone();
        let (_, err, object) = doctor(&contract, 1);
        let problem = &object["problems"][0];
        assert_eq!(problem["kind"], json!("base_ref_missing"), "{object:?}");
        assert_eq!(problem["remote"], json!(remote));
        assert_eq!(problem["detail"], message);
        assert_eq!(problem["fix"], json!(command));
        for text in [
            refusal.as_str(),
            err.as_str(),
            message.as_str().expect("a message"),
        ] {
            let commands: Vec<&str> = text
                .lines()
                .filter(|line| line.starts_with('\t') || line.starts_with("  git "))
                .collect();
            assert_eq!(commands.is_empty(), command.is_none(), "{text}");
            assert_eq!(text.contains("by hand"), command.is_none(), "{text}");
            let named = commands.iter().any(|line| line.contains(remote));
            assert_eq!(named, command.is_some(), "{remote}: {commands:?}");
            assert_eq!(
                text.contains("git fetch "),
                command.is_some(),
                "{remote}: {text}"
            );
            assert!(text.contains(remote), "the prose names the remote: {text}");
        }
    }
}

/// D-33 (WR-01): with `hook.pre-commit.enabled` or `hook.pre-push.enabled` false
/// in effect, git skips wsx's hook for that event, as the observing `wsx` on
/// git's PATH shows, and doctor exits 1 naming the key, its scope and origin
/// and a fix, in the worktree the commit and the push are made in. The command
/// it prints turns the event on again. Controls: without the key, and with
/// the key true, doctor is healthy and both hooks run. `wsx install-hooks`
/// says nothing of the key and leaves it.
#[test]
fn doctor_reports_a_hook_event_git_turned_off() {
    for (event, key) in [
        ("pre-commit", "hook.pre-commit.enabled"),
        ("pre-push", "hook.pre-push.enabled"),
    ] {
        let mut contract = contract(&format!("doctor_event_off_{event}"));
        contract.side_and_scratch();
        let (_bin, mut log) = contract.put_observing_wsx_on_path();
        contract.install_wsx_hooks();
        let side = |args: &[&str]| {
            contract
                .fixture
                .git_ok(SIDE, args)
                .unwrap_or_else(|err| panic!("{err}"))
        };
        side(&["switch", "--quiet", "-c", "feature/event"]);
        let mut attempts = 0;
        // Commits and pushes a change both guards allow, and returns which of
        // wsx's two hooks git started for it.
        let mut hooks_run = |log: &mut ObservedLog, env: &[(&str, &OsStr)]| -> Vec<&'static str> {
            attempts += 1;
            let path = format!("src/event-{attempts}.txt");
            contract
                .fixture
                .write(SIDE, path.as_bytes(), b"change\n")
                .unwrap();
            side(&["add", "--", &path]);
            let committed = contract.commit_in(SIDE, &["-m", "feat: a change"], env);
            assert_eq!(committed.status.code(), Some(0), "{}", stderr(&committed));
            let pushed = contract.side_push(&[SCRATCH, "feature/event"], env);
            assert_eq!(pushed.status.code(), Some(0), "{}", stderr(&pushed));
            let lines = log.take();
            let ran = |hook: &str| lines.iter().any(|line| line.starts_with(hook));
            ["pre-commit", "pre-push"]
                .into_iter()
                .filter(|hook| ran(&format!("wsx {hook} argc=")))
                .collect()
        };
        let other = if event == "pre-commit" {
            "pre-push"
        } else {
            "pre-commit"
        };
        let plain = CaseInput::default();
        let healthy = |case: &str| {
            let (out, err, object) = doctor_in(&contract, SIDE, &plain, 0);
            assert_eq!(out, "wsx doctor: healthy, no problems found\n", "{case}");
            assert_eq!(err, "", "{case}");
            assert_eq!(object["problems"], json!([]), "{case}");
        };
        // What doctor reports with the event off, from `scope`.
        let reported = |input: &CaseInput, scope: &str, fix: Value| -> String {
            let (out, err, object) = doctor_in(&contract, SIDE, input, 1);
            assert_eq!(out, "wsx doctor: 1 problem\n", "{scope}: {err}");
            assert_eq!(object["registration"], json!("exact"), "{scope}");
            let problem = &object["problems"][0];
            let origin = problem["origin"].as_str().expect("a UTF-8 origin");
            assert_eq!(
                object["problems"],
                json!([{
                    "kind": "hook_event_disabled",
                    "event": event,
                    "key": key,
                    "scope": scope,
                    "origin": origin,
                    "fix": fix,
                }]),
                "{scope}"
            );
            assert_eq!(err.lines().count(), 1, "{scope}: {err}");
            for named in [event, key, &format!("({scope}, {origin})")] {
                assert!(err.contains(named), "{scope}: no {named:?} in {err}");
            }
            if let Some(command) = fix.as_str() {
                assert!(err.contains(command), "{scope}: {err}");
            }
            origin.to_owned()
        };
        let fix = format!("git config --local --replace-all {key} true");

        healthy("control: the key is not set");
        assert_eq!(
            hooks_run(&mut log, &[]),
            ["pre-commit", "pre-push"],
            "control"
        );

        side(&["config", "--local", key, "false"]);
        let origin = reported(&plain, "local", json!(fix));
        assert!(origin.ends_with(".git/config"), "{origin}");
        assert_eq!(hooks_run(&mut log, &[]), [other], "{event} is off");
        let registered = contract.wsx_hook_records();
        let install = contract.wsx(&["install-hooks"]);
        assert_eq!(install.status.code(), Some(0), "{}", stderr(&install));
        let said = format!(
            "{}{}",
            stderr(&install),
            String::from_utf8_lossy(&install.stdout)
        );
        assert!(
            !said.contains(".enabled"),
            "the installer names the key: {said}"
        );
        assert_eq!(side(&["config", "--local", "--get", key]), b"false\n");
        assert_eq!(contract.wsx_hook_records(), registered);

        let pasted = command(
            "sh",
            &contract.fixture.checkout(SIDE),
            &contract.fixture.env,
        )
        .args(["-c", &fix])
        .output()
        .expect("spawn sh");
        assert!(pasted.status.success(), "{}", stderr(&pasted));
        healthy("the printed fix");
        assert_eq!(
            hooks_run(&mut log, &[]),
            ["pre-commit", "pre-push"],
            "fixed"
        );

        // In another scope: the user's global file, which the fix leaves, and
        // one command's environment, which no command can change.
        side(&["config", "--local", "--unset", key]);
        side(&["config", "--global", key, "off"]);
        reported(&plain, "global", json!(fix));
        assert_eq!(hooks_run(&mut log, &[]), [other], "{event} is off globally");
        side(&["config", "--global", "--unset", key]);
        let one_off = [
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", key),
            ("GIT_CONFIG_VALUE_0", "0"),
        ];
        let input = one_off
            .into_iter()
            .fold(CaseInput::default(), |input, (name, value)| {
                with_var(input, name, value)
            });
        let origin = reported(&input, "command", Value::Null);
        assert_eq!(origin, "command line:");
        let one_off = one_off.map(|(name, value)| (name, OsStr::new(value)));
        let ran = hooks_run(&mut log, &one_off);
        assert_eq!(ran, [other], "{event} is off for one command");
        healthy("control: the key is removed");
        assert_eq!(
            hooks_run(&mut log, &[]),
            ["pre-commit", "pre-push"],
            "removed"
        );
    }
}

/// D-37 (W1): in a bare repository a value of `hook.pre-push.enabled` given for
/// one command through git's environment turns the event off for git, as
/// `git hook list` shows there, and doctor exits 1 naming the command scope,
/// with no fix: no command changes another command's environment. Both ways
/// git takes such a value are read. Control: without the variables the same
/// repository has no problem, and git lists the hook as one it runs.
#[test]
fn doctor_reads_a_one_command_event_value_in_a_bare_repository() {
    let contract = contract("doctor_bare_event_off");
    let bare = contract.fixture.root.join("bare.git");
    let work = contract.fixture.checkout(WORK);
    let git = |args: &[&str], input: &CaseInput| {
        let output = command("git", &bare, &contract.fixture.env)
            .args(args)
            .envs(input.env.iter().map(|(key, value)| (key, value)))
            .output()
            .expect("spawn git");
        assert!(output.status.success(), "git {args:?}: {}", stderr(&output));
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let plain = CaseInput::default();
    command("git", &contract.fixture.root, &contract.fixture.env)
        .args(["clone", "--quiet", "--bare"])
        .args([&work, &bare])
        .status()
        .ok()
        .filter(std::process::ExitStatus::success)
        .expect("clone the bare repository");
    git(
        &[
            "update-ref",
            "refs/remotes/origin/develop",
            "refs/heads/develop",
        ],
        &plain,
    );
    let wsx = |args: &[&str], input: &CaseInput| {
        let argv: Vec<OsString> = args.iter().map(Into::into).collect();
        run_wsx_in(&bare, &contract.fixture.env, &argv, input)
    };
    let installed = wsx(&["install-hooks"], &plain);
    assert_eq!(installed.status.code(), Some(0), "{}", stderr(&installed));
    let key = "hook.pre-push.enabled";
    let skipped =
        |input: &CaseInput| git(&["hook", "list", "pre-push"], input).contains("event-disabled\t");

    let control = wsx(&["doctor", "--json"], &plain);
    assert_eq!(control.status.code(), Some(0), "{}", stderr(&control));
    assert_eq!(one_object(&control)["problems"], json!([]), "control");
    assert!(!skipped(&plain), "control: git runs the hook");

    let counted = [
        ("GIT_CONFIG_COUNT", "1".to_owned()),
        ("GIT_CONFIG_KEY_0", key.to_owned()),
        ("GIT_CONFIG_VALUE_0", "false".to_owned()),
    ];
    let parameters = [("GIT_CONFIG_PARAMETERS", format!("'{key}'='false'"))];
    for (case, vars) in [("count", &counted[..]), ("parameters", &parameters[..])] {
        let input = vars
            .iter()
            .fold(CaseInput::default(), |input, (name, value)| {
                with_var(input, name, value)
            });
        assert!(skipped(&input), "{case}: git skips the hook");
        let output = wsx(&["doctor", "--json"], &input);
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{case}: {err}");
        assert_eq!(
            one_object(&output)["problems"],
            json!([{
                "kind": "hook_event_disabled",
                "event": "pre-push",
                "key": key,
                "scope": "command",
                "origin": "command line:",
                "fix": null,
            }]),
            "{case}"
        );
        assert!(err.contains("(command, command line:)"), "{case}: {err}");
        assert!(
            !err.contains("git config"),
            "{case}: no fix is named: {err}"
        );
    }
}

/// WR-03: when the workspace branch has not merged the integration tip, doctor
/// gives check's advice to run `wsx sync` first, before the differences it is
/// about. Following it clears an upstream-only change. Control: once merged,
/// with an undeclared path of the workspace's own, neither gives it.
#[test]
fn doctor_says_to_sync_first_when_the_workspace_is_behind() {
    let mut contract = contract("doctor_behind");
    wsx_ok(&contract, &["install-hooks"]);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"README.md", b"changed upstream\n")?;
            fixture.commit(clone, b"docs: change the readme\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["fetch", "--quiet", "origin"]);
    let advice = check_lines(&contract, "run wsx sync first");
    let (out, err, _) = doctor(&contract, 1);
    assert_eq!(out, "wsx doctor: 1 problem\n");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 2, "stderr: {err}");
    assert_eq!(lines[0], advice[0]);
    assert!(lines[1].contains("README.md"), "stderr: {err}");

    contract.synced();
    doctor(&contract, 0);
    // The hooks would run `wsx` from PATH, where the test has none.
    wsx_ok(&contract, &["install-hooks", "--uninstall"]);
    contract.add_file(b"notes/todo.md");
    let (_, err, _) = doctor(&contract, 1);
    assert!(err.contains("notes/todo.md"), "stderr: {err}");
    assert!(!err.contains("wsx sync"), "stderr: {err}");
}

/// The preset with `wsx.baseRef` naming `release/1`, a branch `origin` has and
/// `work` never fetched.
fn unfetched_base(name: &str) -> Contract {
    let contract = contract(name);
    contract
        .fixture
        .git_ok("remotes/origin.git", ["branch", "release/1", "develop"])
        .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["config", "--local", "wsx.baseRef", "release/1"]);
    contract
}

/// `contract`'s last fetch and the reflog of its integration ref dated 400 days
/// ago, which check then reports as more than a year.
fn age_the_last_fetch(contract: &Contract) {
    let then = std::time::SystemTime::now() - Duration::from_secs(400 * 86_400);
    let seconds = then.duration_since(UNIX_EPOCH).unwrap().as_secs();
    let reflog = contract
        .common_dir()
        .join("logs/refs/remotes/origin/develop");
    let entries = fs::read_to_string(&reflog).expect("the fetch left a reflog");
    let mut aged = String::new();
    for entry in entries.lines() {
        let (who, what) = entry.split_once('\t').expect("a reflog entry");
        let who = who.rsplitn(3, ' ').last().expect("an identity");
        aged.push_str(&format!("{who} {seconds} +0000\t{what}\n"));
    }
    fs::write(&reflog, aged).unwrap();
    fs::File::options()
        .write(true)
        .open(fetch_head(contract))
        .and_then(|file| file.set_modified(then))
        .expect("age FETCH_HEAD");
    let staleness = one_object(&contract.wsx(&["check", "--json"]))["staleness"].clone();
    for age in ["ref_moved_age_seconds", "fetched_age_seconds"] {
        assert!(
            staleness[age]
                .as_i64()
                .is_some_and(|seconds| seconds > 365 * 86_400),
            "{age}: {staleness}"
        );
    }
}

/// D-14, D-16: an integration ref that does not exist here is one problem, with
/// every ref tried and the fetch to run, which doctor does not run itself; what
/// needs that ref is listed as skipped. Controls: check and status still refuse
/// the same repository, and a ref last fetched over a year ago is no problem.
#[test]
fn doctor_reports_a_missing_base_ref() {
    let skipped = |object: &Map<String, Value>| {
        let mut checks = Vec::new();
        for skip in object["skipped"].as_array().expect("skipped is an array") {
            assert_eq!(skip["blocked_by"], json!("base_ref_missing"), "{skip}");
            checks.push(skip["check"].clone());
        }
        checks
    };
    // What check and status refuse the same repository with.
    let refusal = |contract: &Contract, kind: &str| {
        let [check, status] = ["check", "status"].map(|command| {
            let output = contract.wsx(&[command, "--json"]);
            assert_eq!(output.status.code(), Some(4), "{}", stderr(&output));
            let error = one_object(&output)["error"].clone();
            assert_eq!(error["kind"], json!(kind), "{command}");
            error["message"].clone()
        });
        assert_eq!(check, status);
        check
    };

    let named = unfetched_base("doctor_base_named");
    wsx_ok(&named, &["install-hooks"]);
    let refs = named.all_refs();
    let (out, err, object) = doctor(&named, 1);
    assert_eq!(out, "wsx doctor: 1 problem, 2 checks skipped\n");
    assert!(err.contains("refs/remotes/origin/release/1"), "{err}");
    assert!(err.contains("git fetch origin"), "{err}");
    assert_eq!(
        object["problems"],
        json!([{
            "kind": "base_ref_missing",
            "tried": ["refs/remotes/origin/release/1"],
            "remote": "origin",
            "fix": "git fetch origin",
            "detail": refusal(&named, "base_ref_missing"),
        }])
    );
    assert_eq!(skipped(&object), ["divergence", "hook_modes"]);
    assert_eq!(object["registration"], json!("exact"));
    assert_eq!(object["configured"], Value::Null);
    assert_eq!(object["hooks"], Value::Null);
    assert_eq!(named.all_refs(), refs, "doctor moved a ref");

    let chain = contract("doctor_base_chain");
    wsx_ok(&chain, &["install-hooks"]);
    chain.git(&["config", "--local", "--unset", "wsx.baseRef"]);
    chain.git(&["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"]);
    chain.git(&["update-ref", "-d", "refs/remotes/origin/develop"]);
    let (_, _, object) = doctor(&chain, 1);
    assert_eq!(object["problems"].as_array().map(Vec::len), Some(1));
    let problem = &object["problems"][0];
    assert_eq!(
        problem["tried"],
        json!([
            "refs/remotes/origin/develop",
            "refs/remotes/origin/next",
            "refs/remotes/origin/HEAD",
        ])
    );
    assert_eq!(problem["fix"], json!("git fetch origin"));
    assert_eq!(problem["detail"], refusal(&chain, "no_integration_branch"));

    // No remote to fetch from, and no hooks either.
    let local = local_branch("doctor_base_local");
    local.git(&["config", "--local", "--unset", "wsx.baseRef"]);
    local.git(&["branch", "--quiet", "-D", "develop"]);
    let (_, err, object) = doctor(&local, 1);
    let kinds: Vec<&Value> = object["problems"]
        .as_array()
        .expect("problems is an array")
        .iter()
        .map(|problem| &problem["kind"])
        .collect();
    assert_eq!(kinds, ["hooks_not_installed", "base_ref_missing"]);
    let problem = &object["problems"][1];
    assert_eq!(
        problem["tried"],
        json!(["refs/heads/develop", "refs/heads/next"])
    );
    assert_eq!(problem["remote"], Value::Null);
    assert_eq!(problem["fix"], Value::Null);
    assert_eq!(problem["detail"], refusal(&local, "no_integration_branch"));
    let advice = "git config --local wsx.baseRef <branch>";
    assert!(problem["detail"].to_string().contains(advice), "{problem}");
    assert!(err.contains(advice), "{err}");
    assert_eq!(skipped(&object), ["divergence", "hook_modes"]);

    let old = fetched("doctor_base_old");
    wsx_ok(&old, &["install-hooks"]);
    age_the_last_fetch(&old);
    let (_, _, object) = doctor(&old, 0);
    assert_eq!(object["problems"], json!([]));
    assert_eq!(object["skipped"], json!([]));
}

/// Every file under `dir`, git's own included, with its bytes, or its target
/// for a symlink.
fn every_file(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let (path, kind) = (entry.path(), entry.file_type().unwrap());
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_symlink() {
                let target = fs::read_link(&path).unwrap().into_os_string();
                files.insert(path, target.into_vec());
            } else {
                let bytes = fs::read(&path).unwrap();
                files.insert(path, bytes);
            }
        }
    }
    files
}

/// Every file under `dir` is as it was in `before`; a failure names the ones
/// that are not.
fn assert_unchanged(before: &BTreeMap<PathBuf, Vec<u8>>, dir: &Path, case: &str) {
    let now = every_file(dir);
    let paths: BTreeSet<&PathBuf> = before.keys().chain(now.keys()).collect();
    let changed: Vec<&PathBuf> = paths
        .into_iter()
        .filter(|path| before.get(*path) != now.get(*path))
        .collect();
    assert!(changed.is_empty(), "{case}: changed {changed:?}");
}

/// Runs `wsx install-hooks --json` in `checkout` of `contract`'s tree.
fn install_hooks_in(contract: &Contract, checkout: &str) -> Output {
    run_wsx_in(
        &contract.fixture.checkout(checkout),
        &contract.fixture.env,
        &["install-hooks".into(), "--json".into()],
        &CaseInput::default(),
    )
}

/// The commands `text` prints, each on an indented line of its own.
fn printed_steps(text: &str) -> Vec<String> {
    let steps = text.lines().filter_map(|line| line.strip_prefix("  "));
    steps
        .filter(|step| step.starts_with("git ") || step.starts_with("wsx "))
        .map(str::to_owned)
        .collect()
}

/// WR-04: for each kind of hook conflict, the commands doctor prints and those
/// the installer prints, run as they are and in order, all succeed and end with
/// the hooks registered and doctor content. Each case also holds a user's
/// setting beside the records, which stays. Control: removing only the records
/// listed as blocking leaves the rest of a registration, which the installer
/// refuses again.
///
/// D-35: where a step has to be done by hand, only such steps and `wsx doctor`
/// are printed, and the commands come at the next stage, once it is done. At
/// every stage the whole printed block is pasted into a shell before anything
/// is done by hand: a registration git ran before the paste, it runs after it,
/// also where the repository's own file holds only three of the four records
/// and an included file the fourth. The stages followed to their end leave the
/// hooks registered.
#[test]
fn the_printed_steps_resolve_a_hook_conflict() {
    type Edit = (&'static str, &'static str, &'static str);
    let [commit_command, commit_event, push_command, _] = WSX_HOOK_RECORDS.map(|(key, _)| key);
    let four = WSX_HOOK_RECORDS.map(|(key, value)| ("--local", key, value));
    let with = |extra: Edit| [&four[..], &[extra]].concat();
    let off = ("--worktree", "hook.wsx-pre-commit.enabled", "false");
    // What an included file git names by a relative path holds, which only
    // the reader can take out: a key that turns wsx's hook off, or the fourth
    // record of a registration whose other three are the repository's own.
    let turned_off = "[hook \"wsx-pre-commit\"]\n\tenabled = false\n";
    let fourth = "[hook \"wsx-pre-push\"]\n\tevent = pre-push\n";
    let cases: [(&str, Vec<Edit>, bool, Option<&str>); 14] = [
        (
            "by_hand_beside_working",
            four.to_vec(),
            false,
            Some(turned_off),
        ),
        (
            "by_hand_beside_partial",
            four[..2].to_vec(),
            false,
            Some(turned_off),
        ),
        ("by_hand_completes", four[..3].to_vec(), false, Some(fourth)),
        // In `config.worktree`, which git names by a relative path in the main
        // checkout and by its full one in a linked one, beside a registration
        // that works and one that does not.
        ("worktree", with(off), false, None),
        ("worktree_linked", with(off), false, None),
        (
            "worktree_partial",
            [&four[..3], &[off]].concat(),
            false,
            None,
        ),
        (
            "worktree_partial_linked",
            [&four[..3], &[off]].concat(),
            false,
            None,
        ),
        (
            "repeated",
            with(("--local", commit_event, "pre-commit")),
            true,
            None,
        ),
        (
            "foreign",
            with(("--local", commit_command, "other")),
            true,
            None,
        ),
        (
            "extra_key",
            with(("--local", "hook.wsx-pre-push.enabled", "true")),
            false,
            None,
        ),
        ("partial", four[..3].to_vec(), false, None),
        ("one_hook", four[..2].to_vec(), false, None),
        (
            "global",
            with(("--global", push_command, "wsx pre-push")),
            false,
            None,
        ),
        (
            "only_global",
            vec![("--global", push_command, "wsx pre-push")],
            false,
            None,
        ),
    ];
    for (case, edits, refused_again, included) in cases {
        for printer in ["doctor", "install-hooks"] {
            let contract = contract(&format!("hook_steps_{case}_{printer}"));
            contract.git(&["config", "extensions.worktreeConfig", "true"]);
            let mut cwd = contract.fixture.checkout(WORK);
            if case.ends_with("_linked") {
                cwd = contract.worktree_dir("linked");
                contract.add_detached_worktree(&cwd);
            }
            let wsx = |args: &[&str]| {
                let args: Vec<_> = args.iter().map(Into::into).collect();
                run_wsx_in(&cwd, &contract.fixture.env, &args, &CaseInput::default())
            };
            let bin = Path::new(WSX).parent().expect("wsx is in a directory");
            let mut path = bin.as_os_str().to_owned();
            path.push(":");
            path.push(path_of(&contract));
            let run = |step: &str| {
                command("sh", &cwd, &contract.fixture.env)
                    .env("PATH", &path)
                    .args(["-c", step])
                    .output()
                    .expect("spawn sh")
            };
            for (scope, key, value) in &edits {
                contract.git(&["-C", path_text(&cwd), "config", scope, "--add", key, value]);
            }
            contract.git(&["config", "--local", "hook.mine.command", "true"]);
            let more = contract.common_dir().join("more");
            if let Some(text) = included {
                contract.git(&["config", "--local", "include.path", "more"]);
                fs::write(&more, text).expect("write the included file");
            }
            // Whether git would run both of wsx's hooks here.
            let git_runs_both = || {
                ["pre-commit", "pre-push"].into_iter().all(|event| {
                    // git exits 1 when the event has no hook at all.
                    let listed = contract
                        .fixture
                        .git(WORK, ["-C", path_text(&cwd), "hook", "list", event])
                        .unwrap_or_else(|err| panic!("{err}"));
                    let name = format!("wsx-{event}");
                    let mut lines = listed.stdout.split(|byte| *byte == b'\n');
                    lines.any(|line| line == name.as_bytes())
                })
            };
            let config = contract.common_dir().join("config");
            let before = fs::read(&config).expect("read the config");
            if refused_again {
                let object = one_object(&contract.wsx(&["install-hooks", "--json"]));
                for record in object["refusal"]["records"].as_array().expect("records") {
                    let key = record["key"].as_str().expect("a UTF-8 key");
                    contract.git(&["config", "--local", "--unset-all", key]);
                }
                let output = contract.wsx(&["install-hooks"]);
                assert_eq!(output.status.code(), Some(1), "{case}: control");
                fs::write(&config, before).expect("restore the config");
            }

            let mut by_hand = included.is_some();
            let mut stages = 0;
            loop {
                let output = wsx(&[printer]);
                let text = stderr(&output);
                if output.status.code() == Some(0) {
                    break;
                }
                stages += 1;
                assert!(stages <= 2, "{case}: a third stage: {text}");
                assert_eq!(output.status.code(), Some(1), "{case}: {text}");
                let (_, block) = text.split_once("do these in order").expect("the advice");
                let block: Vec<&str> = block
                    .lines()
                    .filter_map(|line| line.strip_prefix("  "))
                    .collect();
                // A record's line holds a raw origin: only commands are indented.
                let indented: Vec<&str> = text
                    .lines()
                    .filter_map(|line| line.strip_prefix("  "))
                    .collect();
                assert_eq!(indented, block, "{case}, {printer}: {text}");
                let steps = printed_steps(&text);
                let ran_before = git_runs_both();
                if by_hand {
                    // Nothing but what to do by hand and to ask doctor again.
                    let sentences: Vec<&str> = text
                        .lines()
                        .filter(|line| line.contains(": by hand, take every "))
                        .collect();
                    assert_eq!(sentences.len(), 1, "{case}: {text}");
                    assert!(sentences[0].starts_with("wsx "), "{case}: {text}");
                    assert!(sentences[0].contains("file:.git/more"), "{case}: {text}");
                    assert_eq!(steps, ["wsx doctor"], "{case}: {block:?}");
                    assert_eq!(block, ["wsx doctor"], "{case}: {block:?}");
                    let records_before = contract.wsx_hook_records();
                    let pasted = run(&block.join("\n"));
                    assert_eq!(pasted.status.code(), Some(1), "{}", stderr(&pasted));
                    assert_eq!(contract.wsx_hook_records(), records_before, "{case}");
                    assert_eq!(git_runs_both(), ran_before, "{case}: {block:?}");
                    assert_eq!(ran_before, case == "by_hand_completes", "{case}");
                    fs::write(&more, "").expect("do the step by hand");
                    by_hand = false;
                    continue;
                }
                if included.is_none() {
                    let kept = !steps.iter().any(|step| step.contains("--local"));
                    let intact = edits.starts_with(&four) && edits[4].0 != "--local";
                    assert_eq!(kept, intact || case == "only_global", "{case}: {steps:?}");
                }
                assert!(steps.len() > 1, "{case}: {printer} prints no steps: {text}");
                assert_eq!(steps.last().map(String::as_str), Some("wsx install-hooks"));
                assert!(
                    !block.iter().any(|line| line.contains("by hand")),
                    "{block:?}"
                );
                let pasted = run(&format!("set -e\n{}", block.join("\n")));
                assert!(
                    pasted.status.success(),
                    "{case}: {block:?}: {}",
                    stderr(&pasted)
                );
                assert!(git_runs_both() || !ran_before, "{case}: {block:?}");
            }
            assert!(stages > 0, "{case}: {printer} found no conflict");
            let output = wsx(&["doctor", "--json"]);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            let object = one_object(&output);
            assert_eq!(object["registration"], json!("exact"), "{case}");
            let mine = contract.git(&["config", "--local", "hook.mine.command"]);
            assert_eq!(mine, b"true\n", "{case}: the user's own hook");
        }
    }
}

/// N1, D-32, D-35, D-38: what the reader has to do by hand is printed as a
/// sentence of its own, outside the block of commands and never as a `#` line,
/// which interactive zsh would run; the block is then only `wsx doctor`: no
/// command that removes a record. A record in a file git names by a relative
/// path is such a step. Pasted with it not done, the block changes no record,
/// whether the repository's own registration is whole or partial. Once it is
/// done, the next run finds nothing left for a whole registration, and prints
/// the removals and the install for a partial one, which end with the hooks
/// registered.
#[test]
fn hook_conflict_steps_by_hand_come_first() {
    let four = WSX_HOOK_RECORDS;
    for (case, own) in [("working", &four[..]), ("partial", &four[..3])] {
        let contract = contract(&format!("hook_by_hand_{case}"));
        for (key, value) in own {
            contract.git(&["config", "--local", key, value]);
        }
        contract.git(&["config", "--local", "include.path", "more"]);
        let more = contract.common_dir().join("more");
        let off = "[hook \"wsx-pre-commit\"]\n\tenabled = false\n";
        fs::write(&more, off).expect("write the included file");
        let registered = || contract.git(&["config", "--local", "--get-regexp", "^hook[.]wsx"]);
        let before = registered();
        let bin = Path::new(WSX).parent().expect("wsx is in a directory");
        let path = format!("{}:{}", bin.display(), path_of(&contract).display());
        let paste = |steps: &[&str]| {
            command(
                "sh",
                &contract.fixture.checkout(WORK),
                &contract.fixture.env,
            )
            .env("PATH", &path)
            .args(["-ec", &steps.join("\n")])
            .output()
            .expect("spawn sh")
        };
        // The indented lines after the advice of what `printer` prints, which
        // must refuse.
        let printed = |printer: &str| -> Vec<String> {
            let output = contract.wsx(&[printer]);
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(1), "{case}: {text}");
            let comment = text.lines().find(|line| line.trim_start().starts_with('#'));
            assert_eq!(comment, None, "{case}, {printer}: zsh runs a # line");
            let (_, steps) = text.split_once("do these in order").expect("the advice");
            let steps = steps.lines().filter_map(|line| line.strip_prefix("  "));
            steps.map(str::to_owned).collect()
        };
        for printer in ["doctor", "install-hooks"] {
            let steps = printed(printer);
            let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
            assert_eq!(steps, ["wsx doctor"], "{case}");
            let text = stderr(&contract.wsx(&[printer]));
            let sentence = format!(
                "wsx {printer}: by hand, take every hook.wsx-pre-commit record out of \
                 file:.git/more (local)\n"
            );
            assert!(text.contains(&sentence), "{case}: {text}");
            let output = paste(&steps);
            assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
            assert_eq!(registered(), before, "{case}, {printer}: the records stay");

            fs::write(&more, "").expect("do the step by hand");
            if case == "working" {
                let output = contract.wsx(&[printer]);
                assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
                assert_eq!(registered(), before, "{printer}: the hooks stay");
            } else {
                let steps = printed(printer);
                let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
                assert!(
                    !steps.iter().any(|step| step.contains("by hand")),
                    "{steps:?}"
                );
                assert!(steps[0].starts_with("git config --local --remove-section "));
                assert_eq!(steps.last(), Some(&"wsx install-hooks"), "{case}");
                if printer == "install-hooks" {
                    let output = paste(&steps);
                    assert!(output.status.success(), "{case}: {}", stderr(&output));
                    let (_, _, object) = doctor(&contract, 0);
                    assert_eq!(object["registration"], json!("exact"), "{case}");
                }
            }
            fs::write(&more, off).expect("write the included file again");
        }
    }
}

/// D-13: doctor names each record that blocks the installer as the installer
/// does in a copy of the repository, and never its value. It reads while
/// `config.lock` is held, which stops the installer (the control), and changes
/// no file of the repository, its remotes or HOME.
#[test]
fn doctor_reports_hook_registration() {
    const MARKER: &str = "FOREIGN-VALUE";
    let keys = WSX_HOOK_RECORDS.map(|(key, _)| key);
    let [commit_command, commit_event, push_command, _] = keys;
    let own = |keys: &[&str], conflict: &str| -> Vec<Value> {
        keys.iter()
            .map(|key| {
                json!({
                    "key": key,
                    "scope": "local",
                    "origin": "file:.git/config",
                    "conflict": conflict,
                })
            })
            .collect()
    };
    let add = |contract: &Contract, scope: &str, key: &str, value: &str| {
        contract.git(&["config", scope, "--add", key, value]);
    };
    let four = |contract: &Contract| {
        for (key, value) in WSX_HOOK_RECORDS {
            add(contract, "--local", key, value);
        }
    };

    let absent = contract("doctor_hooks_absent");
    let partial = contract("doctor_hooks_partial");
    for (key, value) in &WSX_HOOK_RECORDS[..3] {
        add(&partial, "--local", key, value);
    }
    let repeated = contract("doctor_hooks_repeated");
    four(&repeated);
    add(&repeated, "--local", commit_event, "pre-commit");
    let foreign = contract("doctor_hooks_foreign");
    four(&foreign);
    let value = format!("{MARKER} --flag");
    foreign.git(&["config", "--local", commit_command, &value]);
    let global = contract("doctor_hooks_global");
    four(&global);
    add(&global, "--global", push_command, "wsx pre-push");
    let home = global.fixture.root.join("home/.gitconfig");
    let from_global = json!({
        "key": push_command,
        "scope": "global",
        "origin": format!("file:{}", home.display()),
        "conflict": "other_origin",
    });

    for (case, contract, records) in [
        ("absent", absent, Vec::new()),
        ("partial", partial, own(&keys[..3], "partial")),
        ("repeated", repeated, own(&[commit_event], "repeated")),
        ("foreign", foreign, own(&[commit_command], "foreign")),
        ("global", global, vec![from_global]),
    ] {
        let root = contract.fixture.root.clone();
        let before = every_file(&root);
        let (out, err, object) = doctor(&contract, 1);
        assert_unchanged(&before, &root, case);
        assert_eq!(out, "wsx doctor: 1 problem\n", "{case}");
        let (registration, problem) = if records.is_empty() {
            let problem = json!({"kind": "hooks_not_installed", "fix": "wsx install-hooks"});
            ("absent", problem)
        } else {
            let problem = json!({"kind": "hooks_conflict", "records": records});
            ("conflict", problem)
        };
        assert_eq!(object["registration"], json!(registration), "{case}");
        assert_eq!(object["problems"], json!([problem]), "{case}");
        for record in &records {
            let named = record["key"].as_str().expect("a UTF-8 key");
            assert!(err.contains(named), "{case}: {named} not named: {err}");
        }
        let printed = format!("{out}{err}{}", Value::Object(object.clone()));
        assert!(!printed.contains(MARKER), "{case}: {printed}");

        // The installer's own judgement, in a copy it may write to.
        let copied = command("cp", &root, &contract.fixture.env)
            .args(["-a", WORK, "copy"])
            .status()
            .expect("spawn cp");
        assert!(copied.success(), "{case}: cp exited {copied}");
        let installed = one_object(&install_hooks_in(&contract, "copy"));
        if records.is_empty() {
            assert_eq!(installed["outcome"], json!("installed"), "{case}");
        } else {
            assert_eq!(installed["refusal"]["kind"], json!("conflict"), "{case}");
            assert_eq!(
                installed["refusal"]["records"], object["problems"][0]["records"],
                "{case}"
            );
        }

        fs::write(contract.common_dir().join("config.lock"), b"").unwrap();
        let before = every_file(&root);
        let locked = doctor(&contract, 1);
        assert_eq!(locked, (out, err, object), "{case}: under config.lock");
        let refused = one_object(&install_hooks_in(&contract, WORK));
        assert_eq!(refused["refusal"]["kind"], json!("locked"), "{case}");
        assert_unchanged(&before, &root, case);
    }
}

/// D-04, D-11, D-12: with every kind of divergence, doctor's problems are the
/// ones check gives, in its order; status reports the same repository and exits
/// 0 where the two that judge it exit 1. An absolute `core.hooksPath` leaves the
/// hook modes unjudged, which doctor notes as check does and calls no problem.
#[test]
fn doctor_divergence_equals_check() {
    let contract = all_kinds("doctor_divergence");
    wsx_ok(&contract, &["install-hooks"]);
    let judge = || {
        let status = contract.wsx(&["status", "--json"]);
        assert_eq!(status.status.code(), Some(0), "{}", stderr(&status));
        let check = contract.wsx(&["check", "--json"]);
        assert_eq!(check.status.code(), Some(1), "{}", stderr(&check));
        let check = one_object(&check);
        let (_, _, doctor) = doctor(&contract, 1);
        assert_eq!(doctor["problems"], check["problems"], "problems");
        assert_eq!(doctor["hooks"], check["hooks"], "hooks");
        assert_eq!(doctor["skipped"], json!([]), "skipped");
        Value::Object(doctor)
    };
    assert_all_kinds(&judge());

    let absolute = contract.fixture.checkout(WORK).join("scripts/hooks");
    let absolute = absolute.to_str().expect("a UTF-8 scratch path");
    contract.git(&["config", "core.hooksPath", absolute]);
    let object = judge();
    let problems = object["problems"].as_array().expect("an array");
    assert!(!problems.is_empty(), "control: the other kinds are left");
    for problem in problems {
        assert_ne!(problem["kind"], json!("hook_not_executable"));
    }
    assert_eq!(object["hooks"]["path"], json!(absolute));
    assert_eq!(object["hooks"]["checked"], json!(false));
    let reason = object["hooks"]["reason"].as_str().expect("a reason");
    assert!(!reason.is_empty());
}

/// D-15: an error that stops the model for any other reason than a missing
/// integration ref ends doctor as it ends check, with the same exit code and
/// kind, even in a repository doctor has a finding for.
#[test]
fn doctor_keeps_every_other_error() {
    let invalid = {
        let mut contract = contract("doctor_keeps_invalid");
        contract
            .fixture
            .write(WORK, b".wsx.conf", b"sideways notes\n")
            .unwrap();
        contract
            .fixture
            .commit(WORK, b"chore(ws): break the manifest\n")
            .unwrap();
        contract
    };
    let repeated = contract("doctor_keeps_repeated");
    repeated.git(&["config", "--local", "--add", "wsx.baseRef", "next"]);
    for (contract, checkout, exit, kind) in [
        (
            two_candidates("doctor_keeps_candidates"),
            WORK,
            3,
            "workspace_candidates",
        ),
        (
            bad_base_remote("doctor_keeps_remote"),
            WORK,
            4,
            "no_such_remote",
        ),
        (invalid, WORK, 4, "manifest_invalid"),
        (repeated, WORK, 4, "key_repeated"),
        // The scratch root, which holds the repositories and is in none.
        (contract("doctor_keeps_outside"), ".", 3, "not_a_repo"),
    ] {
        for name in ["check", "doctor"] {
            let output = run_wsx_in(
                &contract.fixture.checkout(checkout),
                &contract.fixture.env,
                &[name.into(), "--json".into()],
                &CaseInput::default(),
            );
            let err = stderr(&output);
            assert_eq!(output.status.code(), Some(exit), "{name}, {kind}: {err}");
            let object = one_object(&output);
            assert_eq!(failure(&object)["kind"], json!(kind), "{name}: {err}");
        }
    }
}

/// T-13-01: a push remote whose name holds an escape sequence reaches the
/// terminal quoted, and the JSON object as its own bytes.
#[test]
fn status_quotes_control_bytes_in_a_remote_name() {
    let contract = contract("status_control_bytes");
    let name = "fork\u{1b}[31m";
    let url = contract.fixture.root.join("remotes/origin.git");
    let url = url.to_str().expect("a UTF-8 scratch path");
    contract.git(&["config", "--local", &format!("remote.{name}.url"), url]);
    contract.git(&["config", "--local", "wsx.pushRemote", name]);
    let output = contract.wsx(&["status"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert!(!output.stdout.contains(&0x1b), "a raw ESC on stdout");
    let text = String::from_utf8(output.stdout).expect("the report is text");
    assert!(
        text.contains("push remote: \"fork\\033[31m\""),
        "stdout: {text}"
    );
    let output = contract.wsx(&["status", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(one_object(&output)["push_remote"], json!(name));
}

/// T-13-14: an escape sequence in a worktree's path or in the source a cut
/// record holds reaches the terminal quoted, and the JSON object as its own
/// bytes.
#[test]
fn status_quotes_control_bytes_in_a_path_and_a_source() {
    let contract = contract("status_control_bytes_cuts");
    let dir = contract.worktree_dir("red\u{1b}[31m");
    contract.add_detached_worktree(&dir);
    let tip = contract.tip("refs/heads/workspace/dev");
    let record =
        format!("wsx-cut 1\nsource \"red\\033[31m\"\nsource-tip {tip}\npr-tip {tip}\nbase {tip}\n");
    write_cut_record(&contract.fixture, CUT_RECORD, record.as_bytes())
        .unwrap_or_else(|err| panic!("{err}"));
    let output = contract.wsx(&["status"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert!(!output.stdout.contains(&0x1b), "a raw ESC on stdout");
    let text = String::from_utf8(output.stdout).expect("the report is text");
    assert!(
        text.contains("/red\\033[31m\": no branch\n"),
        "stdout: {text}"
    );
    assert!(
        text.contains("  \"red\\033[31m\" (branch gone): cut to feature/topic-pr"),
        "stdout: {text}"
    );
    let (object, _) = status_ok(&contract);
    assert_eq!(object["worktrees"][1]["path"], json!(dir.to_str()));
    assert_eq!(object["cuts"][0]["source"], json!("red\u{1b}[31m"));
}

/// The git children wsx itself spawns for `wsx <command> --json`, one
/// `<GIT_NO_REPLACE_OBJECTS> <GIT_NO_LAZY_FETCH>\t<argv>` line each, `unset`
/// for a variable that is not there. git's own nested calls inherit a marker
/// and are not recorded. The run must exit with `exit`.
fn git_children(contract: &Contract, command: &str, exit: i32) -> Vec<String> {
    let bin = contract.fixture.root.join("recording-bin");
    let log = contract.fixture.root.join("children.log");
    let _ = fs::remove_file(&log);
    write_script(
        &bin.join("git"),
        &format!(
            "#!/bin/sh\nif [ -z \"${{RECORDED_CHILD-}}\" ]; then\n\
             printf '%s %s\\t%s\\n' \"${{GIT_NO_REPLACE_OBJECTS-unset}}\" \
             \"${{GIT_NO_LAZY_FETCH-unset}}\" \"$*\" >> {log}\nfi\n\
             RECORDED_CHILD=1\nexport RECORDED_CHILD\nexec {git} \"$@\"\n",
            log = sh_quote(&log),
            git = sh_quote(Path::new(&system_git(&contract.fixture.env))),
        ),
    );
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(path_of(contract));
    let input = with_var(CaseInput::default(), "PATH", path);
    let output = contract.wsx_with(command, &input, true);
    assert_eq!(output.status.code(), Some(exit), "{}", stderr(&output));
    let children = fs::read_to_string(&log).expect("read the children's log");
    children.lines().map(str::to_owned).collect()
}

/// T-13-02: every git child status spawns has replace refs off, so a replace
/// ref written while it runs changes nothing it reads. The log shows the
/// ahead/behind count among the children.
#[test]
fn status_git_children_run_with_replace_refs_off() {
    let children = git_children(&contract("status_replace_refs_off"), "status", 0);
    assert!(
        children
            .iter()
            .any(|line| line.contains("rev-list --left-right --count")),
        "no count among the children: {children:?}"
    );
    let replacing: Vec<&String> = children
        .iter()
        .filter(|line| !line.starts_with("1 "))
        .collect();
    assert!(replacing.is_empty(), "replace refs on in: {replacing:?}");
}

/// D-29: every git child of status and doctor has lazy fetching off, whether
/// or not it reads an object today.
#[test]
fn status_and_doctor_git_children_have_lazy_fetching_off() {
    let contract = contract("lazy_fetch_off");
    for (command, exit) in [("status", 0), ("doctor", 1)] {
        let children = git_children(&contract, command, exit);
        let fetching: Vec<&String> = children
            .iter()
            .filter(|line| !line.contains(" 1\t"))
            .collect();
        assert!(!children.is_empty(), "{command} ran no git child");
        assert!(fetching.is_empty(), "{command} may fetch in: {fetching:?}");
    }
}

/// D-02, D-23: status and doctor resolve the model once. Only a resolve reads
/// wsx's settings and, by a `cat-file` with that argv alone, the tips' objects,
/// so each of those two children runs once. (A lookup of a path that is not
/// there reads trees with replace refs off by an option as well.) The branch `wsx new` made has status judge a branch as well.
#[test]
fn status_and_doctor_resolve_the_model_once() {
    let contract = contract("one_resolve");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    for (command, exit) in [("status", 0), ("doctor", 1)] {
        let children = git_children(&contract, command, exit);
        for read in [
            r"--get-regexp ^(wsx|remote)\.",
            "\t--no-lazy-fetch cat-file --batch=",
        ] {
            let count = children.iter().filter(|line| line.contains(read)).count();
            assert_eq!(count, 1, "{command}: {read} in {children:?}");
        }
    }
}

/// One `--json` run for the one-object test: its fixture, its input, the
/// exit code it stands for and, for a failure, its error kind.
struct JsonCase {
    contract: Contract,
    input: CaseInput,
    exit: i32,
    kind: Option<&'static str>,
    /// A further check on the object, run by the schema test.
    also: Option<fn(&Value)>,
}

impl JsonCase {
    /// A case with no input (`wsx <name> --json` alone).
    fn new(contract: Contract, exit: i32) -> JsonCase {
        JsonCase {
            contract,
            input: CaseInput::default(),
            exit,
            kind: None,
            also: None,
        }
    }
}

/// The whole of `output`'s stdout as one JSON object and one newline, or
/// why it is not.
fn try_one_object(output: &Output) -> Result<Map<String, Value>, String> {
    let shown = output.stdout.escape_ascii().to_string();
    let newlines = output.stdout.iter().filter(|byte| **byte == b'\n').count();
    if !output.stdout.ends_with(b"\n") || newlines != 1 {
        return Err(format!(
            "stdout is not one line ending in a newline: {shown}"
        ));
    }
    match serde_json::from_slice::<Value>(&output.stdout) {
        Ok(Value::Object(object)) => Ok(object),
        Ok(other) => Err(format!("stdout is JSON but not an object: {other}")),
        Err(err) => Err(format!("stdout is not one JSON value ({err}): {shown}")),
    }
}

/// Runs `case` for `spec` with `--json` and returns the first check it
/// fails: the exit code, one object, the envelope, `error` present exactly for
/// exit 2 to 6 with the process's exit code, and the case's error kind.
fn json_case_failure(spec: &CommandSpec, case: &JsonCase) -> Option<String> {
    let output = case.contract.wsx_with(spec.name, &case.input, true);
    let Some(code) = output.status.code() else {
        return Some("wsx was killed by a signal".to_owned());
    };
    if code != case.exit {
        return Some(format!(
            "expected exit {}, got {code}; stderr: {}",
            case.exit,
            stderr(&output)
        ));
    }
    let object = match try_one_object(&output) {
        Ok(object) => object,
        Err(reason) => return Some(reason),
    };
    if object.get("command") != Some(&json!(spec.name))
        || object.get("schema_version") != Some(&json!(spec.schema_version))
    {
        return Some(format!("a wrong envelope: {}", Value::Object(object)));
    }
    let error = object.get("error");
    if code < 2 {
        return error.map(|error| format!("exit {code} carries error {error}"));
    }
    let Some(error) = error else {
        return Some(format!("exit {code} carries no error"));
    };
    if error.get("exit_code") != Some(&json!(code)) {
        return Some(format!("error.exit_code is not {code}: {error}"));
    }
    match (case.kind, error.get("kind").and_then(Value::as_str)) {
        (Some(expected), Some(got)) if expected != got => {
            Some(format!("expected kind {expected}, got {got}"))
        }
        (Some(expected), None) => Some(format!("expected kind {expected}, got none")),
        _ => None,
    }
}

/// A named pre-push case of the two exhaustive tests.
type NamedCase = (&'static str, JsonCase);

/// The pre-push cases of 06-01, for `name` prefixes: a pass, problems,
/// usage, not configured and skipped.
fn pre_push_cases(prefix: &str) -> Vec<NamedCase> {
    let passes = contract(&format!("{prefix}_pre_push_passes"));
    let pass_input = passes.pre_push_input("refs/heads/develop", "refs/heads/feature/clean");
    let problems = contract(&format!("{prefix}_pre_push_problems"));
    let problems_input =
        problems.pre_push_input("refs/heads/workspace/dev", "refs/heads/feature/leak");
    let not_configured = contract(&format!("{prefix}_pre_push_not_configured"));
    not_configured.unset_source_branch();
    let not_configured_input =
        not_configured.pre_push_input("refs/heads/develop", "refs/heads/feature/clean");
    let skipped = contract(&format!("{prefix}_pre_push_skipped"));
    let skipped_input = skip_input(&skipped, "1");
    vec![
        (
            "passes",
            JsonCase {
                input: pass_input,
                ..JsonCase::new(passes, 0)
            },
        ),
        (
            "problems",
            JsonCase {
                input: problems_input,
                ..JsonCase::new(problems, 1)
            },
        ),
        (
            "usage",
            JsonCase {
                kind: Some("usage"),
                ..JsonCase::new(contract(&format!("{prefix}_pre_push_usage")), 2)
            },
        ),
        (
            "not_configured",
            JsonCase {
                input: not_configured_input,
                also: Some(outcome_is_not_configured),
                ..JsonCase::new(not_configured, 0)
            },
        ),
        (
            "skipped",
            JsonCase {
                input: skipped_input,
                ..JsonCase::new(skipped, 0)
            },
        ),
    ]
}

/// The sync cases of 07-03, for `name` prefixes: a merge, up to date,
/// refused (the workspace branch checked out nowhere), refused (a tracked
/// change in the workspace worktree), refused (a cherry-pick in progress
/// there), a merge conflict aborted in another worktree and one left in
/// wsx's own, an untracked file in the merge's way, a merge a hook refused
/// to commit (left in wsx's own worktree), a merge leaving a checked-out
/// local integration branch stale, refused while another sync holds the
/// lock, grafted and shallow (refused, exit 5), usage, not configured
/// (two workspace candidates) and no base remote.
fn sync_cases(prefix: &str) -> Vec<NamedCase> {
    let mut merged = contract(&format!("{prefix}_sync_merged"));
    advance_develop(&mut merged.fixture).unwrap_or_else(|err| panic!("{err}"));
    let refused = contract(&format!("{prefix}_sync_refused"));
    refused.git(&["checkout", "--quiet", "--detach"]);
    let mut recorded = contract(&format!("{prefix}_sync_recorded_merge"));
    advanced_after_sync(&mut recorded.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut rewritten = contract(&format!("{prefix}_sync_rewritten"));
    rewritten_after_sync(&mut rewritten.fixture).unwrap_or_else(|err| panic!("{err}"));
    let dirty = contract(&format!("{prefix}_sync_refused_dirty"));
    dirty
        .fixture
        .write(WORK, b"src/a.txt", b"changed\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let mut picking = contract(&format!("{prefix}_sync_refused_in_progress"));
    cherry_pick_conflict(&mut picking.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut held_elsewhere = contract(&format!("{prefix}_sync_conflict_aborted"));
    conflict_held_elsewhere(&mut held_elsewhere.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut left = contract(&format!("{prefix}_sync_conflict_left"));
    conflicting_develop(&mut left.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut untracked = contract(&format!("{prefix}_sync_untracked_in_the_way"));
    untracked_in_the_way(&mut untracked.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut not_committed = contract(&format!("{prefix}_sync_not_committed"));
    hook_refuses_merge(&mut not_committed.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut stale = contract(&format!("{prefix}_sync_stale_checked_out"));
    develop_checkout_then_advance(&mut stale.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut in_progress = contract(&format!("{prefix}_sync_in_progress"));
    advance_develop(&mut in_progress.fixture).unwrap_or_else(|err| panic!("{err}"));
    let grafted = contract(&format!("{prefix}_sync_grafted"));
    let grafted_input = with_var(CaseInput::default(), "GIT_GRAFT_FILE", graft_file(&grafted));
    vec![
        (
            "merged",
            JsonCase {
                also: Some(sync_merged_fast_forwarded),
                ..JsonCase::new(merged, 0)
            },
        ),
        (
            "recorded_merge",
            JsonCase {
                also: Some(sync_merged_after_a_recorded_sync),
                ..JsonCase::new(recorded, 0)
            },
        ),
        (
            "rewritten",
            JsonCase {
                also: Some(sync_refused_rewritten),
                ..JsonCase::new(rewritten, 1)
            },
        ),
        (
            "refused_dirty",
            JsonCase {
                also: Some(sync_refused_dirty),
                ..JsonCase::new(dirty, 1)
            },
        ),
        (
            "refused_in_progress",
            JsonCase {
                also: Some(sync_refused_in_progress),
                ..JsonCase::new(picking, 1)
            },
        ),
        (
            "conflict_aborted",
            JsonCase {
                also: Some(sync_conflict_aborted),
                ..JsonCase::new(held_elsewhere, 1)
            },
        ),
        (
            "conflict_left",
            JsonCase {
                also: Some(sync_conflict_left),
                ..JsonCase::new(left, 1)
            },
        ),
        (
            "untracked_in_the_way",
            JsonCase {
                also: Some(sync_untracked_in_the_way),
                ..JsonCase::new(untracked, 1)
            },
        ),
        (
            "not_committed",
            JsonCase {
                also: Some(sync_not_committed),
                ..JsonCase::new(not_committed, 1)
            },
        ),
        (
            "stale_checked_out",
            JsonCase {
                also: Some(sync_merged_with_a_stale_develop),
                ..JsonCase::new(stale, 0)
            },
        ),
        (
            "sync_in_progress",
            JsonCase {
                input: CaseInput {
                    hold_sync_lock: true,
                    ..CaseInput::default()
                },
                also: Some(sync_refused_while_locked),
                ..JsonCase::new(in_progress, 1)
            },
        ),
        (
            "grafted",
            JsonCase {
                input: grafted_input,
                kind: Some("grafts_present"),
                ..JsonCase::new(grafted, 5)
            },
        ),
        (
            "shallow",
            JsonCase {
                kind: Some("shallow_repository"),
                ..JsonCase::new(shallow(&format!("{prefix}_sync_shallow")), 5)
            },
        ),
        (
            "up_to_date",
            JsonCase {
                also: Some(sync_up_to_date),
                ..JsonCase::new(contract(&format!("{prefix}_sync_up_to_date")), 0)
            },
        ),
        (
            "refused",
            JsonCase {
                also: Some(sync_refused_not_checked_out),
                ..JsonCase::new(refused, 1)
            },
        ),
        (
            "usage",
            JsonCase {
                input: CaseInput {
                    args: vec!["extra".into()],
                    ..CaseInput::default()
                },
                kind: Some("usage"),
                ..JsonCase::new(contract(&format!("{prefix}_sync_usage")), 2)
            },
        ),
        (
            "not_configured",
            JsonCase {
                kind: Some("workspace_candidates"),
                ..JsonCase::new(two_candidates(&format!("{prefix}_sync_not_configured")), 3)
            },
        ),
        (
            "local_branch",
            JsonCase {
                also: Some(sync_without_a_base_remote),
                ..JsonCase::new(local_branch(&format!("{prefix}_sync_local_branch")), 0)
            },
        ),
    ]
}

/// `object` is up to date, with no merge commit.
fn sync_up_to_date(object: &Value) {
    assert_eq!(object["outcome"], json!("up_to_date"), "outcome");
    assert_eq!(object["merge_commit"], Value::Null, "merge_commit");
}

/// `object` refuses because no worktree has the workspace branch checked
/// out, and names `git switch` as the fix.
fn sync_refused_not_checked_out(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["worktree"], Value::Null, "worktree");
    assert_eq!(object["refusal"]["kind"], json!("not_checked_out"), "kind");
    assert_eq!(
        object["refusal"]["fix"],
        json!("git switch workspace/dev"),
        "fix"
    );
}

/// `object` ran with no base remote: nothing fetched, no local
/// integration branch reported.
fn sync_without_a_base_remote(object: &Value) {
    assert_eq!(object["base_remote"], Value::Null, "base_remote");
    assert_eq!(object["local_integration"], json!([]), "local_integration");
}

/// `object` is a first merge (no earlier record) with a merge commit, after
/// local `develop` was fast-forwarded.
fn sync_merged_fast_forwarded(object: &Value) {
    assert_eq!(object["outcome"], json!("merged"), "outcome");
    assert_eq!(object["previous_record"], Value::Null, "previous_record");
    let commit = object["merge_commit"].as_str().unwrap_or_default();
    assert!(
        commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "merge_commit is not a hex id: {}",
        object["merge_commit"]
    );
    assert_eq!(
        object["local_integration"][0]["status"],
        json!("fast_forwarded"),
        "local_integration"
    );
}

#[test]
fn sync_refuses_a_missing_worktree_that_holds_the_workspace_branch() {
    let mut contract = contract("sync_missing_workspace_holder");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["switch", "--detach"]);
    let held = contract.fixture.root.join("workspace-holder");
    let path = held.to_str().expect("a UTF-8 scratch path");
    contract.git(&["worktree", "add", path, "workspace/dev"]);
    let listed = contract.git(&["worktree", "list", "--porcelain", "-z"]);
    assert!(
        listed
            .split(|byte| *byte == 0)
            .any(|field| field == b"branch refs/heads/workspace/dev"),
        "the workspace branch has no holder"
    );
    fs::remove_dir_all(&held).unwrap_or_else(|err| panic!("remove {}: {err}", held.display()));

    let output = contract.wsx(&["sync", "--json"]);
    assert_eq!(output.status.code(), Some(5), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let error = failure(&object);
    assert_eq!(error["kind"], json!("stale_worktree"), "kind");
    let message = error["message"].as_str().expect("message is a string");
    assert!(message.contains(path), "message: {message}");
}

/// One intact and one directory-less detached registration under the cut directory.
fn leftover_cut_worktrees(contract: &Contract) -> [PathBuf; 2] {
    let common = contract.git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    let common = common
        .strip_suffix(b"\n")
        .expect("git-common-dir ends in a newline");
    let common = Path::new(OsStr::from_bytes(common));
    assert!(common.starts_with(contract.fixture.checkout(WORK)));
    let cut = common.join("wsx/cut");
    fs::create_dir_all(&cut).unwrap_or_else(|err| panic!("create {}: {err}", cut.display()));
    let left = cut.join("left");
    let missing = cut.join("missing");
    contract.git(&[
        "worktree",
        "add",
        "--detach",
        left.to_str().expect("a UTF-8 scratch path"),
        "origin/develop",
    ]);
    contract.git(&[
        "worktree",
        "add",
        "--detach",
        missing.to_str().expect("a UTF-8 scratch path"),
        "origin/develop",
    ]);
    fs::remove_dir_all(&missing)
        .unwrap_or_else(|err| panic!("remove {}: {err}", missing.display()));
    [left, missing]
}

fn assert_cut_leftovers_retained(contract: &Contract, leftovers: &[PathBuf; 2]) {
    let listed = contract.git(&["worktree", "list", "--porcelain", "-z"]);
    for path in leftovers {
        assert!(
            listed
                .split(|byte| *byte == 0)
                .any(|field| field.strip_prefix(b"worktree ") == Some(path.as_os_str().as_bytes())),
            "missing worktree registration for {}",
            path.display()
        );
    }
    assert!(leftovers[0].is_dir(), "the intact directory was removed");
    assert!(
        !leftovers[1].exists(),
        "the missing directory was recreated"
    );
}

/// Compare the successful command with its otherwise identical baseline.
fn cut_leftover_output(baseline: &Output, actual: &Output) -> Map<String, Value> {
    assert_eq!(
        baseline.status.code(),
        Some(0),
        "baseline: {}",
        stderr(baseline)
    );
    assert_eq!(
        actual.status.code(),
        baseline.status.code(),
        "leftovers changed the exit code: {}",
        actual.stdout.escape_ascii()
    );
    for kind in [b"stale_worktree".as_slice(), b"checked_out_twice"] {
        assert!(
            !holds(&actual.stdout, kind),
            "unexpected worktree refusal: {}",
            actual.stdout.escape_ascii()
        );
    }
    one_object(actual)
}

#[test]
fn sync_ignores_leftover_cut_worktrees() {
    let mut baseline = contract("sync_without_cut_leftovers");
    let mut with_leftovers = contract("sync_with_cut_leftovers");
    for fixture in [&mut baseline.fixture, &mut with_leftovers.fixture] {
        advance_develop(fixture).unwrap_or_else(|err| panic!("{err}"));
    }
    let leftovers = leftover_cut_worktrees(&with_leftovers);

    let baseline = baseline.wsx(&["sync", "--json"]);
    let actual = with_leftovers.wsx(&["sync", "--json"]);
    let actual = cut_leftover_output(&baseline, &actual);
    assert_eq!(actual["outcome"], json!("merged"));
    assert_eq!(actual["outcome"], one_object(&baseline)["outcome"]);
    assert_cut_leftovers_retained(&with_leftovers, &leftovers);
}

#[test]
fn check_ignores_leftover_cut_worktrees() {
    let baseline = contract("check_without_cut_leftovers");
    let with_leftovers = contract("check_with_cut_leftovers");
    let leftovers = leftover_cut_worktrees(&with_leftovers);

    let baseline = baseline.wsx(&["check", "--json"]);
    let actual = with_leftovers.wsx(&["check", "--json"]);
    let actual = cut_leftover_output(&baseline, &actual);
    let baseline = one_object(&baseline);
    assert_eq!(actual["workspace"], baseline["workspace"]);
    assert_eq!(actual["problems"], baseline["problems"]);
    assert_cut_leftovers_retained(&with_leftovers, &leftovers);

    let args = [OsString::from("origin"), with_leftovers.origin_url()];
    let pre_push = pre_push_run(&with_leftovers, &args, b"", true);
    assert_eq!(
        pre_push.status.code(),
        Some(0),
        "stderr: {}",
        stderr(&pre_push)
    );
    assert_cut_leftovers_retained(&with_leftovers, &leftovers);
}

#[test]
fn new_ignores_leftover_cut_worktrees() {
    let baseline = contract("new_without_cut_leftovers");
    let with_leftovers = contract("new_with_cut_leftovers");
    let leftovers = leftover_cut_worktrees(&with_leftovers);

    let baseline = baseline.wsx(&["new", "--json", NEW_BRANCH]);
    let actual = with_leftovers.wsx(&["new", "--json", NEW_BRANCH]);
    let actual = cut_leftover_output(&baseline, &actual);
    assert_eq!(actual["outcome"], json!("created"));
    assert_eq!(actual["outcome"], one_object(&baseline)["outcome"]);
    assert_cut_leftovers_retained(&with_leftovers, &leftovers);
}

/// `object` is a merge that left local `develop` stale, checked out in
/// `.worktrees/develop`.
fn sync_merged_with_a_stale_develop(object: &Value) {
    assert_eq!(object["outcome"], json!("merged"), "outcome");
    let local = &object["local_integration"][0];
    assert_eq!(local["status"], json!("stale_checked_out"), "status");
    let worktree = local["worktree"].as_str().unwrap_or_default();
    assert!(
        worktree.ends_with("/.worktrees/develop"),
        "local_integration[0].worktree: {}",
        local["worktree"]
    );
}

/// `object` is a merge after a recorded sync: `previous_record` is that
/// record's hex id.
fn sync_merged_after_a_recorded_sync(object: &Value) {
    assert_eq!(object["outcome"], json!("merged"), "outcome");
    let record = object["previous_record"].as_str().unwrap_or_default();
    assert!(
        record.len() == 40 && record.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "previous_record is not a hex id: {}",
        object["previous_record"]
    );
}

/// `object` refuses a rewritten integration branch and prints the record's
/// override.
fn sync_refused_rewritten(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(
        object["refusal"]["kind"],
        json!("integration_rewritten"),
        "kind"
    );
    let fix = object["refusal"]["fix"].as_str().unwrap_or_default();
    assert!(
        fix.starts_with("git update-ref refs/wsx/synced/workspace/dev "),
        "fix: {}",
        object["refusal"]["fix"]
    );
}

/// `object` refuses because another sync holds the lock, and names the
/// lock file in the case's repository.
fn sync_refused_while_locked(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("sync_in_progress"), "kind");
    let paths = object["refusal"]["paths"].as_array();
    assert_eq!(
        paths.map(Vec::len),
        Some(1),
        "paths: {}",
        object["refusal"]["paths"]
    );
    let lock = object["refusal"]["paths"][0].as_str().unwrap_or_default();
    assert!(lock.ends_with("/wsx/sync.lock"), "paths[0]: {lock}");
}

/// `object` refuses a workspace worktree with one uncommitted change and
/// lists it.
fn sync_refused_dirty(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(
        object["refusal"]["paths"].as_array().map(Vec::len),
        Some(1),
        "paths: {}",
        object["refusal"]["paths"]
    );
}

/// `object` refuses a workspace worktree in the middle of a cherry-pick,
/// with no paths, and names `git cherry-pick --continue`.
fn sync_refused_in_progress(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(object["refusal"]["paths"], json!([]), "paths");
    let message = object["refusal"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("git cherry-pick --continue"),
        "message: {}",
        object["refusal"]["message"]
    );
}

/// `object` refuses a merge conflict in another worktree: aborted there,
/// one path, and a `cd` into that worktree as the fix.
fn sync_conflict_aborted(object: &Value) {
    assert!(object.get("error").is_none(), "an error key: {object}");
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("merge_conflict"), "kind");
    assert_eq!(object["refusal"]["aborted"], json!(true), "aborted");
    assert_eq!(
        object["refusal"]["paths"].as_array().map(Vec::len),
        Some(1),
        "paths: {}",
        object["refusal"]["paths"]
    );
    let fix = object["refusal"]["fix"].as_str().unwrap_or_default();
    assert!(fix.starts_with("cd "), "fix: {}", object["refusal"]["fix"]);
}

/// `object` refuses a merge conflict left in wsx's own worktree: not
/// aborted, one path.
fn sync_conflict_left(object: &Value) {
    assert!(object.get("error").is_none(), "an error key: {object}");
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("merge_conflict"), "kind");
    assert_eq!(object["refusal"]["aborted"], json!(false), "aborted");
    assert_eq!(
        object["refusal"]["paths"].as_array().map(Vec::len),
        Some(1),
        "paths: {}",
        object["refusal"]["paths"]
    );
}

/// `object` refuses a merge git refused because it would overwrite an
/// untracked file: one path.
fn sync_untracked_in_the_way(object: &Value) {
    assert!(object.get("error").is_none(), "an error key: {object}");
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(
        object["refusal"]["kind"],
        json!("untracked_would_be_overwritten"),
        "kind"
    );
    assert_eq!(
        object["refusal"]["paths"].as_array().map(Vec::len),
        Some(1),
        "paths: {}",
        object["refusal"]["paths"]
    );
}

/// `object` refuses a merge a hook stopped before its commit in wsx's own
/// worktree: left in place, no paths, git's words in the message.
fn sync_not_committed(object: &Value) {
    assert!(object.get("error").is_none(), "an error key: {object}");
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(
        object["refusal"]["kind"],
        json!("merge_not_committed"),
        "kind"
    );
    assert_eq!(object["refusal"]["aborted"], json!(false), "aborted");
    assert_eq!(object["refusal"]["paths"], json!([]), "paths");
    let message = object["refusal"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("refused by hook"),
        "message: {}",
        object["refusal"]["message"]
    );
}

/// Forty `digit`s: an object id of SHA-1 length.
fn forty(digit: char) -> String {
    digit.to_string().repeat(40)
}

/// `input` with `key=value` also set on the child.
fn with_var(mut input: CaseInput, key: &str, value: impl Into<OsString>) -> CaseInput {
    input.env.push((key.into(), value.into()));
    input
}

/// `input` with its stdin replaced by `line`.
fn with_line(input: CaseInput, line: String) -> CaseInput {
    CaseInput {
        stdin: line.into_bytes(),
        ..input
    }
}

/// The input of `wsx pre-push origin <url>` for one stdin line deleting
/// `refs/heads/feature/leak` on the remote, where it was `old_ref`'s tip.
fn delete_input(contract: &Contract, old_ref: &str) -> CaseInput {
    let old = contract.tip(old_ref);
    let zero = forty('0');
    with_line(
        contract.pre_push_input("refs/heads/develop", "refs/heads/feature/clean"),
        format!("(delete) {zero} refs/heads/feature/leak {old}\n"),
    )
}

/// A checked line, `develop`'s tip to the new ref `refs/heads/feature/clean`.
fn clean_input(contract: &Contract) -> CaseInput {
    contract.pre_push_input("refs/heads/develop", "refs/heads/feature/clean")
}

/// The preset with a graft file the test writes in its scenario root, which
/// `GIT_GRAFT_FILE` names on the child: the input pushes a checked ref.
fn grafted(name: &str) -> (Contract, CaseInput) {
    let contract = contract(name);
    let grafts = graft_file(&contract);
    let input = with_var(clean_input(&contract), "GIT_GRAFT_FILE", grafts);
    (contract, input)
}

/// Writes a graft file naming `develop`'s tip in `contract`'s scenario root
/// and returns its path, for `GIT_GRAFT_FILE` on the child.
fn graft_file(contract: &Contract) -> PathBuf {
    let grafts = contract.fixture.root.join("grafts");
    let develop = contract.tip("refs/heads/develop");
    fs::write(&grafts, format!("{develop}\n")).expect("write the graft file");
    grafts
}

/// The preset made shallow: `work`'s shallow file names `develop`'s tip,
/// and git then answers `--is-shallow-repository` true.
fn shallow(name: &str) -> Contract {
    let contract = contract(name);
    let path = contract.git(&["rev-parse", "--git-path", "shallow"]);
    let relative = String::from_utf8(path).expect("rev-parse prints a path");
    let file = contract.fixture.checkout(WORK).join(relative.trim_end());
    let develop = contract.tip("refs/heads/develop");
    fs::write(&file, format!("{develop}\n")).expect("write the shallow file");
    assert_eq!(
        contract.git(&["rev-parse", "--is-shallow-repository"]),
        b"true\n",
        "git does not see the repository as shallow"
    );
    contract
}

/// The preset with `origin` renamed `mine`, `wsx.pushRemote` `mine` and
/// `wsx.baseRemote` unset, as `guard::no_base_remote_refuses` builds it; the
/// input pushes a checked ref to `mine` at its URL.
fn no_base_remote(name: &str) -> (Contract, CaseInput) {
    let contract = contract(name);
    contract.git(&["remote", "rename", "origin", "mine"]);
    contract.git(&["config", "--local", "wsx.pushRemote", "mine"]);
    contract.git(&["config", "--local", "--unset", "wsx.baseRemote"]);
    let mut url = contract.git(&["remote", "get-url", "mine"]);
    assert_eq!(url.pop(), Some(b'\n'), "get-url ends in a newline");
    let tip = contract.tip("refs/heads/develop");
    let zero = forty('0');
    let input = CaseInput {
        args: vec!["mine".into(), OsString::from_vec(url)],
        stdin: format!("refs/heads/develop {tip} refs/heads/feature/clean {zero}\n").into_bytes(),
        ..CaseInput::default()
    };
    (contract, input)
}

/// The fork layout with `refs/remotes/upstream/develop` deleted in `work`,
/// as `guard::missing_base_ref_refuses` builds it.
fn base_ref_lost(name: &str) -> Contract {
    let contract = contract_with(
        name,
        RepoConfig::devflow().with_remotes("upstream", "origin"),
    );
    contract.git(&["update-ref", "-d", "refs/remotes/upstream/develop"]);
    let probe = contract
        .fixture
        .git(
            WORK,
            [
                "rev-parse",
                "--verify",
                "--quiet",
                "refs/remotes/upstream/develop",
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        probe.status.code(),
        Some(1),
        "upstream/develop still resolves"
    );
    contract
}

/// `object`'s outcome is `not_configured`.
fn outcome_is_not_configured(object: &Value) {
    assert_eq!(object["outcome"], json!("not_configured"), "{object}");
}

/// `object` is a checked push whose one ref is a delete.
fn one_ref_deleted(object: &Value) {
    assert_eq!(object["outcome"], json!("checked"), "{object}");
    assert_eq!(object["refs"][0]["status"], json!("deleted"), "{object}");
    assert_eq!(object["refs"].as_array().map(Vec::len), Some(1), "{object}");
}

/// `object` is a checked push whose one ref is the exempt workspace branch.
fn one_ref_workspace(object: &Value) {
    assert_eq!(object["outcome"], json!("checked"), "{object}");
    assert_eq!(object["refs"][0]["status"], json!("workspace"), "{object}");
    assert_eq!(object["refs"].as_array().map(Vec::len), Some(1), "{object}");
}

/// `object` is a delete with no integration branch resolved.
fn deleted_without_integration(object: &Value) {
    one_ref_deleted(object);
    assert_eq!(object["integration"], Value::Null, "{object}");
}

/// A failure case of `kind` and `exit` on `contract` with `input`.
fn failing(contract: Contract, input: CaseInput, exit: i32, kind: &'static str) -> JsonCase {
    JsonCase {
        input,
        kind: Some(kind),
        ..JsonCase::new(contract, exit)
    }
}

/// D-01: every further outcome pre-push produces, for `name` prefixes: the
/// passes that check nothing and every fail-closed refusal.
fn pre_push_edge_cases(prefix: &str) -> Vec<NamedCase> {
    let name = |case: &str| format!("{prefix}_pre_push_{case}");
    let discover = contract(&name("discover_not_configured"));
    discover.unset_source_branch();
    let discover_input = with_var(clean_input(&discover), "GIT_NAMESPACE", "wsx-test");
    let deleted = contract(&name("deleted"));
    let deleted_input = delete_input(&deleted, "refs/heads/develop");
    let workspace = contract(&name("workspace"));
    let workspace_input =
        workspace.pre_push_input("refs/heads/workspace/dev", "refs/heads/workspace/dev");
    let bad_base = bad_base_remote(&name("bad_base_remote"));
    let bad_base_input = clean_input(&bad_base);
    let namespace = contract(&name("refs_namespace"));
    let namespace_input = with_var(clean_input(&namespace), "GIT_NAMESPACE", "wsx-test");
    let garbage = contract(&name("push_input_invalid"));
    let garbage_input = with_line(clean_input(&garbage), "garbage\n".to_owned());
    let missing_old = contract(&name("remote_object_missing"));
    let develop = missing_old.tip("refs/heads/develop");
    let missing_old_input = with_line(
        clean_input(&missing_old),
        format!(
            "refs/heads/develop {develop} refs/heads/feature/clean {}\n",
            forty('a')
        ),
    );
    let tree = contract(&name("pushed_not_a_commit"));
    let tree_id = tree.tip("refs/heads/develop^{tree}");
    let tree_input = with_line(
        clean_input(&tree),
        format!(
            "refs/heads/develop {tree_id} refs/heads/feature/clean {}\n",
            forty('0')
        ),
    );
    let (grafts, grafts_input) = grafted(&name("grafts_present"));
    let shallow = shallow(&name("shallow_repository"));
    let shallow_input = clean_input(&shallow);
    let (no_base, no_base_input) = no_base_remote(&name("no_base_remote"));
    let lost = base_ref_lost(&name("deleted_without_integration"));
    let lost_input = delete_input(&lost, "refs/heads/workspace/dev");
    vec![
        (
            "discover_not_configured",
            JsonCase {
                input: discover_input,
                also: Some(outcome_is_not_configured),
                ..JsonCase::new(discover, 0)
            },
        ),
        (
            "deleted",
            JsonCase {
                input: deleted_input,
                also: Some(one_ref_deleted),
                ..JsonCase::new(deleted, 0)
            },
        ),
        (
            "workspace",
            JsonCase {
                input: workspace_input,
                also: Some(one_ref_workspace),
                ..JsonCase::new(workspace, 0)
            },
        ),
        (
            "bad_base_remote",
            failing(bad_base, bad_base_input, 4, "no_such_remote"),
        ),
        (
            "refs_namespace",
            failing(namespace, namespace_input, 5, "refs_namespace"),
        ),
        (
            "push_input_invalid",
            failing(garbage, garbage_input, 6, "push_input_invalid"),
        ),
        (
            "remote_object_missing",
            failing(missing_old, missing_old_input, 6, "remote_object_missing"),
        ),
        (
            "pushed_not_a_commit",
            failing(tree, tree_input, 6, "pushed_not_a_commit"),
        ),
        (
            "grafts_present",
            failing(grafts, grafts_input, 5, "grafts_present"),
        ),
        (
            "shallow_repository",
            failing(shallow, shallow_input, 5, "shallow_repository"),
        ),
        (
            "no_base_remote",
            failing(no_base, no_base_input, 4, "no_base_remote"),
        ),
        (
            "deleted_without_integration",
            JsonCase {
                input: lost_input,
                also: Some(deleted_without_integration),
                ..JsonCase::new(lost, 0)
            },
        ),
    ]
}

/// Every pre-push case of the two exhaustive tests, for `name` prefixes.
fn all_pre_push_cases(prefix: &str) -> Vec<NamedCase> {
    let mut cases = pre_push_cases(prefix);
    cases.extend(pre_push_edge_cases(prefix));
    cases
}

/// The input of a push of the workspace tip to `refs/heads/feature/leak`,
/// which the guard refuses, with `WSX_SKIP` set to `value` on the child.
fn skip_input(contract: &Contract, value: &str) -> CaseInput {
    CaseInput {
        env: vec![("WSX_SKIP".into(), value.into())],
        ..contract.pre_push_input("refs/heads/workspace/dev", "refs/heads/feature/leak")
    }
}

/// Every command's success and failure cases print one object naming the
/// command and its schema version; a failure (exit 2 to 6) carries `error`
/// with the process's exit code and the case's kind, a run that found
/// problems (exit 1) none. Each case's exit code is asserted, so a case
/// that loses its input fails here instead of passing as another outcome.
/// The match on `CommandId` is exhaustive, so a new command needs cases here
/// to compile.
#[test]
fn every_command_prints_one_json_object() {
    for spec in COMMANDS {
        let cases: Vec<JsonCase> = match spec.id {
            CommandId::Check => vec![
                JsonCase::new(contract("every_check_passes"), 0),
                JsonCase::new(with_note("every_check_problems"), 1),
                JsonCase {
                    kind: Some("workspace_candidates"),
                    ..JsonCase::new(two_candidates("every_check_failure"), 3)
                },
            ],
            CommandId::PrePush => all_pre_push_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Sync => sync_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::New => new_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Update => update_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Land => land_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Rm => rm_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Cut => cut_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::PreCommit => pre_commit_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::InstallHooks => install_hooks_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Init => init_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Status => status_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::Doctor => doctor_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
        };
        for (index, case) in cases.iter().enumerate() {
            assert_eq!(
                json_case_failure(spec, case),
                None,
                "{} case {index}",
                spec.name
            );
        }
    }
}

/// The problems case with its stdin cleared is judged a failure: an empty
/// stdin is zero updates, exit 0, so the case's expected exit 1 catches it.
#[test]
fn a_pre_push_case_without_its_stdin_fails() {
    let mut cases = pre_push_cases("lost_stdin");
    let (_, mut problems) = cases.remove(1);
    assert_eq!(problems.exit, 1, "the problems case");
    problems.input.stdin.clear();
    let failure = json_case_failure(pre_push_spec(), &problems).expect("a failure");
    assert!(failure.contains("expected exit 1, got 0"), "{failure}");
}

/// A failure case with the right exit code and the wrong kind is judged a
/// failure; with its own kind (control) it passes.
#[test]
fn a_json_case_with_a_wrong_kind_fails() {
    let wrong = JsonCase {
        kind: Some("push_input_invalid"),
        ..JsonCase::new(contract("wrong_kind"), 2)
    };
    let failure = json_case_failure(pre_push_spec(), &wrong).expect("a failure");
    assert!(
        failure.contains("expected kind push_input_invalid, got usage"),
        "{failure}"
    );
    let right = JsonCase {
        kind: Some("usage"),
        ..JsonCase::new(contract("right_kind"), 2)
    };
    assert_eq!(json_case_failure(pre_push_spec(), &right), None);
}

/// The staleness object of a run whose stdout is one object.
fn staleness_object(output: &Output) -> Map<String, Value> {
    match one_object(output).get("staleness") {
        Some(Value::Object(staleness)) => staleness.clone(),
        other => panic!("staleness is not an object: {other:?}"),
    }
}

/// `git reflog exists refs/remotes/origin/develop`'s exit code in `work`.
fn reflog_exists(contract: &Contract) -> Option<i32> {
    contract
        .fixture
        .git(WORK, ["reflog", "exists", "refs/remotes/origin/develop"])
        .unwrap_or_else(|err| panic!("{err}"))
        .status
        .code()
}

/// The `FETCH_HEAD` path git names for `work`.
fn fetch_head(contract: &Contract) -> std::path::PathBuf {
    let path = contract.git(&["rev-parse", "--git-path", "FETCH_HEAD"]);
    contract
        .fixture
        .checkout(WORK)
        .join(OsStr::from_bytes(path.trim_ascii_end()))
}

/// The preset whose `work` fetched a moved `origin/develop`.
fn fetched(name: &str) -> Contract {
    let mut contract = contract(name);
    fetch_moved_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract
}

/// `work` is the only worktree `git worktree list --porcelain` lists.
fn assert_only_work(contract: &Contract) {
    let list = String::from_utf8(contract.git(&["worktree", "list", "--porcelain"]))
        .expect("worktree list prints text");
    let worktrees = list
        .lines()
        .filter(|line| line.starts_with("worktree "))
        .count();
    assert_eq!(worktrees, 1, "worktrees: {list}");
}

/// A fresh clone: git keeps no reflog for `origin/develop` and `work` has no
/// `FETCH_HEAD`, so both times are null with their reasons.
#[test]
fn check_json_staleness_after_a_clone() {
    let contract = contract("staleness_after_a_clone");
    assert_eq!(
        reflog_exists(&contract),
        Some(1),
        "reflog exists after a clone"
    );
    assert_only_work(&contract);
    assert!(!fetch_head(&contract).exists(), "FETCH_HEAD after a clone");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(
        Value::Object(staleness_object(&output)),
        json!({
            "applies": true,
            "reason": null,
            "ref_moved_at": null,
            "ref_moved_age_seconds": null,
            "ref_moved_reason": "no reflog for refs/remotes/origin/develop",
            "fetched_at": null,
            "fetched_age_seconds": null,
            "fetched_reason": "no FETCH_HEAD",
        })
    );
}

/// After a fetch that moved `origin/develop`: `ref_moved_at` is the time git
/// prints for the newest reflog entry, `fetched_at` the mtime of the only
/// worktree's `FETCH_HEAD`, and both ages are 0 or more.
#[test]
fn check_json_staleness_after_a_fetch() {
    let contract = fetched("staleness_after_a_fetch");
    assert_eq!(
        reflog_exists(&contract),
        Some(0),
        "reflog exists after a fetch"
    );
    let selector = String::from_utf8(contract.git(&[
        "reflog",
        "show",
        "-n1",
        "--date=unix",
        "--format=%gd",
        "refs/remotes/origin/develop",
    ]))
    .expect("reflog prints text");
    let moved: i64 = selector
        .trim_end()
        .rsplit_once("@{")
        .and_then(|(_, time)| time.strip_suffix('}'))
        .and_then(|time| time.parse().ok())
        .unwrap_or_else(|| panic!("no unix time in {selector:?}"));
    assert_only_work(&contract);
    let modified = fs::metadata(fetch_head(&contract))
        .and_then(|meta| meta.modified())
        .expect("FETCH_HEAD's mtime");
    let fetched = i64::try_from(
        modified
            .duration_since(UNIX_EPOCH)
            .expect("an mtime after the epoch")
            .as_secs(),
    )
    .expect("seconds fit i64");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert!(!one_object(&output).contains_key("error"), "no error key");
    let staleness = staleness_object(&output);
    assert_eq!(staleness["applies"], json!(true), "applies");
    assert_eq!(staleness["ref_moved_at"], json!(moved), "ref_moved_at");
    assert_eq!(staleness["fetched_at"], json!(fetched), "fetched_at");
    for age in ["ref_moved_age_seconds", "fetched_age_seconds"] {
        assert!(
            staleness[age].as_i64().is_some_and(|seconds| seconds >= 0),
            "{age}: {}",
            staleness[age]
        );
    }
    assert_eq!(
        staleness["ref_moved_reason"],
        Value::Null,
        "ref_moved_reason"
    );
    assert_eq!(staleness["fetched_reason"], Value::Null, "fetched_reason");
}

/// The preset with no remote, and no `wsx.baseRemote` or `wsx.pushRemote`
/// naming one, so the integration ref is the local `develop` (phase 4 D-07).
fn local_branch(name: &str) -> Contract {
    let contract = contract(name);
    contract.tip("refs/heads/develop");
    contract.git(&["remote", "remove", "origin"]);
    contract.git(&["config", "--local", "--unset", "wsx.baseRemote"]);
    contract.git(&["config", "--local", "--unset", "wsx.pushRemote"]);
    contract
}

/// No remote, and no `wsx.baseRemote` or `wsx.pushRemote` naming one, so
/// the integration ref is the preset's local `develop` (phase 4 D-07):
/// staleness does not apply and no time is read.
#[test]
fn check_json_staleness_does_not_apply_to_a_local_branch() {
    let contract = local_branch("staleness_local_branch");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(
        object["integration"]["ref"],
        json!("refs/heads/develop"),
        "integration ref"
    );
    assert_eq!(
        Value::Object(staleness_object(&output)),
        json!({
            "applies": false,
            "reason": "refs/heads/develop is a local branch; it is not fetched",
            "ref_moved_at": null,
            "ref_moved_age_seconds": null,
            "ref_moved_reason": null,
            "fetched_at": null,
            "fetched_age_seconds": null,
            "fetched_reason": null,
        })
    );
}

/// The remote unreachable after a fetch that moved `origin/develop`: exit 0,
/// and both times and ages are integers with no reason (D-13).
#[test]
fn check_json_staleness_with_the_remote_unreachable() {
    let mut contract = fetched("staleness_remote_unreachable");
    lose_origin(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let staleness = staleness_object(&output);
    assert_eq!(staleness["applies"], json!(true), "applies");
    for key in [
        "ref_moved_at",
        "ref_moved_age_seconds",
        "fetched_at",
        "fetched_age_seconds",
    ] {
        assert!(staleness[key].is_i64(), "{key}: {}", staleness[key]);
    }
    assert_eq!(
        staleness["ref_moved_reason"],
        Value::Null,
        "ref_moved_reason"
    );
    assert_eq!(staleness["fetched_reason"], Value::Null, "fetched_reason");
}

/// A `FETCH_HEAD` that cannot be stat'ed (a regular file at
/// `<common>/worktrees/stray`) makes `fetched_at` null with its reason and
/// leaves the exit code and `ref_moved_at` as they were (D-13); the same
/// repository without the stray file is the control.
#[test]
fn check_json_staleness_read_failure_keeps_the_exit_code() {
    let contract = fetched("staleness_read_failure");
    let control = contract.wsx(&["check", "--json"]);
    assert_eq!(
        control.status.code(),
        Some(0),
        "stderr: {}",
        stderr(&control)
    );
    let before = staleness_object(&control);
    assert!(
        before["fetched_at"].is_i64(),
        "control fetched_at: {}",
        before["fetched_at"]
    );
    let common = contract.git(&["rev-parse", "--git-common-dir"]);
    let worktrees = contract
        .fixture
        .checkout(WORK)
        .join(OsStr::from_bytes(common.trim_ascii_end()))
        .join("worktrees");
    fs::create_dir_all(&worktrees).expect("create <common>/worktrees");
    fs::write(
        worktrees.join("stray"),
        b"not a worktree
",
    )
    .expect("write the stray file");
    let stat = fs::metadata(worktrees.join("stray").join("FETCH_HEAD"));
    assert!(
        stat.as_ref()
            .is_err_and(|err| err.kind() != std::io::ErrorKind::NotFound),
        "stat of stray/FETCH_HEAD: {stat:?}"
    );
    contract.git(&["worktree", "list", "--porcelain"]);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let staleness = staleness_object(&output);
    assert_eq!(staleness["fetched_at"], Value::Null, "fetched_at");
    assert_eq!(
        staleness["fetched_age_seconds"],
        Value::Null,
        "fetched_age_seconds"
    );
    assert!(
        staleness["fetched_reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("FETCH_HEAD could not be read: ")),
        "fetched_reason: {}",
        staleness["fetched_reason"]
    );
    assert!(
        staleness["ref_moved_at"].is_i64(),
        "ref_moved_at: {}",
        staleness["ref_moved_at"]
    );
    assert_eq!(
        staleness["ref_moved_reason"],
        Value::Null,
        "ref_moved_reason"
    );
}

/// The schema files, as committed.
const SCHEMA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/json");

/// The schema file of version `version` of command `name`.
fn schema_file(name: &str, version: u32) -> String {
    format!("{name}.v{version}.schema.json")
}

/// The validator for `spec`'s committed schema at its current version.
fn validator(spec: &CommandSpec) -> jsonschema::Validator {
    let path = Path::new(SCHEMA_DIR).join(schema_file(spec.name, spec.schema_version));
    let bytes = fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let schema: Value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|err| panic!("{} is not JSON: {err}", path.display()));
    jsonschema::validator_for(&schema)
        .unwrap_or_else(|err| panic!("{} is not a valid schema: {err}", path.display()))
}

/// Every error `validator` finds in `instance`, each after the location
/// it names.
fn schema_errors(validator: &jsonschema::Validator, instance: &Value) -> Vec<String> {
    validator
        .iter_errors(instance)
        .map(|err| format!("at {:?}: {err}", err.instance_path().as_str()))
        .collect()
}

/// The seven problem kinds, by their JSON names.
const PROBLEM_KINDS: [&str; 7] = [
    "undeclared_added",
    "undeclared_modified",
    "undeclared_deleted",
    "stale_only",
    "stale_modified",
    "redundant_builtin",
    "hook_not_executable",
];

/// One fixture with every problem kind: `origin/develop` gains
/// `src/b.txt` and `shared/x.md`, which `work` fetches and merges, with
/// `only shared` and `modified src/b.txt` declared (stale); `only
/// .worktrees/x` (redundant); an undeclared `0xFF.md`, an edited
/// `README.md` and a deleted `src/a.txt`; and `scripts/hooks/pre-push`
/// committed 100644 under `core.hooksPath scripts/hooks`, with `only
/// scripts` declared.
fn all_kinds(name: &str) -> Contract {
    let config = RepoConfig::devflow()
        .with_manifest_entry(ManifestKind::Only, b"shared")
        .with_manifest_entry(ManifestKind::Modified, b"src/b.txt")
        .with_manifest_entry(ManifestKind::Only, b".worktrees/x")
        .with_manifest_entry(ManifestKind::Only, b"scripts");
    let mut contract = contract_with(name, config);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, scratch| {
            fixture.write(scratch, b"src/b.txt", b"b\n")?;
            fixture.write(scratch, b"shared/x.md", b"x\n")?;
            fixture.commit(scratch, b"feat: add two shared files\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["fetch", "--quiet", "origin"]);
    contract
        .fixture
        .git_tick(
            WORK,
            ["merge", "--quiet", "--no-ff", "--no-edit", "origin/develop"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    contract.add_file(b"\xff.md");
    let hook = b"scripts/hooks/pre-push";
    for (path, content) in [
        (&b"README.md"[..], &b"# Fixture, edited\n"[..]),
        (hook, b"#!/bin/sh\nexit 0\n"),
    ] {
        contract
            .fixture
            .write(WORK, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let full = contract
        .fixture
        .checkout(WORK)
        .join("scripts/hooks/pre-push");
    fs::set_permissions(&full, fs::Permissions::from_mode(0o644))
        .unwrap_or_else(|err| panic!("chmod {}: {err}", full.display()));
    contract
        .fixture
        .remove(WORK, b"src/a.txt")
        .unwrap_or_else(|err| panic!("{err}"));
    contract
        .fixture
        .commit(WORK, b"chore(ws): edit, delete and add a hook\n")
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        contract.git(&[
            "ls-tree",
            "--format=%(objectmode)",
            "HEAD",
            "--",
            "scripts/hooks/pre-push"
        ]),
        b"100644\n"
    );
    contract.git(&["config", "core.hooksPath", "scripts/hooks"]);
    contract
}

/// The preset with `wsx.baseRemote` naming a remote that does not exist.
fn bad_base_remote(name: &str) -> Contract {
    let contract = contract(name);
    contract.git(&["config", "--local", "wsx.baseRemote", "nowhere"]);
    contract
}

/// `object`'s problems hold every kind at least once and its hooks object
/// says the hooks were checked.
fn assert_all_kinds(object: &Value) {
    let kinds: Vec<&Value> = object["problems"]
        .as_array()
        .expect("problems is an array")
        .iter()
        .map(|problem| &problem["kind"])
        .collect();
    for kind in PROBLEM_KINDS {
        assert!(kinds.contains(&&json!(kind)), "no {kind} in {kinds:?}");
    }
    assert_eq!(object["hooks"]["checked"], json!(true), "hooks.checked");
}

/// One `--json` run for the schema test: its fixture, the arguments after
/// `<name> --json`, its input, the exit code it stands for and any further
/// check.
struct SchemaCase {
    name: &'static str,
    contract: Contract,
    extra: &'static [&'static str],
    input: CaseInput,
    exit: i32,
    also: Option<fn(&Value)>,
}

impl SchemaCase {
    fn new(name: &'static str, contract: Contract, exit: i32) -> SchemaCase {
        SchemaCase {
            name,
            contract,
            extra: &[],
            input: CaseInput::default(),
            exit,
            also: None,
        }
    }
}

/// The schema test's case of a pre-push one-object case.
fn schema_case(name: &'static str, case: JsonCase) -> SchemaCase {
    SchemaCase {
        input: case.input,
        also: case.also,
        ..SchemaCase::new(name, case.contract, case.exit)
    }
}

/// D-10a: every command's success and failure cases each print one object
/// that validates against the command's schema at its current version. For
/// check: exit 0, exit 1 with every problem kind, exit 2, 3 and 4, and the
/// local-branch staleness form; for pre-push: the one-object test's cases.
/// The match on `CommandId` is exhaustive, so a new command needs cases here
/// to compile.
#[test]
fn every_command_output_matches_its_schema() {
    for spec in COMMANDS {
        let cases = match spec.id {
            CommandId::Check => vec![
                SchemaCase::new("passes", contract("schema_passes"), 0),
                SchemaCase {
                    also: Some(assert_all_kinds),
                    ..SchemaCase::new("all_kinds", all_kinds("schema_all_kinds"), 1)
                },
                SchemaCase {
                    extra: &["--bogus"],
                    ..SchemaCase::new("usage", contract("schema_usage"), 2)
                },
                SchemaCase::new("candidates", two_candidates("schema_candidates"), 3),
                SchemaCase::new(
                    "bad_base_remote",
                    bad_base_remote("schema_bad_base_remote"),
                    4,
                ),
                SchemaCase::new("local_branch", local_branch("schema_local_branch"), 0),
            ],
            CommandId::PrePush => all_pre_push_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Sync => sync_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::New => new_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Update => update_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Land => land_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Rm => rm_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Cut => cut_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::PreCommit => pre_commit_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::InstallHooks => install_hooks_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Init => init_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Status => status_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::Doctor => doctor_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
        };
        let validator = validator(spec);
        for case in &cases {
            let mut argv: Vec<OsString> = vec![spec.name.into(), "--json".into()];
            argv.extend(case.extra.iter().map(OsString::from));
            argv.extend(case.input.args.iter().cloned());
            let output = case.contract.run_wsx(&argv, &case.input);
            assert_eq!(
                output.status.code(),
                Some(case.exit),
                "{} {}: stderr: {}",
                spec.name,
                case.name,
                stderr(&output)
            );
            let object = Value::Object(one_object(&output));
            let errors = schema_errors(&validator, &object);
            assert!(
                errors.is_empty(),
                "{} {}: {object} fails {}:\n{}",
                spec.name,
                case.name,
                schema_file(spec.name, spec.schema_version),
                errors.join("\n")
            );
            if let Some(also) = case.also {
                also(&object);
            }
        }
    }
}

/// The directory of the user documents.
const DOCS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs");

/// The kinds init.v1 lists in `$defs.<def>.properties.kind.enum`.
fn init_kind_enum(schema: &Value, def: &str) -> Vec<String> {
    schema["$defs"][def]["properties"]["kind"]["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("init.v1 has a {def} kind enum"))
        .iter()
        .map(|kind| kind.as_str().expect("a string kind").to_owned())
        .collect()
}

/// What docs/init.md, given as `doc`, gets wrong against init.v1's refusal
/// kinds `refusals` and invalid-declaration kinds `invalid`, and whether
/// docs/legacy-wsx.md exists (`legacy`). Its Refusals section holds two
/// tables, headed by `refusal.kind` and `invalid.kind`: every kind of each
/// enum needs a row in its table, every row's kind must be in that table's
/// enum, and the legacy checklist the existing_manifest_invalid refusal
/// points to must exist (D-16, D-27).
fn init_doc_gaps(doc: &str, refusals: &[String], invalid: &[String], legacy: bool) -> Vec<String> {
    let mut gaps = Vec::new();
    let Some((_, section)) = doc.split_once("\n## Refusals\n") else {
        gaps.push("docs/init.md has no ## Refusals section".to_owned());
        return gaps;
    };
    let section = section
        .split_once("\n## ")
        .map_or(section, |(body, _)| body);
    let mut table: Option<(&str, &[String])> = None;
    let mut rows: Vec<(&str, &str)> = Vec::new();
    for line in section.lines() {
        let Some((kind, _)) = line
            .strip_prefix("| `")
            .and_then(|rest| rest.split_once('`'))
        else {
            continue;
        };
        match kind {
            "refusal.kind" => table = Some(("refusal.kind", refusals)),
            "invalid.kind" => table = Some(("invalid.kind", invalid)),
            _ => match table {
                Some((name, kinds)) => {
                    if !kinds.iter().any(|known| known == kind) {
                        gaps.push(format!(
                            "docs/init.md's {name} table names `{kind}`, which init.v1 does not"
                        ));
                    }
                    rows.push((name, kind));
                }
                None => gaps.push(format!(
                    "docs/init.md's Refusals section names `{kind}` outside both tables"
                )),
            },
        }
    }
    for (name, kinds) in [("refusal.kind", refusals), ("invalid.kind", invalid)] {
        for kind in kinds {
            if !rows.contains(&(name, kind.as_str())) {
                gaps.push(format!(
                    "docs/init.md's {name} table has no row for `{kind}`"
                ));
            }
        }
    }
    if !legacy {
        gaps.push("docs/legacy-wsx.md is missing".to_owned());
    }
    gaps
}

/// D-16, D-27: docs/init.md's Refusals tables name every refusal and
/// invalid-declaration kind of init.v1 and no other, and docs/legacy-wsx.md
/// exists. Controls on copies of the text: each row removed in turn is
/// reported by its kind, a row naming a kind init.v1 lacks is reported, and
/// a missing legacy checklist is reported.
#[test]
fn init_doc_names_every_refusal_kind() {
    let schema: Value = serde_json::from_slice(
        &fs::read(format!("{SCHEMA_DIR}/init.v1.schema.json")).expect("read init.v1"),
    )
    .expect("init.v1 is JSON");
    let refusals = init_kind_enum(&schema, "refusal");
    let invalid = init_kind_enum(&schema, "invalid");
    assert!(!refusals.is_empty() && !invalid.is_empty());
    let doc = fs::read_to_string(format!("{DOCS_DIR}/init.md")).expect("read docs/init.md");
    let legacy = Path::new(DOCS_DIR).join("legacy-wsx.md").is_file();
    assert_eq!(
        init_doc_gaps(&doc, &refusals, &invalid, legacy),
        Vec::<String>::new()
    );

    for kind in refusals.iter().chain(&invalid) {
        let prefix = format!("| `{kind}` |");
        let row = doc
            .lines()
            .find(|line| line.starts_with(&prefix))
            .unwrap_or_else(|| panic!("a row for {kind}"));
        let without = doc.replacen(&format!("{row}\n"), "", 1);
        let gaps = init_doc_gaps(&without, &refusals, &invalid, true);
        assert!(
            gaps.iter()
                .any(|gap| gap.contains(&format!("`{kind}`")) && gap.contains("no row")),
            "{kind} removed: {gaps:?}"
        );
    }
    let first = format!("| `{}` |", refusals[0]);
    let extra = doc.replacen(&first, &format!("| `not_a_kind` | x | y |\n{first}"), 1);
    let gaps = init_doc_gaps(&extra, &refusals, &invalid, true);
    assert!(
        gaps.iter().any(|gap| gap.contains("`not_a_kind`")),
        "an unknown kind: {gaps:?}"
    );
    let gaps = init_doc_gaps(&doc, &refusals, &invalid, false);
    assert_eq!(gaps, ["docs/legacy-wsx.md is missing"]);
}

/// Every reason status.v1 can give for a branch it did not judge.
const NOT_JUDGED_REASONS: [&str; 7] = [
    "no_branch",
    "unborn",
    "unrecorded",
    "shallow_history",
    "timed_out",
    "missing_objects",
    "worktree_unreadable",
];

/// Every landed state status.v1 can give.
const LANDED_STATES: [&str; 6] = [
    "no_changes",
    "content",
    "squash",
    "commits",
    "merge",
    "not_landed",
];

/// Every check doctor.v1 can list as skipped.
const SKIPPED_CHECKS: [&str; 4] = ["hook_registration", "base_ref", "divergence", "hook_modes"];

/// The problem kinds doctor.v1 has besides `PROBLEM_KINDS`.
const DOCTOR_KINDS: [&str; 7] = [
    "git_runtime",
    "git_config_hooks",
    "hooks_not_installed",
    "hooks_conflict",
    "hook_event_disabled",
    "guard_bypassed",
    "base_ref_missing",
];

/// Adds to `names` every name a reader of an object of `schema` can meet:
/// each field under `properties` and each string under `enum` or `const`, at
/// any depth. The envelope fields and the failure object are left out, since
/// docs/json/README.md describes them for every command.
fn collect_schema_names(schema: &Value, names: &mut BTreeSet<String>) {
    let entries = match schema {
        Value::Object(entries) => entries,
        Value::Array(items) => {
            for item in items {
                collect_schema_names(item, names);
            }
            return;
        }
        _ => return,
    };
    for (keyword, value) in entries {
        match (keyword.as_str(), value) {
            ("properties", Value::Object(fields)) => {
                for (field, of) in fields {
                    if field != "command" && field != "schema_version" {
                        names.insert(field.clone());
                        collect_schema_names(of, names);
                    }
                }
            }
            ("$defs", Value::Object(defs)) => {
                for (_, def) in defs.iter().filter(|(def, _)| *def != "failure") {
                    collect_schema_names(def, names);
                }
            }
            ("enum", Value::Array(values)) => {
                names.extend(values.iter().filter_map(Value::as_str).map(str::to_owned));
            }
            ("const", Value::String(value)) => {
                names.insert(value.clone());
            }
            _ => collect_schema_names(value, names),
        }
    }
}

/// The `names` that `doc` does not have in backticks.
fn undocumented<'a>(doc: &str, names: &'a BTreeSet<String>) -> Vec<&'a str> {
    let absent = |name: &&String| !doc.contains(&format!("`{name}`"));
    names.iter().filter(absent).map(String::as_str).collect()
}

/// D-22: docs/status.md names every field and every value of status.v1 and
/// doctor.v1. The lists above keep a schema that stops listing a value from
/// shrinking the gate. Control: each name cut in turn from a copy of the
/// document is the one reported.
#[test]
fn status_document_names_every_schema_value() {
    let mut names = BTreeSet::new();
    for command in ["status", "doctor"] {
        let path = Path::new(SCHEMA_DIR).join(schema_file(command, 1));
        let schema = fs::read(&path).unwrap_or_else(|err| panic!("read {path:?}: {err}"));
        let schema = serde_json::from_slice(&schema).expect("the schema is JSON");
        collect_schema_names(&schema, &mut names);
    }
    let known = [
        &NOT_JUDGED_REASONS[..],
        &LANDED_STATES,
        &SKIPPED_CHECKS,
        &DOCTOR_KINDS,
        &PROBLEM_KINDS,
    ]
    .concat();
    let dropped: Vec<&str> = known
        .into_iter()
        .filter(|name| !names.contains(*name))
        .collect();
    assert_eq!(dropped, Vec::<&str>::new(), "in neither schema");

    let doc = fs::read_to_string(format!("{DOCS_DIR}/status.md")).unwrap_or_default();
    assert_eq!(
        undocumented(&doc, &names),
        Vec::<&str>::new(),
        "not named in docs/status.md"
    );

    for name in &names {
        let without = doc.replace(&format!("`{name}`"), "");
        assert_eq!(undocumented(&without, &names), [name.as_str()]);
    }
}

/// The schema is strict: a real check object with `problems` renamed, a
/// problem kind unknown, or a hex path of odd length each fails validation;
/// the unmutated object (control) passes.
#[test]
fn schema_rejects_a_renamed_field() {
    let validator = validator(check_spec());
    let contract = with_note("schema_rejects");
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let real = Value::Object(one_object(&output));
    assert_eq!(
        schema_errors(&validator, &real),
        Vec::<String>::new(),
        "the unmutated object"
    );
    let mut renamed = real.clone();
    let object = renamed.as_object_mut().expect("an object");
    let problems = object.remove("problems").expect("a problems key");
    object.insert("problem".to_owned(), problems);
    let mut unknown_kind = real.clone();
    unknown_kind["problems"][0]["kind"] = json!("undeclared_renamed");
    let mut odd_hex = real.clone();
    odd_hex["problems"][0]["path"] = json!({"hex": "abc"});
    for (mutation, mutated) in [
        ("problems renamed problem", renamed),
        ("kind undeclared_renamed", unknown_kind),
        ("path hex abc", odd_hex),
    ] {
        assert!(
            !schema_errors(&validator, &mutated).is_empty(),
            "{mutation}: the schema accepts {mutated}"
        );
    }
}

/// The `COMMANDS` entry named `name`.
fn spec_named(name: &str) -> &'static CommandSpec {
    COMMANDS
        .iter()
        .find(|spec| spec.name == name)
        .unwrap_or_else(|| panic!("COMMANDS has {name}"))
}

/// The hook commands' schemas tell every outcome apart and are strict: each
/// unmutated object (control) validates, and each mutation, an outcome
/// paired with the wrong fields, a refusal of the wrong shape, or a blocking
/// record carrying the config value it must never print, fails.
#[test]
fn hook_command_schemas_reject_off_contract_objects() {
    let pre_commit = validator(spec_named("pre-commit"));
    let allowed = json!({"command": "pre-commit", "schema_version": 1, "outcome": "allowed",
        "branch": "main", "protected": false, "paths": []});
    let detached = json!({"command": "pre-commit", "schema_version": 1, "outcome": "allowed",
        "branch": null, "protected": false, "paths": []});
    let protected = json!({"command": "pre-commit", "schema_version": 1,
        "outcome": "protected_branch", "branch": "main", "protected": true, "paths": []});
    let personal = json!({"command": "pre-commit", "schema_version": 1,
        "outcome": "personal_paths", "branch": "main", "protected": false,
        "paths": [".planning/notes.md", {"hex": "ff2e6d64"}]});
    for (name, object) in [
        ("allowed", &allowed),
        ("detached", &detached),
        ("protected", &protected),
        ("personal", &personal),
    ] {
        assert_eq!(
            schema_errors(&pre_commit, object),
            Vec::<String>::new(),
            "{name}"
        );
    }
    let mut pre_commit_mutations = Vec::new();
    let mut mutate = |name: &'static str, base: &Value, field: &str, value: Value| {
        let mut mutated = base.clone();
        mutated[field] = value;
        pre_commit_mutations.push((name, mutated));
    };
    mutate("unknown outcome", &allowed, "outcome", json!("skipped"));
    mutate(
        "allowed on a protected branch",
        &allowed,
        "protected",
        json!(true),
    );
    mutate(
        "allowed with refused paths",
        &allowed,
        "paths",
        json!(["a"]),
    );
    mutate(
        "protected without a branch",
        &protected,
        "branch",
        Value::Null,
    );
    mutate(
        "protected after reading paths",
        &protected,
        "paths",
        json!(["a"]),
    );
    mutate("personal without a path", &personal, "paths", json!([]));
    mutate("odd hex branch", &personal, "branch", json!({"hex": "abc"}));
    for (name, mutated) in pre_commit_mutations {
        assert!(
            !schema_errors(&pre_commit, &mutated).is_empty(),
            "pre-commit {name}: the schema accepts {mutated}"
        );
    }

    let install = validator(spec_named("install-hooks"));
    let installed = json!({"command": "install-hooks", "schema_version": 1,
        "outcome": "installed", "action": "install", "config": "/r/.git/config"});
    let not_installed = json!({"command": "install-hooks", "schema_version": 1,
        "outcome": "not_installed", "action": "uninstall", "config": "/r/.git/config"});
    let conflict = json!({"command": "install-hooks", "schema_version": 1,
        "outcome": "refused", "action": "install", "config": "/r/.git/config",
        "refusal": {"kind": "conflict", "lock": null, "records": [{
            "key": "hook.wsx-pre-commit.command", "scope": "global",
            "origin": "file:/home/u/.gitconfig", "conflict": "other_origin"}]}});
    let locked = json!({"command": "install-hooks", "schema_version": 1,
        "outcome": "refused", "action": "uninstall", "config": "/r/.git/config",
        "refusal": {"kind": "locked", "lock": "/r/.git/config.lock", "records": []}});
    for (name, object) in [
        ("installed", &installed),
        ("not_installed", &not_installed),
        ("conflict", &conflict),
        ("locked", &locked),
    ] {
        assert_eq!(
            schema_errors(&install, object),
            Vec::<String>::new(),
            "{name}"
        );
    }
    let mut leaked = conflict.clone();
    leaked["refusal"]["records"][0]["value"] = json!("secret-token");
    let mut empty_conflict = conflict.clone();
    empty_conflict["refusal"]["records"] = json!([]);
    let mut unknown_conflict = conflict.clone();
    unknown_conflict["refusal"]["records"][0]["conflict"] = json!("customized");
    let mut lockless = locked.clone();
    lockless["refusal"]["lock"] = Value::Null;
    let mut wrong_action = installed.clone();
    wrong_action["action"] = json!("uninstall");
    let mut uninstall_outcome = not_installed.clone();
    uninstall_outcome["action"] = json!("install");
    for (name, mutated) in [
        ("a record with its value", leaked),
        ("a conflict naming no record", empty_conflict),
        ("an unknown conflict", unknown_conflict),
        ("a lock refusal naming no lock", lockless),
        ("installed by an uninstall", wrong_action),
        ("not_installed by an install", uninstall_outcome),
    ] {
        assert!(
            !schema_errors(&install, &mutated).is_empty(),
            "install-hooks {name}: the schema accepts {mutated}"
        );
    }
}

/// init's schema tells every outcome apart and is strict: a ready and a
/// not_ready preview, a refusal and an applied run (controls) validate, and
/// each single mutation of one of them fails.
#[test]
fn init_schema_rejects_malformed_outcomes() {
    let init = validator(spec_named("init"));
    let setting = |value: &str, source: &str| json!({"value": value, "source": source});
    let key = |key: &str, value: &str, state: &str| json!({"key": key, "value": value, "existing": null, "state": state});
    let ready = json!({"command": "init", "schema_version": 1, "mode": "preview",
        "outcome": "ready",
        "settings": {
            "workspace_branch": setting("workspace/dev", "inferred"),
            "base_ref": setting("develop", "inferred"),
            "base_remote": setting("origin", "default"),
            "push_remote": {"value": null, "source": "none"}},
        "workspace": {"branch": "workspace/dev",
            "tip": "1111111111111111111111111111111111111111"},
        "integration": {"branch": "develop", "ref": "refs/remotes/origin/develop",
            "tip": "2222222222222222222222222222222222222222"},
        "integration_merged": true,
        "differences": [{"path": "notes/todo.md", "status": "added",
            "classification": "only", "entry": "notes", "suggestion": null}],
        "invalid": [],
        "proposal": "only notes\n",
        "existing_manifest": null,
        "manifest_difference": null,
        "unconfirmed_manifest": null,
        "keys": [key("wsx.sourceBranch", "workspace/dev", "write"),
            key("wsx.baseRef", "develop", "write"),
            key("wsx.baseRemote", "origin", "write"),
            {"key": "wsx.pushRemote", "value": null, "existing": null, "state": "unresolved"}],
        "hooks": {"status": {"path": null, "checked": false,
            "reason": "core.hooksPath is not set"}, "problems": []},
        "commit": null, "refusal": null, "next": null});
    let mut not_ready = ready.clone();
    not_ready["outcome"] = json!("not_ready");
    not_ready["differences"][0] = json!({"path": {"hex": "ff2e6d64"}, "status": "deleted",
        "classification": "unclassified", "entry": null, "suggestion": null});
    not_ready["invalid"] = json!([{"kind": "hides_shared_path",
        "entry": {"kind": "only", "path": "src"},
        "detail": "only src would hide 1 shared path the integration branch carries",
        "hidden": ["src/a.txt"], "hidden_total": 1}]);
    not_ready["proposal"] = json!("only src\n");
    let refusal = json!({"kind": "existing_manifest_invalid", "message": "see docs",
        "paths": [], "records": [], "lock": null, "commit": null, "committed": null,
        "docs": "docs/legacy-wsx.md"});
    let mut refused = ready.clone();
    refused["outcome"] = json!("refused");
    refused["refusal"] = refusal.clone();
    let mut switched = refused.clone();
    switched["mode"] = json!("apply");
    switched["refusal"]["kind"] = json!("holder_switched");
    switched["refusal"]["committed"] = json!(true);
    switched["refusal"]["docs"] = Value::Null;
    let mut moved = switched.clone();
    moved["refusal"]["kind"] = json!("workspace_moved");
    moved["refusal"]["committed"] = json!(false);
    let mut applied = ready.clone();
    applied["outcome"] = json!("applied");
    applied["mode"] = json!("apply");
    applied["commit"] = json!("3333333333333333333333333333333333333333");
    let mut differing = not_ready.clone();
    differing["manifest_difference"] = json!({"tip_only": [{"kind": "only", "path": "a"}],
        "proposal_only": [{"kind": "modified", "path": "a"}]});
    let mut unconfirmed = ready.clone();
    unconfirmed["outcome"] = json!("keys_missing");
    unconfirmed["proposal"] = Value::Null;
    unconfirmed["existing_manifest"] = json!("only notes\n");
    unconfirmed["unconfirmed_manifest"] =
        json!({"commit": "4444444444444444444444444444444444444444"});
    let mut shallow = unconfirmed.clone();
    shallow["unconfirmed_manifest"] = json!({"commit": null});
    for (name, object) in [
        ("ready", &ready),
        ("not_ready", &not_ready),
        ("differing", &differing),
        ("unconfirmed", &unconfirmed),
        ("unconfirmed in a shallow clone", &shallow),
        ("refused", &refused),
        ("refused holder_switched after git committed", &switched),
        ("refused workspace_moved before the commit", &moved),
        ("applied", &applied),
    ] {
        assert_eq!(schema_errors(&init, object), Vec::<String>::new(), "{name}");
    }
    let mutated = |base: &Value, change: fn(&mut Value)| {
        let mut object = base.clone();
        change(&mut object);
        object
    };
    let mutations = [
        (
            "a setting source guessed",
            mutated(&ready, |o| {
                o["settings"]["base_ref"]["source"] = json!("guessed")
            }),
        ),
        (
            "no push_remote setting",
            mutated(&ready, |o| {
                o["settings"]
                    .as_object_mut()
                    .expect("settings is an object")
                    .remove("push_remote");
            }),
        ),
        (
            "a difference status renamed",
            mutated(&ready, |o| o["differences"][0]["status"] = json!("renamed")),
        ),
        (
            "an only classification with no entry",
            mutated(&ready, |o| o["differences"][0]["entry"] = Value::Null),
        ),
        (
            "refused with no refusal",
            mutated(&ready, |o| o["outcome"] = json!("refused")),
        ),
        (
            "a refusal kind outside the enum",
            mutated(&refused, |o| o["refusal"]["kind"] = json!("bogus")),
        ),
        (
            "ready with a refusal",
            mutated(&refused, |o| o["outcome"] = json!("ready")),
        ),
        (
            "applied with no commit",
            mutated(&applied, |o| o["commit"] = Value::Null),
        ),
        (
            "applied in preview mode",
            mutated(&applied, |o| o["mode"] = json!("preview")),
        ),
        (
            "an invalid declaration kind bogus",
            mutated(&not_ready, |o| o["invalid"][0]["kind"] = json!("bogus")),
        ),
        (
            "a manifest difference without its proposal side",
            mutated(&not_ready, |o| {
                o["manifest_difference"] = json!({"tip_only": [{"kind": "only", "path": "a"}]});
            }),
        ),
        (
            "no unconfirmed_manifest member",
            mutated(&ready, |o| {
                o.as_object_mut()
                    .expect("an object")
                    .remove("unconfirmed_manifest");
            }),
        ),
        (
            "an unconfirmed manifest without its commit",
            mutated(&unconfirmed, |o| o["unconfirmed_manifest"] = json!({})),
        ),
        (
            "an unconfirmed manifest commit that is no commit id",
            mutated(&unconfirmed, |o| {
                o["unconfirmed_manifest"] = json!({"commit": "HEAD"});
            }),
        ),
        (
            "holder_switched with a null committed",
            mutated(&switched, |o| o["refusal"]["committed"] = Value::Null),
        ),
        (
            "workspace_moved with a null committed",
            mutated(&moved, |o| o["refusal"]["committed"] = Value::Null),
        ),
        (
            "existing_manifest_invalid with committed true",
            mutated(&refused, |o| o["refusal"]["committed"] = json!(true)),
        ),
        (
            "a refusal with no committed member",
            mutated(&refused, |o| {
                o["refusal"]
                    .as_object_mut()
                    .expect("the refusal is an object")
                    .remove("committed");
            }),
        ),
        (
            "a manifest difference entry of kind bogus",
            mutated(&not_ready, |o| {
                o["manifest_difference"] = json!({"tip_only": [{"kind": "bogus", "path": "a"}],
                    "proposal_only": []});
            }),
        ),
    ];
    for (name, object) in mutations {
        assert!(
            !schema_errors(&init, &object).is_empty(),
            "init {name}: the schema accepts {object}"
        );
    }
}

/// Every schema file's pinned blob: `(command, schema version, blob)`, the
/// blob being what `git hash-object --no-filters
/// docs/json/<command>.v<N>.schema.json` prints. A schema file never changes
/// once pinned: a change bumps the command's `schema_version` in
/// `src/cli/commands.rs`, adds `<command>.v<N+1>.schema.json` and a row
/// here, and keeps the old file and row (docs/json/README.md).
const SCHEMA_PINS: [(&str, u32, &str); 15] = [
    ("check", 1, "4dddf8bbb55fbcde054f2946b76105761202bfc1"),
    ("pre-push", 1, "970c6be5ab90abd9f4afbd301910cd8618c40853"),
    ("sync", 1, "999dad4a46c87ff903559680a249850e17443b74"),
    ("new", 1, "05a5e0557ad8c9e82c8ab49e3e5dbccfb321cc2e"),
    ("update", 1, "f9cb7d53a2041a956a097ba442b407372864879b"),
    ("land", 1, "ae4fe7919b945c607cbc58965b7a2198ae48da8e"),
    ("rm", 1, "80161edb873e737d4bcdd9479b48c5c33ba04a7f"),
    ("rm", 2, "90b4fffbecbbdf44faa55571c5b342eead6f260c"),
    ("cut", 1, "b0c38fbcb54a27c3861d88df4404ecfcafca7f80"),
    ("cut", 2, "41cfe636c3ba8f1c821a1a5305d1ec050ec67388"),
    ("pre-commit", 1, "250967a46f27adc47692562ba9ea1f3e2e1f63d3"),
    (
        "install-hooks",
        1,
        "6ceebded78e25088135ed9b06f5730305acad7c7",
    ),
    ("init", 1, "2a9d8d8efc83562bb9e0bdb8e3e533b1070b8a15"),
    ("status", 1, "2761446fc1fbf2bb825b9331439419eeb3af7516"),
    ("doctor", 1, "4191e70466e4974e229aa98ba82bf6dce297370b"),
];

/// Each pinned schema file under `dir` whose blob is not its pin, as a line
/// saying a change needs a new version. A file that cannot be hashed is
/// reported too, so a missing file never reads as a match. `git
/// hash-object` runs in the scenario HOME with `env`.
fn pin_mismatches(
    dir: &Path,
    pins: &[(&str, u32, &str)],
    dirs: &ScenarioDirs,
    env: &Env,
) -> Vec<String> {
    pins.iter()
        .filter_map(|&(name, version, pinned)| {
            let file = schema_file(name, version);
            match hash_blob(&dir.join(&file), dirs, env) {
                Ok(actual) if actual == pinned => None,
                Ok(actual) => Some(format!(
                    "docs/json/{file}: blob {actual}, pinned {pinned} for ({name}, {version}): \
                     a schema change needs a new version: bump schema_version in \
                     src/cli/commands.rs, add {} and its pin, and keep the old file and pin",
                    schema_file(name, version + 1)
                )),
                Err(reason) => Some(format!("docs/json/{file}: {reason}")),
            }
        })
        .collect()
}

/// `file`'s command name and version, when it is named
/// `<name>.v<N>.schema.json`.
fn parse_schema_file(file: &str) -> Option<(&str, u32)> {
    let (name, version) = file.strip_suffix(".schema.json")?.rsplit_once(".v")?;
    let version = version.parse().ok()?;
    (!name.is_empty()).then_some((name, version))
}

/// The names of the `*.schema.json` files in `dir`, sorted, or why `dir`
/// could not be listed.
fn schema_files(dir: &Path) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(dir).map_err(|err| format!("list {}: {err}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|err| format!("list {}: {err}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".schema.json") {
            files.push(name);
        }
    }
    files.sort_unstable();
    Ok(files)
}

/// What keeps `commands`, `pins` and the schema files in `dir` from
/// covering each other: a command with no file or no pin for its current
/// version, a schema file that names no version of a command (`N` from 1
/// to its `schema_version`) or has no pin, and a pin with no file.
fn coverage_gaps(commands: &[CommandSpec], pins: &[(&str, u32, &str)], dir: &Path) -> Vec<String> {
    let pinned = |name: &str, version: u32| {
        pins.iter()
            .any(|&(pin_name, pin_version, _)| pin_name == name && pin_version == version)
    };
    let mut gaps = Vec::new();
    for spec in commands {
        let file = schema_file(spec.name, spec.schema_version);
        if !dir.join(&file).is_file() {
            gaps.push(format!("command {}: no docs/json/{file}", spec.name));
        }
        if !pinned(spec.name, spec.schema_version) {
            gaps.push(format!(
                "command {}: no pin for ({}, {}) in SCHEMA_PINS",
                spec.name, spec.name, spec.schema_version
            ));
        }
    }
    match schema_files(dir) {
        Ok(files) => {
            for file in files {
                let known = parse_schema_file(&file).filter(|&(name, version)| {
                    commands.iter().any(|spec| {
                        spec.name == name && (1..=spec.schema_version).contains(&version)
                    })
                });
                match known {
                    Some((name, version)) if pinned(name, version) => {}
                    Some(_) => gaps.push(format!("docs/json/{file}: no pin in SCHEMA_PINS")),
                    None => gaps.push(format!(
                        "docs/json/{file}: names no version of a command in COMMANDS"
                    )),
                }
            }
        }
        Err(reason) => gaps.push(reason),
    }
    for &(name, version, _) in pins {
        let file = schema_file(name, version);
        if !dir.join(&file).is_file() {
            gaps.push(format!("pin ({name}, {version}): no docs/json/{file}"));
        }
    }
    gaps
}

/// A fresh copy of the committed schema directory at
/// `CARGO_TARGET_TMPDIR/contract-pins/<name>`.
fn schema_copy(name: &str) -> std::path::PathBuf {
    let copy = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("contract-pins")
        .join(name);
    if copy.exists() {
        fs::remove_dir_all(&copy).expect("remove a stale schema copy");
    }
    fs::create_dir_all(&copy).expect("create the schema copy");
    for entry in fs::read_dir(SCHEMA_DIR).expect("read docs/json") {
        let entry = entry.expect("a docs/json entry");
        fs::copy(entry.path(), copy.join(entry.file_name())).expect("copy a docs/json file");
    }
    copy
}

/// The hermetic environment of a `harness-contract-<name>-` tree, for git.
fn scenario(name: &str) -> (ScenarioDirs, Env) {
    let dirs = ScenarioDirs::new("contract", name).unwrap_or_else(|err| panic!("{err}"));
    let env = hermetic_env(&inherited_env(), &dirs);
    (dirs, env)
}

/// D-10b: every committed schema file hashes to its pin.
#[test]
fn schema_files_match_their_pins() {
    let (dirs, env) = scenario("pins");
    assert_eq!(
        pin_mismatches(Path::new(SCHEMA_DIR), &SCHEMA_PINS, &dirs, &env),
        Vec::<String>::new()
    );
}

/// D-10b's control: one field renamed in a scratch copy of check's schema,
/// with no version bump, is exactly one mismatch naming the file and saying
/// a change needs a new version.
#[test]
fn a_schema_edit_without_a_version_bump_fails() {
    let (dirs, env) = scenario("pins_edited");
    let copy = schema_copy("edited");
    let file = copy.join("check.v1.schema.json");
    let before = fs::read_to_string(&file).expect("read the copied schema");
    let after = before.replace("\"problems\"", "\"problem\"");
    assert_ne!(before, after, "the edit changed nothing");
    fs::write(&file, after).expect("write the edited schema");
    let mismatches = pin_mismatches(&copy, &SCHEMA_PINS, &dirs, &env);
    assert_eq!(mismatches.len(), 1, "mismatches: {mismatches:?}");
    assert!(
        mismatches[0].contains("check.v1.schema.json"),
        "{}",
        mismatches[0]
    );
    assert!(
        mismatches[0].contains("needs a new version"),
        "{}",
        mismatches[0]
    );
}

/// D-10c: every `COMMANDS` entry has its schema file and pin, and every
/// schema file and pin belongs to an entry.
#[test]
fn every_command_has_a_pinned_schema() {
    assert_eq!(
        coverage_gaps(COMMANDS, &SCHEMA_PINS, Path::new(SCHEMA_DIR)),
        Vec::<String>::new()
    );
}

/// D-10c's control: a table entry with no schema and a stray schema file
/// are each named; the unmodified inputs give no gap.
#[test]
fn a_command_without_a_pinned_schema_is_named() {
    assert_eq!(
        coverage_gaps(COMMANDS, &SCHEMA_PINS, Path::new(SCHEMA_DIR)),
        Vec::<String>::new(),
        "the unmodified inputs"
    );
    let mut extra = COMMANDS.to_vec();
    extra.push(CommandSpec {
        id: CommandId::Check,
        name: "bogus",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    });
    let gaps = coverage_gaps(&extra, &SCHEMA_PINS, Path::new(SCHEMA_DIR));
    assert!(
        !gaps.is_empty() && gaps.iter().all(|gap| gap.contains("bogus")),
        "gaps: {gaps:?}"
    );
    let copy = schema_copy("stray");
    fs::write(copy.join("stray.v1.schema.json"), "{}\n").expect("write the stray schema");
    let gaps = coverage_gaps(COMMANDS, &SCHEMA_PINS, &copy);
    assert!(
        !gaps.is_empty() && gaps.iter().all(|gap| gap.contains("stray.v1.schema.json")),
        "gaps: {gaps:?}"
    );
}

// ---------------------------------------------- pre-push and the remote URL

/// Whether `haystack` holds `needle` anywhere.
fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// `wsx pre-push <args>`, then `--json` when `json`, with `stdin` in `work`.
fn pre_push_run(contract: &Contract, args: &[OsString], stdin: &[u8], json: bool) -> Output {
    let input = CaseInput {
        args: args.to_vec(),
        stdin: stdin.to_vec(),
        ..CaseInput::default()
    };
    contract.wsx_with("pre-push", &input, json)
}

/// The stdin line pushing the workspace tip to `refs/heads/workspace/dev` as a
/// ref the remote lacks.
fn workspace_line(contract: &Contract) -> Vec<u8> {
    contract.push_line("refs/heads/workspace/dev", "refs/heads/workspace/dev")
}

/// A new bare repository `remotes/<name>` in the fixture, as a URL.
fn bare_repository(contract: &Contract, name: &str) -> OsString {
    let path = contract.fixture.root.join("remotes").join(name);
    contract
        .fixture
        .git_ok(
            ".",
            [
                OsStr::new("init"),
                OsStr::new("--quiet"),
                OsStr::new("--bare"),
                path.as_os_str(),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    path.into_os_string()
}

/// `file://` followed by `path`.
fn file_url(path: &OsStr) -> OsString {
    let mut url = OsString::from("file://");
    url.push(path);
    url
}

/// The status the one object on `output`'s stdout gives its first ref.
fn first_status(output: &Output) -> Value {
    one_object(output)["refs"][0]["status"].clone()
}

/// Asserts a `--json` pre-push run exits `exit`, and for exit 0 that its
/// first ref has status `workspace`; for exit 1, that stderr refuses the
/// workspace branch.
fn assert_workspace_verdict(output: &Output, exit: i32, what: &str) {
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{what}: stderr: {}",
        stderr(output)
    );
    if exit == 0 {
        assert_eq!(first_status(output), json!("workspace"), "{what}");
    } else {
        assert!(
            stderr(output)
                .contains("wsx pre-push: refs/heads/workspace/dev would carry personal paths:"),
            "{what}: stderr: {}",
            stderr(output)
        );
    }
}

/// The remote URL can carry credentials, so no pre-push run prints it: a
/// pass, a refusal, a refusal with the URL as both operands (a push to a
/// URL), a refusal at an unsaved URL and a usage error, each holding the URL
/// among its operands, with and without `--json`. Control per run: the URL
/// is non-empty and among that run's operands.
#[test]
fn pre_push_never_prints_the_url() {
    let contract = contract("never_prints_the_url");
    let url = contract.origin_url();
    let other = bare_repository(&contract, "other.git");
    let origin: OsString = "origin".into();
    let clean = contract.push_line("refs/heads/develop", "refs/heads/feature/clean");
    let leak = contract.push_line("refs/heads/workspace/dev", "refs/heads/feature/leak");
    let runs: Vec<(&str, Vec<OsString>, Vec<u8>, i32)> = vec![
        ("pass", vec![origin.clone(), url.clone()], clean, 0),
        (
            "problems",
            vec![origin.clone(), url.clone()],
            leak.clone(),
            1,
        ),
        ("a push to a URL", vec![url.clone(), url.clone()], leak, 1),
        (
            "an unsaved URL",
            vec![origin.clone(), other.clone()],
            workspace_line(&contract),
            1,
        ),
        (
            "three operands",
            vec![origin, url.clone(), "extra".into()],
            Vec::new(),
            2,
        ),
    ];
    for (label, args, stdin, exit) in &runs {
        let shown = if label == &"an unsaved URL" {
            &other
        } else {
            &url
        };
        assert!(!shown.is_empty(), "{label}: the URL is empty");
        assert!(args.contains(shown), "{label}: the URL is not an operand");
        for json in [false, true] {
            let output = pre_push_run(&contract, args, stdin, json);
            assert_eq!(
                output.status.code(),
                Some(*exit),
                "{label} (json {json}): stderr: {}",
                stderr(&output)
            );
            for (stream, bytes) in [("stdout", &output.stdout), ("stderr", &output.stderr)] {
                assert!(
                    !holds(bytes, shown.as_bytes()),
                    "{label} (json {json}): {stream} holds the URL: {}",
                    bytes.escape_ascii()
                );
            }
            if *exit == 2 {
                assert!(stderr(&output).contains("got 3 arguments"), "{label}");
            }
        }
    }
}

/// A credentialed URL, as a user might push to; wsx never contacts it.
const SECRET_URL: &str = "https://wsx-user:wsx-secret@example.invalid/wsx.git";

/// git names a push to a URL by that URL in both operands, so the fetch fix of
/// a remote object this repository lacks names no remote: it prints a
/// placeholder, never the URL, which can carry credentials. The push sets
/// `feature/clean` to the develop tip over an old value of `a`s, absent from
/// `work` (control). Known-positive in the same test: with operands
/// `origin` and the URL the fix names `git fetch origin`, again with no URL
/// and no secret. A CLI that handed the guard the first operand for a URL push
/// would print the URL in the fix and fail here.
#[test]
fn pre_push_to_a_url_fetch_fix_names_no_url() {
    let contract = contract("url_fetch_fix_names_no_url");
    let url = OsString::from(SECRET_URL);
    assert!(
        holds(url.as_bytes(), b"wsx-secret"),
        "control: the URL carries the secret"
    );
    let tip = contract.tip("refs/heads/develop");
    let absent = "a".repeat(tip.len());
    let probe = contract
        .fixture
        .git(WORK, ["cat-file", "-e", absent.as_str()])
        .unwrap_or_else(|err| panic!("{err}"));
    assert_ne!(probe.status.code(), Some(0), "control: work lacks {absent}");
    let stdin =
        format!("refs/heads/develop {tip} refs/heads/feature/clean {absent}\n").into_bytes();
    let runs: [(&str, Vec<OsString>, &str); 2] = [
        (
            "a push to the URL",
            vec![url.clone(), url.clone()],
            "git fetch <the remote you push to>",
        ),
        (
            "a push to origin",
            vec!["origin".into(), url.clone()],
            "git fetch origin",
        ),
    ];
    for (label, args, fix) in &runs {
        assert!(args.contains(&url), "{label}: the URL is not an operand");
        let plain = pre_push_run(&contract, args, &stdin, false);
        assert_eq!(
            plain.status.code(),
            Some(6),
            "{label}: stderr: {}",
            stderr(&plain)
        );
        assert!(
            stderr(&plain).contains(&format!("\n\t{fix}")),
            "{label}: the fix is {fix:?}: {}",
            stderr(&plain)
        );
        let json = pre_push_run(&contract, args, &stdin, true);
        assert_eq!(
            json.status.code(),
            Some(6),
            "{label} (json): stderr: {}",
            stderr(&json)
        );
        let object = one_object(&json);
        let error = failure(&object);
        assert_eq!(
            error.get("kind"),
            Some(&json!("remote_object_missing")),
            "{label}"
        );
        assert!(
            error
                .get("message")
                .and_then(Value::as_str)
                .is_some_and(|message| message.contains(fix)),
            "{label}: the message names {fix:?}: {error:?}"
        );
        for (run, output) in [("plain", &plain), ("json", &json)] {
            for (stream, bytes) in [("stdout", &output.stdout), ("stderr", &output.stderr)] {
                for needle in [url.as_bytes(), b"wsx-secret".as_slice()] {
                    assert!(
                        !holds(bytes, needle),
                        "{label} ({run}): {stream} holds {}: {}",
                        needle.escape_ascii(),
                        bytes.escape_ascii()
                    );
                }
            }
        }
    }
}

/// git names a push to a URL by that URL in both arguments, so the
/// workspace branch pushed there is checked and refused; pushed to
/// `origin`, the push remote, at its URL (control), it is exempt.
#[test]
fn pre_push_to_a_url_checks_the_workspace_branch() {
    let contract = contract("url_checks_the_workspace_branch");
    let url = contract.origin_url();
    let line = workspace_line(&contract);
    let to_url = pre_push_run(&contract, &[url.clone(), url.clone()], &line, true);
    assert_workspace_verdict(&to_url, 1, "a push to the URL");
    let to_origin = pre_push_run(&contract, &["origin".into(), url], &line, true);
    assert_workspace_verdict(&to_origin, 0, "a push to origin");
}

/// git runs the hook once per saved push URL, so each of two saved
/// `pushurl`s exempts the workspace branch; the fetch URL they replace for a
/// push (control) does not.
#[test]
fn pre_push_to_a_second_saved_push_url_is_exempt() {
    let contract = contract("second_saved_push_url");
    let url = contract.origin_url();
    let first = file_url(&url);
    let second = bare_repository(&contract, "second.git");
    for push_url in [&first, &second] {
        let push_url = push_url.to_str().expect("UTF-8 scratch path");
        contract.git(&[
            "config",
            "--local",
            "--add",
            "remote.origin.pushurl",
            push_url,
        ]);
    }
    let line = workspace_line(&contract);
    let origin: OsString = "origin".into();
    for (what, push_url) in [
        ("the second pushurl", &second),
        ("the first pushurl", &first),
    ] {
        let output = pre_push_run(&contract, &[origin.clone(), push_url.clone()], &line, true);
        assert_workspace_verdict(&output, 0, what);
    }
    let fetch = pre_push_run(&contract, &[origin, url], &line, true);
    assert_workspace_verdict(&fetch, 1, "the fetch URL");
}

/// A saved `pushInsteadOf` rewrites the URL git hands the hook, and the
/// saved push URLs are read with it applied, so the rewritten URL exempts the
/// workspace branch; the unrewritten one (control) does not.
#[test]
fn pre_push_through_push_instead_of_is_exempt() {
    let contract = contract("push_instead_of");
    let url = contract.origin_url();
    let rewritten = file_url(&url);
    let plain = url.to_str().expect("UTF-8 scratch path");
    let key = format!("url.file://{plain}.pushInsteadOf");
    contract.git(&["config", "--local", &key, plain]);
    let line = workspace_line(&contract);
    let origin: OsString = "origin".into();
    let through = pre_push_run(&contract, &[origin.clone(), rewritten], &line, true);
    assert_workspace_verdict(&through, 0, "the rewritten URL");
    let unrewritten = pre_push_run(&contract, &[origin, url], &line, true);
    assert_workspace_verdict(&unrewritten, 1, "the unrewritten URL");
}

// ------------------------------------------------- the WSX_SKIP bypass

/// The one line a skipped run prints (D-03).
const SKIP_LINE: &str = "wsx pre-push: WSX_SKIP=1 is set, so the guard checked nothing";

/// The line every pre-push run that exits non-zero past argument parsing
/// prints last among its diagnostics (GUARD-03).
const BYPASS_HINT: &str = "wsx pre-push: to push anyway, run the push again with WSX_SKIP=1 set";

/// D-03: with `WSX_SKIP=1` a push the guard refuses goes through (exit 0),
/// saying so in one stderr line and nothing on stdout; with `--json` the one
/// object has outcome `skipped` and validates. Control: `0`, `true` and `" 1"`
/// each leave the guard on, so the push is refused (exit 1).
#[test]
fn pre_push_skip_says_so() {
    let contract = contract("skip_says_so");
    let skip = skip_input(&contract, "1");
    let output = contract.wsx_with("pre-push", &skip, false);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stderr(&output), format!("{SKIP_LINE}\n"));
    assert_eq!(output.stdout.escape_ascii().to_string(), "", "stdout");
    let json_run = contract.wsx_with("pre-push", &skip, true);
    assert_eq!(
        json_run.status.code(),
        Some(0),
        "stderr: {}",
        stderr(&json_run)
    );
    let object = Value::Object(one_object(&json_run));
    assert_eq!(object["outcome"], json!("skipped"));
    let errors = schema_errors(&validator(pre_push_spec()), &object);
    assert!(errors.is_empty(), "{object}: {}", errors.join("\n"));
    for value in ["0", "true", " 1"] {
        let output = contract.wsx_with("pre-push", &skip_input(&contract, value), false);
        assert_eq!(
            output.status.code(),
            Some(1),
            "WSX_SKIP={value:?}: stderr: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("refs/heads/feature/leak would carry personal paths:"),
            "WSX_SKIP={value:?}: stderr: {}",
            stderr(&output)
        );
    }
}

/// A refused push names the bypass as its last diagnostic line (the verdict
/// goes to stdout). Controls: a clean push and a repository that is not
/// configured (exit 0), and a usage error (exit 2, refused before the
/// command runs), print no hint.
#[test]
fn pre_push_refusal_names_the_bypass() {
    let configured = contract("refusal_names_the_bypass");
    let leak = configured.pre_push_input("refs/heads/workspace/dev", "refs/heads/feature/leak");
    let refused = configured.wsx_with("pre-push", &leak, false);
    assert_eq!(
        refused.status.code(),
        Some(1),
        "stderr: {}",
        stderr(&refused)
    );
    assert_eq!(
        stderr(&refused).lines().last(),
        Some(BYPASS_HINT),
        "stderr: {}",
        stderr(&refused)
    );
    let clean = configured.pre_push_input("refs/heads/develop", "refs/heads/feature/clean");
    let passed = configured.wsx_with("pre-push", &clean, false);
    let usage = configured.wsx_with("pre-push", &CaseInput::default(), true);
    let unconfigured = contract("refusal_names_the_bypass_unconfigured");
    unconfigured.unset_source_branch();
    let unconfigured_input =
        unconfigured.pre_push_input("refs/heads/workspace/dev", "refs/heads/feature/leak");
    let not_configured = unconfigured.wsx_with("pre-push", &unconfigured_input, false);
    for (what, output, exit) in [
        ("clean", &passed, 0),
        ("not configured", &not_configured, 0),
        ("usage", &usage, 2),
    ] {
        assert_eq!(
            output.status.code(),
            Some(exit),
            "{what}: stderr: {}",
            stderr(output)
        );
        assert!(
            !stderr(output).contains(BYPASS_HINT),
            "{what}: stderr: {}",
            stderr(output)
        );
    }
}

// ------------------------------------------------ the report and the edges

/// The `--json` object of a push of the workspace tip to both
/// `refs/heads/feature/leak` and `refs/heads/feature/leak2`, which exits 1.
fn two_leaks(contract: &Contract) -> Value {
    let mut input = contract.pre_push_input("refs/heads/workspace/dev", "refs/heads/feature/leak");
    input
        .stdin
        .extend(contract.push_line("refs/heads/workspace/dev", "refs/heads/feature/leak2"));
    let output = contract.wsx_with("pre-push", &input, true);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    Value::Object(one_object(&output))
}

/// Whether `value` is a 40-digit lowercase hex object id.
fn is_sha1_hex(value: &Value) -> bool {
    value.as_str().is_some_and(|hex| {
        hex.len() == 40
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// D-12: one push of two refs that both carry personal paths lists both, in
/// stdin order, each checked with its hits; the tip's tree hits carry no
/// commit and the range's hits (the workspace commits beyond develop) carry
/// the commit that touched the path.
#[test]
fn pre_push_lists_every_refused_ref() {
    let contract = contract("lists_every_refused_ref");
    let object = two_leaks(&contract);
    let refs = object["refs"].as_array().expect("refs is an array");
    let names: Vec<&Value> = refs.iter().map(|judged| &judged["remote_ref"]).collect();
    assert_eq!(
        names,
        [
            &json!("refs/heads/feature/leak"),
            &json!("refs/heads/feature/leak2")
        ],
        "{object}"
    );
    for judged in refs {
        assert_eq!(judged["status"], json!("checked"), "{judged}");
        let hits = judged["hits"].as_array().expect("hits is an array");
        assert!(!hits.is_empty(), "no hits: {judged}");
        assert!(
            hits.iter().any(|hit| hit["commit"].is_null()),
            "no tip hit: {judged}"
        );
        assert!(
            hits.iter().any(|hit| is_sha1_hex(&hit["commit"])),
            "no range hit: {judged}"
        );
    }
}

/// The pre-push schema is strict: a real refused object with `refs` renamed
/// `ref`, a ref status unknown to the schema, or a hex path of odd length
/// each fails validation; the unmutated object (control) passes.
#[test]
fn pre_push_schema_rejects_a_renamed_field() {
    let validator = validator(pre_push_spec());
    let contract = contract("pre_push_schema_rejects");
    let output = contract.wsx_with(
        "pre-push",
        &contract.pre_push_input("refs/heads/workspace/dev", "refs/heads/feature/leak"),
        true,
    );
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let real = Value::Object(one_object(&output));
    assert_eq!(
        schema_errors(&validator, &real),
        Vec::<String>::new(),
        "the unmutated object"
    );
    let mut renamed = real.clone();
    let object = renamed.as_object_mut().expect("an object");
    let refs = object.remove("refs").expect("a refs key");
    object.insert("ref".to_owned(), refs);
    let mut unknown_status = real.clone();
    unknown_status["refs"][0]["status"] = json!("skipped");
    let mut odd_hex = real.clone();
    odd_hex["refs"][0]["hits"][0]["path"] = json!({"hex": "abc"});
    for (mutation, mutated) in [
        ("refs renamed ref", renamed),
        ("status skipped", unknown_status),
        ("path hex abc", odd_hex),
    ] {
        assert!(
            !schema_errors(&validator, &mutated).is_empty(),
            "{mutation}: the schema accepts {mutated}"
        );
    }
}

/// Outside any repository the D-04 fallback's `git config --local` cannot
/// run, so wsx cannot tell whether the directory belongs to a configured
/// repository and fails closed: exit 6, the not-a-repository message and
/// git's answer to the fallback read, and the bypass hint last. Controls in
/// the same directory with the same variables: with `WSX_SKIP=1` the push
/// goes through (exit 0, the skip line alone), and after `git init` there
/// the same run passes as not configured (exit 0), so the exit 6 comes from
/// being outside a repository, not from the operands or the line.
#[test]
fn pre_push_outside_a_repository_fails_closed() {
    let (dirs, env) = scenario("outside_a_repository");
    let outside = dirs.root.join("outside");
    fs::create_dir(&outside).expect("create the directory outside any repository");
    let input = CaseInput {
        args: vec!["origin".into(), "file:///wsx-none.git".into()],
        stdin: format!(
            "refs/heads/feature/clean {} refs/heads/feature/clean {}\n",
            forty('1'),
            forty('0')
        )
        .into_bytes(),
        env: vec![("GIT_CEILING_DIRECTORIES".into(), dirs.root.clone().into())],
        ..CaseInput::default()
    };
    let argv = |input: &CaseInput| -> Vec<OsString> {
        let mut argv: Vec<OsString> = vec!["pre-push".into()];
        argv.extend(input.args.iter().cloned());
        argv
    };
    let refused = run_wsx_in(&outside, &env, &argv(&input), &input);
    let err = stderr(&refused);
    assert_eq!(refused.status.code(), Some(6), "stderr: {err}");
    assert!(err.contains("not a git repository"), "stderr: {err}");
    assert!(
        err.contains("--local can only be used inside a git repository"),
        "stderr: {err}"
    );
    assert_eq!(err.lines().last(), Some(BYPASS_HINT), "stderr: {err}");
    let skip = with_var(input.clone(), "WSX_SKIP", "1");
    let skipped = run_wsx_in(&outside, &env, &argv(&skip), &skip);
    assert_eq!(
        skipped.status.code(),
        Some(0),
        "stderr: {}",
        stderr(&skipped)
    );
    assert_eq!(stderr(&skipped), format!("{SKIP_LINE}\n"));
    let init = command("git", &outside, &env)
        .args(["init", "--quiet"])
        .output()
        .expect("spawn git init");
    assert_eq!(init.status.code(), Some(0), "git init: {}", stderr(&init));
    let unconfigured = run_wsx_in(&outside, &env, &argv(&input), &input);
    assert_eq!(
        unconfigured.status.code(),
        Some(0),
        "stderr: {}",
        stderr(&unconfigured)
    );
    assert!(
        String::from_utf8_lossy(&unconfigured.stdout).contains("not configured for wsx"),
        "stdout: {}",
        unconfigured.stdout.escape_ascii()
    );
}

// ------------------------------------------------------------ wsx new

/// The branch every `wsx new` test creates.
const NEW_BRANCH: &str = "feature/x";

/// `feature/x`'s record ref.
const NEW_RECORD: &str = "refs/wsx/new/feature/x";

/// The file `workspace_commit` adds to the workspace branch in the record
/// tests: not personal, and never `feature/x`'s own.
const WORKSPACE_FILE: &str = "src/x.txt";

/// The reflog subject of a record moved, or first written, at the workspace
/// commit its branch was fast-forwarded to.
const RECORD_MOVE_REASON: &str =
    "wsx: move the record to the workspace commit the branch was fast-forwarded to";

impl Contract {
    /// Whether the ref named exactly `full_ref` exists in `work`, from
    /// `git show-ref --verify --quiet`: exit 0 yes, 1 no, anything else
    /// fails the test.
    fn has_ref(&self, full_ref: &str) -> bool {
        let output = self
            .fixture
            .git(WORK, ["show-ref", "--verify", "--quiet", full_ref])
            .unwrap_or_else(|err| panic!("{err}"));
        match output.status.code() {
            Some(0) => true,
            Some(1) => false,
            other => panic!(
                "git show-ref {full_ref} exited {other:?}: {}",
                stderr(&output)
            ),
        }
    }

    /// The workspace branch's `.wsx.conf` becomes `manifest`, in a commit of
    /// its own.
    fn set_manifest(&mut self, manifest: &[u8]) {
        self.fixture
            .write(WORK, b".wsx.conf", manifest)
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(WORK, b"chore(ws): rewrite the manifest\n")
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// Nothing `wsx new feature/x` writes exists: no branch, no record and
    /// no worktree directory.
    fn assert_nothing_created(&self) {
        assert!(!self.has_ref("refs/heads/feature/x"), "feature/x exists");
        assert!(
            !self.has_ref("refs/wsx/new/feature/x"),
            "refs/wsx/new/feature/x exists"
        );
        let worktree = self.new_worktree(NEW_BRANCH);
        assert!(!worktree.exists(), "{} exists", worktree.display());
    }

    /// Where `wsx new <branch>` puts the branch's worktree: `.worktrees/<branch>`
    /// under the canonical `work` checkout, the main worktree.
    fn new_worktree(&self, branch: &str) -> PathBuf {
        let work = self.fixture.checkout(WORK);
        work.canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", work.display()))
            .join(".worktrees")
            .join(branch)
    }
}

/// The `wsx new` cases, for `name` prefixes: created after a sync merge,
/// created under `--no-sync`, refused (the workspace branch's own name) and
/// not configured (two workspace candidates).
fn new_cases(prefix: &str) -> Vec<NamedCase> {
    let mut created = contract(&format!("{prefix}_new_created"));
    advance_develop(&mut created.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut no_sync = contract(&format!("{prefix}_new_no_sync"));
    advance_develop(&mut no_sync.fixture).unwrap_or_else(|err| panic!("{err}"));
    let branch = |args: &[&str]| CaseInput {
        args: args.iter().map(OsString::from).collect(),
        ..CaseInput::default()
    };
    vec![
        (
            "created",
            JsonCase {
                input: branch(&[NEW_BRANCH]),
                also: Some(new_created_after_a_merge),
                ..JsonCase::new(created, 0)
            },
        ),
        (
            "created_without_sync",
            JsonCase {
                input: branch(&["--no-sync", NEW_BRANCH]),
                also: Some(new_created_without_sync),
                ..JsonCase::new(no_sync, 0)
            },
        ),
        (
            "refused",
            JsonCase {
                input: branch(&["workspace/dev"]),
                also: Some(new_refused_protected),
                ..JsonCase::new(contract(&format!("{prefix}_new_refused")), 1)
            },
        ),
        (
            "not_configured",
            JsonCase {
                input: branch(&[NEW_BRANCH]),
                kind: Some("workspace_candidates"),
                ..JsonCase::new(two_candidates(&format!("{prefix}_new_not_configured")), 3)
            },
        ),
    ]
}

/// `object` created the branch after a sync merge.
fn new_created_after_a_merge(object: &Value) {
    assert_eq!(object["outcome"], json!("created"), "outcome");
    assert_eq!(object["sync"]["outcome"], json!("merged"), "sync");
}

/// `object` refused the workspace branch's own name and created nothing.
fn new_refused_protected(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("protected_branch"), "kind");
    assert_eq!(object["worktree"], Value::Null, "worktree");
}

/// `object` created the branch without a sync.
fn new_created_without_sync(object: &Value) {
    assert_eq!(object["outcome"], json!("created"), "outcome");
    assert_eq!(object["sync"], Value::Null, "sync");
}

/// `object` is a `wsx new` object.
fn assert_new_envelope(object: &Map<String, Value>) {
    assert_eq!(object.get("command"), Some(&json!("new")), "command");
    assert_eq!(
        object.get("schema_version"),
        Some(&json!(1)),
        "schema_version"
    );
}

/// With `origin/develop` advanced, `wsx new --json feature/x` in `work`
/// syncs first, then creates `feature/x` at the synced workspace tip, its
/// worktree at `work/.worktrees/feature/x` checked out on it, and the record
/// `refs/wsx/new/feature/x` at the same commit with a reflog entry.
#[test]
fn new_creates_the_branch_its_worktree_and_its_record() {
    let mut contract = contract("new_creates");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let before = contract.tip("refs/heads/workspace/dev");
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_new_envelope(&object);
    let tip = contract.tip("refs/heads/workspace/dev");
    assert_ne!(tip, before, "sync merged nothing into workspace/dev");
    let worktree = contract.new_worktree(NEW_BRANCH);
    assert_eq!(object.get("outcome"), Some(&json!("created")), "outcome");
    assert_eq!(object.get("branch"), Some(&json!(NEW_BRANCH)), "branch");
    assert_eq!(object["sync"]["outcome"], json!("merged"), "sync");
    assert_eq!(object.get("tip"), Some(&json!(tip)), "tip");
    assert_eq!(object.get("record"), Some(&json!(tip)), "record");
    assert_eq!(
        object.get("record_ref"),
        Some(&json!("refs/wsx/new/feature/x")),
        "record_ref"
    );
    assert_eq!(
        object.get("worktree"),
        Some(&json!(worktree.to_str().expect("a UTF-8 scratch path"))),
        "worktree"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), tip, "feature/x");
    assert_eq!(contract.tip("refs/wsx/new/feature/x"), tip, "the record");
    let head = contract
        .fixture
        .git_ok(
            ".",
            [
                OsStr::new("-C"),
                worktree.as_os_str(),
                OsStr::new("symbolic-ref"),
                OsStr::new("HEAD"),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(head, b"refs/heads/feature/x\n", "the worktree's HEAD");
    let reflog = contract.git(&["reflog", "show", "--format=%gs", "refs/wsx/new/feature/x"]);
    assert!(
        String::from_utf8_lossy(&reflog).starts_with("wsx new: "),
        "the record's reflog: {}",
        reflog.escape_ascii()
    );
}

/// `wsx new --no-sync feature/x` fetches and merges nothing: the tracking
/// ref and the workspace tip stay put, `sync` is null and the branch starts
/// at the workspace tip as it was.
#[test]
fn new_with_no_sync_fetches_and_merges_nothing() {
    let mut contract = contract("new_no_sync");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let tracking = contract.tip("refs/remotes/origin/develop");
    let workspace = contract.tip("refs/heads/workspace/dev");
    let output = contract.wsx(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_new_envelope(&object);
    assert_eq!(object.get("outcome"), Some(&json!("created")), "outcome");
    assert_eq!(object.get("sync"), Some(&Value::Null), "sync");
    assert_eq!(
        contract.tip("refs/remotes/origin/develop"),
        tracking,
        "origin/develop moved"
    );
    assert_eq!(
        contract.tip("refs/heads/workspace/dev"),
        workspace,
        "workspace/dev moved"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), workspace, "feature/x");
}

/// With `workspace/dev` checked out nowhere (`work` detached), sync refuses
/// `not_checked_out`; `wsx new` warns on a `wsx new: ` line, reports the
/// refusal in `sync` and creates the branch from the workspace tip, exit 0.
#[test]
fn new_continues_after_a_sync_refusal() {
    let contract = contract("new_sync_refused");
    contract.git(&["checkout", "--quiet", "--detach"]);
    let workspace = contract.tip("refs/heads/workspace/dev");
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_new_envelope(&object);
    assert_eq!(object.get("outcome"), Some(&json!("created")), "outcome");
    assert_eq!(object["sync"]["outcome"], json!("refused"), "sync outcome");
    assert_eq!(
        object["sync"]["kind"],
        json!("not_checked_out"),
        "sync kind"
    );
    let err = stderr(&output);
    assert!(
        err.lines()
            .any(|line| line.starts_with("wsx new: ") && line.contains("not_checked_out")),
        "no wsx new line names the sync refusal: {err}"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), workspace, "feature/x");
}

/// The manifest that declares only the built-ins, `.wsx.conf` and the
/// worktree directory.
const BUILTINS_ONLY: &[u8] = b"only .wsx.conf\nonly .worktrees\n";

/// `object` is a `wsx new` refusal of `kind`; returns the refusal.
fn new_refusal<'a>(object: &'a Map<String, Value>, kind: &str) -> &'a Value {
    assert_new_envelope(object);
    assert_eq!(object.get("outcome"), Some(&json!("refused")), "outcome");
    let refusal = &object["refusal"];
    assert_eq!(refusal["kind"], json!(kind), "refusal kind: {refusal}");
    refusal
}

/// A workspace branch whose manifest declares only the built-ins tracks no
/// personal path (D-09): `wsx new` refuses `no_personal_path` naming the
/// workspace branch, exit 1, and creates nothing.
#[test]
fn new_refuses_a_workspace_with_only_builtins() {
    let mut contract = contract("new_only_builtins");
    contract.set_manifest(BUILTINS_ONLY);
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let refusal = new_refusal(&object, "no_personal_path");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains("workspace/dev"), "message: {message}");
    contract.assert_nothing_created();
}

/// Control: the same manifest plus `only notes`, with `notes/todo.md`
/// tracked, lets `wsx new` create the branch.
#[test]
fn new_proceeds_with_one_tracked_personal_file() {
    let mut contract = contract("new_one_personal_file");
    contract
        .fixture
        .write(WORK, b"notes/todo.md", b"personal\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract.set_manifest(b"only .wsx.conf\nonly .worktrees\nonly notes\n");
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("outcome"), Some(&json!("created")), "outcome");
}

/// A manifest that declares only the built-ins: the `no_personal_path`
/// message says no personal path is declared and to add an `only` line.
#[test]
fn new_refusal_says_no_personal_path_is_declared() {
    let mut contract = contract("new_none_declared");
    contract.set_manifest(BUILTINS_ONLY);
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let refusal = new_refusal(&object, "no_personal_path");
    let message = refusal["message"].as_str().expect("a message");
    assert!(
        message.contains(".wsx.conf declares no personal path"),
        "message: {message}"
    );
    assert!(
        message.contains("add an only line to .wsx.conf and commit a file under it"),
        "message: {message}"
    );
}

/// A manifest that declares `only notes` with nothing tracked under it: the
/// `no_personal_path` message names `notes` and says to commit a file
/// under one of the declared paths.
#[test]
fn new_refusal_names_the_declared_personal_paths() {
    let mut contract = contract("new_declared_untracked");
    contract.set_manifest(b"only .wsx.conf\nonly .worktrees\nonly notes\n");
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let refusal = new_refusal(&object, "no_personal_path");
    let message = refusal["message"].as_str().expect("a message");
    assert!(
        message.contains("the personal paths its .wsx.conf declares (notes)"),
        "message: {message}"
    );
    assert!(
        message.contains("commit a file under one of them"),
        "message: {message}"
    );
}

/// `wsx new workspace/dev` refuses `protected_branch`, exit 1, and writes
/// no record, no worktree and no move of the workspace branch.
#[test]
fn new_refuses_the_workspace_branch() {
    let contract = contract("new_workspace_branch");
    let tip = contract.tip("refs/heads/workspace/dev");
    let output = contract.wsx(&["new", "--json", "workspace/dev"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    new_refusal(&object, "protected_branch");
    assert_eq!(
        contract.tip("refs/heads/workspace/dev"),
        tip,
        "workspace/dev"
    );
    assert!(
        !contract.has_ref("refs/wsx/new/workspace/dev"),
        "refs/wsx/new/workspace/dev exists"
    );
    let worktree = contract.new_worktree("workspace/dev");
    assert!(!worktree.exists(), "{} exists", worktree.display());
}

/// A record `refs/wsx/new/feature/x` without its branch is stale: `wsx
/// new` refuses `stale_record`, exit 1, naming the record's target and
/// `wsx rm feature/x` as the fix, and leaves the record as it was.
#[test]
fn new_refuses_a_stale_record() {
    let contract = contract("new_stale_record");
    let develop = contract.tip("refs/heads/develop");
    contract.git(&["update-ref", "refs/wsx/new/feature/x", &develop]);
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let refusal = new_refusal(&object, "stale_record");
    assert_eq!(object.get("record"), Some(&json!(develop)), "record");
    assert_eq!(refusal["fix"], json!("wsx rm feature/x"), "fix");
    assert_eq!(
        contract.tip("refs/wsx/new/feature/x"),
        develop,
        "the record"
    );
    assert!(
        !contract.has_ref("refs/heads/feature/x"),
        "feature/x exists"
    );
    let worktree = contract.new_worktree(NEW_BRANCH);
    assert!(!worktree.exists(), "{} exists", worktree.display());
}

/// A kept record `refs/wsx/new/feature`, of a deleted branch `feature`,
/// blocks the record name `refs/wsx/new/feature/x`: `wsx new --no-sync
/// feature/x` fails with exit 6, `git_failed`, and creates nothing: no
/// branch, no worktree directory, no record, and the kept record as it was.
#[test]
fn new_creates_nothing_when_the_record_ref_is_blocked() {
    let contract = contract("new_record_blocked");
    let develop = contract.tip("refs/heads/develop");
    contract.git(&["update-ref", "refs/wsx/new/feature", &develop]);
    let output = contract.wsx(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(6), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(failure(&object)["kind"], json!("git_failed"), "kind");
    contract.assert_nothing_created();
    assert_eq!(
        contract.tip("refs/wsx/new/feature"),
        develop,
        "the kept record"
    );
}

/// A branch `feature/x` made by hand, with no worktree and no record, and a
/// kept record `refs/wsx/new/feature` blocking its record name: `wsx new
/// --no-sync feature/x` fails with exit 6, `git_failed`, and attaches
/// nothing: no worktree directory, the branch as it was and no record.
#[test]
fn new_attaches_nothing_when_the_record_ref_is_blocked() {
    let contract = contract("new_attach_record_blocked");
    let develop = contract.tip("refs/heads/develop");
    contract.git(&["branch", NEW_BRANCH, "develop"]);
    contract.git(&["update-ref", "refs/wsx/new/feature", &develop]);
    let output = contract.wsx(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(6), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(failure(&object)["kind"], json!("git_failed"), "kind");
    let worktree = contract.new_worktree(NEW_BRANCH);
    assert!(!worktree.exists(), "{} exists", worktree.display());
    assert_eq!(contract.tip("refs/heads/feature/x"), develop, "feature/x");
    assert!(!contract.has_ref(NEW_RECORD), "{NEW_RECORD} exists");
}

/// With `origin/develop` advanced, `wsx new --json workspace/dev` syncs
/// first (D-07): it refuses `protected_branch`, exit 1, with `sync`
/// reporting the merge.
#[test]
fn new_syncs_before_refusing_the_workspace_branch() {
    let mut contract = contract("new_workspace_branch_synced");
    advance_develop_changing_a(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let output = contract.wsx(&["new", "--json", "workspace/dev"]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    new_refusal(&object, "protected_branch");
    assert_eq!(object["sync"]["outcome"], json!("merged"), "sync");
}

/// A stale record `refs/wsx/new/feature/x` and `origin/develop` advanced:
/// `wsx new --json feature/x` syncs first (D-07), then refuses
/// `stale_record`, exit 1, with `sync` reporting the merge and the record
/// left as it was.
#[test]
fn new_syncs_before_refusing_a_stale_record() {
    let mut contract = contract("new_stale_record_synced");
    let develop = contract.tip("refs/heads/develop");
    contract.git(&["update-ref", "refs/wsx/new/feature/x", &develop]);
    advance_develop_changing_a(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    new_refusal(&object, "stale_record");
    assert_eq!(object["sync"]["outcome"], json!("merged"), "sync");
    assert_eq!(
        contract.tip("refs/wsx/new/feature/x"),
        develop,
        "the record"
    );
}

/// A directory already at `.worktrees/feature/x`, holding a file, is in the
/// way: `wsx new` refuses `worktree_path_exists` naming the path, exit 1,
/// and creates no branch and no record.
#[test]
fn new_refuses_an_occupied_worktree_path() {
    let contract = contract("new_occupied_path");
    contract
        .fixture
        .write(WORK, b".worktrees/feature/x/keep.txt", b"mine\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let worktree = contract.new_worktree(NEW_BRANCH);
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let refusal = new_refusal(&object, "worktree_path_exists");
    let shown = worktree.to_str().expect("a UTF-8 scratch path");
    assert_eq!(object.get("worktree"), Some(&json!(shown)), "worktree");
    let message = refusal["message"].as_str().expect("a message");
    assert!(message.contains(shown), "message: {message}");
    assert!(
        !contract.has_ref("refs/heads/feature/x"),
        "feature/x exists"
    );
    assert!(
        !contract.has_ref("refs/wsx/new/feature/x"),
        "refs/wsx/new/feature/x exists"
    );
    assert_eq!(
        fs::read(worktree.join("keep.txt")).expect("read keep.txt"),
        b"mine\n",
        "keep.txt"
    );
}

/// With the base remote's URL pointing at a missing directory, sync's fetch
/// fails: `wsx new --json feature/x` reports sync `failed` with kind
/// `git_failed`, warns on a `wsx new: ` line naming the failed fetch and
/// creates the branch and its record at the workspace tip as it stands,
/// exit 0.
#[test]
fn new_continues_after_a_failed_fetch() {
    let mut contract = contract("new_fetch_failed");
    lose_origin(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let workspace = contract.tip("refs/heads/workspace/dev");
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_new_envelope(&object);
    assert_eq!(object.get("outcome"), Some(&json!("created")), "outcome");
    assert_eq!(object["sync"]["outcome"], json!("failed"), "sync outcome");
    assert_eq!(object["sync"]["kind"], json!("git_failed"), "sync kind");
    let err = stderr(&output);
    assert!(
        err.lines()
            .any(|line| line.starts_with("wsx new: ") && line.contains("fetch")),
        "no wsx new line names the failed fetch: {err}"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), workspace, "feature/x");
    assert_eq!(
        contract.tip("refs/wsx/new/feature/x"),
        workspace,
        "the record"
    );
}

/// A kept ref inside sync's record name (`refs/wsx/synced/workspace/dev/x`)
/// makes sync fail `record_blocked` after it fetched: `wsx new --json
/// feature/x` stops with sync's error, exit 5, and creates nothing.
#[test]
fn new_stops_when_sync_fails_otherwise() {
    let mut contract = contract("new_sync_failed");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["update-ref", "refs/wsx/synced/workspace/dev/x", "HEAD"]);
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(5), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("command"), Some(&json!("new")), "command");
    let error = failure(&object);
    assert_eq!(error.get("kind"), Some(&json!("record_blocked")), "kind");
    contract.assert_nothing_created();
}

/// D-05 end to end: no `wsx.sourceBranch` and one candidate,
/// `workspace/dev`. `wsx new --no-sync workspace/x` records the branch it
/// makes, so `wsx check --json` still infers `workspace/dev`. Control:
/// `new_branch_without_its_record_is_a_candidate`.
#[test]
fn new_under_workspace_is_not_a_candidate() {
    let contract = contract("new_not_a_candidate");
    contract.unset_source_branch();
    let new = contract.wsx(&["new", "--no-sync", "workspace/x"]);
    assert_eq!(new.status.code(), Some(0), "stderr: {}", stderr(&new));
    let output = contract.wsx(&["check", "--json"]);
    let code = output.status.code();
    assert!(
        matches!(code, Some(0 | 1)),
        "check exited {code:?}, stderr: {}",
        stderr(&output)
    );
    let object = one_object(&output);
    assert_eq!(object.get("configured"), Some(&json!(false)));
    assert_eq!(object["workspace"]["branch"], json!("workspace/dev"));
}

/// The same as `new_under_workspace_is_not_a_candidate`, then
/// `refs/wsx/new/workspace/x` deleted: `workspace/x` is a candidate again,
/// so `wsx check --json` exits 3 with `workspace_candidates` naming both.
#[test]
fn new_branch_without_its_record_is_a_candidate() {
    let contract = contract("new_unrecorded_candidate");
    contract.unset_source_branch();
    let new = contract.wsx(&["new", "--no-sync", "workspace/x"]);
    assert_eq!(new.status.code(), Some(0), "stderr: {}", stderr(&new));
    contract.git(&["update-ref", "-d", "refs/wsx/new/workspace/x"]);
    let output = contract.wsx(&["check", "--json"]);
    assert_eq!(output.status.code(), Some(3), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let error = failure(&object);
    assert_eq!(error.get("kind"), Some(&json!("workspace_candidates")));
    let message = error["message"].as_str().expect("message is a string");
    assert!(message.contains("workspace/dev"), "message: {message}");
    assert!(message.contains("workspace/x"), "message: {message}");
}

/// While another sync holds the sync lock, sync refuses
/// `sync_in_progress`: `wsx new --json feature/x` reports the refusal in
/// `sync` and creates the branch at the workspace tip as it stands, before
/// `origin/develop`'s new commit, exit 0.
#[test]
fn new_continues_while_another_sync_holds_the_lock() {
    let mut contract = contract("new_sync_locked");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let workspace = contract.tip("refs/heads/workspace/dev");
    let _lock = hold_sync_lock(&contract.fixture.checkout(WORK), &contract.fixture.env);
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_new_envelope(&object);
    assert_eq!(object.get("outcome"), Some(&json!("created")), "outcome");
    assert_eq!(object["sync"]["outcome"], json!("refused"), "sync outcome");
    assert_eq!(
        object["sync"]["kind"],
        json!("sync_in_progress"),
        "sync kind"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), workspace, "feature/x");
}

impl Contract {
    /// Every ref under `refs/` with the commit it names, one per line, from
    /// `git for-each-ref`.
    fn all_refs(&self) -> String {
        let listed = self.git(&["for-each-ref", "--format=%(refname) %(objectname)", "refs/"]);
        String::from_utf8(listed).expect("for-each-ref prints UTF-8 names here")
    }

    /// Runs `wsx <args>` in `work`, requires exit 0 and returns its one
    /// JSON object, its envelope checked.
    fn new_object(&self, args: &[&str]) -> Map<String, Value> {
        let output = self.wsx(args);
        assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
        let object = one_object(&output);
        assert_new_envelope(&object);
        object
    }

    /// The workspace branch gains `path` as `content` in a plain commit of
    /// its own, made in `work`. Only `path` is staged: `git add --all` there
    /// would stage a branch's worktree under `.worktrees/` as an embedded
    /// repository.
    fn workspace_commit(&mut self, path: &str, content: &[u8]) {
        self.fixture
            .write(WORK, path.as_bytes(), content)
            .unwrap_or_else(|err| panic!("{err}"));
        self.git(&["add", "--", path]);
        self.fixture
            .git_tick(
                WORK,
                ["commit", "--quiet", "-m", "chore(ws): add a shared file"],
            )
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// The subject of the newest entry of `full_ref`'s reflog.
    fn newest_reflog_subject(&self, full_ref: &str) -> String {
        let subject = self.git(&["log", "-g", "-n", "1", "--format=%gs", full_ref]);
        String::from_utf8(subject)
            .expect("a UTF-8 reflog subject")
            .trim_end()
            .to_owned()
    }

    /// `started_feature` adding `RM_FILE`, which the user then merges into
    /// the workspace branch by hand (a fast-forward of `workspace/dev`),
    /// before the workspace branch gains `WORKSPACE_FILE`: `feature/x`'s tip
    /// is an ancestor of the workspace tip and is not its record. Returns
    /// the record's value.
    fn started_feature_merged_by_hand(&mut self) -> String {
        self.started_feature(RM_FILE.0, RM_FILE.1);
        let record = self.tip(NEW_RECORD);
        self.git(&["merge", "--ff-only", "--quiet", NEW_BRANCH]);
        self.workspace_commit(WORKSPACE_FILE, b"x\n");
        record
    }

    /// `started_feature` adding `RM_FILE`, then `wsx land feature/x`:
    /// the workspace branch holds the branch's tip; nothing reaches the
    /// remote.
    fn landed_in_the_workspace(&mut self) {
        self.started_feature(RM_FILE.0, RM_FILE.1);
        self.land(NEW_BRANCH, 0);
    }

    /// A second clone pushes `RM_FILE` to the remote's develop as one
    /// squash commit, and `wsx sync` merges it.
    fn squash_lands_upstream(&mut self) {
        self.squash_lands_upstream_files(&[RM_FILE]);
    }

    /// A second clone pushes every one of `files`, `(path, content)`, to
    /// the remote's develop as one squash commit, and `wsx sync` merges it.
    fn squash_lands_upstream_files(&mut self, files: &[(&[u8], &[u8])]) {
        self.fixture
            .advance_remote("origin", "develop", |fixture, clone| {
                for (path, content) in files {
                    fixture.write(clone, path, content)?;
                }
                fixture.commit(clone, b"feat: add n (#1)\n")
            })
            .unwrap_or_else(|err| panic!("{err}"));
        self.synced();
    }

    /// `landed_in_the_workspace`, `wsx update feature/x` (outcome
    /// `merged`), a later commit of the branch's own adding `LATER_FILE`,
    /// then `wsx land feature/x` again; nothing reaches the remote.
    fn landed_around_an_update(&mut self) {
        self.landed_in_the_workspace();
        let (object, _) = self.update(NEW_BRANCH, 0);
        assert_eq!(object["outcome"], json!("merged"), "update outcome");
        let checkout = feature_checkout();
        self.fixture
            .write(&checkout, LATER_FILE.0, LATER_FILE.1)
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(&checkout, b"feat: continue the work\n")
            .unwrap_or_else(|err| panic!("{err}"));
        self.land(NEW_BRANCH, 0);
    }

    /// `feature/x` adding `RM_FILE` and `feature/y` adding `src/y.txt`,
    /// both made by `wsx new` from the same workspace commit (their records
    /// are equal), then `wsx land feature/y` and `wsx land feature/x`.
    fn two_features_from_one_workspace_commit(&mut self) {
        self.started_feature(RM_FILE.0, RM_FILE.1);
        self.new_object(&["new", "--no-sync", "--json", "feature/y"]);
        assert_eq!(
            self.tip("refs/wsx/new/feature/y"),
            self.tip(NEW_RECORD),
            "feature/y's record"
        );
        let y = format!("{WORK}/.worktrees/feature/y");
        self.fixture
            .write(&y, b"src/y.txt", b"y\n")
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(&y, b"feat: add y\n")
            .unwrap_or_else(|err| panic!("{err}"));
        self.land("feature/y", 0);
        self.land(NEW_BRANCH, 0);
    }

    /// Fails the test unless `wsx rm feature/x` exits 1, refusal
    /// `not_landed` whose `paths` are exactly `paths`, and the branch, its
    /// record and its worktree are kept.
    fn assert_rm_refuses_exactly(&self, paths: &[&str]) {
        let (object, _) = self.rm(NEW_BRANCH, 1);
        let refusal = rm_refusal(&object);
        assert_eq!(refusal["kind"], json!("not_landed"), "kind");
        assert_eq!(refusal["paths"], json!(paths), "paths");
        self.assert_kept(NEW_BRANCH);
    }
}

/// The fixture checkout name of `feature/x`'s worktree, for writing and
/// committing there.
fn feature_checkout() -> String {
    format!("{WORK}/.worktrees/{NEW_BRANCH}")
}

/// `origin/develop` gains a commit changing the tracked `src/a.txt`.
fn advance_develop_changing_a(fixture: &mut Fixture) -> Result<(), String> {
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, b"src/a.txt", b"a, changed upstream\n")?;
        fixture.commit(clone, b"feat: change a\n")
    })
}

/// Running `wsx new --no-sync feature/x` a second time reports the
/// worktree the first run made, outcome `existing` with `branch_state`
/// `up_to_date`, exit 0, and changes no ref.
#[test]
fn new_rerun_reports_the_existing_worktree() {
    let contract = contract("new_rerun_existing");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let refs = contract.all_refs();
    let output = contract.wsx(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_new_envelope(&object);
    let worktree = contract.new_worktree(NEW_BRANCH);
    assert_eq!(object.get("outcome"), Some(&json!("existing")), "outcome");
    assert_eq!(
        object.get("worktree"),
        Some(&json!(worktree.to_str().expect("a UTF-8 scratch path"))),
        "worktree"
    );
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("up_to_date")),
        "branch_state"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the re-run");
}

/// With `origin/develop` advanced after the first run, the re-run syncs and
/// fast-forwards `feature/x`, which has no commits of its own, to the
/// synced workspace tip: `branch_state` `fast_forwarded`, the advance's
/// file in the worktree.
#[test]
fn new_rerun_fast_forwards_a_branch_without_own_commits() {
    let mut contract = contract("new_rerun_ff");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let object = contract.new_object(&["new", "--json", NEW_BRANCH]);
    assert_eq!(object.get("outcome"), Some(&json!("existing")), "outcome");
    assert_eq!(object["sync"]["outcome"], json!("merged"), "sync");
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("fast_forwarded")),
        "branch_state"
    );
    let workspace = contract.tip("refs/heads/workspace/dev");
    assert_eq!(contract.tip("refs/heads/feature/x"), workspace, "feature/x");
    assert_eq!(object.get("tip"), Some(&json!(workspace)), "tip");
    let b_file = contract
        .new_worktree(NEW_BRANCH)
        .join(OsStr::from_bytes(B_FILE.0));
    assert_eq!(
        fs::read(&b_file).unwrap_or_else(|err| panic!("read {}: {err}", b_file.display())),
        B_FILE.1,
        "the advance's file in the worktree"
    );
}

/// With a commit of its own in `feature/x` and the workspace advanced, the
/// re-run leaves the branch as it is: `branch_state` `started`, exit 0.
#[test]
fn new_rerun_leaves_a_started_branch() {
    let mut contract = contract("new_rerun_started");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let checkout = feature_checkout();
    contract
        .fixture
        .write(&checkout, b"src/mine.txt", b"mine\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract
        .fixture
        .commit(&checkout, b"feat: start the work\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let started = contract.tip("refs/heads/feature/x");
    let record = contract.tip(NEW_RECORD);
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let object = contract.new_object(&["new", "--json", NEW_BRANCH]);
    assert_eq!(object.get("outcome"), Some(&json!("existing")), "outcome");
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("started")),
        "branch_state"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), started, "feature/x");
    assert_eq!(contract.tip(NEW_RECORD), record, "the record");
}

/// `feature/x` with no commits of its own and the workspace branch a plain
/// commit ahead: the re-run fast-forwards it (`branch_state`
/// `fast_forwarded`) and moves its record with it, so the JSON `record` and
/// `refs/wsx/new/feature/x` both name the workspace tip.
#[test]
fn new_rerun_moves_the_record_to_the_tip_it_fast_forwards_to() {
    let mut contract = contract("new_rerun_moves_record");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    contract.workspace_commit(WORKSPACE_FILE, b"x\n");
    let object = contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("fast_forwarded")),
        "branch_state"
    );
    let workspace = contract.tip("refs/heads/workspace/dev");
    assert_eq!(object.get("record"), Some(&json!(workspace)), "record");
    assert_eq!(contract.tip(NEW_RECORD), workspace, "the record ref");
}

/// The same history with `feature/x`'s record deleted before the workspace
/// commit: the re-run fast-forwards the branch and writes its record at the
/// workspace tip, the commit it was fast-forwarded to, with the record
/// move's reflog subject.
#[test]
fn new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to() {
    let mut contract = contract("new_rerun_records_at_ff");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    contract.git(&["update-ref", "-d", NEW_RECORD]);
    contract.workspace_commit(WORKSPACE_FILE, b"x\n");
    let object = contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("fast_forwarded")),
        "branch_state"
    );
    let workspace = contract.tip("refs/heads/workspace/dev");
    assert_eq!(object.get("record"), Some(&json!(workspace)), "record");
    assert_eq!(contract.tip(NEW_RECORD), workspace, "the record ref");
    assert_eq!(
        contract.newest_reflog_subject(NEW_RECORD),
        RECORD_MOVE_REASON,
        "the record's newest reflog subject"
    );
}

/// `feature/x` with a commit of its own that the user merged into the
/// workspace branch by hand, and the workspace branch a plain commit ahead:
/// its tip is not its record, so the re-run leaves the branch as it is
/// (`branch_state` `started`, D-31) with its record, in the JSON and the
/// ref, at the commit it was made from, and `wsx rm` refuses `not_landed`
/// naming exactly the branch's own file.
#[test]
fn new_rerun_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand() {
    let mut contract = contract("new_rerun_keeps_record");
    let record = contract.started_feature_merged_by_hand();
    let started = contract.tip("refs/heads/feature/x");
    let object = contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("started")),
        "branch_state"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), started, "feature/x");
    assert_eq!(object.get("record"), Some(&json!(record)), "record");
    assert_eq!(contract.tip(NEW_RECORD), record, "the record ref");
    contract.assert_rm_refuses_exactly(&["src/n.txt"]);
}

/// `feature/x` with a commit of its own adding `RM_FILE`, landed into the
/// workspace branch by `wsx land`: the workspace tip contains the branch
/// tip, which is not its record, so a `wsx new` re-run reports `existing`
/// with `branch_state` `started` (D-31) and leaves the branch, the JSON
/// `record` and `refs/wsx/new/feature/x` where they were.
#[test]
fn new_rerun_leaves_a_branch_the_workspace_already_contains() {
    let mut contract = contract("new_rerun_leaves_contained");
    contract.landed_in_the_workspace();
    let started = contract.tip("refs/heads/feature/x");
    let record = contract.tip(NEW_RECORD);
    let object = contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    assert_eq!(object.get("outcome"), Some(&json!("existing")), "outcome");
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("started")),
        "branch_state"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), started, "feature/x");
    assert_eq!(object.get("record"), Some(&json!(record)), "record");
    assert_eq!(contract.tip(NEW_RECORD), record, "the record ref");
}

/// `feature/x` landed into the workspace branch by `wsx land`, then a `wsx
/// new` re-run, with `src/n.txt` not on origin/develop: `wsx rm` exits 1,
/// refusal `not_landed` whose paths are exactly `src/n.txt`, and removes
/// nothing.
#[test]
fn rm_refuses_an_unlanded_change_after_land_and_a_new_rerun() {
    let mut contract = contract("rm_land_rerun");
    contract.landed_in_the_workspace();
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    contract.assert_rm_refuses_exactly(&["src/n.txt"]);
}

/// The history of `rm_refuses_an_unlanded_change_after_land_and_a_new_rerun`
/// with `src/n.txt` then squash-landed on origin/develop and synced: `wsx
/// rm` exits 0, outcome `removed`, landed `content`, and the branch, its
/// record and its worktree are gone.
#[test]
fn rm_removes_a_squash_landed_branch_after_land_and_a_new_rerun() {
    let mut contract = contract("rm_squash_land_rerun");
    contract.landed_in_the_workspace();
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    contract.squash_lands_upstream();
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    contract.assert_removed(NEW_BRANCH);
}

/// With no commits of its own but an uncommitted edit to `src/a.txt`,
/// which the advance also changes, git refuses the fast-forward: the
/// re-run reports `branch_state` `not_fast_forwarded`, exit 0, warns with
/// git's reason on a `wsx new: ` line and leaves the tip and the edit.
#[test]
fn new_rerun_reports_a_refused_fast_forward() {
    let mut contract = contract("new_rerun_refused_ff");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let before = contract.tip("refs/heads/feature/x");
    advance_develop_changing_a(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    let edit: &[u8] = b"my uncommitted edit\n";
    contract
        .fixture
        .write(&feature_checkout(), b"src/a.txt", edit)
        .unwrap_or_else(|err| panic!("{err}"));
    let output = contract.wsx(&["new", "--json", NEW_BRANCH]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("outcome"), Some(&json!("existing")), "outcome");
    assert_eq!(object["sync"]["outcome"], json!("merged"), "sync");
    assert_eq!(
        object.get("branch_state"),
        Some(&json!("not_fast_forwarded")),
        "branch_state"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), before, "feature/x");
    let err = stderr(&output);
    assert!(
        err.lines()
            .any(|line| line.starts_with("wsx new: ") && line.contains("would be overwritten")),
        "stderr: {err}"
    );
    let a_file = contract.new_worktree(NEW_BRANCH).join("src/a.txt");
    assert_eq!(
        fs::read(&a_file).unwrap_or_else(|err| panic!("read {}: {err}", a_file.display())),
        edit,
        "the uncommitted edit"
    );
}

impl Contract {
    /// The full ref `HEAD` names in `worktree`, from `git symbolic-ref HEAD`
    /// run there.
    fn head_ref(&self, worktree: &Path) -> String {
        let path = worktree.to_str().expect("a UTF-8 scratch path");
        let out = self.git(&["-C", path, "symbolic-ref", "HEAD"]);
        String::from_utf8(out)
            .expect("symbolic-ref prints a UTF-8 name here")
            .trim_end()
            .to_owned()
    }

    /// The commit `HEAD` names in `worktree`, as hex.
    fn head_tip(&self, worktree: &Path) -> String {
        let path = worktree.to_str().expect("a UTF-8 scratch path");
        let out = self.git(&["-C", path, "rev-parse", "--verify", "HEAD"]);
        String::from_utf8(out)
            .expect("rev-parse prints hex")
            .trim_end()
            .to_owned()
    }
}

/// A branch `feature/y` made by hand at the workspace tip's parent, with no
/// worktree and no record: `wsx new --no-sync feature/y` attaches it,
/// outcome `attached`, its worktree at `.worktrees/feature/y` on
/// `refs/heads/feature/y`, and records it at the merge base of the branch
/// and the workspace tip.
#[test]
fn new_attaches_an_existing_branch_without_a_worktree() {
    let contract = contract("new_attach");
    contract.git(&["branch", "feature/y", "workspace/dev^"]);
    let parent = contract.tip("refs/heads/feature/y");
    let output = contract.wsx(&["new", "--no-sync", "--json", "feature/y"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_new_envelope(&object);
    assert_eq!(object.get("outcome"), Some(&json!("attached")), "outcome");
    let worktree = contract.new_worktree("feature/y");
    assert_eq!(
        object.get("worktree"),
        Some(&json!(worktree.to_str().expect("a UTF-8 scratch path"))),
        "worktree"
    );
    assert_eq!(contract.head_ref(&worktree), "refs/heads/feature/y", "HEAD");
    assert_eq!(contract.tip("refs/heads/feature/y"), parent, "feature/y");
    assert_eq!(contract.tip("refs/wsx/new/feature/y"), parent, "the record");
    assert_eq!(object.get("record"), Some(&json!(parent)), "record");
}

/// A branch `feature/z` and a tag `feature/z` on different commits: the
/// attached worktree is on `refs/heads/feature/z`, at the branch's commit.
#[test]
fn new_attaches_the_branch_not_a_same_named_tag() {
    let contract = contract("new_attach_not_tag");
    contract.git(&["branch", "feature/z", "workspace/dev^"]);
    contract.git(&["tag", "feature/z", "workspace/dev"]);
    let branch = contract.tip("refs/heads/feature/z");
    assert_ne!(branch, contract.tip("refs/tags/feature/z"), "the fixture");
    let output = contract.wsx(&["new", "--no-sync", "--json", "feature/z"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("outcome"), Some(&json!("attached")), "outcome");
    let worktree = contract.new_worktree("feature/z");
    assert_eq!(contract.head_ref(&worktree), "refs/heads/feature/z", "HEAD");
    assert_eq!(contract.head_tip(&worktree), branch, "HEAD's commit");
}

/// A worktree made by hand with `git worktree add -b feature/w`, so no
/// record: `wsx new --no-sync feature/w` reports it `existing` and records
/// it at the merge base of the branch and the workspace tip; a second run
/// leaves that record as it is.
#[test]
fn new_records_an_existing_unrecorded_worktree() {
    let contract = contract("new_record_existing");
    contract.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        "feature/w",
        ".worktrees/w",
        "workspace/dev",
    ]);
    let workspace = contract.tip("refs/heads/workspace/dev");
    let first = contract.new_object(&["new", "--no-sync", "--json", "feature/w"]);
    assert_eq!(first.get("outcome"), Some(&json!("existing")), "outcome");
    assert_eq!(first.get("record"), Some(&json!(workspace)), "record");
    assert_eq!(
        contract.tip("refs/wsx/new/feature/w"),
        workspace,
        "the record"
    );
    let refs = contract.all_refs();
    let second = contract.new_object(&["new", "--no-sync", "--json", "feature/w"]);
    assert_eq!(second.get("outcome"), Some(&json!("existing")), "outcome");
    assert_eq!(second.get("record"), Some(&json!(workspace)), "record");
    assert_eq!(contract.all_refs(), refs, "the refs after the second run");
}

/// `wsx new --no-sync --json` with the operand `feature/` followed by the
/// byte FF, which is not UTF-8: exit 0, the worktree directory's name holds
/// that byte, `refs/wsx/new/` followed by the same bytes exists, and the
/// JSON `branch` is the hex of those bytes.
#[test]
fn new_keeps_a_non_utf8_branch_name_byte_for_byte() {
    let contract = contract("new_non_utf8");
    let branch: &[u8] = b"feature/\xff";
    let argv = [
        OsString::from("new"),
        OsString::from("--no-sync"),
        OsString::from("--json"),
        OsString::from_vec(branch.to_vec()),
    ];
    let output = contract.run_wsx(&argv, &CaseInput::default());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("outcome"), Some(&json!("created")), "outcome");
    assert_eq!(
        object.get("branch"),
        Some(&json!({"hex": "666561747572652fff"})),
        "branch"
    );
    let worktree = contract
        .new_worktree("feature")
        .join(OsStr::from_bytes(b"\xff"));
    assert!(
        worktree.is_dir(),
        "{} is not a directory",
        worktree.display()
    );
    let record = [b"refs/wsx/new/".as_slice(), branch].concat();
    let shown = contract
        .fixture
        .git(
            WORK,
            [
                OsStr::new("show-ref"),
                OsStr::new("--verify"),
                OsStr::new("--quiet"),
                OsStr::from_bytes(&record),
            ],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(shown.status.code(), Some(0), "the record ref exists");
}

/// `wsx new --no-sync feature/y` run from inside `feature/x`'s worktree
/// puts the new worktree under the main worktree's root,
/// `<work>/.worktrees/feature/y`, not under the worktree it ran in.
#[test]
fn new_from_a_linked_worktree_uses_the_main_root() {
    let contract = contract("new_from_linked");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let linked = contract.new_worktree(NEW_BRANCH);
    let argv: Vec<OsString> = ["new", "--no-sync", "--json", "feature/y"]
        .into_iter()
        .map(OsString::from)
        .collect();
    let output = run_wsx_in(&linked, &contract.fixture.env, &argv, &CaseInput::default());
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    let expected = contract.new_worktree("feature/y");
    assert_eq!(
        object.get("worktree"),
        Some(&json!(expected.to_str().expect("a UTF-8 scratch path"))),
        "worktree"
    );
    assert!(
        expected.is_dir(),
        "{} is not a directory",
        expected.display()
    );
}

// ------------------------------------------------------------ wsx update

/// The message of update's merge into `feature/x` (D-19).
const UPDATE_MESSAGE: &str = "chore: sync workspace/dev into feature/x";

impl Contract {
    /// `wsx new --no-sync feature/x`, then a commit of its own in its
    /// worktree changing `path` to `content`.
    fn started_feature(&mut self, path: &[u8], content: &[u8]) {
        self.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
        let checkout = feature_checkout();
        self.fixture
            .write(&checkout, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(&checkout, b"feat: start the work\n")
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// `wsx sync` in `work`, required to exit 0.
    fn synced(&self) {
        let output = self.wsx(&["sync"]);
        assert_eq!(output.status.code(), Some(0), "sync: {}", stderr(&output));
    }

    /// `wsx update --json <branch>` in `work`, required to exit `exit`: its
    /// one JSON object with the update envelope checked, and its stderr.
    fn update(&self, branch: &str, exit: i32) -> (Map<String, Value>, String) {
        let output = self.wsx(&["update", "--json", branch]);
        assert_eq!(
            output.status.code(),
            Some(exit),
            "stderr: {}",
            stderr(&output)
        );
        let object = one_object(&output);
        assert_eq!(object.get("command"), Some(&json!("update")), "command");
        assert_eq!(
            object.get("schema_version"),
            Some(&json!(1)),
            "schema_version"
        );
        (object, stderr(&output))
    }

    /// The tips of `workspace/dev` and `feature/x`.
    fn update_tips(&self) -> (String, String) {
        (
            self.tip("refs/heads/workspace/dev"),
            self.tip("refs/heads/feature/x"),
        )
    }
}

/// The `wsx update` cases, for `name` prefixes: merged into a started
/// branch, fast-forwarded and up to date (a branch without commits of its
/// own), refused (a branch without a worktree) and not configured (two
/// workspace candidates).
fn update_cases(prefix: &str) -> Vec<NamedCase> {
    let mut merged = contract(&format!("{prefix}_update_merged"));
    merged.started_feature(b"src/mine.txt", b"mine\n");
    advance_develop(&mut merged.fixture).unwrap_or_else(|err| panic!("{err}"));
    merged.synced();
    let mut fast_forwarded = contract(&format!("{prefix}_update_fast_forwarded"));
    fast_forwarded.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    advance_develop(&mut fast_forwarded.fixture).unwrap_or_else(|err| panic!("{err}"));
    fast_forwarded.synced();
    let up_to_date = contract(&format!("{prefix}_update_up_to_date"));
    up_to_date.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let refused = contract(&format!("{prefix}_update_refused"));
    refused.git(&["branch", "feature/y", "workspace/dev"]);
    let branch = |name: &str| CaseInput {
        args: vec![OsString::from(name)],
        ..CaseInput::default()
    };
    vec![
        (
            "merged",
            JsonCase {
                input: branch(NEW_BRANCH),
                also: Some(update_merged),
                ..JsonCase::new(merged, 0)
            },
        ),
        (
            "fast_forwarded",
            JsonCase {
                input: branch(NEW_BRANCH),
                also: Some(update_fast_forwarded),
                ..JsonCase::new(fast_forwarded, 0)
            },
        ),
        (
            "up_to_date",
            JsonCase {
                input: branch(NEW_BRANCH),
                also: Some(update_up_to_date),
                ..JsonCase::new(up_to_date, 0)
            },
        ),
        (
            "refused",
            JsonCase {
                input: branch("feature/y"),
                also: Some(update_refused_not_checked_out),
                ..JsonCase::new(refused, 1)
            },
        ),
        (
            "not_configured",
            JsonCase {
                input: branch(NEW_BRANCH),
                kind: Some("workspace_candidates"),
                ..JsonCase::new(
                    two_candidates(&format!("{prefix}_update_not_configured")),
                    3,
                )
            },
        ),
    ]
}

/// `object` merged the workspace branch into the branch.
fn update_merged(object: &Value) {
    assert_eq!(object["outcome"], json!("merged"), "outcome");
    assert_eq!(object["merge_commit"], object["tip"], "merge_commit");
}

/// `object` fast-forwarded the branch to the workspace tip.
fn update_fast_forwarded(object: &Value) {
    assert_eq!(object["outcome"], json!("fast_forwarded"), "outcome");
    assert_eq!(object["tip"], object["workspace_tip"], "tip");
}

/// `object` found the branch at the workspace tip.
fn update_up_to_date(object: &Value) {
    assert_eq!(object["outcome"], json!("up_to_date"), "outcome");
    assert_eq!(object["tip"], object["previous_tip"], "tip");
}

/// `object` refused a branch no worktree has checked out.
fn update_refused_not_checked_out(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("not_checked_out"), "kind");
    assert_eq!(object["worktree"], Value::Null, "worktree");
}

/// `object`'s refusal kind, after checking the outcome is `refused`.
fn update_refusal(object: &Map<String, Value>) -> &Value {
    assert_eq!(object.get("outcome"), Some(&json!("refused")), "outcome");
    &object["refusal"]
}

/// With a commit of its own in `feature/x` and the workspace advanced by a
/// sync, `wsx update --json feature/x` merges `workspace/dev` into it:
/// exit 0, outcome `merged`, the merge commit's parents the previous
/// branch tip then the workspace tip, and its message the fixed one.
#[test]
fn update_merges_the_workspace_branch_into_a_started_branch() {
    let mut contract = contract("update_merges");
    contract.started_feature(b"src/mine.txt", b"mine\n");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let (workspace, started) = contract.update_tips();
    let (object, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("merged")), "outcome");
    let merge = contract.tip("refs/heads/feature/x");
    assert_eq!(
        object.get("merge_commit"),
        Some(&json!(merge)),
        "merge_commit"
    );
    let parents = String::from_utf8(contract.git(&["rev-list", "--parents", "-n", "1", &merge]))
        .expect("rev-list prints hex");
    assert_eq!(
        parents.trim_end(),
        format!("{merge} {started} {workspace}"),
        "the merge's parents"
    );
    let message = contract.git(&["log", "-1", "--format=%B", &merge]);
    assert_eq!(
        String::from_utf8_lossy(&message).trim_end(),
        UPDATE_MESSAGE,
        "the merge's message"
    );
}

/// `feature/x` and the workspace change `src/a.txt` differently: `wsx
/// update` run from the main worktree exits 1, refusal `merge_conflict`,
/// `aborted` false, the path listed; the merge is left in `feature/x`'s
/// worktree (`MERGE_HEAD`), and stderr names that worktree and both git
/// commands.
#[test]
fn update_leaves_a_conflict_in_the_branch_worktree() {
    let mut contract = contract("update_conflict");
    contract.started_feature(b"src/a.txt", b"a, changed on the branch\n");
    advance_develop_changing_a(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let (object, err) = contract.update(NEW_BRANCH, 1);
    let refusal = update_refusal(&object);
    assert_eq!(refusal["kind"], json!("merge_conflict"), "kind");
    assert_eq!(refusal["aborted"], json!(false), "aborted");
    assert_eq!(refusal["paths"], json!(["src/a.txt"]), "paths");
    let merge_head = contract
        .fixture
        .git(
            &feature_checkout(),
            ["rev-parse", "--quiet", "--verify", "MERGE_HEAD"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(merge_head.status.code(), Some(0), "MERGE_HEAD in feature/x");
    let worktree = contract.new_worktree(NEW_BRANCH);
    let worktree = worktree.to_str().expect("a UTF-8 scratch path");
    assert!(err.contains(worktree), "stderr names the worktree: {err}");
    assert!(err.contains("git merge --continue"), "stderr: {err}");
    assert!(err.contains("git merge --abort"), "stderr: {err}");
}

/// An uncommitted edit to `src/a.txt` in `feature/x`'s worktree: `wsx
/// update` exits 1, refusal `dirty_worktree` naming the path, and neither
/// tip moves.
#[test]
fn update_refuses_a_dirty_branch_worktree() {
    let mut contract = contract("update_dirty");
    contract.started_feature(b"src/mine.txt", b"mine\n");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    contract
        .fixture
        .write(&feature_checkout(), b"src/a.txt", b"my uncommitted edit\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let tips = contract.update_tips();
    let (object, _) = contract.update(NEW_BRANCH, 1);
    let refusal = update_refusal(&object);
    assert_eq!(refusal["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(refusal["paths"], json!(["src/a.txt"]), "paths");
    assert_eq!(contract.update_tips(), tips, "the tips");
}

/// `feature/x`'s worktree stopped in a `git rebase` (an `--exec` step that
/// fails): `wsx update` exits 1, refusal `dirty_worktree` whose message
/// names the rebase, and neither tip moves.
#[test]
fn update_refuses_a_branch_worktree_mid_rebase() {
    let mut contract = contract("update_mid_rebase");
    contract.started_feature(b"src/mine.txt", b"mine\n");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let rebase = contract
        .fixture
        .git(&feature_checkout(), ["rebase", "--exec", "false", "HEAD~1"])
        .unwrap_or_else(|err| panic!("{err}"));
    assert_ne!(rebase.status.code(), Some(0), "the rebase stopped");
    let tips = contract.update_tips();
    let (object, _) = contract.update(NEW_BRANCH, 1);
    let refusal = update_refusal(&object);
    assert_eq!(refusal["kind"], json!("dirty_worktree"), "kind");
    let message = refusal["message"].as_str().expect("message is a string");
    assert!(message.contains("rebase"), "message: {message}");
    assert_eq!(contract.update_tips(), tips, "the tips");
}

/// A branch `feature/y` made with `git branch`, so no worktree: `wsx
/// update` exits 1, refusal `not_checked_out`, its fix `wsx new feature/y`.
#[test]
fn update_refuses_a_branch_without_a_worktree() {
    let contract = contract("update_not_checked_out");
    contract.git(&["branch", "feature/y", "workspace/dev^"]);
    let (object, _) = contract.update("feature/y", 1);
    let refusal = update_refusal(&object);
    assert_eq!(refusal["kind"], json!("not_checked_out"), "kind");
    assert_eq!(refusal["fix"], json!("wsx new feature/y"), "fix");
}

/// With no commits of its own in `feature/x` and the workspace advanced by
/// a sync, `wsx update` fast-forwards it: exit 0, outcome
/// `fast_forwarded`, `merge_commit` null, `feature/x` at the workspace tip.
#[test]
fn update_fast_forwards_a_branch_without_own_commits() {
    let mut contract = contract("update_fast_forward");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let (object, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(
        object.get("outcome"),
        Some(&json!("fast_forwarded")),
        "outcome"
    );
    assert_eq!(
        object.get("merge_commit"),
        Some(&Value::Null),
        "merge_commit"
    );
    let (workspace, feature) = contract.update_tips();
    assert_eq!(feature, workspace, "feature/x");
}

/// `feature/x` with no commits of its own and the workspace branch a plain
/// commit ahead: `wsx update` fast-forwards it (outcome `fast_forwarded`)
/// and moves its record to the workspace tip, and the record's newest
/// reflog subject says why.
#[test]
fn update_moves_the_record_to_the_workspace_tip_and_logs_why() {
    let mut contract = contract("update_moves_record");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    contract.workspace_commit(WORKSPACE_FILE, b"x\n");
    let (object, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(
        object.get("outcome"),
        Some(&json!("fast_forwarded")),
        "outcome"
    );
    assert_eq!(
        contract.tip(NEW_RECORD),
        contract.tip("refs/heads/workspace/dev"),
        "the record"
    );
    assert_eq!(
        contract.newest_reflog_subject(NEW_RECORD),
        RECORD_MOVE_REASON,
        "the record's newest reflog subject"
    );
}

/// `feature/x` with a commit of its own that the user merged into the
/// workspace branch by hand, and the workspace branch a plain commit ahead:
/// its tip is not its record, so `wsx update` merges the workspace tip into
/// it (outcome `merged`, D-31) and leaves its record at the commit it was
/// made from; after `wsx land`, `wsx rm` refuses `not_landed` naming
/// exactly the branch's own file.
#[test]
fn update_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand() {
    let mut contract = contract("update_keeps_record");
    let record = contract.started_feature_merged_by_hand();
    let (object, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("merged")), "outcome");
    assert_eq!(contract.tip(NEW_RECORD), record, "the record");
    contract.land(NEW_BRANCH, 0);
    contract.assert_rm_refuses_exactly(&["src/n.txt"]);
}

/// `feature/x` with a commit of its own adding `RM_FILE`, landed into the
/// workspace branch by `wsx land`: the workspace tip contains the branch
/// tip, which is not its record, so `wsx update` merges the workspace tip
/// into it (outcome `merged`, D-31): the merge commit is the branch's new
/// tip, its parents the branch tip then the workspace tip, and the record
/// is unchanged.
#[test]
fn update_merges_a_branch_the_workspace_already_contains() {
    let mut contract = contract("update_merges_contained");
    contract.landed_in_the_workspace();
    let (workspace, started) = contract.update_tips();
    let record = contract.tip(NEW_RECORD);
    let (object, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("merged")), "outcome");
    let merge = contract.tip("refs/heads/feature/x");
    assert_eq!(
        object.get("merge_commit"),
        Some(&json!(merge)),
        "merge_commit"
    );
    let parents = String::from_utf8(contract.git(&["rev-list", "--parents", "-n", "1", &merge]))
        .expect("rev-list prints hex");
    assert_eq!(
        parents.trim_end(),
        format!("{merge} {started} {workspace}"),
        "the merge's parents"
    );
    assert_eq!(contract.tip(NEW_RECORD), record, "the record");
}

/// `feature/x` with no commits of its own, its record deleted, and the
/// workspace branch a plain commit ahead: `wsx update` fast-forwards it
/// (outcome `fast_forwarded`) and writes no record, since records mark the
/// branches `wsx new` made.
#[test]
fn update_writes_no_record_for_an_unrecorded_branch() {
    let mut contract = contract("update_writes_no_record");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    contract.git(&["update-ref", "-d", NEW_RECORD]);
    contract.workspace_commit(WORKSPACE_FILE, b"x\n");
    let (object, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(
        object.get("outcome"),
        Some(&json!("fast_forwarded")),
        "outcome"
    );
    assert!(!contract.has_ref(NEW_RECORD), "feature/x's record");
}

/// Right after `wsx new`, `wsx update` finds the branch already holding
/// the workspace tip: exit 0, outcome `up_to_date`, no ref moved.
#[test]
fn update_of_an_up_to_date_branch_moves_nothing() {
    let contract = contract("update_up_to_date");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let refs = contract.all_refs();
    let (object, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("up_to_date")), "outcome");
    assert_eq!(contract.all_refs(), refs, "the refs after the update");
}

/// A tag `feature/t` and no branch of that name: `wsx update feature/t`
/// exits 1, refusal `no_such_branch`.
#[test]
fn update_reads_only_the_branch_ref() {
    let contract = contract("update_tag_only");
    contract.git(&["tag", "feature/t", "workspace/dev"]);
    let (object, _) = contract.update("feature/t", 1);
    let refusal = update_refusal(&object);
    assert_eq!(refusal["kind"], json!("no_such_branch"), "kind");
}

/// `wsx update workspace/dev` exits 1, refusal `protected_branch`, and no
/// ref moves.
#[test]
fn update_refuses_the_workspace_branch() {
    let mut contract = contract("update_workspace");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let refs = contract.all_refs();
    let (object, _) = contract.update("workspace/dev", 1);
    let refusal = update_refusal(&object);
    assert_eq!(refusal["kind"], json!("protected_branch"), "kind");
    assert_eq!(contract.all_refs(), refs, "the refs after the update");
}

/// `wsx update --json @{-1}` is a usage error: exit 2, one failure object
/// of kind `usage`.
#[test]
fn update_with_at_minus_one_is_a_usage_error() {
    let contract = contract("update_at_minus_one");
    let output = contract.wsx(&["update", "--json", "@{-1}"]);
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(failure(&object)["kind"], json!("usage"), "kind");
}

// -------------------------------------------------------------- wsx land

/// The message of land's merge of `feature/x` (D-19).
const LAND_MESSAGE: &str = "chore: land feature/x into workspace/dev";

impl Contract {
    /// `wsx land --json <branch>` in the fixture checkout `checkout`,
    /// required to exit `exit`: its one JSON object with the land envelope
    /// checked, and its stderr.
    fn land_in(&self, checkout: &str, branch: &str, exit: i32) -> (Map<String, Value>, String) {
        let output = command(WSX, &self.fixture.checkout(checkout), &self.fixture.env)
            .args(["land", "--json", branch])
            .output()
            .expect("spawn the wsx binary");
        assert_eq!(
            output.status.code(),
            Some(exit),
            "stderr: {}",
            stderr(&output)
        );
        let object = one_object(&output);
        assert_eq!(object.get("command"), Some(&json!("land")), "command");
        assert_eq!(
            object.get("schema_version"),
            Some(&json!(1)),
            "schema_version"
        );
        (object, stderr(&output))
    }

    /// `land_in` from `work`, the workspace worktree.
    fn land(&self, branch: &str, exit: i32) -> (Map<String, Value>, String) {
        self.land_in(WORK, branch, exit)
    }

    /// `git branch <branch> <start>` with a worktree at
    /// `.worktrees/<branch>`, then a commit of its own there changing
    /// `path` to `content`; no wsx record.
    fn branch_with_commit(&mut self, branch: &str, start: &str, path: &[u8], content: &[u8]) {
        self.git(&["branch", branch, start]);
        let dir = format!(".worktrees/{branch}");
        self.git(&["worktree", "add", "--quiet", &dir, branch]);
        let checkout = format!("{WORK}/{dir}");
        self.fixture
            .write(&checkout, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(&checkout, b"feat: start the work\n")
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// `work`'s index, one staged entry per line (`git ls-files --stage`).
    fn index(&self) -> String {
        String::from_utf8(self.git(&["ls-files", "--stage"])).expect("UTF-8 paths here")
    }
}

/// `land`'s refusal, after checking the outcome is `refused`.
fn land_refusal(object: &Map<String, Value>) -> &Value {
    assert_eq!(object.get("outcome"), Some(&json!("refused")), "outcome");
    &object["refusal"]
}

/// The `wsx land` cases, for `name` prefixes: merged (a branch made with
/// `wsx new` and a commit of its own), up to date (one without), refused
/// (a branch made from the integration branch) and not configured (two
/// workspace candidates).
fn land_cases(prefix: &str) -> Vec<NamedCase> {
    let mut merged = contract(&format!("{prefix}_land_merged"));
    merged.started_feature(b"src/mine.txt", b"mine\n");
    let up_to_date = contract(&format!("{prefix}_land_up_to_date"));
    up_to_date.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let mut refused = contract(&format!("{prefix}_land_refused"));
    refused.branch_with_commit("feature/i", "origin/develop", b"src/mine.txt", b"mine\n");
    let branch = |name: &str| CaseInput {
        args: vec![OsString::from(name)],
        ..CaseInput::default()
    };
    vec![
        (
            "merged",
            JsonCase {
                input: branch(NEW_BRANCH),
                also: Some(land_merged),
                ..JsonCase::new(merged, 0)
            },
        ),
        (
            "up_to_date",
            JsonCase {
                input: branch(NEW_BRANCH),
                also: Some(land_up_to_date),
                ..JsonCase::new(up_to_date, 0)
            },
        ),
        (
            "refused",
            JsonCase {
                input: branch("feature/i"),
                also: Some(land_refused_not_from_workspace),
                ..JsonCase::new(refused, 1)
            },
        ),
        (
            "not_configured",
            JsonCase {
                input: branch(NEW_BRANCH),
                kind: Some("workspace_candidates"),
                ..JsonCase::new(two_candidates(&format!("{prefix}_land_not_configured")), 3)
            },
        ),
    ]
}

/// `object` merged the branch into the workspace branch.
fn land_merged(object: &Value) {
    assert_eq!(object["outcome"], json!("merged"), "outcome");
    assert_eq!(object["merge_commit"], object["tip"], "merge_commit");
}

/// `object` found the branch's tip in the workspace branch.
fn land_up_to_date(object: &Value) {
    assert_eq!(object["outcome"], json!("up_to_date"), "outcome");
    assert_eq!(object["tip"], object["previous_tip"], "tip");
}

/// `object` refused a branch not proven to come from the workspace branch,
/// moving nothing.
fn land_refused_not_from_workspace(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(
        object["refusal"]["kind"],
        json!("not_from_workspace"),
        "kind"
    );
    assert_eq!(object["tip"], object["previous_tip"], "tip");
}

/// `feature/x` made by `wsx new` with a commit of its own, then the
/// workspace advanced by a sync: `wsx land --json feature/x` from the
/// workspace worktree exits 0, outcome `merged`, the merge commit's parents
/// the previous workspace tip then the branch tip, its message the fixed
/// one, and the workspace worktree holds the branch's file.
#[test]
fn land_merges_a_branch_made_before_the_last_sync() {
    let mut contract = contract("land_merges");
    contract.started_feature(b"src/mine.txt", b"mine\n");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let (workspace, branch) = contract.update_tips();
    let (object, _) = contract.land(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("merged")), "outcome");
    let merge = contract.tip("refs/heads/workspace/dev");
    assert_eq!(
        object.get("merge_commit"),
        Some(&json!(merge)),
        "merge_commit"
    );
    let parents = String::from_utf8(contract.git(&["rev-list", "--parents", "-n", "1", &merge]))
        .expect("rev-list prints hex");
    assert_eq!(
        parents.trim_end(),
        format!("{merge} {workspace} {branch}"),
        "the merge's parents"
    );
    let message = contract.git(&["log", "-1", "--format=%B", &merge]);
    assert_eq!(
        String::from_utf8_lossy(&message).trim_end(),
        LAND_MESSAGE,
        "the merge's message"
    );
    let landed = fs::read(contract.fixture.checkout(WORK).join("src/mine.txt"))
        .unwrap_or_else(|err| panic!("read the landed file: {err}"));
    assert_eq!(
        landed, b"mine\n",
        "the landed file in the workspace worktree"
    );
}

/// `feature/i` made with `git branch` from `origin/develop`, the tip the
/// last sync merged, with a commit of its own: `wsx land` exits 1, refusal
/// `not_from_workspace` naming `origin/develop`, and the workspace tip and
/// index do not change.
#[test]
fn land_refuses_a_branch_made_from_the_integration_branch() {
    let mut contract = contract("land_from_integration");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    contract.branch_with_commit("feature/i", "origin/develop", b"src/mine.txt", b"mine\n");
    let tip = contract.tip("refs/heads/workspace/dev");
    let index = contract.index();
    let (object, _) = contract.land("feature/i", 1);
    let refusal = land_refusal(&object);
    assert_eq!(refusal["kind"], json!("not_from_workspace"), "kind");
    let message = refusal["message"].as_str().expect("message is a string");
    assert!(message.contains("origin/develop"), "message: {message}");
    assert_eq!(
        contract.tip("refs/heads/workspace/dev"),
        tip,
        "workspace tip"
    );
    assert_eq!(contract.index(), index, "work's index");
}

/// `feature/h` made with `git branch` from `workspace/dev`, with a commit
/// of its own and no wsx record: `wsx land` exits 0, outcome `merged`.
#[test]
fn land_accepts_a_hand_made_branch_off_the_workspace() {
    let mut contract = contract("land_hand_made");
    contract.branch_with_commit("feature/h", "workspace/dev", b"src/mine.txt", b"mine\n");
    assert!(
        !contract.has_ref("refs/wsx/new/feature/h"),
        "a record of feature/h"
    );
    let (object, _) = contract.land("feature/h", 0);
    assert_eq!(object.get("outcome"), Some(&json!("merged")), "outcome");
}

impl Contract {
    /// Whether `MERGE_HEAD` exists in the fixture checkout `checkout`.
    fn has_merge_head(&self, checkout: &str) -> bool {
        let output = self
            .fixture
            .git(checkout, ["rev-parse", "--quiet", "--verify", "MERGE_HEAD"])
            .unwrap_or_else(|err| panic!("{err}"));
        match output.status.code() {
            Some(0) => true,
            Some(1) => false,
            other => panic!("git rev-parse MERGE_HEAD exited {other:?}"),
        }
    }

    /// `feature/x` changes `src/a.txt` in a commit of its own, and the
    /// workspace branch changes the same line in another.
    fn land_conflict(&mut self) {
        self.started_feature(b"src/a.txt", b"a, changed on the branch\n");
        self.fixture
            .write(WORK, b"src/a.txt", b"a, changed on the workspace\n")
            .unwrap_or_else(|err| panic!("{err}"));
        self.fixture
            .commit(WORK, b"chore(ws): change a\n")
            .unwrap_or_else(|err| panic!("{err}"));
    }
}

/// Right after `wsx new`, `feature/x` has no commits of its own: `wsx land`
/// exits 0, outcome `up_to_date`, `merge_commit` null, and no ref moves.
#[test]
fn land_of_a_branch_with_no_own_commits_moves_nothing() {
    let contract = contract("land_up_to_date");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    let refs = contract.all_refs();
    let (object, _) = contract.land(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("up_to_date")), "outcome");
    assert_eq!(
        object.get("merge_commit"),
        Some(&Value::Null),
        "merge_commit"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the land");
}

/// A tag `feature/t` and no branch of that name: `wsx land feature/t`
/// exits 1, refusal `no_such_branch`.
#[test]
fn land_reads_only_the_branch_ref() {
    let contract = contract("land_tag_only");
    contract.git(&["tag", "feature/t", "workspace/dev"]);
    let (object, _) = contract.land("feature/t", 1);
    let refusal = land_refusal(&object);
    assert_eq!(refusal["kind"], json!("no_such_branch"), "kind");
}

/// `wsx land develop`, the integration branch's name: exit 1, refusal
/// `protected_branch`, and no ref moves.
#[test]
fn land_refuses_the_integration_branch() {
    let contract = contract("land_integration");
    let refs = contract.all_refs();
    let (object, _) = contract.land("develop", 1);
    let refusal = land_refusal(&object);
    assert_eq!(refusal["kind"], json!("protected_branch"), "kind");
    assert_eq!(contract.all_refs(), refs, "the refs after the land");
}

/// An uncommitted edit to the tracked `src/a.txt` in the workspace
/// worktree: `wsx land` exits 1, refusal `dirty_worktree` naming the path,
/// and neither tip moves.
#[test]
fn land_refuses_a_dirty_workspace_worktree() {
    let mut contract = contract("land_dirty");
    contract.started_feature(b"src/mine.txt", b"mine\n");
    contract
        .fixture
        .write(WORK, b"src/a.txt", b"my uncommitted edit\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let tips = contract.update_tips();
    let (object, _) = contract.land(NEW_BRANCH, 1);
    let refusal = land_refusal(&object);
    assert_eq!(refusal["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(refusal["paths"], json!(["src/a.txt"]), "paths");
    assert_eq!(contract.update_tips(), tips, "the tips");
}

/// `feature/x` and the workspace change `src/a.txt` differently: `wsx
/// land` run from the workspace worktree exits 1, refusal
/// `merge_conflict`, `aborted` false, and the merge is left there
/// (`MERGE_HEAD`).
#[test]
fn land_leaves_a_conflict_in_the_workspace_worktree() {
    let mut contract = contract("land_conflict_here");
    contract.land_conflict();
    let (object, _) = contract.land(NEW_BRANCH, 1);
    let refusal = land_refusal(&object);
    assert_eq!(refusal["kind"], json!("merge_conflict"), "kind");
    assert_eq!(refusal["aborted"], json!(false), "aborted");
    assert_eq!(refusal["paths"], json!(["src/a.txt"]), "paths");
    assert!(contract.has_merge_head(WORK), "MERGE_HEAD in work");
}

/// The same conflict, with `wsx land` run from `feature/x`'s worktree:
/// exit 1, refusal `merge_conflict`, `aborted` true, no `MERGE_HEAD` left
/// in the workspace worktree, and the workspace tip unchanged.
#[test]
fn land_aborts_its_own_conflict_when_run_elsewhere() {
    let mut contract = contract("land_conflict_elsewhere");
    contract.land_conflict();
    let tip = contract.tip("refs/heads/workspace/dev");
    let (object, _) = contract.land_in(&feature_checkout(), NEW_BRANCH, 1);
    let refusal = land_refusal(&object);
    assert_eq!(refusal["kind"], json!("merge_conflict"), "kind");
    assert_eq!(refusal["aborted"], json!(true), "aborted");
    assert!(!contract.has_merge_head(WORK), "MERGE_HEAD in work");
    assert_eq!(
        contract.tip("refs/heads/workspace/dev"),
        tip,
        "workspace tip"
    );
}

/// A criss-cross history: the workspace gains a commit of its own,
/// `feature/c` starts from the advanced `origin/develop` and merges the
/// workspace branch, and `wsx sync` merges `origin/develop` into the
/// workspace. The two merge bases are the `origin/develop` tip and the
/// workspace's own commit: `wsx land` exits 0, outcome `merged`.
#[test]
fn land_accepts_a_criss_cross_branch_with_one_workspace_base() {
    let mut contract = contract("land_criss_cross");
    contract.add_file(b"src/personal.txt");
    let workspace_base = contract.tip("refs/heads/workspace/dev");
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["fetch", "--quiet", "origin"]);
    let develop_base = contract.tip("refs/remotes/origin/develop");
    contract.branch_with_commit("feature/c", "origin/develop", b"src/mine.txt", b"mine\n");
    contract
        .fixture
        .git_tick(
            &format!("{WORK}/.worktrees/feature/c"),
            ["merge", "--quiet", "--no-ff", "--no-edit", "workspace/dev"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let bases = contract.git(&["merge-base", "--all", "feature/c", "workspace/dev"]);
    let mut bases: Vec<&str> = std::str::from_utf8(&bases)
        .expect("merge-base prints hex")
        .lines()
        .collect();
    bases.sort_unstable();
    let mut expected = vec![develop_base.as_str(), workspace_base.as_str()];
    expected.sort_unstable();
    assert_eq!(bases, expected, "the merge bases");
    let (object, _) = contract.land("feature/c", 0);
    assert_eq!(object.get("outcome"), Some(&json!("merged")), "outcome");
}

/// `wsx land --json @{-1}` is a usage error: exit 2, one failure object of
/// kind `usage`.
#[test]
fn land_with_at_minus_one_is_a_usage_error() {
    let contract = contract("land_at_minus_one");
    let output = contract.wsx(&["land", "--json", "@{-1}"]);
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(failure(&object)["kind"], json!("usage"), "kind");
}

// -------------------------------------------------------------- wsx rm

/// The file `feature/x` adds in the `wsx rm` tests, and its content.
const RM_FILE: (&[u8], &[u8]) = (b"src/n.txt", b"n\n");

/// A second file of `feature/x`'s own, committed after `wsx update` in the
/// `wsx rm` tests, and its content.
const LATER_FILE: (&[u8], &[u8]) = (b"src/b.txt", b"b\n");

impl Contract {
    /// `wsx rm --json <branch>` in `work`, required to exit `exit`: its one
    /// JSON object with the rm envelope checked, and its stderr.
    fn rm(&self, branch: &str, exit: i32) -> (Map<String, Value>, String) {
        self.rm_args(&[branch], exit)
    }

    /// `wsx rm --json <args>` in `work`, as `rm` does.
    fn rm_args(&self, args: &[&str], exit: i32) -> (Map<String, Value>, String) {
        let mut argv = vec!["rm", "--json"];
        argv.extend_from_slice(args);
        rm_result(&self.wsx(&argv), exit)
    }

    /// `wsx rm --json <branch>` in the fixture checkout `checkout`, as `rm`
    /// does from `work`.
    fn rm_in(&self, checkout: &str, branch: &str, exit: i32) -> (Map<String, Value>, String) {
        let output = command(WSX, &self.fixture.checkout(checkout), &self.fixture.env)
            .args(["rm", "--json", branch])
            .output()
            .expect("spawn the wsx binary");
        rm_result(&output, exit)
    }

    /// `feature/x` made by `wsx new` with a commit adding `RM_FILE`, landed
    /// into the workspace branch by `wsx land`, then `origin/develop` gains
    /// the same file from a second clone, which `work` has not fetched.
    fn landed_upstream_unfetched(&mut self) {
        self.landed_upstream_unfetched_adding(RM_FILE.0, RM_FILE.1);
    }

    /// `landed_upstream_unfetched` with the commit adding `path` as
    /// `content` instead of `RM_FILE`.
    fn landed_upstream_unfetched_adding(&mut self, path: &[u8], content: &[u8]) {
        self.started_feature(path, content);
        self.land(NEW_BRANCH, 0);
        self.fixture
            .advance_remote("origin", "develop", |fixture, clone| {
                fixture.write(clone, path, content)?;
                fixture.commit(clone, b"feat: add n\n")
            })
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// `landed_upstream_unfetched`, then `wsx sync` fetches and merges it.
    fn landed_feature(&mut self) {
        self.landed_upstream_unfetched();
        self.synced();
    }

    /// `wsx rm --json --force <branch>`, required to exit 0 with outcome
    /// `removed` and `force` true: its object and its stderr.
    fn rm_forced(&self, branch: &str) -> (Map<String, Value>, String) {
        let (object, stderr) = self.rm_args(&["--force", branch], 0);
        assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
        assert_eq!(object.get("force"), Some(&json!(true)), "force");
        (object, stderr)
    }

    /// The directory of `branch`'s worktree, `.worktrees/<branch>` in `work`.
    fn worktree_dir(&self, branch: &str) -> PathBuf {
        self.fixture.checkout(WORK).join(".worktrees").join(branch)
    }

    /// Fails the test unless `branch`'s branch, its record and its
    /// worktree directory all exist.
    fn assert_kept(&self, branch: &str) {
        assert!(
            self.has_ref(&format!("refs/heads/{branch}")),
            "{branch}'s branch"
        );
        assert!(
            self.has_ref(&format!("refs/wsx/new/{branch}")),
            "{branch}'s record"
        );
        assert!(
            self.worktree_dir(branch).is_dir(),
            "{branch}'s worktree directory"
        );
    }

    /// Fails the test unless `branch`'s branch, its record and its
    /// worktree directory are all gone.
    fn assert_removed(&self, branch: &str) {
        assert!(
            !self.has_ref(&format!("refs/heads/{branch}")),
            "{branch}'s branch"
        );
        assert!(
            !self.has_ref(&format!("refs/wsx/new/{branch}")),
            "{branch}'s record"
        );
        assert!(
            !self.worktree_dir(branch).exists(),
            "{branch}'s worktree directory"
        );
    }
}

/// A `wsx rm --json` run's one JSON object and its stderr, after requiring
/// exit `exit` and checking the rm envelope.
fn rm_result(output: &Output, exit: i32) -> (Map<String, Value>, String) {
    assert_eq!(
        output.status.code(),
        Some(exit),
        "stderr: {}",
        stderr(output)
    );
    let object = one_object(output);
    assert_eq!(object.get("command"), Some(&json!("rm")), "command");
    assert_eq!(
        object.get("schema_version"),
        Some(&json!(2)),
        "schema_version"
    );
    (object, stderr(output))
}

/// `refs` (`all_refs`) without the lines of `feature/x`'s branch and record.
fn refs_without_feature(refs: &str) -> String {
    refs.lines()
        .filter(|line| {
            !line.starts_with("refs/heads/feature/x ")
                && !line.starts_with("refs/wsx/new/feature/x ")
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

/// `rm`'s refusal, after checking the outcome is `refused`.
fn rm_refusal(object: &Map<String, Value>) -> &Value {
    assert_eq!(object.get("outcome"), Some(&json!("refused")), "outcome");
    &object["refusal"]
}

/// The `wsx rm` cases, for `name` prefixes: removed (a landed branch),
/// refused (a branch not merged into the workspace branch), record removed
/// (a record without its branch) and not configured (two workspace
/// candidates).
fn rm_cases(prefix: &str) -> Vec<NamedCase> {
    let mut removed = contract(&format!("{prefix}_rm_removed"));
    removed.landed_feature();
    let mut refused = contract(&format!("{prefix}_rm_refused"));
    refused.started_feature(RM_FILE.0, RM_FILE.1);
    let stale = contract(&format!("{prefix}_rm_record_removed"));
    let head = stale.tip("HEAD");
    stale.git(&["update-ref", "refs/wsx/new/feature/s", &head]);
    let branch = || CaseInput {
        args: vec![OsString::from(NEW_BRANCH)],
        ..CaseInput::default()
    };
    vec![
        (
            "removed",
            JsonCase {
                input: branch(),
                also: Some(rm_removed),
                ..JsonCase::new(removed, 0)
            },
        ),
        (
            "refused",
            JsonCase {
                input: branch(),
                also: Some(rm_refused_not_merged),
                ..JsonCase::new(refused, 1)
            },
        ),
        (
            "record_removed",
            JsonCase {
                input: CaseInput {
                    args: vec![OsString::from("feature/s")],
                    ..CaseInput::default()
                },
                ..JsonCase::new(stale, 0)
            },
        ),
        (
            "not_configured",
            JsonCase {
                input: branch(),
                kind: Some("workspace_candidates"),
                ..JsonCase::new(two_candidates(&format!("{prefix}_rm_not_configured")), 3)
            },
        ),
    ]
}

/// `object` removed a branch whose change landed by content.
fn rm_removed(object: &Value) {
    assert_eq!(object["outcome"], json!("removed"), "outcome");
    assert_eq!(object["landed"], json!("content"), "landed");
}

/// `object` refused a branch not merged into the workspace branch.
fn rm_refused_not_merged(object: &Value) {
    assert_eq!(object["outcome"], json!("refused"), "outcome");
    assert_eq!(object["refusal"]["kind"], json!("not_merged"), "kind");
}

/// `feature/x` landed into the workspace branch and its change on the
/// fetched `origin/develop`: `wsx rm --json feature/x` exits 0, outcome
/// `removed`, landed `content`, `ignored_removed` 0; its branch, record and
/// worktree are gone and every other ref is unchanged.
#[test]
fn rm_removes_a_landed_branch_its_worktree_and_its_record() {
    let mut contract = contract("rm_removes_landed");
    contract.landed_feature();
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    assert_eq!(
        object.get("ignored_removed"),
        Some(&json!(0)),
        "ignored_removed"
    );
    contract.assert_removed(NEW_BRANCH);
    assert_eq!(
        contract.all_refs(),
        refs_without_feature(&refs),
        "the other refs"
    );
}

/// The same landed history, with the user running `wsx rm --json feature/x`
/// from the branch's own worktree, `.worktrees/feature/x`: exit 0, outcome
/// `removed`, landed `content`; its branch, record and worktree are gone and
/// every other ref is unchanged.
#[test]
fn rm_removes_a_landed_branch_from_inside_its_own_worktree() {
    let mut contract = contract("rm_from_inside");
    contract.landed_feature();
    let refs = contract.all_refs();
    let (object, _) = contract.rm_in(&feature_checkout(), NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    contract.assert_removed(NEW_BRANCH);
    assert_eq!(
        contract.all_refs(),
        refs_without_feature(&refs),
        "the other refs"
    );
}

impl Contract {
    /// A `CaseInput` whose PATH starts at a scratch bin directory holding
    /// a `git` shell script: when its arguments contain `fragment` it first
    /// runs `first` (with the real git's absolute path in `$REAL_GIT`), and
    /// in every case it then `exec`s the real git with its arguments. wsx's
    /// git children resolve `git` through that PATH, so `first` runs just
    /// before the git call that carries `fragment`.
    fn git_wrapper(&self, fragment: &str, first: &str) -> CaseInput {
        let real_git = system_git(&self.fixture.env);
        let bin = self.fixture.checkout(WORK).with_file_name("wrapper-bin");
        fs::create_dir_all(&bin).unwrap_or_else(|err| panic!("create {}: {err}", bin.display()));
        let script = bin.join("git");
        let quoted = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
        let content = format!(
            "#!/bin/sh\nREAL_GIT={}\nexport REAL_GIT\ncase \"$*\" in\n  *{}*) {first} ;;\nesac\nexec \"$REAL_GIT\" \"$@\"\n",
            quoted(&real_git),
            quoted(fragment),
        );
        fs::write(&script, content)
            .unwrap_or_else(|err| panic!("write {}: {err}", script.display()));
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|err| panic!("chmod {}: {err}", script.display()));
        let path = self
            .fixture
            .env
            .iter()
            .find(|(key, _)| key == "PATH")
            .map(|(_, value)| value.clone())
            .expect("the hermetic env sets PATH");
        let mut wrapped = bin.into_os_string();
        wrapped.push(":");
        wrapped.push(path);
        CaseInput {
            args: vec![OsString::from(NEW_BRANCH)],
            env: vec![("PATH".into(), wrapped)],
            ..CaseInput::default()
        }
    }

    fn cut_wrapped(
        &self,
        input: &CaseInput,
        args: &[&str],
        exit: i32,
    ) -> (Map<String, Value>, String) {
        let output = command(WSX, &self.fixture.checkout(CUT_SOURCE), &self.fixture.env)
            .envs(input.env.iter().map(|(key, value)| (key, value)))
            .args(["cut", "--json", CUT_PR])
            .args(args)
            .output()
            .expect("spawn wsx cut with Git wrapper");
        cut_output(&output, exit)
    }

    /// `wsx rm --json feature/x` in `work` with `input`'s variables
    /// (`git_wrapper`), required to exit `exit`, as `rm` does.
    fn rm_wrapped(&self, input: &CaseInput, exit: i32) -> (Map<String, Value>, String) {
        rm_result(&self.wsx_with("rm", input, true), exit)
    }

    /// The repository's common git directory, absolute.
    fn common_git_dir(&self) -> PathBuf {
        let out = self.git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]);
        PathBuf::from(
            OsString::from_vec(out)
                .to_str()
                .expect("a UTF-8 path")
                .trim_end(),
        )
    }
}

/// The first executable `git` on `env`'s PATH, as an absolute path string.
fn system_git(env: &Env) -> String {
    let path = env
        .iter()
        .find(|(key, _)| key == "PATH")
        .map(|(_, value)| value.to_str().expect("a UTF-8 PATH").to_owned())
        .expect("the hermetic env sets PATH");
    path.split(':')
        .map(|dir| Path::new(dir).join("git"))
        .find(|git| {
            fs::metadata(git)
                .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        })
        .and_then(|git| git.to_str().map(str::to_owned))
        .unwrap_or_else(|| panic!("no executable git on {path}"))
}

/// `feature/x` landed, with a git wrapper whose fragment no git call
/// carries: `wsx rm --json feature/x` exits 0, outcome `removed`, and the
/// branch, record and worktree are gone.
#[test]
fn rm_removes_a_landed_branch_through_a_pass_through_git() {
    let mut contract = contract("rm_pass_through_git");
    contract.landed_feature();
    let input = contract.git_wrapper("wsx-no-git-call-carries-this", "exit 99");
    let (object, _) = contract.rm_wrapped(&input, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    contract.assert_removed(NEW_BRANCH);
}

/// `feature/x` landed, and `origin/develop` rewound to its first parent
/// by another git process just before `git worktree remove` runs: the
/// rewind fails on the lock rm holds, `wsx rm --json feature/x` exits 0,
/// outcome `removed`, and `origin/develop` keeps the value rm's checks read.
#[test]
fn rm_keeps_the_integration_ref_locked_while_it_removes() {
    let mut contract = contract("rm_integration_locked");
    contract.landed_feature();
    let develop = contract.tip("refs/remotes/origin/develop");
    let parent = contract.tip("refs/remotes/origin/develop^1");
    let rewind = format!("\"$REAL_GIT\" update-ref refs/remotes/origin/develop {parent} || true");
    let input = contract.git_wrapper("worktree remove", &rewind);
    let (object, _) = contract.rm_wrapped(&input, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(
        contract.tip("refs/remotes/origin/develop"),
        develop,
        "origin/develop"
    );
}

/// `feature/x` landed, and its branch ref's lock file held by another
/// writer: `wsx rm --json feature/x` exits 6, the worktree directory is
/// still there and every ref is unchanged.
#[test]
fn rm_removes_nothing_when_the_branch_ref_is_locked() {
    let mut contract = contract("rm_branch_locked");
    contract.landed_feature();
    let lock = contract.common_git_dir().join("refs/heads/feature/x.lock");
    fs::write(&lock, b"").unwrap_or_else(|err| panic!("write {}: {err}", lock.display()));
    let refs = contract.all_refs();
    let output = contract.wsx(&["rm", "--json", NEW_BRANCH]);
    rm_result(&output, 6);
    assert!(
        contract.worktree_dir(NEW_BRANCH).is_dir(),
        "feature/x's worktree directory"
    );
    assert_eq!(contract.all_refs(), refs, "the refs");
}

/// `feature/x` landed, and its worktree switched to `other` (same commit)
/// by another git process just before rm lists its ignored entries:
/// `wsx rm --json feature/x` exits 6, error kind `worktree_changed`, the
/// worktree directory is still there on `other`, and every ref is
/// unchanged.
#[test]
fn rm_removes_nothing_when_its_worktree_switches_branch_mid_run() {
    let mut contract = contract("rm_worktree_switches");
    contract.landed_feature();
    contract.git(&["branch", "other", NEW_BRANCH]);
    let worktree = contract.worktree_dir(NEW_BRANCH);
    let switch = format!(
        "\"$REAL_GIT\" -C '{}' switch -q other",
        worktree.to_str().expect("a UTF-8 path")
    );
    let input = contract.git_wrapper("--ignored", &switch);
    let refs = contract.all_refs();
    let output = contract.wsx_with("rm", &input, true);
    assert_eq!(output.status.code(), Some(6), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(failure(&object)["kind"], json!("worktree_changed"), "kind");
    assert!(worktree.is_dir(), "feature/x's worktree directory");
    let head = contract
        .fixture
        .git_ok(&feature_checkout(), ["symbolic-ref", "HEAD"])
        .unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(head, b"refs/heads/other\n", "the worktree's branch");
    assert_eq!(contract.all_refs(), refs, "the refs");
}

impl Contract {
    /// A `git_wrapper` that, at the first git call carrying `fragment`,
    /// creates a marker file and switches `feature/x`'s worktree to the
    /// branch `other`; once the marker exists it switches nothing. Returns
    /// the input and the marker's path.
    fn switch_once_wrapper(&self, fragment: &str) -> (CaseInput, PathBuf) {
        let marker = self.fixture.checkout(WORK).with_file_name("switched-once");
        let worktree = self.worktree_dir(NEW_BRANCH);
        let switch = format!(
            "if [ ! -e '{marker}' ]; then : > '{marker}'; \"$REAL_GIT\" -C '{worktree}' switch -q other; fi",
            marker = marker.to_str().expect("a UTF-8 path"),
            worktree = worktree.to_str().expect("a UTF-8 path"),
        );
        (self.git_wrapper(fragment, &switch), marker)
    }

    /// `update_merges_the_workspace_branch_into_a_started_branch`'s history
    /// (`feature/x` with a commit of its own, the workspace advanced by a
    /// sync) and a branch `other` at `feature/x`'s tip.
    fn started_with_other(&mut self) {
        self.started_feature(b"src/mine.txt", b"mine\n");
        advance_develop(&mut self.fixture).unwrap_or_else(|err| panic!("{err}"));
        self.synced();
        self.git(&["branch", "other", NEW_BRANCH]);
    }
}

/// `feature/x` with a commit of its own and the workspace advanced by a
/// sync, and `feature/x`'s worktree switched to `other` (a branch at the
/// same commit) by another git process during the holder check's last git
/// child (`git status --porcelain=v2`), after wsx proved the worktree holds
/// `feature/x` and before its merge: `other` does not move, and `wsx
/// update --json feature/x` exits 1, refusal `not_checked_out`, with
/// `feature/x` unchanged.
#[test]
fn update_merges_nothing_into_a_branch_switched_to_before_its_merge() {
    let mut contract = contract("update_switched_before_merge");
    contract.started_with_other();
    let (_, started) = contract.update_tips();
    let other = contract.tip("refs/heads/other");
    let (input, _) = contract.switch_once_wrapper("--porcelain=v2");
    let output = contract.wsx_with("update", &input, true);
    assert_eq!(
        contract.tip("refs/heads/other"),
        other,
        "other; exit {:?}, stdout: {}, stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        stderr(&output)
    );
    assert_eq!(output.status.code(), Some(1), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(
        update_refusal(&object)["kind"],
        json!("not_checked_out"),
        "kind"
    );
    assert_eq!(contract.tip("refs/heads/feature/x"), started, "feature/x");
}

/// The same history and wrapper with its marker made before the run, so it
/// switches nothing: `wsx update --json feature/x` exits 0, outcome
/// `merged`, and `other` does not move.
#[test]
fn update_merges_through_a_pass_through_git() {
    let mut contract = contract("update_pass_through_git");
    contract.started_with_other();
    let other = contract.tip("refs/heads/other");
    let (input, marker) = contract.switch_once_wrapper("--porcelain=v2");
    fs::write(&marker, b"").unwrap_or_else(|err| panic!("write {}: {err}", marker.display()));
    let output = contract.wsx_with("update", &input, true);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let object = one_object(&output);
    assert_eq!(object.get("outcome"), Some(&json!("merged")), "outcome");
    assert_eq!(contract.tip("refs/heads/other"), other, "other");
}

/// `feature/x` with no commits of its own and the workspace advanced by a
/// sync, and `feature/x`'s worktree switched to `other` (a branch at the
/// same commit) by another git process just before the fast-forward child:
/// `wsx update --json feature/x` exits 6, error kind `merge_unverified`,
/// its message naming `refs/heads/other`.
#[test]
fn update_names_the_branch_it_found_after_its_fast_forward() {
    let mut contract = contract("update_switched_at_fast_forward");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    contract.git(&["branch", "other", NEW_BRANCH]);
    let (input, _) = contract.switch_once_wrapper("--ff-only");
    let output = contract.wsx_with("update", &input, true);
    names_other_after_fast_forward(&output);
}

/// With `origin/develop` advanced after the first run, `feature/x` without
/// commits of its own, and its worktree switched to `other` (a branch at
/// the same commit) by another git process just before the re-run's
/// fast-forward child: `wsx new --json feature/x` exits 6, error kind
/// `merge_unverified`, its message naming `refs/heads/other`.
#[test]
fn new_rerun_names_the_branch_it_found_after_its_fast_forward() {
    let mut contract = contract("new_rerun_switched_at_fast_forward");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    advance_develop(&mut contract.fixture).unwrap_or_else(|err| panic!("{err}"));
    contract.git(&["branch", "other", NEW_BRANCH]);
    let (input, _) = contract.switch_once_wrapper("--ff-only");
    let output = contract.wsx_with("new", &input, true);
    names_other_after_fast_forward(&output);
}

/// Fails unless `output` is a failure of kind `merge_unverified` whose
/// message names `refs/heads/other`, exit 6.
fn names_other_after_fast_forward(output: &Output) {
    let object = one_object(output);
    let error = failure(&object);
    assert_eq!(
        error["kind"],
        json!("merge_unverified"),
        "kind; message: {}",
        error["message"]
    );
    let message = error["message"].as_str().expect("a message");
    assert!(message.contains("refs/heads/other"), "{message}");
    assert_eq!(output.status.code(), Some(6), "stderr: {}", stderr(output));
}

/// The same landed history with `feature/x`'s record deleted: `wsx rm`
/// exits 1, refusal `unrecorded`, and nothing is removed.
#[test]
fn rm_refuses_an_unrecorded_branch() {
    let mut contract = contract("rm_unrecorded");
    contract.landed_feature();
    contract.git(&["update-ref", "-d", "refs/wsx/new/feature/x"]);
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    assert_eq!(rm_refusal(&object)["kind"], json!("unrecorded"), "kind");
    assert!(
        contract.has_ref("refs/heads/feature/x"),
        "feature/x's branch"
    );
    assert!(
        contract.worktree_dir(NEW_BRANCH).is_dir(),
        "feature/x's worktree directory"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// `feature/x` with a commit of its own and no `wsx land`: `wsx rm` exits
/// 1, refusal `not_merged` with the fix `wsx land feature/x`, and nothing
/// is removed.
#[test]
fn rm_refuses_a_branch_not_merged_into_the_workspace() {
    let mut contract = contract("rm_not_merged");
    contract.started_feature(RM_FILE.0, RM_FILE.1);
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    let refusal = rm_refusal(&object);
    assert_eq!(refusal["kind"], json!("not_merged"), "kind");
    assert_eq!(refusal["fix"], json!("wsx land feature/x"), "fix");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// `feature/x` landed into the workspace branch and its change pushed to
/// the remote's develop, but not fetched: `wsx rm` exits 1, refusal
/// `not_landed` naming `src/n.txt`, stderr says to run `wsx sync`, nothing
/// is removed, and `refs/remotes/origin/develop` does not move, since rm
/// never fetches (D-15).
#[test]
fn rm_refuses_a_branch_whose_change_has_not_landed() {
    let mut contract = contract("rm_not_landed");
    contract.landed_upstream_unfetched();
    let develop = contract.tip("refs/remotes/origin/develop");
    let refs = contract.all_refs();
    let (object, stderr) = contract.rm(NEW_BRANCH, 1);
    let refusal = rm_refusal(&object);
    assert_eq!(refusal["kind"], json!("not_landed"), "kind");
    assert_eq!(refusal["paths"], json!(["src/n.txt"]), "paths");
    assert!(stderr.contains("wsx sync"), "stderr: {stderr}");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(
        contract.tip("refs/remotes/origin/develop"),
        develop,
        "origin/develop"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// The landed history plus an ignored `build/` directory in `feature/x`'s
/// worktree: `wsx rm` exits 0 with `ignored_removed` 1, and the human
/// output names the count.
#[test]
fn rm_reports_the_ignored_paths_it_removed() {
    let mut contract = contract("rm_ignored");
    contract.landed_feature();
    let exclude = contract.git(&["rev-parse", "--git-path", "info/exclude"]);
    let exclude = contract
        .fixture
        .checkout(WORK)
        .join(OsStr::from_bytes(exclude.trim_ascii_end()));
    let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&exclude)
        .unwrap_or_else(|err| panic!("open {}: {err}", exclude.display()));
    file.write_all(b"build/\n")
        .unwrap_or_else(|err| panic!("write {}: {err}", exclude.display()));
    contract
        .fixture
        .write(&feature_checkout(), b"build/out.o", b"object\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let (object, stderr) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(
        object.get("ignored_removed"),
        Some(&json!(1)),
        "ignored_removed"
    );
    assert!(stderr.contains("1 ignored path"), "stderr: {stderr}");
    contract.assert_removed(NEW_BRANCH);
}

/// The landed history with `files` written in `feature/x`'s worktree and
/// `*.o` ignored there: runs `wsx rm`, which must exit 0, and returns
/// its stderr.
fn rm_with_ignored_files(name: &str, files: &[&[u8]]) -> String {
    let mut contract = contract(name);
    contract.landed_feature();
    let exclude = contract.git(&["rev-parse", "--git-path", "info/exclude"]);
    let exclude = contract
        .fixture
        .checkout(WORK)
        .join(OsStr::from_bytes(exclude.trim_ascii_end()));
    let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&exclude)
        .unwrap_or_else(|err| panic!("open {}: {err}", exclude.display()));
    file.write_all(b"*.o\n")
        .unwrap_or_else(|err| panic!("write {}: {err}", exclude.display()));
    for path in files {
        contract
            .fixture
            .write(&feature_checkout(), path, b"object\n")
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let (object, stderr) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    stderr
}

/// No ignored entry in the worktree: the verdict counts 0 and lists none.
#[test]
fn rm_verdict_lists_no_ignored_path_when_there_is_none() {
    let stderr = rm_with_ignored_files("rm_ignored_none", &[]);
    assert!(
        stderr.contains("with the 0 ignored paths in it, and its record"),
        "stderr: {stderr}"
    );
}

/// Two ignored entries: the verdict names both and no "more".
#[test]
fn rm_verdict_names_both_of_two_ignored_paths() {
    let stderr = rm_with_ignored_files("rm_ignored_two", &[b"a.o", b"b.o"]);
    assert!(
        stderr.contains("with the 2 ignored paths in it (a.o, b.o), and its record"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("more"), "stderr: {stderr}");
}

/// Five ignored entries: the verdict names the first three in git's order
/// and the count of the rest.
#[test]
fn rm_verdict_names_three_of_five_ignored_paths() {
    let stderr =
        rm_with_ignored_files("rm_ignored_five", &[b"e.o", b"d.o", b"c.o", b"b.o", b"a.o"]);
    assert!(
        stderr
            .contains("with the 5 ignored paths in it (a.o, b.o, c.o, and 2 more), and its record"),
        "stderr: {stderr}"
    );
}

/// `feature/x` with two commits of its own (`src/a.txt`, then `src/b.txt`);
/// `feature/y` with a commit adding `src/y.txt`, landed into the workspace
/// branch, which the remote's develop never gets; `wsx update feature/x`
/// merges that in, and `wsx land feature/x`; a second clone pushes one
/// squash commit of `feature/x`'s two files to develop and `wsx sync`
/// merges it. `wsx rm feature/x` exits 0, outcome `removed`, landed
/// `content`: `src/y.txt` came in through the update and is not its own.
/// `feature/x`'s branch, record and worktree are gone, and `feature/y`'s
/// are unchanged.
#[test]
fn rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature() {
    let mut contract = contract("rm_squash_beside_unlanded");
    let x = feature_checkout();
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    for (path, content, message) in [
        (
            b"src/a.txt".as_slice(),
            b"a, mine\n".as_slice(),
            b"feat: change a\n".as_slice(),
        ),
        (b"src/b.txt", b"b, mine\n", b"feat: add b\n"),
    ] {
        contract
            .fixture
            .write(&x, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
        contract
            .fixture
            .commit(&x, message)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    contract.new_object(&["new", "--no-sync", "--json", "feature/y"]);
    let y = format!("{WORK}/.worktrees/feature/y");
    contract
        .fixture
        .write(&y, b"src/y.txt", b"y\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract
        .fixture
        .commit(&y, b"feat: add y\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract.land("feature/y", 0);
    let (updated, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(updated.get("outcome"), Some(&json!("merged")), "update");
    contract.land(NEW_BRANCH, 0);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, b"src/a.txt", b"a, mine\n")?;
            fixture.write(clone, b"src/b.txt", b"b, mine\n")?;
            fixture.commit(clone, b"feat: the work (#1)\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let kept =
        ["refs/heads/feature/y", "refs/wsx/new/feature/y"].map(|name| (name, contract.tip(name)));
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    contract.assert_removed(NEW_BRANCH);
    for (name, tip) in &kept {
        assert_eq!(&contract.tip(name), tip, "{name}");
    }
    assert!(
        contract.worktree_dir("feature/y").is_dir(),
        "feature/y's worktree directory"
    );
}

/// `feature/x` with no commits of its own; a plain workspace commit adding
/// `src/x.txt`; `wsx update feature/x` fast-forwards onto it; then a commit
/// of its own adding `RM_FILE`, `wsx land`, and a second clone pushes that
/// file to develop as one squash commit, which `wsx sync` merges. `wsx rm
/// feature/x` exits 0, outcome `removed`, landed `content`: `src/x.txt` came
/// in through the fast-forward and is not its own, so neither the JSON nor
/// stderr names it, and the branch, its record and its worktree are gone.
#[test]
fn rm_removes_a_squash_landed_branch_after_a_fast_forward_update_over_a_workspace_commit() {
    let mut contract = contract("rm_squash_after_ff_update");
    contract.new_object(&["new", "--no-sync", "--json", NEW_BRANCH]);
    contract.workspace_commit(WORKSPACE_FILE, b"x\n");
    let (updated, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(
        updated.get("outcome"),
        Some(&json!("fast_forwarded")),
        "update"
    );
    let checkout = feature_checkout();
    contract
        .fixture
        .write(&checkout, RM_FILE.0, RM_FILE.1)
        .unwrap_or_else(|err| panic!("{err}"));
    contract
        .fixture
        .commit(&checkout, b"feat: add n\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract.land(NEW_BRANCH, 0);
    contract
        .fixture
        .advance_remote("origin", "develop", |fixture, clone| {
            fixture.write(clone, RM_FILE.0, RM_FILE.1)?;
            fixture.commit(clone, b"feat: add n (#1)\n")
        })
        .unwrap_or_else(|err| panic!("{err}"));
    contract.synced();
    let (object, stderr) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    let json = Value::Object(object).to_string();
    assert!(!json.contains(WORKSPACE_FILE), "json: {json}");
    assert!(!stderr.contains(WORKSPACE_FILE), "stderr: {stderr}");
    contract.assert_removed(NEW_BRANCH);
}

/// `feature/x` landed into the workspace branch by `wsx land`, then `wsx
/// update feature/x`: update's merge commit is the branch's tip and the
/// workspace branch does not contain it, so `wsx rm` exits 1, refusal
/// `not_merged`, and removes nothing.
#[test]
fn rm_refuses_a_branch_whose_update_merge_is_not_in_the_workspace() {
    let mut contract = contract("rm_update_merge_not_merged");
    contract.landed_in_the_workspace();
    contract.update(NEW_BRANCH, 0);
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    assert_eq!(rm_refusal(&object)["kind"], json!("not_merged"), "kind");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// `feature/x` landed into the workspace branch by `wsx land`, `wsx update
/// feature/x`, then `wsx land feature/x` again, with `src/n.txt` not on
/// origin/develop: `wsx rm` exits 1, refusal `not_landed` whose paths are
/// exactly `src/n.txt`, and removes nothing.
#[test]
fn rm_refuses_an_unlanded_change_after_land_update_and_land() {
    let mut contract = contract("rm_land_update_land");
    contract.landed_in_the_workspace();
    contract.update(NEW_BRANCH, 0);
    contract.land(NEW_BRANCH, 0);
    contract.assert_rm_refuses_exactly(&["src/n.txt"]);
}

/// The history of `rm_refuses_an_unlanded_change_after_land_update_and_land`
/// with `src/n.txt` then squash-landed on origin/develop and synced: `wsx
/// rm` exits 0, outcome `removed`, landed `content`, and the branch, its
/// record and its worktree are gone.
#[test]
fn rm_removes_a_squash_landed_branch_after_land_update_and_land() {
    let mut contract = contract("rm_squash_land_update_land");
    contract.landed_in_the_workspace();
    contract.update(NEW_BRANCH, 0);
    contract.land(NEW_BRANCH, 0);
    contract.squash_lands_upstream();
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    contract.assert_removed(NEW_BRANCH);
}

/// `feature/x` adding `src/n.txt` landed into the workspace branch by `wsx
/// land`, the same file squash-landed on origin/develop, then a later
/// upstream commit changing `src/n.txt`, all synced: the branch's content
/// is no longer on the integration branch, so only patch matching against
/// the squash commit can find it landed. `wsx rm` exits 0, outcome
/// `removed`, landed `squash`, and the branch, its record and its worktree
/// are gone.
#[test]
fn rm_removes_a_squash_landed_branch_after_a_later_upstream_edit() {
    let mut contract = contract("rm_squash_later_edit");
    contract.landed_in_the_workspace();
    contract.squash_lands_upstream();
    contract.squash_lands_upstream_files(&[(RM_FILE.0, b"n, changed upstream\n")]);
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("squash")), "landed");
    contract.assert_removed(NEW_BRANCH);
}

/// The history of `rm_removes_a_squash_landed_branch_after_a_later_upstream_edit`
/// without the squash: `feature/x` adding `src/n.txt` landed into the
/// workspace branch by `wsx land`, then a later upstream commit adding
/// only `src/other.txt`, synced, so origin/develop never receives
/// `src/n.txt`: `wsx rm` exits 1, refusal `not_landed` whose paths are
/// exactly `src/n.txt`, and removes nothing.
#[test]
fn rm_refuses_a_branch_whose_change_upstream_differs_without_a_squash() {
    let mut contract = contract("rm_upstream_differs");
    contract.landed_in_the_workspace();
    contract.squash_lands_upstream_files(&[(b"src/other.txt", b"other\n")]);
    contract.assert_rm_refuses_exactly(&["src/n.txt"]);
}

/// `feature/x` adding `src/n.txt`, `wsx land`, `wsx update` (merged), a
/// later commit adding `src/b.txt`, `wsx land` again, then only `src/b.txt`
/// squash-landed on origin/develop and synced: `wsx rm` exits 1, refusal
/// `not_landed` whose paths are exactly `src/n.txt`, and the branch, its
/// record and its worktree are kept.
#[test]
fn rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed() {
    let mut contract = contract("rm_later_only_squash");
    contract.landed_around_an_update();
    contract.squash_lands_upstream_files(&[LATER_FILE]);
    contract.assert_rm_refuses_exactly(&["src/n.txt"]);
}

/// The history of
/// `rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed`
/// with `src/n.txt` and `src/b.txt` squash-landed in one commit and synced:
/// `wsx rm` exits 0, outcome `removed`, landed `content`, and the branch,
/// its record and its worktree are gone.
#[test]
fn rm_removes_a_branch_whose_earlier_and_later_changes_are_squash_landed() {
    let mut contract = contract("rm_both_squash");
    contract.landed_around_an_update();
    contract.squash_lands_upstream_files(&[RM_FILE, LATER_FILE]);
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    contract.assert_removed(NEW_BRANCH);
}

/// `feature/x` and `feature/y` cut from the same workspace commit, each
/// with a change of its own and landed (`feature/y` first), then `wsx
/// update feature/x` (outcome `merged`) and `wsx land feature/x`, with
/// neither change on origin/develop: `wsx rm feature/x` refuses
/// `not_landed` naming exactly `src/n.txt`, never `feature/y`'s `src/y.txt`.
#[test]
fn rm_names_only_its_own_path_beside_a_branch_cut_from_the_same_workspace_commit() {
    let mut contract = contract("rm_own_path_beside_sibling");
    contract.two_features_from_one_workspace_commit();
    let (updated, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(updated.get("outcome"), Some(&json!("merged")), "update");
    contract.land(NEW_BRANCH, 0);
    contract.assert_rm_refuses_exactly(&["src/n.txt"]);
}

/// The history of
/// `rm_names_only_its_own_path_beside_a_branch_cut_from_the_same_workspace_commit`
/// with `src/n.txt` then squash-landed on origin/develop and synced: `wsx
/// rm feature/x` exits 0, outcome `removed`, landed `content`; neither its
/// JSON nor its stderr names `src/y.txt`; `feature/x`'s branch, record and
/// worktree are gone and `feature/y`'s are unchanged.
#[test]
fn rm_removes_a_squash_landed_branch_beside_a_branch_cut_from_the_same_workspace_commit() {
    let mut contract = contract("rm_squash_beside_sibling");
    contract.two_features_from_one_workspace_commit();
    contract.update(NEW_BRANCH, 0);
    contract.land(NEW_BRANCH, 0);
    contract.squash_lands_upstream();
    let kept =
        ["refs/heads/feature/y", "refs/wsx/new/feature/y"].map(|name| (name, contract.tip(name)));
    let (object, stderr) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object.get("landed"), Some(&json!("content")), "landed");
    let json = Value::Object(object).to_string();
    assert!(!json.contains("src/y.txt"), "json: {json}");
    assert!(!stderr.contains("src/y.txt"), "stderr: {stderr}");
    contract.assert_removed(NEW_BRANCH);
    for (name, tip) in &kept {
        assert_eq!(&contract.tip(name), tip, "{name}");
    }
    assert!(
        contract.worktree_dir("feature/y").is_dir(),
        "feature/y's worktree directory"
    );
}

/// The landed history of `rm_removes_a_landed_branch_its_worktree_and_its_record`
/// with `path` written as `content` in `feature/x`'s worktree: `wsx rm`
/// exits 1, refusal `dirty_worktree` listing `path`, and the branch, the
/// record, the worktree and the file are as they were.
fn assert_rm_refuses_a_dirty_path(name: &str, path: &str, content: &[u8]) {
    let mut contract = contract(name);
    contract.landed_feature();
    contract
        .fixture
        .write(&feature_checkout(), path.as_bytes(), content)
        .unwrap_or_else(|err| panic!("{err}"));
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    let refusal = rm_refusal(&object);
    assert_eq!(refusal["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(refusal["paths"], json!([path]), "paths");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(
        fs::read(contract.worktree_dir(NEW_BRANCH).join(path)).ok(),
        Some(content.to_vec()),
        "{path} in the worktree"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// The landed history plus an untracked `notes.txt` in `feature/x`'s
/// worktree: untracked work counts as dirty, so `wsx rm` refuses
/// `dirty_worktree` naming it and removes nothing.
#[test]
fn rm_refuses_untracked_files() {
    assert_rm_refuses_a_dirty_path("rm_untracked", "notes.txt", b"mine\n");
}

/// The landed history plus an uncommitted edit to the tracked `src/n.txt`:
/// `wsx rm` refuses `dirty_worktree` naming it and removes nothing.
#[test]
fn rm_refuses_a_dirty_worktree() {
    assert_rm_refuses_a_dirty_path("rm_dirty", "src/n.txt", b"n, edited\n");
}

/// The landed history with `src/n.txt` marked by `git update-index
/// <flag>` in `feature/x`'s worktree, then edited there: git status does
/// not show the edit, yet `wsx rm` exits 1, refusal `dirty_worktree`
/// naming it, and the branch, the record, the worktree and the edit are as
/// they were.
fn assert_rm_refuses_an_edit_hidden_by(name: &str, flag: &str) {
    let path = "src/n.txt";
    let content = b"n, hidden\n";
    let mut contract = contract(name);
    contract.landed_feature();
    contract
        .fixture
        .git_ok(&feature_checkout(), ["update-index", flag, path])
        .unwrap_or_else(|err| panic!("{err}"));
    contract
        .fixture
        .write(&feature_checkout(), path.as_bytes(), content)
        .unwrap_or_else(|err| panic!("{err}"));
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    let refusal = rm_refusal(&object);
    assert_eq!(refusal["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(refusal["paths"], json!([path]), "paths");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(
        fs::read(contract.worktree_dir(NEW_BRANCH).join(path)).ok(),
        Some(content.to_vec()),
        "{path} in the worktree"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// An edit to a tracked file marked assume-unchanged counts as dirty:
/// `wsx rm` refuses `dirty_worktree` naming it and removes nothing.
#[test]
fn rm_refuses_an_edit_hidden_by_assume_unchanged() {
    assert_rm_refuses_an_edit_hidden_by("rm_assume_unchanged", "--assume-unchanged");
}

/// An edit to a tracked file marked skip-worktree counts as dirty: `wsx
/// rm` refuses `dirty_worktree` naming it and removes nothing.
#[test]
fn rm_refuses_an_edit_hidden_by_skip_worktree() {
    assert_rm_refuses_an_edit_hidden_by("rm_skip_worktree", "--skip-worktree");
}

impl Contract {
    /// The workspace branch gains a submodule `sub` cloned from origin's
    /// URL, in a commit of its own, so a worktree `wsx new` makes after it
    /// holds `sub` as an empty, uninitialised directory.
    fn workspace_with_a_submodule(&mut self) {
        let url = String::from_utf8(self.git(&["remote", "get-url", "origin"]))
            .expect("git prints the URL as UTF-8");
        self.git(&[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            url.trim_end(),
            "sub",
        ]);
        self.fixture
            .commit(WORK, b"chore(ws): add a submodule\n")
            .unwrap_or_else(|err| panic!("{err}"));
    }

    /// `git submodule update --init` in `feature/x`'s worktree.
    fn init_feature_submodule(&self) {
        self.fixture
            .git_ok(
                &feature_checkout(),
                [
                    "-c",
                    "protocol.file.allow=always",
                    "submodule",
                    "update",
                    "--init",
                ],
            )
            .unwrap_or_else(|err| panic!("{err}"));
    }
}

/// The landed history on a workspace branch with a submodule `sub`, plus
/// a file written into `feature/x`'s uninitialised `sub` directory: git
/// status and ls-files --others do not show it, yet `wsx rm` exits 1,
/// refusal `dirty_worktree` naming `sub`, and nothing is removed.
#[test]
fn rm_refuses_files_in_an_uninitialised_submodule_directory() {
    let mut contract = contract("rm_submodule_files");
    contract.workspace_with_a_submodule();
    contract.landed_feature();
    contract
        .fixture
        .write(&feature_checkout(), b"sub/notes.txt", b"mine\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    let refusal = rm_refusal(&object);
    assert_eq!(refusal["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(refusal["paths"], json!(["sub"]), "paths");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(
        fs::read(contract.worktree_dir(NEW_BRANCH).join("sub/notes.txt")).ok(),
        Some(b"mine\n".to_vec()),
        "sub/notes.txt in the worktree"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// The landed history on a workspace branch with a submodule `sub`,
/// initialised in `feature/x`'s worktree: `wsx rm` exits 1, refusal
/// `dirty_worktree` naming `sub`, and nothing is removed.
#[test]
fn rm_refuses_an_initialised_submodule_without_force() {
    let mut contract = contract("rm_submodule_init");
    contract.workspace_with_a_submodule();
    contract.landed_feature();
    contract.init_feature_submodule();
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    let refusal = rm_refusal(&object);
    assert_eq!(refusal["kind"], json!("dirty_worktree"), "kind");
    assert_eq!(refusal["paths"], json!(["sub"]), "paths");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// The same history with `sub` initialised: `wsx rm --force` exits 0,
/// outcome `removed`, and the branch, its record and its worktree are gone.
#[test]
fn rm_force_removes_a_worktree_with_an_initialised_submodule() {
    let mut contract = contract("rm_submodule_force");
    contract.workspace_with_a_submodule();
    contract.landed_feature();
    contract.init_feature_submodule();
    let (object, _) = contract.rm_args(&["--force", NEW_BRANCH], 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    contract.assert_removed(NEW_BRANCH);
}

/// The landed history on a workspace branch with a submodule `sub` whose
/// directory in `feature/x`'s worktree stays empty: `wsx rm` exits 0,
/// outcome `removed`.
#[test]
fn rm_removes_a_worktree_with_an_empty_submodule_directory() {
    let mut contract = contract("rm_submodule_empty");
    contract.workspace_with_a_submodule();
    contract.landed_feature();
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    contract.assert_removed(NEW_BRANCH);
}

/// The landed history with `feature/x`'s worktree locked: `wsx rm --force`
/// exits 1, refusal `locked_worktree` whose fix is `git worktree unlock`
/// on that worktree, and nothing is removed.
#[test]
fn rm_refuses_a_locked_worktree_even_with_force() {
    let mut contract = contract("rm_locked");
    contract.landed_feature();
    contract.git(&["worktree", "lock", ".worktrees/feature/x"]);
    let refs = contract.all_refs();
    let (object, _) = contract.rm_args(&["--force", NEW_BRANCH], 1);
    let refusal = rm_refusal(&object);
    assert_eq!(refusal["kind"], json!("locked_worktree"), "kind");
    let fix = refusal["fix"].as_str().unwrap_or_default();
    assert!(fix.starts_with("git worktree unlock "), "fix: {fix}");
    assert!(fix.ends_with(".worktrees/feature/x"), "fix: {fix}");
    contract.assert_kept(NEW_BRANCH);
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// The landed history with `feature/x`'s worktree directory deleted while
/// git still registers it: `wsx rm` fails as sync does on a stale
/// worktree, exit 5, error kind `stale_worktree` naming `git worktree
/// prune`, and every ref is unchanged.
#[test]
fn rm_refuses_a_branch_whose_worktree_directory_is_gone() {
    let mut contract = contract("rm_gone_worktree");
    contract.landed_feature();
    let dir = contract.worktree_dir(NEW_BRANCH);
    fs::remove_dir_all(&dir).unwrap_or_else(|err| panic!("remove {}: {err}", dir.display()));
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 5);
    let error = failure(&object);
    assert_eq!(error["kind"], json!("stale_worktree"), "kind");
    let message = error["message"].as_str().expect("message is a string");
    assert!(message.contains("git worktree prune"), "message: {message}");
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// The landed history with `feature/x`'s worktree directory deleted, then
/// `git worktree prune`: no worktree holds the branch, and `wsx rm` exits
/// 0, outcome `removed` with no worktree, the branch and its record gone.
#[test]
fn rm_removes_a_branch_after_its_gone_worktree_is_pruned() {
    let mut contract = contract("rm_pruned_worktree");
    contract.landed_feature();
    let dir = contract.worktree_dir(NEW_BRANCH);
    fs::remove_dir_all(&dir).unwrap_or_else(|err| panic!("remove {}: {err}", dir.display()));
    contract.git(&["worktree", "prune"]);
    let (object, _) = contract.rm(NEW_BRANCH, 0);
    assert_eq!(object.get("outcome"), Some(&json!("removed")), "outcome");
    assert_eq!(object["worktree"], Value::Null, "worktree");
    contract.assert_removed(NEW_BRANCH);
}

/// The landed history with `feature/x`'s own worktree removed and the
/// branch checked out in the main worktree instead: `wsx rm` exits 1,
/// refusal `checked_out_elsewhere`, and nothing is removed.
#[test]
fn rm_refuses_a_branch_checked_out_in_the_main_worktree() {
    let mut contract = contract("rm_in_main");
    contract.landed_feature();
    contract.git(&["worktree", "remove", ".worktrees/feature/x"]);
    contract.git(&["checkout", "-q", NEW_BRANCH]);
    let refs = contract.all_refs();
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    assert_eq!(
        rm_refusal(&object)["kind"],
        json!("checked_out_elsewhere"),
        "kind"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
    assert_eq!(
        contract.git(&["symbolic-ref", "HEAD"]),
        b"refs/heads/feature/x\n",
        "the main worktree's HEAD"
    );
}

/// The history of `rm_refuses_a_branch_checked_out_in_the_main_worktree`:
/// `wsx rm`'s `checked_out_elsewhere` refusal names the main worktree,
/// `work`, as the branch's `worktree`.
#[test]
fn rm_reports_the_main_worktree_holding_the_branch() {
    let mut contract = contract("rm_in_main_reported");
    contract.landed_feature();
    contract.git(&["worktree", "remove", ".worktrees/feature/x"]);
    contract.git(&["checkout", "-q", NEW_BRANCH]);
    let (object, _) = contract.rm(NEW_BRANCH, 1);
    assert_eq!(
        rm_refusal(&object)["kind"],
        json!("checked_out_elsewhere"),
        "kind"
    );
    let work = contract.fixture.checkout(WORK);
    let main = work
        .canonicalize()
        .unwrap_or_else(|err| panic!("canonicalize {}: {err}", work.display()));
    assert_eq!(
        object.get("worktree"),
        Some(&json!(main.to_str().expect("a UTF-8 scratch path"))),
        "worktree"
    );
}

/// `wsx rm --force workspace/dev`: exits 1, refusal `protected_branch`,
/// and every ref is unchanged.
#[test]
fn rm_refuses_the_workspace_branch_even_with_force() {
    let contract = contract("rm_protected");
    let refs = contract.all_refs();
    let (object, _) = contract.rm_args(&["--force", "workspace/dev"], 1);
    assert_eq!(
        rm_refusal(&object)["kind"],
        json!("protected_branch"),
        "kind"
    );
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// A record `refs/wsx/new/feature/s` with no branch `feature/s`: `wsx rm
/// feature/s` exits 0, outcome `record_removed` with the record's target,
/// and the record is gone.
#[test]
fn rm_removes_a_stale_record() {
    let contract = contract("rm_stale_record");
    let head = contract.tip("HEAD");
    contract.git(&["update-ref", "refs/wsx/new/feature/s", &head]);
    let (object, _) = contract.rm("feature/s", 0);
    assert_eq!(
        object.get("outcome"),
        Some(&json!("record_removed")),
        "outcome"
    );
    assert_eq!(object.get("record"), Some(&json!(head)), "record");
    assert!(
        !contract.has_ref("refs/wsx/new/feature/s"),
        "feature/s's record"
    );
}

/// Neither a branch `feature/none` nor its record: `wsx rm` exits 1,
/// refusal `no_such_branch`, and every ref is unchanged.
#[test]
fn rm_of_an_unknown_branch_refuses() {
    let contract = contract("rm_unknown");
    let refs = contract.all_refs();
    let (object, _) = contract.rm("feature/none", 1);
    assert_eq!(rm_refusal(&object)["kind"], json!("no_such_branch"), "kind");
    assert_eq!(contract.all_refs(), refs, "the refs after the rm");
}

/// `rm`'s `discarded` member.
fn discarded(object: &Map<String, Value>) -> &Value {
    &object["discarded"]
}

/// `feature/x` adds the tracked `B.txt` and lands; then an edit to `B.txt`
/// and an untracked `a.txt` in its worktree: `wsx rm --force` exits 0,
/// removes the branch, its worktree and its record, and lists both paths
/// as discarded in byte order, in JSON and on stderr.
#[test]
fn rm_force_lists_discarded_paths_in_byte_order() {
    let mut contract = contract("rm_force_paths");
    contract.landed_upstream_unfetched_adding(b"B.txt", b"b\n");
    contract.synced();
    let checkout = feature_checkout();
    for (path, content) in [
        (b"B.txt".as_slice(), b"b, edited\n".as_slice()),
        (b"a.txt", b"a\n"),
    ] {
        contract
            .fixture
            .write(&checkout, path, content)
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let (object, stderr) = contract.rm_forced(NEW_BRANCH);
    assert_eq!(
        discarded(&object),
        &json!({"paths": ["B.txt", "a.txt"], "commits": []}),
        "discarded"
    );
    assert!(stderr.contains("  B.txt\n"), "stderr: {stderr}");
    assert!(stderr.contains("  a.txt\n"), "stderr: {stderr}");
    contract.assert_removed(NEW_BRANCH);
}

/// `feature/x` with two commits of its own, never landed into the
/// workspace branch: `wsx rm --force` exits 0 and lists both commits as
/// discarded, newest first, and the paths they add.
#[test]
fn rm_force_lists_discarded_commits_newest_first() {
    let mut contract = contract("rm_force_commits");
    contract.started_feature(RM_FILE.0, RM_FILE.1);
    let first = contract.tip("refs/heads/feature/x");
    let checkout = feature_checkout();
    contract
        .fixture
        .write(&checkout, b"src/m.txt", b"m\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract
        .fixture
        .commit(&checkout, b"feat: add m\n")
        .unwrap_or_else(|err| panic!("{err}"));
    let second = contract.tip("refs/heads/feature/x");
    let (object, stderr) = contract.rm_forced(NEW_BRANCH);
    assert_eq!(
        discarded(&object),
        &json!({"paths": ["src/m.txt", "src/n.txt"], "commits": [second, first]}),
        "discarded"
    );
    assert!(stderr.contains("feat: add m"), "stderr: {stderr}");
    contract.assert_removed(NEW_BRANCH);
}

/// `feature/x` landed into the workspace branch, its change pushed to the
/// remote's develop but not fetched: `wsx rm --force` exits 0, landed
/// null, and lists `src/n.txt` and the branch's commit as discarded.
#[test]
fn rm_force_removes_an_unlanded_branch() {
    let mut contract = contract("rm_force_unlanded");
    contract.landed_upstream_unfetched();
    let commit = contract.tip("refs/heads/feature/x");
    let (object, _) = contract.rm_forced(NEW_BRANCH);
    assert_eq!(object.get("landed"), Some(&Value::Null), "landed");
    assert_eq!(
        discarded(&object),
        &json!({"paths": ["src/n.txt"], "commits": [commit]}),
        "discarded"
    );
    contract.assert_removed(NEW_BRANCH);
}

/// The landed history with `feature/x`'s record deleted: `wsx rm --force`
/// exits 0 with record null and removes the branch and its worktree.
#[test]
fn rm_force_removes_an_unrecorded_branch() {
    let mut contract = contract("rm_force_unrecorded");
    contract.landed_feature();
    contract.git(&["update-ref", "-d", "refs/wsx/new/feature/x"]);
    let (object, _) = contract.rm_forced(NEW_BRANCH);
    assert_eq!(object.get("record"), Some(&Value::Null), "record");
    contract.assert_removed(NEW_BRANCH);
}

/// `feature/x` adds `src/n.txt`; `feature/y` adds `src/y.txt` and lands;
/// `wsx update feature/x` merges that in, and `wsx land feature/x`; the
/// remote's develop has neither change. `wsx rm --force feature/x` exits 0
/// and lists only `feature/x`'s own path and commit as discarded, never
/// `src/y.txt` or `feature/y`'s commit, and `feature/y`'s branch, record
/// and worktree are unchanged.
#[test]
fn rm_force_lists_only_the_branchs_own_unlanded_paths() {
    let mut contract = contract("rm_force_own_paths");
    contract.started_feature(RM_FILE.0, RM_FILE.1);
    let own = contract.tip("refs/heads/feature/x");
    contract.new_object(&["new", "--no-sync", "--json", "feature/y"]);
    let y = format!("{WORK}/.worktrees/feature/y");
    contract
        .fixture
        .write(&y, b"src/y.txt", b"y\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract
        .fixture
        .commit(&y, b"feat: add y\n")
        .unwrap_or_else(|err| panic!("{err}"));
    contract.land("feature/y", 0);
    let (updated, _) = contract.update(NEW_BRANCH, 0);
    assert_eq!(updated.get("outcome"), Some(&json!("merged")), "update");
    contract.land(NEW_BRANCH, 0);
    let kept =
        ["refs/heads/feature/y", "refs/wsx/new/feature/y"].map(|name| (name, contract.tip(name)));
    let (object, _) = contract.rm_forced(NEW_BRANCH);
    assert_eq!(
        discarded(&object),
        &json!({"paths": ["src/n.txt"], "commits": [own]}),
        "discarded"
    );
    contract.assert_removed(NEW_BRANCH);
    for (name, tip) in &kept {
        assert_eq!(&contract.tip(name), tip, "{name}");
    }
    assert!(
        contract.worktree_dir("feature/y").is_dir(),
        "feature/y's worktree directory"
    );
}

/// The landed history, clean: `wsx rm --force` exits 0, discards nothing,
/// and its human output prints no discard line.
#[test]
fn rm_force_on_a_landed_branch_discards_nothing() {
    let mut contract = contract("rm_force_landed");
    contract.landed_feature();
    let (object, stderr) = contract.rm_forced(NEW_BRANCH);
    assert_eq!(
        discarded(&object),
        &json!({"paths": [], "commits": []}),
        "discarded"
    );
    assert!(!stderr.contains("discard"), "stderr: {stderr}");
    contract.assert_removed(NEW_BRANCH);
}

/// What a shell would run if it read a relayed name or line as code.
const PWNED: &str = "touch${IFS}PWNED";

/// Git error text no part of which wsx wrote: its later lines start with a
/// tab and with spaces, as wsx's own command lines do, and hold a command.
const RELAYED: &str =
    "fatal: RELAYED text\n\ttouch PWNED; $(touch PWNED)\n  touch PWNED\nhint: RELAYED end\n";

/// The arguments `spec`'s command is run with in
/// `every_command_indents_only_the_commands_wsx_wrote`. The match is
/// exhaustive, so a new command needs a line here to compile.
fn paste_argv(spec: &CommandSpec) -> Vec<OsString> {
    let operands: &[&str] = match spec.id {
        CommandId::PrePush => &["origin", "url"],
        CommandId::New => &["feature/y"],
        CommandId::Update | CommandId::Land | CommandId::Rm | CommandId::Cut => &["feature/x"],
        CommandId::Check
        | CommandId::Sync
        | CommandId::PreCommit
        | CommandId::InstallHooks
        | CommandId::Init
        | CommandId::Status
        | CommandId::Doctor => &[],
    };
    [spec.name]
        .iter()
        .chain(operands)
        .map(OsString::from)
        .collect()
}

/// One repository `every_command_indents_only_the_commands_wsx_wrote` runs
/// every command in, and what each must print there.
struct PasteCase<'a> {
    name: &'a str,
    contract: &'a Contract,
    cwd: PathBuf,
    input: CaseInput,
    /// The text of the case that has to reach the output.
    injected: &'a str,
    /// The words of each command line wsx writes here, in order.
    commands: Vec<Vec<&'a str>>,
    /// Why a command cannot print `injected`; it must then print neither
    /// that nor a command line.
    exempt: fn(CommandId) -> Option<&'static str>,
}

/// The words of each `git` or `wsx` command `sh` runs for `line`, both being
/// functions that only report their arguments. The line runs in an empty
/// directory with the real PATH, and must succeed and leave it empty.
fn pasted_words(contract: &Contract, line: &str) -> Result<Vec<Vec<String>>, String> {
    let dir = contract.fixture.root.join("paste");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let script = format!(
        "exec 3>&1\nsaid() {{ printf '%s\\0' \"$@\" >&3; printf '\\n\\0' >&3; }}\n\
         git() {{ said git \"$@\"; }}\nwsx() {{ said wsx \"$@\"; }}\n{line}\n"
    );
    let output = command("sh", &dir, &contract.fixture.env)
        .args(["-c", &script])
        .output()
        .expect("spawn sh");
    if !output.status.success() || fs::read_dir(&dir).unwrap().count() != 0 {
        return Err(format!("{line:?} ran more than a command: {output:?}"));
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(text
        .split("\n\0")
        .filter(|command| !command.is_empty())
        .map(|command| {
            let words = command.strip_suffix('\0').unwrap_or(command);
            words.split('\0').map(str::to_owned).collect()
        })
        .collect())
}

/// #143, D-40: an indented line is a command wsx wrote, in the output of every
/// command of `COMMANDS`: a tab in every one, and two spaces in the reports of
/// doctor and install-hooks (elsewhere two spaces start a list row or a block
/// quoting git). Each such line has to read back through sh as exactly the
/// words expected in its case, so a relayed line, which none expects, fails
/// whatever it looks like. The cases: git failing with an error text that has
/// lines indented like commands; a directory whose name holds such a line; a
/// base remote whose name starts with a dash, or holds shell syntax; a treeless
/// clone whose workspace branch's name does; and a blocked hook registration.
/// Controls: the last three print a real command line, and a name or a relayed
/// line read as it came makes the file. The JSON `message` keeps git's text as
/// git wrote it.
#[test]
fn every_command_indents_only_the_commands_wsx_wrote() {
    let relaying = contract("paste_relay");
    let text = relaying.fixture.root.join("relayed.txt");
    fs::write(&text, RELAYED).unwrap();
    let fail = format!(
        "[ \"$1\" = version ] || [ \"$1\" = --version ] || {{ cat {} >&2; exit 128; }}",
        sh_quote(&text)
    );
    let push = relaying.push_line("refs/heads/workspace/dev", "refs/heads/feature/leak");
    let input = CaseInput {
        args: Vec::new(),
        stdin: push,
        ..CaseInput::default()
    };
    let failing_git = CaseInput {
        env: relaying.git_wrapper("", &fail).env,
        ..input.clone()
    };

    let outside = contract("paste_path");
    let directory = outside.fixture.root.join(format!("up\n\t{PWNED}"));
    fs::create_dir(&directory).unwrap();

    let syntax = format!("x;{PWNED};");
    let dash = format!("-{syntax}");
    let with_remote = |case: &str, remote: &str| {
        let contract = contract(case);
        append_common_config(
            &contract,
            &format!("[remote \"{remote}\"]\n\turl = nowhere\n"),
        );
        contract.git(&["config", "--local", "wsx.baseRemote", remote]);
        contract
    };
    let dashed = with_remote("paste_dash", &dash);
    let quoted = with_remote("paste_syntax", &syntax);

    let mut treeless = treeless_clone("paste_treeless");
    let branch = format!("refs/heads/{syntax}");
    let refspec = format!("workspace/dev:{branch}");
    treeless
        .fixture
        .advance_remote("origin", "workspace/dev", |fixture, clone| {
            fixture.write(clone, b"src/new/deep.txt", b"upstream\n")?;
            fixture.commit(clone, b"feat: a new directory\n")
        })
        .and_then(|()| {
            let fetch = ["fetch", "--quiet", "origin", &refspec];
            treeless.fixture.git_ok(PARTIAL, fetch)?;
            let set = ["config", "--local", "wsx.sourceBranch", &syntax];
            treeless.fixture.git_ok(PARTIAL, set)
        })
        .unwrap_or_else(|err| panic!("{err}"));

    let blocked = contract("paste_hooks");
    blocked.git(&["config", "--local", "hook.wsx-pre-commit.enabled", "false"]);

    let no_model = |id| match id {
        CommandId::PreCommit => Some("on this branch it applies no rule and reads no model"),
        CommandId::InstallHooks => Some("it registers hooks and reads no model"),
        _ => None,
    };
    let cases = [
        PasteCase {
            name: "relayed",
            contract: &relaying,
            cwd: relaying.fixture.checkout(WORK),
            input: failing_git,
            injected: "touch PWNED; $(touch PWNED)",
            commands: vec![],
            exempt: |_| None,
        },
        PasteCase {
            name: "path",
            contract: &outside,
            cwd: directory,
            input: input.clone(),
            injected: PWNED,
            commands: vec![],
            exempt: |id| {
                (id == CommandId::InstallHooks)
                    .then_some("it asks git for the repository, and git names no path")
            },
        },
        PasteCase {
            name: "dash",
            contract: &dashed,
            cwd: dashed.fixture.checkout(WORK),
            input: input.clone(),
            injected: &dash,
            commands: vec![],
            exempt: no_model,
        },
        PasteCase {
            name: "syntax",
            contract: &quoted,
            cwd: quoted.fixture.checkout(WORK),
            input: input.clone(),
            injected: &syntax,
            commands: vec![vec!["git", "fetch", &syntax]],
            exempt: no_model,
        },
        PasteCase {
            name: "treeless",
            contract: &treeless,
            cwd: treeless.fixture.checkout(PARTIAL),
            input: input.clone(),
            injected: &syntax,
            commands: vec![vec!["git", "ls-tree", "--full-tree", "-r", "-t", &branch]],
            exempt: no_model,
        },
        PasteCase {
            name: "hooks",
            contract: &blocked,
            cwd: blocked.fixture.checkout(WORK),
            input,
            injected: "hook.wsx-pre-commit",
            commands: vec![
                vec![
                    "git",
                    "config",
                    "--local",
                    "--remove-section",
                    "hook.wsx-pre-commit",
                ],
                vec!["wsx", "install-hooks"],
            ],
            exempt: |id| match id {
                CommandId::Doctor | CommandId::InstallHooks => None,
                _ => Some("only doctor and install-hooks report on the registration"),
            },
        },
    ];
    let mut wrong = Vec::new();
    for case in &cases {
        for spec in COMMANDS {
            let label = format!("{}, {}", case.name, spec.name);
            let mut argv = paste_argv(spec);
            let env = &case.contract.fixture.env;
            let output = run_wsx_in(&case.cwd, env, &argv, &case.input);
            let text = [output.stdout.as_slice(), b"\n", &output.stderr].concat();
            let text = String::from_utf8_lossy(&text);
            let spaces = matches!(spec.id, CommandId::Doctor | CommandId::InstallHooks);
            let read: Result<Vec<_>, String> = text
                .lines()
                .filter(|line| line.starts_with('\t') || spaces && line.starts_with("  "))
                .map(|line| pasted_words(case.contract, line))
                .collect();
            let read = read.map(|lines| lines.concat());
            let exempt = (case.exempt)(spec.id);
            let expected = match exempt {
                Some(_) => vec![],
                None => case.commands.clone(),
            };
            if !read.as_ref().is_ok_and(|read| *read == expected) {
                wrong.push(format!("{label}: {read:?}, not {expected:?}:\n{text}"));
            }
            if text.contains(case.injected) != exempt.is_none() {
                wrong.push(format!(
                    "{label}: exempt: {exempt:?}, and it printed:\n{text}"
                ));
            }
            if case.name == "relayed" {
                argv.push("--json".into());
                let object = one_object(&run_wsx_in(&case.cwd, env, &argv, &case.input));
                let message = object["error"]["message"].as_str().unwrap_or_default();
                if !message.contains(RELAYED.trim_end()) {
                    wrong.push(format!("{label}: the JSON message: {message:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for raw in [format!("git fetch {syntax}"), "\ttouch PWNED".to_owned()] {
        assert!(pasted_words(&quoted, &raw).is_err(), "control: {raw}");
    }
}
