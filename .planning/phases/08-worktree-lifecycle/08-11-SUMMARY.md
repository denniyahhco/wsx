---
phase: 08-worktree-lifecycle
plan: 11
subsystem: worktree
tags: [rm, force, landed, worktree, docs, tdd]
status: complete
requires: ["08-10"]
provides:
  - "worktree::rm Outcome::RecordRemoved; Refusal::{NoSuchBranch, ProtectedBranch, CheckedOutElsewhere, LockedWorktree, DirtyWorktree}; --force with Report.discarded (paths, commits, commit_lines)"
  - "landed::Verdict::NotLanded gains commits (the own commits not on the integration ref, rev-list order)"
  - "Repo::untracked_paths (src/git/worktrees.rs); Repo::commits_not_on and Repo::commit_lines (src/git/patches.rs); Repo::worktree_remove takes a discard flag for --force"
  - "worktree::rm_after_squash_merge Rust side enabled, its fixture writing refs/wsx/new/feature/topic, with an unrecorded counterpart"
  - "docs/worktree.md for new, update, land and rm; docs/json/README.md and docs/exit-codes.md point at it"
affects: []
tech-stack:
  added: []
  patterns:
    - "rm's dirty check = tracked changes + operation in progress + untracked files (ls-files --others --exclude-standard), paths sorted by bytes, deduplicated"
    - "git worktree remove gets --force only when the user gave --force and the worktree was dirty; never -f -f"
key-files:
  created:
    - docs/worktree.md
  modified:
    - src/worktree/rm.rs
    - src/worktree/report.rs
    - src/worktree/landed.rs
    - src/git/worktrees.rs
    - src/git/patches.rs
    - src/git/merge.rs
    - src/sync/mod.rs
    - tests/harness/contract.rs
    - tests/harness/worktree.rs
    - docs/json/README.md
    - docs/exit-codes.md
decisions:
  - "rm's holders include a detached worktree rebasing the branch (sync::is_rebasing, now pub(crate)), so a branch mid-rebase elsewhere counts as held"
  - "rm's dirty_worktree is one refusal variant carrying the paths and the operation in progress, if any; no printed fix (the way past is prose: commit, stash or remove, or --force)"
  - "checked_out_elsewhere prints the holders and prose, no command; the --force discard heading is 'wsx rm: --force discarded this work of <branch>:' with one '  <path>' line per path and '  commit <abbrev> <subject>' per commit, on stderr before the verdict"
  - "docs/worktree.md says records change nothing when wsx.sourceBranch is set (model::resolve lists no record then), for every command including the guard, rather than the plan's 'the guard reads only wsx.sourceBranch': the guard calls model::resolve like the others"
metrics:
  duration: "about 18 min"
  completed: 2026-12-08
estimate:
  tokens: 60000
  tasks: 3
actuals:
  tokens: 17927
  tasks: 3
  commits: 6
plan_head_before: 63054826c520fb571de83fa8386447d9cc657a33
plan_head_after: ab990e6aa4532cc7547b421477d99e9980a256ea
---

# Phase 8 Plan 11: wsx rm refusals, --force and the lifecycle docs Summary

