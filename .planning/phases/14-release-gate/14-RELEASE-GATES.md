# Phase 14 release gate

## Measured release gates

<!-- phase14-gates:start -->
Measured candidate `220440c013b8af296edf5b8a03b8703eca06229d`.

| Check | Measured result |
| --- | --- |
| Formatting | Passed |
| Clippy | Passed |
| Dependency checks | Passed |
| Scenarios | 118 Rust, 84 oracle, 0 disabled Rust sides |
| Git 2.55.0 (floor) | 2,187 tests passed |
| Git 2.56.1 (pinned) | 2,187 tests passed |
| Git 2.98.0 (current) | 2,187 tests passed |
| Scoped mutation | 65 listed and executed, 55 caught, 9 compiler-unviable, 1 equivalent, 0 timeouts |
<!-- phase14-gates:end -->

The native, pinned-image and floor jobs all exited 0. Their unfiltered test suites took 458.518s, 475.945s and 525.938s respectively. All 26 ignored tests in each inventory are outside the required scenario sides.

## Tested inputs and replay

The Phase 14 branch selected `220440c013b8af296edf5b8a03b8703eca06229d` after integrating `09c2e92`. The prior release tests measured `ea3a801`. The integrated tree changes `CONTRIBUTING.md`, `scripts/check-in-container.sh`, `scripts/run-noting-oom.sh`, and `tests/gate_controls.rs`. Plan 14-06 reran the full suites and all mutation shards on the integrated candidate. The verifier compares its complete tested-input tree to the branch tip before accepting measurements after planning updates.

The native lane runs `scripts/check.sh all` inside an outer `buildq` ticket with pinned real Cargo and the normal host user namespace. This route lets the fixture tests replace `PATH` and `CARGO_HOME` while still reaching the intended compiler. The pinned lane runs `scripts/check-in-container.sh all`. The floor lane runs the same `scripts/check.sh all` through the OOM-reporting wrapper in a disposable pinned container. Its Git executables, helpers and templates come from the verified DevFlow image. Each lane uses a separate clean checkout and target store. The separate dependency invocation is `timeout 7200 buildq run -- scripts/check.sh deps` and exited 0. Cargo-machete also passed.

| Git lane | Executable | Provenance |
| --- | --- | --- |
| Exact minimum 2.55.0 | `/usr/local/bin/git` | DevFlow image `sha256:4b356e56d256b8e835c7e08b2aef302cc92b7c459e5705ac36a6e6d090955f00` in the pinned WSX container |
| Pinned 2.56.1 | `/usr/local/bin/git` | WSX CI image `sha256:b7d424781c0e8b5b2897f0c57cb69a15675cc2bbd260be24dce6e0672914830e` |
| Current host 2.98.0 | `/usr/bin/git` | Native isolated checkout, Rust 1.99.1, nextest 0.9.148 and cargo-deny 0.20.2 |

The fixed PATH, signed Rust sync, oracle sync, installed hook and forwarding-wrapper probes record actual child executions. The unmodified pinned image reported Git 2.56.1 and failed the exact 2.55.0 gate. The nextest inventory and JUnit results track every selected test and each required Rust and oracle side. Passing fixed-case oracle checks establish that the recorded defects were still observed. DevFlow uses Git 2.55.0 in the pinned Test image and the measured hosted Service job used Git 2.56.1. The original trial also records Git resolved by the DevFlow process and agent.

## Mutation reconciliation

Each shard used an unmutated baseline, a scope-limited executable inventory, locked Cargo input and nextest with `--no-tests=fail`. The final shards ran under buildq. The receipt retains every exact argument vector, baseline, mutant identity, outcome and supporting log.

| Scope | Listed and executed | Caught | Compiler-unviable | Equivalent | Timeouts | Exit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Path matcher | 3 | 3 | 0 | 0 | 0 | 0 |
| Scope classifier and cut callsite | 14 | 13 | 1 | 0 | 0 | 0 |
| Personal paths, drop, rename and retry | 13 | 13 | 0 | 0 | 0 | 0 |
| Guard range and verdict | 14 | 10 | 4 | 0 | 0 | 0 |
| Git range and path parsing | 21 | 16 | 4 | 1 | 0 | 2 |

`src/git/range.rs:333:9: replace Repo::no_history_files -> (PathBuf, PathBuf) with (Default::default(), Default::default())` was the only survivor. The original exports paths below the regular common-directory `HEAD` file and the mutant exports empty paths. Both explicitly set the overrides. The same measured Git binaries produced identical command status, stdout and stderr for complete history, a grafted range and its path listing, an active shallow marker, and a shallow clone. Removing the overrides changed the expected controls. The unchanged override implementation and the final rerun justify equivalence. Cargo-mutants records this survivor as missed, which accounts for exit 2 in the Git range shard.

## Evidence custody and follow-up

The primary WSX workspace retains `target/gsd/phase-14/run-ng8x5_n9`. The `final-06-220440c013b8af296edf5b8a03b8703eca06229d` directory contains the rerun commands, full logs, nextest inventories, JUnit outputs, executable digests and fixture traces. The separate `mutations-final.json` records the final mutation scope. The run root's `final.json` binds the eight release checks to the tested candidate and the raw evidence. Its verifier rejects an ungrounded ready result.

The positive receipt passed before promotion. The same entry point rejected 31 independent controls, including omission and duplication of each required check ID, a valid but wrong commit, a fabricated ready receipt, stale inputs, changed invocations and exits, wrong Git version or executable digest, an omitted scenario, a wrong mutation scope, and altered report text. The retained `verify-controls.log` gives each rejection.

| Receipt | SHA-256 |
| --- | --- |
| `final.json` | `86518c76172dabc4dc8466ee93787ceb8956634f07ab16ee62beaa1025a2b146` |
| `mutations-final.json` | `5a755e6764f5452ab85fcfc8869c80b553d43215953422a524d63e85d128cbef` |

Phase 14 rechecked foundation formatting, Clippy and dependencies, oracle execution and Git compatibility on shared inputs. The historical verification refresh for Phases 1–3 and 03.1 is still queued for after the last shared-file change and before the milestone audit. [Pending refresh record](../../todos/pending/2026-11-04-re-verify-phases-1-3-before-milestone-audit.md).

Phase 15 owns cutover and oracle retirement. DevFlow adoption of operations with unresolved silent loss remains an operator decision. The DevFlow handoff lists `sync`, `update`, and `land` as blocked when ignored settings collide. [DevFlow handoff](14-DEVFLOW.md).
