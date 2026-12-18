# Phase 12: Workspace initialization - Pattern Map

**Mapped:** 2026-12-18
**Files analyzed:** 24 new or modified files (plus the INIT-04 evidence files, which are not code)
**Analogs found:** 23 / 24 (every code, doc, schema and test file has a tracked in-repo analog; only the evidence records have none)

All analog paths below are git-tracked (checked with `git ls-files` this session); none is a mirror. Line numbers are from the tree at `c4130e1` on `feature/phase-12-scope`.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/init/mod.rs` (new) | service (command orchestrator) | request-response (read-only preview, optional write) | `src/check/mod.rs` `run` + `src/sync/mod.rs` `Report`/`Outcome`/`Refusal` | exact (check) / role-match (sync) |
| `src/init/propose.rs` (new) | utility | transform (flags/presets/file -> entries -> bytes -> parse) | `src/model/manifest.rs` + `src/check/mod.rs` `judge_entry`/`distinct_entries` | exact |
| `src/init/presets.rs` (new) | config (const data) | transform (name filter) | `src/model/mod.rs` `CANDIDATE_PREFIXES`/`CHAIN` consts | role-match |
| `src/init/apply.rs` (new) | service | file-I/O + git writes (commit, ref transaction) | `src/cut/mod.rs` `TempWorktree` + publish; `src/sync/mod.rs` `holder_checks`/`verified_merge` | exact |
| `src/init/report.rs` (new) | component (renderer) | transform (Report -> human lines + JSON) | `src/check/report.rs`; `src/sync/report.rs` `refusal_json`; `src/cli/mod.rs` `install_hooks_human` | exact |
| `src/model/mod.rs` (modify: `resolve_init`) | model | request-response (config + ref listing + batch read) | same file: `resolve`, `build`, `integration`, `destination` | exact |
| `src/git/config.rs` (modify: locked `wsx.*` writer) | service (git layer) | file-I/O (lock, candidate, rename) | same file: `register_hooks`, `publish_registration`, `classify_registration`, `OwnedLock`, `Candidate` | exact |
| `src/cli/commands.rs` (modify) | config (command table) | — | same file, `Cut` entry with value flags | exact |
| `src/cli/mod.rs` (modify) | controller | request-response | same file: `parse`, `run_cut`, `cut_here`, `run_install_hooks` | exact |
| `src/check/mod.rs` (modify: visibility) | service | — | same file: `unclassified_additions` already `pub(crate)` | exact |
| `src/main.rs` (modify: `mod init;`) | config | — | same file | exact |
| `src/exit.rs` (modify only if a new `model::Error` variant is added) | utility | — | same file `classify` | exact |
| `src/git/worktrees.rs` or a small shared module + `src/cut/mod.rs` (move `TempWorktree`) | utility (git layer) | file-I/O | `src/cut/mod.rs` lines 1348-1350, 1495-1569 | exact |
| `docs/init.md` (new) | doc | — | `docs/sync.md`, `docs/cut.md`, `docs/guard.md` (`### The config lock`) | role-match |
| `docs/json/init.v1.schema.json` (new) | config (schema) | — | `docs/json/install-hooks.v1.schema.json` (outcome + refusal), `docs/json/check.v1.schema.json` (problems, integration) | exact |
| `docs/exit-codes.md` (modify) | doc | — | same file, install-hooks wording in the class table | exact |
| `docs/json/README.md` (modify) | doc | — | same file, command table rows | exact |
| `docs/legacy-wsx.md` (new, or a section of `docs/init.md`) | doc | — | content source `.planning/LEGACY-WSX.md` (tracked, workspace-only); style `docs/sync.md` | role-match |
| `tests/harness/init.rs` (new) | test (black box) | request-response + repo state snapshots | `tests/harness/install_hooks.rs` (plain `#[test]` with a `Lab`), `tests/harness/check.rs` (scenario registry) | exact |
| `tests/harness/main.rs` (modify) | test config | — | same file lines 23-38 and 61 | exact |
| `tests/harness/fixture.rs` (modify: uninitialized builder) | test utility | — | same file `RepoConfig` builders (141-164) and `build` (224-299) | exact |
| `tests/harness/contract.rs` (modify) | test (contract) | — | same file `install_hooks_cases` (3776+), exhaustive matches (9120, 9648), `SCHEMA_PINS` (9905) | exact |
| `tests/cli.rs` (modify) | test (usage) | — | same file `cut_with_allow_dirty_twice_exits_with_usage` (499-510) | exact |
| `.planning/phases/12-workspace-initialization/*` evidence (gsd-core, gsd-pi snapshots) | evidence record | batch (snapshot A, run, snapshot B) | none | no analog |

---

## Pattern Assignments

### `src/init/mod.rs` (service, request-response)

**Analog:** `src/check/mod.rs` (the preview half), `src/sync/mod.rs` and `src/cut/mod.rs` (the report/outcome/refusal shape and usage problems).

