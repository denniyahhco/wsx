//! Sync: merging the integration branch into the workspace branch.
//!
//! `self_test` is the oracle's self-test (HARN-01): devflow's
//! `sync-workspace.sh` runs from the patched copy against a devflow-shaped
//! fixture and must produce exactly the stated outcome. The HARN-06 cases
//! (plan 02-12) sync after a squash-merged PR, in a fork layout and in a repo
//! with no GSD files, each with a counterpart.

use std::ffi::OsStr;

use crate::action::Action;
use crate::fixture::{ACTION_TIME, Fixture, Ident, RepoConfig, T0, TICK, WORK};
use crate::outcome::{
    CheckoutExpect, CommitExpect, FileExpect, FilesExpect, Outcome, RefExpect, RefsExpect, Tip,
    TreeEntry,
};
use crate::scenario::{Case, CaseKind, Class, FixtureFn, OracleSide, Role, Scenario};

/// A file path and its content.
pub type File = (&'static [u8], &'static [u8]);

/// The files of fixture commit 0 on the integration branch.
pub const SEED_FILES: [File; 2] = [(b"README.md", b"# Fixture\n"), (b"src/a.txt", b"a\n")];

/// The files fixture commit 1 adds on the workspace branch.
pub const WORKSPACE_FILES: [File; 4] = [
    (
        b".planning/ROADMAP.md",
        b"# Roadmap\n\n### Phase 1: Example\n",
    ),
    (b".planning/STATE.md", b"# State\n"),
    (b".workspace-divergence", b"only .wsx.conf\n"),
    (
        b".wsx.conf",
        b"only .planning\nonly .workspace-divergence\n",
    ),
];

/// The ref of the workspace branch every preset checks out in `work`.
pub const WORKSPACE_REF: &str = "refs/heads/workspace/dev";

/// `work` on the workspace branch, the only checkout a sync leaves.
pub fn work_on_workspace() -> Vec<CheckoutExpect> {
    vec![CheckoutExpect::on(WORK, WORKSPACE_REF)]
}

/// The ref holding wsx sync's record for the workspace branch both presets
/// check out (D-01).
pub const RECORD_REF: &str = "refs/wsx/synced/workspace/dev";

/// The record wsx writes and the oracle does not (D-18): `RECORD_REF` at the
/// tip of `<remote>/develop` after the action.
pub fn record_at(remote: &str) -> Vec<RefExpect> {
    vec![RefExpect {
        name: RECORD_REF.to_owned(),
        tip: Tip::SameAs(format!("refs/remotes/{remote}/develop")),
    }]
}

/// The file fixture commit 2 adds on the remote integration branch.
pub const B_FILE: File = (b"src/b.txt", b"b\n");

/// The file a later commit adds on the remote integration branch, after a
/// recorded sync.
pub const C_FILE: File = (b"src/c.txt", b"c\n");

/// Fixture step: `origin/develop` gains commit 2, `feat: add b`.
pub fn advance_develop(fixture: &mut Fixture) -> Result<(), String> {
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, B_FILE.0, B_FILE.1)?;
        fixture.commit(clone, b"feat: add b\n")
    })
}

/// Fixture steps: `advance_develop`, then the sync a user ran by hand in
/// `work`: fetch, a `--no-ff` merge of `origin/develop` into `workspace/dev`
/// (the next fixture commit) and the record set to `origin/develop`. The
/// step then fails unless the record and the tracking ref name one commit.
pub fn recorded_sync(fixture: &mut Fixture) -> Result<(), String> {
    advance_develop(fixture)?;
    fixture.git_ok(WORK, ["fetch", "--quiet", "origin"])?;
    fixture.git_tick(
        WORK,
        [
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "chore: sync develop into workspace/dev",
            "refs/remotes/origin/develop",
        ],
    )?;
    fixture.git_ok(
        WORK,
        ["update-ref", RECORD_REF, "refs/remotes/origin/develop"],
    )?;
    let record = fixture.git_ok(WORK, ["rev-parse", RECORD_REF])?;
    let tracking = fixture.git_ok(WORK, ["rev-parse", "refs/remotes/origin/develop"])?;
    if record == tracking {
        Ok(())
    } else {
        Err(format!(
            "{RECORD_REF} is {} but refs/remotes/origin/develop is {}",
            String::from_utf8_lossy(&record).trim_end(),
            String::from_utf8_lossy(&tracking).trim_end()
        ))
    }
}

/// Fixture steps: `recorded_sync`, then `origin/develop` advances ordinarily
/// with `feat: add c`, adding `src/c.txt`.
pub fn advanced_after_sync(fixture: &mut Fixture) -> Result<(), String> {
    recorded_sync(fixture)?;
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, C_FILE.0, C_FILE.1)?;
        fixture.commit(clone, b"feat: add c\n")
    })
}

/// Fixture steps: `recorded_sync`, then `origin/develop` is rewritten: its
/// `feat: add b` dropped and `feat: add c` committed on the initial commit
/// in its place, then force-pushed.
pub fn rewritten_after_sync(fixture: &mut Fixture) -> Result<(), String> {
    recorded_sync(fixture)?;
    fixture.rewrite_remote("origin", "develop", |fixture, clone| {
        fixture.git_ok(clone, ["reset", "--quiet", "--hard", "HEAD~1"])?;
        fixture.write(clone, C_FILE.0, C_FILE.1)?;
        fixture.commit(clone, b"feat: add c\n")
    })
}

pub fn tree(files: &[File]) -> Vec<TreeEntry> {
    files
        .iter()
        .map(|(path, content)| TreeEntry::file(path, content))
        .collect()
}

pub fn date(epoch: i64) -> String {
    format!("{epoch} +0000")
}

