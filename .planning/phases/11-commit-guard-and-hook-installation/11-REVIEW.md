---
phase: 11-commit-guard-and-hook-installation
reviewed: 2026-12-16T22:19:46Z
depth: deep
files_reviewed: 4
files_reviewed_list:
  - docs/guard.md
  - src/git/config.rs
  - tests/harness/contract.rs
  - tests/harness/install_hooks.rs
findings:
  critical: 0
  warning: 3
  info: 4
  total: 7
  necessity: 0
status: issues_found
---

# Phase 11 Code Review Report

- **Reviewed** 2026-12-16T22:19:46Z at `1f2d3bfc22b61048b7472261b61966c9e6fc5c6d`
- **Depth** Deep incremental
- **Files reviewed** Four
- **Status** Issues found

## Summary

The GSD evaluation-scope resolver returned a degraded phase range from `2385439` because no
summary task commits followed the previous review. Its four-file scope matches the source,
documentation and harness changes in that range. The prior 26-file review remains in Git at
`2385439`. Findings that still apply are carried forward under their original IDs.

The installer keeps the invoking directory for Git's config read and resolves relative origins
against the directory identified by Git's prefix. The trace is `install_hooks_here` →
`Git::register_hooks` → `reserved_hook_records` → `config_origin_base` →
`is_own_file`. Git 2.56.1 probes confirmed the origin and prefix in ordinary and bare
repositories and with explicit repository and worktree settings. The tracked installer and
harness files match the implementation at `24b87ef`, the head recorded in the nested and
actual-Husky test logs under `target/gsd/quick-261216-kzb/`.

The Husky test reads the verified package's `bin.husky` mapping and retains the checks for the
initializer, dispatchers and both sets of hook markers. Its new output comes from fixture logs.
The actual-run log contains synthetic refs and object IDs and the local scratch remote path.
The changed range contains no CI configuration changes. The previous host and pinned-image
results cover the same implementation at `24b87ef`. This advisory review did not rerun either
full suite. The changed files pass `git diff --check`.

## Resolved prior findings

| ID | Resolution | Evidence |
|---|---|---|
| CR-01 | Fixed by `0f12916` for WSX #93. | The recorded RED run rejects its own registrations from `work/sub/deep`. The passing selector covers install, no-op reinstall, uninstall and separate refusal of an exact record from a foreign include. |
| WR-01 | Dennis confirmed that GUARD-05 covers ordinary `git commit`. | `11-CONTEXT.md` records the decision, and the Limits section of `docs/guard.md` explains the separate automatic-merge event. |

## Narrative Findings (AI reviewer)

## Warnings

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

**File:** `src/git/config.rs:846-918` (`OwnedLock`, `Drop for OwnedLock`)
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

**File:** `src/git/config.rs:429` (`HOOK_READ_ARGS` regex), `docs/guard.md:44`
**Issue:** The classifying regex `^hook\.wsx-pre-(commit|push)\.` also matches keys of hooks
whose friendly name merely starts with `wsx-pre-commit.`, such as `[hook "wsx-pre-commit.lint"]`.
Git treats that as a separate hook: `git hook list pre-commit` lists it as `wsx-pre-commit.lint`.
Reproduced: with `hook.wsx-pre-commit.lint.{command,event}` set, `wsx install-hooks` refuses with
two `foreign` conflicts and exit 1. The Nyquist audit recorded the same refusal on uninstall.
Changing only the configured hook name to `standalone` allowed both operations and preserved
the user hook. See the Manual-Only Verifications table in `11-VALIDATION.md`. The docs say wsx
owns `hook.wsx-pre-commit` and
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

_Reviewed by Codex (gsd-code-reviewer)_
