---
phase: 11-commit-guard-and-hook-installation
verified: 2026-12-17T02:24:41Z
verified_head: 50dff94ed96c251499e357b975a780103e06f878
status: passed
score: 16/16 must-haves verified
covered_files:
  - .planning/phases/11-commit-guard-and-hook-installation/11-01-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-01-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-02-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-02-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-03-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-03-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-04-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-04-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-05-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-05-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-REVIEW-DISPOSITION.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-REVIEW.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-SECURITY.md
  - .planning/quick/261216-rhd-fix-phase-11-external-review-findings/261216-rhd-GAP-FIX-REVIEW.md
  - .planning/quick/261216-rhd-fix-phase-11-external-review-findings/261216-rhd-GAP-FIX.md
  - Cargo.lock
  - Cargo.toml
  - README.md
  - docs/exit-codes.md
  - docs/guard.md
  - docs/json/README.md
  - docs/json/install-hooks.v1.schema.json
  - docs/json/pre-commit.v1.schema.json
  - rust-toolchain.toml
  - scripts/check-in-container.sh
  - scripts/check.sh
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/record.rs
  - src/exit.rs
  - src/git/config.rs
  - src/git/mod.rs
  - src/git/refs.rs
  - src/git/replay.rs
  - src/git/trees.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/guard/pre_commit.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/hooks.rs
  - tests/harness/install_hooks.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
covered_digest: "v4:sha256:c2ed8da9058877648bd10b039198e68f0a08696f99e9218bfa6243d013ee2d7f"
behavior_unverified: 0
overrides_applied: 0
decision_coverage:
  honored: 4
  total: 4
  not_honored: []
re_verification:
  previous_status: passed
  previous_score: 16/16
  gaps_closed: []
  gaps_remaining: []
  regressions: []
human_verification: []
---

# Phase 11 verification

**Goal** — One command arms both WSX guards alongside existing Git hooks. Ordinary commits that stage personal paths on integration, main or a recorded PR branch, or land directly on a protected branch, are refused with explicitly staged changes intact.

**Verdict** — Passed on refresh at `50dff94` after the WSX #96 closeout fixes. The pinned full check ran on clean PR candidate `6e1f4888455d95dbdbb9f2cd213308208cd7edab`. All 27 paths it changes relative to base `a9bb6c1` match `50dff94` in content and mode, including all five #96 paths. The #95 and WR-04 controls also passed.

