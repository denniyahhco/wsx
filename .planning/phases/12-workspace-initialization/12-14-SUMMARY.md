---
phase: 12-workspace-initialization
plan: "14"
subsystem: init
tags: [rust, git, init, hooks, undo, gap-closure, CR-02]

requires:
  - phase: 12-workspace-initialization
    provides: "12-07 holder-path commit and undo (b5d0d50); 12-13 init.v1 state"
provides:
  - "Repo::staged_blob (literal one-entry index read, no index lock) and Repo::force_unstage_path replacing unstage_path"
  - "Holder undo that never propagates its own failure: commit_failed always carries git's stderr"
  - "init::Leftover { BranchMoved, Restaged, OtherFile, UndoFailed { error } } in Refusal::CommitFailed.left"
  - "docs/init.md commit_failed row for every leftover case"
affects: [12-verification, init, devflow-json-consumers]

actuals:
  tokens: 9535
  tasks: 2
  commits: 4
plan_head_before: 901d09d18bdba45cbed30763869f5e404c1b8466
plan_head_after: d9646bbee5ee8fe5526941b92bee2c0c0d9c643b

tech-stack:
  added: []
  patterns:
    - "Undo guarded by recorded state: record the staged blob right after staging, force-remove only on a match"
    - "File ownership by identity: device, inode and birth time of the file init created, or equal bytes"
    - "Undo returns Option<Leftover>, never Result: a refusal cannot be masked by its own cleanup"

key-files:
  created: []
  modified:
    - src/git/commit.rs
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - docs/init.md
    - tests/harness/init.rs
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md

key-decisions:
  - "[auto] init removes its .wsx.conf when it is still the file init created (same device, inode and birth time) even if a hook changed its bytes in place; a different file is left and named (D-26 no-trace; plan reversibility note)"
  - "[auto] An index entry whose blob is not the one init staged is never removed: it is another writer's staged change (T-12-37)"
  - "[auto] Birth time joins device and inode in the file identity, so a file a hook creates at a reused inode after deleting init's is not taken for init's (Rule 2; reversible, one field)"

patterns-established:
  - "Cleanup after a refusal reports what it left inside the refusal instead of failing the run"

requirements-completed: [INIT-03]

coverage:
  - id: D1
    description: "A fixer hook that edits .wsx.conf and rejects gives commit_failed (exit 1) with the hook's message and no trace; a rerun with the hook fixed applies"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::fixing_hook_that_rejects_leaves_no_trace"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::rejecting_hook_leaves_no_trace"
        status: pass
    human_judgment: false
  - id: D2
    description: "Repo::staged_blob reads one literal index entry; the forced unstage removes an entry git's plain rm --cached refuses and keeps the file"
    verification:
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::staged_blob_reads_one_literal_entry"
        status: pass
      - kind: unit
        ref: "src/git/commit.rs#git::commit::tests::force_unstage_removes_an_entry_the_file_no_longer_matches"
        status: pass
    human_judgment: false
  - id: D3
    description: "The undo leaves and names a file a hook put in place of init's (T-12-38) and another writer's restaged entry (T-12-37)"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::replacing_hook_that_rejects_leaves_its_file_named"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#init::apply::tests::restaged_manifest_is_left_and_named"
        status: pass
    human_judgment: false
  - id: D4
    description: "docs/init.md commit_failed row names each leftover case and its fix"
    verification:
      - kind: integration
        ref: "scripts/check.sh all (contract docs/init.md refusal table check)"
        status: pass
    human_judgment: true
    rationale: "The contract test checks the row exists for the kind; whether the prose reads clearly is a reviewer's call"

duration: 19min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 14: Fixer-hook commit_failed undo Summary

**A pre-commit hook that edits `.wsx.conf` and rejects now ends in D-26's `commit_failed` (exit 1) with the hook's own message: init force-removes its index entry only while it still holds the blob init staged, removes the file only when it is still init's, and reports anything else it had to leave as a `Leftover` inside the refusal instead of exiting 6.**

## Performance

- **Duration:** 19 min
- **Started:** 2026-12-20T03:22:23Z
- **Completed:** 2026-12-20T03:41:30Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments

