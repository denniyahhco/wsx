# Phase 10: PR cut refusal gates - Context

**Gathered:** 2026-12-13
**Status:** Ready for planning
**Mode:** interactive, run by DevFlow. Each decision names who answered it: the owner, or Jev
(DevFlow's auto-answer model, answering in the owner's place when the owner did not). Jev's
answers are not owner decisions and can be challenged at plan review. Two earlier-phase
decisions change. D-01..D-04 replace 09 D-07 (an existing PR branch always refuses), which 09 D-07
itself scoped as "until PRCUT-08 lands in phase 10". D-11 lets `shared` overlap `modified`, which
narrows 04 D-12 ("a cross-kind overlap is an error"). That change is put to the owner at plan
10-01's D-11 checkpoint.

<domain>
## Phase Boundary

Four refusal gates attach to the `wsx cut` that Phase 9 built, so a cut that would leak a
personal path, silently drop code, overwrite an existing PR branch's work, or replay undeclared
divergence refuses instead, with the target ref untouched. Requirements: PRCUT-04 (post-replay
personal-path audit), PRCUT-05 (commit fidelity and `--allow-incomplete`), PRCUT-08 (existing PR
branch: recorded re-cut, `--force` with `refs/wsx/backup/`), PRCUT-09 (divergence check first).
The phase replaces 09 D-07 (an existing PR branch always refuses) and enables the Rust side of
`scoped_and_unscoped_commits` (09 D-29).

Out: GUARD-04 (the pre-commit guard that reads cut records) is its own phase. Pushing remains
out of scope (PRCUT-06).

</domain>

<decisions>
## Implementation Decisions

### Re-cut and `--force` (PRCUT-08)
- **D-01:** (Owner.) When the existing PR branch is the recorded result of a previous cut of this
  source, the cut replaces it with the new replay and replaces the record, in the 09 D-02
  publish transaction, using the recorded PR tip as the expected old value. It writes no backup,
  because nothing the user made is lost. The report and `--json` name the old and new tips.
