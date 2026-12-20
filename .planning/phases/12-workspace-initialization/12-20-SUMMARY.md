---
phase: 12-workspace-initialization
plan: "20"
subsystem: init
tags: [rust, git, init, holder, concurrency, gap-closure, CR-04]

requires:
  - phase: 12-workspace-initialization
    provides: "12-15 holder HEAD reads and Refusal::HolderSwitched (cb5d8d6); 12-07 holder-path commit and verify_commit"
provides:
  - "settle_holder_commit: the post-commit verdict, workspace ref judged before the holder's HEAD"
  - "is_init_commit: the one gate for naming a switched holder's commit"
  - "is_changed_init_commit: the one gate for naming a holder-path hook_changed_commit"
  - "Refusal::HolderSwitched.committed; Refusal::HookChangedCommit.commit as Option<ObjectId>"
  - "FIND_IN_REFLOG and FIND_IN_HISTORY advice for the two no-commit cases"
  - "docs/init.md ref-first holder-window paragraph, holder_switched and hook_changed_commit rows"
affects: [12-verification, init, devflow-json-consumers]

actuals:
  tokens: 14866
  tasks: 3
  commits: 6
plan_head_before: 854db5a5093da6f5e0e6d62487593741de716adb
plan_head_after: ef8cbe951b83385358bfa70616c9160e79c3991b

tech-stack:
  added: []
  patterns:
    - "After a commit git aims at whatever HEAD names, judge the target ref before the worktree's HEAD"
    - "A refusal names a commit only through an identity gate that proves the commit is init's"

key-files:
  created:
    - .planning/phases/12-workspace-initialization/12-20-SUMMARY.md
  modified:
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - tests/harness/init.rs
    - tests/harness/contract.rs
    - docs/init.md
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md

key-decisions:
  - "[auto] A holder switch after git committed init's verified commit on the workspace branch writes the keys and reports applied instead of refusing (planner choice confirmed by Jev on 2026-12-20; D-26 success is the verified commit on the workspace branch; reversible in one match arm of settle_holder_commit)"
  - "[auto] The Task 1 not-named assertions allow develop's tip on the one line naming the base the preview compared with, because the unit and harness fixtures use develop as the integration branch, so the report names its tip as the comparison base (Rule 1, test correction; the refusal and advice lines stay checked)"

patterns-established:
  - "Holder-path refusals name only a commit an identity gate accepts; otherwise they point at git reflog or the branch's history"

requirements-completed: [INIT-03]

coverage:
  - id: D1
    description: "A holder switch after git committed init's verified commit on the workspace branch ends applied, report.commit the new workspace tip (parent T, adds only .wsx.conf with the proposal), keys written, develop unchanged and never named as init's"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_after_the_commit_writes_the_keys"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::post_commit_switch_still_applies"
        status: pass
    human_judgment: false
  - id: D2
    description: "A D-28 move plus a post-commit switch stays workspace_moved naming init's commit on the other writer's commit"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::move_then_switch_after_the_commit_names_init_commit"
        status: pass
    human_judgment: false
  - id: D3
    description: "A holder off the workspace branch whose HEAD is not init's commit gets holder_switched with no commit, committed true, git reflog message and FIND_IN_REFLOG advice; no revert or reset line names side's tip, B or T; no key"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_after_a_switch_names_no_commit"
        status: pass
    human_judgment: false
  - id: D4
    description: "A hook-changed commit from the tip stays hook_changed_commit naming it after a later HEAD move; a commit a hook makes on top of init's is never named, with FIND_IN_HISTORY advice and no git reset"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::hook_changed_commit_then_switch_names_the_workspace_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::committing_hook_after_the_commit_names_no_commit"
        status: pass
    human_judgment: false
  - id: D5
    description: "A switch plus another writer's move names init's commit on the other branch, never the other writer's (holder-HEAD step before the hook-changed step)"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::switch_and_foreign_move_names_the_holder_commit"
        status: pass
    human_judgment: false
  - id: D6
    description: "The 12-15 holder verdicts and the hook_changed_commit verdicts with a commit are unchanged"
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_before_commit_refuses"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_inside_the_window_names_the_branch_committed_to"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_and_back_inside_the_window_writes_no_key"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::detached_holder_is_a_switch_at_either_read"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::rewriting_hook_blocks_the_config_write"
        status: pass
    human_judgment: false
  - id: D7
    description: "docs/init.md describes the ref-first verdict, the applied outcome after a post-commit switch, and both no-commit cases"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::init_doc_names_every_refusal_kind"
        status: pass
    human_judgment: true
    rationale: "The contract test checks that every kind has a row; whether the rewritten paragraph and rows read clearly is a reviewer's call"

duration: 25min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 20: Holder commit verdict (CR-04) Summary

