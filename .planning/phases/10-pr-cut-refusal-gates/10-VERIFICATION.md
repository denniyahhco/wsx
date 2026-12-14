---
phase: 10-pr-cut-refusal-gates
verified: 2026-12-14T18:16:27Z
status: passed
score: 84/84 must-haves verified
covered_files: [".planning/phases/10-pr-cut-refusal-gates/10-01-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-01-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-02-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-02-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-03-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-03-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-04-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-04-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-05-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-05-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-06-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-06-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-07-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-07-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-08-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-08-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-09-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-09-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-10-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-10-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-11-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-11-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-12-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-12-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-CONTEXT.md", ".planning/phases/10-pr-cut-refusal-gates/10-DISCUSSION-LOG.md", ".planning/phases/10-pr-cut-refusal-gates/10-REVIEW-DISPOSITION.md", ".planning/phases/10-pr-cut-refusal-gates/10-REVIEW.md", ".planning/phases/10-pr-cut-refusal-gates/10-SECURITY.md", ".planning/phases/10-pr-cut-refusal-gates/10-UAT.md", ".planning/phases/10-pr-cut-refusal-gates/10-VALIDATION.md", ".planning/quick/261213-rv5-phase-10-gap-fix-round-d-06-wr-02-blank-/261213-rv5-PLAN.md", ".planning/quick/261213-rv5-phase-10-gap-fix-round-d-06-wr-02-blank-/261213-rv5-SUMMARY.md", ".planning/quick/261214-hw0-stream-commit-subjects-for-forced-cuts/261214-hw0-PLAN.md", ".planning/quick/261214-hw0-stream-commit-subjects-for-forced-cuts/261214-hw0-SUMMARY.md", "docs/cut.md", "docs/json/README.md", "docs/json/cut.v2.schema.json", "src/check/mod.rs", "src/cli/commands.rs", "src/cli/mod.rs", "src/cut/backup.rs", "src/cut/mod.rs", "src/cut/record.rs", "src/cut/report.rs", "src/cut/shared.rs", "src/git/merge.rs", "src/git/mod.rs", "src/git/patches.rs", "src/git/range.rs", "src/git/replay.rs", "src/git/transaction.rs", "src/git/worktrees.rs", "src/model/manifest.rs", "src/model/mod.rs", "src/sync/mod.rs", "tests/cli.rs", "tests/harness/action.rs", "tests/harness/check.rs", "tests/harness/contract.rs", "tests/harness/cut.rs", "tests/harness/fixture.rs", "tests/harness/oracle.rs", "tests/harness/outcome.rs", "tests/harness/registry.rs", "tests/harness/rust.rs", "tests/harness/scenario.rs"]
covered_digest: "v4:sha256:8ac69b9cfd1c3b3464d412f6aa4cc1240cda7af380d0db1bb7974ec9b7f61624"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 84/84
  gaps_closed: []
  gaps_remaining: []
  regressions: []
---

# Phase 10: PR cut refusal gates Verification Report

**Phase Goal:** A cut that would leak a personal path, silently drop code, overwrite an existing PR branch's work, or replay undeclared divergence refuses instead, with the target ref untouched
**Verified:** 2026-12-14T18:16:27Z
**Status:** passed
**Re-verification:** The large-discard fix landed after operator sign-off. This refresh checks the changed behavior and reruns the regression gate at `dfe8bf5bda39a4cc7d86543918d8ecd823b11d1f`.

## Re-verification scope

