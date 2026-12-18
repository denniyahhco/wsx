# Phase 12: Workspace initialization - Research

**Researched:** 2026-12-18
**Domain:** Rust CLI (`wsx init`): read-only divergence preview, manifest proposal, one-path commit through the git binary, locked local-config write
**Confidence:** HIGH for codebase reuse and git behavior (read in source or reproduced on git 2.56.1 this session); MEDIUM for the preset list (derived from four live workspaces and the oracle lists; the final list is Claude's discretion)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
### Command surface: preview and apply
- **D-01:** `wsx init` with no apply flag is the preview. `--dry-run` is accepted and means the same
  thing explicitly. `--apply` is the only way to write. `--apply` with `--dry-run` is a usage
  error (exit 2). The preview writes nothing at all: no ref, config, index, working file, lock or
  temporary worktree. — **Reversibility:** costly — the flag names become part of the CLI and the
  `--json` contract devflow drives; nothing is released yet, so renaming before Phase 14 is cheap.
- **D-02:** Settings come from flags `--workspace <branch>`, `--base-ref <branch>`,
  `--base-remote <remote>`, `--push-remote <remote>`. Without a flag, init uses the existing
  resolution rules unchanged: an already-set local `wsx.*` key, else CONF-05 inference
  (the only `workspace/*` or `personal/*` branch), CONF-03's integration chain and CONF-04's
  `origin` defaults. The preview shows each of the four settings with its source
  (`flag`, `config`, `inferred`, `default`). Zero or several workspace candidates stop the run
  with the existing `workspace_candidates`/`not_configured` error (exit 3) listing them and
  naming `--workspace`. gsd-core needs `--workspace personal/workspace` because
  `personal/workspace-backup` also qualifies.
- **D-03:** `--base-ref` must be a bare branch name. When the value starts with `<remote>/` for a
  configured remote, and `<remote>/<value>` does not exist while `<remote>/<rest>` does, init
  refuses with a usage error that suggests the bare name. Other values keep the model's literal
  meaning (an `origin/develop` branch is a branch literally named that).
- **D-04:** The comparison target is the same integration ref `wsx check` reads. Init never
  fetches; the preview says which ref and commit it compared and, when the remote-tracking ref is
  missing, fails with the existing `base_ref_missing`/`no_integration_branch` errors.

### Classification
- **D-05:** The difference set is exactly what `wsx check` would judge for this workspace and
  integration pair, computed by the same code (`check::unclassified_additions` and the modified
  and deleted shared-file logic), so a manifest init accepts is one `wsx check` passes.
  Built-in personal paths (`.wsx.conf`, the worktree directory) need no entry.
- **D-06:** An added path is classified `only`; a modified or deleted shared path is classified
  `modified`. `--only <path>` and `--modified <path>` (repeatable) declare entries; each value is
  normalized and encoded through the existing `normalize_path`/`encode_path`, and the final
  manifest bytes must re-parse through `manifest::parse` to the same entries before any write.
- **D-07:** Safety rule: an `only` entry (from a flag, a preset or an edited proposal) may not cover
  any path that exists on the integration branch. Such a declaration is refused with the paths it
  would hide, because declaring a shared file personal would drop it from every PR. A `modified`
  entry must name a path that exists on the integration branch.
- **D-08:** Every declaration must cover at least one path in the difference set; an entry that
  covers nothing, an entry redundant with another, or an `only`/`modified` overlap is refused
  as an invalid declaration, matching `wsx check`'s stale and redundant rules (Phase 5 D-05).
- **D-09:** Presets are opt-in and only ever propose `only` entries: `--preset agents` for agent
  directories and root agent instruction files, `--preset gsd` for `.planning` and the top-level
  `.gsd*` names. A preset entry is proposed only for names present in the difference set and
  absent from the integration branch (D-07); `.gsd*` expands to one literal entry per matching
  top-level name, because the manifest has no globs. Presets match path names only and never
  read file contents, so IF-02 holds. The exact agents list is fixed in code and documented in
  `docs/init.md`; research derives it from the gsd-core, gsd-pi, devflow and wsx workspaces.
  — **Reversibility:** costly — preset names and contents are scripted by callers once released.
- **D-10:** Edited proposal: `--manifest <file>` reads a complete proposed manifest (the preview's
  proposal, saved and edited by the user; `--json` carries the proposal bytes and the human
  preview prints them). It is mutually exclusive with `--only`, `--modified` and `--preset`
  (usage error), so there are no merge rules. The file is parsed with `manifest::parse`, any
  `shared` line is refused (INIT-02: init emits no `shared` lines), and D-05..D-08 apply.
  Init never opens an editor or prompts.
- **D-11:** Unclassified paths or any invalid declaration block all writes. The preview still
  reports the full picture (every unclassified path, every invalid declaration with its reason)
  instead of stopping at the first problem.

### Apply: revalidation and write order
- **D-12:** `--apply` recomputes the whole preview from scratch (settings, integration commit,
  difference set, classification, manifest bytes) and refuses on any problem. There is no saved
  preview state to go stale. The workspace tip read during revalidation is the expected old value
  of the ref update, so a concurrent change to the workspace branch makes the apply refuse
  instead of committing on top of something it did not check.
- **D-13:** Write order is manifest commit first, then config. Setting `wsx.sourceBranch` before the
  manifest exists would make the repo configured with a missing manifest, which fails closed
  everywhere (CONF-07). The config write reuses the Phase 11 pattern in `Repo::register_hooks`
  (exclusive `config.lock`, candidate copy edited with `git config --file <candidate>
  --no-includes`, rename while holding the lock). A key already set to the same value is left
  alone; a key set to a different value refuses before anything is written, naming the key,
  its value, scope and origin.
- **D-14:** The commit goes through the `git` binary so hooks and signing apply. When the
  workspace branch is checked out in a worktree, init writes `.wsx.conf` there and commits only
  that path, leaving every other staged and working change as it was; an existing `.wsx.conf`
  in that worktree (tracked, untracked or ignored) refuses. When the branch is not checked out,
  init commits in a temporary worktree, as `wsx cut` does, and removes it. A branch checked out
  in more than one worktree keeps the existing refusal. Research validates the exact git
  invocation that preserves the index (for example add plus `commit --only`) and how a hook
  that changes or rejects the commit is reported. The commit message is fixed and documented.
- **D-15:** Idempotence. If the workspace tip already has `.wsx.conf`, init never writes the
  manifest. If that manifest parses and all four keys already match, init reports
  `already_initialized` and exits 0 with no writes. If it parses and some keys are unset (for
  example an apply interrupted after the commit), `--apply` writes only the missing keys under
  D-13's rules and says so. An unparsable existing manifest (including a Python 0.1.0
  copy-sync `.wsx.conf`) refuses and points to `.planning/LEGACY-WSX.md`'s published
  counterpart in docs. Init never creates a second commit for the same manifest.

### Output contract
- **D-16:** New `docs/json/init.v1.schema.json`, joined to the IF-01 contract test, plus
  `docs/init.md` and rows in `docs/exit-codes.md`. Exit codes: preview fully classified 0;
  preview with unclassified paths or invalid declarations 1 (outcome names it); apply success,
  missing-keys completion and `already_initialized` 0; apply refusal 1 with a `refusal.kind`
  (unclassified paths, invalid declaration, existing manifest invalid, config conflict, locked
  config, workspace moved); bad flags 2; existing classes 3-6 unchanged.
- **D-17:** The preview output (human and JSON) lists the four settings with sources, the
  integration ref and commit compared, every differing path with its status (added, modified,
  deleted) and classification or `unclassified`, the proposed manifest bytes, and the next
  command to run. Paths are shown with the existing `shell_path` quoting.

### Verification (INIT-04)
- **D-18:** Read-only previews of the gsd-core and gsd-pi personal workspaces are recorded as
  phase evidence under `.planning/phases/12-workspace-initialization/` (workspace-only, never in a
  PR), each with before and after snapshots of refs (`git for-each-ref`), local config, the index
  (`git ls-files -s` plus the index file checksum) and working files (`git status --porcelain=v2
  --ignored --untracked-files=all`), and the exact flags used (gsd-core: `--workspace
  personal/workspace --base-remote upstream --base-ref next --push-remote origin`; gsd-pi:
  integration `origin/main`). The snapshots must be identical. The evidence never goes into
  tracked test fixtures.