**Module doc + imports pattern** (`src/check/mod.rs` lines 1-25). Every command module opens with a `//!` doc saying what it reads, in which order, and what it never touches; imports come from `crate::git` re-exports and `crate::model`:
~~~rust
//! The divergence check (DIV-01): how the workspace branch differs from the
//! integration branch, judged against the manifest.
//!
//! The check reads the repository model first (`model::resolve`, which
//! refuses replace refs before any object is read), then the tree diff
//! between the two tips that model recorded. It never reads HEAD, the index
//! or the working tree (D-02), and it writes nothing. ...

pub mod hooks;
pub mod report;
pub mod staleness;

use std::collections::BTreeSet;
use crate::git::{
    ChangeKind, Git, MODE_SYMLINK, ObjectId, Repo, TreeChange, c_quote, epoch_seconds,
};
use crate::model::manifest::{Entry, EntryKind, covers, encode_path};
use crate::model::{self, Model, RepoModel};
~~~
Init's doc must state the preview writes nothing (D-01) and lists the apply write order (D-13).

**Core pipeline pattern** (`src/check/mod.rs` lines 123-151). Copy this order exactly for the preview, swapping `model::resolve` for the new `model::resolve_init` and building the candidate `Model` from the proposal (D-05):
~~~rust
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let resolved = model::resolve(repo, git)?;
    let configured = matches!(resolved, RepoModel::Configured(_));
    let model = resolved.require()?;
    // From the integration tip, so `Added` is a workspace-only path (D-01).
    let changes = repo.tree_diff(&model.integration.tip, &model.workspace_tip)?;
    let carried = carried_only_paths(repo, git, &model)?;
    let mut problems = evaluate(&model, &changes, &carried);
    let (hooks, hook_problems) = check_hooks(repo, git, &model)?;
    problems.extend(hook_problems);
    ...
    let undeclared = problems.iter().any(|problem| problem.kind.group() == 0);
    let integration_merged = !undeclared
        || repo
            .is_ancestor(git, &model.integration.tip, &model.workspace_tip)
            .unwrap_or(true);
~~~
- `integration_merged` is the signal D-24 needs for the `git merge <base-remote>/<integration>` next step.
- `hook_problems` are reported as non-blocking information (D-23), not as unclassified paths.

**Report / outcome / refusal shape** (`src/sync/mod.rs` lines 91-186). Init's `Report` copies: a struct of what was read, an `Outcome` enum, a `Refusal` enum with `kind()` returning the JSON name, and `refuses()` used by the CLI to pick exit 1:
~~~rust
impl Report {
    /// Whether sync refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }
}
pub enum Outcome {
    Merged { commit: ObjectId },
    UpToDate,
    Refused(Refusal),
}
impl Refusal {
    /// The refusal's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::NotCheckedOut => "not_checked_out",
            ...
            Refusal::SyncInProgress { .. } => "sync_in_progress",
        }
    }
}
~~~
Init outcomes (D-16): preview ready / preview not ready / applied / keys completed / `already_initialized` / refused. Refusal kinds (D-16 + research A5): unclassified paths, invalid declaration, existing manifest invalid, config conflict, locked config, workspace moved, plus `operation_in_progress`, `commit_failed`, `hook_changed_commit`.

**Builder-style refusal** (`src/cut/mod.rs` lines 219-230):
~~~rust
pub(crate) fn refuses(&self) -> bool {
    matches!(self.outcome, Outcome::Refused(_))
}
fn refuse(mut self, reason: Refusal) -> Self {
    self.outcome = Outcome::Refused(reason);
    self
}
~~~

**Usage problems discovered after repository reads** (D-03 remote-prefixed `--base-ref`; `--manifest` exclusivity can be checked in the CLI before any read). Copy `src/cut/mod.rs` line 100 and its return type at line 430:
~~~rust
/// Why a valid branch operand cannot name the PR branch in this repository.
pub(crate) struct UsageProblem(pub(crate) String);
// run signature:
) -> Result<Result<Report, UsageProblem>, model::Error> {
~~~
and the CLI side at `src/cli/mod.rs` lines 655-658 turns it into exit 2.

**Test-only injection point** for the concurrent-move test (`src/cut/mod.rs` lines 836-837 call site, 1582-1607 definition):
~~~rust
    #[cfg(test)]
    tests::inject(tests::Stage::BeforePublish);
...
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) enum Stage { AfterReplay, BeforePublish }
    type Hook = Box<dyn FnMut(Stage)>;
    thread_local! {
        static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
    }
    pub(super) fn inject(stage: Stage) {
        HOOK.with_borrow_mut(|hook| { if let Some(hook) = hook { hook(stage); } });
    }
~~~

**Unit-test model builder** (`src/check/mod.rs` lines 380-414: `model_with`/`model_of` build a `Model` with literal `ObjectId::for_test` ids and manifest entries). Reuse it to test "accepted proposal == `check::evaluate` empty" without a repository.

---

### `src/init/propose.rs` (utility, transform)

**Analog:** `src/model/manifest.rs` (the only encoder/parser) and `src/check/mod.rs` entry judgement.

