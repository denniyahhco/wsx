---
phase: 14-release-gate
verified: "2026-12-31T01:18:39Z"
status: passed
score: 19/19 must-haves verified
behavior_unverified: 0
overrides_applied: 0
decision_coverage:
  honored: 8
  total: 8
  not_honored: []
human_verification: []
covered_files:
  - .config/nextest.toml
  - .devcontainer/devcontainer.json
  - .github/workflows/ci.yml
  - .planning/phases/14-release-gate/14-01-PLAN.md
  - .planning/phases/14-release-gate/14-01-SUMMARY.md
  - .planning/phases/14-release-gate/14-02-PLAN.md
  - .planning/phases/14-release-gate/14-02-SUMMARY.md
  - .planning/phases/14-release-gate/14-03-PLAN.md
  - .planning/phases/14-release-gate/14-03-SUMMARY.md
  - .planning/phases/14-release-gate/14-04-PLAN.md
  - .planning/phases/14-release-gate/14-04-SUMMARY.md
  - .planning/phases/14-release-gate/14-05-PLAN.md
  - .planning/phases/14-release-gate/14-05-SUMMARY.md
  - .planning/phases/14-release-gate/14-06-PLAN.md
  - .planning/phases/14-release-gate/14-06-SUMMARY.md
  - .planning/phases/14-release-gate/14-CONTEXT.md
  - .planning/phases/14-release-gate/14-DEVFLOW.md
  - .planning/phases/14-release-gate/14-RELEASE-GATES.md
  - .planning/phases/14-release-gate/14-SECURITY.md
  - .planning/phases/14-release-gate/14-TRIAL-INVENTORY.json
  - .planning/phases/14-release-gate/14-VALIDATION.md
  - .planning/phases/14-release-gate/release_evidence.py
  - .planning/phases/14-release-gate/trial_lifecycle.py
  - .planning/phases/14-release-gate/trial_loss.py
  - .planning/phases/14-release-gate/trial_replay.py
  - .planning/phases/14-release-gate/trial_states.py
  - Cargo.lock
  - Cargo.toml
  - bin/wsx
  - deny.toml
  - docs/json/new.v1.schema.json
  - docs/sync.md
  - rust-toolchain.toml
  - scripts/assert-image-parity.sh
  - scripts/check-in-container.sh
  - scripts/check.sh
  - scripts/install-tools.sh
  - scripts/run-noting-oom.sh
  - src/cut/mod.rs
  - src/cut/scope.rs
  - src/git/range.rs
  - src/guard/mod.rs
  - src/model/manifest.rs
  - tests/gate_controls.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/scenario.rs
  - tests/harness/signing.rs
  - tests/harness/sync.rs
covered_digest: "v5:sha256:f173a84bb1057c168468880c7e306088ab0bd13a765d3f32bac7d353e3acec8d"
---

# Phase 14 release gate verification

**Status:** Passed. The phase delivers auditable Rust and oracle evidence and a disposable DevFlow trial with caller-specific findings before Phase 15 cutover.

The measured release candidate is `220440c013b8af296edf5b8a03b8703eca06229d`. Git reports an empty diff in the tracked release inputs against the clean reviewed tip `3f12b2af02e054ba948680154a90cbf4ffe52d1a`. The DevFlow trial used `4d8ccb0fd11568a8753aac245fd475526208615c`. The handoff verifier confirmed that its CLI build inputs and measured fixture inputs remain applicable to the release candidate.

## Goal achievement

