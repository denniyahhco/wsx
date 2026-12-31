# Roadmap: wsx

## Overview

Milestone 1 replaces devflow's workspace-branch shell scripts with a Rust `wsx` that is never less
safe than them and is better wherever REQUIREMENTS.md lists an improvement. The roadmap is built as
horizontal layers (owner decision). It starts with the development foundation and the oracle
harness. Next come the git adapter and the repo model. Then it adds one command layer at a time:
divergence check, pre-push guard, sync, worktrees, the PR cut, commit guard and hook installation,
initialization, and status. A release gate and the cutover close the milestone. Phases run strictly in
numeric order. Each command layer with an oracle counterpart (Phases 5-10) enables the Rust side of
its harness scenarios and passes them before the next layer starts. The oracle is a floor on safety
outcomes only. **Depends on** names the technical dependency; the numeric order is the execution
order.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Development foundation** - Pinned toolchain, one gate script, container parity, CI with required checks, and supply-chain scanners proven to bite (completed 2026-10-25)
- [x] **Phase 2: Oracle harness** - Hermetic scenario suite over the vendored shell oracle and the Rust binary, with recorded expectations and the hard-case matrix (initial execution completed 2026-10-26, both verification gaps closed) (completed 2026-12-14)
- [x] **Phase 3: Git adapter** - Correct repo resolution from any worktree or hook; git binary for writes, gix for reads; reftable and foreign-owner refusal (completed 2026-10-27)
- [x] **Phase 03.1: Resolve ref names as git does** (INSERTED) - `Repo`'s reads take commit ids; gix's revspec parser is banned from the git layer (completed 2026-11-04)
- [x] **Phase 4: Repo model** - `.wsx.conf` grammar and one resolved model of branches, remotes and personal paths (completed 2026-11-18)
- [x] **Phase 5: Divergence check and command contract** - `wsx check`, plus the versioned JSON and exit-code contract every later command joins (completed 2026-11-18)
- [x] **Phase 6: Pre-push guard** - Fail-closed push guard over the real pushed refs, every commit in the range and the tip tree (completed 2026-11-20)
- [x] **Phase 7: Workspace sync** - `wsx sync` by real merge from any worktree, with integration-rewrite detection (completed 2026-12-07)
- [x] **Phase 07.1: Sync fixes** (completed 2026-12-07)
- [x] **Phase 8: Worktree lifecycle** - `wsx new`, `update`, `land` and `rm`, with origin records under `refs/wsx/` (completed 2026-12-09)
- [x] **Phase 9: PR cut replay** - Atomic `wsx cut` replay in a temporary worktree with personal paths stripped (completed 2026-12-12)
- [x] **Phase 10: PR cut refusal gates** - Leak audit, commit-level fidelity, PR-branch protection and the divergence pre-check (completed 2026-12-14)
- [x] **Phase 10.1: Git compatibility by command** - Verify and enforce Git 2.55 as the common runtime floor (completed 2026-12-15)
- [x] **Phase 11: Commit guard and hook installation** - `wsx install-hooks` beside existing hooks; personal-path and protected-branch commit refusal (completed 2026-12-16)
- [x] **Phase 12: Workspace initialization** - Preview, classify and initialize a workspace with `wsx init` (gap plans cover CR-06 through CR-08) (completed 2026-12-23)
- [x] **Phase 13: Status and doctor** - Whole-repo state and repo-level health, readable by people and orchestrators (completed 2026-12-25)
- [x] **Phase 14: Release gate** - Trial DevFlow’s Git workflow first, then verify lints, mutants and Rust scenarios before cutover (completed 2026-12-30)
- [ ] **Phase 15: Cutover and retirement** - wsx repo, then devflow's repo tooling, on the Rust binary; oracle and Python 0.1.0 deleted

## Phase Details

### Phase 1: Development foundation

**Goal**: The Rust workspace builds, tests and gates the same way on the host, in the pinned container and in CI, and every supply-chain scanner is proven to bite
**Depends on**: Nothing (first phase)
**Requirements**: DEV-01, DEV-02, DEV-03, DEV-04, DEV-05, DEV-06, SUP-01, SUP-02, SUP-03, SUP-04, SUP-05, HARN-04, REL-04
**Success Criteria** (what must be TRUE):
  1. `scripts/check.sh all` passes on the host with the pinned toolchain (rustc 1.99.1 with clippy and rustfmt), and through `scripts/check-in-container.sh` in the pinned devcontainer image when run from a linked worktree. With a required tool removed from `PATH`, the matching subcommand exits non-zero naming the tool instead of skipping
  2. The test and lint gates bite: a nextest filter that matches no test fails `scripts/check.sh test` (`--no-tests=fail`), and a planted `std::env::set_var` call fails `scripts/check.sh clippy`
  3. CI on a PR to `develop` runs test, clippy and fmt in the same image tag as the devcontainer, and a deliberately mismatched tag fails the image-tag parity check. After that first run, the `develop-merge-or-squash` and `main-squash-only` rulesets list test, clippy and fmt as required, up-to-date checks
  4. Each scanner bites before it counts as enabled. A planted fake secret is refused by the repo's own config-based gitleaks pre-commit hook (registered by a tracked setup script, alongside global hooks). A known-vulnerable or disallowed crate in a scratch copy fails `cargo deny check`. Both controls are removed afterwards. `cargo deny` runs as an advisory job on push, PR and a weekly schedule; `Cargo.lock` is committed; CI actions are pinned to SHAs; scanner versions are pinned in one install script; `.github/dependabot.yml` updates Actions and the devcontainer image weekly, grouped, against `develop`
  5. A contributor reading the root `CLAUDE.md` and `CONTRIBUTING.md` gets the Rust workflow, devflow's repo traps and the AI change acceptance bar with its four rejected test shapes. After `scripts/setup-repo.sh` copies the tracked `.gitconfig` into local config, commits and tags are SSH-signed and the git-flow branch names are set, and the tracked `.gitconfig` contains nothing personal

**Plans**: 7/7 plans complete
**Wave 1**
- [x] 01-01-PLAN.md — Tracer: `wsx --version` crate gated end to end by `scripts/check.sh`; rustc 1.99.1 pin; set_var ban

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 01-02-PLAN.md — Pinned tool installs, `deny.toml`, `deps` target; cargo-deny control
- [x] 01-05-PLAN.md — Public-safe `.gitconfig`, `scripts/setup-repo.sh` gitleaks hook; secret and signing controls

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 01-03-PLAN.md — Pinned devcontainer Dockerfile and worktree-aware `check-in-container.sh`

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 01-04-PLAN.md — CI (Test, Clippy, Format) in the pinned image, image-parity check, advisory deny, Dependabot

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 01-06-PLAN.md — CLAUDE.md and CONTRIBUTING.md rewritten for Rust

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 01-07-PLAN.md — Full gate suite, PR-cut rehearsal, owner checkpoint (push, PR, rulesets)

### Phase 2: Oracle harness