**Manifest API to call, never re-implement** (`src/model/manifest.rs`):
- `pub fn parse(bytes: &[u8]) -> Result<Manifest, ParseError>` (line 180); refuses over `MAX_MANIFEST_BYTES = 65_536` first (line 22, 181-187) and refuses `only`/`modified` overlap (`Problem::Overlap`, lines 199-210). Same-kind nesting and duplicates pass (doc at 227-231), so D-08's redundancy rule is init's own.
- `pub fn normalize_path(path: &[u8]) -> Result<Vec<u8>, Problem>` (lines 298-317) for every `--only`/`--modified` value.
- `pub fn encode_path(path: &[u8]) -> Vec<u8>` (lines 325-331) for every emitted line.
- `pub fn covers(entry: &[u8], path: &[u8]) -> bool` (lines 348-351).
- `EntryKind::keyword()` (lines 35-44) gives `"only"`/`"modified"` for the line prefix.

**Round-trip line format** (from the proptest at `src/model/manifest.rs` lines 429-445):
~~~rust
fn any_git_path_round_trips(path in git_path(), trailing_slash in any::<bool>()) {
    ...
    let manifest = parse(&only_line(&encode_path(&written))).expect("an encoded path parses");
    ...
    let shared = [&b"shared "[..], &encode_path(&written), b"\n"].concat();
~~~
Emit `[kind.keyword().as_bytes(), b" ", &encode_path(path), b"\n"].concat()` per entry, then `parse` the concatenation and compare `(kind, path)` pairs before any write (D-06). Copy the `proptest!` + `property_config()` setup (lines 369-433) for `init::propose::tests::proposal_round_trips`.

**Judgement helpers to mirror for init-only rules** (`src/check/mod.rs` lines 295-339 and 355-371):
~~~rust
fn distinct_entries(entries: &[Entry]) -> Vec<&Entry> {
    let mut seen = BTreeSet::new();
    entries
        .iter()
        .filter(|entry| seen.insert((&entry.kind, entry.path.as_slice())))
        .collect()
}
...
/// Whether a `modified` entry of `model`'s manifest names exactly `path`.
fn declared_modified(model: &Model, path: &[u8]) -> bool {
    model.manifest.entries.iter()
        .any(|entry| entry.kind == EntryKind::Modified && entry.path == path)
}
~~~
D-25 (a `modified` entry must equal a Modified/TypeChanged/Deleted change path) is the `declared_modified` equality turned around. D-07 is check's `StaleOnly` (lines 324-327); report it, do not add a new lookup.

**Prose rendering of a path in a problem** (`src/check/mod.rs` lines 341-353, `redundant_detail`): `String::from_utf8_lossy(&encode_path(&entry.path))` for a manifest line, `c_quote` for prose.

---

### `src/init/presets.rs` (config, transform)

**Analog:** const name lists in `src/model/mod.rs` (line 693 and the `CHAIN` const) and `src/cli/commands.rs` consts.
~~~rust
/// The prefixes a workspace-branch candidate is listed under, each with its
/// trailing slash, since a prefix without one also matches `workspace-x`.
const CANDIDATE_PREFIXES: [&[u8]; 2] = [b"refs/heads/workspace/", b"refs/heads/personal/"];
~~~
- Write `const AGENTS: [&[u8]; N]` and the `.gsd` byte prefix plus `.planning` as byte-string consts with a doc comment per list.
- **Hard constraint (D-22, `tests/if02_scan.rs` lines 93-101):** no literal may equal `.claude` or `.codex` as a path component or contain `devflow.toml`, `ROADMAP.md`, `STATE.md`, `.planning/config.json`. The scan reads consts too (doc lines 1-30). `.planning` alone is allowed (line 15-16). Do not build those names at run time.
- Filtering uses `covers`/exact top-level name match over `TreeChange` paths whose `kind` is `ChangeKind::Added` and that are absent from the integration tip (D-09).

---

### `src/init/apply.rs` (service, file-I/O + git writes)

**Analog:** `src/cut/mod.rs` (temp worktree, prepared ref transaction, holder re-check), `src/sync/mod.rs` (holder checks, post-write verification).

**Holder discovery and operation-in-progress refusal** (`src/sync/mod.rs` lines 632-658 and 666-686). Init calls `sole_holder_of` directly (it is `pub(crate)`) and then `pending_operation`, but must NOT copy sync's dirty-worktree refusal (D-14 preserves dirty changes):
~~~rust
    let Some(holder) = sole_holder_of(repo, git, list, workspace_ref)? else {
        return Ok(Err(Refused { refusal: Refusal::NotCheckedOut, worktree: None }));
    };
    let unclean = match repo.pending_operation(git, &holder.path)? {
        Some(operation) => Some(Refusal::OperationInProgress { operation }),
        None => { /* sync's tracked_changes check: init omits this */ }
    };
...
pub(crate) fn sole_holder_of<'a>(repo: &Repo, git: &Git, list: &'a [WorktreeEntry], full_ref: &[u8])
    -> Result<Option<&'a WorktreeEntry>, git::Error> {
    ...
    refuse_stale_holders(repo, &holders)?;
    if holders.len() > 1 {
        return Err(git::Error::CheckedOutTwice { ... });
    }
    Ok(holders.first().copied())
}
~~~
`list` comes from `repo.worktree_list(git)` (`src/git/worktrees.rs` line 70).

