---
phase: 10-pr-cut-refusal-gates
verified: 2026-12-14T01:30:00Z
status: human_needed
score: 84/84 must-haves verified
covered_files: [".planning/phases/10-pr-cut-refusal-gates/10-01-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-01-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-02-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-02-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-03-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-03-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-04-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-04-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-05-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-05-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-06-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-06-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-07-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-07-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-08-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-08-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-09-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-09-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-10-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-10-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-11-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-11-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-12-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-12-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-REVIEW-DISPOSITION.md", ".planning/quick/261213-rv5-phase-10-gap-fix-round-d-06-wr-02-blank-/261213-rv5-PLAN.md", ".planning/quick/261213-rv5-phase-10-gap-fix-round-d-06-wr-02-blank-/261213-rv5-SUMMARY.md", "docs/cut.md", "docs/json/README.md", "docs/json/cut.v2.schema.json", "src/check/mod.rs", "src/cli/commands.rs", "src/cli/mod.rs", "src/cut/backup.rs", "src/cut/mod.rs", "src/cut/record.rs", "src/cut/report.rs", "src/cut/shared.rs", "src/git/merge.rs", "src/git/mod.rs", "src/git/range.rs", "src/git/replay.rs", "src/git/transaction.rs", "src/git/worktrees.rs", "src/model/manifest.rs", "src/model/mod.rs", "src/sync/mod.rs", "tests/cli.rs", "tests/harness/action.rs", "tests/harness/check.rs", "tests/harness/contract.rs", "tests/harness/cut.rs", "tests/harness/fixture.rs", "tests/harness/oracle.rs", "tests/harness/outcome.rs", "tests/harness/registry.rs", "tests/harness/rust.rs", "tests/harness/scenario.rs"]
covered_digest: "v4:sha256:45e2dcc89d3597f616014b7735319e686b223a5ce63eb27bd5c44169e83bbfec"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 81/84
  gaps_closed:
    - "An empty or whitespace-only reason is a usage error, exit 2, before the repository is read (10-10, D-06)"
    - "Edge (ordering, backstop): leaks are listed in rev-list order of the range, then by the diff-tree byte order of each commit's paths (10-03; was insufficient_spec)"
    - "Edge (ordering, backstop): incomplete_cut lists commits, and the record lists landed entries, in the order replay_range returns them (10-09; was insufficient_spec)"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "Operator decision on 10-REVIEW.md WR-01: should the D-04 holder check also refuse a PR branch listed in another worktree's rebase-merge/update-refs (a `git rebase --update-refs` stack)?"
    expected: "Either (a) the operator amends D-04 and a later round adds the check plus a contract test with a control, or (b) the operator records a deferral or skip with its reason in 10-REVIEW-DISPOSITION.md (row WR-01, currently open)"
    why_human: "Committed D-04 (10-CONTEXT.md line 53) names a branch checked out in any worktree and does not name update-refs stacks; the 10-06 truth (checked out, being rebased, being bisected, prunable) holds and each case has a passing contract test. Widening D-04 reverses a locked decision, which only the operator can do, and the operator directed that it not be expanded this round. No PR-branch work is lost in the uncovered case: replace needs the exact recorded tip, --force keeps a backup, and git's update-refs step is compare-and-swap. This is a scope decision, not a goal failure."
---

# Phase 10: PR cut refusal gates Verification Report

**Phase Goal:** A cut that would leak a personal path, silently drop code, overwrite an existing PR branch's work, or replay undeclared divergence refuses instead, with the target ref untouched
**Verified:** 2026-12-14T01:30:00Z
**Status:** human_needed
**Re-verification:** Yes, after gap-fix quick task 261213-rv5

