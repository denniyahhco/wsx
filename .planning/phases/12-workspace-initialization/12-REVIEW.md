---
phase: 12-workspace-initialization
reviewed: 2026-12-21T18:50:20Z
depth: deep
files_reviewed: 2
files_reviewed_list:
  - src/init/apply.rs
  - src/model/mod.rs
findings:
  critical: 0
  warning: 0
  info: 0
  total: 0
  necessity: 0
status: clean
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-21T18:50:20Z
**Depth:** deep
**Files Reviewed:** 2
**Status:** clean

## Summary

This is an incremental deep review of quick task 261221-ic8. It covers the diff `2e1af04..HEAD` over `src/init/apply.rs` and `src/model/mod.rs`: test commit `12cdb42`, fix commit `71117de` (WR-19 and IN-33) and test commit `3312383` (IN-32). It replaces the D-36 round's `12-REVIEW.md`. New IDs would have continued after WR-19 and IN-33. Findings that the disposition ledger already tracks as open are not repeated.

All reviewed files meet quality standards. No issues found.

**Call chains traced**
- `Display for Error::WorkspaceMayBeDefault` (`src/model/mod.rs:535-573`) → `rung_prefix(Some(remote))` (`:1450`) → `shown` (`:330`, `git::c_quote`) and `command_word` (`:338`) → `git::shell_word` (`src/git/quote.rs:54`). The prose keeps display quoting. Each full ref (`refs/remotes/<remote>/HEAD`, `refs/remotes/<remote>/<branch>`) is built as bytes and passed to `shown` whole. The `set-head` command uses `command_word(remote, "<remote>")`, the same form as the sibling `git remote set-head {remote} --auto` advice at `:481-484` and `:404-407`. `refuse_protected` (`:1256-1292`), the only constructor, builds the same `rung_prefix` refs. The message therefore names exactly the refs the code read. The `remote` field comes from `remote()` (`:873`), which accepts only a configured remote. That is git's remote-name rule, and it admits `$`, `(` and `{`, so the shell quoting is needed and is not an impossible-state guard.
- `exit::classify` matches `WorkspaceMayBeDefault { .. }` only to get its kind (`src/exit.rs:106`), so the field-preserving Display change does not reach it. `docs/init.md:69-80` uses the `<remote>` placeholder form and still matches.
- `commit_manifest` (`src/init/apply.rs:317-361`): `run_id()?` runs before `sweep_leftovers`, `holder` and `TempWorktree::create`. `sweep_leftovers` (`src/git/temp_worktree.rs:44-95`) treats a non-`.lock` directory directly under the root as a candidate. `sweep_worktree` takes its owner lock with `try_lock`, which succeeds when no one holds it, then removes the directory and unlinks the lock. The seeded `4242-0` / `4242-0.lock` pair is therefore exactly what a sweep removes. The assertion that `read_dir(init_root)` is `["4242-0", "4242-0.lock"]` would fail if the read were moved below the sweep. It would also fail if anything were created beside the seed. `Scratch::new` canonicalizes its root (`src/git/testing.rs:107-110`), so the `worktree_records(..) == [work]` comparison against git's realpath output is sound.

**Failing controls (by reasoning against the pre-fix source in the diff)**
- WR-19 test: the old code printed `set-head {shown(remote)}`, and `c_quote` leaves `$(touch${IFS}pwned)` bare (the prose assertion depends on that and passes). The `line.contains("git remote set-head '$(touch${IFS}pwned)' --auto")` assertion therefore fails on the old code.
- IN-33 test: the old code spliced `refs/remotes/origin/` with `shown(b"caf\xc3\xa9")`, which yields `refs/remotes/origin/"caf\303\251"`. The negative `!contains(r#"refs/remotes/origin/"caf"#)` assertion and the positive whole-ref assertion both fail on the old code.

**Gates run on this tree**
- `scripts/check.sh test -E 'test(=…)'`, one command per test: `init::apply::tests::failed_random_read_commits_nothing`, `model::tests::may_be_default_advice_quotes_the_remote_for_the_shell` and `model::tests::may_be_default_message_shows_each_full_ref_whole` all passed.
- `scripts/check.sh fmt` and `scripts/check.sh clippy` passed.
- The full suite was not re-run in this review.

**Considered and not raised**
- The IN-32 seed is gated on `!held`, so the holder path seeds no leftover. `sweep_leftovers` runs on the shared prefix of `commit_manifest`, before `holder()` decides the path. Any reordering of `run_id()` below the sweep is therefore caught by the temporary-path seed. Escaping it would take a restructure that decides the holder before the sweep and reads the id separately on each path. That is too contrived for a finding.
- `worktree_records` parses `git worktree list --porcelain` without handling quoted paths. A scratch path never needs quoting, so the parse cannot misread here.
- The new tests make no environment mutation (`set_var` or `remove_var`) and change no dependency. The random-source override is the existing `thread_local` behind `rerun_scrubbed()`.

**Ledger items touched by this delta:** WR-19, IN-32 and IN-33 are confirmed resolved, as recorded. The delta changes only `Display` and tests. No open ledger item (IN-29, IN-30, IN-31, IN-24 to IN-27, WR-14 to WR-16 and earlier) is widened or narrowed.

---

_Reviewed: 2026-12-21T18:50:20Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
