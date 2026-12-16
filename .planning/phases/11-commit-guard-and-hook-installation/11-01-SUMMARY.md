---
phase: 11-commit-guard-and-hook-installation
plan: "01"
subsystem: cli
tags: [git-config-hooks, pre-commit, install-hooks, json-schema, git-version-floor]
status: complete

requires:
  - phase: 10.1-git-compatibility-by-command
    provides: Git::ensure_version cached 2.55 floor shared by every command
provides:
  - wsx install-hooks [--uninstall] registering hook.wsx-pre-commit and hook.wsx-pre-push in the common config under git's config lock
  - wsx pre-commit refusing direct commits on wsx.protectedBranches with staged changes preserved
  - pre-commit.v1 and install-hooks.v1 JSON schemas, pinned
  - pre-effect version refusal pinned for both installer forms
affects: [11-02, 11-03, 11-04]

actuals:
  tokens: 28700
  tasks: 3
  commits: 6
plan_head_before: 9d80bb624f6195030db99ef7536777cab1ba2319
plan_head_after: 531a2019bbd6f4e1b538de57d1e585ff9526a1ba

tech-stack:
  added: []
  patterns:
    - "Installer transaction: floor, rev-parse --git-common-dir, exclusive <config>.lock, classify, private candidate edited by git config --file --no-includes, one lock-to-target rename"
    - "Value-presence config reads (ConfigRead::protected_branch_values) beside the collapsed values API"

key-files:
  created:
    - src/guard/pre_commit.rs
    - docs/json/pre-commit.v1.schema.json
    - docs/json/install-hooks.v1.schema.json
    - tests/harness/hooks.rs
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/git/config.rs
    - src/git/mod.rs
    - src/guard/mod.rs
    - src/model/mod.rs
    - src/exit.rs
    - docs/exit-codes.md
    - docs/json/README.md
    - tests/harness/contract.rs
    - tests/harness/action.rs
    - tests/harness/oracle.rs
    - tests/harness/rust.rs
    - tests/harness/registry.rs
    - tests/harness/main.rs
    - tests/cli.rs

key-decisions:
  - "install-hooks reports a registration conflict and a held config lock as exit-1 refusals (outcome refused, refusal.kind conflict|locked); I/O and Git failures use the standard failure envelope"
  - "A conflicting record is named by key, scope and origin only; the schema forbids a value field so config values never reach JSON"
  - "pre-commit v1 already carries the personal_paths outcome (protected false, at least one path) so 11-02 adds runtime cases without a schema bump"
  - "Task 3 needed no production change: the shared cached floor already refuses both installer forms first; proven by three temporary installer-only mutations"

patterns-established:
  - "Pre-effect controls: recursive (mode, bytes) inventory of repo and linked worktree plus porcelain status under GIT_OPTIONAL_LOCKS=0, compared before and after"

requirements-completed: [GUARD-05, HOOK-01, HOOK-02, HOOK-03]

duration: 58min
completed: 2026-12-16
---

# Phase 11 Plan 01: Commit Guard and Hook Installation Summary

`wsx install-hooks [--uninstall]` registers both config hooks in the common config under git's own lock. An ordinary `git commit` on a protected branch then runs `wsx pre-commit` and is refused with its staged changes intact. Both commands have pinned v1 JSON schemas, and both installer forms refuse on Git below 2.55 before running anything other than `git --version`.

## Resume note

This plan ran in two executor sessions. The first session committed Task 1 (975f43e RED, 96e5d36 GREEN) and left Task 2 uncommitted: the two schema files plus a 128-line strictness test in `tests/harness/contract.rs`. The second session checked that both Task 1 commits exist and did not redo them. It kept that work after review against the emitted objects, then finished Task 2 (pins, index entries) and Task 3. It also fixed a full-gate regression from Task 1 (see Deviations).

## Registration and CLI contract

- Records: `hook.wsx-pre-commit.command = wsx pre-commit`, `hook.wsx-pre-commit.event = pre-commit`, `hook.wsx-pre-push.command = wsx pre-push`, `hook.wsx-pre-push.event = pre-push`. All four are written or removed together.
- State machine: absent, exact or conflict. Install on exact and uninstall on absent write nothing.
- pre-commit JSON outcomes: `allowed` (exit 0), `protected_branch` (exit 1, `paths` empty) and `personal_paths` (exit 1, at least one path, 11-02). Failures use exits 2-6, for example `protected_branches_invalid` exit 4.
- install-hooks JSON outcomes: `installed`, `already_installed`, `uninstalled` and `not_installed` (exit 0), and `refused` with `refusal.kind` `conflict|locked` (exit 1). Failures use exits 2-6.
- Pins: `("pre-commit", 1, "250967a46f27adc47692562ba9ea1f3e2e1f63d3")`, `("install-hooks", 1, "6ceebded78e25088135ed9b06f5730305acad7c7")`. No earlier schema or pin changed.

## Task Commits

1. **Task 1: Install both hooks and refuse a real protected commit**: `975f43e` (test RED), `96e5d36` (feat GREEN). These were committed in the earlier session.
2. **Task 2: Pin the public command responses and versioned contract**: `d737f23` (test), `e48e66c` (feat GREEN)
3. **Task 3: Pin pre-effect refusal for both installer forms**: `68ca0d6` (test; RED proven by mutation)
4. **Deviation fix: IF-02 no-agent-files runs for the new commands**: `531a201` (test)

