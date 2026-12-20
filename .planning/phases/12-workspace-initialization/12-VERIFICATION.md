---
phase: 12-workspace-initialization
verified: 2026-12-20T15:08:40Z
status: gaps_found
score: 152/155 must-haves verified (4/4 roadmap success criteria, 148/151 plan truths; 1 failed, 2 backstop truths insufficient_spec)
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
covered_digest: "v4:sha256:d5fa1c638f3ec8050f67d5a1f252b25c4e4f1a386059b192869926db0309dd5a"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 145/148
  gaps_closed:
    - "CR-04 as reported: a post-commit `git switch -q develop` no longer names develop's tip; apply ends `applied` with init's commit on workspace/dev and the keys written (12-20 truth 3, reproduced here)"
  gaps_remaining:
    - "12-20 truth 1 (the previous derived CR-04 truth, restated): a refusal names a commit as init's only when it is init's own. WR-10 still falsifies it"
  regressions: []
gaps:
  - truth: "12-20 truth 1 (the derived CR-04 truth from the previous report): a refusal that names a commit as init's names init's own commit, and never advises reverting or resetting a commit init did not make"
    status: failed
    reason: "WR-10, reproduced at HEAD with a failing control. is_init_commit decides by content shape only: one parent plus an added regular .wsx.conf whose bytes equal the proposal. A commit on another branch that adds a byte-identical .wsx.conf passes. Repro (scratch repo, target/debug/wsx built from HEAD): workspace/other's tip d8275bc adds `only notes\\n` on its own parent. A post-commit hook runs `git reset -q --hard HEAD~1 && git switch -q workspace/other`. `wsx init --base-ref develop --only notes --workspace workspace/dev --apply --json` exits 1 with holder_switched and refusal.commit d8275bc. The message reads \"init's commit d8275bc... is on refs/heads/workspace/other\". The advice reads \"inspect d8275bc... on refs/heads/workspace/other and remove it (git revert, or git reset while it is unpublished)\". The holder reflog shows init's real commit as ad2e9bc. d8275bc appears only as the checkout target. Control: with the same hook and a workspace/other tip that adds no .wsx.conf, the refusal names no commit and gives the git reflog advice. So the identical manifest alone causes the misattribution. The truth's second sentence names is_init_commit as the mechanism that makes the first sentence hold. It does not narrow the first sentence. The plan's only accepted identity residual, T-12-58, covers a second concurrent `wsx init` committing on the workspace ref, not the holder's HEAD on an unrelated branch. src/init/apply.rs changed after the previous verification and the repro is deterministic, so the re-verification evidence gate keeps this blocking."
    artifacts:
      - path: "src/init/apply.rs"
        issue: "lines 618-622 and 638-650: settle_holder_commit names worktree_head when is_init_commit holds, and is_init_commit checks only shape (verify_commit Verified|Moved), not that this run made the commit"
      - path: "src/init/report.rs"
        issue: "HolderSwitched advice arm with a commit: tells the user to revert or reset the named commit on the named branch, which here is another branch's own manifest commit"
    missing:
      - "Evidence that this run made the holder commit, not only its shape. Example from WR-10: record the holder's HEAD reflog position before commit_only. Afterwards, accept a holder commit only when it appears as a newer HEAD reflog entry `commit: chore(wsx): add workspace manifest`. Fall back to no commit when no reflog exists"
      - "Failing control unit test: at Stage::AfterHolderCommit, run `git reset -q --hard HEAD~1` and then `git switch -q other`, where other's tip adds an identical .wsx.conf on another parent. Assert holder_switched with commit() None and no human line naming other's tip. It must fail at HEAD"
      - "OR an operator override accepting WR-10 as a documented residual like T-12-58 (see the override suggestion in the report body)"