- Since the signed-off report at `6d0d08e`, `bd792cf` changed `src/git/patches.rs` and `tests/harness/contract.rs`. The Git reader sends commit IDs on stdin, checks the returned full IDs in order, and keeps the abbreviated ID and raw subject format used by its callers. The changed contract test requires stdin and checks the discarded IDs, the replaced tip, and the backup. The quick-task summary records the failing control and the 45,000-commit run for WSX #83.
- The host and pinned-container runs each passed all 1,820 tests with 27 skipped. Both passed the same 1,820 test identities as the sign-off run, including the eight goal-critical checks below and the updated forced-cut contract test. Host formatting, Clippy, dependency policy, and Cargo Machete passed. Logs are `target/gsd/10-execute-refresh-host.log` and `target/gsd/10-execute-refresh-container.log`.
- The 12 plan/summary pairs still specify 80 plan truths, and the roadmap adds four success criteria. All declared artifacts passed GSD's checks. The 10-03 schema pin was checked directly because its plan contains a literal opening parenthesis in the key-link pattern. The cut command declares schema v2, the blob matches the pin, and both schema pin tests passed. The TDD gate passed, and the existing threat register reports zero open threats at the configured threshold.
- Operator sign-off, UAT, and the agreed fixture scope carry forward. The new review disposition records WR-04 fixed and WR-05 deferred to WSX #84. WR-01 remains deferred to WSX #82.

## Goal Achievement

All four refusals the goal names exist and run in the planned order inside `cut::run`. Each returns `report.refuse(...)` before `write_replay_blob` and before `prepare_ref_transaction`. The holder re-check after prepare calls `transaction.abort()` explicitly, and the upstream-config re-check relies on `RefTransaction`'s `Drop`, which aborts any transaction that was neither committed nor aborted (`src/git/transaction.rs` line 247). The target ref therefore stays untouched on every refusal path, and each refusal test asserts that the PR ref and record are absent or unchanged.

Pipeline order, as read in `src/cut/mod.rs`:

1. Gate A, `check::unclassified_additions` (line 462), before `sweep_leftovers` and the fetch.
2. `preflight` (line 579): existing PR branch, record version and holder.
3. Upstream config and dirty source.
4. Fetch.
5. Range selection.
6. Fidelity check 1, `left_out` (line 613), before `TempWorktree::create`.
7. Replay.
8. `audit` (line 702).
9. Gate B, `shared::unauthorized_paths` (line 708).
10. Fidelity check 2, `unexplained` (line 725).
11. Record blob.
12. Ref transaction, with the holder re-check after prepare.

### Observable Truths: Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| SC1 | The post-replay audit reads the PR range as raw NUL-separated names and finds zero personal paths. A re-introduced path, a quoted non-ASCII name included, refuses with the target ref unchanged | VERIFIED | `audit()` (line 1065) reads `range_commits(tip, [base])` and then `commit_paths` and `guard::judged_paths`. `cut::tests::audit_refuses_synthetic_personal_path` passed at sign-off. It pins the C-quoted name `"notes/caf\303\251.md"`, `publication_state` unchanged and no leftover worktree, and its control `audit_passes_a_synthetic_candidate_without_personal_paths` passes. Fixture limit: the leaking candidate is injected at the `#[cfg(test)]` `CANDIDATE` seam that replaces the replay tip, as the operator approved (10-DISCUSSION-LOG.md "Execution approvals", line 95). End-to-end replay-time alteration is deferred by the operator (UAT tests 12 and 54; WINDOWS.md entry 9). The audit code is production code and does not depend on how the leak arose. |
| SC2 | Scoped plus unscoped commits refuse a `--scope` cut, naming the left-out commit. `--allow-incomplete "<reason>"` passes and prints the reason. A scoped cut with landed work passes. An untouched PR path refuses unless base-side rename detection links it. `fixed:` scenarios | VERIFIED | `cut::scoped_and_unscoped_commits` is registered with `fixed(...)` (`tests/harness/cut.rs`); its `::rust` side passed at sign-off and its `::oracle` side PASSes in the log. `cut::allow_incomplete_prints_the_reason::rust` and `contract::cut_allow_incomplete_reports_the_reason_beside_each_left_out_commit` PASS. The `trial_pick_*` landed/gap tests (6) PASS. `cut::tests::cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force` passed at sign-off. `contract::cut_follows_an_upstream_rename_of_a_shared_file` and `cut::tests::fidelity_passes_a_synthetic_upstream_rename` PASS. |
| SC3 | An existing PR branch refuses unless it is the recorded result with no commits added. `--force` prints the discarded commits and keeps them under `refs/wsx/backup/`. The oracle's `git branch -f` is `fixed:` | VERIFIED | `cut::existing_pr_branch_with_extra_commits` is registered with `fixed(...)`; its `::rust` side passed at sign-off and its `::oracle` side PASSes. `cut::force_keeps_discarded_commits::rust` passed at sign-off. Under `Publish::Force` (lines 800-833) the backup `RefUpdate::Create` sits in the same transaction as the PR and record updates. `contract::cut_force_writes_the_backup_in_the_publish_transaction`, `cut_force_lists_the_commits_it_discards` and `cut_run_twice_replaces_the_recorded_result` PASS. |
| SC4 | An undeclared new workspace path refuses before any replay. A new PR path that no directly committed `shared` entry authorizes refuses before the publish | VERIFIED | Gate A returns before the sweep and the fetch (lines 459-470). `contract::cut_refuses_an_unclassified_workspace_path_before_fetching` passed at sign-off and asserts `fetched: false`. Gate B: `contract::cut_refuses_an_unauthorized_new_path` passed at sign-off. It asserts kind `unauthorized_path`, the path `tooling/a.txt`, `!has_ref(CUT_PR_REF)`, `!has_ref(CUT_RECORD)` and an empty cut temp directory. The direct-only control pair PASSes. |

