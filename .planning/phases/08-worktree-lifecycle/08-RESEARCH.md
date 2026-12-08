# Phase 8: Worktree lifecycle - Research

**Researched:** 2026-12-08
**Domain:** git worktree/branch lifecycle in a Rust CLI (wsx): new / update / land / rm, `refs/wsx/` records, landed-change detection
**Confidence:** HIGH for codebase facts and the git behaviours measured below; MEDIUM for the D-16 algorithm's coverage beyond the measured cases

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
### Owner-scoped additions (decided by the owner 2026-12-08, not by this discussion)
- **D-01:** #42 is fixed in this phase, before the new in-process worktree tests land:
  `rerun_scrubbed` (`src/git/testing.rs`) always re-executes with a scratch `HOME` and
  `XDG_CONFIG_HOME`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL` pointed at an empty scratch
  file, and `GIT_CEILING_DIRECTORIES` cleared, all set on the child (CLAUDE.md bans
  `set_var`). Of the issue's two options this one covers every in-process test, not only phase 8's.
  A control with a hostile global config file must change a discovery result when the scrub is
  removed.
- **D-02:** #43: every scratch-clone fixture or control in this phase (and the existing 06-06 one) that
  commits sets `maintenance.auto=false` (`-c` on the command or `GIT_CONFIG_*` env on the child).
- **D-03:** #44: `git::Error::ForeignOwner`'s Display renders the path through `shell_word`
  (`src/git/quote.rs`) with the placeholder fallback used elsewhere; a paste test with a
  `$(touch marker)` path proves no marker is created, and the old unquoted form is the control that
  must create it.

### Record of wsx-made branches (WTREE-05, CONF-05, SC5)
- **D-04:** `wsx new` records each branch it creates or attaches as the ref
  `refs/wsx/new/<branch>` (branch name exactly as given, slashes nest), pointing at the workspace
  commit the branch was created from, written with `git update-ref` with expected old value
  absent and a reflog. It sits beside `refs/wsx/synced/<workspace-branch>` (07 D-01) and cannot
  collide with it. — **Reversibility:** one-way — once written in users' repos, renaming needs
  `wsx migrate` to move it, and phase 9's cut records build beside it.
- **D-05:** The set of short names under `refs/wsx/new/` is the recorded set passed to model
  resolution (`src/model/mod.rs` `recorded`), replacing the empty set in `src/check/mod.rs` and
  `src/guard/mod.rs`. A hand-made branch with the same name has no record and is treated as
  hand-made (SC5). An end-to-end test proves a `wsx new` branch under `workspace/` is not a
  candidate, with the record deleted as the control that makes it one.
- **D-06:** `wsx rm` deletes the record with the branch. A record whose branch no longer exists is
  ignored by candidate selection and removed by the next `wsx rm <branch>` (reported, exit 0).

### wsx new (WTREE-01..03, CONF-06, SC1–2)
- **D-07:** Sync runs first through the phase-7 sync code. A sync refusal (exit-1 kinds) or a failed
  fetch (exit 6) is reported as a warning line and a `sync` field in the JSON payload, and `new`
  continues from the current workspace tip. Errors that would also stop `new` itself (model or
  config, exit 4/5) stop it. `--no-sync` skips sync entirely.
- **D-08:** The worktree path is `<wsx.worktreeDir>/<branch>` with the branch name as given, so
  `feature/x` nests (`.worktrees/feature/x`), as recorded for `worktree::self_test` (02-07). The
  name is validated with git's branch-name rules (`git check-ref-format --branch`); an invalid name
  is a usage error before anything is read or created. No name pattern or template is imposed
  (CONF-06).
- **D-09:** WTREE-02's "tracks at least one personal path" counts tracked files under the manifest's
  declared `only` paths at the workspace tip. The built-ins (`.wsx.conf`, the worktree dir) do not
  count, since `.wsx.conf` alone would make the check always pass. This generalises the oracle's
  `.planning/` check (`tests/oracle/phase-worktree.sh` L68–74). Refusal exits 1 naming the
  workspace branch. — flagged for plan review: the literal reading (built-ins count) is the
  alternative.
- **D-10:** Re-run: an existing worktree for the branch is reported with its path, exit 0; its branch
  is fast-forwarded to the workspace tip only when it has no commits of its own (`merge --ff-only`
  semantics, never forced); with commits of its own it is left as is and reported as started (not an
  error, unlike the oracle's exit 1). An existing branch with no worktree is attached
  (`git worktree add <path> <branch>`) and recorded if unrecorded.

### wsx update / wsx land (WTREE-03, WTREE-06, SC2–3)
- **D-11:** `wsx update <branch>` runs in that branch's worktree: refuses a dirty worktree by 07 D-07's
  rule (tracked changes only, in-progress operations per 07 D-12), merges the workspace branch with
  `--no-edit`, and on a conflict refuses with exit 1 and leaves git's conflict state in place, naming
  the worktree and `git merge --continue` / `--abort`.
- **D-12:** `wsx land <branch>` proves origin by ancestry only, as WTREE-06 states: the branch
  contains a commit on the workspace branch and not on `<base-remote>/<integration>` (local
  integration ref with no base remote, 04 D-04). It does not require a `refs/wsx/new/` record, so a
  hand-made branch off the workspace branch can land. It runs in the workspace worktree with sync's
  dirty-tree and conflict rules (07 D-07, D-08, D-12; conflict left in place there, aborted only when
  proven its own elsewhere per 07.1 #22).
- **D-13:** Ancestry reads go through the git binary, not gix `merge_base` (07 D-14).

### wsx rm (WTREE-04, SC4)
- **D-14:** `rm` acts only on branches with a `refs/wsx/new/` record (WTREE-05: identified by
  records, never names); an unrecorded branch is refused (exit 1) unless `--force`.
- **D-15:** `rm` does not fetch; it judges "landed on the integration branch" against the local
  `<base-remote>/<integration>` ref, and the not-landed refusal says to run `wsx sync` if the PR was
  merged recently. Fail-safe: a stale ref can only refuse.
- **D-16:** "Every non-personal change has landed" is judged on the branch's changes since its fork
  from the workspace branch with personal paths removed: matched by patch-id (per commit, and the
  combined diff so a squash merge counts), falling back to content (each changed non-personal path is
  identical at the integration tip). Research picks the exact algorithm and must cover squash,
  rebase-merge and a later integration edit to the same file (that last one refuses; `--force`).
- **D-17:** `--force` overrides dirty, unmerged, unlanded and unrecorded refusals and prints what it
  discards: dirty paths, and commits not on the workspace branch or not landed. Removal is
  `git worktree remove` (with `--force` only under `--force`), then branch delete, then record delete.

### Command contract
- **D-18:** `new`, `update`, `land` and `rm` join the `COMMANDS` table (`src/cli/commands.rs`)
  with pinned v1 schemas under `docs/json/`, IF-01/IF-02 like `sync`. Refusals exit 1 and report
  `refusal: {kind, message}` beside the normal fields, with no `error` key (07 D-15). Field names
  are the planner's.

### Claude's Discretion
- **D-19:** Fixed merge messages mirror sync's form (07 D-09): `land` writes
  `chore: land <branch> into <workspace-branch>`, `update` writes
  `chore: sync <workspace-branch> into <branch>`, bare branch names, `--no-edit`.
- **D-20:** The model is resolved before any other repo read, as in sync (07 D-14). Every printed fix
  command quotes paths with `shell_word` (the #44 class).
- **D-21:** Harness: `worktree::rm_after_squash_merge` and the other phase-8 rust_only scenarios get
  their Rust side enabled; the record ref gets a Rust-side-only expectation with a negative control,
  as 07 D-18 did for the sync record.

### Deferred Ideas (OUT OF SCOPE)

- `wsx cut` records under `refs/wsx/` — phase 9
- GUARD-04 pre-commit guard allowing personal paths on recorded branches — its own phase
- #47 cut exit 128 — phase 9

### Reviewed Todos (not folded)
- "Re-verify Phases 1-3 and 03.1 before milestone audit" (score 0.9) — keyword match only (planning); a milestone-audit task, not worktree lifecycle.
- "Re-check Dependabot after first merge to main" (score 0.6) — keyword match only; tooling follow-up tied to a merge to main.
</user_constraints>

<phase_requirements>
## Phase Requirements

Requirement text verbatim from `.planning/REQUIREMENTS.md:79,91-100` [VERIFIED: read this session].

| ID | Description | Research Support |
|----|-------------|------------------|
| WTREE-01 | `wsx new <branch>` syncs the workspace (WSYNC-01; skipped with `--no-sync`, and reported rather than fatal when sync refuses) and creates the branch and its worktree **from the workspace branch**. It never reads ROADMAP.md or any other planning file | Pattern 1 (calling `sync::run`), Challenge C1 (which sync errors are non-fatal), CLI flags (Pitfall 6) |
| WTREE-02 | Before creating anything, `wsx new` asserts the workspace branch tracks at least one personal path, and refuses otherwise | Pattern 2 (D-09 via `Repo::list_tree` + `covers`), Challenge C5 |
| WTREE-03 | Re-run reports path, exit 0, ff only with no own commits; existing branch attached; `wsx update` real merge, refuses on conflict leaving git's state | Pattern 3 (re-run/attach), Pattern 4 (shared merge step), Pitfalls 4, 8 |
| WTREE-04 | `wsx rm` refuses dirty; refuses unless merged into workspace AND every non-personal change landed (patch-id or content); `--force` overrides and prints discards | Pattern 5 (landed algorithm, measured), Pitfalls 1-3, Challenges C2, C3, C6 |
| WTREE-05 | `wsx new` records under `refs/wsx/`; guard, `rm`, `status` identify branches by records | Pattern 6 (record + recorded set inside `resolve`'s one listing), Pitfall 5 |
| WTREE-06 | `wsx land` `--no-ff`, fixed message, `--no-edit`; proves origin by a commit on workspace and not on `<base-remote>/<integration>`; dirty/conflict as WSYNC-01/02 | Pattern 4 (reuse sync's merge step), Pattern 7 (origin proof) |
| CONF-06 | Branch names chosen by the caller; no phase concept or template; worktrees under `wsx.worktreeDir` (default `.worktrees/`) named after the branch | D-08 + Pitfall 7 (`check-ref-format --branch` expands `@{-1}`; use `git::is_branch_name`) |
| #42 / #43 / #44 | owner-added fixes | Pattern 8 (scrub env set, controls), Challenge C4 (`shell_path` not `shell_word`) |
</phase_requirements>

## Project Constraints (from CLAUDE.md / CONTRIBUTING.md)

- Gate: `scripts/check.sh all` (fmt, clippy, test); `scripts/check.sh deps` when a dependency changes; `scripts/check-in-container.sh` is the pinned-image gate [VERIFIED: CLAUDE.md].
- One named test: `scripts/check.sh test -E 'test(=module::name)'`; one test per command chained with `&&`; never `-E 'test(=a) | test(=b)'` (a wrong name passes) [VERIFIED: CLAUDE.md].
- `std::env::set_var`/`remove_var` banned by `clippy.toml`; environment only via `Command::env` on the child [VERIFIED: CLAUDE.md; CONTRIBUTING.md "Design constraints" 6].
- History changes (merge, branch and worktree creation, commit, fetch) go through the `git` binary; gix only reads; never write shared branches, never push; never prompt; Linux and git 2.54+ [VERIFIED: CONTRIBUTING.md "Design constraints" 1-4].
- AI change acceptance: a regression test failing before the change, an assertion at a stable boundary, proof it fails for the intended reason, `check.sh all` clean, independent review; tests that grep implementation text or reproduce the algorithm are rejected [VERIFIED: CONTRIBUTING.md "AI change acceptance"].
- Python `bin/wsx` and `tests/sandbox.sh` are frozen; no `cargo init`/`cargo new`; the container mounts the checkout read-only, so a writing check uses a scratch dir [VERIFIED: CLAUDE.md].
- Workspace-branch rules (AGENTS.md): commit subjects `type(08-MM): ...`; new ignore lines at the top of `.gitignore`; nothing that must reach develop under `scripts/workspace/` [VERIFIED: AGENTS.md].
- No project skills directory exists (`.claude/skills`, `.agents/skills` absent) [VERIFIED: ls this session].

## Summary

Phase 8 is almost entirely composition of machinery phase 7 already built: `sync::run` (callable as is from `new`), the merge step with its own-merge proof and cross-worktree abort (`merge`, `failed_merge`, `verified_merge`, `abort_and_verify`, `holder_checks`, all private in `src/sync/mod.rs`), `Repo::merge_in` (already `--no-ff --no-edit` with a caller-chosen message and branch), `Repo::update_ref`/`update_ref_logged` (create-only when `old` is `None`), `Repo::is_ancestor`, `Repo::worktree_list`, `tracked_changes`, `pending_operation`, `list_tree`, `tree_diff`, `Model::personal_paths`/`is_personal`, and `shell_word`/`shell_path`. The one genuinely new algorithm is `rm`'s landed check (D-16), measured below on git 2.56.1.

Measurement of D-16 (squash, concurrent edits, later edit, rebase-merge, partial landing) shows: combined patch-id catches squash merges even when integration also edited the same file elsewhere; per-commit patch-id catches rebase-merges; content equality catches both only when nothing else touched those files. A **later integration edit after a squash does not refuse** under patch-id matching (the squash commit still matches), which contradicts the expectation written into D-16; this is a decision challenge (C2), and the measured behaviour is the semantically correct one.

Three integration hazards the CONTEXT does not mention: (1) the harness scenario `rm_after_squash_merge` builds `feature/topic` with plain `git worktree add`, so under D-14 (unrecorded refused) its expected exit 0 becomes a refusal unless the fixture writes the record (C3); (2) the recorded set must be read inside `resolve`'s existing single `for-each-ref` child, because `resolve_spawns_four_git_children_in_its_own_worktree` pins the child count and 07 D-14 requires the model before any other read; (3) `sync::run` also passes an empty recorded set (`src/sync/mod.rs:248`), a third call site besides check and guard.

**Primary recommendation:** extract sync's merge step into a `pub(crate)` function parameterised by (holder worktree, branch, message, tip, previous tip) and reuse it unchanged for `land` and `update`; fold `refs/wsx/new/` into `resolve`'s listing; implement `rm`'s landed check as content-first, then combined patch-id, then per-commit patch-id, all through the git binary with `--literal-pathspecs`.

## Architectural Responsibility Map

Single-binary CLI; the "tiers" are the crate's modules and the git binary.

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| argv grammar incl. `--no-sync`, `--force` | `src/cli/` (`commands.rs` table, `mod.rs` parser) | contract tests | Table is data-only and read by `tests/harness/contract.rs` via `#[path]` |
| Model resolution + recorded set | `src/model/` (`resolve`) | `src/git/refs.rs` `list_refs` | One listing child; model first (07 D-14) |
| Sync before `new` | `src/sync/` `run` | — | Existing; `new` interprets its result |
| Merge step (land, update) | extracted from `src/sync/mod.rs` | `src/git/merge.rs` `merge_in` | Own-merge proof and cross-worktree abort already proven there (07.1 #22) |
| Worktree add/remove, branch create/delete | git binary via new `Repo` helpers in `src/git/worktrees.rs` | — | Design constraint 1 |
| Records `refs/wsx/new/<branch>` | git binary `update-ref` (`Repo::update_ref_logged`) | — | CAS with expected-old, reflog |
| Landed check (rm) | new module (e.g. `src/worktree/landed.rs`) | git `merge-base`, `diff-tree --stdin -p`, `patch-id --stable`; gix `tree_diff` for content | Ancestry and diffs via git binary (D-13) |
| JSON/human output | per-command `report.rs` | `docs/json/*.v1.schema.json`, pins in contract tests | IF-01/IF-02 as sync |

## Standard Stack

No new dependency is needed or recommended. Everything is in-tree or the git binary.

| Component | Version | Purpose | Source |
|-----------|---------|---------|--------|
| git binary | 2.56.1 on this host; floor 2.54 | worktree, merge, update-ref, merge-base, diff-tree, patch-id | [VERIFIED: `git --version` this session; CONTRIBUTING.md constraint 4] |
| gix | pinned in Cargo.lock | reads only (`tree_diff`, discovery) | [VERIFIED: CONTRIBUTING.md constraint 1] |
| strum | already a dev/test dep (07.1 commit 7d7f06e "count error variants with strum") | variant counts in `exit.rs` tests | [VERIFIED: git log this session] |

## Package Legitimacy Audit

No external packages are installed by this phase. **Packages removed:** none. **Packages flagged:** none.

## Architecture Patterns

### System Architecture Diagram

```
argv ──► cli::parse (+ per-command flags) ──► dispatch
   new <b> [--no-sync]:
      is_branch_name(b)? ─no─► usage exit 2
      model::resolve (recorded = refs/wsx/new/* from the same listing) ─err 3/4/5─► stop
      [--no-sync? skip] sync::run ─Ok(refused) / fetch failure─► warning + "sync" JSON field, continue
                                  └─other Err─► stop with its class
      model::resolve again (fresh workspace tip)
      WTREE-02: list_tree(workspace tip) ∩ only-paths empty? ─► refusal exit 1
      worktree_list: worktree on refs/heads/b? ─yes─► report path; ff-only if tip ⊂ workspace; exit 0
                     branch exists, no worktree? ─► git worktree add <path> b ; record if absent
                     else ─► git worktree add -b b <path> <workspace tip> ; update-ref refs/wsx/new/b (create-only)
   update <b>:  resolve ─► worktree of b ─► dirty/op checks ─► shared merge step(holder=b's worktree, msg D-19, tip=workspace tip)
   land <b>:    resolve ─► origin proof (Pattern 7) ─► holder_checks(workspace) ─► shared merge step(holder=workspace worktree, msg D-19, tip=b tip)
   rm <b> [--force]: resolve ─► record? ─► dirty (tracked+untracked+op) ─► merged into workspace? ─► landed (Pattern 5)
                     ─► git worktree remove ─► branch delete (CAS) ─► record delete (CAS)
```

### Recommended structure

```
src/
├── cli/commands.rs     # + New, Update, Land, Rm; + a per-command flags field
├── worktree/           # new: mod.rs (new/update/land/rm runs), landed.rs, report.rs
├── sync/mod.rs         # merge step + holder_checks made pub(crate), message/branch as parameters
├── git/worktrees.rs    # + worktree_add, worktree_remove, untracked_paths helpers (git binary)
└── model/mod.rs        # resolve lists refs/wsx/new/ in its one listing
docs/json/{new,update,land,rm}.v1.schema.json
```

### Pattern 1: calling sync from `new`
`sync::run(repo, git) -> Result<Report, model::Error>` [VERIFIED: src/sync/mod.rs:245]. A refusal is `Ok(report)` with `report.refuses()` true (`Outcome::Refused(_)`, src/sync/mod.rs:122-126). A failed fetch is **not** a refusal: it propagates with `?` from `repo.fetch_branch(...)` (src/sync/mod.rs:338-339) as `git::Error::GitFailed` (or `GitTimedOut`), exit class 6 [VERIFIED: src/exit.rs `of_git`]. Exit 6 also covers `MergeNotAborted`, `MergeUnverified`, `MergeTimedOut`, `RecordNotWritten`, `WorktreeStateUnreadable` (src/exit.rs `of_git`), which leave the workspace worktree in a state `new` must not paper over. See Challenge C1.

### Pattern 2: WTREE-02 personal-path check (D-09)
`Model::builtins()` returns `[MANIFEST_NAME, self.worktree_dir.as_slice()]`; `personal_paths()` = builtins then each `EntryKind::Only` path [VERIFIED: src/model/mod.rs:878-896]. `MANIFEST_NAME: &[u8] = b".wsx.conf"`, `DEFAULT_WORKTREE_DIR: &[u8] = b".worktrees"` [VERIFIED: src/model/mod.rs:43,46]. `EntryKind` is `Only` | `Modified` [VERIFIED: src/model/manifest.rs:20-25]. `check::carried_only_paths` already filters only-paths not covered by a builtin with `covers` (src/check/mod.rs, after `run`); reuse that filter, then one `Repo::list_tree(git, &model.workspace_tip)` child (src/git/trees.rs:130) and count entries covered by any remaining only-path. Use the model's `workspace_tip` id, not a ref re-read.

### Pattern 3: re-run and attach (D-10)
- Find the worktree from `Repo::worktree_list` (src/git/worktrees.rs:40) by `entry.branch == refs/heads/<b>` (exact full ref, STATE: "read as exactly `refs/heads/<branch>`").
- "No commits of its own" = `is_ancestor(branch_tip, workspace_tip)` (src/git/merge.rs:75). Then `git merge --ff-only <workspace tip id>` **in that worktree** (moving the ref with update-ref would desync its index). A dirty worktree can make ff-only fail; report "not fast-forwarded" and still exit 0 (WTREE-03: "never fails because work has started").
- Attach: `git worktree add <path> <b>` refuses when `<b>` is checked out elsewhere: measured `fatal: 'develop' is already used by worktree at '...'` [VERIFIED: experiment below]. Report that as a refusal naming the holder.

### Pattern 4: one merge step for sync, land and update
`Repo::merge_in(git, worktree, branch, message, tip)` runs `MERGE_ARGS` = `"merge", "--no-edit", "--no-ff", "--no-log", "--no-squash", "--commit", "--no-autostash", "--strategy=ort"` plus `-m <message> <tip>`, and neutralises `branch.<branch>.mergeOptions` [VERIFIED: src/git/merge.rs:411-456, 698-708, 782-791]. It already is the WTREE-06 merge. The sync-specific parts are only in `sync::merge` (src/sync/mod.rs:844), which builds the message from `model` and the branch ref from `model.workspace_branch`. Recommended surgical change: give `merge` (and `failed_merge` 991, `verified_merge` 885, `merge_error`, `abort_and_verify` 1109, `holder_checks` 622) `pub(crate)` visibility and take `branch`/`message` as parameters; sync passes its own. `verified_merge` checks parents `[previous_tip, tip]`, which is right for land (workspace tip, branch tip) and update (branch tip, workspace tip). This also brings WR-05 (STATE.md:355: a failed check around a merge left in another worktree gives plain `git_failed`) into land/update unchanged; land runs from a feature worktree, so "elsewhere" is its normal case.

### Pattern 5: rm's landed check (D-16), measured
Inputs: B = branch tip, I = local integration tip (`model.integration.tip`, no fetch, D-15), W0 = record target.
1. `base = git merge-base I B` (git binary, `history_read` style). None ⇒ not landed.
2. P = paths in gix `tree_diff(base, B)` with `!model.is_personal(path)`. Empty ⇒ landed.
3. Content: R = paths of P that differ in `tree_diff(B, I)`. Empty ⇒ landed.
4. Combined: patch-id of `git --literal-pathspecs diff-tree -p --no-renames base B -- P` ∈ S, where S = patch-ids of `git rev-list --no-merges base..I | git diff-tree --stdin -p --no-renames` piped to `git patch-id --stable` ⇒ landed.
5. Per-commit: every non-empty filtered patch of `git rev-list --no-merges B --not I W0` (fed to `git --literal-pathspecs diff-tree --stdin -p --no-renames -- P`) has its patch-id in S ⇒ landed.
6. Otherwise refuse, listing R (the --force discard list).

Measured on git 2.56.1 (fixture: develop with a.txt, b.txt; workspace adds `.planning/p.md`; feature c1 edits a.txt line 2 and `.planning/p.md`, c2 edits b.txt line 5; personal path filtered out) [VERIFIED: `target/gsd/08-research/exp.sh` output this session]:

```
A squash: combined=yes per-commit=no content-differs=[]
B concurrent far edit then squash: combined=yes per-commit=no content-differs=[a.txt ]
C concurrent near edit then squash: combined=no per-commit=no content-differs=[a.txt ]
E squash then later edit same line: combined=yes per-commit=no content-differs=[a.txt ]
F rebase-merge: combined=no per-commit=yes content-differs=[]
H nothing landed: combined=no per-commit=no content-differs=[a.txt b.txt ]
J only c1 landed: combined=no per-commit=no content-differs=[b.txt ]
```
Readings: content alone misses B (and E); combined patch-id is what makes a squash count when develop touched the same file outside the hunk's 3-line context; C (develop edited a line inside the hunk context before the squash) refuses under every method: a false refusal, fail-safe, `--force` is the way out. E is Challenge C2. `diff-tree --stdin -p` output is accepted by `patch-id` (it printed `<patch-id> <commit>` pairs), so each side costs one diff-tree child and one patch-id child. Filtering needs `--literal-pathspecs`: without it the pathspec `star/*` matched `star/*` and `star/t`; with it only `star/*` [VERIFIED: exp3.sh output]. `git diff` has no `--pathspec-from-file` (usage error) [VERIFIED: exp3.sh], so paths go on argv after `--`. Use plumbing `diff-tree`, never porcelain `git diff`/`git show`, so `diff.*` UI config cannot change the patch text.

### Pattern 6: records and the recorded set (D-04..D-06)
- Write: `update_ref_logged(git, b"refs/wsx/new/<b>", &fork, None, reason)` [VERIFIED: src/git/merge.rs:106-138]; `None` old ⇒ create-only. Measured: a second create fails `cannot lock ref 'refs/wsx/new/feature/y': reference already exists` [VERIFIED: exp.sh]. `refs/wsx/new/feature/y` nests under slashes as expected.
- Order: `git worktree add -b` first, record second; a record failure reports the branch as created but unrecorded with the printed `git update-ref` fix (quoted with `shell_word`). Record-first would leave a record for a branch that never existed if `worktree add` fails.
- Attach of a hand-made branch: the fork commit to record is `merge-base(branch, workspace tip)` [ASSUMED: D-04 says "the workspace commit the branch was created from", which is unknowable for a hand-made branch].
- Read: `resolve` lists `CANDIDATE_PREFIXES` = `[b"refs/heads/workspace/", b"refs/heads/personal/"]` [VERIFIED: src/model/mod.rs:528] in one `for-each-ref` child (`list_refs`, src/model/mod.rs:440-470). Add `refs/wsx/new/` to that same pattern list when inferring and union its short names into `recorded` inside `resolve`; a separate listing would break `resolve_spawns_four_git_children_in_its_own_worktree` (src/model/mod.rs:4530) and 07 D-14's model-first order. Replace the three empty sets: `src/check/mod.rs:120`, `src/guard/mod.rs:133`, `src/sync/mod.rs:248` [VERIFIED: rg this session] (CONTEXT names only the first two). `candidates` already accepts only direct children of the prefixes (`!rest.contains(&b'/')`, src/model/mod.rs:553-571).

### Pattern 7: land's origin proof (D-12)
"Contains a commit on the workspace branch and not on `<base-remote>/<integration>`" = `git rev-list -n 1 <merge-base --all B W> --not I` non-empty (two git children). A branch made from integration has all merge bases with W on I ⇒ empty ⇒ refused; one made before the last sync still shares the pre-sync workspace commits ⇒ accepted. With no base remote, I is the local integration branch (04 D-04). [ASSUMED: command shape; the property follows from WTREE-06's wording; prove with the named tests below.]

### Pattern 8: #42 scrub env and controls
Current `rerun_scrubbed` re-executes only when the runner holds a variable from `git rev-parse --local-env-vars`, and then passes the runner environment minus those [VERIFIED: src/git/testing.rs:1083-1123]. That list on git 2.56.1 is `GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_CONFIG GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT GIT_OBJECT_DIRECTORY GIT_DIR GIT_WORK_TREE GIT_IMPLICIT_WORK_TREE GIT_GRAFT_FILE GIT_INDEX_FILE GIT_NO_REPLACE_OBJECTS GIT_REPLACE_REF_BASE GIT_PREFIX GIT_SHALLOW_FILE GIT_COMMON_DIR` [VERIFIED: command output this session]. The scratch env every git child already gets sets `HOME`, `GIT_CONFIG_GLOBAL=<home>/.gitconfig`, `GIT_CONFIG_NOSYSTEM=1`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, `GIT_CEILING_DIRECTORIES` [VERIFIED: src/git/testing.rs:124-140].

Recommended child env for D-01: runner env, minus the local-env-vars list, minus `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_KEY_*`/`GIT_CONFIG_VALUE_*`, `GIT_CEILING_DIRECTORIES`, `GIT_DISCOVERY_ACROSS_FILESYSTEM`; plus `HOME` and `XDG_CONFIG_HOME` at a scratch dir, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL` at an empty scratch file, and the existing `WSX_TEST_RERUN=1`. In the child (`WSX_TEST_RERUN` set) return `false` as today. The scratch home must outlive the child: create it under the test's own scratch tree or the target tmpdir, not `/tmp`.
Controls: (a) `GIT_CEILING_DIRECTORIES` = the fixture's worktree root and discovery from a subdirectory: in-process discovery honours it (`refuse_at_ceiling` reads `std::env::var_os("GIT_CEILING_DIRECTORIES")`, src/git/repo.rs:281-285), so unscrubbed it must fail and scrubbed it must find the fixture; (b) for "a hostile global config file" D-01 asks for: `safe.directory = *` in `$HOME/.gitconfig` beside a `ForeignOwned` fixture changes in-process discovery from `ForeignOwner` to success [ASSUMED: gix honours global `safe.directory`; prove with the control's own unscrubbed run, which must flip].
Note: `discovering_suites_are_the_modules_that_rerun_scrubbed` scans only `src/git` and `src/model` (src/git/testing.rs, after line 1437); `src/sync`, `src/check`, `src/guard` and any new `src/worktree` callers are outside its scan.

### Anti-Patterns to Avoid
- Reading the recorded set with its own `list_refs` child before `resolve` (breaks model-first and the four-children test).
- `git check-ref-format --branch <name>` for D-08: it expands `@{-1}` to the previous branch (measured: printed `feature/x`) [VERIFIED: exp.sh]. Use `git::is_branch_name` (src/git/refs.rs:59), already measured to agree with git and refusing `HEAD` and a leading `-`.
- `git branch -d`: judges "merged" against the current HEAD, not the workspace branch (measured: `error: the branch 'feature/x' is not fully merged` from develop) [VERIFIED: exp.sh].
- Porcelain `git diff`/`git show`/`git log -p` for patch-ids (user `diff.*` config reaches them).
- Moving a checked-out branch with `update-ref` for the re-run fast-forward.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Merge + own-merge proof + abort elsewhere | a new merge wrapper for land/update | sync's merge step (Pattern 4) | 07.1 #22 edge cases already tested (refused-to-start, user's merge of same tip, unreadable state) |
| Dirty-tree / in-progress detection | status parsing | `tracked_changes` (src/git/worktrees.rs:54), `pending_operation` (:65) | 07 D-07/D-12 semantics incl. submodules |
| Untracked list for rm | new parser | `UNTRACKED_ARGS` = `"ls-files", "--others", "--exclude-standard", "-z"` (src/git/merge.rs:568) | same NUL framing |
| Branch-name validation | regex | `git::is_branch_name` | measured against git |
| Shell-quoted fix commands | format! with display | `shell_word` (refs), `shell_path` (paths) | #44 class |
| Patch equivalence | diff text comparison | `git patch-id --stable` | ignores line numbers/whitespace as git defines |

## Common Pitfalls

### Pitfall 1: `git worktree remove` refuses untracked files, not only tracked changes
Measured: a worktree with only an untracked file: `fatal: '...' contains modified or untracked files, use --force to delete it`; with only an ignored file it removed the worktree and the ignored file [VERIFIED: exp.sh, exp2.sh]. So rm's own dirty check must include untracked non-ignored files (07 D-07's "tracked changes only" is sync's rule, not enough here), or rm hits exit 128 → `git_failed`. Ignored files are deleted without `--force` (Challenge C6).

### Pitfall 2: locked worktrees need `--force --force`
Measured: `git worktree remove --force` on a locked worktree still fails `cannot remove a locked working tree`; `-f -f` removes it [VERIFIED: exp2.sh]. D-17's single `--force` does not cover it. Recommend refusing a locked worktree by name with `git worktree unlock <path>` printed (a lock is deliberate).

### Pitfall 3: deleting a branch checked out elsewhere
`update-ref -d refs/heads/<b>` deletes a branch even when another worktree has it checked out, leaving that worktree's HEAD unborn [ASSUMED: standard update-ref behaviour; add a test]. rm must check `worktree_list` for any holder of `refs/heads/<b>` other than the worktree it removes, and refuse. Delete with `update-ref --no-deref -d refs/heads/<b> <tip read>` (CAS), not `git branch -D` (no expected value).

### Pitfall 4: update with no own commits makes a merge commit
`MERGE_ARGS` forces `--no-ff`; `update` on a branch with no commits of its own would create a needless merge where re-run `new` fast-forwards. Decide (Open Question 2).

### Pitfall 5: stale records hide a real workspace branch
A record `refs/wsx/new/workspace/x` whose branch was deleted by hand still removes `workspace/x` from candidates if the user later creates a real `workspace/x`. D-06 says such records are "ignored", but the recorded set is names, not branch existence. Recommend: a record counts only when its branch exists and the record's commit is an ancestor of the branch tip [ASSUMED: needs one extra check inside resolve; keep within the one listing by comparing ids is not enough, so it costs an ancestry child only when a recorded name is also a candidate].

### Pitfall 6: CLI grammar has no per-command flags
Parser: "every other argument an operand"; only `--json` is a flag (src/cli/mod.rs:1-12, 37, parse). `--no-sync`/`--force` need a `flags` field in `CommandSpec` (src/cli/commands.rs:22-33) and the literal in `tests/harness/contract.rs:2283-2288` updated. A branch operand cannot start with `-` (`is_branch_name`), so flags never collide with names.

### Pitfall 7: worktree base directory
The oracle uses `git rev-parse --show-toplevel` (current worktree) [VERIFIED: tests/oracle/phase-worktree.sh]; run from a feature worktree it would nest worktrees inside it. The harness runs from `work` (main) and expects `work/.worktrees/feature/phase-1` [VERIFIED: tests/harness/worktree.rs WSX_CHECKOUT]. Recommend the main worktree root (first `worktree_list` entry) as the base [ASSUMED].

### Pitfall 8: harness `rust_enabled` needs `rust_stderr` on non-zero cases
"under `rust_enabled` that also requires a `rust_stderr` reason on every case expecting a non-zero exit" [VERIFIED: tests/harness/scenario.rs:697-706]. rm's counterpart (exit 1) needs one. New scenarios that sync also need `.rust_refs(record_at(...))` for the sync record plus the `refs/wsx/new/` record (`Case::rust_refs`, tests/harness/scenario.rs:160-164).

## Open Questions / Decision Challenges (RESOLVED)

**C1. D-07 "a failed fetch (exit 6) is a warning" cannot be keyed on the exit code.** RESOLVED: D-25. Evidence: Pattern 1: exit 6 also covers `merge_not_aborted`, `merge_unverified`, `merge_timed_out`, `record_not_written`, `worktree_state_unreadable` (src/exit.rs). Recommendation: continue only on `Ok(report)` with `refuses()`, and on an `Err` that is the fetch child's failure (identified in sync by a typed marker, e.g. a `sync::fetch_failed(&err)` predicate matching `GitFailed`/`GitTimedOut` whose `argv` starts with `FETCH_ARGS`, src/git/merge.rs:751-758); every other `Err` stops `new` with its class. Needs the owner's confirmation since it narrows D-07.

**C2. D-16 says "a later integration edit to the same file ... refuses"; measured, it does not under patch-id matching.** RESOLVED: D-22. Case E above: squash then a later edit of the same line ⇒ combined patch-id still matches ⇒ landed. The change did land; refusing would block `rm` forever after any follow-up edit. Recommendation: keep patch-id matching and restate D-16's third case as "a concurrent edit inside the squashed hunk's context refuses" (case C, measured refusing). Owner decides.

**C3. D-14 (unrecorded refused) vs the recorded harness scenario `rm_after_squash_merge`.** RESOLVED: D-26. Its fixture `topic_landed` makes `feature/topic` with plain `git worktree add` (tests/harness/worktree.rs:438-468), and the subject expects exit 0 with `force: false` (:493-533). Under D-14 that is a refusal. Recommendation: the fixture writes `refs/wsx/new/feature/topic` (or runs `wsx new`) and the removed outcome adds the record to what disappears; add an unrecorded-refused control. Changing a recorded fixture needs a note in the scenario doc.

**C4. D-03 names `shell_word` for ForeignOwner's path; `shell_path` is the path helper.** RESOLVED: D-27. `shell_word` refuses the space byte, so `/home/me/My Projects/r` would print only the placeholder; `shell_path` accepts it and is already used for paths in `src/git/mod.rs:589,603` and `src/sync/report.rs:260,321` [VERIFIED: src/git/quote.rs:54-102; rg]. Recommendation: `shell_path` with the placeholder fallback; the `$(touch marker)` paste test is unchanged.

**C5. D-09 (flagged for plan review).** RESOLVED: D-09. Counting only manifest `only` paths, excluding built-ins, is the only reading under which the check can fail: `.wsx.conf` is always tracked on a configured workspace branch (`ManifestMissing` otherwise, src/model/mod.rs build), so the literal reading always passes. The oracle's `.planning/` count (tests/oracle/phase-worktree.sh, "tracks zero files under .planning/") is the same idea. A manifest with no `only` line at all makes `new` always refuse; that is WTREE-02's intent. No evidence against D-09.

**C6. Ignored files in the feature worktree are deleted by rm without `--force`** RESOLVED: D-23. (Pitfall 1, measured). Options: accept git's behaviour; or list ignored paths in the output; or refuse. Recommendation: accept, and print the count of ignored paths removed. Owner decides.

1. **Worktree base directory** (Pitfall 7): RESOLVED: D-29. main worktree root recommended.
2. **update with no own commits** (Pitfall 4): RESOLVED: D-29. recommend fast-forward via `merge --ff-only` and report `fast_forwarded`, keeping `--no-ff` for a started branch. WTREE-03 says "a real merge" for a started branch only.
3. **Locked worktree under `--force`** (Pitfall 2): RESOLVED: D-29. recommend refuse with `git worktree unlock` printed.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| git | everything | yes | 2.56.1 | — |
| gh | issue context only | yes (read #42-#44 this session) | — | — |
| cargo-nextest, pinned toolchain | gate | via `scripts/check.sh` / container | pinned in `scripts/install-tools.sh` | `scripts/check-in-container.sh` |
| unshare/newuidmap + subuid | ForeignOwned controls (#42 control b, #44 not needed) | not probed this session | — | the ceiling control (a) alone |

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust libtest under cargo-nextest (pinned), harness binary `tests/harness/main.rs` |
| Config file | `scripts/check.sh` (passes `--no-tests=fail`) |
| Quick run | `scripts/check.sh test -E 'test(=<module::name>)'` (one per command, chained with `&&`) |
| Full suite | `scripts/check.sh all` |

### Phase Requirements → Test Map
Names are proposals; each line pairs the subject with its negative control.

| Req | Behaviour | Test (subject / control) | Type |
|-----|-----------|--------------------------|------|
| WTREE-01 | syncs then creates from workspace tip | harness `worktree::self_test::rust` (enable) / `fork_layout` counterpart with `--no-sync` (no sync merge) | harness |
| WTREE-01 | sync refusal not fatal | `worktree::tests::new_continues_after_sync_refusal` (NotCheckedOut) / `new_stops_on_sync_merge_not_aborted` | unit (in-process, rerun_scrubbed) |
| WTREE-01 | reads no planning file | harness `no_gsd_repo::rust` / its devflow counterpart | harness |
| WTREE-02 | refuses with no tracked only-path | `new_refuses_without_tracked_personal_path` / `new_accepts_one_tracked_personal_path`; plus `.wsx.conf`-only manifest must refuse | unit |
| WTREE-03 | re-run exit 0, ff only without own commits | harness `rerun_with_own_commits::rust` and its counterpart | harness |
| WTREE-03 | attach existing branch | `new_attaches_existing_branch` / `new_refuses_branch_checked_out_elsewhere` | unit |
| WTREE-03 | update conflict left in place | `update_conflict_leaves_merge_head` / `update_clean_merges_with_fixed_message` | unit |
| WTREE-04 | squash counts as landed | harness `rm_after_squash_merge::rust` (enable; C3) / counterpart `topic_landed` exit 1 | harness |
| WTREE-04 | D-16 cases A,B,C,E,F,H,J | one test each in `worktree::landed::tests`, each asserting the verdict; H and J are the must-refuse controls, A and F the must-pass | unit |
| WTREE-04 | dirty/untracked refused; --force prints discards | `rm_refuses_untracked_file` / `rm_force_lists_discarded_paths` (assert the printed path text) | unit |
| WTREE-05 | record written and read | `new_writes_record_at_fork_commit` + harness `rust_refs` / record deleted ⇒ `workspace/x` becomes a candidate (D-05 end-to-end) | unit + harness |
| WTREE-06 | land of pre-sync branch; refuses integration-made branch | `land_accepts_branch_made_before_last_sync` / `land_refuses_branch_made_from_integration` | unit |
| CONF-06 | name as given, nested path; invalid name usage | `new_nests_slashed_branch` / `new_rejects_at_minus_one_as_usage` (`@{-1}`) | cli test (tests/cli.rs) |
| #42 | scrub | `rerun_scrubbed_ignores_a_hostile_ceiling` / its unscrubbed child must fail discovery | unit (testing.rs) |
| #43 | maintenance off in commits | existing `fixture_commits_start_no_background_maintenance` / `auto_maintenance_start_is_visible_in_the_trace` pattern for each new scratch-clone fixture | unit |
| #44 | quoted path | `foreign_owner_fix_does_not_run_a_substitution` (no marker) / old unquoted form creates the marker | unit |

### Sampling Rate
- Per task commit: the task's named tests, one `scripts/check.sh test -E 'test(=...)'` per test.
- Per wave merge: `scripts/check.sh all`.
- Phase gate: `scripts/check.sh all` and `scripts/check-in-container.sh` green; measure total suite time before and after the #42 change (every in-process test re-executes once; about 500 call sites by `rg -c` this session) [ASSUMED cost; measure].

### Wave 0 Gaps
- [ ] #42 scrub change lands first (D-01), with its controls.
- [ ] `CommandSpec` flags field + contract literal update before any command test.
- [ ] Shared merge step extracted from sync with sync's suite still green (refactor proof: same tests before and after).
- [ ] D-16 fixture builder (develop / workspace with personal path / feature with two commits) reused by the seven landed tests; every commit with `-c maintenance.auto=false` (#43).

## Security Domain

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V5 Input Validation | yes | `git::is_branch_name` on the operand; ref read only as `refs/heads/<b>`; paths built from validated names under `wsx.worktreeDir` (already normalised, no `..`, src/model/mod.rs worktree_dir) |
| V12 Files and Resources | yes | `git worktree remove` only on the worktree git lists for `refs/heads/<b>`; never `rm -rf` |
| V2/V3/V4/V6 | no | no auth, sessions, crypto |

| Pattern | STRIDE | Mitigation |
|---------|--------|------------|
| Shell metacharacters in printed fix commands (#44 class) | Tampering | `shell_word` for refs, `shell_path` for paths, placeholder fallback |
| Pathspec magic in a manifest path (`:(top)`, `*`) | Tampering | `git --literal-pathspecs` on every pathspec child (measured) |
| Data loss by rm | Repudiation/Availability | refuse untracked, locked, checked-out-elsewhere; CAS deletes; `--force` prints what it discards |
| Hostile runner config in tests | Spoofing | #42 scrub |

## Sources

### Primary (HIGH)
- Codebase read this session: src/sync/mod.rs, src/sync/report.rs (signatures), src/git/merge.rs, src/git/testing.rs, src/git/refs.rs, src/git/quote.rs, src/git/worktrees.rs (signatures), src/model/mod.rs, src/model/manifest.rs, src/check/mod.rs, src/guard/mod.rs, src/cli/{mod,commands}.rs, src/exit.rs, tests/harness/{worktree,scenario,action}.rs, tests/oracle/phase-worktree.sh, CONTRIBUTING.md, CLAUDE.md, REQUIREMENTS.md, 08-CONTEXT.md, GitHub issues #42-#44.
- git 2.56.1 experiments: `target/gsd/08-research/exp.sh`, `exp2.sh`, `exp3.sh` (outputs quoted above; scratch removed after the run).

### Tertiary (LOW)
- None used; no web or docs lookup was needed (no external library in scope).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Attach records `merge-base(branch, workspace tip)` as the fork | Pattern 6 | record points at a less useful commit; per-commit range in rm widens (fail-safe) |
| A2 | Land origin proof command shape (`rev-list -n1 <merge-bases> --not I`) | Pattern 7 | wrong accept/refuse; covered by the two named tests |
| A3 | gix honours a global `safe.directory` for in-process discovery | Pattern 8 | control (b) does not flip; use control (a) |
| A4 | `update-ref -d` deletes a branch checked out elsewhere | Pitfall 3 | guard is redundant but harmless |
| A5 | Stale-record rule (record counts only if branch exists and descends from record) | Pitfall 5 | a hand-made workspace branch stays hidden |
| A6 | Worktree base = main worktree root | Pitfall 7 | worktrees nest under feature worktrees |
| A7 | Suite-time cost of always re-executing | Validation | slower gate; measure |
| A8 | Harness generated test path `<module>::<scenario>::rust` | Validation | wrong `-E` filter fails loudly under `--no-tests=fail` |

## Metadata
**Confidence breakdown:** codebase reuse HIGH (read); git behaviours HIGH for the measured cases on 2.56.1; D-16 algorithm MEDIUM (seven cases measured, not merges-with-conflict-resolution or renames).
**Research date:** 2026-12-08. **Valid until:** 2027-01-07, or until src/sync or src/model change.
