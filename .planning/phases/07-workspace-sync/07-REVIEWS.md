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


---

# Phase 7 plan review, round 2

Snapshot of feature/phase-07 at eadcf83. Lanes: agy (gemini-4-neon-high) with a round-1 status check; codex
(gpt-6.2-sol): the first two attempts were DROPPED (OpenAI cyber filter tripped on the lane's own lock probes), the
third ran with a plain code-review prompt. DeepSeek lane SKIPPED (peak hours). "Verified" = reproduced by the
orchestrator, or by the lane with a git 2.56.1 probe it reports.

## Round 1 status (agy, spot-checked by codex)
Fixed: 2 (stash header), 3 (scenario class), 4 (mid-rebase fast-forward), 5 (stale when L == T), 8 (contract cases).
Partly fixed: 1 (concurrency: see C1, C2, M4), 6 (symbolic refs: see M1), 7 (untracked classifier: see M2),
9 (paths: see M7).

## Critical

C1. **Signing failure leaves the workspace worktree mid-merge (both lanes; verified by orchestrator).** With
   `commit.gpgsign=true` and a failing signer, `git merge --no-edit --no-ff` exits 128 with MERGE_HEAD = T. 07-06's
   ownership rule (`own` = exit 1 and MERGE_HEAD == T, 07-06-PLAN.md:113-119) treats it as a pre-existing operation:
   no abort, git's error dropped, exit 1 dirty_worktree "nothing was fetched or merged". This repo's own policy sets
   commit.gpgsign. Establish ownership from state proven before merge_in (no MERGE_HEAD under the lock), not the exit
   code; test a failing signer from the holder and from a sibling worktree.
C2. **Wrong-branch merge is still possible (codex; verified from the plan text).** 07-11's own test
   `branch_switched_after_the_checks_is_unverified` (07-11-PLAN.md:230) expects `refs/heads/elsewhere` to hold
   wsx's merge: the holder check runs before the local fast-forward, and verification after the merge protects only
   the record. Re-check the holder after the fast-forward, immediately before merge_in, and make the test require
   both branches unmoved.
C3. **The fetch can move the local integration branch past the rewrite guard (codex; verified by orchestrator with
   controls).** Git applies the remote's configured fetch refspecs as an opportunistic update alongside the explicit
   destination. With a `remote.origin.fetch` entry mapping into refs/heads/*, the planned fetch (07-02-PLAN.md:183)
   force-moved local develop to the rewritten history; with the default refspec it did not; with `--refmap=` it did
   not. Add `--refmap=` and a test with such a refspec configured.

## Major

M1. **Record destination checked only after the merge (both lanes).** A dangling symbolic
   `refs/wsx/synced/<w>` is skipped by for-each-ref (src/git/refs.rs:128-132), so 07-04's SymbolicRef refusal never
   fires and the post-merge record write fails exit 6 after branches moved (agy reproduced). A kept record for a
   deleted `workspace/dev` blocks creating `refs/wsx/synced/workspace/dev/sub` the same way (codex). Check the
   record ref can be written (symbolic-ref probe, D/F prefix collision) before anything moves, and decide the prefix
   layout.
M2. **Untracked-overwrite classifier runs on any failed merge (both lanes).** 07-07-PLAN.md:85-101 runs
   untracked_overwrites without requiring git's exit 2; an index.lock failure or a `merge.verifySignatures` rejection
   (exit 128) with an unrelated untracked path is reported as exit 1 untracked_would_be_overwritten. Gate on exit 2 and
   add the negative control.
M3. **A configured merge strategy can drop the integration changes (codex).** `branch.<w>.mergeOptions=-s ours` makes
   the planned merge exit 0 with the expected parents and none of T's changes; the parent check (07-11-PLAN.md:120)
   accepts it and the next sync reports up to date. Pin the strategy on the merge argv and test the resulting tree.
M4. **A killed sync's fetch can still write during the next run (codex).** The lock dies with wsx, but its git fetch
   child can update the tracking ref while a second sync holds the lock (07-11-PLAN.md:140); the planned test makes the
   orphan exit first (07-11-PLAN.md:265). Re-read the tracking ref after taking the lock or bind T to this run's fetch
   output, and let the orphan's fetch complete in the test.
M5. **previous_record on pre-fetch refusals is unspecified (agy).** 07-11-PLAN.md:150 says SyncInProgress reports
   "the record fields as 07-03 reads them before any fetch", but 07-03 now reads the record after the fetch.
M6. **Post-fetch refusals say "nothing was fetched or merged" (both lanes).** 07-03-PLAN.md:160, 07-05-PLAN.md:143-146
   reuse the pre-fetch messages for refusals 07-11 and 07-06 now return after the fetch or the local fast-forward.
M7. **rebasing_branch lookup crashes on a locked, deleted, detached worktree (agy).** 07-05-PLAN.md:115 lacks the
   "path exists" guard step 5 has (07-05-PLAN.md:126); git emits no `prunable` line for a locked worktree.

## Minor (agy)
- 07-04-PLAN.md:199, 218 state an oracle outcome for integration_rewritten_refused (develop fast-forwarded) that
  tests/oracle/sync-workspace.sh:29 cannot produce (no `+`, so local develop stays).
- 07-10-PLAN.md:74 mutants listing check for src/git/spawn.rs always matches; check for run_output_within and run_sync.
- 07-11 Task 4 test needs a drop guard for the lock-holder child; JsonCase/SchemaCase need a field to hold the lock;
  verified_merge should say what an absent workspace ref gives; 07-07-PLAN.md:121 still says shell_word;
  07-01-PLAN.md:153 Field order differs from tests/harness/outcome.rs:1029-1048.


---

# Phase 7 plan review, round 3 (last round under Tier A)

Snapshot of feature/phase-07 at b1ca955. Lanes: agy (gemini-4-neon-high) and codex (gpt-6.2-sol), both with a plain
code-review prompt. DeepSeek lane SKIPPED (peak hours). Lanes report git 2.56.1 probes for their findings.

## Round 2 status
Fixed (both lanes agree): C3, M1, M2, M4, M5, M6, M7.
C1: fixed in 07-06 (ownership no longer needs exit 1); 07-07-PLAN.md:99 still says "exit 1 with MERGE_HEAD exactly T"
  and must be brought in line (agy minor, codex partly fixed).
C2: agy fixed; codex partly: the holder is re-checked after the fast-forward, but a branch switch after that last
  check still lands the merge on the other branch and is only detected afterwards (07-11-PLAN.md:102, 187, 227).
M3: partly fixed (both lanes): an inherited GIT_CONFIG_PARAMETERS in the holder's own worktree overrides the
  GIT_CONFIG_COUNT override and `--strategy=ort`; `-s ours` there still drops T's changes (07-02-PLAN.md:237,
  src/git/spawn.rs:411-418).

## New: critical
N1. **An interrupted sync can admit a second lineage (codex).** If the merge lands and sync dies before the record
   write, the record stays at the older tip; a later rewrite that descends from that older tip passes the next run's
   ancestry check and merges beside the first merge. The killed-run test covers only interruption during the fetch.
   (07-04-PLAN.md:92, 07-11-PLAN.md:112, 07-12-PLAN.md:161)

## New: major
N2. Local fast-forward uses a worktree list taken before the record probe; a checkout of develop appearing in between
   is moved by update-ref, leaving that worktree's index dirty (codex; 07-11-PLAN.md:97, 07-03-PLAN.md:150).
N3. A graft file added during the fetch flips the rewrite check: sync checks grafts before the fetch, then runs plain
   merge-base (codex; 07-05-PLAN.md:134, 07-02-PLAN.md:124, src/git/range.rs:194).
N4. Timeout recovery text (`git reset --merge`) leaves a merge that committed before a post-merge hook timed out
   (codex; 07-07-PLAN.md:109).
N5. untracked_overwrites uses porcelain `git diff --name-only`, which `diff.ignoreSubmodules=all` blinds to an added
   submodule: exit 6 instead of exit 1 (agy; use diff-tree; 07-07-PLAN.md:91).
N6. Test helper hold_sync_lock opens a relative `--git-common-dir` against the runner's cwd and locks the wrong
   repository (agy; 07-12-PLAN.md:106-109).

## New: minor
- Missing rebasing holder gives not_checked_out, D-12 wants stale_worktree (codex; 07-05-PLAN.md:117).
- D-09 does not say whether it guarantees the message passed to git or the final subject after a commit-msg hook (codex).
- Report::fetched hard-coded true at steps 4 and 6 although there is no fetch without a base remote (agy).
- parse_fetch_porcelain flag check as a denylist; allowlist instead (agy).
- lock_left_by_a_killed_run_is_released: spawn_child takes &Env; Drop must also release the wrapper (agy).
- symlink_metadata passes a broken symlink to rebasing_branch; check is_dir (agy).
