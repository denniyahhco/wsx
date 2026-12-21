---
phase: 12-workspace-initialization
verified: 2026-12-21T00:10:00Z
status: human_needed
score: 166/168 must-haves verified (4/4 roadmap success criteria, 162/164 plan truths; 0 failed, 2 backstop truths insufficient_spec)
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
  - .planning/phases/12-workspace-initialization/12-CONTEXT.md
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
covered_digest: "v4:sha256:2fb9ede93ba86d1c543bfd9dcb960bcf1e4222d3688c136d35f9b6745ad34522"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 157/162
  gaps_closed:
    - "12-21 truth 1 / 12-22 truth 1 (a holder-path commit is named only with this run's reflog evidence): CR-05 no longer reproduces. Binary built from c10131c names other's copy O in cr05 and linked2; the HEAD binary gives holder_switched, refusal.commit null, committed true, O in neither JSON nor stderr, in both"
    - "12-21 truth 3, restated as 12-22 truth 4 (literal precondition core.logAllRefUpdates=false and no logs/HEAD): no copy named; init's own commit still named through the kept branch log (unit test); the commit-msg, expired-entry and unreadable-log fail-safe cases name nothing and keep the kind (binary)"
    - "12-21 truth 7, restated as 12-22 truth 7 (docs/init.md matches the code): the no-HEAD-reflog and fallback paragraphs now hold in every repro, and the WR-13 precedence sentence matches step 1 (wr13 repro: workspace_moved, commit null)"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "Decide IN-22: whether D-33's accepted consequence should cover every commit a hook makes with init's subject during the run, or the gate should be narrowed. Repro: holder with logs on; branch other2 at develop; pre-run copy O on other; post-commit hook `git reset -q --hard HEAD~1 && git switch -q other2 && git -c core.hooksPath=/nonexistent cherry-pick O`; run `wsx init --base-ref develop --only notes --workspace workspace/dev --apply --json`"
    expected: "Operator decision. At HEAD: exit 1, holder_switched, refusal.commit = the cherry-picked commit, message `init's commit <id> is on refs/heads/other2`, advice `inspect <id> on refs/heads/other2 and remove it (git revert, or git reset while it is unpublished)`. The hook's cherry-pick logged `wsx init <id>: chore(wsx): add workspace manifest`, so it passes made_by_this_run. In this same-second fixture the cherry-pick reproduced O's object id, so the named id is also other's pre-run tip. Options (12-REVIEW.md IN-22): widen D-33 and docs/init.md to `a commit any hook of init's commit makes with init's subject (cherry-pick, commit -C, am, amend)`, or name only the oldest entry carrying the value"
    why_human: "D-33 is a locked operator decision. The code implements it exactly (12-22 truths 1 and 7 hold as worded), but the accepted case it states (`a hook that cherry-picks init's commit`) is narrower than what the mechanism accepts. Whether that is inside the identity contract is a policy call"
  - test: "Decide whether WR-07 must close in phase 12. Use a clone with no refs/remotes/<base>/HEAD and no wsx.protectedBranches, then run `wsx init --workspace main --base-ref develop --apply`"
    expected: "Operator decision. Earlier verifiers observed exit 0, a manifest commit on main and wsx.sourceBranch=main. 12-20, 12-21 and 12-22 do not touch this path; the ledger still lists WR-07 as open"
    why_human: "Scope and policy: 12-12's truths are met as worded. Whether PROJECT's 'Never write shared branches' requires init to fail closed is the operator's call"
  - test: "12-08 backstop truth: run two `wsx init --apply` processes concurrently against one repository, on both the holder path and the temporary-worktree path"
    expected: "At most one manifest commit that init accepts, and at most one key write. The loser refuses"
    why_human: "verification: backstop. Only per-window injection tests exist"
  - test: "12-15 backstop truth: interleave a holder branch switch with another writer's commit inside the holder window"
    expected: "Every interleaving ends in a refusal with no wsx key written (a post-commit switch with a verified ref is applied by design since 12-20)"
    why_human: "verification: backstop. 12-21 and 12-22 add single interleavings but no exhaustive or concurrent test"
  - test: "Confirm or reject the LLM verdicts on the judgment-tier prohibitions: 12-01..12-19 (carried), 12-21 P1-P3 and 12-22 P1-P3, all status: unresolved"
    expected: "Operator confirms each verdict. 12-21 P1 and 12-22 P1 (no naming without evidence this run created it): hold for every entry written before the run (CR-05 closed), strained by IN-22 for commits a hook makes during the run. 12-21 P2 and 12-22 P2 (no unread cause or location): hold on the CR-05 path now, strained by IN-22 and WR-15. 12-21 P3 and 12-22 P3 (init.v1 additive only / unchanged): hold"
    why_human: "Judgment-tier prohibitions. The verifier's verdicts are not authoritative"
  - test: "Confirm the fifth in-place init.v1 edit (12-21 adds required refusal.committed) under the pending 12-13 phase-close decision"
    expected: "Operator accepts or rejects in-place edits to the unshipped init.v1 against docs/json/README.md's never-changes rule. 12-22 makes no further edit (diff against c10131c is empty)"
    why_human: "Policy decision reserved for the operator (12-21 SUMMARY D5); STATE.md still lists it as pending"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-21T00:10:00Z
