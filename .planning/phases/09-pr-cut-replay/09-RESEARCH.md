# Phase 9: PR cut replay - Research

**Researched:** 2026-12-10
**Domain:** git history replay (cherry-pick in a temporary worktree), atomic ref transactions, wsx CLI and harness contract
**Confidence:** HIGH for git behaviour (measured on the host's git 2.56.1 in scratch repositories) and for in-repo facts (read this session); MEDIUM for the design choices that extend a CONTEXT decision (listed under Open Questions)

All measurements below were run in hermetic scratch repositories (`GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_SYSTEM=/dev/null`, fixed identities, `LC_ALL=C`) on git 2.56.1, the only git on this host. Nothing was measured on git 2.54 or 2.55 (the supported minimum is 2.54). No repository file was changed by the research.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Cut record (SC5; read by PRCUT-08 in phase 10 and by GUARD-04)
- **D-01:** (Owner, confirmed 2026-12-10 after review; replaces Claude's first call, a record commit
  with the PR tip and source tip as parents.) Each cut is recorded as the ref
  `refs/wsx/cut/<pr-branch>` (the branch name exactly as given, so slashes nest), beside
  `refs/wsx/synced/` (07 D-01) and `refs/wsx/new/` (08 D-04). The ref points at a blob. The blob's
  first line is the format version, `wsx-cut 1`, followed by the source branch, source tip, PR tip,
  base commit, scope (if any) and one line per source commit giving its PR commit or its outcome
  (dropped as personal-only, or already applied). Branch names are raw bytes; research picks the
  line format and its quoting (CONF-01's C-quoting is the precedent).
  — **Reversibility:** one-way for the ref name and key: once written in users' repos, renaming
  needs `wsx migrate`, and PRCUT-08, GUARD-04 and candidate selection read it. The payload is
  reversible through the version line. The owner's confirmation is given; no further checkpoint.
  - **Keying.** Keyed by PR branch so GUARD-04 identifies a PR branch by its record, not its name, and
    so workspace-branch candidate selection (CONF-05) can skip a PR branch such as
    `workspace/<handle>-x-pr` the way it skips `refs/wsx/new/` names (08 D-05). The names under
    `refs/wsx/cut/` join the recorded set in this phase.
  - **Unknown version.** A record's existence alone marks its branch as a PR branch. A reader that
    needs the contents and finds a version it does not know refuses, naming the version.
  - **Stale records.** A record whose PR branch no longer exists is ignored by every reader. A cut
    that needs that name, or a name nested with it (`a` against `a/b`), deletes the stale record in
    the D-02 transaction and reports it. A record whose branch exists is never deleted this way.
  - **Accepted costs** (measured on git 2.56.1, 2026-12-10): the record keeps no commit alive, so a
    deleted PR branch's commits and a rebased-away source tip can be pruned; `git reflog show` prints
    nothing for the record (`<ref>@{n}` works) and its entries expire as unreachable;
    `git fast-export --all` skips it with a warning, so a history rewrite drops cut records.
  - **Measured in its favour:** a blob record and a branch are created all-or-nothing in one
    `update-ref --stdin` transaction; `log --all`, `rev-list --all`, `fsck --strict`, `gc`,
    `repack`, `pack-refs`, `commit-graph write` and `bundle create --all` work with it present; a
    mirror clone or `refs/wsx/*` push carries only names and ids, where a record commit would have
    made the source history reachable; a record commit also fails with no user identity and shows in
    `git log --all`.
  - **Research:** confirm no wsx read (gix included) assumes a ref under `refs/wsx/` peels to a
    commit. Tests pin that the record is a blob absent from `git log --all`, the stale-record case
    with a nested name, and the unknown-version rule. Open for GUARD-04's phase, not here: the exact
    liveness rule, a hand-made branch reusing a deleted PR branch's name, and `git branch -m`.
- **D-02:** The PR branch ref (expected old value: absent), its record and any stale-record deletion
  (D-01) are written in one
  `git update-ref --stdin` transaction (`src/git/transaction.rs`) after the last commit replays, with a
  reflog reason. Neither exists without the other.

#### Command shape (PRCUT-01, PRCUT-06)
- **D-03:** The source is the branch checked out in the worktree where `wsx cut` runs; the harness
  already calls `wsx cut [--scope s] [pr-branch]` from the checkout (`tests/harness/rust.rs` L60).
  On a detached HEAD the cut refuses (exit 1). There is no `--source` flag.
- **D-04:** `--scope s` matches literally. A subject matches when it is
  `<type>(<scope>)<!>?: ` and `<scope>` is `s` or `s-` followed by digits. `--scope 9` does not
  match `(09)` or `(phase-9)`, unlike the oracle, which strips zero padding and accepts `phase-`.
  This is a recorded deviation, because wsx has no phase concept (PRCUT-01) and the caller passes
  the scope it commits with. If research finds a recorded scenario that pins the oracle's lenient
  match, that scenario is reclassified as `fixed:` with this reason.
- **D-05:** The scoped range is every non-merge commit reachable from the source tip and not from
  the base tip, in topological order, so scoped commits made on the workspace branch count
  ("wherever they were committed"). The unscoped range is the source's commits not reachable from
  the workspace tip or the base tip. Merges in either range follow PRCUT-01's merge rules. Research
  checks the unscoped range against a branch that `wsx update` has merged into (08 D-30/D-31).
- **D-06:** The PR branch name is validated with `git::is_branch_name` (08 D-28). It is a usage error
  (exit 2) when it equals the source branch, the workspace branch or the integration branch.
- **D-07:** Until PRCUT-08 lands in phase 10, an existing PR branch always refuses (exit 1),
  naming the branch. Nothing is created. `existing_pr_branch_with_extra_commits` already expects this.
- **D-08:** The dirty check for the source worktree uses 07 D-07's rule: tracked changes only,
  untracked and ignored files allowed. `--allow-dirty` proceeds and lists the dirty paths in the
  report and in JSON. An operation in progress in the source worktree (07 D-12) is reported as dirty
  too.
- **D-09:** The PR branch is created by the D-02 ref transaction, never by `git branch`, so no
  `branch.<pr>.remote` or `.merge` is written (PRCUT-06's no-upstream fix).

#### Replay (PRCUT-02, PRCUT-03, PRCUT-07)
- **D-10:** For each commit: `git cherry-pick --no-commit` in the temp worktree, remove personal
  paths from the index and the tree, then `git commit -C <commit> --no-verify`. This keeps the
  author, author date and message, signs according to the user's config, and runs no hooks. A
  conflict confined to personal paths is not a conflict, because those paths are removed. Any
  unmerged non-personal path refuses the cut (exit 1), naming the commit and the paths, with git's
  error shown. A conflict that the user's merge driver resolves, or that rerere resolves and stages
  (`rerere.autoUpdate`), passes, so git's own result decides.
- **D-11:** A commit that touches only personal paths is dropped and listed as dropped. A commit
  whose non-personal change is already on the base (the index matches HEAD after the pick and the
  strip) is skipped and listed as `already applied`, with exit 0. This keeps the oracle's behaviour
  but reports it, and phase 10's fidelity check counts the commit as accounted for. If nothing
  replays, the cut refuses (exit 1) and creates no ref.
- **D-12:** A rename or copy from a personal path into a non-personal path refuses the cut, naming
  the commit and both paths. Detection uses explicit `-M`/`-C` options with `--find-copies-harder`
  and `--no-ext-diff` on `-z` output, independent of the user's `diff.renames` setting. Research
  measures the cost on a long range and may only narrow `--find-copies-harder` with a measured
  reason and a control.
- **D-13:** Every replayed change to a `modified` path is listed in the report and in JSON, with
  the commit and the path.
- **D-14:** Merge classification: a two-parent merge whose second parent is an ancestor of the base
  tip or the workspace tip is skipped. The cut refuses, naming the merge, if the merge's result in
  non-personal paths differs from git's automatic merge of its parents (`git merge-tree
  --write-tree`). Octopus merges and any other merge refuse. Research confirms the comparison on
  the existing `merge_resolution_*` scenarios.
- **D-15:** A git failure during replay, a signing failure included, is exit 6 with git's error. The
  target ref is not written, and the temp worktree is removed.

#### Fetch, failure and cleanup (PRCUT-03, SC4)
- **D-16:** The cut always fetches the integration branch from the base remote first, as sync does
  (07 D-04, D-05, D-11): `GIT_TERMINAL_PROMPT=0`, sync's network deadline, and a failed fetch is exit 6
  with nothing created. With no base remote configured (04 D-04) the local integration branch is the
  base. There is no `--no-fetch` flag.
- **D-17 (#47):** A base remote that is configured but missing resolves as `no_such_remote`, exit 4,
  as for sync. `fork_layout`'s counterpart expects exit 4, `NO_BASE_REMOTE_EXIT` and its
  "oracle-observed" wording are removed, and the fix commit references #47.
- **D-18:** The temp worktree is `git worktree add --detach` at `<common-dir>/wsx/cut/<unique>` (pid
  plus a random suffix; research picks the format) on the base tip. A drop guard removes it
  (`git worktree remove --force`, then `git worktree prune` scoped to it) on every return and on
  panic unwind. No SIGINT handler is added. A Ctrl-C leaves the target ref untouched because of D-02's
  ordering, and only the worktree leaks.
- **D-19:** "Pruned by the next wsx run" is read as: every `wsx cut` starts by removing leftover
  `<common-dir>/wsx/cut/*` worktrees whose owning process is gone, and reports how many it removed.
  Read-only commands (check, pre-push) never remove anything. Research confirms that a leftover
  detached temp worktree, present or with a missing directory, cannot trip `stale_worktree` or
  `checked_out_twice` in model resolution for other commands, and adds a test.
- **D-20:** There is no lock for concurrent cuts. Two cuts to the same PR branch race on D-02's
  compare-and-swap (expected absent), and the loser refuses with exit 1 naming the branch. Each cut
  has its own temp worktree.
- **D-21:** The failure-injection scenario (SC4) covers a git error, a panic and an interrupt between
  two replays. Each must show the target ref unchanged and the temp worktree gone or pruned by the
  next cut. The injection point is a test-only hook, as phase 7's `interrupted_sync` did, never a
  runtime flag.

#### Command contract
- **D-22:** `cut` joins the `COMMANDS` table (`src/cli/commands.rs`) with a pinned
  `docs/json/cut.v1.schema.json` and follows IF-01 and IF-02 like sync. Refusals exit 1 with
  `refusal: {kind, message}` and no `error` key (07 D-15, 08 D-18). The refusal kinds include
  detached source, dirty source, existing PR branch, unresolved conflict, unsupported merge,
  merge with resolution changes, personal rename or copy, and nothing to replay. The planner names
  the fields; the report carries the replayed mapping, the dropped and already-applied commits,
  `modified`-path changes and dirty paths. The model is resolved before any other repo read (08
  D-20). Printed paths use `shell_path` (08 D-27).
- **D-23:** Harness: the Rust side of every cut scenario is enabled. Its `fixed:` classes stay as
  recorded. The cut record is a Rust-side-only expectation with a negative control, as for the sync
  record (07 D-18) and the `new` record (08 D-21).

### Claude's Discretion

D-02..D-23 were Claude's calls after the owner answered "you decide" on the gray areas; D-01 is the
owner's, confirmed after a review of Claude's first call
(record layout, command shape, awkward commits, fetch, failure and cleanup).

### Deferred Ideas (OUT OF SCOPE)

- PRCUT-04 audit, PRCUT-05 fidelity and `--allow-incomplete`, PRCUT-08 re-cut and `--force`,
  PRCUT-09 divergence check first — phase 10
- GUARD-04 pre-commit guard reading cut records — its own phase

#### Reviewed Todos (not folded)
Checked 2026-12-10 at the owner's request ("verify if we really need either, if not discard").
Both are still needed, so both stay pending; neither is phase 9 work.
- "Re-check Dependabot after first merge to main": `origin/main` still holds only the 0.1.0 commit and has
  no `.github/dependabot.yml`, so the check cannot run until the first release merge.
- "Re-verify Phases 1-3 and 03.1 before milestone audit": deferred by the owner to just before the
  milestone audit, which has not happened yet.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| PRCUT-01 | `wsx cut` creates `<pr-branch>` from the freshly fetched `<base-remote>/<integration>` and replays commits: `--scope s` selects scope `s` or `s-NN` wherever committed, otherwise the branch's commits since its fork from the workspace branch; name given or `<source-branch>-pr` verbatim; integration or workspace merges skipped, a merge with own non-personal resolution changes refuses naming it, any other merge refuses | Pattern 2 (ranges, measured after an update merge and after a land), Pattern 3 (merge rule R, measured on all four recorded merge shapes and on this repository's 6 merges), Pattern 9 (CLI grammar gap: optional operand and value flag), Open Questions 4, 6, 7 |
| PRCUT-02 | Personal paths removed from every replayed commit; personal-only commits dropped; `modified` changes replay as the commit's own delta and are listed; a rename or copy from a personal into a non-personal path refuses; author, date and message kept; signed per config; `--no-verify` | Pattern 4 (replay recipe, measured end to end), Pattern 5 (rename and copy detection, semantics and cost measured), Pitfalls 1 to 6, Open Questions 2 and 3 (hooks that still run; a leak through rename following) |
| PRCUT-03 | Replay with `git cherry-pick` in a temporary detached worktree under the common git dir; merge drivers and rerere apply; PR ref written only after every commit replayed; conflict refuses naming commit and paths; every failure leaves the target ref unchanged and the temp worktree removed or pruned by the next run; a scenario injects a failure mid-replay | Pattern 1 (order of operations), Pattern 6 (transaction, measured all-or-nothing and compare-and-swap), Pattern 7 (temp worktree, leftovers, measured removal with a missing directory), Pattern 8 (failure injection without a runtime flag), Open Questions 1 and 5 |
| PRCUT-06 | Never pushes, never touches the user's checkout; refuses on uncommitted tracked changes unless `--allow-dirty`, which lists them; PR branch created with no upstream | Pattern 1, Pattern 6 (branch made by `update-ref`, so no `branch.<pr>.*` config is written), measured: `git status --porcelain --untracked-files=all` in the main checkout stays empty across worktree add, pick, commit and removal |
| PRCUT-07 | Cut errors are never swallowed; a failed cherry-pick aborts with git's error shown | Pattern 4 (exit-code table for `cherry-pick --no-commit`: 0, 1, 128 measured), Pitfall 7 |
</phase_requirements>

## Summary

The phase needs no new dependency. Every history change goes through the `git` binary, as CONTRIBUTING.md design constraint 1 requires, and the building blocks exist: `fetch_branch`, the prepared ref transaction, the worktree adapter, the model's personal-path test and the sync refusal patterns. What is missing is a set of thin git adapters (detached worktree add, cherry-pick, strip, commit `-C`, rename and copy listing, merge-tree classification, blob write), a `src/cut/` orchestrator, a CLI grammar that can express an optional operand and a flag with a value, and harness support for a ref that points at a blob.

The replay recipe in D-10 works as written for the common case and was measured end to end. Measurement also found eight places where a CONTEXT decision is contradicted by git's behaviour, by a recorded scenario, or by another decision. Two of them are privacy or fidelity defects in the recipe itself (hooks that rewrite the message still run under `--no-verify`; git's rename following can carry a personal edit into a shared file, which the strip cannot see). They are listed in the table below and detailed under Open Questions. None of them reverses an earlier phase's locked decision, but D-01 is owner-confirmed, so finding 1 needs the owner.

**Primary recommendation:** build `wsx cut` as preflight (model, source, name, dirty, existing branch, fetch, range, merge and rename checks), then replay in `<common-dir>/wsx/cut/<pid>-<suffix>` with hooks disabled on the replay children, then one stale-record transaction followed by the branch-plus-record transaction; resolve Open Questions 1 to 4 with the operator before the plans are locked.

### Findings that contradict or extend a CONTEXT decision

| # | Decision | Finding (all measured on git 2.56.1 unless marked) | Recommended handling |
|---|----------|------------------------------------------------------|----------------------|
| 1 | D-01, D-02: the stale record is deleted "in the D-02 transaction" | git refuses to delete `refs/wsx/cut/a` and create `refs/wsx/cut/a/b` in one transaction, and the reverse nesting, and a same-name delete plus create | Delete stale blockers in their own transaction immediately before the D-02 transaction (measured to work). Needs the owner: D-01 is owner-confirmed |
| 2 | D-10: `--no-verify` "runs no hooks" | `prepare-commit-msg` and `post-commit` run on `git commit -C --no-verify`, and `post-checkout` and `post-index-change` run in the temp worktree. A `prepare-commit-msg` hook rewrote the replayed message | Pass `-c core.hooksPath=/dev/null` plus four `hook.<event>.enabled=false` switches on the replay children only. Operator confirms, because design constraint 1 says the user's hooks apply |
| 3 | D-10: pick, then strip personal paths | With git's default rename detection, an edit to a personal file was applied to a similar shared file on the base (`docs/plan.md`), exit 0, nothing to strip. `-X no-renames` prevents it but turns a legitimate base-side rename into a conflict | A leak guard (Pattern 4, step 3). Operator confirms; a `fixed:` scenario pins it |
| 4 | D-14: refuse when the merge differs from `git merge-tree --write-tree` in non-personal paths | That rule refuses the subject of `merge_resolution_only_personal_file`, which expects exit 0 (conflict resolved to develop's side). STATE decision 02-14 already reads it the other way | Rule R (Pattern 3): a conflicted path whose merge result equals one parent's version is not an own resolution change. Satisfies every recorded merge scenario |
| 5 | D-18: "`git worktree prune` scoped to it" | `git worktree prune` takes no path; it also drops the user's unrelated stale registrations. `git worktree remove --force <path>` alone removes the registration even when the directory is already gone | Never run `git worktree prune`. Use `worktree remove --force` only |
| 6 | D-23: "the Rust side of every cut scenario is enabled" | `scoped_and_unscoped_commits` expects the PRCUT-05 refusal (phase 10); its registry reason already says phase 10. A phase 9 `--scope 1` cut exits 0 there | Enable every other cut scenario plus `signing::cut_replay_signed`; leave this one for phase 10 |
| 7 | D-05: ranges | After `wsx land` the unscoped range is empty (every commit is reachable from the workspace tip). A scoped cut classifies every merge in the workspace history, so one hand-resolved sync or land merge refuses every later scoped cut | Document the first as `nothing_to_replay`; raise the second with the operator (Open Question 6) |
| 8 | D-23: the record is a Rust-side expectation | The harness observer runs `git cat-file commit` on every ref tip; on a blob that exits 128 | Wave 0: a blob-aware `Tip` variant in `tests/harness/outcome.rs` |

## Project Constraints (from CLAUDE.md)

Directives the plans must honour. Sources: `/var/home/denniyahh/Github/wsx/CLAUDE.md`, `/var/home/denniyahh/Github/wsx/AGENTS.md` (workspace branch only), `/var/home/denniyahh/Github/wsx/CONTRIBUTING.md`.

- The Python 0.1.0 (`bin/wsx`, `tests/sandbox.sh`) is frozen: read only, never changed.
- One binary crate `wsx`, edition 2024, no library crate. Never run `cargo init` or `cargo new`.
- The gate for every change is `scripts/check.sh all` (fmt, clippy, test). `scripts/check.sh deps` when dependencies change. Gate commands run under bash.
- One named test per command: `scripts/check.sh test -E 'test(=module::name)'`, chained with `&&`. Never `-E 'test(=a) | test(=b)'`: a wrong name is skipped and the run still passes. `--no-tests=fail` is always set by `check.sh`.
- `std::env::set_var` and `remove_var` are banned by `clippy.toml`. Scope environment to the child with `Command::env`.
- Prefer a named Rust test to any shell pipeline.
- The container mounts the checkout read-only: a check that writes uses a scratch directory.
- Never `include.path` the tracked `.gitconfig`.
- Do not add a dependency without a justification and a clean `scripts/check.sh deps`. Do not make the tool interactive. Do not resolve a conflict on the user's behalf.
- CONTRIBUTING.md design constraints [VERIFIED: CONTRIBUTING.md:134-149]: "History changes go through the `git` binary. Merge, cherry-pick, branch and worktree creation, commit and fetch all run `git`, so the user's hooks, signing, merge drivers and credentials apply. gix only reads." and "Never write shared branches, never push. wsx commits only on the workspace branch, on branches it creates, and on PR branches it cuts." and "Linux and git 2.54 or newer".
- CONTRIBUTING.md AI change acceptance [VERIFIED: CONTRIBUTING.md:151-181]: each change shows a regression test that fails before the change, an assertion at a public or stable boundary, evidence the test fails for the intended reason, `scripts/check.sh all` clean, and independent review. Tests that assert only constants, reproduce the production algorithm, compare a call with itself, or grep implementation text are rejected.
- AGENTS.md: new `.gitignore` lines go at the top; scripts that must reach develop never go under `scripts/workspace/`; commit subjects carry the phase scope, `type(NN-MM): ...`, because the PR cut replays only phase-scoped commits.
- `.planning/config.json`: `tdd_mode` true, `nyquist_validation` true, `security_enforcement` true (ASVS level 1), `commit_docs` true.
- STATE.md blocker carried into this phase: every phase that enables a Rust side must pin wsx's own refusal stderr (`rust_stderr` on every refusing case).

## Architectural Responsibility Map

wsx is a single-process CLI, so the tiers are its modules and the external git binary.

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Argument parsing, usage errors, `--json`, exit mapping | `src/cli/` (+ `src/exit.rs`) | — | `COMMANDS` drives parsing, usage and the contract tests |
| Workspace, integration branch, remotes, personal paths, record-aware candidate selection | `src/model/` | — | D-22: the model resolves before any other repo read; D-01 adds `refs/wsx/cut/` names to the recorded set |
| Cut orchestration: preflight, selection, classification, replay loop, report | new `src/cut/` | — | Mirrors `src/sync/` and `src/worktree/` |
| Running git: worktree, cherry-pick, commit, diff-tree, merge-tree, update-ref, hash-object | `src/git/` adapters | git binary | Design constraint 1; one place owns argv, env scrubbing and deadlines |
| Merge, conflict resolution, signing, merge drivers, rerere | git binary in the temp worktree | — | PRCUT-03: no gix prediction |
| Atomic publish of branch and record | `src/git/transaction.rs` | git ref store | D-02 |
| Record format (write, parse, version rule) | `src/cut/record.rs` | — | Read later by PRCUT-08 and GUARD-04 |
| Scenario parity and contract pins | `tests/harness/` | `docs/json/`, `docs/exit-codes.md` | D-22, D-23 |

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| git (binary) | 2.56.1 on this host; minimum `(2, 54)` | every mutation: worktree, cherry-pick, commit, update-ref, merge-tree, diff-tree | Design constraint 1 [VERIFIED: src/git/spawn.rs:29 `const MIN_GIT_VERSION: (u32, u32) = (2, 54);`] |
| gix | `=0.90.0` | reads only (already used) | [VERIFIED: Cargo.toml `gix = { version = "=0.90.0", default-features = false, features = ["sha1", "sha256", "revision"] }`] |
| rustix | `1.1.5`, features `std`, `process` | already present; offers process signalling for the interrupt test | [VERIFIED: Cargo.toml `rustix = { version = "1.1.5", default-features = false, features = ["std", "process"] }`] |
| std | rustc 1.99.1 | `File::try_lock` (already used by the sync lock), `create_dir` exclusivity, `process::id` | [VERIFIED: src/sync/mod.rs:605 `match file.try_lock() {`] |

### Supporting
None. No crate is added.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| hand-written scope matcher | a regex crate | A dependency for one fixed prefix grammar; rejected by the dependency rule |
| `std` exclusivity for the unique name | a random-number crate | Not needed: `create_dir` fails if the name exists, so uniqueness does not rest on randomness |
| `git diff-tree` name-status for rename and copy detection | gix `blob-diff` | Cargo.toml documents why `blob-diff` stays off (14 crates, config-driven rename tracking) |

**Installation:** none.

## Package Legitimacy Audit

No external package is installed by this phase, so the gate was not run. **Packages removed due to [SLOP] verdict:** none. **Packages flagged as suspicious [SUS]:** none.

## Architecture Patterns

### System Architecture Diagram

```
wsx cut [--scope s] [--allow-dirty] [pr-branch]
   |
   v
[cli parse] --bad flag / bad name / name equals source, workspace or integration--> exit 2
   |
   v
[model resolve] --not configured / invalid / configured base remote missing (D-17)--> exit 3 / 4
   |
   v
[leftover sweep]  <common-dir>/wsx/cut/<x>: owner gone? -> git worktree remove --force  (count reported)
   |
   v
[source checks]  head_branch -> detached? ----------------------------------> refusal, exit 1
                 PR branch exists? (D-07) ----------------------------------> refusal, exit 1
                 tracked changes or pending operation, no --allow-dirty ----> refusal, exit 1
   |
   v
[fetch]  fetch_branch(base remote, integration) --fails--> exit 6      (no base remote: local integration tip)
   |
   v
[select]  rev-list --topo-order --reverse --parents <source> ^<base> [^<workspace>]
          scoped: keep non-merge commits whose subject matches the scope
   |
   v
[classify, no worktree yet]
   merges:  second parent ancestor of base or workspace tip? no -> refusal
            rule R finds own non-personal resolution changes?  yes -> refusal naming the merge
   commits: only personal paths -> dropped
            rename or copy personal -> non-personal -> refusal naming commit and both paths
   nothing left to replay -> refusal
   |
   v
[temp worktree]  git worktree add --detach <common-dir>/wsx/cut/<pid>-<suffix> <base tip>   (drop guard armed)
   |
   v
[replay loop, per commit]  cherry-pick --no-commit -> leak guard -> strip personal -> unmerged non-personal?
        yes -> refusal naming commit and paths, git's stderr shown
        index == HEAD -> already applied
        else git commit -C <commit> --no-verify -> record (source, new) -> reset --hard, clean
        any other git failure -> exit 6
   |
   v
[publish]  tx A (only if stale blockers): delete stale records
           tx B: create refs/heads/<pr> (must be absent) + create refs/wsx/cut/<pr> -> blob
           tx B refused because the branch appeared -> refusal, exit 1 (D-20)
   |
   v
[drop guard]  git worktree remove --force <tmp>      [report: text or one JSON object]
```

### Recommended Project Structure
```
src/
├── cut/
│   ├── mod.rs        # run(): preflight, select, classify, replay, publish
│   ├── record.rs     # record format: write, parse, version rule
│   ├── report.rs     # text and JSON report (as src/sync/report.rs)
│   └── scope.rs      # subject matcher (D-04)
├── git/
│   ├── replay.rs     # cherry_pick, strip, commit_like, staged_changes, reset_clean
│   ├── worktrees.rs  # + worktree_add_detached
│   ├── merge.rs      # + merge_tree (auto-merge tree and conflicted paths)
│   └── transaction.rs
├── model/mod.rs      # + CUT_RECORD_PREFIX in the recorded set
└── cli/              # commands.rs grammar, mod.rs run_cut
docs/cut.md, docs/json/cut.v1.schema.json, docs/exit-codes.md
tests/harness/{cut.rs, outcome.rs, action.rs, rust.rs, contract.rs, signing.rs}
```
File names under `src/cut/` and `src/git/replay.rs` are proposals [ASSUMED]; the module location `src/cut/` is from CONTEXT.

### Pattern 1: Order of operations
**What:** usage, then model, then leftover sweep, then local refusals, then fetch, then selection and classification with no worktree, then replay, then publish.
**Why this order:**
- The model resolves before any other repo read (D-22, 08 D-20), which also yields D-17: a configured but missing base remote is `Error::NoSuchRemote`, classified `invalid_config`, exit 4 [VERIFIED: docs/exit-codes.md:36 lists the kind `no_such_remote`; sync's scenario `base_remote_removed` in tests/harness/sync.rs expects exit 4 with `OracleSide::Recorded(no_change(128))`, read this session].
- Classify merges and detect renames before creating the temp worktree. Otherwise `merge_resolution_adds_personal_file` reaches the replay and reports a pick conflict instead of naming the merge (PRCUT-01 wording) [ASSUMED: ordering argument; the scenario's stderr pin decides].
- The leftover sweep runs on every cut, refusing ones included, because D-19 says every `wsx cut` starts with it.

### Pattern 2: Range selection (D-05), measured
```
# unscoped: the branch's own commits
git rev-list --topo-order --reverse --parents <source-tip> ^<workspace-tip> ^<base-tip>
# scoped: candidates, then filter by subject
git rev-list --topo-order --reverse --parents <source-tip> ^<base-tip>
```
Measured on a branch that a `wsx update`-style merge has merged the workspace branch into [VERIFIED: measured, experiment F6]:
```
unscoped (feature ^workspace ^base):
  feat: b parents=1
  Merge branch 'workspace/dev' into feature/t parents=2
  feat(1): c parents=1
after land, unscoped count: 0; scoped candidates: 4
```
- The update merge appears in the unscoped range with two parents. Its second parent is an ancestor of the workspace tip, so D-14 skips it. The range is correct after an update.
- After `wsx land` merges the branch into the workspace branch, the unscoped range is empty. The oracle falls back differently; in wsx this is the D-11 `nothing to replay` refusal. A scoped cut is unaffected.
- Reuse the existing history-read wrappers (`history_read` in `src/git/merge.rs`, which adds `--no-replace-objects` and neutralises graft and shallow files) so that replace refs and grafts cannot change the range [VERIFIED: read this session].
- Scope matcher (D-04): strip one or more ASCII lowercase letters, `(`, the scope bytes, optionally `-` and one or more ASCII digits, `)`, an optional `!`, then `: `. The oracle's type class is `[a-z]+` [VERIFIED: tests/oracle/cut-pr-branch.sh:134 `^[a-z]+\((phase-)?0*${PHASE_ESC}(-[0-9]+)?\)!?: `]. Whether D-04's `<type>` is exactly `[a-z]+` is not stated in CONTEXT [ASSUMED].
- No recorded cut scenario pins the oracle's lenient match: the subjects in `tests/harness/cut.rs` use only the scopes `(1)`, `(1-02)` and `(ws)`, never `(01)` or `(phase-1)`, so no scenario needs reclassifying for D-04 [VERIFIED: grep of tests/harness/cut.rs this session].
- This repository's own range for a scoped cut is 1098 commits with 6 merges; scopes in use include dotted ones (`07.1`, `03.1`), which the literal matcher handles as bytes [VERIFIED: measured on a scratch mirror clone of this repository].

### Pattern 3: Merge classification, rule R (D-14 refined)
For each two-parent merge M in the range, with parents P1 and P2:
1. More than two parents: refuse (octopus).
2. P2 is not an ancestor of the base tip or the workspace tip: refuse (any other merge).
3. `git merge-tree --write-tree --no-messages -z --name-only P1 P2`: exit 0 clean, exit 1 conflicted, anything else is a git failure. Output: the tree id, NUL, then each conflicted path NUL-terminated [VERIFIED: measured, experiment F7; exit status CITED: git-merge-tree(1) 2.56.1 "EXIT STATUS"].
4. Diff the auto-merge tree against M's tree with `--no-renames -z`. A changed non-personal path counts as an own resolution change **unless** it is in the conflicted list and M's blob at that path equals P1's or P2's blob there (the user picked a side).
5. Any counted path: refuse naming M and the paths. None: skip M.

Measured against the recorded shapes and two controls [VERIFIED: measured, experiment D]:

| Fixture | Expected | D-14 literal | Combined diff (`-c`) | Rule R |
|---------|----------|--------------|----------------------|--------|
| `merge_resolution_adds_personal_file` (conflict resolved to a third value) | refuse | `src/a.txt`: refuse | refuse | `src/a.txt`: refuse |
| `merge_resolution_only_personal_file` subject (conflict resolved to develop's side, personal file added) | exit 0 | `src/a.txt`: **refuses, wrong** | nothing non-personal: pass | nothing non-personal: pass |
| its counterpart (adds `src/MERGE-NOTES.md`) | refuse | refuse | refuse | `src/MERGE-NOTES.md`: refuse |
| clean merge, both sides edit one file in different regions | skip | pass | `src/big.txt`: **refuses, wrong** | pass |
| clean auto-merge, but the merge commit reverts develop's edit | refuse | `src/big.txt`: refuse | **misses it** | `src/big.txt`: refuse |
| update-style merge of the workspace branch, clean | skip | pass | pass | pass |

On this repository's 6 merges in `workspace/denniyahh ^develop`, rule R and the D-14 literal rule both flag none, in 0.19 s total [VERIFIED: measured on a scratch mirror clone].

`src/git/patches.rs` has a remerge-diff based helper (`merge_own_paths`, added in phase 8). Remerge-diff reports the same paths as the D-14 literal rule on these fixtures, so it has the same false refusal on the subject scenario and cannot be reused unchanged [VERIFIED: measured, `git show --remerge-diff --name-only` column of experiment D].

### Pattern 4: Replay recipe (D-10), measured end to end
`H` stands for the hook-silencing options of Open Question 2. Children in the temp worktree should use the merge deadline (600 s), not the 10 s child deadline: a merge driver, a signing agent or a large checkout can take longer [ASSUMED: deadline choice; the constants are `MERGE_DEADLINE` and `CHILD_DEADLINE`, read this session].

```
git H worktree add --detach --quiet <tmp> <base-tip>
for each commit C to replay, in order:
  1. git H cherry-pick --no-commit C
       exit 0  -> picked
       exit 1  -> conflict state (also when rerere or a merge driver resolved everything)
       other   -> git failure, exit 6 (measured: bad object, untracked or local file in the way: 128)
  2. staged = git diff-index --cached --name-status -z --no-renames HEAD      (A, M, D, U records)
  3. leak guard (Open Question 3): if a staged non-personal path is not one of C's own
     non-personal paths AND C changes a personal path that HEAD lacks:
       git reset -q --hard HEAD; git clean -fdxq; redo step 1 with  -X no-renames ; redo step 2
  4. personal = staged paths for which Model::is_personal is true
     if personal is not empty:
       printf '%s\0' personal... | git --literal-pathspecs reset -q HEAD --pathspec-from-file=- --pathspec-file-nul
  5. unmerged = git diff --name-only --diff-filter=U -z        (existing unmerged_paths)
     not empty -> refusal naming C and the paths, with the stderr of step 1
  6. git diff-index --cached --quiet HEAD ; exit 0 -> "already applied", go to 8
  7. git H commit -q -C C --no-verify --cleanup=verbatim        (failure: exit 6, D-15)
     new = git rev-parse HEAD ; mapping += (C, new)
  8. git reset -q --hard HEAD ; git clean -fdxq                 (remove stripped personal files from the tree)
```

Evidence for each step [VERIFIED: measured, experiments A, E, F, G]:
- Worktree add under the common dir works from the main worktree, from a linked worktree (using the absolute common dir) and in a bare repository, and leaves the main checkout's status empty.
- Step 1 exit codes: a rerere resolution without `rerere.autoUpdate` leaves the path unmerged (refusal); with `rerere.autoUpdate` cherry-pick still exits 1 but nothing is unmerged and the path is staged, so exit 1 must not be treated as a refusal by itself:
  ```
  Staged 'src/f.txt' using previous resolution.
  [exit 1]
  unmerged(diff-filter=U): []
  staged: M	src/f.txt
  ```
- A custom merge driver that resolves gives exit 0, when its `merge=` attribute is in the base tree's `.gitattributes` or in `$GIT_COMMON_DIR/info/attributes`. An attribute that exists only in a not-yet-replayed commit of the source branch is not seen and the pick conflicts. The driver scenario must declare the attribute on the integration branch or in `info/attributes`.
- Step 4 uses `git reset`, not `git restore` and not the oracle's `git rm`:
  - `git restore --source=HEAD --staged --worktree` fails on an unmerged personal path (`error: path '.planning/n.md' is unmerged`, exit 1) and on any path it does not know.
  - The oracle's `git rm -rf` deletes a personal-path file that the base holds (measured: `D .planning/base.md` staged). `reset` restores the index entry to HEAD's, so the base's file is left alone.
  - `reset` cleared an unmerged personal path, a path absent from HEAD and a path with glob bytes (`.planning/[a]*.md`) in one call, exit 0:
    ```
    before strip: [A|.planning/[a]*.md|M|.planning/base.md|U|.planning/n.md|A|src/b.txt|]
    reset exit 0
    after strip : [A|src/b.txt|]
    ```
- Step 6: after pick and strip of a commit whose shared change is already on the base, `git diff-index --cached --quiet HEAD` exits 0. An empty source commit gives the same result; the planner decides whether to report it as dropped or as already applied.
- Step 7: `--cleanup=verbatim` keeps the message byte for byte. Without it git strips trailing spaces, collapses blank lines and adds a final newline [CITED: git-commit(1) 2.56.1, `verbatim`: "Do not change the message at all."]:
  ```
  source:            f e a t : o d d m e s s a g e \n \n b o d y l i n e \n \n \n # h a s h l i n e \n \n \n
  -C:                f e a t : o d d m e s s a g e \n \n b o d y l i n e \n \n # h a s h l i n e \n
  -C verbatim:       f e a t : o d d m e s s a g e \n \n b o d y l i n e \n \n \n # h a s h l i n e \n \n \n
  ```
  `--cleanup=verbatim` is an addition to D-10's literal command line, made to meet "keeps the message".
- Step 7 failures exit 128: a failing signer (`error: gpg failed to sign the data`, `fatal: failed to write commit object`) and a missing committer identity.
- Step 8 is required: after the strip the tree still holds the stripped files (`M .planning/base.md`, untracked personal files), and a later pick fails with exit 128 ("untracked working tree files would be overwritten") if they stay. After `reset --hard` and `clean -fdx` the status, ignored files included, is empty.

### Pattern 5: Rename and copy detection (D-12), semantics and cost measured
Per replayed commit:
```
git diff-tree -r -z --root --no-commit-id --name-status -M -C --find-copies-harder -l0 --no-ext-diff <commit>
```
Records are `R<score> NUL <source> NUL <destination> NUL` and `C<score> NUL <source> NUL <destination> NUL`; other statuses carry one path. Refuse when the source is personal and the destination is not.

Measured [VERIFIED: experiment C]:
- Explicit `-M` reports a rename with `diff.renames=false` set in config, so the options are independent of the user's setting.
- **`--find-copies-harder` must stay.** A copy whose personal source is unchanged in the commit (the realistic leak) is invisible without it:
  ```
  -M -C:   A|src/y.md|
  harder:  C100|.planning/y.md|src/y.md|
  ```
- Cost over this repository's 1096 non-merge commits (614 files at HEAD), one `--stdin` run each:

  | Options | Time | Renames and copies reported |
  |---------|------|-----------------------------|
  | `--no-renames` | 0.48 s | 0 |
  | `-M` | 0.19 s | 3 |
  | `-M -C` | 0.44 s | 6 |
  | `-M -C --find-copies-harder` | 9.93 s | 28 |
  | `-M -C --find-copies-harder -l0` | 10.50 s | 28 |

  That is about 9 ms per commit, and only commits selected for replay are checked. The control (`-M -C`) misses 22 of 28 pairs. There is no measured reason to narrow `--find-copies-harder`, so D-12 stands as written.
- `-l0` removes the rename limit. With `diff.renameLimit=1` git printed "warning: only found copies from modified paths due to too many files." and continued with exit 0; exact copies were still found, inexact ones are skipped silently apart from that warning. Cost of `-l0` is unbounded on very large commits [ASSUMED: no large-repository measurement].
- A root commit prints nothing without `--root`.
- Limit of the method: similarity below git's 50 percent default is not reported (a 34 percent copy showed as `A`). Content-level leaks below the threshold are out of reach of D-12; say so in `docs/cut.md`.

### Pattern 6: Publishing refs (D-01, D-02, D-09, D-20), measured
Existing API [VERIFIED: src/git/transaction.rs:22-31]:
```rust
pub enum RefUpdate {
    /// `name` must hold `old`; its lock is held, so no other writer can
    /// move it until the transaction ends.
    Verify { name: Vec<u8>, old: ObjectId },
    /// `name` is deleted at commit, and must hold `old` until then.
    Delete { name: Vec<u8>, old: ObjectId },
    /// `name` is created at `new` at commit, and must not exist until then.
    Create { name: Vec<u8>, new: ObjectId },
}
```
`prepare_ref_transaction(git, cwd, reflog, updates)` runs `update-ref [--create-reflog -m <reason>] --stdin` with `option no-deref` per line; `commit()`, `abort()`, and Drop aborts [VERIFIED: read this session]. `Create` and `Delete` are enough for this phase; no new variant is needed if stale records go in their own transaction.

Measured [VERIFIED: experiments B and G4]:
- Branch plus blob record in one transaction: both appear or neither. With the branch already present the whole transaction is refused ("reference already exists") and the record is not written. This is D-20's compare-and-swap.
- A blob cannot be written under `refs/heads/` ("trying to write non-commit object"); under `refs/wsx/` it can.
- Deleting `refs/wsx/cut/a` and creating `refs/wsx/cut/a/b` in one transaction fails at prepare ("'refs/wsx/cut/a' exists; cannot create 'refs/wsx/cut/a/b'"), loose and packed. The reverse nesting fails ("unable to resolve reference"). A same-name delete plus create fails ("multiple updates for ref ... not allowed").
- Two transactions work, packed stale record included:
  ```
  delete tx exit 0
  create tx exit 0
  refs/heads/a/b commit
  refs/wsx/cut/a/b blob
  ```
- The record blob is written with `git hash-object -w --stdin` (use `run_with_input`).
- With a blob ref present, `git rev-list --all` and `git log --all` work and do not show it; `git cat-file commit <blob>` exits 128.

Prescription: after the last commit replays, (A) if stale blockers exist, one transaction of `Delete { name, old }` for each (same-name, parent-name and nested-name records whose `refs/heads/<name>` is absent); (B) one transaction with `Create` for `refs/heads/<pr>` at the new tip and `Create` for `refs/wsx/cut/<pr>` at the blob, with a reflog reason. If (B) fails after (A) succeeded, only ignorable stale records are gone. A record whose branch exists is never deleted; a live branch that collides with the PR name as a directory or file (`a` against `a/b`) must be a refusal found in preflight, not a git failure at prepare. `probe_record` and `lies_inside` in `src/sync/mod.rs` are the existing pattern for this [VERIFIED: read this session].

Reads of `refs/wsx/`: `list_refs` formats `%(refname)%00%(objectname)%00%(symref)` with no object type, and nothing in `src/` peels a ref under `refs/wsx/cut/`. Two places do assume a commit: the pre-push guard's `check_ref` (`peel_commit`, `pushed_not_a_commit`, exit 6) if a user pushes `refs/wsx/cut/*`, and the test harness observer (finding 8) [VERIFIED: read this session; the guard behaviour on a pushed blob ref was not executed].

Candidate selection must skip PR branches by record. Today [VERIFIED: src/model/mod.rs:549 and 576-580]:
```rust
pub const NEW_RECORD_PREFIX: &[u8] = b"refs/wsx/new/";
...
    let recorded: BTreeSet<&[u8]> = listing
        .iter()
        .filter_map(|record| record.name.strip_prefix(NEW_RECORD_PREFIX))
        .collect();
```
Add a `refs/wsx/cut/` prefix constant, chain it in `workspace_patterns` and include its names in `recorded`. D-01 says a stale record "is ignored by every reader"; whether candidate selection is such a reader (a stale record for `workspace/x-pr` with no branch has nothing to skip, so the result is the same) needs no extra rule.

### Pattern 7: Record format (D-01, research's pick)
LF-terminated lines, one space after the keyword, the value runs to the end of the line. Branch and scope values are written with `c_quote` and read with `c_unquote` (`src/git/quote.rs`), the CONF-01 precedent: plain printable ASCII stays bare, anything else is double-quoted with escapes, so a value can never hold a raw LF [VERIFIED: src/git/quote.rs:7-13 doc comment and body read this session].
```
wsx-cut 1
source <c-quoted source branch>
source-tip <hex>
pr-tip <hex>
base <hex>
scope <c-quoted scope>            (line absent for an unscoped cut)
pick <source hex> <pr hex>        (one line per selected source commit, in replay order)
drop <source hex>                 (personal-only)
applied <source hex>              (already on the base)
```
The keywords and their order are research's proposal [ASSUMED]; `wsx-cut 1`, the listed fields and the ref name are D-01's. Parser rules: the first line must be exactly `wsx-cut 1`, otherwise refuse naming the first line (unknown version); under version 1 an unknown keyword, a missing field or a hex id of the wrong length for the repository's object format is a refusal. Phase 9 has no production reader of the contents, but D-01 asks for a test of the unknown-version rule, so the parser ships now (allow dead code the way `src/git/repo.rs:422-428` does with `expect(dead_code, reason = ...)`). Skipped merges are not listed, following D-01's field list; phase 10's PRCUT-05 counts non-merge commits.

Git forbids control characters, space, `~ ^ : ? * [` and backslash in ref names [CITED: git-check-ref-format(1) 2.56.1, rules 4, 5 and 10], so a branch name can hold `"` and bytes above 0x7f but never LF. The scope comes from argv and is not constrained by git: reject an empty scope and one containing `(`, `)` or a control byte as a usage error, since it can never match [ASSUMED: recommendation].

### Pattern 8: Temp worktree lifecycle, leftovers and failure injection (D-18, D-19, D-21)
- **Name:** `<common-dir>/wsx/cut/<pid>-<suffix>`, created by `git worktree add --detach`, with the name reserved first by exclusive creation of a sibling lock file `<pid>-<suffix>.lock` (`OpenOptions::create_new`), retried with the next suffix if it exists. The suffix needs to be unique, not unpredictable: the directory is under the user's own git dir [ASSUMED: design].
- **Owner liveness:** hold an exclusive `File::try_lock` on the lock file for the life of the process. The kernel releases it on any death, Ctrl-C and SIGKILL included, it is not fooled by pid reuse, and it works across pid namespaces (a container and the host sharing a checkout). The sync lock and its test `lock_left_by_a_killed_run_is_released` are the precedent [VERIFIED: src/sync/mod.rs:584-605 and 5426]. The simpler alternative, `kill(pid, 0)` on the pid in the name, wrongly treats a live cut in another pid namespace as gone [ASSUMED: reasoning, not measured].
- **Sweep (start of every cut):** for each entry under `<common-dir>/wsx/cut/`, if its lock can be taken the owner is gone: `git worktree remove --force <path>`, remove any remaining directory, remove the lock file, count it. After taking a lock on a file it just created, a cut must confirm the file is still linked at that path, since a concurrent sweep may have removed it [ASSUMED: standard lock-file race handling].
- **Removal, measured** [VERIFIED: experiment F4]: `git worktree remove --force <path>` exits 0 and drops the registration both when the directory exists and when it was deleted by hand. `git worktree prune` has no path argument [CITED: git-worktree(1) 2.56.1 synopsis `git worktree prune [-n] [-v] [--expire <expire>]`] and removed an unrelated stale registration of the user's in the control run. Do not call it.
- **Drop guard:** Cargo.toml has no `[profile]` section, so panics unwind in every profile and a guard's `Drop` runs [VERIFIED: grep of Cargo.toml this session]. wsx installs no signal handler [VERIFIED: grep for SIGINT and signal over `src/` finds only child-exit handling], so Ctrl-C kills wsx and its git children and leaves the worktree for the next sweep, as D-18 accepts.
- **Other commands and leftovers (D-19):** `prunable` is read in production code only at `src/sync/mod.rs:698` (holders of the workspace branch) and `:742` (`is_rebasing`). A leftover temp worktree is detached, so it is a holder only if it is mid-rebase of the workspace branch, which a cut never is. `refuse_missing_worktree` in `src/git/repo.rs:429` has no caller outside tests (`expect(dead_code, reason = "no caller in phase 7: sync finds worktrees through git worktree list")`) [VERIFIED: grep and read this session]. So neither `stale_worktree` nor `checked_out_twice` can come from a leftover, present or with its directory missing. This is a reading of the code; D-19's test must still run `wsx sync`, `wsx check` and `wsx new` with both kinds of leftover present.
- **Failure injection without a runtime flag (D-21).** If the replay children run with hooks disabled (Open Question 2), a `reference-transaction` hook cannot inject into the replay as `interrupted_sync` did. Three injection points that need no production flag:
  - git error: the scratch repository sets `commit.gpgSign=true` and a `gpg.program` script that succeeds on its first call and fails on its second; the second `git commit` exits 128 (measured for a failing signer), which is also D-15's signing case.
  - interrupt: the same script, on its second call, writes a marker file and sleeps; the test starts the built binary (`env!("CARGO_BIN_EXE_wsx")`, as `tests/cli.rs:9` does) in its own process group and sends SIGINT to the group once the marker exists; then asserts the PR ref and record are absent and that the next `wsx cut` reports one leftover removed.
  - panic: a `#[cfg(test)]` callback in `src/cut/` invoked between two replays, called from a unit test that joins a panicking thread and asserts the ref is unchanged and the worktree is gone.
  [ASSUMED: test design; the pieces it relies on are measured or read.]

### Pattern 9: CLI grammar and contract surface
`CommandSpec` cannot express `cut` today [VERIFIED: src/cli/commands.rs:43-47]:
```rust
    /// The names of the operands the command takes, in order, as usage
    /// shows them; every one is required.
    pub operands: &'static [&'static str],
    /// The flags the command takes besides `--json`; each at most once.
    pub flags: &'static [&'static str],
```
`cut` needs an optional operand (`<pr-branch>`) and a flag with a value (`--scope <s>`), plus the boolean `--allow-dirty`. The grammar extension touches `parse`, the usage text, `tests/cli.rs` and the contract tests. Adding `CommandId::Cut` also forces, because the matches are exhaustive [VERIFIED: read this session]:
- `src/cli/mod.rs` dispatch and a `run_cut` following `run_sync`;
- `tests/harness/contract.rs`: `every_command_prints_one_json_object` (line 1587), `every_command_output_matches_its_schema`, `every_command_has_a_pinned_schema`, and a ninth row in `SCHEMA_PINS` (currently `const SCHEMA_PINS: [(&str, u32, &str); 8]`, lines 2221-2230) holding `git hash-object --no-filters docs/json/cut.v1.schema.json`;
- `docs/json/cut.v1.schema.json`, a row in `docs/json/README.md`, new kinds in `docs/exit-codes.md` (a doc test in `src/exit.rs` includes that file), and a `docs/cut.md` beside `docs/sync.md` and `docs/worktree.md`;
- `tests/harness/registry.rs` `every_command_runs_in_a_repo_without_agent_files`: every command in `COMMANDS` needs an enabled Rust no-GSD scenario with a devflow-layout control expecting the same exit, so `cut::no_gsd_repo` must be enabled in the same plan that adds the command;
- `Action::Cut { checkout, scope, pr_branch }` (tests/harness/action.rs:42-46) gains an `allow_dirty` field, with `tests/harness/rust.rs:59-69` and the oracle adapter updated.

Refusal kinds (D-22 lists the cases; the names are the planner's). Suggested, checked against the existing kinds in `docs/exit-codes.md:29-80` for collisions [ASSUMED: names]: `detached_source`, `dirty_source`, `pr_branch_exists`, `unresolved_conflict`, `unsupported_merge`, `merge_resolution_changes`, `personal_rename`, `nothing_to_replay`, and, if Open Question 3 is accepted, a kind for a pick the leak guard cannot make safe.

### Pattern 10: Harness changes (D-23)
- Registry today [VERIFIED: tests/harness/cut.rs:1499-1513]: ten entries read `rust = "Rust side not enabled until phase 9"` (`self_test`, `quoted_personal_names`, `topic_merge_dropped`, `integration_merged_into_feature`, `merge_resolution_adds_personal_file`, `conflict_leaves_partial_pr_branch`, `fork_layout`, `no_gsd_repo`, `no_gsd_custom_personal_path`, `merge_resolution_only_personal_file`) and three read `"Rust side not enabled until phase 10"` (`existing_pr_branch_with_extra_commits`, `scoped_and_unscoped_commits`, `recut_after_squash_merge`).
- `tests/harness/signing.rs:142` holds a fourteenth: `cut_replay_signed: oracle, rust = "Rust side not enabled until phase 9";`. It is not in `cut.rs`, so a plan that greps only that file misses it.
- Enable all except `scoped_and_unscoped_commits` (finding 6). D-07 says `existing_pr_branch_with_extra_commits` already expects the phase 9 refusal; `recut_after_squash_merge` matches D-11's already-applied rule by its description, to be confirmed against its recorded expectations when it is enabled [ASSUMED for the second].
- `fork_layout` (D-17, #47): its counterpart changes to exit 4; remove `const NO_BASE_REMOTE_EXIT: i32 = 128;` (tests/harness/cut.rs:1179) and its doc comment "The exit code devflow's cut was observed returning when the base remote is gone"; follow `sync::base_remote_removed` (`Class::Regression`, `OracleSide::Recorded(no_change(128))`, a `rust_stderr` pin). The fix commit references #47.
- Under `rust_enabled`, `validate_entry` requires a `rust_stderr` reason on every case expecting a non-zero exit [VERIFIED: tests/harness/scenario.rs:702-704].
- Blob record expectation: `Tip` is [VERIFIED: tests/harness/outcome.rs:96-105] `Unchanged`, `Commit(CommitExpect)`, `SameAs(String)`. Add a variant for a blob (contents or a predicate) and make `observe()` ask the object type before calling `read_commit`. This is Wave 0 for every scenario that asserts the record through `.rust_refs(...)`.
- Generated test names are `<module>::<scenario>::rust` and `<module>::<scenario>::oracle` in the `harness` test binary [VERIFIED: tests/harness/scenario.rs:740-756], for example `scripts/check.sh test -E 'test(=cut::self_test::rust)'`.
- New scenarios this phase needs: the 999.146 name pin (`workspace/<handle>-x` source keeps every hyphenated word), a custom merge driver that resolves, `--allow-dirty` and its refusal, detached source, the cut record with a negative control, a stale nested record, the unknown-version rule, the personal rename and the unchanged-source copy, a `modified`-path listing, the leak-guard case, and the three failure injections.

### Anti-Patterns to Avoid
- **`git worktree prune`** anywhere in cut: it is repository-wide (measured).
- **Calling the strip with an empty path list:** `git reset -q HEAD --pathspec-from-file=-` with empty input resets the whole index, exit 0 (measured: the staged shared change vanished). Guard on a non-empty list.
- **Treating cherry-pick exit 1 as the refusal:** decide on unmerged non-personal paths (rerere with `autoUpdate` exits 1 with nothing unmerged).
- **`git rm` to strip:** deletes files the base holds under a personal path (measured).
- **`git branch` to create the PR branch:** writes upstream config (D-09).
- **Glob pathspecs built from raw path bytes:** always `--literal-pathspecs` and NUL-separated input.
- **Deciding merge resolution with a combined diff or with remerge-diff alone:** each fails one fixture (table in Pattern 3).
- **`git diff-tree` without `--root`** on a root commit: prints nothing.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Applying a commit's delta | tree or patch manipulation in Rust or gix | `git cherry-pick --no-commit` | Merge drivers, rerere, attributes (PRCUT-03) |
| Commit with original author, date, message and signature | `commit-tree` plus manual headers | `git commit -C <c> --no-verify --cleanup=verbatim` | Signing per config, identity handling |
| Auto-merge of two parents | gix merge | `git merge-tree --write-tree` | Same ort engine git used for the real merge |
| Rename and copy detection | similarity code | `git diff-tree -M -C --find-copies-harder` | diffcore thresholds and exact-copy hashing |
| Atomic multi-ref update | sequential `update-ref` calls | `prepare_ref_transaction` | All-or-nothing with compare-and-swap (measured) |
| C-quoting of names | a new escaper | `c_quote` and `c_unquote` | Measured equal to git on every byte value (quote.rs doc) |
| Owner liveness | pid files with timestamps | `File::try_lock` held for the process lifetime | Released by the kernel on any death |
| Ancestry | gix graph walks for the merge rule | `is_ancestor` in `src/git/merge.rs` | Project rule: ancestry goes through git |

**Key insight:** every part of a cut that decides content is git's own behaviour under the user's configuration. wsx's job is ordering, classification and refusing; anything it re-implements will disagree with git exactly where users have customised it.

## Common Pitfalls

### Pitfall 1: Hooks still run under `--no-verify`
**What goes wrong:** a `prepare-commit-msg` hook rewrites each replayed message; `post-checkout` and `post-commit` hooks run in the temp worktree on a detached HEAD.
**Why:** `--no-verify` bypasses only `pre-commit` and `commit-msg` [CITED: githooks(5) 2.56.1, prepare-commit-msg: "it is not suppressed by the --no-verify option"]. Measured: the replayed commit's message became `feat: add b` plus `REWRITTEN BY HOOK`.
**How to avoid:** Open Question 2.
**Warning signs:** a harness scenario whose scratch repository installs a `prepare-commit-msg` hook shows a changed message.

### Pitfall 2: Personal content follows a rename into a shared file
**What goes wrong:** exit 0, clean pick, and the PR commit contains a personal edit inside a shared path.
**Why:** cherry-pick is a three-way merge with the commit's parent as base. The personal file exists in the parent and not on the integration branch, so git pairs it with a similar file added upstream and applies the edit there. Measured [VERIFIED: experiment F1]:
```
$ git cherry-pick --no-commit feature/topic
[exit 0]
default renames, staged vs HEAD: [M|docs/plan.md|A|src/b.txt|]
5:PERSONAL SECRET EDIT
==> LEAK: the personal edit is in docs/plan.md
$ git cherry-pick --no-commit -X no-renames feature/topic
[exit 1]
-X no-renames, staged vs HEAD: [U|.planning/plan.md|A|src/b.txt|]
==> no leak: docs/plan.md untouched
```
**How to avoid:** the leak guard, Open Question 3. The oracle uses the same default pick (cut-pr-branch.sh L199), so the scenario is expected to be a `fixed:` class [ASSUMED until the oracle side is recorded].

### Pitfall 3: Attributes and drivers come from the base, not the source
A merge driver or `.gitattributes` rule added by a not-yet-replayed commit does not apply to earlier picks (measured). Document it; the driver scenario puts the attribute on the integration branch.

### Pitfall 4: Message bytes and encoding
Default cleanup alters whitespace and adds a trailing newline (measured). A commit with an `encoding ISO-8859-1` header is re-encoded to UTF-8 by `commit -C` and loses the header (measured: byte 0xE9 became 0xC3 0xA9). The text is the same, the bytes differ; phase 10's fidelity check must compare decoded messages or accept this.

### Pitfall 5: Leftover files between picks
Stripped personal files stay in the temp worktree and make the next pick fail with exit 128. Reset and clean after every commit (Pattern 4 step 8).

### Pitfall 6: `-l` and `diff.renameLimit`
Without `-l0`, a large commit silently narrows copy detection to modified sources (warning only on stderr, exit 0).

### Pitfall 7: Mapping git failures to the contract
Exit 1 from cherry-pick with unmerged non-personal paths is the refusal (exit 1, `refusal`, git's stderr shown). Every other non-zero exit of any child is `git_failed`, exit 6: bad object, files in the way, signing failure, missing identity (all measured as 128). A missing committer identity is the likeliest in CI; the message is git's "Committer identity unknown".

### Pitfall 8: Preflight for directory and file collisions on the PR name
`refs/heads/a` blocks `refs/heads/a/b` and the reverse. Without a preflight check the D-02 transaction fails at prepare and surfaces as a git failure instead of a refusal naming the blocking branch.

### Pitfall 9: The scoped range walks the whole workspace history
A scoped cut classifies every merge in `source ^base`. On this repository that is 6 merges and 0.19 s, with none flagged, but one sync or land merge whose conflict was resolved to a third value will refuse every scoped cut until that history is on the base (Open Question 6).

### Pitfall 10: Temp worktree side effects
The temp worktree is a full checkout of the base, so smudge filters (for example LFS) run and sparse-checkout settings may apply [ASSUMED: not measured]. Reference-transaction hooks that are not disabled see every ref update of the replay (41 invocations across worktree creation, one pick, one commit and the cleanup in the measurement).

### Pitfall 11: The harness and blob refs
Any scenario that lists `refs/wsx/cut/*` will fail in `observe()` until the observer learns object types. Do this before enabling Rust sides, or every enabled cut scenario fails for an unrelated reason.

## Code Examples

### Hook-silencing options for replay children (if Open Question 2 is accepted)
```
-c core.hooksPath=/dev/null
-c hook.post-checkout.enabled=false
-c hook.post-index-change.enabled=false
-c hook.prepare-commit-msg.enabled=false
-c hook.post-commit.enabled=false
```
Both parts are needed [VERIFIED: measured, experiment G1]:
```
event switches only   ->  1 dir-post-checkout; 1 dir-post-commit; 3 dir-post-index-change; 1 dir-prepare-commit-msg; 41 dir-reference-transaction;
control, no switches  ->  1 cfg-post-checkout ...; 1 cfg-prepare-commit-msg ...; 1 dir-post-checkout; 1 dir-post-commit; 2 dir-post-index-change; 1 dir-prepare-commit-msg; 27 dir-reference-transaction;
hooksPath + switches  -> []
```
`hook.<event>.enabled=false` silences hooks defined in configuration but not the hooks directory, although the manual says "no hooks fire for that event" [CITED: git-config(1) 2.56.1, `hook.<event>.enabled`]. `core.hooksPath=/dev/null` silences the hooks directory, including `reference-transaction` for those children. The final `update-ref --stdin` child gets neither option, so the user's reference-transaction policy still sees the publish.

### Merge-tree output (rule R input)
```
$ git merge-tree --write-tree --no-messages -z --name-only m1 m2 | od -c
0000000   b   e   e   8  ...  3   5   e   8  \0   s   r   c   /   a   .   t
0000060   x   t  \0
[exit 1]
```

### Transaction input (what `prepare_ref_transaction` sends), measured
```
start
option no-deref
create refs/heads/a/b <commit>
option no-deref
create refs/wsx/cut/a/b <blob>
prepare
commit
```

## State of the Art

| Old Approach (oracle) | Current Approach (wsx) | Impact |
|-----------------------|------------------------|--------|
| `git branch -f` then replay in the user's checkout | detached temp worktree, branch created by transaction at the end | no partial branch, checkout untouched, no upstream config |
| `cherry-pick ... \|\| true` | exit code and unmerged paths decide | conflicts refuse (PRCUT-07) |
| `git rm -rf` of a fixed path list | reset of the staged personal paths from the model | base-held files survive; custom personal paths work |
| lenient scope regex (`phase-`, zero padding) | literal scope match (D-04) | recorded deviation |
| hooks in configuration did not exist before git 2.54 | `hook.<name>.event` hooks run beside the hooks directory | silencing needs both mechanisms [CITED: git 2.54.0 release notes, "Hook commands are now allowed to be defined (possibly centrally) in the configuration files"] |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | git 2.54 and 2.55 behave as 2.56.1 did in every measurement, in particular `hook.<event>.enabled` exists on 2.54 | whole document, Open Question 2 | On the minimum git, configuration hooks could still run in the replay; a test under the minimum git is needed, or the minimum rises |
| A2 | D-04's `<type>` is one or more ASCII lowercase letters | Pattern 2 | Subjects such as `Fix(9): ...` or `feat2(9): ...` would be selected or not, differently from the owner's intent |
| A3 | The leak guard's condition is sufficient: a silent leak needs a staged shared path the commit never named | Pattern 4, Open Question 3 | A leak shape outside the condition would pass; the always-`-X no-renames` variant has no such gap |
| A4 | File and module names, record keywords, refusal kind names | Patterns 7 and 9, project structure | Naming only |
| A5 | Lock-file liveness is preferable to `kill(pid, 0)`; the pid-namespace failure of the alternative | Pattern 8 | A simpler pid check might be acceptable; the namespace case was reasoned, not run |
| A6 | Temp-worktree children should use the 600 s merge deadline | Pattern 4 | A 10 s deadline kills slow signing or drivers; too long a deadline delays failure |
| A7 | `-l0` cost is acceptable on large repositories | Pattern 5 | Very large commits could make detection slow |
| A8 | `recut_after_squash_merge` can be enabled in phase 9 as recorded | Pattern 10 | It may need a phase 10 behaviour and stay disabled |
| A9 | Smudge filters and sparse-checkout apply in the temp worktree | Pitfall 10 | Unexpected cost or missing files in large repositories |
| A10 | The oracle leaks in the rename-following case exactly as plain cherry-pick did | Pitfall 2 | The scenario's class would be `regression:` instead of `fixed:` |
| A11 | Empty or unmatchable `--scope` values should be usage errors | Pattern 7 | Behaviour choice for the owner |
| A12 | A leftover temp worktree cannot trip `stale_worktree` or `checked_out_twice` | Pattern 8 | Read from the code, not executed; D-19's test settles it |
| A13 | Classifying merges before creating the worktree gives the stderr the merge scenarios should pin | Pattern 1 | Ordering could be the other way round with a different message |

## Open Questions (RESOLVED)

1. **Stale nested records cannot be deleted in the D-02 transaction (D-01 is owner-confirmed).** (RESOLVED: D-24)
   - What we know: measured, three failing shapes and one working two-transaction shape (Pattern 6).
   - What's unclear: whether the owner accepts a separate transaction immediately before the D-02 transaction. If the second fails, a stale record is gone and nothing else changed.
   - Recommendation: accept; the D-02 guarantee that matters (branch and record exist together or not at all) is intact. Ask the owner before locking the plan.

2. **Hooks: D-10 says none run; design constraint 1 says the user's hooks apply; git runs four.** (RESOLVED: D-25; its git 2.54 part is the owner's decision at the checkpoint of 09-17)
   - What we know: measured which hooks run and what silences them. PRCUT-02's stated reason for `--no-verify` is that rerun hooks "can rewrite messages", and `prepare-commit-msg` does exactly that.
   - What's unclear: whether the operator wants silence (fidelity) or parity with the oracle (which runs them). Whether git 2.54 honours `hook.<event>.enabled` (A1).
   - Recommendation: silence the four events on replay children only, keep reference-transaction hooks on the final publish, and add a scenario with a message-rewriting `prepare-commit-msg` hook as the regression test.

3. **Rename following can leak a personal edit (new; not covered by D-10 or D-12).** (RESOLVED: D-26)
   - What we know: measured leak with default options; `-X no-renames` prevents it; `-X no-renames` turns a legitimate upstream rename into a conflict (`default: exit 0, M src/new.txt`; `-X no-renames: exit 1, U src/old.txt`).
   - Options: (a) always `-X no-renames`: provably closed, but a commit that edits a file renamed upstream can no longer be cut; (b) the leak guard of Pattern 4 step 3: default pick, and re-pick with `-X no-renames` only when a staged shared path was not named by the commit and the commit changes a personal path the base lacks. A legitimate upstream rename with no personal candidate keeps working; the mixed case becomes a conflict refusal.
   - Recommendation: (b), with (a) as the fallback if the operator prefers the simpler rule. Either way a `fixed:` scenario pins it. This extends D-10, so the operator decides.

4. **D-14 as written contradicts `merge_resolution_only_personal_file`.** (RESOLVED: D-27)
   - What we know: the table in Pattern 3. STATE 02-14 says a conflict resolved to develop's side is not an own resolution change and asks phase 9 to confirm.
   - Recommendation: rule R. It keeps D-14's merge-tree comparison, adds the picked-a-side exemption for conflicted paths only, and still catches a merge that reverts a cleanly merged file.

5. **D-18's scoped prune does not exist.** (RESOLVED: D-28) Recommendation: `git worktree remove --force` only. No decision needed beyond acknowledging the wording.

6. **Scoped cuts and merges in the workspace history (D-05).** (RESOLVED: D-31)
   - What we know: the scoped range includes every sync and land merge of the workspace branch; any one with own non-personal resolution changes refuses every scoped cut from then on. This repository has none today.
   - What's unclear: whether the owner wants that refusal (the resolution is content the PR will lack) or wants scoped cuts to classify only merges that are not reachable from the workspace tip.
   - Recommendation: keep D-05 as written for phase 9, make the refusal name the merge and say that it is in the workspace history, and raise it with the owner because this repository's own workflow is scoped cuts from the workspace branch.

7. **D-23 and `scoped_and_unscoped_commits`.** (RESOLVED: D-29) Recommendation: leave it disabled with its existing phase 10 reason; record the exception in the plan so the verifier does not read D-23 literally.

8. **Unscoped cut after `wsx land`.** (RESOLVED: D-30) It refuses with nothing to replay (measured count 0). Recommendation: the refusal message should say that the branch's commits are already in the workspace branch and suggest `--scope`.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| git | everything | yes | 2.56.1 (minimum 2.54) | — |
| rustc, cargo | build | yes | 1.99.1 (pinned in rust-toolchain.toml `channel = "1.99.1"`) | — |
| cargo-nextest | `scripts/check.sh test` | yes | 0.9.152 | — |
| cargo-deny | `scripts/check.sh deps` (only if dependencies change) | yes | 0.22.3 | — |
| cargo-llvm-cov | `scripts/check.sh coverage` (optional) | yes | 0.9.4 | — |
| ssh-keygen, gpg | signing scenarios | yes | present on PATH | — |
| podman | `scripts/check-in-container.sh` | yes | present on PATH | — |
| git 2.54 or 2.55 | confirming A1 on the minimum | no | — | the pinned container image, if its git is older than the host's (not checked) |

Whether the installed tool versions equal the pins in `scripts/install-tools.sh` was not checked; `scripts/check.sh` verifies that when it runs.

**Missing dependencies with no fallback:** none.
**Missing dependencies with fallback:** an older git for A1.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest 0.9.152 through `scripts/check.sh`; harness binary `tests/harness/main.rs`; unit tests in `src/` |
| Config file | `scripts/check.sh` (fixed nextest options), `.config/nextest.toml` not inspected |
| Quick run command | `scripts/check.sh test -E 'test(=cut::self_test::rust)'` (one named test per command, chained with `&&`) |
| Full suite command | `scripts/check.sh all` |

### Phase Requirements → Test Map
Names marked new are proposals; existing scenarios are in `tests/harness/cut.rs` unless noted.

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| PRCUT-01 | scoped replay, `s` and `s-NN`, wherever committed | scenario | `scripts/check.sh test -E 'test(=cut::self_test::rust)'` | exists, disabled |
| PRCUT-01 | scope matcher grammar (literal, no `phase-`, no zero stripping) | unit | `scripts/check.sh test -E 'test(=cut::scope::tests::...)'` | Wave 0 |
| PRCUT-01 | unscoped range, with an update merge in it | scenario | `... 'test(=cut::unscoped_after_update::rust)'` | new |
| PRCUT-01 | default name keeps every hyphenated word (999.146) | scenario | `... 'test(=cut::default_name_keeps_hyphens::rust)'` | new |
| PRCUT-01 | integration merge skipped | scenario | `... 'test(=cut::integration_merged_into_feature::rust)'` | exists, disabled |
| PRCUT-01 | merge with own resolution refuses; picked-a-side passes | scenario | `... 'test(=cut::merge_resolution_adds_personal_file::rust)'` and `... 'test(=cut::merge_resolution_only_personal_file::rust)'` | exist, disabled |
| PRCUT-01 | other merge refuses | scenario | `... 'test(=cut::topic_merge_dropped::rust)'` | exists, disabled |
| PRCUT-02 | personal paths stripped, quoted names | scenario | `... 'test(=cut::quoted_personal_names::rust)'`, `... 'test(=cut::no_gsd_custom_personal_path::rust)'` | exist, disabled |
| PRCUT-02 | personal-only dropped, already applied reported | scenario | `... 'test(=cut::recut_after_squash_merge::rust)'` | exists, disabled |
| PRCUT-02 | rename and unchanged-source copy refuse | scenario | `... 'test(=cut::personal_rename_refuses::rust)'` | new |
| PRCUT-02 | `modified` path change listed | scenario plus contract | `... 'test(=cut::modified_path_listed::rust)'` | new |
| PRCUT-02 | signed per config | scenario | `... 'test(=signing::cut_replay_signed::rust)'` | exists, disabled |
| PRCUT-02 | message kept under a rewriting hook; leak guard | scenario | new | new |
| PRCUT-03 | conflict refuses, no partial branch | scenario | `... 'test(=cut::conflict_leaves_partial_pr_branch::rust)'` | exists, disabled |
| PRCUT-03 | custom merge driver resolves | scenario | `... 'test(=cut::merge_driver_resolves::rust)'` | new |
| PRCUT-03 | git error, panic, interrupt mid-replay: ref unchanged, worktree gone or swept | unit and integration | new (Pattern 8) | new |
| PRCUT-03 | record written with the branch; stale nested record; unknown version; blob absent from `git log --all` | scenario and unit | new | new, needs the blob `Tip` |
| PRCUT-06 | checkout, index, dirty files identical; never pushes; no upstream | scenario | `... 'test(=cut::self_test::rust)'` (its `fixed:` class is the upstream) | exists, disabled |
| PRCUT-06 | dirty refuses; `--allow-dirty` lists | scenario | new | new, needs `Action::Cut.allow_dirty` |
| PRCUT-07 | git's error shown on a failed pick | scenario | `... 'test(=cut::conflict_leaves_partial_pr_branch::rust)'` with a `rust_stderr` pin | exists, disabled |
| D-17 / #47 | missing base remote is exit 4 | scenario | `... 'test(=cut::fork_layout::rust)'` | exists, disabled |
| D-22 | JSON object, schema pin, no-agent-files rule | contract | `... 'test(=contract::every_command_has_a_pinned_schema)'`, `... 'test(=registry::every_command_runs_in_a_repo_without_agent_files)'` | exist; the module path of the test names was not listed with nextest |
| D-19 | leftover does not disturb sync, check, new | unit | new | new |

### Sampling Rate
- **Per task commit:** the task's named tests, one per command, chained with `&&`
- **Per wave merge:** `scripts/check.sh all`
- **Phase gate:** `scripts/check.sh all` green before `/gsd-verify-work`; `scripts/check-in-container.sh` for CI parity

### Wave 0 Gaps
- [ ] `tests/harness/outcome.rs`: blob-aware `Tip` variant and object-type check in `observe()`
- [ ] `tests/harness/action.rs`, `rust.rs`, `oracle.rs`: `allow_dirty` on `Action::Cut`
- [ ] `src/cli/commands.rs`: optional operand and value flag in `CommandSpec`, with `tests/cli.rs` cases
- [ ] `docs/json/cut.v1.schema.json` and its `SCHEMA_PINS` row (pin the blob only when the schema is final: a schema file never changes once pinned)
- [ ] fixtures for the new scenarios (hook-installing repository, merge-driver config, failing-on-second-call signer)
- [ ] a decision on Open Questions 1 to 4, since they change test expectations

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — (fetch credentials are git's; `GIT_TERMINAL_PROMPT=0` as sync) |
| V3 Session Management | no | — |
| V4 Access Control | no | — (single-user local tool; repository ownership is checked at discovery) |
| V5 Input Validation | yes | `git::is_branch_name` for the PR name; scope validation; strict record parser with the version rule; raw-byte paths passed NUL-separated with `--literal-pathspecs`; object ids only as typed `ObjectId` |
| V6 Cryptography | yes, delegated | commit signing is git's (`commit.gpgSign`, `gpg.format`); never hand-rolled |

### Known Threat Patterns for this phase

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Personal content reaches a PR branch through a rename or copy inside a commit | Information disclosure | D-12 detection with `--find-copies-harder -l0` |
| Personal content reaches a shared file through merge rename following | Information disclosure | leak guard or `-X no-renames` (Open Question 3) |
| Personal file committed because a path was quoted or held glob bytes | Information disclosure | `-z` reads, `--literal-pathspecs`, `Model::is_personal` on raw bytes |
| Hook rewrites or observes replayed commits in the temp worktree | Tampering | hook silencing on replay children (Open Question 2) |
| Partial or racing publish | Tampering | one transaction with expected-absent create (measured) |
| Path or ref text interpreted as an option or pathspec magic | Tampering | names validated before use; pathspecs from a NUL file with `--literal-pathspecs` [ASSUMED for pathspec magic such as a leading colon: only glob bytes were measured] |
| Replace refs or grafts altering the selected range | Tampering | existing `history_read` wrappers |
| Printed commands containing ref names | Tampering | `shell_path` and `shell_word` (D-22, 08 D-27) |
| A pushed `refs/wsx/cut/*` blob ref meeting the pre-push guard | Denial of service | guard reports `pushed_not_a_commit` (exit 6); note in `docs/cut.md`; behaviour not executed here |

## Sources

### Primary (HIGH confidence)
- Measurements on git 2.56.1 in scratch repositories, this session: experiments A (hooks), B (ref transactions, blob refs), C (rename and copy detection, cost on this repository's history), D (merge classification fixtures), E (cherry-pick, rerere, merge driver, commit `-C`, signing failure), F (leak, strip, leftovers, ranges, merge-tree output), G (hook switches, legitimate rename, empty reset, two-transaction stale record, exit codes), H (this repository's merges and scopes on a scratch mirror clone)
- Repository files read this session: `.planning/phases/09-pr-cut-replay/09-CONTEXT.md`, `.planning/REQUIREMENTS.md`, `.planning/STATE.md`, `CLAUDE.md`, `AGENTS.md`, `CONTRIBUTING.md`, `Cargo.toml`, `tests/oracle/cut-pr-branch.sh`, `tests/harness/{cut,rust,action,oracle,outcome,scenario,sync,registry,contract,signing}.rs`, `src/cli/{commands,mod}.rs`, `src/exit.rs`, `src/git/{transaction,worktrees,merge,spawn,refs,quote,repo}.rs`, `src/model/mod.rs`, `src/sync/mod.rs`, `src/worktree/new.rs`, `src/guard/mod.rs`, `src/check/mod.rs`, `docs/exit-codes.md`, `docs/json/README.md`
- git 2.56.1 manual pages on this host: git-config(1) (`hook.*`), git-hook(1), githooks(5), git-worktree(1), git-merge-tree(1), git-merge(1) (`no-renames`), git-commit(1), git-check-ref-format(1); release notes 2.54.0 and 2.55.0 under `/usr/share/doc/git/RelNotes`

### Secondary (MEDIUM confidence)
- None. No web source was needed.

### Tertiary (LOW confidence)
- The items in the Assumptions Log.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - no new package; versions read from Cargo.toml and the host
- Architecture: HIGH for git behaviour (measured), MEDIUM for the leak guard, liveness design and test-injection design (reasoned from measured parts)
- Pitfalls: HIGH - each was reproduced, except Pitfall 10 and the guard-on-blob note

**Not done:** the research-plan, classify-confidence and research-store seams were not used, because no question needed an external provider: every claim rests on a local measurement, a file read or the installed manual. The `.planning/graphs/graph.json` graph is stale (about 1100 commits behind) and was not used. Nothing was measured on git older than 2.56.1.

**Research date:** 2026-12-10
**Valid until:** 2027-01-09 for in-repo facts (re-check line numbers if `src/` or `tests/harness/` change first); the git measurements hold for git 2.56.1
