---
phase: 10-pr-cut-refusal-gates
plan: 06
subsystem: cut
tags: [rust, pr-cut, re-cut, ref-transaction, worktrees, bisect, harness, tdd]
requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-05)
    provides: "Gate B and the cut fixtures with shared src, so every replay these tests run publishes"
  - phase: 10-pr-cut-refusal-gates (plan 10-03)
    provides: "cut JSON v2: replaced_tip, existing, recorded_source, record_line, record_version, worktree and the unknown_record_version and pr_branch_checked_out kinds already in docs/json/cut.v2.schema.json"
provides:
  - "RefUpdate::Update { name, new, old } emitting `update NAME NEW OLD` under `option no-deref`"
  - "enum Existing { NoRecord, CommitsOnTop { recorded }, Rewritten { recorded }, OtherSource { source }, MalformedRecord { line }, AppearedDuringCut, ChangedDuringCut } with fn word"
  - "enum Publish { Create, Replace { old_tip, old_record } } chosen by the PR preflight; REPLACE_REASON"
  - "Refusal::PrBranchExists { existing, tip }, Refusal::UnknownRecordVersion { version }, Refusal::PrBranchCheckedOut { worktree }"
  - "fn pr_branch_holder, called in the preflight and after prepare_ref_transaction"
  - "Repo::bisecting_branch; sync::worktree_dir_exists is now pub(crate)"
  - "Scenario cut::recut_replaces_the_recorded_result (rust_only) and 17 new contract tests"
affects: [10-07, 10-12, pr-cut --force, docs/cut.md]
actuals:
  tokens: 15514
  tasks: 3
  commits: 7
plan_head_before: 37433f48b00e4a6b84ce502dbc054db433e79910
plan_head_after: a6fdcdba652d095b8ea50a43d5c190788210129f
tech-stack:
  added: []
  patterns:
    - "Existing-branch classification returns a Publish decision or a Refusal, before the fetch; the publish transaction is built from the decision (two creates, or two updates from the values read)"
    - "Holder checks run twice: before the fetch and after prepare, because ref locks do not stop a checkout elsewhere"
    - "Lost-reply recovery reads both exact refs; success only when both are direct refs at the new values, and nothing moved means the commit's own failure"
key-files:
  created: []
  modified:
    - src/git/transaction.rs
    - src/git/worktrees.rs
    - src/sync/mod.rs
    - src/cut/mod.rs
    - src/cut/record.rs
    - src/cut/report.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions:
  - "CommitsOnTop and Rewritten carry the recorded PR tip, so their messages name the recorded cut's tip; JSON refusal.commit stays the branch tip"
  - "A record ref that is symbolic, names a missing object, or names a non-blob is MalformedRecord with no line"
  - "A symbolic PR branch is never replaced: at its recorded tip it reads as rewritten (A-10-06-1)"
  - "A lost commit reply with both refs still at their old values (replace) or the branch absent (create) is the commit's own git failure, not a refusal"
  - "A failed prepare on a replace is changed_during_cut when either ref is no longer the direct ref at its read value"
  - "The holder check skips rebase and bisect reads for prunable entries and missing directories, and counts their branch alone"
patterns-established:
  - "Contract tests for existing-branch refusals share assert_existing_refusal: exit 1, kind, existing, commit = branch tip, fetched false, local refs unchanged, no cut worktree"
  - "Holder contract tests share hold_pr_branch and assert_checked_out"