/// Sync in `work` after `origin/develop` advanced: develop is fetched and
/// fast-forwarded, and the workspace branch gets a two-parent merge commit
/// made by the config identity at the action instant.
fn self_test() -> Scenario {
    let harness = Ident::harness();
    let feat_b = CommitExpect {
        message: b"feat: add b\n".to_vec(),
        author: Ident::ada(),
        author_date: date(T0 + 2 * TICK),
        committer_name: harness.name.clone(),
        committer_email: harness.email.clone(),
        parents: vec![b"chore: initial commit".to_vec()],
        tree: tree(&[SEED_FILES[0], SEED_FILES[1], B_FILE]),
        signed: false,
    };
    let all_files: Vec<File> = SEED_FILES
        .into_iter()
        .chain([B_FILE])
        .chain(WORKSPACE_FILES)
        .collect();
    let merge = CommitExpect {
        message: b"chore: sync develop into workspace/dev\n".to_vec(),
        author: harness.clone(),
        author_date: date(ACTION_TIME),
        committer_name: harness.name.clone(),
        committer_email: harness.email.clone(),
        parents: vec![
            b"chore(ws): add workspace files".to_vec(),
            b"feat: add b".to_vec(),
        ],
        tree: tree(&all_files),
        signed: false,
    };
    let tip = |name: &str, tip: Tip| RefExpect {
        name: name.to_owned(),
        tip,
    };
    Scenario::new(
        "self_test",
        Case::new(
            RepoConfig::devflow(),
            advance_develop,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(Outcome {
            exit: 0,
            refs: RefsExpect::exactly(vec![
                tip("refs/heads/develop", Tip::Commit(feat_b.clone())),
                tip("refs/heads/workspace/dev", Tip::Commit(merge.clone())),
                tip("refs/remotes/origin/HEAD", Tip::Unchanged),
                tip("refs/remotes/origin/develop", Tip::Commit(feat_b.clone())),
                tip("refs/remotes/origin/workspace/dev", Tip::Unchanged),
            ]),
            new_commits: vec![feat_b, merge],
            files: FilesExpect::Exactly {
                files: all_files
                    .iter()
                    .map(|(path, content)| FileExpect::plain(WORK, path, content))
                    .collect(),
                checkouts: work_on_workspace(),
            },
        })
        .rust_refs(record_at("origin")),
    )
}

/// The configured extra fetch rule resolves through a symbolic ref to an
/// unrelated local branch. The tagged incoming commit must not introduce its
/// tag or move either of the additional tracking refs.
fn advance_with_overlapping_refspec(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["branch", "victim", "refs/heads/develop"])?;
    fixture.git_ok(
        WORK,
        [
            "symbolic-ref",
            "refs/remotes/origin/side",
            "refs/heads/victim",
        ],
    )?;
    fixture.git_ok(
        WORK,
        [
            "update-ref",
            "refs/remotes/origin/develop-shadow",
            "refs/heads/develop",
        ],
    )?;
    fixture.git_ok(
        WORK,
        [
            "config",
            "--add",
            "remote.origin.fetch",
            "+refs/heads/develop:refs/remotes/origin/side",
        ],
    )?;
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, B_FILE.0, B_FILE.1)?;
        fixture.commit(clone, b"feat: add b\n")?;
        fixture.git_ok(clone, ["tag", "incoming"])?;
        fixture.git_ok(clone, ["push", "--quiet", "origin", "refs/tags/incoming"])?;
        Ok(())
    })
}

fn isolated_fetch_with_symbolic_destination() -> Scenario {
    let mut subject = self_test().subject;
    subject.fixture = advance_with_overlapping_refspec;
    subject.rust_refs.push(RefExpect {
        name: "refs/heads/victim".to_owned(),
        tip: Tip::Unchanged,
    });
    subject.rust_refs.extend(
        [
            "refs/remotes/origin/side",
            "refs/remotes/origin/develop-shadow",
        ]
        .into_iter()
        .map(|name| RefExpect {
            name: name.to_owned(),
            tip: Tip::Unchanged,
        }),
    );
    Scenario::new(
        "isolated_fetch_with_symbolic_destination",
        subject.oracle(OracleSide::NotImplemented {
            why: "the oracle does not isolate fetch updates from configured refspecs or tags",
        }),
    )
}

/// No fixture steps beyond the preset.
fn no_steps(_: &mut Fixture) -> Result<(), String> {
    Ok(())
}

/// Sync in `work` when the workspace branch already contains the integration
/// branch: nothing changes, and the script still exits 0.
fn already_up_to_date() -> Scenario {
    Scenario::new(
        "already_up_to_date",
        Case::new(
            RepoConfig::devflow(),
            no_steps,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(Outcome {
            exit: 0,
            refs: RefsExpect::Unchanged,
            new_commits: Vec::new(),
            files: FilesExpect::Unchanged,
        })
        .rust_refs(record_at("origin")),
    )
}

// ------------------------------------------------------- HARN-06 cases

/// The files the no-GSD preset's commit 1 adds on the workspace branch.
pub const NO_GSD_FILES: [File; 2] = [
    (b".wsx.conf", b"only notes\n"),
    (b"notes/todo.md", b"todo\n"),
];

/// A commit authored by Ada Author at fixture commit `tick` and committed by
/// the config identity, with one parent (subject `parent`) and `files` as its
/// whole tree.
pub fn fixture_commit(message: &[u8], tick: i64, parent: &[u8], files: &[File]) -> CommitExpect {
    let harness = Ident::harness();
    CommitExpect {
        message: message.to_vec(),
        author: Ident::ada(),
        author_date: date(T0 + tick * TICK),
        committer_name: harness.name,
        committer_email: harness.email,
        parents: vec![parent.to_vec()],
        tree: tree(files),
        signed: false,
    }
}

/// The seed files, `src/b.txt` and `workspace_files`: the tree of a
/// workspace branch after a sync merged `feat: add b` or its squash.
pub fn synced_files(workspace_files: &[File]) -> Vec<File> {
    SEED_FILES
        .into_iter()
        .chain([B_FILE])
        .chain(workspace_files.iter().copied())
        .collect()
}

/// The merge a sync makes on `workspace/dev` (tip subject `ours`) of
/// `theirs`: two parents, made by the config identity at the action instant,
/// with the tree `synced_files(workspace_files)`.
pub fn sync_merge(ours: &[u8], theirs: &CommitExpect, workspace_files: &[File]) -> CommitExpect {
    let harness = Ident::harness();
    CommitExpect {
        message: b"chore: sync develop into workspace/dev\n".to_vec(),
        author: harness.clone(),
        author_date: date(ACTION_TIME),
        committer_name: harness.name.clone(),
        committer_email: harness.email.clone(),
        parents: vec![ours.to_vec(), subject_of(theirs)],
        tree: tree(&synced_files(workspace_files)),
        signed: false,
    }
}

/// The outcome of a sync that fetches `theirs` from `remote`'s `develop`,
/// fast-forwards local `develop` to it and merges it into `workspace/dev`
/// (tip subject `ours`) with `sync_merge`. The work checkout then holds
/// `synced_files(workspace_files)`; the `unchanged` refs keep their tips.
pub fn synced(
    remote: &str,
    theirs: CommitExpect,
    ours: &[u8],
    workspace_files: &[File],
    unchanged: &[&str],
) -> Outcome {
    let all_files = synced_files(workspace_files);
    let merge = sync_merge(ours, &theirs, workspace_files);
    let tip = |name: &str, tip: Tip| RefExpect {
        name: name.to_owned(),
        tip,
    };
    let mut refs = vec![
        tip("refs/heads/develop", Tip::Commit(theirs.clone())),
        tip("refs/heads/workspace/dev", Tip::Commit(merge.clone())),
        tip(&format!("refs/remotes/{remote}/HEAD"), Tip::Unchanged),
        tip(
            &format!("refs/remotes/{remote}/develop"),
            Tip::Commit(theirs.clone()),
        ),
        tip("refs/remotes/origin/workspace/dev", Tip::Unchanged),
    ];
    refs.extend(unchanged.iter().map(|name| tip(name, Tip::Unchanged)));
    Outcome {
        exit: 0,
        refs: RefsExpect::exactly(refs),
        new_commits: vec![theirs, merge],
        files: FilesExpect::Exactly {
            files: all_files
                .iter()
                .map(|(path, content)| FileExpect::plain(WORK, path, content))
                .collect(),
            checkouts: work_on_workspace(),
        },
    }
}

/// The first line of a commit's message.
fn subject_of(commit: &CommitExpect) -> Vec<u8> {
    commit
        .message
        .split(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default()
        .to_vec()
}

/// An action that changes nothing and exits `exit`.
pub fn no_change(exit: i32) -> Outcome {
    Outcome {
        exit,
        refs: RefsExpect::Unchanged,
        new_commits: Vec::new(),
        files: FilesExpect::Unchanged,
    }
}

/// Fixture steps: `feature/topic` from `workspace/dev` commits `feat: add b`
/// (fixture commit 2, adding `src/b.txt`) and is landed into `workspace/dev`
/// with a `--no-ff` merge `chore: land feature/topic` (fixture commit 3).
pub fn land_topic(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["checkout", "--quiet", "-b", "feature/topic"])?;
    fixture.write(WORK, B_FILE.0, B_FILE.1)?;
    fixture.commit(WORK, b"feat: add b\n")?;
    fixture.git_ok(WORK, ["checkout", "--quiet", "workspace/dev"])?;
    fixture.git_tick(
        WORK,
        [
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "chore: land feature/topic",
            "feature/topic",
        ],
    )?;
    Ok(())
}

/// Fixture steps: `land_topic`, then `origin/develop` gains the PR's squash
/// commit `feat: add b (#1)` (fixture commit 4), adding the same `src/b.txt`.
pub fn land_topic_then_squash(fixture: &mut Fixture) -> Result<(), String> {
    land_topic(fixture)?;
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, B_FILE.0, B_FILE.1)?;
        fixture.commit(clone, b"feat: add b (#1)\n")
    })
}

