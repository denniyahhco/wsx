---
phase: 12-workspace-initialization
plan: "22"
subsystem: init
tags: [rust, git, reflog, init, GIT_REFLOG_ACTION, refusal, gap-closure]

requires:
  - phase: 12-workspace-initialization
    provides: "12-21's Repo::head_log, made_by_this_run and its three naming sites in settle_holder_commit, and Refusal.committed"
provides:
  - "Repo::commit_only with a reflog_action parameter, set as GIT_REFLOG_ACTION on its one child only"
  - "reflog_action(): this run's value, wsx init <pid hex>-<nanos hex>"
  - "made_by_this_run keyed on the action: exact id and subject over the whole log, read only after the commit; the count read is gone"
  - "Repo::head_log's doc states git's fallback to the current branch's reflog"
  - "docs/init.md for D-33 and WR-13; ledger rows for CR-05, WR-13 and IN-17"
affects: [12-verification, devflow, phase-close]

actuals:
  tokens: 13149
  tasks: 2
  commits: 5
plan_head_before: d0ad4eb5bb596aaa93c30c1881a193c4ecbd4f20
plan_head_after: f0a714cded458fbd433988fd5d1169dfd0e38c6b

tech-stack:
  added: []
  patterns:
    - "Provenance by a per-run value, not by position: an entry counts only when it carries this run's exact reflog subject, so it does not matter which log git reads as HEAD's"
    - "Evidence is read only after the write it proves; nothing is read before the commit"

key-files:
  created: []
  modified:
    - src/git/commit.rs
    - src/init/apply.rs
    - tests/harness/init.rs
    - docs/init.md
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md

key-decisions:
  - "[auto] WR-13: reword the docs precedence sentence to name a commit of init's moved shape and leave step 1 unchanged; the fall-through would add behavior that needs its own tests (planner, confirmed by the orchestrator)"
  - "[auto] Under logs off with no HEAD log file and branch logs kept, init names its own commit through the branch log git reads in HEAD's place: a consequence of D-33, not a new choice"
  - "[auto] 12-21's count support test is replaced by made_by_this_run_needs_this_runs_action, because the count it tested no longer exists"
  - "[auto] commit_only gains a parameter instead of a sibling function: one production caller, so no second commit path to keep in sync"
  - "[auto] The docs fallback list adds an expired or deleted entry beside a failed reflog read, closing IN-17's docs half"
  - "[auto] The ledger marks WR-13 fixed through the reviewer's docs alternative, and IN-17 fixed by the CR-05 fix commit"
  - "[auto] WR-13 gets its own issue (#111) because it is a documentation defect; CR-05 keeps #110; IN-17 needs none"
  - "[auto] The variable name is one constant, REFLOG_ACTION_VAR, in src/git/commit.rs: the plan's gate allows one non-comment occurrence of the literal and its support test reads the same name (executor)"
  - "[auto] Two support tests assert their own preconditions (the whole fallback list; the reset entry's subject and that M is not N), so a negative assertion cannot pass vacuously (executor)"
  - "[auto] The SUMMARY is committed alone before the STATE and ROADMAP update, in the orchestrator's required order (executor)"

patterns-established:
  - "A probe of an accepted consequence before documenting it: D-33's cherry-pick consequence was observed in a scratch repository with git 2.56.1"

requirements-completed: [INIT-03]

