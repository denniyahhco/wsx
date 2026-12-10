# Phase 9: PR cut replay - Pattern Map

**Mapped:** 2026-12-10
**Files analyzed:** 25 (7 new, 18 modified)
**Analogs found:** 25 / 25 files; 5 pieces of behaviour inside them have no analog (see "No Analog Found")

Line numbers are as of `12ce456` on `workspace/denniyahh`. Every analog path below was checked with
`git ls-files` and is tracked source. Excerpts are copied from the files, not paraphrased.

The file names under `src/cut/` and `src/git/replay.rs` are RESEARCH's proposals (marked [ASSUMED]
there); only the module location `src/cut/` is a CONTEXT decision. The patterns below hold whatever
the planner names the files.

**Not decided here.** RESEARCH's Open Questions 1 to 8 stay open in this map. Questions 1 to 4 are
raised against locked decisions (D-01 is owner-confirmed), and a locked decision is the operator's to
change, not a planning agent's.
Where a pattern depends on one of them it is marked **[OQ n]**. This map also found one more
mismatch between a decision and the existing code shape: D-06's exit 2 after the model is read
(see `src/cli/mod.rs` below and "No Analog Found").

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/cut/mod.rs` (new) | service (command orchestrator) | request-response, batch over commits | `src/sync/mod.rs`, `src/worktree/new.rs`, `src/worktree/rm.rs` | exact |
| `src/cut/report.rs` (new) | utility (presenter) | transform | `src/sync/report.rs`, `src/worktree/report.rs` | exact |
| `src/cut/record.rs` (new) | model (line format: write, parse, version rule) | transform | `src/git/push.rs` (parser), `src/model/manifest.rs` (quoted values), `src/worktree/mod.rs` (record ref name) | role-match |
| `src/cut/scope.rs` (new) | utility (pure byte matcher) | transform | `src/sync/mod.rs` `sync_entry`, `src/model/manifest.rs` `covers` | partial |
| `src/git/replay.rs` (new) | service (git child adapters) | request-response (child processes), file-I/O | `src/git/patches.rs`, `src/git/merge.rs`, `src/git/worktrees.rs` | exact |
| `docs/cut.md` (new) | docs | — | `docs/sync.md` | exact |
| `docs/json/cut.v1.schema.json` (new) | config (pinned contract) | — | `docs/json/sync.v1.schema.json` | exact |
| `src/git/worktrees.rs` (+ detached add) | service | request-response | itself: `worktree_add`, `worktree_remove` | exact |
| `src/git/merge.rs` (+ merge-tree with conflicted paths) | service | request-response | itself: `merged_tree` | exact |
| `src/git/mod.rs` (`mod replay`, re-exports, maybe an error variant) | config (module wiring) | — | itself | exact |
| `src/model/mod.rs` (+ `refs/wsx/cut/` in the recorded set) | model | CRUD (ref listing) | itself: `NEW_RECORD_PREFIX`, `workspace_patterns`, `candidates` | exact |
| `src/cli/commands.rs` (`CommandId::Cut`, grammar fields, entry) | config (command table) | — | itself | role-match (the grammar extension is new) |
| `src/cli/mod.rs` (parse, usage, `run_cut`, `cut_here`) | controller | request-response | itself: `run_new` / `new_here` | exact for `run_cut`; none for the value flag |
| `src/main.rs` (`mod cut;`) | config | — | itself | exact |
| `docs/exit-codes.md`, `docs/json/README.md` (rows) | docs | — | themselves | exact |
| `tests/harness/outcome.rs` (blob-aware `Tip`) | test (observer and comparator) | transform | itself: `Tip`, `observe`, `compare_refs`, the `rust_refs_*` tests | role-match |
| `tests/harness/action.rs` (`allow_dirty`) | test | — | itself: `NewWorktree.no_sync`, `RemoveWorktree.force` | exact |
| `tests/harness/rust.rs` (argv for cut) | test (adapter) | request-response | itself | exact |
| `tests/harness/oracle.rs` (`run_cut`) | test (adapter) | request-response | itself: `not_implemented` | exact |
| `tests/harness/registry.rs` | test | — | itself | exact |
| `tests/harness/contract.rs` (`cut_cases`, pin) | test | request-response | itself: `new_cases`, `SCHEMA_PINS` | exact |
| `tests/harness/cut.rs` (enable, #47, new scenarios) | test (scenarios) | — | `tests/harness/sync.rs` (`base_remote_removed`, `record_at`), itself | exact |
| `tests/harness/signing.rs` (enable `cut_replay_signed`) | test | — | itself | exact |
| `tests/cli.rs` (cut usage) | test | request-response | itself: `assert_new_usage` | exact |
| unit tests in `src/cut/` and `src/git/replay.rs` | test | file-I/O, event-driven (kill, hook) | `src/sync/mod.rs` tests, `src/git/transaction.rs` tests | role-match |

Reused unchanged, no edit expected: `src/git/transaction.rs` (`RefUpdate::Create` and `Delete` cover
D-02), `src/git/quote.rs`, `src/json.rs`. `src/exit.rs` changes only if a new `git::Error` or
`model::Error` variant is added (see Shared Patterns, "Errors and exit classes").

## Pattern Assignments

### `src/cut/mod.rs` (service, request-response)

**Analogs:** `src/sync/mod.rs` (read order, fetch, dirty rule, lock), `src/worktree/new.rs` (report
shape, prepared transaction), `src/worktree/rm.rs` (several updates in one transaction).

**Module doc.** Each command file opens with a `//!` doc that states the read order as prose
(`src/sync/mod.rs` lines 1-45, `src/worktree/new.rs` lines 1-35). The cut's order is RESEARCH
Pattern 1; write it the same way.

**Imports** (`src/sync/mod.rs` lines 47-53):
```rust
pub mod report;

use std::path::{Path, PathBuf};
use std::process::Output;

use crate::git::{self, Git, ObjectId, Repo, WorktreeEntry};
use crate::model;
```

**Entry point: replace refs off, model before any other read** (`src/worktree/new.rs` lines 213-220; sync does the
same at `src/sync/mod.rs` lines 248-250). This one line also gives D-17: a configured but missing base
remote fails `model::resolve` as `model::Error::NoSuchRemote`, which `exit::classify` maps to exit 4
(`src/exit.rs` line 83), so cut needs no code of its own for #47.
```rust
/// Runs `wsx new` for `branch` in `repo`, syncing first when `sync` is set,
/// before any refusal, in the order the module doc gives. A created branch's
/// record is prepared before its worktree is added and committed after, so
/// a record that cannot be written leaves nothing created. Every git child
/// runs with replace refs off (`Git::with_replace_objects_off`).
pub fn run(repo: &Repo, git: &Git, branch: &[u8], sync: bool) -> Result<Report, model::Error> {
    let git = &git.with_replace_objects_off();
    let mut model = model::resolve(repo, git).and_then(model::RepoModel::require)?;
```

**Report, outcome and refusal** (`src/worktree/new.rs` lines 74-79 and `src/worktree/new.rs` lines 127-155). A `Report` struct with
public fields and a doc line each, an `Outcome` enum whose last variant is `Refused(Refusal)`, a
`Refusal` enum with data per variant, and `kind()` returning the snake_case JSON word. All derive
`Clone, Debug, PartialEq, Eq`. The D-22 refusal kinds go in `Refusal::kind`.
```rust
impl Report {
    /// Whether new refused (exit 1).
    pub fn refuses(&self) -> bool {
        matches!(self.outcome, Outcome::Refused(_))
    }
}
```
```rust
/// Why new refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The workspace tip tracks no file under a declared `only` path other
    /// than the built-ins (WTREE-02, D-09).
    NoPersonalPath {
        /// The `only` paths besides the built-ins the manifest declares, in
        /// its order; empty when it declares none.
        declared: Vec<Vec<u8>>,
    },
    /// The branch is the workspace or the integration branch.
    ProtectedBranch,
    /// The branch's record exists and the branch does not (D-06).
    StaleRecord,
    /// Something already exists at the worktree's path.
    WorktreePathExists,
}

impl Refusal {
    /// The refusal's kind as the JSON output writes it.
    pub fn kind(&self) -> &'static str {
        match self {
            Refusal::NoPersonalPath { .. } => "no_personal_path",
            Refusal::ProtectedBranch => "protected_branch",
            Refusal::StaleRecord => "stale_record",
            Refusal::WorktreePathExists => "worktree_path_exists",
        }
    }
}
```

**Returning a refusal** (`src/worktree/new.rs` lines 496-502). Refusals are `Ok(report)` with
`Outcome::Refused`, never `Err`; `Err(model::Error)` is for exits 2 to 6.
```rust
/// `report` refused with `refusal`.
fn refused(report: Report, refusal: Refusal) -> Report {
    Report {
        outcome: Outcome::Refused(refusal),
        ..report
    }
}
```

**Reading refs by exact name** (`src/sync/mod.rs` lines 224-240). `branch_ref` and `read_ref` are
`pub(crate)` and already used by `src/worktree/rm.rs` line 204; cut uses them for the D-07
"PR branch exists" check and for stale-record detection. `list_refs` is a superset listing
(`src/git/refs.rs` lines 128-134), so every caller compares the exact name.
```rust
/// `refs/heads/<branch>`.
pub(crate) fn branch_ref(branch: &[u8]) -> Vec<u8> {
    [b"refs/heads/".as_slice(), branch].concat()
}

/// The id the ref named exactly `name` holds, or `None` when there is none.
pub(crate) fn read_ref(
    repo: &Repo,
    git: &Git,
    name: &[u8],
) -> Result<Option<ObjectId>, git::Error> {
    Ok(repo
        .list_refs(git, &[name.to_vec()])?
        .into_iter()
        .find(|record| record.name == name)
        .map(|record| record.id))
}
```

**Source branch (D-03).** `repo.head_branch(git, worktree)` returns `Ok(None)` for a detached HEAD
(`src/git/worktrees.rs` lines 352-370, shown under `src/git/replay.rs`). The worktree is
`repo.worktree()` (`src/git/repo.rs` line 141); it is `None` in a bare repository.

**Dirty rule (D-08)** (`src/sync/mod.rs` lines 644-650): an operation in progress first, then tracked changes;
`tracked_changes` already ignores untracked and ignored files (`src/git/worktrees.rs` lines 274-285).
Sync's two `Refusal` variants share one kind, `dirty_worktree` (`src/sync/mod.rs` line 179).
```rust
    let unclean = match repo.pending_operation(git, &holder.path)? {
        Some(operation) => Some(Refusal::OperationInProgress { operation }),
        None => {
            let paths = repo.tracked_changes(git, &holder.path)?;
            (!paths.is_empty()).then_some(Refusal::DirtyWorktree { paths })
        }
    };
```

**Fetch (D-16)** (`src/sync/mod.rs` lines 336-344). `fetch_branch` sets `GIT_TERMINAL_PROMPT=0` and the 120 s
deadline itself (`src/git/merge.rs` lines 40-66) and returns the id this run's fetch wrote: use that
id as the base tip, never a later read of the tracking ref. A failed fetch is `git::Error::GitFailed`,
exit 6, through `?`.
```rust
    let (tip, fetched) = match &model.base_remote {
        Some(remote) => {
            let integration = &model.integration;
            let fetched =
                repo.fetch_branch(git, remote, &integration.branch, &integration.full_ref)?;
            (fetched, true)
        }
        None => (model.integration.tip.clone(), false),
    };
```

**Protected names (D-06)** (`src/worktree/mod.rs` lines 61-66). The existing helper covers workspace and
integration; D-06 adds the source branch. Note the existing commands report this as a refusal
(`Refusal::ProtectedBranch`, exit 1, `src/worktree/new.rs` lines 247-249), while D-06 asks for exit
2: see `src/cli/mod.rs` below.
```rust
/// Whether `branch` is the workspace or the integration branch, which wsx
/// never makes or records as a branch of its own: a record would drop the
/// workspace branch from inference (D-05).
pub fn is_protected(model: &Model, branch: &[u8]) -> bool {
    branch == model.workspace_branch.as_slice() || branch == model.integration.branch.as_slice()
}
```

**Ancestry and merges** go through the git binary: `repo.is_ancestor` (`src/git/merge.rs` lines
75-99), `repo.commit_parents` (lines 344-383), `repo.own_commits` and `repo.own_merges`
(`src/git/patches.rs` lines 95-113), `repo.changed_paths` (lines 235-256) for "touches only personal
paths", and `model.is_personal(path)` (`src/model/mod.rs` lines 924-929) as
`src/worktree/landed.rs` lines 112 and 351 use it. `patches.rs`'s `rev_list` helper has no
`--topo-order --reverse --parents` form; D-05's walk is a new adapter beside it.

