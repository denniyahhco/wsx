---
phase: 12-workspace-initialization
reviewed: 2026-12-20T06:19:09Z
depth: deep
files_reviewed: 18
files_reviewed_list:
  - docs/exit-codes.md
  - docs/init.md
  - docs/json/init.v1.schema.json
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/exit.rs
  - src/git/commit.rs
  - src/git/reads.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/presets.rs
  - src/init/propose.rs
  - src/init/report.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/contract.rs
  - tests/harness/init.rs
  - tests/if02_scan.rs
findings:
  critical: 1
  warning: 7
  info: 10
  total: 18
  necessity: 0
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-20T06:19:09Z
**Depth:** deep
**Files Reviewed:** 18
**Status:** issues_found

## Summary

This is a deep re-review of the gap-closure round (plans 12-12 to 12-18, diff `f4f9247..HEAD`). It checks whether the fixes for CR-01, CR-02, CR-03, WR-01 and WR-05 close their findings, and whether D-29, D-30 and D-31 introduced new defects. It replaces the previous `12-REVIEW.md`. Finding IDs from that review keep their meaning. New findings start at CR-04, WR-07 and IN-08.

I checked the fixes with `target/debug/wsx`, rebuilt from HEAD, in throwaway repositories under `/tmp`. Scratch commits carry a `Co-Authored-By` trailer because the operator's command guard requires one. No source file was modified.

**How the previous findings stand:**
- **CR-01: closed.** Ancestry is read every time and errors propagate. With every upstream path declared, an unmerged workspace previews `not_ready`, gives `git merge origin/develop` as next, and `--apply` refuses `integration_not_merged` with no key written. Reproduced.
- **CR-02: closed.** A pre-commit hook that appends to `.wsx.conf` and exits 1 now gives `commit_failed` carrying the hook's stderr. The index and work tree are left clean. The same holds when the hook also runs `git add .wsx.conf`. Reproduced. Other error exits on the holder path still skip the undo (WR-09).
- **CR-03: closed for the default case.** `--workspace main` exits 4 with `workspace_protected` while `refs/remotes/origin/HEAD` exists. The protection disappears when that cached HEAD is absent (WR-07, reproduced).
- **WR-01: closed.** A `keys_missing` preview names an apply command.
- **WR-05: partly closed.** A switch before the commit is caught. A switch right after the commit, however, makes init name another branch's tip as "init's commit" and advise reverting it (CR-04, reproduced).
- **D-29, D-30, D-31:** implemented as decided, with tests and controls. The flagless `--apply` refuses `existing_manifest_unconfirmed`, and the warning names the adding commit. The IF-02 allowance is positional and narrow, and the controls exercise it.
- **Still open, as the ledger records:** WR-02, WR-03, WR-04, WR-06 and IN-01 to IN-05 are still present and are listed again below under their original IDs. IN-06 and IN-07 concern `docs/legacy-wsx.md` and `scripts/workspace/init-evidence.sh`, which are outside this round's file scope. They were not re-reviewed and stay open in the ledger.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-04: `holder_switched` after a successful commit names the wrong commit and tells the user to revert it on another branch

**File:** `src/init/apply.rs:552-566`
**Issue:** After `commit_only` succeeds, init reads the holder's HEAD symref and `worktree_head`. If HEAD no longer names the workspace branch, init refuses `HolderSwitched { branch: on, commit: Some(commit) }`. It never checks that `commit` is init's commit. When the switch happens after git has committed on the workspace branch, two things go wrong:
- `commit` is the tip of the branch switched to, which is someone else's commit.
- init's real, valid commit sits on the workspace branch and no key is written.

The refusal message says "init's commit <X> is on <branch>". The advice says "inspect <X> on <branch> and remove it (git revert, or git reset while it is unpublished)". Both point at a commit on a possibly shared branch that init never made. `refusal.commit` in the JSON carries the same wrong id for devflow.

Reproduced with a `post-commit` hook running `git switch -q develop`. A concurrent actor inside D-32's window has the same effect. Running `wsx init --apply --only notes.txt` exited 1 with:
`init's commit 38cb195... is on refs/heads/develop` and `to proceed: inspect 38cb195... on refs/heads/develop and remove it (git revert, or git reset ...)`.
`38cb195` is `develop`'s pre-existing root commit. init's commit `e77efe5 chore(wsx): add workspace manifest` was on `workspace/dev`. Following the advice would revert or reset a shared branch's commit. The detached-HEAD variant names whatever the detached HEAD points to.

