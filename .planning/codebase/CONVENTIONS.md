---
last_mapped_commit: 843bd07d4b4e8c4ebafeaa97689cfaaee0a0fdba
last_mapped_at: 2026-11-21
---
# Coding Conventions

**Analysis Date:** 2026-11-21

Scope: the Rust crate (`src/`, `tests/`, `Cargo.toml`, `clippy.toml`, `deny.toml`, `rust-toolchain.toml`, `.config/nextest.toml`). `bin/wsx` and `tests/sandbox.sh` are the frozen Python 0.1.0: read for reference only, never edit, deleted at cutover. Workflow rules live in `CONTRIBUTING.md`; agent traps in `CLAUDE.md`.

## Naming Patterns

**Files:**
- snake_case module files, one concern each: `src/git/refs.rs`, `src/git/spawn.rs`, `src/git/range.rs`, `src/model/manifest.rs`, `src/check/hooks.rs`.
- Directory modules use `mod.rs` (`src/git/mod.rs`, `src/model/mod.rs`, `src/check/mod.rs`, `src/guard/mod.rs`, `src/cli/mod.rs`), never `git.rs` beside `git/`.
- Rendering for a command lives in a `report.rs` beside its logic: `src/check/report.rs`, `src/guard/report.rs`.
- Single-file cross-cutting modules at the root: `src/exit.rs` (exit classes), `src/json.rs` (JSON emitter).
- Test-only helper modules are named `testing.rs` and declared `#[cfg(test)] pub(crate) mod testing;` (`src/git/testing.rs`).
- Harness scenario modules are named by the action they cover: `tests/harness/sync.rs`, `worktree.rs`, `check.rs`, `cut.rs`, `guard.rs`, `guard_env.rs`, `signing.rs`.

**Functions:**
- snake_case, read as what they return or do: `check_full_ref_name`, `is_branch_name`, `render_argv`, `c_quote`/`c_unquote`, `shell_word`.
- Constructors/conversions: `from_gix`, `from_hex`, `to_gix`, `from_process` (`src/git/mod.rs`, `src/git/spawn.rs`); `ExitClass::code` (`src/exit.rs`).
- Test names state the behaviour as a sentence: `error_messages_name_their_cause`, `any_git_path_round_trips`, `help_flag_is_refused`, `property_runs_its_configured_cases`. Never name tests after review rounds or finding numbers.
- Re-executed child halves end in `_child` (`remote_child`, `count_child` in `src/git/config.rs`).

**Variables:**
- Full words, no single letters except closures over one obvious item (`|byte|`, `|arg|`, `|err|`).
- Constants SCREAMING_SNAKE with a `///` doc naming why: `NO_LAZY_FETCH` (`src/git/mod.rs`), `USAGE_EXIT` (`tests/gate.rs`), `PROPERTY_CASES` (`src/model/manifest.rs`, `src/json.rs`), `MODE_EXECUTABLE`/`MODE_SYMLINK`/`MODE_TREE` (`src/git/trees.rs`). No magic numbers.

**Types:**
- UpperCamelCase newtypes over primitives for domain values: `ObjectId` (`src/git/mod.rs`).
- Error enums named `Error` per layer, variants named for the cause with struct fields (`Error::NotARepo { start, reason }`, `Error::GitFailed { argv, status, stderr }`, `Error::ShallowRepository`, `Error::ReplaceRefsPresent`).
- Closed sets are enums, not strings or ints: `ExitClass` (`src/exit.rs`), `HookStatus` and `Staleness` (`src/check/`), `ChangeKind` (`src/git/reads.rs`), `json::Value` (`src/json.rs`).
- gix types never leave `src/git/`: callers get wsx's own types (`ObjectId`, `RefRecord`, `TreeChange`, raw-byte paths).

## Code Style

**Formatting:**
- `rustfmt` defaults (no `rustfmt.toml`), edition 2024, toolchain pinned to `1.99.1` in `rust-toolchain.toml` (components clippy, rustfmt, llvm-tools, rust-analyzer). Never float the channel.
- Run via `scripts/check.sh fmt`.

