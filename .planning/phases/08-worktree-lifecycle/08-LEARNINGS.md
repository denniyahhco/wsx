---
phase: 08
phase_name: "Worktree lifecycle"
project: "wsx"
generated: "2026-12-10"
counts:
  decisions: 8
  lessons: 8
  patterns: 6
  surprises: 6
missing_artifacts:
  - "08-UAT.md"
---

# Phase 08 Learnings: Worktree lifecycle

## Decisions

### The record is the branch's fork, and moves with a fast-forward (D-30)
`refs/wsx/new/<branch>` is the branch's fork from the workspace branch, not the commit it was created from. When `wsx update` or a `wsx new` re-run fast-forwards a branch whose tip, read before the fast-forward, equals its record, the record moves to the new tip by compare-and-swap with a reflog reason (`RECORD_MOVE_REASON`). The first-parent absorbed fallback was not taken.

**Rationale:** Closes WR-03 (issue 49): a plain workspace commit brought in by a fast-forward update was counted as the branch's own by rm's landed check. The one test the record move broke pinned the old record value, so the fallback's trigger never held.
**Source:** 08-CONTEXT.md (D-30), 08-12-SUMMARY.md

### "No commits of its own" means tip equals record (D-31)
For a recorded branch, unstarted means its tip equals its record, not that its tip is an ancestor of the workspace tip. A started branch gets a `--no-ff` merge from `wsx update` and is reported started by a `wsx new` re-run; an update merge absorbs only what it brought in.

**Rationale:** The ancestor test also holds for a branch whose own commits reached the workspace through `wsx land` or a hand merge; fast-forwarding it let rm remove an unlanded branch (issue 50).
**Source:** 08-CONTEXT.md (D-31), 08-13-SUMMARY.md

### A merge-landed branch edited later is landed kind `merge`, rm schema v2 (D-32)
When every own commit is on the integration ref because it was merged there and a later integration edit changed one of its paths, `wsx rm` removes it with landed kind `merge`. rm's JSON moves to `rm.v2.schema.json`; v1 is not edited.

**Rationale:** External review (pi finding 3, issue 55) showed `Landed::Commits` was returned by a vacuous `.all()` over an empty unlanded list; the owner chose a new honest kind over refusing.
**Source:** 08-CONTEXT.md (D-32), 08-22-SUMMARY.md, 08-REVIEWS.md

### The merge step re-reads the holder's branch before and after the merge (D-33)
`wsx update` and `wsx land` re-read the holder worktree's branch just before and just after the merge child. A switch before refuses `not_checked_out` with nothing merged; a merge that ran on another branch is reported `merge_unverified` naming that branch, nothing undone.

**Rationale:** Codex's suspected finding (issue 64): another git process could switch the holder between validation and the merge child. The residue, a switch inside git's own start-up, is reported, not prevented.
**Source:** 08-CONTEXT.md (D-33), 08-23-SUMMARY.md

### Squash matching by patch-id survives a later integration edit (D-22)
A branch whose change landed through a squash still counts as landed when a later integration edit touches the same lines; the content fallback does not override a patch-id match.

**Rationale:** Owner answer to research's challenge on D-16's third case; only a concurrent edit inside the squashed hunk's context before the squash refuses.
**Source:** 08-CONTEXT.md (D-22)

### The squash base never holds one of the branch's own commits
The squash step's combined patch starts at the newest absorbed entry from which none of the branch's own commits is reachable, else the fork (`landed::squash_base`).

**Rationale:** CR-02 / issue 51: a land merge already holding own commits was used as the base, so a branch whose earlier change was never squash-landed was removed. The operator chose the verifier's narrow rule (devflow_ask 2026-12-09) with no CONTEXT change.
**Source:** 08-14-SUMMARY.md, 08-14-PLAN.md

### rm deletes refs under one prepared ref transaction, from the main worktree
rm's branch and record deletes run in the main worktree (`Repo::delete_ref_in`), and removal happens under a prepared ref transaction (`src/git/transaction.rs`) that keeps the integration ref locked and re-checks the worktree still holds the branch; `wsx new` writes branch and record in a transaction too.

**Rationale:** CR-01 / issue 48 (rm from inside its own worktree removed the worktree, then failed and kept the refs) and codex finding 5 / issues 59, 60 (integration-ref race, branch-ref lock leaving refs after worktree removal, `new` leaving a branch without a record).
**Source:** 08-12-SUMMARY.md, 08-20-SUMMARY.md, 08-21-SUMMARY.md, 08-VERIFICATION.md

