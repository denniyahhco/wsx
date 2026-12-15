---
phase: 02-oracle-harness
plan: "17"
subsystem: testing
tags: [rust, nextest, oracle]
requires:
  - phase: 02-15
    provides: Registered scenario checks
provides:
  - Reject Rust-only writes in regression refusals
key-files:
  created: []
  modified: ['tests/harness/scenario.rs']
requirements-completed: [HARN-03]
completed: 2026-12-14
---

# 02-17 · Reject Rust-only writes in regression refusals

[Issue #87](https://github.com/denniyahhco/wsx/issues/87) covers this HARN-03 gap.

## RED

`9a61994` added the failing tests. The validator returned Ok(()) for a Rust-only write in both Subject and Control(1). The expected error in each case was RegressionNotARefusal with the corresponding case index. Each RED target in the test commit ran individually and exited 100 on the original implementation. GSD returned `RED_EVIDENCE_OK` for each JUnit report. Inspection confirmed the expected assertion failed after setup. Logs, XML and JSON remain ignored under `.gsd/tdd-evidence/02-17/`.

## GREEN

`258cea9` implements the fix. An explicit regression outcome must satisfy is_refusal and have an empty Rust ref overlay. The same shared write fails and removing the write passes. The counterpart test checks both enablement states. Fixed and parity cases retain their original side-specific targets.

The first full run at `258cea9` exposed a second use of the overlay in `enabled_refusal`. The synthetic subject and counterpart inherited a successful sync record. Both diagnostic tests below exited 100 with extra RegressionNotARefusal errors. GSD accepted both RED reports. After `e0c0905` cleared only that fixture overlay, both passed with the original diagnostic assertions. The earlier full runs were stopped and replaced.

Each of these exact nextest filters ran one passing test through `scripts/check.sh test -E` on the integrated source.

- `scenario::rejects_a_regression_with_a_rust_ref_overlay`
- `scenario::rejects_a_regression_counterpart_with_a_rust_ref_overlay`
- `scenario::rejects_regression_that_is_not_a_refusal`
- `scenario::rust_refs_pass_the_rust_side`
- `scenario::rust_refs_are_not_applied_to_the_oracle_side`
- `scenario::fixed_case_differing_on_oracle_passes`
- `registry::every_scenario_is_well_formed`
- `scenario::accepts_enabled_rust_refusal_with_reason_and_disabled_without`
- `scenario::rejects_enabled_rust_refusal_without_reason`

## Verification

Integrated source `e0c0905944734796ed1b9df8cb53a7e102f903ae`. The host gate `scripts/check.sh all` and pinned `scripts/check-in-container.sh test` each exited 0 with 1,824 passed and 27 skipped. Host `scripts/check.sh deps` and `cargo machete` exited 0. No production or vendored files changed.

## Self-Check: PASSED

The commits and modified files were verified. The two plans shared one integrated wave gate.
