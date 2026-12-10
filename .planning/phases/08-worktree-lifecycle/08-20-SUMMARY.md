---
phase: 08-worktree-lifecycle
plan: 20
subsystem: worktree
tags: [wsx-rm, ref-transaction, concurrency, gap-closure]
status: complete
requires: ["08-19"]
provides:
  - "git::RefTransaction / Repo::prepare_ref_transaction: one git update-ref --stdin child held from prepare to commit; Drop aborts"
  - "wsx rm removes its worktree only under a prepared transaction that verifies the integration and workspace refs and deletes branch and record together (#59)"
  - "error kind worktree_changed (git_failed, exit 6) when rm's worktree left the branch mid-run (#59)"
affects: [wsx rm, plan 08-21 (reuses the transaction)]
tech-stack:
  added: []
  patterns: ["A held git update-ref --stdin child as a lock scope around a non-ref operation (git worktree remove)"]
key-files:
  created: [src/git/transaction.rs]
  modified: [src/git/mod.rs, src/git/spawn.rs, src/git/testing.rs, src/exit.rs, src/worktree/rm.rs, tests/harness/contract.rs, docs/worktree.md, docs/exit-codes.md]
decisions:
  - "rm's worktree re-check accepts an entry on the branch or detached while a rebase rewrites it, the same predicate as rm's holders, so --force on a rebasing holder behaves as before"
  - "Mutation for rm_keeps_the_integration_ref_locked_while_it_removes is dropping the integration-ref Verify (orchestrator decision), replacing the plan's commit-before-removal mutation, which failed on the exit code"
metrics:
  duration: 27m
  completed: 2026-12-10
actuals:
  tokens: 9350
  tasks: 3
  commits: 6
plan_head_before: d4a5164d1189eb57c05bbd4490573f5a8017b424
plan_head_after: 5a00e667269849eb23afdf88a78b0fdcb67e52eb
---

# Phase 8 Plan 20: rm removes under a prepared ref transaction Summary

