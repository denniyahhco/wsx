---
phase: 10-pr-cut-refusal-gates
plan: 10
subsystem: cut
tags: [rust, git, pr-cut, fidelity, cli, tdd]
requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-09)
    provides: "Fidelity check 1, Refusal::IncompleteCut, record::Entry::Landed, report.landed"
  - phase: 10-pr-cut-refusal-gates (plan 10-08)
    provides: "Action::Cut.allow_incomplete and the harness argv --allow-incomplete REASON"
  - phase: 10-pr-cut-refusal-gates (plan 10-03)
    provides: "cut JSON v2 members left_out and incomplete_reason"
provides:
  - "CLI value flag --allow-incomplete <reason> (ALLOW_INCOMPLETE_FLAG) on wsx cut; Request.allow_incomplete"
  - "A blank (empty or all-ASCII-whitespace) reason is a usage error, exit 2, before the repository is read"
  - "Check 1 leaves gaps out under the flag: report.left_out and report.incomplete_reason, JSON left_out and incomplete_reason"
  - "'wsx cut: left out ID SUBJECT: REASON' per left-out commit (report::left_out_commits)"
  - "incomplete_cut message ends '; pass --allow-incomplete <reason> to cut without them'"
  - "record::Entry::LeftOut, keyword left-out; Record.reason; the reason line right after the optional scope line; encode's reason parameter"
  - "Rust-only scenario cut::allow_incomplete_prints_the_reason with a no-flag control"
affects: [10-11, 10-12]
actuals:
  tokens: 8992
  tasks: 2
  commits: 4
plan_head_before: bf5bf4e9db9b62380f62a5f71a70615d7612f814
plan_head_after: fc6fb6ba01c31a41f0ddc1a7eb943fbd0e4e8b47
tech-stack:
  added: []
  patterns:
    - "A value flag's argument is validated in run_cut before any repository read, as --scope is"
    - "User text on stderr goes through safe_diagnostic with line breaks escaped; in the record it is C-quoted"
key-files:
  created: []
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/cut/mod.rs
    - src/cut/record.rs
    - src/cut/report.rs
    - tests/cli.rs
    - tests/harness/contract.rs
    - tests/harness/cut.rs
key-decisions:
  - "run_cut takes a CutArgs struct and cut_here takes a ready cut::Request, so the fifth cut input does not push either past clippy's argument limit"
  - "Entry::LeftOut has no skipped() word; its stderr line comes from report::left_out_commits, which carries the reason, so no left-out commit is printed twice"
  - "The left-out diagnostic escapes line breaks in the reason as well as terminal controls, so a reason cannot forge a second 'wsx cut:' line"
  - "Left-out entries are appended after Gate B, like landed ones, so Gate B's selected set stays the cut range: --allow-incomplete gets past nothing but check 1"
patterns-established:
  - "A record keyword with a fixed position is guarded by its line number in parse's match arm (scope at 6, reason at 6 + scope present)"
requirements-completed: ["PRCUT-05"]
coverage:
  - id: D1
    description: "wsx cut --scope S --allow-incomplete REASON publishes despite check-1 gaps; JSON left_out lists each gap and incomplete_reason holds the reason; stderr has 'wsx cut: left out ID SUBJECT: REASON' per left-out commit"
    requirement: "PRCUT-05"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_allow_incomplete_reports_the_reason_beside_each_left_out_commit"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::allow_incomplete_prints_the_reason::rust"
        status: pass
    human_judgment: false
  - id: D2
    description: "The cut record stores the reason (C-quoted) right after the optional scope line and marks each gap left-out <id> after the selected entries and before the landed ones; parse accepts reason only at line 6, or line 7 after a scope; older records still parse"
    requirement: "PRCUT-05"
    verification:
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::a_record_with_left_out_commits_parses_back"
        status: pass
      - kind: unit
        ref: "src/cut/record.rs#cut::record::tests::a_written_record_parses_back"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_record_accounts_for_every_source_commit_since_the_fork"
        status: pass
    human_judgment: false
  - id: D3
    description: "An empty or whitespace-only --allow-incomplete reason exits 2 with 'wsx: invalid --allow-incomplete reason' before the repository is read"
    requirement: "PRCUT-05"
    verification:
      - kind: integration
        ref: "tests/cli.rs#cut_with_an_empty_allow_incomplete_reason_exits_with_usage"
        status: pass
      - kind: integration
        ref: "tests/cli.rs#cut_with_a_whitespace_allow_incomplete_reason_exits_with_usage"
        status: pass
    human_judgment: false
  - id: D4
    description: "--allow-incomplete on a cut with no gap is accepted and records and prints nothing for it"
    requirement: "PRCUT-05"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_allow_incomplete_without_a_gap_records_nothing"
        status: pass
    human_judgment: false
  - id: D5
    description: "incomplete_cut names --allow-incomplete as the way past it, and every cut usage pin carries the new flag"
    requirement: "PRCUT-05"
    verification:
      - kind: integration
        ref: "tests/harness/cut.rs#cut::scoped_and_unscoped_commits::rust"
        status: pass
      - kind: integration
        ref: "tests/cli.rs#cut_with_two_names_exits_with_usage"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_with_an_invalid_name_is_a_usage_error_before_the_repository_is_read"
        status: pass
    human_judgment: false
  - id: D6
    description: "Full gate green after the last commit"
    verification:
      - kind: other
        ref: "scripts/check.sh all (exit 0, 1803 passed, 27 skipped, last line ==> check.sh: all OK)"
        status: pass
    human_judgment: false
