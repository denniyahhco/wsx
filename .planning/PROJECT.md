# wsx

## What This Is

wsx manages a developer's **personal workspace branch** in a git repo: the integration branch
(`develop`, `next`, `main`) plus tracked personal files (planning docs, agent config, tooling).
Feature work happens in worktrees branched from that workspace branch, so personal files and
any planning committed alongside code stay with the work. wsx cuts clean PR branches that carry
only the code, and guards every push so personal files never reach a shared branch.
Its installable pre-commit guard also checks staged changes on shared branches. It
formalises the "Workflow B" setup the author runs by hand in devflow, gsd-core, gsd-pi and wsx
itself, and it is useful in any dev repo, with or without AI agents.

**wsx and devflow are complementary, with no overlap.** wsx manages and maintains the repo:
- the workspace branch and manifest
- syncing with the integration branch
- worktrees and branches
- PR cuts, divergence checks, guards and hooks

devflow manages AI agents and GSD: phases, ROADMAP/STATE, GSD config, agent sessions, gates, ship
approval and versioning. devflow drives wsx through its JSON interface for repo operations
instead of reimplementing them. wsx knows nothing about GSD, devflow or agent runtimes
(REQUIREMENTS.md: Boundary, IF-01, IF-02), with one exception.

**Agent hooks are wsx's (owner decision, 2026-11-15).** Hooks that coding-agent harnesses run (before and
after a tool call, at session start and stop) belong to wsx, not devflow: wsx is where one definition of a hook
is installed into each harness and where `wsx hook <name>` receives the call. This is the only agent-runtime
knowledge wsx holds. Phases, GSD, agent sessions and gates stay with devflow. Nothing is built yet; the scope is
being researched (`research/AGENT-HOOKS-UNIFICATION-BRIEF.md`).

wsx 0.1.0 (Python, a copy-sync model) is frozen. See the [manual migration checklist](LEGACY-WSX.md) and Key Decisions.

## Core Value

wsx must never let a personal file reach a shared branch or PR, and must never lose work while
moving it between the workspace branch, feature worktrees and PR branches. A leaked file, or a
cut that silently drops code, is the unacceptable failure.

## Requirements

### Validated

<!-- Proven in daily use as shell scripts (devflow Workflow B), now the oracle. Their GSD-specific parts (ROADMAP lookup, phase auto-detection) stay with devflow. -->

- ✓ Workspace branch synced from the integration branch by merge (`sync-workspace.sh`): existing (devflow)
- ✓ Phase worktrees in `.worktrees/phase-N`, branched from the workspace branch, phase validated against ROADMAP.md, idempotent (`phase-worktree.sh`): existing (devflow)
- ✓ Clean PR branches: replay by phase scope or fork point, strip personal paths, leak audit, fidelity report (`cut-pr-branch.sh`): existing (devflow)
- ✓ Divergence manifest and check: every workspace difference declared `only`/`modified`, stale declarations and non-executable hooks fail (`check-workspace-divergence.sh`): existing (devflow)
- ✓ Push guard over every commit's touched paths in the range, fail closed on an unreadable range (devflow `pre-push`): existing (devflow)

- ✓ Black-box harness against the vendored shell oracle and Rust, with explicit expectations and positive/negative controls — Phase 2 (Rust sides enabled by phases 5-10)
- ✓ Git adapter: gix 0.90 reads equal to git's, every history change through the `git` binary (hooks and signing run), discovery correct inside hooks and from any worktree, reftable and foreign-owned repos refused — Phase 3
- ✓ Reads take commit ids, never names, so a ref named like `describe` output (`rel-1-g<hex>`) can no longer resolve to another commit than git's; gix's revspec parsers are banned by clippy and its `mailmap` feature by cargo-deny — Phase 03.1
- ✓ One repo model per command: integration and workspace branches, base and push remotes, and the personal-path list from the workspace tip's `.wsx.conf` in the object database; a configured repo with a missing or invalid manifest fails closed — Phase 4 (CONF-01..05, CONF-07)
- ✓ `wsx sync`: a real merge of `<base-remote>/<integration>` into the workspace branch from any worktree, a conflict met from another worktree aborted there (a refused abort is reported as `merge_not_aborted`, naming the worktree), an unheld local integration branch fast-forwarded, and a rewritten integration branch refused — Phase 7 (WSYNC-01..04)