- **D-19:** The disposable-repository checks are named Rust tests in the harness: fixtures shaped
  like gsd-core (fork layout) and gsd-pi, a preview with no changes, an apply, then `wsx check`
  passing, `wsx install-hooks`, a refused push of a personal path and an allowed clean push to a
  local bare remote. Each refusal has an active control where the opposite outcome is shown.
  Idempotence, the concurrent-move refusal, the config conflict and the preserved staged and
  working changes each get their own test with a failing control.

### Process steps and multi-rule decisions
- **D-20 [informational]:** The pending todo "Re-verify Phases 1-3 and 03.1 before milestone audit"
  scored 0.9 on keyword match but is a milestone-audit task the owner deferred to after the last
  phase that touches shared files. [auto] Reviewed, not folded: folding it would add scope to
  Phase 12.

### Claude's Discretion
- Exact agents preset list (within D-09's rules), the commit message text, the human report
  layout, schema field names, temporary worktree naming, and the module split (likely
  `src/init/` beside `src/check/`).

### Deferred Ideas (OUT OF SCOPE)
- Fetching before the preview: init stays offline; the user runs `git fetch` (or `wsx sync`) first.
- Running `wsx install-hooks` from init: kept separate; init's next-step text names it.
- Writing `shared` entries or seeding them: forbidden by Phase 10 D-11.
- Converting Python 0.1.0 manifests: out of scope (owner, 2026-12-18).

### Reviewed Todos (not folded)
- Re-verify Phases 1-3 and 03.1 before milestone audit — milestone-audit work, deferred by the owner
  to after the last phase that edits shared files (D-20).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| INIT-01 | In a repository without a manifest, `wsx init` defaults to a read-only preview. `--dry-run` lists every difference between the selected workspace and integration branches and shows the proposed manifest and branch and remote settings. | Settings resolver without a manifest (Pattern 1), `Repo::tree_diff` from the integration tip (Pattern 2), read-only guarantees and the `--no-optional-locks` snapshot rule (Pitfall 3), expected previews for gsd-core and gsd-pi (§INIT-04 evidence) |
| INIT-02 | Classify paths with `--only`, `--modified`, an edited proposal, or opt-in presets (`--preset agents` for agent directories and `--preset gsd` for `.planning` and `.gsd*`). Emit no `shared` lines. Round-trip paths through the existing manifest encoder and parser. Unclassified paths or invalid declarations prevent all writes. | Candidate-model judgement through `check::evaluate` (Pattern 2), preset list (§D-09 derivation), repeatable value flags (Challenge C1), IF-02 scan conflict (Challenge C2), 64 KiB limit (Pitfall 6) |
| INIT-03 | Only explicit apply may commit a new `.wsx.conf` on the workspace branch and set `wsx.sourceBranch`, bare `wsx.baseRef`, `wsx.baseRemote` and `wsx.pushRemote`. Revalidate inputs before writing. Preserve existing manifests and unrelated staged or working changes. Repeating initialization must never overwrite a manifest or duplicate the commit. | Verified git invocations (Patterns 3 and 4, Code Examples), hook rewrite/reject handling (Pitfall 1), config writer generalised from `register_hooks` (Pattern 5) |
| INIT-04 | Record expected read-only previews for the gsd-core and gsd-pi personal workspaces. Verify no changes to refs, config, index or working files. In disposable repositories verify that the committed manifest works with `wsx check` and the guards, including a refused personal-path push and an allowed clean push. | Evidence procedure and expected outcomes (§INIT-04 evidence), harness fixture gap (Wave 0), test map (Validation Architecture) |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

From `/var/home/denniyahh/Github/wsx/CLAUDE.md` (project) and `AGENTS.md` (workspace branch only):

- The Python 0.1.0 (`bin/wsx`, `tests/sandbox.sh`) is frozen: read for reference only, never change it.
- One binary crate `wsx`, edition 2024, no library crate. `rust-toolchain.toml` pins rustc (1.99.1). Tool versions live only in `scripts/install-tools.sh`.
- Gate for every change: `scripts/check.sh all` (fmt, clippy, test). `deps` is separate; adding a dependency needs a justification and a clean `scripts/check.sh deps`.
- Run one test with `scripts/check.sh test -E 'test(=module::name)'` (`--no-tests=fail` is always set); one test per command chained with `&&`, never `test(=a) | test(=b)`.
- For a shipping-evidence validator, mutate individual fields in a passing fixture so each recorded input independently affects the verdict.
- zsh has no `PIPESTATUS`; run gate commands under bash and capture the exit of the command that matters.
- Prefer a named Rust test to any shell pipeline.
- `std::env::set_var`/`remove_var` are banned by `clippy.toml`; scope environment with `Command::env`.
- Never run `cargo init` or `cargo new`.
- Never `include.path` the tracked `.gitconfig`.
- The container mounts the checkout read-only and builds into a volume over `target/`: any test that writes uses a scratch directory (harness fixtures already live under `CARGO_TARGET_TMPDIR`).
- Do not make the tool interactive (it never prompts). Do not resolve a conflict on the user's behalf.
- CONTRIBUTING design constraints: history changes go through the `git` binary (gix only reads); never write shared branches, never push; never prompt; Linux and Git 2.55+.
- AGENTS.md (workspace only): new ignore lines go at the top of `.gitignore`; scripts that must reach develop never go under `scripts/workspace/`; commit subjects carry the phase scope `type(12-MM): ...`.

## Summary

Almost everything `wsx init` needs already exists; the work is composition plus four small generalisations. The difference set and the judgement come from `src/check/mod.rs`: build a candidate `Model` whose `manifest` is the parse of the proposed bytes, then call the same `check::evaluate` (plus a `pub(crate)` `carried_only_paths`) that `wsx check` calls, so "init accepts" and "check passes" are one function. The settings side needs one new model entry point, because `model::build` refuses a missing manifest and reads only config: init needs the same resolution with flag overrides and with `RootEntry::Absent` accepted. The write side reuses the cut's temporary-worktree and ref-transaction code for a branch that is not checked out, plain `git add` + `git commit --only` for a checked-out branch (verified to keep every other staged and unstaged change), and the Phase 11 locked candidate-and-rename config publication, generalised from the four hook records to the four `wsx.*` keys.

Four findings change the plan. (1) The CLI grammar refuses a repeated value flag (`src/cli/mod.rs:194-196`), so repeatable `--only`/`--modified`/`--preset` need a new `CommandSpec` field and contract-test updates. (2) The IF-02 source scan trips on any `src/` literal equal to `.claude` or `.codex` (`tests/if02_scan.rs:101`, test `component_match_is_exact`), so the agents preset cannot name those two directories without an operator decision; none of the four inspected workspaces commits either, so the recommended list leaves them out. (3) gsd-core's `personal/workspace` is 1262 commits behind `upstream/next` and differs on 3338 paths, so its expected preview is a not-ready preview (exit 1) whatever is declared, and `wsx sync` cannot fix that before init because sync needs a manifest. (4) A pre-commit hook can change what `git commit --only` records and leaves the index in a mixed state (reproduced), so apply must verify the new commit (parent, exact one-path diff, blob bytes) the way sync's `verified_merge` does, and never write config after a commit it did not verify.

**Primary recommendation:** Build `src/init/` as: settings resolution (new `model::resolve_init`) -> `tree_diff` -> proposal from flags/presets/`--manifest` -> `encode_path` -> `manifest::parse` round trip -> `check::evaluate` on a candidate model -> init-only declaration rules -> report; apply recomputes all of it, commits through the git binary with post-commit verification, then writes config through a generalised locked writer.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Flag parsing, `--apply`/`--dry-run` exclusion, repeatable flags | CLI (`src/cli`) | — | Grammar and usage errors (exit 2) live in `parse`/`run_*`; mutual exclusion follows cut's `UsageProblem` pattern |
| Settings resolution with sources (flag/config/inferred/default) | Model (`src/model`) | Git config read (`src/git/config.rs`) | Must reuse the exact CONF-03..05 rules; only the model owns them |
| Difference set and judgement | Check (`src/check`) | Git reads (`tree_diff`, `lookup_paths`) | D-05: one function decides for both commands |
| Proposal, presets, `--manifest` intake, init-only declaration rules | Init (`src/init`, new) | Manifest grammar (`src/model/manifest.rs`) | New command logic; grammar stays the single encoder/parser |
| Manifest commit (checked-out or temp worktree) | Git layer (`src/git`) | Init orchestrates | History changes go through the `git` binary (design constraint 1) |
| Ref publication with expected old value | Git layer (`src/git/transaction.rs`) | — | Existing `prepare_ref_transaction` gives the D-12 expected-old guarantee |
| Local config write under `config.lock` | Git layer (`src/git/config.rs`) | — | Phase 11 lock/candidate/rename code is there; generalise, don't copy |
| JSON/human report, exit codes | Init report module + `src/exit.rs` + `docs/` | Contract test | IF-01 |

## Standard Stack

No new crate. Every capability is in the existing tree [VERIFIED: Cargo.toml read this session; dependencies are `gix` =0.90.0 and `rustix` 1.1.5, dev-deps include `tempfile` and proptest].

### Core (existing modules to reuse)
| Module / item | Location | Purpose in init |
|---------------|----------|-----------------|
| `manifest::parse`, `normalize_path`, `encode_path`, `covers`, `EntryKind` | `src/model/manifest.rs` | Path intake, line encoding, round trip (INIT-02) |
| `check::evaluate`, `unclassified_additions` (already `pub(crate)`), `carried_only_paths` (private: make `pub(crate)`) | `src/check/mod.rs:157,228,269` | D-05 judgement |
| `Repo::tree_diff` | `src/git/reads.rs:136` | Difference set, `--no-renames` semantics |
| `Repo::lookup_paths` | `src/git/trees.rs:105` | D-07 "exists on integration" lookups, NUL-framed, never a pathspec |
| `Repo::read_tips` / `RootEntry` | `src/git/objects.rs:274`, `:25-33` | Workspace tip, manifest presence, integration tip in one batch |
| `model` keys, `candidates`, `remote`, `integration`, `single`, `worktree_dir` | `src/model/mod.rs` | Settings resolution (private fns: expose through one new entry point) |
| `sync::sole_holder_of` (`pub(crate)`) | `src/sync/mod.rs:666-685` | Which worktree holds the workspace branch; `checked_out_twice` refusal |
| `Repo::pending_operation` | `src/git/worktrees.rs:317` | Refuse apply while a merge/rebase/cherry-pick is in progress in the holder |
| `Repo::worktree_add_detached`, `worktree_remove_replay`, cut's `TempWorktree` | `src/git/worktrees.rs:125-171`, `src/cut/mod.rs:1495-1569` | Temp worktree for a branch not checked out |
| `Repo::prepare_ref_transaction`, `RefUpdate::Update` | `src/git/transaction.rs` | Expected-old publication of the new tip |
| `OwnedLock`, `Candidate`, `lock_target`, `common_dir` | `src/git/config.rs:823-995` | D-13 config write |
| `git::shell_path`, `shell_word` | `src/git/quote.rs:54,82` | D-17 path display and next-command text |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `git add` + `git commit --only -- .wsx.conf` in the holder | `git commit-tree` + `update-ref` | Skips hooks entirely; rejected by D-14 and the discussion log |
| Detached temp worktree + ref transaction | Temp worktree attached to the branch, `git commit` moves it | No atomic expected-old check (D-12); recommended against |
| Generalising `register_hooks`' internals | A second copy of lock/candidate code | Duplicated security-sensitive code; recommended against |

**Installation:** none.

## Package Legitimacy Audit

This phase installs no external package. No registry check was run because there is nothing to check.

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Decisions research challenges

Each item is a decision that cannot hold exactly as written, or that needs a mechanism the decision did not name. None was changed silently; the planner should carry each forward as stated and route C2 and C4 to the operator.

**C1. D-06/D-09 repeatable flags vs the CLI grammar.** `parse` refuses a value flag given twice [VERIFIED: src/cli/mod.rs:194-196]:
```rust
if values.iter().any(|(seen, _)| *seen == flag) {
    return Err(refused(format!("{flag} is given more than once")));
}
```
and the module doc states "each of the command's own flags at most once" [VERIFIED: src/cli/mod.rs:6-7]. It also refuses a value that starts with `-` [VERIFIED: src/cli/mod.rs:197-200: `.filter(|value| !value.as_bytes().starts_with(b"-"))`]. Plan a `repeatable_value_flags` (or a per-flag repeatable marker) in `CommandSpec` (`src/cli/commands.rs`), keep "at most once" for every existing command, and update the contract tests that iterate `COMMANDS` (the exhaustive `match spec.id` at `tests/harness/contract.rs:9120` and `:9648` will not compile without `CommandId::Init` cases, and `SCHEMA_PINS` at `:9905` needs an `init` v1 pin). A path that starts with `-` can only be declared through `--manifest`; document that in `docs/init.md`.

**C2. D-09 agents preset vs the IF-02 source scan (operator decision).** The scan flags any `src/` literal whose value holds `.claude` or `.codex` as a whole path component, consts included, with no allowlist [VERIFIED: tests/if02_scan.rs:93-101, quoted below; test `component_match_is_exact` at :620-631 asserts `".claude"` is one finding]:
```rust
const NAMED: [&str; 4] = [
    "ROADMAP.md",
    "STATE.md",
    ".planning/config.json",
    "devflow.toml",
];
const COMPONENTS: [&str; 2] = [".claude", ".codex"];
```
So a preset list in source cannot contain `.claude` or `.codex`. Building the string at run time to slip past the scan is an evasion of IF-02's enforcement and must not be planned. Recommendation [auto-eligible, reversible before release]: ship the agents preset without `.claude` and `.codex`; neither is committed in any of the four inspected workspaces (§D-09 derivation), so nothing observed is lost, and users declare them with `--only`. Adding them later needs an operator ruling on an IF-02 allowlist (the scan's doc says the 2026-11-15 agent-hook exception "is not built until its scope is decided"). `.planning` alone is allowed ("`.planning` alone is manifest path data to wsx (D-14), not a finding") [VERIFIED: tests/if02_scan.rs:15-16]. `devflow.toml` is a NAMED finding, so no preset or code literal may name it either.

