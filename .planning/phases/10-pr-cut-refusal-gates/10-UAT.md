---
status: complete
phase: 10-pr-cut-refusal-gates
source: 10-01-SUMMARY.md, 10-02-SUMMARY.md, 10-03-SUMMARY.md, 10-04-SUMMARY.md, 10-05-SUMMARY.md, 10-06-SUMMARY.md, 10-07-SUMMARY.md, 10-08-SUMMARY.md, 10-09-SUMMARY.md, 10-10-SUMMARY.md, 10-11-SUMMARY.md, 10-12-SUMMARY.md
started: 2026-12-14T16:47:57Z
updated: 2026-12-14T16:51:39.097Z
---

## Current Test

[testing complete]

## Tests

### 1. 10-01 D2: REQUIREMENTS.md CONF-01, PRCUT-05 (second check), PRCUT-09 (Gate A and
expected: REQUIREMENTS.md CONF-01, PRCUT-05 (second check), PRCUT-09 (Gate A and Gate B) and DIV-01 state D-11..D-15
result: pass
source: automated
coverage_id: D2

### 2. 10-01 D3: ROADMAP Phase 10 SC2 gains the rename-detection clause and SC4 names b
expected: ROADMAP Phase 10 SC2 gains the rename-detection clause and SC4 names both refusal points
result: pass
source: automated
coverage_id: D3

### 3. 10-01 D4: 04-CONTEXT.md D-12 is followed by the Phase 10 amendment line and noth
expected: 04-CONTEXT.md D-12 is followed by the Phase 10 amendment line and nothing else changed there
result: pass
source: automated
coverage_id: D4

### 4. 10-01 D1: 10-CONTEXT.md records both checkpoint answers, who gave them, the date
expected: 10-CONTEXT.md records both checkpoint answers, who gave them, the date, and each planner settlement with the checkpoint that showed it
result: pass
evidence: "Record comparison (Codex, 2026-12-14): full DevFlow ledger entries 18f0e393bbbb44d4 and 18f2e398d7462ba3 compared against 10-CONTEXT.md lines 149-179. They record denniyahh's 2026-12-13 selections manifest-shared and iso-basic-at, with no overrides. The first checkpoint showed the DIV-02 settlement; the second showed the malformed record, no-gap reason, different scope and landed-keyword settlements. The context names the correct checkpoint for each and accurately records both decisions."
coverage_id: D1
human_reason: human_judgment
rationale: The grep proves the heading exists, not that the wording matches what the owner answered through devflow_ask; the owner should confirm the record reads as their answer

### 5. 10-02 D1: `shared <path>` parses with the same quoting, normalisation and prefix
expected: `shared <path>` parses with the same quoting, normalisation and prefix rules as only and modified (D-11)
result: pass
source: automated
coverage_id: D1

### 6. 10-02 D2: shared overlapping only refuses naming both lines; shared may overlap
expected: shared overlapping only refuses naming both lines; shared may overlap modified (04 D-12 as amended)
result: pass
source: automated
coverage_id: D2

### 7. 10-02 D3: Model::is_shared is false for any personal path (built-in or only-cove
expected: Model::is_shared is false for any personal path (built-in or only-covered) and respects the component prefix rule
result: pass
source: automated
coverage_id: D3

### 8. 10-02 D4: wsx check accepts a workspace addition a shared entry covers and still
expected: wsx check accepts a workspace addition a shared entry covers and still refuses it without the entry (D-14)
result: pass
source: automated
coverage_id: D4

### 9. 10-02 D5: A shared entry is never stale, is redundant_builtin under a built-in,
expected: A shared entry is never stale, is redundant_builtin under a built-in, and is judged apart from a modified entry of the same path
result: pass
source: automated
coverage_id: D5

### 10. 10-03 D2: The leak message names each path as a shell_path word, or C-quoted whe
expected: The leak message names each path as a shell_path word, or C-quoted when shell_path declines it, in input order
result: pass
source: automated
coverage_id: D2

### 11. 10-03 D3: wsx cut --json prints schema_version 2, validated by the pinned docs/j
expected: wsx cut --json prints schema_version 2, validated by the pinned docs/json/cut.v2.schema.json; cut.v1 and its pin are unchanged
result: pass
source: automated
coverage_id: D3

