---
phase: 08-worktree-lifecycle
plan: 02
subsystem: git-errors, test-harness
tags: [safe.directory, shell_path, paste-safety, maintenance, trace2, harness]
status: complete

requires:
  - phase: 04-repo-model
    provides: git::shell_path and the paste test pair in src/git/quote.rs
provides:
  - ForeignOwner's printed fix quotes the path with shell_path, with a prose fallback
  - harness GLOBAL_CONFIG with maintenance.auto false and its trace2 subject/control pair
  - 06-06 and 07-10 freshness controls commit with -c maintenance.auto=false
affects: [08-03, 08-04, 08-05, every harness fixture that commits]

actuals:
  tokens: 5013
  tasks: 2
  commits: 5
plan_head_before: d97a7f465fdab0cfc6f711b1c951961618fef12f
plan_head_after: bd0a7b106216138fa5168361180c16c0a3f94afc

tech-stack:
  added: []
  patterns:
    - "A printed fix command quotes its path with shell_path and falls back to one prose sentence when shell_path returns None"

key-files:
  created: []
  modified:
    - src/git/mod.rs
    - src/git/quote.rs
    - tests/harness/env.rs
    - .planning/phases/06-pre-push-guard/06-06-PLAN.md
    - .planning/phases/07-workspace-sync/07-10-PLAN.md

key-decisions:
  - "ForeignOwner's fallback sentence: \"To trust it, add the repository's path to safe.directory in your global git config.\""
  - "error_messages_name_their_cause uses a path with a space (/my repos/r) so the quoted form is visible in the expected string"

patterns-established:
  - "A paste test runs the printed line with /bin/sh in the scratch dir and asserts both no marker and the exact resulting state; an unquoted control shows the marker"

requirements-completed: ["#43", "#44"]

duration: 8min
completed: 2026-12-08
---

# Phase 8 Plan 02: Pasteable ForeignOwner fix and no harness auto maintenance Summary

**ForeignOwner's safe.directory command now quotes the path with shell_path (prose fallback when it cannot), and harness fixture commits no longer start git's detached auto maintenance.**

