---
phase: 02-oracle-harness
verified: 2026-12-14T23:15:05Z
status: gaps_found
score: 3/5 must-haves verified
verified_head: "81557ea8b49949daead394ddf8fcc2cedbb9d37b"
covered_files:
  - ".config/nextest.toml"
  - ".devcontainer/Dockerfile"
  - ".planning/REQUIREMENTS.md"
  - ".planning/ROADMAP.md"
  - ".planning/phases/02-oracle-harness/02-01-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-01-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-02-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-02-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-03-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-03-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-04-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-04-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-05-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-05-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-06-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-06-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-07-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-07-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-08-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-08-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-09-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-09-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-10-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-10-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-11-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-11-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-12-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-12-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-13-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-13-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-14-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-14-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-15-PLAN.md"
  - ".planning/phases/02-oracle-harness/02-15-SUMMARY.md"
  - ".planning/phases/02-oracle-harness/02-CONTEXT.md"
  - ".planning/phases/10-pr-cut-refusal-gates/10-CONTEXT.md"
  - "CLAUDE.md"
  - "CONTRIBUTING.md"
  - "Cargo.lock"
  - "Cargo.toml"
  - "deny.toml"
  - "rust-toolchain.toml"
  - "scripts/check-in-container.sh"
  - "scripts/check.sh"
  - "scripts/install-tools.sh"
  - "src/cut/backup.rs"
  - "src/main.rs"
  - "tests/gate_controls.rs"
  - "tests/harness/action.rs"
  - "tests/harness/check.rs"
  - "tests/harness/contract.rs"
  - "tests/harness/coverage.rs"
  - "tests/harness/cut.rs"
  - "tests/harness/env.rs"
  - "tests/harness/fixture.rs"
  - "tests/harness/guard.rs"
  - "tests/harness/guard_env.rs"
  - "tests/harness/hermeticity.rs"
  - "tests/harness/if02_runtime.rs"
  - "tests/harness/main.rs"
  - "tests/harness/oracle.rs"
  - "tests/harness/outcome.rs"
  - "tests/harness/provenance.rs"
  - "tests/harness/registry.rs"
  - "tests/harness/rust.rs"
  - "tests/harness/scenario.rs"
  - "tests/harness/signing.rs"
  - "tests/harness/sync.rs"
  - "tests/harness/worktree.rs"
  - "tests/oracle/LICENSE"
  - "tests/oracle/README.md"
  - "tests/oracle/check-workspace-divergence.sh"
  - "tests/oracle/cut-pr-branch.sh"
  - "tests/oracle/hooks/pre-push"
  - "tests/oracle/oracle.patch"
  - "tests/oracle/phase-worktree.sh"
  - "tests/oracle/sync-workspace.sh"
covered_digest: "v4:sha256:689e12603640bc83b01902a6603d76346af5aba8990a58d0196b1baca03a6da6"
behavior_unverified: 0
overrides_applied: 0
must_haves:
  truths:
    - "`tests/oracle/` holds devflow's `sync-workspace.sh`, `phase-worktree.sh`, `cut-pr-branch.sh`, `check-workspace-divergence.sh` and the `pre-push` personal-path policy from a recorded devflow commit. They are MIT-attributed and adapted by one documented patch, and each script's self-test scenario runs it against a fixture and passes. One scenario definition runs against the oracle, the Rust binary or both, selected per scenario, from `cargo nextest`"
    - "Scenarios are hermetic. With a global hook and global git config planted where the host's would be, a scenario's commits and outcomes are unchanged and the hook never fires, while a control scenario wired to the planted config sees it fire. Signing is pinned locally, and `cargo llvm-cov` reports coverage for code that only the spawned binary executes"
    - "Every scenario states its expected outcome explicitly: exit code, ref names, commits as full message + author + author date + committer name/email + tree, signature presence, and files on disk. The oracle's outcome is recorded in the scenario itself. Changing any one expected field makes the scenario fail, and the runner rejects a scenario whose only expectation is \"same as the oracle\""
    - "The runner enforces the difference classes and the guard controls. A `fixed:` scenario fails the suite if it passes on the oracle, or, once its Rust side is enabled, if it fails on Rust. A `regression:` scenario must be a refusal. A guard scenario lacking either a known-positive control or a clean control is rejected"
    - "Each HARN-06 case is a scenario with a control, run against the oracle with its outcome recorded wherever the oracle implements that behaviour; a case it lacks is marked Rust-only. The cases are: merge commits (including a conflict resolved by adding a personal file), squash-merged PRs, fork remotes (base `upstream`, push `origin`, no `origin/<integration>`), scoped and unscoped commits in one cut, a repo with no GSD, devflow or agent files, non-ASCII, newline and non-UTF-8 path names, and an existing PR branch with extra commits. The runner reports by name every scenario whose Rust side is not yet enabled"
