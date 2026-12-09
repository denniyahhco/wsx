---
phase: 08-worktree-lifecycle
verified: 2026-12-09T00:45:00Z
status: gaps_found
score: 4/5 roadmap success criteria verified (SC4 partial); the 68 tests named across the 81 plan truths all exist, suite green per orchestrator (not re-run)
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
covered_digest: "v4:sha256:57d64ea11e7fab312eab4e1b0431f5c87c9f09b1ebb2a7d523faa8e9b0406159"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "SC4: `wsx rm <branch>` ... so the worktree and branch are removed (run from inside the branch's own worktree)"
    status: partial
    reason: "Review finding CR-01, reproduced by the verifier: run from inside .worktrees/<branch>, rm removes the worktree, then the branch and record deletes run with cwd = the removed worktree and fail; exit 6, refs/heads/<branch> and refs/wsx/new/<branch> left behind. Control: the same rm from the main worktree then removes both and exits 0."
    artifacts:
      - path: "src/worktree/rm.rs"
        issue: "lines 264-275: after worktree_remove, repo.delete_ref runs in repo.worktree(), the directory just removed; no up-front refusal when cwd is inside the holder"
      - path: "src/git/merge.rs"
        issue: "delete_ref (line 245) takes its cwd from self.worktree() with no override"
    missing:
      - "Run the post-removal ref deletes in a surviving directory (the main worktree path rm already holds, or the common git dir), or refuse up front when the current directory is inside the branch's worktree"
      - "Contract test running wsx rm with the branch's worktree as the current directory"
  - truth: "SC4: A squash-merged PR counts as landed, so the worktree and branch are removed (branch fast-forwarded by wsx update onto a plain workspace commit)"
    status: partial
    reason: "Review finding WR-03, reproduced by the verifier: new feat; plain non-personal commit x.txt on the workspace branch; wsx update feat (fast-forwarded); commit b.txt on feat; land; squash b.txt onto origin develop; sync; wsx rm feat exits 1 not_landed naming x.txt, which is not feat's own change. Only escape is --force, which then lists x.txt as discarded. Control: the merge-based update variant (contract::rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature) passes."
    artifacts:
      - path: "src/worktree/landed.rs"
        issue: "absorbed (about lines 165-185) treats only first-parent merges as absorbed, so a workspace commit reached by a fast-forward counts as the branch's own; the record stays at the original fork"
    missing:
      - "Treat the newest first-parent commit that is also on the workspace first-parent line as absorbed, or advance the record when update/new fast-forwards a branch with no own commits"
      - "Unit test like squash_after_a_fast_forward_update_is_content with a plain (non-merge) workspace tip"
deferred:
  - truth: "WTREE-05: wsx cut records cut source tip, PR branch and replay mapping under refs/wsx/"
    addressed_in: "Phase 9"
    evidence: "Phase 9 SC5: 'The cut records its source tip, PR branch and replay mapping under refs/wsx/'"
  - truth: "WTREE-05: the guard identifies branches by refs/wsx records"
    addressed_in: "Phase 11"
    evidence: "GUARD-04 (Phase 11): 'branches recorded as created by wsx new (WTREE-05) ... PR branches are identified by their cut record'"
  - truth: "WTREE-05: status identifies branches by refs/wsx records"
    addressed_in: "Phase 13"
    evidence: "STAT-01, STAT-02 mapped to Phase 13"
---

# Phase 8: Worktree lifecycle Verification Report

**Phase Goal:** A user can run the whole new → update → land → rm loop on feature worktrees branched from the workspace branch, with no orchestrator
**Verified:** 2026-12-09T00:45:00Z
**Status:** gaps_found
**Re-verification:** No — initial verification

The loop works end to end from the main worktree (contract::rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature drives new → update → land → squash → sync → rm through the binary and passes). Two reproduced defects break the rm step on ordinary paths: run from inside the branch's own worktree (CR-01), and after a fast-forward update over a plain workspace commit (WR-03). Both were open in 08-REVIEW-DISPOSITION.md; neither is covered by a later phase.

## Goal Achievement

