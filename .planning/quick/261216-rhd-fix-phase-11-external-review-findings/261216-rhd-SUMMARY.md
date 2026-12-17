---
phase: quick
plan: 261216-rhd
status: complete
completed: 2026-12-16
commits: 1
plan_head_before: c7f7adc2652f9ca2611ac612527efd554455b78d
plan_head_after: 53673e7b23e9d7a0eee720f24c0069a55a4df5f2
---

# Phase 11 review remediation

[WSX #95](https://github.com/denniyahhco/wsx/issues/95) tracks the six confirmed findings. The installer creates an owner-only config lock, retains the open file through publication, and verifies its identity immediately before rename. An existing common config retains its mode. If no config exists, the published file keeps the restrictive creation mode. The identity check detects an already replaced lock. The path check and rename are separate operations.

The guard preserves Git read failures and offers record repair when it identifies a cut-record defect. Retry guidance now matches the requested install or uninstall action. The guide covers detached-HEAD config errors, first-commit unstaging and the scope of the common-config lock.

## Verification

Logs are under `target/gsd/phase-11-external-review/`.

- Baseline controls reproduced a `0644` lock for a `0600` config under umask `022` and publication of a substituted lock. The regression verifies private lock permissions, refusal after lock replacement, and preservation of both the live config and the replacement lock.
- Four focused scenarios passed on native Git 2.56.1. They covered the lock transaction, detached-HEAD validation, cut-record inspection and first-commit recovery. The installed hook was exercised with injected errors in both Git read commands, and the normal run used the same valid cut record.
- The pinned CI image with Git 2.56.0 passed formatting, Clippy and all 1,838 enabled tests. The run reported 27 skips.
- The accepted stock Git 2.55.0 image produced both expected cut-ref diagnostics. This probe exercised Git directly. The four WSX scenarios ran on 2.56.x.
- The actual Husky 9.1.7 compatibility scenario passed. Cargo dependency checks, cargo-machete and Git diff checks passed.

The review's optional harness coverage observations and unverified concurrency hypothesis did not drive code changes. The fix is local. A fresh independent external review and publication are pending.