re_verification:
  previous_status: passed
  previous_score: 5/5
  previous_report_commit: "d50053d1555130fdbeb0c5d4c24e6c3f99dfb9f8"
  gaps_closed: []
  gaps_remaining:
    - "An existing backup can satisfy an expectation for a new backup."
    - "A regression can require a Rust-only ref write."
  regressions:
    - "SC3: Timestamped ref expectations introduced for forced cuts can match a ref that existed before the action."
    - "SC4: Rust-only ref overlays bypass the refusal check."
gaps:
  - truth: "Every scenario states its expected outcome explicitly: exit code, ref names, commits as full message + author + author date + committer name/email + tree, signature presence, and files on disk. The oracle's outcome is recorded in the scenario itself. Changing any one expected field makes the scenario fail, and the runner rejects a scenario whose only expectation is \"same as the oracle\""
    status: failed
    reason: "An earlier same-tip backup satisfies a new timestamped backup expectation. Keeping an earlier backup and creating the correct suffixed ref produced RefSet and RefTip mismatches."
    artifacts:
      - path: "tests/harness/outcome.rs"
        issue: "with_rust_refs replaces a matching exact expectation and compare_refs can match a name already present in the before snapshot."
      - path: "tests/harness/cut.rs"
        issue: "The enabled forced-cut scenario uses the matcher with a fixture that starts without an earlier backup."
    missing:
      - "Preserve exact expectations for earlier refs and resolve new backup expectations against refs created by the action."
      - "Add a passing collision control and a failing unchanged same-tip backup control."
  - truth: "The runner enforces the difference classes and the guard controls. A `fixed:` scenario fails the suite if it passes on the oracle, or, once its Rust side is enabled, if it fails on Rust. A `regression:` scenario must be a refusal. A guard scenario lacking either a known-positive control or a clean control is rejected"
    status: failed
    reason: "Validation rejects a ref write in the shared expectation. Moving it to rust_refs passes validation and changes the effective expectation to require the write."
    artifacts:
      - path: "tests/harness/scenario.rs"
        issue: "outcome_rules validates the shared Outcome before judge applies the Rust-only overlay."
    missing:
      - "Enforce unchanged refs on the effective Rust expectation and add a rejection control for a write through rust_refs."
decision_coverage:
  honored: 0
  total: 0
  not_honored: []
unverified_prohibitions:
  - plan: "02-04"
    statement: "Do not change vendored files or adapt the patch outside its documented scope to make a scenario pass."
    verdict: "held on evidence, non-authoritative judgment"
    flag: "unverified-prohibition — human review recommended"
  - plan: "02-05"
    statement: "Do not pass a scenario on agreement with the oracle alone."
    verdict: "held on evidence, non-authoritative judgment"
    flag: "unverified-prohibition — human review recommended"
  - plan: "02-05"
    statement: "Do not count a disabled Rust side as passing."
    verdict: "held on evidence, non-authoritative judgment"
    flag: "unverified-prohibition — human review recommended"
  - plan: "02-09"
    statement: "Keep host Git settings, hooks, SSH agent and external remotes or repositories outside the scenario boundary."
    verdict: "held on the examined harness paths, non-authoritative judgment"
    flag: "unverified-prohibition — human review recommended"
---

# Phase 02 Oracle Harness Verification

**Status** `gaps_found` with 3/5 roadmap criteria verified at `81557ea8b49949daead394ddf8fcc2cedbb9d37b`.

