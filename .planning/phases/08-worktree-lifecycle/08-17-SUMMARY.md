---
phase: 08-worktree-lifecycle
plan: 17
subsystem: worktree
tags: [landed-check, wsx-rm, wsx-update, gap-closure, test-only]
status: complete
requires: ["08-16"]
provides:
  - "contract::rm_removes_a_squash_landed_branch_after_a_later_upstream_edit pins rm's patch matching end to end through the binary (fails when integration patch-ids are emptied)"
  - "worktree::update_no_gsd_repo requires the 'already contains' verdict; worktree::update_fast_forwards_in_a_no_gsd_repo requires a real fast-forward (#63)"
affects: [wsx rm, wsx update]
tech-stack:
  added: []
  patterns: ["Test-only gap closure: RED by a working-tree mutation, never committed, with the old tests recorded passing under the same mutation"]
key-files:
  created: []
  modified: [tests/harness/contract.rs, tests/harness/worktree.rs]
decisions:
  - "Counterpart rm test: origin/develop never receives src/n.txt; the later upstream commit adds only src/other.txt (orchestrator decision, replacing the plan's conflicting fixture)"
  - "The behind-the-workspace fixture stages only the new file (git add -- path, git_tick commit), since Fixture::commit's add --all stages the nested phase worktree as a gitlink"
metrics:
  duration: 19m
  completed: 2026-12-10
actuals:
  tokens: 1893
  tasks: 3
  commits: 2
plan_head_before: a24faae884f82a08178b1091fbb61b591085153b
plan_head_after: 8a28491437d9cc1a7f0b1e61d59fff3ca47126a3
---

# Phase 8 Plan 17: Tests that fail when rm's patch matching or update's action is removed Summary

wsx rm's squash detection after a later upstream edit is now pinned end to end through the binary, and both no-GSD update scenarios fail when wsx update does nothing or claims up to date without acting, closing #63; no production file changed.

Working tree: /var/home/denniyahh/Github/wsx/.worktrees/phase-08, branch feature/phase-08, base commit a24faae884f82a08178b1091fbb61b591085153b.

## Commits