### IF-02's devflow control widened to any same-command, same-exit run
Any devflow-layout control running the same command with the same expected exit satisfies the IF-02 no-agent-files rule, not only a parity case (phase-5 D-15 widened).

**Rationale:** `new`'s devflow case is `fixed:` for the oracle's directory name, so it had no qualifying run and all four IF-02 registry tests failed; decided by the operator.
**Source:** 08-04-SUMMARY.md, STATE.md

---

## Lessons

### Each landed-check fix closed its exact sequence and a longer one followed
Four successive history shapes let `wsx rm` remove a branch whose change was not on the integration ref: a fast-forward update over a plain workspace commit (WR-03, issue 49, 08-12); `wsx land` then `wsx update` (issue 50, 08-13); a later change squash-landed after land and update while the earlier one was not (CR-02, issue 51, 08-14); then a change made in a merge commit while resolving an update conflict, and a hand fast-forward onto the land merge (issues 53, 56, 08-15), found only by the external review.

**Context:** Each fix was tested against the sequence that exposed it; the next reviewer built a longer sequence (more land/update/merge steps) that the same absorbed/fork reasoning missed. The class, not the instance, was the defect.
**Source:** 08-12-SUMMARY.md, 08-13-SUMMARY.md, 08-14-SUMMARY.md, 08-15-SUMMARY.md, 08-VERIFICATION.md

### The plan checker caught a real rm bug before execution
The 08-12 plan checker found the land-then-update case: a `wsx land` `--no-ff` merge absorbed whole by a later fast-forward update made rm see no own changes. The plan made the executor reproduce it once and file it (issue 50) rather than fix it in that plan; 08-13 fixed it under D-31.

**Context:** Found by reading the absorbed rule, not by a test; it needed an owner decision (D-31) to fix.
**Source:** 08-12-PLAN.md, 08-12-SUMMARY.md, 08-13-SUMMARY.md

### The external review found twelve defects after verification had passed
Codex and pi (challenge lens, at fb4d86c) produced findings filed as issues 53-64 after 08-VERIFICATION had passed at 5/5: merge-commit blindness (`own_commits` used `--no-merges`), patch-id erasing whitespace and path spacing, a vacuous `commits` verdict, assume-unchanged/skip-worktree edits deleted without `--force`, submodule directories, a ref race and partial failures, a prunable worktree giving a raw io error, contract mismatches in `new` and `checked_out_elsewhere`, tests that could not fail, and a concurrent checkout during merge.

**Context:** Both lanes independently reproduced the merge-commit and whitespace findings; each was then closed by a fix commit naming its issue and tests the verifier saw fail without the fix.
**Source:** 08-REVIEWS.md, 08-VERIFICATION.md

### `git patch-id --stable` is not equality of change
It erases whitespace (`  - one` and ` - one` give the same id) and whitespace in diff headers (`ab` matches `a b`). A patch-id match now counts only when the normalized diff text is identical.

**Context:** D-22 relies on patch-id to accept squashes after later edits, so a false match let rm remove a whitespace-significant change (YAML, Python, Makefile indentation).
**Source:** 08-REVIEWS.md, 08-16-SUMMARY.md, STATE.md

### End-to-end tests that take an early return cannot pin the path they name
`rm_after_squash_merge` and the land/update/land contract test put identical content on integration, so the landed check returned `content` before patch-ids were computed; removing squash matching left them green. `update_no_gsd_repo` expected only `no_change(0)`, so an update that did nothing passed.

**Context:** Mutation A (integration patch-ids emptied) and mutation B (run_update returns success) were needed to show the new 08-17 tests bite.
**Source:** 08-REVIEWS.md, 08-17-SUMMARY.md, 08-VERIFICATION.md

### git's own clean checks do not protect what wsx promises
`git status` and `git worktree remove` both miss edits hidden by assume-unchanged or skip-worktree and files inside an uninitialised submodule directory; an initialised submodule blocks removal even under wsx's `--force`. rm's dirt check now counts flagged paths and filled gitlinks.

**Context:** rm deletes, so it must count what git ignores; sync's dirty rule, which never deletes, stays tracked-only by design.
**Source:** 08-REVIEWS.md, 08-18-SUMMARY.md, 08-VERIFICATION.md

