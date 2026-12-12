---
phase: 09-pr-cut-replay
plan: 01
subsystem: testing
tags: [cut, harness, git, tdd]
status: complete
requires: []
provides:
  - Blob-valued ref observation and exact ordered blob expectations
  - Cut action support for --allow-dirty in the Rust adapter
affects: [PRCUT-03, PRCUT-06, "09-03", "09-05"]
tech-stack:
  added: []
  patterns: [blob record expectations with ref and object ID tokens]
key-files:
  created: []
  modified:
    - tests/harness/action.rs
    - tests/harness/cut.rs
    - tests/harness/oracle.rs
    - tests/harness/outcome.rs
    - tests/harness/registry.rs
    - tests/harness/rust.rs
    - tests/harness/scenario.rs
    - tests/harness/signing.rs
key-decisions:
  - "Denniyahh chose close-out-manually at the safe-resume gate (DevFlow 18f04b4a8f5569b1)."
  - "Denniyahh authorized local regression attribution and repair (DevFlow 18f64fcb97e15bb8)."
requirements-completed: ["PRCUT-03", "PRCUT-06"]
coverage:
  - id: D1
    description: "Observe blob refs and compare ordered record lines, substitutions, and mismatches."
    requirement: PRCUT-03
    verification:
      - kind: integration
        ref: "tests/harness/outcome.rs#outcome::observe_reads_a_ref_that_points_at_a_blob"
        status: pass
      - kind: integration
        ref: "tests/harness/outcome.rs#outcome::rust_refs_accept_a_blob_with_the_expected_lines"
        status: pass
      - kind: integration
        ref: "tests/harness/outcome.rs#outcome::rust_refs_report_a_blob_where_a_commit_is_expected"
        status: pass
    human_judgment: false
  - id: D2
    description: "The Rust cut action adds --allow-dirty in the documented argument position."
    requirement: PRCUT-06
    verification:
      - kind: integration
        ref: "tests/harness/rust.rs#rust::every_action_maps_to_a_wsx_command"
        status: pass
    human_judgment: false
  - id: D3
    description: "The harness observes annotated tags pointing to commits on both adapters."
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::annotated_tag_is_checked::oracle"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::annotated_tag_is_checked::rust"
        status: pass
    human_judgment: false
actuals:
  tokens: 7691
  tasks: 2
  commits: 4
duration: 119min
completed: 2026-12-11
plan_head_before: c8ee4d6f10e93e69702078ffb46d68fc866c11fa
plan_head_after: a004644beb82761f5693f4c9347ac64353f6b640
---

# Phase 9 Plan 01 Summary

The harness observes blob-valued cut records and can send `--allow-dirty` from the Rust cut action. The oracle adapter reports that it has no dirty-tree override.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Task commits

| Task | Commits |
| --- | --- |
| Blob observation and comparison | `5031a9c` RED, `ee4071f` GREEN, `f9cd986` annotated-tag compatibility |
| Dirty-cut action and adapters | `a004644` |

## Verification

- GSD validated the existing observer RED as `RED_EVIDENCE_OK`. The observer failed when `git cat-file commit` read a blob.
- All nine named observer and comparator tests passed. The missing-record and wrong-line controls reported distinct fields, `RefSet` and `RefTip`.
- The three named adapter, registry, and oracle checks passed. Removing the Rust adapter's flag push produced exit 100 because the argv row returned only `cut`. Restoring the push passed.
- Both existing annotated-tag scenarios failed before the compatibility repair and passed after it. The blob and blob-versus-commit controls passed on the repaired tree.
- The final host `scripts/check.sh all` exited 0 with `==> check.sh: all OK`. Nextest reported 1,544 passed and 41 skipped. The logs are under `target/gsd/`.
- The sandbox run failed on ownership fixtures because `newuidmap` could not write the namespace map. The same ownership control passed on the host, where the final full gate ran.

## Advisory self-review

The original GREEN also updated the empty snapshot fixture in `scenario.rs` and the exhaustive tip match in `signing.rs`, two paths missing from the plan inventory. The annotated-tag correction preserves previous observer behavior where the plan had assumed tags failed. Local attribution and failing evidence are in `target/gsd/09-01-annotated-tag-regression.md`. Denniyahh selected local attribution before the repair.

The diff touched the harness only. Gitleaks reported no leaks, image parity passed, and host dependency checks passed with an existing duplicate-crate warning. The pinned-image suite and phase verifier remain pending.

## Self-Check: PASSED

Both tasks are committed. The full host gate passed against their combined source tree before the commits, and both new commits passed signature verification.

## Next plan

Ready for 09-02.
