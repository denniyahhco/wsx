---
phase: "14"
slug: "release-gate"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-30"
---

# Phase 14 Validation Strategy

## Test Infrastructure

| Property | Value |
| --- | --- |
| Framework | Rust nextest, cargo-mutants, disposable Git and DevFlow CLI fixtures |
| Config | `.config/nextest.toml`, CI and devcontainer pins |
| Quick run | `scripts/check.sh test -E 'test(=registry::rust_sides_not_enabled)'` |
| Full suite | `scripts/check.sh all`, `scripts/check.sh deps`, Git matrix and scoped mutation pass |
| Runtime | Measure the trial, matrix and mutation jobs independently through buildq |

## Sampling Rate

Run the relevant fixture or named test after each change. Require the full suite after affected waves and current-tip evidence before verification. Record the command exit and inputs for every result. The registry command's exit establishes that its test ran. Inspect its emitted count to establish zero missing Rust sides.

## Evidence custody and execution order

- Before dispatch, the execution orchestrator resolves the canonical primary WSX workspace through `git worktree list --porcelain` and verifies it shares the expected Git common directory and origin. Use the canonical workspace, not the worker's checkout, as `WSX_PHASE14_WORKSPACE`. With `umask 077`, create an owner-only, unique run directory using `mktemp -d` under that workspace's ignored `target/gsd/phase-14/` evidence store. Verify resolved containment and refuse a symlinked or non-owned base. The resulting absolute run directory is `WSX_PHASE14_EVIDENCE`. Keep executed repositories, credentials-free child HOME/XDG and temporary controls in isolated scratch under the runner's `TMPDIR`. Copy sanitized evidence to the persistent run directory before scratch or a worker checkout is removed.
- The orchestrator writes an owner-only execution descriptor in that directory with the unique run ID, canonical WSX workspace and common directory, authorized phase ref, DevFlow source root and immutable trial candidate. Supply the exact descriptor path and values as part of every worker and verifier dispatch, including resumed execution. A worker asserts its own checkout shares the expected repository history and uses the descriptor's absolute paths, regardless of its working directory or inherited environment. A missing descriptor, wrong run ID or unwritable evidence directory blocks measurement. Never choose the latest listing or an old run as fallback.
- Resolve `WSX_PHASE14_DEVFLOW_ROOT` from the canonical WSX workspace's parent and confirm DevFlow repository identity, its source revision and merged #665 ancestry. If a configured source lives elsewhere, pass and verify its canonical path explicitly. All `$WSX_PHASE14_DEVFLOW_ROOT/...` references in the plans are relative to this verified source root. Trial only disposable copies. Verify the original candidate with `git rev-parse --verify <authorized-trial-ref>^{commit}` before dispatch and pass that full OID as `WSX_PHASE14_TRIAL_CANDIDATE`. For final checks, the orchestrator separately resolves the authorized integrated Phase 14 candidate from the primary workspace's Git refs and passes that exact commit as `WSX_PHASE14_CANDIDATE`. Receipt fields never establish the expected candidate.
- One plan owns each evidence filename and its raw attachments. Record argv and exits at execution, resolved binaries, source SHA and tested input fingerprints, evidence digests, and exact replay or blocker details. Promote a completed receipt atomically from a staging file within the run directory. Keep receipts under the orchestrator's custody through verification, with their absolute locations and digests in the relevant summary. Retain the report and compact measured findings on the workspace branch so worker deletion or a blocked release gate cannot strand them.
- Plans 14-01, 14-02 and 14-03 advance the same `14-DEVFLOW.md` in order. Record measured results or precise trial blockers incrementally. Their completion cannot depend on a release lane verdict. After the tracer starts, the orchestrator may start independent release commands against an identified clean candidate with a separate bounded background job through buildq and write the result in its owned run subdirectory. Formal release gates consume or repeat affected runs only after the trial path has durably delivered the full handoff. Preserve job ownership and continue the trial if a background release command fails. Complete the final release readiness verdict only after all required checks are measured.

## Verification Map

