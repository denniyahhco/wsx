---
phase: 12-workspace-initialization
plan: "08"
subsystem: init
tags: [rust, git, init, idempotency, concurrency, config]
requires:
  - phase: 12-04
    provides: "Git::classify_workspace_keys, KeyRecord, KeyConflict, KeyScan"
  - phase: 12-06
    provides: "temporary-path publish with the old-value transaction and the post-prepare worktree listing; late config lock refusal"
  - phase: 12-07
    provides: "holder path, verify_commit Moved, the apply.rs tests module"
provides:
  - "#[cfg(test)] apply::tests::{Stage, inject, set_hook} with four injection points: BeforeCommit, InHolderWindow, BeforePublish, AfterPrepare"
  - "preview key states from classify_workspace_keys across every scope and origin; Key.records for conflicts; conflicting records under each key in the human report"
  - "differences classified by an existing tip manifest, next wsx check when it has check problems"
  - "ten tests: four unit tests for moves and checkouts, six harness tests for reruns, interruptions, legacy manifests, key conflicts and a late lock"
affects: [12-09, 12-10, 12-11]
actuals:
  tokens: 13170
  tasks: 3
  commits: 5
plan_head_before: 62479d20655c733286d17f07ce11b42a1496eb0b
plan_head_after: 5f6bc0da81abf98bb7204ca312f75f99a7d81f92
tech-stack:
  added: []
  patterns:
    - "init's test-only hooks copy cut's: a thread-local FnMut(Stage) and an inject call under #[cfg(test)] at each stage"
    - "preview keys judged by one lock-free classifying read; apply's pre-commit refusal re-reads the same way"
key-files:
  created: []
  modified:
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - tests/harness/init.rs
key-decisions:
  - "[auto] An existing tip manifest's check problems set next to wsx check only when the outcome is not NotReady, so a conflicting key keeps next null as Task 3 asks; --apply still clears next (it wrote nothing)"
  - "[auto] Key.existing is the first conflicting record's value, else the first record's, else Setting.configured; JSON keeps its init.v1 members (no records member), the human report lists the records"
  - "[auto] Report.config_lock carries the lock the preview's read saw; the human preview lists it under the information heading, and JSON is unchanged"
  - "[auto] Key records are not repeated under the keys when a config_conflict refusal already lists them"
requirements-completed: [INIT-03]
coverage:
  - id: D1
    description: "A workspace branch moved before publication on the temporary path refuses workspace_moved: the branch keeps the other writer's commit, no wsx/init worktree remains, no key is set"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::moved_workspace_refuses_publish"
        status: pass
    human_judgment: false
  - id: D2
    description: "A holder branch moved before the last tip re-check refuses workspace_moved with no .wsx.conf on disk or in the index and no key"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::moved_holder_branch_refuses_commit"
        status: pass
    human_judgment: false
  - id: D3
    description: "A branch checked out in a linked worktree after prepare aborts the transaction: workspace_checked_out naming it, branch at T, nothing staged there, no temporary worktree, no key (T-12-30)"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::checked_out_after_prepare_refuses_publish"
        status: pass
    human_judgment: false
  - id: D4
    description: "A move inside D-28's holder window is caught after the commit: workspace_moved naming N, N's only parent P, N adds exactly .wsx.conf, no key, the report names git reset and git revert"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit"
        status: pass
    human_judgment: false
  - id: D5
    description: "A second and third --apply and a preview after a successful apply are already_initialized and change no ref, reflog, config or index byte; unresolved remotes stay unresolved and never make keys_missing"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::second_apply_is_already_initialized"
        status: pass
    human_judgment: false
  - id: D6
    description: "After unsetting two keys the preview is keys_missing and --apply writes exactly those two (keys_completed), tip unchanged"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::interrupted_apply_completes_missing_keys"
        status: pass
    human_judgment: false
  - id: D7
    description: "An existing manifest's undeclared path is listed as unclassified with next wsx check, outcome already_initialized and exit 0"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::existing_manifest_problems_are_reported_not_blocking"
        status: pass
    human_judgment: false
  - id: D8
    description: "A legacy copy-sync .wsx.conf refuses existing_manifest_invalid naming docs/legacy-wsx.md in preview and apply, writing nothing"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::legacy_manifest_refuses"
        status: pass
    human_judgment: false
  - id: D9
    description: "A wsx key in another value, the global scope or after an apply shows as conflict in the preview with scope and origin and refuses config_conflict before any write"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::config_conflict_refuses_before_writing"
        status: pass
    human_judgment: false
  - id: D10
    description: "A config lock made by a post-commit hook refuses config_locked naming the lock and the commit; a rerun after it is gone completes the keys"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::locked_config_then_rerun_completes_keys"
        status: pass
    human_judgment: false
duration: 22min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 08: Apply under change and repetition Summary

