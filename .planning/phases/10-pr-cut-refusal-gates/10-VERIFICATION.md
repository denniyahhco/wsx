---
phase: 10-pr-cut-refusal-gates
verified: 2026-12-14T01:05:00Z
status: gaps_found
score: 81/84 must-haves verified
covered_files: [".planning/phases/10-pr-cut-refusal-gates/10-01-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-01-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-02-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-02-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-03-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-03-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-04-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-04-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-05-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-05-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-06-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-06-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-07-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-07-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-08-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-08-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-09-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-09-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-10-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-10-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-11-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-11-SUMMARY.md", ".planning/phases/10-pr-cut-refusal-gates/10-12-PLAN.md", ".planning/phases/10-pr-cut-refusal-gates/10-12-SUMMARY.md", "docs/cut.md", "docs/json/README.md", "docs/json/cut.v2.schema.json", "src/check/mod.rs", "src/cli/commands.rs", "src/cli/mod.rs", "src/cut/backup.rs", "src/cut/mod.rs", "src/cut/record.rs", "src/cut/report.rs", "src/cut/shared.rs", "src/git/merge.rs", "src/git/mod.rs", "src/git/range.rs", "src/git/replay.rs", "src/git/transaction.rs", "src/git/worktrees.rs", "src/model/manifest.rs", "src/model/mod.rs", "src/sync/mod.rs", "tests/cli.rs", "tests/harness/action.rs", "tests/harness/check.rs", "tests/harness/contract.rs", "tests/harness/cut.rs", "tests/harness/fixture.rs", "tests/harness/oracle.rs", "tests/harness/outcome.rs", "tests/harness/registry.rs", "tests/harness/rust.rs", "tests/harness/scenario.rs"]
covered_digest: "v4:sha256:948c56acf4bf51b6f698020bb44a7d3f05cd4a41d123146aaa78458089c04cde"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "An empty or whitespace-only reason is a usage error, exit 2, before the repository is read (10-10, D-06)"
    status: partial
    reason: "The blank check in src/cli/mod.rs uses u8::is_ascii_whitespace, which excludes vertical tab and all non-ASCII whitespace. Reproduced with target/debug/wsx outside a repository: '' and ' \\t ' exit 2 (usage), but $'\\v', U+3000 and U+00A0 reasons exit 3 (not a git repository), the same as the control 'real reason', so they pass the usage check. docs/cut.md says the reason must contain a character other than whitespace. Same finding as 10-REVIEW.md WR-02, still open."
    artifacts:
      - path: "src/cli/mod.rs"
        issue: "line 593: reason.as_bytes().iter().all(u8::is_ascii_whitespace) accepts VT and Unicode whitespace as a reason"
      - path: "tests/cli.rs"
        issue: "covers only \"\" and \" \\t \"; no case for VT or a non-ASCII whitespace reason"
    missing:
      - "Treat a reason as blank when every char is char::is_whitespace for valid UTF-8, with a byte fallback that includes 0x0B for non-UTF-8"
      - "tests/cli.rs cases for a \"\\x0b\" reason and a \"\\u{3000}\" reason, each expecting exit 2, beside the existing controls"