### Observable Truths (roadmap success criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `wsx new` syncs first (refusal reported, `--no-sync` skips), creates branch from workspace tip, worktree at `wsx.worktreeDir/<branch>` as given, matches phase-worktree.sh outcome minus ROADMAP, refuses with no personal path, reads no planning file | ✓ VERIFIED | Ran: contract::new_continues_after_a_sync_refusal, contract::new_refuses_a_workspace_with_only_builtins, contract::new_proceeds_with_one_tracked_personal_file, worktree::no_gsd_repo::rust, worktree::self_test::rust, worktree::fork_layout::rust (oracle-compared) — all exit 0. `worktree_path` in src/worktree/mod.rs joins main root + worktreeDir + branch bytes. |
| 2 | Re-run reports path, exit 0, ff only without own commits; existing branch attached; `wsx update` merges, leaves conflict state | ✓ VERIFIED | Ran: contract::new_rerun_fast_forwards_a_branch_without_own_commits, contract::new_attaches_an_existing_branch_without_a_worktree, contract::update_leaves_a_conflict_in_the_branch_worktree — exit 0 |
| 3 | `wsx land` merges a branch made before the last sync with `--no-ff` + fixed message; refuses a branch with no workspace-only base | ✓ VERIFIED | land.rs:220-227 merge-base --all + first_commit_not_in(integration). Ran: contract::land_merges_a_branch_made_before_the_last_sync, contract::land_refuses_a_branch_made_from_the_integration_branch, contract::land_leaves_a_conflict_in_the_workspace_worktree, contract::land_aborts_its_own_conflict_when_run_elsewhere — exit 0 |
| 4 | `wsx rm` refuses dirty / not merged / not landed; squash-merged PR counts as landed so worktree and branch are removed; `--force` overrides and prints discards | ✗ PARTIAL (gap) | Refusals and --force verified (ran rm_refuses_untracked_files, rm_refuses_a_branch_not_merged_into_the_workspace, rm_refuses_a_branch_whose_change_has_not_landed, rm_force_removes_an_unlanded_branch, worktree::rm_after_squash_merge::rust — exit 0). Removal fails in two reproduced cases: CR-01 (from inside the worktree: worktree gone, branch + record kept, exit 6) and WR-03 (after ff update over a plain workspace commit: false not_landed). |
| 5 | `wsx new` records origin under refs/wsx/; unrecorded same-pattern branch not wsx-made; recorded workspace/ or personal/ branch not a candidate | ✓ VERIFIED | Ran: contract::rm_refuses_an_unrecorded_branch, contract::new_under_workspace_is_not_a_candidate, contract::check_skips_a_recorded_workspace_branch — exit 0 |

**Score:** 4/5 roadmap truths verified (0 present, behavior-unverified)

**Plan must_haves:** 68 distinct test names cited across the 11 plans' truths all appear in `cargo nextest list` (control: a nonexistent name is absent); orchestrator reports `scripts/check.sh all` green at 4aa96c8. The verifier ran 25 named tests individually (one per command), all exit 0; a no-match filter control exits 4.

