---
phase: 08-worktree-lifecycle
verified: 2026-12-10T03:57:00Z
status: passed
score: 5/5 roadmap success criteria verified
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
  - .planning/phases/08-worktree-lifecycle/08-14-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-14-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-15-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-15-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-16-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-16-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-17-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-17-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-18-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-18-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-19-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-19-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-20-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-20-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-21-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-21-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-22-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-22-SUMMARY.md
  - .planning/phases/08-worktree-lifecycle/08-23-PLAN.md
  - .planning/phases/08-worktree-lifecycle/08-23-SUMMARY.md
  - docs/exit-codes.md
  - docs/json/README.md
  - docs/json/land.v1.schema.json
  - docs/json/new.v1.schema.json
  - docs/json/rm.v1.schema.json
  - docs/json/rm.v2.schema.json
  - docs/json/update.v1.schema.json
  - docs/sync.md
  - docs/worktree.md
  - src/check/mod.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/exit.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/patches.rs
  - src/git/quote.rs
  - src/git/spawn.rs
  - src/git/testing.rs
  - src/git/transaction.rs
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
covered_digest: "v4:sha256:643905e27ba41edd0ffa5dec0814fd13da0f8bc0466a64b54b9d1e7fa4c5bbe2"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: "5/5 roadmap success criteria verified (after 08-14)"
  gaps_closed:
    - "#53 (both lanes): a change made in a merge commit (update conflict resolution) is the branch's own; measured through the binary"
    - "#56 (codex 2): a hand fast-forward onto the land merge no longer hides own commits"
    - "#54 (codex 3, pi 2): a patch-id match counts only with identical diff text (whitespace and path spelling); measured through the binary"
    - "#55 (pi 3): no vacuous commits verdict; merge-landed branch gets landed kind merge (D-32, rm schema v2)"
    - "#57 (codex 4): assume-unchanged / skip-worktree edits refuse dirty_worktree; measured through the binary"
    - "#58 (pi 5): files in a submodule directory refuse dirty_worktree; --force removes an initialised submodule"
    - "#59 (codex 5, pi suspected 1 and 2): rm removes under a prepared ref transaction; switched worktree refuses worktree_changed"
    - "#60 (codex 5): wsx new creates nothing when its record cannot be written"
    - "#61 (pi 4): rm on a gone worktree exits 5 stale_worktree"
    - "#62 (codex 6): new syncs before its refusals; checked_out_elsewhere names the holder"
    - "#63 (codex 7, pi suspected 3): end-to-end squash and no-GSD update tests fail on a broken implementation"
    - "#64 (codex suspected): merge/fast-forward re-reads the holder's branch before and after (D-33)"
  gaps_remaining: []
  regressions: []
---

# Phase 8: Worktree lifecycle Verification Report

