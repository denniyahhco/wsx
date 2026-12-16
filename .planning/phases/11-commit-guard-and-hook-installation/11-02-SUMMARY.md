---
phase: 11-commit-guard-and-hook-installation
plan: "02"
subsystem: guard
tags: [pre-commit, protected-branches, personal-paths, cut-record, selected-index, promisor]
status: complete

requires:
  - phase: 11-01
    provides: wsx pre-commit hook entry, pre-commit.v1 schema with the personal_paths outcome, wsx.protectedBranches value-presence reads
provides:
  - Default protected set (integration branch plus the base remote's cached default) when wsx.protectedBranches is unset
  - Personal-path refusal on integration, main and branches with an exact cut record
  - Exact, fetch-fenced ref probe (Repo::exact_ref) and cut-record validation with actionable corruption diagnostics
  - Selected-index staged-path read at the owning worktree root (Repo::commit_staged_paths)
affects: [11-03, 11-04]

actuals:
  tokens: 22800
  tasks: 3
  commits: 6
plan_head_before: 5f659a8caf4c05302767bf086914408d092f03da
plan_head_after: 4cf5933d28c613ae63cddaf69ffc8c99939be3d9

tech-stack:
  added: []
  patterns:
    - "Exact ref probe: --no-lazy-fetch show-ref --exists, then symbolic-ref -q --no-recurse, then show-ref --verify; absent, symbolic and direct are distinct outcomes and a missing object is an error, never absence"
    - "Protected-first decision (D-04): the protected rule runs first and its refusal alone is reported when both apply"
    - "Commit staged paths read from git's selected index through the inherited GIT_INDEX_FILE, with renames split (--no-renames) so both sides are checked"

key-files:
  created: []
  modified:
    - src/guard/pre_commit.rs
    - src/model/mod.rs
    - src/git/refs.rs
    - src/git/mod.rs
    - src/git/worktrees.rs
    - src/git/replay.rs
    - src/exit.rs
    - docs/exit-codes.md
    - tests/harness/contract.rs

key-decisions:
  - "With wsx.protectedBranches unset, the protected set is the integration branch (wsx.baseRef or the integration ladder) plus the base remote's cached HEAD target; an explicit list replaces both"
  - "A malformed base-remote HEAD (direct, outside the base remote, invalid name, or symbolic chain) refuses as remote_default_invalid; a dangling or absent cached default adds nothing"
  - "The personal rule applies only when wsx.sourceBranch is configured; then on main, the integration branch and any branch with an exact cut record"
  - "Cut identity comes from the exact record ref regardless of the branch tip; an unreadable, symbolic, missing, non-blob, malformed or unknown-version record refuses as cut_record_invalid naming the repair commands"
  - "A HEAD that is not a valid refs/heads branch refuses as head_not_a_branch; a detached HEAD validates the list and is allowed"
  - "When the personal rule applies, a model resolve failure refuses rather than allowing the commit"

requirements-completed: [GUARD-04, GUARD-05]

duration: 41min
completed: 2026-12-16
---

# Phase 11 Plan 02: Protected and Personal Commit Decisions Summary

`wsx pre-commit` now protects the integration branch and the base remote's cached default by default. On integration, `main` and exactly cut branches it refuses personal paths read from git's selected index. It checks the protected rule first and reads refs through a fenced exact probe that never fetches.

## Performance

- **Duration:** about 41 min (2026-12-16T17:40:21Z to 18:21Z)
- **Tasks:** 3 of 3
- **Files modified:** 9

## Accomplishments

- Default protected set: `model::protected_set` returns the explicit `wsx.protectedBranches` list. When the key is unset it returns `integration_name` plus `remote_default` of the base remote, deduplicated.
- Personal-path decision on shared and cut branches, with a protected-first ordering (D-04).
- `Repo::exact_ref` tells absent, symbolic and direct refs apart through `--no-lazy-fetch`. A partial clone with a promised record refuses with no fetch traffic.
- `Repo::commit_staged_paths` reads the selected index at the owning worktree root, with renames split. A linked worktree's path-limited `next-index-<pid>.lock` is honored.
- New refusal kinds: `remote_default_invalid`, `head_not_a_branch` and `cut_record_invalid`. They are classified in `src/exit.rs` and documented in `docs/exit-codes.md`.

## Branch policy choices

| Branch | Protected (unset list) | Personal rule |
|--------|------------------------|---------------|
| Integration (`wsx.baseRef` or ladder, here `develop`) | yes | yes |
| Base remote cached default (`upstream/HEAD` -> `main`) | yes | yes (`main` literal) |
| Push remote default (`fork/HEAD` -> `forkmain`) | no | no |
| Branch with exact `refs/wsx/cut/<branch>` record | no | yes |
| Workspace and ordinary work branch (`feature/x`) | no | no |
| Explicit `wsx.protectedBranches` list | exactly the list (one empty assignment disables) | unchanged |

When both rules apply, only the protected refusal is reported. The personal rule needs `wsx.sourceBranch`: without it there is no personal model to apply.

## Task Commits

1. **Task 1: Protect integration and the base remote default (GUARD-05)**
   - RED `de5dcc1` test(11-02): add failing default protected-branch commit control
   - GREEN `4d91224` feat(11-02): protect integration and the base remote default
2. **Task 2: Refuse personal paths on shared and cut branches (GUARD-04, GUARD-05)**
   - RED `0c78382` test(11-02): add failing personal-path commit controls
   - GREEN `7e6525c` feat(11-02): refuse personal paths on shared and cut branches
   - `13fa7d8` test(11-02): check promisor traffic before the refusal text
3. **Task 3: Prove the selected index and raw path boundaries (GUARD-04)**
   - `4cf5933` test(11-02): pin the commit guard to git's selected index (no production change; signal shown by mutation)

## RED and GREEN results (host lane, Git 2.56.1, nextest 0.9.148)

| Gate | Selector | Exit | Observed |
|------|----------|------|----------|
| Task 1 RED | `contract::pre_commit_protects_exact_branches` | 100, RED_EVIDENCE_OK | contract.rs:1521 "develop ... is not a protected branch, so the commit may go on" (exit Some(0)) |
| Task 1 GREEN | same | 0 | pass. Full gate exit 0: 1830 passed, 27 skipped |
| Task 2 RED | `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches` | 100, RED_EVIDENCE_OK | contract.rs:1814: the develop personal-path commit was allowed |
| Task 2 GREEN | Task 2 selector, `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema`, Task 1 selector | 0 each | pass. Full gate exit 0: 1831 passed, 27 skipped |
| Task 3 | `contract::pre_commit_checks_gits_selected_index` | 0 | passed on the Task 2 candidate, as the plan anticipated |
| Replay regression | `git::replay::tests::staged_paths_preserve_a_newline` | 0 | 1 passed |
| Final | all four contract selectors, rerun on 4cf5933 | 0 each | pass |
| Final | `scripts/check.sh all` on 4cf5933 | 0 | fmt, clippy, test: 1832 passed, 27 skipped (233 s) |

## Decision mutations (each temporary, reverted, `git diff --quiet src/` confirmed)

| Mutation | Exit | Failing assertion and observed reason |
|----------|------|----------------------------------------|
| Protected always-allow (`protected = false`) | 100 | contract.rs:1521: "develop: ... develop is not a protected branch, so the commit may go on" |
| Protected always-refuse (`protected = true`) | 100 | contract.rs:1416 (`assert_guarded_commit`): "forkmain: ... forkmain is a protected branch, so wsx refuses direct commits on it" |
| Personal always-allow (personal filter false) | 100 | contract.rs:1814: "develop: ... develop is not a protected branch and the commit carries no personal path, so the commit may go on" |
| Personal always-refuse (personal filter true) | 100 | contract.rs:1416: "clean develop: ... develop is the integration branch, which must not carry personal paths" (listing src/clean-develop.txt) |
| Corrupt record treated as absent | 100 | contract.rs:1459: "broken-text: ... rec/broken-text is not a protected branch, so the commit may go on" |
| Fetch fence removed (`VERIFY_ARGS = ["show-ref", "--verify"]`) | 100 | contract.rs:2152: `"fetch" ran during the guarded commit` (trace2 fetch traffic) |
| Selected index dropped (`run_without_var(..., "GIT_INDEX_FILE")`) | 100, RED_EVIDENCE_OK | contract.rs:2415: the "only a" path-limited commit was refused, listing `.planning/staged.md` from the persistent index |
| Renames collapsed (`-M` plus destination-only `R` parsing) | 100, RED_EVIDENCE_OK | contract.rs:2314: "rename source: ... main is not a protected branch and the commit carries no personal path, so the commit may go on" |

## Selected-index evidence

- The logging wsx shim records `GIT_INDEX_FILE` for every hook call. For a path-limited commit in the linked worktree it records the temporary `next-index-<pid>.lock` under that worktree's git dir. The guard refuses or allows from that index, not the persistent one: the mutation that drops the variable reads the persistent index and wrongly refuses on `.planning/staged.md`.
- A staged rename of a personal path to a shared path is refused on `main` because both sides are listed. The rename-collapse mutation lets it through.
- A fixture git wrapper (`WSX_TEST_STAGE_READ=fail|malformed`) proves that an unreadable or malformed staged read refuses with a diagnostic and never allows.
- Switching branches and retrying re-evaluates the destination with staging preserved, which the linked-state assertions check.

## Deviations from Plan

### Auto-fixed and structural deviations

1. **[Rule 3 - Blocking] The pre-commit logic lives in `src/guard/pre_commit.rs`, not `src/guard/mod.rs`.** 11-01 created `pre_commit.rs` as the command's home, and `mod.rs` only re-exports it. Commits 4d91224 and 7e6525c.
2. **[Rule 2 - Critical] Files touched beyond `files_modified`:**
   - `src/git/refs.rs` and `src/git/mod.rs`: the exact ref probe.
   - `src/exit.rs` and `docs/exit-codes.md`: three new refusal kinds that the exit-code tests require to be classified and documented.
3. **[Rule 1 - Bug] clippy `result_large_err`:** fixed by boxing `CutRecordInvalid.problem`. clippy `type_complexity` in the test: fixed with the `MakeRecord` alias. Both folded into GREEN 7e6525c.
4. **[Rule 1 - Test] The Task 1 test changed in Task 2:** its chain section now unsets `wsx.sourceBranch`, so the protected-only expectation holds once the personal rule exists (7e6525c).
5. **[Rule 1 - Test] Promisor assertions reordered (13fa7d8):** fetch traffic is checked before the stderr text. Without this, the no-fence mutation failed on a model error before reaching the traffic assertion.
6. **[Rule 3 - Blocking] Logging shim PATH prefix:** git prepends its exec-path to PATH for hooks, which shadows a fixture `git` wrapper. The shim honors `WSX_TEST_PATH_PREFIX`.
7. **Mutations ran in place, not in a scratch checkout.** Each was reverted with a path-scoped `git checkout -- <file>` and confirmed with `git diff --quiet src/`. Process incident: the first protected-mutation loop ran before GREEN was committed, and its revert discarded the uncommitted GREEN code. I restored it from a scratch backup, re-verified it (selector plus full gate) and committed it as 4d91224, then reran both protected mutations against the committed candidate. Nothing incorrect was committed.
8. **Task 3 needed no production change.** Its signal comes from two mutations, selected-index and rename-collapse.

### Not exercised

- The cut-record manifest's "modified" entry path is not exercised separately. Cut identity is taken from the exact record regardless of tip.
- Lanes: only the host lane (Git 2.56.1) ran. A real Git 2.55.0 binary was not run, so the 2.55 control is covered only by the 2.56.1 host and is unverified on 2.55.0. The container lane (`scripts/check-in-container.sh`) was not run.

## Issues Encountered

The issues above are recorded as deviations. A Bash hook required the Co-Authored-By trailer even on scratch fixture commits, so I added it there.

## Known Stubs

None.

## Next Phase Readiness

11-03 and 11-04 can rely on `model::protected_set`, `Repo::exact_ref` and the selected-index read. The pre-commit JSON shape is unchanged from pre-commit.v1.

## Self-Check: PASSED

- All 9 modified files exist at HEAD 4cf5933.
- All 6 task commits (de5dcc1, 4d91224, 0c78382, 7e6525c, 13fa7d8, 4cf5933) are ancestors of HEAD.
- `scripts/check.sh all` exit 0 on 4cf5933.
