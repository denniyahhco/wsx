---
phase: 08-worktree-lifecycle
plan: 08
subsystem: worktree
tags: [rust, git, worktree, wsx-land, merge-base, origin-proof, d-12, d-13, d-19, wtree-06]
status: complete

requires:
  - phase: 08-worktree-lifecycle
    provides: "08-07: sync::merge with ConflictPolicy and MergeStep, holder_checks, read_ref, branch_ref; update.v1 shape and worktree::report"
provides:
  - "wsx land <branch>: merged | up_to_date | refused (no_such_branch, protected_branch, not_from_workspace, not_checked_out, dirty_worktree, merge_conflict, merge_not_committed, untracked_would_be_overwritten)"
  - "Repo::merge_bases (git merge-base --all) and Repo::first_commit_not_in (git rev-list -n 1 <commits> --not <excluded>), both history reads"
  - "docs/json/land.v1.schema.json pinned in SCHEMA_PINS (6 rows)"
  - "Action::LandWorktree in the scenario harness and the Rust-only IF-02 scenario worktree::land_no_gsd_repo"
affects: [08-11 wsx rm]

actuals:
  tokens: 16400
  tasks: 2
  commits: 4
plan_head_before: ee8ee8080f21bd815a4d535a1085a1a23be1afec
plan_head_after: 36607d3931d08cfaee09ef05621a104b60a3b794

tech-stack:
  added: []
  patterns:
    - "Origin proof by ancestry: some merge base of branch and workspace tip not reachable from the integration tip"
    - "land uses sync's AbortElsewhere policy: a conflict is left only in wsx's own worktree"

key-files:
  created:
    - src/worktree/land.rs
    - docs/json/land.v1.schema.json
  modified:
    - src/git/merge.rs
    - src/worktree/mod.rs
    - src/worktree/report.rs
    - src/cli/commands.rs
    - src/cli/mod.rs
    - docs/json/README.md
    - tests/harness/contract.rs
    - tests/harness/action.rs
    - tests/harness/rust.rs
    - tests/harness/oracle.rs
    - tests/harness/registry.rs
    - tests/harness/worktree.rs

key-decisions:
  - "land's JSON previous_tip and tip are always the workspace tip before and after; the schema keeps them nullable in refused as the plan specified"
  - "land's IF-02 run is a not_from_workspace refusal (no_change(1), stderr pinned), valid from task 1 on, instead of an up-to-date land that only exists after task 2"
  - "operation_line takes the command name, so update and land share it"

patterns-established:
  - "Mutation records: a one-line change in the working tree, the named test exits 100 mutated and 0 restored, git diff --quiet src after the restore"

requirements-completed: [WTREE-06]

coverage:
  - id: D1
    description: "wsx land merges a branch made before the last sync with --no-ff, parents [previous workspace tip, branch tip], message chore: land <branch> into <workspace-branch>"
    requirement: WTREE-06
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#land_merges_a_branch_made_before_the_last_sync"
        status: pass
    human_judgment: false
  - id: D2
    description: "Origin proof by ancestry: a branch made from origin/develop is refused not_from_workspace with tip and index unchanged; a hand-made branch off the workspace with no record is merged; a criss-cross branch with one workspace base is merged"
    requirement: WTREE-06
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#land_refuses_a_branch_made_from_the_integration_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#land_accepts_a_hand_made_branch_off_the_workspace"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#land_accepts_a_criss_cross_branch_with_one_workspace_base"
        status: pass
    human_judgment: false
  - id: D3
    description: "Dirty workspace worktree refused before any merge; a conflict left in the workspace worktree when run there, aborted and verified when run elsewhere"
    requirement: WTREE-06
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#land_refuses_a_dirty_workspace_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#land_leaves_a_conflict_in_the_workspace_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#land_aborts_its_own_conflict_when_run_elsewhere"
        status: pass
    human_judgment: false
  - id: D4
    description: "Empty branch up_to_date with no ref moved, tag-only name no_such_branch, integration branch protected_branch, @{-1} usage error"
    requirement: WTREE-06
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#land_of_a_branch_with_no_own_commits_moves_nothing"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#land_reads_only_the_branch_ref"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#land_refuses_the_integration_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#land_with_at_minus_one_is_a_usage_error"
        status: pass
    human_judgment: false

duration: 13min
completed: 2026-12-08
---

# Phase 8 Plan 08: wsx land Summary

**wsx land merges a finished branch into the workspace branch with --no-ff through sync's merge step, once some merge base of the branch and the workspace tip is proven off the integration branch; it refuses dirty, missing, tag-only and protected names before anything moves, reports an already-contained branch as up to date, and leaves a conflict only in the worktree wsx runs in.**

## Performance

- **Duration:** 13 min (23:07 to 23:20 UTC)
- **Tasks:** 2 (RED and GREEN each)
- **Files:** 2 created, 12 modified
- **Working tree:** `/var/home/denniyahh/Github/wsx/.worktrees/phase-08` on `feature/phase-08` (recorded before the first commit)

## Accomplishments