- ✓ `wsx install-hooks` on Git 2.55 and later installs the commit and push guards alongside user hooks, including dotted names, and preserves Git’s pre-push arguments and input — Phase 11 (HOOK-01..03)
- ✓ The installed pre-commit guard refuses staged personal paths on applicable shared branches and refuses ordinary direct commits on protected branches — Phase 11 (GUARD-04..05)
- ✓ `wsx init` previews workspace differences read-only, requires explicit classification, and commits the manifest and sets the four Git settings only on `--apply` — Phase 12 (INIT-01..04; concurrent-apply safety rests on sampled races the operator accepted, not proof)

### Active

<!-- Milestone 1: a Rust replacement that beats the shell oracle. See REQUIREMENTS.md (71). -->

- [ ] Rust implementation of workspace sync, worktrees, PR cut, divergence check and guards, never worse than the shell oracle on safety, and better wherever it can be (improve-over-prior-art mandate)
- [ ] One resolved personal-path list shared by guard, cut, check and status; configurable integration branch, workspace branch, base and push remotes, worktree directory
- [ ] Oracle defects fixed: quoted-name bypass, pattern-limited push guard, hard-coded `origin`, swallowed cherry-pick errors, partial PR branch on conflict
- [ ] `--json` output and stable exit codes for every command, so devflow can drive wsx; wsx reads no GSD, devflow or agent files
- [ ] Cutover in wsx and devflow; shell oracle and Python 0.1.0 deleted (`v0.1.0` tag kept)

### Out of Scope

