---
phase: 12-workspace-initialization
plan: "21"
subsystem: init
tags: [rust, git, reflog, init, json-schema, refusal]

requires:
  - phase: 12-workspace-initialization
    provides: "12-20's settle_holder_commit (workspace ref judged before the holder HEAD), HolderSwitched.committed, is_init_commit and is_changed_init_commit"
provides:
  - "Repo::head_log: a worktree's HEAD reflog as (new id, subject) pairs, newest first"
  - "made_by_this_run: the reflog evidence gate at all three holder-path naming sites"
  - "Refusal::WorkspaceMoved.committed and the no-commit messages worded by what init read"
  - "init.v1 refusal.committed (boolean for holder_switched and workspace_moved, null otherwise), re-pinned"
affects: [12-verification, devflow, init.v1 consumers, phase-close]

actuals:
  tokens: 23335
  tasks: 3
  commits: 9
plan_head_before: 2d23466c10e5bad1d68b1d2663c0c2548a6d249a
plan_head_after: 6fcd35171df57e9e488649c9c6b93fc7ec95ca6a

tech-stack:
  added: []
  patterns:
    - "Provenance before shape: a holder-path commit is init's only when the HEAD reflog has a newer entry with its id and init's commit subject"
    - "Read evidence before writing: the reflog count is the first statement of apply_in_holder"

key-files:
  created: []
  modified:
    - src/git/commit.rs
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - tests/harness/init.rs
    - tests/harness/contract.rs
    - docs/init.md
    - docs/json/init.v1.schema.json
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md

key-decisions:
  - "[auto] No GIT_REFLOG_ACTION pin on the commit --only child: a caller's GIT_REFLOG_ACTION or a commit-msg/prepare-commit-msg hook that changes the subject makes init name no holder-path commit (fail-safe, T-12-62)"
  - "[auto] refusal.committed is a required init.v1 member, edited in place and re-pinned (additive; init.v1 unshipped). This is the phase's fifth in-place init.v1 edit, for the operator's pending phase-close confirmation"
  - "[auto] docs/init.md adopts IN-13's precedence sentence; the ledger marks IN-13 fixed by the docs commit 49a3938"
  - "[auto] workspace_moved carries committed too, because step 1's gate can now give a null commit after git's commit"
  - "[auto] committed is null, not false, for every other kind, where the flag has no meaning"
  - "[auto] Step 1's Verified arm needs no reflog evidence: applied advises no revert, and requiring the reflog would refuse a correct apply without one (T-12-66)"
  - "[auto] WR-11 item 1's lost naming restored: is_changed_init_commit drops the parent-is-the-tip conjunct, since provenance now identifies the commit"

patterns-established:
  - "Mutation controls per conjunct and per call site, each recorded with the test that caught it"

requirements-completed: [INIT-03]

coverage:
  - id: D1
    description: "A holder-path commit is named in holder_switched, workspace_moved or hook_changed_commit only when this run's HEAD reflog shows it (WR-10)"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::reset_then_switch_to_a_copied_manifest_names_no_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::reset_onto_a_copied_commit_names_no_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::holder_commit_without_a_reflog_names_no_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::made_by_this_run_needs_the_count_read_before"
        status: pass
      - kind: e2e
        ref: "tests/harness/init.rs#init::post_commit_reset_to_a_copied_manifest_names_no_commit"
        status: pass
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::head_log_lists_the_worktree_head_moves_newest_first"
        status: pass
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::head_log_is_empty_without_a_reflog"
        status: pass
    human_judgment: false
  - id: D2
    description: "No-commit verdicts state only what init read, and init's rewritten commit on another writer's commit is named again (WR-11)"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::reset_onto_develop_after_the_commit_claims_no_location"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::pre_commit_switch_claims_nothing_about_the_branch_tip"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::reset_after_the_commit_claims_no_switch"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::move_and_rewriting_hook_names_init_commit"
        status: pass
    human_judgment: false
  - id: D3
    description: "init.v1 refusal.committed, required, typed per kind and re-pinned (WR-12)"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/report.rs#init::report::tests::committed_is_a_boolean_only_where_git_may_have_committed"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::init_schema_rejects_malformed_outcomes"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::schema_files_match_their_pins"
        status: pass
    human_judgment: false
  - id: D4
    description: "docs/init.md documents the reflog evidence, its fallbacks, IN-13's precedence, the new messages and refusal.committed"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::init_doc_names_every_refusal_kind"
        status: pass
      - kind: other
        ref: "acceptance greps and a script that folds the Rust literals and finds each in docs/init.md (5 of 5 found)"
        status: pass
    human_judgment: true
    rationale: "Whether the prose reads clearly to a user is judgment; the greps and literal match only prove the quoted strings and required phrases."
  - id: D5
    description: "The in-place init.v1 edit (fifth of the phase) awaits the operator's phase-close confirmation"
    verification: []
    human_judgment: true
    rationale: "Operator decision already pending from 12-13; docs/json/README.md's never-changes rule is the open question."

