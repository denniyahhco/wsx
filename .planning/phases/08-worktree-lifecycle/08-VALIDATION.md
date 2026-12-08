---
phase: "8"
slug: "worktree-lifecycle"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-08"
---

# Phase 8 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from 08-RESEARCH.md § Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust libtest under cargo-nextest (pinned); harness binary `tests/harness/main.rs` |
| **Config file** | `scripts/check.sh` (always passes `--no-tests=fail`) |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module::name>)'` (one test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | unmeasured; measure before and after the #42 change (every in-process test re-executes once) |

---

## Sampling Rate

- **After every task commit:** the task's named tests, one `scripts/check.sh test -E 'test(=...)'` per test
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** `scripts/check.sh all` and `scripts/check-in-container.sh` green
- **Max feedback latency:** one named test run

---

## Per-Task Verification Map

Filled by the planner from 08-RESEARCH.md § Phase Requirements → Test Map; every subject test is paired with a negative control.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] #42 scrub change lands first (D-01), with its controls
- [ ] `CommandSpec` flags field + contract literal update before any command test
- [ ] Shared merge step extracted from sync with sync's suite green before and after (refactor proof)
- [ ] D-16/D-22 landed-check fixture builder reused by the landed tests; every commit with `-c maintenance.auto=false` (#43)

---

## Manual-Only Verifications

All phase behaviors have automated verification.

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency within one named test run
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
