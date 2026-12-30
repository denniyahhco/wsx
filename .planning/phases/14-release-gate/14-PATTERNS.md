# Phase 14: Release gate - Pattern Map

- **Mapped:** 2026-12-30
- **WSX source:** `ed245ad`
- **DevFlow source:** `9878cc5`

## File Classification

The plans will decide names for new trial and evidence fixtures. Existing production code is reference material unless trial evidence warrants a scoped repair.

| Planned artifact or touchpoint | Role | Data flow | Closest tracked analog | Match quality |
| --- | --- | --- | --- | --- |
| Disposable DevFlow trial fixture and launcher observer | Integration test | Child processes and file I/O | `../devflow/crates/devflow-cli/tests/auto_chain_flag_e2e.rs` and `../devflow/crates/devflow-cli/tests/common/mod.rs` | Same runner and observer seam |
| Trial regressions in the matching `tests/harness/` module | Integration test | Git fixture, CLI invocation, outcome comparison | `tests/harness/worktree.rs` and `tests/harness/sync.rs` | Same harness and CLI outcomes |
| Git compatibility runner and receipts | Verification utility | Batch commands and process provenance | `scripts/check-in-container.sh` and `.planning/phases/11-commit-guard-and-hook-installation/11-04-SUMMARY.md` | Same isolation and tool floor, with a new full-suite requirement |
| Scenario completeness check and receipts | Verification utility | Test inventory and result reconciliation | `tests/harness/registry.rs`, `tests/harness/scenario.rs` and `.config/nextest.toml` | Same test and expected outcome model |
| Mutation run and release evidence validation | Verification utility | Inventory and result validation | `.planning/phases/07-workspace-sync/07-10-SUMMARY.md` and `.planning/phases/10.1-git-compatibility-by-command/matrix.py` | Same controls, different scope and evidence schema |
| `14-DEVFLOW.md` | Handoff report | Command receipts to operation verdicts | `../devflow/.planning/spikes/002-wsx-git-offload/README.md` and `.planning/phases/11-commit-guard-and-hook-installation/11-04-SUMMARY.md` | Table and provenance patterns, new actual operation results |

## Pattern Assignments

### Disposable DevFlow trial and handoff

`../devflow/crates/devflow-cli/tests/auto_chain_flag_e2e.rs:116-135` has a child observer that handles version probes, records an observation from the agent's cwd to a receipt outside the repo, then emits a real protocol result. Its fixture at `:221-276` canonicalizes the repo and commits a minimal plan, seeds a confirmed canary and bounds the stage with `state.stop_until = Some(Stage::Code)`. Its actual launch at `:280-315` uses `common::hermetic_devflow`, sets child cwd and PATH, and invokes `__runner --project … --phase …`. `RunnerChild` at `:195-205` reaps the child on exit. `../devflow/crates/devflow-cli/tests/common/mod.rs:680-699` provides the child HOME/XDG scrub.

Compare the ordinary `devflow start` control to any disposable runner fixture. In the latter, replace the observed setting with actual cwd, branch/ref, `git` and `wsx` identity and an independently checked repo side effect. The fake-bin source at `common/mod.rs:734-744` hardcodes links to `/usr/bin/git` and `/usr/bin/sh`. Resolve the intended Git explicitly for the trial receipt if adopting the helper's pattern. The `new` result already declares `branch`, `worktree`, `tip`, `sync` and `refusal` in `docs/json/new.v1.schema.json:69-104`. Feed its returned branch/path into the trial and use the known alternate path as a control.

Use the spike's tracked operation and asset lists in `../devflow/.planning/spikes/002-wsx-git-offload/README.md` as inputs. Follow the candidate SHA, commands, observations and exact blocker layout in `11-04-SUMMARY.md:168-179`. Each `14-DEVFLOW.md` operation/state row needs the expected caller action, actual JSON/exit, refs and path or file bytes where applicable, and a receipt reference. The stock launch, adapted runner, issue replays and asset dispositions each need their own evidence. The spike supplies hypotheses and the new trial supplies verdicts.

### WSX scenario regressions and oracle completeness

`tests/harness/worktree.rs:24-49` records `.worktrees/feature/phase-1` and `.worktrees/phase-1` as different expected paths. Registration at `:814-824` shows the applicable forms:

```rust
scenarios! {
    self_test: oracle, rust_enabled;
    // …
    update_fast_forwards_in_a_no_gsd_repo: rust_only, rust_enabled;
    // …
}
```