**Publish (D-02, D-09)** (`src/worktree/new.rs` lines 270-278 and `src/worktree/new.rs` lines 322-329). `prepare_ref_transaction`
takes a `cwd` that must outlive the transaction (use the main worktree or the common dir, never the
temp worktree), an optional reflog reason, and the updates; `commit()` applies all or none.
```rust
    let start = model.workspace_tip.clone();
    let record = repo.prepare_ref_transaction(
        git,
        &main_root,
        Some(RECORD_REASON.as_bytes()),
        &[create_record(&report.record_ref, &start)],
    )?;
    repo.worktree_add(git, &main_root, &path, branch, Some(&start))?;
    record.commit()?;
```
```rust
/// The update creating `record_ref` at `target`; it must not exist until
/// its transaction commits.
fn create_record(record_ref: &[u8], target: &ObjectId) -> RefUpdate {
    RefUpdate::Create {
        name: record_ref.to_vec(),
        new: target.clone(),
    }
```

Several updates in one transaction, with the `cwd` choice (`src/worktree/rm.rs` lines 279-309):
```rust
    let main = worktrees
        .first()
        .map_or(repo.common_dir(), |entry| entry.path.as_path());
    let mut updates = vec![
        RefUpdate::Verify {
            name: model.integration.full_ref.clone(),
            old: model.integration.tip.clone(),
        },
        RefUpdate::Verify {
            name: sync::branch_ref(&model.workspace_branch),
            old: model.workspace_tip.clone(),
        },
        RefUpdate::Delete {
            name: branch_ref.clone(),
            old: tip.clone(),
        },
    ];
    if let Some(record) = &record {
        updates.push(RefUpdate::Delete {
            name: record_name.clone(),
            old: record.clone(),
        });
    }
    let transaction = repo.prepare_ref_transaction(git, main, None, &updates)?;
    if let Some(worktree) = &report.worktree {
        let ignored = repo.ignored_entries(git, worktree)?;
        require_still_held(repo, git, worktree, &branch_ref)?;
        repo.worktree_remove(git, main, worktree, force && dirty)?;
        report.ignored_removed = Some(ignored);
    }
    transaction.commit()?;
```

Reflog reasons are `const` strings named `*_REASON` with the command first:
`"wsx new: record the workspace commit the branch was made from"` (`src/worktree/new.rs` line 51),
`"wsx sync: fast-forward"` (`src/sync/mod.rs` line 59).

**[OQ 1] Stale records.** `src/git/transaction.rs` already pins that a create inside an existing
ref name fails at prepare with status 128 (test `a_create_inside_an_existing_ref_name_fails_prepare`,
lines 402-420), which is the measurement behind RESEARCH Open Question 1. Whether stale records are
deleted in a transaction of their own is the owner's call.

**Name collisions (RESEARCH Pitfall 8)** (`src/sync/mod.rs` lines 829-834 and `src/sync/mod.rs` lines 852-863).
`lies_inside` is private to `src/sync/mod.rs`; cut needs the same test against `refs/heads/` and
`refs/wsx/cut/` names. Sync reports its blocker as `git::Error::RecordBlocked` (exit 5); for cut the
planner chooses between a refusal and an error.
```rust
/// Whether the ref name `inner` lies inside `outer` (`<outer>/...`).
fn lies_inside(inner: &[u8], outer: &[u8]) -> bool {
    inner
        .strip_prefix(outer)
        .is_some_and(|rest| rest.first() == Some(&b'/'))
}
```
```rust
    let blocker = repo
        .list_refs(git, &[RECORD_PREFIX.to_vec()])?
        .into_iter()
        .map(|record| record.name)
        .find(|name| lies_inside(record_ref, name) || lies_inside(name, record_ref));
    match blocker {
        Some(blocker) => Err(git::Error::RecordBlocked {
            record: record_ref.to_vec(),
            blocker,
        }),
        None => Err(failed),
    }
```

**Temp worktree name and owner liveness (D-18, D-19)** (`src/sync/mod.rs` lines 589-613). The lock lives under
`repo.common_dir().join("wsx/...")`, is created never truncated, taken with `File::try_lock`, and a
filesystem that cannot lock is `git::Error::Io`. D-20 says cut has no lock for concurrent cuts; this
pattern is only for the per-worktree owner file RESEARCH Pattern 8 proposes.
```rust
fn take_lock(repo: &Repo) -> Result<Result<std::fs::File, PathBuf>, git::Error> {
    let lock = repo.common_dir().join("wsx/sync.lock");
    let opened = lock
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&lock)
        });
    let file = opened.map_err(|source| git::Error::Io {
        what: format!("open the sync lock {}", lock.display()),
        source,
    })?;
    match file.try_lock() {
        Ok(()) => Ok(Ok(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(Err(lock)),
        Err(std::fs::TryLockError::Error(source)) => Err(git::Error::Io {
            what: format!("lock {}", lock.display()),
            source,
        }),
    }
}
```

**Drop guard (D-18).** The only RAII cleanup in production code is `RefTransaction`
(`src/git/transaction.rs` lines 235-242): a `finished` flag, a best-effort `*_in_place(&mut self)`, and `Drop` calling it.
Copy that shape for the worktree guard; errors inside `Drop` are dropped, as there.
```rust
impl Drop for RefTransaction {
    /// Aborts a transaction neither committed nor aborted.
    fn drop(&mut self) {
        if !self.finished {
            self.abort_in_place();
        }
    }
}
```

**Test-only injection point (D-21)** (`src/git/spawn.rs` lines 397-414). The existing way to give tests a knob
the shipped binary lacks is a `#[cfg(test)]` method on the production type, with a doc line saying it
is not in the binary. There is no `#[cfg(test)]` callback inside a production function today.
```rust
    /// This helper with the removal switched off, so every child keeps the
    /// whole snapshot. It exists only for the leak control that proves the
    /// hook tests detect a leak, and is not in the shipped binary.
    #[cfg(test)]
    pub fn with_removal_disabled(self) -> Git {
        Git {
            remove_local_env: false,
            ..self
        }
    }

    /// This helper with `deadline` in place of `CHILD_DEADLINE`, so the
    /// tests of the limit need not wait ten seconds. Not in the shipped
    /// binary.
    #[cfg(test)]
    pub fn with_deadline(self, deadline: Duration) -> Git {
        Git { deadline, ..self }
    }
```

---

### `src/cut/report.rs` (utility, transform)

**Analog:** `src/sync/report.rs` (one command per file); `src/worktree/report.rs` for a smaller JSON
payload.

**Imports, prefix, `Human`, quoting helpers** (`src/sync/report.rs` lines 11-43). The prefix would be
`"wsx cut: "`.
```rust
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{Local, LocalStatus, Outcome, Refusal, Report};
use crate::git::{ObjectId, PendingOperation, c_quote, shell_path, shell_word};
use crate::json::{self, Value};

/// The prefix of every sync line on stderr and of the verdict.
const PREFIX: &str = "wsx sync: ";

/// The reflog subject of the override printed when the record already
/// holds the tip: one word `shell_word` prints bare, and not sync's own.
const OVERRIDE_REASON: &str = "wsx-sync-override";

/// A sync run's human output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Human {
    /// For stderr: what happened to the local integration branch, or a
    /// refusal's lines.
    pub diagnostics: Vec<String>,
    /// The one-line verdict, when the run has one (a refusal has none).
    pub verdict: Option<String>,
}

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

/// `path` quoted as `quoted` does.
fn quoted_path(path: &Path) -> String {
    quoted(path.as_os_str().as_bytes())
}
```

**Printed commands** (`src/sync/report.rs` lines 96-113): a command is printed only when `shell_word` (refs) or
`shell_path` (paths, D-22 and 08 D-27) returns `Some`; otherwise the prose line ends in a full stop
and the JSON `fix` is `null`.
```rust
            match shell_word(&report.workspace_branch) {
                Some(word) => {
                    let command = format!("git switch {word}");
                    let lines = vec![
                        first,
                        "Check it out in a worktree, then run wsx sync again:".to_owned(),
                        format!("\t{command}"),
                    ];
                    (lines, Some(command))
                }
                None => (
                    vec![
                        first,
                        "Check it out in a worktree, then run wsx sync again.".to_owned(),
                    ],
                    None,
                ),
            }
```

**git's stderr in a refusal (PRCUT-07, D-10)** (`src/sync/report.rs` lines 275-287); the same function is repeated
in `src/worktree/report.rs` from line 493, so each report file carries its own copy.
```rust
/// git's `stderr` as lossy UTF-8 without its trailing newline, after a `git
/// said:` line with each of its lines indented two spaces; nothing when it is
/// empty.
fn git_said(stderr: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(stderr);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    if text.is_empty() {
        return Vec::new();
    }
    std::iter::once("git said:".to_owned())
        .chain(text.split('\n').map(|line| format!("  {line}")))
        .collect()
}
```

**`human()`** (`src/sync/report.rs` lines 403-429): a refusal has no verdict; its first line gets the prefix and goes
to diagnostics.
```rust
/// The human form of `report`.
pub fn human(report: &Report) -> Human {
    let mut diagnostics: Vec<String> = local_line(report).into_iter().collect();
    diagnostics.extend(first_sync_line(report));
    let workspace = quoted(&report.workspace_branch);
    let integration = integration_name(report);
    let verdict = match &report.outcome {
        Outcome::Merged { .. } => Some(format!(
            "{PREFIX}merged {integration} into {workspace} in {}",
            worktree_name(report)
        )),
        Outcome::UpToDate => Some(format!(
            "{PREFIX}{workspace} is already up to date with {integration}"
        )),
        Outcome::Refused(refusal) => {
            let (lines, _) = refusal_lines(report, refusal);
            let mut lines = lines.into_iter();
            diagnostics.extend(lines.next().map(|first| format!("{PREFIX}{first}")));
            diagnostics.extend(lines);
            None
        }
    };
    Human {
        diagnostics,
        verdict,
    }
}
```

**Refusal member of the JSON payload** (`src/sync/report.rs` lines 441-470): `kind`, `message` (the lines joined
with a newline, no prefix), `paths`, `aborted`, `fix`. `new`, `update`, `land` and `rm` write the
same five members (`src/worktree/report.rs` lines 271-291).
```rust
/// The refusal member: kind, message (the refusal's lines joined with a
/// newline, without the prefix), paths, aborted and the printed command.
fn refusal_json(report: &Report, refusal: &Refusal) -> Value {
    let (lines, command) = refusal_lines(report, refusal);
    let paths: Vec<Value> = match refusal {
        Refusal::DirtyWorktree { paths }
        | Refusal::MergeConflict { paths, .. }
        | Refusal::UntrackedWouldBeOverwritten { paths, .. } => {
            paths.iter().map(|path| json::bytes(path)).collect()
        }
        Refusal::SyncInProgress { lock } => vec![json::bytes(lock.as_os_str().as_bytes())],
        _ => Vec::new(),
    };
    let aborted = match refusal {
        Refusal::MergeConflict { aborted, .. } | Refusal::MergeNotCommitted { aborted, .. } => {
            Value::Bool(*aborted)
        }
        _ => Value::Null,
    };
    Value::Object(vec![
        ("kind", Value::Str(refusal.kind().to_owned())),
        ("message", Value::Str(lines.join("\n"))),
        ("paths", Value::Array(paths)),
        ("aborted", aborted),
        (
            "fix",
            command.map_or(Value::Null, |command| json::bytes(command.as_bytes())),
        ),
    ])
}
```

**Payload** (`src/worktree/report.rs` lines 293-318): every member present on every outcome, `null` or empty where it does
not apply; bytes through `json::bytes`, ids as hex strings. The cut's mapping, dropped,
already-applied, `modified`-path and dirty-path lists (D-11, D-13, D-08) are arrays built the way
`paths` is above.
```rust
/// New's payload for the JSON object: every member present whatever the
/// outcome, `null` where it does not apply (D-18).
pub fn new_json(report: &new::Report) -> Vec<(&'static str, Value)> {
    let (outcome, branch_state, refusal) = match &report.outcome {
        new::Outcome::Created => ("created", Value::Null, Value::Null),
        new::Outcome::Attached => ("attached", Value::Null, Value::Null),
        new::Outcome::Existing(state) => {
            ("existing", Value::Str(state.kind().to_owned()), Value::Null)
        }
        new::Outcome::Refused(refusal) => {
            ("refused", Value::Null, new_refusal_json(report, refusal))
        }
    };
    vec![
        ("outcome", Value::Str(outcome.to_owned())),
        ("branch", json::bytes(&report.branch)),
        ("workspace_branch", json::bytes(&report.workspace_branch)),
        ("worktree", nullable_path(report.worktree.as_deref())),
        ("tip", nullable_id(report.tip.as_ref())),
        ("record_ref", json::bytes(&report.record_ref)),
        ("record", nullable_id(report.record.as_ref())),
        ("branch_state", branch_state),
        ("sync", report.sync.as_ref().map_or(Value::Null, sync_json)),
        ("refusal", refusal),
    ]
```

---

### `src/cut/record.rs` (model, transform)

**Analogs:** `src/git/push.rs` (a strict line parser for ids and names), `src/model/manifest.rs`
(C-quoted values), `src/worktree/mod.rs` (record ref name).

**Record ref name (D-01)** (`src/worktree/mod.rs` lines 28-32). The prefix constant lives in `src/model/mod.rs` because
candidate selection reads it; see that file below.
```rust
/// The ref recording that wsx made `branch` (D-04): `refs/wsx/new/`
/// followed by the branch bytes exactly as given, so slashes nest.
pub fn record_ref(branch: &[u8]) -> Vec<u8> {
    [NEW_RECORD_PREFIX, branch].concat()
}
```

**Parser shape** (`src/git/push.rs` lines 40-55 and `src/git/push.rs` lines 81-99): a pure function over `&[u8]` taking
`hex_len`, LF-terminated input required, errors as `(1-based line, problem)`, every id validated.
```rust
/// The updates in `input` with ids of `hex_len` lowercase hex digits, or the
/// 1-based number of the first line that does not parse and why. Empty
/// input is no update; any other input ends in LF.
fn parse_push_lines(input: &[u8], hex_len: usize) -> Result<Vec<PushUpdate>, (usize, String)> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let Some(body) = input.strip_suffix(b"\n") else {
        let last = input.iter().filter(|byte| **byte == b'\n').count() + 1;
        return Err((last, "it does not end in a newline".to_owned()));
    };
    body.split(|byte| *byte == b'\n')
        .enumerate()
        .map(|(index, line)| parse_line(line, hex_len).map_err(|problem| (index + 1, problem)))
        .collect()
}
```
```rust
/// The `side` id field: exactly `hex_len` lowercase hex digits, all zeros
/// meaning `None`.
fn parse_id(field: &[u8], hex_len: usize, side: &str) -> Result<Option<ObjectId>, String> {
    let lower_hex = field
        .iter()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if field.len() != hex_len || !lower_hex {
        return Err(format!(
            "the {side} id {} is not {hex_len} lowercase hex digits",
            shown(field)
        ));
    }
    if field.iter().all(|byte| *byte == b'0') {
        return Ok(None);
    }
    ObjectId::from_hex(field)
        .map(Some)
        .ok_or_else(|| format!("the {side} id {} is not an object id", shown(field)))
}
```

**Hash length.** `push.rs` gets it from the private gix handle (`src/git/push.rs` lines 33-37). `Repo.repo` is
`pub(super)` (`src/git/repo.rs` line 17), so `src/cut/` cannot call `object_hash()`: either the
parser takes `hex_len` as an argument, as `parse_push_lines` does, with a small public accessor added
in `src/git/`, or the length check stays at "40 or 64" as `ObjectId::from_hex` has it
(`src/git/mod.rs` lines 85-91).
```rust
    pub fn push_updates(&self, input: &[u8]) -> Result<Vec<PushUpdate>, Error> {
        let hex_len = self.repo.object_hash().len_in_hex();
        parse_push_lines(input, hex_len)
            .map_err(|(line, problem)| Error::PushInputInvalid { line, problem })
    }
