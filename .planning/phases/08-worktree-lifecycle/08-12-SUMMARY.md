---
phase: 08-worktree-lifecycle
plan: 12
subsystem: worktree
tags: [rm, record, fast-forward, landed, gap-closure, tdd]
status: complete
requires: ["08-11"]
provides:
  - "Repo::delete_ref_in(git, cwd, name, old) (src/git/merge.rs); delete_ref delegates to it"
  - "wsx rm's branch and record deletes run in the main worktree, so rm works from inside the branch's own worktree"
  - "worktree::RECORD_MOVE_REASON and worktree::advance_record(repo, git, branch, from, to) (src/worktree/mod.rs)"
  - "wsx update and the wsx new re-run move refs/wsx/new/<branch> to the workspace tip when they fast-forward a branch whose tip equalled its record; a re-run records an unrecorded fast-forwarded branch there"
  - "Contract::rm_in, rm_result, Contract::workspace_commit, newest_reflog_subject and started_feature_merged_by_hand in tests/harness/contract.rs"
affects: ["phase 9 cut records (they build beside refs/wsx/new/)", "phase 11 guard", "phase 13 status"]
tech-stack:
  added: []
  patterns:
    - "A git child that runs after a worktree is removed takes an explicit directory that outlives the removal (the first git worktree list entry), never the worktree the repository was discovered from"
    - "The record is the branch's fork from the workspace branch: it moves only by compare-and-swap on the value read, only with a fast-forward, and only when the tip read before the fast-forward equals it; every move is in its reflog"
key-files:
  created: []
  modified:
    - src/git/merge.rs
    - src/worktree/rm.rs
    - src/worktree/mod.rs
    - src/worktree/update.rs
    - src/worktree/new.rs
    - tests/harness/contract.rs
    - tests/harness/worktree.rs
    - docs/worktree.md
key-decisions:
  - "The record approach (D-30) shipped; the Fallback set (first-parent absorbed in landed.rs) was not taken: the one existing test the record move broke pinned the old record value"
  - "worktree::rerun_with_own_commits' fast-forwarded counterpart now expects refs/wsx/new/feature/phase-1 at the workspace tip (refs/heads/workspace/dev); the started-branch scenario keeps the merge base"
  - "wsx update reads the record immediately before the fast-forward, inside the fast-forward path, so the up-to-date and merge paths read no record"
  - "A wsx new re-run that fast-forwards an unrecorded branch writes its record at the workspace tip with RECORD_MOVE_REASON and expected old value absent; RECORD_REASON stays on every other record write"
  - "The land-then-update case (rm finds no own changes after wsx land then wsx update) is pre-existing, reproduced and filed as issue 50, left open beside WTREE-04's tick"
requirements-completed: ["WTREE-04"]
coverage:
  - id: D1
    description: "wsx rm run from inside the branch's own worktree removes the worktree, the branch and the record and exits 0"
    requirement: "WTREE-04"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_removes_a_landed_branch_from_inside_its_own_worktree"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_removes_a_landed_branch_its_worktree_and_its_record"
        status: pass
    human_judgment: false
  - id: D2
    description: "A squash-landed branch that wsx update fast-forwarded over a plain workspace commit is removed by wsx rm without --force, and that commit is never named"
    requirement: "WTREE-04"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_removes_a_squash_landed_branch_after_a_fast_forward_update_over_a_workspace_commit"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::update_moves_the_record_to_the_workspace_tip_and_logs_why"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::new_rerun_moves_the_record_to_the_tip_it_fast_forwards_to"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to"
        status: pass
    human_judgment: false
  - id: D3
    description: "The record move never hides a branch's own commit: a started branch merged into the workspace by hand keeps its record and rm refuses it; update never creates a record"
    requirement: "WTREE-04"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::update_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::new_rerun_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::update_writes_no_record_for_an_unrecorded_branch"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::new_rerun_leaves_a_started_branch"
        status: pass
    human_judgment: false
  - id: D4
    description: "The full gate passes on the host and in the pinned container at the plan's last code commit"
    verification:
      - kind: other
        ref: "scripts/check.sh all (target/gsd/08-12-all.log)"
        status: pass
      - kind: other
        ref: "mac-run scripts/check-in-container.sh all (target/gsd/08-12-container.log)"
        status: pass
    human_judgment: false
