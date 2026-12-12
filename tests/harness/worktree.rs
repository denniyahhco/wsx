//! Phase-worktree scenarios (plans 02-07 and 02-12).
//!
//! Each scenario creates or removes a phase worktree in a fixture repository
//! and states the refs, commits and files that must result; the oracle side
//! runs devflow's phase-worktree script, the Rust side `wsx`.
//!
//! Isolation: every scenario builds its fixture in its own
//! `harness-worktree-<name>-` tree under `CARGO_TARGET_TMPDIR`, in the
//! hermetic environment.

use crate::action::Action;
use crate::fixture::{ACTION_TIME, Fixture, Ident, RepoConfig, T0, TICK, WORK};
use crate::outcome::{
    CheckoutExpect, CommitExpect, FileExpect, FilesExpect, Outcome, RefExpect, RefsExpect, Tip,
};
use crate::scenario::{Case, CaseKind, Class, FixtureFn, OracleSide, Role, Scenario};
use crate::sync::{
    B_FILE, File, NO_GSD_FILES, SEED_FILES, WORKSPACE_FILES, WORKSPACE_REF, advance_develop,
    advance_upstream, date, fixture_commit, no_change, record_at, sync_merge, synced, synced_files,
    tree, work_on_workspace,
};

/// The new phase worktree, as wsx names it: after the branch (CONF-06).
const WSX_CHECKOUT: &str = "work/.worktrees/feature/phase-1";

/// The new phase worktree, as the oracle names it: after the phase number.
const ORACLE_CHECKOUT: &str = "work/.worktrees/phase-1";

/// The oracle's defect in every case where it creates a phase worktree.
const DIRECTORY_DEFECT: &str = "the oracle names the worktree directory after the phase number \
                                (.worktrees/phase-1), not after the branch as given \
                                (.worktrees/feature/phase-1)";

/// A new worktree for `feature/phase-1` from `work` after `origin/develop`
/// advanced. The expectation comes from WTREE-01 (sync the workspace first,
/// then create the branch and its worktree from the workspace branch) and
/// CONF-06 (the worktree lives under `.worktrees/`, named after the branch).
/// The sync is the one `sync::self_test` expects, so a run that skips it fails
/// on the missing merge commit, not only on the worktree.
///
/// `fixed:` by observation: the oracle syncs and creates the same branch at
/// the same commit, but puts the worktree at `.worktrees/phase-1`, after the
/// phase number it derives, where wsx puts it at `.worktrees/feature/phase-1`,
/// after the branch it is given. The record is the oracle run's observed
/// outcome, which differs from the expectation only in that directory.
///
/// The Rust side is enabled. It also expects sync's record and the new
/// branch's record (D-21), a Rust-only expectation: the oracle writes
/// neither.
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
    let files_in = |checkout: &str| -> Vec<FileExpect> {
        all_files
            .iter()
            .map(|(path, content)| FileExpect::plain(checkout, path, content))
            .collect()
    };
    let outcome = |new_checkout: &str| Outcome {
        exit: 0,
        refs: RefsExpect::exactly(vec![
            tip("refs/heads/develop", Tip::Commit(feat_b.clone())),
            tip("refs/heads/feature/phase-1", Tip::Commit(merge.clone())),
            tip("refs/heads/workspace/dev", Tip::Commit(merge.clone())),
            tip("refs/remotes/origin/HEAD", Tip::Unchanged),
            tip("refs/remotes/origin/develop", Tip::Commit(feat_b.clone())),
            tip("refs/remotes/origin/workspace/dev", Tip::Unchanged),
        ]),
        new_commits: vec![feat_b.clone(), merge.clone()],
        files: FilesExpect::Exactly {
            files: files_in(WORK)
                .into_iter()
                .chain(files_in(new_checkout))
                .collect(),
            checkouts: vec![
                CheckoutExpect::on(WORK, WORKSPACE_REF),
                CheckoutExpect::on(new_checkout, PHASE_REF),
            ],
        },
    };
    Scenario::new(
        "self_test",
        Case::new(
            RepoConfig::devflow(),
            advance_develop,
            Action::NewWorktree {
                checkout: WORK.to_owned(),
                branch: "feature/phase-1".to_owned(),
                no_sync: false,
            },
        )
        .expect(outcome(WSX_CHECKOUT))
        .rust_refs(new_records("origin"))
        .class(Class::Fixed {
            defect: DIRECTORY_DEFECT,
        })
        .oracle(OracleSide::Recorded(outcome(ORACLE_CHECKOUT))),
    )
}

