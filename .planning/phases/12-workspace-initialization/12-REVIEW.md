---
phase: 12-workspace-initialization
reviewed: 2026-12-21T17:06:44Z
depth: deep
files_reviewed: 5
files_reviewed_list:
  - docs/init.md
  - src/exit.rs
  - src/init/apply.rs
  - src/model/mod.rs
  - tests/harness/init.rs
findings:
  critical: 0
  warning: 1
  info: 2
  total: 3
  necessity: 0
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-21T17:06:44Z
**Depth:** deep
**Files Reviewed:** 5
**Status:** issues_found

## Summary

This is an incremental deep review of quick task 261221-g11 / decision D-36. It covers the diff `2e317cb..HEAD` over the five listed files: fix commits `28b460c` (refusal) and `cc4e93c` (random run id), with their tests `7f4d0b8` and `9384cd8` and docs `6f5a73e`. It replaces the 12-23 round's `12-REVIEW.md`. New IDs continue after WR-18 and IN-31. Findings the disposition ledger already tracks as open are not repeated.

I traced these call chains:
- `resolve_init` → `refuse_protected` → `protected_set` / `protected_branches` / `remote` / `remote_default` / `Repo::exact_ref`, which runs `show-ref --exists` and then `symbolic-ref --no-recurse`. A dangling symref therefore reads as `Symbolic(target)`, not `Absent`, and the new `named_by_head` test depends on that. The chain continues to `exit::classify`, where `WorkspaceMayBeDefault { .. }` stays kind `workspace_may_be_default`.
- `apply` → `commit_manifest` → `run_id` → `random_source`, then `?` into `model::Error::Git(git::Error::Io)` → `exit::classify` (`io`, exit 6, as documented). `run_id` runs before `sweep_leftovers`, `holder` and `TempWorktree::create`, so nothing is written when it fails. Only the `Outcome::Ready` path reads the id. `KeysMissing` makes no commit and needs none.
- `made_by_this_run` / `run_line` / `init_message`: an exact line match. An id in the old `<pid>-<nanos>` format can never equal a 32-hex id, and no code or doc parses the id's shape. A repo-wide search for "process id", "nanosecond" and "clock" found no stale description.

I ran these named tests through `scripts/check.sh test -E 'test(=…)'`, one per command, and all four passed: `model::tests::resolve_init_refuses_a_workspace_branch_a_dangling_remote_head_names`, `init::workspace_named_by_a_dangling_remote_head_refuses` (harness), `init::apply::tests::failed_random_read_commits_nothing` and `init::apply::tests::run_id_is_the_hex_of_sixteen_bytes_from_the_random_source`. The test-only random-source override is a `thread_local` behind `#[cfg(test)]`. Every test using it calls `rerun_scrubbed()` and so runs in its own child process, so the override cannot leak into another test. No `set_var` or `remove_var` was added, nothing prompts, and no dependency changed. `/dev/urandom` is read with `std::fs`.

**What the delta resolves**
- **WR-17: resolved.** `refuse_protected` now reads `refs/remotes/<base>/HEAD` one level down and refuses `named_by_head` when it names `refs/remotes/<base>/<workspace branch>`, whether that target exists or not. `protected_set` is unchanged, as D-35 requires. A model test and a harness test cover the exact reproduction from the last round: `set-head origin main`, then `branch -r -d origin/main`, then `--workspace main`. Both assert that nothing is written (`lab.snapshot`), and both have controls: a local-only branch resolves, and a restored `origin/main` gives `WorkspaceProtected`.
- **WR-18: resolved.** The advice now says the key must list the remote's default branch and that the list replaces the defaults. `docs/init.md` matches, and both the model test and the harness test assert the new wording.
- **IN-28: resolved.** The D-35 wording is now "missing or names no existing branch". The `gone` case in the model test asserts it, with "is not set" asserted absent.
- **IN-23: resolved.** The id is 128 bits from `/dev/urandom` and the read fails closed (`read_exact`, no fallback). Tests cover a missing source, a short source and the exact bytes consumed (a 20-byte source proves only 16 are read).

**What is still open, for the ledger:** IN-29 is still open, and the delta widened it slightly. `refuse_protected` now reads the base remote's HEAD three times: in `protected_set`, in `remote_default`, and in the new `named_by_head` probe. The race between the first two reads is unchanged. Under a concurrent change to the HEAD, the new third read can make the D-36 message say the target "does not exist" when it does. That refusal is still conservative. The IN-29 fix (read the HEAD once and decide all three rules from that one value) now covers this read too. IN-30 (`docs/init.md`, "init sets no environment variable for git") and IN-31 were not touched by this delta and stay open.

## Warnings