- CR-02 closed: the fixer-hook repro (`printf '# fixed\n' >> .wsx.conf; echo fixer-failed >&2; exit 1`) exited 6 `git_failed` before the fix and now exits 1 `commit_failed` with `fixer-failed` in the message. It leaves no `.wsx.conf` in the index or on disk, keeps the pre-staged `src/a.txt`, and leaves the reflog and config bytes unchanged with no wsx key. The control in the same test sets the hook to `exit 0`, and the rerun gives `applied`.
- `src/git/commit.rs`: `STAGE_LOOKUP_ARGS` (`--no-optional-locks --literal-pathspecs ls-files --stage -z --`) and `Repo::staged_blob`, which treats a second or malformed record as `GitBadOutput`. `UNSTAGE_FORCE_ARGS` and `Repo::force_unstage_path` replace `UNSTAGE_ARGS` and `unstage_path`. apply.rs still makes no direct git runner call (count 0).
- `src/init/apply.rs`: `write_new` returns a `FileIdentity`, and the blob is recorded right after `stage_new_path`. The new `undo` returns `Option<Leftover>` and has no `?`: if the branch moved it gives `BranchMoved`, if the staged blob changed it gives `Restaged`, otherwise it force-unstages and calls `remove_own_file`. `remove_own_file` removes the file when its bytes equal the proposal or its identity matches. It gives `OtherFile` for any other file or symlink and `UndoFailed` when a read or removal fails.
- `src/init/mod.rs` and `report.rs`: `pub enum Leftover`. `CommitFailed { stderr, left: Option<Leftover> }` replaces `manifest_left: bool`, and the message and advice cover each variant. The JSON shape is unchanged: only `kind` and `message` are emitted, so the init.v1 schema and its pin are untouched.
- GitHub issue #104 (label `bug`) has Problem, Fix, Attribution (b5d0d50), Priority and Estimate. CR-02 is marked `fixed` in the ledger.

## Task Commits

1. **Task 1 RED:** `e1068ab` test(12-14): add failing tests for a fixer hook that rejects
2. **Task 1 GREEN:** `2812f4f` fix(12-14): undo a rejected holder commit after a fixer hook (`Fixes #104`)
3. **Task 2 tests:** `be28f08` test(12-14): prove the undo leaves what is not init's
4. **Task 2 docs and ledger:** `d9646bb` docs(12-14): document commit_failed leftovers and close CR-02

**Plan metadata:** recorded in the docs(12-14) completion commits that follow this SUMMARY.

## TDD Evidence

- **RED (Task 1, harness):** `cargo nextest run --locked --no-fail-fast --no-tests=fail --test harness -E 'test(=init::fixing_hook_that_rejects_leaves_no_trace)'` exited 100. The target failed at tests/harness/init.rs:1750 with `left: Some(6) right: Some(1)`, and stderr showed `git --literal-pathspecs rm --cached ... exited 1: error: the following file has staged content different from both the file and the HEAD`. The record is `.gsd/tdd-evidence/12-14/task1-red.json` (gitignored). `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`, JUnit, 1 failing target). Semantic assessment: a valid RED. The target ran and failed on its first assertion for exactly the CR-02 reason, with no build or fixture fault. The run was scoped to the harness target with `--test harness` because the unit-test target did not compile at RED (see below). The test ran unchanged.
- **RED (Task 1, commit.rs unit tests):** these tests call `staged_blob` and `force_unstage_path`, which did not exist yet. `cargo test --no-run --bin wsx` failed with E0599 for both methods. That is a build failure, which the classifier does not accept as RED, so I did not submit it. It is recorded here as the plan's "fail to compile" RED.
- **GREEN:** at 2812f4f each of the four verify commands exited 0 on its own, `rejected_commit_carries_the_hook_message` was renamed to the new method, and `scripts/check.sh all` exited 0 (1914 passed, 27 skipped).
- **Tracer feedback gate:** auto mode is active (`workflow._auto_chain_active: true`). The four tracer verify commands passed on the committed tree, so I continued to Task 2.
- **Task 2:** both tests passed at once against Task 1's undo, as the plan anticipated. The controls that would break them are mutations, run and then reverted. Dropping the `OtherFile` identity check made `replacing_hook_that_rejects_leaves_its_file_named` fail, because the hook's file was deleted (NotFound at init.rs:1790). Replacing the staged-blob comparison with an unconditional force-unstage made `restaged_manifest_is_left_and_named` fail with `left: None` instead of `Some(Restaged)`. The in-test control, a rejected run with no injection, gives `left: None` with no entry and no file.
- **Gate compliance:** RED `e1068ab` comes before GREEN `2812f4f`, and the GREEN descends from it. No violation.

