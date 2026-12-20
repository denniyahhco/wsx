---
phase: 12-workspace-initialization
plan: "15"
subsystem: init
tags: [rust, git, init, holder, concurrency, gap-closure, WR-05]

requires:
  - phase: 12-workspace-initialization
    provides: "12-07 holder-path commit (651045a); 12-14 holder undo returning Option<Leftover>"
provides:
  - "Refusal::HolderSwitched { worktree, from, branch, commit, left }, kind holder_switched"
  - "Two holder HEAD reads in apply_in_holder, one before and one after git commit --only"
  - "Test-only Stage::AfterHeadCheck and Stage::AfterHolderCommit injection points"
  - "Leftover::message, shared by commit_failed and holder_switched"
  - "holder_switched in the init.v1 refusal enum (pin 4163e81 in place) and docs/init.md"
affects: [12-verification, init, devflow-json-consumers]

actuals:
  tokens: 8320
  tasks: 2
  commits: 6
plan_head_before: f5d30b4c652ac69cb07a4b7d1a2cd609b84d66b8
plan_head_after: 3a027c6f43124ffde917f24748f155be2821971b

tech-stack:
  added: []
  patterns:
    - "Read the holder's HEAD before and after a commit that git aims at whatever HEAD names"
    - "A refusal never names the workspace tip as init's commit"

key-files:
  created: []
  modified:
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - docs/json/init.v1.schema.json
    - docs/init.md
    - tests/harness/contract.rs
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md

key-decisions:
  - "[auto] HolderSwitched carries the workspace branch (from) and the undo's leftover (left) besides the plan's worktree, branch and commit, so the message can name both branches and report what the undo left (Rule 2; internal enum, JSON emits only kind, message and commit)"
  - "[auto] After the commit, a holder back on the workspace branch still at the revalidated tip refuses holder_switched without a commit and points at git reflog. Without this check it reported hook_changed_commit naming the user's own workspace tip, with advice to revert that commit (Rule 1; one comparison, reversible)"
  - "[auto] A detached-HEAD coverage test added beyond the plan's three, because the must-have truth for a detached holder had no test; the mutation control showed a detached holder otherwise ends in applied with keys written (Rule 2)"

patterns-established:
  - "Holder-path refusals name the branch and commit git actually wrote to, never a guess"

requirements-completed: [INIT-03]

coverage:
  - id: D1
    description: "A holder switched to another branch before the HEAD check refuses holder_switched naming refs/heads/develop, commits nothing, undoes init's staging and file, and writes no key; both tips unmoved"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_before_commit_refuses"
        status: pass
    human_judgment: false
  - id: D2
    description: "A switch after the HEAD check commits on develop; init refuses holder_switched naming refs/heads/develop and that commit (parent develop's old tip, adds only .wsx.conf), writes no key, and the human report gives git revert and git reset"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_inside_the_window_names_the_branch_committed_to"
        status: pass
    human_judgment: false
  - id: D3
    description: "A switch away and back inside the window refuses holder_switched, writes no key, and never names the workspace tip as init's commit"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_and_back_inside_the_window_writes_no_key"
        status: pass
    human_judgment: false
  - id: D4
    description: "A detached HEAD at either read refuses holder_switched with the branch reported as detached and no key written"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::detached_holder_is_a_switch_at_either_read"
        status: pass
    human_judgment: false
  - id: D5
    description: "D-28's moved-branch detection and verify_commit's race-versus-rewrite verdicts are unchanged"
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::verify_commit_tells_a_race_from_a_rewrite"
        status: pass
    human_judgment: false
  - id: D6
    description: "holder_switched is in the init.v1 enum and the docs/init.md refusals table, and docs/init.md documents the D-32 window and its recovery"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::init_doc_names_every_refusal_kind"
        status: pass
    human_judgment: true
    rationale: "The contract test checks that the kind has a row; whether the window paragraph and recovery read clearly is a reviewer's call"

duration: 19min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 15: Holder branch switch (WR-05) Summary

**On the holder path, init now reads the holder worktree's HEAD just before and just after `git commit --only`. A switch before the first read refuses `holder_switched` with nothing committed and init's staging undone. A switch inside D-32's window refuses `holder_switched` naming the branch and the commit git made there. In neither case is a wsx key written.**

## Performance

- **Duration:** 19 min
- **Started:** 2026-12-20T03:44:34Z
- **Completed:** 2026-12-20T04:03:19Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments

