---
phase: 08-worktree-lifecycle
plan: 05
subsystem: worktree
tags: [rust, git, worktree, wsx-new, sync, fetch, d-25, d-05, harness]
status: complete

requires:
  - phase: 08-worktree-lifecycle
    provides: "08-03: recorded-set workspace inference; 08-04: wsx new, new_records, schema with sync outcome failed"
provides:
  - "sync::fetch_failed (pub(crate)): true only for the fetch child's GitFailed or GitTimedOut"
  - "wsx new: a failed sync fetch is a warning, sync {outcome: failed, kind, message}; every other sync error stops new"
  - "worktree::self_test and worktree::fork_layout run their Rust side with Rust-only record expectations"
  - "D-05 end to end (new_under_workspace_is_not_a_candidate and its record-deletion control) and the held-sync-lock case"
affects: [08-06 branch-name validation, 08-11 wsx rm record deletion]

actuals:
  tokens: 5100
  tasks: 3
  commits: 4
plan_head_before: 211f595a2b50718238788c4fa90a36e7a26d4528
plan_head_after: 072c498cc96eab2670df03f872cf18351349dd12

tech-stack:
  added: []
  patterns:
    - "A sync error is let through by a typed predicate on the error's argv, never by its exit class"

key-files:
  created: []
  modified:
    - src/git/merge.rs
    - src/git/mod.rs
    - src/sync/mod.rs
    - src/worktree/new.rs
    - src/worktree/report.rs
    - tests/harness/contract.rs
    - tests/harness/worktree.rs

key-decisions:
  - "fetch_failed skips leading argv words that begin with '-' (global options such as --no-replace-objects) and then requires every FETCH_ARGS word in order; a merge child's argv (--no-replace-objects merge ...) is therefore false"
  - "A failed fetch's human line is the error text prefixed 'wsx sync: ', then the warning 'wsx new: sync's fetch failed (<kind>), so <branch> starts from <workspace> as it stands'"

patterns-established:
  - "worktree::phase_record(): the one record a --no-sync wsx new writes, for rust_refs"

requirements-completed: [WTREE-01, WTREE-05]

duration: 10min
completed: 2026-12-08
---

# Phase 8 Plan 05: wsx new past a failed fetch Summary

**wsx new now goes on from the workspace tip when only sync's fetch failed (reported as sync `failed`, `git_failed`, with a warning), still stops on every other sync error, keeps its new branch out of workspace-branch inference, rides through a held sync lock, and the recorded phase-worktree scenarios run wsx new with its records.**

## Performance

- Started: about 2026-12-08T21:47Z (first commit 21:48Z)
- Completed: 2026-12-08T21:56Z
- Tasks: 3 (Task 1 TDD RED then GREEN; Tasks 2 and 3 test-only)
- Files: 7 changed (+274 / -19)

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08`, branch `feature/phase-08`.

## Accomplishments

- `sync::fetch_failed` and new's `SyncOutcome::Failed`, in human and JSON form; `docs/json/new.v1.schema.json` unchanged (`contract::a_command_without_a_pinned_schema_is_named` passes).
- `worktree::self_test` and `worktree::fork_layout` registered `rust_enabled`; `rerun_with_own_commits` and `rm_after_squash_merge` keep their disabled reason.
- Closing gate `scripts/check.sh all`: exit 0, last line `==> check.sh: all OK`, 1373 tests passed.

## Task Commits

1. Task 1 RED: `9ea8ebf` test(08-05): pin wsx new past a failed fetch
2. Task 1 GREEN: `306259c` feat(08-05): continue wsx new past a failed fetch only
3. Task 2: `da545d5` test(08-05): run the phase-worktree scenarios' Rust side
4. Task 3: `072c498` test(08-05): pin wsx new against inference and a held sync lock

## TDD Gate Compliance

- Task 1 RED: `check tdd-red-evidence target/gsd/08-05-red-evidence.json` gives `RED_EVIDENCE_OK` for `contract::new_continues_after_a_failed_fetch`: exit 100, the exit-code assertion failing with left `Some(6)`, right `Some(0)`; stderr `wsx new: git fetch --porcelain ... exited 128: fatal: '.../remotes/gone.git' does not appear to be a git repository`. Semantic assessment: the target ran and failed on its first assertion because new stopped on sync's fetch error; `lose_origin` succeeded before the run; no build, fixture or load fault.
- Control `contract::new_stops_when_sync_fails_otherwise` passed at the RED commit (exit 0) and at GREEN.
- GREEN `306259c` follows RED `9ea8ebf`. Tasks 2 and 3 are test-only by the plan (their behaviour was already built), so they carry `test(08-05)` commits and no GREEN; their negative controls are the mutation runs below.

## Negative controls

- Task 1 unit test `sync::tests::fetch_failed_is_only_the_fetch_child` asserts true for the fetch child's GitFailed and GitTimedOut and false for a merge child's GitFailed and the five other exit-6 variants, in one test.
- Task 2 mutation (working tree only): record write in `src/worktree/new.rs` skipped; `worktree::self_test::rust` exit 100, "the set of refs" differing with `refs/wsx/new/feature/phase-1` expected and absent from the got set. Restored (`git diff --quiet src/worktree/new.rs` exit 0); exit 0.
- Task 3 D-05 pair: `new_under_workspace_is_not_a_candidate` exit 0 (check infers `workspace/dev`); `new_branch_without_its_record_is_a_candidate`, which differs only by deleting the record, exit 0 asserting check exit 3 `workspace_candidates` naming `workspace/dev` and `workspace/x`.
- Task 3 lock mutation (working tree only): new made to stop on a sync refusal; `contract::new_continues_while_another_sync_holds_the_lock` exit 100 (left `Some(1)`, right `Some(0)`). Restored (`git diff --quiet` exit 0); exit 0.

## Decisions Made

See key-decisions.

## Deviations from Plan

**1. [Orchestrator instruction] Task 2's `worktree::no_gsd_repo` enablement skipped**
- **Why:** 08-04 already enabled `worktree::no_gsd_repo`'s Rust side with its record expectations by operator decision (see 08-04-SUMMARY.md). Task 2 enabled only `self_test` and `fork_layout`; `worktree::no_gsd_repo::rust` and `::oracle` still pass.

**2. [Rule 3 - Blocking] FETCH_ARGS re-exported from `git`**
- **Issue:** `git::merge` is a private module, so `pub(crate) const FETCH_ARGS` alone is unreachable from `sync`.
- **Fix:** `pub(crate) use merge::FETCH_ARGS;` in `src/git/mod.rs`, beside the existing `merge` re-exports.
- **Commit:** 306259c

## Issues Encountered

None.

## Next Phase Readiness

`phase_record()` and `new_records()` are ready for later `rust_refs`; `rerun_with_own_commits` and `rm_after_squash_merge` remain disabled for later plans.

## Self-Check: PASSED
