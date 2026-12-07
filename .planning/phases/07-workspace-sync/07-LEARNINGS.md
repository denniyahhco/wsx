---
phase: 07
phase_name: "Workspace sync"
project: "wsx"
generated: "2026-12-07"
counts:
  decisions: 8
  lessons: 6
  patterns: 4
  surprises: 5
missing_artifacts:
  - "07-UAT.md"
---

# Phase 07 Learnings: Workspace sync

## Decisions

### The record is the last merged integration commit, in refs/wsx/synced/<workspace branch> (D-01/D-02/D-03)
Sync records the integration commit it merged, trusts the first sync (no record), and refuses with exit 1 when the fetched tip no longer descends from the record; the user's override is a printed `git update-ref`.

**Rationale:** WSYNC-04 exists to refuse a rewritten integration branch; a record ref is the only state that survives between runs.
**Source:** 07-CONTEXT.md, 07-04-SUMMARY.md

---

### The record is written only after the workspace branch is verified to hold wsx's two-parent merge (D-10)
Sync re-reads the holder's list, checks and tip after the fetch and after the local fast-forward, reads the holder's HEAD as the last child before `git merge`, and writes the record only if the branch holds the merge with parents exactly previous tip and fetched tip (`merge_unverified`, exit 6, otherwise).

**Rationale:** Round-1 plan review showed a branch switch during the 120 s fetch could merge into the wrong branch and record a tip the workspace never received.
**Source:** 07-CONTEXT.md, 07-REVIEWS.md, 07-11-SUMMARY.md

---

### One sync at a time per repository, with the fetched tip pinned
A second `wsx sync` refuses at once with `sync_in_progress` while another holds `<git common dir>/wsx/sync.lock`; a killed sync's lock is released by the kernel; sync merges the tip its own fetch printed.

**Rationale:** Round-1 review: two concurrent syncs could both pass the ancestry check and merge a second lineage.
**Source:** 07-REVIEWS.md, 07-12-SUMMARY.md

---

### An interrupted sync's merge is carried into the record
`carried_record` replaces the record with an unrecorded sync merge past it whose integration parent descends from the record, so a merge that landed without its record write cannot let a later rewrite through.
**Rationale:** Round-2 finding N1: a later rewrite descending from the older record would merge beside the first merge.
**Source:** 07-REVIEWS.md, 07-12-SUMMARY.md, 07-09-SUMMARY.md

---

### Ownership of a failed merge is judged by MERGE_HEAD, never by git's exit code
A merge is wsx's own only when MERGE_HEAD names exactly the integration tip; from another worktree it is aborted and the abort checked, in the workspace worktree git's conflict state is left (`git merge --continue`). wsx never aborts a merge it did not start.

**Rationale:** Round-1 critical: a second sync could abort another sync's or the user's merge.
**Source:** 07-06-SUMMARY.md, 07-REVIEWS.md

---

### Untracked-file refusals are classified from a 3-way merge-tree diff, not a 2-tree diff
`Repo::untracked_overwrites` diffs the `merge-tree --write-tree` result against the workspace tip with plumbing `diff-tree`, counts file-versus-directory collisions both ways, and is read only on git merge's exit 2.