### 12. 10-03 D1: wsx cut refuses with personal_path_leak when any commit in git's base.
expected: wsx cut refuses with personal_path_leak when any commit in git's base..tip changes a personal path. It names each commit and path, writes no PR branch or record, and leaves no cut worktree.
result: skipped
reason: "Deferred follow-up: end-to-end replay-time alteration coverage is outside the defensive substitution previously approved by the operator and recorded in c0170bb and the Phase 10 discussion log."
evidence: "Bounded evidence only, no end-to-end claim: the production audit is exercised with synthetic observations (cfg(test) candidates) and ordinary CLI controls, and those checks pass. The end-to-end replay-time alteration path stays unverified."
coverage_id: D1
human_reason: human_judgment
rationale: By operator direction the audit is tested only through a cfg(test) synthetic candidate. The original replay-time path alteration (a hook rewriting the temporary worktree) is not reproduced and has no end-to-end test, so a human must accept that coverage boundary (WINDOWS.md entry 9).

### 13. 10-04 D1: wsx cut refuses with exit 1 and unclassified_path before the leftover
expected: wsx cut refuses with exit 1 and unclassified_path before the leftover sweep and the fetch when the workspace adds a path no built-in, only or shared entry classifies; every ref, origin/develop included, stays unchanged
result: pass
source: automated
coverage_id: D1

### 14. 10-04 D2: The same fixture with shared tools declared passes Gate A and cuts (co
expected: The same fixture with shared tools declared passes Gate A and cuts (counterpart control)
result: pass
source: automated
coverage_id: D2

### 15. 10-04 D3: Gate A and wsx check classify additions through one function, check::u
expected: Gate A and wsx check classify additions through one function, check::unclassified_additions (D-14)
result: pass
source: automated
coverage_id: D3

### 16. 10-04 D4: When the workspace does not contain the local integration tip, the Gat
expected: When the workspace does not contain the local integration tip, the Gate A refusal ends with run wsx sync first (research Pitfall 3)
result: pass
source: automated
coverage_id: D4

### 17. 10-04 D5: Every Phase 9 cut scenario and contract test declares shared src and k
expected: Every Phase 9 cut scenario and contract test declares shared src and keeps its outcome; cut --json still matches cut.v2
result: pass
source: automated
coverage_id: D5

### 18. 10-05 D1: wsx cut refuses with exit 1 and unauthorized_path after the replay and
expected: wsx cut refuses with exit 1 and unauthorized_path after the replay and the audit, before the record and publish, when the PR tip adds over the fetched base a non-personal path no shared entry authorizes, naming each path; no PR branch, no record, no temporary worktree left
result: pass
source: automated
coverage_id: D1

### 19. 10-05 D2: Direct-only control pair: the same shared tooling declaration refuses
expected: Direct-only control pair: the same shared tooling declaration refuses when it reached workspace/dev through a landed feature and publishes when committed directly on it
result: pass
source: automated
coverage_id: D2

### 20. 10-05 D3: A declaration by a picked commit, by a commit after the oldest pick in
expected: A declaration by a picked commit, by a commit after the oldest pick inside the source, or by a selected Drop commit never authorizes; V1, a declaration made on the workspace after the fork, does
result: pass
source: automated
coverage_id: D3

### 21. 10-05 D4: No fork point on the workspace tip's full first-parent line authorizes
expected: No fork point on the workspace tip's full first-parent line authorizes nothing, with no merge-base fallback, even when source and workspace share history off that line; forked from the rebuilt workspace, the path publishes
result: pass
source: automated
coverage_id: D4

### 22. 10-05 D5: The pure rule: fork point, cut range with a base fork point, fail-clos
expected: The pure rule: fork point, cut range with a base fork point, fail-closed manifests and the tip-manifest condition; the two git reads match git rev-list
result: pass
source: automated
coverage_id: D5

### 23. 10-05 D6: Phase 9 flows keep working with their roots declared: scoped workspace
expected: Phase 9 flows keep working with their roots declared: scoped workspace cuts, the post-land scoped cut, re-cuts, the adjacency edge and every other cut and signing test; the full gate is green
result: pass
source: automated
coverage_id: D6

### 24. 10-06 D1: A cut whose PR branch is the exact recorded result of an earlier cut o
expected: A cut whose PR branch is the exact recorded result of an earlier cut of this source replaces branch and record in one transaction from the recorded values, writes no backup, and names the old and new tips in the verdict and JSON (D-01)
result: pass
source: automated
coverage_id: D1