### The plan checker does not run plan-embedded shell
The scratch-clone auto-maintenance race (#43) in the 06-06 plan's control block got through because checker and reviews do not execute plan shell; the executor hit it.

**Context:** Recorded in the #43 attribution while fixing it in 08-02.
**Source:** 08-02-SUMMARY.md

### A planned mutation can turn a test red on the wrong assertion
08-20's planned mutation (commit before removal) made the integration-lock test fail on the exit code, not on origin/develop's value; the orchestrator replaced it with dropping the integration-ref Verify, which failed on the intended assertion.

**Context:** A red test proves the fix only when it fails on the assertion the fix is about.
**Source:** 08-20-SUMMARY.md

---

## Patterns

### Binary measurement with a pre-fix binary and a control
Reproduce each invariant through the built binary in a scratch fixture: subject on HEAD (refuses), the same subject on a pre-fix build from `git archive` (removes), and a control on HEAD (removes). Opposite verdicts on the same history show the refusal comes from the fix.

**When to use:** Verifying any safety invariant whose failure is silent data loss.
**Source:** 08-VERIFICATION.md

### Revert-the-fix table for every review finding
In a scratch `git archive` copy, reverse-apply each fix commit's `src/` diff and run each subject alone with `--no-tests=fail -E 'test(=…)'`; where the patch no longer applies, run at the fix's parent (RED commit). Discard a pass where the revert failed.

**When to use:** Closing a batch of review findings, to show each test fails without its fix.
**Source:** 08-VERIFICATION.md

### Issue with attribution before every fix commit
File the bug with an `## Attribution` section (introducing commit via `git log -S`/`git blame`, who, why it got through, "unknown" where unsettled) before the GREEN commit; the fix commit names the issue.

**When to use:** Every `fix(...)` commit; bash-command-guard refuses one without it.
**Source:** 08-12-PLAN.md, 08-14-SUMMARY.md, 08-VERIFICATION.md

### A git child that outlives a worktree removal runs in the main worktree
A git command run after `git worktree remove` takes an explicit directory that survives the removal (the first `git worktree list` entry), never the worktree the repo was discovered from.

**When to use:** Any command that removes the worktree it may be running in.
**Source:** 08-12-SUMMARY.md

### Measured fallback with a stop rule
A plan ships its preferred approach and names a fallback taken only for a measured reason, plus a stop rule (if the fallback also fails a control, neither ships and the run reports both measurements).

**When to use:** Gap closures where the owner accepted one approach but its side effects are not yet measured.
**Source:** 08-12-PLAN.md, 08-12-SUMMARY.md

### Schema bump as a new pinned file
A change to a JSON contract is a new `<name>.v<N+1>.schema.json` with its own pin; the old file and pin stay.

**When to use:** Any change to a command's `--json` output shape (rm v2 under D-32).
**Source:** 08-22-SUMMARY.md, 08-VERIFICATION.md

---

## Surprises

### Verification passed 5/5 while the rm invariant still had holes
08-VERIFICATION passed 5/5 after 08-14; the external review then found twelve defects, several of which let rm delete unlanded or unsaved work, and the phase needed nine more plans (08-15..08-23).

**Impact:** Phase grew from 14 to 23 plans; re-verification required binary-level reproductions and a revert table.
**Source:** 08-VERIFICATION.md (re_verification), 08-REVIEWS.md

### Harness scenario names carry a `::rust` suffix
`worktree::rm_after_squash_merge` and the other scenario names in the plan matched no test (nextest exit 4); the registered names are `worktree::<name>::rust`.

**Impact:** `--no-tests=fail` caught it; every later run used the suffixed names.
**Source:** 08-17-SUMMARY.md

### A planned fixture made `wsx sync` stop on an add/add conflict
08-17's counterpart (upstream adds `src/n.txt` with other content) conflicted on sync, so the test never reached `wsx rm`; the orchestrator changed the fixture so origin/develop never receives `src/n.txt`.

**Impact:** Stop rule fired; expectation unchanged, fixture changed.
**Source:** 08-17-SUMMARY.md

### A literal schema version failed 46 contract tests at once
`rm_result` asserted `schema_version == 1`, so the D-32 bump failed 46 rm contract tests, all on that one assertion.

**Impact:** The literal moved to 2, still exact; no other expectation changed.
**Source:** 08-22-SUMMARY.md

### Sourcing the GSD resolver markdown as shell hung the executor
The executor sourced a GSD markdown file as a shell script; its fence line started an interactive bash that hung, and the three shells were killed by PID.

**Impact:** No repository state affected; ran the on-PATH `gsd_run` instead.
**Source:** 08-03-SUMMARY.md

### The container gate failed for lack of disk on the mac runner
The first 08-12 container gate failed because the mac runner had no disk space; the executor stopped at a checkpoint instead of running locally, the operator freed space and the rerun passed.

**Impact:** 08-12 took 127 min wall clock, including the wait.
**Source:** 08-12-SUMMARY.md
