---
phase: 13-status-and-doctor
plan: "08"
subsystem: api
tags: [status, landed-check, merged, shallow, timeout, json-schema, tdd]
requires:
  - phase: 13-status-and-doctor
    provides: status::Worktree with the branch tip and its record (13-06); worktree::landed::check_sharing and IntegrationPatches (13-05)
provides:
  - merged, landed and not_judged on each worktree of status.v1 and in the human report
  - status::Judgement and status::NotJudged, one judgement per branch
affects: [13-11, status]
actuals:
  tokens: 10958
  tasks: 3
  commits: 6
commits: 6
plan_head_before: bf1f143b16f191340b6533566c69577667d1a91e
plan_head_after: 7b0fcead1370422017b8ad12ad8b6e991bcd666a
tech-stack:
  added: []
  patterns: [A check passed as a function argument, so error handling is tested without waiting for a deadline; a schema oneOf that forbids mixing a verdict and a reason]
key-files:
  created: []
  modified:
    - src/status/mod.rs
    - src/status/report.rs
    - src/worktree/mod.rs
    - docs/json/status.v1.schema.json
    - tests/harness/contract.rs
key-decisions:
  - "[auto] The human report gives merged and landed on a line of their own under each worktree, because the worktree's line already holds its path, branch and flags."
  - "[auto] A method name is printed for a person with spaces for underscores, from Landed::kind, so status holds no method name of its own."
  - "[auto] A timeout in either the merged or the landed check leaves the branch not judged, since D-28 judges the pair together."
requirements-completed: [STAT-01]
coverage:
  - id: D1
    description: For eight histories status and wsx rm give the same merged and landed answer, with the same method name
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_landed_agrees_with_rm"
        status: pass
    human_judgment: false
  - id: D2
    description: No branch, an unborn branch and a branch with no record have merged and landed null with one reason, and the schema refuses any mix
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_landed_agrees_with_rm"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
    human_judgment: false
  - id: D3
    description: In a real depth-1 clone status exits 0 and gives the branch no verdict, with the reason shallow_history
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_in_a_shallow_repo"
        status: pass
    human_judgment: false
  - id: D4
    description: A timed-out check marks only its branch and any other failure fails the run
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/status/mod.rs#a_timed_out_check_marks_only_its_branch"
        status: pass
      - kind: unit
        ref: "src/status/mod.rs#another_check_failure_fails_the_run"
        status: pass
    human_judgment: false
  - id: D5
    description: Each branch is judged once however many worktrees hold it, and a run reads the integration's patches once per merge base
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/status/mod.rs#each_branch_is_judged_once_and_alone"
        status: pass
      - kind: unit
        ref: "src/status/mod.rs#integration_patches_are_read_once"
        status: pass
    human_judgment: false
duration: 23min
completed: 2026-12-25
status: complete
---

# Phase 13 Plan 08: Merged and landed state in status Summary

**`wsx status` says of each branch wsx made whether it is merged and by which method it landed, from the two checks `wsx rm` asks, and otherwise gives one reason it was not judged.**

STAT-01 is listed because the plan carries it. It is not complete: later Phase 13 plans carry it too, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 23 min, about 7 of it one full gate run
- **Started:** 2026-12-25T05:12Z
- **Completed:** 2026-12-25T05:36Z
- **Tasks:** 3
- **Files modified:** 5

## Accomplishments

- Each worktree has `merged`, `landed` and `not_judged`. The schema allows both halves with no reason, or a reason with neither half.
- Both checks run even when the first says no. A branch that landed upstream without `wsx land` reads `merged` false and `landed` `content`.
- A branch is judged once, at its first worktree, and one `IntegrationPatches` serves the run.
- In a shallow repository neither check runs. A worktree without a branch, a commit or a record keeps its own reason there.
- The human report adds a line under each worktree, such as `merged, landed (squash)` or `not judged: the history is shallow`.

## Task Commits

1. **Task 1: Judge merged and landed once per recorded branch** - RED `12bc84b` (test), GREEN `4224d9c` (feat)
2. **Task 2: Say not judged in a shallow repository** - RED `74f4e22` (test), GREEN `23d65e7` (feat)
3. **Task 3: Contain a timed-out check to its branch** - RED `1528ad7` (test), GREEN `7b0fcea` (feat)

