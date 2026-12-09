---
phase: "8"
slug: "worktree-lifecycle"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-08"
---

# Phase 8 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from 08-RESEARCH.md § Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust libtest under cargo-nextest (pinned); harness binary `tests/harness/main.rs` |
| **Config file** | `scripts/check.sh` (always passes `--no-tests=fail`) |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module::name>)'` (one test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | unmeasured; measure before and after the #42 change (every in-process test re-executes once) |

---

## Sampling Rate

- **After every task commit:** the task's named tests, one `scripts/check.sh test -E 'test(=...)'` per test
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** `scripts/check.sh all` and `scripts/check-in-container.sh` green
- **Max feedback latency:** one named test run

---

## Per-Task Verification Map

Filled by the planner from 08-RESEARCH.md § Phase Requirements → Test Map; every subject test is paired with a negative control.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 08-01-T1 | 08-01 | 1 | #42 | T-08-01, T-08-02 | End-to-end "a runner's ceiling no longer stops a scrubbed test's discovery" | tracer (tdd); unit | scripts/check.sh test -E 'test(=NAME)' per name: git::testing::rerun_scrubbed_ignores_a_runner_ceiling, git::testing::a_runner_ceiling_stops_unscrubbed_discovery, git::testing::rerun_scrubbed_discovers_the_fixture_under_a_runner_git_dir, git::testing::a_runner_git_dir_redirects_unscrubbed_discovery; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-01-T2 | 08-01 | 1 | #42 | T-08-01, T-08-02 | A hostile global config changes discovery only for unscrubbed tests (control first) | auto (tdd); unit | scripts/check.sh test -E 'test(=NAME)' per name: git::testing::a_runner_global_safe_directory_admits_a_foreign_repo, git::testing::rerun_scrubbed_ignores_a_runner_global_config, git::testing::foreign_guard_changes_and_restores_the_owner; check.sh all | W0: the task adds its named tests | ✅ green |
| 08-02-T1 | 08-02 | 1 | #43, #44 | T-08-03, T-08-04 | End-to-end "pasting ForeignOwner's fix runs no substitution and trusts the exact path" | tracer (tdd); unit | scripts/check.sh test -E 'test(=NAME)' per name: git::quote::tests::foreign_owner_fix_does_not_run_a_substitution, git::quote::tests::unquoted_foreign_owner_fix_runs_a_substitution, git::tests::error_messages_name_their_cause, git::quote::tests::pasted_command_removes_a_ref_named_with_shell_syntax; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-02-T2 | 08-02 | 1 | #43, #44 | T-08-03, T-08-04 | Harness commits start no auto maintenance, and the plan-embedded controls turn it off | auto (tdd); unit | scripts/check.sh test -E 'test(=NAME)' per name: env::harness_commits_start_no_background_maintenance, env::auto_maintenance_is_visible_under_the_harness_env, env::hermetic_env_passes_only_the_harness_keys_and_llvm; check.sh all; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-03-T1 | 08-03 | 2 | WTREE-05 | T-08-05, T-08-06 | End-to-end "wsx check skips a branch recorded under refs/wsx/new/" | tracer (tdd); contract, unit | scripts/check.sh test -E 'test(=NAME)' per name: contract::check_skips_a_recorded_workspace_branch, contract::check_lists_an_unrecorded_second_candidate, model::tests::resolve_spawns_four_git_children_in_its_own_worktree, model::tests::candidates_sort_across_both_prefixes, contract::check_in_an_unconfigured_repo_checks_the_one_candidate; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-03-T2 | 08-03 | 2 | WTREE-05 | T-08-05, T-08-06 | The recorded set's edges, the lone recorded candidate, and the guard | auto (tdd); unit, contract | scripts/check.sh test -E 'test(=NAME)' per name: model::tests::recorded_personal_branch_is_not_a_candidate, model::tests::record_without_its_branch_changes_no_candidate, contract::check_with_its_only_candidate_recorded_finds_no_workspace_branch, contract::pre_push_refuses_a_personal_path_when_the_workspace_branch_has_a_record, contract::pre_push_passes_a_clean_push_when_the_workspace_branch_has_a_record; check.sh all | W0: the task adds its named tests | ✅ green |
| 08-04-T1 | 08-04 | 3 | WTREE-01, WTREE-02, WTREE-05, CONF-06 | T-08-07, T-08-08, T-08-09, T-08-10 | End-to-end "wsx new creates the branch, its worktree and its record" | tracer (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::new_creates_the_branch_its_worktree_and_its_record, contract::new_with_no_sync_fetches_and_merges_nothing, contract::new_continues_after_a_sync_refusal, contract::every_command_prints_one_json_object, contract::every_command_output_matches_its_schema, contract::a_command_without_a_pinned_schema_is_named; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-04-T2 | 08-04 | 3 | WTREE-01, WTREE-02, WTREE-05, CONF-06 | T-08-07, T-08-08, T-08-09, T-08-10 | wsx new refuses before creating anything | auto (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::new_refuses_a_workspace_with_only_builtins, contract::new_proceeds_with_one_tracked_personal_file, contract::new_refuses_the_workspace_branch, contract::new_refuses_a_stale_record, contract::new_refuses_an_occupied_worktree_path, contract::every_command_output_matches_its_schema; check.sh all; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-05-T1 | 08-05 | 4 | WTREE-01, WTREE-05 | T-08-11, T-08-12 | End-to-end "wsx new continues past a failed fetch and stops on every other sync error" | tracer (tdd); contract, unit | scripts/check.sh test -E 'test(=NAME)' per name: contract::new_continues_after_a_failed_fetch, contract::new_stops_when_sync_fails_otherwise, sync::tests::fetch_failed_is_only_the_fetch_child, contract::every_command_output_matches_its_schema; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-05-T2 | 08-05 | 4 | WTREE-01, WTREE-05 | T-08-11, T-08-12 | The recorded phase-worktree scenarios run wsx new | auto (tdd); harness | scripts/check.sh test -E 'test(=NAME)' per name: worktree::self_test::rust, worktree::no_gsd_repo::rust, worktree::fork_layout::rust, worktree::self_test::oracle, worktree::no_gsd_repo::oracle, worktree::fork_layout::oracle | W0: the task adds its named tests | ✅ green |
| 08-05-T3 | 08-05 | 4 | WTREE-01, WTREE-05 | T-08-11, T-08-12 | A new branch stays out of inference, and new rides through a held sync lock | auto (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::new_under_workspace_is_not_a_candidate, contract::new_branch_without_its_record_is_a_candidate, contract::new_continues_while_another_sync_holds_the_lock; check.sh all | W0: the task adds its named tests | ✅ green |
| 08-06-T1 | 08-06 | 5 | WTREE-03, WTREE-05, CONF-06 | T-08-13, T-08-14 | End-to-end "re-running wsx new reports the worktree and fast-forwards only an unstarted branch" | tracer (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::new_rerun_reports_the_existing_worktree, contract::new_rerun_fast_forwards_a_branch_without_own_commits, contract::new_rerun_leaves_a_started_branch, contract::new_rerun_reports_a_refused_fast_forward, contract::every_command_output_matches_its_schema; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-06-T2 | 08-06 | 5 | WTREE-03, WTREE-05, CONF-06 | T-08-13, T-08-14 | Attach an existing branch, record what has no record, and run the re-run scenario | auto (tdd); contract, harness | scripts/check.sh test -E 'test(=NAME)' per name: contract::new_attaches_an_existing_branch_without_a_worktree, contract::new_attaches_the_branch_not_a_same_named_tag, contract::new_records_an_existing_unrecorded_worktree, worktree::rerun_with_own_commits::rust, worktree::rerun_with_own_commits::oracle; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-06-T3 | 08-06 | 5 | WTREE-03, WTREE-05, CONF-06 | T-08-13, T-08-14 | Branch names are validated and used byte for byte | auto (tdd); cli, contract | scripts/check.sh test -E 'test(=NAME)' per name: new_with_an_empty_name_exits_with_usage, new_with_at_minus_one_exits_with_usage, new_with_head_exits_with_usage, new_with_a_dash_name_exits_with_usage, new_with_no_sync_twice_exits_with_usage, new_without_a_branch_exits_with_usage, contract::new_keeps_a_non_utf8_branch_name_byte_for_byte, contract::new_from_a_linked_worktree_uses_the_main_root; check.sh all; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-07-T1 | 08-07 | 6 | WTREE-03 | T-08-15, T-08-16, T-08-17 | End-to-end "wsx update merges the workspace branch into a started branch" over the extracted merge step | tracer (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::update_merges_the_workspace_branch_into_a_started_branch, contract::update_leaves_a_conflict_in_the_branch_worktree, contract::update_refuses_a_dirty_branch_worktree, contract::update_refuses_a_branch_worktree_mid_rebase, contract::update_refuses_a_branch_without_a_worktree, contract::every_command_prints_one_json_object, contract::every_command_output_matches_its_schema, contract::a_command_without_a_pinned_schema_is_named; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-07-T2 | 08-07 | 6 | WTREE-03 | T-08-15, T-08-16, T-08-17 | wsx update fast-forwards an unstarted branch and refuses names it must not touch | auto (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::update_fast_forwards_a_branch_without_own_commits, contract::update_of_an_up_to_date_branch_moves_nothing, contract::update_reads_only_the_branch_ref, contract::update_refuses_the_workspace_branch, contract::update_with_at_minus_one_is_a_usage_error; check.sh all; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-08-T1 | 08-08 | 7 | WTREE-06 | T-08-18, T-08-19 | End-to-end "wsx land merges a branch made before the last sync, and refuses one made from integration" | tracer (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::land_merges_a_branch_made_before_the_last_sync, contract::land_refuses_a_branch_made_from_the_integration_branch, contract::land_accepts_a_hand_made_branch_off_the_workspace, contract::every_command_prints_one_json_object, contract::every_command_output_matches_its_schema, contract::a_command_without_a_pinned_schema_is_named; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-08-T2 | 08-08 | 7 | WTREE-06 | T-08-18, T-08-19 | wsx land's dirty, conflict, empty and name edges | auto (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::land_of_a_branch_with_no_own_commits_moves_nothing, contract::land_reads_only_the_branch_ref, contract::land_refuses_the_integration_branch, contract::land_refuses_a_dirty_workspace_worktree, contract::land_leaves_a_conflict_in_the_workspace_worktree, contract::land_aborts_its_own_conflict_when_run_elsewhere, contract::land_accepts_a_criss_cross_branch_with_one_workspace_base, contract::land_with_at_minus_one_is_a_usage_error; check.sh all; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-09-T1 | 08-09 | 8 | WTREE-04 | T-08-20, T-08-27 | End-to-end "the landed check judges the branch's own changes by content" | tracer (tdd); unit | scripts/check.sh test -E 'test(=NAME)' per name: worktree::landed::tests::squash_beside_an_unlanded_workspace_change_merged_by_update_is_content, worktree::landed::tests::squash_beside_an_unlanded_workspace_change_at_the_fork_is_content, worktree::landed::tests::squash_after_a_fast_forward_update_is_content, worktree::landed::tests::a_merged_feature_branch_counts_as_the_branchs_own_change, worktree::landed::tests::squash_is_content, worktree::landed::tests::rebase_merge_is_content, worktree::landed::tests::nothing_landed_is_not_landed, worktree::landed::tests::half_landed_is_not_landed, worktree::landed::tests::only_personal_changes_are_no_changes; RED evidence; check.sh clippy | W0: the task adds its named tests | ✅ green |
| 08-09-T2 | 08-09 | 8 | WTREE-04 | T-08-20, T-08-27 | The landed check counts squash and rebase merges by patch-id | auto (tdd); unit | scripts/check.sh test -E 'test(=NAME)' per name: worktree::landed::tests::later_edit_after_squash_is_squash, worktree::landed::tests::far_edit_then_squash_is_squash, worktree::landed::tests::rebase_merge_then_far_edit_is_commits, worktree::landed::tests::far_edit_then_squash_after_update_is_squash, worktree::landed::tests::a_whitespace_only_difference_is_still_landed, worktree::landed::tests::near_edit_then_squash_is_not_landed, worktree::landed::tests::a_merged_feature_branch_counts_as_the_branchs_own_change, worktree::landed::tests::nothing_landed_is_not_landed, worktree::landed::tests::half_landed_is_not_landed; check.sh all; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-10-T1 | 08-10 | 9 | WTREE-04, WTREE-05 | T-08-21, T-08-22, T-08-23, T-08-28 | End-to-end "wsx rm removes a landed, recorded branch with its worktree and record" | tracer (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::rm_removes_a_landed_branch_its_worktree_and_its_record, contract::rm_refuses_an_unrecorded_branch, contract::rm_refuses_a_branch_not_merged_into_the_workspace, contract::rm_refuses_a_branch_whose_change_has_not_landed, contract::rm_reports_the_ignored_paths_it_removed, contract::every_command_prints_one_json_object, contract::every_command_output_matches_its_schema, contract::a_command_without_a_pinned_schema_is_named; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-10-T2 | 08-10 | 9 | WTREE-04, WTREE-05 | T-08-21, T-08-22, T-08-23, T-08-28 | wsx rm judges the branch's own changes end to end and never fetches | auto (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature, contract::rm_refuses_a_branch_whose_change_has_not_landed, contract::rm_removes_a_landed_branch_its_worktree_and_its_record; check.sh all | W0: the task adds its named tests | ✅ green |
| 08-11-T1 | 08-11 | 10 | WTREE-04, WTREE-05 | T-08-24, T-08-25, T-08-26 | End-to-end "wsx rm refuses a worktree holding untracked work, and the other states it must not touch" | tracer (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::rm_refuses_untracked_files, contract::rm_refuses_a_dirty_worktree, contract::rm_refuses_a_locked_worktree_even_with_force, contract::rm_refuses_a_branch_checked_out_in_the_main_worktree, contract::rm_refuses_the_workspace_branch_even_with_force, contract::rm_removes_a_stale_record, contract::rm_of_an_unknown_branch_refuses, contract::every_command_output_matches_its_schema; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-11-T2 | 08-11 | 10 | WTREE-04, WTREE-05 | T-08-24, T-08-25, T-08-26 | --force removes and prints what it discards | auto (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::rm_force_lists_discarded_paths_in_byte_order, contract::rm_force_lists_discarded_commits_newest_first, contract::rm_force_lists_only_the_branchs_own_unlanded_paths, contract::rm_force_removes_an_unlanded_branch, contract::rm_force_removes_an_unrecorded_branch, contract::rm_force_on_a_landed_branch_discards_nothing, contract::rm_refuses_a_locked_worktree_even_with_force, contract::rm_refuses_a_dirty_worktree; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-11-T3 | 08-11 | 10 | WTREE-04, WTREE-05 | T-08-24, T-08-25, T-08-26 | The rm-after-squash-merge scenario runs wsx rm with its record (D-26), the commands are documented, and the gate passes in the pinned container | auto; harness | scripts/check.sh test -E 'test(=NAME)' per name: worktree::rm_after_squash_merge::rust; check.sh all; check-in-container.sh all; docs rg gate | W0: the task adds its named tests | ✅ green |
| 08-12-T1 | 08-12 | 11 | WTREE-04 | see 08-12-PLAN threat model | wsx rm from inside the branch's own worktree removes the branch and its record | tracer (tdd); contract, unit | scripts/check.sh test -E 'test(=NAME)' per name: contract::rm_removes_a_landed_branch_from_inside_its_own_worktree, contract::rm_removes_a_landed_branch_its_worktree_and_its_record, git::merge::tests::delete_ref_leaves_a_ref_that_moved_since_it_was_read, contract::rm_removes_a_stale_record; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-12-T2 | 08-12 | 11 | WTREE-04 | see 08-12-PLAN threat model | The record moves with a fast-forward of an unstarted branch, never for a started one | auto (tdd); contract, unit | scripts/check.sh test -E 'test(=NAME)' per name: contract::rm_removes_a_squash_landed_branch_after_a_fast_forward_update_over_a_workspace_commit, contract::update_moves_the_record_to_the_workspace_tip_and_logs_why, contract::new_rerun_moves_the_record_to_the_tip_it_fast_forwards_to, contract::new_rerun_records_an_unrecorded_branch_at_the_tip_it_fast_forwards_to, contract::update_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand, contract::new_rerun_keeps_the_record_of_a_started_branch_merged_into_the_workspace_by_hand, contract::update_writes_no_record_for_an_unrecorded_branch; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-12-T3 | 08-12 | 11 | WTREE-04 | see 08-12-PLAN threat model | Record move documented; gate on host and in pinned container | auto; docs, gate | check.sh all; check-in-container.sh all; docs rg gate | n/a (gate task) | ✅ green |
| 08-13-T1 | 08-13 | 12 | WTREE-04 | see 08-13-PLAN threat model | wsx rm refuses an unlanded change after land then update | tracer (tdd); unit, contract | scripts/check.sh test -E 'test(=NAME)' per name: worktree::landed::tests::a_change_landed_in_the_workspace_before_an_update_merge_is_not_landed, worktree::landed::tests::squash_of_a_change_landed_in_the_workspace_before_an_update_merge_is_content, worktree::landed::tests::a_landed_change_under_a_later_personal_commit_and_an_update_merge_is_not_landed, contract::update_merges_a_branch_the_workspace_already_contains, contract::rm_refuses_a_branch_whose_update_merge_is_not_in_the_workspace, contract::rm_refuses_an_unlanded_change_after_land_update_and_land, contract::rm_removes_a_squash_landed_branch_after_land_update_and_land, contract::rm_names_only_its_own_path_beside_a_branch_cut_from_the_same_workspace_commit, contract::rm_removes_a_squash_landed_branch_beside_a_branch_cut_from_the_same_workspace_commit; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-13-T2 | 08-13 | 12 | WTREE-04 | see 08-13-PLAN threat model | A wsx new re-run leaves a recorded branch whose tip is not its record; rm still judges it | auto (tdd); contract | scripts/check.sh test -E 'test(=NAME)' per name: contract::new_rerun_leaves_a_branch_the_workspace_already_contains, contract::rm_refuses_an_unlanded_change_after_land_and_a_new_rerun, contract::rm_removes_a_squash_landed_branch_after_land_and_a_new_rerun; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-13-T3 | 08-13 | 12 | WTREE-04 | see 08-13-PLAN threat model | Started-branch rule documented; gate on host and in pinned container | auto; docs, gate | check.sh all; check-in-container.sh all; docs rg gate | n/a (gate task) | ✅ green |
| 08-14-T1 | 08-14 | 13 | WTREE-04 | see 08-14-PLAN threat model | wsx rm refuses when only the later of two landed changes is squash-landed | tracer (tdd); unit, contract | scripts/check.sh test -E 'test(=NAME)' per name: worktree::landed::tests::squash_of_only_the_change_after_a_land_and_an_update_is_not_landed, worktree::landed::tests::squash_after_an_update_over_a_workspace_edit_and_a_land_is_squash, worktree::landed::tests::squash_of_both_changes_around_a_land_and_an_update_is_content, contract::rm_refuses_an_earlier_change_when_only_a_later_one_is_squash_landed, contract::rm_removes_a_branch_whose_earlier_and_later_changes_are_squash_landed; RED evidence | W0: the task adds its named tests | ✅ green |
| 08-14-T2 | 08-14 | 13 | WTREE-04 | see 08-14-PLAN threat model | Squash base documented; gate on host and in pinned container | auto; docs, gate | check.sh all; check-in-container.sh all; docs rg gate | n/a (gate task) | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] #42 scrub change lands first (D-01), with its controls
- [x] `CommandSpec` flags field + contract literal update before any command test
- [x] Shared merge step extracted from sync with sync's suite green before and after (refactor proof)
- [x] D-16/D-22 landed-check fixture builder reused by the landed tests; every commit with `-c maintenance.auto=false` (#43)

---

## Manual-Only Verifications

All phase behaviors have automated verification.

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency within one named test run
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** validated 2026-12-09 by /gsd-validate-phase 8 after the 08-12..08-14 gap closures (all 146 mapped tests across plans 08-01..08-14 exist in `cargo nextest list` and passed in one targeted run: 146 run, 146 passed, run count equal to name count)

## Validation Audit 2026-12-09

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