duration: 26min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 10: --allow-incomplete, the recorded way past fidelity check 1 Summary

**`wsx cut --scope S --allow-incomplete "<reason>"` now publishes a scoped cut that would otherwise refuse as `incomplete_cut`. It prints `wsx cut: left out ID SUBJECT: REASON` for each left-out commit and lists them in JSON `left_out` with `incomplete_reason`. The cut record keeps the C-quoted reason on a `reason` line right after the optional `scope` line and marks each gap `left-out <id>`, so the record still accounts for every source commit. A blank reason exits 2 before the repository is read.**

## Performance

- **Duration:** 26 min
- **Started:** 2026-12-13T22:56:42Z
- **Completed:** 2026-12-13T23:23:10Z
- **Tasks:** 2 (Task 1 a TDD tracer, Task 2 TDD)
- **Files modified:** 8

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- I ran the orchestrator's root-pin guard (`gsd-root-pin.sh`, exit 0) before the first edit and before every commit, together with the HEAD/protected-branch check (`feature/phase-10` is not protected). Every commit went through `git -C /var/home/denniyahh/Github/wsx/.worktrees/phase-10` with normal hooks, and gitleaks found no leaks each time.

## Accomplishments

- **CLI** (`src/cli/commands.rs`, `src/cli/mod.rs`): `ALLOW_INCOMPLETE_FLAG = "--allow-incomplete"`, and the cut spec's `value_flags` are now `[(SCOPE_FLAG, "scope"), (ALLOW_INCOMPLETE_FLAG, "reason")]`. The usage line is `usage: wsx cut [--scope <scope>] [--allow-incomplete <reason>] [--allow-dirty] [--force] [<pr-branch>] [--json]`. `run_cut` refuses an empty or all-ASCII-whitespace reason as `invalid --allow-incomplete reason '<c-quoted>'` (exit 2) before discovery. A reason starting with `-` is still refused by the value-flag parser (`--allow-incomplete takes a value`), the same rule as `--scope` (research Pitfall 6).
- **Check 1** (`src/cut/mod.rs`): when the flag is given, gaps no longer refuse. They become `Entry::LeftOut` after the selected entries and before the landed ones, and they fill `report.left_out`. `report.incomplete_reason` is set only when there is a gap. The audit, Gate B and the rest of the cut still run unchanged.
- **Report** (`src/cut/report.rs`): `left_out_commits` builds one line per left-out commit: the subject through `quoted`, and the reason through `safe_diagnostic` with `\n` escaped. The `incomplete_cut` message ends `; pass --allow-incomplete <reason> to cut without them`. JSON already carried `left_out` and `incomplete_reason`, and they are now filled.
- **Record** (`src/cut/record.rs`): `encode` gets `reason: Option<&[u8]>` and writes `reason <c-quoted>` after the optional scope line. `Entry::LeftOut` is written as `left-out <id>`. `parse` accepts `reason` only at line `6 + scope present` and c-unquotes it. `Record.reason` was added. The version line stays `wsx-cut 1` (D-06: the format never shipped).
- **Harness**: the new `cut::allow_incomplete_prints_the_reason` is `rust_only, rust_enabled`. Its subject expects the record lines `reason fix ships separately`, two picks and `left-out 49181be8…`, plus the stderr line. Its control without the flag refuses with `INCOMPLETE_CUT_STDERR`. That constant was re-pinned, since `cut::scoped_and_unscoped_commits::rust` uses it too.

## Task Commits

1. **Task 1: end-to-end `--allow-incomplete` reporting** (tracer)
   - `75a3361` test(10-10): pin cut --allow-incomplete reporting the reason (RED)
   - `351348e` feat(10-10): let a scoped cut leave out work with a reason (GREEN)
2. **Task 2: record lines and blank-reason usage error**
   - `020b475` test(10-10): pin the reason and left-out record lines (RED)
   - `fc6fb6b` feat(10-10): record why a cut left commits out (GREEN)

