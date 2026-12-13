---
phase: 10-pr-cut-refusal-gates
plan: 05
subsystem: cut
tags: [rust, pr-cut, gate-b, shared, manifest, rev-list, harness, tdd]

requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-04)
    provides: "Gate A, cut_repo_config / cut_contract and cut_config with shared src in every cut fixture"
  - phase: 10-pr-cut-refusal-gates (plan 10-03)
    provides: "cut JSON v2 with the unauthorized_path kind already in docs/json/cut.v2.schema.json; the personal-path audit Gate B follows"
provides:
  - "src/cut/shared.rs: Gate B (D-13), unauthorized_paths with the pure fork_point, cut_range, introduced, introductions, trust, authorizes and authorizing"
  - "Refusal::UnauthorizedPath { paths }, kind unauthorized_path, checked after the audit and before the record blob, with no override"
  - "Repo::commits_with_parents and Repo::first_parent_changes in src/git/range.rs, pinned against git rev-list"
  - "record::Entry::source"
  - "tests/harness/contract.rs: tooling_cut(SharedTooling), split_root_cut(ForkSource) and nine Gate B contract tests"
affects: [10-06, 10-07, 10-08, 10-09, 10-10, 10-11, 10-12, pr-cut fidelity checks]

actuals:
  tokens: 14075
  tasks: 3
  commits: 5
plan_head_before: fa6ef71cae107f558cbd47d480268f39b32acb6a
plan_head_after: e235614b7f2117b3799578e3940e29b9eb76bc02

tech-stack:
  added: []
  patterns:
    - "Gate B reads its whole history in four rev-list children (G, T, T outside the source, candidates) plus one lookup per candidate and one blob batch, and decides in pure functions over in-memory graphs"
    - "No fork point is no trust: the decision takes Option<Trust>, so a missing fork point cannot reach an authorization path and no fallback is computed"
    - "A unit test over a cut fixture that publishes a new root declares it in a commit made directly on workspace/dev after the fork (V1)"

key-files:
  created:
    - src/cut/shared.rs
  modified:
    - src/cut/mod.rs
    - src/cut/report.rs
    - src/cut/record.rs
    - src/git/range.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs

key-decisions:
  - "A first parent whose .wsx.conf cannot be read or does not parse makes its child introduce nothing (fail closed); an absent first-parent manifest has no entries"
  - "A .wsx.conf entry that is a tree, gitlink or symlink, or whose blob is missing, counts as refused, not absent"
  - "git rev-list --first-parent --parents prints every parent of a merge; a candidate's first parent is the first listed (measured, git::range::tests::commits_with_parents_matches_git_rev_list)"
  - "unauthorized_paths keeps the plan's eight-parameter signature under a reasoned expect(clippy::too_many_arguments), the project's expect-not-allow convention"

patterns-established:
  - "Gate B contract tests build from tooling_cut(SharedTooling) or split_root_cut(ForkSource); the variant is the only input, and every name, path, byte and message is fixed in the helper"

requirements-completed: ["PRCUT-09"]

