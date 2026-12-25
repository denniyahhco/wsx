# Phase 13: Status and doctor - Pattern Map

**Mapped:** 2026-12-24, at commit `33c69bf`. Line numbers move with any edit; re-locate by symbol name.
**Files analyzed:** 37 (8 new, 29 modified)
**Analogs found:** 37 / 37. Three parts inside those files have no full analog; see "No Analog Found".

The "Amended after research" decisions (D-23 to D-28) in `13-CONTEXT.md` govern over earlier ones. Excerpts are
copied from the source; text marked "proposal" is not in the codebase.

## File Classification

### New files

| New File | Role | Data Flow | Closest Analog | Match Quality |
|----------|------|-----------|----------------|---------------|
| `src/doctor/mod.rs` | service | request-response (read-only, collects findings) | `src/check/mod.rs` | exact |
| `src/doctor/report.rs` | utility (renderer) | transform | `src/check/report.rs` | exact |
| `src/status/mod.rs` | service | request-response (read-only, joins reads) | `src/check/mod.rs`; per-branch reads from `src/worktree/rm.rs` | role-match |
| `src/status/report.rs` | utility (renderer) | transform | `src/worktree/report.rs` | role-match |
| `docs/json/status.v1.schema.json` | config (contract) | transform | `docs/json/check.v1.schema.json` | exact |
| `docs/json/doctor.v1.schema.json` | config (contract) | transform | `docs/json/check.v1.schema.json` | exact |
| `docs/status.md` (name is the planner's) | docs | none | `docs/worktree.md`, `docs/guard.md` | role-match |
| Scenario module, for example `tests/harness/status.rs` | test | event-driven | `tests/harness/hooks.rs`; doctor's controls from `tests/harness/check.rs` | exact |

### Modified files

| Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---------------|------|-----------|----------------|---------------|
| `src/check/mod.rs` (split `run`) | service | request-response | itself, lines 123-151 | exact |
| `src/check/report.rs` (share staleness rendering) | utility | transform | itself: `problem_line`, `hooks_json` already `pub(crate)` | exact |
| `src/git/spawn.rs` (version probe, requirements table) | service | request-response | itself: `ensure_version` | exact |
| `src/git/config.rs` (`classify_hooks`) | service | file-I/O (read) | itself: `classify_workspace_keys` | exact |
| `src/git/range.rs` (ahead/behind; the file is a suggestion) | service | request-response | itself: `is_shallow` with `parse_shallow` | exact |
| `src/git/reads.rs` (remove dead helpers) | service | none | deletion, see RESEARCH "gix helpers left dead" | exact |
| `src/git/mod.rs` (re-exports) | config | none | itself, lines 41-61 | exact |
| `src/cut/record.rs` (shared strict read, field access, sweep) | model | file-I/O (read) | `src/guard/pre_commit.rs` `cut_recorded` | exact |
| `src/guard/pre_commit.rs` (call the shared read) | middleware | request-response | itself | exact |
| `src/worktree/mod.rs` (`landed` visibility) | config | none | `src/cut/mod.rs:54` `pub(crate) mod record;` | exact |
| `src/worktree/landed.rs` (share integration patch-ids) | service | batch | itself: `integration_patch_ids` | exact |
| `src/cli/commands.rs` | config | none | the `CommandId::Check` entry | exact |
| `src/cli/mod.rs` | controller | request-response | `run_check` / `check_here` | exact |
| `src/main.rs` | config | none | itself, lines 10-20 | exact |
| `tests/harness/contract.rs` | test | request-response | `install_hooks_cases`, `rm_cases` | exact |
| `tests/harness/action.rs`, `rust.rs`, `registry.rs`, `oracle.rs` | test | request-response | the `Action::PreCommit` arms | exact |
| `tests/harness/scenario.rs` (optional `is_guard` entry) | test | none | itself, lines 404-406 | exact |
| `tests/harness/main.rs` | config | none | `harness_modules!` | exact |
| `tests/harness/if02_runtime.rs` | test | batch | `run_states` `commands` array | exact |
| `tests/cli.rs` | test | request-response | `git_compatibility_refuses_before_effects` | exact |
| `docs/json/README.md`, `docs/exit-codes.md`, `README.md` | docs | none | their `check` rows | exact |
| `docs/guard.md`, `docs/worktree.md`, `docs/cut.md` (links) | docs | none | the link lines in `docs/exit-codes.md:8-13` | exact |

`src/exit.rs` needs no edit: no new error kind. `tests/if02_scan.rs` needs none: it scans all of `src/`.

## Pattern Assignments

### `src/doctor/mod.rs` (service, request-response)

**Analog:** `src/check/mod.rs`

**Module layout and imports** (lines 11-25). The module doc states the read order first; a new module does the same.
```rust
pub mod hooks;
pub mod report;
pub mod staleness;

pub use hooks::HookStatus;
pub use staleness::Staleness;

use std::collections::BTreeSet;
use std::time::SystemTime;

use crate::git::{
    ChangeKind, Git, MODE_SYMLINK, ObjectId, Repo, TreeChange, c_quote, epoch_seconds,
};
use crate::model::manifest::{Entry, EntryKind, covers, encode_path};
use crate::model::{self, Model, RepoModel};
```

**Problem kinds** (lines 87-99): an enum with an exhaustive `name()` giving the JSON string. Doctor's own kinds (Git
compatibility, missing hooks, hook conflict, missing base ref) follow it. The divergence problems stay `check::Problem`
values: wrap them, do not re-map their kinds (D-11).
```rust
impl ProblemKind {
    /// The kind's name as the JSON output writes it (D-11).
    pub fn name(self) -> &'static str {
        match self {
            ProblemKind::UndeclaredAdded => "undeclared_added",
            ProblemKind::UndeclaredModified => "undeclared_modified",
            ProblemKind::UndeclaredDeleted => "undeclared_deleted",
            ProblemKind::StaleOnly => "stale_only",
            ProblemKind::StaleModified => "stale_modified",
            ProblemKind::RedundantBuiltin => "redundant_builtin",
            ProblemKind::HookNotExecutable => "hook_not_executable",
        }
    }
```