**C3. D-05 "a manifest init accepts is one `wsx check` passes" has two gaps.** (a) `check::run` also reports `hook_not_executable` from `core.hooksPath` (DIV-03) [VERIFIED: src/check/mod.rs:123-150, `check_hooks` at :190]; that problem does not depend on the manifest, so init cannot guarantee it. Init should either run `check_hooks` and show its problems as non-blocking information, or the docs should say the guarantee covers the divergence groups only. (b) `check` judges only exact duplicates and built-in redundancy; it does not flag nested same-kind entries (`only a` with `only a/b`) or an `only` entry covering nothing, and `manifest::parse` accepts both ("Entries of one kind never overlap, so duplicates and nesting pass") [VERIFIED: src/model/manifest.rs overlap doc]. D-08's "redundant with another" and "covers nothing" are therefore stricter than check, not "matching" it. That is fine for a generator, but an edited `--manifest` that `wsx check` would accept can be refused by init; the docs must say so.

**C4. D-18 gsd-core expected preview is a not-ready preview, and the deferred "`wsx sync` first" advice cannot work before init (operator awareness).** Read-only probes this session [VERIFIED: git rev-list/merge-base/diff in ~/Github/gsd-core]: `upstream/next` is not an ancestor of `personal/workspace`; the workspace is 1262 commits behind and 156 ahead; the tip-to-tip diff has 3338 paths, most of them upstream's own changes (`tests` alone: 150 A, 554 M, 760 D). Declaring personal paths cannot make that preview pass. `wsx sync` resolves the model first and `RepoModel::require` turns a missing manifest into `not_configured` [VERIFIED: src/sync/mod.rs:250; src/model/mod.rs:170-186], so the user must merge the integration ref into the workspace branch with plain `git merge` before init. Recommendation: the preview carries check's `integration_merged` signal and, when false, names the plain-git merge as the next step; the INIT-04 evidence records gsd-core's preview as exit 1 with that guidance (still a valid read-only record). Whether to merge gsd-core's workspace before Phase 15 is the operator's call.

**C5. D-07 for `modified` is weaker than check's own rule.** check declares a modified or deleted path only by a `modified` entry *equal* to it [VERIFIED: src/check/mod.rs:356-362 `declared_modified`: `entry.kind == EntryKind::Modified && entry.path == path`], so `modified docs` covering `docs/a` declares nothing and leaves `docs/a` `undeclared_modified`. "A `modified` entry must name a path that exists on the integration branch" admits such a directory entry. Plan the init rule as: each `modified` entry must equal the path of a Modified, TypeChanged or Deleted change. That implies D-07's rule and matches check.

**C6. D-14 needs an operation-in-progress refusal and a post-commit verification the decision does not list.** `git commit` with a pathspec refuses during a merge (reproduced: `fatal: cannot do a partial commit during a merge.`, exit 128). A pre-commit hook that rewrites `.wsx.conf` or stages another file is honoured by `--only` and leaves the real index mixed (reproduced, Pitfall 1). Apply must refuse when `pending_operation` finds one in the holder, and must verify the commit before writing config.

