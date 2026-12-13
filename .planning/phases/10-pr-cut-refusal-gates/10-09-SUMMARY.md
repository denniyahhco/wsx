---
phase: 10-pr-cut-refusal-gates
plan: 09
subsystem: cut
tags: [rust, git, merge-tree, pr-cut, fidelity, tdd]
requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-08)
    provides: "Action::Cut with force and allow_incomplete, and the harness argv for both"
  - phase: 10-pr-cut-refusal-gates (plan 10-03)
    provides: "cut JSON v2 with refusal.commits, landed and the incomplete_cut kind"
provides:
  - "Repo::trial_pick(git, base, commit, parent): merge-tree --write-tree --no-messages -z --name-only -X no-renames --merge-base=PARENT BASE COMMIT, parsed exactly as merge_tree"
  - "git::trial_lands(conflicted, differing, is_personal): D-05's proof as one predicate"
  - "Fidelity check 1 in cut::run, after the nothing_to_replay check and before TempWorktree::create"
  - "Refusal::IncompleteCut { commits }, kind incomplete_cut, message and JSON refusal.commits"
  - "record::Entry::Landed and the record line landed <id>, after the selected entries"
  - "report.landed and the 'wsx cut: landed ID SUBJECT' diagnostics"
  - "Enabled scenario cut::scoped_and_unscoped_commits::rust"
affects: [10-10, 10-11, 10-12]
actuals:
  tokens: 5312
  tasks: 2
  commits: 4
plan_head_before: 6b48cb34b5958feb3f55d1b51b84fe41af0e6320
plan_head_after: e5d488ee378df182e818f63dc171d80ebbafaaea
tech-stack:
  added: []
  patterns:
    - "A left-out commit is proven landed by a trial merge-tree onto the fetched base against its one parent, never by patch id"
    - "The landed decision is one predicate (git::trial_lands) the production check and the unit controls both call"
key-files:
  created: []
  modified:
    - src/git/merge.rs
    - src/git/mod.rs
    - src/cut/mod.rs
    - src/cut/record.rs
    - src/cut/report.rs
    - tests/harness/cut.rs
    - tests/harness/contract.rs
    - tests/harness/scenario.rs
key-decisions:
  - "Check 1 runs only on a scoped cut: an unscoped cut selects the whole range since the fork, so the check holds by construction there and costs no git child"
  - "Landed entries are appended to the record after Gate B, so Gate B's selected set (the cut range) excludes them; they still precede the record blob and the skipped diagnostics"
  - "The landed proof is the predicate git::trial_lands, called by cut::left_out with the trial's conflicted paths and differing_tree_paths(base, tree), so the trial unit controls pin the production decision"
patterns-established:
  - "Older scoped-cut tests that leave a commit out move it to a personal path, with distinct content so copy detection does not pair it with a shared file"
requirements-completed: ["PRCUT-05"]
coverage:
  - id: D1
    description: "A scoped cut that leaves out a commit since the fork whose non-personal change is not on the fetched base refuses with exit 1 and incomplete_cut, naming each such commit with its subject, before any replay worktree exists and with every ref unchanged"
    requirement: "PRCUT-05"
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::scoped_and_unscoped_commits::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_json_names_each_incomplete_commit"
        status: pass
    human_judgment: false
  - id: D2
    description: "A left-out commit whose change a trial replay proves is on the base is accepted, recorded as landed <id> after the selected entries, listed in JSON landed and reported as 'wsx cut: landed ID SUBJECT'"
    requirement: "PRCUT-05"
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::scoped_and_unscoped_commits::rust (counterpart)"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_record_accounts_for_every_source_commit_since_the_fork"
        status: pass
    human_judgment: false
  - id: D3
    description: "The trial's research controls: identical and landed-plus-unrelated are accounted; landed-then-reverted, partial, superseded and upstream-renamed (with -X no-renames) are gaps"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/git/merge.rs#git::merge::tests::trial_pick_identical_landed_change_is_accounted"
        status: pass
      - kind: unit
        ref: "src/git/merge.rs#git::merge::tests::trial_pick_reverted_change_is_a_gap"
        status: pass
      - kind: unit
        ref: "src/git/merge.rs#git::merge::tests::trial_pick_partial_change_is_a_gap"
        status: pass
      - kind: unit
        ref: "src/git/merge.rs#git::merge::tests::trial_pick_superseded_change_is_a_gap"
        status: pass
      - kind: unit
        ref: "src/git/merge.rs#git::merge::tests::trial_pick_upstream_rename_is_a_gap_without_rename_detection"
        status: pass
      - kind: unit
        ref: "src/git/merge.rs#git::merge::tests::trial_pick_landed_with_unrelated_upstream_work_is_accounted"
        status: pass
    human_judgment: false
  - id: D4
    description: "The landed record line round-trips through the parser, and Phase 9 records without it still parse"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::a_record_with_a_landed_commit_parses_back"
        status: pass
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::a_written_record_parses_back"
        status: pass
    human_judgment: false
  - id: D5
    description: "Full gate green after the last commit"
    verification:
      - kind: other
        ref: "scripts/check.sh all (exit 0, 1797 passed, 27 skipped, last line ==> check.sh: all OK)"
        status: pass
    human_judgment: false
