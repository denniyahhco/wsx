//! PR-cut scenarios (plans 02-07, 02-11 and 02-14).
//!
//! Each scenario cuts a pull-request branch from a workspace branch, leaving
//! out the personal paths, and states the branch, commits and files that
//! must result.
//!
//! Isolation: every scenario builds its fixture in its own
//! `harness-cut-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the hermetic
//! environment.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;

use crate::action::Action;
use crate::fixture::{Fixture, Ident, ManifestKind, RepoConfig, T0, TICK, WORK};
use crate::outcome::{
    CommitExpect, FilesExpect, Outcome, RefExpect, RefsExpect, Tip, config_entry,
};
use crate::scenario::{Case, CaseKind, Class, FixtureFn, OracleSide, Role, Scenario};
use crate::sync::{B_FILE, File, SEED_FILES, date, tree};

pub(crate) const REWRITE_MESSAGE: &[u8] =
    b"#!/bin/sh\nprintf '\\nREWRITTEN BY HOOK\\n' >> \"$1\"\n";

/// Install a hook in the fixture's repository, honoring core.hooksPath.
pub(crate) fn install_cut_hook(fixture: &Fixture, name: &str, script: &[u8]) -> Result<(), String> {
    let path = fixture.git_ok(WORK, ["rev-parse", "--git-path", &format!("hooks/{name}")])?;
    let path = path.strip_suffix(b"\n").ok_or("hook path has no LF")?;
    let path = fixture.checkout(WORK).join(OsStr::from_bytes(path));
    let parent = path.parent().ok_or("hook path has no parent")?;
    fs::create_dir_all(parent).map_err(|err| format!("create {}: {err}", parent.display()))?;
    fs::write(&path, script).map_err(|err| format!("write {}: {err}", path.display()))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
        .map_err(|err| format!("chmod {}: {err}", path.display()))
}

/// Writes a record blob and points the fixture's cut record ref at it.
pub(crate) fn write_cut_record(
    fixture: &Fixture,
    reference: &str,
    content: &[u8],
) -> Result<String, String> {
    let path = fixture.root.join("cut-record");
    fs::write(&path, content).map_err(|err| format!("write {}: {err}", path.display()))?;
    let id = fixture.git_ok(
        WORK,
        [
            OsStr::new("hash-object"),
            OsStr::new("-w"),
            path.as_os_str(),
        ],
    )?;
    let id = std::str::from_utf8(id.trim_ascii_end()).map_err(|err| err.to_string())?;
    fixture.git_ok(WORK, ["update-ref", reference, id])?;
    Ok(id.to_owned())
}

/// The phase worktree the cut runs in.
const PHASE_CHECKOUT: &str = "work/.worktrees/phase-1";

/// The worktree of `feature/topic`, the source of every cut with no scope.
const TOPIC_CHECKOUT: &str = "work/.worktrees/topic";

/// Fixture step: a worktree at `work/.worktrees/phase-1` on a new branch
/// `feature/phase-1` from `workspace/dev`.
fn phase_worktree(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feature/phase-1",
            ".worktrees/phase-1",
            "workspace/dev",
        ],
    )?;
    Ok(())
}

/// Fixture steps: a worktree at `work/.worktrees/phase-1` on a new branch
/// `feature/phase-1` from `workspace/dev`, with two phase commits:
/// `feat(1): add b` adding `src/b.txt` (fixture commit 2), then
/// `docs(1): add plan` adding `.planning/PLAN.md`.
fn phase_branch(fixture: &mut Fixture) -> Result<(), String> {
    phase_worktree(fixture)?;
    fixture.write(PHASE_CHECKOUT, B_FILE.0, B_FILE.1)?;
    fixture.commit(PHASE_CHECKOUT, b"feat(1): add b\n")?;
    fixture.write(PHASE_CHECKOUT, b".planning/PLAN.md", b"# Plan\n")?;
    fixture.commit(PHASE_CHECKOUT, b"docs(1): add plan\n")
}

/// The oracle's self-test for the PR cut (HARN-01): a phase-1 cut from the
/// phase worktree. The expectation comes from PRCUT-01 (a new PR branch from
/// the freshly fetched `origin/develop`, with commits replayed onto it),
/// PRCUT-02 (the planning-only commit is dropped; the replayed commit keeps
/// its author, author date and message, and is committed by the config
/// identity) and PRCUT-06, the source of the files-unchanged expectation (the
/// cut never touches the user's checkout) and of the unchanged config (the PR
/// branch is created with no upstream).
///
/// `fixed:`, by observation: devflow's script checks `feature/phase-1-pr` out
/// in the source worktree only while it replays, and returns to
/// `feature/phase-1` before it exits, so the transient checkout leaves no
/// observable trace in refs, commits, files, HEAD, index or operations in
/// progress. Its `git branch -f feature/phase-1-pr origin/develop` also sets
/// the branch's upstream to `origin/develop` in the local config
/// (`tracking`), the one way its run differs from the expectation.
fn self_test() -> Scenario {
    let harness = Ident::harness();
    let replayed = CommitExpect {
        message: b"feat(1): add b\n".to_vec(),
        author: Ident::ada(),
        author_date: date(T0 + 2 * TICK),
        committer_name: harness.name.clone(),
        committer_email: harness.email.clone(),
        parents: vec![b"chore: initial commit".to_vec()],
        tree: tree(&[SEED_FILES[0], SEED_FILES[1], B_FILE]),
        signed: false,
    };
    let tip = |name: &str, tip: Tip| RefExpect {
        name: name.to_owned(),
        tip,
    };
    let unchanged = |name: &str| tip(name, Tip::Unchanged);
    let expected = Outcome {
        exit: 0,
        refs: RefsExpect::exactly(vec![
            unchanged("refs/heads/develop"),
            unchanged("refs/heads/feature/phase-1"),
            tip(
                "refs/heads/feature/phase-1-pr",
                Tip::Commit(replayed.clone()),
            ),
            unchanged("refs/heads/workspace/dev"),
            unchanged("refs/remotes/origin/HEAD"),
            unchanged("refs/remotes/origin/develop"),
            unchanged("refs/remotes/origin/workspace/dev"),
        ]),
        new_commits: vec![replayed],
        files: FilesExpect::Unchanged,
    };
    Scenario::new(
        "self_test",
        phase_upstream_fixed(
            Case::new(
                cut_config(),
                phase_branch,
                Action::Cut {
                    checkout: PHASE_CHECKOUT.to_owned(),
                    scope: Some("1".to_owned()),
                    allow_dirty: false,
                    force: false,
                    allow_incomplete: None,
                    pr_branch: None,
                },
            ),
            expected,
        )
        .rust_refs(phase_cut_record(
            "origin",
            &[
                "pick {id} {ref:refs/heads/feature/phase-1-pr}",
                "drop {ref:refs/heads/feature/phase-1}",
            ],
        )),
    )
}

// ------------------------------------------------------- shared helpers

/// The devflow preset with `shared src` declared: every cut fixture
/// publishes `src`, and Gate A refuses a workspace addition no entry
/// classifies (D-11, D-12).
fn cut_config() -> RepoConfig {
    RepoConfig::devflow().with_manifest_entry(ManifestKind::Shared, b"src")
}

/// The no-GSD preset with `shared src` declared, as `cut_config`.
fn no_gsd_cut_config() -> RepoConfig {
    RepoConfig::no_gsd().with_manifest_entry(ManifestKind::Shared, b"src")
}

/// The refs every preset holds: the integration and workspace branches and
/// their remote-tracking refs.
const PRESET_REFS: [&str; 5] = [
    "refs/heads/develop",
    "refs/heads/workspace/dev",
    "refs/remotes/origin/HEAD",
    "refs/remotes/origin/develop",
    "refs/remotes/origin/workspace/dev",
];

/// The local config entries that make the branch `pr_ref` (a full ref name)
/// track `remote`'s `develop`: what the oracle's
/// `git branch -f <pr branch> <remote>/develop` writes, whether or not the
/// branch exists, since git sets an upstream for a branch started from a
/// remote-tracking ref. wsx writes neither (PRCUT-06).
fn tracking(pr_ref: &str, remote: &str) -> Vec<Vec<u8>> {
    let branch = pr_ref
        .strip_prefix("refs/heads/")
        .expect("a PR branch is named by its full ref name");
    vec![
        config_entry(&format!("branch.{branch}.remote"), remote),
        config_entry(&format!("branch.{branch}.merge"), "refs/heads/develop"),
    ]
}

/// `outcome` with the PR branch `pr_ref` also tracking `remote`'s `develop`
/// (`tracking`): how the oracle's run of a cut that writes `pr_ref` differs.
fn tracked(mut outcome: Outcome, pr_ref: &str, remote: &str) -> Outcome {
    let RefsExpect::Exactly { config_added, .. } = &mut outcome.refs else {
        panic!("a cut that writes a PR branch lists its refs");
    };
    config_added.extend(tracking(pr_ref, remote));
    outcome
}

/// What the oracle was observed doing differently in a cut that writes
/// `feature/topic-pr` and otherwise meets its expectation.
const TOPIC_PR_TRACKS: &str = "the cut sets feature/topic-pr to track origin/develop";

/// What the oracle was observed doing differently in a cut that writes
/// `feature/phase-1-pr` from `origin` and otherwise meets its expectation.
const PHASE_PR_TRACKS: &str = "the cut sets feature/phase-1-pr to track origin/develop";

/// What the oracle was observed doing differently in the fork-layout cut.
const FORK_PR_TRACKS: &str = "the cut sets feature/phase-1-pr to track upstream/develop";

/// `case` expecting `expected`, a cut that writes `pr_ref` with no upstream
/// (PRCUT-06), where the oracle was observed doing exactly that except that
/// `pr_ref` tracks `remote`'s `develop`: `defect`.
fn upstream_fixed(
    case: Case,
    expected: Outcome,
    pr_ref: &str,
    remote: &str,
    defect: &'static str,
) -> Case {
    let recorded = tracked(expected.clone(), pr_ref, remote);
    fixed(case, expected, recorded, defect)
}

/// `upstream_fixed` for a cut to `feature/topic-pr` from `origin`.
fn topic_upstream_fixed(case: Case, expected: Outcome) -> Case {
    upstream_fixed(
        case,
        expected,
        "refs/heads/feature/topic-pr",
        "origin",
        TOPIC_PR_TRACKS,
    )
}

/// `upstream_fixed` for a cut to `feature/phase-1-pr` from `origin`.
fn phase_upstream_fixed(case: Case, expected: Outcome) -> Case {
    upstream_fixed(
        case,
        expected,
        "refs/heads/feature/phase-1-pr",
        "origin",
        PHASE_PR_TRACKS,
    )
}

fn phase_cut_record(remote: &str, entries: &[&str]) -> Vec<RefExpect> {
    let base = format!("base {{ref:refs/remotes/{remote}/develop}}");
    vec![RefExpect {
        name: "refs/wsx/cut/feature/phase-1-pr".to_owned(),
        tip: Tip::Blob(
            [
                "wsx-cut 1",
                "source feature/phase-1",
                "source-tip {ref:refs/heads/feature/phase-1}",
                "pr-tip {ref:refs/heads/feature/phase-1-pr}",
                base.as_str(),
                "scope 1",
            ]
            .into_iter()
            .chain(entries.iter().copied())
            .map(str::to_owned)
            .collect(),
        ),
    }]
}

fn phase_tip_pick(remote: &str) -> Vec<RefExpect> {
    phase_cut_record(
        remote,
        &["pick {ref:refs/heads/feature/phase-1} {ref:refs/heads/feature/phase-1-pr}"],
    )
}

/// `src/c.txt`, a file a second code commit adds.
const C_FILE: File = (b"src/c.txt", b"c\n");

