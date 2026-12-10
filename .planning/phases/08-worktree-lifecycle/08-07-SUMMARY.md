---
phase: 08-worktree-lifecycle
plan: 07
subsystem: worktree
tags: [rust, git, worktree, wsx-update, merge-step, fast-forward, d-11, d-19, d-29, wtree-03]
status: complete

requires:
  - phase: 08-worktree-lifecycle
    provides: "08-06: Repo::fast_forward_in, sync::sole_holder_of, git::is_branch_name usage check in run_new; 08-04: new.v1 schema shape and worktree::report"
provides:
  - "sync::merge (pub(crate)) taking worktree, branch, message, tip, previous_tip and ConflictPolicy, returning MergeStep; verified_merge, failed_merge, merge_error, abort_and_verify, holder_checks, read_ref, branch_ref pub(crate)"
  - "wsx update <branch>: merged | fast_forwarded | up_to_date | refused (no_such_branch, protected_branch, not_checked_out, dirty_worktree, merge_conflict, merge_not_committed, untracked_would_be_overwritten)"
  - "docs/json/update.v1.schema.json pinned in SCHEMA_PINS (5 rows)"
  - "Action::UpdateWorktree in the scenario harness and the Rust-only IF-02 scenario worktree::update_no_gsd_repo"
affects: [08-08 land, 08-11 wsx rm]

actuals:
  tokens: 18500
  tasks: 2
  commits: 5
plan_head_before: 9c36dc3fb1de80d7bbacd1217130637d9ba27240
plan_head_after: 1a52891e35144e852cecfe9591394a6fdc260a2b

tech-stack:
  added: []
  patterns:
    - "One merge step for every merging command; the caller picks the ConflictPolicy (sync AbortElsewhere, update LeaveInPlace)"
    - "A refusal's fix for a merge left in another worktree is cd <shell_path> && git merge --continue / --abort, prose when the path cannot be quoted"

key-files:
  created:
    - src/worktree/update.rs
    - docs/json/update.v1.schema.json
  modified:
    - src/sync/mod.rs
    - src/worktree/mod.rs
    - src/worktree/report.rs
    - src/cli/commands.rs
    - src/cli/mod.rs
    - docs/json/README.md
    - tests/harness/contract.rs
    - tests/harness/action.rs
    - tests/harness/rust.rs
    - tests/harness/oracle.rs
    - tests/harness/registry.rs
    - tests/harness/worktree.rs

key-decisions:
  - "MergeStep has a fifth variant, OperationInProgress, for the user's own operation failed_merge finds and leaves; the plan's four could not carry it"
  - "update's MergeUnverified-free path: a branch already holding the workspace tip is up_to_date before any merge runs"
  - "update's IF-02 run is an up-to-date update (no_change(0)) in both layouts; no devflow oracle exists for update"

patterns-established:
  - "Extraction proof: the suite's junit name list saved before and compared after, equal by count and name"

requirements-completed: [WTREE-03]

coverage:
  - id: D1
    description: "wsx update merges the workspace branch into a started branch with --no-ff, parents [branch tip, workspace tip], message chore: sync <ws> into <branch>"
    requirement: WTREE-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#update_merges_the_workspace_branch_into_a_started_branch"
        status: pass
    human_judgment: false
  - id: D2
    description: "A conflict is left in the branch's worktree (MERGE_HEAD), naming the worktree, git merge --continue and git merge --abort, from the main worktree"
    requirement: WTREE-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#update_leaves_a_conflict_in_the_branch_worktree"
        status: pass
    human_judgment: false
  - id: D3
    description: "Dirty or mid-rebase branch worktree refused dirty_worktree with tips unchanged; no worktree refused not_checked_out with fix wsx new <branch>"
    requirement: WTREE-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#update_refuses_a_dirty_branch_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#update_refuses_a_branch_worktree_mid_rebase"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#update_refuses_a_branch_without_a_worktree"
        status: pass
    human_judgment: false
  - id: D4
    description: "Fast-forward of a branch without own commits, up_to_date moves nothing, tag-only name no_such_branch, workspace branch protected_branch, @{-1} usage error"
    requirement: WTREE-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#update_fast_forwards_a_branch_without_own_commits"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#update_of_an_up_to_date_branch_moves_nothing"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#update_reads_only_the_branch_ref"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#update_refuses_the_workspace_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#update_with_at_minus_one_is_a_usage_error"
        status: pass
    human_judgment: false
  - id: D5
    description: "Sync behaviour unchanged across the merge-step extraction"
    verification:
      - kind: unit
        ref: "scripts/check.sh test -E 'test(/^sync::/)' (169 tests, same names before and after)"
        status: pass
    human_judgment: false

duration: 26min
completed: 2026-12-08
---

# Phase 8 Plan 07: wsx update Summary

**wsx update merges the workspace branch into a started branch through sync's extracted merge step, leaves any conflict in the branch's worktree, fast-forwards a branch without commits of its own, and refuses dirty, busy, missing, tag-only and protected names before anything moves.**

## Performance

- **Duration:** 26 min (17:37 to 18:03)
- **Tasks:** 2 (RED, refactor and GREEN for task 1; RED and GREEN for task 2)
- **Files:** 2 created, 12 modified
- **Working tree:** `/var/home/denniyahh/Github/wsx/.worktrees/phase-08` on `feature/phase-08` (recorded before the first commit)

## Accomplishments

