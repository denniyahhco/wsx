---
phase: 10-pr-cut-refusal-gates
plan: 02
subsystem: manifest
tags: [rust, manifest, wsx-check, divergence, harness, tdd]

requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-01)
    provides: "owner answer manifest-shared (D-11), D-14 kept, 04 D-12 amended, DIV-02 settlement kept"
provides:
  - "EntryKind::Shared and the `shared <path>` keyword, read by the only/modified rules"
  - "EntryKind::keyword(): the line keyword for a kind"
  - "Overlap rule: only an `only` entry against another kind refuses; Problem::Overlap carries the non-only kind"
  - "Model::is_shared(&self, path: &[u8]) -> bool, false for every personal path"
  - "wsx check accepts additions a shared entry covers; a shared entry is never stale, only redundant_builtin"
  - "Harness ManifestKind::Shared, written to .wsx.conf only"
affects: [10-04, 10-05, pr-cut gates A and B, wsx check]

actuals:
  tokens: 6824
  tasks: 2
  commits: 4
plan_head_before: e8da71901c60df174c839e3fbb5664a318382cd1
plan_head_after: 223d762a6931d32476304abc74a9de07c628d37f

tech-stack:
  added: []
  patterns:
    - "Overlap is asymmetric: (a is Only) != (b is Only) and either path covers the other"
    - "Harness entries the oracle cannot read go to .wsx.conf only, filtered by ManifestKind"

key-files:
  created: []
  modified:
    - src/model/manifest.rs
    - src/model/mod.rs
    - src/check/mod.rs
    - tests/harness/fixture.rs
    - tests/harness/check.rs

key-decisions:
  - "Problem::Overlap gains a `kind: EntryKind` field (the non-only side); the only/modified messages keep their exact text"
  - "EntryKind derives PartialOrd and Ord so distinct_entries keys on the full kind"
  - "shared_covers_a_workspace_addition carries a Clean control (shared src, nothing added, exit 0) because the harness requires one for every guard"

patterns-established:
  - "A manifest kind the oracle check does not know is exercised by rust_only scenarios with OracleSide::NotImplemented"

requirements-completed: ["PRCUT-09"]

coverage:
  - id: D1
    description: "`shared <path>` parses with the same quoting, normalisation and prefix rules as only and modified (D-11)"
    requirement: "PRCUT-09"
    verification:
      - kind: unit
        ref: "src/model/manifest.rs#model::manifest::tests::shared_line_follows_the_same_rules"
        status: pass
      - kind: unit
        ref: "src/model/manifest.rs#model::manifest::tests::any_git_path_round_trips"
        status: pass
    human_judgment: false
  - id: D2
    description: "shared overlapping only refuses naming both lines; shared may overlap modified (04 D-12 as amended)"
    requirement: "PRCUT-09"
    verification:
      - kind: unit
        ref: "src/model/manifest.rs#model::manifest::tests::shared_overlapping_only_is_refused"
        status: pass
      - kind: unit
        ref: "src/model/manifest.rs#model::manifest::tests::shared_may_overlap_modified"
        status: pass
    human_judgment: false
  - id: D3
    description: "Model::is_shared is false for any personal path (built-in or only-covered) and respects the component prefix rule"
    requirement: "PRCUT-09"
    verification:
      - kind: unit
        ref: "src/model/mod.rs#model::tests::is_shared_is_false_for_a_personal_path"
        status: pass
    human_judgment: false
  - id: D4
    description: "wsx check accepts a workspace addition a shared entry covers and still refuses it without the entry (D-14)"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/check.rs#check::shared_covers_a_workspace_addition::rust"
        status: pass
      - kind: unit
        ref: "src/check/mod.rs#check::tests::shared_covers_an_added_path"
        status: pass
    human_judgment: false
  - id: D5
    description: "A shared entry is never stale, is redundant_builtin under a built-in, and is judged apart from a modified entry of the same path"
    requirement: "PRCUT-09"
    verification:
      - kind: unit
        ref: "src/check/mod.rs#check::tests::shared_and_modified_entries_of_one_path_are_judged_apart"
        status: pass
      - kind: unit
        ref: "src/check/mod.rs#check::tests::shared_entry_under_a_builtin_is_redundant"
        status: pass
    human_judgment: false

duration: 21min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 02: The `shared` manifest kind Summary

**`shared <path>` is a third `.wsx.conf` entry kind. It is parsed by the CONF-01 rules and refused only when it overlaps an `only` entry. `Model::is_shared` never answers true for a personal path, and `wsx check` accepts the additions a shared entry covers. Check's schema stays check.v1.**

## Performance

- **Duration:** 21 min
- **Started:** 2026-12-13T18:37:23Z
- **Completed:** 2026-12-13T18:58:26Z
- **Tasks:** 2 (both TDD: RED then GREEN, no REFACTOR)
- **Files modified:** 5

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- Every commit was made with `git -C /var/home/denniyahh/Github/wsx/.worktrees/phase-10`, after the orchestrator's root-pin guard (exit 0 each time).