/// `src/d.txt`, a file a third code commit adds.
const D_FILE: File = (b"src/d.txt", b"d\n");

/// The author date of fixture commit `tick`.
fn at(tick: i64) -> String {
    date(T0 + tick * TICK)
}

/// A commit authored by Ada Author at fixture commit `tick` and committed by
/// the config identity, with one parent (subject `parent`) and `files` as its
/// whole tree. A replayed commit keeps its source's author, author date and
/// message (PRCUT-02) and is committed by the config identity.
fn commit(message: &[u8], tick: i64, parent: &[u8], files: &[File]) -> CommitExpect {
    let harness = Ident::harness();
    CommitExpect {
        message: message.to_vec(),
        author: Ident::ada(),
        author_date: at(tick),
        committer_name: harness.name,
        committer_email: harness.email,
        parents: vec![parent.to_vec()],
        tree: tree(files),
        signed: false,
    }
}

/// The seed files plus `extra`.
fn seed_plus(extra: &[File]) -> Vec<File> {
    SEED_FILES.iter().chain(extra).copied().collect()
}

/// The outcome of a cut that writes `pr_branch` at `pr_tip`: every preset
/// ref and every one of `branches` unchanged, `new_commits` new, the local
/// config unchanged, so `pr_branch` has no upstream, and the checkouts
/// unchanged (PRCUT-06).
fn cut_outcome(
    exit: i32,
    branches: &[&str],
    pr_branch: &str,
    pr_tip: CommitExpect,
    new_commits: Vec<CommitExpect>,
) -> Outcome {
    let mut refs: Vec<RefExpect> = PRESET_REFS
        .iter()
        .chain(branches)
        .map(|name| RefExpect {
            name: (*name).to_owned(),
            tip: Tip::Unchanged,
        })
        .collect();
    refs.push(RefExpect {
        name: pr_branch.to_owned(),
        tip: Tip::Commit(pr_tip),
    });
    Outcome {
        exit,
        refs: RefsExpect::exactly(refs),
        new_commits,
        files: FilesExpect::Unchanged,
    }
}

/// What the oracle prints when a replayed commit conflicts; the commit id
/// and the conflicting paths follow it.
const UNRESOLVED_CONFLICT: &[u8] = b"error: unresolved code conflict in commit ";

/// A refused cut: exit 1 with refs, commits and files unchanged.
fn refusal() -> Outcome {
    Outcome {
        exit: 1,
        refs: RefsExpect::Unchanged,
        new_commits: Vec::new(),
        files: FilesExpect::Unchanged,
    }
}

/// `case` expecting `expected`, where the oracle was observed doing
/// `recorded` instead.
fn fixed(case: Case, expected: Outcome, recorded: Outcome, defect: &'static str) -> Case {
    case.expect(expected)
        .class(Class::Fixed { defect })
        .oracle(OracleSide::Recorded(recorded))
}

/// Fixture step: a worktree at `work/.worktrees/topic` on a new branch
/// `feature/topic` from `workspace/dev`.
fn topic_worktree(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feature/topic",
            ".worktrees/topic",
            "workspace/dev",
        ],
    )?;
    Ok(())
}

/// Fixture steps: `files` written and committed as `message` in `checkout`.
fn commit_files(
    fixture: &mut Fixture,
    checkout: &str,
    files: &[File],
    message: &[u8],
) -> Result<(), String> {
    for (path, content) in files {
        fixture.write(checkout, path, content)?;
    }
    fixture.commit(checkout, message)
}

/// Fixture steps: `origin/develop` gains one commit `message` writing
/// `files`, and `work` fetches it, so the cut's own fetch changes nothing.
fn advance_and_fetch(
    fixture: &mut Fixture,
    files: &'static [File],
    message: &'static [u8],
) -> Result<(), String> {
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        commit_files(fixture, clone, files, message)
    })?;
    fixture.git_ok(WORK, ["fetch", "--quiet", "origin"])?;
    Ok(())
}

/// A cut with no scope from `feature/topic` to `feature/topic-pr`, in a
/// devflow fixture built by `steps`.
fn topic_cut(steps: FixtureFn) -> Case {
    topic_cut_in(cut_config(), steps)
}

/// A cut with no scope from `feature/topic` to `feature/topic-pr`, in a
/// fixture of `config` built by `steps`.
fn topic_cut_in(config: RepoConfig, steps: FixtureFn) -> Case {
    Case::new(
        config,
        steps,
        Action::Cut {
            checkout: TOPIC_CHECKOUT.to_owned(),
            scope: None,
            allow_dirty: false,
            force: false,
            allow_incomplete: None,
            pr_branch: Some("feature/topic-pr".to_owned()),
        },
    )
}

/// A cut scoped to phase 1 from `feature/phase-1`, to the default
/// `feature/phase-1-pr`, in a devflow fixture built by `steps`.
fn phase_cut(steps: FixtureFn) -> Case {
    Case::new(
        cut_config(),
        steps,
        Action::Cut {
            checkout: PHASE_CHECKOUT.to_owned(),
            scope: Some("1".to_owned()),
            allow_dirty: false,
            force: false,
            allow_incomplete: None,
            pr_branch: None,
        },
    )
}

const HYPHENATED_BRANCH: &str = "workspace/dev-topic-two";
const HYPHENATED_SOURCE: &str = "refs/heads/workspace/dev-topic-two";
const DEFAULT_PR: &str = "refs/heads/workspace/dev-topic-two-pr";
const ORACLE_DEFAULT_PR: &str = "refs/heads/feature/topic-two";

fn hyphenated_source(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            "-b",
            HYPHENATED_BRANCH,
            ".worktrees/topic",
            "workspace/dev",
        ],
    )?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")
}

fn default_name_keeps_hyphens() -> Scenario {
    let case = Case::new(
        cut_config(),
        hyphenated_source,
        Action::Cut {
            checkout: TOPIC_CHECKOUT.to_owned(),
            scope: None,
            allow_dirty: false,
            force: false,
            allow_incomplete: None,
            pr_branch: None,
        },
    )
    .rust_refs(vec![RefExpect {
        name: "refs/wsx/cut/workspace/dev-topic-two-pr".to_owned(),
        tip: Tip::Blob(vec![
            "wsx-cut 1".to_owned(),
            format!("source {HYPHENATED_BRANCH}"),
            format!("source-tip {{ref:{HYPHENATED_SOURCE}}}"),
            format!("pr-tip {{ref:{DEFAULT_PR}}}"),
            "base {ref:refs/remotes/origin/develop}".to_owned(),
            format!("pick {{ref:{HYPHENATED_SOURCE}}} {{ref:{DEFAULT_PR}}}"),
        ]),
    }]);
    let replay = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let outcome = |branch| {
        cut_outcome(
            0,
            &[HYPHENATED_SOURCE],
            branch,
            replay.clone(),
            vec![replay.clone()],
        )
    };
    Scenario::new(
        "default_name_keeps_hyphens",
        fixed(
            case,
            outcome(DEFAULT_PR),
            tracked(outcome(ORACLE_DEFAULT_PR), ORACLE_DEFAULT_PR, "origin"),
            "the oracle derives feature/topic-two from workspace/dev-topic-two and sets its upstream to origin/develop",
        ),
    )
}

// ------------------------------------------------- quoted personal names

/// Personal files named with a non-ASCII, a newline and a non-UTF-8 byte;
/// git C-quotes each of these names in its default path output.
const QUOTED_PERSONAL: [File; 3] = [
    (b".planning/\xC3\xA9.md", b"personal\n"),
    (b".planning/a\nb.md", b"personal\n"),
    (b".planning/\xFF.md", b"personal\n"),
];

/// A personal file with a plain ASCII name, which git never quotes.
const PLAIN_PERSONAL: [File; 1] = [(b".planning/plain.md", b"personal\n")];

/// Fixture steps: `feature/topic` with one commit `feat: add b` (fixture
/// commit 2) adding `src/b.txt` and the three quoted-name personal files.
fn topic_with_quoted_names(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    let files: Vec<File> = [B_FILE].into_iter().chain(QUOTED_PERSONAL).collect();
    commit_files(fixture, TOPIC_CHECKOUT, &files, b"feat: add b\n")
}

/// Fixture steps: `feature/topic` with one commit `feat: add b` (fixture
/// commit 2) adding `src/b.txt` and `.planning/plain.md`.
fn topic_with_plain_name(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    let files: Vec<File> = [B_FILE].into_iter().chain(PLAIN_PERSONAL).collect();
    commit_files(fixture, TOPIC_CHECKOUT, &files, b"feat: add b\n")
}

/// What the oracle was observed doing with the quoted names.
const QUOTED_NAMES_DEFECT: &str = "feature/topic-pr's commit keeps the quoted-name personal \
     files .planning/\\xC3\\xA9.md, .planning/a\\nb.md and .planning/\\xFF.md in its tree, and \
     the cut sets feature/topic-pr to track origin/develop";

/// HARN-06 path names, PRCUT-02: personal paths are removed from every
/// replayed commit, whatever bytes their names hold, so wsx cuts
/// `feature/topic-pr` at one commit carrying only `src/b.txt` beyond the
/// seed. The counterpart control is the same commit with a plain-named
/// personal file, isolating the name bytes as the variable.
///
/// `fixed:`, by observation: devflow's cut exits 0 with all three quoted
/// names in the PR commit's tree, because it matches personal paths against
/// git's C-quoted path output (`".planning/..."`), and sets the PR branch's
/// upstream (`tracking`, PRCUT-06). Its counterpart is `fixed:` for the
/// upstream alone: `.planning/plain.md` is stripped.
fn quoted_personal_names() -> Scenario {
    let replayed = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let expected = cut_outcome(
        0,
        &["refs/heads/feature/topic"],
        "refs/heads/feature/topic-pr",
        replayed.clone(),
        vec![replayed],
    );
    let leaked_files: Vec<File> = seed_plus(&[B_FILE])
        .into_iter()
        .chain(QUOTED_PERSONAL)
        .collect();
    let leaked = commit(b"feat: add b\n", 2, b"chore: initial commit", &leaked_files);
    let recorded = tracked(
        cut_outcome(
            0,
            &["refs/heads/feature/topic"],
            "refs/heads/feature/topic-pr",
            leaked.clone(),
            vec![leaked],
        ),
        "refs/heads/feature/topic-pr",
        "origin",
    );
    Scenario::new(
        "quoted_personal_names",
        fixed(
            topic_cut(topic_with_quoted_names).rust_refs(topic_cut_record()),
            expected.clone(),
            recorded,
            QUOTED_NAMES_DEFECT,
        ),
    )
    .control(
        Role::Counterpart,
        topic_upstream_fixed(
            topic_cut(topic_with_plain_name).rust_refs(topic_cut_record()),
            expected,
        ),
    )
    .harn06(CaseKind::PathNames)
}

// ------------------------------------------------------- merge commits

/// Fixture steps: `feature/topic` with `feat: add b` (fixture commit 2),
/// then a `--no-ff` merge (commit 4) of `feature/other`, made from
/// `workspace/dev` with `feat: add c` (commit 3) adding `src/c.txt`.
fn topic_with_topic_merge(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")?;
    fixture.git_ok(
        TOPIC_CHECKOUT,
        [
            "checkout",
            "--quiet",
            "-b",
            "feature/other",
            "workspace/dev",
        ],
    )?;
    commit_files(fixture, TOPIC_CHECKOUT, &[C_FILE], b"feat: add c\n")?;
    fixture.git_ok(TOPIC_CHECKOUT, ["checkout", "--quiet", "feature/topic"])?;
    fixture.git_tick(
        TOPIC_CHECKOUT,
        [
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge branch 'feature/other' into feature/topic",
            "feature/other",
        ],
    )?;
    Ok(())
}

