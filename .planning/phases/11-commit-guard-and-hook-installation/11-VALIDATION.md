---
phase: "11"
slug: commit-guard-and-hook-installation
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-16"
---

# Phase 11 — Validation Strategy

## Test Infrastructure

| Property | Value |
|---|---|
| Framework | Rust tests through cargo-nextest and the existing hermetic Git harness |
| Config | `Cargo.toml`, `scripts/check.sh` |
| Quick command | `scripts/check.sh test -E 'test(=<fully-qualified selector>)'` with one exact selector per invocation |
| Full gate | `scripts/check.sh all` |
| Runtime | Exact host tests 0.02–62.74 s. Full nextest 328.65 s on the host and 462.49 s in the pinned CI image. Actual Husky rerun 1.07 s. |

## Sampling Rate

- Run the corresponding exact selector at RED and GREEN. Capture the fresh JUnit report and original exit, and confirm the target failed its planned assertion. Apply the listed isolated mutation when a preceding task already implemented the behavior.
- Run `scripts/check.sh all` after each wave and before phase verification. Record the command exit, tested revision and pinned CI-image or host lane with each result.
- Run the installed-hook scenarios against actual Git 2.55.0 and the normal supported Git. Record the Git executable's actual fixture resolution, version, exec-path and fingerprint. Require a provenance-checked actual Husky run using init-generated `.husky/_` dispatch on the linked worktree. An unavailable required lane leaves phase verification open.

## Per-Task Verification Map

Each Rust selector below is the exact argument to `scripts/check.sh test -E 'test(=<selector>)'`. Listed new tests are implemented before their corresponding production changes. Covered means the named checks ran and passed. Partial means the automated checks cover part of the behavior and a reproduced gap remains.

| Task | Requirement | Exact selector or gate | Failing control | Status |
|---|---|---|---|---|
| 11-01-1 | GUARD-05, HOOK-01, HOOK-02 | `contract::installed_hook_refuses_a_protected_commit` | Installer absent before implementation. Direct invalid config returns WSX exit 4. The installed invocation makes Git exit 1 with the same diagnostic and preserves explicit staging. A refused `git commit -a` preserves the worktree edit and persistent index and gives accurate staging guidance. Conflating Git's valueless form and one explicit empty assignment fails the config grammar control. | Covered |
| 11-01-2 | GUARD-05, HOOK-01 | `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema` | Missing pin or schema triggers the existing coverage gate. Invalid runtime object fails the schema case. | Covered |
| 11-01-3 | HOOK-03 | `git_compatibility_refuses_before_effects` | Bypass the installer floor or move an operation before it. The probe records the forbidden invocation or snapshot change. | Covered |
| 11-02-1 | GUARD-05 | `contract::pre_commit_protects_exact_branches` | Protected always-allow misses the refusal of shared content. Protected always-refuse fails the clean commit outside the active set. Explicit empty assignment, valueless key, repeated bare names, malformed and mixed forms have independent controls. | Covered |
| 11-02-2 | GUARD-04, GUARD-05 | `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches`, `contract::every_command_output_matches_its_schema` | Personal always-allow misses refusal. Personal always-refuse fails the clean commit on the same applicable branch. Protection is disabled for these mutations. Treating a broken exact ref as absent fails the dedicated record cases. A reachable missing record object must refuse without transfer, with the exact fenced child and zero fetches in the scoped trace. The unfenced Git 2.55 control hydrates a fresh fixture. | Covered |
| 11-02-3 | GUARD-04 | `contract::pre_commit_checks_gits_selected_index`, `git::replay::tests::staged_paths_preserve_a_newline` | Ignore the selected index or collapse staged rename sides and observe the corresponding real commit assertion fail. Refused `git commit -a` preserves the tracked personal edit and gives accurate staging guidance. | Covered |
| 11-03-1 | HOOK-01 | `install_hooks::registration_respects_exact_keys_and_origins`, `install_hooks::registration_from_nested_main_worktree` | Skip the selected duplicate or origin check and observe the conflict case succeed or change live bytes. | Covered through 11-05 |
| 11-03-2 | HOOK-01 | `install_hooks::registration_serializes_and_rolls_back` | Pause actual competing writers on the same lock and fail the second private edit after the first succeeded. A partial publication or pre-lock read mutation fails on an observed state transition. | Covered |
| 11-04-1 | HOOK-01, HOOK-02 | `contract::installed_hooks_coexist_during_commit_push_and_cut`, `contract::cut_runs_no_replay_hooks_defined_in_configuration`, `contract::cut_publish_still_runs_the_reference_transaction_hook` | Remove the replay commit override only. The invocation logger detects the formerly suppressed guard with an already active ordinary control. | Covered |
| 11-04-2 | HOOK-01, HOOK-02 | `contract::installed_hooks_require_wsx_on_git_path`, `contract::installed_hooks_coexist_with_relative_husky_hooks`, plus the same coexistence selector with required `WSX_PHASE11_HUSKY_DIR` | Remove the WSX runtime entry or one user hook input and observe the missing executable or marker. Actual Husky must generate both relative dispatchers through its initializer and both marker families must be present on real commit and push. | Covered |
| 11-04-3 | GUARD-04, GUARD-05, HOOK-01, HOOK-02, HOOK-03 | `git diff --check -- README.md docs/guard.md docs/exit-codes.md`, `contract::every_command_output_matches_its_schema`, `scripts/check.sh all` | Any missing required result, nonzero project gate or mismatch between reported and actual tested lane blocks a verified verdict. | Covered |
| 11-05-1/2 | HOOK-01 | `install_hooks::registration_respects_exact_keys_and_origins`, `install_hooks::registration_from_nested_main_worktree`, `install_hooks::registration_serializes_and_rolls_back` | Both dotted user names independently fail under the original selector after the standalone controls pass. The full lifecycle passes for both events with the exact selector. | Covered |

