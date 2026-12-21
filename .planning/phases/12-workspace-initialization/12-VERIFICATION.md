---
phase: 12-workspace-initialization
verified: 2026-12-21T17:18:37Z
status: human_needed
score: 177/179 must-haves verified (4/4 roadmap success criteria, 166/168 plan truths, 7/7 quick 261221-g11 truths; 0 failed, 2 backstop truths insufficient_spec)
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
covered_digest: "v4:sha256:2b535c2940500681e3e8705ed063fee136c647ce295100dec8582129f343f268"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: human_needed
  previous_score: 170/172
  gaps_closed:
    - "Previous human item 1, WR-17 (#114): the operator decided D-36 (1) and quick task 261221-g11 implements it. Through the HEAD binary, with refs/remotes/origin/HEAD naming the missing refs/remotes/origin/main, `--workspace main` refuses workspace_may_be_default (exit 4) in preview and with --apply; refs, wsx keys and main are unchanged. Removal control in the same fixture: the HEAD dangling at another branch (origin/gone) with main not on the remote previews ready. The previous report observed apply committing on main at a241ae2, and src outside tests did not change between a241ae2 and the RED commit 7f4d0b8"
    - "Previous human item 2, WR-18: the operator decided D-36 (2), which changes the wording only. Binary: the advice now reads `set wsx.protectedBranches to list the remote's default branch (the list replaces the default protected branches, so name every branch to protect)`. Per D-36, any explicit value still clears the refusal; binary confirms `wsx.protectedBranches develop` lets main preview ready, as decided"
    - "IN-23 (#115): the operator decided D-36 (3). The Wsx-Init-Run id is 32 lowercase hex digits from 16 bytes of /dev/urandom and fails closed. Binary: holder path `231b3881ccd5595c41e7a7248dba746a`, temporary path `549575947f41be2a09543c55d7018497`, both found by `%(trailers:key=Wsx-Init-Run)`"
    - "IN-28: the message no longer says the HEAD `is not set`. Binary (HEAD naming the deleted origin/gone, main on the remote) prints `is missing or names no existing branch`"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "12-08 backstop truth: run two `wsx init --apply` processes concurrently against one repository, on both the holder path and the temporary-worktree path"
    expected: "At most one manifest commit that init accepts, and at most one key write. The loser refuses"
    why_human: "verification: backstop. Only per-window injection tests exist, and D-36 adds none (UAT item 3)"
  - test: "12-15 backstop truth: interleave a holder branch switch with another writer's commit inside the holder window"
    expected: "Every interleaving ends in a refusal with no wsx key written (a post-commit switch with a verified ref is applied by design since 12-20)"
    why_human: "verification: backstop. No exhaustive or concurrent test exists (UAT item 4)"
  - test: "Confirm or reject the LLM verdicts on the judgment-tier prohibitions: 12-01..12-22 (carried) and 12-23 P1-P3"
    expected: "Operator confirms each verdict. 12-23 P1 (name a holder-path commit only with this run's exact Wsx-Init-Run line): holds, and the IN-23 caveat is gone because the id is now 128 random bits. 12-23 P2 (never write a branch init cannot rule out as the remote default): previously violated in the WR-17 case, now holds (binary refuses with nothing written). An explicit wsx.protectedBranches that omits the default still lets init write it, which D-36 (2) accepts and the advice now warns about. 12-23 P3 (init.v1 unchanged): holds; docs/json, contract.rs and Cargo files have an empty diff against a241ae2. 12-21/12-22 P1 and P2: hold, with WR-15 carried for P2"
    why_human: "Judgment-tier prohibitions. The verifier's verdicts are not authoritative (UAT items 5 and 9)"
  - test: "Confirm the fifth in-place init.v1 edit (12-21 adds required refusal.committed) under the pending 12-13 phase-close decision"
    expected: "Operator accepts or rejects in-place edits to the unshipped init.v1 against docs/json/README.md's never-changes rule. D-36 makes no further edit (docs/json: empty diff against a241ae2 and 9f4b422)"
    why_human: "Policy decision reserved for the operator; STATE.md still lists it for phase close (UAT item 6)"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-21T17:18:37Z at HEAD ae7851c (last src change cc4e93c)
