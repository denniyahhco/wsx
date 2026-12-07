---
phase: 07-workspace-sync
plan: 08
subsystem: sync
tags: [sync, local-integration, stale, diverged, fetch-failure, if-01, tracer, tdd]
status: complete

requires: ["07-07"]
provides:
  - "sync::report local_line: StaleCheckedOut line `wsx sync: local B is stale: it is checked out in P, so wsx did not fast-forward it to I` and Diverged line `wsx sync: local B has commits I does not, so wsx left it alone; wsx never force-moves a branch`; neither changes the exit"
  - "Harness: DEVELOP_CHECKOUT, STALE_WSX, FETCH_FAILED_WSX, FETCH_FAILS_EXIT, NO_SUCH_REMOTE_WSX, REMOTE_GONE_EXIT; fixture steps develop_checkout_then_advance (pub), advance_upstream_then_break_its_url"
  - "Scenarios: sync::stale_checked_out_integration (Parity), sync::base_remote_removed (Regression, recorded oracle 128); sync::fork_layout enabled, counterpart revised to exit 6 (Regression, recorded oracle 128)"
  - "Contract case stale_checked_out: local_integration[0] stale_checked_out with a worktree ending /.worktrees/develop"
affects: [07-09, 07-11]

estimate:
  tokens: 45000
  tasks: 3
actuals:
  tokens: 4648
  tasks: 3
  commits: 5
plan_head_before: 920d526dac3613d9a3073135d1bab2573e6b4910
plan_head_after: 48981f5df05ee1d4c1417ffdd2516647fcafd796

tech-stack:
  added: []
  patterns:
    - "The stale and diverged lines follow the fast-forward line's rule: printed when sync did not refuse, or refused a merge it tried"

key-files:
  created: []
  modified:
    - src/sync/report.rs
    - src/sync/mod.rs
    - tests/harness/sync.rs
    - tests/harness/contract.rs

key-decisions:
  - "local_line matches every LocalStatus explicitly (UpToDate prints nothing), so a new status cannot fall through silently"

requirements-completed: []

coverage:
    human_judgment: false

duration: 30min
completed: 2026-12-06
---

# Phase 7 Plan 08: Stale and diverged local integration, fetch failure Summary

A local integration branch checked out in another worktree is left alone and named on stderr with that worktree's path, and in JSON as `stale_checked_out` with the path; one with its own commits is left alone with a warning. A base remote whose URL is broken is exit 6 with nothing changed, and a `wsx.baseRemote` naming a removed remote is exit 4 before any fetch. Every sync scenario now runs on both sides.

## Accomplishments

- **Task 1 (tracer):** `sync::stale_checked_out_integration` is Parity with the oracle, which skips the checked-out `develop` silently, and pins wsx's stale line via `STALE_WSX`. `checked_out_local_at_the_tip_is_up_to_date` is the opposite case: develop checked out elsewhere but already at the fetched tip reports `UpToDate` and no "is stale" line. Tracer gate (auto): Task 1's whole verify list re-ran after GREEN and passed.
- **Task 2:** `diverged_local_integration_is_left_alone` passes (develop with its own commit stays put, status `Diverged`, outcome `Merged`); `diverged_local_is_warned` pins the whole warning line.
- **Task 3:** fork_layout's subject gains `.rust_refs(record_at("upstream"))`; its counterpart points `upstream` at `<root>/remotes/missing.git` and expects exit 6 with nothing changed against the oracle's recorded 128. `base_remote_removed` expects exit 4 against the oracle's 128. `registry::every_scenario_is_well_formed` passed without needing a control for `base_remote_removed`.
- SC4 is read as D-17 reads it (Parity scenario pinning the stale line plus the contract JSON case); ROADMAP.md was not edited.

## TDD Evidence

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::stale_checked_out_integration::rust)'` exited 100 with exactly one difference, the action's stderr (Field::Stderr): expected to contain the stale line, got only the first-sync line. Refs, commits, files and checkouts matched. `gsd_run check tdd-red-evidence target/gsd/07-08-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. At RED, `stale_local_names_its_worktree` also failed (exit 100); the oracle side, the at-tip test and both contract tests passed, as expected since the status and JSON existed since 07-03.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=sync::report::tests::diverged_local_is_warned)'` exited 100 (`left: []`, the warning missing). `target/gsd/07-08-red-evidence-2.json` printed `RED_EVIDENCE_OK`. `diverged_local_integration_is_left_alone` passed at RED, as the plan expects (the status has been computed since 07-03).
- **Negative controls:** the contract case's status assertion, changed to a wrong value, failed the schema test with `left: "stale_checked_out"`; `FETCH_FAILED_WSX` with `exited 129` failed `sync::fork_layout::rust` on the counterpart's stderr. Both were restored before commit.

## Oracle observation

All oracle sides passed as the plan states, one run each: the oracle merges with develop left alone and no stale line (`stale_checked_out_integration::oracle`), and exits 128 for both the broken URL (stderr containing `' does not appear to be a git repository`) and the removed remote. wsx's observed fetch-failure line matched the planned `FETCH_FAILED_WSX` bytes exactly, so no rendering adjustment was needed.

## Task Commits

1. **Task 1 RED:** `5837f2c` test(07-08): pin the stale report of a checked-out integration branch
2. **Task 1 GREEN:** `6412380` feat(07-08): report a stale local integration branch with its worktree
3. **Task 2 RED:** `3a8c89d` test(07-08): pin the diverged-branch warning
4. **Task 2 GREEN:** `12012f9` feat(07-08): warn about a diverged local integration branch
5. **Task 3:** `48981f5` test(07-08): enable fork_layout under IF-01 and pin a removed base remote

Gate: `scripts/check.sh all` exited 0 after each GREEN commit and after Task 3; the last line of `target/gsd/07-08-all.log` is `==> check.sh: all OK`. The scans for `Rust side not enabled` and `observed to exit with` in tests/harness/sync.rs find nothing, `fn base_remote_removed` appears once, and the folded todo `2026-10-26-replace-oracle-observed-exit-128-under-if-01.md` stays pending: its sync half is closed here, its `cut::fork_layout` half belongs to phase 9.

## Deviations from Plan

**1. [Rule 1 - Bug] Task 1 RED commit left one harness constant unformatted**
- **Found during:** Task 1 GREEN gate
- **Issue:** the RED commit was gated on `cargo fmt` and clippy, but `cargo fmt` does not reach tests/harness; `scripts/check.sh fmt` (rustfmt on every tracked .rs file) flagged `STALE_WSX`'s line length.
- **Fix:** rustfmt on the harness file, folded into the GREEN commit `6412380` (its message says so). Later RED commits were gated on `scripts/check.sh fmt`.

## Self-Check: PASSED

- All four modified files exist; commits 5837f2c, 6412380, 3a8c89d, 12012f9, 48981f5 are ancestors of HEAD.