/// Sync after a PR was squash-merged into `origin/develop`, when the
/// workspace branch already landed the same change from `feature/topic`.
/// The expectation comes from WSYNC-01: `origin/develop` is merged into the
/// workspace branch with a real merge, and both sides add the same
/// `src/b.txt`, so the merge is clean and its tree holds the file once.
///
/// Counterpart: the same fixture before the squash lands. `origin/develop`
/// is then already contained in the workspace branch, and WSYNC-02 makes the
/// sync a no-op with exit 0.
fn after_squash_merged_pr() -> Scenario {
    let squash = fixture_commit(
        b"feat: add b (#1)\n",
        4,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE],
    );
    let sync = |fixture: FixtureFn| {
        Case::new(
            RepoConfig::devflow(),
            fixture,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
    };
    Scenario::new(
        "after_squash_merged_pr",
        sync(land_topic_then_squash)
            .expect(synced(
                "origin",
                squash,
                b"chore: land feature/topic",
                &WORKSPACE_FILES,
                &["refs/heads/feature/topic"],
            ))
            .rust_refs(record_at("origin")),
    )
    .control(
        Role::Counterpart,
        sync(land_topic)
            .expect(no_change(0))
            .rust_refs(record_at("origin")),
    )
    .harn06(CaseKind::SquashMerged)
}

/// Fixture step: `upstream/develop` gains `feat: add b` at the next tick.
pub fn advance_upstream(fixture: &mut Fixture) -> Result<(), String> {
    fixture.advance_remote("upstream", "develop", |fixture, clone| {
        fixture.write(clone, B_FILE.0, B_FILE.1)?;
        fixture.commit(clone, b"feat: add b\n")
    })
}

/// Fixture steps: `advance_upstream`, then `upstream`'s URL in `work` is
/// pointed at `remotes/missing.git` under the scenario root, a path that does
/// not exist (the step fails if it does).
fn advance_upstream_then_break_its_url(fixture: &mut Fixture) -> Result<(), String> {
    advance_upstream(fixture)?;
    let missing = fixture.root.join("remotes").join("missing.git");
    if missing.exists() {
        return Err(format!("{} exists", missing.display()));
    }
    fixture.git_ok(
        WORK,
        [
            OsStr::new("remote"),
            OsStr::new("set-url"),
            OsStr::new("upstream"),
            missing.as_os_str(),
        ],
    )?;
    Ok(())
}

/// The start of wsx's report of the failed fetch from `upstream`.
const FETCH_FAILED_WSX: &[u8] = b"wsx sync: git fetch --porcelain --verbose --no-tags --refmap= \
--end-of-options upstream +refs/heads/develop:refs/remotes/upstream/develop exited 128: fatal: ";

/// Why a failed fetch differs from the oracle's exit.
const FETCH_FAILS_EXIT: &str = "a failed fetch is exit 6, git failed, under IF-01, where the \
     oracle passes git's 128 through (D-05, D-16)";

/// wsx's refusal when `wsx.baseRemote` names a removed remote.
const NO_SUCH_REMOTE_WSX: &[u8] =
    b"wsx sync: wsx.baseRemote names the remote upstream, which this repository does not define.\n";

/// Why a removed base remote differs from the oracle's exit.
const REMOTE_GONE_EXIT: &str = "wsx.baseRemote naming a remote the repository does not define is \
     invalid configuration, exit 4, before any fetch; the oracle passes git's 128 through";

/// Fixture steps: `advance_upstream`, then the `upstream` remote is removed
/// from `work`, taking its remote-tracking refs with it.
fn advance_upstream_then_drop_it(fixture: &mut Fixture) -> Result<(), String> {
    advance_upstream(fixture)?;
    fixture.git_ok(WORK, ["remote", "remove", "upstream"])?;
    Ok(())
}

/// Sync in a fork layout: the integration branch comes from the base remote
/// `upstream`, and the push remote `origin` has no `develop`. The expectation
/// comes from WSYNC-01 (merge `<base-remote>/<integration>`) and CONF-04 (the
/// base remote is configured separately from the push remote): `upstream/develop`
/// is fetched, local `develop` fast-forwarded to it and merged into the
/// workspace branch. The oracle runs `sync-workspace.sh upstream develop`.
///
/// Counterpart: `upstream`'s URL points at a missing path, so the fetch
/// fails. wsx exits 6 (git failed, D-05) with refs, commits and files
/// unchanged, and the oracle passes git's 128 through.
fn fork_layout() -> Scenario {
    let feat_b = fixture_commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE],
    );
    let sync = |fixture: FixtureFn| {
        Case::new(
            RepoConfig::devflow().with_remotes("upstream", "origin"),
            fixture,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
    };
    Scenario::new(
        "fork_layout",
        sync(advance_upstream)
            .expect(synced(
                "upstream",
                feat_b,
                b"chore(ws): add workspace files",
                &WORKSPACE_FILES,
                &[],
            ))
            .rust_refs(record_at("upstream")),
    )
    .control(
        Role::Counterpart,
        sync(advance_upstream_then_break_its_url)
            .expect(no_change(6))
            .class(Class::Regression {
                reason: FETCH_FAILS_EXIT,
            })
            .oracle(OracleSide::Recorded(no_change(128)))
            .oracle_stderr(b"' does not appear to be a git repository\n")
            .rust_stderr(FETCH_FAILED_WSX),
    )
    .harn06(CaseKind::ForkLayout)
}

