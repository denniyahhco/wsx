---
phase: 12-workspace-initialization
verified: 2026-12-22T20:53:09Z
status: passed
score: 186/186 must-haves verified (4/4 roadmap success criteria, 168/168 plan truths of which 2 are PASSED (override) on sampled evidence, 7/7 quick 261221-g11 truths, 7/7 quick 261221-ic8 truths; 0 failed)
covered_files:
  - .planning/phases/12-workspace-initialization/12-01-PLAN.md
  - .planning/phases/12-workspace-initialization/12-01-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-02-PLAN.md
  - .planning/phases/12-workspace-initialization/12-02-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-03-PLAN.md
  - .planning/phases/12-workspace-initialization/12-03-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-04-PLAN.md
  - .planning/phases/12-workspace-initialization/12-04-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-05-PLAN.md
  - .planning/phases/12-workspace-initialization/12-05-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-06-PLAN.md
  - .planning/phases/12-workspace-initialization/12-06-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-07-PLAN.md
  - .planning/phases/12-workspace-initialization/12-07-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-08-PLAN.md
  - .planning/phases/12-workspace-initialization/12-08-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-09-PLAN.md
  - .planning/phases/12-workspace-initialization/12-09-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-10-PLAN.md
  - .planning/phases/12-workspace-initialization/12-10-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-11-PLAN.md
  - .planning/phases/12-workspace-initialization/12-11-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-12-PLAN.md
  - .planning/phases/12-workspace-initialization/12-12-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-13-PLAN.md
  - .planning/phases/12-workspace-initialization/12-13-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-14-PLAN.md
  - .planning/phases/12-workspace-initialization/12-14-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-15-PLAN.md
  - .planning/phases/12-workspace-initialization/12-15-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-16-PLAN.md
  - .planning/phases/12-workspace-initialization/12-16-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-17-PLAN.md
  - .planning/phases/12-workspace-initialization/12-17-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-18-PLAN.md
  - .planning/phases/12-workspace-initialization/12-18-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-19-PLAN.md
  - .planning/phases/12-workspace-initialization/12-19-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-20-PLAN.md
  - .planning/phases/12-workspace-initialization/12-20-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-21-PLAN.md
  - .planning/phases/12-workspace-initialization/12-21-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-22-PLAN.md
  - .planning/phases/12-workspace-initialization/12-22-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-23-PLAN.md
  - .planning/phases/12-workspace-initialization/12-23-SUMMARY.md
  - .planning/quick/261221-g11-fix-wr-17-114-wr-18-and-in-23-per-d-36-d/261221-g11-PLAN.md
  - .planning/quick/261221-g11-fix-wr-17-114-wr-18-and-in-23-per-d-36-d/261221-g11-SUMMARY.md
  - .planning/quick/261221-ic8-fix-116-wr-19-set-head-remote-quoting-in/261221-ic8-PLAN.md
  - .planning/quick/261221-ic8-fix-116-wr-19-set-head-remote-quoting-in/261221-ic8-SUMMARY.md
  - README.md
  - docs/exit-codes.md
  - docs/init.md
  - docs/json/README.md
  - docs/json/init.v1.schema.json
  - docs/legacy-wsx.md
  - scripts/workspace/init-evidence.sh
  - src/check/mod.rs
  - src/check/report.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/mod.rs
  - src/cut/report.rs
  - src/exit.rs
  - src/git/commit.rs
  - src/git/config.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/quote.rs
  - src/git/reads.rs
  - src/git/refs.rs
  - src/git/spawn.rs
  - src/git/temp_worktree.rs
  - src/git/testing.rs
  - src/git/trees.rs
  - src/git/worktrees.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/presets.rs
  - src/init/propose.rs
  - src/init/report.rs
  - src/main.rs
  - src/model/mod.rs
  - src/sync/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/fixture.rs
  - tests/harness/init.rs
  - tests/harness/init_flows.rs
  - tests/harness/init_scenarios.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/if02_scan.rs