```

**Quoted values** (`src/model/manifest.rs` lines 251-254): a value starting with `"` must be exactly one C-quoted
string; `c_unquote` already refuses text after the closing quote (`src/git/quote.rs` lines 26-33).
Write with `c_quote` (line 11).
```rust
fn path_value(value: &[u8]) -> Result<Vec<u8>, Problem> {
    if value.starts_with(b"\"") {
        return c_unquote(value).map_err(|reason| Problem::BadQuoting { reason });
    }
```

**Writing the blob.** `git.run_with_input(cwd, ["hash-object", "-w", "--stdin"], bytes)`; the
signature is at `src/git/spawn.rs` lines 689-706 and other stdin-fed children are at
`src/git/patches.rs` line 341 and `src/git/merge.rs` line 519. The stdout is the id and one LF; read
it with `ObjectId::from_hex` after `strip_suffix(b"\n")`, as `merge_head` does
(`src/git/merge.rs` lines 624-632). The child itself belongs in `src/git/`.

**A parser with no production reader in phase 9** (`src/exit.rs` lines 45-49): mark it with
`cfg_attr(not(test), expect(dead_code, reason = "..."))`, never `allow`. `src/git/repo.rs` lines
422-428 and `src/git/transaction.rs` line 166 do the same.
```rust
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the docs test reads it; --json writes the code")
    )]
    pub fn name(self) -> &'static str {
```

**Unit tests** (`src/git/push.rs` lines 107-129): small `parsed` and `refused` helpers, one behaviour per test,
a doc line per test.
```rust
    /// A 40-digit id of `digit`.
    fn id40(digit: char) -> String {
        digit.to_string().repeat(40)
    }

    /// The updates `input` names at SHA-1 length; fails the test on Err.
    fn parsed(input: &str) -> Vec<PushUpdate> {
        parse_push_lines(input.as_bytes(), 40).unwrap_or_else(|err| panic!("{err:?}"))
    }

    /// The refusal of `input` at `hex_len`; fails the test when it parses.
    fn refused(input: &str, hex_len: usize) -> (usize, String) {
        match parse_push_lines(input.as_bytes(), hex_len) {
            Ok(updates) => panic!("{input:?} parsed as {updates:?}"),
            Err(err) => err,
        }
    }

    /// An up-to-date push gives the hook no line: zero updates.
    #[test]
    fn empty_input_is_no_update() {
        assert_eq!(parsed(""), Vec::new());
    }
```

---

### `src/cut/scope.rs` (utility, transform)

**Analog (partial):** no subject matcher exists. The nearest byte-prefix matchers are
`src/sync/mod.rs` lines 554-564 and `src/model/manifest.rs` lines 313-318: `strip_prefix` chains on `&[u8]`, literal bytes, no regex
crate (RESEARCH rejects one under the dependency rule).
```rust
/// Whether a reflog subject is sync's own record entry: `None` when it is
/// not, `Some(None)` for the bare `RECORD_REASON`, and `Some(Some(bound))`
/// for `RECORD_REASON`, `BOUND_SEPARATOR` and a full hex id.
fn sync_entry(subject: &[u8]) -> Option<Option<ObjectId>> {
    let rest = subject.strip_prefix(RECORD_REASON.as_bytes())?;
    if rest.is_empty() {
        return Some(None);
    }
    let hex = rest.strip_prefix(BOUND_SEPARATOR.as_bytes())?;
    ObjectId::from_hex(hex).map(Some)
}
```
```rust
/// Whether the manifest path `entry` covers the tree path `path`: `path` is
/// `entry` itself or lies below it. Literal bytes, no glob.
pub fn covers(entry: &[u8], path: &[u8]) -> bool {
    path.strip_prefix(entry)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/"))
}
```

The subject itself is read by a git child (`--format=%s` under `--encoding=none`, as
`newest_sync_merge` does at `src/git/merge.rs` lines 406-418), so the matcher takes `&[u8]`.
Property tests exist in the crate (`proptest` in `src/json.rs` lines 132-147 and
`src/model/manifest.rs` lines 326-327) if the planner wants one for the grammar.

---

### `src/git/replay.rs` (service, child processes)

**Analogs:** `src/git/patches.rs` (plumbing reads, `-z` parsing, stdin-fed children),
`src/git/merge.rs` (a mutating child with per-child environment and a long deadline),
`src/git/worktrees.rs` (exit-code tri-state).

**It must live in `src/git/`.** `history_read`, `no_history_files`, `MERGE_DEADLINE`,
`LOCALE_VAR`, `CHILD_DEADLINE`, `NO_REPLACE_OBJECTS` and `Repo.repo` are `pub(super)` or private to
the module; adapters are `impl Repo` methods taking `git: &Git` and returning
`Result<_, Error>`.

**Module doc and imports** (`src/git/patches.rs` lines 1-17): the doc says which git commands run and why
plumbing.
```rust
//! The landed check's git children (08 D-16): which commits are a branch's
//! own, which paths they change, and their patch-ids. Each is plumbing
//! (`rev-list`, `diff-tree`, `patch-id`), never `git diff` or `git show`,
//! whose output the user's `diff.*` configuration changes. Every child that
//! reads history runs as `Repo::history_read` runs it: no replace objects,
//! and the graft and shallow files pointed where none can exist. Ids are
//! validated hex; the commits a `diff-tree` reads go on its stdin, and paths
//! go on argv after `--` under `--literal-pathspecs`.

use std::collections::{BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;

use super::merge::{ids_on_lines, shown};
use super::range::{GRAFT_FILE_VAR, SHALLOW_FILE_VAR};
use super::repo::Repo;
use super::{Error, Git, NO_REPLACE_OBJECTS, ObjectId};
```

**A diff-tree child fed ids on stdin** (`src/git/patches.rs` lines 150-161), the shape for D-12's
`diff-tree -M -C --find-copies-harder` and for "which paths does this commit change":
```rust
    fn remerge_paths(&self, git: &Git, merge: &ObjectId) -> Result<Vec<u8>, Error> {
        let args = os_args(&[
            "diff-tree",
            "--stdin",
            "--remerge-diff",
            "-r",
            "--no-commit-id",
            "--no-renames",
            "--name-only",
            "-z",
        ]);
        let stdout = self.fed_history_read(git, &args, &id_lines(std::slice::from_ref(merge)))?;
```

**Feeding stdin with the history-read environment** (`src/git/patches.rs` lines 394-409):
```rust
    fn fed_history_read(
        &self,
        git: &Git,
        args: &[OsString],
        input: &[u8],
    ) -> Result<Vec<u8>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let mut argv: Vec<OsString> = vec![NO_REPLACE_OBJECTS.into()];
        argv.extend(args.iter().cloned());
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        git.run_setting_vars(cwd, &argv, Some(input), &vars)
    }
```

**Small helpers every adapter file repeats** (`src/git/patches.rs` lines 464-496): `succeeded`, `os_args`,
`id_lines`, `path_args` (paths after `--`; the callers add `--literal-pathspecs`).
```rust
/// `output`'s stdout when it exited 0, else `Error::GitFailed` with `argv`.
fn succeeded(argv: Vec<OsString>, output: std::process::Output) -> Result<Vec<u8>, Error> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(Error::GitFailed {
            argv,
            status: output.status.code(),
            stderr: output.stderr,
        })
    }
}

/// `args` as an argv.
fn os_args(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

/// Each of `ids` and an LF: a `--stdin` child's input.
fn id_lines(ids: &[ObjectId]) -> Vec<u8> {
    ids.iter()
        .flat_map(|id| [id.to_string().as_bytes(), b"\n"].concat())
        .collect()
}

/// `--` and then `paths`, the argv tail of a path-limited child.
fn path_args(paths: &[Vec<u8>]) -> impl Iterator<Item = OsString> + '_ {
    std::iter::once(OsString::from("--")).chain(
        paths
            .iter()
            .map(|path| OsStr::from_bytes(path).to_os_string()),
    )
}
```

**Splitting `-z` path output** (`src/git/patches.rs` lines 139-144):
```rust
        let paths: BTreeSet<Vec<u8>> = stdout
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(<[u8]>::to_vec)
            .collect();
        Ok(paths.into_iter().collect())
```

