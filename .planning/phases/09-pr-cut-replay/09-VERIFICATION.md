---
phase: 09-pr-cut-replay
verified: 2026-12-12T19:40:48Z
status: passed
score: 132/138 must-haves verified
covered_files: [".devcontainer/devcontainer.json",".planning/phases/09-pr-cut-replay/09-01-PLAN.md",".planning/phases/09-pr-cut-replay/09-01-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-02-PLAN.md",".planning/phases/09-pr-cut-replay/09-02-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-03-PLAN.md",".planning/phases/09-pr-cut-replay/09-03-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-04-PLAN.md",".planning/phases/09-pr-cut-replay/09-04-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-05-PLAN.md",".planning/phases/09-pr-cut-replay/09-05-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-06-PLAN.md",".planning/phases/09-pr-cut-replay/09-06-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-07-PLAN.md",".planning/phases/09-pr-cut-replay/09-07-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-08-PLAN.md",".planning/phases/09-pr-cut-replay/09-08-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-09-PLAN.md",".planning/phases/09-pr-cut-replay/09-09-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-10-PLAN.md",".planning/phases/09-pr-cut-replay/09-10-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-11-PLAN.md",".planning/phases/09-pr-cut-replay/09-11-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-12-PLAN.md",".planning/phases/09-pr-cut-replay/09-12-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-13-PLAN.md",".planning/phases/09-pr-cut-replay/09-13-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-14-PLAN.md",".planning/phases/09-pr-cut-replay/09-14-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-15-PLAN.md",".planning/phases/09-pr-cut-replay/09-15-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-16-PLAN.md",".planning/phases/09-pr-cut-replay/09-16-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-17-PLAN.md",".planning/phases/09-pr-cut-replay/09-17-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-CONTEXT.md",".planning/phases/09-pr-cut-replay/09-REVIEW-DISPOSITION.md",".planning/phases/09-pr-cut-replay/09-REVIEW.md",".planning/phases/09-pr-cut-replay/09-SECURITY.md",".planning/quick/261212-jtf-harden-cut-replay-and-coverage-after-ext/261212-jtf-PLAN.md",".planning/quick/261212-jtf-harden-cut-replay-and-coverage-after-ext/261212-jtf-SUMMARY.md","docs/cut.md","docs/json/README.md","docs/json/cut.v1.schema.json","scripts/check-in-container.sh","scripts/check.sh","src/cli/commands.rs","src/cli/mod.rs","src/cut/mod.rs","src/cut/record.rs","src/cut/report.rs","src/cut/scope.rs","src/git/config.rs","src/git/merge.rs","src/git/mod.rs","src/git/replay.rs","src/git/spawn.rs","src/git/testing.rs","src/git/transaction.rs","src/git/worktrees.rs","src/main.rs","src/model/mod.rs","tests/cli.rs","tests/harness/action.rs","tests/harness/contract.rs","tests/harness/cut.rs","tests/harness/oracle.rs","tests/harness/outcome.rs","tests/harness/registry.rs","tests/harness/rust.rs","tests/harness/scenario.rs","tests/harness/signing.rs"]
covered_digest: "v4:sha256:a0f1d86f43a64d4ef8c5603ce4766d587ae9614b1db2b0cf9747f876d821fcde"
behavior_unverified: 2
overrides_applied: 0
decision_coverage:
  honored: 31
  total: 31
  not_honored: []
gaps: []
behavior_unverified_items:
  - truth: "09-02 T7. Read-only check and pre-push preserve a leftover cut worktree registration."
    test: "Use a benign leftover fixture for pre-push and compare the registered worktrees before and after."
    expected: "The command leaves the leftover registered, matching the check-side coverage."
    why_human: "The contract has an explicit check-side assertion and pre-push candidate tests. A passing pre-push case that inspects leftover registration was not found."
  - truth: "09-12 T7. The full D-26 policy holds beyond the accepted defensive evidence."
    test: "Review the scope of the operator-approved existing controls and select independently reviewable evidence for the remaining attribution invariant."
    expected: "The remaining invariant is supported independently, or stays recorded as unverified."
    why_human: "The approved benign control covers the guarded retry. The original disclosure scenario, its RED artifact and its oracle comparison remain unverified."
