---
phase: 07-workspace-sync
plan: 07
subsystem: sync
tags: [sync, merge, untracked-overwrite, hooks, signing, timeout, tracer, tdd]
status: complete

requires: ["07-06"]
provides:
  - "Repo::untracked_overwrites (merge-tree --write-tree, plumbing diff-tree -r --name-only -z --no-renames --ignore-submodules=none, ls-files --others --exclude-standard -z, collisions both ways)"
  - "sync::Refusal::UntrackedWouldBeOverwritten { paths, stderr }, kind untracked_would_be_overwritten, exit 1"
  - "sync::Refusal::MergeNotCommitted { aborted, stderr }, kind merge_not_committed, exit 1; JSON aborted true/false, paths []"
  - "git::Error::MergeTimedOut { worktree, after, unmoved }, kind merge_timed_out, class git_failed (exit 6)"
  - "sync merge_error (private): GitTimedOut to MergeTimedOut, unmoved only on a re-read of the exact workspace ref at the previous tip"
  - "Harness: untracked_in_the_way, ignored_in_the_way, hook_refuses_merge (pub); scenario untracked_would_be_overwritten (Class::Fixed, recorded oracle exit 2) with its Clean control; contract cases untracked_in_the_way and not_committed"
affects: [07-09, 07-11]

estimate:
  tokens: 73000
  tasks: 2
actuals:
  tokens: 16581
  tasks: 2
  commits: 4
plan_head_before: aabf4edbb108c9a486d7ceab9c9cf44c3a15fb12
plan_head_after: c7c9a0b06e7c6e63d5bb99f4ebe775430d1f56e4

tech-stack:
  added: []
  patterns:
    - "A non-zero sync merge is classified in order: someone else's operation, this run's merge with unmerged paths (conflict), this run's merge with nothing unmerged (not committed), exit 2 with no operation and the branch unmoved (untracked overwrite), else git_failed"
    - "git's stderr in a refusal is printed after a `git said:` line, each line indented two spaces, and omitted when empty"
    - "Recovery advice that resets is printed only when a re-read proves the state it would undo"

key-files:
  created: []
  modified:
    - src/git/merge.rs
    - src/git/mod.rs
    - src/exit.rs
    - docs/exit-codes.md
    - src/sync/mod.rs
    - src/sync/report.rs
    - tests/harness/sync.rs
    - tests/harness/contract.rs

key-decisions:
  - "The local fast-forward line is printed for every refusal of a merge sync tried (conflict, untracked overwrite, not committed), since none of those proses has a closing clause naming it"
  - "MergeNotCommitted aborted with a worktree path shell_path cannot render ends 'then run wsx sync in that worktree.' with fix null, as 07-06's conflict prose does"
  - "The merge_timed_out Kinds row landed in the RED commit with the variant, as docs/exit-codes.md requires"

requirements-completed: []

coverage:
    human_judgment: false

duration: 21min
completed: 2026-12-06
---

# Phase 7 Plan 07: Merge failures without a conflict Summary

An untracked file in the sync merge's way is now refused with exit 1, naming the files and quoting git, and the file is left alone. A merge a hook or a failing signer stopped before its commit is aborted and checked when wsx runs from another worktree, and left for the user in the workspace worktree. A merge stopped at its 600 s limit names `git -C <worktree> reset --merge` only when the workspace branch is proven unmoved; otherwise it names `git log` and asks for another sync. wsx itself never resets.

## Accomplishments

- **Task 1 (tracer):** `Repo::untracked_overwrites` diffs the 3-way `merge-tree --write-tree` result against the workspace tip with plumbing `diff-tree`, and counts file-versus-directory collisions in both directions. `failed_merge` reads that list only on git merge's exit 2, with no operation in progress and the workspace branch still at the previous tip. A non-empty list becomes `UntrackedWouldBeOverwritten`. Any other failure, `merge.verifySignatures` at exit 128 included, stays `git_failed`.
- **Task 2:** this run's merge with nothing unmerged is `MergeNotCommitted`. It goes through 07-06's ownership rule and `abort_and_verify`, so it is aborted from a sibling and left in place at home. `merge_error` maps `GitTimedOut` from `merge_in` to `MergeTimedOut`. `unmoved` comes from a `list_refs` re-read of the exact workspace ref.
- The tracer gate re-ran Task 1's whole verify list after GREEN, and every test passed.

