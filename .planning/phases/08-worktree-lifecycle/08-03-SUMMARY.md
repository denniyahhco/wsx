---
phase: 08-worktree-lifecycle
plan: 03
subsystem: model
tags: [rust, git, for-each-ref, workspace-branch-inference, refs-wsx-new]

requires:
  - phase: 08-worktree-lifecycle
    provides: "08-01: harness and Scratch fixtures with maintenance off"
provides:
  - "model::NEW_RECORD_PREFIX = b\"refs/wsx/new/\""
  - "model::resolve(repo, git) and model::workspace_branch(repo, git) read the recorded set from their own single for-each-ref listing"
  - "check, the pre-push guard and sync infer the workspace branch with recorded branches left out"
affects: [08-worktree-lifecycle wsx new, 08-11 wsx rm record deletion]

actuals:
  tokens: 5800
  tasks: 2
  commits: 3
plan_head_before: 1a8b968d92146d78005201e583068ab2adf5e8c1
plan_head_after: 15ba66a

tech-stack:
  added: []
  patterns:
    - "Records under refs/wsx/new/ are listed in the same for-each-ref child as the candidates, only when wsx.sourceBranch is unset"

key-files:
  created: []
  modified:
    - src/model/mod.rs
    - src/check/mod.rs
    - src/guard/mod.rs
    - src/sync/mod.rs
    - tests/harness/contract.rs

key-decisions:
  - "A record names its branch by short name only; resolve does not compare the record's commit with the branch (RESEARCH A5 not adopted), so a stale record hides a same-named branch until wsx rm deletes it"
  - "model::workspace_branch (sync's fallback after a failed resolve) also drops its recorded parameter and reads records through the shared workspace_patterns, so it keeps answering the candidate resolve would infer"

patterns-established:
  - "Recorded set: short names under NEW_RECORD_PREFIX, stripped byte for byte, built inside candidates() from the listing"

requirements-completed: [WTREE-05]

coverage:
  - id: D1
    description: "wsx check infers the workspace branch with a branch recorded under refs/wsx/new/ left out"
    requirement: "WTREE-05"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::check_skips_a_recorded_workspace_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::check_lists_an_unrecorded_second_candidate"
        status: pass
    human_judgment: false
  - id: D2
    description: "A record under personal/ hides its branch; a record without its branch changes no candidate"
    requirement: "WTREE-05"
    verification:
      - kind: unit
        ref: "src/model/mod.rs#model::tests::recorded_personal_branch_is_not_a_candidate"
        status: pass
      - kind: unit
        ref: "src/model/mod.rs#model::tests::record_without_its_branch_changes_no_candidate"
        status: pass
    human_judgment: false
  - id: D3
    description: "A record hiding the only candidate makes check exit 3 workspace_candidates"
    requirement: "WTREE-05"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::check_with_its_only_candidate_recorded_finds_no_workspace_branch"
        status: pass
    human_judgment: false
  - id: D4
    description: "With wsx.sourceBranch set, a record of the workspace branch changes nothing the pre-push guard checks"
    requirement: "WTREE-05"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_refuses_a_personal_path_when_the_workspace_branch_has_a_record"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_passes_a_clean_push_when_the_workspace_branch_has_a_record"
        status: pass
    human_judgment: false

duration: 17min
completed: 2026-12-08
status: complete
---

# Phase 8 Plan 03: Recorded set for workspace-branch inference Summary

**resolve lists refs/wsx/new/ in its one for-each-ref child when wsx.sourceBranch is unset and drops every recorded short name from the workspace/ and personal/ candidates; check, the guard and sync call resolve(repo, git)**

## Performance

- **Duration:** about 17 min (start time not captured; first RED run 2026-12-08T20:50:41Z)
- **Completed:** 2026-12-08T21:03:12Z
- **Tasks:** 2
- **Files modified:** 5
- **Working tree:** `/var/home/denniyahh/Github/wsx/.worktrees/phase-08` on branch `feature/phase-08` (recorded before the first commit)

## Accomplishments

- `model::NEW_RECORD_PREFIX` and `workspace_patterns(None)` now list `refs/wsx/new/` beside the two candidate prefixes; `candidates()` builds the recorded set from that same listing. No extra git child: `resolve_spawns_four_git_children_in_its_own_worktree` passes unchanged.
- `resolve` and `workspace_branch` take no recorded set. The three production callers and every test-only caller dropped their empty sets, and the placeholder comment is gone (`rg -n -F 'stays empty until phase 8' src` exits 1).
- A record hiding the only candidate fails closed for check (exit 3, `workspace_candidates`). With `wsx.sourceBranch` set, no record is listed, and the guard's refusal and its clean-push control both hold.

## TDD record