metrics:
  duration: "127 min wall clock, including the wait at the container-gate checkpoint"
  completed: 2026-12-09
estimate:
  tokens: 65000
  tasks: 3
actuals:
  tokens: 8224
  tasks: 3
  commits: 5
plan_head_before: 2bbcbbafbc6399c617ea64aaa9db64b2c068fbb1
plan_head_after: f7fc43d1e0b52a644434fbf29432498c53f0d94d
---

# Phase 8 Plan 12: wsx rm from inside the worktree and the record move with a fast-forward Summary

wsx rm now deletes the branch and its record from the main worktree, so it finishes when run from inside the branch's own worktree, and wsx update and the wsx new re-run move `refs/wsx/new/<branch>` to the workspace tip when they fast-forward a branch with no commits since its record, so a workspace commit the fast-forward brought in is never counted as the branch's own by rm's landed check.

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08` on `feature/phase-08`, base commit `2bbcbba` (all three recorded before the first commit). Started 2026-12-09T12:22:05Z, gates passed 2026-12-09T14:29:16Z. Three tasks, eight files modified.

## Tasks

| Task | Name | Commits |
|------|------|---------|
| 1 (tracer, tdd) | wsx rm from inside the branch's own worktree | b93ecbf (RED), ffe6be5 (GREEN, Closes #48) |
| 2 (tdd) | the record moves with a fast-forward of a branch with no commits since it | def437f (RED), fec0ad0 (GREEN, Closes #49) |
| 3 | docs, gates, the land-then-update case, WTREE-04 | f7fc43d (docs) |

## Accomplishments

- CR-01 closed: `Repo::delete_ref_in` runs the compare-and-swap delete in a given directory; rm passes the main worktree (the first `git worktree list` entry, where `git worktree remove` also runs) to the branch delete and then the record delete. Order and compare-and-swap unchanged (D-17, D-06).
- WR-03 closed with the record approach (D-30): `worktree::advance_record` moves the record from the value read to the workspace tip with `RECORD_MOVE_REASON` in its reflog. update and the new re-run call it only after a fast-forward and only when the tip read before it equals the record. A re-run that fast-forwards an unrecorded branch records it at the workspace tip. update never writes a record it did not read (D-14).
- docs/worktree.md: rm works from inside the branch's own worktree; the record holds the branch's fork from the workspace branch and moves with a fast-forward of a branch with no commits since it.

## TDD Gate Compliance

- Task 1 RED: `contract::rm_removes_a_landed_branch_from_inside_its_own_worktree` exit 100 on the exit-code assertion, left Some(6), right Some(0), stderr `wsx rm: canonicalize <work>/.worktrees/feature/x: No such file or directory (os error 2)`. `target/gsd/08-12-red-evidence.json`: RED_EVIDENCE_OK. Semantic assessment: the test compiled, ran and failed on the planned assertion for the CR-01 reason; not a compile error, fixture failure or timeout. Control `contract::rm_removes_a_landed_branch_its_worktree_and_its_record`: exit 0 before the fix and after it.
- Task 1 tracer gate: auto mode (`workflow._auto_chain_active` true); the task's three verify commands re-run at the fix commit, all exit 0, before Task 2 began.
- Task 2 RED: `contract::rm_removes_a_squash_landed_branch_after_a_fast_forward_update_over_a_workspace_commit` exit 100 on rm's exit-code assertion, left Some(1), right Some(0), stderr `feature/x's own changes to these paths are not on origin/develop: src/x.txt`. `target/gsd/08-12-red-evidence-2.json`: RED_EVIDENCE_OK. Semantic assessment: the whole fixture history ran (new, workspace commit, update fast_forwarded, own commit, land, squash upstream, sync) and the test failed on the planned assertion for the WR-03 reason. The other three closing subjects each exited 100 on their record assertion: `update_moves_the_record_to_the_workspace_tip_and_logs_why` ("the record"), `new_rerun_moves_the_record_to_the_tip_it_fast_forwards_to` ("record"), `new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to` ("record").
- Task 2 controls, exit 0 before the fix and after it: `update_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand`, `new_rerun_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand`, `update_writes_no_record_for_an_unrecorded_branch`, `new_rerun_leaves_a_started_branch` (strengthened with the record assertion), `rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature`.
- GREEN gates: every named test of each task's verify block, one per command, exit 0. The Task 2 fix commit was also gated on `scripts/check.sh all`, exit 0.
- Order: `git log` has a `test(08-12)` commit before each `fix(08-12)` commit (b93ecbf before ffe6be5, def437f before fec0ad0).

