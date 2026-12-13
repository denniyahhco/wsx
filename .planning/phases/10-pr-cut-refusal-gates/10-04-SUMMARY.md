---
phase: 10-pr-cut-refusal-gates
plan: 04
subsystem: cut
tags: [rust, pr-cut, gate-a, manifest, shared, wsx-check, harness, tdd]

requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-02)
    provides: "EntryKind::Shared, Model::is_shared, wsx check accepting shared additions, harness ManifestKind::Shared"
  - phase: 10-pr-cut-refusal-gates (plan 10-03)
    provides: "cut JSON v2 with the unclassified_path kind already in docs/json/cut.v2.schema.json"
provides:
  - "pub(crate) fn check::unclassified_additions(model, changes) -> Vec<Vec<u8>>, the one classification rule for wsx check and Gate A (D-14)"
  - "Gate A in cut::run: the first gate after model resolution, before the leftover sweep and the fetch (D-12, D-09 position)"
  - "Refusal::UnclassifiedPath { paths, behind }, kind unclassified_path; the message names each path, the only/shared fix, and wsx sync when behind"
  - "tests/harness/cut.rs cut_config / no_gsd_cut_config and tests/harness/contract.rs cut_repo_config / cut_contract: every cut fixture declares shared src"
affects: [10-05, 10-06, 10-07, 10-08, 10-09, 10-10, 10-11, 10-12, pr-cut gate B]

actuals:
  tokens: 7233
  tasks: 2
  commits: 5
plan_head_before: 3d448829a3b6e73030a4e5373e10f13d48cd1a62
plan_head_after: 30428a9abe00e85554b0d7a948614de3860f73db

tech-stack:
  added: []
  patterns:
    - "A gate that must run before any network reads only the model's recorded tips (tree_diff of the local integration tip to the workspace tip) and refuses with the report still at fetched false"
    - "A guidance-only ancestry read (behind) never fails the refusal; it only adds the wsx sync hint"

key-files:
  created: []
  modified:
    - src/check/mod.rs
    - src/cut/mod.rs
    - src/cut/report.rs
    - tests/harness/cut.rs
    - tests/harness/contract.rs

key-decisions:
  - "Gate A runs right after Report::new, before sweep_leftovers, so even a detached source with an unclassified addition refuses as unclassified_path and leftovers_removed stays 0"
  - "evaluate builds its UndeclaredAdded problems from unclassified_additions; undeclared() no longer judges Added changes"
  - "behind = !is_ancestor(integration tip, workspace tip).unwrap_or(false), as the plan states: a failed ancestry read shows the sync hint"
  - "The Gate A scenario is registered oracle, rust_enabled: the oracle runs both cases, so the counterpart control is fixed: for the PR branch's upstream rather than rust_only"

patterns-established:
  - "Cut fixtures build on cut_config() (harness cut.rs) or cut_repo_config()/cut_contract() (harness contract.rs); a test that means to publish another root appends its own shared entry, a test that means to refuse gets none"

requirements-completed: ["PRCUT-09"]

coverage:
  - id: D1
    description: "wsx cut refuses with exit 1 and unclassified_path before the leftover sweep and the fetch when the workspace adds a path no built-in, only or shared entry classifies; every ref, origin/develop included, stays unchanged"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::undeclared_workspace_path_refuses_first::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::undeclared_workspace_path_refuses_first::oracle"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_unclassified_workspace_path_before_fetching"
        status: pass
    human_judgment: false
  - id: D2
    description: "The same fixture with shared tools declared passes Gate A and cuts (counterpart control)"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::undeclared_workspace_path_refuses_first::rust (counterpart control 1)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Gate A and wsx check classify additions through one function, check::unclassified_additions (D-14)"
    requirement: "PRCUT-09"
    verification:
      - kind: unit
        ref: "src/check/mod.rs#check::tests::unclassified_additions_skip_personal_only_and_shared"
        status: pass
      - kind: integration
        ref: "tests/harness/check.rs#check::shared_covers_a_workspace_addition::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/check.rs#check::stale_only::rust"
        status: pass
    human_judgment: false
  - id: D4
    description: "When the workspace does not contain the local integration tip, the Gate A refusal ends with run wsx sync first (research Pitfall 3)"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref"
        status: pass
    human_judgment: false
  - id: D5
    description: "Every Phase 9 cut scenario and contract test declares shared src and keeps its outcome; cut --json still matches cut.v2"
    requirement: "PRCUT-09"
    verification:
      - kind: integration
        ref: "scripts/check.sh test -E 'test(/cut/)' (194 run, 194 passed after the re-pin)"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
      - kind: other
        ref: "scripts/check.sh all (1735 run, 1735 passed, 28 skipped; ==> check.sh: all OK)"
        status: pass
    human_judgment: false

