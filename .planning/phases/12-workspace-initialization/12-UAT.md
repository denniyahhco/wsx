---
status: testing
phase: 12-workspace-initialization
source: [12-VERIFICATION.md]
started: 2026-12-21T00:10:10Z
updated: 2026-12-21T22:33:26Z
---

## Current Test

number: 1
name: Decide IN-22: whether D-33's accepted consequence should cover every commit a hook makes with init's subject during the run, or the gate should be narrowed. Repro: holder with logs on; branch other2 at develop; pre-run copy O on other; post-commit hook `git reset -q --hard HEAD~1 && git switch -q other2 && git -c core.hooksPath=/nonexistent cherry-pick O`; run `wsx init --base-ref develop --only notes --workspace workspace/dev --apply --json`
expected: |
  Operator decision. At HEAD: exit 1, holder_switched, refusal.commit = the cherry-picked commit, message `init's commit <id> is on refs/heads/other2`, advice `inspect <id> on refs/heads/other2 and remove it (git revert, or git reset while it is unpublished)`. The hook's cherry-pick logged `wsx init <id>: chore(wsx): add workspace manifest`, so it passes made_by_this_run. In this same-second fixture the cherry-pick reproduced O's object id, so the named id is also other's pre-run tip. Options (12-REVIEW.md IN-22): widen D-33 and docs/init.md to `a commit any hook of init's commit makes with init's subject (cherry-pick, commit -C, am, amend)`, or name only the oldest entry carrying the value
awaiting: user response

## Tests

### 1. Decide IN-22: whether D-33's accepted consequence should cover every commit a hook makes with init's subject during the run, or the gate should be narrowed. Repro: holder with logs on; branch other2 at develop; pre-run copy O on other; post-commit hook `git reset -q --hard HEAD~1 && git switch -q other2 && git -c core.hooksPath=/nonexistent cherry-pick O`; run `wsx init --base-ref develop --only notes --workspace workspace/dev --apply --json`
expected: Operator decision. At HEAD: exit 1, holder_switched, refusal.commit = the cherry-picked commit, message `init's commit <id> is on refs/heads/other2`, advice `inspect <id> on refs/heads/other2 and remove it (git revert, or git reset while it is unpublished)`. The hook's cherry-pick logged `wsx init <id>: chore(wsx): add workspace manifest`, so it passes made_by_this_run. In this same-second fixture the cherry-pick reproduced O's object id, so the named id is also other's pre-run tip. Options (12-REVIEW.md IN-22): widen D-33 and docs/init.md to `a commit any hook of init's commit makes with init's subject (cherry-pick, commit -C, am, amend)`, or name only the oldest entry carrying the value
result: [pending]

### 2. Decide whether WR-07 must close in phase 12. Use a clone with no refs/remotes/<base>/HEAD and no wsx.protectedBranches, then run `wsx init --workspace main --base-ref develop --apply`
expected: Operator decision. Earlier verifiers observed exit 0, a manifest commit on main and wsx.sourceBranch=main. 12-20, 12-21 and 12-22 do not touch this path; the ledger still lists WR-07 as open
result: [pending]

### 3. 12-08 backstop truth: run two `wsx init --apply` processes concurrently against one repository, on both the holder path and the temporary-worktree path
expected: At most one manifest commit that init accepts, and at most one key write. The loser refuses
result: [pending]

### 4. 12-15 backstop truth: interleave a holder branch switch with another writer's commit inside the holder window
expected: Every interleaving ends in a refusal with no wsx key written (a post-commit switch with a verified ref is applied by design since 12-20)
result: [pending]

### 5. Confirm or reject the LLM verdicts on the judgment-tier prohibitions: 12-01..12-19 (carried), 12-21 P1-P3 and 12-22 P1-P3, all status: unresolved
expected: Operator confirms each verdict. 12-21 P1 and 12-22 P1 (no naming without evidence this run created it): hold for every entry written before the run (CR-05 closed), strained by IN-22 for commits a hook makes during the run. 12-21 P2 and 12-22 P2 (no unread cause or location): hold on the CR-05 path now, strained by IN-22 and WR-15. 12-21 P3 and 12-22 P3 (init.v1 additive only / unchanged): hold
result: [pending]

