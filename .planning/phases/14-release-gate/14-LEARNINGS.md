---
phase: 14
phase_name: "Release gate"
project: "wsx"
generated: "2026-12-31"
counts:
  decisions: 2
  lessons: 2
  patterns: 2
  surprises: 1
missing_artifacts:
  - "14-UAT.md"
---

# Phase 14 Learnings

## Decisions

### Gate DevFlow adoption by operation

Use the measured operation and base state to decide adoption. The disposable trial leaves colliding ignored files as blockers for sync, update, and land while the Rust release gate passes independently.

**Source:** [14-02-SUMMARY.md](14-02-SUMMARY.md) and [14-DEVFLOW.md](14-DEVFLOW.md).

### Bind release results to the integrated candidate

The integration of PR #139 changed the container runner and its tests. Phase 14 reran the release matrix and mutation shards. It retained DevFlow trial results after comparing the CLI and fixture inputs.

**Source:** [14-06-SUMMARY.md](14-06-SUMMARY.md) and [14-VERIFICATION.md](14-VERIFICATION.md).

## Lessons

### Verify Git inside the child process

A harness can replace PATH even when the outer runner reports the intended Git version. Copy the floor executable and its helpers and record the binaries the fixtures actually launch.

**Source:** [14-04-SUMMARY.md](14-04-SUMMARY.md).

### Keep the build queue outside fixtures that replace Cargo's environment

The test harness replaces CARGO_HOME and PATH. Use an outer buildq ticket and provide the intended pinned Cargo to those fixtures so shim recursion cannot invalidate the evidence.

**Source:** [14-04-SUMMARY.md](14-04-SUMMARY.md).

## Patterns

### Reconcile inventories against raw receipts

Record the selected and executed cases, command arguments, exits, and provenance. Validate the observed rows against an independent inventory. Alter one field at a time to show that incorrect inputs cannot certify completion.

**Source:** [14-03-SUMMARY.md](14-03-SUMMARY.md), [14-06-SUMMARY.md](14-06-SUMMARY.md), and [14-REVIEW-FIX.md](14-REVIEW-FIX.md).

### Prove the remaining mutation is equivalent

Compare the original and surviving mutation on each supported Git lane. Include a control that restores the influence of the overridden history files to show the fixture can detect a difference.

**Source:** [14-05-SUMMARY.md](14-05-SUMMARY.md).

## Surprises

### Ignored settings can disappear during a successful merge

Six WSX fixtures lost both colliding ignored files while a noncolliding witness survived. The unignored-file controls refused. Phase 15 needs an operator decision for the affected operations before DevFlow adoption.

**Source:** [14-02-SUMMARY.md](14-02-SUMMARY.md) and [14-VERIFICATION.md](14-VERIFICATION.md).
