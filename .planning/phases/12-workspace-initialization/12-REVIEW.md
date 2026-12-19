---
phase: 12-workspace-initialization
reviewed: 2026-12-19T03:13:00Z
depth: deep
files_reviewed: 38
files_reviewed_list:
  - README.md
  - docs/exit-codes.md
  - docs/init.md
  - docs/json/README.md
  - docs/json/init.v1.schema.json
  - docs/legacy-wsx.md
  - scripts/workspace/init-evidence.sh
  - src/check/mod.rs
  - src/check/report.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/mod.rs
  - src/cut/report.rs
  - src/git/commit.rs
  - src/git/config.rs
  - src/git/mod.rs
  - src/git/temp_worktree.rs
  - src/git/testing.rs
  - src/git/trees.rs
  - src/git/worktrees.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/presets.rs
  - src/init/propose.rs
  - src/init/report.rs
  - src/main.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/fixture.rs
  - tests/harness/init.rs
  - tests/harness/init_flows.rs
  - tests/harness/init_scenarios.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
findings:
  critical: 3
  warning: 6
  info: 7
  total: 16
  necessity: 0
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-19T03:13:00Z
**Depth:** deep
**Files Reviewed:** 38
**Status:** issues_found

## Summary

Deep review of the `wsx init` implementation (`src/init/*`, the new git plumbing in `src/git/commit.rs`, `src/git/temp_worktree.rs`, the workspace-key writer in `src/git/config.rs`, `model::resolve_init`, the CLI wiring, docs, schema, the evidence script and the harness tests), checked against the locked decisions D-01..D-28 in `12-CONTEXT.md`. The `cut` to `TempWorktree` extraction is a faithful move, and the config writer reuses the Phase 11 lock-and-candidate pattern correctly. Coverage is broad, with named controls.

Several findings below were reproduced with the built `target/debug/wsx` in throwaway repositories under the session scratchpad. Each one says so. The scratch commits carried a `Co-Authored-By` trailer because the operator's commit hook requires one. No source file was modified.

Key concerns:
- **CR-01:** `integration_merged` is reported `true` whenever nothing is undeclared, without checking. An unmerged workspace whose upstream changes are declared `modified` previews `ready` and names `--apply`. Reproduced.
- **CR-02:** On the holder path, a pre-commit hook that edits `.wsx.conf` and then fails turns `commit_failed` into a `git_failed` exit 6. The hook's message is lost and `.wsx.conf` stays staged, which breaks D-26. Reproduced.
- **CR-03:** `wsx init --workspace main --apply` commits `.wsx.conf` on a default protected branch. The temporary worktree's detached HEAD means the commit guard never fires. This breaks the PROJECT rule "Never write shared branches". Reproduced.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: `integration_merged` is forced true when nothing is undeclared; an unmerged workspace previews `ready`

**File:** `src/init/mod.rs:722-725` (also `:649`, `:735-738`; `src/init/report.rs:107`)
**Issue:** The code reads:
```rust
let integration_merged = !undeclared
    || repo.is_ancestor(git, &settings.integration.tip, &settings.workspace_tip).unwrap_or(true);
```
The ancestry check only runs when check finds undeclared paths. Once every difference is declared, the field is `true` by construction, whatever the history says. The same is true on the existing-manifest branch (`:649` hard-codes `true`). Errors from `is_ancestor` are also swallowed as "merged". `Report.integration_merged` is documented as "Whether the workspace tip contains the integration tip", and devflow drives this JSON field.

Reproduced: upstream `develop` gained `up.txt` and changed `a.txt` after `workspace/dev` forked, and the workspace was not merged. `wsx init --json --only notes --modified up.txt --modified a.txt` gives `"outcome":"ready"`, `"integration_merged":true`, exit 0, and `next: wsx init --apply ...`. Applying would commit `modified a.txt` / `modified up.txt`, which are upstream's changes and not the workspace's. They go stale (and `wsx check` fails) as soon as the user merges. D-24's merge guidance never appears because `ready` wins first in the `next` chain (`:735`).
**Fix:** Always compute ancestry and propagate errors. Treat "not merged" as blocking readiness, or at least put the merge before the apply in `next`:
```rust
let integration_merged = repo.is_ancestor(git, &settings.integration.tip, &settings.workspace_tip)?;
let ready = integration_merged && unclassified.is_empty() && invalid.is_empty() && !conflict;
let next = if !integration_merged { merge_command(&settings) } else if ready { apply_command(request) } else { ... };
```
Compute the field on the existing-manifest branch as well instead of hard-coding `true`. Add a harness test with all upstream paths declared (the failing control for the current code).