**Goal**: Any wsx behaviour can be pinned as a hermetic scenario that runs against the vendored shell oracle or the Rust binary, with explicit expected outcomes that outlive the oracle
**Depends on**: Phase 1
**Requirements**: HARN-01, HARN-02, HARN-03, HARN-05, HARN-06
**Success Criteria** (what must be TRUE):
  1. `tests/oracle/` holds devflow's `sync-workspace.sh`, `phase-worktree.sh`, `cut-pr-branch.sh`, `check-workspace-divergence.sh` and the `pre-push` personal-path policy from a recorded devflow commit. They are MIT-attributed and adapted by one documented patch, and each script's self-test scenario runs it against a fixture and passes. One scenario definition runs against the oracle, the Rust binary or both, selected per scenario, from `cargo nextest`
  2. Scenarios are hermetic. With a global hook and global git config planted where the host's would be, a scenario's commits and outcomes are unchanged and the hook never fires, while a control scenario wired to the planted config sees it fire. Signing is pinned locally, and `cargo llvm-cov` reports coverage for code that only the spawned binary executes
  3. Every scenario states its expected outcome explicitly: exit code, ref names, commits as full message + author + author date + committer name/email + tree, signature presence, and files on disk. The oracle's outcome is recorded in the scenario itself. Changing any one expected field makes the scenario fail, and the runner rejects a scenario whose only expectation is "same as the oracle"
  4. The runner enforces the difference classes and the guard controls. A `fixed:` scenario fails the suite if it passes on the oracle, or, once its Rust side is enabled, if it fails on Rust. A `regression:` scenario must be a refusal. A guard scenario lacking either a known-positive control or a clean control is rejected
  5. Each HARN-06 case is a scenario with a control, run against the oracle with its outcome recorded wherever the oracle implements that behaviour; a case it lacks is marked Rust-only. The cases are: merge commits (including a conflict resolved by adding a personal file), squash-merged PRs, fork remotes (base `upstream`, push `origin`, no `origin/<integration>`), scoped and unscoped commits in one cut, a repo with no GSD, devflow or agent files, non-ASCII, newline and non-UTF-8 path names, and an existing PR branch with extra commits. The runner reports by name every scenario whose Rust side is not yet enabled

**Plans**: 17/17 plans complete
**Wave 1**
- [x] 02-01-PLAN.md — Inputs: devflow oracle vendored at ee6ec792, `oracle.patch`, `tempfile` dev-dependency, `include-dev` license check

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 02-02-PLAN.md — Tracer: one sync scenario through the patched oracle in a hermetic fixture, explicit expected outcome; symrefs recorded by target

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 02-03-PLAN.md — Fixture layouts (devflow, no-GSD, fork) and the harness module tree

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 02-04-PLAN.md — Oracle provenance: vendored blobs and patch checked against devflow, with controls
- [x] 02-05-PLAN.md — Runner rules: `validate`, `judge`, difference classes, guard controls, disabled-Rust-side report
- [x] 02-06-PLAN.md — Coverage: `llvm-tools` component, cargo-llvm-cov 0.9.1 pin, spawned-binary coverage proof

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 02-07-PLAN.md — Oracle adapters and self-tests for phase-worktree, divergence check, cut and pre-push

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 02-08-PLAN.md — Per-field comparator mutation test; per-run SSH signing declared in repo config
- [x] 02-09-PLAN.md — Hermeticity proof: planted host config and hook never reach scenarios; control fires

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 02-10-PLAN.md — Guard cases: quoted names, pre-push bypasses, fork and no-GSD
- [x] 02-11-PLAN.md — Cut cases: reproduced defects and merge cases
- [x] 02-12-PLAN.md — Sync and worktree cases: squash-merged PRs, fork layout, no-GSD refusal
- [x] 02-13-PLAN.md — Divergence-check cases, including no-GSD refusal and quoted names

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 02-14-PLAN.md — Cut cases: fork layout, re-cut after squash merge, no-GSD

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 02-15-PLAN.md — HARN-06 completeness check and phase gate (`all`, `deps`, container)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 02-16-PLAN.md — Require a newly created forced-cut backup and preserve existing refs
- [x] 02-17-PLAN.md — Enforce unchanged refs for regressions with Rust-specific expectations

### Phase 3: Git adapter

**Goal**: wsx opens the right repository from any worktree or hook, reads it with gix, and makes every history change through the `git` binary so the user's hooks, signing, merge drivers and credentials apply
**Depends on**: Phase 2
**Requirements**: GIT-01, GIT-02, GIT-03, GIT-04
**Success Criteria** (what must be TRUE):
  1. A commit and a merge made through wsx's git layer run the user's own commit hooks and are signed per the user's config, in a scenario with both configured. Read-only queries (merge-base, ahead/behind, tree diff, range walk) answer from gix with the same results `git` gives on the same fixtures
  2. Started inside a hook that exports `GIT_DIR` and `GIT_INDEX_FILE` from a linked worktree, wsx resolves that worktree and the common dir correctly. A git child aimed at a sibling worktree runs with the variables `git rev-parse --local-env-vars` lists removed and a null stdin. A control run with the removal disabled shows the scenario detects the leak
  3. A reftable repository is refused with a message naming reftable (a `regression:` scenario), while the same history in a files-backend repository opens (control)
  4. A repository owned by another user is refused, matching git's own refusal on that repository

**Plans**: 10/10 plans complete
**Wave 1**
- [x] 03-01-PLAN.md — Tracer: gix 0.90.0 pin and licenses, `src/git/` skeleton, merge-base from a subdirectory equals git's; full error enum
- [x] 03-02-PLAN.md — Harness `regression:` scenario for reftable with the oracle side recorded; phase 5 obligation in STATE.md

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 03-03-PLAN.md — ahead/behind, range walk and tree diff equal git's, each with a control
- [x] 03-04-PLAN.md — clippy ban on every other gix open/discover entry point, pinned per call; SHA-256 repository opens
- [x] 03-05-PLAN.md — git ≥ 2.54 gate; `--local-env-vars` removed for children aimed at another worktree

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 03-06-PLAN.md — Reftable refused before any ref is read; gix's unsupported-backend error mapped to the same refusal
- [x] 03-07-PLAN.md — Re-exec test support; null stdin with a control; commit and merge through the helper run hooks and are signed

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 03-08-PLAN.md — Real hooks: worktree resolution inside a hook, siblings, sibling scrub with a leak control, own index kept

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 03-09-PLAN.md — Foreign-owner refusal against a really foreign uid, matching git; `safe.directory` control

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 03-10-PLAN.md — `GIT_CEILING_DIRECTORIES` parity with git; phase gate (`check.sh all`, `deps`, container)

### Phase 03.1: Resolve ref names as git does (INSERTED)

**Goal:** No wsx read resolves a name differently from git: `Repo`'s reads take commit ids, and gix's revspec parser is banned from the git layer
**Requirements**: GIT-01
**Depends on:** Phase 3
**Success Criteria** (what must be TRUE):
  1. `merge_base`, `ahead_behind`, `range_walk` and `tree_diff` take commit ids and answer as git does on the Phase 3 fixtures; `resolve` and `resolve_commit` are gone
  2. A planted `rev_parse` or `rev_parse_single` call fails `scripts/check.sh clippy`, and the ban list is pinned so a stale path is caught
  3. `peel_commit` peels an id, including an annotated tag, to the commit git names, with 04-01's signature
**Plans:** 4/4 plans complete
**Wave 1**
- [x] 03.1-01-PLAN.md — Tracer: `merge_base` on ids through `peel_commit`, RED on a describe-shaped ref; `peel_commit` pinned against git per object kind; refs suite under the runner-`GIT_DIR` check

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 03.1-02-PLAN.md — `peel_commit` refuses an id of the other hash kind (RED: gix-odb panic) and a name, abbreviation or empty id

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 03.1-03-PLAN.md — `range_walk`, `ahead_behind` and `tree_diff` on ids, each RED first on the describe-shaped ref

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 03.1-04-PLAN.md — `resolve`, `resolve_commit` and the reftable backstop removed; four revspec entry points banned and pinned with both scratch controls; Phase 4 and 8 obligations in STATE.md

### Phase 4: Repo model