| Requirement | Test type | Evidence | Status |
| --- | --- | --- | --- |
| DevFlow trial and handoff | Disposable CLI integration | Stock DevFlow control, candidate versions and identities, operations, base-state receipts, ignored-file byte and ref controls, case ledger and asset dispositions | Passed |
| REL-03 formatting, lint and dependencies | Repo checks | Exits and commands from `scripts/check.sh all` and `scripts/check.sh deps` recorded for the milestone tip | Passed |
| REL-03 mutation scope | Mutation testing | Candidate inventory reconciles with outcomes. Baseline passes, timeouts are resolved, and each equivalent survivor is justified individually | Passed |
| Oracle and Rust scenarios | Registry and parity suite | Zero disabled Rust sides from output, all enabled sides run, and fixed oracle outcomes differ from expected Rust outcomes for the recorded reason | Passed |
| Git compatibility | Full suite under each Git lane | Actual executable path and version including fixed PATH fixtures, exit and tested tip for minimum, pinned and current Git | Passed |

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 14-01-01 | 01 | 1 | REL-03 context | T-14-01 / T-14-02 | Actual agent path and executable provenance inside scratch | CLI | `trial_lifecycle.py tracer` writes to the absolute evidence directory | Task 14-01-01 creates | Passed |
| 14-01-02 | 01 | 1 | REL-03 context | T-14-01 | Lifecycle refs and safety controls use local origin with detailed handoff | CLI | `trial_lifecycle.py matrix --handoff` | Task 14-01-01 creates | Passed |
| 14-02-01 | 02 | 2 | REL-03 context | T-14-03 | Proven base state and corresponding exit/ref observation | CLI | `trial_states.py --out … --handoff …` | Task 14-02-01 creates | Passed |
| 14-02-02 | 02 | 2 | REL-03 context | T-14-04 | Lost bytes are distinguishable from preservation and refusal | CLI | `trial_loss.py --out … --handoff …` | Task 14-02-02 creates | Passed |
| 14-03-01 | 03 | 3 | REL-03 context | T-14-05 | Printed commands run under isolated refs and paths | CLI | `trial_replay.py run --inventory … --out …` | Task 14-03-01 creates | Passed |
| 14-03-02 | 03 | 3 | REL-03 context | T-14-06 | Required exactly named replay selectors have actual results | Scenario | Named replay-side commands and `trial_replay.py verify-scenarios` | Task 14-03-02 adds verification entry point | Passed |
| 14-03-03 | 03 | 3 | REL-03 context | T-14-05 / T-14-06 | Complete trial handoff remains available independently of the release verdict | Receipt and controls | `trial_replay.py verify-handoff` and `verify-handoff-controls` with independent inventory and trial candidate | Task 14-03-03 adds verification entry points | Passed |
| 14-04-01 | 04 | 4 | REL-03 | T-14-07 | Signed sync Rust scenario executes with the unchanged expectations | Scenario | `scripts/check.sh test -E 'test(=signing::sync_merge_signed::rust)'` | Existing test must be enabled | Passed |
| 14-04-02 | 04 | 4 | REL-03 | T-14-07 | Full suite and oracle identity reconciliation reject missing sides | Repo gates | `scripts/check.sh all`, `scripts/check.sh deps`, structured registry and JUnit checks | Existing commands | Passed |
| 14-04-03 | 04 | 4 | REL-03 context | T-14-08 | Compatibility lanes verify actual child Git | Matrix | `scripts/assert-image-parity.sh`, `scripts/check-in-container.sh all` and full minimum/current lanes | Existing commands, task supplies receipts | Passed |
| 14-05-01 | 05 | 4 | REL-03 | T-14-09 | Required exact mutants enumerated and baseline observed | Mutation | `cargo mutants --list --json` and actual scoped nextest run described in plan | Existing runner, task supplies receipts | Passed |
| 14-05-02 | 05 | 4 | REL-03 | T-14-10 | Identity controls and survivor review fail closed | Mutation | Exact cluster, identity and survivor predicates over `$WSX_PHASE14_EVIDENCE/mutations.json` in plan | Task 14-05-02 supplies receipt | Passed |
| 14-06-01 | 06 | 5 | REL-03 context | T-14-12 | Refresh affected handoff rows with candidate provenance and exact case coverage | Receipt and controls | `trial_replay.py verify-handoff` and `verify-handoff-controls` against the independently resolved final candidate | Existing from 14-03 | Passed |
| 14-06-02 | 06 | 5 | REL-03 | T-14-11 | Exact Git candidate identity, raw artifact integrity and all required check results | Receipt and controls | `release_evidence.py verify` and `verify-controls` with the independently resolved final candidate | Task 14-06-02 creates | Passed |

## Wave 0 Requirements

- [x] Prepare disposable DevFlow test fixtures with a local origin and a provenance-verified candidate WSX install.
- [x] Establish Git executable provenance for normal and fixed PATH environments.
- [x] Confirm the independent rejection controls for trial and release evidence before relying on their results.

## Manual-Only Verifications

Operator judgment is required before adopting operations with demonstrated silent loss or changing the CLI contract. Report the evidence and continue independent release checks.

## Validation Sign-Off

- [x] Map every task to an automated verification or a documented operator checkpoint.
- [x] Record all applicable failing controls.
- [x] Reconcile the verification map with the approved plan and run it on the milestone tip.
- [x] Set Nyquist status from observed results.

**Validation:** Evidence verified 2026-12-30

All 14 mapped tasks have observed controls in 14-01-SUMMARY.md through 14-06-SUMMARY.md. The milestone-tip receipt was verified by 14-RELEASE-GATES.md and the candidate validator. Operator decisions about DevFlow adoption remain in 14-DEVFLOW.md.

## Validation Audit 2026-12-31

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
