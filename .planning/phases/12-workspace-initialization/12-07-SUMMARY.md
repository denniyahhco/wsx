---
phase: 12-workspace-initialization
plan: "07"
subsystem: init
tags: [rust, git, init, commit-only, worktree, hooks]
requires:
  - phase: 12-04
    provides: "Repo::stage_new_path, commit_only, unstage_path, index_has_path"
  - phase: 12-06
    provides: "apply recomputation, refusals, temporary-worktree commit, D-26 verification, key write"
provides:
  - "wsx init --apply on a workspace branch one worktree holds: .wsx.conf committed alone with git commit --only, every other user change kept"
  - "refusals operation_in_progress and worktree_manifest_exists before any write on the holder path"
  - "rejected holder commit undone (init's own staging and file, only while the branch is unmoved)"
  - "verify_commit returning Verified, Moved or Changed; holder Moved refuses workspace_moved naming init's commit (D-28)"
  - "Repo::bisect_in_progress"
affects: [12-08, 12-10]
actuals:
  tokens: 11260
  tasks: 2
  commits: 4
plan_head_before: c7849b8b9ab3cdd638c78014cdbe0a65b99fda8d
plan_head_after: b5d0d50430dd9d34cbda4cf4b949c3aa60d0fed0
tech-stack:
  added: []
  patterns:
    - "holder path: preconditions (operation, bisect, .wsx.conf on disk or in the index, tip re-check) then create_new, stage_new_path, commit_only, verify_commit, keys"
    - "Verdict { Verified, Moved, Changed } shared by both commit paths; the temporary path folds Moved into Changed"
key-files:
  created: []
  modified:
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - src/git/worktrees.rs
    - src/git/commit.rs
    - tests/harness/init.rs
key-decisions:
  - "[auto] CommitFailed gains manifest_left, HookChangedCommit gains on_branch, WorkspaceMoved gains commit: Option, so the message and advice tell the holder path (commit on the branch) from the temporary path (nothing published); reversible, no schema change"
  - "[auto] On the holder path the new commit N is read as the holder's HEAD (worktree_head), which names the workspace branch there"
  - "[auto] OperationInProgress keeps the plan's single operation field; its message names the holder generically, not by path"
  - "[auto] init::rejecting_hook_leaves_no_trace leaves objects/ out of its snapshot: git add writes the blob before the hook runs, so unreachable loose objects are git's own trace; index bytes, staged entries, status, refs, reflogs and config are compared byte for byte"
requirements-completed: [INIT-03]
coverage:
  - id: D1
    description: "--apply on a held workspace branch commits .wsx.conf alone on T; cached diff, unstaged diff and untracked file unchanged; worktree .wsx.conf clean; wsx check exits 0"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::apply_preserves_staged_and_working_changes"
        status: pass
    human_judgment: false
  - id: D2
    description: "operation_in_progress for a merge and a bisect in the holder, nothing written; apply passes after merge --abort / bisect reset"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::operation_in_progress_refuses_apply"
        status: pass
      - kind: unit
        ref: "src/git/worktrees.rs#git::worktrees::tests::bisect_in_progress_reads_the_worktrees_own_marker"
        status: pass
    human_judgment: false
  - id: D3
    description: "worktree_manifest_exists for an untracked, ignored or only staged .wsx.conf, file and index untouched"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::existing_worktree_manifest_refuses"
        status: pass
    human_judgment: false
  - id: D4
    description: "a branch checked out in two worktrees keeps checked_out_twice with its documented exit code, nothing written"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::branch_checked_out_twice_keeps_the_existing_refusal"
        status: pass
    human_judgment: false
  - id: D5
    description: "a rejecting pre-commit hook gives commit_failed with its message and leaves index, staged entries, files, refs, reflogs and config as before"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::rejecting_hook_leaves_no_trace"
        status: pass
    human_judgment: false
  - id: D6
    description: "a rewriting hook (other bytes or another path) gives hook_changed_commit naming the tip, no wsx key; the human report gives the rerun advice"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::rewriting_hook_blocks_the_config_write"
        status: pass
    human_judgment: false
  - id: D7
    description: "verify_commit tells a race (Moved) from a rewrite (Changed)"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::verify_commit_tells_a_race_from_a_rewrite"
        status: pass
    human_judgment: false
duration: 17min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 07: init --apply in the holder worktree Summary

**When one worktree holds the workspace branch, `wsx init --apply` first refuses an operation in progress (merge, rebase, cherry-pick, revert, sequencer, am, bisect) or any `.wsx.conf` of that worktree's own, then re-checks the tip. It creates `.wsx.conf` with `create_new` and commits that one path with `git --literal-pathspecs commit --only`, so every other staged, unstaged and untracked change survives. A rejected commit is undone (init's own staging and file only, only on an unmoved branch). A rewritten commit refuses `hook_changed_commit`. A commit on another writer's commit refuses `workspace_moved` naming it. No key is written in any of these cases.**

