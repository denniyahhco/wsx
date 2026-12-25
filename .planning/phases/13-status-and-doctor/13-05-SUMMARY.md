---
phase: 13-status-and-doctor
plan: "05"
subsystem: api
tags: [landed-check, patch-id, status, rm, performance, tdd]
requires:
  - phase: 08-worktree-lifecycle
    provides: worktree::landed::check, the landed verdict wsx rm uses
provides:
  - worktree::landed::check_sharing, the landed check with a value shared across the branches of one run
  - worktree::landed::IntegrationPatches, the integration patches kept by integration tip and merge base
affects: [13-06, status]
actuals:
  tokens: 3163
  tasks: 2
  commits: 2
commits: 2
plan_head_before: e63a658a8b3a47730a04fb9df3ef54b6dbfe773d
plan_head_after: e350b90d74016abc6b534542df31b69c3c54bf99
tech-stack:
  added: []
  patterns: [A caller-owned map passed by mutable reference to share one costly git read across a run]
key-files:
  created: []
  modified:
    - src/worktree/landed.rs
key-decisions:
  - "[auto] The verdict test reverts the first branch's landed change and has a later branch make it again, so using one range for the other branch gives a wrong verdict in either judging order, including a false landed."
requirements-completed: [STAT-01]
coverage:
  - id: D1
    description: Two branches with one merge base cost one diff of the integration range when judged with a shared value, and two when judged by check
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/worktree/landed.rs#branches_with_one_merge_base_read_the_integration_once"
        status: pass
    human_judgment: false
  - id: D2
    description: Branches with different merge bases get the verdicts check gives them alone, in both judging orders
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/worktree/landed.rs#sharing_gives_each_branch_its_own_verdict"
        status: pass
    human_judgment: false
  - id: D3
    description: wsx rm still removes a squash-landed branch after a later upstream edit
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#rm_removes_a_squash_landed_branch_after_a_later_upstream_edit"
        status: pass
    human_judgment: false
duration: 13min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 05: Integration patches shared by merge base Summary

**`worktree::landed::check_sharing` judges many branches for one integration diff per merge base, keyed by integration tip and merge base, and `check` calls it with a fresh value so `wsx rm` is unchanged.**

STAT-01 is listed because the plan carries it. It is not complete: later Phase 13 plans carry it too, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 13 min, about 8 of it one full gate run
- **Started:** 2026-12-25T03:32Z
- **Completed:** 2026-12-25T03:44Z
- **Tasks:** 2
- **Files modified:** 1

## Accomplishments

- `IntegrationPatches` maps (integration tip, merge base) to the patches of that range, filled on first use.
- Each branch still asks git for its own merge base. A branch without one gets no patches, and nothing is stored for it.
- `check` keeps its five arguments. `src/worktree/rm.rs` is not edited.

## Task Commits

1. **Task 1: RED, two branches with one merge base read the range once** - `1718b8a` (test)
2. **Task 2: GREEN, key the patches by integration tip and merge base** - `e350b90` (perf)

## TDD evidence

| Record | Why it failed |
|---|---|
| `.gsd/tdd-evidence/13-05/red-branches_with_one_merge_base_read_the_integration_once.json` | The count of whole-range `diff-tree` calls was 2, not 1. The control before it passed: `check` makes 2 for the same two branches. |

The test ran alone and exited 100. The verdict is `RED_EVIDENCE_OK`. `sharing_gives_each_branch_its_own_verdict` passed from the start, as planned.

After GREEN, the map was keyed by the integration tip alone, and the file restored afterwards:

| Judging order under the mutation | Failing assertion in `sharing_gives_each_branch_its_own_verdict` |
|---|---|
| Older branch first (the test as written) | `redone judged with older first`: `Landed(Squash)`, expected not landed on `a.txt` |
| Older branch last (the test's two orders swapped for this run) | `older judged with older last`: not landed on `a.txt`, expected `Landed(Squash)` |

The first is the harmful direction: unlanded work called landed. The once-only test still passed under the mutation, so only the verdict test guards the key.

## TDD Gate Compliance

The GREEN commit is `perf(13-05)`, the type the plan names. The phase's TDD review looks for `feat` or `fix`, so it may report this plan's GREEN as missing. `e350b90` descends from the RED commit `1718b8a`.

## Verification

- The three named tests exited 0, each run by its own command.
- `scripts/check.sh all` exited 0 on the committed tree: 2026 passed, 27 skipped.

## Decisions Made

- [auto] The verdict test compares whole verdicts, commits included, with written-out expected values, for `check` and for the shared call. Comparing only the two calls would prove little, since one calls the other.
- [auto] No property test. Each case needs a repository with several branches and about a second of git processes.

## Deviations from Plan

None in the code. The test module's `verdict` helper was split so the new tests can reuse its setup; no existing test was edited.

## Issues Encountered

None.

## Not verified

- **The integration tip in the key.** No test judges two models with one shared value, so a key of the merge base alone would pass the tests.
- **A failed read storing nothing.** By reading the code: the entry is filled only after both git calls succeed.
- **The time saved.** The tests count git calls. The 496 of 807 ms figure is from RESEARCH and was not measured again.
- **Memory.** A run holds the diff text of every range it read until the shared value is dropped, one per merge base.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Status can make one `IntegrationPatches::default()` per run and pass it to `check_sharing` for each recorded branch. `mod landed` is still private to `worktree`, so it needs exposing first.

## Self-Check: PASSED

The modified file and the RED record exist, and both task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