**A mutating child in another worktree: per-child config, `LC_ALL=C`, 600 s**
(`src/git/merge.rs` lines 586-611). This is how production code sets git config on one child: through
`GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_n` / `GIT_CONFIG_VALUE_n` and `GIT_CONFIG_PARAMETERS` in
`Command::env`, after reading what the child would inherit. No production child passes `-c` on argv
(grep of `src/`: `-c` appears only in tests). **[OQ 2]** If hooks are silenced on the replay
children, this is the existing mechanism to copy; RESEARCH's example writes the same settings as
`-c` options. `std::env::set_var` is banned by `clippy.toml`.
```rust
        let mut key = b"branch.".to_vec();
        key.extend_from_slice(branch);
        key.extend_from_slice(b".mergeOptions");
        let inherited_count = git
            .inherited_var(worktree, CONFIG_COUNT_VAR)?
            .and_then(|count| count.to_str()?.parse::<usize>().ok())
            .unwrap_or(0);
        let count = (inherited_count + 1).to_string();
        let key_var = format!("GIT_CONFIG_KEY_{inherited_count}");
        let value_var = format!("GIT_CONFIG_VALUE_{inherited_count}");
        let mut parameters = git
            .inherited_var(worktree, CONFIG_PARAMETERS_VAR)?
            .map(OsString::into_vec)
            .unwrap_or_default();
        if !parameters.is_empty() {
            parameters.push(b' ');
        }
        parameters.extend(config_parameter_entry(&key));
        let set = [
            (CONFIG_COUNT_VAR, OsStr::new(&count)),
            (key_var.as_str(), OsStr::from_bytes(&key)),
            (value_var.as_str(), OsStr::new("")),
            (CONFIG_PARAMETERS_VAR, OsStr::from_bytes(&parameters)),
            (LOCALE_VAR, OsStr::new("C")),
        ];
        git.run_output_within(worktree, argv, &[], &set, MERGE_DEADLINE)
```

Children aimed at a worktree other than wsx's own lose git's repo-local variables automatically
(`src/git/spawn.rs` lines 510-516), which is what the temp worktree needs. `git.run(worktree, args)`
uses the 10 s default deadline; `git.run_output_within(worktree, argv, removed, set, deadline)`
(lines 600-619) returns the whole `Output` whatever the exit, which the cherry-pick and commit
children need.

**Exit-code tri-state** (`src/git/worktrees.rs` lines 352-370), the shape for `cherry-pick --no-commit` (0, 1, other) and
`diff-index --cached --quiet` (0, 1, other):
```rust
    pub fn head_branch(&self, git: &Git, worktree: &Path) -> Result<Option<Vec<u8>>, Error> {
        let argv: Vec<OsString> = HEAD_BRANCH_ARGS.iter().map(OsString::from).collect();
        let output = git.run_output_within(worktree, &argv, &[], &[], CHILD_DEADLINE)?;
        match output.status.code() {
            Some(0) => match output.stdout.strip_suffix(b"\n") {
                Some(name) => Ok(Some(name.to_vec())),
                None => Err(Error::GitBadOutput {
                    argv,
                    problem: format!("{} does not end in a newline", shown(&output.stdout)),
                }),
            },
            Some(1) => Ok(None),
            status => Err(Error::GitFailed {
                argv,
                status,
                stderr: output.stderr,
            }),
        }
    }
```

**Unmerged paths already exists** (`src/git/merge.rs` lines 646-658); call it with the temp worktree.
```rust
    pub fn unmerged_paths(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let stdout = git.run(worktree, UNMERGED_ARGS)?;
        if stdout.is_empty() {
            return Ok(Vec::new());
        }
        let Some(body) = stdout.strip_suffix(b"\0") else {
            return Err(Error::GitBadOutput {
                argv: UNMERGED_ARGS.iter().map(OsString::from).collect(),
                problem: format!("{} does not end in NUL", shown(&stdout)),
            });
        };
        Ok(body.split(|byte| *byte == 0).map(<[u8]>::to_vec).collect())
    }
```

**Parsing NUL-terminated records with fixed fields** (`src/git/worktrees.rs` lines 499-523). Every existing diff
and status child passes `--no-renames`, so nothing in `src/` parses a two-path `R` or `C` record;
this is the nearest record parser (strict: unknown record, missing path or missing final NUL is an
error string that becomes `Error::GitBadOutput`).
```rust
fn parse_status_paths(stdout: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    if stdout.is_empty() {
        return Ok(Vec::new());
    }
    let Some(body) = stdout.strip_suffix(b"\0") else {
        return Err(format!("{} does not end in a NUL", shown(stdout)));
    };
    let mut paths = Vec::new();
    for record in body.split(|byte| *byte == 0) {
        let fields = if record.starts_with(b"# ") {
            continue;
        } else if record.starts_with(b"1 ") {
            ORDINARY_FIELDS
        } else if record.starts_with(b"u ") {
            UNMERGED_FIELDS
        } else {
            return Err(format!("an unexpected record {}", shown(record)));
        };
        match record.splitn(fields + 1, |byte| *byte == b' ').nth(fields) {
            Some(path) if !path.is_empty() => paths.push(path.to_vec()),
            _ => return Err(format!("the record {} has no path", shown(record))),
        }
    }
    Ok(paths)
}
```

**Unit tests for an adapter** (`src/git/transaction.rs` lines 244-255, `src/git/transaction.rs` lines 284-290, `src/git/transaction.rs` lines 368-400):
`Scratch::new("<unique name>")`, a fixture built with `git_ok` / `write` / `commit_all`,
`Repo::discover` plus `Git::for_repo(scratch.env.clone(), &repo)`, and
`if testing::rerun_scrubbed() { return; }` as the first statement of every test that spawns git.
```rust
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::testing::{self, Scratch, T0, TICK, commit_all, git_ok, object_id, write};
    use super::super::{Error, Git, ObjectId, Repo};
    use super::RefUpdate;

    /// Fails the test with `err`.
    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }
```
```rust
    /// The repository at `dir` and a helper in the scratch environment.
    fn open(scratch: &Scratch, dir: &Path) -> (Repo, Git) {
        let repo =
            Repo::discover(dir).unwrap_or_else(|err| panic!("discover {}: {err}", dir.display()));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (repo, git)
    }
```
```rust
    #[test]
    fn committing_a_prepared_transaction_applies_every_update() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("tx-commit").expect("scratch");
        let (dir, first, second) = repo_with_x(&scratch);
        let (repo, git) = open(&scratch, &dir);
        let updates = [
            RefUpdate::Verify {
                name: b"refs/heads/main".to_vec(),
                old: second.clone(),
            },
            RefUpdate::Delete {
                name: b"refs/heads/x".to_vec(),
                old: first,
            },
            RefUpdate::Create {
                name: b"refs/heads/y".to_vec(),
                new: second.clone(),
            },
        ];
        repo.prepare_ref_transaction(&git, &dir, Some(b"wsx: test"), &updates)
            .expect("prepare")
            .commit()
            .expect("commit");
        assert_eq!(
            value(&scratch, &dir, "refs/heads/main"),
            Some(second.clone())
        );
        assert_eq!(value(&scratch, &dir, "refs/heads/x"), None);
        assert_eq!(value(&scratch, &dir, "refs/heads/y"), Some(second));
    }
```

---

### `src/git/worktrees.rs` (modified: detached add)

**Analog:** itself. `src/git/worktrees.rs` lines 35-40 and `src/git/worktrees.rs` lines 101-130. A detached add is a third argv shape
(`worktree add --quiet --detach <path> <id>`) with the same `LC_ALL=C`, `MERGE_DEADLINE` and
`GitFailed` mapping.
```rust
/// The argv of the worktree-adding child, before the branch, path and start.
const WORKTREE_ADD_ARGS: [&str; 3] = ["worktree", "add", "--quiet"];

/// The argv of the worktree-removing child, before `--force` when the
/// caller discards work and the path.
const WORKTREE_REMOVE_ARGS: [&str; 2] = ["worktree", "remove"];
```
```rust
    pub fn worktree_add(
        &self,
        git: &Git,
        cwd: &Path,
        path: &Path,
        branch: &[u8],
        start: Option<&ObjectId>,
    ) -> Result<(), Error> {
        let mut argv: Vec<OsString> = WORKTREE_ADD_ARGS.iter().map(OsString::from).collect();
        match start {
            Some(start) => argv.extend([
                "-b".into(),
                OsStr::from_bytes(branch).into(),
                path.as_os_str().into(),
                start.to_string().into(),
            ]),
            None => argv.extend([path.as_os_str().into(), OsStr::from_bytes(branch).into()]),
        }
        let locale = [(LOCALE_VAR, OsStr::new("C"))];
        let output = git.run_output_within(cwd, &argv, &[], &locale, MERGE_DEADLINE)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            })
        }
    }
```

**Removal** (`src/git/worktrees.rs` lines 141-164): `worktree_remove(git, cwd, path, true)` already runs
`git worktree remove --force <path>`, which RESEARCH measured to drop the registration even when the
directory is gone. No `git worktree prune` call exists in `src/` and RESEARCH Open Question 5 says none
should be added.
```rust
    pub fn worktree_remove(
        &self,
        git: &Git,
        cwd: &Path,
        path: &Path,
        discard: bool,
    ) -> Result<(), Error> {
        let mut argv: Vec<OsString> = WORKTREE_REMOVE_ARGS.iter().map(OsString::from).collect();
        if discard {
            argv.push("--force".into());
        }
        argv.push(path.as_os_str().into());
        let locale = [(LOCALE_VAR, OsStr::new("C"))];
        let output = git.run_output_within(cwd, &argv, &[], &locale, MERGE_DEADLINE)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::GitFailed {
                argv,
                status: output.status.code(),
                stderr: output.stderr,
            })
        }
    }
```

---

### `src/git/merge.rs` (modified: merge-tree with the conflicted paths)

**Analog:** itself, `src/git/merge.rs` lines 736-774. `merged_tree` already runs
`git --no-replace-objects merge-tree --write-tree <ours> <theirs>`, accepts exits 0 and 1, and reads
the tree id from the first line; it is a private free function that discards the rest of the output.
Rule R (RESEARCH Pattern 3, **[OQ 4]**) needs the conflicted paths too, which means
`--no-messages -z --name-only` and a NUL-split of the tail (`nul_terminated` is right below it).
```rust
fn merged_tree(
    git: &Git,
    worktree: &Path,
    ours: &ObjectId,
    theirs: &ObjectId,
) -> Result<ObjectId, Error> {
    let argv: Vec<OsString> = vec![
        NO_REPLACE_OBJECTS.into(),
        "merge-tree".into(),
        "--write-tree".into(),
        ours.to_string().into(),
        theirs.to_string().into(),
    ];
    let output = git.run_output_within(worktree, &argv, &[], &[], CHILD_DEADLINE)?;
    match output.status.code() {
        Some(0 | 1) => output
            .stdout
            .split(|byte| *byte == b'\n')
            .next()
            .and_then(ObjectId::from_hex)
            .ok_or_else(|| Error::GitBadOutput {
                problem: format!("{} does not start with a tree id", shown(&output.stdout)),
                argv,
            }),
        status => Err(Error::GitFailed {
            argv,
            status,
            stderr: output.stderr,
        }),
    }
}

/// The NUL-terminated tokens of `stdout`.
fn nul_terminated(stdout: &[u8]) -> Vec<&[u8]> {
    stdout
        .split(|byte| *byte == 0)
        .filter(|token| !token.is_empty())
        .collect()
}
```

Range and ancestry reads go through `history_read` (`src/git/merge.rs` lines 439-454), which is `pub(super)`:
```rust
    pub(super) fn history_read(
        &self,
        git: &Git,
        args: Vec<OsString>,
    ) -> Result<(Vec<OsString>, Output), Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let mut argv: Vec<OsString> = vec![NO_REPLACE_OBJECTS.into()];
        argv.extend(args);
        let (grafts, shallow) = self.no_history_files();
        let vars = [
            (GRAFT_FILE_VAR, grafts.as_os_str()),
            (SHALLOW_FILE_VAR, shallow.as_os_str()),
        ];
        let output = git.run_output_within(cwd, &argv, &[], &vars, CHILD_DEADLINE)?;
        Ok((argv, output))
    }
```

---

### `src/git/mod.rs` (modified: wiring)

