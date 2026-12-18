---
phase: "12"
slug: "workspace-initialization"
status: draft
nyquist_compliant: false
wave_0_complete: false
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
| **Estimated runtime** | ~300 seconds (full suite) |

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
| 12-01-T1 | 12-01 | 1 | INIT-01, INIT-02 | T-12-01, T-12-02, T-12-03, T-12-04 | Preview reads objects only, its proposal round-trips, check::evaluate judges it | harness (tracer) | `init::preview_lists_every_difference`, `fixture::uninitialized_preset_has_no_manifest_or_keys` | ❌ created by the task | ⬜ pending |
| 12-01-T2 | 12-01 | 1 | INIT-01 (D-16; IF-01, IF-02) | T-12-SC | init.v1 pinned and validated; every every-command gate counts init; init reads no agent file | contract, scenario | `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema`, `contract::init_schema_rejects_malformed_outcomes`, `registry::every_command_runs_in_a_repo_without_agent_files`, `init_scenarios::init_no_gsd_repo::rust` | ✅ first, second, fourth; ❌ others created by the task | ⬜ pending |
| 12-01-T3 | 12-01 | 1 | INIT-01, INIT-02 | T-12-02, T-12-03 | Preview writes nothing and takes no lock; only init repeats its repeatable flags; proposal round trip | harness, cli, proptest | `init::preview_writes_nothing`, `init_repeats_only_its_repeatable_flags`, `init::propose::tests::proposal_round_trips` | ❌ created by the task | ⬜ pending |
| 12-04-T1 | 12-04 | 1 | INIT-03 | T-12-10, T-12-11 | wsx keys written only under the config lock; conflicts and a held lock refuse before any write | unit, harness regression | `git::config::tests::workspace_keys_write_only_the_missing_ones`, `git::config::tests::workspace_keys_conflict_names_scope_and_origin`, `git::config::tests::workspace_keys_refuse_a_held_lock`, `git::config::tests::workspace_keys_classify_without_locking`, `install_hooks::registration_respects_exact_keys_and_origins`, `install_hooks::registration_serializes_and_rolls_back` | ❌ first four; ✅ regressions | ⬜ pending |
| 12-04-T2 | 12-04 | 1 | INIT-03 | T-12-12 | A sweep touches only its own root; cut unchanged | unit, contract regression | `git::temp_worktree::tests::sweep_touches_only_its_own_root`, `cut::tests::a_panic_between_two_replays_removes_the_worktree_and_writes_no_ref`, `contract::an_interrupted_cut_writes_no_ref_and_the_next_cut_sweeps_its_worktree`, `contract::cut_removes_a_leftover_whose_owner_is_gone`, `contract::cut_removes_a_leftover_whose_lock_is_free` | ❌ first; ✅ regressions | ⬜ pending |
| 12-04-T3 | 12-04 | 1 | INIT-03 | T-12-27 | Path-scoped commit keeps every other change; pathspecs literal; hook rejection carries git stderr | unit | `git::commit::tests::commit_only_keeps_other_staged_changes`, `git::commit::tests::commit_staged_records_the_message`, `git::commit::tests::rejected_commit_carries_the_hook_message`, `git::commit::tests::index_has_path_matches_one_literal_path` | ❌ created by the task | ⬜ pending |
| 12-02-T1 | 12-02 | 2 | INIT-01 | T-12-07 | Each setting carries its true source; ambiguous inputs stop with the right class; no fetch | unit, harness | `model::tests::init_settings_report_their_sources`, `init::two_candidates_need_workspace_flag`, `init::remote_prefixed_base_ref_is_a_usage_error`, `init::missing_integration_ref_fails_without_fetching` | ❌ created by the task | ⬜ pending |
| 12-02-T2 | 12-02 | 2 | INIT-01 | T-12-06 | next never suggests a command that cannot run; hook problems are information only | harness | `init::preview_with_no_differences`, `init::unmerged_integration_names_a_plain_merge`, `init::hook_problems_do_not_block_a_ready_preview`, `init::unresolved_remote_is_shown_and_not_written` | ❌ created by the task | ⬜ pending |
| 12-03-T1 | 12-03 | 2 | INIT-02 | T-12-08, T-12-09 | RED: the five tests of rules 12-01 lacks fail on assertions against 12-01's code | tdd red evidence | gsd_run check tdd-red-evidence .gsd/tdd-evidence/12-03/red.json (command, not a test name) | ❌ created by the task | ⬜ pending |
| 12-03-T2 | 12-03 | 2 | INIT-02 | T-12-08, T-12-09 | D-08 redundant, overlap and covers-nothing, shared entries and the size limit refuse, all in one report | unit, regression | `init::propose::tests::nested_and_duplicate_declarations_are_redundant`, `init::propose::tests::declaration_covering_nothing_is_invalid`, `init::propose::tests::shared_entry_is_refused`, `init::propose::tests::oversized_proposal_is_invalid`, `init::propose::tests::invalid_declarations_are_all_reported`, `init::propose::tests::proposal_round_trips`, `init::preview_lists_every_difference` | ❌ first five created by 12-03 T1; ✅ regressions from 12-01 | ⬜ pending |
| 12-03-T3 | 12-03 | 2 | INIT-02 | T-12-08 | Rules 12-01 delivers stay guarded; over arbitrary entries, what init accepts check accepts | unit guard, proptest (each proved by a recorded mutation) | `init::propose::tests::modified_must_equal_a_changed_path`, `init::propose::tests::only_hiding_a_shared_path_is_refused`, `init::propose::tests::empty_declarations_give_an_empty_proposal`, `init::propose::tests::accepted_proposal_passes_check_evaluate` | ❌ created by the task | ⬜ pending |
| 12-05-T1 | 12-05 | 3 | INIT-02 | T-12-14 | Presets match names only and never propose a shared name; IF-02 scan green | unit, harness, scan | `init::presets::tests::presets_skip_names_on_integration`, `init::presets::tests::presets_match_top_level_names_only`, `init::preset_proposes_only_absent_names`, `real_tree_reads_no_agent_file` | ❌ first three; ✅ scan | ⬜ pending |
| 12-05-T2 | 12-05 | 3 | INIT-02 | T-12-13 | An edited manifest is judged line by line; shared lines refused | unit, harness, cli | `init::propose::tests::manifest_file_lines_are_judged_one_by_one`, `init::edited_manifest_round_trips_to_ready`, `init_manifest_excludes_declaration_flags` | ❌ created by the task | ⬜ pending |
| 12-06-T1 | 12-06 | 4 | INIT-03 | T-12-15 | Apply refuses unready, conflicting or locked states with nothing written | harness, contract regression | `init::apply_with_dry_run_is_a_usage_error`, `init::apply_refuses_what_the_preview_does_not_accept`, `init::ready_preview_names_the_apply_command`, `contract::every_command_output_matches_its_schema` | ❌ first three; ✅ contract | ⬜ pending |
| 12-06-T2 | 12-06 | 4 | INIT-03 | T-12-15, T-12-16, T-12-17 | Verified commit, old-value ref transaction, keys only after the commit | harness, contract regression | `init::apply_without_checkout_uses_a_temp_worktree`, `contract::cut_removes_a_leftover_whose_lock_is_free` | ❌ first; ✅ regression | ⬜ pending |
| 12-07-T1 | 12-07 | 5 | INIT-03 | T-12-18, T-12-19 | Holder commit preserves every user change; unsafe holder states refuse | harness, unit | `init::apply_preserves_staged_and_working_changes`, `init::operation_in_progress_refuses_apply`, `init::existing_worktree_manifest_refuses`, `init::branch_checked_out_twice_keeps_the_existing_refusal`, `git::worktrees::tests::bisect_in_progress_reads_the_worktrees_own_marker` | ❌ created by the task | ⬜ pending |
| 12-07-T2 | 12-07 | 5 | INIT-03 | T-12-20, T-12-28 | A rejected commit leaves no trace; a rewrite blocks the key write; a race is told from a rewrite | harness, unit | `init::rejecting_hook_leaves_no_trace`, `init::rewriting_hook_blocks_the_config_write`, `init::apply::tests::verify_commit_tells_a_race_from_a_rewrite` | ❌ created by the task | ⬜ pending |
| 12-08-T1 | 12-08 | 6 | INIT-03 | T-12-21, T-12-15 | A branch moved mid-apply refuses on both commit paths; a move inside the holder window is caught after the commit (D-28); a branch checked out after prepare aborts the transaction | unit (injection) | `init::apply::tests::moved_workspace_refuses_publish`, `init::apply::tests::moved_holder_branch_refuses_commit`, `init::apply::tests::checked_out_after_prepare_refuses_publish`, `init::apply::tests::move_inside_the_holder_window_is_caught_after_the_commit` | ❌ created by the task | ⬜ pending |
| 12-08-T2 | 12-08 | 6 | INIT-03 | T-12-21 | No second commit; missing keys completed; unresolved remotes never count; legacy manifest refused | harness | `init::second_apply_is_already_initialized`, `init::interrupted_apply_completes_missing_keys`, `init::existing_manifest_problems_are_reported_not_blocking`, `init::legacy_manifest_refuses` | ❌ created by the task | ⬜ pending |
| 12-08-T3 | 12-08 | 6 | INIT-03 | T-12-22 | Key conflicts from every scope stop preview and apply (initialized tip included); a late lock is recoverable | harness | `init::config_conflict_refuses_before_writing`, `init::locked_config_then_rerun_completes_keys`, `init::preview_writes_nothing` | ❌ first two; ✅ regression from 12-01 | ⬜ pending |
| 12-09-T1 | 12-09 | 6 | INIT-04 | T-12-23, T-12-29 | After init the guards refuse a personal push and a personal-path commit on the integration branch, with controls | harness end to end | `init_flows::fork_layout_end_to_end`, `init_flows::single_remote_end_to_end` | ❌ created by the task | ⬜ pending |
| 12-09-T2 | 12-09 | 6 | INIT-04 | — | The manifest commit is signed on both commit paths | harness | `init_flows::apply_commit_is_signed` | ❌ created by the task | ⬜ pending |
| 12-10-T1 | 12-10 | 7 | INIT-02, INIT-03 | T-12-24 | Published docs link init, give the D-28 holder-window recovery and carry no private detail | doc gates | git diff --check and the grep counts in the plan (commands, not test names) | n/a: docs | ⬜ pending |
| 12-10-T2 | 12-10 | 7 | INIT-02, INIT-03 | — | Every reachable outcome validated; docs cannot drift from the schema kinds; Git-compatibility lane | contract, cli | `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema`, `contract::init_doc_names_every_refusal_kind`, `git_compatibility_refuses_before_effects` | ✅ first, second, fourth; ❌ third | ⬜ pending |
| 12-11-T1 | 12-11 | 8 | INIT-04 | T-12-25, T-12-26 | Real-repository previews leave identical snapshots | manual evidence (script) | bash -n, the verdict count and the cmp loop in the plan (commands) | n/a: D-18 evidence, never a test | ⬜ pending |
| 12-11-T2 | 12-11 | 8 | INIT-04 | T-12-SC | Phase gate locally and in the pinned container | gate | scripts/check.sh all; scripts/check.sh deps; scripts/check-in-container.sh all (three separate commands) | ✅ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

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

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
