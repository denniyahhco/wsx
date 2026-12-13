---
phase: "10"
slug: "pr-cut-refusal-gates"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-13"
---

# Phase 10 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from
> `10-RESEARCH.md` § Validation Architecture; the planner fills the per-task map.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest 0.9.148 (pinned in `scripts/install-tools.sh`) through `scripts/check.sh`; harness binary `tests/harness/main.rs`; unit tests in `src/`; `tests/cli.rs` |
| **Config file** | `.config/nextest.toml`; `scripts/check.sh` (fixed nextest options, `--no-tests=fail`) |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module::name>)'` (one named test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | ~600 seconds for the full suite (Phase 9 recorded 592 s on the host and 578 s in the image) |

---

## Sampling Rate

- **After every task commit:** that task's named tests, one `scripts/check.sh test -E 'test(=…)'` per test, chained with `&&`
- **After every plan wave:** `scripts/check.sh test -E 'test(/cut/)'` and `scripts/check.sh clippy`
- **Before `/gsd-verify-work`:** `scripts/check.sh all`, `scripts/check.sh deps` and `scripts/check-in-container.sh` green
- **Max feedback latency:** 120 seconds per task-level command

---

## Per-Task Verification Map

The planner fills this map from the plans. Seeded from RESEARCH § Phase Requirements → Test Map:

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| TBD | TBD | TBD | PRCUT-04 | — | A re-introduced quoted personal path refuses; the target ref is unchanged | harness | `scripts/check.sh test -E 'test(=cut::audit_catches_reintroduced_personal_path::rust)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | PRCUT-05 | — | Scoped plus unscoped refuses, naming the left-out commit | harness | `scripts/check.sh test -E 'test(=cut::scoped_and_unscoped_commits::rust)'` | ✅ | ⬜ pending |
| TBD | TBD | TBD | PRCUT-05 | — | A reverted upstream change is a gap; a landed one is accounted for | unit | `scripts/check.sh test -E 'test(=git::merge::tests::trial_pick_reverted_change_is_a_gap)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | PRCUT-05 | — | An unexplained path refuses; a base-side rename of a touched file is explained (D-15) | harness | `scripts/check.sh test -E 'test(=cut::unexplained_path_refuses::rust)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | PRCUT-08 | — | A recorded re-cut replaces with no backup; one commit on top refuses | harness | `scripts/check.sh test -E 'test(=cut::recut_replaces_the_recorded_result::rust)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | PRCUT-08 | — | `--force` prints the discards and keeps a backup at the old tip | harness | `scripts/check.sh test -E 'test(=cut::force_keeps_discarded_commits::rust)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | PRCUT-09 | — | An undeclared workspace path refuses before the fetch; the control declares it `shared` | harness | `scripts/check.sh test -E 'test(=cut::undeclared_workspace_path_refuses_first::rust)'` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | PRCUT-09 | — | Gate B direct-only: an entry from a landed feature refuses; the same entry committed directly passes (D-13) | harness/contract | TBD by planner | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `docs/json/cut.v2.schema.json`, the `SCHEMA_PINS` entry and `schema_version: 2` (D-16)
- [ ] Harness: `Action::Cut { force, allow_incomplete }`, the oracle `not_implemented` mapping, `wsx_argv` flags and a backup ref-name placeholder
- [ ] `RefUpdate::Update` with a unit test of the emitted line
- [ ] Manifest `shared` entry parsing (D-11) before the Gate A/B tasks; fixtures declare `shared` only in the scenarios that need it

---

## Manual-Only Verifications

All phase behaviors have automated verification.

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