| Task | Commit | Subject |
|---|---|---|
| 1 | 826df20 | test(08-17): pin squash removal after a later upstream edit (Refs #63.) |
| 2 | 8a28491 | test(08-17): make the no-GSD update scenarios fail on a no-op (Fixes #63.) |
| 3 | (gate runs only) | |

## Part 1: rm's patch matching (Task 1)

| Test | Without mutation | Under M1 (integration_patch_ids yields an empty map) |
|---|---|---|
| contract::rm_removes_a_squash_landed_branch_after_a_later_upstream_edit | exit 0, outcome removed, landed squash, all removed | nextest exit 100 on rm_result's exit assertion (left Some(1), right Some(0)); wsx stderr: not_landed src/n.txt. RED_EVIDENCE_OK (target/gsd/08-17-red-63-squash.json) |
| contract::rm_refuses_a_branch_whose_change_upstream_differs_without_a_squash | exit 0 (rm exit 1, not_landed [src/n.txt], kept) | exit 0 |
| contract::rm_removes_a_squash_landed_branch_after_land_update_and_land | exit 0 | exit 0 (the gap: content step only) |
| worktree::rm_after_squash_merge::rust | exit 0 | exit 0 (the gap: content step only) |

M1 was applied in src/worktree/landed.rs and restored; `git diff --quiet HEAD -- src` exited 0 afterwards.

rm sweep: base 30 tests run, 30 passed (target/gsd/08-17-rm-base.log); after 32 run, 32 passed (target/gsd/08-17-rm-after.log), base plus 2.

Tracer gate: the task's verify commands re-run after the commit (sweep, named tests, src clean) passed before Task 2 began.

## Part 2: update's no-GSD scenarios (Task 2)

| Test | Mutation | Result |
|---|---|---|
| worktree::update_no_gsd_repo::rust, before the change | M2 (the update dispatch in src/cli/mod.rs returns success without calling run_update) | exit 0: passes (the gap) |
| worktree::update_no_gsd_repo::rust, with rust_stdout("already contains") | M2 | nextest exit 100, "the action's stdout: expected containing \"already contains\", got \"\"". RED_EVIDENCE_OK (target/gsd/08-17-red-63-update.json) |
| worktree::update_no_gsd_repo::rust | none | exit 0 |
| worktree::update_fast_forwards_in_a_no_gsd_repo::rust | none | exit 0 |
| worktree::update_fast_forwards_in_a_no_gsd_repo::rust | M3 (update::run returns Outcome::UpToDate right after the protected check) | nextest exit 100; first difference: tip of refs/heads/feature/phase-1 expected workspace/dev's ("feat: add later"), got "chore(ws): add workspace files"; then src/later.txt absent in the phase checkout, and stdout "already contains" instead of "fast-forwarded" |
| worktree::update_no_gsd_repo::rust | M3 | exit 0 |

Each mutation was restored before the next; `git diff --quiet HEAD -- src` exited 0 after each. Task 2's named tests (update_no_gsd_repo, update_fast_forwards_in_a_no_gsd_repo, land_no_gsd_repo, rm_after_squash_merge, each ::rust) passed one per command; the scenario is registered as `update_fast_forwards_in_a_no_gsd_repo: rust_only, rust_enabled;`.

## Gates (Task 3, at 8a28491)

- `scripts/check.sh all`: exit 0, 1490 tests run, 1490 passed, 41 skipped; last line "==> check.sh: all OK" (target/gsd/08-17-all.log).
- `mac-run scripts/check-in-container.sh all`: exit 0, 1490 tests run, 1490 passed, 41 skipped; last line "==> check.sh: all OK" (target/gsd/08-17-container.log).
- `git status --porcelain -- src tests docs` empty.

## TDD Gate Compliance

Test-only plan: RED is each new assertion failing under a working-tree mutation (M1, M2, M3), with RED_EVIDENCE_OK for the two evidence files; GREEN is the same assertion passing on the unmutated tree. No production code was changed, so there is no fix commit; both commits are `test(08-17)`, as the plan's per-task commit lines name them.

## Deviations from Plan

1. **[Orchestrator decision - fixture] Counterpart fixture changed.** Found in Task 1 step 2: the plan's counterpart (upstream adds src/n.txt with other content) made `wsx sync` stop on an add/add conflict on src/n.txt (exit 1 in the fixture step), so the test never reached `wsx rm` (stop rule 1). The executor stopped and reported; the orchestrator decided that origin/develop never receives src/n.txt and the later upstream commit adds only src/other.txt. Expectation unchanged: rm exit 1, not_landed exactly ["src/n.txt"], branch kept. Commit 826df20.
2. **[Rule 3 - blocking] Harness test names carry a `::rust` suffix.** `worktree::rm_after_squash_merge` and the other scenarios! names in the plan match no test (nextest exit 4); the registered names are `worktree::<name>::rust`, used for every run.
3. **[Rule 3 - blocking] Fixture commit stages one path.** `Fixture::commit` runs `git add --all`, which in `work` staged the phase worktree as a gitlink and the observer rejected it; the new fixture step stages only src/later.txt and commits with `git_tick`. Commit 8a28491.
4. **Commit type.** The plan's general rule names a `fix(08-17)` GREEN commit, while its tasks name `test(08-17)` commits; with no production change, both commits are `test(08-17)` and the second carries `Fixes #63.`.

## Self-Check: PASSED

- tests/harness/contract.rs and tests/harness/worktree.rs contain the named tests; commits 826df20 and 8a28491 are ancestors of HEAD; target/gsd/08-17-red-63-squash.json and 08-17-red-63-update.json give RED_EVIDENCE_OK.
