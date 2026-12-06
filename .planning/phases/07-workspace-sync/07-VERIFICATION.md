---
phase: 07-workspace-sync
verified: 2026-12-06T23:56:07Z
status: gaps_found
score: 94/95 must-haves verified
covered_files:
  - .planning/phases/07-workspace-sync/07-01-PLAN.md
  - .planning/phases/07-workspace-sync/07-01-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-02-PLAN.md
  - .planning/phases/07-workspace-sync/07-02-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-03-PLAN.md
  - .planning/phases/07-workspace-sync/07-03-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-04-PLAN.md
  - .planning/phases/07-workspace-sync/07-04-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-05-PLAN.md
  - .planning/phases/07-workspace-sync/07-05-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-06-PLAN.md
  - .planning/phases/07-workspace-sync/07-06-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-07-PLAN.md
  - .planning/phases/07-workspace-sync/07-07-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-08-PLAN.md
  - .planning/phases/07-workspace-sync/07-08-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-09-PLAN.md
  - .planning/phases/07-workspace-sync/07-09-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-10-PLAN.md
  - .planning/phases/07-workspace-sync/07-10-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-11-PLAN.md
  - .planning/phases/07-workspace-sync/07-11-SUMMARY.md
  - .planning/phases/07-workspace-sync/07-12-PLAN.md
  - .planning/phases/07-workspace-sync/07-12-SUMMARY.md
  - docs/exit-codes.md
  - docs/json/README.md
  - docs/json/sync.v1.schema.json
  - docs/sync.md
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/exit.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/quote.rs
  - src/git/range.rs
  - src/git/reads.rs
  - src/git/repo.rs
  - src/git/spawn.rs
  - src/git/testing.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/main.rs
  - src/sync/mod.rs
  - src/sync/report.rs
  - tests/harness/contract.rs
  - tests/harness/fixture.rs
  - tests/harness/outcome.rs
  - tests/harness/rust.rs
  - tests/harness/scenario.rs
  - tests/harness/signing.rs
  - tests/harness/sync.rs
covered_digest: "v4:sha256:086b89e8285dc6ed73b1852f8aff114ea606aa5ee2c27b6fae60e2742eb27309"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "07-06 SC3 (abort proof): after git merge --abort wsx checks that no operation is in progress, no path is unmerged and the workspace branch is at its previous tip; any failure is merge_not_aborted (exit 6), never a claim that the merge was aborted"
    status: partial
    reason: "When `git merge --abort` itself exits non-zero in the sibling worktree, `abort_and_verify` returns through `?` (src/sync/mod.rs:859) as a plain git_failed. The sibling checkout is left mid-merge, the message (`git merge --abort exited N: ...`) does not name that worktree, and the post-abort checks never run. docs/sync.md documents git_failed as 'the fetch failed ... nothing was merged' and merge_not_aborted (with `git -C <worktree> status`) as the kind for exactly this case. Exit code (6) and 'never claims the abort' still hold. Found by code reading (review WR-02); not reproduced."
    artifacts:
      - path: "src/sync/mod.rs"
        issue: "line 859: `repo.merge_abort(git, worktree)?` maps an abort failure to GitFailed instead of MergeNotAborted"
    missing:
      - "Map a failed `git merge --abort` to Error::MergeNotAborted { worktree, problem: \"git merge --abort failed: ...\" }"
      - "A sync::tests case where the abort fails (e.g. a held index.lock in the sibling's git dir after the conflict) asserting kind merge_not_aborted and the worktree path, with a control where the abort succeeds"
---

# Phase 7: Workspace sync Verification Report

**Phase Goal:** `wsx sync` keeps the workspace branch current with the integration branch by real merges, from any worktree, without leaving a checkout stuck mid-merge
**Verified:** 2026-12-06T23:56:07Z
**Status:** gaps_found
**Re-verification:** No (initial verification)

Evidence against a pass, first: in one failure path (git refuses `git merge --abort` in the sibling worktree after
a conflict), wsx leaves that checkout mid-merge and reports it as `git_failed`, without naming the worktree and
without the `merge_not_aborted` recovery the docs promise for that case. Every tested path holds.

## Goal Achievement

