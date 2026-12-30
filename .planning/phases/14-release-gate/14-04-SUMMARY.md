---
phase: 14-release-gate
plan: "04"
subsystem: testing
tags: [release-gate, nextest, oracle, git-compatibility]
requires:
  - phase: 14-03
    provides: The completed DevFlow trial handoff and fetch regression
provides:
  - Enabled Rust signed-sync scenario
  - Candidate-bound release checks and exact Git compatibility results
affects: [14-05, 14-06, 15]
tech-stack:
  added: []
  patterns: [Exact candidate checkouts, child executable tracing, inventory reconciliation]
key-files:
  created: []
  modified: [tests/harness/signing.rs, tests/harness/scenario.rs]
key-decisions:
  - "[auto] Give synthetic PATH fixtures the pinned real Cargo inside an outer buildq ticket so the fixture can replace CARGO_HOME and still reach the intended executable."
  - "[auto] Use the verified DevFlow image's complete Git 2.55.0 executable, helpers and templates in a disposable pinned WSX container to test the exact support floor."
requirements-completed: [REL-03]
coverage:
  - id: D1
    description: "Signed sync runs on both registered sides with the existing signed merge and unsigned fetched-commit expectations"
    requirement: REL-03
    verification:
      - kind: integration
        ref: "scripts/check.sh test -E 'test(=signing::sync_merge_signed::rust)'"
        status: pass
      - kind: integration
        ref: "scripts/check.sh test -E 'test(=signing::sync_merge_signed::oracle)'"
        status: pass
    human_judgment: false
  - id: D2
    description: "Formatting, Clippy, dependency checks and every registered scenario side were verified on the measured candidate"
    requirement: REL-03
    verification:
      - kind: integration
        ref: "scripts/check.sh all and scripts/check.sh deps; release-checks.json and current-scenarios.json"
        status: pass
    human_judgment: false
  - id: D3
    description: "The full suite passed under current Git, pinned CI Git and exact Git 2.55.0, with fixture executable traces in each lane"
    requirement: REL-03
    verification:
      - kind: integration
        ref: "git-matrix.json and release-04/{current-dedicated,pinned,floor}-observations"
        status: pass
    human_judgment: false
duration: 90min
completed: 2026-12-30
status: complete
plan_head_before: 863138c11b84706d0750418ad85ffe10ef579e7c
plan_head_after: ea3a8011a980794ce3fbe6be4f65ea18a39a41f6
commits: 1
actuals:
  tokens: 331408
  basis: touched
  tasks: 3
  commits: 1
---

# Phase 14 Plan 04 Summary

The release checks and Git compatibility suites passed on `ea3a8011a980794ce3fbe6be4f65ea18a39a41f6`. Each lane exercised all 118 registered Rust sides and all 84 applicable oracle sides.

## Accomplishments

- Enabled the Rust side of `signing::sync_merge_signed`. Both sides still require the merge to be signed and the fetched commit to remain unsigned. The existing oracle outcome and Rust comparison passed, along with registry consistency.
- Ran formatting, locked all-target Clippy and the full suite using `scripts/check.sh all`. Pinned cargo-deny 0.20.2 and cargo-machete passed separately. The registry printed exactly `Rust side not enabled (0):`. The reconciler matched the committed registrations to the pinned nextest 0.9.148 inventory and JUnit results.
- Verified the three Git lanes on separate clean checkouts with independent targets. Each lane traced the fixed PATH, signed Rust sync, oracle sync, a real hook-installation fixture and a fixture whose PATH replacement forwards to the same Git. The DevFlow stock and adapted observers separately recorded their host Git.

## Verification

| WSX lane | Resolved Git | Full suite | Fixture traces |
| --- | --- | --- | --- |
| Native | `/usr/bin/git`, 2.98.0 | 2,178 passed in 351.543s, exit 0 | Five probes passed |
| Pinned CI | `/usr/local/bin/git`, 2.56.1 | 2,178 passed in 584.046s, exit 0 | Five probes passed |
| Exact minimum | `/usr/local/bin/git`, 2.55.0 | 2,178 passed in 678.857s, exit 0 | Five probes passed |

