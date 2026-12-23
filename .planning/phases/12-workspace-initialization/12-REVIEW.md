---
phase: 12-workspace-initialization
reviewed: 2026-12-23T17:28:41Z
depth: deep
reviewed_head: e1eeeae9df43652e3744a4cff5610bb57bde4de7
diff_base: 2d43178
external_fix_base: a8fa778fc76db6a06c8472dbe506d20a63da074d
files_reviewed: 7
files_reviewed_list:
  - docs/init.md
  - docs/json/README.md
  - src/cli/mod.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/report.rs
  - src/model/mod.rs
  - tests/harness/init.rs
findings:
  critical: 3
  warning: 1
  info: 0
  total: 4
  necessity: 0
status: issues_found
---

# Phase 12 Code Review Report

**Reviewed at** 2026-12-23T17:28:41Z

**Depth** Deep

**Files reviewed** 7

**Status** Issues found

## Summary

The Phase 12 advisory review covered the seven listed files from `2d43178` through `e1eeeae9df43652e3744a4cff5610bb57bde4de7`. The external fix round beginning at `a8fa778` accounts for the implementation and test changes. The earlier delta updates the schema versioning documentation. The review found three blockers affecting rollback guidance, post-commit recovery and symbolic-ref preservation, plus one warning about contradictory key states.

The review traced init CLI dispatch through preview and model resolution, temporary publication and holder settlement through Git, and config classification through both report formats. The existing [disposition ledger](12-REVIEW-DISPOSITION.md) records earlier issues, including #117. This review evaluates the fix-round delta against D-13, D-26, D-28, D-32 and D-34 through D-36.

`git diff --check 2d43178 HEAD` passed. The seven reviewed files have identical contents at `8d375fc` and the reviewed head. The [fix-round evidence](../../quick-batches/261222-pfr/EVIDENCE.md) records 1,977 passing tests and 27 skips on both host and pinned container. The findings below come from source inspection. This review ran no new runtime cases.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-06: Rollback can direct the user to remove the switched branch's tracked manifest

**Severity:** BLOCKER

**File:** `src/init/apply.rs:818-832`

**Related:** `src/init/report.rs:347-363`, `src/init/report.rs:429-433`, `src/init/apply.rs:1482`

**Issue:** Rollback returns `BranchMoved` before checking whether the current checkout tracks `.wsx.conf`. It can also return `UndoFailed` without establishing ownership. Both results can reach recovery advice that tells the user to unstage and delete the file. A holder may already have switched to a clean branch with its own tracked manifest while the workspace ref also moved. The rollback then preserves the file on disk, but following the advice removes the other checkout's tracked file and stages its deletion. The new test at `src/init/apply.rs:1482` holds the workspace ref fixed, so it exercises only the safe `TrackedManifest` advice.

**Fix:** Make `BranchMoved` and `UndoFailed` recovery ask the user to check the current branch, index and tracked status. Limit removal advice to paths whose ownership was established, and exercise the moved-ref and unknown-ownership outcomes in the existing rollback tests.

### CR-07: A successful manifest commit can return a Git failure when the holder's new HEAD is unborn

**Severity:** BLOCKER

**File:** `src/init/apply.rs:677-698`

**Related:** `src/init/apply.rs:628-634`, `src/git/commit.rs:107-119`, `docs/init.md:219-221`

**Issue:** Even after proving that the workspace branch holds the verified manifest commit, settlement reads the holder's branch and requires an object ID for an off-workspace HEAD. Git can successfully commit on the workspace branch and a post-commit hook can leave the holder on an unborn branch. The symbolic branch read succeeds, but the HEAD object lookup fails. The error escapes before `report.commit` is populated or any keys are written, so the CLI returns a generic failure with the manifest already published. The previous verified path returned directly, and the ordinary post-commit switch test covers a destination with a commit.

**Fix:** Treat a known unborn holder as having no competing commit, so the verified workspace result can proceed. If a genuine read failure leaves attribution uncertain, preserve the evidence about the published commit in the recovery result.

### CR-08: Temporary publication can still replace a workspace ref that became symbolic after preview

**Severity:** BLOCKER

**File:** `src/init/apply.rs:941-973`

**Related:** `src/model/mod.rs:1166-1174`, `src/git/transaction.rs:20-37`, `src/git/transaction.rs:42-56`

**Issue:** The symbolic-ref refusal uses the preview listing. Temporary publication later checks only the expected object ID and whether a worktree holds the branch. A symbolic workspace ref installed during the intervening commit can resolve to the same expected ID. The transaction's `no-deref` update then replaces the alias itself when it publishes, the same update behavior recorded on the external-review baseline. The alias target stays intact. The new symbolic-ref test covers an alias present before preview, leaving this publication path untested.

**Fix:** Check that the workspace ref is direct while the prepared transaction holds its lock. Abort and return a symbolic-ref refusal if it is symbolic, before committing the transaction or writing config.

## Warnings

### WR-20: Late config conflicts retain the conflicting key's preview state in text and JSON

**Severity:** WARNING

**File:** `src/init/apply.rs:288-303`

**Related:** `src/init/report.rs:475-482`, `src/init/report.rs:623-629`, `tests/harness/init.rs:3130-3173`

**Issue:** A publication-time conflict returns before updating the report's key entries. The existing harness changes `wsx.baseRef` from `develop` to `other` after the commit. The refusal records report `other`, while the key entry still reports `keep` with `develop` as the existing value. The text prints that preview value as the current value. This affects both the locked publication path and the all-keep scan. The test checks the refusal record and the disk value, so both contradictory outputs pass.

**Fix:** Refresh the affected key's state and value from the conflict records before returning the refusal. Extend the existing test to check the conflict state and current value in both output formats.

---

_Reviewed by Codex (gsd-code-reviewer), deep._

## Gap execution review at c5efeae

The local review covered the CR-06, CR-07 and CR-08 implementation and tests from `ec8aa7f` through `c5efeae`. It found a blocker in holder-state observation and two issues in the rollback guidance. The corrective commits `96c94fa` and `c5efeae` address those findings. The re-review of `83a3fc1..c5efeae` found zero blockers.

- The holder read compares the exact ref state or detached commit across samples. A disagreement results in the existing structured recovery without config writes. These are sampled reads.
- Recovery commands clear inherited Git context overrides before inspecting a linked holder. The tracked-manifest description states what the rollback left untouched.
- **WR-21** remains open. The inspection defaults to the holder's standard index, while same-worktree init can use an alternate index from `GIT_INDEX_FILE`.
- **WR-22** records a test coverage limit. Late symbolic observations and post-commit publication replies are exercised through controlled Git responses. The preflight test covers preservation of a real alias and its target.