## Observable truths

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | SC1. Install both hooks in common config without tracked-file or hook-file writes. Preserve unrelated hooks, including dotted siblings. Enforce the Git floor before effects, preserve no-op config identity, and serialize updates. Git introduced config hooks in 2.54. | Verified | Pinned ownership, nested-origin, Git-floor, lock/rollback and umask selectors passed. They observe real config and hook enumeration, no-op identities and cleanup. The #96 selector verifies that ordinary Git and Trace2 output leave absent uninstall and fresh install behavior intact. |
| 2 | SC2. Real commit and push run both hook families beside global traditional hooks and Husky, with Git's appended operands and WSX-attributed refusals. | Verified | The pinned global-hook and Husky fixture selectors passed. A fresh exact Husky 9.1.7 run on the repaired source measured both marker streams and removed one user stub as a control. |
| 3 | SC3. Refuse staged personal paths on integration, main and an exact recorded cut branch, with workspace, WSX-created and similarly named branches as controls. | Verified | Pinned `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches` passed. It drives a real cut, an actual `wsx new` branch and ordinary commits. |
| 4 | SC4. Refuse ordinary commits directly on integration or cached remote default, retaining staging and suggesting a new branch. The override replaces defaults and an explicit empty value disables the rule. | Verified | The pinned protected-branch selectors passed. The #96 control keeps the same staged state while changing a valid integration tracking ref to malformed contents or a missing object. WSX reports a Git failure and the installed hook still refuses the commit. A malformed cached remote HEAD also refuses on the personal-policy path with the protected list disabled. |
| 5 | SC5. Always-allow and always-refuse mutations of either guard decision fail. | Verified | The initial verifier recorded behavior-specific failures for all four mutations and a passing unmutated control (the report at `fa5c8d1`). The protected-first condition, personal-path filter and clean/refused assertions exercised by those mutations still hold in the current code. Follow-up changes add error cases and diagnostics. Both current pinned selectors passed. |
| 6 | 11-01. Git selects WSX through runtime PATH and preserves real pre-push operands and rows. | Verified | Pinned `contract::installed_hooks_coexist_during_commit_push_and_cut` checked the real output and ref stream. The PATH-specific selector removed and restored WSX on Git's PATH. |
| 7 | 11-01 and HOOK-03. Both installer forms refuse below Git 2.55 before effects and report the full detected version. | Verified | Pinned `git_compatibility_refuses_before_effects` passed. The fixture observes calls and compares before/after state. Prior approved stock Git 2.55.0 runs passed the phase selectors on the revisions identified below. |
| 8 | 11-01. Both new commands match their pinned result and refusal contracts. | Verified | Pinned `contract::every_command_has_a_pinned_schema` and `contract::every_command_output_matches_its_schema` passed. |
| 9 | 11-02. Use Git's selected index, inspect both staged rename paths and refuse bad inputs. | Verified | The pinned selected-index and personal-path selectors passed, with a fresh selected-index run also passing. `Repo::commit_staged_paths` preserves `GIT_INDEX_FILE` and uses `--no-renames`. The personal-path selector verifies trace-independent record errors and preserves unrelated Git ref and blob-read failures. |
| 10 | 11-02. Protection wins when both rules apply, and switching branches re-evaluates with staging retained. | Verified | The pinned personal-path test observes the branch switch and retry. The previous protected-always-allow control failed the precedence assertion. |
| 11 | 11-03 and 11-05. Attribute reserved-name conflicts by key, scope and origin. Preserve separately named hooks, including dotted siblings, on both installer paths. | Verified | Native Git lists `wsx-pre-commit.lint` and `wsx-pre-push.audit` in the test fixtures. Each survives the full WSX lifecycle with its original config. Existing customization, partial, duplicate and foreign-origin cases pass. |
| 12 | 11-03 and 11-05. Linked worktrees and native Git contend for one lock in both directions. | Verified | Pinned `install_hooks::registration_serializes_and_rolls_back` passed, including the native writer and linked worktree. |
| 13 | 11-03 and 11-05. Failed candidate edits and competitor races preserve a complete registration or prior config. | Verified | The current selector verifies rollback, replacement-lock refusal and retry via real config state. Its public-lock inode assertion failed before the private-candidate follow-up. The newly covered umask case independently checks registration, prior mode, unrelated config and cleanup. |
| 14 | 11-04. Missing WSX on Git's PATH refuses without moving staged or remote state. Restoring PATH allows the operation. | Verified | Pinned `contract::installed_hooks_require_wsx_on_git_path` passed with the same registration across both PATH variants. |
| 15 | 11-04. A real cut suppresses pre-commit during replay and still runs ordinary and publication hooks. | Verified | All three pinned installed coexistence/cut, config-hook replay and reference-transaction publication selectors passed. |
| 16 | 11-04. User docs cover registration, runtime PATH, collision diagnosis, and recovery from both guard refusals. | Verified | README links to the guard guide, which matches the command output, Git floor and protected and personal refusal behavior. The documented ordinary-commit scope matches the accepted decision. |

## Artifacts and key links

GSD's artifact checks passed 6/6, 4/4, 2/2, 4/4 and 2/2 for plans 11-01 through 11-05. The literal key-link checker found the README link. The other links cross Rust modules or invoke the built CLI through Git, so they were traced through symbols and public execution.

| Connection | Observed wiring and data flow |
|---|---|
| CLI to installer and hook execution | `src/cli/mod.rs` dispatches both verbs to `Git::register_hooks`; the initial Git call checks the floor. The command table and pinned schemas constrain both new CLI envelopes. Git executes the plain registered commands with runtime PATH and live operands and stdin. |
| Effective Git config to common-file change | `src/git/config.rs` takes the common-config lock before `reserved_hook_records`. The selector accepts a single nonempty variable component after either reserved subsection. It disables trace output only for the lookup child and preserves stderr diagnostics. Scope and origin identify ownership. The four edits apply to a private candidate on the same filesystem. The installer checks the open lock's identity and renames the candidate over the live config. |
| Registry test to installer | `tests/harness/install_hooks.rs` invokes the public command and checks the config rows and hook list using native Git. It separately checks both no-op file identities and lock and candidate cleanup. |
| Commit event to staged decision | `src/guard/mod.rs` exposes `pre_commit`. `model::protected_set` and personal-branch classification use `integration_name` to read the ordered integration refs exactly with lazy fetching disabled. Only an absent rung permits fallthrough. Cut-record identity still uses the exact ref and blob parser. Personal-path classification reads the Git-selected index at the worktree root. |
| Cut replay to Git children | `src/git/replay.rs` suppresses pre-commit for the replay commit. Separate real Git controls in `tests/harness/contract.rs` observe ordinary hooks, replay progress and reference-transaction publication. |
| User guide to CLI results | README links to `docs/guard.md` and the guide links to the exit codes and schemas. |

## Behavioral evidence

