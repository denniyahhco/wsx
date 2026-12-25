---
phase: 13-status-and-doctor
plan: "01"
subsystem: api
tags: [status, cli, json-contract, git, tdd]
requires:
  - phase: 13-status-and-doctor
    provides: check::run_on, check::report::staleness_line and Repo::count_ahead_behind (13-12)
provides:
  - wsx status and wsx status --json, for the resolved model, git's ahead/behind counts and check's divergence
  - docs/json/status.v1.schema.json, pinned
  - status::run, status::Report and status::History, which 13-06 and 13-08 extend
  - Sinks::report, for a command whose result is its report
affects: [13-06, 13-08, 13-09, 13-10, 13-11, status, doctor]
actuals:
  tokens: 10450
  tasks: 3
  commits: 5
commits: 5
plan_head_before: 831691fb07f3758dd273a3ca7abf025ea3f55072
plan_head_after: 19a9548f70fd5dc1441aec01b331351f43c1a11e
tech-stack:
  added: []
  patterns: [A command whose result is its report prints it through Sinks::report, One JSON renderer for the fields two commands share]
key-files:
  created:
    - src/status/mod.rs
    - src/status/report.rs
    - docs/json/status.v1.schema.json
    - tests/harness/status.rs
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/main.rs
    - src/git/range.rs
    - tests/harness/action.rs
    - tests/harness/contract.rs
    - tests/harness/main.rs
    - tests/harness/oracle.rs
    - tests/harness/registry.rs
    - tests/harness/rust.rs
key-decisions:
  - "[auto] Add two contract tests the plan does not name, for threats T-13-01 (control bytes in a remote name) and T-13-02 (replace refs off on every git child), because none of its tests would notice either mitigation missing."
  - "[auto] The history test grafts the workspace commit instead of develop's root commit, so the graft changes the count and the marker is tested beside a number that differs from the plain one."
requirements-completed: [STAT-01]
coverage:
  - id: D1
    description: wsx status --json gives the branches, tips and remotes git gives, git's own ahead and behind counts, and check's problems, staleness and hooks
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_reports_the_resolved_model"
        status: pass
    human_judgment: false
  - id: D2
    description: Every status outcome prints one object that validates against the pinned status.v1 schema, resolve failures keeping their class and kind
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_prints_one_json_object"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_has_a_pinned_schema"
        status: pass
    human_judgment: false
  - id: D3
    description: Status runs in a repository with no agent files and changes no ref, config entry or file
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/status.rs#status_no_gsd_repo"
        status: pass
      - kind: integration
        ref: "tests/harness/registry.rs#every_command_runs_in_a_repo_without_agent_files"
        status: pass
    human_judgment: false
  - id: D4
    description: A shallow or grafted history is marked beside the counts, in both outputs
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_marks_shallow_and_grafted_history"
        status: pass
    human_judgment: false
  - id: D5
    description: Status exits 0 on a diverged repository where check exits 1
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_exits_zero_with_divergence"
        status: pass
    human_judgment: false
  - id: D6
    description: The report goes to stdout, or to stderr when --json puts the object on stdout
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_prints_its_report_on_stdout"
        status: pass
    human_judgment: false
  - id: D7
    description: Control bytes in a remote name reach the terminal quoted, and every git child runs with replace refs off
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_quotes_control_bytes_in_a_remote_name"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#status_git_children_run_with_replace_refs_off"
        status: pass
    human_judgment: false
duration: 25min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 01: wsx status tracer Summary

**`wsx status` resolves the model once, judges it with `check::run_on`, counts with `git rev-list`, and prints a seven-line report on stdout or one status.v1 object with `--json`, exiting 0 whenever it could report.**

STAT-01 is listed because the plan carries it. It is not complete: worktrees, cuts and landed state come in later plans, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 25 min, about 11 of it two full gate runs
- **Started:** 2026-12-25T03:46Z
- **Completed:** 2026-12-25T04:11Z
- **Tasks:** 3
- **Files modified:** 14

## Accomplishments

- `src/status` evaluates nothing itself. No file under `src/check` changed.
- The report has one line each for the workspace branch, integration branch, base remote, push remote, commit counts, staleness and divergence.
- `history.shallow` and `history.grafted` say when the counts are not the complete history's, and the counts line says so in words.

## Task Commits

