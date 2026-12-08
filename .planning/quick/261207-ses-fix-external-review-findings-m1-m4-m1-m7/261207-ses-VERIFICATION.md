---
phase: quick-261207-ses
verified: 2026-12-08T04:10:00Z
status: passed
score: 12/12 must-haves verified
covered_files:
  - ".planning/quick/261207-ses-fix-external-review-findings-m1-m4-m1-m7/261207-ses-PLAN.md"
  - ".planning/quick/261207-ses-fix-external-review-findings-m1-m4-m1-m7/261207-ses-SUMMARY.md"
  - "docs/exit-codes.md"
  - "docs/sync.md"
  - "src/exit.rs"
  - "src/git/merge.rs"
  - "src/git/mod.rs"
  - "src/git/worktrees.rs"
  - "src/guard/mod.rs"
  - "src/model/mod.rs"
  - "src/sync/mod.rs"
  - "src/sync/report.rs"
covered_digest: "v4:sha256:ffc14eb0522c44a091117f4283cdf47625e393f2ef96c58ffc9cdeb85a2463c0"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 11/12
  gaps_closed:
    - "M4: sync aborts, or reports as its own, only a merge its own git merge child is proven to have started; a user's merge of the same tip that sync's merge refused beside keeps MERGE_HEAD and its staged resolution"
  gaps_remaining: []
  regressions: []
---

# Quick 261207-ses: Fix external review findings M1-M4, m1-m7 Verification Report

**Goal:** fix all 11 external review findings of a3b7715, each with a failing test first, a fix, and
docs updates; commits scoped (07.1); `scripts/check.sh all` exits 0.
**Verified:** 2026-12-08 (initial at 7215d43, re-verified at 094530b)
**Status:** passed
**Re-verification:** Yes, after the M4 gap-closure commit 094530b

## Re-verification (094530b)

The fix runs sync's `git merge` child with `LC_ALL=C` and treats exit 128 plus
`fatal: You have not concluded your merge (MERGE_HEAD exists).` as "sync's merge never started";
ownership then also needs MERGE_HEAD == tip and MERGE_MSG's first line == sync's message
(`refused_to_start`, `failed_merge` in src/sync/mod.rs). A false match can only make sync's own
stopped merge count as the user's, which aborts nothing.

| Check | How | Result |
|---|---|---|
| 1. Same-message reproduction | `merge_refused_beside_a_user_merge_with_the_sync_message_is_left_alone` (the verifier's reproduction plus an `LC_ALL=de_DE.UTF-8` parent env), run at HEAD | passes: operation_in_progress, MERGE_HEAD kept, staged `resolved` kept |
| 1a. Control: ownership check removed | scratch copy, `!refused_to_start(output) &&` deleted | fails: `MergeNotCommitted { aborted: true, .. }` vs `OperationInProgress` |
| 1b. Control: `LC_ALL=C` removed from the merge child | scratch copy | fails the same way; git's stderr was German ("Schwerwiegend: Sie haben Ihren Merge nicht abgeschlossen ..."), so the locale part of the test has teeth on this host |
| 2. Sync's own merges still aborted | `hook_refused_merge_is_aborted_in_sibling`, `failing_signer_merge_is_aborted_in_sibling` (real sync runs) at HEAD; plus a verifier scratch test running the real `merge()` from the sibling into a conflict | all pass; the conflict test got `MergeConflict { paths: [notes/todo.md], aborted: true }`, nothing pending, workspace/dev unmoved |
| 3. Docs | docs/sync.md:35-43 and Limits "Whose merge", "Locale" | true: the line-35 promise now holds apart from the stated limit (a git version that words the refusal differently falls back to the MERGE_HEAD/MERGE_MSG checks; a prepare-commit-msg hook rewriting MERGE_MSG only aborts less); the die text matches git's `builtin/merge.c` in both advice forms, since it is matched as a substring |
| 4. Gate | `scripts/check.sh all` at 094530b, gated on exit code | exit 0; 1317 run, 1317 passed, 42 skipped |

Note (not a gap): the committed own-conflict tests feed `failed_merge` a synthesized output with
empty stderr; only the verifier's scratch test ran a real conflict from the sibling. The hook and
signer tests cover the real child for the stopped-merge paths.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | M1: printed override unblocks case (a); every successful sync leaves sync's own entry newest; later syncs stay up to date | VERIFIED | `printed_override_unblocks_a_rollback_to_the_recorded_tip` runs the exact printed command for case (a) and gets UpToDate twice. Verifier scratch test (initial pass): override subject `wsx-sync-override` (control), then sync's bounded subject after the next sync, record unmoved. `sync_after_an_override_restores_the_carry_over` pins the carry-over coming back. |
| 2 | M2: guard refuses `wsx.sourceBranch == wsx.baseRef` with the tracking ref absent (exit 4) | VERIFIED | Fix reverted in scratch: guard and model tests RED on the intended assertions; green at HEAD. |
| 3 | M3: every merge_not_aborted message says truthfully whether wsx ran git merge --abort | VERIFIED | Display branches on `aborted`; forced "ran" form in scratch turns `merge_head_read_failure_elsewhere_is_merge_not_aborted` RED. |
| 4 | M4: only a merge sync's own child is proven to have started is aborted or reported as sync's | VERIFIED | See Re-verification above. |
| 5 | m1: replace ref written mid-run does not change the merge | VERIFIED | `--no-replace-objects` on merge and merge-tree; test green. |
| 6 | m2: dangling symbolic workspace branch is symbolic_ref (exit 5) | VERIFIED | test and control green. |
| 7 | m3: workspace-branch symref advice never deletes; run as printed leaves a regular branch | VERIFIED | `symbolic_workspace_branch_advice_keeps_the_branch` runs it as printed. |
| 8 | m4: untracked refusal claims only what git left unchanged | VERIFIED | report.rs sentence and docs agree; old sentence gone. |
| 9 | m5: rebasing worktree counts as holder; stale second holder is stale_worktree | VERIFIED | both new tests green. |
| 10 | m6: nested repo listed only when git would refuse because of it | VERIFIED | premise and listing tests green. |
| 11 | m7: i18n.logOutputEncoding does not change the subject read | VERIFIED | `--encoding=none`; test green (RED not re-run by the verifier). |
| 12 | check.sh all exits 0; docs agree with Display strings and exit codes | VERIFIED | exit 0 at 094530b; doc rows match the Display strings; docs/exit-codes.md classes still correct. |

**Score:** 12/12 truths verified (0 present, behavior-unverified)

### Anti-Patterns Found

None. Commits: 11 `fix(07.1): ... (#19-#29)` plus 094530b `fix(07.1): ... (#22)`, each with
`Co-Authored-By: Claude Opus 5.5`.

### Gaps Summary

None. Scratch copies used for the controls were removed.

---

_Verified: 2026-12-08_
_Verifier: Claude (gsd-verifier)_
