---
phase: 08-worktree-lifecycle
verified: 2026-12-09T21:03:42Z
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
covered_digest: "v4:sha256:7ef58dca1fc39a20c3bceb092d681d1f0a34a735b8010b5353683ef499d72ffd"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: "4/5 roadmap success criteria verified (SC4 partial: issue 50's land-then-update and land-then-re-run paths closed; CR-02 measured open against SC4's refusal clause)"
  gaps_closed:
    - "SC4 refusal clause / CR-02 (GitHub issue 51): after wsx new, own commit A (src/n.txt), wsx land, wsx update, own commit B (src/b.txt), wsx land, with only B squash-landed on origin/develop and synced, wsx rm now exits 1, not_landed naming exactly [src/n.txt], branch, record and worktree kept; with A and B squash-landed it removes the branch"
  gaps_remaining: []
  regressions: []
---

# Phase 8: Worktree lifecycle Verification Report

**Phase Goal:** A user can run the whole new → update → land → rm loop on feature worktrees branched from the workspace branch, with no orchestrator
**Verified:** 2026-12-09T21:03:42Z
**Status:** passed
**Re-verification:** Yes — after gap closure (plan 08-14, CR-02, GitHub issue 51)

CR-02 is closed, measured through the real wsx binary: the history that `wsx rm` removed at the last verification (exit 0, landed `squash`) now refuses `not_landed` naming exactly `src/n.txt` and keeps the branch, while the same history with both changes squash-landed is removed. A third binary case shows the squash step itself still accepts a true squash after land and update. WR-09 (a false refusal after a sibling edits the same file) is fail-safe, pre-existing and has a `--force` escape: a follow-up, not a gap.

## Goal Achievement

### Observable Truths (roadmap success criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `wsx new` syncs first, creates branch + worktree under `wsx.worktreeDir` as given, refuses with no personal path, reads no planning file | ✓ VERIFIED (regression) | No src/tests/docs/Cargo/scripts change since dc698e8 (`git diff --quiet dc698e8 HEAD -- …` exit 0); full gate at dc698e8 green (below). Previous verification ran the SC1 tests by name |
| 2 | Re-run reports path, ff only without own commits; existing branch attached; `wsx update` merges, leaves conflict | ✓ VERIFIED (regression) | update.rs, new.rs untouched by 08-14 (08-14 scope fence and diff above); full gate green |
| 3 | `wsx land` `--no-ff` merges a branch made before the last sync; refuses one with no workspace-only base | ✓ VERIFIED (regression) | land.rs untouched by 08-14; full gate green |
| 4 | `wsx rm` refuses dirty / not merged / not landed; squash-merged PR counts as landed so worktree and branch are removed; `--force` overrides and prints discards | ✓ VERIFIED | CR-02 measured closed through the binary (table below). landed.rs:111 calls `squash_base` (137-152): newest absorbed entry reaching no own commit, else fork. Closing tests, controls and sweeps run by name, all green |
| 5 | `wsx new` records origin under refs/wsx/; unrecorded branch not wsx-made; recorded workspace/ branch not a candidate | ✓ VERIFIED (regression) | records code untouched by 08-14; full gate green |

**Score:** 5/5 roadmap truths verified (0 present, behavior-unverified)

### 08-14 plan must-haves

