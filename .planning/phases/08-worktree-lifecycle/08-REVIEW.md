---
phase: 08-worktree-lifecycle
reviewed: 2026-12-09T00:00:00Z
depth: deep
files_reviewed: 8
files_reviewed_list:
  - src/git/merge.rs
  - src/worktree/rm.rs
  - src/worktree/mod.rs
  - src/worktree/update.rs
  - src/worktree/new.rs
  - tests/harness/contract.rs
  - tests/harness/worktree.rs
  - docs/worktree.md
findings:
  critical: 0
  warning: 6
  info: 5
  total: 11
  necessity: 0
status: issues_found
---

# Phase 08: Code Review Report (gap-closure pass, plan 08-12)

**Reviewed:** 2026-12-09
**Depth:** deep
**Files Reviewed:** 8 (the 08-12 diff `2bbcbba..HEAD`; helpers it calls traced: `Git::run`/`Git::command` in `src/git/spawn.rs`, `sync::read_ref`, `landed::check`/`absorbed`, `update_ref_logged`)
**Status:** issues_found

## Summary

This pass reviewed the 08-12 gap closure for CR-01 and WR-03, and re-checked every earlier finding against the current code. No file outside the 8 listed changed between the first review (`2bcd699`) and `HEAD` apart from docs and tests (`git diff --stat 2bcd699..2bbcbba -- src` is empty), so the earlier findings in unchanged files still hold as written.

**CR-01: resolved.** `rm.rs:265-276` now runs `worktree_remove` and both `delete_ref_in` calls in the main worktree (the first `git worktree list` entry). `Git::command` (`spawn.rs:463-474`) canonicalises that path and, because it is not wsx's own worktree when wsx runs from the linked one, strips git's local env vars, so a hook's `GIT_DIR` for the removed worktree cannot redirect the child. Spaces in the path are passed through `Command::current_dir` unquoted, and symlinks are canonicalised before the own-worktree comparison. In a bare repository the first entry is the bare directory, where `git update-ref -d` works. The plan summary records the failing direction (exit 6, `canonicalize …/.worktrees/feature/x`) before the fix. The test covers `--json` only, but the human renderer does not read the current directory after the removal.

**WR-03: resolved for the reproduced path only, so it stays open in narrowed form.** `wsx update` (`update.rs:190-195`) and the `wsx new` re-run (`new.rs:332-342`) now move the record by compare-and-swap when the tip read before the fast-forward equals the record. The reproduced scenario (`wsx update` fast-forwards a branch with no commits of its own over a plain workspace commit) now gives `landed: content`, and `contract::rm_removes_a_squash_landed_branch_after_a_fast_forward_update_over_a_workspace_commit` pins it. The same misattribution is still reachable through a fast-forward that wsx did not perform; see WR-03 below. A started branch has its record moved only when record == tip, which by definition means no commits since the record, so the started-branch controls hold.

**Issue #50 (context).** The 08-12 change does not make #50 worse. `wsx land` merges `--no-ff`, so after land a started branch's tip is never equal to its record, and D-30 never moves that record. #50's `no_changes` comes from `absorbed` picking the land merge, which is unchanged.

New findings: WR-06 (the order of the fast-forward and the record move leaves a state that no re-run repairs) and IN-05 (the started-branch controls assert `contains`, which hides the misattribution that WR-03 still allows).

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: `wsx update` reports an untracked file blocking a fast-forward as exit 6 `git_failed`, not the documented refusal (carried forward, still holds)

**File:** `src/worktree/update.rs:190-198`, `src/worktree/update.rs:232-257`
**Issue:** `fast_forward` is unchanged by 08-12. When `git merge --ff-only` refuses because an untracked file would be overwritten, the result is still `Error::GitFailed` with exit 6. On the merge path the same situation is `untracked_would_be_overwritten` with exit 1, and `wsx new` reports it as `NotFastForwarded`. The new record move now sits after this call, so a refused fast-forward also skips the record move. That part is correct.
**Fix:** As before: when the tip did not move, call `repo.untracked_overwrites(git, holder, previous_tip, workspace)` and return `Refusal::UntrackedWouldBeOverwritten { paths, stderr }` when the list is not empty.