**Temporary worktree for a branch not checked out** (`src/cut/mod.rs` lines 1348-1350, 1495-1569). Research says move this to a shared place rather than copy it; init uses root `common_dir().join("wsx/init")`:
~~~rust
fn cut_root(repo: &Repo) -> PathBuf {
    repo.common_dir().join("wsx/cut")
}
struct TempWorktree<'a> { repo: &'a Repo, git: &'a Git, cwd: &'a Path, path: PathBuf, owner: Option<CutLock> }
impl<'a> TempWorktree<'a> {
    fn create(repo: &'a Repo, git: &'a Git, cwd: &'a Path, base: &ObjectId) -> Result<Self, Error> {
        let root = cut_root(repo);
        fs::create_dir_all(&root)...;
        let pid = std::process::id();
        for index in 0_u64.. {
            let path = root.join(format!("{pid}-{index}"));
            ... // skip existing, create owner lock with create_new
            repo.worktree_add_detached(git, cwd, &temp.path, base)?;
            return Ok(temp);
        }
        unreachable!(...)
    }
    fn finish(mut self) -> Result<(), Error> { self.remove() }
}
impl Drop for TempWorktree<'_> {
    fn drop(&mut self) { if self.owner.is_some() { let _ = self.remove(); } }
}
~~~
`worktree_add_detached` / `worktree_remove_replay` (`src/git/worktrees.rs` lines 125-171) run through `replay_child` with hooks silenced; the commit itself must be a plain `git.run` so hooks and signing apply (D-14). Main worktree as `cwd`: `repo.main_worktree(git)?` (`src/cut/mod.rs` line 622).