duration: 55min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 21: Reflog-evidenced holder commit naming Summary

**A holder-path refusal now names a commit only when the holder's HEAD reflog has an entry newer than the count read before the commit, with that commit's id and init's subject. The no-commit messages say only what init read, and init.v1 publishes `refusal.committed` so a consumer can tell a stranded commit from no commit.**

## Performance

- **Duration:** 55 min
- **Started:** 2026-12-20T16:20:46Z
- **Completed:** 2026-12-20T17:15:35Z
- **Tasks:** 3 of 3
- **Files modified:** 9

## Accomplishments

- `Repo::head_log` (one `git log -g ... --end-of-options HEAD --` child) and `made_by_this_run`. The reflog count is read as the first statement of `apply_in_holder`, and the evidence gates all three naming sites in `settle_holder_commit`: step 1's Moved target, `is_init_commit` and `is_changed_init_commit`. A copied manifest commit is no longer named or advised for revert or reset (WR-10, #107).
- Without a HEAD reflog, init names no holder-path commit and keeps each kind, including D-28's `workspace_moved`, which now carries `committed: true`.
- The no-commit messages and advice for `hook_changed_commit`, `holder_switched` and `workspace_moved` claim no switch, return, commit on top or history location. init's rewritten commit on another writer's commit is named again (WR-11, #108).
- init.v1 `refusal.committed` is a boolean for `holder_switched` and `workspace_moved` and null otherwise. It is required, its type is tied to the kind by an if/then/else, and the schema is re-pinned to blob `2a9d8d8`. A black-box `refused_holder_switched` contract case covers it (WR-12, #109).
- docs/init.md carries the reflog paragraph, IN-13's precedence, the three rows and `refusal.committed`. The ledger records WR-10, WR-11, WR-12 and IN-13 as fixed, with open at 22.

## Task Commits

1. **Task 1: WR-10 reflog evidence gate** (tracer): `fca91ff` (test, RED), `3a0f02c` (fix, `Fixes #107`)
2. **Task 2: WR-11 no-commit wording and restored naming:** `450ba36` (test, RED), `e99c3ea` (fix, `Fixes #108`), `49a3938` (docs)
3. **Task 3: WR-12 refusal.committed:** `38f2f4f` (test, RED), `b88bc4d` (fix, `Fixes #109`), `427aa8d` (docs), `6fcd351` (docs, ledger only)

**Plan metadata:** this SUMMARY's commit (docs).

## Issues filed

- #107 (WR-10), label `bug`, High, 2 to 4 hours. Attribution names b1e5744, cb5d8d6, b5d0d50 and 6701a4d.
- #108 (WR-11), label `bug`, Medium, 1 to 3 hours. Attribution names b1e5744 and cb5d8d6.
- #109 (WR-12), label `bug`, Medium, 1 to 2 hours. Attribution names b1e5744.

Each body has `## Problem`, `## Fix`, `## Attribution`, `## Priority` and `## Estimate`, checked with `gh issue view`.

## RED evidence (TDD)

Records are under `.gsd/tdd-evidence/12-21/`, which git ignores. Each was classified from nextest's JUnit report and gives `RED_EVIDENCE_OK` (`target_test_failed`, exit 100).

- **t1a `reset_then_switch_to_a_copied_manifest_names_no_commit`:** `refusal.commit()` was `Some(f1e9c41)`, the copy O, against `None`. Valid: `is_init_commit` accepted O by shape. This is WR-10 itself.
- **t1b `reset_onto_a_copied_commit_names_no_commit`:** `Some(f1e9c41)` in `workspace_moved`. Valid: step 1 named the Moved target by shape.
- **t1c `holder_commit_without_a_reflog_names_no_commit`:** `Some(210350c)`, develop's new tip, with no reflog. Valid.
- **t1d `init::post_commit_reset_to_a_copied_manifest_names_no_commit`:** the binary's `refusal.commit` was O `4b53238`. Valid: this is the review's repro end to end.
- **t2a `reset_onto_develop_after_the_commit_claims_no_location`:** the message claimed a commit on top and the branch history. Valid: WR-11 item 1.
- **t2b `pre_commit_switch_claims_nothing_about_the_branch_tip`:** the message said "refs/heads/side does not end in it". Valid: WR-11 item 2.
- **t2c `reset_after_the_commit_claims_no_switch`:** the message said "left ... and came back". Valid: WR-11 item 3.
- **t2d `move_and_rewriting_hook_names_init_commit`:** `refusal.commit()` was `None` against N `75b2bfa`. Valid: the parent-is-the-tip conjunct lost init's naming.
- **t3a `contract::init_schema_rejects_malformed_outcomes`:** the sample with `committed` failed `additionalProperties`. Valid.
- **t3b `contract::every_command_output_matches_its_schema`:** `refusal.get("committed")` was `None` in the `commit_failed` case. Valid: refusal_json drops the member. This failed first on the present-and-null assertion, not on `refused_holder_switched`'s, which comes later in the same test and was not reached at RED.

Each loop stops at its first failing variant. For observation only (not gate evidence), a temporary reorder after the RED commit also showed the other key variants failing at HEAD on the same commit assertion: A's in-holder copy, B's Changed copy made in the holder, C's move variant and the harness's run 2. B's in-holder Moved copy and made-elsewhere Changed copy were not separately observed at RED. Mutation control (e) covers the made-elsewhere Changed copy.

## Mutation controls

Each control was applied alone on the committed fix and restored with `git restore`. `git status --porcelain -- src tests` printed nothing afterwards.

| Control | Change | Caught by |
|---|---|---|
| (a) | made_by_this_run without the subject comparison | all three: A and B at the made-elsewhere copy, harness run 1 |
| (b) | whole log instead of the newest `len - logged` entries | all three, at the in-holder copies (made-elsewhere runs passed, as predicted) |
| (c) | made_by_this_run without the id comparison | all three |
| (d) | step 1 names the Moved target without the gate | B (Moved copy) and harness run 2; A passed, as predicted |
| (e) | is_changed_init_commit without the gate | B at the Changed copy made elsewhere; A and the harness test passed, as predicted |
| (f) | committed_json gives `true` for every HolderSwitched | `committed_is_a_boolean_only_where_git_may_have_committed` (before-commit case, report.rs:827) |
| (g) | committed_json gives `null` for WorkspaceMoved | same test (WorkspaceMoved false case, report.rs:829) |
| extra | HEAD_LOG_ARGS without the trailing `--` | `head_log_lists_the_worktree_head_moves_newest_first`: git exited 128, "ambiguous argument 'HEAD'" |

## Files Created/Modified

- `src/git/commit.rs`: `HEAD_LOG_ARGS`, `Repo::head_log` and two support tests.
- `src/init/apply.rs`: the reflog count first in `apply_in_holder`, `made_by_this_run`, the three gated naming sites, `is_changed_init_commit` without the tip parent, and eight unit tests with the `copy_on` and `install_pre_commit` helpers.
- `src/init/mod.rs`: `WorkspaceMoved.committed`, its no-commit message, the reworded `hook_changed_commit` and `holder_switched` no-commit messages, and the variant docs.
- `src/init/report.rs`: FIND_IN_HISTORY reworded, `unnamed_commit_advice`, the holder remover, `committed_json`, the `refusal.committed` member and the unit test.
- `tests/harness/init.rs`: `post_commit_reset_to_a_copied_manifest_names_no_commit`.
- `tests/harness/contract.rs`: the `refused_holder_switched` case, the present-and-null assertions, the `switched` and `moved` samples, four mutations, the re-pinned init row and the init_cases doc.
- `docs/json/init.v1.schema.json`: the required `committed` property with if/then/else on `kind`.
- `docs/init.md`: the holder-window paragraphs, the three rows, the Refusals intro.
- `12-REVIEW-DISPOSITION.md`: WR-10, WR-11, WR-12 and IN-13 fixed, open 22.

## Decisions Made

The plan's seven `[auto]` decisions were applied as written (key-decisions above). STATE.md is orchestrator-owned in this run, so `state add-decision` was not run. The orchestrator should record them.

## Superseded 12-20 checks (truth 8)

A re-verifier checks the 12-21 artifacts in place of these:

- 12-20 truth 1's gate description: `workspace_moved` naming every Moved commit, and `is_changed_init_commit` requiring the revalidated tip as parent.
- 12-20 truths 4 and 6, where they name init's commit: that now also needs the reflog evidence, and 12-21 truth 3 gives the no-reflog verdicts.
- 12-20 truth 7's clause that init.v1's shape and SCHEMA_PINS stay unchanged.
- The 12-20 docs artifact `contains: "does not end in it"`.
- 12-20 Task 2's gate that `committed: bool` occurs once in src/init/mod.rs. It occurs twice now.
- 12-20 Task 3's greps for `does not end in it` and `moved on after init's commit`.

## Deviations from Plan

None. The plan was executed as written. Notes:

- **Acceptance grep discrepancy (not a code change):** `grep -v '^\s*//' src/init/apply.rs | grep -c 'fn made_by_this_run'` gives 2, not the planned 1. The plan's own support test is named `made_by_this_run_needs_the_count_read_before`, and the substring matches it. The definition `fn made_by_this_run(` occurs once.
- **Harness setup order:** the copy O is committed before the post-commit hook is installed. Otherwise the hook would fire on the setup commit.
- **Formatting:** scripted edits bypassed the editor's formatter, so `cargo fmt` was run before each gate. The first Task 1 gate run failed on fmt alone.

**Total deviations:** 0 auto-fixed. **Impact:** none.

## Issues Encountered

- The full gate took 275 to 741 s, so later runs went to the background with a bounded wait.

## TDD Gate Compliance

Each task has a `test(12-21)` RED commit, and a `fix(12-21)` commit follows it in ancestry: fca91ff to 3a0f02c, 450ba36 to e99c3ea, 38f2f4f to b88bc4d. No violation.

## Verification

- Task 1 verify (19 named tests, one per command): all exit 0. The tracer gate re-check was auto mode on the identical tree, where the full gate passed.
- Task 2 verify (12 named tests): all exit 0. Task 3 verify (8 named tests): all exit 0.
- `scripts/check.sh all` at HEAD 6fcd351 (the last task commit): **exit 0**, 1953 tests run, 1953 passed, 27 skipped.
- All acceptance greps pass, except the `fn made_by_this_run` count noted above. The schema preservation gate (jq diff against c6424be) exits 0.

## User Setup Required

None.

## Next Phase Readiness

- The WR-10 gap that blocked INIT-03 is closed in code, tests and docs. Ready for re-verification of phase 12.
- For the operator at phase close: this plan made the phase's fifth in-place init.v1 edit (the pending confirmation from 12-13).

## Self-Check: PASSED

- Files: all nine modified files exist. No file was created besides this SUMMARY.
- Commits: fca91ff, 3a0f02c, 450ba36, e99c3ea, 49a3938, 38f2f4f, b88bc4d, 427aa8d and 6fcd351 are ancestors of HEAD (`git rev-list` from plan_head_before counts 9).

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*
