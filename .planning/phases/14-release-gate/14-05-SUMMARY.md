---
phase: 14-release-gate
plan: "05"
subsystem: testing
tags: [release-gate, cargo-mutants, nextest, Git]
requires:
  - phase: 14-03
    provides: The DevFlow trial and candidate regressions
  - phase: 14-04
    provides: Candidate-bound baseline and Git executable provenance
provides:
  - Exact selected and executed mutation identities across four required clusters
  - Source-bound mutation verdict with one independently checked equivalence
  - Failing evidence controls for the Phase 14 release combiner
affects: [14-06, 15]
tech-stack:
  added: []
  patterns: [Identity reconciliation, buildq, candidate-bound Git probes]
key-files:
  created: []
  modified: []
key-decisions:
  - "[auto] Keep the two guard shards separate under buildq so their cold builds, logs, and exits are independently attributable."
  - "[auto] Repeat the history-equivalence control with the exact floor and pinned executable copies to demonstrate that the native result carries across the measured Git matrix."
requirements-completed: [REL-03]
coverage:
  - id: D1
    description: "Four mutation clusters have matching enumerated and executed identities and passing unmutated baselines"
    requirement: REL-03
    verification:
      - kind: integration
        ref: "mutations.json and the independent reconcile.py verification"
        status: pass
    human_judgment: false
  - id: D2
    description: "Every viable survivor has a measured explanation and altered evidence fails closed"
    requirement: REL-03
    verification:
      - kind: integration
        ref: "mutations.json history-equivalence probes and eleven rejected copied controls"
        status: pass
    human_judgment: false
duration: 60min
completed: 2026-12-30
status: complete
plan_head_before: fe6518163e1643314032a5535d5172f2d8da688f
plan_head_after: fe6518163e1643314032a5535d5172f2d8da688f
commits: 0
actuals:
  tokens: 382669
  basis: touched
  tasks: 2
  commits: 0
---

# Phase 14 Plan 05: Required mutation checks

All 65 selected mutations were accounted for. Tests caught 55, the compiler rejected nine, and one survivor was equivalent. No run timed out.

## Accomplishments

- Enumerated and ran the literal matcher, scope classifier, personal-path classifier, and guard range logic through cargo-mutants 27.1.0 and nextest 0.9.148. Each isolated run kept its actual invocation, baseline, exits, generated diffs, and ordered outcome records.
- Reconciled identities against the complete source listing and checked the required named tests in each baseline. The same validator rejected an omitted or replaced identity, a timeout, an unexplained survivor, a wrong parent or child invocation, a missing or failing baseline, stale Git inputs, an altered exit and an unsupported equivalence claim. A separate check with missing equivalence evidence also rejected publication.
- Established the sole equivalent result on the exact Git 2.55.0, 2.56.1, and 2.98.0 executables. The matcher measurement from `ea3a8011a980794ce3fbe6be4f65ea18a39a41f6` and the new measurements at `fe6518163e1643314032a5535d5172f2d8da688f` share the same measured non-planning input tree.

## Observed outcomes

| Cluster | Listed and executed | Caught | Compiler-unviable | Equivalent | Timeouts | Baseline tests |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Path matcher | 3 | 3 | 0 | 0 | 0 | 83 |
| Scope classifier and cut callsite | 14 | 13 | 1 | 0 | 0 | 10 |
| Personal-path classification, drop, rename and retry | 13 | 13 | 0 | 0 | 0 | 45 |
| Guard range and verdict | 14 | 10 | 4 | 0 | 0 | 59 |
| Reached Git range and path parsing | 21 | 16 | 4 | 1 | 0 | 75 |
| **Total** | **65** | **55** | **9** | **1** | **0** | |

The Git range shard exited 2 because cargo-mutants recorded the equivalent result as missed. The other shards exited 0. The nine unviable outcomes contain Rust compiler diagnostics for seven missing `Default` implementations, one mismatched type, and one unsupported `||` in a let chain.

## Equivalent survivor

`src/git/range.rs:333:9: replace Repo::no_history_files -> (PathBuf, PathBuf) with (Default::default(), Default::default())`

The original constructs paths below the regular common-directory `HEAD` file, so neither file can exist. The mutant changes the override paths to empty strings. `Git::run_setting_vars` still sets both variables explicitly on every relevant child. Exact comparison on each measured Git executable produced identical exit status, stdout and stderr for complete history, a grafted range and path listing, an active shallow marker, and a genuinely shallow clone. Removing the overrides changed the relevant active graft and shallow-marker results. In the genuinely shallow clone the two explicit forms both preserved Git's exit 128, while the inherited behavior exited 0.

The 2.55.0 and 2.56.1 probes used the Git executables and transport helpers copied from the cached release images. Their executable hashes matched the Phase 14 Git matrix. The native control used Git 2.98.0 and the same fixture. The cached Git executables emitted a templates warning during synthetic setup. The comparison covered command stdout and stderr separately from that setup.

## Evidence and verification

- `target/gsd/phase-14/run-ng8x5_n9/mutations.json` in the primary WSX workspace, SHA-256 `87bb1b386a348f72ae43146eab6c881e97989ef76aabaec0c35ae8b6219d8259`.
- `mutation-05/reconcile.py`, `mutation-05/history-equivalence.sh`, the raw equality probes, and the original cargo-mutants output are referenced within the receipt. Both planned predicates exited 0.
- The measured input tree SHA-256 is `0bec8d29634acf0e797503d9ce01e3a95e891df563e6f95eec1bdd711f45d4f1`. The difference since 14-04's source SHA is limited to `.planning/ROADMAP.md`, `.planning/STATE.md`, and `14-04-SUMMARY.md`.
- No production or test code changed. The existing Phase 14 format, Clippy, dependency and Git results apply to these same tested inputs. Plan 14-06 owns the final gate.

## Deviations from Plan

- The first launches exited 128 in local Git clone setup because the sandbox filesystem would not allow a cross-device object hard link. The successful runs used independent local copies with `--no-hardlinks`, after confirming all four exact lists before starting the new queue tickets.
- The recorded matcher pass was reused after independently proving exact inputs and outcomes. The remaining shards used bounded buildq jobs with real pinned Cargo. The host allowed the documented local override because the personal Mac runner was retired.
- The two exact Git images supplied executable and helper files from stopped containers. The small probes ran those binaries locally and resolved their digests against the matrix. The superseded container execution ticket was removed while it was still waiting.
- All task outputs are in the ignored persistent evidence directory. The sole tracked deliverables are the summary and GSD tracking changes.

## Self-Check: PASSED