**Tests left failing between commits:**
- At `75a3361`, the RED target also changed both `CUT_USAGE` constants. Until `351348e`, `cut_with_two_names_exits_with_usage` and `contract::cut_with_an_invalid_name_is_a_usage_error_before_the_repository_is_read` (and the other tests that match that line) fail.
- At `020b475`, these fail until `fc6fb6b`:
  - `cut::allow_incomplete_prints_the_reason::rust` (the RED target)
  - `cut_with_an_empty_allow_incomplete_reason_exits_with_usage` and `cut_with_a_whitespace_allow_incomplete_reason_exits_with_usage`: exit 3, not a git repository
  - `contract::cut_record_accounts_for_every_source_commit_since_the_fork`: no reason line
- `contract::cut_allow_incomplete_without_a_gap_records_nothing` already passed at `020b475`. It pins Task 1's no-gap behavior.

## TDD Gate Compliance

**RED 1:** `contract::cut_allow_incomplete_reports_the_reason_beside_each_left_out_commit`. The evidence is `target/gsd/10-10-red-evidence.json`, and the report is `target/nextest/default/junit.xml`. `gsd_run check tdd-red-evidence target/gsd/10-10-red-evidence.json --raw --pick verdict` printed **RED_EVIDENCE_OK**. Nextest exited 100: 1 run, 1 failed. wsx exited 2 because `--allow-incomplete` was unknown, so its value made three operands (`cut takes [<pr-branch>] besides --json, got 3 arguments`), and the exit assertion failed (left `Some(2)`, right `Some(0)`). Semantic assessment: the fixture built and the target failed on its first planned assertion. This is the RED the plan predicts ("the flag is unknown today (exit 2)"), not a compile, fixture or timeout fault.

**GREEN 1:** the six-test `<verify>` loop passed one test at a time. A broader filtered run (`test(/cut/) | test(/usage/) | test(/cli::/) | test(/report::/)`, discovery only, not a gate) had 303 passed. The tracer gate (interactive, end-of-phase, automated-only `<verify>`) re-ran the evidence check, got RED_EVIDENCE_OK, and continued with no checkpoint.

**Mutation 1 (ignore the flag in check 1):** `if !gaps.is_empty() && (true || request.allow_incomplete.is_none())` made `contract::cut_allow_incomplete_reports_the_reason_beside_each_left_out_commit` exit **100**: wsx refused with exit 1 where 0 was expected (left `Some(1)`, right `Some(0)`). Log: `target/gsd/10-10-mutation1.log`. I restored the file from a copy.

**RED 2:** `cut::allow_incomplete_prints_the_reason::rust`. The evidence is `target/gsd/10-10-red-evidence-2.json`. The check printed **RED_EVIDENCE_OK**. Nextest exited 100: 1 run, 1 failed, with exactly 1 difference. The record blob ended `scope 1`, `pick …`, `pick …`, with no `reason fix ships separately` line and no `left-out 49181be8f78fd54c5932fdf7a6b388b46cb94aae` line. The cut, its stderr line and the counterpart's refusal already held. Semantic assessment: the scenario passed `validate_entry`, the fixture built, and the only failure was the planned record difference.

**GREEN 2:** the seven-test `<verify>` loop passed one test at a time.

**Mutation 2 (reason at any position):** with the arm changed to `b"reason" =>`, `cut::record::tests::a_record_with_left_out_commits_parses_back` exited **100**. Parse returned `Ok(..)` where `Err(Malformed(8))` was expected for a reason line moved after the first entry. Log: `target/gsd/10-10-mutation2.log`. Restored, and `git diff` showed only the intended GREEN change.

**Gate sequence:** `test(10-10)` `75a3361`, then `feat(10-10)` `351348e`, then `test(10-10)` `020b475`, then `feat(10-10)` `fc6fb6b`. Each GREEN descends from its RED. There was no REFACTOR commit.

## Verification

- Task 1 `<verify>`: the evidence check printed RED_EVIDENCE_OK (exit 0), and the six-test loop exited 0.
- Task 2 `<verify>`: the evidence check printed RED_EVIDENCE_OK, and the seven-test loop exited 0. `scripts/check.sh all` **exited 0** on the tree committed as `fc6fb6b` (it ran before that commit, and the working tree had no other change). Nextest had 1803 passed and 27 skipped, and the log's last line is `==> check.sh: all OK`. Log: `target/gsd/10-10-all.log`.
- Acceptance checks:
  - `ALLOW_INCOMPLETE_FLAG` is `"--allow-incomplete"` and is listed in the cut spec's `value_flags`.
  - Both `CUT_USAGE` constants are the identical single-line string containing `[--allow-incomplete <reason>]`.
  - The record version line is still `wsx-cut 1`.