**Linting:**
- `cargo clippy --all-targets -- -D warnings` via `scripts/check.sh clippy`; any warning fails.
- `clippy.toml` `disallowed-methods`:
  - `std::env::set_var` / `std::env::remove_var`: banned; scope env to the child with `Command::env`, `env_remove`, `env_clear`.
  - Every gix open/discover entry point (`gix::open`, `gix::discover*`, `ThreadSafeRepository::open*`/`discover*`, `gix::open::Options::open`): banned except `open_gix` in `src/git/repo.rs`. Open repositories only through `Repo::discover`; reach siblings through `main_repo()`/`worktrees()`.
  - gix revspec parsers (`Repository::rev_parse`, `rev_parse_single`, `revision::Spec::from_bstr`, `revision::plumbing::spec::parse`): banned; take an `ObjectId` and peel with `Repo::peel_commit`, read refs by exact name.
  - `banned_gix_entry_points_refuse_a_missing_path` in `src/git/repo.rs` calls each banned path under its own expectation, so a renamed path is caught. Add new bans there too.
- A justified exception uses `#[expect(<lint>, reason = "...")]` on the smallest item. Use `expect`, never `allow`, so a stale exception warns.
- Code with no production caller yet: `#[cfg_attr(not(test), expect(dead_code, reason = "first caller in phase 7"))]` (`src/git/mod.rs:193`, `src/git/reads.rs`, `src/git/trees.rs:27`, `src/exit.rs:47`). When phase 7 adds the caller, remove the attribute (the expectation would otherwise go unfulfilled and warn).
- `scripts/check.sh deps` (cargo-deny, `deny.toml`) whenever dependencies change; every dependency in `Cargo.toml` carries a comment justifying it, its features and its licence.

## Import Organization

**Order:**
1. `std` imports, grouped by path (`use std::process::ExitCode;`).
2. External crates (`gix`, `rustix`; in tests `proptest`, `tempfile`, `serde_json`, `jsonschema`, `proc_macro2`).
3. `crate::` / `super::` imports (`use crate::git;` in `src/exit.rs`).

Separate groups with a blank line; rustfmt sorts within a group. Module declarations (`mod x;`) and `pub use` re-exports come before `use` lines (see `src/git/mod.rs`, `src/check/mod.rs`).

**Path Aliases:**
- None. Re-export a layer's surface from its `mod.rs` (`pub use repo::Repo; pub use spawn::Git;` in `src/git/mod.rs`; `pub use hooks::HookStatus;` in `src/check/mod.rs`) and keep `src/git/` submodules private (`mod config;`).
- Refer to other layers by module path (`git::Error`, `model::...`), not by deep imports.

## Error Handling

**Patterns:**
- Each layer has one hand-written `enum Error` with `impl fmt::Display` and `impl std::error::Error` (`src/git/mod.rs`). No `thiserror`/`anyhow`.
- Every error maps to exactly one `ExitClass` (`src/exit.rs`): `Success` 0, `Problems` 1, `Usage` 2, `NotConfigured` 3, `InvalidConfig` 4, `Refused` 5, `GitFailed` 6. `docs/exit-codes.md` is the versioned table and is tested against the enum. A new error variant needs its class and, where user-visible, its doc row.
- `src/main.rs` only forwards `std::env::args_os()` to `cli::run`, which returns the `ExitCode`. Never call `std::process::exit` from a layer.
- Every refusal names its cause and, where possible, the fix. Example from `Error::ForeignOwner`: `refusing /r: it is owned by another user, ...\nTo trust it, run:\n\tgit config --global --add safe.directory /r`.
- Refuse unsupported repository states rather than read them wrong: `Reftable`, `GraftsPresent`, `ShallowRepository`, `ReplaceRefsPresent`, `ObjectStoreEnv`, `RefsNamespace`, `ImplicitWorkTree` (`src/git/mod.rs`).
- Foreign errors cross the boundary as a message only: `Error::Gix { what, message }` built with `.map_err(|err| failed(err.to_string()))?`.
- Fail rather than read partial data: `GitBadOutput`, `GitEmptyOutput` reject unparseable or empty child output; children have timeouts (`GitTimedOut`, `OpenTimedOut`).
- Propagate with `?`. No `.unwrap()` in non-test code; `expect("reason")` in tests states the invariant (`.expect("spawn scripts/check.sh")`). In tests, `unwrap_or_else(|err| panic!("{err}"))` surfaces the error text.
- Parse errors carry location and the offending text: `ParseError { line, text, problem }` (`src/model/manifest.rs`).
- The tool never prompts and never resolves a conflict for the user.

