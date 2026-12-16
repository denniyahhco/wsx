---
phase: 11-commit-guard-and-hook-installation
reviewed: 2026-12-16T19:45:48Z
depth: deep
files_reviewed: 26
files_reviewed_list:
  - README.md
  - docs/exit-codes.md
  - docs/guard.md
  - docs/json/README.md
  - docs/json/install-hooks.v1.schema.json
  - docs/json/pre-commit.v1.schema.json
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/exit.rs
  - src/git/config.rs
  - src/git/mod.rs
  - src/git/refs.rs
  - src/git/replay.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/guard/pre_commit.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/hooks.rs
  - tests/harness/install_hooks.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
findings:
  critical: 1
  warning: 4
  info: 4
  total: 9
  necessity: 0
status: issues_found
---

# Phase 11: Code Review Report

**Reviewed:** 2026-12-16T19:45:48Z
**Depth:** deep
**Files Reviewed:** 26
**Status:** issues_found

## Summary

I reviewed the phase diff `7fdadd1b..HEAD` for the 26 scoped files. For the 460 KB
`tests/harness/contract.rs` I reviewed only the changed hunks. I traced the pre-commit guard
(`guard::pre_commit::run` → `model::protected_set` / `integration_name` / `remote_default` →
`Repo::exact_ref`, `Repo::commit_staged_paths`, cut-record parsing) and the installer
(`cli::install_hooks_here` → `Git::register_hooks` → `OwnedLock` / `Candidate` / classification)
across module boundaries.

I checked the main claims against the freshly built binary (`target/debug/wsx`, built from HEAD
`25c1488`) using scratch repositories under `/tmp`. I removed those repositories afterwards.

- **Confirmed blocker.** Running `wsx install-hooks` from a subdirectory of the main worktree
  misreads wsx's own exact registration as four `other_origin` conflicts. Both install and
  `--uninstall` then refuse with exit 1, and the message tells the user to `git config --unset-all`
  their own correct records. The plan (11-01) explicitly required correct behavior "including from
  a subdirectory", and no test covers it.
- **Confirmed by reproduction:** the installer refuses an unrelated hook
  `hook.wsx-pre-commit.<x>`, which contradicts the docs. The pre-commit exit codes (0, 1, 3, 4)
  and the `protectedBranches` refusals match the docs.
- **Concluded from code and documentation, not executed:** the docs leave out `git merge` (and
  similar) commits on protected branches, which the guard does not cover. One recovery hint in the
  `cut_record_invalid` message cannot work. A stale `config.lock` is left behind on a signal.

I found nothing wrong in the `GIT_INDEX_FILE` handling, the `--no-lazy-fetch` reads, the
`show-ref --exists` / `symbolic-ref --no-recurse` probe semantics (spot-checked against git 2.56.1)
or the JSON schemas compared with the emitted objects.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: The installer misreads its own registration as a conflict when run from a worktree subdirectory

**File:** `src/git/config.rs:611` and `src/git/config.rs:664` (caller `src/cli/mod.rs:1002`)
**Issue:** `reserved_hook_records` runs `git config --show-origin --get-regexp` in the raw
invocation `cwd`. It then resolves each origin with `is_own_file(origin, cwd, ...)`, which joins
the origin path onto `cwd`. For the main worktree, git prints the repository config origin
relative to the **worktree root** (`file:.git/config`), not relative to the invoking
subdirectory. From `<root>/sub/deep` the join gives `<root>/sub/deep/.git/config`, which does not
exist. `canonicalize` fails, `is_own_file` returns `None`, and `.unwrap_or(false)` makes every one
of wsx's four exact records `own: false`. `classify_registration` then reports each record as
`HookConflict::OtherOrigin`.

Reproduced against the built binary:

```
$ wsx install-hooks              # at root: registered ... exit 0
$ wsx install-hooks              # at root: already registered ... exit 0
$ cd sub/deep && wsx install-hooks
wsx install-hooks: hook.wsx-pre-commit.command (local, file:.git/config): one of wsx's records, set outside this repository's own config
... (x4)
wsx install-hooks: refusing to install: 4 conflicting records ...   exit=1
$ wsx install-hooks --uninstall  # same refusal, exit=1
```

**Impact:**
- `--uninstall` cannot run from any subdirectory.
- The conflict advice ("remove ... where their origin says (git config --unset-all <key>)") tells
  the user to delete wsx's own correct records by hand.
