# Phase 9: PR cut replay - Context

**Gathered:** 2026-12-10
**Status:** Ready for planning
**Mode:** interactive. The owner answered "you decide" on every gray area, so each numbered decision
below is Claude's call within the requirements and can be challenged at plan review. D-01 was
reviewed with the owner and confirmed on 2026-12-10 (one-way for the ref name). None reverses
a locked decision from an earlier phase.

<domain>
## Phase Boundary

`wsx cut [--scope <s>] [--allow-dirty] [<pr-branch>]` builds a PR branch from the freshly fetched
`<base-remote>/<integration>` by replaying the source branch's commits with `git cherry-pick` in a
temporary detached worktree under the common git dir. It strips personal paths, drops personal-only
commits, refuses unsupported merges and personal-to-shared renames or copies, writes the PR
branch ref only after every commit has replayed, records the cut under `refs/wsx/`, never pushes,
and leaves the user's checkout untouched. Requirements: PRCUT-01, -02, -03, -06, -07. The phase also
enables the Rust side of the cut scenarios in `tests/harness/cut.rs` and fixes GitHub #47.

Out (phase 10): the post-replay personal-path audit (PRCUT-04), commit fidelity and
`--allow-incomplete` (PRCUT-05), re-cutting over an existing PR branch and `--force` (PRCUT-08),
and the divergence check before the cut (PRCUT-09). GUARD-04 (the pre-commit guard that reads cut
records) is its own phase.

</domain>

<decisions>
## Implementation Decisions

### Cut record (SC5; read by PRCUT-08 in phase 10 and by GUARD-04)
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
- **D-02:** (Stale-record deletion amended by D-24.) The PR branch ref (expected old value: absent), its record and any stale-record deletion
  (D-01) are written in one
  `git update-ref --stdin` transaction (`src/git/transaction.rs`) after the last commit replays, with a
  reflog reason. Neither exists without the other.

### Command shape (PRCUT-01, PRCUT-06)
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