## Wave 0 Requirements

Existing nextest and fixture infrastructure covers this phase. The plans add the tests for each signal before the corresponding production change.

## Planning Source Audit

| Source | Scoped item | Planned coverage |
|---|---|---|
| ROADMAP Goal, SC1–SC2 | Arm both guards with one command, idempotence, refusal at floor, concurrency, existing Git and Husky hooks | 11-01, 11-03, 11-04 |
| ROADMAP SC3–SC5 | Applicable branch identities, explicit protected list and independent allow/refuse counterfactuals | 11-02 |
| ROADMAP installed replay scenario | Real commit, push and cut sharing active installation | 11-04 |
| REQUIREMENTS GUARD-04 | Exact shared and cut identities, allowed branches, actual staged data | 11-02 |
| REQUIREMENTS GUARD-05 | Independent integration/default protection, replacement and staged recovery | 11-01, 11-02 |
| REQUIREMENTS HOOK-01 | Reserved ownership, local config, idempotence, coexistence and atomic competition | 11-01, 11-03, 11-04 |
| REQUIREMENTS HOOK-02 | Plain program launch, Git operands and full push stream, coexistence and attribution | 11-01, 11-04 |
| REQUIREMENTS HOOK-03 | Common Git floor before effects and full suffix | 11-01, 11-04 |
| RESEARCH CLI and security | Runtime command envelope, pinned schemas, safe diagnostics, before-effects admission | 11-01 |
| RESEARCH Commit decision order | Local scope, cached base default, manifest independence, exact record, byte paths and selected index | 11-02 |
| RESEARCH Installer transaction | Resolved native lock, origin classification, private candidate, rollback, one publication, file mode | 11-01, 11-03 |
| RESEARCH Runtime/test inventory | Real Git lanes, local markers, compatibility probes, replay and publication, project gates and user docs | 11-01, 11-04 |
| CONTEXT D-01 | Active ordinary hooks and observed replay suppression with publication | 11-04 |
| CONTEXT D-02 | Exact ownership, no-ops, collision handling and concurrent preservation | 11-01, 11-03 |
| CONTEXT D-03 | Plain commands, actual missing PATH case and terminal/IDE/CI docs | 11-01, 11-04 |
| CONTEXT D-04 | Protected first, staged recovery and independent rule controls | 11-01, 11-02, 11-04 |

Assumption delta for a second invocation is **no change**. The test asserts idempotence. Primary registration identity remains the reserved hook name and Git event, with exact ownership proven by the singleton command/event pairs.

Execution order is 11-01 in wave 1, 11-02 and 11-03 in wave 2, and 11-04 in wave 3. The two wave 2 plans own separate files. The cut scenario consumes the finished installer and commit guard through their public interfaces.

## Manual-Only Verifications

No open manual-only checks. The earlier dotted-hook reproduction is retained below.

### Resolved WR-04 reproduction

| Task | Requirement | Verification | Open work |
|---|---|---|---|
| 11-03-1 | HOOK-01 | On Git 2.56.1, `git hook list pre-commit` lists `wsx-pre-commit.lint` as a separate hook. WSX install, reinstall and uninstall each exit 1 with two foreign-key conflicts and preserve config bytes. Changing only the name to `standalone` makes all three operations exit 0. Reinstall is a no-op and uninstall preserves the user hook. | Closed by 11-05, which restricts ownership to the exact reserved hook names and verifies both dotted sibling lifecycles. The first auditor's scratch regression ran one test and exited 100 on the expected success assertion (run `5e613905-55b9-4471-80d7-b550131c7393`). |

