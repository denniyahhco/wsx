---
phase: 12-workspace-initialization
plan: "04"
subsystem: git
tags: [git-config, config-lock, worktree, commit, literal-pathspecs, rust]

requires:
  - phase: 11
    provides: "install-hooks' locked candidate-and-rename config write (lock_target, OwnedLock, Candidate)"
  - phase: 10
    provides: "cut's temporary worktree, owner lock and leftover sweep"
provides:
  - "Git::write_workspace_keys: locked, conflict-refusing writer of wsx.sourceBranch, wsx.baseRef, wsx.baseRemote, wsx.pushRemote"
  - "Git::classify_workspace_keys: the same classifying read with no lock, plus whether config.lock exists"
  - "KeyRecord, KeyConflict (name()), KeysOutcome, KeysWrite, KeyScan in src/git/config.rs"
  - "git::TempWorktree and git::sweep_leftovers in src/git/temp_worktree.rs, parameterized by root and a Warn callback"
  - "Repo::stage_new_path, commit_staged, commit_only, unstage_path, index_has_path in src/git/commit.rs"
affects: [12-06, 12-07, 12-08, wsx init apply, wsx cut]

actuals:
  tokens: 19675
  tasks: 3
  commits: 6
plan_head_before: a5d17e33efd5398e66820b2179e7b9fce90b7b20
plan_head_after: 1293046edf3c996e8f3de4d0fa8c20aa066e04f6

tech-stack:
  added: []
  patterns:
    - "One private classifying reader (Git::read_config_records) shared by install-hooks and the workspace keys"
    - "Temporary worktrees keyed by a per-command root under the common dir; src/git prints nothing and reports through a Warn callback"
    - "Commit children take the message on stdin and MERGE_DEADLINE; every path follows -- under --literal-pathspecs"

key-files:
  created:
    - src/git/temp_worktree.rs
    - src/git/commit.rs
  modified:
    - src/git/config.rs
    - src/git/mod.rs
    - src/git/testing.rs
    - src/cut/mod.rs
    - src/cut/report.rs

key-decisions:
  - "[auto] KeyRecord.conflict is Option<KeyConflict>: None marks the one own record already holding the wanted value, so 12-08 can tell Keep from Write from one lock-free read"
  - "[auto] Records of keys a call does not want are left out of the classification, so 12-06 can pass only the keys in state Write"
  - "[auto] The Warn callback is fn(&str, &Path, &dyn Display), keeping cut's warning text byte-identical; TempWorktree's Drop reports a failed removal through it"
  - "[auto] Commit children wait up to MERGE_DEADLINE (600 s), since hooks and signing run inside them as in sync's merge"

patterns-established:
  - "Workspace key conflicts: other_scope (not local), other_origin (local, not the repository's own file), other_value, repeated"
  - "A wanted key is written only when no record of it exists in any scope; an equal own record is left alone"

requirements-completed: [INIT-03]

coverage:
  - id: D1
    description: "Locked writer of the four wsx keys: writes only absent keys, refuses any conflict and a held lock with nothing written"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/git/config.rs#git::config::tests::workspace_keys_write_only_the_missing_ones"
        status: pass
      - kind: unit
        ref: "src/git/config.rs#git::config::tests::workspace_keys_conflict_names_scope_and_origin"
        status: pass
      - kind: unit
        ref: "src/git/config.rs#git::config::tests::workspace_keys_refuse_a_held_lock"
        status: pass
    human_judgment: false
  - id: D2
    description: "Lock-free classifier reporting the writer's records and a held config.lock without creating or removing it"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/git/config.rs#git::config::tests::workspace_keys_classify_without_locking"
        status: pass
    human_judgment: false
  - id: D3
    description: "install-hooks' registration unchanged after sharing the classifying reader"
    verification:
      - kind: integration
        ref: "tests/harness/install_hooks.rs#install_hooks::registration_respects_exact_keys_and_origins"
        status: pass
      - kind: integration
        ref: "tests/harness/install_hooks.rs#install_hooks::registration_serializes_and_rolls_back"
        status: pass
    human_judgment: false
  - id: D4
    description: "Temporary worktree and leftover sweep moved into src/git, parameterized by root; cut unchanged and roots isolated"
    verification:
      - kind: unit
        ref: "src/git/temp_worktree.rs#git::temp_worktree::tests::sweep_touches_only_its_own_root"
        status: pass
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::a_panic_between_two_replays_removes_the_worktree_and_writes_no_ref"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::an_interrupted_cut_writes_no_ref_and_the_next_cut_sweeps_its_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_removes_a_leftover_whose_owner_is_gone"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_removes_a_leftover_whose_lock_is_free"
        status: pass
    human_judgment: false
  - id: D5
    description: "Path-scoped staging and commit primitives preserving other changes and reporting a hook rejection with git's stderr"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::commit_only_keeps_other_staged_changes"
        status: pass
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::commit_staged_records_the_message"
        status: pass
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::rejected_commit_carries_the_hook_message"
        status: pass
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::index_has_path_matches_one_literal_path"
        status: pass
    human_judgment: false

