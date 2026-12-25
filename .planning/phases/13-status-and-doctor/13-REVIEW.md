---
phase: 13-status-and-doctor
reviewed: 2026-12-25T06:45:19Z
depth: deep
files_reviewed: 39
files_reviewed_list:
  - README.md
  - docs/cut.md
  - docs/exit-codes.md
  - docs/guard.md
  - docs/json/README.md
  - docs/json/doctor.v1.schema.json
  - docs/json/status.v1.schema.json
  - docs/status.md
  - docs/worktree.md
  - src/check/mod.rs
  - src/check/report.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/record.rs
  - src/doctor/mod.rs
  - src/doctor/report.rs
  - src/git/config.rs
  - src/git/mod.rs
  - src/git/range.rs
  - src/git/reads.rs
  - src/git/spawn.rs
  - src/guard/pre_commit.rs
  - src/main.rs
  - src/model/mod.rs
  - src/status/mod.rs
  - src/status/report.rs
  - src/worktree/landed.rs
  - src/worktree/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/doctor.rs
  - tests/harness/hooks.rs
  - tests/harness/if02_runtime.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/status.rs
findings:
  critical: 1
  warning: 9
  info: 4
  total: 14
  necessity: 0
status: issues_found
---

# Phase 13: Code Review Report

**Reviewed:** 2026-12-25T06:45:19Z
**Depth:** deep
**Files Reviewed:** 39
**Status:** issues_found

## Summary

Reviewed `wsx status` and `wsx doctor` against `623af44`, following calls into `src/git/patches.rs`,
`src/git/merge.rs`, `src/git/worktrees.rs`, `src/git/refs.rs`, `src/worktree/rm.rs` and `src/sync/mod.rs`,
which are outside the file list. For `tests/harness/contract.rs` only the phase's diff was read.

One blocker: `wsx status` contacts the network and writes objects in a partial clone. The other findings
are mostly answers that read better, or more certain, than the repository is.

What held up: `status` and `rm` gave the same verdicts in every history the contract test covers;
`doctor` carries `check`'s problems unchanged; names in the report are C-quoted and names in commands are
shell-quoted; a repeated `status` and `doctor` run changed no file in a full clone.

"Reproduced" means run in a scratch repository with git 2.56.1 and the existing `target/debug/wsx`, which
is newer than the last commit touching `src`. "Read only" means not run. The test suite was not run, and no
finding was checked by mutating the source.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: `wsx status` fetches from the remote in a partial clone, and fails offline

