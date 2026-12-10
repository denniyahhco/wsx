---
phase: 08-worktree-lifecycle
plan: 23
subsystem: sync
tags: [wsx-update, wsx-land, wsx-new, merge-step, concurrency, gap-closure]
status: complete
requires: ["08-22"]
provides:
  - "sync::checked_out_at and MergeStep::NotCheckedOut: the merge step re-reads the holder's branch just before merge_in and refuses not_checked_out with nothing merged (#64, D-33 option a)"
  - "sync::still_checked_out: after the merge child and after update's and new's fast-forward children, another branch checked out is merge_unverified naming it, nothing undone (#64)"
affects: [wsx update, wsx land, wsx sync, wsx new re-run]
tech-stack:
  added: []
  patterns: ["Re-read the worktree's branch around a git child that acts on HEAD"]
key-files:
  created: []
  modified: [src/sync/mod.rs, src/worktree/update.rs, src/worktree/land.rs, src/worktree/new.rs, tests/harness/contract.rs, docs/sync.md, docs/worktree.md]
decisions:
  - "The check after the child is one shared function, sync::still_checked_out, used by merge() and both fast_forward functions"
metrics:
  duration: 14m
  completed: 2026-12-10
actuals:
  tokens: 7200
  tasks: 3
  commits: 5
plan_head_before: 5585a9ffa83a0a53eff037f245cef3333e501d5f
plan_head_after: 9e610725e5602452c546aeb11bf9b5c336502d41
---

# Phase 8 Plan 23: worktree switched around a merge Summary

A worktree switched to another branch after wsx proved it holds the branch now gets no merge (update, land and sync refuse `not_checked_out`), and a merge, conflict or fast-forward git ran on another branch is reported as `merge_unverified` naming that branch. Closes #64 on merge (commit 7c24e0b, `Fixes #64.`).

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit 5585a9ffa83a0a53eff037f245cef3333e501d5f.

D-33 (08-CONTEXT.md, read before any change): "(Owner, 2026-12-10, GitHub issue 64.) Option (a): the merge step used by `wsx update` and `wsx land` re-reads the holder worktree's branch just before and just after the merge. A switch before the merge refuses (not_checked_out) with nothing merged; a merge, conflict or fast-forward that ran on another branch is reported as merge_unverified naming that branch, nothing undone. D-11 is unchanged; the residue is a switch inside git's own start-up, which is reported, not prevented."

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 | f176ac3 | test(08-23): reproduce a switch between holder check and merge |
| 1 | a2495c6 | fix(08-23): refuse a merge in a worktree that left the branch (`Refs #64.`) |
| 2 | dff470d | test(08-23): pin merges and fast-forwards git ran on another branch |
| 2 | 7c24e0b | fix(08-23): name the branch a merge or fast-forward ran on (`Fixes #64.`) |
| 3 | 9e61072 | docs(08-23): document a worktree switched around a merge |

## TDD Gate Compliance

Bases at 5585a9f: `contract::update_` 14 passed, `sync::tests::` 111 passed, `contract::new_` 30 passed.

Task 1 (tracer):
- RED contract::update_merges_nothing_into_a_branch_switched_to_before_its_merge: nextest exit 100 on other's tip (other moved; wsx update exit 6, kind merge_unverified, "refs/heads/feature/x is still at ..."), as predicted. target/gsd/08-23-red-64-switch.json gives RED_EVIDENCE_OK.
- Control contract::update_merges_through_a_pass_through_git: passed before (exit 0) and after the fix.
- GREEN: subject passes (exit 1, not_checked_out, feature/x and other unchanged); update sweep 16 = 14 + 2; sync sweep 111 = base; land sweep 11 passed.
- Tracer gate (interactive, end-of-phase, automated verify): re-ran verify, passed, expanded.
- Mutation: removed the check before merge_in; the subject exited 100 on other's tip; restored, `git diff --quiet HEAD -- src` exit 0.

Task 2:
- RED sync::tests::merge_names_the_branch_it_found_checked_out_after_the_merge: exit 100, problem "refs/heads/workspace/dev is still at 1cba77a..." without refs/heads/other. target/gsd/08-23-red-64-after.json gives RED_EVIDENCE_OK.
- RED sync::tests::merge_stopped_on_another_branch_is_unverified_and_left_in_place: exit 100, `merge: Ok(Conflict { paths: [a.txt], aborted: false })`.
- RED contract::update_names_the_branch_it_found_after_its_fast_forward: exit 100, kind git_failed ("git merge --ff-only --no-edit <tip> exited 0").
- RED contract::new_rerun_names_the_branch_it_found_after_its_fast_forward: exit 100, kind git_failed.
- GREEN: all four pass; controls update_fast_forwards_a_branch_without_own_commits and new_rerun_fast_forwards_a_branch_without_own_commits pass. Sweeps: sync 113 = 111 + 2, update 17 = 14 + 3, new 31 = 30 + 1. Count-check negative control: the same script asked for 111 + 1 and exited 1.
- Mutation (a): removed the check after merge_in; merge_names_the_branch_it_found_checked_out_after_the_merge exited 100 ("refs/heads/workspace/dev is still at ..."); restored, diff clean.
- Mutation (b): removed the check in update's fast_forward; update_names_the_branch_it_found_after_its_fast_forward exited 100 (kind git_failed); restored, diff clean.

## Gates

- `scripts/check.sh all`: exit 0, `1520 tests run: 1520 passed, 41 skipped`, last line `==> check.sh: all OK` (target/gsd/08-23-all.log).
- `mac-run scripts/check-in-container.sh all`: exit 0, `1520 tests run: 1520 passed, 41 skipped`, last line `==> check.sh: all OK` (target/gsd/08-23-container.log). Both ran at 9e61072 with src, tests and docs clean.

## Deviations from Plan

**1. [Rule 2 - Wording] The "wsx undid nothing" part of the merge_unverified text comes from the error's Display**
- **Found during:** Task 2
- **Issue:** The plan's problem text was to say which ref, that git may have merged there, and that wsx undid nothing; MergeUnverified's Display already appends "so wsx wrote no sync record and undid nothing", so repeating it in the problem would print it twice.
- **Fix:** The problem says "the worktree had <ref> checked out when git finished, not <branch>, so git may have merged there" (none found: "no branch (a detached HEAD, or no worktree there)"); the Display supplies "undid nothing".
- **Files modified:** src/sync/mod.rs
- **Commit:** 7c24e0b

## Threat Flags

None: no new surface. T-08-65 and T-08-66 stay accepted residue of D-33 option (a), documented in docs/worktree.md.

## Self-Check: PASSED