duration: 22min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 04: Git Primitives for Init Apply Summary

**The four wsx keys get a writer that holds git's config lock and writes only absent keys, refusing on any conflict or held lock, plus a lock-free classifier. Cut's temporary worktree and leftover sweep move to src/git/temp_worktree.rs, keyed by root. The manifest commit's five git children become `Repo` methods that use literal pathspecs and pass the message on stdin.**

## Performance

- **Duration:** 22 min
- **Started:** 2026-12-18T23:41:37Z
- **Completed:** 2026-12-19T00:03:55Z
- **Tasks:** 3
- **Files modified:** 7 (2 created)

## Accomplishments

- `Git::write_workspace_keys(cwd, wanted)` takes `<common>/config.lock` exclusively before its one classifying read. On a conflict it writes nothing and returns `Conflict` with every blocking record (key, value, scope, origin). If nothing is absent it returns `Unchanged` and leaves the config bytes as they were. Otherwise it sets each absent key in a candidate with `git config --file <candidate> --no-includes` and renames the candidate onto the config while it still holds the lock. An existing lock gives `Locked(path)` with nothing read or written.
- `Git::classify_workspace_keys(cwd, wanted)` makes the same read with no lock and sets `locked` when `config.lock` exists (judged with `symlink_metadata`).
- `reserved_hook_records` and the key read both go through one private `Git::read_config_records(cwd, config, regexp)`. The -z parsing, the trace-off environment and the removal of `GIT_CONFIG` live in one place. Both install-hooks regression tests pass unchanged.
- `TempWorktree::create(repo, git, cwd, root, base, warn)`, `finish`, `path` and Drop, plus `OwnerLock` (was `CutLock`) and `sweep_leftovers(repo, git, cwd, root, warn)`, now live in src/git/temp_worktree.rs. Cut calls them with `cut_root(repo)` and `report::warn_worktree`. The module holds no `prune` argv.
- `Repo::stage_new_path`, `commit_staged`, `commit_only`, `unstage_path` and `index_has_path` each run one git child in the given worktree. Each path follows `--` under `--literal-pathspecs`. Commit messages reach git on stdin through `Git::run_with_input_within`. No flag that skips hooks or signing is ever passed.

## Task Commits

1. **Task 1: Write and classify the four wsx keys under the config lock.** `0fad9e7` (test, RED), `88c9ee7` (feat, GREEN)
2. **Task 2: Lift the temporary worktree into git, parameterized by root.** `860f360` (refactor, the move), `8acd850` (test, isolation)
3. **Task 3: Path-scoped staging and commit primitives.** `4c6a702` (test, RED), `1293046` (feat, GREEN)

**Refactor commit hash (Task 2 move):** `860f360`

## TDD Gate Compliance

- **Task 1:** RED `0fad9e7`, then GREEN `88c9ee7`. The RED evidence is `.gsd/tdd-evidence/12-04/task1-{write-missing,conflict,held-lock,classify}.json`; each returned `RED_EVIDENCE_OK` (reason `target_test_failed`) from `target/nextest/default/junit.xml`. Semantic assessment: each target test compiled, built its scratch repository and failed on its first outcome assertion. The stubs returned `Unchanged` or an empty `KeyScan` (for example `left: Unchanged, right: Written(["wsx.baseRef", "wsx.baseRemote", "wsx.pushRemote"])`), so none of the failures was a compile, setup or fixture failure.
- **Task 2:** The plan specified a refactor followed by a test, so no RED/GREEN cycle applies. The isolation test passed on its first run, as the plan expected. **Isolation-test mutation:** I added `let root = root.parent().unwrap_or(root);` at the top of `sweep_leftovers`, so a sweep covered `<common>/wsx` instead of the given root. The test then failed: `assertion left == right failed, left: 2, right: 1`, because the init sweep also removed cut's leftover. I reverted the mutation and confirmed with `grep -c MUTATION` that the count was 0.
- **Task 3:** RED `4c6a702`, then GREEN `1293046`. The RED evidence is `.gsd/tdd-evidence/12-04/task3-{commit-only,commit-staged,rejected,index-lookup}.json`, all `RED_EVIDENCE_OK`. Semantic assessment: the stubs ran no git child, so each test failed on its first behavioural assertion: "commit_only made no commit", "commit_staged made no commit", "commit_only was not rejected: Ok(())" and "a.txt is tracked".

