---
phase: 12-workspace-initialization
reviewed: 2026-12-20T15:01:16Z
depth: deep
files_reviewed: 6
files_reviewed_list:
  - docs/init.md
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/report.rs
  - tests/harness/contract.rs
  - tests/harness/init.rs
findings:
  critical: 0
  warning: 3
  info: 4
  total: 7
  necessity: 1
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-20T15:01:16Z
**Depth:** deep
**Files Reviewed:** 6
**Status:** issues_found

## Summary

This is an incremental deep re-review of plan 12-20, the CR-04 gap closure (diff `80239b3..HEAD`, commits `0e9e2f8` to `e746dc6`). It replaces the previous `12-REVIEW.md`. Earlier finding IDs keep their meaning. New findings start at WR-10 and IN-13 so they do not collide with the ledger in `12-REVIEW-DISPOSITION.md`.

I read the change in `settle_holder_commit`, `is_init_commit` and `is_changed_init_commit`, and the call chain through `verify_commit`, `ref_target`, `write_keys`, `Refusal::message`/`commit`, `report::advice` and `refusal_json`, plus the docs rows. Scratch repositories under `/tmp`, driven by `target/debug/wsx` built from HEAD, confirmed the behaviour and were removed afterwards. Checks run at HEAD:
- `scripts/check.sh fmt`: exit 0.
- `scripts/check.sh clippy`: exit 0.
- All `init::apply::tests::*` plus `init::post_commit_switch_still_applies`: 17 tests, all passed.
- `test(/contract::/) | test(/^init::/)`: 383 tests, all passed. This includes the contract `hook_changed_commit` case, which still carries a string commit.

**CR-04: resolved for the case it reported.** The workspace ref is now judged before the holder's HEAD.
- A post-commit `git switch -q develop` reproduced as `applied`. `commit` is the workspace branch's new tip, `develop` was unchanged and `wsx.sourceBranch` was written.
- A post-commit `git switch -q --detach` gave the same result.
- No output named develop's tip as init's commit.
- A Moved ref is still `workspace_moved`.
- A committing post-commit hook no longer gets its commit called "the manifest commit".

One residual of the same class remains. The holder-HEAD gate identifies "init's commit" by content shape alone, so a commit from another branch with an identical `.wsx.conf` can still be named with revert or reset advice (WR-10, reproduced). It needs a hook that drops init's commit and switches, so it is a Warning rather than a Blocker.

**Previous findings:** WR-02, WR-03, WR-04, WR-06, WR-07, WR-08, IN-01 to IN-05 and IN-08 to IN-12 are outside this diff and were not re-reviewed. They stay open in the ledger. WR-09 still applies, now to the post-commit reads in `settle_holder_commit` (`src/init/apply.rs:595`, `:598`, `:609`, `:619-620`, `:625`). Each one exits 6 through `?` after git has committed, with no refusal naming the commit. The plan put WR-09 out of scope, so it is not counted again here.

## Narrative Findings (AI reviewer)

## Warnings

### WR-10: `is_init_commit` names a commit by content shape alone, so another branch's identical manifest commit is called init's and its revert or reset is advised

**File:** `src/init/apply.rs:618-622`, `src/init/apply.rs:638-650`
**Issue:** Step 2 of `settle_holder_commit` names the holder HEAD's commit when `is_init_commit` holds. That gate only checks that the commit is not the tip and that `verify_commit` returns Verified or Moved: one parent, plus exactly an added regular `.wsx.conf` whose bytes equal the proposal. It never checks that this run made the commit. Two workspace branches initialized with the same declarations have byte-identical `.wsx.conf` files, so another workspace branch whose tip is its own init commit passes the gate.

Reproduced at HEAD. Setup: `workspace/other` has a tip commit adding `only mine\n`, made separately. A post-commit hook runs `git reset -q --hard HEAD~1 && git switch -q workspace/other`. Running `wsx init --apply --workspace workspace/dev --only mine` exits 1 with:
`init's commit 2337de7b… is on refs/heads/workspace/other` and `to proceed: inspect 2337de7b… on refs/heads/workspace/other and remove it (git revert, or git reset while it is unpublished)`.
The holder's HEAD reflog showed init's real commit as `55ca1eb commit: chore(wsx): add workspace manifest`. `2337de7` appears there only as `checkout: moving from workspace/dev to workspace/other`.

