---
phase: 06-pre-push-guard
plan: 02
subsystem: guard
tags: [pre-push, git-hook, guard, rev-list, diff-tree, harness]
requires:
  - phase: 06-pre-push-guard
    provides: "06-01: wsx pre-push, the tip-tree check, judged_paths, decide's range argument, push_refs, the real-push adapter"
provides:
  - "Repo::range_commits (git rev-list --end-of-options tip ^old ^integration) and Repo::commit_paths (git diff-tree --stdin --raw -z, parsed by position)"
  - "the range half of guard::run (GUARD-01 b), bounded by the remote's old value and the model's integration tip (D-08)"
  - "git::Error::PushedNotACommit, kind pushed_not_a_commit (git_failed, exit 6)"
  - "harness deletes: an empty local ref is git's (delete) line and refspec :<ref>"
  - "direct-run helpers in tests/harness/guard.rs (direct_fixture, origin_push_input, run_pre_push_in)"
affects: [06-03, 06-04, 06-05, 06-06]
actuals:
  tokens: 20201
  tasks: 3
  commits: 7
plan_head_before: 76eef8bc47ed7a1e45ee4f291628a3bc99ec02e5
plan_head_after: b45d9313dc6e3be1fbe9816b03d85e014afafca7
tech-stack:
  added: []
  patterns:
    - "a NUL-framed git stream that mixes headers and paths is parsed by position (every path follows its own ':'-led raw record), never by comparing a token with an id"
    - "a guard check that no scenario can drive (a subdirectory cwd, an object no ref names) is a direct #[test] built like run_case's fixture, with no observer"
key-files:
  created:
    - src/git/range.rs
  modified:
    - src/git/mod.rs
    - src/git/reads.rs
    - src/git/testing.rs
    - src/guard/mod.rs
    - src/exit.rs
    - docs/exit-codes.md
    - tests/harness/guard.rs
    - tests/harness/action.rs
    - tests/harness/rust.rs
key-decisions:
  - "06-02: commit paths come back as CommitPaths = (ObjectId, Vec<(Vec<u8>, bool)>), a type alias for the contract's literal type"
  - "06-02: the range bounds are built by guard::bounds(update, integration tip), old value first; the oracle was recorded refusing add-then-remove and rename-in (Parity) and passing rename-out, the up-copy counterpart, the -s ours merge, the empty tree in the range and the annotated tag (fixed:)"
requirements-completed: [GUARD-01, GUARD-02]
coverage:
  - id: D1
    description: "The guard reads the pushed range and each commit's paths through git: renames list both sides, merges diff against the first parent, empty trees are marked, raw bytes survive, no header is read as a path"
    requirement: GUARD-01
    verification:
      - kind: unit
        ref: "src/git/range.rs#git::range::tests (18 tests, each run alone with --no-tests=fail)"
        status: pass
    human_judgment: false
  - id: D2
    description: "A push whose range adds then removes, renames into or out of a personal path, or adds an empty personal tree, is refused through a real git push although the tip is clean"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::add_then_remove_in_one_range::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::rename_into_personal_path::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::rename_out_of_personal_path::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::empty_personal_tree_in_the_range_is_refused::rust"
        status: pass
    human_judgment: false
  - id: D3
    description: "The range is bounded by the remote's old value and the integration tip, never by remote workspace refs (D-08, SC3)"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::remote_old_value_bounds_the_range::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::integration_history_is_outside_the_range::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::range_not_bounded_by_workspace_refs::rust"
        status: pass
    human_judgment: false
  - id: D4
    description: "diff.relative cannot hide a personal path when wsx runs from a subdirectory (SC2)"
    requirement: GUARD-02
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::diff_relative_cannot_hide_a_path_from_a_subdirectory"
        status: pass
    human_judgment: false
  - id: D5
    description: "D-10: a delete passes unread, an annotated tag is peeled and checked, a pushed tree refuses as pushed_not_a_commit (exit 6)"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::delete_passes_unchecked::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::annotated_tag_is_checked::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::non_commit_object_refuses"
        status: pass
      - kind: unit
        ref: "src/exit.rs#exit::tests::every_git_error_has_its_class"
        status: pass
    human_judgment: false
