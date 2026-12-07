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

## External code review of the executed diff (2026-12-07)

Target: `git diff workspace/denniyahh...feature/phase-07` excluding `.planning/` and `graphify-out/`, 27 files, reviewed on a `git archive` snapshot. Lanes:
- agy (Gemini 4 Neon, high): completed.
- pi (DeepSeek Flash): completed.
- codex (GPT-6.2 Sol): dropped. OpenAI's cybersecurity filter blocked both the scoped prompt and a bare "code-review this diff" prompt, each time after reading more than 100k tokens.

Known and excluded (already filed): wsx #7, #8, #9, #10.

### Gemini (agy)
### Major

1. **Rewrite override deadlocks when the integration branch is rolled back to an ancestor**
   - **Where:** [src/sync/mod.rs](src/sync/mod.rs#L339-L352), [src/sync/mod.rs](src/sync/mod.rs#L445-L456); contradicts [docs/sync.md](docs/sync.md#L57-L66)
   - **Trigger:** `origin/develop` advances `T0 -> T1`; `wsx sync` merges `T1` into `workspace/dev` (creating a merge commit `M1` with subject `chore: sync develop into workspace/dev` and second parent `T1`) and records `T1`. Upstream then rolls back (force-pushes) `origin/develop` to `T0`. `wsx sync` refuses with `integration_rewritten` and prints `git update-ref refs/wsx/synced/workspace/dev <T0>`. The user runs that override command and runs `wsx sync` again (at `T0`, or even after a new commit `T2` is pushed on top of `T0`).
   - **What goes wrong:** `carried_record` runs `newest_sync_merge(workspace/dev, T0, message)`, which finds the pre-rollback sync merge `M1` (second parent `T1`). Because `T1 != T0` and `is_ancestor(T0, T1)` is true, `carried_record` replaces the explicit record `T0` with `T1`. The rewrite check then rejects `T0` (and any subsequent `T2` descending from `T0`) as not descending from `T1` and prints the exact same `git update-ref` command for `T0` again. While `origin/develop` stays at `T0`, no override command can unblock `wsx sync`.
   - **How found:** Reproduced against the built `wsx` binary (both at `T0` and after advancing `T0 -> T2`).

2. **Checked-out diverged or ahead local integration branch is misreported as `stale_checked_out`, and `integration_branch_being_rebased_is_not_moved` does not test what it claims**
   - **Where:** [src/sync/mod.rs](src/sync/mod.rs#L647-L660), [src/sync/mod.rs](src/sync/mod.rs#L1371-L1404); contradicts [docs/sync.md](docs/sync.md#L14-L17) and `LocalStatus::StaleCheckedOut` ([src/sync/mod.rs](src/sync/mod.rs#L203-L204))
   - **Trigger:** Local `develop` is checked out in a worktree (or being rebased there) and has commits `origin/develop` lacks (strictly ahead or diverged).
   - **What goes wrong:** `move_local` checks `holder_of` (line 650) before `repo.is_ancestor(git, &old, tip)` (line 654), so it returns `LocalStatus::StaleCheckedOut` instead of `LocalStatus::Diverged`. `wsx sync` prints `local develop is stale: it is checked out in <worktree>, so wsx did not fast-forward it to origin/develop` and emits `"status": "stale_checked_out"`, even though local `develop` is ahead/diverged and could not be fast-forwarded regardless of checkout.
   - **Test defect:** `integration_branch_being_rebased_is_not_moved` ([src/sync/mod.rs](src/sync/mod.rs#L1371-L1404)) commits `local` on `develop` and a separate commit `advance` on `source`, making `develop` diverged from `origin/develop`. Because `origin/develop` does not descend from `develop`, `move_local` would not move `develop` even without `holder_of`'s rebase detection; the test only gets `StaleCheckedOut` because of the check-order bug above.
   - **How found:** Reproduced the misreporting against the built `wsx` binary; test defect found by reading.

3. **Untracked file inside an untracked nested git repository is misclassified as `git_failed` (exit 6) instead of `untracked_would_be_overwritten` (exit 1)**
   - **Where:** [src/git/merge.rs](src/git/merge.rs#L428-L433), [src/git/merge.rs](src/git/merge.rs#L492-L497), [src/sync/mod.rs](src/sync/mod.rs#L829-L845)
   - **Trigger:** The workspace worktree contains an untracked nested git repository `sub/` (`sub/.git` exists) with file `sub/x.txt`, and the integration branch adds `sub/x.txt`.
   - **What goes wrong:** `git merge` exits 2 with `error: The following untracked working tree files would be overwritten by merge: sub/x.txt`. `untracked_overwrites` runs `git ls-files --others --exclude-standard -z`, which does not descend into nested git repositories and outputs `sub/` (with a trailing `/`). `collides(b"sub/", b"sub/x.txt")` evaluates `under(b"sub/x.txt", b"sub/")`, checking `inner[outer.len()] == b'/'` — which tests `'x' == '/'` and returns `false`. `untracked_overwrites` returns empty, so `failed_merge` falls through to `Err(git::Error::GitFailed)` (exit 6, `error.kind = "git_failed"`) instead of `untracked_would_be_overwritten` (exit 1).
   - **How found:** Reproduced against the built `wsx` binary.

---

### Minor

4. **Docs claim unrecorded sync merges (including from the old sync script) are checked, but code skips them when no record ref exists yet**
   - **Where:** [docs/sync.md](docs/sync.md#L68-L72), [src/sync/mod.rs](src/sync/mod.rs#L339-L348)
   - **Trigger:** A repository with no `refs/wsx/synced/<workspace>` yet (e.g., migrating from the old sync script, or a first `wsx sync` killed after its merge before writing the record) has an unrecorded sync merge on `workspace_ref`, and the integration branch is then rewritten.
   - **What goes wrong:** [docs/sync.md](docs/sync.md#L68-L70) says the rewrite check counts a sync merge "from a sync that was killed or failed after its merge, or one the old sync script made", without stating that a prior record ref must already exist. In [src/sync/mod.rs](src/sync/mod.rs#L339-L348), `None => None` skips `carried_record` whenever no record ref exists yet.
   - **How found:** Found by reading.

5. **When `workspace_branch == integration.branch` with a base remote, `local_integration` reports the pre-merge tip and calls the branch stale before merging into it**
   - **Where:** [src/sync/mod.rs](src/sync/mod.rs#L192-L193), [src/sync/mod.rs](src/sync/mod.rs#L375-L381), [src/sync/mod.rs](src/sync/mod.rs#L631-L660)
   - **Trigger:** `wsx.sourceBranch = develop` and `wsx.baseRef = develop` with `wsx.baseRemote = origin` (accepted by `model::resolve`), local `develop` has its own commit, and `origin/develop` advances.
   - **What goes wrong:** `move_local` treats `refs/heads/develop` as the separate local integration branch, emits `local develop is stale: it is checked out in <worktree>...` with `local_integration[0].tip` set to the pre-merge commit, and Step 7 then merges `origin/develop` into `refs/heads/develop`. The JSON output reports `local_integration[0].tip` as the pre-merge commit while `merge_commit` is the new tip of the same branch, contradicting `Local::tip` ("The commit it names afterwards").
   - **How found:** Reproduced against the built `wsx` binary.

6. **Symbolic `refs/heads/<workspace_branch>` produces a misleading `not_checked_out` refusal with an unworkable fix command**
   - **Where:** [src/sync/mod.rs](src/sync/mod.rs#L333-L336), [src/sync/mod.rs](src/sync/mod.rs#L501-L512)
   - **Trigger:** `refs/heads/workspace/dev` is a symbolic ref pointing to `refs/heads/other`, and `HEAD` in the worktree points to `refs/heads/workspace/dev`.
   - **What goes wrong:** `model::resolve` does not reject a symbolic workspace branch, and `sync::run` calls `refuse_symbolic` only on `record_ref` and the local integration branch. Because `git worktree list --porcelain -z` resolves the symref to `branch refs/heads/other`, `holder_of` does not match `refs/heads/workspace/dev`, so `wsx sync` exits 1 with `not_checked_out` and recommends `git switch workspace/dev` (which cannot fix it) rather than exiting 5 with `symbolic_ref`.
   - **How found:** Reproduced against the built `wsx` binary.

7. **`docs/sync.md` tables overstate what was left unchanged on two refusals and understate when `git_failed` / `git_timed_out` occur**
   - **Where:** [docs/sync.md](docs/sync.md#L82), [docs/sync.md](docs/sync.md#L86), [docs/sync.md](docs/sync.md#L100) vs [src/sync/mod.rs](src/sync/mod.rs#L303-L416), [src/sync/report.rs](src/sync/report.rs#L61-L78)
   - **Trigger & what goes wrong:**
     - `untracked_would_be_overwritten` (line 86) says `"Nothing changed"`, but `refs/remotes/<base-remote>/<integration>` has already been fetched and local `<integration>` fast-forwarded before `git merge` runs (only the workspace worktree and workspace branch are unchanged).
     - `dirty_worktree` (line 82) says `"Nothing fetched or merged"`, but if the worktree becomes dirty or starts an operation during fetch (Step 4) or fast-forward (Step 6), the fetch/fast-forward already occurred (and `closing` in [src/sync/report.rs](src/sync/report.rs#L61-L78) reports that).
     - `git_failed`, `git_timed_out` (line 100) describes them only as `"The fetch failed, or ran past its 120 s deadline; nothing was merged"`, whereas non-fetch failures/timeouts (e.g., `git merge` exiting 128 on `merge.verifySignatures=true` or missing identity, or a 10 s timeout on other git children) also report `git_failed` / `git_timed_out`.
   - **How found:** Found by reading (`untracked_would_be_overwritten` fast-forwarding local `develop` was also observed during reproduction).

---

All scratch build artifacts and temporary repositories created for reproduction were removed, no background processes remain, and the snapshot directory was left unmodified.

### DeepSeek (pi)
Cleaning up done (probe repos, logs and `target/` removed; no processes of mine left). Here is what I found.

## Findings (all new; the four you listed are excluded)

**1. `docs/sync.md:82` (the `dirty_worktree` row) contradicts the code and its own message — minor**
- The row says *"Nothing fetched or merged"*. Two of the three dirty sites run **after** the fetch: `src/sync/mod.rs:315` (post-fetch re-check) and `:400` (post-fast-forward re-check). The closing clause the code then prints is the opposite: `src/sync/report.rs:62-78` emits "`origin/develop` was fetched, but nothing was merged." (or "…was fetched and `develop` fast-forwarded to it, but nothing was merged.").
- Trigger: a tracked change appearing in the workspace worktree during the fetch or the local fast-forward (a `reference-transaction` hook, a concurrent `git` command, a dirtying hook on the remote side's wrapper). The tracking ref and the local integration branch have already moved at refusal time, the record has not.
- Found by reading; not reproduced by me. The code side is pinned by `sync::tests::dirty_during_the_fetch_is_refused` (`src/sync/mod.rs:2351`), which asserts exactly that closing line.

**2. `src/sync/report.rs:62-78` (`closing`) + `:317-335` (`local_line`) drop a stale or diverged local integration branch from the human report — minor**
- `closing()` names only `LocalStatus::FastForwarded`; `local_line()` returns `None` for every refusal except the three merge kinds. So on a refusal *after* the fast-forward, a `stale_checked_out` or `diverged` local branch appears only in `--json` (`local_integration[0]`), while `docs/sync.md:16-17` says "…is left alone; **sync says which**".
- Trigger: a refusal at `src/sync/mod.rs:400-410` (branch switched, worktree dirtied during the fast-forward) with the local integration branch checked out elsewhere or carrying its own commits. Impact: the user is told "was fetched, but nothing was merged" and never learns why local `develop` was not advanced — the exact information SC4/D-06 exists to give.
- Found by reading (no test covers Stale/Diverged on a refusing run; the closest, `branch_switched_during_the_fast_forward_is_refused`, only exercises the `FastForwarded` wording).

**3. `src/git/merge.rs:136-150` (`commit_parents`) reads history through grafts, unlike its siblings, so the merge verification can accept a commit that is not the merge — minor**
- Every other ancestry read in the file disables grafts/shallow: `is_ancestor` (`src/git/merge.rs:88`, doc at `:68-74`: *"so a graft written after the up-front refusal of a grafted repository cannot change the answer"*) and `newest_sync_merge` (`:201`). `commit_parents` passes neither `GIT_GRAFT_FILE` nor `GIT_SHALLOW_FILE`; it also follows replace refs, which `src/git/mod.rs:52-58` documents as disabled by every post-guard read.
- Trigger: the up-front refusal (`src/sync/mod.rs:246-258`) sees no graft, then a `post-merge` hook (the very threat `branch_moved_back_after_the_merge_is_unverified` models) writes `.git/info/grafts` and moves the workspace branch to a commit whose real parents are not `[previous_tip, tip]`. `verified_merge` (`src/sync/mod.rs:714-718`) then reports the grafted parents, returns `Ok`, and the record is written for a merge that is not on the branch — D-10's guarantee ("records only a merge whose parents are exactly…") fails.
- Reproduced the mechanism, not the end-to-end race: on git 2.56.1 `git rev-list --parents -n 1 <merge>` printed the grafted parent list, while the same command with `GIT_GRAFT_FILE=/dev/null` (what `is_ancestor` does) printed the real one. So wsx's own two reads of one history can disagree.

**4. `docs/sync.md:104` (the `io` row) names only the lock, but `io` also comes from worktree reads — minor**
- `Error::Io` is raised by `worktree_dir_exists` (`src/sync/mod.rs:567-575`, e.g. `EACCES`/`ENOTDIR` on the holder path) and by `Git::is_own_worktree` (`src/git/spawn.rs:345-350`, a failed `canonicalize`), both exit 6 under the same `io` kind. A user with an unreadable worktree directory is told "The sync lock cannot be opened or taken on this filesystem", which sends them to the wrong problem — the doc's stated purpose is that a fix is findable without reading the source.
- Found by reading; a trigger of this shape is hard to stage portably, so not reproduced.

## What I checked and found consistent
I read the new code (`src/sync/*`, `src/git/merge.rs`, `src/git/worktrees.rs`, the `spawn`/`exit`/`cli`/schema/doc changes) and ran the module unit tests: **127 passed, 0 failed** (`cargo test --bins -- sync::tests:: git::merge::tests:: git::worktrees::tests::`). I also drove the built binary through: first merge with fast-forward, second run up-to-date (record rewritten/kept), conflict aborted from a sibling worktree (record absent, `develop` fast-forwarded, `cd … && wsx sync` printed), untracked-file refusal, rewrite refusal with the `git update-ref` override, kept-record blocking in both directions (exit 5), symbolic record (exit 5), and the lock refusal. Each message, JSON member and exit code matched `docs/sync.md`/the schema; the untracked refusal and the rewrite refusal printed the fetched/blocked facts correctly. The scenario/contract expectations I sampled in `tests/harness/{sync,contract,outcome,scenario}.rs` do assert what their comments claim (including the negative controls for `SameAs`, `rust_refs`, the untracked and abort paths) — I found no vacuous test beyond what the four known findings cover.
