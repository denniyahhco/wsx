---
phase: 12-workspace-initialization
plan: "02"
subsystem: cli
tags: [rust, init, preview, nextest, tdd]
requires:
  - phase: 12-workspace-initialization
    provides: "12-01's wsx init preview, model::resolve_init and the init.v1 schema"
provides:
  - "init::candidates_message: init's own workspace_candidates text naming wsx init --workspace"
  - "D-03 remote-prefixed --base-ref refusal (usage, exit 2) in init::run"
  - "D-24 merge guidance: next is git merge <base-remote>/<integration> while unmerged"
  - "Human report: hook problems under an information heading, none-remote and empty-proposal lines"
  - "Eight named INIT-01 edge tests"
affects: [12-03, 12-05, 12-06, init]
actuals:
  tokens: 7265
  tasks: 2
  commits: 4
plan_head_before: 79eeed8b1047fccf9519d24788b1d31f2daab039
plan_head_after: eba1bf7f520a618cf84d05c188c7012f5c90544c
tech-stack:
  added: []
  patterns:
    - "A command-specific error message is chosen in its cli runner from the model error variant; the model's Display stays the text every other command prints"
    - "A usage reinterpretation of a resolve error is a best-effort probe: any read failure or unquotable name leaves the original error"
key-files:
  created: []
  modified:
    - src/model/mod.rs
    - src/init/mod.rs
    - src/init/report.rs
    - src/cli/mod.rs
    - src/check/report.rs
    - tests/harness/init.rs
key-decisions:
  - "[auto] The D-03 probe runs only when resolve_init fails with a missing integration and --base-ref was given; a failed probe read or a name no shell word carries leaves the original base_ref_missing error"
  - "[auto] A remote that resolves to nothing prints 'none (not written; name one with <flag>)' without the redundant '(none)' source suffix"
  - "[auto] init renders hook problems with check's own problem_line (now pub(crate)) under 'wsx init: information (does not block init):'"
  - "[auto] The unmerged-integration line reuses report.next as its command and falls back to prose alone when no shell word carries the target"
patterns-established:
  - "init human lines for guidance end with the command to paste, so a test can match the line's tail"
requirements-completed: [INIT-01]
coverage:
  - id: D1
    description: "Each of the four settings reports flag, config, inferred (candidate, chain rung, remote HEAD), default (origin) or none, with the local value kept as configured under a flag"
    requirement: INIT-01
    verification:
      - kind: unit
        ref: "src/model/mod.rs#model::tests::init_settings_report_their_sources"
        status: pass
    human_judgment: false
  - id: D2
    description: "Zero or two workspace candidates stop init with exit 3, kind workspace_candidates and a message naming wsx init --workspace, while wsx check keeps the model's wsx.sourceBranch message"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::two_candidates_need_workspace_flag"
        status: pass
    human_judgment: false
  - id: D3
    description: "--base-ref upstream/develop is a usage error (exit 2) suggesting --base-remote upstream --base-ref develop; a branch literally named upstream/develop is read literally"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::remote_prefixed_base_ref_is_a_usage_error"
        status: pass
    human_judgment: false
  - id: D4
    description: "A missing remote-tracking integration ref fails as base_ref_missing with its documented exit code and init never fetches it back"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::missing_integration_ref_fails_without_fetching"
        status: pass
    human_judgment: false
  - id: D5
    description: "A workspace at the integration tip previews ready with exit 0, no differences and an empty proposal named on its own human line"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::preview_with_no_differences"
        status: pass
    human_judgment: false
  - id: D6
    description: "An unmerged integration makes next a plain git merge origin/develop with the reason in the human report; after the merge the guidance is gone"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::unmerged_integration_names_a_plain_merge"
        status: pass
    human_judgment: false
  - id: D7
    description: "A non-executable tracked hook is listed under hooks and an information heading and never changes a ready preview's outcome or exit"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::hook_problems_do_not_block_a_ready_preview"
        status: pass
    human_judgment: false
  - id: D8
    description: "A remote resolving to nothing shows source none and key state unresolved, is not proposed for writing and does not block readiness"
    requirement: INIT-01
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::unresolved_remote_is_shown_and_not_written"
        status: pass
    human_judgment: false
  - id: D9
    description: "The new human lines (candidates fix, D-03 refusal, merge guidance, information heading, none remote) read clearly to a person"
    verification: []
    human_judgment: true
    rationale: "Wording is judged by a reader; the tests pin only the lines' content"
