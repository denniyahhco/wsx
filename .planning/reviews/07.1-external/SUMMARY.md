# Phase 07.1 external code review

## Round 1 — a3b7715 (lanes: agy gemini-4-neon-high, codex gpt-6.2-sol; pi SKIPPED, DeepSeek peak hours)
4 major (M1 rollback override deadlock / carry-over, M2 guard bypass with sourceBranch==baseRef and missing tracking ref, M3 contradictory merge_not_aborted message, M4 sync aborts a user's merge) and 7 minor (m1-m7). All verified against source. Operator: fix all in this round. Fixed as wsx issues #19-#29, commits d26d9d1..094530b.

## Round 2 — 2d8b64f (lanes: agy completed; codex DROPPED: provider flagged the content as cybersecurity risk after 105k tokens, no review; pi SKIPPED, DeepSeek peak hours)
Verified against source by reading code (not re-run):
- Confirmed: diff-tree in untracked_overwrites and git status (STATUS_ARGS) run without --no-replace-objects; docs/sync.md says a replace ref written during the run changes nothing (m1 partly fixed).
- Confirmed: a failed unmerged_paths listing elsewhere returns merge_not_aborted before abort_and_verify although ownership is proven.
- Confirmed: after refused_to_start, a failed pending_operation read elsewhere is still merge_not_aborted.
- Confirmed by structure: merge_message_head now precedes pending_operation, so pending_operation_read_failure_elsewhere_is_merge_not_aborted fails inside merge_message_head and no longer tests pending_operation.
- Not re-run by me (agy reports live reproduction): symlinked directory inside an untracked nested repo gives git_failed instead of untracked_would_be_overwritten; symbolic workspace ref to an annotated tag prints a failing fix command; symbolic ref to a blob or a branch without .wsx.conf gives manifest errors instead of symbolic_ref.

## Round 3 — e824ff3 (lanes: agy gemini-4-neon-high, codex gpt-6.2-sol; both completed; pi not run)
Round-2 findings: all seven filed as #30-#36 with Attribution, a test commit before each fix (#31 is test-only); GSD verification passed.
Verified against source by reading (lanes report live reproduction; not re-run by me):
- Confirmed (agy critical, codex major): Repo::merge_abort runs `git merge --abort` without --no-replace-objects; a replace ref of the workspace tip written mid-run makes the abort stage the replacement's files while abort_and_verify passes and sync reports a clean abort.
- Confirmed (agy critical): newest_log_subject (git log -g) and update_ref_argv omit --no-replace-objects; a blob replace ref of the recorded commit skips the rewrite carry-over (a rewritten integration branch merges), and one of the fetched tip fails the fast-forward.
- Confirmed (agy major, codex minor): failed_merge maps a failed pending_operation read to merge_not_aborted whenever git's refusal is not the exit-128 MERGE_HEAD diagnostic (untracked-file refusal exit 2, a cherry-pick/revert beside it, or a user's merge).
- Confirmed (agy minor, codex minor): symbolic_target runs `git symbolic-ref -q` without --no-recurse, so a symref cycle is git_failed/6, not symbolic_ref/5. Codex also: a workspace symref with a missing wsx.baseRef is base_ref_missing/4 (resolve fails before the symbolic check).
- Not verified by me (codex, reproduced): a dangling symlink under an untracked nested repo, ignored by the outer repo, is reported as in the way; the abort-timing test still passes with the original injection timing.
