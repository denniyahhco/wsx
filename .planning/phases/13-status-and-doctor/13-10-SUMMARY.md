---
phase: 13-status-and-doctor
plan: "10"
subsystem: cli
tags: [doctor, base-ref, hooks, divergence, json-schema, if-02, tdd]
requires:
  - phase: 13-status-and-doctor
    provides: doctor::run, assemble and doctor::report (13-13); wsx doctor, doctor_cases and the pinned doctor.v1 schema (13-09)
provides:
  - Finding::BaseRefMissing, the base_ref_missing problem with tried, remote, fix and detail
  - Divergence and hook modes listed as skipped when the integration ref is missing
  - Contract tests holding doctor to check's divergence and errors and to the installer's hook records
  - status and doctor in the IF-02 runtime comparison
affects: [13-11, doctor]
actuals:
  tokens: 12962
  tasks: 3
  commits: 4
commits: 4
plan_head_before: 1d476d47ace44c68e7291e3d05c3b3252cec6ea6
plan_head_after: b48530768ecea6d0ea65a00503e42ec652dfda2c
tech-stack:
  added: []
  patterns: [A read that a finding stops is a Result whose error is that finding, so assemble alone decides what is skipped]
key-files:
  created: []
  modified:
    - src/doctor/mod.rs
    - src/doctor/report.rs
    - docs/json/doctor.v1.schema.json
    - tests/harness/contract.rs
    - tests/harness/if02_runtime.rs
key-decisions:
  - "[auto] Doctor uses the one kind base_ref_missing for both missing-ref errors, while check keeps base_ref_missing and no_integration_branch, because D-14 names one problem and tried tells the two apart."
  - "[auto] fix is null for a remote whose name starts with a dash, because git fetch would read it as an option even when quoted."
  - "[auto] Doctor prints the model's own message for a missing base ref, with its tab indents as two spaces, so no stderr line holds a control byte."
requirements-completed: [STAT-01, STAT-02]
coverage:
  - id: D1
    description: A missing integration ref is one problem, exit 1, with every ref tried, the remote and the git fetch to run, and divergence and hook modes listed as skipped
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#doctor_reports_a_missing_base_ref"
        status: pass
      - kind: unit
        ref: "src/doctor/mod.rs#problems_keep_one_fixed_order"
        status: pass
      - kind: unit
        ref: "src/doctor/mod.rs#a_skipped_check_never_reads_as_healthy"
        status: pass
    human_judgment: false
  - id: D2
    description: An integration ref last fetched 400 days ago is no problem
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#doctor_reports_a_missing_base_ref"
        status: pass
    human_judgment: false
  - id: D3
    description: The remote is one shell word of the suggested fetch, and a name that cannot safely be one gives no command
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/doctor/report.rs#the_fetch_command_quotes_the_remote"
        status: pass
    human_judgment: false
  - id: D4
    description: Absent, partial, repeated, foreign and other-origin hook records are named as the installer names them, without a value, while config.lock is held, and no file changes
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#doctor_reports_hook_registration"
        status: pass
    human_judgment: false
  - id: D5
    description: For every problem kind doctor's divergence objects and hooks object equal check's, with status at exit 0 and check and doctor at exit 1
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#doctor_divergence_equals_check"
        status: pass
    human_judgment: false
  - id: D6
    description: Five other errors end doctor with check's exit code and error kind
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#doctor_keeps_every_other_error"
        status: pass
    human_judgment: false
  - id: D7
    description: The output of status and doctor is the same in three states of the GSD, devflow and agent files
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/if02_runtime.rs#check_output_does_not_depend_on_agent_files"
        status: pass
    human_judgment: false
duration: 18min
completed: 2026-12-25
status: complete
---

# Phase 13 Plan 10: Doctor's remaining diagnoses Summary

**In a clone that never fetched its base branch, `wsx doctor` now names every ref it tried and the `git fetch` to run, still judges the hooks, and lists divergence and hook modes as skipped, where it used to stop with exit 4.**

STAT-01 and STAT-02 are listed because the plan carries them. Neither is complete: 13-11 carries both and is open, so `requirements.ready-ids` blocks them and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 18 min, about 4.5 of them the full gate
- **Started:** 2026-12-25T05:55Z
- **Completed:** 2026-12-25T06:14Z
- **Tasks:** 3
- **Files modified:** 5

## Accomplishments

- `Finding::BaseRefMissing` is made only from an error `is_missing_integration` holds for. Every other error returns as before (D-15).
- Doctor never runs the fetch: the remote in the test has the missing branch, and no ref moves.
- Three contract tests compare doctor with `wsx check` and `wsx install-hooks` themselves, not with copied expectations alone.
- `status` and `doctor` joined the IF-02 comparison as four more runs per state.

Tasks 2 and 3 found no defect in `src/doctor`.

## Task Commits

