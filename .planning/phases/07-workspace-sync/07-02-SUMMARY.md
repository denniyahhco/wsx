---
phase: 07-workspace-sync
plan: 02
subsystem: git
tags: [sync, fetch, merge, worktree, spawn, tdd]
status: complete

requires: []
provides:
  - "git::WorktreeEntry { path, branch, prunable } and Repo::worktree_list (one worktree list --porcelain -z child)"
  - "Repo::fetch_branch: fetch --porcelain --verbose --no-tags --refmap= --end-of-options <remote> +refs/heads/<branch>:<tracking>, GIT_TERMINAL_PROMPT=0, FETCH_DEADLINE 120 s, returns the id from this fetch's porcelain line"
  - "Repo::is_ancestor (merge-base --is-ancestor, grafts and shallow file off; 128 is GitFailed)"
  - "Repo::update_ref (update-ref --no-deref -m <reason> <name> <new> <old|empty>)"
  - "Repo::merge_in (MERGE_ARGS, -m, tip hex; branch.<w>.mergeOptions emptied through GIT_CONFIG_COUNT and GIT_CONFIG_PARAMETERS; MERGE_DEADLINE 600 s)"
  - "Git::run_output_within (run_without_vars delegates to it) and Git::inherited_var"
affects: [07-03, 07-04, 07-05, 07-07, 07-08, 07-11]

actuals:
  tokens: 18400
  tasks: 3
  commits: 6
plan_head_before: bb1ac0a3f827c832314ef5e05fc084c4a1cc9c83
plan_head_after: 7c42a02ad3fd02106470f8cb5cab0c98b56bbe9e

tech-stack:
  added: []
  patterns:
    - "A child's environment override is read from the child `command()` builds (Git::inherited_var), so it cannot disagree with the sibling scrub"
    - "Control argvs in tests are derived from the production const (FETCH_ARGS minus NO_REFMAP), so the pinned flag literal appears once"

key-files:
  created:
    - src/git/worktrees.rs
    - src/git/merge.rs
  modified:
    - src/git/mod.rs
    - src/git/spawn.rs
    - src/git/range.rs
    - src/git/testing.rs

key-decisions:
  - "Git::inherited_var reads the inherited GIT_CONFIG_COUNT / GIT_CONFIG_PARAMETERS from the built child command, so a sibling target (scrubbed) yields none and the override starts at entry 0"
  - "parse_fetch_porcelain reads the flag as the line's first byte followed by a space (a fast-forward line starts with two spaces), allowlist space, +, *, ="
  - "fetch_turns_terminal_prompts_off sets GIT_TERMINAL_PROMPT=1 in the snapshot, since the scratch environment already sets 0 and would pass without wsx's override"

requirements-completed: []

coverage:
  - id: D1
    description: "The git children sync needs run end to end on a scratch clone: holder found, tip fetched and returned, ancestry read through git with grafts off, ref moved with --no-deref, two-parent merge by id"
    requirement: "WSYNC-01"
    verification:
      - kind: unit
        ref: "git::merge::tests::children_merge_a_fetched_tip_into_its_holder, is_ancestor_reports_a_bad_object_as_an_error, is_ancestor_ignores_grafts, update_ref_never_moves_the_target_of_a_symbolic_ref, git::worktrees::tests::worktree_list_finds_the_branch_of_each_worktree"
        status: pass
    human_judgment: false
  - id: D2
    description: "The fetch lands only in the tracking ref (single-branch clone, force push, no tag, no branch via configured refspec), returns the tip it wrote, never prompts, and wsx returns at its deadline"
    requirement: "WSYNC-03"
    verification:
      - kind: unit
        ref: "git::merge::tests::fetch_* and parse_fetch_porcelain_refuses_a_missing_or_doubled_line; git::spawn::tests::run_output_within_*"
        status: pass
    human_judgment: false
  - id: D3
    description: "The merge is exact under merge.log, merge.ff=only, mergeOptions (--squash, -s ours), pull.twohead=ours and inherited GIT_CONFIG_PARAMETERS, and a hook's GIT_DIR does not redirect a sibling merge"
    requirement: "WSYNC-04"
    verification:
      - kind: unit
        ref: "git::merge::tests::merge_* and config_parameter_entry_is_read_back_by_git"
        status: pass
    human_judgment: false

duration: 35min
completed: 2026-12-06
---

# Phase 7 Plan 02: Sync's git children Summary

The fetch, ancestry, ref-update and merge children sync is built from, each measured against git 2.56.1 on scratch repositories with a negative control wherever config or environment could change the result.

## Commits

1. **Task 1: sync's git children end to end** (tracer): RED `d74eab6`, GREEN `fee3c53`
2. **Task 2: fetch refspec, prompt and deadline**: RED `c2b3ba7`, GREEN `2bfe4f8`
3. **Task 3: merge exact under hostile config and a leaked hook environment**: RED `9f7292f`, GREEN `7c42a02`

## TDD Gate Compliance

