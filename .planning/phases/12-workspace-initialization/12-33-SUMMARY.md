---
phase: 12-workspace-initialization
plan: "33"
subsystem: init
tags: [init, ref-transaction, cr-08, tdd]
requires:
  - phase: 12-workspace-initialization
    provides: Holder settlement from 12-32 and the symbolic-ref CLI contract from #123
provides:
  - Exact direct-ref verification under the prepared workspace ref lock
  - Evidence-gated config publication when Git loses its acknowledgement
affects: [init-03, phase-12-verification]
actuals:
  tokens: 6287
  tasks: 2
  commits: 4
commits: 4
plan_head_before: 5c44fc2753fb4d99d7354367a1d2fb44e2d8d8d4
plan_head_after: 8ecde49d3adddefbbc2520af1cd604d1168e2b82
code_tested: 83a3fc1483c1cd2f6189f727506ee87192ef3240
tech-stack:
  added: []
  patterns: [Prepared Git ref transaction, Exact workspace ref read]
key-files:
  created: []
  modified:
    - src/init/apply.rs
    - tests/harness/init.rs
    - docs/init.md
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md
key-decisions:
  - "[auto] Exercise symbolic observations with synthetic Git read replies and keep the real alias preservation case in the preflight CLI test."
  - "[auto] Preserve Git's original publication error when a fresh exact read cannot establish the intended direct tip."
requirements-completed: [INIT-03]
coverage:
  - id: CR-08
    description: Temporary publication requires the expected direct tip while prepared. Lost-acknowledgement recovery requires the direct new tip.
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/init/apply.rs#temporary_publish_checks_the_ref_after_prepare"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#temporary_publish_refuses_a_symbolic_observation"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#lost_publish_reply_requires_direct_new_tip"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#temporary_publication_requires_a_direct_expected_ref"
        status: pass
      - kind: e2e
        ref: "tests/harness/init.rs#init_preserves_a_symbolic_workspace_ref"
        status: pass
    human_judgment: false
duration: 20min
completed: 2026-12-23
status: complete
---

# Phase 12 Plan 33: Temporary workspace ref publication summary

**Temporary init publication verifies the exact workspace ref under Git's prepared lock. Config writes after a lost acknowledgement require a fresh direct observation of the intended commit.**

The CR-08 fix, focused tests, documentation and both full verification runs are complete.

## Attribution

Dennis Kim introduced the expected-old publication transaction in `6d4b208`. In `16c4eee` he added symbolic refusal to the preview listing for #123. CR-08 tracks the additional recheck required immediately before temporary publication. Both trackers were open when inspected. [Original issue #123](https://github.com/denniyahhco/wsx/issues/123), [CR-08 follow-up #128](https://github.com/denniyahhco/wsx/issues/128)

## Task commits

1. `89e716c0b7a0835507a5c07c09bb81167c94e3c8` adds the RED assertion for the locked read.
2. `2188703666f05f66c39ba2f5ee257774e8caaff3` verifies directness before publication and after acknowledgement loss, and adds the functional controls.
3. `83a3fc1483c1cd2f6189f727506ee87192ef3240` documents the prepared checks and uncertain publication.
4. `8ecde49d3adddefbbc2520af1cd604d1168e2b82` records CR-08 as fixed in the review disposition with 36 of 61 findings open.

Execution started at `5c44fc2` at 21:08 UTC on 2026-12-23. The measured task range has four commits. The token estimate uses the GSD chars/4 estimator on the committed diff.

## TDD gate compliance

The RED execution compiled the baseline plus the test with Git 2.56.1, Rust 1.99.1, and pinned nextest 0.9.148. The exact selector `init::apply::tests::temporary_publish_checks_the_ref_after_prepare` exited 100 with one matching failed test (run `e26c0041-9adc-4b98-abb0-1132344e8c7b`). The fixture saw `Stage::AfterPrepare` and confirmed the expected ref lock existed. Its assertion failed on the missing exact-read marker. The nextest JUnit record and semantic assessment under `.gsd/tdd-evidence/12-33/` returned `RED_EVIDENCE_OK`.

All eight wave-focused selectors ran separately with the same tools and exited 0 during GREEN.

| Selector | Verified behavior |
| --- | --- |
| `init::apply::tests::temporary_publish_checks_the_ref_after_prepare` | The read occurred with the lock held. Injecting a read error returned the typed Git error, preserved the original tip and config, and removed the temporary worktree. With the fault disabled, apply published. |
| `init::apply::tests::temporary_publish_refuses_a_symbolic_observation` | A synthetic symbolic observation under the prepared lock named the exact workspace ref and the sibling at the expected ID. The transaction preserved the real workspace and sibling refs, config, and worktree inventory. |
| `init::apply::tests::lost_publish_reply_requires_direct_new_tip` | Real Git committed the intended child and proposal in both cases and the fixture consumed both acknowledgements. The direct read permitted all four config keys. A substituted symbolic read kept the transaction error and preserved config bytes. |
| `init::apply::tests::temporary_publication_requires_a_direct_expected_ref` | A bounded 32-case proptest varied workspace and target names and checked exact direct, changed direct, missing, and symbolic observations through the production classification logic. |
| `init::init_preserves_a_symbolic_workspace_ref` | Built wsx returned exit 5 and `symbolic_ref` naming the ref and its target. Ref bytes, target ID, config, unrelated work, and worktree inventory were preserved. The direct control applied. |
| `init::apply::tests::moved_workspace_refuses_publish` | A direct move preserved the other writer's tip and left no config or temporary worktree changes. |
| `init::apply::tests::checked_out_after_prepare_refuses_publish` | A new holder after prepare caused refusal and transaction abort. |
| `init::apply_without_checkout_uses_a_temp_worktree` | The normal built-binary path published the expected commit and wrote all four keys. |

The `fix(12-33)` commit descends from `test(12-33)`. The GSD phase-wide TDD command reported zero violations for its plan-level TDD input. Plan 12-33 uses task-level TDD, verified through its own JUnit and commit ancestry.

## Full verification

The host and pinned-container suites both passed at source commit `c5efeae8b8c8616a720c0b9caef41a5df73cc78f`. Each ran 1,995 tests with zero failures and 27 skips. Both completed formatting, Clippy, the output schema and schema pin tests, and the three plans' executable regression controls. The host nextest run was `ad6cb40c-d6bd-4345-8bc9-212d5b6c4fb2` and the container run was `3ec49f26-33ec-470c-b1a2-e264cfbf586c`. Both commands exited 0 and concluded with `check.sh: all OK`. Logs are in `.gsd/tdd-evidence/12-33/final-{host,container}-c5efeae.log`. Dependency and image parity checks passed.

The initial full runs and focused output-schema run at `83a3fc1` were incomplete. The final results supersede those runs. Both full suites include all eight effective CR-08 tests, including `temporary_publish_refuses_a_symbolic_observation` in place of the planned late-alias CLI selector.

## Deviations from plan

- [auto] Real alias preservation is covered for a pre-existing symbolic ref through the built binary. The prepared-lock and lost-acknowledgement tests substitute only the ref-kind observation. The simulator exercises the defensive decision under a real lock and after a real commit while leaving the actual ref direct. This evidence covers the refusal and publication rules with controlled observations. A live late alias replacement or a post-commit alias installation was outside the executed scenarios.
- [auto] The generated test uses the production classification logic and the repository's inline Rust property-test convention. The neighboring functional controls exercise actual Git state, cleanup and config writes.

The checks cover the planned trust boundaries T-12-95 and T-12-96. The existing tools and locked dependency set satisfy T-12-SC.

## Self-Check: PASSED