### 25. 10-06 D2: Every other existing PR branch refuses before the fetch as pr_branch_e
expected: Every other existing PR branch refuses before the fetch as pr_branch_exists with its own message and JSON existing: no_record, commits_on_top, rewritten (a pruned recorded tip and a symbolic branch included), other_source, malformed_record naming the line
result: pass
source: automated
coverage_id: D2

### 26. 10-06 D3: A record whose version line wsx does not know refuses as unknown_recor
expected: A record whose version line wsx does not know refuses as unknown_record_version naming the version
result: pass
source: automated
coverage_id: D3

### 27. 10-06 D4: A PR branch checked out, being rebased or bisected in any worktree, or
expected: A PR branch checked out, being rebased or bisected in any worktree, or held by a prunable worktree refuses as pr_branch_checked_out naming the worktree, before the fetch and again after prepare (D-04)
result: pass
source: automated
coverage_id: D4

### 28. 10-06 D5: Upstream configuration refuses only a create; a re-cut after git push
expected: Upstream configuration refuses only a create; a re-cut after git push -u replaces the branch and leaves branch.<pr>.* alone (D-17)
result: pass
source: automated
coverage_id: D5

### 29. 10-06 D6: A lost acknowledgment of a replace is success when both refs hold the
expected: A lost acknowledgment of a replace is success when both refs hold the new values, and changed_during_cut otherwise; the create recovery is unchanged
result: pass
source: automated
coverage_id: D6

### 30. 10-07 D1: wsx cut --force replaces an existing PR branch that refuses for a forc
expected: wsx cut --force replaces an existing PR branch that refuses for a forcible reason and writes refs/wsx/backup/<pr>@<YYYYMMDDTHHMMSSZ> at the old tip in the same transaction as the PR branch and record (D-02, D-03)
result: pass
source: automated
coverage_id: D1

### 31. 10-07 D2: Before the publish, --force prints each commit reachable from the old
expected: Before the publish, --force prints each commit reachable from the old tip and not from the new replay; the report and JSON repeat them with the backup ref and the replaced tip, and the verdict names the backup
result: pass
source: automated
coverage_id: D2

### 32. 10-07 D3: --force never gets past a holder or an unknown record version, and on
expected: --force never gets past a holder or an unknown record version, and on the exact recorded result it is the D-01 replace with no backup
result: pass
source: automated
coverage_id: D3

### 33. 10-07 D4: Backup stamp is UTC basic ISO 8601 from the system clock; a taken name
expected: Backup stamp is UTC basic ISO 8601 from the system clock; a taken name gets -2, -3, ...; a nested name is skipped
result: pass
source: automated
coverage_id: D4

### 34. 10-07 D5: The five forcible refusals end with the --force hint; both harness pin
expected: The five forcible refusals end with the --force hint; both harness pins carry it byte for byte; the cut usage line shows [--force]; {stamp} matches clock-stamped ref names
result: pass
source: automated
coverage_id: D5

### 35. 10-08 D1: A harness scenario runs wsx cut --force end to end: the PR branch is t
expected: A harness scenario runs wsx cut --force end to end: the PR branch is the new replay, the record is written, and refs/wsx/backup/feature/phase-1-pr@{stamp} holds the old PR tip; without --force the same fixture refuses with the no_record message and every ref unchanged (D-02, D-03)
result: pass
source: automated
coverage_id: D1

### 36. 10-08 D2: wsx_argv maps force to --force and allow_incomplete to --allow-incompl
expected: wsx_argv maps force to --force and allow_incomplete to --allow-incomplete REASON, after --allow-dirty and before the PR branch (D-06)
result: pass
source: automated
coverage_id: D2

### 37. 10-08 D3: The oracle adapter declines a cut with force or allow_incomplete set a
expected: The oracle adapter declines a cut with force or allow_incomplete set as not implemented, and every scenario with an oracle side keeps its outcome
result: pass
evidence: "Code inspection and regression evidence (Codex, 2026-12-14): tests/harness/oracle.rs lines 286-292 dispatch both unsupported flags directly to not_implemented, and the supported fall-through explicitly requires force=false and allow_incomplete=None. The 10-08 summary and target/gsd/261213-rv5-all.log record the successful oracle self-test and passing full suite for existing oracle scenarios. Inspection is the evidence for the two decline branches; they were not separately executed."
coverage_id: D3
human_reason: human_judgment
rationale: No scenario runs a forced or allow-incomplete cut on the oracle side (both are Rust only), so the two decline arms in oracle.rs are shown by reading the code and by the exhaustive match compiling, not by a test

