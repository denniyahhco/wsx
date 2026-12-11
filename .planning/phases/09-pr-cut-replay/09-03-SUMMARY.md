---
phase: 09-pr-cut-replay
plan: 03
subsystem: cut
tags: [git, replay, worktree, json, tdd]
status: complete
requires: ["09-01", "09-02"]
provides:
  - Unscoped cut replay from the current worktree onto the fetched or local integration tip
  - Atomic publication of a PR branch and version 1 blob record
  - Local branch-name and replay-conflict refusals
affects: ["09-04", "09-05", "09-06", "09-07", "09-08", "09-13", "09-14", "09-15"]
tech-stack:
  added: []
  patterns: [detached replay worktree, paired expected-absent ref transaction, strict JSON envelope]
key-files:
  created:
    - src/cut/mod.rs
    - src/cut/record.rs
    - src/cut/report.rs
    - src/git/replay.rs
    - docs/json/cut.v1.schema.json
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/main.rs
    - src/git/mod.rs
    - src/git/worktrees.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions: []
requirements-completed: ["PRCUT-01", "PRCUT-02", "PRCUT-03", "PRCUT-06", "PRCUT-07"]
coverage:
  - id: D1
    description: "Replay a source commit onto the fetched integration tip while preserving author, date and message."
    requirement: PRCUT-02
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_replays_the_branch_onto_the_fetched_base"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_without_a_base_remote_starts_from_the_local_integration_branch"
        status: pass
    human_judgment: false
  - id: D2
    description: "Publish branch and blob record locally while preserving the source checkout and remote refs."
    requirement: PRCUT-03
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_replays_the_branch_onto_the_fetched_base"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_run_twice_refuses_the_second_time"
        status: pass
    human_judgment: false
  - id: D3
    description: "Refuse conflicts and taken branch names with no partial refs or remaining replay worktree."
    requirement: PRCUT-07
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_conflicting_commit_and_creates_nothing"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_existing_pr_branch"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_name_nested_inside_a_branch"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_name_a_branch_nests_inside"
        status: pass
    human_judgment: false
  - id: D4
    description: "Run cut in a repository without agent files under the pinned version 1 JSON contract."
    requirement: PRCUT-06
    verification:
      - kind: e2e
        ref: "tests/harness/cut.rs#cut::no_gsd_repo::rust"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_has_a_pinned_schema"
        status: pass
    human_judgment: false
actuals:
  tokens: 16169
  tasks: 2
  commits: 4
duration: 34min
completed: 2026-12-11
plan_head_before: 30c8827463a275d135f0560e8492d72a22648800
plan_head_after: af643be906f7ff09f0007a8bfa0cef0de7243fb5
---

# Phase 9 Plan 03 Summary

`wsx cut PR-BRANCH` replays a source branch’s own commits onto the fetched integration tip using a detached worktree. One ref transaction publishes the PR branch alongside its version 1 blob record. A taken or nested branch name or an unmerged replay path yields a named refusal.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Task commits

| Task | RED | GREEN |
| --- | --- | --- |
| Fetched-base replay and record publication | `33a42fb` | `ddac070` |
| Conflict and branch-name refusals | `728c533` | `af643be` |

## TDD Gate Compliance

Both RED records returned `RED_EVIDENCE_OK`. The first named test reached the binary’s exit assertion and failed with nextest 100 because `wsx cut` was unknown and exited 2. After the tracer commit, the full set of 15 named tracer checks passed.

Each of the five refusal subjects then reached its intended binary assertion and failed with nextest 100 on exit 6 instead of 1. The conflict fixture reached a real failing cherry-pick, and the JUnit named that single failing test. The GREEN cut reports the conflicted commit and path, keeps Git’s diagnostics, and removes its replay worktree. Both nested-name directions, the existing branch, and the second invocation preserve the earlier refs. Rerere’s exit 1 alone does not make a conflict if the worktree has no unmerged paths.

## Verification

- The final host `scripts/check.sh all` exited 0 with `==> check.sh: all OK`. Nextest recorded 1,566 passed and 40 skipped.
- All seven refusal checks passed. The tracer’s no-GSD and devflow-layout controls and the registry and schema cases passed.
- `git hash-object --no-filters docs/json/cut.v1.schema.json` matches the ninth schema pin. Every object disallows extra properties and the refusal enum includes all nine phase kinds.
- The image parity check, `cargo machete`, and `scripts/check.sh deps` passed. Cargo-deny reported the existing duplicate `hashbrown` warning.
- The Graphify code graph was refreshed. Plan evidence is under `target/gsd/`.

## Advisory self-review

The diff stays within the 12 planned paths. The named and full host gates checked the previous command surface alongside the new command. Normal Gitleaks checks ran on all task commits. The test checks local fixture remotes before and after replay and verifies no push. The pinned-image suite and phase verifier remain pending.

The tracer waits until later plans for personal-path stripping, scoped selection, and replay hook silencing. It is an internal phase milestone.

The existing [agent-hooks issue 7](https://github.com/denniyahh/agent-hooks/issues/7) tracks a commit-message hook that reads the mutable default Codex model. DevFlow question `18f9541798d4c897` was answered by denniyahh with `align-and-retry`. The configured model was aligned with the persisted session model, and the normal hook and SSH signature verification passed on retry.

## Self-Check: PASSED

Both tasks are committed, their signatures verified, and the resulting source diff matches the one tested by the full host gate.

## Next plan

Ready for 09-04.
