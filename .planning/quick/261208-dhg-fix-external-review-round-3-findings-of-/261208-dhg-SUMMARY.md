---
phase: quick-261208-dhg
plan: 01
subsystem: sync
tags: [sync, git, replace-refs, symbolic-ref, untracked, review-fixes]
status: complete
requires: []
provides:
  - "Git::with_replace_objects_off: GIT_NO_REPLACE_OBJECTS=1 on every child, set after the local-env scrub"
  - "model::workspace_branch: the configured or single inferred workspace branch"
affects: [src/git/spawn.rs, src/sync/mod.rs, src/git/mod.rs, src/git/merge.rs, src/model/mod.rs, docs/sync.md]
tech-stack:
  added: []
  patterns: ["one helper adapter applied at sync::run entry instead of per-command flags"]
key-files:
  created: []
  modified: [src/git/spawn.rs, src/sync/mod.rs, src/git/mod.rs, src/git/merge.rs, src/model/mod.rs, docs/sync.md]
decisions:
  - "#38: wsx's own worktree keeps git's error on a failed pending read; only elsewhere && !own becomes worktree_state_unreadable"
  - "#39: model::workspace_branch returns None when wsx.sourceBranch is set but not a valid branch name (mirrors resolve, which never infers in that case)"
duration: 13min
completed: 2026-12-08
actuals:
  tasks: 5
  commits: 10
plan_head_before: e824ff382c978fc2b2126da680683f0a330dfafc
plan_head_after: 3a20075685cb376d664009a701a16984714f61b7
---

# Quick 261208-dhg: Fix external review round 3 findings (#37-#41) Summary

Sync now runs every git child with `GIT_NO_REPLACE_OBJECTS=1` through one helper adapter, reports a failed state read beside a merge not proven its own as `worktree_state_unreadable`, refuses symbolic-ref cycles and symbolic workspace branches before other resolve errors, and no longer reports an untracked nested repository whose blocker the outer repository ignores.

## Per finding

| Issue | Tests | Test commit | Fix commit | Negative control (pre-fix, each test run alone, exit 100) |
|---|---|---|---|---|
| #37 | `sync::tests::every_sync_git_child_runs_with_replace_objects_off`, `replace_ref_of_the_workspace_tip_written_during_the_fetch_does_not_change_the_abort`, `replace_ref_of_the_record_written_during_the_fetch_does_not_hide_the_rewrite`, `replace_ref_of_the_fetched_tip_written_during_the_fetch_does_not_stop_the_fast_forward` | e6d6c27 | cce1f54 | enumeration: `git children without GIT_NO_REPLACE_OBJECTS=1: ["", "config -z ...", ..., "merge --abort", ...]` (every child, the abort included); abort: `the abort staged poisoned.txt: poisoned.txt`; rewrite: `sync: git fetch ... exited 1: error: object <t0> is a commit, not a blob` (see note); fast-forward: `sync: git update-ref --no-deref -m wsx sync: fast-forward refs/heads/develop <blob> <t0> exited 128: fatal: update_ref failed ... trying to write non-commit object` |
| #38 | `sync::tests::pending_operation_read_failure_after_an_untracked_refusal_elsewhere_is_unreadable_state`, `pending_operation_read_failure_beside_a_cherry_pick_elsewhere_is_unreadable_state` | 7e5d8fd | 5c13edd | both: `left: "merge_not_aborted"` / `right: "worktree_state_unreadable"` |
| #41 | `sync::tests::merge_proven_own_stays_own_when_replaced_before_its_judgement` (new); `own_merge_aborted_elsewhere_before_its_judgement_is_git_failure` renamed `merge_gone_before_its_judgement_is_git_failure` | d06754f (test-only, `Closes #41`) | n/a | injection moved to read 1: exit 100, `failed_merge: Ok(Refused(OperationInProgress { operation: Merge }))`; restored file sha256 matched the recorded one (528ac8c0...7a27) and the test passed again |
| #39 | `sync::tests::symbolic_workspace_branch_to_itself_is_refused`, `symbolic_workspace_branch_in_a_two_ref_cycle_is_refused`, `symbolic_workspace_branch_is_refused_before_a_missing_base_ref`, `inferred_symbolic_workspace_branch_is_refused_before_a_missing_base_ref` | b521ba5 | bcba833 | cycles: `left: "git_failed"` (`git symbolic-ref -q refs/heads/workspace/dev exited 128: fatal: No such ref`); base ref, configured and inferred: `left: "base_ref_missing"` |
| #40 | `git::merge::tests::untracked_overwrites_skips_an_ignored_symlink_inside_a_nested_repository` | 6250c0e | a3b9a92 | `left: ["block", "sub/"]` / `right: ["block"]` |