requirements-completed: ["PRCUT-08"]
coverage:
  - id: D1
    description: "A cut whose PR branch is the exact recorded result of an earlier cut of this source replaces branch and record in one transaction from the recorded values, writes no backup, and names the old and new tips in the verdict and JSON (D-01)"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_run_twice_replaces_the_recorded_result"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::recut_replaces_the_recorded_result::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_repair_reports_success_despite_failed_cleanup"
        status: pass
      - kind: unit
        ref: "src/git/transaction.rs#git::transaction::tests::an_update_line_names_the_new_and_old_values"
        status: pass
      - kind: unit
        ref: "src/git/transaction.rs#git::transaction::tests::an_update_fails_prepare_when_the_ref_moved"
        status: pass
    human_judgment: false
  - id: D2
    description: "Every other existing PR branch refuses before the fetch as pr_branch_exists with its own message and JSON existing: no_record, commits_on_top, rewritten (a pruned recorded tip and a symbolic branch included), other_source, malformed_record naming the line"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_existing_pr_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_commits_added_on_top_of_the_recorded_pr_tip"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_rewritten_pr_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_reads_a_pruned_recorded_tip_as_rewritten"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_record_naming_another_source"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_malformed_record_naming_its_line"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_record_ref_that_names_no_blob"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_symbolic_pr_branch_at_its_recorded_tip"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::existing_pr_branch_with_extra_commits::rust"
        status: pass
    human_judgment: false
  - id: D3
    description: "A record whose version line wsx does not know refuses as unknown_record_version naming the version"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_unknown_record_version"
        status: pass
    human_judgment: false
  - id: D4
    description: "A PR branch checked out, being rebased or bisected in any worktree, or held by a prunable worktree refuses as pr_branch_checked_out naming the worktree, before the fetch and again after prepare (D-04)"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_pr_branch_checked_out_elsewhere"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_pr_branch_being_rebased"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_pr_branch_being_bisected"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_pr_branch_held_by_a_prunable_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_holder_that_appears_after_prepare"
        status: pass
      - kind: unit
        ref: "src/git/worktrees.rs#git::worktrees::tests::bisecting_branch_reads_bisect_start"
        status: pass
    human_judgment: false
  - id: D5
    description: "Upstream configuration refuses only a create; a re-cut after git push -u replaces the branch and leaves branch.<pr>.* alone (D-17)"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_replaces_a_recorded_pr_branch_that_has_upstream_config"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_repair_refuses_preexisting_upstream_config_without_editing_it"
        status: pass
    human_judgment: false
  - id: D6
    description: "A lost acknowledgment of a replace is success when both refs hold the new values, and changed_during_cut otherwise; the create recovery is unchanged"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_repair_recovers_a_lost_acknowledgment_of_a_replace"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_repair_refuses_a_replace_that_lost_its_acknowledgment_and_moved"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_repair_recovers_a_missing_publication_acknowledgment"
        status: pass
    human_judgment: false
duration: 38min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 06: Re-cut replace and existing-branch refusals Summary

**A cut whose PR branch is the exact recorded result of an earlier cut of the same source now replays again and replaces the branch and its record in one `update-ref` transaction, using the recorded values as the expected old values. It writes no backup and names both tips. Every other existing PR branch refuses before the fetch, with its own reason: `no_record`, `commits_on_top`, `rewritten`, `other_source`, `malformed_record` or `unknown_record_version`. A branch any worktree holds refuses as `pr_branch_checked_out`, both before the fetch and after the transaction is prepared. Upstream configuration now blocks only a create.**

## Performance

- **Duration:** 38 min
- **Started:** 2026-12-13T20:05:22Z
- **Completed:** 2026-12-13T20:43:42Z
- **Tasks:** 3 (all TDD; Task 1 a tracer)
- **Files modified:** 8

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- I ran the orchestrator's root-pin guard (`gsd-root-pin.sh`, exit 0 each time) before the first edit and before every commit. Every commit went through `git -C /var/home/denniyahh/Github/wsx/.worktrees/phase-10` with normal hooks, and gitleaks found no leaks.
- Precondition from 10-01 was met. 10-CONTEXT.md has "### Answered at the plan checkpoints": D-02, D-04, the malformed-record settlement and the re-cut-with-another-scope settlement are kept, with nothing overruled.

## Accomplishments

- **Replace (D-01):** the PR preflight returns `Publish::Replace { old_tip, old_record }` only when four things hold: the branch is a direct ref, its record parses, the record's `source` is this source, and the branch tip equals its `pr-tip`. The publish transaction is then `update refs/heads/<pr> NEW OLD_TIP` and `update refs/wsx/cut/<pr> NEW OLD_RECORD` under the new `REPLACE_REASON`. `report.replaced_tip` is the old tip. The verdict says `replaced` and adds `wsx cut: <pr> moved from OLD to NEW` with full ids. A re-cut with a different `--scope` is allowed, because scope is not part of the match (A-10-06-2, by construction).
- **Classification (D-02), in this order:**
  1. Holder.
  2. Absent branch: nested blocker, then create.
  3. No record: `no_record`.
  4. The record is symbolic, missing or not a blob: `malformed_record` with no line. An unknown version: `unknown_record_version`. A parse failure: `malformed_record` with its line.
  5. Another source: `other_source`.
  6. Exact match: replace.
  7. The recorded tip is absent: `rewritten`. It is an ancestor of the branch tip: `commits_on_top`. Otherwise: `rewritten`.