/// Fixture steps: `feature/topic` with `feat: add b` (fixture commit 2) and
/// `feat: add c` (commit 3), linear.
fn topic_linear(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")?;
    commit_files(fixture, TOPIC_CHECKOUT, &[C_FILE], b"feat: add c\n")
}

/// What the oracle was observed doing with the merge of another topic.
const TOPIC_MERGE_DEFECT: &str = "the cut exits 0 and writes feature/topic-pr with two new \
     commits, feat: add b and feat: add c, the merge of feature/other left out";

/// HARN-06 merges, PRCUT-01: a merge whose merged-in side is neither the
/// integration nor the workspace branch refuses the cut, so wsx exits 1 on
/// `feature/topic` carrying a merge of `feature/other`, with refs, commits
/// and files unchanged. The counterpart control carries the same commits
/// without the merge, and wsx replays both.
///
/// `fixed:`, by observation: devflow's cut replays `feat: add b` and
/// `feat: add c` (reachable through the merge) and counts the merge as
/// `Excluded: 1 planning/environment-only commit(s)`, since `diff-tree`
/// lists no files for a merge; it exits 0, and the PR branch it writes
/// tracks `origin/develop`. Its counterpart is `fixed:` for that upstream
/// alone (`tracking`, PRCUT-06).
fn topic_merge_dropped() -> Scenario {
    let feat_b = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let feat_c = commit(
        b"feat: add c\n",
        3,
        b"feat: add b",
        &seed_plus(&[B_FILE, C_FILE]),
    );
    let recorded = tracked(
        cut_outcome(
            0,
            &["refs/heads/feature/other", "refs/heads/feature/topic"],
            "refs/heads/feature/topic-pr",
            feat_c.clone(),
            vec![feat_b.clone(), feat_c.clone()],
        ),
        "refs/heads/feature/topic-pr",
        "origin",
    );
    Scenario::new(
        "topic_merge_dropped",
        fixed(
            topic_cut(topic_with_topic_merge),
            refusal(),
            recorded,
            TOPIC_MERGE_DEFECT,
        )
        .rust_stderr(
            b"Merge branch 'feature/other' into feature/topic: the second parent is outside the integration and workspace histories",
        ),
    )
    .control(
        Role::Counterpart,
        topic_upstream_fixed(
            topic_cut(topic_linear).rust_refs(topic_cut_record_with(&[
                "pick {id} {id}",
                "pick {ref:refs/heads/feature/topic} {ref:refs/heads/feature/topic-pr}",
            ])),
            cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                feat_c.clone(),
                vec![feat_b, feat_c],
            ),
        ),
    )
    .harn06(CaseKind::Merges)
}

/// `src/d.txt` added on `origin/develop` as `feat: add d`.
const DEVELOP_D: [File; 1] = [D_FILE];

/// Fixture steps: `origin/develop` gains `feat: add d` (fixture commit 2),
/// fetched; `feature/topic` with `feat: add b` (commit 3).
fn topic_after_develop_advanced(fixture: &mut Fixture) -> Result<(), String> {
    advance_and_fetch(fixture, &DEVELOP_D, b"feat: add d\n")?;
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")
}

/// Fixture steps: `topic_after_develop_advanced`, then `origin/develop`
/// merged into `feature/topic` with `--no-ff` (fixture commit 4).
fn topic_with_integration_merge(fixture: &mut Fixture) -> Result<(), String> {
    topic_after_develop_advanced(fixture)?;
    fixture.git_tick(
        TOPIC_CHECKOUT,
        [
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge remote-tracking branch 'origin/develop' into feature/topic",
            "origin/develop",
        ],
    )?;
    Ok(())
}

/// HARN-06 merges, PRCUT-01: a merge whose merged-in side is the integration
/// branch is skipped, its content being on the base already, so wsx cuts
/// `feature/topic-pr` with only `feat: add b` replayed onto the advanced
/// `origin/develop`. The counterpart control is the same branch without the
/// merge.
///
/// `fixed:` for the PR branch's upstream alone (`tracking`, PRCUT-06), by
/// observation, subject and counterpart: devflow's cut replays `feat: add d`
/// to nothing (it is on the base), counts the merge as excluded (`diff-tree`
/// lists no files for it) and replays `feat: add b`, as expected.
fn integration_merged_into_feature() -> Scenario {
    let replayed = commit(
        b"feat: add b\n",
        3,
        b"feat: add d",
        &seed_plus(&[D_FILE, B_FILE]),
    );
    let expected = cut_outcome(
        0,
        &["refs/heads/feature/topic"],
        "refs/heads/feature/topic-pr",
        replayed.clone(),
        vec![replayed],
    );
    Scenario::new(
        "integration_merged_into_feature",
        topic_upstream_fixed(
            topic_cut(topic_with_integration_merge).rust_refs(topic_cut_record_with(&[
                "pick {id} {ref:refs/heads/feature/topic-pr}",
            ])),
            expected.clone(),
        ),
    )
    .control(
        Role::Counterpart,
        topic_upstream_fixed(
            topic_cut(topic_after_develop_advanced).rust_refs(topic_cut_record()),
            expected,
        ),
    )
    .harn06(CaseKind::Merges)
}

fn topic_while_workspace_advances(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")?;
    fixture.write(WORK, b"src/workspace-only.txt", b"workspace edit\n")?;
    fixture.git_ok(WORK, ["add", "--", "src/workspace-only.txt"])?;
    fixture.git_tick(WORK, ["commit", "--quiet", "-m", "feat: advance workspace"])?;
    Ok(())
}

fn topic_before_workspace_update(fixture: &mut Fixture) -> Result<(), String> {
    topic_while_workspace_advances(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[C_FILE], b"feat: add c\n")
}

fn topic_after_workspace_update(fixture: &mut Fixture) -> Result<(), String> {
    topic_while_workspace_advances(fixture)?;
    fixture.git_tick(
        TOPIC_CHECKOUT,
        ["merge", "--quiet", "--no-ff", "--no-edit", "workspace/dev"],
    )?;
    commit_files(fixture, TOPIC_CHECKOUT, &[C_FILE], b"feat: add c\n")
}

fn unscoped_after_update() -> Scenario {
    let first = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let case = |steps, last_step| {
        let last = commit(
            b"feat: add c\n",
            last_step,
            b"feat: add b",
            &seed_plus(&[B_FILE, C_FILE]),
        );
        topic_upstream_fixed(
            topic_cut(steps).rust_refs(topic_cut_record_with(&[
                "pick {id} {id}",
                "pick {ref:refs/heads/feature/topic} {ref:refs/heads/feature/topic-pr}",
            ])),
            cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                last.clone(),
                vec![first.clone(), last],
            ),
        )
    };
    Scenario::new(
        "unscoped_after_update",
        case(topic_after_workspace_update, 5),
    )
    .control(Role::Counterpart, case(topic_before_workspace_update, 4))
    .harn06(CaseKind::Merges)
}

/// `src/a.txt` as `feature/topic` changes it.
const A_MINE: File = (b"src/a.txt", b"mine\n");

/// `src/a.txt` as `origin/develop` changes it.
const A_THEIRS: [File; 1] = [(b"src/a.txt", b"theirs\n")];

/// `src/c.txt` added on `origin/develop`.
const DEVELOP_C: [File; 1] = [C_FILE];

/// Fixture steps: `feature/topic` with `feat: change a` (fixture commit 2,
/// `src/a.txt` = `mine`); `origin/develop` gains `feat: change a upstream`
/// (commit 3, `src/a.txt` = `theirs`), fetched; `origin/develop` merged
/// into `feature/topic` (commit 4), the conflict resolved to `merged` and
/// the resolution adding `.planning/MERGE-NOTES.md`. Fails unless the merge
/// conflicts.
fn topic_with_resolution_adding_personal_file(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[A_MINE], b"feat: change a\n")?;
    advance_and_fetch(fixture, &A_THEIRS, b"feat: change a upstream\n")?;
    let merge = fixture.git(
        TOPIC_CHECKOUT,
        ["merge", "--quiet", "--no-commit", "origin/develop"],
    )?;
    if merge.status.code() != Some(1) {
        return Err(format!(
            "merging origin/develop into feature/topic exited {:?}, not 1 with a conflict",
            merge.status.code()
        ));
    }
    fixture.write(TOPIC_CHECKOUT, b"src/a.txt", b"merged\n")?;
    fixture.write(TOPIC_CHECKOUT, b".planning/MERGE-NOTES.md", b"# Notes\n")?;
    fixture.git_ok(TOPIC_CHECKOUT, ["add", "--all"])?;
    fixture.git_tick(TOPIC_CHECKOUT, ["commit", "--quiet", "--no-edit"])?;
    Ok(())
}

/// Fixture steps: `feature/topic` with `feat: change a` (fixture commit 2,
/// `src/a.txt` = `mine`); `origin/develop` gains `feat: add c` (commit 3),
/// fetched and merged into `feature/topic` with `--no-ff` (commit 4), with
/// no conflict and no resolution changes.
fn topic_with_clean_integration_merge(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[A_MINE], b"feat: change a\n")?;
    advance_and_fetch(fixture, &DEVELOP_C, b"feat: add c\n")?;
    fixture.git_tick(
        TOPIC_CHECKOUT,
        [
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge remote-tracking branch 'origin/develop' into feature/topic",
            "origin/develop",
        ],
    )?;
    Ok(())
}

/// HARN-06 merges, PRCUT-01: a merge of the integration branch is skipped
/// only when it carries no resolution changes of its own in non-personal
/// paths; this one resolves `src/a.txt` to `merged` (and adds a personal
/// file), so wsx refuses the cut, naming the merge, with refs, commits and
/// files unchanged. The counterpart control's integration merge has no
/// resolution changes; wsx skips it and replays `feat: change a`.
///
/// `fixed:`, by observation: devflow's cut also exits 1, but for another
/// reason and with a leftover: it replays `feat: change a` onto the advanced
/// `origin/develop` first, that conflicts on `src/a.txt` (`unresolved code
/// conflict`), and it exits leaving `feature/topic-pr` created at
/// `origin/develop`'s tip, `feat: change a upstream`, and tracking
/// `origin/develop`. It never reaches the merge. Its counterpart is `fixed:`
/// for the PR branch's upstream alone (`tracking`, PRCUT-06).
fn merge_resolution_adds_personal_file() -> Scenario {
    let replayed = commit(
        b"feat: change a\n",
        2,
        b"feat: add c",
        &[SEED_FILES[0], A_MINE, C_FILE],
    );
    let upstream = commit(
        b"feat: change a upstream\n",
        3,
        b"chore: initial commit",
        &[SEED_FILES[0], A_THEIRS[0]],
    );
    let recorded = tracked(
        cut_outcome(
            1,
            &["refs/heads/feature/topic"],
            "refs/heads/feature/topic-pr",
            upstream,
            Vec::new(),
        ),
        "refs/heads/feature/topic-pr",
        "origin",
    );
    Scenario::new(
        "merge_resolution_adds_personal_file",
        fixed(
            topic_cut(topic_with_resolution_adding_personal_file),
            refusal(),
            recorded,
            "the refused cut leaves a new branch feature/topic-pr behind",
        )
        .oracle_stderr(UNRESOLVED_CONFLICT)
        .rust_stderr(
            b"Merge remote-tracking branch 'origin/develop' into feature/topic: its resolution changes src/a.txt",
        ),
    )
    .control(
        Role::Counterpart,
        topic_upstream_fixed(
            topic_cut(topic_with_clean_integration_merge).rust_refs(topic_cut_record_with(&[
                "pick {id} {ref:refs/heads/feature/topic-pr}",
            ])),
            cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                replayed.clone(),
                vec![replayed],
            ),
        ),
    )
    .harn06(CaseKind::Merges)
}

