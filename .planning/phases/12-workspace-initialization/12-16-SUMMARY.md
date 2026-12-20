---
phase: 12-workspace-initialization
plan: "16"
subsystem: init
tags: [rust, wsx-init, manifest, json-schema, d-29]

requires:
  - phase: 12-workspace-initialization
    provides: "12-08 idempotent rerun (D-15), 12-13 merge-first next on a manifest tip (D-24), 12-15 init.v1 pin"
provides:
  - "propose::ManifestDifference and propose::difference (entry-set comparison)"
  - "Request::declares and one shared proposal builder for both preview branches"
  - "Report.manifest_difference and Refusal::ManifestDiffers (kind manifest_differs)"
  - "init.v1 required member manifest_difference and refusal kind manifest_differs (re-pinned in place)"
  - "hook_changed_commit advice and docs/init.md Running it again rewritten for D-29"
affects: [12-17, 12-verification, init, devflow-json-consumers]

actuals:
  tokens: 14361
  tasks: 3
  commits: 7
plan_head_before: 276a03d5051029bdf44df222b720cbab23471533
plan_head_after: af233a60e4dab89bf7df8843ecce122f580f7019

tech-stack:
  added: []
  patterns:
    - "A declaring rerun on a manifest tip compares entry sets, (kind, normalized path), never bytes"
    - "On a manifest tip apply refuses manifest_differs first, then an unparsable --manifest line, then config checks"

key-files:
  created: []
  modified:
    - src/init/propose.rs
    - src/init/mod.rs
    - src/init/apply.rs
    - src/init/report.rs
    - docs/json/init.v1.schema.json
    - docs/init.md
    - tests/harness/init.rs
    - tests/harness/contract.rs

key-decisions:
  - "[auto] Entry sets are compared, not bytes: comments, order and a trailing slash change no classification (plan decision, kept)"
  - "[auto] D-29 applies whether or not a key is missing, so second_apply_is_already_initialized's other-declarations case now refuses manifest_differs (updated test)"
  - "[auto] On a manifest tip an unparsable --manifest line refuses invalid_declaration in apply, so an apply never ends in not_ready (reason: the plan made the preview not_ready but gave apply no refusal for it)"
  - "[auto] The init.v1 pin was re-pinned in place to c5405a2 (init.v1 is unshipped), not bumped to v2"

patterns-established:
  - "manifest_difference lists tip_only and proposal_only, each sorted by path bytes then kind; refusal.paths is the union of their paths, deduplicated"

requirements-completed: [INIT-02, INIT-03]

coverage:
  - id: D1
    description: "A declaring rerun whose proposal differs from the tip's manifest previews not_ready (exit 1, next null) and its apply refuses manifest_differs, writing nothing; a matching rerun completes the keys with the tip, reflog and manifest bytes unchanged"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#differing_declarations_on_a_manifest_tip_refuse"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#interrupted_apply_completes_missing_keys"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#second_apply_is_already_initialized"
        status: pass
    human_judgment: false
  - id: D2
    description: "The comparison is of entry sets: order, comments and a trailing slash do not count; a kind change and an empty preset proposal do; manifest_differs comes before config_conflict; an unmerged integration still names the merge"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::difference_compares_entry_sets"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#manifest_comparison_ignores_order_and_comments"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#manifest_file_with_an_unparsable_line_on_a_manifest_tip"
        status: pass
    human_judgment: false
  - id: D3
    description: "manifest_difference in the JSON and human report, manifest_differs in the init.v1 refusal enum and the docs/init.md refusals table, contract cases for both"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#init_doc_names_every_refusal_kind"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#init_schema_rejects_malformed_outcomes"
        status: pass
    human_judgment: false
  - id: D4
    description: "The hook_changed_commit advice no longer says a rerun accepts the commit's manifest, and a rerun after an appending hook refuses manifest_differs naming extra"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#rewriting_hook_blocks_the_config_write"
        status: pass
    human_judgment: false
  - id: D5
    description: "docs/init.md Running it again describes D-29 in prose a user can follow"
    verification: []
    human_judgment: true
    rationale: "The tests pin the refusal row and the removed sentence, not whether the new paragraph reads clearly"

duration: 33min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 16: Rerun Declarations Against the Tip's Manifest Summary

**A rerun that gives `--only`, `--modified`, `--preset` or `--manifest` on a tip that already has a `.wsx.conf` now compares the two as entry sets. If they differ, the preview is `not_ready` and `--apply` refuses `manifest_differs`, both exit 1, and `manifest_difference` shows which entries each side has alone (D-29).**

## Performance

- **Duration:** 33 min
- **Started:** 2026-12-20T04:06:42Z
- **Completed:** 2026-12-20T04:39:53Z
- **Tasks:** 3
- **Files modified:** 8

