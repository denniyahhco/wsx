---
phase: 07-workspace-sync
plan: 05
subsystem: sync
tags: [sync, refusal, dirty-worktree, worktree, grafts, shallow, tracer, tdd]
status: complete

requires: ["07-04"]
provides:
  - "Repo::tracked_changes (git status porcelain v2 with --no-show-stash and --ignore-submodules=untracked), parse_status_paths, STATUS_ARGS"
  - "git::PendingOperation with word(); Repo::pending_operation and Repo::rebasing_branch, both read under one rev-parse --absolute-git-dir"
  - "WorktreeEntry.locked; git::Error::StaleWorktree { locked } with a fix that unlocks a locked entry first"
  - "git::HistoryUse { Push, Sync } and the during field of GraftsPresent and ShallowRepository"
  - "sync::Refusal::DirtyWorktree { paths } and OperationInProgress { operation }, both kind dirty_worktree"
  - "sync's holder lookup (holder_of) and worktree_dir_exists, shared by the workspace holder and the local fast-forward"
  - "Harness: dirty_workspace_refused with its Clean control, fixture steps dirty_then_advance, untracked_then_advance and cherry_pick_conflict"
affects: [07-06, 07-07, 07-09, 07-11]

estimate:
  tokens: 92000
  tasks: 3
actuals:
  tokens: 20379
  tasks: 3
  commits: 6
plan_head_before: e3d814030e3f2bc4aecdc8af0cc2bdcaf18c4a96
plan_head_after: 5f1b34bddf6cc1da02c31a65a5749e7b8deef4b9

tech-stack:
  added: []
  patterns:
    - "Per-worktree markers are read under the path rev-parse --absolute-git-dir prints, stripped of exactly one LF, never through LF-separated --git-path batches"
    - "A worktree path is a directory only by std::fs::metadata (symlinks followed); git is never started in a missing one"

key-files:
  created: []
  modified:
    - src/git/worktrees.rs
    - src/git/mod.rs
    - src/git/repo.rs
    - src/exit.rs
    - src/guard/mod.rs
    - src/sync/mod.rs
    - src/sync/report.rs
    - tests/harness/sync.rs
    - tests/harness/contract.rs

key-decisions:
  - "A locked holder whose directory is gone keeps exit 5 (stale_worktree), but its fix says to unlock it first: git worktree prune leaves locked entries, measured on this host"
  - "The local fast-forward's holder rule reuses the workspace holder lookup, so a detached worktree must also be non-prunable before its rebase head-name is read"
  - "dirty_workspace_refused's oracle side records what the oracle was observed to do: exit 0, develop fast-forwarded, workspace/dev merged, src/a.txt left modified"

requirements-completed: []

coverage:
    human_judgment: false

duration: 22min
completed: 2026-12-06
---

# Phase 7 Plan 05: refusals before the fetch Summary

`wsx sync` now refuses before it fetches anything when the workspace worktree has uncommitted changes to tracked files, naming each file, or is in the middle of a merge, rebase, cherry-pick or revert, naming the two commands that finish or undo it. Untracked files and a stash do not count. A workspace worktree whose directory is gone is the stale-worktree refusal (exit 5), and a grafted or shallow repository is refused (exit 5) in sync's own words.

## Tasks

1. **Task 1 (tracer): a dirty workspace worktree is refused before anything changes.** RED `9779e6d`, GREEN `8f17e36`. The tracer gate re-ran the verify loop and the full gate after GREEN, and both passed.
2. **Task 2: an operation in progress is named, a missing holder is a stale worktree.** RED `3791e1f`, GREEN `ace8e13`
3. **Task 3: grafts and a shallow history refuse sync in its own words.** RED `8aea3fb`, GREEN `5f1b34b`

