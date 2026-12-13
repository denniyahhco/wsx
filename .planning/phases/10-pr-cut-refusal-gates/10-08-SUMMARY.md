---
phase: 10-pr-cut-refusal-gates
plan: 08
subsystem: testing
tags: [rust, harness, pr-cut, force, backup-ref, allow-incomplete, tdd]
requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-07)
    provides: "--force on wsx cut, the backup ref written at the old tip, the --force hint on forcible refusals, and the {stamp} placeholder in RefExpect names"
provides:
  - "Action::Cut { force: bool, allow_incomplete: Option<String> }, shown by Display as ' with --force' and ' with --allow-incomplete \"REASON\"'"
  - "wsx_argv: cut [--scope S] [--allow-dirty] [--force] [--allow-incomplete REASON] [PR]"
  - "Oracle adapter declines a cut with force or allow_incomplete set as not implemented"
  - "Scenario cut::force_keeps_discarded_commits (rust_only, rust_enabled) with a Counterpart control; fixture step phase_with_tagged_existing_pr tagging refs/tags/old-pr-tip"
affects: [10-09, 10-10, 10-12]
actuals:
  tokens: 3203
  tasks: 2
  commits: 4
plan_head_before: 8a34d9cd2f3f04df49f29ef96d0c7c7f7efa711c
plan_head_after: 80a1571409af560ca68c5fb014ccf1e1ffa4eea6
tech-stack:
  added: []
  patterns:
    - "A forced cut's backup ref is checked with Tip::SameAs against a fixture tag on the old PR tip, under a {stamp} name"
key-files:
  created: []
  modified:
    - tests/harness/action.rs
    - tests/harness/rust.rs
    - tests/harness/oracle.rs
    - tests/harness/registry.rs
    - tests/harness/cut.rs
key-decisions:
  - "Display quotes the --allow-incomplete reason with Debug formatting (with --allow-incomplete \"docs later\"), so a reason with spaces reads as one value in failure reports"
  - "Both cases of force_keeps_discarded_commits declare OracleSide::NotImplemented, as rust_only requires; the reason points to existing_pr_branch_with_extra_commits, which records the oracle on this fixture"
patterns-established:
  - "Tag the old tip in a fixture step when a case must name a commit after the action moves its branch"
requirements-completed: ["PRCUT-08", "PRCUT-05"]
coverage:
  - id: D1
    description: "A harness scenario runs wsx cut --force end to end: the PR branch is the new replay, the record is written, and refs/wsx/backup/feature/phase-1-pr@{stamp} holds the old PR tip; without --force the same fixture refuses with the no_record message and every ref unchanged (D-02, D-03)"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::force_keeps_discarded_commits::rust"
        status: pass
    human_judgment: false
  - id: D2
    description: "wsx_argv maps force to --force and allow_incomplete to --allow-incomplete REASON, after --allow-dirty and before the PR branch (D-06)"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "tests/harness/rust.rs#rust::every_action_maps_to_a_wsx_command"
        status: pass
    human_judgment: false
  - id: D3
    description: "The oracle adapter declines a cut with force or allow_incomplete set as not implemented, and every scenario with an oracle side keeps its outcome"
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::self_test::oracle"
        status: pass
      - kind: other
        ref: "scripts/check.sh all (1787 passed, 28 skipped)"
        status: pass
    human_judgment: true
    rationale: "No scenario runs a forced or allow-incomplete cut on the oracle side (both are Rust only), so the two decline arms in oracle.rs are shown by reading the code and by the exhaustive match compiling, not by a test"
duration: 13min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 08: Harness scenario for cut --force, and --allow-incomplete argv Summary

**A Rust-only harness scenario runs `wsx cut --force` and checks that the `{stamp}` backup ref holds the tagged old PR tip. Its control refuses without the flag. `Action::Cut` also gains `allow_incomplete`, mapped to `--allow-incomplete REASON` and declined by the oracle.**

## Performance

- **Duration:** 13 min
- **Started:** 2026-12-13T21:46:26Z
- **Completed:** 2026-12-13T21:59:21Z
- **Tasks:** 2
- **Files modified:** 5

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- Every commit used `git -C` on that root, after the orchestrator's root-pin guard exited 0.

## Accomplishments