human_verification:
  - test: "Decide whether the 10-03 backstop ordering truth is met: run the audit on a single replayed commit that adds two personal paths (for example notes/b.md and notes/a.md) and check the refusal lists them in diff-tree byte order"
    expected: "Leaks listed in rev-list order of the range, then by diff-tree byte order inside each commit"
    why_human: "Backstop truth (verification: backstop). cut::tests::audit_refuses_synthetic_personal_path pins the cross-commit order (newer commit first) only; no test has two leaked paths in one commit. Code order follows commit_paths output, but presence is not evidence for a backstop truth."
  - test: "Decide whether the 10-09 backstop ordering truth is met: a scoped cut with two left-out gaps (and, separately, two landed commits) and check refusal.commits and the record's landed lines follow replay_range order"
    expected: "incomplete_cut commits and record landed lines in replay_range order"
    why_human: "Backstop truth. Every scenario and contract test has at most one gap and one landed commit (scoped_and_unscoped_commits, cut_record_accounts_for_every_source_commit_since_the_fork), so multi-entry order is not exercised."
  - test: "Triage 10-REVIEW.md WR-01: decide whether the D-04 holder check must also refuse a PR branch listed in another worktree's rebase-merge/update-refs (a rebase --update-refs stack)"
    expected: "Either a fix plus a contract test with a control, or a recorded deferral with reason in 10-REVIEW-DISPOSITION.md"
    why_human: "The 10-06 truth names checked out, being rebased (head-name), being bisected and prunable holders, and each has a passing contract test. A branch in an update-refs stack is not the rebased branch, so the literal truth holds, but pr_branch_holder's doc claims parity with git branch -f, which refuses that case. No PR-branch work is lost (replace needs the exact recorded tip; --force keeps a backup; git's update-refs step is compare-and-swap), so this is a completeness decision, not a goal failure."
---

# Phase 10: PR cut refusal gates Verification Report

**Phase Goal:** A cut that would leak a personal path, silently drop code, overwrite an existing PR branch's work, or replay undeclared divergence refuses instead, with the target ref untouched
**Verified:** 2026-12-14T01:05:00Z
**Status:** gaps_found
**Re-verification:** No, initial verification

Worktree: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`, branch `feature/phase-10`, HEAD `651f089`. Source files are unchanged since `a2a7576`; only `.planning` changed after it.

## Goal Achievement

The four refusals the goal names exist, are wired into `cut::run` in the right order, and leave the target ref untouched on refusal. One plan-level edge truth (10-10's whitespace-only reason) is partly false, so the status is `gaps_found`. The gap is narrow and does not reopen the goal: a user who passes `--allow-incomplete` still sees each left-out commit printed and recorded.

### Roadmap success criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| SC1 | After replay, an audit over every commit in the PR range reads names NUL-separated as raw bytes and finds zero personal paths. A personal path re-introduced after stripping, including a quoted non-ASCII name, is caught and the cut refuses with the target ref unchanged | VERIFIED | `audit()` in `src/cut/mod.rs:1065` reads `range_commits(tip, [base])` (git's `base..tip`, not the pick list), then `commit_paths` (raw `-z`) and `guard::judged_paths`, filtered by `Model::is_personal`. It runs after the replay loop and before Gate B, the record blob and the transaction (`mod.rs:692`). `cut::tests::audit_refuses_synthetic_personal_path` feeds a synthetic candidate at the `#[cfg(test)]` boundary, asserts kind `personal_path_leak`, the exact message naming `"notes/caf\303\251.md"` C-quoted, refs and worktree registrations unchanged, and no leftover temp worktree. Its control `audit_passes_a_synthetic_candidate_without_personal_paths` publishes. Limit: no end-to-end reproduction of a hook or merge driver re-introducing the path during replay. The operator approved this defensive fixture substitution (10-DISCUSSION-LOG.md line 95; WINDOWS.md entry 9). Because the audit reads git's range at the final tip, the substituted candidate exercises the same code path a rewritten replay would reach. |
| SC2 | Scoped+unscoped refuses naming the left-out commit; `--allow-incomplete "<reason>"` lets it through and prints the reason; a `--scope` cut with other landed work passes; a PR path no replayed commit touched fails unless base-side rename detection links it; `fixed:` scenarios | VERIFIED | `cut::scoped_and_unscoped_commits` is a `fixed:` scenario (oracle side recorded: the oracle exits 0 and drops `fix: unscoped code` silently). The Rust side pins `incomplete_cut` stderr naming `49181be… fix: unscoped code`. Its counterpart passes a scoped cut over a landed commit and records `landed <id>`. `cut::allow_incomplete_prints_the_reason` publishes with the reason line and `left-out` record line and pins stderr `left out 49181be… fix: unscoped code: fix ships separately`. Check 2: `unexplained()` (`mod.rs:1033`) plus `Repo::renamed_from_touched` (`src/git/replay.rs:185`, `-M -l0`, no `-C`, through `history_read`). `fidelity_refuses_synthetic_unexplained_path`, `fidelity_passes_a_synthetic_upstream_rename`, `cut_refuses_an_unexplained_path_even_with_allow_incomplete_and_force` and `contract::cut_follows_an_upstream_rename_of_a_shared_file`. The same operator-approved fixture limit applies to check 2. |
| SC3 | An existing PR branch refuses unless it is the recorded result with no commits added; `--force` prints the commits it would discard and keeps them under `refs/wsx/backup/`; the oracle's `git branch -f` is a `fixed:` scenario | VERIFIED | `preflight()` (`mod.rs:1216`) classifies no_record, malformed_record, other_source, exact match (Replace), rewritten and commits_on_top; unknown versions and holders refuse even with `--force`. `cut::existing_pr_branch_with_extra_commits` is `fixed:` (oracle moves the branch and loses the reviewer commit) and pins the no_record refusal. `cut::recut_replaces_the_recorded_result` replaces with no backup; its control refuses commits_on_top. `cut::force_keeps_discarded_commits` runs `cut --force` through the binary and expects `refs/wsx/backup/feature/phase-1-pr@{stamp}` at the old tip; its control (no `--force`) refuses with refs unchanged. The discard block is printed before `prepare_ref_transaction` (`mod.rs:838`), and the backup is a `RefUpdate::Create` in the same transaction as the PR and record updates. |
| SC4 | An undeclared new path on the workspace branch refuses before any replay, and a new PR path no directly committed `shared` entry authorizes refuses before the publish | VERIFIED | Gate A (`mod.rs:459-471`) runs `check::unclassified_additions` before the leftover sweep and the fetch. `cut::undeclared_workspace_path_refuses_first` (`fixed:`) pins the refusal with every ref, `origin/develop` included, unchanged; its control declares `shared tools` and cuts. `contract::cut_refuses_an_unclassified_workspace_path_before_fetching` asserts `fetched: false`. Gate B (`src/cut/shared.rs`) runs after the audit and before the record. The direct-only pair `cut_refuses_a_shared_entry_that_arrived_through_a_landed_feature` / `cut_accepts_a_shared_entry_committed_on_the_workspace_branch` differs only in how the line reached the workspace. Picked, after-oldest-pick and dropped-commit declarations refuse, and no fork point authorizes nothing (with its control). |

