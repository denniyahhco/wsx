---
phase: 06-pre-push-guard
plan: 05
subsystem: testing
tags: [pre-push, json-schema, contract, if-02, docs]

requires:
  - phase: 06-pre-push-guard
    provides: "the guard's outcomes, refusals and report (06-01 to 06-04)"
provides:
  - "every pre-push outcome validated against pre-push.v1.schema.json, with its exit and error kind"
  - "the two-ref refusal report, schema strictness and the outside-a-repository fail-closed run pinned"
  - "pre-push in the IF-02 runtime agent-file state comparison"
  - "docs/guard.md: checks, exemptions, refusals and fixes, both bypasses"
affects: [07, devflow, gsd-ship]

actuals:
  tokens: 10400
  tasks: 2
  commits: 2
plan_head_before: 859c197e91ba20e86173637e5db0840dbee68a59
plan_head_after: 3d779ef439c20d9bb10a52baae8e2f590cdb8bf0

tech-stack:
  added: []
  patterns:
    - "Named pre-push cases (NamedCase) shared by the one-object and schema tests, so a case cannot be dropped by a zip"
    - "JsonCase.also: a per-case object check the schema test runs"
    - "run_wsx_in: spawn wsx with stdin and child variables in any directory"

key-files:
  created:
    - docs/guard.md
  modified:
    - tests/harness/contract.rs
    - tests/harness/if02_runtime.rs
    - src/guard/report.rs
    - docs/json/README.md
    - docs/exit-codes.md

key-decisions:
  - "The bad base remote case's kind is no_such_remote, the kind wsx reports for a wsx.baseRemote naming no remote"
  - "The schema test's case names now come from the case list itself, replacing a zip with a names array that would silently drop extra cases"

patterns-established:
  - "A doc test reads docs/guard.md by include_str! and proves its own control by removing the sentence it guards"

requirements-completed: [GUARD-03, GUARD-01]

coverage:
  - id: D1
    description: "Every pre-push outcome prints one object the pinned v1 schema accepts, with the case's exit and error kind"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_prints_one_json_object"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#schema_files_match_their_pins"
        status: pass
    human_judgment: false
  - id: D2
    description: "A push of two leaking refs reports both, in stdin order, with tip hits (commit null) and range hits (a commit id)"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#pre_push_lists_every_refused_ref"
        status: pass
    human_judgment: false
  - id: D3
    description: "The pre-push schema rejects refs renamed, an unknown status and an odd-length hex path; the real object passes"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#pre_push_schema_rejects_a_renamed_field"
        status: pass
    human_judgment: false
  - id: D4
    description: "Outside any repository wsx pre-push exits 6 with the bypass hint last; WSX_SKIP=1 passes there and an unconfigured repository in the same directory exits 0"
    requirement: GUARD-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#pre_push_outside_a_repository_fails_closed"
        status: pass
    human_judgment: false
  - id: D5
    description: "pre-push and pre-push --json give the same stdout, stderr and exit in agent-file states A, B and C"
    verification:
      - kind: integration
        ref: "tests/harness/if02_runtime.rs#check_output_does_not_depend_on_agent_files"
        status: pass
    human_judgment: false
  - id: D6
    description: "docs/guard.md states both bypasses, the D-09 exemption, every refusal with its fix and the review-branch rule, linked from the JSON and exit-code docs"
    requirement: GUARD-03
    verification:
      - kind: unit
        ref: "src/guard/report.rs#guard::report::tests::guard_doc_names_both_bypasses"
        status: pass
    human_judgment: true
    rationale: "The doc test proves the bypass sentences exist; whether the page reads clearly to a user is a reader's judgment"

duration: 10min
completed: 2026-11-20
status: complete
---

# Phase 06 Plan 05: Command contract and guard docs Summary

**Every pre-push outcome, from skipped to shallow_repository, validated against the pinned v1 schema with its exit and kind; the two-ref report, schema strictness and the outside-a-repository exit 6 pinned; pre-push added to the IF-02 state comparison; docs/guard.md naming WSX_SKIP=1 and --no-verify**

## Performance

- **Duration:** 10 min
- **Started:** 2026-11-20T12:42:37Z
- **Completed:** 2026-11-20T12:52:26Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- The two exhaustive contract tests now cover 17 pre-push outcomes: 06-01's five plus a discover refusal with the key unset, a delete, the workspace branch to the push remote, a bad base remote (4), a refs namespace (5), garbage stdin, an unfetched old id and a pushed tree (6), grafts and a shallow history (5), no base remote (4) and a delete with the integration ref missing (0, integration null).
- A two-ref refusal reports both refs with tip and range hits; the pre-push schema rejects three mutations of a real object.
- Outside any repository pre-push exits 6 with the bypass hint last; the WSX_SKIP=1 and git-init controls in the same directory exit 0.
- pre-push and pre-push --json join check in the IF-02 A/B/C runtime comparison.
- docs/guard.md documents the guard, linked from docs/json/README.md and docs/exit-codes.md; class 3 now says pre-push never exits 3.

## Task Commits

1. **Task 1: Every pre-push outcome against the pinned schema, and the full report of a two-ref refusal** - `e80bf29` (test)
2. **Task 2: pre-push in the IF-02 runtime comparison, and docs/guard.md with both bypasses** - `3d779ef` (docs)

## Files Created/Modified

- `docs/guard.md` - the guard's checks, exemptions, refusals with fixes, fail-closed rule and both bypasses
- `tests/harness/contract.rs` - the new pre-push cases, three new tests, `run_wsx_in`
- `tests/harness/if02_runtime.rs` - `observe` takes stdin; pre-push entries in `run_states`
- `src/guard/report.rs` - `guard_doc_names_both_bypasses` with its removal control
- `docs/json/README.md`, `docs/exit-codes.md` - links to docs/guard.md; class 3's pre-push sentence

## Negative Controls Run

- With the graft case's kind changed to `shallow_repository`, `every_command_prints_one_json_object` failed with "expected kind shallow_repository, got grafts_present"; restored.
- With the integration-null check inverted, `every_command_output_matches_its_schema` failed on the delete object showing `"integration":null`; restored.
- With pre-push fed garbage stdin in state B only, `check_output_does_not_depend_on_agent_files` failed naming pre-push and pre-push --json exit, stdout and stderr differences; restored.
- `guard_doc_names_both_bypasses` carries its own control: the doc without the --no-verify sentence fails the check.

## Decisions Made

- The bad base remote case asserts kind `no_such_remote`, the kind its 4 carries.
- The schema test's case names come from the shared named case list, so adding a case cannot be lost to a zip against a names array.

## Deviations from Plan

None - plan executed exactly as written. No earlier-plan defect surfaced: every new case passed on its first run, and the controls above show the cases are asserted. The pinned schema is unchanged.

## Issues Encountered

None

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Ready for 06-06.

---
*Phase: 06-pre-push-guard*
*Completed: 2026-11-20*

## Self-Check: PASSED
