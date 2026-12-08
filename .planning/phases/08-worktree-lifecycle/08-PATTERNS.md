# Phase 8: Worktree lifecycle - Pattern Map

**Mapped:** 2026-12-08
**Files analyzed:** 20 (4 new source, 4 new schemas counted as one row, 12 modified)
**Analogs found:** 19 / 20 (the D-16 patch-id algorithm in `landed.rs` has only a partial analog)

All analog paths below are git-tracked (`git ls-files src tests docs/json`). Line numbers are at HEAD `9be4ecc`.
CONTEXT D-22..D-29 amend D-03, D-07, D-08, D-16, D-20; the assignments below follow the amended text.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `src/worktree/mod.rs` (new: `new`/`update`/`land`/`rm` runs) | service | request-response (git children) | `src/sync/mod.rs` (`run`, `Report`, `Outcome`, `Refusal`, `holder_checks`) | exact |
| `src/worktree/report.rs` (new) | formatter | transform (Report -> human + JSON payload) | `src/sync/report.rs` | exact |
| `src/worktree/landed.rs` (new, D-16/D-22) | utility | batch/transform (git diff-tree + patch-id) | `src/git/merge.rs` `is_ancestor` (history_read child) + `src/check/mod.rs` `carried_only_paths` (personal filter) | partial |
| `docs/json/{new,update,land,rm}.v1.schema.json` (new) | config (contract) | n/a | `docs/json/sync.v1.schema.json` | exact |
| `src/cli/commands.rs` (mod: 4 entries + flags field) | config (data table) | n/a | itself L8-54 | exact |
| `src/cli/mod.rs` (mod: parse flags, dispatch, `run_*`/`*_here`) | controller | request-response | itself `run_sync` L316-343, `sync_here` L346-354, `parse` L98-144 | exact |
| `src/main.rs` (mod: `mod worktree;`) | config | n/a | itself L10-17 | exact |
| `src/sync/mod.rs` (mod: merge step `pub(crate)` + parameters; recorded set; `fetch_failed` predicate D-25) | service | request-response | itself `merge` L844-876, `holder_checks` L622-671, `workspace_branch_of` L728-737 | exact |
| `src/git/worktrees.rs` (mod: `worktree_add`, `worktree_remove`, untracked/ignored listing) | utility (git adapter) | file-I/O via git child | itself `worktree_list` L40-47, `tracked_changes` L54-60 | exact |
| `src/git/merge.rs` (mod: ff-only merge in worktree, CAS branch/record delete, merge-base) | utility (git adapter) | request-response | itself `is_ancestor` L75-99, `update_ref`/`update_ref_logged` L106-133, `merge_in` L411-451 | exact |
| `src/model/mod.rs` (mod: `resolve` lists `refs/wsx/new/` in its one listing) | model | CRUD read | itself `resolve` L440-473, `workspace_patterns` L533-541, `candidates` L553-570 | exact |
| `src/check/mod.rs` L119-120, `src/guard/mod.rs` L132-133, `src/sync/mod.rs` L247-248 (mod: drop empty recorded set) | service | n/a | each other (same 2-line shape) | exact |
| `src/exit.rs` (mod, only if new `git::Error` variants) | utility | transform | itself `of_git` L136-176 | exact |
| `src/git/testing.rs` `rerun_scrubbed` (mod, #42 / D-01) | test utility | n/a | itself `hermetic_env` L127-147 (scratch env keys), `rerun_scrubbed` L1083-1120 | exact |
| `src/git/mod.rs` `ForeignOwner` Display (mod, #44 / D-03+D-27) | model (error) | transform | itself L589-592 / L603-606 (`shell_path` + fallback) | exact |
| `src/worktree/*` unit tests (new, in-module) | test | n/a | `src/sync/mod.rs` tests L1157-1230, L1290-1320 | exact |
| #44 paste test (new, `src/git/mod.rs` tests) | test | n/a | `src/git/quote.rs` L247-290 (paste + control) | exact |
| `tests/harness/worktree.rs` (mod: enable rust, record in fixture D-26) | test (harness) | n/a | itself L434-543 | exact |
| `tests/harness/contract.rs` (mod: `SCHEMA_PINS`, `CommandSpec` literal) | test (contract) | n/a | itself L2097-2101, L2283-2289 | exact |
| `tests/cli.rs` (new tests: CONF-06 usage, `@{-1}`) | test (binary) | n/a | itself `assert_pre_push_usage` L145-162 | exact |

## Pattern Assignments

### `src/worktree/mod.rs` (service, request-response)

**Analog:** `src/sync/mod.rs`

**Module doc + imports** (L1-54): a long `//!` doc stating read order first ("the repository model first (`model::resolve`), before any other repository read"), then:
```rust
pub mod report;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Output;

use crate::git::{self, Git, ObjectId, Repo, WorktreeEntry};
use crate::model::{self, Model};
```

**Record prefix + named reflog reasons** (L56-76) -- copy for `refs/wsx/new/` (D-04, D-24):
```rust
/// Where sync keeps its record of each workspace branch (D-01).
pub const RECORD_PREFIX: &[u8] = b"refs/wsx/synced/";
const RECORD_REASON: &str = "wsx sync: record the merged integration commit";
pub fn record_ref(workspace_branch: &[u8]) -> Vec<u8> {
    [RECORD_PREFIX, workspace_branch].concat()
}
```

**Fixed merge message** (L78-88) -- D-19 `chore: land <branch> into <ws>` / `chore: sync <ws> into <branch>` use the same `concat` shape:
```rust
pub fn merge_message(integration_branch: &[u8], workspace_branch: &[u8]) -> Vec<u8> {
    [b"chore: sync ".as_slice(), integration_branch, b" into ", workspace_branch].concat()
}
```

**Report / Outcome / Refusal shape** (L90-187): `Report` struct with `outcome: Outcome`; `refuses()` = `matches!(self.outcome, Outcome::Refused(_))` (L120-125); `Refusal` enum with doc per variant and `kind(&self) -> &'static str` mapping to snake_case JSON kinds (L174-187). Each of new/update/land/rm gets its own Report/Outcome/Refusal (D-18: refusal exits 1, no `error` key).

**Entry point** (L239-249) -- `run(repo, git) -> Result<Report, model::Error>`, replace-refs off, model first:
```rust
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let recorded = BTreeSet::new();   // phase 8: comes from resolve's own listing instead
    let model = match model::resolve(repo, git, &recorded).and_then(model::RepoModel::require) {
```

**Exact-ref helpers** (L225-237): `branch_ref` (`refs/heads/<b>`) and `read_ref` (`list_refs` then exact `record.name == name` match). Reuse for record and branch reads; never DWIM.

**Holder / dirty checks** (L622-671) -- `update` (D-11) and `land` (D-12) call this (made `pub(crate)`); `rm` needs a stricter variant (D-29: untracked counts):
```rust
fn holder_checks(repo: &Repo, git: &Git, list: &[WorktreeEntry], workspace_ref: &[u8])
    -> Result<Result<PathBuf, Refused>, git::Error> {
    // ... holders = entries with branch == workspace_ref or rebasing it
    // prunable / missing dir -> Err(git::Error::StaleWorktree{..}); >1 -> Err(CheckedOutTwice{..})
    // none -> Ok(Err(Refused{refusal: Refusal::NotCheckedOut, worktree: None}))
    let unclean = match repo.pending_operation(git, &holder.path)? {
        Some(operation) => Some(Refusal::OperationInProgress { operation }),
        None => {
            let paths = repo.tracked_changes(git, &holder.path)?;
            (!paths.is_empty()).then_some(Refusal::DirtyWorktree { paths })
        }
    };
```

**Merge step** (L844-876) -- RESEARCH Pattern 4: make `merge`, `verified_merge` (L885), `failed_merge` (L991), `merge_error`, `abort_and_verify` (L1109), `holder_checks` `pub(crate)`, and pass `branch` + `message` instead of deriving them from `model`:
```rust
fn merge(repo: &Repo, git: &Git, model: &Model, worktree: &Path, tip: &ObjectId, previous_tip: &ObjectId)
    -> Result<Outcome, git::Error> {
    let message = merge_message(&model.integration.branch, &model.workspace_branch);   // -> parameter
    let workspace_ref = branch_ref(&model.workspace_branch);                          // -> parameter
    let elsewhere = !git.is_own_worktree(worktree)?;
    let output = repo.merge_in(git, worktree, &model.workspace_branch, &message, tip)
        .map_err(|err| merge_error(repo, git, err, worktree, &workspace_ref, previous_tip))?;
    let argv = git::merge_argv(&message, tip);
    if !output.status.success() { return failed_merge(/* ... */); }
    let commit = verified_merge(repo, git, worktree, &workspace_ref, previous_tip, tip)?;
    Ok(Outcome::Merged { commit })
}
```
Note: `merge` returns sync's `Outcome`; the extracted step needs either a shared outcome type or a mapping in each caller (planner's call).

**D-25 fetch-failure predicate** -- copy the error-matching shape of `workspace_branch_of` (L728-737):
```rust
fn workspace_branch_of(err: &model::Error) -> Option<&[u8]> {
    match err {
        model::Error::WorkspaceBranchMissing { branch }
        | model::Error::ManifestMissing { branch } /* ... */ => Some(branch),
        _ => None,
    }
}
```
Match `model::Error::Git(git::Error::GitFailed { argv, .. } | git::Error::GitTimedOut { .. })` whose argv starts with `FETCH_ARGS` (`src/git/merge.rs` L751-758: `["fetch","--porcelain","--verbose","--no-tags","--refmap=","--end-of-options"]`; currently private, needs `pub(crate)` or a predicate in `git`).

---

### `src/worktree/report.rs` (formatter, transform)

**Analog:** `src/sync/report.rs`

**Module doc + imports** (L1-23):
```rust
//! ... Every byte value in prose goes through `git::c_quote` ... in the JSON
//! payload every byte value goes through `json::bytes` instead. A printed
//! command appears only when `git::shell_word` (or, for a worktree path,
//! `git::shell_path`) renders its operand.
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use super::{Local, LocalStatus, Outcome, Refusal, Report};
use crate::git::{ObjectId, PendingOperation, c_quote, shell_path, shell_word};
use crate::json::{self, Value};
const PREFIX: &str = "wsx sync: ";
```

**Human struct + quoting helpers** (L25-43): `Human { diagnostics: Vec<String>, verdict: Option<String> }`, `quoted`, `quoted_path`.

**Printed fix command with fallback** (L318-333) -- every D-20/D-27 printed path, `git merge --continue` (D-11), `git worktree unlock <path>` (D-29), `git update-ref` fix:
```rust
let word = report.worktree.as_deref().and_then(|path| shell_path(path.as_os_str().as_bytes()));
match word {
    Some(word) => { let command = format!("cd {word} && wsx sync"); lines.push(format!("\t{command}")); (lines, Some(command)) }
    None => { lines.push(format!("{aborted_line} run wsx sync in that worktree.")); (lines, None) }
}
```

**human()** (L394-419): verdict per outcome; a refusal has no verdict and pushes its lines to diagnostics with `PREFIX` on the first.

**JSON payload** (L421-516): `nullable_id`, `nullable_path`, `refusal_json` -> `{kind, message, paths, aborted, fix}` (L433-460); `json(report)` returns `Vec<(&'static str, Value)>` with every member present, `null`/empty where not applicable (L478-516). `new`'s D-07 `sync` field nests or summarises `sync::report::json`.

---

### `src/worktree/landed.rs` (utility, batch) -- partial analog

**Ancestry/history child pattern:** `src/git/merge.rs` `is_ancestor` L75-99 -- `self.history_read(git, argv)` returns `(argv, output)`; map exit 0/1 to a value and anything else to `Error::GitFailed { argv, status, stderr }`. Use the same for `merge-base`, `rev-list`, `diff-tree --stdin -p --no-renames`, `patch-id --stable` (D-13: git binary; RESEARCH Pattern 5 steps 1-6, always `git --literal-pathspecs`, plumbing only).
```rust
let (argv, output) = self.history_read(git, vec!["merge-base".into(), "--is-ancestor".into(),
    ancestor.to_string().into(), descendant.to_string().into()])?;
match output.status.code() {
    Some(0) => Ok(true), Some(1) => Ok(false),
    status => Err(Error::GitFailed { argv, status, stderr: output.stderr }),
}
```
**Personal-path filter:** `Model::is_personal` (`src/model/mod.rs` L897-902); for D-09's only-path set excluding built-ins copy `carried_only_paths` (`src/check/mod.rs` L147-170):
```rust
let builtins = model.builtins();
let paths: BTreeSet<&[u8]> = model.manifest.entries.iter()
    .filter(|entry| entry.kind == EntryKind::Only)
    .map(|entry| entry.path.as_slice())
    .filter(|path| !builtins.iter().any(|builtin| covers(builtin, path)))
    .collect();
```
No existing code computes patch-ids; use RESEARCH Pattern 5 and its measured cases A,B,C,E,F,H,J (D-22: patch-id match wins over the content fallback).

---

### `docs/json/{new,update,land,rm}.v1.schema.json` (contract)

**Analog:** `docs/json/sync.v1.schema.json`
- Top (L1-18): `$schema` draft 2020-12, `title: "wsx <cmd> --json, schema version 1"`, `description` naming exits, `oneOf` of outcome `$defs` plus `failure`.
- `$defs.bytes` / `nullable_bytes` (L19-50): copy verbatim.
- `refused` def (L196-...): `required` lists every member, `command` and `schema_version` as `const`, `outcome: {const: "refused"}`.
- `refusal` def (L312-351): `{kind (enum), message, paths, aborted, fix (nullable_bytes)}`; each new command lists its own kinds.
- After adding files, pin each blob in `tests/harness/contract.rs` `SCHEMA_PINS` (L2097-2101; array length 3 -> 7).

---

### `src/cli/commands.rs` (config table) and `src/cli/mod.rs` (controller)

**Table** (`commands.rs` L8-54): add `CommandId::{New, Update, Land, Rm}` with doc comments naming the requirement, and `CommandSpec { id, name, schema_version: 1, operands: &["branch"] }`. RESEARCH Pitfall 6: add a flags field (e.g. `flags: &'static [&'static str]`) for `--no-sync` / `--force`; the file must stay free of crate references (L1-6, read by contract tests via `#[path]`), and every `CommandSpec` literal, incl. `tests/harness/contract.rs` L2284-2289, gains the field.

**Parser** (`mod.rs` L98-144): only `--json` is a flag; extend the loop at L120-135 so an arg in `spec.flags` sets a flag (duplicate -> usage error like L121-124) instead of becoming an operand. `Parsed::Command` (L75-79) gains the flag set.

**Dispatch** (`mod.rs` L54-63): one match arm per id, operand-count fallback arm like L59-62.

**Run function** (`mod.rs` L316-354) -- copy per command:
```rust
fn run_sync(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match sync_here() {
        Ok(report) => {
            let human = sync::report::human(&report);
            for line in &human.diagnostics { sinks.diagnostic(line); }
            if let Some(verdict) = &human.verdict && let Err(code) = sinks.verdict(verdict) { return code; }
            let class = if report.refuses() { ExitClass::Problems } else { ExitClass::Success };
            sinks.finish(class, || envelope(spec, sync::report::json(&report)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || failure(spec, classified.kind, err.to_string(), classified.class))
        }
    }
}
fn sync_here() -> Result<sync::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io { what: "read the current directory".to_owned(), source })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    sync::run(&repo, &git)
}
```
Branch operand validation (D-28): `git::is_branch_name` (`src/git/refs.rs` L59-65) before `*_here`; failure goes through `usage_error` (exit 2), argv shown with `shown()` (L93-95, C-quoted).

---

### `src/git/worktrees.rs` and `src/git/merge.rs` (git adapter helpers)

**Listing child** (`worktrees.rs` L31-47): named `const X_ARGS: [&str; N]`, `git.run(cwd, ARGS)?`, parse failure -> `Error::GitBadOutput { argv, problem }`. `WorktreeEntry` (L15-29) already has `path`, `branch` (full ref), `prunable`, `locked` (use `locked` for D-29's refusal).

**Status child in a worktree** (`worktrees.rs` L54-60) -- `tracked_changes(git, worktree)` runs `git status` with `STATUS_ARGS` (L233) in that worktree; doc says "Untracked and ignored files never count". `rm`'s untracked count (D-29) and ignored count (D-23) need a sibling helper with its own args const.

**Write children:** `update_ref` / `update_ref_logged` (`merge.rs` L101-133) -- `old: None` = create-only, `--no-deref`, reflog when logged. Record write = `update_ref_logged(git, b"refs/wsx/new/<b>", &fork, None, reason)`. Branch/record delete needs a CAS `-d <name> <old>` sibling over the same `update_ref_argv`.

**Merge in another worktree** (`merge.rs` L411-451): `merge_in` neutralises `branch.<b>.mergeOptions` via `GIT_CONFIG_*` on the child and `LC_ALL=C`, deadline `MERGE_DEADLINE`, `git.run_output_within(worktree, argv, &[], &set, deadline)`. The ff-only merge (D-10, D-29) copies this env and deadline with `--ff-only` argv.

---

### `src/model/mod.rs` (model, recorded set D-05)

`resolve` (L440-473) builds `patterns` and runs one `repo.list_refs(git, &patterns)` (L453-455); `candidates` (L553-570) drops names in `recorded` (L565). Add `refs/wsx/new/` to the patterns and union its short names into `recorded` inside `resolve` -- never a second listing child (`resolve_spawns_four_git_children_in_its_own_worktree`, L4530 per RESEARCH). Prefix constant style: `CANDIDATE_PREFIXES` L526-528 (trailing slash documented). Callers then stop passing `&BTreeSet::new()`: `src/check/mod.rs` L119-120, `src/guard/mod.rs` L132-133, `src/sync/mod.rs` L247-248 (each carries the comment "The recorded set stays empty until phase 8 records workspace branches." -- remove it). Test-only `BTreeSet::new()` calls (`src/sync/mod.rs` L1219, L2469, L2526, L4657) depend on the signature choice.

---

### `src/git/testing.rs` `rerun_scrubbed` (#42, D-01)

Current (L1083-1120): returns `false` early when no local-env var is present (L1092-1097); otherwise builds `env` = runner env minus `local`, pushes `RERUN_VAR` (L1042, `"WSX_TEST_RERUN"`), `reexec(&test, &env, &cwd, b"")`, asserts exit 0 and the `rerun` marker. D-01 makes the re-exec unconditional (child still returns `false` when `RERUN_VAR` is set) and adds scratch keys, matching `hermetic_env` (L127-147):
```rust
pair("HOME", home.as_os_str()),
pair("GIT_CONFIG_GLOBAL", home.join(".gitconfig").as_os_str()),
pair("GIT_CONFIG_NOSYSTEM", OsStr::new("1")),
pair("XDG_CONFIG_HOME", home.join(".config").as_os_str()),
```
Scratch home from `scratch_root()` (L63-67, `<target>/tmp`), not `/tmp`. Controls copy the subject/control pair `rerun_scrubbed_discovers_the_fixture_under_a_runner_git_dir` (L1621-1639) / `a_runner_git_dir_redirects_unscrubbed_discovery` (L1643-...) using `decoy_env`, `run_discovery_child`, `marker`, `failed_run`.

### #43 maintenance (D-02)

`GLOBAL_CONFIG` (`src/git/testing.rs` L43-61) already sets `[maintenance] auto = false` and `[gc] auto = 0` for every `Scratch` child, so in-process fixtures built with `Scratch`/`git_ok`/`commit_all` are covered. D-02 applies to fixtures or controls that commit outside that env (the 06-06 block, `.planning/phases/06-pre-push-guard/deferred-items.md` L10-15): add `-c maintenance.auto=false`. Proof pattern: `fixture_commits_start_no_background_maintenance` (L1697) / `auto_maintenance_start_is_visible_in_the_trace` (L1709-1721) via `commit_starts_auto_maintenance` (L1675).

### `src/git/mod.rs` `ForeignOwner` Display (#44, D-03 + D-27)

Current (L380-386) prints `path.display()` unquoted inside `git config --global --add safe.directory {path}`. Copy the `shell_path` + fallback shape from the same file L589-592:
```rust
match shell_path(bytes) {
    Some(word) => write!(f, ":\n\tgit -C {word} status"),
    None => write!(f, " with git status in that worktree."),
}
```
Existing expected string to update: `error_messages_name_their_cause` L1125-1133. Paste test + must-fire control: copy `src/git/quote.rs` `pasted_command_removes_a_ref_named_with_shell_syntax` (L247-269, asserts `!dir.join("marker").exists()`) and `display_quoting_leaves_a_command_substitution_live` (L271-290, asserts the marker exists), using `run_pasted`.

---

### In-module tests for `src/worktree/*`

**Analog:** `src/sync/mod.rs` tests (L1157-1320)
```rust
mod tests {
    use super::*;
    use crate::exit;
    use crate::git::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};
    fn ok<T>(result: Result<T, String>) -> T { result.unwrap_or_else(|err| panic!("{err}")) }
    fn open(scratch: &Scratch, path: &Path) -> (Repo, Git) { /* Repo::discover + Git::for_repo(scratch.env.clone(), &repo) */ }
    fn workspace_repo(scratch: &Scratch) -> PathBuf { /* source on develop, clone work, workspace/dev with notes/ + .wsx.conf "only notes", wsx.sourceBranch, canonicalize, assert model resolves */ }
    #[test]
    fn workspace_repo_syncs() {
        if testing::rerun_scrubbed() { return; }
        let scratch = Scratch::new("sync-control").expect("scratch");
        ...
```
Refusal assertion helper shape: `refused_before_moving` (L1290-1311) -- asserts `exit::classify(&err).kind` and that branch tips did not move. The `workspace_repo` fixture is private to sync's tests; reuse needs it moved to a shared test module or copied (planner's call). `discovering_suites_are_the_modules_that_rerun_scrubbed` scans only `src/git` and `src/model` (RESEARCH Pattern 8).

### `tests/harness/worktree.rs` (harness)

Fixture step style (L434-465 `topic_landed`): `fixture.git_ok(WORK, [...])`, `fixture.write`, `fixture.commit`, `fixture.git_tick`. D-26: add an `update-ref refs/wsx/new/feature/topic` step and the record in the removed outcome (`RefsExpect::exactly`, L513-528); add an unrecorded control via `.control(Role::Counterpart, ...)` (L533). Enable rust by editing the `scenarios!` block (L537-543); RESEARCH Pitfall 8: non-zero cases need `rust_stderr`, sync-running cases need `.rust_refs(record_at(...))`.

### `tests/cli.rs` (binary usage tests, CONF-06/D-28)

Copy `assert_pre_push_usage` (L145-162): `run_wsx(args)`, assert exit `Some(2)`, empty stdout, stderr contains the problem and the usage line. One `#[test]` per case (L164-180), e.g. `new @{-1}`.

## Shared Patterns

### Model first, replace refs off
**Source:** `src/sync/mod.rs` L245-249. **Apply to:** every `run` in `src/worktree/mod.rs` (D-20).

### Refusal vs error
**Source:** `src/sync/mod.rs` `Refusal` + `kind()` L139-187; `src/cli/mod.rs` L328-333 (refuses -> `ExitClass::Problems` = 1), errors through `exit::classify` -> `of_git` (`src/exit.rs` L136-176). New `git::Error` variants need a row in `of_git` (and the exit-codes doc test at `src/exit.rs` L784 reads `docs/exit-codes.md`). **Apply to:** all four commands.

### Quoting printed commands
**Source:** `src/git/quote.rs` `shell_word` L54-67 (refs, no space) and `shell_path` L82-95 (paths, space allowed); both `Option`, `None` -> prose fallback. Prose uses `c_quote`. JSON uses `json::bytes`. **Apply to:** every printed fix line (D-20, D-27).

### Exact refs, CAS writes
**Source:** `src/sync/mod.rs` `branch_ref`/`read_ref` L225-237; `src/git/merge.rs` `update_ref*` L101-133. **Apply to:** record write/delete, branch delete (never `git branch -d/-D`, RESEARCH Anti-Patterns).

### Environment on the child only
**Source:** `src/git/merge.rs` `merge_in` L437-450 (`set` array passed to `run_output_within`). **Apply to:** ff-only merge, any config override, #42 scrub (no `set_var`, `clippy.toml`).

### Test gate
`if testing::rerun_scrubbed() { return; }` first in every in-process discovering test (`src/sync/mod.rs` L1315-1317); one scenario per test with a must-flip control.

## No Analog Found

| File | Role | Data Flow | Reason |
|---|---|---|---|
| `src/worktree/landed.rs` (patch-id core) | utility | batch | No code runs `git patch-id` or `diff-tree --stdin -p`; use RESEARCH Pattern 5 for the algorithm, analogs above only for child/err plumbing |

## Metadata

**Analog search scope:** `src/{cli,sync,git,model,check,guard}`, `src/exit.rs`, `docs/json/`, `tests/harness/{worktree,contract}.rs`, `tests/cli.rs`
**Files scanned:** 18
**Pattern extraction date:** 2026-12-08