## Performance

- **Duration:** about 17 min
- **Started:** 2026-12-19T01:36Z
- **Completed:** 2026-12-19T01:53Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- `apply_in_holder` replaces 12-06's `workspace_checked_out` interim for a branch held by exactly one worktree. The preconditions run in order, and each refuses with nothing written: `pending_operation`, then `bisect_in_progress`, then `.wsx.conf` by `symlink_metadata` (any type) or `index_has_path`, then the D-28 tip re-check. The re-check is the last read before init's file, staging and commit.
- `create_new` closes the race with a concurrent creator, which also refuses `worktree_manifest_exists`. A failed `stage_new_path` removes init's file before the error propagates.
- `verify_commit` returns `Verdict::{Verified, Moved, Changed}`. Moved means exactly one parent P that is not T, with exactly the proposal's `.wsx.conf` added against P. On the holder path Moved refuses `workspace_moved` with `refusal.commit` N and Changed refuses `hook_changed_commit` (commit on the branch). The temporary path refuses `hook_changed_commit` for both.
- The human report adds one `to proceed:` line each for `commit_failed`, `hook_changed_commit` and the holder's `workspace_moved`. The `hook_changed_commit` line says a rerun on the unreverted commit accepts its manifest as the workspace's own and writes the keys (D-15).
- `Repo::bisect_in_progress` delegates to `bisecting_branch`, which reads the worktree's own `BISECT_START`. `PendingOperation` is unchanged, so sync's refusals are unchanged.
- `commit_only`, `index_has_path` and `unstage_path` lost their 12-04 `expect(dead_code)`.

## Task Commits

1. **Task 1: Commit only .wsx.conf in the holder worktree, after its preconditions**: `9ead69a` (test, RED), `651045a` (feat, GREEN)
2. **Task 2: Report and undo hooks that reject or rewrite the commit**: `a0f6195` (test, RED), `b5d0d50` (feat, GREEN)

## TDD Gate Compliance

RED evidence is under `.gsd/tdd-evidence/12-07/` (gitignored). Each record is the nextest JUnit report of its run, and each returned `RED_EVIDENCE_OK` from `gsd_run check tdd-red-evidence`.

| Test | Failed at | Semantic assessment |
|------|-----------|---------------------|
| `git::worktrees::tests::bisect_in_progress_reads_the_worktrees_own_marker` | "the linked worktree is bisecting" | Valid. The stub compiled and read no marker, so the planned assertion failed. |
| `init::apply_preserves_staged_and_working_changes` | exit 0 expected, got 1 | Valid. Apply refused `workspace_checked_out`, the 12-06 interim. |
| `init::operation_in_progress_refuses_apply` | refusal kind | Valid. The kind was `workspace_checked_out` where `operation_in_progress` was expected. |
| `init::existing_worktree_manifest_refuses` | refusal kind | Valid. The kind was `workspace_checked_out` where `worktree_manifest_exists` was expected. |
| `init::apply::tests::verify_commit_tells_a_race_from_a_rewrite` | "the proposal on P": left Changed | Valid. The Verdict stub never returned Moved. |
| `init::rejecting_hook_leaves_no_trace` | snapshot after the refusal | Valid. Init left its staged `.wsx.conf` and the file. |
| `init::rewriting_hook_blocks_the_config_write` | "the rerun advice in" | Valid. Both JSON variants already refused `hook_changed_commit` with no key. The human report named the commit but gave no rerun advice. |

`init::branch_checked_out_twice_keeps_the_existing_refusal` passed before any implementation, by design. It is a characterization test: `sole_holder_of` already returned `CheckedOutTwice`, and the test guards that the holder path keeps it. Each `test(12-07)` commit precedes its `feat(12-07)` commit.

Failing controls: with `unstage_path` removed from the rejected-commit undo, `init::rejecting_hook_leaves_no_trace` fails on its snapshot. The verdict unit test asserts each classification against its opposite (a rebuilt-parent control is Moved).

## Verification

- The eight plan commands, each run separately with `scripts/check.sh test -E 'test(=...)'` after the last commit: all pass.
- `grep -Pc '^(?!\s*//).*"status"' src/init/apply.rs` prints 0, and so does `grep -Pc '^(?!\s*//).*(\.run|\.run_with_input|\.run_output_within)\(' src/init/apply.rs`. In a scratch copy with one added `"status"` element and one `g.run(` call, both print 1.
- `scripts/check.sh all`: 1891 tests passed (27 skipped), fmt and clippy clean. `scripts/check.sh deps` and `cargo machete`: clean (no dependency added).
- Preserved-staging test, before and after: `git --no-optional-locks diff --cached --raw` (lists `src/a.txt`), `git --no-optional-locks diff --raw` (lists `README.md`) and `ls-files --others --exclude-standard` (`scratch.txt`) are captured before the apply and asserted byte-equal after it. The test asserts the values rather than recording the text. The commit's name-status against T is exactly `A\t.wsx.conf`, and `<commit>:src/a.txt` is not the staged blob.

