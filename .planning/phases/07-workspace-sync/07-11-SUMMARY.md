---
phase: 07-workspace-sync
plan: 11
subsystem: sync
tags: [sync, toctou, holder-checks, verified-merge, d-10, tracer, tdd]
status: complete

requires: ["07-08"]
provides:
  - "sync holder_checks (private): holder lookup, stale, in-progress and dirty checks, run at step 2, after the fetch (step 4) and after the local fast-forward (step 6)"
  - "Step 5 reads its own worktree list after 07-04's record probe; step 6 reads the fresh workspace tip; step 7b reads the holder's HEAD as the last child before merge_in"
  - "Repo::head_branch (git symbolic-ref -q HEAD in a worktree), Repo::commit_parents (git rev-list --parents -n 1)"
  - "sync verified_merge (private): the record is written only when the workspace branch holds a commit whose parents are exactly [fresh tip, integration tip]"
  - "git::Error::MergeUnverified { worktree, problem }, kind merge_unverified, class git_failed (exit 6); docs/exit-codes.md row"
  - "sync::tests helpers during_fetch (upload-pack wrapper, exports N) and on_ref_transaction (reference-transaction hook)"
affects: [07-09, 07-10, 07-12]

estimate:
  tokens: 86000
  tasks: 3
actuals:
  tokens: 12950
  tasks: 3
  commits: 6
plan_head_before: 44f1d7b5416b4a80251c1c286e4967382fc5081a
plan_head_after: f3ffbea235f90effec0815461f0f35c39639396d

tech-stack:
  added: []
  patterns:
    - "Every judgement sync acts on is read again after the step that can take long (the fetch) or that moves a ref (the fast-forward); the last read before merge_in is the holder's HEAD"
    - "Report.previous_tip is the workspace tip the merge is judged on (fresh_tip) from step 7 on; earlier Reports carry the model's"

key-files:
  created: []
  modified:
    - src/sync/mod.rs
    - src/git/worktrees.rs
    - src/git/merge.rs
    - src/git/mod.rs
    - src/exit.rs
    - docs/exit-codes.md

key-decisions:
  - "holder_checks returns Result<Result<PathBuf, Refused>, git::Error> where Refused carries the refusal and the worktree it names, not a bare Refusal: the dirty and in-progress Reports name the holder's path, as they did since 07-05"
  - "Step 7b runs in run, after step 7's ancestry read and before merge(); merge() itself runs no child before merge_in, and 07-06's pending_operation read inside merge() is gone (step 6's holder_checks is that read)"
  - "verified_merge prints 'none' for a parentless commit rather than an empty list"

requirements-completed: []

duration: 18min
completed: 2026-12-06
---

# Phase 7 Plan 11: Sync judges the repository after its fetch and verifies its merge Summary

Sync now re-reads the workspace worktree's list, holder checks and tip after the fetch and again after the local fast-forward, reads the holder's HEAD as the last child before `git merge`, and writes the record only after verifying the workspace branch holds wsx's two-parent merge (`merge_unverified`, exit 6, otherwise).

## Performance

- **Duration:** about 18 min
- **Tasks:** 3 (each RED then GREEN)
- **Files modified:** 6

## Accomplishments

- A branch switch, a tracked change or a merge started in the workspace worktree while the fetch ran is refused with the existing kinds, and the prose says what was fetched.
- A branch switched while the local fast-forward ran, or inside step 6's own `git status`, is refused `not_checked_out` with both branches unmoved and no record.
- A checkout of the local integration branch made while the record was probed is reported `stale_checked_out` and never moved.
- A commit made during the fetch is merged on and reported as `previous_tip`; a record moved during the fetch is the one judged.
- With no base remote, a late refusal still says "nothing was fetched or merged."
- A merge whose result is not on the workspace branch with parents [fresh tip, integration tip] is `merge_unverified`, with no record written and nothing undone.

## Task Commits

1. **Task 1 RED** `cb678f7` test(07-11): pin the checks sync repeats after its fetch
2. **Task 1 GREEN** `86cd15d` feat(07-11): judge the workspace worktree again after the fetch
3. **Task 2 RED** `39c67d6` test(07-11): pin the checks sync repeats immediately before its merge
4. **Task 2 GREEN** `aba70a5` feat(07-11): judge the workspace worktree again immediately before the merge
5. **Task 3 RED** `dfb2655` test(07-11): pin the verification of the sync merge
6. **Task 3 GREEN** `f3ffbea` feat(07-11): record a sync merge only once it is verified

