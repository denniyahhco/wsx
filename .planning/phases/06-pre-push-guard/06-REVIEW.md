---
phase: 06-pre-push-guard
reviewed: 2026-11-20T18:30:00Z
depth: deep
files_reviewed: 3
files_reviewed_list:
  - src/git/range.rs
  - tests/harness/guard.rs
  - docs/guard.md
findings:
  critical: 0
  warning: 0
  info: 3
  total: 3
  necessity: 0
status: issues_found
---

# Phase 06: Code Review Report

**Reviewed:** 2026-11-20T18:30:00Z
**Depth:** deep
**Files Reviewed:** 3
**Status:** issues_found

## Summary

Scope: the 06-07 gap-closure change (f81b3f9..HEAD): `--ignore-submodules=none` added to `PATHS_ARGS`, its D-07 pin, the `ignored_gitlink_at_a_personal_path_is_refused` direct test with its fixture, and one sentence in docs/guard.md.

No blocker or warning was found. The fix is correct and necessary, measured on git 2.56.1 in a scratch repository: with a `.gitmodules` mapping `.planning` with `ignore = all`, `git diff-tree -r --raw` prints no record for an added gitlink; `--ignore-submodules=none` restores it, also through the exact `--stdin -z -r -t --root --raw --diff-merges=first-parent` shape `commit_paths` uses. Plain `diff-tree` (no `.gitmodules`) prints the record whether or not `-c diff.ignoreSubmodules=all` or `-c submodule.planning.ignore=all` is set, so those two settings cannot hide a gitlink from this read on their own.

Cross-file trace: `PATHS_ARGS` is used only by `Repo::commit_paths` (range.rs:145, 147) and the range.rs tests; nothing indexes it by position, so the length change from 15 to 16 is safe. Every other `diff-tree` call in `src/` (reads.rs:335, 760, 801; range.rs:630, 670, 743, 813, 885, 1171) is test code. The tip-tree read uses `ls-tree` (trees.rs:74), which submodule ignore settings do not affect. The test's controls are sound: the first control shows the setting is live, the second shows the flag restores the record, `feature/clean` is a negative control showing `.gitmodules` alone does not cause a refusal, and the SUMMARY records the subject failing at RED with `Some(0)`.

Necessity: checked against `necessity-review.md`. The new guard is needed, because the state it covers was reproduced above, so there are no necessity findings.

## Narrative Findings (AI reviewer)

## Info

### IN-01: The D-07 pin checks that the flag is present, not that it wins

**File:** `src/git/range.rs:511-521` (`d07_problems`), `src/git/range.rs:363-375`
**Issue:** `d07_problems` checks `args.contains(flag)`. git applies `--ignore-submodules` last-wins: `diff-tree --ignore-submodules=none --ignore-submodules=all` printed no `.planning` record in the scratch measurement. An edit that appends `--ignore-submodules=all` (or `--relative` after `--no-relative`, which is the same pattern and already existed) still passes `paths_args_pin_the_d07_flags`. `guard::ignored_gitlink_at_a_personal_path_is_refused` would still catch the gitlink case, so the leak would not ship unseen. That is why this is Info.
**Fix:** In `d07_problems`, also report any later `--ignore-submodules=` value other than `none`, for example by forbidding every `--ignore-submodules` argument except the exact pinned one:
```rust
let overridden = args.iter()
    .filter(|arg| arg.starts_with("--ignore-submodules") && **arg != "--ignore-submodules=none")
    .map(|arg| format!("forbidden {arg}"));
```

### IN-02: The refusal assertion pins one hit, not both commits

**File:** `tests/harness/guard.rs:1632-1638`
**Issue:** The fixture makes two commits that each touch `.planning` (add, then remove), and docs/guard.md says the report lists every hit. The assertion only checks that the stderr contains one `.planning (touched by commit ` line. A regression that reads only one of the two records (for example, only deletes) still passes. The first control also covers only the remove commit (`feature/gitlink~1..feature/gitlink`).
**Fix:** Resolve both commit ids (`feature/gitlink~1` and `feature/gitlink`) and assert that each appears in a `.planning (touched by commit <id>)` line. Alternatively, accept the current single-hit pin and say in the doc comment that it is deliberate.

### IN-03: The test covers only an untracked `.gitmodules` in the primary worktree

**File:** `tests/harness/guard.rs:1450-1487`, `docs/guard.md:22-24`
**Issue:** The docs claim `submodule.<name>.ignore` "in `.gitmodules` or config" is turned off. The test exercises only an untracked worktree `.gitmodules`. A committed `.gitmodules` read from HEAD (bare repository, or `cwd = git_dir` in `commit_paths`) and a `.git/config` `submodule.<name>.ignore` that overrides a `.gitmodules` entry are not exercised. The flag should cover them, because git's `--ignore-submodules` sets the override for all per-submodule config, but that is unverified here: only the untracked-`.gitmodules` case was measured. This rests on judgement, so it is Info.
**Fix:** Optional: add one fixture variant that commits the `.gitmodules` and sets `submodule.planning.ignore=all` in local config, asserting exit 1, so the docs sentence is pinned as written.

---

_Reviewed: 2026-11-20T18:30:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