## Files Created/Modified

- `src/init/apply.rs`: `holder_refusal`, `apply_in_holder`, `write_new`, `remove_own_file`, `manifest_path`, `Verdict` and `verify_commit` (replaces `verified`), the `#[cfg(test)] mod tests` module (12-08 extends it).
- `src/init/mod.rs`: `Refusal::OperationInProgress { operation }` and `Refusal::WorktreeManifestExists { path }`; new fields `CommitFailed.manifest_left`, `HookChangedCommit.on_branch` and `WorkspaceMoved.commit`; the messages; `commit()` names the holder race's commit.
- `src/init/report.rs`: `advice` and the `to proceed:` line.
- `src/git/worktrees.rs`: `Repo::bisect_in_progress` and its unit test.
- `src/git/commit.rs`: dead-code expectations dropped.
- `tests/harness/init.rs`: seven tests, `HOLDER_ARGS`, `Lab::applied`, `install_pre_commit`, `hooked_lab`, `Snapshot::without_objects`.

## Decisions Made

- [auto] Three refusals gained a field: `CommitFailed.manifest_left`, `HookChangedCommit.on_branch` and `WorkspaceMoved.commit`. On the holder path the commit is already on the branch, which makes the temporary path's "nothing was published" wrong there, and it makes the D-15 rerun advice true. The JSON schema is unchanged: `refusal.commit` already existed.
- [auto] N on the holder path is the holder's HEAD (`worktree_head`), which names the workspace branch there.
- [auto] `OperationInProgress` keeps the plan's single `operation` field.
- [auto] The rejected-hook test leaves `objects/` out of its snapshot comparison. See Deviations.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The rejected-hook snapshot excludes the object store**
- **Found during:** Task 2 GREEN
- **Issue:** `refused_apply` compares every file under the common directory. Before the hook runs, `git add` and `git commit --only` write the blob and trees, which leaves three unreachable loose objects. The plan's test lists index bytes, staged entries, working files, refs, reflogs and config, not objects.
- **Fix:** the test compares `snapshot().without_objects()` before and after. Everything else, the index file bytes included, is compared byte for byte.
- **Files modified:** tests/harness/init.rs
- **Verification:** the test passes, and fails when the undo is removed.
- **Committed in:** b5d0d50

**2. [Rule 2 - Missing critical] Undo of init's own file when staging fails**
- **Found during:** Task 1
- **Issue:** a failed `stage_new_path` after `create_new` would leave init's `.wsx.conf` in the user's worktree.
- **Fix:** `remove_own_file` deletes it, only when its bytes are still the proposal, before the error propagates.
- **Files modified:** src/init/apply.rs
- **Committed in:** 651045a

**3. [Test shape] operation_in_progress_refuses_apply uses two labs**
- A successful apply initializes the workspace, so the bisect case needs a fresh fixture for its refusal and its control.

---

**Total deviations:** 3 (1 blocking, 1 missing critical, 1 test shape). **Impact:** no scope change, no new dependency, no schema change.

## Issues Encountered

- `rewriting_hook_blocks_the_config_write` first read only stderr for the human report. The verdict line goes to stdout, so the test now reads both streams. The RED was re-recorded after the change.

## Known Stubs

None. 12-06's `workspace_checked_out` interim for a branch held by one worktree is gone. `WorkspaceCheckedOut` remains only for a checkout that appears after the temporary path prepares its ref transaction.

## Threat Flags

None. All new surface is in the plan's register: T-12-18 (commit --only on one literal path, no status, reset or checkout), T-12-19 (lstat plus index lookup plus `create_new`), T-12-20 (verification before keys), T-12-28 (Verdict, unit-tested).

## User Setup Required

None.

## Next Phase Readiness

Ready for 12-08. Its injection points go in `apply_in_holder` (before the tip re-check, and between `stage_new_path` and `commit_only`) and on the temporary path. The `apply.rs` tests module it extends exists now.

## Self-Check: PASSED

- Commits 9ead69a, 651045a, a0f6195, b5d0d50 are ancestors of HEAD.
- Modified files exist: src/init/apply.rs, src/init/mod.rs, src/init/report.rs, src/git/worktrees.rs, src/git/commit.rs, tests/harness/init.rs.