**Status:** human_needed
**Re-verification:** Yes, after gap plan 12-22 (CR-05, per operator decision D-33)

## Verdict

12-22 closes CR-05. I built two binaries: one from `c10131c` (`git archive` into `/tmp`, the tree before the fix) and one
from HEAD `bc4ccc9`. I ran both on the same scratch fixtures. The pre-fix binary still names `other`'s copied manifest
commit O in the previous report's `cr05` case and in the natural linked-worktree case `linked2`. The HEAD binary refuses
`holder_switched` with `refusal.commit` null, `committed` true, and O in neither the JSON nor stderr. After the run,
`git log -g -n 1 HEAD` prints O in both cases, so git really did read `other`'s log as HEAD's. The fix holds because of
the per-run value, not because the fallback stopped happening. The three truths the previous report failed now hold
(12-21 truths 1, 3 and 7, restated by 12-22 truths 1, 4 and 7).

No must-have fails. Two backstop truths remain `insufficient_spec`. The five carried human-verification items are still
open, and there is one new operator decision, IN-22. I reproduced it through the binary: a hook that makes a commit
with init's subject during the run gets that commit named, which is wider than the consequence D-33 states. Status is
`human_needed`.

## CR-05: re-checked through the binary with a failing control

Scratch repos under `/tmp/p12v4/runs/`, with an isolated `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_NOSYSTEM=1`, on git 2.56.1.
Command: `wsx init --base-ref develop --only notes --workspace workspace/dev --apply --json`. O is `other`'s tip: develop
plus `.wsx.conf` = `only notes\n`, committed with init's subject. The hook is a post-commit `git reset -q --hard HEAD~1 && git switch -q other`.

| Case | Setup | `reflog exists HEAD` | c10131c binary | HEAD binary |
|------|-------|----------------------|----------------|-------------|
| ctl | no hook | yes | exit 0 `applied`; reflog subject `commit: chore(wsx)...` | exit 0 `applied`; reflog subject `wsx init 2f9e25-18f31b532ed27b34: chore(wsx): add workspace manifest` |
| wr10 | logs on | yes | `holder_switched`, commit null | `holder_switched`, commit null; hook entries `wsx init <id>: updating HEAD` and `wsx init <id>` are not accepted |
| cr05 | logs off; `logs/HEAD` and workspace/dev's log removed; other's log kept | no | **commit = O**, "init's commit O is on refs/heads/other", revert/reset advice | commit null, committed true, O absent; ws tip = T, other = O, 0 wsx keys |
| cr05ctl | as cr05, all logs removed | no | commit null | commit null |
| linked2 (hook) | other made with logs on; then logs off; then `git worktree add -b workspace/dev` | no (branch log: no; other: yes) | **commit = O** | commit null, committed true, O absent; post-run `git log -g -n1 HEAD` in the linked worktree = O |
| linked2 (no hook) | same | no | `applied` | `applied`, 2 wsx keys |

The pre-fix binary reproduces the earlier failure. The HEAD binary differs from it only in the 12-22 code, and that
removes the misattribution. The `ctl` row also shows which code each binary runs, through the reflog subject it logs.

### 12-22 truth 4's fail-safe list, through the binary