// ------------------------------------------------------- HARN-06 cases

/// The branch every new-worktree scenario creates or re-runs.
const PHASE_BRANCH: &str = "feature/phase-1";

/// The ref of `PHASE_BRANCH`.
const PHASE_REF: &str = "refs/heads/feature/phase-1";

/// The ref recording that wsx made `PHASE_BRANCH` (D-04).
const PHASE_RECORD_REF: &str = "refs/wsx/new/feature/phase-1";

/// The records wsx writes and the oracle does not (D-21): sync's record at
/// `<remote>/develop`, and `PHASE_RECORD_REF` at the commit the new branch was
/// made from, which a run that adds no commits leaves at the branch's tip.
fn new_records(remote: &str) -> Vec<RefExpect> {
    let mut refs = record_at(remote);
    refs.push(phase_record());
    refs
}

/// `PHASE_RECORD_REF` at the commit the new branch was made from, which a
/// run that adds no commits leaves at the branch's tip: the one record a
/// `--no-sync` run writes.
fn phase_record() -> RefExpect {
    RefExpect {
        name: PHASE_RECORD_REF.to_owned(),
        tip: Tip::SameAs(PHASE_REF.to_owned()),
    }
}

/// The file `feat(1): work` adds on `feature/phase-1`.
const OWN_FILE: File = (b"src/w.txt", b"work\n");

/// `feature/topic`'s worktree in the removal scenario, named after the
/// branch as wsx names it (CONF-06).
const TOPIC_CHECKOUT: &str = "work/.worktrees/feature/topic";

/// A new worktree for `feature/phase-1` from `work`.
fn new_phase_worktree(config: RepoConfig, fixture: FixtureFn, no_sync: bool) -> Case {
    Case::new(
        config,
        fixture,
        Action::NewWorktree {
            checkout: WORK.to_owned(),
            branch: PHASE_BRANCH.to_owned(),
            no_sync,
        },
    )
}

/// `files` as plain files in `checkout`.
fn plain_files(checkout: &str, files: &[File]) -> Vec<FileExpect> {
    files
        .iter()
        .map(|(path, content)| FileExpect::plain(checkout, path, content))
        .collect()
}

/// `outcome` plus `PHASE_REF` at `tip`, and `checkout` on it holding `files`.
/// `outcome` must state its refs and files exactly.
fn with_phase_branch(mut outcome: Outcome, tip: Tip, checkout: &str, files: &[File]) -> Outcome {
    match (&mut outcome.refs, &mut outcome.files) {
        (
            RefsExpect::Exactly { refs, .. },
            FilesExpect::Exactly {
                files: list,
                checkouts,
            },
        ) => {
            refs.push(RefExpect {
                name: PHASE_REF.to_owned(),
                tip,
            });
            list.extend(plain_files(checkout, files));
            checkouts.push(CheckoutExpect::on(checkout, PHASE_REF));
        }
        _ => panic!("with_phase_branch extends an outcome with exact refs and files only"),
    }
    outcome
}

/// `feat: add b`, made on the integration branch at fixture commit `tick`.
fn feat_b_at(tick: i64) -> CommitExpect {
    fixture_commit(
        b"feat: add b\n",
        tick,
        b"chore: initial commit",
        &[SEED_FILES[0], SEED_FILES[1], B_FILE],
    )
}

