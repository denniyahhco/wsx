---
phase: 08-worktree-lifecycle
plan: 06
subsystem: worktree
tags: [rust, git, worktree, wsx-new, re-run, attach, fast-forward, conf-06, d-10, d-28]
status: complete

requires:
  - phase: 08-worktree-lifecycle
    provides: "08-04: wsx new create path and the v1 new schema (attached, existing, branch_state); 08-05: new past a failed fetch"
provides:
  - "wsx new re-run: outcome existing with branch_state up_to_date | fast_forwarded | started | not_fast_forwarded"
  - "wsx new attach: an existing branch held by no worktree gets one (outcome attached)"
  - "record-when-missing for existing and attached branches at git merge-base(branch tip, workspace tip), read before any move"
  - "Repo::fast_forward_in, Repo::git_merge_base (src/git/merge.rs); worktree_add attach form (start: None)"
  - "sync::sole_holder_of (pub(crate)) with the stale-worktree and checked-out-twice errors"
  - "run_new refuses a non-branch-name operand as a usage error (exit 2) before any repository read"
  - "worktree::rerun_with_own_commits runs its Rust side"
affects: [08-07, 08-11 wsx rm]

actuals:
  tokens: 11700
  tasks: 3
  commits: 6
plan_head_before: d11974e2119b6358ed8ed3380b17a01369b8aa6e
plan_head_after: a5b528103889c335d55fc454b4c7708d705ca5c3

tech-stack:
  added: []
  patterns:
    - "A checked-out branch moves only through git merge --ff-only in its own worktree, never update-ref"
    - "A CLI test that could reach discovery runs in an empty scratch directory under GIT_CEILING_DIRECTORIES"

key-files:
  created: []
  modified:
    - src/worktree/new.rs
    - src/worktree/report.rs
    - src/git/merge.rs
    - src/git/worktrees.rs
    - src/sync/mod.rs
    - src/cli/mod.rs
    - tests/harness/contract.rs
    - tests/harness/worktree.rs
    - tests/cli.rs

key-decisions:
  - "08-06: a re-run whose holder is rebasing the branch reports not_fast_forwarded without running git merge (it would move the detached HEAD, not the branch)"
  - "08-06: an existing or attached branch sharing no commit with the workspace tip is an error (git_empty_output, exit 6) before anything moves, since the v1 schema requires a record id for both outcomes"
  - "08-06: the holder lookup is sync::sole_holder_of, extracted from holder_checks so new and sync share the stale and checked-out-twice errors; holder_of stays private and unchanged"

metrics:
  duration: "~25 min"
  completed: 2026-12-08
---

# Phase 8 Plan 06: wsx new re-run, attach and branch-name validation Summary