## Guard mutations

- **Commit primitives guard:** In a scratch copy of src/git/commit.rs I replaced `"--literal-pathspecs"` in `STAGE_ARGS` with `"status"`. The guard `grep -Pc '^(?!\s*//).*"(status|reset|checkout|stash|--no-verify|--no-gpg-sign)"'` then printed 1; on the real file it prints 0.
- **Literal-pathspec discrimination:** I changed `--literal-pathspecs` to `--no-literal-pathspecs` in `INDEX_LOOKUP_ARGS`, and `index_has_path_matches_one_literal_path` failed (exit 100). I restored the file and checked it byte for byte.
- **Prune guard:** In a scratch copy of temp_worktree.rs I added a `["worktree", "prune"]` argv line after `worktree_remove`. `grep -Pc '^(?!\s*//).*"prune"'` then printed 1; on the real file it prints 0.

## Files Created/Modified

- `src/git/config.rs`: the key types, `write_workspace_keys`, `classify_workspace_keys`, `classify_workspace_records` and `is_workspace_key`; the shared `read_config_records`; `target_contents`, `edit_candidate` and `Candidate::edit_argv`, shared by both publications; four tests.
- `src/git/temp_worktree.rs` (new): `TempWorktree`, `OwnerLock`, `sweep_leftovers`, the `Warn` type and the isolation test.
- `src/git/commit.rs` (new): the five `Repo` methods and four tests.
- `src/git/mod.rs`: adds `mod commit;` and `mod temp_worktree;`, and re-exports `TempWorktree` and `sweep_leftovers`.
- `src/git/testing.rs`: adds `git::commit::tests::` and `git::temp_worktree::tests::` to `DISCOVERING_SUITES`.
- `src/cut/mod.rs`: the moved code is gone; cut calls `git::sweep_leftovers` and `TempWorktree::create` with `cut_root(repo)`, and `temp.path()` replaces `temp.path`.
- `src/cut/report.rs`: `warn_worktree` now takes `&dyn Display`, so it serves as a `Warn`.

## Decisions Made

- `KeyRecord.conflict` is `Option<KeyConflict>`. `None` marks the one record in the repository's own file that already holds the wanted value. 12-08 needs that record to tell Keep from Write without the local-only `ConfigRead`.
- Records of keys the call does not ask for are left out of the classification. 12-06 passes only the keys in state Write, and an equal Keep record must not block that write. A `debug_assert!` makes sure every wanted key is one of the four the regexp reads.
- Conflict precedence: `other_scope`, then `other_origin`, then `other_value`, then `repeated`. When a key has more than one record, each record that has no other conflict is `repeated`, so every record of the key reports a conflict.
- The commit children use `MERGE_DEADLINE` (600 s), not the 10 s child deadline, because pre-commit and commit-msg hooks and signing run inside them, as they do in sync's merge.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] `KeyRecord.conflict` is optional**
- **Found during:** Task 1
- **Issue:** With `conflict: KeyConflict` mandatory, `KeyScan.records` could hold no record for an own key that is already equal. 12-08's Keep, Write and Conflict states, computed from `classify_workspace_keys` alone, need that record.
- **Fix:** `conflict: Option<KeyConflict>`. `KeysOutcome::Conflict` carries only the records with `Some`.
- **Files modified:** src/git/config.rs
- **Committed in:** 0fad9e7, 88c9ee7

**2. [Rule 3 - Blocking] The `Warn` type takes `&dyn Display` instead of `&Error`**
- **Found during:** Task 2
- **Issue:** The sweep warns on `std::io::Error` as well as `git::Error`. Wrapping the io errors in `Error::Io` would have changed cut's warning text, and the plan requires cut's behavior to stay identical.
- **Fix:** `pub type Warn = fn(&str, &Path, &dyn Display)`, and `report::warn_worktree` takes `&dyn Display`. Warnings print byte for byte as before. `TempWorktree`'s Drop now passes a failed removal to `warn`. Before the move that failure was silent; this is the only stderr change cut can show, and only on that failure path.
- **Files modified:** src/git/temp_worktree.rs, src/cut/report.rs
- **Committed in:** 860f360