/// The outcome of a new worktree for `feature/phase-1` after the sync merged
/// `feat: add b` (fixture commit 2) from `remote`'s `develop`: the branch at
/// the sync merge and its checkout `checkout` holding the merge's files.
fn synced_new_worktree(remote: &str, workspace_files: &[File], checkout: &str) -> Outcome {
    let ours = b"chore(ws): add workspace files";
    let feat_b = feat_b_at(2);
    let merge = sync_merge(ours, &feat_b, workspace_files);
    with_phase_branch(
        synced(remote, feat_b, ours, workspace_files, &[]),
        Tip::Commit(merge),
        checkout,
        &synced_files(workspace_files),
    )
}

/// Fixture step: a worktree at `work/.worktrees/phase-1`, where devflow puts
/// it, on a new branch `feature/phase-1` from `workspace/dev`.
fn phase_worktree(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            "-b",
            PHASE_BRANCH,
            ".worktrees/phase-1",
            "workspace/dev",
        ],
    )?;
    Ok(())
}

/// Fixture steps: `phase_worktree`, then `origin/develop` gains
/// `feat: add b` (fixture commit 2).
fn phase_worktree_then_advance(fixture: &mut Fixture) -> Result<(), String> {
    phase_worktree(fixture)?;
    advance_develop(fixture)
}

/// Fixture steps: `phase_worktree`, `feature/phase-1` commits
/// `feat(1): work` (fixture commit 2, adding `src/w.txt`), then
/// `origin/develop` gains `feat: add b` (fixture commit 3).
fn phase_work_then_advance(fixture: &mut Fixture) -> Result<(), String> {
    phase_worktree(fixture)?;
    fixture.write(ORACLE_CHECKOUT, OWN_FILE.0, OWN_FILE.1)?;
    fixture.commit(ORACLE_CHECKOUT, b"feat(1): work\n")?;
    advance_develop(fixture)
}

/// Re-running a new worktree for `feature/phase-1` when its worktree exists
/// and the branch has a commit of its own, after `origin/develop` advanced.
/// The expectation comes from WTREE-01 (sync the workspace first) and WTREE-03
/// (a re-run reports the existing worktree and exits 0; it fast-forwards only
/// a branch with no commits of its own, and never fails because work has
/// started): exit 0, `workspace/dev` at the sync merge, `feature/phase-1` and
/// its checkout untouched. The existing worktree sits at
/// `work/.worktrees/phase-1`, where devflow puts it, so both sides find it at
/// the same path.
///
/// `fixed:` by observation (RESEARCH W1): the oracle syncs, finds the
/// existing worktree and runs `merge --ff-only` there, which fails, so it
/// exits 1 with `not a fast-forward -- the branch has its own commits`. Its
/// refs, commits and files equal the expectation; only the exit code differs.
///
/// Counterpart: the same without `feat(1): work`. Both sides fast-forward
/// `feature/phase-1` to the sync merge and exit 0, Parity by observation.
///
/// Refs only wsx writes, on the Rust side of both (D-21): sync's record at
/// `origin/develop`, and `refs/wsx/new/feature/phase-1`. The fixture made the
/// worktree by hand, so the re-run writes the record: for the started branch
/// at the merge base of the branch and the workspace tip, the workspace tip
/// before the sync, which `origin/workspace/dev` still names; for the
/// counterpart, fast-forwarded with no commits of its own, at the workspace
/// tip it was fast-forwarded to (D-30).
fn rerun_with_own_commits() -> Scenario {
    let ours = b"chore(ws): add workspace files";
    let own_tree: Vec<File> = SEED_FILES
        .into_iter()
        .chain(WORKSPACE_FILES)
        .chain([OWN_FILE])
        .collect();
    let untouched = |exit| Outcome {
        exit,
        ..with_phase_branch(
            synced("origin", feat_b_at(3), ours, &WORKSPACE_FILES, &[]),
            Tip::Unchanged,
            ORACLE_CHECKOUT,
            &own_tree,
        )
    };
    let fast_forwarded = synced_new_worktree("origin", &WORKSPACE_FILES, ORACLE_CHECKOUT);
    let records = |record: &str| {
        let mut refs = record_at("origin");
        refs.push(RefExpect {
            name: PHASE_RECORD_REF.to_owned(),
            tip: Tip::SameAs(record.to_owned()),
        });
        refs
    };
    Scenario::new(
        "rerun_with_own_commits",
        new_phase_worktree(RepoConfig::devflow(), phase_work_then_advance, false)
            .expect(untouched(0))
            .rust_refs(records("refs/remotes/origin/workspace/dev"))
            .class(Class::Fixed {
                defect: "the oracle exits 1 when feature/phase-1 has a commit of its own",
            })
            .oracle(OracleSide::Recorded(untouched(1)))
            .oracle_stderr(b"not a fast-forward -- the branch has its own commits.\n"),
    )
    .control(
        Role::Counterpart,
        new_phase_worktree(RepoConfig::devflow(), phase_worktree_then_advance, false)
            .expect(fast_forwarded)
            .rust_refs(records("refs/heads/workspace/dev")),
    )
}