**C7. D-15 points to "`.planning/LEGACY-WSX.md`'s published counterpart in docs", which does not exist.** `docs/` holds `cut.md exit-codes.md guard.md json sync.md worktree.md` [VERIFIED: ls docs]; README has only a "### Python 0.1.0" section (README.md:257). `.planning/` never reaches a PR, so the plan needs a task that publishes the checklist (for example `docs/legacy-wsx.md`, or a section of `docs/init.md`) and points the refusal there.

## Architecture Patterns

### System Architecture Diagram

```
argv ──> cli::parse (repeatable --only/--modified/--preset, --manifest, --workspace,
          --base-ref, --base-remote, --push-remote, --apply | --dry-run, --json)
            │  usage error ─────────────────────────────────────────────> exit 2
            v
  model::resolve_init(overrides)        reads: config (1 child), ref listing (1 child),
            │                                  read_tips batch (tip, .wsx.conf entry, integration tip)
            ├─ zero/several candidates ─> workspace_candidates (exit 3)
            ├─ config/ref errors ───────> existing kinds (exit 4/5/6)
            v
  .wsx.conf at workspace tip?
            ├─ Blob that parses ──> keys all match? ─ yes ─> already_initialized (exit 0)
            │                          └ no ─> preview: keys to write / --apply: write missing keys only
            ├─ Blob that does not parse / NotABlob ─> refuse: existing_manifest_invalid (-> docs legacy page)
            v Absent
  tree_diff(integration tip -> workspace tip)            (same call check::run makes)
            v
  proposal = --manifest file | (--only + --modified + presets)   (mutually exclusive)
            v
  normalize_path -> encode_path -> bytes -> manifest::parse(bytes) == entries ?  (INIT-02 round trip)
            v
  candidate Model{manifest} ─> check::evaluate(model, changes, carried_only_paths)
            v                  + init-only rules (D-07, D-08, C5, no shared lines)
  report: settings+sources, integration ref+commit, every path+status+classification,
          proposed bytes, invalid declarations, next command
            ├─ preview ──> exit 0 (ready) / 1 (unclassified or invalid)
            v --apply (recompute everything above from scratch)
  holder = sole_holder_of(workspace ref)
     ├─ checked out in W: pending_operation(W)? refuse │ W/.wsx.conf or index entry? refuse
     │     write file (O_EXCL) -> git add -f -> git commit --only -m MSG -- .wsx.conf (hooks on)
     │     fail: undo own add + file if branch unmoved; report hook stderr
     └─ not checked out: temp worktree (detached at T, checkout hooks silenced)
           write -> git add -f -> git commit (hooks on) -> N
           prepare_ref_transaction(Update ws N old T) -> holder re-check -> commit txn
            v
  verify N: parents == [T], tree_diff(T,N) == [Added .wsx.conf], N:.wsx.conf == bytes
            ├─ mismatch: report hook_changed_commit, write no config
            v
  locked config write of the four keys (absent -> write; equal -> keep; other -> conflict)
            v
  report applied (exit 0) / refusal.kind (exit 1)
```

### Recommended Project Structure
```
src/init/
├── mod.rs        # run(): resolve -> diff -> propose -> judge -> (apply); Request/Report types
├── propose.rs    # flags/presets/--manifest -> entries; encode + parse round trip; init-only rules
├── presets.rs    # AGENTS and GSD name lists (no .claude/.codex literal, see C2)
├── apply.rs      # holder vs temp-worktree commit, verification, ref transaction
└── report.rs     # human + JSON (init.v1), mirroring src/check/report.rs
src/model/mod.rs  # + resolve_init(repo, git, &Overrides) -> InitSettings (no manifest required)
src/git/config.rs # + generalised locked key writer (shares OwnedLock/Candidate with register_hooks)
src/cli/{mod.rs,commands.rs}  # CommandId::Init, repeatable value flags
docs/init.md, docs/json/init.v1.schema.json, docs/exit-codes.md rows, docs/json/README.md row
tests/harness/init.rs (new scenario module, registered in harness_modules!)
```

### Pattern 1: Settings resolution without a manifest
**What:** `model::build` returns `ManifestMissing` when `.wsx.conf` is absent [VERIFIED: src/model/mod.rs:880-882: `RootEntry::Absent => return Err(Error::ManifestMissing { branch })`], and every input comes from config. Add one entry point that takes overrides and returns the four settings, each with its source, plus the workspace tip, integration, worktree dir and the `RootEntry` at the tip.
**How:** keep the private helpers and their error kinds: `single` (repeated/empty keys), `remote` (named remote must be defined, else `origin` if defined), `integration` (baseRef alone, else the chain), `candidates` (excluding `refs/wsx/new/` and `refs/wsx/cut/` records), `worktree_dir`, `refuse_replace_refs` before `read_tips`. The override layer replaces the config value for that key before the same validation runs, so a `--base-remote` naming an undefined remote is the existing `no_such_remote`.
**In-repo values** [VERIFIED: src/model/mod.rs:22-46, 693, 1040]:
```rust
pub const SOURCE_BRANCH: &str = "wsx.sourceBranch";
pub const BASE_REMOTE: &str = "wsx.baseRemote";
pub const PUSH_REMOTE: &str = "wsx.pushRemote";
pub const BASE_REF: &str = "wsx.baseRef";
pub const DEFAULT_REMOTE: &[u8] = b"origin";
pub const WORKTREE_DIR: &str = "wsx.worktreeDir";
pub const DEFAULT_WORKTREE_DIR: &[u8] = b".worktrees";
pub const MANIFEST_NAME: &[u8] = b".wsx.conf";
const CANDIDATE_PREFIXES: [&[u8]; 2] = [b"refs/heads/workspace/", b"refs/heads/personal/"];
const CHAIN: [&[u8]; 2] = [b"develop", b"next"];
```
**Sources for D-02's display:** `flag` when an override was given; `config` when `single` returned a value; `inferred` for the workspace branch from `candidates` and for an integration branch from the chain or `<remote>/HEAD`; `default` for a remote that fell back to `origin`. When the integration comes from `<remote>/HEAD` the bare name written to `wsx.baseRef` is `Integration.branch` (the target's suffix) [VERIFIED: src/model/mod.rs:1169-1178].
**D-03 check:** only for the `--base-ref` flag value: if it starts with `<r>/` for a remote `r` the config defines, `refs/remotes/<base>/<value>` is absent and `refs/remotes/<base>/<rest>` exists, refuse with a usage error suggesting `<rest>`. Read both by exact name through the existing listing, never DWIM.

### Pattern 2: Judge the proposal with check's own code (D-05)
**What:** construct `Model { manifest: parse(&proposed_bytes)?, .. }` from the resolved settings and call `check::evaluate(&model, &changes, &carried)`, where `changes = repo.tree_diff(&integration.tip, &workspace_tip)?` (the call `check::run` makes at src/check/mod.rs:128) and `carried` is `carried_only_paths` made `pub(crate)`. Every `undeclared_*` problem is an unclassified path; `stale_only`, `stale_modified`, `redundant_builtin` are invalid declarations.
**Problem kind names** [VERIFIED: src/check/mod.rs:89-99]: `undeclared_added`, `undeclared_modified`, `undeclared_deleted`, `stale_only`, `stale_modified`, `redundant_builtin`, `hook_not_executable`.
**D-07 answer (how check treats an `only` entry covering a path on the integration branch):** check looks up each `only` entry's own path in the integration tip's tree "as any entry type" and reports `stale_only` when found [VERIFIED: src/check/mod.rs:157-182 `carried_only_paths`; :311-345 `judge_entry`]. Since `covers(entry, p)` holds only for `p == entry` or `p` under `entry/` [VERIFIED: src/model/manifest.rs `covers`], an `only` entry covers some integration path exactly when its own path exists there as a blob, tree or gitlink, so "refuse an `only` that covers an integration path" is precisely check's `stale_only`. No new lookup is needed: report `stale_only` problems as D-07 refusals with the entry path. The extra D-07 detail "with the paths it would hide" needs a listing of the integration tree under that path (`Repo::list_tree` on the integration tip, filtered by `covers`), bounded for display.
**Init-only rules on top (D-08, C5):** refuse an exact duplicate, a same-kind entry covered by another entry of its kind, an `only` entry that covers no Added change, a `modified` entry not equal to a Modified/TypeChanged/Deleted change path, and any `shared` line. `only`/`modified` overlap is already refused by `manifest::parse` (`Problem::Overlap`), so the round trip catches it.
**Proposal defaults:** there is no automatic classification. The discussion log rejected "Auto-classify everything as `only`"; paths are classified only by flags, presets or `--manifest`.

