---
phase: 12-workspace-initialization
plan: "17"
subsystem: init
tags: [rust, wsx-init, manifest, gix, json-schema, d-31]

requires:
  - phase: 12-workspace-initialization
    provides: "12-16 D-29 manifest comparison and Request::declares, 12-13 merge-first next (D-24), 12-08 idempotent rerun (D-15)"
provides:
  - "--accept-existing-manifest (ACCEPT_EXISTING_MANIFEST_FLAG), a plain boolean init flag, with its usage rules"
  - "Repo::path_added_by: the commit that added a top-level path along first parents, via gix, None at a shallow boundary"
  - "init::Unconfirmed, Report.unconfirmed_manifest and Refusal::ExistingManifestUnconfirmed (kind existing_manifest_unconfirmed)"
  - "init.v1 required member unconfirmed_manifest and refusal kind existing_manifest_unconfirmed (re-pinned in place to 810d3db)"
  - "stderr warning naming the adding commit with the manifest's entries; docs/init.md D-31 text and refusals row"
affects: [12-verification, init, devflow-json-consumers]

actuals:
  tokens: 17318
  tasks: 3
  commits: 6
plan_head_before: 38d25a8efa1655ca7fdd53f43ca1b93173bf6ef4
plan_head_after: 7ae797266a149059d3747b6c0d93ab9d72a6ca85

tech-stack:
  added: []
  patterns:
    - "A flagless rerun on a manifest tip with a missing key is unconfirmed; only the flag or matching declarations let it write keys"
    - "On a manifest tip apply refuses manifest_differs, then existing_manifest_unconfirmed, then an unparsable --manifest line, then config checks"
    - "The adding commit is a gix first-parent walk; a shallow boundary answers None, never an error"

key-files:
  created: []
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/init/mod.rs
    - src/init/apply.rs
    - src/init/report.rs
    - src/git/reads.rs
    - docs/json/init.v1.schema.json
    - docs/init.md
    - tests/harness/init.rs
    - tests/harness/contract.rs
    - tests/cli.rs

key-decisions:
  - "[auto] path_added_by returns None at a shallow clone's boundary instead of failing on the absent parent (reason: otherwise a flagless rerun in a shallow clone exits 6 with a gix not-found error); the warning then says the adding commit is not in this repository"
  - "[auto] The warning names the acceptance command whenever next is another command or none, not only while the integration is unmerged (reason: a conflicting key on a merged tip leaves next null, and D-31 requires the command to be given); the line reads 'accept it with:' there and 'accept it after the merge with:' when unmerged"
  - "[auto] The init.v1 pin was re-pinned in place twice (9c3fbd6 after Task 2, 810d3db after Task 3) since init.v1 is unshipped"
  - "[auto] The workspace_moved holder advice now says to rerun with the same flags, whose declarations match init's own commit; the docs/init.md window paragraph that said a rerun treats that commit's manifest as the workspace's own was corrected the same way"

patterns-established:
  - "unconfirmed_manifest is {commit: <tip>|null} or null on every outcome; Unconfirmed.accept carries the acceptance command for the human warning only"

requirements-completed: [INIT-03]

coverage:
  - id: D1
    description: "A flagless --apply on a manifest tip with a key unset refuses existing_manifest_unconfirmed (exit 1) and writes nothing; with --accept-existing-manifest it is keys_completed, the tip and reflog unchanged, then already_initialized; matching declarations need no flag; the refusal comes before config_conflict"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#flagless_rerun_needs_explicit_acceptance"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#interrupted_apply_completes_missing_keys"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#differing_declarations_on_a_manifest_tip_refuse"
        status: pass
    human_judgment: false
  - id: D2
    description: "Repo::path_added_by follows first parents with gix: modifying commits, re-adds, merges, the root and absent paths; a shallow boundary gives None"
    requirement: INIT-03
    verification:
      - kind: unit
        ref: "src/git/reads.rs#git::reads::tests::path_added_by_follows_first_parents"
        status: pass
      - kind: unit
        ref: "src/git/reads.rs#git::reads::tests::path_added_by_stops_at_a_shallow_boundary"
        status: pass
    human_judgment: false
  - id: D3
    description: "The preview and the refused apply warn on stderr naming the adding commit and listing the entries or that there are none; unconfirmed_manifest in JSON; an unmerged integration keeps the merge as next and the warning ends with the acceptance command; an all-keys-set run has no warning"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#unconfirmed_manifest_names_its_commit"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#unconfirmed_manifest_keeps_the_merge_first"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#existing_manifest_reports_an_unmerged_integration"
        status: pass
    human_judgment: false
  - id: D4
    description: "The flag with --only, --modified, --preset or --manifest, or on a tip without a manifest, is a usage error (exit 2)"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/cli.rs#init_accept_existing_manifest_excludes_declaration_flags"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#accept_flag_without_a_manifest_is_a_usage_error"
        status: pass
    human_judgment: false
  - id: D5
    description: "init.v1 carries unconfirmed_manifest and existing_manifest_unconfirmed; contract cases produce both; the refusals table names the kind"
    requirement: INIT-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#init_doc_names_every_refusal_kind"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#init_schema_rejects_malformed_outcomes"
        status: pass
    human_judgment: false
  - id: D6
    description: "docs/init.md describes D-31 (Running it again, the flag, the refusals row) and the corrected rerun advice in prose a user can follow"
    verification: []
    human_judgment: true
    rationale: "The tests pin the refusal row and the kind enum, not whether the new paragraphs read clearly"