Fixture: a post-commit `git switch -q -c side && git branch -f workspace/dev HEAD~1`, so step 2 judges HEAD = init's
commit N (`/tmp/p12v4/scripts/failsafe.sh`).

| Case | Added to the hook | Result |
|------|-------------------|--------|
| named (control) | nothing | `holder_switched`, refusal.commit = N |
| commit-msg changes the subject | `commit-msg` writes `... (edited)` | `holder_switched`, commit null |
| entry expired | `git reflog expire --expire=now --all` | `holder_switched`, commit null |
| read fails | `chmod 000 .git/logs/HEAD` | `holder_switched`, commit null |

Each case names nothing and keeps the kind, and the control names N. The repository has no test of its own for these
three cases (the SUMMARY says so), so I recorded a warning below. The behaviour was observed directly, so the truth
counts as verified.

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: read-only preview by default; `--dry-run` lists every difference, the proposal and the four settings | ✓ VERIFIED | Regression. Since b373883 only `src/git/commit.rs`, `src/init/apply.rs`, `tests/harness/init.rs` and `docs/init.md` changed outside `.planning`, all on the holder commit path. Full gate green at HEAD. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared`; round trip; unclassified/invalid blocks writes | ✓ VERIFIED | Regression; no classification code changed. Full gate green. |
| 3 | Only explicit apply commits `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve; idempotent | ✓ VERIFIED (literal; WR-07 to operator) | Control apply: exit 0, `applied`, wsx keys written. No refusal repro wrote a `wsx.*` key (0 in every case). The INIT-03 identity contract now holds (CR-05 closed). |
| 4 | INIT-04 read-only previews for gsd-core and gsd-pi; disposable repos prove `wsx check` and guards | ✓ VERIFIED | Carried. Evidence files are unchanged, and 12-22 touches no preview or evidence path. `init_flows` tests are in the green full run. |

### Plan Truths

There are 168 must-haves: 4 roadmap SCs, 143 truths from 12-01..12-19, 8 from 12-20, 8 from 12-21 and 9 from 12-22,
less the restatements counted once:
- 12-21 truth 1, which restates 12-20 truth 1;
- 12-22 truth 1, which restates 12-21 truth 1;
- 12-22 truth 4, which restates 12-21 truth 3;
- 12-22 truth 7, which restates 12-21 truth 7.

#### 12-22 (full three-level check)