### Pattern 3: Commit in the worktree that holds the branch (verified)
`git add` then `git commit --only -- .wsx.conf` commits only that path and keeps every other staged and unstaged change. Reproduced on git 2.56.1: with `a` staged and `b` modified, the commit contained only `.wsx.conf`; afterwards `git diff --cached` showed `M a` and `git diff` showed `M b` [VERIFIED: experiment, git 2.56.1]. Git's own docs: with a pathspec git "commit[s] the contents of the files that match the pathspec without recording the changes already added to the index" and other staged changes are "still staged and merely held back" [CITED: git-scm.com/docs/git-commit]. `git commit --only` on an untracked path fails with "pathspec '.wsx.conf' did not match any file(s) known to git", so the `git add` (or `git add -N`) step is required [VERIFIED: experiment].

### Pattern 4: Commit in a temporary worktree and publish with an expected old value
For a branch no worktree holds: add a detached worktree at the revalidated tip T under the common dir (cut uses `common_dir().join("wsx/cut")` [VERIFIED: src/cut/mod.rs:1348-1350]; use a sibling such as `wsx/init`, Claude's discretion), with the checkout's hooks silenced exactly as cut does (`worktree_add_detached` runs through `replay_child`, whose config is quoted below), write the file, `git add -f`, `git commit` with hooks enabled (a plain `git.run`, not `replay_child`), read N, verify, then publish `RefUpdate::Update { name: refs/heads/<ws>, new: N, old: T }` through `prepare_ref_transaction`. Reproduced: `update-ref` with a wrong old value fails with "cannot lock ref ... is at <T> but expected <X>" and exit 128; the `--stdin` transaction with the right old value moves the branch [VERIFIED: experiment]. Between `prepare` and `commit`, re-run `sole_holder_of` and abort if the branch became checked out (the same gap cut closes at src/cut/mod.rs:839-845).
**Replay hook silencing used for the checkout and removal only** [VERIFIED: src/git/replay.rs:430-436]:
```rust
const REPLAY_HOOK_CONFIG: &[(&str, &str)] = &[
    ("core.hooksPath", "/dev/null"),
    ("hook.post-checkout.enabled", "false"),
    ("hook.post-index-change.enabled", "false"),
    ("hook.prepare-commit-msg.enabled", "false"),
    ("hook.post-commit.enabled", "false"),
];
```
The commit itself must not use this config (D-14: hooks and signing apply). In a detached worktree wsx's own pre-commit guard prints "HEAD is detached, so no branch rule applies" and allows [VERIFIED: src/guard/pre_commit.rs:246].

### Pattern 5: Locked config write (generalise Phase 11)
`Git::register_hooks` creates `<config>.lock` exclusively, classifies records with one `git config -z --show-scope --show-origin --get-regexp` read, copies the config into an owner-only candidate, edits it with `git config --file <candidate> --no-includes`, and renames it onto the target while holding the lock [VERIFIED: src/git/config.rs:533-585, 720-769, 860-995]. Extract the lock/candidate/publish core so both installers share it; add a classifier for the four `wsx.*` keys. git matches `--get-regexp` against canonical lowercase names; `^wsx\.(sourcebranch|baseref|baseremote|pushremote)$` returned `local|file:.git/config|wsx.sourcebranch` for a key written `wsx.sourceBranch` [VERIFIED: experiment]. Classify: own-file local single value equal -> keep; absent -> write; own-file different, repeated, empty or valueless -> conflict naming key, value, scope and origin; existing lock -> `locked` refusal with nothing written. The model reads `wsx.*` only from scope `local` in the repository's own file [VERIFIED: src/git/config.rs:81-86 doc of `read_config`]; a value in another scope does not configure the repo, so treat it as a conflict (as Phase 11's `OtherOrigin` does) rather than silently shadowing it [ASSUMED: recommendation].

### Anti-Patterns to Avoid
- **Reading HEAD, the index or the working tree for the judgement:** check reads only objects (D-02 of Phase 5); init's preview must too. The worktree is touched only by apply in the holder.
- **`git status` (or any command that refreshes the index) during preview:** it rewrites `.git/index` (Pitfall 3). Existence checks use `lstat` and `git ls-files`.
- **Passing user paths as pathspecs:** use `--literal-pathspecs` on every child that takes `.wsx.conf` as a path, and NUL-framed stdin for lookups (as `lookup_paths` does).
- **Undoing on the user's behalf after a hook changed the commit:** wsx never resets; report and stop (sync's `MergeUnverified` stance).
- **Copying cut's `TempWorktree` verbatim into `src/init`:** move it to a shared place (`src/git/worktrees.rs` or a small shared module) and use it from both.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Path quoting in `.wsx.conf` | Custom quoting | `manifest::encode_path` + `manifest::parse` round trip | Edge whitespace, C-quoting, non-UTF-8 already proven by proptest |
| Difference set | A new diff | `Repo::tree_diff` | Same `--no-renames` semantics check uses |
| Classification verdict | Init's own matcher | `check::evaluate` on a candidate model | D-05; one function for both commands |
| Integration/workspace resolution | Re-implementing the chain | A new entry point over the existing private helpers | Error kinds and messages ("Run wsx init.") already pinned by tests |
| Ref move with expected old | `git branch -f` / plain update-ref | `prepare_ref_transaction` + `RefUpdate::Update` | Atomic, locks held across the holder re-check |
| Config write | `git config --local` per key | The Phase 11 lock/candidate/rename core | Interleaving with native writers, partial writes, rollback |
| Temp worktree naming/locking/cleanup | New naming | cut's `TempWorktree` (pid-index names, owner lock, sweep) | Leftover handling already tested |
| Worktree holder detection | Parsing `.git/worktrees` | `Repo::worktree_list` + `sync::sole_holder_of` | Stale/prunable/rebasing holders handled |

**Key insight:** init's correctness claim is "what I accept, check accepts"; every bespoke matcher or diff breaks that claim silently.

## Common Pitfalls

