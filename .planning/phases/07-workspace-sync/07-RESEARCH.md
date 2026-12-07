# Phase 7: Workspace sync - Research

**Researched:** 2026-11-24
**Domain:** git merge/fetch/update-ref orchestration across linked worktrees, from a Rust CLI that spawns the git binary; oracle-parity harness
**Confidence:** HIGH for git behaviour (measured on git 2.56.1) and code facts (read this session); MEDIUM for the harness design recommendations; the two deadline values are judgement calls (`[ASSUMED]`)

Git behaviour below was measured with **git 2.56.1** on this host, in hermetic scratch repos (`HOME`,
`GIT_CONFIG_GLOBAL` in scratch, `GIT_CONFIG_NOSYSTEM=1`, `LC_ALL=C`), one run per probe unless stated.
"Measured" means I ran it and quote the output; everything else is tagged.

## Summary

Sync can be built entirely from the existing spawner (`src/git/spawn.rs`) plus five git children:
`worktree list --porcelain -z` (where the branches are checked out), `status --porcelain=v2` (dirty),
`fetch` (with an explicit tracking refspec), `merge-base --is-ancestor` (rewrite and up-to-date), and
`merge`/`merge --abort`/`update-ref`. The spawner already removes git's 15 repo-local variables
(`GIT_DIR`, `GIT_INDEX_FILE`, …) from every child aimed at another worktree. That matters: in a negative
control, a leaked hook-style `GIT_DIR`/`GIT_INDEX_FILE` made `git -C work merge …` commit the sync merge onto the
*other* worktree's branch and write the merged files into `work`. Two small spawner changes are needed:
a production per-child deadline (today `with_deadline` is `#[cfg(test)]`) and a method that returns
the whole `Output` for a non-zero exit, because merge conflicts (exit 1), untracked-overwrite refusals
(exit 2 on the ort path, 1 on the fast-forward path) and hook refusals (exit 1) all need inspecting.

Five planning-level conflicts surfaced that CONTEXT does not settle. Each is set out under Open Questions,
with a recommendation:
(1) D-08 wants exit-1 refusals told apart by `error.kind`, but the published envelope and its contract test
forbid an `error` key at exit 0/1 (`tests/harness/contract.rs:707-709`).
(2) The folded todo says `sync::fork_layout`'s counterpart becomes exit 6. Its fixture removes the
`upstream` remote while `wsx.baseRemote=upstream` stays, so `model::resolve` fails with `NoSuchRemote`
(exit **4**) before any fetch.
(3) The comparator reads *every* ref in every namespace, so the `refs/wsx/synced/<branch>` record that D-10
writes on every successful run (including up-to-date ones) breaks every Parity sync case, as well as the
IF-02 registry rule that needs a devflow-layout Parity control for `sync`.
(4) SC4's stale-branch report differs from the oracle only in output text. The comparator does not compare
that, so it cannot be a valid `fixed:` case as stated.
(5) A merge killed at a deadline (mid-hook) leaves the merge result staged with **no** `MERGE_HEAD`,
and `merge --abort` cannot undo that. The merge child therefore needs its own long deadline plus a
`git reset --merge` recovery message.

**Primary recommendation:** Build `src/sync/` like `src/guard/`: resolve the model first, run the graft and
shallow refusals, read `worktree list -z`, and run every preflight refusal *before* the fetch (so "changes
nothing" holds). Then fetch with `+refs/heads/<b>:refs/remotes/<r>/<b>` under `GIT_TERMINAL_PROMPT=0` and a
120 s deadline, re-read the tip, run the rewrite check, fast-forward the local integration branch with a CAS
`update-ref`, then merge **the object id** with
`--no-edit --no-ff --no-log --no-squash --commit --no-autostash -m "chore: sync <i> into <w>"`, then write
the record by CAS.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

The owner chose every numbered decision below explicitly (2026-11-21 to 2026-11-24, via devflow).
The calls under "Claude's Discretion" were shown to the owner before each "next area" answer and
can be challenged at plan review. None reverses a locked decision from an earlier phase.

#### Last-merged record (WSYNC-04)
- **D-01:** The integration commit sync last merged is recorded in the ref
  `refs/wsx/synced/<workspace-branch>` (one per workspace branch). A ref keeps the recorded commit
  alive against gc after a force-push and is updated atomically (`git update-ref` with the expected
  old value). It is local; a fresh clone has none (D-02 covers that). This is the first `refs/wsx/`
  ref; phase 8's record of branches made by `wsx new` (04 D-17) should live beside it, not collide
  with it. — **Reversibility:** costly — once written in users' repos, renaming the ref needs
  `wsx migrate` to move it, and phase 8 builds beside it.
- **D-02:** Trust on first use. With no record (first wsx sync, including workspaces the oracle
  script synced), sync merges normally, then writes the record. Output and JSON say that no earlier
  record existed. A rewrite that happened before the first wsx sync is not detected; every later
  sync is checked.
- **D-03:** On a rewrite (the fetched integration tip does not descend from the recorded commit),
  sync refuses with no merge, no record change and no local fast-forward. The message names the
  recorded commit and the new tip, explains that merging now would bring a second lineage that later
  PR cuts would replay, and prints the manual override
  `git update-ref refs/wsx/synced/<workspace-branch> <new-tip>` with that warning. There is no
  `--accept-rewrite` flag (WSYNC-05 stays deferred).

#### Fetching
- **D-04:** Sync always fetches the integration branch only from the base remote
  (`git fetch <base-remote> <integration>`, as the oracle does) before merging. No `--no-fetch` flag.
  With no base remote (04 D-04/D-07: the integration branch is local) there is nothing to fetch and
  the local branch is merged.
- **D-05:** A failed fetch (offline, authentication, remote branch gone) refuses with exit 6 (git
  failed): nothing merged, nothing fast-forwarded, no record change; the message names the remote
  and carries git's error.
- **D-06:** A local integration branch checked out nowhere that cannot be fast-forwarded (local
  commits, or the remote was rewritten) is left alone and reported as diverged (a warning line and a
  JSON status); sync continues and can still exit 0. A branch is never force-moved.

#### Dirty workspace worktree
- **D-07:** Only tracked changes make sync refuse: staged or unstaged changes to tracked files, and a
  submodule whose checkout differs. Untracked files are allowed; if the merge would overwrite one,
  git refuses before touching anything and wsx reports git's refusal (no checkout is left
  mid-merge). Ignored files never count.

#### Output and exit codes
- **D-08:** Every new sync refusal and conflict exits 1 (05 D-06 "ran and found problems") and is
  told apart by JSON `error.kind`: dirty workspace worktree, workspace branch checked out nowhere,
  merge conflict (aborted in another worktree, or left in place in the workspace worktree),
  integration rewritten, and the untracked-overwrite refusal. The 05 D-06 table is unchanged.