- **D-02:** (Jev.) "Recorded result, no commits added since" means an exact match: the PR branch
  tip equals the record's PR tip, and the record's source equals this cut's source branch. Every
  other case refuses, each with its own message: commits on top of the recorded tip, a rewritten
  PR branch (the tip is neither the recorded tip nor a descendant of it), a record naming another
  source, or no record. `--force` overrides those four. A record whose version wsx does not know
  refuses even with `--force`, naming the version (09 D-01's unknown-version rule).
- **D-03:** (Jev.) Each `--force` keeps the discarded commits under its own ref, never pruned by
  wsx: `refs/wsx/backup/<pr-branch>` with a UTC timestamp suffix inside the last component (for
  example `<pr-branch>@<stamp>`). A `/<stamp>` component is not used, because it would collide
  with a PR branch nested under the same name (09 D-24). Research fixes the exact format and the
  same-second collision rule. The backup ref is written in the same transaction as the forced
  publish, so neither exists without the other. `--force` prints the commits it would discard
  (the commits reachable from the old tip and not from the new replay), and the report and
  `--json` name the backup ref. `docs/cut.md` says how to delete a backup.
  — **Reversibility:** one-way — once backup refs exist in users' repos, renaming the namespace or
  the stamp format needs `wsx migrate` or leaves old refs that later readers must still accept.
- **D-04:** (Jev.) A PR branch that is checked out in any worktree refuses the cut, even with
  `--force`, naming the worktree path. Moving the ref would leave that worktree's index and files
  describing the old tip (PRCUT-06: the cut never touches a checkout). This matches git's refusal
  of `git branch -f` on a checked-out branch.

### Fidelity and `--allow-incomplete` (PRCUT-05)
- **D-05:** (Owner, free-text answer.) A source commit left out of a `--scope` cut is accounted
  for, not a gap, only when its entire non-personal change is proven present in the current
  fetched base. It is reported as such for each omitted commit. A partial, reverted or uncertain
  change is a gap that needs `--allow-incomplete "<reason>"`. Prefer a trial replay against the
  fetched base to historical patch ids alone. Research validates the proof method, including a
  reverted-change control (the change landed upstream and was later reverted, so it is no longer
  present and must be a gap). This is in addition to 09 D-11, which already counts scoped
  commits whose change is on the base as `already applied`.
- **D-06:** (Jev.) The `--allow-incomplete` reason appears in the human report and `--json` beside
  each left-out commit. The cut record stores the reason and marks each left-out commit as
  `left out`, so the record still accounts for every source commit. An empty or whitespace-only
  reason is a usage error (exit 2). Assumption for research to confirm: the Rust cut has not
  shipped to users, so record format `wsx-cut 1` can gain these lines without a version bump.
  If it has shipped, the version line goes to 2 (09 D-01: the payload is reversible through the
  version line).
- **D-07:** (Owner.) Check 2 (the PR branch changes a path that no replayed commit touched,
  compared from the fetched base tip to the new PR tip against the union of the replayed
  commits' non-personal paths) is never overridable. It refuses with exit 1, naming each
  unexplained path, and neither `--allow-incomplete` nor `--force` gets past it.

### Personal-path audit (PRCUT-04)
- **D-08:** (Jev.) A personal path found by the post-replay audit is a refusal (exit 1, its own
  refusal kind) that names each commit and path with `shell_path` quoting. No flag overrides it.
  The temp worktree is removed, and the target ref and record are untouched. The audit runs before
  the publish transaction.

### Divergence check first (PRCUT-09)
- **D-09:** (Jev.) The divergence check is the first gate after model resolution, before the
  fetch. It reuses `check::run` unchanged against the same local integration ref `wsx check`
  reads, so a passing `wsx check` means this gate passes. No network runs before it.
- **D-10:** (Jev.) The cut refuses exactly when `wsx check` would fail: undeclared paths, stale or
  redundant declarations, and hook problems (05 D-05's three groups). There is no override. The
  refusal lists the problems, or their count and kinds, and points to `wsx check`.

### Amendments after research (2026-12-13)
Decided in the plan-phase session, after `10-RESEARCH.md` found that D-09/D-10 and D-07 cannot hold
as written (§Decisions research challenges, §Challenge 1 investigation, §Strict fork-point rule
validation). Where an amendment differs from a decision above, the amendment governs.

- **D-11:** (Amends D-09 and D-10. Jev chose the manifest contract; the owner then approved
  "explicit versioned shared declarations from trusted workspace history and no automatic seeding
  in init or migrate".) `.wsx.conf` gains a `shared <path>` entry kind, with the same quoting and
  prefix rules as `only`/`modified`. It may not overlap an `only` entry, and a personal path always
  stays personal. `wsx init` and `wsx migrate` write no `shared` entries. A manifest without
  `shared` entries fails closed, and the refusal names the fix. The PRCUT-09 gate is no longer
  "refuse when `wsx check` fails". Phase 9's flows (scoped commits made on the workspace branch,
  09 D-05; the post-land cut, D-30/D-31; re-cuts) keep working once their roots are declared.
  — **Reversibility:** one-way — `shared` is a manifest keyword. Once it is in users' `.wsx.conf`
  files, older builds reject the manifest and removing the keyword needs `wsx migrate`. Nothing has
  been released, so no user is affected today.
- **D-12:** (Amends D-09. Gate A.) Before the fetch, every path the workspace adds over the local
  integration ref must be personal, `only`, or covered by a `shared` entry at the workspace tip.
  Otherwise the cut refuses before any replay and names each path (ROADMAP SC4).
- **D-13:** (Gate B. The strict rule is the owner's, "no-predeclare-strict"; the variant is the
  owner's, V1 + direct-only.) After replay and before publish, every path new on the PR tip versus
  the fetched base that is not personal needs an authorizing `shared` entry. Otherwise the cut
  refuses with no ref written and no override. An entry authorizes a path when all of these hold:
  it is in the workspace tip's manifest; it covers the path; and a commit on the workspace tip's
  first-parent line introduced it (the entry is in that commit's manifest and in none of its
  parents'). That commit must be outside the cut range. The cut range is the source's commits not
  reachable from the fork point or the base, plus every commit the cut selected, dropped and
  already-applied ones included. The fork point is the first commit on the workspace first-parent
  line that the source contains and that precedes every replayed commit; with none, nothing is
  authorized. Direct-only: an entry that reaches the workspace only through a merged (landed)
  feature never authorizes, even after landing. It must be committed directly on the workspace
  line. A declaration made directly on the workspace after a feature forked counts (V1). A commit
  scope alone never authorizes publication. Research prototyped V1 with landed entries counting;
  direct-only was not prototyped, so the plan must test it with a control (a landed-feature entry
  refuses, the same entry committed directly passes).
- **D-14:** (Amends DIV-01. Jev.) `wsx check` also accepts workspace additions covered by a `shared`
  entry, so Gate A and `wsx check` classify additions by one rule. The planner settles stale
  `shared` detection (DIV-02) within the requirements.
- **D-15:** (Amends D-07. Jev chose B, and the owner confirmed: "count a path as explained only
  with verified upstream rename provenance linking it to a path touched by a replayed commit, and
  refuse every unexplained path".) For fidelity check 2, a PR path P counts as explained when a
  replayed source commit touched Q and `diff-tree -M` (with `-z`) from that commit's parent to the
  fetched base reports Q→P. Every other unexplained path refuses, with no override. This keeps
  09 D-26 working. The control is a path renamed from a file no replayed commit touched, which
  still refuses.
- **D-16:** (Research, corrects this document's wording.) The JSON change is a new
  `docs/json/cut.v2.schema.json`, with `schema_version` bumped to 2 and a new pin, because a
  committed schema never changes (`docs/json/README.md`). `rm` v1→v2 is the precedent.
- **D-17:** (Research, needed for D-01.) The refusal for upstream configuration on the PR branch
  name applies only when the cut creates the branch. A re-cut or forced cut moves an existing ref
  and leaves its `branch.<pr>.*` config alone, because `git push -u` writes that config in the
  normal cut, push, review, re-cut flow. `docs/cut.md` gains the create-only qualifier.
- **D-18:** (Requirements text.) PRCUT-09, ROADMAP Phase 10 SC4, DIV-01 and CONF-01 (or a new CONF
  requirement for `shared`) are amended in `.planning/REQUIREMENTS.md` and `.planning/ROADMAP.md`
  to say what D-11..D-15 decide. The planner schedules this as a docs task.

### Answered at the plan checkpoints (2026-12-13)
Both checkpoints of plan 10-01 were gate="blocking-human". DevFlow showed each checkpoint body
(its context and every option, verbatim from the plan) and the owner answered each one in person.
Jev answered neither.

- **10-01 Task 1 (D-11, the `shared <path>` keyword, one-way):** the owner chose `manifest-shared`,
  with nothing overruled. D-14 (`wsx check` accepts `shared`-covered additions) and D-15 (rename
  provenance for fidelity check 2) are kept. The planner's DIV-02 settlement is kept. The owner
  accepted the 04 D-12 change: only an overlap between `only` and another kind is an error naming
  both lines, and `shared` may overlap `modified`. 04 D-12 is not kept as written.
- **10-01 Task 2 (D-03, the backup ref namespace and stamp, one-way):** the owner chose
  `iso-basic-at` (`refs/wsx/backup/<pr-branch>@<YYYYMMDDTHHMMSSZ>[-N]`), with nothing overruled.
  D-02, D-04, D-06 and D-08 are kept, and so are the four planner settlements shown at this
  checkpoint (listed below).
- **Planner settlements:** the owner overruled none of the five. Each one was shown in the body
  of the checkpoint named here:
  - DIV-02 for `shared` (shown at Task 1): a `shared` entry is a standing authorization and is
    never stale. One that a built-in covers is `redundant_builtin`. There is no new problem kind,
    so `wsx check` keeps schema check.v1. A file entry whose path the integration branch now
    carries authorizes nothing at either gate. Not overruled.
  - Malformed existing cut record (shown at Task 2): refuses as pr_branch_exists naming the line,
    and `--force` overrides it. An unknown record version still refuses even with `--force`. Not
    overruled.
  - `--allow-incomplete` on a cut with no gap (shown at Task 2): accepted, and nothing is recorded
    or printed. Not overruled.
  - Re-cut with a different `--scope` (shown at Task 2): allowed, and the new record carries the
    new scope. Not overruled.
  - `landed` record keyword (shown at Task 2): a left-out commit proven landed gets the keyword
    `landed`, distinct from `applied`. Not overruled.
- **Result:** both answers match the recorded options, so no plan needs replanning. Plans 10-02 to
  10-12 build D-11..D-15, D-02..D-04, D-06 and D-08 as recorded above.

### Claude's Discretion
- How the audit reads: every PR commit's diff against its parent, with `-z`, `--no-renames` and
  `--no-ext-diff`, as raw bytes, matched against the personal list from the model resolved at the
  cut's start (06 D-07's options that defeat path rewriting). A personal path that the fetched base
  already carries is not a PR change, so it is outside the audit.
- Gate order inside the cut, within the requirements: model, divergence (D-09), detached and dirty
  source, PR branch preflight (D-02, D-04), fetch, replay, audit (D-08), fidelity (D-05..D-07),
  publish. The planner may reorder the preflight relative to the fetch where a measured reason
  requires it, as long as divergence stays first and the audit and fidelity checks precede the
  publish.
- Refusal kind names, JSON field names and the `cut.v1` schema changes follow 09 D-22: the planner
  names them, and `docs/cut.md` and the doc test keep every refusal kind listed.
- Fidelity check 1 also runs on unscoped cuts, where it holds by construction.
- The `--force` discard list is printed before the publish and repeated in the report.

### Reviewed Todos (not folded)
- "Re-check Dependabot after first merge to main" and "Re-verify Phases 1-3 and 03.1 before
  milestone audit" matched on generic keywords only. Jev chose to fold neither. Both stay pending,
  as Phase 9 found on 2026-12-10.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Requirements and roadmap
- `.planning/ROADMAP.md` §Phase 10: goal and success criteria 1–4
- `.planning/REQUIREMENTS.md`: PRCUT-04, PRCUT-05, PRCUT-08, PRCUT-09 (this phase); PRCUT-01..03,
  PRCUT-06, PRCUT-07 (the cut these gates attach to); DIV-01, DIV-02 (the divergence check);
  CONF-02 (personal paths); GUARD-04 (reads cut records later)

### Prior decisions this phase builds on
- `.planning/phases/09-pr-cut-replay/09-CONTEXT.md`: D-01 (cut record), D-02/D-24 (publish
  transactions), D-05 (ranges), D-07 (replaced here), D-10/D-11 (replay, dropped, already
  applied), D-16 (fetch), D-20 (CAS race), D-22 (command contract), D-29 (scenario enabling)
- `.planning/phases/05-divergence-check-and-command-contract/05-CONTEXT.md`: D-05 problem groups,
  command contract
- `.planning/phases/06-pre-push-guard/06-CONTEXT.md`: D-07 (`-z` reads and path-rewriting options)
- `.planning/phases/07-workspace-sync/07-CONTEXT.md`: D-01 (`refs/wsx/`), D-15 (refusal shape)
- `.planning/phases/08-worktree-lifecycle/08-CONTEXT.md`: D-18/D-20/D-27 (refusals, model first,
  `shell_path`)
- `CONTRIBUTING.md`: workflow, design constraints, AI change acceptance bar
- `docs/cut.md`, `docs/exit-codes.md`, `docs/json/README.md`, `docs/json/cut.v1.schema.json`: the
  contract to extend

### Oracle and harness
- `tests/oracle/cut-pr-branch.sh`: oracle audit and fidelity (L240–280), `git branch -f`
- `tests/harness/cut.rs`: `existing_pr_branch_with_extra_commits` (L1130, PRCUT-08),
  `scoped_and_unscoped_commits` (L1299, PRCUT-05, Rust side disabled until this phase, L2116),
  `recut_after_squash_merge` (L1511), `quoted_personal_names`

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src/cut/record.rs`: `Record`, `ParseError`, `parse`, already written and marked
  `expect(dead_code, reason = "read by wsx cut --force in phase 10")`, for D-01/D-02
- `src/cut/mod.rs` `run` (L225): the gate sequence; `preflight_branch` (L658) and the
  `Refusal::PrBranchExists` paths (L500, L508) are where D-01..D-04 replace 09 D-07;
  `remove_stale_records` (L536)
- `src/cut/report.rs`: `Refusal` kinds, human and JSON reports
- `src/check/mod.rs` `run` (L123): the divergence check to call first (D-09, D-10)
- `src/git/transaction.rs`: the publish transaction, which gains the backup ref (D-03)
- `src/git/worktrees.rs` `worktree_list`: checked-out detection for D-04

### Established Patterns
- Refusals exit 1 with `refusal: {kind, message}`; errors use IF-01 codes (`src/exit.rs`)
- Ancestry, merges and diffs go through the git binary with `-z`; environment only on the child
- One test per scenario with a negative control; nextest filters with `--no-tests=fail`

### Integration Points
- `tests/harness/cut.rs`: enable `scoped_and_unscoped_commits`; the `existing_pr_branch_*`
  expectations move from "always refuses" to D-01..D-04
- `docs/cut.md` and the refusal-kind doc test

</code_context>

<specifics>
## Specific Ideas

- The owner asked for a reverted-change control for D-05's proof method: a change that landed
  upstream and was then reverted must count as a gap.

</specifics>

<deferred>
## Deferred Ideas

- GUARD-04 pre-commit guard reading cut records: its own phase
- Both matched todos stay pending (see Reviewed Todos)

</deferred>

---

*Phase: 10-pr-cut-refusal-gates*
*Context gathered: 2026-12-13*
