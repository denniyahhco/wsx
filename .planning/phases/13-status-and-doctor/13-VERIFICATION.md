---
phase: 13-status-and-doctor
verified: 2026-12-25T08:25:48Z
verified_head: da20ac00dda864927e98b56b584e641874f49815
status: human_needed
score: 71/71 must-haves verified
covered_files:
  - .planning/phases/13-status-and-doctor/13-01-PLAN.md
  - .planning/phases/13-status-and-doctor/13-01-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-02-PLAN.md
  - .planning/phases/13-status-and-doctor/13-02-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-03-PLAN.md
  - .planning/phases/13-status-and-doctor/13-03-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-04-PLAN.md
  - .planning/phases/13-status-and-doctor/13-04-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-05-PLAN.md
  - .planning/phases/13-status-and-doctor/13-05-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-06-PLAN.md
  - .planning/phases/13-status-and-doctor/13-06-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-07-PLAN.md
  - .planning/phases/13-status-and-doctor/13-07-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-08-PLAN.md
  - .planning/phases/13-status-and-doctor/13-08-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-09-PLAN.md
  - .planning/phases/13-status-and-doctor/13-09-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-10-PLAN.md
  - .planning/phases/13-status-and-doctor/13-10-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-11-PLAN.md
  - .planning/phases/13-status-and-doctor/13-11-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-12-PLAN.md
  - .planning/phases/13-status-and-doctor/13-12-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-13-PLAN.md
  - .planning/phases/13-status-and-doctor/13-13-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-CONTEXT.md
  - .planning/phases/13-status-and-doctor/13-REVIEW-DISPOSITION.md
  - .planning/phases/13-status-and-doctor/13-REVIEW.md
  - .planning/phases/13-status-and-doctor/13-SECURITY.md
  - .planning/phases/13-status-and-doctor/13-VALIDATION.md
  - Cargo.lock
  - Cargo.toml
  - README.md
  - docs/cut.md
  - docs/exit-codes.md
  - docs/guard.md
  - docs/json/README.md
  - docs/json/doctor.v1.schema.json
  - docs/json/status.v1.schema.json
  - docs/status.md
  - docs/worktree.md
  - rust-toolchain.toml
  - scripts/check.sh
  - src/check/mod.rs
  - src/check/report.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/record.rs
  - src/doctor/mod.rs
  - src/doctor/report.rs
  - src/exit.rs
  - src/git/config.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/patches.rs
  - src/git/range.rs
  - src/git/reads.rs
  - src/git/refs.rs
  - src/git/repo.rs
  - src/git/spawn.rs
  - src/git/worktrees.rs
  - src/guard/pre_commit.rs
  - src/main.rs
  - src/model/mod.rs
  - src/status/mod.rs
  - src/status/report.rs
  - src/worktree/landed.rs
  - src/worktree/mod.rs
  - src/worktree/rm.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/doctor.rs
  - tests/harness/hooks.rs
  - tests/harness/if02_runtime.rs
  - tests/harness/install_hooks.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/status.rs
covered_digest: "v4:sha256:87a22c937124230884f6d222d25cb1ab92d998d2010bbe0a93444c67a65e10bc"
behavior_unverified: 0
overrides_applied: 0
decision_coverage:
  honored: 28
  total: 32
  not_honored: [D-29, D-30, D-31, D-32]
human_verification:
  - test: "Decide WR-01: should `wsx doctor` report a disabled Git event (`hook.pre-commit.enabled=false` or `hook.pre-push.enabled=false`)?"
    expected: "Operator decision: a problem with exit 1, a notice with exit 0, or no change. Today, with the event disabled, `git hook list` says `event-disabled` and doctor says \"healthy, no problems found\", exit 0, with no notice in either output"
    why_human: "No success criterion or decision covers it. D-13 ties doctor to the installer's classification, and docs/guard.md calls these keys the user's own policy"
  - test: "Decide WR-02: should `wsx doctor` treat an unconfigured repository (`wsx.sourceBranch` not set) as a problem?"
    expected: "Operator decision: a problem with exit 1, or keep the notice with exit 0. Today doctor prints the notice, then \"healthy, no problems found\", and `--json` has `configured: false`. In that state the push guard says \"nothing was checked\" and lets the push through"
    why_human: "D-10 lists what is a problem and does not include it; adding it changes an exit code that orchestrators will read"
  - test: "With a real Git older than 2.55 first on PATH, run `wsx doctor` in a wsx repository (from 13-11-PLAN.md)"
    expected: "Expect exit 1, the full version git prints, the 2.55 requirement, the config-hook requirement as well on Git below 2.54, and the other checks listed as skipped"
    why_human: "The automated tests use a stand-in that only answers `--version`. The verifier ran it with a real Git 2.53.0 and saw exactly this; status exited 6. Only confirmation is left. A real 2.54 was not run"
  - test: "Confirm or reject the verdicts on the 16 prohibitions in the Prohibitions table"
    expected: "Each is confirmed or rejected. The verifier's verdict is that all 16 hold"
    why_human: "The plans leave them `status: unresolved` with no verification tier, so an LLM verdict is not authoritative"
