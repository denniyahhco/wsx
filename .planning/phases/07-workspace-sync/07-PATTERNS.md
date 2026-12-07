# Phase 7: Workspace sync - Pattern Map

**Mapped:** 2026-11-24
**Files analyzed:** 21 (5 new, 16 modified)
**Analogs found:** 21 / 21 (1 partial: the Rust-only ref addendum has no direct precedent; nearest is `rust_stderr`/`rust_stdout`)

D-15..D-19 override research where they differ: exit-1 refusals carry **no** `error` key (sync-specific
`refusal: {kind, message}` field instead, contract.rs:707-709 stays); fork_layout counterpart becomes
fetch-fails exit 6 plus a separate exit-4 scenario; record ref gets a Rust-only ref expectation; fetch
sets only `GIT_TERMINAL_PROMPT=0`.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match |
|---|---|---|---|---|
| `src/sync/mod.rs` (new) | service / orchestrator | request-response with writes | `src/guard/mod.rs` (`run`, L125-243) + `src/check/mod.rs::run` (L118-122) | exact role |
| `src/sync/report.rs` (new) | renderer | transform | `src/guard/report.rs` (L1-177) + `src/check/report.rs::problem_json` (L250-260) | exact |
| `src/git/worktrees.rs` or in `repo.rs` (new) | git read + parser | request-response | `src/git/range.rs::is_shallow` + `parse_shallow` (L178-220) | role-match |
| `src/git/merge.rs` (new) | git write/read children | request-response | `src/git/range.rs` `impl Repo` (L178-209); `Git::run_without_var` (Output-returning, spawn.rs L490-508) | role-match |
| `docs/json/sync.v1.schema.json` (new) | config / contract | — | `docs/json/pre-push.v1.schema.json` | exact |
| `src/git/spawn.rs` | utility | process I/O | own `run_without_vars` L515-535 + `run_setting_vars` L575-599 + `with_deadline` L351-357 | exact |
| `src/git/mod.rs` | module root / errors | — | own `mod` list L19-31, `GraftsPresent`/`ShallowRepository` L228-238, Display L408-423 | exact |
| `src/git/repo.rs`, `src/git/reads.rs` | dead-code markers | — | `expect(dead_code, reason = "first caller in phase 7")` at repo.rs:186,219,410,436; reads.rs:62,197; mod.rs:193 | n/a |
| `src/cli/commands.rs` | config table | — | own `COMMANDS` L33-46 | exact |
| `src/cli/mod.rs` | controller | request-response | own `run_check` L272-297 + `check_here` L300-308; `run_pre_push` L355-392 | exact |
| `src/main.rs` | entry | — | `mod guard;` L14 | exact |
| `src/exit.rs` | classifier | transform | own `of_git` L133-163, tests L583-623, `missing_from` L672-690 | exact |
| `docs/exit-codes.md` | docs | — | own class row 1 (L15), Kinds table (L22+) | exact |
| `docs/json/README.md` | docs | — | own command table L11-12 | exact |
| `tests/harness/sync.rs` | test (scenarios) | batch | own + `tests/harness/check.rs` (fixed/regression L139-162, L341-363) + `tests/harness/guard.rs::develop_checkout` L44-56 | exact |
| `tests/harness/scenario.rs` | test infra | transform | own `Case.rust_stderr`/`rust_stdout` (L79-87, builders L136-147), `judge` L626-666 | partial |
| `tests/harness/outcome.rs` | test infra (comparator) | transform | own `Tip` L95-102, `compare` L881-949, `compare_refs` L1159-1222, negative test L2108-2115 | role-match |
| `tests/harness/contract.rs` | test (contract) | request-response | own `pre_push_cases` L730-780, `failing` L919-925, `every_command_*` L1061-1086 / L1557-1612, `SCHEMA_PINS` L1655-1658 | exact |
| `tests/harness/fixture.rs` | test fixture | file-I/O | own `advance_remote` L551-575 | exact |
| `tests/harness/registry.rs` | test (rule) | — | no change expected; rule at L366-389 drives a sync devflow Parity control | n/a |
| `tests/harness/rust.rs` | test adapter | — | `Action::Sync` → `["sync"]` already (L47, test L279); doc wording only | n/a |

## Pattern Assignments

### `src/sync/mod.rs` (orchestrator)

