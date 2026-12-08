---
phase: quick-261207-ses
plan: 01
status: complete
subsystem: sync, model, guard
tags: [sync, record, reflog, merge, guard, worktrees, review-fixes]
requires: [phase 07.1 at a3b7715]
provides:
  - bounded record reflog entry and a rewrite override that unblocks a record at the tip
  - merge ownership proven from MERGE_MSG, merge and merge-tree run with replace refs off
  - guard refuses wsx.baseRef equal to the workspace branch before any ref lookup
  - symbolic workspace branch advice that never deletes it; rebasing worktrees counted as holders
affects: [docs/sync.md]
tech-stack:
  added: []
  patterns: [git reflog write (git 2.52+) for a reflog entry without moving the ref]
key-files:
  created: []
  modified:
    - src/sync/mod.rs
    - src/sync/report.rs
    - src/git/merge.rs
    - src/git/mod.rs
    - src/git/worktrees.rs
    - src/model/mod.rs
    - src/guard/mod.rs
    - src/exit.rs
    - docs/sync.md
decisions:
  - "M1: sync's record reflog entry is RECORD_REASON + ' at <workspace tip>'; the carry-over searches sync merges past record and bound; a record already at the tip gets sync's entry via git reflog write; the override for that case is git reflog write <record> <tip> <tip> wsx-sync-override"
  - "M4: a stopped merge is sync's only when MERGE_HEAD names the tip and MERGE_MSG's first line is sync's message"
  - "m3: SymbolicRef carries a SymbolicFix (Delete for record and local integration branch, Keep or Repoint for the workspace branch)"
  - "m2: the dangling-symref check runs before the sync lock (a read only), not after it as the plan suggested"
metrics:
  completed: 2026-12-08
  tasks: 3
  findings: 11
actuals:
  tokens: 24800
  tasks: 3
  commits: 11
plan_head_before: a3b7715eae7cba8147e878f09ad2c377be4933cd
plan_head_after: 7215d43cd80e2a9845f51f1ff106dd88e020cffc
---

# Quick 261207-ses: Fix external review findings M1-M4, m1-m7 Summary