wsx rm now refuses every worktree state that holds work or that it must never remove (dirty including untracked files, locked, checked out in the main worktree or twice, protected), cleans up a stale record (record_removed), and under --force removes a dirty, unmerged, unlanded or unrecorded branch while listing exactly the paths and commits it discards; the recorded rm-after-squash-merge scenario runs on the Rust side, and docs/worktree.md documents new, update, land and rm.

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08` on `feature/phase-08` (recorded before the first commit).

## Tasks

| Task | Name | Commits |
|------|------|---------|
| 1 (tracer, tdd) | wsx rm refuses work-holding states; stale record | 85f644e (RED), e7c7490 (GREEN) |
| 2 (tdd) | --force removes and lists its discards | ef15767 (RED), 2bcd699 (GREEN) |
| 3 | rm_after_squash_merge Rust side, docs, gates | b44f536 (test), ab990e6 (docs) |

## TDD Gate Compliance

- Task 1 RED: `contract::rm_refuses_untracked_files` exit 100 on the exit-code assertion, left Some(6), right Some(1): git worktree remove refused on its own ("contains modified or untracked files"). `target/gsd/08-11-red-evidence.json`: RED_EVIDENCE_OK. Other subjects' RED: rm_refuses_a_dirty_worktree 100 (6 vs 1), rm_refuses_a_locked_worktree_even_with_force 100 (6 vs 1), rm_refuses_a_branch_checked_out_in_the_main_worktree 100 (6 vs 1), rm_refuses_the_workspace_branch_even_with_force 100 (kind "unrecorded" vs "protected_branch"), rm_removes_a_stale_record 100 (6 vs 0), rm_of_an_unknown_branch_refuses 100 (6 vs 1), every_command_output_matches_its_schema 100 (rm record_removed: 6 vs 0).
- Task 1 tracer gate: auto mode; the eight Task 1 tests re-run after GREEN, all exit 0, before Task 2 began.
- Task 2 RED: `contract::rm_force_lists_discarded_paths_in_byte_order` exit 100, left Some(1), right Some(0): the dirty_worktree refusal ignoring --force. `target/gsd/08-11-red-evidence-2.json`: RED_EVIDENCE_OK. Others: rm_force_lists_discarded_commits_newest_first, rm_force_removes_an_unlanded_branch, rm_force_removes_an_unrecorded_branch, rm_force_lists_only_the_branchs_own_unlanded_paths each 100 (1 vs 0). rm_force_on_a_landed_branch_discards_nothing exited 0 at RED: 08-10 already ignored --force on a clean landed branch and printed empty discards, so it is a guard against GREEN adding a discard line, not a RED subject.
- GREEN gates: every named test of each task's verify block, one per command, exit 0.

## Verification

- Mutation (Task 3): with rm's record delete removed in the working tree only, `worktree::rm_after_squash_merge::rust` exited 100, its got-refs list ending `refs/wsx/new/feature/topic`; restored (`git diff --quiet src/worktree/rm.rs` true), it exited 0.
- `scripts/check.sh all`: exit 0, last line `==> check.sh: all OK`, 1450 tests passed, 41 skipped (`target/gsd/08-11-all.log`).
- `scripts/check-in-container.sh all`: exit 0, last line `==> check.sh: all OK`, image `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie` (`target/gsd/08-11-container.log`). Run through `mac-run`, as the host hook requires for heavy Rust runs; the tree it ran held the docs uncommitted, identical to the docs commit.
- Docs check: 7 schema rows in docs/json/README.md (already 7 at the plan's HEAD: 08-10 had added the rows the plan expected to add), exit-codes.md points at worktree.md, and every refusal kind of the four schemas appears in docs/worktree.md as a code span (a made-up kind checked the same way is reported missing).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Correctness] rm counts a detached worktree rebasing the branch as a holder**
- **Found during:** Task 1
- **Issue:** holders by branch name alone would miss a branch being rebased in a detached worktree, letting rm delete a branch mid-rebase.
- **Fix:** rm's holders use `sync::is_rebasing` as `sync::sole_holder_of` does; made it `pub(crate)`.
- **Files modified:** src/sync/mod.rs, src/worktree/rm.rs
- **Commit:** e7c7490

**2. [Rule 2 - Coverage] the schema check covers record_removed**
- **Found during:** Task 1
- **Fix:** `rm_cases` gains a record_removed case, so `contract::every_command_output_matches_its_schema` validates that outcome.
- **Commit:** 85f644e

**3. [Rule 1 - Accuracy] the record section of docs/worktree.md**
- **Found during:** Task 3
- **Issue:** the plan's wording "the guard, which reads only wsx.sourceBranch, is unaffected" does not match the code: the guard calls `model::resolve` like check and sync.
- **Fix:** the doc states what model::resolve does: with wsx.sourceBranch unset every inferring command skips recorded branches; with it set no record is read, for every command including the guard.
- **Commit:** ab990e6

Otherwise the plan executed as written. docs/json/README.md already had the four rows (08-10), so Task 3 step 4 only added the pointer sentence.

## Known Stubs

None. The two 08-10 WINDOWS entries this plan resolves (5: discarded always empty and --force not acted on; 6: a missing branch was git show-ref's error) are marked fixed in `.planning/WINDOWS.md`.

## Threat Flags

None beyond the plan's register: T-08-24 (contract::rm_refuses_untracked_files), T-08-25 (contract::rm_force_lists_only_the_branchs_own_unlanded_paths and the byte/newest-first order tests), T-08-26 (locked and protected tests run with --force); no dependency change (T-08-SC).

## Self-Check: PASSED

- docs/worktree.md, src/worktree/rm.rs, .planning/phases/08-worktree-lifecycle/08-11-SUMMARY.md exist.
- Commits 85f644e, e7c7490, ef15767, 2bcd699, b44f536, ab990e6 are ancestors of HEAD.
