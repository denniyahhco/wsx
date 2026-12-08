---
phase: 08-worktree-lifecycle
plan: 01
subsystem: testing
tags: [git, gix, test-isolation, rerun_scrubbed, safe.directory, GIT_CEILING_DIRECTORIES]

requires:
  - phase: 03-git-layer
    provides: rerun_scrubbed and the GIT_DIR subject/control pair (03-10)
provides:
  - rerun_scrubbed re-executes every caller with a scratch git configuration (HOME, XDG_CONFIG_HOME, empty GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM=1, no ceiling)
  - ceiling subject/control pair and global safe.directory subject/control pair
affects: [08-02, 08-03, 08-04, 08-05, every later in-process discovery test]

actuals:
  tokens: 3377
  tasks: 2
  commits: 3
plan_head_before: f91d1c41bdaabb0874ac744221a6604860cc9d4a
plan_head_after: 476c455d4897cfa93672926d71c793cbec177580

tech-stack:
  added: []
  patterns:
    - "Discovery children print `git_dir` or `discover_error=<kind>` and exit 0, so a control asserts the refusal kind, not an exit code"

key-files:
  created: []
  modified:
    - src/git/testing.rs

key-decisions:
  - "rerun_scrubbed checks WSX_TEST_RERUN before spawning git for the local-env-vars list, so the child no longer spawns that git"
  - "The scratch HOME is a TempDir rerun-home-* under scratch_root(), dropped after the child exits"

patterns-established:
  - "Runner-environment hazard tests come in pairs: a scrubbed subject and an unscrubbed control that must show the opposite result"

requirements-completed: ["#42"]

coverage:
  - id: D1
    description: "A runner's GIT_CEILING_DIRECTORIES no longer stops discovery in a test that calls rerun_scrubbed; an unscrubbed test is still stopped"
    requirement: "#42"
    verification:
      - kind: unit
        ref: "src/git/testing.rs#git::testing::rerun_scrubbed_ignores_a_runner_ceiling"
        status: pass
      - kind: unit
        ref: "src/git/testing.rs#git::testing::a_runner_ceiling_stops_unscrubbed_discovery"
        status: pass
    human_judgment: false
  - id: D2
    description: "A runner's global safe.directory = * no longer admits a foreign-owned fixture in a scrubbed test; an unscrubbed test is admitted"
    requirement: "#42"
    verification:
      - kind: unit
        ref: "src/git/testing.rs#git::testing::rerun_scrubbed_ignores_a_runner_global_config"
        status: pass
      - kind: unit
        ref: "src/git/testing.rs#git::testing::a_runner_global_safe_directory_admits_a_foreign_repo"
        status: pass
    human_judgment: false
  - id: D3
    description: "The GIT_DIR scrub keeps working and the whole suite is green under the unconditional re-exec"
    requirement: "#42"
    verification:
      - kind: unit
        ref: "src/git/testing.rs#git::testing::rerun_scrubbed_discovers_the_fixture_under_a_runner_git_dir"
        status: pass
      - kind: unit
        ref: "src/git/testing.rs#git::testing::a_runner_git_dir_redirects_unscrubbed_discovery"
        status: pass
      - kind: other
        ref: "scripts/check.sh all (exit 0, last line ==> check.sh: all OK)"
        status: pass
    human_judgment: false

duration: 33min
completed: 2026-12-08
status: complete
---

# Phase 8 Plan 01: Unconditional rerun_scrubbed Summary