**Analog:** `src/guard/mod.rs`, model-first and refusals-before-reads; `src/check/mod.rs::run` for the `require()` form (sync needs a configured workspace, like check).

**Module doc + imports** (guard/mod.rs L1-32): a `//!` paragraph stating the read order, then:
```rust
pub mod report;

use std::collections::BTreeSet;

use crate::git::{self, Git, ObjectId, Repo};
use crate::model::{self, Model, RepoModel};
```

**Model first** (check/mod.rs L118-122). This is the STATE obligation (D-14):
```rust
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    // The recorded set stays empty until phase 8 records workspace branches.
    let resolved = model::resolve(repo, git, &BTreeSet::new())?;
    let configured = matches!(resolved, RepoModel::Configured(_));
    let model = resolved.require()?;
```

**Graft/shallow refusal** (guard/mod.rs L215-220). Copy the call shape. Wording: the Display text is push-specific (see `src/git/mod.rs` below):
```rust
if let Some(path) = repo.graft_file()? {
    return Err(git::Error::GraftsPresent { path }.into());
}
if repo.is_shallow(git)? {
    return Err(git::Error::ShallowRepository.into());
}
```

**Outcome/report types** (guard/mod.rs L34-119): `#[derive(Clone, Debug, PartialEq, Eq)]` structs holding raw `Vec<u8>` names and `ObjectId`s, plus a status enum with `fn name(self) -> &'static str` for its JSON spelling (L100-109). Use the same shape for the per-local-integration-branch status (`fast_forwarded | up_to_date | stale_checked_out | diverged`) and for the refusal kind (D-15). Exit-1 decision lives on the report, like `Report::refuses()` (L64-69), and `cli` maps it to `ExitClass::Problems`.

**Error flow:** exit 3-6 paths return `model::Error` (wrapping `git::Error` via `.into()` as above), and `exit::classify` maps them. Exit-1 refusals are **not** errors (D-15). They are a variant of the Ok outcome, like `check::Report.problems` (check/mod.rs L28-45).

**Unit tests:** scratch repos use `git::testing` (range.rs test module L355-421: `Scratch::new`, `init`, `commit_file`, `open` → `Git::for_repo(scratch.env.clone(), &found)`). Use `testing::linked_worktrees` (testing.rs L730-800: `main`, `wt1` beside, `wt2` nested under `.worktrees/`) for holder / other-worktree cases. Every scratch test starts `if testing::rerun_scrubbed() { return; }` (range.rs L530-532).

---

### `src/sync/report.rs` (renderer)

**Analog:** `src/guard/report.rs` L1-177.

**Header + imports** (L1-12): the doc says prose bytes go through `git::c_quote` and JSON bytes through `json::bytes`. Never print the remote URL.
```rust
use super::{Outcome, Report /* ... */};
use crate::git::{ObjectId, c_quote};
use crate::json::{self, Value};
```

**Human struct** (L22-30). Diagnostics go to stderr, the verdict is one line:
```rust
pub struct Human {
    pub diagnostics: Vec<String>,
    pub verdict: Option<String>,
}
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}
```
The stale-checked-out warning line names the worktree path. Its exact bytes become the `rust_stderr`/`rust_stdout` pin for SC4 (D-17), so keep it a single `format!` per line.

**JSON payload** (L122-151, `nullable_id` L117-120). Return `Vec<(&'static str, Value)>`; `cli::envelope` prepends `command`/`schema_version`:
```rust
pub fn json(outcome: &Outcome) -> Vec<(&'static str, Value)> {
    vec![
        ("outcome", Value::Str("merged".to_owned())),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("merge_commit", nullable_id(report.merge.as_ref())),
        /* ... */
    ]
}
```
**Refusal object (D-15)**: copy `check/report.rs::problem_json` L250-260 (`kind` as `Str(kind.name())`, a byte-safe path via `json::bytes`, a nullable detail). Conflict paths: `Value::Array(paths.iter().map(|p| json::bytes(p)).collect())`.

**Tests** (L179-224): build reports with an `id(digit)` helper (`ObjectId::for_test(&digit.to_string().repeat(40))`) and assert whole verdict strings.

---

### `src/git/worktrees.rs` / `src/git/merge.rs` (git children)