coverage:
  - id: D1
    description: "wsx cut refuses with exit 1 and unauthorized_path after the replay and the audit, before the record and publish, when the PR tip adds over the fetched base a non-personal path no shared entry authorizes, naming each path; no PR branch, no record, no temporary worktree left"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_unauthorized_new_path"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_accepts_a_shared_entry_committed_on_the_workspace_branch"
        status: pass
    human_judgment: false
  - id: D2
    description: "Direct-only control pair: the same shared tooling declaration refuses when it reached workspace/dev through a landed feature and publishes when committed directly on it"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_shared_entry_that_arrived_through_a_landed_feature"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_accepts_a_shared_entry_committed_on_the_workspace_branch"
        status: pass
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::a_merge_introduction_never_authorizes"
        status: pass
    human_judgment: false
  - id: D3
    description: "A declaration by a picked commit, by a commit after the oldest pick inside the source, or by a selected Drop commit never authorizes; V1, a declaration made on the workspace after the fork, does"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_shared_entry_a_picked_workspace_commit_declares"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_shared_entry_declared_after_the_oldest_pick"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_shared_entry_a_dropped_scoped_commit_declares"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_accepts_a_shared_entry_declared_on_the_workspace_after_the_fork"
        status: pass
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::an_introduction_inside_the_range_never_authorizes"
        status: pass
    human_judgment: false
  - id: D4
    description: "No fork point on the workspace tip's full first-parent line authorizes nothing, with no merge-base fallback, even when source and workspace share history off that line; forked from the rebuilt workspace, the path publishes"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_new_path_when_no_workspace_commit_is_a_fork_point"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_accepts_a_new_path_when_the_source_forks_from_the_rebuilt_workspace"
        status: pass
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::no_fork_point_on_the_first_parent_line_authorizes_nothing"
        status: pass
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::no_shared_history_authorizes_nothing"
        status: pass
    human_judgment: false
  - id: D5
    description: "The pure rule: fork point, cut range with a base fork point, fail-closed manifests and the tip-manifest condition; the two git reads match git rev-list"
    requirement: "PRCUT-09"
    verification:
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::fork_point_is_the_first_trusted_commit_no_pick_precedes"
        status: pass
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::fork_point_in_the_base_leaves_the_whole_source_in_range"
        status: pass
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::an_unparsable_manifest_introduces_nothing"
        status: pass
      - kind: unit
        ref: "src/cut/shared.rs#cut::shared::tests::an_entry_missing_from_the_workspace_tip_authorizes_nothing"
        status: pass
      - kind: unit
        ref: "src/git/range.rs#git::range::tests::commits_with_parents_matches_git_rev_list"
        status: pass
      - kind: unit
        ref: "src/git/range.rs#git::range::tests::first_parent_changes_skips_merges"
        status: pass
    human_judgment: false
  - id: D6
    description: "Phase 9 flows keep working with their roots declared: scoped workspace cuts, the post-land scoped cut, re-cuts, the adjacency edge and every other cut and signing test; the full gate is green"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::scoped_cut_skips_sync_and_land_merges_in_the_workspace_history"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::recut_after_squash_merge::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path"
        status: pass
      - kind: other
        ref: "scripts/check.sh test -E 'test(/cut/) | test(/signing/)' (213 run, 213 passed)"
        status: pass
      - kind: other
        ref: "scripts/check.sh all (1754 run, 1754 passed, 28 skipped; ==> check.sh: all OK)"
        status: pass
    human_judgment: false

duration: 23min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 05: Gate B, the binding new-path gate Summary

**wsx cut now refuses with `unauthorized_path` after the replay and the audit, before the record and any ref write, when the PR tip adds over the fetched base a non-personal path that no `shared` entry introduced in trusted workspace history authorizes. "Trusted" means a non-merge commit on the workspace tip's first-parent line, outside the cut range, with a fork point on that line. With no fork point, nothing authorizes, and there is no merge-base fallback. The fixtures that mean to publish another root now declare it.**

## Performance

- **Duration:** about 23 min
- **Started:** 2026-12-13T19:38:54Z (first tool call of this executor)
- **Completed:** 2026-12-13T20:02Z
- **Tasks:** 3 (Task 1 a TDD tracer, Task 2 TDD, Task 3 fixtures)
- **Files modified:** 7 (1 created)

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- I ran the orchestrator's root-pin guard (`gsd-root-pin.sh`, exit 0) before the first edit and before every commit. Every commit ran through `git -C /var/home/denniyahh/Github/wsx/.worktrees/phase-10` with normal hooks, and gitleaks found no leaks.

## Accomplishments