**Status:** human_needed
**Re-verification:** Yes. The previous report (15:10Z) went stale when quick task 261221-g11 (D-36) changed docs/init.md, src/exit.rs, src/init/apply.rs, src/model/mod.rs and tests/harness/init.rs.

## Verdict

D-36 does what the operator decided, and the HEAD binary confirms each part:

- **WR-17 (D-36 (1)).** When `refs/remotes/origin/HEAD` names the missing `refs/remotes/origin/main`, `--workspace main` now refuses `workspace_may_be_default` (exit 4) in the preview and with `--apply`. Nothing is written.
- **WR-18 (D-36 (2)).** The advice now says to list the default branch.
- **IN-28.** The message no longer claims the HEAD is unset.
- **IN-23 (D-36 (3)).** The run id is 32 hex digits drawn from `/dev/urandom` on both commit paths, and a failed read fails closed before anything is written.

`scripts/check.sh all` passed once in this run with 1966 passed and 27 skipped. All 179 must-haves resolve, with no failures. 177 are verified. The 2 backstop truths stay `insufficient_spec`.

The status stays `human_needed` for four operator items. Two are the backstop races. The other two are confirming the judgment-tier prohibition verdicts and confirming the in-place init.v1 edit. D-36 closes the two operator items the previous report raised, WR-17 and WR-18.

WR-19, from the fresh review, reproduces through the binary. A base remote named `$(touch${IFS}pwned)` makes the `workspace_may_be_default` advice print `Run git remote set-head $(touch${IFS}pwned) --auto`. I rate it a non-blocking warning, for three reasons:
- No must-have requires shell-safe advice in error messages. T-12-06's `shell_word` mitigation covers `next` only.
- The refusal itself is correct and writes nothing.
- The hostile name has to sit in the repository's own local config, and anyone who can write that config can already run code through git.