1. **Task 1: status for the resolved model** - RED `462a02d` (test), GREEN `1aaba9c` (feat)
2. **Task 2: shallow and grafted history** - RED `b14bfb8` (test), GREEN `90a1684` (feat)
3. **Task 3: exit code and streams** - `19a9548` (test)

## TDD evidence

Each RED test ran alone and exited 100 with one failed test. Both verdicts are `RED_EVIDENCE_OK`.

| Record under `.gsd/tdd-evidence/13-01/` | Why it failed |
|---|---|
| `red-status_reports_the_resolved_model.json` | The exit code was 2, not 0: `status` was an unknown command. |
| `red-status_marks_shallow_and_grafted_history.json` | Status exited 0 in the plain preset, then the object had no `history` field. |

Task 3's tests passed from the start, as the plan says. No refactor commit was needed.

Each mutation was made alone, the named test run (exit 100 each time), and the file restored to its exact earlier content:

| Mutation | Failing assertion |
|---|---|
| Non-empty problems exit 1 in `run_status` | `status_exits_zero_with_divergence`: exit 1 against 0 |
| Report sent through `Sinks::diagnostic` | `status_prints_its_report_on_stdout`: `stderr without --json` holds the report |
| Report on stdout with `--json` too | same test: stdout is not one line |
| `shallow` always false | `status_marks_shallow_and_grafted_history`: `shallow: history` |
| `grafted` always false | same test: `grafted: history` |
| Note dropped from the counts line | same test: `shallow: the history is shallow` |
| Remotes swapped | `status_reports_the_resolved_model`: `origin` against `upstream` |
| Counts swapped | same test: `ahead` 1 against 3 |
| Remote name printed raw | `status_quotes_control_bytes_in_a_remote_name`: a raw ESC on stdout |
| Replace refs left on | `status_git_children_run_with_replace_refs_off`: 8 children without the variable |

Pinned schema blob: `f1dcccc8bb08ac40393ad9d1027b87d919d1ed3e` (Task 1 pinned `d5000807b3e041aaffb8f7f70a5a8286118f7c77`, replaced when `history` was added).

## Verification

- Every test the plan names exited 0, each run by its own command. The tracer's two tests ran again after its commit, before Task 2.
- `scripts/check.sh all` exited 0 after Task 1, and again on the Task 3 tree: 2033 passed, 27 skipped.
- By hand, in a real depth-1 clone of this repository: exit 0, `history.shallow` true, 1 ahead and 1 behind. The full repository gave 1734 ahead and 0 behind three commits earlier, which is the kind of difference the marker warns about.

## Decisions Made

- [auto] Two extra guard tests, described below.
- [auto] The graft in the history test names the workspace commit. The existing `grafted` fixture names `develop`'s root commit, which has no parent to remove, so it changes no count. A fourth case has both markers.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Failing controls for T-13-01 and T-13-02**
- **Found during:** Task 1
- **Issue:** The plan's tests pass with a remote name printed raw, and with replace refs left on for status's git children.
- **Fix:** Added `contract::status_quotes_control_bytes_in_a_remote_name` and `contract::status_git_children_run_with_replace_refs_off`. They were written with the implementation, so they have mutations and no RED record.
- **Files modified:** tests/harness/contract.rs
- **Verification:** Both pass, and each fails under its mutation above.
- **Committed in:** `1aaba9c`

**Total deviations:** 1 auto-fixed (1 missing critical)
**Impact on plan:** Two extra tests in a planned file. No production scope added.

## Issues Encountered

None.

## Not verified

- **One resolve per run (D-23).** Seen in `status::run`, not tested: no test moves a ref between two reads.
- **No fetch and no lock.** The scenario shows no ref, config or file change. The logged git children in one run include no fetch, but no test asserts that.
- **A remote named `none`** reads like an unset one in the human report. The JSON tells them apart.
- **A `core.hooksPath` check could not judge** is in the JSON `hooks` object only. The plan's list of human lines has none for it.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-06 and 13-08 add `worktrees` and `cuts` to `status::Report` and edit status.v1 in place, with a new pin.
- Until 13-11, `docs/json/README.md` has no status row and still says only the verdict line goes to stdout.
- 13-09 adds the old-Git refusal case and 13-10 the runs beside agent files.

## Self-Check: PASSED

The four new files and both RED records exist, and the five task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