**Expected-old ref publication with holder re-check between prepare and commit** (`src/cut/mod.rs` lines 836-852; `src/git/transaction.rs` lines 23-39, 94-100, 159-180):
~~~rust
    #[cfg(test)]
    tests::inject(tests::Stage::BeforePublish);
    match repo.prepare_ref_transaction(git, &cwd, Some(reason), &updates) {
        Ok(transaction) => {
            // D-04: the prepared locks do not stop a checkout elsewhere.
            if let Some(worktree) = pr_branch_holder(repo, git, &pr_ref)? {
                transaction.abort();
                return Ok(Ok(report.refuse(Refusal::PrBranchCheckedOut { worktree })));
            }
            ...
            if let Err(error) = transaction.commit() { /* re-read exact names before deciding */ }
~~~
with `RefUpdate::Update { name: b"refs/heads/<ws>", new: N, old: T }`. A failed `prepare` (old value moved) is the "workspace moved" refusal.

**Post-commit verification** (`src/sync/mod.rs` lines 1075-1111, `verified_merge`). Init's `verified_init_commit` follows the same shape: read the exact ref, compare `commit_parents` to `[T]`, then (init-specific) `tree_diff(T, N)` is exactly one `Added .wsx.conf` and the blob bytes equal the proposal; on mismatch return a refusal and write no config:
~~~rust
    let problem = match read_ref(repo, git, workspace_ref).map_err(unread)? {
        None => format!("{branch} no longer exists"),
        Some(at) if &at == previous_tip => format!("{branch} is still at {at}"),
        Some(at) => {
            let parents = repo.commit_parents(git, &at).map_err(unread)?;
            if parents == [previous_tip.clone(), tip.clone()] {
                return Ok(at);
            }
            ...
        }
    };
~~~
`read_ref` is `pub(crate)` at `src/sync/mod.rs` lines 230-240; `branch_ref` at 225-227.

**Checked-out commit sequence** (research `Code Examples`, verified on git 2.56.1): `OpenOptions::create_new` for `.wsx.conf` (mode 0644), `git --literal-pathspecs add --force -- .wsx.conf`, `git --literal-pathspecs commit --only --quiet -m MSG -- .wsx.conf`; on non-zero exit with the branch still at T, `git --literal-pathspecs reset -q -- .wsx.conf` and remove the file only if its bytes are unchanged. `create_new` file pattern: `src/git/config.rs` lines 874-883 (`OwnedLock::acquire`).

---

### `src/init/report.rs` (component, transform)

**Analog:** `src/check/report.rs` (problems + integration), `src/sync/report.rs` (outcome + refusal member), `src/cli/mod.rs` `install_hooks_human`/`install_hooks_json` (config conflict and locked wording).

**Imports and quoting helpers** (`src/check/report.rs` lines 1-36):
~~~rust
//! ... Every byte value in prose goes through `git::c_quote` ...; a path
//! suggested as a manifest line goes through `manifest::encode_path` ...
//! In the JSON payload every byte value goes through `json::bytes` instead (D-09).
use crate::git::c_quote;
use crate::json::{self, Value};
use crate::model::MANIFEST_NAME;
use crate::model::manifest::encode_path;

pub struct Human { pub diagnostics: Vec<String>, pub verdict: String }
fn quoted(bytes: &[u8]) -> String { String::from_utf8_lossy(&c_quote(bytes)).into_owned() }
fn encoded(path: &[u8]) -> String { String::from_utf8_lossy(&encode_path(path)).into_owned() }
~~~
D-17 asks for `shell_path` in path display and the next-command text: `crate::git::{shell_path, shell_word}` (re-exported at `src/git/mod.rs` line 46; `quote.rs` lines 54, 82, both return `Option<String>`, so handle `None` as sync does for its override command).

**Human lines** (`src/check/report.rs` lines 73-120): diagnostics prefixed `"wsx check: "`, one indented line per problem, verdict last; the not-merged guidance at 99-104 is the model for D-24's merge guidance (init names plain `git merge`, not `wsx sync`).

**JSON payload in fixed key order** (`src/check/report.rs` lines 162-191):
~~~rust
pub fn json(report: &Report) -> Vec<(&'static str, Value)> {
    let integration = &report.integration;
    vec![
        ("configured", Value::Bool(report.configured)),
        ("workspace", Value::Object(vec![
            ("branch", json::bytes(&report.workspace_branch)),
            ("tip", Value::Str(report.workspace_tip.to_string())),
        ])),
        ("integration", Value::Object(vec![
            ("branch", json::bytes(&integration.branch)),
            ("ref", json::bytes(&integration.full_ref)),
            ("tip", Value::Str(integration.tip.to_string())),
        ])),
        ...
        ("problems", Value::Array(report.problems.iter().map(problem_json).collect())),
    ]
}
~~~
Every member present on every outcome, `null` or empty where it does not apply (sync's rule, `src/sync/report.rs` lines 486-488).

**Refusal member** (`src/sync/report.rs` lines 443-470):
~~~rust
    Value::Object(vec![
        ("kind", Value::Str(refusal.kind().to_owned())),
        ("message", Value::Str(lines.join("\n"))),
        ("paths", Value::Array(paths)),
        ("aborted", aborted),
        ("fix", command.map_or(Value::Null, |command| json::bytes(command.as_bytes()))),
    ])
~~~

**Config conflict / locked wording** (`src/cli/mod.rs` lines 1041-1076 human, 1126-1151 JSON): conflicts listed as `key (scope, origin): reason`; locked names the lock path and says to rerun once the writer finishes. Init's D-13 conflict additionally names the value (D-13 says "naming the key, its value, scope and origin"), unlike install-hooks which never prints values; keep values through `json::bytes`/`c_quote`.

---

### `src/model/mod.rs` (model, request-response) - add `resolve_init`

**Analog:** same file. `resolve` (lines 609-642), `build` (837-897), `integration` (1117-1186), and `destination` (662-673) as the precedent for a second public entry point over the private helpers.

**Entry point shape** (lines 609-642):
~~~rust
pub fn resolve(repo: &Repo, git: &Git) -> Result<RepoModel, Error> {
    let config = repo.read_config(git)?;
    let source = single(&config, SOURCE_BRANCH)?;
    if let Some(branch) = &source && !git::is_branch_name(branch) {
        return Err(Error::NotABranchName { key: SOURCE_BRANCH, value: branch.clone() });
    }
    let mut patterns = workspace_patterns(source.as_deref());
    patterns.extend(listed_rungs(&config));
    let listing = repo.list_refs(git, &patterns);
    match source {
        Some(branch) => Ok(RepoModel::Configured(Box::new(build(repo, git, &config, &listing?, branch)?))),
        None => {
            let inferred = listing.map_err(Error::Git).and_then(|listing| {
                let mut names = candidates(&listing);
                if names.len() != 1 {
                    return Err(Error::WorkspaceCandidates { candidates: names });
                }
                build(repo, git, &config, &listing, names.remove(0))
            });
            ...
~~~
**Where `build` must diverge** (lines 868-887): `RootEntry::Absent => return Err(Error::ManifestMissing { branch })` is the line init must not hit; return the `RootEntry` to the caller instead (Absent -> propose, Blob -> parse for D-15, NotABlob -> existing_manifest_invalid). Keep `repo.refuse_replace_refs()?` before `read_tips` (line 847) and the `WorkspaceIsIntegration` checks (853-867).

**Overrides go through the same validators**: `single` (765-778), `remote` (803-809: a named undefined remote is `NoSuchRemote`), `branch_name(BASE_REF, value)` (1045), `integration` (1146-1157 for `baseRef` alone, the `CHAIN` loop 1158-1164, `<remote>/HEAD` 1165-1181 giving the bare `Integration.branch`). Sources for D-02: `flag` (override given), `config` (`single` returned `Some`), `inferred` (candidates / chain / remote HEAD), `default` (`default_remote`, lines 790-794).

**Error display convention**: existing messages end with `"\nRun wsx init."` (e.g. lines 506, 543); do not change them, tests pin them (`rendered.ends_with("\nRun wsx init.")` at 4209 and others).

---

### `src/git/config.rs` (service, file-I/O) - generalised locked key writer

**Analog:** same file. Extract the lock/candidate/publish core from `register_hooks` so both callers share it (research anti-pattern: do not copy it).

**Transaction skeleton** (lines 558-585):
~~~rust
    pub fn register_hooks(&self, cwd: &Path, change: HookChange) -> Result<Registration, Error> {
        let config = self.common_dir(cwd)?.join("config");
        let target = lock_target(&config)?;
        let lock_path = with_suffix(&target, ".lock");
        let Some(lock) = OwnedLock::acquire(&lock_path)? else {
            return Ok(Registration { config, outcome: RegistrationOutcome::Locked(lock_path) });
        };
        let records = self.reserved_hook_records(cwd, &config)?;
        let outcome = match (change, classify_registration(&records)) { ... };
        Ok(Registration { config, outcome })
    }
~~~
**Candidate edit loop** (lines 747-768): one `git config --file <candidate> --no-includes <key> <value>` per key via `self.run_without_var(cwd, &argv, "GIT_CONFIG")`, then `candidate.publish(mode, target, lock)`. For init, write only absent keys.

**Classifying read** (lines 607-697, `reserved_hook_records`): `git config -z --show-scope --show-origin --get-regexp` with `GIT_CONFIG` removed and tracing off, exit 1 with empty output = no records, `is_own_file` for `own`. Init's regexp: `^wsx\.(sourcebranch|baseref|baseremote|pushremote)$` (git matches lowercase canonical names, research Pattern 5). Unlike install-hooks, keep the value for the conflict report (D-13).

**Classification rule** (lines 776-811, `classify_registration`): `scope != "local" || !own` -> `OtherOrigin`; repeated -> `Repeated`; different value -> conflict. Init per key: own-file single equal -> keep; absent -> write; anything else -> conflict naming key, value, scope, origin.

**Lock and candidate types** (lines 827-995): `lock_target` (follows up to 5 symlinks), `with_suffix`, `OwnedLock` (create_new 0600, dev/ino identity, removed on drop only if still ours), `Candidate` (owner-only dir `<target>.wsx-candidate-<pid>-<nanos>`, `publish` syncs, verifies lock ownership, renames). These are private to the file today; either keep the new writer in `config.rs` or make them `pub(super)`.

---

### `src/cli/commands.rs` (config) - `CommandId::Init` and repeatable value flags

**Analog:** same file, lines 8-72 and the `Cut` entry (139-147):
~~~rust
pub const SCOPE_FLAG: &str = "--scope";
...
    CommandSpec {
        id: CommandId::Cut,
        name: "cut",
        schema_version: 2,
        operands: &[],
        optional_operand: Some("pr-branch"),
        value_flags: &[(SCOPE_FLAG, "scope"), (ALLOW_INCOMPLETE_FLAG, "reason")],
        flags: &[ALLOW_DIRTY_FLAG, FORCE_FLAG],
    },
~~~
- Add `/// `wsx init`: ... (INIT-01)` doc on the variant, one `pub const ..._FLAG` per new flag with a doc line, and the `Init` entry with `schema_version: 1`.
- D-21: add a per-flag repeatable marker (for example a `repeatable: &'static [&'static str]` field, empty for every existing command). The file must keep naming no other crate module (doc lines 1-6), because `tests/harness/main.rs` lines 24-26 includes it by `#[path]`.

---

### `src/cli/mod.rs` (controller, request-response)

**Analog:** same file.

**Grammar change** (lines 188-201): the repeat refusal to relax only for flags the spec marks repeatable:
~~~rust
        } else if let Some(&(flag, _)) = spec.value_flags.iter().find(|(flag, _)| {
            arg.as_bytes().split(|byte| *byte == b'=').next() == Some(flag.as_bytes())
        }) {
            if arg != flag {
                return Err(refused(format!("unknown flag {}", shown(arg))));
            }
            if values.iter().any(|(seen, _)| *seen == flag) {
                return Err(refused(format!("{flag} is given more than once")));
            }
            let value = rest
                .next()
                .filter(|value| !value.as_bytes().starts_with(b"-"))
                .ok_or_else(|| refused(format!("{flag} takes a value")))?;
~~~
Update the module doc (lines 5-9: "each of the command's own flags at most once") and `flag_names` (227-233) if usage should show repetition.

**Dispatch arm** (lines 63-101): add `(CommandId::Init, _) => run_init(spec, &sinks, InitArgs { ... })`, collecting repeated values with `values.iter().filter(|(flag, _)| *flag == ONLY_FLAG)` (the single-value lookup closure at 85-89 is the pattern).

**Pre-read usage errors** (lines 588-629 in `run_cut`): `--apply` with `--dry-run`, `--manifest` with `--only`/`--modified`/`--preset`, unknown preset name, `--workspace`/`--base-ref` not `git::is_branch_name`:
~~~rust
    if let Some(branch) = branch && !git::is_branch_name(branch.as_bytes()) {
        return usage_error(&Usage {
            problem: format!("{} takes a branch name git accepts, got '{}'", spec.name, shown(branch)),
            json_for: sinks.json.then_some(spec),
        });
    }
~~~
**Run body** (lines 630-672): `Ok(Ok(report))` -> human diagnostics, verdict, `ExitClass::Problems` when `report.refuses()` or the preview is not ready, else `Success`; `Ok(Err(UsageProblem))` -> `usage_error`; `Err(err)` -> `exit::classify` + `failure`. `init_here` copies `cut_here` (674-682):
~~~rust
fn cut_here(request: cut::Request) -> Result<Result<cut::Report, cut::UsageProblem>, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(), source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    cut::run(&repo, &git, request)
}
~~~
If the config writer needs `Git::with_own_worktree` like `install_hooks_here` (lines 997-1005), build that helper the same way.

---

### `src/check/mod.rs` (modify: visibility only)

Make `carried_only_paths` (line 157) `pub(crate)`, matching `unclassified_additions` (line 269, already `pub(crate)`, with a doc naming its second caller, cut's Gate A). If init reports hook problems (D-23), also expose `check_hooks` (line 190). Update the doc comment to name init as a caller, as lines 264-268 do for cut.

### `src/main.rs` (modify)

Add `mod init;` in the alphabetical `mod` list (lines 10-19).

### `src/exit.rs` (modify only if needed)

If init adds a `model::Error` variant, add its arm to `classify` (lines 77-122, `#[deny(clippy::wildcard_enum_match_arm)]` forces it) and a row in `docs/exit-codes.md` in the same commit (doc rule at the end of that file). Refusals that are outcomes (exit 1) are not error kinds and need no arm.

### `src/git/worktrees.rs` / `src/cut/mod.rs` (move `TempWorktree`)

Move `TempWorktree`, `CutLock`, owner-lock and sweep helpers (`src/cut/mod.rs` lines 1348-1569) to a shared module parameterised by root (`wsx/cut` vs `wsx/init`); keep cut's behaviour and tests unchanged (cut tests at `src/cut/mod.rs` 1662 read `.git/wsx/cut`).

---

### `docs/init.md` (doc)

**Analog:** `docs/sync.md` section order (`## What it does`, `## What sync reads, and when`, `## Refusals`, `## Failures`, `## Limits`) and `docs/cut.md` (`## Declaring shared paths` is the closest to a declaration reference). `docs/guard.md` `### The config lock` (line 71) for the locked-config refusal text.
Must cover: flags and sources (D-02), preview vs apply (D-01), presets with the exact list and the `.claude`/`.codex` omission (D-22), declaring a path starting with `-` only through `--manifest` (D-21), init being stricter than check (D-23), the fixed commit message, refusal kinds and how past each, and the legacy-manifest pointer (D-27).

### `docs/json/init.v1.schema.json` (schema)

**Analog:** `docs/json/install-hooks.v1.schema.json`: draft 2020-12 `$schema`, `title` "wsx init --json, schema version 1", a `description` naming every outcome with its exit code, top-level `oneOf` of outcome defs plus `failure`, shared `$defs.bytes` (string or `{hex}`), each def with `required`, `const` command and `schema_version`, `enum` outcomes, `additionalProperties: false`. Take `integration` and `problems` shapes from `docs/json/check.v1.schema.json`. Once committed the file never changes; its blob goes in `SCHEMA_PINS`.

### `docs/exit-codes.md` and `docs/json/README.md` (doc)

- Class table rows 0 and 1: add init's outcomes in the same sentence style install-hooks uses ("install-hooks: outcome `refused` with `refusal.kind` `conflict` ... or `locked`").
- Add "For init, ... is in [init.md](init.md)." beside the sync/worktree lines at the top.
- Kinds table: only new error kinds (exit 2-6), not refusal kinds.
- README: add `| `init` | [init.v1.schema.json](init.v1.schema.json) |` to the table and a sentence linking `docs/init.md`.

### `docs/legacy-wsx.md` (doc)

Content from `.planning/LEGACY-WSX.md` (workspace-only, never in a PR), rewritten for users in the `docs/sync.md` register; the `existing_manifest_invalid` refusal text names this path (D-27).

---

### `tests/harness/init.rs` (test, black box)

**Analog A (named plain tests with snapshots):** `tests/harness/install_hooks.rs`. Module doc (lines 1-15) states the plan, the black-box rule, and isolation in `harness-<module>-<name>-` under `CARGO_TARGET_TMPDIR`. Imports (17-31), the binary constant and a `Lab` that owns the fixture (33-106):
~~~rust
use crate::env::{Env, ScenarioDirs, command, hermetic_env, inherited_env};
use crate::fixture::{Fixture, RepoConfig, WORK};

/// The `wsx` binary cargo built for this test run.
const WSX: &str = env!("CARGO_BIN_EXE_wsx");

fn lab(name: &str) -> Lab {
    let dirs = ScenarioDirs::new("install_hooks", name).unwrap_or_else(|err| panic!("{err}"));
    let env = hermetic_env(&inherited_env(), &dirs);
    let fixture = Fixture::new(&dirs, env, RepoConfig::no_gsd()).unwrap_or_else(|err| panic!("{err}"));
    ...
}
~~~
Run and parse (lines 128-139 `one_object`; 383-400 a test running `command(WSX, &lab.fixture.checkout(WORK), &lab.fixture.env)` and asserting outcome). Config-file state compared by length and hash (`fnv` line 143, `file_state` line 173) is the pattern for "preview writes nothing" snapshots (refs, config, index bytes, `git --no-optional-locks status`). Locked-config setup: `fs::write(lab.common_dir().join("config.lock"), b"")` style (contract line 3795).

**Analog B (scenario registry with explicit outcomes and controls):** `tests/harness/check.rs` (lines 1-72, fork config at 168-210, `rust_only_*` helpers at 282, 611). Use it if init joins `harness_modules!` and needs `Outcome`/`RefsExpect`/`FilesExpect`.

**Registration** (`tests/harness/main.rs`): a plain-test module is declared with `mod init;` beside `mod install_hooks;` (lines 23-38); a scenario module goes in `harness_modules!(...)` (line 61) and must export `registry()`. Test filter names follow the module path, so plain tests are `init::<name>` (as research's test map assumes).

### `tests/harness/fixture.rs` (test utility)

Add an uninitialized builder in the `RepoConfig` builder style (lines 141-164):
~~~rust
    /// Signs every commit made in the work repository after the preset is
    /// built, with a key generated for the scenario.
    pub fn with_signing(mut self) -> RepoConfig {
        self.signing = true;
        self
    }
~~~
and branch on it in `build` where the four `wsx.*` keys are written (lines 267-277) and where the layout commits `.wsx.conf` (280-284). `with_remotes("upstream", "origin")` (141-146) already gives the gsd-core fork layout; `fork_layout_has_no_integration_branch_on_the_push_remote` (834+) is the fixture self-test pattern to copy for the new builder.

### `tests/harness/contract.rs` (test, contract)

- Add `fn init_cases(prefix: &str) -> Vec<NamedCase>` modelled on `install_hooks_cases` (lines 3776-3840): one `contract(&format!("{prefix}_init_<case>"))` fixture per outcome, `outcome_case(fixture, exit, |object| assert_eq!(object["outcome"], ...))`, `CaseInput { args: vec![...] }` for flags.
- Add `CommandId::Init => init_cases("every")...` to the exhaustive match at 9120-9166 and `init_cases("schema")` at 9648-9702 (both fail to compile without it).
- Add `("init", 1, "<blob>")` to `SCHEMA_PINS` (line 9905) and bump its array length from 12 to 13; the blob is `git hash-object --no-filters docs/json/init.v1.schema.json` (doc at 9900-9904).

### `tests/cli.rs` (test, usage)

Copy `cut_with_allow_dirty_twice_exits_with_usage` (lines 499-510) for `init --apply --dry-run` (exit 2, empty stdout, problem text, usage line) and for "a repeated flag is still refused for every other command". `run_wsx_outside_a_repo` (line 469) works because the usage checks run before any repository read. `git_compatibility_refuses_before_effects` (125+) may need an `init` row per Phase 10.1's per-command Git minimums (`MIN_GIT_VERSION = (2, 55)` at `src/git/spawn.rs` line 28).

---

## Shared Patterns

### Output sinks, envelope and exit classes
**Source:** `src/cli/mod.rs` lines 302-363 (`Sinks`, `envelope`, `failure`), `src/exit.rs` lines 10-39, 77-122
**Apply to:** `run_init`
Diagnostics to stderr; verdict to stdout or stderr with `--json`; one JSON object last via `sinks.finish(class, || envelope(spec, init::report::json(&report)))`; errors through `exit::classify(&err)` and `failure(spec, classified.kind, err.to_string(), classified.class)`. Exit 1 carries no `error` key.

### Byte-safe display
**Source:** `src/check/report.rs` lines 4-8, 28-36; `src/git/mod.rs` lines 45-46
**Apply to:** `src/init/report.rs`, refusal messages, `--manifest` problems
Prose: `c_quote`; manifest lines: `encode_path`; shell commands and paths for the user to run: `shell_path`/`shell_word`; JSON: `json::bytes`.

### Read-only first, writes through the git binary
**Source:** `src/check/mod.rs` doc lines 4-9; CONTRIBUTING design constraint (history via the `git` binary)
**Apply to:** all of `src/init/`
The preview reads objects only (model, `tree_diff`, `lookup_paths`, `list_tree`); never `git status` without `--no-optional-locks` (research Pitfall 3). Writes: commit through `git`, ref through `prepare_ref_transaction`, config through the locked candidate writer.

### Child environment
**Source:** `clippy.toml` ban on `std::env::set_var`; `src/git/config.rs` line 759 (`run_without_var`), test side `Command::env` (`tests/harness/install_hooks.rs` lines 390-393)
**Apply to:** apply.rs, config writer, all tests

### Literal pathspecs and NUL framing
**Source:** `src/check/mod.rs` lines 153-156 (`lookup_paths` is NUL-framed, never a pathspec)
**Apply to:** every git child in apply.rs that names `.wsx.conf` (`--literal-pathspecs`)

### Refusal enum with JSON names
**Source:** `src/sync/mod.rs` lines 138-186; `src/git/config.rs` lines 449-472 (`HookConflict::name`)
**Apply to:** init `Outcome`, `Refusal`, setting-source enum (`flag`/`config`/`inferred`/`default`), change status (`added`/`modified`/`deleted`)
One `fn kind(&self)` or `fn name(self) -> &'static str` per enum; the schema enumerates exactly those strings.

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `.planning/phases/12-workspace-initialization/` INIT-04 evidence (gsd-core, gsd-pi before/after snapshots) | evidence record | batch | No earlier phase recorded read-only snapshots of a real external repository; follow the research `INIT-04 evidence: procedure` section. Workspace-only, never in tracked test fixtures (D-18). |

## Metadata

**Analog search scope:** `src/` (check, cli, cut, sync, model, git, exit, main), `tests/harness/`, `tests/cli.rs`, `tests/if02_scan.rs`, `docs/`, `docs/json/`
**Files scanned:** 26 analog files read in part (all git-tracked)
**Pattern extraction date:** 2026-12-18