### Pitfall 1: A pre-commit hook changes what `--only` commits
**What goes wrong:** A hook that edits `.wsx.conf` and `git add`s it, or stages another file, is honoured: reproduced, the commit recorded `A .wsx.conf` (with the hook's extra line) and `A z`, and afterwards the real index showed `.wsx.conf` modified against HEAD and `z` staged as deleted with `z` untracked in the worktree [VERIFIED: experiment, git 2.56.1].
**How to avoid:** after any exit 0, verify N: first-parent list exactly `[T]`, `tree_diff(T, N)` exactly one Added `.wsx.conf`, blob bytes equal to the validated bytes. On mismatch report a refusal (proposed kind `hook_changed_commit`) naming N and the differences, write no config, undo nothing.
**Warning signs:** a commit-msg hook appending a trailer is harmless (reproduced: message gained `Trailer: x`); only tree changes matter.

### Pitfall 2: A rejected commit leaves wsx's own staging behind
**What goes wrong:** pre-commit exits 1 -> `git commit` exits 1, branch unmoved, but `.wsx.conf` stays staged as `A` and in the worktree [VERIFIED: experiment]. A rerun then refuses on the existing file (D-14).
**How to avoid:** if the branch is still at T, undo only what wsx did: `git --literal-pathspecs reset -q -- .wsx.conf` (reproduced: index back to the user's own staging, `.wsx.conf` untracked) and remove the file only if its bytes still equal what wsx wrote. Report git's stderr (the hook's message) under a refusal kind (proposed `commit_failed`). If the branch moved, undo nothing.

### Pitfall 3: Snapshots and previews that write the index
**What goes wrong:** plain `git status` rewrites `.git/index` when stat data changed; reproduced: index checksum unchanged after `git --no-optional-locks status`, changed after plain `git status` [VERIFIED: experiment]. `--no-optional-locks` is "equivalent to setting the `GIT_OPTIONAL_LOCKS` to `0`" [CITED: git-scm.com/docs/git].
**How to avoid:** D-18 snapshots use `git --no-optional-locks` for `status`, and compare each worktree's own index file (`.git/index` and `.git/worktrees/<name>/index`). Preview code never runs `status`.

### Pitfall 4: Partial commit during an operation
**What goes wrong:** `fatal: cannot do a partial commit during a merge.` (exit 128) [VERIFIED: experiment]; the docs say the command "refuses to run when given pathnames" during merge resolution [CITED: git-scm.com/docs/git-commit].
**How to avoid:** refuse apply up front when `pending_operation(holder)` is `Some`, reusing sync's `operation_in_progress` wording. Do not refuse a merely dirty worktree (unlike sync): D-14 requires preserving those changes.

### Pitfall 5: An ignore rule matching `.wsx.conf`
**What goes wrong:** `git add -- .wsx.conf` exits 1 with "The following paths are ignored by one of your .gitignore files"; `git add -f` succeeds and the commit works [VERIFIED: experiment].
**How to avoid:** use `git add --force` only after confirming no `.wsx.conf` exists in the worktree (lstat, any file type, ignored included) and no index entry exists at or under it; record in the report that an ignore rule matched.

### Pitfall 6: Generated manifest over 64 KiB
**What goes wrong:** `parse` refuses a manifest over 65,536 bytes [VERIFIED: src/model/manifest.rs:22 `const MAX_MANIFEST_BYTES: usize = 65_536;`]. gsd-core-sized `--modified` lists (over a thousand paths) can pass it.
**How to avoid:** the round trip catches it; report it as an invalid declaration naming the size, before any write.

### Pitfall 7: Running the wrong `wsx` for INIT-04 evidence
**What goes wrong:** the Python 0.1.0 installer could symlink `~/.local/bin/wsx` to the Python checkout (`.planning/LEGACY-WSX.md` §2).
**How to avoid:** run the built binary by absolute path (`target/debug/wsx` or the release build) and record its `--version` and path in the evidence.

### Pitfall 8: Comparing the wrong base in a fork
**What goes wrong:** gsd-core's `origin` is the fork and carries its own `origin/next` (`refs/remotes/origin/next` = 5a9422022), so default resolution (base remote `origin`, chain `develop`, `next`) would compare against the fork's `next`, not upstream's [VERIFIED: for-each-ref in ~/Github/gsd-core].
**How to avoid:** the evidence uses D-18's flags (`--base-remote upstream --base-ref next`); the preview prints the full ref and commit compared (D-04, D-17).

## Code Examples

### Checked-out apply (verified sequence)
```bash
# Source: experiment on git 2.56.1 this session; docs: git-scm.com/docs/git-commit
# preconditions: HEAD of W names refs/heads/<ws> at T; no pending operation;
# no W/.wsx.conf (any type) and no index entry at or under .wsx.conf
printf '%s' "$BYTES" > W/.wsx.conf            # Rust: OpenOptions::create_new, 0644
git -C W --literal-pathspecs add --force -- .wsx.conf
git -C W --literal-pathspecs commit --only --quiet -m "$MSG" -- .wsx.conf   # hooks and signing apply
# exit != 0 and branch still at T:
git -C W --literal-pathspecs reset -q -- .wsx.conf   # then remove the file if bytes unchanged
```

### Not-checked-out apply (verified sequence)
```bash
# Source: experiment on git 2.56.1 this session; mirrors src/cut/mod.rs TempWorktree
git -c core.hooksPath=/dev/null worktree add --quiet --detach "$TMP" "$T"   # wsx: worktree_add_detached
printf '%s' "$BYTES" > "$TMP/.wsx.conf"
git -C "$TMP" --literal-pathspecs add --force -- .wsx.conf
git -C "$TMP" --literal-pathspecs commit --quiet -m "$MSG" -- .wsx.conf     # hooks on
N=$(git -C "$TMP" rev-parse --verify HEAD)
printf 'start\nupdate refs/heads/<ws> %s %s\nprepare\ncommit\n' "$N" "$T" \
  | git update-ref --create-reflog -m "$REASON" --stdin                     # wsx: prepare_ref_transaction
git worktree remove --force "$TMP"                                           # wsx: worktree_remove_replay
```

### Candidate judgement (Rust sketch)
```rust
// Source: src/check/mod.rs (evaluate at :228, tree_diff call at :128); names below
// except check/model/manifest items are proposals.
let bytes = propose::encode(&entries);                       // encode_path per line
let manifest = manifest::parse(&bytes).map_err(InitProblem::RoundTrip)?;
if propose::entries_of(&manifest) != entries { return Err(InitProblem::RoundTripMismatch); }
let candidate = Model { manifest, ..settings.model_without_manifest() };
let changes = repo.tree_diff(&candidate.integration.tip, &candidate.workspace_tip)?;
let carried = check::carried_only_paths(repo, git, &candidate)?;   // make pub(crate)
let problems = check::evaluate(&candidate, &changes, &carried);
let invalid = propose::init_rules(&candidate.manifest, &changes);  // D-08, C5, no shared
```

## D-09 agents and gsd preset derivation

Read-only probes this session (`git --no-optional-locks diff --no-renames --name-status <integration> <workspace>` and `ls-tree` of the integration tip) [VERIFIED: commands run in each repo; no write]:

| Workspace (integration) | Top-level names added and absent on integration | Personal adds inside shared dirs |
|---|---|---|
| gsd-core `personal/workspace` (`upstream/next`) | `.agents`, `.gsd`, `.mcp.json`, `.planning`, `.pr-body-2100.md`, `.pr-body-3514.md`, `.pr-body-3515.md`, `AGENTS.md`, `mise.toml`, `scratch` | many, mostly upstream drift (C4) |
| gsd-pi `personal/workspace` (`origin/main`) | `scratch` | `scripts/ci-mac.sh` |
| devflow `workspace/denniyahh` (`origin/develop`) | `.planning`, `.workspace-divergence`, `AGENTS.md`, `CLAUDE.md`, `devflow.toml`, `skills-lock.json` | `.github/test-routing.toml`, `.github/workflows/agent-test.yml`, `crates/devflow-cli/tests/...`, `scripts/close-phase.sh`, `scripts/hooks/...` |
| wsx `workspace/denniyahh` (`origin/develop`) | `.planning`, `.workspace-divergence`, `AGENTS.md`, `CLAUDE.local.md`, `devflow.toml` | `scripts/workspace/*` (3 files) |

Oracle lists (devflow's own personal-path policy) [VERIFIED: tests/oracle/cut-pr-branch.sh:119]:
`FORBIDDEN_PATHS=(.agents .bg-shell .claude .codex .cursor .gemini .omx .opencode AGENTS.md CLAUDE.md .mcp.json skills skills-lock.json .gsd .gsd-backups .gsd-id .gsd-worktrees .planning .devflow .worktrees graphify-out devflow.toml .workspace-divergence)`

**Recommended `--preset agents` (Claude's discretion within D-09):** `.agents`, `.bg-shell`, `.cursor`, `.gemini`, `.mcp.json`, `.omx`, `.opencode`, `AGENTS.md`, `CLAUDE.local.md`, `CLAUDE.md`, `GEMINI.md`, `skills-lock.json`. Rationale: every observed agent name (`.agents`, `.mcp.json`, `AGENTS.md`, `CLAUDE.md`, `CLAUDE.local.md`, `skills-lock.json`) plus the oracle's agent-runtime names. Left out: `.claude`, `.codex` (C2); `skills` (a generic name that is a shared product directory in gsd-core, too likely to be legitimate shared content in other repos); `.devflow`, `devflow.toml`, `graphify-out`, `.workspace-divergence`, `scratch`, `mise.toml`, `.pr-body-*.md` (not agent files; `devflow.toml` is also an IF-02 NAMED literal). D-07 already drops any preset name present on the integration branch (gsd-core carries `.opencode` and `GEMINI.md` as product files and they will not be proposed there).
**Recommended `--preset gsd`:** `.planning` plus one literal `only` entry per top-level name in the difference set that starts with the bytes `.gsd` and is absent from integration (oracle names: `.gsd`, `.gsd-backups`, `.gsd-id`, `.gsd-worktrees`; observed: `.gsd`).
**Meaning of `.bg-shell` and `.omx`:** taken from the oracle list; what tools create them is [ASSUMED].

## INIT-04 evidence: procedure and expected outcomes

**Procedure (D-18), per repo, all read-only:** record the built binary's path and `--version`; snapshot A: `git --no-optional-locks for-each-ref --format='%(objectname) %(refname) %(symref)'`, `git config --local --list -z` plus a checksum of `<common-dir>/config` (and `config.worktree` files if any), for every worktree `git --no-optional-locks ls-files -s -z` plus a checksum of that worktree's index file, `git --no-optional-locks status --porcelain=v2 --ignored --untracked-files=all -z`, `git worktree list --porcelain -z`, and absence of `<common-dir>/wsx/init`; run `wsx init --json <flags>` and `wsx init <flags>`; snapshot B; require A == B byte for byte. Store under `.planning/phases/12-workspace-initialization/` only.

| Repo | Flags | Expected preview |
|---|---|---|
| gsd-core (`~/Github/gsd-core`; workspace checked out in `~/Github/gsd-core-personal-workspace`) | `--workspace personal/workspace --base-remote upstream --base-ref next --push-remote origin` | exit 1: integration `refs/remotes/upstream/next` at db7e1eeb4; about 3338 differing paths, most unclassified; workspace does not contain integration (merge guidance, C4) |
| gsd-pi (`~/Github/gsd-pi`; workspace checked out in `~/Github/gsd-pi-personal-workspace`) | none required (chain resolves `origin/HEAD` -> `main`); optionally `--base-ref main` | two differences: `A scratch/README.md`, `A scripts/ci-mac.sh`; with no classification exit 1; with `--only scratch --only scripts/ci-mac.sh` exit 0 (neither preset matches) |

Both values are a snapshot of 2026-12-18 [VERIFIED: probes this session]; branches move, so the evidence task re-reads them at run time.

## Runtime State Inventory

Not a rename/refactor phase: section omitted.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Python 0.1.0 copy-sync `.wsx.conf` with `sync`/`pull`/`lww`/`skip` rules | Rust `only`/`modified`/`shared` manifest read from the workspace tip | Rust rewrite (Phases 4-10) | Init refuses an unparsable legacy manifest and points to the published checklist (C7) |
| Oracle's three agent-specific forbidden lists | One manifest, presets only propose entries | CONF-02 | Presets are proposals; the manifest stays the single list |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Shipping the agents preset without `.claude`/`.codex` is acceptable to the operator | C2, D-09 derivation | Users expect them; fix needs an IF-02 allowlist ruling |
| A2 | `wsx.*` records in non-local scopes should block init as conflicts (Phase 11 `OtherOrigin` style) | Pattern 5 | Could block users with a stray global key; alternative is warn-only |
| A3 | `.bg-shell` and `.omx` are agent-runtime directories worth a preset entry | D-09 derivation | Harmless if wrong: presets only match names present in the diff and absent on integration |
| A4 | A Conventional-Commit-style fixed message (for example `chore(wsx): add workspace manifest`) is more likely to pass repository commit-msg hooks than a free-form one | Open Questions | A commit-msg hook may still reject it; the failure path reports it |
| A5 | Proposed refusal kinds `commit_failed`, `hook_changed_commit`, `operation_in_progress` (beyond D-16's list) are acceptable additions | Pitfalls 1, 2, 4 | Schema naming changes before release are cheap |

## Open Questions (RESOLVED)

1. **Commit message text (Claude's discretion).** RESOLVED: adopted by 12-06 Task 2 (`chore(wsx): add workspace manifest`, body naming `wsx init`). Recommendation: `chore(wsx): add workspace manifest` with a body naming `wsx init`. The commit touches only `.wsx.conf`, a built-in personal path, so `wsx cut` drops it (PRCUT-02: "Commits that touch only personal paths are dropped"), and the phase-scoped subject rule in AGENTS.md does not apply to it.
2. **`already_initialized` when the existing manifest has check problems.** RESOLVED: adopted by 12-08 Task 2 [auto] (reported, never blocking, `next` names `wsx check`). D-15 says write missing keys only; it does not say whether `check::evaluate` problems in that manifest block the key write. Recommendation: report them, do not block (init does not own an existing manifest), and name `wsx check` as the next command.
3. **Should the preview run `check_hooks` (C3a)?** RESOLVED: adopted as D-23 (12-CONTEXT.md amendments), implemented by 12-02 Task 2. Recommendation: yes, report `hook_not_executable` as informational, not as unclassified.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| git | everything | ✓ | 2.56.1 | — (min 2.55 per CONTRIBUTING) |
| cargo / rustc | build, tests | ✓ | 1.99.1 (matches `rust-toolchain.toml` `channel = "1.99.1"`) | — |
| cargo-nextest | `scripts/check.sh test` | ✓ | 0.9.154 on PATH (pinned version is in `scripts/install-tools.sh`; `check.sh` verifies) | `WSX_TOOLS_DIR=.tools/bin scripts/install-tools.sh install cargo-nextest` |
| docker | `scripts/check-in-container.sh` (CI parity) | ✓ (binary present; daemon not probed) | — | host gate |
| gsd-core, gsd-pi clones | INIT-04 evidence | ✓ | — | — |

**Missing dependencies with no fallback:** none.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest over unit tests in `src/` and the `tests/harness` integration target (`wsx::harness`), plus `tests/cli.rs`, `tests/if02_scan.rs` |
| Config file | `scripts/check.sh` (always `--no-tests=fail`) |
| Quick run command | `scripts/check.sh test -E 'test(=<module>::<name>)'` (one test per command) |
| Full suite command | `scripts/check.sh all` |

### Phase Requirements -> Test Map
All test names are proposals; every row is a Wave 0 gap. Each refusal test pairs with an active control showing the opposite outcome (D-19).

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| INIT-01 | Preview writes nothing (refs, config, index bytes, status, no `wsx/init` dir) | harness | `scripts/check.sh test -E 'test(=init::preview_writes_nothing)'` | ❌ Wave 0 |
| INIT-01 | Preview lists every A/M/D path with status and the integration ref+commit | harness | `... -E 'test(=init::preview_lists_every_difference)'` | ❌ Wave 0 |
| INIT-01 | Settings show sources flag/config/inferred/default | unit (`src/model`) | `... -E 'test(=model::tests::init_settings_report_their_sources)'` | ❌ Wave 0 |
| INIT-01 | Two candidates -> `workspace_candidates` exit 3; `--workspace` control passes | harness | `... -E 'test(=init::two_candidates_need_workspace_flag)'` | ❌ Wave 0 |
| INIT-01 | `--base-ref upstream/next` suggests `next`; literal branch control | unit | `... -E 'test(=init::tests::remote_prefixed_base_ref_is_a_usage_error)'` | ❌ Wave 0 |
| INIT-01 | `--apply --dry-run` exit 2 | cli | `... -E 'test(=init::apply_with_dry_run_is_a_usage_error)'` | ❌ Wave 0 |
| INIT-02 | Repeated `--only`/`--modified`/`--preset` accepted for init only; other commands still refuse repeats | cli | `... -E 'test(=init::value_flags_repeat_only_for_init)'` | ❌ Wave 0 |
| INIT-02 | Proposal bytes round-trip (proptest over git paths incl. newline, non-UTF-8, edge spaces) | unit proptest | `... -E 'test(=init::propose::tests::proposal_round_trips)'` | ❌ Wave 0 |
| INIT-02 | Accepted proposal == `check::evaluate` empty (same function), mutated entry -> problem | unit | `... -E 'test(=init::tests::accepted_proposal_passes_check_evaluate)'` | ❌ Wave 0 |
| INIT-02 | `only` covering an integration path refused with hidden paths (D-07) | unit | `... -E 'test(=init::tests::only_hiding_a_shared_path_is_refused)'` | ❌ Wave 0 |
| INIT-02 | `modified dir` refused; exact file path accepted (C5) | unit | `... -E 'test(=init::tests::modified_must_equal_a_changed_path)'` | ❌ Wave 0 |
| INIT-02 | Redundant/covers-nothing/overlap/`shared` declarations refused (D-08, D-10) | unit | `... -E 'test(=init::tests::invalid_declarations_are_all_reported)'` | ❌ Wave 0 |
| INIT-02 | Presets propose only names in diff and absent on integration; `.gsd*` literal expansion | unit | `... -E 'test(=init::presets::tests::presets_skip_names_on_integration)'` | ❌ Wave 0 |
| INIT-02 | Preset source holds no IF-02 literal | existing | `... -E 'test(=real_tree_reads_no_agent_file)'` (existing scan, tests/if02_scan.rs:549) | ✅ |
| INIT-02 | Unclassified path blocks `--apply` (no ref/config change); classified control applies | harness | `... -E 'test(=init::unclassified_path_blocks_apply)'` | ❌ Wave 0 |
| INIT-02 | Over-64-KiB proposal refused before writes | unit | `... -E 'test(=init::propose::tests::oversized_proposal_is_invalid)'` | ❌ Wave 0 |
| INIT-03 | Apply in holder commits only `.wsx.conf`; staged and unstaged changes preserved byte for byte | harness | `... -E 'test(=init::apply_preserves_staged_and_working_changes)'` | ❌ Wave 0 |
| INIT-03 | Apply with branch not checked out uses temp worktree, removes it, branch moved by expected-old update | harness | `... -E 'test(=init::apply_without_checkout_uses_a_temp_worktree)'` | ❌ Wave 0 |
| INIT-03 | Workspace moved between revalidation and publish -> `workspace moved` refusal, branch untouched | unit (inject hook like cut's `tests::inject`) | `... -E 'test(=init::tests::moved_workspace_refuses_publish)'` | ❌ Wave 0 |
| INIT-03 | Rejecting pre-commit hook: refusal with hook stderr; own staging undone; user staging intact | harness | `... -E 'test(=init::rejecting_hook_leaves_no_trace)'` | ❌ Wave 0 |
| INIT-03 | Rewriting pre-commit hook: `hook_changed_commit`, no config written | harness | `... -E 'test(=init::rewriting_hook_blocks_the_config_write)'` | ❌ Wave 0 |
| INIT-03 | Merge in progress in holder refuses; clean control applies | harness | `... -E 'test(=init::operation_in_progress_refuses_apply)'` | ❌ Wave 0 |
| INIT-03 | Existing `.wsx.conf` in worktree (tracked/untracked/ignored/index-only) refuses | harness | `... -E 'test(=init::existing_worktree_manifest_refuses)'` | ❌ Wave 0 |
| INIT-03 | Config conflict refuses naming key, value, scope, origin; equal value kept | harness | `... -E 'test(=init::config_conflict_refuses_before_writing)'` | ❌ Wave 0 |
| INIT-03 | `config.lock` present -> `locked` after commit; rerun completes keys only | harness | `... -E 'test(=init::locked_config_then_rerun_completes_keys)'` | ❌ Wave 0 |
| INIT-03 | Second apply: `already_initialized`, exit 0, no new commit (ref and reflog unchanged) | harness | `... -E 'test(=init::second_apply_is_already_initialized)'` | ❌ Wave 0 |
| INIT-03 | Unparsable existing manifest (Python-style) refuses and names the docs page | harness | `... -E 'test(=init::legacy_manifest_refuses)'` | ❌ Wave 0 |
| INIT-03 | Signed fixture: init commit is signed (`RepoConfig::with_signing`) | harness | `... -E 'test(=init::apply_commit_is_signed)'` | ❌ Wave 0 |
| INIT-04 | gsd-core-shaped fork fixture: apply, `wsx check` exit 0, `install-hooks`, personal push refused, clean push allowed to local bare remote | harness | `... -E 'test(=init::fork_layout_end_to_end)'` | ❌ Wave 0 |
| INIT-04 | gsd-pi-shaped fixture: same chain | harness | `... -E 'test(=init::single_remote_end_to_end)'` | ❌ Wave 0 |
| INIT-04 | Preview with no differences exits 0 with an empty proposal | harness | `... -E 'test(=init::preview_with_no_differences)'` | ❌ Wave 0 |
| INIT-04 | Real-repo read-only evidence (gsd-core, gsd-pi) | manual-only (evidence files) | snapshot procedure above | n/a: personal repos must not enter tests (D-18) |
| IF-01 | init.v1 schema pinned; every-command and schema contract cases | harness contract | `... -E 'test(=contract::every_command_prints_one_json_object)'` and the schema-coverage tests | ✅ (needs init cases) |

### Sampling Rate
- **Per task commit:** the named tests the task touches, one command each.
- **Per wave merge:** `scripts/check.sh all`.
- **Phase gate:** `scripts/check.sh all` green, plus `scripts/check-in-container.sh all` for CI parity, before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `tests/harness/init.rs` scenario module, added to `harness_modules!` in `tests/harness/main.rs`.
- [ ] Fixture support for a workspace branch with no `.wsx.conf` and no `wsx.*` keys: `Fixture::new` always writes all four keys and both layouts commit a manifest [VERIFIED: tests/harness/fixture.rs:268-271 sets `wsx.sourceBranch`, `wsx.baseRef`, `wsx.baseRemote`, `wsx.pushRemote`]. Add a builder (for example `RepoConfig::uninitialized()`) that skips both.
- [ ] Fork-layout fixture with two bare remotes is available through `RepoConfig::with_remotes(base, push)` [VERIFIED: fixture.rs:141-146]; confirm it can also leave the fork's own `next` on the push remote to reproduce Pitfall 8.
- [ ] Contract: `init_cases("every")`, `init_cases("schema")`, `SCHEMA_PINS` entry, `docs/json/README.md` row.
- [ ] Test-only injection point in apply between revalidation and publish (pattern: `tests::inject(tests::Stage::BeforePublish)` in src/cut/mod.rs:836-837).

## Security Domain

`security_enforcement` is enabled (ASVS level 1, block on high) [VERIFIED: .planning/config.json].

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | No auth surface |
| V3 Session Management | no | — |
| V4 Access Control | yes (local) | Never write shared branches; only the workspace branch ref, by expected-old update; config written only in the repo's own file under `config.lock` |
| V5 Input Validation | yes | `normalize_path`/`encode_path`/`parse` round trip; `is_branch_name` and exact-ref reads for branch/remote flags; `--literal-pathspecs`; NUL-framed lookups; 64 KiB limit |
| V6 Cryptography | no (signing delegated) | Commit signing is git's, from user config |
| V12 Files and Resources | yes | `create_new` for `.wsx.conf`; temp worktree under the common dir with owner lock; candidate config in an owner-only directory |

### Known Threat Patterns
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| An `only` entry hiding a shared file from every PR | Tampering / Info disclosure of omission | D-07 = check's `stale_only` refusal; presets never cover integration paths |
| Path with pathspec magic or newline widening a git command | Tampering | `--literal-pathspecs`; stdin NUL framing; the only path passed is the constant `.wsx.conf` |
| Control bytes from paths reaching the terminal | Spoofing | `shell_path`/`c_quote` display |
| Hook altering the committed manifest | Tampering | Post-commit verification; no config write on mismatch |
| Race moving the workspace branch | Tampering | Expected-old ref transaction (temp path); before/after parent check (holder path) |
| Concurrent config writer | Tampering | Exclusive `config.lock`, candidate+rename, lock-identity check (Phase 11) |
| Symlinked `.wsx.conf` in the worktree redirecting the write | Tampering | lstat refusal of any existing entry; `create_new` |

## Sources

### Primary (HIGH confidence)
- Codebase, read this session: `src/check/mod.rs`, `src/model/manifest.rs`, `src/model/mod.rs` (1-1240), `src/git/config.rs` (1-1000), `src/git/worktrees.rs` (1-340), `src/git/replay.rs` (260-470), `src/git/transaction.rs` (1-160), `src/cut/mod.rs` (820-870, 1050-1135, 1348-1360, 1480-1570), `src/sync/mod.rs` (620-740, 1000-1145), `src/cli/mod.rs` (1-260), `src/cli/commands.rs`, `tests/if02_scan.rs`, `tests/harness/{main,fixture,contract,if02_runtime}.rs` (parts), `docs/exit-codes.md`, `docs/json/README.md`, `.planning/LEGACY-WSX.md`, `tests/oracle/cut-pr-branch.sh`.
- Experiments on git 2.56.1 in the session scratchpad (since removed): `commit --only` index preservation, hook rejection and rewrite, ignored path, intent-to-add, commit-msg rewrite, partial commit during merge, detached temp worktree + expected-old `update-ref`, `--no-optional-locks` index checksum, config regexp canonical names.
- Read-only git probes of gsd-core, gsd-pi, devflow and wsx workspaces.

### Secondary (MEDIUM confidence)
- git-scm.com/docs/git-commit (`--only`, pathspec commits, partial commits during a merge); git-scm.com/docs/git (`--no-optional-locks`). The seam classified WebFetch as LOW; each claim used here was also reproduced locally.

### Tertiary (LOW confidence)
- Meaning of `.bg-shell` and `.omx` (A3).

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - no new dependency; every reused item read in source.
- Architecture: HIGH - git sequences reproduced; reuse points read.
- Pitfalls: HIGH - each reproduced or read in source, except A1-A5.
- Preset list: MEDIUM - derived from four workspaces and the oracle; final list is discretion.

**Research date:** 2026-12-18
**Valid until:** 2027-01-17 for code reuse; the gsd-core/gsd-pi branch figures are a 2026-12-18 snapshot and must be re-read when the evidence is recorded.