**`wsx init --apply` now has a named test with a control for every way a rerun or a concurrent writer can meet it. A branch moved before publication or before the holder re-check refuses `workspace_moved`. A checkout after prepare aborts the transaction. A move inside D-28's window is reported with the commit and its `git reset`/`git revert` recovery. Reruns are `already_initialized` and byte-identical. An interrupted apply completes only the missing keys. A legacy manifest refuses with the migration notes. The preview now reads key conflicts from every config scope and lists each record's scope and origin. A late config lock is recoverable by rerunning.**

## Performance

- **Duration:** about 22 min
- **Started:** 2026-12-19T01:55Z
- **Completed:** 2026-12-19T02:17Z
- **Tasks:** 3
- **Files modified:** 4

## Accomplishments

- `apply.rs` gained `#[cfg(test)] tests::{Stage, inject, set_hook}`, copied from cut's pattern. Four inject calls each sit under `#[cfg(test)]`. `BeforeCommit` is in `holder_refusal` after the operation and manifest checks and just before the tip re-check, which stays the last read before init's file, staging and commit. `InHolderWindow` is between `stage_new_path` and `commit_only`. `BeforePublish` is on the temporary path after verification and before `publish`. `AfterPrepare` is after a successful prepare and before the worktree listing.
- On a tip with a valid manifest, the preview diffs the integration tip against the workspace tip and classifies every difference by that manifest. It runs `check::evaluate` on it, and any problem sets `next` to `wsx check`. The outcome and exit are unchanged (Research Open Question 2).
- Preview key states come from `Git::classify_workspace_keys`, which takes no lock and reads every scope and origin, instead of the local-only `Setting.configured`. A key with a conflicting record is `conflict` and carries its records in `Key.records`. The human report lists each record (value, scope, origin, why) under its key. `existing` names the conflicting value.
- A config lock the preview sees is listed under the information heading of the human preview and refuses nothing.

## Task Commits

1. **Task 1: Refuse a workspace branch that moves or gets checked out during apply**: `ba01818` (test). All four tests started green; see TDD Gate Compliance.
2. **Task 2: Prove idempotence, key completion and the legacy refusal**: `c142aa9` (test, RED), `35d9441` (feat, GREEN)
3. **Task 3: Show key conflicts from every scope and recover from a late config lock**: `eef0ed7` (test, RED), `5f6bc0d` (feat, GREEN)

## TDD Gate Compliance

RED evidence is under `.gsd/tdd-evidence/12-08/` (gitignored). Each record holds the nextest JUnit report of its run, and both returned `RED_EVIDENCE_OK` from `gsd_run check tdd-red-evidence`.

| Test | Failed at | Semantic assessment |
|------|-----------|---------------------|
| `init::existing_manifest_problems_are_reported_not_blocking` | one unclassified difference expected, `[]` listed | Valid. The preview returned no differences on a tip with a manifest. |
| `init::config_conflict_refuses_before_writing` | part (b), preview exit: expected 1, got 0 | Valid. Part (a) passed. The preview read only the local value, so the global `wsx.pushRemote` record went unseen. |

Eight tests cover behavior that 12-01, 12-06 or 12-07 already implement, so they passed as soon as they compiled. The plan anticipated this. For each one, a temporary mutation was applied, the test was run and failed on the assertion named below, and the mutation was reverted. The file was restored byte for byte, and the test then passed again.