covered_digest: "v4:sha256:f7476e0997d634775c9df52bc1e5f3fad32755a29d4637dc4d69ad4b6625cd35"
behavior_unverified: 0
overrides_applied: 2
overrides:
  - must_have: "Two applies racing on one repository end with at most one manifest commit that init accepts and at most one key write: the loser refuses through revalidation, the ref transaction's old value, git's own HEAD update check, or D-26 verification, and on the holder path a loser caught after its commit leaves that commit on the branch as D-28 accepts (D-12, D-26, D-28; INIT-03 concurrency)."
    reason: "Operator accepted the sampled two-process race evidence, and that the temporary-worktree loser can exit 6 without unsafe writes instead of refusing (R-1, tracked in #117). Acceptance of sampled evidence, not proof of every interleaving."
    accepted_by: "operator (Dennis Kim), recorded in 12-UAT.md items 3 and 10"
    accepted_at: "2026-12-22T20:47:30Z"
  - must_have: "Any interleaving of a branch switch and another writer's commit inside the holder window ends in a refusal with no wsx key written; which of holder_switched, workspace_moved or hook_changed_commit is reported depends on the interleaving (INIT-03 concurrency)."
    reason: "Operator accepted the sampled holder-switch evidence, including 66 in-window refusals with zero keys written, as sufficient for this backstop. Acceptance of sampled evidence, not proof of every interleaving."
    accepted_by: "operator (Dennis Kim), recorded in 12-UAT.md items 4 and 11"
    accepted_at: "2026-12-22T20:47:30Z"
decision_coverage:
  honored: 34
  total: 35
  not_honored: [D-36]
re_verification:
  previous_status: human_needed
  previous_score: 184/186
  gaps_closed:
    - "12-08 backstop: operator accepted the sampled race evidence and the exit-6 loser (UAT 3 and 10)"
    - "12-15 backstop: operator accepted the sampled holder-switch evidence (UAT 4 and 11)"
    - "Judgment-tier prohibition verdicts: operator confirmed them, with the D-36 caveat (UAT 5 and 9)"
    - "In-place init.v1 edits: operator accepted them; docs/json/README.md now says a schema becomes immutable on its first release (UAT 6)"
  gaps_remaining: []
  regressions: []
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-22T20:53:09Z at HEAD 5e7e30c
**Status:** passed
**Re-verification:** Yes. The previous report (at 361abfc) was `human_needed` and went stale when 7bb0563 changed docs/json/README.md.

## Verdict

The phase goal is achieved in the code. No must-have failed, and no question is left for the operator.

- **184 must-haves are verified by evidence.** Two more, the 12-08 and 12-15 concurrency backstops, pass because the operator accepted sampled evidence. Neither is proven for every interleaving.
- **Only one file outside `.planning` changed since 361abfc:** docs/json/README.md, 4 lines added and 2 removed. `src`, `tests`, `scripts`, Cargo files, `bin` and every schema file are identical, so binary evidence gathered at 361abfc still applies.
- **The changed rule is accurate, but a comment in the tests now contradicts it** (N-1 below). This is a warning and blocks nothing.

### Scope of this run

| Part | Depth |
|------|-------|
| docs/json/README.md versioning rule | Full check |
| Everything else | Regression: empty diff, gate log read, 12 named tests rerun at HEAD, artifact and link checks rerun |
| Binary runs, races and failing controls | Not repeated. Carried from the 361abfc report, because the source is identical |

## The changed document

The new text reads: "A schema file becomes immutable on its first release. Until a wsx release has shipped it, it may be edited in place, and its pin in `SCHEMA_PINS` is updated in the same change."

| Check | Result |
|-------|--------|
| Matches the operator's words, "a schema becomes immutable on first release" | Yes |
| Pins agree with the files | Yes. init.v1 hashes to its pin `2a9d8d8e...`; `contract::schema_files_match_their_pins` passes at HEAD |
| "Until a wsx release has shipped it" describes the current state | Yes. The remote has no tags, GitHub lists no releases, Cargo.toml is at `0.0.0`, and PROJECT.md says milestone 1 has no public release |
| Consistent with the in-place init.v1 edits | Yes. Six commits edit the file after 16908d3 created it. init.v1 is on neither origin/develop nor origin/main |
| Steps 1 to 3 and the paragraph on old files and the contract tests | Unchanged and still accurate for a released schema, with the limit in N-3 |

