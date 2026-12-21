---
status: testing
phase: 12-workspace-initialization
source: [12-VERIFICATION.md]
started: 2026-12-21T00:10:10Z
updated: 2026-12-21T00:10:10Z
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

## Summary

total: 6
passed: 0
issues: 0
pending: 6
skipped: 0
blocked: 0

## Gaps