All three inventories contain 26 ignored tests outside the required scenario sides. The unfiltered lanes executed all selected tests and every required Rust and oracle side on the same committed inputs. A passing fixed-case oracle test means the recorded defect was still observed. Four existing tests proved that the oracle judge rejects an outcome that becomes the desired result or drifts from the recorded defect.

- The pre-edit registry returned exit 0 with one disabled side. The explicitly selected ignored signing test passed before enablement. Restoring only the ignore marker in a disposable copy caused the zero-disabled gate to reject the result again.
- Each reconciliation rejected an empty test inventory, a positive disabled count, and deletion of the signing Rust result from JUnit. The exact Git floor check rejected the unmodified pinned Git 2.56.1 image.
- WSX image parity passed for all four CI job images. The tested pinned image digest is `sha256:b7d424781c0e8b5b2897f0c57cb69a15675cc2bbd260be24dce6e0672914830e`. The floor overlay came from the cached DevFlow image at `sha256:4b356e56d256b8e835c7e08b2aef302cc92b7c459e5705ac36a6e6d090955f00`. Its Git, upload-pack and receive-pack shared executable digest `ed0fff62c12b907f23517b7031d21fecb922db48e480b5b6445f1b63e6cd605c`.
- The cached DevFlow CI image independently reported Git 2.55.0. DevFlow's measured CI run at `bad110d` used the same workflow bytes as trial revision `9878cc5`. Its pinned Test job logged Git 2.55.0 and its Ubuntu-hosted Service job logged Git 2.56.1. [DevFlow Test job](https://github.com/denniyahhco/devflow/actions/runs/52818323874/job/163497376382) and [DevFlow Service job](https://github.com/denniyahhco/devflow/actions/runs/52818323874/job/163497376490).

## Evidence

The primary workspace retains the evidence under `target/gsd/phase-14/run-ng8x5_n9`.

| Artifact | SHA-256 |
| --- | --- |
| `release-checks.json` | `12e4ddd842e8a5f8cb1f6237409f9ff12673691a3887a43eb1644d62cf6b7654` |
| `git-matrix.json` | `7fd064966364231899a61cba2d8dfc17d6402fb628ffe9981c1aefa2b68ee043` |
| `release-04/test-inputs.git-tree` | `2cd9ad0fec1fe4f827e7feee9d566560bf188e36a25f78442ceec6b52f0ff623` |

The receipts link to the original command logs, JUnit and inventory files, provenance and child traces. `release-04` contains the replay scripts and the original native failure receipts. Graphify refreshed the branch index at `ea3a801`.

## Task Commits

- Task 1, scenario enablement, `ea3a801`.
- Tasks 2 and 3 produced the separately hashed release and Git matrix receipts recorded here.

## Deviations from Plan

- The first native attempt used the host Cargo shim inside fixtures that reset PATH or CARGO_HOME and ran in a sandbox that disallowed UID mapping. It exited 100 with 2,159 passes and 19 failures. A process trace showed the coverage fixture alternating between its stub and the shim in one PID. I stopped that child after confirming the cycle so nextest could record the outcome. One-variable controls passed with real pinned Cargo, and the foreign-owner control passed with normal host namespaces. The complete corrected run used an outer buildq ticket, actual Cargo from the pinned Rust 1.99.1 toolchain and the normal host user namespace. [Agent Hooks issue #44](https://github.com/denniyahhco/agent-hooks/issues/44).
- The worktree lacked its own `.tools/bin`. The checks used the primary workspace's exact pinned nextest and cargo-deny binaries after verification. The host's default nextest reported 0.9.155 and the project pin is 0.9.148.

## Next Phase Readiness

Plan 14-05 can use the tested source identity at `ea3a801`. Plan 14-06 compares the committed input tree with its final candidate before reusing these measurements and reruns checks affected by any changed input.

## Self-Check: PASSED
