---
phase: 07-workspace-sync
plan: 04
subsystem: sync
tags: [sync, record, rewrite, symbolic-ref, tracer, tdd]
status: complete

requires: ["07-01", "07-03"]
provides:
  - "The record write: refs/wsx/synced/<workspace branch> set to the judged tip by update-ref with the old value read, after a merge or an up-to-date run, unless it already holds the tip (D-01, D-10)"
  - "sync::Refusal::IntegrationRewritten { recorded, tip }, kind integration_rewritten, with its prose and git update-ref fix (D-03, SC5)"
  - "git::Error::SymbolicRef (kind symbolic_ref) and git::Error::RecordBlocked (kind record_blocked), both refused (exit 5)"
  - "Repo::symbolic_target (git symbolic-ref -q) and Repo::probe_ref_update (update-ref --stdin, prepare then abort)"
  - "Fixture::rewrite_remote; harness RECORD_REF, record_at, C_FILE, recorded_sync, rewritten_after_sync, advanced_after_sync"
  - "sync::tests helpers workspace_repo and open"
affects: [07-05, 07-08, 07-09, 07-11, 07-12]

actuals:
  tokens: 14254
  tasks: 3
  commits: 6
plan_head_before: cd33171eb0368c0c673ce85685e0f408ad26f57c
plan_head_after: a47c2088ef80c762e9b1f4cf45d90d115e73f565

tech-stack:
  added: []
  patterns:
    - "A ref sync will write is probed first by git itself (update-ref --stdin: start, update/create, prepare, abort), so a write that would fail is refused before anything moves"
    - "RED commits that need a new variant or method to compile carry it with #[cfg_attr(not(test), expect(dead_code, ...))]; the GREEN commit removes the attribute"

key-files:
  created: []
  modified:
    - src/sync/mod.rs
    - src/sync/report.rs
    - src/git/merge.rs
    - src/git/mod.rs
    - src/exit.rs
    - docs/exit-codes.md
    - tests/harness/sync.rs
    - tests/harness/fixture.rs
    - tests/harness/contract.rs

key-decisions:
  - "The rewrite refusal's report keeps the holder worktree and has local None: it returns before the local fast-forward"
  - "probe_record turns only a GitFailed probe into RecordBlocked, and only when a listed record lies inside or around the record name; any other probe error propagates unchanged"
  - "The D-02 first-sync line follows the fast-forward line in the diagnostics"
  - "integration_rewritten_refused's oracle side records the observed outcome, local develop fast-forwarded, not the planned unchanged develop"

requirements-completed: []

coverage:
    human_judgment: false

duration: 30min
completed: 2026-12-06
---

# Phase 7 Plan 04: sync record and rewrite refusal Summary

`wsx sync` now records the integration commit it merged in `refs/wsx/synced/<workspace branch>`. It refuses with exit 1 when the integration branch has been force-pushed so its tip no longer descends from that record. It also refuses with exit 5, before anything but the tracking ref moves, when the record or the local integration branch is a symbolic ref, or when a kept record of a deleted branch blocks the record's name.

## Tasks

1. **Task 1 (tracer): sync writes the record.** RED `f67c44a`, GREEN `612d4aa`. The tracer gate re-ran the verify loop end to end after GREEN, and it passed.
2. **Task 2: a rewritten integration branch is refused, an ordinary advance merges.** RED `f611290`, GREEN `5ec440a`
3. **Task 3: a ref sync cannot write through refuses before anything moves.** RED `312c2c9`, GREEN `a47c208`