The fix is the repository's own `command_word` convention. It is small and should go in before the PR.

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | D-36 adds refusals in `resolve_init`→`refuse_protected` (`model/mod.rs:1265-1283`), which runs before any tree read. Binary: both D-36 refusals leave the for-each-ref, wsx-config and main snapshot byte-identical. The control previews `ready` (exit 0). The full gate is green, including 3 `init_flows`, 1 `init_scenarios` and the harness `init::` tests. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified/invalid blocks writes | ✓ VERIFIED | Regression. D-36 touches no classification code (`git diff a241ae2 HEAD` covers only the 5 listed files). `init::propose` (12) and `init::presets` (3) unit tests pass in the full run. |
| 3 | Only explicit apply commits `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED | Binary: holder-path apply exits 0 `applied` with 4 keys, and the message ends `Wsx-Init-Run: 231b3881ccd5595c41e7a7248dba746a`. Temporary-path apply exits 0 `applied` with `549575947f41be2a09543c55d7018497`. The WR-17 dangling-HEAD case refuses with nothing written. `failed_random_read_commits_nothing` proves that a failed or short random read commits nothing and writes no key. |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | Carried. D-36 touches no preview-evidence path. `evidence/{gsd-core,gsd-pi,gsd-pi-declared,gap-closure}` are present. The `init_flows` tests pass in the full run. |

### Must-have count

There are 179 must-haves: the 4 roadmap SCs, 168 plan truths from 12-01..12-23 (counted as in the previous report) and 7 truths from quick task 261221-g11. D-36 (3) amends D-34's id. The `<id> is <pid hex>-<nanos hex>` clause of 12-23 truth 1 is superseded by g11 truth 5, and the rest of 12-23 truth 1 still holds. D-36 rewords the D-35 message without removing anything 12-23 truth 5 requires: it still names the branch, the remote, `git remote set-head <remote> --auto` and the key.

#### Quick 261221-g11 / D-36 (full check: code read, tests in the full run, binary repro)

| # | Truth (abridged) | Status | Evidence |
|---|------------------|--------|----------|
| 1 | D-36 (1), WR-17: key unset, HEAD symbolic naming `refs/remotes/<base>/<ws>`, target missing → `workspace_may_be_default` exit 4 in preview and apply, no commit, no key; RED at 9f4b422 | ✓ VERIFIED | Code: `refuse_protected` `model/mod.rs:1269-1281` reads `<base>/HEAD` with `exact_ref`. `named_by_head` is `Symbolic(target) if target == full_ref`, and the refusal fires when `named_by_head \|\| full_ref != Absent`. This sits inside the unchanged D-35 guard: the key is unset, the base is known and `remote_default` is None, and `remote_default:1419-1420` returns None for a dangling target. Tests: `model::tests::resolve_init_refuses_a_workspace_branch_a_dangling_remote_head_names` and `init::workspace_named_by_a_dangling_remote_head_refuses` PASS in the full run. RED: test commit 7f4d0b8 is an ancestor of fix 28b460c and touches only tests (+126/-1 model test, +87 harness). Binary `repro.sh wr17`: preview and apply exit 4, snapshot unchanged. Removal control `wr17_ctl` (HEAD → missing origin/gone, main not on the remote): exit 0 `ready`. |
| 2 | `protected_set` and `remote_default` unchanged; target back → `workspace_protected` listed false; local-only branch resolves; after `set-head --auto` main previews ready | ✓ VERIFIED | `git diff a241ae2 HEAD -- src/model/mod.rs` touches only the variant, Display, `refuse_protected` and tests. Model test controls (`local-notes`, `update-ref` back → `WorkspaceProtected{listed:false}`) and the harness control (`set-head --auto` → ready) pass. Binary: after `git fetch`, the same `--workspace main` gives `workspace_protected` (exit 4). |
| 3 | D-36 (2), WR-18: advice `set wsx.protectedBranches to list the remote's default branch`, says the list replaces the defaults, still names `git remote set-head <remote> --auto` | ✓ VERIFIED | `model/mod.rs` shared advice block. Asserted in both new tests and both amended D-35 tests, all PASS. Binary message text is quoted in the gaps_closed list. |
| 4 | IN-28: message states only checked causes; named_by_head form vs `is missing or names no existing branch`; never `is not set` | ✓ VERIFIED | Display arm by `named_by_head`. The model test asserts the absence of `is not set` and of `also exists on the base remote` in the named_by_head form. Binary `in28`: `...refs/remotes/origin/HEAD is missing or names no existing branch...`. |
| 5 | D-36 (3), IN-23: id is 32 lowercase hex of 16 bytes from /dev/urandom once per apply; no pid or clock; test source 0x00..0x0f gives `000102...0f` | ✓ VERIFIED | `apply.rs:69-101`: `RANDOM_DEVICE`, `RUN_ID_BYTES = 16`, `read_exact` and `{byte:02x}`. The test override exists only under `#[cfg(test)]`. `run_id_is_the_hex_of_sixteen_bytes_from_the_random_source` (4 trailing 0xff bytes prove exactly 16 are read) and `both_commit_paths_carry_this_runs_line` PASS. Binary: two 32-hex ids that differ, one per path. RED 9384cd8 is an ancestor of cc4e93c. |
| 6 | Failed random read (missing, or shorter than 16 bytes) → `model::Error::Git(git::Error::Io)` naming the source, before any commit; tip unchanged, no key, no `.wsx.conf`, no fixed id | ✓ VERIFIED | `commit_manifest:323` has `let run = run_id()?;` as its first statement, before `sweep_leftovers` and the holder check. `git::Error::Io` maps to `io` / GitFailed (`exit.rs:171`). `failed_random_read_commits_nothing` (4 cases) PASS. IN-32 notes that its `.wsx.conf` check cannot fail on the temporary path. The ordering is proven by the code read, so this is info only. |
| 7 | docs/init.md describes all three D-36 changes; Cargo.toml, Cargo.lock and init.v1 schema unchanged from 9f4b422; `check.sh all` passes | ✓ VERIFIED | docs/init.md:69-82 covers both triggers, the replace-the-defaults warning and D-35/D-36. Lines 234-238 cover the 128-bit id, `/dev/urandom`, the `io` exit 6 fail-closed path and `never falls back`. `process id and the time in nanoseconds` gives 0. `git diff --quiet 9f4b422 HEAD -- Cargo.toml Cargo.lock docs/json` exits 0. Full gate exit 0. |

