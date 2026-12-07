---
phase: 07-workspace-sync
plan: 13
subsystem: sync
tags: [rust, git, merge-abort, cargo-mutants, nextest, gap-closure]

requires:
  - phase: 07-06
    provides: abort_and_verify and git::Error::MergeNotAborted with its Display
  - phase: 07-10
    provides: the saved mutation pass, its checks and its equivalent-mutant allowlist under target/gsd
provides:
  - abort_and_verify reporting a failed git merge --abort as MergeNotAborted naming the worktree
  - sync::tests::failed_abort_elsewhere_is_merge_not_aborted (held index.lock), with own_conflict_elsewhere_is_aborted as its control
  - a fresh mutation pass and container gate measured at the fixed source head 374103d
  - the green validation map row for the failed-abort behaviour
affects: [07-VERIFICATION re-verification, 07-REVIEW-DISPOSITION WR-02, phase 8 worktree commands that abort in another worktree]

actuals:
  tokens: 1556
  tasks: 3
  commits: 3
plan_head_before: 5920a025c41558f381b5a245d84e065df739f9ee
plan_head_after: ecc6403657e7cc0d77e1a26f4e0276dc1471f030

tech-stack:
  added: []
  patterns:
    - "A child whose failure leaves another worktree in an unknown state is mapped at the call site to the error kind that names that worktree, before any follow-up check runs"

key-files:
  created: []
  modified:
    - src/sync/mod.rs
    - .planning/phases/07-workspace-sync/07-VALIDATION.md

key-decisions:
  - "07-13: abort_and_verify maps every error of Repo::merge_abort (non-zero exit, signal, the 10 s limit, a child that cannot start) to MergeNotAborted with problem 'git merge --abort failed: <error>'; wsx retries nothing and removes no lock"
  - "07-13: the mutation pass was re-measured at 374103d with 07-10's selection: 299 listed, 261 caught, 1 missed (the allowlisted merge.rs:494:21), 37 unviable, 0 timeout"

patterns-established:
  - "A gap-closure plan that changes a mutated file re-runs the saved pass under its own output names, so the earlier plan's result stays as it was"

requirements-completed: [WSYNC-01]

coverage:
  - id: D1
    description: "A git merge --abort that git refuses in another worktree is reported as merge_not_aborted naming that worktree, with git's state and the foreign index.lock left as found; a successful abort is still reported as an aborted conflict"
    requirement: "WSYNC-01"
    verification:
      - kind: unit
        ref: "src/sync/mod.rs#sync::tests::failed_abort_elsewhere_is_merge_not_aborted"
        status: pass
      - kind: unit
        ref: "src/sync/mod.rs#sync::tests::own_conflict_elsewhere_is_aborted"
        status: pass
      - kind: unit
        ref: "src/sync/mod.rs#sync::tests::abort_that_leaves_another_tip_is_merge_not_aborted"
        status: pass
    human_judgment: false
  - id: D2
    description: "The pinned-container gate passes with the new test and its control, and the dependency gate passes"
    requirement: "WSYNC-01"
    verification:
      - kind: other
        ref: "scripts/check-in-container.sh all (target/gsd/07-13-container.log)"
        status: pass
      - kind: other
        ref: "scripts/check.sh deps (target/gsd/07-13-deps.log)"
        status: pass
    human_judgment: false
  - id: D3
    description: "07-10's mutation truth holds at the fixed head: no survivor outside the allowlist, the eight required mutants and all five abort_and_verify mutants caught"
    requirement: "WSYNC-01"
    verification:
      - kind: other
        ref: "O=target/gsd/07-13-mutants/mutants.out H=target/gsd/07-13-pass-head.txt bash target/gsd/07-10-checks.sh"
        status: pass
    human_judgment: false
  - id: D4
    description: "07-VALIDATION.md's row for the failed-abort behaviour names a runnable two-command test line and is green"
    requirement: "WSYNC-01"
    verification:
      - kind: other
        ref: "rg count of '| ✅ | ✅ green |' rows in 07-VALIDATION.md is 19, one of them naming the new test"
        status: pass
    human_judgment: false

