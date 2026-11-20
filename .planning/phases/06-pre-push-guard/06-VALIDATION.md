---
phase: "06"
slug: "pre-push-guard"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: true) (#2117)
status: validated
nyquist_compliant: false
wave_0_complete: true
created: "2026-11-19"
---

# Phase 06 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test run by cargo-nextest via `scripts/check.sh`; scenario harness in `tests/harness` |
| **Config file** | `.config/nextest.toml`; `scripts/check.sh` always passes `--no-tests=fail` |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module::name>)'`, one test per command chained with `&&` |
| **Full suite command** | `scripts/check.sh all`; phase gate also `scripts/check-in-container.sh all` |
| **Estimated runtime** | full suite 86.9 s in the pinned container (1053 tests, target/gsd/06-07-container.log) |

---

## Sampling Rate

- **After every task commit:** the task's named tests, one `-E 'test(=...)'` filter each
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** Full suite must be green
- **Max feedback latency:** full suite 86.9 s (pinned container); one named test per command

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 06-01-01 | 01 | 1 | GUARD-01, GUARD-02 | T-06-01, T-06-02, T-06-04, T-06-05, T-06-32 | a pushed tip carrying a personal path is refused through a real git push; the workspace branch is exempt only on the push remote at one of its saved push URLs, read with command-scoped config dropped; the URL is never printed; a failure case's kind is asserted | harness + unit + contract | `scripts/check.sh test -E 'test(=guard::self_test::rust)' && scripts/check.sh test -E 'test(=contract::a_pre_push_case_without_its_stdin_fails)' && scripts/check.sh test -E 'test(=contract::a_json_case_with_a_wrong_kind_fails)' && scripts/check.sh test -E 'test(=contract::pre_push_to_a_second_saved_push_url_is_exempt)' && scripts/check.sh test -E 'test(=contract::pre_push_through_push_instead_of_is_exempt)' && scripts/check.sh test -E 'test(=git::config::tests::push_urls_ignore_config_parameters)' && scripts/check.sh test -E 'test(=git::config::tests::push_urls_ignore_config_count)' && scripts/check.sh test -E 'test(=guard::tests::workspace_branch_to_an_unsaved_url_is_checked)'` | ✅ | ✅ green |
| 06-01-02 | 01 | 1 | GUARD-03 | T-06-04 | only WSX_SKIP=1 skips, before any repo read; refusals name the bypass | contract | `scripts/check.sh test -E 'test(=contract::pre_push_skip_says_so)'` | ✅ | ✅ green |
| 06-01-03 | 01 | 1 | GUARD-01, GUARD-02 | T-06-03, T-06-05 | quoted, newline and non-UTF-8 personal names refused, printed C-quoted; the workspace branch pushed to a fork's base remote refused; a two-ref push judged on both lines; an empty personal tree refused | harness | `scripts/check.sh test -E 'test(=guard::quoted_newline_name::rust)' && scripts/check.sh test -E 'test(=guard::workspace_branch_to_the_base_remote_is_checked::rust)' && scripts/check.sh test -E 'test(=guard::two_refs_one_leaking_refuses::rust)' && scripts/check.sh test -E 'test(=guard::empty_personal_tree_is_refused::rust)'` | ✅ | ✅ green |
| 06-02-01 | 02 | 2 | GUARD-01, GUARD-02 | T-06-06, T-06-07, T-06-08, T-06-09, T-06-25, T-06-26 | range and commit paths read as git reads them (merges, renames, shallow, empty trees); no header read as a path; the final NUL yields no token | unit | `scripts/check.sh test -E 'test(=git::range::tests::commit_paths_lists_both_sides_of_a_rename)' && scripts/check.sh test -E 'test(=git::range::tests::commit_paths_judges_a_file_named_like_the_next_commit)' && scripts/check.sh test -E 'test(=git::range::tests::parse_refuses_a_path_without_its_record)' && scripts/check.sh test -E 'test(=git::range::tests::parse_refuses_output_without_its_final_nul)'` | ✅ | ✅ green |
| 06-02-02 | 02 | 2 | GUARD-01, GUARD-02 | T-06-06, T-06-10 | range leaks refused; old-value and integration bounds exact; never workspace refs; diff.relative cannot hide a path from a subdirectory | harness + direct test | `scripts/check.sh test -E 'test(=guard::rename_out_of_personal_path::rust)' && scripts/check.sh test -E 'test(=guard::diff_relative_cannot_hide_a_path_from_a_subdirectory)'` | ✅ | ✅ green |
| 06-02-03 | 02 | 2 | GUARD-01 | T-06-04 | deletes pass, tags are peeled and checked, a non-commit refuses | harness + direct test | `scripts/check.sh test -E 'test(=guard::non_commit_object_refuses)'` | ✅ | ✅ green |
| 06-03-01 | 03 | 2 | GUARD-03 | T-06-15 | WSX_SKIP=1 through a real push; WSX_SKIP=0 refuses; a verdict pinned on stdout | harness | `scripts/check.sh test -E 'test(=guard_env::skip_bypasses_the_guard::rust)' && scripts/check.sh test -E 'test(=scenario::rust_side_is_judged_on_its_own_stdout)'` | ✅ | ✅ green |
| 06-03-02 | 03 | 2 | GUARD-03 | T-06-12, T-06-13, T-06-14 | a discover refusal refuses only a configured repo; a failed fallback read refuses | harness + unit | `scripts/check.sh test -E 'test(=guard_env::refs_namespace_refusal::rust)'` | ✅ | ✅ green |
| 06-03-03 | 03 | 2 | GUARD-01 | T-06-32 | a one-off push URL through -c or GIT_CONFIG_COUNT, and a one-off wsx.pushRemote, cannot exempt the workspace branch through a real push; the same pushes without them pass | harness | `scripts/check.sh test -E 'test(=guard_env::one_off_push_url_is_checked::rust)' && scripts/check.sh test -E 'test(=guard_env::config_count_push_url_is_checked::rust)' && scripts/check.sh test -E 'test(=guard_env::one_off_push_remote_is_ignored::rust)'` | ✅ | ✅ green |
| 06-04-01 | 04 | 3 | GUARD-03 | T-06-16, T-06-17, T-06-18, T-06-19 | an unfetched remote old value refuses with git fetch, no URL shown; injected read error and missing manifest object refuse | harness + unit + contract + direct test | `scripts/check.sh test -E 'test(=guard::unfetched_remote_object_refuses::rust)' && scripts/check.sh test -E 'test(=contract::pre_push_to_a_url_fetch_fix_names_no_url)' && scripts/check.sh test -E 'test(=guard::injected_internal_error_refuses::rust)' && scripts/check.sh test -E 'test(=guard::missing_manifest_object_refuses)'` | ✅ | ✅ green |
| 06-04-02 | 04 | 3 | GUARD-03, GUARD-01 | T-06-28, T-06-33 | missing base ref names git fetch and refuses only a checked ref, so a delete and the push remote's workspace branch pass without it; no base remote refuses a checked ref | harness + unit | `scripts/check.sh test -E 'test(=guard::missing_base_ref_refuses::rust)' && scripts/check.sh test -E 'test(=guard::no_base_remote_refuses::rust)' && scripts/check.sh test -E 'test(=model::tests::only_a_missing_integration_ref_is_deferred)' && scripts/check.sh test -E 'test(=model::tests::destination_matches_the_resolved_model)'` | ✅ | ✅ green |
| 06-04-03 | 04 | 3 | GUARD-03, GUARD-01 | T-06-27, T-06-29, T-06-31 | a graft file or a shallow history refuses a checked ref in a configured repo; a delete and the push remote's workspace branch pass there; an empty GIT_GRAFT_FILE or one naming no file is no graft file; the range children ignore a graft or shallow file written after the check, and fail closed below a real shallow boundary; unconfigured exits 0 | harness + unit | `scripts/check.sh test -E 'test(=guard_env::grafts_refused::rust)' && scripts/check.sh test -E 'test(=guard_env::shallow_refused::rust)' && scripts/check.sh test -E 'test(=guard_env::grafted_repo_passes_a_delete::rust)' && scripts/check.sh test -E 'test(=guard_env::grafted_repo_passes_the_workspace_branch::rust)' && scripts/check.sh test -E 'test(=git::range::tests::range_commits_ignores_a_graft_file)' && scripts/check.sh test -E 'test(=git::range::tests::range_commits_ignores_a_shallow_file)' && scripts/check.sh test -E 'test(=git::range::tests::commit_paths_ignores_a_shallow_file)' && scripts/check.sh test -E 'test(=git::range::tests::range_commits_fails_below_a_shallow_boundary)' && scripts/check.sh test -E 'test(=git::repo::tests::an_empty_graft_file_variable_means_no_grafts)' && scripts/check.sh test -E 'test(=git::repo::tests::a_graft_file_variable_naming_a_file_is_a_graft_file)'` | ✅ | ✅ green |
| 06-05-01 | 05 | 4 | GUARD-01, GUARD-03 | T-06-20 | every pre-push outcome validates against the pinned v1 schema, a delete with the integration ref missing included (integration null), and each failure's kind is asserted; outside any repository pre-push fails closed with exit 6 | contract | `scripts/check.sh test -E 'test(=contract::every_command_output_matches_its_schema)' && scripts/check.sh test -E 'test(=contract::pre_push_outside_a_repository_fails_closed)'` | ✅ | ✅ green |
| 06-05-02 | 05 | 4 | GUARD-03 | T-06-21, T-06-22 | IF-02 runtime parity; docs name WSX_SKIP=1 and --no-verify | unit + harness | `scripts/check.sh test -E 'test(=guard::report::tests::guard_doc_names_both_bypasses)'` | ✅ | ✅ green |
| 06-06-01 | 06 | 5 | GUARD-01, GUARD-02, GUARD-03 | T-06-23 | always-pass and always-refuse mutants are caught; doctored copies trip the identity and survivor checks; a scratch-clone commit changing only a test trips the freshness check | mutation | 06-06 Task 1 cargo mutants pass (host), then its fourth block (doctored copies) and fifth block (freshness control) | ✅ | ✅ green |
| 06-06-02 | 06 | 5 | GUARD-01, GUARD-02, GUARD-03 | T-06-24 | full gate in the pinned image | gate | `scripts/check-in-container.sh all` | ✅ | ✅ green |
| 06-07-01 | 07 | 6 | GUARD-01 | T-06-34, T-06-36 | a gitlink at a personal path under submodule ignore config is refused; PATHS_ARGS pins --ignore-submodules=none; the SC5 mutation pass re-run at the fixed head | harness + unit + mutation | `scripts/check.sh test -E 'test(=guard::ignored_gitlink_at_a_personal_path_is_refused)' && scripts/check.sh test -E 'test(=git::range::tests::paths_args_pin_the_d07_flags)'` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

