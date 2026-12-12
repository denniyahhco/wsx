---
phase: 09-pr-cut-replay
plan: 09
subsystem: cut
tags: [git, cut, scope, diagnostics, harness, tdd]
status: complete
requires:
  - phase: "09-08"
    provides: "Literal scope selection and replay from workspace history"
provides:
  - "Landed-branch guidance and workspace-history context for merge refusals"
  - "Six cut and signing scenarios enabled on the Rust adapter"
  - "Fork-layout undefined base remote pinned to exit 4 with no_such_remote"
affects: ["09-10", "PRCUT-01", "PRCUT-02", "PRCUT-03", "PRCUT-07"]
tech-stack:
  added: []
  patterns: [recorded oracle outcomes with Rust-only cut-record and stderr expectations]
key-files:
  created: []
  modified:
    - src/cut/mod.rs
    - src/cut/report.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
    - tests/harness/outcome.rs
    - tests/harness/scenario.rs
    - tests/harness/signing.rs
key-decisions:
  - "Apply D-29, D-30 and D-31 to the existing cut output and recorded scenarios."
  - "Keep issue #47's oracle outcome on the oracle side and pin the existing Rust exit."
requirements-completed: ["PRCUT-01", "PRCUT-02", "PRCUT-03", "PRCUT-07"]
coverage:
  - id: D1
    description: "Landed branches suggest scope and scoped merge refusals identify workspace history."
    requirement: PRCUT-01
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::unscoped_cut_after_land_suggests_scope"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::scoped_cut_names_a_refused_merge_in_the_workspace_history"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::scoped_cut_skips_sync_and_land_merges_in_the_workspace_history"
        status: pass
    human_judgment: false
  - id: D2
    description: "Scoped cut preserves replay fidelity, including the signer's configured behavior."
    requirement: PRCUT-02
    verification:
      - kind: e2e
        ref: "tests/harness/signing.rs#signing::cut_replay_signed::rust"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#cut::recut_after_squash_merge::rust"
        status: pass
    human_judgment: false
  - id: D3
    description: "A conflict or undefined remote creates no partial branch and an existing PR stays intact."
    requirement: PRCUT-03
    verification:
      - kind: e2e
        ref: "tests/harness/cut.rs#cut::conflict_leaves_partial_pr_branch::rust"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#cut::existing_pr_branch_with_extra_commits::rust"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_with_an_undefined_base_remote_is_no_such_remote"
        status: pass
    human_judgment: false
  - id: D4
    description: "Cut refusal diagnostics are pinned and an undefined base remote uses invalid configuration exit 4."
    requirement: PRCUT-07
    verification:
      - kind: e2e
        ref: "tests/harness/cut.rs#cut::conflict_leaves_partial_pr_branch::rust"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#cut::fork_layout::rust"
        status: pass
      - kind: e2e
        ref: "tests/harness/cut.rs#cut::fork_layout::oracle"
        status: pass
    human_judgment: false
actuals:
  tokens: 5676
  tasks: 3
  commits: 5
duration: 35min
completed: 2026-12-12
plan_head_before: a41dd3bcbe7ceafc3a2bf618096466c2ccf349f5
plan_head_after: 8eeedbe584778fbe3dbcdd47071043308e5d62ab
---

# Phase 9 Plan 09 Summary

