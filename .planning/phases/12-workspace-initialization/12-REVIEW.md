---
phase: 12-workspace-initialization
reviewed: 2026-12-20T22:55:55Z
depth: deep
files_reviewed: 4
files_reviewed_list:
  - src/git/commit.rs
  - src/init/apply.rs
  - tests/harness/init.rs
  - docs/init.md
findings:
  critical: 0
  warning: 0
  info: 6
  total: 6
  necessity: 1
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-20T22:55:55Z
**Depth:** deep
**Files Reviewed:** 4
**Status:** issues_found

## Summary

This is an incremental deep review of plan 12-22, which closes CR-05 per operator decision D-33 (diff `d0ad4eb..HEAD -- src tests docs`, commits `c4bc051` to `f0a714c`). It replaces the previous `12-REVIEW.md`. New IDs continue after CR-05, WR-16 and IN-21. Findings the ledger already tracks as open (WR-14, WR-15, WR-16, IN-18 to IN-21, WR-09 and the others) are not repeated. None of them got worse with this change.

I traced these call chains: `apply_in_holder` (`reflog_action`) → `Repo::commit_only` → `Git::run_with_input_within` → `command_within` (`Command::env`, applied after the snapshot scrub). Then `settle_holder_commit` → `made_by_this_run` → `Repo::head_log` → `git log -g ... HEAD --`, and from there through `is_init_commit` and `is_changed_init_commit`. I also read the new unit tests, the new harness test, and the docs and D-33 text.

**CR-05 is closed.** A reflog entry written before this run cannot carry this run's `GIT_REFLOG_ACTION`. That holds whichever log git reads in HEAD's place, so the branch-log fallback can no longer select a copy. The variable is set only on the child, through `Command::env`. No `set_var` is used, no dependency is added and nothing prompts.

The remaining findings are Info only:
- The exact-subject rule also accepts commits that a hook makes during the run, which is wider than D-33's stated consequence (IN-22).
- "No earlier run can have logged" overstates a pid-plus-wall-clock value (IN-23).
- Steps 1 and 3 read HEAD's resolved log, not the workspace branch's own log (IN-24).
- The run's action is never reported (IN-25).
- A harness test is missing an in-test precondition (IN-26).
- One test assertion cannot fail (IN-27, necessity).

How I checked the claims:
- I ran three named tests at HEAD with `scripts/check.sh test -E 'test(=...)'`, and all passed: `init::apply::tests::branch_log_read_as_head_log_names_no_commit`, `init::linked_holder_without_reflogs_names_no_copied_commit` and `init::apply::tests::made_by_this_run_needs_this_runs_action`.
- I checked the git-level behaviour with scratch repositories under `/tmp`, using git 2.56.1. The scratch repositories have been removed.
- I did not drive the wsx binary end to end for IN-22, and I did not run `scripts/check.sh all`.

## Info

### IN-22: Any commit a hook makes with init's subject during the run passes `made_by_this_run`, which is wider than D-33's "a hook that cherry-picks init's commit"

**File:** `src/init/apply.rs:681-691, 702-708`; `docs/init.md:238-245`; `.planning/phases/12-workspace-initialization/12-CONTEXT.md` (D-33 accepted consequences)
**Issue:** Hooks inherit `GIT_REFLOG_ACTION`. The code comment says a hook's entries only start with the action: "its `git reset` logs `<action>: updating HEAD` and its `git switch` logs `<action>` alone". The docs list one accepted case: "a hook that cherry-picks init's commit … gets that copy named, since it carries init's change from this run".

Confirmed with git 2.56.1 and `GIT_REFLOG_ACTION="wsx init 1-2"`. Each of the following logs exactly `wsx init 1-2: chore(wsx): add workspace manifest`, which is the subject `made_by_this_run` accepts:
- `git cherry-pick O` of *any* commit whose subject is init's, including a copy O made before the run;
- `git commit --amend --no-edit`;
- `git commit -C O`;
- `git am` of a patch with that subject.

