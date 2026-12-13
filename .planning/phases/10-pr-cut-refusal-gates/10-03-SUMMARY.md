---
phase: 10-pr-cut-refusal-gates
plan: 03
subsystem: cut
tags: [rust, git, diff-tree, json-schema, pr-cut, personal-paths]

requires:
  - phase: 10-pr-cut-refusal-gates
    provides: "10-01 owner checkpoint answers (manifest-shared, iso-basic-at, nothing overruled): no replanning record"
provides:
  - "Post-replay personal-path audit over git's base..tip range (Refusal::PersonalPathLeak, kind personal_path_leak), before the record blob and publish"
  - "docs/json/cut.v2.schema.json, pinned (41cfe636c3ba8f1c821a1a5305d1ec050ec67388), with every Phase 10 member and refusal kind"
  - "cut schema_version 2; Report fields replaced_tip, backup_ref, discarded, left_out, landed, incomplete_reason for later plans to fill"
  - "Report::blank constructor and a cfg(test) candidate boundary (cut::tests::candidate) for synthetic-input tests"
affects: [10-04, 10-05, 10-06, 10-07, 10-08, 10-09, 10-10, 10-11, 10-12]

actuals:
  tokens: 9732
  tasks: 2
  commits: 4
plan_head_before: 7a07acf412c7293067f5dd51cc18d267855e95c3
plan_head_after: 391f946f02c459478f2307cfa554c480a3e2932a

tech-stack:
  added: []
  patterns:
    - "Test-only boundary: a cfg(test) thread-local swaps the replay tip for a synthetic candidate. The production audit reads it and the publish writes it. Nothing reaches the binary."
    - "A schema version bump is a copy of the previous schema with only the listed changes, generated with a byte-exact json round-trip"

key-files:
  created:
    - docs/json/cut.v2.schema.json
  modified:
    - src/cut/mod.rs
    - src/cut/report.rs
    - src/cli/commands.rs
    - tests/harness/contract.rs
    - docs/json/README.md

key-decisions:
  - "The audit's test-only boundary substitutes the tip both the audit reads and the publish writes (cut::tests::candidate). The paired control therefore proves the same tip reaches publication."
  - "The leak message is factored into report::personal_path_leak so its unit test needs no Report; Report::blank lets the JSON unit test build a report without a resolved model"
  - "Refusal kind descriptions live on refusal.kind's description, because an enum value cannot carry its own"
  - "cut_doc_names_every_refusal_kind stays on cut.v1 and does not list PersonalPathLeak (10-12 repoints it), per the plan"

patterns-established:
  - "Audit before publish: range_commits(tip, [base]) then commit_paths then guard::judged_paths then Model::is_personal, refusing before write_replay_blob"

requirements-completed: [PRCUT-04]

coverage:
  - id: D1
    description: "wsx cut refuses with personal_path_leak when any commit in git's base..tip changes a personal path. It names each commit and path, writes no PR branch or record, and leaves no cut worktree."
    requirement: PRCUT-04
    verification:
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::audit_refuses_synthetic_personal_path"
        status: pass
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::audit_passes_a_synthetic_candidate_without_personal_paths"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_conflicting_commit_and_creates_nothing"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_keeps_a_base_file_at_a_personal_path"
        status: pass
    human_judgment: true
    rationale: "By operator direction the audit is tested only through a cfg(test) synthetic candidate. The original replay-time path alteration (a hook rewriting the temporary worktree) is not reproduced and has no end-to-end test, so a human must accept that coverage boundary (WINDOWS.md entry 9)."
  - id: D2
    description: "The leak message names each path as a shell_path word, or C-quoted when shell_path declines it, in input order"
    requirement: PRCUT-04
    verification:
      - kind: unit
        ref: "src/cut/report.rs#cut::report::tests::personal_path_leak_message_quotes_each_path"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::quoted_personal_names::rust"
        status: pass
    human_judgment: false
  - id: D3
    description: "wsx cut --json prints schema_version 2, validated by the pinned docs/json/cut.v2.schema.json; cut.v1 and its pin are unchanged"
    verification:
      - kind: unit
        ref: "src/cut/report.rs#cut::report::tests::cut_json_names_each_personal_path_leak"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::schema_files_match_their_pins"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_has_a_pinned_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::a_schema_edit_without_a_version_bump_fails"
        status: pass
      - kind: other
        ref: "test \"$(git hash-object --no-filters docs/json/cut.v1.schema.json)\" = b0c38fbcb54a27c3861d88df4404ecfcafca7f80"
        status: pass
    human_judgment: false

