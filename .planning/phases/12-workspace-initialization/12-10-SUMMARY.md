---
phase: 12-workspace-initialization
plan: "10"
subsystem: docs
tags: [rust, docs, init, json-schema, contract, git-compatibility]
requires:
  - phase: 12-08
    provides: "init's reruns, conflicts, late lock and the injection tests for workspace_moved and workspace_checked_out"
  - phase: 12-09
    provides: "end-to-end init flows on both commit paths"
provides:
  - "docs/init.md: the user reference for wsx init, with Refusals and invalid-declaration tables"
  - "docs/legacy-wsx.md: the public Python 0.1.0 migration checklist existing_manifest_invalid points to"
  - "init rows in docs/exit-codes.md and an init paragraph in README"
  - "init_cases covering every black-box-reachable init outcome and refusal, validated against init.v1"
  - "contract::init_doc_names_every_refusal_kind keeping docs/init.md aligned with init.v1's kinds"
  - "init and init --apply on the Git-compatibility lane"
affects: [12-11, phase-14, phase-15]
actuals:
  tokens: 11741
  tasks: 2
  commits: 2
plan_head_before: b3ed8bfa6371206614c49bce971cb1d0edc09103
plan_head_after: 728fbc4ad938eaea6c827a397109b3ff9978eceb
tech-stack:
  added: []
  patterns:
    - "A doc-coverage test reads the schema's kind enums and the doc's tables through one helper, so its controls run the same helper on mutated copies of the text"
key-files:
  created:
    - docs/init.md
    - docs/legacy-wsx.md
  modified:
    - docs/exit-codes.md
    - README.md
    - tests/harness/contract.rs
    - tests/cli.rs
key-decisions:
  - "[auto] docs/init.md names .claude and .codex as the two agent directories the agents preset leaves out: IF-02's scan covers src/*.rs only, and users need the names to declare them with --only"
  - "[auto] The doc-coverage test requires each kind as a row of its own table (refusal.kind or invalid.kind), stricter than the plan's 'appears in backticks'"
  - "[auto] The legacy checklist's Phase 15 and DevFlow sentence became a general note to keep files other tooling still reads, and its REQUIREMENTS.md link became a pointer to docs/init.md, since neither reaches public readers"
requirements-completed: [INIT-02, INIT-03]
coverage:
  - id: D1
    description: "docs/init.md documents preview, --apply, flags, settings, classification (stricter than wsx check, D-23), presets (D-22), --manifest (D-21), write order, the holder-path window and its git reset/git revert recovery (D-28), reruns, next steps and a Refusals table per kind"
    requirement: INIT-03
    verification:
      - kind: other
        ref: "grep -c '^## Refusals' docs/init.md (1); grep -c 'git revert' docs/init.md (3)"
        status: pass
      - kind: unit
        ref: "tests/harness/contract.rs#contract::init_doc_names_every_refusal_kind"
        status: pass
    human_judgment: true
    rationale: "Whether the prose reads clearly for a user is a judgment no test makes; the kind coverage is automated"
  - id: D2
    description: "docs/legacy-wsx.md publishes the migration checklist without owner, project-count or machine details"
    requirement: INIT-02
    verification:
      - kind: other
        ref: "grep -c '^# Moving a Python wsx 0.1.0 project to Rust wsx' docs/legacy-wsx.md (1); grep -ci 'work PC' docs/legacy-wsx.md (0)"
        status: pass
    human_judgment: true
    rationale: "No personal or private-project detail in a public doc is checked by reading, beyond the one grep"
  - id: D3
    description: "exit-codes.md links init.md and lists init in the exit 0 and 1 rows; README links docs/init.md"
    verification:
      - kind: other
        ref: "grep -c '(init.md)' docs/exit-codes.md (1); grep -c 'docs/init.md' README.md (1)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Every black-box-reachable init outcome and refusal validates against init.v1 with its exit code and kind"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_has_a_pinned_schema"
        status: pass
    human_judgment: false
  - id: D5
    description: "init --json and init --apply --json refuse git_too_old (exit 6) under Git 2.54 after only git --version"
    verification:
      - kind: integration
        ref: "tests/cli.rs#git_compatibility_refuses_before_effects"
        status: pass
    human_judgment: false
duration: 13min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 10: Init docs and contract Summary

