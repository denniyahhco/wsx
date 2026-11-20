---
status: complete
phase: 06-pre-push-guard
source: [06-VERIFICATION.md]
started: 2026-11-20T18:33:52.043Z
updated: 2026-11-20T18:46:56.906Z
---

## Current Test

[testing complete]

## Tests

### 1. 06-01: MUST NOT print the remote URL on stderr or in --json
expected: Holds
result: pass
resolution: "Claude, code+tests: guard never formats `url` (guard/mod.rs uses it only in url_is_saved byte compare); cli/mod.rs:354 keeps it out of --json; tests contract::pre_push_never_prints_the_url and pre_push_to_a_url_fetch_fix_names_no_url pass in the 1053/1053 container run. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 2. 06-01: MUST NOT exit 0 in a configured repository when any read, parse or model step fails (only WSX_SKIP=1)
expected: Holds
result: pass
resolution: "Claude, code: run_pre_push maps every Err through exit::classify, whose exhaustive match (wildcards denied) has no Success arm; only Outcome::Skipped via WSX_SKIP=1 and NotConfigured exit 0; tests injected_internal_error_refuses, unfetched_remote_object_refuses, missing_manifest_object_refuses pass. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 3. 06-02: MUST NOT read the range, per-commit paths or tip through gix range_walk or tree_diff
expected: Holds
result: pass
resolution: "Claude, code: src/git/range.rs and src/guard contain no gix call; range.rs:3 doc and PATHS_ARGS run git diff-tree --stdin. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 4. 06-02: MUST NOT detect renames or copies in the per-commit diff
expected: Holds
result: pass
resolution: "Claude, code+tests: PATHS_ARGS carries --no-renames (range.rs:62); harness rename_into_personal_path and rename_out_of_personal_path pass. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 5. 06-03: MUST NOT refuse or block a push in a repository whose local config has no wsx.sourceBranch
expected: Holds
result: pass
resolution: "Claude, code+tests: guard returns Outcome::NotConfigured (exit 0) when no destination; guard_env *_unconfigured scenarios (branches, subdirectory, reftable, worktree-config, grafted) pass. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 6. 06-03: MUST NOT read wsx.sourceBranch from any file but the repository's own config in the D-04 branch
expected: Holds
result: pass
resolution: "Claude, tests: model global_source_branch_does_not_configure and included_source_branch_does_not_configure, plus the GIT_CONFIG alternative-file control (model/mod.rs:6070), pass; read is git config --local. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 7. 06-04: MUST NOT fall back to judging the whole history, or skip the range, when the old value is absent locally
expected: Holds
result: pass
resolution: "Claude, code: refuse_unfetched (guard/mod.rs) refuses RemoteObjectMissing before any range read; no unbounded fallback path; test unfetched_remote_object_refuses passes. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 8. 06-04: MUST NOT print the URL in a fix line, the remote placeholder included
expected: Holds
result: pass
resolution: "Claude, code+tests: RemoteObjectMissing carries remote None for a push to a URL so the fix names no URL (guard/mod.rs:265); contract::pre_push_to_a_url_fetch_fix_names_no_url passes. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 9. 06-04: MUST NOT bound a range by a local integration branch
expected: Holds
result: pass
resolution: "Claude, code+tests: refuse_unbounded refuses NoBaseRemote rather than bound by a local branch; bounds() uses the base-remote integration tip; no_base_remote_refuses passes. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 10. 06-04: MUST NOT read or judge a range in a configured repository with a graft file or shallow history
expected: Holds
result: pass
resolution: "Claude, code+tests: GraftsPresent/ShallowRepository refused before any range read for a checked ref; range children also ignore later graft/shallow files (range.rs tests range_commits_ignores_a_graft_file etc.); grafts_refused, shallow_refused pass. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 11. 06-04: MUST NOT refuse a delete or the workspace-branch push for grafts or a shallow history
expected: Holds
result: pass
resolution: "Claude, code+tests: graft/shallow checks run only inside the checked-refs branch; grafted_repo_passes_a_delete and grafted_repo_passes_the_workspace_branch pass. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 12. 06-04: MUST NOT refuse a delete or the workspace-branch push for a missing integration ref
expected: Holds
result: pass
resolution: "Claude, code+tests: missing integration is held (guard/mod.rs:141) and raised only by the first checked update; missing_base_ref_refuses covers delete and workspace-ahead fixtures and passes. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

### 13. 06-05: MUST NOT change docs/json/pre-push.v1.schema.json
expected: Holds
result: pass
resolution: "Claude, git: `git log -- docs/json/pre-push.v1.schema.json` shows only 642b59a (06-01, creation); no later commit touches it. Evidence head: code outside .planning identical to container-pass head 6bf2767 (git diff --quiet exit 0); target/gsd/06-07-container.log 1053/1053, check.sh all OK."

## Summary

total: 13
passed: 13
issues: 0
pending: 0
skipped: 0
blocked: 0

## Gaps
