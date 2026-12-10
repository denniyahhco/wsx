---
phase: 08-worktree-lifecycle
plan: 10
subsystem: worktree
tags: [rm, landed, worktree, schema, tdd]
status: complete
requires: ["08-09"]
provides:
  - "wsx rm [--force] <branch> (CommandId::Rm): removes a recorded, merged, landed branch with its worktree and record"
  - "worktree::rm::run, Report, Outcome::{Removed, Refused}, Refusal::{Unrecorded, NotMerged, NotLanded}"
  - "Repo::delete_ref (src/git/merge.rs); Repo::worktree_remove, Repo::ignored_entries (src/git/worktrees.rs)"
  - "docs/json/rm.v1.schema.json pinned in SCHEMA_PINS (length 7)"
affects: ["08-11"]
tech-stack:
  added: []
  patterns:
    - "compare-and-swap ref deletes: git update-ref --no-deref -d <ref> <old id>, never git branch -d/-D"
    - "rm reads only local refs; the landed judgement is landed::check(model, branch tip, record target)"
key-files:
  created:
    - src/worktree/rm.rs
    - docs/json/rm.v1.schema.json
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/worktree/mod.rs
    - src/worktree/report.rs
    - src/git/merge.rs
    - src/git/worktrees.rs
    - docs/json/README.md
    - tests/harness/contract.rs
    - tests/harness/worktree.rs
decisions:
  - "wsx rm's not_landed fix is the command wsx sync, printed on its own line; not_merged's fix is wsx land <branch> through shell_word with a prose fallback"
  - "rm.v1 schema: removed allows a null record and a null landed (08-11's --force on an unrecorded or unlanded branch); record_removed has null worktree, branch_tip, landed and ignored_removed"
  - "Until 08-11 adds no_such_branch, a missing branch is the error of git show-ref --verify <ref> (exit 6)"
metrics:
  duration: "about 15 min"
  completed: 2026-12-08
estimate:
  tokens: 45000
  tasks: 2
actuals:
  tokens: 14017
  tasks: 2
  commits: 3
plan_head_before: ecbce7526bd4732457a2d52963dc8b6e58fc0b8f
plan_head_after: d0f9b403d5d78f60f12d0d0d0bd8b138ff34399c
---

# Phase 8 Plan 10: wsx rm core Summary

wsx rm removes a branch wsx made once it is merged into the workspace branch and its own non-personal changes are on the local integration ref (08-09's landed check, no fetch), deleting the worktree with `git worktree remove` and the branch and record with compare-and-swap `update-ref -d`; it refuses unrecorded, unmerged and unlanded branches.

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08` on `feature/phase-08` (recorded before the first commit).

## Tasks

| Task | Name | Commits |
|------|------|---------|
| 1 | wsx rm removes a landed, recorded branch with its worktree and record (tracer, TDD) | 997310f (RED), 86a87d1 (GREEN) |
| 2 | wsx rm judges the branch's own changes end to end and never fetches | d0f9b40 |

## TDD Gate Compliance

- RED: `contract::rm_removes_a_landed_branch_its_worktree_and_its_record` exited 100 on its exit-code assertion (wsx exited 2, `unknown command rm`); `gsd_run check tdd-red-evidence target/gsd/08-10-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. The other four Task 1 subjects also failed at RED on exit 2 (expected 1 or 0) after their fixtures ran to completion.
- GREEN: the eight Task 1 gate tests each passed with their own command; `scripts/check.sh all` exited 0 after the GREEN commit.
- Tracer gate (auto mode): Task 1's verify re-run end to end and passed before Task 2.

## Mutation records (Task 2)

Each mutation in the working tree only, restored with `git checkout -- <file>`, `git diff --quiet <file>` exit 0 afterwards.

| Mutation | Test | Mutated | Restored |
|----------|------|---------|----------|
| a. `landed::check`'s absorbed set made empty (src/worktree/landed.rs) | contract::rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature | exit 100: rm exited 1, not_landed listing `src/y.txt` | exit 0 |
| b. rm fetches the integration branch (sync's `fetch_branch`) and re-resolves the model before the checks (src/worktree/rm.rs) | contract::rm_refuses_a_branch_whose_change_has_not_landed | exit 100: rm exited 0 (removed) instead of 1 | exit 0 |

## Verification

- `scripts/check.sh all` exit 0, last log line `==> check.sh: all OK` (target/gsd/08-10-all.log).
- `rg -n -F 'branch", "-D' src/worktree`, `rg -n -F 'branch", "-d' src/worktree` and `rg -n -F 'first caller: wsx rm' src/worktree/mod.rs` each exit 1 with no output.
- Unit test `git::merge::tests::delete_ref_leaves_a_ref_that_moved_since_it_was_read` pins T-08-21 (a moved ref is left alone and the refusal is git's).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The IF-02 registry needed an rm run without agent files**
- **Found during:** Task 1 GREEN (full suite)
- **Issue:** `registry::every_command_runs_in_a_repo_without_agent_files` and its three controls failed once `rm` joined `COMMANDS`: no enabled Rust scenario ran `rm` in a no-GSD repository.
- **Fix:** added `worktree::rm_no_gsd_repo` (rust_only, enabled), mirroring `land_no_gsd_repo`: a hand-made unrecorded branch from `origin/develop`, rm refuses it, exit 1, nothing changes, in the no-GSD layout and the devflow counterpart.
- **Files modified:** tests/harness/worktree.rs
- **Commit:** 86a87d1

**2. [Rule 2 - Missing critical] Unit test for delete_ref's compare-and-swap**
- **Found during:** Task 1 GREEN
- **Fix:** `delete_ref_leaves_a_ref_that_moved_since_it_was_read`, the threat-register mitigation for T-08-21.
- **Commit:** 86a87d1

**3. docs/json/README.md** gained the `rm` row in its command-to-schema table (the file lists every schema). Commit 86a87d1.

## Known Stubs

- src/worktree/report.rs `rm_json`: `discarded` is always `{paths: [], commits: []}` and `--force` is reported but not acted on; plan 08-11 adds the override and the discard lists (by design of this plan).
- src/worktree/rm.rs `required_ref`: a missing branch is git's `show-ref --verify` error (exit 6) until 08-11 adds the `no_such_branch` refusal and `record_removed`.

## Self-Check: PASSED

- FOUND: src/worktree/rm.rs, docs/json/rm.v1.schema.json
- FOUND commits: 997310f, 86a87d1, d0f9b40
