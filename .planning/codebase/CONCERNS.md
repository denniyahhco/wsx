---
last_mapped_commit: 843bd07d4b4e8c4ebafeaa97689cfaaee0a0fdba
last_mapped_at: 2026-11-21
---
# Codebase Concerns

**Analysis Date:** 2026-11-21

Scope: whole repository. The Rust binary crate `wsx` (`src/`, `tests/`) is the product. `bin/wsx` and `tests/sandbox.sh` are the frozen Python 0.1.0 oracle, deleted at cutover; read-only reference.

Evidence: every item comes from reading or grepping the files named. Nothing was executed for this audit; line counts are `wc -l` on 2026-11-21.

## Tech Debt

**Dead-code expectations keyed to future phases:**
- Issue: 15 production items carry `#[cfg_attr(not(test), expect(dead_code, reason = "first caller in phase N"))]`. Phase 7 owns 7 of them.
- Files: `src/git/mod.rs:193`, `src/git/repo.rs:186`, `src/git/repo.rs:219`, `src/git/repo.rs:410`, `src/git/repo.rs:436`, `src/git/reads.rs:62`, `src/git/reads.rs:197` (phase 7); `src/git/repo.rs:31`, `src/git/repo.rs:169` (phase 11); `src/git/reads.rs:21,80,97,190,247` (phase 13); `src/git/trees.rs:27` ("not called by any command yet"); `src/exit.rs:47`
- Impact: `expect` fires a warning once a caller exists, so clippy `-D warnings` fails the change that adds the caller. This is intended, but a phase that wires an item must remove its attribute in the same commit.
- Fix approach: phase 7 plans include removing the seven phase-7 attributes as an explicit task; `src/git/trees.rs:27` gets a phase number or is removed when its caller is known.

**Docs describe the Python tool, not the Rust binary:**
- Issue: `README.md` documents 0.1.0 behaviour (`personal-workspace` branch, `wsx status`, sync/pull, hooks; e.g. `README.md:18`, `README.md:45`, `README.md:185`). The Rust binary implements only `check` and `pre-push` (`src/cli/commands.rs` `COMMANDS`).
- Files: `README.md`, `CONTRIBUTING.md`, `src/cli/commands.rs`
- Impact: a reader building from `Cargo.toml` gets a binary that lacks most commands the README promises.
- Fix approach: update README per command as it lands (phase 7: `wsx sync`), or add a status note pointing at `CONTRIBUTING.md`.

**Very large modules, mostly inline tests:**
- Issue: `src/model/mod.rs` 7271 lines (tests from 838); `src/git/repo.rs` 3707 (tests from 708); `src/git/config.rs` 1978 (from 351); `src/git/spawn.rs` 1711 (from 626); `src/git/refs.rs` 1390; `src/git/range.rs` 1363; `src/git/reads.rs` 1349. `src/git/testing.rs` (1712) is test support. Harness files are similar: `tests/harness/contract.rs` 2413, `outcome.rs` 2330, `guard.rs` 2272.
- Impact: whole-file reads exceed agent context budgets; review is slow. Production logic is a few hundred lines per file.
- Fix approach: move `#[cfg(test)] mod tests` blocks into sibling files (`#[cfg(test)] mod tests;`) without renaming tests, so `test(=module::name)` filters keep matching. Do it as its own refactor, not inside a feature phase.

**Workspace divergence check not ported:**
- Issue: `.workspace-divergence` header: "The divergence check hook is not ported yet." Only `scripts/workspace/cut-pr-branch.sh` reads it.
- Files: `.workspace-divergence`, `scripts/workspace/cut-pr-branch.sh`
- Impact: a workspace-only path added without an `only` line can leak into a PR cut.
- Fix approach: port the hook (it is workspace-only tooling, so under `scripts/workspace/`).

## Known Bugs