---

# Phase 13: Status and doctor Verification Report

**Phase Goal:** A person or an orchestrator can see a repo's whole wsx state and its repo-level problems without parsing prose
**Verified:** at `da20ac0`; the code is `81e6e90`
**Status:** human_needed
**Re-verification:** No, initial verification

The three success criteria are met. Nothing is failed or missing. Four items need the operator: two decisions about what doctor counts as a problem, and two confirmations.

"Observed" means the verifier ran `target/debug/wsx` (no source file is newer than it) with Git 2.56.1, in this repository or a scratch one. A test named without "run by the verifier" was not rerun: it passed in the host log and the container log at `81e6e90`.

## Goal Achievement

### Do WR-01 and WR-02 keep a criterion from being met?

No. Both are warnings about what "healthy" should mean.

- **WR-01, disabled event.** Criterion 2 asks doctor to report *missing* wsx hooks. With `hook.pre-commit.enabled=false` the hooks are registered, and Git skips every hook of that event. No criterion, requirement or decision names that state. But the goal is to see repo-level problems, and here doctor says "healthy" while a guard is off, with no notice and nothing in the JSON. `docs/status.md` does not mention this limit; `docs/guard.md` does. 13-REVIEW.md reproduced a commit on protected `develop` going through; this run confirmed the `event-disabled` state and doctor's answer, not that commit. Disabling wsx's own record (`hook.wsx-pre-commit.enabled`) is reported, as `hooks_conflict`.
- **WR-02, unconfigured repository.** No criterion lists it, and D-01 accepts such a repository. The state is visible: doctor prints a notice, status says the branch is inferred, and both JSON outputs have `configured: false`. Only the verdict and the exit code are in question.

### Observable Truths

SC rows are the roadmap's success criteria. The others are plan truths, numbered plan.item, shortened, and read with the amendments D-23 to D-32.