### Replay (PRCUT-02, PRCUT-03, PRCUT-07)
- **D-10:** (Amended by D-25; extended by D-26.) For each commit: `git cherry-pick --no-commit` in the temp worktree, remove personal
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
- **D-14:** (Amended by D-27.) Merge classification: a two-parent merge whose second parent is an ancestor of the base
  tip or the workspace tip is skipped. The cut refuses, naming the merge, if the merge's result in
  non-personal paths differs from git's automatic merge of its parents (`git merge-tree
  --write-tree`). Octopus merges and any other merge refuse. Research confirms the comparison on
  the existing `merge_resolution_*` scenarios.
- **D-15:** A git failure during replay, a signing failure included, is exit 6 with git's error. The
  target ref is not written, and the temp worktree is removed.

### Fetch, failure and cleanup (PRCUT-03, SC4)
- **D-16:** The cut always fetches the integration branch from the base remote first, as sync does
  (07 D-04, D-05, D-11): `GIT_TERMINAL_PROMPT=0`, sync's network deadline, and a failed fetch is exit 6
  with nothing created. With no base remote configured (04 D-04) the local integration branch is the
  base. There is no `--no-fetch` flag.
- **D-17 (#47):** A base remote that is configured but missing resolves as `no_such_remote`, exit 4,
  as for sync. `fork_layout`'s counterpart expects exit 4, `NO_BASE_REMOTE_EXIT` and its
  "oracle-observed" wording are removed, and the fix commit references #47.
- **D-18:** (Amended by D-28.) The temp worktree is `git worktree add --detach` at `<common-dir>/wsx/cut/<unique>` (pid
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

### Command contract
- **D-22:** `cut` joins the `COMMANDS` table (`src/cli/commands.rs`) with a pinned
  `docs/json/cut.v1.schema.json` and follows IF-01 and IF-02 like sync. Refusals exit 1 with
  `refusal: {kind, message}` and no `error` key (07 D-15, 08 D-18). The refusal kinds include
  detached source, dirty source, existing PR branch, unresolved conflict, unsupported merge,
  merge with resolution changes, personal rename or copy, and nothing to replay. The planner names
  the fields; the report carries the replayed mapping, the dropped and already-applied commits,
  `modified`-path changes and dirty paths. The model is resolved before any other repo read (08
  D-20). Printed paths use `shell_path` (08 D-27).
- **D-23:** (Amended by D-29.) Harness: the Rust side of every cut scenario is enabled. Its `fixed:` classes stay as
  recorded. The cut record is a Rust-side-only expectation with a negative control, as for the sync
  record (07 D-18) and the `new` record (08 D-21).

### Amendments after research (Owner, 2026-12-10)
Decided by the owner on 2026-12-10 in the plan-phase session, after `09-RESEARCH.md` measured git
2.56.1 against the decisions above. Where one of these differs from an earlier decision, this one
governs.

- **D-24:** (Amends D-01 and D-02.) Git refuses to delete a stale record and create a nested one
  (`refs/wsx/cut/a` and `refs/wsx/cut/a/b`, either way round, and a same-name delete plus create)
  in one transaction. Stale records are deleted in their own `git update-ref --stdin` transaction
  immediately before the transaction that writes the PR branch and its record. D-02's guarantee is
  unchanged for the branch and its record: neither exists without the other. If the second
  transaction fails, a stale record is gone and nothing else changed.
- **D-25:** (Amends D-10's "runs no hooks".) `--no-verify` leaves `prepare-commit-msg` and
  `post-commit` running, and `post-checkout` and `post-index-change` run in the temp worktree.
  Replay children silence those four events with both `core.hooksPath=/dev/null` and
  `hook.<event>.enabled=false`; either alone leaves hooks running. Only replay children are
  silenced: the final publishing transaction gets neither option, so the user's
  `reference-transaction` hooks still see the publish. A scenario with a message-rewriting
  `prepare-commit-msg` hook pins it, with a control. Whether `hook.<event>.enabled` exists on the
  supported minimum git (2.54) is unverified (RESEARCH A1); the plan must test it on the minimum or
  bring the gap back to the owner.
- **D-26:** (Extends D-10 and D-12.) With git's default rename detection a cherry-pick can apply a
  personal file's edit to a similar shared file on the base, exit 0, with nothing for the strip to
  remove. The replay uses the leak guard of RESEARCH Pattern 4 step 3: pick with default options,
  and when a staged non-personal path is not one of the commit's own non-personal paths and the
  commit changes a personal path that the base lacks, reset and pick again with `-X no-renames`.
  A legitimate upstream rename with no personal candidate keeps working; the mixed case becomes a
  conflict refusal. A `fixed:` scenario pins the leak, with a control. The guard was reasoned from
  measured parts and not run (RESEARCH A3); if it cannot be made to hold, the choice returns to the
  owner (the alternative is always `-X no-renames`).
- **D-27:** (Amends D-14.) The literal merge-tree comparison refuses
  `merge_resolution_only_personal_file`, which expects exit 0. Merge classification follows rule R
  of RESEARCH Pattern 3: D-14's comparison, except that a path git reported as conflicted and that
  the merge resolved to exactly one parent's version is not an own resolution change. A merge that
  reverts a cleanly merged file still refuses.
- **D-28:** (Amends D-18.) `git worktree prune` has no scoped form and would drop the user's
  unrelated stale registrations. The drop guard runs `git worktree remove --force` only.
- **D-29:** (Amends D-23.) `scoped_and_unscoped_commits` stays disabled with its phase 10 reason
  (it needs PRCUT-05). `signing::cut_replay_signed` is a cut scenario outside `cut.rs` and is
  enabled with the others.
- **D-30:** An unscoped cut that finds nothing to replay because the branch's commits are already in
  the workspace branch (after `wsx land`) refuses with a message that says so and suggests
  `--scope`.
- **D-31:** D-05 stands as written: a scoped cut classifies every merge in its range, including sync
  and land merges in the workspace history. A refusal for such a merge names it and says that it
  is in the workspace history.

### Claude's Discretion
D-02..D-23 were Claude's calls after the owner answered "you decide" on the gray areas; D-01 is the
owner's, confirmed after a review of Claude's first call
(record layout, command shape, awkward commits, fetch, failure and cleanup).

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Requirements and roadmap
- `.planning/ROADMAP.md` §Phase 9 — goal and success criteria 1–5
- `.planning/REQUIREMENTS.md` — PRCUT-01, -02, -03, -06, -07 (this phase); PRCUT-04, -05, -08, -09
  (phase 10, so phase 9 must not foreclose them); CONF-01, CONF-02 (personal and `modified` paths);
  GUARD-04 (reads cut records)

### Prior decisions this phase builds on
- `.planning/phases/07-workspace-sync/07-CONTEXT.md` — D-01 (`refs/wsx/`), D-04/D-05/D-11 (fetch),
  D-07/D-12 (dirty rule), D-15, D-18 (record expectation)
- `.planning/phases/08-worktree-lifecycle/08-CONTEXT.md` — D-04/D-24/D-30 (`refs/wsx/new/`),
  D-18/D-20/D-21/D-27/D-28
- `.planning/phases/04-repo-model/04-CONTEXT.md` — D-04 (no base remote)
- `.planning/phases/06-pre-push-guard/06-CONTEXT.md` — D-07 (`-z` reads, options that defeat path
  rewriting)
- `CONTRIBUTING.md` — workflow, design constraints, AI change acceptance bar
- `docs/exit-codes.md`, `docs/json/README.md`, `docs/json/sync.v1.schema.json` — the contract

### Oracle and harness
- `tests/oracle/cut-pr-branch.sh` — oracle cut (scope regex L144–146, name inference L74–86,
  replay loop L180–228, audit and fidelity L240–280)
- `tests/harness/cut.rs` — recorded scenarios: `fork_layout` (L1197, #47), `conflict_leaves_partial_pr_branch`,
  `existing_pr_branch_with_extra_commits`, `merge_resolution_*`, `quoted_personal_names`,
  `scoped_and_unscoped_commits` (phase 10's PRCUT-05)
- `tests/harness/rust.rs` L35–64 — how the harness invokes `wsx cut`

### Issues in scope
- GitHub #47 — cut `fork_layout` expects the oracle-observed exit 128

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src/git/merge.rs`: `fetch_branch`, `is_ancestor`, `git_merge_base`, `update_ref_logged`, `commit_parents`, `unmerged_paths`
- `src/git/transaction.rs` `prepare_ref_transaction`/`commit`/`abort`: the atomic PR-branch and record write (D-02)
- `src/git/worktrees.rs`: `worktree_add`, `worktree_remove`, `worktree_list`, `tracked_changes`, `pending_operation`, `head_branch`
- `src/model`: the resolved personal-path list (CONF-02) and `modified` entries
- `src/sync/mod.rs`: fetch, dirty and refusal patterns; `interrupted_sync` test pattern for D-21
- `src/git/quote.rs` `shell_path`