### CR-02: A failing hook that touched `.wsx.conf` makes the undo fail; D-26's `commit_failed` becomes exit 6 and the staged file is left

**File:** `src/init/apply.rs:426-443` (unstage at `:433`); `src/git/commit.rs:40-47,130-133`
**Issue:** After `commit --only` fails, `repo.unstage_path(git, holder, MANIFEST)?` runs `git rm --cached` without `-f`. git refuses that when the index entry differs from both the work-tree file and HEAD. That is exactly the state after a common "fixer" pre-commit hook (end-of-file-fixer, formatters) rewrites the file and exits non-zero. The `?` turns the refusal into `model::Error::Git`, so the run exits 6 (`git_failed`). The `CommitFailed` report and the hook's own stderr are both lost, and `.wsx.conf` stays staged and modified. The next run then refuses with `worktree_manifest_exists`.

Reproduced with the pre-commit hook `echo "# fixed" >> .wsx.conf; echo fixer-failed >&2; exit 1`. The output was `{"error":{"kind":"git_failed","message":"git ... rm --cached ... exited 1: error: the following file has staged content different from both the file and the HEAD ..."}}` with exit 6. `git status` afterwards showed `1 AM ... .wsx.conf`, and "fixer-failed" was never shown.
**Fix:** Remove init's own index entry even when the work-tree file changed, and never let the undo mask the refusal. For example, check that the staged blob id equals `hash(proposal)` and then run `git rm --cached -f --` (or `update-index --force-remove`). Report undo problems as `manifest_left: true` instead of `?`:
```rust
let undone = unmoved && repo.unstage_path(git, holder, MANIFEST).is_ok();
if undone { remove_own_file(&path, &proposal); }
return Ok(refused(report, Refusal::CommitFailed { stderr: bounded_stderr(&stderr), manifest_left: !undone }));
```
Add a test with a hook that modifies the file and then fails.

### CR-03: init commits on a protected or shared branch named by `--workspace`, bypassing the commit guard

**File:** `src/init/apply.rs:226-269`, `src/model/mod.rs:1056` (`resolve_init`); `src/cli/mod.rs:704`
**Issue:** `resolve_init` accepts any local branch name as the workspace branch, and apply commits there. Nothing consults `model::protected_set` (`src/model/mod.rs:1216`). PROJECT.md:95 says "Never write shared branches. wsx creates commits only on the workspace branch". On the temporary path the user's hooks run in a detached worktree, so the installed pre-commit guard sees a detached HEAD and allows the commit. The ref is then moved by `update-ref`, so the Phase 11 protected-branch refusal never applies.

Reproduced: in a repository with `develop` and `main` at the same commit, `wsx init --workspace main --apply` printed `applied: main has .wsx.conf at 29f7320...` with exit 0. `git log main` shows `chore(wsx): add workspace manifest` on `main`, and `wsx.sourceBranch=main` was written. A typo or a copied command is enough to put a commit on `main`.
**Fix:** In `resolve_init` (or before any write in `apply`), refuse a workspace branch that is in `model::protected_set(repo, git, &config)?`. Also refuse the integration branch's local counterpart. Use a usage or `invalid_config` error that names the branch and `wsx.protectedBranches`. Add a test with `--workspace main` that expects the refusal, and a control with `--workspace workspace/dev`.

## Warnings

### WR-01: A `keys_missing` preview names no next command

