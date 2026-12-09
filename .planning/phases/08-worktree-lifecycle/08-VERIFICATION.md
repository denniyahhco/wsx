---
phase: 08-worktree-lifecycle
verified: 2026-12-09T20:19:10Z
status: gaps_found
score: 4/5 roadmap success criteria verified (SC4 partial: issue 50's land-then-update and land-then-re-run paths closed; CR-02 measured open against SC4's refusal clause)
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
  - .planning/phases/08-worktree-lifecycle/08-13-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-13-SUMMARY.md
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
covered_digest: "v4:sha256:58995133054474ac8c42002f5afff31b0221b6163c3075cf0de3245d92da5f9b"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: "4/5 roadmap success criteria verified (SC4 partial: CR-01 and WR-03 closed, issue 50 open against SC4's refusal clause)"
  gaps_closed:
    - "SC4 / issue 50 as filed: after wsx new, own commit, wsx land, then wsx update (and land again) or a wsx new re-run, wsx rm refuses not_landed naming exactly src/n.txt, and removes the branch once the change is squash-landed upstream"
  gaps_remaining:
    - "SC4 refusal clause: wsx rm still removes a branch whose change is not on origin/develop, without --force, when only a later commit of it landed (CR-02; same issue-50 class, different order)"
  regressions: []
gaps:
  - truth: "SC4: `wsx rm <branch>` refuses a branch whose non-personal changes have not landed on the integration branch (history: wsx new, own commit A, wsx land, wsx update, own commit B, wsx land, only B squash-landed on origin/develop, wsx sync)"
    status: failed
    reason: "CR-02, measured through the real wsx binary by a scratch contract test (removed after the run). Subject (A = src/n.txt, B = src/b.txt, only B squash-landed upstream and synced): wsx update outcome merged, then wsx rm exit 0, outcome removed, landed squash, discarded {}, refs/heads/feature/x gone, without --force, while src/n.txt is not on origin/develop. Negative control, same history with neither A nor B upstream: wsx rm exit 1, outcome refused, landed null, refusal not_landed with paths [src/b.txt, src/n.txt], branch kept. Mechanism (landed.rs check, 107-111, with absorbed 187-220): under D-31 update makes U = merge(A, L1), whose workspace-line parent L1 is the wsx land merge that already contains A; absorbed records L1 in entries, so last_fork = L1; patch_id_of(L1, tip, [src/b.txt, src/n.txt]) covers only B's change, which equals the upstream squash commit's patch-id, so the squash step returns Landed::Squash although differing still names src/n.txt. This also violates the 08-13 test-tier prohibition 'wsx rm never deletes a branch whose own non-personal change is not on the integration ref without --force, in particular after wsx land followed by wsx update'. Not introduced from nothing by 08-13: before 08-13 the same history was removed through issue 50's no_changes; 08-13 narrowed the class but did not close it. No later phase covers it."
    artifacts:
      - path: "src/worktree/landed.rs"
        issue: "check takes the squash base from absorbed.entries.first() (108); under D-31 that entry can be a wsx land merge reachable from own commits, so the base already holds part of the branch's own change"
    missing:
      - "The squash step uses an absorbed entry as its base only when no own commit is reachable from it (else the next entry, else the fork), or an equivalent rule that cannot hide an own commit below the base"
      - "Unit test beside half_landed_is_not_landed: own c1, workspace_lands_feat, update, own c2, workspace_lands_feat, integration given only c2's patch: not_landed naming c1's path; control with the combined squash: squash or content"
      - "Contract test for the wsx-only order: new, A, land, update, B, land, only B squash-landed and synced: wsx rm exits 1, not_landed with paths exactly [src/n.txt], branch kept; positive control with A and B squash-landed: removed"
      - "A GitHub issue for CR-02 with attribution (issue 50 is marked closed by 3e93062's body when it reaches the default branch, but this residue is the same class)"
---

# Phase 8: Worktree lifecycle Verification Report