Worktree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`, branch `feature/phase-10`, HEAD `5fa9a0a`.

## Re-verification scope

- Source changed since the previous report: `git diff --name-only a2a7576 efd11f6 -- src tests docs` is empty (exit 0). From `efd11f6` to HEAD, only `src/cli/mod.rs` (+10/-2), `src/cut/mod.rs` (+42/-0, all inside `mod tests`, hunk at line 1883), `tests/cli.rs` (+75/-1) and `tests/harness/contract.rs` (+111/-0) changed.
- `git diff --stat a3bdf4b HEAD -- src tests docs` is empty. Only `.planning` files changed after `a3bdf4b`, so the full-suite run on `a3bdf4b` still applies to HEAD and was not repeated.
- Previously passed truths got a regression check: their files are unchanged apart from the four listed above. The CLI change is confined to the D-06 condition in `run_cut`. The other three files only add tests. The full suite passes on the current source (see Behavioral Spot-Checks).
- Gap items got a full re-check: the code was read, the tests were run by this verifier, and the binary behaviour was reproduced.

## Goal Achievement

The four refusals the goal names exist, run in the planned order inside `cut::run`, and leave the target ref untouched when they refuse. The one gap from the previous round is closed, and both backstop ordering truths now have passing named tests that this verifier ran. The only open item is WR-01, which is an operator decision about D-04's scope, not a failed truth. Status is `human_needed` because of that item.

### Roadmap success criteria (carried forward; source unchanged)

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| SC1 | Post-replay audit over the PR range with raw `-z` names finds zero personal paths; a re-introduced path (quoted non-ASCII included) refuses with the target ref unchanged | VERIFIED | `audit()` in `src/cut/mod.rs` reads `range_commits(tip, [base])`, `commit_paths` (raw `-z`) and `guard::judged_paths`, after the replay loop and before Gate B, the record blob and the transaction. `cut::tests::audit_refuses_synthetic_personal_path` (C-quoted `notes/caf\303\251.md`, refs and worktree registrations unchanged) and its control `audit_passes_a_synthetic_candidate_without_personal_paths`. Fixture limit: synthetic candidate at the `#[cfg(test)]` seam, operator-approved (10-DISCUSSION-LOG.md "Execution approvals", line 95; WINDOWS.md entry 9). |
| SC2 | Scoped+unscoped refuses naming the left-out commit; `--allow-incomplete "<reason>"` passes and prints the reason; a scoped cut with landed work passes; an untouched PR path refuses unless base-side rename detection links it; `fixed:` scenarios | VERIFIED | `cut::scoped_and_unscoped_commits` (`fixed:`), `cut::allow_incomplete_prints_the_reason`, `left_out()` via `trial_pick`, `unexplained()` and `Repo::renamed_from_touched` (`-M -l0`), `fidelity_refuses_synthetic_unexplained_path`, `fidelity_passes_a_synthetic_upstream_rename`, `cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force`, `contract::cut_follows_an_upstream_rename_of_a_shared_file`. The blank-reason edge is now closed (10-10 below). |
| SC3 | An existing PR branch refuses unless it is the recorded result with no commits added; `--force` prints discarded commits and keeps them under `refs/wsx/backup/`; oracle `git branch -f` is `fixed:` | VERIFIED | `preflight()` classifications; `cut::existing_pr_branch_with_extra_commits` (`fixed:`), `cut::recut_replaces_the_recorded_result` with its commits_on_top control, `cut::force_keeps_discarded_commits` with its no-`--force` control. The backup ref is a `RefUpdate::Create` in the same transaction as the PR and record updates. |
| SC4 | An undeclared new workspace path refuses before any replay; a new PR path no directly committed `shared` entry authorizes refuses before the publish | VERIFIED | Gate A runs before the sweep and fetch (`cut::undeclared_workspace_path_refuses_first`, `contract::cut_refuses_an_unclassified_workspace_path_before_fetching` asserts `fetched: false`). Gate B (`src/cut/shared.rs`) runs after the audit and before the record. The direct-only pair `cut_refuses_a_shared_entry_that_arrived_through_a_landed_feature` / `cut_accepts_a_shared_entry_committed_on_the_workspace_branch`. |

### Plan must-haves

| Plan | Truths | Status | Evidence |
|------|--------|--------|----------|
| 10-01 | 4 | 4 VERIFIED | Carried forward; planning-only, unchanged. |
| 10-02 | 7 | 7 VERIFIED | Carried forward; `src/model/*`, `src/check/mod.rs` unchanged. |
| 10-03 | 9 | **9 VERIFIED** (was 8 + 1 insufficient_spec) | The backstop ordering truth is now VERIFIED. See "Backstop truths" below. |
| 10-04 | 6 | 6 VERIFIED | Carried forward; unchanged. |
| 10-05 | 8 | 8 VERIFIED | Carried forward; unchanged. |
| 10-06 | 7 | 7 VERIFIED | Carried forward. WR-01 is outside the literal truth and D-04; see Human Verification. |
| 10-07 | 9 | 9 VERIFIED | Carried forward; unchanged. |
| 10-08 | 5 | 5 VERIFIED | Carried forward; unchanged. |
| 10-09 | 7 | **7 VERIFIED** (was 6 + 1 insufficient_spec) | The backstop ordering truth is now VERIFIED. See "Backstop truths" below. |
| 10-10 | 7 | **7 VERIFIED** (was 6 + 1 FAILED) | The whitespace-only reason truth is now VERIFIED. See "Closed gap" below. |
| 10-11 | 5 | 5 VERIFIED | Carried forward; unchanged. |
| 10-12 | 6 | 6 VERIFIED | Carried forward. docs/cut.md line 183 ("must contain a character other than whitespace") already matched the Unicode-aware rule, so it did not change. |