### WR-19: The `workspace_may_be_default` advice prints the remote with display quoting, so a remote name holding `$(…)` reaches the pasteable command live

**File:** `src/model/mod.rs:540`, `src/model/mod.rs:559-565`
**Issue:** The rewritten message (commit `28b460c`) binds `remote = shown(remote)` and prints `Run git remote set-head {remote} --auto`. `shown` is git's C-style display quoting (`gix_quote::ansi_c::quote`). That quoting passes every printable ASCII byte except `"` and `\` through unquoted, so `$`, `(`, `)`, `{`, `}` and `;` survive as they are. git accepts such a remote: `git remote add '$(touch${IFS}pwned)' …` succeeds, and `git check-ref-format 'refs/remotes/$(touch${IFS}pwned)/HEAD'` reports the name valid (checked on this host). With that base remote, both D-35 and D-36 print `Run git remote set-head $(touch${IFS}pwned) --auto`, and pasting it into a shell runs the substitution.

The codebase already guards against exactly this. `command_word`'s doc (`src/model/mod.rs:333-336`) says "Display quoting would leave a command substitution held in a ref name live". The neighbouring `RemoteDefaultInvalid`-family advice prints the same `git remote set-head {remote} --auto` command through `command_word(remote, "<remote>")` (`src/model/mod.rs:478-484`). `src/git/quote.rs:112` keeps a `SHELL_SYNTAX_REF` fixture for this class. The D-35 message had the same defect before this delta, but 28b460c rewrote that line and kept `shown`, and it added a second variant that uses it. No test covers a shell-syntax remote for this error.
**Fix:** Keep `shown` for the prose and use `command_word` for the command:
```rust
let (branch, remote_shown) = (shown(branch), shown(remote));
let remote_cmd = command_word(remote, "<remote>");
// ... prose uses {remote_shown} ...
write!(
    f,
    "\nRun git remote set-head {remote_cmd} --auto, or set wsx.protectedBranches to \
     list the remote's default branch (...), then run wsx init again; or pass another \
     --workspace."
)
```
Add a model test that builds a `WorkspaceMayBeDefault { remote: b"$(touch${IFS}x)".to_vec(), .. }`, renders it, and asserts that the `set-head` line holds the shell-quoted word (or `<remote>`) and not the raw `$(`. Do this for both `named_by_head` values.

## Info

### IN-32: `failed_random_read_commits_nothing` does not pin "before any sweep or write" on the temporary path; its `.wsx.conf` check is vacuous there

**File:** `src/init/apply.rs:2369-2406` (claim at `src/init/apply.rs:313-316` and `docs/init.md:236-238`)
**Issue:** The doc comment on `commit_manifest` says the failed read returns "before any sweep, file write, commit or key write", and `docs/init.md` says "before it commits or writes anything". On `held = false` the fixture switches `work` to `develop`, so init would write `.wsx.conf` only inside a temporary worktree under `<common>/wsx/init/`, never in `work`. The assertion `!work.join(".wsx.conf").exists()` therefore cannot fail on that path. The workspace tip and the keys are checked, but nothing observes the sweep, the temporary worktree's registration or its owner lock. Two mutations would still pass the test: moving `run_id()` below `sweep_leftovers`, or moving it into the temporary path after `TempWorktree::create` (whose `Drop` removes the worktree on the early return). The repo's trap list asks that each documented property affect the verdict on its own. The code is correct today. Only the guard is weak.
**Fix:** On the temporary path, also check that `<common>/wsx/init` is absent or empty after the failed apply, and that `git worktree list --porcelain` lists only `work`. Optionally, seed a stale leftover first and assert it survives, which pins "before any sweep".

### IN-33: The D-36 message builds `refs/remotes/{remote}/{branch}` from two separately C-quoted parts

**File:** `src/model/mod.rs:540-551`
**Issue:** `branch` and `remote` are each passed through `shown` before they are spliced into `refs/remotes/{remote}/HEAD names refs/remotes/{remote}/{branch}`. For a valid branch with a non-ASCII byte, such as `café`, the message reads `refs/remotes/origin/"caf\303\251"`. That is neither the ref's name nor git's quoting of it, which would be `"refs/remotes/origin/caf\303\251"`. Other messages show a full ref as one quoted unit (`shown(target)` at `src/model/mod.rs:396`, `shown(full_ref)` in `RemoteDefaultInvalid`). This is cosmetic: the refusal and its kind are right.
**Fix:** Build the two full refs as bytes (`[b"refs/remotes/", remote, b"/", branch].concat()`) and `shown` each whole, or carry `head`/`full_ref` in the variant the way `RemoteDefaultInvalid` carries `full_ref`.

---

_Reviewed: 2026-12-21T17:06:44Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