**Phase Goal:** A user can run the whole new → update → land → rm loop on feature worktrees branched from the workspace branch, with no orchestrator
**Verified:** 2026-12-09T20:19:10Z
**Status:** gaps_found
**Re-verification:** Yes — after gap closure (plan 08-13, GitHub issue 50)

Issue 50 as filed is closed: every 08-13 closing test and control ran green here by name. One SC4 gap remains, and it was measured, not read: in the order new → A → land → update → B → land with only B squash-landed upstream, `wsx rm` removes the branch without `--force` (exit 0, landed `squash`) while A's change is not on origin/develop. The same history with nothing upstream refuses, so the defect is the squash step, not the harness.

## Goal Achievement

### Observable Truths (roadmap success criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `wsx new` syncs first, creates branch + worktree under `wsx.worktreeDir` as given, refuses with no personal path, reads no planning file | ✓ VERIFIED (regression) | Ran: contract::new_continues_after_a_sync_refusal, contract::new_refuses_a_workspace_with_only_builtins — exit 0 |
| 2 | Re-run reports path, ff only without own commits; existing branch attached; `wsx update` merges, leaves conflict | ✓ VERIFIED | 08-13 narrows "no commits of its own" to tip == record (D-31): update.rs:194-196, new.rs:330. Ran: new_rerun_fast_forwards_a_branch_without_own_commits, new_rerun_leaves_a_branch_the_workspace_already_contains, update_merges_a_branch_the_workspace_already_contains, update_fast_forwards_a_branch_without_own_commits, new_attaches_an_existing_branch_without_a_worktree, update_leaves_a_conflict_in_the_branch_worktree — exit 0 |
| 3 | `wsx land` `--no-ff` merges a branch made before the last sync; refuses one with no workspace-only base | ✓ VERIFIED (regression) | Ran: land_merges_a_branch_made_before_the_last_sync, land_refuses_a_branch_made_from_the_integration_branch — exit 0; land.rs unchanged by 08-13 |
| 4 | `wsx rm` refuses dirty / not merged / not landed; squash-merged PR counts as landed so worktree and branch are removed; `--force` overrides and prints discards | ✗ PARTIAL (gap) | Issue 50's paths now refuse and remove correctly (9 closing contract tests green). Refusal clause still fails for CR-02, measured: rm exit 0, removed, landed squash, with src/n.txt not upstream; control refuses |
| 5 | `wsx new` records origin under refs/wsx/; unrecorded branch not wsx-made; recorded workspace/ branch not a candidate | ✓ VERIFIED (regression) | Ran: rm_refuses_an_unrecorded_branch, new_under_workspace_is_not_a_candidate, update_writes_no_record_for_an_unrecorded_branch, new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to — exit 0 |

**Score:** 4/5 roadmap truths verified (0 present, behavior-unverified)

### 08-13 plan must-haves