- WR-05 closed. Before the fix, a holder switched to `develop` inside the window got init's commit on `develop`, and the report said `workspace_moved`. The report now says `holder_switched` and names `refs/heads/develop`. Before the first read, init commits nothing and removes its staged entry and file through 12-14's `undo`. After the commit, the refusal names that commit, and the advice tells the user to remove it (`git revert`, or `git reset` while it is unpublished) and switch back.
- `Refusal::HolderSwitched` has message and advice for three cases: before the commit, after it on another branch or a detached HEAD, and back on the workspace branch. `Leftover::message` now holds the leftover wording, so `commit_failed`'s text is byte-identical to before.
- `holder_switched` is in the init.v1 refusal enum (still unshipped). `SCHEMA_PINS` was re-pinned in place to `4163e81`. The docs/init.md refusals row covers all three cases. The holder-window paragraph documents the switch case, the D-32 window and the recovery. contract.rs lists `holder_switched` as a race-only kind and names its unit tests.
- Issue #105 (label `bug`) has Problem, Fix, Attribution (651045a), Priority (Medium) and Estimate (1 to 2 hours). The WR-05 ledger row is `fixed`.

## Task Commits

1. **Task 1 RED:** `4a0408d` test(12-15): add failing test for a holder switch before the commit
2. **Task 1 GREEN:** `7dd6dd9` fix(12-15): refuse a holder that left the workspace branch (`Fixes #105`)
3. **Task 2 RED:** `1b8a927` test(12-15): add failing tests for a holder switch inside the window
4. **Task 2 GREEN:** `cb5d8d6` fix(12-15): name the branch a switched holder committed to (`Fixes #105`)
5. **Task 2 coverage:** `8f1ef63` test(12-15): prove a detached holder is a switch at either read
6. **Task 2 docs and ledger:** `3a027c6` docs(12-15): document the holder switch window and close WR-05

**Plan metadata:** recorded in the docs(12-15) completion commits that follow this SUMMARY.

## TDD Evidence

- **RED, Task 1:** `scripts/check.sh test -E 'test(=init::apply::tests::holder_switch_before_commit_refuses)'` exited 100. The target failed its first kind assertion (`left: "workspace_moved"`, `right: "holder_switched"`). The report was `WorkspaceMoved { commit: Some(5d8e9cd) }` with the commit on `develop`, which is the WR-05 defect itself. `.gsd/tdd-evidence/12-15/task1-red.json` gives `RED_EVIDENCE_OK` (`target_test_failed`, JUnit). Semantic assessment: a valid RED, with no build or fixture fault. The test compiled against the old code because it asserted through `kind()`, `commit()` and `message()`. GREEN added the structured `HolderSwitched { worktree, branch, left }` match to the same test.
- **RED, Task 2 (two tests):** the RED commit carries the two test-only `inject` points, which a test needs in order to reach the window. `holder_switch_inside_the_window_names_the_branch_committed_to` exited 100 and got `WorkspaceMoved { commit: Some(9375823) }`. `holder_switch_and_back_inside_the_window_writes_no_key` exited 100 and got `hook_changed_commit` naming `f339a58`, which is the unchanged workspace tip. `task2-red-2.json` and `task2-red-3.json` both give `RED_EVIDENCE_OK`. Semantic assessment: both are valid. The second one found the hazard behind deviation 1.
- **GREEN:** at `7dd6dd9`, the three Task 1 verify commands each exited 0, and `scripts/check.sh all` exited 0 (1917 passed, 27 skipped). At `cb5d8d6`, each of the four Task 2 test commands exited 0, and `scripts/check.sh all` exited 0 (1919 passed).
- **Controls:** each test has an in-test control: with no hook, `applied`. There are also two mutation controls, each run and then reverted. With `commit == tip` disabled, the switch-and-back test fails with `hook_changed_commit`. With both HEAD checks disabled, the detached test fails with `expected a refusal, got Applied`.
- **Tracer feedback gate:** auto mode is on (`workflow._auto_chain_active: true`). Task 1's verify commands passed on the committed tree, so I went on to Task 2.
- **Gate compliance:** RED `4a0408d` comes before GREEN `7dd6dd9`, and RED `1b8a927` comes before GREEN `cb5d8d6`. Each GREEN descends from its RED. No violation.
- **Plan wording:** the plan's objective says "three unit tests", and its tasks produce three. The executor prompt said a known plan-checker advisory near line 126 says "two unit tests". I followed the tasks. This plan adds a fourth test as well (deviation 2).

## Files Created/Modified