/// D-16: `wsx.baseRemote` names `upstream` after the remote was removed.
/// wsx refuses with invalid configuration, exit 4, before any fetch; the
/// oracle's fetch fails and it passes git's 128 through. Nothing changes on
/// either side.
fn base_remote_removed() -> Scenario {
    Scenario::new(
        "base_remote_removed",
        Case::new(
            RepoConfig::devflow().with_remotes("upstream", "origin"),
            advance_upstream_then_drop_it,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(no_change(4))
        .class(Class::Regression {
            reason: REMOTE_GONE_EXIT,
        })
        .oracle(OracleSide::Recorded(no_change(128)))
        .oracle_stderr(b"fatal: 'upstream' does not appear to be a git repository\n")
        .rust_stderr(NO_SUCH_REMOTE_WSX),
    )
}

/// Sync in a repo with no GSD, devflow or agent files: the workspace branch
/// adds only `notes/todo.md` and a `.wsx.conf` naming `notes`. The
/// expectation comes from WSYNC-01 and IF-02 (wsx needs none of those files):
/// `origin/develop` is merged as in a devflow repo, and the merge's tree holds
/// the seed files, `src/b.txt`, `notes/todo.md` and `.wsx.conf`, nothing else.
///
/// Counterpart: the same repo already up to date, a no-op with exit 0
/// (WSYNC-02). Clean control: the same sync in the devflow layout, the
/// configured run IF-02 compares the no-GSD subject with.
fn no_gsd_repo() -> Scenario {
    let feat_b = fixture_commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE],
    );
    let sync = |fixture: FixtureFn| {
        Case::new(
            RepoConfig::no_gsd(),
            fixture,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
    };
    Scenario::new(
        "no_gsd_repo",
        sync(advance_develop)
            .expect(synced(
                "origin",
                feat_b,
                b"chore(ws): add workspace files",
                &NO_GSD_FILES,
                &[],
            ))
            .rust_refs(record_at("origin")),
    )
    .control(
        Role::Counterpart,
        sync(no_steps)
            .expect(no_change(0))
            .rust_refs(record_at("origin")),
    )
    .control(
        Role::Clean,
        Case::new(
            RepoConfig::devflow(),
            advance_develop,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(synced(
            "origin",
            fixture_commit(
                b"feat: add b\n",
                2,
                b"chore: initial commit",
                &[SEED_FILES[0], SEED_FILES[1], B_FILE],
            ),
            b"chore(ws): add workspace files",
            &WORKSPACE_FILES,
            &[],
        ))
        .rust_refs(record_at("origin")),
    )
    .harn06(CaseKind::NoGsd)
}

// ------------------------------------------- where the merge happens

/// The feature worktree's checkout, under `work`'s built-in worktree
/// directory.
const FEATURE_CHECKOUT: &str = "work/.worktrees/feature";

/// Fixture step: `work` gains the linked worktree `.worktrees/feature` on a
/// new branch `feature/topic` at the workspace tip. The step then asks the
/// worktree for its branch and fails unless it is `feature/topic`.
fn feature_worktree(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feature/topic",
            ".worktrees/feature",
        ],
    )?;
    let branch = fixture.git_ok(FEATURE_CHECKOUT, ["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch == b"feature/topic\n" {
        Ok(())
    } else {
        Err(format!(
            "the feature worktree reports branch {:?}, not feature/topic",
            String::from_utf8_lossy(&branch)
        ))
    }
}

/// Fixture step: `work` detaches its HEAD at the workspace tip, so no
/// worktree has the workspace branch checked out. The step then fails unless
/// `symbolic-ref -q HEAD` finds no branch there.
fn detach_work(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["checkout", "--quiet", "--detach"])?;
    let head = fixture.git(WORK, ["symbolic-ref", "-q", "HEAD"])?;
    if head.status.success() {
        Err(format!(
            "work's HEAD still names a branch after --detach: {:?}",
            String::from_utf8_lossy(&head.stdout)
        ))
    } else {
        Ok(())
    }
}

/// Fixture steps: `advance_develop`, then `detach_work`.
fn advance_then_detach(fixture: &mut Fixture) -> Result<(), String> {
    advance_develop(fixture)?;
    detach_work(fixture)
}

/// Fixture steps: `feature_worktree`, then `advance_develop`.
fn feature_worktree_then_advance(fixture: &mut Fixture) -> Result<(), String> {
    feature_worktree(fixture)?;
    advance_develop(fixture)
}

/// What the oracle does when run from a feature worktree.
const FROM_ANOTHER_WORKTREE: &str = "the oracle runs only from a checkout of a workspace/* or \
     personal/* branch, so it cannot sync from a feature worktree";

/// wsx's refusal when no worktree has the workspace branch checked out.
const NOT_CHECKED_OUT_WSX: &[u8] = b"wsx sync: workspace/dev is not checked out in any worktree, \
so there is nowhere to merge origin/develop into; nothing was fetched or merged.";

/// The oracle's refusal on a detached HEAD.
const DETACHED_REFUSAL: &[u8] =
    b"error: detached HEAD detected. Switch to your workspace branch first.\n";

/// The oracle's refusal in the feature worktree.
const FEATURE_REFUSAL: &[u8] = b"error: sync-workspace.sh must be run from a workspace/* or \
personal/* branch (currently on 'feature/topic').\n";

