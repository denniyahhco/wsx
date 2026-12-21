---
phase: 12-workspace-initialization
verified: 2026-12-21T15:10:00Z
status: human_needed
score: 170/172 must-haves verified (4/4 roadmap success criteria, 166/168 plan truths; 0 failed, 2 backstop truths insufficient_spec)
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
covered_digest: "v4:sha256:7086da6ccb6fd21785e97bc7b56c37d4111ab73c9e7aca98bc5aeef97deac7fd"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: human_needed
  previous_score: 166/168
  gaps_closed:
    - "Human item 1 of the previous report, IN-22 (a hook's commit with init's subject named as init's): the operator decided D-34 and 12-23 implements it. Through the HEAD binary, the previous report's IN-22 repro now gives holder_switched, refusal.commit null, committed true, and the cherry-pick (whose id equals the pre-run copy O) is named nowhere. The previous report's run at bc4ccc9 (same src as 4de1bfb) named it"
    - "Human item 2 of the previous report, WR-07 (--workspace main with no cached remote HEAD commits on main): the operator decided D-35 and 12-23 implements it. Through the HEAD binary, preview and apply both exit 4 workspace_may_be_default, main does not move, 0 wsx keys"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "Decide WR-17 (new, from the 12-23 review): extend D-35 to a cached base-remote HEAD that dangles at the workspace branch, or accept it. Repro: a clone whose origin HEAD is main; `git remote set-head origin main && git branch -r -d origin/main`; on main run `wsx init --workspace main --base-ref develop --only notes --push-remote origin --apply --json`"
    expected: "Operator decision. Observed at HEAD a241ae2: preview exit 0 `ready`, apply exit 0 `applied`, `chore(wsx): add workspace manifest` committed on main, 4 wsx keys written, wsx.sourceBranch=main. Controls in the same fixture: origin/HEAD resolving to origin/main gives workspace_protected (exit 4); no origin/HEAD with origin/main present gives workspace_may_be_default (exit 4). Options (12-REVIEW.md WR-17): also refuse when refs/remotes/<base>/HEAD is a symref whose target is refs/remotes/<base>/<workspace branch>, whether or not that target exists; or accept the case as outside D-35"
    why_human: "D-35 is a locked operator decision and its three conditions are implemented exactly (12-23 truth 5 holds as worded). The 12-23 INIT-01 prohibition ('never commits on, or writes keys for, a workspace branch it cannot rule out as the base remote's shared default branch') is violated in this case. Changing D-35's conditions needs the operator. If the operator holds the prohibition binding, this becomes a gap and needs a gap plan"
  - test: "Decide WR-18 together with WR-17: the workspace_may_be_default advice 'or set wsx.protectedBranches' accepts any value, and any value clears the refusal. Repro: the WR-07 fixture plus `git config --local wsx.protectedBranches develop`, then `wsx init --workspace main ... --apply`"
    expected: "Operator decision on wording only (D-35 requires the message to name the key). The harness test `init::workspace_on_a_remote_without_a_cached_head_refuses` itself shows `wsx.protectedBranches develop` letting main preview ready. Option (12-REVIEW.md WR-18): say the key must list the remote's default branch, since it replaces the defaults"
    why_human: "The advice's content is a UX and safety-policy call inside a locked decision"
  - test: "12-08 backstop truth: run two `wsx init --apply` processes concurrently against one repository, on both the holder path and the temporary-worktree path"
    expected: "At most one manifest commit that init accepts, and at most one key write. The loser refuses"
    why_human: "verification: backstop. Only per-window injection tests exist; 12-23 adds none"
  - test: "12-15 backstop truth: interleave a holder branch switch with another writer's commit inside the holder window"
    expected: "Every interleaving ends in a refusal with no wsx key written (a post-commit switch with a verified ref is applied by design since 12-20)"
    why_human: "verification: backstop. No exhaustive or concurrent test exists"
  - test: "Confirm or reject the LLM verdicts on the judgment-tier prohibitions: 12-01..12-22 (carried) and 12-23 P1-P3"
    expected: "Operator confirms each verdict. 12-23 P1 (name a holder-path commit only with this run's exact Wsx-Init-Run line): holds; IN-23 caveat. 12-23 P2 (never write a branch init cannot rule out as the remote default): violated in the WR-17 case. 12-23 P3 (init.v1 unchanged): holds. 12-21/12-22 P1 and P2, previously strained by IN-22: IN-22 no longer reproduces, so they hold, with WR-15 carried for P2"
    why_human: "Judgment-tier prohibitions. The verifier's verdicts are not authoritative"
  - test: "Confirm the fifth in-place init.v1 edit (12-21 adds required refusal.committed) under the pending 12-13 phase-close decision"
    expected: "Operator accepts or rejects in-place edits to the unshipped init.v1 against docs/json/README.md's never-changes rule. 12-23 makes no further edit (docs/json, contract.rs, Cargo files: empty diff against 4de1bfb)"
    why_human: "Policy decision reserved for the operator; STATE.md still lists it for phase close"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-21T15:10:00Z
