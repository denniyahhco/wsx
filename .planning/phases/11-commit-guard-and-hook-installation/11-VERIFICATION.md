---
phase: 11-commit-guard-and-hook-installation
verified: 2026-12-16T23:32:38Z
verified_head: 6ffd101f9ad20cdb650ea3950dba1f476f2717e0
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
covered_digest: "v4:sha256:672d05013590f8dedd2600a31d3991a48b3665f3ea74f4cfa3673b903bc09da6"
behavior_unverified: 0
overrides_applied: 0
decision_coverage:
  honored: 4
  total: 4
  not_honored: []
re_verification:
  previous_status: gaps_found
  previous_score: 14/16
  gaps_closed:
    - "WR-04: Install, reinstall and uninstall coexist with dotted pre-commit and pre-push user hook names while preserving exact reserved-name conflict behavior."
  gaps_remaining: []
  regressions: []
human_verification: []
---

# Phase 11 verification

**Goal** — One command arms both WSX guards alongside existing Git hooks. Ordinary commits that stage personal paths on integration, main or a recorded PR branch, or land directly on a protected branch, are refused with explicitly staged changes intact.

**Verdict** — Passed after `11 --auto --gaps-only`. WR-04 is closed. The pinned CI full check ran on `c5f9cea5ebe9064db9f482f5e4280b3e0134aa2a`. Git comparison confirmed that only planning files changed between that revision and the verification head. The recorded hashes of both gap-plan files match the live worktree.

## Observable truths

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | SC1. Install both hooks in common config without tracked-file or hook-file writes. Preserve unrelated hooks, including dotted siblings. Enforce the Git floor before effects, preserve no-op config identity, and serialize updates. | Verified | Fresh ownership and nested-origin selectors exercised install, no-op reinstall, uninstall and absent uninstall. Real Git observes the hooks and config independently. The pinned full suite passed version and lock/rollback checks. |
| 2 | SC2. Real commit and push run both hook families beside global traditional hooks and Husky, with Git's appended operands and WSX-attributed refusals. | Verified | Pinned global-hook selector passed. The fresh Husky selector ran the default fixture and the provenance-checked 9.1.7 initializer, measured both markers and removed one user stub as a control. |
| 3 | SC3. Refuse staged personal paths on integration, main and an exact recorded cut branch, with workspace, WSX-created and similarly named branches as controls. | Verified | Pinned `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches` passed. It drives a real cut, an actual `wsx new` branch and ordinary commits. |
| 4 | SC4. Refuse ordinary commits directly on integration or cached remote default, retaining staging and suggesting a new branch. The override replaces defaults and an explicit empty value disables the rule. | Verified | Pinned `contract::pre_commit_protects_exact_branches` and fresh `contract::installed_hook_refuses_a_protected_commit` passed. |
| 5 | SC5. Always-allow and always-refuse mutations of either guard decision fail. | Verified | The previous verifier recorded behavior-specific failures for all four mutations and a passing unmutated control. Git comparison confirms those guard and test inputs are unchanged, and the current pinned tests passed. |
| 6 | 11-01. Git selects WSX through runtime PATH and preserves real pre-push operands and rows. | Verified | Pinned `contract::installed_hooks_coexist_during_commit_push_and_cut` checked the real output and ref stream. The PATH-specific selector removed and restored WSX on Git's PATH. |
| 7 | 11-01 and HOOK-03. Both installer forms refuse below Git 2.55 before effects and report the full detected version. | Verified | Pinned `git_compatibility_refuses_before_effects` passed. The fixture observes calls and compares before/after state. The approved actual Git 2.55.0 lane passed the final ownership selector. |
| 8 | 11-01. Both new commands match their pinned result and refusal contracts. | Verified | Pinned `contract::every_command_has_a_pinned_schema` and `contract::every_command_output_matches_its_schema` passed. |
| 9 | 11-02. Use Git's selected index, inspect both staged rename paths and refuse bad inputs. | Verified | The pinned selected-index and personal-path selectors passed. `Repo::commit_staged_paths` preserves `GIT_INDEX_FILE` and uses `--no-renames`. |
| 10 | 11-02. Protection wins when both rules apply, and switching branches re-evaluates with staging retained. | Verified | The pinned personal-path test observes the branch switch and retry. The previous protected-always-allow control failed the precedence assertion. |
| 11 | 11-03 and 11-05. Attribute reserved-name conflicts by key, scope and origin. Preserve separately named hooks, including dotted siblings, on both installer paths. | Verified | Native Git lists `wsx-pre-commit.lint` and `wsx-pre-push.audit` in the test fixtures. Each survives the full WSX lifecycle with its original config. Existing customization, partial, duplicate and foreign-origin cases pass. |
| 12 | 11-03 and 11-05. Linked worktrees and native Git contend for one lock in both directions. | Verified | Pinned `install_hooks::registration_serializes_and_rolls_back` passed, including the native writer and linked worktree. |
| 13 | 11-03 and 11-05. Failed candidate edits and competitor races preserve a complete registration or prior config. | Verified | The same selector verifies rollback and retry via real config state. The selector change is limited to the read under the lock. |
| 14 | 11-04. Missing WSX on Git's PATH refuses without moving staged or remote state. Restoring PATH allows the operation. | Verified | Pinned `contract::installed_hooks_require_wsx_on_git_path` passed with the same registration across both PATH variants. |
| 15 | 11-04. A real cut suppresses pre-commit during replay and still runs ordinary and publication hooks. | Verified | All three pinned installed coexistence/cut, config-hook replay and reference-transaction publication selectors passed. |
| 16 | 11-04. User docs cover registration, runtime PATH, collision diagnosis, and recovery from both guard refusals. | Verified | README links to the guard guide, which matches the command output, Git floor and protected and personal refusal behavior. The documented ordinary-commit scope matches the accepted decision. |

