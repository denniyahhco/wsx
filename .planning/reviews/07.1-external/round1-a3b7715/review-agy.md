### 1. [critical] Reflog-based `carried_record` breaks on same-OID updates in both directions: deadlocks rollback override after an interrupted sync, and silently disables carry-over after any rewrite override

- **Citations:** [src/sync/mod.rs:445-464](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L445-L464), [src/sync/mod.rs:487-502](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L487-L502), [src/git/merge.rs:135-173](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L135-L173), [docs/sync.md:71-75](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/docs/sync.md#L71-L75), [src/sync/mod.rs:3953-3977](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L3953-L3977), [src/sync/mod.rs:4014-4069](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L4014-L4069)
- **Defect A — Printed override permanently fails to unblock a rollback after an interrupted sync:**
  1. Sync 1 merges `T0` and writes `refs/wsx/synced/<ws> = T0` via `update_ref_logged` (newest reflog subject = `RECORD_REASON`).
  2. Integration advances to `T1`. Sync 2 merges `T1` into `<ws>` and fails before writing the record (`record_not_written` or killed), leaving `refs/wsx/synced/<ws>` at `T0` with newest reflog subject `RECORD_REASON` and an unrecorded sync merge of `T1` on `<ws>`.
  3. Integration is rolled back to `T0`.
  4. `wsx sync` calls `carried_record`, sees `newest_log_subject == Some(RECORD_REASON)`, carries `T0 -> T1`, refuses `integration_rewritten` (`recorded: T1, tip: T0`), and prints `git update-ref refs/wsx/synced/<ws> <T0>`.
  5. Running that exact command (even with `-m`) appends **no** reflog entry because `refs/wsx/synced/<ws>` already holds `T0` (verified with `git update-ref`, and even noted in [src/git/merge.rs:142-143](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L142-L143): `"a write of the value already held appends none"`).
  6. Every subsequent `wsx sync` still reads `newest_log_subject == Some(RECORD_REASON)`, still carries `T0 -> T1`, and still refuses with the exact same non-working override command, contradicting `"A record written by the override above ... is judged as written"` ([docs/sync.md:72-74](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/docs/sync.md#L72-L74)).
- **Defect B — Carry-over stays silently disabled after a successful post-override sync merge:**
  1. After any rewrite override (`git update-ref refs/wsx/synced/<ws> <T2>`), the reflog's newest subject is `""`.
  2. Running `wsx sync` merges `T2` (`Outcome::Merged`), then skips `update_ref_logged` at [src/sync/mod.rs:445](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L445) because `previous_record.as_ref() != Some(&tip)` is false (and calling `update_ref_logged` with the same OID would still append no reflog entry). The newest reflog subject remains `""`.
  3. Integration advances `T2 -> T3`; the next `wsx sync` merges `T3` and fails with `record_not_written` (or is killed), leaving `refs/wsx/synced/<ws> = T2` with newest reflog subject `""`.
  4. Integration is rewritten from `T3` to `T4` (descending from `T2`).
  5. `wsx sync` sees `newest_log_subject == Some(b"") != Some(RECORD_REASON)`, skips carry-over, finds `T2` is an ancestor of `T4`, and **silently merges the rewritten lineage `T4` on top of the unrecorded `T3`**.
- **Test gap:** `override_after_an_interrupted_sync_merges` ([src/sync/mod.rs:3953-3977](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L3953-L3977)) only overrides to a *new* commit `t2 != t0`, and `override_to_an_ancestor_unblocks_sync` ([src/sync/mod.rs:4014-4028](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L4014-L4028)) only rolls back after a *recorded* `t1 != t0`. Neither tests same-OID override (`t0 -> t0`) or carry-over after a post-override merge.

---

### 2. [major] `MergeNotAborted` prints a self-contradictory message ("wsx ran git merge --abort ..., so it did not abort it") and skips aborting a proven own merge when `unmerged_paths` fails

- **Citations:** [src/git/mod.rs:519-531](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/mod.rs#L519-L531), [src/git/mod.rs:227-229](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/mod.rs#L227-L229), [src/sync/mod.rs:871-909](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L871-L909), [docs/sync.md:108](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/docs/sync.md#L108), [src/sync/mod.rs:1948-2034](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L1948-L2034)
- **Contradiction in error output:** `Display for git::Error::MergeNotAborted` ([src/git/mod.rs:521-526](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/mod.rs#L521-L526)) unconditionally writes `"wsx ran git merge --abort in {}, but {problem}, so that worktree may still be mid-merge; check it"`. When `failed_merge` wraps read failures elsewhere ([src/sync/mod.rs:873-878](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L873-L878) and [src/sync/mod.rs:893-899](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L893-L899)), the rendered stderr and `--json` `error.message` literally state:
  > `wsx ran git merge --abort in "/w", but wsx could not read what the merge left, so it did not abort it: ..., so that worktree may still be mid-merge; check it`
  and
  > `wsx ran git merge --abort in "/w", but wsx could not list the unmerged paths, so it did not abort the merge: ..., so that worktree may still be mid-merge; check it`
  claiming both that wsx ran `git merge --abort` and that wsx did not abort the merge in the same sentence. The variant doc at [src/git/mod.rs:227-229](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/mod.rs#L227-L229) also still claims `git merge --abort` ran.
- **Unnecessary failure to abort:** At [src/sync/mod.rs:890-909](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L890-L909), once `own && pending == Some(PendingOperation::Merge)` and `elsewhere == true`, wsx has already proven this run started the stopped merge in another worktree, and `abort_and_verify` runs unconditionally for both `MergeConflict` and `MergeNotCommitted`. Because `unmerged_paths` runs before `abort_and_verify`, a failure listing unmerged paths leaves the other worktree mid-merge without ever attempting `git merge --abort`.
- **Test gap:** `unmerged_listing_failure_elsewhere_is_merge_not_aborted`, `merge_head_read_failure_elsewhere_is_merge_not_aborted`, and `pending_operation_read_failure_elsewhere_is_merge_not_aborted` ([src/sync/mod.rs:1948-2034](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L1948-L2034)) only assert `problem.starts_with(...)` on the raw enum field instead of `err.to_string()`, so they missed the contradictory `Display` output.

---

### 3. [major] `wsx.sourceBranch` == `wsx.baseRef` bypasses `WorkspaceIsIntegration` when the tracking ref is absent, letting `wsx pre-push` exempt the integration branch

- **Citations:** [src/model/mod.rs:639-645](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/model/mod.rs#L639-L645), [src/model/mod.rs:196-201](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/model/mod.rs#L196-L201), [src/guard/mod.rs:133-163](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/guard/mod.rs#L133-L163), [src/guard/mod.rs:180-204](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/guard/mod.rs#L180-L204), [docs/sync.md:100](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/docs/sync.md#L100)
- **Trigger:** Local config sets both `wsx.sourceBranch = develop` and `wsx.baseRef = develop`, `origin` is configured, and `refs/remotes/origin/develop` does not exist yet (e.g. before the first fetch or pushing to a new/empty remote).
- **Behavior:**
  1. `model::build` calls `integration(...)` at [src/model/mod.rs:639](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/model/mod.rs#L639) before checking `integration.branch == branch` at line 640, so it returns `Err(Error::BaseRefMissing)`.
  2. `guard::run` catches `BaseRefMissing` via `err.is_missing_integration()` ([src/guard/mod.rs:141](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/guard/mod.rs#L141)), reads `model::destination` (`workspace_branch = develop, push_remote = Some(origin)`), and exempts a push of `refs/heads/develop` to `origin` ([src/guard/mod.rs:180-204](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/guard/mod.rs#L180-L204)).
  3. Because `checked.is_empty()` is true, `wsx pre-push` returns `Ok(Outcome::Checked(...))` (exit 0) and allows personal files to be pushed directly to `origin/develop`, defeating the exact guard-exemption protection documented on `WorkspaceIsIntegration` and contradicting [docs/sync.md:100](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/docs/sync.md#L100) (`"the pre-push guard refuses it when wsx.sourceBranch names it"`). In the same state, `wsx check` and `wsx sync` report `base_ref_missing` advising `git fetch origin`, which only then fails with `workspace_is_integration`.

---

### 4. [major] `CheckedOutTwice` ignores a worktree actively rebasing the workspace branch, allowing `wsx sync` to merge into a branch mid-rebase

- **Citations:** [src/sync/mod.rs:542-577](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L542-L577), [src/sync/mod.rs:599-621](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L599-L621)
- **Trigger (verified live with git):**
  1. Worktree 1 has `workspace/dev` checked out (clean).
  2. Worktree 2 checks out `workspace/dev` via `git worktree add --force wt2 workspace/dev`, then starts a rebase of `workspace/dev` (`git -C wt2 rebase ...`), which succeeds without any `--force` flag, detaches `wt2`'s `HEAD`, and writes `refs/heads/workspace/dev` to `wt2`'s `rebase-merge/head-name`.
  3. `holder_checks` ([src/sync/mod.rs:554-564](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L554-L564)) counts only entries with `entry.branch.as_deref() == Some(workspace_ref)` (`worktrees.len() == 1`), so `CheckedOutTwice` does not fire.
  4. `holder_of` ([src/sync/mod.rs:605-610](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L605-L610)) returns Worktree 1 immediately and never scans detached worktrees for `rebasing_branch`.
  5. `wsx sync` merges into `workspace/dev` in Worktree 1 while Worktree 2 is mid-rebase of `workspace/dev`; completing the rebase in Worktree 2 then moves `refs/heads/workspace/dev` onto the rebased commits, losing the sync merge.
- **Secondary edge case in the same check:** If one of the two worktrees holding `workspace_ref` has been deleted from disk (`prunable` or missing directory), `CheckedOutTwice` fires at [src/sync/mod.rs:559-564](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L559-L564) before the `StaleWorktree` check at line 571 and tells the user to `"switch all but one of them to another branch"`, which is impossible in a missing worktree (it needs `git worktree prune`).

---

### 5. [minor] `collides` over-matches an untracked nested repository that contains no colliding file

- **Citations:** [src/git/merge.rs:569-575](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L569-L575), [src/git/merge.rs:2514-2550](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L2514-L2550), [src/sync/report.rs:181-195](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/report.rs#L181-L195)
- **Trigger (verified live with `git merge --no-ff --no-edit --strategy=ort`):**
  1. `theirs` adds `sub/x.txt` and `other.txt`.
  2. The worktree has an untracked nested git repository `sub/` containing only `sub/y.txt` (no `sub/x.txt`), plus an untracked `other.txt`.
  3. On its own, `git merge` does **not** refuse `sub/` — it cleanly writes `sub/x.txt` alongside `sub/y.txt`. Here `git merge` exits 2 solely because of `other.txt`.
  4. `untracked_overwrites` runs `collides(b"sub/", b"sub/x.txt")` -> `true` (because stripping `/` treats `sub/` as colliding with every path under `sub/`), so wsx reports both `other.txt` and `sub/` as paths that would be overwritten and tells the user to `"Move or remove them"` ([src/sync/report.rs:190](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/report.rs#L190)).
- **Test gap:** `untracked_overwrites_lists_a_nested_repository_in_the_way` ([src/git/merge.rs:2541-2550](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L2541-L2550)) only tests `sub/` containing the colliding `x.txt`, never a nested repo `sub/` containing only an unrelated `y.txt`.

---

### 6. [minor] `newest_log_subject` omits `--encoding=none`, allowing `i18n.logOutputEncoding` to silently disable carry-over

- **Citations:** [src/git/merge.rs:144-166](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L144-L166), [src/git/merge.rs:248](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L248), [src/sync/mod.rs:495](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L495)
- **Trigger (verified live with git):** Unlike `newest_sync_merge` ([src/git/merge.rs:248](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/merge.rs#L248)), `newest_log_subject` invokes porcelain `git log -g` without `--encoding=none`. With `i18n.logOutputEncoding=UTF-16` configured, `git log -g -n 1 --no-color --no-show-signature --format=%gs` outputs UTF-16 bytes (`ff fe 77 00 ...`), which fail the raw UTF-8 byte comparison against `RECORD_REASON.as_bytes()` at [src/sync/mod.rs:495](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L495) and silently disable carry-over. Adding `--encoding=none` returns raw UTF-8 bytes even under `i18n.logOutputEncoding=UTF-16`.

---

### 7. [minor] `SymbolicRef` fix for a symbolic workspace branch destroys the workspace ref and leaves `wsx sync` failing with `workspace_branch_missing`

- **Citations:** [src/sync/mod.rs:290](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/sync/mod.rs#L290), [src/git/mod.rs:483-499](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/src/git/mod.rs#L483-L499), [docs/sync.md:105](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/docs/sync.md#L105)
- **Details:** Reusing `Error::SymbolicRef` for `&workspace_ref` prints `"Remove it, then run wsx sync again:\n\tgit update-ref --no-deref -d refs/heads/<workspace>"` (mirrored verbatim in [docs/sync.md:105](file:///tmp/claude-1000/s/129187422556/scratchpad/rev071/snapshot/docs/sync.md#L105)). While deleting an optional record or local integration ref allows `wsx sync` to succeed on the next run, deleting `refs/heads/<workspace>` causes the next `wsx sync` to fail with `workspace_branch_missing` (exit 4) — and if the workspace worktree's `HEAD` pointed to `refs/heads/<workspace>`, deleting it leaves that worktree on an unborn branch.

CITATIONS: 27
