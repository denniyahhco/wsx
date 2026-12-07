---
phase: 07-workspace-sync
reviewed: 2026-12-07T00:00:00Z
depth: deep
files_reviewed: 1
files_reviewed_list:
  - src/sync/mod.rs
findings:
  critical: 0
  warning: 4
  info: 6
  total: 10
  necessity: 0
status: issues_found
---

# Phase 7: Code Review Report

**Reviewed:** 2026-12-07
**Depth:** deep
**Files Reviewed:** 1
**Status:** issues_found

## Summary

This is an incremental re-review after gap-closure plan 07-13 (`6fbffea..HEAD`, commits `ca5f37a` and `374103d`).
It covers `src/sync/mod.rs`. The diff was traced into `Repo::merge_abort` (`src/git/merge.rs:393`), the
`MergeNotAborted` and `GitFailed` `Display` arms (`src/git/mod.rs:347-364`, `:486-498`) and the exit classification
(`src/exit.rs:161`). No critical defect was found.

**WR-02 is resolved.** `abort_and_verify` (`src/sync/mod.rs:860-864`) now maps every `merge_abort` error to
`MergeNotAborted`, as the earlier fix proposed. The kind is still exit 6, so the exit code does not change.
`failed_abort_elsewhere_is_merge_not_aborted` pins the behaviour. Its `stops(...)` line first proves that git's own
abort fails under the held `index.lock`, and its documented control is `own_conflict_elsewhere_is_aborted`.

The same gap is still open next to the fix. When a probe other than the abort fails while this run's merge is left in
another worktree, the user still gets a raw `git_failed` without the mid-merge advice (new WR-05). The new message
also wraps git's multi-line stderr inside one sentence (new IN-06).

What happened to each earlier finding:

- In `src/sync/mod.rs`, still open and unchanged by the diff: WR-01 (419-427, 715), WR-03 (541-552), IN-01 (315,
  400), IN-04 (236-439, 784-798) and IN-05 (571-574). The diff only adds code after line 847, so these line numbers
  have not moved.
- Carried forward without being read again, because their files are outside this re-review: WR-04, IN-02 and IN-03,
  plus the `docs/` parts of IN-01 and IN-05. They are copied here so that their ids stay in the disposition record.

## Warnings

### WR-01: A failure after a committed merge is reported as `git_failed`, which the docs say means "nothing was merged"

**File:** `src/sync/mod.rs:419-427`, `src/sync/mod.rs:715`, `docs/sync.md` (Failures table, `git_failed` row)
**Issue:** Still open; the diff does not touch these lines. After `merge()` returns `Outcome::Merged`, the record
write `repo.update_ref(...)?` (line 420) can still fail. So can `commit_parents` inside `verified_merge` (line 715)
after `git merge` exited 0. Either failure surfaces as `GitFailed` (exit 6) with the merge already committed, while
`docs/sync.md` says `git_failed` means "nothing was merged". `cli::run_sync` drops the report on `Err`, which also
loses the local fast-forward line. The next sync recovers through `carried_record`, so no data is lost, but the user
is told the wrong state.
**Fix:** Map a failure after the merge to a dedicated error that names the merge commit, as `MergeUnverified` does:
```rust
if let Err(err) = repo.update_ref(git, &record_ref, &tip, previous_record.as_ref(), RECORD_REASON) {
    return Err(git::Error::RecordNotWritten { merged: commit, source: Box::new(err) }); // new kind, documented
}
```
Also narrow the `git_failed` row in `docs/sync.md` to the fetch.

### WR-03: A workspace branch checked out in two worktrees is merged in the first one and moved under the second

**File:** `src/sync/mod.rs:541-552` (`holder_of`)
**Issue:** Still open; the diff does not touch these lines. `holder_of` returns the first `worktree list` entry
whose `branch` is the workspace ref. git lets a branch be checked out twice (`git worktree add --force`,
`git checkout --ignore-other-worktrees`). sync then checks and merges in the first entry only, and moves the branch
under the second worktree, which then shows the whole merge as a staged reverse change.
**Fix:** Collect every entry on `full_ref`. If there is more than one, refuse before any fetch, for example with
`Refusal::CheckedOutTwice { worktrees }`.

### WR-04: A `git am` session is reported as a rebase, and the printed fix fails

**File:** `src/git/worktrees.rs:193-194`, `src/sync/report.rs:164-170`
**Issue:** Carried forward from the 2026-12-06 review without being read again; its files are outside this
re-review. `PENDING_MARKERS` maps `rebase-apply` to `PendingOperation::Rebase`, but `git am` uses the same
directory, so a worktree in the middle of `git am` is told to run `git rebase --abort`. On git 2.56.1 that command
fails with "It looks like 'git am' is in progress".
**Fix:** Check for `rebase-apply/applying` first, and add `PendingOperation::Am`, whose word is `"am"`.

### WR-05: A failed probe around this run's merge in another worktree still surfaces as a raw `git_failed`, with no mid-merge advice