### Observable Truths: Plan must-haves

| Plan | Truths | Status | Evidence (all named tests pass in both current suites) |
|------|--------|--------|------------------------------------------------------------------|
| 10-01 | 4 | 4 VERIFIED | Planning-only. 10-CONTEXT.md "Answered at the plan checkpoints" holds the owner's answers. The REQUIREMENTS.md PRCUT-05, PRCUT-09, CONF-01 and DIV-01 texts carry D-11..D-15 (read at lines 74, 112-120 and 124). ROADMAP SC2 and SC4 carry the amended wording (read through `roadmap.get-phase 10`). |
| 10-02 | 7 | 7 VERIFIED | `model::manifest::tests::shared_line_follows_the_same_rules`, `shared_overlapping_only_is_refused` and `shared_may_overlap_modified`; `model::tests::is_shared_is_false_for_a_personal_path`; `check::shared_covers_a_workspace_addition::rust`; `check::tests::shared_entry_under_a_builtin_is_redundant` and `shared_and_modified_entries_of_one_path_are_judged_apart`. |
| 10-03 | 9 | 9 VERIFIED | `cut::tests::audit_refuses_synthetic_personal_path`, `audit_lists_leaks_by_commit_then_byte_order` (backstop ordering truth: exact-order assertion), `contract::schema_files_match_their_pins`, `every_command_output_matches_its_schema`, `cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path` and `cut_keeps_a_base_file_at_a_personal_path`. |
| 10-04 | 6 | 6 VERIFIED | `cut::undeclared_workspace_path_refuses_first` (`::rust`, and its control), `contract::cut_refuses_an_unclassified_workspace_path_before_fetching`, `check::tests::unclassified_additions_skip_personal_only_and_shared` and `contract::cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref`. |
| 10-05 | 8 | 8 VERIFIED | `contract::cut_refuses_an_unauthorized_new_path`; `cut::shared::tests::*` (8 PASS, including `no_fork_point_on_the_first_parent_line_authorizes_nothing`); the fork-point pair, the direct-only pair, the V1 test and the three self-authorization refusals; and the three Phase 9 flow tests. |
| 10-06 | 7 | 7 VERIFIED | `contract::cut_run_twice_replaces_the_recorded_result`, `cut_refuses_an_unknown_record_version`, `cut_replaces_a_recorded_pr_branch_that_has_upstream_config` and `cut_repair_recovers_a_lost_acknowledgment_of_a_replace`; `cut::recut_replaces_the_recorded_result::rust`; the holder tests `cut_refuses_a_pr_branch_checked_out_elsewhere`, `_being_rebased`, `_being_bisected`, `_held_by_a_prunable_worktree` and `cut_refuses_a_holder_that_appears_after_prepare`; `cut::record::tests::a_written_record_parses_back`. `pr_branch_holder` (line 1318) covers checked out, rebasing, bisecting and prunable. WR-01 (update-refs stacks) lies outside the D-04 wording and was deferred by the operator. |
| 10-07 | 9 | 9 VERIFIED | `contract::cut_force_replaces_a_branch_and_keeps_a_backup`, `cut_force_writes_the_backup_in_the_publish_transaction`, `cut_force_lists_the_commits_it_discards`, `cut_refuses_a_pr_branch_checked_out_elsewhere_even_with_force`, `cut_refuses_an_unknown_record_version_even_with_force` and `cut_force_on_the_recorded_result_writes_no_backup`; `cut::backup::tests::*` (3); `cut_with_two_names_exits_with_usage`; `contract::cut_with_an_invalid_name_is_a_usage_error_before_the_repository_is_read`. |
| 10-08 | 5 | 5 VERIFIED | `cut::force_keeps_discarded_commits::rust` and its control; `rust::every_action_maps_to_a_wsx_command`; `cut::self_test::oracle`; `registry::rust_sides_not_enabled`. |
| 10-09 | 7 | 7 VERIFIED | `cut::scoped_and_unscoped_commits::rust`; `git::merge::tests::trial_pick_*` (6); `contract::cut_record_accounts_for_every_source_commit_since_the_fork`; `cut::record::tests::a_written_record_parses_back`. The backstop ordering truth: `contract::cut_json_lists_incomplete_commits_in_order`, `cut_record_lists_left_out_commits_in_order` and `cut_record_lists_landed_commits_in_order` pin exact-order vectors. `left_out()` sorts nothing. |
| 10-10 | 7 | 7 VERIFIED | `contract::cut_allow_incomplete_reports_the_reason_beside_each_left_out_commit` and `cut_allow_incomplete_without_a_gap_records_nothing`; `cut::record::tests::a_record_with_left_out_commits_parses_back`; the empty and whitespace CLI tests plus the VT, U+3000, U+00A0 and mixed cases (exit 2) and the three exit-3 controls, all PASS. The D-06 check at `src/cli/mod.rs` lines 594-607 runs before discovery. |
| 10-11 | 5 | 5 VERIFIED | `cut::tests::fidelity_refuses_synthetic_unexplained_path`, `cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force` and `fidelity_passes_a_synthetic_upstream_rename`; `git::replay::tests::renames_from_touched_paths_only`; `contract::cut_follows_an_upstream_rename_of_a_shared_file`. |
| 10-12 | 6 | 6 VERIFIED | `cut::report::tests::cut_doc_names_every_refusal_kind` passed. The host and pinned-container full suites passed at the verified commit, and the host dependency policy passed. |

