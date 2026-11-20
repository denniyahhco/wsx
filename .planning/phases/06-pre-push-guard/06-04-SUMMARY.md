---
phase: 06-pre-push-guard
plan: 04
subsystem: guard
tags: [pre-push, fail-closed, git-fetch, grafts, shallow, cat-file, harness, d-06, d-10, d-11]

requires:
  - phase: 06-pre-push-guard
    provides: "06-01's guard contract (remote parameter, exemptions, BYPASS_HINT), 06-02's range reads (range_commits, commit_paths), 06-03's guard_env module and Case::rust_stdout"
provides:
  - "Repo::objects_present (one cat-file --batch-check child) and git::Error::RemoteObjectMissing (git_failed, remote_object_missing)"
  - "BaseRefMissing.remote and the git fetch fix lines; model::Error::NoBaseRemote (invalid_config, no_base_remote); Error::is_missing_integration; model::Destination and model::destination"
  - "Repo::graft_file, Repo::is_shallow, Git::run_setting_vars; git::Error::GraftsPresent and ShallowRepository (refused, 5)"
  - "Range children run with GIT_GRAFT_FILE and GIT_SHALLOW_FILE naming paths that cannot exist"
  - "Scenarios: unfetched_remote_object_refuses, injected_internal_error_refuses, missing_base_ref_refuses, no_base_remote_refuses, grafts_refused, grafted_repo_passes_a_delete, grafted_repo_passes_the_workspace_branch, shallow_refused; direct test missing_manifest_object_refuses; contract test pre_push_to_a_url_fetch_fix_names_no_url"
affects: [06-05, 06-06, phase-11-hook-install]

actuals:
  tokens: 27475
  tasks: 3
  commits: 6
plan_head_before: c06fbd45d33adfd216b934d08308e39d59d234e3
plan_head_after: 9bbe65a4911bc7950184b48469cced72957d5106

tech-stack:
  added: []
  patterns:
    - "A git child that must not honour a repository-history file gets the overriding variable on that child alone (Git::run_setting_vars, Command::env), never on the process"
    - "A resolve error only a checked ref needs is held past stdin and raised at the first checked update"

key-files:
  created: []
  modified:
    - src/git/range.rs
    - src/git/repo.rs
    - src/git/spawn.rs
    - src/git/mod.rs
    - src/guard/mod.rs
    - src/model/mod.rs
    - src/exit.rs
    - docs/exit-codes.md
    - tests/harness/guard.rs
    - tests/harness/guard_env.rs
    - tests/harness/contract.rs

key-decisions:
  - "guard::run settles every update's exemption before any refusal check, then, if any update is checked, raises in order: the held missing integration ref, grafts, shallow history, no base remote, an unfetched remote old value; observable results match the plan's 'at the first checked update' order, since the exemption reads write nothing"
  - "The missing_base_ref_refuses and no_base_remote_refuses workspace counterparts are fixed: cases, not regressions: the oracle refuses them in its divergence-check tail (exit 1, base ref 'origin/develop' not found), and a regression case must expect a refusal"

patterns-established:
  - "A refusal's placement (after stdin, only for a checked ref) is pinned by an exit-0 counterpart a pre-stdin check would fail, and that failure was driven once by a mutant"

requirements-completed: [GUARD-03, GUARD-01]

