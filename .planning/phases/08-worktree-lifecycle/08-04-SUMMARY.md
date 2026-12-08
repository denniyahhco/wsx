---
phase: 08-worktree-lifecycle
plan: 04
subsystem: worktree
tags: [rust, git, worktree, wsx-new, refs-wsx-new, json-schema, if-02]
status: complete

requires:
  - phase: 08-worktree-lifecycle
    provides: "08-01: harness and Scratch fixtures; 08-03: recorded-set workspace inference (NEW_RECORD_PREFIX)"
provides:
  - "wsx new <branch> [--no-sync]: sync first (a refusal is a warning), then the branch at the workspace tip, its worktree at <wsx.worktreeDir>/<branch> and refs/wsx/new/<branch> written create-only"
  - "Refusals before anything is created: no_personal_path, protected_branch, stale_record, worktree_path_exists"
  - "docs/json/new.v1.schema.json pinned in SCHEMA_PINS"
  - "IF-02 registry check (D-15) satisfied by any devflow-layout control running the same command with the same expected exit"
  - "worktree::no_gsd_repo's Rust side enabled with sync's record and refs/wsx/new/feature/phase-1"
affects: [08-05 phase-worktree scenarios, 08-06 branch-name validation, 08-11 wsx rm record deletion]

actuals:
  tokens: 17890
  tasks: 2
  commits: 5
plan_head_before: 4415c7b3b57566f97d4a01eb4c81da445a827d52
plan_head_after: 5cf0e75

tech-stack:
  added: []
  patterns:
    - "wsx new reads all state first, refuses before any write, and writes the record last, create-only"

key-files:
  created:
    - src/worktree/new.rs
    - src/worktree/report.rs
    - docs/json/new.v1.schema.json
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/main.rs
    - src/worktree/mod.rs
    - src/git/worktrees.rs
    - src/git/merge.rs
    - src/sync/report.rs
    - docs/json/README.md
    - tests/harness/contract.rs
    - tests/harness/registry.rs
    - tests/harness/worktree.rs

key-decisions:
  - "Phase-5 D-15 widened by the operator's decision (denniyahh, option A): a no-agent-files run is satisfied by any devflow-layout control that runs the same command and expects the same exit, not only a Class::Parity / SameAsExpected one. new cannot have a parity devflow case: the oracle puts the worktree at .worktrees/phase-1, wsx at .worktrees/feature/phase-1"
  - "worktree::no_gsd_repo's Rust side is enabled here with its record expectations (sync's record and refs/wsx/new/feature/phase-1 at the branch's start), pulled forward from 08-05 Task 2 by the same operator decision; 08-05 Task 2 skips no_gsd_repo and enables only self_test and fork_layout"

patterns-established:
  - "worktree::new_records(remote): the refs only wsx writes for a new phase worktree, for rust_refs"

requirements-completed: [WTREE-01, WTREE-02, WTREE-05, CONF-06]

duration: 38min
completed: 2026-12-08
---

# Phase 8 Plan 04: wsx new Summary

**wsx new syncs the workspace (a sync refusal only warns), creates the branch at the workspace tip, its worktree at `<wsx.worktreeDir>/<branch>` and a create-only `refs/wsx/new/<branch>` record, and refuses before writing anything on a missing personal path, a protected branch, a stale record or an occupied worktree path.**

## Performance

- Started: 2026-12-08T21:08:08Z
- Completed: 2026-12-08T21:46Z
- Tasks: 2 (TDD, RED then GREEN each), plus the operator-decided closing-gate change
- Files: 14 changed (+1521 / -37)

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08`, branch `feature/phase-08`.

## Accomplishments

- `wsx new` end to end with `--json` output and a pinned v1 schema covering created, attached, existing and refused.
- The four refusals, each before any ref or directory is created.
- The closing gate `scripts/check.sh all` green: exit 0, last line `==> check.sh: all OK`, 1365 tests passed.

## Task Commits

1. Task 1 RED: `2d3e679` test(08-04): pin wsx new creating a branch, worktree and record
2. Task 1 GREEN: `e73abe3` feat(08-04): add wsx new
3. Task 2 RED: `c4b5144` test(08-04): pin wsx new's refusals
4. Task 2 GREEN: `8f26135` feat(08-04): refuse wsx new before creating anything
5. Closing gate (operator decision): `5cf0e75` test(08-04): widen D-15 to any devflow case and run no_gsd_repo's Rust side

## TDD Gate Compliance

- Task 1: `check tdd-red-evidence target/gsd/08-04-red-evidence.json` gives `RED_EVIDENCE_OK` for `contract::new_creates_the_branch_its_worktree_and_its_record`: exit 100, the binary answering exit 2, `wsx: unknown command new`. The other Task 1 subjects (`new_with_no_sync_fetches_and_merges_nothing`, `new_continues_after_a_sync_refusal`) failed at RED (1 failed each, exit 100).
- Task 2: `check tdd-red-evidence target/gsd/08-04-red-evidence-2.json` gives `RED_EVIDENCE_OK` for `contract::new_refuses_a_workspace_with_only_builtins`: exit 100, wsx new exiting 0 where 1 was expected. `new_refuses_the_workspace_branch`, `new_refuses_a_stale_record` and `new_refuses_an_occupied_worktree_path` each failed at RED (exit 100). `new_proceeds_with_one_tracked_personal_file` is the control and passed at RED, as a control must.
- GREEN commits follow each RED commit.

## Decisions Made

See key-decisions. In short: phase-5 D-15 was widened by the operator's decision, and 08-05 Task 2's `worktree::no_gsd_repo` Rust-side enablement is now done, so 08-05 skips it.

## Deviations from Plan

### Operator-decided change

**1. [Rule 4 - decided by operator] IF-02 registry checks failed once `new` joined the command table**
- **Found during:** the closing gate `scripts/check.sh all` (exit 100, 1360 of 1364 passed).
- **Issue:** `registry::no_agent_file_gaps` required a devflow-layout `Class::Parity` control; `new`'s devflow case is `fixed:` for the oracle's directory name, so `new` had no qualifying run, and all four IF-02 registry tests failed.
- **Fix:** the check accepts any devflow-layout control running the same command with the same expected exit; `worktree::no_gsd_repo` is `rust_enabled` with `rust_refs(new_records("origin"))` on its subject and its devflow counterpart. The gap message now reads "the configured fixture's devflow case".
- **Must-trip kept:** `a_command_without_a_no_agent_files_run_is_named`, `a_disabled_no_agent_files_run_is_a_gap` and `a_no_agent_files_run_that_differs_from_the_configured_fixture_is_a_gap` pass, each asserting its exact gap text on its known-bad sample.
- **Record negative control:** with `PHASE_RECORD_REF` set to `refs/wsx/new/feature/phase-2` in the working tree, `worktree::no_gsd_repo::rust` exits 100 naming `refs/wsx/new/feature/phase-2` expected and `refs/wsx/new/feature/phase-1` got; restored, it exits 0.
- **Files modified:** tests/harness/registry.rs, tests/harness/worktree.rs
- **Commit:** 5cf0e75

## Issues Encountered

None beyond the deviation above.

## Next Phase Readiness

08-05 Task 2 enables `worktree::self_test` and `worktree::fork_layout` only; `new_records` is ready for their `rust_refs`.

## Self-Check: PASSED