- **Gate B in `cut::run`:** the gate runs right after `audit` and before `report::skipped_commits` and `write_replay_blob`. `selected` holds the source id of every record entry, and `picks` holds the source ids of the Pick entries. A non-empty result returns `Refusal::UnauthorizedPath { paths }`, and `TempWorktree`'s Drop removes the replay worktree. The module's read/write order doc lists it as step 13.
- **The rule in `src/cut/shared.rs`:**
  - New paths: `differing_tree_paths(B, tip)`, keeping the paths where `lookup_paths(B, ..)` finds nothing and that are not personal.
  - `G = rev-list --parents S ^B`.
  - `T = rev-list --first-parent --parents W`, with no exclusion.
  - The `T` commits outside the source: `rev-list --first-parent --parents W ^S`.
  - Candidates are read only when a fork point exists: `rev-list --first-parent --no-merges W ^B -- ':(literal).wsx.conf'`.
  - Manifests: one lookup per candidate and its first parent, one `read_blobs` batch, then `manifest::parse`.
  - The pure functions `fork_point`, `descendants`, `cut_range`, `introduced`, `introductions`, `trust`, `authorizes` and `authorizing` decide from those reads.
- **The message:** `the PR adds paths no trusted shared entry authorizes: P, P; declare each root as shared <path> in a commit made directly on WORKSPACE before the work that adds it`. Paths and the workspace name are C-quoted. JSON `refusal.paths` holds the refused paths, and `docs/json/cut.v2.schema.json` is unchanged.
- **Harness helpers:** `tooling_cut(name, SharedTooling::{Undeclared, CommittedOnWorkspace, LandedFromFeature})` and `split_root_cut(name, ForkSource::{Integration, Workspace})` fix every name, path, byte and message, so the variant is their only input.

## Task Commits

1. **Task 1 (tracer): an unauthorized new path refuses end to end, and a workspace-declared root publishes**
   - RED `6b578e0` test(10-05): pin Gate B refusing an unauthorized new path
   - GREEN `eb666ec` feat(10-05): refuse a new PR path no shared entry authorizes
2. **Task 2: only an introduction on the workspace first-parent line outside the cut range authorizes**
   - RED `9121d46` test(10-05): pin the trusted-history rule for shared entries
   - GREEN `f80abb5` feat(10-05): authorize shared entries only from trusted history
3. **Task 3: declare the roots the remaining fixtures publish**
   - `e235614` test(10-05): declare the roots cut fixtures publish

**Plan metadata:** the docs(10-05) commit that carries this file.

## TDD Gate Compliance

| Task | RED | GREEN | REFACTOR |
|------|-----|-------|----------|
| 1 | `6b578e0` | `eb666ec` (descends from RED) | none needed |
| 2 | `9121d46` | `f80abb5` (descends from RED) | none needed |

Task 3 adds no behavior: it is fixture-only, committed as `test(10-05)` as the plan directs.

**RED 1:** target `contract::cut_refuses_an_unauthorized_new_path` (tests/harness/contract.rs). Evidence is in `target/gsd/10-05-red-evidence.json`, and the classifier verdict was **`RED_EVIDENCE_OK`**. Nextest exited 100. The exit assertion at contract.rs:332 failed with left `Some(0)`, right `Some(1)`: Phase 9 printed `created feature/topic-pr from feature/topic: 1 replayed`. Semantic assessment: the fixture built, Gate A passed, and the replay ran. The test failed on its planned behavior, a cut with no Gate B, not on a compile, fixture, setup or timeout fault. The control passed on the same tree.

**Mutation (empty list), killed:** I made `unauthorized_paths` return `Ok(Vec::new())`. `contract::cut_refuses_an_unauthorized_new_path` then exited **100** with `left: Some(0)`, because the cut published (`target/gsd/10-05-mutation1.log`). After the restore it exited 0.

**RED 2:** target `contract::cut_refuses_a_shared_entry_that_arrived_through_a_landed_feature`. Evidence is in `target/gsd/10-05-red-evidence-2.json`, and the verdict was **`RED_EVIDENCE_OK`**. Nextest exited 100. The exit assertion at contract.rs:563 failed with left `Some(0)`, right `Some(1)`: Task 1 authorizes by the tip manifest, which holds `shared tooling` after the land. Semantic assessment: the land merge was built as planned, and the test failed on its planned assertion. Four other strict-rule refusal tests failed the same way at RED: self-declaration, split, dropped and no-fork-point. Three passed at RED as intended: the direct-only control, the V1 test and the rebuilt-workspace control.

