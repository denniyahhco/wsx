---
phase: 09-pr-cut-replay
verified: 2026-12-12T17:07:24Z
status: gaps_found
score: 120/138 must-haves verified
covered_files: [".devcontainer/devcontainer.json",".planning/phases/09-pr-cut-replay/09-01-PLAN.md",".planning/phases/09-pr-cut-replay/09-01-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-02-PLAN.md",".planning/phases/09-pr-cut-replay/09-02-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-03-PLAN.md",".planning/phases/09-pr-cut-replay/09-03-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-04-PLAN.md",".planning/phases/09-pr-cut-replay/09-04-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-05-PLAN.md",".planning/phases/09-pr-cut-replay/09-05-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-06-PLAN.md",".planning/phases/09-pr-cut-replay/09-06-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-07-PLAN.md",".planning/phases/09-pr-cut-replay/09-07-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-08-PLAN.md",".planning/phases/09-pr-cut-replay/09-08-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-09-PLAN.md",".planning/phases/09-pr-cut-replay/09-09-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-10-PLAN.md",".planning/phases/09-pr-cut-replay/09-10-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-11-PLAN.md",".planning/phases/09-pr-cut-replay/09-11-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-12-PLAN.md",".planning/phases/09-pr-cut-replay/09-12-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-13-PLAN.md",".planning/phases/09-pr-cut-replay/09-13-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-14-PLAN.md",".planning/phases/09-pr-cut-replay/09-14-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-15-PLAN.md",".planning/phases/09-pr-cut-replay/09-15-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-16-PLAN.md",".planning/phases/09-pr-cut-replay/09-16-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-17-PLAN.md",".planning/phases/09-pr-cut-replay/09-17-SUMMARY.md",".planning/phases/09-pr-cut-replay/09-CONTEXT.md",".planning/phases/09-pr-cut-replay/09-REVIEW-DISPOSITION.md",".planning/phases/09-pr-cut-replay/09-REVIEW.md",".planning/phases/09-pr-cut-replay/09-SECURITY.md","docs/cut.md","docs/json/README.md","docs/json/cut.v1.schema.json","scripts/check-in-container.sh","scripts/check.sh","src/cli/commands.rs","src/cli/mod.rs","src/cut/mod.rs","src/cut/record.rs","src/cut/report.rs","src/cut/scope.rs","src/git/merge.rs","src/git/mod.rs","src/git/replay.rs","src/git/spawn.rs","src/git/testing.rs","src/git/transaction.rs","src/git/worktrees.rs","src/main.rs","src/model/mod.rs","tests/cli.rs","tests/harness/action.rs","tests/harness/contract.rs","tests/harness/cut.rs","tests/harness/oracle.rs","tests/harness/outcome.rs","tests/harness/registry.rs","tests/harness/rust.rs","tests/harness/scenario.rs","tests/harness/signing.rs"]
covered_digest: "v4:sha256:c318ad1ba441aefcbedbe290c10049edd9ff49697e2df833cf429b938b946b0c"
behavior_unverified: 2
overrides_applied: 0
decision_coverage:
  honored: 31
  total: 31
  not_honored: []
