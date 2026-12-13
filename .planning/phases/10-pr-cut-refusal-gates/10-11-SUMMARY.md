---
phase: 10-pr-cut-refusal-gates
plan: 11
subsystem: cut
tags: [rust, git, pr-cut, fidelity, rename-detection, tdd]
requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-10)
    provides: "Request.allow_incomplete and check 1's allowance, which check 2 must not inherit"
  - phase: 10-pr-cut-refusal-gates (plan 10-09)
    provides: "Gate B's position after the audit, the record::Entry variants check 2 reads picks from"
  - phase: 10-pr-cut-refusal-gates (plan 10-03)
    provides: "cut JSON v2 schema with the unexplained_path kind and refusal.paths"
provides:
  - "Repo::renamed_from_touched(git, from, to, touched) -> Result<Vec<Vec<u8>>, Error> in src/git/replay.rs"
  - "Fidelity check 2 (PRCUT-05, D-07, D-15) after Gate B and before the record: cut::unexplained"
  - "Refusal::UnexplainedPath { paths }, kind unexplained_path, message 'the PR changes paths no replayed commit explains: P, P; nothing was published', JSON refusal.paths"
  - "cut::tests::cut_fixture_with and fidelity_fixture (base renames a touched and an untouched file)"
affects: [10-12]
actuals:
  tokens: 6000
  tasks: 2
  commits: 3
plan_head_before: 4f8bef5deac9143fd99c8f8d9daf57ea19acfc9b
plan_head_after: 534bd9167cd5ee02a43e941f324d15bc53636cc6
tech-stack:
  added: []
  patterns:
    - "A base-side rename read reuses renames_and_copies' argv family and parse_path_moves; detection flags are on the command line, never from config"
    - "Check 2 takes the selection loop's per-pick changed paths and source parent, so it never re-reads them"
key-files:
  created: []
  modified:
    - src/git/replay.rs
    - src/cut/mod.rs
    - src/cut/report.rs
key-decisions:
  - "Check 2 runs its per-pick rename reads only when a changed path is left over after subtracting touched paths; the result is the same and the common cut spawns no extra git child"
  - "The selection tuple carries each commit's first parent; a root pick contributes no renames"
  - "The synthetic tests use the existing test-only tests::candidate boundary before the audit; no replay-time hook and no runtime injection interface was added"
patterns-established:
  - "A cut-module fidelity test pairs a synthetic refusal with a synthetic passing control on the same fixture"
requirements-completed: ["PRCUT-05"]
coverage:
  - id: D1
    description: "wsx cut refuses with kind unexplained_path, naming each path, when the PR tip changes over the base a non-personal path no replayed commit touched and that is not the base's rename of a touched path; nothing is published and the cut worktree is removed"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::fidelity_refuses_synthetic_unexplained_path"
        status: pass
    human_judgment: false
  - id: D2
    description: "A path the base renamed from a touched file is explained, so an upstream rename of a shared file still cuts (09 D-26)"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::fidelity_passes_a_synthetic_upstream_rename"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_follows_an_upstream_rename_of_a_shared_file"
        status: pass
    human_judgment: false
  - id: D3
    description: "Repo::renamed_from_touched returns only renames whose source was touched, as raw bytes (café.txt as 63 61 66 c3 a9 2e 74 78 74); an untouched rename and a copy explain nothing; diff.renames=false does not change it"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/git/replay.rs#git::replay::tests::renames_from_touched_paths_only"
        status: pass
      - kind: unit
        ref: "src/git/replay.rs#git::replay::tests::renames_ignore_diff_renames_config"
        status: pass
    human_judgment: false
  - id: D4
    description: "Neither --allow-incomplete nor --force gets past check 2: the PR ref, cut record and backup refs keep their pre-run values"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/cut/mod.rs#cut::tests::cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force"
        status: pass
    human_judgment: false
  - id: D5
    description: "The unexplained_path refusal renders through the production JSON payload and human message and validates against docs/json/cut.v2.schema.json"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/cut/report.rs#cut::report::tests::cut_json_names_each_unexplained_path"
        status: pass
    human_judgment: false
  - id: D6
    description: "Check 2 catches a path changed by replay-time side effects (a hook or merge driver altering an untouched path) end to end"
    verification: []
    human_judgment: true
    rationale: "Unverified by design: the operator approved defensive fixture substitution, so no replay-time hook reproduces the original alteration; the production check is exercised only with synthetic candidates at the test-only boundary"
duration: 21min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 11: Fidelity Check 2 Summary

**wsx cut now refuses, with no override, any non-personal path the PR tip changes that no replayed commit touched, unless git's explicit `-M -l0` read from that commit's parent to the base shows the base renamed a touched path to it.**

## Performance

- **Duration:** 21 min
- **Started:** 2026-12-13T23:28:09Z
- **Completed:** 2026-12-13T23:49:00Z
- **Tasks:** 2
- **Files modified:** 3

Working tree: `git rev-parse --show-toplevel` = `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`, `git rev-parse --abbrev-ref HEAD` = `feature/phase-10`. Every commit went through `git -C` on that root after the root-pin guard passed.