- **RED** (`e3ac87e`): `contract::check_skips_a_recorded_workspace_branch` failed with nextest exit 100 on its exit-code assertion (left `Some(3)`, right `Some(0)`). stderr: "cannot choose a workspace branch: ... several branches qualify: workspace/dev, workspace/other". Evidence `target/gsd/08-03-red-evidence.json` (JUnit `target/nextest/default/junit.xml`, run 20:50:41Z, report 20:50:42Z): `gsd_run check tdd-red-evidence ... --raw --pick verdict` printed **RED_EVIDENCE_OK**. Negative control: the same record with `targetTest` set to a nonexistent name printed `INVALID_RED`. Semantic assessment: the target ran and failed on the planned assertion because the record was not yet read. There was no build, fixture or load fault. The control `check_lists_an_unrecorded_second_candidate` exited 0 at RED.
- **GREEN** (`d2f88a1`): the subject, the control, `resolve_spawns_four_git_children_in_its_own_worktree`, `candidates_sort_across_both_prefixes`, `check_in_an_unconfigured_repo_checks_the_one_candidate` and the rewritten `recorded_branches_are_not_candidates` each exit 0, run one name per command. The tracer gate re-ran these automated checks before Task 2 started.
- **REFACTOR:** none.
- **Task 2 mutation run** (working tree only, `.filter(|_| false)` on the recorded set in `candidates`):
  - Subjects: `recorded_personal_branch_is_not_a_candidate` exited 100 (panicked in `inferred_model`: several candidates, no model). `check_with_its_only_candidate_recorded_finds_no_workspace_branch` exited 100 (exit-code assertion, left `Some(0)`).
  - Controls: `record_without_its_branch_changes_no_candidate` and the two pre-push tests exited 0.
  - After `git checkout -- src/model/mod.rs` (`git diff --quiet` passed), all five exited 0.
- **Gate:** `scripts/check.sh all` exit 0, last log line `==> check.sh: all OK` (1356 tests run, 1356 passed, 46 skipped; log `target/gsd/08-03-all.log`).

## Task Commits

1. **Task 1: wsx check skips a branch recorded under refs/wsx/new/**: `e3ac87e` (test, RED), `d2f88a1` (feat, GREEN)
2. **Task 2: the recorded set's edges, the lone recorded candidate and the guard**: `15ba66a` (test)

## Files Created/Modified

- `src/model/mod.rs`: NEW_RECORD_PREFIX, record pattern, recorded set inside `candidates`, new `resolve`/`workspace_branch` signatures, test helpers, two new model tests
- `src/check/mod.rs`, `src/guard/mod.rs`, `src/sync/mod.rs`: callers call `model::resolve(repo, git)`; sync's unused `BTreeSet` import removed
- `tests/harness/contract.rs`: five contract tests (two check subject/control, one lone-candidate check, two pre-push)

## Decisions Made

- Stale-record rule as planned: short-name match only, no commit comparison.
- `workspace_branch` follows `resolve` (see deviation 1).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] `model::workspace_branch` also took the recorded set**
- **Found during:** Task 1 GREEN
- **Issue:** The plan's contract listed only `resolve`. But sync's fallback `model::workspace_branch(repo, git, &recorded)` shared the same empty placeholder set. Left alone, it would have named a recorded branch as the workspace branch after a failed resolve.
- **Fix:** Dropped its parameter. It reads records through the shared `workspace_patterns(None)` and `candidates`.
- **Files modified:** src/model/mod.rs, src/sync/mod.rs
- **Verification:** full gate green
- **Committed in:** d2f88a1

**2. [Rule 3 - Blocking] The existing `recorded_branches_are_not_candidates` passed a set to `resolve`**
- **Fix:** It now writes `refs/wsx/new/workspace/feature` with `git update-ref`. Its doc comment drops "until phase 8".
- **Committed in:** d2f88a1

**3. Order in Task 2:** The tests were committed before the mutation run so that `git checkout -- src/model/mod.rs` restored the file exactly. The mutation was never committed.

---

**Total deviations:** 2 auto-fixed (1 bug, 1 blocking), 1 ordering change
**Impact on plan:** No scope added. Deviation 1 keeps sync's fallback consistent with resolve.

## Issues Encountered

- I sourced the GSD resolver markdown file as a shell script, and its fence line started an interactive bash that hung. I killed the three shells I had started by PID and ran the on-PATH `gsd_run` directly. No repository state was affected.

## User Setup Required

None.

## Next Phase Readiness

- `wsx new` (later plans) can write `refs/wsx/new/<branch>`, and inference already honours it. Deleting a stale record falls to `wsx rm` (08-11).

---
*Phase: 08-worktree-lifecycle*
*Completed: 2026-12-08*

## Self-Check: PASSED