| # | Observable truth | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Format, all-target Clippy and dependency checks pass on the candidate. | Verified | The three candidate logs record `cargo fmt --check` and locked Clippy with `-D warnings`. `deny.log` records cargo-deny 0.20.2, `cargo deny --locked check`, and passing advisories, bans, licenses and sources. Its exit receipt is 0 at the candidate. Cargo-machete also passed. |
| 2 | Path matcher, scope classifier, personal-path classifier and guard range mutations are enumerated and accounted for. | Verified | `mutations-final.json` reconciles 3 matcher, 14 scope, 13 personal-path and 35 guard-range identities. Tests caught 55. The compiler rejected nine. The only viable survivor is individually justified as equivalent. |
| 3 | Baseline and shard runs identify the actual selection, revision, runner and outcomes. | Verified | The release validator reads the raw shard receipts using the retained reconciler. It checks selected versus executed mutant identities, candidate inputs, baseline results, command arguments and exit classes. |
| 4 | An incomplete mutation run, unexplained survivor or timeout cannot certify REL-03. | Verified | The genuine receipt has zero timeouts and zero unexplained survivors. `verify-controls` independently rejects wrong scope and missing or duplicated mutation evidence. The sole survivor compares equal to the original on all three Git versions with differing negative controls after removing the overrides. |
| 5 | Every required scenario side executes, Rust preserves recorded outcomes, and fixed cases retain their oracle defect. | Verified | Each lane ran 118 Rust and 84 oracle sides. The logs report zero disabled Rust sides. `scenario.rs` judges Rust against the expected outcome and rejects a fixed oracle case if it already meets that outcome before checking the recorded defect. |
| 6 | The DevFlow handoff gives measured results or blockers by operation, base state, review item and asset. | Verified | The retained report validates against 64 exact review rows, nine dispositions, lifecycle and base receipts, setup and chain outcomes, and the ignored-file matrix. |
| 7 | Git 2.55.0, pinned CI Git and current Git each run the full suite with actual child executable evidence. | Verified | Git 2.55.0, 2.56.1 and 2.98.0 each passed 2,187 tests. Five fixture traces per lane record Git paths and fingerprints, including fixture PATH replacement. The floor rejects 2.56.1. Separate cached-image probes identify the DevFlow and WSX CI Git versions. |
| 8 | The stock and WSX-provisioned runs identify the branch and worktree they used. | Verified | `tracer.json` records stock success, stock refusal after WSX creates the branch, and an adapted real runner consuming the WSX path. Incorrect path and branch controls were rejected. |
| 9 | Each lifecycle operation has executable identity, exit, JSON and before/after state or a prerequisite blocker. | Verified | The retained lifecycle receipts cover ten cases, including reattachment, a live sibling, safe cleanup, unique-work refusal and a separate forced discard. The handoff validates those exact rows. |
| 10 | Trial work started before independent release checks. | Verified | The retained trial candidate build log predates the early baseline format log. The trace and lifecycle receipts predate the measured release matrix. |
| 11 | Base, setup and chaining results expose which caller states the CLI can distinguish. | Verified | `states.json` records nine base cases, nine setup rows and both chain trajectories, with actual outcomes and refs. The handoff identifies ambiguous base verdicts and exposure of the parent after `land` then `new`. |
| 12 | Ignored-file findings have byte and ref evidence and preservation controls. | Verified | `loss.json` contains the six WSX ignored-file loss cases, three unignored refusals and three raw Git controls. A separate noncolliding witness is checked. |
| 13 | Proven silent loss blocks affected DevFlow adoption while the WSX gate stands on its own. | Verified | The exact operation rows block `sync`, `update` and `land` where settings collide. A fabricated ready row fails handoff validation. The independent Rust gates pass. |
| 14 | The DevFlow review cases are traceable through the merged PR and scoped dispositions. | Verified | The raw inventory and replay attachments cover the stated issues, overlaps and fourth-round findings of merged PR #665. A substituted receipt reference fails validation. |
| 15 | Every spike asset has a covered, port or drop disposition with owner, rationale and reference. | Verified | The verified handoff contains all nine exact asset rows and validates their references against the replay evidence. |
| 16 | Applicable WSX regressions are registered and have failing controls. | Verified | `verify-scenarios` reconciled seven exact named nextest results and their negative controls. The isolated-fetch scenario checks the victim ref and incoming tag and is present in the Rust registry. |
| 17 | The complete DevFlow handoff was available before blocking release gates started. | Verified | Handoff commit `cba9fd8` predates the recorded Plan 14-04 start and is an ancestor of the first measured release commit. The mutation run also started after the handoff. |
| 18 | The signed sync scenario runs on Rust with the original signature expectations. | Verified | The signing registry marks both sides enabled. The scenario expects the merge signed and the fetched commit unsigned. Both named sides appear in the full measured inventories. |
| 19 | Final evidence measures the integrated candidate and rejects stale evidence. | Verified | The final receipts bind the candidate and raw attachments. After integration the full matrix and all mutation shards were rerun. Git proves equality of tracked release inputs after the evidence-only review fixes. The stale-candidate, filtered-argv and alternate-Git controls were rejected. |

## Artifacts and wiring

GSD's artifact probe passed all 16 plan entries. The generic name-based link probe did not recognize the seven semantic links. Direct wiring and observed output establish each link below.