Working tree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-08`, branch `feature/phase-08` (recorded before the first commit).

## Performance

- **Duration:** about 8 min
- **Started:** 2026-12-08T20:40:49Z
- **Completed:** 2026-12-08T20:48:18Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments

- Pasting ForeignOwner's fix for a repository at `<scratch>/$(touch marker)` runs no substitution and leaves the scratch global `safe.directory` equal to that exact path; the old unquoted line still creates the marker (control).
- A commit under the harness hermetic environment starts no `maintenance run --auto`; with `maintenance.auto=true` the trace2 log shows it (control).
- The 06-06 freshness control and its 07-10 copy commit with `-c maintenance.auto=false` (D-02); incident logged.

## Task Commits

1. **Task 1 RED** - `75fee68` test(08-02): pin a pasteable ForeignOwner fix
2. **Task 1 GREEN** - `d3e07db` fix(08-02): shell-quote the path in ForeignOwner's printed fix (Closes #44.)
3. **Task 2 RED** - `6762fcd` test(08-02): pin that harness commits start no auto maintenance
4. **Task 2 plan text** - `4baa282` docs(08-02): turn off auto maintenance in the freshness controls
5. **Task 2 GREEN** - `bd0a7b1` fix(08-02): turn off auto maintenance in the harness global config (Closes #43.)

## TDD Gate Compliance

| Gate | Task 1 | Task 2 |
|------|--------|--------|
| RED commit | `75fee68` | `6762fcd` |
| RED evidence | `target/gsd/08-02-red-evidence.json`: RED_EVIDENCE_OK | `target/gsd/08-02-red-evidence-2.json`: RED_EVIDENCE_OK |
| GREEN commit | `d3e07db` | `bd0a7b1` |
| REFACTOR | none needed | none needed |

### RED entries

- **git::quote::tests::foreign_owner_fix_does_not_run_a_substitution** (`src/git/quote.rs`): `scripts/check.sh test -E 'test(=git::quote::tests::foreign_owner_fix_does_not_run_a_substitution)'` exited 100; verdict RED_EVIDENCE_OK. Semantic assessment: the test compiled against HEAD, ran (1 run, 1391 skipped) and failed on its first assertion, marker absent, because Display printed the path unquoted and `/bin/sh` ran `$(touch marker)`. No build, fixture or timeout fault. Control `unquoted_foreign_owner_fix_runs_a_substitution` exited 0 before and after GREEN.
- **env::harness_commits_start_no_background_maintenance** (`tests/harness/env.rs`): `scripts/check.sh test -E 'test(=env::harness_commits_start_no_background_maintenance)'` exited 100; verdict RED_EVIDENCE_OK. Semantic assessment: init, add and commit each exited 0; the only assertion failed because the trace2 log held `"maintenance","run","--auto"` (harness GLOBAL_CONFIG left maintenance.auto at its default). Control `auto_maintenance_is_visible_under_the_harness_env` exited 0 before and after GREEN.

## Verification

- Task 1 named tests (each its own `--no-tests=fail` command): foreign_owner_fix_does_not_run_a_substitution, unquoted_foreign_owner_fix_runs_a_substitution, error_messages_name_their_cause, foreign_owner_without_a_shell_form_says_the_fix_in_prose, pasted_command_removes_a_ref_named_with_shell_syntax: all exit 0.
- Task 2 named tests: harness_commits_start_no_background_maintenance, auto_maintenance_is_visible_under_the_harness_env, hermetic_env_passes_only_the_harness_keys_and_llvm: all exit 0.
- `rg -c -F -- '-c maintenance.auto=false'` is 1 in each of 06-06-PLAN.md and 07-10-PLAN.md.
- `scripts/check.sh all` exit 0, last log line `==> check.sh: all OK` (1349 tests run, 1349 passed, 46 skipped), log `target/gsd/08-02-all.log`.

## Issue Attribution

### #44 (ForeignOwner fix line not shell-quoted)
- **Introduced:** `2514861` feat(03-01): name each refusal's cause in its message, 2026-10-26.
- **Who:** Claude Opus 5.5 per the commit trailer; the commit carries the operator's git identity as author. Which GSD subagent made it is not recorded: unknown.
- **Why it got through:** `shell_word` did not exist until phase 4; the phase 4 review that found this class in 04-11 did not sweep older messages.

### #43 (scratch clones race git's auto maintenance)
- **Introduced:** the 06-06 plan's control block, `fe03a75` docs(06): create phase plan, 2026-11-19.
- **Who:** GSD planner; Claude Opus 5.5 per the commit trailer; the commit carries the operator's git identity as author. Which GSD subagent made it is not recorded: unknown.
- **Why it got through:** the plan checker and reviews do not run plan-embedded shell; the executor hit it and bypassed with the env override.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing test] Prose fallback of ForeignOwner had no test**
- **Found during:** Task 1 GREEN
- **Issue:** the plan's tests cover only the quoted branch; the None branch (D-27's prose fallback) would ship unobserved.
- **Fix:** added `git::tests::foreign_owner_without_a_shell_form_says_the_fix_in_prose` (path with byte 0xff).
- **Files modified:** src/git/mod.rs
- **Commit:** `d3e07db`

## Incident log

Editing the two completed plans is a correction of GSD output: an entry was appended to `~/.config/agents/gsd-manual-fix-incidents.md` ("2026-12-08 — wsx — 06-06-PLAN.md and 07-10-PLAN.md freshness controls (auto maintenance)"), saying the edit applies D-02.

## Next Phase Readiness

Harness fixtures in later phase 8 plans commit with maintenance off by default; any printed fix command follows the shell_path/prose-fallback shape.

## Self-Check: PASSED
