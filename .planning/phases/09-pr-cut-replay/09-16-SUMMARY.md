---
phase: 09-pr-cut-replay
plan: "16"
subsystem: cut
tags: [git, documentation, schema, nextest, container]
status: complete
requires: ["09-15", "09-17"]
provides:
  - User-facing cut documentation and JSON schema index
  - Host and pinned-image phase gate evidence
affects: [PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-06, PRCUT-07]
tech-stack:
  added: []
  patterns: [documentation contract test]
key-files:
  created:
    - docs/cut.md
  modified:
    - docs/json/README.md
    - src/cut/report.rs
    - .planning/phases/09-pr-cut-replay/09-VALIDATION.md
key-decisions: []
requirements-completed: ["PRCUT-01", "PRCUT-02", "PRCUT-03", "PRCUT-06", "PRCUT-07"]
coverage:
  - id: D1
    description: "The cut guide explains replay, publication, all nine refusal kinds and accepted limits."
    verification:
      - kind: unit
        ref: "src/cut/report.rs#cut::report::tests::cut_doc_names_every_refusal_kind"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::every_command_has_a_pinned_schema"
        status: pass
    human_judgment: false
  - id: D2
    description: "Host and pinned-image suites pass with the intended cut scenario registry."
    verification:
      - kind: integration
        ref: "scripts/check.sh all"
        status: pass
      - kind: integration
        ref: "scripts/check-in-container.sh"
        status: pass
      - kind: integration
        ref: "tests/harness/registry.rs#registry::rust_sides_not_enabled"
        status: pass
    human_judgment: false
  - id: D3
    description: "An outright cherry-pick failure reports Git's original diagnostic."
    requirement: PRCUT-07
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_whose_cherry_pick_fails_outright_exits_6_with_gits_error"
        status: pass
    human_judgment: false
commits: 2
plan_head_before: b9117afa46869a379d6b32d5acbd419ccd8761f1
plan_head_after: 36269baecffc1b7bb4f7278db7324f7af182a99c
actuals:
  tokens: 9603
  tasks: 2
  commits: 2
duration: 12min
completed: 2026-12-12
---

# Phase 09 Plan 16: Cut Documentation and Phase Gate Summary

The cut guide documents replay, publication, all nine refusal kinds and the accepted limits. The final host and pinned-image suites passed on the same signed revision.

Execution started at 2026-12-12T16:33:29Z in `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Task commits

| Task | Signed commit |
| --- | --- |
| Document cut and pin the refusal-kind contract | `96d8fd9` |
| Record the phase gate and validation map | `36269ba` |

## Documentation evidence

- `docs/cut.md` describes the read order, record format, refusal remedies and Git failure classes. The JSON index links the pinned schema. The exit-code registry already covers the error classes used by cut.
- The documentation test derives the nine kind words from the refusal variants and checks them against the schema. The test's control detects a missing kind. Temporarily removing the `personal_rename` row made the actual test exit 100 on that missing kind, and restoring it passed. The exit-code and schema-pin tests also passed.
- The guide describes the narrow retry guard and Git's rename-similarity limit. The 09-12 operator-accepted evidence covers the defensive fixture and its controls. The original disclosure scenario, its pre-fix RED and the oracle comparison remain unverified.

## Phase gate evidence

| Gate | Verified environment | Exit | Result |
| --- | --- | --- | --- |
| `scripts/check.sh all` | Host, Git 2.56.1 | 0 | 1,704 passed, 28 skipped, 329.969 seconds in nextest |
| `scripts/check-in-container.sh` | Pinned CI image on the Mac runner, Git 2.56.0 | 0 | 1,704 passed, 28 skipped, 119.584 seconds in nextest |
| `scripts/check.sh deps` | Host, pinned cargo-deny | 0 | Advisories, bans, licenses and sources passed |

Both full gates tested `96d8fd9d1a6fbfc060b9c655cd5542eb3cf8db91` and ended with `==> check.sh: all OK`. The running container reported that revision and image ID `sha256:269f7cd057eaccb52c17e9461f42ac5cc1bff564b0723be49ea91726f5753bb7`.

The named registry, no-agent-files registry, scoped oracle and outright cherry-pick failure tests passed individually. The only disabled cut Rust scenario is `scoped_and_unscoped_commits`, with its phase 10 reason. The cut signing scenario is enabled and passed in both suites. `Cargo.toml` and `Cargo.lock` have no diff from the phase source baseline `c8ee4d6`.

Logs and process exit codes are in `target/gsd/09-16-all.*`, `target/gsd/09-16-container.*`, `target/gsd/09-16-deps.*` and `target/gsd/09-16-task2-named.*`. The live image and revision are recorded in `target/gsd/09-16-container-runtime.log`.

## Compatibility

All five hook tests passed on host Git 2.56.1 and pinned-image Git 2.56.0. Git 2.54 remains the accepted minimum and configuration hook silencing on Git 2.54 and 2.55 remains unverified. The separate minimum-2.56 phase is the operator's recorded follow-up in 09-17.

## Advisory self-check

The documentation and its unit test are the only changes in the suite inputs. The tested revision and the current implementation match, with subsequent commits scoped to planning evidence. The validation update checked all 33 rows against the named test results and prior task evidence, marked all five Wave 0 items, and retained 09-12's exact evidence scope. It also corrected the planned nextest version to the actual 0.9.148 pin and added the measured test times. Graphify refreshed the worktree code graph and indexed the new documentation test. Phase verification remains with the orchestrator.

The local container invocation was blocked by the documented heavy-run guard. The Mac had a reachable Docker endpoint, the pinned image and a clear build path, so the canonical container script ran through the existing Mac runner.

## Self-Check: PASSED

The guide, schema index, documentation test and validation map exist. Both task commits are signed and reachable. Host, container, dependency and named-check exit records are 0.