/// A personal file a merge resolution adds.
const PERSONAL_NOTES: &[u8] = b".planning/MERGE-NOTES.md";

/// A non-personal file a merge resolution adds.
const CODE_NOTES: &[u8] = b"src/MERGE-NOTES.md";

/// Fixture steps: `workspace/dev` gains `chore(ws): change a locally`
/// (fixture commit 2, `src/a.txt` = `ws`); `feature/topic` from it with
/// `feat: add b` (commit 3); `origin/develop` gains `feat: change a upstream`
/// (commit 4, `src/a.txt` = `theirs`), fetched and merged into
/// `feature/topic` (commit 5). The merge conflicts on `src/a.txt`, which the
/// resolution sets to `origin/develop`'s `theirs`, and the resolution adds
/// `notes`. The conflict's feature side comes from before the fork, so no
/// replayed commit touches `src/a.txt`. Fails unless the merge conflicts.
fn topic_merge_resolution_adding(fixture: &mut Fixture, notes: &[u8]) -> Result<(), String> {
    commit_files(
        fixture,
        WORK,
        &[(b"src/a.txt", b"ws\n")],
        b"chore(ws): change a locally\n",
    )?;
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")?;
    advance_and_fetch(fixture, &A_THEIRS, b"feat: change a upstream\n")?;
    let merge = fixture.git(
        TOPIC_CHECKOUT,
        ["merge", "--quiet", "--no-commit", "origin/develop"],
    )?;
    if merge.status.code() != Some(1) {
        return Err(format!(
            "merging origin/develop into feature/topic exited {:?}, not 1 with a conflict",
            merge.status.code()
        ));
    }
    fixture.write(TOPIC_CHECKOUT, A_THEIRS[0].0, A_THEIRS[0].1)?;
    fixture.write(TOPIC_CHECKOUT, notes, b"# Notes\n")?;
    fixture.git_ok(TOPIC_CHECKOUT, ["add", "--all"])?;
    fixture.git_tick(TOPIC_CHECKOUT, ["commit", "--quiet", "--no-edit"])?;
    Ok(())
}

/// Fixture steps: `topic_merge_resolution_adding` the personal
/// `.planning/MERGE-NOTES.md`.
fn topic_merge_resolution_adding_personal(fixture: &mut Fixture) -> Result<(), String> {
    topic_merge_resolution_adding(fixture, PERSONAL_NOTES)
}

/// Fixture steps: `topic_merge_resolution_adding` the non-personal
/// `src/MERGE-NOTES.md`.
fn topic_merge_resolution_adding_code(fixture: &mut Fixture) -> Result<(), String> {
    topic_merge_resolution_adding(fixture, CODE_NOTES)
}

/// What the oracle was observed doing with a merge resolution that adds a
/// non-personal file.
const CODE_RESOLUTION_DEFECT: &str = "the cut exits 0 and writes feature/topic-pr with one new \
     commit feat: add b, the merge's added src/MERGE-NOTES.md left out";

/// HARN-06 merges, PRCUT-01: a merge of the integration branch is skipped
/// when its own resolution changes touch only personal paths. Here the
/// conflict on `src/a.txt` is resolved to `origin/develop`'s side, so the
/// merge's only change against both parents is the personal
/// `.planning/MERGE-NOTES.md`, and wsx cuts `feature/topic-pr` with `feat:
/// add b` replayed onto `origin/develop`. Every replay before the merge
/// applies cleanly, so the merge itself is reached.
///
/// The counterpart control flips one variable, the added file's path: the
/// resolution adds the non-personal `src/MERGE-NOTES.md`, a resolution
/// change of its own in a non-personal path, so wsx refuses the cut, naming
/// the merge, with refs, commits and files unchanged.
///
/// `fixed:` for the PR branch's upstream alone (`tracking`, PRCUT-06), by
/// observation: devflow's cut replays `feat: add b`, replays `feat: change a
/// upstream` (reachable through the merge) to nothing, and counts the merge
/// as excluded, since `diff-tree` lists no files for a merge. Its
/// counterpart is `fixed:`: the oracle does the same there, upstream
/// included, and exits 0.
fn merge_resolution_only_personal_file() -> Scenario {
    let replayed = commit(
        b"feat: add b\n",
        3,
        b"feat: change a upstream",
        &[SEED_FILES[0], A_THEIRS[0], B_FILE],
    );
    let cut = cut_outcome(
        0,
        &["refs/heads/feature/topic"],
        "refs/heads/feature/topic-pr",
        replayed.clone(),
        vec![replayed],
    );
    Scenario::new(
        "merge_resolution_only_personal_file",
        topic_upstream_fixed(
            topic_cut(topic_merge_resolution_adding_personal).rust_refs(topic_cut_record_with(&[
                "pick {id} {ref:refs/heads/feature/topic-pr}",
            ])),
            cut.clone(),
        ),
    )
    .control(
        Role::Counterpart,
        fixed(
            topic_cut(topic_merge_resolution_adding_code),
            refusal(),
            tracked(cut, "refs/heads/feature/topic-pr", "origin"),
            CODE_RESOLUTION_DEFECT,
        )
        .rust_stderr(
            b"Merge remote-tracking branch 'origin/develop' into feature/topic: its resolution changes src/MERGE-NOTES.md",
        ),
    )
    .harn06(CaseKind::Merges)
}

// ------------------------------------------------ existing PR branch

/// Fixture steps: `feature/phase-1` with `feat(1): add b` (fixture commit 2).
fn phase_with_b(fixture: &mut Fixture) -> Result<(), String> {
    phase_worktree(fixture)?;
    commit_files(fixture, PHASE_CHECKOUT, &[B_FILE], b"feat(1): add b\n")
}

/// Fixture steps: `phase_with_b`, then `feature/phase-1-pr` made from
/// `origin/develop` with `feat(1): add b` cherry-picked (fixture commit 3)
/// and a reviewer commit `fix(1): review fixup` (commit 4) changing
/// `src/b.txt`; the phase worktree is left on `feature/phase-1`.
fn phase_with_existing_pr(fixture: &mut Fixture) -> Result<(), String> {
    phase_with_b(fixture)?;
    fixture.git_ok(
        PHASE_CHECKOUT,
        [
            "checkout",
            "--quiet",
            "--no-track",
            "-b",
            "feature/phase-1-pr",
            "origin/develop",
        ],
    )?;
    fixture.git_tick(PHASE_CHECKOUT, ["cherry-pick", "feature/phase-1"])?;
    commit_files(
        fixture,
        PHASE_CHECKOUT,
        &[(b"src/b.txt", b"b reviewed\n")],
        b"fix(1): review fixup\n",
    )?;
    fixture.git_ok(PHASE_CHECKOUT, ["checkout", "--quiet", "feature/phase-1"])?;
    Ok(())
}

/// HARN-06 existing PR branch, PRCUT-08: a cut whose target PR branch
/// already exists, and is not the recorded result of a previous cut of this
/// source, refuses, so wsx exits 1 with `feature/phase-1-pr` and its
/// reviewer commit `fix(1): review fixup` unchanged. The counterpart control
/// has no PR branch yet, and wsx cuts it.
///
/// `fixed:`, by observation: devflow's cut runs `git branch -f` on the
/// existing branch, replays `feat(1): add b` onto `origin/develop` and exits
/// 0, so `feature/phase-1-pr` ends at the new replay, tracking
/// `origin/develop`, and no ref reaches the reviewer commit. Its counterpart
/// is `fixed:` for the PR branch's upstream alone (`tracking`, PRCUT-06).
fn existing_pr_branch_with_extra_commits() -> Scenario {
    let replayed = commit(
        b"feat(1): add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let recorded = tracked(
        cut_outcome(
            0,
            &["refs/heads/feature/phase-1"],
            "refs/heads/feature/phase-1-pr",
            replayed.clone(),
            vec![replayed.clone()],
        ),
        "refs/heads/feature/phase-1-pr",
        "origin",
    );
    Scenario::new(
        "existing_pr_branch_with_extra_commits",
        fixed(
            phase_cut(phase_with_existing_pr),
            refusal(),
            recorded,
            "the cut exits 0 and moves feature/phase-1-pr from fix(1): review fixup to a new \
             commit feat(1): add b",
        )
        .rust_stderr(
            b"wsx cut: PR branch feature/phase-1-pr already exists and has no cut record\
              ; use --force to replace it, keeping its commits under refs/wsx/backup/\n",
        ),
    )
    .control(
        Role::Counterpart,
        phase_upstream_fixed(
            phase_cut(phase_with_b),
            cut_outcome(
                0,
                &["refs/heads/feature/phase-1"],
                "refs/heads/feature/phase-1-pr",
                replayed.clone(),
                vec![replayed],
            ),
        )
        .rust_refs(phase_tip_pick("origin")),
    )
    .harn06(CaseKind::ExistingPrBranch)
}

/// Fixture steps: `topic_from_develop`; `feature/topic-pr` made from
/// `origin/develop` with `feat: add b` cherry-picked (fixture commit 3), as
/// an earlier cut of `feature/topic` would leave it, and its cut record
/// written by hand with the ids git reads; with `commits_on_top`, a reviewer
/// commit `fix: review fixup` on `feature/topic-pr` after the record; then a
/// source commit `feat: add c`. The topic worktree is left on
/// `feature/topic`.
fn topic_with_recorded_pr_in(fixture: &mut Fixture, commits_on_top: bool) -> Result<(), String> {
    topic_from_develop(fixture)?;
    fixture.git_ok(
        TOPIC_CHECKOUT,
        [
            "checkout",
            "--quiet",
            "--no-track",
            "-b",
            "feature/topic-pr",
            "origin/develop",
        ],
    )?;
    fixture.git_tick(TOPIC_CHECKOUT, ["cherry-pick", "feature/topic"])?;
    let id = |fixture: &Fixture, name: &str| -> Result<String, String> {
        let raw = fixture.git_ok(WORK, ["rev-parse", "--verify", name])?;
        std::str::from_utf8(raw.trim_ascii_end())
            .map(str::to_owned)
            .map_err(|err| err.to_string())
    };
    let source_tip = id(fixture, "refs/heads/feature/topic")?;
    let pr_tip = id(fixture, "refs/heads/feature/topic-pr")?;
    let base = id(fixture, "refs/remotes/origin/develop")?;
    write_cut_record(
        fixture,
        "refs/wsx/cut/feature/topic-pr",
        format!(
            "wsx-cut 1\nsource feature/topic\nsource-tip {source_tip}\npr-tip {pr_tip}\n\
             base {base}\npick {source_tip} {pr_tip}\n"
        )
        .as_bytes(),
    )?;
    if commits_on_top {
        commit_files(
            fixture,
            TOPIC_CHECKOUT,
            &[(b"src/b.txt", b"b reviewed\n")],
            b"fix: review fixup\n",
        )?;
    }
    fixture.git_ok(TOPIC_CHECKOUT, ["checkout", "--quiet", "feature/topic"])?;
    commit_files(fixture, TOPIC_CHECKOUT, &[C_FILE], b"feat: add c\n")
}

/// `topic_with_recorded_pr_in` with the PR branch at its recorded tip.
fn topic_with_recorded_pr(fixture: &mut Fixture) -> Result<(), String> {
    topic_with_recorded_pr_in(fixture, false)
}

/// `topic_with_recorded_pr_in` with a reviewer commit on the PR branch.
fn topic_with_commits_on_recorded_pr(fixture: &mut Fixture) -> Result<(), String> {
    topic_with_recorded_pr_in(fixture, true)
}

