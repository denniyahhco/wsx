---
phase: 07-workspace-sync
plan: 12
subsystem: sync
tags: [sync, lock, flock, toctou, fetched-tip, interrupted-sync, d-10, tracer, tdd]
status: complete

requires: ["07-11"]
provides:
  - "sync take_lock (private): <git common dir>/wsx/sync.lock, created when absent, never truncated or deleted, taken with File::try_lock at step 1b and held to the end of run; WouldBlock is Refused(SyncInProgress { lock }), any other lock error git::Error::Io (exit 6)"
  - "sync::Refusal::SyncInProgress { lock }, kind sync_in_progress (exit 1): human line naming the lock, JSON refusal paths [lock], aborted null, fix null; previous_record is the record read right after the model"
  - "tests/harness/contract.rs CaseInput.hold_sync_lock and hold_sync_lock(): the lock of the case repository's absolute --git-common-dir, held while wsx runs; contract case sync_in_progress"
  - "testing::spawn_child is pub; sync::tests KillOnDrop { child, release }, ref_hook, hook_path, sync_lock, hold_lock"
  - "Repo::newest_sync_merge and parse_sync_merges (src/git/merge.rs); sync carried_record, fed to 07-04's rewrite check at step 4"
affects: [07-09, 07-10]

estimate:
  tokens: 88000
  tasks: 3
actuals:
  tokens: 10800
  tasks: 3
  commits: 5
plan_head_before: d306eacff26ba59d37d47e8709c2c757da887f2d
plan_head_after: de2cc71b05ff6a6fe54e8b9c8d5562f001c864c4

tech-stack:
  added: []
  patterns:
    - "One sync per repository through an OS advisory lock on a file in the common dir, taken without waiting; std opens it O_CLOEXEC, so git children never inherit it"
    - "The rewrite check judges the stored record carried over the workspace branch's unrecorded sync merges; every read and write of the stored record itself is unchanged"

key-files:
  created: []
  modified:
    - src/sync/mod.rs
    - src/sync/report.rs
    - src/git/merge.rs
    - src/git/testing.rs
    - tests/harness/contract.rs

key-decisions:
  - "The sync_in_progress human line is exactly the plan's text with no closing clause: 07-03 applies the closing clause only to refusals whose prose ends with it"
  - "The RED carried_record stub calls newest_sync_merge and discards its answer, so the non-test build keeps clippy's dead-code check clean; its behaviour is the plan's stub (the stored record, unchanged)"
  - "override_after_an_interrupted_sync_merges runs the refused sync before the printed update-ref: the rewritten tip must be fetched before the override can name it, as it is for a user"

requirements-completed: []

duration: 18min
completed: 2026-12-06
---

# Phase 7 Plan 12: One sync at a time, the fetched-tip binding, and the interrupted-sync carry Summary

A second wsx sync on a repository now refuses at once with `sync_in_progress` while another holds `<git common dir>/wsx/sync.lock`; a killed sync's lock is released by the kernel; sync is pinned to merge the tip its own fetch printed; and a sync whose merge landed without its record write can no longer let a later rewrite of the integration branch through.

## Performance

- Duration: about 18 min (2026-12-06, 18:07 to 18:25 UTC)
- Tasks: 3 of 3
- Files modified: 5

## Accomplishments

- Task 1 (tracer): `take_lock` and `Refusal::SyncInProgress`, end to end through the report, the JSON contract case and the v1 schema (whose enum already listed `sync_in_progress`; the schema is unedited).
- Task 2: `merge_uses_the_tip_its_own_fetch_wrote` and `lock_left_by_a_killed_run_is_released` with `KillOnDrop`; no code change was needed: the lock and 07-03's step-4 binding held.
- Task 3: `Repo::newest_sync_merge`, `parse_sync_merges` and `carried_record`; after an interrupted sync a rewrite is refused naming the carried record, while an ordinary advance, the printed override and a user's own merge still merge.

## Task Commits

1. Task 1 RED: `dc83f35` test(07-12): pin one sync at a time per repository
2. Task 1 GREEN: `f97a801` feat(07-12): serialise wsx sync runs with an OS lock
3. Task 2: `afaa740` test(07-12): pin the killed-run release and the fetched-tip binding
4. Task 3 RED: `97fc364` test(07-12): pin the rewrite check after an interrupted sync
5. Task 3 GREEN: `de2cc71` fix(07-12): judge the record carried over the workspace branch's sync merges