deferred: []
human_verification:
  - test: "Decide whether WR-07 must close in phase 12. Use a clone with no refs/remotes/<base>/HEAD and no wsx.protectedBranches, then run `wsx init --workspace main --base-ref develop --apply`"
    expected: "Operator decision. The previous verifier observed exit 0, a manifest commit on main and wsx.sourceBranch=main. With origin/HEAD present, the same command refuses workspace_protected with exit 4. 12-20 does not touch this path, and the ledger still lists WR-07 as open"
    why_human: "Scope and policy: 12-12's truths are met as worded. Whether PROJECT's 'Never write shared branches' requires init to fail closed is the operator's call"
  - test: "12-08 backstop truth: run two `wsx init --apply` processes concurrently against one repository, on both the holder path and the temporary-worktree path"
    expected: "At most one manifest commit that init accepts, and at most one key write. The loser refuses"
    why_human: "verification: backstop. Only per-window injection tests exist"
  - test: "12-15 backstop truth: interleave a holder branch switch with another writer's commit inside the holder window"
    expected: "Every interleaving ends in a refusal with no wsx key written. Since 12-20, the post-commit switch with a verified ref is applied by design"
    why_human: "verification: backstop. The 12-20 unit tests add more single interleavings, but there is still no exhaustive or concurrent test. WR-10 is one interleaving where the refusal names a foreign commit"
  - test: "Confirm or reject the LLM verdicts on the judgment-tier prohibitions from 12-01..12-19, all status: unresolved. 12-20 declares none"
    expected: "Operator confirms each verdict. The 12-15 'never commits on another branch without naming that branch and commit' verdict is now additionally flagged by WR-10"
    why_human: "Judgment-tier prohibitions. The verifier's verdicts are not authoritative"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-20T15:08:40Z
**Status:** gaps_found
**Re-verification:** Yes, after gap plan 12-20 (CR-04)

## Verdict

12-20 closes CR-04 as reported, and nothing regressed. I reproduced the original case with a post-commit
`git switch -q develop`. It now ends `applied`, exit 0. `commit` is workspace/dev's new tip 91e7adb, develop is unchanged,
`wsx.sourceBranch` is written, and the worktree stays on develop. The full gate is green:
`scripts/check.sh all` exited 0, with 1941 run, 1941 passed and 27 skipped. All 15 named 12-20 and 12-15 tests pass, each
run on its own. The CR-02 and `hook_changed_commit` spot checks behave as before.

The failed truth is still failed, through a different case. 12-20 truth 1 repeats the previous gap's truth word for
word: a refusal names a commit as init's only when it is init's own, and never advises reverting or resetting a commit
init did not make. WR-10 falsifies it at HEAD. I reproduced it, and the failing control shows that the identical
manifest is the cause. Status stays `gaps_found`, with one gap. The fix, or an override, is the operator's choice (below).

## WR-10: inside the must-have scope

The orchestrator asked whether WR-10 fails a must-have. It fails 12-20 truth 1.

1. **The truth's first sentence is the contract.** "A refusal that names a commit as init's names init's own commit,
   and never advises reverting or resetting a commit init did not make." The second sentence ("this holds for every
   kind…: `holder_switched` names only a commit `is_init_commit` accepts") states the mechanism the planner expected
   to make the first sentence true. It does not narrow it. If the mechanism lets a foreign commit through, the
   contract is broken.
2. **The plan accepted exactly one identity residual, and WR-10 is not it.** T-12-58 accepts a content-identity
   assumption for a second concurrent `wsx init` that commits a `.wsx.conf` on the workspace ref within milliseconds.
   WR-10 is the holder's HEAD on an unrelated branch, the exact place 12-20 set out to stop naming foreign commits.
3. **The harm is CR-04's harm.** A user who follows the advice reverts or resets another branch's commit, possibly on
   a shared branch. `refusal.commit` gives devflow the same wrong id.
4. **The evidence is deterministic, with a control.**
   - Repro: `/tmp/p12v2s/wr10` (disposable, removed after the run). Exit 1, `holder_switched`, `refusal.commit` d8275bc (workspace/other's own tip).
     The advice is "inspect d8275bc… on refs/heads/workspace/other and remove it (git revert, or git reset while it is
     unpublished)". The HEAD reflog shows init's real commit as ad2e9bc.
   - Control: `/tmp/p12v2s/wr10c` (removed). Same hook, and workspace/other's tip adds no `.wsx.conf`. `refusal.commit` is null
     and the advice is the git reflog wording.