## Verification

- Mutations (Task 2, working tree only, after GREEN, one at a time):
  - (a) src/worktree/update.rs, the record-equals-previous-tip condition dropped: `contract::update_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand` exit 100 on "the record"; restored, `git diff --quiet HEAD -- src/worktree/update.rs` exit 0.
  - (b) src/worktree/new.rs, `&& fork == tip` dropped: `contract::new_rerun_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand` exit 100 on "record"; restored, `git diff --quiet HEAD -- src/worktree/new.rs` exit 0.
  - (c) src/worktree/update.rs, a record written at the workspace tip with expected old absent when none exists: `contract::update_writes_no_record_for_an_unrecorded_branch` exit 100 on "feature/x's record"; restored, `git diff --quiet HEAD -- src/worktree/update.rs` exit 0.
- Fallback set: not taken. The first full host run after the record move had 1457 passed, 1 failed: `worktree::rerun_with_own_commits::rust`, whose counterpart control pinned the old record value (deviation 1). The WR-03 subject passed with the record moved. Neither Fallback condition held.
- `scripts/check.sh all` at f7fc43d: exit 0, last line `==> check.sh: all OK`, 1458 tests passed, 41 skipped (`target/gsd/08-12-all.log`).
- `scripts/check-in-container.sh all` at f7fc43d, through `mac-run` as the host hook requires for container checks, image `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie`:
  - First run: exit 100, last line `error: test run failed`, 1071 passed, 387 failed. The mac runner's disk was full (212 MiB free of 233 GiB): 322 of the failing tests printed `No space left on device`, the other 65 git errors of the same class, and eleven of this plan's twelve tests failed in fixture setup. fmt and clippy passed. The run said nothing about the code; the executor stopped at a checkpoint (`target/gsd/08-12-container-run1-diskfull.log`).
  - Rerun after the operator freed the mac (111 GiB free): exit 0, last line `==> check.sh: all OK`, 1458 tests passed, 41 skipped (`target/gsd/08-12-container.log`). The closing tests, the started-branch controls and `worktree::rerun_with_own_commits::rust` each show PASS in that log.
- Task 3 doc gates: `moves the record to the workspace tip` on at least 3 lines of docs/worktree.md, exit 0; `holds the branch's fork from the workspace branch` present, exit 0; `holds the commit a branch was made from` absent, exit 0.
- `git diff --quiet c9e655b..HEAD -- docs/json` exit 0; `git diff --quiet c9e655b..HEAD -- .planning/REQUIREMENTS.md` exit 0.
- Land-then-update case, reproduced with a temporary contract test at f7fc43d, removed afterwards (`git diff --quiet HEAD -- tests/harness/contract.rs` exit 0): `wsx new`, a commit adding `src/n.txt`, `wsx land`, `wsx update` (fast_forwarded), then `wsx rm` with `src/n.txt` not on `origin/develop`: exit 0, outcome `removed`, landed `no_changes`. Control without the update: exit 1, refusal `not_landed`, paths `["src/n.txt"]`. The update does not move the record in this history, so the record move neither causes nor fixes it. Filed as issue 50 with an Attribution section.

## WTREE-04

`- [x] **WTREE-04**` and `| WTREE-04 | Phase 8 | Complete |` stand in REQUIREMENTS.md, unchanged by this plan, and are now backed for both gaps with both gates green: CR-01 by `contract::rm_removes_a_landed_branch_from_inside_its_own_worktree` (control `contract::rm_removes_a_landed_branch_its_worktree_and_its_record`, issue 48) and WR-03 by `contract::rm_removes_a_squash_landed_branch_after_a_fast_forward_update_over_a_workspace_commit` (control `contract::rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature`, and the started-branch controls above, issue 49). Open beside the tick, for the operator to weigh: issue 50, where rm removes a branch after `wsx land` then `wsx update` although its change is not on the integration branch (the commit stays on the workspace branch through the land merge).

## Issues filed

| Issue | Title | State |
|-------|-------|-------|
| 48 | wsx rm from inside the branch's worktree removes the worktree, then fails and keeps the branch and record | closed by ffe6be5 when it reaches the default branch |
| 49 | wsx rm refuses a landed branch after a fast-forward update over a plain workspace commit | closed by fec0ad0 likewise |
| 50 | wsx rm removes an unlanded branch after wsx land then wsx update | open (T-08-33, transferred) |

