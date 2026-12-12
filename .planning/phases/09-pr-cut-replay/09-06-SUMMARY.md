---
phase: 09-pr-cut-replay
plan: 06
subsystem: cut
tags: [git, replay, personal-paths, tdd]
status: complete
requires: ["09-05"]
provides:
  - Literal index reset of personal paths during cut replay
  - Ordered cut record entries for replayed, dropped, and already-applied commits
  - Raw-byte and declared-personal-path replay scenarios
affects: ["09-07", "09-10", "09-12", "09-16"]
tech-stack:
  added: []
  patterns: [NUL-terminated pathspecs, ordered replay dispositions]
key-files:
  created: []
  modified:
    - src/cut/mod.rs
    - src/cut/record.rs
    - src/cut/report.rs
    - src/git/replay.rs
    - src/git/spawn.rs
    - src/git/testing.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions: []
requirements-completed: ["PRCUT-02", "PRCUT-03"]
coverage:
  - id: D1
    description: "Strip personal changes without touching shared changes, deleting base-held files, or dropping raw path bytes."
    requirement: PRCUT-02
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#cut_strips_personal_paths_from_a_mixed_commit"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_keeps_a_base_file_at_a_personal_path"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_ignores_a_conflict_confined_to_a_personal_path"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_refuses_a_conflicting_commit_and_creates_nothing"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#quoted_personal_names::rust"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#no_gsd_custom_personal_path::rust"
        status: pass
    human_judgment: false
  - id: D2
    description: "Report skips and write version 1 pick, drop and applied entries in parent-first order."
    requirement: PRCUT-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#cut_drops_a_personal_only_commit"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_drops_a_commit_that_changes_no_path"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_lists_a_commit_already_on_the_base_as_applied"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_lists_commits_in_replay_order"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_refuses_when_every_commit_is_dropped_or_applied"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_refuses_an_all_personal_range_before_creating_a_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
    human_judgment: false
actuals:
  tokens: 9748
  tasks: 2
  commits: 4
plan_head_before: 36d5453ecbe7c5515f14555d2deb84f14f8041bf
plan_head_after: c6b089eebcf500b39f8ede0f4586e897863d2c59
duration: 43min
completed: 2026-12-11
---

# Phase 9 Plan 06. Strip personal paths and account for replay skips

`wsx cut` resets staged personal paths to the base index, discards personal-only and empty commits, and reports changes already present on the integration base. Successful cuts record the disposition of every selected commit in replay order.

## Performance

- Started 2026-12-11T23:47:41Z
- Completed 2026-12-12T00:30:39Z
- Two tasks across eight files
- Worktree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`

## Task commits

| Task | RED | GREEN |
| --- | --- | --- |
| Strip personal paths | `268891a` | `02b4687` |
| Classify and record skipped commits | `7719509` | `c6b089e` |

## TDD gate compliance

- `contract::cut_strips_personal_paths_from_a_mixed_commit` ran the binary successfully and failed on the PR tree containing `.planning/notes.md`. Nextest exited 100. GSD accepted `target/gsd/09-06-red-evidence.json` as `RED_EVIDENCE_OK`.
- `contract::cut_drops_a_personal_only_commit` failed its exit assertion because committing the now-empty index returned wsx exit 6. Nextest exited 100. GSD accepted `target/gsd/09-06-red-evidence-2.json` as `RED_EVIDENCE_OK`.
- A temporary mutation replaced the literal reset with removal from the index. `contract::cut_keeps_a_base_file_at_a_personal_path` exited 100 because the PR tree lost the base entry. Restoring the original file byte for byte made that assertion pass.

## Verification

- The cut tests verified base-file retention, personal-only conflict cleanup, a non-personal conflict refusal, whole-component matching, replay of consecutive edits to the same stripped path, and preserved author metadata and message.
- Git adapter tests verified a newline-bearing pathname, empty-list short circuit, and index equality before and after staging a change. Both custom-path and quoted-name scenarios now run on the Rust side and check the record.
- The mixed drop/applied refusal returned exit 1 with both counts, no cut refs, and no temporary checkout or registration. The all-personal refusal verified that the shared cut directory was never created.
- The full host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest recorded 1,601 passed and 38 skipped. The log is `target/gsd/09-06-all.log`. The final GREEN commit matches the tested binary diff fingerprint.
- Schema and CI image parity checks passed. `cargo machete` and the pinned Cargo dependency check passed. Graphify was refreshed.
- The message fidelity test used a UTF-8 fixture. The legacy Git encoding behavior is recorded in 09-RESEARCH.md and remains a backstop for phase 10.

## Advisory self-review

The plan listed the staged-path reset without the stdin helper it required. `src/git/spawn.rs` now exposes the existing fed-child machinery with per-call locale and deadline. The first full host run caught the missing discovery-suite entry for the new tests. Registering `git::replay::tests` in `src/git/testing.rs` made the exact suite registry and inherited-Git-environment controls pass before the full rerun. The no-GSD custom-path scenario became green in Task 2 because its subject requires a dropped commit. Git can retain the empty shared `wsx/cut/` parent on the mixed drop/applied path. The test verifies that no per-cut directory or Git worktree registration remains. Cargo manifests, lockfile, CI configuration, frozen Python and oracle files, and the pinned cut schema stayed unchanged. Normal commit hooks reported no staged leaks. Git ref and file claims come from local test fixtures.

The plan transfers rename-following protection to 09-12. This plan verified path stripping against the staged index and exercised no upstream rename involving a personal source.

## Self-Check: PASSED

Both tasks are committed. Each task commit is reachable from the phase branch and has a verified signature. The named tests and full host gate passed on the final source tree.

## Next plan

Ready for 09-07 once the orchestrator records wave progress.
