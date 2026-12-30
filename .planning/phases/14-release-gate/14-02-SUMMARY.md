---
phase: 14-release-gate
plan: "02"
subsystem: verification
tags: [devflow, wsx, git, base-state, ignored-files]
provides:
  - Nine base states, nine setup commands and two measured chain trajectories
  - Twelve loss and preservation cases with exact byte and ref evidence
affects: [14-03, 14-06, 15]
tech-stack:
  added: []
  patterns: [independent ref classification, synthetic byte witnesses, disposable local origins]
key-files:
  created:
    - .planning/phases/14-release-gate/trial_states.py
    - .planning/phases/14-release-gate/trial_loss.py
  modified:
    - .planning/phases/14-release-gate/14-DEVFLOW.md
key-decisions:
  - "[auto] Measure cached and uncached origin-only independently because WSX needs the cached tracking ref before it can proceed."
requirements-completed: [REL-03]
coverage:
  - id: D1
    description: "Reproducible base and setup comparisons plus measured ancestry and isolation in the unmerged-chain fixtures"
    requirement: REL-03
    verification:
      - kind: integration
        ref: "python3 .planning/phases/14-release-gate/trial_states.py --out $WSX_PHASE14_EVIDENCE/states.json --handoff .planning/phases/14-release-gate/14-DEVFLOW.md"
        status: pass
    human_judgment: false
  - id: D2
    description: "Measured ignored-file loss and preservation controls with adoption blockers in the DevFlow handoff"
    requirement: REL-03
    verification:
      - kind: integration
        ref: "python3 .planning/phases/14-release-gate/trial_loss.py --out $WSX_PHASE14_EVIDENCE/loss.json --handoff .planning/phases/14-release-gate/14-DEVFLOW.md"
        status: pass
    human_judgment: false
duration: 24min
completed: 2026-12-30
status: complete
plan_head_before: f31a4b3840be67b0a2d73f463b23786b6d9a3529
plan_head_after: 6b480716c09ed745d19c635fc6c1bb1d31f6da30
commits: 2
actuals:
  tokens: 13167
  tasks: 2
  commits: 2
---

# Phase 14 Plan 02 Summary

WSX `sync`, `update`, and `land` each silently replaced both colliding ignored settings files in fast-forward-eligible and diverged fixtures. Adoption in those workflows requires an operator decision.

## Accomplishments

- Measured nine base states and nine setup results. DevFlow required an exact local base where WSX could sync from a cached tracking ref. A live holder and stale holder produced the same WSX verdict. An offline case showed DevFlow could start after warning with cached same-tip refs while WSX refused the failed fetch.
- Observed stock `start --base` preserve unmerged parent isolation. WSX `land` then `new` kept the parent in the dependent's history and exposed it to the workspace and the subsequent sibling.
- Measured six successful WSX merges that overwrote both ignored settings files, three refusals preserving unignored files, and three raw Git loss controls. Every noncolliding witness survived.
- Added measured outcomes and action boundaries to `14-DEVFLOW.md`. The operator retains the named-base, mandatory WSX and ignored-file policy decisions.

## Verification

- The trial candidate remained `4d8ccb0fd11568a8753aac245fd475526208615c`. DevFlow at `9878cc5a78543b23fe675e5ca1097a0e75d34c81` and Git 2.98.0 matched the previous tracer's tool receipts.
- Both planned commands exited 0. Independent receipt checks verified unique case identities, both chain comparisons, Git ancestry and original/incoming bytes. A changed base expectation and a deliberately removed adoption blocker both failed their checks.
- `target/gsd/phase-14/run-ng8x5_n9/states.json` in the primary workspace has SHA-256 `dcc62f66cf049779ee84843c4c5dcbee1656bf774944c0cd5b939c4a566f7879`.
- `target/gsd/phase-14/run-ng8x5_n9/loss.json` has SHA-256 `3527bbdc7eabb9f3ec1baab7706d56a1d633b17ba2ee2f376c8cf4939495e953`.
- The requirement remains pending while downstream plans complete the release checks. The trial completion establishes measured outcomes and blockers.

## Task Commits

1. `f683486` records the distinct DevFlow base, setup and chain fixtures.
2. `6b48071` records ignored-file loss and refusal controls.

## Deviations from Plan

- [Rule 3] Uncached origin-only and fully missing both initially yielded `base_ref_missing`. The nine-state matrix measures cached origin-only, with the independent uncached evidence retained in `states-uncached-origin-control.json`.
- [Rule 1] Exact setup-ID validation caught a loop variable that labelled four measured plain commands alike. The corrected classifier derives each identity from its observed argv. The original observations are retained in `states-pre-id-normalization.json`. The corrected receipt passed the independent uniqueness check.
- [Rule 3] A local origin push timed out during the independent smoke probe at 40 seconds. The fixture's Git setup calls now have a 120-second bound. The authoritative loss matrix completed with that bound.
- The actuals token count measures the committed patch with the plan's characters-per-token convention. Read and verification volume was outside that measurement.

## Self-Check: PASSED

Both trial scripts, the handoff and the task commits exist. GSD classified both coverage entries as automatically verified.
