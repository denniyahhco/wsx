---
phase: 12-workspace-initialization
verified: 2026-12-20T06:29:07Z
status: gaps_found
score: 145/148 must-haves verified (4/4 roadmap success criteria, 141/144 plan and derived truths; 2 backstop truths insufficient_spec, 1 failed)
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
  - .planning/phases/12-workspace-initialization/12-INIT04-EVIDENCE.md
  - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md
  - .planning/phases/12-workspace-initialization/12-REVIEW.md
  - .planning/phases/12-workspace-initialization/evidence/gap-closure/gsd-core/verdict.txt
  - .planning/phases/12-workspace-initialization/evidence/gap-closure/gsd-pi-declared/verdict.txt
  - .planning/phases/12-workspace-initialization/evidence/gap-closure/gsd-pi/verdict.txt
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
  - src/git/mod.rs
  - src/git/reads.rs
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
covered_digest: "v4:sha256:8da896be41823ef7d96a77bdc7cf152991976ab5069de15515c81ce65efd710d"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 83/88
  gaps_closed:
    - "12-02: an unmerged integration makes the preview not_ready with next `git merge <base-remote>/<integration>`, and apply refuses integration_not_merged (CR-01, D-24)"
    - "12-07: a fixer hook that edits .wsx.conf and fails gives commit_failed with the hook's stderr and leaves no trace; a rerun applies (CR-02, D-26)"
    - "12-01: a keys_missing preview names the apply command as next (WR-01, D-17)"
    - "Roadmap SC3 / 12-06 prohibition, as the gap specified it: a workspace branch in model::protected_set is refused workspace_protected before any write, in preview and apply (CR-03)"
  gaps_remaining: []
  regressions: []
gaps:
  - truth: "Derived from 12-15 truth 2, the docs/init.md holder_switched row and the init.v1 refusal.commit field: a refusal that names a commit as init's names init's own commit, and never advises reverting or resetting a commit init did not make"
    status: failed
    reason: "CR-04 reproduced at HEAD. After commit_only succeeds, apply_in_holder reads the holder's HEAD and, when it no longer names the workspace branch, refuses HolderSwitched with commit = worktree_head(holder), without first checking whether the workspace ref moved to a verified init commit. A switch after git committed on the workspace branch (a post-commit hook, or another actor right after the commit) therefore names the switched-to branch's existing tip as init's commit. Repro: post-commit hook `git switch -q develop`; `wsx init --base-ref develop --only notes --apply --json` exited 1 with refusal.kind holder_switched and refusal.commit 82f8535 (develop's pre-existing upstream commit 'upstream change'); message 'init's commit 82f8535... is on refs/heads/develop'; the human advice (report.rs:377) is 'inspect <commit> on <branch> and remove it (git revert, or git reset while it is unpublished)'. init's real commit 9ace881 'chore(wsx): add workspace manifest' was on workspace/dev; no key written. Following the advice reverts or resets an integration-branch commit, and devflow reads the same wrong id from the JSON. src/init/apply.rs was modified after the previous verification (12-14, 12-15), and the repro is deterministic, so this finding blocks."
    artifacts:
      - path: "src/init/apply.rs"
        issue: "lines 552-566: post-commit HEAD read decides holder_switched and names worktree_head before checking ref_target(workspace_ref) against tip and verify_commit"
      - path: "src/init/report.rs"
        issue: "line 377: advice to revert/reset the named commit on the named branch is given for a commit that may not be init's"
    missing:
      - "After Ok(()) from commit_only, read the workspace ref first: if it moved off the tip, judge that commit with verify_commit (Verified writes the keys or, at minimum, the refusal names the workspace tip's new commit); only when the ref is still at the tip read the holder's HEAD and name its commit, and only after checking it is init's (single parent at tip, adds exactly the proposal)"
      - "Harness or unit test injecting Stage::AfterHolderCommit with `git switch -q develop` and no earlier switch, asserting the refusal never names develop's tip (failing control for current code)"
