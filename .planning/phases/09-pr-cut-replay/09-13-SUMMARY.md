---
phase: 09-pr-cut-replay
plan: "13"
subsystem: cut
tags: [rust, git, refs, records, nextest]
status: complete
requires: ["09-12"]
provides:
  - Stale cut record cleanup before publication
  - Version 1 record parser and Git blob contract tests
affects: ["09-15", "09-16", PRCUT-03, PRCUT-06, PRCUT-08]
tech-stack:
  added: []
  patterns: [compare-and-swap ref deletion, versioned byte parser]
key-files:
  created: []
  modified:
    - src/cut/mod.rs
    - src/cut/record.rs
    - src/cut/report.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions:
  - "Infer the record's object ID width from source-tip and require it for each remaining ID."
requirements-completed: ["PRCUT-03", "PRCUT-06"]
coverage:
  - id: D1
    description: "After replay, cut removes only stale records that block the requested name and publishes the new branch and record atomically."
    requirement: PRCUT-03
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_replaces_a_stale_record_of_the_same_name"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_deletes_a_stale_record_nested_below_the_name"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_deletes_a_stale_record_the_name_nests_below"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_leaves_unrelated_and_live_records_alone"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::a_refused_cut_leaves_a_stale_record_in_place"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_whose_publish_is_rejected_has_removed_only_the_stale_record"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::stale_nested_record::rust"
        status: pass
    human_judgment: false
  - id: D2
    description: "The cut blob parser round-trips raw names, rejects malformed lines, and reports unrecognized versions."
    verification:
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::a_written_record_parses_back"
        status: pass
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::parse_refuses_an_unknown_version"
        status: pass
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::parse_refuses_a_blob_that_is_not_a_record"
        status: pass
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::parse_refuses_a_truncated_record"
        status: pass
    human_judgment: false
  - id: D3
    description: "A recorded PR branch stays out of workspace candidate selection and its record adds no reachable commits."
    requirement: PRCUT-06
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::check_skips_a_branch_whose_cut_record_has_an_unknown_version"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_record_is_a_blob_outside_the_commit_graph"
        status: pass
    human_judgment: false
commits: 4
plan_head_before: 4016f1d2e367f23d8b80e7c963d769bc586342a0
plan_head_after: f7688691686641935684f45c45a19d07a5e4791a
actuals:
  tokens: 5370
  tasks: 2
  commits: 4
duration: 27min
completed: 2026-12-12
---

# Phase 09 Plan 13: Cut Record Summary

`wsx cut` removes stale records that block the requested PR name and publishes the branch and its new blob record together. The version 1 parser preserves raw source names and checks the format version before reading the payload.

Execution started at 2026-12-12T14:51:43Z in `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`.

## Accomplishments

- The cleanup checks branch liveness with the existing exact-ref reader and reuses the existing ref transaction adapter. It deletes same-name, ancestor and descendant records with their expected IDs after replay and immediately before publication.
- A replay refusal leaves the stale records in place. A publication failure after cleanup leaves the stale records deleted and the PR branch and its replacement record absent.
- JSON and the human report list the full refs removed. The Rust scenario pins the human line on stdout and the schema contract exercises a populated `stale_records_removed` field.
- The byte parser enforces the order written by the encoder, preserves C-quoted bytes, and infers the common object ID width from the source tip. It reports the unknown version bytes or the first malformed line number. The workspace-candidate fixture shows the record ref is enough to exclude the PR branch when its blob uses a different version.
- The record remains a blob. Fixture reachability through `git rev-list --all` and `git log --all` matches branches and remote refs, `git fsck --strict` exits 0, and both published refs carry the publication reason in their reflogs.

## Task commits

| Task | RED | GREEN |
| --- | --- | --- |
| Remove stale cut records before publication | `a55cefb` | `985829d` |
| Parse the record and pin its Git properties | `3a949e9` | `f768869` |

## TDD Gate Compliance

- The stale-record RED selected only `contract::cut_replaces_a_stale_record_of_the_same_name`. Nextest exited 100 at the expected success assertion because `wsx cut` exited 6 on the existing record ref. GSD returned `RED_EVIDENCE_OK`. The RED tree passed fmt and clippy.
- The parser RED selected only `cut::record::tests::a_written_record_parses_back`. Nextest exited 100 at the equality assertion because the stub returned `Malformed(1)` for a valid record. GSD returned `RED_EVIDENCE_OK`. Fmt and clippy passed with the final dead-code expectations in place.
- Combining the deletion and publication into one transaction made the nested-name test fail at the exit assertion with nextest 100 and `wsx cut` 6. The restored transaction order passed.
- Pointing the record ref at a commit made the blob assertion fail with nextest 100. The restored contract passed.
- All eight Task 1 gates and all six Task 2 gates passed. Both RED records and the control logs are accessible under `target/gsd/09-13-*`.

## Verification

- The full host gate exited 0 and ended with `==> check.sh: all OK`. Nextest reported 1,687 passed and 28 skipped. The committed GREEN diff matches the tested fingerprint. The first sandboxed run timed out at 260 seconds. The second finished with 12 failures because the sandbox denied the user-namespace setup used by the foreign-owner fixtures. A host namespace probe passed, then the full host run passed with the same source and tests. The three logs and exit codes are preserved under `target/gsd/09-13-all*`.
- Cargo machete and image parity passed. The standard dependency command could not lock the host advisory database in the sandbox. The pinned cargo-deny then passed advisories, bans, licenses, and sources offline with a worktree-local copy of that database and the repository policy.
- Graphify refreshed the worktree and indexes `remove_stale_records()` and `parse()`. The schema, dependency files, CI configuration, oracle fixtures and phase validation document have no diff.
- The tests ran on host Git 2.56.1 with isolated fixtures. The pinned-image execution and Phase 09 verifier belong to the remaining phase work.

## Deviations from Plan

- The parser RED includes an equality derive on the existing `Replayed` type in `src/cut/mod.rs` so its unit test can compare the entire record as planned. The derive only implements comparison and debug traits.
- The human-output assertion runs in the Rust-only scenario so it checks the human stdout stream. The same-name JSON test checks the deleted ref list.
- The sandbox blocked the automatic Graphify log append and the shared advisory database lock. The local graph refresh and offline dependency run completed. Hooks remained enabled and gitleaks reported no staged leaks.

## Self-Check: PASSED

The five implementation and test files exist. The four task commits are signed and reachable on `feature/phase-09`. The tested diff fingerprint and committed GREEN diff match.