**Run order** (proposal, from D-10, D-20 and D-16; each step uses an existing seam):
1. Version probe (see `spawn.rs` below). Below the floor or unreadable: return at once with every other check skipped.
2. `git.classify_hooks(cwd)`, no lock, with `cwd` the worktree, or the git dir of a bare repository.
3. `model::resolve(repo, git)`, then `require()`. A missing integration ref is a problem and skips divergence and hook modes.
4. `check::run_on` on that model.

**Holding the missing-ref error, and nothing else** (`src/guard/mod.rs` lines 141-142):
```rust
        Err(err) if err.is_missing_integration() => Err(err),
        Err(err) => return Err(err),
```

The message for that problem already exists. `Display` for `BaseRefMissing` prints the fetch command only when there is a
base remote, and quotes it with `shell_word` (`src/model/mod.rs` lines 461-469). Reuse `err.to_string()` rather than
writing a second text; take structured JSON fields (`tried`, `remote`) from the variant.
```rust
                match remote {
                    Some(remote) => write!(
                        f,
                        "\nIf the branch exists there, fetch it:\n\
                         \tgit fetch {}",
                        command_word(remote, "<remote>")
                    ),
                    None => Ok(()),
                }
```

---

### `src/doctor/report.rs` (utility, transform)

**Analog:** `src/check/report.rs`

**Human shape** (lines 17-31): diagnostics for stderr plus one verdict line. Doctor keeps this split (D-21).
```rust
/// A check's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: the not-configured notice when the branch was inferred
    /// (D-04), the notice of a `core.hooksPath` not checked (D-03), then the
    /// header and one line per problem.
    pub diagnostics: Vec<String>,
    /// The one-line verdict.
    pub verdict: String,
}

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}
```

**Problem lines and verdict** (lines 105-119): each problem indented two spaces, singular/plural noun in the verdict.
`problem_line` takes the integration ref already quoted.
```rust
    diagnostics.push(format!(
        "wsx check: {branch} differs from {integration} in ways {} does not declare:",
        quoted(MANIFEST_NAME)
    ));
    diagnostics.extend(
        report
            .problems
            .iter()
            .map(|problem| format!("  {}", problem_line(problem, &integration))),
    );
    let noun = if count == 1 { "problem" } else { "problems" };
    Human {
        diagnostics,
        verdict: format!("wsx check: {count} {noun} between {branch} and {integration}"),
    }
```

**JSON payload** (lines 185-190 and 256-265): same report value, fixed key order, an always-present list.
```rust
        ("hooks", hooks_json(&report.hooks)),
        (
            "problems",
            Value::Array(report.problems.iter().map(problem_json).collect()),
        ),
    ]
```
```rust
pub(crate) fn problem_json(problem: &Problem) -> Value {
    Value::Object(vec![
        ("kind", Value::Str(problem.kind.name().to_owned())),
        ("path", json::bytes(&problem.path)),
        (
            "detail",
            problem.detail.clone().map_or(Value::Null, Value::Str),
        ),
    ])
}
```

**Hook conflict line without the value** (`src/cli/mod.rs` lines 1262-1274 and 1311-1320). `HOOK_NAMES` (1229) and
`conflict_reason` are private there: move them where both can reach them, do not copy.
```rust
        git::RegistrationOutcome::Conflict(records) => {
            let mut diagnostics: Vec<String> = records
                .iter()
                .map(|record| {
                    format!(
                        "wsx install-hooks: {} ({}, {}): {}",
                        String::from_utf8_lossy(&git::c_quote(&record.key)),
                        String::from_utf8_lossy(&git::c_quote(&record.scope)),
                        String::from_utf8_lossy(&git::c_quote(&record.origin)),
                        conflict_reason(record.conflict)
                    )
                })
                .collect();
```
```rust
fn conflict_reason(conflict: git::HookConflict) -> &'static str {
    match conflict {
        git::HookConflict::Foreign => "not one of wsx's records under its reserved name",
        git::HookConflict::OtherOrigin => {
            "one of wsx's records, set outside this repository's own config"
        }
        git::HookConflict::Repeated => "one of wsx's records, set more than once",
        git::HookConflict::Partial => "part of an incomplete registration",
    }
}
```

