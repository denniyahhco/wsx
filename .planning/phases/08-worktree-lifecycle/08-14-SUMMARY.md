---
phase: 08-worktree-lifecycle
plan: 14
subsystem: worktree
tags: [rm, landed, squash, gap-closure, tdd]
status: complete
requires: ["08-13"]
provides:
  - "landed::squash_base: the squash step's base is the newest absorbed entry from which none of the branch's own commits is reachable, else the fork"
  - "Contract::squash_lands_upstream_files and landed_around_an_update, LATER_FILE (tests/harness/contract.rs); Fixture::workspace_edits (src/worktree/landed.rs tests)"
affects: ["phase 9 cut records", "phase 13 status"]
tech-stack:
  added: []
  patterns:
    - "A squash base never holds one of the branch's own commits"
key-files:
  created: []
  modified:
    - src/worktree/landed.rs
    - tests/harness/contract.rs
    - docs/worktree.md
key-decisions:
  - "The verifier's narrow squash-base rule, as the operator chose (devflow_ask 2026-12-09); no 08-CONTEXT decision changed"
requirements-completed: ["WTREE-04"]
coverage:
  - id: D1
    description: "After new, own commit, land, update, later own commit, land, with only the later change squash-landed, wsx rm refuses not_landed naming exactly src/n.txt; with both squash-landed it removes the branch"
    requirement: "WTREE-04"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::rm_removes_a_branch_whose_earlier_and_later_changes_are_squash_landed"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#worktree::landed::tests::squash_of_only_the_change_after_a_land_and_an_update_is_not_landed"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#worktree::landed::tests::squash_of_both_changes_around_a_land_and_an_update_is_content"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#worktree::landed::tests::squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash"
        status: pass
    human_judgment: false
duration: 30min
completed: 2026-12-09
actuals:
  tokens: 3027
  tasks: 2
  commits: 3
plan_head_before: 205d0efc1f86566088f2f8c70f1a805eacb0c216
plan_head_after: dc698e846cc9cac047201341be9368815883dcf6
---

# Phase 8 Plan 14: Squash base that never holds an own commit Summary

The landed check's squash step now starts its combined patch at the newest absorbed commit that holds none of the branch's own commits, else the fork, so wsx rm refuses a branch whose earlier change reached the workspace through wsx land before an update while only its later change is squash-landed upstream (issue #51, review finding CR-02).

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08`, branch `feature/phase-08`, base `205d0efc1f86566088f2f8c70f1a805eacb0c216` (the plan's planning base was a079817; 205d0ef adds only the plan document on top).

## Tasks

| Task | Commit | Type |
|---|---|---|
| 1 RED: pin wsx rm when only a later change is squash-landed (`Refs #51.`) | 4e973ad | test |
| 1 GREEN: skip absorbed commits holding own work as squash base (`Closes #51.`) | b105253 | fix |
| 2 docs: say which absorbed commit the squash step starts from | dc698e8 | docs |

## Issue

#51, "wsx rm removes a branch when only its later change is squash-landed after land and update", filed before the RED commit with an `## Attribution` section (introducing commits e345767, 44fa3f7, 5c50f30, re-checked with `git log -S last_fork` and their trailers; who reviewed them: unknown). `gh issue view 51` body matches `^## Attribution` (exit 0). The fix commit's body carries `Closes #51.`.

## TDD Gate Compliance

RED evidence: `target/gsd/08-14-red-evidence.json`, `gsd-tools check tdd-red-evidence ... --pick verdict` printed `RED_EVIDENCE_OK`.

| Test | Stated RED | Measured before fix | After fix |
|---|---|---|---|
| contract::rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed | rm exits 0 (left Some(0), right Some(1)) | nextest exit 100, left Some(0), right Some(1), stderr "removed feature/x" | pass |
| worktree::landed::tests::squash_of_only_the_change_after_a_land_and_an_update_is_not_landed | ("squash", []) | exit 100, left ("squash", []) | pass |
| worktree::landed::tests::squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash | ("not_landed", ["a.txt"]) | exit 100, left ("not_landed", ["a.txt"]) | pass |
| worktree::landed::tests::squash_of_both_changes_around_a_land_and_an_update_is_content (control) | pass | pass | pass |
| contract::rm_removes_a_branch_whose_earlier_and_later_changes_are_squash_landed (control) | pass | pass | pass |

Every value equals the plan's prediction; no stop-rule case occurred.

Sweeps (counts from nextest's summary lines):
- Before fix, RED subjects excluded: `19 tests run: 19 passed` (landed), `29 tests run: 29 passed` (rm_) — target/gsd/08-14-landed-before.log, 08-14-rm-before.log.
- After fix: `21 tests run: 21 passed`, `30 tests run: 30 passed` — target/gsd/08-14-landed-after.log, 08-14-rm-after.log.
- Named tests one per command after the fix, all 9 in the plan's list pass, including half_landed_is_not_landed, far_edit_then_squash_after_update_is_squash and the two 08-13 land-update-land contract tests.

Mutations (working tree only, after b105253), each on worktree::landed::tests::squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash:
- (a) `squash_base` returns `fork` at once: exit 100, left ("not_landed", ["a.txt"]), right ("squash", []); restored, `git diff --quiet HEAD -- src/worktree/landed.rs` exit 0.
- (b) only the first entry considered (`entries.iter().take(1)`): exit 100, same values; restored, diff exit 0.

## Gates

- `scripts/check.sh all` at dc698e8 (src/tests/docs clean): exit 0, last line `==> check.sh: all OK`, 1475 tests run: 1475 passed, 41 skipped (target/gsd/08-14-all.log).
- `mac-run scripts/check-in-container.sh all` at dc698e8: exit 0, last line `==> check.sh: all OK`, 1475 tests run: 1475 passed, 41 skipped (target/gsd/08-14-container.log).
- Scope fence: `git diff --quiet a079817..HEAD -- src/worktree/rm.rs src/worktree/update.rs src/worktree/new.rs src/git/patches.rs docs/json` exit 0.

WTREE-04: REQUIREMENTS.md keeps `- [x] **WTREE-04**` and `| WTREE-04 | Phase 8 | Complete |` (not edited by this plan). Justification: contract::rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed and its positive control contract::rm_removes_a_branch_whose_earlier_and_later_changes_are_squash_landed, the three unit tests above, the sweeps and mutations above, fix commit b105253 whose body closes #51 when it reaches the default branch, and both gate logs ending `==> check.sh: all OK`.

## Deviations from Plan

None - plan executed exactly as written.

Plan-checker advisory (optional binary-level control showing a true squash still accepted through the squash step after the fix): not added. Every contract history in the plan's files reaches `content` before the squash step, so such a test needs a new history whose binary verdict no simulation in this plan predicted, and it would change the plan's after-fix count of 30; the squash-step acceptance after the fix is pinned at unit level by squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash and the existing far_edit_then_squash_after_update_is_squash.

## Self-Check: PASSED

- FOUND: src/worktree/landed.rs `fn squash_base`; tests/harness/contract.rs `rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed`; docs/worktree.md `holds none of its own commits`
- FOUND commits: 4e973ad, b105253, dc698e8 (ancestors of HEAD)