## Goal Achievement

### Roadmap Success Criteria

The binary evidence in this table was gathered at 361abfc.

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | Binary: a bare `wsx init` reports mode `preview`, exit 1 `not_ready`, every difference and 4 keys to write. `--dry-run` with declarations exits 0 `ready`. Refs, config, index, HEAD reflog and status were identical before and after. At HEAD: `init::preview_lists_every_difference` and `init::preview_writes_nothing` PASS. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified or invalid blocks writes | ✓ VERIFIED | Binary: flags and both presets give the expected proposal, and the committed file holds the same lines. Undeclared paths and a `shared` line are refused with nothing written. At HEAD: `init::edited_manifest_round_trips_to_ready` and `init::apply_refuses_what_the_preview_does_not_accept` PASS. |
| 3 | Only explicit apply commits `.wsx.conf` and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED | Binary: one file committed, 4 keys written, staged, unstaged and untracked work unchanged, and reruns change nothing. At HEAD: `init::apply_preserves_staged_and_working_changes` and `init::second_apply_is_already_initialized` PASS. |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | before.snapshot and after.snapshot compared again: identical in all 6 evidence directories. At HEAD: `init_flows::single_remote_end_to_end` PASS (check, clean push accepted, personal push refused). The fork-layout and signed flows pass in the gate log. |

### Must-have count

There are 186 must-haves: 4 roadmap criteria, 168 plan truths, 7 from quick 261221-g11 and 7 from quick 261221-ic8. The 23 plans declare 177 truths; 9 were replaced outright by a later plan or decision and are counted once in their current form (12-05.2, 12-20.1, 12-21.1, 12-21.3, 12-21.7, 12-22.1, 12-22.4, 12-22.6, 12-22.7).

| Source | Truths | Status | Evidence |
|--------|--------|--------|----------|
| 12-08 | Two racing applies (`backstop`) | PASSED (override) | Operator accepted the sampled evidence on 2026-12-22. See Race evidence. |
| 12-15 | Any interleaving of switch and foreign commit (`backstop`) | PASSED (override) | Operator accepted the sampled evidence on 2026-12-22. See Race evidence. |
| 12-01, 12-03 to 12-19, 12-23 | All other truths | ✓ VERIFIED | `verify.artifacts` and `verify.key-links` exit 0 for each plan. Source unchanged and gate green. |
| 12-02 | All truths | ✓ VERIFIED | Artifacts 3/4. The missed literal `wsx init --workspace` is built in src/init/mod.rs, not src/cli/mod.rs. `init::two_candidates_need_workspace_flag` passes in the gate log. |
| 12-20, 12-21, 12-22 | Truths still in force | ✓ VERIFIED | The tool misses are only patterns that D-34 and 12-23 removed on purpose: `head_log`, `GIT_REFLOG_ACTION`, `reflog_action`, the old `commit_only` and `made_by_this_run` signatures, and two replaced docs sentences. Same set as before. |
| Quick 261221-g11 (D-36) | 7 | ✓ VERIFIED | Source unchanged. Its 3 key links read 0/3 in the tool because they declare no pattern; the previous run confirmed each by reading the code. |
| Quick 261221-ic8 (WR-19, IN-32, IN-33) | 7 | ✓ VERIFIED | Source unchanged. Artifacts 3/3 and links 3/3. Its three tests pass in the gate log, and failing controls were shown at 361abfc. |

**Score:** 186/186 (184 VERIFIED, 2 PASSED (override), 0 failed, 0 present but behavior-unverified)

### Race evidence (gathered at 361abfc, accepted by the operator as a sample)

The trials ran `target/debug/wsx` in disposable clones on a loaded 4-core host with random start offsets. The repository has no concurrent or property-based test for either backstop.