**Phase goal** Any wsx behaviour can be pinned as a hermetic scenario that runs against the vendored shell oracle or the Rust binary, with explicit expected outcomes that outlive the oracle.

GSD identified 11 changed covered inputs since the prior pass. The previous report and its historical evidence remain available at `d50053d1555130fdbeb0c5d4c24e6c3f99dfb9f8` under this same path. On the reviewed head, fmt, Clippy and the host regression gate passed with 1,820 tests passing and 27 skipped. Two focused controls contradicted the harness contract despite that green run. The controls exercised harness assertions and validation. Product behavior for those edge inputs was outside their scope.

## Goal achievement

| Roadmap criterion | Status | Evidence |
| --- | --- | --- |
| 1. The five pinned, MIT-attributed oracle scripts run from a patched fixture. One definition runs the oracle, Rust or both from nextest. | VERIFIED | Comparing devflow `ee6ec792d03f1495fc8c4d90d5894ff08b968d80` tree entries, wsx tree entries and working-copy hashes matched all six file blobs and modes. HEAD and local `develop` have the same `tests/oracle` tree. The single patch is applied by `OracleCopy::prepare`. The missing-variable, byte-flip, reapply and no-ceiling controls passed. All five oracle and all five Rust self-tests passed. Registered Rust-only HARN-06 cases passed on Rust. |
| 2. Planted host config and hooks have no effect, a wired control fires, signing is pinned locally, and coverage reaches the spawned binary. | VERIFIED | Both planted-host tests passed, including the wired hook/signing control. `env::command` clears inherited environment and `hermetic_env` sets isolated HOME, XDG, Git config, file protocol and ceiling. The fixture disables signing locally by default and uses a per-run SSH key when requested. The instrumented spawn counted `src/main.rs:22` once, with zero counts in both controls. |
| 3. Every scenario pins exit, refs, commits, signature presence and files, records the oracle outcome and fails for a changed expected field. | FAILED | Validation rejects a missing explicit expectation. Parity uses the written expected outcome on both sides and `fixed:` stores the differing oracle outcome separately. The shared mutation, byte-exact and empty-state checks passed. The timestamped ref matcher can accept an earlier same-tip backup as a newly created backup. |
| 4. Fixed scenarios prove an oracle difference and require Rust to meet the expectation. Regressions are refusals. Guards require both controls. | FAILED | Fixed semantic-equality rejection, oracle-record drift and guard direction checks passed. The host gate exercised enabled fixed cases on Rust. The validator checks the common outcome for a refusal before the Rust-only ref overlay can require a write. |
| 5. All seven HARN-06 kinds have controlled examples, applicable actions have oracle records, unsupported actions are Rust-only and disabled Rust cases are named. | VERIFIED | The registry printed 6 merge, 3 squash, 5 fork, 1 mixed-scope, 12 no-GSD, 5 raw-path and 1 existing-PR scenarios. Both missing-coverage controls passed. The full run reported `signing::sync_merge_signed (Rust side not enabled until phase 7)` as the single disabled scenario. Workspace skips also include other test families. |

### Blocking controls

The independent current-head review recorded these inputs and results in [the Phase 02 review refresh](02-REVIEW-REFRESH.md). Both findings affect Phase 02 success criteria. The later roadmap contains no specific deferral for either repair.

