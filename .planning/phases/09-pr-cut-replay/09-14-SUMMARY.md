---
phase: 09-pr-cut-replay
plan: "14"
subsystem: cut
tags: [rust, git, worktrees, locks, nextest]
status: complete
requires: ["09-13"]
provides:
  - Startup cleanup and reporting for abandoned cut worktrees
  - Exclusive ownership of each temporary cut worktree
affects: ["09-15", "09-16", PRCUT-03]
tech-stack:
  added: []
  patterns: [advisory owner lock, scoped worktree cleanup]
key-files:
  created: []
  modified:
    - src/cut/mod.rs
    - src/cut/report.rs
    - tests/harness/contract.rs
key-decisions:
  - "Use the same owner lock for legacy candidates and recheck the worktree registration while holding it."
requirements-completed: ["PRCUT-03"]
coverage:
  - id: D1
    description: "Startup cleanup removes abandoned cut worktrees, reports the count on success and refusal, and preserves unrelated registrations."
    requirement: PRCUT-03
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_removes_a_leftover_whose_owner_is_gone"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_removes_a_leftover_whose_directory_is_missing"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::a_refused_cut_still_sweeps_leftovers"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_leaves_the_users_own_stale_worktree_registered"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_with_no_leftover_reports_zero"
        status: pass
    human_judgment: false
  - id: D2
    description: "A cut skips a held owner lock and reserves a different worktree, then removes its own worktree and lock after replay."
    requirement: PRCUT-03
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_leaves_a_worktree_whose_owner_is_alive"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_removes_a_leftover_whose_lock_is_free"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_leaves_no_worktree_and_no_lock_file_behind"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::two_cuts_use_different_worktrees"
        status: pass
    human_judgment: false
commits: 4
plan_head_before: 7747966709234748461739b8689d7ce6713275a6
plan_head_after: 01ff8a463e3994a619d7fc3aad4426d4b1255ea4
actuals:
  tokens: 5223
  tasks: 2
  commits: 4
duration: 47min
completed: 2026-12-12
---

# Phase 09 Plan 14: Cut Worktree Sweep Summary

`wsx cut` sweeps its abandoned temporary worktrees before replay and reports how many it removed. A cut reserves its own `PID-N` worktree with a held `PID-N.lock`, so another cut skips it.

Execution started at 2026-12-12T15:21:06Z in `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Accomplishments

- The startup sweep considers Git registrations and directories directly under the cut root. It removes registered paths individually with the existing forced worktree removal adapter, including registrations whose directory is missing.
- Successful and refused cuts carry `leftovers_removed` in JSON. The human verdict prints the count when it is positive. A failed cleanup emits a warning and leaves the cut free to proceed.
- The replay guard reserves a new lock file and takes its advisory lock before adding the worktree. It holds the handle while replay and cleanup run, removes the worktree first, and then unlinks the lock file.
- The publication-hook fixture observed both the earlier held worktree and a different `PID-N` worktree during the cut. The current cut's worktree and lock disappeared after it returned.
- A bare lock file with no registered worktree or directory remains reserved. The sweep only considers worktrees or directories, as planned.

## Task commits

| Task | RED | GREEN |
| --- | --- | --- |
| Sweep and report leftover worktrees | `d2784f0` | `cf93bac` |
| Keep worktrees with live owners | `54c567d` | `01ff8a4` |

## TDD Gate Compliance

- The sweep RED ran only `contract::cut_removes_a_leftover_whose_owner_is_gone`. The cut exited 0 and the test failed because the removal count was 0 instead of 1. Nextest exited 100 and GSD returned `RED_EVIDENCE_OK`.
- The ownership RED ran only `contract::cut_leaves_a_worktree_whose_owner_is_alive`. The parent test held the fixture's lock through a successful cut, which reported one removal instead of zero. Nextest exited 100 and GSD returned `RED_EVIDENCE_OK`.
- Fmt and clippy passed on both RED trees. All seven Task 1 tests and all six Task 2 tests passed.
- A scratch-only control widened the worktree selection to include prunable registrations outside the cut directory. The user-registration test failed on the assertion that the unrelated path stayed registered. Nextest exited 100. The restored selection passed the same test.

## Verification

- The full host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest reported 1,696 passed and 28 skipped. The committed code matches the tested diff fingerprint.
- Both RED records, the scope control, and the host full-gate log are under `target/gsd/09-14-*`. The schema, dependencies, CI configuration, oracle fixtures, and phase validation document have no diff.
- Cargo machete, pinned cargo-deny with a local offline advisory database copy, and image parity passed. Worktree Graphify refreshed and indexes `sweep_leftovers()`, `sweep_worktree()`, and `CutLock`.
- Tests ran on host Git 2.56.1 with isolated Git fixtures. The pinned-image execution and phase verifier belong to the remaining phase work.

## Deviations from Plan

- The sweep takes the same path lock for a candidate that has no lock file, then refreshes the registration under that lock. This gives concurrent sweepers one owner for legacy candidates. Both lock consumers check that the locked inode is still linked at the expected pathname before acting.
- The temporary worktree guard is installed before the Git add. When a failed add leaves the name unregistered, the guard can remove any residual directory and release its reservation. The named cleanup test covers successful replay and a conflict refusal. The failed-add fallback was checked by inspection.
- The sandbox blocked the automatic Graphify log append. The local Graphify refresh completed.

## Commit gate

The Task 2 commit hook initially read `gpt-6.3-astra` from the shared Codex config and rejected the `gpt-6.2-sol` trailer confirmed by the active session log. Operator `denniyahh` selected `retry-after-guard-ready` in DevFlow. The normal signed commit retry succeeded as `01ff8a4` with the verified `gpt-6.2-sol` trailer. The retry kept the hooks enabled.

## Advisory self-check

The scoped cleanup check passed on scratch fixtures. The build and test claims describe the host full gate and its tested diff. No staged leaks were reported by the commit hook. Filesystem behavior without advisory locking is the plan's reasoned limit and was not reproduced.

## Self-Check: PASSED

The three implementation and test files exist. All four task commits are signed and reachable. The tested diff fingerprint and committed GREEN diff match.