| # | Truth (abridged) | Status | Evidence |
|---|-------|--------|----------|
| 1 | Holder-path naming needs this run's own entry: `GIT_REFLOG_ACTION` = `wsx init <pid hex>-<nanos hex>` on the commit child only via `Command::env`; exact id plus `<value>: chore(wsx): add workspace manifest`; no prefix, no count, no pre-commit read; all three naming sites gated | ✓ VERIFIED | Code: `commit.rs:209-211` passes `[(REFLOG_ACTION_VAR, ...)]` as the `set` of `run_with_input_within`. `apply.rs:69-74` has `reflog_action`, and `:482` builds the action as the first statement. `made_by_this_run` (`:691-709`) has one `head_log` read and an exact `any(id == commit && subject == expected)`. Gates: `Option<usize>` 0, `saturating_sub` 0, `head_log(` once outside the tests, `made_by_this_run(repo, git, holder, action` 3. No `set_var` in src (3 doc-comment mentions only). Binary: cr05 and linked2 above. IN-22 caveat to the operator (human item 1). |
| 2 | D-33 required test `branch_log_read_as_head_log_names_no_commit`: fixture and expected results as specified, including that `git log -g -n1 HEAD` is O after the run; RED on c10131c | ✓ VERIFIED | Passes alone. Its asserts include `refusal.commit() == None`, branch `refs/heads/other`, `committed`, no human line holding O, both tips, no `logs/HEAD`, `log -g -n 1 HEAD == O` and no wsx key (`apply.rs:1994-2019`). RED: `c4bc051` precedes `c5d6589`, and the RED diff against c10131c is `82 0 apply.rs` and `113 0 init.rs`. My cr05 run with the c10131c binary independently fails the same way. |
| 3 | linked2 through the binary in `init::linked_holder_without_reflogs_names_no_copied_commit`, with a no-hook control | ✓ VERIFIED | Passes alone. Precondition asserts at `init.rs:3354-3359`; run 1 asserts at `:3392-3409`. My linked2 binary repro: pre-fix names O, HEAD gives null, the control applies. IN-26 (warning): the test does not assert that the fallback engaged, but my post-run `git log -g -n1 HEAD` in the linked worktree printed O. |
| 4 | Literal precondition (logs off, no HEAD log file): only entries with this run's value name a commit; own commit named through the branch log (D-32 switch, D-28 move); no copy named; nothing named, kind kept, in each fail-safe case | ✓ VERIFIED | `holder_without_a_head_reflog_names_this_runs_commit` and `holder_commit_without_a_reflog_names_no_commit` pass alone. Binary: cr05 (copy not named), plus the fail-safe table (commit-msg, expired entry, unreadable log: null, kind kept). |
| 5 | Every D-28, D-32, 12-20 and 12-21 naming keeps its verdict, with in-process hooks and with real git hooks | ✓ VERIFIED | Each of these passes alone: the D-28 move, the D-32 window, detached, switch plus foreign move, hook-changed then switch, move plus rewriting hook, move then switch, committing hook, post-commit switch writes keys, pre-commit symref switch, harness `post_commit_switch_still_applies`, `rewriting_hook_blocks_the_config_write`, `post_commit_reset_to_a_copied_manifest_names_no_commit`, `reset_then_switch_...`, `reset_onto_a_copied_commit_...` and `contract::every_command_output_matches_its_schema`. |
| 6 | `head_log` doc states git's fallback and is pinned by `head_log_reads_the_branch_log_without_a_head_log`; `commit_only` takes the action and leaves wsx's environment unchanged | ✓ VERIFIED | Doc at `commit.rs:149-157` (`current branch's reflog` appears 2 times). Both support tests pass alone. IN-27 (info): the env-unchanged assertion cannot fail, since `Command::env` never touches the parent, but the truth itself holds by construction and through clippy's `set_var` ban. |
| 7 | docs/init.md matches the code: per-run value, exact subject, fallback to the branch the worktree is on, the fallback list without a caller's `GIT_REFLOG_ACTION`, D-33's consequences, WR-13's "a commit of init's moved shape" | ✓ VERIFIED (IN-22 warning) | All 4 negative and 6 positive docs gates, and all 6 preservation gates, print their expected values. `init_doc_names_every_refusal_kind` passes. Every docs claim matches a repro: the branch-log fallback (cr05, linked2), entries that only start with the value (the wr10 log shows them, commit null), the fallback list (failsafe table) and the precedence sentence (wr13: `workspace_moved`, commit null, HEAD not read). The consequences list matches D-33 as written. The mechanism accepts more than that list (IN-22). |
| 8 | IN-17 closed (no count window); ledger marks CR-05, WR-13 and IN-17 fixed; init.v1, SCHEMA_PINS, contract.rs and Cargo files unchanged from c10131c | ✓ VERIFIED | The ledger shows the 3 rows fixed. `open` is now 35 and `total` 48, because the post-12-22 review added IN-22..IN-27 (29+6, 42+6); the figures fit 12-22's 29/42. `git diff --name-only c10131c HEAD -- docs/json tests/harness/contract.rs Cargo.toml Cargo.lock` is empty. `schema_files_match_their_pins` passes. |
| 9 | 12-22 supersedes the listed 12-21 checks; every other 12-21 check holds | ✓ VERIFIED | `verify.artifacts` on 12-21 gives 9/9 and `verify.key-links` 5/5. On 12-22: 10/10 and 4/4. On 12-20: 6/7, where the only failure is `contains: "does not end in it"`, superseded by 12-21 truth 8. |

#### 12-21 truths the previous report failed (re-checked)

| # | Status | Evidence |
|---|--------|----------|
| 1 (= 12-20 truth 1, restated by 12-22 truth 1) | ✓ VERIFIED | cr05 and linked2 with the HEAD binary name no commit, while the c10131c binary names O. The positive namings stay (12-22 truth 5). IN-22 goes to the operator. |
| 3 (restated by 12-22 truth 4) | ✓ VERIFIED | Its literal precondition (cr05) names no commit and keeps `holder_switched`. A failed read names nothing (unreadable-log case). |
| 7 (restated by 12-22 truth 7) | ✓ VERIFIED | The fallback sentence now holds. The precedence sentence was reworded per WR-13 and matches the wr13 repro. |

