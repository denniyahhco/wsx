---
phase: 09-pr-cut-replay
plan: "12"
subsystem: cut
status: complete
requires: ["09-11"]
requirements-completed: ["PRCUT-02", "PRCUT-03"]
key-files:
  modified:
    - src/cut/mod.rs
    - src/git/replay.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
completed: 2026-12-12
plan_head_before: 77f6c616deac0735f1ea076cbc08a02b3a3d5ba2
plan_head_after: 94864fbcb247d46bd4219261b48a48ae7fd76ba0
---

# Phase 9 Plan 12 Summary

The signed Task 1 commit 8342371 pins Git's merge-driver and recorded-resolution behavior. The signed Task 2 commit 94864fb retries an unexpected shared-path change with rename detection disabled when a changed personal path is absent from the integration tree. The default pick still follows ordinary upstream shared-file renames.

The work was completed in the Phase 9 worktree on branch feature/phase-09.

## Verification

- The configured and unconfigured merge-driver controls passed. Git's recorded resolution succeeds with automatic staging and refuses without it. The saved mutation produced nextest exit 100 on the expected assertion.
- The ordinary shared-file rename passed through wsx cut. Adding an unrelated new fixture note to a commit with that same rename caused the guarded retry to refuse. The test checks the refusal, the unchanged output refs, and the temporary-worktree cleanup.
- Disabling the guarded retry made that benign contract test fail on the expected exit status with nextest exit 100. The decision and Git adapter controls also failed on their assertions when mutated. The restored source passed the full gate below.
- The full host scripts/check.sh all exited 0 with 1,674 tests passed and 28 skipped. The code commit matches the tested diff. Cargo machete, scripts/check.sh deps, and the branch Graphify refresh passed. Logs and controls are under target/gsd/09-12-defensive-*.

## TDD Gate Compliance

The operator approved the defensive evidence substitution on 2026-12-12, conditional on the full suite passing. The original disclosure scenario, its pre-fix RED artifact, and the oracle comparison remain unverified. The defensive mutation is evidence for the guard and does not establish the original reproduction.