### Observable Truths (roadmap contract)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | From any worktree, sync merges `<base-remote>/<integration>` in the worktree holding the workspace branch, fixed message, previous tip first parent, never a rebase; from the workspace checkout it matches the oracle; up to date exits 0 with no commit | ✓ VERIFIED | `sync::self_test::rust` (exact refs, message, parent order) and `::oracle` on the same expected outcome; `sync::sync_from_feature_worktree::rust`; `sync::already_up_to_date::rust`; all re-run by me, 1 passed each |
| 2 | Refuses, naming the fix and changing nothing, when the workspace worktree is dirty or the branch is checked out nowhere | ✓ VERIFIED | `sync::dirty_workspace_refused::rust` (with untracked-only control), `sync::workspace_not_checked_out::rust` (re-run, pass); `git switch` fix in src/sync/report.rs:94 |
| 3 | Conflict from another worktree is aborted, no checkout left mid-merge, files and command reported; in the workspace worktree git's conflict state is left with files named | ✓ VERIFIED (tested path) | `sync::conflict_from_feature_worktree::rust` asserts both checkouts with `CheckoutExpect::on` (rejects mid-merge) and stderr `conflicts in: src/a.txt ... wsx aborted the merge there`; `sync::conflict_in_workspace_worktree::rust` asserts `CheckoutExpect::mid_merge`; `cd <wt> && wsx sync` pinned in report tests. The abort-fails path is the gap below |
| 4 | Local integration branch checked out nowhere is fast-forwarded; one checked out is left alone and reported stale with its path | ✓ VERIFIED | `sync::self_test::rust` (develop moved), `sync::stale_checked_out_integration::rust` (develop `Tip::Unchanged`, stderr pins the worktree path) |
| 5 | After a rewrite of the integration branch sync refuses and explains with no merge; an ordinary advance (control) merges | ✓ VERIFIED | `sync::integration_rewritten_refused::rust`: workspace, develop and record `Tip::Unchanged`, files unchanged, plus a `Role::Clean` control run in the same test (tests/harness/scenario.rs:410-422) |

**Plan must-haves (90 truths, 12 plans):** 89 verified, 1 partial. Every unit test the truths name was checked
against the full-suite log (`PASS` line present); every sync scenario has `::rust` and `::oracle` PASS lines
(14 scenarios, 28 tests); 59 of 60 `#[test]` in src/sync/mod.rs pass, the 60th is the documented `#[ignore]`d child half
of `lock_left_by_a_killed_run_is_released`.

**Score:** 94/95 truths verified (0 present, behavior-unverified)

### Prohibitions (all marked `unverified, flagged` in the plans; settled here from code and tests)

| Prohibition | Verdict | Evidence |
|-------------|---------|----------|
| Merge by object id, never a ref name (07-02) | holds | `merge_in(..., tip: &ObjectId)` src/git/merge.rs:304 |
| No gix merge_base for ancestry (07-02) | holds | only a doc-comment mention in src/git/merge.rs:4; `is_ancestor_ignores_grafts` PASS |
| No force-move of a branch (07-03) | holds | the `+` refspec targets only the tracking ref (merge.rs:48); local branch via `update_ref(.., Some(&old), ..)` sync/mod.rs:655; `fetch_moves_no_branch_through_a_configured_refspec` PASS |
| Never undo an operation this run did not start (07-06) | holds | `a_merge_wsx_did_not_start_is_never_aborted`, `pending_merge_of_the_tip_is_refused_before_merge_in`, control `own_conflict_elsewhere_is_aborted` PASS |
| Never runs a reset itself (07-07) | holds | `reset` argv appears only in `#[cfg(test)]` modules (merge.rs:1173, sync/mod.rs:3255); `merge_timeout_after_the_branch_moved_names_no_reset` PASS |
| No record for an unverified merge (07-11) | holds | record write (sync/mod.rs:419-427) follows `merge()` whose success path runs `verified_merge` (parents exactly [previous tip, tip]); `verified_merge_refuses_other_parents`, `branch_moved_back_after_the_merge_is_unverified` PASS |

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| `src/sync/mod.rs`, `src/sync/report.rs` | ✓ VERIFIED | substantive control flow and report; wired from `cli::run_sync`; `wsx --help` lists `wsx sync [--json]` |
| `src/git/merge.rs`, `src/git/worktrees.rs` | ✓ VERIFIED | fetch, merge, abort, worktree list children; exercised by scenarios |
| `docs/sync.md`, `docs/exit-codes.md`, `docs/json/sync.v1.schema.json` | ✓ VERIFIED (with doc defects WR-01, IN-01, IN-05) | schema enforced by `contract::every_command_output_matches_its_schema` |
| `tests/harness/sync.rs` | ✓ VERIFIED | 14 scenarios, exact ref/commit/checkout expectations |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| CLI `sync` | `sync::run` | `src/cli/commands.rs:50` entry, `cli::run_sync` | WIRED |
| `sync::run` | merge in holder worktree | `merge_in(git, worktree, ...)` sync/mod.rs:678 | WIRED |
| conflict elsewhere | abort + proof | `abort_and_verify` sync/mod.rs:852 | WIRED (error mapping gap on abort failure) |
| merge | record | `update_ref` with old value after verified merge | WIRED |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| 9 roadmap-SC scenarios, one per command | `scripts/check.sh test -E 'test(=sync::<name>::rust)'` | each `1 test run: 1 passed`, rc 0 | ✓ PASS |
| Filter negative control | same with `sync::no_such_scenario::rust` | rc 4 | ✓ PASS (a wrong name fails) |
| Full suite, pinned container | `target/gsd/07-10-container.log` | `1255 tests run: 1255 passed, 42 skipped`, `check.sh: all OK` | ✓ PASS |
| Log applies to HEAD | `target/gsd/07-10-checks.sh` (freshness vs pass head 70fcfbc, excluding .planning) | rc 0 | ✓ PASS |
| Freshness check bites | same with pass head 08b7165 | rc 1, "a tracked file outside .planning changed since the pass began" | ✓ PASS |
| Survivor/identity check bites | same with a planted line in a copy of missed.txt | rc 1, "tested mutants differ from the listed ones" | ✓ PASS |
| Mutation pass | outcomes.json | 261 caught, 37 unviable, 1 missed (recorded equivalent with reason), 0 timeouts | ✓ PASS |