**Backstop truths:**
- 08-04 D-09 reading of WTREE-02 (built-ins do not count): owner confirmed "keep" on 2026-12-08 (operator memory wsx-phase-8-followups); behaviour covered by both directions (only-builtins refuses, one tracked file proceeds), both run green. Confirmation is not yet recorded on D-09 in 08-CONTEXT.md (owner's own follow-up).
- 08-09 whitespace-only difference still landed: patches.rs uses `git patch-id --stable` over plumbing `diff-tree -p`; worktree::landed::tests::a_whitespace_only_difference_is_still_landed run green.

**Prohibitions (all `verification: test`):** each has wired enforcement that ran green — no stdin/push: children get null stdin (git::spawn::tests::children_get_null_stdin), stdin read only by the pre-push guard path, no `push` argv in src/; no conflict resolution: update/land conflict tests above; rm never deletes work without --force: the rm refusal tests above; landed never counts an unlanded own change: worktree::landed::tests::half_landed_is_not_landed.

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | WTREE-05 cut records (source tip, PR branch, replay mapping) | Phase 9 | SC5 |
| 2 | WTREE-05 guard identifies by records | Phase 11 | GUARD-04 |
| 3 | WTREE-05 status identifies by records | Phase 13 | STAT-01/02 |

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| src/worktree/{new,update,land,rm,landed,report,mod}.rs | ✓ VERIFIED | Substantive (3153 lines incl. tests); wired via src/cli/mod.rs new_here/update_here/land_here/rm_here and src/cli/commands.rs entries |
| docs/json/{new,update,land,rm}.v1.schema.json | ✓ VERIFIED | Present; pinned in SCHEMA_PINS (tests/harness/contract.rs:2225-2228) |
| docs/worktree.md, docs/exit-codes.md, docs/json/README.md | ✓ VERIFIED | Present, changed in phase |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| cli rm_here | worktree::rm::run | WIRED | src/cli/mod.rs:613-621 |
| rm::run | landed::check | WIRED | rm.rs:243 |
| rm::run | Repo::delete_ref | WIRED, defective | cwd = discovered worktree, removed first (CR-01) |
| land::run / update::run | sync::merge (extracted merge step) | WIRED | land.rs:234 |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Full loop from main worktree | check.sh test contract::rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature | 1 passed | ✓ PASS |
| rm from inside the branch worktree | scratch repo: new, land, squash upstream, sync, `cd .worktrees/feat && wsx rm feat` | exit 6, canonicalize error; refs/heads/feat and refs/wsx/new/feat remain; worktree gone. Control from main: removed, exit 0 | ✗ FAIL |
| rm after ff update over plain workspace commit | scratch repo per WR-03 | exit 1 not_landed naming x.txt (not the branch's own change) | ✗ FAIL |

Scratch repos were under ~/.cache and removed after each run.

### Probe Execution

No probes declared; none under scripts/*/tests/probe-*.sh. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|------------|--------|----------|
| WTREE-01 | 08-04, 08-05 | ✓ SATISFIED | SC1 tests |
| WTREE-02 | 08-04 | ✓ SATISFIED | only-builtins refuses / one tracked file proceeds (D-09, owner-confirmed reading) |
| WTREE-03 | 08-06, 08-07 | ✓ SATISFIED | SC2 tests |
| WTREE-04 | 08-09, 08-10, 08-11 | ✗ PARTIAL | Ticked [x] in REQUIREMENTS.md during 08-09 before rm existed; rm now exists and its refusals and --force hold, but "Then it removes the worktree and branch" fails in the CR-01 and WR-03 cases. The [x] is premature until those close. |
| WTREE-05 | 08-03..08-06, 08-10, 08-11 | ✓ SATISFIED (phase 8 part) | new records, rm acts only on records; cut/guard/status parts deferred (above) |
| WTREE-06 | 08-08 | ✓ SATISFIED | SC3 tests |
| CONF-06 | 08-04, 08-06 | ✓ SATISFIED | worktree_path uses branch bytes as given; new_keeps_a_non_utf8_branch_name_byte_for_byte listed |

No orphaned requirements: REQUIREMENTS.md maps exactly these seven IDs to Phase 8. Plans 08-01/08-02 carry issue refs #42-#44 (operator scope additions), not requirement IDs.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| (phase-changed files) | - | TBD/FIXME/XXX/TODO/HACK/todo!/unimplemented! | none found | rg over all 36 changed non-planning files, positive control matched |
| src/model/mod.rs | ~560 | WR-04: a record hiding the only inferred workspace candidate makes resolve NotConfigured, so the pre-push guard exits 0 unchecked (not reproduced by verifier; needs a stale record on a hand-recreated workspace/* branch with no wsx.sourceBranch) | ⚠️ Warning | Guard silently off in that edge case; check fails closed, guard does not |
| src/worktree/update.rs | 187-192 | WR-01: untracked file blocking ff reported exit 6 git_failed instead of a refusal | ⚠️ Warning | Wrong exit class, no data loss |
| src/worktree/rm.rs | - | WR-02: worktree directory gone → exit 6 instead of a refusal with a fix | ⚠️ Warning | Unhelpful error |
| src/worktree/report.rs | - | WR-05: rm --force prints commit subjects unquoted to stderr | ⚠️ Warning | Control bytes reach terminal |

### Human Verification Required

None.

### Gaps Summary

One root area: the final rm step of the loop. CR-01 is a cwd bug (ref deletes run in the directory rm just removed), partially destructive and natural to hit since users finish a branch from inside its worktree; recovery is re-running rm from the main worktree. WR-03 is a landed-check precision bug (fast-forwarded workspace commits counted as the branch's own), a false refusal whose only escape is --force with a misleading discard list. Both are small, targeted fixes with a named test each; neither is scheduled in a later phase. WTREE-04's [x] in REQUIREMENTS.md should follow their closure.

---

_Verified: 2026-12-09T00:45:00Z_
_Verifier: Claude (gsd-verifier)_