5. **Why it does not drop to a warning.** The trigger takes two anomalies: a hook or actor that drops init's commit
   from the workspace branch, then a switch to a branch whose tip is a one-parent commit adding an identical manifest.
   (Two switches work too: one inside the D-32 window, then a post-commit switch.) That is rarer than CR-04. But the
   previous verifier blocked CR-04 on the same truth, and the re-verification evidence gate keeps a reproduced finding
   in a modified file blocking. The rarity is a reason to consider an override, not to grade the truth down.

**If the operator accepts WR-10 as a residual, it can be recorded as an override.** Add to this file's frontmatter:

```yaml
overrides:
  - must_have: "A refusal that names a commit as init's names init's own commit, and never advises reverting or resetting a commit init did not make"
    reason: "WR-10 needs two anomalies (a hook drops init's commit, then the holder switches to a branch whose tip adds a byte-identical .wsx.conf); accepted as a content-identity residual alongside T-12-58 and tracked as an issue"
    accepted_by: "<operator>"
    accepted_at: "<ISO timestamp>"
```

The alternative is a small gap plan. The reviewer's reflog-evidence gate fits in `is_init_commit`. Its failing control is
the unit test described under `gaps.missing`.

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | Regression check. Scratch preview printed each difference with its classification, the four keys with sources, the compared refs and commits, the proposal and `next`, exit 0, `outcome` ready. 12-20 did not touch the preview path. `git diff 80239b3..HEAD -- src` changed only `src/init/{apply,mod,report}.rs`. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified/invalid blocks writes | ✓ VERIFIED | Regression check. Full gate green, including the property and `if02_scan` tests. No classification code changed in 12-20. |
| 3 | Only explicit apply commits `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED (WR-07 to operator) | Control apply: `applied`, keys written. CR-02 re-run: a fixer hook gives `commit_failed` carrying `fixer-failed`, an empty `git status --porcelain`, no `.wsx.conf` on disk and no key. Pre-commit rewrite gives `hook_changed_commit` naming the ref's new tip, with no key. Post-commit switch gives `applied`, keys on workspace/dev. WR-10 involves no write (no key, no commit by init outside the workspace branch), so SC3's literal text holds. |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | Evidence under `evidence/gap-closure/*` is unchanged since the previous verification. 12-20 touched no file the evidence script or the preview path uses. The `init_flows` tests are green in the full run. |

### Plan Truths

155 must-haves: 4 roadmap SCs, 143 truths from 12-01..12-19 and 8 from 12-20. The previous report's derived CR-04 truth
is the same statement as 12-20 truth 1 and is counted once, as truth 1.

#### 12-20 (full three-level check)

| # | Truth (abridged) | Status | Evidence |
|---|-------|--------|----------|
| 1 | A refusal names a commit as init's only when it is init's own; never advises reverting or resetting a commit init did not make | ✗ FAILED | WR-10 repro and control, above |
| 2 | A post-commit hook committing on top while on the workspace branch: `hook_changed_commit`, `commit` null, history advice, the on-top commit never named, no key | ✓ VERIFIED | `committing_hook_after_the_commit_names_no_commit` passes. Code: `is_changed_init_commit` requires parents == `[tip]` (`apply.rs:662`). The no-commit arm in report.rs is built from `FIND_IN_HISTORY` (3 greps ≥ plan floor). |
| 3 | A switch after git committed init's verified commit: exit 0, `applied`, `commit` is the new workspace tip, keys written, switched-to tip unchanged and not named | ✓ VERIFIED | `holder_switch_after_the_commit_writes_the_keys` and `init::post_commit_switch_still_applies` pass. My binary repro: exit 0, commit 91e7adb, develop unchanged at 123000b, `wsx.sourceBranch=workspace/dev`, HEAD on develop. |
| 4 | Ref read before HEAD; init's change on another writer's commit is `workspace_moved` even after a later switch | ✓ VERIFIED | `settle_holder_commit` calls `ref_target` (`apply.rs:595`) before `head_branch` (`:609`). `move_then_switch_after_the_commit_names_init_commit` passes. |
| 5 | Ref at the tip and holder off-branch: the HEAD commit is named only when it is not the tip, has one parent and adds exactly `.wsx.conf` holding the proposal; otherwise no commit, git reflog advice, no key | ✓ VERIFIED | Holds as worded (`is_init_commit`, `apply.rs:638-650`). `holder_switch_after_a_switch_names_no_commit` passes. The WR-10 control shows the no-commit reflog advice end to end. This truth states the shape condition, and WR-10 meets that condition, so WR-10 fails truth 1, not truth 5. |
| 6 | A hook-changed commit from the tip stays `hook_changed_commit` naming it after a later switch, unless the holder's HEAD verifies as init's | ✓ VERIFIED | `hook_changed_commit_then_switch_names_the_workspace_commit` passes. `switch_and_foreign_move_names_the_holder_commit` guard passes. |
| 7 | 12-15 verdicts unchanged; init.v1 shape and SCHEMA_PINS unchanged | ✓ VERIFIED | `holder_switch_before_commit_refuses`, `holder_switch_inside_the_window_names_the_branch_committed_to`, `holder_switch_and_back_inside_the_window_writes_no_key`, `detached_holder_is_a_switch_at_either_read`, `move_inside_the_holder_window_is_caught_after_the_commit` and `rewriting_hook_blocks_the_config_write` all pass. `git diff 25b95c0 -- docs/json/init.v1.schema.json docs/exit-codes.md` is empty. |
| 8 | docs/init.md describes the ref-first verdict, `applied` after a post-commit switch, `holder_switched` with no commit plus reflog advice, and `hook_changed_commit` with no commit | ✓ VERIFIED | Holder-window paragraph (`docs/init.md:192-207`) and rows 309 and 313 are present. Greps: `does not end in it` 1, `post-commit` 2, `moved on after init's commit` 1. `contract::init_doc_names_every_refusal_kind` passes. Accuracy warnings: WR-11, IN-13. |

#### 12-01..12-19 (regression check)

| Plan | Truths | Status | Evidence |
|------|--------|--------|----------|
| 12-08 | Two racing applies (`backstop`) | ? insufficient_spec | Unchanged. Human verification. |
| 12-15 | Any interleaving of switch and foreign commit ends in a refusal with no key (`backstop`) | ? insufficient_spec | Unchanged. Human verification. |
| 12-01..12-19 | Remaining 141 | ✓ VERIFIED | Full gate green (1941/1941). `verify.artifacts` and `verify.key-links` give the same results as the previous run: every plan passes, except 12-02's known location deviation (the candidates message lives in `init::candidates_message`). The 12-15 holder tests pass individually (see truth 7). CR-02 is re-run end to end. |

**Score:** 152/155 (4/4 SCs, 148/151 plan truths; 1 failed, 2 insufficient_spec; 0 present-but-behavior-unverified)

### Prohibitions

12-20 declares no `prohibitions`. The judgment-tier prohibitions from 12-06 and 12-12..12-19 keep the previous report's
non-authoritative verdicts, each flagged **unverified-prohibition, human review recommended**. One update: under 12-15 ("never commits on
another branch without refusing and naming that branch and commit"), the naming side can now name the wrong commit
(WR-10), although no commit init made lands unrefused on another branch.

### Required Artifacts (12-20)

| Artifact | Status | Details |
|----------|--------|---------|
| src/init/apply.rs `fn settle_holder_commit` | ✓ VERIFIED | 1 non-comment definition, called at `apply.rs:554` after `Stage::AfterHolderCommit` |
| src/init/apply.rs `fn is_init_commit` | ⚠️ VERIFIED (substantive, wired; insufficient gate, WR-10) | Called at `:620` only |
| src/init/apply.rs `fn is_changed_init_commit` | ✓ VERIFIED | Called at `:625` |
| src/init/mod.rs `committed: bool` | ✓ VERIFIED | `committed: false` before the commit (`apply.rs:520`), `true` after (`:615`) |
| src/init/report.rs `FIND_IN_REFLOG`, `FIND_IN_HISTORY`, explicit `commit: None` arm | ✓ VERIFIED | Counts 3, 2 and 1 |
| tests/harness/init.rs `fn post_commit_switch_still_applies` | ✓ VERIFIED | Passes |
| docs/init.md "does not end in it" | ✓ VERIFIED | Present |

`gsd-tools query verify.artifacts` gives 7/7 for 12-20, exit 0. `verify.key-links` gives 6/6, exit 0.

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| apply.rs | git refs | `settle_holder_commit(` → `ref_target` before `head_branch` | ✓ WIRED |
| apply.rs | mod.rs | `committed: true` after the commit | ✓ WIRED |
| report.rs | mod.rs | `FIND_IN_REFLOG` in the HolderSwitched no-commit arms | ✓ WIRED |
| report.rs | mod.rs | `FIND_IN_HISTORY` in `HookChangedCommit { commit: None, on_branch: true }` | ✓ WIRED |
| apply.rs | mod.rs | `is_changed_init_commit(` gates `Some(commit)` | ✓ WIRED |
| tests/harness/init.rs | apply.rs | built binary with a real post-commit hook | ✓ WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| init.v1 `commit` after a post-commit switch | init's commit | `ref_target(workspace_ref)` judged Verified | Yes (91e7adb = workspace tip in repro) | ✓ FLOWING (was WRONG SOURCE) |
| init.v1 `refusal.commit` for `holder_switched` (after the commit) | "init's commit" | `worktree_head(holder)` gated by `is_init_commit` | Only when no foreign commit has an identical manifest shape (WR-10 repro: d8275bc, not init's) | ⚠️ PARTIAL (WR-10) |
| init.v1 `refusal.commit` for `hook_changed_commit` (holder) | the ref's new commit | `ref_target`, gated by `is_changed_init_commit` | Yes (d182529 in the pre-commit rewrite repro; null for a commit on top) | ✓ FLOWING |

### Behavioral Spot-Checks

Disposable repos under `/tmp/p12v2s/*` with an isolated `GIT_CONFIG_GLOBAL`, git 2.56.1, using a copy of
`target/debug/wsx`. Cargo did not rebuild it during the full gate, so it is current with HEAD's sources.

| Behavior | Result | Status |
|----------|--------|--------|
| CR-04: post-commit `git switch -q develop` | exit 0 `applied`, commit 91e7adb = workspace/dev tip, develop unchanged, keys written | ✓ PASS |
| Control: no hook | exit 0 `applied` | ✓ PASS |
| WR-10: post-commit reset plus switch to a branch whose tip adds an identical manifest | exit 1 `holder_switched`, `refusal.commit` d8275bc (not init's ad2e9bc), revert/reset advice names it | ✗ FAIL |
| WR-10 control: same hook, other tip without `.wsx.conf` | exit 1 `holder_switched`, `commit` null, reflog advice | ✓ PASS (isolates the cause) |
| Pre-commit hook rewrites `.wsx.conf` | exit 1 `hook_changed_commit`, commit = ref's new tip, no key | ✓ PASS |
| CR-02 regression: fixer hook edits and fails | exit 1 `commit_failed` with `fixer-failed`, clean status, no file, no key | ✓ PASS |
| 15 named tests (12-20 new tests, 12-15 holder tests, `rewriting_hook_blocks_the_config_write`, `init_doc_names_every_refusal_kind`, `locked_config_then_rerun_completes_keys`) | each `1 passed` with `--no-tests=fail` | ✓ PASS |
| Full gate `scripts/check.sh all` (pinned nextest 0.9.148 first on PATH) | exit 0, 1941 passed, 27 skipped | ✓ PASS |

### Probe Execution

Step 7c: no `scripts/*/tests/probe-*.sh` is declared, and 12-20 declares no probes. The INIT-04 evidence was not
re-run, because it reads the operator's real repositories and 12-20 changed nothing on the preview path.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13 | ✓ SATISFIED | SC1. No change in 12-20. |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2. No change in 12-20. |
| INIT-03 | 12-04, 12-06..12-08, 12-10, 12-12..12-17, 12-20 | ✗ BLOCKED | 12-20 truth 1 failed (WR-10). The literal requirement text holds (SC3). WR-07 decision still pending. |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4. |

Plans claim all four IDs, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/init/apply.rs | 618-622, 638-650 | identity decided by content shape alone | 🛑 Blocker (truth 1) | WR-10 |
| src/init/mod.rs, apply.rs, docs/init.md | mod.rs 497-504, 548-557; apply.rs 624-631; docs 309, 313 | no-commit messages state causes and locations the code never checked | ⚠️ Warning | WR-11. Not destructive, but sends the user to look in the wrong place. Also, a D-28 move plus a rewriting pre-commit hook now names no commit where it used to name init's. |
| src/init/report.rs | `refusal_json` | `committed` not serialized; before-commit and after-commit `holder_switched` both give `commit: null` | ⚠️ Warning | WR-12. devflow cannot tell "nothing committed" from "committed somewhere unknown". Truth 7 froze the schema, so this sits outside the must-haves. |
| src/init/apply.rs | 595, 598, 609, 619-620, 625 | `?` exits after the commit with no refusal | ⚠️ Warning | WR-09, carried |
| src/model/mod.rs | 1193-1210, 1262-1277 | protected set without cached HEAD | ⚠️ Warning (operator) | WR-07, carried |
| docs/init.md | 198-200 | HEAD-read precedence understated | ℹ️ Info | IN-13 |
| src/init/mod.rs | 263-307 | refusal variants admit unbuilt states | ℹ️ Info | IN-14 |
| src/init/apply.rs | 645 | `commit != tip` never decides | ℹ️ Info | IN-15 |
| src/init/apply.rs | 554-559 | `applied` after a switch does not mention the switch | ℹ️ Info | IN-16 |

None of TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` appears in `src/init/{apply,mod,report}.rs`,
`docs/init.md`, `tests/harness/init.rs` or `tests/harness/contract.rs`.