### Probe Execution

None declared; no `scripts/*/tests/probe-*.sh` in this phase. SKIPPED.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|--------------|--------|----------|
| WSYNC-01 | 07-02, 03, 05, 06, 07, 08, 09, 10, 11, 12 | ✓ SATISFIED (one failure-path gap, below) | SC1-SC3 scenarios; the "a conflicted merge is aborted there, so no checkout is left mid-merge" clause holds on the tested path |
| WSYNC-02 | 07-01, 03, 06, 07, 09, 10, 11, 12 | ✓ SATISFIED | `already_up_to_date`, `conflict_in_workspace_worktree` |
| WSYNC-03 | 07-02, 03, 08, 09, 10, 11 | ✓ SATISFIED | `self_test` fast-forward, `stale_checked_out_integration`, `checked_out_local_at_the_tip_is_up_to_date` |
| WSYNC-04 | 07-01, 02, 04, 05, 09, 10, 11, 12 | ✓ SATISFIED | `integration_rewritten_refused` with control; `interrupted_sync_then_a_rewrite_is_refused` |

No orphaned requirements: REQUIREMENTS.md maps exactly WSYNC-01..04 to Phase 7 and every plan's `requirements` field draws from them.

### Anti-Patterns Found

No TBD/FIXME/XXX/TODO/HACK/`todo!`/`unimplemented!` in the 27 files changed by the phase.

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/sync/mod.rs | 859 | abort failure mapped to `git_failed` (review WR-02) | 🛑 Blocker (gap above) | sibling checkout left mid-merge, not named; contradicts the documented `merge_not_aborted` contract |
| src/sync/mod.rs | 419-427, 715 | failure after a committed merge reported as `git_failed` "nothing was merged" (WR-01) | ⚠️ Warning | wrong state reported; next sync recovers through `carried_record` (tested) |
| src/sync/mod.rs | 547-552 | workspace branch checked out in two worktrees (only via `--force`) merged in the first (WR-03) | ⚠️ Warning | second checkout shows a reverse staged diff; not a mid-merge state |
| src/git/worktrees.rs | 193-194 | `git am` reported as rebase, printed fix fails (WR-04) | ⚠️ Warning | refusal is safe; advice wrong |
| docs/sync.md, src/sync/report.rs | - | IN-01..IN-05 (doc rows, output omissions, `run` length) | ℹ️ Info | no effect on the goal |

### Human Verification Required

None.

### Gaps Summary

One gap, one root cause: `abort_and_verify` treats a failing `git merge --abort` as a generic git failure. This is
the one path where wsx's promise "no checkout is left mid-merge" cannot be kept by any implementation (git refused
the abort), so the contract for it is the `merge_not_aborted` report naming the worktree and `git -C <worktree>
status`. That report is skipped, so the user is left with a mid-merge sibling checkout and an error the docs
describe as "nothing was merged". The fix is the narrow error mapping the review proposes plus one test with a
control. If the operator judges this path acceptable as is, an override in this frontmatter clears it:

```yaml
overrides:
  - must_have: "07-06 SC3 (abort proof): after git merge --abort wsx checks that no operation is in progress, no path is unmerged and the workspace branch is at its previous tip; any failure is merge_not_aborted (exit 6), never a claim that the merge was aborted"
    reason: "{why a raw git_failed on a failed abort is acceptable}"
    accepted_by: "{name}"
    accepted_at: "{ISO timestamp}"
```

WR-01, WR-03 and WR-04 do not defeat a must-have: none leaves a checkout mid-merge and none lets a wrong merge or
a second lineage through. They stay open in 07-REVIEW-DISPOSITION.md.

---

_Verified: 2026-12-06T23:56:07Z_
_Verifier: Claude (gsd-verifier)_
