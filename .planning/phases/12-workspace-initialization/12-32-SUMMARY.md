---
phase: 12-workspace-initialization
plan: "32"
subsystem: init
tags: [init, holder, cr-07, tdd]
requires:
  - phase: 12-workspace-initialization
    provides: "Holder rollback recovery from 12-31 and proven holder commit precedence from #120"
provides:
  - Workspace verdicts when a direct unborn holder contributes no commit
  - Structured recovery with workspace commit evidence after holder settlement fails
affects: [init-03, phase-12-verification]
actuals:
  tokens: 14173
  tasks: 2
  commits: 4
commits: 4
plan_head_before: 6cc1ee2e604cd68b913a42a41a4deddcc0d7ad8c
plan_head_after: d9c9da1f6775ca15793f0e1ff40beba18ef94529
tech-stack:
  added: []
  patterns: [Immediate HEAD and exact ref checks, Evidence-gated recovery reporting]
key-files:
  created: []
  modified:
    - src/git/worktrees.rs
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - tests/harness/init.rs
    - docs/init.md
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md
key-decisions:
  - "[auto] Use holder_switched with committed true for uncertain post-commit holder evidence so init.v1 retains its public refusal contract."
requirements-completed: [INIT-03]
coverage:
  - id: CR-07
    description: A proven unborn holder permits workspace settlement, and ambiguous holder state preserves verified publication evidence and config bytes.
    requirement: INIT-03
    verification:
      - kind: e2e
        ref: "tests/harness/init.rs#post_commit_unborn_switch_still_applies"
        status: pass
      - kind: e2e
        ref: "tests/harness/init.rs#post_commit_dangling_holder_alias_refuses"
        status: pass
      - kind: unit
        ref: "src/git/worktrees.rs#immediate_head_branch_preserves_alias"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#unborn_holder_preserves_workspace_moved"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#unborn_holder_preserves_unattributed_holder_switch"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#unborn_holder_preserves_hook_changed_commit"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#holder_read_failure_keeps_workspace_commit"
        status: pass
      - kind: unit
        ref: "src/init/report.rs#uncertain_holder_settlement_keeps_only_proven_commit_evidence"
        status: pass
    human_judgment: false
duration: 25min
completed: 2026-12-23
status: complete
---

# Phase 12 Plan 32: Post-commit holder settlement summary

**Init can publish config after a proven unborn holder switch. When holder settlement is uncertain, it preserves config bytes and reports any verified, attributable workspace commit.**

## Performance

- Execution started at `6cc1ee2e604cd68b913a42a41a4deddcc0d7ad8c` on 2026-12-23 at 20:35 UTC. Both tasks were committed by 20:59 UTC.
- The four task commits changed seven files. The actual token estimate rounds up the committed diff's 56,690 characters divided by four.

## Attribution

Dennis Kim first added the fallible post-commit object read in `651045a`. The switched-holder inspection came from `cb5d8d6`, and `b1e5744` kept the object read in the switched-holder path. The later #120 precedence fix in `cd26d1f` moved that path ahead of the Verified and Moved workspace verdicts. The original #120 evidence covers readable competing commits and remains valid. CR-07 tracks the missed unborn and unreadable cases in #126. [CR-07 tracker](https://github.com/denniyahhco/wsx/issues/126), [Competing holder precedence tracker](https://github.com/denniyahhco/wsx/issues/120)

## Task commits

1. `cb78d97001e46e190170df289326b076cec705ee` adds the failing regressions.
2. `382b9f48e168d8b164063abfd27d19d3d4424b7e` verifies immediate holder state and carries verified workspace evidence into the compatible refusal.
3. `786c85af3690689be91fbab41946a0fecc20909d` documents the unborn result, inspection, and resumption of an interrupted apply.
4. `d9c9da1f6775ca15793f0e1ff40beba18ef94529` records CR-07 as fixed with 37 of 61 findings open.

## TDD gate compliance