### Plan must-haves (merged; roadmap SCs above are not repeated)

| Plan | Truths | Status | Evidence (named tests from the plans, all present in source; pass state from the full run below) |
|------|--------|--------|------------------------------------------------------------------------------------------------|
| 10-01 | 4 | 4 VERIFIED | 10-CONTEXT.md "### Answered at the plan checkpoints (2026-12-13)" records manifest-shared and iso-basic-at by the owner, nothing overruled, with all five settlements and which checkpoint showed each. REQUIREMENTS.md CONF-01/PRCUT-05/PRCUT-09/DIV-01 and ROADMAP SC2/SC4 amended (`introduced by a commit made directly on the workspace` count 1; SC4 has "before the publish"). 04-CONTEXT.md has the "Phase 10 amendment" line (count 1). Prohibition holds: the `shared` writes and backup refs land in 10-02 and 10-07, after the answers. |
| 10-02 | 7 | 7 VERIFIED | `EntryKind::Shared` and keyword `b"shared"` (`manifest.rs:264`); `Model::is_shared` returns false whenever `is_personal` is true (`model/mod.rs:953`); `check::unclassified_additions` accepts shared (`check/mod.rs:269`). Tests: `shared_line_follows_the_same_rules`, `shared_overlapping_only_is_refused`, `shared_may_overlap_modified`, `is_shared_is_false_for_a_personal_path` (also covers `notes2X`), `check::shared_covers_a_workspace_addition::rust` with control, `shared_entry_under_a_builtin_is_redundant`, `shared_and_modified_entries_of_one_path_are_judged_apart`. Prohibition "init/migrate never write shared" holds: neither command exists yet (Phase 12), and no source writes a `shared` line. |
| 10-03 | 9 | 8 VERIFIED, 1 insufficient_spec | Audit as SC1. cut.v2 pinned: `git hash-object --no-filters` gives v1 `b0c38fb…` (unchanged) and v2 `41cfe63…`, matching `SCHEMA_PINS` rows (`contract.rs:6738-6739`). The kind enum has 16 entries, and the refusal requires commits, leaks, existing, recorded_source, record_line, record_version and worktree. Cut `schema_version: 2` (`commands.rs:126`). Backstop ordering truth: see Human Verification 1. |
| 10-04 | 6 | 6 VERIFIED | Gate A as SC4; `cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref`; `unclassified_additions_skip_personal_only_and_shared`. No network call precedes Gate A (fetch is at `mod.rs:502`). |
| 10-05 | 8 | 8 VERIFIED | `fork_point`, `cut_range`, `introductions` and `authorizes` in `shared.rs`. Unit tests cover fork point, merge introductions, unparsable manifests and no-fork-point; contract tests as listed in SC4. `first_parent_changes` reads `--no-merges` candidates, so a land merge never introduces an entry. |
| 10-06 | 7 | 7 VERIFIED | `preflight`, `Existing`, `RefUpdate::Update`, `pr_branch_holder` (head branch, rebase head-name, bisect, prunable) checked before the fetch and again after prepare (`mod.rs:842`). Contract tests: `cut_refuses_a_pr_branch_being_rebased`, `..._being_bisected`, `..._held_by_a_prunable_worktree`, `cut_refuses_a_holder_that_appears_after_prepare`, `cut_refuses_an_unknown_record_version`, `cut_replaces_a_recorded_pr_branch_that_has_upstream_config`, `cut_repair_recovers_a_lost_acknowledgment_of_a_replace`. WR-01 (update-refs stack) is outside the literal truth; see Human Verification 3. |
| 10-07 | 9 | 9 VERIFIED | `src/cut/backup.rs` (stamp, collision suffix, nested skip); stamp vectors test; force tests named in the plan. The usage-line truth was later extended by 10-10 to include `--allow-incomplete`, as that plan specifies; `--force` is present in both `CUT_USAGE` pins. |
| 10-08 | 5 | 5 VERIFIED | `Action::Cut { force, allow_incomplete }` in the harness; `force_keeps_discarded_commits` with control; oracle side NotImplemented for both flags. The `rust_sides_not_enabled` truth was point-in-time (10-09 enabled the scenario); the registry test still passes. |
| 10-09 | 7 | 6 VERIFIED, 1 insufficient_spec | `left_out()` (`mod.rs:991`) proves landing only by `trial_pick` (`merge-tree -X no-renames`) plus `differing_tree_paths`, never patch ids; it runs before `TempWorktree::create`. `Entry::Landed`; `cut_record_accounts_for_every_source_commit_since_the_fork`. Backstop ordering truth: see Human Verification 2. |
| 10-10 | 7 | 6 VERIFIED, 1 FAILED (partial) | `--allow-incomplete` flag, reason line, `left-out` lines, no-gap settlement (`incomplete_reason` filtered when there are no gaps, `mod.rs:620`), and the hint in the `incomplete_cut` message. FAILED: the whitespace-only truth (see Gaps). |
| 10-11 | 5 | 5 VERIFIED | Check 2 as SC2; `renames_from_touched_paths_only`; the no-override test passes `--force` and `--allow-incomplete` together. |
| 10-12 | 6 | 6 VERIFIED | docs/cut.md links cut.v2, has 16 refusal rows, "Declaring shared paths", the backup name and `git update-ref -d`, `--allow-incomplete`, the record's reason/left-out/landed lines, D-17, and the similarity and no-rename limits. `CUT_SCHEMA` reads cut.v2 (`cut_doc_names_every_refusal_kind`). Gates re-run by this verifier: see Behavioral Spot-Checks. |