**Analog:** itself, `src/git/mod.rs` lines 19-51. Modules are private (`mod x;`), listed alphabetically, and only
the types other modules name are re-exported with `pub use`; adapters reach callers as `Repo`
methods, so `mod replay;` usually needs no re-export unless it defines a public type.
```rust
mod config;
mod merge;
mod objects;
mod patches;
mod push;
mod quote;
mod range;
mod reads;
mod refs;
mod repo;
mod spawn;
mod staleness;
#[cfg(test)]
pub(crate) mod testing;
mod transaction;
mod trees;
mod worktrees;

pub use config::ConfigRead;
pub(crate) use merge::FETCH_ARGS;
pub use merge::{MERGE_REFUSED_TO_START, merge_argv};
pub use objects::{RootEntry, TipObjects};
pub use push::PushUpdate;
pub use quote::{c_quote, c_unquote};
pub use quote::{shell_path, shell_word};
pub use reads::{ChangeKind, TreeChange};
pub use refs::{RefRecord, check_full_ref_name, is_branch_name};
pub use repo::Repo;
pub use spawn::Git;
pub(crate) use staleness::epoch_seconds;
pub use transaction::RefUpdate;
pub use trees::{ListedEntry, MODE_EXECUTABLE, MODE_GITLINK, MODE_SYMLINK, MODE_TREE};
pub use worktrees::{PendingOperation, WorktreeEntry};
```

---

### `src/model/mod.rs` (modified: `refs/wsx/cut/` joins the recorded set)

**Analog:** itself, `src/model/mod.rs` lines 546-563 and `src/model/mod.rs` lines 576-580. Add a second `pub const` prefix
with its trailing slash, chain it in `workspace_patterns`, and include its names in `recorded`.
`list_refs` formats `%(refname)%00%(objectname)%00%(symref)` (`src/git/refs.rs` line 89) and never
asks the object type, so a blob under `refs/wsx/cut/` lists like any other ref.
```rust
/// Where `wsx new` records each branch it creates or attaches, one ref per
/// branch named by the branch's short name (D-04). The trailing slash is
/// part of the prefix.
pub const NEW_RECORD_PREFIX: &[u8] = b"refs/wsx/new/";

/// The listing patterns for the workspace branch: `refs/heads/<source>` when
/// `wsx.sourceBranch` names it (already a valid branch name, so it holds no
/// glob byte), else the two `CANDIDATE_PREFIXES` and `NEW_RECORD_PREFIX`.
fn workspace_patterns(source: Option<&[u8]>) -> Vec<Vec<u8>> {
    match source {
        Some(branch) => vec![branch_ref(branch)],
        None => CANDIDATE_PREFIXES
            .iter()
            .chain([&NEW_RECORD_PREFIX])
            .map(|prefix| prefix.to_vec())
            .collect(),
    }
}
```
```rust
fn candidates(listing: &[RefRecord]) -> Vec<Vec<u8>> {
    let recorded: BTreeSet<&[u8]> = listing
        .iter()
        .filter_map(|record| record.name.strip_prefix(NEW_RECORD_PREFIX))
        .collect();
```

The existing tests of this rule are in the same file's `mod tests` (the cases at lines 3790-3944 use `refs/wsx/new/` names);
D-01 asks for the same pair for the cut prefix: a recorded name is skipped, and the control without
the record is a candidate.

---

### `src/cli/commands.rs` (modified: `CommandId::Cut`, grammar)

**Analog:** itself, `src/cli/commands.rs` lines 27-48 and `src/cli/commands.rs` lines 73-79.
```rust
/// The flag of `wsx new` that skips the sync it runs first.
pub const NO_SYNC_FLAG: &str = "--no-sync";

/// The flag of `wsx rm` that removes a branch whose work would be lost.
pub const FORCE_FLAG: &str = "--force";

/// One command: its id, the word that runs it, its JSON schema version, the
/// operands it takes and its flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    /// What the dispatcher runs.
    pub id: CommandId,
    /// The argv word that selects the command.
    pub name: &'static str,
    /// The version of the command's JSON output schema.
    pub schema_version: u32,
    /// The names of the operands the command takes, in order, as usage
    /// shows them; every one is required.
    pub operands: &'static [&'static str],
    /// The flags the command takes besides `--json`; each at most once.
    pub flags: &'static [&'static str],
}
```
```rust
    CommandSpec {
        id: CommandId::New,
        name: "new",
        schema_version: 1,
        operands: &["branch"],
        flags: &[NO_SYNC_FLAG],
    },
```

Constraints the table carries:
- The file names no other module of the crate (its lines 3-6), because `tests/harness/main.rs` lines
  24-26 include it with `#[path = "../../src/cli/commands.rs"]`. A new field must be plain data.
- Every operand is required and every flag is a bare word today. `cut` needs an optional operand
  and a flag with a value (RESEARCH Pattern 9). Two other places build a `CommandSpec` literal and
  break when a field is added: `tests/harness/contract.rs` line 2413 and
  `tests/harness/registry.rs` line 443.
- Flag words are `pub const NAME_FLAG: &str` (lines 27-31) imported by `src/cli/mod.rs` line 36.

---

### `src/cli/mod.rs` (modified: parse, usage, `run_cut`)

**Analog:** itself.

**Dispatch** (`src/cli/mod.rs` lines 57-81): a match on `(spec.id, operands.as_slice())`; the fallback arm
lists every command with operands and must gain `CommandId::Cut`.
```rust
            match (spec.id, operands.as_slice()) {
                (CommandId::Check, _) => run_check(spec, &sinks),
                (CommandId::PrePush, [remote, url]) => run_pre_push(spec, &sinks, remote, url),
                (CommandId::Sync, _) => run_sync(spec, &sinks),
                (CommandId::New, [branch]) => {
                    run_new(spec, &sinks, branch, !flags.contains(&NO_SYNC_FLAG))
                }
                (CommandId::Update, [branch]) => run_update(spec, &sinks, branch),
                (CommandId::Land, [branch]) => run_land(spec, &sinks, branch),
                (CommandId::Rm, [branch]) => {
                    run_rm(spec, &sinks, branch, flags.contains(&FORCE_FLAG))
                }
                // parse() refuses any other count, so this is that refusal.
                (
                    CommandId::PrePush
                    | CommandId::New
                    | CommandId::Update
                    | CommandId::Land
                    | CommandId::Rm,
                    _,
                ) => usage_error(&Usage {
                    problem: operand_count_problem(spec, operands.len()),
                    json_for: json.then_some(spec),
                }),
            }
```

**Parse loop** (`src/cli/mod.rs` lines 137-170): `flags: Vec<&'static str>` cannot carry `--scope`'s value, and
the final check requires exactly `spec.operands.len()` operands. Both change for `cut`; the module
doc's grammar paragraph (lines 5-14) changes with them.
```rust
    let mut seen = false;
    let mut flags: Vec<&'static str> = Vec::new();
    let mut operands = Vec::new();
    for arg in rest {
        if arg == JSON_FLAG {
            if seen {
                return Err(refused(format!("{JSON_FLAG} is given more than once")));
            }
            seen = true;
        } else if let Some(flag) = spec.flags.iter().find(|flag| arg == **flag) {
            if flags.contains(flag) {
                return Err(refused(format!("{flag} is given more than once")));
            }
            flags.push(flag);
        } else if spec.operands.is_empty() {
            return Err(refused(format!(
                "{} takes no argument but {JSON_FLAG}, got {}",
                spec.name,
                shown(arg)
            )));
        } else {
            operands.push(arg.clone());
        }
    }
    if operands.len() != spec.operands.len() {
        return Err(refused(operand_count_problem(spec, operands.len())));
    }
    Ok(Parsed::Command {
        spec,
        json,
        flags,
        operands,
    })
}
```

**Usage text** (`src/cli/mod.rs` lines 172-194 and `src/cli/mod.rs` lines 200-208): `tests/cli.rs` pins the exact lines
(`"usage: wsx new [--no-sync] <branch> [--json]"` at its line 219), so the rendering of an optional
operand and a value flag is a contract the planner must spell out.
```rust
/// `spec`'s flags as usage writes them: ` [<flag>]` for each.
fn flag_names(spec: &CommandSpec) -> String {
    spec.flags.iter().map(|flag| format!(" [{flag}]")).collect()
}

/// `spec`'s operands as usage writes them: ` <name>` for each.
fn operand_names(spec: &CommandSpec) -> String {
    spec.operands
        .iter()
        .map(|operand| format!(" <{operand}>"))
        .collect()
}

/// The problem of a run of `spec`, a command with operands, given `count`
/// of them.
fn operand_count_problem(spec: &CommandSpec, count: usize) -> String {
    let noun = if count == 1 { "argument" } else { "arguments" };
    format!(
        "{} takes{} besides {JSON_FLAG}, got {count} {noun}",
        spec.name,
        operand_names(spec)
    )
}
```
```rust
    stderr_line("usage: wsx --version");
    for spec in COMMANDS {
        stderr_line(&format!(
            "usage: wsx {}{}{} [{JSON_FLAG}]",
            spec.name,
            flag_names(spec),
            operand_names(spec)
        ));
    }
```

**`run_cut` and `cut_here`** (`src/cli/mod.rs` lines 395-446): validate the name with `git::is_branch_name`
before any repository read (D-06, 08 D-28), then run, render through `Sinks`, exit `Problems` when
`report.refuses()`, and classify an `Err`.
```rust
fn run_new(spec: &'static CommandSpec, sinks: &Sinks, branch: &OsStr, sync: bool) -> ExitCode {
    if !git::is_branch_name(branch.as_bytes()) {
        return usage_error(&Usage {
            problem: format!(
                "{} takes a branch name git accepts, got '{}'",
                spec.name,
                shown(branch)
            ),
            json_for: sinks.json.then_some(spec),
        });
    }
    match new_here(branch.as_bytes(), sync) {
        Ok(report) => {
            let human = worktree::report::new_human(&report);
            for line in &human.diagnostics {
                sinks.diagnostic(line);
            }
            if let Some(verdict) = &human.verdict
                && let Err(code) = sinks.verdict(verdict)
            {
                return code;
            }
            let class = if report.refuses() {
                ExitClass::Problems
            } else {
                ExitClass::Success
            };
            sinks.finish(class, || {
                envelope(spec, worktree::report::new_json(&report))
            })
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

/// New's report for `branch` in the repository containing the current
/// directory, syncing first when `sync` is set.
fn new_here(branch: &[u8], sync: bool) -> Result<worktree::new::Report, model::Error> {
    let cwd = std::env::current_dir().map_err(|source| git::Error::Io {
        what: "read the current directory".to_owned(),
        source,
    })?;
    let repo = Repo::discover(&cwd)?;
    let git = Git::from_process(&repo);
    worktree::new::run(&repo, &git, branch, sync)
}
```

**Mismatch to resolve in the plan.** `usage_error` is reachable only before the repository is
opened. D-06 makes "the PR name equals the source, workspace or integration branch" exit 2, and the
default name `<source>-pr` is known only after HEAD is read, so both checks run after
`model::resolve`. `cut::run` returns `Result<Report, model::Error>` and no `model::Error` or
`git::Error` variant maps to `ExitClass::Usage` (`src/exit.rs` lines 77-177). The existing commands
report the same condition as a refusal, exit 1 (`protected_branch`). The plan needs either a new
path for a late usage error or an operator decision on D-06; this map does not choose.

---

### `src/main.rs` (modified)

`src/main.rs` lines 10-18: add `mod cut;` in alphabetical order.
```rust
mod check;
mod cli;
mod exit;
mod git;
mod guard;
mod json;
mod model;
mod sync;
mod worktree;
```

---

### `docs/cut.md`, `docs/json/cut.v1.schema.json`, `docs/exit-codes.md`, `docs/json/README.md`

- **`docs/cut.md`** follows `docs/sync.md`: an opening paragraph linking `exit-codes.md` and the
  schema (lines 1-6), `## What it does` as a numbered list (8-24), `## What sync reads, and when`
  (26), `## The record` (52), `## Refusals` as a table `refusal.kind | What wsx left behind | Fix
  wsx prints` quoting wsx's own messages (99-112), `## Failures` as `error.kind | Exit | Meaning and
  fix` (114-133), `## Limits` (135). RESEARCH asks `docs/cut.md` to state the rename-similarity
  limit, the pushed-blob-ref note and the attribute-source pitfall under Limits.
- **Schema** (`docs/json/sync.v1.schema.json` lines 1-18): draft 2020-12, a `oneOf` over one `$defs` entry per outcome plus
  `failure`, and shared `bytes`, `nullable_bytes`, `id`, `nullable_id` definitions (lines 20-65).
  A schema file never changes once its blob is pinned (`docs/json/README.md` lines 68-77), so pin it
  only when final.