**Analog:** `src/git/range.rs` L178-220: an `impl Repo` method that runs one child in `self.worktree().unwrap_or(self.git_dir())`, then a pure `parse_*` fn returning `Result<_, String>`, mapped to `Error::GitBadOutput`:
```rust
pub fn is_shallow(&self, git: &Git) -> Result<bool, Error> {
    let cwd = self.worktree().unwrap_or(self.git_dir());
    let stdout = git.run(cwd, SHALLOW_ARGS)?;
    parse_shallow(&stdout).map_err(|problem| Error::GitBadOutput {
        argv: SHALLOW_ARGS.iter().map(OsString::from).collect(),
        problem,
    })
}
```
- Argv lives in a `const ..._ARGS: [&str; N]` (range.rs, `SHALLOW_ARGS`, `PRESENCE_ARGS`), which a test asserts flag by flag (`D07_FLAGS` pattern, range.rs L363-378). Do the same for the exact merge argv (`--no-edit --no-ff --no-log --no-squash --commit --no-autostash -m`) and the status argv.
- NUL-separated output: `testing::records(output, separator)` (testing.rs L649) for test-side parsing. Production parsing goes in the pure fn.
- Register the new module in `src/git/mod.rs` L19-31 (`mod merge;` alphabetical) and re-export only what `sync` needs (`pub use` block L33-43).
- `is-ancestor` exit 0/1/128 and merge exit codes need the whole `Output`: use the Output-returning runner (spawn.rs below), never `run` (which turns exit 1 into `GitFailed`).
- Children aimed at the holder worktree `W` pass `W` as `worktree`. The spawner then strips `--local-env-vars` (spawn.rs L411-422). Unit-test that, following `sibling_target_removes_local_env_vars` (spawn.rs L882-901, `hook_vars` L822-831).
- Do not call `Repo::siblings` (repo.rs L187) for the holder lookup: it fails closed on any unrelated stale worktree (research Anti-Patterns). If it stays uncalled, rewrite the `reason = "first caller in phase 7"` strings at repo.rs:186,219,410,436, reads.rs:62,197 and mod.rs:193 (the last is on `StaleWorktree`, which sync will construct, so that one becomes live).

---

### `src/git/spawn.rs` (add production deadline + Output runner)

**Analog:** own `run_without_vars` (L515-535) and `run_setting_vars` (L575-599). The new method combines them: `ensure_version`, `command` (keeps the scrub), `command.env(name, value)` per var, `collect(command, &argv, worktree, deadline, None)?.output`:
```rust
pub fn run_setting_vars<I, S>(&self, worktree: &Path, args: I, input: Option<&[u8]>,
    vars: &[(&str, &OsStr)]) -> Result<Vec<u8>, Error>
{
    let argv: Vec<OsString> = args.into_iter().map(|arg| arg.as_ref().to_os_string()).collect();
    self.ensure_version(worktree)?;
    let mut command = self.command(worktree, &argv)?;
    for (name, value) in vars {
        command.env(name, value);
    }
    /* ... */
}
// run_without_vars tail:
Ok(collect(command, &argv, worktree, self.deadline, None)?.output)
```
- Consts sit beside `CHILD_DEADLINE` (L36, `pub(super) const CHILD_DEADLINE: Duration = Duration::from_secs(10);`), each with a doc comment giving the reason (research A1/A2: fetch 120 s, merge 600 s, both `[ASSUMED]`).
- Each runner's doc comment names its callers (L472-484 and L510-514 do this). Follow that.
- `collect` kills only the git pid on timeout (L173-182). A merge `GitTimedOut` must produce the `git -C <W> reset --merge` recovery message (Pitfall 1).
- **Tests**: copy `run_stops_a_child_past_its_deadline` (L1146-1156) with `sleeping_git` (L1117-1122), `TEST_DEADLINE`, and `assert_timed_out` (L1126-1144). The test-only override `with_deadline` (L351-357) stays `#[cfg(test)]`. The per-child deadline is an argument, so the test passes `TEST_DEADLINE` directly. Assert `GIT_TERMINAL_PROMPT=0` on the built command with `command_env` (L864-872).

---

### `src/git/mod.rs` (errors, modules)

**Analog:** `GraftsPresent`/`ShallowRepository` (L228-238), Display L408-423, tests L733-760 (whole-string `assert_eq!` on Display).
- Today's text is push-specific ("refusing to check a push from a repository with grafts…then push again"). Either add sync-worded variants (each needs an `of_git` arm, a `git_cases()` row and a kinds-doc row) or generalise the text. Generalising changes guard `rust_stderr` pins: rg `"refusing to check a push"` in `tests/harness/guard.rs` and `contract.rs` first.
- Any new variant (for example a failed post-abort verification, or a fetch failure wrapper naming the remote per D-05) follows the struct-variant + doc-comment form and gets a Display arm that names the fix (StaleWorktree L377-384 shows the shape: message, `\n`, then the indented `\tgit …` fix).

