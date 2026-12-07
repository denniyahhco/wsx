---
phase: "7"
slug: "workspace-sync"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-11-24"
---

# Phase 7 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Seeded from 07-RESEARCH.md `## Validation Architecture`; test names are proposed there and fixed by the plans.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest (pinned in `scripts/install-tools.sh`): Rust unit tests + the `tests/harness` integration binary |
| **Config file** | `.config/nextest.toml` |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module::name>)'` (one test per command, chained with `&&`; `--no-tests=fail` is always set) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | about 150 s for `scripts/check.sh test` (one run, 2026-12-07) |

---

## Sampling Rate

- **After every task commit:** the task's named tests, one `scripts/check.sh test -E 'test(=...)'` per test, chained with `&&`
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** `scripts/check.sh all` and `scripts/check-in-container.sh all` green
- **Max feedback latency:** one named test run

---

## Per-Requirement Verification Map

Task IDs are filled in by the plans. Each row must keep a negative control where research names one.

| Requirement / SC | Behavior | Test Type | Automated Command (proposed) | File Exists | Status |
|------------------|----------|-----------|------------------------------|-------------|--------|
| WSYNC-01 / SC1 | merge from the workspace worktree matches the oracle; record ref expected on the Rust side only (D-18) | scenario | `scripts/check.sh test -E 'test(=sync::self_test::rust)' && scripts/check.sh test -E 'test(=sync::self_test::oracle)'` | ✅ | ✅ green |
| WSYNC-01 / SC1 | sync run from another worktree merges in the workspace worktree | scenario `fixed:` | `scripts/check.sh test -E 'test(=sync::sync_from_feature_worktree::rust)'` | ✅ | ✅ green |
| WSYNC-01 | env scrub: merge lands on the workspace worktree, not the caller's (leak control) | unit | `scripts/check.sh test -E 'test(=git::merge::tests::merge_in_sibling_ignores_hook_git_dir)'` | ✅ | ✅ green |
| WSYNC-01 / D-09 | exact message and parent order under `merge.log` / `merge.ff=only` | unit | `scripts/check.sh test -E 'test(=git::merge::tests::merge_message_is_exact_under_merge_log)' && scripts/check.sh test -E 'test(=git::merge::tests::merge_is_real_under_merge_ff_only)'` | ✅ | ✅ green |
| WSYNC-01 / SC2 / D-07 | dirty (staged, unstaged, submodule) refused, nothing changed; untracked-only passes (control) | scenario + unit | `scripts/check.sh test -E 'test(=sync::dirty_workspace_refused::rust)' && scripts/check.sh test -E 'test(=git::worktrees::tests::untracked_only_is_clean)'` | ✅ | ✅ green |
| WSYNC-01 / SC2 / D-12 | workspace branch checked out nowhere / detached refused | scenario | `scripts/check.sh test -E 'test(=sync::workspace_not_checked_out::rust)'` | ✅ | ✅ green |
| D-12 | in-progress operation named; missing holder → stale-worktree exit 5 | unit | `scripts/check.sh test -E 'test(=sync::tests::rebase_in_progress_is_refused_by_name)' && scripts/check.sh test -E 'test(=sync::tests::missing_holder_is_stale_worktree)'` | ✅ | ✅ green |
| WSYNC-01 / SC3 | conflict from another worktree aborted, no MERGE_HEAD, paths byte-safe | scenario + unit | `scripts/check.sh test -E 'test(=sync::conflict_from_feature_worktree::rust)' && scripts/check.sh test -E 'test(=git::merge::tests::conflict_paths_are_raw_bytes)'` | ✅ | ✅ green |
| D-07 | untracked overwrite reported, nothing changed | scenario | `scripts/check.sh test -E 'test(=sync::untracked_would_be_overwritten::rust)'` | ✅ | ✅ green |
| WSYNC-02 / SC1 | up to date: exit 0, no commit, record written | scenario | `scripts/check.sh test -E 'test(=sync::already_up_to_date::rust)'` | ✅ | ✅ green |
| WSYNC-02 / SC3 | conflict run in the workspace worktree left in git's conflict state, files named | scenario | `scripts/check.sh test -E 'test(=sync::conflict_in_workspace_worktree::rust)'` | ✅ | ✅ green |
| WSYNC-03 / SC4 / D-06 / D-17 | ff when checked out nowhere; stale with path when checked out (Parity + pinned output + JSON case); diverged left alone | scenario + contract + unit | `scripts/check.sh test -E 'test(=sync::stale_checked_out_integration::rust)' && scripts/check.sh test -E 'test(=sync::tests::diverged_local_integration_is_left_alone)'` | ✅ | ✅ green |
| WSYNC-04 / SC5 | rewrite refused with no merge; ordinary advance (control) merges | scenario | `scripts/check.sh test -E 'test(=sync::integration_rewritten_refused::rust)'` | ✅ | ✅ green |
| WSYNC-04 / D-02 / D-14 | TOFU record written; graft and shallow refused (graft known-positive) | unit | `scripts/check.sh test -E 'test(=sync::report::tests::first_sync_says_no_record_existed)' && scripts/check.sh test -E 'test(=sync::tests::grafted_repo_is_refused)' && scripts/check.sh test -E 'test(=sync::tests::shallow_repo_is_refused)'` | ✅ | ✅ green |
| D-05 / D-16 | failed fetch exit 6, nothing changed; removed remote exit 4 | scenario | `scripts/check.sh test -E 'test(=sync::fork_layout::rust)'` | ✅ | ✅ green |
| D-18 | missing or wrong record ref fails the Rust side (negative control) | harness unit | `scripts/check.sh test -E 'test(=outcome::rust_refs_report_a_missing_record)' && scripts/check.sh test -E 'test(=outcome::rust_refs_report_a_record_at_another_object)' && scripts/check.sh test -E 'test(=scenario::rust_refs_are_not_applied_to_the_oracle_side)'` | ✅ | ✅ green |
| IF-01 / D-15 | schema pinned; exit-1 payload carries `refusal`, no `error` key | contract | `scripts/check.sh test -E 'test(=contract::every_command_output_matches_its_schema)' && scripts/check.sh test -E 'test(=contract::every_command_prints_one_json_object)'` | ✅ | ✅ green |
| IF-02 | sync runs in a repo without agent files | registry | `scripts/check.sh test -E 'test(=registry::every_command_runs_in_a_repo_without_agent_files)' && scripts/check.sh test -E 'test(=registry::every_scenario_is_well_formed)'` | ✅ | ✅ green |
| WSYNC-01 / SC3 (07-06 abort proof) | a failed `git merge --abort` in the sibling worktree is reported as `merge_not_aborted` naming that worktree; control: a successful abort | unit | `scripts/check.sh test -E 'test(=sync::tests::failed_abort_elsewhere_is_merge_not_aborted)' && scripts/check.sh test -E 'test(=sync::tests::own_conflict_elsewhere_is_aborted)'` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] New sync scenarios in `tests/harness/sync.rs` (RED first)
- [x] Rust-side-only ref expectation in the harness comparator (D-18) with its negative control
- [x] `docs/json/sync.v1.schema.json` and its pin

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

**Approval:** validated 2026-12-07 (validate-phase audit: every mapped test passed by name in one full `scripts/check.sh test` run)

## Validation Audit 2026-12-07

| Metric | Count |
|---|---|
| Gaps found | 1 |
| Resolved | 0 |
| Escalated | 0 |
| Mapped tests run green | 30 |

## Validation Audit 2026-12-07

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
| Mapped tests run green | 32 |