- `cut::force_keeps_discarded_commits` (rust_only, rust_enabled). The subject runs `phase_with_existing_pr`, tags `refs/tags/old-pr-tip` at the reviewer commit, then runs a forced phase-1 cut. It exits 0. `feature/phase-1-pr` is the new replay of `feat(1): add b` on `origin/develop`. The record matches `phase_tip_pick("origin")`. `refs/wsx/backup/feature/phase-1-pr@{stamp}` is `Tip::SameAs("refs/tags/old-pr-tip")`. The refs are listed exactly.
- The control (`Role::Counterpart`) runs the same steps with `force: false`. It refuses, every ref unchanged. `rust_stderr` pins the no_record message with the 10-07 `--force` suffix; the RED run showed wsx printing it byte for byte.
- `wsx_argv` emits `cut --scope S --allow-dirty --force --allow-incomplete REASON PR`, in that order, pinned by `rust::every_action_maps_to_a_wsx_command`.
- The oracle adapter declines `force: true` ("cut-pr-branch.sh has no --force") and `allow_incomplete: Some(_)` ("cut-pr-branch.sh has no --allow-incomplete"). Its catch-all arm destructures `force: false, allow_incomplete: None`, so the match stays exhaustive.
- `registry::rust_sides_not_enabled` still passes and still lists `cut::scoped_and_unscoped_commits` for 10-09.

## Task Commits

1. **Task 1: harness scenario for cut --force** (tracer)
   - `61a3f7f` test(10-08): pin a harness scenario for cut --force (RED)
   - `c2a83f6` feat(10-08): drive cut --force from harness scenarios (GREEN)
2. **Task 2: harness argv for --allow-incomplete**
   - `8d7a191` test(10-08): pin harness argv for --allow-incomplete (RED)
   - `80a1571` feat(10-08): map --allow-incomplete in the harness (GREEN)

Each RED commit leaves its target test failing until the GREEN commit right after it:
- `cut::force_keeps_discarded_commits::rust` fails at `61a3f7f` and passes from `c2a83f6`.
- `rust::every_action_maps_to_a_wsx_command` fails at `8d7a191` and passes from `80a1571`.

## TDD Gate Compliance

**RED 1:** `cut::force_keeps_discarded_commits::rust`. Evidence is in `target/gsd/10-08-red-evidence.json`, and `gsd_run check tdd-red-evidence target/gsd/10-08-red-evidence.json --raw --pick verdict` printed **RED_EVIDENCE_OK**. Nextest exited 100 with 1 test run and 1 failed. The subject's first mismatch was the exit code: expected 0, got 1. wsx printed the no_record refusal because `wsx_argv` did not pass `--force` yet. The action's Display already read "with --force".

Semantic assessment: the fixture built. The tag, the PR branch and its reviewer commit were all in the observed refs. Only the subject failed. The failure is the planned behavior gap, not a compile, setup or timeout fault.

**GREEN 1:** `wsx_argv` pushes `--force`. These passed one at a time:
- `cut::force_keeps_discarded_commits::rust`
- `rust::every_action_maps_to_a_wsx_command`
- `cut::self_test::oracle`
- `cut::existing_pr_branch_with_extra_commits::rust`
- `registry::rust_sides_not_enabled`

**Mutation 1 (backup at new tip):** in `src/cut/mod.rs`, the forced publish's `RefUpdate::Create` for the backup took `new: tip.clone()` instead of `old_tip.clone()`. `cut::force_keeps_discarded_commits::rust` exited 100 with exactly 1 difference: the tip of `refs/wsx/backup/feature/phase-1-pr@20261213T215126Z`. It expected the object `refs/tags/old-pr-tip` holds (commit "fix(1): review fixup") and got commit "feat(1): add b". The log is in `target/gsd/10-08-mutation1.log`. I restored `src/cut/mod.rs` from a copy before committing, and `git status --short src/` was empty.

**RED 2:** `rust::every_action_maps_to_a_wsx_command`. Evidence is in `target/gsd/10-08-red-evidence-2.json`, and the check printed **RED_EVIDENCE_OK**. Nextest exited 100. The assertion at `rust.rs:438` failed for the first new case: left `["cut"]`, right `["cut", "--allow-incomplete", "docs later"]`. Every earlier case passed, including the `--force` case.