/// D-12: with `work` detached at the workspace tip, the workspace branch is
/// checked out nowhere, so there is no worktree to merge in. Both sides
/// refuse with exit 1 and change nothing; wsx refuses before any fetch.
fn workspace_not_checked_out() -> Scenario {
    Scenario::new(
        "workspace_not_checked_out",
        Case::new(
            RepoConfig::devflow(),
            advance_then_detach,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(no_change(1))
        .oracle_stderr(DETACHED_REFUSAL)
        .rust_stderr(NOT_CHECKED_OUT_WSX),
    )
}

/// Run from a feature worktree, wsx merges in the worktree that has the
/// workspace branch checked out, `work`, found through git's worktree list;
/// the feature worktree and its branch are left as they were. The oracle
/// refuses to run outside a workspace branch's checkout.
fn sync_from_feature_worktree() -> Scenario {
    let feat_b = fixture_commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE],
    );
    let mut expected = synced(
        "origin",
        feat_b,
        b"chore(ws): add workspace files",
        &WORKSPACE_FILES,
        &["refs/heads/feature/topic"],
    );
    if let FilesExpect::Exactly { files, checkouts } = &mut expected.files {
        files.extend(
            SEED_FILES
                .iter()
                .chain(WORKSPACE_FILES.iter())
                .map(|(path, content)| FileExpect::plain(FEATURE_CHECKOUT, path, content)),
        );
        checkouts.push(CheckoutExpect::on(
            FEATURE_CHECKOUT,
            "refs/heads/feature/topic",
        ));
    }
    Scenario::new(
        "sync_from_feature_worktree",
        Case::new(
            RepoConfig::devflow(),
            feature_worktree_then_advance,
            Action::Sync {
                checkout: FEATURE_CHECKOUT.to_owned(),
            },
        )
        .expect(expected)
        .class(Class::Fixed {
            defect: FROM_ANOTHER_WORKTREE,
        })
        .oracle(OracleSide::Recorded(no_change(1)))
        .oracle_stderr(FEATURE_REFUSAL)
        .rust_refs(record_at("origin")),
    )
}

// ------------------------------------------- the integration rewritten

/// What the oracle does with a rewritten integration branch.
const REWRITE_MERGED: &str = "the oracle merges a rewritten integration branch, bringing a second \
     lineage that later PR cuts would replay";

/// The start of wsx's refusal of a rewritten integration branch.
const REWRITE_REFUSAL_WSX: &[u8] = b"wsx sync: origin/develop was rewritten: its tip ";

/// The workspace files after the recorded sync and `feat: add c`: the
/// workspace preset's files and `src/c.txt`.
fn workspace_and_c() -> Vec<File> {
    WORKSPACE_FILES.into_iter().chain([C_FILE]).collect()
}

/// SC5, D-03: after a recorded sync, `origin/develop` is force-pushed so its
/// tip no longer descends from the record. wsx fetches it and refuses: only
/// the tracking ref moves, local `develop`, the workspace branch and the
/// record keep their tips. The oracle merges the rewritten tip.
///
/// Clean control: the same recorded sync followed by an ordinary advance,
/// which merges and moves the record.
fn integration_rewritten_refused() -> Scenario {
    let rewritten = fixture_commit(
        b"feat: add c\n",
        4,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], C_FILE],
    );
    let tip = |name: &str, tip: Tip| RefExpect {
        name: name.to_owned(),
        tip,
    };
    let refused = Outcome {
        exit: 1,
        refs: RefsExpect::exactly(vec![
            tip("refs/heads/develop", Tip::Unchanged),
            tip("refs/heads/workspace/dev", Tip::Unchanged),
            tip("refs/remotes/origin/HEAD", Tip::Unchanged),
            tip(
                "refs/remotes/origin/develop",
                Tip::Commit(rewritten.clone()),
            ),
            tip("refs/remotes/origin/workspace/dev", Tip::Unchanged),
            tip(RECORD_REF, Tip::Unchanged),
        ]),
        new_commits: vec![rewritten.clone()],
        files: FilesExpect::Unchanged,
    };
    let workspace_files = workspace_and_c();
    // Observed: local develop never took `feat: add b` (the recorded sync
    // ran by hand fetched only), so the rewritten tip descends from it and
    // the oracle's `develop:develop` fast-forwards it before merging.
    let oracle_merged = synced(
        "origin",
        rewritten,
        b"chore: sync develop into workspace/dev",
        &workspace_files,
        &[RECORD_REF],
    );
    let advanced = fixture_commit(
        b"feat: add c\n",
        4,
        b"feat: add b",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE, C_FILE],
    );
    let sync = |fixture: FixtureFn| {
        Case::new(
            RepoConfig::devflow(),
            fixture,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
    };
    Scenario::new(
        "integration_rewritten_refused",
        sync(rewritten_after_sync)
            .expect(refused)
            .class(Class::Fixed {
                defect: REWRITE_MERGED,
            })
            .oracle(OracleSide::Recorded(oracle_merged))
            .rust_stderr(REWRITE_REFUSAL_WSX),
    )
    .control(
        Role::Clean,
        sync(advanced_after_sync)
            .expect(synced(
                "origin",
                advanced,
                b"chore: sync develop into workspace/dev",
                &workspace_files,
                &[RECORD_REF],
            ))
            .rust_refs(record_at("origin")),
    )
}

// ------------------------------------------- a dirty workspace worktree

/// What the oracle does with a workspace worktree holding uncommitted work.
const DIRTY_MERGED: &str = "the oracle merges into a workspace worktree with uncommitted changes";

/// The start of wsx's refusal of a dirty workspace worktree.
const DIRTY_WSX: &[u8] = b"wsx sync: workspace/dev has uncommitted changes in ";

/// The content of `src/a.txt` after `dirty_then_advance`.
const DIRTY_CONTENT: &[u8] = b"changed\n";

/// The untracked file `untracked_then_advance` writes in `work`.
const SCRATCH_FILE: File = (b"scratch.txt", b"scratch\n");

/// Fixture steps: `src/a.txt` changed in `work` without being staged, then
/// `advance_develop`. The step fails unless `git diff --quiet` exits 1.
pub fn dirty_then_advance(fixture: &mut Fixture) -> Result<(), String> {
    fixture.write(WORK, SEED_FILES[1].0, DIRTY_CONTENT)?;
    let diff = fixture.git(WORK, ["diff", "--quiet"])?;
    if diff.status.code() != Some(1) {
        return Err(format!(
            "git diff --quiet exited {:?} after src/a.txt changed, not 1",
            diff.status.code()
        ));
    }
    advance_develop(fixture)
}

/// Fixture steps: the untracked `scratch.txt` written in `work`, then
/// `advance_develop`. The step fails unless `git status --porcelain` lists
/// it as untracked.
fn untracked_then_advance(fixture: &mut Fixture) -> Result<(), String> {
    fixture.write(WORK, SCRATCH_FILE.0, SCRATCH_FILE.1)?;
    let status = fixture.git_ok(WORK, ["status", "--porcelain"])?;
    if !status
        .split(|byte| *byte == b'\n')
        .any(|line| line == b"?? scratch.txt")
    {
        return Err(format!(
            "git status --porcelain does not list scratch.txt as untracked: {:?}",
            String::from_utf8_lossy(&status)
        ));
    }
    advance_develop(fixture)
}

