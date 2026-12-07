# Phase 7: Workspace sync - Context

**Gathered:** 2026-11-24
**Status:** Ready for planning

<domain>
## Phase Boundary

`wsx sync`: merge `<base-remote>/<integration>` into the workspace branch by a real merge (never a
rebase), from any worktree of the repo, in the worktree that has the workspace branch checked out,
without leaving any checkout stuck mid-merge; fast-forward a local integration branch that no
worktree has checked out; refuse after the integration branch is rewritten. Requirements WSYNC-01..04
and the five ROADMAP success criteria fix most behaviour; this file records only what they leave
open. A recovery command for a rewritten integration branch (WSYNC-05) is out of scope.

</domain>

<decisions>
## Implementation Decisions

The owner chose every numbered decision below explicitly (2026-11-21 to 2026-11-24, via devflow).
The calls under "Claude's Discretion" were shown to the owner before each "next area" answer and
can be challenged at plan review. None reverses a locked decision from an earlier phase.

### Last-merged record (WSYNC-04)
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

### Fetching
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

### Dirty workspace worktree
- **D-07:** Only tracked changes make sync refuse: staged or unstaged changes to tracked files, and a
  submodule whose checkout differs. Untracked files are allowed; if the merge would overwrite one,
  git refuses before touching anything and wsx reports git's refusal (no checkout is left
  mid-merge). Ignored files never count.

### Output and exit codes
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

