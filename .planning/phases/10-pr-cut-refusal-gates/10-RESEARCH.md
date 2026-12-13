# Phase 10: PR cut refusal gates - Research

**Researched:** 2026-12-13
**Domain:** git plumbing (ref transactions, merge-tree, diff-tree -z), Rust CLI gate design, harness scenarios
**Confidence:** HIGH for the measured git behaviour and code structure; MEDIUM for the scenario impact list (one throwaway prototype run); the three decision challenges below were settled on 2026-12-13 (Challenges 1 and 2 by 10-CONTEXT.md D-11..D-15, Challenge 3 by D-16).

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Re-cut and `--force` (PRCUT-08)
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

#### Fidelity and `--allow-incomplete` (PRCUT-05)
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

#### Personal-path audit (PRCUT-04)
- **D-08:** (Jev.) A personal path found by the post-replay audit is a refusal (exit 1, its own
  refusal kind) that names each commit and path with `shell_path` quoting. No flag overrides it.
  The temp worktree is removed, and the target ref and record are untouched. The audit runs before
  the publish transaction.

#### Divergence check first (PRCUT-09)
- **D-09:** (Jev.) The divergence check is the first gate after model resolution, before the
  fetch. It reuses `check::run` unchanged against the same local integration ref `wsx check`
  reads, so a passing `wsx check` means this gate passes. No network runs before it.