## TDD evidence

Each RED test ran alone and exited 100 with one failed test. All three verdicts are `RED_EVIDENCE_OK`.

| Record under `.gsd/tdd-evidence/13-08/` | Why it failed |
|---|---|
| `red-status_landed_agrees_with_rm.json` | Status exited 0, then the first history's entry had no `merged` |
| `red-status_in_a_shallow_repo.json` | The full clone passed; the depth-1 clone got `merged` false and `not_landed` from its cut-off history |
| `red-a_timed_out_check_marks_only_its_branch.json` | The second branch's timeout came back as the run's error |

The other two tests of Task 3 passed from the start, as planned. No refactor commit was needed.

Each mutation was made alone, the named test run (exit 100 each time), and the file restored to its exact earlier content:

| Mutation | Result |
|---|---|
| Every check error read as `TimedOut` | `another_check_failure_fails_the_run`: a list of judgements, not the check's `GitFailed` |
| A fresh `IntegrationPatches` per branch | `integration_patches_are_read_once`: 2 whole-range diffs, expected 1 |
| The landed check skipped when not merged | `status_landed_agrees_with_rm`: `upstream_only` gives `not_landed`, expected `content` |
| An unrecorded branch judged with its tip as the record | same test: `feature/looks-new` reads merged with `no_changes` |
| Judgements not kept by branch | `each_branch_is_judged_once_and_alone`: 2 checks of one branch, expected 1 |

Pinned schema blob: `bb50b6e623e1489d6288c91d5440f03cdb0c4788`, replacing `56ea3deb513b89ad886f3867159f999cef79c41f`.

## Verification

- Every test the plan names exited 0, each run by its own command.
- `scripts/check.sh all` exited 0 on the Task 3 tree: 2041 passed, 27 skipped.
- By hand in this repository: exit 0, and the workspace branch is not judged because it has no record.
- `src/status` holds none of the five method names as a string.

## Decisions Made

- [auto] The human report gives merged and landed on a line of their own.
- [auto] Method names are printed with spaces, from `Landed::kind`.
- [auto] A timeout in either half leaves the branch not judged, the plan's stated assumption.

## Deviations from Plan

**1. Two `NotJudged` variants came with the tasks that use them**
- **Found during:** Task 1
- **Issue:** The plan adds all five in Task 1. `ShallowHistory` and `TimedOut` would have been dead code there, which clippy refuses.
- **Fix:** Each was added in its own task. The schema named all five from Task 1, so it was pinned once.

**2. Tests beyond the plan**
- An eighth history, landed upstream and not merged. Without it, skipping the second check passes.
- The property `status::tests::each_branch_is_judged_once_and_alone`. It came with GREEN, so it has a mutation and no RED record.

**Total deviations:** 2, none changing behaviour the plan names.
**Impact on plan:** None on scope. Every file is one the plan lists.

## Issues Encountered

- `status_prints_its_report_on_stdout` and `status_matches_cuts_by_recorded_source` pinned the human lines of 13-01 and 13-06. Both now expect the new line.
- RESEARCH measured the landed check exiting 6 in a depth-1 clone. In this plan's clone it gave a verdict instead, so the outcome depends on the history. That supports D-24 and changes nothing in it.

## Not verified

- **A real deadline.** The timeout tests inject the error. No test makes a git child of status run into its limit.
- **Which half timed out.** Both halves sit behind the one injected check, so that either one counts is from reading the code.
- **A worktree in the middle of a rebase.** By the code it has no branch and reads `no_branch`, while `wsx rm` counts it as holding the branch.
- **A branch wsx made that no worktree holds.** Status lists worktrees, so such a branch is not shown or judged.
- **A grafted repository with a recorded branch.** The plan keeps it judged as before; no test here covers it.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-11 documents the three fields, the five reasons and that a branch without a worktree is not listed.

## Self-Check: PASSED

The five modified files and the three RED records exist, and the six task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-25*