## Logging

**Framework:** None. Output is built by each command's `report.rs` and written by `src/cli/mod.rs`.

**Patterns:**
- Diagnostics go to stderr, results to stdout; the exit code carries the class (`src/exit.rs`).
- `--json` writes one compact object per run through `src/json.rs` (no serde in the binary). Byte values (paths, ref names) go through `json::bytes`: a string when UTF-8, else `{"hex": ...}`; never convert lossily. Each command's shape is pinned by a schema in `docs/json/*.v1.schema.json`.
- User-facing text is aligned, coloured only on a TTY, and says what to do next when it reports a problem (`CONTRIBUTING.md` Style).
- wsx never reads GSD, devflow or agent files (IF-02): no literal naming `ROADMAP.md`, `STATE.md`, `.planning/config.json`, `devflow.toml`, `.claude` or `.codex` anywhere in `src/`; `tests/if02_scan.rs` fails on one.

## Comments

**When to Comment:**
- Explain *why*, never *what*. A non-obvious constraint names the failure it prevents (`NO_LAZY_FETCH` doc: "so a read never reaches the network"; the gix revspec ban in `clippy.toml` names the ref that would resolve wrong).
- `Cargo.toml` comments justify every dependency and feature choice (licence, legitimacy audit, why a feature is off). Add the same for any new dependency.
- `clippy.toml` entries carry a `reason` that tells the caller the sanctioned alternative.
- Decision references use the planning id inline: `(D-06)`, `(D-08)`, `(D-09)`, `(IF-02)`, `(HARN-04)`.

**Doc comments:**
- `//!` module docs on every module, describing its contract and what it deliberately leaves out (`src/json.rs`, `src/exit.rs`, `tests/if02_scan.rs`, `tests/harness/main.rs`).
- `///` on every item, including private helpers, enum variants and tests.

## Function Design

**Size:** about 40 lines, one job each. Large files (`src/model/mod.rs` 7271 lines, `src/git/repo.rs` 3707, `src/git/config.rs` 1978) are dominated by in-file `#[cfg(test)] mod tests`.

**Parameters:** borrow (`&[u8]`, `&Path`, `&[OsString]`); raw bytes for git paths and output, not `String`. `cli::run` takes `Vec<OsString>`, never lossily converted args. Generic `I: IntoIterator<Item = S>, S: AsRef<OsStr>` for argv builders (`src/git/testing.rs`).

**Return Values:** `Result<T, Error>` in production; `Result<T, String>` in test helpers and the harness; `Option` for pure validation (`ObjectId::from_hex`). Use `bool::then` for conditional construction.

## Module Design

**Exports:** binary crate only, no lib. Items are `pub` within private modules, re-exported from `mod.rs`; `pub(crate)` for test helpers. Layers: `cli` -> `check`/`guard` -> `model` -> `git`; `exit` and `json` are shared leaves.
- The command table lives in `src/cli/commands.rs` alone; the harness includes that same file with `#[path = "../../src/cli/commands.rs"] mod commands;` so contract tests iterate the real table. Add a command there, never in a copy.

**Barrel Files:** `src/git/mod.rs` is the git layer's facade; `tests/harness/main.rs` registers scenario modules through `harness_modules!` so a module cannot be declared without being registered. Harness modules are plain private `mod` so `-D warnings` rejects unused helpers.

---

*Convention analysis: 2026-11-21*