### Advisory (New Scope, Unevidenced)

None. WR-10 is reproduced with a control in a file 12-20 modified. WR-11 and WR-12 are in modified files and recorded as
warnings. Neither fails a must-have as worded.

### Human Verification Required

1. **WR-07 policy decision**, carried. `--workspace main --apply` with no cached base-remote HEAD commits on main.
2. **12-08 race (backstop).** Run two concurrent `--apply` runs. Expect at most one accepted commit and one key write.
3. **12-15 interleavings (backstop).** Every switch and foreign-commit interleaving should end in a refusal with no
   key. A post-commit switch with a verified ref is now `applied` by design. WR-10 is one interleaving that names a
   foreign commit.
4. **Judgment prohibitions.** Confirm or reject the carried verdicts.

These are open but do not drive the status, since gaps_found takes precedence. Also still open for the operator: D-32
confirmation and the 12-20 [auto] `applied` decision (answered by the DevFlow auto-answer, reversible).

### Gaps Summary

There is one gap, and its root cause sits in one function. `is_init_commit` accepts any one-parent commit that adds a
byte-identical `.wsx.conf`. In `settle_holder_commit` step 2, the holder's HEAD on another workspace branch can
therefore be named as init's commit, with revert or reset advice. CR-04's reported case is closed and every earlier
truth still holds. Two ways forward:

- **Gap plan.** Gate the holder commit on reflog evidence that this run made it, plus the failing-control test in
  `gaps.missing`. WR-11's wording fixes and WR-12's JSON flag can share that plan, since all three are in the same
  verdict code.
- **Override.** The operator accepts WR-10 as a residual, like T-12-58, using the YAML above, and files an issue for it.

---

_Verified: 2026-12-20T15:08:40Z_
_Verifier: Claude (gsd-verifier)_
