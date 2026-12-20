---
phase: 12-workspace-initialization
plan: "13"
subsystem: init
tags: [rust, wsx-init, ancestry, integration-merge, gap-closure, cr-01, wr-01]

requires:
  - phase: 12-workspace-initialization
    provides: "init preview and apply (12-01, 12-06, 12-07), the existing-manifest branch (12-08), the protected-workspace refusal (12-12)"
provides:
  - "Refusal::IntegrationNotMerged { integration } with kind integration_not_merged, checked first by apply's refusal() on a tip without a manifest"
  - "preview reads Repo::is_ancestor once per run with ?, for both branches; no unwrap_or(true) fallback and no constant integration_merged"
  - "ready requires integration_merged; next orders merge, apply, then the existing suggestions"
  - "existing-manifest next by outcome (keys_missing names apply_command, already_initialized with problems names wsx check), replaced by the merge whenever the integration is unmerged"
  - "init.v1 refusal enum lists integration_not_merged (re-pinned in SCHEMA_PINS); docs/init.md refusals row, Next steps and Running it again text"
  - "tests init::declared_unmerged_integration_is_not_ready, init::keys_missing_names_the_apply_command, init::existing_manifest_reports_an_unmerged_integration; contract cases not_ready_unmerged, refused_integration_not_merged and the keys_missing next"
  - "GitHub issues #102 (CR-01) and #103 (WR-01), label bug"
affects: [12-14, 12-15, 12-16, 12-17, phase-12-verification]

actuals:
  tokens: 7886
  tasks: 3
  commits: 8
plan_head_before: 1770ce04f9499614b31324f79939f45da33d3b51
plan_head_after: 785c8603f6c73230b594159185825779415136d9

tech-stack:
  added: []
  patterns:
    - "ancestry is read once, before the preview branches, and propagated as a git error; never defaulted"
    - "on the existing-manifest branch the merge is the last assignment to next, so later next rules cannot drop it"

key-files:
  created: []
  modified:
    - src/init/mod.rs
    - src/init/apply.rs
    - src/init/report.rs
    - docs/json/init.v1.schema.json
    - docs/init.md
    - tests/harness/init.rs
    - tests/harness/contract.rs
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md

key-decisions:
  - "[auto] An unmerged integration blocks readiness and apply on a tip without a manifest (plan decision; reversible in ready and refusal())"
  - "[auto] On a tip with a manifest an unmerged integration is reported and names the merge next on every outcome but changes neither the outcome nor apply (D-15, D-24; plan decision)"
  - "[auto] init.v1 is edited in place and its SCHEMA_PINS row updated instead of bumping to init.v2: init.v1 has not reached develop or main (merge-base checked), and plans 12-15 to 12-17 also edit it in place. Reversible; docs/json/README.md says a committed schema never changes, so the operator should confirm this at phase close"
  - "[auto] The human 'wsx sync cannot run before init' clause is printed only on a tip without a manifest; on a manifest tip init may already have run"

patterns-established:
  - "A gap-closure fix whose defect hid behind a forced value gets a test where that value is observable: every difference declared, so only the ancestry decides"

requirements-completed: [INIT-01, INIT-03]

coverage:
  - id: D1
    description: "A fully declared but unmerged workspace previews not_ready (exit 1) with integration_merged false and next git merge origin/develop; --apply refuses integration_not_merged naming origin/develop and writes nothing; after the merge it is ready, applies and wsx check passes"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::declared_unmerged_integration_is_not_ready"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::unmerged_integration_names_a_plain_merge"
        status: pass
    human_judgment: false
  - id: D2
    description: "On a manifest tip, integration_merged reports the real ancestry and next is the merge on already_initialized, keys_missing, a conflicting-key not_ready and the existing_manifest_invalid refusal; merged keys_missing names wsx init --apply with the run's flags"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::existing_manifest_reports_an_unmerged_integration"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::keys_missing_names_the_apply_command"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::existing_manifest_problems_are_reported_not_blocking"
        status: pass
    human_judgment: false
  - id: D3
    description: "integration_not_merged is in the init.v1 refusal enum and the docs/init.md refusals table, produced by a contract case, and the schema pin matches"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::init_doc_names_every_refusal_kind"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::schema_files_match_their_pins"
        status: pass
    human_judgment: false

