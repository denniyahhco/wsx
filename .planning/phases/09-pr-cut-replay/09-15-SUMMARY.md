---
phase: 09-pr-cut-replay
plan: "15"
subsystem: cut
tags: [rust, git, refs, process-groups, nextest]
status: complete
requires: ["09-14"]
provides:
  - Failure-injection evidence for replay cleanup and recovery
  - Named refusal when another cut publishes the PR branch first
affects: ["09-16", PRCUT-03, PRCUT-07]
tech-stack:
  added: []
  patterns: [test-only replay callback, expected-absent ref transaction]
key-files:
  created: []
  modified:
    - src/cut/mod.rs
    - src/cut/report.rs
    - tests/harness/contract.rs
key-decisions: []
requirements-completed: ["PRCUT-03", "PRCUT-07"]
coverage:
  - id: D1
    description: "Failure, panic and interruption preserve the unpublished PR refs and clean up or leave a sweepable cut worktree."
    requirement: PRCUT-03
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_whose_second_commit_fails_to_sign_exits_6_and_creates_nothing"
        status: pass
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::a_panic_between_two_replays_removes_the_worktree_and_writes_no_ref"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::an_interrupted_cut_writes_no_ref_and_the_next_cut_sweeps_its_worktree"
        status: pass
    human_judgment: false
  - id: D2
    description: "A missing committer identity and an outright cherry-pick failure preserve Git's original diagnostic."
    requirement: PRCUT-07
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_without_a_committer_identity_is_a_git_failure"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_whose_cherry_pick_fails_outright_exits_6_with_gits_error"
        status: pass
    human_judgment: false
  - id: D3
    description: "A competing publication leaves the winner's refs intact, and a record-only collision keeps the Git error."
    requirement: PRCUT-03
    verification:
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::a_cut_that_loses_the_publish_race_refuses_naming_the_branch"
        status: pass
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::a_publish_that_fails_for_another_reason_is_a_git_failure"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_run_twice_refuses_the_second_time"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_whose_publish_is_rejected_has_removed_only_the_stale_record"
        status: pass
    human_judgment: false
commits: 3
plan_head_before: 7b61b61b8382d62e33681bbb30deb12517fc998b
plan_head_after: b580d4a7b67adde4f31d1c797f0f78406929d4ee
actuals:
  tokens: 5693
  tasks: 2
  commits: 3
duration: 14min
completed: 2026-12-12
---

# Phase 09 Plan 15: Cut Failure and Publication Race Summary

A failed or panicked replay leaves both publication refs absent and cleans up its scratch worktree. An interrupted replay leaves a worktree that the next cut sweeps. If another cut publishes first, the loser reports `pr_branch_exists` with the branch name.

Execution started at 2026-12-12T16:10:17Z in `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Accomplishments

- A signer rejected the second of three replay commits. The binary reported exit 6 with Git's signing error and left both refs absent, the source checkout unchanged, and the cut directory and its registrations empty. The no-identity fixture likewise failed with Git's original identity error and cleaned up.
- The required smudge-filter fixture made `git cherry-pick --no-commit` exit 128. The cut returned exit 6 and `git_failed`, and both JSON and stderr carried `fatal: x.flt: smudge filter boom failed`. Both publication refs stayed absent and the worktree was removed.
- A test-only hook panicked after the first replay commit. The unwind removed the temporary worktree and its lock. The interrupt test sent SIGINT to its scratch child's process group while the second signer waited, confirmed death by signal 2 and absent refs, and confirmed the next cut swept one leftover and published successfully.
- The publish loser performs an exact-name read only after a failed transaction. A branch that appeared yields the existing `pr_branch_exists` kind and a message saying it appeared during the cut. Without that observation, the original Git error propagates.
- The race fixture publishes the winner's branch and blob in one competing transaction and checks that both IDs survive the loser's refusal. The record-only collision fixture keeps the Git error and leaves the branch absent.

## Task commits

| Task | Verification commit | Implementation |
| --- | --- | --- |
| Pin Git failure, panic and interrupt cleanup | `d88cc11` | Existing behavior with test-only injection |
| Refuse the losing publication by branch name | `47cf5ba` | `b580d4a` |

## TDD Gate Compliance

- All five Task 1 tests passed on the restored code. Disabling the drop cleanup made the signing-failure test fail on the leftover assertion. Disabling the sweep made the interrupted-cut test fail on the count of zero. Clearing the outright cherry-pick failure's stderr made the smudge-filter test fail on the missing Git diagnostic while exit 6 and `git_failed` still held. Each control exited 100 and was restored byte for byte.
- The publish-race RED ran only `cut::tests::a_cut_that_loses_the_publish_race_refuses_naming_the_branch`. The competing publication succeeded and the cut returned the Git reference collision error instead of the refusal. Nextest exited 100 and GSD returned `RED_EVIDENCE_OK`. The record-only failure control, fmt and clippy passed on the RED tree.
- All four Task 2 named tests passed on GREEN. The RED record, control logs and named gate logs are under `target/gsd/09-15-*`.

## Verification

- Host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest reported 1,703 passed and 28 skipped. The signed GREEN diff matches the tested fingerprint.
- Cargo machete, the pinned offline cargo-deny check using a local copy of the advisory database, image parity and the local Graphify refresh passed.
- The schema, dependencies, CI definitions, oracle fixtures and phase validation document have no diff. The signer, filter, signals and competing Git writes ran only in scratch fixtures. The injection hook and both call sites compile only for tests.

## Deviations from Plan

- The existing refusal text lives in `src/cut/report.rs`, so GREEN updates it there to distinguish a branch that appeared during publication from one that existed at preflight. Both use the same schema kind.
- The race test installs a winning branch and record together and asserts both IDs. This pins the winner's blob alongside its branch and detects any record write by the loser.

## Advisory self-check

The checks cover the tested host, Git 2.56.1, and the isolated fixture configurations. The interruption evidence comes from the scratch process group, and the race evidence comes from a deterministic competing publication in the test. Phase-level verification and pinned-image execution remain separate gates.

## Self-Check: PASSED

The three implementation and test files exist. All three task commits are signed and reachable. The tested diff fingerprint and committed GREEN diff match.
