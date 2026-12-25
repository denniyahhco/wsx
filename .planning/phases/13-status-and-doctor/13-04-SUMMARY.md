---
phase: 13-status-and-doctor
plan: "04"
subsystem: api
tags: [cut-record, git-refs, status, guard, tdd]
requires:
  - phase: 09-pr-cut-replay
    provides: the version 1 cut record under refs/wsx/cut
  - phase: 11-commit-guard-and-hook-installation
    provides: the commit guard's strict read of one cut record
provides:
  - cut::record::read_record, the strict read of one record, used by the commit guard
  - cut::record::read_all, every record in byte order of the PR branch, or the broken one as an error
  - cut::record::RecordedCut, the PR branch, source and source tip of one cut
affects: [13-06, status]
actuals:
  tokens: 5638
  tasks: 3
  commits: 3
commits: 3
plan_head_before: 20c2826eb02da005aeeb3ad142b6d7a1cd1ca0a6
plan_head_after: b221fcc696122fe416a6a40748214b226b549819
tech-stack:
  added: []
  patterns: [A git ref listing joined with a sweep of the loose files it leaves out]
key-files:
  created: []
  modified:
    - src/cut/record.rs
    - src/guard/pre_commit.rs
    - src/model/mod.rs
key-decisions:
  - "[auto] Split read_all after git's listing (read_listed_and_loose), so a test can pass a listing older than the records: git already sorts what it lists, so no other case needs the sort."
requirements-completed: [STAT-01]
coverage:
  - id: D1
    description: The commit guard refuses every broken cut record as before, through the shared read
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#pre_commit_refuses_personal_paths_on_shared_and_cut_branches"
        status: pass
    human_judgment: false
  - id: D2
    description: A garbage, empty, dangling, symbolic, missing-object, tree, malformed or unknown-version record fails the read of all records by name
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/cut/record.rs#every_broken_record_fails_the_read"
        status: pass
    human_judgment: false
  - id: D3
    description: No record directory reads as no records, and intact records come back in byte order, loose, packed or made since the listing
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/cut/record.rs#intact_records_are_read_in_name_order"
        status: pass
    human_judgment: false
  - id: D4
    description: A leftover lock file is no record and does not fail the read
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/cut/record.rs#a_leftover_lock_file_is_no_record"
        status: pass
    human_judgment: false
duration: 21min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 04: Strict read of every cut record Summary

**`cut::record::read_all` returns every cut record or fails naming the broken one, including the corrupt, empty and dangling records `git for-each-ref` leaves out, and the commit guard uses the same strict read.**

STAT-01 is listed because the plan carries it. It is not complete: later Phase 13 plans carry it too, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 21 min, more than half of it two full gate runs
- **Started:** 2026-12-25T03:09Z
- **Completed:** 2026-12-25T03:30Z
- **Tasks:** 3
- **Files modified:** 3

## Accomplishments

- `read_record` is the guard's `cut_recorded`, moved with its helper. It returns the parsed record; the guard keeps only whether there is one.
- `read_all` reads each listed record by its id, then reads by name every loose file under the common dir's `refs/wsx/cut` that git did not list.
- The `cut_record_invalid` message says wsx "refuses rather than guess" and no longer mentions a commit. Its three recovery commands are unchanged.

## Task Commits

1. **Task 1: Move the guard's strict record read into cut::record** - `af7ce4c` (refactor)
2. **Task 2: RED, the records git's listing hides** - `0a30086` (test)
3. **Task 3: GREEN, sweep the loose record files** - `b221fcc` (feat)

## TDD evidence

| Record | Why it failed |
|---|---|
| `.gsd/tdd-evidence/13-04/red-every_broken_record_fails_the_read.json` | The garbage record: `Ok` with the intact record alone against `CutRecordInvalid`. The control read before it passed; the seven later cases did not run. |

The test ran alone and exited 100 with one failed test. The verdict is `RED_EVIDENCE_OK`. The other two tests passed over the listing alone, as planned.

After GREEN, the code was broken in each of these ways, the three tests run one by one, and the file restored:

| Mutation | Result |
|---|---|
| Return the list unsorted | `intact_records_are_read_in_name_order` fails: `a-b`, then `z\xe9` ahead of `a/b` |
| Drop the ref-name check | `a_leftover_lock_file_is_no_record` fails: "Reference name cannot end with '.lock'" for `refs/wsx/cut/x.lock` |
| Do not descend into directories | the broken-record test fails on garbage, the order test on the missing nested names |
| Ignore a listed record's symref | the broken-record test fails on the symbolic record, read as a second cut |
| Drop the error of a swept record | the broken-record test fails on garbage |

## Verification

- The four named tests exited 0, each run by its own command. The guard's test was not edited and also passed before the move.
- The Task 1 search exited 0: `read_record` is in `src/cut/record.rs` and the guard defines neither old function.
- `scripts/check.sh all` exited 0 on the Task 1 tree (2021 passed, 27 skipped) and on the Task 3 tree (2024 passed, 27 skipped).

## Decisions Made

- [auto] `read_all` is the listing followed by a private `read_listed_and_loose`. git sorts its own listing, so records it lists cannot show that the sort matters. The order test passes an empty listing, as if every record had been made since, and the sweep then supplies them all.
- [auto] No property test. Each case needs a repository and several git processes, and the broken shapes are a short list tested one by one.

## Deviations from Plan

- The private split above, and one assertion added to the order test in Task 3 for it. Without them the planned "unsorted" mutation would have survived.

## Issues Encountered

- A one-off script to measure git on odd entries was refused by the permission check and was not run another way. The two cases it would have settled are the first two under Not verified.

## Not verified

- **A symlinked directory under `refs/wsx/cut`.** The walk does not enter one, as planned (T-13-10), and no test covers it. If git reads refs through such a link, a broken record behind it would still be left out of the read.
- **A broken entry in `packed-refs`,** such as an all-zero id. The sweep covers loose files only (D-26). If git leaves such an entry out of its listing, the read does not find it.
- The read from a linked worktree. The walk uses `Repo::common_dir`, by reading the code.
- The error for a directory that cannot be listed, and a record deleted during the read.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-06 can call `record::read_all` and removes the two `expect(dead_code)` marks, on `read_all` and `RecordedCut`.

## Self-Check: PASSED

The three modified files and the RED record exist, and the three task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