duration: 111min
completed: 2026-12-07
status: complete
---

# Phase 07 Plan 13: Failed abort reported as merge_not_aborted Summary

**abort_and_verify now reports a `git merge --abort` that git refuses in another worktree as `merge_not_aborted` naming that worktree and `git -C <worktree> status`, pinned by a held-index.lock test with its abort-succeeds control, with the container gate and 07-10's mutation pass re-measured at the fixed head.**

## Performance

- **Duration:** 111 min (97 of them the mutation pass)
- **Started:** 2026-12-07T04:57:42Z
- **Completed:** 2026-12-07T06:49:00Z
- **Tasks:** 3
- **Files modified:** 2

## Accomplishments

- A sync run from another worktree whose abort git refuses now fails with kind `merge_not_aborted` (class git_failed, exit 6) instead of a plain `git_failed` that names no worktree. The message shows git's own failure whole: `wsx ran git merge --abort in <worktree>, but git merge --abort failed: git merge --abort exited 128: fatal: Unable to create '<git dir>/index.lock': File exists. ..., so that worktree may still be mid-merge; check it:` followed by `git -C <worktree> status`.
- After the failed abort wsx changes nothing there: the test asserts MERGE_HEAD still names the merged tip, a merge is still in progress and the lock file another process holds is still present.
- The abort that succeeds is unchanged: `own_conflict_elsewhere_is_aborted` (same fixture and call, no lock) still gives `Refused(MergeConflict { aborted: true })` with no operation pending.
- The fix holds on the pinned image's git as well as the host's, and no mutant of sync's decisions or of abort_and_verify survives at the fixed head.

## RED, GREEN

- **RED** (`ca5f37a`): `sync::tests::failed_abort_elsewhere_is_merge_not_aborted` added after `abort_that_leaves_another_tip_is_merge_not_aborted`. `scripts/check.sh test -E 'test(=sync::tests::failed_abort_elsewhere_is_merge_not_aborted)'` exited 100 on the kind assertion (src/sync/mod.rs:1706 at that commit): `left: "git_failed"`, `right: "merge_not_aborted"`, with the assertion message `git merge --abort exited 128: fatal: Unable to create '.../work/.git/index.lock': File exists.` The fixture steps before it passed, including git's own `merge --abort` stopping under the lock with MERGE_HEAD still at `side`. `gsd_run check tdd-red-evidence target/gsd/07-13-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK` (reason `target_test_failed`, JUnit report from that run). Semantic assessment: the target ran and failed on the planned assertion for the planned reason; no build, fixture or timeout fault.
- **GREEN** (`374103d`): `repo.merge_abort(git, worktree)` in abort_and_verify is mapped with `.map_err(|err| git::Error::MergeNotAborted { worktree: worktree.to_path_buf(), problem: format!("git merge --abort failed: {err}") })?`, and the doc comment's last sentence now reads "A failed abort or a failed check is `Error::MergeNotAborted` naming it, never a claim that the merge was aborted." Nothing else changed.
- **REFACTOR:** none needed.
- Gate sequence: `test(07-13)` then `fix(07-13)`, the fix descending from the test.

## Defect attribution (recorded before the fix, from the plan)

- Introduced by commit 2254f30, "feat(07-06): abort a conflicting sync merge made in another worktree" (2026-12-06), written by the 07-06 executor (trailer: Claude Opus 5.5).
- Why it got through: 07-06-PLAN.md's contract for abort_and_verify (its context, lines 134-137) and threat T-07-16 give a rule only for a failed check after the abort, none for the abort child's own failure; the plan's one MergeNotAborted test feeds a wrong previous tip, so its abort succeeds; 07-10's mutation pass cannot see an error path no test reaches.
- Unknown: whether any plan-review lane considered the abort's own failure (07-06's ledger records no such concern).
- Found by code reading (07-REVIEW.md WR-02); Task 1's RED run is its first reproduction.

## Task 1 verification

