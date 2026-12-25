---
phase: "13"
slug: "status-and-doctor"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-24"
---

# Phase 13 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest, with proptest in `src` test modules |
| **Config file** | `.config/nextest.toml` |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module>::<name>)'`, one test per command |
| **Full suite command** | `scripts/check.sh all` |
| **Measured runtime** | Tests of the full suite: 259 s on the host, 226 s in the container |

---

## Sampling Rate

- **After every task commit:** the task's named tests, chained with `&&`
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** full suite and `scripts/check-in-container.sh` green
- **Max feedback latency:** one task

---

## Per-Task Verification Map

From the finished plans. `13-NN-Tk` is task k of `13-NN-PLAN.md`. A test marked W0 did not exist before the phase: the
task that needed it wrote it, so there is no separate Wave 0 plan. The statuses are from the full runs on the host and
in the pinned container at `1639dff`, where every test named here passed (2050 passed, 27 skipped in each).

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 13-01-T1 | 13-01 | 2 | STAT-01 | T-13-02 | Branches, remotes and ahead/behind equal git's own answers in a diverged repo | contract | `scripts/check.sh test -E 'test(=contract::status_reports_the_resolved_model)'` | ✅ (W0) | ✅ green |
| 13-01-T3 | 13-01 | 2 | STAT-01 | — | Diverged repo: status 0, check 1, equal `problems` (doctor 1 is in `contract::doctor_divergence_equals_check`) | contract | `scripts/check.sh test -E 'test(=contract::status_exits_zero_with_divergence)'` | ✅ (W0) | ✅ green |
| 13-06-T2 | 13-06 | 3 | STAT-01 | T-13-14 | Cut by record: unrelated PR name is cut, `-pr` name without a record is not | contract | `scripts/check.sh test -E 'test(=contract::status_matches_cuts_by_recorded_source)'` | ✅ (W0) | ✅ green |
| 13-06-T2 | 13-06 | 3 | STAT-01 | — | Stale record listed with its PR branch gone | contract | `scripts/check.sh test -E 'test(=contract::status_lists_a_cut_whose_pr_branch_is_gone)'` | ✅ (W0) | ✅ green |
| 13-06-T3 | 13-06 | 3 | STAT-01 | T-13-13 | Corrupt, empty, dangling, symbolic, missing and malformed records each exit 5 `cut_record_invalid`; control: intact record exits 0 | contract | `scripts/check.sh test -E 'test(=contract::status_refuses_each_broken_cut_record)'` | ✅ (W0) | ✅ green |
| 13-08-T1 | 13-08 | 4 | STAT-01 | T-13-17 | Each landed method, not landed, and unrecorded; same verdict as `wsx rm` | contract | `scripts/check.sh test -E 'test(=contract::status_landed_agrees_with_rm)'` | ✅ (W0) | ✅ green |
| 13-06-T1 | 13-06 | 3 | STAT-01 | T-13-15 | Prunable, locked-missing, detached and unborn worktrees all listed, exit 0 | contract | `scripts/check.sh test -E 'test(=contract::status_lists_every_worktree)'` | ✅ (W0) | ✅ green |
| 13-08-T2 | 13-08 | 4 | STAT-01 | T-13-17 | Depth-1 repo with a recorded merged branch does not exit 6; control: full clone gives a verdict | contract | `scripts/check.sh test -E 'test(=contract::status_in_a_shallow_repo)'` | ✅ (W0) | ✅ green |
| 13-06-T2 | 13-06 | 3 | STAT-01 | — | Matching rule: a branch gets exactly the records whose source equals it, for any byte names | property | `scripts/check.sh test -E 'test(=status::tests::cuts_match_exactly_their_source)'` | ✅ (W0) | ✅ green |
| 13-08-T3 | 13-08 | 4 | STAT-01 | T-13-12 | Integration patch-ids are read once for branches sharing a merge base | unit (`counting_git`) | `scripts/check.sh test -E 'test(=status::tests::integration_patches_are_read_once)'` | ✅ (W0) | ✅ green |
| 13-09-T2 | 13-09 | 5 | STAT-02 | T-13-19 | 2.53 gives two problems, 2.54 one, 2.55 none; vendor suffix kept; calls are only `--version` below the floor | CLI | `scripts/check.sh test -E 'test(=doctor_separates_the_git_diagnoses)'` | ✅ (W0) | ✅ green |
| 13-02-T2 | 13-02 | 1 | STAT-02 | T-13-05 | A higher version never adds a problem, and the floor problem appears exactly when `ensure_version` refuses | property | `scripts/check.sh test -E 'test(=git::spawn::tests::requirements_are_monotonic)'` | ✅ (W0) | ✅ green |
| 13-10-T2 | 13-10 | 6 | STAT-02 | T-13-07, T-13-20 | Absent, partial, repeated, foreign and other-origin records; value never printed; no lock taken and config unchanged with `config.lock` present | contract | `scripts/check.sh test -E 'test(=contract::doctor_reports_hook_registration)'` | ✅ (W0) | ✅ green |
| 13-10-T1 | 13-10 | 6 | STAT-02 | T-13-23 | Missing base ref is a problem, with divergence and hook modes skipped | contract | `scripts/check.sh test -E 'test(=contract::doctor_reports_a_missing_base_ref)'` | ✅ (W0) | ✅ green |
| 13-10-T3 | 13-10 | 6 | STAT-02 | — | Doctor's divergence list equals `check --json`'s for every kind; status 0, check 1, doctor 1 | contract | `scripts/check.sh test -E 'test(=contract::doctor_divergence_equals_check)'` | ✅ (W0) | ✅ green |
| 13-09-T1 | 13-09 | 5 | STAT-02 | T-13-21 | Healthy repo: exit 0, empty `problems`, nothing skipped, one verdict line | contract | `scripts/check.sh test -E 'test(=contract::doctor_is_quiet_when_healthy)'` | ✅ (W0) | ✅ green |
| 13-01-T1, 13-09-T1 | 13-01, 13-09 | 2, 5 | STAT-01, STAT-02 | — | Schema, pin and envelope | contract | `scripts/check.sh test -E 'test(=contract::every_command_output_matches_its_schema)'` | ✅ (edited) | ✅ green |
| 13-01-T1, 13-09-T1 | 13-01, 13-09 | 2, 5 | STAT-01, STAT-02 | T-13-03 | Runs with no agent files | harness | `scripts/check.sh test -E 'test(=registry::every_command_runs_in_a_repo_without_agent_files)'` | ✅ (edited) | ✅ green |
| 13-10-T3 | 13-10 | 6 | STAT-01, STAT-02 | — | Output independent of agent files | harness | `scripts/check.sh test -E 'test(=if02_runtime::check_output_does_not_depend_on_agent_files)'` | ✅ (edited) | ✅ green |
| 13-01-T1 | 13-01 | 2 | STAT-01 | T-13-03 | Status in a repo with no agent files: exit 0, nothing changed | harness | `scripts/check.sh test -E 'test(=status::status_no_gsd_repo::rust)'` | ✅ (W0) | ✅ green |
| 13-01-T2 | 13-01 | 2 | STAT-01 | T-13-04 | Shallow and grafted history are marked; control: neither | contract | `scripts/check.sh test -E 'test(=contract::status_marks_shallow_and_grafted_history)'` | ✅ (W0) | ✅ green |
| 13-12-T3 | 13-12 | 1 | STAT-01 | T-13-25 | git's left-right answer round-trips; anything else is refused | property | `scripts/check.sh test -E 'test(=git::range::tests::left_right_counts_round_trip)'` | ✅ (W0) | ✅ green |
| 13-01-T3 | 13-01 | 2 | STAT-01 | — | Report on stdout; on stderr with `--json` | contract | `scripts/check.sh test -E 'test(=contract::status_prints_its_report_on_stdout)'` | ✅ (W0) | ✅ green |
| 13-09-T2 | 13-09 | 5 | STAT-01 | T-13-19 | Status on an old Git: exit 6, only `--version` runs | CLI | `scripts/check.sh test -E 'test(=git_compatibility_refuses_before_effects)'` | ✅ (edited) | ✅ green |
| 13-02-T2 | 13-02 | 1 | STAT-02 | T-13-05 | Each version has its own diagnoses, vendor suffix kept | unit | `scripts/check.sh test -E 'test(=git::spawn::tests::each_git_version_has_its_own_diagnoses)'` | ✅ (W0) | ✅ green |
| 13-02-T2 | 13-02 | 1 | STAT-02 | T-13-05 | The probe reports without refusing; a later command still refuses | unit | `scripts/check.sh test -E 'test(=git::spawn::tests::version_probe_reports_without_refusing)'` | ✅ (W0) | ✅ green |
| 13-03-T2 | 13-03 | 1 | STAT-02 | T-13-07 | The lock-free read judges every state as the installer does | unit | `scripts/check.sh test -E 'test(=git::config::tests::hooks_classify_as_the_installer_judges)'` | ✅ (W0) | ✅ green |
| 13-03-T2 | 13-03 | 1 | STAT-02 | T-13-08 | The read works with `config.lock` held and changes nothing | unit | `scripts/check.sh test -E 'test(=git::config::tests::hooks_classify_without_locking)'` | ✅ (W0) | ✅ green |
| 13-04-T1 | 13-04 | 1 | STAT-01 | T-13-11 | The commit guard still refuses every broken cut record | contract | `scripts/check.sh test -E 'test(=contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches)'` | ✅ | ✅ green |
| 13-04-T3 | 13-04 | 1 | STAT-01 | T-13-09 | Every broken record shape fails the read by name; control: intact | unit | `scripts/check.sh test -E 'test(=cut::record::tests::every_broken_record_fails_the_read)'` | ✅ (W0) | ✅ green |
| 13-04-T3 | 13-04 | 1 | STAT-01 | — | No records reads empty; intact ones in byte order, loose and packed | unit | `scripts/check.sh test -E 'test(=cut::record::tests::intact_records_are_read_in_name_order)'` | ✅ (W0) | ✅ green |
| 13-04-T3 | 13-04 | 1 | STAT-01 | T-13-10 | A leftover lock file is not a record | unit | `scripts/check.sh test -E 'test(=cut::record::tests::a_leftover_lock_file_is_no_record)'` | ✅ (W0) | ✅ green |
| 13-05-T2 | 13-05 | 1 | STAT-01 | T-13-12 | One merge base, one read of the integration patches | unit (`counting_git`) | `scripts/check.sh test -E 'test(=worktree::landed::tests::branches_with_one_merge_base_read_the_integration_once)'` | ✅ (W0) | ✅ green |
| 13-05-T2 | 13-05 | 1 | STAT-01 | T-13-12 | Shared patches never change a verdict | unit | `scripts/check.sh test -E 'test(=worktree::landed::tests::sharing_gives_each_branch_its_own_verdict)'` | ✅ (W0) | ✅ green |
| 13-07-T1 | 13-07 | 2 | STAT-01 | T-13-16 | Kept gix reads still match git once the ahead/behind walk is gone | unit | `scripts/check.sh test -E 'test(=git::reads::tests::merge_base_matches_git)'` | ✅ | ✅ green |
| 13-08-T3 | 13-08 | 4 | STAT-01 | T-13-18 | A timed-out landed check marks only its branch | unit | `scripts/check.sh test -E 'test(=status::tests::a_timed_out_check_marks_only_its_branch)'` | ✅ (W0) | ✅ green |
| 13-08-T3 | 13-08 | 4 | STAT-01 | T-13-17 | Any other failure of the check fails the run | unit | `scripts/check.sh test -E 'test(=status::tests::another_check_failure_fails_the_run)'` | ✅ (W0) | ✅ green |
| 13-09-T1 | 13-09 | 5 | STAT-02 | — | Doctor in a repo with no agent files: exit 0, nothing changed | harness | `scripts/check.sh test -E 'test(=doctor::doctor_no_gsd_repo::rust)'` | ✅ (W0) | ✅ green |
| 13-13-T3 | 13-13 | 3 | STAT-02 | — | Problems keep one fixed order for any input | property | `scripts/check.sh test -E 'test(=doctor::tests::problems_keep_one_fixed_order)'` | ✅ (W0) | ✅ green |
| 13-13-T3 | 13-13 | 3 | STAT-02 | T-13-21 | A run with a skipped check never reads as healthy | property | `scripts/check.sh test -E 'test(=doctor::tests::a_skipped_check_never_reads_as_healthy)'` | ✅ (W0) | ✅ green |
| 13-10-T3 | 13-10 | 6 | STAT-02 | — | Every other error keeps check's exit code and kind | contract | `scripts/check.sh test -E 'test(=contract::doctor_keeps_every_other_error)'` | ✅ (W0) | ✅ green |
| 13-12-T1 | 13-12 | 1 | STAT-01, STAT-02 | — | Check's output is unchanged after its evaluation is split from the resolve | unit | `scripts/check.sh test -E 'test(=check::report::tests::staleness_line_names_both_times)'` | ✅ | ✅ green |
| 13-12-T3 | 13-12 | 1 | STAT-01 | T-13-26 | Ahead and behind equal git's counts in both directions, beside a graft and a shallow file too | unit | `scripts/check.sh test -E 'test(=git::range::tests::ahead_behind_counts_match_git)'` | ✅ (W0) | ✅ green |
| 13-13-T1 | 13-13 | 3 | STAT-02 | T-13-20 | The installer's hook wording and JSON are unchanged after doctor shares them | harness | `scripts/check.sh test -E 'test(=install_hooks::registration_respects_exact_keys_and_origins)'` | ✅ | ✅ green |
| 13-13-T3 | 13-13 | 3 | STAT-02 | T-13-21 | Below the floor only `--version` runs, and four checks are listed as skipped; control: 2.55 runs more | unit | `scripts/check.sh test -E 'test(=doctor::tests::an_unsupported_git_runs_nothing_else)'` | ✅ (W0) | ✅ green |
| 13-11-T1 | 13-11 | 7 | STAT-01, STAT-02 | — | The JSON and exit-code documents list both commands and their stream and exit rules | shell | the command in 13-11-PLAN.md Task 1 | ✅ (edited) | ✅ green |
| 13-11-T2 | 13-11 | 7 | STAT-01, STAT-02 | — | docs/status.md names every field, kind, reason, landed state and skipped check in both schemas; control: a removed value is named | contract | `scripts/check.sh test -E 'test(=contract::status_document_names_every_schema_value)'` | ✅ (W0) | ✅ green |
| 13-11-T2 | 13-11 | 7 | STAT-01, STAT-02 | T-13-24 | docs/status.md has both parts and is linked from five documents | shell | the second command in 13-11-PLAN.md Task 2 | ✅ (W0) | ✅ green |
| 13-11-T3 | 13-11 | 7 | STAT-01, STAT-02 | T-13-SC | Full suite on the host and in the pinned container | suite | `scripts/check.sh all`, `scripts/check.sh deps`, `scripts/check-in-container.sh` | ✅ | ✅ green |

---

## Wave 0 Requirements

- [x] `Action::Status` and `Action::Doctor` in `tests/harness/action.rs`, with their match arms
- [x] Contract fixtures: a recorded branch per landed method, a cut-record writer, broken records, a depth-1 clone
- [x] No framework install needed

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Diagnosis on a real Git below 2.55 | STAT-02 | Fixtures use a fake `git` answering `--version` | Run `wsx doctor` with an older Git first on PATH. Done by the executor on 2026-12-25 with real Git 2.53.0 and 2.47.3: exit 1, two requirements, four skipped checks (13-11-SUMMARY.md). Not run with a real 2.54 or a vendor suffix |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** [auto] validated 2026-12-25 against the full gate at 81e6e90 (2075 passed, 27 skipped on the host and twice in the container): every test this map names passed there. The review fixes added tests listed in 13-REVIEW-DISPOSITION.md.

## Validation Audit 2026-12-25

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