| From | To | Verified wiring |
| --- | --- | --- |
| `trial_lifecycle.py` | `docs/json/new.v1.schema.json` | The live `new` result supplies the schema's branch, worktree and tip. `branch_path` checks the returned branch and tip with Git at the returned path. |
| `trial_loss.py` | `docs/sync.md` | The script measures the documented overwrite behavior with before/after bytes, ignored and unignored collisions, and a noncolliding witness. |
| `trial_replay.py` | Rust scenario registry | `verify-scenarios` compares exact nextest names to the receipt inventory. The added `sync::isolated_fetch_with_symbolic_destination::rust` is enabled in the Rust-only registry. |
| `tests/harness/signing.rs` | `tests/harness/scenario.rs` | The signing registry wires both sides to the shared scenario execution and judging machinery. The named outcomes ran in all three inventories. |
| `src/guard/mod.rs` | `src/git/range.rs` | The guard calls `Repo::range_commits` with its selected bounds and feeds the returned identities to `commit_paths` before judging paths. |
| `14-DEVFLOW.md` | Phase 15 roadmap handoff | The roadmap names this report as a prerequisite to cutover and requires decisions on the affected rows. |
| `14-RELEASE-GATES.md` | REL-03 | The report's format, Clippy, deny and scoped mutation verdicts are independently reconciled against the raw receipts. |

The Python gates consume measured process results and actual Git object identities. The handoff renderer verifies the candidate report before replacing the retained file. Its failed-render control preserves the prior bytes.

## Independent checks

The evidence directory is `target/gsd/phase-14/run-ng8x5_n9` under the primary WSX workspace. The full release suites and mutation runs were not repeated during this verification because the committed tested-input tree matches the candidate.

| Check | Observed result |
| --- | --- |
| `release_evidence.py verify` | Exit 0. Accepted 6,561 test runs, 202 scenario sides per lane and all 65 selected mutations. |
| `release_evidence.py verify-controls` | Exit 0. All 38 independently altered receipts were rejected, including filtered or duplicate invocations, unexpected Git paths and wrong child arguments. |
| `trial_replay.py verify-handoff` | Exit 0. Reconciled 64 review rows and nine asset dispositions. |
| `trial_replay.py verify-handoff-controls` | Exit 0. All 18 controls were rejected, including missing or contradictory measured rows and an invalid render that preserved the prior report. |
| `trial_replay.py verify-scenarios` | Exit 0. Reconciled seven exact named results and their negative controls. |
| Git input and oracle diff | Empty candidate-to-tip diff for tracked release inputs. The trial-to-tip diff leaves the legacy CLI, vendored oracle, sandbox and workspace scripts unchanged. |

The raw release receipt SHA-256 is `86518c76172dabc4dc8466ee93787ceb8956634f07ab16ee62beaa1025a2b146`. The raw mutation receipt SHA-256 is `5a755e6764f5452ab85fcfc8869c80b553d43215953422a524d63e85d128cbef`. The verifier checks raw evidence paths, child executable provenance and attachment digests. The four initial review findings are recorded as fixed. The re-review at `acf9beba` reported no new findings.

## Requirements and decisions

REL-03 is satisfied by the candidate-bound lint, formatting, advisory and scoped mutation evidence. All six plans declare REL-03 and the traceability table adds no other Phase 14 requirement. GSD's decision coverage gate found all eight trackable decisions honored.

## Test quality and scope

The 26 skips per lane are outside the 202 required scenario sides. Rust checks use explicitly recorded expectations and the independent oracle. The disposable runner trial checks live Git refs, paths, exits and bytes. The runner observer and service-manager double establish the fixture boundary, which does not exercise a live DevFlow service or operator repository. Cargo-mutants evidence measures the listed mutations on the pinned candidate and measured Git versions.

The negative controls enforce the prohibition on certifying incomplete mutation runs. The separate cutover prohibition is enforced within this phase's local workflow scope by the roadmap boundary, explicit blocked dispositions and preservation of the legacy and oracle code. The verdict records readiness evidence. Phase 15 owns cutover and retirement, and the operator retains ignored-file handling, named-base and mandatory WSX versus fallback decisions before adoption. Those are handoff outcomes.

## Gaps and human verification

No Phase 14 verification gaps or human test items were found. Phase 15 must recheck affected rows on its installed build before adoption. The previously deferred early-phase verification refresh remains queued before the milestone audit.
