---
phase: 12-workspace-initialization
verified: 2026-12-20T17:36:14Z
status: gaps_found
score: 157/162 must-haves verified (4/4 roadmap success criteria, 153/158 plan truths; 3 failed, 2 backstop truths insufficient_spec)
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
covered_digest: "v4:sha256:adbcf13d29720d4627b46f574bb4cba52506c33c1e84f5256accb7664e66d8ac"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 152/155
  gaps_closed:
    - "WR-10 as reported (holder HEAD has its own reflog): a post-commit reset plus a switch to a branch whose tip adds a byte-identical .wsx.conf, made with init's exact message before the run, now refuses holder_switched with refusal.commit null, committed true, and O in neither JSON nor stderr (binary repro at HEAD, plus the 12-21 unit and harness tests)"
  gaps_remaining:
    - "12-21 truth 1 (= 12-20 truth 1, restated): a refusal names a commit as init's only when it is init's own. CR-05 falsifies it when the holder's HEAD has no reflog of its own"
  regressions: []
gaps:
  - truth: "12-21 truth 1 (restating 12-20 truth 1): a refusal that names a commit as init's names init's own commit, and never advises reverting or resetting a commit init did not make; every holder-path naming needs evidence that this run made the commit (made_by_this_run)"
    status: failed
    reason: "CR-05, reproduced at HEAD through the binary with a failing control. Repo::head_log runs `git log -g HEAD`; when the worktree's HEAD has no reflog of its own, git falls back to the reflog of the branch HEAD names. `logged` (read before the commit) and the read in made_by_this_run then come from different branches' logs. After a post-commit `git reset -q --hard HEAD~1 && git switch -q other`, the window covers `other`'s own newest entry, O with subject `commit: chore(wsx): add workspace manifest`, so made_by_this_run(O) is true, verify_commit(O) is Moved and is_init_commit names O. Repro /tmp/p12v3s/cr05 (core.logAllRefUpdates=false, .git/logs/HEAD and workspace/dev's branch log removed, other's branch log kept): exit 1 holder_switched, refusal.commit = O (other's own tip 10b9ba4), message `init's commit 10b9ba4... is on refs/heads/other`, advice `inspect 10b9ba4... on refs/heads/other and remove it (git revert, or git reset while it is unpublished)`. Natural variant /tmp/p12v3s/linked2 (no file deleted: other created with logs on, then core.logAllRefUpdates=false, then a linked worktree on a new workspace/dev): same result, O b2cdd78 named with revert/reset advice. Failing control /tmp/p12v3s/cr05ctl (identical, but other's branch log also removed): refusal.commit null, reflog advice. So the branch-log fallback alone causes the misattribution. This is WR-10's harm again, and the operator declined an identity residual for WR-10."
    artifacts:
      - path: "src/git/commit.rs"
        issue: "head_log (lines 137-171) and its doc assume a HEAD with no reflog prints nothing; git log -g HEAD reads the current branch's reflog instead"
      - path: "src/init/apply.rs"
        issue: "made_by_this_run (666-687) compares a count from one log with a list from another; the bare count window is not anchored to the first read"
      - path: "src/init/apply.rs"
        issue: "holder_commit_without_a_reflog_names_no_commit removes the whole .git/logs directory, so no branch log remains to fall back to and the test cannot see CR-05"
    missing:
      - "Read only HEAD's own reflog: run `git reflog exists HEAD` in the worktree first (works for files and reftable); when it fails, treat that as no evidence (logged None before the commit, false in made_by_this_run)"
      - "Anchor the window to the first read (keep its newest (id, subject) and require it at index len_after - logged of the second read), so two different logs cannot line up by count (also closes IN-17)"
      - "Failing-control regression test that keeps the branch logs: remove only logs/HEAD (or add the holder as a linked worktree after core.logAllRefUpdates=false), copy O on `other` with init's message, post-commit `git reset -q --hard HEAD~1 && git switch -q other`; assert holder_switched with commit None, committed true and no line naming O. It must fail at 91ee359"
      - "OR an operator override accepting CR-05 as a residual (see the report body); the operator declined that for WR-10"
  - truth: "12-21 truth 3: when the holder keeps no HEAD reflog (core.logAllRefUpdates false and no log file), or a reflog read fails, apply names no holder-path commit and keeps each kind"
    status: failed
    reason: "Same root cause (CR-05). /tmp/p12v3s/cr05 meets the truth's literal precondition: core.logAllRefUpdates=false and no .git/logs/HEAD (`git reflog exists HEAD` fails). apply still names a holder-path commit (O, which is not even init's). The test that claims this truth deletes every log file, which is a narrower precondition than the truth states."
    artifacts:
      - path: "src/git/commit.rs"
        issue: "head_log falls back to the branch reflog"
      - path: "src/init/apply.rs"
        issue: "holder_commit_without_a_reflog_names_no_commit (about line 1990) only covers the all-logs-removed case"
    missing:
      - "The same fix and regression test as the first gap"
  - truth: "12-21 truth 7: docs/init.md matches the code, covering the reflog evidence and its fallbacks (no HEAD reflog, GIT_REFLOG_ACTION, commit-msg hook)"
    status: failed
    reason: "docs/init.md lines 216-218 promise that init names no holder-path commit when `the worktree keeps no HEAD reflog (core.logAllRefUpdates off and no log)`. The CR-05 repros show the code names one. Once the code is fixed this sentence becomes true; until then the docs promise a fail-safe the code does not deliver. A second, lesser inaccuracy (WR-13, reproduced): the adopted IN-13 sentence says init reads HEAD again whenever the branch holds `neither init's verified commit nor init's change on another writer's commit`, but step 1 returns workspace_moved for any Moved-shaped commit, including a foreign copy, without reading HEAD."
    artifacts:
      - path: "docs/init.md"
        issue: "lines 216-218 (no-HEAD-reflog fallback) and 201-202 (precedence sentence)"
    missing:
      - "Fix the code per the first gap so the documented fallback holds; add a failed reflog read to the fallback list"
      - "Either make step 1 fall through to step 2 when made_by_this_run fails (WR-13's fix) or reword the precedence sentence to say `a commit of init's moved shape`"