### Decided after research (2026-11-24)
Owner decisions on 07-RESEARCH's open questions, via devflow:
- **D-15:** (Owner, amends D-08's "error.kind" wording.) The phase-5 JSON contract stays: a run that
  exits 0 or 1 carries no `error` key (`docs/json/README.md`, `tests/harness/contract.rs`). Sync's
  exit-1 refusals report their kind in a sync-specific payload field (e.g. `refusal: {kind, message}`)
  beside its normal fields. No phase-5 artefact changes.
- **D-16:** (Owner.) `sync::fork_layout`'s counterpart fixture points `upstream` at a missing path, so
  the fetch itself fails and the case expects exit 6 (D-05), nothing changed. The old fixture (remote
  removed while `wsx.baseRemote` names it) becomes its own scenario expecting exit 4 (no such
  remote). Neither is Parity, since the oracle's 128 is not an IF-01 code.
- **D-17:** (Owner.) SC4 is proven by a Parity scenario with pinned wsx output naming the stale
  worktree's path, plus a contract JSON case asserting `stale_checked_out` with that path. ROADMAP's
  "a `fixed:` scenario" is read as "proven against the oracle's silent skip"; the comparator is not
  extended for output-only differences.
- **D-18:** (Claude's call.) The record ref does not break oracle parity: the harness gets a
  Rust-side-only ref expectation for `refs/wsx/synced/<branch>` (research Open Question 3, option a),
  with a negative control proving a missing or wrong record fails the Rust side.
- **D-19:** (Claude's call.) The fetch sets only `GIT_TERMINAL_PROMPT=0`; it does not override
  `GIT_ASKPASS`, `SSH_ASKPASS_REQUIRE` or the ssh command, since those replace user configuration.
  The fetch deadline bounds any helper that waits.

### Folded Todos
- **Replace oracle-observed exit 128 under IF-01** (`.planning/todos/pending/2026-10-26-replace-oracle-observed-exit-128-under-if-01.md`):
  `sync::fork_layout`'s counterpart expects exit 128, the code devflow's script returned when the base
  remote is gone (accepted as AR-02-02 on condition it is replaced before the Rust side is enabled).
  Phase 7 enables sync's Rust side, so that counterpart's expected exit becomes the IF-01 code (6 per
  D-05, a failed fetch) and its "oracle-observed" doc-comment wording goes. `cut::fork_layout` stays
  for phase 9.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Requirements and scope
- `.planning/REQUIREMENTS.md` — WSYNC-01..04 (lines ~84-87), WSYNC-05 deferred, WTREE-01/WTREE-06 (later callers of sync's behaviour)
- `.planning/ROADMAP.md` — Phase 7 goal and five success criteria
- `.planning/reviews/m1-prior-art/SUMMARY.md` and `review-agy.md` §C3 — why a cross-worktree conflict is aborted, not left in place

### Oracle and harness
- `tests/oracle/sync-workspace.sh` — the oracle's sync (fetch, local fast-forward with `|| true`, merge message)
- `tests/oracle/README.md`, `tests/oracle/oracle.patch` — how the oracle is pinned and patched
- `tests/harness/sync.rs` — the six existing sync scenarios, incl. `fork_layout`
- `tests/harness/action.rs`, `tests/harness/oracle.rs` — scenario actions and the comparator

### Earlier contracts this phase must follow
- `.planning/phases/04-repo-model/04-CONTEXT.md` — D-02..D-10 remotes and integration chain, D-16/D-21 not-configured, D-17 `refs/wsx/` record (phase 8), D-32 grafts/shallow
- `.planning/phases/05-divergence-check-and-command-contract/05-CONTEXT.md` — D-06 exit classes, D-07 exhaustive classification, D-08..D-10 JSON contract and schema pinning
- `.planning/phases/06-pre-push-guard/06-CONTEXT.md` — D-06 git-binary reads and graft/shallow refusal, 10 s child timeout
- `docs/exit-codes.md`, `docs/json/README.md` — published exit codes and schema conventions
- `.planning/STATE.md` — "Blockers/Concerns": rust_stderr pinning per enabled scenario, model resolved first, gix reads vs grafts

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src/git/spawn.rs` `Git` (`run`, `run_without_vars`, `run_setting_vars`, `with_deadline`, `with_own_worktree`): every git child with env scrubbing and deadlines; the fetch needs its own deadline.
- `src/git/repo.rs` `Repo::siblings`: the repo's worktrees, for finding where the workspace branch is checked out and where a local integration branch is.
- `src/model/mod.rs` `resolve`/`require`, `Integration`, `Model`: workspace branch, base remote, integration ref.
- `src/git/refs.rs` `list_refs`, `is_branch_name`, `check_full_ref_name`, `refuse_replace_refs`.
- `src/check/` and `src/guard/` report modules: the human/JSON report pattern to copy.
- `src/exit.rs` `ExitClass`, `src/json.rs`: exit classes and the one-object JSON writer.

### Established Patterns
- Commands are `COMMANDS` entries with a pinned schema under `docs/json/` and a contract test.
- Each enabled scenario pins wsx's refusal stderr (`rust_stderr`); comparator checkout/config checks stay green.
- `std::env::set_var` is banned; environment goes on the child (`Command::env`).

### Integration Points
- `src/cli/commands.rs` `COMMANDS`, `src/main.rs` dispatch.
- `tests/harness/sync.rs` scenarios get their Rust side enabled; new `fixed:` scenarios for the improvements (run from another worktree, stale checked-out integration branch reported, rewrite refusal with an ordinary-advance control).

</code_context>

<specifics>
## Specific Ideas

- The rewrite test needs its control: an ordinary advance of the integration branch merges (SC5).
- SC4's stale checked-out integration branch is a `fixed:` scenario against the oracle's silent skip.

</specifics>

<deferred>
## Deferred Ideas

- WSYNC-05: a recovery command for a rewritten integration branch (v2). D-03 prints a manual override meanwhile.
- `--no-fetch` / offline sync: rejected for now (D-04).

### Reviewed Todos (not folded)
- Shell-quote the path in ForeignOwner's printed fix command — unrelated to sync; stays in the backlog.
- Re-check Dependabot after first merge to main — tooling, not sync.
- GSD tdd.review-checkpoint counts only feat/fix commits as GREEN — GSD tooling defect, not sync.

</deferred>

---

*Phase: 07-workspace-sync*
*Context gathered: 2026-11-24*