**Score:** 84/84 truths verified (4 roadmap SCs + 80 plan truths). 0 FAILED, 0 insufficient_spec, 0 present-but-behavior-unverified.

### Closed gap: 10-10 D-06 blank reason (WR-02)

`src/cli/mod.rs` `run_cut` now treats a UTF-8 reason as blank when every char is `char::is_whitespace`. A non-UTF-8 reason is blank when every byte is ASCII whitespace or `0x0B`. The check still runs before repository discovery.

This verifier reproduced the behaviour with `target/debug/wsx` (rebuilt with `cargo build` at HEAD, exit 0). The command was `wsx cut --scope 1 --allow-incomplete <reason> x`, run from a scratch directory outside any repository (`git rev-parse` reports "not a git repository"), with `$?` captured directly after each wsx call:

| Reason | Exit | stderr first line |
|--------|------|-------------------|
| `$'\v'` | 2 | `wsx: invalid --allow-incomplete reason '"\v"'` |
| `$'　'` | 2 | `wsx: invalid --allow-incomplete reason '"\343\200\200"'` |
| `$' '` | 2 | `wsx: invalid --allow-incomplete reason '"\302\240"'` |
| `$'\v　  '` (mixed) | 2 | usage |
| `""` | 2 | usage (existing case) |
| `$' \t '` | 2 | usage (existing case) |
| `$'　ok　'` (control) | 3 | reaches repository discovery |
| `"real reason"` (control) | 3 | `wsx cut: not a git repository: ...` |
| `$'\xff'` (non-UTF-8 control) | 3 | reaches repository discovery |

Before the fix, the previous report recorded exit 3 for VT, U+3000 and U+00A0. The quick task's red log (`target/gsd/261213-rv5-red.log`) shows the four new CLI tests failing with `left: Some(3) right: Some(2)` against the unfixed code. This verifier read that red evidence from the log but did not re-run it. The four tests (`cut_with_a_vertical_tab_…`, `cut_with_an_ideographic_space_…`, `cut_with_a_no_break_space_…`, `cut_with_a_mixed_unicode_whitespace_…`) and the three controls (`cut_with_an_ordinary_…`, `cut_with_a_unicode_padded_…`, `cut_with_a_non_utf8_…`) each appear as PASS in `target/gsd/261213-rv5-all.log`.

### Backstop truths (verification: backstop)

Both truths carry the exogenous `backstop` tag, so presence and wiring are not enough. Each needs a passing wired test or directly observed behaviour. This verifier ran each named test individually, one test per command, under bash, with `--no-tests=fail` (via `scripts/check.sh test`). Each run reported `1 test run: 1 passed, 1846 skipped` and exited 0.

| Truth | Test | Exit | What it pins |
|-------|------|------|--------------|
| 10-03: leaks in rev-list order of the range, then diff-tree byte order per commit | `cut::tests::audit_lists_leaks_by_commit_then_byte_order` | 0 | A two-commit synthetic candidate (commit 0 writes `notes/b.md`, `notes/a.md`; commit 1 writes `notes/c.md`) runs through the production `cut()`/`audit()`. Exact diagnostic `{ids[1]} notes/c.md, {ids[0]} notes/a.md, {ids[0]} notes/b.md`: newer commit first, then byte order inside one commit. Also asserts kind `personal_path_leak`, publication state unchanged, no leftover cut worktree. |
| 10-09: incomplete_cut commits and record landed entries in replay_range order | `contract::cut_json_lists_incomplete_commits_in_order` | 0 | Two gaps through the binary: `refusal.commits == [first, second]`, the message names first before second, nothing published. |
| (same) | `contract::cut_record_lists_left_out_commits_in_order` | 0 | `report.left_out == [first, second]` and the record's `left-out` lines are the exact vector `[left-out first, left-out second]`. |
| (same) | `contract::cut_record_lists_landed_commits_in_order` | 0 | `report.landed == [first, second]`, and the record entries after `scope` are exactly `[pick feat <tip>, landed first, landed second]`. |

