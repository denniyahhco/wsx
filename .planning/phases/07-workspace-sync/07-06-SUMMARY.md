---
phase: 07-workspace-sync
plan: 06
subsystem: sync
tags: [sync, merge-conflict, merge-abort, worktree, shell-quoting, tracer, tdd]
status: complete

requires: ["07-05"]
provides:
  - "git::shell_path (shell_word's rule plus the space byte), re-exported beside shell_word"
  - "Repo::merge_head, Repo::unmerged_paths (diff --name-only --diff-filter=U -z, raw bytes), Repo::merge_abort"
  - "Git::is_own_worktree (canonical exact equality, the spawner's scrub rule)"
  - "git::Error::MergeNotAborted { worktree, problem }, kind merge_not_aborted, class git_failed (exit 6)"
  - "sync::Refusal::MergeConflict { paths, aborted }, kind merge_conflict; JSON aborted true/false"
  - "sync: pending_operation read immediately before merge_in; private failed_merge (ownership by MERGE_HEAD == tip) and abort_and_verify"
  - "Harness: conflicting_develop, conflict_from_feature, conflict_held_elsewhere; scenarios conflict_from_feature_worktree and conflict_in_workspace_worktree; contract cases conflict_aborted and conflict_left"
affects: [07-07, 07-11]

estimate:
  tokens: 81000
  tasks: 2
actuals:
  tokens: 14355
  tasks: 2
  commits: 4
plan_head_before: 0efe0837b35f65b81b480fcdb1e96420a44bed7f
plan_head_after: 3993374de8deee567205c4c227a921cbf4fbeb3c

tech-stack:
  added: []
  patterns:
    - "A failed sync merge is this run's only when MERGE_HEAD in the holder names exactly the tip, given no operation was pending there immediately before merge_in; the exit code is never consulted"
    - "An abort in another worktree is followed by three reads (no pending operation, no unmerged path, workspace ref at its previous tip); any failure is merge_not_aborted"
    - "A printed command naming a worktree path goes through git::shell_path, never shell_word"

key-files:
  created: []
  modified:
    - src/git/quote.rs
    - src/git/merge.rs
    - src/git/spawn.rs
    - src/git/mod.rs
    - src/exit.rs
    - docs/exit-codes.md
    - src/sync/mod.rs
    - src/sync/report.rs
    - tests/harness/sync.rs
    - tests/harness/contract.rs

key-decisions:
  - "failed_merge takes the merge's argv as an eighth parameter (with a reasoned expect(clippy::too_many_arguments)) so its unclassified case is git_failed with the real argv"
  - "On a merge conflict the human report still prints the local fast-forward line, since the conflict prose has no closing clause naming it"
  - "conflict_in_workspace_worktree pins the oracle's stderr to ' * branch            develop    -> FETCH_HEAD', the only stable line it prints there"

requirements-completed: []

coverage:
    human_judgment: false

duration: 31min
completed: 2026-12-06
---

# Phase 7 Plan 06: Merge conflicts in sync Summary

A conflicting sync merge started from another worktree is now aborted in the workspace worktree and the abort is checked. A conflict in wsx's own worktree is left in git's state. In both cases wsx exits 1 and names the files. It never aborts a merge it did not start: ownership is judged by MERGE_HEAD, never by git's exit code.

## Accomplishments

- **Task 1 (tracer):** wsx re-reads the workspace worktree for a pending operation immediately before `merge_in`. If one is found, it refuses with `OperationInProgress` and leaves that worktree untouched. `failed_merge` judges a failed merge as wsx's own only when `MERGE_HEAD` names exactly the integration tip. A conflict judged that way, in another worktree, goes through `merge --abort`, followed by three checks: no pending operation, no unmerged path, and the workspace ref back at its previous tip. A failed check is `merge_not_aborted` (exit 6). The report names the files and prints `cd W' && wsx sync`, with `W'` produced by `git::shell_path`. A refused merge writes no record.
- **Task 2:** in wsx's own worktree the same conflict becomes `MergeConflict { aborted: false }`. git's state is left as the merge made it, and the fix printed is `git merge --continue`.
- The tracer gate re-ran the scenario end to end after GREEN and it passed. Both scenarios match on the Rust side, and the oracle side of the in-place conflict matches the same outcome (Parity).

## TDD Evidence