## Accomplishments

- `propose::difference` compares entries by (kind, normalized path) as sets. Line numbers, comments and order are ignored. Each side is sorted by path bytes, then kind.
- The preview's existing-manifest branch builds the proposal with the same `build_proposal` helper as the new-manifest branch whenever `Request::declares()` is true. A non-normalizing value is still exit 2. On a difference the outcome is `NotReady`, `proposal` holds the run's bytes, and `next` is null, except that 12-13's merge-first rule still names `git merge origin/develop` while the integration branch is unmerged.
- In apply, `refusal()` returns `ManifestDiffers { paths }` first on a manifest tip, before `config_conflict` and `config_locked`.
- `manifest_difference` (required, an object or null) and `manifest_differs` are now in init.v1. The pin was re-pinned in place to `c5405a2`. The human report prints one line per differing entry with its side, a not-ready verdict, and the three ways to proceed.
- The `hook_changed_commit` advice now says a rerun writes the keys only when the commit's `.wsx.conf` matches this run's declarations. docs/init.md "Running it again" describes D-29, leaves the flagless case to 12-17, and gains the `manifest_differs` refusals row.

## Task Commits

1. **Task 1 RED:** `cc271a0` test(12-16): add failing test for differing declarations on a manifest tip
2. **Task 1 GREEN:** `6b40b8f` feat(12-16): compare a rerun's declarations with the tip's manifest
3. **Task 2 RED:** `3150579` test(12-16): add failing assertions for the reported manifest difference
4. **Task 2 GREEN:** `cb11fa6` feat(12-16): report the manifest difference and publish manifest_differs
5. **Task 3 RED:** `b1378e3` test(12-16): pin the manifest comparison's edges and the hook rerun
6. **Task 3 GREEN:** `46a75c9` feat(12-16): describe D-29 reruns and stop advising manifest acceptance
7. **Coverage:** `af233a6` test(12-16): cover an unparsable --manifest line on a manifest tip

**Plan metadata:** recorded in the docs(12-16) commits that follow this SUMMARY.

## TDD Evidence

- **RED, Task 1:** `scripts/check.sh test -E 'test(=init::differing_declarations_on_a_manifest_tip_refuse)'` exited 100. The first assertion failed: the preview exited `Some(0)` with `keys_missing`, so the declarations were ignored. `.gsd/tdd-evidence/12-16/task1-red.json` gives `RED_EVIDENCE_OK` (`target_test_failed`, JUnit). Semantic assessment: a valid RED with no build or fixture fault.
- **RED, Task 2:** the same command exited 100. The test passed the Task 1 assertions and then panicked with `no entry found for key` when it indexed `object["manifest_difference"]`, because the member was absent. `task2-red.json` gives `RED_EVIDENCE_OK`. Semantic assessment: a valid RED. A missing member is the planned failure, although it shows up as an index panic rather than an `assert_eq`.
- **RED, Task 3:** `init::rewriting_hook_blocks_the_config_write` exited 100 on the advice assertion. Its new D-29 rerun assertions had already passed. `task3-red.json` gives `RED_EVIDENCE_OK`. The other Task 3 tests (`difference_compares_entry_sets`, `manifest_comparison_ignores_order_and_comments` and the two contract cases) passed at RED, which means Tasks 1 and 2 had already handled every edge they pin. Only the advice needed a change.
- **GREEN:** each verify command exited 0, run one by one. `scripts/check.sh all` exited 0 at `6b40b8f` (1921 passed), at `cb11fa6` (1921 passed), at `46a75c9` (1923 passed) and at `af233a6` (1924 passed, 27 skipped).
- **Byte-unchanged control:** in `differing_declarations_on_a_manifest_tip_refuse`, `--only notes --only scratch` previews `keys_missing` with `manifest_difference` null. Its apply is `keys_completed`, writes `wsx.pushRemote`, and leaves the workspace tip, its reflog and the `.wsx.conf` blob unchanged.
- **Mutation controls (run, then reverted):** with the kind removed from the comparison, `difference_compares_entry_sets` fails. With the manifest-tip `InvalidDeclaration` branch removed from `refusal()`, `manifest_file_with_an_unparsable_line_on_a_manifest_tip` fails.
- **Tracer feedback gate:** auto mode was on (`workflow._auto_chain_active: true`). Task 1's verify commands passed again on the committed tree, so Tasks 2 and 3 went ahead.
- **Gate compliance:** each `feat(12-16)` commit descends from a `test(12-16)` RED commit (cc271a0 to 6b40b8f, 3150579 to cb11fa6, b1378e3 to 46a75c9). No violation.

## Files Created/Modified

