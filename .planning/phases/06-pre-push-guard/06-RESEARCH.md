# Phase 6: Pre-push guard - Research

**Researched:** 2026-11-19
**Domain:** git pre-push hook protocol, git plumbing reads (rev-list, diff-tree, ls-tree, cat-file, config), the wsx CLI contract and the oracle harness
**Confidence:** HIGH for git behaviour (every git claim below was run on git 2.56.1 on the host, the config-hook claim also on 2.56.0 in the pinned image); MEDIUM for the harness design (recommendations, not yet built)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
The owner answered "you decide" for every area and for todo folding (2026-11-19). Every decision
below is Claude's call under that answer, except D-04 and D-11, which the owner chose explicitly after
an impact review the same day. None reverses a locked decision from an earlier phase; the
owner can challenge any of them at plan review.

### Hook entry point
- **D-01:** The hook runs `wsx pre-push <remote-name> <remote-url>` (git's two pre-push arguments) and
  reads git's `<local-ref> SP <local-oid> SP <remote-ref> SP <remote-oid> LF` lines from stdin. It is
  a `COMMANDS` entry (`src/cli/commands.rs`) like `check`, so it joins IF-01 (`--json` with a
  pinned v1 schema, documented exit codes) and IF-02 (no-GSD run plus devflow parity control) with no
  exceptions. — **Reversibility:** costly — the command name is what Phase 11's `install-hooks`
  writes into users' git config, and the schema pin is permanent once published (05 D-10).
- **D-02:** Exit codes reuse `ExitClass` (`src/exit.rs`): a push refused for personal paths is
  `Problems` (1); a fail-closed refusal takes the class of its cause (`InvalidConfig` 4, `Refused` 5,
  `GitFailed` 6). A not-configured repo exits 0 (04 D-16, D-21), not `NotConfigured` 3 as `check`
  does, because the guard must never block pushes in an unrelated repo.
- **D-03:** `WSX_SKIP=1` is read first, before any repo read, so it also bypasses the refusals in
  D-04. It exits 0 and prints one stderr line saying the guard was skipped. Only the exact value
  `1` skips. The docs say `--no-verify` disables every hook at once (GUARD-03).

### Refusals before the model exists
- **D-04:** (Owner decision 2026-11-19, replacing Claude's first call to refuse in every repository.)
  On a `Repo::discover` refusal (the environment refusals of phases 3 and 4: `ObjectStoreEnv`,
  `RefsNamespace`, `ReplaceBaseSet`, and the rest), the guard reads only `wsx.sourceBranch` from local
  config through the git binary, without gix discovery. If it is set, the repo is configured and the
  push is refused with the discover refusal's reason and fix, plus the `WSX_SKIP=1` bypass. If it is
  not set, the guard exits 0, as in any not-configured repo (04 D-16). Reason: fail closed in configured
  repos (CONF-07) without blocking pushes in unrelated repos. Each discover refusal needs a scenario
  proving that this config read answers correctly with that variable set, configured and not.
  This closes the STATE.md Phase 6 obligation. — **Reversibility:** reversible
- **D-05:** Research must confirm which variables git exports to a pre-push hook (`GIT_DIR` and any
  others) and that none of them trips a discover refusal. The SC1 scenarios through a real
  `git push` are the proof: a clean push must exit 0.

### Grafts and shallow repos (04 D-32 obligation)
- **D-06:** The guard reads the range, the per-commit diffs and the tip tree through the git binary
  (`Git::run`, as 04 D-23 does for the model's inputs), not through gix's `range_walk` or `tree_diff`.
  The guard then sees history exactly as git does. Amended twice 2026-11-19 (owner): in a configured repo
  a graft file or a shallow history refuses a push with a checked ref (a delete and the workspace branch
  to the push remote still pass), the range children run with GIT_GRAFT_FILE naming a path that cannot
  exist, and an unconfigured one exits 0 (06-04). 10 s per child (04-18).
  — **Reversibility:** reversible
- **D-07:** The git reads use `-z` output with options that turn off the behaviour that can hide or
  rewrite a path: `--no-relative` (defeats `diff.relative`, GUARD-02), `--no-ext-diff`, no textconv,
  `--full-tree` for the tree listing. Renames are not detected (no `-M`/`-C`), so a rename appears as
  a delete of the old path plus an add of the new one and is caught in both directions. Merges are
  diffed against their first parent only. Research picks the exact plumbing commands.

### Range and ref edge cases
- **D-08:** The range for an updated ref is `<local-oid> ^<remote-oid> ^<base-remote>/<integration>`,
  each exclusion only when non-zero. It is never bounded by remote workspace refs (GUARD-01).
- **D-09:** Amended 2026-11-19 (owner): exempt only with remote ref `refs/heads/<workspace branch>` AND git's first hook
  argument equal to the push remote (`wsx.pushRemote`); any other remote or a URL is checked. The local ref name is ignored.
  Amended again 2026-11-19 (owner, review round 3): git's second hook argument must also equal one of the push remote's
  saved push URLs (`git remote get-url --push --all`, with `GIT_CONFIG_PARAMETERS` and `GIT_CONFIG_COUNT` removed), so a
  one-off `-c remote.<name>.pushurl` cannot carry the exemption elsewhere; a mismatch or a failed read checks the ref (06-01).
- **D-10:** A delete (zero local oid) passes with nothing to check. A tag or any other ref is
  checked like a branch after peeling to a commit; a pushed object that does not peel to a commit
  refuses, failing closed.
- **D-11:** A remote old oid that is not in the local object store refuses the push as an
  unreadable range (required by GUARD-03 and ROADMAP SC4). A missing `<base-remote>/<integration>`
  ref also refuses (owner decision 2026-11-19), naming the fix `git fetch <base-remote>`. Rejected:
  falling back to the whole history, which lets nothing through but can refuse a clean branch for a
  personal path long gone from the integration branch, and is slow on large repos.

### Claude's Discretion
- **D-12:** The refusal report lists every refused ref, each offending path, and for range hits the
  commit that touched it, on stderr and in `--json`. It lists everything rather than stopping at the
  first hit.
- **D-13:** The guard takes its model from `model::resolve`/`require` before any other repo read
  (STATE.md read-order line). An invalid manifest fails closed (04 D-12).
- Module layout, the JSON payload's shape beyond D-12, and the plumbing commands are left to
  research and planning.

### Deferred Ideas (OUT OF SCOPE)
None. The discussion stayed within the phase scope.

### Reviewed Todos (not folded)
- Replace oracle-observed exit 128 under IF-01: belongs to the phases that enable sync (7) and cut (9), per the todo itself.
- Shell-quote the path in ForeignOwner's printed fix command: a git-adapter fix unrelated to the guard.
- Re-verify Phases 1-3 before milestone audit; Re-check Dependabot after first merge to main; GSD tdd.review-checkpoint commit types: matched on keywords only, not guard work.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| GUARD-01 | Reads the pushed refs from stdin; for each updated ref other than the workspace branch, (a) the tip's tree has no personal path, (b) no commit in the range touches one; merges against first parent; renames both ways; range bounded by the remote old value and `<base-remote>/<integration>` | Stdin grammar and hook protocol (verified, §Hook protocol); plumbing for (a) `list_tree` and (b) `rev-list` + `diff-tree --stdin` (verified, §Plumbing); `model.integration.tip` as the bound |
| GUARD-02 | NUL-separated, repo-relative, raw-byte path names; quoting and `diff.relative` cannot hide a path | `-z` on every read; `diff-tree` ignores `diff.relative` config and accepts `--no-relative` (verified); `git log --name-only` C-quotes (verified) |
| GUARD-03 | Fails closed once configured; unreadable range or internal error refuses with reason and fix; unconfigured exits 0; `WSX_SKIP=1`; `--no-verify` documented | Missing remote object is `fatal: bad object`, exit 128 (verified); D-04 fallback read semantics (verified); `--no-verify` skips config-based hooks (verified) |
</phase_requirements>

## Summary

The guard is a new `COMMANDS` entry, `wsx pre-push <remote> <url> [--json]`, that reads git's ref lines from stdin, resolves the model once, and runs two checks per updated ref through the git binary: the pushed tip's full tree (`Repo::list_tree`, which already exists) and every commit in `<local-oid> ^<remote-oid> ^<integration tip>` diffed against its first parent with one `git diff-tree --stdin` child. Everything the locked decisions depend on was probed on the host's git 2.56.1: what a config-based pre-push hook receives, which variables git exports, how merges, renames, odd names and `diff.relative` show up in each candidate command, and how a missing remote object fails.

Four findings change the plan. First, the current CLI grammar accepts no positional argument and says wsx never reads stdin, so `cli::parse` needs per-command arity. Second, the harness's Rust adapter calls `wsx hook pre-push ...` and feeds synthesised stdin; SC1 needs a real `git push`, and `git push` exits 1 whatever the hook's exit code, so the adapter needs another way to read the hook's own exit class. Third, a merge commit produces no output from `diff-tree` unless `--diff-merges=first-parent` is given. Fourth, the local-ref field of a stdin line can contain spaces (`HEAD@{1 second ago}`), so lines must be split from the right.

**Primary recommendation:** Build `src/guard/` around one pure decision function over (paths read, model), feed it from three git reads (`cat-file --batch-check` for the remote old oid, `rev-list`, `diff-tree --stdin --always`) plus the existing `list_tree`, and drive the Rust scenarios with `git push --dry-run` through a config-based hook whose wrapper script records wsx's exit code.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Hook invocation, argv and stdin parsing, `WSX_SKIP` | CLI (`src/cli`) | guard module (line grammar) | `cli` owns the grammar and sinks; the ref-line parser is guard data and belongs beside the guard so it is unit-testable |
| Configured / not configured routing | guard module | — | D-02, D-13: once the model resolves, the guard matches on `RepoModel` itself (the `require` doc says so) |
| Discover-refused routing | CLI (`src/cli/mod.rs` `run_pre_push`, 06-03) | git adapter (`Git::local_config_is_set`, the fallback config read) | D-04: a `Repo::discover` refusal leaves no `Repo` and no `RepoModel`, so `run_pre_push` routes it before `guard::run` is called |
| Range, per-commit paths, tip paths | git adapter (`src/git`) | — | 04 D-23 and D-06: every read through `Git::run` with the 10 s deadline, NUL-framed |
| Personal-path matching | model (`Model::is_personal`) | — | CONF-02 single list; already written, unused until this phase |
| Decision and report | guard module | `exit`, `json` | one function decides; the report lists everything (D-12) |
| Scenario proof through real `git push` | test harness (`tests/harness/rust.rs`, `guard.rs`) | — | SC1 and SC5 are harness properties |

## Standard Stack

No new dependency. Everything below is already in the tree or on the machine.

| Component | Version | Purpose | Evidence |
|-----------|---------|---------|----------|
| git binary | ≥ 2.54 enforced; 2.56.1 host, 2.56.0 image | every guard read; config-based hooks for the tests | `MIN_GIT_VERSION: (u32, u32) = (2, 54)` [VERIFIED: src/git/spawn.rs:29]; host `git version 2.56.1` and image `git version 2.56.0` [VERIFIED: run this session] |
| `Git::run` / `run_with_input` / `run_without_var` | in tree | children with deadline and hook-env handling | [VERIFIED: src/git/spawn.rs:458, 488, 519] |
| `Repo::list_tree` | in tree | check (a) | argv quoted below [VERIFIED: src/git/trees.rs:70-78, 126-136] |
| `Model::is_personal`, `personal_paths` | in tree | path matching | [VERIFIED: src/model/mod.rs:725-756] |
| `Repo::peel_commit` (gix) | in tree | peel the pushed tip (D-10) | marked `expect(dead_code, reason = "first caller in phase 6")` [VERIFIED: src/git/refs.rs:156-172] |
| cargo-nextest via `scripts/check.sh` | pinned in `scripts/install-tools.sh` | test runner | [VERIFIED: scripts/install-tools.sh:54] |
| cargo-mutants | 27.1.0 on the host only, not pinned | SC5 mutation proof | [VERIFIED: `cargo mutants --version`]; not in `install-tools.sh`'s tool list `cargo-nextest, cargo-deny, gitleaks, cargo-llvm-cov` [VERIFIED: scripts/install-tools.sh:54] |

`list_tree`'s argv, verbatim: `const LIST_ARGS: [&str; 7] = [ NO_REPLACE_OBJECTS, NO_LAZY_FETCH, "ls-tree", "-r", "-t", "-z", "--full-tree", ];` [VERIFIED: src/git/trees.rs:70-78]. Its doc spells the full child as `git --no-replace-objects --no-lazy-fetch ls-tree -r -t -z --full-tree <commit id>` [VERIFIED: src/git/trees.rs:126-128].

## Package Legitimacy Audit

Not applicable: this phase installs no package. A plan that adds one must run `scripts/check.sh deps` and the legitimacy gate (CLAUDE.md "Do not").

## Hook protocol (D-01, D-05, D-09, D-10): what git hands the guard

All rows were observed through a real `git push` with `hook.wsxguard.command` / `hook.wsxguard.event = pre-push` in local config, a logging hook, git 2.56.1. [VERIFIED: run this session]

| Fact | Observation | Consequence |
|------|-------------|-------------|
| Arguments | hook got `origin <absolute url>`; with command `<path> pre-push` it got `pre-push origin <url>` | Phase 11 can write `hook.<name>.command = wsx pre-push` and git appends the two arguments (D-01) |
| Shell one-liner | a command `a; b; exit 0` failed with `exit: too many arguments`: git appends the arguments to the end of the command string | a test wrapper that records wsx's exit code must be a script file, not a one-liner |
| Working directory | always the worktree root, also when pushed from `sub/` of a linked worktree | |
| Main checkout env | no `GIT_DIR`, `GIT_WORK_TREE` or `GIT_INDEX_FILE`; only `GIT_PREFIX=` and `GIT_EXEC_PATH` | |
| Linked worktree env | `GIT_DIR=<abs>/.git/worktrees/f`, `GIT_PREFIX=sub/`, no `GIT_WORK_TREE`, no `GIT_INDEX_FILE` | discover goes through `apply_implicit_worktree` |
| `git --git-dir=.git --work-tree=. push` at root | `GIT_DIR=.git`, `GIT_WORK_TREE=.` (relative, cwd is the root) | |
| `cd d && git --git-dir=../.git --work-tree=.. push` | `GIT_DIR` made absolute, `GIT_WORK_TREE=..` left relative while cwd is the root | git's own env is wrong here; see the D-05 probe below |
| `-c hook.x.command=...` | the hook env carries `GIT_CONFIG_PARAMETERS` | harmless to the model read (own-config records only), but not the Phase 11 shape |
| Up-to-date push | hook runs with **empty stdin** ("Everything up-to-date") | empty input must exit 0 |
| Delete | `(delete) 0000…0000 refs/heads/r1 <old oid>` | D-10: pass, nothing to check |
| Refspec source | local-ref field is the source as typed: `HEAD`, `HEAD~1`, `develop@{0}`, `HEAD@{1 second ago}` (with spaces) | split each line from the right into 4 fields; never use the local-ref text (D-09) |
| Annotated tag | `refs/tags/v1 <tag object oid> refs/tags/v1 0000…` | D-10: peel the oid |
| Force push over an unfetched remote commit | hook ran; remote oid on stdin; `git cat-file -e` says it is absent locally | SC4 fixture: advance the remote from a second clone, then `push --force` |
| Hook exit code vs push exit | hook exit 5 → `git push` exit 1; hook exit 1 → push exit 1 | a real push cannot show wsx's exit class |
| `--dry-run` | hook runs with the real stdin; remote refs and remote-tracking refs unchanged | scenarios keep `RefsExpect::Unchanged` |
| `--no-verify` | config-based hook not run | the GUARD-03 doc sentence is true for config hooks too |
| Hook not reading stdin | 1500 refs (about 150 KB of stdin), hook `exit 0` without reading: push and dry-run exit 0 | early exits (skip, not configured) need not drain stdin |
| Image | in `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie`, git 2.56.0 ran a config-based pre-push hook with the ref line on stdin; hook exit 1 made the push exit 1 (control) | SC1 tests run in the container gate |

**D-05 probe (discovery inside a real hook).** With `wsx check` (built from the current tree) as the hook command, in an unconfigured repo, wsx exited 3 (discovery succeeded, not configured) for a push from the main checkout, from `sub/` of a linked worktree, and with `--git-dir=.git --work-tree=.` at the root. It exited 5 for `cd d && git --git-dir=../.git --work-tree=.. push`, with `refusing GIT_WORK_TREE=..: a relative path is ambiguous in <root>, below the worktree root <parent>`. Negative control: the same push with `GIT_OBJECT_DIRECTORY` exported exited 5 with the ObjectStoreEnv message. [VERIFIED: run this session] So the ordinary hook env trips no discover refusal; the relative `--work-tree` case is a real-push trigger for the D-04 path, usable as one of its scenarios. This probe ran `check`, not the guard, and an unconfigured repo; the SC1 clean controls through `git push` remain the proof D-05 asks for.

## Plumbing (D-06, D-07, D-08, D-11)

Each command below was run against a fixture with a root commit, a branch adding `.planning-é` and `.planning/a<LF>b.md`, a rename `src/a → .planning/moved`, a removal, and a conflicted merge whose resolution adds a file. [VERIFIED: run this session]

| Purpose | Command | Observed |
|---------|---------|----------|
| Remote old oid present? (D-11) | `git --no-replace-objects --no-lazy-fetch cat-file --batch-check`, stdin `<oid>` | absent oid → `<oid> missing`; present → `<oid> <type> <size>` |
| Peel check | stdin `<oid>^{commit}` | a tree → `<req> missing` plus an `error: ... dereferences to tree type` line on stderr; a commit → `<id> commit <size>` |
| Range (D-08) | `git --no-replace-objects --no-lazy-fetch rev-list --end-of-options <local> ^<remote-old> ^<integration-tip>` | ids newest first; `^<annotated tag>` accepted; an absent exclusion → `fatal: bad object <oid>`, exit 128 |
| Per-commit paths (b) | `git --no-replace-objects --no-lazy-fetch diff-tree --stdin --always -z -r -t --root --no-renames --no-relative --no-ext-diff --no-textconv --raw --diff-merges=first-parent`, ids on stdin (revised 2026-11-19: `--name-only` framing is ambiguous, see the parse note) | `<id>\0:<mode> <mode> <id> <id> <status>\0<path>\0…<id>\0…`; `-t` adds tree records (an empty tree appears only with it); raw bytes (`303 251`, a literal LF); rename listed as both old and new path; merge lists the resolution's paths against parent 1; root commit lists its paths; with `--always` an empty commit still prints its id |
| Merge without the flag | same, no `--diff-merges` | **nothing** for the merge commit |
| Tip tree (a) | `Repo::list_tree` | NUL-terminated records from the root tree |
| `diff.relative=true`, run from `src/` | `git log --name-only` | **no paths** outside `src/` |
| same | `git diff-tree -r --name-only` with and without `--no-relative` | all paths, both times: the plumbing command ignores the config key |
| same, run at the root | `git log --name-only` | all paths |
| Porcelain quoting | `git log --name-only` | `".planning-\303\251"`, `".planning/a\nb.md"` |
| D-04 read | `git config --local -z --get wsx.sourceBranch` | unset → exit 1, no output; set → `workspace/dev\0`, exit 0; outside a repo → `fatal: --local can only be used inside a git repository`, exit 128 |

Notes for the planner:

- **Lead every new child with `--no-replace-objects` and `--no-lazy-fetch`**, as `LIST_ARGS` does: 05-LEARNINGS records that the replace-ref guard had to be extended to every new child (WR-03), and `--no-lazy-fetch` keeps a partial clone from going to the network; a missing tree then fails, which fails closed.
- **Use `--end-of-options` before oids** on `rev-list`. Only validated hex oids go on argv; no ref name from stdin is ever passed to git.
- **Parse the `diff-tree --stdin` stream by position, in the raw format (revised 2026-11-19, adversarial review finding 1).** The `--name-only` stream cannot be framed: an empty commit followed by one changing `code` prints `<empty id>\0<next id>\0code\0` (measured, git 2.56.1), so a header and a path look alike. With `--raw -z`, every path follows its own `:`-led record token and a header is a token no record precedes, so the parser never compares a path with an id. A record with no path, a token that is neither, or end-of-stream with headers still expected is `GitBadOutput`.
- **Use the oid fields as given:** 40 hex in SHA-1 repositories, 64 in SHA-256 (`sha256_repo_opens` exists in `repo.rs`). The zero oid is all zeros of the repository's length. Validate both lengths against the repository's hash.
- **D-11 order:** check the remote old oid with `cat-file --batch-check` before running `rev-list`, so an unfetched object gets its own reason and the fix `git fetch <remote>`, not a generic exit-128 `GitFailed`.
- **Use `model.integration.tip` as the integration bound,** not a fresh ref read: the model already resolved it and refuses a missing base ref (`BaseRefMissing` / `NoIntegrationBranch`, both `InvalidConfig` [VERIFIED: src/exit.rs:84-89]). Check that their messages name `git fetch <base-remote>` as D-11 requires; the `BaseRefMissing` text read this session does not [VERIFIED: src/model/mod.rs:231-235].

## Architecture Patterns

### Data flow

Revised 2026-11-19 to the read order the plans pin (06-01: stdin is read only after discover and
model::resolve; 06-03: the D-04 third state; 06-04: the range refusals at the first checked line).

```
git push ──(argv: remote, url; stdin: ref lines)──▶ wsx pre-push
  │
  ├─ WSX_SKIP == "1"? ──yes──▶ stderr "guard skipped", exit 0            (D-03)
  ├─ Repo::discover
  │     └─ Err ──▶ git config --local -z --get-all wsx.sourceBranch       (D-04, 06-03)
  │                 ├─ exit 1, no output ──▶ exit 0
  │                 ├─ value ──▶ refuse: discover reason + fix + WSX_SKIP (class of the error)
  │                 └─ read fails (outside any repo: exit 128) ──▶ refuse, git_failed (6)
  ├─ model::resolve ── NotConfigured ──▶ exit 0, stdin unread             (04 D-16, D-13)
  │                 └─ Err ──▶ refuse (class via exit::classify)          (D-13, 04 D-12)
  ├─ read stdin; parse ref lines (split from the right; empty → no update) (malformed → refuse)
  └─ per line, in stdin order:
        delete ──▶ skip                                                   (D-10)
        remote ref == refs/heads/<workspace_branch>, remote == push remote ──▶ skip (D-09 amended)
        first checked line: graft file, shallow repo, no base remote ──▶ refuse (D-06 amended, 06-04)
        remote old oid absent locally ──▶ refuse "unreadable range"       (D-11)
        peel to a commit fails ──▶ refuse                                 (D-10)
        (a) list_tree(tip) ─┐
        (b) rev-list range ─▶ diff-tree --stdin ─┤    (both with GIT_GRAFT_FILE → a path that cannot exist)
                                                  ▼
                                    decide(paths, model) ──▶ hits per ref
  ──▶ report every ref, path and commit (stderr; --json object) ──▶ exit 0 or 1  (D-12)
```

### Recommended layout

```
src/guard/mod.rs      # run(): routing above; Report; the decision function
src/guard/report.rs   # stderr text and JSON object (mirrors src/check/report.rs)
src/git/push.rs       # ref-line grammar: PushUpdate, parse_push_lines, Repo::push_updates (06-01)
src/git/range.rs      # range_commits(), commit_paths(), objects_present(), is_shallow() (06-02, 06-04)
src/git/config.rs     # + Repo::push_urls, the D-09 saved-URL read (06-01); Git::local_config_is_set, the D-04 read (06-03)
src/git/spawn.rs      # + Git::run_without_vars (06-01); Git::run_setting_vars, variables on one child (06-04)
src/cli/commands.rs   # + CommandId::PrePush, "pre-push", schema_version 1
src/cli/mod.rs        # per-command arity; stdin read for pre-push
docs/json/pre-push.v1.schema.json + pin in tests/harness/contract.rs SCHEMA_PINS
docs/exit-codes.md    # new kinds
```

This mirrors `src/check/{mod,report}.rs`; it lists the modules the plans create (revised 2026-11-19: the
grammar is in src/git/push.rs, where ObjectId::from_hex is visible, and the range reads in src/git/range.rs).

### Pattern 1: one decision function (SC5)

Keep the refuse-or-pass decision in one small function that takes already-read data and returns the hits. cargo-mutants then generates "replace with an empty result" and "replace with true/false"-shaped mutants for it, and the scenarios must kill both directions. A test-only switch cannot be used: the harness runs the shipped binary (`CARGO_BIN_EXE_wsx` [VERIFIED: tests/harness/rust.rs:16]).

```rust
// Sketch; names are recommendations. Model, ObjectId and is_personal are real
// (src/model/mod.rs:61-79, 750-756; src/git/mod.rs:59).
pub struct Hit { pub path: Vec<u8>, pub commit: Option<ObjectId> } // None = tip tree (a)

/// The personal paths among the tip's paths and the range's per-commit paths.
pub fn decide(model: &Model, tip: &[Vec<u8>], range: &[(ObjectId, Vec<Vec<u8>>)]) -> Vec<Hit> {
    let tip_hits = tip.iter().filter(|p| model.is_personal(p))
        .map(|p| Hit { path: p.clone(), commit: None });
    let range_hits = range.iter().flat_map(|(id, paths)| {
        paths.iter().filter(|p| model.is_personal(p))
            .map(move |p| Hit { path: p.clone(), commit: Some(id.clone()) })
    });
    tip_hits.chain(range_hits).collect()
}
```

### Pattern 2: ref-line parse from the right

```rust
// <local-ref> SP <local-oid> SP <remote-ref> SP <remote-oid> LF; local-ref may hold SP.
let mut fields = line.rsplitn(4, |b| *b == b' ');
let remote_oid = fields.next(); let remote_ref = fields.next();
let local_oid = fields.next();  let _local_ref = fields.next(); // never used (D-09)
```

Refuse (fail closed) on a line with fewer than four fields, a non-hex or wrong-length oid, or a remote ref that `check_full_ref_name` rejects (`src/git/refs.rs:75`).

### Pattern 3: real push in the Rust adapter

Today `rust::wsx_argv` maps `Action::PrePush` to `hook pre-push <remote> <url>` and `rust::run` pipes the stdin `Action::push_input` builds from `ls-remote` [VERIFIED: tests/harness/rust.rs:20-27, 57-63, 77-93]. The test `every_action_maps_to_a_wsx_command` asserts `vec!["hook", "pre-push", "origin", remote_url]` [VERIFIED: tests/harness/rust.rs:152]. Both change to `pre-push` (D-01). Recommended adapter for SC1:

1. Write a wrapper script into the scenario's scratch tree: run `$WSX pre-push "$@"`, write `$?` to a file, exit with it.
2. Run `git push --dry-run <remote> <local_ref>:<remote_ref>` in the checkout, with the hook supplied as config: either `GIT_CONFIG_COUNT`/`KEY_n`/`VALUE_n` on that one child, which leaves the fixture's local config untouched (`RefsExpect` compares local config [VERIFIED: tests/harness/outcome.rs:58-66]), or local config written by a fixture step. Use the env form for the scenario set and one fixture-step scenario for the Phase 11 shape (D-05).
3. Report the wrapper's recorded code as the action's exit and assert that the push's exit agrees (0 iff the hook gave 0). If the file is missing, the hook never ran: fail the run as an adapter error.

The oracle side keeps running `hooks/pre-push` directly (`tests/harness/oracle.rs:293-305`), so its recorded outcomes stand.

### Anti-patterns

- **Diffing endpoints or using `git log --name-only`:** misses add-then-remove, merges and quoted names (the oracle's defects, `tests/harness/guard.rs`).
- **Rename detection (`-M`/`-C`):** hides one side of the rename (D-07).
- **Running reads through gix `range_walk`/`tree_diff`:** gix ignores grafts and shallow (STATE.md D-32 obligation; D-06).
- **Passing the local-ref text, or any pathspec, to git.**
- **Wildcard arms when classifying the guard's errors:** follow `exit::classify`'s `#[deny(clippy::wildcard_enum_match_arm, clippy::match_wildcard_for_single_variants)]` [VERIFIED: src/exit.rs:73-76, 128-131].

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Tip tree listing | a new ls-tree reader | `Repo::list_tree` | already NUL-parsed, replace-ref and lazy-fetch safe |
| Personal-path match | prefix or regex matching | `Model::is_personal` | path-boundary semantics (`name_prefix_is_not_personal` scenario) |
| Peeling the pushed tip | revspec strings | `peel_commit`, or `cat-file --batch-check` `<oid>^{commit}` | revspec parsing is banned in `clippy.toml` |
| Byte paths in JSON | lossy UTF-8 | `json::bytes` (string or `{"hex": …}`) | 05 D-09 |
| Printing paths | raw bytes to the terminal | `git::c_quote` | used by `cli::shown` [VERIFIED: src/cli/mod.rs:73-75] |
| Exit codes | new numbers | `ExitClass` | D-02 |

## Common Pitfalls

1. **Merge commits vanish without `--diff-merges=first-parent`** (verified above). Warning sign: the `merge_resolution_adds_personal_file` scenario passes for the wrong reason only if the tip check (a) catches it; give it a range-only variant whose tip no longer carries the file so (b) is tested alone.
2. **Tip check masks range bugs, and vice versa.** Each of (a) and (b) needs a scenario only it can catch: "new branch with no commits of its own" for (a); "adds then removes" and "rename out of a personal path" for (b).
3. **Empty stdin on an up-to-date push.** Treat it as exit 0, not a parse error.
4. **The local-ref field contains spaces.** Split from the right.
5. **`git push` hides the hook's exit class.** Every class-specific assertion (4, 5, 6) needs the wrapper's recorded code or a direct invocation.
6. **The CLI grammar refuses positionals today:** `"{} takes no argument but {JSON_FLAG}, got {}"`, and the module doc says `wsx never prompts and never reads stdin here` [VERIFIED: src/cli/mod.rs:10, 100-106]. `CommandSpec` is data read by the contract tests [VERIFIED: src/cli/commands.rs:1-7], so an arity field there changes `tests/harness/contract.rs`.
7. **Dead-code expectations must come off.** `peel_commit`, `peeled_commit`, `personal_paths` and `is_personal` carry `reason = "first caller in phase 6"` [VERIFIED: src/git/refs.rs:162, 171; src/model/mod.rs:735, 749]. rustc fails an unfulfilled expectation (05-LEARNINGS).
8. **IF-02 runtime test has fixed argv:** `let commands: [&[&str]; 2] = [&["check"], &["check", "--json"]];` [VERIFIED: tests/harness/if02_runtime.rs:434]. `pre-push` needs arguments and stdin there.
9. **nextest filter that matches nothing passes** unless `--no-tests=fail`; one test per command (CLAUDE.md).
10. **Relative `GIT_WORK_TREE` from `--work-tree=..` in a subdirectory** refuses discovery (probe above). In a configured repo the push is refused with "make it absolute"; that is D-04 working as decided, not a bug.
11. **Partial clones:** with `--no-lazy-fetch` a missing tree or commit fails the child. That fails closed; the fix text should say to fetch.
12. **Oracle side of a `diff.relative` scenario:** the hook runs at the worktree root, where `git log --name-only` lists every path (verified), so through the harness the oracle likely also refuses. Record it as Parity unless a run shows otherwise. (Revised 2026-11-19: a push runs the hook at the root, so a push-based diff.relative scenario cannot tell a guard that honours the key from one that does not; 06-02 replaces it with a direct run of wsx from a subdirectory.) SC2 lists only the quoted-name bypass and the two SUMMARY.md bypasses as `fixed:`.
13. **`rust_stderr` must be pinned** on every case whose Rust side is enabled (STATE.md); the current guard cases pin only `oracle_stderr`.

## Code Examples

Exit classes, verbatim [VERIFIED: src/exit.rs:10-24, 29-37]: `Success` 0, `Problems` 1, `Usage` 2, `NotConfigured` 3, `InvalidConfig` 4, `Refused` 5, `GitFailed` 6.

Discover refusals that can reach D-04, from `discover_within` in order: `refuse_replace_base_env`, `open_gix_within`, `refuse_at_ceiling`, `refuse_object_store_env`, `refuse_untrusted`, `refuse_ref_storage`, `refuse_refs_namespace`, `refuse_relative_repo_env`, `apply_implicit_worktree` [VERIFIED: src/git/repo.rs:48-59]. Their classes in `of_git`: `ForeignOwner`, `Reftable`, `RelativeRepoEnv`, `ObjectStoreEnv`, `RefsNamespace`, `ImplicitWorkTree`, `ReplaceBaseSet` are `Refused`; `OpenTimedOut`, `Io`, `Gix` are `GitFailed`; `NotARepo` is `NotConfigured` [VERIFIED: src/exit.rs:132-155]. D-04 needs one scenario per refusal that a hook env can trigger. Practical triggers: `GIT_OBJECT_DIRECTORY` (ObjectStoreEnv), `GIT_NAMESPACE` (RefsNamespace), `GIT_REPLACE_REF_BASE` (ReplaceBaseSet), and `--work-tree=..` from a subdirectory (RelativeRepoEnv), each in a configured repo (refuse) and an unconfigured one (exit 0).

`RepoModel`, verbatim shape [VERIFIED: src/model/mod.rs:82-92]: `Configured(Box<Model>)`, `NotConfigured { inferred: Result<Box<Model>, Error> }`. The guard matches on it directly; `require`'s doc names the push guard as such a caller [VERIFIED: src/model/mod.rs:104-108].

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `.git/hooks/pre-push` or `core.hooksPath` script | `hook.<friendly-name>.command` / `.event` in config | present in 2.56.0 and 2.56.1 (verified); first release unknown | several hooks per event, so wsx can sit beside a repo's own pre-push |
| `diff-tree -m` | `--diff-merges=first-parent` | accepted by 2.56.1 (verified) | one flag, one diff per merge |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Config-based hooks exist in every git ≥ 2.54 (the enforced floor); only 2.56.0 and 2.56.1 were run | Standard Stack | a user on 2.54/2.55 gets no guard from Phase 11's install; check the 2.54 release notes or raise the floor |
| A2 | cargo-mutants generates "always pass" and "always refuse" mutants for the decision function as sketched | Pattern 1 | SC5 proof needs a hand-made mutant; confirm with `cargo mutants --list --file src/guard/mod.rs` once the function exists |
| A3 | The oracle refuses a `diff.relative` case run through the harness at the checkout root | Pitfall 12 | the case would need `fixed:` instead of Parity; settled by recording the oracle run |
| A4 | `GIT_CONFIG_COUNT`-supplied hook config behaves like local-config hooks for the scenarios | Pattern 3 | covered by the one local-config scenario recommended there |

## Open Questions (RESOLVED)

1. **D-04's third state: the fallback `git config` read itself fails** (not exit-1-empty, not a value; for example exit 128). D-04 covers set and unset only. Recommendation: refuse with `GitFailed`, since git is running a hook in this repository and a failed config read there is anomalous. A planner may decide within D-04's intent; if it reads as a new owner decision, ask.
   - RESOLVED (06-03): a fallback read that fails refuses with the read's own class, git_failed (6) for a failed child, after printing the discover refusal; decided within D-04's intent (fail closed), pinned by guard_env::unreadable_config_after_a_discover_refusal_refuses.
2. **The workspace branch pushed to the base remote.** D-09 exempts `refs/heads/<workspace branch>` on any remote, as GUARD-01 words it, so in a fork layout `git push upstream workspace/dev` passes with every personal path. It follows from the requirement text; raise it with the owner only if it should become a separate requirement.
   - RESOLVED (owner decision 2026-11-19, the D-09 amendment; 06-01, 06-05): the workspace branch is exempt only when git's first hook argument is the push remote (wsx.pushRemote); pushed to any other remote, the base remote included, or to a URL, it is checked like any other ref. No new requirement; docs/guard.md states the rule (06-05). Amended by the owner after review round 3: git's second hook argument must also be one of the push remote's saved push URLs, read with command-scoped config dropped (D-09; 06-01 builds it, 06-03 Task 3 proves it through real pushes).
3. **Kinds and classes for the new refusals:** unfetched remote object, non-commit pushed object, malformed stdin line. D-02 says a refusal takes its cause's class. Recommendation: unfetched object and non-commit object → `GitFailed` (as `object_missing` is), malformed input → `GitFailed` (`git_bad_output` family), each with its own kind in `docs/exit-codes.md`.
   - RESOLVED (06-01, 06-02, 06-04): all three git_failed (6), each with its own kind row: push_input_invalid for a malformed stdin line (06-01), pushed_not_a_commit for a pushed object that does not peel to a commit (06-02), remote_object_missing for an unfetched remote old value (06-04).
4. **Where the `--no-verify` sentence goes.** `README.md` still describes the Python tool (`WSX_SKIP=1` at line 231). Recommendation: a short guard section in `docs/` next to `exit-codes.md`, linked from `docs/json/README.md`'s table.
   - RESOLVED (06-05): a new docs/guard.md holds the WSX_SKIP=1 and --no-verify sentences, linked from docs/json/README.md and docs/exit-codes.md; README.md is not changed.
5. **`WSX_SKIP=1` with `--json`:** IF-01 requires one object on every outcome; the v1 schema needs a `skipped` form. A schema decision for the plan, permanent once pinned (05 D-10).
   - RESOLVED (06-01): pre-push.v1.schema.json has a skipped form, outcome "skipped", beside not_configured, checked and failure.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| git | everything | ✓ | 2.56.1 host, 2.56.0 image | — |
| docker + pinned image | `scripts/check-in-container.sh` | ✓ (image local) | `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie` | — |
| cargo-mutants | SC5 proof | host only | 27.1.0 | run on the host, as 05-09 did |
| rustc | build | pinned | `channel = "1.99.1"` (rust-toolchain.toml) | — |

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest through `scripts/check.sh`; scenario harness in `tests/harness` |
| Config file | `.config/nextest.toml` |
| Quick run command | `scripts/check.sh test -E 'test(=guard::<scenario>::rust)'` (one test per command, `--no-tests=fail` is set) |
| Full suite command | `scripts/check.sh all`, then `scripts/check-in-container.sh all` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| GUARD-01 | new branch without own commits refused (a) | harness, real push | `… -E 'test(=guard::new_branch_without_own_commits::rust)'` | ✅ scenario, Rust side ignored |
| GUARD-01 | merge resolution adds a personal file refused | harness | `…merge_resolution_adds_personal_file::rust` | ✅ |
| GUARD-01 | add then remove in one range refused (b only) | harness | new scenario | ❌ Wave 0 |
| GUARD-01 | rename into and out of a personal path refused | harness | new scenarios (two) | ❌ Wave 0 |
| GUARD-01 | fork layout: clean passes, leak refused, bounded by `upstream/develop` | harness | `…fork_layout::rust` | ✅ |
| GUARD-01 | every non-workspace ref checked; workspace branch passes | harness | `…unlisted_branch_pattern::rust`, `…self_test::rust` | ✅ |
| GUARD-01 | delete passes; tag peeled; non-commit refused | harness + unit | new | ❌ Wave 0 |
| GUARD-02 | non-ASCII, newline, non-UTF-8 names refused | harness | `…quoted_non_ascii_name::rust` and the two siblings | ✅ |
| GUARD-02 | `diff.relative` cannot hide a path (wsx run from a subdirectory; git runs a hook at the worktree root) | direct test | `-E 'test(=guard::diff_relative_cannot_hide_a_path_from_a_subdirectory)'` | ❌ Wave 0 |
| GUARD-02 | ref-line grammar (spaces in local ref, empty input, malformed line, 64-hex oids) | unit in `src/git/push.rs` | `-E 'test(=git::push::tests::<name>)'` | ❌ Wave 0 |
| GUARD-03 | unfetched remote object refused with `git fetch` fix | harness | new | ❌ Wave 0 |
| GUARD-03 | injected internal error (the root tree of a non-tip range commit deleted; the tip's tree and blobs intact, since the harness observer reads them before the adapter runs) refused | harness | `…injected_internal_error_refuses::rust` (06-04) | ❌ Wave 0 |
| GUARD-03 | missing manifest object (the loose `.wsx.conf` blob of the workspace tip deleted) refused | direct test, no observer (the observer reads every blob of each ref tip's tree, so a scenario would abort before wsx runs) | `-E 'test(=guard::missing_manifest_object_refuses)'` (06-04) | ❌ Wave 0 |
| GUARD-03 | unconfigured repo exits 0; each D-04 discover refusal configured/unconfigured | harness | new | ❌ Wave 0 |
| GUARD-03 | `WSX_SKIP=1` exits 0 and says so; `WSX_SKIP=0` does not skip (control) | harness or `tests/cli.rs` | new | ❌ Wave 0 |
| IF-01/IF-02 | schema pin, kinds documented, no-GSD run with parity control | contract | existing contract tests gain a `CommandId::PrePush` arm | ❌ Wave 0 |
| SC5 | always-pass and always-refuse each fail a scenario | mutation | `cargo mutants -v --file src/guard/mod.rs` (host) | ❌ |

### Sampling Rate
- **Per task commit:** the named tests the task touches, one per command.
- **Per wave merge:** `scripts/check.sh all`.
- **Phase gate:** `scripts/check-in-container.sh all` green and the SC5 mutation run with no unexplained survivor, before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] Rust adapter: real `git push --dry-run` with a recording wrapper; argv word `pre-push`; `every_action_maps_to_a_wsx_command` updated.
- [ ] New guard scenarios listed above, each with a refused known-positive and a passing clean control (HARN-05), `rust_stderr` pinned.
- [ ] `docs/json/pre-push.v1.schema.json` and its pin; `docs/exit-codes.md` kinds.
- [ ] RED commits gated on fmt and clippy, GREEN on `all` (05-LEARNINGS).

## Security Domain

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | yes (policy gate) | the guard is the boundary for personal paths; fail closed in configured repos (CONF-07) |
| V5 Input Validation | yes | stdin lines: four fields, hex oids of the repo's length, `check_full_ref_name` on the remote ref; argv URL treated as opaque bytes |
| V6 Cryptography | no | — |
| V7 Errors and Logging | yes | every refusal prints its reason and fix; `WSX_SKIP` prints that it skipped |

| Pattern | STRIDE | Mitigation |
|---------|--------|------------|
| Argument injection through a ref name or refspec text | Tampering | only validated oids on argv, after `--end-of-options`; local-ref text never used |
| Terminal escape in a printed path or URL | Tampering | `git::c_quote` for human output, `json::bytes` for JSON |
| Path hidden by quoting, `diff.relative`, rename detection, textconv or ext-diff | Information disclosure | `-z`, `--no-relative`, `--no-renames`, `--no-textconv`, `--no-ext-diff`, `--full-tree` |
| Replace refs or a lazy fetch changing what is read | Tampering | `--no-replace-objects`, `--no-lazy-fetch` on every child; the existing replace-ref refusals |
| Hang in a git child | Denial of service | 10 s child deadline (04-18) |
| Bypass | Elevation | only `WSX_SKIP=1` exactly, and `--no-verify` documented |

## Sources

### Primary (HIGH)
- Runs this session on git 2.56.1 (host) and 2.56.0 (pinned image): hook arguments, environment, stdin forms, dry-run, exit propagation, `--no-verify`, rev-list, diff-tree, cat-file, config reads, `wsx check` as a hook.
- `git help config` 2.56.1: `hook.<friendly-name>.command`, `.event` ("The value can be an executable path or a shell oneliner"; the friendly name must not be a hook event name).
- Repository files read this session: `src/cli/{mod,commands}.rs`, `src/exit.rs`, `src/model/mod.rs`, `src/git/{mod,repo,refs,config,spawn,trees}.rs`, `src/check/mod.rs`, `tests/harness/{guard,rust,action,oracle,env,scenario,outcome}.rs`, `tests/oracle/hooks/pre-push`, `.planning/reviews/m1-ws-adversarial/SUMMARY.md`.

### Secondary / Tertiary
- None. No web or Context7 lookups: the questions were about git's behaviour and this codebase, which runs and reads answer better.

## Metadata

**Confidence breakdown:**
- Hook protocol and plumbing: HIGH (each observed, with controls: hook exit 1 refuses, `GIT_OBJECT_DIRECTORY` trips discovery, merge without the flag prints nothing).
- Architecture and harness design: MEDIUM (fits the code read; not built).
- SC5 via cargo-mutants: MEDIUM (A2).

**Research date:** 2026-11-19
**Valid until:** 2026-12-19, or the next git floor change