The cut explains why scoped replay can recover a landed branch, identifies refused workspace-history merges, and runs six more recorded cut and signing scenarios on the Rust adapter.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`. Started at `2026-12-12T01:32:32Z` and finished implementation verification at `2026-12-12T02:07:14Z`.

## Task commits

| Task | Commits |
| --- | --- |
| Landed-branch and workspace-history diagnostics | `f49ab87` RED, `c0357f3` GREEN |
| Conflict, existing branch and re-cut scenarios | `abb39e2` |
| Fork-layout undefined base remote | `77d8442` RED, `8eeedbe` GREEN |

## Accomplishments

- An unscoped cut of landed commits still reports `nothing_to_replay` and now suggests `--scope SCOPE`. The control at the integration tip still says `nothing to replay`.
- A scoped cut names a refused merge in the workspace history. A merge on the feature's own line omits that phrase. Clean sync and land merges are listed as skipped while selected commits replay.
- Rust now runs the scoped self-test, signed replay, conflict, existing-branch, re-cut, and fork-layout scenarios. The record pins capture the selected scope, replayed tips, and applicable dropped or already-applied entries. The only disabled cut scenario is `scoped_and_unscoped_commits`, which retains its phase 10 reason.
- The fork counterpart expects exit 4 and pins the undefined-remote diagnostic. The oracle's exit 128 is retained as its recorded outcome. The binary contract finds `no_such_remote`, leaves refs unchanged, and creates no branch, record, or cut worktree.

## TDD Gate Compliance

- Both Task 1 RED subjects exited nextest 100 after reaching their intended message assertions. The fixture landed both commits before the unscoped cut, which still printed the generic message; GSD accepted its JUnit as `RED_EVIDENCE_OK`. The scoped cut already named the refused commit but omitted its workspace history. Both subjects and their plain-message controls passed after implementation.
- The Task 2 conflict mutation published the already replayed tip before refusing. The observed extra branch and commit caused nextest exit 100. Disabling the existing-branch preflight also caused exit 100. The ref transaction failed and the binary returned 6 instead of the branch-specific refusal at exit 1. Restoring the exact original source passed both scenarios.
- Task 3's fork-layout RED passed the subject and diagnostic, then failed only on the counterpart's old exit expectation, 128 against 4. Nextest exited 100 and GSD accepted `RED_EVIDENCE_OK`. With model resolution moved after source discovery and the missing remote routed to the actual fetch, the direct contract failed at nextest exit 100 because the binary returned `git_failed` with exit 6. Restoring exact source returned the observed exit 4 with `no_such_remote`.
- The tests and ref mutations ran only in isolated local fixtures. The named and full-suite logs, two JUnit copies, RED classifications and mutation exit files are under `target/gsd/`.

## Verification

- All named Task 1–3 checks passed, including both adapters for the enabled oracle-backed scenarios. Both derived harness controls passed on the corrected tree.
- The full host `scripts/check.sh all` exited 0 and ended with `==> check.sh: all OK`. Nextest reported 1,644 passed and 28 skipped. The committed GREEN diff matched the tested fingerprint in `target/gsd/09-09-green.sha256`.
- The registry and code counts confirmed zero remaining `NO_BASE_REMOTE_EXIT` references and exactly one disabled Rust cut scenario.

## Advisory self-review

The conflict pin includes the full deterministic fixture commit, the unmerged path and the literal `git said:` marker followed by Git's apply error and the first seven hexadecimal digits of the object ID. The harness uses a contiguous substring matcher. Additional abbreviation digits can vary with the fixture object set, and the remaining advice text can vary across Git versions. All other previously recorded scenario classes and expected outcomes remain unchanged. The re-cut scenario covers an already-applied commit followed by a replayed commit. The scoped self-test separately covers a dropped personal commit.

The first full host run caught two controls coupled to the newly enabled self-test. `outcome.rs` now isolates its synthetic oracle-as-Rust upstream control from the real Rust-only blob expectation. `scenario.rs` checks both the newly enabled self-test and the explicitly deferred scope case. These two harness files were absent from the plan inventory. Both controls and both real self-test adapters passed after the repair. The first run remains in `target/gsd/09-09-all-controls-fail.log`.

The cut schema, dependencies, CI image pin and workflow files are unchanged. Image parity, cargo machete, pinned cargo-deny, Graphify refresh and the normal Gitleaks commit checks passed. Cargo-deny reported the existing duplicate `hashbrown` warning. External issue #47 already had an Attribution section identifying the accepted-risk condition and was open when checked. The fix commit carries `Refs #47`. No external issue update was made.

## Self-Check: PASSED

The signed task commits are on the pinned phase branch. The cut schema remained unchanged, the registry reports one deferred cut scenario, and the tracked code and harness changes match the verified diff.

## Next plan

Ready for 09-10.
