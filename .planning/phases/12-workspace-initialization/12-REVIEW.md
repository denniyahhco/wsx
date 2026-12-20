---
phase: 12-workspace-initialization
reviewed: 2026-12-20T17:30:00Z
depth: deep
files_reviewed: 8
files_reviewed_list:
  - docs/init.md
  - docs/json/init.v1.schema.json
  - src/git/commit.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/report.rs
  - tests/harness/contract.rs
  - tests/harness/init.rs
findings:
  critical: 1
  warning: 4
  info: 5
  total: 10
  necessity: 1
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-20T17:30:00Z
**Depth:** deep
**Files Reviewed:** 8
**Status:** issues_found

## Summary

This is an incremental deep review of plan 12-21, the WR-10, WR-11 and WR-12 gap closure (diff `a7a29e6..HEAD`, commits `fca91ff` to `6fcd351`). It replaces the previous `12-REVIEW.md`. Earlier IDs keep their meaning, and new findings continue from CR-05, WR-13 and IN-17 so they do not collide with `12-REVIEW-DISPOSITION.md`. Findings the ledger already tracks (IN-14, IN-15, IN-16, WR-09 and the others) are not repeated.

I traced these call chains: `apply_in_holder` (the `logged` read) → `settle_holder_commit` → `made_by_this_run` → `Repo::head_log` → `git log -g HEAD`. From there to `verify_commit`, `is_init_commit` and `is_changed_init_commit`, then `Refusal::message`/`commit`, `report::advice`, `unnamed_commit_advice`, `committed_json`/`refusal_json` and the init.v1 schema, and finally the docs rows and the new tests.

How the claims were checked:
- Git-level claims come from scratch-repository probes with git 2.56.1 under `/tmp`, all removed afterwards.
- I did not drive the wsx binary end to end this round.
- I did not run `scripts/check.sh`. The 12-21 SUMMARY reports `check.sh all` green at `6fcd351`, which I did not re-verify.

**Main concern (CR-05):** the reflog gate does not always read the HEAD reflog. When the holder worktree has no HEAD reflog, `git log -g HEAD` silently reads the reflog of the branch HEAD currently names. The count read before the commit and the list read after it can then come from two different branches' logs. A copied manifest commit at the top of the switched-to branch's reflog then passes `made_by_this_run`. That is the WR-10 repro again, and it is the exact case docs/init.md documents as fail-safe.

The other findings are about the gate's placement and wording:
- Step 1 still decides on shape alone (WR-13).
- The no-commit advice tells users to find init's commit by its subject, which a copy carries too (WR-14).
- Step 2 rejects init's own evidenced commit and then says init cannot tell which commit is its own (WR-15).
- `refusal.committed` is null for `hook_changed_commit`, where git always committed (WR-16).

## Critical Issues

### CR-05: Without a HEAD reflog, `git log -g HEAD` reads the current branch's reflog, so `made_by_this_run` accepts a copied manifest commit (WR-10 reopened)

**File:** `src/git/commit.rs:83-93, 150-171`; `src/init/apply.rs:468, 666-687, 695-710`; `docs/init.md:211-221`

**Issue:** `head_log` assumes that a HEAD with no reflog prints nothing (doc comment at `commit.rs:143-145`). git does not behave that way. When HEAD's reflog is missing or empty, reflog-walk falls back through `dwim_log` to the reflog of the branch HEAD resolves to, and the output still labels entries `HEAD@{n}`. So `logged` at `apply.rs:468` counts the workspace branch's log, or nothing. If a post-commit hook switches the worktree, the read in `made_by_this_run` counts the other branch's log. `log.len().saturating_sub(logged)` then compares two unrelated logs, and the "newer" window can cover the other branch's newest entries.

Verified with git 2.56.1:
1. Setup: a scratch repository has `core.logAllRefUpdates=false`, set after `other` was created, so `other` keeps its branch reflog. `other`'s tip O adds a manifest with init's message. A linked worktree is on `ws`, which has no log, and `git reflog exists HEAD` fails.
2. Before the commit: `git log -g ... HEAD --` printed nothing, so `logged = Some(0)`.
3. Then git committed init's manifest and ran the WR-10 hook, `git reset -q --hard HEAD~1 && git switch -q other`.
4. After: the same command printed `O|commit: chore(wsx): add workspace manifest` and `…|branch: Created from HEAD`, so the window held both entries and O's entry matched id and subject.
5. Variant: with `ws`'s own log present, `logged = 2`, and `other` with three entries gave a window of 1, which again contained only O.