| Lane | Observed result |
|---|---|
| Pinned PR full check | `scripts/check-in-container.sh all` at `6e1f488` passed formatting, Clippy and Nextest with 1,836 passed and 27 skipped. Nextest `1d5d2f0e-194c-47ba-8844-1f053f4113ff` and the final `check.sh: all OK` are in `target/gsd/phase-11-external-review/closeout-pr-r2-pinned.log`. |
| #96 failing and passing controls, Git 2.56.1 | `ship-fixes-red.log` shows the original implementation allowing the commit with a malformed integration tracking ref and misclassifying trace output during absent uninstall. `ship-fixes-targeted.log` records four passing selectors after the fix. `ship-fixes-integration.log` records the separate passing protected-branch selector after adding the malformed cached-HEAD case. `ship-fixes-clippy.log` records a pass. The verifier directly reran `install_hooks::absent_registration_works_with_git_tracing` and observed exit 0. |
| Genuine Husky 9.1.7 | The fresh Git 2.56.1 run returned 0 via `target/debug/deps/harness-2b34df2237c45d0c --exact contract::installed_hooks_coexist_with_relative_husky_hooks --nocapture` with the authorized `WSX_PHASE11_HUSKY_DIR`. It checked the tarball SHA-512 and package identity, ran the unmodified initializer, and observed both marker streams and push rows. Removing the user pre-commit dispatch removed only its marker. An initial bounded attempt timed out and the subsequent run completed in 4.07 seconds. The pinned default lane exercised fixture dispatch. |
| Accepted stock Git 2.55.0 floor | `target/gsd/quick-261216-kzb/floor/` records 12 exact passing selectors at `24b87ef`. `target/gsd/11-05/git255-lane/` records the updated ownership selector at `c5f9cea`, exit 0, with executable and helper fingerprint beginning `ed0fff62`. The later `gap-fix-git255.log` corroborates the raw Git broken-ref and missing-object diagnostics with tracing off and on. WSX remediation tests used Git 2.56.x. |
| WR-04 failing controls | For each event, the original selector wrongly refused its dotted sibling while the standalone control passed. Both exact runs exited 100. `.gsd/tdd-evidence/11-05/` holds the GSD `RED_EVIDENCE_OK` records. |
| Follow-up failing controls | `gap-fix-red.log` records the public-lock inode assertion and the tracing-enabled broken-ref failure, with two failing tests. `gap-fix-targeted.log` records four passing selectors after repair. `umask-red.log` records the pre-fix permission error under umask `0177`. `umask-targeted.log` records three passing selectors after repair. |
| Dependencies and baseline skips | `closeout-pr-deps.log` records success on the prior candidate. The #96 change leaves dependency inputs unchanged. The current pinned suite exercised all phase behavior selectors. |

The phase declares no standalone probe scripts. The recorded Git 2.55 ref-diagnostic probe supplements the named WSX scenarios.

## Requirements and decisions

| Requirement | Plans declaring it | Status | Evidence |
|---|---|---|---|
| GUARD-04 | 11-02, 11-04 | Satisfied | Exact branch and cut-record identity, selected-index semantics and opposing guard decision controls. |
| GUARD-05 | 11-01, 11-02, 11-04 | Satisfied | Ordinary-commit scope, retained staging, override and empty controls, and protected precedence. |
| HOOK-01 | 11-01, 11-03, 11-04, 11-05 | Satisfied | Real Git installer and ownership matrix, rollback and contention, global and actual Husky coexistence. |
| HOOK-02 | 11-01, 11-04 | Satisfied | Runtime PATH, Git operands and stdin, and attribution at real commit and push. |
| HOOK-03 | 11-01, 11-04 | Satisfied | Refusal before effects below the common floor and accepted stock Git 2.55.0 evidence. |

The phase traceability table contains the same five IDs as the plans. GSD's decision coverage check found 4/4 honored. Dennis accepted the stock Git 2.55.0 build from the digest-pinned bookworm devcontainer in prior DevFlow decision `18f1d5c289558608`, and confirmed ordinary `git commit` scope in `18f9db2eb9a9bda9`. Actual Husky was verified with the previously provisioned release. No further decision or human verification is pending.

## Advisory findings and scope

WR-02 concerns advice for an unknown cut-record version. The guard refuses that record. WR-03 concerns a stale config lock after abrupt termination. The guide covers recovery and the coordination risk of removing a live lock. The Phase 11 threat report records zero open threats. The #95 and #96 regression controls address the findings in scope. External review and publication of the replacement candidate are tracked in closeout. The implementation scan found no unresolved debt marker, stub, missing requirement, or blocking phase gap.

---

_Verified 2026-12-17T02:24:41Z by Codex (gsd-verifier)._
