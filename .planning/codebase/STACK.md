---
last_mapped_commit: 843bd07d4b4e8c4ebafeaa97689cfaaee0a0fdba
last_mapped_at: 2026-11-21
---
# Technology Stack

**Analysis Date:** 2026-11-21

## Languages

**Primary:**
- Rust, edition 2024, rustc 1.99.1 - the product: binary crate `wsx` at the repo root (`Cargo.toml`, `src/main.rs`); no library crate

**Secondary:**
- Bash - gate and tooling scripts in `scripts/` (`check.sh`, `install-tools.sh`, `check-in-container.sh`, `assert-image-parity.sh`, `setup-repo.sh`); run under bash with `set -euo pipefail`
- JSON Schema - `--json` output contracts in `docs/json/` (`check.v1.schema.json`, `pre-push.v1.schema.json`)
- Python - `bin/wsx` and `tests/sandbox.sh` are the frozen 0.1.0 reference, deleted at cutover; never extend them

## Runtime

**Environment:**
- Native Linux binary; no async runtime, no daemon. Shells out to the `git` CLI for writes (`src/git/spawn.rs`) and reads repositories in-process through gix (`src/git/repo.rs`)

**Package Manager:**
- Cargo (from the pinned toolchain in `rust-toolchain.toml`)
- Lockfile: present (`Cargo.lock`, ~192 packages)

## Frameworks

**Core:**
- No application framework; CLI parsing is hand-written in `src/cli/` (no clap)

**Testing:**
- cargo-nextest 0.9.148 - test runner behind `scripts/check.sh test` (always `--no-tests=fail`)
- proptest 1.12.0 (dev, `default-features = false`, `std`) - property tests, e.g. manifest round-trip in `src/model/manifest.rs`, JSON emitter in `src/json.rs`; `PROPTEST_CASES` env honoured
- cargo-llvm-cov 0.9.1 - `scripts/check.sh coverage` only, with `CARGO_LLVM_COV_SETUP=no`

**Build/Dev:**
- rustfmt, clippy, llvm-tools, rust-analyzer - components in `rust-toolchain.toml` (profile minimal)
- cargo-deny 0.20.2 - `scripts/check.sh deps`, policy in `deny.toml`
- gitleaks 8.30.1 - pre-commit secret scan, registered by `scripts/setup-repo.sh`
- All tool versions and sha256s are pinned only in `scripts/install-tools.sh` (x86_64 Linux tarballs, checksum verified before extraction)

## Key Dependencies

**Critical:**
- gix =0.90.0 (`default-features = false`, features `sha1`, `sha256`, `revision`) - pure-Rust repository reads: discovery, merge-base, walks, tree diff (`gix::diff::tree` with a recorder). Pinned exactly; each upgrade is its own commit with the full harness. `blob-diff`, `interrupt`, `mailmap`, network and `worktree-mutation` stay off (`mailmap` is banned in `deny.toml`)
- rustix 1.1.5 (`std`, `process`) - effective uid for wsx's own repository-ownership check

**Dev-only (never shipped):**
- tempfile 3.27.0 - scratch git trees via `TempDir::new_in` under `CARGO_TARGET_TMPDIR`
- serde_json 1.0.154 - independent parser for `--json` output in tests
- jsonschema 0.61.2 (`default-features = false`) - validates `--json` output against `docs/json/` (`tests/harness/contract.rs`)
- proc-macro2 1.0.107 (`default-features = false`) - tokenises `src/` for the IF-02 scan (`tests/if02_scan.rs`)

**Rule:** a new dependency needs a justification comment in `Cargo.toml` (purpose, features, license, legitimacy audit) and a clean `scripts/check.sh deps`.

## Configuration

**Environment:**
- No config files or secrets for the binary. Runtime env read: `WSX_SKIP=1` (bypass, `src/cli/mod.rs`), git's own `GIT_DIR`, `GIT_INDEX_FILE`, `GIT_CEILING_DIRECTORIES`, `GIT_GRAFT_FILE` (`src/git/repo.rs`); the full environment is passed to child git (`src/git/spawn.rs`)
- Per-repo manifest `.wsx.conf` (`src/model/manifest.rs`)
- `std::env::set_var`/`remove_var` banned (`clippy.toml`); scope env to children with `Command::env`

**Build:**
- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (rustc 1.99.1)
- `clippy.toml` - disallowed methods: env mutation, every gix open/discover entry point except `open_gix` in `src/git/repo.rs`, every gix revspec parser
- `deny.toml` - advisories (unmaintained all, yanked deny), licenses allow-list `Apache-2.0, MIT, MIT-0, Unicode-3.0, Zlib` with `include-dev = true`, crates.io only, no git sources
- `.gitconfig` - tracked repo policy, copied by allowlist (`POLICY_KEYS` in `scripts/setup-repo.sh`), never `include.path`

## Platform Requirements

**Development:**
- x86_64 Linux, rustup, git CLI; run `scripts/install-tools.sh install ...` and `scripts/setup-repo.sh` once per clone
- Gate: `scripts/check.sh all` (fmt, clippy, test); pinned-container gate `scripts/check-in-container.sh` (image `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie`, `.devcontainer/Dockerfile`; checkout mounted read-only, `target/` on a volume)

**Production:**
- Single static-ish Linux binary invoked by users and git hooks (`docs/guard.md`); `publish = false`, no crates.io release

---

*Stack analysis: 2026-11-21*