Re-running `wsx new` reports the existing worktree and fast-forwards the branch only by `git merge --ff-only` in its own worktree when it has no commits of its own; an existing branch without a worktree is attached; either gets its record at the merge base when it has none; and an operand git refuses as a branch name is a usage error before any repository read.

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08`, branch `feature/phase-08` (recorded before the first commit).

## Tasks

| Task | Name | RED commit | GREEN commit |
|------|------|------------|--------------|
| 1 (tracer) | Re-run reports the worktree, fast-forwards only an unstarted branch | 99afad7 | c833cbd |
| 2 | Attach an existing branch, record what has no record, re-run scenario | 6fde4f3 | bc9a580 |
| 3 | Branch names validated and used byte for byte | 1127c03 | a5b5281 |

Task 1's RED was the uncommitted diff a previous, interrupted executor left in `tests/harness/contract.rs`; it matched the RED spec (the four tests, `all_refs`, `new_object`, `feature_checkout`, `advance_develop_changing_a`) and was committed as it stood.

## TDD Gate Compliance

- RED 1: `contract::new_rerun_reports_the_existing_worktree` failed exit 100 on the exit-code assertion, left `Some(1)` (worktree_path_exists). `target/gsd/08-06-red-evidence.json`: RED_EVIDENCE_OK. The other three Task 1 tests also failed on `Some(1)` before GREEN.
- RED 2: `contract::new_attaches_an_existing_branch_without_a_worktree` failed exit 100, left `Some(6)` (`git worktree add -b` refused: a branch named 'feature/y' already exists). `target/gsd/08-06-red-evidence-2.json`: RED_EVIDENCE_OK. `contract::new_attaches_the_branch_not_a_same_named_tag` failed the same way.
- RED 3: `new_with_at_minus_one_exits_with_usage` failed exit 100, left `Some(3)` (not_a_repo, see deviation 4), right `Some(2)`. `target/gsd/08-06-red-evidence-3.json`: RED_EVIDENCE_OK. The empty, HEAD and `-x` tests failed the same way.
- Tracer gate (auto mode): Task 1's verify re-ran green (all five named tests exit 0) before Task 2 started.
- Final gate: `scripts/check.sh all` exit 0, last log line `==> check.sh: all OK`, 1389 tests passed, 42 skipped (`target/gsd/08-06-all.log`).

## Discrimination records (tests that pass at RED)

- `contract::new_records_an_existing_unrecorded_worktree` passed at Task 2's RED because Task 1's GREEN already writes the record for an existing branch. Mutation `record_target.filter(|_| false)` in `existing`: exit 100 (record `null`); restored: `git diff --quiet src/worktree` held.
- `contract::new_keeps_a_non_utf8_branch_name_byte_for_byte`: mutation joining the branch through `String::from_utf8_lossy` in `worktree_path`: exit 100 (`.../feature/� is not a directory`); restored exit 0, `git diff --quiet src/worktree` held.
- `contract::new_from_a_linked_worktree_uses_the_main_root`: mutation using the current worktree's root instead of `main_worktree`: exit 100 (worktree `.../feature/x/.worktrees/feature/y`); restored exit 0, `git diff --quiet src/worktree` held.
- `new_with_no_sync_twice_exits_with_usage` and `new_without_a_branch_exits_with_usage` pin parse-time refusals that already existed; they passed at RED by design.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical functionality] Holder lookup with the stale and checked-out-twice errors**
- **Found during:** Task 1
- **Issue:** The plan named `sync::holder_of` and said its stale-worktree and checked-out-twice errors stand, but those errors live in `holder_checks`, not `holder_of`; `holder_of` returns the first match without checks.
- **Fix:** Extracted the holder collection and both errors from `holder_checks` into `pub(crate) fn sole_holder_of`; `holder_checks` and `wsx new` both call it. `holder_of` (used by `move_local`) is unchanged.
- **Files:** src/sync/mod.rs. **Commit:** c833cbd

**2. [Rule 2] No fast-forward in a worktree rebasing the branch**
- **Found during:** Task 1
- **Issue:** A holder found through `is_rebasing` has a detached HEAD; `git merge --ff-only` there would move the rebase's HEAD, not the branch.
- **Fix:** That case reports `not_fast_forwarded` with the reason "a rebase of it is in progress there" and runs no merge.
- **Files:** src/worktree/new.rs. **Commit:** c833cbd

**3. [Rule 2] No merge base is an error, not a null record**
- **Found during:** Task 1
- **Issue:** `git_merge_base` returns `None` for unrelated histories, but the v1 schema requires a record id for `existing` and `attached`.
- **Fix:** That case is `git::Error::GitEmptyOutput` (exit 6) before anything moves. No test pins it.
- **Files:** src/worktree/new.rs. **Commit:** c833cbd

**4. [Rule 1 - Bug in the test plan] The CLI usage tests run outside any repository**
- **Found during:** Task 3
- **Issue:** `tests/cli.rs` runs wsx in the test's cwd, the wsx checkout itself. Before validation existed, the RED runs of `wsx new HEAD` and similar would have reached discovery, sync and `git worktree add` in the real checkout.
- **Fix:** `run_wsx_outside_a_repo` runs each test in an empty `tempfile::TempDir` under `CARGO_TARGET_TMPDIR`, with `GIT_CEILING_DIRECTORIES` at its parent and the `GIT_*` location variables removed on the child. Because of that, RED's exit was 3 (not_a_repo), not the 6 or 0 the plan guessed. The plan accepts any exit other than 2.
- **Files:** tests/cli.rs. **Commit:** 1127c03

**5. [Plan wording] Record expectation in rerun_with_own_commits**
- The plan says both cases expect the record "at the branch's pre-run tip". For the subject, the pre-run tip is its own commit `feat(1): work`. The merge-base rule the plan also states gives the pre-sync workspace tip. Both cases therefore expect `refs/wsx/new/feature/phase-1` equal to `refs/remotes/origin/workspace/dev`, the pre-sync workspace tip, and both sides pass.

## Known Stubs

None.

## Threat Flags

None. T-08-13 is mitigated by `contract::new_rerun_reports_a_refused_fast_forward`, which asserts the tip and the uncommitted edit are unchanged. T-08-14 is mitigated by `contract::new_attaches_the_branch_not_a_same_named_tag`, which asserts HEAD is `refs/heads/feature/z` at the branch's commit. No dependency changed.

## Self-Check: PASSED

- Files: every key-files entry exists (checked with `git diff --stat d11974e..HEAD`).
- Commits: 99afad7, c833cbd, 6fde4f3, bc9a580, 1127c03, a5b5281 are on HEAD (`git rev-list --count d11974e..HEAD` = 6).
