---
phase: "10"
slug: "pr-cut-refusal-gates"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-13"
---

# Phase 10 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from
> `10-RESEARCH.md` § Validation Architecture; the planner fills the per-task map.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest 0.9.148 (pinned in `scripts/install-tools.sh`) through `scripts/check.sh`; harness binary `tests/harness/main.rs`; unit tests in `src/`; `tests/cli.rs` |
| **Config file** | `.config/nextest.toml`; `scripts/check.sh` (fixed nextest options, `--no-tests=fail`) |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module::name>)'` (one named test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | ~600 seconds for the full suite (Phase 9 recorded 592 s on the host and 578 s in the image) |

---

## Sampling Rate

- **After every task commit:** that task's named tests, one `scripts/check.sh test -E 'test(=…)'` per test, chained with `&&`
- **After every plan wave:** `scripts/check.sh test -E 'test(/cut/)'` and `scripts/check.sh clippy`
- **Before `/gsd-verify-work`:** `scripts/check.sh all`, `scripts/check.sh deps` and `scripts/check-in-container.sh` green
- **Max feedback latency:** 120 seconds per task-level command

---

## Per-Task Verification Map

Filled by the planner from the plans (one row per task; each task's full command list is in its PLAN.md `<verify>`):

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 10-01-01 | 10-01 | 1 | PRCUT-09 | T-10-02 | The owner confirms the `shared` keyword and Gates A/B, and the change to 04 D-12 (`shared` may overlap `modified`), before any code ships (D-11, one-way) | checkpoint | manual: blocking-human decision recorded in 10-CONTEXT.md | n/a | ✅ green |
| 10-01-02 | 10-01 | 1 | PRCUT-08 | T-10-02 | The owner confirms the backup ref namespace and stamp (D-03, one-way) | checkpoint | manual: blocking-human decision recorded in 10-CONTEXT.md | n/a | ✅ green |
| 10-01-03 | 10-01 | 1 | PRCUT-05, PRCUT-08, PRCUT-09 | T-10-01 | Answers recorded; REQUIREMENTS and ROADMAP amended (D-18); 04-CONTEXT D-12 carries the Phase 10 amendment (confirmed branch) | doc grep | `grep -c '^### Answered at the plan checkpoints' .planning/phases/10-pr-cut-refusal-gates/10-CONTEXT.md` | ✅ | ✅ green |
| 10-02-01 | 10-02 | 2 | PRCUT-09 | T-10-04 | wsx check accepts a workspace addition a `shared` entry covers; control without it reports undeclared_added | harness | `scripts/check.sh test -E 'test(=check::shared_covers_a_workspace_addition::rust)'` | ❌ new | ✅ green |
| 10-02-02 | 10-02 | 2 | PRCUT-09 | T-10-03, T-10-05 | `shared` never overlaps `only`; a personal path is never shared | unit | `scripts/check.sh test -E 'test(=model::manifest::tests::shared_overlapping_only_is_refused)'` | ❌ new | ✅ green |
| 10-03-01 | 10-03 | 2 | PRCUT-04 | T-10-06, T-10-07, T-10-08 | Synthetic personal-path observation refuses and preserves refs, paired with ordinary CLI controls | harness | `scripts/check.sh test -E 'test(=cut::tests::audit_refuses_synthetic_personal_path)'` | ❌ new | ✅ green |
| 10-03-02 | 10-03 | 2 | PRCUT-04 | T-10-09 | cut JSON is schema v2, pinned; cut.v1 unchanged | contract | `scripts/check.sh test -E 'test(=cut::report::tests::cut_json_names_each_personal_path_leak)' && scripts/check.sh test -E 'test(=contract::schema_files_match_their_pins)'` | ❌ new | ✅ green |
| 10-04-01 | 10-04 | 3 | PRCUT-09 | T-10-10, T-10-11 | An undeclared workspace path refuses before the fetch; the control declares it `shared` | harness | `scripts/check.sh test -E 'test(=cut::undeclared_workspace_path_refuses_first::rust)'` | ❌ new | ✅ green |
| 10-04-02 | 10-04 | 3 | PRCUT-09 | T-10-12 | Gate A JSON reports fetched false; a behind workspace is told to sync; Phase 9 cut fixtures declare `shared src` | contract | `scripts/check.sh test -E 'test(=contract::cut_refuses_an_unclassified_workspace_path_before_fetching)' && scripts/check.sh test -E 'test(=contract::cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref)'` | ❌ new | ✅ green |
| 10-05-01 | 10-05 | 4 | PRCUT-09 | T-10-16 | An unauthorized new PR path refuses after replay; a workspace-declared root publishes | contract | `scripts/check.sh test -E 'test(=contract::cut_refuses_an_unauthorized_new_path)' && scripts/check.sh test -E 'test(=contract::cut_accepts_a_shared_entry_committed_on_the_workspace_branch)'` | ❌ new | ✅ green |
| 10-05-02 | 10-05 | 4 | PRCUT-09 | T-10-13, T-10-14, T-10-15, T-10-38 | Gate B direct-only: an entry from a landed feature refuses; the same entry committed directly passes. With no fork point on the workspace's full first-parent line nothing authorizes, so a new path refuses; the control forks from the workspace and passes (D-13) | contract | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_shared_entry_that_arrived_through_a_landed_feature)' && scripts/check.sh test -E 'test(=contract::cut_accepts_a_shared_entry_committed_on_the_workspace_branch)' && scripts/check.sh test -E 'test(=contract::cut_refuses_a_new_path_when_no_workspace_commit_is_a_fork_point)' && scripts/check.sh test -E 'test(=contract::cut_accepts_a_new_path_when_the_source_forks_from_the_rebuilt_workspace)'` | ❌ new | ✅ green |
| 10-05-03 | 10-05 | 4 | PRCUT-09 | T-10-16 | Fixtures that mean to publish outside src declare their roots; the suite stays green | contract | `scripts/check.sh test -E 'test(=contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path)'` | ✅ | ✅ green |
| 10-06-01 | 10-06 | 5 | PRCUT-08 | T-10-17 | A recorded re-cut replaces branch and record in one transaction, no backup | contract | `scripts/check.sh test -E 'test(=contract::cut_run_twice_replaces_the_recorded_result)'` | ❌ new | ✅ green |
| 10-06-02 | 10-06 | 5 | PRCUT-08 | T-10-18 | Each other existing PR branch and an unknown record version refuse with their own reason | contract/harness | `scripts/check.sh test -E 'test(=cut::recut_replaces_the_recorded_result::rust)' && scripts/check.sh test -E 'test(=contract::cut_refuses_commits_added_on_top_of_the_recorded_pr_tip)'` | ❌ new | ✅ green |
| 10-06-03 | 10-06 | 5 | PRCUT-08 | T-10-19, T-10-20 | Held PR branches refuse (before fetch and after prepare); upstream config refuses only on create | contract | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_pr_branch_checked_out_elsewhere)' && scripts/check.sh test -E 'test(=contract::cut_refuses_a_holder_that_appears_after_prepare)'` | ❌ new | ✅ green |
| 10-07-01 | 10-07 | 6 | PRCUT-08 | T-10-21, T-10-22 | `--force` replaces and writes the backup ref at the old tip in the same transaction; both CUT_USAGE pins expect `[--force]` | contract/unit/cli | `scripts/check.sh test -E 'test(=contract::cut_force_replaces_a_branch_and_keeps_a_backup)' && scripts/check.sh test -E 'test(=cut::backup::tests::stamp_matches_utc_vectors)' && scripts/check.sh test -E 'test(=cut_with_two_names_exits_with_usage)'` | ❌ new | ✅ green |
| 10-07-02 | 10-07 | 6 | PRCUT-08 | T-10-21, T-10-23 | `--force` lists discards before publishing, stays atomic, never passes holders or unknown records; the harness pins of the forcible refusals carry the `--force` hint | contract/harness | `scripts/check.sh test -E 'test(=contract::cut_force_lists_the_commits_it_discards)' && scripts/check.sh test -E 'test(=contract::cut_refuses_a_pr_branch_checked_out_elsewhere_even_with_force)' && scripts/check.sh test -E 'test(=cut::existing_pr_branch_with_extra_commits::rust)' && scripts/check.sh test -E 'test(=cut::recut_replaces_the_recorded_result::rust)'` | ❌ new (the two scenarios re-pinned) | ✅ green |
| 10-08-01 | 10-08 | 7 | PRCUT-08 | T-10-21, T-10-37 | A harness scenario runs `cut --force` and the backup ref holds the old PR tip; the control refuses with no_record | harness | `scripts/check.sh test -E 'test(=cut::force_keeps_discarded_commits::rust)'` | ❌ new | ✅ green |
| 10-08-02 | 10-08 | 7 | PRCUT-05 | T-10-36 | The harness maps `--allow-incomplete REASON` to argv in order; the oracle declines it | unit (harness) | `scripts/check.sh test -E 'test(=rust::every_action_maps_to_a_wsx_command)'` | ✅ (cases added) | ✅ green |
| 10-09-01 | 10-09 | 8 | PRCUT-05 | T-10-25 | Scoped plus unscoped refuses, naming the left-out commit; a landed one is recorded | harness | `scripts/check.sh test -E 'test(=cut::scoped_and_unscoped_commits::rust)'` | ✅ (Rust side enabled) | ✅ green |
| 10-09-02 | 10-09 | 8 | PRCUT-05 | T-10-26, T-10-27 | A reverted upstream change is a gap; a landed one is accounted for; the record accounts for every source commit | unit/contract | `scripts/check.sh test -E 'test(=git::merge::tests::trial_pick_reverted_change_is_a_gap)' && scripts/check.sh test -E 'test(=contract::cut_record_accounts_for_every_source_commit_since_the_fork)'` | ❌ new | ✅ green |
| 10-10-01 | 10-10 | 9 | PRCUT-05 | T-10-28 | `--allow-incomplete` publishes and shows the reason beside each left-out commit; both CUT_USAGE pins expect it | contract/cli | `scripts/check.sh test -E 'test(=contract::cut_allow_incomplete_reports_the_reason_beside_each_left_out_commit)' && scripts/check.sh test -E 'test(=cut_with_two_names_exits_with_usage)'` | ❌ new | ✅ green |
| 10-10-02 | 10-10 | 9 | PRCUT-05 | T-10-29, T-10-30 | The record keeps the reason and left-out commits; an empty reason exits 2 | harness/cli | `scripts/check.sh test -E 'test(=cut::allow_incomplete_prints_the_reason::rust)' && scripts/check.sh test -E 'test(=cut_with_an_empty_allow_incomplete_reason_exits_with_usage)'` | ❌ new | ✅ green |
| 10-11-01 | 10-11 | 10 | PRCUT-05 | T-10-31 | Synthetic unexplained path refuses, and a verified upstream rename passes (D-15) | harness | `scripts/check.sh test -E 'test(=cut::tests::fidelity_refuses_synthetic_unexplained_path)'` | ❌ new | ✅ green |
| 10-11-02 | 10-11 | 10 | PRCUT-05 | T-10-32, T-10-33 | Rename provenance from touched paths only; no flag passes check 2 | unit/contract | `scripts/check.sh test -E 'test(=git::replay::tests::renames_from_touched_paths_only)' && scripts/check.sh test -E 'test(=cut::tests::cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force)'` | ❌ new | ✅ green |
| 10-12-01 | 10-12 | 11 | PRCUT-04, PRCUT-05, PRCUT-08, PRCUT-09 | T-10-34 | docs/cut.md lists every cut.v2 refusal kind | unit | `scripts/check.sh test -E 'test(=cut::report::tests::cut_doc_names_every_refusal_kind)'` | ✅ (repointed to v2) | ✅ green |
| 10-12-02 | 10-12 | 11 | PRCUT-04, PRCUT-05, PRCUT-08, PRCUT-09 | T-10-35 | docs/cut.md explains shared declarations, re-cut, --force, --allow-incomplete, record lines and limits | doc grep | `test "$(grep -c 'git update-ref -d refs/wsx/backup/' docs/cut.md)" -ge 1` | ✅ | ✅ green |
| 10-12-03 | 10-12 | 11 | all | T-10-SC | Phase gate: full suite, cargo-deny, pinned container | suite | `scripts/check.sh all && scripts/check.sh deps && scripts/check-in-container.sh` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

Evidence (validate-phase, 2026-12-13, HEAD `9da1e41`): each of the 37 distinct test names above matches exactly one entry in `cargo nextest list` (1820 tests), so their union is safe to run once. `scripts/check.sh test -E '<union>'` gave `37 tests run: 37 passed`. The two doc greps return 1. Both 10-01 checkpoints are recorded under `### Answered at the plan checkpoints` in 10-CONTEXT.md (the owner answered; Jev answered neither). Phase gate: `scripts/check-in-container.sh` exit 0, `1820 tests run: 1820 passed, 27 skipped`, `all OK` (log `target/gsd/10-validate-container.log`); `scripts/check.sh deps` exit 0. Host `check.sh all` on `a3bdf4b` (no src/tests/docs/Cargo/scripts change since) is carried forward.

---

## Wave 0 Requirements

- [x] `docs/json/cut.v2.schema.json`, the `SCHEMA_PINS` entry and `schema_version: 2` (D-16): plan 10-03 Task 2
- [x] Harness: `Action::Cut { force, allow_incomplete }`, the oracle `not_implemented` mapping, `wsx_argv` flags (10-08 Tasks 1-2) and a backup ref-name placeholder `{stamp}` (10-07 Task 2)
- [x] `RefUpdate::Update` with a unit test of the emitted line: plan 10-06 Task 1
- [x] Manifest `shared` entry parsing (D-11) before the Gate A/B tasks: plan 10-02; cut fixtures declare `shared src` through `cut_config` and `cut_contract` (10-04 Task 2), other roots only in the tests that publish them (10-05 Task 3)

---

## Manual-Only Verifications

All phase behaviors have automated verification.

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 120s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved 2026-12-13 (validate-phase on 9da1e41: 37/37 mapped tests green, doc greps hold, check-in-container all OK 1820 passed, deps OK)

## Approved evidence limits

Plans 10-03 and 10-11 exercise the production validators and report renderers with synthetic inputs. Pair failing and passing controls with ordinary CLI refusal and success cases. The original replay-time alteration path remains unverified end to end.

## Validation Audit 2026-12-14

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
