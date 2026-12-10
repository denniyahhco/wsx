---
phase: 08-worktree-lifecycle
plan: 09
subsystem: worktree
tags: [rust, git, worktree, landed-check, patch-id, squash, d-15, d-16, d-22, d-29, wtree-04]
status: complete

requires:
  - phase: 08-worktree-lifecycle
    provides: "08-06: Repo::git_merge_base; 08-08: history reads in src/git/merge.rs"
provides:
  - "worktree::landed::check(repo, git, model, tip, target) -> Result<Verdict, git::Error>; Verdict::{Landed(Landed), NotLanded { paths }}; Landed::{NoChanges, Content, Squash, Commits} with kind() no_changes | content | squash | commits"
  - "src/git/patches.rs: Repo::first_parent_line, first_parent_merges, own_commits, changed_paths, patch_ids, patch_id_of"
affects: [08-10 wsx rm, 08-11 wsx rm --force]

actuals:
  tokens: 8900
  tasks: 2
  commits: 4
plan_head_before: 3732550189e4ace94147f95fe5bf9fc86993399f
plan_head_after: e345767dc00c70b8f328639c101b401d8c2763d7

tech-stack:
  added: []
  patterns:
    - "The branch's own commits: non-merge commits since the record fork, less the workspace merges and fast-forwards it absorbed"
    - "Patch-ids from plumbing diff-tree piped to git patch-id --stable, paths after -- under --literal-pathspecs"

key-files:
  created:
    - src/worktree/landed.rs
    - src/git/patches.rs
  modified:
    - src/worktree/mod.rs
    - src/git/mod.rs
    - src/git/merge.rs

key-decisions:
  - "Repo::history_read, ids_on_lines and shown in src/git/merge.rs became pub(super) so src/git/patches.rs reads history the same way; no new child settings"
  - "The integration patch-id set S reuses Repo::own_commits (rev-list --no-merges I --not M); no separate helper"
  - "patch_ids and changed_paths pass --root, so an unrelated root commit counted as the branch's own keeps a patch and a path and can only refuse"
  - "patch-ids are returned as hex Strings, validated with ObjectId::from_hex's length and hex rule, not as ObjectId (they are not object ids)"

patterns-established:
  - "Landed-check fixture: a clone of source/develop with workspace ws (.wsx.conf only .planning) and branch feat cut from it; integration edits land in source and are fetched"

requirements-completed: [WTREE-04]

coverage:
  - id: D1
    description: "The check judges only the branch's own changes since its workspace fork: a squash counts beside an unlanded workspace change present at the fork, merged by an update, or reached by a fast-forward update"
    requirement: WTREE-04
    verification:
      - kind: unit
        ref: "src/worktree/landed.rs#squash_beside_an_unlanded_workspace_change_merged_by_update_is_content"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#squash_beside_an_unlanded_workspace_change_at_the_fork_is_content"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#squash_after_a_fast_forward_update_is_content"
        status: pass
    human_judgment: false
  - id: D2
    description: "Fail-safe: a merge of another branch absorbs nothing; nothing or half landed refuses with the differing paths; personal-only is no_changes"
    requirement: WTREE-04
    verification:
      - kind: unit
        ref: "src/worktree/landed.rs#a_merged_feature_branch_counts_as_the_branchs_own_change"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#nothing_landed_is_not_landed"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#half_landed_is_not_landed"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#only_personal_changes_are_no_changes"
        status: pass
    human_judgment: false
  - id: D3
    description: "Pattern 5 cases on the own changes: A content, F content, E squash, B squash, F2 commits, C not landed; whitespace-only difference is squash; far edit then squash after an update is squash"
    requirement: WTREE-04
    verification:
      - kind: unit
        ref: "src/worktree/landed.rs#squash_is_content"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#rebase_merge_is_content"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#later_edit_after_squash_is_squash"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#far_edit_then_squash_is_squash"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#rebase_merge_then_far_edit_is_commits"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#near_edit_then_squash_is_not_landed"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#a_whitespace_only_difference_is_still_landed"
        status: pass
      - kind: unit
        ref: "src/worktree/landed.rs#far_edit_then_squash_after_update_is_squash"
        status: pass
    human_judgment: false

duration: 13min
completed: 2026-12-08
---

# Phase 8 Plan 09: The landed check Summary

**worktree::landed::check judges a branch's own non-personal changes since its record fork (workspace update merges and fast-forwards left out) against the local integration ref by content, then a squash patch-id, then per-commit patch-ids, all from plumbing rev-list/diff-tree/patch-id with no fetch.**

## Working tree

- `git rev-parse --show-toplevel`: /var/home/denniyahh/Github/wsx/.worktrees/phase-08
- `git rev-parse --abbrev-ref HEAD`: feature/phase-08

## Performance

- Started: about 2026-12-08T23:21Z
- Completed: 2026-12-08T23:33Z
- Tasks: 2 (4 commits)
- Files: 2 created, 3 modified