| # | Truth | Status | Evidence |
|---|---|---|---|
| SC1 | `wsx status` shows the resolved branches and remotes, ahead/behind, the divergence result, and each worktree with its branch and whether it was cut and landed, from `refs/wsx/` records | ✓ VERIFIED | Run in this repository: 1797 ahead and 0 behind, equal to `git rev-list --left-right --count`; 42 problems, equal to `wsx check`. Run in a scratch repository: a recorded branch went from not merged/not landed to `landed (content)` after an upstream squash, and to `merged` after `wsx land`. A cut to `zz/unrelated` was shown as a cut; `feature/three-pr` with no record was not |
| SC2 | `wsx doctor` reports missing hooks, non-executable hook files, an unfetched base ref and undeclared divergence; the two Git diagnoses are separate, with full version and requirement; a healthy repo reports nothing; no GSD or agent config is read | ✓ VERIFIED | Each diagnosis reproduced in a scratch repository, and each went away when its cause was fixed. Git 2.53.0 gives two requirements, 2.54.1.vendor.3 one (suffix kept), 2.55.0 and 2.100.0 none. Healthy: only the verdict line, exit 0, empty `problems` and `skipped`. Stdout was the same with unreadable, malformed `.planning`, `.claude`, `.codex` and `AGENTS.md` present. WR-01 and WR-02 are judged below |
| SC3 | Both `--json` outputs pass the command contract test | ✓ VERIFIED | Run by the verifier, each 1 passed: `contract::every_command_output_matches_its_schema`, `contract::schema_files_match_their_pins`, `contract::every_command_prints_one_json_object`. Both commands have cases in both every-command matches |
| 01.1 | Branches, remotes, tips and `configured` as resolved | ✓ VERIFIED | Observed, with a separate push remote too; `status_reports_the_resolved_model` |
| 01.2 | Counts equal git's, read by git | ✓ VERIFIED | Observed twice; `status_reports_the_resolved_model` |
| 01.3 | One evaluation on one model per run | ✓ VERIFIED | `check::run_on` in `src/status/mod.rs`; `status_and_doctor_resolve_the_model_once` |
| 01.4 | Exit 0 with divergence; resolve failures keep class and kind | ✓ VERIFIED | Observed: status 0, check 1; a bad `wsx.baseRef` gives exit 4 `not_a_branch_name` from check, status and doctor |
| 01.5 | Shallow or grafted: exit 0 and marked | ✓ VERIFIED | Shallow observed; `status_marks_shallow_and_grafted_history` |
| 01.6 | Report on stdout, on stderr with `--json` | ✓ VERIFIED | Observed; `status_prints_its_report_on_stdout` |
| 01.7 | In COMMANDS with a pinned schema; runs without agent files | ✓ VERIFIED | SC3 tests; `status::status_no_gsd_repo::rust` |
| 02.1 | One requirements table feeds the refusal | ✓ VERIFIED | `RUNTIME_FLOOR` in `src/git/spawn.rs`; `requirements_are_monotonic` |
| 02.2 | 2.53 misses both, 2.54 one, 2.55 none | ✓ VERIFIED | Observed; `each_git_version_has_its_own_diagnoses` |
| 02.3 | Integer (major, minor) comparison, suffix kept | ✓ VERIFIED | Observed with 2.100.0 and a vendor suffix |
| 02.4 | Unreadable version keeps its text and misses both | ✓ VERIFIED | Observed with `weird` |
| 02.5 | One `--version` child; the probe refuses nothing | ✓ VERIFIED | Observed: 1 call below the floor; `version_probe_reports_without_refusing` |
| 02.6 | Floor unmet exactly when the spawn refuses; monotonic | ✓ VERIFIED | `requirements_are_monotonic` (property) |
| 03.1 | Classified without the config lock, by the installer's rule | ✓ VERIFIED | `classify_hooks`; `hooks_classify_as_the_installer_judges` |
| 03.2 | Each state matches what the installer would do | ✓ VERIFIED | `hooks_classify_as_the_installer_judges` |
| 03.3 | Works while `config.lock` is held, changes nothing | ✓ VERIFIED | Observed; `hooks_classify_without_locking` |
| 03.4 | A conflict names key, scope, origin and reason, no value | ✓ VERIFIED | Observed: the planted value appears 0 times in either output |
| 04.1 | One strict record read for guard and status | ✓ VERIFIED | `record::read_record`; `every_broken_record_fails_the_read` |
| 04.2 | Records git's listing hides are found | ✓ VERIFIED | Observed: git ignored the broken ref, status exited 5 naming it |
| 04.3 | No directory reads empty; byte order | ✓ VERIFIED | `intact_records_are_read_in_name_order` |
| 04.4 | A leftover `.lock` file is no record | ✓ VERIFIED | `a_leftover_lock_file_is_no_record` |
| 04.5 | Commit guard decisions unchanged | ✓ VERIFIED | `pre_commit_refuses_personal_paths_on_shared_and_cut_branches` |
| 05.1 | Integration patches read once per merge base | ✓ VERIFIED | `branches_with_one_merge_base_read_the_integration_once` |
| 05.2 | Sharing never changes a verdict | ✓ VERIFIED | `sharing_gives_each_branch_its_own_verdict` |
| 06.1 | Every worktree git lists, main first | ✓ VERIFIED | Observed; `status_lists_every_worktree` |
| 06.2 | A gone directory is `missing` (null when unreadable, D-30); the run goes on | ✓ VERIFIED | Observed; `status_lists_every_worktree`, `status_reports_a_worktree_it_may_not_read` |
| 06.3 | Recorded only from `refs/wsx/new/` | ✓ VERIFIED | Observed |
| 06.4 | Every cut listed with existence and moved flags | ✓ VERIFIED | Observed: `PR branch gone, source moved since the cut` |
| 06.5 | Cuts match by exact recorded source | ✓ VERIFIED | Observed; `cuts_match_exactly_their_source` (property) |
| 06.6 | PR branch and source at once; several cuts | ✓ VERIFIED | `status_matches_cuts_by_recorded_source` |
| 06.7 | A broken record: exit 5, no partial report | ✓ VERIFIED | Observed, control exit 0 after removing it; `status_refuses_each_broken_cut_record` |
| 06.8 | Main worktree only: one entry, empty `cuts` | ✓ VERIFIED | Observed in this repository |
| 07.1 | No gix ahead/behind walk left | ✓ VERIFIED | The only counter in `src` is `count_ahead_behind` in `src/git/range.rs` |
| 07.2 | The kept reads keep behaviour and tests | ✓ VERIFIED | `merge_base_matches_git` |
| 08.1 | Same landed method as `wsx rm` | ✓ VERIFIED | `status_landed_agrees_with_rm`, run by the verifier |
| 08.2 | `merged` is a separate field | ✓ VERIFIED | Observed: merged with `not_landed`, and not merged with `content` |
| 08.3 | Both null with one reason when not judged | ✓ VERIFIED | Observed for `no_branch` and `unrecorded`; `status_lists_every_worktree` for unborn |
| 08.4 | Shallow: `shallow_history`, no landed check | ✓ VERIFIED | Observed; `status_in_a_shallow_repo` |
| 08.5 | A timeout marks only its branch; other failures fail the run | ✓ VERIFIED | `a_timed_out_check_marks_only_its_branch`, `another_check_failure_fails_the_run`. Both inject the error; no real git timeout was run |
| 08.6 | One judgement per branch; shared patches | ✓ VERIFIED | `integration_patches_are_read_once` |
| 09.1 | Healthy: one stdout line, empty arrays | ✓ VERIFIED | Observed; `doctor_is_quiet_when_healthy`, run by the verifier. Since fix 6c98b7d, check's notices also go to stderr when they apply |
| 09.2 | Problem or skipped check: exit 1, right streams | ✓ VERIFIED | Observed |
| 09.3 | Version diagnoses as D-18 and D-20 say | ✓ VERIFIED | Observed; `doctor_separates_the_git_diagnoses` |
| 09.4 | Below the floor doctor exits 1 after `--version`; status exits 6 | ✓ VERIFIED | Observed with a real Git 2.53.0 |
| 09.5 | In COMMANDS with a pinned schema; no agent files needed | ✓ VERIFIED | SC3 tests; `doctor::doctor_no_gsd_repo::rust` |
| 10.1 | `base_ref_missing` with refs tried and fetch command; dependents skipped | ✓ VERIFIED | Observed; the printed fetch made doctor healthy |
| 10.2 | An old but present ref is no problem | ✓ VERIFIED | `doctor_reports_a_missing_base_ref`; `src/doctor/mod.rs` reads no age |
| 10.3 | Other errors keep check's code and kind | ✓ VERIFIED | Observed for a bad key; `doctor_keeps_every_other_error` |
| 10.4 | Each conflict names key, scope and origin, never the value | ✓ VERIFIED | Observed for `foreign`; `doctor_reports_hook_registration` for the rest |
| 10.5 | Works under `config.lock`; changes nothing | ✓ VERIFIED | Observed: the repository snapshot was equal before and after, and a control write was seen |
| 10.6 | Divergence objects equal check's for every kind | ✓ VERIFIED | `doctor_divergence_equals_check`, run by the verifier |
| 10.7 | Output independent of agent files | ✓ VERIFIED | Observed; `if02_runtime::check_output_does_not_depend_on_agent_files` |
| 11.1 | A user document covers both commands | ✓ VERIFIED | `docs/status.md` read in full |
| 11.2 | Every schema field and value is named in it | ✓ VERIFIED | `status_document_names_every_schema_value` |
| 11.3 | JSON and exit-code documents state the stream and exit rules | ✓ VERIFIED | `docs/exit-codes.md` 21-22 and 92-94, `docs/json/README.md` 23-31 |
| 11.4 | README names doctor as the exception on an older Git | ✓ VERIFIED | `README.md` 241 |
| 11.5 | Limits are stated | ✓ VERIFIED | Shallow, grafted, unreadable record and last-fetch limits are in `docs/status.md` |
| 11.6 | Full suite green on host and in the container | ✓ VERIFIED | Logs at `81e6e90`: 2075 passed, 27 skipped, once on the host and twice in the container. Not rerun |
| 12.1 | Evaluation takes a model resolved elsewhere | ✓ VERIFIED | `run_on` in `src/check/mod.rs` |
| 12.2 | `wsx check` output unchanged | ✓ VERIFIED | The diff of `src/check` only moves strings into shared helpers; check's own tests pass. Not compared with a pre-phase binary |
| 12.3 | Counts equal git's, with grafts and shallow files | ✓ VERIFIED | `ahead_behind_counts_match_git` |
| 12.4 | git's answer is read strictly | ✓ VERIFIED | `left_right_counts_round_trip` (property) |
| 13.1 | Absent and conflict never appear together | ✓ VERIFIED | Observed both apart; one `match` in `assemble` |
| 13.2 | Doctor's divergence is check's own | ✓ VERIFIED | `doctor_divergence_equals_check` |
| 13.3 | One fixed order | ✓ VERIFIED | `problems_keep_one_fixed_order` (property) |
| 13.4 | Below the floor only `--version`; four checks skipped | ✓ VERIFIED | Observed; `an_unsupported_git_runs_nothing_else` |
| 13.5 | Healthy exactly when nothing found and nothing skipped | ✓ VERIFIED | `a_skipped_check_never_reads_as_healthy` (property) |
| 13.6 | Each Git problem comes from the one table | ✓ VERIFIED | Observed; `finding_json` reads the requirement row |