- `sync::merge` is `pub(crate)` and takes the branch, the message and a `ConflictPolicy`; it returns `MergeStep`, which sync maps into its `Outcome` through `From<MergeStep>`. Sync passes `AbortElsewhere`, today's rule.
- `worktree::update::run`: model, protected name, `refs/heads/<branch>` by exact name, `holder_checks`, up to date, `git merge --ff-only` fast-forward proven by re-reading the tip, else the merge step with `chore: sync <workspace> into <branch>` and `LeaveInPlace`.
- The human and JSON forms in `worktree::report`; the conflict fix is `cd <worktree> && git merge --continue` (JSON `fix`), with the `--abort` line printed beside it.
- `docs/json/update.v1.schema.json`, pinned; update cases (merged, fast_forwarded, up_to_date, refused, not_configured) in both exhaustive contract tests.

## TDD Gate Compliance

- RED 1 `f026c9b`, REFACTOR `3009bee`, GREEN 1 `431cb5a`; RED 2 `cc8f162`, GREEN 2 `1a52891`. Each GREEN descends from its RED.
- RED 1: `contract::update_merges_the_workspace_branch_into_a_started_branch`, exit 100, `RED_EVIDENCE_OK` (`target/gsd/08-07-red-evidence.json`). Failed on the exit-code assertion, left `Some(2)` right `Some(0)`: `wsx: unknown command update`. The fixture steps before it passed; no build error or timeout.
- RED 2: `contract::update_fast_forwards_a_branch_without_own_commits`, exit 100, `RED_EVIDENCE_OK` (`target/gsd/08-07-red-evidence-2.json`). Exit 0 passed; failed on the outcome assertion, `merged` for `fast_forwarded` (the --no-ff merge step always ran).
- Other task 2 subjects at RED, each exit 100: `update_of_an_up_to_date_branch_moves_nothing` exit 6 for 0 (merge exited 0 without moving, MergeUnverified); `update_reads_only_the_branch_ref` exit 6 for 1 (empty read error); `update_refuses_the_workspace_branch` exit 6 for 1 (merge into itself, MergeUnverified); `update_with_at_minus_one_is_a_usage_error` exit 6 for 2.
- Refactor proof: `scripts/check.sh test -E 'test(/^sync::/)'` 169 tests before and 169 after, name lists identical (`target/gsd/08-07-sync-before.txt`, `08-07-sync-after.txt`). The refactor commit touches no file under `tests/` and changes no sync test expectation.

## Verification

- Task 1 gate: the five update tests, `every_command_prints_one_json_object`, `every_command_output_matches_its_schema`, `a_command_without_a_pinned_schema_is_named`, each by its own `-E 'test(=...)'` command: all exit 0.
- Task 2 gate: the five task 2 tests, each alone: all exit 0.
- `scripts/check.sh all`: exit 0, last log line `==> check.sh: all OK` (1400 tests run, 1400 passed, 42 skipped; `target/gsd/08-07-all.log`).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] MergeStep needs an OperationInProgress variant**
- **Found during:** Task 1 refactor
- **Issue:** `failed_merge` also returns the user's own pending operation, left untouched; the plan's four variants had no place for it.
- **Fix:** `MergeStep::OperationInProgress { operation }`, mapped to sync's `Refusal::OperationInProgress` and update's `dirty_worktree`.
- **Files modified:** src/sync/mod.rs
- **Commit:** 3009bee

**2. [Rule 3 - Blocking] Sync's unit tests call the changed signatures**
- **Found during:** Task 1 refactor
- **Issue:** Two tests call `merge` with the model and four call `failed_merge` comparing against `Outcome`.
- **Fix:** The call sites pass the branch, the message and `AbortElsewhere`, and map with `.map(Outcome::from)`; no expectation changed.
- **Files modified:** src/sync/mod.rs
- **Commit:** 3009bee

**3. [Rule 3 - Blocking] IF-02 registry requires a no-agent-files run for every command**
- **Found during:** Task 2, full gate (4 `registry::` tests failed naming `update`)
- **Fix:** `Action::UpdateWorktree` in the harness adapters (Rust: `wsx update <branch>`; oracle: not implemented, devflow has no such command) and the Rust-only scenario `worktree::update_no_gsd_repo`: an up-to-date update in the no-GSD layout, with the devflow layout as its counterpart, both `no_change(0)`.
- **Files modified:** tests/harness/action.rs, rust.rs, oracle.rs, registry.rs, worktree.rs
- **Commit:** 1a52891

**4. [Rule 1 - Bug] update.v1 schema described the null tips wrongly**
- **Found during:** Task 2
- **Issue:** The refused description said the tips are null only when there is no such branch; a protected name is refused before the branch is read, so they are null there too.
- **Fix:** Description corrected and the pin moved in the same commit. The schema was first pinned in this plan's own task 1 commit and has not shipped.
- **Files modified:** docs/json/update.v1.schema.json, tests/harness/contract.rs
- **Commit:** 1a52891

**5. [Rule 2 - Missing] docs/json/README.md lists the update schema**
- **Commit:** 431cb5a

## Deferred Issues

- `git::Error::MergeUnverified`'s text ends with "so wsx wrote no sync record", which is sync's wording. Update can still reach it if git's merge exits 0 without moving the branch, which the up-to-date check now rules out in the normal case. Not fixed here: the shared error text is sync's.

## Self-Check: PASSED

- FOUND: src/worktree/update.rs, docs/json/update.v1.schema.json
- FOUND in HEAD's history: f026c9b, 3009bee, 431cb5a, cc8f162, 1a52891
