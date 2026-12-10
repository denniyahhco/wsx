---
phase: 08-worktree-lifecycle
plan: 13
subsystem: worktree
tags: [rm, update, new, landed, record, gap-closure, tdd]
status: complete
requires: ["08-12"]
provides:
  - "landed::check: an update merge absorbs only what it brought in (Repo::commits_not_on of each workspace-line parent less the merge's first parent); a merge on the workspace line is still absorbed whole (D-31)"
  - "wsx update fast-forwards only a branch without a record or whose tip is its record; any other branch the workspace tip contains gets sync's --no-ff merge (D-31)"
  - "wsx new re-run fast-forwards only when the fork read (record, or merge base without one) is the tip; otherwise branch_state started (D-31)"
  - "Contract::landed_in_the_workspace, squash_lands_upstream, two_features_from_one_workspace_commit, assert_rm_refuses_exactly (tests/harness/contract.rs); Fixture::workspace_lands_feat (src/worktree/landed.rs tests)"
affects: ["phase 9 cut records", "phase 13 status"]
tech-stack:
  added: []
  patterns:
    - "A recorded branch counts as started when its tip is not its record, whatever the workspace branch contains"
key-files:
  created: []
  modified:
    - src/worktree/landed.rs
    - src/worktree/update.rs
    - src/worktree/new.rs
    - tests/harness/contract.rs
    - docs/worktree.md
key-decisions:
  - "landed::absorbed returns an Absorbed struct (entries for last_fork, whole for workspace-line merges, brought for update-merge commits) and one own_commits helper filters both listings, so check does not grow"
  - "update.rs reads the record before the fast-forward gate on every path that reaches it (was read inside the fast-forward arm only)"
requirements-completed: ["WTREE-04"]
coverage:
  - id: D1
    description: "After wsx land then wsx update, wsx rm refuses not_merged, then after wsx land not_landed naming exactly src/n.txt, and removes the branch once squash-landed"
    requirement: "WTREE-04"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_refuses_an_unlanded_change_after_land_update_and_land"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_removes_a_squash_landed_branch_after_land_update_and_land"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_refuses_a_branch_whose_update_merge_is_not_in_the_workspace"
        status: pass
    human_judgment: false
  - id: D2
    description: "After wsx land then a wsx new re-run, the branch is left as started, wsx rm refuses not_landed naming exactly src/n.txt, and removes it once squash-landed"
    requirement: "WTREE-04"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_refuses_an_unlanded_change_after_land_and_a_new_rerun"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_removes_a_squash_landed_branch_after_land_and_a_new_rerun"
        status: pass
    human_judgment: false
duration: 31min
completed: 2026-12-09
actuals:
  tokens: 9582
  tasks: 3
  commits: 6
plan_head_before: e1cd36978edd24da3474896c531287da64b59507
plan_head_after: f48437ec981acf4989b8aedc80c2941fa8945174
---

# Phase 8 Plan 13: Started-branch gate and exact update-merge absorption Summary

wsx update and the wsx new re-run no longer fast-forward a recorded branch whose tip is not its record, and the landed check counts an update merge as absorbing only what it brought in, so wsx rm no longer deletes an unlanded branch after wsx land then wsx update or a re-run (issue 50).

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08`, branch `feature/phase-08`, base `e1cd36978edd24da3474896c531287da64b59507`.

## Tasks

| Task | Commit | Type |
|---|---|---|
| 1 RED: pin wsx rm after wsx land then wsx update | 945c17a | test |
| 1 GREEN: absorb only what an update merge brought in (`Refs #50.`) | 5c50f30 | fix |
| 1 GREEN: merge a started branch in wsx update, never fast-forward (`Refs #50.`) | 44fa3f7 | fix |
| 2 RED: pin a wsx new re-run on a branch already landed | 436e039 | test |
| 2 GREEN: leave a started branch as it is in a wsx new re-run (`Closes #50.`) | 3e93062 | fix |
| 3: say when a branch counts as started | f48437e | docs |

## Accomplishments

- landed.rs: `absorbed` returns `Absorbed { entries, whole, brought }`; `check` excludes the fork and whole-absorbed workspace-line merges, then filters out `brought` through one `own_commits` helper; `last_fork` is still the newest absorbed entry, else the fork. Three unit subjects and `Fixture::workspace_lands_feat`; `Fixture::update` now passes `--no-ff`.
- update.rs: the fast-forward arm requires no record or a record equal to the tip read; the record still moves with `advance_record` (D-30).
- new.rs: `existing()` fast-forwards only when `fork == tip`; the record block's now always-true `fork == tip` condition is dropped.
- contract.rs: nine new contract tests, four helpers, the two 08-12 hand-merged tests changed as D-31 states, `assert_rm_refuses_its_own_unlanded_file` deleted.
- docs/worktree.md: the re-run paragraph, the `existing` row, update's paragraph, the `fast_forwarded` row, the landed check and the record section state D-31.

## TDD Gate Compliance

RED evidence:
- Task 1: `target/gsd/08-13-red-evidence.json`, `contract::rm_refuses_an_unlanded_change_after_land_update_and_land`, nextest exit 100, rm exit-code assertion left `Some(0)` right `Some(1)`; `gsd_run check tdd-red-evidence` printed `RED_EVIDENCE_OK`.
- Task 2: `target/gsd/08-13-red-evidence-2.json`, `contract::rm_refuses_an_unlanded_change_after_land_and_a_new_rerun`, nextest exit 100, left `Some(0)` right `Some(1)`; `RED_EVIDENCE_OK`.