**Classification:** BLOCKER
**File:** `src/status/mod.rs:216-224`; cause in `src/git/merge.rs:468-486` and `src/git/patches.rs:394-411`
**Evidence:** Reproduced.
**Issue:** The landed check's git children run without `--no-lazy-fetch`. In a `--filter=blob:none` clone
with one `wsx new` branch and unfetched upstream blobs, `GIT_TRACE` showed `diff-tree --stdin -p` start
`git fetch origin ... --filter=blob:none --stdin` twice, and then `git maintenance run --auto --detach`.
The object store grew. `check` and `doctor` made no fetch in the same clone. With the remote unreachable,
`status` exits 6 (`git_failed`) and reports nothing. This breaks the phase boundary ("neither writes,
fetches"), the module doc ("Every read is local") and `docs/status.md:5`. The children predate this phase and
`wsx rm` shares them, but `status` is the first command to run them under a no-fetch promise.
**Fix:** Turn lazy fetching off for the whole run, next to the existing replace-ref setting, so no child can
be missed:
```rust
// Git::with_lazy_fetch_off sets GIT_NO_LAZY_FETCH=1 on every child.
let git = &git.with_replace_objects_off().with_lazy_fetch_off();
```
That alone turns the fetch into exit 6, so also give a branch whose blobs are absent a `not_judged` reason of
its own (for example `missing_objects`). D-28 says any error but a timeout fails the run, so that part needs
a decision. The schema is unreleased and can still take the value. Add the test described in WR-09.

## Warnings

### WR-01: Doctor says healthy while Git skips both wsx hooks

**Classification:** WARNING
**File:** `src/doctor/mod.rs:200-206`, `src/git/config.rs:455`
**Evidence:** Reproduced.
**Issue:** The registration read covers only `hook.wsx-pre-*`. With `hook.pre-commit.enabled=false` or
`hook.pre-push.enabled=false`, `git hook list` shows wsx's hook as `event-disabled`, and `doctor` prints
"healthy, no problems found" with exit 0. A commit on protected `develop`, refused before, then succeeded,
and so did a push of personal paths. `docs/guard.md:70` calls these keys the user's policy and says the
*installer* does not report them. Nothing says the diagnostic command should stay silent too.
**Fix:** Read the two event keys as well and report a disabled event, as a problem or at least as a line that
keeps the verdict from reading "healthy". D-13 ties doctor to the installer's classification, so choosing
between the two is the operator's call.

### WR-02: Doctor says healthy in an unconfigured repository, where the push guard checks nothing

**Classification:** WARNING
**File:** `src/doctor/report.rs:71-100`, `src/doctor/report.rs:128-141`
**Evidence:** Reproduced.
**Issue:** With `wsx.sourceBranch` unset, one candidate branch and the hooks registered, `doctor` prints only
"healthy, no problems found". In the same repository `wsx pre-push` says "not configured for wsx ... so
nothing was checked" and let personal paths through. `wsx check` prints a notice to run `wsx init`, and
`status` marks the branch as inferred. Doctor's human output drops this; only the JSON has
`configured: false`. It also drops check's notice that `core.hooksPath` was not judged (read only).
**Fix:** Print both notices from `check::report` in doctor's human output. If unconfigured should be a
problem with exit 1, that extends D-10's list and needs a decision.

### WR-03: Doctor gives the wrong fix when the workspace is only behind

**Classification:** WARNING
**File:** `src/doctor/mod.rs:227-237`, `src/doctor/report.rs:122`
**Evidence:** Reproduced.
**Issue:** After an upstream-only edit of `README.md` and a fetch, `check` says to run `wsx sync` first,
because the difference may be the integration branch's own. `doctor` discards
`check::Report::integration_merged` and says only "undeclared change to a shared file: README.md (move it to
the integration branch, or declare: modified README.md)". Following it declares a change the user never made,
which becomes a `stale_modified` problem after the next sync.
**Fix:** Keep `integration_merged` in `doctor::Report` and print check's guidance line before the divergence
findings when it is false. Share the text with `check::report::human`.

### WR-04: The fix doctor prints for a hook conflict leads to a second refusal

**Classification:** WARNING
**File:** `src/doctor/report.rs:114-118`; same advice in `src/cli/mod.rs:1361-1366`
**Evidence:** Reproduced for `repeated` and `foreign`.
**Issue:** For a repeated record or one with a changed value, doctor lists only that key and says to run
`git config --unset-all <key>`, then `wsx install-hooks`. That leaves three of the four records, which
`classify_registration` calls `partial`, so `install-hooks` refuses with exit 1. The user has to run doctor
again and remove the other three. `docs/status.md` gives the same steps.
**Fix:** Make the advice complete, for example "remove every `hook.wsx-pre-commit.*` and
`hook.wsx-pre-push.*` record (`git config --remove-section hook.wsx-pre-commit`, and the same for
pre-push)", or print the remaining keys too. Test that following the printed steps ends in `installed`.

### WR-05: A corrupt branch ref is reported as "no commit yet" or "gone"

