---
phase: 08-worktree-lifecycle
reviewed: 2026-12-09T00:00:00Z
depth: deep
files_reviewed: 3
files_reviewed_list:
  - src/worktree/landed.rs
  - tests/harness/contract.rs
  - docs/worktree.md
findings:
  critical: 0
  warning: 9
  info: 6
  total: 15
  necessity: 0
status: issues_found
---

# Phase 08: Code Review Report (gap-closure pass, plan 08-14)

**Reviewed:** 2026-12-09
**Depth:** deep
**Files Reviewed:** 3 (the 08-14 diff `205d0ef..dc698e8`; helpers traced: `Repo::own_commits`, `patch_id_of`, `patch_ids`, `first_parent_line`, `first_parent_merges`, `commits_not_on` in `src/git/patches.rs`; `landed::absorbed`, `own_commits`, `fork`, `integration_patch_ids`)
**Status:** issues_found

## Summary

**CR-02 is resolved.** `squash_base` (`landed.rs:137-152`) takes as the squash base the newest absorbed entry that reaches none of the branch's own commits, else the fork. After the first `wsx land`, every later workspace commit reaches that land merge, so every later update entry is skipped. The base is then a workspace commit that holds no own commit, and `diff(base, tip)` contains every own change. It can also contain changes that are not the branch's own (later workspace commits, sibling lands, synced upstream edits), but those can only make the step refuse.

**Removal without `--force`:** no wsx-only order was found that removes a branch whose own change is not on origin/develop. A base can hide an own change only by holding that change's content without holding the commit. Through wsx-only commands, that happens only when the change reached the workspace through `wsx sync` of an upstream squash, so the change is on origin/develop. The one exception is that squash being reverted upstream later, which D-22 accepts as landed. Under D-31, an own commit is never in `brought`: it is reachable from every later update merge's first parent. So `own` cannot lose one. Whole entries (D-29 fast-forwards) are already in `not`, so they never reach an own commit. These conclusions come from reading the code; no counterexample was found to simulate.

**False refusal:** found in one shape, WR-09, reproduced in git plumbing with a control. The change did not cause it: the pre-fix base refuses there too.

**Tests:** the unit and contract subjects assert exact path lists (`expect("not_landed", &["a.txt"])`; `assert_rm_refuses_exactly(&["src/n.txt"])`, which compares the JSON `paths` exactly and checks `assert_kept`). Both positive controls stop at the content step, so neither exercises `squash_base` (IN-07). The tests were not run in this review.

## Narrative Findings (AI reviewer)

## Warnings

### WR-09: An update that brings back a land merge together with a non-own edit to an own path makes a genuinely squash-landed branch refuse (new, pre-existing behaviour)

**File:** `src/worktree/landed.rs:137-152` (`squash_base`), `src/worktree/landed.rs:111-116`
**Issue:** When one update merge's workspace parent reaches both the branch's land merge and a workspace commit that edits an own path but is not on the integration branch (typically a sibling branch's `wsx land` touching the same file), `squash_base` skips that entry. If no older entry exists, it falls back to the fork. `diff(fork, tip)` then includes the sibling's edit, so the combined patch-id does not match the upstream squash. The `commits` step fails too, because each single commit differs from the squash. `differing` names the path, since the sibling's edit is not upstream, so `wsx rm` refuses `not_landed` even though every own change is on origin/develop, and `--force` is the only way out. The order is: c1 (a.txt line 2), `wsx land`, a sibling lands a change to a.txt line 9, `wsx update`, c2 (b.txt line 5), and the upstream squash holds c1 and c2.

This was simulated in a scratch repository with `check`'s plumbing (`rev-list`, `diff-tree -p --no-renames`, `patch-id --stable`):
- Subject (land before the workspace edit, then one update): own `[c1, c2]`, differing `[a.txt]`, base = fork, squash step no match, commits step no match, so `not_landed [a.txt]`.
- Control (the same edits in the order of `squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash`, where an earlier update absorbs the workspace edit): base = the workspace commit, squash step matches. The pre-fix base does not match. This reproduces that unit test's stated RED and GREEN values, so the simulation agrees with the code.

The pre-fix base (the newest entry, the land merge) refuses in the subject as well, so this is not a regression. The same shape arises with a synced upstream edit to an own path in place of the sibling's land, once the integration edits that path again after the squash (D-22's case). The behaviour is fail-safe, but D-22 promises that such a squash counts as landed.
**Fix:** Make the squash patch contain the own changes only, not depend on picking an ancestor. For example, build the base tree as the tip with the own commits' `P` changes reverted (`git merge-tree --write-tree` / a scratch-index `git revert --no-commit` of `own`, oldest last), then take `patch-id(diff(base_tree, tip, P))`. Alternatively, accept the behaviour and document it in `docs/worktree.md`'s squash row. Add a unit test of the subject order above with an exact expected value either way.