prohibition_flags:
  - plan: "09-01"
    verification: test
    status: unverified
    reason: "The blob-versus-commit mismatch has a negative control. The unreadable-tip half has no dedicated failing control in the audited cut evidence."
  - plan: "09-02"
    verification: test
    status: unverified
    reason: "Sync, check and new have leftover controls. The full ref and worktree prohibition across every other command is wider than those assertions."
  - plan: "09-06"
    verification: test
    status: unverified
    reason: "Direct strip and base-file retention controls pass. Broad prohibition enforcement over every published commit is not wired in Phase 09."
  - plan: "09-09"
    verification: test
    status: unverified
    reason: "Reviewed the scenario changes and the preserved oracle pins. No dedicated enforcement of this historical prohibition was identified."
  - plan: "09-12"
    verification: test
    status: unverified
    reason: "The accepted defensive retry test and mutation cover the benign fixture. The full content-attribution prohibition has no wired enforcement."
  - plan: "09-16"
    verification: test
    status: unverified
    reason: "Documentation names the later gates as future work. The doc test checks refusal names and does not enforce this negative assertion."
  - plan: "09-17"
    verification: judgment
    status: unverified
    reason: "Non-authoritative review agrees with the recorded DevFlow answer and the unchanged minimum. Human review recommended for the judgment-tier prohibition."
---

# Phase 09 PR cut replay verification

**Phase goal**

`wsx cut` builds a PR branch from the freshly fetched integration branch by replaying the right commits with personal paths stripped, atomically and without touching the user's checkout.

**Status** All five repair findings closed by focused controls. Full check status is recorded below.

**Repair snapshot** 2e7a3a44b75e99d359250f7e504f1f14b74aad47. Tested source tree `c4f70415bb6aa973c6fa0186c28b6f8547990477`. Baseline report `7ba041b`.

**Mode** Targeted GSD quick re-verification. Prior verification evidence and its independent limits carry forward outside the five repaired findings.

## Goal achievement

| # | Roadmap success criterion | Status | Evidence |
|---|---|---|---|
| SC1 | With `--scope s`, replay only conventional-commit scopes `s` and `s-NN`, wherever committed. Otherwise replay the source commits since its workspace fork. Preserve the given name or append `-pr` verbatim. Skip clean merges of integration or workspace, and refuse independent resolution changes or other merges. | VERIFIED | The scoped control traverses past a valid empty message and replays only the matching commit. Existing controls cover naming, fetched parent and merge classification. |
| SC2 | Strip personal paths in every replayed commit, drop personal-only commits, replay and list the delta to a modified path, refuse personal-to-shared renames and copies, and retain author, date, message and signing policy with `--no-verify`. | VERIFIED | The replayed file-changing commit keeps an empty raw message. Existing controls cover stripping, ordinary metadata and signing. The broader D-26 evidence limit remains recorded. |
| SC3 | Replay with Git cherry-pick inside a detached worktree under the common Git directory. Honor a custom driver. Refuse unresolved conflicts with the commit, paths and Git diagnostic. | VERIFIED | The named driver and conflict controls still cover Git replay. The new conflict control preserves diagnostic lines and escapes terminal controls. |
| SC4 | Injected Git failure, panic and Ctrl-C mid-replay keep the target ref at its prior value and clean up the temporary worktree immediately or on the next cut. | VERIFIED | The prior mid-replay failure controls still apply. A missing commit reply reconciles the exact pair. Cleanup failure after publishing warns, retains success and leaves the worktree for the next sweep. |
| SC5 | Never push or change the checkout, index or uncommitted work. Refuse dirty tracked work unless the override lists it. Record source tip, PR branch and replay mapping under `refs/wsx/`. | VERIFIED | The stale-delete transaction preserves a name-blocking record when its branch becomes live. Existing fixtures cover dirty state, unchanged checkout and the blob record. |

The score includes the five roadmap rows and 133 numbered plan truths. The plan table uses truth order from each plan's frontmatter. Conditional version tasks in 09-17 are verified as checkpoint routing and recorded disposition, with older Git runtime behavior explicitly unverified.

### Plan truth disposition