**Hook conflict JSON** (`src/cli/mod.rs` lines 1353-1364):
```rust
                Value::Array(
                    records
                        .iter()
                        .map(|record| {
                            Value::Object(vec![
                                ("key", crate::json::bytes(&record.key)),
                                ("scope", crate::json::bytes(&record.scope)),
                                ("origin", crate::json::bytes(&record.origin)),
                                ("conflict", Value::Str(record.conflict.name().to_owned())),
                            ])
                        })
                        .collect(),
```

---

### `src/status/mod.rs` (service, request-response)

**Analogs:** `src/check/mod.rs` for the model-first shape, `src/worktree/rm.rs` for the per-branch reads.

**Per-branch reads by exact ref name** (`src/worktree/rm.rs` lines 203-205, 222, 251, 258):
```rust
    let branch_ref = sync::branch_ref(branch);
    let tip = sync::read_ref(repo, git, &branch_ref)?;
    let record = sync::read_ref(repo, git, &record_name)?;
```
```rust
    let worktrees = repo.worktree_list(git)?;                              // 222
    if !repo.is_ancestor(git, &tip, &model.workspace_tip)? {               // 251: status's "merged"
    match landed::check(repo, git, &model, &tip, record.as_ref())? {       // 258: status's "landed"
```

`wsx rm` runs all of this through `git.with_replace_objects_off()` (line 183). Status should do the same so its verdict
cannot differ from rm's (D-07). Derive that helper once, before the first git child, and use it for the whole run: the version
cache is copied, not shared, so a second helper derived earlier runs `--version` again.

**Helpers already `pub(crate)`:** `sync::branch_ref`, `sync::read_ref` (`src/sync/mod.rs:225-240`),
`sync::worktree_dir_exists` (749-758, the D-25 "missing" test), `worktree::record_ref` (`src/worktree/mod.rs:30`),
`cut::record::record_ref` (`src/cut/record.rs:49`).

**History policy** (`src/sync/mod.rs` lines 272 and 279): the same two detectors sync uses. Status turns them into a
marker instead of returning the error (D-24). Read them once, before any per-branch work.
```rust
    if let Some(path) = repo.graft_file()? {    // 272
    if repo.is_shallow(git)? {                  // 279
```

**Worktree entries** (`src/git/worktrees.rs` lines 20-32): `branch` is the full ref, `None` for detached and bare alike.
```rust
pub struct WorktreeEntry {
    /// The worktree's path, as git printed it.
    pub path: PathBuf,
    /// The full ref of the branch checked out there; `None` for a detached
    /// or bare entry.
    pub branch: Option<Vec<u8>>,
    /// Whether git marks the entry prunable (its directory is gone).
    pub prunable: bool,
    /// Whether the entry is locked, which keeps `git worktree prune` from
    /// removing it (git marks a locked entry whose directory is gone
    /// `locked`, not `prunable`).
    pub locked: bool,
}
```

**Degrade on one named error only** (D-28): match `git::Error::GitTimedOut { .. }` from `landed::check`, and let every
other error propagate with `?`.

---

### `src/status/report.rs` (utility, transform)

**Analog:** `src/worktree/report.rs`

**Imports, prefix constant and quoting helpers** (lines 10-16 and 39-57):
```rust
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::new::{self, BranchState, Refusal, SyncOutcome, SyncSummary};
use super::{land, rm, update};
use crate::git::{ObjectId, PendingOperation, c_quote, shell_path, shell_word};
use crate::json::{self, Value};
```
```rust
/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// `path` quoted as `quoted` does.
fn quoted_path(path: &Path) -> String {
    quoted(path.as_os_str().as_bytes())
}

/// `id`'s hex, or `null`.
fn nullable_id(id: Option<&ObjectId>) -> Value {
    id.map_or(Value::Null, |id| Value::Str(id.to_string()))
}

/// `path`'s bytes through `json::bytes`, or `null`.
fn nullable_path(path: Option<&Path>) -> Value {
    path.map_or(Value::Null, |path| json::bytes(path.as_os_str().as_bytes()))
}
```

**JSON convention** (lines 1153-1155): "every member present whatever the outcome, `null` where it does not apply". Use it
for `landed`, `merged` and their reason.

**Reused from check** (D-02): `problem_json`, `hooks_json`, and the staleness pair once shared. The human report gives the
problem count and points to `wsx check`.

---

### `src/check/mod.rs` and `src/check/report.rs` (split, D-23)

