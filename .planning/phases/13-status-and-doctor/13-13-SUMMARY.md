---
phase: 13-status-and-doctor
plan: "13"
subsystem: api
tags: [doctor, git-version, hooks, check, tdd, proptest]
requires:
  - phase: 13-status-and-doctor
    provides: Git::version and GitVersion::unmet (13-02), Git::classify_hooks (13-03), check::run_on (13-12)
provides:
  - doctor::run and doctor::Report, the ordered diagnosis with Finding, Skipped and healthy
  - doctor::report human and json, the lines, verdict and doctor.v1 payload fields
  - record_line and record_json, one rendering of a conflicting hook record for doctor and the installer
  - HookConflict::reason and HOOK_NAMES in the git layer
affects: [13-09, 13-10, 13-11, doctor, install-hooks]
actuals:
  tokens: 10182
  tasks: 3
  commits: 3
commits: 3
plan_head_before: 460ecf2bd2a1e8b89c23a37f30521160f52b6da9
plan_head_after: 4646a71b777622401a0a34e1c2605ca4ab89d118
tech-stack:
  added: []
  patterns: [The rules take a reader they call only when allowed, so a property covers the decision to stop as well as the findings]
key-files:
  created:
    - src/doctor/mod.rs
    - src/doctor/report.rs
  modified:
    - src/cli/mod.rs
    - src/git/config.rs
    - src/git/mod.rs
    - src/git/spawn.rs
    - src/main.rs
key-decisions:
  - "[auto] assemble takes the version and a reader it calls only at or above the floor, so the property tests cover the decision to stop, not only the findings."
  - "[auto] doctor::Report has an integration field the plan does not list, because check's stale-declaration lines name that ref."
  - "[auto] In a bare repository the helper keeps no own worktree while hooks are classified, so a relative GIT_DIR still works; a one-off git -c record is not seen there."
  - "[auto] Add two RED tests for doctor's lines, verdict and JSON, because the plan's three do not cover the renderer or T-13-22."
requirements-completed: [STAT-02]
coverage:
  - id: D1
    description: For any version, registration and check problems, the findings are the ones the input calls for, in one order
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/doctor/mod.rs#problems_keep_one_fixed_order"
        status: pass
    human_judgment: false
  - id: D2
    description: A report is healthy only with a supported Git, an exact registration and no problem, and every skipped check names a finding in it
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/doctor/mod.rs#a_skipped_check_never_reads_as_healthy"
        status: pass
    human_judgment: false
  - id: D3
    description: Below the runtime floor git --version is the only git child and four checks are listed as skipped
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/doctor/mod.rs#an_unsupported_git_runs_nothing_else"
        status: pass
    human_judgment: false
  - id: D4
    description: The lines, verdict and JSON payload follow the report and print no control byte raw
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/doctor/report.rs#the_outputs_follow_the_report"
        status: pass
      - kind: unit
        ref: "src/doctor/report.rs#each_finding_is_named_in_both_outputs"
        status: pass
    human_judgment: false
  - id: D5
    description: The installer judges and reports conflicting records as before
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/install_hooks.rs#registration_respects_exact_keys_and_origins"
        status: pass
    human_judgment: false
duration: 25min
completed: 2026-12-25
status: complete
---

# Phase 13 Plan 13: Doctor's diagnosis Summary

**`doctor::run` reads the Git version, the hook registration and check's judgement of one model, and turns them into one ordered list of findings and skipped checks that is healthy only when both are empty.**

STAT-02 is listed because the plan carries it. It is not complete: no command calls this yet, 13-09 to 13-11 carry it too, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 25 min, about 12 of them two full gate runs
- **Started:** 2026-12-25T04:44Z
- **Completed:** 2026-12-25T05:10Z
- **Tasks:** 3
- **Files modified:** 7

## Accomplishments

- Below the floor the reader is never called: the report holds the unmet requirements and four checks blocked by `git_runtime`.
- Divergence findings are check's own `Problem` values, rendered by check's own `problem_line` and `problem_json`.
- A conflicting hook record has one line and one object, used by doctor and by `wsx install-hooks`. Neither can show a value, since `HookRecord` has none.

## Task Commits

1. **Task 1: Share the installer's hook wording and record object** - `c291e85` (refactor)
2. **Task 2: RED, the order, the skip rule and the unsupported Git** - `03f12bc` (test)
3. **Task 3: GREEN, assemble and render the diagnosis** - `4646a71` (feat)

No refactor commit was needed after GREEN.

## TDD evidence

Each test ran alone and exited 100 with one failed test. Each verdict is `RED_EVIDENCE_OK`.

| Record under `.gsd/tdd-evidence/13-13/` | Why it failed |
|---|---|
| `red-problems_keep_one_fixed_order.json` | Git 2.52.0: no finding from the stub, against both requirements. |
| `red-a_skipped_check_never_reads_as_healthy.json` | Git 2.52.0: the stub is healthy. The first clause failed; the later ones did not run. |
| `red-an_unsupported_git_runs_nothing_else.json` | The stub returned `GitTooOld` instead of a report. The call log and the control did not run. |
| `red-the_outputs_follow_the_report.json` | The stub's verdict is empty while its report is healthy. |
| `red-each_finding_is_named_in_both_outputs.json` | The stub prints no line. The verdict and JSON comparisons did not run. |

