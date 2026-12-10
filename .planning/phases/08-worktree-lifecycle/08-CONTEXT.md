# Phase 8: Worktree lifecycle - Context

**Gathered:** 2026-12-08
**Status:** Ready for planning
**Mode:** `--auto` (every decision below is Claude's recommended default, picked without asking; the owner reviews them at plan review). None reverses a locked decision from an earlier phase.

<domain>
## Phase Boundary

wsx gains four commands that close the feature-branch loop without an orchestrator:
`wsx new <branch>` (sync, then branch + worktree from the workspace branch, record origin under
`refs/wsx/`), `wsx update <branch>` (merge the workspace branch into a started branch),
`wsx land <branch>` (`--no-ff` merge back into the workspace branch) and `wsx rm <branch>`
(remove worktree and branch once landed both ways). Requirements: WTREE-01..06, CONF-06.
The phase also supplies the real recorded-branch set to workspace-branch candidate selection
(obligation from 04 D-17), and fixes issues #42, #43 and #44 (owner decision, 2026-12-08).

Out: `wsx cut`'s records (cut source tip, PR branch, replay mapping, WTREE-05's cut half) are
phase 9; GUARD-04 (pre-commit guard reading these records) is not phase 8; submodules in new
worktrees (WTREE-07) is v2; #47 (cut exit 128) is phase 9.

</domain>

<decisions>
## Implementation Decisions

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
  workspace branch. (Owner, confirmed 2026-12-08: keep; the literal reading, where built-ins
  count, was rejected.)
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

