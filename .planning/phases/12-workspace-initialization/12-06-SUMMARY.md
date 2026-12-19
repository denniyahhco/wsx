---
phase: 12-workspace-initialization
plan: "06"
subsystem: init
tags: [rust, git, init, update-ref, worktree, config]
requires:
  - phase: 12-04
    provides: "TempWorktree under a per-command root, Repo::stage_new_path/commit_staged, Git::classify_workspace_keys/write_workspace_keys"
  - phase: 12-05
    provides: "presets and --manifest proposals the apply commits"
provides:
  - "wsx init --apply on a workspace branch no worktree holds: verified manifest commit, one-ref publication, locked key write"
  - "refusals unclassified_paths, invalid_declaration, config_conflict, config_locked, commit_failed, hook_changed_commit, workspace_moved, workspace_checked_out"
  - "outcomes applied, keys_completed, already_initialized in mode apply"
  - "Repo::worktree_head"
affects: [12-07, 12-08]
actuals:
  tokens: 14600
  tasks: 2
  commits: 4
plan_head_before: fe155e96af3ab3ac9dd6cfad618b2915aba52140
plan_head_after: 6d4b208cb7d9f800577262a00fc4f582d38fc72a
tech-stack:
  added: []
  patterns:
    - "apply = preview recomputed, refusals in a fixed order, then commit/verify/publish, then keys"
    - "temporary worktree root <common>/wsx/init swept with sweep_leftovers before use"
key-files:
  created:
    - src/init/apply.rs
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/init/mod.rs
    - src/init/report.rs
    - src/git/commit.rs
    - src/git/config.rs
    - src/git/mod.rs
    - src/git/trees.rs
    - tests/harness/init.rs
key-decisions:
  - "[auto] keys_completed and already_initialized carry next null; only applied names wsx install-hooks (plan names next only for applied)"
  - "[auto] D-26 verification also requires .wsx.conf to be a regular file (mode 100644), stricter than bytes alone"
  - "[auto] a key the preview saw as conflict refuses config_conflict even if the classifying read finds no blocking record"
patterns-established:
  - "Refusal::commit() names the unpublished commit (hook_changed_commit); Report.commit names a published one"
requirements-completed: [INIT-03]
coverage:
  - id: D1
    description: "--apply --dry-run is a usage error (exit 2) naming both flags, writing nothing"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::apply_with_dry_run_is_a_usage_error"
        status: pass
    human_judgment: false
  - id: D2
    description: "--apply refuses unclassified_paths, invalid_declaration, config_conflict and config_locked with refs, config, index and common dir unchanged"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::apply_refuses_what_the_preview_does_not_accept"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
    human_judgment: false
  - id: D3
    description: "a ready preview's next is the invocation with --apply after init"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::ready_preview_names_the_apply_command"
        status: pass
    human_judgment: false
  - id: D4
    description: "--apply on a branch checked out nowhere commits .wsx.conf alone on the tip in a temporary worktree, publishes it by one reflog entry, writes the keys; reruns are already_initialized or keys_completed"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::apply_without_checkout_uses_a_temp_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_removes_a_leftover_whose_lock_is_free"
        status: pass
    human_judgment: false
duration: 23min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 06: init --apply off a checked-out-nowhere branch Summary

