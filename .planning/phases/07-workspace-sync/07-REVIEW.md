---
phase: 07-workspace-sync
reviewed: 2026-12-06T00:00:00Z
depth: deep
files_reviewed: 27
files_reviewed_list:
  - docs/exit-codes.md
  - docs/json/README.md
  - docs/json/sync.v1.schema.json
  - docs/sync.md
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/exit.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/quote.rs
  - src/git/range.rs
  - src/git/reads.rs
  - src/git/repo.rs
  - src/git/spawn.rs
  - src/git/testing.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/main.rs
  - src/sync/mod.rs
  - src/sync/report.rs
  - tests/harness/contract.rs
  - tests/harness/fixture.rs
  - tests/harness/outcome.rs
  - tests/harness/rust.rs
  - tests/harness/scenario.rs
  - tests/harness/signing.rs
  - tests/harness/sync.rs
findings:
  critical: 0
  warning: 4
  info: 5
  total: 9
  necessity: 0
status: issues_found
---

# Phase 7: Code Review Report

**Reviewed:** 2026-12-06
**Depth:** deep
**Files Reviewed:** 27
**Status:** issues_found

## Summary

The review covered the phase diff (`08b7165^..HEAD`): the `sync` control flow (`src/sync/mod.rs` 1-879), its
git children (`src/git/merge.rs` 1-658, `src/git/worktrees.rs` 1-348), the spawner changes, the report and
JSON forms, the exit classification and the user docs. It traced the call chains from `cli::run_sync` through `sync::run`
into each `Repo` child. For the test files it checked only test reliability.

No critical defect was found. The rewrite guard holds: `carried_record` only swaps in a commit that descends from
the record (`src/sync/mod.rs:453`), so it can only make the check stricter and never lets a rewrite through.
`--refmap=` keeps the fetch's `+` force on the tracking ref alone. The lock file is opened with `O_CLOEXEC`, so git
children never inherit it.

The four warnings are about runs that go wrong partway or about worktree states sync does not model. A failure
after a committed merge is reported as "nothing was merged". A failed `git merge --abort` skips the documented
recovery advice. A workspace branch checked out in two worktrees is moved under the second checkout. A `git am`
session is reported as a rebase, and the printed fix fails. The `git am` case was reproduced against git 2.56.1.
The other three come from reading the code.

## Warnings

### WR-01: A failure after a committed merge is reported as `git_failed`, which the docs say means "nothing was merged"

**File:** `src/sync/mod.rs:419-427`, `src/sync/mod.rs:715`, `docs/sync.md` (Failures table, `git_failed` row)
**Issue:** After `merge()` returns `Outcome::Merged`, the record write `repo.update_ref(...)?` (line 420) can still
fail. The lock does not stop the user's own git commands, so the record can move between the probe and the write.
The failure propagates as `GitFailed`, exit 6, with the merge already committed in the workspace branch. The same
happens when `commit_parents` fails inside `verified_merge` (line 715) after `git merge` exited 0.
`docs/sync.md` describes `git_failed` as "The fetch failed, or ran past its 120 s deadline; nothing was merged",
which is false here. Because the run ends in `Err`, `cli::run_sync` also drops the report, so the human
"fast-forwarded develop" line and the JSON `local_integration` member are lost even though the local integration
branch did move.
Evidence: `?` on line 426 and line 715; the `Err` arm of `run_sync` in `src/cli/mod.rs` prints only the error.
The next sync recovers through `carried_record`, so no data is lost, but the user is told the wrong state.
**Fix:** Map a failure after the merge to a dedicated error that names the merge commit, as `MergeUnverified`
does. Example:
```rust
if let Err(err) = repo.update_ref(git, &record_ref, &tip, previous_record.as_ref(), RECORD_REASON) {
    return Err(git::Error::RecordNotWritten { merged: commit, source: Box::new(err) }); // new kind, documented
}
```
Also narrow the `git_failed` row in `docs/sync.md` to the fetch.

### WR-02: A failing `git merge --abort` in another worktree surfaces as a raw `git_failed`, without the `merge_not_aborted` recovery advice