All eleven findings of the agy + codex review of `a3b7715` reproduced on git 2.56.1 and are fixed, each with its own attributed issue (#19-#29) and one `fix(07.1): ... (#N)` commit; `scripts/check.sh all` exits 0 on the final tree.

Every RED below was run alone with `scripts/check.sh test -E 'test(=<module::name>)'` (check.sh sets `--no-tests=fail`) before its fix and failed on the quoted assertion, not on a compile error.

## Task 1: record and reflog

### m7 (#19): reflog subject encoding -- reproduced, fixed in d26d9d1
- Test: `git::merge::tests::newest_log_subject_ignores_the_log_output_encoding`
- RED: `assertion left == right failed: the subject bytes as written; left: Some([255, 254, 114, 0, 49, 0]) right: Some([114, 49])` (UTF-16 re-encoding of `r1`).
- Fix: `--encoding=none` on the `newest_log_subject` argv, doc comment updated. No docs change (no user-visible text).

### M1 (#20): rewrite override deadlock -- fixed in 699a5b6
- `git reflog write` at MIN_GIT_VERSION 2.54: present. Evidence: git's own release notes, `RelNotes/2.52.0.adoc:350` ("\"git reflog write\" did not honor the configured user.name/email which has been corrected"), so the subcommand shipped by 2.52.0; host git 2.56.1 lists it in `git reflog -h`. MIN_GIT_VERSION unchanged. Not run in the pinned container: its image (`devcontainers/rust:2.1.3-1-trixie`) is not pulled on this host.
- Measured on 2.56.1 (scratch probe): `git reflog write <ref> <old> <new> <msg>` appends an entry without moving the ref and does not check `<old>`; it runs the reference-transaction hook with an empty ref list, so `reject_second_record_write` and `on_ref_transaction` (which grep for the record's name) see no extra prepare.
- **Mechanism:** sync's reflog entry is `wsx sync: record the merged integration commit at <bound>`, the bound being the workspace tip at the write (the merge commit after `Merged`, the fresh tip after `UpToDate`). `carried_record` turns the carry-over on only for sync's entry and searches sync merges past the record and the bound (`newest_sync_merge(.., bound)` adds `^<bound>`). The bare reason written by 07.1 runs keeps the old search (no bound); a bound that no longer peels to itself as a commit is dropped (searches past the record only). After every successful run the record is written with the bounded reason (`update_ref_logged`) or, when it already holds the tip and its newest entry is not a bounded sync entry, gets one via `Repo::reflog_write` (`mark_record`); a failure of either is `record_not_written`. The printed override is `git update-ref <record> <tip>` when the record names another commit, and `git reflog write <record> <tip> <tip> wsx-sync-override` when it already holds the tip.
- Tests (each runs the command the refusal's human rendering printed, via `sh -c`):
  - `sync::tests::printed_override_unblocks_a_rollback_to_the_recorded_tip`. RED: `assertion left == right failed: the run after the printed override; left: Refused(IntegrationRewritten { recorded: 13739f0.., tip: 0a7b992.. }) right: UpToDate`.
  - `sync::tests::sync_after_an_override_restores_the_carry_over`. RED: `the record's newest reflog subject after the sync: ""` (the planned later "merged instead of refused" point is not reached; the earlier assertion is the same defect, carry-over off).
  - `sync::tests::syncs_after_an_override_stay_unblocked`: guard test, passed before the fix. Negative control: mutating `carried_record` to pass `None` for the bound made it fail with `assertion left == right failed: the run after that; left: Refused(IntegrationRewritten { .. }) right: UpToDate`; restored.
  - `sync::report::tests::rewrite_refusal_with_the_record_at_the_tip_appends_a_reflog_entry` pins the second override form.
- Kept green unchanged: interrupted_sync_then_a_rewrite_is_refused, interrupted_sync_then_an_ordinary_advance_merges, override_after_an_interrupted_sync_merges, override_to_an_ancestor_unblocks_sync, override_to_an_ancestor_then_an_advance_merges, override_written_with_the_sync_reason_is_still_carried, record_without_a_log_is_judged_as_stored, both record_write_failure_* tests, rewrite_refusal_names_both_commits_and_the_override, rewrite_refusal_without_a_shell_word_prints_no_command.
- Docs: "The record" rewritten (both override forms, the bound, every successful sync re-marks the record); `integration_rewritten` and `record_not_written` rows updated.

## Task 2: merge path

### M3 (#21): merge_not_aborted message -- fixed in ed6fa89
- `MergeNotAborted` gained `aborted: bool`; Display says "wsx ran git merge --abort in X, but ..." or "wsx did not run git merge --abort in X, because ...", both ending `git -C <worktree> status`.
- RED (all three non-abort tests, asserting on `err.to_string()`): `wsx ran git merge --abort in <work>, but wsx could not read what the merge left, so it did not abort it: git rev-parse -q --verify MERGE_HEAD exited 128 ...` (merge_head_read_failure), the same for `rev-parse --absolute-git-dir` (pending_operation_read_failure) and `wsx ran git merge --abort in <work>, but wsx could not list the unmerged paths, so it did not abort the merge: ...` (unmerged_listing_failure).
- The three abort-ran tests (failed_abort_elsewhere, failed_check_after_the_abort, abort_that_leaves_another_tip) now also assert the "wsx ran" wording: guards, passing before and after. Display test `git::tests::merge_not_aborted_names_git_status` covers the not-run form.
- Docs: `merge_not_aborted` row quotes both forms.

### M4 (#22): merge ownership -- fixed in 9add401
- **Evidence:** own when `MERGE_HEAD` names the tip and the first line of `MERGE_MSG` (new `Repo::merge_message_head`) is exactly sync's message. Confirmed by tests, not only by reading git: own_conflict_elsewhere_is_aborted (conflict, via sync's argv), hook_refused_merge_is_aborted_in_sibling and failing_signer_merge_is_aborted_in_sibling (real sync runs) still abort, so git wrote `MERGE_MSG` with the `-m` line first in all three; the new test shows a merge refusing beside a pending one leaves the user's `MERGE_MSG`.
- Test `sync::tests::merge_refused_beside_a_user_merge_of_the_tip_is_left_alone`. RED: `left: Refused(MergeNotCommitted { aborted: true, stderr: "fatal: You have not concluded your merge (MERGE_HEAD exists)..." }) right: Refused(OperationInProgress { operation: Merge })`.
- `mid_merge_of_side` now merges with `git::merge_argv(SYNC_MESSAGE, side)`; `own_merge_is_judged_by_merge_head_not_by_exit_code` renamed `own_merge_is_judged_by_what_its_merge_left_not_by_exit_code`; `a_merge_wsx_did_not_start_is_never_aborted` kept as the user's-merge control.
- Docs: how sync knows the merge is its own (refused as `dirty_worktree`, the kind `OperationInProgress` maps to), and a Limits entry for the leftover cases (a hand merge with sync's exact message; a prepare-commit-msg hook rewriting `MERGE_MSG`).

### m1 (#23): replace refs mid-run -- fixed in 03cea39
- `merge_argv` and `merged_tree` start with `--no-replace-objects` (an argv option, so nothing to prove about env vars reaching a sibling worktree).
- Test `sync::tests::replace_ref_written_during_the_fetch_does_not_change_the_merge` (replace ref written by the `during_fetch` wrapper). RED: the `b.txt` assertion failed with the merged tree listing `.wsx.conf a.txt notes/todo.md replaced.txt`.
- `own_merge_aborted_elsewhere_before_its_judgement_is_git_failure` now compares the whole argv with `git::merge_argv(..)` instead of `argv[0] == "merge"`.
- Docs: Limits entry "Replace refs" (hooks see `GIT_NO_REPLACE_OBJECTS=1`).

### m4 (#24): untracked refusal wording -- fixed in aa45f48
- New sentence: "Move or remove them, then run wsx sync again; git left them as they were and did not move `<workspace>`, so nothing was merged." Both claims are what `untouched` checks (the untracked file's content and the workspace branch).
- RED `sync::report::tests::untracked_refusal_lists_the_paths_and_git_said`: left held "git refused before changing anything, so nothing was merged.", right the new sentence.
- Docs: the row's two places; `rg 'git refused before changing anything' docs/sync.md` finds nothing.

### m6 (#25): nested repositories -- reproduced, fixed in 2b106b9
- Premise test `sync::tests::untracked_nested_repository_holding_no_written_path_is_merged_into` passed at the unfixed code: with only `sub/new.txt` incoming and `sub/` an untracked nested repository lacking it, git merged and wrote `sub/new.txt`. So m6 is reproducible and the operator's "not reproduced" fallback was not needed.
- Test `sync::tests::untracked_nested_repository_holding_no_written_path_is_not_listed` (`top.txt` instead of the plan's `a.txt`, which the fixture already tracks). RED: `left: ["sub/", "top.txt"] right: ["top.txt"]`.
- Rule: a nested entry collides when the merge writes its own path, when it lies under a path the merge writes as a file, or when a path written under it is already on disk (`lstat`; any error but ENOENT counts as present). `collides` takes the `on_disk` predicate; unit tests added for both directions. `untracked_file_in_a_nested_repository_is_refused` stays green.
- Docs: the untracked row says when a nested repository is listed.

## Task 3: model, guard and worktrees

### M2 (#26): guard bypass -- fixed in ed15c99
- `model::build` compares a configured `wsx.baseRef` with the workspace branch before `integration()` looks the ref up, raising `WorkspaceIsIntegration` with the rung's full ref.
- RED `guard::tests::workspace_branch_equal_to_a_missing_base_ref_refuses_the_push`: `guard: expected Err(workspace_is_integration), got Checked(Report { .. status: Workspace .. })`. The push is only exempt with the push remote's saved URL, so the test passes `remote.origin.url` (with `b""` the guard already refused as `base_ref_missing`, which is not the bypass). RED `model::tests::workspace_branch_equal_to_a_missing_base_ref_is_an_error`: kind `base_ref_missing`.
- Neighbours green: workspace_branch_equal_to_the_integration_branch_refuses_the_push, inferred_..._is_not_configured (guard) and the model equality tests.
- Docs: `workspace_is_integration` row says the guard refuses it whether or not the integration ref exists.

### m2 (#27): dangling symbolic workspace branch -- fixed in b9b4453
- `sync::run` maps a `WorkspaceBranchMissing` from model resolution to `symbolic_ref` when `refs/heads/<branch>` is a symbolic ref; anything else returns the original error. This read runs before the sync lock (it moves nothing), not after it as the plan suggested: with no model there is no report for a `sync_in_progress` refusal.
- RED `sync::tests::dangling_symbolic_workspace_branch_is_refused`: `left: "workspace_branch_missing" right: "symbolic_ref"`. Control `sync::tests::missing_workspace_branch_is_not_a_symbolic_ref` (a deleted branch stays `workspace_branch_missing`).
- Docs: `symbolic_ref` row says "dangling or not". docs/exit-codes.md already named a symbolic workspace branch under class 5; no change.

### m3 (#28): symbolic_ref advice -- fixed in 2cf08aa
- `SymbolicRef` carries `fix: SymbolicFix`: `Delete` for the record and the local integration branch (unchanged advice); `Keep` for a workspace branch whose target holds a commit (`git update-ref --no-deref <workspace ref> <target>`); `Repoint` for a dangling one (`git update-ref --no-deref <workspace ref> <commit>`, never a delete).
- RED `sync::tests::symbolic_workspace_branch_advice_keeps_the_branch`: `the advice "git update-ref --no-deref -d refs/heads/workspace/dev" removed the workspace branch`. After the fix the printed advice, run as printed, leaves a regular branch at the target's commit (`git symbolic-ref -q` exits 1) and the next sync succeeds, which verifies `update-ref --no-deref <ref> <target>` against git.
- Docs: `symbolic_ref` row quotes the three advice forms.

### m5 (#29): second holders -- fixed in 7215d43
- `holder_checks` counts entries on the branch plus detached entries rebasing it (`is_rebasing`, shared with `holder_of`); a prunable or missing holder is `stale_worktree` first; more than one live holder is `checked_out_twice`.
- RED `sync::tests::workspace_branch_rebased_in_another_worktree_is_checked_out_twice`: `sync returned Ok: Merged { commit: 9d6a7d1.. }`. RED `sync::tests::stale_second_holder_is_stale_worktree`: `left: "checked_out_twice" right: "stale_worktree"`.
- Neighbours green: workspace_branch_checked_out_twice_is_an_error, missing_holder_is_stale_worktree, locked_holder_whose_directory_is_gone_is_stale_worktree, locked_detached_worktree_whose_directory_is_gone_is_passed_over, integration_branch_being_rebased_is_not_moved.
- Docs: `stale_worktree` and `checked_out_twice` rows.

## Deviations from Plan

1. **[Rule 1 - commit hygiene] Reworded one subject.** The m2 commit subject was 81 characters (limit 72). The local, unpushed commit and the two after it were rewritten with a non-interactive rebase to shorten the subject; the final tree is byte-identical to the one `check.sh all` gated (`git diff --quiet 96f0683 HEAD`).
2. **m2 check before the lock** (see m2 above): a read-only check, since without a model there is no report to refuse `sync_in_progress` with.
3. **M2 guard test passes the saved push URL**: needed to reach the exemption the finding describes.
4. **m6 test path `top.txt`** instead of `a.txt`, which `workspace_repo` already tracks.
5. `ObjectId::from_hex` became `pub(crate)` so `sync_entry` can parse the bound.

## Verification

- `scripts/check.sh all` (fmt, clippy `-D warnings`, the full nextest suite): exit 0 after Task 1, after Task 2, and on the final tree (1316 tests run, 1316 passed, 42 skipped).
- `git log --format=%s a3b7715..HEAD | rg -c '^fix\(07\.1\): .*\(#[0-9]+\)$'` prints 11; every subject is at most 72 characters; all 11 commits carry `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- `gh issue view` on #19-#29: each body has `## Attribution`.
- No change to bin/wsx, tests/sandbox.sh, Cargo.toml or Cargo.lock; no `set_var`/`remove_var` added.
- `graphify update .` exit 0 ("none of the 489 scanned files differ from the last build").
- Scratch: `target/quick-261207-ses/` (issue bodies, probe script and repo, logs, a backup used for the M1 mutation) removed and confirmed gone; no PIDs were left running. The tests' own `target/tmp/git-unit-*` dirs for the new tests are gone (none match).

## M4 gap fix

The verifier found that the M4 fix still aborted the user's merge when the user had merged the same tip with sync's exact message (`git merge --no-ff -m "<sync message>"`) and then resolved and staged it. In that case `MERGE_HEAD` and `MERGE_MSG` look exactly like sync's own merge. The operator chose to fix it. Commit 094530b `fix(07.1): leave a merge alone when sync's merge refused to start (#22)`.

- Test `sync::tests::merge_refused_beside_a_user_merge_with_the_sync_message_is_left_alone` runs sync's real merge from the sibling `w2` with `LC_ALL=de_DE.UTF-8` in the environment. RED, run alone with the one-test gate: `assertion left == right failed: the user's merge was not left alone; left: Refused(MergeNotCommitted { aborted: true, stderr: "Schwerwiegend: Sie haben Ihren Merge nicht abgeschlossen (MERGE_HEAD existiert). ..." }) right: Refused(OperationInProgress { operation: Merge })`.
- **Mechanism (stderr in the C locale):** `Repo::merge_in` runs the merge child with `LC_ALL=C`, set only on that child. `failed_merge` takes a stopped merge as sync's only if the child did not refuse to start, `MERGE_HEAD` names the tip, and the first line of `MERGE_MSG` is sync's message. "Refused to start" means exit 128 with `fatal: You have not concluded your merge (MERGE_HEAD exists).` in stderr (`git::MERGE_REFUSED_TO_START`, measured on 2.56.1).
  - Why stderr and not the exit code alone: a failing signer also exits 128.
  - Why `LC_ALL=C`: I found no signal that does not depend on the message text. The refusal writes nothing, and the user's merge leaves the same files.
  - Why this is fail-safe: hooks run only once a merge has started, so a false match can only make sync's own merge count as the user's, and then sync aborts nothing.
- **Negative control:** with the `LC_ALL=C` entry removed from `merge_in`, the new test failed again with the same German-stderr assertion, so the locale setting is what makes the match work. The entry was then restored.
- Still green: merge_refused_beside_a_user_merge_of_the_tip_is_left_alone, a_merge_wsx_did_not_start_is_never_aborted, own_conflict_elsewhere_is_aborted, own_merge_is_judged_by_what_its_merge_left_not_by_exit_code, hook_refused_merge_is_{aborted_in_sibling,left_in_own_worktree}, failing_signer_merge_is_{aborted_in_sibling,left_in_own_worktree}, own_merge_aborted_elsewhere_before_its_judgement_is_git_failure.
- Docs: the "sync aborts only a merge it started" paragraph now states the three conditions and the C locale. In Limits, the same-message hand-merge case is replaced by the git-wording dependency (a git that words the refusal differently falls back to the `MERGE_HEAD`/`MERGE_MSG` rule), and a new "Locale" entry says git's output is in English and hooks inherit `LC_ALL=C`.
- Gate: `scripts/check.sh all && git commit`, so check.sh exited 0 (1317 tests run, all passed, 42 skipped). `graphify update .` exited 0. Scratch logs and the mutation backup in `target/` were removed.

## Self-Check: PASSED
- All 9 modified files exist; all 11 commits (d26d9d1 699a5b6 ed6fa89 9add401 03cea39 aa45f48 2b106b9 ed15c99 b9b4453 2cf08aa 7215d43) are ancestors of HEAD.