#### 12-01..12-23 (regression)

| Plan | Truths | Status | Evidence |
|------|--------|--------|----------|
| 12-08 | Two racing applies (`backstop`) | ? insufficient_spec | Unchanged. Human item 1. |
| 12-15 | Any interleaving of switch and foreign commit ends in a refusal with no key (`backstop`) | ? insufficient_spec | Unchanged. Human item 2. |
| 12-23 | 9 truths | ✓ VERIFIED | verify.artifacts 9/9 and verify.key-links 4/4, exit 0. The D-34 naming gate `made_by_this_run:731-739` is unchanged (exact line match, failed read → false). `post_commit_cherry_pick_of_a_copy_names_no_commit`, `..._of_an_earlier_run_names_no_commit`, `holder_commit_without_a_reflog_names_this_runs_commit`, `run_line_dropped_by_a_message_hook_names_no_commit`, `subject_edit_or_reflog_loss_still_names_init_commit`, `made_by_this_run_needs_this_runs_line`, `post_commit_switch_still_applies`, `contract::init_doc_names_every_refusal_kind` and `contract::schema_files_match_their_pins` all PASS in the full run. Truth 1's id-format clause is superseded by D-36 (3), as described above. |
| 12-01, 12-03..12-19 | All non-backstop truths | ✓ VERIFIED | verify.artifacts and verify.key-links pass for each (exit 0). Full gate green. |
| 12-02 | All truths | ✓ VERIFIED | Artifacts 3/4. The miss is `wsx init --workspace` in src/cli/mod.rs. The literal is built in `src/init/mod.rs:1086` `candidates_message`, which `cli/mod.rs:837` calls. `init::two_candidates_need_workspace_flag` PASS. Predates D-36. |
| 12-20, 12-21, 12-22 | Non-superseded truths | ✓ VERIFIED | Misses only on patterns their successors supersede: 12-20 docs `does not end in it` (superseded by 12-21 truth 8; absent since before 4de1bfb); 12-21 `pub fn head_log` and the `head_log\(` link (12-23 truth 1); 12-22's 5 artifact and 3 link patterns (12-23 truth 9). Same set as the previous report. |

**Score:** 177/179 (4/4 SCs, 166/168 plan truths, 7/7 g11 truths; 0 failed, 2 insufficient_spec; 0 present-but-behavior-unverified)

### Prohibitions (judgment tier, non-authoritative verdicts, each flagged unverified-prohibition, human review recommended)

| Prohibition | LLM verdict |
|-------------|-------------|
| 12-23 P1 (INIT-03 safety): name a holder-path commit only when its own message carries this run's exact `Wsx-Init-Run` line | Holds. D-36 strengthens it: the line is now 128 random bits, so neither pid reuse nor a stuck clock can repeat it (IN-23 closed). |
| 12-23 P2 (INIT-01 safety): never commit on or write keys for a workspace branch init cannot rule out as the base remote's shared default | **Now holds** in the WR-17 case (binary: exit 4, nothing written). An explicit `wsx.protectedBranches` that omits the default still lets init write it. D-36 (2) accepts that, treating the key as the operator's statement, and the advice now warns about it. |
| 12-23 P3 (compatibility): init.v1 unchanged | Holds. docs/json and contract.rs have an empty diff against a241ae2, and `schema_files_match_their_pins` passes. |
| 12-21 and 12-22 P1 and P2 | Hold. WR-15 is carried for P2. |
| 12-01..12-19 | Earlier verdicts carried. |

The quick plan declares no prohibitions block.

### Required Artifacts (quick 261221-g11)

`verify.artifacts` on the g11 plan gives 4/4 (exit 0).

