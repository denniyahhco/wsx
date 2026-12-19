---
phase: 12-workspace-initialization
plan: "09"
subsystem: testing
tags: [rust, harness, init, guard, pre-push, pre-commit, signing, INIT-04]
requires:
  - phase: 12-workspace-initialization
    provides: "wsx init preview and apply (12-01..12-07), including the holder and temporary-worktree commit paths"
  - phase: 11-commit-guard-and-hook-installation
    provides: "wsx install-hooks and the installed pre-commit and pre-push guards"
provides:
  - "init_flows::fork_layout_end_to_end: gsd-core-shaped fork from preview to guarded pushes and commits"
  - "init_flows::single_remote_end_to_end: gsd-pi-shaped repository from preview to guarded pushes"
  - "init_flows::apply_commit_is_signed: signed manifest commit on both commit paths"
  - "Harness presets with any integration branch name (base remote default branch set to it)"
affects: [12-10, 12-11, phase-14, phase-15]
actuals:
  tokens: 6430
  tasks: 2
  commits: 3
plan_head_before: 0be512bd49d7e5dc86e782edb72cf5dcdf0e302e
plan_head_after: 5d3f70f
tech-stack:
  added: []
  patterns:
    - "End-to-end init flows put the built wsx first on the fixture PATH so installed hooks find it, without set_var"
    - "Each refusal assertion sits next to its opposite-outcome control in the same test"
key-files:
  created:
    - tests/harness/init_flows.rs
  modified:
    - tests/harness/main.rs
    - tests/harness/fixture.rs
key-decisions:
  - "[auto] Fixed the harness preset so the bare base remote's HEAD names the integration branch (issue #100): without it any integration name but develop built an orphan workspace branch, which no real repository looks like"
  - "[auto] The clean-push control asserts exit 0 and the remote ref only: the pre-push guard prints nothing on success, so its run is shown by the leak refusal on the same remote"
requirements-completed: [INIT-04]
coverage:
  - id: D1
    description: "gsd-core-shaped fork: two-candidate exit 3, write-free ready preview with gsd-core's flags, apply, check, install-hooks, refused personal push, clean pushes, pre-commit refusal on next with shared-file and workspace-branch controls"
    requirement: INIT-04
    verification:
      - kind: integration
        ref: "tests/harness/init_flows.rs#fork_layout_end_to_end"
        status: pass
    human_judgment: false
  - id: D2
    description: "gsd-pi-shaped single-remote repository: three unclassified personal paths, ready once declared, apply in the checked-out workspace, check, install-hooks, refused personal push, clean pushes"
    requirement: INIT-04
    verification:
      - kind: integration
        ref: "tests/harness/init_flows.rs#single_remote_end_to_end"
        status: pass
    human_judgment: false
  - id: D3
    description: "init's manifest commit is signed when the repository signs commits, on the holder and temporary-worktree paths"
    requirement: INIT-04
    verification:
      - kind: integration
        ref: "tests/harness/init_flows.rs#apply_commit_is_signed"
        status: pass
    human_judgment: false
  - id: D4
    description: "Harness presets honor a non-develop integration branch name"
    verification:
      - kind: unit
        ref: "tests/harness/fixture.rs#named_integration_branch_is_the_base_default"
        status: pass
    human_judgment: false
duration: 11min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 09: Init End-to-End Flows Summary

**Three harness tests take gsd-core- and gsd-pi-shaped disposable repositories through `wsx init`'s preview and apply to a passing `wsx check`, installed hooks, a refused personal push next to allowed clean pushes, a pre-commit refusal on the integration branch, and a manifest commit that `git verify-commit` accepts on both commit paths.**

## Performance

- **Duration:** 11 min
- **Started:** 2026-12-19T02:20:39Z
- **Completed:** 2026-12-19T02:31:23Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments

- `init_flows::fork_layout_end_to_end`: remotes `upstream` and `origin`, integration `upstream/next`, branches `personal/workspace` and `personal/workspace-backup`. A bare `wsx init --json` exits 3 with `workspace_candidates` naming both. gsd-core's D-18 flags plus `--preset gsd --only .workspace-divergence` give `ready` (exit 0) with refs, config file, index, staged entries, status and `wsx/init` absence unchanged. The apply gives `applied` and writes the four keys. `wsx check` exits 0 and `wsx install-hooks` reports `installed`. `feature/leak` is refused on `upstream` by the installed pre-push guard, and the remote ref stays absent. `feature/clean` lands on `upstream` and the workspace branch lands on `origin`. With `wsx.protectedBranches = release`, a commit staging `.planning/leak.md` on `next` is refused with `wsx pre-commit:` and the path on stderr. `next` does not move and the path stays staged. A shared-file commit on `next` and the personal-path commit on `personal/workspace` both go through.
- `init_flows::single_remote_end_to_end`: `origin` with default branch `main`. The preview lists `notes/todo.md`, `scratch/README.md` and `scripts/ci-mac.sh` as added and unclassified (exit 1) and writes nothing. `--only scratch --only scripts/ci-mac.sh --only notes` makes it ready. The apply commits on the checked-out HEAD, `wsx.baseRef` is inferred as `main`, and the guard chain runs against `origin`.
- `init_flows::apply_commit_is_signed`: with `with_signing()`, the holder apply and the temporary-worktree apply each produce a commit `git verify-commit` accepts under the fixture's `gpg.ssh.allowedSignersFile`. The preset's earlier unsigned workspace commit is rejected on both paths.