- The JSON output (`refusal.kind = conflict`, `conflict = other_origin`) is wrong for scripts.

Bare repositories, `.git/` subdirectories and linked worktrees are not affected, because git
prints an absolute origin there (verified). Plan 11-01 required the common dir to be selected
correctly "including from a subdirectory or linked worktree". `tests/harness/install_hooks.rs`
and `tests/cli.rs` cover linked worktrees but never run from a subdirectory, so the suite cannot
catch this.

The existing `Repo::read_config` avoids the problem by running its read at the worktree root
(`src/git/config.rs:103`).

**Fix:** Resolve relative origins against the directory git resolves them from, not the
invocation `cwd`. Simplest: run the classifying read where `read_config` runs it, at the worktree
toplevel (the git dir for a bare repository):

```rust
// in register_hooks, after common_dir():
let top = self.toplevel(cwd)?;                // `git rev-parse --show-toplevel`; None for bare
let read_dir = top.as_deref().unwrap_or(cwd);
let records = self.reserved_hook_records(read_dir, &config)?;
```

`config.worktree` and `includeIf` evaluation stay the same, because the toplevel belongs to the
same worktree. Add a regression scenario to `registration_respects_exact_keys_and_origins` that
runs install, re-install and `--uninstall` from a nested subdirectory of `WORK`. Assert
`already_installed` and `uninstalled`, and confirm the test fails on the current code.

## Warnings

### WR-01: The protected-branch guard does not cover `git merge` (and other non-`git commit` commits), and the docs do not say so

**File:** `docs/guard.md:188` (Limits), `src/guard/pre_commit.rs:1-4`
**Issue:** GUARD-05 says the guard "refuses any commit made directly on the integration branch or
on the remote's default branch". The installer registers only `pre-commit` and `pre-push`.
`githooks(5)` says `git merge` runs `pre-merge-commit`, not `pre-commit`. So `git merge feature`
while on a protected `develop` or `main` creates a merge commit on it with no wsx check, and a
fast-forward merge runs no commit hook at all. `git am` (`pre-applypatch`) and the sequencer
commands are also outside `pre-commit`.

The "Limits" section mentions only hooks that change the staging later. A user who reads "A
direct commit on a protected branch is refused, whatever is staged" will assume a merge into
`develop` is refused too. This was not executed, because the session's command guard blocks
scratch commits; the conclusion rests on git's documented hook dispatch.
**Fix:** Either register a `pre-merge-commit` event for the same command and route it to the
protected-branch rule, or state the gap in `docs/guard.md` § Limits. For example: "The guard runs
only for `git commit`. A `git merge` (fast-forward or merge commit), `git am`, or a commit created
by plumbing on a protected branch is not checked; the pre-push guard and server-side branch
protection remain the backstop." If merges are deliberately out of scope, record that decision in
CONTEXT.

### WR-02: The `cut_record_invalid` recovery advises `wsx cut --force`, which cut refuses for an unknown record version

**File:** `src/model/mod.rs:392-412`, `docs/guard.md:179`
**Issue:** The `Error::CutRecordInvalid` message always ends with "If it is, cut it again from
its source branch: wsx cut --force <branch>". When the problem is
`CutRecordProblem::UnknownVersion`, `wsx cut` returns `Refusal::UnknownRecordVersion` before
`--force` is considered (`src/cut/mod.rs:1278-1280`; `Existing::forcible` does not include it, and
`docs/cut.md` step 3 says `--force` gets past only the last check). The guard therefore gives a
user a recovery that fails with another refusal. The docs table at `docs/guard.md:179` repeats the
advice for "of an unknown version".
**Fix:** Branch the advice on the problem kind. For `UnknownVersion`, tell the user to upgrade
wsx, or to remove the record with `git update-ref -d --no-deref <record>` if it is not a PR
branch, and drop the `wsx cut --force` line. Update the docs table to match.

### WR-03: A signal while the installer holds the config lock leaves a stale `config.lock`