## Files Created/Modified

- `src/git/commit.rs`: staged-blob read, forced unstage, two new tests, existing test moved to the new name
- `src/init/apply.rs`: `FileIdentity`, `Mine`, `undo`, the identity-aware `remove_own_file`, and the restaged unit test with its control
- `src/init/mod.rs`: `Leftover` and `CommitFailed.left`, with the message per leftover
- `src/init/report.rs`: advice per leftover
- `docs/init.md`: `commit_failed` row
- `tests/harness/init.rs`: fixer-hook and replacing-hook harness tests
- `.planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md`: CR-02 `fixed`

## Decisions Made

- [auto] A file that is still init's is removed even with bytes a hook changed in place. A different file is left and named. This was the plan's reversible choice.
- [auto] An entry holding another blob is never removed.
- [auto] Birth time is part of the file identity (see deviation 1).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] Birth time added to the file identity**
- **Found during:** Task 1 (GREEN)
- **Issue:** Device and inode alone can match a different file. A hook that deletes init's file and creates a new one can get the freed inode back, and the undo would then delete the hook's file (T-12-38).
- **Fix:** `FileIdentity` also compares `Metadata::created()` (statx birth time) when the file system records it. An in-place edit keeps all three values.
- **Files modified:** src/init/apply.rs
- **Verification:** `fixing_hook_that_rejects_leaves_no_trace` (in-place edit, removed) and `replacing_hook_that_rejects_leaves_its_file_named` (rename-over, left) both pass.
- **Committed in:** 2812f4f

**2. [Rule 2 - Missing critical] The branch re-read in the undo no longer uses `?`**
- **Found during:** Task 1 (GREEN)
- **Issue:** The old undo also used `ref_target(...)?` after the rejected commit, so a failed ref read would mask the refusal the same way (T-12-39: "No undo step uses `?`").
- **Fix:** A failed ref read or staged-blob read becomes `Leftover::UndoFailed` and touches nothing.
- **Committed in:** 2812f4f

**3. [Rule 3 - Blocking] RED scoped to the harness target**
- **Found during:** Task 1 (RED)
- **Issue:** With the commit.rs tests written, the unit-test target does not compile, and `scripts/check.sh test` builds every target, so a RED run through it is a build failure.
- **Fix:** The harness RED ran with `cargo nextest run ... --test harness`, and the commit.rs RED is recorded as its compile failure. Every GREEN and later verify ran through `scripts/check.sh`.
- **Committed in:** n/a (evidence only)

---

**Total deviations:** 3 auto-fixed (2 missing critical, 1 blocking)
**Impact on plan:** All three tighten T-12-38 and T-12-39 or make the RED evidence valid. There is no new flag, refusal kind or JSON member.

## Issues Encountered

None.

## Threat Flags

None. No new network, auth or file-access surface. The forced unstage and the file removal are the T-12-37 and T-12-38 surfaces the plan registers, each guarded as planned.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- Gap 3 (CR-02) is closed. #104 is open until the PR merges (`Fixes #104` in 2812f4f).
- WR-02 is still `open` in the ledger, for a later gap plan.
- Final gate: `scripts/check.sh all` exited 0 at d9646bb's tree (1916 passed, 27 skipped).

## Self-Check: PASSED

- FOUND: src/git/commit.rs, src/init/apply.rs, src/init/mod.rs, src/init/report.rs, docs/init.md, tests/harness/init.rs
- FOUND commits: e1068ab, 2812f4f, be28f08, d9646bb (all ancestors of HEAD)
- Acceptance: `unstage_path(.*)?` in apply.rs 0; `UNSTAGE_FORCE_ARGS` in commit.rs 2; runner calls in apply.rs 0; CR-02 `fixed` rows 1; docs row names the restaged and replaced cases; #104 is labelled `bug` with all five headings; RED `RED_EVIDENCE_OK`.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*