### WR-02: `wsx rm` on a worktree whose directory is gone fails with exit 6, not `stale_worktree` with a fix (carried forward, still holds)

**File:** `src/worktree/rm.rs:209-235`, `src/worktree/rm.rs:283-298`
**Issue:** `holders` still checks neither `entry.prunable` nor whether the directory exists, so `dirt()` runs git in a missing directory and fails in `Git::command`'s canonicalize (`spawn.rs:464`). The 08-12 change to `main` does not touch this path.
**Fix:** As before: return `git::Error::StaleWorktree { .. }` for a holder that is prunable or whose directory is missing, reusing the check in `sync::sole_holder_of`.

### WR-03: The landed check still counts workspace commits reached by a fast-forward that wsx did not perform as the branch's own (carried forward, narrowed)

**File:** `src/worktree/update.rs:193`, `src/worktree/new.rs:332`, `src/worktree/landed.rs:165-185`
**Issue:** D-30 moves the record only on a wsx-driven fast-forward whose tip equals the record. Two paths still produce the original symptom (`rm` refuses `not_landed` naming a workspace file, and `--force` lists it as discarded):
1. **A fast-forward done by hand.** The user runs `git merge workspace/dev` or `git pull` in the branch's worktree, where git fast-forwards by default. The tip moves to W1 and the record stays at R. Every later `wsx update` or `wsx new` sees tip W1 != record R and keeps the record (`update.rs:193`, `new.rs:332`), so D-30 never applies to this branch again. `absorbed` finds no merge, and the workspace commits R..W1 count as own.
2. **A started branch merged into the workspace by a fast-forward.** In the case `started_feature_merged_by_hand` builds, `own_commits(R..W)` contains both `src/n.txt` (correctly) and `src/x.txt` (the plain workspace commit), so the refusal's `paths` list contains `src/x.txt` as well. See IN-05.

This comes from reading the code and was not reproduced. Each step follows from `landed::check` (`fork` = record, `absorbed` empty with no merge on the first-parent line, `own_commits` = every non-merge commit R..tip).
**Fix:** Whether to extend D-30 is the operator's call. Its text rejects the first-parent absorbed fallback only if that fallback fails a started-branch control. One option: in `absorbed`, also treat as absorbed the newest commit on the branch's first-parent line that lies on the workspace first-parent line `WL` and is not reachable from the branch's own non-workspace commits. Another: document a hand fast-forward as unsupported, and add the fix line `wsx update` to the `not_landed` refusal text.

### WR-04: The pre-push guard turns off when the only inferred workspace branch has a record (carried forward, still holds)

**File:** `src/model/mod.rs:560-565`, `src/guard/mod.rs:134`
**Issue:** Unchanged since the first review: `candidates` hides every recorded branch, `resolve` returns `NotConfigured`, and `guard::run` exits 0 with nothing checked. Because 08-12 now writes records on more paths (an unrecorded re-run with a fast-forward writes one at `new.rs:336`), the trigger is marginally more common. The defect is the same.
**Fix:** As before; changing D-05/D-06 is the operator's call. At minimum add a pre-push contract test with `wsx.sourceBranch` unset.

### WR-05: `rm --force` prints commit subjects to stderr without quoting, so control bytes reach the terminal (carried forward, still holds)

**File:** `src/worktree/report.rs:1052`
**Issue:** Still `format!("  commit {}", String::from_utf8_lossy(line))`, with no `c_quote`.
**Fix:** `.map(|line| format!("  commit {}", quoted(line)))`, or quote only the subject after the first space.

### WR-06: A process that dies, or a record CAS that fails, between the fast-forward and the record move leaves a record that no re-run ever moves (new)

**File:** `src/worktree/update.rs:191-195`, `src/worktree/new.rs:317-338`
**Issue:** Both commands fast-forward the branch first and move the record second, in two separate git children. If wsx is killed between them, or `advance_record`'s compare-and-swap fails because another writer moved the record, the branch ends at W and the record stays at R == the old tip. The CAS failure also makes the command exit 6 `git_failed` after the branch has already moved, and the report is lost. A re-run cannot recover:
- `wsx update` takes the up-to-date return at `update.rs:186-188` (workspace is an ancestor of the tip) before it reads the record.
- `wsx new` sets `BranchState::UpToDate` (`new.rs:317`), and the move condition requires `FastForwarded`.