**File:** `src/git/config.rs:816-891` (`OwnedLock`, `Drop for OwnedLock`)
**Issue:** The lock is released only through `Drop`. wsx installs no signal handler (no
`signal`/`ctrlc` anywhere in `src` or `Cargo.toml`), so on SIGINT or SIGTERM during the
classifying read or the four `git config --file` children, Rust's default disposition ends the
process without unwinding. `<common>/config.lock` stays behind, and from then on every git config
writer in the repository (`git config`, `git remote add`, `git branch -u`, `git worktree add` with
config writes, and later `wsx install-hooks` runs) fails with "could not lock config file" until
the user deletes it by hand. Git's own lockfile code removes its locks on these signals
(sigchain). `docs/guard.md` says only that a lock "can be stale, left by a process that was
killed", which suggests a crash rather than an ordinary Ctrl-C. The window is short, but a slow
filesystem or a stalled child widens it, and the child deadline is the only bound.
**Fix:** Register a minimal handler for SIGINT, SIGTERM and SIGHUP while the lock is held. It
should remove the lock only if its `(dev, ino)` still matches, and remove the candidate, then
re-raise. Alternatively, document Ctrl-C explicitly as a cause of a stale lock under "The config
lock".

### WR-04: The installer claims `hook.wsx-pre-commit.<x>`, a different hook name, contradicting "only them"

**File:** `src/git/config.rs:429` (`HOOK_READ_ARGS` regex), `docs/guard.md:45`
**Issue:** The classifying regex `^hook\.wsx-pre-(commit|push)\.` also matches keys of hooks
whose friendly name merely starts with `wsx-pre-commit.`, such as `[hook "wsx-pre-commit.lint"]`.
Git treats that as a separate hook: `git hook list pre-commit` lists it as `wsx-pre-commit.lint`.
Reproduced: with `hook.wsx-pre-commit.lint.{command,event}` set, `wsx install-hooks` refuses with
two `foreign` conflicts and exit 1. The docs say wsx owns `hook.wsx-pre-commit` and
`hook.wsx-pre-push` "and only them".
**Fix:** Anchor the reserved names to exactly one variable component. Either use
`^hook\.wsx-pre-(commit|push)\.[^.]+$`, or filter in Rust so that `key` minus the
`hook.wsx-pre-commit.` prefix contains no `.`. Add a `local_cases` entry proving that a dotted
sibling hook is neither reported nor touched.

## Info

### IN-01: The personal-path refusal wording treats an impossible `None` rule as "is main"

**File:** `src/guard/pre_commit.rs:242`
**Issue:** `Some(PersonalRule::Main) | None => "is main"` merges a state `run` never produces
(personal paths are filled only together with `personal_rule: Some(_)`) into the `main` wording.
If a later change ever builds an `Outcome` with paths and no rule, the refusal would wrongly
claim the branch is `main`.
**Fix:** Match `Some(PersonalRule::Main)` alone. Either make `personal_paths` and `personal_rule`
one `Option<(PersonalRule, Vec<..>)>`, or handle `None` with neutral wording.

### IN-02: The same constant is defined in two modules

**File:** `src/model/mod.rs:51`, `src/git/config.rs:38`
**Issue:** `model::PROTECTED_BRANCHES` re-aliases `git::PROTECTED_BRANCHES`, and both are public.
The pattern elsewhere is for the model to own `wsx.*` key names (`BASE_REF`, `SOURCE_BRANCH`).
**Fix:** Keep one public definition, and let the other module import it without re-exporting.

### IN-03: Any bad `read_blobs` output is reported as "not a blob"

**File:** `src/guard/pre_commit.rs:183-185`
**Issue:** Every `git::Error::GitBadOutput` from `read_blobs` is mapped to
`CutRecordProblem::NotABlob`, including malformed `cat-file` output. The guard still refuses
correctly, but the diagnostic can name the wrong cause. This mirrors the same mapping in
`src/cut/mod.rs:1270-1272`.
**Fix:** Have `read_blobs` return a distinct error for a non-blob object type, and keep other bad
output as `CutRecordProblem::Unreadable`.

### IN-04: The conflict advice cannot fix `command`-scope records

**File:** `src/cli/mod.rs:1057`
**Issue:** The advice "remove ... where their origin says (git config --unset-all <key>)" does
not apply to a record with scope `command`, which comes from `-c` or
`GIT_CONFIG_PARAMETERS`/`GIT_CONFIG_COUNT`. No config file holds such a record, so it must be
removed from the environment instead.
**Fix:** When any blocking record has scope `command`, add a line telling the user to unset the
`-c`/`GIT_CONFIG_*` setting in the invoking environment.

---

_Reviewed: 2026-12-16T19:45:48Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
