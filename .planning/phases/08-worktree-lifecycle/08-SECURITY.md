---
phase: "8"
slug: "worktree-lifecycle"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-08"
---

# Phase 8 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| a branch the user names -> the workspace branch | land merges it into the branch that carries personal files | branch, ref and path names; repository contents |
| a user's existing branch or worktree -> wsx new | new now moves (fast-forward only) or records branches it did not create | branch, ref and path names; repository contents |
| argv -> refs and paths | the branch operand becomes a ref name, a record name and a directory under the main worktree | branch, ref and path names; repository contents |
| git's background maintenance -> test cleanup | a detached child writes into a tree the test is removing | branch, ref and path names; repository contents |
| local remote-tracking ref -> the landed judgement | a stale ref can only make rm refuse (D-15) | branch, ref and path names; repository contents |
| local remote-tracking ref -> the landed judgement | a stale ref can only make the check say not landed (D-15) | branch, ref and path names; repository contents |
| refs under refs/wsx/new/ -> workspace-branch inference | any ref there, written by wsx or by hand, removes a candidate | branch, ref and path names; repository contents |
| sync's merge step -> three callers | a change to the shared step changes sync | branch, ref and path names; repository contents |
| sync's result -> new's decision to continue | an error class decides whether new builds on a workspace sync may have left half-done | branch, ref and path names; repository contents |
| the branch's history -> what counts as its own change | merges decide what is absorbed from the workspace and what stays the branch's | branch, ref and path names; repository contents |
| the runner's environment -> in-process tests | HOME, global and system git config and ceiling variables of whoever runs the suite | branch, ref and path names; repository contents |
| wsx -> a feature worktree the user works in | update merges into it and may leave a conflict there | branch, ref and path names; repository contents |
| wsx -> the user's branches and worktrees | rm deletes a branch, its worktree (with ignored files) and its record | branch, ref and path names; repository contents |
| wsx -> the user's repository | new writes a branch, a worktree and a ref under refs/wsx/ | branch, ref and path names; repository contents |
| wsx rm --force -> the user's uncommitted and unpublished work | the one path that deletes work on purpose | branch, ref and path names; repository contents |
| wsx's printed fix -> the user's shell | a repository path chosen by whoever named its directory reaches a command the user pastes | branch, ref and path names; repository contents |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-08-01 | Spoofing | rerun_scrubbed (a runner config that makes a refusal test pass or fail) | medium | mitigate | rerun_scrubbed (src/git/testing.rs) with ceiling and safe.directory subject/control tests green | closed |
| T-08-02 | Denial of service | suite wall time (every in-process test runs twice) | low | accept | accepted (D-01); see Accepted Risks Log | closed |
| T-08-03 | Tampering | ForeignOwner's fix line (command substitution in the path runs when pasted) | high | mitigate | shell_path quoting (src/git/quote.rs); foreign_owner_fix_does_not_run_a_substitution and its unquoted control green | closed |
| T-08-04 | Denial of service | harness and plan-embedded scratch clones (cleanup fails while maintenance writes) | low | mitigate | maintenance.auto false in harness env (tests/harness/env.rs); harness_commits_start_no_background_maintenance and control green | closed |
| T-08-05 | Spoofing | resolve's recorded set (a hand-written or stale record hides the real workspace branch) | medium | mitigate | inference with no remaining candidate stops check (exit 3); check_with_its_only_candidate_recorded_finds_no_workspace_branch green | closed |
| T-08-06 | Elevation of privilege | the guard (a record weakening what the guard checks) | high | mitigate | guard returns NotConfigured unless wsx.sourceBranch is set (src/guard/mod.rs run); pre_push_refuses_a_personal_path_when_the_workspace_branch_has_a_record green; manual control: pre-push exits 0 "not configured" with sourceBranch unset both with and without a record, so a record does not change what the guard checks (review WR-04 not reproduced as record-caused) | closed |
| T-08-07 | Tampering | branch operand (path traversal or option injection through the name) | high | mitigate | is_branch_name (src/git/refs.rs) refuses HEAD, leading "-" and anything gix rejects as a ref name; new_with_* usage tests green | closed |
| T-08-08 | Tampering | record write (overwriting another branch's record) | medium | mitigate | record written with update-ref and stale_record refusal (src/worktree/new.rs); new_refuses_a_stale_record green | closed |
| T-08-09 | Elevation of privilege | protected names (recording the workspace or integration branch as wsx-made would drop it from inference) | high | mitigate | protected_branch refusal in new/update/land/rm; new_refuses_the_workspace_branch green | closed |
| T-08-10 | Tampering | printed fix commands | medium | mitigate | shell_word / shell_path (src/git/quote.rs) used for printed fixes | closed |
| T-08-11 | Tampering | new after a failed sync merge (a branch made on a workspace mid-merge or with an unverified merge) | high | mitigate | fetch_failed (src/sync/mod.rs); fetch_failed_is_only_the_fetch_child and new_stops_when_sync_fails_otherwise green | closed |
| T-08-12 | Repudiation | a sync warning lost in --json output | low | mitigate | sync member in new JSON schema; every_command_output_matches_its_schema green | closed |
| T-08-13 | Tampering | fast-forward of an existing branch (losing commits or local edits) | high | mitigate | git merge --ff-only in the branch worktree; new_rerun_reports_a_refused_fast_forward green | closed |
| T-08-14 | Spoofing | attach by name (checking out a tag or remote branch of the same name) | medium | mitigate | new_attaches_the_branch_not_a_same_named_tag green | closed |
| T-08-15 | Tampering | the extracted merge step (sync's own-merge proof or abort rule silently changed) | high | mitigate | 08-07 SUMMARY refactor proof: sync:: suite 169 tests before and after, same names | closed |
| T-08-16 | Tampering | update in a dirty or busy worktree (merging over uncommitted work) | high | mitigate | holder_checks (src/sync/mod.rs) before merge; update_refuses_a_dirty_branch_worktree and update_refuses_a_branch_worktree_mid_rebase green | closed |
| T-08-17 | Repudiation | a conflict wsx resolved or hid | medium | mitigate | LeaveInPlace (src/worktree/update.rs); update_leaves_a_conflict_in_the_branch_worktree green | closed |
| T-08-18 | Spoofing | origin proof (landing a branch not made from the workspace, such as an upstream or integration branch) | medium | mitigate | land_refuses_a_branch_made_from_the_integration_branch, land_accepts_a_criss_cross_branch_with_one_workspace_base green | closed |
| T-08-19 | Tampering | land over a dirty or busy workspace worktree | high | mitigate | land_refuses_a_dirty_workspace_worktree, land_aborts_its_own_conflict_when_run_elsewhere green | closed |
| T-08-20 | Tampering | landed check (a false "landed" lets rm delete a branch whose change has not reached the integration branch) | high | mitigate | landed check via diff-tree patch-ids (src/git/patches.rs, src/worktree/landed.rs); near_edit_then_squash_is_not_landed, half_landed_is_not_landed green. Review WR-03 is a false not-landed (refuses), the safe direction for this threat | closed |
| T-08-21 | Tampering | branch and record deletes racing another writer | medium | mitigate | update-ref --no-deref -d with expected old id (src/git/merge.rs, src/model/mod.rs) | closed |
| T-08-22 | Elevation of privilege | rm on a branch wsx did not create | medium | mitigate | rm_refuses_an_unrecorded_branch green | closed |
| T-08-23 | Information disclosure | ignored files (build outputs, local secrets) deleted silently | low | accept | accepted (D-23); see Accepted Risks Log; rm_reports_the_ignored_paths_it_removed green | closed |
| T-08-24 | Tampering | rm without --force (untracked work deleted by git worktree remove's own rules) | high | mitigate | rm_refuses_untracked_files green | closed |
| T-08-25 | Repudiation | --force discarding work silently, or listing another feature's change as discarded | medium | mitigate | discarded.paths/commits from the landed verdict; rm_force_lists_only_the_branchs_own_unlanded_paths green. Related review finding WR-03 (over-reports a fast-forwarded workspace commit as discarded) is tracked in 08-REVIEW-DISPOSITION.md | closed |
| T-08-26 | Elevation of privilege | --force removing a locked, protected or elsewhere-checked-out branch | high | mitigate | rm_refuses_a_locked_worktree_even_with_force, rm_refuses_the_workspace_branch_even_with_force green | closed |
| T-08-27 | Tampering | the absorbed set (a merge read as the workspace's hides the branch's own change) | high | mitigate | a_merged_feature_branch_counts_as_the_branchs_own_change green | closed |
| T-08-28 | Tampering | rm's inputs to the landed check (a wrong record target or a fetched ref would change what counts as landed) | high | mitigate | rm_removes_a_squash_landed_branch_after_update_beside_an_unlanded_feature, rm_refuses_a_branch_whose_change_has_not_landed green | closed |
| T-08-SC | Tampering | package installs | high | mitigate | no change to Cargo.toml, Cargo.lock, deny.toml or rust-toolchain.toml between b77596a and HEAD | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

Evidence depth: ASVS L1 (grep-level presence of each control, plus the named tests: all 120 tests in 08-VALIDATION.md's map passed in one targeted run on 2026-12-08). Register authored at plan time, so the auditor agent was not spawned (secure-phase short-circuit).

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-08-01 | T-08-02 | Every in-process test re-executes once under a scrubbed environment; the wall-time cost was measured and recorded | owner (D-01) | 2026-12-08 |
| AR-08-02 | T-08-23 | git worktree remove deletes ignored files in the removed worktree; rm prints how many | owner (D-23) | 2026-12-08 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-08 | 29 | 29 | 0 | /gsd-secure-phase 8 (Claude Opus 5.5) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-08
