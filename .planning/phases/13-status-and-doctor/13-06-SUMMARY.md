---
phase: 13-status-and-doctor
plan: "06"
subsystem: api
tags: [status, worktrees, cut-record, json-schema, proptest, tdd]
requires:
  - phase: 13-status-and-doctor
    provides: wsx status and status.v1 (13-01), cut::record::read_all (13-04)
provides:
  - status::Report worktrees and cuts, with Worktree, Cut, cuts_of and cut_from
  - status.v1 worktrees[] and cuts[], and their lines in the human report
  - BROKEN_CUT_RECORDS in the contract tests, shared by the guard and status
affects: [13-08, 13-10, 13-11, status]
actuals:
  tokens: 12815
  tasks: 3
  commits: 5
commits: 5
plan_head_before: 489149fe825e3464d4e3ddb32417218707c1cdcd
plan_head_after: 049ab298d99364e006f99269aa736350ee694abb
tech-stack:
  added: []
  patterns: [Worktrees and records are joined through one map of exact full ref names]
key-files:
  created: []
  modified:
    - src/status/mod.rs
    - src/status/report.rs
    - src/cut/record.rs
    - docs/json/status.v1.schema.json
    - tests/harness/contract.rs
key-decisions:
  - "[auto] A corrupt refs/wsx/new record reads as unrecorded, as wsx rm reads it today; 13-11 documents it."
  - "[auto] A worktree whose parent directory is now a file counts as missing in status; sync::worktree_dir_exists still gives an error for it, so sync is unchanged."
  - "[auto] A worktree whose HEAD names a ref outside refs/heads/ is shown with no branch, since no short branch name would be true."
requirements-completed: [STAT-01]
coverage:
  - id: D1
    description: Status lists every worktree in git's order with its branch, state and wsx record, and exits 0 with directories gone
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_lists_every_worktree"
        status: pass
    human_judgment: false
  - id: D2
    description: Cuts are matched to branches by the recorded source byte for byte, and a branch can show both facts
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/status/mod.rs#cuts_match_exactly_their_source"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#status_matches_cuts_by_recorded_source"
        status: pass
    human_judgment: false
  - id: D3
    description: A cut whose PR branch or source is gone is listed and marked
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_lists_a_cut_whose_pr_branch_is_gone"
        status: pass
    human_judgment: false
  - id: D4
    description: Each of eight broken cut record shapes stops status with exit 5, naming the record and reporting nothing else
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_refuses_each_broken_cut_record"
        status: pass
    human_judgment: false
  - id: D5
    description: The human report quotes control bytes in worktree paths and recorded sources
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_quotes_control_bytes_in_a_path_and_a_source"
        status: pass
    human_judgment: false
duration: 16min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 06: Worktrees and cuts in status Summary

**`wsx status` lists every worktree git lists, with its branch and whether wsx made it, and every recorded cut, joined to branches by the recorded source and never by name.**

STAT-01 is listed because the plan carries it. It is not complete: 13-08 and later plans carry it too, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 16 min, 6 of them the full gate
- **Started:** 2026-12-25T04:22:42Z
- **Completed:** 2026-12-25T04:38:05Z
- **Tasks:** 3
- **Files modified:** 5

## Accomplishments

- `worktrees[]` has the ten fields the plan names. `missing` is asked of the disk for every entry, so a locked worktree with no directory shows as missing.
- `cuts[]` holds every record once. Each worktree's `cuts` are `pr_branch` keys into it, and `cut_from` is the source of a recorded PR branch.
- The human report prints a branch's cuts under its worktree, then the cuts whose source no worktree has checked out under `cuts of branches in no worktree:`.
- The guard's table of broken cut records is now `BROKEN_CUT_RECORDS`, used by both tests, with the empty ref file added.

## Task Commits

1. **Task 1: List every worktree** - RED `9037f17` (test), GREEN `7b7b06a` (feat)
2. **Task 2: Match cuts by recorded source** - RED `67f840b` (test), GREEN `299815e` (feat)
3. **Task 3: Fail on any broken cut record** - `049ab29` (test)

## TDD evidence

Each RED test ran alone and exited 100 with one failed test. All three verdicts are `RED_EVIDENCE_OK`.

