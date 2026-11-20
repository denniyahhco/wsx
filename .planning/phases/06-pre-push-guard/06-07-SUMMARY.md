---
phase: 06-pre-push-guard
plan: 07
subsystem: guard
tags: [git, diff-tree, submodule, gitlink, pre-push, cargo-mutants]

requires:
  - phase: 06-pre-push-guard
    provides: "06-06's PATHS_ARGS range read, D07_FLAGS pin, saved SC5 checks (target/gsd/06-06-checks.sh)"
provides:
  - "PATHS_ARGS with --ignore-submodules=none, pinned by D07_FLAGS"
  - "guard::ignored_gitlink_at_a_personal_path_is_refused with live-setting, flag and clean controls"
  - "docs/guard.md names submodule ignore settings among what the reads turn off"
  - "SC5 mutation pass and pinned-container gate at the fixed head"
affects: [06-verification, guard, git-range]

actuals:
  tokens: 2121
  tasks: 2
  commits: 2
plan_head_before: f81b3f9798f475af66c452297991b1057e5abb82
plan_head_after: 6bf276788491d542f693be6bb1a95152faa9cbdb

tech-stack:
  added: []
  patterns:
    - "Direct #[test] with controls on git's own output when a Scenario cannot express them"

key-files:
  created: []
  modified:
    - src/git/range.rs
    - tests/harness/guard.rs
    - docs/guard.md

key-decisions:
  - "The untracked .gitmodules in the develop checkout reproduced the miss at RED (wsx exit Some(0)), so the plan's committed-.gitmodules fallback was not needed"
  - "The no_history_files equivalent-mutant allowlist line moved from src/git/range.rs:202:9 to :206:9 (body unchanged; 06-06's equivalence measurement still holds)"

patterns-established: []

requirements-completed: [GUARD-01]

coverage:
  - id: D1
    description: "A branch that adds then removes a gitlink at .planning is refused even when the checkout's .gitmodules sets ignore = all"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#ignored_gitlink_at_a_personal_path_is_refused"
        status: pass
      - kind: integration
        ref: "scripts/check-in-container.sh all (target/gsd/06-07-container.log)"
        status: pass
    human_judgment: false
  - id: D2
    description: "PATHS_ARGS carries --ignore-submodules=none and the D-07 pin requires it"
    requirement: GUARD-01
    verification:
      - kind: unit
        ref: "src/git/range.rs#git::range::tests::paths_args_pin_the_d07_flags"
        status: pass
    human_judgment: false
  - id: D3
    description: "SC5 re-measured at the fixed head: saved 06-06 checks refuse the stale result and accept the fresh pass; three SC5 mutants caught"
    verification:
      - kind: other
        ref: "O=target/gsd/06-07-mutants/mutants.out H=target/gsd/06-07-pass-head.txt bash target/gsd/06-06-checks.sh"
        status: pass
    human_judgment: false
  - id: D4
    description: "docs/guard.md What it checks names submodule ignore settings"
    verification:
      - kind: other
        ref: "rg -q -F 'submodule.<name>.ignore' docs/guard.md"
        status: pass
    human_judgment: false

duration: 40min
completed: 2026-11-20
status: complete
---

# Phase 06 Plan 07: Gitlink under submodule ignore config Summary

**The range read now passes `--ignore-submodules=none` to `git diff-tree`, so a gitlink added and removed at `.planning` is refused even with `ignore = all` in the checkout's `.gitmodules`; SC5 and the container gate re-measured green at the new head.**

## Performance

- **Duration:** 40 min
- **Started:** 2026-11-20T15:29:38Z
- **Completed:** 2026-11-20T16:09:26Z
- **Tasks:** 2
- **Files modified:** 3 tracked (plus untracked evidence under target/gsd)

## Accomplishments

