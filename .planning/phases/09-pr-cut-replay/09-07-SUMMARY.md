---
phase: 09-pr-cut-replay
plan: 07
subsystem: cut
tags: [replay, merge, git, tdd]
status: complete
requires:
  - phase: 09-pr-cut-replay
    provides: "09-06 personal-path filtering and ordered replay"
provides:
  - "Preflight classification of integration, workspace, unsupported, and resolution-changing merges"
  - "Git merge-tree and raw tree-diff paths for Rule R"
affects: [PRCUT-01, "09-08"]
tech-stack:
  added: []
  patterns:
    - "Compare the recorded merge with Git's automatic tree before creating a replay worktree"
key-files:
  created: []
  modified:
    - src/cut/mod.rs
    - src/cut/report.rs
    - src/git/merge.rs
    - src/git/mod.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions:
  - "Use existing ancestry and history-fence helpers, with Git's NUL-delimited output for automatic merges and tree diffs."
requirements-completed: ["PRCUT-01"]
coverage:
  - id: D1
    description: "Skip integration and workspace merges and refuse unrelated or octopus merges before creating a worktree."
    requirement: PRCUT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_skips_a_merge_of_the_integration_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_skips_a_merge_of_the_workspace_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_merge_of_another_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_octopus_merge"
        status: pass
    human_judgment: false
  - id: D2
    description: "After a workspace update merge, replay only the branch's own changes and keep the source checkout intact."
    requirement: PRCUT-01
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::unscoped_after_update::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::unscoped_after_update::oracle"
        status: pass
    human_judgment: false
  - id: D3
    description: "Refuse a merge with its own non-personal changes and accept exact parent choices at conflicted paths."
    requirement: PRCUT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_merge_that_changes_a_cleanly_merged_file"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_skips_a_merge_that_resolved_a_conflict_by_taking_one_side"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_merge_that_resolved_a_conflict_with_new_content"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_skips_a_merge_whose_only_own_change_is_personal"
        status: pass
      - kind: unit
        ref: "src/git/merge.rs#git::merge::tests::merge_tree_preserves_a_conflicted_path_with_a_newline"
        status: pass
    human_judgment: false
actuals:
  tokens: 9072
  tasks: 2
  commits: 4
duration: 27min
completed: 2026-12-11
plan_head_before: 7b60b6c041379c31e0f9bdce5405738094bff1b9
plan_head_after: 835aaf23296e6e21fb7b73936eff6a950a7db008
---

# Phase 9 Plan 07 Summary

`wsx cut` now skips eligible integration and workspace merges, refuses other merges, and detects non-personal changes that a merge resolution introduced before it creates a replay worktree.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Task commits

| Task | Commit | Type |
| --- | --- | --- |
| 1 | `062b676` | RED, integration and unsupported merges |
| 1 | `88a1434` | GREEN, merge ancestry and workspace-update replay |
| 2 | `b4c4316` | RED, a merge with its own resolution changes |
| 2 | `835aaf2` | GREEN, Rule R |

## TDD Gate Compliance

- **Task 1 RED**. The real binary tried `git cherry-pick --no-commit` on the integration merge and got Git exit 128. The command returned exit 6 instead of 0. The unrelated merge control also returned 6 instead of 1. Both nextest runs exited 100. GSD accepted the integration RED record as `RED_EVIDENCE_OK`.
- **Task 2 RED**. Git merged `src/a.txt` cleanly in the fixture. The merge commit then restored the first parent's bytes, and the binary incorrectly cut and exited 0. Nextest exited 100 and GSD accepted the RED record as `RED_EVIDENCE_OK`.
- **Mutation**. Excusing every conflicted path caused `contract::cut_refuses_a_merge_that_resolved_a_conflict_with_new_content` to see binary exit 0 and fail with nextest exit 100. Restoring the exact source made the control pass.

## Verification

- The four classification tests verified the skip list and replay order, both unsupported shapes, and no cut worktree or ref on refusal.
- The new workspace-update scenario passed on both adapters with a no-update counterpart. The oracle's observed upstream setting accounts for its fixed classification.
- Both automatic merge adapter tests passed, including the byte-for-byte newline in a conflicted path and tree diff.
- The two existing merge-resolution scenarios passed on both adapters. Their recorded outcomes and classes were preserved, and their Rust stderr pins were taken from the observed diagnostics.
- The pinned cut JSON schema has no changes. The schema contract test, fixture registry, formatter, linter, image parity, `cargo machete --with-metadata`, and pinned `scripts/check.sh deps` passed.
- The full host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest recorded 1,617 passed and 34 skipped. The log is `target/gsd/09-07-all.log`. The final GREEN commit matches the tested binary diff fingerprint.
- Graphify refreshed the branch code graph, and the implementation commits have verified SSH signatures.

## Advisory self-review

The existing `Repo::is_ancestor`, history fence, and commit subject reader cover ancestry and lookup. Git's name-only tree diff preserves the required path order and controls, and the commit-based changed-path helper remains in use for ordinary replay. The automatic merge may create Git objects. It does not update refs or create a worktree.

The initial fixture edit was corrected before recording RED. The workspace test stages the intended file so the linked checkout never enters the fixture commit. Both refusal scenarios pin stable observed stderr without relying on a fixture commit ID. Normal commit hooks reported no staged leaks. CI configuration and dependency manifests were untouched. Fetch, branch and worktree observations came from local fixtures.

## Self-Check: PASSED

The two task pairs are committed and the full gate passed on the committed source fingerprint.

## Next plan

Ready for 09-08.