`tests/harness/sync.rs:1253-1285` shows the overwrite fixture precondition: locate the repo's `info/exclude` using Git, write distinct bytes, and require a successful `git check-ignore -q` before the action. Its `develop_checkout_then_advance` at `:1366-1388` verifies the linked holder's actual branch before advancing the integration ref. The expected outcome can couple exact ref snapshots and file-byte assertions. `tests/harness/fixture.rs:470-529` supplies `checkout`, `git`, `git_ok` and byte-oriented `write` for these fixtures. Use independent fixtures for the noncolliding direction and each operation whose layout changes the result.

`tests/harness/registry.rs:131-175` prints `Rust side not enabled (<N>):` and asserts that the report describes its actual disabled entries. The selector itself succeeds for a positive count. Read the emitted exact zero count and check a nonempty scenario inventory and test completion. `.config/nextest.toml:11-19` emits JUnit and retains the registry output. `tests/harness/scenario.rs:629-650` provides the fixed-case check:

```rust
if matches!(case.class, Class::Fixed { .. }) && against(expected_of(case)).is_empty() {
    return Err(CaseFailure::FixedPassesOnOracle);
}
oracle_target(case)
```

The oracle also has to match the recorded outcome, including supplied stderr checks (`:652-679`). A green fixed-case oracle test means the recorded difference was reproduced. Keep the existing expectations and corroborate actual execution of both applicable sides.

### Git compatibility and release commands

`tests/harness/env.rs:27-32,145-163` constructs a child environment with local file transport, fixture Git configuration and the fixed `/usr/local/bin:/usr/bin:/bin` PATH. `tests/harness/hermeticity.rs:589-605` measures Git through that environment and only asserts the lower bound. The new lane receipt needs exact `2.55.0` resolution when claiming the floor. `src/git/testing.rs:415-429,472-495` shows direct system-directory discovery and a fake Git child PATH. Account for intentional doubles and forwarding wrappers explicitly.

Use the Phase 11 disposable image overlay evidence pattern (`11-04-SUMMARY.md:168-179`) for Git executable and exec-helper identity, and `scripts/check-in-container.sh:66-96` for per-checkout volumes and read-only common Git metadata. Reprobe the current image digest and binary selection. Historical Phase 11 floor results were selectors. For the Phase 14 floor lane run the full suite after establishing the same actual system-path resolution in subprocesses. `scripts/check.sh:160-219` provides formatting, locked Clippy and nextest with `--no-tests=fail`, and the separate locked cargo-deny check. `scripts/assert-image-parity.sh` covers workflow image consistency.

### Mutation and gate evidence

`.planning/phases/07-workspace-sync/07-10-SUMMARY.md:85-103,122-130` records the pass head, listed and tested set equality, dispositions and individual equivalent survivor reasons. Its same-count swap control caught tampering that counts alone miss. Carry that check to structured `mutants.json` and `outcomes.json`, retaining the listed selection, actual invocation, independent baseline and each outcome category. Use traceable identities to reconcile each required scope and make any timeout or missing evidence visible. This is a pattern for the new Phase 14 target selection, whose exact scope is in `14-RESEARCH.md`.

`.planning/phases/10.1-git-compatibility-by-command/matrix.py:120-142,287-355` models command identity, Git and helper digests, and CI receipt checks. Its companion `test_shipping_matrix.py:47-69` independently mutates a passing record's hook control, refusal invocation, CI status and package provenance. Reuse the one-field-at-a-time verification pattern for Phase 14 source freshness, rule coverage, baseline and result controls. The Phase 10.1 schema is historical and its command list is specific to that phase.

## Shared Patterns

- Run commands in isolated child environments with disposable config, local origin and canonical cwd. Keep receipts outside the mutated checkouts and tie each assertion to the actual process and path.
- Validate fixture preconditions before the action. Record complete relevant refs, exit, JSON and affected bytes on both sides of the action. Falsify an evidence claim on copied inputs independently.
- Record exit statuses, tool fingerprints and the tested revision with each result. Rerun affected checks after source or fixture changes before final verification.

## No Exact Analog

| Artifact | Role | Reason |
| --- | --- | --- |
| Full Phase 14 trial and `14-DEVFLOW.md` | Integration trial and handoff | The prior spike is an investigation plan. The stock compatibility result, actual installed-binary receipts and operation verdicts are Phase 14 deliverables. |
| Phase 14 full minimum-Git suite and mutation scope | Release gate | Earlier receipts cover different command sets and mutation targets. Phase 14 requires evidence on the final candidate and full floor suite. |

**Analog search scope:** Tracked WSX harnesses, verification scripts, Phase 07/10.1/11 evidence, and tracked DevFlow runner test fixtures. The current WSX Graphify report guided source lookup. Assertions and line references were checked in the tracked files.
