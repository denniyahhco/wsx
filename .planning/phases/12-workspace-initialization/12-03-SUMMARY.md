---
phase: 12-workspace-initialization
plan: "03"
subsystem: init
tags: [rust, init, manifest, proptest, tdd]
requires:
  - phase: 12-01
    provides: "init::propose build/judge, InvalidKind, the hidden-path lookup and check::evaluate on the candidate model"
provides:
  - "InvalidKind::{CoversNothing, Redundant, Overlap, SharedEntry, TooLarge} (covers_nothing, redundant, overlap, shared_entry, too_large)"
  - "judge: one kind per entry by a fixed precedence, every entry in proposal order, then too_large and round_trip for the whole proposal"
  - "The D-05 property: a proposal init accepts gives an empty check::evaluate"
affects: [12-05, 12-06, 12-10, init]
actuals:
  tokens: 8451
  tasks: 3
  commits: 3
plan_head_before: b60eafb1e23b72b827d66fc7e057b5c77081110d
plan_head_after: 0a379e82439f128160bbc8a726b858f033f17a39
tech-stack:
  added: []
  patterns:
    - "Init's per-entry rules run on proposal.entries, not on the parsed manifest, so every problem shows when parse stops at the first"
    - "A proptest that counts its accepted cases asserts at least one in ten instead of calling prop_assume!"
key-files:
  created: []
  modified:
    - src/init/propose.rs
key-decisions:
  - "[auto] Overlap is reported on the modified entry; the only entry goes on down the precedence, so only m/sub under modified m is also covers_nothing"
  - "[auto] too_large and round_trip are reported after the per-entry kinds (12-01 put round_trip first); a parse Problem::Overlap adds no round_trip, since an entry kind always reports it"
  - "[auto] RED evidence is one record per test, because the classifier takes one target; red.json is a copy of the all-kinds record so the plan's verify command runs"
  - "[auto] The D-05 generator builds paths from a pool of 1 to 4 names so directories are shared, and gives each change a classifying declaration 7 times in 8, plus up to 3 arbitrary extra declarations"
patterns-established:
  - "Guard tests for delivered behaviour start green and are each proved by a recorded temporary mutation"
requirements-completed: [INIT-02]
coverage:
  - id: D1
    description: "D-08: a nested or repeated declaration is redundant and names the other entry, a byte-prefix sibling is valid, an only/modified pair is an overlap on the modified entry, and an only entry covering no change is covers_nothing"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::nested_and_duplicate_declarations_are_redundant"
        status: pass
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::declaration_covering_nothing_is_invalid"
        status: pass
    human_judgment: false
  - id: D2
    description: "A shared entry is shared_entry, and the 64 KiB limit accepts 65,536 bytes and reports 65,537 as too_large with entry null"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::shared_entry_is_refused"
        status: pass
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::oversized_proposal_is_invalid"
        status: pass
    human_judgment: false
  - id: D3
    description: "D-11: all seven per-entry kinds of one proposal are reported together, each entry once, in proposal order"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::invalid_declarations_are_all_reported"
        status: pass
    human_judgment: false
  - id: D4
    description: "Guards on delivered rules: modified must equal a modified, retyped or deleted path (D-25); a hiding only entry is hides_shared_path with 20 of 25 paths, not covers_nothing (D-07); empty declarations give an empty proposal and empty values are usage problems naming the flag"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::modified_must_equal_a_changed_path"
        status: pass
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::only_hiding_a_shared_path_is_refused"
        status: pass
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::empty_declarations_give_an_empty_proposal"
        status: pass
    human_judgment: false
  - id: D5
    description: "D-05: for generated trees and declarations, every proposal init accepts gives an empty check::evaluate (384 of 2048 cases accepted)"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::accepted_proposal_passes_check_evaluate"
        status: pass
    human_judgment: false
duration: 19min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 03: Init declaration judgement Summary

**Init now refuses every declaration D-08 forbids, plus shared entries and proposals over 64 KiB. All problems are reported in one run, one kind per entry under a fixed precedence. A property test shows that any proposal init accepts gives an empty `check::evaluate`.**

## Performance

- **Duration:** 19 min
- **Started:** 2026-12-19T00:28:40Z
- **Completed:** 2026-12-19T00:47:31Z
- **Tasks:** 3
- **Files modified:** 1

## Accomplishments

- `judge` takes each entry in proposal order and reports the first kind that applies, in this order: `shared_entry`, `hides_shared_path`, `not_a_changed_path`, `overlap`, `redundant`, `redundant_builtin`, `covers_nothing`. After the entries it reports `too_large` (the parse error text, which gives the size and the 64 KiB limit), then `round_trip` for any other parse failure or entry mismatch. A parse `Problem::Overlap` adds no `round_trip`, because an entry kind already reports it.
- Five new `InvalidKind` variants, with the names init.v1 already reserved, and one doc line per kind.
- Nine tests: five RED-then-GREEN tests and four guards, each guard proved by a mutation.

## Task Commits

1. **Task 1: RED.** `6568c7c` `test(12-03): add failing tests for init declaration rules`
2. **Task 2: GREEN.** `a6bdd32` `feat(12-03): judge init declarations by D-07, D-08 and D-25`
3. **Task 3: guards.** `0a379e8` `test(12-03): guard delivered declaration rules and the D-05 property`