**Score:** 71/71 truths verified (0 present, behavior-unverified)

### Prohibitions

Judged by the verifier. These verdicts are **not authoritative**: unverified-prohibition, human review recommended (item 4 below).

| Plan | Must not | Verdict and evidence |
|---|---|---|
| 13-01 | Status never writes, locks, fetches or prompts | Holds. Snapshot unchanged, with a control write seen. 0 fetches in a `blob:none` clone, where plain `git show` did fetch. Git keeps temporary objects in `.git/objects` while a merge is judged; that is documented |
| 13-01 | A shallow or grafted count is never shown as complete | Holds. Shallow observed, both tested |
| 13-02 | Only `git --version` runs below the floor | Holds. One call observed |
| 13-03 | A foreign record's value is never returned, printed or logged | Holds. The planted value did not appear |
| 13-04 | An unreadable cut record is never treated as none | Holds. Exit 5 observed |
| 13-05 | Patches of one merge base never judge another | Holds by test |
| 13-06 | Nothing is inferred from a branch name | Holds. Observed both ways |
| 13-06 | A branch is never "not cut" beside an unreadable record | Holds. Exit 5 observed |
| 13-07 | No second ahead/behind count remains | Holds by search of `src` |
| 13-08 | No branch is called landed or merged without a judgement | Holds. Nulls with a reason observed |
| 13-09 | Doctor never repairs, writes, locks, fetches or prompts | Holds. Snapshot unchanged |
| 13-10 | Doctor never prints a hook record's value | Holds. Both outputs checked |
| 13-10 | Doctor never runs the fetch it recommends | Holds. The ref was still missing after doctor ran |
| 13-11 | The documentation describes nothing the binary lacks | Holds for what was compared with real output |
| 13-12 | Output that is no pair of counts is never read as one | Holds by property test |
| 13-13 | A run with a skipped check never reads as healthy | Holds. Verdict, exit code and JSON observed |

