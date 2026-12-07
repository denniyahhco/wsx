---
phase: 07-workspace-sync
plan: 01
subsystem: testing
tags: [harness, comparator, outcome, scenario, sync, merge]

requires: []
provides:
  - "outcome::Tip::SameAs(String): a ref holding the same object as another ref after the action"
  - "outcome::with_rust_refs: refs only wsx writes, applied on the Rust side only"
  - "scenario::Case::rust_refs field and builder; judge applies them on Side::Rust only"
  - "outcome::CheckoutExpect::unmerged and CheckoutExpect::mid_merge: a checkout git left mid-merge on exactly these paths"
affects: [07-03, 07-04, 07-06]

actuals:
  tokens: 6060
  tasks: 2
  commits: 4
plan_head_before: ccb548ec02415c47104415a5b891355bc28a7030
plan_head_after: 6fb87b44b2be645da10dd1f8c7a206ef77cbc08d

tech-stack:
  added: []
  patterns:
    - "Rust-side-only expectation: a Case addendum merged into the expected outcome by exact ref name in judge, never in oracle_target"
    - "fields_around(name, setup, act, expected): devflow fixture, setup before the first snapshot, act between, outcome built from both snapshots"

key-files:
  created: []
  modified:
    - tests/harness/outcome.rs
    - tests/harness/scenario.rs
    - tests/harness/signing.rs

key-decisions:
  - "with_rust_refs turns RefsExpect::Unchanged into an Exactly list of every prior ref (shared unchanged_refs helper, also used by compare) with config_added empty, so the config is still compared unchanged"
  - "mid_merge reports every offending path in one CheckoutIndex mismatch, then CheckoutPending, the order compare_listed_checkouts already uses"

requirements-completed: [WSYNC-02, WSYNC-04]

coverage:
  - id: D1
    description: "A case can expect a ref only wsx writes on the Rust side; a missing record or one at another object fails that side, and the oracle side never sees it"
    requirement: "WSYNC-04"
    verification:
      - kind: unit
        ref: "scripts/check.sh test -E 'test(=outcome::rust_refs_accept_a_record_at_the_named_ref)' (and the four outcome::rust_refs_* / a_listed_record_* tests, scenario::rust_refs_pass_the_rust_side, scenario::rust_refs_are_not_applied_to_the_oracle_side)"
        status: pass
    human_judgment: false
  - id: D2
    description: "A checkout git left in a merge with exactly the named unmerged paths is an exact expectation; a clean checkout or another path fails it, and CheckoutExpect::on still fails a conflict"
    requirement: "WSYNC-02"
    verification:
      - kind: unit
        ref: "scripts/check.sh test -E 'test(=outcome::mid_merge_accepts_a_conflict_left_in_place)' (and mid_merge_reports_a_checkout_with_no_merge, mid_merge_reports_another_unmerged_path, on_reports_a_conflict_left_in_place)"
        status: pass
    human_judgment: false

duration: 17min
completed: 2026-12-06
status: complete
---

# Phase 7 Plan 01: Rust-side-only refs and mid-merge checkout expectations Summary

**The comparator can now expect sync's `refs/wsx/synced/<branch>` record on the Rust side only (`Tip::SameAs` + `with_rust_refs` + `Case::rust_refs`) and a checkout git left mid-merge on exactly named unmerged paths (`CheckoutExpect::mid_merge`), each with negative controls.**

## Performance

- **Duration:** 17 min
- **Completed:** 2026-12-06
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments

- D-18: a Parity sync case can keep oracle parity while wsx also writes its record ref; the record is judged on the Rust side only, replacing a listed entry of the same name or added beside the list.
- Pitfall 6: WSYNC-02's in-place conflict can be stated as an exact outcome (MERGE_HEAD the only marker, HEAD's tree at stage 0 outside the unmerged paths, conflict stages only on them).
- `registry_entries_match_their_scenarios` now checks `cut::self_test` ("Rust side not enabled until phase 9"), so 07-03 can enable sync's Rust side.

## Task Commits

1. **Task 1: Rust-side-only ref expectation** — RED `08b7165` (test), GREEN `66cff14` (feat)
2. **Task 2: mid-merge checkout expectation** — RED `80a5d7b` (test), GREEN `6fb87b4` (feat)