**`docs/init.md` documents `wsx init` end to end, with a Refusals table for all eleven refusal kinds and a table for all ten invalid-declaration kinds. `docs/legacy-wsx.md` publishes the Python 0.1.0 checklist. The contract validates 16 new init cases against init.v1, a doc test keeps the tables matched to the schema's enums, and init is on the Git-compatibility lane.**

## Performance

- **Duration:** 13 min
- **Started:** 2026-12-19T02:33:10Z
- **Completed:** 2026-12-19T02:46:13Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- `docs/init.md` covers: what the preview shows; the four settings and their sources; the bare `--base-ref` rule; the offline rule; classification, and init being stricter than `wsx check`; the presets, with the agents list and why `.claude` and `.codex` are left out; `--manifest` and paths starting with `-`; apply order and the fixed commit message; the holder and temporary paths; the holder-path window and how to recover with `git reset` or `git revert`; reruns; the D-24 merge guidance; the refusal tables; exit codes.
- `docs/legacy-wsx.md`: the same title and all four checklist sections, with the owner, project-count and uninspected-machine sentences removed. It ends with a pointer to `init.md`. The `existing_manifest_invalid` refusal already names this path.
- `init_cases` gained `applied_holder`, `applied_temporary`, `keys_missing`, `keys_completed`, `already_initialized_preview`, `already_initialized_apply` and the refusals `unclassified_paths`, `invalid_declaration`, `existing_manifest_invalid`, `config_conflict`, `config_locked`, `operation_in_progress`, `worktree_manifest_exists`, `commit_failed` and `hook_changed_commit`. Both exhaustive contract tests (`every` and `schema`) run them. `workspace_moved` and `workspace_checked_out` need a race: 12-08's injection unit tests produce them, and 12-01's schema mutation test pins the enum.
- `contract::init_doc_names_every_refusal_kind` reads both kind enums from `docs/json/init.v1.schema.json`. It fails when a kind has no row in its table, when a row names a kind the enum lacks, or when `docs/legacy-wsx.md` is missing. Its controls remove each row in turn, add an unknown kind and drop the legacy file, and each change is reported.

## Task Commits

1. **Task 1: init and legacy docs, exit-codes and README** - `4a628dd` (docs)
2. **Task 2: init outcome cases, doc coverage test, Git-compatibility rows** - `728fbc4` (test)

## Verification

| Command | Result |
|---|---|
| `git diff --check` on the four docs | exit 0 |
| Task 1's six acceptance greps | 1, 1, 1, 3, 1, 0 (all as expected) |
| `scripts/check.sh test -E 'test(=contract::every_command_output_matches_its_schema)'` | 1 passed |
| `scripts/check.sh test -E 'test(=contract::every_command_has_a_pinned_schema)'` | 1 passed |
| `scripts/check.sh test -E 'test(=contract::init_doc_names_every_refusal_kind)'` | 1 passed |
| `scripts/check.sh test -E 'test(=git_compatibility_refuses_before_effects)'` | 1 passed |
| `scripts/check.sh all` | 1906 passed, 27 skipped, exit 0 |
| `cargo machete`, `scripts/check.sh deps` | clean |

Discriminating control: changing the `commit_failed` case's expected kind to `hook_changed_commit` made `every_command_output_matches_its_schema` fail (left `commit_failed`, right `hook_changed_commit`). After the revert it passes.

No schema change and no pin change were needed.

## Decisions Made

- The agents-preset section names `.claude` and `.codex`. IF-02's scan covers only `src/*.rs`, and users need the names to declare them with `--only`.
- The doc test requires each kind as a row in its own table, which is stricter than "appears in backticks".
- The legacy checklist's Phase 15 and DevFlow sentence became a general note about other tooling's files. Its `REQUIREMENTS.md` link became a pointer to `init.md`.

## Deviations from Plan

None. The plan was executed as written; the three wording choices above are recorded as decisions.

## Issues Encountered

None.

## Known Stubs

None.

## User Setup Required

None.

## Next Phase Readiness

Ready for 12-11. Devflow (Phase 14) can read `docs/init.md` and `init.v1` instead of the code.

## Self-Check: PASSED

- FOUND docs/init.md
- FOUND docs/legacy-wsx.md
- FOUND 4a628dd
- FOUND 728fbc4

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*
