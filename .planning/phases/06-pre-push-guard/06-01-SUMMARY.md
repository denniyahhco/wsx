---
phase: 06-pre-push-guard
plan: 01
subsystem: guard
tags: [pre-push, git-hook, guard, json-schema, harness]
requires:
  - phase: 05-divergence-check-and-command-contract
    provides: "the command table, the --json/exit-code contract (IF-01), the no-GSD rule (IF-02), model::resolve"
provides:
  - "wsx pre-push <remote> <url> [--json]: the pre-push guard, tip-tree check (GUARD-01 a)"
  - "Repo::push_updates (git's pre-push stdin grammar), Repo::push_urls, Git::run_without_vars"
  - "the workspace-branch exemption bound to the push remote and its saved push URLs (D-09)"
  - "WSX_SKIP=1 bypass and the bypass hint (D-03, GUARD-03)"
  - "docs/json/pre-push.v1.schema.json, pinned"
  - "the real git push --dry-run harness adapter for Action::PrePush"
affects: [06-02, 06-03, 06-04, 06-05, 06-06, phase-11-install-hooks]
actuals:
  tokens: 29820
  tasks: 3
  commits: 5
plan_head_before: 8dc86c354028d73f73b04d3e6e729d1454133ac1
plan_head_after: 15a02fef49e3fce7d2516878ba8d5bff165bf44c
tech-stack:
  added: []
  patterns:
    - "guard read order: model first, stdin only in a configured repository, then per update the exemption, else peel and list the tip tree"
    - "Rust harness side of a pre-push scenario is a real git push --dry-run through a config-based hook wrapper that records wsx's exit code"
key-files:
  created:
    - src/guard/mod.rs
    - src/guard/report.rs
    - src/git/push.rs
    - docs/json/pre-push.v1.schema.json
  modified:
    - src/cli/mod.rs
    - src/cli/commands.rs
    - src/git/config.rs
    - src/git/spawn.rs
    - src/git/mod.rs
    - src/exit.rs
    - tests/harness/rust.rs
    - tests/harness/guard.rs
    - tests/harness/contract.rs
    - tests/cli.rs
key-decisions:
  - "06-01: guard::Report carries push_remote so the cannot-read-push-URLs line can name the remote; it is no JSON member"
  - "06-01: the Rust harness adapter runs one git push --dry-run per action with forced refspecs through a recording wrapper hook; the exit a scenario judges is wsx's recorded one"
  - "06-01: the oracle was recorded passing workspace/dev pushed to upstream (a fork's base remote) and an empty .planning tree, both exit 0 printing nothing; both scenarios are fixed:"
patterns-established:
  - "A pre-push contract case carries its operands, its stdin and its expected exit (CaseInput, JsonCase, json_case_failure)"
requirements-completed: [GUARD-01, GUARD-02, GUARD-03]
coverage:
  - id: D1
    description: "A real git push refuses a pushed tip carrying a personal path and passes a clean branch (tracer)"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::self_test::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::new_branch_without_own_commits::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::two_refs_one_leaking_refuses::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::empty_personal_tree_is_refused::rust"
        status: pass
    human_judgment: false
  - id: D2
    description: "Path names are matched as raw bytes and printed C-quoted (non-ASCII, newline, non-UTF-8)"
    requirement: GUARD-02
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::quoted_non_ascii_name::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::quoted_newline_name::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::quoted_non_utf8_name::rust"
        status: pass
      - kind: unit
        ref: "src/guard/mod.rs#guard::tests::decide_matches_paths_byte_for_byte"
        status: pass
    human_judgment: false
  - id: D3
    description: "The workspace branch passes unchecked only to its push remote at a saved push URL (D-09)"
    requirement: GUARD-01
    verification:
      - kind: integration
        ref: "tests/harness/guard.rs#guard::workspace_branch_ahead_is_exempt::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/guard.rs#guard::workspace_branch_to_the_base_remote_is_checked::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_to_a_second_saved_push_url_is_exempt"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_through_push_instead_of_is_exempt"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_to_a_url_checks_the_workspace_branch"
        status: pass
    human_judgment: false
  - id: D4
    description: "WSX_SKIP=1 (exactly) bypasses the guard in one line; every non-zero run names the bypass"
    requirement: GUARD-03
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_skip_says_so"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_refusal_names_the_bypass"
        status: pass
    human_judgment: false
  - id: D5
    description: "pre-push meets IF-01 and IF-02: v1 schema pinned, every outcome one object, no-GSD run enabled, URL never printed"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::every_command_output_matches_its_schema"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::pre_push_never_prints_the_url"
        status: pass
      - kind: integration
        ref: "tests/harness/registry.rs#registry::every_command_runs_in_a_repo_without_agent_files"
        status: pass
    human_judgment: false