### Established Patterns
- Refusals exit 1 with a `refusal` field; errors use IF-01 codes (`src/exit.rs`)
- Ancestry and merges go through the git binary, not gix
- Environment is set only on the child (`Command::env`); `set_var` is banned
- One test per scenario with a negative control; nextest filters with `--no-tests=fail`

### Integration Points
- `src/cli/commands.rs` `COMMANDS`: a new `cut` entry
- A new `src/cut/` module beside `src/sync/` and `src/worktree/`
- `tests/harness/cut.rs`: enable the Rust side; fix `fork_layout` (#47)

</code_context>

<specifics>
## Specific Ideas

- The phase-10 checks (audit, fidelity, re-cut, divergence) must be able to attach to the replay
  without reshaping it. In particular, D-01's mapping and D-11's dropped and already-applied lists
  are the inputs PRCUT-05 needs.

</specifics>

<deferred>
## Deferred Ideas

- PRCUT-04 audit, PRCUT-05 fidelity and `--allow-incomplete`, PRCUT-08 re-cut and `--force`,
  PRCUT-09 divergence check first — phase 10
- GUARD-04 pre-commit guard reading cut records — its own phase

### Reviewed Todos (not folded)
Checked 2026-12-10 at the owner's request ("verify if we really need either, if not discard").
Both are still needed, so both stay pending; neither is phase 9 work.
- "Re-check Dependabot after first merge to main": `origin/main` still holds only the 0.1.0 commit and has
  no `.github/dependabot.yml`, so the check cannot run until the first release merge.
- "Re-verify Phases 1-3 and 03.1 before milestone audit": deferred by the owner to just before the
  milestone audit, which has not happened yet.

</deferred>

---

*Phase: 09-pr-cut-replay*
*Context gathered: 2026-12-10*