| Artifact | Status | Details |
|----------|--------|---------|
| src/model/mod.rs `named_by_head` | ✓ VERIFIED | Variant field, Display branch, `refuse_protected` raise, model test |
| tests/harness/init.rs `fn workspace_named_by_a_dangling_remote_head_refuses` | ✓ VERIFIED | PASS through the built binary |
| src/init/apply.rs `/dev/urandom` | ✓ VERIFIED | `RANDOM_DEVICE` read by `run_id`; two new tests PASS |
| docs/init.md `to list the remote's default branch` | ✓ VERIFIED | 1 occurrence; also covers D-36 and `/dev/urandom` |

### Key Link Verification

`verify.key-links` on the g11 plan gives 0/3, because the links carry no pattern and Rust never names the target file path. All three were checked by hand:

| From | To | Via | Status |
|------|----|-----|--------|
| model/mod.rs | exit.rs | `WorkspaceMayBeDefault { .. }` → `workspace_may_be_default`, InvalidConfig (`exit.rs:106`) | ✓ WIRED (binary exit 4, kind workspace_may_be_default; `every_model_error_has_its_class` PASS) |
| tests/harness/init.rs | model/mod.rs | built binary: `init --json --workspace main` → `resolve_init` → `refuse_protected` | ✓ WIRED (harness test PASS; independent binary repro) |
| init/apply.rs | git/mod.rs | `commit_manifest`'s first statement `let run = run_id()?;` → `git::Error::Io` | ✓ WIRED (`apply.rs:323`; `failed_random_read_commits_nothing` PASS) |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| init.v1 `error.kind` `workspace_may_be_default` (D-36) | refusal | `exact_ref(<base>/HEAD)` symref target vs the workspace full ref | Yes. Binary wr17: refusal; wr17_ctl: ready | ✓ FLOWING |
| manifest commit message trailer | run id | 16 bytes of `/dev/urandom` → hex | Yes. Distinct 32-hex ids per run and per path | ✓ FLOWING |
| `refusal.commit` after the holder commit | init's commit | commit object message via `commit_message` and `made_by_this_run` | Yes (unchanged; tests PASS) | ✓ FLOWING |

### Behavioral Spot-Checks

The scratch repos live under `/tmp/p12v6/runs/`, with an isolated `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_NOSYSTEM=1` and git 2.56.1. The binary is `target/debug/wsx`, built by the full gate at ae7851c and copied to `/tmp/p12v6/bin`. The fixture is a bare origin with HEAD → main, where main = develop + `notes/a` and workspace/dev = develop + `notes/b`, cloned with `followRemoteHEAD never`. The script is `/tmp/p12v6/repro.sh <case>`.

| Behavior | Case | Result | Status |
|----------|------|--------|--------|
| D-36 (1): HEAD dangling at origin/main | `wr17` | preview exit 4 and apply exit 4 `workspace_may_be_default`; refs, wsx keys and main snapshot unchanged | ✓ PASS |
| Same fixture after `git fetch` | `wr17` (ctl_fetched) | exit 4 `workspace_protected` | ✓ PASS |
| Removal control: HEAD dangling at origin/gone, main not on the remote | `wr17_ctl` | exit 0 `ready` | ✓ PASS (refusal depends on the HEAD naming the branch) |
| WR-18 as decided: explicit `wsx.protectedBranches develop` | `wr17_listed` | exit 0 `ready` (D-36 (2) changes wording only) | ✓ PASS (as decided) |
| IN-28 wording | `in28` | `is missing or names no existing branch`; no `is not set` | ✓ PASS |
| IN-23 holder path | `runid` | exit 0 `applied`, 4 keys, trailer `231b3881ccd5595c41e7a7248dba746a` | ✓ PASS |
| IN-23 temporary path | `runid_temp` (detached holder) | exit 0 `applied`, trailer `549575947f41be2a09543c55d7018497` | ✓ PASS |
| WR-19 | `wr19` (base remote `$(touch${IFS}pwned)`, its HEAD deleted) | exit 4 `workspace_may_be_default`; advice prints `Run git remote set-head $(touch${IFS}pwned) --auto` unquoted; wsx itself ran nothing (no `pwned` file) | ⚠️ WARN |
| Full gate | `scripts/check.sh all` at ae7851c, once | exit 0, `check.sh: all OK`, `1966 tests run: 1966 passed, 27 skipped`; 0 FAIL lines | ✓ PASS |
| 20 named D-36 and regression tests | grep of the saved gate log (`/tmp/p12v6/all.log`) for `PASS .* <name>$` | each found exactly once | ✓ PASS |