```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "wsx sync --json, schema version 1",
  "description": "The one object `wsx sync --json` prints on stdout: merged or up_to_date for exit 0, refused for exit 1, a failure object for exit 2 to 6. See docs/json/README.md for the envelope, the byte encoding and the versioning rule.",
  "oneOf": [
    {
      "$ref": "#/$defs/merged"
    },
    {
      "$ref": "#/$defs/up_to_date"
    },
    {
      "$ref": "#/$defs/refused"
    },
    {
      "$ref": "#/$defs/failure"
    }
  ],
```
- **`docs/json/README.md`**: one row in the table at lines 9-17 and a clause in the sentence at
  lines 19-22 naming `docs/cut.md`.
- **`docs/exit-codes.md`**: the class table's rows for 0 and 1 (lines 17-18) enumerate commands by
  name, and lines 8-11 link each command's doc; add cut to each. A new error kind gets a row in the
  Kinds table "in the same commit as the variant that introduces it" (lines 83-84). Refusal kinds
  are not listed there: they live in the command's doc and schema.

---

### `tests/harness/outcome.rs` (modified: a ref that points at a blob)

**Analog:** itself.

**`Tip`** (`tests/harness/outcome.rs` lines 95-105); the comparator destructures every expectation without `..` (module doc
lines 4-6), so a new variant is a compile error until `compare_refs` handles it.
```rust
#[derive(Clone, Debug, PartialEq)]
pub enum Tip {
    /// The ref holds what it held before: the same object, or for a symbolic
    /// ref the same target name.
    Unchanged,
    /// The ref points at a commit with exactly these properties.
    Commit(CommitExpect),
    /// The ref holds the same object as the ref named here holds after the
    /// action (both object refs).
    SameAs(String),
}
```

**Where the observer fails today** (`tests/harness/outcome.rs` lines 362-371): it calls `read_commit`
(`git cat-file commit`, line 536) on every object tip. Checked for this map on git 2.56.1 in a
scratch repository: `git cat-file commit <blob>` exits 128 ("bad file"), while
`git rev-list --topo-order --reverse <commit> <blob> --not <commit>` and the same with the blob
after `--not` both exit 0 and list only commits. So `read_new_commits` (lines 436-460) needs no
change; only this loop does.
```rust
    let mut commits = BTreeMap::new();
    let tips = refs.values().filter_map(|value| match value {
        RefValue::Object(id) => Some(id),
        RefValue::Symbolic(_) => None,
    });
    for id in tips.chain(&new_commits) {
        if !commits.contains_key(id) {
            commits.insert(id.clone(), read_commit(fixture, id)?);
        }
    }
```

**Learning the object type in the listing child that already runs** (`tests/harness/outcome.rs` lines 388-395):
`for-each-ref` accepts `%(objecttype)` (checked in the same scratch repository: it printed `blob`
for the record ref), so the type can come from this format string with no extra child.
```rust
fn read_refs(fixture: &Fixture, repo: &str) -> Result<BTreeMap<String, RefValue>, String> {
    let listing = fixture.git_ok(
        repo,
        [
            "for-each-ref",
            "--format=%(refname)%00%(symref)%00%(objectname)",
        ],
    )?;
```

**Comparator arm to copy** (`tests/harness/outcome.rs` lines 1336-1350):
```rust
            Tip::Commit(commit) => match now {
                RefValue::Object(id) => match after.commits.get(id) {
                    Some(observed) => compare_commit(name, commit, observed, mismatches),
                    None => mismatches.push(Mismatch {
                        field: Field::RefTip(name.clone()),
                        expected: format!("commit {}", show(&subject(&commit.message))),
                        got: format!("object {id}, which the observer did not record"),
                    }),
                },
                RefValue::Symbolic(_) => mismatches.push(Mismatch {
                    field: Field::RefTip(name.clone()),
                    expected: format!("commit {}", show(&subject(&commit.message))),
                    got: describe_ref(now, after),
                }),
            },
```

**Tests of an expectation, each with its control** (`tests/harness/outcome.rs` lines 2567-2585): `fields_around(name, setup,
act, expected)` (lines 2496-2513) builds a devflow fixture, snapshots around `act`, and returns the
mismatched fields. A blob `Tip` needs the same trio: accepted, missing (`Field::RefSet`), wrong
content (`Field::RefTip`).
```rust
/// A record wsx writes at the ref it names meets the expectation.
#[test]
fn rust_refs_accept_a_record_at_the_named_ref() {
    let fields = fields_around(
        "record_at_named_ref",
        no_step,
        record_at_origin_develop_step,
        unchanged_with_record,
    );
    assert_eq!(fields, []);
}

/// The control: with no record written, the expected record is missing
/// from the ref set.
#[test]
fn rust_refs_report_a_missing_record() {
    let fields = fields_around("record_missing", no_step, no_step, unchanged_with_record);
    assert_eq!(fields, [Field::RefSet]);
}
```

---

### `tests/harness/action.rs`, `rust.rs`, `oracle.rs`, `registry.rs` (modified: `allow_dirty`)

**`Action`** (`tests/harness/action.rs` lines 35-46 and `tests/harness/action.rs` lines 59-64): a boolean field beside the others, as `no_sync`
and `force` are. Every site that destructures or builds `Action::Cut` follows:
`action.rs` lines 80 and 160-173 (`Display`), `rust.rs` lines 59-69 and the argv table at 300-315,
`oracle.rs` lines 280-292, `registry.rs` lines 260-266, and every `Action::Cut { .. }` literal in
`tests/harness/cut.rs` (lines 111, 344, 358, 1169, 1334).
```rust
    /// Create a worktree for `branch`, syncing first unless `no_sync`.
    NewWorktree {
        checkout: String,
        branch: String,
        no_sync: bool,
    },
    /// Cut a clean PR branch.
    Cut {
        checkout: String,
        scope: Option<String>,
        pr_branch: Option<String>,
    },
```
```rust
    /// Remove the worktree for `branch`.
    RemoveWorktree {
        checkout: String,
        branch: String,
        force: bool,
    },
```

**Rust adapter** (`tests/harness/rust.rs` lines 59-69 and `tests/harness/rust.rs` lines 78-83); its unit test pins the argv per action
(`tests/harness/rust.rs` lines 300-315), so a row with `--allow-dirty` belongs there.
```rust
        Action::Cut {
            scope, pr_branch, ..
        } => {
            if let Some(scope) = scope {
                push("--scope");
                push(scope);
            }
            if let Some(pr_branch) = pr_branch {
                push(pr_branch);
            }
        }
```
```rust
        Action::RemoveWorktree { branch, force, .. } => {
            push(branch);
            if *force {
                push("--force");
            }
        }
```
```rust
        (
            Action::Cut {
                checkout: work(),
                scope: None,
                pr_branch: None,
            },
            vec!["cut"],
        ),
        (
            Action::Cut {
                checkout: work(),
                scope: Some("02-02".to_owned()),
                pr_branch: Some("pr/x".to_owned()),
            },
            vec!["cut", "--scope", "02-02", "pr/x"],
        ),
```

**Oracle adapter** (`tests/harness/oracle.rs` lines 341-350): what the script cannot express returns `not_implemented`
with a reason (helper at `oracle.rs` lines 211-216), and the scenario declares
`OracleSide::NotImplemented` in a `rust_only` entry (`tests/harness/scenario.rs` lines 59-61).
```rust
    let mut args: Vec<&OsStr> = Vec::new();
    if let Some(scope) = scope {
        if !is_phase_number(scope) {
            return not_implemented(
                action,
                "cut-pr-branch.sh scopes a cut only by phase number (--phase <N>)",
            );
        }
        args.extend([OsStr::new("--phase"), OsStr::new(scope)]);
    }
```

**Registry** (`tests/harness/registry.rs` lines 260-266) and the IF-02 rule (`tests/harness/registry.rs` lines 392-403): every command in `COMMANDS`
needs an entry with its Rust side enabled whose subject is a no-GSD repository and which has a
devflow-layout control expecting the same exit. For `cut` that entry is `cut::no_gsd_repo`, so it
must be enabled in the plan that adds `cut` to the table or
`registry::every_command_runs_in_a_repo_without_agent_files` fails.
```rust
fn cut_action() -> Action {
    Action::Cut {
        checkout: WORK.to_owned(),
        scope: None,
        pr_branch: None,
    }
}
```
```rust
/// Each command in `commands` without an enabled Rust run in a repository
/// that has no GSD, devflow or agent files, behaving as in the configured
/// fixture (IF-02, D-15): a gap unless an entry with its Rust side enabled
/// has a no-GSD subject running the command and a devflow-layout control
/// running it too, expecting the same exit.
fn no_agent_file_gaps(commands: &[CommandSpec], entries: &[Entry]) -> Vec<String> {
    let runs: Vec<NoAgentFilesRun> = entries
        .iter()
        .filter(|entry| entry.rust_disabled.is_none())
        .filter_map(|entry| no_agent_files_run(&(entry.build)()))
        .filter(|run| !run.devflow_exits.is_empty())
        .collect();
```

---

### `tests/harness/contract.rs` (modified: `cut_cases`, schema pin)

**Analog:** itself. Both exhaustive matches need a `CommandId::Cut` arm (`tests/harness/contract.rs` lines 1602-1609 and
`tests/harness/contract.rs` lines 2128-2135), fed by one `cut_cases(prefix)` function.
```rust
            CommandId::Sync => sync_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
            CommandId::New => new_cases("every")
                .into_iter()
                .map(|(_, case)| case)
                .collect(),
```
```rust
            CommandId::Sync => sync_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
            CommandId::New => new_cases("schema")
                .into_iter()
                .map(|(name, case)| schema_case(name, case))
                .collect(),
```

**A `*_cases` function** (`tests/harness/contract.rs` lines 3062-3087): one `contract("<prefix>_<name>")` fixture per
case, fixture steps reused from the scenario modules, `CaseInput { args, .. }` for the arguments
after the command, the expected exit, and an `also` check on the object.
```rust
fn new_cases(prefix: &str) -> Vec<NamedCase> {
    let mut created = contract(&format!("{prefix}_new_created"));
    advance_develop(&mut created.fixture).unwrap_or_else(|err| panic!("{err}"));
    let mut no_sync = contract(&format!("{prefix}_new_no_sync"));
    advance_develop(&mut no_sync.fixture).unwrap_or_else(|err| panic!("{err}"));
    let branch = |args: &[&str]| CaseInput {
        args: args.iter().map(OsString::from).collect(),
        ..CaseInput::default()
    };
    vec![
        (
            "created",
            JsonCase {
                input: branch(&[NEW_BRANCH]),
                also: Some(new_created_after_a_merge),
                ..JsonCase::new(created, 0)
            },
        ),
        (
            "created_without_sync",
            JsonCase {
                input: branch(&["--no-sync", NEW_BRANCH]),
                also: Some(new_created_without_sync),
                ..JsonCase::new(no_sync, 0)
            },
        ),
```