deferred: []
human_verification:
  - test: "Decide whether WR-07 must close in phase 12: in a clone with no refs/remotes/<base>/HEAD (after `git remote set-head origin -d`, with remote.<name>.followRemoteHEAD=never, or a remote added and fetched by git older than 2.48) and no wsx.protectedBranches, run `wsx init --workspace main --base-ref develop --apply`"
    expected: "Operator decision. Current behavior (reproduced by this verifier): exit 0, 'chore(wsx): add workspace manifest' committed on main, wsx.sourceBranch=main written. With origin/HEAD present the same command refuses workspace_protected, exit 4. Either accept it as GUARD-05's documented 'no branch is guessed' rule, or require init to fail closed when the base remote's default is unknown."
    why_human: "12-12's truths define the refusal as exactly the guard's protected_set, which this behavior matches; whether PROJECT's 'Never write shared branches' requires more for init when the default branch is unknown is a scope and policy decision only the operator can make."
  - test: "12-08 backstop truth: run two `wsx init --apply` processes concurrently against one repository, on both the holder and the temporary-worktree path"
    expected: "At most one manifest commit that init accepts and at most one key write; the loser refuses"
    why_human: "verification: backstop. Only per-window injection tests exist (moved_workspace_refuses_publish, verify_commit_tells_a_race_from_a_rewrite); no concurrent-run test"
  - test: "12-15 backstop truth: interleave a holder branch switch with another writer's commit inside the holder window"
    expected: "Every interleaving ends in a refusal with no wsx key written (holder_switched, workspace_moved or hook_changed_commit)"
    why_human: "verification: backstop. Unit tests cover single injected windows only; CR-04 shows one interleaving where the refusal is reached but names the wrong commit"
  - test: "Confirm or reject the LLM verdicts on the judgment-tier prohibitions (all status: unresolved), listed in the Prohibitions table"
    expected: "Operator confirms each verdict; the 12-06/12-12 shared-branch prohibitions are flagged by WR-07"
    why_human: "judgment-tier prohibitions; the verifier's verdicts are non-authoritative"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-20T06:29:07Z
**Status:** gaps_found
**Re-verification:** Yes, after gap closure (plans 12-12 to 12-19)

## Verdict

The gap round closed what it targeted. All four previous gaps (CR-01, CR-02, CR-03 as specified, WR-01) were re-run as
full three-level checks with their failing controls against `target/debug/wsx` built from HEAD, and each now passes. D-29,
D-30 and D-31 behave as their plans state. The full gate is green (`scripts/check.sh all` exit 0, 1934 passed, 27 skipped,
re-run by this verifier). The INIT-04 gap-closure snapshots compare identical, and no source or test file changed after
the evidence binary was built (`git diff 5eba997..HEAD -- src tests docs scripts` is empty).

One new blocker remains, **CR-04**. A holder-path apply whose worktree switches branch after the commit landed on
the workspace branch gives a `holder_switched` refusal. The refusal names the other branch's existing commit as "init's
commit" and tells the user to revert or reset it. In the repro that commit was the integration branch's upstream commit.
The fault is in the code (`src/init/apply.rs:552-566`), the repro is deterministic, and the file changed after the
previous verification, so the re-verification evidence gate keeps it blocking. No later phase covers it.