There is no test for a switch after the commit landed on the workspace branch. `holder_switch_inside_the_window_names_the_branch_committed_to` only covers a commit that git actually made on the other branch.
**Fix:** First decide where init's commit went, then read HEAD. Name a commit only after verifying it is init's:
```rust
// After Ok(()) from commit_only:
let target = ref_target(repo, git, workspace_ref)?;
if let Some(target) = target.filter(|t| *t != tip) {
    // The workspace branch moved: judge that commit first, as today's tail does.
    return match verify_commit(repo, git, &tip, &target, &proposal)? {
        Verdict::Verified => { /* init's commit is on the workspace branch: write keys (the later switch is irrelevant) */ }
        Verdict::Moved => Ok(refused(report, Refusal::WorkspaceMoved { expected: tip, commit: Some(target) })),
        Verdict::Changed => Ok(refused(report, Refusal::HookChangedCommit { commit: target, on_branch: true })),
    };
}
// The workspace branch is still at `tip`: the commit went elsewhere.
let on = repo.head_branch(git, holder)?;
let head = repo.worktree_head(git, holder)?;
let ours = head != tip && repo.commit_parents(git, &head)?.len() == 1
    && verify_shape_adds_only_manifest(repo, git, &head, &proposal)?; // Verified-or-Moved shape vs its own parent
let named = ours.then_some(head);   // otherwise None plus the reflog advice
```
Add the failing control: inject `Stage::AfterHolderCommit` with `git switch -q develop` and no earlier switch. Expect `applied`, or at least a refusal whose `commit` is the workspace tip's new commit, and never `develop`'s tip.

## Warnings

### WR-02: The suggested next command repeats invalid declarations, so it still fails

**File:** `src/init/mod.rs:969-982`, `:1176-1189`
**Issue:** Still present. The no-manifest branch offers `next_command` when every unclassified path has a suggestion, without checking `invalid.is_empty()`, and copies every value flag, invalid ones included.
**Fix:** Offer a next init command only when `invalid.is_empty()`, or drop the invalid entries' flags from it.

### WR-03: Terminal control bytes reach stderr raw from `--manifest` lines and hook stderr

**File:** `src/init/report.rs:182-189`; `src/init/mod.rs:463-469`, `:586-589`
**Issue:** Still present, and now in one more place. Since 12-16, a declaring `--manifest` rerun on a manifest tip whose entries differ also sets `proposal`. The user's file is then printed through `String::from_utf8_lossy(line)` on that path too. `CommitFailed.stderr` (`bounded_stderr`) is still not passed through `safe_diagnostic`, although `Leftover::UndoFailed` now is (`apply.rs:628-630`).
**Fix:** As before: pass proposal lines, `Invalid.detail` and `bounded_stderr` output through `crate::cut::report::safe_diagnostic`, or C-quote lines that contain control bytes.

### WR-04: `--manifest` is read whole with no size limit, and a FIFO blocks

**File:** `src/cli/mod.rs:795`
**Issue:** Still present: `std::fs::read(path)` reads any path to its end.
**Fix:** Refuse anything that is not a regular file. Read at most `MAX_MANIFEST_BYTES + 1` bytes.

### WR-06: The preview's JSON drops the conflicting config records and every record's conflict reason

**File:** `src/init/report.rs:581-588` (`key_json`), `:591-604` (`record_json`)
**Issue:** Still present. `Key.records` and `KeyRecord.conflict` are printed in the human report but are not serialized.
**Fix:** As before: add `records` to `key` and `conflict` to `record`, and update the schema and contract test.

### WR-07: The protected-branch refusal disappears when the base remote has no cached HEAD; `--workspace main` commits on `main`

**File:** `src/model/mod.rs:1193-1210` (`refuse_protected`); `src/model/mod.rs:1262-1277` (`protected_set`)
**Issue:** CR-03's fix reuses `protected_set`. Without `wsx.protectedBranches`, that set is the integration branch plus `remote_default(base)`, and `remote_default` returns `None` when `refs/remotes/<base>/HEAD` is absent. The set then shrinks to the integration branch alone, without saying so. That ref is absent after `git remote set-head origin -d`, with `remote.<name>.followRemoteHEAD=never`, or on a remote added and not yet fetched by git 2.48 or newer. In those repositories init writes `main` again.