wsx rm now holds the integration ref, the workspace ref, the branch and the record locked in one prepared `git update-ref --stdin` transaction from its last check to its commit, removes the worktree inside it, re-checks that the worktree still holds the branch, and commits the branch and record deletes together; any failure before the commit changes nothing. Closes #59 (commit e194702, `Fixes #59.`).

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit d4a5164d1189eb57c05bbd4490573f5a8017b424.

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 | 2dfbcb5 | test(08-20): pin rm against concurrent ref changes |
| 1 | 70d3d49 | fix(08-20): remove under a prepared ref transaction (Refs #59.) |
| 2 | 36faac1 | test(08-20): pin rm when its worktree switches branch |
| 2 | e194702 | fix(08-20): re-check rm's worktree under its transaction (Fixes #59.) |
| 3 | 8ed543c | docs(08-20): document rm's ref transaction |
| 3 | 5a00e66 | test(08-20): register the transaction tests as a scrubbed suite |

## Base count (measured at d4a5164)

- `contract::rm_`: 41 tests run: 41 passed (target/gsd/08-20-rm-base.log), as the plan predicted.

## Task 1: prepared ref transaction

- Subject `contract::rm_removes_nothing_when_the_branch_ref_is_locked`: RED exit 100 on "feature/x's worktree directory" (exit 6 passed, worktree gone). target/gsd/08-20-red-59-lock.json: RED_EVIDENCE_OK. After the fix: passes.
- Subject `contract::rm_keeps_the_integration_ref_locked_while_it_removes`: RED exit 100 on origin/develop (left c8cd224a.., the rewound value; right 23516175.., the value before rm). target/gsd/08-20-red-59-rewind.json: RED_EVIDENCE_OK. After the fix: passes.
- Control `contract::rm_removes_a_landed_branch_through_a_pass_through_git`: passed before and after.
- Unit tests, each alone after the fix: `git::transaction::tests::` a_prepared_transaction_blocks_a_concurrent_update_of_a_verified_ref, aborting_a_prepared_transaction_changes_no_ref, committing_a_prepared_transaction_applies_every_update, a_create_inside_an_existing_ref_name_fails_prepare, closing_the_input_of_a_prepared_transaction_releases_its_locks: each 1 passed; module filter 5 tests run: 5 passed.
- rm sweep: 44 tests run: 44 passed (base 41 plus 3).
- Tracer gate (automated verify re-run: verdict and the named tests): passed, continued.

## Task 2: worktree re-check

- Subject `contract::rm_removes_nothing_when_its_worktree_switches_branch_mid_run`: RED exit 100 on the exit assertion (left Some(0), right Some(6); wsx removed the switched worktree). target/gsd/08-20-red-59-switch.json: RED_EVIDENCE_OK. After the fix: passes (exit 6, kind worktree_changed, worktree on refs/heads/other, refs unchanged).
- Controls: the pass-through control and the Task 1 subjects pass after the fix.
- rm sweep: 45 tests run: 45 passed (base 41 plus 4) (target/gsd/08-20-rm-after.log). `rg -q -F '"worktree_changed"' src/exit.rs`: exit 0.

## Mutations (after the GREEN commits, working tree only, each restored with `git diff --quiet HEAD -- src` exit 0)

| Mutation | Test | Result |
|---|---|---|
| Plan's: commit the transaction before `worktree_remove` | rm_keeps_the_integration_ref_locked_while_it_removes | exit 100, but on the exit assertion (left Some(6), right Some(0)): `git worktree remove` refused "contains modified or untracked files" once the branch was deleted under the worktree. Not the origin/develop assertion the plan stated: stop rule 2, reported |
| Orchestrator's replacement: drop the integration-ref Verify | rm_keeps_the_integration_ref_locked_while_it_removes | exit 100 on origin/develop (left c8cd224a.., right 23516175..) |
| Skip `require_still_held` | rm_removes_nothing_when_its_worktree_switches_branch_mid_run | exit 100 on the exit assertion (left Some(0), right Some(6)) |

## Gates (at 5a00e66, `git diff --quiet HEAD -- src tests docs` exit 0 at each start)

- `scripts/check.sh all`: exit 0; target/gsd/08-20-all.log ends `==> check.sh: all OK` (1510 tests run: 1510 passed, 41 skipped).
- `mac-run scripts/check-in-container.sh all`: exit 0; target/gsd/08-20-container.log ends `==> check.sh: all OK` (1510 tests run: 1510 passed, 41 skipped).
- An earlier `scripts/check.sh all` at 8ed543c exited 100 on `git::testing::discovering_suites_are_the_modules_that_rerun_scrubbed` (stop rule 3, reported); fixed by 5a00e66 below.

## Deviations from Plan

**1. [Orchestrator decision] Task 1 mutation replaced**
- The plan's mutation (commit before removal) turned the test red on the exit code, not origin/develop's value (table above). The orchestrator chose dropping the integration-ref Verify instead; it turned the test red on origin/develop.

**2. [Rule 3 - Blocking] docs/exit-codes.md row moved into Task 2's fix commit**
- `exit::tests::exit_codes_doc_lists_every_class_and_kind` requires every classified kind in docs/exit-codes.md, so the `worktree_changed` row went into e194702 rather than Task 3's docs commit.

**3. [Rule 1 - Bug] Re-check also accepts a rebasing holder**
- The plan's re-check named only an entry whose branch is the branch ref. rm's holders also count a worktree detached while a rebase rewrites the branch, which `--force` can remove; the re-check uses the same predicate (`sync::is_rebasing`) so that case is not turned into worktree_changed. Commit e194702.

**4. [Orchestrator-allowed] src/git/testing.rs registered the new suite**
- `git::transaction::tests` calls `rerun_scrubbed()`, so the guard test requires it in DISCOVERING_SUITES. Added in its own commit 5a00e66 (file not named by the plan).

**5. [Rule 3] Dead-code expectations**
- `RefUpdate::Create` (first caller in 08-21) and `RefTransaction::abort` (rm aborts by drop) carry `#[cfg_attr(not(test), expect(dead_code, ...))]`, the project's pattern; `RefTransaction` is not re-exported (no caller names the type).

## Deferred Issues

- `Repo::delete_ref_in`'s doc comment (src/git/merge.rs) still says `wsx rm` passes the main worktree; rm no longer calls it (only `delete_ref` does). merge.rs is outside this plan's files; left for a later edit.

## Self-Check: PASSED

- src/git/transaction.rs exists; commits 2dfbcb5, 70d3d49, 36faac1, e194702, 8ed543c, 5a00e66 are ancestors of HEAD; both gate logs end `==> check.sh: all OK`.