### Probe Execution

Step 7c: no `scripts/*/tests/probe-*.sh` exists, and neither 12-23 nor g11 declares a probe.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13, 12-23, g11 | ✓ SATISFIED | SC1. The WR-17 hole in 12-23's INIT-01 prohibition is closed by D-36 (1). |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2. |
| INIT-03 | 12-04, 12-06..12-08, 12-10, 12-12..12-17, 12-20..12-23, g11 | ✓ SATISFIED (backstops to operator) | SC3, 12-23 truths and g11 truths 5-6. |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4. |

All four IDs are claimed by plans, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned. The traceability table (REQUIREMENTS.md:276-279) still reads "Gaps Found" and the checkboxes at 156-159 are unticked. The orchestrator updates them.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/model/mod.rs | 540, 559-565 | WR-19: `git remote set-head {remote} --auto` uses `shown` (display quoting), not `command_word`, so `$(…)` in a remote name survives into pasteable advice | ⚠️ Warning | Reproduced through the binary. It fails no must-have: the refusal is right and writes nothing, and T-12-06's shell_word mitigation covers `next` only. It needs a hostile remote name in local config. The neighboring `RemoteDefaultInvalid` advice already uses `command_word`. Recommend fixing before the PR. Ledger: open. |
| src/init/apply.rs | 2369-2406 | IN-32: `.wsx.conf` assertion cannot fail on the temporary path; sweep ordering not pinned by the test | ℹ️ Info | The code is correct (`run_id()?` is the first statement). Only the guard is weak. |
| src/model/mod.rs | 540-551 | IN-33: `refs/remotes/{remote}/{branch}` built from two separately quoted parts | ℹ️ Info | Cosmetic, for non-ASCII names only. |
| src/model/mod.rs | 1259-1267 | IN-29: `remote_default` read twice | ℹ️ Info | Carried, excluded by the operator note. |
| docs/init.md | 241 | IN-30: "sets no environment variable for git" is broader than true | ℹ️ Info | Carried. |

No TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` appears in the lines D-36 added to the five changed files. The new `expect(` calls are test-only. There is no `set_var` or `remove_var` call.

### Advisory (New Scope, Unevidenced)

None. WR-19 is evidenced, and it is a warning, not a blocker. IN-32 and IN-33 were read from the source and are informational.

### Human Verification Required

1. **12-08 race (backstop).** Two concurrent `--apply` runs give at most one accepted commit and one key write (UAT item 3).
2. **12-15 interleavings (backstop).** Every switch and foreign-commit interleaving ends in a refusal with no key (UAT item 4).
3. **Judgment prohibitions.** Confirm or reject the verdicts above. 12-23 P2 now holds (UAT items 5 and 9).
4. **Fifth in-place init.v1 edit.** This falls under the pending 12-13 phase-close confirmation, and D-36 adds no edit (UAT item 6).

12-UAT.md still shows all 9 items `[pending]` with no recorded results. Operator decisions have resolved items 1 and 2 (D-34, D-35, implemented in 12-23) and items 7 and 8 (D-36, implemented in g11). Their results should be recorded there. Items 3, 4, 5/9 and 6 remain outstanding.

### Gaps Summary

There are no gaps against the must-haves. D-36 closes the one INIT-01 hole the previous report escalated. A cached default-branch pointer that dangles at the workspace branch now refuses, and the check gives the expected verdict when the variable is removed. The advice no longer steers users to a `wsx.protectedBranches` value that leaves the default branch open, and the run id that D-34 put into pushed history can no longer repeat. The new review's WR-19 is a real defect in the advice text, but it fails no must-have. It is a one-line change to the existing `command_word` convention and is recommended before the PR. The remaining open items are the operator's: the two backstop races, the prohibition verdicts and the init.v1 policy decision.

---

_Verified: 2026-12-21T17:18:37Z_
_Verifier: Claude (gsd-verifier)_