**Score:** 81/84 truths verified (4 roadmap SCs + 80 plan truths). 1 FAILED (partial), 2 insufficient_spec (backstop), 0 present-but-behavior-unverified.

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/model/manifest.rs` | `EntryKind::Shared`, keyword, only-vs-other overlap | VERIFIED | keyword table line 264; overlap at line 232 |
| `src/model/mod.rs` | `Model::is_shared` | VERIFIED | line 953, used by check and Gate A |
| `src/check/mod.rs` | `unclassified_additions` shared by check and Gate A | VERIFIED | called from `cut::run` line 462 |
| `docs/json/cut.v2.schema.json` | complete v2 contract | VERIFIED | 16 kinds, `$defs.leak`, pinned |
| `src/cut/mod.rs` | audit, Gate A, check 1, check 2, preflight, force, holder rechecks | VERIFIED | all wired in `run()` in the planned order |
| `src/cut/shared.rs` | Gate B | VERIFIED | called at `mod.rs:708` |
| `src/cut/backup.rs` | backup name and stamp | VERIFIED | called at `mod.rs:806` |
| `src/cut/record.rs` | parse, landed, left-out, reason | VERIFIED | `record::parse` in preflight; encode with reason |
| `src/git/replay.rs` | `renamed_from_touched` | VERIFIED | called in `unexplained()` |
| `src/git/merge.rs` | `trial_pick` | VERIFIED | called in `left_out()` |
| `src/git/transaction.rs`, `src/git/worktrees.rs` | `RefUpdate::Update`, `bisecting_branch` | VERIFIED | used by the replace/force publish and holder check |
| `docs/cut.md` | user guide | VERIFIED | see 10-12 row |
| `tests/harness/cut.rs`, `contract.rs`, `cli.rs` | scenarios and contract tests | VERIFIED | every named test present (grep, 59 names; each PASS in the full run) |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| `cut::run` | `check::unclassified_additions` | `tree_diff(integration.tip, workspace_tip)` before the sweep and fetch | WIRED |
| `cut::run` | `audit` → `Repo::range_commits`/`commit_paths`/`guard::judged_paths` | after replay, before Gate B | WIRED |
| `cut::run` | `shared::unauthorized_paths` | after audit, before record | WIRED |
| `cut::run` | `left_out` → `Repo::trial_pick` | before the temp worktree | WIRED |
| `cut::run` | `unexplained` → `Repo::renamed_from_touched` | after Gate B, before record | WIRED |
| `preflight` | `record::parse` | record ref blob | WIRED |
| forced publish | `backup::backup_name` + `RefUpdate::Create` | same transaction as PR and record | WIRED |
| `tests/harness/contract.rs` | `docs/json/cut.v2.schema.json` | `("cut", 2, "41cfe63…")` | WIRED |
| `src/cut/report.rs` | `docs/json/cut.v2.schema.json` | `CUT_SCHEMA` include | WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real data | Status |
|----------|------|--------|-----------|--------|
| cut v2 JSON members (`replaced_tip`, `backup_ref`, `discarded`, `left_out`, `landed`, `incomplete_reason`) | Report fields | set in `run()` lines 948-969 from publish, backup, discard read and record entries | yes | FLOWING (WINDOWS.md entry 7 still says "open" stub; stale) |
| refusal members (`commits`, `leaks`, `existing`, `recorded_source`, `record_line`, `record_version`, `worktree`) | Refusal variants | `report.rs:507-579` per variant | yes | FLOWING (WINDOWS.md entry 8 stale) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Full gate (fmt, clippy, every test) | `scripts/check.sh all` (run once, log `target/gsd/10-verify-all.log`) | exit 0; `1809 tests run: 1809 passed (1 slow), 27 skipped`; last line `==> check.sh: all OK`. All 59 must-have tests named in the plans appear as PASS in the log | PASS |
| Supply-chain gate | `scripts/check.sh deps` | exit 0, `advisories ok, bans ok, licenses ok, sources ok` | PASS |
| Whitespace reason controls | `target/debug/wsx cut --scope 1 --allow-incomplete "" x` and `" \t "` outside a repo | exit 2, usage | PASS |
| VT / U+3000 / U+00A0 reason | same with `$'\v'`, `$'\u3000'`, `$'\u00a0'` | exit 3 (reaches repository discovery, like `"real reason"`) | FAIL (gap) |
| cut.v1 unchanged | `git hash-object --no-filters docs/json/cut.v1.schema.json` | `b0c38fbcb54a27c3861d88df4404ecfcafca7f80` | PASS |
| Container parity | `scripts/check-in-container.sh` | not re-run by this verifier; 10-12-SUMMARY reports exit 0 on `a2a7576` (1809 passed, 27 skipped) | SKIP (claim only) |

### Probe Execution

No probes are declared in the plans or summaries, and the repository has no `scripts/*/tests/probe-*.sh`. Step 7c: not applicable.

### Requirements Coverage

| Requirement | Source plans | Status | Evidence |
|-------------|--------------|--------|----------|
| PRCUT-04 | 10-03, 10-12 | SATISFIED | SC1 |
| PRCUT-05 | 10-01, 10-08, 10-09, 10-10, 10-11, 10-12 | SATISFIED, with the 10-10 edge gap | SC2; check 1 and check 2; `--allow-incomplete` whitespace edge open |
| PRCUT-08 | 10-01, 10-06, 10-07, 10-08, 10-12 | SATISFIED | SC3 |
| PRCUT-09 | 10-01, 10-02, 10-04, 10-05, 10-12 | SATISFIED | SC4 |

All four phase IDs appear in plan frontmatter, and REQUIREMENTS.md maps no other ID to Phase 10. No orphans.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `src/cli/mod.rs` | 593 | ASCII-only blank check for `--allow-incomplete` (WR-02) | Blocker (must-have truth) | A meaningless reason is recorded; see Gaps |
| `src/cut/mod.rs` | 1318-1333 | holder check misses `rebase-merge/update-refs` (WR-01) | Warning | User's in-progress `rebase --update-refs` can fail to update the PR ref; no PR work lost |
| `.planning/WINDOWS.md` | 24-25 | entries 7 and 8 still `open` although the stubs are filled | Info | stale tracking record |
| 10-REVIEW-DISPOSITION.md | all | 9 findings `open`, none triaged | Info | operator triage pending |

No `TBD`, `FIXME` or `XXX` in any phase-modified file. `REMOTE_PLACEHOLDER` in `src/git/mod.rs` is a message constant, not a stub. The `#[cfg(test)]` candidate and hook seams in `src/cut/mod.rs` are absent from release builds.

### Human Verification Required

These are decisions, listed so they survive the `gaps_found` status.

1. **10-03 backstop: in-commit leak order.** Exercise one replayed commit with two personal paths and confirm byte order. No test does this today; the 10-03 summary says so too.
2. **10-09 backstop: multi-entry order.** Exercise two gaps and two landed commits and confirm `replay_range` order in `refusal.commits` and the record.
3. **WR-01 triage.** Fix (extend `pr_branch_holder` to read `rebase-merge/update-refs`, plus a contract test with a control) or record a deferral with its reason.

### Gaps Summary

One gap, one root cause: `--allow-incomplete`'s blank-reason check uses the ASCII definition of whitespace, so a reason made only of vertical tab or Unicode whitespace passes. The fix is a few lines in `src/cli/mod.rs` and two `tests/cli.rs` cases. No later phase in the milestone covers it, so it is not deferred.

**Override option.** If the operator decides ASCII whitespace is the intended definition, record that instead of fixing it, and change docs/cut.md's sentence to match:

```yaml
overrides:
  - must_have: "An empty or whitespace-only reason is a usage error, exit 2, before the repository is read"
    reason: "ASCII whitespace (space, tab, LF, FF, CR) is the intended definition"
    accepted_by: "<owner>"
    accepted_at: "<ISO timestamp>"
```

Everything else the goal names holds in code and in tests. On refusal, the leak, unclassified, unauthorized, unexplained, incomplete and existing-branch paths each return before the record blob and the ref transaction, with the temp worktree removed by `Drop`.

---

_Verified: 2026-12-14T01:05:00Z_
_Verifier: Claude (gsd-verifier)_
