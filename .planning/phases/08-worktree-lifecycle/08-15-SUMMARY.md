---
phase: 08-worktree-lifecycle
plan: 15
subsystem: worktree
tags: [landed-check, wsx-rm, gap-closure, remerge-diff]
status: complete
requires: ["08-14"]
provides:
  - "landed::check counts changes made in the branch's own merge commits (#53)"
  - "a hand fast-forward onto a workspace merge keeps what its other parents brought as the branch's own (#56)"
affects: [wsx rm]
tech-stack:
  added: []
  patterns: ["git diff-tree --remerge-diff for what a merge changed itself; octopus against its first parent"]
key-files:
  created: []
  modified: [src/git/patches.rs, src/worktree/landed.rs, docs/worktree.md]
decisions:
  - "A merge's own paths are its remerge-diff paths; an octopus merge counts every path against its first parent (git skips remerge-diff for it)"
  - "A carrying own merge off the integration ref blocks the commits step"
  - "A workspace-line merge absorbed whole keeps what its other parents brought in (Absorbed::kept) as the branch's own"
metrics:
  duration: 27m
  completed: 2026-12-10
actuals:
  tokens: 6609
  tasks: 3
  commits: 5
plan_head_before: 6d3b57394d41fc96fa7d6626946d035b7a67d5aa
plan_head_after: a96137f38ce85d478bf9896ecae9de2ae9bff656
---

# Phase 8 Plan 15: Landed check sees merge-commit changes and hand fast-forwards Summary

wsx rm's landed check now counts what a branch changed in its own merge commits (remerge-diff paths; octopus merges against their first parent) and keeps the commits a hand fast-forward onto a workspace merge brought in as the branch's own, closing #53 and #56.

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit 6d3b57394d41fc96fa7d6626946d035b7a67d5aa.

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 RED | f1e48cd | test(08-15): pin changes made in an update merge's resolution |
| 1 GREEN | 83df2f8 | fix(08-15): count changes made in the branch's own merges (Fixes #53.) |
| 2 RED | ac89361 | test(08-15): pin own commits behind a hand fast-forward |
| 2 GREEN | efb282b | fix(08-15): keep own commits behind a fast-forwarded land (Fixes #56.) |
| 3 | a96137f | docs(08-15): name merge-commit changes and hand fast-forwards |

## TDD Gate Compliance

### #53 (Task 1)

- a_file_added_while_resolving_an_update_conflict_is_not_landed: RED ("no_changes", []), nextest exit 100 on the verdict assertion; target/gsd/08-15-red-53.json verdict RED_EVIDENCE_OK. After: ("not_landed", ["m.txt"]).
- a_conflict_resolution_combining_both_sides_is_not_landed: RED ("commits", []), exit 100. After: ("not_landed", ["a.txt"]).
- a_file_added_in_an_octopus_merge_is_not_landed: RED ("no_changes", []), exit 100. After: ("not_landed", ["evil.txt"]).
- Controls, pass before and after: a_file_added_in_a_commit_after_an_update_merge_is_not_landed ("not_landed", ["m.txt"]), an_octopus_merge_of_personal_changes_is_no_changes ("no_changes", []); a_merged_feature_branch_counts_as_the_branchs_own_change and squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash pass after.
- Sweeps: before fix 23 tests run: 23 passed (target/gsd/08-15-landed-before-53.log); after 26 passed landed (08-15-landed-after-53.log), 30 passed contract::rm_ (08-15-rm-after-53.log).
- Mutations (after 83df2f8, each restored, `git diff --quiet HEAD -- src` exit 0):
  - (a) carrying merges' paths left out of P: a_file_added_while_resolving_an_update_conflict_is_not_landed exit 100, left ("no_changes", []).
  - (b) commits step ignores carrying merges: a_conflict_resolution_combining_both_sides_is_not_landed exit 100, left ("commits", []).
  - (c) octopus merge sent to the remerge-diff child: a_file_added_in_an_octopus_merge_is_not_landed exit 100; check fails with GitBadOutput "...\"<id>\\0diff: warning: Skipping remerge-diff for octopus merges.\\n\" names the merge <id>, not a path", so the merge's id and git's warning are never read as a path.

### #56 (Task 2)

- a_change_landed_in_the_workspace_then_fast_forwarded_by_hand_is_not_landed: RED ("no_changes", []), exit 100; target/gsd/08-15-red-56.json verdict RED_EVIDENCE_OK. After: ("not_landed", ["a.txt"]).
- squash_of_a_change_fast_forwarded_by_hand_onto_its_land_is_content: RED ("no_changes", []), exit 100. After: ("content", []).
- a_sibling_change_fast_forwarded_by_hand_is_not_landed: RED ("content", []), exit 100. After: ("not_landed", ["x.txt"]) (accepted false refusal, T-08-44).
- Controls, pass before and after: a_change_landed_in_the_workspace_is_not_landed_without_a_fast_forward ("not_landed", ["a.txt"]); squash_after_a_fast_forward_update_is_content with its record moved to the fast-forwarded tip (D-30) ("content", []). That record move is the only change to an existing test.
- Sweeps: before fix 27 tests run: 27 passed (08-15-landed-before-56.log); after 30 passed landed (08-15-landed-after.log), 30 passed contract::rm_ (08-15-rm-after.log).
- Mutation (after efb282b): kept left empty: a_change_landed_in_the_workspace_then_fast_forwarded_by_hand_is_not_landed exit 100, left ("no_changes", []); restored, `git diff --quiet HEAD -- src/worktree/landed.rs` exit 0.

## Gates (at a96137f, `git diff --quiet HEAD -- src tests docs` exit 0 before each)

- `scripts/check.sh all`: exit 0; target/gsd/08-15-all.log ends "==> check.sh: all OK" (1484 tests run: 1484 passed, 41 skipped).
- `mac-run scripts/check-in-container.sh all`: exit 0; target/gsd/08-15-container.log ends "==> check.sh: all OK" (1484 tests run: 1484 passed, 41 skipped).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] squash_base lists reachable commits with merges**
- **Found during:** Task 1 GREEN
- **Issue:** the plan gives squash_base the own commits and the carrying merges, but squash_base listed an entry's reach with `rev-list --no-merges`, so a carrying merge could never be found in it and passing it would be a no-op.
- **Fix:** squash_base reads the reach with `commits_not_on` (merges included); its rule (newest entry from which none of the given commits is reachable) is unchanged, and for non-merge own commits the result is identical.
- **Files modified:** src/worktree/landed.rs
- **Commit:** 83df2f8

**2. [Implementation choice] unlanded set from one ordered walk**
- The commits step's unlanded set is `commits_not_on(tip, [integration, fork])` filtered by the own commits and carrying merges, instead of a second own_commits call; this gives the plan's newest-first order and lets Task 2's kept commits (reachable from a whole-absorbed merge) count without a second rule. own_commits and carrying_merges share one filter, own_of.

## Known Stubs

None.

## Self-Check: PASSED
