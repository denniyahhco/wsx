---
phase: 12
plan: 23
quick_id: 261221-b0y
subsystem: init
status: complete
gap_closure: true
tags: [init, d-34, d-35, in-22, wr-07, tdd]
requires: [12-22]
provides:
  - "Wsx-Init-Run per-run message line on both commit paths; made_by_this_run reads the commit's own message"
  - "Repo::commit_message through the history fence"
  - "workspace_may_be_default refusal (invalid_config, exit 4)"
affects: [docs/init.md, docs/exit-codes.md, 12-REVIEW-DISPOSITION.md]
tech-stack:
  added: []
  patterns: ["provenance by a per-run commit trailer instead of a reflog entry"]
key-files:
  created: []
  modified:
    - src/git/commit.rs
    - src/init/apply.rs
    - src/init/mod.rs
    - src/model/mod.rs
    - src/exit.rs
    - tests/harness/init.rs
    - docs/init.md
    - docs/exit-codes.md
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md
decisions:
  - "[auto] docs/init.md naming rewrite moved from Task 1 to Task 3 (planner decision; keeps Task 1 at four files; the old wording lived only between 6a59bd3 and 9551b61)"
  - "[auto] The run line is its own last paragraph after a blank line, so git treats it as a trailer (planner decision; D-34 leaves message text to discretion)"
  - "[auto] commit_message reads through history_read, so a replace ref cannot substitute another message, matching commit_parents (planner decision)"
  - "[auto] New kind workspace_may_be_default, variant WorkspaceMayBeDefault { branch, remote }, class invalid_config like workspace_protected (planner decision; D-35 leaves names to discretion)"
  - "[auto] Item (3) covers exactly the 12-VALIDATION.md open-gap row with D-34 outcomes; no extra cases (planner decision)"
  - "[auto] holder_without_a_head_reflog_names_this_runs_commit, branch_log_read_as_head_log_names_no_commit and linked_holder_without_reflogs_names_no_copied_commit keep their bodies; only doc comments (and one assertion message) changed (planner decision)"
  - "[auto] Ledger changes only IN-22 and WR-07; IN-24, IN-26, IN-27 stay open for the next review (planner decision, operator note on info findings)"
  - "[auto] holder_switched's branch asserted through refusal.message naming refs/heads/side, because init.v1's refusal object has no branch member (executor; init.v1 must not change)"
metrics:
  duration: 29min
  started: 2026-12-21T13:14:01Z
  completed: 2026-12-21T13:43:25Z
  tasks: 3
  files: 9
estimate:
  tokens: 55000
  tasks: 3
actuals:
  tokens: 28858
  tasks: 3
  commits: 7
plan_head_before: d24122ed32f65ec403ec854f565af6b4898bd19f
plan_head_after: 8da26aa58c451280ced0e856f3eb9626eaeeb6e4
---

# Phase 12 Plan 23: D-34 run-line naming and D-35 default-branch refusal Summary