**Score:** 84/84 truths verified (4 roadmap SCs + 80 plan truths). 0 FAILED, 0 PRESENT_BEHAVIOR_UNVERIFIED, 0 insufficient_spec, 0 overrides.

Backstop truths (10-03 and 10-09 ordering) need explicit evidence beyond presence. They rest on exact-equality order assertions at the production entry points, which pass at HEAD. The tests are executor-written, not held-out. The previous report records the same caveat, and nothing about it has changed.

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/cut/mod.rs` | Gate A, audit, Gate B, checks 1 and 2, preflight, force publish | VERIFIED | Read lines 426-860, 991-1083 and 1216-1335; every gate is called from `run()` |
| `src/cut/shared.rs` | Gate B authorization | VERIFIED | Called at line 708; 8 unit tests PASS |
| `src/cut/backup.rs` | backup name and stamp | VERIFIED | Used at line 805; 3 tests PASS |
| `src/cut/record.rs` | reason, left-out and landed lines; older records parse | VERIFIED | Record tests PASS |
| `src/cut/report.rs` | cut.v2 report and refusal kinds | VERIFIED | Schema tests and doc test PASS |
| `src/check/mod.rs` | `unclassified_additions` shared with `wsx check` | VERIFIED | Called at line 462 |
| `src/model/manifest.rs`, `src/model/mod.rs` | `shared` keyword, `is_shared` | VERIFIED | Manifest and model tests PASS |
| `src/cli/mod.rs`, `src/cli/commands.rs` | `--force`, `--allow-incomplete`, D-06 check | VERIFIED | Lines 590-607; CLI tests PASS |
| `src/git/merge.rs`, `src/git/replay.rs`, `src/git/transaction.rs`, `src/git/worktrees.rs` | trial pick, rename read, transaction abort/Drop, prunable flag | VERIFIED | Tests PASS; `Drop` aborts an unfinished transaction |
| `docs/json/cut.v2.schema.json`, `docs/cut.md` | v2 contract and guide | VERIFIED | Pin and doc tests PASS |
| `tests/harness/*`, `tests/cli.rs` | scenarios, contracts, controls | VERIFIED | Every named test PASS |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| `cut::run` | `check::unclassified_additions` | Gate A before sweep and fetch (line 462) | WIRED |
| `cut::run` | `preflight` → `pr_branch_holder`, `record::parse` | line 579 | WIRED |
| `cut::run` | `left_out` → `trial_pick` | check 1 before `TempWorktree::create` (lines 613-618) | WIRED |
| `cut::run` | `audit` → `guard::judged_paths` | line 702 | WIRED |
| `cut::run` | `shared::unauthorized_paths` | Gate B (line 708) | WIRED |
| `cut::run` | `unexplained` → `renamed_from_touched` | check 2 (line 725) | WIRED |
| `Publish::Force` | `backup::backup_name` + `RefUpdate::Create` | same transaction (lines 800-833) | WIRED |
| prepared transaction | `pr_branch_holder` re-check → `abort()` | lines 842-845 | WIRED |
| `run_cut` D-06 | `usage_error` before discovery | `src/cli/mod.rs` lines 594-607 | WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real data | Status |
|----------|------|--------|-----------|--------|
| cut.v2 success members (`replaced_tip`, `backup_ref`, `discarded`, `left_out`, `landed`, `incomplete_reason`) | report fields | assigned in `run()` (lines 951-967) from the publish, the backup name, `range_commits` and the record entries | yes | FLOWING |
| refusal members (`paths`, `commits`, `leaks`, `existing`, `worktree`) | `Refusal` variants | built from the gate results | yes | FLOWING |
| refusal `fix` | `Value::Null` (`src/cut/report.rs` line 550) | none | always null; the message carries the fix | STATIC (Info: nullable by schema, not a must-have) |

### Behavioral Spot-Checks

At sign-off these eight tests also ran individually with `--no-tests=fail` (logs under `target/gsd/10-reverify2-*.log`). Both current suites passed all eight.

| Behavior | Test | Result | Status |
|----------|------|--------|--------|
| Leak refuses, ref unchanged | `cut::tests::audit_refuses_synthetic_personal_path` | exit 0, 1 passed | PASS |
| Gate A before fetch | `contract::cut_refuses_an_unclassified_workspace_path_before_fetching` | exit 0, 1 passed | PASS |
| Gate B refuses, no ref | `contract::cut_refuses_an_unauthorized_new_path` | exit 0, 1 passed | PASS |
| Dropped commit refuses | `cut::scoped_and_unscoped_commits::rust` | exit 0, 1 passed | PASS |
| Existing PR branch refuses | `cut::existing_pr_branch_with_extra_commits::rust` | exit 0, 1 passed | PASS |
| `--force` keeps a backup | `cut::force_keeps_discarded_commits::rust` | exit 0, 1 passed | PASS |
| Check 2 has no override | `cut::tests::cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force` | exit 0, 1 passed | PASS |
| Holder beats `--force` | `contract::cut_refuses_a_pr_branch_checked_out_elsewhere_even_with_force` | exit 0, 1 passed | PASS |
| Full gate at the verified commit | `scripts/check.sh all` and `scripts/check-in-container.sh all` | each exit 0, 1,820 passed, 27 skipped | PASS |

### Probe Execution

No probes are declared in the plans or summaries, and the repository has no `scripts/*/tests/probe-*.sh`. Not applicable.

### Requirements Coverage

| Requirement | Source plans | Description | Status | Evidence |
|-------------|--------------|-------------|--------|----------|
| PRCUT-04 | 10-03, 10-12 | Post-replay raw-byte audit finds zero personal paths | SATISFIED | SC1 |
| PRCUT-05 | 10-01, 10-08, 10-09, 10-10, 10-11, 10-12 | Fidelity checks 1 and 2, with `--allow-incomplete` only for check 1 | SATISFIED | SC2 |
| PRCUT-08 | 10-01, 10-06, 10-07, 10-08, 10-12 | Existing PR branch refuses unless it is the recorded result; `--force` keeps a backup | SATISFIED | SC3 |
| PRCUT-09 | 10-01, 10-02, 10-04, 10-05, 10-12 | Gate A and Gate B, with no override | SATISFIED | SC4 |

All four IDs appear in plan frontmatter and have checked boxes and Complete traceability rows in REQUIREMENTS.md.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `src/cli/mod.rs` | 596-600 | WR-03 (open): the non-UTF-8 byte arm of the D-06 blank check is unreachable, because every byte it accepts is ASCII and an all-ASCII input is valid UTF-8. Confirmed by reading the code | Warning (advisory) | Dead code. No input gets a wrong verdict, and the 10-10 truth holds. Operator triage pending |
| `src/cli/mod.rs` | 594-601 | IN-08 (open): a reason made only of invisible non-`White_Space` chars (for example U+200B) passes D-06 | Info | D-06 and docs/cut.md line 183 are met as written; this is a judgment call |
| `src/cut/mod.rs` | 1886-1926 | IN-09 (open): the leak-order test duplicates the body of the leak test | Info | Test maintenance only |
| `10-REVIEW-DISPOSITION.md` | IN-01..IN-07 | still `open`, untriaged | Info | No finding contradicts a must-have |
| `src/cut/report.rs` | 550 | refusal `fix` is always null | Info | Allowed by the schema (`nullable_bytes`); the message carries the fix |
| `.planning/WINDOWS.md` | 24-26 | entries 7 and 8 are still `open` although the members are populated. Entry 9 (synthetic audit seam) is `open` by operator direction | Info | Stale tracking records |
| `10-UAT.md` | tests 12, 54 | end-to-end replay-time alteration coverage deferred with no tracking issue, unlike WR-01 (#82) | Info | Operator-scoped follow-up. SC1 is verified at the production audit boundary |

The debt-marker scan (`TBD|FIXME|XXX`) over every phase-modified source, test and doc file found nothing (grep exit 1). `TODO|HACK|todo!|unimplemented!` in the cut, CLI, check and manifest sources also found nothing (exit 1).

### Human Verification Required

None. WR-01, the previous sole item, was decided by the operator on 2026-12-14: deferred to denniyahhco/wsx#82 (confirmed OPEN through `gh issue view`, titled "Recognize stacked rebase holders in wsx cut"), with Phase 10 signed off. It is recorded in 10-REVIEW-DISPOSITION.md (row WR-01, `deferred`) and in 10-UAT.md test 58. UAT is complete: 55 passed, 3 skipped as deferred follow-ups, 0 issues, 0 pending.

### Gaps Summary

All 84 criteria and plan truths are verified. The large-discard change preserves the reporting contract and backup behavior. The operator-approved follow-ups remain recorded in the UAT and review disposition.

---

_Verified: 2026-12-14T18:16:27Z_
_Verifier: Codex GPT-6.2-sol (GSD verifier workflow, inline)_
