---
phase: 07-workspace-sync
plan: 09
subsystem: docs
tags: [sync, docs, exit-codes, json-schema, dead-code]
status: complete

requires:
  - phase: 07-workspace-sync
    provides: final refusal and failure prose (07-08, 07-11, 07-12)
provides:
  - docs/sync.md, the user-facing description of wsx sync
  - sync rows 0, 1 and 5 and a sync.md pointer in docs/exit-codes.md
  - the sync schema row and a sync.md pointer in docs/json/README.md
  - six dead-code reasons that no longer promise a phase-7 caller
affects: [07-10, phase 8 record work, cutover docs]

actuals:
  tokens: 4662
  tasks: 2
  commits: 2
plan_head_before: 7d957583f3ef2dd33cb8a125ecd2f837a6249529
plan_head_after: 899aae1241fb90d5d441737ff6f50c8c2960b5ca

tech-stack:
  added: []
  patterns: []

key-files:
  created: [docs/sync.md]
  modified: [docs/exit-codes.md, docs/json/README.md, tests/harness/rust.rs, src/git/reads.rs, src/git/repo.rs]

key-decisions:
  - "docs/sync.md quotes the refusal and failure prose of src/sync/report.rs and src/git/mod.rs, with names filled in as placeholders, rather than paraphrasing it"
  - "The rewrite-check paragraph follows carried_record as built: only an unrecorded sync merge past the record whose integration parent descends from the record replaces the record"

patterns-established: []

requirements-completed: [WSYNC-01, WSYNC-02, WSYNC-03, WSYNC-04]

duration: 25min
completed: 2026-12-06
---

# Phase 7 Plan 09: Document wsx sync Summary

docs/sync.md describes what sync fetches, moves, merges and records, every refusal kind and failure kind with its exit code and the fix wsx prints, the record's trust-on-first-use limit and manual override, and its limits (-c settings, ignored files, prompts and the 120 s deadline, ort and mergeOptions, commit-msg hooks, signers); the six phase-7 dead-code reasons now say no phase-7 caller exists.

## Tasks

| Task | Name | Commit |
|------|------|--------|
| 1 | docs/sync.md, exit-code rows, schema row, adapter doc wording | bfe066a |
| 2 | Retarget the phase-7 dead-code reasons | 899aae1 |

## Verification

- Task 1's verify loop passed (every refusal and failure kind, no-tags, refmap, mergeOptions, commit-msg, "record the merge"); a nonsense kind run through the same `rg -q` test was reported missing (negative control).
- `rg -c` acceptance counts: `sync.v1.schema.json` in docs/json/README.md 1; `for pre-push and sync, grafts or a shallow history` in docs/exit-codes.md 1.
- `! rg -q 'first caller in phase 7' src` passed.
- `scripts/check.sh all` exited 0 before each commit; the second run's log, target/gsd/07-09-all.log, ends `==> check.sh: all OK`.

## Deviations from Plan

None in the deliverables. The plan named repo.rs:436 for refuse_untrusted_sibling; its attribute sits at line 437. `cargo fmt` wrapped the six longer attributes over several lines.

The gate first failed on tooling, not this plan: `cargo-nextest` on PATH is a newer Homebrew build (0.9.152) than the pin (0.9.148). The bypass was a copy of the main checkout's pinned 0.9.148 binary into this worktree's gitignored `.tools/bin`, which `scripts/check.sh` puts first on PATH. The copy is kept for later gates in this worktree.

## Self-Check: PASSED

- FOUND: docs/sync.md
- FOUND: bfe066a, 899aae1 (ancestors of HEAD)