### 38. 10-09 D1: A scoped cut that leaves out a commit since the fork whose non-persona
expected: A scoped cut that leaves out a commit since the fork whose non-personal change is not on the fetched base refuses with exit 1 and incomplete_cut, naming each such commit with its subject, before any replay worktree exists and with every ref unchanged
result: pass
source: automated
coverage_id: D1

### 39. 10-09 D2: A left-out commit whose change a trial replay proves is on the base is
expected: A left-out commit whose change a trial replay proves is on the base is accepted, recorded as landed <id> after the selected entries, listed in JSON landed and reported as 'wsx cut: landed ID SUBJECT'
result: pass
source: automated
coverage_id: D2

### 40. 10-09 D3: The trial's research controls: identical and landed-plus-unrelated are
expected: The trial's research controls: identical and landed-plus-unrelated are accounted; landed-then-reverted, partial, superseded and upstream-renamed (with -X no-renames) are gaps
result: pass
source: automated
coverage_id: D3

### 41. 10-09 D4: The landed record line round-trips through the parser, and Phase 9 rec
expected: The landed record line round-trips through the parser, and Phase 9 records without it still parse
result: pass
source: automated
coverage_id: D4

### 42. 10-09 D5: Full gate green after the last commit
expected: Full gate green after the last commit
result: pass
source: automated
coverage_id: D5

### 43. 10-10 D1: wsx cut --scope S --allow-incomplete REASON publishes despite check-1
expected: wsx cut --scope S --allow-incomplete REASON publishes despite check-1 gaps; JSON left_out lists each gap and incomplete_reason holds the reason; stderr has 'wsx cut: left out ID SUBJECT: REASON' per left-out commit
result: pass
source: automated
coverage_id: D1

### 44. 10-10 D2: The cut record stores the reason (C-quoted) right after the optional s
expected: The cut record stores the reason (C-quoted) right after the optional scope line and marks each gap left-out <id> after the selected entries and before the landed ones; parse accepts reason only at line 6, or line 7 after a scope; older records still parse
result: pass
source: automated
coverage_id: D2

### 45. 10-10 D3: An empty or whitespace-only --allow-incomplete reason exits 2 with 'ws
expected: An empty or whitespace-only --allow-incomplete reason exits 2 with 'wsx: invalid --allow-incomplete reason' before the repository is read
result: pass
source: automated
coverage_id: D3

### 46. 10-10 D4: --allow-incomplete on a cut with no gap is accepted and records and pr
expected: --allow-incomplete on a cut with no gap is accepted and records and prints nothing for it
result: pass
source: automated
coverage_id: D4

### 47. 10-10 D5: incomplete_cut names --allow-incomplete as the way past it, and every
expected: incomplete_cut names --allow-incomplete as the way past it, and every cut usage pin carries the new flag
result: pass
source: automated
coverage_id: D5

### 48. 10-10 D6: Full gate green after the last commit
expected: Full gate green after the last commit
result: pass
source: automated
coverage_id: D6

### 49. 10-11 D1: wsx cut refuses with kind unexplained_path, naming each path, when the
expected: wsx cut refuses with kind unexplained_path, naming each path, when the PR tip changes over the base a non-personal path no replayed commit touched and that is not the base's rename of a touched path; nothing is published and the cut worktree is removed
result: pass
source: automated
coverage_id: D1

### 50. 10-11 D2: A path the base renamed from a touched file is explained, so an upstre
expected: A path the base renamed from a touched file is explained, so an upstream rename of a shared file still cuts (09 D-26)
result: pass
source: automated
coverage_id: D2

### 51. 10-11 D3: Repo::renamed_from_touched returns only renames whose source was touch
expected: Repo::renamed_from_touched returns only renames whose source was touched, as raw bytes (café.txt as 63 61 66 c3 a9 2e 74 78 74); an untouched rename and a copy explain nothing; diff.renames=false does not change it
result: pass
source: automated
coverage_id: D3