Other RED signals before the fix, each exit 100 and each equal to the value the plan names:

| Subject | Measured RED |
|---|---|
| worktree::landed::tests::a_change_landed_in_the_workspace_before_an_update_merge_is_not_landed | `("no_changes", [])` vs `("not_landed", ["a.txt", "b.txt"])` |
| worktree::landed::tests::squash_of_a_change_landed_in_the_workspace_before_an_update_merge_is_content | `("no_changes", [])` vs `("content", [])` |
| worktree::landed::tests::a_landed_change_under_a_later_personal_commit_and_an_update_merge_is_not_landed | `("no_changes", [])` vs `("not_landed", ["a.txt"])` |
| contract::update_merges_a_branch_the_workspace_already_contains | outcome `fast_forwarded` vs `merged` |
| contract::rm_refuses_a_branch_whose_update_merge_is_not_in_the_workspace | rm exit 0 (stderr "removed feature/x") vs 1 |
| contract::rm_removes_a_squash_landed_branch_after_land_update_and_land | landed `no_changes` vs `content` |
| contract::rm_names_only_its_own_path_beside_a_branch_cut_from_the_same_workspace_commit | update outcome `fast_forwarded` vs `merged` |
| contract::rm_removes_a_squash_landed_branch_beside_a_branch_cut_from_the_same_workspace_commit | landed `no_changes` vs `content` |
| contract::update_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand | outcome `fast_forwarded` vs `merged` |
| contract::new_rerun_leaves_a_branch_the_workspace_already_contains | branch_state `fast_forwarded` vs `started` |
| contract::rm_removes_a_squash_landed_branch_after_land_and_a_new_rerun | landed `no_changes` vs `content` |
| contract::new_rerun_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand | branch_state `fast_forwarded` vs `started` |

GREEN: every subject above exit 0 after its fix commit, one test per command.

## Verification

- Controls before the fix and after, each exit 0 both times, one per command: the five landed unit controls (squash_after_a_fast_forward_update_is_content, squash_beside_an_unlanded_workspace_change_merged_by_update_is_content, far_edit_then_squash_after_update_is_squash, a_merged_feature_branch_counts_as_the_branchs_own_change, half_landed_is_not_landed); the eight Task 1 contract controls; the seven Task 2 controls (new_rerun_fast_forwards_a_branch_without_own_commits, new_rerun_moves_the_record_to_the_tip_it_fast_forwards_to, new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to, new_rerun_leaves_a_started_branch, new_rerun_reports_a_refused_fast_forward, worktree::rerun_with_own_commits::rust, every_command_output_matches_its_schema).
- Mutations (working tree only, one at a time, after the GREEN commit):
  - (a) update.rs, `is_none_or` changed to `is_some_and` (no-record case dropped): `contract::update_writes_no_record_for_an_unrecorded_branch` exit 100, outcome `merged` vs `fast_forwarded`; restored, `git diff --quiet HEAD -- src/worktree/update.rs` exit 0.
  - (b) new.rs, `recorded &&` added to the fast-forward arm: `contract::new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to` exit 100, branch_state `started` vs `fast_forwarded`; restored, `git diff --quiet HEAD -- src/worktree/new.rs` exit 0.
  - (c) landed.rs, `commits_not_on(parent, [fork])` in place of `[first]`: `contract::rm_refuses_an_unlanded_change_after_land_update_and_land` exit 100, rm exit 0 vs 1 (the gate alone does not close the gap); restored, `git diff --quiet HEAD -- src/worktree/landed.rs` exit 0. (clippy also failed under this mutation, on the then-unused `first`; the test build is not `-D warnings`.)
- Grep gates of Tasks 1-3: D-31 and `commits_not_on` present, the old doc wording and the containment helper absent, the three doc phrases present, the old `fast_forwarded` meaning absent: all exit as the plan states.
- `git diff --quiet 19b55da..HEAD -- src/worktree/rm.rs docs/json` exit 0; `git status --porcelain -- src tests docs` empty.
- `scripts/check.sh all` before the last fix commit: exit 0, 1470 passed, 41 skipped (`target/gsd/08-13-task2-all.log`).
- `scripts/check.sh all` at f48437e: exit 0, last line `==> check.sh: all OK`, 1470 passed, 41 skipped (`target/gsd/08-13-all.log`).
- `mac-run scripts/check-in-container.sh all` at f48437e, image `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie`: exit 0, last line `==> check.sh: all OK`, 1470 passed, 41 skipped (`target/gsd/08-13-container.log`); the four closing rm tests each show PASS in that log.

## WTREE-04

`- [x] **WTREE-04**` and `| WTREE-04 | Phase 8 | Complete |` confirmed in REQUIREMENTS.md, unedited. Justification: contract::rm_refuses_an_unlanded_change_after_land_update_and_land, contract::rm_refuses_an_unlanded_change_after_land_and_a_new_rerun, contract::rm_removes_a_squash_landed_branch_after_land_update_and_land and contract::rm_removes_a_squash_landed_branch_after_land_and_a_new_rerun, with the controls and mutations (a), (b), (c) above; fix commits 5c50f30, 44fa3f7 and 3e93062, whose body closes issue 50 when it reaches the default branch; both gate logs end `==> check.sh: all OK`.

## Deviations from Plan

None - plan executed exactly as written. No stop-rule case occurred: every RED signal, GREEN value, control and mutation matched the plan's stated values.

## Issues Encountered

None.

## Known Stubs

None.

## Next Phase Readiness

Issue 50 stays open until 3e93062 reaches the default branch. Phase 8 is ready for re-verification.

## Self-Check: PASSED
