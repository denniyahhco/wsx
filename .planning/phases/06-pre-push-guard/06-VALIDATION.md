---
phase: "06"
slug: "pre-push-guard"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-11-19"
---

# Phase 06 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test run by cargo-nextest via `scripts/check.sh`; scenario harness in `tests/harness` |
| **Config file** | `.config/nextest.toml`; `scripts/check.sh` always passes `--no-tests=fail` |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module::name>)'`, one test per command chained with `&&` |
| **Full suite command** | `scripts/check.sh all`; phase gate also `scripts/check-in-container.sh all` |
| **Estimated runtime** | not measured at planning |

---

## Sampling Rate

- **After every task commit:** the task's named tests, one `-E 'test(=...)'` filter each
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** Full suite must be green
- **Max feedback latency:** 06 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 06-01-01 | 01 | 1 | REQ-{XX} | T-06-01 / — | {expected secure behavior or "N/A"} | unit | `{command}` | ✅ / ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

From 06-RESEARCH.md § Validation Architecture (planner maps these to tasks):

- [ ] New harness scenarios: add-then-remove in one range, rename into and out of a personal path (two), `diff.relative` cannot hide a path, delete/tag-peel/non-commit
- [ ] Ref-line grammar unit tests in the guard input module (spaces in local ref, empty input, malformed line, 64-hex oids)
- [ ] GUARD-03 scenarios: unfetched remote object, injected internal error, missing manifest object, unconfigured repo exits 0, each D-04 discover refusal configured/unconfigured, `WSX_SKIP=1` skips and `WSX_SKIP=0` does not
- [ ] Contract tests gain a pre-push arm (schema pin, kinds documented, no-agent-files run)
- [ ] Real-push test adapter (wrapper script recording wsx's own exit code under `git push --dry-run`)
- [ ] SC5 mutation run: `cargo mutants -v --file` on the guard decision module (host)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| {behavior} | REQ-{XX} | {reason} | {steps} |

*If none: "All phase behaviors have automated verification."*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 06s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** {pending / approved YYYY-MM-DD}