**GREEN 2:** `wsx_argv` pushes `--allow-incomplete` and then the reason. These passed one at a time:
- `rust::every_action_maps_to_a_wsx_command`
- `registry::rust_sides_not_enabled`
- `cut::self_test::oracle`
- `cut::force_keeps_discarded_commits::rust`

**Mutation 2 (argument order):** pushing the reason before the flag failed `rust::every_action_maps_to_a_wsx_command` with exit 100: left `["cut", "docs later", "--allow-incomplete"]`. The log is in `target/gsd/10-08-mutation2.log`. I restored the file before committing.

**Gate sequence:** every `feat(10-08)` commit descends from a `test(10-08)` commit, and no REFACTOR was needed.

## Files Created/Modified

- `tests/harness/action.rs`: `Action::Cut` fields `force` and `allow_incomplete`, plus Display.
- `tests/harness/rust.rs`: `wsx_argv` emits `--force` and `--allow-incomplete REASON`. The argv table has three new cases.
- `tests/harness/oracle.rs`: decline arms for both flags. The catch-all arm names both fields.
- `tests/harness/registry.rs`: the `cut_action` literal names both fields.
- `tests/harness/cut.rs`: every `Action::Cut` literal names both fields. This file also gains `OLD_PR_TIP`, `NO_ORACLE_FORCE`, `phase_with_tagged_existing_pr`, the `force_keeps_discarded_commits` scenario and its registration.

## Decisions Made

- The Display shows the reason Debug-quoted (`with --allow-incomplete "docs later"`), so a reason with spaces reads as one value in failure reports.
- The control's oracle side is `NotImplemented`, as `rust_only` requires. Its reason says where the oracle's behavior on this fixture is recorded: `existing_pr_branch_with_extra_commits`.

## Deviations from Plan

None in behavior or scope. Process notes:

**1. [Process] Field insertion hit two non-literal sites, both corrected before any build or commit**
- **Found during:** Task 1 and Task 2
- **Issue:** I added the new field with a line regex. In Task 1 it also matched the `allow_dirty,` binding in `wsx_argv`'s pattern. That would have made the arm `force: false` and left `force: true` unmatched. In Task 2 it also matched the two `Action::RemoveWorktree` literals in the argv table, which have their own `force` field.
- **Fix:** I removed the extra lines and checked the diff before staging. fmt, clippy and the target tests then ran on the corrected files.
- **Committed in:** `61a3f7f`, `8d7a191` (only the corrected form was committed)

**Total deviations:** 0 behavior deviations. 1 process note.

## Issues Encountered

- A shell slip repeated the one 10-07 recorded: I ran `source` on a markdown reference (`gsd-run-resolver.md`) and the shell hung. I killed it. The evidence file it was writing was already complete. No repository state was involved. I then ran `gsd_run` through `node ~/.claude/gsd-core/bin/gsd-tools.cjs`, and the plan's verify commands use the `gsd_run` shim on PATH.
- RED evidence, mutation logs and the gate log are under the gitignored `target/gsd/` (`10-08-*`), as the plan directs.

## Verification

- `scripts/check.sh all` exited 0. The last log line was `==> check.sh: all OK`, with 1787 tests passed and 28 skipped (`target/gsd/10-08-all.log`). It ran on a working tree identical to the final commit `80a1571`.
- `git diff --name-only 8a34d9c 80a1571 -- src/` lists nothing.
- Both RED evidence files classify `RED_EVIDENCE_OK`. The plan's verify command lines were re-run verbatim and exited 0.

## Known Stubs

None.

## User Setup Required

None.

## Next Phase Readiness

- 10-10 can write `Action::Cut { allow_incomplete: Some(reason), .. }` scenarios. The argv mapping is in place, and the binary flag lands in 10-10.
- 10-09 still owns enabling `cut::scoped_and_unscoped_commits`.
- No test covers a lost acknowledgment of a forced publish (10-07's Known gap). This plan does not close it.

## Self-Check: PASSED

- All 5 modified files exist on disk.
- Commits `61a3f7f`, `c2a83f6`, `8d7a191` and `80a1571` are ancestors of HEAD.
- `git rev-list --count 8a34d9c..HEAD` = 4.
- `target/gsd/10-08-red-evidence.json` and `-2.json` each classify `RED_EVIDENCE_OK`.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*
