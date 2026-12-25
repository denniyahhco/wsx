---
phase: "13"
slug: "status-and-doctor"
status: draft
nyquist_compliant: false
wave_0_complete: false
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
| **Estimated runtime** | Not measured for this phase |

---

## Sampling Rate

- **After every task commit:** the task's named tests, chained with `&&`
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** full suite and `scripts/check-in-container.sh` green
- **Max feedback latency:** one task

---

## Per-Task Verification Map

Test names are proposals from research. Task, plan and wave are filled in from the finished plans.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| TBD | TBD | TBD | STAT-01 | — | Branches, remotes and ahead/behind equal git's own answers in a diverged repo | contract | `scripts/check.sh test -E 'test(=contract::status_reports_the_resolved_model)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Diverged repo: status 0, check 1, doctor 1 | contract | `scripts/check.sh test -E 'test(=contract::status_exits_zero_with_divergence)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Cut by record: unrelated PR name is cut, `-pr` name without a record is not | contract | `scripts/check.sh test -E 'test(=contract::status_matches_cuts_by_recorded_source)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Stale record listed with its PR branch gone | contract | `scripts/check.sh test -E 'test(=contract::status_lists_a_cut_whose_pr_branch_is_gone)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Corrupt, empty, dangling, symbolic, missing and malformed records each exit 5 `cut_record_invalid`; control: intact record exits 0 | contract | `scripts/check.sh test -E 'test(=contract::status_refuses_each_broken_cut_record)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Each landed method, not landed, and unrecorded; same verdict as `wsx rm` | contract | `scripts/check.sh test -E 'test(=contract::status_landed_agrees_with_rm)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Prunable, locked-missing, detached and unborn worktrees all listed, exit 0 | contract | `scripts/check.sh test -E 'test(=contract::status_lists_every_worktree)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Depth-1 repo with a recorded merged branch does not exit 6; control: full clone gives a verdict | contract | `scripts/check.sh test -E 'test(=contract::status_in_a_shallow_repo)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Matching rule: a branch gets exactly the records whose source equals it, for any byte names | property | `scripts/check.sh test -E 'test(=status::tests::cuts_match_exactly_their_source)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01 | — | Integration patch-ids are read once for branches sharing a merge base | unit (`counting_git`) | `scripts/check.sh test -E 'test(=status::tests::integration_patches_are_read_once)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-02 | — | 2.53 gives two problems, 2.54 one, 2.55 none; vendor suffix kept; calls are only `--version` below the floor | CLI | `scripts/check.sh test -E 'test(=doctor_separates_the_git_diagnoses)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-02 | — | A higher version never adds a problem, and the floor problem appears exactly when `ensure_version` refuses | property | `scripts/check.sh test -E 'test(=git::spawn::tests::requirements_are_monotonic)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-02 | — | Absent, partial, repeated, foreign and other-origin records; value never printed; no lock taken and config unchanged with `config.lock` present | contract | `scripts/check.sh test -E 'test(=contract::doctor_reports_hook_registration)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-02 | — | Missing base ref is a problem, with divergence and hook modes skipped | contract | `scripts/check.sh test -E 'test(=contract::doctor_reports_a_missing_base_ref)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-02 | — | Doctor's divergence list equals `check --json`'s for every kind | contract | `scripts/check.sh test -E 'test(=contract::doctor_divergence_equals_check)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-02 | — | Healthy repo: exit 0, empty `problems`, nothing skipped, one verdict line | contract | `scripts/check.sh test -E 'test(=contract::doctor_is_quiet_when_healthy)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | STAT-01, STAT-02 | — | Schema, pin and envelope | contract | `scripts/check.sh test -E 'test(=contract::every_command_output_matches_its_schema)'` | ✅ (needs edits) | ⬜ pending |
| TBD | TBD | TBD | STAT-01, STAT-02 | — | Runs with no agent files | harness | `scripts/check.sh test -E 'test(=registry::every_command_runs_in_a_repo_without_agent_files)'` | ✅ (needs edits) | ⬜ pending |
| TBD | TBD | TBD | STAT-01, STAT-02 | — | Output independent of agent files | harness | `scripts/check.sh test -E 'test(=if02_runtime::check_output_does_not_depend_on_agent_files)'` | ✅ (needs edits) | ⬜ pending |

---

## Wave 0 Requirements

- [ ] `Action::Status` and `Action::Doctor` in `tests/harness/action.rs`, with their match arms
- [ ] Contract fixtures: a recorded branch per landed method, a cut-record writer, broken records, a depth-1 clone
- [ ] No framework install needed

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Diagnosis on a real Git below 2.55 | STAT-02 | Fixtures use a fake `git` answering `--version`; no older binary was looked for | Run `wsx doctor` with an older Git first on PATH |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
