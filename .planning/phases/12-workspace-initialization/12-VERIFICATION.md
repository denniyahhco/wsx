---
phase: 12-workspace-initialization
verified: 2026-12-21T22:28:51Z
status: human_needed
score: 184/186 must-haves verified (4/4 roadmap success criteria, 166/168 plan truths, 7/7 quick 261221-g11 truths, 7/7 quick 261221-ic8 truths; 0 failed, 2 backstop truths insufficient_spec)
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
covered_digest: "v4:sha256:486916e45b950921a23bad2dec2af68af023b5bbc59a469df52402dffebb0cf7"
behavior_unverified: 0
overrides_applied: 0
decision_coverage:
  honored: 34
  total: 35
  not_honored: [D-36]
re_verification:
  previous_status: human_needed
  previous_score: 177/179
  gaps_closed:
    - "WR-19 (#116), the previous report's open warning. Through the binary, with a base remote named `$(touch${IFS}pwned)`, both forms of the workspace_may_be_default message now print `git remote set-head '$(touch${IFS}pwned)' --auto`. Running the printed command under sh and bash sets the remote's HEAD and creates no `pwned` file. Running the old unquoted text in the same repository creates it"
    - "IN-33: each refs/remotes/... name in that message is one C-quoted unit. Putting the spliced form back in a scratch copy fails the new model test"
    - "IN-32: failed_random_read_commits_nothing now pins the read before the sweep and before the temporary worktree. Two mutations in a scratch copy failed it, one on each new assertion"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "12-08 backstop truth: decide whether the sampled race evidence below is enough, and whether a losing apply may exit 6 with a git error instead of refusing"
    expected: "At most one manifest commit that init accepts and at most one key write; the loser refuses. Observed in 320 two-process trials where both were counted (130 holder path, 190 temporary path): exactly one manifest commit and one set of four keys every time. On the temporary path 23 of 480 losers exited 6 (`io` or `git_failed`) instead of refusing, with the branch holding one manifest commit and one key set in every such trial that was counted"
    why_human: "verification: backstop. The repository has no concurrent test, the trials are a sample, and the exit-6 loser does not match the truth's `the loser refuses` wording (UAT item 3)"
  - test: "12-15 backstop truth: decide whether the sampled interleaving evidence below is enough for `any interleaving`"
    expected: "Every interleaving of a holder branch switch and a foreign commit inside the holder window ends in a refusal with no wsx key written. Observed: all 66 trials whose foreign commit was timed as landing inside the window refused with no key. Every timed `applied` run had the foreign commit land after init's commit command finished"
    why_human: "verification: backstop. The statement covers every interleaving and the evidence is a sample; no exhaustive or property-based test exists (UAT item 4)"
  - test: "Confirm or reject the LLM verdicts on the judgment-tier prohibitions: 12-01..12-22 (carried) and 12-23 P1-P3"
    expected: "Operator confirms each verdict. 12-23 P1 (name a holder-path commit only with this run's exact Wsx-Init-Run line): holds. 12-23 P2 (never write a branch init cannot rule out as the remote default): holds; an explicit wsx.protectedBranches that omits the default still lets init write it, which D-36 (2) accepts and the advice warns about. 12-23 P3 (init.v1 unchanged): holds. 12-21 and 12-22 P1 and P2: hold, with WR-15 carried for P2"
    why_human: "Judgment-tier prohibitions. The verifier's verdicts are not authoritative (UAT items 5 and 9)"
  - test: "Confirm the fifth in-place init.v1 edit (12-21 adds required refusal.committed) under the pending 12-13 phase-close decision"
    expected: "Operator accepts or rejects in-place edits to the unshipped init.v1 against docs/json/README.md's never-changes rule. Quick 261221-ic8 makes no further edit (docs/ has an empty diff against b66c4e4)"
    why_human: "Policy decision reserved for the operator; STATE.md still lists it for phase close (UAT item 6)"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-21T22:28:51Z at HEAD 361abfc (last src change 3312383)
**Status:** human_needed
**Re-verification:** Yes. The previous report (17:18Z, at ae7851c) went stale when quick task 261221-ic8 changed src/init/apply.rs and src/model/mod.rs.

## Verdict