duration: 47min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 09: Fidelity check 1, a scoped cut accounts for every commit it leaves out Summary

**A scoped `wsx cut` now refuses with `incomplete_cut` when it would leave out a source commit since the fork from the workspace branch whose non-personal change is not on the fetched base. The proof is a `git merge-tree -X no-renames --merge-base=PARENT` trial onto the base, never a patch id. A proven commit is recorded as `landed <id>`, listed in JSON `landed`, and reported with its subject.**

## Performance

- **Duration:** 47 min
- **Started:** 2026-12-13T22:03:39Z
- **Completed:** 2026-12-13T22:50:29Z
- **Tasks:** 2 (Task 1 a TDD tracer, Task 2 TDD pinning built behavior)
- **Files modified:** 8

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- Before the first edit and before every commit I ran the orchestrator's root-pin guard (`gsd-root-pin.sh`, exit 0 each time). Every commit went through `git -C /var/home/denniyahh/Github/wsx/.worktrees/phase-10` with normal hooks, and gitleaks found no leaks.

## Accomplishments

- **`Repo::trial_pick`** (src/git/merge.rs): argv `merge-tree --write-tree --no-messages -z --name-only -X no-renames --merge-base=PARENT BASE COMMIT`. `merge_tree` and `trial_pick` now share one private parser, `automatic_merge`: exit 0 or 1 is a result, and any other exit is `Error::GitFailed`.
- **`git::trial_lands`**: landed means no conflicted path and no path that differs between the base and the trial tree, with personal paths ignored.
- **Check 1** (`cut::left_out`, called from `cut::run` right after the `nothing_to_replay` check and before `TempWorktree::create`), on scoped cuts only:
  - The candidates are `replay_range(source_tip, [workspace_tip, base])`, keeping non-merge, unselected commits with at least one non-personal changed path.
  - For each candidate, `trial_pick(base, C, P)` against its one parent, then `differing_tree_paths(base, tree)`, then `trial_lands`. A candidate with no parent is a gap.
  - Gaps refuse as `Refusal::IncompleteCut { commits }`. Landed ids become `Entry::Landed` after the selected entries, in candidate order.
- **Message:** `the scoped cut leaves out commits whose change is not on BASE_REF: ID SUBJECT, ID SUBJECT`, with the subjects through `quoted`. JSON `refusal.commits` lists the gap ids. The top-level `landed` lists the landed ids, and each landed commit prints `wsx cut: landed ID SUBJECT` through `skipped_commits`.
- **Record:** `Entry::Landed(id)` is encoded as `landed ID` and parsed by keyword `b"landed"`. `Entry::skipped` gives `"landed"`. Phase 9 records still parse.
- **Harness:** `cut::scoped_and_unscoped_commits` is now `oracle, rust_enabled`. The main case pins wsx's full stderr, and the counterpart expects `pick {ref:refs/heads/feature/phase-1} {ref:refs/heads/feature/phase-1-pr}` followed by `landed {id}`.

## Task Commits

1. **Task 1: end-to-end refusal and landed record** (tracer)
   - `b98766a` test(10-09): pin scoped cuts refusing unlanded left-out commits (RED)
   - `4208b4a` feat(10-09): refuse a scoped cut that drops unlanded work (GREEN)
2. **Task 2: trial controls, JSON refusal, record accounting**
   - `b2b4590` refactor(10-09): name the landed proof as git::trial_lands
   - `e5d488e` test(10-09): pin the trial controls and record accounting

`cut::scoped_and_unscoped_commits::rust` fails at `b98766a` and passes from `4208b4a`. No other commit leaves a known-failing test.

## TDD Gate Compliance