- `src/init/propose.rs`: `ManifestDifference` (with `paths()`), `difference`, `unparsable` (now also used by `judge`), and the unit test
- `src/init/mod.rs`: `Request::declares`, `build_proposal`, the comparison in the existing-manifest branch, `Report.manifest_difference`, `Refusal::ManifestDiffers`
- `src/init/apply.rs`: `refusal()` now checks a manifest tip first for `ManifestDiffers`, then for an unparsable `--manifest` line
- `src/init/report.rs`: the JSON member, the refusal paths, the difference lines, the verdict, the advice, and the new `hook_changed_commit` advice
- `docs/json/init.v1.schema.json`: `$defs/manifest_difference`, the required outcome member, and the `manifest_differs` kind
- `docs/init.md`: "Running it again", the `manifest_differs` row, and the `hook_changed_commit` fix text
- `tests/harness/init.rs`: three new tests, plus updates to `rewriting_hook_blocks_the_config_write` and `second_apply_is_already_initialized`
- `tests/harness/contract.rs`: the `init` pin, `MANIFEST_DIFFERS`, two `init_cases`, and the schema fixture with a differing outcome and two mutations

## Decisions Made

See `key-decisions` above. The executor prompt warned that a STATE.md note for 12-16 says `next` is null on a difference. I followed the plan instead, so an unmerged integration still names the merge. `manifest_comparison_ignores_order_and_comments` pins this.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] `second_apply_is_already_initialized` asserted the pre-D-29 behavior**
- **Found during:** Task 1 (GREEN, full gate)
- **Issue:** The test expected `already_initialized` for `--only scratch --modified src/a.txt` against the manifest `only notes`. Under D-29 that rerun must refuse.
- **Fix:** That case now expects exit 1, `manifest_differs`, and an unchanged tip, reflog, config and index. The same-flags case and the preview still expect `already_initialized`. The doc comment was updated to match.
- **Files modified:** tests/harness/init.rs
- **Verification:** the test passes, and so does `scripts/check.sh all`.
- **Committed in:** 6b40b8f

**2. [Rule 2 - Missing critical] An unparsable `--manifest` line on a manifest tip had no apply refusal**
- **Found during:** Task 1 (GREEN)
- **Issue:** The plan makes such a preview `not_ready` with `unparsable` invalid entries. Apply's `refusal()` checked invalid declarations only on a tip without a manifest, so apply would have returned outcome `not_ready` in apply mode with no `refusal.kind`.
- **Fix:** On a manifest tip, `refusal()` returns `InvalidDeclaration` after `ManifestDiffers`. `af233a6` adds `manifest_file_with_an_unparsable_line_on_a_manifest_tip`, and its mutation control fails without the fix.
- **Files modified:** src/init/apply.rs, tests/harness/init.rs
- **Committed in:** 6b40b8f, af233a6

**3. [Rule 3 - Blocking] The init.v1 schema fixture test lacked the new required member**
- **Found during:** Task 2 (GREEN, full gate)
- **Issue:** The hand-built objects in `contract::init_schema_rejects_malformed_outcomes` failed the schema after `manifest_difference` became required.
- **Fix:** I added `manifest_difference: null` to the fixture, a `differing` control, and two mutations: a missing `proposal_only` and a bogus entry kind.
- **Files modified:** tests/harness/contract.rs
- **Committed in:** cb11fa6

**4. [Process] A RED commit had a formatting miss**
- **Found during:** Task 3 (RED)
- **Issue:** I chained the formatting check without `&&`, so `b1378e3`'s first version was committed with an unformatted test file.
- **Fix:** I applied `cargo fmt` and amended that unpushed commit. `scripts/check.sh fmt` passed before the amend.
- **Committed in:** b1378e3 (amended)

---

**Total deviations:** 4 (1 bug, 1 missing critical, 1 blocking, 1 process)
**Impact on plan:** all four were needed for correctness or a green gate. No scope creep. D-31 (the flagless rerun) is still left to 12-17.

## Issues Encountered

None beyond the deviations above.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- 12-17 (D-31) can build on `Request::declares()`. A run without declaration flags is still not compared, and docs/init.md "Running it again" already says that case is described below.
- `docs/init.md`'s `workspace_moved` text still says a rerun "treats that commit's manifest as the workspace's own". That is still true for a rerun with the original declarations. 12-17 should check it against D-31.

## Self-Check: PASSED

- FOUND: src/init/propose.rs `fn difference` (count 1), docs/json/init.v1.schema.json `manifest_differs` (1) and `manifest_difference` (4), docs/init.md `manifest_differs` (1)
- Each count is 0: `The declaration flags are ignored then` in docs/init.md, `accepts its manifest` in src/init/report.rs and tests/harness/init.rs
- FOUND commits: cc271a0, 6b40b8f, 3150579, cb11fa6, b1378e3, 46a75c9, af233a6

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*
