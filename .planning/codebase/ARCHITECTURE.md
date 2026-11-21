---
last_mapped_commit: 843bd07d4b4e8c4ebafeaa97689cfaaee0a0fdba
last_mapped_at: 2026-11-21
---
<!-- refreshed: 2026-11-21 -->
# Architecture

**Analysis Date:** 2026-11-21

## System Overview

```text
┌─────────────────────────────────────────────────────────────┐
│  CLI  `src/main.rs` -> `cli::run` (`src/cli/mod.rs`)          │
│  argv parsed against `cli::commands::COMMANDS`; `Sinks`      │
│  route stderr/stdout/JSON; exit code via `src/exit.rs`       │
├──────────────────────────────┬──────────────────────────────┤
│  `wsx check`  `src/check/`    │  `wsx pre-push` `src/guard/`  │
│  run -> evaluate (pure)      │  run -> decide (pure)        │
│  hooks, staleness, report    │  report                      │
└──────────────┬───────────────┴───────────────┬──────────────┘
               │  both call model::resolve first │
               ▼                                 ▼
┌─────────────────────────────────────────────────────────────┐
│  Repository model  `src/model/` (resolve, Model, manifest)   │
└────────────────────────────┬────────────────────────────────┘
                             ▼  wsx-owned types only (ObjectId, Vec<u8>)
┌──────────────────────────────┬──────────────────────────────┐
│ gix reads `src/git/repo.rs`  │ git binary `src/git/spawn.rs`│
│ `reads.rs` `objects.rs`      │ `trees.rs` `range.rs`        │
│ `refs.rs` `config.rs`        │ `staleness.rs` `push.rs`     │
└──────────────────────────────┴──────────────────────────────┘
                             ▼
              Git repository on disk (objects, refs, config, reflog)

Rendering side: `src/json.rs` (Value tree, no serde), `src/check/report.rs`,
`src/guard/report.rs` (human lines + JSON payload).
Test side: `tests/harness/` oracle (`tests/oracle/*.sh`) vs the `wsx` binary.
Frozen reference: `bin/wsx`, `tests/sandbox.sh` (Python 0.1.0, deleted at cutover).
```

## Component Responsibilities

| Component | Responsibility | File |
|-----------|----------------|------|
| Entry | Declares modules, calls `cli::run(args_os)` | `src/main.rs` |
| CLI | Grammar (`wsx --version` or `wsx <name> <operands> [--json]`), usage errors (exit 2), `Sinks`, JSON envelope/failure objects, `run_check`, `run_pre_push` | `src/cli/mod.rs` |
| Command table | `CommandId`, `CommandSpec`, `COMMANDS`; data only, `#[path]`-included by test crates | `src/cli/commands.rs` |
| Exit classes | `ExitClass`, `classify(&model::Error)`; table in `docs/exit-codes.md` | `src/exit.rs` |
| JSON | `json::Value` compact renderer; `bytes()` -> string or `{"hex":...}` | `src/json.rs` |
| Check | Divergence check DIV-01: `run`, pure `evaluate`, `Report`, `Problem`, `ProblemKind` | `src/check/mod.rs` |
| Hook-mode rule | Hooks under `core.hooksPath` committed 100755; symlink resolution in tip tree (`SYMLINK_HOPS`) | `src/check/hooks.rs` |
| Staleness | Integration-ref reflog time + newest `FETCH_HEAD`; reported, never judged | `src/check/staleness.rs`, `src/git/staleness.rs` |
| Check report | Human lines (`c_quote`, `encode_path`) and JSON payload | `src/check/report.rs` |
| Guard | Pre-push GUARD-01/02: exemptions, unbounded-range refusals, per-ref tree + range path checks; `Outcome`, `RefReport`, `Hit` | `src/guard/mod.rs` |
| Guard report | Human lines, `SKIP_LINE` (`WSX_SKIP=1`), `BYPASS_HINT`, JSON; never prints remote URL | `src/guard/report.rs` |
| Model | Resolve workspace branch, tip, integration branch, remotes, worktree dir, manifest | `src/model/mod.rs` |
| Manifest | `.wsx.conf` parse / normalise / encode / `covers()` | `src/model/manifest.rs` |
| Git facade | Module list, `ObjectId`, `Error`, `NO_LAZY_FETCH`, `NO_REPLACE_OBJECTS` | `src/git/mod.rs` |
| Repo discovery | Single gix open site (`open_gix`), env/ownership/ceiling refusals | `src/git/repo.rs` |
| Process runner | `Git` spawns real `git` with scoped env, deadlines, stdin | `src/git/spawn.rs` |
| Tree reads | `cat-file`/`ls-tree` via stdin requests; `TreeEntry`, `ListedEntry`, `MODE_*` | `src/git/trees.rs` |
| Range reads | Pushed range + per-commit paths via git; shallow/graft/presence probes | `src/git/range.rs` |
| Push lines | Parse pre-push stdin into `PushUpdate` (`Repo::push_updates`) | `src/git/push.rs` |
| Other reads | ahead/behind + `TreeChange` (`reads.rs`), `TipObjects` (`objects.rs`), refs (`refs.rs`), `ConfigRead` (`config.rs`), quoting (`quote.rs`) | `src/git/` |
| Test repos | `#[cfg(test)]` builders | `src/git/testing.rs` |

## Pattern Overview

**Overall:** Single binary crate, layered: CLI -> command modules (`check`, `guard`) -> model -> git adapter (gix for discovery/reads, git binary for object/range reads and history changes).

**Key Characteristics:**
- Every command resolves the model first (`model::resolve`, which refuses replace refs before any object read), then reads objects; no command reads HEAD, the index or the working tree, and none writes.
- Judgement is pure: `check::evaluate` and the guard's decide step work over the model and paths already read, so a moving ref cannot mix two tips.
- gix types never leave `src/git/`; callers see `ObjectId` and raw `Vec<u8>` bytes.
- git children lead with `--no-replace-objects` and `--no-lazy-fetch`; paths and ids travel on stdin or after `--end-of-options`, never as pathspecs.
- Output has two forms per command: human (stderr diagnostics + verdict) and `--json` (one object on stdout, last, schema-versioned per `CommandSpec.schema_version`, schemas in `docs/json/`).
- Exit codes are a versioned contract (`src/exit.rs`, `docs/exit-codes.md`). Non-interactive: never prompts; only `pre-push` reads stdin.

## Layers

**CLI:**
- Purpose: parse, dispatch, render, exit
- Location: `src/main.rs`, `src/cli/`, `src/exit.rs`, `src/json.rs`
- Depends on: `check`, `guard`, `model`, `git`
- Used by: users, git (pre-push hook), `tests/cli.rs`, `tests/harness/rust.rs`

**Commands:**
- Purpose: one module per command, each with `run` + `report`
- Location: `src/check/`, `src/guard/`
- Depends on: `model`, `git`, `json`
- Used by: `src/cli/mod.rs`

**Model:**
- Purpose: one resolved view of the repository (config keys `wsx.sourceBranch`, `wsx.baseRemote`, `wsx.pushRemote`, `wsx.baseRef`, `wsx.worktreeDir`; `.wsx.conf` at workspace tip)
- Location: `src/model/`
- Depends on: `crate::git` only

**Git adapter:**
- Purpose: all repository access
- Location: `src/git/`
- Depends on: `gix`, `rustix`

## Data Flow

### `wsx check`

1. `cli::run` parses argv, selects `CommandId::Check` (`src/cli/mod.rs:39`)
2. `run_check` -> `check_here`: `Repo::discover` + `Git` (`src/cli/mod.rs:272,300`)
3. `check::run` resolves the model, reads tip tree diff, hooks listing and staleness (`src/check/mod.rs:118`)
4. `check::evaluate` judges changes against the manifest (`src/check/mod.rs:218`)
5. `check::report::human` / `json` render; `Sinks` emit; errors go through `exit::classify` (`src/exit.rs:77`)

### `wsx pre-push <remote> <url>`

1. `run_pre_push` -> `pre_push_here` (`src/cli/mod.rs:355,397`); `WSX_SKIP=1` short-circuits with `SKIP_LINE`
2. `guard::run` resolves the model; unconfigured repo passes with stdin unread (`src/guard/mod.rs:125`)
3. stdin parsed by `Repo::push_updates` (`src/git/push.rs`); per update: exemption (delete, workspace branch to push remote) (`exempt`, `src/guard/mod.rs:390`)
4. Refusals for unbounded ranges: grafts/shallow, no base remote, unfetched old values (`refuse_unbounded`, `refuse_unfetched`)
5. Per checked ref: tip tree paths, then range commits' first-parent paths (`src/git/range.rs`), judged via `judged_paths` and manifest
6. `guard::report` renders; refusal exits non-zero so git aborts the push

**State Management:**
- No wsx state beyond git: local config `wsx.*` keys and the `.wsx.conf` blob at the workspace tip.

## Key Abstractions

- **`CommandSpec` / `COMMANDS`:** the single command table. `src/cli/commands.rs`
- **`Repo`:** gix handle with canonical paths; reads implemented as `impl Repo` blocks across `src/git/*.rs`. `src/git/repo.rs`
- **`Git`:** builder-style spawner. `src/git/spawn.rs`
- **`ObjectId`:** hash-kind-independent lowercase hex. `src/git/mod.rs:66`
- **`Model` / `RepoModel`:** resolved repository. `src/model/mod.rs`
- **`Manifest` / `Entry`:** personal-path list. `src/model/manifest.rs`
- **`check::Report`, `guard::Outcome`:** command results consumed by their `report` modules.
- **`json::Value`:** ordered output tree. `src/json.rs:15`
- **`ExitClass`:** exit-code class. `src/exit.rs:10`
- **Harness `Scenario`/`Case`/`Outcome`:** `tests/harness/scenario.rs`, `tests/harness/outcome.rs`

## Entry Points

**Binary:** `src/main.rs` — `wsx --version`, `wsx check [--json]`, `wsx pre-push <remote> <url> [--json]`.
**Hook integration:** `integrations/husky-init.sh`, `shell/fish/functions/git.fish`, `docs/guard.md`.
**Test targets:** `tests/cli.rs`, `tests/harness/main.rs` (`60:harness_modules!(sync, worktree, check, cut, guard, guard_env, signing);`), `tests/gate.rs`, `tests/gate_controls.rs`, `tests/if02_scan.rs`, `tests/image_parity.rs`, `tests/repo_policy.rs`, `tests/setup_repo.rs`.

## Architectural Constraints

- **Threading:** single-threaded; children via `std::process`; gix `interrupt` feature off.
- **Global state:** none; `std::env::set_var`/`remove_var` banned in `clippy.toml`; scope env with `Command::env`.
- **gix open ban:** gix open/discover entry points are `disallowed-methods` except `open_gix` in `src/git/repo.rs`.
- **Revspec ban:** gix `rev_parse*` banned; take an `ObjectId` and `Repo::peel_commit`.
- **No network:** `--no-lazy-fetch` on every model child; no gix network features.
- **No JSON crate in the binary:** `src/json.rs`; `serde_json` is a dev-dependency used to parse renderings back.
- **Circular imports:** none; `cli` -> `check`/`guard` -> `model` -> `git`. `src/cli/commands.rs` imports nothing from the crate.

## Anti-Patterns

### Opening a repo outside `Repo::discover`
**What happens:** calling `gix::open`/`discover` directly.
**Why it's wrong:** ignores hook env (`GIT_DIR`, `GIT_INDEX_FILE`).
**Do this instead:** `Repo::discover` (`src/git/repo.rs`).

### Passing a path or ref name as a git argument
**What happens:** `git ls-tree <commit> -- <path>` style argv.
**Why it's wrong:** pathspec magic and newlines change meaning.
**Do this instead:** stdin requests (`src/git/trees.rs`), ids after `--end-of-options` (`src/git/range.rs`).

### Printing raw bytes
**What happens:** writing a path/ref straight to the terminal or JSON.
**Do this instead:** `git::c_quote` for prose, `json::bytes` for JSON (`src/check/report.rs`).

### Judging inside the read step
**Do this instead:** read everything first, then a pure `evaluate`/decide (`src/check/mod.rs:218`).

## Error Handling

**Strategy:** typed `Error` enums per layer (`src/git/mod.rs:122`, `src/model/mod.rs`) with actionable `Display`; `exit::classify` maps a `model::Error` to an `ExitClass` and a JSON `kind`; CLI renders `failure` objects with `--json`.

**Patterns:**
- `refuse_*` functions return `Result<(), Error>` before work.
- Staleness reads never fail: a failed read is a null time with its reason (`TimeRead`).

## Cross-Cutting Concerns

**Logging:** none; `Sinks` in `src/cli/mod.rs` own every output line.
**Validation:** ref names (`src/git/refs.rs`), manifest paths (`normalize_path`), push-line ids (`src/git/push.rs`).
**Authentication:** delegated to the git binary; guard output never holds the remote URL.

---

*Architecture analysis: 2026-11-21*