**Every test that calls rerun_scrubbed now runs in a re-executed child with a scratch HOME, an empty global git config, no system config and no ceiling, pinned by a ceiling pair and a foreign-owned safe.directory pair (#42)**

## Performance

- **Duration:** 33 min
- **Started:** 2026-12-08T20:05:16Z
- **Completed:** 2026-12-08T20:38:28Z
- **Tasks:** 2
- **Files modified:** 1
- **Working tree:** `/var/home/denniyahh/Github/wsx/.worktrees/phase-08`, branch `feature/phase-08` (recorded before the first commit)

## Accomplishments

- `rerun_scrubbed` re-executes unconditionally outside the child: it drops the local-env-vars list, `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_KEY_*`/`GIT_CONFIG_VALUE_*`, `GIT_CEILING_DIRECTORIES` and `GIT_DISCOVERY_ACROSS_FILESYSTEM`, and sets `HOME`/`XDG_CONFIG_HOME` at a `rerun-home-*` TempDir under `scratch_root()`, `GIT_CONFIG_NOSYSTEM=1` and `GIT_CONFIG_GLOBAL` at an empty file there.
- Ceiling pair: `git::testing::rerun_scrubbed_ignores_a_runner_ceiling` (subject) and `git::testing::a_runner_ceiling_stops_unscrubbed_discovery` (control, green at the RED and GREEN commits; asserts `discover_error=not_a_repo`).
- Global-config pair: `git::testing::a_runner_global_safe_directory_admits_a_foreign_repo` (control; proves assumption A3: gix honours a global `safe.directory = *`) and `git::testing::rerun_scrubbed_ignores_a_runner_global_config` (subject; asserts `discover_error=foreign_owner`).
- `DISCOVERING_SUITES` and `discovering_suites_are_the_modules_that_rerun_scrubbed` unchanged.

## TDD Evidence

**RED (Task 1):** `scripts/check.sh test -E 'test(=git::testing::rerun_scrubbed_ignores_a_runner_ceiling)'` exited 100. `gsd_run check tdd-red-evidence target/gsd/08-01-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK` (re-checked after the plan's last commit, same verdict). The failure is the discovered-git-dir `assert_eq!`: left `Err("no WSXCHILD git_dir= line ...")` with the child's stdout showing `WSXCHILD discover_error=not_a_repo`, right `Ok(<fixture>/.git)`.
Semantic assessment: the target test executed and failed on its first assertion for the planned reason. The old `rerun_scrubbed` did not re-execute (no local git variable in the child's environment), so the runner's `GIT_CEILING_DIRECTORIES` reached `Repo::discover`, which refused the fixture as `not_a_repo`. The child exited 0 and printed its marker, so there was no build, fixture or timeout fault.

**GREEN (Task 1):** after the change the subject, its control and the existing GIT_DIR pair (`rerun_scrubbed_discovers_the_fixture_under_a_runner_git_dir`, `a_runner_git_dir_redirects_unscrubbed_discovery`) each exited 0, and `scripts/check.sh all` exited 0 before the fix commit.

**Task 2 discriminating proof (instead of a RED file):** with `rerun_scrubbed` reverted to its 9be4ecc body in the working tree only, `scripts/check.sh test -E 'test(=git::testing::rerun_scrubbed_ignores_a_runner_global_config)'` exited 100 on the `discover_error` assertion (left `Err("no WSXCHILD discover_error= line ...")`, the child printed `git_dir=<fixture>/.git`; right `Ok("foreign_owner")`). After `git checkout -- src/git/testing.rs`, `git diff --quiet src/git/testing.rs` exited 0 and the same command exited 0. The control `a_runner_global_safe_directory_admits_a_foreign_repo` exited 0 before the subject was written.

**Suite wall time (RESEARCH A7), `scripts/check.sh test`, one run each, build warm:**

| Code | SECONDS | nextest summary |
|------|---------|-----------------|
| before (f91d1c4; `src/` identical to 9be4ecc) | 449 s | 447.7 s, 1340 tests |
| after (476c455) | 339 s | 338.3 s, 1344 tests |

The after run is faster although every in-process discovery test now runs a second process, so one run each does not measure the change's cost: the 110 s difference is host-load variance between the two runs.

## Task Commits

1. **Task 1 RED:** `0112c01` test(08-01): pin discovery of a scrubbed test under a runner ceiling
2. **Task 1 GREEN:** `19c4481` fix(08-01): re-execute every scrubbed test with a scratch git config (body: `Closes #42.`)
3. **Task 2:** `476c455` test(08-01): pin the global config scrub with a foreign-owned control

## Issue #42 Attribution (copied from the issue)

- **Introduced:** the in-process discovery tests across phase 03; the scrub that left these variables is `142a095` feat(03-10), 2026-10-26.
- **Who:** Claude Opus 5.5 per the commit trailer; the commit carries the operator's git identity as author. Which GSD subagent made it is not recorded: unknown.
- **Why it got through:** 03-10 was scoped to the repository-local variables a failing run had shown; the global/system config gap was found then and deferred, not fixed.

## Files Created/Modified

- `src/git/testing.rs` - unconditional `rerun_scrubbed` with `RERUN_DROPPED`/`dropped_from_rerun`; `print_discovered_git_dir` prints `discover_error=<kind>` instead of panicking; `ceiling_env`, `hostile_global_env` and the two subject/control pairs with their ignored child tests.

## Decisions Made

- The child check (`WSX_TEST_RERUN`) runs before `local_env_vars()`, so the re-executed child spawns no git for the list.
- `run_discovery_child`'s parameter became `git_dir` (worktree root = its parent) so the new pairs reuse it from the fixture.

## Deviations from Plan

**1. [Rule 3 - Blocking] Pinned gate tools linked into the worktree**
- **Found during:** baseline timing, before Task 1
- **Issue:** `scripts/check.sh test` refused: the worktree has no `.tools/bin`, and the `cargo nextest` on PATH is 0.9.152, the pin is 0.9.148.
- **Fix:** an untracked symlink `.tools -> /var/home/denniyahh/Github/wsx/.tools` (the main checkout's pinned 0.9.148), so `check.sh` uses the pinned copy. Not committed; removed after the plan.
- **Files modified:** none tracked

**2. [Order] Task 2's revert proof ran after its commit**
- **Issue:** the plan orders the proof before the commit; run after, `git diff --quiet src/git/testing.rs` is a real check that the restore left no change.
- **Fix:** none needed; same commands and results.

**Total deviations:** 2 (1 blocking tool pin, 1 ordering). **Impact:** none on the code or its evidence.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Ready for 08-02: later in-process worktree tests that start with `if testing::rerun_scrubbed() { return; }` no longer depend on the runner's git config or ceiling.

---
*Phase: 08-worktree-lifecycle*
*Completed: 2026-12-08*

## Self-Check: PASSED