/// Fixture steps: in `work`, the branch `side` from `workspace/dev` commits
/// `src/a.txt` = `side`, `workspace/dev` commits `src/a.txt` = `ws`, and
/// `git cherry-pick side` stops on the conflict. The step fails unless the
/// cherry-pick exits non-zero with `CHERRY_PICK_HEAD` present.
pub fn cherry_pick_conflict(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["switch", "--quiet", "-c", "side"])?;
    fixture.write(WORK, SEED_FILES[1].0, b"side\n")?;
    fixture.commit(WORK, b"chore: side\n")?;
    fixture.git_ok(WORK, ["switch", "--quiet", "workspace/dev"])?;
    fixture.write(WORK, SEED_FILES[1].0, b"ws\n")?;
    fixture.commit(WORK, b"chore(ws): change a\n")?;
    let pick = fixture.git(WORK, ["cherry-pick", "side"])?;
    if pick.status.success() {
        return Err("git cherry-pick side exited 0 on a conflict".to_owned());
    }
    let head = fixture.git(
        WORK,
        ["rev-parse", "--quiet", "--verify", "CHERRY_PICK_HEAD"],
    )?;
    if head.status.success() {
        Ok(())
    } else {
        Err("git cherry-pick side stopped without CHERRY_PICK_HEAD".to_owned())
    }
}

/// `synced` after `advance_develop` from the devflow preset, with `extra`
/// files also in `work` and `src/a.txt` holding `a_content` there.
fn synced_feat_b(extra: &[File], a_content: &[u8]) -> Outcome {
    let feat_b = fixture_commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE],
    );
    let mut outcome = synced(
        "origin",
        feat_b,
        b"chore(ws): add workspace files",
        &WORKSPACE_FILES,
        &[],
    );
    if let FilesExpect::Exactly { files, .. } = &mut outcome.files {
        for file in files.iter_mut() {
            if file.path == SEED_FILES[1].0 {
                file.content = a_content.to_vec();
            }
        }
        files.extend(
            extra
                .iter()
                .map(|(path, content)| FileExpect::plain(WORK, path, content)),
        );
    }
    outcome
}

/// SC2, D-07: `src/a.txt` changed and unstaged in `work` while
/// `origin/develop` advanced. wsx refuses with exit 1 before the fetch,
/// naming the file, and nothing changes. The oracle fetches, fast-forwards
/// `develop` and merges, leaving the change in place.
///
/// Clean control: an untracked file only, which does not refuse; the sync
/// merges and the file stays.
fn dirty_workspace_refused() -> Scenario {
    let sync = |fixture: FixtureFn| {
        Case::new(
            RepoConfig::devflow(),
            fixture,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
    };
    Scenario::new(
        "dirty_workspace_refused",
        sync(dirty_then_advance)
            .expect(no_change(1))
            .class(Class::Fixed {
                defect: DIRTY_MERGED,
            })
            .oracle(OracleSide::Recorded(synced_feat_b(&[], DIRTY_CONTENT)))
            .rust_stderr(DIRTY_WSX),
    )
    .control(
        Role::Clean,
        sync(untracked_then_advance)
            .expect(synced_feat_b(&[SCRATCH_FILE], SEED_FILES[1].1))
            .rust_refs(record_at("origin")),
    )
}

// ------------------------------------------- a conflicting merge

/// `src/a.txt` in the workspace branch after `conflicting_develop`.
const WORKSPACE_CHANGE: &[u8] = b"workspace change\n";

/// Fixture steps: in `work`, `workspace/dev` commits `src/a.txt` =
/// `workspace change` (`chore(ws): change a`), then `origin/develop` removes
/// `src/a.txt` (`chore: remove a`). Merging it is a modify/delete conflict
/// whose worktree file is HEAD's version with no conflict markers, so its
/// content is known exactly. develop's side changes only `src/a.txt`, which
/// is `CheckoutExpect::mid_merge`'s precondition.
pub fn conflicting_develop(fixture: &mut Fixture) -> Result<(), String> {
    fixture.write(WORK, SEED_FILES[1].0, WORKSPACE_CHANGE)?;
    fixture.commit(WORK, b"chore(ws): change a\n")?;
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.remove(clone, SEED_FILES[1].0)?;
        fixture.commit(clone, b"chore: remove a\n")
    })
}

/// Fixture steps: `conflicting_develop`, then `feature_worktree`.
fn conflict_from_feature(fixture: &mut Fixture) -> Result<(), String> {
    conflicting_develop(fixture)?;
    feature_worktree(fixture)
}

/// Fixture steps: `conflicting_develop`, then `work` switches to the new
/// branch `feature/topic` and the linked worktree `.worktrees/ws` checks out
/// `workspace/dev`, so wsx run in `work` merges in another worktree. The
/// step fails unless that worktree reports `workspace/dev`.
pub fn conflict_held_elsewhere(fixture: &mut Fixture) -> Result<(), String> {
    conflicting_develop(fixture)?;
    fixture.git_ok(WORK, ["switch", "--quiet", "-c", "feature/topic"])?;
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            ".worktrees/ws",
            "workspace/dev",
        ],
    )?;
    let branch = fixture.git_ok("work/.worktrees/ws", ["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch == b"workspace/dev\n" {
        Ok(())
    } else {
        Err(format!(
            "the workspace worktree reports branch {:?}, not workspace/dev",
            String::from_utf8_lossy(&branch)
        ))
    }
}

/// wsx's conflict report when it aborted the merge in another worktree.
const CONFLICT_ABORTED_WSX: &[u8] =
    b"conflicts in:\n  src/a.txt\nwsx aborted the merge there, so no \
checkout is left mid-merge";

/// wsx's conflict report when it left the merge in its own worktree.
const CONFLICT_LEFT_WSX: &[u8] =
    b"conflicts in:\n  src/a.txt\nThe merge is left in progress in this worktree";

/// The oracle's stderr in `conflict_in_workspace_worktree`: only its fetch
/// line, taken from one observed run.
const CONFLICT_ORACLE_FETCH: &[u8] = b" * branch            develop    -> FETCH_HEAD\n";

/// `origin/develop`'s commit in `conflicting_develop`.
fn remove_a() -> CommitExpect {
    fixture_commit(
        b"chore: remove a\n",
        3,
        b"chore: initial commit",
        &[SEED_FILES[0]],
    )
}

/// The refs after a conflicting sync: `develop` fast-forwarded and
/// `origin/develop` fetched to `remove_a`, `extra` and the rest unchanged,
/// and no record.
fn conflict_refs(extra: &[&str]) -> RefsExpect {
    let tip = |name: &str, tip: Tip| RefExpect {
        name: name.to_owned(),
        tip,
    };
    let mut refs = vec![
        tip("refs/heads/develop", Tip::Commit(remove_a())),
        tip(WORKSPACE_REF, Tip::Unchanged),
        tip("refs/remotes/origin/HEAD", Tip::Unchanged),
        tip("refs/remotes/origin/develop", Tip::Commit(remove_a())),
        tip("refs/remotes/origin/workspace/dev", Tip::Unchanged),
    ];
    refs.extend(extra.iter().map(|name| tip(name, Tip::Unchanged)));
    RefsExpect::exactly(refs)
}