**Goal**: Every command resolves one repo model: the integration branch, the workspace branch, the base and push remotes, and a single personal-path list read from the workspace branch tip's `.wsx.conf`
**Depends on**: Phase 3
**Requirements**: CONF-01, CONF-02, CONF-03, CONF-04, CONF-05, CONF-07
**Success Criteria** (what must be TRUE):
  1. A proptest shows that any git path (newline, quote, backslash, spaces, non-ASCII, non-UTF-8) written C-quoted to `.wsx.conf` parses back to the same bytes. A declared `.planning` matches `.planning/x` and not `.planningX`, and an unknown line kind is an error naming the line
  2. With `origin/HEAD` at `main` and a `develop` branch present, the integration branch resolves to `develop` (then `next`, then the remote default), and `wsx.baseRef` overrides the chain. With fork remotes, the base remote resolves to `upstream` and the push remote to `origin`; both default to `origin`
  3. `wsx.sourceBranch` names the workspace branch. Without it, the only local `workspace/*` or `personal/*` branch is used, and zero or several candidates (`personal/workspace` with `personal/workspace-backup`) is an error that lists them
  4. The personal-path list comes from `<workspace tip>:.wsx.conf` in the object database. An uncommitted edit to the working-tree file changes nothing, and a clean PR-branch checkout without the file resolves the same list. The only built-ins are `.wsx.conf` and the worktree directory: an undeclared `.planning` or `CLAUDE.md` is not personal, and once declared it is
  5. A repo with `wsx.sourceBranch` set but a missing or invalid manifest object fails closed with the reason; a repo without `wsx.sourceBranch` is reported as not configured

**Plans**: 18/18 plans complete
**Wave 1**
- [x] 04-01-PLAN.md — Tracer: `model::resolve` on a real repo through config, remote check, exact ref read, tip's `.wsx.conf`, parser and path list; full `model::Error`; the model suite under the runner-`GIT_DIR` check
- [x] 04-02-PLAN.md — Harness fixture writes bare `wsx.baseRef`, `wsx.baseRemote` and `wsx.pushRemote` (D-02, D-08), whole harness suite run

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 04-05-PLAN.md — `wsx.*` read from this repo's own config file only (D-01); repeated or empty key refused per key (D-18); a refs namespace (config or `GIT_NAMESPACE`) refused at discovery

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 04-03-PLAN.md — C-quoting equal to git on every byte; `encode_path`; proptest round trip; `proptest` dev-dependency
- [x] 04-06-PLAN.md — Base and push remotes separately (D-02 to D-05); a remote exists only as `git remote add` says

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 04-04-PLAN.md — Full `.wsx.conf` grammar (D-11 to D-14, D-19), cross-kind overlap, 64 KiB manifest limit, matcher against git's literal pathspec
- [x] 04-07-PLAN.md — Integration chain and `wsx.baseRef` (D-06 to D-10), `is_branch_name` agreeing with git

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 04-08-PLAN.md — Workspace-branch fallback, recorded-set input, configured state, `RepoModel::require` (D-15 to D-17, D-21)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 04-09-PLAN.md — Only a regular file at the tip is a manifest; a tree out of git's order is refused; built-ins and `wsx.worktreeDir` (D-20); same list from any checkout

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 04-11-PLAN.md — A replacement gix and git follow differently is refused, repo-wide, before any manifest read; one replacement reads the bytes git prints

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 04-10-PLAN.md — Mutation pass over the parser and resolver; phase gate (`all`, `deps`, container); obligations on phases 5, 6, 8 and 12 in STATE.md

**Wave 9** *(gap closure, blocked on Wave 8 completion)*
- [x] 04-12-PLAN.md — Gap CR-01 (D-22 as amended 2026-11-16): any replace ref, loose or packed, or a replace base other than `refs/replace/`, stops the model before any object read; fresh mutation pass checked by mutant identity, coverage and phase gate on the new tip

**Wave 10** *(gap closure, git-binary pivot D-23 to D-36, blocked on Wave 9 completion)*
- [x] 04-13-PLAN.md — Gap CR-01 (D-32): a linked worktree's own `refs/replace` stops the model before any object read; `ReplaceBaseSet` remedy per setting (IN-02); `resolve` doc (IN-01)

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 04-14-PLAN.md — Config through one `git config -z --show-scope --show-origin` child (D-01, D-36); `resolve(repo, git, recorded)`; `local_config_values` and `remote_configured` deleted, their tests ported

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 04-15-PLAN.md — Refs through one `git for-each-ref` listing (D-29, D-30, D-34, D-35), exact-name filter, review shapes as regression tests; `find_ref`, `ref_commit`, `refs_directly_under` deleted

**Wave 13** *(blocked on Wave 12 completion)*
- [x] 04-16-PLAN.md — Tips and `.wsx.conf` through one `git --no-lazy-fetch cat-file --batch` fed by `Git::run_with_input` (D-33); `root_entry` and `TreeNotSorted` deleted; child count pinned at 4 (D-26, D-31)

**Wave 14** *(blocked on Wave 13 completion; operator decision)*
- [x] 04-17-PLAN.md — `GIT_CONFIG` makes `git config` read only that file: drop, refuse or accept (checkpoint), then implement the answer

**Wave 15** *(blocked on Wave 14 completion)*
- [x] 04-18-PLAN.md — D-25 inventory check, STATE obligations (read order, exit codes, gix grafts and shallow), latency on the R3 repos (D-26), fresh mutation pass and phase gate

### Phase 5: Divergence check and command contract

**Goal**: `wsx check` reports, offline, every way the workspace branch differs from the integration branch that the manifest doesn't declare, and it sets the versioned JSON and exit-code contract every later command must join
**Depends on**: Phase 4
**Requirements**: DIV-01, DIV-02, DIV-03, DIV-04, IF-01, IF-02
**Success Criteria** (what must be TRUE):
  1. An added path outside every built-in and `only` entry, or a modified or deleted shared file not declared `modified`, fails `wsx check` naming the path, and a fully declared workspace branch passes (control). Each case records the oracle's outcome, and Rust never passes an undeclared difference the oracle catches. With the remote unreachable, the check runs against the local ref and reports how long ago that ref was last fetched
  2. Stale declarations fail, each named: an `only` path the integration branch now carries, a `modified` path that no longer differs, and a declaration already covered by a built-in
  3. With `core.hooksPath` at a tracked directory, a hook committed as `100644` fails even when it is executable on disk, and a `120000` symlink to a tracked executable passes. A non-hook `scripts/*.sh` committed `100644` does not fail (a recorded difference from the oracle)
  4. `wsx check --json` matches a versioned, documented schema, and its exit codes are documented. A contract test enumerates the command tree and fails for any command without a pinned schema or whose output drifts from it (control: a field change without a version bump fails), so every later command must join the contract
  5. A source-scan test fails on any read of `ROADMAP.md`/`STATE.md` contents, `.planning/config.json`, `devflow.toml` or `.claude`/`.codex` settings (control: a planted read trips it), and every command runs in a repo that has none of those files

**Plans**: 11/11 plans complete
- [x] 05-11-PLAN.md
**Wave 1**
- [x] 05-01-PLAN.md — Tracer: `wsx check` end to end for added paths (command table, read order, five scenarios); every error's D-06 class and kind; `docs/exit-codes.md`; reftable and replace refs exit 5

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 05-02-PLAN.md — `--json`: one versioned object for every outcome, D-09 hex bytes, failure object, D-04 inferred branch; `serde_json` dev-only
- [x] 05-03-PLAN.md — Git reads: NUL-framed tree lookups, tree listing, blobs, effective `core.hooksPath`, reflog and `FETCH_HEAD` times

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 05-04-PLAN.md — Undeclared modified and deleted, stale `only`/`modified`, redundant built-in, D-05 order, feature-worktree case (D-02)
- [x] 05-05-PLAN.md — IF-02 source scan with planted-read control; every command runs in a repo without agent files (D-15)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 05-06-PLAN.md — Hook modes from the committed tree under `core.hooksPath`, symlinks resolved in the tree (DIV-03)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 05-07-PLAN.md — Staleness: both D-12 times, never a failure, unreachable-remote scenario (DIV-04)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 05-08-PLAN.md — `docs/json/check.v1.schema.json`, validation of every command's output, pinned hashes and table coverage with controls

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 05-09-PLAN.md — Item-level dead-code expectations; fresh mutation pass, coverage, deps and container gates