| Must-have | Status | Evidence |
|-----------|--------|----------|
| D-31 gate on update (merged, parents tip then workspace, record unchanged) | ✓ VERIFIED | update_merges_a_branch_the_workspace_already_contains exit 0; RED log 08-13-red1.log shows the rm test failing before the fix |
| Update path refusal (not_merged, then not_landed exactly [src/n.txt]) | ✓ VERIFIED | rm_refuses_a_branch_whose_update_merge_is_not_in_the_workspace, rm_refuses_an_unlanded_change_after_land_update_and_land exit 0 |
| Update path removal after squash | ✓ VERIFIED | rm_removes_a_squash_landed_branch_after_land_update_and_land exit 0 |
| New re-run path (started, refusal, removal) | ✓ VERIFIED | new_rerun_leaves_..., rm_refuses_an_unlanded_change_after_land_and_a_new_rerun, rm_removes_a_squash_landed_branch_after_land_and_a_new_rerun exit 0 |
| Sibling cut from the same workspace commit | ✓ VERIFIED | rm_names_only_its_own_path_beside_..., rm_removes_a_squash_landed_branch_beside_... exit 0 |
| Landed rule unit tests and whole-merge control | ✓ VERIFIED | the three new landed::tests, squash_after_a_fast_forward_update_is_content, half_landed_is_not_landed exit 0 |
| The two changed 08-12 by-hand tests | ✓ VERIFIED | update_keeps_the_record_..., new_rerun_keeps_the_record_... exit 0 |
| Controls (record moves with ff; unrecorded rule) | ✓ VERIFIED | the six named controls exit 0 |
| Gates at the last code commit | ✓ VERIFIED | 08-13-all.log and 08-13-container.log end `==> check.sh: all OK`, written after f48437e; `git diff --quiet f48437e HEAD -- src tests docs Cargo.toml Cargo.lock scripts` exit 0 |
| Prohibition: rm never deletes an unlanded change without --force, after land then update | ✗ FAILED (test-tier) | Counterexample measured (CR-02 subject above). The named tests prove the issue-50 orders only, not the class |
| Prohibition: update / re-run never fast-forward a recorded branch whose tip differs from its record | ✓ VERIFIED | update.rs:194-196 `record.is_none_or(\|r\| r == &previous_tip)`; new.rs:330 `fork == tip`; the two gate tests above exercise it |

### CR-02 measurement (through the real binary)

Scratch contract test appended to tests/harness/contract.rs, run one per command with `scripts/check.sh test -E 'test(=…)'`, then the file restored (`git diff --quiet HEAD -- tests src` exit 0) and the logs deleted.

| Case | History | update outcome | rm exit | rm outcome | landed | branch ref after |
|------|---------|----------------|---------|------------|--------|------------------|
| Subject | new, A (src/n.txt), land, update, B (src/b.txt), land, only B squash-landed upstream, sync | merged | 0 | removed | squash | gone |
| Negative control | same, nothing upstream, sync | merged | 1 | refused, not_landed [src/b.txt, src/n.txt] | null | kept |

### Review warnings judged against SC4 / SC5