**File:** `src/sync/mod.rs:859`
**Issue:** `abort_and_verify` runs `repo.merge_abort(git, worktree)?`. When `git merge --abort` itself exits
non-zero, the `?` returns a plain `GitFailed`. The sibling worktree is then left mid-merge with conflict markers.
The user gets neither the `MergeNotAborted` message nor its `git -C <worktree> status` command, which is the kind
`docs/sync.md` documents for exactly this case ("wsx ran git merge --abort in another worktree and it did not prove
clean"). The check that comes after the abort is skipped.
**Fix:** Treat an abort failure as `MergeNotAborted`:
```rust
if let Err(err) = repo.merge_abort(git, worktree) {
    return Err(git::Error::MergeNotAborted {
        worktree: worktree.to_path_buf(),
        problem: format!("git merge --abort failed: {err}"),
    });
}
```

### WR-03: A workspace branch checked out in two worktrees is merged in the first one and moved under the second

**File:** `src/sync/mod.rs:547-552` (`holder_of`)
**Issue:** `holder_of` returns the first `worktree list` entry whose `branch` is the workspace ref. git allows a
branch to be checked out in two worktrees (`git worktree add --force`, `git checkout --ignore-other-worktrees`).
sync then checks only the first entry for dirtiness and pending operations, merges there, and advances the branch
under the second worktree. That worktree then shows the whole merge as a staged reverse change. This is the hazard
D-06/D-11 avoids for the local integration branch: `move_local` leaves a checked-out branch stale. The workspace
branch gets no such protection. Evidence: `.find(...)` on line 549; no other caller counts the holders.
**Fix:** Collect every entry on `full_ref`. When there is more than one, refuse, for example with a new
`Refusal::CheckedOutTwice { worktrees }`, or with `NotCheckedOut` plus a message naming both, before any fetch.

### WR-04: A `git am` session is reported as a rebase, and the printed fix fails

**File:** `src/git/worktrees.rs:193-194`, `src/sync/report.rs:164-170`
**Issue:** `PENDING_MARKERS` maps `rebase-apply` to `PendingOperation::Rebase`. `git am` uses the same directory,
with an `applying` file, and keeps the branch checked out. So a workspace worktree in the middle of `git am` is
refused as "in the middle of a rebase; finish it with git rebase --continue or undo it with git rebase --abort".
Reproduced on git 2.56.1 in a scratch repo: during a conflicted `git am`, `.git/rebase-apply/applying` exists,
`HEAD` is still `refs/heads/main`, and `git rebase --abort` fails with
`fatal: It looks like 'git am' is in progress. Cannot rebase.` The refusal is safe, but its fix does not work.
**Fix:** Before mapping `rebase-apply` to `Rebase`, check for `rebase-apply/applying`. Add
`PendingOperation::Am`, whose `word()` is `"am"`, so the message reads `git am --continue` / `git am --abort`.

## Info

### IN-01: `docs/sync.md` says a `dirty_worktree` refusal fetched nothing, but two of its three sites run after the fetch

**File:** `docs/sync.md` (Refusals table, `dirty_worktree` row); `src/sync/mod.rs:315`, `src/sync/mod.rs:400`
**Issue:** The row says "Nothing fetched or merged". The step-4 check (line 315) and the step-6 check (line 400)
refuse after the fetch, and step 6 also refuses after the local fast-forward. The code's own `closing()`
(`report.rs:62-78`) correctly says "<integration> was fetched".
**Fix:** Change the row to "Nothing merged; the fetch and the local fast-forward may have run".

### IN-02: Human output drops a diverged or stale local integration branch on refusals before the merge

**File:** `src/sync/report.rs:62-78`, `src/sync/report.rs:328-330`
**Issue:** On a step-6 refusal (dirty, operation in progress, not checked out), `local_line` returns `None`, and
`closing()` mentions the local branch only when it is `FastForwarded`. A `Diverged` or `StaleCheckedOut` status
therefore appears only in the JSON.
**Fix:** In `closing()`, name the stale or diverged status too, or let `local_line` emit those two statuses for
every refusal that has `report.fetched`.

### IN-03: The JSON `fix` for a merge left in wsx's own worktree is a command that fails as given

**File:** `src/sync/report.rs:231`, `src/sync/report.rs:292`
**Issue:** For `merge_conflict` and `merge_not_committed` with `aborted: false`, `fix` is `git merge --continue`.
That command fails until the conflicts are resolved or the hook or signer is fixed. The schema says "fix is the
command printed", but the human form never prints it on its own tab-indented line, as it does for the other fixes.
A tool that runs `fix` gets a git error.
**Fix:** Set `fix` to `null` in these two cases, or document `fix` as possibly needing steps the message names
first.

### IN-04: `sync::run` is about 200 lines; `failed_merge` needs a `too_many_arguments` exemption

**File:** `src/sync/mod.rs:236-439`, `src/sync/mod.rs:784-798`
**Issue:** `run` sequences eight steps through two capturing closures (`report`, `refused`) that rebuild `Report`
with overrides. This is well beyond the roughly 40-line function rule in the operator's global instructions
(`~/.claude/CLAUDE.md`, Coding → Style), and it makes the read-order invariants the module doc promises hard to
check.
**Fix:** Split the run into step functions (`pre_fetch`, `post_fetch_checks`, `rewrite_check`, `merge_step`) that
pass a small context struct. This also removes the 8-argument `failed_merge`.

### IN-05: The `io` row in `docs/sync.md` names only the lock, but `Error::Io` has other sources

**File:** `docs/sync.md` (Failures table, `io` row); `src/sync/mod.rs:571-574`, `src/git/worktrees.rs:76`,
`src/git/spawn.rs:346-349`
**Issue:** The row says `io` means "The sync lock cannot be opened or taken". `Error::Io` also comes from
`worktree_dir_exists`, `pending_operation`/`rebasing_branch` marker reads, and canonicalisation in
`is_own_worktree`/`command`.
**Fix:** Widen the row: "an operating-system read failed (the sync lock, a worktree directory or its git state);
sync never runs unlocked".

---

_Reviewed: 2026-12-06_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
