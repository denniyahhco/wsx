---
phase: 08-worktree-lifecycle
reviewed: 2026-12-08T00:00:00Z
depth: deep
files_reviewed: 36
files_reviewed_list:
  - docs/exit-codes.md
  - docs/json/land.v1.schema.json
  - docs/json/new.v1.schema.json
  - docs/json/README.md
  - docs/json/rm.v1.schema.json
  - docs/json/update.v1.schema.json
  - docs/worktree.md
  - src/check/mod.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/patches.rs
  - src/git/quote.rs
  - src/git/testing.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/main.rs
  - src/model/mod.rs
  - src/sync/mod.rs
  - src/sync/report.rs
  - src/worktree/landed.rs
  - src/worktree/land.rs
  - src/worktree/mod.rs
  - src/worktree/new.rs
  - src/worktree/report.rs
  - src/worktree/rm.rs
  - src/worktree/update.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/env.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/worktree.rs
findings:
  critical: 1
  warning: 5
  info: 4
  total: 10
  necessity: 0
status: issues_found
---

# Phase 08: Code Review Report

**Reviewed:** 2026-12-08
**Depth:** deep
**Files Reviewed:** 36
**Status:** issues_found

## Summary

I read the new `src/worktree/*` and `src/git/patches.rs` files in full. For the large existing files (`model`, `sync`, `merge`, `cli`, `worktrees`, `contract.rs`) I read the diff hunks from `b77596a` and traced the helpers they call (`delete_ref`, `fast_forward_in`, `sole_holder_of`, `holder_checks`, `is_branch_name`, `list_refs`, the model's `candidates`). I checked the JSON schemas' member sets against `report.rs`, and they match.

Five findings were reproduced against `target/debug/wsx`, built at 19:02 after the last source commit (`2bcd699`, 19:01), in a scratch repository that has since been removed: CR-01, WR-01, WR-02, WR-03 and WR-04. The other findings come from reading the code.

What has the most impact: `wsx rm` run from inside the branch's own worktree removes the worktree and then fails, leaving the branch and its record behind. `wsx rm` on a worktree whose directory is gone fails with an unhelpful exit-6 error. `wsx update` reports an untracked file in the way of a fast-forward as a git failure instead of a refusal. The landed check refuses wrongly after a fast-forward onto a workspace commit that is not a merge. The pre-push guard turns itself off when the only inferred workspace branch has a record.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: `wsx rm` from inside the branch's worktree removes the worktree, then fails and keeps the branch and record

**File:** `src/worktree/rm.rs:264-275`, `src/git/merge.rs:245-246`
**Issue:** `rm` runs `git worktree remove` from the main worktree, and that removal works. It then deletes the branch and the record through `Repo::delete_ref`, whose child runs in `self.worktree()`, the worktree wsx discovered from its current directory. When the user runs `wsx rm feat` from inside `.worktrees/feat`, which is the natural place to be when finishing a branch, that directory no longer exists by the time `delete_ref` runs. The spawn fails, and the command stops with exit 6 after the worktree is gone but before the branch and the record are deleted.

Reproduced: `wsx new --no-sync feat`, `cd .worktrees/feat`, `wsx rm feat` gave `wsx rm: canonicalize …/.worktrees/feat: No such file or directory (os error 2)` with exit 6. Afterwards `refs/heads/feat` and `refs/wsx/new/feat` both still existed and the worktree was gone. Control: running `wsx rm feat` again from the main worktree removed both refs and exited 0.

This breaks the module's own claim that the worktree, branch and record are removed together. It also leaves the JSON consumer with only a `git_failed` error, after the destructive step has already happened. No test runs `rm` from inside the branch's own worktree.
**Fix:** Run every git child that comes after the removal in a directory that survives it, for example the main worktree path `rm` already has (`main`), or `repo.common_dir()`:
```rust
// rm.rs, after worktree_remove
repo.delete_ref_in(git, main, &branch_ref, &tip)?;
if let Some(record) = &record {
    repo.delete_ref_in(git, main, &record_name, record)?;
}
```
Here `delete_ref_in` is `delete_ref` with an explicit `cwd`. Alternatively, refuse up front when `holder.path` contains the current directory, and print `cd <main> && wsx rm <branch>` as the fix. Add a contract test that runs `rm` with the branch's worktree as the current directory.

## Warnings

### WR-01: `wsx update` reports an untracked file blocking a fast-forward as exit 6 `git_failed`, not the documented refusal

**File:** `src/worktree/update.rs:187-192`, `src/worktree/update.rs:229-250`
**Issue:** A fast-forward that `git merge --ff-only` refuses becomes `Error::GitFailed`. `holder_checks` has already ruled out tracked changes, so the realistic cause is an untracked file the fast-forward would overwrite. On the merge path, the same situation is `untracked_would_be_overwritten` with exit 1, as `docs/worktree.md:81` documents. On the fast-forward path it is exit 6 with git's raw message. `wsx new` handles the same fast-forward failure gracefully (`BranchState::NotFastForwarded`).

Reproduced: the workspace adds `x.txt`, and the branch's worktree has an untracked `x.txt`. `wsx update feat` exited 6 with `git merge --ff-only … exited 1: error: The following untracked working tree files would be overwritten by merge`. `wsx new --no-sync feat` on the same state exited 0 with `not_fast_forwarded`.
**Fix:** In `fast_forward`, when the tip did not move and the child failed, check it with the same logic `sync::failed_merge` uses (`repo.untracked_overwrites(git, holder, previous_tip, workspace)`). Return `Refusal::UntrackedWouldBeOverwritten { paths, stderr }` when the list is not empty, and keep `GitFailed` only for other failures.

### WR-02: `wsx rm` on a worktree whose directory is gone fails with exit 6, not `stale_worktree` with a fix

**File:** `src/worktree/rm.rs:209-234`, `src/worktree/rm.rs:282-297`
**Issue:** `rm::holders` does not check `entry.prunable`, and does not check whether the holder's directory exists, both of which `sync::sole_holder_of` (`src/sync/mod.rs` `sole_holder_of`) does. `dirt()` then runs `git status` and `ls-files` in a directory that no longer exists. Deleting the worktree directory by hand is a common thing to do before `wsx rm`.

Reproduced: `wsx new --no-sync g`, `rm -rf .worktrees/g`, then `wsx rm g` exited 6 with `canonicalize …/.worktrees/g: No such file or directory`. `wsx update g` on the same state exited 5 `stale_worktree`, naming `git worktree prune` as the fix.
**Fix:** Apply the same stale check before `holder_refusal`. Either reuse the stale-check loop from `sole_holder_of` (factor it out), or return `git::Error::StaleWorktree { worktree, git_dir: repo.common_dir(), locked }` for any holder that is `prunable` or whose directory is gone. Another option is to treat a missing directory as "no worktree" and delete only the refs.

### WR-03: The landed check counts a workspace commit reached by a fast-forward as the branch's own, so `rm` refuses wrongly and `--force` lists it as discarded

**File:** `src/worktree/landed.rs:165-185`, `src/git/patches.rs:36-46`
**Issue:** `absorbed` looks only at merges on the branch's first-parent line (`rev-list --first-parent --merges`). `wsx update` and the re-run fast-forward in `wsx new` both move a branch that has no commits of its own onto the workspace tip, and the record stays at the original cut. When that tip is a plain commit and not a merge (for example the user committed directly on the workspace branch), nothing is absorbed. The workspace commit is then reachable from the tip but not from `fork`, so it counts as the branch's own. Its non-personal paths are compared against the integration ref, and `rm` refuses `not_landed`. `--force` then reports those paths as discarded, although they are still on the workspace branch. `docs/worktree.md:161-163` says changes `wsx update` brought in are never the branch's own. The unit test `squash_after_a_fast_forward_update_is_content` passes only because its workspace tip is a `--no-ff` merge.

Reproduced: `new feat`, a plain workspace commit adding `x.txt`, `wsx update feat` (fast-forwarded), commit `a.txt` on feat, `wsx land feat`, squash-land `a.txt` upstream and fetch. `wsx rm feat` exited 1 with `feat's own changes to these paths are not on origin/develop: x.txt`.
**Fix:** Treat as absorbed the newest commit on the branch's first-parent line that is also on the workspace first-parent line `WL`, whether it is a merge or not. For example, walk `first_parent_line(tip, fork)` and take the first id in `line`. Alternatively, advance the record when `update` or `new` fast-forwards a branch that has no commits of its own. Add a unit test like `squash_after_a_fast_forward_update_is_content` where the workspace tip is a plain commit.

### WR-04: The pre-push guard turns off when the only inferred workspace branch has a record

**File:** `src/model/mod.rs:560-565`, `src/guard/mod.rs:134`
**Issue:** `candidates` removes every branch named under `refs/wsx/new/`, whether or not that record belongs to the branch that exists now. When `wsx.sourceBranch` is unset and the only `workspace/*` branch has a record, resolve returns `NotConfigured`. The guard maps that to `Outcome::NotConfigured` and exit 0, so nothing is checked and personal paths can be pushed.

This happens with a stale record (D-06 allows one). For example, a branch made with `wsx new workspace/dev` is deleted with `git branch -D` instead of `wsx rm`, and later a real workspace branch with the same name is created by hand. `contract.rs:723-730` describes this case as failing closed, but it tests only `check` (exit 3). The pre-push test with a record (`contract.rs:746`) sets `wsx.sourceBranch`, so it never reaches this path.

Reproduced: `sourceBranch` unset, one candidate `workspace/dev`, plus `refs/wsx/new/workspace/dev`. `wsx check` exited 3 and `wsx pre-push origin <url>` exited 0 with "nothing was checked". Control: without the record, `check` inferred `workspace/dev`.
**Fix:** Make the guard fail closed when inference found no candidate only because records hid them. For example, carry the recorded-and-hidden names in `Error::WorkspaceCandidates` or `NotConfigured`, and have `guard::run` refuse (or classify as exit 5) when the hidden set is not empty. At minimum, add a pre-push contract test for the unset-`sourceBranch` case so the fail-open becomes an explicit decision. Because D-05 and D-06 are locked decisions, changing them is the operator's call.

### WR-05: `rm --force` prints commit subjects to stderr without quoting, so control bytes reach the terminal

**File:** `src/worktree/report.rs:1048-1053`, `src/git/patches.rs:104-143`
**Issue:** `commit_lines` returns `%h %s` as raw bytes, and `rm_discard_lines` writes them with `String::from_utf8_lossy` and no other processing. The module doc (`report.rs:5-6`) promises that every byte value in prose goes through `git::c_quote`. A commit subject comes from someone else's history, since branches merge other branches. A subject that contains ESC/OSC sequences or a carriage return is written to the user's terminal as-is, where it can rewrite the earlier "discarded" lines or set the window title.
**Fix:** Quote the subject the same way paths are quoted:
```rust
.map(|line| format!("  commit {}", quoted(line)))
```
Or quote only the subject after the first space, so the abbreviated id stays plain.

## Info

### IN-01: Four copies of the run/report/exit code path in the CLI

**File:** `src/cli/mod.rs:395-621`
**Issue:** `run_new`, `run_update`, `run_land` and `run_rm`, each about 45 lines, are identical apart from the report type and renderer. The same is true of `new_here`, `update_here`, `land_here` and `rm_here`, including the branch-name usage check. A fix to one path (for example how exit classes or JSON are emitted) has to be made in four places.
**Fix:** Write one generic `run_lifecycle<R>(spec, sinks, branch, run: impl FnOnce(&Repo, &Git) -> Result<R, model::Error>, human: fn(&R) -> Human, json: fn(&R) -> Vec<..>, refuses: fn(&R) -> bool)`.

### IN-02: A not-landed verdict with no fork gives an empty path list and a `wsx sync` fix that cannot help

**File:** `src/worktree/landed.rs:80-85`, `src/worktree/report.rs:995-1009`
**Issue:** When there is no fork (no record ancestor, and no merge base with the integration ref), the verdict is `NotLanded { paths: [], commits: [] }`. `rm` then prints "own changes to these paths are not on …:" with no paths, and suggests `wsx sync`, which cannot create a merge base. With `--force`, nothing is listed as discarded even though the whole branch is lost.
**Fix:** Give this case its own refusal text (for example "shares no history with <integration>"), or list the branch's commits in `discarded.commits` when there is no fork.

### IN-03: The `checked_out_elsewhere` message claims a check the code does not make

**File:** `src/worktree/report.rs:899-904` vs `src/worktree/rm.rs:302-308`
**Issue:** The message says rm "removes a branch only with the one worktree wsx new made for it". `holder_refusal` refuses only the main worktree or more than one holder. A single linked worktree anywhere on disk, made by hand, is removed together with its ignored files, and the code never compares it with `worktree_path(...)`.
**Fix:** Either reword the message ("only when one linked worktree holds it"), or check `holder.path` against `worktree_path(main, &model, branch)` and refuse otherwise.

### IN-04: Refusal fix text differs from the docs and from the other commands

**File:** `src/worktree/report.rs:96-100`, `src/worktree/report.rs:964-971`
**Issue:** The fix line for `stale_record` is printed without the leading tab that every other printed command has (`format!("\t{command}")`). The `unrecorded` refusal never mentions `--force`, although `docs/worktree.md:146` gives `--force` as the way past it.
**Fix:** Print `\t{command}` for `stale_record`, and add "or run wsx rm with --force to remove it anyway" to the `unrecorded` line.

---

_Reviewed: 2026-12-08_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