/// PRCUT-08 re-cut, D-01: `feature/topic-pr` is the exact recorded result of
/// an earlier cut of `feature/topic`, so the cut replays both source commits
/// onto `origin/develop` and replaces the branch and its record, writing no
/// backup ref (the refs are listed exactly). The counterpart control adds a
/// reviewer commit on top of the recorded tip, and the cut refuses with
/// every ref unchanged (D-02).
fn recut_replaces_the_recorded_result() -> Scenario {
    let feat_b = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let feat_c = commit(
        b"feat: add c\n",
        4,
        b"feat: add b",
        &seed_plus(&[B_FILE, C_FILE]),
    );
    let no_oracle = OracleSide::NotImplemented {
        why: "the oracle does not write cut records",
    };
    Scenario::new(
        "recut_replaces_the_recorded_result",
        topic_cut(topic_with_recorded_pr)
            .oracle(no_oracle.clone())
            .expect(cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                feat_c.clone(),
                vec![feat_b, feat_c],
            ))
            .rust_refs(topic_cut_record_with(&[
                "pick {id} {id}",
                "pick {ref:refs/heads/feature/topic} {ref:refs/heads/feature/topic-pr}",
            ])),
    )
    .control(
        Role::Counterpart,
        topic_cut(topic_with_commits_on_recorded_pr)
            .oracle(no_oracle)
            .expect(refusal())
            .rust_stderr(
                b"wsx cut: PR branch feature/topic-pr has commits on top of the recorded cut \
                  c1f2559a726eeb312e70fcdbc79c3264739debb1\
                  ; use --force to replace it, keeping its commits under refs/wsx/backup/\n",
            ),
    )
}

/// The fixture tag on the PR branch's tip before a forced cut moves it.
const OLD_PR_TIP: &str = "refs/tags/old-pr-tip";
const OLD_BACKUP: &str = "refs/wsx/backup/feature/phase-1-pr@20000101T000000Z";

/// Why no case of `force_keeps_discarded_commits` has an oracle side.
const NO_ORACLE_FORCE: &str = "cut-pr-branch.sh has no --force; \
     existing_pr_branch_with_extra_commits records the oracle on this fixture";

/// Fixture steps: `phase_with_existing_pr`, then the lightweight tag
/// `refs/tags/old-pr-tip` at the PR branch's tip `fix(1): review fixup`, so a
/// case can name the old tip after the cut has moved the branch.
fn phase_with_tagged_existing_pr(fixture: &mut Fixture) -> Result<(), String> {
    phase_with_existing_pr(fixture)?;
    fixture.git_ok(WORK, ["tag", "old-pr-tip", "refs/heads/feature/phase-1-pr"])?;
    fixture.git_ok(WORK, ["update-ref", OLD_BACKUP, OLD_PR_TIP])?;
    Ok(())
}

/// PRCUT-08 --force, D-02 and D-03: `feature/phase-1-pr` exists with a
/// reviewer commit and no cut record, and `wsx cut --force` replaces it.
/// The branch ends at the new replay of `feat(1): add b` on
/// `origin/develop`, the cut record is written, the earlier backup survives, and one new
/// `refs/wsx/backup/feature/phase-1-pr@<stamp>` holds the old tip, the
/// commit the fixture tagged `old-pr-tip` (the refs are listed exactly).
///
/// The counterpart control flips one variable, `--force`: without it the
/// same branch refuses for having no cut record, with every ref unchanged.
fn force_keeps_discarded_commits() -> Scenario {
    let force_cut = |force| {
        Case::new(
            cut_config(),
            phase_with_tagged_existing_pr,
            Action::Cut {
                checkout: PHASE_CHECKOUT.to_owned(),
                scope: Some("1".to_owned()),
                allow_dirty: false,
                force,
                allow_incomplete: None,
                pr_branch: None,
            },
        )
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_FORCE,
        })
    };
    let replayed = commit(
        b"feat(1): add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let mut written = phase_tip_pick("origin");
    written.push(RefExpect {
        name: "refs/wsx/backup/feature/phase-1-pr@{stamp}".to_owned(),
        tip: Tip::SameAs(OLD_PR_TIP.to_owned()),
    });
    Scenario::new(
        "force_keeps_discarded_commits",
        force_cut(true)
            .expect(cut_outcome(
                0,
                &["refs/heads/feature/phase-1", OLD_PR_TIP, OLD_BACKUP],
                "refs/heads/feature/phase-1-pr",
                replayed.clone(),
                vec![replayed],
            ))
            .rust_refs(written),
    )
    .control(
        Role::Counterpart,
        force_cut(false).expect(refusal()).rust_stderr(
            b"wsx cut: PR branch feature/phase-1-pr already exists and has no cut record\
              ; use --force to replace it, keeping its commits under refs/wsx/backup/\n",
        ),
    )
}

// ----------------------------------------------- conflict mid-replay

/// Fixture steps: `phase_with_b`, then `feat(1): change a` (fixture commit
/// 3, `src/a.txt` = `mine`); `origin/develop` gains `feat: change a
/// upstream` (commit 4, `src/a.txt` = `theirs`), fetched.
fn phase_with_conflicting_commit(fixture: &mut Fixture) -> Result<(), String> {
    phase_with_b(fixture)?;
    commit_files(fixture, PHASE_CHECKOUT, &[A_MINE], b"feat(1): change a\n")?;
    advance_and_fetch(fixture, &A_THEIRS, b"feat: change a upstream\n")
}

/// Fixture steps: `phase_with_b`; `origin/develop` gains `feat: change a
/// upstream` (fixture commit 3, `src/a.txt` = `theirs`), fetched.
fn phase_b_after_upstream_change(fixture: &mut Fixture) -> Result<(), String> {
    phase_with_b(fixture)?;
    advance_and_fetch(fixture, &A_THEIRS, b"feat: change a upstream\n")
}

/// The interrupted-cut edge, PRCUT-03: the PR branch ref is written only
/// after every commit has replayed, and a conflict refuses the cut, so when
/// the second phase commit conflicts with `origin/develop` wsx exits 1 with
/// no `feature/phase-1-pr` created and refs, commits and files unchanged.
/// The counterpart control is the same branch without the conflicting
/// commit, and wsx cuts it onto the advanced `origin/develop`.
///
/// `fixed:`, by observation: devflow's cut replays `feat(1): add b`, then
/// stops on `unresolved code conflict` in `feat(1): change a` and exits 1,
/// leaving `feature/phase-1-pr` created at the first replay, tracking
/// `origin/develop`. The source checkout is back on `feature/phase-1` with
/// its files and index unchanged and no operation left in progress. Its
/// counterpart is `fixed:` for the PR branch's upstream alone (`tracking`,
/// PRCUT-06).
fn conflict_leaves_partial_pr_branch() -> Scenario {
    let replayed = commit(
        b"feat(1): add b\n",
        2,
        b"feat: change a upstream",
        &[SEED_FILES[0], A_THEIRS[0], B_FILE],
    );
    let recorded = tracked(
        cut_outcome(
            1,
            &["refs/heads/feature/phase-1"],
            "refs/heads/feature/phase-1-pr",
            replayed.clone(),
            vec![replayed.clone()],
        ),
        "refs/heads/feature/phase-1-pr",
        "origin",
    );
    Scenario::new(
        "conflict_leaves_partial_pr_branch",
        fixed(
            phase_cut(phase_with_conflicting_commit),
            refusal(),
            recorded,
            "the refused cut leaves a new branch feature/phase-1-pr behind, holding a new commit \
             feat(1): add b",
        )
        .oracle_stderr(UNRESOLVED_CONFLICT)
        .rust_stderr(
            b"wsx cut: cannot replay 81d1cace44cd90b647ab1c5eebfe720607ed2577 feat(1): change a: \
              unresolved conflict in src/a.txt\ngit said:\n\x20\x20error: could not apply 81d1cac",
        ),
    )
    .control(
        Role::Counterpart,
        phase_upstream_fixed(
            phase_cut(phase_b_after_upstream_change),
            cut_outcome(
                0,
                &["refs/heads/feature/phase-1"],
                "refs/heads/feature/phase-1-pr",
                replayed.clone(),
                vec![replayed],
            ),
        )
        .rust_refs(phase_tip_pick("origin")),
    )
}

// ------------------------------------------ scoped and unscoped commits

/// wsx's refusal of the phase-1 cut that leaves out `fix: unscoped code`
/// (PRCUT-05, D-05).
const INCOMPLETE_CUT_STDERR: &[u8] =
    b"wsx cut: the scoped cut leaves out commits whose change is not on \
      refs/remotes/origin/develop: 49181be8f78fd54c5932fdf7a6b388b46cb94aae fix: unscoped code\
      ; pass --allow-incomplete <reason> to cut without them\n";

/// `src/e.txt`, the change already landed on `origin/develop`.
const LANDED: [File; 1] = [(b"src/e.txt", b"e\n")];

/// Fixture steps: `feature/phase-1` with `feat(1): scoped` (fixture commit
/// 2, `src/b.txt`), `fix: unscoped code` (commit 3, `src/c.txt`) and
/// `feat(1-02): second scoped` (commit 4, `src/d.txt`), in that order.
fn phase_with_unscoped_commit(fixture: &mut Fixture) -> Result<(), String> {
    phase_worktree(fixture)?;
    commit_files(fixture, PHASE_CHECKOUT, &[B_FILE], b"feat(1): scoped\n")?;
    commit_files(fixture, PHASE_CHECKOUT, &[C_FILE], b"fix: unscoped code\n")?;
    commit_files(
        fixture,
        PHASE_CHECKOUT,
        &[D_FILE],
        b"feat(1-02): second scoped\n",
    )
}

/// Fixture steps: `origin/develop` gains `fix: landed` (fixture commit 2,
/// `src/e.txt`), fetched; `feature/phase-1` with its own `fix: landed`
/// (commit 3) making the identical change, then `feat(1): scoped` (commit
/// 4, `src/b.txt`).
fn phase_with_landed_commit(fixture: &mut Fixture) -> Result<(), String> {
    advance_and_fetch(fixture, &LANDED, b"fix: landed\n")?;
    phase_worktree(fixture)?;
    commit_files(fixture, PHASE_CHECKOUT, &LANDED, b"fix: landed\n")?;
    commit_files(fixture, PHASE_CHECKOUT, &[B_FILE], b"feat(1): scoped\n")
}