- `src/init/apply.rs`: the two HEAD reads, the `commit == tip` check, two `Stage` variants, four tests
- `src/init/mod.rs`: `Refusal::HolderSwitched`, its kind, `commit()` and message, and `Leftover::message`
- `src/init/report.rs`: `holder_switched` advice for the three cases
- `docs/json/init.v1.schema.json`: `holder_switched` in the refusal kind enum
- `docs/init.md`: the `holder_switched` row and the holder-window paragraph (D-32)
- `tests/harness/contract.rs`: the `SCHEMA_PINS` init pin and the race-only comment
- `.planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md`: WR-05 `fixed`

## Decisions Made

- [auto] `HolderSwitched` carries `from` and `left` besides the plan's three fields.
- [auto] A holder that is back on the workspace branch at the tip after the commit refuses `holder_switched` without a commit (deviation 1).
- [auto] A detached-HEAD coverage test was added (deviation 2).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The switch-and-back case named the user's workspace tip as init's commit**
- **Found during:** Task 2 (RED)
- **Issue:** The plan expected no new code if `verify_commit` did not return Verified. It returned Changed, so the report was `hook_changed_commit` naming the unchanged workspace tip, with the advice "inspect <commit> and revert it". Following that advice reverts the user's own workspace commit, while init's commit sits unnamed on `develop`.
- **Fix:** After the second HEAD read, if the holder is on the workspace branch and `worktree_head` equals the revalidated tip, init refuses `holder_switched` with `branch == from` and no commit. The message says init's commit is not on the workspace branch and points at `git reflog` in that worktree. The advice is to find it there, remove it, and run init again.
- **Files modified:** src/init/apply.rs, src/init/mod.rs, src/init/report.rs, docs/init.md
- **Verification:** `holder_switch_and_back_inside_the_window_writes_no_key` asserts the kind and that the refusal never names the tip. The mutation control (the check disabled) fails it with `hook_changed_commit`.
- **Committed in:** cb5d8d6

**2. [Rule 2 - Missing critical] A detached holder had no test**
- **Found during:** Task 2 (GREEN)
- **Issue:** One must-have truth says a detached HEAD at either read refuses `holder_switched`, but none of the plan's tests detached the holder. Without the HEAD reads, a detached holder is worse than WR-05: git commits on the detached HEAD, its parent is the tip, `verify_commit` returns Verified, and init writes the keys although the workspace branch never received the commit.
- **Fix:** `detached_holder_is_a_switch_at_either_read` detaches before and after the HEAD check.
- **Files modified:** src/init/apply.rs
- **Verification:** the test passes. With both HEAD checks disabled it fails with `expected a refusal, got Applied`.
- **Committed in:** 8f1ef63

**3. [Rule 2 - Missing critical] `from` and `left` fields on HolderSwitched**
- **Found during:** Task 1 (GREEN)
- **Issue:** The plan's message names the workspace branch and appends the undo's leftover, but `Refusal::message()` has no access to either.
- **Fix:** Two more fields. The JSON shape is unchanged: kind, message and commit.
- **Committed in:** 7dd6dd9

---

**Total deviations:** 3 auto-fixed (1 bug, 2 missing critical)
**Impact on plan:** Each one keeps a holder_switched refusal honest about which commit is init's and where it is. There is no new CLI flag or JSON member.

## Issues Encountered

None.

## Threat Flags

None. There is no new network, auth or file-access surface. T-12-40, T-12-41 and T-12-42 are mitigated as planned. T-12-52 stays accepted under D-32, and docs/init.md documents the window and its recovery.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- WR-05 is closed. #105 stays open until the PR merges (`Fixes #105` in 7dd6dd9 and cb5d8d6).
- WR-02, WR-03, WR-04, WR-06 and IN-01 to IN-07 are still `open` in the ledger.
- Final gate: `scripts/check.sh all` exited 0 at 3a027c6's tree (1920 passed, 27 skipped).

## Self-Check: PASSED

- FOUND: src/init/apply.rs, src/init/mod.rs, src/init/report.rs, docs/json/init.v1.schema.json, docs/init.md, tests/harness/contract.rs, 12-REVIEW-DISPOSITION.md
- FOUND commits: 4a0408d, 7dd6dd9, 1b8a927, cb5d8d6, 8f1ef63, 3a027c6 (all ancestors of HEAD)
- Acceptance: `head_branch(` in apply.rs non-comment lines 2; `holder_switched` in the schema 1 and in docs/init.md 3; WR-05 `fixed` rows 1; #105 is labelled `bug` with all five headings and names 651045a; three RED records `RED_EVIDENCE_OK`.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*
