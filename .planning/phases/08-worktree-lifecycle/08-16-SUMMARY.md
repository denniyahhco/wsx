---
phase: 08-worktree-lifecycle
plan: 16
subsystem: worktree
tags: [landed-check, wsx-rm, gap-closure, patch-id]
status: complete
requires: ["08-15"]
provides:
  - "landed::check counts a patch-id match only when the diff text on those paths is the same, whitespace and path spelling included (#54)"
affects: [wsx rm]
tech-stack:
  added: []
  patterns: ["Patch { id, text }: git patch-id --stable as the first filter, normalized diff-tree text as the confirmation"]
key-files:
  created: []
  modified: [src/git/patches.rs, src/worktree/landed.rs, docs/worktree.md]
decisions:
  - "Patch text drops index lines and cuts each @@ hunk header to @@; every other byte, paths and whitespace included, stays exact"
  - "Patch is used through its public fields in landed.rs, not re-exported from git/mod.rs, keeping the change inside the plan's two source files"
metrics:
  duration: 21m
  completed: 2026-12-10
actuals:
  tokens: 3944
  tasks: 2
  commits: 3
plan_head_before: fd85236e3c56514ce2d22e4e46bb8e380da0e909
plan_head_after: e1c433a7762a65d678249866c5a9b3d3c24849e7
---

# Phase 8 Plan 16: Patch-id matches confirmed by diff text Summary

wsx rm's landed check now confirms every patch-id match against the diff text on those paths, so a squash or rebase merge that differs only in whitespace, or a new file landed under a differently spaced path, is not landed and rm refuses without --force, closing #54; a squash whose hunk moved after a later integration edit still counts (D-22).

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit fd85236e3c56514ce2d22e4e46bb8e380da0e909.

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 RED | 2e1a8bb | test(08-16): pin patch matches that differ in text |
| 1 GREEN | 705daf1 | fix(08-16): confirm patch-id matches by diff text (Fixes #54.) |
| 2 | e1c433a | docs(08-16): say patch matches are confirmed by text |

## Subjects and control

| Test | RED (before fix) | After fix |
|---|---|---|
| worktree::landed::tests::a_whitespace_only_difference_is_not_landed (renamed from a_whitespace_only_difference_is_still_landed) | ("squash", []), exit 100; RED_EVIDENCE_OK (target/gsd/08-16-red-54.json) | ("not_landed", ["a.txt"]) |
| worktree::landed::tests::a_new_file_matched_only_by_a_differently_spaced_path_is_not_landed | ("squash", []), exit 100 | ("not_landed", ["a b"]) |
| worktree::landed::tests::a_rebase_merge_differing_only_in_whitespace_is_not_landed | ("commits", []), exit 100 | ("not_landed", ["a.txt"]) |
| worktree::landed::tests::squash_after_an_integration_edit_that_shifts_lines_is_squash (control) | passes, ("squash", []) | passes, ("squash", []) |

Every RED value equals the plan's prediction. Named controls far_edit_then_squash_is_squash, later_edit_after_squash_is_squash, rebase_merge_then_far_edit_is_commits and near_edit_then_squash_is_not_landed pass after the fix (each run alone, exit 0).

## Sweeps

- Landed module: base 30 tests run, 30 passed (target/gsd/08-16-landed-base.log); after 33 run, 33 passed (target/gsd/08-16-landed-after.log), base plus 3.
- rm contract: 30 tests run, 30 passed (target/gsd/08-16-rm-after.log).

## Mutations (after 705daf1, working tree only, each restored)

| Mutation | Test | Exit | Value |
|---|---|---|---|
| (a) squash step accepts the patch-id alone (`landed.contains_key(&combined.id)`) | a_whitespace_only_difference_is_not_landed | 100 | ("squash", []) |
| (b) commits step accepts the patch-id alone (`landed.contains_key(&patch.id)`) | a_rebase_merge_differing_only_in_whitespace_is_not_landed | 100 | ("commits", []) |
| (c) normalization keeps `@@` lines whole | squash_after_an_integration_edit_that_shifts_lines_is_squash | 100 | ("not_landed", ["b.txt"]) |

After each restore `git diff --quiet HEAD -- src` exited 0.

## Gates (at e1c433a, `git diff --quiet HEAD -- src tests docs` exit 0 before each)

- `scripts/check.sh all`: exit 0, 1487 tests run, 1487 passed; last line `==> check.sh: all OK` (target/gsd/08-16-all.log).
- `mac-run scripts/check-in-container.sh all`: exit 0, 1487 tests run, 1487 passed; last line `==> check.sh: all OK` (target/gsd/08-16-container.log). The log lists the renamed a_whitespace_only_difference_is_not_landed and not the old name, so it ran this tree.
- `git status --porcelain -- src tests docs` empty afterwards.

## Deviations from Plan

None - plan executed exactly as written. `Patch` is reached through `Repo::patch_ids`/`patch_id_of` and its public fields, so git/mod.rs needed no re-export.

## Known Stubs

None.

## Self-Check: PASSED
