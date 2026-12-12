---
phase: 09-pr-cut-replay
plan: "11"
subsystem: cut
tags: [rust, git, replay, hooks, signing, nextest]
status: complete
requires: ["09-10"]
provides:
  - Per-child hook silencing for the detached cut replay
  - Rewriting-hook parity evidence and a live ref-transaction control
affects: ["09-12", "09-16", "09-17", PRCUT-02]
tech-stack:
  added: []
  patterns: [Git config scoped to a replay child, binary hook controls]
key-files:
  created: []
  modified:
    - src/cut/mod.rs
    - src/git/replay.rs
    - src/git/worktrees.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions: []
requirements-completed: ["PRCUT-02"]
coverage:
  - id: D1
    description: "Replay preserves the source message and silences directory and configuration hooks on the installed Git."
    requirement: PRCUT-02
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_keeps_the_message_under_a_rewriting_prepare_commit_msg_hook"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::a_plain_commit_runs_the_rewriting_hook"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_runs_no_replay_hooks_from_the_hooks_directory"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_runs_no_replay_hooks_defined_in_configuration"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::hook_rewrites_message::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::hook_rewrites_message::oracle"
        status: pass
    human_judgment: false
  - id: D2
    description: "The publishing transaction still invokes the user's hook with both refs and replay signing still works."
    requirement: PRCUT-02
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_publish_still_runs_the_reference_transaction_hook"
        status: pass
      - kind: integration
        ref: "tests/harness/signing.rs#signing::cut_replay_signed::rust"
        status: pass
    human_judgment: false
actuals:
  tokens: 4203
  tasks: 1
  commits: 2
duration: 15min
completed: 2026-12-11
plan_head_before: 4c5ea6ee4770bab7892505d47b37c9958a8c7e62
plan_head_after: 8b4c57491661ef41caeea99132f155825734a26f
---

# Phase 9 Plan 11 Summary

`wsx cut` keeps source message bytes when the repository has a rewriting hook. The temporary replay silences hooks while the publication transaction still reaches the repository's reference-transaction hook.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`. Execution started at 2026-12-12T02:34:01Z.

## Task commits

| Task | RED | GREEN |
| --- | --- | --- |
| Scope hook silencing to replay children | `8d16c55` | `8b4c574` |

## Accomplishments

- The replay adapter sets `core.hooksPath=/dev/null` and four event switches in the child configuration environment. It appends after inherited numbered entries and after inherited command-line configuration parameters that Git reads later. The index reset, detached worktree creation and cleanup use that same adapter.
- The configuration-hook fixture sets an inherited post-checkout override and confirms the local configuration is byte-identical after the cut.
- A plain Git commit in the fixture acquires the rewriting line. In a cut, the committed reference-transaction notification includes both the PR branch and its record.
- The recorded oracle adds the rewriting line and configures the PR upstream. The Rust scenario keeps the exact source message, and the signing scenario verifies the signed replay.

## TDD Gate Compliance

- The RED cut succeeded but appended `REWRITTEN BY HOOK` to the raw PR message. The message assertion failed with nextest exit 100. GSD accepted `RED_EVIDENCE_OK`, and the plain-commit control passed.
- With only `core.hooksPath` active, the configured hooks ran and nextest exited 100. With only the four event switches active, hooks in the directory ran and nextest exited 100. Restoring the adapter byte for byte passed both tests.
- All eight named gates passed on the restored code. The two single-mechanism logs and RED evidence are under `target/gsd/`.

## Minimum Git evidence for plan 09-17

The following five tests passed on the fixture's fixed PATH with Git 2.56.1. The pinned image reports Git 2.56.0. This plan measured the image version and ran the hook tests on the host. Git 2.54 behavior remains unverified and belongs to the separate plan 09-17 checkpoint.

- `contract::cut_keeps_the_message_under_a_rewriting_prepare_commit_msg_hook`
- `contract::a_plain_commit_runs_the_rewriting_hook`
- `contract::cut_runs_no_replay_hooks_from_the_hooks_directory`
- `contract::cut_runs_no_replay_hooks_defined_in_configuration`
- `contract::cut_publish_still_runs_the_reference_transaction_hook`

## Verification

The full host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest reported 1,664 passed and 28 skipped. The committed GREEN diff matches the tested fingerprint. Image parity, cargo machete and pinned cargo-deny passed.

## Advisory self-review

The file inventory omitted the normal and drop cleanup call sites in `src/cut/mod.rs`. Both now call the replay-only worktree removal adapter. Ordinary worktree removal and the shared publication transaction still use their original paths.

Gitleaks reported no staged leaks. The schema, dependencies, and CI configuration have no diff. Ref and hook claims come from isolated local fixtures. The pinned-image suite and phase verifier remain pending. Graphify refreshed the branch and indexes the new replay and cleanup helpers.

## Self-Check: PASSED

Both task commits are signed and reachable. The full host result matches the committed GREEN fingerprint. The verifier input `09-VALIDATION.md` has no diff.

## Next plan

Ready for 09-12.