/// HARN-06 scoped and unscoped commits, PRCUT-05: every commit the source
/// branch made since its fork that touches a non-personal path must be
/// replayed, so wsx refuses a phase-1 cut that would leave out `fix:
/// unscoped code`, naming it, with refs, commits and files unchanged. The
/// counterpart control is PRCUT-05's passing case: a scoped cut from a
/// branch that also carries work already landed on `origin/develop`, which
/// wsx cuts with `feat(1): scoped` replayed.
///
/// `fixed:`, by observation: devflow's cut replays `feat(1): scoped` and
/// `feat(1-02): second scoped` in their original order, leaves `fix:
/// unscoped code` out with no warning on stdout or stderr, and exits 0, the
/// PR branch tracking `origin/develop`. Its counterpart is `fixed:` for that
/// upstream alone (`tracking`, PRCUT-06).
fn scoped_and_unscoped_commits() -> Scenario {
    let replayed = commit(
        b"feat(1): scoped\n",
        4,
        b"fix: landed",
        &[SEED_FILES[0], SEED_FILES[1], LANDED[0], B_FILE],
    );
    let scoped = commit(
        b"feat(1): scoped\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let second = commit(
        b"feat(1-02): second scoped\n",
        4,
        b"feat(1): scoped",
        &seed_plus(&[B_FILE, D_FILE]),
    );
    let recorded = tracked(
        cut_outcome(
            0,
            &["refs/heads/feature/phase-1"],
            "refs/heads/feature/phase-1-pr",
            second.clone(),
            vec![scoped, second],
        ),
        "refs/heads/feature/phase-1-pr",
        "origin",
    );
    Scenario::new(
        "scoped_and_unscoped_commits",
        fixed(
            phase_cut(phase_with_unscoped_commit),
            refusal(),
            recorded,
            "the cut exits 0 and writes feature/phase-1-pr with two new commits, feat(1): scoped \
             and feat(1-02): second scoped, fix: unscoped code left out",
        )
        .rust_stderr(INCOMPLETE_CUT_STDERR),
    )
    .control(
        Role::Counterpart,
        phase_upstream_fixed(
            phase_cut(phase_with_landed_commit),
            cut_outcome(
                0,
                &["refs/heads/feature/phase-1"],
                "refs/heads/feature/phase-1-pr",
                replayed.clone(),
                vec![replayed],
            ),
        )
        .rust_refs(phase_cut_record(
            "origin",
            &[
                "pick {ref:refs/heads/feature/phase-1} {ref:refs/heads/feature/phase-1-pr}",
                "landed {id}",
            ],
        )),
    )
    .harn06(CaseKind::ScopedAndUnscoped)
}

/// The `--allow-incomplete` reason `allow_incomplete_prints_the_reason`
/// passes.
const SHIPS_SEPARATELY: &str = "fix ships separately";

/// Why no case of `allow_incomplete_prints_the_reason` has an oracle side.
const NO_ORACLE_ALLOW_INCOMPLETE: &str = "cut-pr-branch.sh has no --allow-incomplete; \
     scoped_and_unscoped_commits records the oracle on this fixture";

/// PRCUT-05 and D-06: the phase-1 cut that `scoped_and_unscoped_commits`
/// refuses, with `--allow-incomplete "fix ships separately"`, publishes
/// `feat(1): scoped` and `feat(1-02): second scoped`. Its record stores the
/// reason on the line after `scope 1` and marks `fix: unscoped code` as
/// `left-out` after the picks, so it still accounts for every source
/// commit, and stderr shows the reason beside that commit.
///
/// The counterpart control flips one variable, the flag: without it the
/// same cut refuses as `incomplete_cut`, with every ref unchanged.
fn allow_incomplete_prints_the_reason() -> Scenario {
    let reason_cut = |allow_incomplete: Option<&str>| {
        Case::new(
            cut_config(),
            phase_with_unscoped_commit,
            Action::Cut {
                checkout: PHASE_CHECKOUT.to_owned(),
                scope: Some("1".to_owned()),
                allow_dirty: false,
                force: false,
                allow_incomplete: allow_incomplete.map(str::to_owned),
                pr_branch: None,
            },
        )
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_ALLOW_INCOMPLETE,
        })
    };
    let scoped = commit(
        b"feat(1): scoped\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let second = commit(
        b"feat(1-02): second scoped\n",
        4,
        b"feat(1): scoped",
        &seed_plus(&[B_FILE, D_FILE]),
    );
    Scenario::new(
        "allow_incomplete_prints_the_reason",
        reason_cut(Some(SHIPS_SEPARATELY))
            .expect(cut_outcome(
                0,
                &["refs/heads/feature/phase-1"],
                "refs/heads/feature/phase-1-pr",
                second.clone(),
                vec![scoped, second],
            ))
            .rust_refs(phase_cut_record(
                "origin",
                &[
                    "reason fix ships separately",
                    "pick {id} {id}",
                    "pick {ref:refs/heads/feature/phase-1} {ref:refs/heads/feature/phase-1-pr}",
                    "left-out 49181be8f78fd54c5932fdf7a6b388b46cb94aae",
                ],
            ))
            .rust_stderr(
                b"wsx cut: left out 49181be8f78fd54c5932fdf7a6b388b46cb94aae fix: unscoped code: \
                  fix ships separately\n",
            ),
    )
    .control(
        Role::Counterpart,
        reason_cut(None)
            .expect(refusal())
            .rust_stderr(INCOMPLETE_CUT_STDERR),
    )
}

// ----------------------------------------------------------- fork layout

/// The fork layout: `develop` comes from the base remote `upstream`, and the
/// push remote `origin` holds only the workspace branch.
fn fork() -> RepoConfig {
    cut_config().with_remotes("upstream", "origin")
}

/// The refs the fork preset holds: no `origin/develop` and no `origin/HEAD`.
const FORK_REFS: [&str; 5] = [
    "refs/heads/develop",
    "refs/heads/workspace/dev",
    "refs/remotes/origin/workspace/dev",
    "refs/remotes/upstream/HEAD",
    "refs/remotes/upstream/develop",
];

/// Fixture steps: `phase_with_b` (fixture commit 2); `upstream/develop`
/// gains `feat: add d` (commit 3, `src/d.txt`), fetched into `work`, so the
/// cut's own fetch changes nothing and local `develop` stays behind it.
fn fork_phase_with_b(fixture: &mut Fixture) -> Result<(), String> {
    phase_with_b(fixture)?;
    fixture.advance_remote("upstream", "develop", |fixture, clone| {
        commit_files(fixture, clone, &DEVELOP_D, b"feat: add d\n")
    })?;
    fixture.git_ok(WORK, ["fetch", "--quiet", "upstream"])?;
    Ok(())
}

/// Fixture steps: `fork_phase_with_b`, then the `upstream` remote removed
/// from `work`, taking its remote-tracking refs with it.
fn fork_phase_without_upstream(fixture: &mut Fixture) -> Result<(), String> {
    fork_phase_with_b(fixture)?;
    fixture.git_ok(WORK, ["remote", "remove", "upstream"])?;
    Ok(())
}

/// A phase-1 cut in the fork layout, built by `steps`.
fn fork_phase_cut(steps: FixtureFn) -> Case {
    Case::new(
        fork(),
        steps,
        Action::Cut {
            checkout: PHASE_CHECKOUT.to_owned(),
            scope: Some("1".to_owned()),
            allow_dirty: false,
            force: false,
            allow_incomplete: None,
            pr_branch: None,
        },
    )
}

/// HARN-06 fork layout, PRCUT-01 and CONF-04: the PR branch is made from the
/// freshly fetched `<base-remote>/<integration>`, and the base remote is
/// configured apart from the push remote, so wsx cuts `feature/phase-1-pr`
/// with `feat(1): add b` replayed onto `upstream/develop`'s tip `feat: add
/// d`, which local `develop` and the push remote `origin` lack.
///
/// The counterpart control removes the `upstream` remote, so the base remote
/// cannot be fetched. wsx reports invalid configuration with exit 4 and
/// leaves refs, commits and files unchanged.
///
/// `fixed:` for the PR branch's upstream alone (`tracking`, PRCUT-06), by
/// observation: devflow's cut takes its base remote from `BASE_REMOTE`, so it
/// fetches and cuts from `upstream`, and the PR branch tracks
/// `upstream/develop`. The counterpart records the oracle's exit 128
/// from `git fetch upstream develop` as a regression from wsx's exit 4.
fn fork_layout() -> Scenario {
    let replayed = commit(
        b"feat(1): add b\n",
        2,
        b"feat: add d",
        &seed_plus(&[D_FILE, B_FILE]),
    );
    let mut refs: Vec<RefExpect> = FORK_REFS
        .iter()
        .chain(&["refs/heads/feature/phase-1"])
        .map(|name| RefExpect {
            name: (*name).to_owned(),
            tip: Tip::Unchanged,
        })
        .collect();
    refs.push(RefExpect {
        name: "refs/heads/feature/phase-1-pr".to_owned(),
        tip: Tip::Commit(replayed.clone()),
    });
    Scenario::new(
        "fork_layout",
        upstream_fixed(
            fork_phase_cut(fork_phase_with_b),
            Outcome {
                exit: 0,
                refs: RefsExpect::exactly(refs),
                new_commits: vec![replayed],
                files: FilesExpect::Unchanged,
            },
            "refs/heads/feature/phase-1-pr",
            "upstream",
            FORK_PR_TRACKS,
        )
        .rust_refs(phase_tip_pick("upstream")),
    )
    .control(
        Role::Counterpart,
        fork_phase_cut(fork_phase_without_upstream)
            .expect(Outcome {
                exit: 4,
                ..refusal()
            })
            .class(Class::Regression {
                reason: "an undefined base remote is invalid configuration before any fetch",
            })
            .oracle(OracleSide::Recorded(Outcome {
                exit: 128,
                ..refusal()
            }))
            .oracle_stderr(b"fatal: 'upstream' does not appear to be a git repository\n")
            .rust_stderr(
                b"wsx cut: wsx.baseRemote names the remote upstream, which this repository does not define.\n\
                  Add it, or change the key:\n\tgit remote add upstream <url>\n\
                  \tgit config --local wsx.baseRemote <remote>\n",
            ),
    )
    .harn06(CaseKind::ForkLayout)
}

// ------------------------------------------- re-cut after a squash merge

/// Fixture steps: `phase_with_b` (fixture commit 2), then `feat(1): add c`
/// (commit 3, `src/c.txt`).
fn phase_with_b_and_c(fixture: &mut Fixture) -> Result<(), String> {
    phase_with_b(fixture)?;
    commit_files(fixture, PHASE_CHECKOUT, &[C_FILE], b"feat(1): add c\n")
}

/// Fixture steps: `phase_with_b_and_c`; `origin/develop` gains `feat: add b
/// (#1)` (fixture commit 4) adding the same `src/b.txt`, as a squash merge of
/// the first PR would, fetched. No `feature/phase-1-pr` exists: the merged
/// PR's branch was deleted.
fn phase_after_squash_merge(fixture: &mut Fixture) -> Result<(), String> {
    phase_with_b_and_c(fixture)?;
    advance_and_fetch(fixture, &[B_FILE], b"feat: add b (#1)\n")
}

/// HARN-06 squash-merged PRs, PRCUT-01 and PRCUT-05: a re-cut after the
/// first commit `feat(1): add b` landed on `develop` as the squash commit
/// `feat: add b (#1)` replays the rest onto the fetched base, and a commit
/// whose change has already landed is not a left-out commit, so wsx cuts
/// `feature/phase-1-pr` at one new commit `feat(1): add c` whose parent is
/// `feat: add b (#1)`. The counterpart control is the same branch before the
/// squash lands, and wsx replays both commits.
///
/// The subject keeps a later commit on the branch on purpose: a re-cut where
/// every commit has landed (RESEARCH assumption A7; devflow ends it with "PR
/// branch is empty", exit 1) has no requirement fixing wsx's outcome, while
/// PRCUT-05 fixes this one.
///
/// `fixed:` for the PR branch's upstream alone (`tracking`, PRCUT-06), by
/// observation, subject and counterpart: devflow's cut cherry-picks
/// `feat(1): add b` to an empty change and counts it excluded, then replays
/// `feat(1): add c`, as expected.
fn recut_after_squash_merge() -> Scenario {
    let feat_c = commit(
        b"feat(1): add c\n",
        3,
        b"feat: add b (#1)",
        &seed_plus(&[B_FILE, C_FILE]),
    );
    let feat_b = commit(
        b"feat(1): add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let feat_c_on_b = commit(
        b"feat(1): add c\n",
        3,
        b"feat(1): add b",
        &seed_plus(&[B_FILE, C_FILE]),
    );
    Scenario::new(
        "recut_after_squash_merge",
        phase_upstream_fixed(
            phase_cut(phase_after_squash_merge),
            cut_outcome(
                0,
                &["refs/heads/feature/phase-1"],
                "refs/heads/feature/phase-1-pr",
                feat_c.clone(),
                vec![feat_c],
            ),
        )
        .rust_refs(phase_cut_record(
            "origin",
            &[
                "applied {id}",
                "pick {ref:refs/heads/feature/phase-1} {ref:refs/heads/feature/phase-1-pr}",
            ],
        )),
    )
    .control(
        Role::Counterpart,
        phase_upstream_fixed(
            phase_cut(phase_with_b_and_c),
            cut_outcome(
                0,
                &["refs/heads/feature/phase-1"],
                "refs/heads/feature/phase-1-pr",
                feat_c_on_b.clone(),
                vec![feat_b, feat_c_on_b],
            ),
        )
        .rust_refs(phase_cut_record(
            "origin",
            &[
                "pick {id} {id}",
                "pick {ref:refs/heads/feature/phase-1} {ref:refs/heads/feature/phase-1-pr}",
            ],
        )),
    )
    .harn06(CaseKind::SquashMerged)
}