## TDD Gate Compliance

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::self_test::rust)'` exited 100, and `target/gsd/07-04-red-evidence.json` printed `RED_EVIDENCE_OK`. Semantic assessment: the target ran and failed on its only difference, the set of refs. Expected listed `refs/wsx/synced/workspace/dev` and got did not. The sync itself merged and exited 0, so the failure is the planned one (no record written), not a build or fixture fault.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=sync::integration_rewritten_refused::rust)'` exited 100, and `target/gsd/07-04-red-evidence-2.json` printed `RED_EVIDENCE_OK`. Semantic assessment: exit code expected 1, got 0. wsx fast-forwarded develop, merged the rewritten tip and moved the record. Both fixture steps succeeded.
- **Task 3 RED:** `scripts/check.sh test -E 'test(=sync::tests::symbolic_local_integration_branch_is_refused)'` exited 100, and `target/gsd/07-04-red-evidence-3.json` printed `RED_EVIDENCE_OK`. Semantic assessment: `sync::run` returned `Ok(Merged)` where `Err(symbolic_ref)` was expected. The fixture's own check passed first (`git symbolic-ref -q refs/heads/develop` printed `refs/heads/keep`). In the same RED run, the symbolic, dangling and kept-record cases failed with `git_failed` from the post-merge record write. That is the late failure Task 3 moves ahead of the merge.
- Every RED commit was gated on `scripts/check.sh fmt` and `clippy`. After each GREEN commit, `scripts/check.sh all` exited 0 and the log ended `==> check.sh: all OK`: `target/gsd/07-04-t1-all.log`, `07-04-all.log` and `07-04-all-3.log`.

## Verification

- All three verify loops passed every listed test, each run singly with `--no-tests=fail`: 13 tests for Task 1, 7 for Task 2 and 13 for Task 3.
- Recorded oracle outcome for `integration_rewritten_refused`, observed by running the oracle side once: exit 0. `refs/remotes/origin/develop` moved to the rewritten `feat: add c` (parent `chore: initial commit`). Local `develop` was **fast-forwarded** to that same rewritten commit. `workspace/dev` got a merge `chore: sync develop into workspace/dev` with parents the fixture's sync merge and the rewritten `feat: add c`, and its tree is the seed files plus `src/b.txt`, `src/c.txt` and the workspace files. `RECORD_REF` and the other refs were unchanged. The oracle's fetch printed `+ … develop -> origin/develop (forced update)`.
- The Rust side of the same case exits 1. Only `refs/remotes/origin/develop` moved. Local `develop`, `workspace/dev` and the record are unchanged, and stderr contains `wsx sync: origin/develop was rewritten: its tip `. The Clean control (an ordinary advance after a recorded sync) merges on both sides, and on the Rust side it moves the record to `origin/develop`.
- Acceptance greps: `assert_eq!(cases.len(), 27` 1; `` `symbolic_ref` `` 1; `` `record_blocked` `` 1; `pub fn rewrite_remote` 1. Two greps did not print the expected 1, as Deviation 3 explains.

### Contract cases added to sync_cases

| Case | Exit | Check |
|------|------|-------|
| merged (changed) | 0 | also previous_record null |
| recorded_merge | 0 | outcome merged, previous_record a 40-hex id (advanced_after_sync) |
| rewritten | 1 | no error key; refusal.kind integration_rewritten; refusal.fix starts `git update-ref refs/wsx/synced/workspace/dev ` (rewritten_after_sync) |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Plan fact] The oracle fast-forwards local develop in integration_rewritten_refused**
- **Found during:** Task 2 RED
- **Issue:** the plan said the oracle's `develop:develop` refspec has no `+`, so git would refuse the non-fast-forward and local develop would stay. In this fixture, local `develop` never took `feat: add b`: `recorded_sync` only fetched in `work`. So it is still at `chore: initial commit`, and the rewritten tip descends from it, which makes the oracle's update a plain fast-forward.
- **Fix:** the Recorded oracle outcome uses what the oracle was observed to do (develop fast-forwarded), with a comment giving the reason. The Rust expectation is unchanged: develop stays.
- **Files modified:** tests/harness/sync.rs
- **Commit:** f611290

**2. [Rule 3 - Blocking] RED commits carry the new variant and methods so the tests compile**
- **Found during:** Tasks 2 and 3 RED
- **Issue:** the report tests name `Refusal::IntegrationRewritten`, and the Task 3 tests name `SymbolicRef`, `RecordBlocked`, `symbolic_target` and `probe_ref_update`. Without them the RED commits do not build. Unused in the binary, they fail clippy `-D dead_code`.
- **Fix:** in RED, the variant (with empty prose) and the two stubs (`Ok(None)` and `Ok(())`) carry `#[cfg_attr(not(test), expect(dead_code, ...))]`. Task 3's error variants also got their Display, exit rows and docs rows in RED, as the plan says. GREEN removed every such attribute, and the plan diff has no `expect(dead_code` left.
- **Commits:** f611290, 312c2c9 (added), 5ec440a, a47c208 (removed)

**3. [Plan criterion] Two acceptance greps count more than the implementation**
- `rg -c '"symbolic-ref"' src/git/merge.rs` prints 3, not 1. The baseline at HEAD was already 1, not the plan's 0, from `update_ref_never_moves_the_target_of_a_symbolic_ref`. The new `symbolic_target_sees_a_dangling_symbolic_ref` fixture adds 1 more, and the implementation's argv adds 1.
- `rg -c 'fn probe_ref_update' src/git/merge.rs` prints 2, not 1, because it also matches the plan's own test name `probe_ref_update_refuses_a_name_inside_or_around_a_ref`.
- Each criterion's intent holds: one `symbolic_target` built on `symbolic-ref`, and one `probe_ref_update` method.

RED evidence is under `target/gsd/` (gitignored), where the plan and 07-01 to 07-03 put it.

## Known Stubs

None. The scan of the plan diff for TODO, FIXME, placeholder, unimplemented and `expect(dead_code` found nothing.

## Self-Check: PASSED
