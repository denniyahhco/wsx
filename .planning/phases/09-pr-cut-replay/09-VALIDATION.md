---
phase: "09"
slug: "pr-cut-replay"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-10"
---

# Phase 09 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from
> `09-RESEARCH.md` § Validation Architecture; the planner fills the per-task map.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest 0.9.152 through `scripts/check.sh`; harness binary `tests/harness/main.rs`; unit tests in `src/` |
| **Config file** | `scripts/check.sh` (fixed nextest options) |
| **Quick run command** | `scripts/check.sh test -E 'test(=cut::self_test::rust)'` (one named test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | not measured |

---

## Sampling Rate

- **After every task commit:** the task's named tests, one per command, chained with `&&`
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** `scripts/check.sh all` green; `scripts/check-in-container.sh` for CI parity
- **Max feedback latency:** not measured

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|

*Filled by the planner. The requirement-to-test map it starts from is `09-RESEARCH.md` § Phase Requirements → Test Map.*

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `tests/harness/outcome.rs` — blob-aware `Tip` variant and object-type check in `observe()`
- [ ] `tests/harness/action.rs`, `rust.rs`, `oracle.rs` — `allow_dirty` on `Action::Cut`
- [ ] `src/cli/commands.rs` — optional operand and value flag in `CommandSpec`, with `tests/cli.rs` cases
- [ ] `docs/json/cut.v1.schema.json` and its `SCHEMA_PINS` row (pin the blob only when the schema is final)
- [ ] fixtures for the new scenarios (hook-installing repository, merge-driver config, failing-on-second-call signer)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Hook silencing on the minimum git (2.54) | PRCUT-02 (D-25) | Only git 2.56.1 is on the host | Run the hook scenario under git 2.54, or in the pinned container if its git is older; otherwise bring the gap to the owner |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency measured
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