/// A new worktree for `feature/phase-1` in a repo with no GSD, devflow or
/// agent files, after `origin/develop` advanced. The expectation comes from
/// WTREE-01 (sync, then create the branch and its worktree from the workspace
/// branch, never reading ROADMAP.md), WTREE-02 (the workspace branch tracks
/// the personal path `notes`, so creation goes ahead) and IF-02: exit 0,
/// `feature/phase-1` at the sync merge, and its checkout at
/// `work/.worktrees/feature/phase-1` (CONF-06).
///
/// This scenario is IF-02's negative control: the oracle needs a
/// `### Phase 1:` heading in `.planning/ROADMAP.md` and cannot work in such a
/// repo, and wsx must.
///
/// `fixed:` by observation: the oracle exits 2 before it syncs or creates
/// anything. Its `grep` for the heading fails on the missing
/// `.planning/ROADMAP.md`, and so does the `grep` that lists the existing
/// headings for its error message, whose exit status 2 `pipefail` and
/// `set -e` turn into the script's.
///
/// Counterpart: the devflow layout, where the oracle does create the
/// worktree (the case `self_test` records), `fixed:` for the directory name.
///
/// The Rust side of both cases also expects sync's record and the new
/// branch's record (D-21).
fn no_gsd_repo() -> Scenario {
    Scenario::new(
        "no_gsd_repo",
        new_phase_worktree(RepoConfig::no_gsd(), advance_develop, false)
            .expect(synced_new_worktree("origin", &NO_GSD_FILES, WSX_CHECKOUT))
            .rust_refs(new_records("origin"))
            .class(Class::Fixed {
                defect: "the oracle exits 2 with no '### Phase 1:' heading in \
                         .planning/ROADMAP.md and creates nothing: no sync merge, no \
                         feature/phase-1, no worktree",
            })
            .oracle(OracleSide::Recorded(no_change(2)))
            .oracle_stderr(b"error: no '### Phase 1:' heading in .planning/ROADMAP.md.\n"),
    )
    .control(
        Role::Counterpart,
        new_phase_worktree(RepoConfig::devflow(), advance_develop, false)
            .expect(synced_new_worktree(
                "origin",
                &WORKSPACE_FILES,
                WSX_CHECKOUT,
            ))
            .class(Class::Fixed {
                defect: DIRECTORY_DEFECT,
            })
            .oracle(OracleSide::Recorded(synced_new_worktree(
                "origin",
                &WORKSPACE_FILES,
                ORACLE_CHECKOUT,
            )))
            .rust_refs(new_records("origin")),
    )
    .harn06(CaseKind::NoGsd)
}