deferred: []
human_verification:
  - test: "Decide whether WR-07 must close in phase 12. Use a clone with no refs/remotes/<base>/HEAD and no wsx.protectedBranches, then run `wsx init --workspace main --base-ref develop --apply`"
    expected: "Operator decision. Earlier verifiers observed exit 0, a manifest commit on main and wsx.sourceBranch=main. 12-20 and 12-21 do not touch this path; the ledger still lists WR-07 as open"
    why_human: "Scope and policy: 12-12's truths are met as worded. Whether PROJECT's 'Never write shared branches' requires init to fail closed is the operator's call"
  - test: "12-08 backstop truth: run two `wsx init --apply` processes concurrently against one repository, on both the holder path and the temporary-worktree path"
    expected: "At most one manifest commit that init accepts, and at most one key write. The loser refuses"
    why_human: "verification: backstop. Only per-window injection tests exist"
  - test: "12-15 backstop truth: interleave a holder branch switch with another writer's commit inside the holder window"
    expected: "Every interleaving ends in a refusal with no wsx key written (a post-commit switch with a verified ref is applied by design since 12-20)"
    why_human: "verification: backstop. 12-21 adds more single interleavings but no exhaustive or concurrent test"
  - test: "Confirm or reject the LLM verdicts on the judgment-tier prohibitions from 12-01..12-19 (carried) and the three 12-21 prohibitions, all status: unresolved"
    expected: "Operator confirms each verdict. 12-21 P1 (no naming without evidence) is violated by CR-05; P2 (no unread cause or location) is violated on the CR-05 path and strained by WR-15; P3 (init.v1 additive only) holds by the jq preservation gate"
    why_human: "Judgment-tier prohibitions. The verifier's verdicts are not authoritative"
  - test: "Confirm the fifth in-place init.v1 edit (12-21 adds required refusal.committed) under the pending 12-13 phase-close decision"
    expected: "Operator accepts or rejects in-place edits to the unshipped init.v1 against docs/json/README.md's never-changes rule"
    why_human: "Policy decision reserved for the operator (12-21 SUMMARY D5)"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-20T17:36:14Z
**Status:** gaps_found
**Re-verification:** Yes, after gap plan 12-21 (WR-10, WR-11, WR-12)

## Verdict