init now proves its own manifest commit by a `Wsx-Init-Run: <pid hex>-<nanos hex>` trailer that every manifest commit carries, read back from the commit object through the history fence, so a hook's cherry-pick of a pre-run copy or of an earlier run's commit is never named (IN-22, #112). It also refuses `workspace_may_be_default` (exit 4) when `wsx.protectedBranches` is unset, the base remote has no cached HEAD and the workspace branch exists on that remote (WR-07, #113).

BASE (HEAD before the plan): `d24122e`. Base check: `git diff --quiet 4de1bfb -- src tests docs` exited 0 before the RED commit, so "fails at 4de1bfb" means fails on the tree before this plan's fixes.

## Commits

| Task | Commit | Subject |
|------|--------|---------|
| 1 RED | 1f48dbe | test(12-23): add failing tests for hook copies named as init's |
| 1 GREEN | 6a59bd3 | fix(12-23): prove init's commit by a per-run message line (Fixes #112) |
| 2 RED | 3c86d24 | test(12-23): add failing test for an unknown remote default |
| 2 GREEN | 5dba42e | fix(12-23): refuse a workspace branch that may be the default (Fixes #113) |
| 3 tests | a1da937 | test(12-23): pin the message-line naming cases after D-34 |
| 3 docs | 9551b61 | docs(12-23): document init's per-run message line (Refs #112) |
| 3 ledger | 8da26aa | docs(12-23): record IN-22 and WR-07 as fixed (ledger file only) |

## What changed

- **src/git/commit.rs:** added `Repo::commit_message`, which runs `cat-file commit` through `history_read`, so replace refs, grafts and the shallow file do not apply. A non-zero exit is `GitFailed`. An object with no blank line is `GitBadOutput`, and the error never includes the message. `commit_only` lost its reflog-action parameter and now passes an empty variable set. Removed `head_log`, `HEAD_LOG_ARGS`, `REFLOG_ACTION_VAR` and their four tests. Added `commit_message_reads_the_raw_message`.
- **src/init/apply.rs:**
  - Added `RUN_TRAILER`, `run_id()`, `run_line()` and `init_message()`, and deleted `reflog_action()`.
  - `commit_manifest` builds the run id first and only once. `apply_in_holder` takes it as a seventh parameter and commits `init_message(run)` with `commit_only`. `commit_in` takes `message` and commits the same bytes.
  - `made_by_this_run(repo, git, run, commit)` accepts a commit only when one message line is exactly equal to `run_line(run)`. A failed read gives false.
  - `holder` was dropped from `made_by_this_run`, `is_init_commit` and `is_changed_init_commit`.
  - All doc comments were rewritten for D-34. `REFLOG` (the publish reason) stays.
- **src/init/mod.rs:** four Refusal doc comments now say "its message carries this run's line". The message strings are unchanged.
- **src/model/mod.rs:**
  - Added the `Error::WorkspaceMayBeDefault { branch, remote }` variant and its message. The message names `git remote set-head <remote> --auto` and `wsx.protectedBranches`.
  - Added the D-35 check in `refuse_protected` after the membership check, cheapest first: the key is unset, then there is no `remote_default`, then the `exact_ref` of `refs/remotes/<base>/<branch>` is not Absent.
  - `protected_set` is byte-for-byte unchanged (the awk diff gate exits 0).
- **src/exit.rs, docs/exit-codes.md:** `workspace_may_be_default` is mapped to `invalid_config`, with a `model_cases` entry and a doc row.
- **docs/init.md:** the message block shows the run line, and the D-35 paragraph was added. The naming section, the moved-shape sentence and the three table rows were rewritten for D-34, and so were the fail-safe and consequences paragraphs. There is no mention of `GIT_REFLOG_ACTION`, `wsx init <id>` or a reflog subject.
- **Ledger:** IN-22 and WR-07 are `fixed`; open is 33 and total is 48.

## TDD Gate Compliance

### RED evidence

Every record is under `.gsd/tdd-evidence/12-23/`, which git ignores. Each record was built from nextest's JUnit report and returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 100). Each ran on a tree whose non-test code matched 4de1bfb's.

| Record | Target | Failed at | Semantic assessment |
|--------|--------|-----------|---------------------|
| t1a-red | `init::post_commit_cherry_pick_of_a_copy_names_no_commit` | tests/harness/init.rs:3321, `refusal.commit` was `4703be94` (C, the hook's cherry-pick of O) against null | Valid. The control run applied. Exit 1, outcome and kind `holder_switched` passed. The cherry-pick inherited the run's `GIT_REFLOG_ACTION`, so 4de1bfb named C. |
| t1b-red | `init::post_commit_cherry_pick_of_an_earlier_run_names_no_commit` | tests/harness/init.rs:3321, `refusal.commit` was `249fa0fb` (C, the cherry-pick of E) against null | Valid. The earlier run applied, the setup asserts passed, and it failed on the planned target before the line assertions. |
| t1c-red | `init::apply::tests::holder_commit_without_a_reflog_names_this_runs_commit` | src/init/apply.rs:2275, `refusal.commit()` was None against develop's new tip `04bcb97f` (switch variant) | Valid. The control applied, and kind, branch and committed passed. With no reflog, 4de1bfb names nothing. |
| t1d-red | `init::apply::tests::both_commit_paths_carry_this_runs_line` | src/init/apply.rs:2342, the held run's message was `MESSAGE` with no run line | Valid. The run applied, and the message had no line. |
| t2-red | `init::workspace_on_a_remote_without_a_cached_head_refuses` | tests/harness/init.rs:3586, the first `--workspace main` preview exited 0 `ready` against exit 4 | Valid. The setup passed, including the check that `refs/remotes/origin/HEAD` is absent. `protected_set` held only develop. |

The RED commits' diff proofs:
- In 1f48dbe, `git diff --numstat` shows `194 0 src/init/apply.rs` and `165 0 tests/harness/init.rs`. Its one apply.rs hunk is `@@ -2192,0 +2193,194 @@ mod tests {`, after `mod tests {` at line 958.
- 3c86d24 shows `133 0 tests/harness/init.rs` only.
- Every RED commit comes before its GREEN commit.

### GREEN

The Task 1 verify list passed, one named test per command: 28 tests, including all six new ones and every CR-05, WR-10 and positive-naming regression test. The Task 2 list (8 tests) and the Task 3 list (5 tests) passed too.

## Mutation controls

Each mutation was applied alone on the committed fix. The named tests were run, then the file was restored with `git checkout -- <file>`. Afterwards `git status --porcelain -- src tests` printed nothing.

| Control | Mutation | Failed test, assertion |
|---------|----------|------------------------|
| T1 (a) | made_by_this_run accepts any line starting with `RUN_TRAILER` | `init::post_commit_cherry_pick_of_an_earlier_run_names_no_commit` (refusal.commit, init.rs:3312); `made_by_this_run_needs_this_runs_line` at "another run's id" (test-b) |
| T1 (b) | accepts a line starting with `run_line(run)` | `made_by_this_run_needs_this_runs_line` at "a prefix of the id" |
| T1 (c) | returns true | `post_commit_cherry_pick_of_a_copy_names_no_commit` (refusal.commit); `reset_then_switch_to_a_copied_manifest_names_no_commit` ("is not init's"); `branch_log_read_as_head_log_names_no_commit` ("is not init's") |
| T1 (d) | apply_in_holder commits `MESSAGE` | `both_commit_paths_carry_this_runs_line` (held true); `holder_switch_inside_the_window_names_the_branch_committed_to` ("the refusal names the commit on develop"); `holder_commit_without_a_reflog_names_this_runs_commit` (switch variant) |
| T1 (e) | commit_manifest passes `MESSAGE` to commit_in | `both_commit_paths_carry_this_runs_line` (held false, the temporary path) |
| T1 (f) | commit_message reads through `git.run`, not `history_read` | `commit_message_reads_the_raw_message` at "commit_message followed the replace ref" |
| T2 (a) | drop the remote-ref condition | harness `main-notes` ready_preview; model `local-notes` resolve |
| T2 (b) | drop the unset-key condition | harness `wsx.protectedBranches develop` ready_preview; model "a set key turns the rule off" |
| T2 (c) | drop the no-cached-HEAD condition | harness ready_preview of main after `set-head origin --auto`; model "a cached HEAD naming develop" |
| T3 (m1) | made_by_this_run returns true | `run_line_dropped_by_a_message_hook_names_no_commit`, `commit-msg` case, refusal.commit null |
| T3 (m2) | also require init's subject as the first line | `subject_edit_or_reflog_loss_still_names_init_commit`, `subject_edited` case, "N is named" |

The two reflog cases have no in-tree mutation, because the property they check is that no code reads a reflog. 12-VERIFICATION.md's binary table is the contrast: there, 4de1bfb named nothing in both cases.

## Gates

- `scripts/check.sh all` after Task 1: exit 0, `1958 tests run: 1958 passed, 27 skipped` (log `gate-task1-all.log`).
- After Task 2: exit 0, `1960 tests run: 1960 passed, 27 skipped`.
- Final, at 8da26aa: **exit 0, `Summary [ 233.677s] 1962 tests run: 1962 passed, 27 skipped`, `check.sh: all OK`** (log `.gsd/tdd-evidence/12-23/gate-task3-all.log`, git-ignored).
- Container parity: `scripts/check-in-container.sh all` at 8da26aa gave **exit 0**, `Summary [ 190.816s] 1962 tests run: 1962 passed, 27 skipped`, `check.sh: all OK`. Log: `.gsd/tdd-evidence/12-23/gate-container-all.log` (git-ignored, removed with the worktree).
- Every acceptance grep from the plan gave its expected value:
  - `GIT_REFLOG_ACTION` occurs 0 times in src and tests.
  - head_log, reflog_action and their names in commit.rs: 0.
  - `fn commit_message(`: 1.
  - `made_by_this_run(repo, git, run, `: 3.
  - `init_message(`: 6.
  - `const REFLOG`: 1.
  - The mod.rs reflog phrases: 0.
  - The removed tests: 0. The new tests: 2 harness, 3 in apply.rs.
  - `core.hooksPath=/nonexistent cherry-pick`: 2.
  - `WorkspaceMayBeDefault`: 2 in exit.rs, 8 in mod.rs.
  - The docs/exit-codes.md row: 1.
  - In docs/init.md, the negative gates are all 0. The positive gates are `Wsx-Init-Run: <id>` 1, "this run's `Wsx-Init-Run` line" 5, `operator decision D-34` 2, `with no reflogs at all` 2 and "copies or amends" 1.
  - The preservation gates are "a commit of init's moved shape" 2 and `prepare-commit-msg` 2.
  - Ledger: 2 rows fixed, 2 frontmatter entries fixed, `open: 33` 1, `total: 48` 1.
- These are unchanged from 4de1bfb: `docs/json`, `tests/harness/contract.rs`, `Cargo.toml` and `Cargo.lock` (the diff is empty).

## Deviations from Plan

1. **[Rule 3 - Blocking acceptance gate] Inlined the cherry-pick hook body.**
   - Found during: Task 1 GREEN.
   - Issue: the RED commit built the IN-22 post-commit hook with a helper. That left one occurrence of `core.hooksPath=/nonexistent cherry-pick`, and the plan's gate expects 2.
   - Fix: the literal hook body is now in each of the two tests, and the helper was removed. Test behavior is the same, and both tests were re-run green.
   - Files: tests/harness/init.rs. Commit: 6a59bd3, in the fix commit.
2. **[Rule 1 - Spec vs. contract] `refusal.branch` asserted through the message.**
   - Found during: Task 3.
   - Issue: the plan says to assert `refusal.branch` `refs/heads/side`. init.v1's refusal object has no `branch` member, and the plan forbids changing init.v1.
   - Fix: the helper asserts that `refusal.message` names `refs/heads/side`. Both the named and the unnamed message forms include the branch.
   - Files: tests/harness/init.rs. Commit: a1da937.
3. **Test shape:** `made_by_this_run_needs_this_runs_line` makes each commit (N, M, S, P) through one closure that resets after each commit, including after N. The plan resets before M, S and P, so the outcome is the same: every object stays readable by id.

No existing test needed a fixture fix for D-35 (Task 2 step 3): none was affected, so none was changed.

## Shallow self-check (per task)

- Task 1: no reflog-action wording remains in src or tests. docs/init.md described D-33 only between 6a59bd3 and 9551b61, as planned. No leaked data: the run id is the pid and a timestamp, the trade-off D-34 accepts (T-12-80).
- Task 2: the message's advice matches the harness check, which follows that advice and clears the refusal. The doc paragraph matches the code's three conditions.
- Task 3: docs/init.md's claims checked against code and tests:
  - The message is read with replace refs, grafts and the shallow file ignored (`commit_message` uses `history_read`; mutation f).
  - An expired or unreadable reflog changes nothing (`subject_edit_or_reflog_loss_still_names_init_commit`).
  - A hook that drops the line names nothing (`run_line_dropped_by_a_message_hook_names_no_commit`).
- External-state claims: issues #112 and #113 were not queried in this run. The plan states that both already carry Attribution, Priority and Estimate (unverified here). Nothing was pushed.
- No drift found.

## Superseded 12-22 checks

12-23 supersedes the following 12-22 checks, and a re-verifier checks this plan's artifacts in their place:
- truth 1, the per-run reflog action and its exact subject;
- truth 4's no-usable-log clause and its fail-safe list;
- truth 5's clause about real hooks inheriting the value;
- truth 6, head_log's doc and its branch-log test, and commit_only taking the action;
- truth 7's description of the reflog value and its D-33 consequences (its WR-13 sentence stays);
- the artifacts that contain the variable name, `current branch's reflog`, `fn reflog_action()`, `made_by_this_run(repo, git, holder, action` and `wsx init <id>: chore(wsx): add workspace manifest`;
- key links 1 and 3, and key link 2's pattern;
- mutation controls (a), (d) and (e);
- threats T-12-67 to T-12-73;
- the removed tests: `made_by_this_run_needs_this_runs_action`, `holder_commit_is_logged_with_this_runs_action`, `holder_commit_without_a_reflog_names_no_commit`, `commit_only_logs_the_given_reflog_action`, `head_log_reads_the_branch_log_without_a_head_log`, `head_log_lists_the_worktree_head_moves_newest_first` and `head_log_is_empty_without_a_reflog`.

## For the next review

- D-34 removes the code or tests behind info findings IN-24, IN-26 and IN-27, which stay `open` in the ledger, as the operator instructed (no gap plans for info findings).
- IN-23 (run id collision) stays open; T-12-79 accepts the risk.
- The two backstop truths (12-08, 12-15) stay manual-only. Nothing here automates them.

## Known Stubs

None.

## Self-Check: PASSED

- Every file listed in key-files exists.
- All seven commits are ancestors of HEAD: 1f48dbe, 6a59bd3, 3c86d24, 5dba42e, a1da937, 9551b61 and 8da26aa.
- `git rev-list --count d24122e..HEAD` = 7.