`git rebase` logs `<action> (pick): …` and does not match.

Concrete case: a post-commit hook runs `git reset -q --hard HEAD~1 && git switch -q other && git cherry-pick O`, where O is a pre-run copy that adds the proposal's `.wsx.conf` alone. Init's commit N is dropped. O′ on `other` carries this run's exact subject, and step 2's shape check (Moved) passes. `holder_switched` then reports "init's commit O′ is on refs/heads/other", but O′ is not init's commit, and init's real commit is not mentioned.

Separately, a post-commit `git commit --amend` is now named as `hook_changed_commit`. Before this change it was unnamed, because the amend entry was logged as `commit (amend): …`. That naming is arguably right, but it is not documented.

The in-process tests drive their "hooks" through `set_hook` closures run with `scratch.env`. Those closures never inherit the action, so no unit test exercises this.

How checked: the git behaviour was confirmed by a scratch probe. The wsx-level outcome comes from reading the code, not from a run.

**Fix:** This is an operator decision (D-33). One option is to widen the accepted consequence in D-33 and docs/init.md:244-245 to "a commit any hook of init's commit makes with init's subject (amend, cherry-pick of any commit with that subject, `commit -C`, `am`)". The `made_by_this_run` comment would then also list these commands next to reset and switch. The other option is to narrow acceptance, for example by naming a commit only when its exact-subject entry is the *oldest* entry in the log that carries `<action>`. Post-commit hook entries are always newer than init's own entry.

### IN-23: "A value no earlier run can have logged" rests on pid plus wall-clock nanoseconds, with a constant fallback

**File:** `src/init/apply.rs:63-74`; `docs/init.md:214-216`
**Issue:** The action is `wsx init <pid hex>-<nanos hex>`, and the nanoseconds come from `SystemTime` (CLOCK_REALTIME). That clock can step backwards (NTP, a VM snapshot restore) or be frozen (libfaketime in CI). It becomes `0` when it reads before the epoch, through `map_or(0, …)`.

The pid is often the same across runs in a container. When wsx is the entrypoint it is PID 1. So two runs can produce the same value. If they do, an entry an earlier init run logged, naming that run's commit, is accepted as this run's. That is the CR-05/WR-10 failure mode again, now resting only on clock behaviour.

The whole of D-33's guarantee rests on this sentence, yet the doc comment and docs state it as absolute. In practice the risk is small.

How checked: by reading the code only.

**Fix:** Add a per-process random component without a new dependency, for example the low 64 bits of `std::collections::hash_map::RandomState::new()` hashing a constant, which std seeds from the OS. Or reword docs/init.md:214 and the doc comment to "a value no earlier run is expected to have logged (pid and wall-clock time)", and list a frozen or pre-epoch clock under the fail cases.

### IN-24: Steps 1 and 3 judge the workspace ref but read the log of whatever branch HEAD names, so a post-commit switch under-names init's commit when HEAD keeps no reflog

**File:** `src/init/apply.rs:640-647, 666-672, 699`; `docs/init.md:225-232`
**Issue:** `made_by_this_run` always reads `git log -g HEAD`. When HEAD keeps no reflog of its own, git reads the log of the branch HEAD names *at read time*.

Example: the holder has no HEAD log while `workspace/dev` keeps its log. A D-28 move to F happens, and then a post-commit hook switches the holder to `side`. N on F is still recorded in `workspace/dev`'s log under this run's exact subject, yet step 1 reads `side`'s log and returns `workspace_moved` with no commit named. Step 3 behaves the same way for a Changed tip.

The direction is fail-safe, and docs/init.md:228 ("when that branch's log records it", meaning the branch the worktree is on) is consistent with it. Still, the evidence for the ref these steps judge sits in that ref's own log.

