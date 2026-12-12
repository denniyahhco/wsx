---
phase: 09-pr-cut-replay
plan: 02
subsystem: repository-model
tags: [git, cut, worktree, tdd]
status: complete
requires: []
provides:
  - Blob-valued cut record names participate in workspace candidate exclusion
  - Existing commands preserve detached cut worktrees and stale registrations
affects: [PRCUT-03, PRCUT-06, "09-03"]
tech-stack:
  added: []
  patterns: [byte-exact record name matching, paired worktree fixture controls]
key-files:
  created: []
  modified:
    - src/model/mod.rs
    - tests/harness/contract.rs
key-decisions: []
requirements-completed: ["PRCUT-03", "PRCUT-06"]
coverage:
  - id: D1
    description: "A blob cut record excludes its branch from workspace inference. Removing the record restores the candidate."
    requirement: PRCUT-03
    verification:
      - kind: unit
        ref: "src/model/mod.rs#model::tests::cut_recorded_branch_is_not_a_candidate"
        status: pass
      - kind: unit
        ref: "src/model/mod.rs#model::tests::branch_without_a_cut_record_is_a_candidate"
        status: pass
      - kind: unit
        ref: "src/model/mod.rs#model::tests::cut_record_without_its_branch_changes_no_candidate"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::check_skips_a_branch_with_a_cut_record"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::check_lists_a_second_candidate_without_a_cut_record"
        status: pass
    human_judgment: false
  - id: D2
    description: "Sync, check, and new behave the same with two detached leftovers, and each preserves both registrations. An empty pre-push check also preserves them."
    requirement: PRCUT-06
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::sync_ignores_leftover_cut_worktrees"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::check_ignores_leftover_cut_worktrees"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::new_ignores_leftover_cut_worktrees"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::sync_refuses_a_missing_worktree_that_holds_the_workspace_branch"
        status: pass
    human_judgment: false
actuals:
  tokens: 3513
  tasks: 2
  commits: 4
duration: 24min
completed: 2026-12-11
plan_head_before: f20670928783c10a261fde95c9a19bdfe293a25b
plan_head_after: fea932512935152d3b747ae3721faa3454027d64
---

# Phase 9 Plan 02 Summary

Workspace inference skips branches named by blob cut records. Sync, check, and new preserve both intact and directory-less detached cut worktree registrations, including the read-only pre-push check run after check.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Task commits

| Task | Commits |
| --- | --- |
| Candidate selection and blob-valued refs | `1ef497a` RED and `9f2ab3e` GREEN |
| Existing commands and leftover worktrees | `b9b0178` stale-holder control and `fea9325` detached-worktree tests |

## TDD Gate Compliance

The model and binary subjects each exited 100 before implementation. The model's named test ran after confirming the record type and reached `WorkspaceCandidates` naming `workspace/dev` and `workspace/dev-x-pr`. The binary reported the same two candidates and exited 3 instead of 0. GSD accepted the model JUnit as `RED_EVIDENCE_OK`. The eight named checks passed after implementation. The control without a record still lists both candidates and the stale record with no matching branch has no effect. The four-child resolution test passed.

The stale-holder control passed before adding the leftover subjects. Changing the missing detached entry to a checkout of `workspace/dev` made the sync subject exit 100, with binary exit 5 and `stale_worktree`. Restoring the detached entry passed. The test logs and the RED record are under `target/gsd/`.

## Verification

- `scripts/check.sh all` exited 0 and printed `==> check.sh: all OK`. Nextest reported 1,553 passed and 41 skipped.
- The eight candidate checks, four leftover checks, restore check, `cargo machete`, and `scripts/check.sh deps` passed.
- Image parity and the Graphify code graph refresh passed.

## Advisory self-review

The stale-holder control in the plan says exit 1. The existing binary contract reports exit 5 for a `stale_worktree` error, which the control and mutation both observed. The tests preserve that contract. The detached subject cases passed with no changes to `src/sync/mod.rs`.

The source diff is confined to repository inference and the contract test harness. The staged secret scanner found no leaks. There were no changes to build configuration, CI, or dependencies. The full run was on the host. Pinned-image execution and phase verification remain pending.

## Self-Check: PASSED

All four signed task commits are reachable and the plan's code passes its named checks and full host gate.

## Next plan

Ready for 09-03.
