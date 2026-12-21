---
phase: 12-workspace-initialization
reviewed: 2026-12-21T14:28:35Z
depth: deep
files_reviewed: 8
files_reviewed_list:
  - docs/exit-codes.md
  - docs/init.md
  - src/exit.rs
  - src/git/commit.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/model/mod.rs
  - tests/harness/init.rs
findings:
  critical: 0
  warning: 2
  info: 4
  total: 6
  necessity: 0
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-21T14:28:35Z
**Depth:** deep
**Files Reviewed:** 8
**Status:** issues_found

## Summary

This is an incremental deep review of gap plan 12-23 (diff `2565c1b..HEAD` over the eight listed files, commits `1f48dbe` to `a1da937` plus docs `9551b61`). It replaces the 12-22 round's `12-REVIEW.md`. New IDs continue after CR-05, WR-16 and IN-27. Findings the ledger already tracks as open (WR-14, WR-15, WR-16, IN-18 to IN-20, IN-23, IN-25 and the rest) are not repeated.

I traced these call chains:
- `commit_manifest` → `run_id` → `apply_in_holder` / `commit_in` → `init_message` → `Repo::commit_only` / `Repo::commit_staged` → `Git::run_with_input_within` (now with an empty `set`).
- `settle_holder_commit` → `made_by_this_run` → `Repo::commit_message` → `Repo::history_read` (`--no-replace-objects`, `GIT_GRAFT_FILE`, `GIT_SHALLOW_FILE`), through `is_init_commit` and `is_changed_init_commit`.
- `resolve_init` → `refuse_protected` → `protected_set` / `remote` / `remote_default` / `Repo::exact_ref`, and `exit::classify` for the new kind.

**D-34 (IN-22) holds as implemented.** `cat-file commit` under `--no-replace-objects` returns the raw object. The first `\n\n` is the header/message boundary even for signed commits, because signature continuation lines start with a space. The line match is exact, and a failed read is false. No pre-run copy and no earlier run's commit can carry a line built from this run's pid and clock. No `set_var` was added, nothing prompts and no dependency changed.

**D-35 (WR-07) has a hole.** The new check reuses `remote_default`, which returns `None` for a *dangling* cached HEAD. When that dangling HEAD names the workspace branch itself, the "exists on the remote" condition is false by construction, so neither refusal fires. I reproduced this through the built binary (`target/debug/wsx`, built after `5dba42e`): `init --apply --workspace main` committed on `main` and wrote `wsx.sourceBranch=main`, while `refs/remotes/origin/HEAD` named `refs/remotes/origin/main` (WR-17). The refusal's advice can also be followed in a way that leaves the default branch unprotected (WR-18).

Ledger notes (not findings): 6a59bd3 deletes the code behind IN-21 (`unwrap_or(MESSAGE)` in `made_by_this_run`), but the ledger still shows it `open`, alongside the IN-24, IN-26 and IN-27 items the SUMMARY already lists. D-34 also raises the stakes of IN-23. The run id now persists in commit history and travels with pushes, where D-33's id lived only in a local reflog. A repeated `<pid>-0` (clock before the epoch, fixed container pid) would now match an earlier run's pushed commit.

## Warnings

### WR-17: D-35 never fires when the cached remote HEAD dangles at the workspace branch itself, so init commits on the branch the HEAD names as the default

**File:** `src/model/mod.rs:1233-1248` (with `remote_default`, `src/model/mod.rs:1364-1392`)
**Issue:** `remote_default` returns `Ok(None)` when `refs/remotes/<base>/HEAD` is symbolic but its target is absent. D-35 then requires `refs/remotes/<base>/<workspace branch>` to exist. When the dangling target *is* `refs/remotes/<base>/<workspace branch>`, that ref is absent by definition, so the check passes. `protected_set` excludes the branch for the same reason. The one positive piece of evidence init has, a cached HEAD naming the workspace branch as the remote's default, therefore produces no refusal. This breaks the plan's INIT-01 prohibition ("init never commits on, or writes keys for, a workspace branch it cannot rule out as the base remote's shared default branch").

Reproduced in a scratch repository with the built binary:
1. Clone a bare remote that has `main` (its HEAD) and `develop`.
2. Run `git remote set-head origin main` and then `git branch -r -d origin/main`, so `refs/remotes/origin/HEAD` is a symref to the missing `refs/remotes/origin/main`.
3. `wsx init --workspace main --push-remote origin` previews `ready`, exit 0.
4. `wsx init --apply ...` reports `applied`, commits `chore(wsx): add workspace manifest` on `main`, and sets `wsx.sourceBranch=main`.

The control, with `origin/main` present and no HEAD, refuses `workspace_may_be_default` as intended. The tests do not cover a dangling HEAD in either the model test or the harness test.
**Fix:** In `refuse_protected`, read the HEAD's one-level target directly and refuse when it names the workspace branch, whether or not the target exists. `protected_set` stays unchanged, as D-35 requires:
```rust
let head = [rung_prefix(Some(&base)).as_slice(), b"HEAD"].concat();
let full_ref = [rung_prefix(Some(&base)).as_slice(), &workspace.workspace_branch].concat();
let dangling_at_workspace =
    matches!(repo.exact_ref(git, &head)?, git::ExactRef::Symbolic(ref target) if *target == full_ref);
if dangling_at_workspace || repo.exact_ref(git, &full_ref)? != git::ExactRef::Absent {
    return Err(Error::WorkspaceMayBeDefault { /* ... */ });
}
```
Add a model test and a harness case: `set-head origin main`, `branch -r -d origin/main`, `--workspace main` → `workspace_may_be_default` (or `workspace_protected`), with nothing written.