1. **Task 1, RED: the missing base ref test** - `6a6424c` (test)
2. **Task 1, GREEN: the finding, its schema shape and its cases** - `cd8efb5` (feat)
3. **Task 2: the hook diagnoses, hidden values and untouched repository** - `a2bbb51` (test)
4. **Task 3: check's judgement, other errors and agent files** - `b485307` (test)

No refactor commit was needed.

## TDD evidence

| Record under `.gsd/tdd-evidence/13-10/` | Why it failed |
|---|---|
| `red-doctor_reports_a_missing_base_ref.json` | Exit 4 against 1 on doctor's first exit-code assertion: a missing integration ref still ended the run. The later assertions, the controls among them, did not run. Verdict `RED_EVIDENCE_OK`. |

Tasks 2 and 3 pin behaviour 13-03, 13-09 and 13-13 built, so their tests started green, as the plan says. Each change below was made alone, the named test run (exit 100 each time), and the file restored. The tests exited 0 again afterwards.

| Mutation | Failing assertion |
|---|---|
| Task 2, planned: `record_line` prints a made-up value holding the marker | `doctor_reports_hook_registration`: the marker is in the output, case `partial` |
| Task 2, planned: `classify_hooks` takes the config lock, and answers absent when it is held | the same test: a different answer under `config.lock`, case `partial` |
| Task 2, added: `classify_hooks` leaves a file beside the config | the same test: `.git/config.probe` changed, case `absent` |
| Task 3, planned: stale declarations dropped from doctor's list | `doctor_divergence_equals_check`: `problems` differ |
| Task 3, planned: `NoSuchRemote` turned into a finding | `doctor_keeps_every_other_error`: doctor exits 1, expected 4 |
| Task 3, added: doctor's output holds the size of `devflow.toml` | `check_output_does_not_depend_on_agent_files`: `doctor --json` differs between states A and B |
| Task 1, added: `hook_modes` not listed as skipped | `doctor_reports_a_missing_base_ref` and `a_skipped_check_never_reads_as_healthy` |
| Task 1, added: a remote starting with a dash is accepted | `the_fetch_command_quotes_the_remote` |
| Task 1, added: the message's tabs printed raw | `the_outputs_follow_the_report` |

Pinned schema blob: `b4d48b54865946962d1adf7b6cda3baf1c5ee058`.

## Verification

- Every command the plan names exited 0, each run on its own.
- `scripts/check.sh all` exited 0 on the Task 3 tree, which is the committed one: 2049 passed, 27 skipped.
- The Task 1 and Task 2 trees had `fmt`, `clippy` and their named tests only, not the full suite.
- `Cargo.toml` and `Cargo.lock` are unchanged.

## Decisions Made

- [auto] One kind for both missing-ref errors. With no `wsx.baseRef` and no candidate ref, check says `no_integration_branch` and doctor `base_ref_missing`; the schema says so.
- [auto] No `fix` for a remote whose name starts with a dash.
- [auto] The message's tab indents are printed as two spaces on stderr. The JSON `detail` keeps the text as it is.

## Deviations from Plan

**1. [Rule 2 - Missing Critical] A remote name git would read as an option**
- **Found during:** Task 1
- **Issue:** T-13-23 relies on `shell_word`, which quotes a name such as `--upload-pack=...` but does not stop git from reading it as an option.
- **Fix:** Such a remote gives no `fix`. A test of seven names covers this and the quoting.
- **Files modified:** src/doctor/report.rs
- **Committed in:** `cd8efb5`

**2. The control for the case without `wsx.baseRef`.** The plan expects check to exit 4 `base_ref_missing` in the first fixture, which holds. In the other two check's kind is `no_integration_branch`, also exit 4, and the test says so.

**3. Four mutations and one unit test beyond the plan**, and `doctor_is_quiet_when_healthy` now shares its runner with the new tests.

**Total deviations:** 1 auto-fixed (missing critical), 2 notes on the tests
**Impact on plan:** None on scope. No file outside the plan's list changed.

## Issues Encountered

- **The model's own message has the same gap as deviation 1.** `command_word` in `src/model/mod.rs` prints `git fetch '--upload-pack=...'` for such a remote, in check and in doctor's `detail`. It needs a remote of that name in the repository's own config. It predates this plan and was left alone.

## Not verified

- **A repository with no agent file at all, compared byte for byte with one that has them.** The three IF-02 states always hold the six tracked files, malformed in state B, where only the ignored and HOME files are absent. The no-GSD scenarios from 13-01 and 13-09 run both commands without them, but nothing compares the two outputs.
- **A property test for the fetch command.** The rule is held by examples; the generated remotes only reach the output checks.
- **The pinned container.** Only the host gate ran; 13-11 runs both.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-11 documents doctor. `docs/exit-codes.md` lists `base_ref_missing` as an exit-4 kind only; for doctor it is a problem with exit 1.
- The phase's last plan can mark STAT-01 and STAT-02.

## Self-Check: PASSED

The five modified files and the RED record exist, and the four task commits are ancestors of HEAD.