- The ten named tests of the second verify block each exited 0 as one command (`target/gsd/07-13-green-tests.log`, ten `1 test run: 1 passed` summaries).
- `fn failed_abort_elsewhere_is_merge_not_aborted` is defined once and `merge --abort failed: {err}"` appears once in src/sync/mod.rs; `git diff --quiet 70fcfbc HEAD -- . ':(exclude).planning' ':(exclude)src/sync/mod.rs'` exits 0.
- src/sync/mod.rs differs from 70fcfbc in three hunks only (the doc sentence, the mapping, the new test), so `own_conflict_elsewhere_is_aborted` passes with its source unchanged.
- `scripts/check.sh all` exited 0 before the fix commit (`target/gsd/07-13-all.log`, last line `==> check.sh: all OK`) and again at the final head ecc6403 (`target/gsd/07-13-all-final.log`: 1256 tests run, 1256 passed, 42 skipped).
- Tracer gate: interactive run, `end-of-phase`, automated-only verify; the verify passed, so execution went on to Task 2 with no checkpoint.

## Task 2: container gate and mutation pass

- **Freshness control:** with the two source commits in place, `bash target/gsd/07-10-checks.sh` against 07-10's result exited 1 printing `a tracked file outside .planning changed since the pass began` (it exited 0 at planning).
- **Container:** `scripts/check-in-container.sh all` exited 0; `target/gsd/07-13-container.log` holds `check.sh: all OK`, `PASS ... sync::tests::failed_abort_elsewhere_is_merge_not_aborted` and `PASS ... sync::tests::own_conflict_elsewhere_is_aborted` (1256 passed, 42 skipped). `scripts/check.sh deps` exited 0 (advisories, bans, licenses, sources ok).
- **Pass:** head `374103d6f74435091f9abf607bbc5aabb182b530`, run from `target/gsd/07-13-pass.sh` (07-10's script with the 07-13 output names; two `07-10-` names left, the files and --re inputs), without `--iterate`, 05:07:20Z to 06:44:31Z, `pass rc=0`.
- **Counts:** listed 299 (07-10 listed 299); caught 261, missed 1, unviable 37, timeout 0, sum 299. The only survivor is `src/git/merge.rs:494:21: replace > with >= in collides`, already in `target/gsd/07-10-equivalent-mutants.txt` with its reason; that file has one line, with a tab and a reason, naming none of Report::refuses, is_ancestor, tracked_changes, pending_operation, is_own_worktree or abort_and_verify.
- **Saved checks against the fresh pass:** `O=target/gsd/07-13-mutants/mutants.out H=target/gsd/07-13-pass-head.txt bash target/gsd/07-10-checks.sh` exited 0 after the pass and again at ecc6403, the head that holds the validation edit.
- **Required mutants:** all eight of 07-10's are in caught.txt, and so is every abort_and_verify mutant listed (5, at 07-10's head and at this one):
  - `src/sync/mod.rs:860:5: replace abort_and_verify -> Result<(), git::Error> with Ok(())`
  - `src/sync/mod.rs:867:15: delete ! in abort_and_verify`
  - `src/sync/mod.rs:871:25: replace match guard &at == previous_tip with false in abort_and_verify`
  - `src/sync/mod.rs:871:25: replace match guard &at == previous_tip with true in abort_and_verify`
  - `src/sync/mod.rs:871:29: replace == with != in abort_and_verify`
- **Cleanup:** the pass's session leader (pid 4175349) is not running and `target/gsd/07-13-mutants-tmp` does not exist. No survivor needed a test, so Task 2 made no commit.

## Task 3: validation map row

Before:

`| WSYNC-01 / SC3 (07-06 abort proof) | ... | unit | none: needs a `sync::tests` case (held `index.lock` after the conflict); implementation maps it to `git_failed` today (src/sync/mod.rs:859, 07-VERIFICATION gap, review WR-02) | ❌ | ❌ red (missing test + impl defect) |`

After:

`| WSYNC-01 / SC3 (07-06 abort proof) | ... | unit | `scripts/check.sh test -E 'test(=sync::tests::failed_abort_elsewhere_is_merge_not_aborted)' && scripts/check.sh test -E 'test(=sync::tests::own_conflict_elsewhere_is_aborted)'` | ✅ | ✅ green |`