Judgment. Both truths are VERIFIED, for these reasons:

- The assertions are exact-equality vectors, so a reversed or reordered list fails them.
- `left_out()` (`src/cut/mod.rs:991`) pushes `landed` and `gaps` in the iteration order of `repo.replay_range(...)` and sorts nothing, so the tests observe the production order rather than an incidental one.
- `audit()` iterates `range_commits` (rev-list order) and then `commit_paths`.

Caveats:

- These tests were written by the executor after the fact. They are not human-authored held-out tests. The evidence is this verifier's direct observation of exact-order assertions passing at the production entry points, which honest-verifier.md accepts.
- The swap controls the quick-task summary reports (expected order reversed, test exits 100) are claims. This verifier did not mutate the tests, because spot-checks must not modify state.
- Inside a single commit, git trees are always byte-sorted. The 10-03 test therefore pins the diff-tree byte order the truth names, but it cannot tell a wsx-side sort from git's own order. The truth names diff-tree order, so that difference does not matter here.
- The 10-03 test uses the operator-approved synthetic-candidate seam (10-DISCUSSION-LOG.md line 95).

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/cli/mod.rs` | D-06 blank check before discovery | VERIFIED | Unicode-aware condition at `run_cut` (lines 590-601); behaviour reproduced above |
| `tests/cli.rs` | VT, U+3000, U+00A0, mixed cases plus exit-3 controls | VERIFIED | lines 310-393; all PASS in the full run |
| `src/cut/mod.rs` | audit, gates, checks, preflight, force; new leak-order test | VERIFIED | production code unchanged since the previous report; test at line 1891 |
| `tests/harness/contract.rs` | multi-entry order tests | VERIFIED | `two_gap_contract` + three tests; each run individually, exit 0 |
| All other artifacts in the previous table (`manifest.rs`, `model/mod.rs`, `check/mod.rs`, `cut.v2.schema.json`, `shared.rs`, `backup.rs`, `record.rs`, `replay.rs`, `merge.rs`, `transaction.rs`, `worktrees.rs`, `docs/cut.md`, harness files) | as before | VERIFIED (regression) | unchanged since `a2a7576`; the full suite passes |

### Key Link Verification

Unchanged since the previous report, and every link is WIRED: `cut::run` → `check::unclassified_additions` (Gate A, before sweep/fetch), → `audit`, → `shared::unauthorized_paths`, → `left_out`/`trial_pick`, → `unexplained`/`renamed_from_touched`; `preflight` → `record::parse`; forced publish → `backup::backup_name` + `RefUpdate::Create` in one transaction; `contract.rs` and `report.rs` → `cut.v2.schema.json`. New: `run_cut` D-06 check → `usage_error` (exit 2) before `Repo::discover`, observed directly.

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real data | Status |
|----------|------|--------|-----------|--------|
| cut v2 success members (`replaced_tip`, `backup_ref`, `discarded`, `left_out`, `landed`, `incomplete_reason`) | report fields | set in `run()` from publish, backup, discard read, record entries | yes; `left_out`/`landed` now pinned with two entries each | FLOWING |
| refusal members (`commits`, `leaks`, `existing`, …) | Refusal variants | `report.rs` per variant | yes; `commits` pinned with two entries | FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| 10-03 leak order | `scripts/check.sh test -E 'test(=cut::tests::audit_lists_leaks_by_commit_then_byte_order)'` | exit 0, 1 passed | PASS |
| 10-09 incomplete order | `scripts/check.sh test -E 'test(=contract::cut_json_lists_incomplete_commits_in_order)'` | exit 0, 1 passed | PASS |
| 10-09 left-out order | `scripts/check.sh test -E 'test(=contract::cut_record_lists_left_out_commits_in_order)'` | exit 0, 1 passed | PASS |
| 10-09 landed order | `scripts/check.sh test -E 'test(=contract::cut_record_lists_landed_commits_in_order)'` | exit 0, 1 passed | PASS |
| D-06 blank reasons | `target/debug/wsx cut --scope 1 --allow-incomplete <reason> x` outside a repo | VT, U+3000, U+00A0, mixed, `""`, `" \t "` → 2; padded, `real reason`, `\xff` → 3 | PASS |
| Full gate | `scripts/check.sh all` on `a3bdf4b` (log `target/gsd/261213-rv5-all.log`, mtime 20:24 local, after the `a3bdf4b` commit at 20:17) | log ends `==> check.sh: all OK`; `1820 tests run: 1820 passed (1 slow), 27 skipped`; 0 FAIL lines; all 13 new tests present as PASS | PASS (not re-run: no src/tests/docs change since `a3bdf4b`) |
| Supply-chain gate | `scripts/check.sh deps` | not re-run; no Cargo.toml/Cargo.lock change since the previous report's exit-0 run | carried forward |

Per-test logs: `target/gsd/10-reverify-*.log`.

### Probe Execution

No probes are declared in the plans or summaries, and the repository has no `scripts/*/tests/probe-*.sh`. Step 7c is not applicable.

### Requirements Coverage

| Requirement | Source plans | Status | Evidence |
|-------------|--------------|--------|----------|
| PRCUT-04 | 10-03, 10-12 | SATISFIED | SC1; leak order backstop now tested |
| PRCUT-05 | 10-01, 10-08, 10-09, 10-10, 10-11, 10-12 | SATISFIED | SC2; blank-reason edge closed; multi-entry order tested |
| PRCUT-08 | 10-01, 10-06, 10-07, 10-08, 10-12 | SATISFIED | SC3 (WR-01 is a D-04 scope decision, not part of PRCUT-08's text) |
| PRCUT-09 | 10-01, 10-02, 10-04, 10-05, 10-12 | SATISFIED | SC4 |

All four phase IDs appear in plan frontmatter, and REQUIREMENTS.md maps no other ID to Phase 10. No orphans. The REQUIREMENTS.md traceability rows (lines 259-264) still read `Gaps Found` and the checkboxes (lines 111-120) are unchecked. The orchestrator updates those after this report.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `src/cut/mod.rs` | holder check | misses `rebase-merge/update-refs` (WR-01) | Warning (operator decision) | A user's in-progress `rebase --update-refs` can fail to update the PR ref. No PR work is lost. See Human Verification |
| `src/cli/mod.rs` | 596-600 | non-UTF-8 byte fallback counts only ASCII whitespace and VT (for example `$'\v\x85'` exits 3) | Info | Matches the quick task's recorded decision. Non-UTF-8 argv is not text, so "whitespace" has no defined meaning there. Not a must-have |
| `.planning/WINDOWS.md` | 24-25 | entries 7 and 8 still `open` although the stubs are filled | Info | stale tracking record (carried forward) |
| `10-REVIEW-DISPOSITION.md` | rows IN-01..IN-07 | still `open`, untriaged | Info | operator triage pending |

No `TBD`, `FIXME`, `XXX`, `TODO` or `HACK` was added in the gap-fix diff (`git diff efd11f6 a3bdf4b -- src tests`, grep exit 1).

### Human Verification Required

#### 1. WR-01: operator decision on D-04 scope

**Test:** Decide whether the PR-branch holder check must also refuse a branch listed in another worktree's `rebase-merge/update-refs` (a `git rebase --update-refs` stack).
**Expected:** Either amend D-04 and schedule the check plus a contract test with a control, or record a deferral or skip with its reason in `10-REVIEW-DISPOSITION.md` (row WR-01 is currently `open`).
**Why human:** Committed D-04 (10-CONTEXT.md line 53) covers a branch checked out in any worktree and does not name update-refs stacks, and the 10-06 truth holds as written. Changing a locked decision needs the operator, and the operator directed that D-04 not be expanded this round and that no bypass be reproduced. No PR-branch work is lost in the uncovered case.

The two backstop items from the previous report (10-03 and 10-09 ordering) are resolved by the named tests above and are no longer human items.

### Gaps Summary

There are no gaps. The single previous gap (D-06 blank reason, WR-02) is closed by `6a3d8dc`, shown by the new tests and by direct reproduction against the binary. Both backstop ordering truths are VERIFIED by exact-order tests that this verifier ran. The phase goal holds: each named refusal returns before the record blob and the ref transaction, and the target ref stays untouched. The status is `human_needed` only because WR-01 waits for the operator's D-04 decision.

---

_Verified: 2026-12-14T01:30:00Z_
_Verifier: Claude (gsd-verifier)_