Six separately selected baseline tests ran with Git 2.56.1, Rust 1.99.1, and repo-pinned nextest 0.9.148. Every selector exited 100 with one matching failing test. Each fresh JUnit record passed `gsd_run check tdd-red-evidence` with `RED_EVIDENCE_OK`. The semantic assessment in `.gsd/tdd-evidence/12-32/` confirms the fixture reached the planned assertion.

| Baseline selector | Observed failure after fixture checks |
| --- | --- |
| `init::post_commit_unborn_switch_still_applies` | The ordinary destination applied. The orphan switch completed, the branch ref was absent and the workspace commit matched, then the CLI exited 6 on `rev-parse --verify HEAD` instead of reporting applied. |
| `init::post_commit_dangling_holder_alias_refuses` | The alias and its missing endpoint were preserved. The CLI exited 6 on the same HEAD object read before it could issue the structured refusal. |
| `init::apply::tests::unborn_holder_preserves_workspace_moved` | The ordinary destination reported `workspace_moved` with the expected commit and untouched config. The unborn destination hit the generic HEAD object read error after establishing the replacement parent and manifest. |
| `init::apply::tests::unborn_holder_preserves_unattributed_holder_switch` | The ordinary destination reported `holder_switched` without a commit. The unborn destination hit the generic HEAD object read error after the workspace ref returned to its original tip. |
| `init::apply::tests::unborn_holder_preserves_hook_changed_commit` | The ordinary destination reported `hook_changed_commit` and named the attributed commit. The unborn destination hit the generic HEAD object read error with the extra tree change already proven. |
| `init::apply::tests::holder_read_failure_keeps_workspace_commit` | Removing each injected read fault let the ordinary destination apply. Both failed reads propagated the generic error across the verified and attributed, verified without the exact run line, and unverified workspace cases. |

All 12 behavioral selectors in task 1 passed separately on the final fix. The unborn CLI fixture wrote all four resolved keys, preserved the integration ref and verified the original parent and exact proposal addition. The three refusal fixtures matched their ordinary destination controls for commit attribution and config bytes. The fake Git cases exercised symbolic HEAD and object read failures independently after Git had committed. They confirmed exit class 1, bounded escaped diagnostics, inspection guidance, verified attribution, and both evidence controls. The older matched-copy and #120 precedence cases also passed.

Substituting recursive HEAD reads alone made the dangling alias fixture write a `wsx` config section and fail its byte-preservation assertion. Restoring the immediate reads made the same fixture pass. The linked-holder adapter test confirmed immediate, recursive, detached and failed-read results independently of the caller's HEAD.

The generated report test varies manifest verification, exact run-line evidence, candidate ID, and workspace ref name. Its invariant is that both JSON commit fields and the human verdict disclose the candidate only with both proofs. An unrelated fallback ID stays hidden, and recovery remains inspection-first. The real apply fixtures independently check that no config write occurs on those recovery paths.

## Contract and documentation checks

- The schema pin and interrupted-apply rerun selectors each passed. `contract::every_command_output_matches_its_schema` passed in 102.495 seconds on the 420-second bounded retry after the original 180-second capture timed out. The init.v1 schema and command declarations match the baseline bytes.
- `scripts/check.sh fmt`, `scripts/check.sh clippy`, `scripts/check.sh deps`, `cargo machete`, and the committed-diff whitespace check passed. The dependency check required its existing Cargo advisory database lock and reported the existing duplicate `hashbrown` warning.
- `docs/init.md` links the refusal row to immediate HEAD inspection and the existing acceptance procedure. The disposition ledger cites #126 and `382b9f4` and preserves the other findings.

## Deviations from plan

The output-schema selector needed the longer bound recorded above. The phase orchestrator owns the phase-wide gate, graph refresh, and planning progress updates.

## Self-Check: PASSED

## Code review follow-up

Regression commit `58ef909` caught changed absent-ref, direct-ref and detached-HEAD observations. Fix `96c94fa` rechecks the observed object or ref state and scopes recovery reads to the holder. Seven focused selectors passed. The existing reserved refusal kind, schema and attribution rules still apply.