## TDD Evidence

- **Task 1 RED:** `contract::installed_hook_refuses_a_protected_commit` exited 100. `wsx install-hooks` returned exit 2 (unknown command) at the install step. Classifier result: `RED_EVIDENCE_OK`. The assessment found no build or fixture fault.
- **Task 2 RED:** `contract::every_command_has_a_pinned_schema` exited 100 at 16:32:07Z against 96e5d36 with four gaps: no schema file and no pin for each of the two new commands. Classifier result: `RED_EVIDENCE_OK target_test_failed`. The target ran and failed on its planned coverage assertion. GREEN: `every_command_output_matches_its_schema`, `every_command_has_a_pinned_schema` and `hook_command_schemas_reject_off_contract_objects` all pass. The seven pre-commit and six install-hooks off-contract mutations, including a leaked config value, are all rejected.
- **Task 3 RED (mutation):** the selector was already green because the installer reuses the shared floor. Three temporary installer-only mutations in `install_hooks_here` were each run and then reverted with `git checkout -- src/cli/mod.rs`:
  - A. A raw `git rev-parse --path-format=absolute --git-common-dir` before `register_hooks` fails the call-log assertion: `"rev-parse ...\n--version\n" != "--version\n"`. Exit 100, classifier `RED_EVIDENCE_OK`.
  - B. Creating `.git/config.lock` before `register_hooks`, with no Git child, passes the exit, kind, version and call-log checks but fails the before/after control ("changed the repository"). Exit 100, classifier `RED_EVIDENCE_OK`.
  - C. An uninstall-only early Git child fails the call-log assertion for `install-hooks --uninstall`. Exit 100.
  - After the reverts, `git diff --quiet src/` passed, and the exact selector passes on the unmutated candidate.
- The evidence records are under `.gsd/tdd-evidence/11-01/`, which git ignores. This SUMMARY is the durable record.

## Verification

| Command | Exit |
|---|---|
| `scripts/check.sh test -E 'test(=contract::every_command_output_matches_its_schema)'` | 0 |
| `scripts/check.sh test -E 'test(=contract::every_command_has_a_pinned_schema)'` | 0 |
| `scripts/check.sh test -E 'test(=contract::hook_command_schemas_reject_off_contract_objects)'` | 0 |
| `scripts/check.sh test -E 'test(=git_compatibility_refuses_before_effects)'` | 0 |
| `scripts/check.sh all` (fmt, clippy, test: 1829 passed, 27 skipped) | 0 |

- Test lane: host, not the container. rustc 1.99.1 (58cf8f9c3 2026-10-13), cargo-nextest 0.9.148, Git `/usr/bin/git` 2.56.1. The old-version lane is the probe wrapper reporting `git version 2.54.0.vendor.1`. Real Git 2.55.0 and the container lane were not run for this plan. They are unverified here and belong to 11-04's runtime lanes.
- Pre-effect snapshots: the tests compare the inventories of `repo/` (including `.git`: config, locks, hooks, HEAD, index, refs, `worktrees/linked`) and `linked/`, plus porcelain status of both. The comparison runs with no registration and with a real one, from both worktrees. The supported lane's first Git call after `--version` is `rev-parse --path-format=absolute --git-common-dir`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The full gate failed four IF-02 registry tests after Task 1**
- **Found during:** wave verification (`scripts/check.sh all`, first run exit 100: 1823 passed, 4 failed)
- **Issue:** `registry::every_command_runs_in_a_repo_without_agent_files` and its three controls named `pre-commit` and `install-hooks` as missing an enabled no-agent-files run (IF-02, D-15).
- **Attribution:** introduced by `96e5d36` (Task 1 GREEN, this plan, earlier executor session; author Dennis Kim with Claude Opus 5.5 co-author). The missed safeguard: Task 1 ran only its own selector, not `scripts/check.sh all`, before committing. The commit is unpushed and inside this plan, so no GitHub issue was filed.
- **Fix:** added harness actions `PreCommit` and `InstallHooks` (argv mapping, oracle `NotImplemented`) and the module `tests/harness/hooks.rs` with two Rust-only no-GSD scenarios, each with a devflow counterpart. `pre_commit_no_gsd_repo` exits 0 on `feature/hook-probe`, a branch that stays unprotected under 11-02's defaults. `install_hooks_no_gsd_repo` expects exactly the four config records added.
- **Files modified:** tests/harness/{action,oracle,rust,registry,main,hooks}.rs
- **Commit:** 531a201

**2. [Process] Task 3 mutations ran in place, not in a scratch checkout**
- The plan prefers scratch checkouts for mutations. Each mutation touched only `src/cli/mod.rs`, was reverted with a file-scoped `git checkout --`, and `git diff --quiet src/` confirmed the revert before the green rerun and before the commit.

## Known Stubs

None. The pre-commit `personal_paths` outcome is in the v1 schema contract by design. Its runtime case arrives with 11-02, as the plan specifies.

## Threat Flags

None. All new surface (config lock, common-config write, version floor, diagnostics without config values) is covered by T-11-01 to T-11-03.

## Self-Check: PASSED

- Files present: docs/json/pre-commit.v1.schema.json, docs/json/install-hooks.v1.schema.json, tests/harness/hooks.rs, src/guard/pre_commit.rs
- Commits present on HEAD: 975f43e, 96e5d36, d737f23, e48e66c, 68ca0d6, 531a201
