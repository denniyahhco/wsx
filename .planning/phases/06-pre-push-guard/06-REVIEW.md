---
phase: 06-pre-push-guard
reviewed: 2026-11-20T13:55:00Z
depth: deep
files_reviewed: 31
files_reviewed_list:
  - docs/exit-codes.md
  - docs/guard.md
  - docs/json/README.md
  - docs/json/pre-push.v1.schema.json
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/exit.rs
  - src/git/config.rs
  - src/git/mod.rs
  - src/git/push.rs
  - src/git/range.rs
  - src/git/reads.rs
  - src/git/refs.rs
  - src/git/repo.rs
  - src/git/spawn.rs
  - src/git/testing.rs
  - src/guard/mod.rs
  - src/guard/report.rs
  - src/main.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/guard.rs
  - tests/harness/guard_env.rs
  - tests/harness/if02_runtime.rs
  - tests/harness/main.rs
  - tests/harness/outcome.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/scenario.rs
findings:
  critical: 0
  warning: 4
  info: 4
  total: 8
  necessity: 0
status: issues_found
---

# Phase 6: Code Review Report

**Reviewed:** 2026-11-20T13:55:00Z
**Depth:** deep
**Files Reviewed:** 31
**Status:** issues_found

## Summary

I reviewed the pre-push guard end to end: argv parsing (`cli/mod.rs`), the run order in `guard::run`, the exemption, the range and path reads (`git/range.rs`), stdin parsing (`git/push.rs`), the push-URL and local-config reads (`git/config.rs`), the graft and shallow refusals, the report and JSON forms, the docs and schema, and the new harness modules. The read order, fail-closed refusals, stdin framing and id validation hold up when traced. No critical defect was found.

The most important finding (WR-01) was reproduced with git 2.56.1 in a scratch repository, with a negative control. The range read's `diff-tree` does not override submodule ignore settings. A `.gitmodules` entry with `ignore = all` removes a gitlink's add or delete from the output, so the range check misses a gitlink at a personal path. `--ignore-submodules=none` brings the record back. The other findings come from reading the code and were not run.

## Warnings

### WR-01: Range diff hides gitlink changes when submodule ignore config is set

**File:** `src/git/range.rs:49-65` (`PATHS_ARGS`)
**Issue:** `PATHS_ARGS` turns off renames, `diff.relative`, external diff and textconv, but not submodule ignore handling. Repro with git 2.56.1: one commit adds a gitlink at `notes/sub` plus a `.gitmodules` entry for it with `ignore = all`.
- `git diff-tree --stdin --always -r -t --root --no-renames --raw` printed no `160000` record.
- The same command without the `ignore` line printed one.
- Adding `--ignore-submodules=none` printed it even with the `ignore` line.

So pushed content can hide a gitlink at a personal path from GUARD-01 (b). Example: a personal entry `only notes/sub` inside a tree that already exists, added and then removed within the range. The tip check (`ls-tree`) still sees a gitlink present at the tip. The read also depends on `.gitmodules`, which conflicts with the module doc saying the guard "reads objects only, never the working tree" (`src/guard/mod.rs:22`). I did not test whether git took `.gitmodules` from the worktree or from the commit.
**Fix:** Add the override, and a scenario with a `.gitmodules` `ignore = all` gitlink at a personal path:
```rust
const PATHS_ARGS: [&str; 16] = [
    NO_REPLACE_OBJECTS, NO_LAZY_FETCH, "diff-tree", "--stdin", "--always", "-z", "-r", "-t",
    "--root", "--no-renames", "--no-relative", "--no-ext-diff", "--no-textconv",
    "--ignore-submodules=none", "--raw", "--diff-merges=first-parent",
];
```

### WR-02: The documented fix for a hit ("Remove the path from the branch") is itself refused

**File:** `docs/guard.md:54`; behaviour at `src/git/range.rs:19-23` and `tests/harness/guard.rs:1112-1139` (`rename_out_of_personal_path`)
**Issue:** Each range commit is diffed against its first parent, and deletes count as hits. A forward commit that removes or moves a personal path is therefore refused. The `rename_out` scenario proves it: `.planning/n.md` is already on `origin`, a later `git mv` out of it is pushed, and the push exits 1. On a new ref the commit that added the path is in the range anyway. Either way, a user who follows the fix in the table (remove the path, push again) is refused again. The only ways through are rewriting history or using `WSX_SKIP=1`, and the docs say neither.
**Fix:** Reword the table row to say what actually passes, for example "Rewrite the branch so no commit in the pushed range adds, changes or removes the path (`git rebase -i`, or rebuild it with `wsx cut`), or push the PR branch `wsx cut` makes". Add a sentence under "What it checks" that a commit deleting a personal path is a hit. Alternatively, if a deletion-only record should not count when its parent is outside the range, decide that explicitly and test it.