- **Task 1 RED:** `scripts/check.sh test -E 'test(=sync::conflict_from_feature_worktree::rust)'` exited 100. `gsd_run check tdd-red-evidence target/gsd/07-06-red-evidence.json --raw --pick verdict` printed `RED_EVIDENCE_OK`. Semantic assessment: the run failed on the planned assertions. The exit code was expected 1 and got 6, because git's merge failure took the git_failed path. work's index held `src/a.txt` at stages 1 and 2 with `MERGE_HEAD` pending, and stderr held git's failure instead of the conflict report.
- **Task 2 RED:** `scripts/check.sh test -E 'test(=sync::conflict_in_workspace_worktree::rust)'` exited 100. `target/gsd/07-06-red-evidence-2.json` printed `RED_EVIDENCE_OK`. Semantic assessment: the exit code was expected 1 and got 6, and stderr lacked the left-in-place report. The checkout state already matched `mid_merge`.
- **Negative control** for `pending_merge_of_the_tip_is_refused_before_merge_in`: the pre-merge `pending_operation` read was removed for one run, and the test then failed with `Refused(MergeConflict { aborted: true })` where `OperationInProgress { Merge }` was expected. Without that read, the user's merge of the same tip would have been aborted. The read was restored before the GREEN commit.
- **Oracle stderr pin (Task 2):** one observed oracle run printed only the fetch lines on stderr: `From <remote>`, ` * branch            develop    -> FETCH_HEAD`, `   c8cd224..f4a707b  develop    -> origin/develop`. The pin is the FETCH_HEAD line. Its stdout carried `CONFLICT (modify/delete): src/a.txt deleted in origin/develop and modified in HEAD.` and `Automatic merge failed`, which matches the plan.
- **remove_a's tick** is 3. The comparator accepts it in both scenarios, so it was confirmed by the observed run, not chosen to make the test pass.

## Task Commits

1. **Task 1 RED:** `d5fb409` test(07-06): pin the abort of a conflict in another worktree
2. **Task 1 GREEN:** `2254f30` feat(07-06): abort a conflicting sync merge made in another worktree
3. **Task 2 RED:** `2c12766` test(07-06): pin a conflict left in the workspace worktree
4. **Task 2 GREEN:** `3993374` feat(07-06): leave a conflict in the workspace worktree for the user

Gate: `scripts/check.sh all` exited 0 after each GREEN commit. The last line of `target/gsd/07-06-all.log` is `==> check.sh: all OK`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] failed_merge has an eighth parameter, the merge's argv**
- **Found during:** Task 1
- **Issue:** the planned 7-parameter signature has no way to build the unclassified case's `Error::GitFailed`, because 07-03 names the merge's argv in that error and failed_merge does not receive the message. An eighth parameter trips `clippy::too_many_arguments` under `-D warnings`.
- **Fix:** an added `argv: Vec<OsString>` parameter and an `#[expect(clippy::too_many_arguments, reason = ...)]`. The return type stays `Result<Outcome, git::Error>`.
- **Files modified:** src/sync/mod.rs
- **Commit:** d5fb409, 2254f30

**2. [Rule 3 - Blocking] RED stubs carried a temporary dead_code expectation**
- **Found during:** Task 1 RED
- **Issue:** with the stub bodies the plan specifies, the new functions and variants are unused in the binary, and clippy `-D warnings` refuses that. The RED commit is gated on clippy.
- **Fix:** each unwired item got `#[cfg_attr(not(test), expect(dead_code, reason = "RED: wired by the GREEN commit"))]` in the RED commit. The GREEN commit removed every one of them; `rg 'RED: wired' src` is empty.
- **Commit:** d5fb409, 2254f30

**3. [Rule 2 - Correctness] the fast-forward line is printed on a merge conflict**
- **Found during:** Task 1
- **Issue:** the plan requires the earlier local fast-forward to be reported on a conflict. `local_line` suppressed it on every refusal, and the conflict prose has no closing clause to name it.
- **Fix:** `local_line` also prints for `MergeConflict`. The report tests assert it as the first diagnostic.
- **Commit:** 2254f30

**4. [Scope] the left-in-place prose landed in Task 1**
- `Refusal::MergeConflict` carries `aborted`, so Task 1's exhaustive `conflict_lines` already needed the `aborted: false` text. As a result, `conflict_left_names_continue_and_abort` passed in Task 2's RED, as a 07-03 report test once did. Task 2's RED target, the scenario, failed as planned.

**5. [Wording] abort_and_verify on a deleted workspace ref**
- When the workspace ref no longer exists, the problem text is "the workspace branch no longer exists". The plan's "moved to <hex>" has no id to print in that case.

**6. [Wording] the hook in pending_merge_of_the_tip_is_refused_before_merge_in**
- The hook unsets `$(git rev-parse --local-env-vars)`, the repo-local variables git sets for hooks. Unsetting every `GIT_*` variable would also drop the scratch's hermetic `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_NOSYSTEM`.

Note: in its own worktree, after the failed merge wsx runs three read-only git children (MERGE_HEAD, the worktree's git dir for the pending-operation markers, and the unmerged paths) and one canonicalize. The plan text says "the two reads", but its own contract lists those reads. Nothing is written there.

## Threat Flags

None. The new surface, `git merge --abort` in another worktree, is T-07-16 and T-07-33, and both are mitigated as planned.

## Self-Check: PASSED