duration: 14min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 03: Personal-Path Audit and cut JSON v2 Summary

**wsx cut now audits git's base..tip range after replay with the pre-push guard's raw `-z` diff-tree read and refuses with `personal_path_leak` before anything is published. cut JSON moves to a pinned schema version 2 that carries every Phase 10 member and refusal kind.**

## Performance

- **Duration:** 14 min
- **Started:** 2026-12-13T19:01:03Z
- **Completed:** 2026-12-13T19:15:59Z
- **Tasks:** 2
- **Files modified:** 6 (1 created)

Working tree, recorded before the first commit: `git rev-parse --show-toplevel` = `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`, `git rev-parse --abbrev-ref HEAD` = `feature/phase-10`. Every commit was made with `git -C` on that root, after the `gsd-root-pin.sh` guard (exit 0 each time).

Precondition (from 10-01): no replanning record. 10-01-SUMMARY.md says "No plan needs replanning". 10-CONTEXT.md has "### Answered at the plan checkpoints" with Task 1 = manifest-shared and Task 2 = iso-basic-at, nothing overruled.

## Accomplishments

- `fn audit` in src/cut/mod.rs. It runs `Repo::range_commits(git, &tip, [base])`, then `Repo::commit_paths` (PATHS_ARGS), `guard::judged_paths` and `Model::is_personal`, in rev-list order and then diff-tree order. It runs after the replay loop and before `report::skipped_commits` and `write_replay_blob`. A leak returns `Refusal::PersonalPathLeak { leaks }`, and `TempWorktree`'s Drop removes the worktree. No flag or environment variable gets past it.
- The message is `the replayed commits carry personal paths: ID PATH, ID PATH; nothing was published`, with each path as `shell_path` or, when that returns None, C-quoted (`"notes/caf\303\251.md"`).
- docs/json/cut.v2.schema.json is v1 plus exactly the listed changes: title, three `schema_version` consts, six cut and refused members, seven refusal kinds (16 in all), seven refusal members, and `$defs.leak`. It is pinned as `("cut", 2, "41cfe636c3ba8f1c821a1a5305d1ec050ec67388")`, and SCHEMA_PINS now has 10 rows. cut `schema_version` is 2 and the README row links v2. cut.v1 is byte-identical to its pin.
- JSON: the refusal object emits `leaks` and, for `personal_path_leak`, `paths` as the distinct leaked paths in first-seen order. Every other new member is null or [] for every kind until later plans set it.

## Task Commits

1. **Task 1 RED: pin the personal-path audit after replay**: `08327ec` (test)
2. **Task 1 GREEN: refuse a replayed range that carries a personal path**: `a45ad65` (feat)
3. **Task 2 RED: pin cut JSON v2 with a personal path leak**: `43a45e2` (test)
4. **Task 2 GREEN: move cut JSON to schema version 2**: `391f946` (feat)

**Plan metadata:** the docs(10-03) commit that carries this SUMMARY.

## TDD Gate Compliance

RED and GREEN commits for both cycles are present and in order (`git log --grep '^test\(0*10-0*3\)'`: 08327ec, 43a45e2; `^(feat|fix)\(0*10-0*3\)`: a45ad65, 391f946). Each feat descends from its test commit. No REFACTOR commit was needed.

