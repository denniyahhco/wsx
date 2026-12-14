---
phase: "10"
slug: "pr-cut-refusal-gates"
status: verified
threats_open: 0
asvs_level: 1
register_authored_at_plan_time: true
created: "2026-12-13"
---

# Phase 10 Security

The audit checks the planned mitigations at ASVS level 1 (block_on: high) against source at
`6d36e6c`: each named function, test and file exists, and the cut's gate order in
`src/cut/mod.rs` matches the plans. Gate A runs at l.462, then the preflight holder check at
l.488, the fetch at l.503, fidelity check 1 at l.604, the audit at l.692, Gate B at l.696,
fidelity check 2 at l.721, and the publish transaction with a second holder check at l.839-842.
This audit did not run the test suite. That the named tests pass rests on the plan summaries
and the phase gate in 10-12, not on this run.

## Trust Boundaries

| Boundary | Data or state |
|---|---|
| Auto-answered decisions and phase plans | Jev-only decisions, one-way formats, earlier locked decisions |
| Workspace-branch `.wsx.conf` and wsx | `shared`, `only` and personal declarations, historical manifest blobs |
| User hooks, merge drivers, git config and replay children | Commits rewritten inside the temporary worktree |
| Replayed range and published PR branch | What leaves the machine on the next push |
| `refs/wsx/cut/*` records, other worktrees and concurrent git | Record blobs, branch holders, ref transactions |
| `--force`, `--allow-incomplete` and the system clock | Discarded commits, backup refs, left-out work, user reason bytes |
| Harness argv mapping and documentation | Scenario argv, refusal kinds, user guidance |

## Threat Register