coverage:
  - id: D1
    description: "A forced push over a remote commit the checkout never fetched refuses (exit 6, remote_object_missing) before any range read, naming git fetch <remote>; a push to a URL prints a placeholder, never the URL or its credentials"
    requirement: GUARD-03
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#unfetched_remote_object_refuses::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#pre_push_to_a_url_fetch_fix_names_no_url"
        status: pass
      - kind: unit
        ref: "src/git/range.rs#objects_present_matches_git_cat_file, objects_present_spawns_nothing_for_no_id, parse_presence_refuses_an_unexpected_answer; src/git/mod.rs#remote_object_missing_names_the_fetch"
        status: pass
    human_judgment: false
  - id: D2
    description: "An injected internal read error (a range commit's tree gone) and a missing manifest object each refuse with exit 6 and the bypass hint"
    requirement: GUARD-03
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#injected_internal_error_refuses::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#missing_manifest_object_refuses"
        status: pass
    human_judgment: false
  - id: D3
    description: "A missing integration ref refuses a checked ref (exit 4) naming git fetch <base-remote>, while a delete and the workspace branch pushed to the push remote pass"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#missing_base_ref_refuses::rust"
        status: pass
      - kind: unit
        ref: "src/model/mod.rs#base_ref_missing_message_says_bare_branch_name, no_integration_branch_message_lists_refs_and_every_fix, only_a_missing_integration_ref_is_deferred, destination_matches_the_resolved_model"
        status: pass
    human_judgment: false
  - id: D4
    description: "With no base remote, a checked ref refuses (exit 4, no_base_remote) naming git config --local wsx.baseRemote; the workspace branch to the push remote passes"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#no_base_remote_refuses::rust"
        status: pass
      - kind: unit
        ref: "src/model/mod.rs#no_base_remote_message_names_the_key; src/exit.rs#every_model_error_has_its_class"
        status: pass
    human_judgment: false
  - id: D5
    description: "Grafts (info/grafts or GIT_GRAFT_FILE) and a shallow history refuse a checked ref (exit 5) in a configured repository; a delete and the workspace push pass; an unconfigured repository pushes; an empty GIT_GRAFT_FILE is no graft file"
    requirement: GUARD-03
    verification:
      - kind: integration
        ref: "tests/harness/guard_env.rs#grafts_refused, grafted_repo_passes_a_delete, grafted_repo_passes_the_workspace_branch, shallow_refused (::rust)"
        status: pass
      - kind: unit
        ref: "src/git/repo.rs#graft_file_* and the three graft-variable tests; src/git/range.rs#is_shallow_matches_git, parse_shallow_refuses_an_unexpected_answer"
        status: pass
    human_judgment: false
  - id: D6
    description: "A graft or shallow file written after the check cannot shorten the range the guard reads; below a real shallow boundary the read fails closed"
    requirement: GUARD-03
    verification:
      - kind: unit
        ref: "src/git/range.rs#range_commits_ignores_a_graft_file, commit_paths_ignores_a_graft_file, range_commits_ignores_a_shallow_file, commit_paths_ignores_a_shallow_file, range_commits_fails_below_a_shallow_boundary"
        status: pass
    human_judgment: false

duration: 27min
completed: 2026-11-20
status: complete
---

# Phase 6 Plan 04: Fail-closed refusals for unreadable or unbounded ranges Summary

**The pre-push guard now refuses, with the reason and the exact fix, every push it cannot judge on the right range: an unfetched remote old value (git fetch <remote>, never the URL), a missing object, a missing integration ref (only for a checked ref), no base remote, and grafts or a shallow history; the range children also ignore a graft or shallow file written after the check.**

## Performance

- **Duration:** 27 min
- **Started:** 2026-11-20T12:14:14.391Z
- **Completed:** 2026-11-20T12:41:20.942Z
- **Tasks:** 3
- **Files modified:** 11

## Accomplishments

- A forced push over a commit the checkout never fetched refuses (exit 6, `remote_object_missing`) before any range read, telling the user to run `git fetch origin`; a push to a URL gets a placeholder, and a credentialed URL never reaches stderr or the JSON object.
- A range commit whose tree is gone and a manifest blob that is gone each refuse (exit 6) with the bypass hint; each failure is shown to be the guard's (the tip's own objects intact, or no observer).
- A missing `<base-remote>/<integration>` ref refuses a checked ref (exit 4) naming `git fetch upstream`, while a delete and the workspace push still pass; with no base remote a checked ref refuses (exit 4) naming `wsx.baseRemote`.
- Grafts and a shallow history refuse a checked ref (exit 5) through info/grafts, GIT_GRAFT_FILE and a real depth-1 clone; deletes and the workspace push pass there, an unconfigured repository pushes, and the range children no longer honour a graft or shallow file at all.

## TDD Gate Compliance