**RED 1:** target `cut::tests::audit_refuses_synthetic_personal_path` (src/cut/mod.rs), evidence `target/gsd/10-03-red-evidence.json`. Classifier verdict: `RED_EVIDENCE_OK`. Command: `scripts/check.sh test -E "test(=cut::tests::audit_refuses_synthetic_personal_path)"`, nextest exit 100. It failed with `left: None, right: Some("personal_path_leak")` at src/cut/mod.rs:1189. Semantic assessment: the test ran in its scrubbed re-executed child and built the fixture and the synthetic commits. The cfg(test) boundary supplied the candidate, and the cut published it with no refusal because no audit existed. There was no compile, fixture, setup or timeout fault. The paired control `audit_passes_a_synthetic_candidate_without_personal_paths` already passed at RED (exit 0), so the boundary does reach publication.

**RED 2:** target `cut::report::tests::cut_json_names_each_personal_path_leak` (src/cut/report.rs), evidence `target/gsd/10-03-red-evidence-2.json`. Verdict: `RED_EVIDENCE_OK`. Nextest exited 100 on the first planned assertion, `left: Number(1), right: 2` (schema_version) at src/cut/report.rs:548. Semantic assessment: the test compiled, built the synthetic refusal and rendered the production payload behind cut's command-table envelope. The command table still said version 1. The leaks, paths and v2-member assertions and the v2 validation came after it and were also unmet.

**Mutations (failing controls), each restored and re-run green:**
- Skip-the-audit (`if !leaks.is_empty()` changed to `if false && !leaks.is_empty()` in src/cut/mod.rs): `cut::tests::audit_refuses_synthetic_personal_path` exited 100 with `left: None, right: Some("personal_path_leak")`. Restored: exit 0.
- Dropped `leaks` member (the `("leaks", Value::Array(leaks))` line removed from `json`): `cut::report::tests::cut_json_names_each_personal_path_leak` exited 100. It failed on the test's `refusal["leaks"]` content assertion (`left: Null`), which runs before schema validation. Restored: exit 0.
- Schema-only control (`leaks` removed from the parsed object just before validation, with the production code intact): the same test exited 100 because the cut.v2 validator returned a non-empty error list (top-level `oneOf` failure at `""`). Restored: exit 0.

## Verify Gates

- `test "$(gsd_run check tdd-red-evidence target/gsd/10-03-red-evidence.json --raw --pick verdict)" = RED_EVIDENCE_OK`: exit 0 (re-run at the tracer feedback gate and again at the end).
- `test "$(gsd_run check tdd-red-evidence target/gsd/10-03-red-evidence-2.json --raw --pick verdict)" = RED_EVIDENCE_OK`: exit 0.
- Task 1 named tests, one per command (`scripts/check.sh test -E "test(=NAME)"`), each exit 0 with 1 test run: `cut::tests::audit_refuses_synthetic_personal_path`, `cut::tests::audit_passes_a_synthetic_candidate_without_personal_paths`, `cut::report::tests::personal_path_leak_message_quotes_each_path`, `cut::quoted_personal_names::rust`, `contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path`, `contract::cut_keeps_a_base_file_at_a_personal_path`, `contract::cut_refuses_a_conflicting_commit_and_creates_nothing`.
- Task 2 named tests, one per command, each exit 0: `cut::report::tests::cut_json_names_each_personal_path_leak`, `contract::every_command_output_matches_its_schema`, `contract::schema_files_match_their_pins`, `contract::every_command_has_a_pinned_schema`, `contract::a_schema_edit_without_a_version_bump_fails`, `cut::report::tests::cut_doc_names_every_refusal_kind`. Task 1's three new tests were re-run after the JSON change, each exit 0.
- cut.v1 pin: `git hash-object --no-filters docs/json/cut.v1.schema.json` = `b0c38fbcb54a27c3861d88df4404ecfcafca7f80`, exit 0.
- `scripts/check.sh all > target/gsd/10-03-all.log`: exit 0, last line `==> check.sh: all OK`, nextest `1730 tests run: 1730 passed, 28 skipped`. This ran on the final tree before commit 391f946.
- `python3 -I -m json.tool docs/json/cut.v2.schema.json`: parses.
- Acceptance: the audit calls `range_commits` with the tip and the base only (src/cut/mod.rs:560), after the replay loop (mod.rs:451) and before `write_replay_blob` (mod.rs:463). The v2 kind enum has 16 entries, and the refusal requires the seven new members.

