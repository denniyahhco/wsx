---
phase: 13-status-and-doctor
plan: "02"
subsystem: api
tags: [git, version, doctor, tdd, proptest]
requires:
  - phase: 10.1-git-compatibility-by-command
    provides: the common Git 2.55 floor, checked before the first Git child
provides:
  - GIT_REQUIREMENTS, one table with RUNTIME_FLOOR (2.55) and CONFIG_HOOKS (2.54)
  - Git::version, the detected version read once per helper and not judged
  - GitVersion::unmet, the requirements a version misses in table order
affects: [13-13, doctor]
actuals:
  tokens: 3479
  tasks: 2
  commits: 2
commits: 2
plan_head_before: 97eaf88294540ddc3383c4086a5d1ecf8dc72e87
plan_head_after: 5aaaab439f27725b2d2197c6d3d6e2cb307a4fb7
tech-stack:
  added: []
  patterns: [A refusal and a diagnosis that read the same table row through one comparison]
key-files:
  created: []
  modified:
    - src/git/spawn.rs
key-decisions:
  - "[auto] Put the comparison in GitRequirement::met_by and the parse in GitVersion::read, two private helpers the plan does not name, so unmet and the refusal cannot compare differently and the pure tests build a version as the probe does."
requirements-completed: [STAT-02]
coverage:
  - id: D1
    description: Each reported Git version gives its own unmet requirements in table order, with the vendor suffix kept in the text
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/git/spawn.rs#each_git_version_has_its_own_diagnoses"
        status: pass
      - kind: unit
        ref: "src/git/spawn.rs#requirements_are_monotonic"
        status: pass
    human_judgment: false
  - id: D2
    description: The version is read with one git --version child per helper and refuses nothing, and a later refused command runs no further child
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/git/spawn.rs#version_probe_reports_without_refusing"
        status: pass
    human_judgment: false
  - id: D3
    description: The refusal of an old or unreadable Git keeps its text, required version and call log
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/git/spawn.rs#old_git_refused"
        status: pass
      - kind: unit
        ref: "src/git/spawn.rs#unparseable_git_version_is_refused"
        status: pass
      - kind: unit
        ref: "src/git/spawn.rs#version_is_checked_once_per_helper"
        status: pass
      - kind: integration
        ref: "tests/cli.rs#git_compatibility_refuses_before_effects"
        status: pass
    human_judgment: false
duration: 14min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 02: Git requirements table and version probe Summary

**`Git::version` reads the detected Git version without judging it, and the spawn refusal and `GitVersion::unmet` both compare it with the same `RUNTIME_FLOOR` row.**

STAT-02 is listed because the plan carries it. It is not complete: later Phase 13 plans carry it too, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 14 min, about half of it one full gate run
- **Started:** 2026-12-25T02:42Z
- **Completed:** 2026-12-25T02:56Z
- **Tasks:** 2
- **Files modified:** 1

## Accomplishments

- One table holds the 2.55 runtime floor and the 2.54 config-hook capability. `MIN_GIT_VERSION` is read by `RUNTIME_FLOOR` only, apart from tests.
- The per-helper cache holds the version instead of a verdict, and carries over to the replace-refs-off and standard-index helpers.
- `ensure_version` is the probe followed by the pure `refusal`. No existing test was edited.

## Task Commits

1. **Task 1: RED, the version diagnoses and the probe that does not refuse** - `2765f0f` (test)
2. **Task 2: GREEN, build the refusal on the table and the probe** - `5aaaab4` (feat)

No refactor commit was needed.

## TDD evidence

Each test ran alone and exited 100 with one failed test. Each record's verdict is `RED_EVIDENCE_OK`.

| Record | Why it failed |
|---|---|
| `.gsd/tdd-evidence/13-02/red-each_git_version_has_its_own_diagnoses.json` | 2.53.0: the stub's empty list against both requirements. The reported text matched first. |
| `.gsd/tdd-evidence/13-02/red-version_probe_reports_without_refusing.json` | Four `--version` lines against one, from the stub's separate cache. The text, the pair and the three refusals matched first. |
| `.gsd/tdd-evidence/13-02/red-requirements_are_monotonic.json` | 0.0.0: the stub's empty list against both requirements, in the first clause. No later clause ran. |

The property runs 2048 cases. Each case takes two versions, often between 2.52 and 2.57, and one unreadable text.

After GREEN, each rule was broken in turn, the test run, and the file restored:

| Mutation | Result |
|---|---|
| Drop the cached version in `with_replace_objects_off` | `version_probe_reports_without_refusing` fails on the call log |
| Drop it in `with_standard_index` | same test fails on the call log |
| Make the probe refuse | same test fails, `GitTooOld` from the probe |
| Refuse by the 2.54 row | same test fails because 2.54.0 runs the command; `requirements_are_monotonic` fails too |
| Raise the config-hook minimum to 2.55 | `each_git_version_has_its_own_diagnoses` and `requirements_are_monotonic` fail |
| Compare the minor version only | both fail, the first on 3.0.0 |
| Let an unparsed version meet a requirement | both fail, the first on `nonsense` |

## Verification

- The seven named tests exited 0, each run by its own command. `git_2_55_is_accepted` did too.
- `scripts/check.sh all` exited 0 on the Task 2 tree: 2019 passed, 27 skipped.

## Decisions Made

- [auto] Two private helpers the plan does not name: `GitRequirement::met_by`, the one comparison behind `unmet` and `refusal`, and `GitVersion::read`, which the probe and the pure tests share.

## Deviations from Plan

None - plan executed as written, with the two private helpers above.

## Issues Encountered

The first RED attempt did not compile (a borrow error in the new test). The classifier returned `INVALID_RED` for those records; they were replaced by the runs above before the RED commit.

## Not verified

- No test covers a `git --version` that fails or times out. By reading the code, the error returns before anything is cached, as before.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-13 can call `Git::version` and `GitVersion::unmet`. It adds the re-exports to `src/git/mod.rs` and removes the three `expect(dead_code)` marks: on `GitRequirement::name`, `GitRequirement::affects` and `GitVersion::unmet`.

## Self-Check: PASSED

`src/git/spawn.rs` and the three RED records exist, and both task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