## Accomplishments

- `check` steps 1-7 as the plan words them: fork F (record target when an ancestor of the tip, else `git merge-base I B`, none is NotLanded with no paths), absorbed set A, own commits O, paths P without personal paths, R by gix `tree_diff(B, I)` restricted to P, S over `rev-list --no-merges M..I`, combined patch from Fa, per-commit patch-ids of own commits not on I.
- `src/git/patches.rs`: every child is `history_read`-shaped (`--no-replace-objects`, graft and shallow files pointed where none exist); `diff-tree` only, `rg -n -F '"diff",' src/git/patches.rs` exits 1.
- Declared `#[cfg_attr(not(test), expect(dead_code, reason = "first caller: wsx rm, plan 08-10"))] mod landed;` (rustfmt spreads it over four lines); clippy -D warnings is clean with patches.rs covered by it, as the plan measured. 08-10 must remove the attribute.

## Task Commits

1. Task 1 RED: `fc914ae` test(08-09): pin the landed check on the branch's own changes
2. Task 1 GREEN: `bedf31c` feat(08-09): judge a branch's own changes by content for wsx rm
3. Task 2 RED: `acea256` test(08-09): pin the landed check's patch-id cases
4. Task 2 GREEN: `e345767` feat(08-09): count squash and rebase merges as landed by patch-id

## TDD Gate Compliance

- Task 1 RED: `worktree::landed::tests::squash_beside_an_unlanded_workspace_change_merged_by_update_is_content` exit 100 on the verdict assertion (left `("not_landed", [])`, right `("content", [])`); `target/gsd/08-09-red-evidence.json` -> `RED_EVIDENCE_OK`. The other eight at RED each exit 100 with left `("not_landed", [])` (the stub returns no paths, so the three not-landed controls fail on their paths too): at_the_fork 100, fast_forward 100, merged_feature_branch 100, squash_is_content 100, rebase_merge_is_content 100, nothing_landed 100, half_landed 100, only_personal 100.
- Task 1 GREEN: all nine exit 0, one `scripts/check.sh test -E 'test(=...)'` per name.
- Task 2 RED: `worktree::landed::tests::later_edit_after_squash_is_squash` exit 100 (left `("not_landed", ["a.txt"])`, right `("squash", [])`); `target/gsd/08-09-red-evidence-2.json` -> `RED_EVIDENCE_OK`. far_edit_then_squash 100, rebase_merge_then_far_edit 100, far_edit_then_squash_after_update 100, whitespace_only 100, each left `("not_landed", ["a.txt"])`. Controls at RED: near_edit_then_squash_is_not_landed 0, a_merged_feature_branch 0, nothing_landed 0, half_landed 0.
- Task 2 GREEN: the nine names of Task 2's verify loop exit 0; `scripts/check.sh all` exit 0, last log line `==> check.sh: all OK` (1427 tests passed, 42 skipped; `target/gsd/08-09-all.log`).

## Mutation record (Task 1)

With `check` changed in the working tree to F = `git_merge_base(I, B)` and an empty A:
- squash_beside_..._merged_by_update_is_content: exit 100, left `("not_landed", ["x.txt"])`
- squash_beside_..._at_the_fork_is_content: exit 100, left `("not_landed", ["x.txt"])`
- squash_after_a_fast_forward_update_is_content: exit 100, left `("not_landed", ["x.txt"])`
- controls a_merged_feature_branch (R = [y.txt]), nothing_landed (R = [a.txt, b.txt]), half_landed (R = [b.txt]): exit 0, not landed with their paths.

Restored from a byte copy (`cmp` equal; the GREEN change was not yet committed, so `git diff --quiet` against HEAD did not apply): the six exit 0.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] RED stub needed a dead-code expectation in the test build**
- **Found during:** Task 1 RED
- **Issue:** with the stub returning only `NotLanded`, `Landed` and `Verdict::Landed` are never constructed in the test build, so `clippy --all-targets -D warnings` would fail the RED gate.
- **Fix:** `#[cfg_attr(test, expect(dead_code, reason = ...))]` on both enums in the RED commit only; removed in the GREEN commit.
- **Commit:** fc914ae (added), bedf31c (removed)

**2. [Rule 3 - Blocking] merge.rs helpers made pub(super)**
- **Found during:** Task 1 GREEN
- **Issue:** `Repo::history_read`, `ids_on_lines` and `shown` were private to `src/git/merge.rs`; patches.rs needs the same history-read settings.
- **Fix:** visibility only, no behaviour change.
- **Commit:** bedf31c

Otherwise the plan executed as written. Names are the plan's; no renames.

## Known Stubs

None. `landed` has no non-test caller until 08-10 by design (dead-code expectation on the module).

## Self-Check: PASSED

- FOUND: src/worktree/landed.rs, src/git/patches.rs
- FOUND in HEAD's ancestry: fc914ae, bedf31c, acea256, e345767