| Test | Mutation | Failing assertion |
|------|----------|-------------------|
| `moved_workspace_refuses_publish` | `publish`'s `old` read from the ref at publish time instead of the tip the preview read (no compare-and-swap) | `expected a refusal, got Applied` |
| `moved_holder_branch_refuses_commit` | tip re-check removed from `holder_refusal` | refusal match: `WorkspaceMoved { commit: Some(..) }` where `commit: None` was expected (init committed on the moved branch) |
| `checked_out_after_prepare_refuses_publish` | post-prepare worktree listing skipped (the plan's mutation) | `expected a refusal, got Applied`: the branch moved to N under the switched worktree |
| `move_inside_the_holder_window_is_caught_after_the_commit` | holder-path Moved reported as `hook_changed_commit` (the plan's mutation) | kind: left `"hook_changed_commit"`, right `"workspace_moved"` |
| `second_apply_is_already_initialized` | `AlreadyInitialized` dispatched to `commit_manifest` (the plan's mutation) | second apply's exit code: 1, not 0. On the holder path the commit path cannot make a second commit, because the holder's own `.wsx.conf` refuses it first. The test's tip and reflog assertions guard the temporary-path case. |
| `interrupted_apply_completes_missing_keys` | `KeysMissing` reports every resolved key `written` | `wsx.sourceBranch`: left `"written"`, right `"keep"` |
| `legacy_manifest_refuses` | an unparsable tip manifest falls into the no-manifest branch (the plan's mutation) | preview exit code (refusal expected) |
| `locked_config_then_rerun_completes_keys` | the commit reference dropped from a `config_locked` refusal | `refusal.commit`: left `Null`, right the tip |

Commit order: Task 1 has one `test(12-08)` commit and no `feat` commit, because it changed no runtime behavior: the four injection points compile only under `#[cfg(test)]`. In Tasks 2 and 3, each `test(12-08)` commit comes before its `feat(12-08)` commit.

## Verification

- The ten plan commands, each run separately with `scripts/check.sh test -E 'test(=...)'` after the last commit: all exit 0.
- `scripts/check.sh test -E 'test(=init::preview_writes_nothing)'`: exit 0. The classifying read added no lock and no write.
- `scripts/check.sh all`: exit 0. fmt and clippy are clean, and 1901 tests passed (27 skipped). No dependency was added.
- `grep -n -B1 "tests::inject" src/init/apply.rs`: each of the four calls follows a `#[cfg(test)]` line.

## Files Created/Modified

- `src/init/apply.rs`: four `#[cfg(test)]` inject calls; the tests module's `Stage`, `HOOK`, `inject`, `set_hook`, fixture helpers and four tests; `preview` now gets `cwd`.
- `src/init/mod.rs`: `keys()` judging all scopes through `classify_workspace_keys` (replaces `key()`), `Key.records`, `Report.config_lock`, `preview` taking `cwd`, differences and `next` from an existing manifest, `CHECK_NEXT`.
- `src/init/report.rs`: records under each conflicting key (not repeated under a `config_conflict` refusal), the lock under the information heading.
- `tests/harness/init.rs`: six tests; `Lab::index_bytes`, `Lab::wsx_keys`, `holder_preview`, `install_hook`, `run_with_global`, `global_config`, `record_named`.

## Decisions Made

- [auto] `next` is `wsx check` for an existing manifest's problems only when the outcome is not NotReady, so a conflicting key keeps `next` null as Task 3 requires. `--apply` still clears `next`.
- [auto] `Key.existing` is the first conflicting record's value, else the first record's, else `Setting.configured`. JSON keeps the init.v1 members, and the records appear in the human report only. The plan forbids new schema members.
- [auto] `Report.config_lock` carries the lock the preview saw, so the human preview can show it as information. JSON is unchanged.
- [auto] Records are not printed under the keys when a `config_conflict` refusal already lists them.

## Deviations from Plan

### Auto-fixed Issues

**1. [Plan expectation] Task 1 has no RED commit**
- **Found during:** Task 1
- **Issue:** The plan asks for RED then GREEN for `moved_workspace_refuses_publish` and `moved_holder_branch_refuses_commit`. 12-06 already maps a failed prepare to `workspace_moved`, and 12-07 already re-checks the holder tip last. Both tests therefore passed as soon as their injection points compiled.
- **Fix:** Each test's discrimination is shown by a recorded mutation (table above). The acceptance criterion allows this when a test starts green.
- **Files modified:** src/init/apply.rs
- **Committed in:** ba01818

**2. [Rule 3 - Blocking] `preview` needs the invoking directory**
- **Found during:** Task 3
- **Issue:** `classify_workspace_keys` runs `git config` in `cwd`, and `preview` took no `cwd`.
- **Fix:** `preview(repo, git, cwd, request)`, with `run` and `apply::apply` passing theirs.
- **Files modified:** src/init/mod.rs, src/init/apply.rs
- **Committed in:** 5f6bc0d

**3. [Test shape] The global config file lives beside the hermetic one**
- `config_conflict_refuses_before_writing` builds its `GIT_CONFIG_GLOBAL` file from the harness's own global config plus `[wsx] pushRemote = elsewhere`. The file sits in the scenario's home and is passed to the child with `Command::env`, so the checkout gets no untracked file.

---

**Total deviations:** 3 (1 plan expectation, 1 blocking, 1 test shape). **Impact:** no scope change, no new dependency, no schema change.

## Issues Encountered

- `second_apply_is_already_initialized` first shadowed the `lab` function with its first `lab` binding. It calls `self::lab` for its second fixture.

## Known Stubs

None.

## Threat Flags

None. All new surface is in the plan's register: T-12-21 (moves at every stage, tested), T-12-30 (checkout after prepare, tested with a mutation), T-12-22 (every scope classified in the preview and refused before the commit). The new classifying read in the preview takes no lock and writes nothing (`preview_writes_nothing` passes).

## User Setup Required

None.

## Next Phase Readiness

Ready for 12-09. The human preview's config-lock information line is not asserted by any test yet. It is display only and refuses nothing.

## Self-Check: PASSED

- Commits ba01818, c142aa9, 35d9441, eef0ed7, 5f6bc0d are ancestors of HEAD.
- Modified files exist: src/init/apply.rs, src/init/mod.rs, src/init/report.rs, tests/harness/init.rs.