12-21 closes WR-10 as it was reported. I rebuilt `target/debug/wsx` from HEAD 91ee359 and reran the WR-10 case with a copy
made in the holder with init's exact message. It now refuses `holder_switched` with `refusal.commit` null, `committed`
true, and the copy appears in neither the JSON nor stderr. Without the hook, the same fixture applies with exit 0. All
twenty named 12-21 and 12-20 tests pass, each run on its own with the pinned nextest 0.9.148. Every acceptance grep, the
schema preservation gate and the SCHEMA_PINS blob match. The pinned-container full gate (`/tmp/gsd-check-12-21-ctr.log`,
a693d79) reports 1953 run, 1953 passed, 27 skipped, and only `.planning` files changed after a693d79.

The contract is still broken, by the reviewer's CR-05, which I reproduced with a failing control. When the holder
worktree's HEAD has no reflog of its own, `git log -g HEAD` reads the current branch's reflog instead. The count from
before the commit and the list read afterwards then come from two different branches' logs. The reflog gate then
accepts `other`'s own copied manifest commit, and init names it with revert or reset advice. That is WR-10's outcome.
It fails three 12-21 truths that share one root cause: truth 1 (the identity contract), truth 3 (the no-reflog
fallback) and truth 7 (the docs promise that fallback). Status stays `gaps_found`.

## CR-05: reproduced, inside the must-have scope

Disposable repos under `/tmp/p12v3s/`, with an isolated `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_NOSYSTEM=1`, git 2.56.1, and
`target/debug/wsx` rebuilt from HEAD. Command: `wsx init --base-ref develop --only notes --workspace workspace/dev --apply --json`.
`other`'s tip O has develop as its one parent and adds `.wsx.conf` = `only notes\n`, committed with
`chore(wsx): add workspace manifest`. Post-commit hook: `git reset -q --hard HEAD~1 && git switch -q other`.

| Case | Setup | `git reflog exists HEAD` | Result |
|------|-------|--------------------------|--------|
| wr10 (control, has a HEAD reflog) | logs on | yes | exit 1 `holder_switched`, commit null, committed true, O nowhere ✓ |
| cr05 (truth 3's literal precondition) | `core.logAllRefUpdates=false`; `.git/logs/HEAD` and workspace/dev's log removed; other's log kept | no | exit 1 `holder_switched`, **refusal.commit = O** (10b9ba4, other's own tip), message "init's commit 10b9ba4… is on refs/heads/other", advice "inspect 10b9ba4… on refs/heads/other and remove it (git revert, or git reset while it is unpublished)" ✗ |
| cr05ctl (failing control) | same as cr05, other's log also removed | no | exit 1 `holder_switched`, commit null, reflog advice ✓ |
| linked2 (natural, no deletion) | other created with logs on; then `logAllRefUpdates=false`; then `git worktree add -b workspace/dev` | no | exit 1 `holder_switched`, **refusal.commit = O** (b2cdd78), same revert/reset advice ✗ |

The control differs from cr05 only in whether `other` keeps a branch reflog, so the branch-log fallback alone causes the
misnaming. The 12-21 test `holder_commit_without_a_reflog_names_no_commit` misses the case because it removes all of
`.git/logs` (`apply.rs` about line 2003).

**Why this blocks and is not a warning.** It falsifies the identity contract that the previous report blocked on and
that the operator chose to fix rather than accept (12-21 objective). It meets truth 3's own stated precondition word for
word. The linked2 setup needs no file deletion: a user who turned `core.logAllRefUpdates` off after some branches
existed, then added a worktree, is enough. The files involved (`src/git/commit.rs`, `src/init/apply.rs`) changed in
12-21, and the repro is deterministic with a control, so the re-verification evidence gate keeps it blocking.

**If the operator accepts CR-05 as a residual instead,** add to this file's frontmatter:

```yaml
overrides:
  - must_have: "A refusal that names a commit as init's names init's own commit, and never advises reverting or resetting a commit init did not make"
    reason: "CR-05 needs core.logAllRefUpdates off with no HEAD reflog, a hook that drops init's commit and switches to a branch whose own reflog's newest entry is a byte-identical manifest commit with init's message; accepted as a residual and tracked as an issue"
    accepted_by: "<operator>"
    accepted_at: "<ISO timestamp>"
```