### WR-07: The update-merge rule also changes the unrecorded and fallback-fork paths, which the plan says are unchanged (carried forward, still holds)

**File:** `src/worktree/landed.rs:94-98`, `src/worktree/landed.rs:227-240`
**Issue:** Unchanged by 08-14 (line numbers moved). When the fork is the integration merge base, workspace commits between that base and the branch's cut are reachable from both parents of an update merge, and they count as the branch's own. `squash_base` adds one effect: with the fork at the integration merge base, `squash_base` scans every entry back to that fork, and an entry that reaches such a misattributed workspace commit is skipped as if it held own work. This can only refuse.
**Fix:** As before: keep the old exclusion when the fork is not the record, and add an `rm --force` contract test on an unrecorded branch with an update merge that asserts the exact `discarded.paths`.

### WR-08: A branch made with git and landed is removed as `no_changes` after `wsx new` writes its record at the tip (carried forward, still holds)

**File:** `src/worktree/new.rs:280-288`, `src/worktree/new.rs:322-350`, `src/worktree/new.rs:407-415`
**Issue:** Unchanged by 08-14; this is the operator's call (D-04/D-31).
**Fix:** As before.

### WR-01: `wsx update` reports an untracked file blocking a fast-forward as exit 6 (carried forward, still holds)

**File:** `src/worktree/update.rs:194-196`
**Issue:** Unchanged.
**Fix:** As before: on a refused `--ff-only`, return `Refusal::UntrackedWouldBeOverwritten` from `untracked_overwrites`.

### WR-02: `wsx rm` on a worktree whose directory is gone fails with exit 6, not `stale_worktree` (carried forward, still holds)

**File:** `src/worktree/rm.rs:209-235`
**Issue:** Unchanged.
**Fix:** As before.

### WR-03: Workspace commits reached by a hand fast-forward still count as the branch's own (carried forward; path 1 holds)

**File:** `src/worktree/landed.rs:211-243`, `src/worktree/update.rs:195`
**Issue:** Unchanged by 08-14.
**Fix:** As before (the operator's call).

### WR-04: The pre-push guard turns off when the only inferred workspace branch has a record (carried forward, still holds)

**File:** `src/model/mod.rs:560-565`, `src/guard/mod.rs:134`
**Issue:** Unchanged.
**Fix:** As before.

### WR-05: `rm --force` prints commit subjects to stderr without quoting (carried forward, still holds)

**File:** `src/worktree/report.rs:1052`
**Issue:** Unchanged.
**Fix:** As before.

### WR-06: A kill or failed record compare-and-swap between the fast-forward and the record move leaves a record that no re-run repairs (carried forward, still holds)

**File:** `src/worktree/update.rs:189-198`, `src/worktree/new.rs:326-345`
**Issue:** Unchanged.
**Fix:** As before: move the record first and restore it if the fast-forward fails.

## Info

### IN-07: The positive controls never reach `squash_base` (new)
**File:** `tests/harness/contract.rs:5414-5422`, `src/worktree/landed.rs:687-700`
**Issue:** `rm_removes_a_branch_whose_earlier_and_later_changes_are_squash_landed` and `squash_of_both_changes_around_a_land_and_an_update_is_content` return at the content step (`landed.rs:107-108`), before the squash base is computed. They pass under any base rule, including "always the fork", so neither can detect a base rule that wrongly refuses. Only the unit test `squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash` covers the success path. No binary-level test reaches `landed: squash` after a land and an update.
**Fix:** Add a contract control in which a later origin/develop edit to an own path follows the squash, so the content step fails, and expect `removed` with `landed: squash`.

### IN-06: `check`'s doc comment has an unwrapped 122-character line (new)
**File:** `src/worktree/landed.rs:74`. **Fix:** Reflow the sentence that the 08-14 edit spliced in; rustfmt does not wrap comments.

### IN-01: Four copies of the run/report/exit code path in the CLI (carried forward, still holds)
**File:** `src/cli/mod.rs:395-621`. **Fix:** As before.

### IN-02: A not-landed verdict with no fork gives an empty path list (carried forward, still holds)
**File:** `src/worktree/landed.rs:86-91`. **Fix:** As before.

### IN-03: The `checked_out_elsewhere` message claims a check the code does not make (carried forward, still holds)
**File:** `src/worktree/report.rs:899-904`. **Fix:** As before.

### IN-04: Refusal fix text differs from the docs and the other commands (carried forward, still holds)
**File:** `src/worktree/report.rs:94-100`, `src/worktree/report.rs:964-971`. **Fix:** As before.

## Resolved

- **CR-02** (critical): resolved by 08-14 (`squash_base`, `landed.rs:137-152`; subjects `squash_of_only_the_change_after_a_land_and_an_update_is_not_landed` and `rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed`). CR-02's secondary note, that the base missed a true squash of c1+c2, is resolved except for the shape in WR-09.
- **IN-05**: resolved by 08-13 (unchanged).

---

_Reviewed: 2026-12-09_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