duration: 31min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 13: Unmerged integration blocks init, keys_missing names its next command Summary

**`wsx init` now reads the integration ancestry on every run and propagates a failing read as a git error. A fully declared but unmerged workspace previews `not_ready` with `git merge origin/develop` next. `--apply` refuses with the new kind `integration_not_merged` before it writes anything. On a tip that already has a manifest, the real ancestry is reported and the merge comes first in `next`. A `keys_missing` preview names `wsx init --apply` with the run's flags. Closes CR-01 (#102) and WR-01 (#103).**

## Performance

- **Duration:** about 31 min
- **Started:** 2026-12-20T02:48:20Z
- **Completed:** 2026-12-20T03:19Z
- **Tasks:** 3
- **Files modified:** 8

## Accomplishments

- Filed [#102](https://github.com/denniyahhco/wsx/issues/102) (CR-01) and [#103](https://github.com/denniyahhco/wsx/issues/103) (WR-01). Both have the `bug` label and the sections `## Problem`, `## Fix`, `## Attribution`, `## Priority` and `## Estimate`. #102's Attribution names d2d0c8b and #103's names 35d9441. Both name the AI executor and the safeguard that was missed.
- `preview` reads `repo.is_ancestor(git, integration.tip, workspace_tip)?` once, before it splits into the two branches. The `!undeclared || ... unwrap_or(true)` expression and the constant `integration_merged: true` are gone (grep counts 0 and 0).
- On a tip without a manifest, `ready` now requires `integration_merged`, and `next` is ordered: merge, then apply, then the `--manifest` and suggestion rules. `apply::refusal()` returns `IntegrationNotMerged { integration: merge_target(..) }` before the unclassified-paths check. `merge_target` is factored out of `merge_command` so both use the same target.
- On a tip with a manifest, `next` is set by outcome: `KeysMissing` gives `apply_command(request)` and `AlreadyInitialized` with check problems gives `wsx check`. The last assignment replaces `next` with `merge_command` whenever the integration is unmerged.
- In report.rs, the advice for an `integration_not_merged` refusal is "git merge <integration>, then run init again". The `not_ready` verdict names the unmerged integration before the counts.
- init.v1 lists `integration_not_merged`, and its `SCHEMA_PINS` row was updated. docs/init.md gains the refusals row, a Next steps paragraph about the block and the always-read ancestry, the Running it again text for `keys_missing` and unmerged manifest tips, and the not_ready exit-code row.
- Ledger rows CR-01 and WR-01 are `fixed`: #102 with fix commit 7150048 and #103 with fix commit 7836f8e.

## Task Commits

1. **Task 1: CR-01 issue, block a declared but unmerged workspace (tracer, TDD)**
   - RED `912b1a6`: test(12-13): add failing test for a declared but unmerged integration
   - GREEN `7150048`: fix(12-13): refuse init while the integration branch is unmerged (`Fixes #102`)
2. **Task 2: WR-01 issue, next on a manifest tip with the merge first (TDD)**
   - RED `2d60114`: test(12-13): add failing tests for next on a manifest tip
   - GREEN `7836f8e`: fix(12-13): name the next command on a tip with a manifest (`Fixes #103`)
3. **Task 3: schema, docs, contract, ledger (TDD)**
   - RED `2aefd19`: test(12-13): add contract cases for an unmerged integration
   - GREEN `0f5d008`: fix(12-13): publish integration_not_merged in init.v1 and docs (`Fixes #102`)
   - `f0e1579`: docs(12-13): close CR-01 and WR-01 in the review ledger
   - `785c860`: fix(12-13): re-pin the unshipped init.v1 schema after its enum edit (deviation 1)

## TDD record

Every RED record is under `.gsd/tdd-evidence/12-13/`, which is gitignored. Each holds the nextest JUnit report of the actual run, and `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`, 1 failing target) for all of them.