duration: 25min
completed: 2026-11-20
status: complete
---

# Phase 6 Plan 01: Pre-push guard tracer Summary

**`wsx pre-push <remote> <url>` runs as a config-based git hook under a real `git push`, refuses any pushed tip whose tree carries a personal path (C-quoted, byte-exact, empty trees included), exempts the workspace branch only on its push remote at a saved push URL, and honours `WSX_SKIP=1`, with a pinned v1 JSON schema.**

## Performance

- **Duration:** about 25 min
- **Started:** 2026-11-20T11:01:11.187Z
- **Completed:** 2026-11-20T11:26:03Z
- **Tasks:** 3
- **Files modified:** 21

## Accomplishments

- A real `git push --dry-run` through a hook configured by `hook.wsxguard.command` (GIT_CONFIG_COUNT pairs, or local config) runs the built wsx; sixteen guard scenarios now run on the Rust side, all passing.
- The guard reads the model first, stdin only in a configured repository, then per update a delete or workspace exemption, else the peeled tip's tree; tree entries with nothing under them (empty trees) are judged themselves.
- D-09: the exemption needs the exact workspace ref, git's first argument equal to the push remote, and git's second among the saved push URLs (`git remote get-url --push --all` with `GIT_CONFIG_PARAMETERS`/`GIT_CONFIG_COUNT` removed); a URL push and an unsaved URL are checked.
- `WSX_SKIP=1` exactly skips before discovery; every non-zero pre-push run past parsing ends its diagnostics with the bypass hint.
- IF-01: `pre-push.v1.schema.json` covers skipped, not_configured, checked and failure, pinned in `SCHEMA_PINS`; the exhaustive contract tests assert each case's exit and kind; the URL never appears on stdout or stderr.

## TDD Gate Compliance

- **Task 1 RED** (`b9aff09`): `guard::self_test::rust` failed with wsx's exit 2 ("wsx: unknown command pre-push") against the expected 0. `gsd-tools check tdd-red-evidence target/gsd/06-01-red-evidence.json` printed **RED_EVIDENCE_OK** (reason target_test_failed, JUnit report from the run). Semantic assessment: the target ran through the new adapter and failed on the exit-code assertion for the planned behaviour, not on a build, fixture or adapter fault.
- **Task 1 GREEN** (`642b59a`), then the tracer gate: its `<verify>` is automated only and `human_verify_mode` is end-of-phase, so it was re-run (`scripts/check.sh all` exit 0, all named tests passing) and expansion continued.
- **Task 2 RED** (`8c8231f`): `contract::pre_push_skip_says_so` failed on the exit assertion (1 against 0: the guard ran and refused feature/leak). Classifier: **RED_EVIDENCE_OK** (`target/gsd/06-01-red-evidence-2.json`). Semantic assessment: the target failed on its first assertion, the exit code, for the planned reason (no bypass yet).
- **Task 2 GREEN** (`0a382ba`). No REFACTOR commits.

## Task Commits

1. **Task 1: end-to-end refusal through a real git push** - `b9aff09` (test, RED), `642b59a` (feat, GREEN)
2. **Task 2: WSX_SKIP=1 and the bypass hint** - `8c8231f` (test, RED), `0a382ba` (feat, GREEN)
3. **Task 3: enable the remaining guard scenarios, pin pre-push usage errors** - `15a02fe` (test)

## Files Created/Modified

- `src/guard/mod.rs` - Outcome, Report, RefReport, RefStatus, Hit, run, decide, judged_paths, exempt
- `src/guard/report.rs` - human and JSON forms, SKIP_LINE, BYPASS_HINT
- `src/git/push.rs` - PushUpdate and the pre-push stdin grammar (Repo::push_updates)
- `src/git/config.rs` - Repo::push_urls, CONFIG_SCOPED_VARS, four config tests
- `src/git/spawn.rs` - Git::run_without_vars
- `src/cli/mod.rs`, `src/cli/commands.rs` - operands in the grammar and usage, the pre-push entry, run_pre_push
- `src/git/mod.rs`, `src/exit.rs`, `docs/exit-codes.md` - PushInputInvalid, kind push_input_invalid (git_failed)
- `docs/json/pre-push.v1.schema.json`, `docs/json/README.md` - the v1 schema and its row
- `tests/harness/rust.rs` - the real-push adapter and hook wrapper
- `tests/harness/guard.rs` - sixteen Rust-enabled scenarios, five new
- `tests/harness/contract.rs` - CaseInput, JsonCase, json_case_failure, the pre-push contract tests
- `tests/cli.rs` - four pre-push usage tests