---

### `src/cli/commands.rs` + `src/cli/mod.rs` + `src/main.rs`

**COMMANDS** (commands.rs L9-15, L33-46). Add `CommandId::Sync` with doc `/// \`wsx sync\`: merge the integration branch into the workspace branch (WSYNC-01).` and:
```rust
CommandSpec { id: CommandId::Sync, name: "sync", schema_version: 1, operands: &[] },
```
The match in `cli::run` L53-61 is exhaustive: add `(CommandId::Sync, _) => run_sync(spec, &sinks),`. The exhaustive `match spec.id` blocks in contract.rs L1063 and L1559 then fail to compile until sync cases exist (intended).

**run_sync**: copy `run_check` + `check_here` (cli/mod.rs L272-308):
```rust
fn run_check(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match check_here() {
        Ok(report) => {
            let human = report::human(&report);
            for line in &human.diagnostics { sinks.diagnostic(line); }
            if let Err(code) = sinks.verdict(&human.verdict) { return code; }
            let class = if report.problems.is_empty() { ExitClass::Success } else { ExitClass::Problems };
            sinks.finish(class, || envelope(spec, report::json(&report)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || failure(spec, classified.kind, err.to_string(), classified.class))
        }
    }
}
fn check_here() -> Result<check::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io { what: "read the current directory".to_owned(), source })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    check::run(&repo, &git)
}
```
`Git::from_process(&repo)` sets own worktree = cwd's root, which is the basis of the "W != own worktree → abort" decision. The verdict is `Option<String>` if it follows guard (L376-380 form). Update the module doc L11-13 ("only pre-push reads stdin" stays true). `src/main.rs`: add `mod sync;` beside `mod guard;` (L14).

---

### `src/exit.rs` + `docs/exit-codes.md`

- New `git::Error`/`model::Error` variants: an arm in `of_git` (L133-163) or `classify` (L77-115). Both carry `#[deny(clippy::wildcard_enum_match_arm)]`, so a missing arm fails the build. Bump the counts `assert_eq!(cases.len(), 25, …)` (L586) and `17` (L603) and add rows to `git_cases()`/`model_cases()`.
- `exit_codes_doc_lists_every_class_and_kind` (L695-704) reads kinds only from those case lists. Sync's exit-1 refusal kinds live in the payload (D-15), not in `classify`. If they should be documented in exit-codes.md, the test does not enforce it. The planner decides whether to extend `missing_from` (L672-690) with a sync kinds source.
- Doc row 1 (exit-codes.md L15) lists per-command meanings: add the sync refusals and conflict. Row 5 (L19) says "for pre-push, grafts or a shallow history": extend it to sync.

---

### `docs/json/sync.v1.schema.json` + `docs/json/README.md`

**Analog:** `docs/json/pre-push.v1.schema.json` (whole file, 259 lines).
- Top: `$schema` 2020-12, `title`, `description` naming exit codes, then `oneOf` over `$defs` (L1-18).
- Copy `$defs` `bytes`, `nullable_bytes`, `id`, `nullable_id` verbatim (L20-65).
- Each outcome def: `required` lists `command`, `schema_version`, `outcome` + fields; `"command": {"const": "sync"}`, `"schema_version": {"const": 1}`, `"outcome": {"const": "merged"}`; `"additionalProperties": false` everywhere (L108-216). Status enums are `"enum": [...]` (L184-190).
- `failure` def copied from L217-257 with `"minimum": 2` kept (D-15: exit 1 never carries `error`). The exit-1 refusal is its own def with `refusal: {kind (enum), message}` beside the normal fields.
- README: add the row `| \`sync\` | [sync.v1.schema.json](sync.v1.schema.json) |` after L12. Do **not** change the L24 sentence (D-15).
- Pin: add `("sync", 1, "<git hash-object --no-filters docs/json/sync.v1.schema.json>")` to `SCHEMA_PINS` (contract.rs L1655, array length 2 → 3). `coverage_gaps` (L1715) fails without it.

---

### `tests/harness/sync.rs`