**Split point** (`src/check/mod.rs` lines 123-131). `run` keeps lines 124-126 and calls `run_on(repo, git, configured, &model)`,
which takes the rest of the body unchanged. `wsx check` keeps calling `run`.
```rust
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let resolved = model::resolve(repo, git)?;
    let configured = matches!(resolved, RepoModel::Configured(_));
    let model = resolved.require()?;
    // From the integration tip, so `Added` is a workspace-only path (D-01).
    let changes = repo.tree_diff(&model.integration.tip, &model.workspace_tip)?;
    let carried = carried_only_paths(repo, git, &model)?;
    let mut problems = evaluate(&model, &changes, &carried);
    let (hooks, hook_problems) = check_hooks(repo, git, &model)?;
```

**Trap in `staleness_line`** (`src/check/report.rs` lines 125-130 and 143): the text carries a hard-coded `wsx check: `
prefix, so making it `pub(crate)` is not enough for status. Return the text without the prefix and let each caller add its
own, as `problem_line` and its caller in `src/init/report.rs:164` do.
```rust
fn staleness_line(staleness: &Staleness, integration: &str) -> String {
    if !staleness.applies {
        return format!(
            "wsx check: integration ref {integration} is a local branch; staleness does not apply"
        );
    }
```

---

### `src/git/spawn.rs` (version probe and table, D-18 to D-20)

**Current check** (lines 503-528):
```rust
    fn ensure_version(&self, worktree: &Path) -> Result<(), Error> {
        let result = match self.version_checked.get() {
            Some(result) => result,
            None => {
                let argv = vec![OsString::from("--version")];
                let stdout = finish(
                    self.base_command(worktree, &argv),
                    argv,
                    worktree,
                    self.deadline,
                )?;
                self.version_checked
                    .get_or_init(|| match parse_git_version(&stdout) {
                        Some(version) if version >= MIN_GIT_VERSION => Ok(()),
                        _ => Err(reported_version(&stdout)),
                    })
            }
        };
        match result {
            Ok(()) => Ok(()),
            Err(found) => Err(Error::GitTooOld {
                found: found.clone(),
                required: MIN_GIT_VERSION,
            }),
        }
    }
```

**What to change:**
- `version_checked: OnceLock<Result<(), String>>` (line 282) becomes the reported text plus the parsed pair. Lines 302, 324
  and 347 only construct or clone it.
- The table goes next to `MIN_GIT_VERSION` (line 28). `ensure_version` applies the floor row to the probe's value.
- Keep running the child through `finish` with `base_command`. `command` would run `rev-parse --local-env-vars` first for a
  target that is not the own worktree, which breaks D-20.
- An error from `finish` (not started, non-zero, timed out) still propagates and is not cached.

**Tests to extend** (lines 870-884, with `version_answer` at 822): the assertion that nothing but `--version` ran.
```rust
    #[test]
    fn old_git_refused() {
        let scratch = Scratch::new("old-git").expect("scratch");
        let repo = init_repo(&scratch);
        let env = fake_git(&scratch, &version_answer("git version 2.54.0"));
        let result = Git::new(env).run(&repo, ["rev-parse", "--absolute-git-dir"]);
        match result {
            Err(Error::GitTooOld { found, required }) => {
                assert_eq!(found, "2.54.0");
                assert_eq!(required, (2, 55));
            }
            other => panic!("git 2.54.0 must be refused as GitTooOld, got {other:?}"),
        }
        assert_eq!(fake_git_log(&scratch), ["--version"]);
    }
```

---

### `src/git/config.rs` (`classify_hooks`, D-13)

**Analog in the same file** (lines 686-693): a classifying read with no lock taken.
```rust
    pub fn classify_workspace_keys(
        &self,
        cwd: &Path,
        wanted: &[(&'static str, Vec<u8>)],
    ) -> Result<KeyScan, Error> {
        let config = self.common_dir(cwd)?.join("config");
        let lock_path = with_suffix(&lock_target(&config)?, ".lock");
        let records = self.workspace_key_records(cwd, &config, wanted)?;
```

**The read to reuse** (`register_hooks` lines 582 and 591-592):
```rust
        let config = self.common_dir(cwd)?.join("config");             // 582
        let records = self.reserved_hook_records(cwd, &config)?;       // 591
        let outcome = match (change, classify_registration(&records)) { // 592
```

**Visibility:** `RegistrationState` (549-553) is private and derives nothing. `HookRecord` (499) is `pub` but is not in the
`src/git/mod.rs` re-export list (41-44). Export both there. `register_hooks` documents that `cwd` must be the helper's own
canonical worktree; pass `repo.worktree()` with a `Git::from_process(&repo)` helper.

**Test analog:** `workspace_keys_classify_without_locking` (3122-3172): classify, write a `config.lock`, classify again, then
compare the lock's bytes and `config_leftovers`.

---

### `src/git/range.rs` (ahead/behind, D-03)

**Analog:** `is_shallow` and `parse_shallow` in the same file. Constant argv, plain `git.run`, strict parser returning
`Result<_, String>`, mapped to `GitBadOutput` with the argv.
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
```rust
fn parse_shallow(stdout: &[u8]) -> Result<bool, String> {
    match stdout {
        b"true\n" => Ok(true),
        b"false\n" => Ok(false),
        other => Err(format!("{} is neither true nor false", shown(other))),
    }
}
```