### 6. Confirm the fifth in-place init.v1 edit (12-21 adds required refusal.committed) under the pending 12-13 phase-close decision
expected: Operator accepts or rejects in-place edits to the unshipped init.v1 against docs/json/README.md's never-changes rule. 12-22 makes no further edit (diff against c10131c is empty)
result: [pending]

### 7. Decide WR-17 (new, from the 12-23 review): extend D-35 to a cached base-remote HEAD that dangles at the workspace branch, or accept it. Repro: a clone whose origin HEAD is main; `git remote set-head origin main && git branch -r -d origin/main`; on main run `wsx init --workspace main --base-ref develop --only notes --push-remote origin --apply --json`
expected: Operator decision. Observed at HEAD a241ae2: preview exit 0 `ready`, apply exit 0 `applied`, `chore(wsx): add workspace manifest` committed on main, 4 wsx keys written, wsx.sourceBranch=main. Controls in the same fixture: origin/HEAD resolving to origin/main gives workspace_protected (exit 4); no origin/HEAD with origin/main present gives workspace_may_be_default (exit 4). Options (12-REVIEW.md WR-17): also refuse when refs/remotes/<base>/HEAD is a symref whose target is refs/remotes/<base>/<workspace branch>, whether or not that target exists; or accept the case as outside D-35
result: [pending]

### 8. Decide WR-18 together with WR-17: the workspace_may_be_default advice 'or set wsx.protectedBranches' accepts any value, and any value clears the refusal. Repro: the WR-07 fixture plus `git config --local wsx.protectedBranches develop`, then `wsx init --workspace main ... --apply`
expected: Operator decision on wording only (D-35 requires the message to name the key). The harness test `init::workspace_on_a_remote_without_a_cached_head_refuses` itself shows `wsx.protectedBranches develop` letting main preview ready. Option (12-REVIEW.md WR-18): say the key must list the remote's default branch, since it replaces the defaults
result: [pending]

### 9. Confirm or reject the LLM verdicts on the judgment-tier prohibitions: 12-01..12-22 (carried) and 12-23 P1-P3
expected: Operator confirms each verdict. 12-23 P1 (name a holder-path commit only with this run's exact Wsx-Init-Run line): holds; IN-23 caveat. 12-23 P2 (never write a branch init cannot rule out as the remote default): violated in the WR-17 case. 12-23 P3 (init.v1 unchanged): holds. 12-21/12-22 P1 and P2, previously strained by IN-22: IN-22 no longer reproduces, so they hold, with WR-15 carried for P2
result: [pending]

### 10. 12-08 backstop truth: decide whether the sampled race evidence below is enough, and whether a losing apply may exit 6 with a git error instead of refusing
expected: At most one manifest commit that init accepts and at most one key write; the loser refuses. Observed in 320 two-process trials where both were counted (130 holder path, 190 temporary path): exactly one manifest commit and one set of four keys every time. On the temporary path 23 of 480 losers exited 6 (`io` or `git_failed`) instead of refusing, with the branch holding one manifest commit and one key set in every such trial that was counted
result: [pending]

### 11. 12-15 backstop truth: decide whether the sampled interleaving evidence below is enough for `any interleaving`
expected: Every interleaving of a holder branch switch and a foreign commit inside the holder window ends in a refusal with no wsx key written. Observed: all 66 trials whose foreign commit was timed as landing inside the window refused with no key. Every timed `applied` run had the foreign commit land after init's commit command finished
result: [pending]

## Summary

total: 11
passed: 0
issues: 0
pending: 11
skipped: 0
blocked: 0

## Gaps