duration: 17min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 04: Gate A, the PRCUT-09 classification gate Summary

**wsx cut now refuses with `unclassified_path` before the leftover sweep and any fetch when the workspace branch adds, over the local integration ref, a path that no built-in, `only` or `shared` entry classifies. It judges additions with the same `check::unclassified_additions` that `wsx check` uses, names each path and the fix, and adds "run wsx sync first" when the workspace is behind. Every Phase 9 cut fixture now declares `shared src`.**

## Performance

- **Duration:** 17 min
- **Started:** 2026-12-13T19:18:44Z
- **Completed:** 2026-12-13T19:36:02Z
- **Tasks:** 2 (both TDD; Task 1 a tracer)
- **Files modified:** 5

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- Every commit was made with `git -C /var/home/denniyahh/Github/wsx/.worktrees/phase-10`, after the orchestrator's root-pin guard (`gsd-root-pin.sh`, exit 0 each time). Normal hooks ran (gitleaks: no leaks).

## Accomplishments

- `check::unclassified_additions`: the `Added` paths that no built-in covers, no `only` entry covers and `Model::is_shared` does not cover, in diff order. `evaluate` builds every `UndeclaredAdded` problem from it, and `undeclared()` now judges only modified, retyped and deleted changes.
- Gate A in `cut::run`, right after `Report::new` and before `sweep_leftovers`: `repo.tree_diff(&model.integration.tip, &model.workspace_tip)`, then `unclassified_additions`. A non-empty result returns `Refusal::UnclassifiedPath { paths, behind }` with `fetched: false` and `base: null`. There is no override. The module's read/write order doc lists it as step 4.
- The message: `the workspace branch adds paths no .wsx.conf entry classifies: P, P; declare each as only <path> to keep it personal or shared <path> to publish it`. Paths are C-quoted and joined with `, ` like the dirty-source list. When `behind` is set it adds `; the workspace branch is behind refs/remotes/origin/develop: run wsx sync first`. JSON `refusal.paths` holds the refused paths.
- Harness: `cut_config()` and `no_gsd_cut_config()` in cut.rs, and `cut_repo_config()` and `cut_contract()` in contract.rs, are the only cut fixture configs. The presets in fixture.rs are unchanged.

## Task Commits

1. **Task 1 (tracer): an unclassified workspace addition refuses the cut before any fetch**
   - RED `551661d` test(10-04): pin Gate A refusing before the fetch
   - GREEN `0bee8ee` feat(10-04): refuse an unclassified workspace path first
2. **Task 2: Gate A JSON and sync hint; every cut fixture declares shared src**
   - RED `05675f7` test(10-04): pin Gate A JSON and the sync hint
   - GREEN `f3a8a13` feat(10-04): name wsx sync when the workspace is behind
   - Fixtures `30428a9` test(10-04): declare shared src in every cut fixture

**Plan metadata:** the docs(10-04) commit that carries this file.

## TDD Gate Compliance

| Task | RED | GREEN | REFACTOR |
|------|-----|-------|----------|
| 1 | `551661d` | `0bee8ee` (descends from RED) | none needed |
| 2 | `05675f7` | `f3a8a13` (descends from RED) | none needed |

**RED 1:** target `cut::undeclared_workspace_path_refuses_first::rust` (tests/harness/cut.rs). Evidence: `target/gsd/10-04-red-evidence.json`. Classifier verdict: `RED_EVIDENCE_OK`. Nextest exited 100. The subject failed on its outcome: exit 0 where 1 was expected; `refs/remotes/origin/develop` moved to `feat: add d` where unchanged was expected, so the fetch ran; `feature/topic-pr` and its record were created; there were 2 new commits; and stderr had no unclassified-path line. Semantic assessment: the fixture built and the target ran, and it failed on the planned behavior (Phase 9 cut has no Gate A). There was no compile, fixture, setup or timeout fault. The scenario's oracle side passed before RED, which confirms the recorded oracle outcome.

**RED 2:** target `contract::cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref` (tests/harness/contract.rs). Evidence: `target/gsd/10-04-red-evidence-2.json`. Verdict: `RED_EVIDENCE_OK`. Nextest exited 100. The exit-1, `unclassified_path` and `paths == ["README.md"]` assertions passed. The test then failed at contract.rs:108, `line.ends_with("run wsx sync first")`, because the line was Task 1's message with no hint. Semantic assessment: this is the planned assertion, and the fixture and cut behaved as designed.

