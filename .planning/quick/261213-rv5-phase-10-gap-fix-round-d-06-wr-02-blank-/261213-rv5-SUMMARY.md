---
phase: quick-261213-rv5
plan: 01
subsystem: cut
tags: [cut, cli, d-06, d-05, d-08, gap-fix, ordering]
status: complete
requires: []
provides:
  - "D-06 blank-reason check over Unicode whitespace (issue #81, 10-REVIEW.md WR-02)"
  - "Named tests for the 10-03 leak-order and 10-09 left-out/landed-order backstop truths"
affects: [10-pr-cut-refusal-gates]
tech-stack:
  added: []
  patterns: ["generic AsRef<OsStr> test runner for non-UTF-8 argv"]
key-files:
  created: []
  modified:
    - src/cli/mod.rs
    - tests/cli.rs
    - src/cut/mod.rs
    - tests/harness/contract.rs
decisions:
  - "run_cut D-06 check: a UTF-8 reason is blank when all chars are char::is_whitespace; a non-UTF-8 reason is blank when all bytes are ASCII whitespace or 0x0B"
metrics:
  duration: "about 12 min"
  completed: 2026-12-13
actuals:
  tokens: 2854
  tasks: 3
  commits: 3
plan_head_before: efd11f6d6b27a5cf8cca574f1611ca2b00de29c4
plan_head_after: a3bdf4b043f2244953abe229665e09b500586382
---

# Phase quick-261213-rv5 Plan 01: Phase 10 gap-fix round (D-06 WR-02, ordering backstops) Summary

`wsx cut` now rejects an `--allow-incomplete` reason made only of Unicode whitespace (vertical tab, U+3000, U+00A0, or a mix) with exit 2 before repository discovery. Four new tests pin the leak order of the personal-path audit and the order of the multi-entry incomplete_cut, left-out and landed lists.

## Commits

| Task | Commit | Subject |
|------|--------|---------|
| 1 | 6a3d8dc | fix(10-10): reject Unicode whitespace --allow-incomplete reasons (body: `Fixes #81`) |
| 2 | 8a8e9d3 | test(10-03): pin in-commit personal-path leak order |
| 3 | a3bdf4b | test(10-09): pin multi-entry left-out and landed order |

All three commits carry `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Each was gated on `scripts/check.sh fmt && scripts/check.sh clippy` (exit 0), with the branch checked (`feature/phase-10`) and the staged diff inspected. Nothing was pushed or merged.

## Red and green evidence (Task 1, TDD)

- `target/gsd/261213-rv5-red.log`, run against the unfixed code: the four usage tests (`cut_with_a_vertical_tab_...`, `cut_with_an_ideographic_space_...`, `cut_with_a_no_break_space_...`, `cut_with_a_mixed_unicode_whitespace_...`) gave `exit=100`, each failing at tests/cli.rs:272 with `left: Some(3) right: Some(2)`, so the blank reason reached discovery. The three controls (`ordinary`, `unicode_padded`, `non_utf8`) gave `exit=0`. Counts: 4 nonzero, 3 zero, as the plan expected.
- `target/gsd/261213-rv5-green.log`, run after the fix: all seven gave `exit=0`. The existing `cut_with_an_empty_...`, `cut_with_a_whitespace_...` and `cut_with_no_name_outside_a_repository_is_not_a_usage_error` tests also passed (chained exit 0).

## Observed order and controls (Tasks 2 and 3)

These tasks pin behaviour that already exists, so no red run was possible. Each test passed on the first run, and the observed order matched the plan:

- **10-03 (D-08):** `cut::tests::audit_lists_leaks_by_commit_then_byte_order` saw `{ids[1]} notes/c.md, {ids[0]} notes/a.md, {ids[0]} notes/b.md`: newer commit first, then byte order inside a commit, even though commit 1 wrote b.md before a.md.
  - Failing control: with the expected a/b order temporarily swapped, the test exited 100. The file was then restored.
- **10-09 (D-05, D-06):** `contract::cut_json_lists_incomplete_commits_in_order`, `contract::cut_record_lists_left_out_commits_in_order` and `contract::cut_record_lists_landed_commits_in_order` saw `[first, second]` (replay_range order, parents first) in:
  - refusal.commits and the message;
  - report.left_out and the record's `left-out` lines;
  - report.landed and the record's entries `pick, landed first, landed second`.
  - Failing control: with all three `json!([first, second])` expectations temporarily reversed, each test exited 100. The file was then restored. This control covered only the JSON-array assertions. The record-line assertions are exact vectors too, but they were not mutated separately.
- The existing `cut::tests::audit_refuses_synthetic_personal_path`, `audit_passes_a_synthetic_candidate_without_personal_paths`, `contract::cut_json_names_each_incomplete_commit` and `contract::cut_record_accounts_for_every_source_commit_since_the_fork` still pass.

## Full suite

`bash -c 'scripts/check.sh all > target/gsd/261213-rv5-all.log 2>&1; echo ...'` printed `check.sh all exit=0`. The log ends with `==> check.sh: all OK`, and nextest reported `1820 tests run: 1820 passed (1 slow), 27 skipped`.

## Scope guards

- `git diff --quiet efd11f6 -- docs/cut.md src/git/worktrees.rs src/cut/report.rs` exits 0. docs/cut.md line 183 already matches the fix, so it is unchanged.
- `git diff --name-only efd11f6 HEAD` lists only src/cli/mod.rs, src/cut/mod.rs, tests/cli.rs and tests/harness/contract.rs. The src/cut/mod.rs change is additions only (42/0), all in the test module.
- WR-01 (the D-04 holder check for a branch held by another worktree's `rebase --update-refs` stack) is left for the operator to decide. No code or test was changed for it.

## Deviations from Plan

None. The plan was executed as written. One routine fix: `cargo fmt` rewrapped one line in the new contract test before commit.

## Advisory self-check

- Doc accuracy: the D-06 comment in run_cut describes the new rule (Unicode whitespace, with a byte fallback that counts vertical tab). docs/cut.md already matches.
- No personal data leaked: the test fixtures use only synthetic paths and ids. gitleaks reported no leaks on all three commits.
- Build correctness: fmt, clippy and the full suite are green.

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: src/cli/mod.rs, tests/cli.rs, src/cut/mod.rs, tests/harness/contract.rs, target/gsd/261213-rv5-{red,green,all}.log
- FOUND commits (ancestors of HEAD): 6a3d8dc, 8a8e9d3, a3bdf4b
