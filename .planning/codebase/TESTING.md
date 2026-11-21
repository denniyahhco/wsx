---
last_mapped_commit: 843bd07d4b4e8c4ebafeaa97689cfaaee0a0fdba
last_mapped_at: 2026-11-21
---
# Testing Patterns

**Analysis Date:** 2026-11-21

## Test Framework

**Runner:**
- cargo-nextest (version pinned in `scripts/install-tools.sh`), driven by `scripts/check.sh`; `--no-tests=fail` is always set on the command line.
- Config: `.config/nextest.toml` (default location): writes `target/nextest/default/junit.xml` for the TDD gate's RED-evidence classifier, and shows the output of `registry::rust_sides_not_enabled` (the list of disabled Rust sides) in every run's summary.
- Rust toolchain `1.99.1` (`rust-toolchain.toml`). The same gate runs in the pinned image via `scripts/check-in-container.sh`.

**Assertion Library:**
- std `assert!`/`assert_eq!` with a message naming the case; `proptest` (`prop_assert_eq!`) for properties.
- Dev-deps (`Cargo.toml`): `tempfile`, `proptest` (`default-features = false`), `serde_json` (independent parser for `--json` output), `jsonschema` (validates output against `docs/json/*.schema.json`), `proc-macro2` (tokeniser for the IF-02 source scan).

**Run Commands:**
```bash
scripts/check.sh all                               # fmt, clippy, test: the gate for every change
scripts/check.sh test                              # suite only
scripts/check.sh test -E 'test(=module::name)'     # one named test; chain several with &&, never '|'
scripts/check.sh coverage                          # cargo llvm-cov, CARGO_LLVM_COV_SETUP=no
scripts/check-in-container.sh all                  # in the CI image
```

## Test File Organization

**Location:**
- Unit tests in-file: `#[cfg(test)] mod tests` at the bottom of each `src/` module (`src/git/mod.rs`, `src/check/mod.rs`, `src/guard/mod.rs`, `src/exit.rs`, `src/json.rs`, ...). `src/model/mod.rs` (194 tests) and `src/git/repo.rs` (88) hold the most.
- Shared unit helpers: `src/git/testing.rs` (`Scratch`, `hermetic_env`, `git_ok`, `commit_all`, `install_hook`, `child_print`, `all_bytes_repo`).
- Integration targets in `tests/`:
  - `tests/cli.rs`: the binary's argument surface.
  - `tests/if02_scan.rs`: tokenises `src/` and fails on a literal naming an agent/GSD file; controls plant a copy of `src/` under `CARGO_TARGET_TMPDIR`.
  - `tests/gate.rs`, `tests/gate_controls.rs`: `scripts/check.sh` contract and its negative controls.
  - `tests/image_parity.rs`, `tests/repo_policy.rs`, `tests/setup_repo.rs`: tooling and script contracts.
- Black-box scenario harness: one target `tests/harness/main.rs`.
- Oracle: vendored devflow shell scripts `tests/oracle/*.sh` plus `oracle.patch`; fixture crate `tests/fixtures/env-ban/` (proves the clippy env ban bites).

**Naming:**
- Harness scenario tests: `<module>::<scenario>::<side>`, e.g. `sync::self_test::oracle`, `sync::self_test::rust`.
- Unit/integration tests: behaviour sentences (`help_flag_is_refused`).

**Structure:**
```
tests/harness/
├── main.rs          # harness_modules!(sync, worktree, check, cut, guard, guard_env, signing)
├── scenario.rs      # Scenario/Case/Class/Kind, scenarios! macro, runner
├── fixture.rs       # Fixture, Ident, RepoConfig, ACTION_TIME, T0, TICK
├── outcome.rs       # Outcome/Snapshot, observe, compare, *Expect types
├── env.rs           # hermetic_env, ScenarioDirs
├── oracle.rs        # runs patched copy of tests/oracle scripts
├── rust.rs          # runs the wsx binary
├── contract.rs      # every command in src/cli/commands.rs: exit codes, --json vs schema
├── if02_runtime.rs  # wsx check output unchanged across agent-file states
├── action.rs, registry.rs, coverage.rs, provenance.rs, hermeticity.rs
└── sync.rs, worktree.rs, check.rs, cut.rs, guard.rs, guard_env.rs, signing.rs  # scenarios
```

## Test Structure

**Suite Organization (integration contract test, `tests/gate.rs`):**
```rust
fn assert_refused(args: &[&str], expected_stderr: &str) {
    let output = check_sh_test(args);
    assert_eq!(output.status.code(), Some(USAGE_EXIT), "check.sh test {args:?} exit code; stderr: {stderr:?}");
    assert!(stderr.contains(expected_stderr), "...");
    assert!(!stdout.contains("OK"), "...");
}

#[test]
fn help_flag_is_refused() {
    assert_refused(&["--help"], "not '--help'");
}
```

**Patterns:**
- Setup: `Scratch::new(name)` / `tempfile::TempDir::new_in` under `CARGO_TARGET_TMPDIR` (never RAM-backed `/tmp`); auto-removed on panic.
- Assertions check exit code, the intended stderr text, and absence of a false success, separately. No regex alternation where both halves are required.
- Messages name the input (`"only {}", shown(value)`) so a failure is readable.
- One scenario per test.
- Every guard has a negative control: a known-positive sample that must still trip it (`tests/gate_controls.rs`, the planted-`src/` controls in `tests/if02_scan.rs`, `property_runs_its_configured_cases`).