**Classification:** WARNING
**File:** `src/status/mod.rs:249-256`, `src/status/mod.rs:296-298`, `src/status/mod.rs:354-364`
**Evidence:** Read only.
**Issue:** `refs_by_name` uses `list_refs`, whose own doc (`src/git/refs.rs:223-229`) says it skips corrupt and
dangling refs and that a caller must not treat a missing entry as absence. Status does: a worktree on such a
branch reads "the branch has no commit yet", a PR branch reads `pr_branch_exists: false`, a source reads
`source_exists: false` with `source_moved: null`. D-09 and D-26 made the same case an error for cut records
because the answer would be false.
**Fix:** When a branch that a worktree or a cut record names is not in the listing, ask `Repo::exact_ref`.
Only `ExactRef::Absent` means unborn or gone; a failure is the run's error or its own reason.

### WR-06: A worktree created during the run is reported with false facts

**Classification:** WARNING
**File:** `src/status/mod.rs:214-215`, `src/status/mod.rs:231-234`
**Evidence:** Reproduced with a git wrapper that ran `wsx new` just before `git worktree list`.
**Issue:** Refs are listed before the worktrees and the cut records. A branch made in between appears as
"feature/late (not recorded) / not judged: the branch has no commit yet". Both statements are false, and the
next run says "made by wsx, merged". By the same order a cut finished in between reads as "PR branch gone"
(read only). Status is meant to be polled while other agents run `wsx new` and `wsx cut`.
**Fix:** List the worktrees, then read the cut records, then list the refs last. That removes both cases for
new branches. The `exact_ref` re-check of WR-05 covers what is left.

### WR-07: Status says no branch is checked out in a worktree that is mid-rebase

**Classification:** WARNING
**File:** `src/status/mod.rs:259-261`, `src/status/mod.rs:274-277`, `src/status/report.rs:129-148`
**Evidence:** Reproduced; the cut heading is read only.
**Issue:** While `feature/x` stops on a rebase conflict, status shows its worktree as "no branch" and does not
mention `feature/x` anywhere. `wsx rm feature/x` names that same worktree as holding the branch and refuses,
since `rm` counts a rebasing worktree through `sync::is_rebasing`. A cut of the branch would be listed under
"cuts of branches in no worktree". The contract fixture `every_worktree` has no such entry, and
`docs/status.md` does not mention the case.
**Fix:** For a detached entry with a directory, read `Repo::rebasing_branch` and report the branch with a
`rebasing` marker, or at least a separate `not_judged` reason. Add the state to `every_worktree`.

### WR-08: One worktree wsx may not read makes the whole report fail

**Classification:** WARNING
**File:** `src/status/mod.rs:369-375`
**Evidence:** Reproduced.
**Issue:** `is_missing` handles `NotFound` and `NotADirectory` only. With a linked worktree under a directory
of mode 000, status exits 6 with "Permission denied" and prints nothing about any other worktree, branch or
cut. `git worktree list` works in that repository. D-05 and D-25 aim for a bad worktree directory not to fail
the run.
**Fix:** Report the entry with its presence unknown (`missing: null` with a reason) and continue. Do not
report it as missing, which would be a guess.

### WR-09: No test covers the no-fetch and one-resolve promises

**Classification:** WARNING
**File:** `tests/harness/contract.rs:8694`, `tests/harness/contract.rs:10226`, `tests/harness/status.rs:29-46`
**Evidence:** Read only.
**Issue:** The harness scenario uses a full clone with no recorded branch, so it cannot see CR-01, and the
child-recording test checks only `GIT_NO_REPLACE_OBJECTS`. No test uses a partial clone or fails on a fetch
child. Likewise nothing fails if `check::run_on` in status or doctor is replaced by `check::run`, which
resolves the model a second time and is what D-23 forbids.
**Fix:** In the recording-git test, use a `blob:none` clone with a recorded branch and fail on any nested
`fetch` (the current wrapper hides nested calls). In the same log, assert the number of children only
`model::resolve` spawns, for status and for doctor.

## Info

### IN-01: The landed check writes temporarily into `.git/objects`