**Two concurrent `--apply` runs (12-08)**

| Path | Trials | Result |
|------|--------|--------|
| Holder | 130 | Exactly 1 manifest commit and 4 key lines every time |
| Temporary worktree | 480 | In the 190 trials that counted them, exactly 1 manifest commit and 4 key lines every time. 23 losers exited 6 (`io` or `git_failed`) instead of refusing: R-1, #117 |

**Holder switch plus a foreign commit (12-15):** 340 trials, of which the last 210 were timed.

| Foreign commit landed | Trials | Result |
|-----------------------|--------|--------|
| Inside the window | 66 | All refused, 0 keys written |
| Init's commit never completed | 119 | All refused, 0 keys written |
| After the window | 25 | All `applied`, as designed since 12-20 |

### Operator decisions of 2026-12-22

They are recorded in 12-UAT.md (commit 5e7e30c, 11 of 11 items passed), and the orchestrator relayed them verbatim. I read the record; I did not witness the sign-off.

| Decision | What it settles | What it does not claim |
|----------|-----------------|------------------------|
| (1) Accept the 12-08 sampled race evidence | UAT 3 and 10. A temporary-worktree loser may exit 6 without unsafe writes | That every interleaving is safe. R-1 stays open in #117 |
| (2) Accept the 12-15 sampled evidence | UAT 4 and 11 | That every interleaving refuses |
| (3) Confirm the judgment-tier verdicts | UAT 5 and 9 | That init always protects the remote default: see the D-36 caveat below |
| (4) Accept the pre-release in-place init.v1 edits | UAT 6 and the pending 12-13 confirmation | Any in-place edit after a release |

UAT items 1, 2, 7 and 8 were already decided in D-34, D-35 and D-36.

### Prohibitions (judgment tier, verdicts confirmed by the operator)