**3. [Rule 3 - Blocking] The discovering-suites registry**
- **Found during:** Tasks 2 and 3
- **Issue:** `git::testing::discovering_suites_are_the_modules_that_rerun_scrubbed` requires every src/git module that calls `rerun_scrubbed()` to be listed. The new tests call `Repo::discover` in-process, so they must rerun scrubbed.
- **Fix:** Added `git::temp_worktree::tests::` and `git::commit::tests::` to `DISCOVERING_SUITES`.
- **Files modified:** src/git/testing.rs
- **Committed in:** 8acd850, 4c6a702

**4. [Rule 3 - Blocking] Imports in cut's tests module**
- **Found during:** Task 2
- **Issue:** Once the moved code was gone, the parent module's `fs`, `OsStr`, `OsStrExt`, `ErrorKind` and `MetadataExt` imports were unused, but cut's tests reached `fs`, `OsStr` and `OsStrExt` through `use super::*`.
- **Fix:** Removed them from the parent and added the three the tests need to the tests module. No test body changed.
- **Files modified:** src/cut/mod.rs
- **Committed in:** 860f360

### Scope notes (not behavior changes)

- `OwnerLock` stays public in `git::temp_worktree` but has no re-export from `git`, because an unused `pub use` warns in this binary crate. The `KeyRecord`/`KeysOutcome`/`KeyScan` re-exports are also left to 12-06, which first names them outside src/git.
- The `Error::Io` operation words in the moved code are neutral: "create worktree root" and "remove worktree directory" replace "create cut directory" and "remove cut directory". They appear only in failure messages, and no test asserts them.
- The conflict test also covers a global-scope `wsx.sourceBranch` (`other_scope`) and asserts the four `KeyConflict::name()` strings, beyond the three cases the plan lists.

---

**Total deviations:** 4 auto-fixed (1 missing critical, 3 blocking).
**Impact on plan:** Each fix was needed for the downstream plans or for the plan's own "cut unchanged" rule. Nothing was added beyond the plan's scope.

## Issues Encountered

- My first `scripts/check.sh all` run after Task 2 failed only `discovering_suites_are_the_modules_that_rerun_scrubbed`. I had written Task 3's `commit.rs` (which calls `rerun_scrubbed`) while that gate was running, so the test read the new source against a binary built before it. The final gate on HEAD `1293046` passed: 1856 tests run, 1856 passed, 27 skipped, `check.sh: all OK`.

## Verification

All automated commands from the plan were run one by one and exited 0:
- Task 1: the four `git::config::tests::workspace_keys_*` tests, plus `install_hooks::registration_respects_exact_keys_and_origins` and `install_hooks::registration_serializes_and_rolls_back`. `grep -c 'fn read_config_records' src/git/config.rs` prints 1, and `reserved_hook_records` and `workspace_key_records` both call it.
- Task 2: `git::temp_worktree::tests::sweep_touches_only_its_own_root`, `cut::tests::a_panic_between_two_replays_removes_the_worktree_and_writes_no_ref` and the three `contract::` cut leftover tests; `grep -c` for `struct TempWorktree` in cut prints 0, in temp_worktree.rs 1, and `"prune"` 0. All 268 tests matching `~cut` passed.
- Task 3: the four `git::commit::tests::*` tests; the argv guard grep prints 0.
- `scripts/check.sh all`: exit 0 on the final tree.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- 12-06 can build init's apply on these primitives without adding any git argv. It will call `git.classify_workspace_keys` and `git.write_workspace_keys`, `TempWorktree::create` and `sweep_leftovers` with `common_dir/wsx/init`, and `repo.stage_new_path` with `repo.commit_staged`. It needs to add `pub use config::{KeyConflict, KeyRecord, KeyScan, KeysOutcome, KeysWrite}` to src/git/mod.rs when it first names those types.
- 12-07 can use `index_has_path`, `commit_only` and `unstage_path` as they are.

## Self-Check: PASSED

- FOUND: src/git/config.rs, src/git/temp_worktree.rs, src/git/commit.rs, src/git/mod.rs, src/cut/mod.rs
- FOUND commits: 0fad9e7, 88c9ee7, 860f360, 8acd850, 4c6a702, 1293046
- All eight RED evidence records return `RED_EVIDENCE_OK`; `check evaluation-scope --plan 12-04 --commits-only` resolves 6 commits on this branch.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*