**Pin** (`tests/harness/contract.rs` lines 2215-2230): a ninth row, the array length goes to 9, the blob is
`git hash-object --no-filters docs/json/cut.v1.schema.json`.
```rust
/// Every schema file's pinned blob: `(command, schema version, blob)`, the
/// blob being what `git hash-object --no-filters
/// docs/json/<command>.v<N>.schema.json` prints. A schema file never changes
/// once pinned: a change bumps the command's `schema_version` in
/// `src/cli/commands.rs`, adds `<command>.v<N+1>.schema.json` and a row
/// here, and keeps the old file and row (docs/json/README.md).
const SCHEMA_PINS: [(&str, u32, &str); 8] = [
    ("check", 1, "4dddf8bbb55fbcde054f2946b76105761202bfc1"),
    ("pre-push", 1, "970c6be5ab90abd9f4afbd301910cd8618c40853"),
    ("sync", 1, "999dad4a46c87ff903559680a249850e17443b74"),
    ("new", 1, "05a5e0557ad8c9e82c8ab49e3e5dbccfb321cc2e"),
    ("update", 1, "f9cb7d53a2041a956a097ba442b407372864879b"),
    ("land", 1, "ae4fe7919b945c607cbc58965b7a2198ae48da8e"),
    ("rm", 1, "80161edb873e737d4bcdd9479b48c5c33ba04a7f"),
    ("rm", 2, "90b4fffbecbbdf44faa55571c5b342eead6f260c"),
];
```

---

### `tests/harness/cut.rs` and `tests/harness/signing.rs` (modified: enable, #47, new scenarios)

**Registry lines** (`tests/harness/cut.rs` lines 1499-1513 and `tests/harness/signing.rs` lines 140-143). Enabling is
`name: oracle, rust_enabled;` (`tests/harness/scenario.rs` lines 697-705; `rust_only` entries become
`name: rust_only, rust_enabled;` as `tests/harness/sync.rs` line 1456 shows for the oracle kind).
Under `rust_enabled` every case expecting a non-zero exit needs `.rust_stderr(b"...")`
(`scenario.rs` lines 79-82 and 700-703). RESEARCH Open Question 7 keeps `scoped_and_unscoped_commits`
disabled. `existing_pr_branch_with_extra_commits` and `recut_after_squash_merge` carry a phase 10
reason today; RESEARCH assumption A8 is that the latter can be enabled in phase 9, and D-07 bears on
the former. Enabling either is the planner's call.
```rust
scenarios! {
    self_test: oracle, rust = "Rust side not enabled until phase 9";
    quoted_personal_names: oracle, rust = "Rust side not enabled until phase 9";
    topic_merge_dropped: oracle, rust = "Rust side not enabled until phase 9";
    integration_merged_into_feature: oracle, rust = "Rust side not enabled until phase 9";
    merge_resolution_adds_personal_file: oracle, rust = "Rust side not enabled until phase 9";
    existing_pr_branch_with_extra_commits: oracle, rust = "Rust side not enabled until phase 10";
    conflict_leaves_partial_pr_branch: oracle, rust = "Rust side not enabled until phase 9";
    scoped_and_unscoped_commits: oracle, rust = "Rust side not enabled until phase 10";
    fork_layout: oracle, rust = "Rust side not enabled until phase 9";
    recut_after_squash_merge: oracle, rust = "Rust side not enabled until phase 10";
    no_gsd_repo: oracle, rust = "Rust side not enabled until phase 9";
    no_gsd_custom_personal_path: rust_only, rust = "Rust side not enabled until phase 9";
    merge_resolution_only_personal_file: oracle, rust = "Rust side not enabled until phase 9";
}
```
```rust
scenarios! {
    sync_merge_signed: oracle, rust = "Rust side not enabled until phase 7";
    cut_replay_signed: oracle, rust = "Rust side not enabled until phase 9";
}
```

**#47, `fork_layout`'s counterpart** (now: `tests/harness/cut.rs` lines 1177-1179 and `tests/harness/cut.rs` lines 1231-1240):
```rust
/// The exit code devflow's cut was observed returning when the base remote
/// is gone: `git fetch upstream develop` fails under `set -e`.
const NO_BASE_REMOTE_EXIT: i32 = 128;
```
```rust
    .control(
        Role::Counterpart,
        fork_phase_cut(fork_phase_without_upstream)
            .expect(Outcome {
                exit: NO_BASE_REMOTE_EXIT,
                ..refusal()
            })
            .oracle_stderr(b"fatal: 'upstream' does not appear to be a git repository\n"),
    )
    .harn06(CaseKind::ForkLayout)
```

**What it becomes: sync's scenario for the same condition** (`tests/harness/sync.rs` lines 535-557 with
`tests/harness/sync.rs` lines 467-473): expect exit 4, `Class::Regression { reason }`,
`OracleSide::Recorded(<the oracle's 128 outcome>)`, the oracle's stderr kept, and a `rust_stderr`
pin. The message comes from the model error and the prefix from `src/cli/mod.rs` line 368
(`"wsx {name}: {err}"`), so the pin is expected to be sync's text with `cut` in place of `sync`;
confirm it by running the scenario, not by copying.
```rust
/// wsx's refusal when `wsx.baseRemote` names a removed remote.
const NO_SUCH_REMOTE_WSX: &[u8] =
    b"wsx sync: wsx.baseRemote names the remote upstream, which this repository does not define.\n";

/// Why a removed base remote differs from the oracle's exit.
const REMOTE_GONE_EXIT: &str = "wsx.baseRemote naming a remote the repository does not define is \
     invalid configuration, exit 4, before any fetch; the oracle passes git's 128 through";
```
```rust
/// D-16: `wsx.baseRemote` names `upstream` after the remote was removed.
/// wsx refuses with invalid configuration, exit 4, before any fetch; the
/// oracle's fetch fails and it passes git's 128 through. Nothing changes on
/// either side.
fn base_remote_removed() -> Scenario {
    Scenario::new(
        "base_remote_removed",
        Case::new(
            RepoConfig::devflow().with_remotes("upstream", "origin"),
            advance_upstream_then_drop_it,
            Action::Sync {
                checkout: WORK.to_owned(),
            },
        )
        .expect(no_change(4))
        .class(Class::Regression {
            reason: REMOTE_GONE_EXIT,
        })
        .oracle(OracleSide::Recorded(no_change(128)))
        .oracle_stderr(b"fatal: 'upstream' does not appear to be a git repository\n")
        .rust_stderr(NO_SUCH_REMOTE_WSX),
    )
}
```

**The record as a Rust-side-only expectation (D-23)** (`tests/harness/sync.rs` lines 47-58 and
`tests/harness/worktree.rs` lines 152-160): a helper returning `Vec<RefExpect>` passed to `.rust_refs(...)`; the
oracle side never sees it. Existing helpers use `Tip::SameAs`, which compares object ids and so
cannot describe a blob whose id depends on replayed commit ids: the cut record needs the new blob
`Tip` from `outcome.rs`. The negative control is a case whose expectation fails without the record,
as `rust_refs_report_a_missing_record` shows at the comparator level.
```rust
/// The ref holding wsx sync's record for the workspace branch both presets
/// check out (D-01).
pub const RECORD_REF: &str = "refs/wsx/synced/workspace/dev";

/// The record wsx writes and the oracle does not (D-18): `RECORD_REF` at the
/// tip of `<remote>/develop` after the action.
pub fn record_at(remote: &str) -> Vec<RefExpect> {
    vec![RefExpect {
        name: RECORD_REF.to_owned(),
        tip: Tip::SameAs(format!("refs/remotes/{remote}/develop")),
    }]
}
```
```rust
/// `PHASE_RECORD_REF` at the commit the new branch was made from, which a
/// run that adds no commits leaves at the branch's tip: the one record a
/// `--no-sync` run writes.
fn phase_record() -> RefExpect {
    RefExpect {
        name: PHASE_RECORD_REF.to_owned(),
        tip: Tip::SameAs(PHASE_REF.to_owned()),
    }
}
```

**Scenario building blocks already in the file** (`tests/harness/cut.rs` lines 271-291 and `tests/harness/cut.rs` lines 105-119):
`refusal()` for exit 1 with nothing changed, `fixed(case, expected, recorded, defect)` for a
`fixed:` class, `cut_outcome(...)` (lines 240-269) for a successful cut, `topic_cut` / `phase_cut`
(lines 340-364) for the two action shapes.
```rust
/// What the oracle prints when a replayed commit conflicts; the commit id
/// and the conflicting paths follow it.
const UNRESOLVED_CONFLICT: &[u8] = b"error: unresolved code conflict in commit ";

/// A refused cut: exit 1 with refs, commits and files unchanged.
fn refusal() -> Outcome {
    Outcome {
        exit: 1,
        refs: RefsExpect::Unchanged,
        new_commits: Vec::new(),
        files: FilesExpect::Unchanged,
    }
}

/// `case` expecting `expected`, where the oracle was observed doing
/// `recorded` instead.
fn fixed(case: Case, expected: Outcome, recorded: Outcome, defect: &'static str) -> Case {
    case.expect(expected)
        .class(Class::Fixed { defect })
        .oracle(OracleSide::Recorded(recorded))
}
```
```rust
    Scenario::new(
        "self_test",
        phase_upstream_fixed(
            Case::new(
                RepoConfig::devflow(),
                phase_branch,
                Action::Cut {
                    checkout: PHASE_CHECKOUT.to_owned(),
                    scope: Some("1".to_owned()),
                    pr_branch: None,
                },
            ),
            expected,
        ),
    )
```

**A fixture step that installs a hook** (`tests/harness/sync.rs` lines 1197-1216), for the message-rewriting
`prepare-commit-msg` scenario **[OQ 2]** and the failing-signer scenario: resolve the path with
`git rev-parse --git-path hooks/<name>` so `core.hooksPath` is honoured, write it mode 0755.
Signing fixtures come from `RepoConfig::with_signing()` (`tests/harness/fixture.rs` lines 155-160);
arbitrary local config from `with_local_config(key, value)` (lines 149-153); manifest lines from
`with_manifest_entry(kind, path)` (lines 143-147), which D-13's `modified`-path scenario needs.
```rust
/// Fixture steps: `advance_develop`, then a pre-merge-commit hook that
/// prints `refused by hook` to stderr and exits 1, written mode 0755 at the
/// path `git rev-parse --git-path hooks/pre-merge-commit` names in `work`, so
/// `core.hooksPath` is honoured.
pub fn hook_refuses_merge(fixture: &mut Fixture) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    advance_develop(fixture)?;
    let hook = fixture.git_ok(WORK, ["rev-parse", "--git-path", "hooks/pre-merge-commit"])?;
    let hook =
        String::from_utf8(hook).map_err(|err| format!("the hook path is not UTF-8: {err}"))?;
    let hook = fixture.checkout(WORK).join(hook.trim_end());
    if let Some(parent) = hook.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("create {}: {err}", parent.display()))?;
    }
    std::fs::write(&hook, b"#!/bin/sh\necho refused by hook >&2\nexit 1\n")
        .map_err(|err| format!("write {}: {err}", hook.display()))?;
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
        .map_err(|err| format!("chmod {}: {err}", hook.display()))
}
```

---

### `tests/cli.rs` (modified: cut usage)

**Analog:** itself, `tests/cli.rs` lines 218-263 and `tests/cli.rs` lines 285-296. Usage tests run outside any
repository with a git ceiling, pin the usage line as a constant, and assert exit 2, empty stdout and
a `wsx: ` problem line. Cases the grammar adds: `--scope` with no value, `--scope` twice,
`--allow-dirty` twice, two operands, a name `is_branch_name` refuses.
```rust
/// The usage line of `wsx new`.
const NEW_USAGE: &str = "usage: wsx new [--no-sync] <branch> [--json]";

/// Runs `wsx <args>` in a fresh empty directory under the test's scratch
/// root, with git's ceiling at its parent, so a run that reached discovery
/// would find no repository rather than the checkout the tests run in.
fn run_wsx_outside_a_repo(args: &[&str]) -> Output {
    let scratch =
        tempfile::TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).expect("make a scratch directory");
    let ceiling = scratch
        .path()
        .parent()
        .expect("the scratch directory has a parent");
    Command::new(wsx_bin())
        .args(args)
        .current_dir(scratch.path())
        .env("GIT_CEILING_DIRECTORIES", ceiling)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_CONFIG")
        .env_remove("GIT_PREFIX")
        .output()
        .expect("spawn the wsx binary")
}

/// Asserts `wsx <args>` is a usage error whose problem line holds `problem`,
/// with the usage line of new on stderr and nothing on stdout.
fn assert_new_usage(args: &[&str], problem: &str) {
    let output = run_wsx_outside_a_repo(args);
    let stdout = String::from_utf8(output.stdout).expect("wsx stdout is UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("wsx stderr is UTF-8");
    assert_eq!(output.status.code(), Some(2), "exit code, stderr: {stderr}");
    assert_eq!(stdout, "", "a usage error without --json writes no stdout");
    assert!(
        stderr
            .lines()
            .any(|line| line.starts_with("wsx: ") && line.contains(problem)),
        "a problem line holding {problem:?}, got {stderr:?}"
    );
    assert!(
        stderr.lines().any(|line| line == NEW_USAGE),
        "the new usage line, got {stderr:?}"
    );
}
```
```rust
#[test]
fn new_with_no_sync_twice_exits_with_usage() {
    assert_new_usage(
        &["new", "--no-sync", "--no-sync", "feature/x"],
        "--no-sync is given more than once",
    );
}

#[test]
fn new_without_a_branch_exits_with_usage() {
    assert_new_usage(&["new"], "got 0 arguments");
}
```

---

### Unit tests for failure, leftovers and interruption (D-19, D-21)

**Analog:** `src/sync/mod.rs` `mod tests` (from line 1346).

**Helpers each test module defines for itself** (`src/sync/mod.rs` lines 1360-1371); the fixture builder
`workspace_repo(&scratch)` at lines 1373-1411 makes a source repository, a clone with
`workspace/dev`, a `.wsx.conf` and `wsx.sourceBranch`, and asserts the model resolves.
```rust
    /// Fails the test with `err`.
    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }

    /// `Repo::discover(path)` and a helper with the scratch environment.
    fn open(scratch: &Scratch, path: &Path) -> (Repo, Git) {
        let repo =
            Repo::discover(path).unwrap_or_else(|err| panic!("discover {}: {err}", path.display()));
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (repo, git)
    }
```

**Holding a lock from a test** (`src/sync/mod.rs` lines 5243-5261), for "a leftover whose owner is alive is not
swept":
```rust
    /// Opens the sync lock of `work`'s repository, creating it, and takes it
    /// without waiting, panicking when it is not taken. Returns its path and
    /// the file holding it.
    fn hold_lock(scratch: &Scratch, work: &Path) -> (PathBuf, std::fs::File) {
        let lock = sync_lock(scratch, work);
        if let Some(parent) = lock.parent() {
            std::fs::create_dir_all(parent)
                .unwrap_or_else(|err| panic!("create {}: {err}", parent.display()));
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&lock)
            .unwrap_or_else(|err| panic!("open {}: {err}", lock.display()));
        file.try_lock()
            .unwrap_or_else(|err| panic!("lock {}: {err}", lock.display()));
        (lock, file)
    }
```

**Killing a run mid-way** (`src/sync/mod.rs` lines 5390-5407, `src/sync/mod.rs` lines 5472-5503, `src/sync/mod.rs` lines 5529-5544): the parent
re-executes the test binary on an `#[ignore]`d child test with `testing::spawn_child`, waits for a
marker file with a deadline, kills the child, then asserts on the repository. The child test reads
its repository from an environment variable set only on the child. This precedent uses
`Child::kill` (SIGKILL); see "No Analog Found" for SIGINT.
```rust
    /// A child process that is killed and reaped when this is dropped, every
    /// error ignored; `release`, when given, is written first, so an
    /// upload-pack wrapper the child's fetch left polling for it proceeds at
    /// once.
    struct KillOnDrop {
        child: std::process::Child,
        release: Option<PathBuf>,
    }

    impl Drop for KillOnDrop {
        fn drop(&mut self) {
            if let Some(release) = &self.release {
                let _ = std::fs::write(release, b"");
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
```
```rust
        let mut env = scratch.env.clone();
        env.push((HOLDER_REPO.into(), work.clone().into()));
        let child = testing::spawn_child("sync::tests::lock_holder_child", &env, &work)
            .unwrap_or_else(|err| panic!("{err}"));
        let mut holder = KillOnDrop {
            child,
            release: Some(release.clone()),
        };
        let started = std::time::Instant::now();
        while !ready.exists() {
            if let Ok(Some(status)) = holder.child.try_wait() {
                panic!("the lock holder exited before its fetch: {status}");
            }
            assert!(
                started.elapsed() < HOLDER_DEADLINE,
                "the lock holder never reached its fetch"
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let lock = sync_lock(&scratch, &work);
        let probe = std::fs::OpenOptions::new()
            .write(true)
            .open(&lock)
            .unwrap_or_else(|err| panic!("open {}: {err}", lock.display()));
        assert!(
            matches!(probe.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
            "the lock holder does not hold {}",
            lock.display()
        );
        drop(probe);
        holder.child.kill().expect("kill the lock holder");
        holder.child.wait().expect("reap the lock holder");
```
```rust
    /// Syncs the repository `HOLDER_REPO` names, as the child
    /// `lock_left_by_a_killed_run_is_released` kills during its fetch.
    #[test]
    #[ignore = "child half of lock_left_by_a_killed_run_is_released; runs only when re-executed"]
    fn lock_holder_child() {
        let Some(work) = std::env::var_os(HOLDER_REPO) else {
            return;
        };
        let repo = Repo::discover(Path::new(&work))
            .unwrap_or_else(|err| panic!("discover {}: {err}", work.display()));
        let env: testing::Env = std::env::vars_os()
            .filter(|(key, _)| key != HOLDER_REPO)
            .collect();
        let git = Git::for_repo(env, &repo);
        let _ = run(&repo, &git);
    }
```

**Injecting a git failure with a hook the test installs** (`src/sync/mod.rs` lines 5546-5567), the
`interrupted_sync` mechanism (its builder is lines 5569-5616). RESEARCH Pattern 8 notes that if
replay children run with hooks off **[OQ 2]** this cannot inject into the replay, and proposes a
`gpg.program` script that fails on its second call instead; a `reference-transaction` hook still
sees the final publish.
```rust
    /// Installs a reference-transaction hook in `work` that rejects the
    /// second prepared transaction naming the record (07-04's probe is the
    /// first, the record write the second) and counts each one, a line per
    /// prepare, in the file it returns.
    fn reject_second_record_write(scratch: &Scratch, work: &Path) -> PathBuf {
        let count = scratch.root.join("record-prepares");
        let prepares = testing::sh_quote(&count);
        ref_hook(
            scratch,
            work,
            &format!(
                "#!/bin/sh\n\
                 input=$(cat)\n\
                 [ \"$1\" = prepared ] || exit 0\n\
                 printf '%s\\n' \"$input\" | grep -q ' {RECORD}$' || exit 0\n\
                 echo prepared >> {prepares}\n\
                 [ \"$(wc -l < {prepares})\" -eq 2 ] && exit 1\n\
                 exit 0\n"
            ),
        );
        count
    }
```

## Shared Patterns

### Model first, replace refs off
**Source:** `src/worktree/new.rs` lines 218-220, `src/sync/mod.rs` lines 248-250
**Apply to:** `src/cut/mod.rs` `run`
`let git = &git.with_replace_objects_off();` then
`model::resolve(repo, git).and_then(model::RepoModel::require)?` before any other repository read
(D-22, 08 D-20). Sync also refuses a graft file and a shallow history next (lines 272-284); whether
cut does is not stated in CONTEXT.

### Raw bytes end to end
**Source:** `src/sync/report.rs` lines 4-9 and 35-43; `src/git/quote.rs` lines 11, 54, 82
**Apply to:** `src/cut/mod.rs`, `src/cut/report.rs`, `src/cut/record.rs`, `src/git/replay.rs`
Branch names, paths and subjects are `Vec<u8>` / `&[u8]`. Children print `-z` and are fed NUL or LF
records on stdin. Prose uses `c_quote`; JSON uses `json::bytes` (`src/json.rs` line 32); a printed
command uses `shell_word` for refs and `shell_path` for paths and is omitted when either returns
`None`.

### Environment and deadlines on children
**Source:** `src/git/merge.rs` lines 586-611; `src/git/spawn.rs` lines 588-619
**Apply to:** every new child in `src/git/replay.rs`, `worktrees.rs`, `merge.rs`
Environment only through `run_output_within(.., removed, set, deadline)` or `run_setting_vars`;
`LC_ALL=C` on any child whose stderr is shown or matched; `MERGE_DEADLINE` (600 s) for children that
check out, merge, run drivers or sign; `CHILD_DEADLINE` (10 s) for reads; history reads through
`history_read` or `fed_history_read` so replace refs, grafts and a shallow file cannot change a
range.

### Refusals
**Source:** `src/worktree/new.rs` lines 127-155 and 496-502; `src/sync/report.rs` lines 441-470;
`src/cli/mod.rs` lines 360-365
**Apply to:** `src/cut/mod.rs`, `src/cut/report.rs`, `run_cut`
A refusal is `Ok(Report { outcome: Outcome::Refused(..), .. })`, exit 1, a `refusal` object with
`kind`, `message`, `paths`, `aborted`, `fix`, and no `error` key (07 D-15, 08 D-18). Every refusing
harness case pins wsx's own stderr with `rust_stderr` (STATE blocker carried into this phase).

### Errors and exit classes
**Source:** `src/exit.rs` lines 73-84 and 136-177; `docs/exit-codes.md` lines 83-84
**Apply to:** any plan that adds a `git::Error` or `model::Error` variant
```rust
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
pub fn classify(err: &model::Error) -> Classified {
    let (class, kind) = match err {
        model::Error::Git(inner) => return of_git(inner),
        model::Error::KeyRepeated { .. } => (ExitClass::InvalidConfig, "key_repeated"),
        model::Error::KeyEmpty { .. } => (ExitClass::InvalidConfig, "key_empty"),
        model::Error::NotABranchName { .. } => (ExitClass::InvalidConfig, "not_a_branch_name"),
        model::Error::NoSuchRemote { .. } => (ExitClass::InvalidConfig, "no_such_remote"),
        model::Error::BaseRefMissing { .. } => (ExitClass::InvalidConfig, "base_ref_missing"),
```
Both `classify` and `of_git` deny wildcard arms, so a new variant does not compile until it has a
class and a kind; the doc test `exit_codes_doc_lists_every_class_and_kind` (`src/exit.rs` lines
821-830) then requires its row in `docs/exit-codes.md`; `git::Error`'s `Display` (`src/git/mod.rs`
from line 380) needs its message and the file's tests cover each message. D-15 needs no new variant:
a failed replay child is `Error::GitFailed { argv, status, stderr }`, which is already exit 6 and
already renders git's stderr.