### WR-03: With `--json`, a hit refusal does not end stderr with the bypass hint

**File:** `src/cli/mod.rs:373-379`; contract at `docs/guard.md:76`
**Issue:** On a refusal the bypass hint is printed first and the verdict after it (`sinks.diagnostic(BYPASS_HINT)`, then `sinks.verdict(verdict)`). Without `--json` the verdict goes to stdout, so stderr ends with the hint. With `--json`, `Sinks::verdict` writes the verdict to stderr (`src/cli/mod.rs:221-223`), so stderr ends with "refusing the push: ..." and the hint comes before it. `docs/guard.md:76` says "Every refusal past argument parsing ends with one line naming the bypass". `pre_push_refusal_names_the_bypass` (`tests/harness/contract.rs:2210`) checks only the non-JSON run.
**Fix:** Print the verdict before the hint in the refused branch:
```rust
if let Some(verdict) = &human.verdict && let Err(code) = sinks.verdict(verdict) { return code; }
if class != ExitClass::Success { sinks.diagnostic(guard::report::BYPASS_HINT); }
```
Then add the `--json` refusal case to the contract test.

### WR-04: An update whose status is `None` would be reported as `Deleted` (fail-open)

**File:** `src/guard/mod.rs:202`, `src/guard/mod.rs:231`
**Issue:** `exempt` returns `Option<RefStatus>`, where `None` means "check this". Both report builders then map a leftover `None` to `RefStatus::Deleted` with `status.unwrap_or(RefStatus::Deleted)`. At line 231 the arm `(status, _)` also catches `(None, None)`. This cannot happen today, because `exempt` returns `Some(Deleted)` whenever `new` is `None`. But in a security guard the default is fail-open: if a later change breaks that invariant, a ref that should be checked is reported as a delete and the push goes through, with nothing reported.
**Fix:** Make the impossible case loud, or remove it through the types. For example, have `exempt` return a three-way enum (`Deleted | Workspace | Check`), or in the builders:
```rust
(Some(status), _) => Ok(unread(update, status)),
(None, None) => unreachable!("exempt marks every delete Deleted"),
```

## Info

### IN-01: `push_urls_unread` is missing from the JSON object

**File:** `src/guard/report.rs:125-151`, `docs/json/pre-push.v1.schema.json`
**Issue:** When the saved push URLs cannot be read, the human output says the workspace branch was checked like any other ref. The JSON object has no field for this, so a JSON consumer sees `status: "checked"` with no reason. Adding a field needs a schema v2 under the versioning rule.
**Fix:** Add it with the next schema version, or document that it is human-only.

### IN-02: Unused `$defs/nullable_bytes` in the pre-push schema

**File:** `docs/json/pre-push.v1.schema.json:41`
**Issue:** `nullable_bytes` is defined but nothing references it. A search finds only its definition. The schema file is pinned, so this can only go away in a later version.
**Fix:** Drop it in the next schema version.

### IN-03: Unreachable `(CommandId::PrePush, _)` arm duplicates `parse()`'s count check

**File:** `src/cli/mod.rs:55-60`
**Issue:** `parse()` already refuses any operand count other than `spec.operands.len()` (`src/cli/mod.rs:134`). The arm exists only because `Parsed::Command` carries an untyped `Vec<OsString>`.
**Fix:** Carry typed operands per command (for example `Parsed::PrePush { remote, url, json }`), so the match needs no second refusal.

### IN-04: A one-off push URL from `GIT_CONFIG_GLOBAL` or `GIT_CONFIG_SYSTEM` counts as "saved"

**File:** `src/git/config.rs:112`, `src/git/config.rs:129-136`
**Issue:** `push_urls` drops only `GIT_CONFIG_PARAMETERS` and `GIT_CONFIG_COUNT`. Take `GIT_CONFIG_GLOBAL=/tmp/x.conf git push origin workspace/dev`, where `x.conf` sets `remote.origin.pushurl`. The child inherits the variable and returns that URL, so the push is treated as the workspace exemption. `docs/guard.md` lists only `-c` and `GIT_CONFIG_COUNT` as one-off URLs, so this matches the docs, but the gap is not written down. This is reasoned from git's documented config scopes and was not run.
**Fix:** Decide whether only the repository's own config counts as "saved". If so, read with `git config --local --get-all remote.<name>.pushurl` (with url/pushInsteadOf handling), or also drop `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_SYSTEM`. Then document the choice in `docs/guard.md`.

---

_Reviewed: 2026-11-20T13:55:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