Truths 3 and 7 would need matching overrides. I recommend the gap plan instead: the fix is small (`git reflog exists HEAD`
plus an anchored window), and the operator declined the analogous WR-10 residual.

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | Regression. 12-21 changed no preview code (`git diff --name-only 2d23466..a693d79 -- src`: only src/git/commit.rs and src/init/{apply,mod,report}.rs, all in the holder verdict path). Full container gate green. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified/invalid blocks writes | ✓ VERIFIED | Regression. My scratch run with an undeclared path refused `unclassified_paths` with no write (first fixture). Property and `if02_scan` tests are in the green full run. |
| 3 | Only explicit apply commits `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED (literal; WR-07 to operator) | Control apply: exit 0, `applied`, commit 6b7babd on workspace/dev, keys written. Every refusal repro wrote no `wsx.*` key. CR-05 is a misattribution in a refusal, not a write, so SC3's literal text holds. INIT-03 is still blocked through the 12-21 truths. |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | Evidence files unchanged. 12-21 touched no preview or evidence path. `init_flows` tests green in the full run. |

### Plan Truths

162 must-haves: 4 roadmap SCs, 143 truths from 12-01..12-19, 8 from 12-20 and 8 from 12-21. 12-21 truth 1 restates 12-20
truth 1 and is counted once.

#### 12-21 (full three-level check)

| # | Truth (abridged) | Status | Evidence |
|---|-------|--------|----------|
| 1 | A named commit is init's own; every holder-path naming needs `made_by_this_run`; shape alone is never evidence | ✗ FAILED | CR-05 (above). The three naming sites are gated (`apply.rs:620`, `:705`, `:726`), but the evidence itself can come from another branch's reflog. |
| 2 | WR-10 failing controls (a), (b), (c), each in both provenance variants, plus the binary runs | ✓ VERIFIED | `reset_then_switch_to_a_copied_manifest_names_no_commit`, `reset_onto_a_copied_commit_names_no_commit` and `init::post_commit_reset_to_a_copied_manifest_names_no_commit` each pass alone. My wr10 binary repro agrees. These controls all have a HEAD reflog, which is what the truth specifies. |
| 3 | No HEAD reflog (logAllRefUpdates false and no log file) or a failed read: no holder-path commit named, kinds kept | ✗ FAILED | CR-05: cr05 meets the literal precondition and names O. `holder_commit_without_a_reflog_names_no_commit` passes only because it deletes every log. |
| 4 | Commits this run made are still named (D-28 move, D-32 window, switch plus move, hook-changed, D-28 plus rewriting hook); post-commit switch still `applied` | ✓ VERIFIED | `move_inside_the_holder_window_is_caught_after_the_commit`, `holder_switch_inside_the_window_names_the_branch_committed_to`, `switch_and_foreign_move_names_the_holder_commit`, `hook_changed_commit_then_switch_names_the_workspace_commit`, `move_and_rewriting_hook_names_init_commit`, `init::post_commit_switch_still_applies` all pass. Control binary apply gives `applied`. |
| 5 | No-commit verdicts state only what init read (exact wording for hook_changed_commit, workspace_moved, holder_switched) | ✓ VERIFIED (WR-15 warning) | Greps: `cannot attribute to itself` 1, `no record that this run made it` 1, `cannot tell which commit is its own` 2; `came back`, `committed on top of it`, `does not end in`, `landed on` 0. The three 12-21 claim tests pass. The wr10 binary message matches the required wording. WR-15: the wording is what the truth mandates, but in the evidenced-but-Changed case it says init cannot tell, when it could. |
| 6 | init.v1 `refusal.committed`: boolean for holder_switched and workspace_moved, null otherwise; required; if/then/else; re-pinned; additive only | ✓ VERIFIED (WR-16 design note) | 8 refusal properties, `committed` required, `if.kind.enum` = `["holder_switched","workspace_moved"]`. Pin row `2a9d8d8e…` equals `git hash-object --no-filters`. The preservation gate against c6424be exits 0. `committed_is_a_boolean_only_where_git_may_have_committed`, `init_schema_rejects_malformed_outcomes` and `schema_files_match_their_pins` pass. Binary JSON shows `committed: true` for holder_switched and `null` for unclassified_paths. |
| 7 | docs/init.md matches the code, including the reflog fallbacks and IN-13's precedence | ✗ FAILED | Every positive and negative grep and row gate passes, and `init_doc_names_every_refusal_kind` passes. But lines 216-218 promise the no-HEAD-reflog fallback that CR-05 shows the code does not deliver. The precedence sentence (201-202) is also inaccurate for a foreign Moved copy (WR-13, reproduced). |
| 8 | 12-21 supersedes the listed 12-20 checks; all other 12-20 truths still hold | ✓ VERIFIED | `verify.artifacts` on 12-20 fails only the superseded `contains: "does not end in it"`. `committed: bool` is 2 in mod.rs, as truth 8 expects. Every other 12-20 artifact and key link passes. |

#### 12-20 (regression, with 12-21's supersessions applied)

| # | Status | Evidence |
|---|--------|----------|
| 1 | merged into 12-21 truth 1 (✗) | Restated contract. |
| 2 | ✓ VERIFIED | `committing_hook_after_the_commit_names_no_commit` is in the green full run. Advice still has the `find init's commit (chore(wsx): add workspace manifest)` opening and no `git reset`. |
| 3 | ✓ VERIFIED | `holder_switch_after_the_commit_writes_the_keys`, `init::post_commit_switch_still_applies` pass. |
| 4 | ✓ VERIFIED | `move_then_switch_after_the_commit_names_init_commit` green. Ref read before HEAD (`apply.rs:614` vs `:630`). |
| 5 | ✓ VERIFIED | Shape condition is still required in `is_init_commit`. |
| 6 | ✓ VERIFIED | `hook_changed_commit_then_switch_names_the_workspace_commit` and `switch_and_foreign_move_names_the_holder_commit` pass. |
| 7 | ✓ VERIFIED (schema clause superseded) | 12-15 holder tests are in the green full run; `holder_switch_inside_the_window_names_the_branch_committed_to` passes alone. |
| 8 | ✓ VERIFIED (greps superseded) | Holder-window paragraph rewritten per 12-21. |