### Dead code
**Source:** `src/exit.rs` lines 45-48; `src/git/repo.rs` lines 422-428 and line 30
**Apply to:** the record parser and any adapter whose first caller is phase 10
`#[cfg_attr(not(test), expect(dead_code, reason = "..."))]` with a short reason naming the phase of
the first caller.

### Test conventions
**Source:** `CLAUDE.md` "Repo traps"; `src/git/transaction.rs` lines 244-290; `tests/harness/scenario.rs` lines 697-705
**Apply to:** every plan's verification
One named test per command, chained with `&&`:
`scripts/check.sh test -E 'test(=cut::self_test::rust)'`. Scenario tests are named
`<module>::<scenario>::rust` and `::oracle` in the `harness` binary. Each new expectation ships with
a control that fails for the intended reason. Tests write only under `Scratch` or
`CARGO_TARGET_TMPDIR` (the container mounts the checkout read-only).

## No Analog Found

Behaviour inside the files above that nothing in the codebase does yet. The planner should use
RESEARCH for these; the nearest existing code is named so the style still matches.

| Behaviour | In file | Nearest existing code | Why it is not an analog |
|-----------|---------|-----------------------|-------------------------|
| A flag that takes a value and an optional operand | `src/cli/commands.rs`, `src/cli/mod.rs` | `parse`, lines 137-170 | every flag is a bare word and every operand is required |
| A usage error (exit 2) found after the model is read (D-06) | `src/cli/mod.rs`, `src/cut/mod.rs` | `run_new`'s pre-read check; `Refusal::ProtectedBranch` | no error variant maps to `ExitClass::Usage`; the same condition is a refusal elsewhere |
| Parsing `R` and `C` records with two paths from `-z` name-status output (D-12) | `src/git/replay.rs` | `parse_status_paths`, `src/git/worktrees.rs` lines 499-523 | every existing diff and status child passes `--no-renames` |
| A `#[cfg(test)]` callback between two steps of a production loop, and a panic test that asserts cleanup on unwind (D-21) | `src/cut/mod.rs` | `Git::with_deadline`, `src/git/spawn.rs` lines 408-414; `RefTransaction`'s `Drop` | existing test knobs are builder methods, and no test joins a panicking thread |
| Sending SIGINT to a process group and asserting on what is left (D-21) | integration test | `lock_left_by_a_killed_run_is_released`, `src/sync/mod.rs` lines 5425-5527 | it uses `Child::kill`; `rustix` is used only for `geteuid` (`src/git/repo.rs` line 409), though its `process` feature is enabled in `Cargo.toml` line 29 |

Also without precedent, and tied to open questions rather than to a missing pattern: silencing
hooks on selected children **[OQ 2]**, the rename-following leak guard **[OQ 3]**, and the sweep of
leftover worktrees by probing owner locks (the lock half has an analog, the sweep does not).

## Metadata

**Analog search scope:** `src/` (cli, cut's siblings sync and worktree, git, model, exit, json),
`tests/harness/`, `tests/cli.rs`, `docs/`
**Files scanned:** 40 read in part or whole, all tracked (`git ls-files`); the frozen Python
(`bin/wsx`, `tests/sandbox.sh`) and `tests/oracle/` were not used as analogs
**Checks run for this map:** one scratch-repository probe on git 2.56.1 (blob ref against
`cat-file commit`, `rev-list` and `for-each-ref %(objecttype)`). Nothing else was executed: the
expected `rust_stderr` text for #47 and the claim that D-17 needs no cut-side code are read from the
source, not run.
**Graph:** `graphify-out/graph.json` was present but not used; excerpts and line numbers come from
direct reads at `12ce456`
**Pattern extraction date:** 2026-12-10