**Mutations for Task 2, all killed (each restored and the tree checked byte-identical by sha256):**
1. I dropped `--no-merges` from `first_parent_changes`. `contract::cut_refuses_a_shared_entry_that_arrived_through_a_landed_feature` then exited **100**, because the land merge introduced `shared tooling` against its first parent and the cut published (`target/gsd/10-05-mutation2.log`). My first attempt put a comment after the argument on a line `cargo fmt` had joined. It failed to compile, exit 101, so it was not counted. I re-ran it without the comment, as recorded above.
2. I left Drop commits out of the cut range by filtering them from `selected_ids`. `contract::cut_refuses_a_shared_entry_a_dropped_scoped_commit_declares` then exited **100**: `dropped ... chore(7): declare shared tooling`, then `created feature/topic-pr` (`target/gsd/10-05-mutation3.log`).
3. I added a fallback: with no fork point and `repo.merge_base(source_tip, workspace_tip)` returning `Some`, trust all of `G` plus the selected commits as the range. `contract::cut_refuses_a_new_path_when_no_workspace_commit_is_a_fork_point` then exited **100** because the cut published (`target/gsd/10-05-mutation4.log`). Its control, `contract::cut_accepts_a_new_path_when_the_source_forks_from_the_rebuilt_workspace`, still exited **0** (`target/gsd/10-05-mutation4-control.log`).

## Verify Gates

- Task 1: `test "$(gsd_run check tdd-red-evidence target/gsd/10-05-red-evidence.json --raw --pick verdict)" = RED_EVIDENCE_OK` exited 0. The loop over `contract::cut_refuses_an_unauthorized_new_path`, `contract::cut_accepts_a_shared_entry_committed_on_the_workspace_branch` and `contract::cut_replays_the_branch_onto_the_fetched_base`, one test per command, exited 0. Both were re-run on the committed tree at the tracer feedback gate, which ran interactive, `end-of-phase` and automated-only: "Tracer verified end-to-end — expanding".
- Task 2: `test "$(gsd_run check tdd-red-evidence target/gsd/10-05-red-evidence-2.json --raw --pick verdict)" = RED_EVIDENCE_OK` exited 0. The loop over the eight `cut::shared::tests::*` tests and the two `git::range::tests::*` tests exited 0, and so did the loop over the nine contract tests.
- Task 3: the loop over `contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path`, `cut::no_gsd_custom_personal_path::rust`, `contract::cut_with_scope_takes_commits_made_on_the_workspace_branch`, `contract::scoped_cut_skips_sync_and_land_merges_in_the_workspace_history`, `contract::unscoped_cut_after_land_suggests_scope`, `cut::recut_after_squash_merge::rust`, `cut::tests::a_panic_between_two_replays_removes_the_worktree_and_writes_no_ref` and `cut::tests::a_cut_that_loses_the_publish_race_refuses_naming_the_branch` exited 0.
- Wide discovery run, not a gate: `scripts/check.sh test -E 'test(/cut/) | test(/signing/)'` gave 213 run, 213 passed (`target/gsd/10-05-cut-suite.log`). Before the Task 3 declarations it gave 209 passed and 4 failed, and the 4 were exactly the four fixtures listed below.
- **Final gate:** `scripts/check.sh all > target/gsd/10-05-all.log` **exited 0**. The last line is `==> check.sh: all OK`, and nextest reported `1754 tests run: 1754 passed, 28 skipped`. It ran on the tree committed as `e235614`, with no edit between the run and the commit.
- Acceptance checks:
  - In src/cut/mod.rs the `audit` call (line 529) comes before `shared::unauthorized_paths` (line 542), which comes before `write_replay_blob` (line 556); these line numbers are from Task 1's tree.
  - `first_parent_changes` passes `["--first-parent", "--no-merges"]` and pushes `b":(literal)"` plus the path after `--`.
  - The `T` read is `commits_with_parents(git, workspace, &[], true)`, with no exclusion.
  - shared.rs never calls `merge_base`.
  - The unit `cut_fixture` writes exactly `b"only notes\nshared first\nshared second\n"`.
  - `git diff --exit-code fa6ef71 -- docs/json/cut.v2.schema.json bin/wsx tests/sandbox.sh tests/oracle Cargo.toml Cargo.lock` exited 0.