- **D-09:** The merge message is exactly the oracle's: `chore: sync <integration> into
  <workspace-branch>`, bare branch names (e.g. `chore: sync develop into workspace/denniyahh`),
  with `--no-edit`, the previous workspace tip as first parent. SC1's oracle parity then holds
  without a recorded deviation.

### Claude's Discretion
- **D-10:** The record is written only once the workspace branch contains the merged tip: after the
  merge commit is made, or on an up-to-date run (which also writes it, so a TOFU record appears
  without a merge). It is never written while a conflict is left open in the workspace worktree; the
  next sync after the user commits finds the workspace up to date and writes it. The rewrite check
  compares only the fetched integration tip against the record; whether the record is in the
  workspace branch's history does not matter.
- **D-11:** The fetch runs with `GIT_TERMINAL_PROMPT=0` (wsx never prompts, CLAUDE.md) and its own
  network deadline, longer than the 10 s local-read timeout (04-18). Research picks the value; it is
  not configurable. The local fast-forward never uses a forced (`+`) refspec.
- **D-12:** A workspace worktree already in a merge, rebase, cherry-pick or revert is refused as
  dirty, naming the operation and `git <op> --continue` / `--abort`. A workspace worktree whose
  directory is missing or prunable takes the existing stale-worktree refusal (exit 5). A workspace
  branch reachable only through a detached HEAD counts as checked out nowhere.
- **D-13:** `sync` joins the `COMMANDS` table (`src/cli/commands.rs`) with a pinned v1 schema
  (`docs/json/sync.v1.schema.json`), IF-01 and IF-02 like `check` and `pre-push` (05 D-08..D-10).
  The v1 success payload reports: outcome (`merged` | `up_to_date`), workspace branch, the worktree
  path the merge ran in, integration ref, merged integration tip, previous workspace tip, the new
  merge commit when one was made, whether an earlier record existed (D-02), and a status per local
  integration branch (`fast_forwarded` | `up_to_date` | `stale_checked_out` with the worktree path |
  `diverged`). A conflict failure reports the conflicting paths (byte-safe, 05 D-09), whether the
  merge was aborted, and the command to run in the workspace worktree. Exact field names are the
  planner's.
- **D-14:** The model is resolved before any other repo read (STATE obligation), and sync's ancestry
  reads (descends-from, up-to-date) go through the git binary, not gix's `merge_base`, since gix
  ignores grafts and the shallow file (STATE, 04 D-32, 06 D-06). Research decides whether a grafted
  or shallow repo is refused, as the guard does.

### Folded Todos
- **Replace oracle-observed exit 128 under IF-01** (`.planning/todos/pending/2026-10-26-replace-oracle-observed-exit-128-under-if-01.md`):
  `sync::fork_layout`'s counterpart expects exit 128, the code devflow's script returned when the base
  remote is gone (accepted as AR-02-02 on condition it is replaced before the Rust side is enabled).
  Phase 7 enables sync's Rust side, so that counterpart's expected exit becomes the IF-01 code (6 per
  D-05, a failed fetch) and its "oracle-observed" doc-comment wording goes. `cut::fork_layout` stays
  for phase 9.

### Deferred Ideas (OUT OF SCOPE)
- WSYNC-05: a recovery command for a rewritten integration branch (v2). D-03 prints a manual override meanwhile.
- `--no-fetch` / offline sync: rejected for now (D-04).

#### Reviewed Todos (not folded)
- Shell-quote the path in ForeignOwner's printed fix command — unrelated to sync; stays in the backlog.
- Re-check Dependabot after first merge to main — tooling, not sync.
- GSD tdd.review-checkpoint counts only feat/fix commits as GREEN — GSD tooling defect, not sync.
</user_constraints>

## Project Constraints (from CLAUDE.md / AGENTS.md)

- Gate: `scripts/check.sh all` (fmt, clippy, test); one test: `scripts/check.sh test -E 'test(=module::name)'`, one test per command chained with `&&` (an alternation skips a wrong name).
- Never prompt; never resolve a conflict for the user (CLAUDE.md "Do not").
- `std::env::set_var`/`remove_var` banned by `clippy.toml`; env only on the child (`Command::env`).
- No new dependency without justification and a clean `scripts/check.sh deps`. This phase needs none.
- Python 0.1.0 (`bin/wsx`, `tests/sandbox.sh`) is frozen; do not touch it. (`README.md` still describes 0.1.0 copy-sync; leave it.)
- Container check mounts the checkout read-only: tests that write use scratch dirs.
- AGENTS.md: commit subjects `type(07-MM): …`; new `.gitignore` lines go at the top; nothing that must reach develop goes under `scripts/workspace/`.
- Operator rules: Rust `?` not `unwrap` outside tests; `cargo clippy --workspace --all-targets -- -D warnings`; one scenario per test; negative controls; `rg` not grep.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| WSYNC-01 | Real merge of `<base-remote>/<integration>` into the workspace branch, from any worktree, in the worktree holding it; fixed message, `--no-edit`; dirty / not-checked-out refusals; cross-worktree conflict aborted and reported | §Merge in another worktree (env scrub measured), §Merge flags, §Conflict and abort, §Dirtiness, §Finding the worktree, Pattern 2 |
| WSYNC-02 | Up to date is a no-op, exit 0; in the workspace worktree, a conflict is left in git's state with files named | §Up-to-date, §Conflict and abort (in-place branch), Pitfall 6 |
| WSYNC-03 | Local integration branch checked out nowhere is fast-forwarded; one checked out is reported stale with its path | §Local fast-forward (CAS `update-ref` measured), §Finding the worktree |
| WSYNC-04 | Record last merged commit; refuse after a rewrite | §Record ref (measured CAS create/update/D-F), §Grafts and shallow (graft makes `is-ancestor` lie, measured) |
</phase_requirements>

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Argv, `--json`, exit code | `src/cli/` (mod.rs, commands.rs) | `src/exit.rs` | Same as check and pre-push: `COMMANDS` entry plus a `run_sync` dispatcher |
| Repository model (workspace branch, base remote, integration ref) | `src/model/` (`resolve`/`require`) | — | STATE obligation: resolved before any other repo read |
| Sync orchestration (order of refusals, fetch, ff, merge, record) | new `src/sync/mod.rs` | — | Mirrors `src/guard/mod.rs`; owns ordering invariants |
| Human/JSON report | new `src/sync/report.rs` | `src/json.rs` (`bytes`) | Copy of the `guard/report.rs` `human`/`json` split |
| git children (fetch, merge, worktree list, status, update-ref, is-ancestor) | `src/git/` (new `Repo` methods) + `src/git/spawn.rs` | — | Every child goes through `Git` for env scrubbing and deadlines |
| Error classes and kinds | `src/exit.rs` | `docs/exit-codes.md` | 05 D-07 exhaustive match, doc test |
| Scenarios, comparator | `tests/harness/sync.rs`, `outcome.rs`, `scenario.rs`, `rust.rs` | `contract.rs`, `registry.rs` | Rust side enable plus new `fixed:` cases |

## Standard Stack

No new crates. Everything uses existing code plus the git binary (minimum 2.54, `src/git/spawn.rs:29`
`const MIN_GIT_VERSION: (u32, u32) = (2, 54);` [VERIFIED: src/git/spawn.rs:29]).

| Component | Where | Use |
|-----------|-------|-----|
| `Git::run`, `run_without_vars`, `run_setting_vars` | `src/git/spawn.rs:458-604` | All children; other-worktree children lose `--local-env-vars` |
| `Repo::list_refs` | `src/git/refs.rs:138` | Read the record ref and the post-fetch tip (D-29: for-each-ref only) |
| `Repo::graft_file`, `Repo::is_shallow` | `src/git/repo.rs:160`, `src/git/range.rs:185` | Graft/shallow refusal, as the guard does (`src/guard/mod.rs:215-220`) |
| `model::resolve` / `RepoModel::require` | `src/model/mod.rs:418`, `:109` | Model first |
| `json::bytes` | `src/json.rs:32` | Byte-safe paths/branches (05 D-09) |
| `git::testing` Scratch helpers | `src/git/testing.rs` | Unit tests with scratch repos |

## Package Legitimacy Audit

No external packages are installed in this phase, so no audit is needed. Packages removed: none. Packages flagged: none.

## Architecture Patterns

### System Architecture Diagram

```
wsx sync [--json] (cwd = any worktree)
  │
  ├─> Repo::discover(cwd) ─> Git::from_process(repo)        (own worktree = cwd's root)
  ├─> model::resolve(..).require()  ── Err ─> exit 3/4/5/6 (classify), e.g. NoSuchRemote → 4
  ├─> refuse grafts / shallow (git binary)  ── refuse ─> exit 5
  ├─> git worktree list --porcelain -z  ─> map branch → worktree (prunable flag, detached)
  │       workspace branch held nowhere ─────────────> exit 1  [kind: not checked out]
  │       holder prunable/missing ───────────────────> exit 5  stale_worktree
  ├─> preflight in holder W:  in-progress op?  tracked dirt?  ── yes ─> exit 1 [dirty]   (NOTHING changed yet)
  ├─> base remote? ─ yes ─> git fetch <r> +refs/heads/<i>:refs/remotes/<r>/<i>  (deadline 120 s, PROMPT=0)
  │                          fail ─> exit 6 (nothing else done)
  ├─> re-read tip T via for-each-ref (exact name)
  ├─> record R = refs/wsx/synced/<w> ?  ── R exists and !is-ancestor(R,T) ─> exit 1 [rewritten] (no ff, no merge)
  ├─> local refs/heads/<i>: checked out? → stale_checked_out(path)
  │                         is-ancestor(local,T)? → update-ref CAS (fast_forwarded) | equal (up_to_date) | diverged
  ├─> is-ancestor(T, workspace tip)? ── yes ─> up_to_date: write record (CAS) ─> exit 0
  ├─> git -C W merge <flags> -m "chore: sync <i> into <w>" <T-id>   (merge deadline)
  │       exit 0 ─────────────────> record CAS ─> exit 0 (merged)
  │       non-zero, MERGE_HEAD absent, HEAD same ─> git refused (untracked overwrite…) ─> exit 1
  │       non-zero, MERGE_HEAD present, unmerged paths:
  │            W != cwd root ─> git -C W merge --abort ─> verify clean ─> exit 1 [conflict, aborted]
  │            W == cwd root ─> leave state ─> exit 1 [conflict, left]
  │       non-zero, MERGE_HEAD present, no unmerged (hook refused) ─> abort if W != cwd ─> exit 1 (kind: Open Q4)
  └─> report (human: stderr diagnostics + stdout verdict; --json: one object)
```

### Recommended Project Structure
```
src/sync/mod.rs       # run(repo, git) -> Result<Outcome, Error>; ordering, refusals
src/sync/report.rs    # human() / json() like src/guard/report.rs
src/git/worktrees.rs  # (or in repo.rs) `worktree list --porcelain -z` parser
src/git/merge.rs      # merge / abort / unmerged paths / in-progress markers / status dirt
docs/json/sync.v1.schema.json
```

### Pattern 1: Order refusals before the first write
The fetch moves `refs/remotes/<r>/<i>`, and the comparator's `RefsExpect::Unchanged` checks every ref
(`tests/harness/outcome.rs:313-339`, "Every ref of the repository at `repo`, in every namespace"
[VERIFIED: tests/harness/outcome.rs:313]). So SC2's "changing nothing" holds only if the
not-checked-out, stale, in-progress and dirty refusals run **before** the fetch. The rewrite refusal comes
after the fetch by necessity, so its expected outcome has the tracking ref moved and nothing else changed.

### Pattern 2: Merge in another worktree via the existing spawner
`Git::command` canonicalises the target and, if it is not wsx's own worktree, drops every name
`git rev-parse --local-env-vars` prints (`src/git/spawn.rs:411-426`). Measured list on 2.56.1:
`GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_CONFIG GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT GIT_OBJECT_DIRECTORY GIT_DIR GIT_WORK_TREE GIT_IMPLICIT_WORK_TREE GIT_GRAFT_FILE GIT_INDEX_FILE GIT_NO_REPLACE_OBJECTS GIT_REPLACE_REF_BASE GIT_PREFIX GIT_SHALLOW_FILE GIT_COMMON_DIR`.
- **Negative control (measured):** `env GIT_DIR=<wt gitdir> GIT_INDEX_FILE=<wt index> git -C work merge … origin/develop` exited 0, and `wt HEAD subject: chore: sync develop into workspace/dev` / `work HEAD subject: ws`. The merge landed on the other worktree's branch and left `b.txt` untracked in `work`. Without the variables (control) it merged into `work`: the parents were the previous tip first and theirs second, and the message was exactly `chore: sync develop into workspace/dev`.
- What survives the scrub: `GIT_AUTHOR_DATE`/`GIT_COMMITTER_DATE` (the harness sets the action instant, `tests/harness/fixture.rs:190-191`), `GIT_CONFIG_GLOBAL` (the harness identity lives in the global config file, `tests/harness/env.rs:141`), `GIT_TERMINAL_PROMPT`, `GIT_EDITOR`. None of these is on the local list (measured list above), so the merge commit's identity and dates match the oracle's.
- **Lost for other-worktree children:** `GIT_CONFIG_PARAMETERS`/`GIT_CONFIG_COUNT`. A user who runs `git -c user.email=… wsx sync` from a feature worktree gets the repository's configured identity, not the `-c` one (by the code path; not measured end to end). Record it in docs.
- Hooks: the helper adds no hook-skipping or signing override (`spawn.rs` doc, L271-276; test `commit_and_merge_run_hooks_and_sign` L1432). `pre-merge-commit`, `commit-msg` and signing all run in the workspace worktree.

### Pattern 3: Merge flags (exact argv)
`merge --no-edit --no-ff --no-log --no-squash --commit --no-autostash -m "chore: sync <i> into <w>" <tip-object-id>`
- `--no-log`, measured: with `merge.log=true` and no `--no-log`, the message became `chore: sync develop into workspace/dev\n\n* origin/develop:\n  b1`. With `--no-log` it is exactly the subject. D-09 requires the exact message.
- `--no-ff`, measured: with `merge.ff=only`, a merge without `--no-ff` fails with `fatal: Not possible to fast-forward, aborting.` (exit 128); with `--no-ff` it merges. It also guarantees a real merge commit when the workspace tip is an ancestor of the integration tip. Oracle parity is unaffected in every fixture, because the workspace always carries its own commits.
- `--no-squash --commit`, measured: with `branch.workspace/dev.mergeOptions=--squash`, a merge without them made no commit (HEAD stayed `ws`, 1 parent). With them it made a 2-parent merge `M`.
- `--no-autostash`: `merge.autoStash` would stash local changes. Sync refuses dirt first, so this is belt and braces `[ASSUMED: behaviour of merge.autoStash not measured]`.
- **Merge the object id, not a name.** Measured: with a local branch named `origin/develop`, `git merge … origin/develop` printed `warning: refname 'origin/develop' is ambiguous.` and `Already up to date.`, because it merged the local branch. Passing the id also ensures the merged commit is the one the rewrite check judged (no TOCTOU), and follows 03.1 D-01 (ids, not revspecs). Cost, measured: conflict markers read `>>>>>>> <40-hex id>` instead of the oracle's `>>>>>>> origin/develop`. `GITHEAD_<id>=origin/develop` did **not** change the label (measured).

### Pattern 4: Conflict and abort
Measured (content conflict on `c.txt`): exit 1, stdout `CONFLICT (content): Merge conflict in c.txt`, `MERGE_HEAD` present.
- Paths, byte-safe: `git diff --name-only --diff-filter=U -z` printed `c.txt\0`. A newline name and a non-UTF-8 name came out raw as `x \n y \0 z 351 \0` (od), whereas without `-z` they were C-quoted (`"x\ny"`, `"z\351"`). Use `-z`. `ls-files -u -z` gives three stage lines per path (dedupe needed); `status --porcelain=v2 -z` gives `u UU N... …` lines.
- `git -C W merge --abort`: exit 0. Afterwards `MERGE_HEAD=none`, unmerged entries empty, `status` empty, HEAD unchanged, `AUTO_MERGE` and `MERGE_MSG` absent, and an untracked `u.txt` kept.
- Post-abort proof wsx should run: `MERGE_HEAD` absent (`<gitdir>/MERGE_HEAD`), `ls-files -u -z` empty, HEAD equals the pre-merge tip. If any fails, report and exit 6 (do not claim "aborted").
- Classifier (no stderr parsing): after a non-zero merge, (a) `MERGE_HEAD` present and unmerged paths present means a conflict; (b) `MERGE_HEAD` present and none unmerged means the merge was not committed (a hook refused it: measured `pre-merge-commit` exit 1 printed `Not committing merge; use 'git commit' to complete the merge.`, exit 1, `MERGE_HEAD` present, merge result staged; `merge --abort` restored a clean state); (c) `MERGE_HEAD` absent and HEAD unchanged means git refused before starting (untracked overwrite, `merge.ff` problems, and so on): report git's stderr.

### Pattern 5: Untracked-overwrite refusal (D-07)
Measured: an untracked `newfile.txt` that the merge adds gives `error: The following untracked working tree files would be overwritten by merge:\n\tnewfile.txt\n…Aborting\nMerge with strategy ort failed.`, **exit 2**, `MERGE_HEAD` absent, HEAD same, file content kept. On the fast-forward path (no `--no-ff`) the same refusal exited **1**. So the exit code does not identify it. To give it its own `error.kind`, either match git's stderr under `LC_ALL=C` set on that one child (`run_setting_vars`) or classify as "merge refused before starting" (case (c)) and carry git's stderr. Recommend the latter plus an `LC_ALL=C` stderr match only to pick the kind name.
- **Ignored files are overwritten silently** (measured: an `info/exclude`d `newfile.txt` with content `precious` became `new` after the merge, exit 0). With `--no-overwrite-ignore` it was **also** overwritten (measured, git 2.56.1, `--no-ff` ort path). This matches D-07 ("ignored files never count"), but it is data loss of ignored files. Note it in docs; there is no git flag that prevents it here.

### Pattern 6: Tracked-only dirtiness (D-07) and in-progress operations (D-12)
Use `git --no-optional-locks status --porcelain=v2 -z --untracked-files=no --ignore-submodules=untracked` in W. Any record means dirty.
- Measured: unstaged gives `1 .M N... … a.txt`, staged gives `1 M. N... … a.txt`, and untracked-only gives nothing.
- Refresh: a stat-only change (touch) made `git diff-index --quiet HEAD` exit **1** (false dirty) without a refresh. `status` refreshes in memory and reports clean. With `GIT_OPTIONAL_LOCKS=0` / `--no-optional-locks` the index was **not** rewritten; plain `status` rewrote it (measured by mtime). So use `status`, not `diff-index`, with `--no-optional-locks` (a read-only probe of another worktree).
- Submodules, measured, for `--ignore-submodules=none|untracked|dirty`: HEAD moved gives `1 .M SC..` in all three; modified content inside gives `S.M.` in none and untracked, and is hidden by dirty; untracked content inside gives `S..U` only in none. Use `untracked`: it refuses a submodule whose checkout differs (HEAD or tracked content) and allows untracked content (D-07). **Pass it explicitly**: with `submodule.sm.ignore=all` in config, plain `status` hid a moved submodule HEAD; `--ignore-submodules=untracked` overrode it and showed `SC..` (measured).
- In-progress markers in a linked worktree live in **its own** git dir, measured: `…/.git/worktrees/t-j/rebase-merge` (merge backend), `…/rebase-apply` (`--apply`), `…/MERGE_HEAD`, `…/CHERRY_PICK_HEAD`, `…/REVERT_HEAD`. Check the same seven the harness checks, `tests/harness/outcome.rs:246-254`: `"MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "REBASE_HEAD", "rebase-merge", "rebase-apply", "sequencer"` [VERIFIED: tests/harness/outcome.rs:246-254]. Resolve each with `git -C W rev-parse --git-path <m>` (one child, several args), or join to W's git dir from the worktree list. `sequencer` maps to cherry-pick/revert, the rebase dirs to rebase. Check markers **before** status, so the message names the operation (D-12).

### Pattern 7: Finding where branches are checked out
Use one `git worktree list --porcelain -z` child. Measured records (NUL-separated fields, empty field between records):
`worktree <path>|HEAD <id>|branch refs/heads/workspace/dev||worktree …/det|HEAD …|detached||worktree …/gone|HEAD …|branch refs/heads/gone-branch|prunable gitdir file points to non-existent location||`.
- Detached: the `detached` line, no `branch`. That means "checked out nowhere" for D-12.
- Missing directory: the `prunable …` line. If that worktree holds the workspace branch, return `git::Error::StaleWorktree` (exit 5, `src/exit.rs:141` `git::Error::StaleWorktree { .. } => (ExitClass::Refused, "stale_worktree"),` [VERIFIED: src/exit.rs:141]). If it holds the local integration branch, report it (planner: stale_checked_out with a note, or refuse).
- `git for-each-ref --format=%(worktreepath)` also gives the holder (measured, includes the prunable one). It has no `-z` though, so a newline in a path would break parsing. Prefer `worktree list -z`.
- `Repo::siblings` (`src/git/repo.rs:187`) exists with `expect(dead_code, reason = "first caller in phase 7")`. It gives no HEAD/branch per sibling, and it fails **the whole list** with `StaleWorktree` if *any* worktree is gone, which is wider than D-12. If the planner does not call it, update those `reason` strings (L186, L219, L410, L436) rather than leave "phase 7".
- With a leaked `GIT_DIR` of another worktree, `worktree list` still listed every worktree correctly (measured).

### Pattern 8: Fetch (D-04, D-05, D-11)
- `git fetch <r> <b>` with the default clone refspec updated `refs/remotes/<r>/<b>` (measured: `58a37cd..498294b develop -> origin/develop`). **However**, in a `--single-branch` clone (`remote.origin.fetch=+refs/heads/other:refs/remotes/origin/other`), the same command left `refs/remotes/origin/develop` **absent** (measured). So sync would merge a stale tracking ref. Use an explicit refspec, `git fetch --end-of-options <r> +refs/heads/<b>:refs/remotes/<r>/<b>`. Measured: that creates the ref in the single-branch clone. The `+` is required. Without it, a rewritten integration branch was refused with `! [rejected] develop -> origin/develop (non-fast-forward)` (exit 1), which would turn D-03's rewrite refusal into a D-05 fetch failure. D-11's no-`+` rule is about the *local* fast-forward, not the tracking ref (the default `remote.*.fetch` is `+` too: measured `(forced update)`).
- Failures, measured: unknown remote gave `fatal: 'nosuchremote' does not appear to be a git repository` (128); missing branch gave `fatal: couldn't find remote ref nosuchbranch` (128); missing path gave the same as an unknown remote (128); a disallowed transport gave `fatal: transport 'https' not allowed` (128). They all arrive as `git::Error::GitFailed { status: Some(128), stderr }`, which maps to exit 6 (`src/exit.rs:148`, `git::Error::GitFailed { .. } => (ExitClass::GitFailed, "git_failed"),` [VERIFIED: src/exit.rs:148]). Wrap it so the message names the remote (D-05).
- Deadline: `CHILD_DEADLINE` is 10 s (`src/git/spawn.rs:36`, `pub(super) const CHILD_DEADLINE: Duration = Duration::from_secs(10);` [VERIFIED]), and `with_deadline` is `#[cfg(test)]` (`src/git/spawn.rs:353-358` [VERIFIED]). Add a production way to give one child its own deadline. **Recommend `FETCH_DEADLINE = 120 s`** `[ASSUMED]`. Reasoning: this host's `net.ipv4.tcp_syn_retries` is `6` (measured), which gives about 127 s before Linux itself reports an unreachable host. 120 s therefore covers a slow handshake, stops a stalled credential helper or transfer well before a human gives up, and is 12 times the local limit. Fetching one already-mostly-present branch normally takes seconds. Confirm at plan review.
- `GIT_TERMINAL_PROMPT=0` goes on the fetch child through `Command::env` (the `run_setting_vars` path). It blocks git's own terminal prompts only. ssh can still read `/dev/tty`, and `GIT_ASKPASS`/`SSH_ASKPASS`/`core.askPass` can still open a GUI helper `[ASSUMED: not measured]`. The deadline bounds both. See Open Question 5.
- Put `--end-of-options` before the remote/refspec operands (argument-injection hygiene) `[CITED: git-scm.com/docs/gitcli]`. The remote is already checked as a configured name by the model.

### Pattern 9: Local integration fast-forward (WSYNC-03, D-06, D-11)
Recommended sequence: the worktree list says `refs/heads/<i>` is not checked out; then `git merge-base --is-ancestor <local> <T>`; then `git update-ref -m "wsx sync: fast-forward" refs/heads/<i> <T> <local>`.
- Measured CAS: a stale old value gave `fatal: update_ref failed for ref 'refs/heads/develop2': cannot lock ref 'refs/heads/develop2': is at 58a37cd… but expected a40d48a…` (128); the correct old value gave exit 0.
- `update-ref` does **not** refuse a branch checked out elsewhere. Measured: it moved `develop5`, which was checked out in `wt`, and `wt` then showed `1 D. … b.txt` / `1 M. … c.txt` (it looked dirty). So the worktree check must come first, and the residual race (a checkout between the list and the update) is accepted.
- Alternative with git's own atomic refusals, no network: `git fetch --no-write-fetch-head . refs/remotes/<r>/<i>:refs/heads/<i>`. Measured: non-ff gave `! [rejected] … (non-fast-forward)` (exit 1); checked out gave `fatal: refusing to fetch into branch 'refs/heads/develop5' checked out at '…/wt'` (128); ff ok gave exit 0. Its exit codes are coarser and it spawns upload-pack. Recommend `update-ref` CAS, and use this only if the planner wants git's checked-out backstop.
- With no base remote, the integration ref *is* the local branch, so there is no fast-forward and no per-branch status (contract fixture `local_branch`, `tests/harness/contract.rs:1255-1262`).
- Run the fast-forward after the rewrite check (D-03: no ff on a rewrite) and before the merge (the oracle does the same, `tests/oracle/sync-workspace.sh:26-31`).

### Pattern 10: Record ref (D-01, D-02, D-10)
- Create: `git update-ref refs/wsx/synced/<w> <T> <zero-id>`. Measured: exit 0 the first time, then `cannot lock ref 'refs/wsx/synced/workspace/dev': reference already exists` (128). An empty old value also means "must not exist" `[CITED: git-scm.com/docs/git-update-ref]`. Use it, so SHA-256 repos need no 64-zero literal.
- Update: CAS with the value read earlier. Measured mismatch: `is at a40d48a… but expected 58a37cd…` (128). That is exit 6, a concurrent sync.
- Shared across worktrees: written from `wt`, read from `work` via `for-each-ref` (measured); not stored in `wt`'s git dir. Slashes in branch names are fine (`refs/wsx/synced/workspace/dev`).
- D/F: with `…/workspace/dev` present, creating `refs/wsx/synced/workspace` failed: `'refs/wsx/synced/workspace/dev' exists; cannot create 'refs/wsx/synced/workspace'` (measured). This is reachable only if the workspace branch is renamed from `workspace/dev` to `workspace`, and it surfaces as exit 6 naming the ref. Acceptable; mention it in the message.
- Read it through `Repo::list_refs(git, &[b"refs/wsx/synced/<w>"])` with an exact-name match (`src/git/refs.rs:120-136` doc: the listing is a superset of the patterns).
- Phase 8 sibling namespace: suggest `refs/wsx/made/<branch>` (not under `synced/`) `[ASSUMED]`.

### Pattern 11: Ancestry, up-to-date, grafts, shallow (D-14)
- `git merge-base --is-ancestor A B`, measured: 0 means yes, 1 means no, 128 means a bad object (`fatal: Not a valid commit name deadbeef…`). Map 128 to exit 6, never to "no".
- Up to date: `is-ancestor <T> <workspace tip>` gives 0, then no merge and exit 0. Measured: after the merge it returned 0, and a plain `git merge` then printed `Already up to date.` (exit 0).
- **Grafts make the rewrite check lie in the unsafe direction** (measured, a clean repo): rewritten tip Y not descending from X gives `is-ancestor X Y` exit 1; with `info/grafts` `Y X`, exit **0**; with `GIT_GRAFT_FILE=<missing>`, exit 1 again.
- **Shallow gives a false rewrite.** Measured: after a `--depth 1` clone, an ordinary fetch still gave `is-ancestor recorded tip` exit 0. After a `fetch --depth 1` two commits on, it gave exit **1** (a spurious "rewritten").
- **Recommendation:** refuse a grafted or shallow repo up front with the existing `git::Error::GraftsPresent` / `ShallowRepository` (kinds `grafts_present`/`shallow_repository`, exit 5, `src/exit.rs:145-146` [VERIFIED]), consistent with 06 D-06. Their Display text is push-specific: "refusing to check a push from a repository with grafts…", "…then push again" (`src/git/mod.rs:408-422` [VERIFIED]). Either give sync its own wording (new variants or a context field) or generalise the text. Generalising changes the guard's stderr, so re-check its `rust_stderr` pins.
- Replace refs are already refused inside `model::resolve` (D-22), so no extra check is needed.

### Anti-Patterns to Avoid
- `git merge origin/develop` by name: DWIM-ambiguous (measured) and TOCTOU against the checked tip.
- `diff-index --quiet HEAD` without a refresh: false dirty on a touched file (measured).
- Parsing merge exit codes to classify: 1 and 2 both mean "refused" depending on path (measured). Inspect `MERGE_HEAD`, unmerged entries and HEAD instead.
- Fetching before the dirty/not-checked-out refusals: it moves the tracking ref and breaks "changes nothing".
- Using the 10 s `CHILD_DEADLINE` for the merge. See Pitfall 1.
- Calling `Repo::siblings` just to find the holder: it fails closed on any unrelated stale worktree.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Ancestry / descends-from | gix `merge_base` (`src/git/reads.rs:63`) | `git merge-base --is-ancestor` | gix ignores grafts/shallow (D-14) |
| Atomic record/branch move | read-compare-write files | `git update-ref <ref> <new> <old>` | lock and CAS by git (measured) |
| Conflict path listing | parsing `CONFLICT` stdout | `git diff --name-only --diff-filter=U -z` | byte-safe (measured) |
| Undo a conflicted merge | `reset --hard`/checkout | `git merge --abort` | keeps untracked files, clears all merge state (measured) |
| Worktree→branch map | reading `.git/worktrees/*/HEAD` | `git worktree list --porcelain -z` | git's own view, prunable flag (measured) |
| Env scrubbing for other worktree | ad hoc `env_remove` | `Git::run*` (removal list) | already proven by spawn tests |

## Common Pitfalls

### Pitfall 1: Deadline-killed merge leaves an unabortable half-merge
**What goes wrong:** Measured. With a `pre-merge-commit` hook sleeping 4 s and git killed at 1 s, the result was `MERGE_HEAD=absent index.lock=absent HEAD=ws`, `status: 1 A. … b` (merge result staged), and `merge --abort` gave `fatal: There is no merge to abort (MERGE_HEAD missing).` `git reset --merge` then restored a clean state (measured). The spawner kills only the git pid (`src/git/spawn.rs:176` in `collect`: `let _ = child.kill();`).
**How to avoid:** Give the merge child a long dedicated deadline (recommend 600 s `[ASSUMED]`: hooks may run test suites). On `GitTimedOut`, report the worktree and `git -C <W> reset --merge` as the recovery. Never auto-run it from another worktree without checking HEAD is unchanged.
**Warning signs:** `GitTimedOut` on a merge argv.

### Pitfall 2: Fork-layout counterpart is exit 4, not 6
The counterpart fixture runs `git remote remove upstream` (`tests/harness/sync.rs:355-359`). `wsx.baseRemote=upstream` stays (fixture writes it, `tests/harness/fixture.rs:264-267`). `remote()` returns `Err(Error::NoSuchRemote { key, remote })` when the key names an undefined remote (`src/model/mod.rs:574-580` [VERIFIED]), and that classifies as `(ExitClass::InvalidConfig, "no_such_remote")`, which is code 4 (`src/exit.rs:83`, `:35` [VERIFIED]), before any fetch. See Open Question 2.

### Pitfall 3: TOFU record breaks oracle parity
D-10 writes `refs/wsx/synced/<w>` on every merged and up-to-date run. The oracle writes none. The comparator lists all refs (`outcome.rs:313-339`; `refs_unchanged_reports_a_ref_in_another_namespace` proves `refs/wsx/backup` counts, `outcome.rs:2105-2115`). So all five existing sync scenarios fail on the Rust side as written. See Open Question 3.

### Pitfall 4: A model tip that is stale after the fetch
`Model.integration.tip` is the tracking ref's value at resolve time (`src/model/mod.rs:50-57`), which is before the fetch. Re-read it after the fetch with `list_refs`, and use that id for the rewrite check, the ff, the up-to-date check, the merge and the record. Corollary: if the tracking ref does not exist yet, `resolve` fails (`BaseRefMissing`/`NoIntegrationBranch`, exit 4) before sync can fetch it. Accept this and document `git fetch <r> <i>` as the fix.

### Pitfall 5: Hook refusal leaves `MERGE_HEAD` without conflicts
Measured (Pattern 4, case b). From another worktree, this must also be aborted. Otherwise SC3 ("no checkout left mid-merge") fails.

### Pitfall 6: In-place conflict cannot be an `Exactly` outcome today
`FilesExpect::Exactly` requires every checkout's index equal to its HEAD tree and no pending markers (`outcome.rs:1036-1048`, `Field::CheckoutPending`). WSYNC-02's in-workspace conflict needs a harness expectation for "pending `MERGE_HEAD` in W, these unmerged paths, these conflicted file contents". The marker label differs from the oracle (Pattern 3), so the content cannot be shared.

### Pitfall 7: `GIT_CONFIG_PARAMETERS`/`COUNT` dropped cross-worktree
See Pattern 2. The identity and `-c` overrides differ by cwd. Document it; there is no fix without weakening the scrub.

### Pitfall 8: `rust_stderr` obligation and IF-02 registry rule
`validate_entry` requires `rust_stderr` on every case with a non-zero exit once the Rust side is enabled (`tests/harness/scenario.rs:545-558`). `every_command_runs_in_a_repo_without_agent_files` requires, for each `COMMANDS` entry, an enabled no-GSD subject with a **devflow-layout `Class::Parity` + `OracleSide::SameAsExpected`** control expecting the same exit (`tests/harness/registry.rs:366-386`). Today `sync::no_gsd_repo`'s counterpart uses `RepoConfig::no_gsd()`, so the rule finds no parity exit: add a devflow control (as `check::no_gsd_repo` does with a `Role::Clean` devflow case, `tests/harness/check.rs:268-270`). Its parity depends on Open Question 3.

## Code Examples

### Spawner addition (shape; names are the planner's)
```rust
// Source: pattern of src/git/spawn.rs run_without_vars (L515-546) + run_setting_vars (L575-604)
/// Runs `git <args>` in `worktree` with `vars` set on the child and `deadline`
/// in place of CHILD_DEADLINE, returning the whole Output whatever the exit.
pub fn run_output_within<I, S>(&self, worktree: &Path, args: I,
    vars: &[(&str, &OsStr)], deadline: Duration) -> Result<Output, Error>
{
    let argv: Vec<OsString> = args.into_iter().map(|a| a.as_ref().to_os_string()).collect();
    self.ensure_version(worktree)?;
    let mut command = self.command(worktree, &argv)?;   // scrub stays
    for (name, value) in vars { command.env(name, value); }
    Ok(collect(command, &argv, worktree, deadline, None)?.output)
}
```

### Child argvs (all measured above on 2.56.1)
```text
worktree list --porcelain -z
--no-optional-locks status --porcelain=v2 -z --untracked-files=no --ignore-submodules=untracked   (in W)
rev-parse --git-path MERGE_HEAD --git-path CHERRY_PICK_HEAD … --git-path sequencer                (in W)
fetch --end-of-options <r> +refs/heads/<i>:refs/remotes/<r>/<i>     env GIT_TERMINAL_PROMPT=0, 120 s
merge-base --is-ancestor <A-id> <B-id>                              0 yes / 1 no / 128 error
update-ref -m "wsx sync: fast-forward" refs/heads/<i> <T> <old>
merge --no-edit --no-ff --no-log --no-squash --commit --no-autostash -m "chore: sync <i> into <w>" <T>   (in W)
diff --name-only --diff-filter=U -z                                  (in W, after exit != 0)
merge --abort                                                        (in W, only if W != own worktree)
update-ref refs/wsx/synced/<w> <T> ""        | update-ref refs/wsx/synced/<w> <T> <R>
```

## Harness integration (questions 10-12)

- **Existing scenarios** (`tests/harness/sync.rs:447-453`, verbatim):
  `self_test: oracle, rust = "Rust side not enabled until phase 7";` and the same for `already_up_to_date`, `after_squash_merged_pr`, `fork_layout`, `no_gsd_repo`. That is five entries (CONTEXT says six), with three counterpart controls. Flip each to `rust_enabled`.
- **Comparator fields:** exit; every ref (name to object or symref) in `work` and the remotes; new commits by message, author, author date, committer name/email, parent *subjects* in order, full tree, signed flag (`outcome.rs:104-118`); with `Exactly`, every file across checkouts, each checkout's branch, index equal to HEAD tree, no pending markers; local config. stderr only through `oracle_stderr`/`rust_stderr` (contains), stdout through `rust_stdout`.
- **Rust adapter:** `wsx_argv` already maps `Action::Sync` to `["sync"]` (`tests/harness/rust.rs:47`, test at L279); update the module doc's "best guesses" wording.
- **`fixed:` validity:** a `fixed:` case must record an oracle outcome that differs from `expected` (`scenario.rs:428-433`), and its oracle run must fail `expected` (`scenario.rs:627-633`). Planned cases and their fit:

| Scenario (proposed name) | Oracle does | wsx expected | Class fit |
|---|---|---|---|
| `sync_from_feature_worktree` | exit 1 "must be run from a workspace/* or personal/* branch", no change | merges in `work`, exit 0 | `fixed:` ✓ (refs differ) |
| `conflict_from_feature_worktree` | exit 1 (same refusal) | fetch+ff, merge aborted, `work` unchanged and clean, exit 1, paths in stderr | `fixed:` ✓ |
| `conflict_in_workspace_worktree` | exit 1, conflict left | exit 1, conflict left, files named | Parity blocked by marker label + needs pending-merge expectation (Pitfall 6) → Regression/fixed with recorded, or harness matcher |
| `dirty_workspace_refused` | fetch, ff develop, merges anyway (unrelated dirty file) | exit 1, no change | `fixed:` ✓ |
| `workspace_not_checked_out` (work detached) | exit 1 "detached HEAD detected", no change | exit 1, no change | Parity with both stderr pins (or Regression) |
| `stale_checked_out_integration` | merges; `develop` skipped silently | merges; stale report with path | Not `fixed:`: outcomes equal except output → Parity + `rust_stderr`/`rust_stdout` + JSON contract test (Open Q 4) |
| `integration_rewritten_refused` (+ control `ordinary_advance_merges`) | merges second lineage | exit 1, tracking ref moved, record/develop/workspace unchanged | `fixed:` ✓; control needs the record pre-seeded by fixture `update-ref`, and a fixture force-push helper (`advance_remote` pushes without force, `fixture.rs:551-575`) |
| `untracked_would_be_overwritten` | exit 2 (ort) after fetch+ff | exit 1, same refs | Regression with `Recorded` (exit differs) |
| `fetch_fails` (URL to missing path) | exit 128 | exit 6, no change | Regression with `Recorded` |

## State of the Art

| Old Approach | Current Approach | Impact |
|--------------|------------------|--------|
| `info/grafts` | replace refs (`git replace --convert-graft-file`) | git 2.56.1 prints `hint: Support for <GIT_DIR>/info/grafts is deprecated` (measured); wsx refuses both |
| merge-recursive | ort is the default strategy | messages say `Merge with strategy ort failed.` (measured) |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Fetch deadline 120 s | Pattern 8 | A slow but healthy fetch is killed (exit 6), or a hang lasts 2 min |
| A2 | Merge deadline 600 s | Pitfall 1 | A long hook is killed, leaving a half-merge (recoverable via `reset --merge`) |
| A3 | ssh `/dev/tty` and askpass helpers can still prompt despite `GIT_TERMINAL_PROMPT=0` | Pattern 8 | wsx appears to prompt; bounded by the deadline |
| A4 | `--no-autostash` guards `merge.autoStash` | Pattern 3 | none (dirty is refused first) |
| A5 | Phase 8 record at `refs/wsx/made/<branch>` | Pattern 10 | naming only; phase 8 decides |
| A6 | `-c` identity lost cross-worktree (code path, not run end to end) | Pattern 2 | doc wording |

## Open Questions

1. **D-08 `error.kind` at exit 1 vs the published envelope.** `docs/json/README.md`: "A run that completed (exit 0 or 1) adds the command's own fields and has no `error` key." `tests/harness/contract.rs:707-709`: `if code < 2 { return error.map(|error| format!("exit {code} carries error {error}")); }` [VERIFIED]. 05 D-08 itself says only "A failure object adds `error: {kind, message, exit_code}`".
   - Recommendation: follow D-08 literally. Let sync's exit-1 refusals carry `error` with `exit_code: 1`, amend the README sentence, and relax the contract check per command (sync may carry `error` at 1; check and pre-push still may not). Sync kinds go in `docs/exit-codes.md` under class `problems`; extend `missing_from`'s kind sources (`src/exit.rs:672-690`) with sync cases. The alternative is a sync-specific field (`refusal.kind`), which needs no contract change but contradicts D-08's wording. This changes a phase-5 artefact, so the **operator** should confirm at plan review.
   - **RESOLVED (owner, 2026-11-24, CONTEXT D-15):** contract kept; no `error` key at exit 0/1; sync reports the kind in its own `refusal` payload field. The recommendation above is superseded.

2. **Fork-layout counterpart exit.** Pitfall 2 shows the existing fixture gives 4 (`no_such_remote`), not 6.
   - Options: (a) keep the fixture and expect 4, with `rust_stderr` `"names the remote upstream, which this repository does not define"` (from `src/model/mod.rs:247-255`); (b) change the fixture to `git remote set-url upstream <missing path>` so the fetch fails and gives 6 per D-05 (oracle 128, measured `does not appear to be a git repository`).
   - Either way the case can no longer be Parity: make it `Class::Regression` with `OracleSide::Recorded(no_change(128))`.
   - Recommendation: (b) for the counterpart (it matches the todo's intent and proves D-05), plus (a) as an extra scenario. The todo text says 6, so the **operator** confirms.
   - **RESOLVED (owner, 2026-11-24, CONTEXT D-16):** option (b) for the counterpart (broken URL, exit 6) plus (a) as a separate removed-remote scenario (exit 4).

3. **Record ref vs parity.** Options:
   - (a) A case-level, Rust-side-only ref addendum (for example `Case::rust_refs_added(vec![RefExpect{ name: "refs/wsx/synced/workspace/dev", tip }])`) that the comparator adds to the Rust target only, with `Unchanged` becoming "unchanged plus these". It needs a `Tip` that can name "the object ref X holds", because `Tip` today is only `Unchanged | Commit(CommitExpect)` (`outcome.rs:96-102` [VERIFIED]). `Tip::Commit(feat_b)` already works for merged cases.
   - (b) Reclassify every sync case `fixed:` ("oracle keeps no last-merged record"). That breaks the IF-02 rule (it needs a Parity control) and loses parity meaning.
   - Recommendation: (a), with a negative control test showing that a missing or wrong record fails the Rust side.
   - **RESOLVED (Claude's call, CONTEXT D-18):** option (a), Rust-side-only ref expectation with a negative control.

4. **SC4 "fixed:" and the hook-refusal kind.** The stale report differs only in output, so it cannot be a valid `fixed:` under the current comparator. Recommend Parity plus a pinned `rust_stdout`/`rust_stderr` naming the worktree path, plus a contract JSON case asserting `stale_checked_out` and the path. Separately, D-08's kind list has no entry for "merge not committed (hook refused)" (Pattern 4b) or "merge refused before starting" other than untracked overwrite; the planner names them (exit 1 suggested).
   - **RESOLVED (owner, 2026-11-24, CONTEXT D-17):** Parity + pinned output + JSON contract case; comparator not extended. Extra refusal kinds are named by the planner.

5. **Non-terminal prompts.** Should the fetch child also set `GIT_ASKPASS`/`SSH_ASKPASS_REQUIRE=never`, or `ssh -o BatchMode=yes` via `GIT_SSH_COMMAND`? Both override user config. Recommendation: no; rely on `GIT_TERMINAL_PROMPT=0` plus the deadline, and document it. Operator call if "never prompts" must cover GUI helpers.
   - **RESOLVED (Claude's call, CONTEXT D-19):** only `GIT_TERMINAL_PROMPT=0`; no askpass/ssh overrides.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| git | everything | ✓ | 2.56.1 (min 2.54) | — |
| cargo/nextest gate | tests | ✓ via `scripts/check.sh` (pinned tools in `.tools/bin`, STATE) | pinned | container `scripts/check-in-container.sh` |

No missing dependencies.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest (pinned in `scripts/install-tools.sh`), Rust unit tests + `tests/harness` integration binary |
| Config file | `.config/nextest.toml` |
| Quick run command | `scripts/check.sh test -E 'test(=<module::name>)'` |
| Full suite command | `scripts/check.sh all` |

### Phase Requirements → Test Map (names proposed; all ❌ Wave 0 unless noted)
| Req / SC | Behavior | Type | Automated Command |
|----------|----------|------|-------------------|
| WSYNC-01/SC1 | merge from workspace worktree matches oracle | scenario | `scripts/check.sh test -E 'test(=sync::self_test::rust)' && scripts/check.sh test -E 'test(=sync::self_test::oracle)'` (exists, flip) |
| WSYNC-01/SC1 | from another worktree | scenario fixed: | `scripts/check.sh test -E 'test(=sync::sync_from_feature_worktree::rust)' && scripts/check.sh test -E 'test(=sync::sync_from_feature_worktree::oracle)'` |
| WSYNC-01 | env scrub: merge targets W, not caller (leak control) | unit | `scripts/check.sh test -E 'test(=git::merge::tests::merge_in_sibling_ignores_hook_git_dir)'` |
| WSYNC-01 | exact argv/message/parent order; `merge.log`/`merge.ff=only`/`mergeOptions` neutralised | unit | `scripts/check.sh test -E 'test(=git::merge::tests::merge_message_is_exact_under_merge_log)' && scripts/check.sh test -E 'test(=git::merge::tests::merge_is_real_under_merge_ff_only)'` |
| WSYNC-01/SC2 | dirty refused, nothing changed (staged, unstaged, submodule; untracked-only allowed control) | scenario + unit | `scripts/check.sh test -E 'test(=sync::dirty_workspace_refused::rust)' && scripts/check.sh test -E 'test(=git::merge::tests::untracked_only_is_clean)' && scripts/check.sh test -E 'test(=git::merge::tests::moved_submodule_is_dirty_despite_ignore_all)'` |
| WSYNC-01/SC2 | not checked out anywhere / detached refused | scenario | `scripts/check.sh test -E 'test(=sync::workspace_not_checked_out::rust)'` |
| D-12 | in-progress op named; stale holder exit 5 | unit | `scripts/check.sh test -E 'test(=sync::tests::rebase_in_progress_is_refused_by_name)' && scripts/check.sh test -E 'test(=sync::tests::missing_holder_is_stale_worktree)'` |
| WSYNC-01/SC3 | cross-worktree conflict aborted, no pending marker, paths byte-safe | scenario + unit | `scripts/check.sh test -E 'test(=sync::conflict_from_feature_worktree::rust)' && scripts/check.sh test -E 'test(=git::merge::tests::conflict_paths_are_raw_bytes)'` |
| Pitfall 5 | hook-refused merge from another worktree aborted | unit | `scripts/check.sh test -E 'test(=sync::tests::hook_refused_merge_is_aborted_in_sibling)'` |
| D-07 | untracked overwrite reported, no MERGE_HEAD | scenario | `scripts/check.sh test -E 'test(=sync::untracked_would_be_overwritten::rust)'` |
| WSYNC-02/SC1 | up to date: exit 0, no commit (record written) | scenario | `scripts/check.sh test -E 'test(=sync::already_up_to_date::rust)'` (exists, flip) |
| WSYNC-02/SC3 | conflict left in workspace worktree, files named | scenario | `scripts/check.sh test -E 'test(=sync::conflict_in_workspace_worktree::rust)'` |
| WSYNC-03/SC4 | ff when checked out nowhere; stale with path when checked out; diverged left alone | scenario + unit | `scripts/check.sh test -E 'test(=sync::stale_checked_out_integration::rust)' && scripts/check.sh test -E 'test(=sync::tests::diverged_local_integration_is_left_alone)'` |
| WSYNC-04/SC5 | rewrite refused; ordinary advance (control) merges | scenario | `scripts/check.sh test -E 'test(=sync::integration_rewritten_refused::rust)' && scripts/check.sh test -E 'test(=sync::integration_rewritten_refused::oracle)'` |
| WSYNC-04 | TOFU record written; CAS update; graft refused (known-positive: graft makes is-ancestor 0) | unit | `scripts/check.sh test -E 'test(=sync::tests::first_sync_writes_record)' && scripts/check.sh test -E 'test(=sync::tests::grafted_repo_is_refused)' && scripts/check.sh test -E 'test(=sync::tests::shallow_repo_is_refused)'` |
| D-05 | fetch failure exit 6, nothing changed | scenario | `scripts/check.sh test -E 'test(=sync::fork_layout::rust)'` (counterpart revised) |
| D-11 | fetch child gets `GIT_TERMINAL_PROMPT=0` and its own deadline | unit | `scripts/check.sh test -E 'test(=git::spawn::tests::run_output_within_stops_a_child_past_its_deadline)'` |
| IF-01 | schema, pin, exit kinds doc | contract | `scripts/check.sh test -E 'test(=contract::every_command_output_matches_its_schema)' && scripts/check.sh test -E 'test(=contract::every_command_prints_one_json_object)' && scripts/check.sh test -E 'test(=exit::tests::exit_codes_doc_lists_every_class_and_kind)'` |
| IF-02 | sync no-agent-files run | registry | `scripts/check.sh test -E 'test(=registry::every_command_runs_in_a_repo_without_agent_files)' && scripts/check.sh test -E 'test(=registry::every_scenario_is_well_formed)'` |

### Sampling Rate
- **Per task commit:** the named tests of the task, chained with `&&`.
- **Per wave merge:** `scripts/check.sh all`.
- **Phase gate:** `scripts/check.sh all` green, and `scripts/check-in-container.sh all`.

### Wave 0 Gaps
- [ ] Harness: Rust-side ref addendum plus a `Tip` that names a ref's current object (Open Q3), with a negative-control test.
- [ ] Harness: a pending-merge checkout expectation for the in-place conflict (Pitfall 6).
- [ ] Fixture helpers: a force-push rewrite of a remote branch; record pre-seed via `update-ref`; detach `work`; feature worktree checked out on `develop`.
- [ ] Spawner: production per-child deadline plus an `Output`-returning method.
- [ ] `docs/json/sync.v1.schema.json` and its `SCHEMA_PINS` entry (currently 2 entries, `contract.rs:1655-1658`).

## Security Domain

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2/V3 Authentication/Session | no | — (credentials stay in git's helpers; wsx never prompts) |
| V4 Access Control | yes (repo ownership) | existing `ForeignOwner`/safe.directory refusals; git refuses foreign worktrees itself |
| V5 Input Validation | yes | branch names via `is_branch_name`/`check_full_ref_name` (`src/git/refs.rs:59,75`); `--end-of-options` before fetch operands; ids not names to merge |
| V6 Cryptography | no | signing is git's (`commit.gpgsign` honoured) |
| V7 Logging | yes | git's stderr is passed through; never print the remote URL (credentials), as the guard does |

| Threat | STRIDE | Mitigation |
|--------|--------|------------|
| Hook/env `GIT_DIR` redirecting the merge to another worktree (measured) | Tampering | the spawner's local-env-var removal for other-worktree children |
| Ambiguous refname merging the wrong commit (measured) | Tampering | merge the object id |
| Graft making a rewritten lineage look descended (measured) | Tampering/Spoofing | refuse grafts/shallow (exit 5) |
| Hung network/credential helper | DoS | 120 s fetch deadline, `GIT_TERMINAL_PROMPT=0` |
| Concurrent sync racing the record/branch | Tampering | CAS `update-ref` (measured refusal text) |

## Sources

### Primary (HIGH confidence)
- Measured probes, git 2.56.1, scratch repos (all quoted outputs above).
- Code read this session: `src/git/spawn.rs`, `src/git/repo.rs`, `src/git/refs.rs`, `src/model/mod.rs`, `src/exit.rs`, `src/cli/mod.rs`, `src/cli/commands.rs`, `src/guard/mod.rs`, `src/git/mod.rs`, `tests/harness/{sync,scenario,outcome,registry,rust,oracle,contract,action,env,fixture,check}.rs`, `tests/oracle/sync-workspace.sh`, `docs/json/README.md`, `docs/exit-codes.md`, 05/06 CONTEXT.

### Secondary (MEDIUM)
- git-scm.com docs for `update-ref` (empty old value) and `gitcli` (`--end-of-options`): cited from knowledge, not fetched this session `[CITED]`.

## Metadata

**Confidence breakdown:**
- Git behaviour: HIGH (measured, one run each).
- Code facts: HIGH (read with line numbers).
- Harness design (Open Q3/Q4): MEDIUM (recommendation; not prototyped).
- Deadline values: LOW (judgement, `[ASSUMED]`).

**Research date:** 2026-11-24
**Valid until:** 2026-12-24 (stable; re-measure if the pinned git image changes)