#### 12-01..12-19 (regression check)

| Plan | Truths | Status | Evidence |
|------|--------|--------|----------|
| 12-08 | Two racing applies (`backstop`) | ? insufficient_spec | Unchanged. Human verification. |
| 12-15 | Any interleaving of switch and foreign commit ends in a refusal with no key (`backstop`) | ? insufficient_spec | Unchanged. Human verification. |
| 12-01..12-19 | Remaining 141 | ✓ VERIFIED | Pinned-container full gate at a693d79: 1953/1953 passed, 27 skipped. No source or test file changed after a693d79 (`git diff --name-only a693d79..HEAD` lists only `.planning`). |

**Score:** 157/162 (4/4 SCs, 153/158 plan truths; 3 failed with one root cause, 2 insufficient_spec; 0 present-but-behavior-unverified)

### Prohibitions (12-21, judgment tier, non-authoritative verdicts, each flagged unverified-prohibition, human review recommended)

| Prohibition | LLM verdict |
|-------------|-------------|
| P1 safety: never name a holder-path commit as init's without evidence this run created it | Violated. CR-05 names O with no entry from this run; the evidence came from `other`'s branch reflog. |
| P2 correctness: never state a cause, event or location init did not read | Violated on the CR-05 path ("switched … while init committed, so init's commit … is on refs/heads/other"). The no-commit wording otherwise holds. WR-15 strains it: "cannot tell which commit is its own" when the reflog did identify it. |
| P3 compatibility: init.v1 change only adds `refusal.committed` | Holds. The jq preservation gate exits 0 and the property count went from 7 to 8. |

The 12-01..12-19 judgment prohibitions keep their earlier non-authoritative verdicts. The 12-15 naming prohibition is
again affected by CR-05.

### Required Artifacts (12-21)

`gsd-tools query verify.artifacts` gives 9/9 for 12-21, exit 0. `verify.key-links` gives 5/5, exit 0.