Reproduced in a clone with `main` and `develop` at the same commit. With `origin/HEAD` present, `wsx init --workspace main --apply` exits 4 (`workspace_protected`), so the control holds. After `git remote set-head origin -d`, the preview is `ready` with `next: wsx init --apply --workspace main`. The apply printed `applied: main has .wsx.conf at 5f7ad0e...`, exit 0. `git log main` showed `chore(wsx): add workspace manifest`, and `wsx.sourceBranch=main` was written. `refs/remotes/origin/main` existed throughout, so the branch is plainly shared. The guard has the same gap, but init is the one command that writes a branch through `update-ref` without any guard hook running.
**Fix:** Fail closed when the default member cannot be read. In `refuse_protected`, when `wsx.protectedBranches` is unset and `remote_default(base)` is `None`, refuse a workspace branch that `refs/remotes/<base>/<branch>` names when the base remote is not the push remote. Otherwise refuse with an error that tells the user to run `git remote set-head <base> --auto` or to set `wsx.protectedBranches`. Add the failing control: the same fixture with `origin/HEAD` deleted, expecting the refusal.

### WR-08: The merge command names `<remote>/<branch>` by short name, which a local branch or tag of that name overrides

**File:** `src/init/mod.rs:1147-1160` (`merge_command`, `merge_target`); used by `Refusal::IntegrationNotMerged` (`mod.rs:549-555`, `apply.rs:160-163`) and the advice (`report.rs`, `IntegrationNotMerged`)
**Issue:** init compares against `settings.integration.full_ref`, for example `refs/remotes/origin/develop`. The merge it tells the user to run is `git merge origin/develop`. git resolves a short name through `refs/tags/` and `refs/heads/` before `refs/remotes/`. D-03 explicitly allows a local branch named `origin/develop`, and a tag would do the same. The suggested merge then takes in another commit, or none.

Reproduced: with a local branch `origin/develop` at the workspace tip and `refs/remotes/origin/develop` ahead, the preview printed `next: git merge origin/develop`. `git rev-parse origin/develop` warned `refname 'origin/develop' is ambiguous` and resolved to the local branch (`6ff01b7`), not the remote ref (`b394e04`). Running the merge prints "Already up to date" and init stays `not_ready`. With no base remote, a tag named like the integration branch does the same.
**Fix:** Name the ref init compared: `shell_word(&settings.integration.full_ref)` gives `git merge refs/remotes/origin/develop`. Use the same value for `IntegrationNotMerged.integration`, or keep the short form only when `rev-parse --symbolic-full-name` (or a `list_refs` probe) shows it is unambiguous.

### WR-09: On the holder path, error exits between staging and the commit's verdict skip the undo and leave `.wsx.conf` staged

**File:** `src/init/apply.rs:496`, `:501`, `:550`, `:555-556`
**Issue:** CR-02's fix makes the undo infallible on `GitFailed`, but four other exits from `apply_in_holder` bypass it with `?` after init has created and staged `.wsx.conf`:
- `staged_blob(...)?` (`:496`)
- `head_branch(...)?` (`:501`)
- `Err(error) => return Err(error.into())` on any `commit_only` error that is not `GitFailed` (`:550`)
- the post-commit `head_branch` and `worktree_head` reads (`:555-556`)

`commit_only` runs under `MERGE_DEADLINE` (600 s), so a hook or a signing step that waits (for example gpg-agent waiting on pinentry) ends in a timeout error, not `GitFailed`. The run then exits 6. `.wsx.conf` is left staged and on disk, the next run refuses `worktree_manifest_exists`, and after a kill late in the commit the commit may already be on the branch, unverified. This is CR-02's outcome reached through other error variants.
**Fix:** Route every error after `stage_new_path` through `undo` before returning, while the workspace ref is still at `tip`. For a `commit_only` timeout, first read the ref: if it moved, verify the commit as the success path does. For example:
```rust
let fail = |error: git::Error| -> Result<Report, model::Error> {
    let _ = undo(repo, git, holder, workspace_ref, &tip, staged.as_ref(), &mine);
    Err(error.into())
};
```
Add an injected `Stage::InHolderWindow` failure test that expects no `.wsx.conf` in the index or on disk.

## Info

### IN-01: `config_conflict` can be raised with zero records

**File:** `src/init/apply.rs:200-202`
**Issue:** Still present: `if !records.is_empty() || !conflicting.is_empty()`.
**Fix:** As before.

### IN-02: Dead conditions