coverage:
  - id: D1
    description: "A holder-path commit is named only when an entry with this run's exact reflog subject names it, whichever log git reads as HEAD's (CR-05, D-33)"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::branch_log_read_as_head_log_names_no_commit"
        status: pass
      - kind: e2e
        ref: "tests/harness/init.rs#init::linked_holder_without_reflogs_names_no_copied_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::made_by_this_run_needs_this_runs_action"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::reset_then_switch_to_a_copied_manifest_names_no_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::reset_onto_a_copied_commit_names_no_commit"
        status: pass
      - kind: e2e
        ref: "tests/harness/init.rs#init::post_commit_reset_to_a_copied_manifest_names_no_commit"
        status: pass
    human_judgment: false
  - id: D2
    description: "commit_only logs init's commit under the given action on that one child, and head_log's fallback to the branch log is pinned"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::commit_only_logs_the_given_reflog_action"
        status: pass
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::head_log_reads_the_branch_log_without_a_head_log"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_commit_is_logged_with_this_runs_action"
        status: pass
    human_judgment: false
  - id: D3
    description: "Every D-28, D-32, 12-20 and 12-21 positive naming stays, also with no HEAD reflog and the branch logs kept; with no usable log nothing is named and each kind is kept"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_without_a_head_reflog_names_this_runs_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_commit_without_a_reflog_names_no_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_switch_inside_the_window_names_the_branch_committed_to"
        status: pass
      - kind: e2e
        ref: "tests/harness/init.rs#init::post_commit_switch_still_applies"
        status: pass
      - kind: e2e
        ref: "tests/harness/init.rs#init::rewriting_hook_blocks_the_config_write"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
    human_judgment: false
  - id: D4
    description: "docs/init.md describes the per-run value, the exact subject, git's fallback, the fallback list, D-33's accepted consequences and WR-13's moved-shape sentence"
    requirement: INIT-03
    verification:
      - kind: other
        ref: "the plan's 16 docs/init.md grep gates (4 negative, 6 positive, 6 preservation)"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::init_doc_names_every_refusal_kind"
        status: pass
    human_judgment: true
    rationale: "The gates prove that phrases are present or absent, not that the prose is accurate. Three documented fail-safe cases (a failed reflog read, an expired or deleted entry, a subject-changing hook) follow from reading made_by_this_run and have no test of their own in this plan."
  - id: D5
    description: "The review ledger records CR-05, WR-13 and IN-17 as fixed, open 29 of 42"
    verification:
      - kind: other
        ref: "the plan's 4 ledger grep gates; open rows counted in the table and the frontmatter: 29 each of 42"
        status: pass
    human_judgment: false

duration: 54min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 22: Per-run reflog action for the holder commit Summary

