---
schema_version: 1
open_count: 0
waived_count: 1
fixed_count: 9
total_count: 10
last_updated: 2026-12-17T01:48:38.738Z
---

# Broken Windows Ledger

> Cross-phase defect register. With `workflow.windows_enforce` enabled, `/gsd-ship` blocks while `open_count > 0`.
> Waive with `gsd-tools windows waive <id> "<reason>"` (reason required).
> Mark fixed with `gsd-tools windows fixed <id>`.

| id | phase | kind | file | line | description | status | reason | recorded_at | resolved_at |
|----|-------|------|------|------|-------------|--------|--------|-------------|-------------|
| 1 | 2 | lint-warning | tests/harness/main.rs |  | cargo fmt does not reach the scenario modules declared inside harness_modules!, so check.sh fmt passes over unformatted sync.rs, worktree.rs and cut.rs | fixed |  | 2026-10-26T18:59:54.892Z | 2026-10-26T19:04:21.018Z |
| 2 | 04 | stub | src/model/mod.rs | 296 | resolve with no wsx.sourceBranch returns NotConfigured with an empty candidate list; workspace-branch candidate selection (D-17, D-21) is plan 04-08's | fixed |  | 2026-11-08T15:28:18.088Z | 2026-12-16T00:53:29.556Z |
| 3 | 04 | deviation | Cargo.lock |  | scripts/check.sh deps fails on RUSTSEC-2026-0486 (rustix 1.1.5); cargo update -p rustix needs the operator, then re-run 04-12's mutation pass | fixed |  | 2026-11-17T02:47:42.137Z | 2026-11-17T03:09:26.533Z |
| 4 | 05 | stub | src/check/mod.rs |  | evaluate: Modified, Deleted and TypeChanged changes yield no problem until 05-04 judges shared-file changes | fixed |  | 2026-11-18T20:01:07.385Z | 2026-12-16T00:53:29.972Z |
| 5 | 8 | stub | src/worktree/report.rs |  | rm_json discarded is always empty and --force is reported but not acted on until 08-11 | fixed |  | 2026-12-08T23:51:32.483Z | 2026-12-09T00:11:32.303Z |
| 6 | 8 | stub | src/worktree/rm.rs |  | a missing branch is git show-ref --verify's error until 08-11 adds no_such_branch | fixed |  | 2026-12-08T23:51:32.631Z | 2026-12-09T00:11:32.458Z |
| 7 | 10 | stub | src/cut/report.rs |  | cut v2 members replaced_tip, backup_ref, discarded, left_out, landed and incomplete_reason are always null or [] until 10-06, 10-07 and 10-10 set them | fixed |  | 2026-12-13T19:15:53.804Z | 2026-12-16T00:53:30.357Z |
| 8 | 10 | stub | src/cut/report.rs |  | cut v2 refusal members commits, existing, recorded_source, record_line, record_version and worktree are always null or [] until 10-04 to 10-12 set them | fixed |  | 2026-12-13T19:15:53.945Z | 2026-12-16T00:53:31.453Z |
| 9 | 10 | unmet-truth | src/cut/mod.rs |  | PRCUT-04 audit is verified only through a cfg(test) synthetic candidate; the original replay-time path alteration (a hook rewriting the temp worktree) is not reproduced and has no end-to-end CLI test, by operator direction | waived | Operator approved for Phase 10.1 shipment. Phase 10 covers the production audit with synthetic candidate controls and ordinary CLI refusals. The original replay-time alteration remains unverified end to end. | 2026-12-13T19:15:54.084Z | 2026-12-16T00:54:55.570Z |
| 10 | 11 | unrun-verify | tests/harness/contract.rs |  | 11-04 actual Husky 9.1.7 lane (WSX_PHASE11_HUSKY_DIR) not run: no authorized provisioning route; only the network-free fixture lane ran | fixed |  | 2026-12-16T19:35:01.250Z | 2026-12-17T01:48:38.738Z |