/// The files of the workspace branch after `conflicting_develop`, in
/// `checkout`.
fn conflict_files(checkout: &str) -> Vec<FileExpect> {
    [SEED_FILES[0], (SEED_FILES[1].0, WORKSPACE_CHANGE)]
        .into_iter()
        .chain(WORKSPACE_FILES)
        .map(|(path, content)| FileExpect::plain(checkout, path, content))
        .collect()
}

/// SC3, WSYNC-01: run from a feature worktree, the merge in `work`
/// conflicts. wsx aborts it there and proves the abort, so every checkout's
/// index equals its HEAD with no operation in progress; it exits 1, names
/// the file and the command to run in `work`, and writes no record. Local
/// `develop` was fast-forwarded before the merge. The oracle refuses to run
/// outside a workspace branch's checkout.
fn conflict_from_feature_worktree() -> Scenario {
    let files = conflict_files(WORK)
        .into_iter()
        .chain(conflict_files(FEATURE_CHECKOUT))
        .collect();
    Scenario::new(
        "conflict_from_feature_worktree",
        Case::new(
            RepoConfig::devflow(),
            conflict_from_feature,
            Action::Sync {
                checkout: FEATURE_CHECKOUT.to_owned(),
            },
        )
        .expect(Outcome {
            exit: 1,
            refs: conflict_refs(&["refs/heads/feature/topic"]),
            new_commits: vec![remove_a()],
            files: FilesExpect::Exactly {
                files,
                checkouts: vec![
                    CheckoutExpect::on(WORK, WORKSPACE_REF),
                    CheckoutExpect::on(FEATURE_CHECKOUT, "refs/heads/feature/topic"),
                ],
            },
        })
        .class(Class::Fixed {
            defect: FROM_ANOTHER_WORKTREE,
        })
        .oracle(OracleSide::Recorded(no_change(1)))
        .oracle_stderr(FEATURE_REFUSAL)
        .rust_stderr(CONFLICT_ABORTED_WSX),
    )
}

/// SC3, WSYNC-02: run in `work`, which has the workspace branch checked
/// out, the merge conflicts. Both sides exit 1 and leave the conflict in
/// git's state for the user to resolve: `MERGE_HEAD` the only marker and
/// `src/a.txt` the only unmerged path. wsx names the file and resolves
/// nothing, and writes no record. git prints `CONFLICT` and `Automatic merge
/// failed` on stdout and the oracle prints its own lines there too, so the
/// oracle's stderr holds only its fetch line, which is what
/// `CONFLICT_ORACLE_FETCH` pins; the comparator pins stdout for neither side.
/// What proves the conflict on the oracle side is exit 1 with
/// `refs/remotes/origin/develop` moved and `CheckoutExpect::mid_merge`, which
/// a run that stopped at the fetch cannot produce.
fn conflict_in_workspace_worktree() -> Scenario {
    Scenario::new(
        "conflict_in_workspace_worktree",
        Case::new(
            RepoConfig::devflow(),
            conflicting_develop,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(Outcome {
            exit: 1,
            refs: conflict_refs(&[]),
            new_commits: vec![remove_a()],
            files: FilesExpect::Exactly {
                files: conflict_files(WORK),
                checkouts: vec![CheckoutExpect::mid_merge(
                    WORK,
                    WORKSPACE_REF,
                    &[SEED_FILES[1].0],
                )],
            },
        })
        .oracle_stderr(CONFLICT_ORACLE_FETCH)
        .rust_stderr(CONFLICT_LEFT_WSX),
    )
}

// ------------------------------------------- a merge a hook refused to commit

/// Fixture steps: `advance_develop`, then a pre-merge-commit hook that
/// prints `refused by hook` to stderr and exits 1, written mode 0755 at the
/// path `git rev-parse --git-path hooks/pre-merge-commit` names in `work`, so
/// `core.hooksPath` is honoured.
pub fn hook_refuses_merge(fixture: &mut Fixture) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    advance_develop(fixture)?;
    let hook = fixture.git_ok(WORK, ["rev-parse", "--git-path", "hooks/pre-merge-commit"])?;
    let hook =
        String::from_utf8(hook).map_err(|err| format!("the hook path is not UTF-8: {err}"))?;
    let hook = fixture.checkout(WORK).join(hook.trim_end());
    if let Some(parent) = hook.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("create {}: {err}", parent.display()))?;
    }
    std::fs::write(&hook, b"#!/bin/sh\necho refused by hook >&2\nexit 1\n")
        .map_err(|err| format!("write {}: {err}", hook.display()))?;
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
        .map_err(|err| format!("chmod {}: {err}", hook.display()))
}

// ------------------------------------------- an untracked file in the merge's way

/// What wsx changes about the oracle's handling of git's refusal.
const UNTRACKED_EXIT: &str = "wsx reports git's refusal as a sync refusal, exit 1, where the \
                              oracle passes git's exit 2 through";

/// wsx's refusal naming the untracked file in the merge's way.
const UNTRACKED_WSX: &[u8] = b"would overwrite untracked files:\n  src/b.txt\n";

/// git's own refusal, which the oracle passes through.
const UNTRACKED_REFUSAL: &[u8] = b"untracked working tree files would be overwritten by merge";

/// The untracked `src/b.txt` the fixture writes in `work`.
const MINE: &[u8] = b"mine\n";

/// Fixture steps: `advance_develop`, then the untracked `src/b.txt` =
/// `mine` written in `work`. The step fails unless `git status --porcelain`
/// prints `?? src/b.txt`.
pub fn untracked_in_the_way(fixture: &mut Fixture) -> Result<(), String> {
    advance_develop(fixture)?;
    fixture.write(WORK, B_FILE.0, MINE)?;
    let status = fixture.git_ok(WORK, ["status", "--porcelain"])?;
    if status
        .split(|byte| *byte == b'\n')
        .any(|line| line == b"?? src/b.txt")
    {
        Ok(())
    } else {
        Err(format!(
            "git status --porcelain does not print ?? src/b.txt: {:?}",
            String::from_utf8_lossy(&status)
        ))
    }
}

/// Fixture steps: `advance_develop`, then `src/b.txt` appended to the
/// exclude file `git rev-parse --git-path info/exclude` names in `work`, and
/// `src/b.txt` = `mine` written there. The step fails unless `git
/// check-ignore -q src/b.txt` exits 0.
fn ignored_in_the_way(fixture: &mut Fixture) -> Result<(), String> {
    advance_develop(fixture)?;
    let exclude = fixture.git_ok(WORK, ["rev-parse", "--git-path", "info/exclude"])?;
    let exclude = String::from_utf8(exclude)
        .map_err(|err| format!("the exclude path is not UTF-8: {err}"))?;
    let exclude = fixture.checkout(WORK).join(exclude.trim_end());
    let mut content = match std::fs::read(&exclude) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(err) => return Err(format!("read {}: {err}", exclude.display())),
    };
    content.extend_from_slice(b"src/b.txt\n");
    if let Some(parent) = exclude.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("create {}: {err}", parent.display()))?;
    }
    std::fs::write(&exclude, content)
        .map_err(|err| format!("write {}: {err}", exclude.display()))?;
    fixture.write(WORK, B_FILE.0, MINE)?;
    let ignored = fixture.git(WORK, ["check-ignore", "-q", "src/b.txt"])?;
    if ignored.status.code() == Some(0) {
        Ok(())
    } else {
        Err(format!(
            "git check-ignore -q src/b.txt exited {:?}, not 0",
            ignored.status.code()
        ))
    }
}

