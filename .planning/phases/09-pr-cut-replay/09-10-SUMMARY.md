---
phase: 09-pr-cut-replay
plan: "10"
subsystem: cut
tags: [rust, git, replay, manifest, nextest]
status: complete
requires: ["09-09"]
provides:
  - Git-detected personal-to-shared rename and copy refusals before replay
  - JSON and human reporting for replayed changes to declared modified paths
affects: ["09-11", "09-12", "09-16", PRCUT-02]
tech-stack:
  added: []
  patterns: [NUL-delimited Git move detection, staged modified-path reporting]
key-files:
  created: []
  modified:
    - src/git/replay.rs
    - src/git/mod.rs
    - src/cut/mod.rs
    - src/cut/report.rs
    - src/model/mod.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions: []
requirements-completed: ["PRCUT-02"]
coverage:
  - id: D1
    description: "Refuse a Git-detected move of personal content into a shared path before creating the PR ref, record, or worktree."
    requirement: PRCUT-02
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_rename_from_a_personal_path"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_copy_of_an_unchanged_personal_file"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_personal_rename_whatever_diff_config_says"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::personal_rename_refuses::rust"
        status: pass
    human_judgment: false
  - id: D2
    description: "Replay changes to shared modified paths and list their source commits and paths in order."
    requirement: PRCUT-02
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_lists_changes_to_modified_paths"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_lists_no_modified_change_without_a_modified_line"
        status: pass
      - kind: unit
        ref: "src/model/mod.rs#model::tests::modified_entry_covers_paths_below_it"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::modified_path_listed::rust"
        status: pass
    human_judgment: false
actuals:
  tokens: 6970
  tasks: 2
  commits: 4
duration: 21min
completed: 2026-12-11
plan_head_before: 321ea3cc809d8872f36e05e5c112b3f8f9bf5eb0
plan_head_after: f8861341cad5579d4188bc727978b5209e0716b7
---

# Phase 9 Plan 10 Summary

`wsx cut` refuses a Git-detected rename or copy from a personal path into a shared path before creating a replay worktree. A successful cut includes each replayed change to a declared modified path in JSON and the human verdict.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Task commits

| Task | RED | GREEN |
| --- | --- | --- |
| Refuse a personal rename or copy | `5161849` | `431052b` |
| List replayed modified paths | `c31e31d` | `f886134` |

## Accomplishments

- Move detection reuses the fenced history read and requests explicit rename and copy detection, including unchanged copy sources. The parser preserves path bytes, preserves Git's pair order, and rejects malformed records.
- The refusal uses `personal_rename` for both operations. Its JSON identifies the source commit and every offending path pair. The human message names each operation and quotes both paths.
- The model uses the existing manifest coverage rule for modified paths. Replay reads the staged paths after stripping personal paths and records entries only for commits that changed the index. The list is attached to the report after publication succeeds.
- The `personal_rename_refuses` scenario is `fixed:`. The oracle exited 0, replayed the fixture note at `docs/notes.md`, and set the PR upstream. The Rust side refused without changing fixture refs or files.
- The `modified_path_listed` scenario is `fixed:` for the existing tracking difference. Both adapters replayed README.md and the oracle set the PR upstream. The separate contract test checked JSON and plain stdout in replay order.

## TDD Gate Compliance

- Task 1 intentionally failed with binary exit 0 instead of 1. The fixture read the original note bytes from the PR tree. Nextest exited 100 and GSD accepted `RED_EVIDENCE_OK`.
- Removing `--find-copies-harder` exposed a leak from the unchanged personal source. The binary again exited 0, and nextest exited 100. Restoring the byte-identical adapter passed the test.
- Task 2 intentionally failed at the modified-path assertion. The actual JSON array was empty after a successful cut. Nextest exited 100 and GSD accepted `RED_EVIDENCE_OK`.
- All nine Task 1 gates and seven Task 2 gates passed, including the raw newline parser control, both sides of each scenario, and both schema runs.

## Verification

The full host `scripts/check.sh all` exited 0 with `==> check.sh: all OK`. Nextest reported 1,657 passed and 28 skipped. The committed GREEN diff matched the tested fingerprint. The unchanged cut schema validated both populated fields. Evidence is under `target/gsd/`.

## Advisory self-review

The rename fixture puts the same note on the source parent and base so Git can apply a clean move. The first fixture attempt instead reached a rename/delete conflict and was discarded as RED evidence. The file inventory omitted the one-line `src/git/mod.rs` re-export for the adapter's path type.

Gitleaks found no staged leaks. Image parity, cargo machete and pinned cargo-deny passed. The test claims refer to isolated local fixture refs. The pinned-image suite and phase verifier remain pending.

Graphify's incremental refresh ran and indexed the replay adapter and contract tests. Its outline still omitted the new model method and report helper after a targeted refresh attempt, so the summaries and Rust checks are the evidence for those symbols.

## Self-Check: PASSED

Verified that all four task commits are signed and reachable. The worktree matched the committed test fingerprint, and the pinned schema had no diff.

## Next plan

Ready for 09-11.