## TDD Gate Compliance

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::tests::held_lock_refuses_a_second_sync)'` exited 100 on `left: Merged { .. }` / `right: Refused(SyncInProgress { lock: ".../work/.git/wsx/sync.lock" })`. `gsd_run check tdd-red-evidence target/gsd/07-12-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Semantic assessment: the target ran and failed on the planned outcome assertion; no build or fixture fault. At RED the control `one_sync_alone_takes_and_releases_the_lock` and `sync_in_progress_names_the_lock` passed, and `contract::every_command_prints_one_json_object` failed on the new case with "expected exit 1, got 0" (wsx merged), which is the N6 regression shape: a lock on any file but the case repository's leaves wsx free to merge.
- **Task 1 GREEN:** the verify loop passed; `scripts/check.sh all` exited 0 (`target/gsd/07-12-t1-all.log`).
- **Task 2 bite run (RED evidence):** with step 4 changed to take T from a `read_ref` of `refs/remotes/origin/develop` after the fetch, `scripts/check.sh test -E 'test(=sync::tests::merge_uses_the_tip_its_own_fetch_wrote)'` exited 100 on `not merged: UpToDate`; the hook-marker assertion held. `target/gsd/07-12-red-evidence-2.json` printed `RED_EVIDENCE_OK`. The step-4 change was undone by restoring the file copied before the bite; `git diff HEAD -- src/sync/mod.rs` then showed one hunk, inside `mod tests`, before the commit.
- **Task 2 gate:** the verify loop passed and `scripts/check.sh all` exited 0 with last line `==> check.sh: all OK` (`target/gsd/07-12-all.log`).
- **Task 3 RED:** `scripts/check.sh test -E 'test(=sync::tests::interrupted_sync_then_a_rewrite_is_refused)'` exited 100 on `left: Merged { .. }` / `right: Refused(IntegrationRewritten { .. })`, after `interrupted_sync`'s own assertions held. `target/gsd/07-12-red-evidence-3.json` printed `RED_EVIDENCE_OK`. Others at RED: `newest_sync_merge_takes_the_newest_exact_subject` failed (`None` where `Some(X)`); `override_after_an_interrupted_sync_merges` failed (its first run merged where a refusal is expected); `interrupted_sync_then_an_ordinary_advance_merges`, `merge_with_another_subject_is_not_read_as_a_sync` and `record_moved_during_the_fetch_is_judged_fresh` passed (controls).
- **Task 3 GREEN:** the verify loop passed and `scripts/check.sh all` exited 0 with last line `==> check.sh: all OK` (`target/gsd/07-12-all-3.log`).

## Checks beyond the plan

- **The flock assumption (flagged unverified in the plan) holds on the pinned toolchain:** `held_lock_refuses_a_second_sync` failed at RED and passed at GREEN in one process, so two open file descriptions of the lock conflict there.
- **The exact-subject match bites, but not where the plan said:** with the exact-subject comparison removed from `parse_sync_merges`, `merge_with_another_subject_is_not_read_as_a_sync` still passed, because `--grep=<message>` already drops a merge whose message does not contain D-09's text. That test fails (Refused(IntegrationRewritten)) only with both the `--grep` filter and the exact match removed. The exact match alone is pinned by `newest_sync_merge_takes_the_newest_exact_subject`, which failed with it removed (returned the newer "(by hand)" merge's second parent). Both removals were undone before the commit.
- **No process left running:** after the Task 2 test runs, after the Task 2 full gate and after the Task 3 full gate, `pgrep -af` for the upload-pack wrapper and `lock_holder_child` matched only the checking shell.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Explicit `CaseInput` initialisers**
- **Found during:** Task 1 RED
- **Issue:** four `CaseInput { .. }` literals listed every field, so the new `hold_sync_lock` field broke the harness build.
- **Fix:** they end in `..CaseInput::default()` in place of `env: Vec::new()` or after their `env`.
- **Files modified:** tests/harness/contract.rs
- **Commit:** dc83f35

**2. [Rule 3 - Blocking] RED stub kept clippy's dead-code check clean**
- **Found during:** Task 3 RED
- **Issue:** a `carried_record` stub that never called `newest_sync_merge` left it and `parse_sync_merges` unused in the binary, failing clippy `-D warnings`.
- **Fix:** the stub calls `newest_sync_merge` and returns the stored record, so it behaves as the plan's stub.
- **Files modified:** src/sync/mod.rs
- **Commit:** 97fc364

**3. [Rule 1 - Bug in the test] The override test fetched nothing to override with**
- **Found during:** Task 3 RED
- **Issue:** `git update-ref <record> T2` right after the source's rewrite failed: T2 was not yet in `work` ("nonexistent object").
- **Fix:** the test runs the refused sync first (which fetches T2 and must refuse), then the override, as a user does.
- **Files modified:** src/sync/mod.rs
- **Commit:** 97fc364

**4. [Wording] tracking-writes is matched on the new-id field**
- The plan says the lines "end in" T1's and T2's ids; a reference-transaction line is `<old> <new> <ref>`, so it ends in the ref name. The test asserts that the new-id fields, in order, are exactly [T1, T2].

The fix commit names no GitHub issue: the defect it fixes is review round 3 N1, recorded in this plan's ledger.

## Issues Encountered

None beyond the deviations above.

## Next Phase Readiness

07-09's docs can describe the lock, `sync_in_progress` and the carried record; 07-10's mutation pass covers `newest_sync_merge` and `parse_sync_merges` through src/git/merge.rs and `take_lock` and `carried_record` through src/sync/mod.rs.

## Self-Check: PASSED

- Files: src/sync/mod.rs, src/sync/report.rs, src/git/merge.rs, src/git/testing.rs, tests/harness/contract.rs present.
- Commits dc83f35, f97a801, afaa740, 97fc364, de2cc71 are ancestors of HEAD.
- Acceptance counts: `try_lock` in src/sync/mod.rs 2; `hold_sync_lock` in contract.rs 5; `path-format=absolute` in contract.rs 2; `sync_in_progress` in the v1 schema 1; `struct KillOnDrop` 1; `pub fn spawn_child` 1; `pub fn newest_sync_merge` 1; `carried_record(` in src/sync/mod.rs 2; `"--no-commit-header"` 1.