In `is_init_commit`, O is not the tip, `made_by_this_run` is true, and `verify_commit` returns Moved (one parent, `.wsx.conf` alone, the proposal). So `holder_switched` names O, and the advice says "inspect O on refs/heads/other and remove it (git revert, or git reset while it is unpublished)". This is the exact failure WR-10 closed. It breaks plan 12-21 truth 3 and the INIT-03 safety prohibition. It also contradicts docs/init.md:216-218, which promise that init names no holder-path commit when "the worktree keeps no HEAD reflog (`core.logAllRefUpdates` off and no log)".

`holder_commit_without_a_reflog_names_no_commit` misses the case because it deletes the whole `.git/logs` directory, so no branch log is left to fall back to.

The configuration is realistic. Turning off `core.logAllRefUpdates` keeps existing branch logs. Linked worktrees created afterwards have no HEAD log. git keeps appending to branch logs that already exist.

**Fix:**
- Read only HEAD's own log. Run `git reflog exists HEAD` in the worktree first; it works with both the files and reftable backends. When HEAD has no reflog, treat that as no evidence: `logged = None` before the commit, and `false` in `made_by_this_run`.
- Also anchor the window, so a log replaced or emptied between the reads cannot line up by count. Keep the newest `(id, subject)` from the first read and require it at index `len_after - logged` of the second read.
- Add a regression test that removes only `logs/HEAD` and keeps the branch logs (or uses a linked worktree added after `logAllRefUpdates=false`), then reruns the WR-10 reset-and-switch onto an in-holder copy.

```rust
// commit.rs
const HEAD_REFLOG_EXISTS_ARGS: [&str; 3] = ["reflog", "exists", "HEAD"];

/// None when the worktree's HEAD keeps no reflog of its own: git log -g HEAD
/// would read the current branch's reflog instead.
pub fn head_log(&self, git: &Git, worktree: &Path)
    -> Result<Option<Vec<(ObjectId, Vec<u8>)>>, Error> {
    let exists = git.run_output_within(worktree, HEAD_REFLOG_EXISTS_ARGS, &[], &[], /*deadline*/)?;
    if !exists.status.success() { return Ok(None); }
    /* ...parse as today... */
}

// apply.rs
let before = repo.head_log(git, holder).ok().flatten();
let logged = before.as_ref().map(|log| (log.len(), log.first().cloned()));
// made_by_this_run: require Some(after) and after.get(after.len() - len) == anchor.as_ref()
```

## Warnings

### WR-13: Step 1 still settles `workspace_moved` on shape alone, so it skips the HEAD read that docs/init.md promises and can leave init's evidenced commit unnamed

**File:** `src/init/apply.rs:614-626`; `docs/init.md:201-202`

**Issue:** Step 1 returns `workspace_moved` for every Moved-shaped workspace ref, whether or not `made_by_this_run` holds for it, and only the naming is gated. Before 12-21, Moved implied init's change, so returning before step 2 was sound. Now a Moved-shaped commit can be a foreign copy, the WR-10 step-1 case. In that case init never reads the holder's HEAD, even if HEAD holds init's own commit with reflog evidence. Example: a post-commit hook that runs `git switch -q -c keep && git branch -f workspace/dev other` leaves N, init's commit, on `keep` with its `commit: chore(wsx)…` entry, and leaves the workspace ref at O (Moved). The result is `workspace_moved` with `commit: null`. Step 2 would have named N in `holder_switched`. The advice then sends the user to the workspace branch's history, which does not contain N.

This also contradicts the IN-13 sentence docs/init.md adopted: "init reads the worktree's HEAD again whenever the workspace branch holds neither init's verified commit nor init's change on another writer's commit". O is not init's change, yet HEAD is not read.

**Fix:** In the Moved arm, return `workspace_moved` naming the target only when `made_by_this_run` holds. Otherwise remember the verdict and fall through to step 2, so `is_init_commit` gets to name HEAD. Return `workspace_moved { commit: None, committed: true }` only after step 2 declines:

```rust
Verdict::Moved if made_by_this_run(repo, git, holder, logged, &target) => {
    return Ok(Err(Refusal::WorkspaceMoved { expected: tip.clone(), commit: Some(target), committed: true }));
}
Verdict::Moved => moved_unattributed = true,
// ... after step 2:
if moved_unattributed { return Ok(Err(Refusal::WorkspaceMoved { expected: tip.clone(), commit: None, committed: true })); }
```

Alternatively, reword docs/init.md:201-202 to say that the check is on shape ("a commit of init's verified or moved shape").

### WR-14: The no-commit advice tells the user to identify init's commit by its subject, which a copy carries, then to revert it

**File:** `src/init/report.rs:323, 329-335`; `docs/init.md:320, 326`

