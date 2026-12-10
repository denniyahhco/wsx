---
phase: 08-worktree-lifecycle
plan: 21
subsystem: worktree
tags: [wsx-new, ref-transaction, gap-closure]
status: complete
requires: ["08-20"]
provides:
  - "wsx new writes the record through a prepared ref transaction around git worktree add: the branch, its worktree and its record, or none of them (#60)"
affects: [wsx new, wsx rm (every branch new makes is recorded)]
tech-stack:
  added: []
  patterns: ["Prepare a ref create before a non-ref operation, commit after; Drop aborts on failure"]
key-files:
  created: []
  modified: [src/worktree/new.rs, src/git/transaction.rs, tests/harness/contract.rs, docs/worktree.md]
decisions:
  - "The record's reflog comes from the transaction's --create-reflog -m RECORD_REASON, replacing update_ref_logged on the create and attach paths; the existing reflog assertion in new_creates_the_branch_its_worktree_and_its_record passes unchanged"
metrics:
  duration: 11m
  completed: 2026-12-10
actuals:
  tokens: 2460
  tasks: 2
  commits: 3
plan_head_before: 39deb493582bfa343b2c1582758a727f00f10e04
plan_head_after: c85d73bca78a3e1a2bb707c23c7ffee7329e8c57
---

# Phase 8 Plan 21: new writes its record in a prepared transaction Summary

wsx new now prepares the record's create in a `git update-ref --stdin` transaction before `git worktree add` and commits it after, on both the create and the attach paths; a record name git cannot lock (a kept `refs/wsx/new/feature` in the way of `refs/wsx/new/feature/x`) fails with exit 6, `git_failed`, before the branch or worktree exist. Closes #60 (commit 72016ea, `Fixes #60.`).

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit 39deb493582bfa343b2c1582758a727f00f10e04.

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 | 8c78dd8 | test(08-21): pin new when its record is blocked |
| 1 | 72016ea | fix(08-21): write new's record in a prepared transaction (`Fixes #60.`) |
| 2 | c85d73b | docs(08-21): say new creates nothing when its record is blocked |

## TDD Gate Compliance

- RED, create subject `contract::new_creates_nothing_when_the_record_ref_is_blocked`: nextest exit 100 at contract.rs:3038, "feature/x exists" (exit 6 and `git_failed` assertions passed first). Evidence target/gsd/08-21-red-60.json: `RED_EVIDENCE_OK`.
- RED, attach subject `contract::new_attaches_nothing_when_the_record_ref_is_blocked`: nextest exit 100 at contract.rs:3376, "…/work/.worktrees/feature/x exists" (log target/gsd/08-21-red-60-attach.log).
- Controls before the fix: `new_creates_the_branch_its_worktree_and_its_record` and `new_attaches_an_existing_branch_without_a_worktree` passed (1 test run: 1 passed each).
- GREEN at 72016ea: both subjects and both controls pass, one command per test.
- Sweep `test(/^contract::new_/)`: base 28 passed (target/gsd/08-21-new-base.log), after 30 passed (target/gsd/08-21-new-after.log) = base + 2.
- Mutation (after the GREEN commit, working tree only): `prepare_ref_transaction` moved after `worktree_add` in the create path → `new_creates_nothing_when_the_record_ref_is_blocked` exit 100, "feature/x exists" (target/gsd/08-21-mutation.log). Restored with `git checkout -- src/worktree/new.rs`; `git diff --quiet HEAD -- src` exit 0.

## Gates

- `scripts/check.sh all` at c85d73b: exit 0, 1512 tests run: 1512 passed, 41 skipped; last line `==> check.sh: all OK` (target/gsd/08-21-all.log).
- `mac-run scripts/check-in-container.sh all` at c85d73b: exit 0, 1512 tests run: 1512 passed, 41 skipped; last line `==> check.sh: all OK` (target/gsd/08-21-container.log).
- `git diff --quiet HEAD -- src tests docs` exit 0 before each gate.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Removed RefUpdate::Create's dead_code expectation**
- **Found during:** Task 1 GREEN
- **Issue:** src/git/transaction.rs carried `#[cfg_attr(not(test), expect(dead_code, reason = "first caller in plan 08-21"))]` on `RefUpdate::Create`; with new as its caller the expectation goes unfulfilled and clippy `-D warnings` fails.
- **Fix:** removed the attribute (one line); the plan's file list did not name transaction.rs.
- **Files modified:** src/git/transaction.rs
- **Commit:** 72016ea

## Known Stubs

None.

## Self-Check: PASSED