- **Messages:**
  - `PR branch P already exists and has no cut record`
  - `... has commits on top of the recorded cut T`
  - `... was rewritten since the recorded cut T`
  - `... was cut from S, not from THIS`
  - `the cut record of P is malformed at line N` (or `is not a cut record`)
  - `the cut record of P has version V, which this wsx does not read`
  - `... appeared while the cut ran`
  - `... changed while the cut ran`
  - `PR branch P is checked out in W`
- **JSON:** `refusal.existing` gets the snake_case name. `refusal.commit` is the branch tip. `recorded_source`, `record_line`, `record_version` and `worktree` are filled per cut.v2, and `docs/json/cut.v2.schema.json` is unchanged.
- **Holders (D-04):** `pr_branch_holder` takes the first entry in listing order that is either on the branch (a prunable entry included) or detached with `rebasing_branch` or `bisecting_branch` equal to the PR ref. Entries whose directory is gone count by their branch alone. It runs at the start of the preflight and again after `prepare_ref_transaction`, which aborts the transaction when a holder appeared.
- **D-17:** both `branch_has_merge_config` checks, before the fetch and after prepare, run only on `Publish::Create`.
- **Lost reply:** after a failed commit, both exact refs are read. Both direct refs at their new values means success. If nothing moved (a create with the branch absent, or a replace with both refs at their old values), the result is the git failure itself. Otherwise the cut refuses: `appeared_during_cut` on a create, `changed_during_cut` on a replace. A failed prepare on a replace whose refs no longer hold their read values is `changed_during_cut`.
- **record.rs:** the three `expect(dead_code, reason = "read by wsx cut --force in phase 10")` attributes are gone, and `record::parse` is called by the cut.

## Task Commits

1. **Task 1 (tracer): a re-cut replaces its own recorded result in one transaction**
   - RED `64bcfab` test(10-06): pin a re-cut replacing its recorded result
   - GREEN `02edd3b` feat(10-06): replace the recorded result of an earlier cut
2. **Task 2: each other existing PR branch and an unknown record version refuse with their own message**
   - RED `1a33748` test(10-06): pin each existing PR branch refusal
   - GREEN `b21a00b` feat(10-06): name why an existing PR branch refuses
3. **Task 3: holders refuse, upstream config refuses only on create, a lost replace acknowledgment is recovered**
   - RED `fe898da` test(10-06): pin holder, upstream and replace-recovery rules
   - GREEN `5dfdeeb` feat(10-06): refuse held PR branches and recover replaces
4. **Extra pin for assumption A-10-06-1:** `a6fdcdb` test(10-06): pin a symbolic PR branch at its recorded tip

**Plan metadata:** the docs(10-06) commit that carries this file.

## TDD Gate Compliance

| Task | RED | GREEN | REFACTOR |
|------|-----|-------|----------|
| 1 | `64bcfab` | `02edd3b` (descends from RED) | none needed |
| 2 | `1a33748` | `b21a00b` (descends from RED) | none needed |
| 3 | `fe898da` | `5dfdeeb` (descends from RED) | none needed |

**RED 1:** the target was `contract::cut_run_twice_replaces_the_recorded_result`. Evidence is in `target/gsd/10-06-red-evidence.json`, and the classifier verdict was **`RED_EVIDENCE_OK`**. Nextest exited 100. The exit assertion at contract.rs:563 failed with left `Some(1)`, right `Some(0)`, because Phase 9 refused with `PR branch feature/topic-pr already exists` and `fetched` false. Semantic assessment: the first cut published and the source commit was made, so the test failed on its planned behavior (no D-01 replace). It was not a compile, fixture, setup or timeout fault.

**Mutation 1, killed:** I classified an exact match as `NoRecord` by adding `&& false` to the replace condition. The RED test then exited **100** with left `Some(1)` (`target/gsd/10-06-mutation1.log`). I restored the file and checked it by sha256.

**Tracer feedback gate:** the run was interactive, `end-of-phase`, with automated-only verify. Both Task 1 verify commands were re-run on the committed tree and exited 0: "Tracer verified end-to-end — expanding".