**Wave 8** *(gap closure, blocked on Wave 7 completion)*
- [x] 05-10-PLAN.md — Gap SC5 (WR-05): the IF-02 scan matches decoded literal values, joins adjacent literals as a path and judges `concat!` by its joined value; `.planning` path data stays clean (D-14)

### Phase 6: Pre-push guard

**Goal**: No push carries a personal path to any branch except the workspace branch, including the pushes the oracle lets through, and the guard fails closed once a repo is configured
**Depends on**: Phase 4
**Requirements**: GUARD-01, GUARD-02, GUARD-03
**Success Criteria** (what must be TRUE):
  1. Through a real `git push` with a config-based pre-push hook, the guard reads the pushed refs from stdin. It refuses each known-positive control: a new feature branch with no commits of its own whose tip carries `.planning`; a merge whose conflict resolution adds `.planning/STATE.md`; a range that adds and then removes a personal file; a rename into or out of a personal path. A clean PR branch and the workspace branch itself push (clean controls)
  2. A personal path with a quoted, non-ASCII or non-UTF-8 name, or one hidden by `diff.relative`, is refused. The oracle's quoted-name bypass and the two bypasses in `reviews/m1-ws-adversarial/SUMMARY.md` are `fixed:` scenarios that fail on the oracle and pass on Rust
  3. With fork remotes (base `upstream`, push `origin`, no `origin/<integration>`), a clean branch pushes and a branch carrying a personal path is refused. The range is bounded by the remote ref's old value and `<base-remote>/<integration>`, never by remote workspace refs
  4. In a configured repo, an unreadable range (an unfetched remote object), an injected internal error, or a missing manifest object refuses the push with the reason and the fix. An unconfigured repo exits 0. `WSX_SKIP=1` lets a push through and says so, and the docs state that `--no-verify` disables every guard at once
  5. Every pre-push scenario has a refused known-positive control and a passing clean control, and replacing the guard's decision with "always pass" or with "always refuse" makes at least one scenario fail

**Plans**: 7/7 plans complete
**Wave 1**
- [x] 06-01-PLAN.md — Tracer: `wsx pre-push` through a real `git push` with a config-based hook; stdin grammar, tip-tree check, D-09 exemption, v1 schema and contract, `WSX_SKIP=1`, eleven existing guard scenarios enabled

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 06-02-PLAN.md — Range check (b) through `rev-list` and `diff-tree --stdin`: add-then-remove, renames both ways, old-value and integration bounds, never workspace refs, `diff.relative`; deletes, tags, non-commit objects (D-10)
- [x] 06-03-PLAN.md — Refusals before the model (D-04): `wsx.sourceBranch` fallback read, a scenario per reachable discover refusal configured and not; `WSX_SKIP` through a real push; per-case action env in the harness

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 06-04-PLAN.md — Fail closed (SC4, D-11): unfetched remote object with `git fetch` fix, missing base ref names `git fetch`, injected internal error, missing manifest object

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 06-05-PLAN.md — Contract for every pre-push outcome against the v1 schema, two-ref report (D-12), IF-02 runtime, `docs/guard.md` with `WSX_SKIP=1` and `--no-verify`

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 06-06-PLAN.md — SC5 mutation proof (always pass and always refuse caught) and the pinned-container gate

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 06-07-PLAN.md — Gap closure (WR-01): `--ignore-submodules=none` in the range diff, a gitlink at `.planning` under `ignore = all` refused, SC5 and the container gate re-measured

### Phase 7: Workspace sync

**Goal**: `wsx sync` keeps the workspace branch current with the integration branch by real merges, from any worktree, without leaving a checkout stuck mid-merge
**Depends on**: Phase 4
**Requirements**: WSYNC-01, WSYNC-02, WSYNC-03, WSYNC-04
**Success Criteria** (what must be TRUE):
  1. Run from any worktree, `wsx sync` merges `<base-remote>/<integration>` into the workspace branch in the worktree that has it checked out, with a fixed message and the previous workspace tip as first parent (never a rebase). Run from the workspace checkout, the result matches the oracle's recorded merge. When already up to date it exits 0 and creates no commit
  2. It refuses, naming the fix and changing nothing, when the workspace worktree is dirty or when the workspace branch is not checked out anywhere
  3. On a conflict run from another worktree, the merge is aborted so no checkout is left mid-merge, and the conflicting files and the command to run in the workspace worktree are reported. Run in the workspace worktree, git's conflict state is left with the files named. wsx resolves nothing
  4. A local integration branch checked out nowhere is fast-forwarded to its remote. One checked out in a worktree is left alone and reported stale with that worktree's path (a `fixed:` scenario against the oracle's silent skip)
  5. After the integration branch is rewritten so its tip no longer descends from the last merged commit, `wsx sync` refuses and explains, with no merge made, while an ordinary advance (control) merges

**Plans**: 13/13 plans complete
**Wave 1**
- [x] 07-01-PLAN.md — Harness: Rust-side-only ref expectation (D-18) with negative controls, mid-merge checkout expectation
- [x] 07-02-PLAN.md — Git children: worktree list, fetch (tracking refspec, no prompts, 120 s), ancestry, update-ref, merge (exact under hostile config, 600 s)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 07-03-PLAN.md — Tracer: `wsx sync` merges in the workspace worktree from any worktree; local fast-forward, not-checked-out refusal, v1 schema and contract, IF-02

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 07-04-PLAN.md — Record `refs/wsx/synced/<branch>` (TOFU, CAS) and the rewrite refusal with its ordinary-advance control (SC5)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 07-05-PLAN.md — Refusals before the fetch: dirty worktree, operation in progress, missing holder, grafts and shallow (SC2)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 07-06-PLAN.md — Conflicts: aborted and verified from another worktree, left in place in the workspace worktree (SC3)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 07-07-PLAN.md — Untracked-overwrite refusal, hook-refused merge, merge timeout with `reset --merge`

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 07-08-PLAN.md — Stale and diverged local integration reports (SC4), fork_layout under IF-01 and a removed base remote (D-16)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 07-11-PLAN.md — Checks repeated after the fetch, the workspace tip read after it, and the record written only for a verified merge (review round 1)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 07-12-PLAN.md — One wsx sync at a time per repository (OS lock, sync_in_progress), a killed sync's lock released, and sync merging the tip its own fetch wrote

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 07-09-PLAN.md — docs/sync.md, exit-code and schema rows, phase-7 dead-code reasons

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 07-10-PLAN.md — Mutation pass over sync's decisions and the pinned-container gate

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 07-13-PLAN.md — Gap closure (WR-02): a failed `git merge --abort` in another worktree reported as `merge_not_aborted` naming it, the container gate and 07-10's mutation pass re-measured

### Phase 7.1: Sync fixes (INSERTED)

**Goal:** wsx sync's twelve known defects (GitHub issues #7–#18) are fixed: each trigger gives the documented outcome, a workspace branch equal to the integration branch is refused model-wide, D-03's printed override unblocks a rollback, and docs/sync.md matches the code.
**Requirements**: GitHub issues #7–#18 (no REQ IDs)
**Depends on:** Phase 7
**Plans:** 7/7 plans complete