### WR-18: The refusal advises "set wsx.protectedBranches" with no content, and any value clears it, including one that leaves the default branch unprotected

**File:** `src/model/mod.rs:528-538`; `docs/init.md:69-76`
**Issue:** The message says "Run git remote set-head {remote} --auto, or set wsx.protectedBranches, then run wsx init again". `refuse_protected` drops the D-35 rule as soon as the key is set to anything (`protected_branches(config)?.is_none()`). The key also *replaces* the default set (GUARD-05), so a value that omits the branch protects it nowhere. The harness test itself clears the refusal with `wsx.protectedBranches develop` and then previews `main` as `ready` (`tests/harness/init.rs` D-35 test, the `ready_preview(&lab, &main)` after the config write). A user who reads the advice as "acknowledge by setting the key" turns off protection for the very branch the refusal says may be the shared default, for both init and the commit guard. The refusal exists to prevent that outcome.
**Fix:** Make the second option say what the key must hold. For example: "or set wsx.protectedBranches to list the remote's default branch (it replaces the defaults, so list every branch to protect)". Make the same change in docs/init.md's D-35 paragraph. Optionally, leave set-head as the only advised path in the message and keep the key in the docs.

## Info

### IN-28: The D-35 message says `refs/remotes/<remote>/HEAD is not set` when it is set but dangling

**File:** `src/model/mod.rs:530-532`; `docs/init.md:70-71`
**Issue:** `remote_default` is `None` both for an absent HEAD and for a symbolic HEAD whose target is missing. The message hard-codes the first case. Reproduced: with `refs/remotes/origin/HEAD -> refs/remotes/origin/gone` (target deleted) and `--workspace main`, init prints "...because refs/remotes/origin/HEAD is not set...", but `git symbolic-ref refs/remotes/origin/HEAD` prints `refs/remotes/origin/gone`. The advised `set-head --auto` still repairs it, but the stated cause is false, and the project treats stated causes init did not check as findings (WR-11, IN-19).
**Fix:** Word it as "whose default branch is unknown (refs/remotes/{remote}/HEAD is missing or names no existing branch)", or carry an `absent`/`dangling` flag in the variant and word each case.

### IN-29: D-35 reads the remote HEAD a second time after `protected_set` read it, so a concurrent fetch can slip between the two reads

**File:** `src/model/mod.rs:1227-1235`
**Issue:** `protected_set(repo, git, &guard_config)` already calls `remote_default` for the base remote. The D-35 branch then calls `remote_default` again and acts on the second answer. Suppose a concurrent `git fetch` creates `refs/remotes/origin/HEAD -> origin/main` between the two reads, as git's default `followRemoteHEAD=create` does. The first read omits `main` from the set, and the second read sees a cached HEAD, so D-35 does not apply either. `--workspace main` then passes both checks. The window is narrow, but one fact is derived from two reads for no reason.
**Fix:** Read `remote_default` once in `refuse_protected` and decide both rules from that one value. For example, compute it before `protected_set` and check `workspace == default` alongside membership. Alternatively, have `protected_set` expose the default it read.

### IN-30: The docs say init "sets no environment variable for git", but the naming read sets two

**File:** `docs/init.md:233`; `src/init/apply.rs:493-495`
**Issue:** `made_by_this_run` → `Repo::commit_message` → `history_read` sets `GIT_GRAFT_FILE` and `GIT_SHALLOW_FILE` on its child (`src/git/merge.rs:478-484`). `exact_ref` sets the locale variable on every ref probe (`src/git/refs.rs:162-168`). The statements are meant to cover the commit child only, since `GIT_REFLOG_ACTION` is gone, but as written they are false for the very read that names the commit.
**Fix:** Scope both sentences: "init sets no environment variable on its commit child (no `GIT_REFLOG_ACTION`) and reads no reflog to name a commit."

### IN-31: `commit_message`'s doc credits grafts and the shallow file with a substitution they cannot make, and its `GitBadOutput` branch is untested

**File:** `src/git/commit.rs:141-181`, test `commit_message_reads_the_raw_message` (`src/git/commit.rs:574-618`)
**Issue:** `cat-file commit` prints the raw object. Grafts and the shallow file change only how parents are parsed during a revision walk, never the bytes `cat-file` prints. Only replace refs can "put another commit's message in its place", and the test proves only that case. Using `history_read` is harmless. The rationale is still inaccurate in a codebase whose docs are reviewed against behaviour. Separately, the "no blank line" → `Error::GitBadOutput` branch, which `made_by_this_run` turns into a fail-safe `false`, has no test. The zero-id case reaches the `GitFailed` branch instead.
**Fix:** Change the doc to "so no replace ref can put another commit's message in its place (grafts and the shallow file, also fenced, do not affect a raw object read)". Optionally, add a case that writes a commit object with no blank line via `git hash-object -t commit -w --literally` and asserts `GitBadOutput`.

---

_Reviewed: 2026-12-21T14:28:35Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