**Mutation (move-after-fetch), killed:** Gate A's block was moved to just after the `let base = ...` fetch. `cut::undeclared_workspace_path_refuses_first::rust` then exited 100 with `the tip of refs/remotes/origin/develop: expected unchanged (commit "chore: initial commit"), got commit "feat: add d"`, plus one unexpected new commit (`feat: add d`). The log is `target/gsd/10-04-mutation1.log`. After restoring from the backup, the test exited 0.

`contract::cut_refuses_an_unclassified_workspace_path_before_fetching` is a regression pin on Task 1's GREEN, as the plan intends. It passed when written (exit 0), so it has no RED of its own.

## Verify Gates

- `test "$(gsd_run check tdd-red-evidence target/gsd/10-04-red-evidence.json --raw --pick verdict)" = RED_EVIDENCE_OK` exited 0. It was re-run at the tracer feedback gate after `0bee8ee`.
- Task 1 loop, one test per command: `cut::undeclared_workspace_path_refuses_first::rust`, `check::tests::unclassified_additions_skip_personal_only_and_shared`, `check::shared_covers_a_workspace_addition::rust`, `check::stale_only::rust`. Exit 0, run before the GREEN commit and again on the committed tree at the tracer gate. That gate ran interactive, `end-of-phase`, automated-only, logged as "Tracer verified end-to-end — expanding".
- `test "$(gsd_run check tdd-red-evidence target/gsd/10-04-red-evidence-2.json --raw --pick verdict)" = RED_EVIDENCE_OK` exited 0.
- Task 2 loop, one test per command: `contract::cut_refuses_an_unclassified_workspace_path_before_fetching`, `contract::cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref`, `cut::conflict_leaves_partial_pr_branch::rust`, `cut::merge_driver_resolves::rust`, `cut::self_test::rust`, `cut::fork_layout::rust`, `contract::every_command_output_matches_its_schema`. Exit 0.
- `scripts/check.sh test -E 'test(/cut/)'`: 194 run, 194 passed after the re-pin. Before it, 192 passed and the 2 failures were exactly the two hash pins.
- `scripts/check.sh all > target/gsd/10-04-all.log` exited 0. The last line is `==> check.sh: all OK`, and nextest reported `1735 tests run: 1735 passed, 28 skipped`. This ran on the tree committed as `30428a9`, with no edit between the run and the commit.
- Acceptance: `grep -v '^\s*//' tests/harness/cut.rs | grep -c 'RepoConfig::devflow()'` printed `1`, the one inside `cut_config`. `git diff --exit-code 3d44882 -- tests/harness/fixture.rs` exited 0. `git diff --exit-code 3d44882 -- docs/json/cut.v2.schema.json bin/wsx tests/sandbox.sh tests/oracle` exited 0. In src/cut/mod.rs the `unclassified_additions` call (line 316) comes before the `sweep_leftovers` call (line 326). In src/check/mod.rs, `UndeclaredAdded` is built only from `unclassified_additions` (line 237).

## Re-pinned hashes

The seed manifest now carries `shared src`, so the workspace seed commit and every commit branched from it got new ids:

| Scenario | Old | New |
|----------|-----|-----|
| `cut::conflict_leaves_partial_pr_branch` rust_stderr | `c41b033ed752d01763864f81a33711e7be32af6d` (`could not apply c41b033`) | `81d1cace44cd90b647ab1c5eebfe720607ed2577` (`could not apply 81d1cac`) |
| `cut::merge_driver_resolves` rust_stderr | `392ff83ab058690b07aa49e34c5260f3810e865c` (`could not apply 392ff83`) | `44aec140c9935676bd10906a8a4451fdbf79a0c9` (`could not apply 44aec14`) |

No `oracle_stderr` hash moved. No test needed a shared entry for a root other than `src`, and no refusing test was changed.

## Files Created/Modified

- `src/check/mod.rs`: `unclassified_additions`, `evaluate` routed through it, `undeclared()` limited to non-additions, and the unit test.
- `src/cut/mod.rs`: `Refusal::UnclassifiedPath { paths, behind }`, kind `unclassified_path`, Gate A before the sweep, and the module order doc.
- `src/cut/report.rs`: the Gate A message with the optional sync hint, and JSON `paths`.
- `tests/harness/cut.rs`: `TOOLS_FILE`, `workspace_adds_tools_before_topic`, `topic_cut_in`, the scenario `undeclared_workspace_path_refuses_first` with its counterpart control, `cut_config`, `no_gsd_cut_config`, and the two re-pinned hashes.
- `tests/harness/contract.rs`: `cut_repo_config`, `cut_contract`, the two Gate A tests, and every cut contract built on `cut_contract` / `cut_repo_config`.