duration: 19min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 02: init preview edges Summary

**`wsx init` now names its own fix for every ambiguous input: zero or several workspace candidates point at `wsx init --workspace`, a remote-prefixed `--base-ref` is a usage error naming the bare form, an unmerged integration makes the next step a plain `git merge origin/develop`, and hook problems and unresolved remotes are shown as information that never blocks a ready preview.**

## Performance

- **Duration:** 19 min
- **Started:** 2026-12-19T00:07:23Z
- **Completed:** 2026-12-19T00:26:06Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- `run_init` maps `Error::WorkspaceCandidates` to `init::candidates_message`. The message ends with "Name one with:" and a tab-indented `wsx init --workspace <branch>`. The model's `Display` text is unchanged, and `wsx check` still names `git config --local wsx.sourceBranch` (asserted in the test).
- D-03: when the literal integration ref is missing, `init::run` checks the `--base-ref` value. If it splits into a remote the repository defines and a rest whose exact `refs/remotes/R/REST` exists, the result is `UsageProblem` (exit 2): "--base-ref takes a bare branch name: ... use --base-remote R --base-ref REST". All names go through `shell_word`.
- D-24: while `integration_merged` is false, `next` is `git merge <base-remote>/<integration>`, or the bare branch when there is no base remote. It is `None` when no shell word carries the target. The human report adds "has not merged ...; wsx sync cannot run before init, so merge it first: git merge ...".
- D-23: hook problems print under `wsx init: information (does not block init):`. The verdict and `Report::blocks()` ignore them.
- A remote that resolves to nothing prints `none (not written; name one with --base-remote|--push-remote)`. An empty proposal prints `wsx init: proposal: empty manifest (0 bytes)`.
- No new flag, schema field, file or dependency.

## Task Commits

1. **Task 1: Attribute every setting and refuse the ambiguous ones.** RED `9b9aa4c` (test), GREEN `b1366b7` (feat).
2. **Task 2: Empty differences, unmerged integration, hook information and unresolved remotes.** RED `4d78463` (test), GREEN `eba1bf7` (feat).

## TDD Gate Compliance

Every record below got RED_EVIDENCE_OK from `gsd-tools check tdd-red-evidence`. The records are JUnit reports from `target/nextest/default/junit.xml`, and each target ran on a built fixture.

- **Task 1:**
  - `.gsd/tdd-evidence/12-02/task1-red-candidates.json`: `init::two_candidates_need_workspace_flag` exited 3 with kind `workspace_candidates` as planned, then failed on the planned assertion that the message names `wsx init --workspace`. The message was still the model's `git config --local wsx.sourceBranch` text.
  - `.gsd/tdd-evidence/12-02/task1-red-prefixed-base-ref.json`: `init::remote_prefixed_base_ref_is_a_usage_error` expected exit 2 and observed exit 4 (`base_ref_missing`), because init had no prefix probe yet.
  - Two Task 1 tests started green, and neither is claimed as RED:
    - `model::tests::init_settings_report_their_sources`: 12-01 already recorded all five sources. To show the test discriminates, I temporarily changed wsx.baseRef's source to `Inferred`. It failed at "wsx.baseRef" (`source: Inferred` against `Config`), and the change was reverted.
    - `init::missing_integration_ref_fails_without_fetching`: D-04 needs no code. The control is that the bare remote still holds `refs/heads/develop`, so a fetch would bring the deleted ref back. No mutation was run for it.