/// A new worktree for `feature/phase-1` in a fork layout: the integration
/// branch comes from the base remote `upstream`, and the push remote `origin`
/// has no `develop`. The expectation comes from WTREE-01 (sync first, from
/// `<base-remote>/<integration>` per WSYNC-01) and CONF-04 (the base remote is
/// configured separately): exit 0, `workspace/dev` at the sync merge of
/// `upstream/develop`, `feature/phase-1` at the same commit, and its checkout
/// at `work/.worktrees/feature/phase-1`.
///
/// `fixed:` by observation: the oracle runs `sync-workspace.sh` with no
/// arguments, which fetches `develop` from its hard-coded `origin`. The push
/// remote has no `develop`, so the fetch fails (`fatal: couldn't find remote
/// ref develop`) and the oracle exits 128 before it creates anything.
///
/// Counterpart: the same with `--no-sync`. No fetch and no merge:
/// `feature/phase-1` at the `workspace/dev` tip and its checkout, every other
/// ref unchanged. `fixed:` by observation, for the directory name only.
///
/// The Rust side is enabled. It also expects, as a Rust-only expectation
/// (D-21): sync's record at `upstream/develop` and the new branch's record
/// in the subject, and only the new branch's record, no sync record, in the
/// `--no-sync` counterpart.
fn fork_layout() -> Scenario {
    let fork = || RepoConfig::devflow().with_remotes("upstream", "origin");
    let workspace_files: Vec<File> = SEED_FILES.into_iter().chain(WORKSPACE_FILES).collect();
    let workspace_tip = fixture_commit(
        b"chore(ws): add workspace files\n",
        1,
        b"chore: initial commit",
        &workspace_files,
    );
    let unchanged = [
        "refs/heads/develop",
        "refs/heads/workspace/dev",
        "refs/remotes/origin/workspace/dev",
        "refs/remotes/upstream/HEAD",
        "refs/remotes/upstream/develop",
    ];
    let not_synced = |checkout: &str| {
        with_phase_branch(
            Outcome {
                exit: 0,
                refs: RefsExpect::exactly(
                    unchanged
                        .iter()
                        .map(|name| RefExpect {
                            name: (*name).to_owned(),
                            tip: Tip::Unchanged,
                        })
                        .collect(),
                ),
                new_commits: Vec::new(),
                files: FilesExpect::Exactly {
                    files: plain_files(WORK, &workspace_files),
                    checkouts: work_on_workspace(),
                },
            },
            Tip::Commit(workspace_tip.clone()),
            checkout,
            &workspace_files,
        )
    };
    Scenario::new(
        "fork_layout",
        new_phase_worktree(fork(), advance_upstream, false)
            .expect(synced_new_worktree(
                "upstream",
                &WORKSPACE_FILES,
                WSX_CHECKOUT,
            ))
            .rust_refs(new_records("upstream"))
            .class(Class::Fixed {
                defect: "the oracle fetches develop from origin, not from the base remote \
                         upstream, exits 128 and creates nothing: no sync merge, no \
                         feature/phase-1, no worktree",
            })
            .oracle(OracleSide::Recorded(no_change(128)))
            .oracle_stderr(b"fatal: couldn't find remote ref develop\n"),
    )
    .control(
        Role::Counterpart,
        new_phase_worktree(fork(), advance_upstream, true)
            .expect(not_synced(WSX_CHECKOUT))
            .rust_refs(vec![phase_record()])
            .class(Class::Fixed {
                defect: DIRECTORY_DEFECT,
            })
            .oracle(OracleSide::Recorded(not_synced(ORACLE_CHECKOUT))),
    )
    .harn06(CaseKind::ForkLayout)
}

/// The record `wsx new` writes for `feature/topic`.
const TOPIC_RECORD: &str = "refs/wsx/new/feature/topic";