- **Task 1 RED** (`5a9a687`): `guard::unfetched_remote_object_refuses::rust` failed on its stderr pin only: exit 6 from rev-list "bad object <old id>", which names no fetch. `gsd_run check tdd-red-evidence target/gsd/06-04-red-evidence.json --raw`: **RED_EVIDENCE_OK** (target_test_failed, JUnit). Semantic assessment: a real `git push --dry-run`, both controls passed, the subject failed for the planned reason. The three presence tests failed against the all-present stub, and the contract test failed on the missing fetch line. Oracle recorded refusing (exit 1, "Invalid revision range"). **GREEN** `15bb1a2`.
- **Task 2 RED** (`6db1b76`): `model::tests::base_ref_missing_message_says_bare_branch_name` failed on the message comparison alone. **RED_EVIDENCE_OK** (target/gsd/06-04-red-evidence-2.json). In the same RED, `missing_base_ref_refuses`'s delete and workspace counterparts exited 4 (resolve failing before stdin) and `no_base_remote_refuses`'s subject exited 0. Oracle recorded passing both subjects (exit 0). **GREEN** `53b6bc9`.
- **Task 3 RED** (`90ea12b`): `guard_env::grafts_refused::rust` failed because the configured subject exited 0 against 5 (the graft hid B; the leak reproduced through wsx), and the GIT_GRAFT_FILE counterpart likewise; the unconfigured and empty-variable counterparts already passed. **RED_EVIDENCE_OK** (target/gsd/06-04-red-evidence-3.json). `guard_env::shallow_refused::rust` failed because the shallow subject exited 0 against 5 while the full-clone counterpart already exited 1. **RED_EVIDENCE_OK** (target/gsd/06-04-red-evidence-4.json). All seven new range tests and four of five repo tests failed against the stubs on their planned assertions. **GREEN** `9bbe65a`.
- Negative control for the D-06 placement: a mutant that checked grafts before stdin made `grafted_repo_passes_a_delete` and `grafted_repo_passes_the_workspace_branch` exit 5 against 0; the mutant was reverted before the GREEN commit.
- No REFACTOR commits.

## Task Commits

1. **Task 1: unfetched remote old value, injected and manifest read failures** - `5a9a687` (test), `15bb1a2` (feat)
2. **Task 2: fetch fix, deferred missing integration ref, no base remote** - `6db1b76` (test), `53b6bc9` (feat)
3. **Task 3: grafts and shallow history** - `90ea12b` (test), `9bbe65a` (feat)

## Files Created/Modified

- `src/git/range.rs` - objects_present, is_shallow, PRESENCE_ARGS, SHALLOW_ARGS, the GIT_GRAFT_FILE/GIT_SHALLOW_FILE overrides on range_commits and commit_paths; 06-02's shallow-boundary test replaced
- `src/git/repo.rs` - Repo::graft_file over graft_file_in, five tests
- `src/git/spawn.rs` - Git::run_setting_vars and the shared finish_fed
- `src/git/mod.rs` - RemoteObjectMissing, GraftsPresent, ShallowRepository with Display and tests
- `src/guard/mod.rs` - held missing-integration error, the refusal checks at the first checked update, refuse_unfetched, refuse_unbounded
- `src/model/mod.rs` - BaseRefMissing.remote, fetch fix lines, NoBaseRemote, is_missing_integration, Destination, destination, tests
- `src/exit.rs`, `docs/exit-codes.md` - four new kinds
- `tests/harness/guard.rs` - four scenarios and the direct manifest test
- `tests/harness/guard_env.rs` - four graft and shallow scenarios
- `tests/harness/contract.rs` - the URL fetch-fix contract test

## Decisions Made

- Every update's exemption is settled before any refusal check; the checks then run once, only when an update is checked. A refusal's result is the same as at "the first checked update"; only the push-URL read of a later workspace update can now run before a refusal, and it writes nothing.
- The workspace counterparts of the two Task 2 scenarios are `fixed:` cases: the oracle refuses them in its divergence-check tail, and a regression case must expect a refusal.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Wording] NoBaseRemote's message says "would go unchecked"**
- **Found during:** Task 2 GREEN
- **Issue:** the contract's text "commits only on the local branch would leave unchecked" is ungrammatical; no test pins that clause (the scenario pins the opening, the unit test the opening and the fix line).
- **Fix:** "would go unchecked". ShallowRepository keeps the contract's text verbatim.
- **Files modified:** src/model/mod.rs
- **Committed in:** `53b6bc9`

---

**Total deviations:** 1 auto-fixed (wording). **Impact:** none on behaviour or pins.

## Issues Encountered

- clippy's doc_lazy_continuation read a doc line opening "1) for the secret" as a list item, and cloned_ref_to_slice_refs flagged a test; both fixed before the Task 3 RED commit.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Ready for 06-05. The four new kinds (remote_object_missing, no_base_remote, grafts_present, shallow_repository) need no schema change; 06-05's contract case validates them.

## Self-Check: PASSED

- `scripts/check.sh all` exited 0 after each GREEN commit (last log line "==> check.sh: all OK").
- All six commits are ancestors of HEAD; every modified file exists.

---
*Phase: 06-pre-push-guard*
*Completed: 2026-11-20*
