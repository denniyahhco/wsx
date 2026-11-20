---
status: testing
phase: 06-pre-push-guard
source: [06-VERIFICATION.md]
started: 2026-11-20T18:33:52.043Z
updated: 2026-11-20T18:33:52.043Z
---

## Current Test

number: 1
name: 06-01: MUST NOT print the remote URL on stderr or in --json
expected: |
  Holds
awaiting: user response

## Tests

### 1. 06-01: MUST NOT print the remote URL on stderr or in --json
expected: Holds
result: [pending]

### 2. 06-01: MUST NOT exit 0 in a configured repository when any read, parse or model step fails (only WSX_SKIP=1)
expected: Holds
result: [pending]

### 3. 06-02: MUST NOT read the range, per-commit paths or tip through gix range_walk or tree_diff
expected: Holds
result: [pending]

### 4. 06-02: MUST NOT detect renames or copies in the per-commit diff
expected: Holds
result: [pending]

### 5. 06-03: MUST NOT refuse or block a push in a repository whose local config has no wsx.sourceBranch
expected: Holds
result: [pending]

### 6. 06-03: MUST NOT read wsx.sourceBranch from any file but the repository's own config in the D-04 branch
expected: Holds
result: [pending]

### 7. 06-04: MUST NOT fall back to judging the whole history, or skip the range, when the old value is absent locally
expected: Holds
result: [pending]

### 8. 06-04: MUST NOT print the URL in a fix line, the remote placeholder included
expected: Holds
result: [pending]

### 9. 06-04: MUST NOT bound a range by a local integration branch
expected: Holds
result: [pending]

### 10. 06-04: MUST NOT read or judge a range in a configured repository with a graft file or shallow history
expected: Holds
result: [pending]

### 11. 06-04: MUST NOT refuse a delete or the workspace-branch push for grafts or a shallow history
expected: Holds
result: [pending]

### 12. 06-04: MUST NOT refuse a delete or the workspace-branch push for a missing integration ref
expected: Holds
result: [pending]

### 13. 06-05: MUST NOT change docs/json/pre-push.v1.schema.json
expected: Holds
result: [pending]

## Summary

total: 13
passed: 0
issues: 0
pending: 13
skipped: 0
blocked: 0

## Gaps