## Mocking

**Framework:** None. Tests run the real `git` binary and real gix against scratch repositories.

**Patterns:**
```rust
// Re-executed child: the parent spawns the test binary with a scoped env,
// the ignored child prints a key=value the parent asserts on (src/git/config.rs)
#[test]
#[ignore = "child half of the config scope tests; runs only when re-executed"]
fn count_child() {
    let start = std::env::var_os(START_VAR).expect("the parent set the start directory");
    match Repo::discover(Path::new(&start)).and_then(|found| found.read_config(&Git::from_process(&found))) {
        Ok(read) => testing::child_print("count", read.values(KEY).len()),
        Err(err) => testing::child_print("error", err.to_string().replace('\n', "\\n")),
    }
}
```

**What to Mock:**
- Nothing. Isolate instead: every child starts from `env_clear` plus harness keys (scenario `HOME`, `XDG_*`, git config, fixed `PATH`, `GIT_CEILING_DIRECTORIES` at the scratch parent) plus `LLVM_*` (`tests/harness/env.rs`, `hermetic_env` in `src/git/testing.rs`). Hooks are real scripts via `install_hook`.
- Process env: never `std::env::set_var` (banned by `clippy.toml`); to vary env, re-execute a `_child` test with `Command::env`. `tests/harness/guard_env.rs` covers hook-environment variants this way.

**What NOT to Mock:**
- git, gix, the filesystem, the `wsx` binary, `scripts/check.sh`, the JSON schemas.

## Fixtures and Factories

**Test Data:**
```rust
// tests/harness/sync.rs
pub const SEED_FILES: [File; 2] = [(b"README.md", b"# Fixture\n"), (b"src/a.txt", b"a\n")];
pub const WORKSPACE_REF: &str = "refs/heads/workspace/dev";
// fixture steps: pub type FixtureFn = fn(&mut Fixture) -> Result<(), String>;
```
- Commits use fixed dates (`T0`, `TICK`, `ACTION_TIME`, `dated(env, epoch)`, `commit_all(scratch, dir, msg, epoch)`) for deterministic ids.
- Scenario = subject `Case` (repo config, fixture steps, `Action`, explicit expected `Outcome`) plus control cases. `Class::Parity`, `Class::Fixed { defect }`, `Class::Regression { reason }`; `OracleSide::SameAsExpected | Recorded(Outcome) | NotImplemented { why }`.
- The Rust side of a scenario is generated `#[ignore = "<reason>"]` until its phase enables it, so a filter selecting only it fails with "no tests to run". `registry::rust_sides_not_enabled` prints what is still disabled; enabling a side is part of the phase that implements its action.

**Location:**
- `tests/harness/fixture.rs`, per-scenario constants in each scenario module, `src/git/testing.rs` for unit tests, `tests/fixtures/` for fixture crates.

## Coverage

**Requirements:** None enforced; no CI job. `scripts/check.sh coverage` needs the pinned cargo-llvm-cov and the `llvm-tools` component.

**View Coverage:**
```bash
scripts/check.sh coverage
```

## Test Types

**Unit Tests:** in-file, against scratch repos; error-message contracts asserted verbatim (`error_messages_name_their_cause` in `src/git/mod.rs`).

**Property Tests:** `proptest!` in `src/model/manifest.rs` and `src/json.rs` with `property_config()`: `PROPERTY_CASES`, `failure_persistence: None` (checkout is read-only in the container). A found failure becomes a named regression test, not a persisted seed. `property_runs_its_configured_cases` is the control that the count actually ran.

**Contract Tests:** `tests/harness/contract.rs` iterates the real command table and checks each command's exit codes (including `error.exit_code` in JSON) and its `--json` output against `docs/json/<cmd>.v1.schema.json` with `jsonschema`. A new command or JSON field needs its schema updated first.

**Doc-contract Tests:** `src/exit.rs` tests read `docs/exit-codes.md` with `include_str!` and require every `ExitClass` code and kind to be listed.

**Integration Tests:** `tests/*.rs` spawn scripts and the binary (`env!("CARGO_MANIFEST_DIR")`, `env!("CARGO_BIN_EXE_wsx")`). `tests/gate_controls.rs` holds negative controls proving the gate fails when it should.

**E2E Tests:** the scenario harness (oracle vs. Rust sides, judged against the same explicit outcome).

## Common Patterns

**Acceptance bar (`CONTRIBUTING.md` "AI change acceptance"):** a regression test that fails before the change, an assertion at a stable boundary, evidence it fails for the intended reason, `check.sh all` clean, independent review. Rejected: tests asserting only constants, reproducing the production algorithm, comparing a call with itself, or grepping source instead of asserting runtime behaviour.

**Async Testing:** Not applicable (no async runtime). Child processes are bounded by timeouts in `src/git/spawn.rs`.

**Error Testing:**
```rust
assert_eq!(
    parse(&only_line(value)),
    Err(ParseError { line: 1, text, problem }),
    "only {}", shown(value)
);
```

**JSON Testing:** parse the binary's stdout with `serde_json`, never compare against a hand-built string from `src/json.rs` itself.

**Writes:** the container mounts the checkout read-only; any test that writes uses a scratch directory under `CARGO_TARGET_TMPDIR`.

---

*Testing analysis: 2026-11-21*