**Rationale:** Round-1 major: a 2-tree intersection missed file-vs-directory collisions (exit 6 instead of D-08's exit 1) and could blame paths the merge never writes.
**Source:** 07-REVIEWS.md, 07-07-SUMMARY.md

---

### A failed `git merge --abort` in another worktree is `merge_not_aborted` (07-13)
`abort_and_verify` maps every error of `Repo::merge_abort` to `MergeNotAborted` naming the worktree and `git -C <worktree> status`; wsx retries nothing and removes no lock.

**Rationale:** The gap found by code review WR-02; the plan's contract covered a failed check after the abort, not the abort child's own failure.
**Source:** 07-13-SUMMARY.md, 07-VERIFICATION.md

---

### Review findings stay open and carry into an inserted fix phase
All 11 review findings (WR-01..WR-05, IN-01..IN-06) are recorded `open`; the phase passed 105/105 with WR-05 judged a warning, not a failed must-have.

**Rationale:** The verifier judged them outside the must-haves; none is triaged to fixed, skipped or deferred.
**Source:** 07-REVIEW-DISPOSITION.md, 07-VERIFICATION.md

---

## Lessons

### The post-execution external code review found three majors that the plan reviews and the GSD code review had not
agy (Gemini 4 Neon) reproduced against the built binary: (1) the rewrite override deadlocks when the integration branch is rolled back to an ancestor, because `carried_record` replaces the explicit record with the pre-rollback merge's parent and the same `git update-ref` is printed forever; (2) a checked-out diverged or ahead local integration branch is reported `stale_checked_out` because `holder_of` runs before the ancestry check, and the test `integration_branch_being_rebased_is_not_moved` passes only because of that ordering; (3) an untracked file inside an untracked nested git repository falls through to `git_failed` (exit 6) instead of `untracked_would_be_overwritten` (exit 1). pi (DeepSeek Flash) found four minors and no major. These are filed as GitHub issues #11-#13 in denniyahhco/wsx; #7-#18 are all the open sync bugs, slated for an inserted phase 7.1.

**Context:** Three plan-review rounds (07-REVIEWS.md rounds 1-3) and 07-REVIEW.md (one file, src/sync/mod.rs, 4 warnings and 6 infos) listed none of the three. The review excluded the already-filed #7-#10. Verification scored 105/105 before this review ran. The issue numbers #11-#13 and the 7.1 plan come from the invoking task; the artifacts name only #7-#10.
**Source:** 07-REVIEWS.md, 07-VERIFICATION.md, 07-REVIEW.md

---

### A passing verifier and a clean gate do not cover what an independent reproduction finds
The verifier passed at 105/105 and the suite, container gate and mutation pass were green at the fixed head, yet the external review reproduced three majors in already-mutated, already-tested code.

**Context:** The mutation pass leaves no survivor in sync's decisions, but a mutant exists only where a test could observe it: an ordering bug that a test accidentally depends on (Gemini finding 2) is invisible to it.
**Source:** 07-VERIFICATION.md, 07-REVIEWS.md, 07-13-SUMMARY.md

---

### The codex lane was blocked on the code review
OpenAI's cybersecurity filter blocked both the scoped prompt and a bare "code-review this diff" prompt, each after reading more than 100k tokens, so the executed-diff review ran on two lanes (agy, pi).

**Context:** One completed lane is the floor, so the review counted; a dropped lane does not count towards it.
**Source:** 07-REVIEWS.md

---

### Adversarial plan review caught the concurrency and ownership holes before any code existed
Round 1 listed three criticals (check-then-act around the fetch, a `# stash N` status header read as bad output, a scenario that cannot pass registry validation) and six majors; round 2 found N1-N6, including the interrupted-sync second lineage. Plans 07-11 and 07-12 exist to close them.

**Context:** Round 2 status: C3, M1, M2, M4-M7 fixed in both lanes; C1, C2 and M3 only partly.
**Source:** 07-REVIEWS.md, 07-11-SUMMARY.md, 07-12-SUMMARY.md

---

### The failed-abort gap came from a plan contract with no rule for the abort child's own failure
07-13 attributes it to 2254f30 (07-06 executor): the plan gave a rule for a failed check after the abort, none for the abort itself, its one test fed a wrong previous tip so the abort succeeded, and the mutation pass cannot see an error path no test reaches.

**Context:** Whether any plan-review lane considered the abort's own failure is recorded "unknown".
**Source:** 07-13-SUMMARY.md

---

### Docs and human output drifted from the code on refusals after the fetch
`docs/sync.md` says `dirty_worktree` fetched nothing and `untracked_would_be_overwritten` changed nothing, but both can run after the fetch and local fast-forward; human output drops a stale or diverged local integration branch on those refusals; the `io` row names only the lock.

**Context:** Reported independently by agy (finding 7) and pi (findings 1, 2, 4), and as IN-01, IN-02, IN-05 in the code review.
**Source:** 07-REVIEWS.md, 07-REVIEW-DISPOSITION.md

---

## Patterns

### RED commit with stubs, tracer gate, then GREEN, with a control that removes the variable
Each task is a RED commit then a GREEN commit; the filter control (test name plus `X`) must exit 4 "no tests to run"; 07-13 pairs the failing test (index.lock held) with `own_conflict_elsewhere_is_aborted` (no lock) and a recorded failing run before the fix.

**When to use:** Any bug-fix plan whose test could pass for the wrong reason.
**Source:** 07-13-SUMMARY.md, 07-VERIFICATION.md

---

### A scenario's oracle side records what the oracle was observed to do
Where the plan's claim about the oracle was wrong (develop fast-forwarded in `integration_rewritten_refused`; exit 0 in `dirty_workspace_refused`), the Recorded outcome uses the observed behaviour with a comment giving the reason, and the Rust expectation is unchanged.

**When to use:** Porting a command whose predecessor is the parity reference.
**Source:** 07-04-SUMMARY.md, 07-05-SUMMARY.md

---

### A gap-closure plan that changes a mutated file re-runs the saved pass under its own output names
07-13 re-ran 07-10's selection at 374103d (299 listed, 261 caught, 1 missed, 37 unviable), and the saved checks must still refuse the old result with "tested mutants differ from the listed ones".

**When to use:** Any plan that touches a file a prior mutation result covers.
**Source:** 07-13-SUMMARY.md, 07-VERIFICATION.md

---

### Fix the failure mode at the contract: one error kind per recovery, naming the fix
Failures that leave state behind carry their own kind (`merge_not_aborted`, `merge_timed_out`, `merge_unverified`, `sync_in_progress`) with a Kinds row in docs/exit-codes.md in the same commit as the variant, and the refusal prose is quoted in docs/sync.md rather than paraphrased.

**When to use:** Adding an error kind that a user must act on.
**Source:** 07-07-SUMMARY.md, 07-09-SUMMARY.md, 07-13-SUMMARY.md

---

## Surprises

### Plan 10's mutation pass took 293 minutes
Two full passes of about 2 h each; the 7200 s bound would have killed the rerun (125 min under load average near 20 on 4 cores) and was raised to 14400 s.

**Impact:** Mutation passes dominate plan time (07-13 took 111 min, 97 of them the pass).
**Source:** 07-10-SUMMARY.md, 07-13-SUMMARY.md

---

### The oracle behaved differently from the plan's claim in two scenarios
`oracle's develop:develop` fast-forwarded because the fixture's local develop never took the new commit; the oracle also exited 0 on a dirty workspace.

**Impact:** Both scenarios record observed oracle behaviour rather than the planned one.
**Source:** 07-04-SUMMARY.md, 07-05-SUMMARY.md

---

### A planned test passed without exercising the thing it tested
`fetch_turns_terminal_prompts_off` passed without wsx's override because the scratch environment already set GIT_TERMINAL_PROMPT=0; and the parsed fetch flag position was wrong because a fast-forward line starts with two spaces.

**Impact:** The snapshot sets GIT_TERMINAL_PROMPT=1, and the parser reads the first byte followed by a space against an allowlist.
**Source:** 07-02-SUMMARY.md

---

### A locked holder with a missing directory is not pruned by `git worktree prune`
Measured on the host: the stale-worktree fix was wrong for a locked holder, so it keeps exit 5 but says to unlock first.

**Impact:** The D-12 fix text depends on the lock state, not only on the missing directory.
**Source:** 07-05-SUMMARY.md

---

### The upload-pack wrapper broke fetch when the body wrote to stdout
`git merge` inside the test wrapper printed "Auto-merging ..." into upload-pack's protocol stream (`bad line length character: Auto`).

**Impact:** The `during_fetch` body and the reference-transaction helper run as `{ body } >&2`.
**Source:** 07-11-SUMMARY.md