**Python 0.1.0 data-loss defects (frozen oracle):**
- Symptoms: recorded in the prior audit against `bin/wsx`: an unreadable local file deletes the source copy on push; `lww` deletes local-only files on pull with no backup; a both-sides delete leaves a poisoned base entry; the pre-push guard is skipped on a branch's first push.
- Files: `bin/wsx` (frozen; do not fix)
- Trigger: running 0.1.0 until cutover.
- Workaround: none in-tree by policy. Rust scenarios that compare with the oracle must mark these as `fixed:` divergences, not parity. Phase 7 success criterion 4 already requires one (`fixed:` against the oracle's silent skip of a checked-out integration branch).

No defects found in the Rust `src/` by this read.

## Security Considerations

**Repository ownership trust:**
- Risk: gix trusts a repo owned by `SUDO_UID` for any effective uid; git only as root.
- Files: `Cargo.toml` (`rustix` comment), `src/git/mod.rs` (`Error::ForeignOwner`)
- Current mitigation: wsx re-checks ownership with the `rustix` effective uid.
- Recommendations: keep a test that sets `SUDO_UID` on the child via `Command::env` and expects `ForeignOwner`.

**Hook environment and sibling worktrees:**
- Risk: inside a git hook, opening a repo any other way ignores `GIT_DIR`/`GIT_INDEX_FILE` or applies them to a sibling worktree. Phase 7 operates on another worktree than the caller's, which is exactly this shape.
- Files: `clippy.toml` (gix open/discover ban list), `src/git/repo.rs` (`open_gix`, the sole production `disallowed_methods` exception)
- Current mitigation: clippy bans every public gix 0.90.0 open/discover entry point; pin tests call each banned path.
- Recommendations: git children spawned for another worktree must scope `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` explicitly on the child (`src/git/spawn.rs`), never inherit them. Re-enumerate gix entry points on every bump.

**Revspec resolution order differs from git:**
- Risk: gix resolves hex prefixes / describe output before refs; a ref shaped like `rel-1-g<hex>` resolves to a different object.
- Files: `clippy.toml`, `src/git/repo.rs` (`banned_gix_revspec_parsers_read_a_describe_shaped_ref_as_another_object`), `deny.toml` (`mailmap` banned)
- Current mitigation: no production revspec parsing; refs read by exact name, peeled with `Repo::peel_commit`.
- Recommendations: `<base-remote>/<integration>` in phase 7 must be read as a full ref name (`refs/remotes/...`), not passed as a revspec.

**Replace refs and object-store environment:**
- Risk: `refs/replace/`, `GIT_REPLACE_REF_BASE`, `GIT_OBJECT_DIRECTORY`, `GIT_NAMESPACE` make gix and git see different objects.
- Files: `src/git/mod.rs` (`ReplaceRefsPresent`, `ReplaceBaseSet`, `ReplaceRefsUnreadable`, `ObjectStoreEnv`, `RefsNamespace`, `RelativeRepoEnv`, `GraftsPresent`, `ShallowRepository`)
- Current mitigation: refused with named errors.
- Recommendations: keep refusal tests; a merge path must run the same preflight.

**Supply chain:**
- Risk: `multiple-versions = "warn"` in `deny.toml`; `scripts/check.sh deps` is not in `all`.
- Files: `deny.toml`, `.github/workflows/deny.yml` (push, PR, weekly cron), `.github/dependabot.yml`
- Current mitigation: cargo-deny runs in its own workflow on push, PR and schedule. Secret scanning is a gitleaks hook registered by `scripts/setup-repo.sh`; there is no `.pre-commit-config.yaml`.
- Recommendations: none required for phase 7 (no new dependency expected).

## Performance Bottlenecks

**Fixed git child deadline and busy poll:**
- Problem: every git child gets `CHILD_DEADLINE = 10s` (`src/git/spawn.rs:36`); exit is polled every 50 µs (`EXIT_POLL`, `src/git/spawn.rs:41`, sleep at `:213`).
- Files: `src/git/spawn.rs`
- Cause: one constant for all calls. `git merge` on a large tree or a cold cache can exceed 10 s and surface as `GitTimedOut`, killing the child mid-merge. The 50 µs poll keeps a core busy while waiting.
- Improvement path: for phase 7, decide the merge's deadline explicitly and what a timeout leaves behind (a killed `git merge` can leave `MERGE_HEAD` and a dirty index; abort or report). Measure before changing the default; consider poll backoff.

## Fragile Areas

**Cross-worktree merge (phase 7 target):**
- Files: `src/git/repo.rs`, `src/git/spawn.rs`, `src/model/mod.rs` (workspace/integration resolution)
- Why fragile: the success criteria require never leaving another worktree mid-merge, refusing on dirty state, and detecting an integration rewrite. Each is a state mutation in a checkout the user is not in.
- Safe modification: verify the mutation happened before reverting it (`git merge --abort` only when `MERGE_HEAD` exists); test each refusal with a control that must merge; one scenario per test.
- Test coverage: none yet.

**gix exact pin:**
- Files: `Cargo.toml` (`gix = "=0.90.0"`, features `sha1`, `sha256`, `revision`), `clippy.toml`, `deny.toml`
- Why fragile: monthly breaking releases; ban lists name 0.90.0 paths verbatim; `blob-diff`, `interrupt`, `mailmap` are off for behavioural reasons documented in `Cargo.toml`.
- Safe modification: one commit per bump; `scripts/check.sh all` and `scripts/check.sh deps`; re-enumerate ban lists; confirm `gix::diff::tree` still matches `git diff-tree --no-renames`.
- Test coverage: ban-list pin tests in `src/git/repo.rs`.

**Test harness and gate controls:**
- Files: `tests/harness/` (`contract.rs`, `outcome.rs`, `guard.rs`, `scenario.rs`, `cut.rs`, `guard_env.rs`, `hermeticity.rs`), `tests/gate_controls.rs`, `tests/if02_scan.rs`, `tests/image_parity.rs`
- Why fragile: tests stub `cargo`, `cargo-nextest`, `docker` on `PATH` and depend on script paths and output text of `scripts/check.sh` and `scripts/check-in-container.sh`; `tests/if02_scan.rs` tokenises `src/`, so new source shapes can trip it; `tests/harness/contract.rs` validates every command's `--json` against `docs/json` schemas and the `COMMANDS` table, so a new command needs a schema file and docs entry.
- Safe modification: change a gate script with its control test; scope env with `Command::env` (`std::env::set_var` is banned in `clippy.toml`); write to scratch dirs (container mounts the checkout read-only).
- Test coverage: the controls are the coverage.

**Toolchain and image pins:**
- Files: `rust-toolchain.toml`, `.devcontainer/Dockerfile`, `.devcontainer/devcontainer.json`, `tests/image_parity.rs`
- Why fragile: compiler and image must move together.
- Safe modification: bump, then `scripts/check-in-container.sh` and `scripts/assert-image-parity.sh`.

## Scaling Limits

**Single-threaded subprocess model:**
- Current capacity: one git child at a time per call path, 10 s each.
- Limit: not measured.
- Scaling path: measure first; not a concern for current workloads.

## Dependencies at Risk

**gix 0.90.0:**
- Risk: rapid breaking releases; divergences from git (revspec order, ownership) are managed by local policy.
- Impact: bans can go stale on upgrade.
- Migration plan: stay pinned; audit per bump.

## Missing Critical Features

**Most user-facing commands:**
- Problem: `src/cli/commands.rs` lists only `check` and `pre-push`. No `sync` (phase 7), worktree lifecycle (phase 8) or later commands.
- Blocks: cutover and deletion of `bin/wsx`; users stay on 0.1.0 and its known defects.

## Test Coverage Gaps

**Integration-rewrite detection and cross-worktree merge:**
- What's not tested: everything phase 7 adds (WSYNC-01..04).
- Files: future `src/` sync module, `tests/harness/`
- Risk: leaving a worktree mid-merge or merging over a rewritten integration branch.
- Priority: High (phase 7).

**Coverage not gated:**
- What's not tested: no threshold; `scripts/check.sh coverage` has no CI job (`.github/workflows/ci.yml` runs test, clippy, fmt only).
- Files: `scripts/check.sh`, `.github/workflows/ci.yml`
- Risk: untested branches in `src/git/` and `src/model/` go unnoticed.
- Priority: Low.

---

*Concerns audit: 2026-11-21*