| Must-have | Status | Evidence |
|-----------|--------|----------|
| Binary subject: only B squash-landed → rm exit 1, not_landed exactly [src/n.txt], branch/record/worktree kept | ✓ VERIFIED | contract::rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed exit 0; independently reproduced by the verifier's scratch test (below) |
| Binary positive control: A and B squash-landed → removed, landed content, all gone | ✓ VERIFIED | contract::rm_removes_a_branch_whose_earlier_and_later_changes_are_squash_landed exit 0 |
| Squash base never an entry reaching an own commit (unit subject → (not_landed, [a.txt])) | ✓ VERIFIED | worktree::landed::tests::squash_of_only_the_change_after_a_land_and_an_update_is_not_landed exit 0; RED (squash, []) recorded in 08-14-SUMMARY and target/gsd/08-14-red-evidence.json |
| Unit control: combined squash → (content, []) | ✓ VERIFIED | worktree::landed::tests::squash_of_both_changes_around_a_land_and_an_update_is_content exit 0 |
| Search reaches an older entry → (squash, []) | ✓ VERIFIED | worktree::landed::tests::squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash exit 0; mutations (a)/(b) red per SUMMARY (not re-run here) |
| Controls by count: 21 landed tests, 30 contract::rm_ tests | ✓ VERIFIED | `-E 'test(/^worktree::landed::tests::/)'` 21 run, 21 passed; `-E 'test(/^contract::rm_/)'` 30 run, 30 passed |
| Issue with Attribution before fix; fix body closes it; gates at last commit | ✓ VERIFIED | `gh issue view 51`: OPEN (closes when b105253 reaches the default branch); 08-14-all.log and 08-14-container.log written 15:52/15:54 after dc698e8 (15:46), both end `==> check.sh: all OK`, 1475 run, 1475 passed |
| Prohibition (test-tier): rm never removes without --force when the earlier change came in through land before an update and only the later one is upstream | ✓ VERIFIED | Wired enforcement: the closing contract test above, RED before fix, green now; verifier's binary subject |
| Prohibition (test-tier): squash step never bases on an absorbed commit reaching an own commit | ✓ VERIFIED | Wired enforcement: unit subject above plus mutation (b) evidence in SUMMARY |

### CR-02 measurement (through the real binary)

Three scratch contract tests appended to tests/harness/contract.rs (fixtures under `CARGO_TARGET_TMPDIR`, i.e. target/tmp), each run alone with `scripts/check.sh test -E 'test(=contract::…)'`; then the file was restored (`git diff --quiet HEAD -- tests src` exit 0) and the logs under target/gsd/verify-0814 deleted. Name-filter control: the first attempt used a wrong path prefix and exited 4 with 0 tests run, so a wrong name cannot pass.

| Case | History | rm exit | rm result | branch/record/worktree | Status |
|------|---------|---------|-----------|------------------------|--------|
| Subject | new, A (src/n.txt), land, update (merged), B (src/b.txt), land, only B squash-landed upstream, sync | 1 | refused, not_landed, paths exactly [src/n.txt] | kept | ✓ PASS (was exit 0, removed, landed squash before 08-14) |
| Positive control | same, A and B squash-landed in one commit, sync | 0 | removed | gone | ✓ PASS |
| Squash-step control (IN-07) | as positive control, then origin/develop edits src/n.txt again, sync | 0 | removed, landed squash | gone | ✓ PASS |

The subject and positive control give opposite verdicts on the same history, so the refusal is the landed rule, not the harness. The third case reaches the squash step (content fails because n.txt differs upstream), showing `squash_base` does not refuse a true squash after land and update.

### Review warnings judged against SC4 / SC5