#### 12-21 other truths and 12-20 (regression)

12-21 truths 2, 4, 5, 6 and 8, and 12-20 truths 2 to 8: their named tests passed alone in this run, where they gate
12-22 truth 5. Their artifacts and key links pass `verify.artifacts` and `verify.key-links`. 12-21 truth 6 (init.v1
`refusal.committed`) is carried, because the schema and pins are unchanged since c10131c. WR-15 and WR-16 are still
open in the ledger.

#### 12-01..12-19 (carried, regression check)

| Plan | Truths | Status | Evidence |
|------|--------|--------|----------|
| 12-08 | Two racing applies (`backstop`) | ? insufficient_spec | Unchanged. Human verification. |
| 12-15 | Any interleaving of switch and foreign commit ends in a refusal with no key (`backstop`) | ? insufficient_spec | Unchanged. Human verification. |
| 12-01..12-19 | Remaining 141 | ✓ VERIFIED (carried) | No file they cover changed except the four 12-22 files, and those changes are confined to the holder commit path. Full gate at HEAD: 1959 run, 1959 passed, 27 skipped. |

**Score:** 166/168 (4/4 SCs, 162/164 plan truths; 0 failed, 2 insufficient_spec; 0 present-but-behavior-unverified)

### Re-checked vs carried

- **Re-checked in full** (code read, named tests run alone, binary repro): all nine 12-22 truths, and 12-21 truths 1,
  3 and 7.
- **Re-checked by regression** (named tests run alone; artifact and key-link verbs): 12-21 truths 2, 4, 5 and 8, and
  12-20 truths 2 to 8.
- **Carried** (files unchanged or untouched paths, covered by the green full gate): 12-21 truth 6, the 141 non-backstop
  truths of 12-01..12-19, and roadmap SCs 1, 2 and 4. SC3 was re-checked through the control apply and the refusal
  repros.

### Prohibitions (judgment tier, non-authoritative verdicts, each flagged unverified-prohibition, human review recommended)