**Trap:** do not copy `run_range` (170-178) or `history_read` (`src/git/merge.rs:460`). Both point git at missing graft and
shallow files, which is the opposite of D-03. The argv leads with `NO_REPLACE_OBJECTS, NO_LAZY_FETCH` as `SHALLOW_ARGS`
(79-84) does, and passes object ids only.

Real clone for a unit test: `depth_one_clone` (1294-1307), with a full-repository control as in `is_shallow_matches_git`.
`AheadBehind` in `src/git/reads.rs:22` is removed by D-03, so the new type must not collide with it while both exist.

---

### `src/cut/record.rs` and `src/guard/pre_commit.rs` (shared strict read, D-08, D-09, D-26)

**Move this body** (`src/guard/pre_commit.rs` lines 164-192) and `invalid_record_ref` (196-221) into `cut::record`, returning
`Option<Record>`. The guard keeps `.is_some()`.
```rust
fn cut_recorded(repo: &Repo, git: &Git, branch: &[u8]) -> Result<bool, model::Error> {
    let record_ref = record::record_ref(branch);
    let invalid = |problem| model::Error::CutRecordInvalid {
        branch: branch.to_vec(),
        record_ref: record_ref.clone(),
        problem: Box::new(problem),
    };
    let id = match repo.exact_ref(git, &record_ref) {
        Ok(ExactRef::Absent) => return Ok(false),
        Ok(ExactRef::Symbolic(target)) => return Err(invalid(CutRecordProblem::Symbolic(target))),
        Ok(ExactRef::Direct(id)) => id,
        Err(err) if invalid_record_ref(&err, &record_ref) => {
            return Err(invalid(CutRecordProblem::Unreadable(err)));
        }
        Err(err) => return Err(err.into()),
    };
    let bytes = match repo.read_blob(git, &id)? {
        crate::git::BlobRead::Found(bytes) => bytes,
        crate::git::BlobRead::Missing => return Err(invalid(CutRecordProblem::Missing)),
        crate::git::BlobRead::NotABlob => return Err(invalid(CutRecordProblem::NotABlob)),
    };
    match record::parse(&bytes) {
        Ok(_) => Ok(true),
        Err(record::ParseError::UnknownVersion(version)) => {
            Err(invalid(CutRecordProblem::UnknownVersion(version)))
        }
        Err(record::ParseError::Malformed(line)) => Err(invalid(CutRecordProblem::Malformed(line))),
    }
}
```

**Field access** (`src/cut/record.rs` lines 93-102): fields are `pub(super)`. Add accessors or widen only `source`,
`source_tip` and `pr_tip`.

**Why a listing is not enough** (`src/git/refs.rs` `list_refs` doc, lines 225-229): it skips "a missing, dangling, corrupt or
badly named ref". `exact_ref` (158-215) reports those.

**Directory read convention for the loose-file sweep** (`src/git/staleness.rs` lines 93-111): `NotFound` is empty, any other
failure is `Error::Io` naming the path, results sorted. Recursion is new code. Root it at `repo.common_dir()`, so a linked
worktree sees the same records.
```rust
        let entries = match std::fs::read_dir(&worktrees) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(paths),
            Err(source) => {
                return Err(Error::Io {
                    what: format!("read {}", worktrees.display()),
                    source,
                });
            }
        };
        let mut linked = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| Error::Io {
                what: format!("read an entry of {}", worktrees.display()),
                source,
            })?;
            linked.push(entry.path());
        }
        linked.sort();
```

---

### `src/worktree/mod.rs` and `src/worktree/landed.rs` (D-07, Pattern 6)

`mod landed;` (`src/worktree/mod.rs:10`) becomes `pub(crate) mod landed;`. `Verdict`, `Landed`, `Landed::kind` and `check` are
already `pub(crate)`.

**Shared step** (`src/worktree/landed.rs` lines 184-199): the result depends only on `integration` and `base`, so cache it by
`base` after the `git_merge_base` call.
```rust
fn integration_patch_ids(
    repo: &Repo,
    git: &Git,
    integration: &ObjectId,
    tip: &ObjectId,
) -> Result<PatchTexts, git::Error> {
    let mut landed = PatchTexts::new();
    let Some(base) = repo.git_merge_base(git, integration, tip)? else {
        return Ok(landed);
    };
    let commits = repo.own_commits(git, integration, &[base])?;
    for patch in repo.patch_ids(git, &commits, &[])? {
        landed.entry(patch.id).or_default().insert(patch.text);
    }
    Ok(landed)
}
```

Keep `check`'s five-argument signature for `rm.rs:258` and the module's tests, and add a variant that takes the cache. The
tests from line 682 on are the regression control: they must pass unedited.

**Counting test:** `testing::counting_git` with `testing::fake_git_log` (`src/git/testing.rs:466-479`), used as in
`src/git/range.rs:1095-1112`.

