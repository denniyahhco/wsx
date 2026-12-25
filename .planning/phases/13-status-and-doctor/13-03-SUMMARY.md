---
phase: 13-status-and-doctor
plan: "03"
subsystem: api
tags: [git-config, hooks, doctor, tdd]
requires:
  - phase: 11-commit-guard-and-hook-installation
    provides: the installer's reader and rule for the four hook.wsx-* records
provides:
  - Git::classify_hooks, the hook registration state read without the config lock
  - RegistrationState as a public type (Absent, Exact, Conflict)
affects: [13-13, doctor]
actuals:
  tokens: 2528
  tasks: 2
  commits: 2
commits: 2
plan_head_before: 89c9e86105f87cffa19dd4c5e5bca23fb3f59f55
plan_head_after: eb4050a8c9e3c933fcce3b29972a30006f07b9c1
tech-stack:
  added: []
  patterns: [A read-only diagnosis that calls the writer's own reader and rule]
key-files:
  created: []
  modified:
    - src/git/config.rs
key-decisions:
  - "[auto] No property test for classify_hooks: it adds no rule of its own, and a table of the seven planned states compares it with the installer."
requirements-completed: [STAT-02]
coverage:
  - id: D1
    description: The read answers absent, exact or conflict for each planned state, and an install then does what the answer says, over the same records
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/git/config.rs#hooks_classify_as_the_installer_judges"
        status: pass
    human_judgment: false
  - id: D2
    description: The read answers while config.lock is held and leaves the config bytes, the lock bytes and the directory listing unchanged
    requirement: STAT-02
    verification:
      - kind: unit
        ref: "src/git/config.rs#hooks_classify_without_locking"
        status: pass
    human_judgment: false
  - id: D3
    description: The installer judges every key and origin as before
    requirement: STAT-02
    verification:
      - kind: integration
        ref: "tests/harness/install_hooks.rs#registration_respects_exact_keys_and_origins"
        status: pass
    human_judgment: false
duration: 9min
completed: 2026-12-24
status: complete
---

# Phase 13 Plan 03: Lock-free hook registration read Summary

**`Git::classify_hooks` says whether wsx's hooks are absent, exact or in conflict, using the installer's own reader and rule, without the config lock and without writing.**

STAT-02 is listed because the plan carries it. It is not complete: later Phase 13 plans carry it too, and REQUIREMENTS.md is unchanged.

## Performance

- **Duration:** 9 min, about half of it one full gate run
- **Started:** 2026-12-25T02:57Z
- **Completed:** 2026-12-25T03:06Z
- **Tasks:** 2
- **Files modified:** 1

## Accomplishments

- `classify_hooks` calls `common_dir`, `reserved_hook_records` and `classify_registration`, the calls `register_hooks` makes under its lock. It calls neither `OwnedLock::acquire` nor `lock_target`.
- A conflict carries each record's key, scope, origin and reason. `HookRecord` has no field for the value.
- `register_hooks` and the classification rule are unchanged.

## Task Commits

1. **Task 1: RED, the lock-free read agrees with the installer** - `6026a1f` (test)
2. **Task 2: GREEN, classify through the installer's own reader and rule** - `eb4050a` (feat)

No refactor commit was needed.

## TDD evidence

Each test ran alone and exited 100 with one failed test. Each record's verdict is `RED_EVIDENCE_OK`.

| Record | Why it failed |
|---|---|
| `.gsd/tdd-evidence/13-03/red-hooks_classify_as_the_installer_judges.json` | The exact state: the stub's `Absent` against `Exact`. The absent state matched first. |
| `.gsd/tdd-evidence/13-03/red-hooks_classify_without_locking.json` | The exact state with the lock held: `Absent` against `Exact`. The byte and listing assertions did not run. |

After GREEN, the code was broken in each of these ways, both tests run, and the file restored:

| Mutation | Result |
|---|---|
| Take the lock before the read | `hooks_classify_without_locking` fails: the read is refused |
| Leave a file beside the config | same test fails on the directory listing |
| Append a newline to the config | same test fails on the config bytes |
| Read any record as exact | both fail, the first on the three-record state |
| Drop records from other origins | `hooks_classify_as_the_installer_judges` fails on the global state |
| Ignore a repeat in the shared rule | both fail, the first on the repeated state |

The lock test also runs the installer against the same lock and expects `Locked`, so the lock it reads past is one that stops a writer.

## Verification

- The three named tests exited 0, each run by its own command.
- `scripts/check.sh all` exited 0 on the Task 2 tree: 2021 passed, 27 skipped.

## Decisions Made

- [auto] No property test. `classify_hooks` adds no rule: it calls the installer's, and the planned states are a short list compared with the installer one by one.

## Deviations from Plan

None - plan executed as written.

## Issues Encountered

None.

## Not verified

- The read was not run against an installer publishing at the same moment. That it sees the whole old or whole new file rests on the installer's rename, by reading the code.
- That no output prints a foreign value is for 13-10, which owns the two outputs. Here only the type rules it out.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 13-13 can call `Git::classify_hooks` with a helper whose own worktree is the directory asked about. It adds the re-exports of `RegistrationState` and `HookRecord` to `src/git/mod.rs` and removes the `expect(dead_code)` mark.

## Self-Check: PASSED

`src/git/config.rs` and the two RED records exist, and both task commits are ancestors of HEAD.

---
*Phase: 13-status-and-doctor*
*Completed: 2026-12-24*
