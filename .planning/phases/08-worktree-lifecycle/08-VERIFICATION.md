---
phase: 08-worktree-lifecycle
verified: 2026-12-09T15:30:00Z
status: gaps_found
score: 4/5 roadmap success criteria verified (SC4 partial: CR-01 and WR-03 closed, issue 50 open against SC4's refusal clause)
covered_files:
  - .planning/phases/08-worktree-lifecycle/08-01-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-01-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-02-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-02-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-03-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-03-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-04-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-04-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-05-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-05-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-06-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-06-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-07-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-07-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-08-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-08-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-09-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-09-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-10-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-10-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-11-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-11-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-12-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-12-SUMMARY.md
  - docs/exit-codes.md
  - docs/json/README.md
  - docs/json/land.v1.schema.json
  - docs/json/new.v1.schema.json
  - docs/json/rm.v1.schema.json
  - docs/json/update.v1.schema.json
  - docs/worktree.md
  - src/check/mod.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/patches.rs
  - src/git/quote.rs
  - src/git/testing.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/main.rs
  - src/model/mod.rs
  - src/sync/mod.rs
  - src/sync/report.rs
  - src/worktree/land.rs
  - src/worktree/landed.rs
  - src/worktree/mod.rs
  - src/worktree/new.rs
  - src/worktree/report.rs
  - src/worktree/rm.rs
  - src/worktree/update.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/env.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/worktree.rs
covered_digest: "v4:sha256:94b818e9151fdd8e76b78ae967826b340605b7a6d7672b12bf1892e091703fe2"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 4/5 roadmap success criteria verified (SC4 partial)
  gaps_closed:
    - "SC4 / CR-01: wsx rm run from inside the branch's own worktree removes the worktree, the branch and the record (exit 0)"
    - "SC4 / WR-03: a squash-landed branch that wsx update fast-forwarded over a plain workspace commit is removed without --force, and that commit is not named"
  gaps_remaining: []
  regressions: []
  new_gaps:
    - "SC4 refusal clause: after wsx land then wsx update (or a wsx new re-run), wsx rm removes a branch whose change is not on origin/develop (issue 50; pre-existing since 08-10, missed by the initial verification)"
gaps:
  - truth: "SC4: `wsx rm <branch>` refuses a branch whose non-personal changes have not landed on the integration branch (history: wsx new, own commit, wsx land, then wsx update or a wsx new re-run)"
    status: failed
    reason: "Issue 50. After wsx land (a --no-ff merge M on the workspace branch), wsx update sees the branch tip N as an ancestor of M and fast-forwards the branch to M (update.rs:190); a wsx new re-run does the same (new.rs existing(), BranchState::FastForwarded). The record stays at the fork W0 (tip N != record, so D-30 correctly does not move it). rm's landed::check then finds M on the branch's first-parent line and on the workspace first-parent line, so absorbed() (landed.rs:177-180) absorbs M whole; own_commits(M, [W0, M]) is empty, giving Landed::NoChanges. rm exits 0, outcome removed, discarded {} — without --force and with src/n.txt absent from origin/develop. Measured by the executor's probe through the wsx binary (target/gsd/08-12-probe.log: with update rm_exit 0, landed no_changes, branch gone; control without update rm_exit 1, not_landed [src/n.txt]) and traced line by line by this verifier. It contradicts WTREE-04 ('every non-personal change has landed on the integration branch') and D-16 (judged on the branch's changes since its fork), and the 08-12 test-tier prohibition 'wsx rm never deletes unlanded ... work ... without --force'. Not caused by 08-12 (landed.rs unchanged; update fast-forward from 08-07, absorbed from 08-09, rm from 08-10); not covered by any later phase."
    artifacts:
      - path: "src/worktree/landed.rs"
        issue: "absorbed (165-185) absorbs a fast-forwarded-onto workspace merge whole, including a second parent that is the branch's own unlanded commit since the fork (the land merge)"
      - path: "src/worktree/update.rs"
        issue: "fast-forward gate (190) is is_ancestor(previous_tip, workspace), which also holds for a started branch after wsx land; D-29 describes it as 'a branch with no commits of its own'"
      - path: "src/worktree/new.rs"
        issue: "existing() treats the same post-land state as FastForwarded"
    missing:
      - "A fix so a landed-into-workspace branch keeps its own commits after a fast-forward onto the land merge: e.g. absorbed() does not absorb a merge whose non-first parents reach commits of the branch since its fork, or update/new do not fast-forward a branch with commits since its record (operator choice; touches D-29's wording)"
      - "Contract test: wsx new, own commit, wsx land, wsx update (and one with a wsx new re-run), change absent upstream: wsx rm exits 1, refusal not_landed listing the own path; control with the change squash-landed upstream: removed"
---

# Phase 8: Worktree lifecycle Verification Report

**Phase Goal:** A user can run the whole new → update → land → rm loop on feature worktrees branched from the workspace branch, with no orchestrator
**Verified:** 2026-12-09T15:30:00Z
**Status:** gaps_found
**Re-verification:** Yes — after gap closure (plan 08-12)

Both previous gaps are closed: the closing tests run green here, each asserts what its name says, and the RED logs show each failing for the original reason before its fix. One gap remains in SC4, and it is not new code: issue 50, filed by the 08-12 executor, is a case where `wsx rm` removes a branch whose change has not landed, without `--force`, which SC4 and WTREE-04 forbid in so many words. It has existed since 08-10; the initial verification missed it.

## Goal Achievement

### Observable Truths (roadmap success criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `wsx new` syncs first, creates branch + worktree under `wsx.worktreeDir` as given, refuses with no personal path, reads no planning file | ✓ VERIFIED (regression) | Ran: contract::new_continues_after_a_sync_refusal, contract::new_refuses_a_workspace_with_only_builtins — exit 0 |
| 2 | Re-run reports path, ff only without own commits; existing branch attached; `wsx update` merges, leaves conflict | ✓ VERIFIED (regression) | 08-12 changed new.rs existing() and update.rs. Ran: contract::new_rerun_fast_forwards_a_branch_without_own_commits, contract::new_attaches_an_existing_branch_without_a_worktree, contract::update_leaves_a_conflict_in_the_branch_worktree, worktree::rerun_with_own_commits::rust (expectation changed in fec0ad0 per D-30) — exit 0 |
| 3 | `wsx land` `--no-ff` merges a branch made before the last sync; refuses one with no workspace-only base | ✓ VERIFIED (regression) | Ran: contract::land_merges_a_branch_made_before_the_last_sync, contract::land_refuses_a_branch_made_from_the_integration_branch — exit 0; land.rs unchanged by 08-12 |
| 4 | `wsx rm` refuses dirty / not merged / not landed; squash-merged PR counts as landed so worktree and branch are removed; `--force` overrides and prints discards | ✗ PARTIAL (gap) | Removal clause now holds on both previously failing paths (below). Refusal clause fails for issue 50: after land then update, rm removes an unlanded branch with exit 0, landed no_changes |
| 5 | `wsx new` records origin under refs/wsx/; unrecorded branch not wsx-made; recorded workspace/ branch not a candidate | ✓ VERIFIED (regression) | Ran: contract::rm_refuses_an_unrecorded_branch, contract::new_under_workspace_is_not_a_candidate — exit 0 |

**Score:** 4/5 roadmap truths verified (0 present, behavior-unverified)

### Previous gaps, full re-check

| Gap | Verdict | Evidence |
|-----|---------|----------|
| CR-01 (rm from inside the branch's worktree) | ✓ CLOSED | rm.rs:265-276 hoists `main` (first `git worktree list` entry, fallback common dir) and passes it to worktree_remove and both `delete_ref_in` calls; merge.rs adds `delete_ref_in`. Test body (contract.rs:4972) runs wsx with cwd `.worktrees/feature/x` (rm_in, 4757) and asserts exit 0, removed, content, assert_removed, every other ref unchanged. Ran it: exit 0. Control rm_removes_a_landed_branch_its_worktree_and_its_record: exit 0. RED direction: target/gsd/08-12-red1.log shows exit 6 with the canonicalize error before the fix. |
| WR-03 (ff update over a plain workspace commit) | ✓ CLOSED (as reproduced) | update.rs:190-195 reads the record and moves it with advance_record only when it equals the pre-ff tip; new.rs moves/writes it only when `FastForwarded && fork == tip`. Test body (contract.rs:5160) drives new, plain workspace commit, update (asserts fast_forwarded), own commit, land, squash upstream, sync, rm: exit 0, content, JSON and stderr each checked separately for src/x.txt, assert_removed. Ran it: exit 0. Controls ran exit 0: merge-based update variant, both started-branch-merged-by-hand controls, update_writes_no_record_for_an_unrecorded_branch, update_moves_the_record_to_the_workspace_tip_and_logs_why, rm_refuses_a_branch_whose_change_has_not_landed. RED direction: 08-12-red2.log shows exit 1 naming the not-landed paths. Mutation logs 08-12-mut-{a,b,c}.log exist (not re-run). |

### Residual items judged against SC4

| Item | Verdict | Reasoning |
|------|---------|-----------|
| Issue 50 (land, then update or new re-run, then rm) | ✗ GAP in SC4 | rm removes a branch whose own change is not on the integration branch, exit 0, nothing listed as discarded, no `--force`. SC4/WTREE-04 require a refusal. Reached with only wsx commands in an ordinary order (land intermediate work, then bring the branch up to date). Pre-existing since 08-10 (08-12 left landed.rs unchanged and D-30 does not fire because tip != record). The commit survives on the workspace branch through the land merge, so no commit object is lost, but the branch is deleted before its change landed, which is exactly what the criterion forbids. Mechanism traced in the gap entry; measured by 08-12-probe.log with a no-update control that refuses. |
| Narrowed WR-03 (user fast-forwards the branch by hand with git) | ⚠️ Follow-up, not a gap | Failure is a false refusal (rm says not_landed naming a workspace file), the safe direction; `--force` removes. Needs a git operation outside wsx (a hand `git merge`/`pull` fast-forward, or a hand ff-merge into the workspace). SC4's removal clause is about the wsx loop, which now removes on its fast-forward paths. Not reproduced by the reviewer or this verifier; follows from landed.rs:165-185. Open in 08-REVIEW-DISPOSITION.md, no issue filed. |
| WR-06 (branch fast-forwards before its record moves) | ⚠️ Follow-up, not a gap | Needs wsx killed between two git children, or a concurrent writer moving the record (CAS refusal, exit 6). Result is the WR-03 false refusal, permanent for that branch; safe direction with `--force` escape. Rare window outside SC4's ordinary paths. Open in the disposition, no issue filed. |

### Required Artifacts (08-12)

| Artifact | Status | Details |
|----------|--------|---------|
| src/git/merge.rs `fn delete_ref_in` | ✓ VERIFIED | delete_ref delegates; called from rm.rs twice |
| src/worktree/rm.rs | ✓ VERIFIED | deletes run in `main` after worktree_remove |
| src/worktree/mod.rs `RECORD_MOVE_REASON`, `advance_record` | ✓ VERIFIED | CAS via update_ref_logged with Some(from) |
| src/worktree/update.rs, new.rs | ✓ VERIFIED | call advance_record only on the ff path with record == pre-ff tip |
| tests/harness/contract.rs | ✓ VERIFIED | closing tests, controls, rm_in, workspace_commit present and run |
| docs/worktree.md | ✓ VERIFIED (per summary gate, not re-run) | |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| rm.rs | merge.rs delete_ref_in | WIRED | rm.rs:273, 275 with `main` |
| update.rs | mod.rs advance_record | WIRED | update.rs:193-195 |
| new.rs | mod.rs advance_record | WIRED | existing(), FastForwarded && fork == tip |
| rm.rs | landed.rs check | WIRED | record as fork; issue 50 is in absorbed(), downstream of this link |

### Behavioral Spot-Checks

All run one per command with `scripts/check.sh test -E 'test(=…)'` under bash: 9 gap tests/controls and 12 regression tests, all exit 0. No-match control (`contract::no_such_test_name_control`) exit 4. Gate logs at f7fc43d end `==> check.sh: all OK` (host and container); `git diff --quiet f7fc43d HEAD -- src tests docs` exit 0, so they cover current code. Full suite not re-run.

### Probe Execution

No probes declared; none under scripts/*/tests/probe-*.sh. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|------------|--------|----------|
| WTREE-01 | 08-04, 08-05 | ✓ SATISFIED | SC1 regression tests |
| WTREE-02 | 08-04 | ✓ SATISFIED | only-builtins refuses (D-09, owner-confirmed reading) |
| WTREE-03 | 08-06, 08-07, 08-12 | ✓ SATISFIED | SC2 regression tests |
| WTREE-04 | 08-09..08-12 | ✗ PARTIAL | CR-01 and WR-03 closed; "every non-personal change has landed" violated by issue 50. The [x] in REQUIREMENTS.md stays premature until issue 50 closes |
| WTREE-05 | 08-03..08-06, 08-10..08-12 | ✓ SATISFIED (phase 8 part) | records written/moved only per D-04/D-30; cut/guard/status parts deferred to Phases 9, 11, 13 |
| WTREE-06 | 08-08 | ✓ SATISFIED | SC3 regression tests |
| CONF-06 | 08-04, 08-06 | ✓ SATISFIED | unchanged since initial verification |

No orphaned requirements: REQUIREMENTS.md maps exactly these seven IDs to Phase 8.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| 08-12 added lines in src/, tests/, docs/ | - | TBD/FIXME/XXX/TODO/HACK/todo!/unimplemented! | none found | rg over the 2bbcbba..f7fc43d diff exit 1; positive control matched |
| src/worktree/update.rs, new.rs | 190-195, 317-341 | WR-06 ordering window | ⚠️ Warning | see residual items |
| tests/harness/contract.rs | assert_rm_refuses_its_own_unlanded_file | IN-05: `contains` hides the extra workspace path in the refusal | ℹ️ Info | |
| WR-01, WR-02, WR-04, WR-05 | - | carried forward from initial verification | ⚠️ Warning | unchanged |

### Human Verification Required

None.

### Gaps Summary

One gap, in SC4's refusal clause: issue 50. With only wsx commands (new, commit, land, update or a new re-run, rm), rm deletes a branch whose change has not reached the integration branch, reporting landed no_changes. Root cause is landed::absorbed swallowing the land merge whole once the branch is fast-forwarded onto it, combined with update/new treating a landed started branch as fast-forwardable. It predates 08-12 and was missed by the initial verification; no later phase covers it. The narrowed WR-03 and WR-06 fail in the safe direction (false refusal with a `--force` escape) and need actions outside the wsx loop or a crash/race, so they are follow-ups, not SC4 gaps; neither has a GitHub issue yet.

---

_Verified: 2026-12-09T15:30:00Z_
_Verifier: Claude (gsd-verifier)_