---

### `src/cli/commands.rs` and `src/main.rs`

**Analog:** the `check` entry (`src/cli/commands.rs` lines 126-135). Two more, version 1, with every list empty.
```rust
    CommandSpec {
        id: CommandId::Check,
        name: "check",
        schema_version: 1,
        operands: &[],
        optional_operand: None,
        value_flags: &[],
        flags: &[],
        repeatable: &[],
    },
```

This file names no other module of the crate, because tests include it by path. In `src/main.rs` (10-20) the `mod` lines are
alphabetical.

---

### `src/cli/mod.rs` (controller, request-response)

**Analog:** `run_check` (lines 389-414) and `check_here` (417-425). Doctor copies both, mapping "any problem" to
`ExitClass::Problems`. Status copies the error arm unchanged but always ends as `ExitClass::Success` (D-04).
```rust
fn run_check(spec: &CommandSpec, sinks: &Sinks) -> ExitCode {
    match check_here() {
        Ok(report) => {
            let human = report::human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Err(code) = sinks.verdict(&human.verdict) {
                return code;
            }
            let class = if report.problems.is_empty() {
                ExitClass::Success
            } else {
                ExitClass::Problems
            };
            sinks.finish(class, || envelope(spec, report::json(&report)))
        }
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
    }
}
```

**Repository opening** (lines 1162-1170), repeated by every command:
```rust
fn pre_commit_here() -> Result<guard::pre_commit::Outcome, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    guard::pre_commit::run(&repo, &git)
}
```

**Dispatch arm** (line 68): `(CommandId::Check, _) => run_check(spec, &sinks),`. The refusal arm at 115-127 lists only
commands with operands, so neither new command goes there.

**Report on stdout for status** (`Sinks::verdict`, lines 335-344): add a sibling method that takes the report's lines, goes to
stderr with `--json`, and otherwise writes once through `stdout_line` (305-314), which reports a closed pipe instead of
panicking. Update the module doc (18-20) and `Sinks` with it.
```rust
    /// The verdict line: stdout, or stderr when stdout carries the object.
    /// A failed write to stdout is the exit code `stdout_line` gives.
    fn verdict(&self, line: &str) -> Result<(), ExitCode> {
        if self.json {
            stderr_line(line);
            Ok(())
        } else {
            stdout_line("the verdict", line)
        }
    }
```

---

### `docs/json/status.v1.schema.json`, `docs/json/doctor.v1.schema.json`

**Analog:** `docs/json/check.v1.schema.json`. Copy lines 1-49 (the `oneOf` and the `bytes`, `nullable_bytes`, `tip`
definitions) and the `failure` object (230-270), changing the command name. Every object sets `"additionalProperties": false`
and lists every property in `required`. Doctor's divergence items use the same seven kinds (204-212).
```json
  "$defs": {
    "bytes": {
      "description": "A git path or name: a JSON string when its bytes are UTF-8, else the lowercase hex of the raw bytes.",
      "oneOf": [
        {
          "type": "string"
        },
        {
          "type": "object",
          "required": [
            "hex"
          ],
          "properties": {
            "hex": {
              "type": "string",
              "pattern": "^([0-9a-f]{2})+$"
            }
          },
          "additionalProperties": false
        }
      ]
    },
    "nullable_bytes": {
      "oneOf": [
        {
          "$ref": "#/$defs/bytes"
        },
        {
          "type": "null"
        }
      ]
    },
    "tip": {
      "description": "A commit id: SHA-1 (40 hex digits) or SHA-256 (64).",
      "type": "string",
      "pattern": "^[0-9a-f]{40}([0-9a-f]{24})?$"
    },
```

Nullable values use `"type": ["string", "null"]` (125-130).

---

### `tests/harness/contract.rs` (test)

**Pins** (`SCHEMA_PINS`, line 10708): add two rows and change the length `13` to `15`. The blob comes from
`git hash-object --no-filters <file>`.

**Case builders:** add `status_cases(prefix)` and `doctor_cases(prefix)` returning `Vec<NamedCase>`, as
`install_hooks_cases` (4255) and `rm_cases` (13652) do, so one list feeds both exhaustive matches:
```rust
            CommandId::InstallHooks => install_hooks_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
```
```rust
            CommandId::InstallHooks => install_hooks_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
```

**A case with an extra check** (lines 4307-4317), including the assertion that no config value is printed:
```rust
        (
            "conflict",
            outcome_case(conflict, 1, |object| {
                assert_eq!(object["refusal"]["kind"], "conflict");
                assert_eq!(
                    object["refusal"]["records"][0]["key"],
                    "hook.wsx-pre-commit.command"
                );
                assert!(!object.to_string().contains("my-own-check"), "{object}");
            }),
        ),
```

**Existing fixtures to reuse:**