## Oracle records (new scenarios)

- `workspace_branch_ahead_is_exempt`: Parity, the oracle exits 0.
- `local_config_hook_runs_the_guard`: Parity, the oracle refuses with its LEAK_REFUSAL.
- `two_refs_one_leaking_refuses`: Parity in both orders, the oracle refuses with LEAK_REFUSAL.
- `workspace_branch_to_the_base_remote_is_checked`: fixed:, the oracle exits 0 printing nothing (its policy skips the workspace branch whatever the remote).
- `empty_personal_tree_is_refused`: fixed:, the oracle exits 0 printing nothing (git log --name-only lists no path for an empty tree).

## Decisions Made

- `guard::Report` gained `push_remote` so the cannot-read line names the remote; not a JSON member, so the schema is unaffected.
- check's exit-3 one-object case carries kind `workspace_candidates` (the plan's rule that a failure case names its kind), a stricter check than kind None.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `Report.push_remote` added**
- **Found during:** Task 1
- **Issue:** the contract's cannot-read line names the push remote, but the contract's Report had no field holding it.
- **Fix:** `pub push_remote: Option<Vec<u8>>` on Report, set from the model.
- **Files modified:** src/guard/mod.rs, src/guard/report.rs
- **Verification:** guard::report::tests::unread_push_urls_are_said
- **Committed in:** 642b59a

**2. [Rule 3 - Blocking] `git::push::tests::` added to DISCOVERING_SUITES**
- **Found during:** Task 1 GREEN gate
- **Issue:** the push module's SHA-256 test calls `rerun_scrubbed()`, and `git::testing::discovering_suites_are_the_modules_that_rerun_scrubbed` requires every such module in the list.
- **Fix:** one list entry in src/git/testing.rs (not in the plan's file list).
- **Verification:** that test and the hook-environment suite run pass under `scripts/check.sh all`.
- **Committed in:** 642b59a

**3. [Rule 3 - Blocking] variant count in `exit::tests::every_git_error_has_its_class`**
- **Issue:** the test pins the number of git::Error variants (20); PushInputInvalid makes 21.
- **Fix:** 21. **Committed in:** 642b59a

**4. [Rule 1 - Bug avoided] `workspace_one_ahead` stages only its file**
- **Issue:** the fixture's `commit` runs `git add --all` in `work`, which would stage the develop worktree nested under `work/.worktrees` once Task 3 adds a develop checkout first.
- **Fix:** `git add -- .planning/ahead.md` and one `git_tick` commit.
- **Committed in:** b9aff09

**5. Hook command quoting.** The wrapper path is single-quoted in the hook command (env pairs and local config alike, through `rust::hook_command`), where the plan wrote it bare; git runs a configured hook command through the shell.

**6. RED evidence location.** Written to `target/gsd/` as the plan says, not the tdd reference's `.gsd/tdd-evidence/`; `target/` is ignored and the classifier accepted both records.

---

**Total deviations:** 4 auto-fixed (3 blocking, 1 bug avoided), 2 recorded choices. **Impact:** no scope added; the JSON schema and every contract name and string are as the plan states.

## Issues Encountered

None. Negative controls run once by hand and reverted: `url_is_saved` always true fails four tests (incl. the second-pushurl and pushInsteadOf contract tests); ignoring the remote in `exempt` fails four; an adapter pushing only the first refspec fails `two_refs_one_leaking_refuses::rust`; dropping every tree in `judged_paths` fails `empty_personal_tree_is_refused::rust` and two unit tests.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Ready for 06-02 (the range check reuses `decide`'s range argument, `judged_paths` and `push_refs`). Until 06-03, a `Repo::discover` refusal in run_pre_push exits with its own class (wsx pre-push outside a repository exits 3).

## Self-Check: PASSED

- FOUND: src/guard/mod.rs, src/guard/report.rs, src/git/push.rs, docs/json/pre-push.v1.schema.json
- FOUND commits on this branch: b9aff09, 642b59a, 8c8231f, 0a382ba, 15a02fe (evaluation-scope resolved 5 plan commits)
- `scripts/check.sh all` exit 0, last line "==> check.sh: all OK" (after Task 3)

---
*Phase: 06-pre-push-guard*
*Completed: 2026-11-20*
