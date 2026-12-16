---
phase: 11-commit-guard-and-hook-installation
plan: "05"
subsystem: Git hook installation
tags: [git-config, hooks, regression, HOOK-01]
requires:
  - phase: "11-03"
    provides: Common-config transaction and origin-aware ownership checks
  - phase: "11-04"
    provides: Installed-hook coexistence and Git compatibility tests
provides:
  - Exact ownership of Git hook subsections
  - Public installer lifecycle coverage for dotted pre-commit and pre-push hooks
affects: [HOOK-01, phase-11-verification]
actuals:
  tokens: 911
  tasks: 2
  commits: 3
plan_head_before: ee5fd35f99367c8b6edeeab02b8597be4c5d7392
plan_head_after: c5f9cea5ebe9064db9f482f5e4280b3e0134aa2a
commits: 3
tech-stack:
  added: []
  patterns: [Git config exact-subsection selection, real Git CLI regression]
key-files:
  created: []
  modified:
    - src/git/config.rs
    - tests/harness/install_hooks.rs
key-decisions: []
patterns-established:
  - "Check dotted user hooks through Git's hook list and local config records as well as WSX's CLI."
requirements-completed: [HOOK-01]
coverage:
  - id: "11-05-dotted-hook-ownership"
    description: "Install, reinstall and uninstall WSX beside dotted hooks for both supported events while preserving exact-name refusal."
    requirement: HOOK-01
    verification:
      - kind: integration
        ref: "tests/harness/install_hooks.rs#registration_respects_exact_keys_and_origins"
        status: pass
      - kind: integration
        ref: "tests/harness/install_hooks.rs#registration_from_nested_main_worktree"
        status: pass
      - kind: integration
        ref: "tests/harness/install_hooks.rs#registration_serializes_and_rolls_back"
        status: pass
    human_judgment: false
duration: 26min
completed: 2026-12-16
status: complete
---

# Phase 11 Plan 05 — Exact hook ownership

**WSX installs and removes its hooks beside independently configured dotted hook names for both events.**

Executed with `11 --auto --gaps-only` for WR-04 and [WSX #94](https://github.com/denniyahhco/wsx/issues/94). The phase verifier owns the final HOOK-01 and roadmap completion decision.

## Implementation

Git supplies the scope and origin of each key under the two reserved names. The ownership query now accepts exactly one nonempty variable component after either name, so dotted sibling subsections stay out of the existing conflict classifier. The classifier still receives arbitrary variables under each exact reserved name. Both operations continue to use the common-config transaction.

The public CLI regression checks native Git hook listings, local config records across each transition, config bytes and file identity across each no-op, and lock and candidate cleanup. Existing exact-name conflict cases exercise customized, partial, repeated and foreign-origin registrations.

## Task commits

| Task | Commits |
| --- | --- |
| 1. Close dotted pre-commit ownership gap | `e6678d2` failing regression, `8026d21` selector fix |
| 2. Exercise dotted pre-push and recheck ownership and locking | `c5f9cea` pre-push regression |

## TDD Gate Compliance

| Case | Original result | Passing control and corrected result |
| --- | --- | --- |
| `wsx-pre-commit.lint` | Nextest run `6e19a194-a9c8-405b-bdbe-885f763c3e3a` ran one target and exited 100 after the CLI exited 1 on fresh install. The stderr named the sibling's local command and event as foreign. GSD accepted the unchanged JUnit report with `RED_EVIDENCE_OK`. | The standalone pre-commit lifecycle passed before the failure. With the selector fixed the exact test passed, including the tracer recheck `99be9015-9824-4b50-a205-e503f3256d08`. |
| `wsx-pre-push.audit` | Nextest run `8cfc9e92-10ab-49ed-8ecc-906aeae7084e` ran the same target and exited 100. The scratch test excluded both pre-commit fixture calls and restored the old selector. Fresh install exited 1 on the dotted pre-push command and event. GSD accepted its JUnit report with `RED_EVIDENCE_OK`. | Standalone pre-push completed its lifecycle before the failure. The final ownership matrix passed both event cases after rebuilding from the phase worktree. |

An independent fixture seeded the four exact WSX rows before adding the dotted pre-commit hook. On the old binary, reinstall and uninstall both exited 1 with local foreign attribution and preserved the config byte for byte. Renaming the user subsection to `standalone` alone made reinstall return `already_installed` and uninstall return `uninstalled`, both exit 0. Git still listed the user hook. The JUnit records, classifier results, scratch diffs and seeded CLI output are retained in `.gsd/tdd-evidence/11-05/`.

## Acceptance evidence

The implementation and tests are tied to `c5f9cea5ebe9064db9f482f5e4280b3e0134aa2a` by `target/gsd/11-05/container-all.head` and `all.inputs`. The host harness used `/usr/bin/git` 2.56.1. That directory retains the host identity, output and original exit codes.

| Check | Result |
| --- | --- |
| `scripts/check.sh test -E 'test(=install_hooks::registration_respects_exact_keys_and_origins)'` | Exit 0. One ownership test passed with both dotted siblings and the original conflict matrix. |
| `scripts/check.sh test -E 'test(=install_hooks::registration_from_nested_main_worktree)'` | Exit 0. One nested and foreign-include test passed. |
| `scripts/check.sh test -E 'test(=install_hooks::registration_serializes_and_rolls_back)'` | Exit 0. One linked-worktree and native-writer transaction test passed. |
| Same exact ownership selector on Git 2.55.0 | Exit 0. One test passed in the pinned CI image. The existing bookworm image `sha256:4b356e56d256b8e835c7e08b2aef302cc92b7c459e5705ac36a6e6d090955f00` supplied the Git executable and helpers, each `ed0fff62c12b907f23517b7031d21fecb922db48e480b5b6445f1b63e6cd605c`. Retained under `target/gsd/11-05/git255-lane/`. |
| `scripts/check-in-container.sh all` | Exit 0. Formatting and Clippy over all targets passed, followed by 1,838 Nextest passes and 27 baseline skips in the pinned CI image on Git 2.56.0. See `target/gsd/11-05/container-all.log` and `container-all.exit`. |
| `scripts/check.sh deps`, `cargo machete`, `graphify update .` | All exited 0. Dependency verification used approved host access to take the advisory database lock. |

An independent local Codex code reviewer (`review_gap_11_05`) approved the implementation and regression signal at `c5f9cea5ebe9064db9f482f5e4280b3e0134aa2a` with no findings. The reviewer checked the original RED artifacts, the rename-only controls and all three exact host runs. Separate CLI tests reproduced successful coexistence on both events and foreign refusal with unchanged config for an arbitrary variable under the exact reserved name.

## Execution notes

The scratch control shared a Cargo target directory with the phase worktree. The first follow-up reused the scratch binary and failed against the old selector. Its log is retained as `target/gsd/11-05/stale-scratch-binary.log`. The executor cleaned the WSX package build artifacts, rebuilt from the pinned phase worktree and obtained the passing evidence above.

The sandbox full run exited 100 after 1,826 tests passed and 12 failed on ownership fixture setup. All 12 passed individually with normal host UID mapping, recorded in `target/gsd/11-05/host-fixture-controls.tsv`. The pinned CI run supplied the complete acceptance gate.

## Issues Encountered

None

## Self-Check: PASSED

All three signed task commits are reachable, both tracked implementation files exist, and the full and focused check evidence was checked against the final implementation revision.