This is the harm CR-04 was about: following the advice reverts or resets a commit init never made, on a branch that may be shared, and `refusal.commit` hands devflow the same wrong id. T-12-58 accepted a content-identity assumption only for the workspace ref under a second concurrent `wsx init`. It did not cover the holder's HEAD on an unrelated branch, which is the one place this plan set out to stop naming foreign commits. The trigger needs two anomalies: a hook or actor that drops init's commit, then a switch to such a branch. That is why this is a Warning and not a Blocker.

**Fix:** Require evidence that this run made the commit, not only its shape. Before `commit_only`, record the holder's HEAD reflog position, for example the number of entries from `git reflog show --format=%H HEAD` or the newest entry's id and time. After the commit, accept a holder commit only when it appears as a newer HEAD reflog entry whose subject starts with `commit` and ends with `MESSAGE`. That entry also identifies init's commit directly when HEAD has moved on since. When `core.logAllRefUpdates` is off and there is no reflog, fall back to `None`.

Add the failing control: a unit test (`Stage::AfterHolderCommit`: `git reset -q --hard HEAD~1`, then `git switch -q other`, where `other`'s tip adds an identical `.wsx.conf` on another parent). It should expect `holder_switched` with `commit()` `None` and no human line naming `other`'s tip.

### WR-11: The no-commit verdicts state causes and locations the code never checked; three are false in reproducible cases

**File:** `src/init/mod.rs:497-504`, `:548-557`; `src/init/apply.rs:624-631`; `docs/init.md:309`, `:313`
**Issue:** The new no-commit arms tell the user where init's commit is and why, but `settle_holder_commit` only knows that it could not attribute one:
1. **`hook_changed_commit` with `commit: None`** says "a hook or another writer committed on top of it … init's commit is in the workspace branch's history". It is returned for any Changed ref target that `is_changed_init_commit` rejects. Reproduced with a post-commit hook `git reset -q --hard develop`: the workspace branch ended at `develop`'s root `7adca85`, and init's commit was in neither the branch's history nor on top of anything. The message and the advice ("find init's commit … in the workspace branch's history") are both false. The same arm also catches init's own commit as a pre-commit hook changed it on top of another writer's commit F (D-28 window plus a rewriting hook). That commit is the tip itself, and before this change it was correctly named.
2. **`holder_switched`, committed, not back, no commit** says "`<to>` does not end in it". Reproduced with a pre-commit hook `git symbolic-ref HEAD refs/heads/side; …; git add extra.txt` (`side` at the tip): `side`'s tip `80fa6c7` was init's commit, as the hook changed it (`.wsx.conf` plus `extra.txt`), yet the message said `refs/heads/side does not end in it`.
3. **`holder_switched`, back** says the worktree "left … and came back". Reproduced with a post-commit hook `git reset -q --hard HEAD~1` that never switched: the refusal kind is `holder_switched` and the message describes a switch that did not happen. This arm predates 12-20, but this plan kept it unchanged as the step 4 fallback.

None of these names a foreign commit, so none is destructive. They do send the user to look in the wrong place, and `docs/init.md` repeats the claims as the contract (row 313: "When the workspace branch moved on past init's commit instead, a post-commit hook or another writer having committed on top of it").
**Fix:** Word each no-commit arm by what init checked, for example:
- `hook_changed_commit`: "the workspace branch moved from <tip> to <ref target> after init's commit, to a commit init cannot attribute, so init names none; git reflog on the workspace branch shows init's commit; no wsx key was written".
- `holder_switched`: "… while init committed, and init cannot tell which commit is its own (git reflog in that worktree shows it) …".

Alternatively, find init's commit in the reflog (see WR-10) and claim "in the branch's history" only when `is_ancestor(init_commit, ref target)` holds. Update the two docs rows to match. Add tests for the reset case (1) and the pre-commit switch case (2) that assert the message makes no claim the fixture contradicts.

### WR-12: The `committed` distinction exists only in prose; JSON consumers cannot tell "nothing was committed" from "a commit landed somewhere unknown"

**File:** `src/init/mod.rs:300-303` (`committed`), `src/init/report.rs:631-669` (`refusal_json`), `docs/init.md:309`
**Issue:** 12-20 adds `HolderSwitched.committed` because the before-commit case ("nothing was committed; init undid its staging") and the new after-commit case ("init's commit is not on <from> and <to> does not end in it") need opposite recovery. `refusal_json` drops the field, and both cases serialize as `kind: "holder_switched", commit: null`. Before this change, every after-commit `holder_switched` that was not a switch back carried a commit. A consumer such as devflow, which learns the state only from `refusal.kind` and `refusal.commit`, would see `commit: null` and treat it as "nothing committed": switch back and rerun. That leaves init's commit stranded on another branch, possibly a shared one. The message is the only carrier, and the docs give it as free text.
**Fix:** Expose the flag, for example `refusal.committed: bool`, nullable or false for other kinds, in `refusal_json`, `docs/json/init.v1.schema.json` and the SCHEMA_PINS, with a contract case. This overlaps IN-12 (branch and worktree also only in prose). If the schema must stay frozen for this phase, document in `docs/init.md` that `holder_switched` with a null commit does not mean nothing was committed, and record the gap against IN-12.

## Info

### IN-13: docs say init reads the holder's HEAD only when the workspace branch did not receive init's commit

**File:** `docs/init.md:198-200`
**Issue:** "Only when the workspace branch did not receive init's commit does init read the worktree's HEAD again." The code also reads HEAD when the ref moved to a Changed commit (`apply.rs:606`, falling through to `:609`). That covers init's own commit as a hook changed it, and a HEAD commit that passes `is_init_commit` then wins over `hook_changed_commit` (plan truth 6). The paragraph hides that precedence.
**Fix:** "Only when the workspace branch holds neither init's verified commit nor init's change on another writer's commit does init read the worktree's HEAD again; a commit there that verifies as init's is named in `holder_switched`, even when a hook also changed the workspace branch."

### IN-14: The refusal variants admit states no code path builds, and message() and advice() disagree on one of them

**File:** `src/init/mod.rs:263-272`, `:287-307`, `:498`; `src/init/report.rs:370-372`
**Issue:** `HolderSwitched` allows `committed: false` with `commit: Some(_)` and `committed: true` with `left: Some(_)`. `HookChangedCommit` allows `commit: None, on_branch: false`. For that last one, `message()` (`HookChangedCommit { commit: None, .. }`) says "the workspace branch moved on … no wsx key was written", while `advice()` gives the temporary-path text "make the hook leave init's commit as it is". Nothing builds these states today (the temporary path always wraps `Some`), but the bool plus two options invite a future caller to build an incoherent refusal.
**Fix:** Model the phase as an enum, for example `HolderSwitched { …, phase: Before { left: Option<Leftover> } | After { commit: Option<ObjectId> } }`, and give the holder-path HookChangedCommit its own `commit: Option` while the temporary path keeps a plain `ObjectId`.

### IN-15: Already-defended-elsewhere: `commit != tip` in `is_init_commit`

**File:** `src/init/apply.rs:645`
**Category:** necessity
**Issue:** `apply_in_holder` runs only for `Outcome::Ready` (`apply.rs:96`). The preview reports Ready only when the tip's root has no `.wsx.conf` (`settings.root` is `RootEntry::Absent`, `mod.rs:811-823`; Ready is built at `mod.rs:1021-1023` on the no-manifest branch). `verify_commit(tip, tip, …)` therefore can never find an added `.wsx.conf` and always returns Changed, so the `commit != tip` conjunct never decides. As a result, the `side` at `T` variant of `holder_switch_after_a_switch_names_no_commit` passes with the guard deleted and does not pin it. Whether to keep it as a cheap short-circuit that skips three git reads is a judgment call.
**Fix:** Keep it as a documented fast path ("the tip has no `.wsx.conf`, so this only skips the reads"), or drop it. Do not count the `side` at `T` variant as coverage for it.

### IN-16: `applied` after a post-commit holder switch says nothing about the switch

**File:** `src/init/apply.rs:599`, `:554-559`
**Issue:** Under the [auto] decision, a Verified ref writes the keys and reports `applied` with `next: wsx install-hooks`, while the holder worktree stays on the branch it switched to (`develop` in the test). The report, human or JSON, never says the worktree is no longer on the workspace branch, so the user may continue working on `develop` unaware.
**Fix:** When `head_branch(holder)` no longer names the workspace branch after a Verified settle, emit a warning diagnostic such as "wsx init: warning: <worktree> is now on <branch>, not <workspace branch>". This is a non-fatal read with no JSON change.

---

_Reviewed: 2026-12-20T15:01:16Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
