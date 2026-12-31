---
phase: 14-release-gate
fixed_at: 2026-12-31T01:10:37Z
review_path: .planning/phases/14-release-gate/14-REVIEW.md
iteration: 1
findings_in_scope: 4
fixed: 4
skipped: 0
status: all_fixed
---

# Phase 14 Code Review Fix Report

Tracked in WSX #161. The original review is preserved at `99f4da7`. The independent re-review of `acf9beba` recorded all four blockers resolved and no new findings in `14-REVIEW.md`.

## Fixed Issues

### CR-01: BLOCKER — Handoff verification approves contradictory or missing operational rows

**Files modified:** `trial_replay.py`

**Commit:** `ac378ac`

**Applied fix:** Reconstruct the measured sections with the existing report writers and compare the complete contents in order. The comparison accounts for command-key ordering lost during lifecycle JSON serialization. The four reviewed report alterations now fail at the affected section. An exhaustive check rejected deletion and duplication of each of the 119 measured rows.

### CR-02: BLOCKER — Filtered nextest invocation can certify a full Git lane

**Files modified:** `release_evidence.py`

**Commit:** `556d4e8`

**Applied fix:** Require exactly one complete unfiltered nextest argument vector. The lane validator rejected independently filtered and duplicate suite logs in scratch after their attachment digests were updated.

### CR-03: BLOCKER — Git provenance ignores unexpected executables outside system directories

**Files modified:** `release_evidence.py`

**Commit:** `e6f60f3`

**Applied fix:** Check Git-related executable and command names across all trace paths against exact measured executable and helper paths and fingerprints. Require the forwarding fixture to execute the pinned Git with unchanged arguments in the same process. Copies with alternate paths, an alternate executable claiming a Git role, an unbound descriptor execution, a wrong helper hash, or altered wrapper arguments were rejected after digest updates.

### CR-04: BLOCKER — Failed handoff validation replaces the retained report

**Files modified:** `trial_replay.py`

**Commit:** `acf9beb`

**Applied fix:** Render the candidate handoff in memory and run both verifiers before atomically replacing the report. In the disposable CLI reproduction, the old renderer returned 1 for a missing scenario receipt after changing the prior report. The fixed renderer returned 1 and preserved those prior bytes.

## Verification

- Ran the Python syntax checks and the original and added controls from the isolated `feature/phase-14` worktree. The genuine `verify-handoff` and `render-handoff` passed with 64 review rows and 9 asset dispositions. `verify-handoff-controls` rejected 18 altered inputs in disposable evidence copies.
- The genuine `release_evidence.py verify` accepted the 6,561 test results, 202 scenario sides per lane and 65 mutations. `verify-controls` rejected all 38 altered inputs. The scoped trace checks identify Git roles by the executable name or `argv[0]` and reject unsupported successful execution records.
- The committed nonplanning inputs match the measured candidate `220440c013b8af296edf5b8a03b8703eca06229d`. The measured receipts and retained handoff bytes also match their pre-fix digests. The Rust suites were not rerun for the workspace-only verifier changes.
- Ran `git diff --check`. Graphify shows the fixed source at `acf9beba`.
