---
phase: 06-pre-push-guard
verified: 2026-11-20T13:57:50Z
status: gaps_found
score: 5/6 must-haves verified
covered_files:
  - .planning/phases/06-pre-push-guard/06-01-PLAN.md
  - .planning/phases/06-pre-push-guard/06-01-SUMMARY.md
  - .planning/phases/06-pre-push-guard/06-02-PLAN.md
  - .planning/phases/06-pre-push-guard/06-02-SUMMARY.md
  - .planning/phases/06-pre-push-guard/06-03-PLAN.md
  - .planning/phases/06-pre-push-guard/06-03-SUMMARY.md
  - .planning/phases/06-pre-push-guard/06-04-PLAN.md
  - .planning/phases/06-pre-push-guard/06-04-SUMMARY.md
  - .planning/phases/06-pre-push-guard/06-05-PLAN.md
  - .planning/phases/06-pre-push-guard/06-05-SUMMARY.md
  - .planning/phases/06-pre-push-guard/06-06-PLAN.md
  - .planning/phases/06-pre-push-guard/06-06-SUMMARY.md
  - docs/guard.md
  - src/cli/mod.rs
  - src/git/push.rs
  - src/git/range.rs
  - src/guard/mod.rs
  - src/guard/report.rs
  - tests/harness/guard.rs
covered_digest: "v4:sha256:45aa0bcd5e5767796d7341939262c1078b2c44d236fe96eafd26af79f3983420"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "No push carries a personal path to any branch except the workspace branch (phase goal; SC1 add-then-remove class)"
    status: failed
    reason: "The range read's diff-tree does not override submodule ignore settings. A range that adds and then removes a gitlink at a personal path, with .gitmodules ignore = all, passes the guard (exit 0, 'no personal path in 1 checked ref'). Reproduced through the built wsx binary; negative control without the ignore line refuses (exit 1). This is review finding WR-01."
    artifacts:
      - path: "src/git/range.rs"
        issue: "PATHS_ARGS (lines 49-65) lacks --ignore-submodules=none, so submodule.<name>.ignore from .gitmodules removes gitlink records from the range diff"
      - path: "tests/harness/guard.rs"
        issue: "No scenario with a gitlink at a personal path under ignore = all"
    missing:
      - "Add --ignore-submodules=none to PATHS_ARGS and to the paths_args_pin_the_d07_flags pin"
      - "Add a refused scenario: gitlink at exactly a personal path (e.g. .planning) added then removed in one range with .gitmodules ignore = all, plus its clean control"
human_verification:
  - test: "Judgment-tier prohibitions from 06-01..06-05 (no URL printed; no exit 0 on a failed read in a configured repo; no whole-history fallback; no local integration bound; no range read under grafts/shallow; no refusal of a delete or workspace push for grafts/shallow/missing integration; pinned v1 schema unchanged)"
    expected: "Each holds"
    why_human: "unverified-prohibition, human review recommended. Non-authoritative LLM verdict: each has a named test that passed in this run's full suite and none was contradicted by code read here; the fail-closed one is not contradicted by WR-01, which is a misread, not a failed read"
---

# Phase 6: Pre-push guard Verification Report