| Prohibition | LLM verdict |
|-------------|-------------|
| 12-22 P1 safety: never name a holder-path commit as init's without evidence this run created it; no entry written before the run, in whichever log git reads | Holds for every pre-run entry (cr05, linked2 and wr10 name nothing). Strained by IN-22: a commit a hook makes during the run with init's subject is named. In the same-second repro, that commit's id equals a pre-run object. |
| 12-22 P2 correctness: never state an unread cause, event or location | Holds on the CR-05 path. Strained by IN-22 (`init's commit <id> is on refs/heads/other2` for a hook's cherry-pick) and by WR-15 (carried). |
| 12-22 P3 compatibility: init.v1 unchanged | Holds. The diff against c10131c is empty, and the pins test passes. |
| 12-21 P1 / P2 | Previously violated by CR-05. Now the same verdicts as 12-22 P1 and P2. |
| 12-21 P3 | Holds. |

The 12-01..12-19 judgment prohibitions keep their earlier non-authoritative verdicts.

### Required Artifacts (12-22)

`verify.artifacts` gives 10/10 and `verify.key-links` 4/4, exit 0.

| Artifact | Status | Details |
|----------|--------|---------|
| src/git/commit.rs `"GIT_REFLOG_ACTION"` (commit_only's reflog_action) | ✓ VERIFIED | One non-comment literal in `REFLOG_ACTION_VAR`, used in `commit_only` and its test |
| src/git/commit.rs head_log doc `current branch's reflog` | ✓ VERIFIED | Doc rewritten; `head_log_reads_the_branch_log_without_a_head_log` pins it |
| src/init/apply.rs `fn reflog_action()` | ✓ VERIFIED | Called once in `apply_in_holder`; the binary logs `wsx init 2f9e25-18f31b532ed27b34: ...` |
| src/init/apply.rs `made_by_this_run(repo, git, holder, action` | ✓ VERIFIED | 3 call sites (step 1 Moved, `is_init_commit`, `is_changed_init_commit`) |
| src/init/apply.rs `fn branch_log_read_as_head_log_names_no_commit()` | ✓ VERIFIED | Passes |
| src/init/apply.rs `fn holder_without_a_head_reflog_names_this_runs_commit()` | ✓ VERIFIED | Passes |
| tests/harness/init.rs `fn linked_holder_without_reflogs_names_no_copied_commit()` | ✓ VERIFIED | Passes (IN-26 warning) |
| docs/init.md `a commit of init's moved shape`, `wsx init <id>: chore(wsx): add workspace manifest` | ✓ VERIFIED | 2 and 1 occurrences |
| 12-REVIEW-DISPOSITION.md `\| CR-05 \| critical \| fixed \|` | ✓ VERIFIED | Present |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| apply.rs | commit.rs | `commit_only(git, holder, MANIFEST, MESSAGE, &action)` sets the variable on that one child | ✓ WIRED (binary reflog subject carries the value) |
| apply.rs | apply.rs | `made_by_this_run(repo, git, holder, action, ...)` at all three naming sites | ✓ WIRED |
| apply.rs | commit.rs | `head_log(` only inside `made_by_this_run`, after the commit | ✓ WIRED (1 call outside the tests) |
| tests/harness/init.rs | apply.rs | built binary in a linked worktree with a real post-commit hook | ✓ WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| init.v1 `refusal.commit` for `holder_switched` after the commit | "init's commit" | `worktree_head`, gated by `is_init_commit` (exact per-run entry plus shape) | Yes: N is named in the failsafe control. A copy is never named through a pre-run entry (cr05, linked2, wr10). A hook-made commit with init's subject is named (IN-22) | ✓ FLOWING (IN-22 to operator) |
| init.v1 `refusal.committed` | git made init's commit in the holder | `Refusal::{HolderSwitched,WorkspaceMoved}.committed` | Yes: true in every post-commit repro | ✓ FLOWING |
| init.v1 `commit` on `applied` | init's verified commit | `ref_target(workspace_ref)` judged Verified | Yes: the ctl and linked2 no-hook runs name the new workspace tip | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| CR-05 matrix, both binaries | `bash /tmp/p12v4/scripts/run.sh {old,new} {ctl,wr10,cr05,cr05ctl}` | old: cr05 names O. new: every case names no foreign commit; ctl applies | ✓ PASS (failing control reproduces) |
| linked2, both binaries | `bash /tmp/p12v4/scripts/linked2.sh {old,new} {hook,nohook}` | old hook names O. new hook null; both no-hook runs apply; post-run fallback = O | ✓ PASS |
| Fail-safe list | `bash /tmp/p12v4/scripts/failsafe.sh new {named,cmsg,expire,unreadable}` | named = N; the other three are null with the kind kept | ✓ PASS |
| WR-13 docs sentence | `bash /tmp/p12v4/scripts/wr13.sh new` | `workspace_moved`, commit null, 0 keys; matches docs | ✓ PASS |
| IN-22 | `bash /tmp/p12v4/scripts/run.sh new in22` | `holder_switched` naming the hook's cherry-pick as init's commit on other2 | ⚠️ WARN (operator decision) |
| Post-commit amend | `run.sh new in22amend` | `applied` with the amended commit (Verified on the workspace branch) | ✓ PASS (informational) |
| 28 named tests (the 8 tests 12-22 adds or relies on, 15 positive controls, 3 contract tests, 2 head_log tests) | `scripts/check.sh test -E 'test(=…)'`, one per command, pinned nextest 0.9.148 | each exit 0, `1 test run: 1 passed, 1985 skipped` | ✓ PASS |
| Full gate | `scripts/check.sh all` at bc4ccc9, run once by this verifier, pinned nextest 0.9.148 | exit 0, `check.sh: all OK`, 1959 run, 1959 passed, 27 skipped | ✓ PASS |

The scripts and scratch repos under `/tmp/p12v4/` were removed after the run, so the commands above document the shape of each repro and cannot be rerun from those paths.

### Probe Execution

Step 7c: no `scripts/*/tests/probe-*.sh` exists, and 12-22 declares no probe. I did not re-run the INIT-04 evidence: it
reads the operator's real repositories, and 12-22 changed nothing on the preview path.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02, 12-12, 12-13 | ✓ SATISFIED | SC1. |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | ✓ SATISFIED | SC2. |
| INIT-03 | 12-04, 12-06..12-08, 12-10, 12-12..12-17, 12-20, 12-21, 12-22 | ✓ SATISFIED (operator items open) | SC3, and 12-21 and 12-22 truths all verified. Open: the WR-07 decision, the IN-22 decision and the two backstop truths. |
| INIT-04 | 12-09, 12-11, 12-19 | ✓ SATISFIED | SC4. |

The plans claim all four IDs. REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned. Its traceability
table still says "Gaps Found" for all four, which the orchestrator updates.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/init/apply.rs, docs/init.md | apply.rs 691-709; docs 244-245 | exact-subject gate accepts any commit a hook makes with init's subject during the run; docs list only "a hook that cherry-picks init's commit" | ⚠️ Warning | IN-22, reproduced through the binary. Operator decision (human item 1) |
| src/init/apply.rs, docs/init.md | apply.rs 63-74; docs 214-216 | "a value no earlier run can have logged" rests on pid plus wall-clock nanoseconds, with a 0 fallback | ℹ️ Info | IN-23. Accepted as T-12-72 in the 12-22 threat model |
| src/init/apply.rs | 640-647, 666-672 | steps 1 and 3 read HEAD's resolved log, not the workspace ref's own log | ℹ️ Info | IN-24. Under-names, never misnames; consistent with docs |
| docs/init.md, src/init/apply.rs | docs 234-236 | the run's action is never reported, so "find it with git reflog" has no discriminator | ℹ️ Info | IN-25 (next to WR-14) |
| tests/harness/init.rs | 3314-3411 | linked2 test lacks the post-run fallback assertion | ⚠️ Warning | IN-26. A git change could let it pass vacuously. My repro shows the fallback engages at git 2.56.1 |
| src/git/commit.rs | 736-740 | env-unchanged assertion cannot fail | ℹ️ Info | IN-27 (necessity) |
| src/init/apply.rs | made_by_this_run | three documented fail-safe cases (failed read, expired entry, subject-changing hook) have no in-repo regression test | ⚠️ Warning | Behaviour observed through the binary in this run; a future change could regress unnoticed |
| src/init/{apply,mod,report}.rs, schema | carried | WR-14, WR-15, WR-16, IN-18..IN-21, WR-09, WR-07 | ⚠️ Warning / ℹ️ Info | Carried; ledger open; out of 12-22's scope by [auto] decision |

None of TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` appears in `src/git/commit.rs`, `src/init/apply.rs`,
`tests/harness/init.rs` or `docs/init.md`.

### Advisory (New Scope, Unevidenced)

None. IN-22 is reproduced in files 12-22 modified, so it is evidenced. It is recorded as a warning and an operator
decision, not a blocker, because it fails no must-have as worded. The named commit is created during the run by the
user's own hook, and it carries the same change on the same base as the cherry-pick of init's commit that D-33
accepts. IN-23..IN-27 are read from the source and recorded as info or warning.

### Human Verification Required

1. **IN-22 (new): the scope of D-33's accepted consequence.** A hook that makes any commit with init's subject during
   the run gets it named as init's. Decide whether to widen D-33 and docs/init.md, or to narrow the gate.
2. **WR-07 policy decision**, carried. `--workspace main --apply` with no cached base-remote HEAD commits on main.
3. **12-08 race (backstop).** Two concurrent `--apply` runs give at most one accepted commit and one key write.
4. **12-15 interleavings (backstop).** Every switch and foreign-commit interleaving ends in a refusal with no key.
5. **Judgment prohibitions.** Confirm or reject the carried verdicts and the 12-21 and 12-22 verdicts above.
6. **Fifth in-place init.v1 edit.** Covered by the pending 12-13 phase-close confirmation.

### Gaps Summary

There are no gaps. CR-05's root cause, `git log -g HEAD` falling back to the current branch's reflog, still happens,
and the repros show it happening. It no longer matters: init's commit carries a per-run value that no pre-run entry in
any log can have. The pre-fix binary names the copy and the HEAD binary does not, in both the literal-precondition case
and the natural linked-worktree case. The docs now promise only what the code delivers. What remains is operator
judgment: IN-22, plus the five carried items.

---

_Verified: 2026-12-21T00:10:00Z_
_Verifier: Claude (gsd-verifier)_