- `docs/json/cut.v2.schema.json`, `bin/wsx`, `tests/sandbox.sh`, `tests/oracle/`, `Cargo.toml` and `Cargo.lock` are unchanged: `git diff bf5bf4e..HEAD --stat` over those paths is empty.

## Files Created/Modified

- `src/cli/commands.rs`: `ALLOW_INCOMPLETE_FLAG` and the cut spec's value flags.
- `src/cli/mod.rs`: `CutArgs`, the blank-reason usage error, and `cut_here` taking a `cut::Request`.
- `src/cut/mod.rs`: `Request.allow_incomplete`, check 1's allowance, `Entry::LeftOut` entries, `incomplete_reason` and `left_out`.
- `src/cut/record.rs`: `Entry::LeftOut`, the reason line, `Record.reason`, the position rules, and the round-trip/position unit test.
- `src/cut/report.rs`: `left_out_commits` and the `incomplete_cut` hint.
- `tests/cli.rs`: `CUT_USAGE` and the two blank-reason tests.
- `tests/harness/contract.rs`: `CUT_USAGE`, the reason contract test, the no-gap test, and the left-out case of the accounting test.
- `tests/harness/cut.rs`: the re-pinned `INCOMPLETE_CUT_STDERR` and the scenario `allow_incomplete_prints_the_reason`.

## Decisions Made

- `run_cut` takes `CutArgs`, and `cut_here` takes a built `cut::Request`. With five cut inputs, two more positional parameters would have pushed both functions toward clippy's argument limit.
- `Entry::LeftOut` returns no `skipped()` word. Its stderr line comes from `report::left_out_commits`, which has the reason, so no left-out commit is printed twice.
- Left-out entries are appended after Gate B, as landed entries are. Gate B's selected set stays the cut range, so `--allow-incomplete` gets past check 1 only (D-07, D-08, D-13).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] Line breaks in the reason are escaped on stderr**
- **Found during:** Task 1 GREEN
- **Issue:** `safe_diagnostic` keeps `\n` (it was built for git's multi-line stderr), so a reason containing a newline could print a forged second `wsx cut:` line (threat T-10-28).
- **Fix:** `left_out_commits` runs the reason through `safe_diagnostic` and then replaces `\n` with `\\n`. The record still C-quotes it, and JSON keeps the raw bytes encoded.
- **Files modified:** src/cut/report.rs
- **Committed in:** 351348e

**2. [Rule 3 - Blocking] `tests/harness/cut.rs` changed in Task 1**
- **Found during:** Task 1 GREEN
- **Issue:** Task 1's `<files>` list leaves out `tests/harness/cut.rs`, but action step 6 (re-pin `cut::scoped_and_unscoped_commits::rust`'s `rust_stderr`) changes `INCOMPLETE_CUT_STDERR`, which lives there.
- **Fix:** I re-pinned it in the GREEN commit. The harness compares by containment, and the run passed.
- **Committed in:** 351348e

**3. [Rule 3 - Blocking] The accounting contract test became a two-case helper**
- **Found during:** Task 2 RED
- **Issue:** the test's single fixture cannot also carry an unlanded commit, because without the flag that commit refuses.
- **Fix:** `cut_record_accounts_for_every_source_commit_since_the_fork` calls `assert_cut_record_accounts` twice. The original case is unchanged. The left-out case adds `fix: unlanded` and `--allow-incomplete "f ships later"`, and asserts the reason line right after `scope 7` and the entries `pick`, `drop`, `left-out`, `landed`.
- **Committed in:** 020b475

---

**Total deviations:** 3 auto-fixed (1 missing critical, 2 blocking). **Impact on plan:** each was needed for the threat model or the plan's own steps. There is no scope creep, and no expectation was weakened.

## Issues Encountered

- `docs/cut.md` still shows the old synopsis without `--allow-incomplete`. Plan 10-12 owns that docs update, so I left it.
- The full suite took about 9 minutes on this host.
- I made no manual corrections to GSD output.

## User Setup Required

None: no external service configuration is required.

## Next Phase Readiness

- 10-11 (check 2) can rely on `--allow-incomplete` changing only check 1. Its no-override test should pass the flag as `Request.allow_incomplete`.
- 10-12 needs to document the flag, the `reason`, `left-out` and `landed` record lines, and the `incomplete_cut` hint in `docs/cut.md`.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*

## Self-Check: PASSED

Every modified file exists. Commits 75a3361, 351348e, 020b475 and fc6fb6b are ancestors of HEAD, and `gsd_run check evaluation-scope --plan 10-10 --commits-only` resolves all four.