- GUARD-01 (b) holds for gitlinks whatever the submodule ignore config: the WR-01 add-then-remove range is refused, with the miss reproduced at RED.
- The flag is pinned through `D07_FLAGS`, and docs/guard.md names the setting.
- SC5 holds at the fixed head (105 listed = 82 caught + 1 missed + 22 unviable + 0 timeout; the one miss is the allowlisted equivalent `no_history_files` mutant), and the pinned-container gate passes with the new test.

## Task Commits

1. **Task 1 RED: pin a gitlink hidden by submodule ignore config** - `d63cf95` (test)
2. **Task 1 GREEN: read gitlink changes whatever the submodule ignore config** - `6bf2767` (fix)
3. **Task 2: SC5 and container gate re-measured** - no commit (no source change needed; evidence untracked)

## TDD Gate Compliance

- **RED** (`d63cf95`): `scripts/check.sh test -E 'test(=guard::ignored_gitlink_at_a_personal_path_is_refused)'` exited 100. Controls 1-3 passed; the subject failed at tests/harness/guard.rs:1627 with `left: Some(0) right: Some(1)`. Record target/gsd/06-07-red-evidence.json (JUnit report target/nextest/default/junit.xml, run 2026-11-20T15:30:38.599Z, report 2026-11-20T15:30:40.662Z); `gsd-tools check tdd-red-evidence target/gsd/06-07-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Semantic assessment: the target executed and failed only on the planned exit assertion; no build, fixture or control fault.
- **RED, pin:** `git::range::tests::paths_args_pin_the_d07_flags` failed at src/git/range.rs:902 with `left: ["missing --ignore-submodules=none"] right: []`.
- **GREEN** (`6bf2767`, a `fix(06-07)` commit as the plan names it): all seven Task 1 test commands passed; `scripts/check.sh all` ended `==> check.sh: all OK` (target/gsd/06-07-all.log).
- **REFACTOR:** none.

## Files Created/Modified

- `src/git/range.rs` - `PATHS_ARGS` [&str; 16] gains `--ignore-submodules=none` and its doc names the override; `D07_FLAGS` [&str; 10] requires it.
- `tests/harness/guard.rs` - fixture `ignored_gitlink_branch` and `#[test] ignored_gitlink_at_a_personal_path_is_refused`.
- `docs/guard.md` - What it checks names submodule ignore settings (`submodule.<name>.ignore` in `.gitmodules` or config).

## Task 2 measurements

- Freshness control: the saved checks against 06-06's result exited 1 with "a tracked file outside .planning changed since the pass began".
- Allowlist line, first field: old `src/git/range.rs:202:9: replace Repo::no_history_files -> (PathBuf, PathBuf) with (Default::default(), Default::default())`, new `src/git/range.rs:206:9: ...` (same text); reason kept byte for byte.
- Fresh pass at `6bf2767` (target/gsd/06-07-pass-head.txt): cargo-mutants exit 2, 31 min; listed 105, caught 82, missed 1, unviable 22, timeout 0. The saved checks exited 0 against it; the three SC5 mutants (`Report::refuses -> bool` with true, with false, `decide -> Vec<Hit>` with `vec![]`) are in caught.txt.
- Container: `scripts/check-in-container.sh all` exited 0 with `check.sh: all OK`, 1053 tests, including `PASS ... guard::ignored_gitlink_at_a_personal_path_is_refused`.
- At the end, `git diff --quiet "$(cat target/gsd/06-07-pass-head.txt)" HEAD -- . ':(exclude).planning'` exits 0.

## Decisions Made

- The untracked `.gitmodules` reproduced the miss, so the RED fallback (commit the `.gitmodules`, run from a linked worktree) was not used.

## Deviations from Plan

None - plan executed exactly as written. (The test's diff-tree controls are spelled as two literal argv arrays rather than one shared array plus the flag; behaviour as planned.)

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

The one gap in 06-VERIFICATION.md (WR-01) is closed; phase 06 is ready for re-verification. WR-02..WR-04 and IN-01..IN-04 stay open in 06-REVIEW-DISPOSITION.md, as scoped.

---
*Phase: 06-pre-push-guard*
*Completed: 2026-11-20*

## Self-Check: PASSED