gaps:
  - truth: "A failed or refused cut does not leave published output refs, and the publication verdict matches the transaction outcome."
    status: failed
    reason: "Cleanup runs fallibly after publication. A missing commit acknowledgment is also handled as a pre-publication failure or a competing branch."
    artifacts:
      - path: src/cut/mod.rs
        issue: "Publication precedes temp.finish(); the error path tests branch existence alone."
      - path: src/git/transaction.rs
        issue: "The commit acknowledgment and child exit are read after sending commit."
    missing:
      - "Resolve post-commit ambiguity by checking the exact expected branch and record. Preserve the confirmed publication result when cleanup fails. Cover cleanup failure, loss of acknowledgment, and a genuine competing cut."
  - truth: "A cut never deletes a record whose PR branch exists."
    status: failed
    reason: "A branch can become live after the plain absence read. The delete transaction only verifies the record object ID."
    artifacts:
      - path: src/cut/mod.rs
        issue: "The branch-absence predicate and record deletion are separate operations."
      - path: tests/harness/contract.rs
        issue: "The live-record control uses an unrelated ref and bypasses the liveness branch."
    missing:
      - "Check branch absence in the deletion transaction and cover the case where a name-blocking record becomes live."
  - truth: "Scoped selection traverses valid Git history and the cut replays valid file-changing commits while preserving their messages."
    status: failed
    reason: "The raw history parser requires a separator Git omits for empty messages, and the replay commit does not permit empty messages."
    artifacts:
      - path: src/git/replay.rs
        issue: "parse_replay_commit rejects a valid empty-body entry before selection. commit_like lacks the Git option to keep an empty message."
    missing:
      - "Cover scoped traversal past an empty message and unscoped replay that preserves one."
  - truth: "Cut failures display readable Git diagnostics and safely quote subjects in human output."
    status: failed
    reason: "The additional Git diagnostic block and generic failure path pass terminal control bytes through."
    artifacts:
      - path: src/cut/report.rs
        issue: "Lossy UTF-8 conversion leaves control bytes in the conflict diagnostic."
      - path: src/cli/mod.rs
        issue: "Generic cut failures print the Git error Display output directly."
    missing:
      - "Render unsafe diagnostic bytes as text while preserving line structure and the Git error."
  - truth: "A newly created PR branch has no upstream."
    status: failed
    reason: "The ref-only publish creates no tracking config, but existing branch config for that name can already define an upstream."
    artifacts:
      - path: src/cut/mod.rs
        issue: "No preflight checks for tracking config attached to an as-yet absent target name."
      - path: docs/cut.md
        issue: "The guide promises an unconditional absence of upstream settings."
    missing:
      - "Honor the upstream guarantee with pre-existing branch configuration, or record an explicit contract change. Cover the chosen behavior with a fixture."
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
  - plan: "09-13"
    verification: test
    status: failed
    reason: "Branch liveness is not protected by the delete transaction."
  - plan: "09-15"
    verification: test
    status: failed
    reason: "Post-publication failures can leave both refs visible."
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

**Status** `gaps_found` at `d50559cf0f14dccdbc688a16c95338696bd24911`

**Mode** Initial verification. No prior report or accepted verification override was found.

## Goal achievement