## Accomplishments

- Added `Repo::renamed_from_touched` beside `renames_and_copies`. It runs `diff-tree -r -z --no-commit-id --name-status -M -l0 --no-ext-diff --no-textconv --no-relative --ignore-submodules=none FROM TO --` through `self.history_read` and parses the output with the existing `parse_path_moves`. It keeps `rename` entries whose `from` is touched and returns their `to` bytes in diff order. It never passes `-C`, and it adds no new parser or status match.
- Added fidelity check 2 (`cut::unexplained`) after Gate B and before the left-out entries, the `--force` discard list and the record blob. It takes the non-personal paths from `differing_tree_paths(base, tip)`, subtracts the union of each pick's `changed` paths, and then subtracts each pick's `renamed_from_touched(parent, base, changed)`. Anything left refuses as `Refusal::UnexplainedPath`, in diff order.
- Added the human message `the PR changes paths no replayed commit explains: P, P; nothing was published` (paths C-quoted) and the JSON `refusal.paths`.

## Task Commits

1. **Task 1 RED: pin check 2 refusing an unexplained PR path**: `c5049bc` (test)
2. **Task 1 GREEN: refuse PR paths no replayed commit explains**: `38f6ae8` (feat)
3. **Task 2: pin rename provenance and the no-override rule**: `534bd91` (test; these tests pin Task 1's behavior, so mutations stand in for a RED)

**Plan metadata:** see the `docs(10-11)` commit that adds this file.

## TDD Evidence

### RED (Task 1)

- Command: `scripts/check.sh test -E 'test(=cut::tests::fidelity_refuses_synthetic_unexplained_path)'`, nextest exit 100.
- Failure: `assertion left == right failed: left: None, right: Some("unexplained_path")` at `src/cut/mod.rs:1911`. The cut published the synthetic candidate, because no check 2 existed yet.
- Classifier: `gsd_run check tdd-red-evidence target/gsd/10-11-red-evidence.json --raw --pick verdict` printed **`RED_EVIDENCE_OK`**. I re-ran it at the tracer gate after GREEN, and it printed `RED_EVIDENCE_OK` again.
- Semantic assessment: the named target ran alone (1 run, 1 failed). The fixture built, and the paired control `fidelity_passes_a_synthetic_upstream_rename` passed on the same fixture before GREEN. The test failed on its first planned assertion, the refusal kind. It was not a compile, fixture or timeout failure.

### GREEN (Task 1)

These commands all passed, one test per command, each with `1 test run: 1 passed`:
- `cut::tests::fidelity_refuses_synthetic_unexplained_path`
- `contract::cut_follows_an_upstream_rename_of_a_shared_file`
- `git::replay::tests::replay_can_retry_a_shared_rename_without_rename_detection`
- `contract::cut_refuses_a_conflicting_commit_and_creates_nothing`
- `cut::tests::fidelity_passes_a_synthetic_upstream_rename`

`git diff 4f8bef5 -- tests/harness/contract.rs` is empty, so `cut_follows_an_upstream_rename_of_a_shared_file` is unchanged. I also ran the full suite after GREEN: 1805 passed, 27 skipped (`target/gsd/10-11-green-suite.log`).

### Failing controls (mutations; each restored with `git checkout -- <file>` to the committed state, and the tree was clean afterwards)

| # | Mutation | Test | Result |
|---|----------|------|--------|
| 1 | Check-2 predicate disabled (`if false && !paths.is_empty()`) | `cut::tests::fidelity_refuses_synthetic_unexplained_path` | exit 100, `left: None` vs `Some("unexplained_path")` |
| 2 | Skip-renames: the rename reads skipped (`parent.as_ref().filter(\|_\| false)`) | `cut::tests::fidelity_passes_a_synthetic_upstream_rename` | exit 100, refused `renamed` |
| 2 | (same) | `contract::cut_follows_an_upstream_rename_of_a_shared_file` | exit 100, refused `src/renamed.txt` |
| 3 | The from-in-touched filter dropped in `renamed_from_touched` (T-10-33 laundering control) | `git::replay::tests::renames_from_touched_paths_only` | exit 100, also returned `moved.txt` |
| 4 | `--force` skips check 2 (`!request.force && ...`) | `cut::tests::cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force` | exit 100, `left: None` |
| 5 | `--allow-incomplete` skips check 2 (`incomplete_reason.is_none() && ...`) | same | exit 100, `left: None`. This also shows the flag really left gaps out in this test |
| 6 | `-M` removed from the argv | `git::replay::tests::renames_ignore_diff_renames_config` | exit 100, `left: []` |

Mutation 2 is the skip-renames mutation that the acceptance criteria name. Logs are `target/gsd/10-11-mutation*.log`.

A mutation that keeps copy entries would survive, as the plan predicts: without `-C`, git reports `copy.txt` as an addition. The argv check covers the copy case (it has `-M` and `-l0` and no `-C`).

### Task 2 gates

These commands passed, one per command: `git::replay::tests::renames_from_touched_paths_only`, `git::replay::tests::renames_ignore_diff_renames_config`, `cut::report::tests::cut_json_names_each_unexplained_path` and `cut::tests::cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force`.

`renames_from_touched_paths_only` compares against the raw byte constant `[0x63, 0x61, 0x66, 0xc3, 0xa9, 0x2e, 0x74, 0x78, 0x74]` and never decodes a string.

### Final gate

`scripts/check.sh all` exited 0 at `534bd91`. Nextest had 1809 passed and 27 skipped, and the log's last line is `==> check.sh: all OK` (`target/gsd/10-11-all.log`).

## TDD Gate Compliance

RED `c5049bc` (`test(10-11)`) comes before GREEN `38f6ae8` (`feat(10-11)`), and the GREEN commit descends from the RED commit. Task 2 adds tests for behavior that already existed, so its evidence is the mutation table above. No commit left known-failing tests behind, except the RED commit `c5049bc`, by design.

## Files Created/Modified

- `src/git/replay.rs`: `renamed_from_touched`, plus the `base_renames` helper, `CAFE`, and the two rename unit tests.
- `src/cut/mod.rs`: the read-order doc step 14, `Refusal::UnexplainedPath` and its kind, the first parent in the selection tuple, per-pick `touched`, `unexplained`, the check-2 call after Gate B, and these tests: `cut_fixture_with`, `fidelity_fixture`, the refusal test, its control, and the no-override test.
- `src/cut/report.rs`: the `UnexplainedPath` message, its JSON `paths`, and `cut_json_names_each_unexplained_path`.

## Decisions Made

- The rename reads run only when a changed path is left after subtracting the touched paths. The result is the same either way, and an ordinary cut spawns no extra git child per pick.
- The defensive fixture uses the existing test-only `tests::candidate` boundary, which the audit tests already use. I added no replay-time hook and no runtime injection interface.
- The no-override test is a scoped cut (`--scope 7`). `--allow-incomplete` really leaves the `first` and `second` gaps out, and `--force` targets a PR branch with no record. Reaching `unexplained_path` shows the cut got past both check 1 and the preflight.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `audit_passes_a_synthetic_candidate_without_personal_paths` needed a source commit**
- **Found during:** Task 1 GREEN
- **Issue:** that test's synthetic candidate changes `shared.txt`, `notes.md` and `notes-public/café.md`, and no replayed commit touched any of them. Check 2 correctly refused, as specified.
- **Fix:** the test now makes one source commit touching those three paths before the cut. Its assertions are unchanged: the audit passes and the PR ref is the candidate.
- **Files modified:** src/cut/mod.rs
- **Committed in:** 38f6ae8

**2. [Rule 2 - Missing critical] A paired passing control test**
- **Found during:** Task 1 RED
- **Issue:** the plan asks for a control where only a verified upstream rename is present, but it names only the refusal test.
- **Fix:** I added `cut::tests::fidelity_passes_a_synthetic_upstream_rename` on the same fixture and gated it with the named tests.
- **Committed in:** c5049bc

**3. [Rule 3 - Blocking] `fidelity_fixture`'s source subject became `feat(7): edit base` in Task 2**
- **Issue:** the no-override test needs a scoped cut with real check-1 gaps for `--allow-incomplete` to act on.
- **Fix:** I changed the subject. The unscoped tests do not read it, and they still pass.
- **Committed in:** 534bd91

**4. [Rule 2] The porcelain control reuses `parse_path_moves`**
- `renames_ignore_diff_renames_config` reads the porcelain `git diff --name-status -z` output with the same parser, so replay.rs gets no second `-z` parser.

---

**Total deviations:** 4 auto-fixed (2 blocking, 2 missing critical). **Impact on plan:** each one was needed to satisfy the plan's own rules or controls. I weakened no expectation, and there is no scope creep.

## Issues Encountered

- **Unverified:** I did not reproduce the original replay-time path alteration (a hook or merge driver changing an untouched path during replay), and it has no end-to-end coverage. The production check is exercised only through synthetic candidates at the test-only boundary, together with the ordinary CLI controls `contract::cut_follows_an_upstream_rename_of_a_shared_file` and `contract::cut_refuses_a_conflicting_commit_and_creates_nothing`.
- **Unverified (reasoned, not measured):** directory rename detection in merge-ort can place a pick's newly added file under a directory the base renamed. `diff-tree -M` reports no file-level rename for an added path, so check 2 would refuse that cut. This fails closed, which D-15 accepts. 10-12's docs may want to state it beside the similarity-threshold limit.
- `docs/cut.md` does not list `unexplained_path` yet. `cut_doc_names_every_refusal_kind` checks the v1 kinds only. Plan 10-12 owns the docs.
- I made no manual corrections to GSD output.

## User Setup Required

None: no external service configuration is required.

## Next Phase Readiness

- 10-12 should document check 2 in `docs/cut.md`: the `unexplained_path` row, the lack of any override, and the limits (the rename similarity threshold, and the reasoned directory-rename case above).

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*

## Self-Check: PASSED

Every modified file and this SUMMARY exist. Commits c5049bc, 38f6ae8 and 534bd91 are ancestors of HEAD, and `gsd_run check evaluation-scope --plan 10-11 --commits-only` resolves all three.