The first three cells are unchanged (elided above). Both commands exited 0 before the commit; the map now holds 19 rows ending `| ✅ | ✅ green |`. The commit touches that one line only.

## Task Commits

1. **Task 1 (RED): the failing test** - `ca5f37a` (test)
2. **Task 1 (GREEN): the mapping** - `374103d` (fix)
3. **Task 2: container gate and mutation pass** - no commit (no source change; evidence under target/gsd)
4. **Task 3: validation map row** - `ecc6403` (docs)

## Files Created/Modified

- `src/sync/mod.rs` - the error mapping in abort_and_verify, its doc sentence, and the new test
- `.planning/phases/07-workspace-sync/07-VALIDATION.md` - the last map row
- Evidence (untracked, gitignored under target/gsd): 07-13-red-evidence.json, 07-13-red-out.log, 07-13-green-tests.log, 07-13-all.log, 07-13-all-final.log, 07-13-container.log, 07-13-deps.log, 07-13-listed-at-07-10.txt, 07-13-pass.sh, 07-13-pass.log, 07-13-pass.rc, 07-13-pass.pid, 07-13-pass-head.txt, 07-13-mutants/mutants.out/

## Decisions Made

- Every error of `Repo::merge_abort` takes the mapping, not only a non-zero exit, as the plan directs: in each case the worktree may still be mid-merge.
- The heavy runs stayed on this host: the saved checks read the pass result and the pass head from this worktree, and the offload wrapper copies a checkout without its object store, which a linked worktree cannot run git in.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The pass's start command recorded a pid that had already exited**
- **Found during:** Task 2 (step 5)
- **Issue:** `setsid ... & echo $! > target/gsd/07-13-pass.pid` recorded 4175347, the process setsid forked from; it was gone within seconds while the pass ran on as session 4175349. The fifth verify block's "pid not running" clause would have passed with the pass still alive.
- **Fix:** replaced the pid file's content with the session leader's pid (4175349), identified by its exact command line and start time. The fifth block then ran against a pid that had been alive for the whole pass.
- **Files modified:** target/gsd/07-13-pass.pid (untracked evidence)
- **Commit:** none

### Notes

- The RED evidence record is at `target/gsd/07-13-red-evidence.json`, as the plan and its verify command direct and as 07-12 did; the TDD reference names `.gsd/tdd-evidence/07-13/`. Both paths are gitignored, so the tree stays clean either way.
- The commit-message hook printed a note on `374103d`: the fix names no issue. The attribution is recorded in 07-13-PLAN.md and in this summary; no GitHub issue exists for WR-02.

**Total deviations:** 1 auto-fixed (Rule 1). **Impact on plan:** none on what the pass selects or proves.

## Issues Encountered

None beyond the deviation.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The one gap 07-VERIFICATION.md records is closed in code, test, mutation evidence and the validation map; re-verification can run against ecc6403 (or any later head that changes nothing outside .planning, which the saved checks will confirm).
- WR-01, WR-03, WR-04 and IN-01..IN-05 are untouched and stay open in 07-REVIEW-DISPOSITION.md.
- Carried assumption: when the abort exits 0 and one of the three reads that prove it fails, that read's own error kind is returned, as 07-06 built it.

## Self-Check: PASSED

- FOUND: src/sync/mod.rs, .planning/phases/07-workspace-sync/07-VALIDATION.md
- FOUND: target/gsd/07-13-red-evidence.json, 07-13-all.log, 07-13-all-final.log, 07-13-container.log, 07-13-deps.log, 07-13-listed-at-07-10.txt, 07-13-pass.sh, 07-13-pass.log, 07-13-pass.rc, 07-13-pass.pid, 07-13-pass-head.txt, 07-13-mutants/mutants.out/outcomes.json
- FOUND: commits ca5f37a, 374103d, ecc6403 on HEAD
- `gsd_run check evaluation-scope --plan "07-13" --commits-only` resolves the three commits

---
*Phase: 07-workspace-sync*
*Completed: 2026-12-07*