duration: 23min
completed: 2026-11-20
status: complete
---

# Phase 6 Plan 02: The pushed range Summary

**Every commit a push would add beyond the remote's old value and the integration tip is read through `git rev-list` and diffed against its first parent by one `git diff-tree --stdin --raw -z --no-renames` child, parsed by position, and any personal path it touches refuses the push; deletes pass, tags are peeled, a pushed tree refuses as `pushed_not_a_commit`.**

## Performance

- **Duration:** about 23 min
- **Started:** 2026-11-20T11:29:00Z
- **Completed:** 2026-11-20T11:52:03Z
- **Tasks:** 3
- **Files modified:** 10

## Accomplishments

- `src/git/range.rs`: `range_commits` (`RANGE_ARGS`, hex ids after `--end-of-options`) and `commit_paths` (`PATHS_ARGS`, the fifteen D-07 arguments, ids on stdin); the parser reads raw records by position, so an empty commit, a file named like a commit id, and the `--name-only` shape (refused) are all handled as the contract says.
- `guard::run` judges the pushed range per checked update: exclusions are the old value (when the remote has the ref) then `model.integration.tip`; each commit's entries go through `judged_paths`, so an empty tree is judged and a directory is reported through its files.
- Nine new scenarios enabled on the Rust side and two direct tests; `range_walk`, `commit_ids`, `render_ids` now wait for phase 13 and `commit_id` for phase 7.
- `git::Error::PushedNotACommit` with its doc row; the harness drives deletes through `:<ref>` and git's `(delete)` line.

## Oracle records (new scenarios)