| # | Roadmap success criterion | Status | Evidence |
|---|---|---|---|
| SC1 | With `--scope s`, replay only conventional-commit scopes `s` and `s-NN`, wherever committed. Otherwise replay the source commits since its workspace fork. Preserve the given name or append `-pr` verbatim. Skip clean merges of integration or workspace, and refuse independent resolution changes or other merges. | FAILED | Scope, naming, fetched parent, workspace fork and merge classification pass their controls. A valid empty-message entry aborts the history read before the matcher runs. See [replay history parser](../../../src/git/replay.rs#L49). |
| SC2 | Strip personal paths in every replayed commit, drop personal-only commits, replay and list the delta to a modified path, refuse personal-to-shared renames and copies, and retain author, date, message and signing policy with `--no-verify`. | FAILED | Direct stripping, drop and applied accounting, modified-path listing, detectable moves, regular metadata and configured signing are exercised. Git replay lacks empty-message handling. The broader D-26 content attribution guarantee remains unverified under the recorded evidence substitution. See [replay commit](../../../src/git/replay.rs#L245) and [accepted evidence scope](09-12-SUMMARY.md). |
| SC3 | Replay with Git cherry-pick inside a detached worktree under the common Git directory. Honor a custom driver. Refuse unresolved conflicts with the commit, paths and Git diagnostic. | VERIFIED | The named driver test passed independently. Its without-driver counterpart, the ordinary conflict contract and the fixed oracle scenario pass in the regression log. The separate output-quoting gap applies to unsafe byte content. See [replay loop](../../../src/cut/mod.rs#L381) and [Git diagnostic formatting](../../../src/cut/report.rs#L81). |
| SC4 | Injected Git failure, panic and Ctrl-C mid-replay keep the target ref at its prior value and clean up the temporary worktree immediately or on the next cut. | VERIFIED | The named interrupt and outright pick-failure checks passed independently. The regression log records the panic unwind and second-commit signing controls. This criterion exercises mid-replay. The wider any-failure guarantee in PRCUT-03 and plans 09-13 and 09-15 fails at publication. See [injection fixture](../../../tests/harness/contract.rs#L1253) and [publication](../../../src/cut/mod.rs#L461). |
| SC5 | Never push or change the checkout, index or uncommitted work. Refuse dirty tracked work unless the override lists it. Record source tip, PR branch and replay mapping under `refs/wsx/`. | FAILED | Checkout and dirty-source controls pass, and normal publication writes the blob record. Stale deletion can remove a live branch's record, breaking the durable mapping and candidate exclusion. See [record deletion](../../../src/cut/mod.rs#L503) and [candidate model](../../../src/model/mod.rs#L583). |

The score includes the five roadmap rows and 133 numbered plan truths. The plan table uses truth order from each plan's frontmatter. Conditional version tasks in 09-17 are verified as checkpoint routing and recorded disposition, with older Git runtime behavior explicitly unverified.

### Plan truth disposition

| Plan | Verified truths | Failed truths | Uncertain truths | Evidence |
|---|---|---|---|---|
| 09-01 | 1–4 | — | — | Observer and comparator read typed object IDs and compare blob lines, reference substitutions, and type mismatches. Rust and oracle adapter controls pin `allow_dirty`. [Observer](../../../tests/harness/outcome.rs), [adapters](../../../tests/harness/rust.rs) |
| 09-02 | 1–6 | — | 7 | Candidate tests use a blob record with positive and negative cases. Sync, check and new compare with and without leftovers. The control for a missing branch holder still refuses. Pre-push lacks a dedicated leftover registration assertion. [Model](../../../src/model/mod.rs#L583), [leftover contracts](../../../tests/harness/contract.rs#L4015) |
| 09-03 | 1, 2, 4–7, 9–15, 17 | 3, 8, 16 | — | The fresh-fetch fixture compares parents and preserved source state. Publication and cleanup guarantees fail at their error boundaries. Empty messages block range enumeration. The pinned JSON schema and schema fixtures cover the planned shape. [Cut entry](../../../src/cut/mod.rs#L224), [schema contract](../../../tests/harness/contract.rs#L5105) |
| 09-04 | 1–6 | — | — | Usage and default-name contracts exercise valid, invalid and protected branch names plus detached HEAD. The two-operand check uses the final usage line after later flag additions. [Branch handling](../../../src/cut/mod.rs#L247), [CLI tests](../../../tests/cli.rs) |
| 09-05 | 1–6 | — | — | Same-fixture dirty refusal and allow-dirty paths, operation-in-progress checks and unchanged checkout assertions. [Dirty preflight](../../../src/cut/mod.rs#L270), [dirty scenario](../../../tests/harness/cut.rs#L1760) |
| 09-06 | 1–9 | — | 10 | Direct raw-path strips, base-file preservation, personal-only and all-applied cases, replay order, and tested metadata preservation. Encoded-message fidelity stays a separate backstop. [Strip and replay accounting](../../../src/cut/mod.rs#L387), [Git adapter](../../../src/git/replay.rs#L195) |
| 09-07 | 1–8 | — | — | Skip, own-resolution refusal, octopus and unsupported cases have active tests. The update scenario exercises the unscoped range. [Merge classification](../../../src/cut/mod.rs#L306), [update scenario](../../../tests/harness/cut.rs#L816) |
| 09-08 | 1, 2, 4–7 | 3 | — | Matcher and usage checks exercise literal bytes, numbered scopes, ASCII type and malformed input. Workspace inclusion works for tested history. An empty-message entry prevents the general range guarantee. [Matcher tests](../../../src/cut/scope.rs#L49), [range read](../../../src/git/replay.rs#L83) |
| 09-09 | 1–9 | — | — | Scoped workspace merge and landed-branch diagnostics are exercised. Named Rust/oracle scenarios cover fork configuration, conflicts, existing target, re-cut and signing. The sole disabled Rust cut scenario remains labeled Phase 10. [Scenario registry](../../../tests/harness/cut.rs#L2116) |
| 09-10 | 1–6 | — | 7 | Active rename, unchanged-source copy, ordinary rename and modified-path controls. The similarity limit is documented. [Move selection](../../../src/cut/mod.rs#L340), [rename adapter](../../../src/git/replay.rs#L126) |
| 09-11 | 1–6 | — | — | The four named event switches and `--no-verify` have passing configuration and directory-hook controls on tested versions. Publication still reaches its reference-transaction hook. Config-defined reference-transaction callbacks on temporary children fall outside the four-event assertion. [Replay hook settings](../../../src/git/replay.rs#L358), [hook tests](../../../tests/harness/contract.rs#L498) |
| 09-12 | 1–6 | — | 7 | Paired merge-driver and rerere tests exercise Git's actual decisions. The existing benign retry and ordinary shared-rename controls prove the recorded scope. The original disclosure case, RED and oracle evidence remain unverified. [Retry wiring](../../../src/cut/mod.rs#L392), [approved scope](09-12-SUMMARY.md) |
| 09-13 | 1–3, 7–9 | 4–6 | — | Same-name and nested stale records, unknown versions, reflog reasons and blob round-trip are covered. The rejected-prepare fixture leaves only the stale deletion. That fixture does not cover failure after commit acknowledgment becomes uncertain, and the unrelated live record fixture misses the liveness race. [Record reader](../../../src/cut/record.rs#L92), [stale record controls](../../../tests/harness/contract.rs#L1634) |
| 09-14 | 1–6 | — | 7, 8 | Owner-lock controls cover held and abandoned worktrees, missing directories, unrelated stale registrations and ordinary cleanup. The lock-filesystem and precise pre-add kill backstops are unverified. [Sweep](../../../src/cut/mod.rs#L646), [owner lock](../../../src/cut/mod.rs#L756) |
| 09-15 | 1–9 | — | — | Named failures, panic, SIGINT and genuine competing publication pass their scoped assertions. The stronger post-publication prohibition fails and is recorded separately. [Publish and panic tests](../../../src/cut/mod.rs#L946), [adapter failure contract](../../../tests/harness/contract.rs#L1297) |
| 09-16 | 2–7 | 1, 8 | — | The doc mutation control and pinned image gate pass. The guide overstates the upstream guarantee. The listed Git error fixtures pass, while the universal error-reporting guarantee fails on the publication ambiguity and raw diagnostic paths. [Cut guide](../../../docs/cut.md), [docs test](../../../src/cut/report.rs#L390) |
| 09-17 | 1–5 | — | — | DevFlow records the owner answer `raise-minimum` for a separate phase. The tracked decision is present, the Git 2.54 acceptance fixture passes and the owner-supplied-version branch of the checkpoint was not invoked. [Decision](09-17-SUMMARY.md) |

### Requirements coverage

| Requirement | Status | Evidence |
|---|---|---|
| PRCUT-01 | BLOCKED | Fetched integration, default and explicit name, literal scope and merge controls pass. Valid empty-message commits block scoped traversal and unscoped replay. |
| PRCUT-02 | BLOCKED | Personal-path strip, eligible move refusal, ordinary metadata and signing are exercised. A valid empty message prevents the required replay. Existing D-26 evidence applies to its benign control. |
| PRCUT-03 | BLOCKED | Git replay, drivers, rerere, mid-replay failure cleanup and genuine CAS contention have behavioral evidence. A cut can return an error after changing the target ref, and stale-record cleanup can break branch/record pairing. |
| PRCUT-06 | BLOCKED | The dirty fixture observes unchanged source state and replay is local. Existing branch tracking configuration can determine upstream for the new ref. |
| PRCUT-07 | BLOCKED | Ordinary conflict, fetch, signing, missing-identity and pick error strings are observed. The publication error branch can replace a Git error with a competing-branch refusal. Git text with control bytes also bypasses human output quoting. |

All five mapped requirements appear in plan frontmatter. Phase 10 expressly owns PRCUT-04, PRCUT-05, PRCUT-08 and PRCUT-09. Those later gates do not close the in-scope gaps above.

### Required artifacts and key links

The GSD CLI checked all 35 artifact declarations and all 37 key links. Thirty-three artifact pattern matches and all 37 links passed. Source review resolved two literal pattern misses without changing planning data.

| Artifact or connection | Status | Evidence |
|---|---|---|
| CLI route, registry and schema | WIRED | `src/main.rs` includes `cut`. `run_cut` invokes `cut::run`, maps refusal and usage, and sends the returned report through the pinned JSON envelope. [CLI route](../../../src/cli/mod.rs#L551), [registry](../../../src/cli/commands.rs), [schema](../../../docs/json/cut.v1.schema.json) |
| `src/cut/mod.rs` run artifact | SUBSTANTIVE AND WIRED | Plan 09-03 expected the substring `pub fn run`. The exported crate entry point is `pub(crate) fn run` and the CLI calls it. [Source](../../../src/cut/mod.rs#L224) |
| `src/cut/mod.rs` retry artifact | SUBSTANTIVE AND WIRED | Plan 09-12 expected a `no_renames` token in this file. The caller passes `true` to the cherry-pick adapter at the guarded retry, and the adapter maps it to Git's no-renames strategy. [Caller](../../../src/cut/mod.rs#L392), [adapter](../../../src/git/replay.rs#L156) |
| Model and fetch to replay | WIRED | The resolved model supplies dirty checks, policy and integration data. The Git fetch return value supplies the detached worktree base. Repo read and Git child adapters supply the real range and staged paths. [Fetch and range](../../../src/cut/mod.rs#L273) |
| Report data to terminal, JSON and ref record | FLOWING | The branch name, tip and mappings flow from the source ref, fetched object ID, replay loop and written blob to both formatters. Failure after publish can bypass success output. [Publication and report](../../../src/cut/mod.rs#L444), [JSON formatter](../../../src/cut/report.rs#L284) |
| Worktree removal and publication | WIRED, CONTRACT FAILS | A scoped owner lock and detached-tree guard drive cleanup. Branch and blob creation share a prepared Git transaction. The final verdict and stale liveness checks have the gaps recorded above. [Cleanup](../../../src/cut/mod.rs#L788), [transaction](../../../src/git/transaction.rs#L143) |
| Record parser | SUBSTANTIVE, TEST-WIRED | Format v1, unknown version and raw-byte round-trip are exercised. Current candidate logic reads names, and the future force/re-cut path owns production use of the parser. [Parser](../../../src/cut/record.rs#L92) |
| Harness, docs and decision record | WIRED | The observer and comparator have positive and negative object-type controls, the Rust cut registry reaches the CLI, and the doc test reads the refusal guide. The 09-17 decision row was checked separately and excluded from the fingerprint because DevFlow Validate rewrites it. [Harness registry](../../../tests/harness/registry.rs), [refusal guide](../../../docs/cut.md), [decision row](09-VALIDATION.md#L98) |

### Behavioral checks and probe execution

| Check | Evidence | Result |
|---|---|---|
| Fresh fetch and replay | `scripts/check.sh test -E 'test(=contract::cut_replays_the_branch_onto_the_fetched_base)'` | PASS, one test |
| Merge driver | `scripts/check.sh test -E 'test(=contract::cut_succeeds_when_a_merge_driver_resolves_the_conflict)'` | PASS, one test |
| Interrupt recovery | `scripts/check.sh test -E 'test(=contract::an_interrupted_cut_writes_no_ref_and_the_next_cut_sweeps_its_worktree)'` | PASS, one test |
| Dirty checkout | `scripts/check.sh test -E 'test(=contract::cut_with_allow_dirty_lists_the_dirty_paths_and_proceeds)'` | PASS, one test |
| Git pick failure | `scripts/check.sh test -E 'test(=contract::cut_whose_cherry_pick_fails_outright_exits_6_with_gits_error)'` | PASS, one test |
| Host gate, pinned-image gate and current regression | Read `target/gsd/09-16-{all,container}.{log,exit}`, their recorded tested-head files, and `target/gsd/09-regression.{log,exit}`. Compared `96d8fd9` to `d50559c`. Only planning files differ. | Each exited 0 with 1,704 passed and 28 skipped. The host run used Git 2.56.1 and the pinned image Git 2.56.0. |
| TDD and supporting checks | Read `target/gsd/09-tdd-review.json`, both phase logs, the dependency exit/log, cargo-machete log and image-parity log. | TDD gate passed 15 plans with zero violations. The 09-12 TDD result applies to the accepted defensive controls. Dependencies, machete and image parity passed. |
| Standalone probes | Checked plan and summary declarations and the conventional `scripts/*/tests/probe-*.sh` paths. | No declared or conventional standalone shell probes for this phase. |

### Decision coverage, test quality and remaining evidence

- The GSD decision coverage command reported 31 of 31 decisions represented in tracked artifacts. The command measures traceability. This report records the independent functional gaps above.
- The test-quality scan found independent Git or oracle outputs, persisted IDs, index bytes, refs, file contents and counterexamples. The sole disabled Rust cut scenario is explicitly assigned to Phase 10, and the signing scenario is enabled. No circular expected-value generator was identified.
- **CR-03 warning.** The replay hook table disables four configuration events. It can leave a configuration-defined reference-transaction hook active in the temporary replay, while the existing publication hook fixture is directory-based. The exact D-25 tests specify the four replay events and publication visibility, so their results stand within that scope. Config-defined reference hooks during temporary replay still need evidence. [Replay settings](../../../src/git/replay.rs#L358), [publication control](../../../tests/harness/contract.rs#L539)
- **WR-01 warning.** The D-26 guard looks up personal paths on the integration base before replay, and the conditional retry checks path names. The final shared delta has no independent attribution check. The existing benign controls establish the documented defensive behavior. The original disclosure case, its RED artifact and its oracle comparison remain unverified. [Guard lookup](../../../src/cut/mod.rs#L360), [retry and strip](../../../src/cut/mod.rs#L392)
- **WR-02 warning.** Runner-environment audit discovery excludes `src/cut`, and its explicit registry omits the new cut unit suite. These tests ran in the regular host, image and regression suites. Their separate execution under the inherited runner environment is unverified. [Runner registry](../../../src/git/testing.rs#L1479)
- The changed-file debt scan found no unresolved debt marker or reachable placeholder. The existing `REMOTE_PLACEHOLDER` is a rendered fallback instruction outside the cut path.
- **Unverified backstops, insufficient_spec.** Plan 09-06 T10 covers legacy-encoding message fidelity beyond the usual metadata contract. Plan 09-10 T7 records the similarity cutoff without an independently verified boundary fixture. Plan 09-14 T7–8 describe unsupported advisory locks and interruption in the exact pre-add window. Normal owner and interruption checks do not exercise those cases. In particular, an explicit non-contention lock error returns an error from `CutLock::acquire`, so the conjectured fallback for unsupported locks should receive specific evidence. Held-out evidence is recommended if those assumptions must be certified. [Owner lock](../../../src/cut/mod.rs#L756), [recorded limits](../../../docs/cut.md)
- **Unverified prohibition, human review recommended.** The judgment-tier 09-17 item is flagged in frontmatter. The owner choice is attributed to denniyahh in DevFlow and on disk. Git 2.54 and 2.55 hook behavior remains unverified. The accepted version-cutoff fixture exercises version recognition only.
- The 09-16 human check asks the operator to read the recorded pinned image result. The exit file, tested SHA and pinned-image log provide the result independently. Pinned-image execution passed. The 09-17 decision is already recorded. No new operator choice is needed to identify the five blockers.

### Gaps summary

Atomic creation works when the Git transaction and cleanup complete. The CLI can still fail after publishing, and concurrent stale-record cleanup can break the published branch's provenance mapping. Valid empty commit messages are rejected during selection and replay. Human diagnostics can carry raw terminal control bytes, and existing tracking config can give the new branch an upstream. These findings remain in scope for Phase 09. The separate minimum-Git decision and the Phase 10 refusal gates do not resolve them.