**Flip** (L447-453) to the check/guard form (check.rs L1086-1092):
```rust
scenarios! {
    self_test: oracle, rust_enabled;
    /* ... */
}
```
Every case expecting non-zero then needs `.rust_stderr(b"...")` (scenario.rs `validate_entry` L545). scenario.rs's own tests build from `registered_subject("sync", "already_up_to_date")` (L1542-1559): keep that scenario's subject shape or update those tests.

**fixed: case** (check.rs L139-149):
```rust
case.expect(outcome)
    .class(Class::Fixed { defect: SOME_DEFECT })
    .oracle(OracleSide::Recorded(no_change(1)))
    .oracle_stderr(b"error: sync-workspace.sh must be run from a workspace/* or personal/* branch")
```
**regression: case** (check.rs L341-351): `.expect(no_change(6)).rust_stderr(..).class(Class::Regression { reason: CONST }).oracle(OracleSide::Recorded(no_change(128)))`. Use it for the D-16 fetch-fails counterpart (oracle stderr `fatal: '...' does not appear to be a git repository`) and for the new exit-4 remote-removed scenario (`rust_stderr` from `src/model/mod.rs` L247-255 `NoSuchRemote` text). Delete the "oracle-observed" paragraph of `fork_layout`'s doc (L368-373).

**Run from another worktree / stale checked-out integration**: fixture step copied from `tests/harness/guard.rs` L44-56:
```rust
const DEVELOP_CHECKOUT: &str = "work/.worktrees/develop";
fn develop_checkout(fixture: &mut Fixture) -> Result<(), String> {
    fixture.git_ok(WORK, ["worktree", "add", "--quiet", ".worktrees/develop", "develop"])?;
    Ok(())
}
```
`Action::Sync { checkout: DEVELOP_CHECKOUT.to_owned() }` runs sync from that worktree (sync_from_feature_worktree). The same checkout holding `develop` is the SC4 stale case: a Parity case pinned with `rust_stdout`/`rust_stderr` naming the path (D-17). `FilesExpect::Exactly` must then list both checkouts (`CheckoutExpect::on`, sync.rs L41-43).

**Helpers to reuse:** `no_change(exit)` L265-272, `synced(..)` L216, `sync_merge` L198, `fixture_commit` L171, `advance_develop` L49-54, `advance_upstream` L346-351.

**IF-02:** `no_gsd_repo` (L417-445) needs a devflow-layout `Class::Parity` + `SameAsExpected` control with the subject's exit (registry.rs L366-389). Copy `check.rs` L268-271: `.control(Role::Clean, sync_devflow(advance_develop).expect(..))`.

---

### `tests/harness/scenario.rs` + `tests/harness/outcome.rs` (D-18 ref addendum, Pitfall 6)