| Scenario | Case | Oracle | Class |
|----------|------|--------|-------|
| add_then_remove_in_one_range | subject | refuses, exit 1 (pinned stderr) | Parity |
| rename_into_personal_path | subject | refuses, exit 1 (pinned stderr) | Parity |
| rename_out_of_personal_path | subject | passes, exit 0 | fixed: (git log lists only a moved file's new name) |
| remote_old_value_bounds_the_range | subject | passes, exit 0 | Parity |
| remote_old_value_bounds_the_range | counterpart (up-copy) | passes, exit 0 | fixed: (`--remotes=origin` bound) |
| integration_history_is_outside_the_range | subject | passes, exit 0 | Parity |
| range_not_bounded_by_workspace_refs | subject | passes, exit 0 | fixed: (`--remotes=origin` holds workspace/dev) |
| empty_personal_tree_in_the_range_is_refused | subject | passes, exit 0 | fixed: (no path for an empty tree) |
| delete_passes_unchecked | subject | passes, exit 0 | Parity |
| annotated_tag_is_checked | subject | passes, exit 0 | fixed: (tags match no branch pattern) |
| annotated_tag_is_checked | counterpart (v-clean) | passes, exit 0 | Parity |

Every scenario carries the shared known-positive and clean controls; all are registered `oracle, rust_enabled`, so both loops of Task 2's verify ran with no scenario left out.

## TDD Gate Compliance

- **Task 1 RED** (`e8f5e99`): `git::range::tests::range_commits_matches_git_rev_list` failed on the id comparison (left `[]`, right git's five ids). `gsd_run check tdd-red-evidence target/gsd/06-02-red-evidence.json`: **RED_EVIDENCE_OK** (target_test_failed, JUnit). Semantic assessment: the target ran against the stub body and failed on its planned assertion, not on a build or fixture fault. **GREEN** `e4cda50`.
- **Task 2 RED** (`43abbb6`): `guard::add_then_remove_in_one_range::rust` failed with wsx's exit 0 against the expected 1 (no range read yet). **RED_EVIDENCE_OK** (`target/gsd/06-02-red-evidence-2.json`). Semantic assessment: the real push ran through the hook and the guard passed a clean tip, the planned reason. **GREEN** `1521fd3`.
- **Task 3 RED** (`b452df7`): `guard::non_commit_object_refuses` failed on the stderr assertion (06-01's "peel <id> to a commit" wording) after its control (the commit, exit 0) and the exit-6 assertion passed. **RED_EVIDENCE_OK** (`target/gsd/06-02-red-evidence-3.json`). **GREEN** `b45d931`.
- No REFACTOR commits.

## Task Commits

1. **Task 1: range and commit paths through git** - `e8f5e99` (test), `e4cda50` (feat), `4af08c9` (docs: comment fix, see deviations)
2. **Task 2: range judged in guard::run, range scenarios** - `43abbb6` (test), `1521fd3` (feat)
3. **Task 3: deletes, tags, non-commits (D-10)** - `b452df7` (test), `b45d931` (feat)

## Files Created/Modified

- `src/git/range.rs` - RANGE_ARGS, PATHS_ARGS, CommitPaths, range_commits, commit_paths, parse_range, parse_commit_paths, record_is_tree; 18 tests
- `src/git/mod.rs` - `mod range;`, PushedNotACommit and its Display
- `src/git/reads.rs` - four expectation reasons retargeted (phase 13, phase 7)
- `src/git/testing.rs` - `git::range::tests::` in DISCOVERING_SUITES
- `src/guard/mod.rs` - range check in check_ref, `bounds`, peel failure mapped to PushedNotACommit, module doc
- `src/exit.rs`, `docs/exit-codes.md` - kind pushed_not_a_commit (git_failed)
- `tests/harness/guard.rs` - nine scenarios, two direct tests, direct-run helpers
- `tests/harness/action.rs` - delete lines, `(delete)` in Display, pre_push_input_writes_a_delete_line
- `tests/harness/rust.rs` - `:<ref>` refspec for a delete

## Decisions Made

- `CommitPaths` type alias for the contract's `(ObjectId, Vec<(Vec<u8>, bool)>)`, so the two signatures stay readable (clippy type_complexity).
- The range call is `repo.range_commits(git, &tip, &bounds(&update, &model.integration.tip))?`, one line, so the integration bound is visible at the call.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `git::range::tests::` added to DISCOVERING_SUITES**
- **Found during:** Task 1 RED
- **Issue:** the range tests discover a repository and call `rerun_scrubbed()`; `git::testing` requires every such module in its list.
- **Fix:** one entry (array 9 -> 10) in `src/git/testing.rs`, a file outside the task's list.
- **Committed in:** e8f5e99

**2. [Rule 1 - Bug] stray backslashes in the range test doc comments**
- **Found during:** Task 2
- **Issue:** the Task 1 test comments were written with `\\\`` where a backtick belonged (an authoring slip, no code effect).
- **Fix:** 14 comment lines in `src/git/range.rs`.
- **Committed in:** 4af08c9 (separate docs commit; adds one commit beyond the plan's six)

**3. [Rule 3 - Blocking] fixture directories for `git mv`**
- **Found during:** Task 1 GREEN and Task 2 oracle runs
- **Issue:** `git mv` into a directory that does not exist fails (`destination directory does not exist`).
- **Fix:** the rename fixtures create the destination first (`src/keep.txt` in the unit test, `.planning/` in `rename_in`).
- **Committed in:** e4cda50, 43abbb6

---

**Total deviations:** 3 auto-fixed (2 blocking, 1 bug). **Impact:** no scope added; every name and string the contract fixes is as written.

## Issues Encountered

None open. Negative controls run once by hand and reverted: `bounds` without the integration tip fails `integration_history_is_outside_the_range::rust` (exit 1 against 0); `bounds` without the old value fails `remote_old_value_bounds_the_range::rust` (exit 1 against 0).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Ready for 06-03. 06-04 inserts the old value's presence check before `range_commits` and replaces `range_commits_honours_a_shallow_boundary_as_git_does`; until then an absent old object fails the push with rev-list's `bad object` as `git_failed`.

## Self-Check: PASSED

- FOUND: src/git/range.rs, docs/exit-codes.md row `| \`pushed_not_a_commit\` | git_failed |`
- FOUND commits on this branch: e8f5e99, e4cda50, 4af08c9, 43abbb6, 1521fd3, b452df7, b45d931 (7, measured with git rev-list from the plan ledger)
- `scripts/check.sh all` exit 0, last line "==> check.sh: all OK" (after Task 3)

---
*Phase: 06-pre-push-guard*
*Completed: 2026-11-20*