**RED (Task 1):** `cut::scoped_and_unscoped_commits::rust`. The evidence is in `target/gsd/10-09-red-evidence.json`, and the report is `target/nextest/default/junit.xml`. `gsd_run check tdd-red-evidence target/gsd/10-09-red-evidence.json --raw --pick verdict` printed **RED_EVIDENCE_OK**. Nextest exited 100: 1 test run, 1 failed.
- The subject had 4 differences. It exited 0 where 1 was expected, created `feature/phase-1-pr` and its record, made 2 new commits (`feat(1): scoped`, `feat(1-02): second scoped`), and printed empty stderr where the pinned incomplete_cut prefix was expected.
- The counterpart's record had no `landed` line.

Semantic assessment: the scenario passed `validate_entry`, the fixture built, and both cases failed only on the planned behavior. There was no compile, setup or timeout fault.

**GREEN (Task 1):** these passed one at a time:
- `cut::scoped_and_unscoped_commits::rust`
- `cut::scoped_and_unscoped_commits::oracle`
- `cut::record::tests::a_record_with_a_landed_commit_parses_back`
- `cut::record::tests::a_written_record_parses_back`
- `registry::rust_sides_not_enabled`

The tracer gate re-ran Task 1's `<verify>` (automated only, interactive mode, end-of-phase). It passed, so the plan continued to Task 2 with no checkpoint.

**Mutation 1 (all landed):** in `cut::left_out`, `if proven || true` made every candidate landed. `cut::scoped_and_unscoped_commits::rust` exited **100**: the subject exited 0 where 1 was expected, wrote the PR refs and made new commits. Log: `target/gsd/10-09-mutation1.log`. I restored the file from a copy.

**Task 2 (pins built behavior, so mutations instead of a RED):**
- **Mutation 2 (drop `-X no-renames`):** with the two argv words removed from `trial_pick`, `git::merge::tests::trial_pick_upstream_rename_is_a_gap_without_rename_detection` exited **100**: the conflicted paths were `[]`, not `["a"]`. Git's rename detection followed `a` to `a2` and read the trial as clean. Log: `target/gsd/10-09-mutation2.log`. Restored.
- **Mutation 3 (conflicts only):** with `trial_lands` checking only the conflicted paths, `git::merge::tests::trial_pick_reverted_change_is_a_gap` exited **100** (`assertion failed: !lands`). `cut::scoped_and_unscoped_commits::rust` exited 100 under the same mutation. Logs: `target/gsd/10-09-mutation3.log` and `10-09-mutation3b.log`. Restored.

`trial_pick_reverted_change_is_a_gap` asserts that the differing path list is non-empty (`a`, `del`, `n`) and that the conflicted list is empty. That is the case patch ids get wrong.

**Gate sequence:** `test(10-09)` at `b98766a`, then `feat(10-09)` at `4208b4a`, which descends from it. Then `refactor(10-09)` at `b2b4590`, and Task 2's `test(10-09)` at `e5d488e`, which pins built behavior.

## Verification

- Task 1 `<verify>`: the evidence check printed RED_EVIDENCE_OK (exit 0), and the five-test loop exited 0.
- Task 2 `<verify>`: the eight-test loop exited 0. `scripts/check.sh all` **exited 0**, the last log line is `==> check.sh: all OK`, and nextest reported 1797 passed and 27 skipped. Log: `target/gsd/10-09-all.log`.
- `docs/json/cut.v2.schema.json`, `bin/wsx`, `tests/sandbox.sh`, `tests/oracle/`, `Cargo.toml` and `Cargo.lock` are unchanged (`git diff 6b48cb3..HEAD --stat` over those paths is empty).

## Files Created/Modified

- `src/git/merge.rs`: `trial_pick`, the shared `automatic_merge` parser, `trial_lands`, and the six trial unit tests.
- `src/git/mod.rs`: re-exports `trial_lands`.
- `src/cut/mod.rs`: `Refusal::IncompleteCut`, the `incomplete_cut` kind, `LeftOut`, `left_out`, the check-1 call before the replay worktree, landed entries, `report.landed`, and the read/write order doc.
- `src/cut/record.rs`: `Entry::Landed`, encode and parse for `landed`, and the round-trip unit test.
- `src/cut/report.rs`: the incomplete_cut message and the JSON `refusal.commits`.
- `tests/harness/cut.rs`: `INCOMPLETE_CUT_STDERR`, the enabled Rust side, and the counterpart's `rust_refs`.
- `tests/harness/contract.rs`: the two new contract tests and two adapted older tests (see Deviations).
- `tests/harness/scenario.rs`: the registry assertion now checks a still-disabled scenario.