| Artifact | Status | Details |
|----------|--------|---------|
| src/git/commit.rs `pub fn head_log` | ⚠️ VERIFIED (substantive, wired; wrong log without a HEAD reflog, CR-05) | Called at `apply.rs:468` and inside `made_by_this_run` |
| src/init/apply.rs `fn made_by_this_run` | ⚠️ VERIFIED (wired at all three sites; window unanchored, CR-05/IN-17) | Definition 1, calls 4 |
| tests/harness/init.rs `post_commit_reset_to_a_copied_manifest_names_no_commit` | ✓ VERIFIED | Passes |
| src/init/mod.rs `cannot attribute to itself`, `no record that this run made it` | ✓ VERIFIED | 1 each |
| src/init/report.rs `fn committed_json` | ✓ VERIFIED | Used by `refusal_json`; binary JSON carries `committed` |
| docs/json/init.v1.schema.json `"committed"` | ✓ VERIFIED | Required, typed per kind |
| tests/harness/contract.rs `refused_holder_switched` | ✓ VERIFIED | Present; contract tests green in the full run |
| docs/init.md `cannot tell which commit is its own` | ⚠️ present; one fallback sentence false (truth 7) | |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| apply.rs | commit.rs | `head_log(` read first in `apply_in_holder`, again in `made_by_this_run` | ✓ WIRED (reads the wrong log when HEAD has none, CR-05) |
| apply.rs | apply.rs | `made_by_this_run(` at step 1, `is_init_commit`, `is_changed_init_commit` | ✓ WIRED |
| report.rs | mod.rs | `committed_json(` in `refusal_json` | ✓ WIRED |
| contract.rs | init.v1.schema.json | `("init", 1,` pin = blob 2a9d8d8e | ✓ WIRED |
| tests/harness/init.rs | apply.rs | built binary with a real post-commit hook | ✓ WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| init.v1 `refusal.commit` for `holder_switched` after the commit | "init's commit" | `worktree_head` gated by `is_init_commit` (made_by_this_run + shape) | Yes with a HEAD reflog (wr10: null). Without one: another branch's commit (cr05, linked2: O) | ⚠️ PARTIAL (CR-05) |
| init.v1 `refusal.committed` | git made init's commit in the holder | `Refusal::{HolderSwitched,WorkspaceMoved}.committed` via `committed_json` | Yes (true after the commit in every repro) | ✓ FLOWING |
| init.v1 `commit` on `applied` | init's verified commit | `ref_target(workspace_ref)` judged Verified | Yes (ctl: 6b7babd = workspace/dev tip). IN-18: a Verified-shaped copy would also be named (accepted T-12-66) | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Plain apply | `bash /tmp/p12v3s/run.sh ctl` | exit 0 `applied`, keys written | ✓ PASS |
| WR-10 with an in-holder copy | `run.sh wr10` | exit 1 `holder_switched`, commit null, committed true, O absent | ✓ PASS |
| CR-05, truth 3 precondition | `run.sh cr05` | exit 1 `holder_switched`, commit = O, revert/reset advice names O | ✗ FAIL |
| CR-05 failing control | `run.sh cr05ctl` | commit null, reflog advice | ✓ PASS (isolates the cause) |
| CR-05, natural linked worktree | `linked2.sh` | commit = O, revert/reset advice names O | ✗ FAIL |
| WR-13 | `wr13.sh` (post-commit `git switch -q -c keep && git branch -f workspace/dev other`) | `workspace_moved`, commit null; HEAD not read although HEAD holds init's evidenced commit; advice says to find init's commit by subject on the workspace branch, whose tip is the copy with that subject | ⚠️ WARN |
| 20 named tests (12-21 new tests, 12-20/12-15 positive controls, contract and pin tests) | `scripts/check.sh test -E 'test(=…)'`, one per command, pinned nextest 0.9.148 | each exit 0, `1 test run: 1 passed` | ✓ PASS |
| Full gate | pinned container, a693d79 (`/tmp/gsd-check-12-21-ctr.log`) | `check.sh: all OK`, 1953 passed, 27 skipped | ✓ PASS |

### Probe Execution

Step 7c: no `scripts/*/tests/probe-*.sh` is declared, and 12-21 declares no probes. The INIT-04 evidence was not re-run:
it reads the operator's real repositories, and 12-21 changed nothing on the preview path.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13 | ✓ SATISFIED | SC1. |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2. |
| INIT-03 | 12-04, 12-06..12-08, 12-10, 12-12..12-17, 12-20, 12-21 | ✗ BLOCKED | 12-21 truths 1, 3 and 7 failed (CR-05). The literal requirement text holds (SC3). WR-07 decision still pending. |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4. |