## Accomplishments

- `EntryKind::Shared`, the keyword table entry `(b"shared", EntryKind::Shared)`, and an unknown-kind message that names all three kinds.
- Overlap narrowed per the amended 04 D-12: an entry conflicts only when exactly one side is `only`. `Problem::Overlap` renders "a path cannot be both only and shared" for a shared line, and the only/modified messages are unchanged.
- `Model::is_shared`: `!is_personal(path)` and a `shared` entry covers it, so personal always wins (T-10-03).
- `wsx check`: `undeclared()` accepts an `Added` path that `declared_only` or `Model::is_shared` covers. `judge_entry` gives `Shared` no stale kind, `redundant_detail` says "shared", and `distinct_entries` keys on the full kind.
- Harness: `ManifestKind::Shared` goes to `.wsx.conf` only. `write_devflow_files` filters it out of `.workspace-divergence`, so the oracle check never sees the keyword (T-10-04), and preset bytes are unchanged when there is no shared entry.

## Task Commits

1. **Task 1 (tracer): a `shared src` entry lets wsx check accept an addition under src**
   - RED `0f4e74b` test(10-02): pin wsx check accepting shared additions
   - GREEN `c2b15b0` feat(10-02): accept shared manifest entries in wsx check
2. **Task 2: shared grammar, the overlap rule against `only`, kinds judged apart**
   - RED `1ce87d2` test(10-02): pin shared grammar and overlap rules
   - GREEN `223d762` feat(10-02): refuse shared overlapping only and judge kinds apart

**Plan metadata:** the docs(10-02) commit that carries this file.

## TDD Gate Compliance

| Task | RED | GREEN | REFACTOR |
|------|-----|-------|----------|
| 1 | `0f4e74b` | `c2b15b0` (descends from RED) | none needed |
| 2 | `1ce87d2` | `223d762` (descends from RED) | none needed |

**RED 1:** target `check::shared_covers_a_workspace_addition::rust` (tests/harness/check.rs), evidence `target/gsd/10-02-red-evidence.json`, classifier verdict `RED_EVIDENCE_OK`. Nextest exited 100. The subject failed on its exit-code outcome: wsx exited 4 with `.wsx.conf at the tip of workspace/dev: line 3: expected a comment or an "only <path>" or "modified <path>" line: shared src` where exit 0 was expected. Semantic assessment: the fixture built and the target ran, failing on the planned behavior (the binary did not know the keyword). The known-positive control already passed, and the clean control failed for the same reason. There was no compile, fixture or timeout fault.

**RED 2:** target `model::manifest::tests::shared_overlapping_only_is_refused` (src/model/manifest.rs), evidence `target/gsd/10-02-red-evidence-2.json`, verdict `RED_EVIDENCE_OK`. Nextest exited 100. The structural `parse(bytes) == Err(expected)` assertion passed, then the rendered message failed: it read `...; a path cannot be both only and modified: shared a` where `...; a path cannot be both only and shared: shared a` was expected. Semantic assessment: the planned assertion failed, and only the hard-coded wording was wrong. Also at RED: `shared_may_overlap_modified` and `shared_and_modified_entries_of_one_path_are_judged_apart` failed (exit 100). The grammar, round-trip, `is_shared` and redundancy tests already passed on Task 1's code.

**Mutations (both killed):**
- Task 1: `undeclared()` with `!model.is_shared(..)` replaced by `!false`. Then `check::shared_covers_a_workspace_addition::rust` exits 100, because the subject's exit code differs. Restored from a backup.
- Task 2: `overlap()` restored to the old predicate `entry.kind != *kind`. Then `model::manifest::tests::shared_may_overlap_modified` exits 100, because `modified a\nshared a\n` is refused as `Overlap { other_line: 1, kind: Shared }`. Restored from a backup.

## Verification

- `test "$(gsd_run check tdd-red-evidence target/gsd/10-02-red-evidence.json --raw --pick verdict)" = RED_EVIDENCE_OK` returned exit 0, re-run at the tracer feedback gate.
- `test "$(gsd_run check tdd-red-evidence target/gsd/10-02-red-evidence-2.json --raw --pick verdict)" = RED_EVIDENCE_OK` returned exit 0.
- Task 1 one-test loop (`check::shared_covers_a_workspace_addition::rust`, `check::tests::shared_covers_an_added_path`, `check::stale_only::rust`) returned exit 0, re-run at the tracer gate.
- Task 2 one-test loop (all seven named tests, one per command) returned exit 0.
- Also run one at a time, after the UnknownKind message change: `model::manifest::tests::escape_bytes_in_a_line_render_quoted`, `model::tests::manifest_invalid_message_names_the_line`, `model::tests::worktree_dir_invalid_message_names_the_value`, `model::tests::not_configured_message_wraps_the_reason_and_says_run_init`, `check::stale_only::oracle` and `check::self_test::oracle`. All exited 0.
- `scripts/check.sh all > target/gsd/10-02-all.log` exited 0, and its last line is `==> check.sh: all OK`. Nextest: 1726 tests run, 1726 passed, 28 skipped. This ran on the tree committed as `223d762`.
- `git diff --exit-code e8da719 HEAD -- docs/json/check.v1.schema.json` exited 0: the schema is unchanged.