**Status:** human_needed
**Re-verification:** Yes, after gap plan 12-23 (IN-22 per D-34, WR-07 per D-35)

## Verdict

12-23 implements D-34 and D-35 as the operator locked them, and both earlier operator items are closed. The
previous report's IN-22 repro, re-run through the HEAD binary, names nothing. In that same-second fixture the
cherry-pick even reproduces the pre-run copy's object id, and it is still not named. The WR-07 repro now refuses
`workspace_may_be_default` in both preview and apply, writing nothing. All nine 12-23 truths hold. The named tests
pass one by one, and the full gate is green at HEAD (1962 passed, 27 skipped).

No must-have fails as worded. The status stays `human_needed` because the 12-23 review's WR-17 holds up when run
through the binary. When the cached `origin/HEAD` dangles at `origin/main`, `--workspace main --apply` commits on
`main` and writes all four keys. That breaks 12-23's own INIT-01 prohibition, but it falls outside D-35's three
locked conditions, so whether to widen D-35 is the operator's call. If the operator treats the prohibition as
binding, this becomes a gap and needs a gap plan (12-24). The other open items are the two backstop truths, the
prohibition verdicts and the init.v1 in-place edit.

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | Regression. 12-23 touches the preview only by adding the D-35 refusal in `resolve_init`, which runs before any tree read. `init::workspace_on_a_remote_without_a_cached_head_refuses` passes its `ready_preview` controls. Full gate green. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified/invalid blocks writes | ✓ VERIFIED | Regression. 12-23 changes no classification code (`git diff 4de1bfb HEAD` touches none of propose.rs, presets.rs or the manifest modules). Full gate green. |
| 3 | Only explicit apply commits `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED (WR-17 to operator) | Binary: holder and temporary-path applies exit 0 `applied`, 4 keys, and the message ends `Wsx-Init-Run: <pid hex>-<nanos hex>` on both paths. The IN-22 copy is not named. WR-07 refuses with nothing written. WR-17 commits on a branch a dangling cached HEAD names as the default (human item 1). |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | Carried. 12-23 touches no preview-evidence path. `init_flows` tests are in the green full run. |

### Must-have count

There are 172 must-haves. 168 plan truths: 143 from 12-01..12-19, 7 from 12-20, 5 from 12-21, 4 from 12-22 and 9 from
12-23. Plus the 4 roadmap SCs. Superseded truths are counted once, in their current form:
- 12-20 truth 1 → 12-21 truth 1 → 12-22 truth 1 → 12-23 truth 1;
- 12-21 truths 3 and 7, and 12-22 truths 4, 6 and 7 → 12-23 truths 1, 3, 6 and 7, per 12-23 truth 9;
- 12-22 truth 5 → 12-23 truth 4, which restates it without the reflog clause.

#### 12-23 (full check: code read, named tests run alone, binary repro)

| # | Truth (abridged) | Status | Evidence |
|---|-------|--------|----------|
| 1 | D-34: every manifest commit ends with `Wsx-Init-Run: <id>` on both paths, with `<id>` built once in `commit_manifest`; `made_by_this_run(repo, git, run, commit)` reads the message through `Repo::commit_message` (history fence) and needs one exact line; a failed read is false; all three naming sites use it; no reflog variable, no reflog read; head_log gone | ✓ VERIFIED | Code: `apply.rs:66-90` has RUN_TRAILER, run_id, run_line and init_message. `commit_manifest:302` sets `let run = run_id();` first, and passes `&run` to apply_in_holder and `&init_message(&run)` to commit_in. apply_in_holder `:568-569` commits `init_message(run)`. `made_by_this_run:705-713` uses `split('\n').any(== line)` and `let Ok(..) else false`. `commit.rs:149-173` reads `cat-file commit` through `history_read`. Gates: GIT_REFLOG_ACTION 0 in src and tests; head_log, reflog_action, REFLOG_ACTION_VAR and HEAD_LOG_ARGS 0 in commit.rs; 0 reflog wording outside `mod tests` in apply.rs; `made_by_this_run(repo, git, run, ` 3. Binary ctl: the message ends `\n\nWsx-Init-Run: 2df3bc-18f34ba5cbc59596\n`, `%(trailers:key=Wsx-Init-Run)` finds it, and the HEAD reflog subject is git's own `commit: chore(wsx): ...`. Temp path: the line is present with another id. |
| 2 | IN-22 closed by the two required real-hook tests, RED at 4de1bfb | ✓ VERIFIED | `init::post_commit_cherry_pick_of_a_copy_names_no_commit` and `..._of_an_earlier_run_names_no_commit` each pass alone. RED: 1f48dbe (`194 0 apply.rs`, `165 0 init.rs`, adds lines only) precedes 6a59bd3, and 6a59bd3's body has `Fixes #112`. The orchestrator's TDD review gate passed. Independent binary repro of the previous report's IN-22 case: exit 1, holder_switched, refusal.commit null, committed true, commit null. O == C (`f4ebe9c1`), which appears in neither JSON nor stderr. HEAD is other2, so the hook ran. Failing control: the previous verifier's run of the same repro at bc4ccc9 named C. |
| 3 | No reflogs at all: init now names its own commit (D-32 switch → develop's tip; D-28 move → N) | ✓ VERIFIED | `init::apply::tests::holder_commit_without_a_reflog_names_this_runs_commit` passes alone. RED in 1f48dbe. The test it replaces is gone (grep 0). |
| 4 | CR-05, WR-10 and positive-naming tests unchanged and green | ✓ VERIFIED | All 18 listed tests pass alone in this run: branch_log_read, linked_holder, reset_then_switch, reset_onto, post_commit_reset, holder_without_a_head_reflog, the D-28 move, the D-32 window, detached, switch plus foreign move, hook-changed then switch, move plus rewriting hook, move then switch, the committing hook, the post-commit switch writing keys, the pre-commit symref switch, `post_commit_switch_still_applies`, `rewriting_hook_blocks_the_config_write` and the contract schema test. |
| 5 | D-35: `workspace_may_be_default` (invalid_config, exit 4) when the key is unset, `remote_default` is none and `refs/remotes/<base>/<branch>` exists; message names the branch, the remote, `git remote set-head <remote> --auto` and the key; preview and apply refuse with nothing written; protected_set unchanged; controls keep their results | ✓ VERIFIED (literal; WR-17 to operator) | Code: `model/mod.rs:1233-1248` checks cheapest first, after the membership check. `exit.rs:106-108` maps the variant. The `protected_set` awk diff against 4de1bfb exits 0. Tests: harness `workspace_on_a_remote_without_a_cached_head_refuses` and model `resolve_init_refuses_a_workspace_branch_that_may_be_the_remote_default` pass alone. RED in 3c86d24 (`133 0 init.rs`), and 5dba42e's body has `Fixes #113`. Binary matrix below: wr07 refuses; wr07 plus `set-head --auto` and cached_main give workspace_protected. WR-17 (dangling HEAD) applies on main, outside the three conditions. |
| 6 | 12-VALIDATION open-gap row covered under D-34: a line-dropping commit-msg or prepare-commit-msg hook names no commit and keeps the kind; control, subject edit, expired reflog and unreadable HEAD log name N | ✓ VERIFIED | `init::run_line_dropped_by_a_message_hook_names_no_commit` and `init::subject_edit_or_reflog_loss_still_names_init_commit` pass alone. They characterize behavior, so they are not RED; the SUMMARY records mutations m1 and m2. The backstops stay manual (human items 3 and 4). |
| 7 | docs/init.md matches the code: run line in the message block; line-based naming, fail-safes, D-34 consequences; three rows; WR-13 sentence kept; D-35 paragraph; exit-codes row | ✓ VERIFIED (IN-30 info) | The 4 negative gates give 0. The positive gates give block 1, `this run's Wsx-Init-Run line` 5, D-34 2, `with no reflogs at all` 2 and `copies or amends` 1. Preservation: `a commit of init's moved shape` 2, `prepare-commit-msg` 2, `set-head <remote> --auto` 1, D-35 1. The exit-codes row is at line 46. `contract::init_doc_names_every_refusal_kind`, `exit::tests::exit_codes_doc_lists_every_class_and_kind` and `every_model_error_has_its_class` pass. The prose at 225-250 matches made_by_this_run. Line 233's "sets no environment variable for git" is broader than true, since history_read sets `GIT_GRAFT_FILE` and `GIT_SHALLOW_FILE` (IN-30). |
| 8 | Ledger: IN-22 and WR-07 fixed; open 33, total 48 at 8da26aa; init.v1, SCHEMA_PINS, contract.rs and Cargo files unchanged from 4de1bfb | ✓ VERIFIED | 2 rows `fixed`, with sources 6a59bd3 and 5dba42e. At HEAD the review-gate run a241ae2 added WR-17, WR-18 and IN-28..IN-31: open 39 = 33+6, total 54 = 48+6. `git diff --name-only 4de1bfb HEAD -- docs/json tests/harness/contract.rs Cargo.toml Cargo.lock` is empty, and `contract::schema_files_match_their_pins` passes. |
| 9 | 12-23 supersedes the listed 12-22 checks; every other 12-22 truth, artifact and gate holds | ✓ VERIFIED | verify.artifacts on 12-22 gives 5/10, and the 5 failures are exactly the superseded patterns: the variable name, `current branch's reflog`, `fn reflog_action()`, `made_by_this_run(repo, git, holder, action` and `wsx init <id>: chore(wsx)...`. verify.key-links gives 1/4, and the 3 failures are links 1 and 3 plus link 2's pattern, all superseded. 12-21: 8/9 artifacts and 4/5 links, failing only on head_log, which 12-23 truth 1 removes. The 12-22 tests that remain pass (truth 4 row). |

#### 12-01..12-22 (regression)

| Plan | Truths | Status | Evidence |
|------|--------|--------|----------|
| 12-08 | Two racing applies (`backstop`) | ? insufficient_spec | Unchanged. Human item 3. |
| 12-15 | Any interleaving of switch and foreign commit ends in a refusal with no key (`backstop`) | ? insufficient_spec | Unchanged. Human item 4. |
| 12-01..12-22 | Remaining non-superseded truths | ✓ VERIFIED | verify.artifacts and verify.key-links pass for 12-01 and 12-03..12-19. The exceptions are 12-02 (below) and the superseded 12-20..12-22 patterns. Full gate at HEAD: 1962 passed, 27 skipped. |

12-02's artifact check misses `wsx init --workspace` in `src/cli/mod.rs`. The message is built in
`src/init/mod.rs:1086` `candidates_message` as `wsx init {WORKSPACE_FLAG} <branch>`, and `cli/mod.rs:837` calls it.
`init::two_candidates_need_workspace_flag` passes alone. The behavior holds, and only the literal is elsewhere.
This predates 12-23.

**Score:** 170/172 (4/4 SCs, 166/168 plan truths; 0 failed, 2 insufficient_spec; 0 present-but-behavior-unverified)

### Prohibitions (judgment tier, non-authoritative verdicts, each flagged unverified-prohibition, human review recommended)

| Prohibition | LLM verdict |
|-------------|-------------|
| 12-23 P1 (INIT-03 safety): name a holder-path commit only when its own message carries this run's exact `Wsx-Init-Run` line | Holds. There is one gate at all three sites, with an exact line match and a failed read giving false. The pre-run copy and the earlier-run copy are not named (tests and binary). Caveat IN-23: the id is pid plus wall-clock nanoseconds with a 0 fallback, and the id now persists in pushed history. |
| 12-23 P2 (INIT-01 safety): never commit on or write keys for a workspace branch init cannot rule out as the base remote's shared default branch | **Violated in the WR-17 case** (binary: commit on main and 4 keys while `refs/remotes/origin/HEAD -> refs/remotes/origin/main` dangles). It holds in D-35's case and in every cached-HEAD case. |
| 12-23 P3 (compatibility): init.v1 unchanged | Holds. The diff is empty and the pins test passes. |
| 12-21 and 12-22 P1 and P2 | Previously strained by IN-22. IN-22 no longer reproduces, so they hold. WR-15 is carried for P2. |
| 12-01..12-19 | Earlier verdicts carried. |

### Required Artifacts (12-23)

`verify.artifacts` gives 9/9 and `verify.key-links` 4/4, both exit 0.

| Artifact | Status | Details |
|----------|--------|---------|
| src/git/commit.rs `fn commit_message(` | ✓ VERIFIED | Reads through history_read. Its test, with a replace-ref control, passes. |
| src/init/apply.rs `made_by_this_run(repo, git, run, ` | ✓ VERIFIED | 3 sites. |
| src/init/apply.rs `fn holder_commit_without_a_reflog_names_this_runs_commit()` | ✓ VERIFIED | Passes. |
| tests/harness/init.rs `fn post_commit_cherry_pick_of_a_copy_names_no_commit()` | ✓ VERIFIED | Passes. `core.hooksPath=/nonexistent cherry-pick` appears 2 times. |
| src/model/mod.rs `WorkspaceMayBeDefault` | ✓ VERIFIED | Variant, Display, raise and test. |
| src/exit.rs `"workspace_may_be_default"` | ✓ VERIFIED | invalid_config. |
| docs/exit-codes.md row | ✓ VERIFIED | Line 46. |
| docs/init.md `operator decision D-34` | ✓ VERIFIED | 2. |
| 12-REVIEW-DISPOSITION.md `\| WR-07 \| warning \| fixed \|` | ✓ VERIFIED | Present. |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| apply.rs | commit.rs | `made_by_this_run` → `repo.commit_message(git, commit)` | ✓ WIRED (binary names nothing for O/C, names N in tests) |
| apply.rs | apply.rs | `run_id()` once in commit_manifest → `init_message(run)` on both paths | ✓ WIRED (binary: line on holder and temp paths) |
| model/mod.rs | exit.rs | `refuse_protected` in `resolve_init:1132` → `WorkspaceMayBeDefault` → exit 4 | ✓ WIRED (binary: preview and apply exit 4) |
| tests/harness/init.rs | apply.rs | built binary with real post-commit, commit-msg and prepare-commit-msg hooks | ✓ WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| init.v1 `refusal.commit` after the holder commit | init's commit | the commit object's message via `commit_message`, plus the shape gates | Yes. Null for the IN-22 copy, N in the tests' control cases | ✓ FLOWING |
| init.v1 `error.kind` `workspace_may_be_default` | refusal | `refuse_protected` reading config, `remote_default` and `exact_ref` | Yes. Binary wr07 case | ✓ FLOWING |
| manifest commit message | run id | `run_id()` (pid, SystemTime) | Yes. Distinct ids across runs (2df3bc-…, 2df6f2-…) | ✓ FLOWING |

### Behavioral Spot-Checks

The scratch repos live under `/tmp/p12v5/runs/`, with an isolated `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_NOSYSTEM=1` and
git 2.56.1. The binary is target/debug/wsx built from 5dba42e src (the last src change), copied to `/tmp/p12v5/bin`.
The fixture is a bare origin with HEAD → main, where main = develop + `notes/a` and workspace/dev = develop + `notes/b`,
cloned with `followRemoteHEAD never`.

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Holder apply carries the run line | `in22.sh ctl` | exit 0 applied, 4 keys, trailer `2df3bc-18f34ba5cbc59596`, HEAD reflog `commit: chore(wsx)...` | ✓ PASS |
| Temp-path apply carries the run line | `in22.sh temp` (detached holder) | exit 0 applied, trailer `2df6f2-18f34ba5eeeaf68f` | ✓ PASS |
| IN-22 repro (previous human item 1) | `in22.sh copy` | holder_switched, refusal.commit null, committed true; O == C and appears in neither output; 0 keys; ws tip T | ✓ PASS (control: bc4ccc9 named C) |
| WR-07 repro (previous human item 2) | `d35.sh wr07` | preview and apply exit 4 `workspace_may_be_default`; main unmoved; 0 keys | ✓ PASS |
| D-35 controls | `d35.sh cached_main`, `d35.sh wr07_fixed`, `d35.sh wr17_ctl` | each workspace_protected exit 4, nothing written | ✓ PASS |
| WR-17 | `d35.sh wr17` | preview `ready` 0; apply `applied` 0; commit on main; 4 keys; sourceBranch=main | ⚠️ WARN (operator) |
| 36 named tests (10 added by 12-23, 26 regression) | `scripts/check.sh test -E 'test(=…)'`, one per command, nextest 0.9.148 | each exit 0, `1 test run: 1 passed`; a misspelled name exits 4 (`no tests to run`) | ✓ PASS |
| Full gate | `scripts/check.sh all` at a241ae2, once | exit 0, `check.sh: all OK`, `1962 tests run: 1962 passed, 27 skipped` | ✓ PASS |

### Probe Execution

Step 7c: no `scripts/*/tests/probe-*.sh` exists, and 12-23 declares no probe.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13, 12-23 | ✓ SATISFIED (WR-17 to operator) | SC1. 12-23's D-35 refusal holds. Its INIT-01 prohibition is violated in the WR-17 case. |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2. |
| INIT-03 | 12-04, 12-06..12-08, 12-10, 12-12..12-17, 12-20..12-23 | ✓ SATISFIED (backstops to operator) | SC3 and all 12-23 truths. |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4. |

All four IDs are claimed by plans, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned. Its
traceability table still says "Gaps Found"; the orchestrator updates it.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/model/mod.rs | 1233-1248 | D-35 relies on `remote_default` being None, which also holds for a dangling HEAD; the dangling target is the workspace ref, so the exists check is false by construction | ⚠️ Warning | WR-17, reproduced through the binary. Human item 1 |
| src/model/mod.rs, docs/init.md | 528-538; 69-76 | advice "or set wsx.protectedBranches" without content; any value clears D-35 | ⚠️ Warning | WR-18. Human item 2 |
| src/model/mod.rs | 528-532 | message says `refs/remotes/<remote>/HEAD is not set` when it dangles | ℹ️ Info | IN-28 |
| src/model/mod.rs | 1227-1235 | `remote_default` read twice (protected_set, then D-35) | ℹ️ Info | IN-29, a narrow race with a concurrent fetch |
| docs/init.md | 233 | "sets no environment variable for git" is broader than true | ℹ️ Info | IN-30; confirmed `GIT_GRAFT_FILE` and `GIT_SHALLOW_FILE` in src/git/range.rs and spawn.rs |
| src/git/commit.rs | 141-181 | doc credits grafts and shallow with a substitution they cannot make; `GitBadOutput` branch untested | ℹ️ Info | IN-31 |
| src/init/apply.rs | 72-77 | run id = pid + nanos, 0 fallback; now persisted in pushed history | ℹ️ Info | IN-23 (T-12-79 accepted) |
| ledger | - | IN-21, IN-24, IN-26 and IN-27 still `open`, though 12-23 removed the code or tests behind them | ℹ️ Info | Ledger hygiene for the next review |

No TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` appears in any of the 8 files 12-23 modified. No
`set_var` or `remove_var` call appears in src (doc-comment mentions only).

### Advisory (New Scope, Unevidenced)

None. WR-17 is evidenced through the binary with failing controls (cached HEAD resolving; no HEAD with origin/main
present). It is in a file 12-23 modified. It is recorded as an operator decision, not a blocker, because it fails no
must-have truth as worded and closing it means changing the locked D-35's conditions. WR-18 and IN-28..IN-31 were read
from the source. IN-30 was confirmed by grep.

### Human Verification Required

1. **WR-17 (new): D-35 and a dangling cached HEAD.** With `refs/remotes/origin/HEAD -> refs/remotes/origin/main` and
   no `origin/main`, `wsx init --workspace main --apply` commits on main and writes all four keys. Decide: widen
   D-35 (refuse when the HEAD symref names the workspace branch, even if the target is missing) or accept.
2. **WR-18: the D-35 advice wording.** "Or set wsx.protectedBranches" accepts any value, including one that leaves
   main unprotected. Decide whether the message should say the key must list the default branch.
3. **12-08 race (backstop).** Two concurrent `--apply` runs give at most one accepted commit and one key write.
4. **12-15 interleavings (backstop).** Every switch and foreign-commit interleaving ends in a refusal with no key.
5. **Judgment prohibitions.** Confirm or reject the carried verdicts and the 12-23 verdicts above. P2 is
   violated in the WR-17 case.
6. **Fifth in-place init.v1 edit.** This falls under the pending 12-13 phase-close confirmation, and 12-23 adds no edit.

Closed since the previous report: IN-22 (by D-34) and WR-07 (by D-35). Both were re-run through the binary and both
hold. 12-UAT.md shows all six earlier items `[pending]`, with no recorded results; its items 1 and 2 are now
resolved by D-34 and D-35.

### Gaps Summary

There are no gaps against the must-haves as worded. D-34 removes IN-22's root cause: provenance now lives in the
commit's own bytes, not in a reflog the hook can write. The binary confirms it, even when the hook's cherry-pick
reproduces the pre-run copy's object id. D-35 closes WR-07 in exactly the case the operator defined. The open
question sits at D-35's edge (WR-17). A cached default-branch pointer that dangles at the workspace branch is the
one positive signal init has, and D-35 ignores it. The fix is a one-condition extension of `refuse_protected` that
leaves `protected_set` unchanged, but it changes a locked decision, so it is the operator's call.

---

_Verified: 2026-12-21T15:10:00Z_
_Verifier: Claude (gsd-verifier)_