| Item | Verdict | Reasoning |
|------|---------|-----------|
| CR-02 | ✗ GAP in SC4 | Measured above. Only wsx commands in an ordinary order (land intermediate work, update, keep working, land, upstream takes the later commit first). Unsafe direction: deletion without `--force` of a branch whose change is not on the integration branch. |
| WR-07 (update-merge rule also applies when the fork is the integration merge base) | ⚠️ Follow-up, not a gap | It can only add own commits (workspace commits below the cut). Every landed step is conjunctive over own paths and commits, and the added commits are reachable from the squash base, so the squash patch is unchanged: the effect is a false `not_landed` naming workspace paths (recorded branch whose record is not an ancestor, e.g. after a rebase) or an over-long D-17 discarded list under `rm --force` on an unrecorded branch. Both fail safe; nothing discarded goes unlisted. It does contradict 08-13's "unrecorded path unchanged" claim and has no test. Not reproduced; reasoned from landed.rs:91-95, 187-220. |
| WR-08 (git-made branch, landed, then attached by `wsx new`) | ⚠️ Follow-up needing an operator decision, not a phase-8 gap | Traced: attach on an unrecorded branch writes the record at `merge-base(tip, workspace)` (new.rs:280-288, 407-415), which is the tip once `wsx land` has merged it, so rm finds no own commits and removes it as `no_changes` without `--force`. Unsafe direction, but it needs a branch created outside wsx and landed before wsx ever recorded it (SC5's not-wsx-made class), and every remedy changes D-04/D-31, owner decisions. Not reproduced through the binary. No issue filed. |
| WR-03 path 1, WR-06 | ⚠️ Follow-up (unchanged verdict) | Still false refusals with a `--force` escape; D-31 makes them permanent for that branch (review). |

### Required Artifacts (08-13)

| Artifact | Status | Details |
|----------|--------|---------|
| src/worktree/landed.rs | ✓ VERIFIED | `Absorbed { entries, whole, brought }`, `commits_not_on` per update-merge parent; the three unit tests present and run |
| src/worktree/update.rs | ✓ VERIFIED | record read before the gate; ff only when no record or tip == record |
| src/worktree/new.rs | ✓ VERIFIED | existing(): ff only when fork == tip, else Started |
| tests/harness/contract.rs | ✓ VERIFIED | closing tests and helpers present and run |
| docs/worktree.md | ✓ VERIFIED | "A recorded branch whose tip is not its record" at lines 41 and 69 |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| update.rs | sync::merge (--no-ff) | WIRED | non-ff arm, update.rs:206 |
| update.rs | advance_record | WIRED | ff arm, update.rs:197-199 |
| landed.rs | patches.rs commits_not_on | WIRED | absorbed, per workspace-line parent |
| rm.rs | landed::check | WIRED | unchanged; CR-02 lies inside check's squash step |

### Behavioral Spot-Checks

32 named tests (16 closing tests and controls of 08-13, the 6 plan controls, the 2 closing tests of 08-12, 8 regression tests for SC1/2/3/5), each its own `scripts/check.sh test -E 'test(=…)'` run: all exit 0, each "1 test run: 1 passed". No-match control `contract::no_such_test_name_control_verifier` exit 4, 0 tests run. Full suite not re-run (gate logs above cover HEAD's code).

### Probe Execution

No probes declared; none under scripts/*/tests/probe-*.sh. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|------------|--------|----------|
| WTREE-01 | 08-04, 08-05 | ✓ SATISFIED | SC1 tests |
| WTREE-02 | 08-04 | ✓ SATISFIED | only-builtins refuses |
| WTREE-03 | 08-06, 08-07, 08-12, 08-13 | ✓ SATISFIED | SC2 tests; D-31 is the owner's reading of "no commits of its own" |
| WTREE-04 | 08-09..08-13 | ✗ PARTIAL | "every non-personal change has landed" violated by CR-02. The [x] in REQUIREMENTS.md stays premature |
| WTREE-05 | 08-03..08-06, 08-10..08-13 | ✓ SATISFIED (phase 8 part) | records written/moved only per D-04/D-30/D-31 |
| WTREE-06 | 08-08 | ✓ SATISFIED | SC3 tests |
| CONF-06 | 08-04, 08-06 | ✓ SATISFIED | unchanged |

No orphaned requirements: REQUIREMENTS.md maps exactly these seven IDs to Phase 8.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| 08-13 added lines (e1cd369..f48437e, src tests docs) | - | TBD/FIXME/XXX/TODO/HACK/todo!/unimplemented! | none found | rg exit 1; positive control matched |
| src/worktree/landed.rs | 108 | squash base can hide own commits (CR-02) | 🛑 Blocker | the gap above |
| WR-01, WR-02, WR-04, WR-05, WR-06, WR-07, WR-08, IN-01..IN-04 | - | open in 08-REVIEW-DISPOSITION.md | ⚠️ Warning / ℹ️ Info | follow-ups |

### Human Verification Required

None.

### Gaps Summary

One gap, in SC4's refusal clause: CR-02. With only wsx commands, landing intermediate work, updating, adding a later commit and landing again, then having only the later commit reach origin/develop, `wsx rm` deletes the branch as `squash` although the first commit's change is not upstream. The cause is the squash step's base: under D-31 the newest absorbed entry can be a `wsx land` merge that already holds the branch's own earlier commit. It is a residue of issue 50's class (before 08-13 the same history was removed as `no_changes`), not covered by any later phase. WR-07 fails safe and is a follow-up. WR-08 fails unsafe but starts from a branch wsx never made and needs an owner decision on D-04/D-31; it is a follow-up for the operator, not a gap closure the planner can make alone.

---

_Verified: 2026-12-09T20:19:10Z_
_Verifier: Claude (gsd-verifier)_