**Phase Goal:** A user can run the whole new → update → land → rm loop on feature worktrees branched from the workspace branch, with no orchestrator
**Verified:** 2026-12-10T03:57:00Z at e093880
**Status:** passed
**Re-verification:** Yes — after the cross-AI review gap closure (plans 08-15..08-23, GitHub issues #53-#64, decisions D-32, D-33)

Nothing was found against the goal. Every finding in 08-REVIEWS.md maps to an issue in #53-#64, each closed by a fix commit naming its issue and by tests the verifier saw fail without the fix. The central rm invariant (no removal without `--force` unless every non-personal change the branch made itself is on the integration ref, and no unsaved work deleted) was reproduced through the built binary for #53, #54 and #57: the pre-gap-closure binary (0092e8a) removes in each subject, the HEAD binary refuses, and a control on the HEAD binary removes. Full gate green at HEAD on the host and in the pinned container (1520 run, 1520 passed, 41 skipped; no `#[ignore]` added since 0092e8a).

## Goal Achievement

### Observable Truths (roadmap success criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `wsx new` syncs first, creates branch + worktree under `wsx.worktreeDir`, refuses with no personal path, reads no planning file | ✓ VERIFIED | Full gate green (host + container). 08-19 moves sync before the protected-branch and stale-record refusals (contract::new_syncs_before_refusing_the_workspace_branch, _a_stale_record: fail at 2171ffe, pass at HEAD). 08-21: record in a prepared transaction, nothing created when it is blocked (new_creates_nothing_…, new_attaches_nothing_…: fail with 72016ea reverted) |
| 2 | Re-run reports path, ff only without own commits; existing branch attached; `wsx update` merges, leaves conflict | ✓ VERIFIED | Full gate green; 08-23's holder re-read (D-33) pinned by five tests that fail with a2495c6+7c24e0b reverted; worktree::update_no_gsd_repo and update_fast_forwards_in_a_no_gsd_repo now fail when update does nothing (mutation below) |
| 3 | `wsx land` `--no-ff` merges a branch made before the last sync; refuses one with no workspace-only base | ✓ VERIFIED | Full gate green; land shares 08-23's merge step (contract::update_merges_nothing_into_a_branch_switched_to_before_its_merge fails with the fix reverted) |
| 4 | `wsx rm` refuses dirty / not merged / not landed; squash-merged PR counts as landed; `--force` overrides and prints discards | ✓ VERIFIED | Binary measurements below (#53, #54, #57 with controls and a pre-fix binary); revert table below for every rm finding; full gate green |
| 5 | `wsx new` records origin under refs/wsx/; unrecorded branch not wsx-made; recorded workspace/ branch not a candidate | ✓ VERIFIED | Full gate green; record write now transactional (08-21) |

**Score:** 5/5 roadmap truths verified (0 present, behavior-unverified)

### Central rm invariant, through the built binary

Scratch fixture (bare origin, `develop`, `workspace/dev` with `.planning` personal per `.wsx.conf`, hermetic HOME and git config), driven by a bash script calling the binary. HEAD = `target/debug/wsx` built by the gate at e093880; pre-fix = `cargo build` of `git archive 0092e8a` (last verified commit, before 08-15).

| Case | Sequence | Binary | rm exit / result | branch, record, worktree |
|------|----------|--------|------------------|--------------------------|
| #53 subject | new, feat edits `.planning/p.md`, workspace edits it too, `wsx update` conflicts (exit 1), resolve with workspace side + add `merge-only.txt`, `git merge --continue` (2 parents), `wsx land`; origin lacks merge-only.txt | HEAD | 1, not_landed [merge-only.txt] | kept |
| #53 subject | same | pre-fix | 0, removed, landed no_changes | gone |
| #53 control | same, then origin gains merge-only.txt, `wsx sync` | HEAD | 0, removed, landed content | gone |
| #54 subject | feat sets src/y.txt line 8 to `  h8` (two spaces), land; origin squash sets it to ` h8` (one space), later origin edit to line 1, fetch | HEAD | 1, not_landed [src/y.txt] | kept |
| #54 subject | same | pre-fix | 0, removed, landed squash | gone |
| #54 control | same, origin squash `  h8` (identical text), same later edit | HEAD | 0, removed, landed squash | gone |
| #54 path | feat adds `a b`, land; origin adds `ab` with the same line | HEAD / pre-fix | 1 not_landed [a b] / 0 removed squash | kept / gone |
| #57 subject | new, commit src/n.txt, land, origin gains it, `wsx sync`; `update-index --assume-unchanged src/n.txt`, edit it; `git status --porcelain` empty | HEAD | 1, dirty_worktree [src/n.txt], edit kept on disk | kept |
| #57 subject | same | pre-fix | 0, removed, landed content, edit gone | gone |
| #57 skip-worktree | same with `--skip-worktree` | HEAD / pre-fix | 1 dirty_worktree, edit kept / 0 removed, edit gone | kept / gone |
| #57 control | same landed history, no flag, no edit | HEAD | 0, removed, landed content | gone |

Each subject and its HEAD control give opposite verdicts on the same history, and the pre-fix binary flips each subject, so the refusals come from the fixes, not the fixture. Extra measurement: a flagged file with no edit also refuses (`57flagonly`, exit 1); docs/worktree.md:154-155 documents this ("each counts while it is on disk, edited or not"), fail-safe.

### Every review finding: code plus a test that fails without it

Method: in a scratch `git archive` copy with its own target dir, the fix commits' `src/` diff was reverse-applied at HEAD and each subject test run alone (`cargo nextest run --no-tests=fail -E 'test(=…)'`, exit 100 = failed). Where the reverse patch no longer applied at HEAD (later commits touched the hunk), the subject tests were run at the fix's parent commit instead (the RED test commit). A test reported passing in a copy where the revert failed was discarded as no evidence. All subjects pass at HEAD (full gate).

| Review finding | Issue / plan | Fix commit(s) | Subject tests, run without the fix | Result |
|----------------|--------------|---------------|-------------------------------------|--------|
| Codex 1, pi 1: merge-commit blindness | #53 / 08-15 | 83df2f8 | a_file_added_while_resolving_an_update_conflict_is_not_landed, a_conflict_resolution_combining_both_sides_is_not_landed, a_file_added_in_an_octopus_merge_is_not_landed (at f1e48cd) | 3/3 fail |
| Codex 2: hand fast-forward | #56 / 08-15 | efb282b | a_change_landed_in_the_workspace_then_fast_forwarded_by_hand_is_not_landed, squash_of_a_change_fast_forwarded_by_hand_onto_its_land_is_content, a_sibling_change_fast_forwarded_by_hand_is_not_landed (reverted at HEAD) | 3/3 fail |
| Codex 3, pi 2: patch-id whitespace / path spacing | #54 / 08-16 | 705daf1 | a_whitespace_only_difference_is_not_landed (left ("squash", []), right ("not_landed", ["a.txt"])), a_new_file_matched_only_by_a_differently_spaced_path_is_not_landed, a_rebase_merge_differing_only_in_whitespace_is_not_landed (at 2e1a8bb); control squash_after_an_integration_edit_that_shifts_lines_is_squash passes there | 3/3 fail, control green |
| Pi 3: vacuous commits verdict | #55 / 08-22 | 6a05545 | a_merge_landed_branch_edited_later_on_the_integration_is_merge (reverted at HEAD) | fails |
| Codex 4: assume-unchanged / skip-worktree | #57 / 08-18 | fd6571b | contract::rm_refuses_an_edit_hidden_by_assume_unchanged, _by_skip_worktree (reverted at HEAD) | 2/2 fail |
| Pi 5: submodules | #58 / 08-18 | 71bbec6 | rm_refuses_files_in_an_uninitialised_submodule_directory, rm_refuses_an_initialised_submodule_without_force, rm_force_removes_a_worktree_with_an_initialised_submodule (reverted at HEAD) | 3/3 fail |
| Codex 5: integration ref race, branch-ref lock; pi suspected partial failure | #59 / 08-20 | 70d3d49 | rm_keeps_the_integration_ref_locked_while_it_removes, rm_removes_nothing_when_the_branch_ref_is_locked (at 2dfbcb5) | 2/2 fail |
| Pi suspected: rm worktree path TOCTOU | #59 / 08-20 | e194702 | rm_removes_nothing_when_its_worktree_switches_branch_mid_run (reverted at HEAD) | fails |
| Codex 5: stale record parent leaves branch without record | #60 / 08-21 | 72016ea | new_creates_nothing_when_the_record_ref_is_blocked, new_attaches_nothing_when_the_record_ref_is_blocked (reverted at HEAD) | 2/2 fail |
| Pi 4: prunable worktree raw io error | #61 / 08-19 | fddf2d8 | rm_refuses_a_branch_whose_worktree_directory_is_gone (reverted at HEAD) | fails |
| Codex 6: contract mismatches | #62 / 08-19 | cd2f0bf | rm_reports_the_main_worktree_holding_the_branch, new_syncs_before_refusing_the_workspace_branch, new_syncs_before_refusing_a_stale_record (at 2171ffe) | 3/3 fail |
| Codex 7, pi suspected 3: tests that cannot fail | #63 / 08-17 (test-only) | — | Mutation A (integration patch-ids emptied in landed::check): contract::rm_removes_a_squash_landed_branch_after_a_later_upstream_edit fails; the old contract::rm_removes_a_squash_landed_branch_after_land_update_and_land and worktree::rm_after_squash_merge::rust stay green (why the new test was needed). Mutation B (run_update returns success, prints nothing): worktree::update_no_gsd_repo::rust and update_fast_forwards_in_a_no_gsd_repo::rust fail | new tests bite |
| Codex suspected: concurrent checkout during merge | #64 / 08-23 | a2495c6, 7c24e0b | contract::update_merges_nothing_into_a_branch_switched_to_before_its_merge, sync::tests::merge_names_the_branch_it_found_checked_out_after_the_merge, sync::tests::merge_stopped_on_another_branch_is_unverified_and_left_in_place, contract::update_names_the_branch_it_found_after_its_fast_forward, contract::new_rerun_names_the_branch_it_found_after_its_fast_forward (reverted at HEAD) | 5/5 fail |
| Pi suspected: sync's dirty gate blind to untracked content in a submodule directory | not filed | — | Not a gap: sync's dirty rule (phase 7, D-07/D-12) counts tracked changes only, untracked content never counts, and git merge does not delete untracked files; phase 8's rm, which does delete, now counts it (#58) | ℹ️ by design |

Every fix commit body names its issue; all twelve issues carry `## Attribution` and stay open until the fixes reach the default branch.

### Key decisions honoured

| Decision | Check | Status |
|----------|-------|--------|
| D-32 option A: merge-landed branch edited later → landed `merge`, rm schema v2, v1 kept | landed.rs:139-140 returns `Landed::Merge` when no own or carrying commit is off the integration ref; docs/json/rm.v2.schema.json present, rm.v1 present; binary prints `schema_version` 2 (measurements above) | ✓ |
| D-33 option (a): holder branch re-read before and after the merge | five subject tests above | ✓ |

### Required Artifacts (08-15..08-23)

| Artifact | Status | Details |
|----------|--------|---------|
| src/git/patches.rs | ✓ VERIFIED | own merges via remerge-diff, `Patch` with normalized diff text |
| src/worktree/landed.rs | ✓ VERIFIED | carrying merges in P (check, 108-116), text-confirmed matches (`on_integration`), `Landed::Merge` |
| src/git/worktrees.rs, src/worktree/rm.rs | ✓ VERIFIED | flagged paths and filled gitlinks in the dirt check; stale-worktree refusal; prepared ref transaction with worktree re-check |
| src/git/transaction.rs | ✓ VERIFIED | used by rm (08-20) and new (08-21) |
| src/sync/mod.rs, src/worktree/update.rs, land.rs, new.rs | ✓ VERIFIED | `MergeStep::NotCheckedOut`, `checked_out_at` before and after the child |
| docs/worktree.md, docs/json/rm.v2.schema.json, docs/exit-codes.md | ✓ VERIFIED | dirty-worktree text names flagged files and submodule directories; merge kind; worktree_changed |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| rm.rs | landed::check | WIRED | exercised by every binary measurement above |
| landed.rs | patches.rs own merges / Patch | WIRED | #53 and #54 subjects flip between pre-fix and HEAD binaries |
| rm.rs dirt | worktrees.rs flagged paths / gitlinks | WIRED | #57 subject flips |
| update.rs, land.rs | sync merge step NotCheckedOut | WIRED | #64 subject tests fail with the fix reverted |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Full gate, host | `scripts/check.sh all` at e093880 | fmt, clippy, 1520 run, 1520 passed, 41 skipped; all OK, exit 0 | ✓ PASS |
| Full gate, pinned container | `scripts/check-in-container.sh all` | 1520 run, 1520 passed, 41 skipped; all OK, exit 0 | ✓ PASS |
| Binary measurements | scratch script, 16 runs (10 HEAD, 6 pre-fix) | table above | ✓ PASS |
| Without-fix runs | reverse-applied fixes, parent-commit runs, two mutations | tables above; a wrong name exits 4 with 0 tests (name-filter control seen twice) | ✓ PASS |

### Probe Execution

No probes declared; none under scripts/*/tests/probe-*.sh. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|------------|--------|----------|
| WTREE-01, WTREE-02 | 08-04, 08-05, 08-19, 08-21 | ✓ SATISFIED | SC1 |
| WTREE-03 | 08-06, 08-07, 08-12, 08-13, 08-17, 08-23 | ✓ SATISFIED | SC2 |
| WTREE-04 | 08-09..08-22 | ✓ SATISFIED | SC4, central invariant measured |
| WTREE-05 | 08-03..08-06, 08-10..08-13, 08-21 | ✓ SATISFIED (phase 8 part) | records; `wsx cut` records belong to phase 9 |
| WTREE-06 | 08-08, 08-23 | ✓ SATISFIED | SC3 |

### Anti-Patterns Found

No TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` added in src, tests, docs or scripts since 0092e8a; no `#[ignore]` added or removed.

| Item | Severity | Note |
|------|----------|------|
| 08-REVIEW-DISPOSITION.md lists CR-01 and CR-02 as `open` | ℹ️ Info | Stale GSD record: CR-01 closed in 08-12, CR-02 in 08-14 (previous verification measured it) |
| No GSD code review (`/gsd-code-review`) of the 08-15..08-23 diff exists; 08-REVIEW.md covers 08-14 | ℹ️ Info | The external review before develop is still required by the project rules |
| WR-01, WR-03..WR-09, IN-01..IN-07 from 08-REVIEW.md | ⚠️ Follow-ups (carried) | Judged at the last verification; WR-02 (rm on a gone worktree) is now closed by #61 |

### Human Verification Required

None.

### Gaps Summary

No gaps. All twelve review issues are closed in code, each with tests the verifier saw fail without the fix, and the three requested sequences (#53, #54, #57) were reproduced through the built binary with a control each and a pre-fix binary that removes.

---

_Verified: 2026-12-10T03:57:00Z_
_Verifier: Claude (gsd-verifier)_