- **D-10:** (Jev.) The cut refuses exactly when `wsx check` would fail: undeclared paths, stale or
  redundant declarations, and hook problems (05 D-05's three groups). There is no override. The
  refusal lists the problems, or their count and kinds, and points to `wsx check`.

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

### Deferred Ideas (OUT OF SCOPE)
- GUARD-04 pre-commit guard reading cut records: its own phase
- Both matched todos stay pending (see Reviewed Todos): "Re-check Dependabot after first merge
  to main" and "Re-verify Phases 1-3 and 03.1 before milestone audit"
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| PRCUT-04 | After replay, an audit over every commit in the PR range must find zero personal paths, or the cut fails. The audit uses `-z`/raw-byte names, so quoted non-ASCII names can't slip through | Reuse the pre-push guard's read (`Repo::range_commits` + `Repo::commit_paths`, `PATHS_ARGS`) over `base..tip`; a measured black-box injection (reference-transaction hook) for the scenario (Pattern 3, Code Examples) |
| PRCUT-05 | Fidelity: every non-personal source commit since the fork from the workspace branch is replayed or `--allow-incomplete "<reason>"`; the PR branch changes no path no replayed commit touched | Left-out set = unscoped range minus selected; proof by `git merge-tree --write-tree --merge-base=<parent>` against the fetched base, measured on landed, reverted, partial and superseded controls (Pattern 4). Check 2 via `differing_tree_paths(base, tip)` (Pattern 5), with a decision challenge on upstream renames |
| PRCUT-08 | Existing PR branch refuses unless it is the recorded result with no commits since; `--force` prints discarded commits and keeps them under `refs/wsx/backup/` | Backup format `refs/wsx/backup/<pr>@<YYYYMMDDTHHMMSSZ>[-N]` measured valid, nested-safe, one-transaction with update+record on files and reftable backends (Pattern 6); checked-out detection must also cover rebasing, bisecting and prunable holders (Pattern 7) |
| PRCUT-09 | `wsx cut` runs the divergence check first and refuses if it fails | `check::run` is callable unchanged; prototype gate breaks 29 existing tests, including 09 D-05/D-30/D-31 workflows (decision challenge 1) |
</phase_requirements>

## Summary

The four gates attach to `src/cut/mod.rs::run` without reshaping the replay, and almost every
read they need already exists: the pre-push guard's `-z` path read for the audit, `merge_tree`
and `differing_tree_paths` for the fidelity proof and check 2, `record::parse` for the re-cut,
`sync::is_rebasing` for checked-out detection, and `check::run` for the divergence gate. The
only new git plumbing is an `update <ref> <new> <old>` line in the ref transaction (a new
`RefUpdate` variant) and a `merge-tree --merge-base` trial. No new crate is needed.

Measurement turned up three places where a locked decision cannot hold as written (see
"Decisions research challenges"). (1) D-09/D-10: `wsx check` fails whenever the workspace
branch carries code not yet on the integration branch, which is exactly the state after
`wsx land` and the state 09 D-05 relies on for scoped commits made on the workspace branch.
A throwaway prototype of the gate made 29 currently-green tests fail, including the
owner-amended 09 D-30/D-31 contract tests. (2) D-07: check 2 refuses, with no override, the
legitimate upstream rename that 09 D-26 says "keeps working" and that the contract test
`cut_follows_an_upstream_rename_of_a_shared_file` pins. (3) The `cut.v1` schema cannot be
edited: `docs/json/README.md` and the pin test require a new `cut.v2`.

D-05's proof method holds. A `git merge-tree --write-tree --merge-base=<commit^> <base> <commit>`
trial, compared to the base tree on non-personal paths, accounted for a landed change and
called a reverted, partial and superseded change a gap. `git cherry` (patch ids) wrongly
called the reverted change landed, so patch ids alone fail the owner's control. D-03's
backup format is valid under `git check-ref-format`, coexists with nested PR names, and
commits atomically with the PR update and record on both ref backends. D-06 holds without a
version bump: the Rust cut is merged to `main` but never released, and no shipped binary reads
records.

**Status after the follow-up (2026-12-13).** Challenge 2 has an answer: option B, given by
Jev through a DevFlow auto-answer and recorded as Jev's, not the owner's. Pattern 5 now describes
it. Challenge 1 was investigated on the operator's instruction, and the result is under
"Challenge 1 investigation". That section recommends one contract (trusted `shared <path>`
manifest entries plus a new-path classification gate in place of `check::run`). **Resolved
(2026-12-13):** the contract was decided and is recorded as 10-CONTEXT.md D-11..D-14 (Jev chose
it, the owner approved it; the strict rule and its V1 + direct-only variant are the owner's), so
PRCUT-09 is planned against those decisions.

**Decisions recorded (2026-12-13, relayed by the coordinator).** Four decisions are recorded:
- Contract: manifest `shared <path>` entries. Jev chose it, and the operator approved
  "explicit versioned shared declarations from trusted workspace history and no automatic
  seeding in init or migrate".
- DIV-01: `wsx check` accepts `shared`-covered additions (Jev).
- Self-authorization: strict, no predeclare; the operator excludes declarations "introduced
  anywhere in the cut range".
- Challenge 2: the operator confirmed the rename provenance rule.

The operator asked for the fork-point rule to be validated before implementation details lock.
The result is in "Strict fork-point rule validation".

**Primary recommendation:** Settle the three challenges with the owner first: a blocking
checkpoint before any PRCUT-09 or check-2 code (settled: D-11..D-16; plan 10-01 still confirms
the one-way doors before code). Then build the gates in this order: transaction
`Update` variant and backup naming; re-cut/force preflight; audit; fidelity check 1 (before
replay) and check 2 (after replay); divergence gate last, together with the fixture changes it
forces.

## Decisions research challenges

### Challenge 1: D-09/D-10 block the 09 D-05 scoped-on-workspace flow and every cut after `wsx land`

**Evidence.**
- `check::run` diffs the integration tip against the workspace tip and reports every shared
  path the workspace adds or changes without a declaration as a problem
  (`src/check/mod.rs:116-157`, read via sed; behaviour also measured with the binary below).
  The problem kinds, verbatim, `[VERIFIED: src/check/mod.rs:89-98]`
  (`src/check/mod.rs:91-97`): `"undeclared_added"`, `"undeclared_modified"`,
  `"undeclared_deleted"`, `"stale_only"`, `"stale_modified"`, `"redundant_builtin"`,
  `"hook_not_executable"`. `wsx check` exits non-zero whenever `problems` is non-empty (`run_check` in
  `src/cli/mod.rs`, read via sed).
- Code that is on the workspace branch and not upstream (a scoped commit made on the
  workspace branch, or a branch merged in by `wsx land`, WTREE-06) is therefore an
  `undeclared_added`/`undeclared_modified` problem. The same holds for a workspace that has not
  merged an advanced integration ref (`undeclared_deleted`). Measured with the built binary:
  `wsx check` on an unsynced workspace prints `2 problems ...` and exits 1.
- Throwaway prototype, `check::run` called first in `cut::run`, refusing when `problems` is
  non-empty, run in a scratch export of HEAD (not this tree). Command:
  `cargo nextest run --no-fail-fast -E 'test(/cut/) | test(/signing/)'`. Result:
  `188 tests run: 159 passed, 29 failed`. Failing control: with the prototype removed, the same
  29 tests ran `29 passed`. The failures include tests that pin owner-amended phase 9 behaviour:
  - `contract::cut_with_scope_takes_commits_made_on_the_workspace_branch` (09 D-05: "scoped
    commits made on the workspace branch count"); its fixture commits `feat(7): early`
    adding `src/early` on `workspace/dev`.
  - `contract::scoped_cut_skips_sync_and_land_merges_in_the_workspace_history` (09 D-31).
  - `contract::unscoped_cut_after_land_suggests_scope` (09 D-30, after `wsx land`).
  - 10 harness `cut::*::rust` scenarios and 16 more contract tests whose fixtures advance and
    fetch `origin/develop` without syncing the workspace (full list under Validation
    Architecture).
- Workflow consequence: in the loop new, cut, land, rm, after feature A is landed and before
  its PR merges upstream, every cut of any other branch refuses. A re-cut of A after review
  (D-01) also refuses.

**Why it matters.** D-09/D-10 are Jev's answers, not the owner's. Reversing 09 D-05/D-30/D-31,
which the owner confirmed or amended, needs the owner (MEMORY: locked decisions need the operator).
PRCUT-09's stated purpose is "so an undeclared new path can't be replayed into a PR". In the
scoped-on-workspace flow, a legitimate new code path and an undeclared personal path look the
same to the check, so the gate either blocks that flow or cannot protect it.

**Options for the owner** (research does not pick):
- A. Keep D-09/D-10 literally. Scoped work must live on feature branches and be cut before
  `wsx land`. 09 D-05's "wherever they were committed", D-30 and D-31 are reversed, and their tests
  change to expect the divergence refusal. Fixtures that advance integration must sync the workspace.
- B. Keep `check::run` unchanged as the call, but refuse only on problems in groups 1-2 whose
  paths are not changed by the commits this cut replays (the replay range's own changes
  explain them). This breaks D-09's "passing `wsx check` iff gate passes" equivalence in one
  direction only: `wsx check` may fail while the cut passes. A personal file that a selected
  commit adds without a declaration is still replayed (the PRCUT-04 audit cannot see it,
  because it is not on the personal list). That is the one leak class PRCUT-09 was meant to close.
- C. Run the gate on the source's fork point (`merge-base(source, workspace)`) instead of the
  workspace tip. This keeps the post-land window open for other branches but still blocks
  scoped-on-workspace commits.

**Answer (2026-12-13): none of A, B or C.** The contract from "Challenge 1 investigation" was
adopted instead: manifest `shared <path>` entries, Gate A before the fetch and Gate B after the
replay (10-CONTEXT.md D-11..D-14). Jev chose the contract and the owner approved it; the strict
rule and its variant (V1 + direct-only) are the owner's (D-13); D-14 is Jev's. 09 D-05, D-30 and
D-31 keep working once their roots are declared.

### Challenge 2: D-07 check 2 refuses the legitimate upstream rename that 09 D-26 keeps working

**Evidence.**
- Measured with the built phase 9 binary: the source edits `shared.txt`, upstream renames it to
  `renamed.txt`, and `wsx cut` exits 0. The source commit's paths are `shared.txt`. The `base..PR` diff
  (`diff-tree -r -z --no-renames`) is `renamed.txt`, which no replayed source commit touched, so
  check 2 as written refuses with no override.
- `contract::cut_follows_an_upstream_rename_of_a_shared_file` asserts exit 0 and
  `feature/topic-pr:src/renamed.txt` = `source edit` (read this session), and
  `git::replay::tests::replay_can_retry_a_shared_rename_without_rename_detection` pins the
  same pick behaviour. 09 D-26 (owner amendment): "A legitimate upstream rename with no personal
  candidate keeps working".
- Using the PR commits' own paths instead makes check 2 vacuous: `PR = base + PR commits`, so
  every changed path is touched by some PR commit. The oracle's check (L264-275) uses the source
  hashes, so the oracle refuses this case too.

**Options for the owner:** A. accept that check 2 refuses an upstream-renamed path. This amends
09 D-26, the contract test flips to a refusal, and `docs/cut.md` tells the user to rebase the
source onto the new base. B. Count a path P as explained when a replayed source commit touched Q
and git's own rename detection on the base side (`diff-tree -M` from the commit's parent to the
base) reports Q→P. This keeps D-07 non-overridable and D-26 working, at the cost of trusting
git's similarity heuristic for explanations. Research recommends B only if the owner wants
D-26 kept; A is simpler and matches the oracle.

**Answer (2026-12-13): option B.** Given by Jev through a DevFlow auto-answer and recorded as
Jev's, not the owner's. Verbatim: "A PR path P is explained when a replayed source commit
touched Q and `diff-tree -M` from that commit's parent to the base reports Q→P. D-07 stays
non-overridable and 09 D-26 keeps working." Pattern 5 has the concrete read and the control.
Because the answer came from Jev, the plan's owner checkpoint should still show it so the owner
can overrule it. Owner-confirmed decisions (MEMORY) are not involved: B keeps 09 D-26 as the
owner amended it.

**Operator confirmation (2026-12-13), verbatim:** "count a path as explained only with verified
upstream rename provenance linking it to a path touched by a replayed commit, and refuse every
unexplained path." The fork-point validation re-measured this rule with the strict gate in
place. The rename case passes, the injected unexplained path refuses, and the rename tests stay
green.

### Challenge 3 (wording, discretion area): "the `cut.v1` schema changes" must be a `cut.v2`

`docs/json/README.md:72-77`, verbatim: "A schema file, once committed, never changes. Any
change to a command's object (a field added, removed, renamed or retyped, an enum value added)
is a new schema version: 1. bump the command's `schema_version` in `src/cli/commands.rs`;
2. add `<command>.v<N+1>.schema.json` beside the old file; 3. pin the new file's blob in
`SCHEMA_PINS` in `tests/harness/contract.rs`." `[VERIFIED: docs/json/README.md:70-79]`. The pin
`("cut", 1, "b0c38fbcb54a27c3861d88df4404ecfcafca7f80")` is in force
`[VERIFIED: tests/harness/contract.rs:5513-5523]`, and `cut` has `schema_version: 1`
`[VERIFIED: src/cli/commands.rs:127-135]`. `rm` v1 to v2 is the precedent. Phase 10 adds refusal
kinds (enum values) and fields, so it ships `docs/json/cut.v2.schema.json`, bumps
`schema_version` to 2, adds `("cut", 2, <blob>)`, and repoints `CUT_SCHEMA` in
`src/cut/report.rs:405` to the v2 file. Not an owner decision; flagged because the CONTEXT
wording says "v1".

### Not a challenge, but it must change: upstream-config refusal on a re-cut

`run` refuses `PrBranchHasUpstreamConfig` unconditionally after the preflight
(`src/cut/mod.rs:273-275`, and again after prepare at 479-482). Measured: `git push -u origin
feature/x-pr` writes `branch.feature/x-pr.remote origin` and `branch.feature/x-pr.merge
refs/heads/feature/x-pr`. So the normal flow (cut, push -u, review, re-cut) would refuse with
`pr_branch_blocked` once D-01 lets an existing branch through. The upstream-config refusal must
apply only when the cut creates the branch. A re-cut or forced cut moves an existing ref and must
leave its config alone. `docs/cut.md` says "If the name already has upstream configuration, cut
refuses", which needs a create-only qualifier.

## Challenge 1 investigation

> **Status (2026-12-13): resolved.** Contract (a) is approved: manifest `shared` entries, with no
> seeding in init or migrate (D-11). The strict self-authorization rule is chosen, and the owner
> locked its fork-point definition with variant V1 and direct-only (D-13) after reading the
> validation below ("Strict fork-point rule validation"). 10-CONTEXT.md records these as the
> amendments D-11..D-15, which govern over D-07, D-09 and D-10. The text below "Status" is the
> original investigation and is kept as written.

### The problem in one line

A new path that the workspace branch or the PR carries has three possible meanings: a personal
file someone forgot to declare, which must never publish; a new shared file, such as feature
code, which must publish; or an injected file, such as one from a driver or hook, which must
refuse. `check::run` sees only "undeclared added". So it either blocks legitimate feature code
(the 29 failures) or lets everything through. The operator's constraints are these. Declared
personal paths stay stripped and audited. The existing shared-path replay rules stay as they
are. An ambiguous new path fails closed. A commit's scope alone cannot authorize publication.

### Shared core of every candidate: a new-path classification gate

Every candidate classifies new paths the same way and differs only in **where the authorization
is read**. A path is "new" when it is absent from the comparison base. It is classified as:
**personal** (`Model::is_personal`, which is the CONF-02 builtins and `only` entries,
unchanged); **authorized shared** (covered by a trusted declaration); or **unclassified**
(neither). Unclassified refuses. Two gates apply this:

- **Gate A (the PRCUT-09 gate, before any replay):** paths added between the *local* integration
  tip and the workspace tip, from the same tree read `check::run` uses, filtered as above. It runs
  before the leftover sweep and before the fetch, so a refusal writes nothing and reports
  `fetched: false` (SC4: "refuse before any replay").
- **Gate B (binding, after replay, before the record and the publish):** paths present on the
  replayed PR tip and absent on the *fetched* base (`differing_tree_paths(base, tip)` plus a
  lookup on the base), non-personal, and not authorized. This is the gate that stops an
  unclassified file from reaching a published ref, whatever happened during the replay.

The gate does not cover these, which keep their current rules: modifying or deleting an existing
shared path (W9 below); `modified` listing (PRCUT-02); personal stripping and the personal-rename
refusal; the PRCUT-04 audit; the D-05/D-07 fidelity checks. `check::run` itself stays unchanged
for `wsx check`.

### Candidate (a): trusted `shared <path>` entries in `.wsx.conf`

- **Grammar:** `shared <path>`, using the same quoting and `covers` rule as CONF-01. A directory
  entry is a standing root, such as `shared src`. A file entry, such as `shared NEWS.md`, covers a
  one-off new root file. An overlap with `only` is refused at parse time, following the existing
  rule "Entries of the same kind never overlap"
  `[VERIFIED: src/model/manifest.rs:197-205]`, where `overlap` finds an entry with
  `entry.kind != *kind && (covers(&entry.path, path) || covers(path, &entry.path))`. The
  prototype narrows this to "one side is `Only`", so `shared` and `modified` may overlap. Personal
  always wins: a path that is personal is never classified as shared.
- **Where authorization is read:** from the resolved model, which comes from
  `<workspace tip>:.wsx.conf` (CONF-07; `repo.read_tips(git, &workspace.id, MANIFEST_NAME,
  &integration.tip)` at `src/model/mod.rs:723`). That is the same object every other gate reads.
  **Self-authorization bar:** a `shared` entry introduced by any commit this cut selects (`Pick`,
  `Drop` or `Applied`) does not count. The bar is computed by parsing the manifest at each
  selected commit that changes `.wsx.conf` and at that commit's first parent.
- **Why a source commit cannot forge it:** the PR never carries `.wsx.conf`, because it is a
  builtin personal path that is stripped and audited. A replayed commit that adds its own `shared`
  line is excluded by the bar (W7). So a declaration must exist on the workspace branch through a
  commit outside the cut's selection. **Residual:** an actor who can commit to the workspace branch
  can make a separate declaration commit (W7's control passes). The bar stops a commit from
  carrying its own permission. It does not stop a determined actor with commit access, and no
  candidate below does either (see the table).
- **Burden:** one line per new top-level root, nothing per file under a declared root. On this
  repo, `origin/main` has 24 top-level names, and its whole history added paths under 24 distinct
  top-level names (`git ls-tree`/`git log --diff-filter=A`, measured). So new roots are rare.
- **Existing repos:** a manifest without `shared` lines fails closed. Every cut that carries a
  new path refuses with `unclassified_path`, naming each path, until the user declares the roots.
  The refusal message should name the fix (`shared <root>`). Phase 12 `wsx init`/`wsx migrate`
  could seed roots from the integration tree's top-level directories. That is an operator call,
  because it pre-authorizes every existing root.
- **One-way grammar change:** an older build rejects a manifest containing `shared`. `keyword()`
  knows only `(&b"only"[..], EntryKind::Only)` and `(b"modified", EntryKind::Modified)` and returns
  `Err(Problem::UnknownKind)` otherwise `[VERIFIED: src/model/manifest.rs:228-243]`. The Rust build
  has no release (main is version 0.0.0 with no tags, from the original research), so no user has a
  build that this breaks. CONF-07's fail-closed then applies on an old binary, which is safe.
- **Requirement changes:** amend CONF-01 (a third kind) or add a new CONF requirement (the owner
  picks the ID). Amend PRCUT-09, whose current text is "runs the divergence check first and
  refuses if it fails", to "runs the new-path classification first and refuses an unclassified
  new path". Amend SC4's wording to match. DIV-01 is optional: the prototype also let `wsx check`
  accept `shared`-covered adds. Leaving DIV-01 alone keeps `wsx check` strict and decouples it from
  the cut. Either way D-09's equivalence ("passing `wsx check` iff the gate passes") is given up.
  DIV-02 staleness for `shared`: the proposal is that a file entry is stale once integration
  carries that path as a blob, and directory entries are standing.

### Candidate (a2): local git config `wsx.sharedPath`

- Multi-valued local config, read with `git config --get-all -z wsx.sharedPath` the way the
  `wsx.*` keys are read (`src/model/mod.rs:22-40` defines `wsx.sourceBranch`, `wsx.baseRemote`,
  `wsx.pushRemote`, `wsx.baseRef`, `wsx.worktreeDir`). Gates A and B are the same as (a).
- **Forgery:** no commit can reach it, so no self-authorization bar is needed. A shell actor can
  run `git config`.
- **Costs:** not versioned and not reviewable in history. It is per clone, so a second checkout
  or a CI host lacks it and fails closed. Nobody else sees why a path was allowed. No grammar
  change and no fixture-hash churn. **Not prototyped.** It differs from (a) only in the
  authorization source.

### Candidate (b): recorded approval

- An explicit flag, for example `wsx cut --approve-new <path>`, writes `approved <path>` lines
  into the cut record (`refs/wsx/cut/...`) or into `refs/wsx/approved/<pr>`. Gate B then accepts
  a new path only if it is approved for this PR.
- **Forgery:** no commit can write a `refs/wsx/` ref, but a shell actor can pass the flag.
- **Costs:** one approval per path, per PR. Every re-cut must carry the approvals forward, or the
  user has to approve again. It is invisible outside the clone. It invites rubber-stamping (an
  agent adds the flag in order to pass). It needs new CLI, record and `cut.v2` schema surface. The
  CLI refuses a repeated value flag (`"{flag} is given more than once"`, `src/cli/mod.rs:165,175`),
  so several paths need a list syntax or a parser change. Gate A cannot use it, because approval is
  per PR and Gate A runs before the cut knows what it publishes. So SC4's "refuse before any
  replay" would need its own rule. **Not prototyped.**

### Tradeoff table

| Property | (a) manifest `shared` | (a2) local config | (b) recorded approval |
|---|---|---|---|
| Authorization read from | `<workspace tip>:.wsx.conf` (CONF-07 object) | local `.git/config` | `refs/wsx/` record per PR |
| Source commit can forge it | No (stripped from PR; self-authorization bar, W7) | No | No |
| Shell or agent actor can forge it | Yes (separate commit) | Yes (`git config`) | Yes (flag) |
| Visible and reviewable | Yes, `git log .wsx.conf` on the workspace branch | No | Only in the ref, per clone |
| Burden per new file | None under a declared root; one line per new root | Same, per clone | One approval per path per PR, repeated per re-cut |
| Existing repos | Fail closed until roots are declared; init/migrate can seed them | Fail closed per clone | Fail closed per PR |
| Works for SC4 (before replay) | Yes (Gate A) | Yes (Gate A) | No, needs a separate rule |
| Grammar, schema, CLI churn | Manifest kind (one-way), check arms, fixture hashes | One config key | Flag, record lines, schema fields |
| Interaction with the audit and stripping | None; personal wins | None | None |
| Requirement changes | CONF-01 or a new CONF requirement, PRCUT-09/SC4, optionally DIV-01/02 | PRCUT-09/SC4, new CONF key | PRCUT-09/SC4, PRCUT record (D-06) |
| Prototype evidence | W1-W9 plus the harness (below) | none | none |

### Recommended contract (RESOLVED: adopted as 10-CONTEXT.md D-11..D-14)

> **Status (2026-12-13): decided.** Contract (a) is adopted. The decision points listed at the end
> of this section are answered: (i) contract (a), D-11 (Jev chose it; the owner approved
> "explicit versioned shared declarations from trusted workspace history and no automatic seeding
> in init or migrate"); (ii) DIV-01 is amended so `wsx check` accepts `shared`-covered additions,
> D-14 (Jev), with DIV-02 for `shared` settled by the planner in 10-01-PLAN.md (entries are
> standing; only `redundant_builtin` applies); (iii) no seeding in init or migrate, D-11 (the
> owner); (iv) the bar is the owner's strict fork-point rule with V1 + direct-only, D-13, not a
> `.wsx.conf`-only-commit bar. Gate A is D-12. The text below is the original recommendation, kept
> as written.

**(a) Trusted `shared <path>` manifest entries plus the two-gate new-path classification.** It
replaces `check::run` as PRCUT-09's gate.

1. `.wsx.conf` gains `shared <path>`, using CONF-01 quoting and `covers`. An overlap with `only`
   is refused. Personal always wins.
2. Authorization is read only from the resolved model (`<workspace tip>:.wsx.conf`). Entries that
   this cut's own selected commits introduce never count.
3. Gate A, before the sweep and the fetch: every path added from the local integration tip to the
   workspace tip must be personal or authorized shared. Otherwise refuse `unclassified_path`,
   naming each path, with nothing written and `fetched: false`.
4. Gate B, after the replay and before the record and the publish: every path new on the PR tip
   against the fetched base must be authorized shared. Otherwise refuse. There is no override
   flag.
5. These are unchanged: personal stripping and the PRCUT-04 audit, the personal-rename refusal,
   `modified` listing, replay of modified and deleted existing shared paths, D-05/D-07, and
   `check::run` as `wsx check`.
6. A manifest with no `shared` entries fails closed, and the message names the fix.

Why (a) over (a2) and (b): it is the only candidate that is versioned, visible in history, and
works before the replay. It costs one line per new root, not one approval per file per PR. Its
trust boundary is the same explicit act the manifest already uses for `only`/`modified`. All
three are equally exposed to an actor with shell access, so visibility is what separates them.
The operator should weigh two costs: the one-way grammar change, and a fail-closed migration in
which every existing repo refuses cuts with new paths until it declares roots.

**Decision points for the operator:** (i) accept (a), (a2), (b), or none; (ii) amend DIV-01 so
`wsx check` accepts `shared` adds, or keep it strict; (iii) whether init/migrate seeds roots;
(iv) whether the self-authorization bar should be stricter, for example a declaration counts
only from a commit that changes nothing but `.wsx.conf`.

### Evidence

All of this ran in a scratch `git archive` export of HEAD, which is not this tree, and the export
has since been deleted. Commands ran under bash, and each exit code below is that command's own
`$?`. nextest was the host build 0.9.150, not the pinned 0.9.148 that `scripts/check.sh` uses, so
these are research runs, not CI parity. The prototype was gates A and B as above, `EntryKind::Shared`
in the manifest, a `Model::is_shared`, and `check::run` accepting `shared`-covered adds. The
prototype refusals reused an existing refusal kind with placeholder counts (777 for Gate A, 888
for Gate B). They are not a proposed output shape.

**Benign workflow fixtures** (local repos, manifest `only notes` + `shared src`):

| # | Workflow | Result | Control |
|---|---|---|---|
| W1 | 09 D-05 workspace-scoped: `feat(7): early` on the workspace adds `src/early`, `wsx cut --scope 7` | exit 0, 2 replayed | without `shared src`: exit 1, Gate A "unclassified new workspace path src/early" |
| W2 | post-land: cut `feature/a` (exit 0), `wsx land` (exit 0), unscoped re-cut | exit 1 `AlreadyInWorkspace` (existing 09 D-30 behaviour, not the new gate) | — |
| W4 | re-cut after land with `--scope 8` to `feature/a-pr2` | exit 0 | (D-01 same-name re-cut not prototyped; it depends on PRCUT-08) |
| W3 | concurrent feature: cut `feature/b` after `feature/a` was landed | exit 0 | — |
| W5 | **unclassified dummy** `tooling/dummy.cfg` in a feature commit | **exit 1**, Gate B "unclassified new PR path tooling/dummy.cfg" | `shared tooling` declared in a separate workspace commit: exit 0 |
| W6 | **unclassified dummy** `scratchpad/dummy.txt` committed on the workspace | **exit 1**, Gate A | declared `only scratchpad`: exit 0 |
| W7 | self-authorization: a scoped commit adds `tooling2/x` **and** `shared tooling2` | **exit 1**, Gate B names `tooling2/x` | declaration in a separate unscoped commit: exit 0 |
| W8 | personal path still stripped | exit 0; PR tree is `README`, `src/main.txt`, `src/q.txt` (`notes/p.md` absent) | — |
| W9 | modification of an existing shared path (`README`) outside any `shared` root | exit 0 (existing rules preserved) | — |

**The 29 prior failures** (the list under Validation Architecture). Run with the prototype and
with `shared src` appended to the devflow and no-GSD fixture presets, using
`cargo nextest run --no-fail-fast -E 'test(/cut/) | test(/signing/)'`: exit 100, `188 run, 180
passed, 8 failed`. Of the 29, **27 pass**. **2 fail only on a pinned commit hash**, because the
fixture's manifest change shifts every hash: `cut::conflict_leaves_partial_pr_branch::rust`
(expected `c41b033`, got `81d1cac`) and `cut::merge_driver_resolves::rust` (expected `392ff83`,
got `44aec14`). The remaining 6 of the 8 failures are not among the 29:
- Intended fail-closed refusals, where the test adds a new path outside `src` and must declare
  it: `contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path` (`.planningX/file`),
  `contract::cut_repair_replays_a_file_change_with_an_empty_message` (`empty-message.txt`),
  `cut::no_gsd_custom_personal_path::rust` (`scratch/y.md`),
  `cut::tests::a_cut_that_loses_the_publish_race_refuses_naming_the_branch` and
  `cut::tests::a_publish_that_fails_for_another_reason_is_a_git_failure` (root files `first`, `second`).
- A fixture pin: `signing::sync_merge_signed::oracle` pins the literal preset `.wsx.conf` content.

**Full suite** with the same prototype and preset change: `1718 run, 1657 passed, 61 failed`.
Control: with the preset change reverted and the gate kept, the 54 failures not already classified
above were rerun. **46 passed**, so the preset content caused them, not the gate. The **8
failed**. They come from the scratch environment, not from the gate or the presets: 5 `gate_controls` tests that pin tool
or script state, and 3 `provenance` tests ("fatal: not a git repository", because the export is
not a repository). Those 8 are expected to pass in a real checkout, which is unverified here.
**Planning consequence:** do not change the default presets. Declare `shared <root>` per case
(through a manifest-entry option on the fixture config, or a `.wsx.conf`-only append) only in the
scenarios that add new paths. That keeps the hash pins and the preset-content pins stable.

**Failing control for the gate itself:** W1, W5, W6 and W7 each refuse with the gate and pass
once the path is classified, and in W1 the refusal disappears once the declaration is added. The
first-round control (`check::run` gate removed: 29/29 pass) shows that the 29 failures come from
the divergence gate, and this round shows that the classification gate does not reproduce them.

### Strict fork-point rule validation

> **Status: validated and locked (2026-12-13).** Every shape satisfies the rule. The owner locked
> the strict rule ("no-predeclare-strict") with variant V1 and direct-only (D2-b), recorded as
> 10-CONTEXT.md D-13; V2 and D2-a are not adopted. Under direct-only, step 5's candidates are the
> non-merge commits on `T` only. Direct-only was not prototyped, so plan 10-05 tests it with a
> control pair (a landed-feature entry refuses; the same entry committed directly passes).

#### Which manifest is read

The manifest is the one at the **workspace tip** (`<W>:.wsx.conf`, the CONF-07 object the model
already resolves, `src/model/mod.rs:723`), **minus every entry whose only introductions lie
inside the cut range**. The fork point does not supply the manifest. It fixes where the cut
range begins. The fetched base is never a source, because it does not carry `.wsx.conf`: the
manifest is a built-in personal path, stripped from every replay and checked by the PRCUT-04
audit.

#### The rule (precise)

For a cut of source tip `S` onto the fetched base `B`, with workspace tip `W`:

1. **Trusted line `T`:** the first-parent chain of `W` (`git rev-list --first-parent W`).
2. **Picks:** the selected commits the replay turned into `Pick` entries. `Drop` and `Applied`
   commits are excluded here and handled in step 4.
3. **Fork point `P`:** walking `T` from `W`, the first commit that is an ancestor-or-self of `S`
   and of which no pick is an ancestor-or-self. If no commit qualifies, no entry authorizes
   anything and the cut fails closed.
4. **Cut range `R`:** `git rev-list S ^P ^B`, plus every selected commit (`Pick`, `Drop`,
   `Applied`), so an old selected commit below `P` is still in range.
5. **Introduction:** commit `C` introduces `shared E` when `E` is in `C`'s manifest and in **no**
   parent's manifest (for a root commit, all of its entries). Merges that only inherit an entry
   introduce nothing. Candidate commits come from `git rev-list --full-history W -- .wsx.conf`,
   which lists non-merge commits that change the file and merges that differ from every parent.
6. **Authorization:** `shared E` authorizes path `p` iff `E` is in the manifest at `W`, `E`
   covers `p`, and at least one commit that is an ancestor-or-self of `W` and **not in `R`**
   introduces `E`.
7. **Gate B (binding, after replay, before record and publish):** every non-personal path that
   is present on the PR tip and absent on `B` must have an authorizing entry. Otherwise the cut
   refuses, names each path, and writes no ref. There is no override.
8. **Gate A (before sweep and fetch, SC4)** uses DIV-01 semantics as Jev amended them: any
   `shared` entry at `W` classifies a workspace-new path, with no range exclusion. Gate A
   reports hygiene, and Gate B enforces strictness. Measured in shape (c) self-declaration:
   Gate A passed and Gate B refused.

Picks-only `P` (step 2) is deliberate. Personal-only planning commits that match the scope, such
as devflow's `docs(NN): …` commits on the workspace, become `Drop` entries. If they moved `P`,
every declaration made during a phase would fall into the range. Step 4 still puts each such
commit in `R`, so a declaration that a dropped scoped commit makes never counts (shape c5). That
satisfies "a commit scope alone cannot authorize publication".

#### Results per shape

Run against the built prototype in a scratch export of HEAD (since deleted). The fixtures are
local repos with manifest `only notes`, and `tooling/` is the new root under test. Every exit
code is the `wsx cut` child's own `$?` under bash. 30 runs, 30 as expected.

| Shape | Case | Exit | `P` / gate evidence |
|---|---|---|---|
| (a) feature, scoped | declared on the workspace before the fork | 0 | introduction outside the range |
| (a) | self-declaration in the picked commit | 1 | Gate B `tooling/a` |
| (a) | declared on the workspace after the fork (not an ancestor of `S`) | 0 | outside the range, so it counts |
| (a) | unclassified dummy `tooling/dummy.cfg` | 1 | Gate B |
| (b) feature, unscoped | pre-declared | 0 | — |
| (b) | two-commit split on the feature (`chore: declare`, then `feat`) | 1 | Gate B |
| (b) | self-declaration | 1 | Gate B |
| (c) scoped commits on the workspace (09 D-05) | declared before the oldest pick | 0 | 2 replayed |
| (c) | split: declared on the workspace after the oldest pick | 1 | introduction "(in range)" |
| (c) | self-declaration on the workspace | 1 | introduction "(in range)" |
| (c) | scoped personal-only `docs(7)` commit (Drop) before an unscoped declaration | 0 | 1 replayed, 1 dropped; Drop did not move `P` |
| (c5) | declaration made by a scoped `chore(7)` commit (selected, dropped) | 1 | introduction "(in range)" |
| (d) cut from the workspace branch | scoped, pre-declared, `pr/d` | 0 | — |
| (d) | unscoped | 1 | existing `AlreadyInWorkspace` (09 D-30) |
| (d) | split: declared after the pick | 1 | introduction "(in range)" |
| (e) re-cut after `wsx land` | first cut, pre-declared | 0 | then `wsx land` exit 0 |
| (e) | unscoped re-cut | 1 | existing 09 D-30 refusal |
| (e) | scoped re-cut from the feature | 0 | `P` = original fork point |
| (e) | scoped cut from the workspace after the land | 0 | `P` = the land merge's first parent; 1 merge skipped |
| (e2) | split on the feature, before land | 1 | Gate B |
| (e2) | same split after land: scoped re-cut (the declaration is now in `W`'s manifest) | 1 | introduction "(in range)" through the feature line |
| (e2) | same split after land: scoped cut from the workspace | 1 | introduction "(in range)" |
| (f) concurrent | `feature/b` forked before `feature/a` was landed | 0 | — |
| (f) | `feature/b2` forked after the land | 0 | 1 merge skipped |
| (f2) | `feature/b` relies on `shared tooling` introduced by the **landed** `feature/a` commit | 0 | see D2 |
| personal | pre-declared plus `notes/p.md` | 0 | PR tree `README src/main.txt tooling/p`, note stripped |
| Gate A | undeclared dummy committed on the workspace | 1 | Gate A before any replay |
| Gate A control | dummy declared `only`, `src` declared `shared` | 0 | — |
| Challenge 2 | upstream renames touched `shared.txt` to `café.txt` | 0 | PR tree has `"caf\303\251.txt"` |
| Challenge 2 control | injected change to `moved.txt` (renamed upstream from an untouched path) | 1 | check 2 "unexplained PR path moved.txt", `feature/r-pr` absent |
| D-01 same-name re-cut | not exercised | — | needs PRCUT-08; re-cuts used new names (`feature/e-pr3`) |

**Harness** (same prototype, nextest 0.9.150 on the host, not the pinned 0.9.148, so this is
not CI parity):
- **Each of the 29 earlier failures** ran as its own
  `cargo nextest run --no-tests=fail -E 'test(=<name>)'`: **27 exit 0**, 2 exit 100.
  Control with the preset `shared src` removed and the gate kept:
  `cut::merge_driver_resolves::rust` exits 0, so it only needs no declaration.
  `cut::conflict_leaves_partial_pr_branch::rust` refuses at Gate B on `src/b.txt`, so it needs
  a declaration **and** a re-pinned hash.
- **Cut and signing set** with `shared src` in the presets:
  `-E 'test(/cut/) | test(/signing/)'` exit 100, `188 run, 180 passed, 8 failed`. That is the
  same 8 as the first round (5 intended fail-closed with paths outside `src`, the 2 above, and
  `signing::sync_merge_signed::oracle`, which pins the preset text). One extra failure in an
  earlier run, `contract::cut_with_allow_dirty_on_a_clean_source_lists_nothing`, came from the
  prototype printing a diagnostic on every cut. After the print was moved inside the refusal,
  that test exited 0 on its own.
- **Without any declaration** (presets unchanged): `188 run, 109 passed, 79 failed`. The gates
  refused 107 new-path lines in total: 6 at Gate A and 101 at Gate B, of which 96 were under
  `src`, 9 root files, `scratch` and `.planningX`. This is the fail-closed migration cost, so
  every fixture that adds a file must declare its root.
- **Check 2 (option B)** fired **0** times across all three suite runs, and
  `contract::cut_follows_an_upstream_rename_of_a_shared_file` and
  `git::replay::tests::replay_can_retry_a_shared_rename_without_rename_detection` each exit 0.

#### Shapes where the rule is costly, and the variants

No shape breaks the rule. Three behaviours need the operator's eye:

1. **Late declaration in shapes (c) and (d).** A declaration committed on the workspace after
   the oldest pick, in a source that contains it, is in range forever (c split, d split). This is
   the intended strictness, but there is no recovery without rewriting history. Two workarounds
   exist: declare before committing the work, or cut from a branch that does not contain the
   declaration. For shape (a), a declaration made on the workspace after the fork counts. The
   rule as built treats any declaration outside the source's ancestry as outside the range.
   - **V1 (prototyped, recommended):** as above. A declaration outside the source's ancestry
     counts.
   - **V2 (stricter, not prototyped):** authorize only `shared(M(P)) ∩ shared(M(W))`, meaning
     an entry must already exist at the fork point. Shape (a) "declared after the fork" would then
     refuse until the source rebases onto `W`. Expected per-shape outcomes under V2 come from
     reasoning, not a run (`[ASSUMED]`).
2. **D2: declarations from landed features (f2).** Under the rule, an entry that a feature
   commit introduced counts once that feature is landed into `W`, for any *other* cut whose range
   excludes it. Its own cut and re-cuts still refuse (e2).
   - **D2-a (prototyped):** landed introductions count. `wsx land` is an explicit act, and the
     entry is in `W`'s history.
   - **D2-b (direct-only, not prototyped):** only introductions by **non-merge commits on `T`**,
     meaning commits made directly on the workspace branch, count. This refuses f2 until the user
     re-declares the entry on the workspace. Adding a line that already exists introduces
     nothing, so the user would need to remove it and add it again. Choose D2-b if "trusted
     workspace history" excludes feature-branch edits to `.wsx.conf`.
3. **New files under existing directories need a root.** `src/c.txt` was refused in the (c)
   self-declaration case only because `src` was not declared. The rule works per file, so a repo
   must declare `shared src` (and every other root) once, with no seeding (operator).

#### Implementation notes for the planner

- Compute `P` without per-commit `is_ancestor` loops. Read `anc(S)` once
  (`rev-list S ^B` as a set). Read the descendants of the picks once
  (`rev-list --ancestry-path S ^pick…`). That multi-bottom `--ancestry-path` gives the
  descendants of any pick is `[ASSUMED]`: the prototype used per-commit `is_ancestor` instead. `P` is the first `T` commit in `anc(S)` and outside that set.
- Batch the introduction scan: one `rev-list --full-history W -- .wsx.conf`, one
  `rev-parse <c>^@` per candidate (or `--parents` without a pathspec), and the blobs through
  `lookup_paths` and `read_blobs`. Parse each manifest with `manifest::parse`, and treat a parse
  failure in history as "introduces nothing", which is fail closed.
- Gate B reuses `differing_tree_paths(base, tip)` and `lookup_paths(base, …)`. Check 2 reuses
  the same `changed` list (Pattern 5).
- Refusal kinds are new (`unclassified_path` for Gate A and Gate B). The prototype's reuse of
  `nothing_to_replay(777/888/999)` was only a placeholder, and they go into `cut.v2`.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| `--allow-incomplete`/`--force` parsing, empty-reason usage error | CLI (`src/cli/mod.rs::run_cut`, `commands.rs`) | — | Usage errors (exit 2) are decided before any repo read, like `--scope` validation |
| Gate sequencing and refusal decisions | Cut orchestration (`src/cut/mod.rs::run`) | `src/cut/report.rs` | Pure decisions over reads; refusals exit 1 with `refusal: {kind, message}` |
| Divergence evaluation | `src/check` (`check::run`, unchanged) | Cut orchestration | D-09 reuse; the cut only compares tips and maps the report |
| Record encode/parse (reason, left-out, landed) | `src/cut/record.rs` | — | Version-1 payload, additive lines |
| Audit path read, trial merge, tree diff, ancestry | git plumbing (`src/git/range.rs`, `merge.rs`, `patches.rs`) | — | All history reads go through the git binary with `-z` (06 D-07) |
| PR/record/backup publication | Ref store via `git update-ref --stdin` (`src/git/transaction.rs`) | — | Atomicity and CAS come from git's transaction, not wsx |
| Checked-out detection | `src/git/worktrees.rs` + `sync::is_rebasing` | — | Same predicate family `rm` and `sync` use |

## Standard Stack

No new dependency. Everything is the pinned toolchain plus the git binary.

### Core
| Tool / API | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| git `update-ref --stdin` with `update <ref> <new> <old>` / `create` | installed 2.56.1 | Atomic publish of PR ref, record and backup with CAS | Measured all-or-nothing on files and reftable backends `[VERIFIED: local git 2.56.1 run]` |
| git `merge-tree --write-tree --merge-base=<tree-ish> -X no-renames -z --name-only` | installed 2.56.1 | D-05 trial replay without a worktree | Documented options `[CITED: git-scm.com/docs/git-merge-tree]`; `-X` added to merge-tree 2023-09-24 `[CITED: lore.kernel.org merge-tree -X patch]` |
| git `diff-tree --stdin -z -r -t --root --no-renames --no-relative --no-ext-diff --no-textconv --ignore-submodules=none --raw --diff-merges=first-parent` | installed | PRCUT-04 audit read | Already the guard's `PATHS_ARGS` `[VERIFIED: src/git/range.rs:52-69]` |
| git `check-ref-format` rules | installed | Backup name validity | Measured `[VERIFIED: local run]` |

**Installation:** none.

## Package Legitimacy Audit

Not applicable: this phase installs no external package. `scripts/check.sh deps` stays as it is.

## Architecture Patterns

### System Architecture Diagram (recommended gate order)

```
wsx cut [--scope s] [--allow-dirty] [--force] [--allow-incomplete R] [pr]
   │  CLI: R empty/whitespace → exit 2 (before repo read)
   ▼
model::resolve ──err──► IF-01 exit
   │
PR name usage check (exit 2, existing)
   │
[G0] divergence: check::run(repo,git) ─problems─► refuse `divergence` (see Challenge 1)
   │   compare report.workspace_tip / integration.tip with model's ─mismatch─► refuse/err (race)
sweep leftovers (existing housekeeping)
   │
detached source? ─► refuse (existing)
   │
[G1] PR preflight: nested blocker (existing)
   │   PR exists? ── no ──► upstream-config check (create only) ───────────────┐
   │      yes                                                                   │
   │   checked out / rebasing / bisecting / prunable holder? ─► refuse (even --force)
   │   record: absent | unknown version (refuse even --force) | malformed | parsed
   │   classify: exact match → RECUT | on top | rewritten | other source | none
   │      non-exact && !--force ─► refuse (own message per case)
   ▼                                                                            │
dirty source? ─► refuse (existing) ◄────────────────────────────────────────────┘
   │
fetch base (existing)
   │
selection + merge classification (existing)
   │
[G2] fidelity check 1 (D-05): left-outs = unscoped range − selected, non-personal
   │   for each: merge-tree trial vs base → accounted (landed) | gap
   │   gaps && no --allow-incomplete ─► refuse naming each gap
   ▼
replay in temp worktree (existing)
   │
[G3] audit (D-08): rev-list base..tip; diff-tree each vs first parent; personal? ─► refuse
   │
[G4] fidelity check 2 (D-07): diff base..tip − ∪(picked sources' paths), non-personal ─► refuse
   │
--force: discard = rev-list old_tip ^tip ; print before publish
   │
stale-record transaction (existing, 09 D-24)
   │
publish transaction: create|update PR (old = observed tip), create|update record,
                     [create backup @ old tip]; after prepare: re-check upstream (create
                     only) and holders; commit
   ▼
remove temp worktree; report (old/new tip, backup ref, left-outs + reason, discarded)
```

Check 1 runs before the replay. It depends only on selection and the fetched base, so a gap
refuses before any temporary worktree exists. This falls under the discretion rule ("the audit and
fidelity checks precede the publish"). Check 2 and the audit need the replayed tip.

### Recommended file layout (additions only)
```
src/cut/
├── mod.rs         # gate calls; Request gains force, allow_incomplete, now
├── record.rs      # reason / left-out / landed lines
├── report.rs      # new refusals, fields; v2 schema doc test
├── preflight.rs   # NEW (optional split): existing-branch classification, holders
├── fidelity.rs    # NEW (optional split): check 1 and check 2
├── audit.rs       # NEW (optional split): PRCUT-04
└── backup.rs      # NEW (optional split): stamp + free-name selection
src/git/
├── transaction.rs # RefUpdate::Update
└── merge.rs       # trial_pick (merge-tree --merge-base)
docs/json/cut.v2.schema.json  # NEW
```

### Pattern 1: Divergence gate (D-09/D-10, as written; superseded by D-11..D-13, which were adopted, so the cut does not call `check::run`)
**What:** call `crate::check::run(repo, git)` right after the model and the name usage check.
`check::run` re-resolves the model itself (`src/check/mod.rs:123-126`), so compare the report's
`workspace_tip` and `integration.tip` with the cut's model and treat a mismatch as a race
(refuse, or retry once). This keeps `check::run` unchanged and closes the gap where the two
resolutions see different tips. Refusal payload: `problems` (kind name via `ProblemKind::name`,
path as bytes) and the "has not merged ...; run wsx sync first" hint when
`report.integration_merged` is false. `check::report::problem_line` is private; make it
`pub(crate)` to reuse the exact wording.
**Order note:** put the gate before `sweep_leftovers`, so a divergence refusal writes nothing.
`contract::a_refused_cut_still_sweeps_leftovers` uses another refusal and is unaffected.

### Pattern 2: Existing PR branch classification (D-01..D-04)
```rust
// Sketch; names other than existing APIs are proposals.
enum Existing {
    Absent,
    Recut { old_tip: ObjectId, old_record: ObjectId },                 // D-01
    Blocked { old_tip: ObjectId, record: Option<ObjectId>, why: Why }, // D-02 four cases
}
enum Why { CommitsOnTop, Rewritten, OtherSource(Vec<u8>), NoRecord }
// 1. read refs/heads/<pr> and refs/wsx/cut/<pr> together with repo.list_refs (exact names;
//    a symref record → refuse like sync's symbolic-record refusal).
// 2. holders (Pattern 7) → Refusal::PrBranchCheckedOut { path } even with --force.
// 3. record blob via repo.read_blobs → record::parse:
//      UnknownVersion(v) → refuse even with --force (D-02)
//      Malformed(line)   → see Open Question 2
// 4. exact = record.pr_tip == tip && record.source == source  → Recut
//    else if record.source != source → OtherSource
//    else if objects_present(record.pr_tip) && is_ancestor(record.pr_tip, tip) → CommitsOnTop
//    else → Rewritten   (a pruned recorded tip is Rewritten, never an error: 09 D-01 says
//                         the record keeps no commit alive)
```
`record::Record` fields are `pub(super)` `source`, `source_tip`, `pr_tip`, `base`, `scope`,
`entries` `[VERIFIED: src/cut/record.rs:67-74]`; the `expect(dead_code, reason = "read by wsx cut
--force in phase 10")` attributes (`record.rs:63-66`, `78-81`, `88-91`) must be removed once
`parse` is called.

### Pattern 3: Post-replay audit (D-08)
Reuse the guard's read unchanged:
```rust
let commits = repo.range_commits(git, &tip, std::slice::from_ref(&base))?; // rev-list tip ^base
for (id, entries) in repo.commit_paths(git, &commits)? {                  // PATHS_ARGS
    let leaks: Vec<_> = crate::guard::judged_paths(entries)
        .into_iter().filter(|p| model.is_personal(p)).collect();
    if !leaks.is_empty() { /* collect (id, leaks) */ }
}
```
- The range is git's `base..tip`, not wsx's own list of picks. Measured: a user
  `reference-transaction` hook that amends the temp worktree's HEAD rewrote the base commit
  itself to add `notes/café.md`. Phase 9 published it with exit 0, and the leak sat in the amended
  base commit, not in any pick's own diff. Auditing only the picks would miss it.
- `PATHS_ARGS` is, verbatim, `"diff-tree", "--stdin", "--always", "-z", "-r", "-t", "--root",
  "--no-renames", "--no-relative", "--no-ext-diff", "--no-textconv",
  "--ignore-submodules=none", "--raw", "--diff-merges=first-parent"` after `NO_REPLACE_OBJECTS`,
  `NO_LAZY_FETCH` `[VERIFIED: src/git/range.rs:52-69]`. That covers 06 D-07 (`--no-relative` defeats
  `diff.relative`, no rename detection, no textconv or ext-diff).
- Personal paths the base already carries never appear in `base..tip` per-commit diffs unless a PR
  commit changes them, which matches the discretion rule.
- Optional hardening (not required by D-08): after the audit, require `rev-list base..tip` to
  equal the picks in order, and refuse otherwise. Run it after the audit so SC1's scenario
  still reports the audit kind.

### Pattern 4: Fidelity check 1 and the D-05 proof
- **Left-out set.** PRCUT-05 says "since its fork from the workspace branch", so for a scoped cut:
  `repo.replay_range(git, &source_tip, &[&model.workspace_tip, &base])` (the unscoped range
  `run` already builds for unscoped cuts, `src/cut/mod.rs:295-306`). Take the non-merge commits
  that do not match the scope and whose `changed_paths` include a non-personal path. Merges are
  already covered by 09 D-14/D-27 classification. Personal-only commits are not gaps. Cut from the
  workspace branch itself, the set is empty by construction.
- **Proof per left-out commit `C` with parent `P`:**
  `git merge-tree --write-tree --no-messages -z --name-only -X no-renames --merge-base=P <base> C`.
  Exit 0 or 1: the first NUL field is the result tree, the rest are conflicted paths. Accounted
  iff no conflicted non-personal path AND `differing_tree_paths(base, tree)` filtered to
  non-personal paths is empty. Exit other than 0/1 is a git failure (exit 6). Only one child per
  commit, because `--merge-base` "is incompatible with `--stdin`" `[CITED: git-scm.com/docs/git-merge-tree]`.
- **Measured controls (git 2.56.1, scratch repo).** C changes a line in `a`, adds `n`, deletes `del`:

| Control | merge-tree trial | `git cherry` (patch id) |
|---|---|---|
| identical change landed upstream | clean, no differing path → **accounted** | `-` (landed) |
| landed then reverted upstream | clean, differs `a del n` → **gap** | `-` (wrongly landed) |
| only part landed | clean, differs `del n` → **gap** | n/a |
| landed then edited further upstream | conflict in `a` → **gap** | `-` (landed) |
| landed plus unrelated upstream work | clean, no differing path → **accounted** | — |
| upstream renamed `a`→`a2` after landing, default renames | clean → accounted | — |
| same, `-X no-renames` | modify/delete conflict → **gap** | — |
| C also adds a personal file, base has the shared part | differs only `.planning/x` → accounted after the personal filter | — |

  Patch ids fail the owner's reverted control. Recommend `-X no-renames`. A false "accounted"
  drops code silently, while a false gap costs one `--allow-incomplete`. It also matches the
  conservative 09 D-26 fallback and is independent of `merge.renames` config.
- **Report and record:** an accounted commit is listed as such (D-05). Proposed record keyword
  `landed <id>`, distinct from `applied` (09 D-11 means present at that point in the replay).

### Pattern 5: Fidelity check 2 (D-07, Challenge 2 option B)
**Inputs, all raw bytes, never decoded or C-unquoted:**
1. `changed` = `repo.differing_tree_paths(git, &base, &tip)`, which runs `diff-tree -r -z
   --no-renames --no-relative --ignore-submodules=none --name-only` (`src/git/merge.rs:518-535`,
   read via sed). This is every path the PR tip changes relative to the fetched base.
2. `touched` = the union over the **source** commits that produced a `Pick` of the paths each
   commit changes relative to its first parent. The selection loop already computes this per
   commit as `changed`, through the `-z --no-renames` read.
3. `renamed_to` (option B): for each such source commit `S`, run one read
   `git diff-tree -r -z -M --name-status --no-ext-diff --no-textconv --no-relative
   --ignore-submodules=none <S^> <base>`. In the `-z` stream a record is a status, then one path,
   or for `R`/`C` records two paths (old, then new), each NUL-terminated. For every `R<score>`
   record whose old path is in `touched(S)`, add the new path to `explained`. Pass `-M` on the
   command line. Measured: `git -c diff.renames=true diff-tree -r --name-status` without `-M`
   reports `A`/`D` pairs and no `R`, so config does not turn detection on for this plumbing read,
   and only the explicit flag does. Pass `-l0` too, so the rename limit cannot cut detection off
   on a large diff (`[ASSUMED]` default-limit behaviour, not measured). Copies (`C`) explain
   nothing; leave `-C` off.
4. `explained` = `touched ∪ renamed_to`. Unexplained = `changed − explained`, with both sides
   filtered to non-personal through `Model::is_personal`. Personal paths are the audit's job
   (PRCUT-04). No override exists: `--allow-incomplete` does not apply to check 2 (D-07).

**Measured on git 2.56.1 (scratch repos, deleted):**
- The source edits `shared.txt`. The base renames it to `café.txt` (non-ASCII, so porcelain
  would quote it). `diff-tree -r -z -M -l0 --name-status S^ develop` emits, per `od -c`,
  `R 1 0 0 \0 s h a r e d . t x t \0 c a f 303 251 . t x t \0`. The raw UTF-8 bytes arrive
  unquoted, and the cherry-pick on the base produced `café.txt`. Check 2 explains it
  (`OK café.txt`).
- **Control, an unexplained path still refuses:** the same base also renames an untouched
  `other.txt` to `moved.txt`, and the PR then gets an extra change to `moved.txt` (it stands in for
  a driver or hook change). `touched` = `shared.txt`, `renamed_to` = `café.txt`. The rename
  `other.txt → moved.txt` is reported but ignored, because `other.txt` is not in `touched`. The
  result is `OK café.txt` and `REFUSE moved.txt`. So a rename on the base explains only paths
  whose rename source a replayed commit touched.

**Limits to state in `docs/cut.md`:** git detects the rename by similarity (50% by default). If
the base rewrote the file past that threshold, the rename goes undetected and check 2 refuses.
That fails closed: the user rebases the source. Do not use `git diff --name-only` (the oracle
does), because porcelain honours `diff.renames` and `diff.external`.

**Harness:** keep `contract::cut_follows_an_upstream_rename_of_a_shared_file` green, unchanged.
Add `cut::unexplained_path_refuses::rust`, which injects a change to a path no replayed commit
touched and no touched path was renamed to, through a merge driver or the black-box
reference-transaction hook from Code Examples. Make the same scenario also carry a base-side rename
of a touched file, so one fixture proves both the explanation and the refusal.

### Pattern 6: Backup ref (D-03) and the publish transaction
- **Format:** `refs/wsx/backup/<pr-branch>@<YYYYMMDDTHHMMSSZ>`, UTC, ISO 8601 basic. On a
  same-second collision, append `-2`, `-3` and so on, taking the first name that is absent and
  not nested with an existing ref (a `lies_inside` test either way, as `remove_stale_records`
  does). The transaction's `create` still enforces absence, so a lost race is a transaction
  failure, never an overwrite.
- **Measured** (`git check-ref-format`, 2.56.1): valid: `...feature/phase-1-pr@20261213T120000Z`,
  `...a@20261213T120000Z-2`. Invalid: `...a@2026-12-13T12:00:00Z` (`:` is forbidden) and
  `...a@{x}`. `refs/wsx/backup/a@S` and `refs/wsx/backup/a/b@S` coexist. `git rev-parse`,
  `git log`, `git update-ref -d` and the reflog (`<name>@{0}`) all work with the `@` name.
  Pathological D/F: a PR branch literally named `x@20261213T120000Z/y` collides with branch
  `x`'s backup (`cannot lock ref ... exists`). The nested-name skip above handles it.
- **One transaction, measured on files and reftable:**
  ```
  start
  option no-deref
  update refs/heads/<pr> <new-tip> <old-tip>
  option no-deref
  update refs/wsx/cut/<pr> <new-record> <old-record>     # or create when no record
  option no-deref
  create refs/wsx/backup/<pr>@<stamp> <old-tip>          # --force only
  prepare / commit
  ```
  It committed all three. With a stale `<old-tip>`, prepare failed (`is at X but expected Y`)
  and nothing changed. With an existing backup name, prepare failed (`reference already exists`)
  and the PR ref was unchanged. `--create-reflog -m` gives the backup a reflog entry too.
- `RefUpdate` today has `Verify`, `VerifyAbsent`, `Delete` and `Create` only
  `[VERIFIED: src/git/transaction.rs:23-33]`. Add `Update { name, new, old }` emitting
  `update <name> <new> <old>`.
- **Lost-reply recovery** (`src/cut/mod.rs:483-513`) assumes two creates. For an update it must
  check that the PR ref equals the new tip, the record equals the new record and, with
  `--force`, the backup exists at the old tip. Otherwise refuse "changed while the cut ran"
  (generalise `PrBranchExists { appeared_during_cut }`).
- **Stamp without a crate:** use days-from-civil arithmetic on `epoch_seconds(now)`
  (`src/git/staleness.rs:119`). Unit vectors computed with `date -u`: `0` →
  `19700101T000000Z`, `951782400` → `20000229T000000Z`, `1797163200` → `20261213T120000Z`,
  `4107542399` → `21000228T235959Z`. Pass `now: SystemTime` in `Request`, so unit tests fix the
  clock and the binary has no test-only time flag (09 D-21 rule: no runtime injection flags).

### Pattern 7: Checked-out detection (D-04)
Measured: `git branch -f pr <x>` refuses with "cannot force update the branch 'pr' used by
worktree at ..." in four situations:
1. `pr` is checked out (porcelain `branch refs/heads/pr`).
2. A rebase of `pr` is stopped in a worktree (porcelain shows `detached`; `rebase-merge/head-name`
   names it).
3. `pr` is being bisected in a worktree (porcelain `detached`; `BISECT_START` contains the short
   name `pr`).
4. A **prunable** worktree (directory deleted) still lists `branch refs/heads/pr`.

`sync::holder_of` covers 1 and 2. `sync::is_rebasing` skips prunable entries and missing
directories. Nothing covers bisect. To match git, D-04's predicate needs all four: any listed
entry on the branch (prunable or not), a rebase head-name, and `BISECT_START` (compared as
`refs/heads/` + content). `WorktreeEntry` has `path`, `branch: Option<Vec<u8>>`, `prunable` and
`locked` (`src/git/worktrees.rs:20-32`, read via sed). Re-check after `prepare` (as `run` does
for upstream config). Ref locks do not stop a `git switch` elsewhere, so a small residual race
remains, as for `rm`.

### Anti-Patterns to Avoid
- **Auditing only the picks' own diffs:** misses a rewritten base commit (measured above).
- **Patch ids (`git cherry`, `patch_ids`) as the D-05 proof:** wrong on the reverted control.
- **`git diff`/`git log` porcelain for any path set:** honours `diff.renames`, `diff.relative`,
  textconv and external diff.
- **`-c` options or env on the publish child to silence hooks:** 09 D-25 keeps
  `reference-transaction` running on the publish.
- **Editing `cut.v1.schema.json`:** the pin test fails, and the rule forbids it.
- **A `/<stamp>` backup component or a `:` in the stamp:** nested-name collision or an invalid ref.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Atomic multi-ref publish with CAS | sequential `update-ref` calls, wsx-side locks | one `git update-ref --stdin` transaction (`prepare_ref_transaction`) | Measured all-or-nothing on both backends; git's lock semantics |
| "Is this change already upstream?" | patch-id comparison, text diff matching | `git merge-tree --write-tree --merge-base` + tree diff | Uses git's own merge (ort); handles reverts and partials |
| Raw path reads | parsing quoted `--name-only` output | the guard's `commit_paths` (`-z`, `PATHS_ARGS`) | Quoted non-ASCII names are the oracle defect |
| Personal-path matching | regexes | `Model::is_personal` (`covers`) + `guard::judged_paths` | Same rule as strip and guard |
| Divergence evaluation | a cut-specific divergence diff | `check::run` | D-09 |
| Checked-out predicate | new parsing of worktree admin dirs | `worktree_list` + `is_rebasing` (+ a bisect read) | Shared with `rm`/`sync` |
| Record quoting | ad hoc escaping | `c_quote`/`c_unquote` | Already round-trips raw bytes |

**Key insight:** every gate is a decision over a git read that already exists in this codebase.
The risk is in picking the right range and path set, not in new plumbing.

## Common Pitfalls

### Pitfall 1: Re-cut after `git push -u` refuses as `pr_branch_blocked`
See "Not a challenge, but it must change". Make the upstream-config checks create-only.

### Pitfall 2: Recorded PR tip pruned
The record keeps no commit alive (09 D-01 accepted cost). `merge-base --is-ancestor` on a missing
object exits 128, so a rewritten-then-gc'd PR branch would turn into a git failure. Check
`objects_present` first and classify a missing tip as `Rewritten`.

### Pitfall 3: Divergence check against a fetched-but-unsynced workspace
The gate reads the local integration ref before the cut's own fetch. A user who ran `git fetch`
without `wsx sync` gets `undeclared_deleted`/`undeclared_modified` problems for upstream's own
changes. The refusal should print check's "run wsx sync first" hint (`integration_merged`).

### Pitfall 4: Harness fixtures that pre-fetch an advanced integration branch
`advance_and_fetch` ("so the cut's own fetch changes nothing") leaves `workspace/dev` unsynced.
Under the divergence gate those scenarios refuse. Fix: add a final fixture step that merges
`origin/develop` into `workspace/dev` in `WORK`. It goes last so earlier fixture commits keep
their ticks and the hashes in `rust_stderr` (e.g. `c41b033...`, `392ff83...`) do not move.
Contract tests use `advance_remote` without a local fetch, so the gate passes on the stale
ref; only their workspace-content fixtures fail.

### Pitfall 5: check 2 against the PR commits' own paths
Vacuous (see Challenge 2). Use the source commits.

### Pitfall 6: `--allow-incomplete` value parsing
The CLI's value flags refuse a value starting with `-` and refuse `--flag=value`
(`src/cli/mod.rs:168-181`, read via sed). Reasons like `-skip docs` therefore cannot be
passed. Document it, or accept it as the same rule as `--scope`. Validate empty/ASCII-whitespace
in `run_cut` before the repo is read (exit 2). Display the reason through `safe_diagnostic` and
store it with `c_quote`.

### Pitfall 7: Record parser position rules
`parse` accepts `scope` only at line 6 and rejects any unknown keyword as `Malformed`
(`src/cut/record.rs:133-147`, verbatim keywords `b"scope" if line == 6`, `b"pick"`, `b"drop"`,
`b"applied"`). New lines need fixed rules. Proposed: an optional `reason <c-quoted>` line
immediately after the optional `scope` line, then entry lines including `left-out <id>` and
`landed <id>`. Use `left-out` rather than `left out`, because the parser splits keyword and value
on the first space. Old v1 records without these lines must still parse (unit test).

### Pitfall 8: nextest version
STATE notes the host linuxbrew `cargo-nextest` 0.9.150 shadows the pinned 0.9.148. Use
`scripts/check.sh`, which puts `.tools/bin` first. A bare `cargo nextest` (used for this
research's prototype) is not CI parity.

## Code Examples

### Black-box injection of a re-introduced quoted personal path (PRCUT-04 scenario)
Measured with the phase 9 binary: `wsx cut` exited 0 and `git log -z --name-only develop..feature/topic-pr`
contained `notes/caf\303\251.md` (raw bytes `c a f 303 251`), with `notes` declared `only`.
```sh
#!/bin/sh
# hook.leak.event=reference-transaction, hook.leak.command=<this script>
[ "$1" = committed ] || exit 0
[ -n "$LEAK_DONE" ] && exit 0
case "$PWD" in */wsx/cut/*) ;; *) exit 0;; esac
grep -q ' HEAD$' || exit 0
mkdir -p notes && printf 'leak\n' > "notes/caf$(printf '\303\251').md"
git add -- notes && LEAK_DONE=1 git -c core.hooksPath=/dev/null commit -q --amend --no-edit --no-verify
```
Config hooks on `reference-transaction` run inside replay children (13 `preparing/prepared/committed`
invocations in one cut), while the four D-25 events did not run. This is the scenario's
injection. The negative control is the same fixture without the hook (exit 0, no personal path
in range). A unit-level alternative is a new `tests::Stage` injection point after the strip,
following the existing `AfterReplay`/`BeforePublish` hook (`src/cut/mod.rs:925-947`).

### D-05 trial helper (proposed, beside `Repo::merge_tree`)
```rust
// argv: merge-tree --write-tree --no-messages -z --name-only -X no-renames
//       --merge-base=<parent> <base> <commit>
// exit 0/1 → AutomaticMerge { tree, conflicted_paths } (same parser as merge_tree)
pub(crate) fn trial_pick(&self, git: &Git, base: &ObjectId, commit: &ObjectId,
                         parent: &ObjectId) -> Result<AutomaticMerge, Error>
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Oracle: `git log --name-only` + regex (quoted names leak) | `diff-tree -z` raw bytes per commit | Phase 6 guard | Audit reuses it |
| Oracle: unconditional `git branch -f` | CAS `update` in a transaction + backup ref | this phase | `fixed:` scenario |
| Oracle: silent drop of unscoped commits | merge-tree proof + `--allow-incomplete` | this phase | `fixed:` scenario |
| `git merge-tree` trivial mode | `--write-tree`, `--merge-base`, `-X` | git 2.38 / 2.40 / 2.43 | trial without worktree |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `merge-tree --merge-base` and `-X` exist on git 2.54 (introduced 2.40 and 2.43, by recollection and the lore patch date) | Standard Stack | Proof fails on 2.54/2.55; mitigated because Phase 10.1 raises the floor to 2.56 |
| A2 | `git merge-tree` honours or ignores custom merge drivers; either way the proof stays conservative (a driver can only resolve a conflict) | Pattern 4 | A pathological driver could make a change look present |
| A3 | The 29-failure list is complete for the divergence gate; only `cut`/`signing`-named tests were run | Validation | Other suites (guard, worktree) could also call `wsx cut` |
| A4 | Users have not built `main` and kept `wsx-cut 1` records; even if they have, additive optional lines keep those records parseable | D-06 | None for parsing; only a phase 9 binary reading a phase 10 record would fail, and no shipped binary reads records |
| A6 | Per-shape outcomes under the fork-point variants V2 and D2-b were reasoned out, not run | Strict fork-point rule validation | The operator picks a variant on predicted outcomes; prototype it before locking if it is chosen. Resolved: D2-b was chosen (D-13), and 10-05 Task 2 tests it with a control pair |
| A7 | `rev-list --ancestry-path S ^p1 ^p2` lists descendants of any pick | Strict fork-point implementation notes | The fork point is computed wrongly; a unit test against per-commit `is_ancestor` catches it |
| A5 | Bisect detection compares `refs/heads/` + `BISECT_START` content as git does | Pattern 7 | A missed holder lets a forced cut move a branch mid-bisect |

## Open Questions (RESOLVED)

1. **Challenge 1** needs the operator's decision on the recommended contract under "Challenge 1
   investigation" before any PRCUT-09 plan or code. This is a blocking checkpoint. **Challenge
   2** is answered B (Jev). Show it in the same checkpoint so the owner can overrule it.
   **RESOLVED:** Challenge 1 by 10-CONTEXT.md D-11..D-14 (contract (a): Jev's pick, approved by the
   owner; the strict rule and V1 + direct-only are the owner's, D-13; D-14 is Jev's). Challenge 2
   by D-15 (Jev's option B, confirmed by the owner). Plan 10-01 Task 1 shows the one-way door
   (D-11) and the Jev-only answers to the owner before any code.
2. **Malformed `wsx-cut 1` record on an existing PR branch.** D-02 covers unknown versions only.
   Recommendation: refuse with its own message naming the line. Treat `--force` as
   overriding it, because a corrupt record is "no usable record", unlike a newer version. Planner
   or owner confirms.
   **RESOLVED (planner, 10-01-PLAN.md "Planner settlements"; recorded in 10-CONTEXT.md by 10-01
   Task 3):** refuses as `pr_branch_exists` with `existing: malformed_record` naming the line, and
   `--force` overrides it; an unknown version still refuses even with `--force`. Built in 10-06
   and 10-07.
3. **`--allow-incomplete` with no gap** (any unscoped cut, or a scoped cut whose left-outs are all
   accounted). Recommendation: accept it, record nothing, and print nothing; do not make it a usage error.
   **RESOLVED (planner, 10-01-PLAN.md "Planner settlements"):** accepted; nothing recorded, nothing
   printed. Pinned by 10-10 (`contract::cut_allow_incomplete_without_a_gap_records_nothing`).
4. **Re-cut with a different `--scope` than recorded.** D-02 compares source and tip only.
   Recommendation: allowed; the new record carries the new scope.
   **RESOLVED (planner, 10-01-PLAN.md "Planner settlements"):** allowed; the new record carries the
   new scope (10-06 assumption A-10-06-2).
5. **`landed` keyword vs reusing `applied`** for D-05 accounted commits; the planner names it
   (affects GUARD-04 later).
   **RESOLVED (planner, 10-01-PLAN.md "Planner settlements"):** record keyword `landed <id>`,
   distinct from `applied`. Built in 10-09 (`Entry::Landed`).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| git | all gates | ✓ | 2.56.1 | — |
| git 2.54 (supported minimum) | A1 confirmation | ✗ | — | Phase 10.1 raises the floor to 2.56; record as unverified like 09-17 |
| cargo / pinned toolchain | build, tests | ✓ | rust-toolchain.toml | — |
| cargo-nextest (pinned via `.tools/bin`) | `scripts/check.sh test` | ✓ (host 0.9.150 shadows pin 0.9.148) | — | run through `scripts/check.sh` |
| podman | `scripts/check-in-container.sh` | ✓ | — | — |

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest via `scripts/check.sh` (Rust unit tests in `src/`, harness `tests/harness`, `tests/cli.rs`) |
| Config file | `.config/nextest.toml` |
| Quick run command | `scripts/check.sh test -E 'test(=<module::name>)'` (`--no-tests=fail` always set; one test per command, chained with `&&`) |
| Full suite command | `scripts/check.sh all` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| PRCUT-04 | Re-introduced quoted personal path refuses, target ref unchanged | harness rust-only scenario + control | `scripts/check.sh test -E 'test(=cut::audit_catches_reintroduced_personal_path::rust)'` | ❌ new |
| PRCUT-04 | Quoted names stripped (existing) | harness | `scripts/check.sh test -E 'test(=cut::quoted_personal_names::rust)'` | ✅ |
| PRCUT-05 | Scoped + unscoped refuses naming the left-out commit | harness `fixed:` | `scripts/check.sh test -E 'test(=cut::scoped_and_unscoped_commits::rust)'` | ✅ (enable; counterpart fixture needs workspace sync) |
| PRCUT-05 | `--allow-incomplete` prints reason and gap; record has `reason`/`left-out` | harness rust-only | `scripts/check.sh test -E 'test(=cut::allow_incomplete_prints_the_reason::rust)'` | ❌ new |
| PRCUT-05 | Reverted-upstream control is a gap; landed is accounted; partial is a gap | unit (`src/git/merge.rs` trial) + harness | `scripts/check.sh test -E 'test(=git::merge::tests::trial_pick_reverted_change_is_a_gap)'` | ❌ new |
| PRCUT-05 | Check 2 unexplained path refuses, no override; same fixture's base-side rename of a touched file is explained (option B) | harness rust-only | `scripts/check.sh test -E 'test(=cut::unexplained_path_refuses::rust)'` | ❌ new |
| PRCUT-05 | Upstream rename of a touched shared file still cuts (09 D-26 kept by option B) | contract | `scripts/check.sh test -E 'test(=contract::cut_follows_an_upstream_rename_of_a_shared_file)'` | ✅ (unchanged) |
| PRCUT-05 | Option B rename read parses `-z` `R` records with raw non-ASCII names; untouched-source renames ignored | unit (beside `differing_tree_paths`) | `scripts/check.sh test -E 'test(=git::merge::tests::renames_from_touched_paths_only)'` | ❌ new |
| PRCUT-05 | Empty/whitespace reason is exit 2 | `tests/cli.rs` | `scripts/check.sh test -E 'test(=cut_with_an_empty_allow_incomplete_reason_exits_with_usage)'` | ❌ new |
| PRCUT-08 | Hand-made existing PR branch refuses (no record) | harness `fixed:` | `scripts/check.sh test -E 'test(=cut::existing_pr_branch_with_extra_commits::rust)'` | ✅ (update `rust_stderr`) |
| PRCUT-08 | Recorded re-cut replaces, no backup, names old/new tips | harness rust-only + control (one commit on top refuses) | `scripts/check.sh test -E 'test(=cut::recut_replaces_the_recorded_result::rust)'` | ❌ new |
| PRCUT-08 | `--force` prints discards, backup at old tip | harness rust-only + control (no `--force` refuses) | `scripts/check.sh test -E 'test(=cut::force_keeps_discarded_commits::rust)'` | ❌ new |
| PRCUT-08 | Checked out / rebasing / bisecting / prunable holder refuses even with `--force` | contract | `scripts/check.sh test -E 'test(=contract::cut_refuses_a_pr_branch_checked_out_elsewhere_even_with_force)'` | ❌ new |
| PRCUT-08 | Unknown record version refuses even with `--force` | contract | `scripts/check.sh test -E 'test(=contract::cut_refuses_an_unknown_record_version_even_with_force)'` | ❌ new |
| PRCUT-08 | Backup stamp vectors and collision suffix | unit | `scripts/check.sh test -E 'test(=cut::backup::tests::stamp_matches_utc_vectors)'` | ❌ new |
| PRCUT-08 | Record with reason/left-out/landed round-trips; old v1 parses | unit | `scripts/check.sh test -E 'test(=cut::record::tests::a_record_with_left_out_commits_parses_back)'` | ❌ new |
| PRCUT-09 | Undeclared workspace path refuses before fetch (`fetched: false`), control with the path declared | harness (oracle `fixed:`, oracle has no divergence check) | `scripts/check.sh test -E 'test(=cut::undeclared_workspace_path_refuses_first::rust)'` | ❌ new |
| all | Doc lists every refusal kind against v2 schema | unit | `scripts/check.sh test -E 'test(=cut::report::tests::cut_doc_names_every_refusal_kind)'` | ✅ (repoint to v2) |
| all | Schema pins include `("cut", 2, …)` | harness contract | `scripts/check.sh test -E 'test(=contract::schema_files_match_their_pins)' && scripts/check.sh test -E 'test(=contract::every_command_has_a_pinned_schema)'` | ✅ (`tests/harness/contract.rs:5652`, `:5689`) |

Scenario names are proposals. The harness names tests `cut::<scenario>::rust` and
`cut::<scenario>::oracle`. New scenarios need `Action::Cut { force, allow_incomplete }`, the
oracle mapping returning `not_implemented` for them (as for `allow_dirty: true`,
`tests/harness/oracle.rs:280-285`), and a `{stamp}`-style ref-name placeholder in `RefExpect`
for the backup ref. The backup's tip can be asserted with `Tip::SameAs` against a tag the
fixture places on the old PR tip.

### Tests the divergence prototype broke (must be re-greened by the chosen Challenge 1 option)
Harness: `cut::conflict_leaves_partial_pr_branch::rust`, `cut::fork_layout::rust`,
`cut::integration_merged_into_feature::rust`, `cut::merge_driver_resolves::rust`,
`cut::merge_resolution_adds_personal_file::rust`, `cut::merge_resolution_only_personal_file::rust`,
`cut::modified_path_listed::rust`, `cut::personal_rename_refuses::rust`,
`cut::recut_after_squash_merge::rust`, `cut::unscoped_after_update::rust`.
Contract: `cut_ignores_a_conflict_confined_to_a_personal_path`, `cut_keeps_a_base_file_at_a_personal_path`,
`cut_lists_changes_to_modified_paths`, `cut_passes_a_conflict_rerere_resolves_and_stages`,
`cut_refuses_a_conflict_rerere_resolves_without_staging`, `cut_refuses_a_merge_that_changes_a_cleanly_merged_file`,
`cut_refuses_a_merge_that_resolved_a_conflict_with_new_content`, `cut_refuses_the_same_conflict_without_the_driver`,
`cut_skips_a_merge_of_the_integration_branch`, `cut_skips_a_merge_of_the_workspace_branch`,
`cut_skips_a_merge_that_resolved_a_conflict_by_taking_one_side`, `cut_skips_a_merge_whose_only_own_change_is_personal`,
`cut_succeeds_when_a_merge_driver_resolves_the_conflict`, `cut_with_scope_matching_nothing_refuses`,
`cut_with_scope_takes_commits_made_on_the_workspace_branch`, `scoped_cut_does_not_call_a_branch_merge_workspace_history`,
`scoped_cut_names_a_refused_merge_in_the_workspace_history`, `scoped_cut_skips_sync_and_land_merges_in_the_workspace_history`,
`unscoped_cut_after_land_suggests_scope` (all `contract::`).
With Challenge 2 answered B, `contract::cut_follows_an_upstream_rename_of_a_shared_file` stays green
and unchanged. The "Challenge 1 investigation" section accounts for each of these 29 tests under
the recommended contract: 27 pass, and 2 differ only by a pinned commit hash.

### Sampling Rate
- **Per task commit:** the task's named tests, one `scripts/check.sh test -E 'test(=…)'` per test chained with `&&`.
- **Per wave merge:** `scripts/check.sh test -E 'test(/cut/)'` plus `scripts/check.sh clippy`.
- **Phase gate:** `scripts/check.sh all`, `scripts/check.sh deps`, and `scripts/check-in-container.sh` green before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] Operator checkpoint on the Challenge 1 contract (blocks PRCUT-09 tasks); Challenge 2 = B (Jev) shown for overrule. (Decided as D-11..D-15; plan 10-01 Task 1 confirms the one-way door before PRCUT-09 code.)
- [ ] `docs/json/cut.v2.schema.json` + `SCHEMA_PINS` entry + `schema_version: 2`.
- [ ] Harness: `Action::Cut { force, allow_incomplete }`, oracle `not_implemented` mapping, `wsx_argv` flags, backup ref-name placeholder.
- [ ] Harness fixture helper that syncs `workspace/dev` as the final step (if Challenge 1 keeps a gate). (Not needed: D-12 replaced the divergence gate; cut fixtures declare `shared src` instead, 10-04 Task 2.)
- [ ] `RefUpdate::Update` with a unit test of the emitted line.

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | no (local tool; refs the user owns) | — |
| V5 Input Validation | yes | branch names via `git::is_branch_name`; reason text validated (non-empty) and escaped (`safe_diagnostic`, `c_quote`); ids only via `--end-of-options`/stdin |
| V6 Cryptography | no (signing is git's, unchanged) | — |
| V12 Files/Resources (data integrity) | yes | CAS ref transactions; backup before discard; audit before publish |

### Known Threat Patterns for this stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Personal path leaked into PR by a hook rewriting temp HEAD (measured) | Information disclosure | Audit over git's `base..tip`, not wsx's pick list |
| Quoted/non-UTF-8 path names evading a text match | Information disclosure | `-z` raw bytes (`PATHS_ARGS`) |
| Silent code drop by scope mismatch | Tampering (integrity) | Check 1 with merge-tree proof; explicit `--allow-incomplete` reason recorded |
| Reviewer commits clobbered by a re-cut | Tampering | Exact-match rule; `--force` backup in the same transaction |
| Race: PR branch moved or checked out between preflight and publish | Tampering | `update` with old value; post-prepare holder and config re-check |
| Terminal escape injection via reason, subjects, paths | Spoofing | `safe_diagnostic`, `shell_path`/`c_quote` for printed paths |
| Divergence gate reading a different model than the cut | Tampering | Compare report tips with the cut's model |

## Project Constraints (from CLAUDE.md and AGENTS.md)

- `scripts/check.sh all` is the gate for every change; `deps` (cargo-deny) runs separately and must be clean before any dependency is added (none is planned).
- A nextest filter must fail on no match: `--no-tests=fail -E 'test(=module::name)'`, one test per command chained with `&&`; never `test(=a) | test(=b)` as a gate.
- Run gate commands under bash; capture the exit code of the command that matters.
- Prefer a named Rust test to any shell pipeline.
- `std::env::set_var`/`remove_var` are banned: scope environment to children with `Command::env`.
- Never `cargo init`/`cargo new`. Never `include.path` the tracked `.gitconfig`.
- The container mounts the checkout read-only; checks that write use a scratch directory.
- The tool never prompts; never resolve a conflict on the user's behalf.
- The Python 0.1.0 (`bin/wsx`, `tests/sandbox.sh`) is frozen: do not change it.
- AGENTS.md (workspace branch): commit subjects `type(10-MM): ...`; new `.gitignore` lines at the top; nothing that must reach develop goes under `scripts/workspace/`.
- rust-verification skill: clippy `-D warnings`, `cargo deny`, `cargo machete` before completion; proptest for parsers (the record parser); `cargo mutants` on changed critical algorithms (classification, backup naming, fidelity sets); `cargo llvm-cov` for modified code (`scripts/check.sh coverage`).

## Sources

### Primary (HIGH confidence)
- This repository, read this session: `src/cut/{mod,record,report}.rs`, `src/check/mod.rs`, `src/git/{transaction,range,replay,merge,worktrees,patches}.rs`, `src/sync/mod.rs` (holders), `src/cli/{mod,commands}.rs`, `src/guard/mod.rs`, `src/model/mod.rs`, `tests/harness/{cut,contract,oracle,rust,action,outcome}.rs`, `tests/oracle/cut-pr-branch.sh`, `docs/cut.md`, `docs/json/README.md`
- Local measurements on git 2.56.1 (scratch repos under `/tmp`, removed afterwards): check-ref-format, update-ref transactions (files and reftable), `branch -f` holder refusals, merge-tree trial controls, `git cherry`, upstream-rename cut, hook-driven leak, `push -u` config, divergence-gate prototype with failing control
- `origin/main`: `bab417e chore: promote develop through Phase 9 (#79)` carries `src/cut/`; `Cargo.toml` `version = "0.0.0"`, `publish = false`; no tags (`git ls-remote --tags origin` empty), no releases (`gh release list` empty); `install.sh` on main installs `bin/wsx` (Python)

### Secondary (MEDIUM confidence)
- [git-merge-tree documentation](https://git-scm.com/docs/git-merge-tree): `--merge-base`, `-X`, `-z`/`--name-only` output, exit status

### Tertiary (LOW confidence)
- [merge-tree: add -X strategy option (lore.kernel.org)](https://lore.kernel.org/git/20231009185234.GB3270793@coredump.intra.peff.net/T/) and [patchwork thread](https://patchwork.kernel.org/project/git/patch/pull.1565.v5.git.1694853437494.gitgitgadget@gmail.com/): date of `-X` in merge-tree (version inferred)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH. Every option was run on the installed git; only the 2.54 availability is assumed.
- Architecture: HIGH for the gate attachment points and reuse; the order is a recommendation within the CONTEXT discretion.
- Pitfalls: HIGH for the measured ones (upstream config, holders, rename, leak); MEDIUM for the full impact list (one prototype run, cut/signing filter only).

**Research date:** 2026-12-13
**Valid until:** 2027-01-12 (stable domain; revisit if Phase 10.1 lands first or git changes merge-tree output)