## Evidence

The 18 exact host selectors, pinned-image and host full gates, and dependency checks ran on `24b87efc0db25f610413fdb2ac24815f7144513a`. The audited candidate `86e1a867ac9bd90bbfb866fb1c743305515469a5` differs from that revision only in planning files. Both full gates exited 0 with 1,838 passed and 27 skipped. The scope clarification in the guard guide passed its exact documentation selector during this audit.

- **GUARD-04 and GUARD-05** are covered by the real commit and selected-index selectors, with the opposing decision mutations recorded in 11-02-SUMMARY.md and the phase verification report. The merge-scope control refused ordinary `git commit` and allowed an automatic merge commit on the same protected branch.
- **HOOK-01** is partial. The nested main-worktree regression and actual Husky selector passed again during this audit. WR-04 remains open for both install and uninstall.
- **HOOK-02 and HOOK-03** are covered by the installed process selectors, 12 exact floor selectors, and the pre-effect version refusal controls. The Git 2.55.0 floor binary and helpers had fingerprint `ed0fff62c12b907f23517b7031d21fecb922db48e480b5b6445f1b63e6cd605c`. The installed-hook floor and candidate runs are recorded in `target/gsd/quick-261216-kzb/`.
- The operator-provisioned Husky 9.1.7 tarball matched the npm registry metadata's recorded SHA-512 integrity and its sidecar. The actual initializer and both runtime marker families passed. The network-free fixture passed separately.
- The re-audit at `99b1e4869b9327d232df3b4a299ab4cf221d5ab6` confirmed that the product and test inputs match the host re-verification revision `1f2d3bfc22b61048b7472261b61966c9e6fc5c6d`. Its recorded host run and exact complement account for all 1,838 enabled cases with 27 baseline skips. The new Nyquist auditor built WSX with `cargo build --locked --offline --bin wsx` and reproduced WR-04 with real Git 2.56.1 in isolated fixtures. The auditor escalated the implementation gap. The GSD phase verification status is `gaps_found`.

The 11-05 re-audit closed the recorded WR-04 gap at `c5f9cea`. The three exact host selectors, the ownership selector on the previously accepted Git 2.55.0 build, and the full pinned-CI gate exited 0. The full gate ran 1,838 enabled tests with 27 baseline skips. See 11-05-SUMMARY.md for the two independent failing controls and evidence paths.

The validation audit at `4d096e7` found zero remaining gaps across all five requirements. All 16 distinct plan selectors appear as passes in the pinned CI log for `c5f9cea` (1,838 passed, 27 skipped). Only planning files changed between that tested revision and the audited head. The audit also checked the recorded Git 2.55.0 ownership pass, the actual Husky coexistence result, and the dependency gate exits. It reused recorded runs and required no new decision.

## DevFlow Decisions

| Question | Answer | Answered by |
|---|---|---|
| Which Git 2.55.0 build should satisfy the Phase 11 floor verification? | Accept the stock Git 2.55.0 build from the digest-pinned bookworm devcontainer (`18f1d5c289558608`). | Dennis (`denniyahh`) |
| Should Phase 11 require the protected-branch guard to refuse commits created by git merge? | Keep ordinary `git commit` scope (`18f9db2eb9a9bda9`). Recorded in phase context and the guard guide. | Dennis (`denniyahh`) |
| How should Phase 11 validation handle the remaining HOOK-01 ownership gap? | Fix all gaps (`18fbdb344654ee6e`). The auditor ran the scratch regression and escalated the installer defect. | Dennis (`denniyahh`) |
| How should Phase 11 validation handle the remaining HOOK-01 ownership gap? | Fix all gaps (`18f1dcf5a8f4f444`). The auditor reproduced and escalated WR-04. | Jev (DevFlow auto-answer) |

## Validation Sign-Off

- [x] Plans identify exact selectors and expected failures.
- [x] Tests select at least one case per invocation.
- [x] Real Git floor, normal suite, and mutation results recorded.
- [x] Provenance-checked Husky initialized the fixture's actual dispatchers and both marker families ran on ordinary commit and push.
- [x] Measured feedback latency recorded.
- [x] Validation audit complete. The 11-05 evidence covers the remaining HOOK-01 gap.

## Validation Audit 2026-12-16

| Metric | Count |
|---|---|
| Gaps found | 1 |
| Resolved | 0 |
| Escalated | 1 |

## Validation Audit 2026-12-16

| Metric | Count |
|---|---|
| Gaps found | 1 |
| Resolved | 1 |
| Escalated | 0 |

## Validation Audit 2026-12-16

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