Docs: 3a20075 `docs(07.1): state the round 3 sync fixes (#37 #38 #39 #40)`.

After each fix, the finding's tests and the plan's neighbour/control tests passed, each run alone. The must-still-trip controls held: `pending_operation_read_failure_elsewhere_is_merge_not_aborted` is still merge_not_aborted (#38); `missing_workspace_branch_is_not_a_symbolic_ref` and `workspace_branch_without_a_manifest_is_not_a_symbolic_ref` keep their kinds (#39); `dangling_symlink_in_an_untracked_nested_repository_is_refused` and `symlinked_directory_in_an_untracked_nested_repository_is_refused` still list the repository (#40).

`scripts/check.sh all`: exit 0, 1340 tests run, 1340 passed, 42 skipped. `graphify update .`: exit 0. `bin/wsx`, `tests/sandbox.sh`, `Cargo.toml` and `Cargo.lock` are unchanged since e824ff3. Every subject is `type(07.1): ...` and at most 72 characters.

## Deviations from Plan

**1. [Rule 1 - RED text differs] #37 rewrite test's pre-fix failure**
- **Found during:** Task 1 RED.
- **Issue:** The plan expected the failure text `Merged`. Instead, the fetch itself failed: the replace ref of the record (t0 → blob) that the upload-pack wrapper writes is honoured by the `git fetch` child, which then reads t0 as a blob (`error: object <t0> is a commit, not a blob`, exit 1). That is the same defect, a replace ref written during the run changing what a sync child reads, and it shows up earlier. The fix makes the test pass, which confirms this reading.
- **Commit:** e6d6c27 (gated on `rg -F 'is a commit, not a blob'`).

**2. [Rule 1 - legibility] #40 assertion compares lossy strings**
- **Issue:** Comparing `Vec<Vec<u8>>` prints the paths as byte arrays, so the expected text `sub/` never appeared in the RED log. The assertion now compares UTF-8-lossy strings, so the log reads `left: ["block", "sub/"]`.

**3. #37 enumeration test strips leading `--` options before matching `merge --abort`, `log -g` and `update-ref`.** Some argvs lead with `--no-replace-objects`. The value check still covers every recorded line.

**4. #39 interpretation:** `model::workspace_branch` returns `None` for a `wsx.sourceBranch` that is set but not a valid branch name, rather than falling back to an inferred candidate. This mirrors `resolve`, which never infers when the key is set. The behaviour differs only when the configured name is invalid.

No pinned expectation conflicted. The only existing test rewritten was the `WorktreeStateUnreadable` Display unit test, which the plan expected to change.

## Self-Check: PASSED

- Commits e6d6c27, cce1f54, 7e5d8fd, 5c13edd, d06754f, b521ba5, bcba833, 6250c0e, a3b9a92, 3a20075 are on feature/phase-07.1 (`git rev-list --count e824ff3..HEAD` = 10).
- Scratch: `target/quick-261208-dhg/` (RED logs, nc-41.log, gate logs) and the plan ledger file in the git dir were removed after this SUMMARY was written. Test fixtures cleaned up their own `target/tmp/git-unit-*` directories, and none are left. The fixed-name `target/tmp/*` directories belong to the suite's script tests and are rewritten on every run. No background process was started.
