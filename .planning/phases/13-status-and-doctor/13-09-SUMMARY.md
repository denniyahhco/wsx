---
phase: 13-status-and-doctor
plan: "09"
subsystem: cli
tags: [doctor, cli, json-schema, git-version, harness, tdd]
requires:
  - phase: 13-status-and-doctor
    provides: doctor::run, Report::healthy and doctor::report (13-13); the status command and its harness arms as the shape to follow (13-01)
provides:
  - wsx doctor [--json], exit 0 only for a healthy report
  - docs/json/doctor.v1.schema.json, pinned
  - Action::Doctor, doctor_cases and the doctor_no_gsd_repo scenario
  - FakeGit in tests/cli.rs, a repository with a git stand-in that logs its calls
affects: [13-10, 13-11, doctor]
actuals:
  tokens: 9551
  tasks: 2
  commits: 3
commits: 3
plan_head_before: 3520728e029bb7746370619de6b1f1504fed68a9
plan_head_after: 3b534ae74e0ab5a5239736b9892accc9522ba0dc
tech-stack:
  added: []
  patterns: [The exit class and the verdict both read Report::healthy, so they cannot disagree]
key-files:
  created:
    - docs/json/doctor.v1.schema.json
    - tests/harness/doctor.rs
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/main.rs
    - tests/cli.rs
    - tests/harness/action.rs
    - tests/harness/contract.rs
    - tests/harness/hooks.rs
    - tests/harness/main.rs
    - tests/harness/oracle.rs
    - tests/harness/registry.rs
    - tests/harness/rust.rs
key-decisions:
  - "[auto] doctor.v1 leaves the text of fix and affects free and closes only kinds, checks and states, so a reworded hint needs no new schema version."
  - "[auto] The divergence case of doctor_cases uses the fixture with every problem kind, so the schema test covers all seven of check's kinds."
requirements-completed: [STAT-01, STAT-02]
coverage:
  - id: D1
    description: With the hooks registered and nothing undeclared, wsx doctor exits 0 with one stdout line, empty stderr and empty problems and skipped arrays
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#doctor_is_quiet_when_healthy"
        status: pass
    human_judgment: false
  - id: D2
    description: A repository without the hooks, or with an undeclared path, exits 1 with that one problem, findings on stderr and the verdict on stdout
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#doctor_is_quiet_when_healthy"
        status: pass
    human_judgment: false
  - id: D3
    description: Git 2.53 and an unreadable version give two compatibility problems, 2.54 one and 2.55 none, and below the floor git --version is the only git child
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/cli.rs#doctor_separates_the_git_diagnoses"
        status: pass
    human_judgment: false
  - id: D4
    description: wsx status on Git 2.54 is refused with exit 6 git_too_old after git --version alone
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/cli.rs#git_compatibility_refuses_before_effects"
        status: pass
    human_judgment: false
  - id: D5
    description: doctor is in COMMANDS at schema version 1 with a pinned schema its output matches
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_has_a_pinned_schema"
        status: pass
    human_judgment: false
  - id: D6
    description: doctor runs in a repository without agent files and changes nothing
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/doctor.rs#doctor_no_gsd_repo::rust"
        status: pass
    human_judgment: false
duration: 18min
completed: 2026-12-25
status: complete
---

# Phase 13 Plan 09: The wsx doctor command Summary

**`wsx doctor` prints one healthy line and exits 0, or names each problem with its fix and exits 1, and on a Git older than 2.55 it says what is missing after running `git --version` alone.**

STAT-01 and STAT-02 are listed because the plan carries them. Neither is complete: 13-10 and 13-11 are still open, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 18 min, about 9 of them two full gate runs
- **Started:** 2026-12-25T05:37Z
- **Completed:** 2026-12-25T05:54Z
- **Tasks:** 2
- **Files modified:** 13

## Accomplishments