**File:** `src/sync/mod.rs:807`, `src/sync/mod.rs:810`, `src/sync/mod.rs:865-870`; doc comment `src/sync/mod.rs:850-852`
**Issue:** 07-13 covered one path out of the state "this run left a merge in progress in another worktree": the abort
itself. Three neighbouring `?` paths still escape as plain `GitFailed`/`Io` while that state may hold:
- Line 807: `repo.unmerged_paths(git, holder)?` runs before the abort. If it fails, the sibling worktree is still
  mid-merge with conflict markers that wsx made, and nothing aborts it.
- Line 810: `git.is_own_worktree(holder)?` has the same exposure through canonicalisation `Io`.
- Lines 865, 867, 870: `pending_operation`, `unmerged_paths` and `read_ref` run after the abort. If one of them
  fails, the result is unproven, but the user gets a bare git or io error.

In each case the user loses the `merge_not_aborted` advice ("may still be mid-merge; check it: `git -C <worktree>
status`"), which is exactly what WR-02 was about. The new doc comment says "a failed abort or a failed check is
`Error::MergeNotAborted`". A check that errors, rather than finds a problem, is not, so the comment promises more
than the code does. These paths fail only when git or the filesystem fails, so this is a robustness and accuracy gap,
not a likely path. It comes from reading the code and was not reproduced.
**Fix:** Route every error after `own && pending == Some(Merge)` holds in another worktree through `MergeNotAborted`,
for example:
```rust
let unproven = |err: git::Error| git::Error::MergeNotAborted {
    worktree: worktree.to_path_buf(),
    problem: format!("wsx could not check what the abort left: {err}"),
};
let problem = if repo.pending_operation(git, worktree).map_err(unproven)?.is_some() { ... }
```
For lines 807 and 810, either run `is_own_worktree` before the merge (it does not depend on the merge) or map their
errors in the not-own case the same way. If neither is wanted, narrow the doc comment to "a failed abort or a check
that finds a problem".

## Info

### IN-01: `docs/sync.md` says a `dirty_worktree` refusal fetched nothing, but two of its three sites run after the fetch

**File:** `docs/sync.md` (Refusals table, `dirty_worktree` row); `src/sync/mod.rs:315`, `src/sync/mod.rs:400`
**Issue:** Still open; the code lines are unchanged and the doc row was not read again. The step-4 and step-6 checks
refuse after the fetch, and step 6 also refuses after the local fast-forward.
**Fix:** Change the row to "Nothing merged; the fetch and the local fast-forward may have run".

### IN-02: Human output drops a diverged or stale local integration branch on refusals before the merge

**File:** `src/sync/report.rs:62-78`, `src/sync/report.rs:328-330`
**Issue:** Carried forward without being read again; the file is outside this re-review. On a step-6 refusal, a
`Diverged` or `StaleCheckedOut` local status appears only in the JSON.
**Fix:** Name those statuses in `closing()`, or let `local_line` emit them for every refusal that has
`report.fetched`.

### IN-03: The JSON `fix` for a merge left in wsx's own worktree is a command that fails as given

**File:** `src/sync/report.rs:231`, `src/sync/report.rs:292`
**Issue:** Carried forward without being read again; the file is outside this re-review. `fix` is
`git merge --continue`, which fails until the conflicts or the hook are fixed.
**Fix:** Set `fix` to `null` in these two cases, or document that `fix` may need the steps the message names first.

### IN-04: `sync::run` is about 200 lines; `failed_merge` needs a `too_many_arguments` exemption

**File:** `src/sync/mod.rs:236-439`, `src/sync/mod.rs:784-798`
**Issue:** Still open; unchanged by the diff.
**Fix:** Split the run into step functions that pass a small context struct. This also removes the 8-argument
`failed_merge`.

### IN-05: The `io` row in `docs/sync.md` names only the lock, but `Error::Io` has other sources

**File:** `docs/sync.md` (Failures table, `io` row); `src/sync/mod.rs:571-574`, `src/git/worktrees.rs:76`,
`src/git/spawn.rs:346-349`
**Issue:** Still open on the `src/sync/mod.rs` side (`worktree_dir_exists` unchanged); the doc row was not read
again.
**Fix:** Widen the row to "an operating-system read failed (the sync lock, a worktree directory or its git state)".

### IN-06: The failed-abort message repeats "git merge --abort" three times and puts git's multi-line stderr inside one sentence

**File:** `src/sync/mod.rs:861-864`, together with `src/git/mod.rs:357-362` and `src/git/mod.rs:488-493`
**Issue:** `problem` is `"git merge --abort failed: {err}"`, and `err` displays as
`git merge --abort exited 128: <git stderr, trimmed only at the end>`. It is then placed inside
`"wsx ran git merge --abort in X, but {problem}, so that worktree may still be mid-merge; check it"`. The user reads
"git merge --abort" three times. git's multi-paragraph index-lock text sits mid-sentence, ending in
`...remove the file manually to continue., so that worktree may still be mid-merge`. That buries the wsx advice and
mixes git's own "remove the file manually" advice into wsx's sentence. The test pins this shape
(`src/sync/mod.rs:1713-1730`).
**Fix:** Drop the repeated prefix and show git's output as its own block after the advice. For example, let
`problem` be `"it failed"`, and add an optional `detail` field to `MergeNotAborted` that the `Display` arm prints
on its own indented lines after the `git -C <worktree> status` line.

---

_Reviewed: 2026-12-07_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