| Plan | Verified truths | Failed truths | Uncertain truths | Evidence |
|---|---|---|---|---|
| 09-01 | 1–4 | — | — | Observer and comparator read typed object IDs and compare blob lines, reference substitutions, and type mismatches. Rust and oracle adapter controls pin `allow_dirty`. [Observer](../../../tests/harness/outcome.rs), [adapters](../../../tests/harness/rust.rs) |
| 09-02 | 1–6 | — | 7 | Candidate tests use a blob record with positive and negative cases. Sync, check and new compare with and without leftovers. The control for a missing branch holder still refuses. Pre-push lacks a dedicated leftover registration assertion. [Model](../../../src/model/mod.rs#L583), [leftover contracts](../../../tests/harness/contract.rs#L4248) |
| 09-03 | 1–17 | — | — | Fresh fetch and schema controls carry forward. The repaired runtime accepts empty messages and reports the confirmed publication despite cleanup failure. |
| 09-04 | 1–6 | — | — | Usage and default-name contracts exercise valid, invalid and protected branch names plus detached HEAD. The two-operand check uses the final usage line after later flag additions. [Branch handling](../../../src/cut/mod.rs#L248), [CLI tests](../../../tests/cli.rs) |
| 09-05 | 1–6 | — | — | Same-fixture dirty refusal and allow-dirty paths, operation-in-progress checks and unchanged checkout assertions. [Dirty preflight](../../../src/cut/mod.rs#L270), [dirty scenario](../../../tests/harness/cut.rs#L1760) |
| 09-06 | 1–9 | — | 10 | Direct raw-path strips, base-file preservation, personal-only and all-applied cases, replay order, and tested metadata preservation. Encoded-message fidelity stays a separate backstop. [Strip and replay accounting](../../../src/cut/mod.rs#L390), [Git adapter](../../../src/git/replay.rs#L201) |
| 09-07 | 1–8 | — | — | Skip, own-resolution refusal, octopus and unsupported cases have active tests. The update scenario exercises the unscoped range. [Merge classification](../../../src/cut/mod.rs#L309), [update scenario](../../../tests/harness/cut.rs#L816) |
| 09-08 | 1–7 | — | — | The scoped fixture traverses a valid empty-message entry and omits it from the matching replay. Earlier scope and workspace controls carry forward. |
| 09-09 | 1–9 | — | — | Scoped workspace merge and landed-branch diagnostics are exercised. Named Rust/oracle scenarios cover fork configuration, conflicts, existing target, re-cut and signing. The sole disabled Rust cut scenario remains labeled Phase 10. [Scenario registry](../../../tests/harness/cut.rs#L2116) |
| 09-10 | 1–6 | — | 7 | Active rename, unchanged-source copy, ordinary rename and modified-path controls. The similarity limit is documented. [Move selection](../../../src/cut/mod.rs#L343), [rename adapter](../../../src/git/replay.rs#L132) |
| 09-11 | 1–6 | — | — | The four named event switches and `--no-verify` have passing configuration and directory-hook controls on tested versions. Publication still reaches its reference-transaction hook. Config-defined reference-transaction callbacks on temporary children fall outside the four-event assertion. [Replay hook settings](../../../src/git/replay.rs#L365), [hook tests](../../../tests/harness/contract.rs#L498) |
| 09-12 | 1–6 | — | 7 | Paired merge-driver and rerere tests exercise Git's actual decisions. The existing benign retry and ordinary shared-rename controls prove the recorded scope. The original disclosure case, RED and oracle evidence remain unverified. [Retry wiring](../../../src/cut/mod.rs#L395), [approved scope](09-12-SUMMARY.md) |
| 09-13 | 1–9 | — | — | The stale-record transaction checks branch absence alongside the record ID. The nested fixtures cover live contenders, direct absence and absence established by a locked descendant. |
| 09-14 | 1–6 | — | 7, 8 | Owner-lock controls cover held and abandoned worktrees, missing directories, unrelated stale registrations and ordinary cleanup. The lock-filesystem and precise pre-add kill backstops are unverified. [Sweep](../../../src/cut/mod.rs#L696), [owner lock](../../../src/cut/mod.rs#L806) |
| 09-15 | 1–9 | — | — | Existing refusal, panic and interrupt controls carry forward. The new controls cover missing acknowledgment, mismatched record and cleanup failure. |
| 09-16 | 1–8 | — | — | The guide documents the existing refusal kind for a name with upstream configuration. The conflict and generic diagnostic controls preserve lines and escape control characters. |
| 09-17 | 1–5 | — | — | DevFlow records the owner answer `raise-minimum` for a separate phase. The tracked decision is present, the Git 2.54 acceptance fixture passes and the owner-supplied-version branch of the checkpoint was not invoked. [Decision](09-17-SUMMARY.md) |

### Requirements coverage

| Requirement | Status | Evidence |
|---|---|---|
| PRCUT-01 | MET | Empty messages no longer block traversal. Fetched integration, naming, scope and merge controls carry forward. |
| PRCUT-02 | MET | Unscoped replay preserves empty messages. Ordinary metadata, signing, personal paths and move controls carry forward within the recorded D-26 evidence scope. |
| PRCUT-03 | MET | Exact ref reconciliation, stale-record liveness, cleanup failure, genuine contention and prior mid-replay failure controls cover the repaired paths. |
| PRCUT-06 | MET | Cut refuses existing upstream configuration and preserves the config bytes. Removing the merge setting permits a cut with no upstream. |
| PRCUT-07 | MET | Both human diagnostic paths escape control characters while retaining Git text and line breaks. Publication ambiguity is resolved against the expected refs. |

All five mapped requirements appear in plan frontmatter. Phase 10 expressly owns PRCUT-04, PRCUT-05, PRCUT-08 and PRCUT-09. Those later gates are outside this repair.

### Required artifacts and key links

The GSD CLI checked all 35 artifact declarations and all 37 key links. Thirty-three artifact pattern matches and all 37 links passed. Source review resolved two literal pattern misses without changing planning data.

| Artifact or connection | Status | Evidence |
|---|---|---|
| CLI route, registry and schema | WIRED | `src/main.rs` includes `cut`. `run_cut` invokes `cut::run`, maps refusal and usage, and sends the returned report through the pinned JSON envelope. [CLI route](../../../src/cli/mod.rs#L551), [registry](../../../src/cli/commands.rs), [schema](../../../docs/json/cut.v1.schema.json) |
| `src/cut/mod.rs` run artifact | SUBSTANTIVE AND WIRED | Plan 09-03 expected the substring `pub fn run`. The exported crate entry point is `pub(crate) fn run` and the CLI calls it. [Source](../../../src/cut/mod.rs#L225) |
| `src/cut/mod.rs` retry artifact | SUBSTANTIVE AND WIRED | Plan 09-12 expected a `no_renames` token in this file. The caller passes `true` to the cherry-pick adapter at the guarded retry, and the adapter maps it to Git's no-renames strategy. [Caller](../../../src/cut/mod.rs#L395), [adapter](../../../src/git/replay.rs#L162) |
| Model and fetch to replay | WIRED | The resolved model supplies dirty checks, policy and integration data. The Git fetch return value supplies the detached worktree base. Repo read and Git child adapters supply the real range and staged paths. [Fetch and range](../../../src/cut/mod.rs#L276) |
| Report data to terminal, JSON and ref record | FLOWING | The branch name, tip and mappings flow from the source ref, fetched object ID, replay loop and written blob to both formatters. A cleanup error after confirmed publication emits a warning and preserves success output. [Publication and report](../../../src/cut/mod.rs#L447), [JSON formatter](../../../src/cut/report.rs#L302) |
| Worktree removal and publication | WIRED | A scoped owner lock and detached-tree guard drive cleanup. Branch and blob creation share a prepared Git transaction. Stale deletion checks liveness in the same transaction. Publication reconciles a missing reply against both exact direct refs. [Cleanup](../../../src/cut/mod.rs#L838), [transaction](../../../src/git/transaction.rs#L149) |
| Record parser | SUBSTANTIVE, TEST-WIRED | Format v1, unknown version and raw-byte round-trip are exercised. Current candidate logic reads names, and the future force/re-cut path owns production use of the parser. [Parser](../../../src/cut/record.rs#L92) |
| Harness, docs and decision record | WIRED | The observer and comparator have positive and negative object-type controls, the Rust cut registry reaches the CLI, and the doc test reads the refusal guide. The 09-17 decision row was checked separately and excluded from the fingerprint because DevFlow Validate rewrites it. [Harness registry](../../../tests/harness/registry.rs), [refusal guide](../../../docs/cut.md), [decision row](09-VALIDATION.md#L98) |

### Behavioral checks and probe execution

| Check | Result | Evidence in `target/gsd/` |
|---|---|---|
| Baseline failing controls | Seven fixture failures before source edits and the existing genuine competitor passed. The separate missing-acknowledgment control failed with the incorrect competing-branch refusal. | `09-quick-red-final.log`, `09-quick-red-ack.log`. The combined baseline run timed out in its first acknowledgment relay. The standalone result used a relay that closes input after commit. |
| Cut and stale-record controls | passed, 19 tests run: 19 passed, 1722 skipped | `09-quick-focused-final.log`, `09-quick-focused-final.exit` |
| Native host gate | passed, 1713 tests run: 1713 passed (3 slow), 28 skipped | `09-quick-host-native.log`, `09-quick-host-native.exit` |
| Pinned-image gate | passed, 1713 tests run: 1713 passed (3 slow), 28 skipped | `09-quick-container.log`, `09-quick-container.exit` |
| Dependency audit | passed | `09-quick-deps.log`, `09-quick-deps.exit` |
| Unused dependency audit | passed | `09-quick-machete.log`, `09-quick-machete.exit` |
| Graph refresh | passed | `09-quick-graphify.log`, `09-quick-graphify.exit` |

The sandbox host run blocked test fixtures that create foreign-owned repositories with `newuidmap`. The native run used the same complete project command after the native namespace probe passed. The gate logs identify the same tested commit.

### Decision coverage, test quality and remaining evidence

- The GSD decision coverage command reported 31 of 31 decisions represented in tracked artifacts. The command measures traceability. This quick refresh carries forward the decision traceability result.
- The test-quality scan found independent Git or oracle outputs, persisted IDs, index bytes, refs, file contents and counterexamples. The sole disabled Rust cut scenario is explicitly assigned to Phase 10, and the signing scenario is enabled. No circular expected-value generator was identified.
- **CR-03 warning.** The replay hook table disables four configuration events. It can leave a configuration-defined reference-transaction hook active in the temporary replay, while the existing publication hook fixture is directory-based. The exact D-25 tests specify the four replay events and publication visibility, so their results stand within that scope. Config-defined reference hooks during temporary replay still need evidence. [Replay settings](../../../src/git/replay.rs#L365), [publication control](../../../tests/harness/contract.rs#L539)
- **WR-01 warning.** The D-26 guard looks up personal paths on the integration base before replay, and the conditional retry checks path names. The final shared delta has no independent attribution check. The existing benign controls establish the documented defensive behavior. The original disclosure case, its RED artifact and its oracle comparison remain unverified. [Guard lookup](../../../src/cut/mod.rs#L363), [retry and strip](../../../src/cut/mod.rs#L395)
- **WR-02 warning.** Runner-environment audit discovery excludes `src/cut`, and its explicit registry omits the new cut unit suite. These tests ran in the regular host, image and regression suites. Their separate execution under the inherited runner environment is unverified. [Runner registry](../../../src/git/testing.rs#L1479)
- The changed-file debt scan found no unresolved debt marker or reachable placeholder. The existing `REMOTE_PLACEHOLDER` is a rendered fallback instruction outside the cut path.
- **Unverified backstops, insufficient_spec.** Plan 09-06 T10 covers legacy-encoding message fidelity beyond the usual metadata contract. Plan 09-10 T7 records the similarity cutoff without an independently verified boundary fixture. Plan 09-14 T7–8 describe unsupported advisory locks and interruption in the exact pre-add window. Normal owner and interruption checks do not exercise those cases. In particular, an explicit non-contention lock error returns an error from `CutLock::acquire`, so the conjectured fallback for unsupported locks should receive specific evidence. Held-out evidence is recommended if those assumptions must be certified. [Owner lock](../../../src/cut/mod.rs#L806), [recorded limits](../../../docs/cut.md)
- **Unverified prohibition, human review recommended.** The judgment-tier 09-17 item is flagged in frontmatter. The owner choice is attributed to denniyahh in DevFlow and on disk. Git 2.54 and 2.55 hook behavior remains unverified. The accepted version-cutoff fixture exercises version recognition only.
- The previously recorded operator decision `raise-minimum` remains assigned to a separate Git 2.56 follow-up. This repair leaves the current minimum and the 09-17 decision files intact.

### Repair disposition

All five operator-selected findings have passing targeted controls. Two independently unverified behaviors and the prior backstops remain recorded above. The scope of this refresh is the requested repair and its regression checks.

### External-review follow-up

The [follow-up round](../../quick/261212-jtf-harden-cut-replay-and-coverage-after-ext/261212-jtf-SUMMARY.md) verified signed repair `1b4a070`. The parser rejects malformed separator-less output while accepting legitimate empty messages. Publication recovery refuses both a wrong branch tip and a symbolic branch, and the stale-delete test confirms the prepared absence lock holds until commit. The guide and its coverage now account for upstream tracking configuration sharing the existing refusal kind.

The fresh native and Mac-hosted pinned-image gates each passed 1,718 tests with 28 skipped. The targeted parser and safeguard controls failed as expected before the fix or with their conditions removed. Previous evidence limits and the Phase 10 scope remain recorded above.