## TDD Evidence

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::tests::branch_switched_during_the_fetch_is_refused)'` exited 100 on `refs/heads/elsewhere moved` (the wrapper's marker asserted first and held). `gsd_run check tdd-red-evidence target/gsd/07-11-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Others at RED: `dirty_during_the_fetch_is_refused` failed (workspace/dev moved: the merge went ahead); `fetch_with_no_change_during_it_merges` passed (control); `merge_started_during_the_fetch_is_left_alone` passed, since 07-06's pre-merge `pending_operation` read already refused it.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=sync::tests::branch_switched_during_the_fast_forward_is_refused)'` exited 100 on `refs/heads/elsewhere moved`. `target/gsd/07-11-red-evidence-2.json` printed `RED_EVIDENCE_OK`. Others at RED:
  - `commit_during_the_fetch_is_merged_on_the_fresh_tip` failed on `Report.previous_tip`, as the plan expects.
  - `record_moved_during_the_fetch_is_judged_fresh` passed, as the plan expects (07-03 reads the record after the fetch).
  - `integration_branch_checked_out_during_the_record_probe_is_not_moved` failed on `refs/heads/develop moved`, as the plan expects.
  - `refusal_without_a_base_remote_says_nothing_was_fetched` failed on the outcome (`Merged`, the merge having landed on `elsewhere`, instead of `Refused(NotCheckedOut)`).
  - `head_branch_reads_the_worktree_head` failed (`None` from the stub for the main worktree).
  - `branch_switched_after_the_holder_checks_is_refused` failed on "the git wrapper did not switch the branch", **not** on `elsewhere` moved as the plan predicted: at RED no `git status` runs after the fast-forward (steps 2 and 4 run before it), so the armed wrapper never fires. The planned failure was then shown directly at GREEN with a negative control: with step 7b's `head_branch` check disabled, the test failed with `refs/heads/elsewhere moved` (exit 100); restored, it passes.
- **Task 3 RED:** `scripts/check.sh test -E 'test(=sync::tests::verified_merge_refuses_a_branch_that_did_not_move)'` exited 100 on the stub's `Ok`. `target/gsd/07-11-red-evidence-3.json` printed `RED_EVIDENCE_OK`. Others at RED: `commit_parents_lists_parents_in_order`, `verified_merge_refuses_other_parents`, `verified_merge_refuses_an_absent_workspace_branch` and `branch_moved_back_after_the_merge_is_unverified` (sync returned `Ok(Merged)`) failed; `verified_merge_accepts_its_own_merge`, `merge_unverified_names_git_log` and both exit tests passed (the Display, the of_git arm, the git_cases row and the docs row are part of the RED commit).

## TDD Gate Compliance

Each task has a `test(07-11)` RED commit followed by a `feat(07-11)` GREEN commit. RED commits were gated on fmt, clippy and `RED_EVIDENCE_OK`. `scripts/check.sh all` exited 0 after each GREEN commit; the final run (`target/gsd/07-11-all.log`) ends `==> check.sh: all OK` with 1233 tests passed, 41 skipped.

## Acceptance Counts

- `rg -c 'holder_checks\(' src/sync/mod.rs`: 4 (the definition and calls at steps 2, 4 and 6)
- `rg -c 'fresh_tip' src/sync/mod.rs`: 6
- `rg -c 'head_branch\(' src/sync/mod.rs`: 1
- `rg -c 'worktree_list\(' src/sync/mod.rs`: 4 (steps 2, 4, 5 and 6)
- `rg -c 'assert_eq!\(cases.len\(\), 30' src/exit.rs`: 1
- ``rg -c '`merge_unverified`' docs/exit-codes.md``: 1

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The upload-pack wrapper sends the body's stdout to stderr**
- **Found during:** Task 1 RED
- **Issue:** `git merge` in the body printed "Auto-merging ..." into upload-pack's stdout, which is the protocol stream, so the fetch failed with `protocol error: bad line length character: Auto`.
- **Fix:** `during_fetch` runs the body as `{ body } >&2`; the reference-transaction helper does the same. The plain path remote honoured `remote.origin.uploadpack`, so no `file://` URL was needed.
- **Files modified:** src/sync/mod.rs (tests)
- **Commit:** cb678f7

**2. [Rule 3 - Blocking] RED stubs carried a temporary dead_code expectation**
- **Found during:** Tasks 2 and 3 RED
- **Issue:** `head_branch`, `commit_parents`, `verified_merge` and `MergeUnverified` had no non-test caller at RED, which fails clippy `-D warnings`.
- **Fix:** `#[cfg_attr(not(test), expect(dead_code, reason = "RED: wired by the GREEN commit"))]`, as in 07-0x; each GREEN commit removed it (`rg 'RED: wired' src` is empty).
- **Commits:** 39c67d6, dfb2655

**3. holder_checks' refusal carries the worktree** (signature differs from the contract)
- The contract gives `Result<Result<PathBuf, Refusal>, git::Error>`; the refusal side is `Refused { refusal, worktree }` so the dirty and in-progress Reports still name the holder, as they have since 07-05.

**Oracle note:** the plan predicted `branch_switched_after_the_holder_checks_is_refused` would fail at RED with `elsewhere` moved. It failed on the wrapper not switching instead; see TDD Evidence for why, and the negative control that shows the planned failure.

## Issues Encountered

None beyond the deviations above.

## Next Phase Readiness

07-12 can insert `take_lock` at step 1b and carry the record over the workspace branch's own sync merges at step 4; 07-10's mutation pass covers `head_branch` through src/git/worktrees.rs.

## Self-Check: PASSED

- All six modified files exist, and all six task commits are ancestors of HEAD.