## Artifacts and key links

GSD's artifact checks passed 6/6, 4/4, 2/2, 4/4 and 2/2 for plans 11-01 through 11-05. The literal key-link checker found the README link. The other links cross Rust modules or invoke the built CLI through Git, so they were traced through symbols and public execution.

| Connection | Observed wiring and data flow |
|---|---|
| CLI to installer and hook execution | `src/cli/mod.rs` dispatches both verbs to `Git::register_hooks`; the initial Git call checks the floor. The command table and pinned schemas constrain both new CLI envelopes. Git executes the plain registered commands with runtime PATH and live operands and stdin. |
| Effective Git config to common-file change | `src/git/config.rs` takes the common-config lock before `reserved_hook_records`. The selector accepts one nonempty variable component after either reserved subsection. Thus exact-scope customizations still reach classification. Scope and origin determine whether each key belongs to the common config. The private candidate applies the four explicit edits and a single rename publishes them. |
| Registry test to installer | `tests/harness/install_hooks.rs` invokes the public command and checks the config rows and hook list using native Git. It separately checks both no-op file identities and lock and candidate cleanup. |
| Commit event to staged decision | `src/guard/mod.rs` exposes `pre_commit`. The handler uses the invoking worktree, `model::protected_set`, and `record::record_ref` with an exact ref read. Personal-path classification reads the Git-selected index at the worktree root. |
| Cut replay to Git children | `src/git/replay.rs` suppresses pre-commit for the replay commit. Separate real Git controls in `tests/harness/contract.rs` observe ordinary hooks, replay progress and reference-transaction publication. |
| User guide to CLI results | README links to `docs/guard.md` and the guide links to the exit codes and schemas. |

## Behavioral evidence

| Lane | Observed result |
|---|---|
| Fresh exact ownership, Git 2.56.1 | Exit 0, 1/1 passed, Nextest `c8c8b351-9590-451a-89eb-331907d21eb4`. Both standalone and dotted user hooks survive the lifecycle. Existing exact-name conflict cases still refuse. |
| WR-04 failing controls | For each event, the standalone case passed before the original selector refused fresh install of the dotted sibling with CLI exit 1. Each target Nextest run executed one test and exited 100. GSD classified both as `RED_EVIDENCE_OK`. Inputs and logs are retained under `.gsd/tdd-evidence/11-05/`. The prior verifier also observed unchanged config on false refusal and a passing rename-only reinstall and uninstall. |
| Fresh actual Husky 9.1.7 | Exit 0, 1/1 passed, Nextest `ed3b53df-106d-467c-858f-0e6a098bc474` with the provisioned `WSX_PHASE11_HUSKY_DIR`. The selector also ran the network-free fixture. |
| Fresh nested ownership and protected commit | Each exited 0 with 1/1 passed, Nextest `db779df8-42ff-4d4c-8adb-dddcbdb0fb35` and `cbf53427-67da-4997-9954-74bdd7d14424`. |
| Pinned CI full check, Git 2.56.0 | `target/gsd/11-05/container-all.log`, `container-all.exit` and `container-all.head` record exit 0, fmt and Clippy passes, 1,838 tests passed and 27 baseline skips (337.061s Nextest). Includes the exact lock and rollback selector and the named regression checks above. |
| Accepted Git 2.55.0 floor | `target/gsd/11-05/git255-lane/` records Git 2.55.0, executable and helper fingerprint beginning `ed0fff62`, final implementation revision, and exit 0 for the updated ownership selector. The earlier `target/gsd/quick-261216-kzb/floor/results.tsv` recorded 12 successful selectors on that provenance. The earlier floor run preceded the selector fix and regression addition. |
| Build and dependencies | Recorded wave build, dependency audit and cargo-machete exits were 0. The sandboxed full host run encountered foreign-owner fixture setup failures. The 12 exact native-host controls and the complete pinned CI run passed. |

The first 9-second ownership and Husky attempts timed out without a verdict. Their separately bounded reruns above passed. No declared or conventionally named phase probe scripts were found.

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

WR-02 concerns advice for an unknown cut-record version. The guard refuses that record. WR-03 concerns a stale config lock after abrupt process termination, with recovery documented in the guide. The current review found no new issues in the 11-05 delta. The threat report records zero blocking threats. No untracked must-have or unresolved debt marker was found.

---

_Verified 2026-12-16T23:32:38Z by Codex (gsd-verifier)._
