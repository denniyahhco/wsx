---
phase: 08-worktree-lifecycle
reviewed: 2026-12-09T00:00:00Z
depth: deep
files_reviewed: 5
files_reviewed_list:
  - src/worktree/landed.rs
  - src/worktree/update.rs
  - src/worktree/new.rs
  - tests/harness/contract.rs
  - docs/worktree.md
findings:
  critical: 1
  warning: 8
  info: 4
  total: 13
  necessity: 0
status: issues_found
---

# Phase 08: Code Review Report (gap-closure pass, plan 08-13)

**Reviewed:** 2026-12-09
**Depth:** deep
**Files Reviewed:** 5 (the 08-13 diff `e1cd369..f48437e`; helpers traced: `Repo::first_parent_line`, `first_parent_merges`, `own_commits`, `commits_not_on`, `patch_id_of`, `patch_ids` in `src/git/patches.rs`; `rm::run`'s order in `src/worktree/rm.rs`; `new::attach`, `new::record_target`)
**Status:** issues_found

## Summary

08-13 implements D-31 as written: `update.rs:194-196` fast-forwards a recorded branch only when its tip equals its record, `new.rs:330` only when the fork read equals the tip, and `landed::absorbed` (`landed.rs:187-220`) now removes from the branch's own commits only what an update merge brought in (`rev-list <ws-parent> --not <first-parent>`). For the ordinary loop (own commit, land, update, land; a sibling cut from the same workspace commit; a fast-forward of an unstarted branch, after which D-30 moves the fork past the workspace commits) the own set is the branch's own commits only. No workspace commit is counted as the branch's own unless the branch reached it by a hand fast-forward (WR-03), and the issue-50 contract tests pin exact path lists with squash-landed positive controls.

The fix leaves one way for `wsx rm` to remove an unlanded change without `--force` (CR-02). The squash step still takes its base from the newest absorbed entry (`landed.rs:108`). Under D-31 that entry can be a `wsx land` merge that already contains the branch's own commits. The plumbing was reproduced in a scratch repository. The history was own `c1` (a.txt), land, update, own `c2` (b.txt), land, with develop holding only `c2`'s change. There `a.txt` differs at the integration tip, but `patch-id(L1..tip, [a.txt,b.txt])` equals the develop commit's patch-id (`5db2d70…`), so the verdict would be `Landed::Squash`. In the negative control (develop without `c2`) nothing matches, and the true-fork patch `W0..tip` has a different id (`3024991…`). The end-to-end `wsx rm` run was not executed; the verdict follows from `check`'s order at `landed.rs:103-111`.

The unrecorded path is unchanged in `update.rs` and `new.rs`. In `landed.rs` it has changed: see WR-07.

Earlier findings: **IN-05 resolved** (`assert_rm_refuses_exactly` asserts the exact JSON `paths` and `assert_kept`). **WR-03 path 2 resolved**: the started-by-hand branch is no longer fast-forwarded, so `src/x.txt` is no longer counted as its own. WR-03 path 1 and WR-06 still hold, and D-31 makes them stickier.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-02: The squash step's base can be a land merge that already holds the branch's own commits, so a half-landed branch is removed

**File:** `src/worktree/landed.rs:107-111` (base from `absorbed.entries`, filled at `landed.rs:211-215`)
**Issue:** `last_fork = absorbed.entries.first()` assumes the newest absorbed commit comes before every own change made since it. That held while update fast-forwarded a landed branch. Under D-31, update makes `U = merge(c1, L1)`, and the entry it records is `L1`, the `wsx land` merge that contains `c1`. `patch_id_of(L1, tip, P)` then covers only the own changes made after `L1`. If develop holds just those changes (a cherry-picked or separately merged later commit: the `half_landed_is_not_landed` shape), the step returns `Landed::Squash`, even though `differing` still names `c1`'s path. `rm` then deletes the branch, its record and its worktree without `--force`, and `c1`'s change is not on origin/develop. The commands are `wsx new`, commit, `wsx land`, `wsx update`, commit, `wsx land`, `wsx sync`. The scratch reproduction is described in the Summary. Pre-08-13 code also removed this branch, through issue 50's `no_changes`, so 08-13 has narrowed the issue-50 class but not closed it. The same base also makes the step miss a true squash of `c1+c2`, which matters in D-22's case where a later integration edit touches the squashed lines. That miss refuses, which is the safe direction.
**Fix:** Use an absorbed entry as the squash base only when no own commit is reachable from it; otherwise fall back to the next one, then `F`:
```rust
let mut last_fork = &fork;
for entry in &absorbed.entries {
    let reach = repo.own_commits(git, entry, std::slice::from_ref(&fork))?;
    if !reach.iter().any(|c| own.contains(c)) {
        last_fork = entry;
        break;
    }
}
```
Add a unit test next to `half_landed_is_not_landed`: `c1`, then `workspace_lands_feat`, then `update`, then a second own commit, then `workspace_lands_feat`, with integration given only the second commit's patch; expect `not_landed` naming `a.txt`. As the negative control, give integration the combined squash and expect `squash` or `content`. Also add a contract test for the wsx-only order above.

## Warnings

### WR-07: The update-merge rule also changes the unrecorded and fallback-fork paths, which the plan says are unchanged (new)

**File:** `src/worktree/landed.rs:91-95`, `src/worktree/landed.rs:211-215`
**Issue:** Before 08-13, an update merge's workspace parent went into `not`, which excluded everything reachable from it. Now only `rev-list <parent> --not <first>` is excluded. When the fork is the integration merge base (an unrecorded branch, or a record that is not an ancestor of the tip), workspace commits between that base and the branch's cut are reachable from both parents. They now count as the branch's own. For an unrecorded branch this only reaches `rm --force` (`rm.rs:205`), but its D-17 discarded list then names workspace files and commits as discarded. A recorded branch whose record is not an ancestor of its tip now gets a `not_landed` refusal naming workspace paths. D-31 says "An unrecorded branch keeps the earlier rule", and 08-13's must-haves claim the unrecorded path is unchanged. Neither covers this landed-check change, and no test exercises it.
**Fix:** Keep the old exclusion when the fork is not the record: use `absorbed.whole` plus the update-merge parents in `not` when `target` is `None` or not an ancestor, and the `brought` rule only when the record is the fork. Add an `rm --force` contract test on an unrecorded branch with an update merge that asserts the exact `discarded.paths`.

### WR-08: A branch made with git and landed is removed as `no_changes` after `wsx new` writes its record at the tip (new, pre-existing behaviour)

**File:** `src/worktree/new.rs:280-288` (`attach`), `src/worktree/new.rs:322-350` (`existing`, unrecorded), `src/worktree/new.rs:407-415` (`record_target`)
**Issue:** For a branch without a record, `record_target` is `merge-base(tip, workspace)`. When the workspace branch already holds the tip, for example because the branch was created with `git switch -c`, committed to and then landed with `wsx land` (land needs no record), that merge base is the tip itself. `wsx new <branch>` (attach), or a re-run, then writes the record at the tip or at the workspace tip, and `wsx rm` finds no own commits and removes the branch as `no_changes` with its change not on origin/develop. This is issue 50's symptom, reached with one non-wsx step (creating the branch). D-31 keeps the earlier rule for unrecorded branches, so 08-13 conforms. The gap is D-04's record placement, which only the operator can change.
**Fix:** This is the operator's call (D-04/D-31). One option: when no record exists and the workspace tip contains the branch tip, write the record at `merge-base(integration, tip)` rather than at the tip, which can only refuse. Another: refuse the attach and print `wsx rm --force`. At minimum, document it under "The record".

### WR-01: `wsx update` reports an untracked file blocking a fast-forward as exit 6 (carried forward, still holds)

**File:** `src/worktree/update.rs:194-196`, `fast_forward`
**Issue:** Unchanged; see the 08-12 review. D-31 makes the fast-forward arm rarer, but it still runs.
**Fix:** As before: on a refused `--ff-only`, return `Refusal::UntrackedWouldBeOverwritten` from `untracked_overwrites`.

### WR-02: `wsx rm` on a worktree whose directory is gone fails with exit 6, not `stale_worktree` (carried forward, still holds)

**File:** `src/worktree/rm.rs:209-235`
**Issue:** Unchanged.
**Fix:** As before.

### WR-03: Workspace commits reached by a hand fast-forward still count as the branch's own (carried forward; path 1 holds, path 2 resolved)

**File:** `src/worktree/landed.rs:187-220`, `src/worktree/update.rs:195`
**Issue:** Path 2 is resolved (see the Summary). Path 1 still holds: after a `git merge`/`git pull` fast-forward by hand, the tip is not equal to the record, so D-31 now makes every later `wsx update` a `--no-ff` merge. Before 08-13, a later wsx fast-forward onto a workspace merge put that merge on the branch's first-parent line, where `absorbed` took it whole, which incidentally cleared R..W1. That no longer happens, so the misattribution is now permanent for that branch. This is D-31 conformant, but the WR-03 fix options from the 08-12 review are now the only remedy.
**Fix:** As before (the operator's call).

### WR-04: The pre-push guard turns off when the only inferred workspace branch has a record (carried forward, still holds)

**File:** `src/model/mod.rs:560-565`, `src/guard/mod.rs:134`
**Issue:** Unchanged.
**Fix:** As before.

### WR-05: `rm --force` prints commit subjects to stderr without quoting (carried forward, still holds)

**File:** `src/worktree/report.rs:1052`
**Issue:** Unchanged.
**Fix:** As before.

### WR-06: A kill or failed record compare-and-swap between the fast-forward and the record move leaves a record that no re-run repairs (carried forward, worse under D-31)

**File:** `src/worktree/update.rs:189-198`, `src/worktree/new.rs:326-345`
**Issue:** The order is unchanged: fast-forward first, record move second. Under D-31 the stuck state (tip W, record R = the old tip) now also turns every later `wsx update` into a `--no-ff` merge, and `wsx rm` refuses on the workspace commits R..W.
**Fix:** As before: move the record first and restore it if the fast-forward fails.

## Info

### IN-01: Four copies of the run/report/exit code path in the CLI (carried forward, still holds)
**File:** `src/cli/mod.rs:395-621`. **Fix:** As before.

### IN-02: A not-landed verdict with no fork gives an empty path list (carried forward, still holds)
**File:** `src/worktree/landed.rs:83-88`. **Fix:** As before.

### IN-03: The `checked_out_elsewhere` message claims a check the code does not make (carried forward, still holds)
**File:** `src/worktree/report.rs:899-904`. **Fix:** As before.

### IN-04: Refusal fix text differs from the docs and the other commands (carried forward, still holds)
**File:** `src/worktree/report.rs:94-100`, `src/worktree/report.rs:964-971`. **Fix:** As before.

IN-05 is resolved by 08-13 (`tests/harness/contract.rs`, `assert_rm_refuses_exactly`).

---

_Reviewed: 2026-12-09_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
