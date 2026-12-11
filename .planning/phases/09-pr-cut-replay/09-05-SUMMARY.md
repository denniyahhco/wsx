---
phase: 09-pr-cut-replay
plan: 05
subsystem: cut
tags: [cli, git, worktree, replay, tdd]
status: complete
requires: ["09-04"]
provides:
  - Dirty cut override that replays committed content and reports the source changes
  - Source worktree operation detection before cut fetch and replay
affects: ["09-06", "09-09", "09-16"]
tech-stack:
  added: []
  patterns: [shared worktree status and pending-operation reads]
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
key-decisions: []
requirements-completed: ["PRCUT-06"]
coverage:
  - id: D1
    description: "Dirty cuts report the staged and unstaged paths in Git order and leave the source index, files, and status byte-identical."
    requirement: PRCUT-06
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#cut_with_allow_dirty_lists_the_dirty_paths_and_proceeds"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_with_allow_dirty_on_a_clean_source_lists_nothing"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_refuses_a_dirty_source"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#dirty_source_allowed::rust"
        status: pass
      - kind: e2e
        ref: "tests/cli.rs#cut_with_allow_dirty_twice_exits_with_usage"
        status: pass
    human_judgment: false
  - id: D2
    description: "On an attached source, a merge in progress counts as dirty and survives both an override and a refusal."
    requirement: PRCUT-06
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#cut_refuses_a_source_with_a_merge_in_progress"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_with_allow_dirty_proceeds_past_a_merge_in_progress"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#cut_reports_a_conflicted_merge_as_an_operation_and_its_paths"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
    human_judgment: false
actuals:
  tokens: 5426
  tasks: 2
  commits: 4
plan_head_before: c6d53f661a442144ff5c5cba49d55239179c4046
plan_head_after: b9a0487cc9ebab2272f400f44868842697129827
duration: 23min
completed: 2026-12-11
---

# Phase 9 Plan 05. Dirty source overrides and operations

`wsx cut --allow-dirty` replays the source branch's committed content. It reports staged and unstaged paths and any operation in progress without touching the source worktree or its index.

## Performance

- Started 2026-12-11T23:20:51Z
- Completed 2026-12-11T23:43:45Z
- Two tasks across seven files
- Worktree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`

## Task Commits

| Task | RED | GREEN |
| --- | --- | --- |
| Dirty source override | `cc8a302` | `118e336` |
| Pending source operation | `ec460f2` | `b9a0487` |

## TDD Gate Compliance

- Task 1 returned `RED_EVIDENCE_OK`. The dirty-status and diff-index fixture assertions passed. The real binary returned exit 2 because the parser counted the unknown flag as an extra operand, and nextest exited 100 at the expected binary exit assertion. After GREEN the command reports exactly `src/a.txt` then `src/c.txt`. The staged and unstaged edits stay out of the PR and the status, source file contents and index bytes stay identical. Without the flag the dirty-source control names the override, leaves the advanced fixture remote tip unfetched, and creates no refs.
- Task 2 returned `RED_EVIDENCE_OK`. A real merge with `MERGE_HEAD` and clean tracked status returned exit 0 before the pending-operation check. Nextest exited 100 on the expected exit 1 assertion. After GREEN the no-flag command refuses before fetching, and the flag permits the cut with the same merge head. A conflicting merge reports both the operation and the unmerged path and leaves the status intact.
- RED evidence is under `.gsd/tdd-evidence/09-05/` with the plan's compatible copies under `target/gsd/`.

## Verification

- Seven Task 1 and four Task 2 named checks passed. The baseline no-GSD Rust scenario exposed the updated dirty-refusal stderr before its pin was changed. The Rust-only dirty scenario uses the same dirty fixture with and without the flag, and checks the PR commit, blob record and unchanged files.
- The usage line is `usage: wsx cut [--allow-dirty] [<pr-branch>] [--json]`. The cut schema test passes with `dirty_operation` set and the pinned schema is byte-identical.
- The host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest recorded 1,585 passed and 40 skipped. The log is `target/gsd/09-05-all.log`. The final GREEN commit matches the tested binary diff fingerprint.
- Both RED fmt and clippy gates, image parity, cargo machete, and the pinned dependency check passed. Graphify was refreshed on the final code tree.

## Advisory self-review

The changed files match the plan inventory. Normal signing and Gitleaks hooks ran on all four task commits. No CI configuration, dependency declarations, or pinned schema changed. Ref creation and remote fetch observations come from local fixtures. The pending-operation check follows the existing detached-source refusal, so a rebase with detached HEAD still reaches that earlier refusal. The binary tests exercise a real merge, and other operation markers share the existing Git adapter.

## Self-Check: PASSED

The signed RED and GREEN pairs are reachable on the phase branch. The measured plan range, named assertions and full host exit record agree with the implementation.

## Next plan

Ready for 09-06.
