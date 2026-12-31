---
phase: 14-release-gate
reviewed: 2026-12-31T00:54:25Z
reviewed_commit: 3da481875363c2e518a12970173da188a9b31558
depth: deep
files_reviewed: 9
files_reviewed_list:
  - tests/harness/signing.rs
  - tests/harness/scenario.rs
  - tests/harness/sync.rs
  - .planning/phases/14-release-gate/trial_lifecycle.py
  - .planning/phases/14-release-gate/trial_states.py
  - .planning/phases/14-release-gate/trial_loss.py
  - .planning/phases/14-release-gate/trial_replay.py
  - .planning/phases/14-release-gate/14-TRIAL-INVENTORY.json
  - .planning/phases/14-release-gate/release_evidence.py
findings:
  critical: 4
  warning: 0
  info: 0
  total: 4
  necessity: 0
status: issues_found
---

# Phase 14 Code Review

## Summary

Four defects affect verification and publication of the Phase 14 evidence. The genuine handoff passed. Each failing-direction probe used disposable copies. The signed sync expectations remain unchanged, and the sync fetch regression's exact ref-set comparison includes both the unrelated refs and the incoming tag.

## Narrative Findings (AI reviewer)

### CR-01: BLOCKER — Handoff verification approves contradictory or missing operational rows

**File:** `.planning/phases/14-release-gate/trial_replay.py:1067`

**Issue:** The verifier looks for review and asset row prefixes and a few readiness substrings. It never compares the complete rows with the observed exit, facts, or evidence reference, and it does not require unique operation rows. The actual `verify-handoff` command returned zero on four independent changes to copies of the genuine report: changed the offline WSX result from `6 / git_failed` to `0 / up_to_date`, deleted the `initialized/doctor` row, replaced a review row's `loss_detached.json` reference with `fetch_narrow.json`, and inserted a `wsx sync | ready` row before the real blocked row. Phase 15 consumes these rows for adoption decisions.

**Fix:** Build the required report rows from the verified receipts and compare each canonical table as an ordered collection or as a unique-ID mapping with exact cell values. Include operation, base-state, setup, review, and asset rows and validate their evidence references. Add independent negative controls for each reproduced change.

### CR-02: BLOCKER — Filtered nextest invocation can certify a full Git lane

**File:** `.planning/phases/14-release-gate/release_evidence.py:253`

**Issue:** The nextest marker is a substring of the printed invocation. It matches a filtered command even though the lane claims a full suite. A copy of the pinned lane's stdout with a filter appended to the actual nextest command and its corresponding digest updated still gave 2,187 passes through `verify_lane` with the original full JUnit and inventory. The verifier accepts old or mismatched full-suite evidence when the raw invocation contradicts it.

**Fix:** Parse the CLI marker as a complete argv record and require exactly one unfiltered invocation. Keep the independently captured inventory and JUnit checks. Add a raw-log negative control with the attachment digest updated so rejection depends on the command.

### CR-03: BLOCKER — Git provenance ignores unexpected executables outside system directories

**File:** `.planning/phases/14-release-gate/release_evidence.py:343`

**Issue:** The verifier first requires at least one expected Git execution, then filters candidates for the unexpected-Git check to `/usr/` and `/bin/`. A copied pinned signing trace with an additional successful Git execution from a different toolchain directory still gave 2,187 passes through `verify_lane` after updating the attachment digest. A fixture can mix Git toolchains and still certify the lane's required version.

**Fix:** Validate all successful Git and transport-helper executions regardless of their path prefix. Explicitly recognize the intended per-fixture wrappers, prove they forward to the pinned executable, and reject other resolved paths. Test the alternate-toolchain direction independently with a hashed copied trace.

### CR-04: BLOCKER — Failed handoff validation replaces the retained report

**File:** `.planning/phases/14-release-gate/trial_replay.py:1214`

**Issue:** `render-handoff` writes through `render_handoff` before running `verify_scenarios` and `verify_handoff`. In a disposable replica, a missing scenario receipt made the actual render command exit one while the report already contained unverified replay text. The failed command leaves Phase 15's retained handoff changed.

**Fix:** Render the candidate report in memory, validate the receipts and proposed report through the same verification path, and replace the existing report atomically only after success. Add a control that fails verification and asserts the original report bytes are unchanged.