**File:** `src/init/apply.rs:98-101`
**Issue:** Partly fixed. The `!ready &&` in `mod.rs` is gone. The `_ => Ok(Ok(report))` arm in `apply` is still unreachable, as its own comment says.
**Fix:** Make it `unreachable!` with that comment, or match the reachable outcomes exhaustively.

### IN-03: init reimplements check's classification instead of calling it

**File:** `src/init/mod.rs:1100-1141` (`classify`)
**Issue:** Still present.
**Fix:** As before.

### IN-04: `apply` drops the preview's `wsx check` next step on `already_initialized`

**File:** `src/init/apply.rs:86`
**Issue:** Still present: `report.next = None` is unconditional.
**Fix:** As before.

### IN-05: The usage error quotes an already C-quoted value

**File:** `src/cli/mod.rs:482`, `:541`, `:644`, `:745`, `:898`, `:957`
**Issue:** Still present: `got '{}'` wraps `shown(value)`.
**Fix:** As before.

### IN-08: The exit-code tables omit this round's outcomes and usage errors

**File:** `docs/exit-codes.md:20`; `docs/init.md:331-332`
**Issue:** The `exit-codes.md` row for exit 1 still says init's `not_ready` means "unclassified paths, invalid declarations or a conflicting key". It leaves out an unmerged integration (CR-01) and declarations that differ from the tip's manifest (D-29). `init.md`'s exit-1 row omits the manifest difference. Its exit-2 row omits `--accept-existing-manifest` combined with a declaration flag, and the flag on a tip without a manifest (D-31), both of which the code (`cli/mod.rs:721-733`, `init/mod.rs:912-918`) and `init.md:246-252` make exit 2. devflow is built against these tables.
**Fix:** Add the two `not_ready` causes to both exit-1 rows and the two acceptance usage errors to `init.md`'s exit-2 row.

### IN-09: `Report.proposal` is documented as "when there is no manifest yet"

**File:** `src/init/mod.rs:646-647`
**Issue:** Since 12-16, `proposal` is also set on a manifest tip when a declaring run differs from the tip's manifest or has unparsable lines (`mod.rs:815-817`). The JSON consumer sees both `proposal` and `existing_manifest`.
**Fix:** Reword the doc comment, and say the same in the schema, which has no description for `proposal`.

### IN-10: `AGENTS` is `pub(crate)`, so the IF-02 allowance's names can reach any module

**File:** `src/init/presets.rs:55`
**Issue:** The scan allows `b".claude"` and `b".codex"` by position inside `const AGENTS` (`tests/if02_scan.rs:85-90`) and never checks who uses the constant. Only `presets.rs` uses it (`:48`, and its tests via `super::`), yet it is `pub(crate)`. Any module could build `.claude/...` paths from `presets::AGENTS` without adding a literal the scan would see. That is the run-time construction D-22 ruled out and D-30's "nowhere else" means to keep out.
**Fix:** Make it `const AGENTS` (private). Optionally have `if02_scan` also flag the identifier `AGENTS` outside `init/presets.rs`.

### IN-11: The acceptance command is offered on outcomes where it cannot succeed, and the merge on outcomes it cannot fix

**File:** `src/init/mod.rs:870-890`
**Issue:**
- With a conflicting key and no declaration flag, the preview is `not_ready`, yet the D-31 warning ends with "accept it with: wsx init --apply --base-ref develop --accept-existing-manifest". Running that refuses `config_conflict`. Reproduced.
- On a manifest tip, the merge replaces `next` on every outcome, including a preview refused for `existing_manifest_invalid` and a `manifest_differs` preview. Neither is fixed by merging. A refused preview thus carries a non-null `next`, while a refused apply never does.
**Fix:** Set `unconfirmed.accept` only when no key conflicts. Name the merge only on `keys_missing` and `already_initialized`.

### IN-12: The `holder_switched` refusal carries its branch and worktree only in prose

**File:** `src/init/report.rs:608-645` (`refusal_json`); `docs/json/init.v1.schema.json` (`refusal`)
**Issue:** `Refusal::HolderSwitched` holds `worktree`, `from` and `branch`, but the JSON refusal object has no member for any of them. A consumer has to parse `message` to learn which branch received init's commit. This is the same pattern as WR-06.
**Fix:** Add nullable `branch` and `worktree` members to the refusal object (or one `holder` object), filled for `holder_switched` and `workspace_checked_out`.

---

_Reviewed: 2026-12-20T06:19:09Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
