---
phase: 12
review: 12-REVIEW.md
titles: json
findings:
  - id: WR-21
    severity: warning
    disposition: fixed
    title: "Recovery reads the standard index when same-worktree init used an alternate index"
  - id: WR-22
    severity: warning
    disposition: open
    title: "Late symbolic publication states are covered by controlled observations"
  - id: CR-06
    severity: critical
    disposition: fixed
    title: "Rollback can direct the user to remove the switched branch's tracked manifest"
  - id: CR-07
    severity: critical
    disposition: fixed
    title: "A successful manifest commit can return a Git failure when the holder's new HEAD is unborn"
  - id: CR-08
    severity: critical
    disposition: fixed
    title: "Temporary publication can still replace a workspace ref that became symbolic after preview"
  - id: WR-20
    severity: warning
    disposition: open
    title: "Late config conflicts retain the conflicting key's preview state in text and JSON"
  - id: WR-19
    severity: warning
    disposition: fixed
    title: "The `workspace_may_be_default` advice prints the remote with display quoting, so a remote name holding `$(…)` reaches the pasteable command live"
  - id: IN-32
    severity: info
    disposition: fixed
    title: "`failed_random_read_commits_nothing` does not pin \"before any sweep or write\" on the temporary path; its `.wsx.conf` check is vacuous there"
  - id: IN-33
    severity: info
    disposition: fixed
    title: "The D-36 message builds `refs/remotes/{remote}/{branch}` from two separately C-quoted parts"
  - id: WR-17
    severity: warning
    disposition: fixed
    title: "D-35 never fires when the cached remote HEAD dangles at the workspace branch itself, so init commits on the branch the HEAD names as the default"
  - id: WR-18
    severity: warning
    disposition: fixed
    title: "The refusal advises \"set wsx.protectedBranches\" with no content, and any value clears it, including one that leaves the default branch unprotected"
  - id: IN-28
    severity: info
    disposition: fixed
    title: "The D-35 message says `refs/remotes/<remote>/HEAD is not set` when it is set but dangling"
  - id: IN-29
    severity: info
    disposition: open
    title: "D-35 reads the remote HEAD a second time after `protected_set` read it, so a concurrent fetch can slip between the two reads"
  - id: IN-30
    severity: info
    disposition: open
    title: "The docs say init \"sets no environment variable for git\", but the naming read sets two"
  - id: IN-31
    severity: info
    disposition: open
    title: "`commit_message`'s doc credits grafts and the shallow file with a substitution they cannot make, and its `GitBadOutput` branch is untested"
  - id: IN-22
    severity: info
    disposition: fixed
    title: "Any commit a hook makes with init's subject during the run passes `made_by_this_run`, which is wider than D-33's \"a hook that cherry-picks init's commit\""
  - id: IN-23
    severity: info
    disposition: fixed
    title: "\"A value no earlier run can have logged\" rests on pid plus wall-clock nanoseconds, with a constant fallback"
  - id: IN-24
    severity: info
    disposition: open
    title: "Steps 1 and 3 judge the workspace ref but read the log of whatever branch HEAD names, so a post-commit switch under-names init's commit when HEAD keeps no reflog"
  - id: IN-25
    severity: info
    disposition: open
    title: "The run's action is never reported, so \"look for it with git reflog\" cannot use the one discriminator D-33 created"
  - id: IN-26
    severity: info
    disposition: open
    title: "`linked_holder_without_reflogs_names_no_copied_commit` does not show that git read `other`'s log as HEAD's, so its negative assertions do not prove the fallback happened"
  - id: IN-27
    severity: info
    disposition: open
    title: "Already-defended-elsewhere — the process-environment assertion in `commit_only_logs_the_given_reflog_action` cannot fail"
  - id: CR-05
    severity: critical
    disposition: fixed
    title: "Without a HEAD reflog, `git log -g HEAD` reads the current branch's reflog, so `made_by_this_run` accepts a copied manifest commit (WR-10 reopened)"
  - id: WR-13
    severity: warning
    disposition: fixed
    title: "Step 1 still settles `workspace_moved` on shape alone, so it skips the HEAD read that docs/init.md promises and can leave init's evidenced commit unnamed"
  - id: WR-14
    severity: warning
    disposition: open
    title: "The no-commit advice tells the user to identify init's commit by its subject, which a copy carries, then to revert it"
  - id: WR-15
    severity: warning
    disposition: open
    title: "Step 2 rejects init's own commit when a hook changed it, though the reflog proves it is init's, and the message then says \"init cannot tell which commit is its own\""
  - id: WR-16
    severity: warning
    disposition: open
    title: "`refusal.committed` is null for `hook_changed_commit`, where git always committed, so a consumer that keys on `committed` misses a stranded commit"
  - id: IN-17
    severity: info
    disposition: fixed
    title: "The count window under-counts when reflog entries expire between the reads, and docs/init.md lists only three fail-safe cases"
  - id: IN-18
    severity: info
    disposition: open
    title: "A post-commit reset onto a Verified-shaped copy reports `applied` naming the copy as init's commit; T-12-66's stated trigger is too narrow"
  - id: IN-19
    severity: info
    disposition: open
    title: "The docs lead sentences and a variant doc still state causes init did not read"
  - id: IN-20
    severity: info
    disposition: open
    title: "The newly named D-28-plus-rewriting-hook commit is attributed only to a hook and omits that its parent is another writer's commit"
  - id: IN-21
    severity: info
    disposition: open
    title: "Impossible-state guard: `unwrap_or(MESSAGE)` after `split(..).next()`"
  - id: WR-10
    severity: warning
    disposition: fixed
    title: "`is_init_commit` names a commit by content shape alone, so another branch's identical manifest commit is called init's and its revert or reset is advised"
  - id: WR-11
    severity: warning
    disposition: fixed
    title: "The no-commit verdicts state causes and locations the code never checked; three are false in reproducible cases"
  - id: WR-12
    severity: warning
    disposition: fixed
    title: "The `committed` distinction exists only in prose; JSON consumers cannot tell \"nothing was committed\" from \"a commit landed somewhere unknown\""
  - id: IN-13
    severity: info
    disposition: fixed
    title: "docs say init reads the holder's HEAD only when the workspace branch did not receive init's commit"
  - id: IN-14
    severity: info
    disposition: open
    title: "The refusal variants admit states no code path builds, and message() and advice() disagree on one of them"
  - id: IN-15
    severity: info
    disposition: open
    title: "Already-defended-elsewhere: `commit != tip` in `is_init_commit`"
  - id: IN-16
    severity: info
    disposition: open
    title: "`applied` after a post-commit holder switch says nothing about the switch"
  - id: CR-04
    severity: critical
    disposition: fixed
    title: "`holder_switched` after a successful commit names the wrong commit and tells the user to revert it on another branch"
  - id: WR-02
    severity: warning
    disposition: open
    title: "The suggested next command repeats invalid declarations, so it still fails"
  - id: WR-03
    severity: warning
    disposition: open
    title: "Terminal control bytes reach stderr raw from `--manifest` lines and hook stderr"
  - id: WR-04
    severity: warning
    disposition: open
    title: "`--manifest` is read whole with no size limit, and a FIFO blocks"
  - id: WR-06
    severity: warning
    disposition: open
    title: "The preview's JSON drops the conflicting config records and every record's conflict reason"
  - id: WR-07
    severity: warning
    disposition: fixed
    title: "The protected-branch refusal disappears when the base remote has no cached HEAD; `--workspace main` commits on `main`"
  - id: WR-08
    severity: warning
    disposition: open
    title: "The merge command names `<remote>/<branch>` by short name, which a local branch or tag of that name overrides"
  - id: WR-09
    severity: warning
    disposition: fixed
    title: "On the holder path, error exits between staging and the commit's verdict skip the undo and leave `.wsx.conf` staged"
  - id: IN-01
    severity: info
    disposition: open
    title: "`config_conflict` can be raised with zero records"
  - id: IN-02
    severity: info
    disposition: open
    title: "Dead conditions"
  - id: IN-03
    severity: info
    disposition: open
    title: "init reimplements check's classification instead of calling it"
  - id: IN-04
    severity: info
    disposition: open
    title: "`apply` drops the preview's `wsx check` next step on `already_initialized`"
  - id: IN-05
    severity: info
    disposition: open
    title: "The usage error quotes an already C-quoted value"
  - id: IN-08
    severity: info
    disposition: open
    title: "The exit-code tables omit this round's outcomes and usage errors"
  - id: IN-09
    severity: info
    disposition: open
    title: "`Report.proposal` is documented as \"when there is no manifest yet\""
  - id: IN-10
    severity: info
    disposition: open
    title: "`AGENTS` is `pub(crate)`, so the IF-02 allowance's names can reach any module"
  - id: IN-11
    severity: info
    disposition: open
    title: "The acceptance command is offered on outcomes where it cannot succeed, and the merge on outcomes it cannot fix"
  - id: IN-12
    severity: info
    disposition: open
    title: "The `holder_switched` refusal carries its branch and worktree only in prose"
  - id: CR-01
    severity: critical
    disposition: fixed
  - id: CR-02
    severity: critical
    disposition: fixed
  - id: CR-03
    severity: critical
    disposition: fixed
  - id: WR-01
    severity: warning
    disposition: fixed
  - id: WR-05
    severity: warning
    disposition: fixed
  - id: IN-06
    severity: info
    disposition: open
  - id: IN-07
    severity: info
    disposition: open
