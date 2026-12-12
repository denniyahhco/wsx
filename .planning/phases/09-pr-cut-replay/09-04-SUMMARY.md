---
phase: 09-pr-cut-replay
plan: 04
subsystem: cut
tags: [cli, git, replay, json, tdd]
status: complete
requires: ["09-03"]
provides:
  - Optional cut operand with a byte-for-byte source name plus -pr default
  - Protected PR names refused as usage errors before fetch or ref changes
affects: ["09-05", "09-08", "09-16"]
tech-stack:
  added: []
  patterns: [optional operand in command table, repository-aware usage validation]
key-files:
  created: []
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/cut/mod.rs
    - src/cut/report.rs
    - tests/cli.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
    - tests/harness/registry.rs
key-decisions: []
requirements-completed: ["PRCUT-01"]
coverage:
  - id: D1
    description: "An omitted PR name keeps the complete source name, appends -pr, and leaves workspace inference unchanged."
    requirement: PRCUT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#cut_without_a_name_appends_pr_to_the_source_branch"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#default_name_keeps_hyphens::rust"
        status: pass
    human_judgment: false
  - id: D2
    description: "An explicit name overrides the default. An omitted name on detached HEAD returns null PR and record names."
    requirement: PRCUT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#cut_with_a_name_uses_it"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_without_a_name_on_a_detached_head_refuses"
        status: pass
      - kind: e2e
        ref: "tests/cli.rs#cut_with_two_names_exits_with_usage"
        status: pass
    human_judgment: false
  - id: D3
    description: "Source, workspace, and integration names are usage errors without fetch or writes. Invalid branch syntax is rejected before discovery."
    requirement: PRCUT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#cut_named_for_the_source_branch_is_a_usage_error"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_named_for_the_workspace_branch_is_a_usage_error"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_named_for_the_integration_branch_is_a_usage_error"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_named_for_a_protected_branch_without_json_prints_only_stderr"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_with_an_invalid_name_is_a_usage_error_before_the_repository_is_read"
        status: pass
    human_judgment: false
actuals:
  tokens: 7759
  tasks: 2
  commits: 4
plan_head_before: fa6774d54a1ae361b238dcac03b772b6021e0fd5
plan_head_after: 9d75afd01229809bab163c1d085b3963da481522
duration: 15min
completed: 2026-12-11
---

# Phase 9 Plan 04. Default and protected PR branch names

`wsx cut` now derives the default PR branch from the complete source name and rejects source, workspace, and integration names before fetching or changing refs.

## Performance

- Started 2026-12-11T23:02:25Z
- Completed 2026-12-11T23:16:41Z
- Two tasks across eight files
- Worktree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`

## Task Commits

| Task | RED | GREEN |
| --- | --- | --- |
| Default PR branch name | `aba60e4` | `4c07c01` |
| Protected names as usage errors | `fa39672` | `9d75afd` |

## TDD Gate Compliance

- Task 1 returned `RED_EVIDENCE_OK`. The real command reached the exit-code assertion and exited 2 because the parser required a PR operand. The no-operand cut now creates `workspace/dev-topic-two-pr` with its cut record and one replayed commit. `wsx check` inferred `workspace/dev` both before and after the cut.
- Task 2 returned `RED_EVIDENCE_OK` for the integration case. Without a local `develop` ref, the earlier cut created it and exited 0. The source and workspace controls each produced `pr_branch_exists` with exit 1. Nextest exited 100 on each RED. After GREEN all three exit 2 with one JSON usage object, an unchanged ref list, and the original remote-tracking tip even though the fixture remote advanced.
- The detached plain-stderr control covers the protected workspace-name check without `--json`. The invalid-name control runs outside a Git repository and still exits 2.
- RED evidence is under `.gsd/tdd-evidence/09-04/` with the plan's compatible copies under `target/gsd/`.

## Verification

- Eleven named Task 1 checks and seven named Task 2 checks passed. The cut prints `usage: wsx cut [<pr-branch>] [--json]`.
- The new harness scenario is `Fixed`. The oracle run matched the recorded `feature/topic-two` ref and its `origin/develop` upstream. The Rust run matched `workspace/dev-topic-two-pr` and its blob record.
- The full host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest recorded 1,578 passed and 40 skipped. The log is `target/gsd/09-04-all.log`. The final GREEN commit has the same binary diff fingerprint as the tested changes.
- Image parity, cargo machete, the pinned dependency check, and both RED fmt and clippy gates passed. The Graphify code graph was refreshed.

## Advisory self-review

The plan's file inventory omitted `src/cut/report.rs`. The report formatter now emits the null names required by the detached refusal and already permitted by the pinned schema. The schema pin and exit-code docs passed unchanged-content checks. Image parity passed, and normal commit hooks reported no staged secrets. Branch and remote claims come from local test fixtures.

## Self-Check: PASSED

All four task commits have verified signatures. Each RED precedes its GREEN. The named checks, full host gate, and plan diff were checked against the committed implementation.

## Next plan

Ready for 09-05.