The three properties run 2048 cases each. After GREEN, each change below was made alone, all five doctor tests run (exit 100 each time), and the file restored:

| Mutation | Tests that fail |
|---|---|
| `healthy` ignores skipped checks | `each_finding_is_named_in_both_outputs` |
| `healthy` ignores findings | `a_skipped_check_never_reads_as_healthy`, `the_outputs_follow_the_report` |
| Hooks classified before the version is judged | `an_unsupported_git_runs_nothing_else` |
| No stop below the floor | the three tests of `src/doctor/mod.rs` |
| Divergence before hooks | `problems_keep_one_fixed_order` |
| Hook conflict dropped | `problems_keep_one_fixed_order`, `a_skipped_check_never_reads_as_healthy` |
| Stale declarations dropped | the same two |
| `blocked_by` names no finding | `a_skipped_check_never_reads_as_healthy`, `an_unsupported_git_runs_nothing_else` |
| One skipped check left out | the same two |
| `found` is the parsed version | `problems_keep_one_fixed_order`, `an_unsupported_git_runs_nothing_else` |
| Version printed raw | `the_outputs_follow_the_report` |
| Record origin printed raw | both tests of `src/doctor/report.rs` |
| Skipped checks not printed | both |
| Verdict judged by findings alone | `each_finding_is_named_in_both_outputs` |

The first and last mutations fail one test only. No run gives a report with a skipped check and no finding, so that test builds one; its case was added with GREEN.

## Verification

- Every test the plan names exited 0, each run by its own command, as did the two added ones.
- `scripts/check.sh all` exited 0 on the Task 1 tree (2030 passed, 27 skipped) and on the Task 3 tree (2035 passed, 27 skipped).
- The installer's stdout and stderr were compared byte for byte between the installed `wsx` and this build, with and without `--json`, on a partial, a repeated, a foreign and an other-origin record: identical, exit 1 each. This ran on both trees.
- `src/doctor` names no version number outside its tests, and `spawn.rs` and `config.rs` hold no expectation naming 13-13.

## Decisions Made

- [auto] `assemble` takes the version and a reader, and calls the reader only at or above the floor.
- [auto] `Report::integration` was added; it is not in the JSON.
- [auto] A hook conflict prints its finding line and then one indented line per record.
- [auto] In a bare repository the hooks are classified with the helper as `Git::for_repo` builds it, with no own worktree. See the deviation below.

## Deviations from Plan

**1. [Rule 1 - Bug] The git dir of a bare repository is not the helper's own worktree**
- **Found during:** Task 3
- **Issue:** The plan says the directory is the helper's own worktree in both cases. `Git::for_repo` sets none for a bare repository. By reading the code, setting one would hand a relative `GIT_DIR` to a child that runs inside the git dir, where it names nothing.
- **Fix:** The helper is used unchanged. The cost: records given for one run through `git -c` are not seen in a bare repository.
- **Files modified:** src/doctor/mod.rs
- **Verification:** A temporary test, not kept: a bare clone, with and without a relative `GIT_DIR`, was classified and reached the model, which gave its usual missing integration error.
- **Committed in:** `4646a71`

**2. [Rule 2 - Missing Critical] Tests for the renderer**
- **Found during:** Task 2
- **Issue:** The plan's three tests pass with a verdict that says healthy for a skipped check, or with a version printed raw (T-13-22).
- **Fix:** Two tests in `src/doctor/report.rs`, in the same RED commit, each with its own record.
- **Files modified:** src/doctor/report.rs
- **Verification:** The mutation table above.
- **Committed in:** `03f12bc`, `4646a71`

**3. The record's line is shared too.** Task 1 shares the wording and the object. Task 3 also moved the installer's record line to `record_line`, so `src/cli/mod.rs` changed in that commit.

**Total deviations:** 2 auto-fixed (1 bug, 1 missing critical) and 1 small extension
**Impact on plan:** All in files the plan lists. No scope added.

## Issues Encountered

- `HookConflict` is now re-exported from `src/git/mod.rs` for tests only, since no shipped code outside the git layer names it.

## Not verified

- **The exit code.** 13-09 takes it from `Report::healthy`; nothing here runs as a command.
- **`cargo mutants`.** It was not run: a host hook routes it to another machine. The mutations above were made by hand.
- **Check's notices.** Doctor does not print check's staleness line, its unconfigured notice, or its advice to run `wsx sync` first. The plan asks for none of them.
- **The pinned container.** Only the host gate ran; 13-11 runs both.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-09 can call `doctor::run`, `report::human` and `report::json`, take the exit class from `Report::healthy`, and remove the expectation on `mod doctor;` in `src/main.rs`.
- 13-10: `Readings` always holds check's report. A missing base ref needs it to be optional, so that the registration is still reported.

## Self-Check: PASSED

The two new files, the five modified files and the five RED records exist, and the three task commits are ancestors of HEAD.