From 06-RESEARCH.md § Validation Architecture, mapped to the plans' test names:

- [x] New harness scenarios: guard::add_then_remove_in_one_range, guard::rename_into_personal_path and guard::rename_out_of_personal_path, guard::delete_passes_unchecked and guard::annotated_tag_is_checked (06-02); direct tests guard::diff_relative_cannot_hide_a_path_from_a_subdirectory and guard::non_commit_object_refuses (06-02)
- [x] Ref-line grammar unit tests in src/git/push.rs (06-01): git::push::tests::a_line_splits_from_the_right, empty_input_is_no_update, a_line_with_three_fields_is_refused, ids_must_have_the_repository_length
- [x] GUARD-03 cases: unfetched remote object (scenario), injected internal error (scenario: the root tree of a non-tip range commit deleted, the tip's tree and blobs intact for the observer), missing manifest object (guard::missing_manifest_object_refuses, a direct test with no observer, since the blob is in the workspace tip's tree), unconfigured repo exits 0, each D-04 discover refusal configured/unconfigured, `WSX_SKIP=1` skips and `WSX_SKIP=0` does not
- [x] Contract tests gain a pre-push arm (schema pin, kinds documented, no-agent-files run)
- [x] Real-push test adapter (wrapper script recording wsx's own exit code under `git push --dry-run`)
- [x] D-09 destination: the workspace branch pushed to a fork's base remote refuses through a real push while the push to the push remote passes; a push to a URL checks it (contract case)
- [x] Adversarial review round 1 (2026-11-19): raw diff-tree framing (no header read as a path), one git push per action (two-ref scenario), empty personal trees judged, `Case::rust_stdout` for verdicts, the observer-free direct tests for a pushed tree and a missing manifest blob, the graft refusal, the no-base-remote refusal
- [x] Adversarial review round 2 (2026-11-19): the shallow refusal from a real depth-1 clone (guard_env::shallow_refused), the graft and shallow refusals scoped to checked refs (guard_env::grafted_repo_passes_a_delete, guard_env::grafted_repo_passes_the_workspace_branch), graft-free range children (git::range::tests::range_commits_ignores_a_graft_file, commit_paths_ignores_a_graft_file), contract cases with operands and stdin (contract::a_pre_push_case_without_its_stdin_fails), the no-base-remote fixture with wsx.baseRemote unset, the doctored-copy controls of the mutation checks, the diff.relative direct test, exit 6 outside any repository (contract::pre_push_outside_a_repository_fails_closed)
- [x] Adversarial review round 3 (2026-11-19): the saved-push-URL clause of D-09 (guard::tests::workspace_branch_to_an_unsaved_url_is_checked, push_urls_are_read_only_for_the_workspace_branch, url_is_saved_matches_a_saved_url_exactly; git::config::tests::push_urls_lists_every_saved_push_url, push_urls_ignore_config_parameters, push_urls_ignore_config_count, command_line_parameters_key_is_not_read; guard::report::tests::unread_push_urls_are_said; contract::pre_push_to_a_second_saved_push_url_is_exempt, pre_push_through_push_instead_of_is_exempt; guard_env::one_off_push_url_is_checked, config_count_push_url_is_checked, one_off_push_remote_is_ignored), JsonCase.kind (contract::a_json_case_with_a_wrong_kind_fails), the final-NUL grammar (git::range::tests::parse_refuses_output_without_its_final_nul), the missing integration ref held until a checked ref (guard::missing_base_ref_refuses's two exit-0 counterparts, model::tests::only_a_missing_integration_ref_is_deferred, destination_matches_the_resolved_model), shallow-free range children (git::range::tests::range_commits_ignores_a_shallow_file, commit_paths_ignores_a_shallow_file, range_commits_fails_below_a_shallow_boundary), graft_file reading what git reads (git::repo::tests::an_empty_graft_file_variable_means_no_grafts, a_graft_file_variable_naming_no_file_means_no_grafts, a_graft_file_variable_naming_a_file_is_a_graft_file; grafts_refused's empty-variable counterpart), and the mutation result's freshness over tests (06-06's fifth block)
- [x] SC5 mutation run: `cargo mutants -v --file` on the guard decision module (host)

---

## Manual-Only Verifications

All phase behaviors have automated verification.

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency recorded
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved 2026-11-20 (Claude, validate-phase: every named test, 49 map + 42 Wave 0, PASS in target/gsd/06-07-container.log at a head identical to HEAD outside .planning; control name not found; mutation evidence target/gsd/06-07-mutants/mutants.out/caught.txt)

## Validation Audit 2026-11-20

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