- **Task 1 RED:** `scripts/check.sh test -E 'test(=git::merge::tests::children_merge_a_fetched_tip_into_its_holder)'` exit 100; nextest JUnit `target/nextest/default/junit.xml`; `gsd_run check tdd-red-evidence target/gsd/07-02-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Semantic assessment: the target failed on its first planned assertion, `no worktree holds workspace/dev in []`, because worktree_list was a stub returning no entries. Not a build, fixture or discovery fault.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=git::merge::tests::fetch_creates_the_tracking_ref_in_a_single_branch_clone)'` exit 100; `target/gsd/07-02-red-evidence-2.json` gave `RED_EVIDENCE_OK`. Semantic assessment: it failed on the absent ref (`the fetch left no ref refs/remotes/origin/develop`), because Task 1's `fetch origin develop` writes no tracking ref in a single-branch clone.
- **Task 3 RED:** `scripts/check.sh test -E 'test(=git::merge::tests::merge_message_is_exact_under_merge_log)'` exit 100; `target/gsd/07-02-red-evidence-3.json` gave `RED_EVIDENCE_OK`. Semantic assessment: it failed on the message, which carried git's merge.log shortlog (`* commit '<tip>':\n  commit 2`), because Task 1's argv had no `--no-log`.
- **Review round 3 M3 regression proof:** at the Task 3 RED commit, `merge_keeps_the_integration_changes_under_inherited_config_parameters` failed on src/x.txt holding `"base\n"`, the workspace's content (the inherited `-s ours` won), against the expected `"develop\n"`.
- Every GREEN was followed by `scripts/check.sh all` exit 0; the last log, `target/gsd/07-02-all.log`, ends `==> check.sh: all OK`.
- Tracer gate (auto mode): Task 1's verify loop re-run end to end passed before Task 2 began.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Discovering suites listed in src/git/testing.rs**
- **Found during:** Task 1
- **Issue:** `discovering_suites_are_the_modules_that_rerun_scrubbed` requires every module whose tests call `rerun_scrubbed()` to be in `DISCOVERING_SUITES`; the new merge and worktree tests discover a repository.
- **Fix:** added `git::merge::tests::` and `git::worktrees::tests::` (file not in the plan's list).
- **Commit:** d74eab6

**2. [Rule 3 - Blocking] Two spawn.rs helpers the contract did not name**
- **Found during:** Tasks 2 and 3
- **Issue:** `run_output_within_sets_vars_on_the_child_only` needs the built child to inspect with `command_env`, and merge.rs cannot read `Git`'s private snapshot to learn the inherited GIT_CONFIG_COUNT / GIT_CONFIG_PARAMETERS.
- **Fix:** private `Git::command_within` (the builder `run_output_within` uses) and `pub(super) Git::inherited_var`, which reads the variable off the child `command()` builds, so it matches the sibling scrub exactly. Task 3 therefore also touched spawn.rs.
- **Commits:** d74eab6 (command_within, with run_output_within), 7c42a02 (inherited_var)

**3. [Rule 1 - Test bug] fetch_turns_terminal_prompts_off passed without wsx's override**
- **Found during:** Task 2 RED
- **Issue:** the scratch environment already sets `GIT_TERMINAL_PROMPT=0`, so the test passed against Task 1's fetch.
- **Fix:** the test's snapshot sets `GIT_TERMINAL_PROMPT=1`; it then failed at RED and passes at GREEN.
- **Commit:** c2b3ba7

**4. [Rule 1 - Bug] porcelain flag position**
- **Found during:** Task 2 GREEN
- **Issue:** a first parser split each line on spaces, which misreads a fast-forward line (flag is a space, so the line starts with two spaces).
- **Fix:** the flag is the line's first byte, then a required space; the parse test's cases cover each allowed flag.
- **Commit:** 2bfe4f8

### Other notes

- Added `git::worktrees::tests::parse_worktree_list_refuses_malformed_records` for the parser's error paths (not in the plan's list).
- `run_without_vars_still_removes_its_names` checks the child's environment through a fake git's `env` printout rather than `command_env`, which panics on removal entries by design.
- Acceptance `rg -c 'fn parse_fetch_porcelain' src/git/merge.rs` prints 2, because the plan's own test name `parse_fetch_porcelain_refuses_a_missing_or_doubled_line` contains it; `rg -c 'fn parse_fetch_porcelain\('` prints 1. The other counts match: `"--no-deref"`, `"--no-tags"`, `"--refmap="`, `"--strategy=ort"`, both deadlines 1 each; mod.rs expectations 2; `no_history_files()` 1. The fetch control argv is built from `FETCH_ARGS` minus `NO_REFMAP`, and the D-09 oracle list is one space-separated string, so each pinned literal appears once.
- `fetch_creates_no_tag` and `fetch_returns_the_tip_when_already_up_to_date` also passed at the Task 2 RED commit (Task 1's fetch with no destination stored no tag and re-read the ref); their controls still show a plain fetch with the explicit refspec creating the tag.
- RED evidence is under `target/gsd/` as the plan names, not `.gsd/tdd-evidence/`; both are untracked.
- `requirements-completed` is left empty: WSYNC-01/03/04 are covered further by later plans (gsd-core#4944).

## Threat Flags

None: no surface beyond the plan's threat register (T-07-03..06, -28..30, -39..41, -49).

## Self-Check: PASSED