| Record under `.gsd/tdd-evidence/13-06/` | Why it failed |
|---|---|
| `red-status_lists_every_worktree.json` | Status exited 0, then the object had no `worktrees` field. |
| `red-status_matches_cuts_by_recorded_source.json` | Status exited 0, then the object had no `cuts` field. |
| `red-status_lists_a_cut_whose_pr_branch_is_gone.json` | The same, after the PR branch was deleted. |

The property came with GREEN and Task 3's test passed from the start, both as planned. No refactor commit was needed.

Each mutation was made alone, the named test run (exit 100 each time), and the file restored to its exact earlier content:

| Mutation | Result |
|---|---|
| `cuts_of` compares by prefix | `cuts_match_exactly_their_source`: minimal case one record, PR branch `feature` with source `feature/topic-pr`, asked for branch `feature`: got that cut, expected none |
| `cuts_of` compares lossy text | same test: source `feature/\xff`, asked for `feature/\xfe` |
| A `read_all` error read as no cuts | `status_refuses_each_broken_cut_record`: `malformed` exits 0, not 5 |
| `missing` only when prunable | `status_lists_every_worktree`: the worktree list differs |
| A path below a file left as an error | same test: exit 6, "Not a directory" |
| `recorded` guessed from a `feature/` name | same test: the worktree list differs |
| `source_moved` always false | `status_matches_cuts_by_recorded_source`, after the new commit |
| `pr_branch_exists` always true | `status_lists_a_cut_whose_pr_branch_is_gone` |
| Recorded source printed raw | `status_quotes_control_bytes_in_a_path_and_a_source`: a raw ESC on stdout |
| Worktree path printed raw | same test |

Pinned schema blob: `56ea3deb513b89ad886f3867159f999cef79c41f` (Task 1 pinned `078ca2e919e864dd4c210ea441dfc4bc39c08974`, replaced when the cuts were added).

## Verification

- Every test the plan names exited 0, each run by its own command.
- `scripts/check.sh all` exited 0 on the Task 3 tree: 2030 passed, 27 skipped.
- By hand in this repository: exit 0, one worktree, no cuts.
- No code in `src/status` looks at a `-pr` suffix. The string is only in the property's branch names.

## Decisions Made

- [auto] A corrupt record under `refs/wsx/new/` reads as unrecorded, as the plan chose.
- [auto] A worktree whose HEAD names a ref outside `refs/heads/` is shown with no branch. No test covers it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] A worktree below a path that is now a file failed the run**
- **Found during:** Task 1
- **Issue:** `sync::worktree_dir_exists` gives an error when a parent of the path is a file, so status exited 6. The plan says no missing directory fails the run (D-25).
- **Fix:** Status reads that one error as missing. The shared function, and so sync, is unchanged.
- **Files modified:** src/status/mod.rs, tests/harness/contract.rs
- **Verification:** The fixture has such a worktree, and its mutation above exits 6.
- **Committed in:** `7b7b06a`, the fixture in `9037f17`

**2. [Rule 2 - Missing Critical] A failing control for T-13-14**
- **Found during:** Task 2
- **Issue:** The plan's tests pass with a worktree path or a recorded source printed raw.
- **Fix:** Added `contract::status_quotes_control_bytes_in_a_path_and_a_source`, written with the implementation, so it has mutations and no RED record.
- **Files modified:** tests/harness/contract.rs
- **Verification:** It passes, and fails under both mutations above.
- **Committed in:** `299815e`

**Total deviations:** 2 auto-fixed (1 bug, 1 missing critical)
**Impact on plan:** Both are in planned files. No scope added.

## Issues Encountered

- `status_prints_its_report_on_stdout` (13-01) counted seven lines. It now expects nine: the heading and the main worktree.

## Not verified

- **A branch whose own ref file is corrupt.** git leaves it out of its listing, so, from reading the code, status shows no tip for it and calls it gone as a source or PR branch. The plan covers broken cut records only.
- **One moment for all reads.** The worktrees, the refs and the records come from separate git children. A ref changed between them could give a mixed report.
- **A bare main entry** and a worktree in the middle of a rebase. By the code both show no branch.
- **A non-UTF-8 worktree path** in the report. `json::bytes` and `c_quote` have their own tests for such bytes.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-08 can add the landed and merged state to `status::Worktree`, which already has the branch tip and whether it is recorded, and pins status.v1 again.
- 13-11 documents the new fields, and that a corrupt `refs/wsx/new/` record reads as unrecorded.

## Self-Check: PASSED

The five modified files and the three RED records exist, and the five task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
