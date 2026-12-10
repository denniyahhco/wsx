---
phase: 08-worktree-lifecycle
plan: 19
subsystem: worktree
tags: [wsx-rm, wsx-new, stale-worktree, sync-order, gap-closure]
status: complete
requires: ["08-18"]
provides:
  - "sync::refuse_stale_holders: the stale-holder guard shared by sync's sole_holder_of and rm's holders"
  - "wsx rm on a registered worktree whose directory is gone fails stale_worktree (exit 5) with git worktree prune advice (#61)"
  - "wsx rm's checked_out_elsewhere payload names the first holder in worktree; wsx new syncs before its protected_branch and stale_record refusals (#62)"
affects: [wsx rm, wsx new]
tech-stack:
  added: []
  patterns: ["One pub(crate) guard called by both sync and rm, so their stale-worktree errors cannot drift"]
key-files:
  created: []
  modified: [src/sync/mod.rs, src/worktree/rm.rs, src/worktree/new.rs, tests/harness/contract.rs, docs/worktree.md]
decisions:
  - "The plan's named sync StaleWorktree controls live in sync::tests (missing_holder_is_stale_worktree, stale_second_holder_is_stale_worktree, locked_holder_whose_directory_is_gone_is_stale_worktree), found by name as the callers of the test helper stale_holder; each run alone after the extraction only (the RED commit before it changed no source)"
metrics:
  duration: 14m
  completed: 2026-12-10
actuals:
  tokens: 3785
  tasks: 3
  commits: 5
plan_head_before: a70903e784cecb41c82e1956f38743bc912547ec
plan_head_after: ab81ef2d46981957c804bcfb1134e2a631a63c0a
---

# Phase 8 Plan 19: rm's stale worktree and holder report, new's sync order Summary

wsx rm now refuses a registered worktree whose directory is gone exactly as sync does (stale_worktree, exit 5, `git worktree prune`) through one shared `sync::refuse_stale_holders`, its checked_out_elsewhere refusal names the holding worktree, and wsx new runs its sync before every refusal; closes #61 and #62.

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit a70903e784cecb41c82e1956f38743bc912547ec.

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 | 20fc273 | test(08-19): pin rm on a stale worktree |
| 1 | fddf2d8 | fix(08-19): refuse a stale worktree in wsx rm (Fixes #61.) |
| 2 | 2171ffe | test(08-19): pin rm's holder report and new's sync order |
| 2 | cd2f0bf | fix(08-19): report rm's holder and sync before new's refusals (Fixes #62.) |
| 3 | ab81ef2 | docs(08-19): document rm's stale worktree and new's sync order |

## Base counts (measured at a70903e)

- `contract::rm_`: 38 tests run: 38 passed (target/gsd/08-19-rm-base.log), as the plan predicted
- `contract::new_`: 26 tests run: 26 passed (target/gsd/08-19-new-base.log), as the plan predicted

## #61: rm on a stale worktree

- Subject `contract::rm_refuses_a_branch_whose_worktree_directory_is_gone`: RED exit 100 on rm_result's exit assertion, left Some(6) right Some(5), stderr `wsx rm: canonicalize .../work/.worktrees/feature/x: No such file or directory`. target/gsd/08-19-red-61.json: RED_EVIDENCE_OK. After the fix: passes.
- Control `contract::rm_removes_a_branch_after_its_gone_worktree_is_pruned`: passed before and after (outcome removed, worktree null, branch and record gone).
- Sync controls, each alone after the extraction (not run separately before it; the RED commit changed no source under src): `sync::tests::missing_holder_is_stale_worktree`, `sync::tests::stale_second_holder_is_stale_worktree`, `sync::tests::locked_holder_whose_directory_is_gone_is_stale_worktree`: each 1 passed. Sync sweep: `169 tests run: 169 passed, 1370 skipped` (target/gsd/08-19-sync.log).
- rm sweep after the fix: 40 tests run: 40 passed (base 38 plus 2).
- Mutation: the `sync::refuse_stale_holders` call removed from rm's `holders`: the subject exits 100 (left Some(6) right Some(5)); restored, `git diff --quiet HEAD -- src` exit 0.
- Tracer gate (interactive, human_verify_mode end-of-phase, automated verify): re-ran the verdict check (RED_EVIDENCE_OK) and the named tests; passed, continued.

## #62: rm's holder report and new's sync order

- Subject `contract::rm_reports_the_main_worktree_holding_the_branch`: RED exit 100 on the worktree assertion, left Some(Null) right the canonical `work` path. target/gsd/08-19-red-62.json: RED_EVIDENCE_OK. After: passes.
- Subject `contract::new_syncs_before_refusing_the_workspace_branch`: RED exit 100 on the sync assertion, left Null right "merged". After: passes.
- Subject `contract::new_syncs_before_refusing_a_stale_record`: RED exit 100 on the sync assertion, left Null right "merged". After: passes.
- Controls, before and after: `contract::rm_refuses_a_branch_checked_out_in_the_main_worktree`, `contract::new_refuses_the_workspace_branch`, `contract::new_refuses_a_stale_record`: each passed both times.
- Sweeps after the fix: rm 41 tests run: 41 passed (base plus 3); new 28 tests run: 28 passed (base plus 2).
- Mutation (a): rm's `report.worktree` assignment before the refusal dropped: `rm_reports_the_main_worktree_holding_the_branch` exits 100 (left Some(Null)); restored, diff clean (exit 0).
- Mutation (b): the protected-branch refusal moved back above the sync: `new_syncs_before_refusing_the_workspace_branch` exits 100 (left Null right "merged"); restored, diff clean (exit 0).

## Gates (at ab81ef2, `git diff --quiet HEAD -- src tests docs` exit 0 at start)

- `scripts/check.sh all`: exit 0; target/gsd/08-19-all.log ends `==> check.sh: all OK`; nextest `1501 tests run: 1501 passed, 41 skipped`.
- `mac-run scripts/check-in-container.sh all`: exit 0; target/gsd/08-19-container.log ends `==> check.sh: all OK`; nextest `1501 tests run: 1501 passed, 41 skipped`.

## Deviations from Plan

None - plan executed exactly as written. No stop rule fired: every RED value, sweep count and mutation matched the plan's stated values.

## Self-Check: PASSED

All five commits are ancestors of HEAD; the five modified files exist; both RED evidence files print RED_EVIDENCE_OK.