**WR-07** needs an operator decision rather than counting as a gap. When the base remote has no cached HEAD,
`--workspace main --apply` commits on `main`. That matches 12-12's declared contract ("exactly the guard's
`protected_set`") and GUARD-05's "no branch is guessed" rule, but it sits against PROJECT's "Never write shared branches".

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | Scratch repro printed every difference with its classification, the four keys with sources, the compared ref and commit, the proposal and `next`. INIT-04 gap-closure snapshots are `cmp`-identical for all three real workspaces (re-run here). `integration_merged` is now a real ancestry read (`src/init/mod.rs:795-796`, `?`). |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified/invalid blocks writes | ✓ VERIFIED | `--preset agents` proposed `only .claude`, `only .codex`, `only AGENTS.md`. `.claude-notes/x` stayed unclassified (whole-component match). The `invalid_declaration` refusal blocked apply (`only a.txt` hides a shared path). Property test and `difference_compares_entry_sets` are green in the full run. |
| 3 | Only explicit apply commits `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED (WR-07 to operator) | CR-03 control: `--workspace main --apply` with origin/HEAD present exits 4 `workspace_protected`, main unmoved. CR-02: the fixer hook gives `commit_failed` carrying `fixer-failed`, no `.wsx.conf` in index or on disk, the user's staged `s.txt` still staged, no key; with the hook fixed the rerun gives `applied`. A merged apply gives `applied`, `wsx check` exits 0, and the rerun gives `already_initialized`. D-31 flagless apply refuses `existing_manifest_unconfirmed` with no key, and `--accept-existing-manifest` gives `keys_completed`. WR-07 is a human decision (see below). |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | `evidence/gap-closure/{gsd-core,gsd-pi,gsd-pi-declared}`: `cmp before.snapshot after.snapshot` identical (re-run here); verdict files say identical. Recorded outcomes match 12-19's truth 2 (gsd-core `not_ready`, `integration_merged` false, next `git merge upstream/next`). The `init_flows` end-to-end tests are green in the full run. |

### Previous gaps, re-verified in full

| Previous gap | Now | Evidence (this verifier's run) |
|---|---|---|
| CR-03 / SC3 shared branch | ✓ closed as specified | `--workspace main --apply` → exit 4, message names main and `wsx.protectedBranches`. The check runs in `resolve_init` (`src/model/mod.rs:1115`, `refuse_protected` calls `protected_set`). Residual WR-07 goes to the operator. |
| CR-01 / 12-02 D-24 | ✓ closed | Unmerged, all declared: `not_ready`, `integration_merged` false, next `git merge origin/develop`, exit 1. Apply → `integration_not_merged`, exit 1, no commit, no key. After the merge: `applied`, `wsx check` 0. |
| CR-02 / 12-07 D-26 | ✓ closed | Shown under SC3. Undo is `undo()` with the blob check and a forced unstage (`UNSTAGE_FORCE_ARGS`), and it returns `Option<Leftover>`, never `?`. |
| WR-01 / 12-01 D-17 | ✓ closed | A `keys_missing` preview gives next `wsx init --apply --base-ref develop --only notes/`. Flagless, it gives next `... --accept-existing-manifest`. |

### Plan Truths

144 truths: 84 from 12-01..12-11, 59 from 12-12..12-19, plus 1 derived from 12-15 and the published refusal contract.
Artifact checks (`verify.artifacts`): every plan passes except 12-02's known location deviation. The workspace-candidates
message lives in `init::candidates_message`, not `src/cli/mod.rs`. It was re-confirmed in the previous run and is unchanged.
Key links (`verify.key-links`) pass for all 19 plans.

| Plan | Truth | Status | Evidence |
|------|-------|--------|----------|
| derived (12-15 t2, docs/init.md `holder_switched`, init.v1 `refusal.commit`) | A refusal that names init's commit names init's commit, never another branch's | ✗ FAILED | CR-04 repro, see gaps |
| 12-08 | Two racing applies: at most one accepted commit and key write (`backstop`) | ? insufficient_spec | Injection tests only. Not scored as verified. |
| 12-15 | Any interleaving of switch and foreign commit ends in a refusal, no key (`backstop`) | ? insufficient_spec | Unit tests per window. CR-04 reaches a refusal, but with the wrong commit. Not scored. |
| 12-12 | t1, t3-t8 (default-HEAD refusal, exact membership, empty list, ordering, raised in resolve_init, `shown`, doc row) | ✓ VERIFIED | Repro of t1. `protected_workspace_branch_refuses` and `exit::tests::*` green. |
| 12-12 | t2 (`wsx.protectedBranches` replaces defaults) | ✓ VERIFIED | `refuse_protected` passes the config with the flags to `protected_set`. Test green. |
| 12-13 | t1-t8 | ✓ VERIFIED | Repro of t1-t3 and t7. The ancestry read with `?` is at `mod.rs:795`. `declared_unmerged_integration_is_not_ready` and the contract cases are green. |
| 12-14 | t1-t7 | ✓ VERIFIED | Repro of t1-t3. `fixing_hook_that_rejects_leaves_no_trace` is green. `staged_blob` and `force_unstage_path` are in `src/git/commit.rs`. |
| 12-15 | t1-t4, t6 | ✓ VERIFIED | Unit tests `holder_switch_*` are green. The enum and docs rows are present. |
| 12-16 | t1-t10 | ✓ VERIFIED | Repro: `--modified notes` against `only notes` gives `not_ready` with `manifest_difference` `tip_only`/`proposal_only`, and apply gives `manifest_differs`. `--only notes/` equals (`keys_missing`). `differing_declarations_on_a_manifest_tip_refuse` is green. |
| 12-17 | t1-t10 | ✓ VERIFIED | Repro: flagless preview `keys_missing`, `unconfirmed_manifest.commit` = adding commit, next names `--accept-existing-manifest`. The flagless apply refuses, `--accept-existing-manifest --only` exits 2, and accept gives `keys_completed` then `already_initialized`. `flagless_rerun_needs_explicit_acceptance` is green. |
| 12-18 | t1-t6 | ✓ VERIFIED | Repro of t1 and t4. `AGENTS` is 14 names in byte order. `agents_preset_allowance_is_narrow` is green. IF-02 is reworded in REQUIREMENTS.md. |
| 12-19 | t1-t4 | ✓ VERIFIED | Snapshots identical (re-compared). The ledger shows CR-01/02/03, WR-01 and WR-05 fixed and WR-02/03/04/06 open. The gate is green here too. |
| 12-01..12-11 | remaining 82 (all but the two counted above) | ✓ VERIFIED | Regression check: full gate green, with the same named tests as the previous run. Previously failed items were re-run in full above. |

**Score:** 145/148 (4/4 roadmap SCs, 141/144 plan and derived truths; 1 failed, 2 insufficient_spec; 0 present-but-behavior-unverified)

### Prohibitions (all `verification: judgment`, all `status: unresolved`)

These verdicts are the LLM's own and are not authoritative. Each one is flagged **unverified-prohibition, human review recommended**.

| Plan | Prohibition | LLM verdict |
|------|-------------|-------------|
| 12-06 | Apply moves only the workspace ref and **never writes a shared branch** | Holds for every branch wsx identifies as protected. **Flagged by WR-07**: with no cached base-remote HEAD, `main` is not identified and init commits there. |
| 12-12 | Never commits on a branch the guard protects (except the D-32 window); never prompts | Holds as worded (the protected set is the guard's). The same WR-07 caveat applies. |
| 12-13 | Never presents an unmerged workspace as ready; never commits upstream's changes as personal | Holds (CR-01 repro passes) |
| 12-14 | Undo never removes what is not init's | Holds (blob check, identity check; user's staged `s.txt` kept) |
| 12-15 | Never commits on another branch without refusing and naming that branch and commit | Holds for commits on another branch. CR-04 is the converse: init's commit is on the workspace branch, and init names a commit it did not make. |
| 12-16 | Never treats a disagreeing tip manifest as own; never rewrites it | Holds (`manifest_differs`, no write) |
| 12-17 | Never adopts an unwritten manifest without matching declarations or the flag; never prompts | Holds (repro) |
| 12-18 | Never reads agent-dir contents; no second IF-02 allowance | Holds (`agents_preset_allowance_is_narrow`). Info: IN-10, `AGENTS` is `pub(crate)`. |
| 12-19 | Evidence runs never write the operator's repos | Holds (snapshots identical; reflogs not snapshotted, IN-07) |
| 12-01..12-11 | Earlier prohibitions | Unchanged from the previous report; no regression seen |

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| src/model/mod.rs (`WorkspaceProtected`, `refuse_protected`) | ✓ VERIFIED | Wired from `resolve_init` (line 1115) |
| src/init/{mod,apply,report,propose,presets}.rs | ✓ VERIFIED (apply.rs defect, CR-04) | Wired from `src/cli/mod.rs` |
| src/git/commit.rs (`staged_blob`, `UNSTAGE_FORCE_ARGS`), src/git/reads.rs (`path_added_by`) | ✓ VERIFIED | Used by init |
| docs/json/init.v1.schema.json, docs/init.md, docs/exit-codes.md | ✓ VERIFIED | Contract tests green. Info IN-08: exit tables omit new `not_ready` causes. |
| tests/harness/init.rs, tests/if02_scan.rs, tests/harness/contract.rs | ✓ VERIFIED | Named tests present and green |
| 12-INIT04-EVIDENCE.md, evidence/gap-closure/* | ✓ VERIFIED | Identical snapshots |

### Key Link Verification

All declared links pass `gsd-tools query verify.key-links` (exit 0 for 19/19 plans). Notably: `resolve_init` → `protected_set(repo, git` (shared with the guard), `is_ancestor(` read in the preview, `force_unstage_path` only on a blob match, `head_branch(git, holder` before and after `commit_only`, `difference(`, `path_added_by`.

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| init.v1 `integration_merged` | ancestry | `repo.is_ancestor(...)?` once, both branches | Yes | ✓ FLOWING (was STATIC) |
| init.v1 `manifest_difference` | entry-set comparison | `propose::difference` | Yes | ✓ FLOWING |
| init.v1 `unconfirmed_manifest.commit` | adding commit | `Repo::path_added_by` | Yes (matched init's commit 446b28e in repro) | ✓ FLOWING |
| init.v1 `refusal.commit` for `holder_switched` (post-commit) | "init's commit" | `worktree_head(holder)` after a switch | No: the switched-to branch's tip | ✗ WRONG SOURCE (CR-04) |

### Behavioral Spot-Checks

Disposable repos under `/tmp/p12v1` with an isolated `GIT_CONFIG_GLOBAL`, using `target/debug/wsx` built from HEAD (`cargo build` reported no rebuild needed).

| Behavior | Result | Status |
|----------|--------|--------|
| CR-03: `--workspace main --apply`, origin/HEAD → main | exit 4 `workspace_protected`, main unmoved | ✓ PASS |
| WR-07: same, after `git remote set-head origin -d` | exit 0, manifest committed on main, `wsx.sourceBranch=main` | ? operator decision |
| CR-01: unmerged, all declared | `not_ready`, `integration_merged` false, next merge; apply `integration_not_merged`, no key | ✓ PASS |
| CR-01 control: after merge | `applied`, `wsx check` 0, rerun `already_initialized` | ✓ PASS |
| CR-02: fixer hook edits and fails | `commit_failed` with `fixer-failed`; index has only user's `A s.txt`; no file; no key | ✓ PASS |
| CR-02 control: hook fixed, rerun | `applied` | ✓ PASS |
| CR-04: post-commit hook `git switch -q develop` | exit 1 `holder_switched`, `refusal.commit` = develop's upstream commit 82f8535; init's 9ace881 is on workspace/dev | ✗ FAIL |
| CR-04 recovery: switch back, rerun same flags | keys written, exit 0 | ✓ PASS (recovery works when the advice is ignored) |
| D-29: `--modified notes` vs tip `only notes` | `not_ready`/`manifest_differs`, exit 1 | ✓ PASS |
| D-31: flagless apply / with flag / flag+decl | refuses `existing_manifest_unconfirmed` / `keys_completed` / exit 2 | ✓ PASS |
| D-30: `--preset agents` | `only .claude`, `only .codex`, `only AGENTS.md`; `.claude-notes` unclassified | ✓ PASS |
| Full gate `scripts/check.sh all` (tools PATH first) | exit 0, 1934 passed, 27 skipped | ✓ PASS |

### Probe Execution

Step 7c: the phase declares no `scripts/*/tests/probe-*.sh`. The INIT-04 evidence script reads the operator's real repositories and was not re-run. Its recorded gap-closure snapshots were re-compared with `cmp` instead (3/3 identical), and the evidence binary's source is unchanged since 5eba997.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13 | ✓ SATISFIED | SC1; CR-01 and WR-01 closed. Warning WR-08 (the merge command's short name can be ambiguous). |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2; D-29 and D-30 verified |
| INIT-03 | 12-04, 12-06..12-08, 12-10, 12-12..12-17 | ✗ BLOCKED | CR-04 gap; WR-07 decision pending. The literal requirement text holds. |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4; gap-closure re-run identical |

All four IDs are claimed by plans, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned. The traceability table shows INIT-01..04 as "Gaps Found".

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/init/apply.rs | 552-566 | post-commit verdict decided from HEAD alone; names an unverified commit | 🛑 Blocker | CR-04 |
| src/init/apply.rs | 496, 501, 550, 555-556 | `?` exits after staging skip the undo (WR-09) | ⚠️ Warning | timeout or read error leaves `.wsx.conf` staged; the rerun refuses `worktree_manifest_exists` |
| src/model/mod.rs | 1193-1210, 1262-1277 | protected set shrinks silently without cached HEAD (WR-07) | ⚠️ Warning (operator decision) | init can commit on main |
| src/init/mod.rs | 1147-1160 | merge command by short name (WR-08) | ⚠️ Warning | ambiguous with a local branch or tag of that name |
| src/init/report.rs, mod.rs | 182-189 etc. | raw control bytes to stderr (WR-03) | ⚠️ Warning | terminal injection |
| src/cli/mod.rs | 795 | unbounded `--manifest` read (WR-04) | ⚠️ Warning | FIFO blocks, OOM |
| docs/exit-codes.md, docs/init.md | 20; 331-332 | exit tables omit new causes (IN-08) | ℹ️ Info | devflow docs drift |

There are no TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` markers in `src/init`, `src/git/{commit,reads}.rs`, `src/model/mod.rs`, `tests/harness/init.rs`, `tests/if02_scan.rs` or `docs/init.md`.

### Advisory (New Scope, Unevidenced)

None. The new findings from the re-review (CR-04, WR-07, WR-08, WR-09) are in files modified after the previous verification. CR-04 and WR-07 were reproduced here. WR-08 and WR-09 stay warnings.

### Human Verification Required

1. **WR-07 policy decision.** In a clone with no `refs/remotes/<base>/HEAD` and no `wsx.protectedBranches`, run `wsx init --workspace main --base-ref develop --apply`. This verifier observed exit 0 and a manifest commit on `main`. Decide whether to accept this as GUARD-05's "no branch is guessed" rule or to require init to fail closed. The 12-12 truths are met as written, so this is an operator decision.
2. **12-08 race (backstop).** Run two concurrent `--apply` processes on the holder and temporary paths. Expected: at most one accepted commit and one key write.
3. **12-15 interleavings (backstop).** Interleave a switch with a foreign commit inside the holder window. Expected: always a refusal with no key. Fix CR-04 first, since it is one such interleaving.
4. **Judgment prohibitions.** Confirm or reject the verdicts in the Prohibitions table.

Already open for the operator and not decided here: D-32 confirmation, the [auto] ordering of `next` against the acceptance command, and the in-place edit of the unshipped init.v1 schema.

### Gaps Summary

There is one blocking gap, in a single function. In `apply_in_holder`, the success path reads the holder's HEAD before it
checks where init's commit went. Reordering fixes it: read `refs/heads/<workspace>` first and judge any new commit with
`verify_commit`, and fall back to the holder's HEAD only while the workspace ref is still at the tip. The reviewer's
sketch in 12-REVIEW.md CR-04 does this, and a `Stage::AfterHolderCommit` test with `git switch -q develop` is the
failing control. WR-09 sits in the same function and can be fixed in the same plan. WR-07 needs the operator's decision
before any plan.

---

_Verified: 2026-12-20T06:29:07Z_
_Verifier: Claude (gsd-verifier)_
