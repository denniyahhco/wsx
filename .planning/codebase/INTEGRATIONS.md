---
last_mapped_commit: 843bd07d4b4e8c4ebafeaa97689cfaaee0a0fdba
last_mapped_at: 2026-11-21
---
# External Integrations

**Analysis Date:** 2026-11-21

## APIs & External Services

**Git:**
- git CLI - all mutations and hook-context commands, spawned with `Command::new("git")` in `src/git/spawn.rs` (`Git::new`, `Git::for_repo`)
  - SDK/Client: `std::process::Command`
  - Auth: none (inherits the user's git config/credentials)
- gix 0.90.0 - in-process repository reads; open only through `Repo::discover` / `open_gix` in `src/git/repo.rs`, siblings via `main_repo()`/`worktrees()`; resolve by `ObjectId` + `Repo::peel_commit`, never revspec parsing
- No network APIs: gix network features are off

## Data Storage

**Databases:**
- None

**File Storage:**
- Local filesystem only: the git repository and worktrees, plus the `.wsx.conf` manifest (`src/model/manifest.rs`)

**Caching:**
- None

## Authentication & Identity

**Auth Provider:**
- None. Repository ownership is re-checked against the effective uid (rustix) because gix trusts `SUDO_UID`-owned repos

## Monitoring & Observability

**Error Tracking:**
- None

**Logs:**
- stderr messages and exit codes (`src/exit.rs`, `docs/exit-codes.md`); machine output via `--json` (`src/json.rs`, schemas in `docs/json/`)

## CI/CD & Deployment

**Hosting:**
- GitHub repository; no deployment (`publish = false`)

**CI Pipeline:**
- GitHub Actions `.github/workflows/ci.yml` - required contexts `Test`, `Clippy`, `Format` on `main` and `develop`; every job in container `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie`, `shell: bash`, no path filters, actions SHA-pinned
- `.github/workflows/deny.yml` - advisory cargo-deny (not required), push/PR plus weekly Monday 05:23 UTC from `main`
- `scripts/assert-image-parity.sh` - fails Test if a workflow image drifts from `.devcontainer/Dockerfile`
- Dependabot `.github/dependabot.yml` - weekly grouped `github-actions`, `devcontainers` (and image) updates targeting `develop`; no `cargo` entry
- Pre-commit: gitleaks `git --pre-commit --staged --redact` via `scripts/setup-repo.sh`

## Environment Configuration

**Required env vars:**
- None. Optional: `WSX_SKIP=1`; git's `GIT_DIR`, `GIT_INDEX_FILE`, `GIT_CEILING_DIRECTORIES`; tooling `WSX_TOOLS_DIR`, `CARGO_HOME`, `PROPTEST_CASES`

**Secrets location:**
- No secrets used; no `.env` files present

## Webhooks & Callbacks

**Incoming:**
- Git hooks invoke wsx (pre-push guard, `docs/guard.md`, `src/guard/`); honours the hook's `GIT_DIR`/`GIT_INDEX_FILE`

**Outgoing:**
- None

---

*Integration audit: 2026-11-21*