**RED 2:** the target was `contract::cut_refuses_commits_added_on_top_of_the_recorded_pr_tip`. Evidence is in `target/gsd/10-06-red-evidence-2.json`, and the verdict was **`RED_EVIDENCE_OK`**. Nextest exited 100. The kind assertion passed (`pr_branch_exists` before the fetch), and the `existing` assertion at contract.rs:3356 failed with left `"no_record"`, right `"commits_on_top"`. Semantic assessment: this is the planned assertion, since Task 1 classified every non-exact branch as `no_record`. Five other refusal tests and both harness pins also failed at RED, and `cut_refuses_an_existing_pr_branch` passed. The scenario's subject passed at RED, which confirmed that its measured `new_commits` were right. Its control failed only on the stderr pin.

**Mutation 2 (planned), killed:** I removed the `objects_present` guard. `contract::cut_reads_a_pruned_recorded_tip_as_rewritten` then exited **100**: wsx exited 6 with `merge-base --is-ancestor eeee... exited 128: fatal: Not a valid commit name` (`target/gsd/10-06-mutation2.log`). I restored the file and checked it by sha256.

**Mutation 3 (control for the added non-blob pin), killed:** I propagated `read_blobs`'s `GitBadOutput`. `contract::cut_refuses_a_record_ref_that_names_no_blob` then exited **100** with wsx exiting 6 (`... is a commit, not a blob`, `target/gsd/10-06-mutation3.log`). I restored the file.

**RED 3:** the target was `contract::cut_refuses_a_pr_branch_checked_out_elsewhere`. Evidence is in `target/gsd/10-06-red-evidence-3.json`, and the verdict was **`RED_EVIDENCE_OK`**. Nextest exited 100. The exit assertion at contract.rs:563 failed with left `Some(0)`, right `Some(1)`: Task 2 replaced `feature/topic-pr` while `.worktrees/pr` had it checked out (`wsx cut: replaced feature/topic-pr from feature/topic: 1 replayed`). Semantic assessment: this is the planned failure, since D-04 has no holder check yet. The rebase, bisect, prunable, upstream and moved-replace tests also failed at RED. `cut_repair_recovers_a_lost_acknowledgment_of_a_replace` passed at RED, because the Task 1 recovery already read both refs, and the plan expects it only to stay green.

**Mutation 4 (planned), killed:** I removed the post-prepare `pr_branch_holder` call. `contract::cut_refuses_a_holder_that_appears_after_prepare` then exited **100**, and the cut replaced the branch while the late worktree held it (`target/gsd/10-06-mutation4.log`). I restored the file and checked it by sha256.

**Mutation 5 (control for the A-10-06-1 pin), killed:** I dropped `branch.symref.is_none()` from the replace condition. `contract::cut_refuses_a_symbolic_pr_branch_at_its_recorded_tip` then exited **100** with left `Some(0)` (`target/gsd/10-06-mutation5.log`). I restored the file.

## Verify Gates

- Task 1: `test "$(gsd_run check tdd-red-evidence target/gsd/10-06-red-evidence.json --raw --pick verdict)" = RED_EVIDENCE_OK` exited 0. The loop over the six named tests, one per command, exited 0.
- Task 2: the RED evidence check for `-2` exited 0, and the loop over the nine named tests exited 0.
- Task 3: the RED evidence check for `-3` exited 0, and the loop over the ten named tests exited 0.
- Acceptance checks:
  - `grep -c 'read by wsx cut --force in phase 10' src/cut/record.rs` printed `0`.
  - `cat src/cut/mod.rs src/cut/report.rs | grep -c 'appeared_during_cut:'` printed `0`.
  - `src/cut/mod.rs` calls `pr_branch_holder(repo, git, ...)` twice (`grep -c` = 2): in `preflight` and after `prepare_ref_transaction`.
  - `git diff --exit-code 37433f4 -- docs/json/cut.v2.schema.json bin/wsx tests/sandbox.sh tests/oracle Cargo.toml Cargo.lock` exited 0.
- Wide discovery runs, not gates: `scripts/check.sh test -E 'test(/cut/)'` gave 211/211 after Task 1 and 219/219 after Task 2.
- **Final gate:** `scripts/check.sh all > target/gsd/10-06-all.log` **exited 0**. The last line is `==> check.sh: all OK`, and nextest reported `1774 tests run: 1774 passed (2 slow), 28 skipped`. It ran on the tree committed as `a6fdcdb`, with no edit between the run and the commit. An earlier run on `5dfdeeb`'s tree also exited 0 with 1773 passed.
- No commit in this plan leaves a known-failing test except the three RED commits (`64bcfab`, `1a33748`, `fe898da`), each red by design until its GREEN.

