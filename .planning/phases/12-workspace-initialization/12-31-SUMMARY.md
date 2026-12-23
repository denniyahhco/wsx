---
phase: 12-workspace-initialization
plan: "31"
subsystem: init
tags: [init, rollback, holder, cr-06, tdd]
requires:
  - phase: 12-workspace-initialization
    provides: "D-26 ownership checks and the earlier #119 tracked-manifest rollback fix"
provides:
  - Read-only inspection guidance at the actual holder root after both early refusals
  - Evidence-specific messages for unresolved or independently owned leftovers
affects: [init-03, phase-12-verification]
actuals:
  tokens: 13327
  tasks: 2
  commits: 4
commits: 4
plan_head_before: ec8aa7fbe7315ea558f5ffb49cf8de9aa43aa9b0
plan_head_after: 8e8808f8abf408a16394b0dbd34628c5518b90ca
tech-stack:
  added: []
  patterns: [Shared holder recovery rendering, generated Rust refusal checks]
key-files:
  created: []
  modified:
    - src/init/apply.rs
    - src/init/mod.rs
    - src/init/report.rs
    - tests/harness/init.rs
    - docs/init.md
    - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md
key-decisions:
  - "[auto] Track CR-06 in #127 because #119 covers the original automatic cleanup defect."
requirements-completed: [INIT-03]
coverage:
  - id: CR-06
    description: The two early holder refusal routes preserve work and give inspection guidance for retained manifests.
    requirement: INIT-03
    verification:
      - kind: e2e
        ref: "tests/harness/init.rs#linked_holder_rollback_inspects_the_holder"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#holder_rollback_moved_ref_is_inspection_only"
        status: pass
      - kind: unit
        ref: "src/init/apply.rs#holder_rollback_unreadable_ref_is_inspection_only"
        status: pass
      - kind: unit
        ref: "src/init/report.rs#uncertain_rollback_advice_is_inspection_only"
        status: pass
    human_judgment: false
duration: 20min
completed: 2026-12-23
status: complete
---

# Phase 12 Plan 31: Holder rollback recovery summary

**Early holder refusals direct operators to inspect the holder's branch, index and committed manifest when rollback leaves work to examine.**

## Performance

- Started 2026-12-23T20:11:41Z at `ec8aa7fbe7315ea558f5ffb49cf8de9aa43aa9b0`.
- Task commits finished 2026-12-23T20:31:22Z.
- Two tasks completed across six files. Actual token estimate is the committed diff's character count divided by four and rounded up.

## Attribution

The unsafe rejected-commit advice came from `2812f4f` by Dennis Kim. The corresponding pre-commit switch advice came from `7dd6dd9` by Dennis Kim, with later restructuring in `b1e5744`. The earlier tracked-manifest checks and advice in `7c15207` and `ea4422c` tested the fixed-workspace-tip path. CR-06 covers the missing guidance when init could not confirm ownership. [Follow-up #127](https://github.com/denniyahhco/wsx/issues/127), [earlier guard #119](https://github.com/denniyahhco/wsx/issues/119)

## Task commits

1. `4dc9e4ec319db17018d34148b6667c7235f71215` adds the failing regressions.
2. `274221d6866402d5c4cac3f41065eed83ad860a0` carries the holder root and renders evidence-specific messages and inspection guidance.
3. `f177d7c282d50e914ebfb19e96d2e89d1d6ad885` documents the two refusal routes and the linked-holder example.
4. `8e8808f8abf408a16394b0dbd34628c5518b90ca` records CR-06 as fixed and preserves the other disposition entries.

## TDD gate compliance

Each selector in the table ran separately with `scripts/check.sh test -E 'test(=<selector>)'` using Git 2.56.1, Rust 1.99.1 and repo-pinned nextest 0.9.148. Each RED run exited 100 with one matching failed test. The six fresh JUnit reports passed `gsd_run check tdd-red-evidence` with `RED_EVIDENCE_OK`. The failure messages and successful fixture assertions were inspected before the RED commit.

| Selector | Observed RED assertion |
| --- | --- |
| `init::linked_holder_rollback_inspects_the_holder` | Both checkouts and config matched expected preserved state. The response omitted the holder's inspection command and advised deleting or moving its replacement file. |
| `init::apply::tests::holder_rollback_moved_ref_is_inspection_only` | All worktree/ref matrix snapshots and refusal variants matched. The response claimed ownership of the remaining staged entry and advised removing the path. |
| `init::apply::tests::holder_rollback_unreadable_ref_is_inspection_only` | The fixture confirmed the exact rollback read failed and the diagnostic survived. The response still advised unstaging and removing the manifest. |
| `init::report::tests::uncertain_rollback_advice_is_inspection_only` | The generated unconfirmed-tip case claimed ownership of the staged file instead of reporting that it could not confirm the direct tip. |
| `init::apply::tests::restaged_manifest_is_left_and_named` | The separately staged blob and file survived. The structured message did not identify the differently staged blob with the expected evidence wording. |
| `init::replacing_hook_that_rejects_leaves_its_file_named` | The hook's file survived with no index entry. The structured message still advised deleting or moving it. |

The unchanged direct tip and the fake Git fixture with its failure marker disabled both reached the existing tracked-manifest control. The separate baseline selectors `init::apply::tests::holder_rollback_preserves_a_checkout_tracking_the_same_manifest` and `init::rejecting_hook_leaves_no_trace` each passed. The latter also checks an accepting hook and preservation of unrelated staging.

All eight selectors passed on the fix and again at committed HEAD `274221d`. The holder matrix exercised a different direct tip, a missing ref, and a symbolic ref resolving to the original tip for each early refusal. The linked-holder harness exercised calls from the main checkout, the holder root and a holder subdirectory. It compared Git reads in the two checkouts and verified that only the recorded holder's location was rendered for inspection. The generated test covers all five leftover variants in both refusal routes, with shell-quotable and C-quoted display paths. Its invariant is that the authored message reflects the evidence and the advice can only direct inspection. Hook and rollback diagnostics are excluded from the authored-message assertion.

## Contract and documentation checks

- `contract::every_command_has_a_pinned_schema` and `contract::every_command_output_matches_its_schema` each passed with one matching test and exit 0 on the bounded rerun. The first output-schema invocation exceeded its 65-second shell bound. The 180-second rerun finished the schema test in 67.449 seconds.
- `git diff --check 85f288d..HEAD`, `scripts/check.sh fmt`, `scripts/check.sh clippy`, `scripts/check.sh deps`, and `cargo machete` passed. The dependency check needed access to Cargo's advisory database lock and reported the existing duplicate `hashbrown` warning.
- The documentation's shell example parses as three commands with the same absolute linked-holder argument. Its two refusal rows link to the inspection procedure for retained work.
- The disposition ledger contains 38 open entries among 61. CR-06 cites #127 and `274221d`.

## Deviations from plan

[auto] The linked-holder regression also invokes init from a holder subdirectory to verify that commands use the holder root. The phase orchestrator coordinates phase-wide verification, graph refresh, and progress updates.

## Self-Check: PASSED

## Code review follow-up

Regression commit `47a01e3` caught caller Git overrides in the linked-holder inspection and an unsupported claim about leftover files. Fix `c5efeae` scopes inspection to the holder and describes the path and index as untouched. Nine focused selectors passed. The two harness selectors affected by the final parser lint fix were rerun, and formatting and Clippy passed. WR-21 records the same-worktree alternate-index limitation.
