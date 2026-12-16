---
phase: quick
plan: 261216-kzb
status: complete
completed: 2026-12-16
commits: 2
plan_head_before: fa5c8d14a0345c3180771bbdc712406f2d4cfea6
plan_head_after: 24b87efc0db25f610413fdb2ac24815f7144513a
---

# Quick task 261216-kzb

- **#93** — `0f12916` resolves relative hook config origins from Git's setup directory, derived from `rev-parse --show-prefix` in the original invocation environment. Version check, common config discovery, canonical target selection, lock acquisition and classification read keep their original order. Ownership still compares canonical file identities. The original installer failed the new nested regression after passing the root control, with four false `other_origin` conflicts during nested reinstall. The fixed regression also verifies nested uninstall, no config rewrite on reinstall and continued refusal of a relative include containing a genuine foreign record.
- **#92** — `24b87ef` validates the npm manifest's `bin.husky` field. Tarball SHA-512, release identity, initializer execution and generated dispatcher checks remain in place. The actual-runtime test emits the observed user and WSX hook logs before fixture cleanup.

## Exact selectors

Logs and original exit files are under `target/gsd/quick-261216-kzb/`. Each selector ran one test with `--no-tests=fail` on host Git 2.56.1. The passing runs used the combined source tree later committed as `24b87ef`.

| Exact selector or control | Exit | Evidence |
|---|---:|---|
| `install_hooks::registration_from_nested_main_worktree` against the original installer | 100 | `nested-red.log` |
| `install_hooks::registration_from_nested_main_worktree` | 0 | `nested.log` |
| `install_hooks::registration_respects_exact_keys_and_origins` | 0 | `origins.log` |
| `install_hooks::registration_serializes_and_rolls_back` | 0 | `transaction.log` |
| `contract::installed_hooks_coexist_with_relative_husky_hooks`, fixture dispatch | 0 | `husky-fixture.log` |
| `contract::installed_hooks_coexist_with_relative_husky_hooks`, registry Husky 9.1.7 and Node v26.15.0 | 0 | `husky-actual.log` |

The actual run used `WSX_PHASE11_HUSKY_DIR=/tmp/wsx-phase11-husky.3ScpfE8X` and `NEXTEST_SUCCESS_OUTPUT=final`. Both marker families show ordinary pre-commit and pre-push execution. With the user pre-commit stub removed, only the WSX marker appears for the final commit. The operator's original control beside the tarball exits 101 at the manifest assertion before init. The original sidecar passed a separate SHA-512 check.

## Incremental self-check

The code diff stays within the plan and `git diff --check` passes. Both signed commits passed the configured Gitleaks hook and have good signatures. The runtime output contains generated fixture paths and object IDs. Exact selectors compiled and ran on the host. Full and pinned-image checks are tracked by the quick task's scoped validation. Both operator decisions remain open. No external updates were performed.
