---
phase: "09"
slug: "pr-cut-replay"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-10"
---

# Phase 09 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from
> `09-RESEARCH.md` § Validation Architecture; the planner fills the per-task map.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest 0.9.148 through `scripts/check.sh`; harness binary `tests/harness/main.rs`; unit tests in `src/` |
| **Config file** | `scripts/check.sh` (fixed nextest options) |
| **Quick run command** | `scripts/check.sh test -E 'test(=cut::self_test::rust)'` (one named test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Recorded full-suite test runtime** | 592 s on the native host and 578 s in the pinned image after the cut repairs |

---

## Sampling Rate

- **After every task commit:** the task's named tests, one per command, chained with `&&`
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** `scripts/check.sh all` green; `scripts/check-in-container.sh` for CI parity
- **Max feedback latency:** not measured

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 09-01-01 | 01 | 1 | PRCUT-03, PRCUT-06 | T-09-01, T-09-02 | Tip::Blob comparator; observer on unknown object types | unit, RED first | `scripts/check.sh test -E 'test(=outcome::observe_reads_a_ref_that_points_at_a_blob)'` (+8 named tests in the plan's verify block) | new | ✅ green |
| 09-01-02 | 01 | 1 | PRCUT-03, PRCUT-06 | T-09-01, T-09-02 | allow_dirty reaching the oracle adapter, which has no override: reported as not implemented, never run as a plain cut | unit, pin with mutation | `scripts/check.sh test -E 'test(=rust::every_action_maps_to_a_wsx_command)'` (+2 named tests in the plan's verify block) | new | ✅ green |
| 09-02-01 | 02 | 1 | PRCUT-03, PRCUT-06 | T-09-03, T-09-04 | candidate selection (a ref under refs/wsx/cut/ hides a branch from workspace-branch inference) | unit, RED first | `scripts/check.sh test -E 'test(=model::tests::cut_recorded_branch_is_not_a_candidate)'` (+7 named tests in the plan's verify block) | new | ✅ green |
| 09-02-02 | 02 | 1 | PRCUT-03, PRCUT-06 | T-09-03, T-09-04 | model resolution with a leftover worktree registered | contract, pin with mutation | `scripts/check.sh test -E 'test(=contract::sync_refuses_a_missing_worktree_that_holds_the_workspace_branch)'` (+3 named tests in the plan's verify block) | new | ✅ green |
| 09-03-01 | 03 | 2 | PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-06, PRCUT-07 | T-09-06, T-09-07, T-09-08, T-09-09, T-09-10, T-09-11 | PR branch operand (option injection or a ref outside refs/heads/ through the name) | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_replays_the_branch_onto_the_fetched_base)'` (+14 named tests in the plan's verify block) | new | ✅ green |
| 09-03-02 | 03 | 2 | PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-06, PRCUT-07 | T-09-06, T-09-07, T-09-08, T-09-09, T-09-10, T-09-11 | partial or racing publish | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_conflicting_commit_and_creates_nothing)'` (+6 named tests in the plan's verify block) | new | ✅ green |
| 09-04-01 | 04 | 3 | PRCUT-01 | T-09-12, T-09-45 | default name derived from a hostile branch name | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_without_a_name_appends_pr_to_the_source_branch)'` (+9 named tests in the plan's verify block) | new | ✅ green |
| 09-04-02 | 04 | 3 | PRCUT-01 | T-09-12, T-09-45 | a cut aimed at the workspace, source or integration branch name | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_named_for_the_workspace_branch_is_a_usage_error)'` (+6 named tests in the plan's verify block) | new | ✅ green |
| 09-05-01 | 05 | 4 | PRCUT-06 | T-09-13, T-09-14 | uncommitted edits reaching the PR branch under --allow-dirty | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_with_allow_dirty_lists_the_dirty_paths_and_proceeds)'` (+6 named tests in the plan's verify block) | new | ✅ green |
| 09-05-02 | 05 | 4 | PRCUT-06 | T-09-13, T-09-14 | the source worktree changed by the cut | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_source_with_a_merge_in_progress)'` (+3 named tests in the plan's verify block) | new | ✅ green |
| 09-06-01 | 06 | 5 | PRCUT-02, PRCUT-03 | T-09-15, T-09-16, T-09-17, T-09-18 | a personal path reaching a PR commit | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_strips_personal_paths_from_a_mixed_commit)'` (+9 named tests in the plan's verify block) | new | ✅ green |
| 09-06-02 | 06 | 5 | PRCUT-02, PRCUT-03 | T-09-15, T-09-16, T-09-17, T-09-18 | pathspec magic or an option injected through a path name | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_drops_a_personal_only_commit)'` (+6 named tests in the plan's verify block) | new | ✅ green |
| 09-07-01 | 07 | 6 | PRCUT-01 | T-09-19, T-09-20 | content hidden in a merge commit silently lost or published | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_skips_a_merge_of_the_integration_branch)'` (+8 named tests in the plan's verify block) | new | ✅ green |
| 09-07-02 | 07 | 6 | PRCUT-01 | T-09-19, T-09-20 | merge-tree on a large history | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_merge_that_changes_a_cleanly_merged_file)'` (+7 named tests in the plan's verify block) | new | ✅ green |
| 09-08-01 | 08 | 7 | PRCUT-01 | T-09-21, T-09-22 | a scope value used as an option or a pattern; a lenient match publishing commits the caller did not mean | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_with_scope_replays_only_commits_of_that_scope)'` (+14 named tests and the full gate in the plan's verify block) | new | ✅ green |
| 09-09-01 | 09 | 8 | PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-07 | T-09-23, T-09-24, T-09-25 | replayed commits unsigned or signed by another key | contract, RED first | `scripts/check.sh test -E 'test(=contract::unscoped_cut_after_land_suggests_scope)'` (+8 named tests in the plan's verify block) | new | ✅ green |
| 09-09-02 | 09 | 8 | PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-07 | T-09-23, T-09-24, T-09-25 | a scenario enabled with its expectation weakened | scenario, pin with mutation | `scripts/check.sh test -E 'test(=cut::conflict_leaves_partial_pr_branch::rust)'` (+6 named tests in the plan's verify block) | exists, enabled | ✅ green |
| 09-09-03 | 09 | 8 | PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-07 | T-09-23, T-09-24, T-09-25 | an undefined base remote reaching the fetch | scenario, RED first | `scripts/check.sh test -E 'test(=cut::fork_layout::rust)'` (+4 named tests in the plan's verify block) | exists, enabled | ✅ green |
| 09-10-01 | 10 | 9 | PRCUT-02 | T-09-26, T-09-27, T-09-28 | personal content published under a shared name by rename or copy | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_rename_from_a_personal_path)'` (+7 named tests in the plan's verify block) | new | ✅ green |
| 09-10-02 | 10 | 9 | PRCUT-02 | T-09-26, T-09-27, T-09-28 | a personal file rewritten past the similarity threshold while moving | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_lists_changes_to_modified_paths)'` (+6 named tests in the plan's verify block) | new | ✅ green for the modified-path pin. The similarity limit is documented in docs/cut.md. |
| 09-11-01 | 11 | 10 | PRCUT-02 | T-09-29, T-09-30, T-09-31 | a hook rewriting or annotating replayed commits | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_keeps_the_message_under_a_rewriting_prepare_commit_msg_hook)'` (+7 named tests in the plan's verify block) | new | ✅ green on host Git 2.56.1 and pinned-image Git 2.56.0. See the older-Git caveat below. |
| 09-12-01 | 12 | 11 | PRCUT-02, PRCUT-03 | T-09-32, T-09-33 | a merge driver or rerere producing content the user did not review | contract, pin with mutation | `scripts/check.sh test -E 'test(=contract::cut_succeeds_when_a_merge_driver_resolves_the_conflict)'` (+5 named tests in the plan's verify block) | new | ✅ green |
| 09-12-02 | 12 | 11 | PRCUT-02, PRCUT-03 | T-09-32 | unexpected shared path during replay | contract and adapter with failing controls | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_followed_rename_when_a_new_personal_path_is_in_the_same_commit)'` plus the scoped controls in 09-12-SUMMARY.md | new | ✅ green for defensive evidence. Original disclosure scenario unverified (operator accepted 2026-12-12) |
| 09-13-01 | 13 | 12 | PRCUT-03, PRCUT-06 | T-09-34, T-09-35, T-09-36 | deleting a record that still marks a live PR branch | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_replaces_a_stale_record_of_the_same_name)'` (+7 named tests in the plan's verify block) | new | ✅ green |
| 09-13-02 | 13 | 12 | PRCUT-03, PRCUT-06 | T-09-34, T-09-35, T-09-36 | a crafted record blob read as a newer or malformed format | unit, RED first | `scripts/check.sh test -E 'test(=cut::record::tests::a_written_record_parses_back)'` (+5 named tests in the plan's verify block) | new | ✅ green |
| 09-14-01 | 14 | 13 | PRCUT-03 | T-09-37, T-09-38, T-09-39 | a running cut's worktree removed by another cut | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_removes_a_leftover_whose_owner_is_gone)'` (+6 named tests in the plan's verify block) | new | ✅ green |
| 09-14-02 | 14 | 13 | PRCUT-03 | T-09-37, T-09-38, T-09-39 | the sweep removing something outside the cut's directory, or the user's registrations | contract, RED first | `scripts/check.sh test -E 'test(=contract::cut_leaves_a_worktree_whose_owner_is_alive)'` (+5 named tests in the plan's verify block) | new | ✅ green |
| 09-15-01 | 15 | 14 | PRCUT-03, PRCUT-07 | T-09-40, T-09-41, T-09-42 | a partial PR branch after a failure mid-replay | contract, pin with mutation | `scripts/check.sh test -E 'test(=contract::cut_whose_second_commit_fails_to_sign_exits_6_and_creates_nothing)'` (+4 named tests in the plan's verify block) | new | ✅ green |
| 09-15-02 | 15 | 14 | PRCUT-03, PRCUT-07 | T-09-40, T-09-41, T-09-42 | a racing cut overwriting another's branch | unit, RED first | `scripts/check.sh test -E 'test(=cut::tests::a_cut_that_loses_the_publish_race_refuses_naming_the_branch)'` (+3 named tests in the plan's verify block) | new | ✅ green |
| 09-17-01 | 17 | 15 | PRCUT-02 | T-09-46, T-09-47 | a decision about the supported minimum git that is assumed or recorded wrongly | decision checkpoint, blocking-human | none: the owner answers | n/a | ✅ green. Operator decision recorded in DevFlow and 09-17-SUMMARY.md. |
| 09-17-02 | 17 | 15 | PRCUT-02 | T-09-46, T-09-47 | a git binary obtained for the run on 2.54 | evidence gates | `scripts/check.sh test -E 'test(=git::spawn::tests::git_2_54_is_accepted)'` (+3 gates in the plan's verify block: the evidence file, the recorded row, no source change) | exists | ✅ green for the decision evidence and minimum-version guard. Replay hooks on Git 2.54 remain unverified. |
| 09-16-01 | 16 | 16 | PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-06, PRCUT-07 | T-09-43, T-09-44 | documentation promising a guarantee the code does not pin | unit, pin with mutation | `scripts/check.sh test -E 'test(=cut::report::tests::cut_doc_names_every_refusal_kind)'` (+2 named tests in the plan's verify block) | new | ✅ green |
| 09-16-02 | 16 | 16 | PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-06, PRCUT-07 | T-09-43, T-09-44 | users trusting rename detection as complete | full gate | `scripts/check.sh all`, then `scripts/check-in-container.sh` | exists | ✅ green. Host and pinned-image gates passed. |

*Filled by the planner. The requirement-to-test map it starts from is `09-RESEARCH.md` § Phase Requirements → Test Map.*

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

### Requirement coverage after the cut repairs

The audit matched all 33 tasks across 17 plans and summaries. All 175 distinct named plan tests are present in current nextest discovery and passed in both recorded full-suite runs. Each full run passed 1,713 tests with 28 skipped. The tested tree was `c4f70415bb6aa973c6fa0186c28b6f8547990477`, and the audit confirmed that the diff to `98f99da` contains only planning files. A fresh focused run passed 147 tests. Format, Clippy, unused-dependency and dependency checks also passed.

| Requirement | Status | Representative automated evidence in [contract.rs](../../../tests/harness/contract.rs) |
|-------------|--------|--------------------|
| PRCUT-01 | Covered | `cut_replays_the_branch_onto_the_fetched_base` verifies the parent against the advanced remote integration tip. |
| PRCUT-02 | Covered within the recorded evidence scope | `cut_strips_personal_paths_from_a_mixed_commit` checks the published tree and replayed diff. The D-26 substitution and Git compatibility limits still apply. |
| PRCUT-03 | Covered | `cut_refuses_a_conflicting_commit_and_creates_nothing` checks conflict details, unchanged refs and source state, and temporary worktree cleanup. |
| PRCUT-06 | Covered | `cut_with_allow_dirty_lists_the_dirty_paths_and_proceeds` checks staged and unstaged paths and preserves the source checkout. The fetched-base test also checks that remote refs are unchanged. |
| PRCUT-07 | Covered | `cut_whose_cherry_pick_fails_outright_exits_6_with_gits_error` checks the Git diagnostic in both JSON and stderr and verifies that publication did not occur. |

The prior unverified backstops and behavior limits are recorded in [09-VERIFICATION.md](09-VERIFICATION.md). The Rust side of `scoped_and_unscoped_commits` is assigned to Phase 10.

---

## Wave 0 Requirements

- [x] `tests/harness/outcome.rs` — blob-aware `Tip` variant and object-type check in `observe()`
- [x] `tests/harness/action.rs`, `rust.rs`, `oracle.rs` — `allow_dirty` on `Action::Cut`
- [x] `src/cli/commands.rs` — optional operand and value flag in `CommandSpec`, with `tests/cli.rs` cases
- [x] `docs/json/cut.v1.schema.json` and its `SCHEMA_PINS` row (pin the blob only when the schema is final)
- [x] fixtures for the new scenarios (hook-installing repository, merge-driver config, failing-on-second-call signer, a required smudge filter that fails)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Hook silencing on the minimum git (2.54) | PRCUT-02 (D-25) | No git 2.54 is at hand: the host has 2.56.1 and the pinned image has 2.56.0 (measured 2026-12-10) | The owner decides at the checkpoint of 09-17: run the five hook tests of 09-11 under a git 2.54 the owner supplies (contract::cut_keeps_the_message_under_a_rewriting_prepare_commit_msg_hook, contract::a_plain_commit_runs_the_rewriting_hook, contract::cut_runs_no_replay_hooks_from_the_hooks_directory, contract::cut_runs_no_replay_hooks_defined_in_configuration, contract::cut_publish_still_runs_the_reference_transaction_hook), raise the minimum in a phase of its own, or keep 2.54 with the gap documented. 09-17 Task 2 appends the outcome to this cell. minimum-git outcome: denniyahh chose `raise-minimum` on 2026-12-12 for a separate phase to raise the minimum to Git 2.56, with all five tests passing on host Git 2.56.1, all five also passing on pinned-image Git 2.56.0 in 09-16, and hook silencing on Git 2.54 and 2.55 still unverified. |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [ ] Feedback latency measured
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** automated scope validated. The manual-only Git compatibility item and the unverified 09-12 scenario remain as recorded above.

## Validation Audit 2026-12-12

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