/// `origin/develop`'s commit in `advance_develop`.
fn feat_b() -> CommitExpect {
    fixture_commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE],
    )
}

/// A sync git refused because the merge would overwrite an untracked file:
/// `develop` fast-forwarded and `origin/develop` fetched to `feat_b`, the
/// rest unchanged, no record, and every file as it was, `src/b.txt`
/// included; exit `exit`.
fn untracked_refused(exit: i32) -> Outcome {
    let tip = |name: &str, tip: Tip| RefExpect {
        name: name.to_owned(),
        tip,
    };
    Outcome {
        exit,
        refs: RefsExpect::exactly(vec![
            tip("refs/heads/develop", Tip::Commit(feat_b())),
            tip(WORKSPACE_REF, Tip::Unchanged),
            tip("refs/remotes/origin/HEAD", Tip::Unchanged),
            tip("refs/remotes/origin/develop", Tip::Commit(feat_b())),
            tip("refs/remotes/origin/workspace/dev", Tip::Unchanged),
        ]),
        new_commits: vec![feat_b()],
        files: FilesExpect::Unchanged,
    }
}

/// D-07, T-07-19: `origin/develop` adds `src/b.txt` while `work` holds an
/// untracked `src/b.txt`. git refuses the merge before touching anything:
/// wsx exits 1, names the file and carries git's words; the oracle passes
/// git's exit 2 through (one observed run). Both fetch and fast-forward
/// `develop` first, and neither changes the file.
///
/// Clean control: the same path ignored through `info/exclude` does not
/// refuse; the merge overwrites it.
fn untracked_would_be_overwritten() -> Scenario {
    let sync = |fixture: FixtureFn| {
        Case::new(
            RepoConfig::devflow(),
            fixture,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
    };
    Scenario::new(
        "untracked_would_be_overwritten",
        sync(untracked_in_the_way)
            .expect(untracked_refused(1))
            .class(Class::Fixed {
                defect: UNTRACKED_EXIT,
            })
            .oracle(OracleSide::Recorded(untracked_refused(2)))
            .oracle_stderr(UNTRACKED_REFUSAL)
            .rust_stderr(UNTRACKED_WSX),
    )
    .control(
        Role::Clean,
        sync(ignored_in_the_way)
            .expect(synced_feat_b(&[], SEED_FILES[1].1))
            .rust_refs(record_at("origin")),
    )
}

// ------------------------------------- the local integration branch

/// A checkout of local `develop`, beside the workspace checkout.
const DEVELOP_CHECKOUT: &str = "work/.worktrees/develop";

/// The end of wsx's line naming the stale `develop` and its checkout.
const STALE_WSX: &[u8] =
    b"/work/.worktrees/develop, so wsx did not fast-forward it to origin/develop\n";

/// Fixture steps: `work` gains the linked worktree `.worktrees/develop` on
/// local `develop`, then `advance_develop`. The step fails unless the
/// worktree reports branch `develop`.
pub fn develop_checkout_then_advance(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            ".worktrees/develop",
            "develop",
        ],
    )?;
    let branch = fixture.git_ok(DEVELOP_CHECKOUT, ["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch != b"develop\n" {
        return Err(format!(
            "the develop worktree reports branch {:?}, not develop",
            String::from_utf8_lossy(&branch)
        ));
    }
    advance_develop(fixture)
}

/// SC4, D-17: with local `develop` checked out in `work/.worktrees/develop`,
/// sync merges `origin/develop` into the workspace branch and leaves
/// `develop` where it was. wsx names the worktree holding it; the oracle
/// skips it silently, with the same outcome otherwise.
fn stale_checked_out_integration() -> Scenario {
    let feat_b = feat_b();
    let merge = sync_merge(b"chore(ws): add workspace files", &feat_b, &WORKSPACE_FILES);
    let tip = |name: &str, tip: Tip| RefExpect {
        name: name.to_owned(),
        tip,
    };
    let files = synced_files(&WORKSPACE_FILES)
        .iter()
        .map(|(path, content)| FileExpect::plain(WORK, path, content))
        .chain(
            SEED_FILES
                .iter()
                .map(|(path, content)| FileExpect::plain(DEVELOP_CHECKOUT, path, content)),
        )
        .collect();
    Scenario::new(
        "stale_checked_out_integration",
        Case::new(
            RepoConfig::devflow(),
            develop_checkout_then_advance,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(Outcome {
            exit: 0,
            refs: RefsExpect::exactly(vec![
                tip("refs/heads/develop", Tip::Unchanged),
                tip(WORKSPACE_REF, Tip::Commit(merge.clone())),
                tip("refs/remotes/origin/HEAD", Tip::Unchanged),
                tip("refs/remotes/origin/develop", Tip::Commit(feat_b.clone())),
                tip("refs/remotes/origin/workspace/dev", Tip::Unchanged),
            ]),
            new_commits: vec![feat_b, merge],
            files: FilesExpect::Exactly {
                files,
                checkouts: vec![
                    CheckoutExpect::on(WORK, WORKSPACE_REF),
                    CheckoutExpect::on(DEVELOP_CHECKOUT, "refs/heads/develop"),
                ],
            },
        })
        .rust_refs(record_at("origin"))
        .rust_stderr(STALE_WSX),
    )
}

scenarios! {
    self_test: oracle, rust_enabled;
    already_up_to_date: oracle, rust_enabled;
    after_squash_merged_pr: oracle, rust_enabled;
    fork_layout: oracle, rust_enabled;
    no_gsd_repo: oracle, rust_enabled;
    workspace_not_checked_out: oracle, rust_enabled;
    sync_from_feature_worktree: oracle, rust_enabled;
    integration_rewritten_refused: oracle, rust_enabled;
    dirty_workspace_refused: oracle, rust_enabled;
    conflict_from_feature_worktree: oracle, rust_enabled;
    conflict_in_workspace_worktree: oracle, rust_enabled;
    untracked_would_be_overwritten: oracle, rust_enabled;
    stale_checked_out_integration: oracle, rust_enabled;
    base_remote_removed: oracle, rust_enabled;
    isolated_fetch_with_symbolic_destination: rust_only, rust_enabled;
}
