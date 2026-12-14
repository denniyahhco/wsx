---
phase: 01-development-foundation
verified: 2026-12-14T20:27:45Z
status: passed
score: 23/23 declared artifacts verified; 96/96 focused tests passed; Dependabot UAT passed
covered_files: [".config/nextest.toml", ".devcontainer/Dockerfile", ".devcontainer/devcontainer.json", ".gitconfig", ".github/dependabot.yml", ".github/workflows/ci.yml", ".github/workflows/deny.yml", ".gitignore", ".planning/phases/01-development-foundation/01-01-PLAN.md", ".planning/phases/01-development-foundation/01-01-SUMMARY.md", ".planning/phases/01-development-foundation/01-02-PLAN.md", ".planning/phases/01-development-foundation/01-02-SUMMARY.md", ".planning/phases/01-development-foundation/01-03-PLAN.md", ".planning/phases/01-development-foundation/01-03-SUMMARY.md", ".planning/phases/01-development-foundation/01-04-PLAN.md", ".planning/phases/01-development-foundation/01-04-SUMMARY.md", ".planning/phases/01-development-foundation/01-05-PLAN.md", ".planning/phases/01-development-foundation/01-05-SUMMARY.md", ".planning/phases/01-development-foundation/01-06-PLAN.md", ".planning/phases/01-development-foundation/01-06-SUMMARY.md", ".planning/phases/01-development-foundation/01-07-PLAN.md", ".planning/phases/01-development-foundation/01-07-SUMMARY.md", "CLAUDE.md", "CONTRIBUTING.md", "Cargo.lock", "Cargo.toml", "clippy.toml", "deny.toml", "rust-toolchain.toml", "scripts/assert-image-parity.sh", "scripts/check-in-container.sh", "scripts/check.sh", "scripts/install-tools.sh", "scripts/setup-repo.sh", "scripts/workspace/cut-pr-branch.sh", "src/cli/commands.rs", "src/cli/mod.rs", "src/exit.rs", "src/main.rs", "tests/cli.rs", "tests/fixtures/env-ban/Cargo.lock", "tests/fixtures/env-ban/Cargo.toml", "tests/fixtures/env-ban/src/main.rs", "tests/gate.rs", "tests/gate_controls.rs", "tests/image_parity.rs", "tests/repo_policy.rs", "tests/setup_repo.rs"]
covered_digest: "v4:sha256:0e29b4df101dd98a72f8e082ecc7c5d8a8df3ad081cb4daff6973f40b851840d"
behavior_unverified: 0
overrides_applied: 1
overrides:
  - must_have: "The owner's checkout has a fail-closed Gitleaks pre-commit hook"
    reason: "Accepted risk AR-02 uses the owner's global hook for this checkout. Fresh clones can register the repository hook with setup-repo.sh all."
    accepted_by: "owner (01-SECURITY.md AR-02)"
    accepted_at: "2026-10-22"
---

# Phase 01 Development Foundation Verification

The report covers `dce9f1d967ddd15218993a7a7c3b3aecdc36fac8` as of 2026-12-14T20:27:45Z. The repository owner completed the Dependabot UAT on December 14.

Phase 01 builds, tests, and enforces the workspace gates on the host, in the pinned container, and in CI. Each supply-chain scanner must refuse its failing control.

