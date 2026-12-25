---
phase: 13-status-and-doctor
plan: "12"
subsystem: api
tags: [check, git, rev-list, status, tdd, proptest]
requires:
  - phase: 05-divergence-check-and-command-contract
    provides: check::run, its report and the staleness line
provides:
  - check::run_on, the check's judgement of a model another command resolved
  - report::staleness_line without a command name, pub(crate)
  - Repo::count_ahead_behind and CommitCounts, ahead and behind as git counts them
affects: [13-01, 13-13, status, doctor]
actuals:
  tokens: 4567
  tasks: 3
  commits: 3
commits: 3
plan_head_before: 2a494d7f6d974213b3843b21887bcb95ea2dfdc6
plan_head_after: 36fbaec1cc05c7b8294c0dde01f57a9c68e11501
tech-stack:
  added: []
  patterns: [One resolved model per run passed into the evaluation, Strict parser for a git child's answer with a byte-level oracle in its property test]
key-files:
  created: []
  modified:
    - src/check/mod.rs
    - src/check/report.rs
    - src/git/range.rs
key-decisions:
  - "[auto] Add a third RED test, ahead_behind_counts_ignore_a_replace_ref, because threat T-13-26 had no failing control in the plan's two tests."
requirements-completed: [STAT-01, STAT-02]
coverage:
  - id: D1
    description: The check's evaluation runs on a model resolved by its caller, and wsx check prints what it printed before
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/check/report.rs#staleness_line_names_both_times"
        status: pass
      - kind: unit
        ref: "src/check/report.rs#local_branch_line_says_staleness_does_not_apply"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
    human_judgment: false
  - id: D2
    description: Ahead and behind equal git rev-list --count in each direction, also beside a graft or a shallow file, and ignore a replace ref
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/git/range.rs#ahead_behind_counts_match_git"
        status: pass
      - kind: unit
        ref: "src/git/range.rs#ahead_behind_counts_ignore_a_replace_ref"
        status: pass
    human_judgment: false
  - id: D3
    description: Output of git that is not two decimal counts, a tab and a newline is refused and never read as zero
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/git/range.rs#left_right_counts_round_trip"
        status: pass
    human_judgment: false
duration: 23min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 12: Check evaluation split and git ahead/behind counts Summary

**`check::run_on` judges a model its caller resolved, and `Repo::count_ahead_behind` reports one `git rev-list --left-right --count` answer through a parser that refuses anything but two decimal counts.**

STAT-01 and STAT-02 are listed because the plan carries them. Neither is complete: this plan adds no command, and later Phase 13 plans carry both. REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 23 min, most of it two full gate runs
- **Started:** 2026-12-25T02:15Z
- **Completed:** 2026-12-25T02:39Z
- **Tasks:** 3
- **Files modified:** 3

## Accomplishments

- `check::run` resolves the model and calls `run_on`; no test was edited for the move.
- `staleness_line` is `pub(crate)` and names no command. `human` adds `wsx check: `.
- `count_ahead_behind` takes object ids and keeps git's own graft and shallow files, unlike the other range reads.

## Task Commits

1. **Task 1: Split the check's evaluation from the resolve** - `f5226c0` (refactor)
2. **Task 2: RED, the counts and the strict parser** - `3aded77` (test)
3. **Task 3: GREEN, count through the git binary** - `36fbaec` (feat)

## TDD evidence

Each test ran alone and exited 100 with one failed test. Each record's verdict is `RED_EVIDENCE_OK`.

| Record under `.gsd/tdd-evidence/13-12/` | Why it failed |
|---|---|
| `red-ahead_behind_counts_match_git.json` | Diverged fixture: the stub's 0 and 0 against git's 3 and 1. The equal case and the git-side controls passed first. |
| `red-left_right_counts_round_trip.json` | The stub accepted `+0<TAB>0<LF>`. proptest's first case was the zero pair, so the refusal assertion failed before a non-zero pair came up. |
| `red-ahead_behind_counts_ignore_a_replace_ref.json` | The stub's 0 and 0 against 3 and 1. The control that the replace ref changes plain git's count passed first. |

No refactor commit was needed. The property test runs two properties of 2048 cases each: pairs of counts with 17 malformed variants of each, then arbitrary bytes against a byte-at-a-time oracle.

Each guard was removed in turn, the test run, and the file restored:

| Mutation | Result |
|---|---|
| Hide graft and shallow files from the child | `ahead_behind_counts_match_git` fails at the shallow case (git exits 128) |
| Hide the graft file only | same test fails at the graft case, 3 and 1 against 1 and 1 |
| Swap the operands | same test fails, 1 and 3 against 3 and 1 |
| Drop `--no-replace-objects` | `ahead_behind_counts_ignore_a_replace_ref` fails, 1 and 1 against 3 and 1 |
| Accept a sign | `left_right_counts_round_trip` fails on `+0` |
| Make the newline optional | `left_right_counts_round_trip` fails on the missing newline |

## Verification

- The plan's three Task 1 tests and three Task 3 tests exited 0, run separately, as did the added replace-ref test. Both `git grep` checks exited 0.
- `scripts/check.sh all` exited 0 after Task 1 (2013 passed, 27 skipped) and on the Task 3 tree (2016 passed, 27 skipped).

## Decisions Made

- [auto] Added the replace-ref test. T-13-26 is a high-severity `mitigate` threat, and neither planned test would notice `--no-replace-objects` missing.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] A failing control for the replace-ref mitigation**
- **Found during:** Task 2
- **Issue:** The plan's two tests pass with `NO_REPLACE_OBJECTS` removed.
- **Fix:** Added `git::range::tests::ahead_behind_counts_ignore_a_replace_ref` with its own RED record.
- **Files modified:** src/git/range.rs
- **Verification:** RED on the stub, GREEN after Task 3, and it fails when the option is dropped.
- **Committed in:** `3aded77`

**Total deviations:** 1 auto-fixed (1 missing critical)
**Impact on plan:** One extra test in a planned file. No production scope added.

## Issues Encountered

None.

## Not verified

- `--no-lazy-fetch`, the other half of T-13-26, has no test here. No fixture counts commits in a partial clone.
- The bare-repository path of `count_ahead_behind` is not exercised; it uses the same working-directory rule as `is_shallow`.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-01 can call `check::run_on` and `count_ahead_behind`. It must remove the `expect(dead_code)` on `count_ahead_behind`, which stops compiling cleanly under clippy once the method has a caller.
- `src/git/reads.rs` keeps the gix `ahead_behind` until 13-07.

## Self-Check: PASSED

The three modified files and the three RED records exist, and the three task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
