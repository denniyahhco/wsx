---
phase: 06-pre-push-guard
plan: 06
subsystem: testing
tags: [cargo-mutants, nextest, pre-push, guard, container-gate]

requires:
  - phase: 06-pre-push-guard
    provides: "06-01 to 06-05: the guard, its range reads, its scenarios, the contract and the schema"
provides:
  - "SC5 proof: always-pass (Report::refuses -> false, decide -> vec![]) and always-refuse (Report::refuses -> true) are each caught by the suite"
  - "A fresh mutation pass over src/guard/mod.rs, src/guard/report.rs, src/git/push.rs and src/git/range.rs with no unexplained survivor"
  - "guard::missing_manifest_object_refuses_a_delete: a non-integration resolve error refuses before stdin, even for a delete-only push"
  - "Phase gate green in the pinned container, deps green"
affects: [07-sync, phase verification]

actuals:
  tokens: 640
  tasks: 2
  commits: 1
plan_head_before: 3a8958addf46fdab176c21523cd0fe96942f1d48
plan_head_after: 3b0b5a69558c4a312b9cfc8ef067839536d20e69

tech-stack:
  added: []
  patterns:
    - "Mutation passes exclude ::oracle cases: they run devflow's scripts, never wsx, and cargo-mutants' copy drops their exec bits"

key-files:
  created: []
  modified:
    - tests/harness/guard.rs

key-decisions:
  - "06-06: the mutation pass's nextest filter excludes ::oracle cases (cargo-mutants 27.1.0 copies drop the exec bit; an oracle case cannot catch a wsx mutant)"
  - "06-06: Repo::no_history_files -> (Default, Default) is equivalent: git 2.56.1 reads no graft and no shallow file under an empty GIT_GRAFT_FILE/GIT_SHALLOW_FILE, as under the nonexistent paths"

patterns-established:
  - "A held-error branch needs a delete-only or exempt-only push test, since checked refs raise the held error anyway"

requirements-completed: [GUARD-01, GUARD-02, GUARD-03]

coverage:
  - id: D1
    description: "SC5: the three decision mutants (refuses true, refuses false, decide vec![]) are generated and caught"
    requirement: GUARD-01
    verification:
      - kind: other
        ref: "06-06-PLAN.md Task 1 third <automated> block (rg over target/gsd/06-06-listed.txt and caught.txt)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Fresh pass tests exactly the listed mutants and leaves no unexplained survivor; identity, survivor and freshness checks each trip on a planted fault"
    requirement: GUARD-03
    verification:
      - kind: other
        ref: "06-06-PLAN.md Task 1 blocks 2, 4 and 5 (target/gsd/06-06-checks.sh with doctored copies and a scratch clone)"
        status: pass
    human_judgment: false
  - id: D3
    description: "A delete-only push refuses when the manifest object is missing (non-integration resolve error refuses before stdin)"
    requirement: GUARD-02
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#missing_manifest_object_refuses_a_delete"
        status: pass
    human_judgment: false
  - id: D4
    description: "Phase gate: scripts/check-in-container.sh all, scripts/check.sh deps, no disabled guard Rust side, no phase-6 dead-code reason"
    verification:
      - kind: other
        ref: "06-06-PLAN.md Task 2 blocks 1-3 (target/gsd/06-06-container.log)"
        status: pass
    human_judgment: false

duration: 50min
completed: 2026-11-20
status: complete
---

# Phase 6 Plan 06: Mutation pass and phase gate Summary

**Always-pass and always-refuse guards both fail the suite; a fresh cargo-mutants pass over the guard's four files leaves one survivor, shown equivalent by measurement, and the pinned-container gate is green.**

## Performance

- **Duration:** 50 min
- **Started:** 2026-11-20T12:53:58Z
- **Completed:** 2026-11-20T13:44:17Z
- **Tasks:** 2
- **Files modified:** 1 (tests/harness/guard.rs), plus .planning/phases/06-pre-push-guard/deferred-items.md

## Accomplishments

- SC5 holds mechanically. The three mutants appear in `target/gsd/06-06-listed.txt` and in `caught.txt` with the listing's own wording, which matches the plan's patterns:
  - `src/guard/mod.rs:67:9: replace Report::refuses -> bool with true`
  - `src/guard/mod.rs:67:9: replace Report::refuses -> bool with false`
  - `src/guard/mod.rs:418:5: replace decide -> Vec<Hit> with vec![]`
- Fresh pass at head `3b0b5a69558c4a312b9cfc8ef067839536d20e69` (after the last commit outside .planning), without --iterate: 105 listed. 82 caught, 1 missed, 22 unviable, 0 timeout, which sums to 105. The tested set equals the listed set (block 2 `cmp`), and `previously_caught.txt` is empty.
- The first pass (head 3a8958a) missed 2 (`target/gsd/06-06-first-missed.txt`). `src/guard/mod.rs:141:21` (match guard `is_missing_integration()` -> true) was killed by a new test. `src/git/range.rs:202:9` (`no_history_files` -> defaults) is allowlisted as equivalent.
- Controls, all run against the fresh pass:
  - drop (last line of caught.txt deleted) exits 1, "tested mutants differ from the listed ones"
  - swap (that line replaced with `src/guard/mod.rs:1:1: replace nothing with nothing`) exits 1, "tested mutants differ from the listed ones"
  - survivor (first caught line moved to missed.txt) exits 1, "unexplained survivor: src/guard/mod.rs:67:9: replace Report::refuses -> bool with true"
  - fresh (scratch-clone commit appending a comment to tests/harness/guard.rs) exits 1, "a tracked file outside .planning changed since the pass began"
  - Blocks 4 and 5 assert each exit and message and exit 0. Neither control directory exists afterwards.