// --------------------------------------------------------- no-GSD repo

/// A cut with no scope from `feature/topic` to `feature/topic-pr`, in a
/// no-GSD fixture built by `steps`.
fn no_gsd_topic_cut(steps: FixtureFn) -> Case {
    no_gsd_topic_cut_in(no_gsd_cut_config(), steps)
}

/// `no_gsd_topic_cut` under `config`.
fn no_gsd_topic_cut_in(config: RepoConfig, steps: FixtureFn) -> Case {
    Case::new(
        config,
        steps,
        Action::Cut {
            checkout: TOPIC_CHECKOUT.to_owned(),
            scope: None,
            allow_dirty: false,
            force: false,
            allow_incomplete: None,
            pr_branch: Some("feature/topic-pr".to_owned()),
        },
    )
}

/// Fixture steps: a worktree at `work/.worktrees/topic` on a new branch
/// `feature/topic` from `develop`, not from the workspace branch, with one
/// commit `feat: add b` (fixture commit 2, `src/b.txt`).
fn topic_from_develop(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feature/topic",
            ".worktrees/topic",
            "develop",
        ],
    )?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")
}

const DIRTY_SOURCE_STDERR: &[u8] = b"wsx cut: source has tracked changes: src/a.txt. \
    Use --allow-dirty to cut the committed state.\n";

/// Fixture steps: `topic_from_develop`, then the tracked `src/a.txt` changed
/// in the source checkout and left uncommitted.
fn topic_from_develop_dirty(fixture: &mut Fixture) -> Result<(), String> {
    topic_from_develop(fixture)?;
    fixture.write(TOPIC_CHECKOUT, b"src/a.txt", b"uncommitted\n")
}

fn topic_cut_record() -> Vec<RefExpect> {
    topic_cut_record_with(&[
        "pick {ref:refs/heads/feature/topic} {ref:refs/heads/feature/topic-pr}",
    ])
}

fn topic_cut_record_with(entries: &[&str]) -> Vec<RefExpect> {
    vec![RefExpect {
        name: "refs/wsx/cut/feature/topic-pr".to_owned(),
        tip: Tip::Blob(
            [
                "wsx-cut 1",
                "source feature/topic",
                "source-tip {ref:refs/heads/feature/topic}",
                "pr-tip {ref:refs/heads/feature/topic-pr}",
                "base {ref:refs/remotes/origin/develop}",
            ]
            .into_iter()
            .chain(entries.iter().copied())
            .map(str::to_owned)
            .collect(),
        ),
    }]
}

fn topic_with_stale_nested_record(fixture: &mut Fixture) -> Result<(), String> {
    topic_from_develop(fixture)?;
    write_cut_record(
        fixture,
        "refs/wsx/cut/feature/topic-pr/old",
        b"old cut record\n",
    )?;
    Ok(())
}

fn stale_nested_record() -> Scenario {
    let replayed = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    Scenario::new(
        "stale_nested_record",
        no_gsd_topic_cut(topic_with_stale_nested_record)
            .oracle(OracleSide::NotImplemented {
                why: "the oracle does not write cut records",
            })
            .expect(cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                replayed.clone(),
                vec![replayed],
            ))
            .rust_refs(topic_cut_record())
            .rust_stdout(b"wsx cut: removed stale cut record refs/wsx/cut/feature/topic-pr/old\n"),
    )
}

/// HARN-06 no-GSD repo, PRCUT-01 and IF-02: the cut reads no GSD, devflow or
/// agent file, so in a repository with none of them wsx cuts
/// `feature/topic-pr` at one new commit `feat: add b` on `origin/develop`.
/// The source branch comes from `develop`, so the subject involves no
/// personal path at all (`no_gsd_custom_personal_path` covers stripping one).
///
/// The counterpart control flips one variable, the source checkout's tree:
/// an uncommitted change to the tracked `src/a.txt` refuses the cut (PRCUT-06),
/// with refs and commits unchanged and the modified file left as it was.
///
/// `fixed:` for the PR branch's upstream alone (`tracking`, PRCUT-06), by
/// observation: devflow's cut reads `.workspace-divergence` with `git show
/// ... 2>/dev/null` and skips it when absent, then replays `feat: add b`.
/// The counterpart is Parity: its `diff-index` check refuses the dirty tree
/// before it fetches.
fn no_gsd_repo() -> Scenario {
    let replayed = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let expected = cut_outcome(
        0,
        &["refs/heads/feature/topic"],
        "refs/heads/feature/topic-pr",
        replayed.clone(),
        vec![replayed],
    );
    let devflow = Case::new(
        cut_config(),
        topic_from_develop,
        Action::Cut {
            checkout: TOPIC_CHECKOUT.to_owned(),
            scope: None,
            allow_dirty: false,
            force: false,
            allow_incomplete: None,
            pr_branch: Some("feature/topic-pr".to_owned()),
        },
    );
    Scenario::new(
        "no_gsd_repo",
        topic_upstream_fixed(
            no_gsd_topic_cut(topic_from_develop).rust_refs(topic_cut_record()),
            expected.clone(),
        ),
    )
    .control(
        Role::Counterpart,
        no_gsd_topic_cut(topic_from_develop_dirty)
            .expect(refusal())
            .oracle_stderr(
                b"error: working tree has uncommitted changes. Commit or stash them before \
                  cutting a PR branch.\n",
            )
            .rust_stderr(DIRTY_SOURCE_STDERR),
    )
    .control(
        Role::Clean,
        topic_upstream_fixed(devflow.rust_refs(topic_cut_record()), expected),
    )
    .harn06(CaseKind::NoGsd)
}

/// The same dirty source proceeds only when the cut carries the override.
fn dirty_source_allowed() -> Scenario {
    let dirty_cut = |allow_dirty| {
        Case::new(
            no_gsd_cut_config(),
            topic_from_develop_dirty,
            Action::Cut {
                checkout: TOPIC_CHECKOUT.to_owned(),
                scope: None,
                allow_dirty,
                force: false,
                allow_incomplete: None,
                pr_branch: Some("feature/topic-pr".to_owned()),
            },
        )
        .oracle(OracleSide::NotImplemented {
            why: "the oracle cannot cut from a dirty source worktree",
        })
    };
    let replayed = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    Scenario::new(
        "dirty_source_allowed",
        dirty_cut(true)
            .rust_refs(topic_cut_record())
            .expect(cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                replayed.clone(),
                vec![replayed],
            )),
    )
    .control(
        Role::Counterpart,
        dirty_cut(false)
            .expect(refusal())
            .rust_stderr(DIRTY_SOURCE_STDERR),
    )
}

/// Why no case of `no_gsd_custom_personal_path` has an oracle side.
const NO_ORACLE_CUSTOM_PATH: &str = "devflow's cut strips only its own built-in list and the \
     only entries of .workspace-divergence, not a personal path declared in .wsx.conf";

/// A no-GSD topic cut with no oracle side.
fn rust_only_no_gsd_cut(steps: FixtureFn) -> Case {
    no_gsd_topic_cut(steps).oracle(OracleSide::NotImplemented {
        why: NO_ORACLE_CUSTOM_PATH,
    })
}

/// `notes/x.md`, under the no-GSD preset's declared personal path `notes`.
const NOTE_FILE: File = (b"notes/x.md", b"note\n");

/// `scratch/y.md`, a path the no-GSD manifest does not declare personal.
const SCRATCH_FILE: File = (b"scratch/y.md", b"scratch\n");

/// Fixture steps: `feature/topic` from `workspace/dev` with `feat: add b`
/// (fixture commit 2), then `docs: notes` (commit 3) adding `notes/x.md`.
fn topic_with_declared_note(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")?;
    commit_files(fixture, TOPIC_CHECKOUT, &[NOTE_FILE], b"docs: notes\n")
}

/// Fixture steps: `feature/topic` from `workspace/dev` with `feat: add b`
/// (fixture commit 2), then `feat: add scratch` (commit 3) adding the
/// undeclared `scratch/y.md`.
fn topic_with_undeclared_scratch(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")?;
    commit_files(
        fixture,
        TOPIC_CHECKOUT,
        &[SCRATCH_FILE],
        b"feat: add scratch\n",
    )
}

/// HARN-06 no-GSD repo with a custom personal path, PRCUT-02, CONF-02 and
/// IF-02. Rust-only: devflow's cut has no custom personal path. The personal
/// paths are the manifest's list, so `docs: notes`, which touches only the
/// declared `notes/x.md`, is dropped and wsx cuts `feature/topic-pr` with
/// `feat: add b` only.
///
/// The counterpart control's second commit adds `scratch/y.md`, which no
/// entry declares personal, instead, and wsx replays both commits; its
/// manifest declares `shared scratch`, so Gate B lets the path publish
/// (D-13). In both, the PR branch has no upstream (PRCUT-06).
fn no_gsd_custom_personal_path() -> Scenario {
    let feat_b = commit(
        b"feat: add b\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[B_FILE]),
    );
    let feat_scratch = commit(
        b"feat: add scratch\n",
        3,
        b"feat: add b",
        &seed_plus(&[B_FILE, SCRATCH_FILE]),
    );
    Scenario::new(
        "no_gsd_custom_personal_path",
        rust_only_no_gsd_cut(topic_with_declared_note)
            .rust_refs(topic_cut_record_with(&[
                "pick {id} {ref:refs/heads/feature/topic-pr}",
                "drop {ref:refs/heads/feature/topic}",
            ]))
            .expect(cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                feat_b.clone(),
                vec![feat_b.clone()],
            )),
    )
    .control(
        Role::Counterpart,
        no_gsd_topic_cut_in(
            no_gsd_cut_config().with_manifest_entry(ManifestKind::Shared, b"scratch"),
            topic_with_undeclared_scratch,
        )
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_CUSTOM_PATH,
        })
        .rust_refs(topic_cut_record_with(&[
            "pick {id} {id}",
            "pick {ref:refs/heads/feature/topic} {ref:refs/heads/feature/topic-pr}",
        ]))
        .expect(cut_outcome(
            0,
            &["refs/heads/feature/topic"],
            "refs/heads/feature/topic-pr",
            feat_scratch.clone(),
            vec![feat_b, feat_scratch],
        )),
    )
    .harn06(CaseKind::NoGsd)
}

const PERSONAL_NOTE: File = (b".planning/notes.md", b"personal note\n");
const SHARED_NOTE: File = (b"docs/notes.md", PERSONAL_NOTE.1);

