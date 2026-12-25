---
phase: 13-status-and-doctor
plan: "07"
subsystem: git
tags: [git, gix, cleanup, ahead-behind]
requires:
  - phase: 13-status-and-doctor
    provides: Repo::count_ahead_behind, which counts through the git binary (13-12)
provides:
  - src/git/reads.rs with merge base, tree diff and first-parent reads only
affects: [13-06, 13-08, 13-11, status]
actuals:
  tokens: 6084
  tasks: 1
  commits: 1
commits: 1
plan_head_before: e48ac3dcb0b22ab9910f0ae95ba8ca602a1fa0a1
plan_head_after: e56c5aa0407f54c3ea192c34892c90a954a8a1c2
tech-stack:
  added: []
  patterns: []
key-files:
  created: []
  modified:
    - src/git/reads.rs
key-decisions:
  - "[auto] Rename the two trimmed tests whose names mentioned the removed walk: a_commit_with_itself_is_its_own_merge_base and merge_base_peels_an_annotated_tag_like_git."
requirements-completed: [STAT-01]
coverage:
  - id: D1
    description: The gix ahead/behind and range helpers are gone, so Repo::count_ahead_behind is the only ahead/behind count in the code
    requirement: STAT-01
    verification:
      - kind: other
        ref: "! git grep -nw -e 'fn ahead_behind' -e 'fn range_walk' -e 'fn commit_ids' -e 'fn render_ids' -e 'struct AheadBehind' -- src"
        status: pass
    human_judgment: false
  - id: D2
    description: Merge base, tree diff and first-parent reads keep their behaviour and their tests
    requirement: STAT-01
    verification:
      - kind: unit
        ref: "src/git/reads.rs#merge_base_matches_git"
        status: pass
      - kind: unit
        ref: "src/git/reads.rs#tree_diff_matches_git"
        status: pass
      - kind: unit
        ref: "src/git/reads.rs#repeated_reads_return_equal_values"
        status: pass
      - kind: other
        ref: "scripts/check.sh all"
        status: pass
    human_judgment: false
duration: 8min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 07: Remove the gix ahead/behind walk Summary

**`AheadBehind`, `ahead_behind`, `range_walk`, `commit_ids` and `render_ids` are deleted from `src/git/reads.rs`, leaving `Repo::count_ahead_behind`, which asks git, as the only ahead/behind count.**

STAT-01 is listed because the plan carries it. It is not complete: 13-06, 13-08 and later plans carry it too. REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 8 min, over 5 of them the full gate
- **Started:** 2026-12-25T04:13:43Z
- **Completed:** 2026-12-25T04:21:21Z
- **Tasks:** 1
- **Files modified:** 1 (12 lines added, 498 removed)

## Accomplishments

- Before deleting, a search of every tracked file outside `.planning` found no use of the five items outside `src/git/reads.rs`.
- `merge_base`, `tree_diff`, `path_added_by` and `commit_id` have no code change. `merge_base` keeps its `expect(dead_code)`, and the comment explaining `cfg_attr(not(test), ...)` moved to it from the deleted type.
- gix's features are unchanged.

## Task Commits

1. **Task 1: Delete the gix ahead/behind walk and the tests only it needs** - `e56c5aa` (refactor)

## Tests deleted

All nine covered only the removed items:

- `ahead_behind_matches_git`
- `ahead_behind_changes_with_the_pair`
- `range_walk_matches_git`
- `range_walk_changes_with_the_hidden_tip`
- `range_walk_with_every_tip_hidden_is_empty`
- `range_walk_without_tips_is_empty`
- `range_walk_without_tips_refuses_a_missing_hidden_id`
- `range_walk_hides_an_annotated_tag_like_git`
- `range_walk_from_an_annotated_tag_matches_git`

The test helpers `git_ahead_behind`, `git_ids` and `hex` went with them.

## Tests trimmed

| Test at the plan's start | Name now | Removed | Kept |
|---|---|---|---|
| `a_commit_with_itself_is_its_own_merge_base_and_level` | `a_commit_with_itself_is_its_own_merge_base` | ahead/behind of `feat` with itself | both merge-base assertions |
| `parent_and_child_share_the_parent_as_merge_base` | unchanged | ahead/behind of `main` and `main~1` | both merge-base assertions |
| `merge_base_and_ahead_behind_peel_an_annotated_tag_like_git` | `merge_base_peels_an_annotated_tag_like_git` | ahead/behind of `v1` and `feat` | the merge-base assertion |
| `repeated_reads_return_equal_values` | unchanged | the repeated ahead/behind and walk | repeated merge base and tree diff |

A diff of the `#[test]` names before and after shows these nine deletions and two renames and nothing else.

## Verification

| Gate | Result |
|---|---|
| `merge_base_matches_git`, `tree_diff_matches_git`, `repeated_reads_return_equal_values`, each alone | exit 0, 1 passed each |
| The other three trimmed tests, each alone | exit 0, 1 passed each |
| `scripts/check.sh clippy` | exit 0 |
| Search for the five definitions in `src` | no output; 5 lines before the deletion |
| `scripts/check.sh all` | exit 0, 2024 passed, 27 skipped |

Failing controls for the trimmed tests, each on a temporary change that was then reverted:

| Mutation | Result |
|---|---|
| `merge_base` always returns `None` | the self, parent/child and tag tests fail (exit 100); `repeated_reads_return_equal_values` passes, since it compares two equal answers |
| `commit_id` does not peel | `merge_base_peels_an_annotated_tag_like_git` fails (exit 100) |

The plan has no TDD task, so there is no RED record.

## Decisions Made

- [auto] The two new test names above; the plan asked for a rename and left the wording open.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## Not verified

- `scripts/check.sh deps` was not run: no dependency or feature changed.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Later status plans have one ahead/behind source, `Repo::count_ahead_behind`.
- `merge_base` still has no caller outside tests. D-03 does not cover it, so it stays.

## Self-Check: PASSED

`src/git/reads.rs` exists and `e56c5aa` is an ancestor of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
