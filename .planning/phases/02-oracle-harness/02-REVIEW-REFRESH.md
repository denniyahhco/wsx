---
phase: 02-oracle-harness
reviewed: 2026-12-14T23:02:27Z
depth: deep
reviewed_head: 81557ea8b49949daead394ddf8fcc2cedbb9d37b
reviewed_since: ad5d5a5a41113328af5dd0a92c2572807757fd89
files_reviewed: 11
files_reviewed_list:
  - src/main.rs
  - tests/harness/action.rs
  - tests/harness/check.rs
  - tests/harness/cut.rs
  - tests/harness/fixture.rs
  - tests/harness/oracle.rs
  - tests/harness/outcome.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/scenario.rs
  - tests/harness/signing.rs
findings:
  critical: 1
  warning: 3
  info: 0
  total: 4
  necessity: 0
status: issues_found
---

# Phase 02 Code Review Report

## Summary

The timestamped backup matcher can pass a run that creates no backup and reject a correct run that preserves an existing backup. The review also found gaps in conflict-state comparison, Rust regression validation, and signed sync coverage. The findings concern the test harness. No corresponding defect in the `wsx` binary was established.

This review covers the 11 changed inputs identified by Phase 02 stale verification at `81557ea8b49949daead394ddf8fcc2cedbb9d37b`, relative to `ad5d5a5a41113328af5dd0a92c2572807757fd89`. I traced the CLI entry point, scenario registration and controls, fixture and environment construction, adapter dispatch, and snapshot comparison. Graphify was used for navigation. Source at the reviewed head supplies the evidence. The prior report and its dispositions remain the historical record. The full host regression run was handled separately. This review used isolated comparator controls and one explicit run of the ignored signed sync scenario.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: A timestamp wildcard can use an earlier backup to satisfy a new backup expectation

**Severity:** BLOCKER
**File:** `tests/harness/outcome.rs:169-182`, `tests/harness/outcome.rs:1374-1404`. The forced-cut caller is `tests/harness/cut.rs:1377-1392`.

**Issue** `with_rust_refs` replaces an existing exact backup expectation with the wildcard when the names match. `compare_refs` then resolves that wildcard to the first matching ref, even if it already existed. In a scratch control using the current matching functions, preserving an earlier backup and creating the correct `-1` backup produced `RefSet` and `RefTip` mismatches. When the earlier backup already pointed to the requested tip, creating no new backup produced zero mismatches. A first backup with no earlier backup also produced zero mismatches. D-03 requires a new ref for each forced replacement, with earlier backups preserved. The registered forced-cut fixture starts without an earlier backup, so it misses both collision cases.

**Fix** Keep the exact expectations for pre-existing refs. Resolve a new backup pattern only against names absent from the before snapshot and reserve names already claimed by exact expectations. Add a collision control that preserves an earlier backup and creates the suffix ref, plus a failing control with the same earlier backup and no new ref.

## Warnings

### WR-01: The pending merge assertion can pass with the wrong index stages and merge parent

**Severity:** WARNING
**File:** `tests/harness/outcome.rs:845-850`, `tests/harness/outcome.rs:1229-1257`. The enabled scenario uses this expectation at `tests/harness/sync.rs:1183`.

**Issue** A merge passes when an expected unmerged path has any nonzero index stage and a path named `MERGE_HEAD` exists. The observer keeps only the marker name. It cannot distinguish a valid merge parent from a different commit or invalid contents. The current workspace sync case expects a modify/delete conflict that the user can resolve. A scratch control using the current comparator accepted switching the correct base and ours entries to a single stage 3 entry with an unrelated blob. Removing `MERGE_HEAD` was rejected as expected. The scenario can therefore pass while Git has the wrong conflict data for the user to resolve.

**Fix** Record the contents of `MERGE_HEAD` and let a pending-merge expectation name the expected merge tip. Compare the expected stages and object IDs for the conflicted paths. Add controls that alter the parent or one index stage while leaving the file and marker in place.

### WR-02: Rust-only ref writes bypass the regression refusal rule

**Severity:** WARNING
**File:** `tests/harness/scenario.rs:426-448`, `tests/harness/scenario.rs:637-648`.

**Issue** `outcome_rules` checks `is_refusal` against the shared expectation. `judge` then overlays `rust_refs`. A scratch control using both functions rejected a regression with a changed shared ref but accepted the same write in `rust_refs` and produced an effective `Exactly` target with the added ref. The rule is documented as requiring unchanged refs. This is a validation hole for a regression definition using `rust_refs` to require a write.

**Fix** In regression validation, reject Rust-only expectations that can alter the ref set or tips. If Rust-only unchanged assertions are useful, model them separately. Add a control showing that moving a write from the common expectation to `rust_refs` still fails validation.

### WR-03: The signed Rust sync scenario still skips the default suite

**Severity:** WARNING
**File:** `tests/harness/signing.rs:140-142`, `tests/harness/scenario.rs:931-935`.

**Issue** The signed sync scenario still carries the phase 7 enablement reason even though `sync::self_test` and the other sync scenarios are enabled. The registry test explicitly preserves the skip. The default regression run exercised the oracle half. Running the same built harness directly with `--exact signing::sync_merge_signed::rust --ignored --nocapture` passed the Rust case, including the signed merge and unsigned fetched commit checks. The skip leaves those checks out of the default gate.

**Fix** Declare the signed sync case `rust_enabled` and replace the registry's assertion that this obsolete skip remains. Keep the signed and unsigned expectations and verify that nextest selects the Rust case without `--run-ignored`.

_Reviewer: Codex (`gsd-code-reviewer`)_

## Disposition

| Finding | Status | Verification impact |
|---|---|---|
| CR-01 | Open | Blocks SC3 and HARN-03 |
| WR-01 | Open | Conflict-state coverage warning |
| WR-02 | Open | Blocks SC4 and HARN-03 |
| WR-03 | Open | Signed sync is exercised only when explicitly selected |