- Copy-sync (0.1.0's model): dropped 2026-10-19
- Legacy manifest parsing and automatic conversion or cleanup
- Public release, packaging, distribution, hook fallback for git < 2.54: milestone 2
- Agent session integrations, phases/ROADMAP, GSD config checks, the off-worktree guard, ship approval and versioning: devflow's domain, not wsx's
- Changing devflow's code to call wsx (`devflow start` → `wsx new`, Ship → `wsx land`): devflow's own roadmap
- Off-worktree guard: milestone 2
- macOS and Windows: Linux only for now
- Interactive prompts; resolving conflicts for the user
- Broader "other developer repo needs": explored after the baseline ships

## Context

- **Origin:** the workspace-branch workflow was built by hand in devflow (`~/Github/devflow`, CONTRIBUTING "Workflow B"), and is documented in `research/DEVFLOW-SETUP.md`. The same model runs informally in gsd-core and gsd-pi, which have no manifest and already carry undeclared divergence.
- **Oracle:** `scripts/workspace/*.sh` on `workspace/denniyahh` (ported 2026-10-19), plus devflow's divergence check and pre-push policy, to be vendored. Targeted research is in `research/WORKSPACE-MODE.md`.
- **Prior work kept for reference:** the copy-sync research (`research/STACK|FEATURES|ARCHITECTURE|PITFALLS|SUMMARY.md`), the codebase map of 0.1.0, and the copy-sync adversarial review. The git-adapter, hook-environment and harness findings still apply.
- **Audience (eventual):** developers who keep personal files (notes, planning, editor and agent config) in a repo and work in many worktrees, with or without AI agents. devflow is one consumer.

## Constraints

- **Language**: Rust.
- **Git access**: the `git` binary performs every history-changing operation (merge, cherry-pick, branch and worktree creation, commit, fetch), so the user's hooks, signing, merge drivers and credentials apply. gix does read-only analysis. See `research/WORKSPACE-MODE.md` R1.
- **Dependencies**: each crate justified, `cargo deny` clean, Rust-native preferred.
- **Never write shared branches.** wsx creates commits only on the workspace branch (merges, init), on branches it creates, and on PR branches it cuts. It never pushes.
- **Platform**: Linux and Git ≥ 2.55 for the Rust binary in milestone 1. See
  the [runtime requirements](../README.md#rust-implementation).
- **Non-interactive**: never prompt. Hooks read stdin only where git gives each hook its own copy (config-based pre-push).
- **Verification**: clippy `-D warnings` over all targets, fmt, nextest `--no-tests=fail`, proptest for the manifest and path matcher, `cargo mutants` on the matcher, classifier and guard range logic.

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Rewrite in Rust now, not harden the Python first | Avoid fixing the defects twice; Rust suits the reliability goal | Still holds (Rust) |
| Python 0.1.0 is the test oracle, then gets deleted | A black-box harness run against both binaries proves parity; known defects are the only allowed divergence | Superseded 2026-10-19: oracle is the shell scripts |
| Use gix for git access | Pure-Rust, no subprocess parsing; fall back to the `git` binary only where gix has gaps | Revised 2026-10-19: git binary writes, gix reads. ✓ Good (Phase 3: one gix open site, reads pinned against git) |
| Migrate once: compatible manifest/config, versioned `base.json` | Keeps existing worktrees working while freeing internal state for the stat cache | Superseded 2026-10-19: copy-sync dropped |
| Milestone 1 = Rust parity + hardened, no public release | Hardening before features; distribution and baseline features come in milestone 2 | Revised 2026-10-20: parity only on safety outcomes; improve elsewhere |
| Linux only for milestone 1 | The author's platform; macOS/Windows file-locking and symlink semantics add scope | — Pending |
| Guard fails closed on internal error, but only once the repo is confirmed wsx-configured | A guard that silently passes leaks personal files. The hook is machine-wide, so unrelated or refused repos must never be blocked | ✓ Good (Phase 6: every read error exits non-zero once configured; unconfigured repos exit 0) |
| Back up every destructive write, keep the newest 10 per path, store under the common git dir | Core Value. Backups must survive `wsx rm` | Superseded 2026-10-19: copy-sync dropped |
| Mass-deletion brake (default 10, `wsx.maxDeletions`); hooks skip only the deletes | Catches `git clean`-style accidents without freezing all sync | Superseded 2026-10-19: copy-sync dropped |
| Tracked paths, symlinks (either side) and foreign `*.wsx-remote` files: skip and warn | wsx never writes or deletes what it doesn't own | Superseded 2026-10-19: copy-sync dropped |
| Corrupt or unknown `base.json` stops wsx (hooks skip); never treated as empty | Overrides the research's "treat as empty": an empty base resurrects deletions | Superseded 2026-10-19: copy-sync dropped |
| Non-UTF-8 paths supported; `lww` mtime tie is a conflict | Correctness over the oracle's accidental behaviour | Partly holds: raw-byte paths kept (CONF-01); lww gone |
| Reftable repos refused in milestone 1, resolved before the public release | gix 0.89/0.90 can't open them; none of the author's 27 repos use reftable | Phase 3: refused with a typed error and a `regression:` scenario; Rust side enabled in phase 5 |
| Pre-push guard checks every commit in the range | The oracle's tip-to-tip diff lets an added-then-removed file through | ✓ Good (Phase 6: add-then-remove refused, incl. a gitlink under submodule ignore config) |
| Parity oracle is `origin/develop`, not the 0.1.0 tag | develop holds merged fixes and the plain git hook guard | Superseded 2026-10-19: oracle is the shell scripts |
| Agents push at the end of every turn, for all four runtimes | Codex (3 s max) and Antigravity (no session-end event) need it; one behaviour everywhere is simpler to reason about and test | Moved out of wsx 2026-10-19: agent sessions are devflow's domain |
| Roadmap built as horizontal layers | Parity-gated rewrite: each layer is verified against the oracle before the next starts | — Pending |
| wsx adopts the workspace-branch model (devflow Workflow B) as its product; copy-sync is dropped and 0.1.0 frozen | Every repo the owner uses runs the workspace-branch model (devflow, gsd-core, gsd-pi, wsx); copy-sync is incompatible with GSD committing planning docs, and carries most of the data-loss risk. Owner decision 2026-10-19 | — Pending |
| Milestone 1 is re-scoped around workspace-branch mode, with `scripts/workspace/` (and devflow's hooks) as the oracle | Build what is used; the shell ports play the role Python 0.1.0 played | — Pending |
| Phase 12 covers only native workspace initialization | The owner will prepare the one or two Python projects manually. No conversion, cleanup or compatibility command. | Decided 2026-12-18 |
| A JSON schema file becomes immutable on its first release | Lets an unshipped schema be edited in place and re-pinned, as `init.v1` was | Decided 2026-12-22 |
| Hooks as Git config-based hooks with a WSX runtime floor of 2.55 | Run alongside `core.hooksPath` and global hooks, and preserve the push input | ✓ Good (Phase 11, including real Git 2.55.0 and Husky 9.1.7) |
| No GSD-generated `.claude/CLAUDE.md` | A preview was 286 lines describing the dropped copy-sync design; devflow removed project `.claude/` configs too. Root CLAUDE.md is rewritten for Rust in phase 1. Owner decision 2026-10-19 | — Pending |
| wsx manages the repo; devflow manages agents and GSD; no overlap; wsx is standalone | Owner intent 2026-10-19. wsx has no GSD/agent knowledge (IF-02); devflow drives wsx via `--json` (IF-01); phase concepts, agent integrations, ship/versioning stay in devflow | Revised 2026-11-15: agent hooks moved to wsx (next row) |
| wsx owns agent hooks across coding-agent harnesses; devflow does not | Owner decision 2026-11-15: hooks are central to the owner's multi-agent workflow and wsx already owns git hooks and the `wsx hook <name>` entry point. Narrows the 2026-10-19 boundary and IF-02 for hook configuration only; the exact carve-out and its test come from the research | — Pending (research brief) |
| Improve over prior art; never inherit worse behaviour to match devflow or 0.1.0 | Owner mandate 2026-10-20. The oracle is a floor on safety outcomes, not a spec. First applications: cut in a temporary worktree, sync from any worktree, commit-coverage fidelity, protected-branch commit refusal in M1 (reviews/m1-prior-art) | — Pending |
| No public library crate in milestone 1; `--json` is the only interface for callers | wsx's hooks run the `wsx` binary, so callers install it anyway; the git adapter lives in the binary crate, so a library would expose only the pure planner. Revisit when devflow's code adopts wsx. Owner agreed 2026-10-20 | — Pending |
| Tracked `.gitconfig` is copied into local config from a key allowlist, never `include.path`d | An include is read live from whatever branch is checked out, so a branch could set a key that runs a program on `git status` (proven by test). Owner decision 2026-10-24; UDE owns the practice for all projects (UDE backlog 999.2), `scripts/setup-repo.sh` stands in | Phase 1 (DEV-05 amended) |
| Secret scanning in the owner's clone comes from the UDE global hook only | Two scans of the same commit add nothing (owner, 2026-10-22); a fresh clone still gets the repo hook from `setup-repo.sh` | Phase 1 (AR-02) |
| `wsx land` in milestone 1; no `wsx adopt` | Without `land`, a standalone user can't finish the new → cut → land → rm loop. `adopt` was dropped (owner, 2026-10-20): the commit guard never refused hand-made branches, so it had no job left | — Pending |
| Oracle is devflow's original scripts at a recorded commit, not wsx's ports | The ports carry fixes, so they cannot show the defects `fixed:` scenarios must reproduce | ✓ Good (Phase 2: 9+ defects reproduced) |
| Scenarios declare their repo config; the oracle runs wherever it implements the behaviour | wsx is config-driven (owner, 2026-10-26); devflow-shaped configs are the oracle's only reference | ✓ Good (Phase 2) |
| Where gix and git would read a different repository, wsx refuses instead of guessing | Fail closed over silent divergence: relative repo paths, object-store and common-dir variables, an underivable implicit worktree, `SUDO_UID` as non-root (Phase 3 review, 2026-10-27) | ✓ Good (Phase 3); exit codes in phase 5 |
| The git layer reads by commit id; names are read only as an exact ref | gix's revspec parser tries hex prefixes and describe output before refs, where git reads refs first (Phase 03.1, 2026-11-03); the reftable backstop inside `resolve` was retired with it (owner, 2026-11-03) | ✓ Good (Phase 03.1); exact `refs/heads/<branch>` reads in Phases 4 and 8 |
| Refs, ref listings, config and the manifest blob are read through the `git` binary; gix reads objects by id only | gix's ref and config reads needed parity code that kept diverging from git; the replace-ref refusal now guards gix object reads (owner pivot 2026-11-17, D-24..D-26) | ✓ Good (Phase 4: at most 4 batched git children per resolve) |
| PR branches are cut with no upstream | The oracle's tracking of `<base>/develop` is an accident of `git branch -f` that breaks pull/push on the PR branch (owner, 2026-10-26) | — Pending (Phase 9) |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check: still the right priority?
3. Audit Out of Scope: reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-12-22 after Phase 12*