- **Task 1 RED** (`task1-red.json`). `scripts/check.sh test -E 'test(=init::declared_unmerged_integration_is_not_ready)'` exited 100. It failed at `tests/harness/init.rs:754` on the first exit-code assertion, `left: Some(0) right: Some(1)`. The preview was `ready` with `integration_merged` true and `next` `wsx init --apply ... --modified src/b.txt`, which is exactly the CR-01 defect. Semantic assessment: valid. The target ran and failed on the planned assertion, with no build, fixture or setup fault.
- **Task 1 GREEN.** Both verify commands exited 0 when run on their own, and `scripts/check.sh all` exited 0 (1909 passed, 27 skipped). Tracer feedback gate: auto mode is active (`_auto_chain_active: true`). The gate re-ran both verify commands at 7150048, they exited 0, and expansion continued. The merged control in the same test shows the merged case is not blocked: after `git merge --no-edit origin/develop` the preview is `ready` (exit 0) with `integration_merged` true, `lab.applied` gives `applied`, and `wsx check --json` exits 0.
- **Task 2 RED** (`task2-red-unmerged.json`, `task2-red-keys-missing.json`). `init::existing_manifest_reports_an_unmerged_integration` failed at `tests/harness/init.rs:2097` with `left: String("wsx check") right: "git merge origin/develop"`. The `integration_merged` false assertion just before it already passed, which pins Task 1's read on the manifest tip. `init::keys_missing_names_the_apply_command` failed at `:2060` with `left: Null`. Semantic assessment: both are valid and failed on the planned `next` assertion.
- **Task 2 GREEN.** All three verify commands exited 0, and `scripts/check.sh all` exited 0 (1911 passed, 27 skipped). The merged control passed: after the merge the `keys_missing` run has `integration_merged` true and `next` `wsx init --apply --push-remote origin --only notes`.
- **Task 3 RED** (`task3-red.json`). `contract::every_command_output_matches_its_schema` failed at `tests/harness/contract.rs:10080` on exactly one case, `init refused_integration_not_merged`, which did not match init.v1 because the kind was missing from the enum. Semantic assessment: valid.
- **Task 3 GREEN.** Both contract tests exited 0. The first full `scripts/check.sh all` after the ledger commit exited 100 because of the schema pin (deviation 1). After the re-pin, `scripts/check.sh all` exited 0 at 785c860 (1911 passed, 27 skipped).

TDD gate: every `fix(12-13)` commit descends from a `test(12-13)` commit of its task (912b1a6 before 7150048, 2d60114 before 7836f8e, 2aefd19 before 0f5d008). No violation.

## Files Created/Modified

- `src/init/mod.rs`: `Refusal::IntegrationNotMerged`, `shown_name`, the single ancestry read, `ready` and `next` ordering, the existing-manifest `next` by outcome, `merge_target`
- `src/init/apply.rs`: `integration_not_merged` first in `refusal()` on a tip without a manifest, plus the module and function docs
- `src/init/report.rs`: advice, the not_ready verdict, and the merge diagnostic worded by tip
- `docs/json/init.v1.schema.json`: the enum value
- `docs/init.md`: the refusals row, Next steps, Running it again and the exit codes row
- `tests/harness/init.rs`: three new tests
- `tests/harness/contract.rs`: two init cases, the keys_missing `next` assertion, `unmerged` and `UNMERGED_DECLARED`, and the init.v1 pin
- `.planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md`: CR-01 and WR-01 marked `fixed`

## Decisions Made