## TDD Gate Compliance

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::dirty_workspace_refused::rust)'` exited 100, and `target/gsd/07-05-red-evidence.json` printed `RED_EVIDENCE_OK`. Semantic assessment: the target failed on its planned assertions. Exit code was expected 1 and got 0. `refs/remotes/origin/develop`, `develop` and `workspace/dev` moved where `no_change(1)` expects them unmoved, and stderr lacked the dirty refusal. There was no build or fixture fault.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=sync::tests::rebase_in_progress_is_refused_by_name)'` exited 100, and `target/gsd/07-05-red-evidence-2.json` printed `RED_EVIDENCE_OK`. Semantic assessment: the outcome assertion failed with left `Refused(NotCheckedOut)` and right `Refused(OperationInProgress { operation: Rebase })`, because the rebase detached HEAD. The fixture's rebase stopped as planned.
- **Task 3 RED:** `scripts/check.sh test -E 'test(=sync::tests::grafted_repo_is_refused)'` exited 100, and `target/gsd/07-05-red-evidence-3.json` printed `RED_EVIDENCE_OK`. Semantic assessment: `refused()` panicked with `sync returned Ok: Merged`, where an error of kind `grafts_present` is expected.
- Every RED commit was gated on `scripts/check.sh fmt` and `clippy`. After each GREEN commit, `scripts/check.sh all` exited 0 and the log ended `==> check.sh: all OK`: `target/gsd/07-05-t1-all.log`, `07-05-t2-all.log` and `07-05-all.log`.

## Verification

- All three verify loops passed every listed test, each run singly with `--no-tests=fail`: 15 tests for Task 1, 18 for Task 2 and 8 for Task 3. Task 3's second check (the full gate, last log line `==> check.sh: all OK`) passed.
- Recorded oracle outcome for `dirty_workspace_refused`, observed by running the oracle side: exit 0. `develop` was fast-forwarded to `feat: add b`, and `workspace/dev` got the merge `chore: sync develop into workspace/dev`. `src/a.txt` was left at `changed` in `work`, and the merge's tree has the committed `a`. This matches the plan. The Clean control (an untracked `scratch.txt` only) merges on both sides, and `scratch.txt` stays.
- Negative control for the broken-symlink test: with `worktree_dir_exists` changed to treat any `symlink_metadata` success as present, `locked_detached_worktree_behind_a_broken_symlink_is_passed_over` failed with the `canonicalize … No such file or directory` Io error. The test was then restored.
- The `moved_submodule_is_listed_despite_ignore_all` and `stash_with_show_stash_is_clean` controls ran inside those tests. Plain `git status --porcelain=v2` printed nothing for the moved submodule under `ignore=all`. Without `--no-show-stash`, git printed a `# stash 1` record.
- Acceptance greps: `"--ignore-submodules=untracked"` 1 and `"--no-show-stash"` 1 in src/git/worktrees.rs. `first caller in phase 7` has no match in src/git/mod.rs (exit 1). `HistoryUse::Push` appears 2 times in src/guard/mod.rs. `assert_eq!(cases.len(), 27` is unchanged.

### Contract cases added to sync_cases

| Case | Exit | Check |
|------|------|-------|
| refused_dirty | 1 | no error key; refusal.kind dirty_worktree; refusal.paths of length 1 |
| refused_in_progress | 1 | refusal.kind dirty_worktree; refusal.paths []; message contains `git cherry-pick --continue` (cherry_pick_conflict) |
| grafted | 5 | kind grafts_present; GIT_GRAFT_FILE set on CaseInput::default() |
| shallow | 5 | kind shallow_repository; shallow(name) with the default input |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The stale-worktree fix was wrong for a locked holder**
- **Found during:** Task 2 GREEN
- **Issue:** this plan routes a locked holder whose directory is gone to `StaleWorktree`. That refusal said "(git lists it as prunable)" and printed `git worktree prune`. On this host, `git worktree prune` left such a locked entry registered: after the prune, `git worktree list` still listed it as `locked`.
- **Fix:** `WorktreeEntry` gains `locked` (parsed from the `locked` field), and `StaleWorktree` gains `locked`. The prunable wording is unchanged, byte for byte. For a locked entry, the wording says git worktree prune keeps it and tells the user to unlock it with `git worktree unlock` and its path, then run `git worktree prune`. `locked_holder_whose_directory_is_gone_is_stale_worktree` asserts the unlock text, and `missing_holder_is_stale_worktree` asserts the prunable text. `Repo::siblings` (test-only) builds it with `locked: false`.
- **Files modified:** src/git/worktrees.rs, src/git/mod.rs, src/git/repo.rs, src/exit.rs, src/sync/mod.rs
- **Commit:** ace8e13

**2. [Rule 3 - Blocking] RED commits carry stubs and variants so the tests compile**
- As in 07-04, the RED commits use `#[cfg_attr(not(test), expect(dead_code, ...))]` or `#[expect(dead_code, ...)]` on the stubs (`tracked_changes`, `parse_status_paths`, `pending_operation`, `rebasing_branch`), on `STATUS_ARGS`, `PENDING_MARKERS`, `PendingOperation::word`, the new `Refusal` variants, `HistoryUse::Sync` and the `during` fields. The report arms are empty. Each GREEN commit removed its attributes, and the plan diff has no `expect(dead_code` left.
- **Commits:** 9779e6d, 3791e1f, 8aea3fb (added); 8f17e36, ace8e13, 5f1b34b (removed)

**3. [Plan fact] Two "passed over" tests pass at RED**
- The plan's round-3 ledger says `locked_detached_worktree_behind_a_broken_symlink_is_passed_over` fails at RED with an Io error. It passed at RED, as did `locked_detached_worktree_whose_directory_is_gone_is_passed_over`, because the RED stubs never read a detached entry.
- The guard these tests exist for was shown to bite by the negative control under Verification. An existence-only check fails them with that Io error.

**4. [Contract detail] Step 5's rebase rule also skips a prunable entry**
- The local fast-forward's holder rule calls the same `holder_of` as the workspace holder lookup. So a detached entry must be non-prunable as well as present before its `head-name` is read. Plan step 5 listed only "no branch, path exists". The added condition can only pass over an entry git already marks gone.

The `--no-fail-fast` flag is not accepted by `scripts/check.sh test`. Diagnostic multi-test runs used one `-E` regex filterset; every gate run used single `test(=name)` filters.

RED evidence is under `target/gsd/` (gitignored), where the plan and 07-01 to 07-04 put it.

## Known Stubs

None. A scan of the plan diff for TODO, FIXME, placeholder, unimplemented, `todo!` and `expect(dead_code` found nothing.

## Self-Check: PASSED