open: 36
total: 63
recorded: 2026-12-23T17:31:13.366Z
---

# Phase 12: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-06 | critical | fixed | #127, fix commits 274221d and c5efeae (12-31). Verified both holder refusals, linked-holder and subdirectory calls, five generated leftover cases, tracked state preservation, and cleanup of init's own entry and file. |
| CR-07 | critical | fixed | #126, fix commits 382b9f4 and 96c94fa (12-32). Verified direct unborn apply, the three preserved workspace verdicts, refusal of a dangling holder alias, and bounded read-failure recovery with verified commit evidence. Both #120 precedence controls pass. |
| CR-08 | critical | fixed | #128, fix commit 2188703 (12-33). Verified the exact workspace read under the prepared lock, typed read and symbolic refusal, lost-acknowledgement recovery, and the existing moved-ref, occupancy, and direct apply controls. |
| WR-20 | warning | open | - |
| WR-21 | warning | fixed | #130, a3d9b5b. Superseded by #132, fix commit 24726c2 (12-35): init uses only the standard index, so the alternate-index inspection guidance is gone. Real CLI controls cover both indexes. |
| WR-22 | warning | open | Re-review at c5efeae. Late observations use test doubles. Real alias preservation is measured at preflight. |
| WR-19 | warning | fixed | #116, fix commit 71117de (quick 261221-ic8): the set-head remote is shell-quoted through command_word (not in the current review) |
| IN-32 | info | fixed | test commit 3312383 (quick 261221-ic8): the temporary path pins no sweep and no worktree before the read; three failing controls (not in the current review) |
| IN-33 | info | fixed | fix commit 71117de: each full ref is shown as one quoted unit (not in the current review) |
| WR-17 | warning | fixed | #114, fix commit 28b460c (quick 261221-g11): refusal when the cached HEAD names the workspace branch, D-36 (not in the current review) |
| WR-18 | warning | fixed | fix commit 28b460c: the advice says the key must list the default branch, D-36 (not in the current review) |
| IN-28 | info | fixed | fix commit 28b460c: the message states the HEAD is missing or names no existing branch (not in the current review) |
| IN-29 | info | open | - (not in the current review) |
| IN-30 | info | open | - (not in the current review) |
| IN-31 | info | open | - (not in the current review) |
| IN-22 | info | fixed | #112, fix commit 6a59bd3 (12-23): per-run Wsx-Init-Run message line, D-34 (not in the current review) |
| IN-23 | info | fixed | #115, fix commit cc4e93c: 128-bit id from /dev/urandom, fails closed, D-36 (not in the current review) |
| IN-24 | info | open | - (not in the current review) |
| IN-25 | info | open | - (not in the current review) |
| IN-26 | info | open | - (not in the current review) |
| IN-27 | info | open | - (not in the current review) |
| CR-05 | critical | fixed | #110, fix commit c5d6589 (12-22): per-run GIT_REFLOG_ACTION, D-33 (not in the current review) |
| WR-13 | warning | fixed | #111, docs commit 9a675f5 (12-22): the reviewer's alternative; step 1 still settles a moved-shape commit without reading HEAD (under-naming, never misnaming) (not in the current review) |
| WR-14 | warning | open | - (not in the current review) |
| WR-15 | warning | open | - (not in the current review) |
| WR-16 | warning | open | - (not in the current review) |
| IN-17 | info | fixed | fix commit c5d6589 (12-22), with CR-05: the log is read only after the commit, no count window; docs list a failed read and an expired or deleted entry (not in the current review) |
| IN-18 | info | open | - (not in the current review) |
| IN-19 | info | open | - (not in the current review) |
| IN-20 | info | open | - (not in the current review) |
| IN-21 | info | open | - (not in the current review) |
| WR-10 | warning | fixed | #107, fix commit 3a0f02c (12-21) (not in the current review) |
| WR-11 | warning | fixed | #108, fix commit e99c3ea (12-21); item 1's rewritten commit on another writer's commit is named again by its reflog entry; the no-commit messages no longer claim a location (not in the current review) |
| WR-12 | warning | fixed | #109, fix commit b88bc4d (12-21) (not in the current review) |
| IN-13 | info | fixed | docs commit 49a3938 (12-21), with WR-11's docs change (not in the current review) |
| IN-14 | info | open | - (not in the current review) |
| IN-15 | info | open | - (not in the current review) |
| IN-16 | info | open | - (not in the current review) |
| CR-04 | critical | fixed | #106, fix commits 6701a4d and b1e5744 (12-20) (not in the current review) |
| WR-02 | warning | open | - (not in the current review) |
| WR-03 | warning | open | - (not in the current review) |
| WR-04 | warning | open | - (not in the current review) |
| WR-06 | warning | open | - (not in the current review) |
| WR-07 | warning | fixed | #113, fix commit 5dba42e (12-23): workspace_may_be_default refusal, D-35 (not in the current review) |
| WR-08 | warning | open | - (not in the current review) |
| WR-09 | warning | fixed | #133, fix commit 24726c2 (12-35). The failed add, staged blob read, HEAD read and commit error exits run the ownership-checked rollback, keep their own error and warn about anything left. Remaining ownership windows are #135. (not in the current review) |
| IN-01 | info | open | - (not in the current review) |
| IN-02 | info | open | - (not in the current review) |
| IN-03 | info | open | - (not in the current review) |
| IN-04 | info | open | - (not in the current review) |
| IN-05 | info | open | - (not in the current review) |
| IN-08 | info | open | - (not in the current review) |
| IN-09 | info | open | - (not in the current review) |
| IN-10 | info | open | - (not in the current review) |
| IN-11 | info | open | - (not in the current review) |
| IN-12 | info | open | - (not in the current review) |
| CR-01 | critical | fixed | #102, fix commit 7150048 (12-13); not reported by the 2026-12-20 re-review (not in the current review) |
| CR-02 | critical | fixed | #104, fix commit 2812f4f (12-14); not reported by the 2026-12-20 re-review (not in the current review) |
| CR-03 | critical | fixed | #101, fix commit 30c8935 (12-12); re-review WR-07: the refusal depends on a cached origin/HEAD (not in the current review) |
| WR-01 | warning | fixed | #103, fix commit 7836f8e (12-13); not reported by the 2026-12-20 re-review (not in the current review) |
| WR-05 | warning | fixed | #105, fix commits 7dd6dd9 and cb5d8d6 (12-15); a switch after the commit lands is CR-04 (not in the current review) |
| IN-06 | info | open | previous review; file outside the 2026-12-20 re-review scope (not in the current review) |
| IN-07 | info | open | previous review; file outside the 2026-12-20 re-review scope (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.

## External review follow-up on a8fa778

The seven confirmed agy and DeepSeek findings are tracked as #119 through #125.
The [fix-round evidence](../../quick-batches/261222-pfr/EVIDENCE.md) records the
commits, baseline failures, regression checks and remaining interleavings. The
transaction diagnostic priority observation is deferred in the fix-round
handoff. The existing finding dispositions and #117 remain in place.


## External review follow-up on c5efeae

The review of ec8aa7f..c5efeae led to [quick batch 261223-pe1](../../quick-batches/261223-pe1/PLAN.md).
Commit a3d9b5b addresses the live holder alias and recovery acceptance guidance (#129), the
alternate-index inspection guidance (#130), and the prepared-lock release assertions (#128).
WR-22 remains open for the controlled late publication observations. The unlocked multi-command
read after a lost reply remains outside the verified interleavings.