Plans claim all four IDs, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/git/commit.rs, src/init/apply.rs | commit.rs 137-171; apply.rs 468, 666-687 | evidence read from `git log -g HEAD` without checking HEAD has its own reflog; count window unanchored | 🛑 Blocker | CR-05 (truths 1, 3, 7) |
| src/init/apply.rs | 614-626 | step 1 returns `workspace_moved` for any Moved-shaped ref without reading HEAD | ⚠️ Warning | WR-13, reproduced; init's evidenced commit on `keep` goes unnamed, and docs' precedence sentence is wrong for this case |
| src/init/report.rs | 323, 329-335 | no-commit advice identifies init's commit by subject, which a copy carries | ⚠️ Warning | WR-14. In the wr13 repro the workspace tip is the copy with that subject, and the advice says to revert init's commit "when the branch still holds it" |
| src/init/apply.rs, src/init/mod.rs | apply.rs 695-710; mod.rs 565-576 | step 2 keeps the Verified-or-Moved shape check that step 3 dropped | ⚠️ Warning | WR-15. Under-names, never misnames |
| src/init/report.rs, schema | report.rs 649-656 | `committed` null for `hook_changed_commit`, where git always committed | ⚠️ Warning | WR-16. Truth 6 mandates null, so this is a design question for the gap plan |
| src/init/apply.rs | 684-686 | count window shrinks if reflog entries expire between reads | ℹ️ Info | IN-17, fail-safe; closed by the CR-05 anchor |
| src/init/apply.rs | 617-618 | `applied` names a Verified-shaped copy without a reflog | ℹ️ Info | IN-18, accepted residual T-12-66 (trigger broader than stated) |
| docs/init.md, src/init/mod.rs | docs 322, 326; mod.rs 261-262 | row lead sentences still describe causes | ℹ️ Info | IN-19 |
| src/init/mod.rs, report.rs | mod.rs 490-496; report.rs 364-372 | D-28-plus-hook naming omits the foreign parent; `git reset` without a target | ℹ️ Info | IN-20 |
| src/init/apply.rs | 679-683 | unreachable `unwrap_or(MESSAGE)` | ℹ️ Info | IN-21 |
| src/init/apply.rs, src/model/mod.rs | carried | WR-09, WR-07 | ⚠️ Warning | Carried, unchanged |

None of TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` appears in `src/git/commit.rs`, `src/init/{apply,mod,report}.rs`,
`docs/init.md`, `docs/json/init.v1.schema.json`, `tests/harness/init.rs` or `tests/harness/contract.rs`.

### Advisory (New Scope, Unevidenced)

None. CR-05 and WR-13 are reproduced in files 12-21 modified. WR-14, WR-15 and WR-16 are confirmed by reading the source
and are recorded as warnings. None of the three fails a must-have as worded.

### Human Verification Required

1. **WR-07 policy decision**, carried. `--workspace main --apply` with no cached base-remote HEAD commits on main.
2. **12-08 race (backstop).** Two concurrent `--apply` runs: at most one accepted commit and one key write.
3. **12-15 interleavings (backstop).** Every switch and foreign-commit interleaving ends in a refusal with no key.
4. **Judgment prohibitions.** Confirm or reject the carried verdicts and the three 12-21 verdicts above.
5. **Fifth in-place init.v1 edit.** Covered by the pending 12-13 phase-close confirmation.

These remain open, but gaps_found takes precedence over them in the status.

### Gaps Summary

There is one root cause behind three failed truths. `Repo::head_log` reads `git log -g HEAD`, which falls back to the
current branch's reflog when HEAD has none. `made_by_this_run` then compares a count from one branch's log with a list
from another's, and accepts a copied manifest commit that `other`'s own reflog records with init's subject. The
reviewer's CR-05 is correct. I reproduced it twice through the binary, once with truth 3's literal precondition and once
with a natural linked-worktree setup, and a failing control isolates the cause. A small gap plan closes it, with a
regression test that keeps the branch logs:

- Check `git reflog exists HEAD` first, and anchor the window.
- Make docs/init.md's fallback sentence true.

The plan can also take WR-13 (step 1 falls through to step 2 when there is no evidence), WR-14 (advice that tells
copies apart by id), WR-15 (one identity rule for steps 2 and 3) and WR-16 (`committed` for `hook_changed_commit`).
They all live in the same verdict code. The alternative is an operator override for CR-05, given in the body.

---

_Verified: 2026-12-20T17:36:14Z_
_Verifier: Claude (gsd-verifier)_