**`wsx init --apply` recomputes the preview, refuses unready, conflicting or locked runs before any write, and on a workspace branch no worktree holds commits `.wsx.conf` in a temporary worktree under `<common>/wsx/init`, verifies it (one parent, one added file, the proposal's bytes), moves only `refs/heads/<workspace>` from the revalidated tip in one `update-ref` transaction, then writes the four keys through the locked writer.**

## Performance

- **Duration:** about 23 min
- **Started:** 2026-12-19T01:11Z
- **Completed:** 2026-12-19T01:34:01Z
- **Tasks:** 2
- **Files modified:** 10 (1 created)

## Accomplishments

- `--apply` flag in the Init spec; `--apply --dry-run` is a usage error before any repository read (D-01).
- `init::run` dispatches to `apply::apply`, which re-runs the preview code with no saved state (D-12) and refuses in order: unclassified paths, invalid declarations (tip without a manifest only), a blocking key record, the config lock when some key is to be written (D-11, D-13).
- Commit path (D-14, D-26): sweep the init root, refuse a held branch (`workspace_checked_out`, until 12-07), `TempWorktree::create`, `stage_new_path` + `commit_staged` with hooks and signing, `worktree_head`, verification, `prepare_ref_transaction` with `RefUpdate::Update { old: tip }`, a holder re-check after prepare (abort on a new holder), commit, `finish`.
- Keys only after the commit is on the branch; a key-write race refuses with `commit` still named so a rerun completes the keys (D-15). A tip with a manifest is `already_initialized` (nothing written) or `keys_completed` (missing keys only), never a second manifest.
- Applied `next` is `wsx install-hooks`; the human report adds a line telling the user to run `wsx check`. A ready preview's `next` is `wsx init --apply` plus the value flags in argv order (D-17).

## Task Commits

1. **Task 1: Add --apply and refuse what the preview does not accept**: `6397ebf` (test, RED), `a509710` (feat, GREEN)
2. **Task 2: Commit off a branch that is checked out nowhere, verify, publish, write keys**: `5f58ff9` (test, RED), `6d4b208` (feat, GREEN)

## TDD Gate Compliance

RED evidence under `.gsd/tdd-evidence/12-06/` (gitignored), each record a nextest JUnit report from the run, each `RED_EVIDENCE_OK` from `gsd-tools check tdd-red-evidence`:

| Test | Failed at | Semantic assessment |
|------|-----------|---------------------|
| `init::apply_with_dry_run_is_a_usage_error` | message names both flags | Valid: the binary did not know `--apply`, so the usage message named only it. |
| `init::apply_refuses_what_the_preview_does_not_accept` | exit 1 expected, got 2 | Valid: the planned exit assertion; `--apply` was an unknown argument. |
| `init::ready_preview_names_the_apply_command` | `next` expected the apply command, got null | Valid: the planned assertion on `next`. |
| `init::apply_without_checkout_uses_a_temp_worktree` | outcome expected `applied`, got `ready` | Valid: Task 1's apply stopped after the refusals and wrote nothing. |

Each `test(12-06)` commit precedes its `feat(12-06)` commit.

## Verification

- The four plan commands, each run separately with `scripts/check.sh test -E 'test(=...)'`: pass.
- `contract::every_command_output_matches_its_schema`, `contract::cut_removes_a_leftover_whose_lock_is_free`: pass.
- `grep -Pc '^(?!\s*//).*(\.run|\.run_with_input|\.run_output_within)\(' src/init/apply.rs` prints 0; with one added `git.run(` call in a scratch copy it prints 1, so the guard catches the mutation.
- `scripts/check.sh all`: 1882 tests passed (27 skipped), fmt and clippy clean. `scripts/check.sh deps` and `cargo machete`: clean (no dependency added).
- Observed commit message: subject `chore(wsx): add workspace manifest`, body `Written by wsx init: the workspace's personal paths.` (the subject is asserted exactly, the body for "wsx init").
- `git worktree list --porcelain` after the apply equals its output before it, and `<common>/wsx/init` holds no directory; the test asserts both rather than recording the text.

## Files Created/Modified

- `src/init/apply.rs`: revalidation, refusals, temporary-worktree commit, D-26 verification, ref publication, key write, init sweep warning printer.
- `src/init/mod.rs`: `Request.apply`, `Mode`, `Report.mode`/`commit`, `Outcome::{Applied, KeysCompleted}`, `KeyState::Written`, eight new `Refusal` variants with `kind`/`message`/`commit`; ready-preview apply command; preview split out of `run`.
- `src/init/report.rs`: refusal JSON members `paths`, `records`, `lock`, `commit`; `mode` and `commit`; human refusal kind, records and the `wsx check` line.
- `src/cli/commands.rs`, `src/cli/mod.rs`: `APPLY_FLAG`, the `--apply --dry-run` usage error, `cwd` passed to `init::run`.
- `src/git/commit.rs`: `Repo::worktree_head`.
- `src/git/config.rs`, `src/git/trees.rs`, `src/git/mod.rs`: exports, and the dead_code expectations dropped from items that now have a caller.
- `tests/harness/init.rs`: four tests; `preview_with_no_differences` now expects the apply command as `next`.

## Decisions Made

- [auto] `keys_completed` and `already_initialized` carry `next: null`. The plan names `wsx install-hooks` only for `applied`. Easy to undo.
- [auto] Verification also requires `.wsx.conf` to be a regular file (`100644`). A hook that made it executable would otherwise pass the byte check.
- [auto] If the preview saw a key as `conflict`, apply refuses `config_conflict` even when the classifying read finds no blocking record. This keeps preview and apply in step.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added `Repo::worktree_head` to src/git/commit.rs**
- **Found during:** Task 2
- **Issue:** src/git had no primitive that reads the commit a worktree's HEAD names. apply.rs may not build git argv (D-14).
- **Fix:** one `git rev-parse --verify HEAD` child run in the worktree, parsed to one id.
- **Files modified:** src/git/commit.rs
- **Verification:** `init::apply_without_checkout_uses_a_temp_worktree` asserts the published commit; the apply.rs grep guard prints 0.
- **Committed in:** 6d4b208

**2. [Rule 3 - Blocking] Exported `KeyRecord`, `KeysOutcome`, `MODE_BLOB` and removed the dead_code expectations of the 12-04 items that now have callers**
- **Found during:** Tasks 1 and 2
- **Issue:** the 12-04 items carried `expect(dead_code)` and were not exported. An unfulfilled expectation fails clippy.
- **Fix:** export the items and drop the expectations from `classify_workspace_keys`, `write_workspace_keys`, `KeyConflict`, `KeyRecord`, `KeyScan`, `KeysOutcome`, `KeysWrite`, `stage_new_path`, `commit_staged` and `MODE_BLOB`. `commit_only`, `unstage_path` and `index_has_path` keep their 12-07 expectations.
- **Files modified:** src/git/config.rs, src/git/commit.rs, src/git/trees.rs, src/git/mod.rs
- **Committed in:** a509710, 6d4b208

**3. [Rule 1 - Consequence of D-17] Updated `init::preview_with_no_differences`**
- **Issue:** the test asserted `next: null` on a ready preview. D-17 now makes `next` the apply command.
- **Fix:** it expects `wsx init --apply --workspace workspace/empty`.
- **Committed in:** 6397ebf

---

**Total deviations:** 3 auto-fixed (2 blocking, 1 test consequence of the plan). **Impact:** no scope change and no new dependency.

## Issues Encountered

None.

## Known Stubs

- `Refusal::WorkspaceCheckedOut` is the planned interim for a workspace branch held by exactly one worktree. 12-07 Task 1 replaces it with the holder commit. It does not block this plan's goal, which is the checked-out-nowhere shape.

## Threat Flags

None. The temporary worktree, the ref transaction and the config write are all in the plan's threat register. T-12-15 has the holder re-check after prepare, T-12-16 the D-26 verification, T-12-17 the key write after publication.

## User Setup Required

None.

## Next Phase Readiness

Ready for 12-07, where the holder-worktree commit replaces the `workspace_checked_out` branch in `commit_manifest`.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*

## Self-Check: PASSED

- FOUND: src/init/apply.rs
- FOUND: .planning/phases/12-workspace-initialization/12-06-SUMMARY.md
- FOUND: 6397ebf
- FOUND: a509710
- FOUND: 5f58ff9
- FOUND: 6d4b208