**File:** `src/init/mod.rs:633-634`
**Issue:** On a tip with a manifest, `next` is `wsx check` only when check finds problems, and `None` otherwise. A `keys_missing` preview (D-15's interrupted-apply case) therefore prints no next step, although the fix is always `wsx init --apply`. D-17 requires "the next command to run". When there are problems it suggests `wsx check` before the keys exist. Reproduced: after `git config --unset wsx.pushRemote`, `wsx init` printed "some keys are still unset" with no `next:` line.
**Fix:** For `Outcome::KeysMissing`, set `next = apply_command(request)` (or `wsx init --apply` plus the setting flags). Keep `wsx check` for `already_initialized`.

### WR-02: The suggested next command repeats invalid declarations, so it still fails

**File:** `src/init/mod.rs:739-749`, `:904-917`
**Issue:** `next_command` is offered when every unclassified path has a suggestion, but it never checks `invalid.is_empty()`. It copies every value flag, invalid ones included. Reproduced: `wsx init --modified nope` printed `next: wsx init --modified nope --only notes/x`, which is still `not_ready` because `--modified nope` is `not_a_changed_path`. The `!ready &&` inside that branch is also always true (see IN-02).
**Fix:** Name a next init command only when `invalid.is_empty()`, or drop the invalid entries' flags from it. Otherwise leave `next` null and let the invalid list explain.

### WR-03: Terminal control bytes reach stderr raw from `--manifest` lines and hook stderr

**File:** `src/init/report.rs:168-174`, `:119`; `src/init/propose.rs:273`; `src/init/mod.rs:404-407`
**Issue:** The module contract (`report.rs:1-8`) says no path "ever reaches the terminal raw". The human report breaks that in three places:
- It prints the proposal with `String::from_utf8_lossy(line)`. For `--manifest` the proposal is the user's bytes verbatim.
- `Invalid.detail` embeds `entry.text` raw.
- `CommitFailed.stderr` (`bounded_stderr`) is hook output with no `safe_diagnostic`. `cut` does sanitize the same kind of output (`src/cut/report.rs:148-149`).

Reproduced: a `--manifest` line `only \033[31mRED\033[0m` produced raw `033` bytes on stderr, both in the "covers no path" detail and in the proposal listing.
**Fix:** Run every proposal line, `detail` and `stderr` through `crate::cut::report::safe_diagnostic`, or print proposal lines C-quoted when they hold control bytes. Do the same in `Refusal::message`.

### WR-04: `--manifest` is read whole with no size limit, and a FIFO blocks

**File:** `src/cli/mod.rs:776`
**Issue:** `std::fs::read(path)` reads any path to the end. `--manifest /dev/zero` grows memory until OOM. `--manifest /dev/stdin` (or any FIFO) blocks on a TTY, which goes against "the tool never prompts". Any manifest over `MAX_MANIFEST_BYTES` (64 KiB) is refused later anyway.
**Fix:** Open the file and refuse a non-regular one with a usage error. Read at most `MAX_MANIFEST_BYTES + 1` bytes (`file.take(limit).read_to_end`), and report `too_large` or a usage error beyond that.

### WR-05: The holder path never checks that the holder is still on the workspace branch before `commit --only`

**File:** `src/init/apply.rs:379-384`, `:426`, `:446-459`
**Issue:** `holder_refusal` re-reads the workspace ref's target, but not the holder's HEAD symref. If the user switches that worktree to another branch (for example `develop`) inside the window, `git commit --only` commits `.wsx.conf` onto that other branch. `verify_commit` then returns `Moved`, and the report says "init's commit sits on another writer's commit" on the workspace branch. In fact the commit sits on another, possibly shared, branch. D-28 covers a move of the workspace branch, not a branch switch.
**Fix:** Just before `commit_only` (and again after it), read `git symbolic-ref -q HEAD` in the holder and require it to equal `workspace_ref`. On a mismatch, refuse with `workspace_checked_out` or a new kind that names the branch actually committed to. The durable fix the D-28 note mentions is to build the commit with a temporary index and `commit-tree`, then publish it with an expected-old `update-ref`.

### WR-06: The preview's JSON drops the conflicting config records and every record's conflict reason

**File:** `src/init/report.rs:402-409` (`key_json`), `:412-425` (`record_json`); `docs/json/init.v1.schema.json` (`record`)
**Issue:** `Key.records` (scope and origin for a `conflict` key) is printed in the human report but not serialized by `key_json`. A `not_ready` preview caused by a conflicting key therefore tells a JSON consumer only `"state":"conflict"`, not which record or where. `record_json` also omits `KeyRecord.conflict` (`other_value`, `other_scope`, `other_origin`, `repeated`), which the human line shows. D-13 asks for key, value, scope and origin, and devflow consumes JSON only.
**Fix:** Add `records` to each key object and `conflict` to `record`. Update the schema and the contract test, which is cheap before release since the schema is still v1.

## Info

### IN-01: `config_conflict` can be raised with zero records

**File:** `src/init/apply.rs:168-169`
**Issue:** `if !records.is_empty() || !conflicting.is_empty()` refuses even when the second read finds no blocking record. The message then reads "0 config record(s) block the wsx keys init writes".
**Fix:** When the fresh scan shows no conflict, trust it (the writer re-checks under the lock anyway), or say that the config changed between reads.

### IN-02: Dead conditions

**File:** `src/init/mod.rs:742`; `src/init/apply.rs:94`
**Issue:** `(!ready && ...)` sits in the `else` of `if ready`, so it is always true. The `_ => Ok(Ok(report))` arm in `apply` is unreachable, as its own comment says.
**Fix:** Drop `!ready &&`. Make the arm `unreachable!` with that comment, or match the reachable outcomes exhaustively.

### IN-03: init reimplements check's classification instead of calling it

**File:** `src/init/mod.rs:834-875` (`classify`), `:726-730`
**Issue:** D-05 says the difference set is "computed by the same code". Readiness is computed from init's own `classify`, not from `check::evaluate`'s `Undeclared*` problems, which are already computed at `:685`. The two agree today, but they are separate rules that can drift.
**Fix:** Derive `Unclassified` from the `problems` list (`UndeclaredAdded/Modified/Deleted` by path), or assert in a test that the two sets are equal for random inputs (the proptest in `propose.rs` is a natural place).

### IN-04: `apply` drops the preview's `wsx check` next step on `already_initialized`

**File:** `src/init/apply.rs:80`, `:89`
**Issue:** `report.next = None` is set unconditionally. An `--apply` on a tip whose manifest leaves paths unclassified then loses the `wsx check` pointer the preview gives.
**Fix:** Keep `next` for `AlreadyInitialized` and `KeysCompleted` when the preview set it.

### IN-05: The usage error quotes an already C-quoted value

**File:** `src/cli/mod.rs` (`run_init`, `--workspace`/`--base-ref` check)
**Issue:** `format!("... got '{}'", shown(value))` wraps `c_quote` output in single quotes. A value that needs quoting prints as `'"a\tb"'`.
**Fix:** Drop the single quotes, as the other usage messages do.

### IN-06: `docs/legacy-wsx.md` links to files CLAUDE.md says are deleted at cutover

**File:** `docs/legacy-wsx.md` (last paragraph)
**Issue:** The links `../bin/wsx`, `../install.sh` and `../shell/fish/functions/git.fish` are relative, but the text says "at commit `77d5f8a`". After cutover the links break, and the published checklist is meant to outlive the Python tree.
**Fix:** Link to the files at commit `77d5f8a` (permalinks), or drop the links and keep the commit reference.

### IN-07: The evidence snapshot misses HEAD symrefs and reflogs

**File:** `scripts/workspace/init-evidence.sh:88-117`
**Issue:** `for-each-ref` excludes `HEAD`, and `status --porcelain=v2` without `--branch` prints no HEAD. A worktree's HEAD switched to another branch at the same commit, or a new reflog entry, would leave both snapshots identical. D-18's "refs identical" claim covers less than it reads.
**Fix:** Add `status --porcelain=v2 --branch`, record `git symbolic-ref -q HEAD` and `rev-parse HEAD` per worktree, and hash `$COMMON/logs` (or include it in the file inventory).

---

_Reviewed: 2026-12-19T03:13:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
