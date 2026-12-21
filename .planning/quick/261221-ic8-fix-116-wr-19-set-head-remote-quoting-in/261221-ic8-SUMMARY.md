---
quick_id: 261221-ic8
phase: quick
plan: 261221-ic8
subsystem: init
tags: [init, shell-quoting, review-findings, WR-19, IN-32, IN-33]
status: complete
requirements: [INIT-01, INIT-03]
dependency_graph:
  requires: [src/git/quote.rs shell_word, src/model/mod.rs command_word and rung_prefix]
  provides: [shell-quoted set-head remote in the WorkspaceMayBeDefault message, whole-ref display in that message, a temporary-path guard on commit_manifest's read-first ordering]
  affects: [src/model/mod.rs, src/init/apply.rs, 12-REVIEW-DISPOSITION.md]
tech_stack:
  added: []
  patterns: [command_word for a pasted command and shown for prose, a full ref built as bytes and quoted whole, hand mutations as failing controls for a guard test]
key_files:
  created: []
  modified:
    - src/model/mod.rs
    - src/init/apply.rs
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md
decisions:
  - "[auto] IN-33 fixed with WR-19: same match arm and same binding (planner's choice, carried out)"
  - "[auto] Control C added to the two named mutations: the only control that can turn the registration assertion red (planner's choice, carried out)"
  - "[auto] Review ledger updated in this task, as c3c0b12 did (planner's choice, carried out)"
  - "[auto] worktree_records is a new test helper in src/init/apply.rs: linked() in temp_worktree.rs drops work, and the test must see it"
metrics:
  duration: "about 11 minutes (start time not captured; taken from the first and last command timestamps)"
  completed: 2026-12-21
  tasks: 3
  files: 3
actuals:
  tokens: 3983
  tasks: 3
  commits: 4
plan_head_before: b66c4e46d490c1032b12a8792e869dadd42684e0
plan_head_after: c7e2d3c77d22827044326f3d66ba7c4db91447e6
commits: 4
---

# Quick 261221-ic8: Shell-quote the may-be-default set-head remote (#116, WR-19), with IN-33 and IN-32 Summary

The `workspace_may_be_default` refusal now prints its `git remote set-head` operand through
`command_word`, shows each `refs/remotes/...` name as one C-quoted unit, and
`failed_random_read_commits_nothing` pins the read-before-sweep ordering on the temporary path,
proven by three failing controls. `commit_manifest` is unchanged.

## Commits

| # | SHA | Subject | Files |
|---|-----|---------|-------|
| 1 | 12cdb42 | test(12): add failing tests for may-be-default quoting | src/model/mod.rs |
| 2 | 71117de | fix(12): shell-quote the remote in the may-be-default advice (Refs #116) | src/model/mod.rs |
| 3 | 3312383 | test(12): pin a failed random read before any sweep or worktree | src/init/apply.rs |
| 4 | c7e2d3c | docs(12): record WR-19, IN-32 and IN-33 as fixed | 12-REVIEW-DISPOSITION.md |

Measured: `git rev-list --count b66c4e4..HEAD` is 4. Nothing was pushed, no PR was opened, and
#116 was not commented on or closed.

## Task 1: observed RED at b66c4e4 (production code), then GREEN

Both new tests compiled and failed on their own assertion, each as nextest `FAIL`, exit 100.

- `model::tests::may_be_default_advice_quotes_the_remote_for_the_shell`, panic at
  src/model/mod.rs:2782:13:
  `named_by_head false: the set-head line does not hold "git remote set-head '$(touch${IFS}pwned)' --auto": "Run git remote set-head $(touch${IFS}pwned) --auto, or set wsx.protectedBranches to list the remote's default branch (the list replaces the default protected branches, so name every branch to protect), then run wsx init again; or pass another --workspace."`
- `model::tests::may_be_default_message_shows_each_full_ref_whole`, panic at
  src/model/mod.rs:2836:9:
  `the branch ref is not one quoted unit: "the workspace branch \"caf\\303\\251\" may be the base remote origin's shared default branch, which wsx init never writes: refs/remotes/origin/HEAD names refs/remotes/origin/\"caf\\303\\251\", which does not exist, and wsx.protectedBranches is unset.\nRun git remote set-head origin --auto, ..."`

Scope of the RED claim: the first test stops at its first failing assertion, so at b66c4e4 only
the `named_by_head false` form was observed red. The `named_by_head true` form shares the one
advice `write!`, and is covered by the passing run after the fix, not by a separate red run.

After the fix the seven commands of the verify chain each exited 0 (1 run, 1 passed each): the two
new tests, `command_lines_quote_a_value_for_the_shell`, the two
`resolve_init_refuses_a_workspace_branch_*` model tests, and the two harness tests
`init::workspace_on_a_remote_without_a_cached_head_refuses` and
`init::workspace_named_by_a_dangling_remote_head_refuses`, which read
`git remote set-head origin --auto` from the built binary.

Tracer gate: the verify chain was run end to end on the fixed tree before Task 2 started.

## Task 2: observed control failures (IN-32)

The strengthened test passed on the unchanged `commit_manifest` (exit 0) and was staged before the
controls. Each control was a temporary edit inside `fn commit_manifest`, never staged. Each made
nextest report the test as `FAIL` (exit 100, not a build error) at case `held false, short false`,
and after each `git restore -- src/init/apply.rs`, `git diff --quiet -- src/init/apply.rs` exited 0.

| Control | Mutation | Assertion that failed | Observed |
|---------|----------|-----------------------|----------|
| A | `let run = run_id()?;` moved below `sweep_leftovers(...)` | survival: `held false, short false: the failed read swept the stale leftover under wsx/init, or left something new there` | left `[]`, right `["4242-0", "4242-0.lock"]` |
| B | read moved below `TempWorktree::create(...)`, holder call given `&run_id()?` | the same survival assertion | left `[]`, right `["4242-0", "4242-0.lock"]` |
| C | Control B, with `std::mem::forget(temp)` before returning the read's error | registration: `held false, short false: a worktree other than work is registered after the failed read` | left listed `work` and `work/.git/wsx/init/<pid>-0`, right `work` only |

All three matched the plan's predictions, so the stop rule did not fire.

The hash gate's own control: under Control A the `commit_manifest` hash gate exited 1. On the
restored and on the committed tree it exits 0 (60319a402129816190af699051723091543c66d7).

After Control C was restored: `failed_random_read_commits_nothing`,
`run_id_is_the_hex_of_sixteen_bytes_from_the_random_source` and
`both_commit_paths_carry_this_runs_line` each exited 0.

Not covered by a control: the third new assertion (`left.txt` still holds its bytes). Under
Controls A and B the listing assertion fails first, so no run observed this one red.

## Task 3: ledger and final gate

- Ledger gates: `^open: 35$` count 1; fixed rows for WR-19, IN-32, IN-33 count 3;
  `disposition: open` count 35. `total: 57` and `recorded` unchanged.
- `git diff --quiet b66c4e4 -- Cargo.toml Cargo.lock bin/wsx tests/sandbox.sh` exited 0.
  docs/init.md and src/exit.rs also have no diff from b66c4e4.
- `scripts/check.sh all` on c7e2d3c: exit 0, `check.sh: all OK`. nextest summary:
  `1968 tests run: 1968 passed, 27 skipped`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Lint] clippy rejected the first form of the registration assertions**
- **Found during:** Task 2, before the test was staged for the controls
- **Issue:** `assert_eq!(worktree_records(..), [work.clone()], ..)` tripped
  `clippy::cloned_ref_to_slice_refs` under `-D warnings` (two sites).
- **Fix:** compare against `[work.as_path()]`. fmt, clippy and the named test were rerun and the
  file restaged before any control ran, so all three controls ran against the committed text.
- **Files modified:** src/init/apply.rs
- **Commit:** 3312383

Otherwise the plan was executed as written. The plan's "four commit SHAs" matches the four commits
made.

## Not verified

- `scripts/check.sh deps` was attempted as an extra check and could not run: the host's
  `cargo deny` is 0.22.3 and the pin is 0.20.2 (exit 1 at the version check, before any
  dependency was read). No tool was installed. The plan does not require it; Cargo.toml and
  Cargo.lock are unchanged from b66c4e4.
- `scripts/check-in-container.sh`, `cargo mutants`, `cargo machete` and `cargo llvm-cov` were not
  run (the plan routes the heavy runs elsewhere).
- WR-19 was not reproduced through the built binary with a hostile remote name; the model test
  renders the error directly. The binary path is checked only for the bare name `origin`.
- The pre-existing uncommitted change to `.planning/config.json` was left untouched and unstaged.

## What stays open

- Every other info finding (IN-29, IN-30, IN-31 and the rest) goes to the operator's backlog issue.
- 12-VALIDATION.md's IN-32 row is for the next validation audit to close.
- #116 closes through the phase PR; the fix commit carries `Refs #116`.

## Self-Check: PASSED

- Commits 12cdb42, 71117de, 3312383 and c7e2d3c are ancestors of HEAD (`git log` after the last
  commit lists them in order on feature/phase-12).
- src/model/mod.rs holds `fn may_be_default_advice_quotes_the_remote_for_the_shell`;
  src/init/apply.rs holds `4242-0`; the ledger holds `open: 35` (each checked by the gates above).