- **Task 2:** all four tests failed on their planned human-report or `next` assertions while their JSON assertions held:
  - `.gsd/tdd-evidence/12-02/task2-red-no-differences.json`: no empty-proposal line.
  - `.gsd/tdd-evidence/12-02/task2-red-unmerged-merge.json`: `next` was the flag suggestion.
  - `.gsd/tdd-evidence/12-02/task2-red-hook-information.json`: no information heading.
  - `.gsd/tdd-evidence/12-02/task2-red-unresolved-remote.json`: `base remote none (none)`.

## Verification

- Each of the eight `scripts/check.sh test -E 'test(=<name>)'` commands exited 0, run separately at `eba1bf7`.
- `scripts/check.sh all` exited 0 after Task 1 (1860 passed) and after Task 2 (1864 passed, 27 skipped).
- `git diff 79eeed8..HEAD -- src/model/mod.rs` has two hunks: `listed` became `pub(crate)` (line 325), and the new unit test. The `impl fmt::Display for Error` block has no hunk.

## Files Created/Modified

- `src/model/mod.rs`: `listed` is now `pub(crate)`; added `init_settings` and `init_settings_report_their_sources`.
- `src/init/mod.rs`: `candidates_message`, `remote_prefixed_base_ref` (D-03), `merge_command` and the D-24 `next` precedence.
- `src/init/report.rs`: setting lines take their flag; adds the merge guidance line, the information heading for hooks and the empty-proposal line.
- `src/cli/mod.rs`: `run_init` uses init's candidates message.
- `src/check/report.rs`: `problem_line` is now `pub(crate)`.
- `tests/harness/init.rs`: `documented_exit` (reads docs/exit-codes.md), `error_message`, `key_named` and seven harness tests.

## Decisions Made

See `key-decisions` above. Each is `[auto]` (routine and reversible) and is recorded with `state add-decision`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The hook test read the verdict from the wrong stream**
- **Found during:** Task 2 GREEN
- **Issue:** `hook_problems_do_not_block_a_ready_preview` looked for `wsx init: ready:` on stderr, but the sink writes the verdict to stdout.
- **Fix:** The assertion now reads stdout.
- **Files modified:** tests/harness/init.rs
- **Verification:** The test passes, and the full suite passes.
- **Committed in:** eba1bf7

**2. [Rule 3 - Blocking] check's problem renderer reused**
- **Found during:** Task 2 GREEN
- **Issue:** init's information lines needed check's hook problem wording, but the function was private to `check::report`, a file outside the plan's list.
- **Fix:** Made `check::report::problem_line` `pub(crate)`. It is a one-line visibility change with no change in behaviour.
- **Committed in:** eba1bf7

**3. [Rule 1 - Accuracy] Two Task 1 tests started green**
- **Issue:** The plan expected RED from the model unit test or the candidates message. Only the candidates and prefixed base-ref tests went red.
- **Fix:** None needed, because 12-01 had already implemented the sources. The source test's ability to fail was shown with the mutation recorded under TDD Gate Compliance.

---

**Total deviations:** 3 (1 test bug, 1 visibility change, 1 accuracy note).
**Impact on plan:** None changes scope.

## Issues Encountered

- The `base_ref_missing` text still says "wsx.baseRef = upstream/develop" when the value came from `--base-ref`. The text is unchanged because the plan forbids rewriting error text other commands print. For the remote-prefixed case, D-03's usage error now comes first.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

12-03 can make `judge` stricter without breaking these tests: every fixture expected to be `ready` declares exactly its differing top-level paths (`notes`, `.githooks`) or has no differences. `init::run` now has a clear seam where the error-path probe and the `next` precedence sit for later plans.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*

## Self-Check: PASSED

- FOUND: 9b9aa4c, b1366b7, 4d78463, eba1bf7, f578a0b (each an ancestor of HEAD)
- FOUND: src/model/mod.rs, src/init/mod.rs, src/init/report.rs, src/cli/mod.rs, src/check/report.rs, tests/harness/init.rs
- `check evaluation-scope --plan 12-02 --commits-only`: resolved, the plan's commits on this branch