| Need | Fixture |
|------|---------|
| Diverged repository | `with_note` (8020), `all_kinds` (10005) |
| Two workspace candidates, exit 3 | `two_candidates` (8028) |
| Local integration branch | `local_branch` (9828) |
| Recorded branch: started; landed in the workspace; landed upstream | `started_feature`; `landed_in_the_workspace` (12168); `landed_feature` (13558) |
| Write a cut record | `write_cut_record` (`tests/harness/cut.rs:40`), `valid_cut_record` (1891), `hand_record` (7288) |
| Broken records | the seven-case table at 2049-2075; add an empty ref file |
| Prunable worktree | `fs::remove_dir_all` on its directory (7175) |
| Locked worktree | `git worktree lock` (14686); locked and missing combines both |
| All refs before and after | `all_refs` (12111) |

**Broken-record table** (lines 2059-2074):
```rust
        ("broken-text", &|full| {
            let path = common.join(full);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"garbage\n").unwrap();
        }),
        ("missing-object", &|full| {
            let path = common.join(full);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("{}\n", "1".repeat(develop.len()))).unwrap();
        }),
        ("symbolic", &|full| {
            contract.git(&["symbolic-ref", full, CUT_RECORD]);
        }),
        ("dangling", &|full| {
            contract.git(&["symbolic-ref", full, "refs/wsx/cut/nowhere"]);
        }),
```

**Trap:** `shallow` (9367) only writes a shallow file; every object stays present, so the landed check does not fail there.
For D-24 use a real depth-1 clone as `shallow_clone` in `tests/harness/guard_env.rs:1023` does. That function is private to
its module.

---

### Harness adapters: `action.rs`, `rust.rs`, `registry.rs`, `oracle.rs`

**Analog:** the `PreCommit` arms, a command with only a checkout.

```rust
    PreCommit { checkout: String },                                                        // action.rs:73
            | Action::PreCommit { checkout }                                               // action.rs:101
            Action::PreCommit { checkout } => write!(f, "pre-commit guard in {checkout}"), // action.rs:239
        Action::PreCommit { .. } => "pre-commit",                                          // rust.rs:41
        Action::Sync { .. } | Action::Check { .. } | Action::PreCommit { .. } => {}        // rust.rs:53
        (Action::PreCommit { checkout: work() }, vec!["pre-commit"]),                      // rust.rs:415
        Action::PreCommit { .. } => "pre-commit",                                          // registry.rs:52
        Action::PreCommit { .. } => not_implemented(action, "the oracle has no pre-commit guard"), // oracle.rs:336
```

Leave `ORACLE_ACTIONS` (`registry.rs:25`) alone: devflow has neither command.

---

### Scenario module (test, IF-02)

**Analog for status:** `pre_commit_no_gsd_repo` (`tests/harness/hooks.rs` lines 84-102), a Rust-only no-GSD scenario with a
devflow-layout counterpart and `no_change(0)`, which also asserts that refs and files are unchanged.
```rust
fn pre_commit_no_gsd_repo() -> Scenario {
    let guard = |config: RepoConfig| {
        Case::new(
            config,
            feature_branch,
            Action::PreCommit {
                checkout: WORK.to_owned(),
            },
        )
        .expect(no_change(0))
        .rust_stdout(b"is not a protected branch, so the commit may go on")
        .oracle(OracleSide::NotImplemented {
            why: NO_ORACLE_HOOKS,
        })
    };
    Scenario::new("pre_commit_no_gsd_repo", guard(RepoConfig::no_gsd()))
        .control(Role::Counterpart, guard(RepoConfig::devflow()))
        .harn06(CaseKind::NoGsd)
}
```

**Registration** (`tests/harness/hooks.rs` lines 132-135), plus the module name in `harness_modules!`
(`tests/harness/main.rs:63-73`):
```rust
scenarios! {
    pre_commit_no_gsd_repo: rust_only, rust_enabled;
    install_hooks_no_gsd_repo: rust_only, rust_enabled;
}
```

**Analog for doctor if it joins `is_guard`** (`tests/harness/scenario.rs:404-406`): `no_gsd_repo` in
`tests/harness/check.rs:247-275`. It has a `Role::KnownPositive` control with a pinned `rust_stderr` and a `Role::Clean` control
on the devflow preset. That clean control also satisfies `no_agent_file_gaps` (`registry.rs:403`), which needs a
devflow-layout control with the subject's exit.

Doctor's healthy fixture registers `REGISTRATION` (`hooks.rs:40-45`) with `git config --local` in a fixture step.

---

### `tests/harness/if02_runtime.rs`

**Edit** (lines 485-490): append the four new command lines after the existing ones and raise the array length from `4` to
`8`. `check_output_does_not_depend_on_agent_files` indexes `by_command[0..=3]`, so inserting earlier breaks it.
```rust
    let commands: [(Vec<String>, &[u8]); 4] = [
        (words(&["check"]), b""),
        (words(&["check", "--json"]), b""),
        (words(&["pre-push", "origin", &url]), &line),
        (words(&["pre-push", "origin", &url, "--json"]), &line),
    ];
```