## Decisions Made

- Check 1 runs only for scoped cuts. On an unscoped cut it holds by construction and costs no git child.
- Landed entries are appended after Gate B, so Gate B's cut range is still the selected commits only. They still come before the record blob and the diagnostics.
- The landed proof is the predicate `git::trial_lands`. `cut::left_out` calls `trial_pick` and `differing_tree_paths` and passes both results to it, so the key link (`trial_pick` in src/cut/mod.rs) holds.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The registry assertion named the scenario this plan enables**
- **Found during:** Task 1 RED
- **Issue:** `scenario::registry_entries_match_their_scenarios` asserted that `cut::scoped_and_unscoped_commits` had `rust_disabled == Some("Rust side not enabled until phase 10")`.
- **Fix:** it now asserts the same thing for `signing::sync_merge_signed`, the one scenario still disabled, so both registry forms are still checked.
- **Files modified:** tests/harness/scenario.rs
- **Committed in:** b98766a

**2. [Rule 3 - Blocking] The RED had to pin some stderr**
- **Found during:** Task 1 RED
- **Issue:** under `rust_enabled`, the generated test runs `validate_entry` first, and that rejects a refusing case with no `rust_stderr`. A RED with no pin would have been a validation failure, not the planned assertion.
- **Fix:** the RED pinned the message prefix up to `refs/remotes/origin/develop: `. After GREEN, the full line with the commit id and subject was pinned from a run, as the plan says.
- **Committed in:** b98766a (prefix), 4208b4a (full line)

**3. [Rule 1 - Bug] Two older contract tests expected a scoped cut to drop unlanded code silently**
- **Found during:** Task 1 GREEN (full test run: 1787 passed, 2 failed)
- **Issue:** `contract::cut_with_scope_replays_only_commits_of_that_scope` and `contract::cut_repair_scoped_history_walks_past_an_empty_message` left out non-personal commits and expected exit 0. PRCUT-05 forbids exactly that.
- **Fix:** each test keeps its intent (scope matching; walking past an empty message), with the commits the scope leaves out moved to personal paths. In the scope test these are `.planning/*`, with distinct content, because identical `x\n` made Git pair one with `src/breaking` as a copy and the cut refused as `personal_rename`. The empty-message test now declares `only empty-message.txt`. The scope test also asserts `dropped == []`, so a non-matching commit the scope wrongly took would still fail the test.
- **Files modified:** tests/harness/contract.rs
- **Committed in:** 4208b4a

**4. [Rule 2 - Missing] The landed decision factored into `git::trial_lands`**
- **Found during:** Task 2
- **Issue:** as planned, mutation 3 (conflicts only, skip `differing_tree_paths`) could not fail `trial_pick_reverted_change_is_a_gap`. That test only asserts git's raw output, so the production decision had no unit control.
- **Fix:** a separate refactor commit added the predicate. `cut::left_out` and the unit tests both call it, and mutation 3 now fails the reverted control with exit 100.
- **Files modified:** src/git/merge.rs, src/git/mod.rs, src/cut/mod.rs
- **Committed in:** b2b4590

---

**Total deviations:** 4 auto-fixed (2 blocking, 1 bug in older tests, 1 missing control). **Impact on plan:** all are needed for the plan's own gates or its mutation evidence. There is no scope creep, and no expectation was weakened.

## Issues Encountered

- **Process mistake (mine, no repository effect):** while writing the RED evidence I ran `source` on `~/.claude/gsd-core/references/gsd-run-resolver.md`, a markdown file, which the dispatch rules forbid. The shell hung and I killed it (PIDs 2160355 and 2160558). The evidence file was already complete, and the classifier then ran through the `gsd_run` binary on PATH. Nothing in the worktree changed and no GSD output was corrected.
- The full suite takes about 10 to 17 minutes on this host, because other agents are running.

## User Setup Required

None: no external service configuration is required.

## Next Phase Readiness

- 10-10 can add `--allow-incomplete REASON` on top of `Refusal::IncompleteCut`. `report.left_out` and `incomplete_reason` are still empty, and the record will need the `reason` and `left-out` lines (research Pitfall 7).
- `docs/cut.md` does not list `incomplete_cut` (or the other v2 kinds) yet. That is left for the docs plan.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*

## Self-Check: PASSED

Every modified file exists. Commits b98766a, 4208b4a, b2b4590 and e5d488e are ancestors of HEAD, and `gsd_run check evaluation-scope --plan 10-09 --commits-only` resolves all four.