The branch is then permanently in the WR-03 state: R..W counts as own, `rm` refuses `not_landed` on workspace files, and `--force` lists them as discarded. The window is narrow, and the CAS-failure part needs two wsx runs at once, but nothing records or reports that the window was hit.
**Fix:** Move the record first and the branch second, and undo the record move if the fast-forward fails. The intermediate state (record W, tip R, R an ancestor of W) then repairs itself: `landed::check` finds the record is not an ancestor of the tip and falls back to the merge base, which can only refuse; the next `wsx update` fast-forwards because tip R is an ancestor of W. In `update.rs`:
```rust
let record = sync::read_ref(repo, git, &record_ref(branch))?
    .filter(|record| record == &previous_tip);
if let Some(record) = &record {
    advance_record(repo, git, branch, record, workspace)?;
}
if let Err(err) = fast_forward(repo, git, &holder, branch, &branch_ref, workspace) {
    if let Some(record) = &record {
        // put the record back by CAS; ignore a refusal (another writer moved it)
        let _ = repo.update_ref_logged(git, &record_ref(branch), record, Some(workspace), RECORD_MOVE_REASON);
    }
    return Err(err.into());
}
```
`new.rs:existing` needs the same reordering: move the record when `fork == tip` before calling `fast_forward`, and restore it on `NotFastForwarded` or an error. Add a contract test that pre-moves the record (simulating a CAS race) and asserts the exit and the state afterwards.

## Info

### IN-01: Four copies of the run/report/exit code path in the CLI (carried forward, still holds)

**File:** `src/cli/mod.rs:395-621`
**Issue:** Unchanged: `run_new`/`run_update`/`run_land`/`run_rm` and the four `*_here` helpers are still near-identical.
**Fix:** One generic `run_lifecycle<R>` as described in the first review.

### IN-02: A not-landed verdict with no fork gives an empty path list and a `wsx sync` fix that cannot help (carried forward, still holds)

**File:** `src/worktree/landed.rs:80-85`, `src/worktree/report.rs:995-1009`
**Issue:** Unchanged. If WR-06's reordering is adopted, a record ahead of the tip reaches this path more often, so it would want its own refusal text there too.
**Fix:** As before: give this case its own refusal text, or list the branch's commits as discarded.

### IN-03: The `checked_out_elsewhere` message claims a check the code does not make (carried forward, still holds)

**File:** `src/worktree/report.rs:899-904` vs `src/worktree/rm.rs:303-309`
**Issue:** Unchanged. `holder_refusal` does not compare the holder's path with `worktree_path(...)`.
**Fix:** As before.

### IN-04: Refusal fix text differs from the docs and from the other commands (carried forward, still holds)

**File:** `src/worktree/report.rs:94-100`, `src/worktree/report.rs:964-971`
**Issue:** The `stale_record` fix command is still pushed without the leading `\t`, and the `unrecorded` text still does not mention `--force`.
**Fix:** As before.

### IN-05: The started-branch record controls assert `contains`, so they pass while `rm` also names a workspace file as the branch's own (new)

**File:** `tests/harness/contract.rs` (`assert_rm_refuses_its_own_unlanded_file`, used by `new_rerun_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand` and `update_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand`)
**Issue:** The helper checks only that `paths` contains `src/n.txt`. In this history, `landed::check` also lists `src/x.txt` (WR-03, path 2), which is the misattribution WR-03 describes. The tests correctly pin that the record is kept, but they cannot catch the residual, and a reader would take them as proof that the refusal is accurate.
**Fix:** Assert the exact list. Either `assert_eq!(paths, &[json!("src/n.txt")])` with a reference to WR-03 or its issue, marked as the known residual, or assert `!paths.contains(&json!(WORKSPACE_FILE))` once WR-03 is fixed.

---

_Reviewed: 2026-12-09_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