## TDD Evidence

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::untracked_would_be_overwritten::rust)'` exited 100. `gsd_run check tdd-red-evidence target/gsd/07-07-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Semantic assessment: the exit code was expected 1 and got 6 (git_failed), and stderr lacked the would-overwrite report. Refs and files matched, so the run reached the merge and only its classification was missing.
- **The submodule test failed at RED:** `untracked_overwrites_lists_a_file_where_the_merge_adds_a_submodule` failed with `left: []`, because the stub lists nothing. Its control passed at RED and GREEN: under `diff.ignoreSubmodules=all`, porcelain `git diff --name-only <ours> <merged tree>` printed nothing (`b""`) for the added gitlink at `sub`.
- Also failing at RED, as intended: the other three listing tests, both sync tests, both report tests and both contract tests. Passing at RED, as expected: `skips_an_ignored_file` and `ignores_a_path_the_merge_keeps_deleted`, both of which expect an empty list. In `merge_refused_for_another_reason_is_not_an_untracked_refusal`, the `merge.verifySignatures` half already passed at RED (`GitFailed`, status 128). Only its control half failed.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=sync::tests::hook_refused_merge_is_aborted_in_sibling)'` exited 100, and `target/gsd/07-07-red-evidence-2.json` printed `RED_EVIDENCE_OK`. Semantic assessment: `sync::run` returned `Err(GitFailed)` for git merge's exit 1 (`refused by hook`, `Not committing merge`). The panic came at the run's unwrap, so the checks that follow it did not run. With no abort path at RED, work was left mid-merge.
- `merge_timeout_after_the_branch_moved_names_no_reset` failed at RED with `not MergeTimedOut: GitTimedOut { argv: ["merge"], after: 600s }`, as planned. `merge_timeout_becomes_merge_timed_out` failed the same way.
- Passing at RED by construction: the plan puts the Display forms, the prose and the exit row in the RED commit, so both `git::tests::merge_timed_out_*`, both `not_committed_*` report tests and the exit tests passed there.

## Oracle observation

`sync::untracked_would_be_overwritten::oracle` passed against the recorded side in one observed run: exit 2, `develop` and `origin/develop` at `feat: add b`, files unchanged, and stderr containing `untracked working tree files would be overwritten by merge`. This matches the plan.

## Task Commits

1. **Task 1 RED:** `18a1bb2` test(07-07): pin git's untracked-overwrite refusal as a sync refusal
2. **Task 1 GREEN:** `90eb341` feat(07-07): report an untracked file the sync merge would overwrite
3. **Task 2 RED:** `c3db123` test(07-07): pin the hook-refused and timed-out merge
4. **Task 2 GREEN:** `c7c9a0b` feat(07-07): abort a hook-refused merge, name reset --merge on timeout

Gate: `scripts/check.sh all` exited 0 after Task 1 GREEN and again after Task 2's code was final. The last line of `target/gsd/07-07-all.log` is `==> check.sh: all OK`. Task 2's verify loop passed all 13 named tests.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] RED stubs carried a temporary dead_code expectation**
- **Found during:** both RED commits
- **Issue:** `untracked_overwrites`, `UntrackedWouldBeOverwritten`, `MergeNotCommitted` and `MergeTimedOut` are unused in the binary at RED, so clippy `-D warnings` refuses them, and the RED commits are gated on clippy.
- **Fix:** `#[cfg_attr(not(test), expect(dead_code, reason = "RED: wired by the GREEN commit"))]` on each. Both GREEN commits removed them, and `rg 'RED: wired' src` is empty.
- **Commits:** 18a1bb2, 90eb341, c3db123, c7c9a0b

**2. [Rule 3 - Convention] the merge_timed_out Kinds row is in the RED commit**
- docs/exit-codes.md says "A new error kind gets its row here in the same commit as the variant that introduces it". The plan put the variant in RED and the row in GREEN, so the row moved to RED with the variant.

**3. [Rule 2 - Correctness] the fast-forward line on every refused merge**
- `local_line` printed for `MergeConflict` only (07-06). The untracked and not-committed proses have no closing clause naming develop's fast-forward either, so `local_line` now prints for both. The report tests assert it as the first diagnostic.

**4. [Acceptance] the test's 2-tree control uses `git diff`**
- `rg -c '"diff-tree"' src/git/merge.rs` must print 1. The negative control in `untracked_overwrites_ignores_a_path_the_merge_keeps_deleted` had used `diff-tree` too, so it now runs `git diff --name-only <ours> <theirs>`, which prints `p.txt\nq.txt\n` there. The GREEN commit was amended for this before anything was pushed. Afterwards that test and clippy passed, and the later full gate passed.

**5. [CLAUDE.md] Task 2 GREEN subject shortened**
- The planned subject is 93 characters, and the operator's rule caps subjects at 72. It became `feat(07-07): abort a hook-refused merge, name reset --merge on timeout`.

**6. [Wording] the conflict and not-committed branches share one ownership block**
- In `failed_merge`, the own-merge block now decides `aborted` once, then returns `MergeConflict` when paths are unmerged and `MergeNotCommitted` when none are. Ordering and behaviour are as the contract states.

## Threat Flags

None. The new surfaces are git children that only read (`merge-tree --write-tree` writes objects only, `diff-tree`, `ls-files`) and the reuse of `abort_and_verify`. They fall under T-07-19, T-07-21, T-07-22, T-07-35 and T-07-44, and each is mitigated by the tests named in the plan. The prohibition holds: there is no `reset` argv in `src/` outside one pre-existing test fixture, and `merge_timeout_after_the_branch_moved_names_no_reset` asserts that the moved-branch text does not contain `reset --merge`.

## Self-Check: PASSED