## Shared entries added in Task 3

| Test | Entry | Where |
|------|-------|-------|
| `cut::tests::*` (the unit `cut_fixture`) | `shared first`, `shared second` | the fixture's workspace commit, before the fork |
| `cut::tests::audit_passes_a_synthetic_candidate_without_personal_paths` | `shared shared.txt`, `shared notes.md`, `shared notes-public` | a commit made directly on workspace/dev after the fork (`declare_on_workspace`) |
| `contract::cut_keeps_a_path_that_only_shares_a_prefix_with_a_personal_path` | `shared .planningX` | its own config (`cut_repo_config().with_manifest_entry(ManifestKind::Shared, b".planningX")`) |
| `contract::cut_repair_replays_a_file_change_with_an_empty_message` | `shared empty-message.txt` | its own config; `cut_with_empty_message` now takes a config, and the scoped sibling passes plain `cut_repo_config()` |
| `cut::no_gsd_custom_personal_path` (counterpart control 1) | `shared scratch` | the counterpart case's config (`no_gsd_topic_cut_in`); the subject case is unchanged |

No test that expects a refusal gained an entry. `cut::tests::audit_refuses_synthetic_personal_path` refuses at the audit, before Gate B, and is unchanged.

## Files Created/Modified

- `src/cut/shared.rs` (new): Gate B, with the git reads in `read_trust` and `recorded_manifests`, the pure decision functions, and eight unit tests.
- `src/cut/mod.rs`: `mod shared`, `Refusal::UnauthorizedPath`, the Gate B call, the order doc, the unit `cut_fixture` declarations and `declare_on_workspace`.
- `src/cut/report.rs`: the `unauthorized_path` message and its JSON `paths`.
- `src/cut/record.rs`: `Entry::source`.
- `src/git/range.rs`: `commits_with_parents`, `first_parent_changes`, `run_range`, `range_argv`, `parse_parents`, and two unit tests.
- `tests/harness/contract.rs`: `TOOLING_FILE`, `SharedTooling`, `declare_shared_tooling(_as)`, `tooling_cut`, `ForkSource`, `split_root_cut`, `assert_tooling_refused`, the nine Gate B tests, and the two fixture declarations.
- `tests/harness/cut.rs`: `no_gsd_topic_cut_in`, and the counterpart's `shared scratch` with its updated doc.

## Decisions Made

- **Fail closed on the parent too.** When a candidate's first parent has a `.wsx.conf` that is unreadable, not a regular file, or refused by `manifest::parse`, the candidate introduces nothing. An absent parent manifest has no entries, as the plan says. The plan states the refused-manifest rule only for the candidate's own manifest. Applying it to the parent stops a broken parent from making its child "introduce" every entry it carries.
- **Symlinks, trees, gitlinks and missing blobs** at `.wsx.conf` count as refused, not absent.
- **`rev-list --first-parent --parents` prints all parents.** I first assumed it printed only the first parent. The unit test against git disproved that, so the doc and the assertion now record git's behavior, and Gate B takes `parents[0]` as the first parent.
- **The plan's eight-parameter signature** is kept under `#[expect(clippy::too_many_arguments, reason = ...)]`, following the project rule of `expect` with a reason, never `allow`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The clean synthetic-candidate audit unit test needed its roots declared**
- **Found during:** Task 3
- **Issue:** `cut::tests::audit_passes_a_synthetic_candidate_without_personal_paths` publishes `shared.txt`, `notes.md` and `notes-public/café.md`. Gate B refused them. The plan fixes the unit `cut_fixture`'s bytes, so the fixture could not carry them.
- **Fix:** the test calls a new `declare_on_workspace`, which adds the three entries in a commit made directly on workspace/dev after the fork (V1).
- **Files modified:** src/cut/mod.rs
- **Verification:** the wide cut run gave 213 passed, and `scripts/check.sh all` exited 0.
- **Committed in:** e235614