The one-tip assertion (550-556) reads `by_command[1]` only. The module doc at line 26 says every JSON run holds the tip
once; amend it, since status can print it more than once and doctor may not print it.

---

### `tests/cli.rs`

**Status:** add `&["status", "--json"]` to the refused list (lines 199-210).

**Doctor:** its own test, reusing the fake git (147-154) and `run_in` (159-173), which returns the output and the call log.
Assert exit 1, no `error` key, and:
```rust
        assert_eq!(calls, "--version\n", "{arguments:?}");
```

Versions: 2.53 (two problems), `git version 2.54.0.vendor.1` (one), 2.55 (none), and unreadable text (two).
`inventory` (101-122) compares the repository before and after.

---

### Documents

| File | Where | Edit |
|------|-------|------|
| `docs/json/README.md` | 9-21; 23-28; 51-53 | Two table rows; a link line; amend "the verdict line goes to stdout and nothing else does" (D-21) |
| `docs/exit-codes.md` | 8-13; 19-20 | A link line; status and doctor text in classes 0 and 1. No kinds row |
| `README.md` | 239-248 | Doctor reports an older Git with exit 1 instead of exiting 6 |
| `docs/guard.md` | 19-22; 63-65 | Link to doctor; repeat the "judged in the worktree you run it from" rule in the new document |
| `docs/worktree.md` | 188-220; 248-267 | Link; the `landed` table is the reference for status's methods |
| `docs/cut.md` | 194-229 | Link; stale records are listed by status |

## Shared Patterns

### Error handling
**Source:** `src/cli/mod.rs` lines 406-412; pre-push and init add their own text to the same shape
**Apply to:** `run_status`, `run_doctor`
```rust
        Err(err) => {
            sinks.diagnostic(&format!("wsx {}: {err}", spec.name));
            let classified = exit::classify(&err);
            sinks.finish(classified.class, || {
                failure(spec, classified.kind, err.to_string(), classified.class)
            })
        }
```
Modules return `Result<Report, model::Error>`; `exit::classify` is the only place that maps errors to codes.

### Quoting
**Source:** `src/check/report.rs` lines 28-31 for display; `git::shell_word` and `git::shell_path` for printed commands
**Apply to:** both `report.rs` files
```rust
/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}
```
When `shell_word` returns `None`, print prose instead of a command (`src/worktree/report.rs:984-1006`). In JSON use
`json::bytes`.

### Git reads
**Source:** `src/git/range.rs` lines 243-250
**Apply to:** every new git child
Run in `self.worktree().unwrap_or(self.git_dir())`, pass ids or full ref names, parse strictly, and return
`Error::GitBadOutput { argv, problem }` on anything unexpected.

### Property tests
**Source:** `src/json.rs` lines 131-144 and 236-245
**Apply to:** the version-to-diagnosis rule (`git::spawn::tests`) and cut matching (`status::tests`)
```rust
    /// The cases each property runs.
    const PROPERTY_CASES: u32 = 2048;

    /// The config every `proptest!` block here takes: `PROPERTY_CASES`
    /// cases and no failure file, since the container mounts the checkout
    /// read-only. A failure prints its minimal input; it becomes a named
    /// regression test, not a persisted seed.
    fn property_config() -> Config {
        Config {
            cases: PROPERTY_CASES,
            failure_persistence: None,
            ..Config::default()
        }
    }
```
They live in `src` test modules, since a binary crate exposes nothing to `tests/`.

### Tests that discover a repository in process
**Source:** `src/git/range.rs` lines 1310-1313; `src/git/testing.rs:1481` `DISCOVERING_SUITES`
**Apply to:** new unit tests in `src/git` and `src/model`
Start with `if testing::rerun_scrubbed() { return; }`. A module under `src/git` or `src/model` that starts using it must also
be added to `DISCOVERING_SUITES`. `git::spawn::tests` is not in that list today.

### Command atomicity
`COMMANDS`, both dispatch arms, the schemas, the pins, the contract arms and the harness arms compile or pass only
together, so each command lands them in one commit.

## No Analog Found

Parts with no close match; use RESEARCH.md for these.

| Part | File | Reason | Nearest partial |
|------|------|--------|-----------------|
| Multi-line report on stdout | `src/cli/mod.rs`, `src/status/report.rs` | Every command prints at most one verdict line there | `Sinks::verdict` with `stdout_line` |
| Recursive sweep of loose ref files | `src/cut/record.rs` | Existing directory reads are one level deep | `fetch_head_paths`, `src/git/staleness.rs:89` |
| Skipped checks with a reason | `src/doctor/mod.rs` | No command reports a check it did not run as an item | `HookStatus::NotChecked { value, reason }` and `hooks_json`, `src/check/report.rs:236` |

## Metadata

**Analog search scope:** `src/`, `tests/`, `docs/`, `README.md`
**Files scanned:** about 45, read in the ranges cited
**Not run:** no build or test; this map is from reading the source
**Tracked-source check:** `git ls-files` lists every analog named
**Pattern extraction date:** 2026-12-24