duration: 26min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 17: Explicit Acceptance of an Existing Manifest Summary

**A `wsx init` rerun with no declaration flag, on a workspace tip whose `.wsx.conf` parses while some `wsx.*` key is unset, now warns that this run did not write the manifest, names the commit that added it (a gix first-parent walk) and lists its entries. `--apply` refuses with `existing_manifest_unconfirmed` (exit 1) unless the run passes `--accept-existing-manifest` or gives declarations that match the manifest (D-31).**

## Performance

- **Duration:** 26 min
- **Started:** 2026-12-20T04:42:15Z
- **Completed:** 2026-12-20T05:08:00Z
- **Tasks:** 3
- **Files modified:** 11

## Accomplishments

- `--accept-existing-manifest` is a plain boolean flag in the init spec. `InitMode` carries it into `Request.accept_existing_manifest`. Combining it with `--only`, `--modified`, `--preset` or `--manifest` is a usage error before any repository read. Giving it on a tip with no `.wsx.conf` is a `UsageProblem`. Both exit 2.
- In the preview's existing-manifest branch, a key in state `write` with `!declares()` and no flag sets `Report.unconfirmed_manifest`. The outcome is unchanged: `keys_missing`, or `not_ready` for a conflicting key. For a flagless `keys_missing`, `next` is the apply command plus `--accept-existing-manifest`. 12-13's merge-first assignment is still the last one, so an unmerged integration still names `git merge origin/develop`.
- In apply, `refusal()` returns `ExistingManifestUnconfirmed { commit }` right after `manifest_differs` and before the config checks. The message says nothing was written and that resuming needs the original declaration flags or the flag. `refusal.commit` names the adding commit.
- `Repo::path_added_by` walks first parents through gix object reads only. It returns the first commit whose tree has the path while its first parent's tree does not, or the root commit. It returns `None` when the tip lacks the path, or when the walk reaches a shallow boundary with the path still present.
- The human report prints `warning: the workspace tip's .wsx.conf was not written by this run; <commit> added it`, then one line per entry (or `the manifest has no entries`). When `next` is another command, a last line reads `accept it after the merge with: wsx init --apply --accept-existing-manifest`. The refused apply repeats the same lines.
- init.v1 gains `$defs/unconfirmed_manifest`, a required `unconfirmed_manifest` member, and the kind `existing_manifest_unconfirmed`. It was re-pinned in place to `810d3db`. Three contract cases cover the new outputs: `keys_missing_unconfirmed`, `refused_existing_manifest_unconfirmed` and `keys_completed_accepted`.
- docs/init.md: the flag in "What it does", two D-31 paragraphs in "Running it again", the refusals row, the updated `hook_changed_commit` and `workspace_moved` fix texts, and the corrected holder-window recovery sentence (12-16's hand-off).

## Task Commits

1. **Task 1 RED:** `9371ab0` test(12-17): add failing test for a flagless rerun's acceptance
2. **Task 1 GREEN:** `638dc39` feat(12-17): refuse a flagless key write on an unconfirmed manifest
3. **Task 2 RED:** `7b7b6a4` test(12-17): add failing tests naming the manifest's adding commit
4. **Task 2 GREEN:** `f309927` feat(12-17): name the manifest's adding commit and list its entries
5. **Task 3 RED:** `e0f02a7` test(12-17): add failing tests for the acceptance flag's usage rules
6. **Task 3 GREEN:** `7ae7972` feat(12-17): document D-31 and refuse the flag's misuses

**Plan metadata:** recorded in the docs(12-17) commits that follow this SUMMARY.

## TDD Evidence

- **RED, Task 1:** `scripts/check.sh test -E 'test(=init::flagless_rerun_needs_explicit_acceptance)'` exited 100. The flagless apply exited `Some(0)` (it wrote the key) where the test expects `Some(1)`, at tests/harness/init.rs:2110. `.gsd/tdd-evidence/12-17/task1-red.json` classified as `RED_EVIDENCE_OK` (`target_test_failed`, JUnit). Semantic assessment: valid RED, failing on the planned exit-code assertion, with no build, fixture or setup fault.
- **RED, Task 2:** `init::unconfirmed_manifest_names_its_commit` exited 100. The `unconfirmed_manifest` member was absent (`None` against `Some({"commit": ...})`). `task2-red.json` classified as `RED_EVIDENCE_OK`. `unconfirmed_manifest_keeps_the_merge_first` failed on the same member. `path_added_by_follows_first_parents` failed on its first assertion (`None` against C2) against a compile-only stub that returned `None`.
- **RED, Task 3:** `init_accept_existing_manifest_excludes_declaration_flags` exited 100. `--accept-existing-manifest --only x` got past the parser and exited 3 (not a repository) instead of 2. `task3-red.json` classified as `RED_EVIDENCE_OK`. `accept_flag_without_a_manifest_is_a_usage_error` exited 0 instead of 2. Under `every_command_output_matches_its_schema`, the `refused_existing_manifest_unconfirmed` case failed init.v1 on the refusal-kind enum.
- **Tracer feedback gate:** auto mode was on (`workflow._auto_chain_active: true`). Task 1's four verify commands passed again on the committed tree at `638dc39`, so Tasks 2 and 3 went ahead.
- **GREEN:** I ran each task's verify commands one at a time, and each exited 0. `scripts/check.sh all` exited 0 at `638dc39` (1925 passed), `f309927` (1929 passed) and `7ae7972` (1931 passed, 27 skipped).
- **Accepted control:** in `flagless_rerun_needs_explicit_acceptance`, `--apply --accept-existing-manifest` gives `keys_completed`. It writes `wsx.pushRemote=origin`, leaves `refs/heads/workspace/dev` at the apply's commit with an unchanged reflog, and a second run gives `already_initialized`.
- **Matching-declaration control:** with the key unset again, `HOLDER_ARGS` (`--only notes`, equal to the tip's manifest) gives `keys_completed` with no flag.
- **Mutation controls (run, then reverted):** moving the unconfirmed refusal after the config checks makes `flagless_rerun_needs_explicit_acceptance` fail, with `config_conflict` where it expects `existing_manifest_unconfirmed`. Disabling the shallow check makes `path_added_by_stops_at_a_shallow_boundary` fail with gix's "object could not be found" for the absent parent.
- **Gate compliance:** each `feat(12-17)` commit descends from a `test(12-17)` RED commit (9371ab0 → 638dc39, 7b7b6a4 → f309927, e0f02a7 → 7ae7972). There were no violations. One process note: the Task 2 RED commit holds a stub `path_added_by` returning `Ok(None)`, so the unit test compiles and fails on its assertion rather than on a build failure.

## Files Created/Modified

- `src/cli/commands.rs`: `ACCEPT_EXISTING_MANIFEST_FLAG` added to the init spec's flags
- `src/cli/mod.rs`: `InitMode.accept_existing_manifest`, the dispatch, `Request` wiring, and the exclusivity usage error
- `src/init/mod.rs`: `Request.accept_existing_manifest`, `Unconfirmed`, `Report.unconfirmed_manifest`, `Refusal::ExistingManifestUnconfirmed` (kind, message, commit), the preview's unconfirmed marking, the `next` with the flag, the acceptance command, and the no-manifest usage problem
- `src/init/apply.rs`: `refusal()` checks the unconfirmed manifest after `manifest_differs`
- `src/init/report.rs`: the JSON member, the warning lines, the refusal advice, and the `hook_changed_commit` and `workspace_moved` advice
- `src/git/reads.rs`: `path_added_by` and `commit_has`, plus two unit tests. The dead-code expectation on `commit_id` was dropped because it now has a caller.
- `docs/json/init.v1.schema.json`: `$defs/unconfirmed_manifest`, the required member, and the refusal kind
- `docs/init.md`: the flag, the D-31 rerun text, the refusals row, and the corrected rerun advice
- `tests/harness/init.rs`: four new tests
- `tests/harness/contract.rs`: the init pin, three `init_cases`, and the schema fixture with two unconfirmed controls and three mutations
- `tests/cli.rs`: `init_accept_existing_manifest_excludes_declaration_flags`

## Decisions Made

See `key-decisions` above. The plan's [auto] ordering holds: while the integration is unmerged, `next` names the merge and the acceptance command appears only on the warning's last line. That ordering is pinned by `unconfirmed_manifest_keeps_the_merge_first`, whose control after the merge names the acceptance command. The operator has not confirmed it yet.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] Shallow clones would fail the flagless preview**
- **Found during:** Task 2 (GREEN)
- **Issue:** a first-parent walk reaching a shallow boundary asks gix for a parent the clone does not have. A flagless rerun with a missing key in a shallow clone would then exit 6.
- **Fix:** `path_added_by` returns `None` when the current commit is in `shallow_commits()`. `Unconfirmed.commit` and the schema's `commit` are nullable for this case. The warning then says the adding commit is not in this repository.
- **Files modified:** src/git/reads.rs, src/init/report.rs, docs/json/init.v1.schema.json, docs/init.md
- **Verification:** `path_added_by_stops_at_a_shallow_boundary` passes. Its depth-4 control names the commit, and with the check removed (mutation) the test fails.
- **Committed in:** f309927

**2. [Rule 3 - Blocking] The init.v1 schema fixture lacked the new required member**
- **Found during:** Task 2 (GREEN)
- **Issue:** the hand-built objects in `contract::init_schema_rejects_malformed_outcomes` would fail once `unconfirmed_manifest` was required.
- **Fix:** I added `unconfirmed_manifest: null` to the fixture, an unconfirmed control and a shallow (`commit: null`) control, and three mutations: the member missing, `{}`, and a non-commit id.
- **Files modified:** tests/harness/contract.rs
- **Committed in:** f309927

**3. [Criterion defect] The `fn path_added_by` count**
- **Found during:** Task 2 acceptance
- **Issue:** `grep -v '^\s*//' src/git/reads.rs | grep -c 'fn path_added_by'` expects 1 and prints 3, because the plan's own required test `path_added_by_follows_first_parents`, and the shallow test, also match the pattern.
- **Fix:** none needed. The function is defined once (`grep -c 'fn path_added_by('` prints 1).

**4. [Scope, docs] The acceptance line also covers a merged tip with a conflicting key**
- **Found during:** Task 2 (GREEN)
- **Issue:** the plan stores `Unconfirmed.accept` only while the integration is unmerged. With a conflicting key on a merged tip, `next` is null, so D-31's command would not be given at all.
- **Fix:** `accept` is stored whenever `next` is not the acceptance command itself. The line reads "accept it with:" when the integration is merged and "accept it after the merge with:" when it is not. The JSON is unaffected.
- **Committed in:** f309927

---

**Total deviations:** 4 (1 missing critical, 1 blocking, 1 criterion defect, 1 docs scope)
**Impact on plan:** each was needed for correctness or a green gate, or is a reporting-only widening. No new crate and no new JSON member beyond the plan.

## Issues Encountered

- 12-16's hand-off: docs/init.md's holder-window paragraph said a rerun "treats that commit's manifest as the workspace's own". Under D-31 that is true only for a rerun with the same declaration flags. I corrected the paragraph and the `workspace_moved` advice to say "with the same flags", and pointed to the acceptance flag for a flagless rerun.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- D-31 is implemented. The [auto] ordering (merge first, acceptance on the warning's last line) still needs operator confirmation, which the orchestrator carries.
- 12-18 and 12-19 remain in this phase.

## Self-Check: PASSED

- FOUND: src/cli/commands.rs (`accept-existing-manifest` count 1), src/git/reads.rs (`fn path_added_by(` count 1), src/init/apply.rs (`ExistingManifestUnconfirmed` count 1), docs/json/init.v1.schema.json (`unconfirmed_manifest` 4, `existing_manifest_unconfirmed` 1), docs/init.md (`existing_manifest_unconfirmed` 2, `accept-existing-manifest` 7)
- FOUND commits: 9371ab0, 638dc39, 7b7b6a4, f309927, e0f02a7, 7ae7972
- RED evidence: task1-red.json, task2-red.json, task3-red.json, each `RED_EVIDENCE_OK`

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*