Each body has an `## Attribution` section: the introducing commits from `git log -S` and `git blame` (86a87d1 for 48; bedf31c through 1a52891 and c833cbd for 49; bedf31c through 1a52891 for 50), Claude Opus 5.5 per the commit trailers, the subagent unknown, and the missing test that let each through.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Test pinned to the old behaviour] worktree::rerun_with_own_commits' counterpart expected the record at the pre-fast-forward merge base**
- **Found during:** Task 2, the first `scripts/check.sh all` after the record move (1457 passed, 1 failed).
- **Issue:** the scenario's counterpart control (an unrecorded, hand-made `feature/phase-1` with no commits of its own, fast-forwarded by the re-run) expected `refs/wsx/new/feature/phase-1` at `refs/remotes/origin/workspace/dev`, the workspace tip before the sync. Under D-30 the re-run records such a branch at the workspace tip it fast-forwarded to, which the plan's own subject `contract::new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to` pins.
- **Fix:** the counterpart expects `refs/heads/workspace/dev`; the started-branch scenario keeps the merge base; the scenario's doc comment says both. `tests/harness/worktree.rs` is outside the plan's files_modified.
- **Verification:** `worktree::rerun_with_own_commits::rust` exit 0 alone, then in both full gates.
- **Commit:** fec0ad0

**2. [CLAUDE.md - subject length] three commit subjects shortened to at most 72 characters**
- **Found during:** Tasks 1 and 2.
- **Issue:** the plan's subjects for the Task 1 GREEN (73 characters) and the Task 2 RED and GREEN (80 and 79) exceed the global limit.
- **Fix:** shorter subjects with the same meaning. Two commits already made with the plan's text (b20f6aa, f85a3e8, never pushed) were replaced by ffe6be5 and def437f through `git reset --soft` and two normal commits with hooks and their gates re-run; the trees are identical, checked by tree id.

**3. [Plan detail] where update reads the record**
- update.rs reads the record inside the fast-forward path, immediately before the fast-forward, not right after the holder checks: still before anything moves, and the up-to-date and merge paths read nothing extra.

**4. [Evidence location] RED evidence under target/gsd/**
- The records are at `target/gsd/08-12-red-evidence.json` and `-2.json`, as the plan's verify commands name them, not under `.gsd/tdd-evidence/`. `target/` is ignored, so the tree stays clean.

**Total deviations:** 4 (1 Rule 1 fix outside the plan's file list, 1 rule-driven wording change, 2 details). **Impact:** none on scope; deviation 1 is the record move reaching the one scenario that pinned the old value.

## Issues Encountered

The first container gate failed because the mac runner had no disk space. The host hook reserves local container runs for an unreachable mac, so the executor stopped at a checkpoint instead of running it locally; the operator freed the mac and the rerun passed. Nothing was deleted on the mac by the executor.

## Known Stubs

None.

## Threat Flags

None beyond the plan's register: T-08-29 (`contract::rm_removes_a_landed_branch_from_inside_its_own_worktree`), T-08-30 (the two started-branch controls, each failing under its mutation), T-08-31 (`contract::update_moves_the_record_to_the_workspace_tip_and_logs_why` asserts the reflog subject), T-08-32 accepted, T-08-33 transferred to issue 50, T-08-SC (no dependency change).

## User Setup Required

None.

## Next Phase Readiness

Phase 8's two verification gaps are closed and ready for re-verification. Issue 50 is open and not scheduled.

## Self-Check: PASSED

- src/git/merge.rs (`fn delete_ref_in`), src/worktree/rm.rs, src/worktree/mod.rs (`fn advance_record`), src/worktree/update.rs, src/worktree/new.rs, tests/harness/contract.rs, tests/harness/worktree.rs and docs/worktree.md exist with the artifacts the plan names; the evidence files and both gate logs exist under target/gsd/.
- Commits b93ecbf, ffe6be5, def437f, fec0ad0 and f7fc43d are ancestors of HEAD; `git rev-list --count 2bbcbba..HEAD` is 5 at the time of writing.

---
*Phase: 08-worktree-lifecycle*
*Completed: 2026-12-09*