## Files Created/Modified

- `src/git/transaction.rs`: `RefUpdate::Update` and its two unit tests. `abort` lost its `expect(dead_code)`, because the cut now calls it.
- `src/git/worktrees.rs`: `Repo::bisecting_branch` and `bisecting_branch_reads_bisect_start`.
- `src/sync/mod.rs`: `worktree_dir_exists` is now `pub(crate)` so the holder check shares sync's directory rule.
- `src/cut/mod.rs`: `Existing`, `Publish`, `REPLACE_REASON`, the three refusals, `preflight` (which replaced `preflight_branch`), `pr_branch_holder`, the create-only upstream checks, the Update transaction, the generalized lost-reply and failed-prepare recovery, and the order doc.
- `src/cut/record.rs`: the three phase-10 `dead_code` expectations are removed.
- `src/cut/report.rs`: the `replaced` verdict and its moved line, `existing_message`, the version and holder messages, and the JSON members.
- `tests/harness/contract.rs`: `cut_run_twice_replaces_the_recorded_result`, which replaces `cut_run_twice_refuses_the_second_time`, and 16 more tests. The helpers are `commit_on`, `hand_record`, `assert_existing_refusal`, `pr_worktree`, `hold_pr_branch` and `assert_checked_out`. `CUT_WITHOUT_ACK` can now move an `update` line. `cut_repair_reports_success_despite_failed_cleanup`'s second run is a replace.
- `tests/harness/cut.rs`: `recut_replaces_the_recorded_result` (rust_only) with `topic_with_recorded_pr_in` and its two fixture steps, plus the `no_record` pin of `existing_pr_branch_with_extra_commits`.

## Record fields given a field-level dead_code expectation

None. Task 1 step 3 expected `source_tip`, `base`, `scope` and `entries` to need one. I added it to them, and clippy failed with four `unfulfilled lint expectation` errors: `Record` derives `PartialEq`, whose impl reads every field, and rustc ignores only derived `Debug` and `Clone` in dead-code analysis. I removed the attributes, so no field carries one.

## Decisions Made

- **Recorded tip in the messages:** the plan's text says "has commits on top of the recorded cut TIP" and "was rewritten since the recorded cut TIP". TIP is the recorded `pr-tip`, which the plan's unit variants could not carry, so `CommitsOnTop` and `Rewritten` gained `recorded: ObjectId`. JSON `refusal.commit` stays the branch tip, as the plan states. 10-07's patterns over these variants need `{ .. }`.
- **Nothing moved after a lost reply is a git failure:** this keeps the create path's existing rule (an absent branch returns the git error) and mirrors it for a replace whose refs both hold their old values.
- **The pin's tip id is deterministic:** the control's stderr is pinned as a whole LF-terminated line, `...recorded cut c1f2559a726eeb312e70fcdbc79c3264739debb1\n`. The id is the fixture's tick-dated cherry-pick, and two consecutive runs passed, which is the shape 10-07 expects to extend.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The late-holder test switches an existing worktree instead of running `git worktree add`**
- **Found during:** Task 3 GREEN
- **Issue:** the plan's hook runs `git worktree add` of the PR branch on `prepared`. Measured: that fails with `cannot lock ref 'HEAD': Unable to create '.../refs/heads/feature/topic-pr.lock': File exists`, because git locks the branch to write the new worktree's HEAD, and the prepared transaction holds that lock. So no holder can appear that way, and the test passed and failed for the wrong reason.
- **Fix:** the test first adds `.worktrees/late` detached at develop, which holds nothing. The hook unsets `GIT_DIR`, `GIT_WORK_TREE` and `GIT_INDEX_FILE` and runs `git -C <late> switch feature/topic-pr`, which locks only that worktree's HEAD. This is the residual race research Pattern 7 names. The test asserts that the switch happened, logging the hook's output. It also asserts `pr_branch_checked_out` naming `.worktrees/late`, and that the PR branch and record still hold the first cut's values.
- **Files modified:** tests/harness/contract.rs
- **Verification:** the test passes, and mutation 4 (removing the post-prepare check) makes it exit 100.
- **Committed in:** 5dfdeeb. The RED commit `fe898da` carried the `worktree add` shape, which failed at RED on exit 0 but would not have caught a missing post-prepare check.