**Phase Goal:** No push carries a personal path to any branch except the workspace branch, including the pushes the oracle lets through, and the guard fails closed once a repo is configured
**Verified:** 2026-11-20T13:57:50Z
**Status:** gaps_found
**Re-verification:** No, initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: real git push with config-based hook refuses each named known-positive control; clean PR branch and workspace branch push | VERIFIED | `scripts/check.sh test` exit 0 this run (full suite once); scenarios new_branch_without_own_commits, merge_resolution_adds_personal_file, add_then_remove_in_one_range, rename_into/out_of_personal_path are rust_enabled in tests/harness/guard.rs |
| 2 | SC2: quoted, non-ASCII, non-UTF-8 and diff.relative-hidden names refused; oracle bypasses are fixed: scenarios | VERIFIED | fixed() cases in tests/harness/guard.rs (lines 282-1131); diff_relative_cannot_hide_a_path_from_a_subdirectory; suite green |
| 3 | SC3: fork layout, range bounded by old value and base-remote integration, never workspace refs | VERIFIED | fork_layout, remote_old_value_bounds_the_range, range_not_bounded_by_workspace_refs; suite green |
| 4 | SC4: unfetched object, injected internal error, missing manifest refuse with reason and fix; unconfigured exits 0; WSX_SKIP=1 says so; docs name --no-verify | VERIFIED | missing_manifest_object_refuses(_a_delete), contract skip cases; docs/guard.md:78,81 |
| 5 | SC5: every scenario has both controls; always-pass and always-refuse mutants caught | VERIFIED | target/gsd/06-06-mutants/mutants.out/caught.txt lists Report::refuses -> true/false and decide -> vec![]; pass head 3b0b5a6 equals last non-.planning commit; one missed mutant is in the equivalent allowlist with a measured reason |
| 6 | Goal: no push carries a personal path (the class SC1's add-then-remove control stands for) | FAILED | Gitlink at `.planning` added then removed with `.gitmodules` `ignore = all`: wsx pre-push exit 0. Same range without the ignore line: exit 1 naming `.planning` twice. A gitlink one level below an existing-or-new personal tree is still caught through the `-t` tree record; only a gitlink at exactly a personal path escapes |

**Score:** 5/6 truths verified (0 present, behavior-unverified)

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| git push hook | wsx pre-push | config-based hook, stdin refs | WIRED (real-push scenarios green) |
| guard::run | git::range commit_paths | diff-tree --stdin PATHS_ARGS | WIRED, but PATHS_ARGS honours submodule ignore (gap 1) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Full suite | scripts/check.sh test | EXIT=0 | PASS |
| WR-01 known positive | scratch repo, gitlink at .planning, ignore = all, stdin to wsx pre-push | exit 0, "no personal path in 1 checked ref" | FAIL |
| WR-01 negative control | same, no ignore line | exit 1, refuses | PASS (control bites) |
| Gitlink at .planning/sub, ignore = all | same | exit 1 via .planning tree record | PASS |

### Requirements Coverage

| Requirement | Status | Evidence |
|-------------|--------|----------|
| GUARD-01 | BLOCKED (partial) | Both checks run on every non-exempt ref; range check (b) misses a gitlink at a personal path under submodule ignore config |
| GUARD-02 | SATISFIED | NUL-framed raw paths, --no-relative; fixed: scenarios green |
| GUARD-03 | SATISFIED | Fail-closed scenarios and contract cases green; docs state WSX_SKIP=1 and --no-verify |

No orphaned requirements: REQUIREMENTS.md maps only GUARD-01..03 to Phase 6, and all three appear in plan frontmatter.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/git/range.rs | 49-65 | missing --ignore-submodules=none | Blocker | gap 1 |
| docs/guard.md | 54 | documented fix for a hit is itself refused (WR-02) | Warning | user follows the fix and is refused again |
| src/cli/mod.rs | 373-379 | --json refusal does not end stderr with the bypass hint (WR-03) | Warning | contradicts docs/guard.md:76 and 06-01's BYPASS_HINT-last truth for --json runs |
| src/guard/mod.rs | 202, 231 | None status defaults to Deleted (WR-04) | Info | latent fail-open, unreachable today |

No TBD/FIXME/XXX markers in src, tests or docs/guard.md.

### Human Verification Required

Judgment-tier prohibitions are flagged for review (see frontmatter); the LLM verdict on them is non-authoritative.

### Gaps Summary

One gap, from one root cause: the range diff honours `submodule.<name>.ignore`, so a pushed range can carry a tree entry at a personal path without the guard seeing it. The trigger is narrow (a gitlink at exactly a manifest path, plus `ignore = all`, added and removed within the range), but the phase goal is absolute and SC1 names add-then-remove as a class the guard must refuse. Fix: one flag in PATHS_ARGS, its pin, and a scenario with a clean control. No later phase covers it (Phase 10's leak audit is the cut, not the guard).

---

_Verified: 2026-11-20T13:57:50Z_
_Verifier: Claude (gsd-verifier)_