**init's one `git commit --only` child now runs with `GIT_REFLOG_ACTION` set to a per-run value, and a holder-path commit is named only through an exact `<value>: chore(wsx): add workspace manifest` entry, so a copy in the branch log git reads as HEAD's is never named (CR-05, #110, D-33).**

## Performance

- **Duration:** 54 min, of which about 32 min were three full-gate runs
- **Started:** 2026-12-20T21:40:18Z
- **Completed:** 2026-12-20T22:34:21Z
- **Tasks:** 2 of 2
- **Files modified:** 5

## Accomplishments

- CR-05 is closed by D-33's mechanism, exactly as locked. `Repo::commit_only` takes a reflog action and sets it on its one child. `reflog_action()` builds `wsx init <pid hex>-<nanos hex>` once per run. `made_by_this_run` reads the log only after the commit and needs the commit's id with exactly `<value>: <init's subject>`. The count read, its window and `Option<usize>` are gone.
- D-33's required test `branch_log_read_as_head_log_names_no_commit` and the linked-worktree binary test `linked_holder_without_reflogs_names_no_copied_commit` fail on c10131c's code and pass with the fix.
- 12-21 truth 3's literal precondition is tested: with logs off, no HEAD log file and the branch logs kept, init's own commit is named through the branch log after a D-32 switch and after a D-28 move.
- `Repo::head_log`'s doc states git's fallback. docs/init.md describes the per-run value, the exact subject, the fallback list and the consequences D-33 accepts, and its precedence sentence names a commit of init's moved shape (WR-13).
- The ledger records CR-05, WR-13 and IN-17 as fixed, open 29 of 42. init.v1, its SCHEMA_PINS row, tests/harness/contract.rs, Cargo.toml and Cargo.lock are unchanged from c10131c.

## Task Commits

1. **Task 1 (tracer): prove the holder commit by a per-run reflog action**
   - `c4bc051` test(12-22): add failing tests for a branch log read as HEAD's (RED)
   - `c5d6589` fix(12-22): prove init's holder commit by a per-run reflog action (GREEN, `Fixes #110`)
2. **Task 2: pin the literal precondition, docs, ledger**
   - `1ec2f0f` test(12-22): pin naming through the branch log without a HEAD log
   - `9a675f5` docs(12-22): document the per-run reflog action and its fallbacks (`Fixes #111`, `Refs #110`)
   - `f0a714c` docs(12-22): record CR-05, WR-13 and IN-17 as fixed (the ledger alone)

The plan's metadata follows in two commits: this SUMMARY, then STATE.md and ROADMAP.md.

## Issues filed

- **#111** `docs/init.md says init reads HEAD again where step 1 decides on shape` (WR-13), label `bug`, with `## Problem`, `## Fix`, `## Attribution` (49a3938 and 3a0f02c, both checked with `git log` before filing), `## Priority` (Low) and `## Estimate` (15 to 45 minutes). `gh issue view 111` shows the label and all five sections.
- CR-05 uses the existing **#110**, which already carries its attribution. No issue was filed for it or for IN-17.

## RED evidence (TDD)

Records are under `.gsd/tdd-evidence/12-22/`, which git ignores. Each was classified from nextest's JUnit report and gives `RED_EVIDENCE_OK` (`target_test_failed`, exit 100). Both ran on the tree before the fix, whose non-test code is c10131c's.

| Record | Test | Failed at | Observed |
|--------|------|-----------|----------|
| t1a-red | `init::apply::tests::branch_log_read_as_head_log_names_no_commit` | src/init/apply.rs:1971, the `refusal.commit()` assertion | `Some(c8bb174…)`, the copy O on `other`, against `None` |
| t1b-red | `init::linked_holder_without_reflogs_names_no_copied_commit` | tests/harness/init.rs:3394, the `refusal.commit` assertion, run 1 (lab `linked_no_reflogs_1`) | `"3915c4be…"`, the linked worktree's HEAD on `refs/heads/other`, against null |

Semantic assessment: both are valid RED. In each the kind assertion (`holder_switched`) passed first and the test then failed on the planned commit assertion. The control apply of t1a and run 0 (no hook) of t1b passed, and t1b's three `git reflog exists` preconditions held. There was no build, fixture or setup fault.

Failing-control proof for the RED commit, against c10131c:

- `git diff --numstat c10131c c4bc051 -- src tests` printed `82 0 src/init/apply.rs` and `113 0 tests/harness/init.rs`: no line deleted, no other file.
- `git diff -U0 c10131c c4bc051 -- src/init/apply.rs` has one hunk, `@@ -1915,0 +1916,82 @@ mod tests {`, and `mod tests {` is at line 934, so the hunk is inside the tests module.

Task 2's test is a positive control of Task 1's behavior, not RED evidence, as the plan says. Its failing control is mutation (d), below.

## Mutation controls

Each was applied alone on the committed fix, the named tests were run one per command, and the file was restored by name. Afterwards `git status --porcelain -- src tests` printed nothing. Every control made every test the plan names fail, so no assertion had to be added.

| Control | Change | Test that failed | Where |
|---------|--------|------------------|-------|
| (a) first form | accept a subject that starts with the action | `made_by_this_run_needs_this_runs_action` | apply.rs:2237, the `wsx init test` assertion (a prefix of the value) |
| | | `init::post_commit_reset_to_a_copied_manifest_names_no_commit` | init.rs:3277 in run 0 (`holder_switched`): the hook's switch entry, exactly the value, names O |
| (a) second form | accept the action followed by `: ` | `made_by_this_run_needs_this_runs_action` | apply.rs:2238, the reset entry naming T |
| | | `init::post_commit_reset_to_a_copied_manifest_names_no_commit` | init.rs:3277 in run 1 (`workspace_moved`); run 0 passed: the reset entry `<value>: updating HEAD` names O |
| (b) | drop the id comparison | `made_by_this_run_needs_this_runs_action` | apply.rs:2238, T accepted |
| | | `reset_then_switch_to_a_copied_manifest_names_no_commit` | apply.rs:1922, variant "copy made in the holder: false", O named |
| (c) | drop the subject comparison | `made_by_this_run_needs_this_runs_action` | apply.rs:2236, another run's value accepted |
| | | `reset_then_switch_to_a_copied_manifest_names_no_commit` | apply.rs:1922, variant "copy made in the holder: false", O named through its checkout entry |
| (d) | `commit_only` sets no pair | `commit_only_logs_the_given_reflog_action` | commit.rs:728, the subject is `commit: chore(wsx): add workspace manifest` |
| | | `holder_commit_is_logged_with_this_runs_action` | apply.rs:2279, "not init's action: commit" |
| | | `move_inside_the_holder_window_is_caught_after_the_commit` | apply.rs:1325, the branch tip is not named |
| | | `holder_switch_inside_the_window_names_the_branch_committed_to` | apply.rs:1456, the commit on develop is not named |
| (e) | expect git's default `commit` subject (the revert check) | `branch_log_read_as_head_log_names_no_commit` | apply.rs:1995, O named: CR-05 returns |
| | | `init::linked_holder_without_reflogs_names_no_copied_commit` | init.rs:3394, the copy named in run 1 |
| | | `reset_then_switch_to_a_copied_manifest_names_no_commit` | apply.rs:1922, variant "copy made in the holder: true", O named through the in-holder copy's older entry |
| (d), Task 2, as committed | `commit_only` sets no pair | `holder_without_a_head_reflog_names_this_runs_commit` | apply.rs:2285, "switch: develop's new tip is named through the branch log": `None` |
| (d), Task 2, variants swapped in the working tree only | the same | the same | apply.rs:2285, "move: the workspace tip is named through the branch log": `None` |

## Files Created/Modified

- `src/git/commit.rs` - `commit_only` takes `reflog_action` and sets `GIT_REFLOG_ACTION` on its one child; `REFLOG_ACTION_VAR`; `head_log`'s doc states git's fallback; two support tests; the two existing `commit_only` tests pass an action.
- `src/init/apply.rs` - `reflog_action()`; `apply_in_holder` builds the action first and reads no reflog before the commit; `made_by_this_run`, `settle_holder_commit`, `is_init_commit` and `is_changed_init_commit` take `action: &str`; doc comments rewritten; four new tests, one replaced.
- `tests/harness/init.rs` - `linked_holder_without_reflogs_names_no_copied_commit`, with its no-hook control.
- `docs/init.md` - the switch paragraph without the entry count and with WR-13's sentence; the evidence paragraph; a fallback paragraph; a consequences paragraph.
- `.planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md` - CR-05, WR-13 and IN-17 fixed; open 29.

## Decisions Made

The seven planner decisions and three executor choices are in `key-decisions` above, each tagged `[auto]` with its reason. None reverses or reinterprets a locked decision. D-33 was implemented as written, and the rejected `git reflog exists HEAD` check was not used.

## Superseded 12-21 checks (truth 9)

A re-verifier checks the 12-22 artifacts in place of these:

- Truth 1's mechanism clause (entries newer than the count read before the commit, subject `commit: chore(wsx): add workspace manifest`).
- Truth 3, restated as 12-22 truth 4.
- Truth 7's fallback list where it names a caller's `GIT_REFLOG_ACTION`; its no-HEAD-reflog fallback, narrowed by 12-22 truths 4 and 7; and its IN-13 precedence clause, replaced by "a commit of init's moved shape".
- The commit.rs artifact's provides text that head_log returns the holder's HEAD reflog, and the apply.rs artifact's provides text about the count read first; each `contains` still holds.
- Key link 1's via text about reading head_log's length before holder_refusal; its pattern still matches.
- Task 1's gate that `head_log(` occurs at least twice in apply.rs: it now occurs once outside the tests.
- The behavior and verify entry for 12-21's count support test, and 12-21 SUMMARY coverage D1's reference to it: now `made_by_this_run_needs_this_runs_action`.
- Task 1's mutation control (b) of 12-21, since the whole log is now the design.
- T-12-62's caller-`GIT_REFLOG_ACTION` and no-HEAD-reflog triggers (now T-12-71), T-12-61 (narrowed to T-12-70) and T-12-59's mitigation text (now T-12-67 and T-12-68).
- 12-21's Artifacts section where it gives `logged: Option<usize>` in four signatures (now `action: &str`) and lists the count support test.
- The `[auto]` decision not to pin `GIT_REFLOG_ACTION`, replaced by D-33.

Every other 12-21 truth, artifact, key link, threat row and acceptance gate still holds, except the ledger gate `^open: 22$`, which the code review had already moved to 32 (now 29).

## Deviations from Plan

**1. [auto] The variable name is a constant, not an inline literal**
- **Found during:** Task 1, GREEN part 1
- **Issue:** Mechanism item 1 passes the pair with the literal inline. The plan's support test reads the same variable by name, twice, and the plan's own gate allows exactly one non-comment occurrence of the literal in src/git/commit.rs.
- **Resolution:** `const REFLOG_ACTION_VAR: &str = "GIT_REFLOG_ACTION";`, used by `commit_only` and by the test. The pair set on the child is the one the plan gives.
- **Verification:** the gate prints 1; mutation (d) fails four tests.
- **Committed in:** c5d6589

**2. [auto] Two docs commits close the plan, not one**
- The orchestrator's required order is SUMMARY, its commit, then STATE.md and ROADMAP.md. The SUMMARY is therefore committed alone, and `commits: 5` and `plan_head_after` are measured at the SUMMARY write.

**Total deviations:** 2, neither a bug fix nor a scope change.
**Impact on plan:** none on behavior. No stub, no skipped test and no unrun verify.

## Issues Encountered

- The operator's commit guard blocked a scratch-repository probe twice, because the probe's commit messages did not show the Co-Authored-By trailer where the guard reads it. The probe was rewritten with the trailer written in each message and then ran. The guard was not bypassed.
- The full gate took 784 s and 629 s on the host, above the plan's 275 to 741 s estimate in one run, so each ran in the background with bounded waits.

## TDD Gate Compliance

- RED `c4bc051` (`test(12-22)`) precedes GREEN `c5d6589` (`fix(12-22)`) by ancestry.
- Both RED records give `RED_EVIDENCE_OK`, and each failed on its planned assertion.
- No refactor commit was needed.
- Task 2 adds no behavior: one positive-control test, prose and ledger rows. It has no RED of its own, as the plan states.

## Verification

- Task 1 verify (27 named tests, one per command): exit 0 before the fix commit, and exit 0 again on the committed fix c5d6589 with a clean tree (the tracer gate, auto mode: 27 of 27 passed, then expansion).
- Task 2 verify (5 named tests, then the full gate): exit 0.
- `scripts/check.sh all` at f0a714c, the last commit that touches code or docs: **exit 0**, 1959 tests run, 1959 passed (3 slow), 27 skipped, 629 s. The same gate on the Task 1 fix before its commit: exit 0, 1958 passed, 27 skipped.
- `scripts/check-in-container.sh all` at f0a714c: **exit 0**, `Summary [ 524.060s] 1959 tests run: 1959 passed (3 slow), 27 skipped`. Container parity passed. Log: `.gsd/tdd-evidence/12-22/gate-container-all.log` (git-ignored, removed with the worktree).
- `scripts/check.sh deps`: exit 0 (advisories, bans, licenses and sources ok). `cargo machete`: exit 0, no unused dependency.
- All acceptance gates of both tasks print their expected values.
- D-33's cherry-pick consequence, observed in a scratch repository with git 2.56.1: a post-commit hook's `git cherry-pick` of init's commit, run under the inherited value, logged `wsx init abc-123: chore(wsx): add workspace manifest` naming the copy.

### Not verified

- Three fail-safe cases the docs list have no test of their own here: a failed reflog read, an entry expired or deleted before the read, and a commit-msg or prepare-commit-msg hook that changes the subject. Each follows from reading `made_by_this_run` (a read error is false; no exact match is false).
- The cherry-pick consequence was observed with git alone, not through the wsx binary.
- The verifier's own repro scripts (cr05, linked2, wr13) were not re-run; the two new tests encode cr05 and linked2.
- Nothing was pushed, so no CI result exists for these commits.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 12 has 22 of 22 plans with a SUMMARY. The next step is re-verification of 12-21 truths 1, 3 and 7 against the 12-22 artifacts listed above.
- Open in the ledger and out of this plan's scope: WR-14, WR-15, WR-16, IN-18 to IN-21, WR-07, WR-09 and the earlier rows, 29 in all.
- Step 1 of `settle_holder_commit` still settles a moved-shape commit without reading HEAD. That is under-naming, never misnaming, and docs/init.md now says so (#111).

## Self-Check: PASSED

Checked before this file was written: the five modified files exist, and c4bc051, c5d6589, 1ec2f0f, 9a675f5 and f0a714c are ancestors of HEAD.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*