- `Repo::merge_bases` (`git merge-base --all`, exit 1 with no output is none) and `Repo::first_commit_not_in` (`git rev-list -n 1 <bases> --not <integration tip>`), both through `history_read`.
- `worktree::land::run`: model, protected name, `refs/heads/<branch>` by exact name, `holder_checks` on the workspace branch, the origin proof, up to date, then `sync::merge` with the branch tip as the merged commit, the workspace tip as previous, `chore: land <branch> into <workspace-branch>` and `ConflictPolicy::AbortElsewhere`.
- Human and JSON forms in `worktree::report`: `not_from_workspace` names the integration ref and says the branch shares no commit with the workspace branch that is not on it; a conflict left here prints `git merge --continue`, one aborted elsewhere prints `cd <worktree> && wsx land <branch>`.
- `docs/json/land.v1.schema.json` pinned (`ae4fe7919b945c607cbc58965b7a2198ae48da8e`); land cases (merged, up_to_date, refused, not_configured) in both exhaustive contract tests; README row.

## TDD Gate Compliance

- RED 1 `ff14286`, GREEN 1 `18016b8`; RED 2 `76e19b5`, GREEN 2 `36607d3`. Each GREEN descends from its RED.
- RED 1: `contract::land_merges_a_branch_made_before_the_last_sync`, exit 100, `RED_EVIDENCE_OK` (`target/gsd/08-08-red-evidence.json`). It failed on the exit-code check, left `Some(2)` right `Some(0)`: `wsx: unknown command land`. The other two task 1 subjects failed the same way, each exit 100.
- RED 2: `contract::land_of_a_branch_with_no_own_commits_moves_nothing`, exit 100, `RED_EVIDENCE_OK` (`target/gsd/08-08-red-evidence-2.json`). It failed on the exit-code check, left `Some(6)` right `Some(0)`: with no up-to-date check, the merge step ran on a branch the workspace already contained and reported it as unverified.
- Other task 2 subjects at RED: `land_reads_only_the_branch_ref` exit 100 (wsx exit 6 for 1, an empty read error); `land_refuses_the_integration_branch` exit 100 (kind `not_from_workspace` for `protected_branch`); `land_with_at_minus_one_is_a_usage_error` exit 100 (wsx exit 6 for 2). `land_refuses_a_dirty_workspace_worktree`, `land_leaves_a_conflict_in_the_workspace_worktree`, `land_aborts_its_own_conflict_when_run_elsewhere` and `land_accepts_a_criss_cross_branch_with_one_workspace_base` already passed on task 1's merge step (exit 0).
- Mutation record 1: with `ConflictPolicy::LeaveInPlace` swapped in, `land_aborts_its_own_conflict_when_run_elsewhere` exited 100 (`aborted` false for true); restored, it exited 0; `git diff --quiet src` held after the restore.
- Mutation record 2: with only the first merge base kept, `land_accepts_a_criss_cross_branch_with_one_workspace_base` exited 100 (wsx exit 1, `not_from_workspace`); restored, it exited 0; `git diff --quiet src` held after the restore. The test also asserts the two merge bases are exactly the `origin/develop` tip and the workspace's own commit, so the history really is criss-cross.

## Verification

- Task 1 gate: the three task 1 tests, `every_command_prints_one_json_object`, `every_command_output_matches_its_schema`, `a_command_without_a_pinned_schema_is_named`, each by its own `-E 'test(=...)'` command: all exit 0.
- Task 2 gate: the eight task 2 tests, each alone: all exit 0.
- `scripts/check.sh all`: exit 0, last log line `==> check.sh: all OK` (1412 tests run, 1412 passed, 42 skipped; `target/gsd/08-08-all.log`).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] IF-02 registry requires a no-agent-files run for every command**
- **Found during:** Task 1 GREEN (the `registry::` IF-02 tests named `land`)
- **Fix:** `Action::LandWorktree` in the harness adapters (Rust: `wsx land <branch>`; oracle: not implemented) and the Rust-only scenario `worktree::land_no_gsd_repo`: a branch made by hand from `origin/develop`, refused in both the no-GSD and devflow layouts, `no_change(1)`, stderr pinned to `that is not on origin/develop`.
- **Files modified:** tests/harness/action.rs, rust.rs, oracle.rs, registry.rs, worktree.rs
- **Commit:** 18016b8

**2. [Rule 2 - Missing] docs/json/README.md lists the land schema**
- **Commit:** 18016b8

**3. [Rule 2 - Missing] land_cases covers up_to_date**
- **Issue:** The plan's land_cases had merged, refused and a failure; the schema's up_to_date branch would have gone unvalidated.
- **Fix:** An up_to_date case in both exhaustive contract tests.
- **Commit:** 36607d3

**4. Operand validation moved to task 2**
- The plan lists `run_land`'s `git::is_branch_name` check in both tasks. It went in task 2 so that `land_with_at_minus_one_is_a_usage_error` failed at RED.

## Self-Check: PASSED

- FOUND: src/worktree/land.rs, docs/json/land.v1.schema.json
- FOUND in HEAD's history: ff14286, 18016b8, 76e19b5, 36607d3
