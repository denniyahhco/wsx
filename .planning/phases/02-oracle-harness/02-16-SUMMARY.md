---
phase: 02-oracle-harness
plan: "16"
subsystem: testing
tags: [rust, nextest, oracle]
requires:
  - phase: 02-15
    provides: Registered scenario checks
provides:
  - Require a fresh backup for each forced cut
key-files:
  created: []
  modified: ['tests/harness/cut.rs', 'tests/harness/outcome.rs']
requirements-completed: [HARN-03]
completed: 2026-12-14
---

# 02-16 · Require a fresh backup for each forced cut

[Issue #86](https://github.com/denniyahhco/wsx/issues/86) covers this HARN-03 gap.

## RED

`2def270` added the failing tests. The real cut created a second backup, but the matcher expected only the earlier name. With no creation the comparator returned an empty list instead of RefSet. A valid suffix collision returned RefSet instead of an empty list. Each RED target in the test commit ran individually and exited 100 on the original implementation. GSD returned `RED_EVIDENCE_OK` for each JUnit report. Inspection confirmed the expected assertion failed after setup. Logs, XML and JSON remain ignored under `.gsd/tdd-evidence/02-16/`.

## GREEN

`f91ab45` implements the fix. Exact names are reserved before matching. A stamp consumes one previously absent name. The collision test accepts -2 and rejects a missing or moved old ref, a wrong new tip, an extra ref and reuse of an exact name in either order. The real cut and its no-force counterpart use the same old backup.

Each of these exact nextest filters ran one passing test through `scripts/check.sh test -E` on the integrated source.

- `cut::force_keeps_discarded_commits::rust`
- `outcome::rust_refs_require_a_new_stamped_backup`
- `outcome::rust_refs_compare_stamped_backup_collisions`
- `outcome::rust_refs_match_a_stamped_ref_name`
- `outcome::rust_refs_replace_the_listed_entry_of_their_name`
- `cut::backup::tests::a_taken_name_gets_the_next_suffix`

## Verification

Integrated source `e0c0905944734796ed1b9df8cb53a7e102f903ae`. The host gate `scripts/check.sh all` and pinned `scripts/check-in-container.sh test` each exited 0 with 1,824 passed and 27 skipped. Host `scripts/check.sh deps` and `cargo machete` exited 0. No production or vendored files changed.

## Self-Check: PASSED

The commits and modified files were verified. The two plans shared one integrated wave gate.