/// Fixture steps: a worktree at `work/.worktrees/feature/topic` on a new
/// branch `feature/topic` from `workspace/dev`, with its record
/// `refs/wsx/new/feature/topic` at `workspace/dev`'s tip as `wsx new` would
/// write it, commits `feat: add b` (fixture commit 2, adding `src/b.txt`),
/// and `workspace/dev` lands it with a `--no-ff` merge `chore: land
/// feature/topic` (fixture commit 3).
fn topic_landed(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        [
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feature/topic",
            ".worktrees/feature/topic",
            "workspace/dev",
        ],
    )?;
    fixture.git_ok(WORK, ["update-ref", TOPIC_RECORD, "workspace/dev"])?;
    fixture.write(TOPIC_CHECKOUT, B_FILE.0, B_FILE.1)?;
    fixture.commit(TOPIC_CHECKOUT, b"feat: add b\n")?;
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

/// Fixture steps: `topic_landed`, then `origin/develop` gains the PR's
/// squash commit `feat: add b (#1)` (fixture commit 4), adding the same
/// `src/b.txt`, and `work` fetches it.
fn topic_landed_then_squashed(fixture: &mut Fixture) -> Result<(), String> {
    topic_landed(fixture)?;
    fixture.advance_remote("origin", "develop", |fixture, clone| {
        fixture.write(clone, B_FILE.0, B_FILE.1)?;
        fixture.commit(clone, b"feat: add b (#1)\n")
    })?;
    fixture.git_ok(WORK, ["fetch", "--quiet", "origin"])?;
    Ok(())
}

/// Fixture steps: `topic_landed_then_squashed`, then `feature/topic`'s
/// record is deleted, so wsx did not make it as far as `rm` can tell.
fn topic_landed_unrecorded(fixture: &mut Fixture) -> Result<(), String> {
    topic_landed_then_squashed(fixture)?;
    fixture.git_ok(WORK, ["update-ref", "-d", TOPIC_RECORD])?;
    Ok(())
}

/// Why no case of `rm_after_squash_merge` has an oracle side.
const NO_ORACLE_RM: &str = "devflow has no command that removes a worktree";

/// Removing `feature/topic` and its worktree after its change landed on the
/// integration branch by squash merge. Rust-only: devflow has no remove
/// command. The expectation comes from WTREE-04: the branch is merged into
/// the workspace branch, and its only change, `src/b.txt`, is on
/// `origin/develop` by content (the squash commit), so `rm` removes the
/// worktree and the branch: exit 0, `refs/heads/feature/topic` gone, the
/// `work/.worktrees/feature/topic` checkout gone, every other ref unchanged.
///
/// Counterpart: `origin/develop` without the squash commit, so the change has
/// not landed; `rm` refuses with refs, commits and files unchanged.
///
/// The fixture writes the branch's record `refs/wsx/new/feature/topic`, as
/// `wsx new` would, because `rm` acts only on branches wsx made (D-14): the
/// removed outcome has the record gone, and the not-landed counterpart
/// keeps it. A second counterpart is the landed and squashed history
/// without the record: `rm` refuses it as unrecorded, changing nothing.
fn rm_after_squash_merge() -> Scenario {
    let remove = |fixture: FixtureFn| {
        Case::new(
            RepoConfig::devflow(),
            fixture,
            Action::RemoveWorktree {
                checkout: WORK.to_owned(),
                branch: "feature/topic".to_owned(),
                force: false,
            },
        )
        .oracle(OracleSide::NotImplemented { why: NO_ORACLE_RM })
    };
    let kept = [
        "refs/heads/develop",
        "refs/heads/workspace/dev",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/develop",
        "refs/remotes/origin/workspace/dev",
    ];
    let removed = Outcome {
        exit: 0,
        refs: RefsExpect::exactly(
            kept.iter()
                .map(|name| RefExpect {
                    name: (*name).to_owned(),
                    tip: Tip::Unchanged,
                })
                .collect(),
        ),
        new_commits: Vec::new(),
        files: FilesExpect::Exactly {
            files: plain_files(WORK, &synced_files(&WORKSPACE_FILES)),
            checkouts: work_on_workspace(),
        },
    };
    Scenario::new(
        "rm_after_squash_merge",
        remove(topic_landed_then_squashed).expect(removed),
    )
    .control(
        Role::Counterpart,
        remove(topic_landed)
            .expect(no_change(1))
            .rust_stderr(b"own changes to these paths are not on origin/develop"),
    )
    .control(
        Role::Counterpart,
        remove(topic_landed_unrecorded)
            .expect(no_change(1))
            .rust_stderr(b"has no record"),
    )
    .harn06(CaseKind::SquashMerged)
}