**Classification:** WARNING (info tier)
**File:** `src/git/patches.rs:150-160`, reached from `src/status/mod.rs:320`
**Evidence:** The changed directory time is reproduced; the cause is read only.
**Issue:** For a branch with a `wsx update` merge, `status` changes the modification time of `.git/objects`.
It does not for a branch without one, and `check` and `doctor` do not. `diff-tree --remerge-diff` keeps its
temporary objects there. No file remains and status still exits 0 when the directory is read-only, but
"nothing is ... written" is not strictly true.
**Fix:** Narrow the wording in `src/status/mod.rs` and `docs/status.md:5` to "leaves no change".

### IN-02: A new branch with no work reads "landed (no changes)"

**Classification:** WARNING (info tier)
**File:** `src/status/report.rs:78-86`
**Evidence:** Reproduced.
**Issue:** D-07 wants a branch with no work to read "as 'no changes' and not as landed work". The line is
"merged, landed (no changes)", so a reader or a `grep landed` counts a branch created a second ago as landed.
The method is shown and the JSON value is distinct, so this is wording.
**Fix:** Print "merged, no changes of its own" for `Landed::NoChanges`.

### IN-03: In a bare repository doctor does not see one-off hook config that install-hooks sees

**Classification:** WARNING (info tier)
**File:** `src/doctor/mod.rs:121-125`
**Evidence:** Reproduced with `GIT_CONFIG_COUNT`; `git -c` goes through the same scrub (read only).
**Issue:** With `hook.wsx-pre-commit.enabled=false` passed for one run, `install-hooks` refuses it as foreign
and `doctor` says healthy. In a non-bare repository doctor reports it. It affects one invocation and no saved
state.
**Fix:** Note it in `docs/status.md`, or classify with a helper that keeps the config variables.

### IN-04: A broken cut record behind a symlinked directory would read as not cut

**Classification:** WARNING (info tier)
**File:** `src/cut/record.rs:281` (`read_listed_and_loose`), `src/cut/record.rs:319` (`loose_names`)
**Evidence:** Read only, as instructed; git was not measured.
**Issue:** The walk treats a symlinked directory as one entry and does not enter it. If git's own listing
follows the link, intact records behind it are read, but a corrupt one is skipped by git and never found
here. Neither git nor wsx creates such a link, so it takes a hand-made repository.
**Fix:** Refuse any symlink to a directory under `refs/wsx/cut` as `cut_record_invalid`, naming it.

## Executor points judged

| Point | Verdict |
|---|---|
| 13-04 symlinked directory | Real but contrived: IN-04 (read only) |
| 13-04 broken `packed-refs` entry | No defect found by reading. The code turns a listed entry whose object is missing into `cut_record_invalid`, and a failed listing into an error. Whether git silently drops any packed entry was not measured |
| 13-05 GREEN commit is `perf` | Not a code defect |
| 13-05 integration tip in the shared-patch key | Not a defect. Each cache lives for one run on one model, so the tip cannot vary |
| 13-01 one resolve, no fetch untested | Real: WR-09. The missing no-fetch test hid CR-01 |
| 13-06 corrupt branch shown as gone | Real: WR-05 (read only) |
| 13-06 reads can mix mid-run | Real: WR-06 (reproduced) |
| 13-06 bare main entry | Works: listed as "no branch (main)", exit 0 (reproduced) |
| 13-06 non-UTF-8 path | No defect found by reading; still untested |
| 13-13 one-off record in a bare repository | Real, minor: IN-03 (reproduced) |
| 13-08 mid-rebase worktree | Real: WR-07 (reproduced) |
| 13-08 real git timeout | No defect found by reading. Both halves map `GitTimedOut` to `timed_out`; still untested |
| 13-08 grafted recorded branch | Works: a graft that made plain git call the branch merged left status at "not merged, not landed" (reproduced); still no test |
| 13-08 branch without a worktree | Documented in `docs/status.md:112` |

---

_Reviewed: 2026-12-25T06:45:19Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