- The plan's [auto] decisions hold as written: an unmerged integration blocks only on a tip without a manifest, and every preview path names the plain `git merge`.
- I read the ancestry once, before the two preview branches split, rather than once in each branch. It is the same `?` read and covers both branches, including the `existing_manifest_invalid` case.
- init.v1 was re-pinned in place (deviation 1).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The init.v1 schema pin blocked `scripts/check.sh all`**
- **Found during:** Task 3, the final gate
- **Issue:** The plan adds `integration_not_merged` to `init.v1.schema.json` but does not mention `SCHEMA_PINS`. `contract::schema_files_match_their_pins` and `contract::a_schema_edit_without_a_version_bump_fails` failed because the blob changed from `c5a19a5` to `31e550a`. docs/json/README.md says a committed schema never changes and that an added enum value needs a new version.
- **Fix:** I updated the `("init", 1, ...)` pin to `31e550a82162c8ae5a2677e4460b6dcccc608824` and did not add init.v2. `git merge-base --is-ancestor 16908d3` shows that init.v1 is on none of origin/develop, origin/main, develop, main or workspace/denniyahh. Plans 12-15, 12-16 and 12-17 also edit init.v1 in place. This is recorded as an [auto] decision. It is reversible, and the operator should confirm it at phase close or ask for a v2 bump.
- **Files modified:** tests/harness/contract.rs
- **Verification:** both pin tests exit 0, and `scripts/check.sh all` exits 0.
- **Committed in:** 785c860
- **Side effect:** commits 0f5d008 and f0e1579 fail the pin test on their own. I gated 0f5d008 on the two targeted contract tests, not on the full suite, so a bisect that lands on either commit will see that failure.

**2. [Rule 3 - Blocking] The pinned cargo-nextest was not on PATH in the phase worktree**
- Every gate ran with `PATH=/var/home/denniyahh/Github/wsx/.tools/bin:$PATH`, as the dispatch instructed. `check.sh` printed `cargo nextest: cargo-nextest 0.9.148 OK`. Nothing in the repository changed.

**3. [Rule 1 - Bug] The human merge line said "wsx sync cannot run before init" on a manifest tip**
- **Found during:** Task 2
- **Issue:** Before this plan the line never printed on a manifest tip, because `integration_merged` was a constant true there. With the real ancestry it would print on an `already_initialized` tip, where init has already run.
- **Fix:** That clause now prints only when the tip has no manifest.
- **Committed in:** 7836f8e

**4. [Process] Task 3 has four commits**
- The plan names the RED, fix and ledger commits. The re-pin (deviation 1) is a fourth.

---

**Total deviations:** 4 (2 blocking, 1 bug, 1 process). **Impact:** no new CLI flag or JSON member and no scope beyond CR-01 and WR-01. The in-place schema edit needs the operator's confirmation.

## Issues Encountered

- #102 and #103 stay open until the `Fixes` trailers reach the default branch.
- The orchestrator's `.planning/config.json` change stayed unstaged in every commit.

## Threat surface

T-12-34 is mitigated: readiness requires the ancestry, and apply refuses `integration_not_merged` before it writes anything. The harness test and the merged control prove both. T-12-35 is mitigated: the ancestry read propagates its error with `?`, and the grep gate returns 0 `unwrap_or(true)`. No test injects a failing ancestry read, so the exit-6 path is covered only by the code and by `is_ancestor`'s own contract. T-12-36 is mitigated: `keys_missing` names the apply command, or the merge while the integration is unmerged, and the harness and contract cover it. No new crate (T-12-SC). No new surface beyond the threat model.

## User Setup Required

None.

## Next Phase Readiness

- CR-01 and WR-01 are closed. The `next` values that 12-16 and 12-17 set on the existing-manifest branch must stay before its final merge assignment, so they cannot drop the merge.
- Operator decision: confirm the in-place init.v1 re-pin, or ask for an init.v2 bump.
- Ready for 12-14.

## Self-Check: PASSED

- Files: src/init/mod.rs, src/init/apply.rs, src/init/report.rs, docs/json/init.v1.schema.json, docs/init.md, tests/harness/init.rs, tests/harness/contract.rs and 12-REVIEW-DISPOSITION.md are all present and modified.
- Commits 912b1a6, 7150048, 2d60114, 7836f8e, 2aefd19, 0f5d008, f0e1579 and 785c860 are all in `1770ce0..HEAD` (8 measured).
- Acceptance: `unwrap_or(true)` 0 and `integration_merged: true` 0 in non-comment lines of mod.rs. `integration_not_merged` count is 1 in the schema and 2 in docs/init.md. One CR-01 and one WR-01 `fixed` row. #102 and #103 are open with the label `bug` and all five headings. RED evidence is `RED_EVIDENCE_OK` ×4.
- All seven named verify tests exit 0 when run separately at 785c860. `scripts/check.sh all` exits 0 at 785c860 (1911 passed, 27 skipped).

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*