The phase goal is achieved in the code. No must-have failed. The status stays `human_needed` for four operator items, the same four as before, two of them now with observed evidence.

What changed since ae7851c is one production change and three test changes:

- **WR-19 and IN-33 (71117de).** Only the `WorkspaceMayBeDefault` arm of `Display for Error` changed. The `git remote set-head` operand is now shell-quoted, and each full ref is quoted whole. The refusal logic, exit code and error kind are untouched.
- **IN-32 (3312383).** Test only. `commit_manifest` still hashes to `60319a40...`, its b66c4e4 text.

`git diff b66c4e4 HEAD` is empty for Cargo.toml, Cargo.lock, bin/wsx, tests/, docs/, scripts/, README.md and src/exit.rs.

This run raced `wsx init --apply` through the binary, which earlier rounds did not. The safety bounds held in every trial. It also found one new non-blocking defect: on the temporary-worktree path a losing apply sometimes exits 6 with a raw git error instead of refusing (R-1 below).

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | Binary, `sc` case: a bare `wsx init` reports mode `preview`, exit 1 `not_ready`, all 4 differences as `unclassified` and 4 keys as `write`. `--dry-run` with declarations exits 0 `ready` and shows the proposal. Refs, config and index hashes, the HEAD reflog, the `.git` file list and `git status` are identical before and after two previews and two refused applies. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified/invalid blocks writes | ✓ VERIFIED | Binary: `--only notes --modified shared.txt --preset gsd --preset agents` proposes `only .claude`, `only .planning`, `only notes`, `modified shared.txt`, and the committed file holds the same lines. An apply with undeclared paths refuses `unclassified_paths`. A `--manifest` holding `shared notes` is reported as `shared_entry` and refused. Nothing was written in either case. The `init::propose` (12) and `init::presets` (3) unit tests pass in the full run. |
| 3 | Only explicit apply commits `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED | Binary: apply commits one file and writes 4 keys. A staged file, an unstaged edit and an untracked file are unchanged afterwards. A rerun gives `already_initialized`, and a rerun with other declarations refuses `manifest_differs`; neither changes the tip or the config. The races below add at most one commit and one key set. |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | `cmp` of before.snapshot and after.snapshot is identical in all 6 evidence directories, 3 original and 3 gap-closure. Binary, disposable repository: `wsx check` exits 0, a clean push is accepted, and a push carrying `notes/z` is refused with exit 1. The three `init_flows` tests pass in the full run. |

### Must-have count

There are 186 must-haves: 4 roadmap criteria, 168 plan truths, 7 truths from quick 261221-g11 and 7 from quick 261221-ic8.

The 23 plans declare 177 truths. Nine were replaced outright by a later plan or decision and are counted once, in their current form: 12-05.2 (by 12-18, D-30), 12-20.1 and 12-21.1 (by 12-22.1), 12-21.3 (by 12-22.4), 12-21.7 (by 12-22.7), and 12-22.1, 12-22.4, 12-22.6 and 12-22.7 (by 12-23). That gives the 168 the earlier reports used.

#### Quick 261221-ic8 (full check)

| # | Truth (abridged) | Status | Evidence |
|---|------------------|--------|----------|
| 1 | WR-19: both message forms print `git remote set-head '$(touch${IFS}pwned)' --auto`, with no `$(` outside the quoted word; the test fails before the fix | ✓ VERIFIED | Code: `command_word(remote, "<remote>")` in the shared advice `write!`. Binary, `hostile` case: both forms (HEAD absent, HEAD dangling) print the quoted command at exit 4. Failing control: `shown(remote)` put back in a scratch copy makes the test FAIL at mod.rs:2789 on the unquoted command. |
| 2 | Prose keeps display quoting; `origin` still prints bare | ✓ VERIFIED | Binary: the prose reads `the base remote $(touch${IFS}pwned)`, and the `wr17` and `in28` cases print `git remote set-head origin --auto`. Both harness refusal tests PASS. |
| 3 | A remote no shell quoting can carry prints `<remote>` | ✓ VERIFIED | Model test, both forms, PASS. `shell_word` returns None for non-ASCII bytes (quote.rs:54). |
| 4 | IN-33: each full ref is one C-quoted unit; the test fails before the fix | ✓ VERIFIED | Refs are built from `rung_prefix` as bytes and passed whole to `shown`, the construction `refuse_protected` uses. Failing control: the spliced form put back in a scratch copy makes the test FAIL at mod.rs:2843. |
| 5 | IN-32: the seeded leftover survives, nothing new appears and only `work` is registered; the test fails under mutations | ✓ VERIFIED | PASS unmutated. Control A (read moved below the sweep): FAIL at apply.rs:2437, listing `[]` instead of the seeded pair. Control C (sweep removed, temporary worktree leaked): FAIL at apply.rs:2428, a second worktree registered. The plan's Control B was not rerun; it hits the same assertion as A. |
| 6 | `commit_manifest` byte-identical; Cargo files, bin/wsx and tests/sandbox.sh unchanged; full gate exits 0 | ✓ VERIFIED | Hash `60319a402129816190af699051723091543c66d7` recomputed at HEAD. Empty diff against b66c4e4. Gate: see Behavioral Spot-Checks. |
| 7 | Ledger records WR-19, IN-32 and IN-33 as fixed, `open: 35` | ✓ VERIFIED | `open: 35`, `total: 57`, and 35 entries with `disposition: open`. |

#### Quick 261221-g11 / D-36 (regression)

All 7 truths ✓ VERIFIED. The ic8 change rewords nothing for bare names.

- **Dangling HEAD naming main:** preview and apply exit 4 with nothing written.
- **Removal control, HEAD dangling elsewhere:** `ready`.
- **After a fetch:** `workspace_protected`.
- **Run ids:** 32 hex digits on both paths, `8cef81bc9b2c32733e2c1696e92365fe` and `5e55ae0d04307a5e80490199c95f9145`.

The three g11 key links still report 0/3 from the tool because they carry no pattern. Each was confirmed by reading the code.

#### 12-01..12-23 (regression)

| Plan | Truths | Status | Evidence |
|------|--------|--------|----------|
| 12-08 | Two racing applies (`backstop`) | ? insufficient_spec | Human item 1, with the race evidence below. |
| 12-15 | Any interleaving of switch and foreign commit (`backstop`) | ? insufficient_spec | Human item 2, with the interleaving evidence below. |
| 12-01, 12-03..12-19, 12-23 | All other truths | ✓ VERIFIED | `verify.artifacts` and `verify.key-links` exit 0 for each plan. Full gate green. None of the code behind them changed since ae7851c. |
| 12-02 | All truths | ✓ VERIFIED | Artifacts 3/4. The missed literal `wsx init --workspace` is built in src/init/mod.rs, not src/cli/mod.rs. `init::two_candidates_need_workspace_flag` PASS. |
| 12-20, 12-21, 12-22 | Truths still in force | ✓ VERIFIED | The tool misses are only patterns a later plan supersedes: `does not end in it`, `head_log`, and the reflog-action patterns 12-23 truth 9 lists. Same set as the previous report. |

**Score:** 184/186 truths verified (0 failed, 2 insufficient_spec, 0 present but behavior-unverified)

### Race and interleaving evidence (new in this report)

These trials used `target/debug/wsx` in disposable clones on a loaded 4-core host, with random start offsets.

**Two concurrent `--apply` runs (12-08):**

| Path | Trials | Result |
|------|--------|--------|
| Holder | 130 (60 of them with a 0.4 s pre-commit and post-commit hook to widen the window) | Exactly 1 manifest commit and 4 key lines every time. Losers: `already_initialized`, `worktree_manifest_exists` or `config_locked`. |
| Temporary worktree | 480 | In the 190 trials that counted them, exactly 1 manifest commit and 4 key lines every time. 23 losers exited 6 with `io` or `git_failed` (R-1). The outcomes recorded for the others were `already_initialized`, `workspace_moved` or `config_locked`. |

**Holder switch plus a foreign commit (12-15):** 340 trials. The last 210 recorded when the foreign commit landed relative to the end of init's post-commit hook.

| Foreign commit landed | Trials | Result |
|-----------------------|--------|--------|
| Inside the window | 66 | All refused (`holder_switched`, `hook_changed_commit` or `workspace_moved`), 0 keys written |
| Init's commit never completed | 119 | All refused, 0 keys written |
| After the window | 25 | All `applied`, init's commit on the workspace branch, as designed since 12-20 |

One untimed trial ended in exit 6 `git_failed` with no key written. Its message was not kept, and 210 further trials did not reproduce it.

### Prohibitions (judgment tier, non-authoritative verdicts, each flagged unverified-prohibition, human review recommended)

| Prohibition | LLM verdict |
|-------------|-------------|
| 12-23 P1: name a holder-path commit only when its own message carries this run's exact `Wsx-Init-Run` line | Holds. `made_by_this_run` (apply.rs:731) compares whole lines and returns false on a failed read. |
| 12-23 P2: never commit on or write keys for a workspace branch init cannot rule out as the base remote's shared default | Holds in both the D-35 and D-36 cases (binary). An explicit `wsx.protectedBranches` that omits the default still lets init write it, as D-36 (2) decided. |
| 12-23 P3: init.v1 unchanged | Holds. docs/ has an empty diff, and `contract::schema_files_match_their_pins` passes. |
| 12-21 and 12-22 P1 and P2 | Hold. WR-15 is carried for P2. |
| 12-01..12-19 | Earlier verdicts carried. |

No plan declares a `test`-tier prohibition, and neither quick plan declares any.

### Required Artifacts (quick 261221-ic8)

`verify.artifacts` gives 3/3 (exit 0).

| Artifact | Status | Details |
|----------|--------|---------|
| src/model/mod.rs | ✓ VERIFIED | Shell-quoted operand, whole-ref display, two model tests |
| src/init/apply.rs | ✓ VERIFIED | Seed, survival and registration checks; `worktree_records` helper |
| 12-REVIEW-DISPOSITION.md | ✓ VERIFIED | Three findings recorded as fixed |

### Key Link Verification (quick 261221-ic8)

`verify.key-links` gives 3/3 (exit 0).

| From | To | Via | Status |
|------|----|-----|--------|
| src/model/mod.rs | src/git/quote.rs | `command_word` calls `git::shell_word` | ✓ WIRED (binary prints the quoted word) |
| tests/harness/init.rs | src/model/mod.rs | the built binary prints the message | ✓ WIRED (both harness tests PASS) |
| src/init/apply.rs | src/git/temp_worktree.rs | `run_id()?` runs before `sweep_leftovers` and `TempWorktree::create` | ✓ WIRED (Control A fails when it is reordered) |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| `workspace_may_be_default` message | remote name | `remote()` reads the configured `wsx.baseRemote` | Yes: the hostile name set in config appears quoted | ✓ FLOWING |
| Manifest commit trailer | run id | 16 bytes of `/dev/urandom` | Yes: different ids on each run | ✓ FLOWING |
| Preview differences, proposal and keys | tree diff and config reads | git trees and local config | Yes: matches the fixture | ✓ FLOWING |

### Behavioral Spot-Checks

Scratch repositories used an isolated `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_NOSYSTEM=1` and a copy of `target/debug/wsx` built after the last source commit.

| Behavior | Result | Status |
|----------|--------|--------|
| WR-19: run the advised command under `sh` and `bash` | exit 0, remote HEAD set, no `pwned` file | ✓ PASS |
| WR-19 failing control: run the old unquoted text | `pwned` created | ✓ PASS (the quoting is what prevents it) |
| D-36 dangling HEAD, removal control, explicit key, IN-28 wording | exit 4 / 0 / 0 / 4 as decided | ✓ PASS |
| Holder and temporary apply | exit 0 `applied`, 32-hex trailer | ✓ PASS |
| Preview, classify, apply, rerun, check, clean push, personal push | as in the success criteria table | ✓ PASS |
| Three changed or added tests rerun in the scratch copy of HEAD | each exit 0 | ✓ PASS |
| Full gate `scripts/check.sh all` at 361abfc (run by the orchestrator, log read) | exit 0; `1968 tests run: 1968 passed (3 slow), 27 skipped`; 0 FAIL lines | ✓ PASS |
| 21 named tests in that log | each PASS exactly once | ✓ PASS |

An earlier log beside it, `all.log`, is a run cancelled by a signal after 560 tests. It is not a failure and was not used.

### Probe Execution

Step 7c: no `scripts/*/tests/probe-*.sh` exists, and no plan declares a probe.

### Test Quality Audit

| Test | Linked Req | Active | Circular | Assertion Level | Verdict |
|------|-----------|--------|----------|-----------------|---------|
| `may_be_default_advice_quotes_the_remote_for_the_shell` | INIT-01 | Yes | No | Value | Sound; control fails it |
| `may_be_default_message_shows_each_full_ref_whole` | INIT-01 | Yes | No | Value | Sound; control fails it |
| `failed_random_read_commits_nothing` | INIT-03 | Yes | No | Behavioral | Sound; two controls fail it on different assertions |

No `#[ignore]` appears in src/init, tests/harness/init*.rs or tests/harness/contract.rs. The 27 skipped tests are outside those files.

### Decision Coverage

The gate reports 34 of 35 decisions honored and lists D-36 as not found. That is a limit of the gate, which reads phase plans and not quick tasks. D-36 is implemented by quick 261221-g11 and confirmed through the binary above. This does not affect the status.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13, 12-23, g11, ic8 | ✓ SATISFIED | SC1 |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2 |
| INIT-03 | 12-04, 12-06..12-08, 12-10, 12-12..12-17, 12-20..12-23, g11, ic8 | ✓ SATISFIED (backstops to operator) | SC3 and the race evidence |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4 |

All four IDs are claimed by plans, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned. REQUIREMENTS.md still shows them unticked (156-159) and as "Gaps Found" (276-279); the orchestrator updates those.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/init/apply.rs, src/sync/mod.rs | 327, 954; 735-745 | R-1 (new): both holder checks list every worktree and run git inside detached ones. When another init removes its temporary worktree meanwhile, the losing apply fails with exit 6 `io` or `git_failed` instead of refusing | ⚠️ Warning | 23 of 480 temporary-path races. The last 200 trials inspected the 9 losers they produced: 8 failed in `git rev-parse --absolute-git-dir` in a vanished worktree with no commit made. The ninth failed in `git worktree list` itself and left one unreachable, unpublished commit. All 9 ended with one manifest commit on the branch, 4 keys, and no leftover worktree. Not caused by ic8. 90 previews raced against an apply did not hit it. Not in the review ledger. |
| src/model/mod.rs | 1259-1267 | IN-29: `remote_default` read twice | ℹ️ Info | Carried |
| docs/init.md | 241 | IN-30: "sets no environment variable for git" is broader than true | ℹ️ Info | Carried |

A scan for TBD, FIXME, XXX, TODO, HACK, `todo!` and `unimplemented!` found nothing in src/init, src/model/mod.rs, src/cli/mod.rs, src/exit.rs, the commit, config and temp_worktree files in src/git, docs/init.md or init-evidence.sh. The ic8 lines add no `set_var` or `remove_var`.

### Advisory (New Scope, Unevidenced)

None. R-1 is new and reproduced. It is a warning, not a blocker, because the losing run fails closed and the winning run's result is correct.

### Human Verification Required

1. **12-08 race (backstop).** Accept the sampled evidence, or ask for a concurrent test. Decide whether an exit-6 loser (R-1) is acceptable or should be fixed first (UAT item 3).
2. **12-15 interleavings (backstop).** Accept the sampled evidence, or ask for a property-based test (UAT item 4).
3. **Judgment prohibitions.** Confirm or reject the verdicts above (UAT items 5 and 9).
4. **Fifth in-place init.v1 edit.** Falls under the pending 12-13 phase-close confirmation (UAT item 6).

12-UAT.md still shows all 9 items `[pending]`. Operator decisions have settled items 1 and 2 (D-34, D-35) and items 7 and 8 (D-36), and their results should be recorded there.

### Gaps Summary

There are no gaps against the must-haves. Quick 261221-ic8 does what it claims, and the controls show its three tests can fail. The one new finding, R-1, is an unhelpful error in a narrow race, with nothing written by the loser. It needs an issue, and a decision on whether to fix it before the PR.

---

_Verified: 2026-12-21T22:28:51Z_
_Verifier: Claude (gsd-verifier)_