## Decisions Made

- Gate A sits before `sweep_leftovers`, as the plan says, so a refusal also leaves leftover cut worktrees alone (`leftovers_removed` 0). The next cut that passes Gate A sweeps them.
- `behind` uses `.unwrap_or(false)`, as the plan states. A failed ancestry read therefore shows the sync hint. This differs from `wsx check`'s `integration_merged`, which uses `unwrap_or(true)` and adds no hint on a failed read. Both are guidance only.
- `base_ref` appears in the hint as the full ref (`refs/remotes/origin/develop`), the value `Report::base_ref` holds.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Harness rule] The counterpart control is `fixed:`, not rust_only**
- **Found during:** Task 1 RED
- **Issue:** The plan describes the control as "(Role::Counterpart, rust_only)". The harness registers a scenario as Oracle or RustOnly as a whole, and `kind_rule` rejects an Oracle-kind case with `OracleSide::NotImplemented` (`OracleKindWithoutOracleSide`). The main case's oracle side can run, and the plan asks for `fixed:` there, so the scenario is Oracle-kind.
- **Fix:** The control is `topic_upstream_fixed(...)`: wsx's expected cut, and the oracle recorded doing the same plus tracking `origin/develop`. Both oracle sides pass (`cut::undeclared_workspace_path_refuses_first::oracle`, exit 0).
- **Files modified:** tests/harness/cut.rs
- **Committed in:** 551661d

**2. [Interpretation] The unit test makes `.planning/x` a built-in through the worktree directory**
- **Found during:** Task 1 GREEN
- **Issue:** The plan lists `.planning/x (built-in)`. In `Model`, the built-ins are `.wsx.conf` and the worktree directory. Devflow's `.planning` is an `only` entry, not a built-in.
- **Fix:** The unit test's model uses worktree directory `.planning`, so `.planning/x` is a built-in as the plan describes. `notes/x` is still covered by `only notes`, and `src/x` by `shared src`.
- **Committed in:** 0bee8ee

**3. [Rule 2 - Stronger proof] The JSON contract test also proves no fetch ran**
- **Found during:** Task 2 RED
- **Issue:** The test's name says "before fetching", but `fetched: false` alone is self-reported.
- **Fix:** `origin/develop` is advanced on the remote first, and the test asserts that `refs/remotes/origin/develop` is unchanged after the refusal.
- **Committed in:** 05675f7

---

**Total deviations:** 3 (1 harness rule, 1 interpretation, 1 stronger assertion). **Impact on plan:** none on behavior; each keeps the plan's intent.

## Issues Encountered

- **Bisect window (planned):** commits `0bee8ee` to `f3a8a13` leave 7 Phase 9 cases red. Gate A refuses their workspace `src` additions until fixture commit `30428a9` declares `shared src`. A wide run at `0bee8ee` showed `cut::unscoped_after_update::rust` and 6 contract cut tests failing (`cut_with_scope_takes_commits_made_on_the_workspace_branch`, `cut_skips_a_merge_of_the_workspace_branch`, `unscoped_cut_after_land_suggests_scope`, `cut_with_scope_matching_nothing_refuses`, `scoped_cut_names_a_refused_merge_in_the_workspace_history`, `scoped_cut_skips_sync_and_land_merges_in_the_workspace_history`). All pass at `30428a9`. This window follows from the plan's commit order (RED, GREEN, then fixtures).
- RED evidence lives under the gitignored `target/gsd/` as the plan directs, not tdd.md's `.gsd/tdd-evidence/`.

## Known Stubs

None added. The 10-03 stubs remain: refusal `fix` stays null for every kind, `unclassified_path` included, and the message carries the fix (WINDOWS.md entries 7 and 8).

## Threat Flags

None. T-10-10 (Gate A before fetch or replay, fail closed with no shared entry), T-10-11 (one function for both callers, plus a unit test), T-10-12 (sync hint when behind) and T-10-SC (no dependency change) are mitigated as registered.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- Ready for 10-05 (Gate B). Every cut fixture declares `shared src` through `cut_config()` / `cut_repo_config()`, so Gate B's authorization rule has a declared root to read.
- Graphify: `graphify update .` exited 0 and reported no scanned file differing from the last build.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*

## Self-Check: PASSED

- FOUND: src/check/mod.rs, src/cut/mod.rs, src/cut/report.rs, tests/harness/cut.rs, tests/harness/contract.rs
- FOUND commits (ancestors of HEAD): 551661d, 0bee8ee, 05675f7, f3a8a13, 30428a9
- `gsd_run check evaluation-scope --plan 10-04 --commits-only --raw`: status resolved, the five commits above