**Issue:** `unnamed_commit_advice` says: "find init's commit (chore(wsx): add workspace manifest) in the workspace branch's reflog or history (git reflog or git log on that branch); when the branch still holds it, revert it (git revert)". The WR-10 control `reset_onto_a_copied_commit_names_no_commit` (the in-holder variant) and the harness test `post_commit_reset_to_a_copied_manifest_names_no_commit` run 2 build exactly this case. The workspace branch's tip is O, a foreign copy whose subject is `chore(wsx): add workspace manifest`. `git log` on that branch shows O first, it is "still held", and the advice says to revert it.

The tests assert only that no human line contains O's hex. Identifying the commit by subject is the shape-only identity that WR-10 showed is insufficient. The advice leads the user to the wrong commit even though init withheld the id.

**Fix:** Point only at evidence that tells the two apart, and warn that the tip may not be init's. For example: "init's commit is the one git reflog in <worktree> records as `commit: chore(wsx): add workspace manifest` during this run; the branch tip may be another commit with the same subject, so compare ids before reverting". Drop "or git log on that branch" from the commit-locating step. `unnamed_commit_advice` would need the worktree path, which the holder-path refusals can carry.

### WR-15: Step 2 rejects init's own commit when a hook changed it, though the reflog proves it is init's, and the message then says "init cannot tell which commit is its own"

**File:** `src/init/apply.rs:695-710`; `src/init/mod.rs:565-576`; `src/init/apply.rs:2178` (test `pre_commit_switch_claims_nothing_about_the_branch_tip`)

**Issue:** `is_init_commit` requires `made_by_this_run` and also a Verified or Moved shape. `is_changed_init_commit` (step 3) dropped the shape requirement because "provenance identifies the commit", but step 2 kept it. Verified with git 2.56.1: a pre-commit hook runs `git symbolic-ref HEAD refs/heads/side` and stages `extra.txt`. The HEAD reflog then gets `N|commit: chore(wsx): add workspace manifest` inside the window, with N on `side` adding `.wsx.conf` and `extra.txt`. `made_by_this_run(N)` is true, `verify_commit(N)` is Changed, so step 2 declines and step 4 reports "init cannot tell which commit is its own". init read evidence that tells it exactly which commit is its own, so the message states the opposite of what init read, which is what WR-11 set out to remove.

The new test pins this message. The user is left searching the reflog for a commit init could have named, and `holder_switched`'s named-commit advice ("inspect <commit> on <branch> and remove it") would have been correct here.

**Fix:** Make step 2 use the same identity rule as step 3: `commit != tip && made_by_this_run(..) && one parent && adds .wsx.conf`. That is `is_changed_init_commit` plus `commit != tip`. Then update the test to expect `refusal.commit() == Some(N)` and the docs row's naming condition. If the shape requirement is kept on purpose, reword step 4's message for the evidenced case, for example "init's commit on <branch> is not .wsx.conf alone".

### WR-16: `refusal.committed` is null for `hook_changed_commit`, where git always committed, so a consumer that keys on `committed` misses a stranded commit

**File:** `src/init/report.rs:649-656`; `docs/json/init.v1.schema.json:424-430, 438-462`; `docs/init.md:305-308`

**Issue:** WR-12's purpose was to let a consumer tell "git made init's commit, and init cannot name it" from "nothing committed". `committed_json` returns `null` for every kind except `holder_switched` and `workspace_moved`, on the grounds that "the flag has no meaning" there. That is not true for `hook_changed_commit` with `on_branch: true`, which is built only after `commit --only` succeeded (`apply.rs:645-651`), nor for `commit_failed`, where git committed nothing.

The `reset_onto_develop_after_the_commit_claims_no_location` case is `hook_changed_commit` with `commit: null`, and init's commit is in no branch's history. That is the same stranded state as `workspace_moved` with `committed: true` and `commit: null`, yet `committed` is `null`. The docs intro, "Either kind with a null `refusal.commit` and `committed` true means git made init's commit, but init cannot name it", teaches consumers a rule that misses this case.

The schema description for false, "false when no commit of init's was made or published (… or on the temporary path)", also contradicts the temporary path, where git did make init's commit and did not publish it.

**Fix:**
- Since init.v1 is still unshipped and was edited in place, give `committed` a boolean wherever the answer is known: `hook_changed_commit` gets `on_branch`, and `commit_failed` gets false. Widen the schema's `if` enum to match.
- Alternatively, document in docs/init.md:305-308 that `hook_changed_commit` always means git committed.
- Reword the schema's false case to "no commit of init's was made in the holder worktree or published".

## Info

### IN-17: The count window under-counts when reflog entries expire between the reads, and docs/init.md lists only three fail-safe cases