/// Why no update scenario records the oracle.
const NO_ORACLE_UPDATE: &str = "devflow has no command that merges the workspace branch into a \
                                branch";

/// Updating `feature/phase-1`, made by hand at the workspace tip with its
/// worktree, in a repo with no GSD, devflow or agent files. The expectation
/// comes from WTREE-03 and IF-02: the branch already contains the workspace
/// tip, so update moves nothing, exits 0 and says so on stdout ("already
/// contains"), reading no agent file. Rust-only: devflow has no update
/// command.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn update_no_gsd_repo() -> Scenario {
    let update = |config: RepoConfig| {
        Case::new(
            config,
            phase_worktree,
            Action::UpdateWorktree {
                checkout: WORK.to_owned(),
                branch: PHASE_BRANCH.to_owned(),
            },
        )
        .expect(no_change(0))
        .rust_stdout(b"already contains")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_UPDATE,
        })
    };
    Scenario::new("update_no_gsd_repo", update(RepoConfig::no_gsd()))
        .control(Role::Counterpart, update(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}

/// The file the workspace branch gains after `feature/phase-1` was made.
const WORKSPACE_LATER_FILE: File = (b"src/later.txt", b"later\n");

/// Fixture steps: `phase_worktree`, then `workspace/dev` commits
/// `feat: add later` in `work` (adding only `WORKSPACE_LATER_FILE`, so the
/// phase worktree inside `work` is not staged), leaving `feature/phase-1`
/// at an older workspace tip with no commit of its own.
fn phase_worktree_behind_the_workspace(fixture: &mut Fixture) -> Result<(), String> {
    phase_worktree(fixture)?;
    fixture.write(WORK, WORKSPACE_LATER_FILE.0, WORKSPACE_LATER_FILE.1)?;
    let path = String::from_utf8_lossy(WORKSPACE_LATER_FILE.0).into_owned();
    fixture.git_ok(WORK, ["add", "--", path.as_str()])?;
    fixture.git_tick(WORK, ["commit", "--quiet", "-m", "feat: add later"])?;
    Ok(())
}

/// Updating `feature/phase-1`, made by hand at an older workspace tip with
/// its worktree and no commit of its own, in a repo with no GSD, devflow or
/// agent files. The expectation comes from WTREE-03 and IF-02: a branch
/// with no commits of its own is fast-forwarded to the workspace tip, so
/// update exits 0, `feature/phase-1` holds what `workspace/dev` holds, its
/// checkout holds the workspace branch's files, every other ref is
/// unchanged, and stdout says "fast-forwarded", reading no agent file.
/// Rust-only: devflow has no update command.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn update_fast_forwards_in_a_no_gsd_repo() -> Scenario {
    let update = |config: RepoConfig, workspace_files: &[File]| {
        let files: Vec<File> = SEED_FILES
            .into_iter()
            .chain(workspace_files.iter().copied())
            .chain([WORKSPACE_LATER_FILE])
            .collect();
        let unchanged = [
            "refs/heads/develop",
            WORKSPACE_REF,
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
            "refs/remotes/origin/workspace/dev",
        ];
        let fast_forwarded = with_phase_branch(
            Outcome {
                exit: 0,
                refs: RefsExpect::exactly(
                    unchanged
                        .iter()
                        .map(|name| RefExpect {
                            name: (*name).to_owned(),
                            tip: Tip::Unchanged,
                        })
                        .collect(),
                ),
                new_commits: Vec::new(),
                files: FilesExpect::Exactly {
                    files: plain_files(WORK, &files),
                    checkouts: work_on_workspace(),
                },
            },
            Tip::SameAs(WORKSPACE_REF.to_owned()),
            ORACLE_CHECKOUT,
            &files,
        );
        Case::new(
            config,
            phase_worktree_behind_the_workspace,
            Action::UpdateWorktree {
                checkout: WORK.to_owned(),
                branch: PHASE_BRANCH.to_owned(),
            },
        )
        .expect(fast_forwarded)
        .rust_stdout(b"fast-forwarded")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_UPDATE,
        })
    };
    Scenario::new(
        "update_fast_forwards_in_a_no_gsd_repo",
        update(RepoConfig::no_gsd(), &NO_GSD_FILES),
    )
    .control(
        Role::Counterpart,
        update(RepoConfig::devflow(), &WORKSPACE_FILES),
    )
    .harn06(CaseKind::NoGsd)
}