| Item | Verdict | Reasoning |
|------|---------|-----------|
| CR-02 | ✓ Closed | Measured above. |
| WR-09 (land, sibling lands an edit to the same file, update, c2, upstream squash of c1+c2 only → refuses `not_landed`) | ⚠️ Follow-up, not a gap | Fail-safe direction: a false refusal, with `--force` the documented escape; it never deletes unlanded work, which is SC4's safety clause. Pre-existing: the review's plumbing simulation shows the pre-fix base refuses too, so 08-14 did not introduce it. SC4's removal clause holds for the measured squash flows (three binary cases above, 30 rm contract tests). It does fall short of D-22's promise for this shape (the sibling's edit is outside the squashed hunk), so it deserves an issue and a test. Reasoned, not measured by the verifier: once the sibling's change also reaches origin/develop the content step should match and rm remove without `--force`, so the refusal is usually transient. Not reproduced through the binary. No issue filed yet. |
| WR-07 (update-merge rule also applies on unrecorded / fallback-fork paths) | ⚠️ Follow-up (unchanged) | Can only add own commits; every landed step is conjunctive, so the effect is a false `not_landed` or an over-long `--force` discarded list; both fail safe. 08-14 adds one more refuse-only effect (the squash_base scan skips such entries). |
| WR-08 (git-made branch, landed, then attached by `wsx new` → removed as `no_changes`) | ⚠️ Follow-up needing an operator decision (unchanged) | Unsafe direction, but starts from a branch wsx never made (SC5's not-wsx-made class) and every remedy changes D-04/D-31, owner decisions. Untouched by 08-14. |
| WR-01..WR-06, IN-01..IN-04, IN-06, IN-07 | ⚠️/ℹ️ Follow-ups | Unchanged or new info items; IN-07's missing binary squash-step control was measured green here (third case) but no committed test covers it. |

### Required Artifacts (08-14)

| Artifact | Status | Details |
|----------|--------|---------|
| src/worktree/landed.rs | ✓ VERIFIED | `fn squash_base` (137-152), called by `check` at 111; three unit tests present and run |
| tests/harness/contract.rs | ✓ VERIFIED | closing test (5401), positive control (5414), `LATER_FILE`, `landed_around_an_update`, `squash_lands_upstream_files` |
| docs/worktree.md | ✓ VERIFIED | line 179: "…holds none of its own commits, else its fork" |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| landed.rs `squash_base` | patches.rs `Repo::own_commits` | WIRED | `repo.own_commits(git, entry, slice::from_ref(fork))` per entry |
| landed.rs `check` | `squash_base` | WIRED | base fed to `patch_id_of` (111-112) |
| rm.rs | landed::check | WIRED | unchanged; exercised by the binary measurement |
| contract.rs `squash_lands_upstream` | `squash_lands_upstream_files` | WIRED | delegates with `[RM_FILE]` |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| 08-14 closing tests and controls (9) | `scripts/check.sh test -E 'test(=…)'` one per command: the two contract closing tests, the three new landed unit tests, half_landed_is_not_landed, far_edit_then_squash_after_update_is_squash, rm_refuses_an_unlanded_change_after_land_update_and_land, rm_removes_a_squash_landed_branch_after_land_update_and_land | each exit 0, "1 test run: 1 passed" | ✓ PASS |
| Landed sweep | `-E 'test(/^worktree::landed::tests::/)'` | 21 run, 21 passed | ✓ PASS |
| rm contract sweep | `-E 'test(/^contract::rm_/)'` | 30 run, 30 passed | ✓ PASS |
| Full gate | not re-run; `git diff --quiet dc698e8 HEAD -- src tests docs Cargo.toml Cargo.lock scripts` exit 0, gate logs after dc698e8 | all OK, 1475 passed (host and container) | ✓ PASS |

### Probe Execution

No probes declared; none under scripts/*/tests/probe-*.sh. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|------------|--------|----------|
| WTREE-01 | 08-04, 08-05 | ✓ SATISFIED | SC1 |
| WTREE-02 | 08-04 | ✓ SATISFIED | SC1 only-builtins refusal |
| WTREE-03 | 08-06, 08-07, 08-12, 08-13 | ✓ SATISFIED | SC2; D-31 is the owner's reading of "no commits of its own" |
| WTREE-04 | 08-09..08-14 | ✓ SATISFIED | CR-02 closed (measured); the [x] in REQUIREMENTS.md is now backed |
| WTREE-05 | 08-03..08-06, 08-10..08-13 | ✓ SATISFIED (phase 8 part) | records per D-04/D-30/D-31; `wsx cut` records belong to a later phase |
| WTREE-06 | 08-08 | ✓ SATISFIED | SC3 |
| CONF-06 | 08-04, 08-06 | ✓ SATISFIED | unchanged |

No orphaned requirements: REQUIREMENTS.md maps exactly these seven IDs to Phase 8, and each appears in a plan's `requirements`.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| 08-14 added lines (205d0ef..dc698e8, src tests docs) | - | TBD/FIXME/XXX/TODO/HACK/todo!/unimplemented! | none found | rg exit 1; positive control (`+// TODO x`) matched |
| src/worktree/landed.rs | 74 | unwrapped 122-character doc line (IN-06) | ℹ️ Info | cosmetic |
| WR-01..WR-09, IN-01..IN-04, IN-07 | - | open in 08-REVIEW.md / 08-REVIEW-DISPOSITION.md | ⚠️ Warning / ℹ️ Info | follow-ups, none fails a success criterion |

### Human Verification Required

None.

### Gaps Summary

No gaps. CR-02, the last SC4 gap, is closed and measured through the binary with an opposite-verdict control and a squash-step control. Open follow-ups for the operator's backlog: WR-09 (false refusal, fail-safe, contradicts D-22 for one shape; needs an issue and a test), WR-07 (fail-safe), and WR-08 (unsafe, but outside wsx-made branches and gated on an owner decision about D-04/D-31).

---

_Verified: 2026-12-09T21:03:42Z_
_Verifier: Claude (gsd-verifier)_
