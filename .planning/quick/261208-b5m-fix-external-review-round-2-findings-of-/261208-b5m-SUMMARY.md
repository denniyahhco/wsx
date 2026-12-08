---
phase: quick-261208-b5m
plan: 01
subsystem: sync
tags: [sync, external-review, replace-refs, failed-merge, symbolic-ref, untracked]
requires: [07.1 fixes through 2d8b64f]
provides: [fixes for agy round-2 findings R2-1..R2-5c, issues #30-#36]
affects: [src/git/worktrees.rs, src/git/merge.rs, src/git/mod.rs, src/exit.rs, src/sync/mod.rs, docs/sync.md, docs/exit-codes.md]
tech-stack:
  added: []
  patterns: [occurrence-counted fake git interception (at_occurrence / counted)]
key-files:
  created: []
  modified: [src/git/worktrees.rs, src/git/merge.rs, src/git/mod.rs, src/exit.rs, src/sync/mod.rs, docs/sync.md, docs/exit-codes.md]
decisions:
  - "R2-2: a proven abort after a failed unmerged listing elsewhere returns the listing's own git_failed (exit 6); no new kind"
  - "R2-3: new kind worktree_state_unreadable (class git_failed, exit 6), scoped to the pending_operation read beside a refused-to-start merge"
  - "R2-5b: refuse_symbolic swallows a failed replace-ref check or peel into the Repoint advice (is_ok), rather than propagating the replace-ref refusal"
status: complete
duration: 21m
completed: 2026-12-08
actuals:
  tokens: 13600
  tasks: 4
  commits: 15
plan_head_before: 2d8b64fe97495fcaa35552ceb70d64362ae00491
plan_head_after: 04160edf2df3790ef9d8facaa559bfe81d035326
---

# Quick 261208-b5m: fix external review round 2 findings of 2d8b64f (phase 07.1) Summary

All seven agy round-2 findings reproduced and are fixed: replace refs off for `git status` and the untracked diff, `failed_merge` tests that hit the read they name, an abort on a failed listing elsewhere, a new `worktree_state_unreadable` kind, a no-follow walk in `on_disk`, peeled `symbolic_ref` advice, and the symbolic check before manifest errors.

## Per finding

Every RED run below was one test alone (`scripts/check.sh test -E 'test(=sync::tests::<name>)'`), exit 100, with the quoted text found in its log.

### R2-1: replace ref written during the run changes status and the untracked diff — #30
- Tests: `replace_ref_written_during_the_fetch_does_not_dirty_the_worktree`, `replace_ref_written_during_the_fetch_does_not_hide_an_untracked_file`.
- RED commit `41a2383`: both failed with `Refused(DirtyWorktree ...)`. After the status fix alone, the untracked test failed with `sync failed as git_failed: ... exited 2: error: The following untracked working tree files would be overwritten by merge: b.txt` (agy's diff-tree reproduction confirmed).
- Fix commit `f5ac8b2` (`STATUS_ARGS` and the untracked `diff-tree` start with `--no-replace-objects`; docs/sync.md Replace refs limit names both). Follow-up `c625ee4`: two holder-check tests matched the status child by argv position (see Deviations).
- Negative control: the `STATUS_ARGS` prefix removed in the working tree made the dirty test fail with `Refused(DirtyWorktree { paths: [extra.txt] })`; the diff-tree prefix removed made the untracked test fail with `sync failed as git_failed`. Both reverted, `git diff --quiet -- src/` clean. Each test also asserts that the replace ref still names R after the run, which shows the ref was really written.

### R2-4: failed_merge tests no longer reach the read they name — #31
- Tests rewritten: `pending_operation_read_failure_elsewhere_is_merge_not_aborted` (fails git-dir read occurrence 2), `merge_head_read_failure_elsewhere_is_merge_not_aborted` (occurrence 1), `own_merge_aborted_elsewhere_before_its_judgement_is_git_failure` (aborts at git-dir read 2); each asserts the count of matching children.
- Test commit `0db015d` (`Closes #31`; no separate fix commit, per plan).
- Mutation before the rewrite: dropping `.map_err(unread)` from the pending read, and reducing the own condition to `own`, both left their tests PASSING (exit 0). That reproduces the defect.
- Mutation after the rewrite (negative control): the same mutations failed with `failed_merge: Err(GitFailed { argv: ["rev-parse", "--absolute-git-dir"] ...` and `failed_merge: Ok(Refused(MergeNotCommitted { aborted: false, stderr: [] }))`. Reverted (file restored from a saved copy, `cmp` equal).

### R2-2: own merge left mid-merge elsewhere when the unmerged listing fails — #32
- Tests: new `unmerged_listing_failure_elsewhere_aborts_the_merge`; changed `unmerged_listing_failure_elsewhere_is_merge_not_aborted` (now says_aborted, MERGE_HEAD gone). `judged_from_w2_through` now takes the Output and returns the previous tip.
- RED commit `46ec3ab`: `failed_merge: Err(MergeNotAborted { ... aborted: false ...` and `wsx did not run git merge --abort in <work>, because it could not list the unmerged paths:`.
- Fix commit `adb6e8f`: elsewhere, a failed listing runs `abort_and_verify`; a proven abort returns the listing's git_failed. The unused "could not list the unmerged paths" form was removed from the code, the display test and docs/sync.md. The git_failed row describes the new behaviour.
- Negative control: `unmerged_listing_failure_elsewhere_is_merge_not_aborted`, where the check after the abort also fails, still returns merge_not_aborted (PASS). Gate tests `failed_abort_elsewhere_is_merge_not_aborted`, `failed_check_after_the_abort_is_merge_not_aborted`, `own_conflict_elsewhere_is_aborted` and `git::tests::merge_not_aborted_names_git_status` passed.

### R2-3: unreadable state beside a refused merge mislabelled merge_not_aborted — #33
- Test: `pending_operation_read_failure_beside_a_refused_merge_is_unreadable_state` (exit 128 + `MERGE_REFUSED_TO_START`, fails git-dir read 1, exactly 1 ran).
- RED commit `198938e`: `left: "merge_not_aborted"`.
- Fix commit `bf3794f`: `git::Error::WorktreeStateUnreadable`, Display ending `git -C <worktree> status` (with the same fallback when the path cannot be quoted), classified `(GitFailed, "worktree_state_unreadable")`, plus a git_cases entry and the display test `worktree_state_unreadable_names_git_status`. Rows were added to docs/sync.md and docs/exit-codes.md, and the merge_not_aborted no-abort form is now limited to a merge sync may have started. Follow-up `04160ed`: variant count 32 to 33 in `every_git_error_has_its_class` (see Deviations).
- Negative control: `pending_operation_read_failure_elsewhere_is_merge_not_aborted`, the same failed read on sync's own merge, still returns merge_not_aborted (PASS).

### R2-5a: symlink inside an untracked nested repository reported as git_failed — #34
- Tests: `symlinked_directory_in_an_untracked_nested_repository_is_refused`, `dangling_symlink_in_an_untracked_nested_repository_is_refused`.
- RED commit `137c767`: both failed with `sync failed as git_failed: ... would be overwritten by merge: sub/dir`.
- Fix commit `48ef121`: `on_disk` lstats each leading component. An absent component means not in the way. A real directory continues the walk. A symlink, a file or an unreadable component is in the way. The docs/sync.md untracked row names the symlink/file case.
- Negative control: `untracked_nested_repository_holding_no_written_path_is_merged_into`, a real directory chain without the written path, still merges (PASS). The neighbours `untracked_file_in_a_nested_repository_is_refused` and `..._is_not_listed` passed. A `test(~untracked) | test(~collides)` run passed 30 of 30.

### R2-5b: symbolic_ref advice fails for an annotated-tag target — #35
- Test: `symbolic_workspace_branch_to_an_annotated_tag_advice_keeps_the_branch`.
- RED commit `e6ff48f`: `git update-ref --no-deref refs/heads/workspace/dev refs/tags/v1 exited Some(128)`, with stderr `trying to write non-commit object`.
- Fix commit `70593a3`: Keep prints `git update-ref --no-deref <ref> '<target>^{commit}'` (through shell_word). Keep is chosen only when the replace-ref check passes and the target peels to a commit; otherwise Repoint, whose text is now "It points at no commit". Doc comments, the display test and the docs/sync.md symbolic_ref row were updated.
- Negative control: `symbolic_workspace_branch_advice_keeps_the_branch` (a branch target) runs its new printed advice to exit 0 (PASS). The neighbours `dangling_symbolic_workspace_branch_is_refused` and `symbolic_workspace_branch_is_refused` passed.

### R2-5c: symbolic workspace branch to a blob / manifest-less branch not refused — #36
- Tests: `symbolic_workspace_branch_to_a_blob_is_refused`, `symbolic_workspace_branch_to_a_branch_without_a_manifest_is_refused`, and the control `workspace_branch_without_a_manifest_is_not_a_symbolic_ref`.
- RED commit `bee213d`: `left: "manifest_unreadable"` and `left: "manifest_missing"`. The control passed before the fix.
- Fix commit `a681dfa`: `sync::run` runs `refuse_symbolic` on every resolve error that names the workspace branch (`workspace_branch_of`: WorkspaceBranchMissing and the four manifest errors), then returns the original error. The docs/sync.md symbolic_ref row was updated.
- Negative control: `workspace_branch_without_a_manifest_is_not_a_symbolic_ref` still returns manifest_missing after the fix (PASS). `missing_workspace_branch_is_not_a_symbolic_ref` passed.

## Final gate

`scripts/check.sh all` exit 0: 1328 tests run, 1328 passed, 42 skipped. The first run exited 100 with 3 failures (the Deviations below), and it passed after the two follow-up commits. Plan checks: 6 `fix(07.1): ... (#N)` subjects (counted two ways), `worktree_state_unreadable` and `^{commit}` are present in docs/sync.md, bin/wsx, tests/sandbox.sh, Cargo.toml and Cargo.lock are unchanged, and `## Attribution` is present in #30-#36. `graphify update .` ran (exit 0).

## Deviations from Plan

**1. [Rule 1 - Bug] Two holder-check tests matched the status child by argv position**
- Found during: final `check.sh all`.
- Issue: `branch_switched_after_the_holder_checks_is_refused` and `commit_and_switch_after_the_holder_checks_reports_the_fresh_tip` keyed their fake git on `$1 = --no-optional-locks`. After #30's `STATUS_ARGS` change the wrapper never fired.
- Fix: match `$1 = --no-replace-objects`, `$2 = --no-optional-locks`, `$3 = status`. Commit `c625ee4` (Refs #30).

**2. [Rule 1 - Bug] Variant count in `every_git_error_has_its_class`**
- Found during: final `check.sh all`. The new variant made it 33 against the pinned 32. Commit `04160ed` (Refs #33).
- Both broke because the per-fix gates ran only the plan's listed neighbours. They are separate commits, not amended into the fix commits, because an interactive rebase is unavailable here.

**3. Commit subjects over 72 characters**: the #30 and #36 fix commits were amended locally (unpushed) to shorter subjects. The #30 fix hash is `f5ac8b2` (it was `e70af9f` before the amend).

**4. R2-5b choice:** a failed `refuse_replace_refs()` inside `refuse_symbolic` falls back to the Repoint advice instead of propagating. This follows the plan's "a failed peel costs only less specific advice" and keeps the kind `symbolic_ref`.

## Scratch cleanup

Created and removed: `target/quick-261208-b5m/` (issue bodies, RED/control logs, a saved copy of src/sync/mod.rs) and the plan ledger `.git/worktrees/phase-07.1/gsd-plan-head-before-quick-261208-b5m-01`. Both were confirmed gone. No background PIDs were started. The test Scratch dirs under `target/tmp` are removed by the tests themselves, and none matching this task's tests remain.

## Self-Check: PASSED
- Commits 41a2383, f5ac8b2, 0db015d, 46ec3ab, adb6e8f, 198938e, bf3794f, 137c767, 48ef121, e6ff48f, 70593a3, bee213d, a681dfa, c625ee4, 04160ed are on HEAD (git log 2d8b64f..HEAD, 15 commits).