All seven plans have summaries. GSD routed directly to verification because `src/main.rs` and `tests/cli.rs` changed after the prior fingerprint. The entry point now delegates to the shared CLI. The focused tests exercised the normal binary, its version output and usage failures, and the foundation's gate, policy, and negative-control tests. The prior signed-commit and tag proof and the owner's Phase 01 publication approval remain historical evidence in the [prior report](https://github.com/denniyahhco/wsx/blob/9cf1fbb/.planning/phases/01-development-foundation/01-VERIFICATION.md) and [UAT](01-UAT.md).

## Current evidence

| Check | Result |
|---|---|
| Focused host suite | `scripts/check.sh test -E 'binary(cli) \| binary(gate) \| binary(gate_controls) \| binary(image_parity) \| binary(repo_policy) \| binary(setup_repo)'` exited 0 with 96 passed and zero skipped. Covers missing tools, the no-match filter, both Clippy environment-mutation controls, the linked-worktree mount argument checks, image drift, and Git policy. |
| Focused pinned-container suite | `scripts/check-in-container.sh test` with the same filter exited 0 with 96 passed and zero skipped in the pinned image. |
| Full native suite | Formatting and Clippy passed. The 420-second command bound expired during Nextest. Eleven ownership tests encountered `newuidmap: Operation not permitted` in the sandbox. All eleven passed when rerun on the same checkout outside the sandbox. |
| Full local container suite | Formatting and Clippy passed. The command reached its 480-second bound during Nextest and exited 124. The remaining test container was stopped. The hosted suite above completed on the same commit. |
| Hosted suite on the workspace commit | [Test, Clippy, and Format](https://github.com/denniyahhco/wsx/actions/runs/49372639070) passed. Test logged rustc 1.99.1, pinned-image parity across four jobs, 1,820 passed and 27 skipped. The [advisory scan](https://github.com/denniyahhco/wsx/actions/runs/49372639172) passed. |
| Integration PR and rules | [PR #85 CI](https://github.com/denniyahhco/wsx/actions/runs/49365494286) passed Format, Clippy, and Test on `68ad1d9860ea5b0bc345fd4814722f3644db966f`. GitHub branch rules for both `develop` and `main` require these checks and strict up-to-date status. |
| Project dependency and parity checks | `scripts/check.sh deps`, `cargo machete`, and `scripts/assert-image-parity.sh` exited 0. ShellCheck passed on the five foundation scripts. |
| Gitleaks behavior | A clean commit passed in an isolated repository. The tracked setup script registered Gitleaks. A generated fixture was refused with exit 1 and an unchanged HEAD. The same staged fixture committed after disabling only the registered hook. The scratch repository was removed. |
| Advisory scanner behavior | The documented dependency checker refused the isolated `smallvec = "=1.6.0"` fixture with RUSTSEC-2021-0003. Bans, licenses, and sources passed. Removing the dependency from the same fixture gave exit 0. The scratch crate was removed. |
| Git policy and safeguards | `scripts/setup-repo.sh check` confirmed all ten local policy keys. The checkout lists the global pre-commit hook, consistent with [AR-02](01-SECURITY.md). The security register has zero threats at the blocking threshold. The TDD review query passed with zero applicable plans. |
| Dependabot | The `main` config schedules weekly grouped updates to `develop` for all three ecosystems. The owner confirmed that GitHub Actions and Dev Containers jobs ran on December 12, found no updates, and opened no PRs. [PR #80](https://github.com/denniyahhco/wsx/pull/80) confirms the grouped Docker update to `develop`. |

## Artifacts and requirements

GSD verified all 23 declared artifacts. Plan 01-07 declares no artifacts. Four literal key-link misses have direct evidence. The dependency gate invokes the install script's version check, the scratch repository registered and exercised the config-backed hook, the policy-copy tests cover the approved replacement for `include.path`, and GitHub returned the required checks on both branches.

| Requirements | Evidence |
|---|---|
| DEV-01, DEV-02, DEV-06, HARN-04 | Native foundation tests, the current-head CI run, image parity, and the test and Clippy controls. The original real linked-worktree container invocation is historical evidence. |
| DEV-03, DEV-04, DEV-05 | `CLAUDE.md`, `CONTRIBUTING.md`, the policy-copy tests, and the recorded SSH signing controls from the original verification. |
| SUP-01, SUP-03, SUP-04, SUP-05 | The committed lockfile, pinned workflow actions and tool versions, current dependency check, and the isolated scanner controls. |
| SUP-02 | Configuration verified. The owner confirmed no-update behavior and GitHub confirmed the grouped Docker PR. See [UAT test 2](01-UAT.md#2-dependabot-behaviour). |
| REL-04 | Current CI records and live strict required-check rules for `develop` and `main`. |