### 52. 10-11 D4: Neither --allow-incomplete nor --force gets past check 2: the PR ref,
expected: Neither --allow-incomplete nor --force gets past check 2: the PR ref, cut record and backup refs keep their pre-run values
result: pass
source: automated
coverage_id: D4

### 53. 10-11 D5: The unexplained_path refusal renders through the production JSON paylo
expected: The unexplained_path refusal renders through the production JSON payload and human message and validates against docs/json/cut.v2.schema.json
result: pass
source: automated
coverage_id: D5

### 54. 10-11 D6: Check 2 catches a path changed by replay-time side effects (a hook or
expected: Check 2 catches a path changed by replay-time side effects (a hook or merge driver altering an untouched path) end to end
result: skipped
reason: "Deferred follow-up: end-to-end replay-time alteration coverage is outside the defensive substitution previously approved by the operator and recorded in c0170bb and the Phase 10 discussion log."
evidence: "The synthetic unexplained-path fixture and normal rename-provenance controls cover the production validator. The end-to-end path is explicitly unverified and was not reproduced."
coverage_id: D6
human_reason: human_judgment
rationale: Unverified by design: the operator approved defensive fixture substitution, so no replay-time hook reproduces the original alteration; the production check is exercised only with synthetic candidates at the test-only boundary

### 55. 10-12 D1: The doc test reads docs/json/cut.v2.schema.json, lists all sixteen Ref
expected: The doc test reads docs/json/cut.v2.schema.json, lists all sixteen Refusal kinds, and finds each in docs/cut.md
result: pass
source: automated
coverage_id: D1

### 56. 10-12 D3: Phase gate on the final tree a2a7576: scripts/check.sh all, scripts/ch
expected: Phase gate on the final tree a2a7576: scripts/check.sh all, scripts/check.sh deps, scripts/check-in-container.sh
result: pass
source: automated
coverage_id: D3

### 57. 10-12 D2: docs/cut.md explains shared declarations, re-cut and --force (backup r
expected: docs/cut.md explains shared declarations, re-cut and --force (backup ref and its deletion), --allow-incomplete, the reason/left-out/landed record lines and the check 1 and check 2 limits
result: pass
evidence: "Documentation review (Codex, 2026-12-14): read docs/cut.md in context. The guide explains trusted shared declarations, exact re-cut, force backups and explicit deletion, scoped incomplete cuts and their reason, the distinction between left-out and landed record entries, and the limits of each check and override. The sections identify each behavior and link to the relevant instructions."
coverage_id: D2
human_reason: human_judgment
rationale: The greps prove the required phrases and headings exist. Whether the prose is accurate and readable is a reader's judgment

### 58. WR-01: operator decision on D-04 holder scope (rebase --update-refs stacks)
expected: Operator decision on 10-REVIEW.md WR-01: either amend D-04 to also refuse a PR branch listed in another worktree's rebase-merge/update-refs (a `git rebase --update-refs` stack), or record a deferral or skip with its reason in 10-REVIEW-DISPOSITION.md
result: skipped
reason: "Deferred follow-up: denniyahhco/wsx#82 (https://github.com/denniyahhco/wsx/issues/82). Operator sign-off 2026-12-14: stacked rebase --update-refs holder handling deferred; D-04 as committed does not include stacked holders; phase verifier verified 84/84 must-haves and Validate reported pass. Recorded consequence: a pending rebase ref update can fail; existing safeguards preserve branch work. D-04 and production code unchanged."

## Summary

total: 58
passed: 55
issues: 0
pending: 0
skipped: 3
blocked: 0

## Gaps

[none yet]

## Deferred Follow-Ups

- test: 58
  idea: "WR-01: stacked rebase --update-refs holder handling for the D-04 PR-branch holder check — denniyahhco/wsx#82 (https://github.com/denniyahhco/wsx/issues/82)"
  deferred_at: 2026-12-14
- test: 12
  idea: "End-to-end replay-time alteration coverage (a hook or merge driver altering a path during replay) for test 12; outside the defensive substitution approved by the operator in c0170bb and the Phase 10 discussion log"
  deferred_at: 2026-12-14
- test: 54
  idea: "End-to-end replay-time alteration coverage (a hook or merge driver altering a path during replay) for test 54; outside the defensive substitution approved by the operator in c0170bb and the Phase 10 discussion log"
  deferred_at: 2026-12-14
