---
phase: quick
quick_id: 261216-kzb
verified: 2026-12-16T20:23:39Z
status: passed
score: 3/3
verified_head: 24b87efc0db25f610413fdb2ac24815f7144513a
covered_files:
  - .planning/quick/261216-kzb-fix-wsx-93-and-92-and-validate/261216-kzb-PLAN.md
  - .planning/quick/261216-kzb-fix-wsx-93-and-92-and-validate/261216-kzb-SUMMARY.md
  - src/git/config.rs
  - tests/harness/contract.rs
  - tests/harness/install_hooks.rs
covered_digest: "v4:sha256:278f40dc39e6729fdeead20d9c591fa6f9e536dc73e7192ef242005e761eb121"
behavior_unverified: 0
overrides_applied: 0
---

# Quick task 261216-kzb verification

The scoped repair for WSX #93 and #92 passed on `24b87efc0db25f610413fdb2ac24815f7144513a`.

## Observable behavior

| Must-have | Result | Evidence |
| --- | --- | --- |
| Root and nested main-worktree installs, no-op reinstalls, and uninstalls | Verified | `registration_from_nested_main_worktree` invokes the built CLI and uses real Git to read the four installed records. Its no-op assertion checks config state and the removal assertion checks the reserved keys and other local records. With the original installer and the new test, `nested-red.log` records four ownership conflicts at `work/sub/deep` on the repository's own `file:.git/config` and exit 100. The fixed selector passed on both Git versions and in the verifier's direct harness rerun. |
| Canonical common config, Git-native locking, operation order, and refusal of genuine foreign origins | Verified | Git's version guard precedes the common-directory query. `register_hooks` follows Git's config symlink rules and acquires the native lock before reading or classifying reserved records. Relative origins are resolved from the directory Git reports through `rev-parse --show-prefix`, within the original invocation environment, before canonical identity comparison. Absolute origins follow the existing identity check. The nested include control confirms refusal and unchanged file state for both install and uninstall. The exact ownership, transaction, and old-Git refusal controls passed. |
| Verified npm Husky 9.1.7 initializes and runs both hook families | Verified | The provisioned tarball matches its SHA-512 sidecar and its extracted manifest names `husky` version `9.1.7` with `bin.husky` set to `bin.js`. The original run beside the tarball exited 101 at the string-valued `bin` assertion before init. The fixed test retains the checksum, initializer, executable hook stub, and dispatcher byte checks. The exact runtime log records both user and WSX pre-commit and pre-push markers. Removing the user pre-commit stub removes its marker while the WSX marker remains. The verifier independently reran the exact test with the provisioned release and observed the same result. |

The installer regression is wired through `Lab::run`, `CARGO_BIN_EXE_wsx`, `install_hooks_here`, and `Git::register_hooks`. GSD's artifact check passed for both test files. Its static link check looks for a source reference to the integration test file. The subprocess path was traced manually and exercised by the real Git regression.

## Recorded gates

Raw final-candidate outputs, exit files, and head records are under `target/gsd/quick-261216-kzb/`.

| Gate | Result | Evidence |
| --- | --- | --- |
| Exact host selectors on Git 2.56.1 | 18 passed | `host-selectors.tsv`, `host-git-identity.log`, and one log per selector. Each invocation ran exactly one test with `--no-tests=fail`. |
| Exact stock Git 2.55.0 selectors | 12 passed | `floor/results.tsv`, one log per selector, and `floor/git-identity.log`. The fingerprint matches the earlier stock build. |
| Actual Husky selector | Exit 0 | `husky-actual-final.exit`, `husky-actual-final.log`, and `husky-integrity.log`. The operator's failing control remains beside the tarball in `/tmp/wsx-phase11-husky.3ScpfE8X/`. |
| Full host `scripts/check.sh all` | Exit 0, 1,838 passed and 27 skipped | `host-outside.exit` and `host-outside.log`. The initial sandbox run exited 100 with 12 failures tied to restricted UID mappings. The exact namespace control passed outside the sandbox before the full retry passed. |
| Full pinned CI image | Exit 0, 1,838 passed and 27 skipped | `container.exit` and `container.log`. The Mac runner hostname failed to resolve, so the documented local fallback ran `scripts/check-in-container.sh all` using the pinned image. |
| Dependency check, cargo machete, and image parity | Exit 0 each | `deps.exit`, `machete.exit`, and `image-parity.exit`, with corresponding logs. The dependency gate used host access to acquire its existing advisory-cache lock. Image parity covered four jobs. |

## Incremental self-check

The verified code diff contains only the installer and the two harness files. `git diff --check` passed. The marker output contains generated scratch paths, refs, object IDs, and hook arguments. Raw evidence is git-ignored. Both full gates reached terminal success after the recorded host retry. Issue references appear in the signed local commits `0f12916` and `24b87ef`.

Phase 11 remains open. The operator's decisions on merge-created commits under GUARD-05 and the stock Git 2.55.0 build provenance remain pending.