### Required Artifacts and Key Links

`verify.artifacts` and `verify.key-links` exited 0 for all 13 plans: every artifact exists with its expected content (24 of 24) and every link is wired (27 of 27). Status and doctor are reached from the dispatcher in `src/cli/mod.rs`.

### Data-Flow Trace (Level 4)

| Output | Source | Status |
|---|---|---|
| status branches, remotes, tips | `model::resolve` | ✓ FLOWING |
| status counts | `count_ahead_behind`, a git child | ✓ FLOWING |
| status worktrees, cuts, landed | `worktree_list`, `record::read_all`, `landed::check_sharing` | ✓ FLOWING |
| status and doctor `problems` | `check::run_on` | ✓ FLOWING |
| doctor `git`, `registration` | `Git::version`, `Git::classify_hooks` | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Result | Status |
|---|---|---|
| Doctor healthy, then each of: no hooks, a foreign record, a 100644 hook file, an undeclared change, no base ref | Exit 0, then exit 1 with the right kind each time | ✓ PASS |
| Follow the steps doctor prints for a partial registration | Ends registered, no conflict left | ✓ PASS |
| Status in a `blob:none` clone with a recorded branch | Exit 0, `missing_objects`, 0 fetches, object count unchanged | ✓ PASS |
| Repository snapshot around both commands | Unchanged; the control write was seen | ✓ PASS |
| Six contract tests, one per command | 1 passed each | ✓ PASS |