| Control | Observed result | Assessment |
| --- | --- | --- |
| Earlier same-tip backup and no new backup | CR-01 used `with_rust_refs` and `compare_refs` with a matching ref already at the requested tip and an unchanged after snapshot. The comparator returned zero mismatches. The first-backup control with no earlier ref also returned zero. | A forced cut can satisfy the assertion without a new backup. [Ref overlay](../../../tests/harness/outcome.rs#L155) |
| Same-second collision with a new backup | CR-01 kept the old backup at its original tip and added the correct `-1` ref at the requested tip. The matcher consumed the earlier name and produced `RefSet` and `RefTip` mismatches. | A correct collision can fail the harness. Phase 10 D-03 specifies a separate backup for each forced replacement. [Forced-cut case](../../../tests/harness/cut.rs#L1377) |
| Identical regression ref write in each expression | WR-02 supplied nonzero exit and a ref write. A write in the common outcome returned `RegressionNotARefusal`. With common refs unchanged and the same write moved to `rust_refs`, validation accepted the case and the effective Rust outcome required the new ref. | The refusal rule has a bypass even without a registered regression that uses the overlay. [Rules](../../../tests/harness/scenario.rs#L426), [Rust judgment](../../../tests/harness/scenario.rs#L637) |

### Other findings

| Finding | Severity | Scope |
| --- | --- | --- |
| Pending merge comparison accepts an incorrect conflict state | WARNING | WR-01 replaced the expected conflict stages with an unrelated stage-3 entry and the comparison still passed. Removing `MERGE_HEAD` made it fail. The observer tracks the marker name and the comparator requires any nonzero stage, so it cannot check the merge parent or exact stages and objects. This limits the later sync extension's assertions. The original HARN-06 merge-resolution cases still run and check their outcomes. [Observation](../../../tests/harness/outcome.rs#L827), [Comparison](../../../tests/harness/outcome.rs#L1229) |
| Signed Rust sync skips by default | WARNING | The case retains a phase 7 skip and the registry preserves that reason. Running the exact ignored test passed on the current build. Default Rust signing evidence also includes signed cut. [Signing cases](../../../tests/harness/signing.rs#L89) |
| Debt markers and stubs | None | No unresolved TBD, FIXME or XXX markers in the covered harness implementation. IF-02's `TIP_PLACEHOLDER` normalizes commit identity in real process output. |
| New unevidenced blocker candidates | None | The review findings above are supported by controls. |

## Plan must-haves

The table preserves phase-tip evidence for time-bound setup facts and identifies the later changes that supersede them.

| Plan | Status | Current or historical evidence |
| --- | --- | --- |
| 02-01 Vendoring and license gate | VERIFIED | Six original blobs and modes, MIT attribution, scratch patch and reapply rejection, plus current deps pass. `tempfile` remains a direct dev-dependency. Phase 03 added a runtime dependency on gix, which also brings in `tempfile`. With ISC-only configs, both runs now reject `tempfile`. Rejection of the current dev-only `jsonschema` disappears when `include-dev` is removed, so the current license gate retains the intended protection. |
| 02-02 Tracer and isolation | VERIFIED | Both sync self-tests and the oracle no-op passed. `symbolic_refs_are_recorded_by_target` passed with a moving-ref control. The Rust tracer is enabled following Phase 07. A deliberately misspelled filter still exits 4. Held-out tests importing current `env.rs` verified panic cleanup and a real nextest timeout leaving an attributable Cargo scratch tree. |
| 02-03 Fixture layouts and registry | VERIFIED | Distinct fixture dates, fork without `origin/develop`, both extra devflow manifest entries and no-GSD layout checks passed. The temporary header-only modules are now populated and registered, including the later `guard_env`. |
| 02-04 Provenance proof | VERIFIED | Executable controls cover oracle byte and mode flips, a missing index entry, the git ceiling, missing/present `WSX_ORACLE_DIR`, post-patch and untouched blobs, and README drift. The documented patch redirects four references across three scripts and replaces the pre-push CI tail that does not run inside fixtures. |
| 02-05 Runner rules | FAILED | Missing expectations, fixed-case and semantic-equivalence controls, guard roles and directions, scenario kinds, tagging and skip reporting all pass. The Rust overlay defeats the regression refusal check. |
| 02-06 Spawned coverage | VERIFIED | Current rustc pin is 1.99.1 with `llvm-tools`. The installer still pins cargo-llvm-cov 0.9.1 and the optional coverage target disables auto-setup. The current direct coverage proof used installed 0.9.4. The prior pin-specific installation controls and 0.9.1 coverage proof remain historical. |
| 02-07 Script adapters and self-tests | VERIFIED | All five self-tests ran both sides. Worktree asserts the sync merge and the new worktree. Check and pre-push execute both control directions. Cut checks replay and source checkout state. Later phases enabled the Rust sides. |
| 02-08 Comparator and signing | FAILED | Original per-field mutations, byte-exact observation, empty-state and set/sequence checks passed. Signing passed on Oracle and in the explicitly selected signed Rust sync. The extension for timestamped ref expectations regressed the ref comparison. |
| 02-09 Hermeticity | VERIFIED | Planted host and wired hook tests, inherited-key boundaries, empty inheritance, config-unset controls and Git 2.53 rejection passed. Source trace connects fixture-local settings to the spawned actions. |
| 02-10 Guard scenarios | VERIFIED | Byte-path quoting, unlisted refs, a new ref with no own commits, merge-added personal paths, prefix controls, fork and no-GSD ran with clean and known-positive controls. The custom manifest case is Rust-only and enabled. |
| 02-11 Cut cases | VERIFIED | Recorded and current runs cover raw-byte paths, merge/resolution, existing PR, partial oracle conflict and mixed scoped/unscoped counterparts. The later forced-cut extension is the distinct SC3 gap. |
| 02-12 Sync and worktree cases | VERIFIED | Squash, fork with and without its base remote, no-GSD, worktree reruns and Rust-only removal after squash ran with their counterparts. Historical owner-approved fork oracle exit 128 remains scoped to the oracle record. |
| 02-13 Divergence cases | VERIFIED | Recorded quoted-path, fork and no-GSD cases ran with both controls. The Rust-only custom personal-path case is enabled. |
| 02-14 Additional cut cases | VERIFIED | Fork, squash recut and no-GSD cases ran with their controls. The Rust-only custom manifest case asserts stripping and replay on separate inputs. Historical fork oracle exit 128 remains in the recorded case. |
| 02-15 Completeness and phase gate | VERIFIED at original phase tip | The exact current case map and both omission controls passed. Current host all/deps and the disabled-side listing passed. The container acceptance remains historical. A current-head container run is unverified. |

## Artifacts, wiring and data flow

GSD pattern checks passed 36/37 artifacts and 29/30 links. The 02-03 artifact pattern names the original six-module macro invocation. The current invocation also includes `guard_env`, and the registry checks prove the original modules contribute their entries. The 02-02 key-link miss is a pattern false negative. `read_refs` invokes `for-each-ref --format=%(refname)%00%(symref)%00%(objectname)`, and the symbolic-ref behavior test passed. Manual trace verifies both. [Harness entry](../../../tests/harness/main.rs#L60), [ref observation](../../../tests/harness/outcome.rs#L463)

| Artifacts | Execution and data flow | Status |
| --- | --- | --- |
| `tests/oracle/`, `provenance.rs`, `oracle.rs` | Original blobs → scratch patch → shell action → real process output and repository observation. | VERIFIED |
| `main.rs` under `tests/harness/`, `scenario.rs`, `registry.rs`, `.config/nextest.toml` | Registries → generated tests → validation → fixture and adapter → judgment. Nextest prints disabled registry entries. | Wired. Effective Rust refusal validation is incomplete. |
| `action.rs`, `fixture.rs`, `env.rs`, `rust.rs` | Abstract actions and fixture config → fixture-owned Git repos and process environment → actual shell script or `CARGO_BIN_EXE_wsx`. | VERIFIED |
| `outcome.rs` | Before/after snapshots pull from Git and the filesystem. Judgment compares the captured process exit and state against explicit expectations. | Wired. Timestamped backup comparison fails its controls. See the pending-merge warning for its assertion limit. |
| `sync.rs`, `worktree.rs`, `check.rs`, `cut.rs`, `guard.rs`, `guard_env.rs`, `signing.rs` | Registry definitions carry fixture inputs, actions, expectations and oracle records. Nextest exercises registered sides subject to the reported skip. | VERIFIED as artifacts. SC3 and SC4 remain blocked by the shared runner. |
| `coverage.rs`, `rust-toolchain.toml`, `scripts/install-tools.sh`, `scripts/check.sh` | Instrumented test → hermetic environment forwarding LLVM keys → spawned binary profile. Negative controls hold the child-only count at zero. | VERIFIED with the coverage-tool version limit above. |

## Executable evidence

| Check | Command or record | Result |
| --- | --- | --- |
| Host fmt, clippy and test | `scripts/check.sh all` | Exit 0. 1,820 passed, 27 skipped. |
| Dependencies | `scripts/check.sh deps` and `cargo machete` | Both commands exited 0 on the host. |
| Spawned-only coverage | `CARGO_LLVM_COV_SETUP=no cargo llvm-cov nextest --locked --no-tests=fail -E 'test(=NAME)' --text`, one name per run | All three exited 0. On `src/main.rs:22`, `coverage::spawned_wsx_reports_version` counted 1, `fixture::fixture_commits_have_distinct_dates` counted 0 and `coverage::spawned_wsx_without_llvm_passthrough` counted 0. |
| TempDir backstop | Held-out nextest integration test importing repository `env.rs` with a one-second timeout | Deliberate panic was caught, scratch existed beforehand and was removed on unwind. Timeout exited 100 with `TIMEOUT` and left the ready marker under Cargo's `target/tmp/harness-verifier-timeout-*`, with no tree under the distinct OS `TMPDIR`. |
| Fixed equivalence control | Built harness `--exact scenario::fixed_record_using_unchanged_for_listed_refs_fails_on_oracle` | Passed. The control rejects a semantically equivalent representation. |
| Signed sync | Built harness `--exact signing::sync_merge_signed::rust --ignored --nocapture` | Passed when explicitly selected. Default registration still skips it. |
| Empty nextest filter | `scripts/check.sh test -E 'test(=sync::self_test::rust_typo_control)'` | Exit 4 with `error: no tests to run`. |
| Current dev license control | `cargo deny --config TMP_CONFIG check licenses` with only ISC allowed, with and without `include-dev` | Both exit 4. The dev-only `jsonschema` rejection appears only with `include-dev` and the transitive runtime `tempfile` rejection appears in both. |

The phase declares no shell probe. The security register reports zero open blocking threats. The TDD checkpoint reports no applicable plans.

## Requirements coverage

| Requirement | Source plans | Status | Evidence |
| --- | --- | --- | --- |
| HARN-01 | 02-01 through 02-05, 02-07 | SATISFIED | SC1 proves the oracle's provenance and the shared runner on both sides. |
| HARN-02 | 02-01, 02-02, 02-06, 02-09 | SATISFIED | SC2 and the focused child coverage controls. |
| HARN-03 | 02-02, 02-05, 02-08 and case plans | BLOCKED | The timestamped ref comparator can accept a missing new backup and reject a correct collision. The effective Rust regression rules can permit a write. |
| HARN-05 | 02-05, 02-10, 02-13 | SATISFIED | Both guard control roles and directions are enforced, including empty and reordered controls. |
| HARN-06 | 02-03, 02-05, 02-10 through 02-15 | SATISFIED | SC5 proves all required kinds and action pairs, names omission controls and reports the disabled side. |

All five mapped requirements occur in the plans. HARN-04 belongs to Phase 1.

### Test quality

Oracle cases compare real legacy process and repository state against written expectations. Rust runs use their written target without running the oracle. The controlled mismatches above show weak backup and pending-merge assertions and a hole in refusal validation. Signed sync is the only disabled scenario side. The manual run and enabled signed-cut Rust case provide signing evidence with the default-gate limitation stated above.

### Decision coverage

The GSD query found no trackable decision entries in `02-CONTEXT.md`. The original report documents the owner-approved committer-date omission, fork oracle exit 128 and PR branches cut without upstream configuration. Current code preserves the scope of those decisions. No override was applied.

### Judgment-tier prohibitions

The previous report's judgments remain part of the historical record. Fresh blob and mode checks and patch inspection support the vendoring judgment. Validation and judgment require a written target even for parity. The full run reports the skipped Rust side by name. Fixture paths, `env_clear`, file-only protocol and planted-hook controls support the isolation judgment for the examined paths. These four judgments are non-authoritative and carry the human-review flags above.

## Gaps summary

Phase 02 requires two harness fixes before it can pass. Compare each new timestamped backup against refs the current action actually created while preserving expectations for earlier refs. Enforce the regression refusal rule after applying the Rust-only ref expectations.

_Verifier: Codex (gsd-verifier)_