Plans:
**Wave 1**
- [x] 07.1-01-PLAN.md — git am named as am (#9); a refusal keeps the stale or diverged local line (#14)
- [x] 07.1-02-PLAN.md — workspace branch equal to the integration branch refused model-wide (#16); symbolic workspace branch refused (#17)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 07.1-03-PLAN.md — untracked nested repository refused as untracked (#13); ancestry reads ignore grafts and replace refs (#15)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 07.1-04-PLAN.md — branch checked out twice is checked_out_twice (#8); checked-out diverged branch reported diverged (#12)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 07.1-05-PLAN.md — failures after the merge say the merge stands (#7); failed checks around an abort are merge_not_aborted (#10)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 07.1-06-PLAN.md — the printed rewrite override unblocks a rollback to an ancestor (#11)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 07.1-07-PLAN.md — docs/sync.md and exit-codes.md match the code; phase gate (#18)

### Phase 8: Worktree lifecycle

**Goal**: A user can run the whole new → update → land → rm loop on feature worktrees branched from the workspace branch, with no orchestrator
**Depends on**: Phase 7
**Requirements**: WTREE-01, WTREE-02, WTREE-03, WTREE-04, WTREE-05, WTREE-06, CONF-06
**Success Criteria** (what must be TRUE):
  1. `wsx new <branch>` syncs first (a refused sync is reported, not fatal; `--no-sync` skips it). It then creates the branch from the workspace branch, and its worktree under `wsx.worktreeDir` (default `.worktrees/`) named after the branch exactly as given, matching the recorded `phase-worktree.sh` outcome minus its ROADMAP lookup. It refuses before creating anything if the workspace branch tracks no personal path, and it reads no ROADMAP or planning file
  2. Re-running `wsx new` for an existing worktree reports its path and exits 0, fast-forwarding only a branch with no commits of its own, and an existing branch without a worktree is attached. `wsx update <name>` merges the workspace branch into a started branch, and on a conflict refuses and leaves git's conflict state
  3. `wsx land <branch>` merges a branch made from the workspace branch, including one made before the last sync, into the workspace branch with `--no-ff` and a fixed message. A branch with no commit that is on the workspace branch and not on the integration branch is refused
  4. `wsx rm <branch>` refuses a dirty worktree, a branch not merged into the workspace branch, and a branch whose non-personal changes have not landed on the integration branch. A squash-merged PR counts as landed, so the worktree and branch are removed. `--force` overrides and prints what it discards
  5. `wsx new` records each branch's origin under `refs/wsx/`. A hand-made branch with the same name pattern has no record and is not treated as wsx-made, and a `wsx new` branch under `workspace/` or `personal/` is not counted as a workspace-branch candidate

**Plans**: 23/23 plans executed
- [x] 08-14-PLAN.md
- [x] 08-13-PLAN.md
**Wave 1**
- [x] 08-01-PLAN.md
- [x] 08-02-PLAN.md

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 08-03-PLAN.md

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 08-04-PLAN.md

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 08-05-PLAN.md

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 08-06-PLAN.md

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 08-07-PLAN.md

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 08-08-PLAN.md

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 08-09-PLAN.md

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 08-10-PLAN.md

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 08-11-PLAN.md

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 08-12-PLAN.md — gap closure: wsx rm from inside the branch's worktree; the record moves with a fast-forward (WTREE-04)

**Review gap closure** *(waves 14-22, one plan per wave, in order)*
- [x] 08-15-PLAN.md — landed check counts changes made in merge commits and behind a hand fast-forward (#53, #56)
- [x] 08-16-PLAN.md — a patch-id match counts only with the same diff text (#54)
- [x] 08-17-PLAN.md — tests that can fail for rm's squash matching and update's no-GSD scenarios (#63)
- [x] 08-18-PLAN.md — rm counts hidden edits and submodule directories as dirty (#57, #58)
- [x] 08-19-PLAN.md — rm refuses a stale worktree and names the holder; new syncs before refusing (#61, #62)
- [x] 08-20-PLAN.md — rm removes under a prepared ref transaction (#59)
- [x] 08-21-PLAN.md — new creates nothing when its record is blocked (#60)
- [x] 08-22-PLAN.md — verdict for a merge-landed branch, per the operator's D-32 (#55)
- [x] 08-23-PLAN.md — a worktree switched around a merge, reproduced, then fixed per D-33 (#64)

### Phase 9: PR cut replay

**Goal**: `wsx cut` builds a PR branch from the freshly fetched integration branch by replaying the right commits with personal paths stripped, atomically and without touching the user's checkout
**Depends on**: Phase 8
**Requirements**: PRCUT-01, PRCUT-02, PRCUT-03, PRCUT-06, PRCUT-07
**Success Criteria** (what must be TRUE):
  1. With `--scope s`, only commits whose conventional-commit scope is `s` or `s-NN` are replayed, wherever they were committed. Without it, the branch's commits since its fork from the workspace branch are replayed. The PR branch is the given name or `<source-branch>-pr` verbatim: a `workspace/<handle>-x` source keeps every hyphenated word, pinning devflow backlog 999.146. A merge of the integration or workspace branch is skipped, a merge carrying its own non-personal resolution changes refuses naming it, and any other merge refuses
  2. Personal paths are removed from every replayed commit, and personal-only commits are dropped. A change to a `modified` path replays as that commit's own delta and is listed in the cut report. A rename or copy from a personal path into a non-personal path refuses the cut. Replayed commits keep author, date and message, are signed per the user's config, and are made with `--no-verify`
  3. Replay runs with `git cherry-pick` in a temporary detached worktree under the common git dir. A custom merge driver that resolves a conflict lets the cut succeed. An unresolved conflict refuses naming the commit and paths, with git's error shown (the oracle's `cherry-pick … || true` is a `fixed:` scenario)
  4. A failure injected mid-replay (git error, panic, Ctrl-C) leaves the target ref at its pre-cut value, and the temporary worktree is removed, or pruned by the next wsx run (the oracle's partial branch is a `fixed:` scenario)
  5. The user's branch, index and uncommitted changes are identical before and after a cut, and `wsx cut` never pushes. Uncommitted tracked changes in the source worktree refuse the cut unless `--allow-dirty`, which lists them. The cut records its source tip, PR branch and replay mapping under `refs/wsx/`

**Plans**: 17/17 plans complete

Plans:
**Wave 1**
- [x] 09-01-PLAN.md — harness: blob-valued refs in the observer and comparator, allow_dirty on the cut action (wave 1)
- [x] 09-02-PLAN.md — cut records join the recorded set; leftover cut worktrees disturb no other command (wave 1)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 09-03-PLAN.md — tracer: wsx cut end to end (fetch, replay in a temp worktree, atomic branch and record), core refusals, schema (wave 2)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 09-04-PLAN.md — optional PR name with the SOURCE-pr default; protected names are usage errors (exit 2) (wave 3)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 09-05-PLAN.md — --allow-dirty and operations in progress as dirty (wave 4)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 09-06-PLAN.md — personal paths stripped; personal-only commits dropped; already-applied commits reported (wave 5)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 09-07-PLAN.md — merge classification with rule R; unscoped range after an update merge (wave 6)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 09-08-PLAN.md — --scope with literal matching and the scoped range (wave 7)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 09-09-PLAN.md — D-30 and D-31 messages; scoped scenarios on the Rust side; undefined base remote is exit 4 (#47) (wave 8)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 09-10-PLAN.md — personal renames and copies refuse; modified-path changes listed (wave 9)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 09-11-PLAN.md — hook silencing on replay children, proven on the installed git (wave 10)

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 09-12-PLAN.md — merge driver and rerere pins; the rename-following leak guard (wave 11)

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 09-13-PLAN.md — stale records in their own transaction; record parser and unknown-version rule (wave 12)

**Wave 13** *(blocked on Wave 12 completion)*
- [x] 09-14-PLAN.md — temp-worktree ownership by lock file and the leftover sweep (wave 13)

**Wave 14** *(blocked on Wave 13 completion)*
- [x] 09-15-PLAN.md — failure injection (git error, panic, interrupt) and the publish race (wave 14)

**Wave 15** *(blocked on Wave 14 completion)*
- [x] 09-17-PLAN.md — the owner decides what untested hook silencing on git 2.54 means for the minimum: blocking checkpoint, then the record (wave 15, before 09-16)

**Wave 16** *(blocked on Wave 15 completion)*
- [x] 09-16-PLAN.md — docs/cut.md and the phase gate (wave 16)

### Phase 10: PR cut refusal gates

**Goal**: A cut that would leak a personal path, silently drop code, overwrite an existing PR branch's work, or replay undeclared divergence refuses instead, with the target ref untouched
**Depends on**: Phase 9, Phase 5
**Requirements**: PRCUT-04, PRCUT-05, PRCUT-08, PRCUT-09
**Success Criteria** (what must be TRUE):
  1. After replay, an audit over every commit in the PR range reads names NUL-separated as raw bytes and must find zero personal paths. A personal path re-introduced after stripping, including a quoted non-ASCII name, is caught and the cut refuses with the target ref unchanged
  2. A source branch with one scoped and one unscoped code commit refuses a `--scope` cut, naming the left-out commit, and `--allow-incomplete "<reason>"` lets it through and prints the reason with the gap. A `--scope` cut from a branch that also carries other landed work passes. A PR branch that changes a path no replayed commit touched fails, unless git's rename detection on the base side links it to a path a replayed commit touched. The oracle drops the unscoped commit silently, with no warning (reproduced in phase 2 research), so these are `fixed:` scenarios
  3. An existing target PR branch refuses the cut, unless it is the recorded result of a previous cut of this source with no commits added since. With extra commits on it, `--force` prints the commits it would discard and keeps them under `refs/wsx/backup/` (the oracle's unconditional `git branch -f` is a `fixed:` scenario)
  4. An undeclared new path on the workspace branch makes `wsx cut` refuse before any replay, and a new PR path that no `shared` entry committed directly on the workspace branch authorizes makes it refuse before the publish

**Plans**: 12/12 plans complete

Plans:
**Wave 1**
- [x] 10-01-PLAN.md — owner checkpoints for the one-way doors (D-11 shared keyword, D-03 backup refs); record answers; amend requirement texts (D-18) (wave 1)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 10-02-PLAN.md — manifest `shared <path>` entry kind; `wsx check` accepts shared additions (wave 2)
- [x] 10-03-PLAN.md — post-replay personal-path audit (PRCUT-04); cut.v2 JSON contract (wave 2)

GSD runs these plans sequentially in the phase worktree with `workflow.use_worktrees: false`. Both plans write the same nextest JUnit report and run the full suite, so finish one plan before starting the other in that checkout.

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 10-04-PLAN.md — Gate A: unclassified workspace additions refuse before fetch (PRCUT-09) (wave 3)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 10-05-PLAN.md — Gate B: strict fork-point, direct-only shared authorization of new PR paths (wave 4)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 10-06-PLAN.md — re-cut replaces its recorded result; other existing PR branches, record versions and holders refuse (PRCUT-08) (wave 5)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 10-07-PLAN.md — --force with backup refs and the discard list (wave 6)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 10-08-PLAN.md — --force harness scenario with control; --allow-incomplete harness flag (wave 7)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 10-09-PLAN.md — fidelity check 1: left-out commits proven by trial replay (PRCUT-05) (wave 8)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 10-10-PLAN.md — --allow-incomplete "<reason>" with record lines (wave 9)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 10-11-PLAN.md — fidelity check 2: unexplained PR paths refuse, verified upstream renames explained (wave 10)

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 10-12-PLAN.md — docs/cut.md for every gate and flag; phase gate (wave 11)

### Phase 10.1: Git compatibility by command (INSERTED)

**Goal:** Verify and enforce a common Git 2.55 runtime floor while replay preserves commit messages and future config-based hook installation retains its guarantees.
**Requirements**: PRCUT-02, HOOK-01, HOOK-03, STAT-02
**Depends on:** Phase 10
**Success Criteria** (what must be TRUE):
  1. Real Git 2.55 is evaluated against the existing replay-hook tests with working hook controls. Any supported cut version preserves commit messages, suppresses replay hooks and still runs publication hooks.
  2. The compatibility matrix covers representative WSX commands on Git 2.55, with refusal controls on Git 2.54 and the tested stock Ubuntu 24.04 LTS and Debian 13 Git packages.
  3. Git-backed commands refuse Git older than 2.55 before mutation and report the detected version and the required version.
  4. User and contributor documentation and the Phase 11 and 13 requirements reflect the verified compatibility contract.

**Plans**: 4/4 plans complete
**Wave 1**
- [x] 10.1-01-PLAN.md — Run the real Git tracer and stock compatibility matrix

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 10.1-02-PLAN.md — Resolve evidence-backed support and any operator decisions

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 10.1-03-PLAN.md — Implement approved compatibility paths and early refusals

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 10.1-04-PLAN.md — Verify the shipping matrix and document the supported commands

### Phase 11: Commit guard and hook installation

**Goal**: One command arms wsx's commit and push guards in any repo next to the user's existing hooks, and a commit that puts personal paths on a shared or PR branch, or lands directly on a protected branch, is refused while still staged
**Depends on**: Phase 6, Phase 8, Phase 9
**Requirements**: GUARD-04, GUARD-05, HOOK-01, HOOK-02, HOOK-03
**Success Criteria** (what must be TRUE):
  1. `wsx install-hooks` registers the pre-commit and pre-push hooks as repo config hooks (`hook.wsx-*.command` / `.event`), writing no tracked file and no hook file. A second run changes nothing, and `--uninstall` removes only WSX's entries. Concurrent install, uninstall and unrelated config changes preserve user hooks and prevent partial registrations. Installation enforces the common Git 2.55 runtime floor before writes and names the full detected version and the requirement. Git introduced config hooks in 2.54
  2. With a global `core.hooksPath` hook present, and with husky in a variant, a real `git commit` and `git push` run both the user's hook and wsx's. The hook commands tolerate git's appended arguments, and a refusal is attributed to wsx's own message
  3. Staging a personal path is refused on the integration branch, on `main`, and on a PR branch identified by its cut record (known-positive controls), and allowed on the workspace branch and on a `wsx new` branch (clean controls). A hand-made branch named like a PR branch is judged by its record, not its name
  4. A commit made directly on the integration branch or on the remote's default branch is refused while staged, naming `git switch -c <branch>` as the fix. `wsx.protectedBranches` replaces the list, and an empty value lets a commit on `main` through (control)
  5. Replacing either pre-commit check's decision with "always pass" or with "always refuse" makes at least one scenario fail

**Recommendation for Phase 11 discussion** — Add one integration scenario
that installs the WSX hooks through `wsx install-hooks`, proves they run on
ordinary Git commits and pushes, and checks that the installed commit guard
does not run during `wsx cut` replay. Use real Git 2.55 or later and an active
hook control. This covers the interaction introduced by the installer.

The Phase 10 replay-time alteration cases (UAT 12 and 54) remain waived for
shipment. Revisit their end-to-end coverage at milestone close. Stacked
`rebase --update-refs` holder detection (UAT 58) remains a separate
[`wsx cut` follow-up](https://github.com/denniyahhco/wsx/issues/82).

**Plans**: 5/5 plans complete
**Wave 1**
- [x] 11-01-PLAN.md

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 11-02-PLAN.md
- [x] 11-03-PLAN.md

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 11-04-PLAN.md

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 11-05-PLAN.md

### Phase 12: Workspace initialization

**Goal**: Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Depends on**: Phase 5
**Requirements**: INIT-01, INIT-02, INIT-03, INIT-04
**Success Criteria** (what must be TRUE):
  1. In a repository without a manifest, `wsx init` defaults to a read-only preview. `--dry-run` lists every difference between the selected workspace and integration branches and shows the proposed manifest and branch and remote settings.
  2. Classify paths with `--only`, `--modified`, an edited proposal, or opt-in presets (`--preset agents` for agent directories and `--preset gsd` for `.planning` and `.gsd*`). Emit no `shared` lines. Round-trip paths through the existing manifest encoder and parser. Unclassified paths or invalid declarations prevent all writes.
  3. Only explicit apply may commit a new `.wsx.conf` on the workspace branch and set `wsx.sourceBranch`, bare `wsx.baseRef`, `wsx.baseRemote` and `wsx.pushRemote`. Revalidate inputs before writing. Preserve existing manifests and unrelated staged or working changes. Repeating initialization must never overwrite a manifest or duplicate the commit.
  4. Record expected read-only previews for the gsd-core and gsd-pi personal workspaces. Verify no changes to refs, config, index or working files. In disposable repositories verify that the committed manifest works with `wsx check` and the guards, including a refused personal-path push and an allowed clean push.

**Plans**: 26/26 plans complete (12-12 to 12-19 close the verification gaps; 12-20 closes CR-04; 12-21 closes WR-10, WR-11 and WR-12; 12-22 closes CR-05; 12-23 closes IN-22 and WR-07)
**Wave 1**
- [x] 12-31-PLAN.md
- [x] 12-01-PLAN.md
- [x] 12-04-PLAN.md
- [x] 12-12-PLAN.md — CR-03: refuse a workspace branch the commit guard protects
- [x] 12-20-PLAN.md — CR-04: judge the workspace ref before the holder's HEAD; name only init's commit
- [x] 12-21-PLAN.md — WR-10, WR-11, WR-12: reflog evidence for every holder-path commit init names; no-commit verdicts worded by what init read; refusal.committed in init.v1
- [x] 12-22-PLAN.md — CR-05 (D-33): prove init's holder commit by a per-run GIT_REFLOG_ACTION; docs/init.md fallbacks and WR-13's moved-shape sentence
- [x] 12-23-PLAN.md — IN-22 (D-34) and WR-07 (D-35): prove init's commit by a per-run Wsx-Init-Run message line; refuse a workspace branch that may be the base remote's default

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 12-32-PLAN.md
- [x] 12-02-PLAN.md
- [x] 12-03-PLAN.md
- [x] 12-13-PLAN.md — CR-01, WR-01: read integration ancestry, block an unmerged apply, name keys_missing's next command

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 12-33-PLAN.md
- [x] 12-05-PLAN.md
- [x] 12-14-PLAN.md — CR-02: undo a hook-edited rejected commit cleanly

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 12-06-PLAN.md
- [x] 12-15-PLAN.md — WR-05: refuse a holder worktree that switched branch

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 12-07-PLAN.md
- [x] 12-16-PLAN.md — D-29: compare a rerun's declarations with the tip's manifest

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 12-08-PLAN.md
- [x] 12-09-PLAN.md
- [x] 12-17-PLAN.md — D-31: require --accept-existing-manifest for a flagless key write

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 12-10-PLAN.md
- [x] 12-18-PLAN.md — D-30: agents preset gains .claude and .codex; IF-02 reworded

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 12-11-PLAN.md
- [x] 12-19-PLAN.md — INIT-04 evidence re-run and phase gate

### Phase 13: Status and doctor

**Goal**: A person or an orchestrator can see a repo's whole wsx state and its repo-level problems without parsing prose
**Depends on**: Phase 5, Phase 8, Phase 9, Phase 11
**Requirements**: STAT-01, STAT-02
**Success Criteria** (what must be TRUE):
  1. `wsx status` shows the resolved integration branch, workspace branch, base remote and push remote; the workspace branch's ahead/behind against the integration branch; the divergence result; and each worktree with its branch and whether it has been cut and landed, taken from `refs/wsx/` records rather than names
  2. `wsx doctor` reports missing wsx hooks, non-executable hook files, an unfetched base ref, and undeclared divergence. Fixtures diagnose command or flag incompatibility and missing config-hook capability separately. Each diagnostic includes the full detected Git version and the applicable command or feature requirement. A healthy repo reports nothing, and doctor reads no GSD or agent config
  3. `wsx status --json` and `wsx doctor --json` pass the command contract test, so an orchestrator reads the resolved branches, remotes and worktree states from JSON

**Plans**: 13/13 plans complete
**Wave 1**
- [x] 13-02-PLAN.md — One Git requirements table and a version probe that does not refuse
- [x] 13-03-PLAN.md — Lock-free read of the hook registration
- [x] 13-04-PLAN.md — One strict cut-record read, finding the broken records git's listing hides
- [x] 13-05-PLAN.md — Landed check shares the integration patches across branches
- [x] 13-12-PLAN.md — Check's evaluation split from its resolve, and git's own ahead/behind counts

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 13-01-PLAN.md — Tracer: `wsx status` for the resolved model, git's ahead/behind counts and check's divergence
- [x] 13-07-PLAN.md — Remove the unused gix ahead/behind walk

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 13-06-PLAN.md — Status lists every worktree and every cut from `refs/wsx/` records
- [x] 13-13-PLAN.md — Doctor's diagnosis: ordered findings, skipped checks and what reads as healthy

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 13-08-PLAN.md — Status shows merged and landed state as `wsx rm` judges it, or why it was not judged

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 13-09-PLAN.md — `wsx doctor`: the command, its JSON contract and the Git diagnoses

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 13-10-PLAN.md — Doctor reports a missing base ref; hook, divergence and error diagnoses pinned

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 13-11-PLAN.md — User document held to both schemas, contract docs and the phase gate

### Phase 14: Release gate

**Goal**: The evidence that the Rust binary is never less safe than the oracle, and better where listed, is complete and stands on its own before anything outside this repo changes
**Depends on**: Phase 13
**Requirements**: REL-03
**Success Criteria** (what must be TRUE):
  1. `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo deny check` pass on the milestone tip
  2. `cargo mutants` on the path matcher, the commit classifier (scope and personal-path) and the guard range logic leaves zero surviving mutants, apart from any listed as equivalent with a justification
  3. No scenario is left oracle-only: the runner reports zero scenarios without their Rust side enabled, every scenario passes on Rust with its recorded expectation intact, and every `fixed:` scenario still fails on the oracle
  4. A DevFlow handoff report at `14-DEVFLOW.md` in the phase directory identifies which operations DevFlow can delegate through the current CLI, which are blocked and why. A recorded gap is a valid trial result. It does not waive any safety check or authorize a cutover.

**Carried in from Phase 13** (operator, 2026-12-27): run the suite once against Git 2.55.0, the oldest supported Git; Phase 13 ran only 2.56.1

Verify the Git compatibility matrix at the supported minimum (2.55.0), the
pinned CI Git, and current Git. Record the binary version each job actually
uses, including the Git selected by tests that replace `PATH`.

**Execution order**: Start with the DevFlow trial below. Run independent release checks alongside it and repeat affected checks on the final tip.

1. **Exercise the installed CLI.** Follow [the WSX research note](research/DEVFLOW-GIT-OFFLOAD-2026-12-29.md) and DevFlow [spike 002](../../devflow/.planning/spikes/002-wsx-git-offload/README.md) in a disposable DevFlow clone with a local origin and synthetic settings. Record both revisions, Git versions (including DevFlow CI), and binary resolution for DevFlow and its agent. Run `sync → new → update → land → rm` on a throwaway phase. Prove a DevFlow run can use WSX’s returned branch and path (`.worktrees/feature/phase-N` vs `.worktrees/phase-N`). Check reattachment after refusal, an active sibling worktree, safe cleanup and forced discard on separate fixtures. Record the first real incompatibility and test remaining operations independently.
2. **Map start and setup decisions.** For each base state (missing, origin only, equal, behind, ahead, diverged, held elsewhere, stale holder, offline), record the expected DevFlow action, actual WSX JSON outcome or refusal, exit code and resulting refs. Flag indistinguishable states. Compare plain `develop` and initialized workspaces for `init`, `doctor` and `check`. Test whether `land` then `new` preserves the required ancestry and isolation of an unmerged `start --base` chain. Leave named-base support and mandatory WSX versus fallback to the operator.
3. **Test for lost work before cutover.** For `sync`, `update` and `land`, compare ignored untracked `devflow.toml` and a generic settings file before and after fast-forward and diverged merges. Include a known overwrite control and a noncolliding path. Cover switch from detached HEAD and add-then-delete replay where applicable. Record bytes, refs and refusal behavior. Escalate any silent loss for an operator decision before the affected operation is adopted. Use the [documented overwrite](../docs/sync.md) as the baseline.
4. **Hand off by operation.** Reconcile the historical note with DevFlow’s merged Phase 56 (PR #665, including round 4). Replay reproduced #658, #659 and #661 cases, linking overlapping #662 findings. Record evidence or a specific blocker per case. Include ref ambiguity, extra fetch rules, ignore probes with real directories, concurrent edits during init and recovery commands executed as printed. Turn applicable failures into WSX regression scenarios with failing controls. For each spike asset record **covered**, **port** or **drop** with rationale, owner and test reference. Send ready operations and the smallest remaining WSX gaps to Phase 15 planning as soon as known. Keep DevFlow settings, GSD policy, run accounting, review base, gates and wait in DevFlow.

**Plans**: 6/6 plans complete
- [x] 14-01-PLAN.md
- [x] 14-02-PLAN.md
- [x] 14-03-PLAN.md
- [x] 14-04-PLAN.md
- [x] 14-05-PLAN.md
- [x] 14-06-PLAN.md

### Phase 15: Cutover and retirement

**Goal**: The wsx repo, and then devflow's repo tooling, run on the Rust binary, and the shell oracle and Python 0.1.0 are gone
**Depends on**: Phase 14, Phase 12
**Requirements**: REL-01, REL-02
**Success Criteria** (what must be TRUE):
  1. `install.sh` installs the Rust binary, and the installed `wsx` reports the Rust build
  2. In the wsx repo, initialize `.wsx.conf` at cutover after checking that every personal path covered by the shell tooling remains protected, `scripts/workspace/` is retired, and wsx's hooks are installed. A push of a branch carrying `.planning` is refused by wsx, and a clean PR branch pushes
  3. Only after criterion 2 holds, devflow's shell scripts and its `pre-push` personal-path policy are replaced by wsx, with devflow's `.wsx.conf` initialized and its project-specific personal paths explicitly declared, and the same refused and clean push controls pass there. devflow's own Rust code is unchanged
  4. `tests/oracle/` is deleted only after the full harness passes on Rust with every recorded expectation intact. Python `bin/wsx` is deleted from `develop`, and the `v0.1.0` tag still resolves to the 0.1.0 code

**DevFlow handoff**: Use Phase 14’s report before criterion 3. Recheck affected rows on the installed build and resolve ignored-file handling with the operator before exposing settings. Inventory remaining Rust overlap during shell cutover. Queue only demonstrated WSX gaps for post-M1 work. DevFlow can then adopt verified operations independently, starting with safe cleanup if ready. Its separate phase owns changes to Rust callers and removal of duplicate code after parity is proven.

**Plans**: TBD

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 3.1 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11 → 12 → 13 → 14 → 15

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Development foundation | 7/7 | Complete    | 2026-10-25 |
| 2. Oracle harness | 17/17 | Complete    | 2026-12-14 |
| 3. Git adapter | 10/10 | Complete    | 2026-10-27 |
| 03.1. Resolve ref names as git does | 4/4 | Complete    | 2026-11-04 |
| 4. Repo model | 18/18 | Complete    | 2026-11-18 |
| 5. Divergence check and command contract | 11/11 | Complete    | 2026-11-18 |
| 6. Pre-push guard | 7/7 | Complete    | 2026-11-20 |
| 7. Workspace sync | 13/13 | Complete    | 2026-12-07 |
| 8. Worktree lifecycle | 23/23 | In Progress |  |
| 9. PR cut replay | 17/17 | Complete    | 2026-12-12 |
| 10. PR cut refusal gates | 12/12 | Complete    | 2026-12-14 |
| 10.1. Git compatibility by command | 4/4 | Complete    | 2026-12-15 |
| 11. Commit guard and hook installation | 5/5 | Complete    | 2026-12-16 |
| 12. Workspace initialization | 26/26 | Complete    | 2026-12-23 |
| 13. Status and doctor | 13/13 | Complete    | 2026-12-25 |
| 14. Release gate | 6/6 | Complete    | 2026-12-30 |
| 15. Cutover and retirement | 0/TBD | Not started | - |

## Backlog

### Phase 999.1: Deduplicate CI runs on PR branches (BACKLOG)

**Goal:** ci.yml and deny.yml trigger on every `push:` and on `pull_request`, and the concurrency group keys on `github.ref`, so a push to a PR branch starts two runs (refs/heads/<branch> and refs/pull/N/merge) that never cancel each other: same results, double runner minutes. Limit `push` to main and develop. Source: external adversarial review, 2026-10-22 (agy).
**Requirements:** TBD
**Plans:** 0 plans

Plans:
- [ ] TBD (promote with /gsd-review-backlog when ready)

### Phase 999.2: Cache pinned tools in container checks (BACKLOG)

**Goal:** scripts/check-in-container.sh runs `install-tools.sh install cargo-nextest cargo-deny` in a throwaway container, so every run downloads both again (about 17 s) and the check fails offline. Cache the verified binaries in a per-checkout volume, keeping the sha256 and version checks. Source: external adversarial review, 2026-10-22 (agy).
**Requirements:** TBD
**Plans:** 0 plans

Plans:
- [ ] TBD (promote with /gsd-review-backlog when ready)

### Phase 999.3: Per-checkout devcontainer target volume (BACKLOG)

**Goal:** .devcontainer/devcontainer.json names its target volume `wsx-target-${localWorkspaceFolderBasename}`, so two checkouts with the same folder name (two clones named wsx, or phase-1 worktrees of different repos) share build output, the stale-artifact hazard check-in-container.sh avoids with a full-path hash. Key it on the full checkout path. Source: external adversarial review, 2026-10-22 (codex).
**Requirements:** TBD
**Plans:** 0 plans

Plans:
- [ ] TBD (promote with /gsd-review-backlog when ready)

### Phase 999.4: Isolate nested nextest runs from the outer report (BACKLOG)

**Goal:** tests/gate_controls.rs `no_match_filter_fails_even_when_env_allows_no_tests` starts a nested `scripts/check.sh test`; even with its own CARGO_TARGET_DIR the nested nextest writes its store to `<repo>/target/nextest`, the same place as the outer run's `junit.xml` (the TDD gate's RED evidence). The outer report has won every observed run because it is written last, but that ordering is not guaranteed. Give nested runs a separate store or profile. Phase 2 (oracle harness) builds on nextest, so settle it before then. Source: Nyquist auditor, 2026-10-23.
**Requirements:** TBD
**Plans:** 0 plans

Plans:
- [ ] TBD (promote with /gsd-review-backlog when ready)