## Files Created/Modified

- `docs/json/cut.v2.schema.json`: the cut v2 contract (new).
- `src/cut/mod.rs`: `Refusal::PersonalPathLeak`, `fn audit` and its call before the record blob, `Report::blank`, six new Report fields, the cfg(test) candidate boundary, and two tests.
- `src/cut/report.rs`: `personal_path_leak` message, v2 JSON members, two unit tests.
- `src/cli/commands.rs`: cut `schema_version: 2`.
- `tests/harness/contract.rs`: SCHEMA_PINS row `("cut", 2, ...)`, 10 rows.
- `docs/json/README.md`: cut row links cut.v2.schema.json.

## Decisions Made

- The test-only boundary is a `#[cfg(test)] let tip = tests::candidate(tip);` before the audit. Synthetic history is ordinary commits on a `synthetic` branch from the integration tip, made apart from live replay. There is no replay-time git hook and no runtime injection interface: the boundary does not exist in the binary.
- The paired control (a candidate with only non-personal paths, including the prefix-sharing `notes.md` and the non-ASCII `notes-public/café.md`) publishes exactly the candidate. That shows the audited tip is the published tip.
- The leak message helper and `Report::blank` keep unit tests free of a resolved model. `Report::new` delegates to `blank` with no change in behavior. That constructor split went into the RED commit 43a45e2 as test infrastructure.

## Deviations from Plan

### Auto-fixed Issues

None needing a fix. Notes on interpretation:

- **Paired control name:** the plan names no test for the Task 1 control. It is `cut::tests::audit_passes_a_synthetic_candidate_without_personal_paths`, and it was gated with Task 1's tests.
- **Dropped-member mutation:** the plan expected the failure to come from the schema's required property. It came from the test's `leaks` content assertion, which runs first. A separate schema-only mutation (above) confirms cut.v2 rejects an object without `leaks`.
- **Refusal kind descriptions** sit in `refusal.kind`'s description, and the per-kind meaning of `commit` and `paths` sits in their descriptions. This is how "add a description to each new property and kind" was applied, since enum values cannot carry descriptions.

**Total deviations:** 0 auto-fixed. **Impact on plan:** none.

## Issues Encountered

None.

## Known Stubs

Intentional, per the plan ("initialised empty in Report::new; later plans fill them"):

- `src/cut/report.rs` / `src/cut/mod.rs`: `replaced_tip`, `backup_ref`, `discarded`, `left_out`, `landed` and `incomplete_reason` are always null or []. 10-06, 10-07 and 10-10 set them (WINDOWS.md entry 7).
- `src/cut/report.rs`: the refusal members `commits`, `existing`, `recorded_source`, `record_line`, `record_version` and `worktree` are always null or []. 10-04 to 10-12 set them (WINDOWS.md entry 8).

## Unverified

- Neither the original replay-time path alteration (a user `reference-transaction` hook amending the temporary worktree's HEAD, 10-RESEARCH.md Pattern 3) nor its end-to-end CLI coverage was reproduced, by operator direction. The audit is verified through the cfg(test) synthetic candidate plus ordinary CLI controls only (WINDOWS.md entry 9, `unmet-truth`).
- The "leaks in rev-list order, then diff-tree byte order" ordering is a backstop truth. The refusal test pins it for two commits (the newer first), but no test covers a single commit with several leaked paths in byte order.

## Threat Flags

None. T-10-06 (audit over git's base..tip with PATHS_ARGS raw bytes before publish), T-10-07 (raw `-z` bytes through `Model::is_personal`, non-ASCII path in the test), T-10-08 (paths via `shell_path` or `c_quote`, never raw) and T-10-09 (new cut.v2 file, pin row, cut.v1 blob gate) are mitigated as registered. T-10-SC holds: no dependency changed.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- Ready for 10-04 onward: cut.v2 is pinned with every Phase 10 member, so later plans set Report fields and refusal members without touching the schema. Any later edit to cut.v2 is a contract break: stop and report.
- Graphify: `graphify update .` exit 0, and no file differed from the last build (a hook had already rebuilt it).

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*

## Self-Check: PASSED