fn topic_renames_a_personal_note(fixture: &mut Fixture) -> Result<(), String> {
    advance_and_fetch(fixture, &[PERSONAL_NOTE], b"docs: add the base note\n")?;
    commit_files(
        fixture,
        WORK,
        &[PERSONAL_NOTE],
        b"docs: add the workspace note\n",
    )?;
    topic_worktree(fixture)?;
    // The fixture writer creates the destination directory before the move.
    fixture.write(TOPIC_CHECKOUT, SHARED_NOTE.0, b"")?;
    fixture.remove(TOPIC_CHECKOUT, SHARED_NOTE.0)?;
    fixture.git_ok(
        TOPIC_CHECKOUT,
        ["mv", "--", ".planning/notes.md", "docs/notes.md"],
    )?;
    fixture.commit(TOPIC_CHECKOUT, b"docs: move notes\n")
}

fn personal_rename_refuses() -> Scenario {
    let leaked = commit(
        b"docs: move notes\n",
        4,
        b"docs: add the base note",
        &seed_plus(&[SHARED_NOTE]),
    );
    let recorded = tracked(
        cut_outcome(
            0,
            &["refs/heads/feature/topic"],
            "refs/heads/feature/topic-pr",
            leaked.clone(),
            vec![leaked],
        ),
        "refs/heads/feature/topic-pr",
        "origin",
    );
    Scenario::new(
        "personal_rename_refuses",
        fixed(
            topic_cut(topic_renames_a_personal_note),
            refusal(),
            recorded,
            "the oracle replays the personal note under its shared name and tracks origin/develop",
        )
        .rust_stderr(
            b"rename from personal path .planning/notes.md to shared path docs/notes.md\n",
        ),
    )
}

const MODIFIED_README: File = (b"README.md", b"# Fixture, updated\n");
const UPDATE_README: &[u8] = b"docs: update readme\n";

fn topic_changes_modified_readme(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[MODIFIED_README], UPDATE_README)
}

fn modified_path_listed() -> Scenario {
    let case = Case {
        config: cut_config().with_manifest_entry(ManifestKind::Modified, b"README.md"),
        ..topic_cut(topic_changes_modified_readme)
    };
    let replayed = commit(
        UPDATE_README,
        2,
        b"chore: initial commit",
        &[MODIFIED_README, SEED_FILES[1]],
    );
    Scenario::new(
        "modified_path_listed",
        topic_upstream_fixed(
            case,
            cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                replayed.clone(),
                vec![replayed],
            ),
        )
        .rust_refs(topic_cut_record()),
    )
}

fn topic_with_rewriting_hook(fixture: &mut Fixture) -> Result<(), String> {
    topic_from_develop(fixture)?;
    install_cut_hook(fixture, "prepare-commit-msg", REWRITE_MESSAGE)
}

fn hook_rewrites_message() -> Scenario {
    let outcome = |message: &[u8]| {
        let replayed = commit(message, 2, b"chore: initial commit", &seed_plus(&[B_FILE]));
        cut_outcome(
            0,
            &["refs/heads/feature/topic"],
            "refs/heads/feature/topic-pr",
            replayed.clone(),
            vec![replayed],
        )
    };
    let expected = outcome(b"feat: add b\n");
    let recorded = tracked(
        outcome(b"feat: add b\n\nREWRITTEN BY HOOK\n"),
        "refs/heads/feature/topic-pr",
        "origin",
    );
    Scenario::new(
        "hook_rewrites_message",
        fixed(
            no_gsd_topic_cut(topic_with_rewriting_hook).rust_refs(topic_cut_record()),
            expected,
            recorded,
            "the oracle runs the rewriting hook and sets feature/topic-pr to track origin/develop",
        ),
    )
}

const DRIVER_ATTR: File = (b".gitattributes", b"src/a.txt merge=keep-incoming\n");
const DRIVER_SOURCE: File = (b"src/a.txt", b"driver result\n");
const DRIVER_BASE: File = (b"src/a.txt", b"integration edit\n");
const DRIVER_MESSAGE: &[u8] = b"feat: change a\n";
const DRIVER_BASE_MESSAGE: &[u8] = b"feat: set merge attribute upstream\n";

pub(crate) fn merge_driver_conflict(
    fixture: &mut Fixture,
    checkout: &str,
    configure_driver: bool,
) -> Result<(), String> {
    commit_files(fixture, checkout, &[DRIVER_SOURCE], DRIVER_MESSAGE)?;
    advance_and_fetch(fixture, &[DRIVER_BASE, DRIVER_ATTR], DRIVER_BASE_MESSAGE)?;
    if configure_driver {
        fixture.git_ok(
            WORK,
            [
                "config",
                "merge.keep-incoming.driver",
                "cp -- \"%B\" \"%A\"",
            ],
        )?;
    }
    Ok(())
}

fn with_merge_driver(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    merge_driver_conflict(fixture, TOPIC_CHECKOUT, true)
}

fn without_merge_driver(fixture: &mut Fixture) -> Result<(), String> {
    topic_worktree(fixture)?;
    merge_driver_conflict(fixture, TOPIC_CHECKOUT, false)
}

fn merge_driver_resolves() -> Scenario {
    let replayed = commit(
        DRIVER_MESSAGE,
        2,
        DRIVER_BASE_MESSAGE.trim_ascii_end(),
        &[SEED_FILES[0], DRIVER_SOURCE, DRIVER_ATTR],
    );
    Scenario::new(
        "merge_driver_resolves",
        topic_upstream_fixed(
            topic_cut(with_merge_driver),
            cut_outcome(
                0,
                &["refs/heads/feature/topic"],
                "refs/heads/feature/topic-pr",
                replayed.clone(),
                vec![replayed],
            ),
        )
        .rust_refs(topic_cut_record()),
    )
    .control(
        Role::Counterpart,
        fixed(
            topic_cut(without_merge_driver),
            refusal(),
            tracked(
                cut_outcome(
                    1,
                    &["refs/heads/feature/topic"],
                    "refs/heads/feature/topic-pr",
                    commit(
                        DRIVER_BASE_MESSAGE,
                        3,
                        b"chore: initial commit",
                        &[SEED_FILES[0], DRIVER_BASE, DRIVER_ATTR],
                    ),
                    vec![],
                ),
                "refs/heads/feature/topic-pr",
                "origin",
            ),
            "the oracle refuses but leaves the PR branch at the fetched base with upstream tracking",
        )
        .oracle_stderr(UNRESOLVED_CONFLICT)
        .rust_stderr(
            b"wsx cut: cannot replay 44aec140c9935676bd10906a8a4451fdbf79a0c9 feat: change a: \
              unresolved conflict in src/a.txt\ngit said:\n\x20\x20error: could not apply 44aec14",
        ),
    )
}

/// `tools/x.sh`, a workspace addition outside `src`.
const TOOLS_FILE: File = (b"tools/x.sh", b"tools\n");

/// Fixture steps: `origin/develop` gains `feat: add d` (fixture commit 2),
/// not fetched; `workspace/dev` gains `chore: add tools` (commit 3) adding
/// `tools/x.sh` in `work`; then `feature/topic` from `workspace/dev` with
/// `feat: add b` (commit 4).
fn workspace_adds_tools_before_topic(fixture: &mut Fixture) -> Result<(), String> {
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        commit_files(fixture, clone, &DEVELOP_D, b"feat: add d\n")
    })?;
    commit_files(fixture, WORK, &[TOOLS_FILE], b"chore: add tools\n")?;
    topic_worktree(fixture)?;
    commit_files(fixture, TOPIC_CHECKOUT, &[B_FILE], b"feat: add b\n")
}

/// What wsx prints when the workspace branch adds `tools/x.sh`, which no
/// manifest entry classifies.
const UNCLASSIFIED_TOOLS_STDERR: &[u8] =
    b"wsx cut: the workspace branch adds paths no .wsx.conf entry classifies: tools/x.sh; \
      declare each as only <path> to keep it personal or shared <path> to publish it\n";

/// PRCUT-09 Gate A (D-12, D-11): the workspace branch adds `tools/x.sh` over
/// the local integration ref, and the manifest declares only `shared src`,
/// so nothing classifies it. wsx refuses before the leftover sweep and the
/// fetch: exit 1 with every ref unchanged, `refs/remotes/origin/develop`
/// included, although `origin/develop` has advanced on the remote, so no
/// fetch ran.
///
/// The counterpart control declares `shared tools` too, the one variable
/// flipped: Gate A passes, the cut fetches `feat: add d` and publishes
/// `feature/topic-pr` with `feat: add b` replayed onto it.
///
/// `fixed:` by observation: devflow's cut has no divergence gate, so it
/// fetches and cuts as the control does, with `feature/topic-pr` tracking
/// `origin/develop` (`tracking`). The control is `fixed:` for that upstream
/// alone.
fn undeclared_workspace_path_refuses_first() -> Scenario {
    let fetched = commit(
        b"feat: add d\n",
        2,
        b"chore: initial commit",
        &seed_plus(&[D_FILE]),
    );
    let replayed = commit(
        b"feat: add b\n",
        4,
        b"feat: add d",
        &seed_plus(&[D_FILE, B_FILE]),
    );
    let mut cut = cut_outcome(
        0,
        &["refs/heads/feature/topic"],
        "refs/heads/feature/topic-pr",
        replayed.clone(),
        vec![fetched.clone(), replayed],
    );
    let RefsExpect::Exactly { refs, .. } = &mut cut.refs else {
        panic!("cut_outcome lists its refs");
    };
    refs.iter_mut()
        .find(|entry| entry.name == "refs/remotes/origin/develop")
        .expect("the preset holds origin/develop")
        .tip = Tip::Commit(fetched);
    let recorded = tracked(cut.clone(), "refs/heads/feature/topic-pr", "origin");
    Scenario::new(
        "undeclared_workspace_path_refuses_first",
        fixed(
            topic_cut_in(cut_config(), workspace_adds_tools_before_topic),
            refusal(),
            recorded,
            "devflow's cut has no divergence gate: it fetches and cuts the topic",
        )
        .rust_stderr(UNCLASSIFIED_TOOLS_STDERR),
    )
    .control(
        Role::Counterpart,
        topic_upstream_fixed(
            topic_cut_in(
                cut_config().with_manifest_entry(ManifestKind::Shared, b"tools"),
                workspace_adds_tools_before_topic,
            )
            .rust_refs(topic_cut_record()),
            cut,
        ),
    )
}

scenarios! {
    self_test: oracle, rust_enabled;
    default_name_keeps_hyphens: oracle, rust_enabled;
    quoted_personal_names: oracle, rust_enabled;
    topic_merge_dropped: oracle, rust_enabled;
    integration_merged_into_feature: oracle, rust_enabled;
    unscoped_after_update: oracle, rust_enabled;
    merge_resolution_adds_personal_file: oracle, rust_enabled;
    existing_pr_branch_with_extra_commits: oracle, rust_enabled;
    recut_replaces_the_recorded_result: rust_only, rust_enabled;
    force_keeps_discarded_commits: rust_only, rust_enabled;
    conflict_leaves_partial_pr_branch: oracle, rust_enabled;
    scoped_and_unscoped_commits: oracle, rust_enabled;
    allow_incomplete_prints_the_reason: rust_only, rust_enabled;
    fork_layout: oracle, rust_enabled;
    recut_after_squash_merge: oracle, rust_enabled;
    no_gsd_repo: oracle, rust_enabled;
    stale_nested_record: rust_only, rust_enabled;
    dirty_source_allowed: rust_only, rust_enabled;
    no_gsd_custom_personal_path: rust_only, rust_enabled;
    merge_resolution_only_personal_file: oracle, rust_enabled;
    personal_rename_refuses: oracle, rust_enabled;
    modified_path_listed: oracle, rust_enabled;
    hook_rewrites_message: oracle, rust_enabled;
    merge_driver_resolves: oracle, rust_enabled;
    undeclared_workspace_path_refuses_first: oracle, rust_enabled;
}