| Prohibition | Verdict |
|-------------|---------|
| 12-23 P1: name a holder-path commit only when its message carries this run's exact `Wsx-Init-Run` line | Holds. `made_by_this_run` (src/init/apply.rs:731) compares whole lines and returns false on a failed read |
| 12-23 P2: never commit on or write keys for a workspace branch init cannot rule out as the remote's default | Holds, with the approved D-36 caveat: an explicit `wsx.protectedBranches` list that omits the remote default lets init write it. `init::workspace_on_a_remote_without_a_cached_head_refuses` PASS at HEAD |
| 12-23 P3: init.v1 unchanged | Holds. The schema files have an empty diff against b66c4e4 |
| 12-21 and 12-22 P1 and P2 | Hold, with WR-15 carried for P2 (#117) |
| 12-01 to 12-19 | Earlier verdicts carried |

No plan declares a `test`-tier prohibition.

### Required Artifacts and Key Links

| Scope | Artifacts | Links |
|-------|-----------|-------|
| 12-01, 12-03 to 12-19, 12-23, ic8 | all passed | all verified |
| g11 | 4/4 | 0/3, no pattern declared, confirmed by reading |
| 12-02 | 3/4, explained above | 2/2 |
| 12-20 | 6/7, superseded pattern | 6/6 |
| 12-21 | 8/9, superseded pattern | 4/5, superseded pattern |
| 12-22 | 5/10, superseded patterns | 1/4, superseded patterns |

### Data-Flow Trace (Level 4, carried from 361abfc)

| Artifact | Data | Source | Status |
|----------|------|--------|--------|
| Preview differences, proposal and keys | tree diff and config | git trees and local config | ✓ FLOWING |
| Manifest commit trailer | run id | 16 bytes of `/dev/urandom` | ✓ FLOWING |
| `workspace_may_be_default` message | remote name | configured `wsx.baseRemote` | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Result | Status |
|----------|--------|--------|
| 4 contract tests on schema files and pins, each run alone at HEAD | each exit 0, 1 passed | ✓ PASS |
| 8 init tests named in the tables above, each run alone at HEAD | each exit 0, 1 passed | ✓ PASS |
| Full gate `scripts/check.sh all` (run by the orchestrator, log read) | `1968 tests run: 1968 passed (3 slow), 27 skipped`, `check.sh: all OK`, no FAIL line | ✓ PASS |

The gate log is stamped 15:47:28, the same second as the README commit 7bb0563, so it cannot show by itself that the run included the new text. That does not matter here: no test reads the text of docs/json/README.md, and the four contract tests that enforce its rule were rerun at HEAD.

### Probe Execution

None. No `scripts/*/tests/probe-*.sh` exists and no plan declares a probe.

### Test Quality Audit

No `#[ignore]` appears in src/init, tests/harness/init*.rs or tests/harness/contract.rs, so the 27 skipped tests are outside the init suites. No test changed since 361abfc. The contract tests have active controls: `a_schema_edit_without_a_version_bump_fails` and `a_command_without_a_pinned_schema_is_named` both pass.

### Decision Coverage

The gate reports 34 of 35 decisions honored and lists D-36 as not found, because it reads phase plans and not quick tasks. Quick 261221-g11 implements D-36. This is a soft warning and does not affect the status.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13, 12-23, g11, ic8 | ✓ SATISFIED | SC1 |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2 |
| INIT-03 | 12-04, 12-06 to 12-08, 12-10, 12-12 to 12-17, 12-20 to 12-23, g11, ic8 | ✓ SATISFIED (concurrency by accepted sample) | SC3 and the race evidence |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4 |

All four IDs are claimed by plans, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned. REQUIREMENTS.md still shows them unticked (156-159) and as "Gaps Found" (276-279); the orchestrator updates those.

### Anti-Patterns Found

| ID | File | Line | Pattern | Severity | Impact |
|----|------|------|---------|----------|--------|
| N-1 (new) | tests/harness/contract.rs | 10704-10707, 10743-10747 | The `SCHEMA_PINS` doc comment still says "A schema file never changes once pinned" and cites docs/json/README.md, which now says the opposite before a release. The mismatch message also always tells the reader to add a new version | ⚠️ Warning | Someone editing an unreleased schema is told by the test to bump the version. The test's behavior is correct: it fails until the pin is updated |
| N-2 (new) | docs/json/README.md | 76 | "Release" is not defined. CONTRIBUTING.md:134 and deny.yml use "released" for a change reaching `main`, and main already holds check.v1, cut.v1, rm.v2 and others | ℹ️ Info | The rule could be read two ways for those schemas. init.v1 is unreleased under both readings, and no schema on main has been edited since |
| N-3 (new) | docs/json/README.md | 86-88 | "The contract tests enforce this", but a test cannot tell a released schema from an unreleased one: an edit plus a changed pin passes. True before 7bb0563 as well | ℹ️ Info | After the first release, only review protects a released pin |
| R-1 | src/init/apply.rs, src/sync/mod.rs | 327, 954; 735-745 | A losing concurrent apply can exit 6 instead of refusing | ⚠️ Warning | Accepted by the operator, tracked in #117 |
| IN-29, IN-30 | src/model/mod.rs, docs/init.md | 1259-1267; 241 | Carried review findings | ℹ️ Info | Tracked in #117 |

A scan for TBD, FIXME, XXX, TODO, HACK, `todo!` and `unimplemented!` found nothing in src/init, src/model/mod.rs, src/cli/mod.rs, src/exit.rs, the commit, config and temp_worktree files in src/git, docs/init.md, docs/json/README.md, init-evidence.sh or tests/harness/contract.rs. The review ledger still lists 35 open non-blocking findings.

### Advisory (New Scope, Unevidenced)

None. N-1 to N-3 can each be reproduced by reading the lines cited, and none is a blocker.

### Human Verification Required

None. The operator settled the four items in the previous report on 2026-12-22.

### Gaps Summary

There are no gaps. N-1 is a short wording fix in tests/harness/contract.rs. That file is covered by this report, so fixing it in this phase makes the report stale again; it can also go into #117 or a follow-up.

---

_Verified: 2026-12-22T20:53:09Z_
_Verifier: Claude (gsd-verifier)_
