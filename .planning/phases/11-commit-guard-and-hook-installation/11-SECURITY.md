---
phase: "11"
slug: commit-guard-and-hook-installation
status: verified
threats_open: 0
asvs_level: 1
created: "2026-12-16"
---

# Phase 11 — Security

The level 1 audit uses the threat register in the five Phase 11 plans. The blocking threshold is high. Evidence is scoped to the phase re-verification checkout and the recorded tests for the same implementation.

## Trust Boundaries

| Boundary | Data crossing |
|---|---|
| WSX installer and Git | Git version, config scopes and origins, common config, native config lock |
| Git and commit guard | Branch and record identities, the selected index and staged paths |
| Git and configured hooks | Runtime PATH, hook arguments, pre-push stdin and replay controls |
| Test environment and package inputs | Pinned toolchain, Git build identity and verified Husky release |

## Threat Register

| ID | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|
| T-11-01 | Common config update | High | Mitigate | `register_hooks` holds a native config lock through classification and publication. `registration_serializes_and_rolls_back` exercises concurrent writers and a failed private edit. | Closed |
| T-11-02 | Installer Git floor | High | Mitigate | The CLI version gate precedes the installer. `git_compatibility_refuses_before_effects` checks refusal without effects. | Closed |
| T-11-03 | Diagnostic disclosure | Medium | Mitigate | Config conflicts report keys and origin classes. The ownership harness checks conflict output and config preservation. | Closed |
| T-11-04 | Branch and record identity | High | Mitigate | `src/guard/pre_commit.rs` uses exact branch and record identity. The protected branch and shared/cut branch contract tests exercise independent decisions. | Closed |
| T-11-05 | Selected index and staged paths | High | Mitigate | The selected index and NUL-delimited path plumbing preserve Git's commit inputs. `pre_commit_checks_gits_selected_index` covers staged data, including rename sides. | Closed |
| T-11-06 | Configured hook ordering | Medium | Accept in plan | The guard checks the index at invocation. The guard guide documents later hooks and the separate push boundary. | Closed |
| T-11-07 | Reserved registration classification | High | Mitigate | The installer checks scope, origin and singleton values under the lock, and declines conflicting writes. Plan 11-05 confines that classification to the two reserved subsections. | Closed |
| T-11-08 | Lock and atomic publication | High | Mitigate | One rename publishes the candidate. The serialization and rollback test covers private edit failure and competing writes. | Closed |
| T-11-09 | Stale locks and overlays | Medium | Accept in plan | Foreign locks cause a refusal with recovery guidance. The guide describes invoking-worktree checks. | Closed |
| T-11-10 | Hook command execution | High | Mitigate | `installed_hooks_require_wsx_on_git_path` exercises removal and restoration of the hook executable on Git's PATH. | Closed |
| T-11-11 | Replay and ordinary operation boundary | High | Mitigate | Installed coexistence and cut contract tests exercise active ordinary hooks, suppressed replay hooks and publication. | Closed |
| T-11-12 | Push input and runtime evidence | Medium | Mitigate | The installed coexistence harness uses scratch refs and fixture-owned payloads to assert arguments and ref-stream handling. | Closed |
| T-11-13 | Git config ownership read | High | Mitigate | The anchored query selects one variable component under either exact reserved name. Both dotted-hook lifecycle controls passed, including the ownership matrix on Git 2.55.0. | Closed |
| T-11-14 | Reserved hook conflict classification | High | Mitigate | The selector preserves arbitrary variables in the reserved subsections. Existing customized, duplicate and foreign-origin refusals and the separate native lock and rollback test passed at the 11-05 implementation revision. | Closed |
| T-11-SC | Package supply across all five plans | High | Mitigate | The tests use pinned tools and require the provisioned Husky tarball with its recorded SHA-512 before running the initializer. The validation ledger records provenance checks and Git floor evidence. | Closed |

## Accepted Risks Log

The plans document T-11-06 and T-11-09. This audit records no additional risk acceptance.

## Security Audit Trail

| Audit date | Threats assessed | Blocking threats open | Run by |
|---|---:|---:|---|
| 2026-12-16 | 13 | 0 | Codex |

## Security Audit 2026-12-16

| Metric | Count |
|---|---|
| Threats found | 15 |
| Closed | 15 |
| Open | 0 |