## TDD Gate Compliance

- **Task 1 RED:** `scripts/check.sh test -E 'test(=outcome::rust_refs_accept_a_record_at_the_named_ref)'` exit 100; nextest JUnit report `target/nextest/default/junit.xml`; `gsd_run check tdd-red-evidence target/gsd/07-01-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK` (reason `target_test_failed`, 1 test, 1 fail). Semantic assessment: the target failed on its assertion `left: [RefSet], right: []`; `with_rust_refs` was a stub returning the expected outcome, so the record was an extra ref. Not a build, fixture or discovery fault.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=outcome::mid_merge_accepts_a_conflict_left_in_place)'` exit 100; `gsd_run check tdd-red-evidence target/gsd/07-01-red-evidence-2.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Semantic assessment: the fixture's merge stopped with MERGE_HEAD (the act returned Ok), and the comparison failed on `left: [CheckoutIndex("work"), CheckoutPending("work")], right: []` because `mid_merge` still behaved like `on`.
- **GREEN:** every task's `<verify>` loop passed (9 named tests for Task 1, 4 for Task 2, each with `--no-tests=fail`). `scripts/check.sh all` exited 0 after each GREEN commit; the final run (`target/gsd/07-01-all.log`) ends `==> check.sh: all OK`, 1064 tests run, 1064 passed, 46 skipped.
- Evidence records live under `target/gsd/` (gitignored), as the plan names them, not under `.gsd/tdd-evidence/`.

## Files Created/Modified

- `tests/harness/outcome.rs` — `Tip::SameAs` and its compare arm, `with_rust_refs`, `unchanged_refs`, `CheckoutExpect::unmerged`/`mid_merge`, `compare_mid_merge`, 9 tests and their fixture helpers
- `tests/harness/scenario.rs` — `Case::rust_refs` and builder, Rust-side judge target via `with_rust_refs`, 2 tests, registry test retargeted to `cut::self_test`
- `tests/harness/signing.rs` — `Tip::SameAs(_)` added to the exhaustive match in `sign`

## Decisions Made

- `RefsExpect::Unchanged` plus rust_refs becomes `Exactly` over every prior ref with `config_added` empty, so the config is still compared unchanged; the list builder is shared with `compare` (`unchanged_refs`).
- `compare_mid_merge` names every offending path in one `CheckoutIndex` mismatch and pushes it before `CheckoutPending`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `tests/harness/signing.rs` matched `Tip` exhaustively**
- **Found during:** Task 1 RED
- **Issue:** adding `Tip::SameAs` broke the build in `sign`, a file outside the plan's list.
- **Fix:** `Tip::Unchanged | Tip::SameAs(_) => None` (a SameAs tip names no commit to sign).
- **Commit:** `08b7165`

**2. [Rule 3 - Blocking] Pinned cargo-nextest missing in the phase worktree**
- **Found during:** Task 1 RED
- **Issue:** the worktree has no `.tools/bin`, so `check.sh test` found the host nextest 0.9.152 and refused it (pin 0.9.148).
- **Fix:** every gate run here had the main checkout's `.tools/bin` (pinned 0.9.148) prefixed to PATH. No files changed. Filed as https://github.com/denniyahh/wsx/issues/6.

### Other

- The registry test retarget landed in the Task 1 RED commit rather than GREEN; it passes either way, and no test outcome depends on the order.

## Issues Encountered

- `requirements.mark-complete WSYNC-02 WSYNC-04` marked both Complete, though ten later plans share them and no sync code exists yet; REQUIREMENTS.md was restored to HEAD (both Pending) and the correction logged as a GSD incident (upstream gsd-core#4944).
- `state.update-progress` skipped its write: STATE.md names milestone "v0.1.0" while ROADMAP.md has no milestone headings. Left as GSD reported it.

## User Setup Required

None.

## Self-Check: PASSED

- FOUND: tests/harness/outcome.rs, tests/harness/scenario.rs, tests/harness/signing.rs
- FOUND commits: 08b7165, 66cff14, 80a5d7b, 6fb87b4 (ancestors of HEAD)
- Acceptance greps: `fn with_rust_refs` 1, `SameAs(String)` 1, `pub fn mid_merge` 1, "Rust side not enabled until phase 7" in scenario.rs: no match (rg exit 1)