| Threat ID | Category | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|
| T-10-01 | Repudiation | medium | mitigate | Blocking-human checkpoints; the owner answered in person through devflow_ask, not Jev, recorded in [10-01](10-01-SUMMARY.md) and 10-CONTEXT.md | closed |
| T-10-02 | Tampering | high | mitigate | Owner accepted the 04 D-12 change at 10-01 Task 1; amendment line under 04-CONTEXT.md D-12. See [10-01](10-01-SUMMARY.md) | closed |
| T-10-SC | Tampering | high | mitigate | No phase-10 commit touches `Cargo.toml`, `Cargo.lock` or `deny.toml` (`git log` over those paths) | closed |
| T-10-03 | Information disclosure | high | mitigate | `Model::is_shared` and unit test `is_shared_is_false_for_a_personal_path`. See [10-02](10-02-SUMMARY.md) | closed |
| T-10-04 | Tampering | low | mitigate | Shared fixture writes `.wsx.conf` only; shared scenarios are rust_only. See [10-02](10-02-SUMMARY.md) | closed |
| T-10-05 | Tampering | medium | mitigate | Shared lines use the same `read_line`, `path_value` and `normalize_path`; proptest round-trip. See [10-02](10-02-SUMMARY.md) | closed |
| T-10-06 | Information disclosure | high | mitigate | `audit` over base..tip with `PATHS_ARGS` (src/cut/mod.rs l.692, before the transaction); `audit_refuses_synthetic_personal_path`. See [10-03](10-03-SUMMARY.md) | closed |
| T-10-07 | Information disclosure | high | mitigate | Raw `-z` bytes through `Model::is_personal`; non-ASCII scenario path. See [10-03](10-03-SUMMARY.md) | closed |
| T-10-08 | Tampering | medium | mitigate | Printed paths go through `shell_path` or `c_quote`. See [10-03](10-03-SUMMARY.md) | closed |
| T-10-09 | Repudiation | medium | mitigate | `docs/json/cut.v2.schema.json`, `schema_version` 2, cut.v1 blob kept. See [10-03](10-03-SUMMARY.md) | closed |
| T-10-10 | Information disclosure | high | mitigate | Gate A (`check::unclassified_additions`, src/cut/mod.rs l.462) runs before the fetch at l.503. See [10-04](10-04-SUMMARY.md) | closed |
| T-10-11 | Tampering | medium | mitigate | One function `check::unclassified_additions` serves cut and check; `unclassified_additions_skip_personal_only_and_shared`. See [10-04](10-04-SUMMARY.md) | closed |
| T-10-12 | Denial of service | low | mitigate | Refusal names `wsx sync` when the workspace lacks the integration tip. See [10-04](10-04-SUMMARY.md) | closed |
| T-10-13 | Elevation of privilege | high | mitigate | Cut range holds every selected commit; self, split and dropped contract tests and mutation 2. See [10-05](10-05-SUMMARY.md) | closed |
| T-10-14 | Elevation of privilege | high | mitigate | Direct-only first-parent introductions; control pair and mutation 1. See [10-05](10-05-SUMMARY.md) | closed |
| T-10-15 | Tampering | medium | mitigate | `an_unparsable_manifest_introduces_nothing`. See [10-05](10-05-SUMMARY.md) | closed |
| T-10-16 | Information disclosure | high | mitigate | Gate B (`shared::unauthorized_paths`, src/cut/mod.rs l.696-708) after the audit, before any ref write, no override. See [10-05](10-05-SUMMARY.md) | closed |
| T-10-38 | Elevation of privilege | high | mitigate | `cut_refuses_a_new_path_when_no_workspace_commit_is_a_fork_point` and the merge-base-fallback mutation 3. See [10-05](10-05-SUMMARY.md) | closed |
| T-10-17 | Tampering | high | mitigate | Exact-match rule and `Update` with old values in one transaction. See [10-06](10-06-SUMMARY.md) | closed |
| T-10-18 | Tampering | medium | mitigate | `record::parse`, `unknown_record_version`, `malformed_record` naming the line. See [10-06](10-06-SUMMARY.md) | closed |
| T-10-19 | Tampering | high | mitigate | `pr_branch_holder` in preflight (l.1224) and after prepare (l.842). See [10-06](10-06-SUMMARY.md) | closed |
| T-10-20 | Repudiation | medium | mitigate | Both refs read after a failed commit; success only for direct refs at the new values. See [10-06](10-06-SUMMARY.md) | closed |
| T-10-21 | Tampering | high | mitigate | Backup ref in the same transaction as the PR and record updates; failed-transaction test. See [10-07](10-07-SUMMARY.md) | closed |
| T-10-22 | Tampering | medium | mitigate | `-N` suffix loop skipping taken and nested names; unit tests in src/cut/backup.rs. See [10-07](10-07-SUMMARY.md) | closed |
| T-10-23 | Elevation of privilege | high | mitigate | Holder and unknown-version refusals before `force` applies (src/cut/mod.rs l.1224-1248); "even with force" tests. See [10-07](10-07-SUMMARY.md) | closed |
| T-10-24 | Repudiation | low | accept | Stamp is informational; collisions handled. Planned disposition in [10-07-PLAN](10-07-PLAN.md) | closed |
| T-10-36 | Tampering | low | mitigate | `rust::every_action_maps_to_a_wsx_command` pins argv per flag. See [10-08](10-08-SUMMARY.md) | closed |
| T-10-37 | Repudiation | medium | mitigate | `Tip::SameAs` against a tag on the old PR tip. See [10-08](10-08-SUMMARY.md) | closed |
| T-10-25 | Tampering | high | mitigate | Check 1 refuses gaps with `IncompleteCut` before the replay worktree (src/cut/mod.rs l.604-613). See [10-09](10-09-SUMMARY.md) | closed |
| T-10-26 | Tampering | high | mitigate | `differing_tree_paths` after the trial; reverted control unit test. See [10-09](10-09-SUMMARY.md) | closed |
| T-10-27 | Tampering | medium | mitigate | `-X no-renames` pinned in argv; rename control unit test. See [10-09](10-09-SUMMARY.md) | closed |
| T-10-28 | Tampering | medium | mitigate | Reason on stderr through `safe_diagnostic`; record stores `c_quote`; JSON bytes encoding. See [10-10](10-10-SUMMARY.md) | closed |
| T-10-29 | Tampering | medium | mitigate | Record parser accepts the reason only at line 6 or 7. See [10-10](10-10-SUMMARY.md) | closed |
| T-10-30 | Repudiation | medium | mitigate | Left-out entries and reason in the record; empty reason exits 2. See [10-10](10-10-SUMMARY.md) | closed |
| T-10-31 | Tampering | high | mitigate | Check 2 after Gate B and before the record (src/cut/mod.rs l.721), no override. See [10-11](10-11-SUMMARY.md) | closed |
| T-10-32 | Tampering | medium | mitigate | Explicit `-M -l0`, no `-C`; config-independence unit test. See [10-11](10-11-SUMMARY.md) | closed |
| T-10-33 | Spoofing | medium | mitigate | Rename explains only a touched source; `history_read` and `parse_path_moves`; laundering control and mutation. See [10-11](10-11-SUMMARY.md) | closed |
| T-10-34 | Repudiation | low | mitigate | Doc test pins every cut.v2 refusal kind in `docs/cut.md`. See [10-12](10-12-SUMMARY.md) | closed |
| T-10-35 | Information disclosure | medium | mitigate | `docs/cut.md` states personal paths stay personal and shared never overlaps only. See [10-12](10-12-SUMMARY.md) | closed |

## Accepted Risks Log

| Threat | Recorded scope | Source |
|---|---|---|
| T-10-24 | Clock skew can produce an odd backup stamp; the stamp is informational and collisions are handled | [Planned disposition](10-07-PLAN.md) |

## Security Audit Trail

| Audit date | Registered | Closed within the recorded scope | Open at the configured threshold |
|---|---|---|---|
| 2026-12-13 | 39 | 39 | 0 |

## Sign-Off

- [x] All registered threats have a disposition.
- [x] The planned accepted risk is recorded.
- [x] No registered threat is open at the configured threshold (L1 source and symbol depth; test runs not repeated by this audit).
