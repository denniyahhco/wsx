---
phase: 07-workspace-sync
plan: 03
subsystem: sync
tags: [sync, cli, json, schema, tracer, tdd]
status: complete

requires: ["07-01", "07-02"]
provides:
  - "sync::run (model, record read 1b, worktree list, holder, fetch, record read 4, local fast-forward, up-to-date check, merge_in in the holder)"
  - "sync::Report, Outcome, Refusal (NotCheckedOut), Local, LocalStatus, RECORD_PREFIX, record_ref, merge_message"
  - "sync::report::{Human, human, json} with the closing-clause rule and the shell_word fix rule"
  - "CommandId::Sync, the sync COMMANDS entry and docs/json/sync.v1.schema.json pinned at 999dad4a46c87ff903559680a249850e17443b74"
  - "git::merge_argv (the argv merge_in runs) and the git::WorktreeEntry re-export"
affects: [07-04, 07-05, 07-06, 07-07, 07-08, 07-09, 07-11, 07-12]

actuals:
  tokens: 14400
  tasks: 2
  commits: 4
plan_head_before: 8ecdf4fc8eb1bb97192422f4511bd47048e0052c
plan_head_after: 5fdc3d7329e7f3f3355e40d337e8160c3cce88b6

tech-stack:
  added: []
  patterns:
    - "A refusal's human lines and its JSON message/fix come from one function (refusal_lines), so the two forms cannot disagree"

key-files:
  created:
    - src/sync/mod.rs
    - src/sync/report.rs
    - docs/json/sync.v1.schema.json
  modified:
    - src/main.rs
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/git/mod.rs
    - src/git/merge.rs
    - tests/harness/sync.rs
    - tests/harness/contract.rs

key-decisions:
  - "A refusal prints only its first line with the `wsx sync: ` prefix; the follow-up line and the tab-indented command are unprefixed, so refusal.message is the lines joined with the prefix dropped from the first"
  - "The fast-forward diagnostic prints only when sync did not refuse; a refusal's closing clause names the fast-forward instead"
  - "git::merge_argv builds the merge argv for both merge_in and sync's failed-merge GitFailed, so the error names the command that ran"

requirements-completed: []

coverage:
    human_judgment: false

duration: 14min
completed: 2026-12-06
---

# Phase 7 Plan 03: wsx sync tracer Summary

`wsx sync` now works end to end from any worktree. It fetches the integration branch, fast-forwards local develop only by update-ref with its old value, and merges by id in the worktree that has the workspace branch checked out. It reports merged, up to date, or not checked out in prose and in JSON, and the JSON follows a pinned v1 schema.

## Tasks

1. **Task 1 (tracer): sync end to end.** RED `bd74d46`, GREEN `fb30839`
2. **Task 2: every tracer outcome pinned in the contract and the report.** RED `4079079`, GREEN `5fdc3d7`

## TDD Gate Compliance

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::self_test::rust)'` exited 100. Report: nextest JUnit `target/nextest/default/junit.xml`. `gsd_run check tdd-red-evidence target/gsd/07-03-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Semantic assessment: the target ran and failed on its first difference, exit code (expected 0, got 2), with stderr `wsx: unknown command sync`. That is the planned reason, not a build, fixture or adapter fault.
- **Task 2 RED:** the named target `not_checked_out_without_a_shell_word_prints_no_command` passed against Task 1's code, which already applied the shell_word rule. Each listed test was run singly. `merged_verdict_names_the_worktree`, `up_to_date_verdict_names_the_integration`, `not_checked_out_names_git_switch`, `not_checked_out_without_a_shell_word_prints_no_command`, `fast_forward_is_reported`, `json_of_a_refusal_has_kind_message_and_fix` and `refusal_after_the_fetch_says_what_was_fetched` all passed. `refusal_after_a_fast_forward_names_it` failed, so it became the target. `scripts/check.sh test -E 'test(=sync::report::tests::refusal_after_a_fast_forward_names_it)'` exited 100, and `target/gsd/07-03-red-evidence-2.json` gave `RED_EVIDENCE_OK`. Semantic assessment: the test failed on its planned assertion. The first diagnostic was `wsx sync: fast-forwarded develop to origin/develop`, not the refusal line.
- GREEN: after each GREEN commit, `scripts/check.sh all` exited 0 and its last line was `==> check.sh: all OK`.

## Verification

- The Task 1 verify loop passed every listed test: 14 tests, including both sides of `workspace_not_checked_out` and `sync_from_feature_worktree`, the three contract tests and the two registry tests.
- The Task 2 verify loop passed all 8 report tests. `scripts/check.sh all` exited 0 after the last commit, with `target/gsd/07-03-all.log` ending `==> check.sh: all OK`.
- `rg -c 'Rust side not enabled until phase 7' tests/harness/sync.rs` printed 1 (fork_layout). `rg -c '\("sync", 1, "' tests/harness/contract.rs` printed 1.
- The oracle sides of the two new scenarios passed against the outcomes stated in the plan: the detached refusal is exit 1 with the expected stderr, and the feature-worktree refusal is Recorded exit 1 with the expected stderr. No recorded outcome differed from the plan.

### Contract cases (sync_cases, in both exhaustive tests)

| Case | Exit | Kind / check |
|------|------|--------------|
| merged | 0 | outcome merged, merge_commit hex, local_integration[0].status fast_forwarded |
| up_to_date | 0 | outcome up_to_date, merge_commit null |
| refused | 1 | no error key; refusal.kind not_checked_out, worktree null, refusal.fix "git switch workspace/dev" |
| usage | 2 | usage |
| not_configured | 3 | workspace_candidates (two_candidates) |
| local_branch | 0 | base_remote null, local_integration [] |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `git::merge_argv` added in src/git/merge.rs, a file not in the plan's list**
- **Found during:** Task 1
- **Issue:** the plan needs a non-zero merge to fail with `Error::GitFailed` carrying the merge argv. `merge_in` returns only the `Output`, and `MERGE_ARGS` is private to merge.rs.
- **Fix:** merge.rs now has `pub fn merge_argv(message, tip)`, which `merge_in` itself uses. `merge_in`'s child is unchanged. `git/mod.rs` re-exports the function.
- **Files modified:** src/git/merge.rs, src/git/mod.rs
- **Commit:** fb30839

**2. [Rule 1 - Bug] The fast-forward line came before a refusal's own line**
- **Found during:** Task 2 RED
- **Issue:** the plan expected Task 2's GREEN to apply the shell_word rule, but Task 1 had already applied it. The test that failed was `refusal_after_a_fast_forward_names_it`, because the fast-forward line printed first.
- **Fix:** the fast-forward line now prints only when sync did not refuse, and the closing clause names the move. `fast_forward_is_reported` is the control and still requires the line on a merge. The commit subject describes this change, not the plan's predicted "apply the shell_word rule".
- **Files modified:** src/sync/report.rs
- **Commit:** 5fdc3d7

RED evidence is stored under `target/gsd/` (gitignored), as the plan and 07-01/07-02 do, not under tdd.md's `.gsd/tdd-evidence/` path.

## Known Stubs

None. The holder, fetch and merge paths are wired to the real git children. 07-08 adds the human lines for `StaleCheckedOut` and `Diverged`, and the plan schedules them there.

## Self-Check: PASSED