**File:** `src/init/apply.rs:684-686`; `docs/init.md:216-219`

**Issue:** The window is `len_after - logged`. `git commit` starts `git maintenance run --auto`, detached by default; `src/git/testing.rs:44-57` disables it in fixtures for exactly this reason. When the gc task fires, it runs `reflog expire --all`. Entries older than `gc.reflogExpire` then disappear between the two reads, so the window shrinks and can drop init's own entry. The direction is fail-safe: nothing is named and the kind is kept. Even so, a legitimate D-28 or D-32 run can lose its naming at random. A `git reflog expire` or `delete` in a hook does the same. docs/init.md:216-219 names only "no HEAD reflog", `GIT_REFLOG_ACTION` and a commit-msg or prepare-commit-msg hook. It omits a failed reflog read (documented in the code at `apply.rs:601-603`) and expiry.

**Fix:** Anchor the window on the newest entry of the first read, as in CR-05's fix, rather than on a bare count. Add "a reflog read that fails, or entries expired meanwhile" to the docs list.

### IN-18: A post-commit reset onto a Verified-shaped copy reports `applied` naming the copy as init's commit; T-12-66's stated trigger is too narrow

**File:** `src/init/apply.rs:579-585, 617-618`; `docs/init.md:196-199`

**Issue:** Step 1's Verified arm needs no reflog (accepted residual T-12-66, justified as needing "a second writer committing init's exact tree from the tip inside the window"). The WR-10 hook shape triggers it without any concurrent writer: a post-commit `git reset -q --hard copy` onto a commit made before the run that adds the proposal's `.wsx.conf` to T. init then reports `applied` with `commit` set to the copy, and init's real commit N is dropped from every branch without a word. docs/init.md:197-199 calls the copy "init's verified commit".

The keys written are correct, so this is not a safety issue. It is an identity claim in the JSON `commit` member that this run did not make.

**Fix:** Either set `report.commit` in the Verified arm only when `made_by_this_run` holds (and otherwise report the branch tip without calling it init's), or record the broader trigger in T-12-66 and soften docs/init.md:197 to "a commit of init's verified shape".

### IN-19: The docs lead sentences and a variant doc still state causes init did not read

**File:** `docs/init.md:322, 326`; `src/init/mod.rs:261-262`

**Issue:**
- The `holder_switched` row begins "The worktree holding the workspace branch switched to another branch, or detached its HEAD, while init committed there". That row now also covers the post-commit `reset --hard HEAD~1` case with no switch (`reset_after_the_commit_claims_no_switch`).
- The `hook_changed_commit` row begins "A hook changed init's commit", and the `HookChangedCommit` variant doc says "so a hook changed it". The no-commit case covers a reset onto `develop` that did not change init's commit at all.

WR-11 removed these claims from the messages but not from the lead text.

**Fix:** Lead each row with what init read. For example: "After git committed, the workspace branch does not contain init's commit and the worktree is on <branch>…". For `hook_changed_commit`: "the workspace branch holds a commit that is not the tip plus `.wsx.conf` alone".

### IN-20: The newly named D-28-plus-rewriting-hook commit is attributed only to a hook and omits that its parent is another writer's commit

**File:** `src/init/mod.rs:490-496`; `src/init/report.rs:364-372`

**Issue:** With the parent-is-the-tip conjunct dropped, `move_and_rewriting_hook_names_init_commit` names N, whose parent is F, another writer's commit. The message says "the manifest commit N is not the workspace tip plus .wsx.conf alone, so a hook changed it". The advice says "git reset while it is unpublished" and gives no target. A reader who takes "the workspace tip" as the reset target drops F. Before 12-21 this case was unnamed, and its advice deliberately left out `git reset` ("it would also drop the commit on top").

**Fix:** When N's one parent is not `tip`, say so in the message ("on top of another writer's commit <parent>"), and give the reset target explicitly ("git reset to N's parent"), or leave out `git reset` as `unnamed_commit_advice` does.

### IN-21: Impossible-state guard: `unwrap_or(MESSAGE)` after `split(..).next()`

**File:** `src/init/apply.rs:679-683`
**Category:** necessity
**Issue:** `<[u8]>::split` always yields at least one subslice (an empty slice yields one empty subslice), so `.next()` is never `None` and the `unwrap_or(MESSAGE)` fallback cannot run. This rests on std's documented `split` semantics rather than on anything in the repository.
**Fix:** Derive the subject from one constant, for example `const SUBJECT: &[u8] = b"chore(wsx): add workspace manifest";`, building `MESSAGE` and the reflog subject from it. Or use `.next().expect("split yields at least one item")` to state the invariant.

---

_Reviewed: 2026-12-20T17:30:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