**2. [Rule 2 - Missing critical] Non-blob, missing and symbolic record refs refuse as malformed_record, with a pin**
- **Found during:** Task 2 GREEN
- **Issue:** classification step 4 says a record ref that is not a blob gives `MalformedRecord { line: None }`, but `read_blobs` refuses a non-blob answer as `GitBadOutput`, which would have exited 6.
- **Fix:** a `GitBadOutput` from that single-id read, a missing object and a symbolic record ref each give `MalformedRecord { line: None }`. Other errors propagate. I added `contract::cut_refuses_a_record_ref_that_names_no_blob`, which the plan does not list, in the GREEN commit. Mutation 3 shows it catches the propagation.
- **Files modified:** src/cut/mod.rs, tests/harness/contract.rs
- **Committed in:** b21a00b

**3. [Interpretation] `CommitsOnTop` and `Rewritten` carry the recorded tip**
- See Decisions. This adds a field to two variants of the plan's enum and changes nothing else.
- **Committed in:** b21a00b

**4. [Interpretation] Assumption A-10-06-1 pinned**
- **Found during:** closeout
- **Issue:** the plan flags A-10-06-1 for a contract pin "if the record path reaches it", and it does: a symbolic PR branch with a matching record.
- **Fix:** `contract::cut_refuses_a_symbolic_pr_branch_at_its_recorded_tip`. The cut never replaces a symbolic branch. At its recorded tip it reads as `rewritten`, and the symref and its target are left unchanged. Mutation 5 is its control. This is a test-only commit after the last GREEN, and `scripts/check.sh all` was re-run on it.
- **Committed in:** a6fdcdb

**5. [Rule 3 - Blocking] `sync::worktree_dir_exists` made `pub(crate)`**
- `src/sync/mod.rs` is not in `files_modified`. The holder check needs sync's directory rule (a broken symlink counts as missing, and other errors are `Error::Io`), so I widened its visibility instead of duplicating it. The function body is unchanged.
- **Committed in:** 5dfdeeb

---

**Total deviations:** 5 (2 blocking, 1 missing critical, 2 interpretations). **Impact on plan:** behavior is as planned. The late-holder test now actually exercises the post-prepare check.

## Issues Encountered

- `cargo fmt` does not reach `tests/harness/cut.rs`, but the `fmt` gate's second pass, `rustfmt --check` on every file, does. I ran `rustfmt --edition 2024` on the harness files before each gate.
- RED evidence lives under the gitignored `target/gsd/`, as the plan directs, not under tdd.md's `.gsd/tdd-evidence/`, as in 10-04 and 10-05.

## Follow-up for later plans

- `docs/cut.md` line 6 still says "If the name already has upstream configuration, cut refuses". After D-17 that holds only for a create. 10-12 owns docs/cut.md.
- The `cut_doc_names_every_refusal_kind` unit test stays on cut.v1 and lists only v1 kinds, so the new variants are not in it, per 10-03's note that 10-12 repoints it.

## Known Stubs

None added. The 10-03 stubs remain: refusal `fix` is null for every kind (WINDOWS.md entries 7 and 8).

## Threat Flags

None. These threats are mitigated as registered:
- T-10-17: exact-match rule plus `Update` with old values in one transaction.
- T-10-18: `record::parse`, `unknown_record_version`, `malformed_record` naming the line.
- T-10-19: the holder check before the fetch and after prepare, covering rebase, bisect and prunable entries.
- T-10-20: both refs are read after a failed commit, and only direct refs at the new values count as success.
- T-10-SC: no dependency change.

## User Setup Required

None.

## Next Phase Readiness

Ready for 10-07: `--force` builds on `Existing`, `Publish` and the `Update` transaction. The forcible values are `NoRecord`, `CommitsOnTop { .. }`, `Rewritten { .. }`, `OtherSource { .. }` and `MalformedRecord { .. }`. Holders and `UnknownRecordVersion` stay non-forcible.

## Self-Check: PASSED

- All 8 modified files exist on disk.
- Commits 64bcfab, 02edd3b, 1a33748, b21a00b, fe898da, 5dfdeeb and a6fdcdb are ancestors of HEAD.
- `git rev-list --count 37433f4..HEAD` = 7.
- RED evidence files `target/gsd/10-06-red-evidence.json`, `-2.json` and `-3.json` each classify `RED_EVIDENCE_OK`.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*