/// Why no land scenario records the oracle.
const NO_ORACLE_LAND: &str = "devflow has no command that merges a branch into the workspace \
                              branch";

/// Fixture step: a branch `feature/phase-1` made with `git branch` from
/// `origin/develop`, without a worktree or a commit of its own.
fn integration_branch(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(
        WORK,
        ["branch", PHASE_BRANCH, "refs/remotes/origin/develop"],
    )?;
    Ok(())
}

/// Landing `feature/phase-1`, made by hand from `origin/develop`, in a repo
/// with no GSD, devflow or agent files. The expectation comes from WTREE-06
/// and IF-02: every merge base of the branch and the workspace tip is on
/// the integration branch, so land refuses it, moves nothing and exits 1,
/// reading no agent file. Rust-only: devflow has no land command.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn land_no_gsd_repo() -> Scenario {
    let land = |config: RepoConfig| {
        Case::new(
            config,
            integration_branch,
            Action::LandWorktree {
                checkout: WORK.to_owned(),
                branch: PHASE_BRANCH.to_owned(),
            },
        )
        .expect(no_change(1))
        .rust_stderr(b"that is not on origin/develop")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_LAND,
        })
    };
    Scenario::new("land_no_gsd_repo", land(RepoConfig::no_gsd()))
        .control(Role::Counterpart, land(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}

/// Removing `feature/phase-1`, made by hand from `origin/develop`, in a
/// repo with no GSD, devflow or agent files. The expectation comes from
/// WTREE-05 and IF-02: the branch has no `refs/wsx/new/` record, so rm
/// refuses it as unrecorded, removes nothing and exits 1, reading no agent
/// file. Rust-only: devflow has no remove command.
///
/// Counterpart: the same in the devflow layout, the same outcome.
fn rm_no_gsd_repo() -> Scenario {
    let remove = |config: RepoConfig| {
        Case::new(
            config,
            integration_branch,
            Action::RemoveWorktree {
                checkout: WORK.to_owned(),
                branch: PHASE_BRANCH.to_owned(),
                force: false,
            },
        )
        .expect(no_change(1))
        .rust_stderr(b"has no record")
        .oracle(OracleSide::NotImplemented { why: NO_ORACLE_RM })
    };
    Scenario::new("rm_no_gsd_repo", remove(RepoConfig::no_gsd()))
        .control(Role::Counterpart, remove(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}

scenarios! {
    self_test: oracle, rust_enabled;
    rerun_with_own_commits: oracle, rust_enabled;
    no_gsd_repo: oracle, rust_enabled;
    fork_layout: oracle, rust_enabled;
    rm_after_squash_merge: rust_only, rust_enabled;
    update_no_gsd_repo: rust_only, rust_enabled;
    update_fast_forwards_in_a_no_gsd_repo: rust_only, rust_enabled;
    land_no_gsd_repo: rust_only, rust_enabled;
    rm_no_gsd_repo: rust_only, rust_enabled;
}