**After `git commit --only` on the holder path, init now reads the workspace ref before the holder's HEAD. A verified commit there is `applied` even if the worktree switched afterwards. A refusal names a commit only when `is_init_commit` or `is_changed_init_commit` proves it is init's. Otherwise it names none and points at `git reflog` or the branch's history.**

## Performance

- **Duration:** about 25 min. The start was not recorded. The first measured anchor is issue #106, created at 14:24:35Z.
- **Started:** about 2026-12-20T14:22Z
- **Completed:** 2026-12-20T14:48Z
- **Tasks:** 3
- **Files modified:** 7

## Accomplishments

- **CR-04 closed (#106).** The verifier's repro was a post-commit hook running `git switch -q develop`. It now exits 0 with `applied`. `commit` names the workspace branch's new tip, the keys are written, and develop's tip is never named as init's. The harness test `init::post_commit_switch_still_applies` runs this end to end through the built binary.
- **`settle_holder_commit`** applies the plan's four-step verdict in order: the workspace ref (Verified writes the keys, Moved is `workspace_moved`), then the holder's HEAD (named only through `is_init_commit`), then `hook_changed_commit` (named only through `is_changed_init_commit`), then `holder_switched` with no commit.
- **Checker W2 closed.** A post-commit hook that commits again (`git commit --allow-empty`) no longer has its commit called "the manifest commit". The refusal names no commit, and the advice opens with `FIND_IN_HISTORY` and gives no `git reset`.
- **Model and output.** `Refusal::HolderSwitched` gained `committed: bool`. `Refusal::HookChangedCommit.commit` is now `Option<ObjectId>`. Each no-commit case has its own message and advice. init.v1's shape, the schema and `SCHEMA_PINS` are unchanged: `git diff 25b95c0 -- docs/json/init.v1.schema.json docs/exit-codes.md .planning/.../12-VALIDATION.md` is empty.
- **Docs.** docs/init.md describes the ref-first verdict, the `applied` outcome, and the two no-commit cases with their exact messages and advice. The contract.rs `init_cases` comment names the new tests. The CR-04 ledger row is `fixed`, and `open` went from 18 to 17.

## Task Commits

1. **Task 1 RED:** `0e9e2f8` test(12-20): add failing tests for a holder switch after the commit
2. **Task 1 GREEN:** `6701a4d` fix(12-20): judge the workspace ref before the holder's HEAD (`Fixes #106`)
3. **Task 2 RED:** `65db19b` test(12-20): add failing tests for naming only init's commit
4. **Task 2 GREEN:** `b1e5744` fix(12-20): name a commit in a refusal only when it is init's (`Fixes #106`)
5. **Task 3 docs:** `76a6172` docs(12-20): document the ref-first verdict after a holder switch
6. **Task 3 ledger:** `ef8cbe9` docs(12-20): record CR-04 fixed in the review ledger (this file only)

**Plan metadata:** the docs(12-20) completion commit that follows this SUMMARY.

## TDD Evidence

Records are under `.gsd/tdd-evidence/12-20/`, which git ignores. Each RED was classified from nextest's JUnit report.

- **RED, Task 1, `holder_switch_after_the_commit_writes_the_keys`:** exit 100. The outcome was `Refused(HolderSwitched)` with commit `aa3b527`, develop's tip, against `Applied` (src/init/apply.rs:1453). `t1a-red.json` gives `RED_EVIDENCE_OK` (`target_test_failed`). Semantic assessment: a valid RED, and it is the CR-04 defect itself. No build, fixture or setup fault.
- **RED, Task 1, `move_then_switch_after_the_commit_names_init_commit`:** exit 100. The kind was `holder_switched` against `workspace_moved`. `t1b-red.json` gives `RED_EVIDENCE_OK`. Semantic assessment: valid. The HEAD read decided before the ref read did.
- **RED, Task 1, `init::post_commit_switch_still_applies`:** exit 100. The binary exited `Some(1)` against `Some(0)` (tests/harness/init.rs:3192). `t1c-red.json` gives `RED_EVIDENCE_OK`. Semantic assessment: valid. This is the verifier's repro end to end.
- **RED, Task 2, `holder_switch_after_a_switch_names_no_commit`:** exit 100. `refusal.commit()` was `Some(aa3b527)`, side's tip at B, against `None` (apply.rs:1673). `t2a-red.json` gives `RED_EVIDENCE_OK`. Semantic assessment: valid.
- **RED, Task 2, `hook_changed_commit_then_switch_names_the_workspace_commit`:** exit 100. The kind was `holder_switched` (naming develop's tip) against `hook_changed_commit` (apply.rs:1747). `t2b-red.json` gives `RED_EVIDENCE_OK`. Semantic assessment: valid.
- **RED, Task 2, `committing_hook_after_the_commit_names_no_commit`:** exit 100. `refusal.commit()` was `Some(dc7fbc8)`, the hook's commit N2, against `None` (apply.rs:1810). `t2c-red.json` gives `RED_EVIDENCE_OK`. Semantic assessment: valid. This is checker W2's case.
- **Guard, `switch_and_foreign_move_names_the_holder_commit`:** passed at Task 1's tree (exit 0, `t2d-exit`), as planned.
- **Mutation control (T-12-56):** I moved the hook-changed step ahead of the holder-HEAD step in `settle_holder_commit`, and the guard failed (exit 100). The kind was `hook_changed_commit` against `holder_switched` (apply.rs:1967). The plan expected the mutant to name F. Because `is_changed_init_commit` rejects F, the mutant named no commit, but it still failed on the kind. I restored the file from a backup copy, and the guard passed again (exit 0).
- **Gate order:** each `fix(12-20)` follows its `test(12-20)` commit: 0e9e2f8 before 6701a4d, and 65db19b before b1e5744.

## Verification

- Task 1 chain (5 named tests, one per command): all exit 0.
- Task 2 chain (8 named tests, one per command): all exit 0.
- Task 3 chain: `contract::init_doc_names_every_refusal_kind` exits 0 and `init::locked_config_then_rerun_completes_keys` exits 0.
- `scripts/check.sh all` exited 0 after each fix and after the docs: 1941 tests run, 1941 passed, 27 skipped. It ran with the pinned cargo-nextest 0.9.148 from `/var/home/denniyahh/Github/wsx/.tools/bin` first on PATH, which was the precondition, and it was met.
- Acceptance greps outside comments: `fn settle_holder_commit` 1, `fn is_init_commit` 1, `fn is_changed_init_commit` 1, `committed: bool` 1 (mod.rs), `committed: true` 1 (apply.rs), `FIND_IN_REFLOG` 3, `FIND_IN_HISTORY` 2, `commit: None` 1 (report.rs). In docs/init.md: `does not end in it` 1, `post-commit` 2, `moved on after init's commit` 1. Each of the two contract.rs test names appears once, and the `| CR-04 | ... | fixed |` row appears once.
- Issue #106 has the label `bug` and the five headings Problem, Fix, Attribution (cb5d8d6), Priority (High) and Estimate (2 to 4 hours).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Test bug] The not-named assertions in the Task 1 tests were too strict**
- **Found during:** Task 1 GREEN
- **Issue:** The unit and harness fixtures use `develop` as the integration branch. The report always names its tip on the line `wsx init: compared refs/heads/develop at <tip> ...`, and the JSON names it under `integration`. That is correct output, but it failed the plan's "named nowhere" assertions after the fix was in place.
- **Fix:** Each test now allows develop's tip only on the line that names the base the preview compared with (`assert_named_only_as_the_base`), and in the harness only under the JSON `integration` member. Every other line is still checked, including the refusal and advice lines that CR-04 got wrong. At RED, the tests had already failed earlier, on their outcome assertions.
- **Files modified:** src/init/apply.rs, tests/harness/init.rs
- **Commit:** 6701a4d. The correction is folded into the GREEN commit and noted in its body.

**2. [Rule 2 - Coverage] `committed` assertions on two existing tests**
- **Found during:** Task 2 step 5
- **Issue:** The plan asked for the structured fields on the new tests. Without assertions on existing tests, nothing pinned `committed: false` before the commit or `committed: true` for a named switch.
- **Fix:** I added `assert!(!committed)` to `holder_switch_before_commit_refuses` and `assert!(committed)` to `holder_switch_inside_the_window_names_the_branch_committed_to`.
- **Commit:** b1e5744

**3. Mutation-control outcome differs from the plan's prediction.** It is recorded above, and no code change was needed.

## Known Stubs

None. I scanned the new and changed code for placeholder values, TODO/FIXME and unwired data, and found none.

## Threat Flags

None. No new endpoint, auth path, file access or schema change. T-12-53 to T-12-57 are mitigated by the tests named in the coverage block. T-12-58 stays accepted as planned.

## Notes

- The `[auto]` decision (D1): the plan recorded it and Jev confirmed it. The verifier's alternative was to refuse and name the new workspace tip, which would be a change to one match arm of `settle_holder_commit`.
- Unchanged and out of scope: WR-09's `?` exits in the same function, WR-07, IN-12, and the 12-08 and 12-15 backstop concurrency truths, which remain human verification.

## Self-Check: PASSED

- All 7 modified files and this SUMMARY exist on disk.
- All six commits (0e9e2f8, 6701a4d, 65db19b, b1e5744, 76a6172, ef8cbe9) are ancestors of HEAD.
