---
phase: "11"
slug: commit-guard-and-hook-installation
status: draft
nyquist_compliant: false
wave_0_complete: false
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
| Runtime | Record measured elapsed time during execution |

## Sampling Rate

- Run the corresponding exact selector at RED and GREEN. Capture the fresh JUnit report and original exit, and confirm the target failed its planned assertion. Apply the listed isolated mutation when a preceding task already implemented the behavior.
- Run `scripts/check.sh all` after each wave and before phase verification. Record the command exit, tested revision and pinned CI-image or host lane with each result.
- Run the installed-hook scenarios against actual Git 2.55.0 and the normal supported Git. Record the Git executable's actual fixture resolution, version, exec-path and fingerprint. Require a provenance-checked actual Husky run using init-generated `.husky/_` dispatch on the linked worktree. An unavailable required lane leaves phase verification open.

## Per-Task Verification Map

Each Rust selector below is the exact argument to `scripts/check.sh test -E 'test(=<selector>)'`. Listed new tests are implemented before their corresponding production changes. Pending denotes a planned check whose result is unavailable.

| Task | Requirement | Exact selector or gate | Failing control | Status |
|---|---|---|---|---|
| 11-01-1 | GUARD-05, HOOK-01, HOOK-02 | `contract::installed_hook_refuses_a_protected_commit` | Installer absent before implementation. Direct invalid config returns WSX exit 4. The installed invocation makes Git exit 1 with the same diagnostic and preserves explicit staging. A refused `git commit -a` preserves the worktree edit and persistent index and gives accurate staging guidance. Conflating Git's valueless form and one explicit empty assignment fails the config grammar control. | Pending |
| 11-01-2 | GUARD-05, HOOK-01 | `contract::every_command_output_matches_its_schema`, `contract::every_command_has_a_pinned_schema` | Missing pin or schema triggers the existing coverage gate. Invalid runtime object fails the schema case. | Pending |
| 11-01-3 | HOOK-03 | `git_compatibility_refuses_before_effects` | Bypass the installer floor or move an operation before it. The probe records the forbidden invocation or snapshot change. | Pending |
| 11-02-1 | GUARD-05 | `contract::pre_commit_protects_exact_branches` | Protected always-allow misses the refusal of shared content. Protected always-refuse fails the clean commit outside the active set. Explicit empty assignment, valueless key, repeated bare names, malformed and mixed forms have independent controls. | Pending |
| 11-02-2 | GUARD-04, GUARD-05 | `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches`, `contract::every_command_output_matches_its_schema` | Personal always-allow misses refusal. Personal always-refuse fails the clean commit on the same applicable branch. Protection is disabled for these mutations. Treating a broken exact ref as absent fails the dedicated record cases. A reachable missing record object must refuse without transfer, with the exact fenced child and zero fetches in the scoped trace. The unfenced Git 2.55 control hydrates a fresh fixture. | Pending |
| 11-02-3 | GUARD-04 | `contract::pre_commit_checks_gits_selected_index`, `git::replay::tests::staged_paths_preserve_a_newline` | Ignore the selected index or collapse staged rename sides and observe the corresponding real commit assertion fail. Refused `git commit -a` preserves the tracked personal edit and gives accurate staging guidance. | Pending |
| 11-03-1 | HOOK-01 | `install_hooks::registration_respects_exact_keys_and_origins` | Skip the selected duplicate or origin check and observe the conflict case succeed or change live bytes. | Pending |
| 11-03-2 | HOOK-01 | `install_hooks::registration_serializes_and_rolls_back` | Pause actual competing writers on the same lock and fail the second private edit after the first succeeded. A partial publication or pre-lock read mutation fails on an observed state transition. | Pending |
| 11-04-1 | HOOK-01, HOOK-02 | `contract::installed_hooks_coexist_during_commit_push_and_cut`, `contract::cut_runs_no_replay_hooks_defined_in_configuration`, `contract::cut_publish_still_runs_the_reference_transaction_hook` | Remove the replay commit override only. The invocation logger detects the formerly suppressed guard with an already active ordinary control. | Pending |
| 11-04-2 | HOOK-01, HOOK-02 | `contract::installed_hooks_require_wsx_on_git_path`, `contract::installed_hooks_coexist_with_relative_husky_hooks`, plus the same coexistence selector with required `WSX_PHASE11_HUSKY_DIR` | Remove the WSX runtime entry or one user hook input and observe the missing executable or marker. Actual Husky must generate both relative dispatchers through its initializer and both marker families must be present on real commit and push. | Pending |
| 11-04-3 | GUARD-04, GUARD-05, HOOK-01, HOOK-02, HOOK-03 | `git diff --check -- README.md docs/guard.md docs/exit-codes.md`, `contract::every_command_output_matches_its_schema`, `scripts/check.sh all` | Any missing required result, nonzero project gate or mismatch between reported and actual tested lane blocks a verified verdict. | Pending |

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

Each behavior has an automated signal. Execution must record provenance for the real Git floor lane and capture the intentional mutation results.

## Validation Sign-Off

- [ ] Plans identify exact selectors and expected failures.
- [ ] Tests select at least one case per invocation.
- [ ] Real Git floor, normal suite, and mutation results recorded.
- [ ] Provenance-checked Husky initialized the fixture's actual dispatchers and both marker families ran on ordinary commit and push.
- [ ] Measured feedback latency recorded.
- [ ] Nyquist status validated.