**Analog for a Rust-only expectation:** `Case.rust_stdout` (field L83-87, builder L141-147, judged only on `Side::Rust` at L651-660):
```rust
if side == Side::Rust
    && let Some(verdict) = case.rust_stdout
    && !contains(&run.run.stdout, verdict)
{
    mismatches.push(Mismatch { field: Field::Stdout, expected: ..., got: ... });
}
```
Add `rust_refs_added: Vec<RefExpect>` (name is the planner's) beside it and a `Case::new` default (L94-107). In `judge` (L626-637), for `Side::Rust` only, compare against the expected outcome with those refs appended: `RefsExpect::Unchanged` becomes the before-key list (outcome.rs L906-916) plus the addendum, and `Exactly` gets them appended. `compare_refs` (L1159-1222) checks the name set, so a missing record shows up as `Field::RefSet`.
- `Tip` (outcome.rs L95-102) has only `Unchanged | Commit(CommitExpect)`. A record pointing at `feat: add b` can use `Tip::Commit(feat_b)`. An up-to-date TOFU record pointing at the unchanged integration tip needs a new variant (e.g. "same object as ref X after"), matched in `compare_refs` L1190-1220.
- **Negative control** (D-18): copy `refs_unchanged_reports_a_ref_in_another_namespace` (outcome.rs L2108-2115, uses `untouched_mismatches` and asserts `[Field::RefSet]`). Add one for a missing record and one for a wrong-object record, each asserting the exact `Field`.
- Pending-merge expectation (WSYNC-02 in-place conflict): `PENDING_MARKERS` (L246-254) and `Field::CheckoutPending` (L773, emitted at L1044/L1151) are the hooks. `FilesExpect::Exactly` checkouts (`compare_listed_checkouts` L988) is where a "pending MERGE_HEAD + these unmerged paths" checkout expectation plugs in.

---

### `tests/harness/contract.rs`

- Spec lookup: copy `pre_push_spec` (L247-253) as `sync_spec`.
- One-object cases: copy `pre_push_cases` (L730-780) as `sync_cases(prefix)` returning `Vec<NamedCase>`. Build fixtures with `contract(name)` / `contract_with(name, RepoConfig)` (L38-43), `local_branch` (L1255-1262, no base remote → no fetch, no per-branch status), `grafted`/`shallow` (L819-843; `grafted` puts `GIT_GRAFT_FILE` in `CaseInput.env` via `with_var` L788). Exit 1 cases assert `error` absent automatically (L706-709). Use `also: Some(fn(&Value))` (L649) to assert `refusal.kind`, `stale_checked_out` + path, and the absence of a record.
- Failure helper: `failing(contract, input, exit, kind)` L919-925.
- Wire into both exhaustive matches: `every_command_prints_one_json_object` L1063-1076, `every_command_output_matches_its_schema` L1559-1582 (`schema_case` L1542-1548 converts).

---

### `tests/harness/fixture.rs`

**Analog:** `advance_remote` (L551-575): clone the bare remote into a scratch checkout, run steps, push, remove scratch. A rewrite helper is the same with `["push", "--quiet", "--force", "origin", branch]` after rewriting history (for example `reset --hard HEAD~1` then a new commit). Record pre-seed: `fixture.git_ok(WORK, ["update-ref", "refs/wsx/synced/workspace/dev", <id>])` (precedent at outcome.rs L2111). Detach `work`: `fixture.git_ok(WORK, ["checkout", "--quiet", "--detach"])`.

## Shared Patterns

### Env scrubbing and deadlines for every git child
**Source:** `src/git/spawn.rs` `Git::command` L411-422, `collect` L124-228
**Apply to:** every child in `src/git/merge.rs`/`worktrees.rs`. Pass the holder worktree root as `worktree` (exact canonical match against own worktree). Never `std::env::set_var` (clippy.toml): vars go only through `command.env`.

### Byte safety
**Source:** `src/guard/report.rs` L4-7, `quoted` L33-35; `src/json.rs::bytes` L30-37
**Apply to:** all branch names, paths and conflict paths in prose (`c_quote`) and JSON (`json::bytes`). git children that list paths use `-z`.

### Exit mapping
**Source:** `src/cli/mod.rs` L282-294 + `src/exit.rs::classify`
**Apply to:** sync. `Ok` with a refusal or conflict → `ExitClass::Problems` (1) with `refusal` in the payload. `Err(model::Error)` → `classify` (3/4/5/6) with the `failure` object.

### Scenario pins
**Source:** `tests/harness/check.rs` L139-162, L341-363; `scenario.rs` L73-87
**Apply to:** every enabled sync case with non-zero exit (`rust_stderr` required), every `fixed:` case (`OracleSide::Recorded` + `oracle_stderr`), and gate commands one test per `-E 'test(=…)'` chained with `&&`.

## No Analog Found

| File / piece | Role | Data Flow | Reason |
|---|---|---|---|
| Rust-only ref addendum + "ref holds object of X" `Tip` (scenario.rs/outcome.rs) | test infra | transform | No Rust-only *outcome* expectation exists. Only stdout/stderr are Rust-only today. Build it from the `rust_stdout` pattern above. |
| Pending-merge checkout expectation | test infra | transform | The comparator only asserts *no* pending markers. Research Pitfall 6. |
| Merge/abort/conflict classifier (MERGE_HEAD, unmerged paths, HEAD unchanged) | service | request-response | No existing git write in production code. Use RESEARCH Pattern 4 for logic, spawn/range patterns for shape. |

## Metadata

**Analog search scope:** `src/{guard,check,cli,git}/`, `src/exit.rs`, `src/json.rs`, `docs/json/`, `docs/exit-codes.md`, `tests/harness/{sync,check,guard,contract,outcome,scenario,registry,fixture,rust}.rs`, `tests/oracle/sync-workspace.sh`
**Files scanned:** 22 (targeted line ranges; graphify query used for entry)
**Pattern extraction date:** 2026-11-24
