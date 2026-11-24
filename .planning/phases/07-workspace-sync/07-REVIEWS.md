---
phase: 7
reviewers: [agy gemini-4-neon-high, codex gpt-6.2-sol]
lens: adversarial
tier: A (merge automation, new refs/wsx/ namespace)
round: 1
reviewed_at: 2026-11-24
---

# Phase 7 plan review, round 1

Two lanes on a git archive snapshot of feature/phase-07 at 79b5593. Full lane output kept in the session scratch
directory; this file is the consolidated, verified list. "Verified" = reproduced by the orchestrator, or by the lane
with a git 2.56.1 probe it reports.

## Critical

1. **Concurrency / check-then-act around the fetch (both lanes).** Holder, in-progress and dirty checks run before
   the fetch (up to 120 s) and are not re-checked before the merge (07-03-PLAN.md steps 2-7).
   - A branch switch in the holder worktree during the fetch makes `merge_in` merge into the wrong branch, exit 0,
     and 07-04 then records a tip the workspace branch never received (violates D-10). Codex reproduced it.
   - Two concurrent syncs both pass the ancestry check against the same record; the second merges a lineage that
     does not descend from the first's tip and only then fails the record CAS (exit 6). The workspace now holds the
     second lineage that WSYNC-04 exists to refuse. Codex reproduced it. The stale-CAS test (07-04) checks only
     the record.
   - The step-7 abort path (07-06, 07-07) runs `merge --abort` whenever `pending_operation(W)` is Merge, without
     proving its own `merge_in` started that merge: a second sync can abort another sync's or the user's merge.
   Fix direction: serialise syncs per workspace branch (a lock), re-check holder branch, dirtiness and in-progress
   state after the fetch, verify after the merge that refs/heads/<workspace> moved to a commit containing T before
   writing the record, and abort only a merge this run started.
2. **`git status` parser rejects `# stash N` (agy; verified by orchestrator).** With `status.showStash=true` and any
   stash, the 07-05 STATUS_ARGS print `# stash 1`, which 07-05 treats as GitBadOutput (exit 6) on a clean tree.
   Add `--no-show-stash` (or skip `#` headers) and a test with a stash and the config set.
3. **`sync::untracked_would_be_overwritten` cannot pass registry validation (agy; verified against
   tests/harness/scenario.rs:415-438).** Class::Regression requires a refusal outcome (refs Unchanged, no new commits);
   the planned expectation has refs Exactly{..} and new_commits [feat_b]. Reclassify (Fixed with a Recorded oracle
   side fits) or change the expectation.

## Major

4. **Fast-forwarding a local integration branch mid-rebase (both lanes; codex reproduced).** Step 5 (07-03) protects
   only worktree entries whose branch is that ref; a rebasing branch shows detached, and `rebasing_branch` (07-05)
   is applied only to the workspace holder. update-ref then moves develop under the rebase.
5. **Stale report when L == T (agy).** Step 5 checks "checked out" before "L == T", so a worktree on develop already at
   T is reported stale on every run. Order the equality check first and add the negative control.
6. **Symbolic refs followed by update-ref (both lanes; codex reproduced).** 07-02 update_ref has no `--no-deref` and
   07-03/07-04 ignore RefRecord.symref: a symbolic refs/wsx/synced/<b> or refs/heads/<integration> moves another
   branch. Refuse symbolic records/branches and pass `--no-deref`.
7. **Untracked-overwrite classifier (both lanes; both reproduced).** The 2-tree diff/ls-files intersection (07-07)
   misses file-vs-directory collisions (falls to exit 6 instead of D-08's exit 1) and can blame paths the 3-way merge
   never writes. Classify from git's own refusal output or a 3-way merge-tree, not a 2-tree diff.
8. **Contract cases that cannot reach their intended exit (agy; verified against contract.rs).** 07-03 `not_configured`
   via `unset_source_branch` leaves a sole workspace candidate that model::resolve infers (exit 0, not 3); use the
   `two_candidates` shape. 07-05 `grafted` reuses `clean_input`, whose pre-push args make `sync` exit 2.
9. **Paths in printed recovery commands (agy; shell_word range verified at src/git/quote.rs:55).** `shell_word`
   rejects spaces and non-ASCII, so a worktree path with a space gives `fix: null`; MergeNotAborted/MergeTimedOut
   print `W.display()` unquoted. Locked worktrees whose directory is gone carry no `prunable` line (verified), so
   D-12's exit 5 is missed and Io exit 6 results. `--git-path` LF-splitting breaks on a newline in the repo path.

## Minor

10. Fetch without `--no-tags` can create tags, contradicting D-04 "integration branch only" (codex reproduced).
11. 07-10 freshness control compares commits, not the working tree (codex); mutation scope omits
    `Git::is_own_worktree` and `run_sync` (agy, speculation).
12. 07-06 `oracle_stderr` pin on the conflict scenario matches a fetch line, not the conflict (agy).
13. ROADMAP SC4 still says "a `fixed:` scenario" while D-17 proves it as parity (agy); record the reading in ROADMAP
    or the plan, per the operator's SC4 answer.

## Suspected

- An askpass/SSH helper may outlive the fetch deadline: `collect`'s timeout kills only the git child (codex; it saw a
  hook outlive a killed git, the helper case is untested).
- `CheckoutExpect::mid_merge` assumes no other file merged cleanly into the index (agy, speculation on reuse).