- Phase gate:
  - `scripts/check-in-container.sh all` exits 0 and ends "==> check.sh: all OK" (nextest: 1052 tests run, 1052 passed, 46 skipped)
  - `scripts/check.sh deps` exits 0
  - `scripts/check.sh all` on the host exits 0 after the test commit
  - No guard scenario has its Rust side disabled, and no src reason names phase 6. Control: `rg 'Rust side not enabled'` matches 5 lines in registry.rs and `rg 'first caller in phase'` matches in src/git, so the patterns do find text where it exists.

## Task Commits

1. **Task 1: Mutation pass (SC5)**: `3b0b5a6` (test). Adds `guard::missing_manifest_object_refuses_a_delete`.
2. **Task 2: Phase gate in the pinned container**: no commit, because no source change was needed.

## Equivalent mutants (target/gsd/06-06-equivalent-mutants.txt)

| Mutant | Reason |
|---|---|
| `src/git/range.rs:202:9: replace Repo::no_history_files -> (PathBuf, PathBuf) with (Default::default(), Default::default())` | Under git 2.56.1, an empty GIT_GRAFT_FILE or GIT_SHALLOW_FILE reads no graft and no shallow file, exactly as the nonexistent `<common dir>/HEAD/wsx-no-*` paths do. Measured: `rev-list --count` is 3 under the empty value and under the nonexistent path. The negative control, with the variables unset, gives 1 with a graft file and 2 with a shallow file. |

## Files Created/Modified

- `tests/harness/guard.rs`: `manifest_appended_with_leak_on_origin` fixture and the `missing_manifest_object_refuses_a_delete` direct test.
- `.planning/phases/06-pre-push-guard/deferred-items.md`: two tooling defects with their bypasses.
- Untracked evidence under `target/gsd/`: 06-06-files.txt, 06-06-listed.txt, 06-06-tested.txt, 06-06-pass-head.txt, 06-06-mutants/, 06-06-equivalent-mutants.txt, 06-06-checks.sh, 06-06-first-missed.txt, 06-06-first-timeout.txt, 06-06-pass.log, 06-06-check-all.log, 06-06-container.log.

## Decisions Made

- The new test is a direct `#[test]`, not a scenario, for the same observer reason `missing_manifest_object_refuses` gives: the observer reads every tip blob and would abort the case first. It kills the mutant: with line 141 changed to `if true` the test fails at its exit-6 assertion ("a delete refuses when the manifest object is missing"), and it passes on the real code.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The mutation pass's nextest filter excludes ::oracle cases**
- **Found during:** Task 1, first pass
- **Issue:** cargo-mutants 27.1.0 drops exec bits in its build copy (0600 there, 0700 in the checkout). The unmutated baseline then failed on `guard::fork_layout::oracle` with exit 126 "Permission denied", and no mutant was tested. The same test passes in the checkout.
- **Fix:** block 1 ran with `-E '(<the plan's filter>) & !test(/::oracle$/)'`. That is 144 of 172 tests, with 28 oracle cases dropped. An oracle case runs only devflow's scripts, never wsx, so it cannot catch a mutant in these files. Logged in deferred-items.md.
- **Verification:** the baseline passed, and the pass ran 105 mutants.

**2. [Rule 3 - Blocking] The freshness control raced git's auto maintenance**
- **Found during:** Task 1, block 5
- **Issue:** the clone's control commit starts detached auto maintenance, which writes commit-graphs while the block removes the clone. The block then exits 1 "left behind" before it judges the control. Reproduced with hooks on and with hooks off.
- **Fix:** the block ran unchanged with `maintenance.auto=false` passed through GIT_CONFIG_COUNT to its children. It then exits 0 and the clone is gone. Logged in deferred-items.md.

---

**Total deviations:** 2 auto-fixed (2 blocking, both tooling). **Impact on plan:** neither changes what the pass mutates or what the checks judge.

## Issues Encountered

None beyond the deviations above.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

All 6 plans of Phase 6 are complete, and the phase is ready for verification.

## Self-Check: PASSED

- tests/harness/guard.rs contains `missing_manifest_object_refuses_a_delete`. Commit 3b0b5a6 is an ancestor of HEAD.
- target/gsd/06-06-mutants/mutants.out/outcomes.json is non-empty.
- target/gsd/06-06-checks-control and target/gsd/06-06-fresh-control are absent.

---
*Phase: 06-pre-push-guard*
*Completed: 2026-11-20*