````json
[
  {
    "id": 1,
    "kind": "lint-warning",
    "phase": "2",
    "file": "tests/harness/main.rs",
    "line": null,
    "description": "cargo fmt does not reach the scenario modules declared inside harness_modules!, so check.sh fmt passes over unformatted sync.rs, worktree.rs and cut.rs",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-26T18:59:54.892Z",
    "resolved_at": "2026-10-26T19:04:21.018Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 2,
    "kind": "stub",
    "phase": "04",
    "file": "src/model/mod.rs",
    "line": 296,
    "description": "resolve with no wsx.sourceBranch returns NotConfigured with an empty candidate list; workspace-branch candidate selection (D-17, D-21) is plan 04-08's",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-11-08T15:28:18.088Z",
    "resolved_at": "2026-12-16T00:53:29.556Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 3,
    "kind": "deviation",
    "phase": "04",
    "file": "Cargo.lock",
    "line": null,
    "description": "scripts/check.sh deps fails on RUSTSEC-2026-0486 (rustix 1.1.5); cargo update -p rustix needs the operator, then re-run 04-12's mutation pass",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-11-17T02:47:42.137Z",
    "resolved_at": "2026-11-17T03:09:26.533Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 4,
    "kind": "stub",
    "phase": "05",
    "file": "src/check/mod.rs",
    "line": null,
    "description": "evaluate: Modified, Deleted and TypeChanged changes yield no problem until 05-04 judges shared-file changes",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-11-18T20:01:07.385Z",
    "resolved_at": "2026-12-16T00:53:29.972Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 5,
    "kind": "stub",
    "phase": "8",
    "file": "src/worktree/report.rs",
    "line": null,
    "description": "rm_json discarded is always empty and --force is reported but not acted on until 08-11",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-12-08T23:51:32.483Z",
    "resolved_at": "2026-12-09T00:11:32.303Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 6,
    "kind": "stub",
    "phase": "8",
    "file": "src/worktree/rm.rs",
    "line": null,
    "description": "a missing branch is git show-ref --verify's error until 08-11 adds no_such_branch",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-12-08T23:51:32.631Z",
    "resolved_at": "2026-12-09T00:11:32.458Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 7,
    "kind": "stub",
    "phase": "10",
    "file": "src/cut/report.rs",
    "line": null,
    "description": "cut v2 members replaced_tip, backup_ref, discarded, left_out, landed and incomplete_reason are always null or [] until 10-06, 10-07 and 10-10 set them",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-12-13T19:15:53.804Z",
    "resolved_at": "2026-12-16T00:53:30.357Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 8,
    "kind": "stub",
    "phase": "10",
    "file": "src/cut/report.rs",
    "line": null,
    "description": "cut v2 refusal members commits, existing, recorded_source, record_line, record_version and worktree are always null or [] until 10-04 to 10-12 set them",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-12-13T19:15:53.945Z",
    "resolved_at": "2026-12-16T00:53:31.453Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 9,
    "kind": "unmet-truth",
    "phase": "10",
    "file": "src/cut/mod.rs",
    "line": null,
    "description": "PRCUT-04 audit is verified only through a cfg(test) synthetic candidate; the original replay-time path alteration (a hook rewriting the temp worktree) is not reproduced and has no end-to-end CLI test, by operator direction",
    "status": "waived",
    "reason": "Operator approved for Phase 10.1 shipment. Phase 10 covers the production audit with synthetic candidate controls and ordinary CLI refusals. The original replay-time alteration remains unverified end to end.",
    "recorded_at": "2026-12-13T19:15:54.084Z",
    "resolved_at": "2026-12-16T00:54:55.570Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 10,
    "kind": "unrun-verify",
    "phase": "11",
    "file": "tests/harness/contract.rs",
    "line": null,
    "description": "11-04 actual Husky 9.1.7 lane (WSX_PHASE11_HUSKY_DIR) not run: no authorized provisioning route; only the network-free fixture lane ran",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-12-16T19:35:01.250Z",
    "resolved_at": "2026-12-17T01:48:38.738Z",
    "milestone": "v0.1.0"
  }
]
````
