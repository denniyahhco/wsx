---
last_mapped_commit: 843bd07d4b4e8c4ebafeaa97689cfaaee0a0fdba
last_mapped_at: 2026-11-21
---
# Codebase Structure

**Analysis Date:** 2026-11-21

## Directory Layout

```
wsx/
├── src/
│   ├── main.rs            # entry: mod list, cli::run
│   ├── cli/               # argv grammar, command table, dispatch, sinks
│   ├── check/             # wsx check (divergence, hooks, staleness, report)
│   ├── guard/             # wsx pre-push (guard, report)
│   ├── model/             # repository model + .wsx.conf manifest
│   ├── git/               # git adapter (gix reads + git binary)
│   ├── exit.rs            # exit classes
│   └── json.rs            # JSON value renderer
├── tests/
│   ├── harness/           # scenario harness target (main.rs)
│   ├── oracle/            # vendored devflow shell scripts (deleted at cutover)
│   ├── fixtures/env-ban/  # mini crate proving the clippy env ban bites
│   ├── *.rs               # standalone integration test targets
│   └── sandbox.sh         # frozen Python-era sandbox (reference only)
├── docs/                  # exit-codes.md, guard.md, json/*.schema.json
├── integrations/          # claude, copilot, husky hook snippets
├── shell/fish/            # completions + git wrapper function
├── examples/wsx.conf      # sample manifest
├── scripts/               # check.sh, check-in-container.sh, install-tools.sh, setup-repo.sh, assert-image-parity.sh
│   └── workspace/         # workspace-branch only, stripped from PRs
├── bin/wsx                # frozen Python 0.1.0 (reference only)
├── install.sh
├── .devcontainer/  .github/  .config/nextest.toml
├── Cargo.toml  Cargo.lock  rust-toolchain.toml  clippy.toml  deny.toml
├── .gitconfig             # tracked repo policy, copied by scripts/setup-repo.sh
└── .workspace-divergence  # workspace-branch-only paths for PR cut
```

## Directory Purposes

**`src/cli/`:** `mod.rs` (`run`, `parse`, `Sinks`, `run_check`, `run_pre_push`), `commands.rs` (`COMMANDS`, data only).
**`src/check/`:** `mod.rs` (`run`, `evaluate`, `Report`, `ProblemKind`), `hooks.rs`, `staleness.rs`, `report.rs`.
**`src/guard/`:** `mod.rs` (`run`, `Outcome`, exemptions, refusals), `report.rs`.
**`src/model/`:** `mod.rs` (`resolve`, `Model`, `Error`; ~7.3k lines, mostly tests), `manifest.rs`.
**`src/git/`:** `mod.rs` (`ObjectId`, `Error`), `repo.rs` (discovery; ~3.7k lines), `spawn.rs` (`Git`), `reads.rs`, `objects.rs`, `refs.rs`, `config.rs`, `trees.rs`, `range.rs`, `push.rs`, `staleness.rs`, `quote.rs`, `testing.rs` (cfg(test)).
**`tests/harness/`:** infrastructure (`scenario.rs`, `fixture.rs`, `env.rs`, `guard_env.rs`, `oracle.rs`, `rust.rs`, `outcome.rs`, `action.rs`, `registry.rs`, `coverage.rs`, `hermeticity.rs`, `provenance.rs`, `contract.rs`, `if02_runtime.rs`) and scenario modules (`sync.rs`, `worktree.rs`, `check.rs`, `cut.rs`, `guard.rs`, `signing.rs`).
**`tests/oracle/`:** byte-identical devflow scripts + `oracle.patch`; blob-pinned by `provenance.rs`. Never edit.
**Top-level test targets:** `tests/cli.rs`, `tests/gate.rs`, `tests/gate_controls.rs`, `tests/if02_scan.rs`, `tests/image_parity.rs`, `tests/repo_policy.rs`, `tests/setup_repo.rs`.

## Key File Locations

**Entry Points:** `src/main.rs`, `src/cli/mod.rs`; `tests/harness/main.rs`
**Configuration:** `Cargo.toml`, `rust-toolchain.toml`, `clippy.toml`, `deny.toml`, `.config/nextest.toml`, `.devcontainer/Dockerfile`, `.gitconfig`
**Core Logic:** `src/check/mod.rs`, `src/guard/mod.rs`, `src/model/mod.rs`, `src/git/repo.rs`, `src/git/spawn.rs`
**Contracts:** `docs/exit-codes.md`, `docs/json/*.v1.schema.json`, `src/cli/commands.rs`
**Testing:** inline `#[cfg(test)] mod tests` per `src/` file; `tests/`

## Naming Conventions

**Files:** snake_case, one concern per file (`trees.rs`, `range.rs`); each command module has `report.rs`.
**Directories:** module dirs with `mod.rs`.
**Tests:** behaviour sentences in snake_case; harness tests `<module>::<scenario>::<side>`.
**Commits (workspace branch):** `type(NN-MM): ...`.

## Where to Add New Code

**New command:**
- Table entry: `CommandId` variant + `CommandSpec` in `src/cli/commands.rs`
- Dispatch: `run_<name>` in `src/cli/mod.rs`
- Logic: new `src/<name>/mod.rs` (`run` calling `model::resolve`, pure judgement) + `src/<name>/report.rs` (`human`, `json`); `mod <name>;` in `src/main.rs`
- Contract: `docs/json/<name>.v1.schema.json`, rows in `docs/exit-codes.md`, new error classes in `src/exit.rs`
- Tests: `tests/cli.rs`; scenarios in `tests/harness/<module>.rs`
**New git read:** `impl Repo` in the matching `src/git/*.rs` (new file + `mod` line in `src/git/mod.rs` for a new concern); return wsx types.
**New history change:** `Git::run*` (`src/git/spawn.rs`).
**New config key:** `pub const` in `src/model/mod.rs` beside `SOURCE_BRANCH`.
**New harness module:** file under `tests/harness/` + name in `harness_modules!` (`tests/harness/main.rs`).
**Utilities:** quoting `src/git/quote.rs`; JSON `src/json.rs`; test repos `src/git/testing.rs`.
**New ignore lines:** top of `.gitignore`.

## Special Directories

**`target/`:** build output. Generated: Yes. Committed: No.
**`.tools/`:** pinned tools from `scripts/install-tools.sh`. Generated: Yes. Committed: No.
**`tests/oracle/`:** vendored, temporary until cutover. Committed: Yes.
**`bin/`, `tests/sandbox.sh`:** frozen Python 0.1.0; do not change. Committed: Yes.
**`scripts/workspace/`, `.planning/`, `graphify-out/`, `AGENTS.md`:** workspace-branch only. Committed: Yes (workspace branch).

---

*Structure analysis: 2026-11-21*