Probes: none declared and none under `scripts/`.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|---|---|---|---|
| STAT-01 | 13-01, 04 to 12 | ✓ SATISFIED | SC1, SC3 |
| STAT-02 | 13-02, 03, 09 to 13 | ✓ SATISFIED | SC2, SC3; WR-01 is outside its wording |

REQUIREMENTS.md maps only these two IDs to Phase 13, and plans claim both. None is orphaned.

### Decision Coverage

28 of 32 decisions were found by the gate. It misses D-29 to D-32, which were written after the plans. All four are in the code: lazy fetching off and `missing_objects` (observed), rebase and bisect markers, exact-ref reads, and the order of the hook steps.

### Test Quality Audit

| Tests | Requirement | Skipped | Circular | Assertion level | Verdict |
|---|---|---|---|---|---|
| `contract::status_*`, `status::tests::*` | STAT-01 | 0 | No: compared with git and with `wsx rm` | Behavioral | Adequate |
| `contract::doctor_*`, `doctor::tests::*`, `doctor_separates_the_git_diagnoses` | STAT-02 | 0 | No: compared with `wsx check` and fixed versions | Behavioral | Adequate |

The ignored tests in `src` are child halves that other tests run again. No requirement depends on one alone.

### Anti-Patterns Found

No `TBD`, `FIXME`, `XXX`, `TODO` or `HACK` in the 42 files the phase changed. `Cargo.toml` and `Cargo.lock` are unchanged.

| Where | Finding | Severity |
|---|---|---|
| `src/doctor/mod.rs` | Doctor says healthy with a Git hook event disabled (WR-01) | ⚠️ Warning |
| `src/doctor/report.rs` | Unconfigured repository: notice, but verdict "healthy" (WR-02) | ⚠️ Warning |
| `docs/status.md` | Does not say that doctor ignores a disabled event | ℹ️ Info |

### Not checked

- `wsx check` against a pre-phase binary. A guard refused the script, because it held a `git commit` without the required trailer. It was skipped.
- A real Git 2.54, and a real git timeout inside the landed check.
- CI has not run on this commit, as 13-REVIEW-DISPOSITION.md also says.

### Human Verification Required

#### 1. Decide WR-01: should `wsx doctor` report a disabled Git event (`hook.pre-commit.enabled=false` or `hook.pre-push.enabled=false`)?

**Expected:** Operator decision: a problem with exit 1, a notice with exit 0, or no change. Today, with the event disabled, `git hook list` says `event-disabled` and doctor says "healthy, no problems found", exit 0, with no notice in either output
**Why human:** No success criterion or decision covers it. D-13 ties doctor to the installer's classification, and docs/guard.md calls these keys the user's own policy

#### 2. Decide WR-02: should `wsx doctor` treat an unconfigured repository (`wsx.sourceBranch` not set) as a problem?

**Expected:** Operator decision: a problem with exit 1, or keep the notice with exit 0. Today doctor prints the notice, then "healthy, no problems found", and `--json` has `configured: false`. In that state the push guard says "nothing was checked" and lets the push through
**Why human:** D-10 lists what is a problem and does not include it; adding it changes an exit code that orchestrators will read

#### 3. With a real Git older than 2.55 first on PATH, run `wsx doctor` in a wsx repository (from 13-11-PLAN.md)

**Expected:** Expect exit 1, the full version git prints, the 2.55 requirement, the config-hook requirement as well on Git below 2.54, and the other checks listed as skipped
**Why human:** The automated tests use a stand-in that only answers `--version`. The verifier ran it with a real Git 2.53.0 and saw exactly this; status exited 6. Only confirmation is left. A real 2.54 was not run

#### 4. Confirm or reject the verdicts on the 16 prohibitions in the Prohibitions table

**Expected:** Each is confirmed or rejected. The verifier's verdict is that all 16 hold
**Why human:** The plans leave them `status: unresolved` with no verification tier, so an LLM verdict is not authoritative

### Gaps Summary

No gaps. The status is human_needed only because of the four items above.

---

_Verifier: Claude (gsd-verifier)_