How checked: by reading the code. The fallback rule, including for linked worktrees, was confirmed with a git scratch probe.

**Fix:** Give `head_log` a ref parameter, for example `log_of(git, worktree, refname)`. Steps 1 and 3 would read `workspace_ref`'s log and accept an exact entry there or in HEAD's resolved log. Step 2 keeps HEAD's log. Add the switch-after-move case without a HEAD log to `holder_without_a_head_reflog_names_this_runs_commit`.

### IN-25: The run's action is never reported, so "look for it with git reflog" cannot use the one discriminator D-33 created

**File:** `docs/init.md:234-236`; `src/init/apply.rs:482` (the `action` never reaches `Report` or `Refusal`)
**Issue:** After D-33, the holder's reflog can hold several `wsx init <id>: chore(wsx): add workspace manifest` entries, for example from earlier runs whose commits were reverted. Every unnamed-commit refusal tells the user to "find init's commit with git reflog in <worktree>". But neither the human output nor the JSON contains this run's `<id>`, so the user cannot tell which entry is this run's.

This sits next to WR-14, which is open, and does not make it worse: before this change all of those entries read `commit: chore(wsx)…` and were just as ambiguous.

How checked: by reading the code only.

**Fix:** Carry the action on the holder-path refusals that name no commit, as human text and as a JSON member, and point the advice at it: "the reflog entry `wsx init <id>: chore(wsx): add workspace manifest`". That would also give WR-14 a precise target.

### IN-26: `linked_holder_without_reflogs_names_no_copied_commit` does not show that git read `other`'s log as HEAD's, so its negative assertions do not prove the fallback happened

**File:** `tests/harness/init.rs:3300-3411`
**Issue:** The test asserts a null `refusal.commit`, and that O appears nowhere. It checks the preconditions before the run: no linked HEAD reflog, no workspace reflog, and `other` keeps its reflog. It never checks the postcondition its doc comment states: "git reads `other`'s reflog as HEAD's".

Suppose git stopped falling back for a linked worktree, or the hook's switch failed silently. Then the log would be empty and the assertions would pass vacuously, which is the false-green shape CLAUDE.md calls out. The unit twin `branch_log_read_as_head_log_names_no_commit` does assert it, with `git log -g -n 1 --format=%H HEAD --` == O, but only for the main worktree.

How checked: the test passes at HEAD, which I ran. The linked-worktree fallback holds in git 2.56.1: after `git switch other`, `git log -g HEAD` in a linked worktree with no HEAD log printed `other`'s entries. I confirmed that with a scratch probe.

**Fix:** After the run, add the same assertion the unit test makes, in LINKED: `lab.text(&["-C", linked, "log", "-g", "-n", "1", "--format=%H", "HEAD", "--"])` (or the fixture's LINKED git helper) equals `copy`.

### IN-27: Already-defended-elsewhere — the process-environment assertion in `commit_only_logs_the_given_reflog_action` cannot fail

**File:** `src/git/commit.rs:699-741` (assertion at 736-740)
**Category:** necessity
**Issue:** The test reads `std::env::var_os("GIT_REFLOG_ACTION")` before and after `commit_only`, and claims this proves "the variable reaches that one child only". `commit_only` sets the variable through `Command::env` (`commit.rs:210-211` → `spawn.rs:627-629`), which never touches the parent's environment. The only way to change it is `std::env::set_var`, and `clippy.toml:24` bans that. So the assertion guards a state the repository already rules out.

It also does not test what it claims: it never checks that *other* children run without the variable.

How checked: by reading the code and `clippy.toml`.

**Fix:** Drop the assertion and the "reaches that one child only" sentence. If the claim matters, test it directly: after `commit_only`, run a `Git` child such as `git var GIT_REFLOG_ACTION`, or a `git commit` whose reflog subject should start with `commit:`, and assert that it does not see the value.

---

_Reviewed: 2026-12-20T22:55:55Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