### Decided after research (2026-12-08)
Owner answers to 08-RESEARCH's decision challenges, given in this session:
- **D-22:** (Owner, amends D-16's third case.) A branch whose change landed through a squash still
  counts as landed when a later integration edit touches the same lines: matching is by patch-id,
  and the content fallback does not override a patch-id match. Only a concurrent edit inside the
  squashed hunk's context before the squash refuses (research case C).
- **D-23:** (Owner, research C6.) `rm` accepts that `git worktree remove` deletes ignored files and
  prints how many ignored paths it removed.
- **D-24:** (Owner, confirms D-04.) The record ref name `refs/wsx/new/<branch>` is locked; the
  one-way gate on D-04 is answered and needs no further checkpoint.
- **D-30:** (Owner, 2026-12-09, amends D-04; gap closure for 08-VERIFICATION.md WR-03.) The record
  `refs/wsx/new/<branch>` is the branch's fork from the workspace branch, not fixed at the commit
  the branch was created from. When `wsx update` or a `wsx new` re-run fast-forwards a branch whose
  tip, read before the fast-forward, equals its record, the record moves to the new tip by
  compare-and-swap on the value read, with a reflog reason. A branch with commits since its record
  keeps its record. The ref name (D-24) is unchanged. If the record move fails for a measured
  reason and the first-parent absorbed fallback then fails a started-branch control, neither ships
  and the run stops and reports.
- **D-31:** (Owner, 2026-12-09, fixes the reading of D-10 and D-29; gap closure for GitHub issue 50.)
  For a recorded branch, "no commits of its own" means its tip equals its record (D-30's test), not
  that its tip is an ancestor of the workspace tip. A recorded branch whose tip differs from its
  record is a started branch: `wsx update` makes its normal `--no-ff` merge and a `wsx new` re-run
  reports it as started; neither fast-forwards it. The landed check treats an update merge as
  absorbing only what that merge brought in. An unrecorded branch keeps the earlier rule.

**D-32:** (Owner, 2026-12-10, amends D-16's third case for merge landings; GitHub issue 55.) Option A:
  when every one of the branch's own commits is on the integration ref because it was merged there,
  and a later integration edit changed one of its paths, `wsx rm` removes it with a new landed kind
  `merge`. This moves rm's JSON to schema version 2 (rm.v2.schema.json); v1 is not edited.

**D-33:** (Owner, 2026-12-10, GitHub issue 64.) Option (a): the merge step used by `wsx update` and
  `wsx land` re-reads the holder worktree's branch just before and just after the merge. A switch
  before the merge refuses (not_checked_out) with nothing merged; a merge, conflict or fast-forward
  that ran on another branch is reported as merge_unverified naming that branch, nothing undone. D-11
  is unchanged; the residue is a switch inside git's own start-up, which is reported, not prevented.


Claude's calls on the remaining challenges (within remit; can be challenged at plan review):
- **D-25:** (Narrows D-07, research C1.) `new` continues past sync only on a sync refusal or an error
  proven to be the fetch child's own failure (typed predicate in sync); every other exit-6 error
  (merge not aborted, unverified, timed out, record not written, state unreadable) stops `new`.
- **D-26:** (Research C3.) `worktree::rm_after_squash_merge`'s fixture writes the
  `refs/wsx/new/feature/topic` record, its removed outcome includes the record, and an
  unrecorded-branch control expects the D-14 refusal; the scenario doc notes the fixture change.
- **D-27:** (Amends D-03 and D-20, research C4.) Printed paths use `shell_path` (which accepts
  spaces), not `shell_word`, with the placeholder fallback.
- **D-28:** (Amends D-08.) Branch names are validated with the existing `git::is_branch_name`, not
  `git check-ref-format --branch`, which expands `@{-1}`.
- **D-29:** (Research Pitfalls 1, 2, 4, 7.) `rm`'s dirty check counts untracked files as well as
  tracked changes; a locked worktree is refused with `git worktree unlock` printed, even under
  `--force`; `update` on a branch with no commits of its own fast-forwards (`merge --ff-only`) and
  reports it, keeping a real merge for a started branch; `wsx.worktreeDir` is resolved from the main
  worktree's root.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Requirements and roadmap
- `.planning/ROADMAP.md` §Phase 8 — goal and success criteria 1–5
- `.planning/REQUIREMENTS.md` — WTREE-01..06, CONF-05, CONF-06, WSYNC-01/02 (dirty/conflict rules land reuses)

### Prior decisions this phase builds on
- `.planning/phases/04-repo-model/04-CONTEXT.md` — D-17 (recorded set obligation), D-20 (`wsx.worktreeDir`), D-04 (no base remote)
- `.planning/phases/07-workspace-sync/07-CONTEXT.md` — D-01 (`refs/wsx/` namespace), D-07..D-15, D-18
- `.planning/phases/07.1-sync-fixes/07.1-LEARNINGS.md` — own-merge proof (#22), `checked_out_twice`, state-unreadable kinds
- `CONTRIBUTING.md` — workflow, design constraints, AI change acceptance bar
- `docs/json/README.md`, `docs/json/sync.v1.schema.json` — the JSON contract new schemas follow

### Oracle and harness
- `tests/oracle/phase-worktree.sh` — oracle `new` behaviour (personal-path check L68–74, re-run ff L83–86, worktree add L91–94)
- `tests/harness/worktree.rs` — recorded scenarios, incl. `rm_after_squash_merge` (rust_only until phase 8)

### Issues in scope
- GitHub #42, `.planning/phases/03-git-adapter/deferred-items.md` — test config scrub
- GitHub #43, `.planning/phases/06-pre-push-guard/deferred-items.md` — maintenance race
- GitHub #44 — ForeignOwner quoting

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src/sync/mod.rs`, `src/sync/report.rs`: sync to call from `new`; dirty-tree, conflict, own-merge and record-write patterns for `land`/`update`
- `src/git/worktrees.rs`, `src/git/merge.rs`, `src/git/refs.rs`: worktree listing, merge and `update-ref` helpers
- `src/git/quote.rs` `shell_word`: printed-command quoting
- `src/model/mod.rs`: `recorded` input to candidate selection (L396)
- `src/git/testing.rs` `rerun_scrubbed` (L1083): the #42 fix point

### Established Patterns
- Refusals exit 1 with a command-specific `refusal` field; errors use IF-01 codes (`src/exit.rs`)
- Ancestry via the git binary; environment only on the child (`Command::env`)
- One test per scenario, negative control per measurement

### Integration Points
- `src/check/mod.rs:119` and `src/guard/mod.rs:132`: replace the empty recorded set
- `src/cli/commands.rs` `COMMANDS`: four new entries

</code_context>

<specifics>
## Specific Ideas

- `wsx new` must match the recorded `phase-worktree.sh` outcome minus its ROADMAP lookup (SC1); it reads no ROADMAP or planning file.

</specifics>

<deferred>
## Deferred Ideas

- `wsx cut` records under `refs/wsx/` — phase 9
- GUARD-04 pre-commit guard allowing personal paths on recorded branches — its own phase
- #47 cut exit 128 — phase 9

### Reviewed Todos (not folded)
- "Re-verify Phases 1-3 and 03.1 before milestone audit" (score 0.9) — keyword match only (planning); a milestone-audit task, not worktree lifecycle.
- "Re-check Dependabot after first merge to main" (score 0.6) — keyword match only; tooling follow-up tied to a merge to main.

</deferred>

---

*Phase: 08-worktree-lifecycle*
*Context gathered: 2026-12-08*