**2. [Interpretation] `a_merge_introduction_never_authorizes` tests the line, not a merge filter in the pure code**
- **Found during:** Task 2
- **Issue:** git's `--no-merges` is the only merge filter. Plan mutation 1 has to fail when it is removed, so the pure code must not filter merges a second time.
- **Fix:** the unit test builds the landed-feature shape. Its candidates are `[w1]`, as git lists them. The feature's declaring commit is offered too, and introduces nothing because `T` does not list it, which is the plan's "a candidate that T does not list introduces nothing (fail closed)". A control shows that the direct declaration authorizes.
- **Committed in:** f80abb5

**3. [Interpretation] The V1 test's source branch is renamed `feature/b`**
- **Found during:** Task 2
- **Issue:** the plan says "feature/b forks". The cut harness runs in the `feature/topic` worktree.
- **Fix:** after `add_cut_source`, the test renames the branch to `feature/b`, as other cut tests rename theirs, and adds `tooling/b.txt`.
- **Committed in:** 9121d46

---

**Total deviations:** 3 (1 blocking fixture, 2 interpretations). **Impact on plan:** none on behavior. Each keeps the plan's intent and its mutation proofs.

## Issues Encountered

- **Bisect window (planned):** from `eb666ec` to `f80abb5`, the fixtures that publish roots other than `src` refuse until `e235614` declares them. Measured on `f80abb5` plus the `cut_fixture` change, the wide run showed exactly 4: the synthetic-candidate audit unit test, the adjacency test, the empty-message replay and the no-GSD counterpart. **Not measured, inferred:** at `eb666ec` and `f80abb5` themselves, before the `cut_fixture` change, the unit tests that publish `first` and `second` also refuse. From `9121d46` to `f80abb5`, the five strict-rule refusal tests are red by design (RED).
- **Scratch-repository check blocked:** the shell guard hook (`bash-command-guard.py`) refuses any `git commit`, even in a throwaway `/tmp` repository, unless the command text has the trailer literally. I dropped that probe, and the planned Rust unit tests against git (`git::range::tests::*`) settled the same questions. No bypass was used.
- RED evidence lives under the gitignored `target/gsd/`, as the plan directs, not under tdd.md's `.gsd/tdd-evidence/`. The same is true for 10-04.

## Known Stubs

None added. The 10-03 stubs remain: refusal `fix` stays null for every kind, `unauthorized_path` included, and the message carries the fix (WINDOWS.md entries 7 and 8).

## Threat Flags

None. These threats are mitigated as registered:
- T-10-13: the cut range holds every selected commit; covered by the self-declaration, split and dropped tests and mutation 2.
- T-10-14: direct-only; covered by the control pair and mutation 1.
- T-10-15: a parse failure introduces nothing; covered by `an_unparsable_manifest_introduces_nothing`.
- T-10-16: Gate B reads the replayed tip after the audit and before any ref write, with no override.
- T-10-38: no fork point means no trust, with no merge-base fallback; covered by the no-fork-point pair and mutation 3.
- T-10-SC: `Cargo.toml` and `Cargo.lock` are unchanged.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- Ready for 10-06. Gate B is binding. A later plan that adds a fixture publishing a new root must declare it, before the fork or on the workspace after it.
- Graphify: `graphify update .` exited 0 and reported that none of the 671 scanned files differ from the last build.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*

## Self-Check: PASSED

- FOUND: src/cut/shared.rs, src/cut/mod.rs, src/cut/report.rs, src/cut/record.rs, src/git/range.rs, tests/harness/contract.rs, tests/harness/cut.rs
- FOUND commits (ancestors of HEAD): 6b578e0, eb666ec, 9121d46, f80abb5, e235614
- `gsd_run check evaluation-scope --plan 10-05 --commits-only --raw`: status resolved, source plan-subjects, the five commits above