## Task Commits

1. **Task 1 deviation: fixture integration-branch default** - `701dd0d` (fix, #100)
2. **Task 1: Fork and single-remote flows from preview to push** - `72a4de2` (test)
3. **Task 2: Signed manifest commit** - `5d3f70f` (test)

## Discriminating mutations (each applied, run, reverted)

| Test | Mutation | Result with mutation | After revert |
|------|----------|----------------------|--------------|
| fork_layout_end_to_end | Drop `--only .workspace-divergence` from the gsd-core flags | Step (2) exit 1, not 0 (`init_flows.rs:351`) | pass |
| fork_layout_end_to_end, step (7) | `git config --local --unset wsx.sourceBranch` just before the `.planning/leak.md` commit on `next` | The commit goes in: `wsx pre-commit: next is not a protected branch, so the commit may go on`, which shows the refusal comes from init's configuration | pass |
| single_remote_end_to_end | Unset `wsx.sourceBranch` before the pushes | The leak push to `origin` is accepted (exit 0) | pass |
| single_remote_end_to_end | Drop `--only scripts/ci-mac.sh` | Step (2) exit 1, not 0 (`init_flows.rs:480`) | pass |
| apply_commit_is_signed | `commit.gpgsign false` before the apply | `git verify-commit` on init's commit exits 1 | pass |
| fixture::named_integration_branch_is_the_base_default | Remove the bare-remote `symbolic-ref HEAD` step | `refs/heads/next` missing (exit 128) | pass |

## Files Created/Modified

- `tests/harness/init_flows.rs` - D-19's end-to-end init flows (three tests and their helpers)
- `tests/harness/main.rs` - `mod init_flows;`
- `tests/harness/fixture.rs` - bare base remote HEAD names the integration branch, plus the fixture test that pins it

## Decisions Made

- The clean-push control asserts exit 0 and the remote ref, not guard prose: `wsx pre-push` prints nothing on success. The leak refusal on the same remote shows that the guard runs.
- The single-remote fixture relies on the corrected preset for `origin/HEAD -> main`, so `wsx.baseRef` is inferred as it would be for gsd-pi. No base flag is passed.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Harness preset orphaned the workspace branch for a non-develop integration name**
- **Found during:** Task 1
- **Issue:** `Fixture::build` creates the bare base remote with the harness's `init.defaultBranch = develop` and pushes only the integration branch. With `integration = next` the clone left `develop` unborn, so there was no local `next` and no `upstream/HEAD`, and the workspace branch started with no parent. `wsx init` then reported `README.md` and `src/a.txt` as deleted and the integration branch as unmerged.
- **Fix:** After the seed push, `git symbolic-ref HEAD refs/heads/<integration>` in the bare base remote. Nothing changes for `develop`. Added `fixture::named_integration_branch_is_the_base_default`, which fails with the fix reverted. Filed as issue #100 with attribution (introduced in `048180d`) before the fix commit, as the project's bash guard requires.
- **Files modified:** tests/harness/fixture.rs (outside the plan's `files_modified`)
- **Verification:** The fixture test passes and fails with the fix reverted. `scripts/check.sh all` passes (1905 tests).
- **Committed in:** `701dd0d`

**2. [Rule 1 - Test assertion] Clean-push stderr assertion removed**
- **Found during:** Task 1
- **Issue:** The draft asserted `wsx pre-push: no personal path in 1 checked ref` on the clean push. The guard prints nothing on success, so the assertion could never hold.
- **Fix:** The control asserts the push's exit 0 and the remote ref equal to the branch tip.
- **Committed in:** `72a4de2`

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 test assertion)
**Impact on plan:** The fixture fix was needed for the plan's gsd-core and gsd-pi shapes and changes nothing for existing `develop` presets. No production code changed.

## Issues Encountered

None beyond the deviations.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- INIT-04's disposable-repository half is covered end to end. The real-repo read-only evidence (D-18) remains a separate plan.
- Ready for 12-10.

## Verification

- `scripts/check.sh test -E 'test(=init_flows::fork_layout_end_to_end)'`: pass
- `scripts/check.sh test -E 'test(=init_flows::single_remote_end_to_end)'`: pass
- `scripts/check.sh test -E 'test(=init_flows::apply_commit_is_signed)'`: pass
- `scripts/check.sh test -E 'test(=fixture::named_integration_branch_is_the_base_default)'`: pass
- `scripts/check.sh all`: exit 0, 1905 passed, 27 skipped

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*

## Self-Check: PASSED