## Files Created/Modified

- `src/model/manifest.rs`: `EntryKind::Shared`, `EntryKind::keyword()`, the keyword table, the overlap rule, `Problem::Overlap { kind }`, the module doc, and the new grammar and overlap tests.
- `src/model/mod.rs`: `Model::is_shared`, the updated unknown-kind message pins, and `is_shared_is_false_for_a_personal_path`.
- `src/check/mod.rs`: shared additions accepted, shared entries never stale, `distinct_entries` keyed by kind, and three unit tests.
- `tests/harness/fixture.rs`: `ManifestKind::Shared`, and the devflow writer that keeps shared entries out of `.workspace-divergence`.
- `tests/harness/check.rs`: the rust_only scenario `shared_covers_a_workspace_addition`, with known-positive and clean controls.

## Decisions Made

- `Problem::Overlap` gained a `kind: EntryKind` field naming the non-`only` side. `assert_overlap` gained a matching parameter in the GREEN commit, and all nine call sites pass it. No asserted message changed.
- `EntryKind` now derives `PartialOrd, Ord` so that `distinct_entries` can key a `BTreeSet` on `(&EntryKind, path)`.
- `redundant_detail` and the test helper `kind_word` keep their own `match`. Folding them onto `EntryKind::keyword()` would be a refactor the plan did not ask for.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The pinned cargo-nextest was missing from this worktree**
- **Found during:** Task 1 RED, the first run of `scripts/check.sh test`
- **Issue:** `check.sh` refused with `cargo-nextest ... reports 'cargo-nextest 0.9.152', expected 0.9.148`. The Homebrew copy on PATH is newer than the pin, which every branch sets to 0.9.148. The main checkout has a checkout-local `.tools/bin`, but this worktree did not.
- **Fix:** Ran `WSX_TOOLS_DIR=.tools/bin scripts/install-tools.sh install cargo-nextest`, the project's own sha256-pinned installer, writing into this checkout's ignored `.tools/bin` (`.gitignore:2:/.tools/`). The global Homebrew copy was not touched, and no repository file changed.
- **Verification:** `.tools/bin/cargo-nextest nextest --version` reports `0.9.148`, and every later `check.sh test` ran.
- **Committed in:** none (ignored, local tool).

**2. [Rule 3 - Harness rule] Added a Clean control to the Task 1 scenario**
- **Found during:** Task 1 RED
- **Issue:** The plan named only a KnownPositive control, but `wsx check` is a guard, and the harness rejects a guard scenario without a Clean control (`Rejection::GuardWithoutCleanControl`).
- **Fix:** Added a Clean control: `shared src` declared, nothing added, exit 0. This also pins end to end that a shared entry is never stale.
- **Committed in:** `0f4e74b`

**3. [Rule 2 - Test strength] Strengthened two Task 2 tests beyond their planned inputs**
- `check::tests::shared_and_modified_entries_of_one_path_are_judged_apart` checks both entry orders. The planned order alone, [Modified, Shared], already passed under the old `distinct_entries` folding, so it could not catch the bug. The reverse order did fail at RED.
- `model::tests::is_shared_is_false_for_a_personal_path` adds `shared .worktrees/x` and asserts `!is_shared(b".worktrees/x/y")`. A shared line under a built-in parses, so this exercises "personal always wins" directly (T-10-03).
- **Committed in:** `1ce87d2`

**4. [Plan path] RED evidence location**
- The evidence went to `target/gsd/10-02-red-evidence{,-2}.json` as the plan states, not to tdd.md's default `.gsd/tdd-evidence/10-02/`. `target/` is ignored, so no untracked file is left behind. The classifier accepted both records.

---

**Total deviations:** 4 (1 blocking tooling fix, 1 harness-required control, 1 test strengthening, 1 path note).
**Impact on plan:** none of these widen the plan's scope. Production code is exactly what the plan specified.

## Issues Encountered

None beyond the tooling pin above.

## Known Stubs

None.

## Threat Flags

None. No new surface beyond the plan's threat model. T-10-03, T-10-04 and T-10-05 are mitigated as registered, and T-10-SC holds: no dependency changed.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- Plans 10-04 and 10-05 (Gates A and B) can read `EntryKind::Shared` and call `Model::is_shared`.
- Neither `wsx init` nor `wsx migrate` writes a `shared` line. This plan added no writer, and none exists in `src/` (D-11: no automatic seeding).

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*

## Self-Check: PASSED

- Files: all five modified sources, both RED evidence records and `target/gsd/10-02-all.log` exist.
- Commits: `0f4e74b`, `c2b15b0`, `1ce87d2` and `223d762` are ancestors of HEAD. `gsd_run check evaluation-scope --plan 10-02 --commits-only` resolves them from the plan subjects.
