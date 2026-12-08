# Memory Recall (MemPalace)

_Wing: wsx · Mode: augment · Transport: mcp · Nonsense-query control distance 0.87; hits kept at distance ≤ 0.42 (squash/patch-id search returned only off-topic hits at 0.57, dropped)._

## Prior decisions
- Sync's dirty rule: tracked changes only; a worktree mid merge/rebase/cherry-pick/revert refuses as `dirty_worktree` naming `git <op> --continue` / `--abort`; ignored files never count — drawer_wsx_planning_524d103a29baf54422cb65a3, _c85e4271de710e9972b86516 (07-05-PLAN, 0.39–0.40)
- Where a branch is checked out is read through one `git worktree list -z` child, never `.git/worktrees` and never `Repo::siblings` (fails on any unrelated stale worktree) — drawer_wsx_planning_9734664aad313d62a5e30b63 (07-02-PLAN, 0.36)
- Conflict handling: `MergeConflict { paths, aborted }`; a conflict is left in place only in the worktree the user runs from, aborted elsewhere, and a failed abort check is `MergeNotAborted` — drawer_wsx_planning_0da033da2d11c9270806afa9, _63736ab3b234e2410ba486d7 (07-06-PLAN, 0.33–0.37)
- Phase 8 decisions D-04 (record ref), D-07, D-09, D-12, D-14/D-15 and the #42–#44 scope are mirrored as KG facts, valid_from 2026-12-08 — 08-CONTEXT drawer_wsx_decisions_aab39334aeea97c37c462d24

## Patterns
- In-process tests start with `rerun_scrubbed`; a global-config section needs a child through `testing::reexec` asserting a `WSXCHILD` marker — drawer_wsx_planning_6c8d30ea0031f60f1e0e14f7 (04-06-PLAN, 0.41); relevant to #42 (D-01)
- The ceiling check is skipped when GIT_DIR is set and for a bare repository; reftable / worktree-config / `GIT_CONFIG_COUNT` variants all needed explicit coverage — drawer_wsx_milestones_c32e35a7c05a784926523b69, _baf0919f5b9ad3eb9bf990cc (03-10-SUMMARY, 0.38–0.40)

## Surprises / gotchas
- A sync whose record write fails exits 6 `record_not_written` and must say whether its merge stands — the same exit-6 class D-25 says `new` must stop on — drawer_wsx_milestones_cbc6e50334bc9aac171dcf2a (07.1-05-SUMMARY, 0.33)
