---
phase: 08-worktree-lifecycle
plan: 22
subsystem: worktree
tags: [wsx-rm, landed-check, json-schema, gap-closure]
status: complete
requires: ["08-21"]
provides:
  - "landed::check gives an empty unlanded list its own verdict, Landed::Merge (kind \"merge\"), instead of a vacuous commits (#55, D-32 option A)"
  - "wsx rm's JSON is schema version 2 (docs/json/rm.v2.schema.json); rm.v1 and its pin kept"
affects: [wsx rm, rm JSON consumers]
tech-stack:
  added: []
  patterns: ["An empty comparison set gets an explicit verdict before an all() over it"]
key-files:
  created: [docs/json/rm.v2.schema.json]
  modified: [src/worktree/landed.rs, src/cli/commands.rs, tests/harness/contract.rs, docs/json/README.md, docs/worktree.md]
decisions:
  - "The merge row sits before commits in the landed table, matching check's order"
metrics:
  duration: 11m
  completed: 2026-12-10
actuals:
  tokens: 4700
  tasks: 2
  commits: 3
plan_head_before: c89807ed38261013c035f30630fa9d2af4f000d8
plan_head_after: 1b18e5cefbfb9aacc52924760fa680dfd4b1cef4
---

# Phase 8 Plan 22: merge-landed verdict Summary

A branch whose own commits were all merged into the integration branch, and whose paths a later integration commit edited, is now removed by wsx rm as `landed: merge` instead of being labelled `commits` for a comparison that never ran; rm's JSON moves to schema version 2. Closes #55 (commit 6a05545, `Fixes #55.`).

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit c89807ed38261013c035f30630fa9d2af4f000d8.

D-32 (08-CONTEXT.md, read before any change): "(Owner, 2026-12-10, amends D-16's third case for merge landings; GitHub issue 55.) Option A: when every one of the branch's own commits is on the integration ref because it was merged there, and a later integration edit changed one of its paths, `wsx rm` removes it with a new landed kind `merge`. This moves rm's JSON to schema version 2 (rm.v2.schema.json); v1 is not edited."

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 | 83e9065 | test(08-22): pin the verdict for a merge-landed branch |
| 1 | 6a05545 | fix(08-22): give a merge-landed branch its own verdict (`Fixes #55.`) |
| 2 | 1b18e5c | docs(08-22): document the merge-landing verdict |

## TDD Gate Compliance

- RED: worktree::landed::tests::a_merge_landed_branch_edited_later_on_the_integration_is_merge, nextest exit 100, `left: ("commits", [])`, `right: ("merge", [])`; target/gsd/08-22-red-55.json gives RED_EVIDENCE_OK. The first evidence write read a junit.xml the control run had overwritten and gave INVALID_RED; the subject was rerun alone and the evidence rewritten from that run.
- GREEN: the subject passes; control worktree::landed::tests::a_merge_landed_branch_is_content gives ("content", []) before and after.
- Landed sweep: base `33 tests run: 33 passed`, after `35 tests run: 35 passed` (base plus 2).
- Contract: `141 tests run: 141 passed, 1414 skipped` (target/gsd/08-22-contract.log).
- Mutation (after GREEN, working tree only): removed the `if unlanded.is_empty()` return; the subject exited 100 with `left: ("commits", [])`; restored, `git diff --quiet HEAD -- src` exited 0.
- rm.v1.schema.json is byte-identical to the base (`git diff --quiet c89807e -- docs/json/rm.v1.schema.json` exit 0); rm.v2 pinned as blob 90b4fffbecbbdf44faa55571c5b342eead6f260c.

## Gates

- `scripts/check.sh all`: exit 0, `1514 tests run: 1514 passed, 41 skipped`, last line `==> check.sh: all OK` (target/gsd/08-22-all.log).
- `mac-run scripts/check-in-container.sh all`: exit 0, `1514 tests run: 1514 passed, 41 skipped`, last line `==> check.sh: all OK` (target/gsd/08-22-container.log). Both ran at 1b18e5c with src, tests and docs clean.

## Deviations from Plan

**1. [Rule 3 - Blocking] The rm envelope check expected schema version 1**
- **Found during:** Task 1 GREEN, contract run
- **Issue:** `rm_result` in tests/harness/contract.rs asserted `schema_version == 1` literally, so the D-32 bump failed 46 rm contract tests, every one on that assertion (contract.rs:5081) and no other.
- **Fix:** the literal moved to 2, still an exact check; this is the current-schema reference the plan's "every rm.v1 reference that names the current schema moves to rm.v2" covers, in a file the task lists. No other expectation changed.
- **Commit:** 6a05545

**2. docs/json/README.md's rm row moved to rm.v2** in the GREEN commit, as the plan's rm.v1 sweep requires; README was not in files_modified.

## Self-Check: PASSED