- `run_doctor` takes its exit class from `Report::healthy` only. The verdict reads the same function.
- An error that stops the diagnosis keeps its class and kind (D-15): two candidate branches still exit 3.
- `doctor.v1` gives each problem shape its own definition under one `oneOf`, with no additional properties anywhere.
- `wsx status` is now in the CLI test's list of commands an old Git refuses.

No defect was found in `src/doctor`, which is unchanged.

## Task Commits

1. **Task 1, RED: the healthy doctor test** - `098027f` (test)
2. **Task 1, GREEN: the command, schema and harness arms** - `edf486e` (feat)
3. **Task 2: the Git diagnoses and status's refusal** - `3b534ae` (test)

No refactor commit was needed.

## TDD evidence

| Record under `.gsd/tdd-evidence/13-09/` | Why it failed |
|---|---|
| `red-doctor_is_quiet_when_healthy.json` | Exit 2 against 0 on the first exit-code assertion: `doctor` was an unknown command. The later assertions did not run. Verdict `RED_EVIDENCE_OK`. |

Task 2 pins behaviour 13-13 and 13-01 built, so its tests started green. Each change below was made alone, the named test run (exit 100 each time), and the file restored:

| Mutation | Failing assertion |
|---|---|
| Hook registration read before the version is judged | `doctor_separates_the_git_diagnoses`: exit 6 `git_too_old`, expected 1 |
| `found` is the parsed version | the same test: `2.53`, expected `2.53.0` |
| `run_status` exits 1 for any error | `git_compatibility_refuses_before_effects`: exit 1, expected 6, on `status --json` |
| `run_doctor` reads only `skipped` for its exit class | `doctor_is_quiet_when_healthy`: exit 0, expected 1, in the repository without hooks |

Pinned schema blob: `0a7b9ff2850ab53cd1b562515dd0f2f339374019`.

## Verification

- The eight tests the plan names exited 0, each run by its own command.
- `scripts/check.sh all` exited 0 on the Task 1 tree (2043 passed, 27 skipped) and on the Task 2 tree (2044 passed, 27 skipped).
- By hand in this repository: exit 1 with 27 problems, all undeclared differences from `develop`, the hooks registered and nothing skipped.

## Decisions Made

- [auto] The text of `fix` and `affects` is free in the schema; kinds, checks and states are closed lists.
- [auto] The divergence case uses the fixture with every problem kind, in place of one undeclared path.

## Deviations from Plan

**1. One file outside the plan's list**
- **Found during:** Task 1
- **Issue:** The scenario needs the four hook records, which `tests/harness/hooks.rs` already spells out in a private constant.
- **Fix:** `REGISTRATION` is now `pub` and the scenario uses it. One word changed.
- **Committed in:** `edf486e`

**2. The 2.55 control uses a configured workspace**
- **Found during:** Task 2
- **Issue:** In the CLI test's empty repository doctor stops at the model with an ordinary error, so there is no report to compare.
- **Fix:** The new test gives its repository a commit, a workspace branch and an empty manifest. The only problem left on 2.55 is `hooks_not_installed`.
- **Committed in:** `3b534ae`

**3. Two mutations beyond the plan:** the exit class of doctor and the refusal of status.

**Total deviations:** 3, none changing behaviour the plan names.
**Impact on plan:** None on scope.

## Issues Encountered

- The commit guard reads the trailer from the command line, so a message file was refused and `git commit -m` was used.

## Not verified

- **A real Git below 2.55.** A stand-in answers `--version`; the real check is the manual item in 13-11.
- **The call log under a mutation.** The mutation that reads hooks early fails on the exit code first, so the `--version`-only assertion was not seen failing for doctor.
- **The `hooks_conflict` shape in doctor.v1.** No case prints it yet; 13-10 covers hook conflicts.
- **The pinned container.** Only the host gate ran; 13-11 runs both.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-10 adds `base_ref_missing` to `problems` and to the `blocked_by` list, and pins the schema again.
- 13-11 documents the command. Until then `docs/json/README.md` and `docs/exit-codes.md` do not name it.

## Self-Check: PASSED

The two new files, the modified files and the RED record exist, and the three task commits are ancestors of HEAD.