No refactor commit was needed.

## TDD Gate Compliance

RED, then GREEN, then the guard commit, in that order in `git log`. Each RED record is under `.gsd/tdd-evidence/12-03/` (git-ignored). Each came from its own `scripts/check.sh test -E 'test(=init::propose::tests::NAME)'` run, exited 100 on the fresh `target/nextest/default/junit.xml`, and gave `RED_EVIDENCE_OK` from `check tdd-red-evidence`:

| Record | Failing assertion against 12-01's judge | Semantic assessment |
|--------|------------------------------------------|---------------------|
| `red-nested_and_duplicate_declarations_are_redundant.json` | `left: []`, `right: [("redundant", Some(2))]` | The target ran. Parse accepts same-kind nesting, so 12-01 reported nothing. |
| `red-declaration_covering_nothing_is_invalid.json` | `left: []`, `right: [("covers_nothing", Some(1))]` | The target ran. Check raises `stale_only` only for a carried path. |
| `red-shared_entry_is_refused.json` | `left: []`, `right: [("shared_entry", Some(1))]` | The target ran. `judge_entry` ignores shared entries. |
| `red-oversized_proposal_is_invalid.json` | 65537 bytes: `left: [("round_trip", None)]`, `right: [("too_large", None)]` | The 65,536-byte case passed, and the 65,537-byte case failed on the planned kind. |
| `red-invalid_declarations_are_all_reported.json` (also copied to `red.json`) | 12-01 reported round_trip, hides_shared_path, not_a_changed_path and redundant_builtin | overlap, redundant, shared_entry and covers_nothing were missing. |

GREEN: all five tests pass. The two 12-01 regressions also pass, each run on its own: `init::propose::tests::proposal_round_trips` and `init::preview_lists_every_difference`.

## Guard Mutations

Each mutation was applied to the working file and the test was run with its exact filter. The saved file was then written back (`restored: true`, byte-identical) before the commit.

| Test | Mutation | Failing assertion | Revert |
|------|----------|-------------------|--------|
| `modified_must_equal_a_changed_path` | In NotAChangedPath, compare `covers(&entry.path, &change.path)` instead of equality | `left: [("not_a_changed_path", Some(3))]`, `right: [... Some(3)), ("not_a_changed_path", Some(4))]`: `modified src` was accepted | restored |
| `only_hiding_a_shared_path_is_refused` | Move the CoversNothing arm ahead of HidesSharedPath | `left: [("covers_nothing", Some(1))]`, `right: [("hides_shared_path", Some(1))]` | restored |
| `empty_declarations_give_an_empty_proposal` | `normalized` filters out empty values | `an empty --only value was accepted` | restored |
| `accepted_proposal_passes_check_evaluate` | Drop the HidesSharedPath arm from `judge_entry` | Minimal case: `init accepted "only 0\n" over [Added 0/0/\x01] with integration {0/0/0}, and check found [StaleOnly 0]` | restored |

Property case count: 2048 cases configured and run, 384 accepted (18.75%, above the one-in-ten floor the test asserts). The count came from `cargo nextest run --no-capture` on that test.

## Files Created/Modified

- `src/init/propose.rs`: the five kinds, `judge` and the new `judge_entry` with the precedence, and nine tests with their helpers (`proposal_of`, `candidate`, `carried`, `lookup`, `judged`).

## Decisions Made

See `key-decisions` above. Each is `[auto]`: routine, reversible, and kept inside `propose.rs`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Accuracy] The overlap case also hides a shared path**
- **Found during:** Task 1
- **Issue:** For `modified a/x` to pass D-25, `a/x` must be a modified, retyped or deleted path, so the integration branch carries it. `only a` therefore hides it, and before GREEN 12-01 reported `hides_shared_path` as well as the `round_trip` the plan named.
- **Fix:** The test expects `[("hides_shared_path", Some(1)), ("overlap", Some(2))]`, with the overlap detail naming `line 1: only a`.
- **Commit:** 6568c7c

**2. [Rule 3 - Blocking] RED evidence split into one record per test**
- **Found during:** Task 1
- **Issue:** The plan names one `red.json` listing all five tests, but `check tdd-red-evidence` takes one `targetTest` per record. CLAUDE.md also forbids a union filter.
- **Fix:** Five records, each from its own exact-filter run. `red.json` is a copy of the all-kinds record, so the plan's verify command runs and passes.

---

**Total deviations:** 2 (1 Rule 1 accuracy, 1 Rule 3 blocking).
**Impact on plan:** No scope change.

## Issues Encountered

- Between the RED and GREEN commits, the RED commit had a dead-code warning for the five unconstructed variants. GREEN constructs them, and `scripts/check.sh all` passed after GREEN (1869 tests) and after Task 3 (1873 tests).

## Threat Flags

None. The change is pure judgement over in-memory inputs: no new I/O, flag or schema field.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- 12-05's `--manifest` path can build a `Proposal` from parsed entries and call `judge` unchanged: shared entries and size are already judged.
- D-23 asks `docs/init.md` to say that init can refuse an edited manifest `wsx check` would accept (nesting, covers-nothing). That belongs to the plan that writes `docs/init.md`.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*

## Self-Check: PASSED

- FOUND: src/init/propose.rs
- FOUND: 6568c7c
- FOUND: a6bdd32
- FOUND: 0a379e8
