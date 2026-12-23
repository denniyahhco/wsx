---
phase: "12"
slug: "workspace-initialization"
status: validated
nyquist_compliant: true
wave_0_complete: true
validated: "2026-12-23"
validated_at_commit: "c5efeae8b8c8616a720c0b9caef41a5df73cc78f"
created: "2026-12-18"
---

# Phase 12 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from
> 12-RESEARCH.md §Validation Architecture; the per-task map is filled from the plans' `<verify>` commands.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest (unit tests in `src/`, `tests/harness`, `tests/cli.rs`, `tests/if02_scan.rs`) |
| **Config file** | `scripts/check.sh` (always `--no-tests=fail`) |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module>::<name>)'` (one test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | 37m pinned container and 45m host for nextest at c5efeae |

---

## Sampling Rate

- **After every task commit:** the named tests the task touches, one command each
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** `scripts/check.sh all` and `scripts/check-in-container.sh all` green
- **Max feedback latency:** 60 seconds per named test

---

## Per-Task Verification Map

Each test name runs as `scripts/check.sh test -E 'test(=NAME)'`, one command per name chained with `&&` (CLAUDE.md trap). Names and commands are copied from each plan's `<verify>`.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 12-01-T1 | 12-01 | 1 | INIT-01, INIT-02 | T-12-01, T-12-02, T-12-03, T-12-04 | Preview reads objects only, its proposal round-trips, check::evaluate judges it | harness (tracer) | `init::preview_lists_every_difference`, `fixture::uninitialized_preset_has_no_manifest_or_keys` | ✅ | ✅ green |
| 12-01-T2 | 12-01 | 1 | INIT-01 (D-16; IF-01, IF-02) | T-12-SC | init.v1 pinned and validated; every every-command gate counts init; init reads no agent file | contract, scenario | `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema`, `contract::init_schema_rejects_malformed_outcomes`, `registry::every_command_runs_in_a_repo_without_agent_files`, `init_scenarios::init_no_gsd_repo::rust` | ✅ | ✅ green |
| 12-01-T3 | 12-01 | 1 | INIT-01, INIT-02 | T-12-02, T-12-03 | Preview writes nothing and takes no lock; only init repeats its repeatable flags; proposal round trip | harness, cli, proptest | `init::preview_writes_nothing`, `init_repeats_only_its_repeatable_flags`, `init::propose::tests::proposal_round_trips` | ✅ | ✅ green |
| 12-04-T1 | 12-04 | 1 | INIT-03 | T-12-10, T-12-11 | wsx keys written only under the config lock; conflicts and a held lock refuse before any write | unit, harness regression | `git::config::tests::workspace_keys_write_only_the_missing_ones`, `git::config::tests::workspace_keys_conflict_names_scope_and_origin`, `git::config::tests::workspace_keys_refuse_a_held_lock`, `git::config::tests::workspace_keys_classify_without_locking`, `install_hooks::registration_respects_exact_keys_and_origins`, `install_hooks::registration_serializes_and_rolls_back` | ✅ | ✅ green |
| 12-04-T2 | 12-04 | 1 | INIT-03 | T-12-12 | A sweep touches only its own root; cut unchanged | unit, contract regression | `git::temp_worktree::tests::sweep_touches_only_its_own_root`, `cut::tests::a_panic_between_two_replays_removes_the_worktree_and_writes_no_ref`, `contract::an_interrupted_cut_writes_no_ref_and_the_next_cut_sweeps_its_worktree`, `contract::cut_removes_a_leftover_whose_owner_is_gone`, `contract::cut_removes_a_leftover_whose_lock_is_free` | ✅ | ✅ green |
| 12-04-T3 | 12-04 | 1 | INIT-03 | T-12-27 | Path-scoped commit keeps every other change; pathspecs literal; hook rejection carries git stderr | unit | `git::commit::tests::commit_only_keeps_other_staged_changes`, `git::commit::tests::commit_staged_records_the_message`, `git::commit::tests::rejected_commit_carries_the_hook_message`, `git::commit::tests::index_has_path_matches_one_literal_path` | ✅ | ✅ green |
| 12-02-T1 | 12-02 | 2 | INIT-01 | T-12-07 | Each setting carries its true source; ambiguous inputs stop with the right class; no fetch | unit, harness | `model::tests::init_settings_report_their_sources`, `init::two_candidates_need_workspace_flag`, `init::remote_prefixed_base_ref_is_a_usage_error`, `init::missing_integration_ref_fails_without_fetching` | ✅ | ✅ green |
| 12-02-T2 | 12-02 | 2 | INIT-01 | T-12-06 | next never suggests a command that cannot run; hook problems are information only | harness | `init::preview_with_no_differences`, `init::unmerged_integration_names_a_plain_merge`, `init::hook_problems_do_not_block_a_ready_preview`, `init::unresolved_remote_is_shown_and_not_written` | ✅ | ✅ green |
| 12-03-T1 | 12-03 | 2 | INIT-02 | T-12-08, T-12-09 | RED: the five tests of rules 12-01 lacks fail on assertions against 12-01's code | tdd red evidence | gsd_run check tdd-red-evidence .gsd/tdd-evidence/12-03/red.json (command, not a test name) | ✅ | ✅ green |
| 12-03-T2 | 12-03 | 2 | INIT-02 | T-12-08, T-12-09 | D-08 redundant, overlap and covers-nothing, shared entries and the size limit refuse, all in one report | unit, regression | `init::propose::tests::nested_and_duplicate_declarations_are_redundant`, `init::propose::tests::declaration_covering_nothing_is_invalid`, `init::propose::tests::shared_entry_is_refused`, `init::propose::tests::oversized_proposal_is_invalid`, `init::propose::tests::invalid_declarations_are_all_reported`, `init::propose::tests::proposal_round_trips`, `init::preview_lists_every_difference` | ✅ | ✅ green |
| 12-03-T3 | 12-03 | 2 | INIT-02 | T-12-08 | Rules 12-01 delivers stay guarded; over arbitrary entries, what init accepts check accepts | unit guard, proptest (each proved by a recorded mutation) | `init::propose::tests::modified_must_equal_a_changed_path`, `init::propose::tests::only_hiding_a_shared_path_is_refused`, `init::propose::tests::empty_declarations_give_an_empty_proposal`, `init::propose::tests::accepted_proposal_passes_check_evaluate` | ✅ | ✅ green |
| 12-05-T1 | 12-05 | 3 | INIT-02 | T-12-14 | Presets match names only and never propose a shared name; IF-02 scan green | unit, harness, scan | `init::presets::tests::presets_skip_names_on_integration`, `init::presets::tests::presets_match_top_level_names_only`, `init::preset_proposes_only_absent_names`, `real_tree_reads_no_agent_file` | ✅ | ✅ green |
| 12-05-T2 | 12-05 | 3 | INIT-02 | T-12-13 | An edited manifest is judged line by line; shared lines refused | unit, harness, cli | `init::propose::tests::manifest_file_lines_are_judged_one_by_one`, `init::edited_manifest_round_trips_to_ready`, `init_manifest_excludes_declaration_flags` | ✅ | ✅ green |
| 12-06-T1 | 12-06 | 4 | INIT-03 | T-12-15 | Apply refuses unready, conflicting or locked states with nothing written | harness, contract regression | `init::apply_with_dry_run_is_a_usage_error`, `init::apply_refuses_what_the_preview_does_not_accept`, `init::ready_preview_names_the_apply_command`, `contract::every_command_output_matches_its_schema` | ✅ | ✅ green |
| 12-06-T2 | 12-06 | 4 | INIT-03 | T-12-15, T-12-16, T-12-17 | Verified commit, old-value ref transaction, keys only after the commit | harness, contract regression | `init::apply_without_checkout_uses_a_temp_worktree`, `contract::cut_removes_a_leftover_whose_lock_is_free` | ✅ | ✅ green |
| 12-07-T1 | 12-07 | 5 | INIT-03 | T-12-18, T-12-19 | Holder commit preserves every user change; unsafe holder states refuse | harness, unit | `init::apply_preserves_staged_and_working_changes`, `init::operation_in_progress_refuses_apply`, `init::existing_worktree_manifest_refuses`, `init::branch_checked_out_twice_keeps_the_existing_refusal`, `git::worktrees::tests::bisect_in_progress_reads_the_worktrees_own_marker` | ✅ | ✅ green |
| 12-07-T2 | 12-07 | 5 | INIT-03 | T-12-20, T-12-28 | A rejected commit leaves no trace; a rewrite blocks the key write; a race is told from a rewrite | harness, unit | `init::rejecting_hook_leaves_no_trace`, `init::rewriting_hook_blocks_the_config_write`, `init::apply::tests::verify_commit_tells_a_race_from_a_rewrite` | ✅ | ✅ green |
| 12-08-T1 | 12-08 | 6 | INIT-03 | T-12-21, T-12-15 | A branch moved mid-apply refuses on both commit paths; a move inside the holder window is caught after the commit (D-28); a branch checked out after prepare aborts the transaction | unit (injection) | `init::apply::tests::moved_workspace_refuses_publish`, `init::apply::tests::moved_holder_branch_refuses_commit`, `init::apply::tests::checked_out_after_prepare_refuses_publish`, `init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit` | ✅ | ✅ green |
| 12-08-T2 | 12-08 | 6 | INIT-03 | T-12-21 | No second commit; missing keys completed; unresolved remotes never count; legacy manifest refused | harness | `init::second_apply_is_already_initialized`, `init::interrupted_apply_completes_missing_keys`, `init::existing_manifest_problems_are_reported_not_blocking`, `init::legacy_manifest_refuses` | ✅ | ✅ green |
| 12-08-T3 | 12-08 | 6 | INIT-03 | T-12-22 | Key conflicts from every scope stop preview and apply (initialized tip included); a late lock is recoverable | harness | `init::config_conflict_refuses_before_writing`, `init::locked_config_then_rerun_completes_keys`, `init::preview_writes_nothing` | ✅ | ✅ green |
| 12-09-T1 | 12-09 | 6 | INIT-04 | T-12-23, T-12-29 | After init the guards refuse a personal push and a personal-path commit on the integration branch, with controls | harness end to end | `init_flows::fork_layout_end_to_end`, `init_flows::single_remote_end_to_end` | ✅ | ✅ green |
| 12-09-T2 | 12-09 | 6 | INIT-04 | — | The manifest commit is signed on both commit paths | harness | `init_flows::apply_commit_is_signed` | ✅ | ✅ green |
| 12-10-T1 | 12-10 | 7 | INIT-02, INIT-03 | T-12-24 | Published docs link init, give the D-28 holder-window recovery and carry no private detail | doc gates | git diff --check and the grep counts in the plan (commands, not test names) | n/a: docs | ✅ green |
| 12-10-T2 | 12-10 | 7 | INIT-02, INIT-03 | — | Every reachable outcome validated; docs cannot drift from the schema kinds; Git-compatibility lane | contract, cli | `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema`, `contract::init_doc_names_every_refusal_kind`, `git_compatibility_refuses_before_effects` | ✅ | ✅ green |
| 12-11-T1 | 12-11 | 8 | INIT-04 | T-12-25, T-12-26 | Real-repository previews leave identical snapshots | manual evidence (script) | bash -n, the verdict count and the cmp loop in the plan (commands) | n/a: D-18 evidence, never a test | ✅ green |
| 12-11-T2 | 12-11 | 8 | INIT-04 | T-12-SC | Phase gate locally and in the pinned container | gate | scripts/check.sh all; scripts/check.sh deps; scripts/check-in-container.sh all (three separate commands) | ✅ | ✅ green |
| 12-12-T* | 12-12 | 1 | INIT-01, INIT-03 | CR-03 | A protected workspace branch refuses `workspace_protected` before any write | unit, harness | `model::tests::resolve_init_refuses_a_protected_workspace_branch`, `init::protected_workspace_branch_refuses`, `exit::tests::every_model_error_has_its_class`, `exit::tests::exit_codes_doc_lists_every_class_and_kind` | ✅ | ✅ green |
| 12-13-T* | 12-13 | 2 | INIT-01, INIT-03 | CR-01, WR-01 | Integration ancestry read every preview; unmerged blocks ready and apply; keys_missing names its next command | harness, contract | `init::declared_unmerged_integration_is_not_ready`, `init::existing_manifest_reports_an_unmerged_integration`, `init::keys_missing_names_the_apply_command`, `init::unmerged_integration_names_a_plain_merge`, `init::existing_manifest_problems_are_reported_not_blocking`, `contract::every_command_output_matches_its_schema`, `contract::init_doc_names_every_refusal_kind` | ✅ | ✅ green |
| 12-14-T* | 12-14 | 3 | INIT-03 | CR-02 | A hook that edits `.wsx.conf` and rejects gives `commit_failed` with its stderr and leaves no trace | unit, harness | `git::commit::tests::force_unstage_removes_an_entry_the_file_no_longer_matches`, `git::commit::tests::staged_blob_reads_one_literal_entry`, `init::apply::tests::restaged_manifest_is_left_and_named`, `init::fixing_hook_that_rejects_leaves_no_trace`, `init::replacing_hook_that_rejects_leaves_its_file_named`, `init::rejecting_hook_leaves_no_trace` | ✅ | ✅ green |
| 12-15-T* | 12-15 | 4 | INIT-03 | WR-05 | A holder switch before or inside the window refuses `holder_switched` naming the branch committed to; no key | unit (injection) | `init::apply::tests::holder_switch_before_commit_refuses`, `init::apply::tests::holder_switch_inside_the_window_names_the_branch_committed_to`, `init::apply::tests::holder_switch_and_back_inside_the_window_writes_no_key`, `init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit`, `init::apply::tests::verify_commit_tells_a_race_from_a_rewrite`, `contract::init_doc_names_every_refusal_kind` | ✅ | ✅ green (post-commit switch: see 12-20) |
| 12-16-T* | 12-16 | 5 | INIT-02, INIT-03 | D-29 | Declaration flags differing from the tip manifest refuse `manifest_differs`; order and comments ignored | unit, harness | `init::propose::tests::difference_compares_entry_sets`, `init::differing_declarations_on_a_manifest_tip_refuse`, `init::manifest_comparison_ignores_order_and_comments`, `init::interrupted_apply_completes_missing_keys`, `init::rewriting_hook_blocks_the_config_write` | ✅ | ✅ green |
| 12-17-T* | 12-17 | 6 | INIT-03 | D-31 | A flagless rerun on a manifest init did not write needs `--accept-existing-manifest` | unit, harness, cli | `git::reads::tests::path_added_by_follows_first_parents`, `init::flagless_rerun_needs_explicit_acceptance`, `init::unconfirmed_manifest_names_its_commit`, `init::unconfirmed_manifest_keeps_the_merge_first`, `init::accept_flag_without_a_manifest_is_a_usage_error`, `init_accept_existing_manifest_excludes_declaration_flags` | ✅ | ✅ green |
| 12-18-T* | 12-18 | 7 | INIT-02 | D-30 | Agents preset proposes `.claude`/`.codex`; the IF-02 allowance stays narrow | unit, harness, scan | `init::agents_preset_proposes_agent_directories`, `init::preset_proposes_only_absent_names`, `agents_preset_allowance_is_narrow`, `each_forbidden_name_trips_the_scan`, `real_tree_reads_no_agent_file` | ✅ | ✅ green |
| 12-19-T* | 12-19 | 8 | INIT-04 | T-12-25 | Gap-closure real-repo previews identical; end-to-end flows green | manual evidence, harness | `init_flows::fork_layout_end_to_end`, `init_flows::single_remote_end_to_end`, `init_flows::apply_commit_is_signed`; evidence/gap-closure cmp (D-18) | ✅ | ✅ green |
| 12-20-T* | 12-20 | 1 | INIT-03 | CR-04, T-12-53..T-12-57 | A post-commit holder switch with a verified workspace ref ends `applied`; a refusal names a commit only through the identity gates; no-commit cases give reflog/history advice | unit (injection), harness, contract | `init::apply::tests::holder_switch_after_the_commit_writes_the_keys`, `init::post_commit_switch_still_applies`, `init::apply::tests::move_then_switch_after_the_commit_names_init_commit`, `init::apply::tests::holder_switch_after_a_switch_names_no_commit`, `init::apply::tests::hook_changed_commit_then_switch_names_the_workspace_commit`, `init::apply::tests::committing_hook_after_the_commit_names_no_commit`, `init::apply::tests::switch_and_foreign_move_names_the_holder_commit`, `init::apply::tests::detached_holder_is_a_switch_at_either_read`, `contract::init_doc_names_every_refusal_kind` | ✅ | ✅ green (WR-10 closed by 12-21) |
| 12-21-T* | 12-21 | 1 | INIT-03 | WR-10, WR-11, WR-12, T-12-62..T-12-66 | A holder-path commit is named only with this run's evidence (the HEAD reflog until 12-23, now the `Wsx-Init-Run` message line, D-34); no-commit verdicts claim only what init read; init.v1 `refusal.committed` typed per kind and re-pinned | unit (injection), harness, contract | `init::apply::tests::reset_then_switch_to_a_copied_manifest_names_no_commit`, `init::apply::tests::reset_onto_a_copied_commit_names_no_commit`, `init::apply::tests::holder_commit_without_a_reflog_names_this_runs_commit` (12-23 reversed the expectation under D-34), `init::post_commit_reset_to_a_copied_manifest_names_no_commit`, `init::apply::tests::made_by_this_run_needs_this_runs_line` (12-23 replaced the reflog-count and reflog-action tests and removed the two `head_log` tests under D-34), `init::apply::tests::reset_onto_develop_after_the_commit_claims_no_location`, `init::apply::tests::pre_commit_switch_claims_nothing_about_the_branch_tip`, `init::apply::tests::reset_after_the_commit_claims_no_switch`, `init::apply::tests::move_and_rewriting_hook_names_init_commit`, `init::report::tests::committed_is_a_boolean_only_where_git_may_have_committed`, `contract::init_schema_rejects_malformed_outcomes`, `contract::every_command_output_matches_its_schema`, `contract::schema_files_match_their_pins`, `contract::init_doc_names_every_refusal_kind` | ✅ | ✅ green (CR-05 closed by 12-22) |
| 12-22-T* | 12-22 | 1 | INIT-03 | CR-05, WR-13, IN-17, D-33 | A copied manifest commit is never named as init's, also when it is reachable through a branch log in HEAD's place; with no HEAD log, init's own commit is still named. The D-33 reflog-action mechanism behind this row was replaced by 12-23 (D-34), which supersedes its truths 1, 4 (part), 5 (part) and 6 | unit (injection), harness, contract | `init::apply::tests::branch_log_read_as_head_log_names_no_commit`, `init::linked_holder_without_reflogs_names_no_copied_commit`, `init::apply::tests::made_by_this_run_needs_this_runs_line`, `init::apply::tests::both_commit_paths_carry_this_runs_line`, `init::apply::tests::holder_without_a_head_reflog_names_this_runs_commit`, `init::apply::tests::holder_commit_without_a_reflog_names_this_runs_commit`, `contract::init_doc_names_every_refusal_kind` (12-23 removed `made_by_this_run_needs_this_runs_action`, `holder_commit_is_logged_with_this_runs_action`, `commit_only_logs_the_given_reflog_action`, `head_log_reads_the_branch_log_without_a_head_log` and `holder_commit_without_a_reflog_names_no_commit`; the names here are their D-34 replacements) | ✅ | ✅ green (truth 4 fail-safe list covered by 12-23) |
| 12-23-T1 | 12-23 | 1 | INIT-03 | IN-22, D-34, T-12-75..T-12-80 | Every manifest commit carries this run's `Wsx-Init-Run` line on both commit paths; a commit is named as init's only when its own message, read past replace refs, carries that exact line; a hook's cherry-pick of a pre-run copy or of an earlier run's commit is never named; with no reflogs init still names its own commit | unit (injection), harness (real hooks), tdd red evidence | `init::post_commit_cherry_pick_of_a_copy_names_no_commit`, `init::post_commit_cherry_pick_of_an_earlier_run_names_no_commit`, `init::apply::tests::holder_commit_without_a_reflog_names_this_runs_commit`, `init::apply::tests::both_commit_paths_carry_this_runs_line`, `init::apply::tests::made_by_this_run_needs_this_runs_line`, `git::commit::tests::commit_message_reads_the_raw_message`, `init::apply::tests::branch_log_read_as_head_log_names_no_commit`, `init::linked_holder_without_reflogs_names_no_copied_commit`, `init::apply::tests::reset_then_switch_to_a_copied_manifest_names_no_commit`, `init::post_commit_reset_to_a_copied_manifest_names_no_commit`, `init::post_commit_switch_still_applies`, `init::rewriting_hook_blocks_the_config_write`, `contract::every_command_output_matches_its_schema` | ✅ | ✅ green |
| 12-23-T2 | 12-23 | 1 | INIT-01 | WR-07, D-35 | With `wsx.protectedBranches` unset, no cached remote HEAD and the workspace branch present on the base remote, preview and apply refuse `workspace_may_be_default` (exit 4) with nothing written; each of the three conditions has a control | unit, harness, tdd red evidence | `init::workspace_on_a_remote_without_a_cached_head_refuses`, `model::tests::resolve_init_refuses_a_workspace_branch_that_may_be_the_remote_default`, `model::tests::resolve_init_refuses_a_protected_workspace_branch`, `init::protected_workspace_branch_refuses`, `exit::tests::every_model_error_has_its_class`, `exit::tests::exit_codes_doc_lists_every_class_and_kind` | ✅ | ✅ green |
| 12-23-T3 | 12-23 | 1 | INIT-03 | D-34 (12-22 truth 4 fail-safe list) | After a post-commit switch that moves the workspace branch back, a message hook that drops the run line gives `holder_switched` with a null commit; a subject edit that keeps the line, an expired reflog and an unreadable `logs/HEAD` each still name init's commit | harness (real hooks), doc gate | `init::run_line_dropped_by_a_message_hook_names_no_commit`, `init::subject_edit_or_reflog_loss_still_names_init_commit`, `contract::init_doc_names_every_refusal_kind` | ✅ | ✅ green |
| Q-261221-g11 | quick 261221-g11 | 1 | INIT-01, INIT-03 | D-36, WR-17 (#114), WR-18, IN-28, IN-23 (#115), T-12-83..T-12-86 | With `wsx.protectedBranches` unset, a cached remote HEAD that names the workspace branch refuses `workspace_may_be_default` even when its target is missing, with nothing written; the advice says the key must list the remote's default branch; the `Wsx-Init-Run` id is 16 random bytes as hex, and a failed or short random read fails with `io` before any commit | unit, harness, tdd red evidence | `model::tests::resolve_init_refuses_a_workspace_branch_a_dangling_remote_head_names`, `init::workspace_named_by_a_dangling_remote_head_refuses`, `model::tests::resolve_init_refuses_a_workspace_branch_that_may_be_the_remote_default`, `init::workspace_on_a_remote_without_a_cached_head_refuses`, `init::apply::tests::both_commit_paths_carry_this_runs_line`, `init::apply::tests::run_id_is_the_hex_of_sixteen_bytes_from_the_random_source`, `init::apply::tests::failed_random_read_commits_nothing` | ✅ | ✅ green |
| Q-261221-ic8 | quick 261221-ic8 | 1 | INIT-01, INIT-03 | WR-19 (#116), IN-33, IN-32, T-12-86 | The `workspace_may_be_default` advice prints its `git remote set-head` remote as one shell word and shows each `refs/remotes/...` name as one quoted unit; on the temporary path a failed random read stops before the sweep and before any temporary worktree: a seeded stale leftover survives with its file, nothing new is beside it and `work` is the only registered worktree | unit, harness regression, tdd red evidence, mutation control | `model::tests::may_be_default_advice_quotes_the_remote_for_the_shell`, `model::tests::may_be_default_message_shows_each_full_ref_whole`, `init::apply::tests::failed_random_read_commits_nothing`, `init::workspace_on_a_remote_without_a_cached_head_refuses`, `init::workspace_named_by_a_dangling_remote_head_refuses` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Gap execution coverage at c5efeae

| Plan and task | Requirement and threats | Observed checks |
| --- | --- | --- |
| 12-31 T1 | INIT-03, T-12-91 and T-12-92 | Eight focused checks and the tracked-manifest wording control passed, including linked-holder inspection under inherited Git overrides, simulated unreadable refs, owned cleanup and generated leftover coverage. |
| 12-31 T2 | INIT-03 | Both schema checks and diff validation passed. |
| 12-32 T1 | INIT-03, T-12-93 and T-12-94 | Twelve focused checks and the holder recheck control passed, including genuine unborn and dangling-alias fixtures, read-failure recovery and preserved commit attribution. |
| 12-32 T2 | INIT-03 | Interrupted-apply rerun, both schema checks and diff validation passed. |
| 12-33 T1 | INIT-03, T-12-95 and T-12-96 | Eight effective checks passed. The prepared-lock and lost-reply cases use controlled late ref observations. The preflight CLI test covers preservation of a real symbolic ref and its target. |
| 12-33 T2 | INIT-03 | Both full suites and schema checks passed. The host and pinned container each recorded 1,995 passing tests, 27 skipped and exit 0. |

All 33 effective selectors for the three gap plans passed. The output-schema check took 384 seconds in the container and 488 seconds on the host during the concurrent runs. All three plans recorded failing baseline controls before production fixes. The lost-reply tests measure a real commit and controlled read evidence. The preflight alias test remains the direct evidence for real alias preservation. WR-21 and WR-22 retain their advisory dispositions. See the three summaries and the run logs under `.gsd/tdd-evidence/12-33`.

## Requirement Map (from research)

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest over unit tests in `src/` and the `tests/harness` integration target (`wsx::harness`), plus `tests/cli.rs`, `tests/if02_scan.rs` |
| Config file | `scripts/check.sh` (always `--no-tests=fail`) |
| Quick run command | `scripts/check.sh test -E 'test(=<module>::<name>)'` (one test per command) |
| Full suite command | `scripts/check.sh all` |

### Phase Requirements -> Test Map
Test names match the plans (revision 2026-12-18); the last column names the plan that creates each test. Each refusal test pairs with an active control showing the opposite outcome (D-19).

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| INIT-01 | Preview writes nothing (refs, config, index bytes, status, no `wsx/init` dir) | harness | `scripts/check.sh test -E 'test(=init::preview_writes_nothing)'` | ❌ 12-01 |
| INIT-01 | Preview lists every A/M/D path with status and the integration ref+commit | harness | `... -E 'test(=init::preview_lists_every_difference)'` | ❌ 12-01 |
| INIT-01 | Settings show sources flag/config/inferred/default | unit (`src/model`) | `... -E 'test(=model::tests::init_settings_report_their_sources)'` | ❌ 12-02 |
| INIT-01 | Two candidates -> `workspace_candidates` exit 3; `--workspace` control passes | harness | `... -E 'test(=init::two_candidates_need_workspace_flag)'` | ❌ 12-02 |
| INIT-01 | `--base-ref upstream/next` suggests `next`; literal branch control | harness | `... -E 'test(=init::remote_prefixed_base_ref_is_a_usage_error)'` | ❌ 12-02 |
| INIT-01 | `--apply --dry-run` exit 2 | harness | `... -E 'test(=init::apply_with_dry_run_is_a_usage_error)'` | ❌ 12-06 |
| INIT-02 | Repeated `--only`/`--modified` accepted for init only; other commands still refuse repeats (`--preset` repeats: `init::preset_proposes_only_absent_names`, 12-05) | cli | `... -E 'test(=init_repeats_only_its_repeatable_flags)'` | ❌ 12-01 |
| INIT-02 | Proposal bytes round-trip (proptest over git paths incl. newline, non-UTF-8, edge spaces) | unit proptest | `... -E 'test(=init::propose::tests::proposal_round_trips)'` | ❌ 12-01 |
| INIT-02 | Over arbitrary generated `only`/`modified` entries, an accepted proposal gives an empty `check::evaluate` (same function); dropping a judge rule makes it fail (recorded mutation) | unit proptest (guard) | `... -E 'test(=init::propose::tests::accepted_proposal_passes_check_evaluate)'` | ❌ 12-03 T3 |
| INIT-02 | `only` covering an integration path refused with hidden paths (D-07), once and ahead of covers-nothing | unit (guard) | `... -E 'test(=init::propose::tests::only_hiding_a_shared_path_is_refused)'` | ❌ 12-03 T3 |
| INIT-02 | `modified dir` refused; exact file path accepted (C5) | unit (guard) | `... -E 'test(=init::propose::tests::modified_must_equal_a_changed_path)'` | ❌ 12-03 T3 |
| INIT-02 | Redundant/covers-nothing/overlap/`shared` declarations refused (D-08, D-10) | unit | `... -E 'test(=init::propose::tests::invalid_declarations_are_all_reported)'` | ❌ 12-03 |
| INIT-02 | Presets propose only names in diff and absent on integration; `.gsd*` literal expansion | unit | `... -E 'test(=init::presets::tests::presets_skip_names_on_integration)'` | ❌ 12-05 |
| INIT-02 | Preset source holds no IF-02 literal | existing | `... -E 'test(=real_tree_reads_no_agent_file)'` (existing scan, tests/if02_scan.rs:549) | ✅ |
| INIT-02 | Unclassified path blocks `--apply` (no ref/config change); classified control applies | harness | `... -E 'test(=init::apply_refuses_what_the_preview_does_not_accept)'` | ❌ 12-06 |
| INIT-02 | Over-64-KiB proposal refused before writes | unit | `... -E 'test(=init::propose::tests::oversized_proposal_is_invalid)'` | ❌ 12-03 |
| INIT-03 | Apply in holder commits only `.wsx.conf`; staged and unstaged changes preserved byte for byte | harness | `... -E 'test(=init::apply_preserves_staged_and_working_changes)'` | ❌ 12-07 |
| INIT-03 | Apply with branch not checked out uses temp worktree, removes it, branch moved by expected-old update | harness | `... -E 'test(=init::apply_without_checkout_uses_a_temp_worktree)'` | ❌ 12-06 |
| INIT-03 | Workspace moved between revalidation and publish -> `workspace moved` refusal, branch untouched | unit (inject hook like cut's `tests::inject`) | `... -E 'test(=init::apply::tests::moved_workspace_refuses_publish)'` | ❌ 12-08 |
| INIT-03 | Holder path: a move inside D-28's window is caught after the commit as `workspace_moved` naming it, no key written | unit (inject) | `... -E 'test(=init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit)'` | ❌ 12-08 |
| INIT-03 | Branch checked out between prepare and commit -> transaction aborted, `workspace_checked_out`, branch at T | unit (inject) | `... -E 'test(=init::apply::tests::checked_out_after_prepare_refuses_publish)'` | ❌ 12-08 |
| INIT-03 | Rejecting pre-commit hook: refusal with hook stderr; own staging undone; user staging intact | harness | `... -E 'test(=init::rejecting_hook_leaves_no_trace)'` | ❌ 12-07 |
| INIT-03 | Rewriting pre-commit hook: `hook_changed_commit`, no config written | harness | `... -E 'test(=init::rewriting_hook_blocks_the_config_write)'` | ❌ 12-07 |
| INIT-03 | Merge in progress in holder refuses; clean control applies | harness | `... -E 'test(=init::operation_in_progress_refuses_apply)'` | ❌ 12-07 |
| INIT-03 | Existing `.wsx.conf` in worktree (tracked/untracked/ignored/index-only) refuses | harness | `... -E 'test(=init::existing_worktree_manifest_refuses)'` | ❌ 12-07 |
| INIT-03 | Config conflict refuses naming key, value, scope, origin; equal value kept | harness | `... -E 'test(=init::config_conflict_refuses_before_writing)'` | ❌ 12-08 |
| INIT-03 | `config.lock` present -> `locked` after commit; rerun completes keys only | harness | `... -E 'test(=init::locked_config_then_rerun_completes_keys)'` | ❌ 12-08 |
| INIT-03 | Second apply: `already_initialized`, exit 0, no new commit (ref and reflog unchanged) | harness | `... -E 'test(=init::second_apply_is_already_initialized)'` | ❌ 12-08 |
| INIT-03 | Unparsable existing manifest (Python-style) refuses and names the docs page | harness | `... -E 'test(=init::legacy_manifest_refuses)'` | ❌ 12-08 |
| INIT-03 | Signed fixture: init commit is signed (`RepoConfig::with_signing`) | harness | `... -E 'test(=init_flows::apply_commit_is_signed)'` | ❌ 12-09 |
| INIT-04 | gsd-core-shaped fork fixture: apply, `wsx check` exit 0, `install-hooks`, personal push refused, clean push allowed to local bare remote, personal-path commit on the integration branch refused with shared-file and workspace-branch commits allowed | harness | `... -E 'test(=init_flows::fork_layout_end_to_end)'` | ❌ 12-09 |
| INIT-04 | gsd-pi-shaped fixture: same chain | harness | `... -E 'test(=init_flows::single_remote_end_to_end)'` | ❌ 12-09 |
| INIT-04 | Preview with no differences exits 0 with an empty proposal | harness | `... -E 'test(=init::preview_with_no_differences)'` | ❌ 12-02 |
| INIT-04 | Real-repo read-only evidence (gsd-core, gsd-pi) | manual-only (evidence files) | snapshot procedure above | n/a: personal repos must not enter tests (D-18) |
| IF-01 | init.v1 schema pinned; every-command and schema contract cases | harness contract | `... -E 'test(=contract::every_command_prints_one_json_object)'`, `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema` | ✅ (init cases added by 12-01 T1-T2) |
| IF-02 | init has an enabled no-agent-files run with a devflow counterpart | harness scenario | `... -E 'test(=registry::every_command_runs_in_a_repo_without_agent_files)'` and `init_scenarios::init_no_gsd_repo::rust` | ✅ gate; ❌ 12-01 scenario |

### Sampling Rate
- **Per task commit:** the named tests the task touches, one command each.
- **Per wave merge:** `scripts/check.sh all`.
- **Phase gate:** `scripts/check.sh all` green, plus `scripts/check-in-container.sh all` for CI parity, before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `tests/harness/init.rs` black-box module (a plain `mod init;`, 12-01 T1) and the registered no-agent-files module `tests/harness/init_scenarios.rs` in `harness_modules!` (12-01 T2).
- [ ] Fixture support for a workspace branch with no `.wsx.conf` and no `wsx.*` keys: `Fixture::new` always writes all four keys and both layouts commit a manifest [VERIFIED: tests/harness/fixture.rs:268-271 sets `wsx.sourceBranch`, `wsx.baseRef`, `wsx.baseRemote`, `wsx.pushRemote`]. Add a builder (for example `RepoConfig::uninitialized()`) that skips both. Planned: 12-01 T1, self-test `fixture::uninitialized_preset_has_no_manifest_or_keys`.
- [ ] Fork-layout fixture with two bare remotes is available through `RepoConfig::with_remotes(base, push)` [VERIFIED: fixture.rs:141-146]; confirm it can also leave the fork's own `next` on the push remote to reproduce Pitfall 8.
- [ ] Contract: `init_cases("every")`, `init_cases("schema")`, `SCHEMA_PINS` entry, `docs/json/README.md` row (12-01 T1-T2), plus `Action::Init` and `repeatable: &[]` on the test-only `CommandSpec` literals in contract.rs and registry.rs (12-01 T1-T2).
- [ ] Test-only injection points in apply: before the holder tip re-check, inside the holder window, before publish and after prepare (pattern: `tests::inject(tests::Stage::BeforePublish)` in src/cut/mod.rs:836-837). Planned: 12-08 T1 (`Stage { BeforeCommit, InHolderWindow, BeforePublish, AfterPrepare }`), in the apply.rs tests module 12-07 T2 creates.

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Read-only previews of gsd-core and gsd-pi with identical before/after snapshots | INIT-04 | Personal repositories must not enter tracked tests (D-18) | Snapshot refs, local config, index and status; run `wsx init` with the D-18 flags; snapshot again; diff must be empty; store under the phase directory |
| Two racing applies give at most one accepted commit and one key write (12-08 backstop) | INIT-03 | insufficient_spec: the injection tests cover single windows only | Run two `wsx init --apply` concurrently on one fixture; expect one `applied` and one refusal, one commit and one key write. Sampled by 12-VERIFICATION.md (361abfc): the commit and key bounds held in every counted trial, but 23 of 480 temporary-path losers exited 6 (`io` or `git_failed`) instead of refusing (R-1, #117). Operator accepted the sampled evidence on 2026-12-22 (UAT items 3 and 10) |
| Any interleaving of a holder switch and a foreign commit inside the window ends in a refusal with no key written (12-15 backstop) | INIT-03 | insufficient_spec: the unit tests cover one window each | Interleave the switch with a foreign commit at each injection stage; expect a refusal every time and no `wsx.*` key. Operator accepted the sampled evidence on 2026-12-22 (UAT items 4 and 11) |

---

## Open Gaps (no decision yet)

None as of the 2026-12-22 re-audit at 6dce524.

Re-audit 2026-12-22 at 6dce524: outside `.planning/`, only the versioning rule in docs/json/README.md changed since dd7070f. No plan, SUMMARY, source or test changed, so the map is unchanged. The operator closed all 11 UAT items on 2026-12-22 and accepted the sampled evidence for the 12-08 and 12-15 backstops; both rows stay manual-only, and the sample is not proof of every interleaving. 12-SECURITY.md is new and leaves two medium threats open, below its blocking threshold: T-12-01 (raw `--manifest` bytes on stderr, WR-03, #117) and T-12-06 (the `integration_not_merged` advice leaves shell syntax live in a branch name, #118). [auto] As with WR-19 earlier, they are counted as tracked implementation defects, not missing coverage of a must-have: a test would fail at HEAD, so each fix brings its own regression test. The green status of the rows that cite those threats covers their named tests only, not these two paths. This audit did not reproduce either threat or rerun the race trials. No gap was found, so the gap-plan question was not needed.

Re-audit 2026-12-22 at dd7070f: the only change since a0e802e is this file (`git diff --stat a0e802e HEAD`). No plan, SUMMARY, source or test changed, so the map is unchanged. The open info findings that touch tests (IN-26, IN-27, IN-31) stay in 12-REVIEW-DISPOSITION.md: the operator excluded info findings from gap plans (12-23-PLAN.md), and they are not counted as gaps here. R-1 (#117) and the pending UAT items still wait for the operator. This audit did not rerun the race trials. No gap was found, so the gap-plan question was not needed.

Re-audit 2026-12-21 at a0e802e: nothing outside `.planning/` changed since a426be9 (`git diff a426be9 HEAD -- . ':!.planning'` is empty). What is new is 12-VERIFICATION.md at 361abfc. Its race trials found R-1: a losing temporary-path apply sometimes exits 6 with a git error, which does not match the 12-08 backstop's "the loser refuses". This is an implementation defect on a row that is already manual-only by the operator's earlier answer, not a missing test for an automated row; #117 tracks it. It is not claimed as passing: the operator has yet to decide whether an exit-6 loser is acceptable (UAT item 10). If the fix is wanted, its regression test belongs in that fix. This audit did not rerun the race trials. No gap was found, so the gap-plan question was not needed.

Re-audit 2026-12-21 at a426be9: quick task 261221-ic8 closed the IN-32 gap that was open at 25b6487 and fixed WR-19 (#116) and IN-33; row Q-261221-ic8 records the tests. Since 25b6487 only `src/init/apply.rs` and `src/model/mod.rs` changed outside `.planning/`, and nothing outside `.planning/` changed after c7e2d3c. IN-32 was PARTIAL because `init::apply::tests::failed_random_read_commits_nothing` survived moving `run_id()?` below `sweep_leftovers`. Commit 3312383 strengthened the test without changing `commit_manifest`. Failing control at a426be9, run at this audit: with `let run = run_id()?;` moved below `sweep_leftovers(...)`, the test failed (nextest exit 100) on "the failed read swept the stale leftover under wsx/init, or left something new there"; the mutation was reverted and `git diff --quiet -- src/init/apply.rs` exited 0. This audit did not rerun the quick SUMMARY's other two controls (read below `TempWorktree::create`, with and without a leaked worktree); they are recorded there only. Not covered by any control: the assertion that the leftover's file keeps its bytes. WR-19 was not reproduced through the built binary with a hostile remote name; the model test renders the error directly. No gap was found, so the gap-plan question was not needed and no option was chosen.

Earlier audit at 25b6487, when IN-32 was open:

The gap-plan question (fix all / mark manual-only / cancel) was not asked at this audit: the devflow MCP server did not connect, so `devflow_ask` was unavailable. No option was chosen. The two backstop rows under Manual-Only stay manual-only by the operator's earlier answer.

Re-audit 2026-12-21 at 25b6487: no file outside `.planning/` changed since 5fa18f1 (`git diff --stat 5fa18f1 HEAD -- . ':!.planning'` is empty), so the 5fa18f1 green run still covers every row. What changed is the evidence: the D-36 code review (12-REVIEW.md at 2e1af04) and the re-verification (75d0c64) came after the previous audit. IN-32 is the gap in the table. WR-19 (the `workspace_may_be_default` advice prints a remote name with display quoting, so `$(…)` survives into the pasteable command) is an implementation defect with no test, not missing coverage of a must-have: a test for it would fail at HEAD, so it needs a fix plan, and 12-VERIFICATION.md recommends that fix before the PR. IN-33 is cosmetic. Both stay open in 12-REVIEW-DISPOSITION.md.

Earlier audits, when no gap was open:

The row open at the previous audit (12-22 truth 4's fail-safe list) is closed by plan 12-23 item (3): `init::run_line_dropped_by_a_message_hook_names_no_commit` and `init::subject_edit_or_reflog_loss_still_names_init_commit` cover its cases with the outcomes D-34 gives them. The two backstop rows under Manual-Only stay manual-only by the operator's earlier answer; this audit found no new gap, so the gap-plan question was not needed.

Re-audit 2026-12-21 at d3e0756: no file under `src/` or `tests/` changed since c603311 (`git diff --stat c603311 HEAD` touches only `.planning/`), so the c603311 green run still covers every row. WR-17 and WR-18 from the 12-23 re-verification are operator decisions on the locked D-35 (12-VERIFICATION.md human items 1 and 2), not missing coverage: no plan's must-have lacks a test. If the operator widens D-35, the gap plan that follows adds its tests and this map.

Re-audit 2026-12-21 at 5fa18f1: quick task 261221-g11 implemented the operator's D-36 (WR-17, WR-18, IN-28, IN-23) in `src/model/mod.rs`, `src/exit.rs`, `src/init/apply.rs` and `tests/harness/init.rs`. Each of D-36's three parts has a named test, recorded in row Q-261221-g11, and the quick SUMMARY records RED evidence for each before its fix. No new gap.

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies (every test named in plans 12-01..12-23 exists in `cargo nextest list`)
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [ ] Feedback latency < 60s (the full suite takes about 554s in the container; each named test is within the limit)
- [x] `nyquist_compliant: true` set in frontmatter: yes, as of the 2026-12-22 re-audit at 6dce524. The IN-32 gap open at 25b6487 is closed (see Open Gaps); no requirement lacks an automated test and no gap is open. Three behaviors stay manual-only by earlier operator decisions (the D-18 real-repository evidence and the 12-08 and 12-15 backstops); the flag does not claim they are automated

**Approval:** approved, 2026-12-22 (re-audit at 6dce524). `scripts/check.sh all` ran at 6dce524 with the pinned cargo-nextest from `.tools/bin` and exited 0: 1968 run, 1968 passed, 27 skipped. All 139 current test names in the per-task map appear as PASS in that run's log. The container gate and `scripts/check.sh deps` were not rerun. [auto] `nyquist_compliant` stays true: no new coverage gap. Previous approval: approved, 2026-12-22 (re-audit at dd7070f). `scripts/check.sh all` ran at dd7070f under bash with the pinned tools from `.tools/bin` and exited 0: 1968 run, 1968 passed, 27 skipped. All 139 current test names in the per-task map appear as PASS in that run's log. The container gate and `scripts/check.sh deps` were not rerun. [auto] `nyquist_compliant` stays true: no new coverage gap. Previous approval: approved, 2026-12-21 (re-audit at a0e802e). `scripts/check.sh all` ran at a0e802e under bash with the pinned cargo-nextest from `.tools/bin` and exited 0: 1968 run, 1968 passed. All 139 current test names in the per-task map appear as PASS in that run's log; the other six backticked names are `head_log` and the five tests its rows name as removed by 12-23. The container gate and `scripts/check.sh deps` were not rerun. [auto] `nyquist_compliant` stays true: no new coverage gap, and R-1 is a tracked defect on a manual-only row. Previous approval: approved, 2026-12-21 (re-audit at a426be9, after quick task 261221-ic8). `scripts/check.sh all` ran at a426be9 under bash with the pinned cargo-nextest 0.9.148 from `.tools/bin` and exited 0: 1968 run, 1968 passed, 27 skipped. All five Q-261221-ic8 names appear as PASS in that run's log, and the three new or strengthened ones also passed alone, one per command. The container gate and `scripts/check.sh deps` were not rerun. [auto] `nyquist_compliant` set true: the gap analysis found no gap, so no question was needed; the three manual-only rows were decided earlier and the flag does not claim they are automated. Previous approval: partial, 2026-12-21 (re-audit at 25b6487, after the D-36 code review and re-verification). `init::apply::tests::failed_random_read_commits_nothing` ran alone under bash with the pinned cargo-nextest 0.9.148 and passed, both at 25b6487 and against the mutation recorded under Open Gaps; the full gate was not rerun, because no file outside `.planning/` changed since the 5fa18f1 run. One gap (IN-32) is open with no decision: `devflow_ask` was unavailable. Previous approval: approved, 2026-12-21 (re-audit at 5fa18f1, after quick task 261221-g11 for D-36). `scripts/check.sh all` ran at 5fa18f1 under bash with the pinned cargo-nextest 0.9.148 from `.tools/bin` and exited 0: 1966 run, 1966 passed, 27 skipped. All seven Q-261221-g11 names appear as PASS in that run's log. Every other backticked name in the map that is not PASS is either a refusal kind, such as `workspace_may_be_default`, or one of the five tests 12-23 removed, which its row names as replaced. The container gate was not rerun. [auto] `nyquist_compliant` stays true because the gap analysis found no gap, so no question was needed. Previous approval: approved, 2026-12-21 (re-audit at c603311, after 12-23). `scripts/check.sh all` ran at c603311 with the pinned cargo-nextest 0.9.148 (from the ignored `.tools/bin`; the host copy is 0.9.154) and exited 0: 1962 run, 1962 passed, 27 skipped. All 133 test names in the per-task map and all 37 names in plan 12-23's verify lists appear as PASS in that run's log; none is among the skipped. The seven tests 12-23 removed (D-34) were taken out of the 12-21 and 12-22 rows and replaced by their D-34 successors. The container gate was not rerun at this audit; 12-23's SUMMARY records it green at 8da26aa, and only planning files changed since. [auto] `nyquist_compliant` set true: the workflow sets it when the gap analysis finds no gap, and the manual-only rows were decided earlier by the operator. No question was asked, because there was no gap to decide. Previous approval: partial, 2026-12-20 (re-audit at f72d9d5, after 12-22). All 130 test names in the per-task map and plan 12-22 ran green one per command with the pinned cargo-nextest 0.9.148 (installed into the ignored `.tools/bin`, since the host copy is 0.9.154); 12-22's SUMMARY records `scripts/check.sh all` at f0a714c at 1959 run, 1959 passed, 27 skipped, and the full gate was not rerun at this audit. One new gap (12-22 truth 4 fail-safe list) is open with no decision: `devflow_ask` was unavailable. Previous re-audit at c10131c, after 12-21: The 16 named 12-21 tests ran green one per command with the pinned cargo-nextest 0.9.148; 12-21's SUMMARY records `scripts/check.sh all` at 6fcd351 at 1953 run, 1953 passed, 27 skipped. The operator (denniyahh) chose "Skip, mark manual-only" through devflow_ask; CR-05 stays an open gap. Previous re-audit at 589444e: The 12-20 named tests ran green one per command with the pinned cargo-nextest 0.9.148; 12-20's SUMMARY records `scripts/check.sh all` at 1941 run, 1941 passed, 27 skipped. Jev (devflow auto-answer) chose "Skip, mark manual-only" through devflow_ask; WR-10 stays an open gap. Earlier audit: gate `AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh all` at 4f4e836 passed: 1934 tests run, 1934 passed, 27 skipped. The run was local because the mac host did not resolve. The host `scripts/check.sh all` stopped at the tool pin: cargo-nextest 0.9.154 is installed and 0.9.148 is pinned. The operator chose "Skip, mark manual-only" through devflow_ask. CR-04 stays an open gap.

## Validation Audit 2026-12-20

| Metric | Count |
|---|---|
| Gaps found | 3 |
| Resolved | 0 |
| Escalated | 3 |

## Validation Audit 2026-12-20

| Metric | Count |
|---|---|
| Gaps found | 3 |
| Resolved | 1 |
| Escalated | 3 |

## Validation Audit 2026-12-20

| Metric | Count |
|---|---|
| Gaps found | 3 |
| Resolved | 0 |
| Escalated | 3 |

## Validation Audit 2026-12-21

| Metric | Count |
|---|---|
| Gaps found | 3 |
| Resolved | 0 |
| Escalated | 2 |

## Validation Audit 2026-12-21

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 1 |
| Escalated | 0 |

## Validation Audit 2026-12-21

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |

## Validation Audit 2026-12-21

| Metric | Count |
|---|---|
| Gaps found | 1 |
| Resolved | 0 |
| Escalated | 0 |

## Validation Audit 2026-12-21

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 1 |
| Escalated | 0 |

## Validation Audit 2026-12-21

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
