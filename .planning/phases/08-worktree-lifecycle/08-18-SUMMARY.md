---
phase: 08-worktree-lifecycle
plan: 18
subsystem: worktree
tags: [wsx-rm, dirty-check, submodules, gap-closure]
status: complete
requires: ["08-17"]
provides:
  - "Repo::flagged_paths: assume-unchanged and skip-worktree entries present on disk (git ls-files -v -z)"
  - "Repo::filled_gitlinks: gitlinks whose worktree directory holds any entry (git ls-files -s -z)"
  - "wsx rm counts both as dirty_worktree; --force removes them, including an initialised submodule (#57, #58)"
affects: [wsx rm]
tech-stack:
  added: []
  patterns: ["Dirt widened by chaining extra git listings into rm's BTreeSet of dirty paths"]
key-files:
  created: []
  modified: [src/git/worktrees.rs, src/worktree/rm.rs, tests/harness/contract.rs, docs/worktree.md]
decisions:
  - "A missing flagged path (e.g. a sparse skip-worktree entry) and a gitlink path that is missing or not a directory are skipped, as the plan states; no false refusal for sparse checkouts"
metrics:
  duration: 23m
  completed: 2026-12-10
actuals:
  tokens: 4259
  tasks: 3
  commits: 5
plan_head_before: 149fd72c2038600661f7a62c8e9f32ecf74aa22c
plan_head_after: 7481bfe31e48ba983aa97a4d4e1f67652aa66bb5
---

# Phase 8 Plan 18: rm refuses work git status hides Summary

wsx rm without --force now refuses `dirty_worktree` for files marked assume-unchanged or skip-worktree and for any submodule directory holding anything (an initialised submodule included), and `--force` removes a worktree with an initialised submodule instead of failing with exit 6; closes #57 and #58.

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit 149fd72c2038600661f7a62c8e9f32ecf74aa22c.

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 | 5b66922 | test(08-18): pin edits hidden from git status |
| 1 | fd6571b | fix(08-18): count assume-unchanged and skip-worktree edits as dirty (Fixes #57.) |
| 2 | 0a17459 | test(08-18): pin work in submodule directories |
| 2 | 71bbec6 | fix(08-18): count filled submodule directories as dirty (Fixes #58.) |
| 3 | 7481bfe | docs(08-18): name hidden edits and submodule directories as dirty |

## #57: edits hidden by assume-unchanged or skip-worktree (Task 1)

| Test | RED (before fix) | After fix |
|---|---|---|
| contract::rm_refuses_an_edit_hidden_by_assume_unchanged | nextest exit 100, rm_result exit assertion left Some(0) right Some(1) (wsx removed the worktree); RED_EVIDENCE_OK (target/gsd/08-18-red-57.json) | exit 0 |
| contract::rm_refuses_an_edit_hidden_by_skip_worktree | nextest exit 100, left Some(0) right Some(1) | exit 0 |
| control contract::rm_refuses_a_dirty_worktree | exit 0 | exit 0 |
| control contract::rm_refuses_untracked_files | exit 0 | exit 0 |

rm sweep: base 32 tests run, 32 passed (target/gsd/08-18-rm-base.log); after Task 1, 34 run, 34 passed (base plus 2).

Mutation M1 (drop the `flagged_paths` chain in `dirt`): rm_refuses_an_edit_hidden_by_assume_unchanged exit 100 on the exit assertion (left Some(0), right Some(1)); restored, `git diff --quiet HEAD -- src` exit 0.

Tracer gate: the subjects, controls and sweep passed at the fix commit before Task 2 began.

## #58: submodule directories (Task 2)

| Test | RED (before fix) | After fix |
|---|---|---|
| contract::rm_refuses_files_in_an_uninitialised_submodule_directory | nextest exit 100, left Some(0) right Some(1) (sub/notes.txt deleted); RED_EVIDENCE_OK (target/gsd/08-18-red-58.json) | exit 0 |
| contract::rm_refuses_an_initialised_submodule_without_force | nextest exit 100, left Some(6) right Some(1) (git worktree remove exit 128, "working trees containing submodules cannot be moved or removed") | exit 0 |
| contract::rm_force_removes_a_worktree_with_an_initialised_submodule | nextest exit 100, left Some(6) right Some(0) | exit 0 |
| control contract::rm_removes_a_worktree_with_an_empty_submodule_directory | exit 0 | exit 0 |

rm sweep after Task 2: 38 run, 38 passed (base plus 6; target/gsd/08-18-rm-after.log).

Mutation M2 (drop the `filled_gitlinks` chain in `dirt`): rm_refuses_files_in_an_uninitialised_submodule_directory exit 100 on the exit assertion (left Some(0), right Some(1)); restored, `git diff --quiet HEAD -- src` exit 0.

## Gates (Task 3)

Both run at 7481bfe with `git diff --quiet HEAD -- src tests docs` exiting 0 at start.

- `scripts/check.sh all`: exit 0; target/gsd/08-18-all.log ends `1496 tests run: 1496 passed (1 slow), 41 skipped` / `==> check.sh: all OK`.
- `mac-run scripts/check-in-container.sh all`: exit 0; target/gsd/08-18-container.log ends `1496 tests run: 1496 passed, 41 skipped` / `==> check.sh: all OK`.
- `git status --porcelain -- src tests docs`: empty after the mutations.

## Deviations from Plan

None - plan executed exactly as written.

## Self-Check: PASSED
