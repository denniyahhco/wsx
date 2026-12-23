---
phase: 12-workspace-initialization
verified: 2026-12-23T18:12:04Z
verified_head: e1eeeae9df43652e3744a4cff5610bb57bde4de7
status: gaps_found
score: 177/186 must-haves verified
covered_files:
  - .planning/phases/12-workspace-initialization/12-01-PLAN.md
  - .planning/phases/12-workspace-initialization/12-01-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-02-PLAN.md
  - .planning/phases/12-workspace-initialization/12-02-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-03-PLAN.md
  - .planning/phases/12-workspace-initialization/12-03-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-04-PLAN.md
  - .planning/phases/12-workspace-initialization/12-04-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-05-PLAN.md
  - .planning/phases/12-workspace-initialization/12-05-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-06-PLAN.md
  - .planning/phases/12-workspace-initialization/12-06-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-07-PLAN.md
  - .planning/phases/12-workspace-initialization/12-07-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-08-PLAN.md
  - .planning/phases/12-workspace-initialization/12-08-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-09-PLAN.md
  - .planning/phases/12-workspace-initialization/12-09-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-10-PLAN.md
  - .planning/phases/12-workspace-initialization/12-10-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-11-PLAN.md
  - .planning/phases/12-workspace-initialization/12-11-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-12-PLAN.md
  - .planning/phases/12-workspace-initialization/12-12-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-13-PLAN.md
  - .planning/phases/12-workspace-initialization/12-13-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-14-PLAN.md
  - .planning/phases/12-workspace-initialization/12-14-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-15-PLAN.md
  - .planning/phases/12-workspace-initialization/12-15-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-16-PLAN.md
  - .planning/phases/12-workspace-initialization/12-16-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-17-PLAN.md
  - .planning/phases/12-workspace-initialization/12-17-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-18-PLAN.md
  - .planning/phases/12-workspace-initialization/12-18-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-19-PLAN.md
  - .planning/phases/12-workspace-initialization/12-19-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-20-PLAN.md
  - .planning/phases/12-workspace-initialization/12-20-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-21-PLAN.md
  - .planning/phases/12-workspace-initialization/12-21-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-22-PLAN.md
  - .planning/phases/12-workspace-initialization/12-22-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-23-PLAN.md
  - .planning/phases/12-workspace-initialization/12-23-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-CONTEXT.md
  - .planning/phases/12-workspace-initialization/12-INIT04-EVIDENCE.md
  - .planning/phases/12-workspace-initialization/12-REVIEW-DISPOSITION.md
  - .planning/phases/12-workspace-initialization/12-REVIEW.md
  - .planning/phases/12-workspace-initialization/12-UAT.md
  - .planning/quick-batches/261222-pfr/EVIDENCE.md
  - .planning/quick/261221-g11-fix-wr-17-114-wr-18-and-in-23-per-d-36-d/261221-g11-PLAN.md
  - .planning/quick/261221-g11-fix-wr-17-114-wr-18-and-in-23-per-d-36-d/261221-g11-SUMMARY.md
  - .planning/quick/261221-ic8-fix-116-wr-19-set-head-remote-quoting-in/261221-ic8-PLAN.md
  - .planning/quick/261221-ic8-fix-116-wr-19-set-head-remote-quoting-in/261221-ic8-SUMMARY.md
  - README.md
  - docs/exit-codes.md
  - docs/init.md
  - docs/json/README.md
  - docs/json/init.v1.schema.json
  - docs/legacy-wsx.md
  - scripts/workspace/init-evidence.sh
  - src/check/mod.rs
  - src/check/report.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/mod.rs
  - src/cut/report.rs
  - src/exit.rs
  - src/git/commit.rs
  - src/git/config.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/quote.rs
  - src/git/reads.rs
  - src/git/refs.rs
  - src/git/spawn.rs
  - src/git/temp_worktree.rs
  - src/git/testing.rs
  - src/git/transaction.rs
  - src/git/trees.rs
  - src/git/worktrees.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/presets.rs
  - src/init/propose.rs
  - src/init/report.rs
  - src/main.rs
  - src/model/mod.rs
  - src/sync/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/fixture.rs
  - tests/harness/init.rs
  - tests/harness/init_flows.rs
  - tests/harness/init_scenarios.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/if02_scan.rs
covered_digest: "v4:sha256:495728a21a311fa9c2b64f87293074137ccdb3691bbbbfbd440489e61bcaa6ac"
behavior_unverified: 0
overrides_applied: 2
overrides:
  - must_have: "Two applies racing on one repository end with at most one manifest commit that init accepts and at most one key write: the loser refuses through revalidation, the ref transaction's old value, git's own HEAD update check, or D-26 verification, and on the holder path a loser caught after its commit leaves that commit on the branch as D-28 accepts (D-12, D-26, D-28; INIT-03 concurrency)."
    reason: "Operator accepted the sampled two-process race evidence, and that the temporary-worktree loser can exit 6 without unsafe writes instead of refusing (R-1, tracked in #117). Acceptance of sampled evidence, not proof of every interleaving."
    accepted_by: "operator (Dennis Kim), recorded in 12-UAT.md items 3 and 10"
    accepted_at: "2026-12-22T20:47:30Z"
  - must_have: "Any interleaving of a branch switch and another writer's commit inside the holder window ends in a refusal with no wsx key written; which of holder_switched, workspace_moved or hook_changed_commit is reported depends on the interleaving (INIT-03 concurrency)."
    reason: "Operator accepted the sampled holder-switch evidence, including 66 in-window refusals with zero keys written, as sufficient for this backstop. Acceptance of sampled evidence, not proof of every interleaving."
    accepted_by: "operator (Dennis Kim), recorded in 12-UAT.md items 4 and 11"
    accepted_at: "2026-12-22T20:47:30Z"
decision_coverage:
  honored: 34
  total: 35
  not_honored: [D-36]
re_verification:
  previous_status: passed
  previous_score: 186/186
  gaps_closed: []
  gaps_remaining: []
  regressions: [CR-06, CR-07, CR-08]
gaps:
  - id: CR-06
    truth: "Preserve existing manifests and unrelated staged or working changes, including when apply explains how to recover from a failed commit."
    status: failed
    reason: "The rollback can stop before it establishes ownership, but its recovery advice can still tell the operator to remove the current checkout's tracked manifest."
    artifacts:
      - path: src/init/apply.rs
        issue: "The ref-change and read-failure exits leave ownership unresolved."
      - path: src/init/report.rs
        issue: "The recovery renderer treats an unresolved-ownership leftover like an init-owned file."
      - path: docs/init.md
        issue: "The commit_failed recovery row repeats unsafe cleanup advice."
    missing:
      - "Require confirmed ownership before recommending removal and give inspection guidance when ownership is unresolved."
  - id: CR-07
    truth: "A verified workspace commit survives post-commit holder settlement with an accurate applied or recovery result."
    status: failed
    reason: "An unborn holder HEAD aborts settlement before it can use the verified workspace result or report publication."
    artifacts:
      - path: src/init/apply.rs
        issue: "The fallible holder lookup precedes the workspace verdict and prevents the commit from reaching the report."
      - path: src/git/commit.rs
        issue: "The object lookup returns a Git error for an unborn HEAD."
    missing:
      - "Handle a known unborn holder as having no competing commit and keep publication evidence in a structured recovery result if settlement cannot finish."
  - id: CR-08
    truth: "Revalidate the selected workspace branch at temporary publication and preserve an independently changed ref."
    status: failed
    reason: "The transaction checks the old object and worktree occupancy but does not enforce that the locked ref is still direct."
    artifacts:
      - path: src/init/apply.rs
        issue: "Temporary publication can replace a symbolic ref installed after settings resolution."
      - path: src/git/transaction.rs
        issue: "The no-deref update operates on the named ref itself."
    missing:
      - "Require a direct workspace ref under the publication lock and refuse a symbolic ref before updating config."
---

# Phase 12 Workspace initialization verification report

**Phase goal** — Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`.

**Status** — `gaps_found` at `e1eeeae9df43652e3744a4cff5610bb57bde4de7`. The prior report passed 186/186 before the external-review fix round. Three current source findings block INIT-03. A fourth affects diagnostics. The nextest logs cover all 1,977 runnable tests, with 27 configured skips. The review findings come from source inspection and the current tests leave their affected cases uncovered. [Review](12-REVIEW.md) · [Disposition](12-REVIEW-DISPOSITION.md) · [Fix-round evidence](../../quick-batches/261222-pfr/EVIDENCE.md)

## Goal achievement

| ID | Observable truth | Result | Evidence |
| --- | --- | --- | --- |
| SC1 | Without a manifest, init previews by default and `--dry-run` lists every difference, the manifest proposal and the resolved Git settings. | VERIFIED | CLI dispatch reaches the read-only model and tree-difference path. `init::preview_lists_every_difference` and `init::preview_writes_nothing` pass. |
| SC2 | Paths can be classified through flags, edited proposals or presets. Init round-trips the proposal, omits `shared` and refuses unresolved or invalid declarations before any write. | VERIFIED | The proposal reuses the manifest parser and feeds the same check model as `wsx check`. `init::edited_manifest_round_trips_to_ready` and `init::apply_refuses_what_the_preview_does_not_accept` pass. |
| SC3 | Explicit apply revalidates inputs, commits the manifest, sets the four Git keys and preserves existing manifests and unrelated changes. Reruns avoid a duplicate commit. | FAILED | Ordinary apply, preservation and retry examples passed. CR-06 fails safe recovery guidance, CR-07 fails post-commit settlement, and CR-08 fails ref revalidation at publication. |
| SC4 | Recorded gsd-core and gsd-pi previews leave no changes. Disposable repositories verify `wsx check` and refused personal and allowed clean pushes. | VERIFIED | All six recorded before/after snapshot pairs compare equal. `init_flows::fork_layout_end_to_end`, `init_flows::single_remote_end_to_end` and `init_flows::apply_commit_is_signed` pass. The real-repository captures predate the fix round. [Recorded previews](12-INIT04-EVIDENCE.md) |

### Failed plan truths

IDs refer to the order of entries in the respective `must_haves.truths` arrays. The findings overlap SC3, which counts once.

| Truth | Result | Finding |
| --- | --- | --- |
| 12-10.1 | FAILED | CR-06. The refusal guidance promises recovery that preserves existing work. The documented `commit_failed` guidance and rendered `commit_failed` and `holder_switched` advice can recommend removing a manifest before establishing who owns it. Automatic rollback leaves the file in place on these branches. |
| 12-20.3 and 12-21.4 | FAILED | CR-07. The successful workspace commit should settle as `applied` and reach key publication after a holder branch switch with no competing holder commit. A holder on an unborn branch yields a Git failure before the verified commit is reported. |
| 12-20.4, 12-20.5 and 12-20.6 | FAILED | CR-07. The same fallible holder lookup precedes the contractual `workspace_moved`, `holder_switched` and `hook_changed_commit` outcomes when the holder is off the workspace branch and its HEAD is unborn. |
| 12-06.5 and 12-08.1 | FAILED | CR-08. Temporary publication is conditional on the revalidated workspace ref. An object ID match can survive a change in ref kind. The prepared transaction checks occupancy and old ID, then updates the named ref through `no-deref`, which can replace the alias itself. |

**Score** — 177/186, with 175 verified by evidence, two accepted through scoped overrides and nine failed. The denominator matches the previous report. It covers four roadmap criteria, 168 active phase-plan truths and 14 quick-plan truths from 261221-g11 and 261221-ic8. The eight failed plan entries above leave 160 of 168 passing, including the two operator overrides. The quick-plan truths remain verified. Nine historical plan entries were superseded: 12-05.2, 12-20.1, 12-21.1, 12-21.3, 12-21.7, 12-22.1, 12-22.4, 12-22.6 and 12-22.7.

### Requirements coverage

| Requirement | Source plans | Result | Evidence |
| --- | --- | --- | --- |
| INIT-01 | 12-01, 12-02, 12-12, 12-13, 12-23 | SATISFIED | SC1 and preview evidence. Symbolic refs present during selection still refuse. |
| INIT-02 | 12-01, 12-03, 12-05, 12-10, 12-16, 12-18 | SATISFIED | SC2 and proposal tests. The failed 12-10.1 recovery promise belongs to INIT-03. |
| INIT-03 | 12-04, 12-06 to 12-08, 12-10, 12-12 to 12-17, 12-20 to 12-23 | BLOCKED | SC3, CR-06, CR-07 and CR-08. The two accepted concurrency samples cover their original trials. |
| INIT-04 | 12-09, 12-11, 12-19 | SATISFIED | SC4, six identical snapshot pairs and the current disposable flows. |

All four requirement IDs are claimed by phase plans. The requirements register has no other ID mapped to Phase 12.

### Artifacts, key links and data flow

| Artifact | Evidence | Result |
| --- | --- | --- |
| CLI, model and preview | `src/cli/commands.rs` and `src/cli/mod.rs` supply options to `src/init/mod.rs`. `src/model/mod.rs` reads refs and config. Preview feeds real Git trees and setting records into `src/init/propose.rs` and the report. | WIRED, FLOWING |
| Holder apply and Git adapter | `src/init/apply.rs` invokes `src/git/commit.rs` for commit, index and HEAD data. `verify_commit` checks the workspace change before config publication. | WIRED, CR-06 and CR-07 behavior fails |
| Temporary apply and Git adapter | `src/init/apply.rs:933` takes the verified commit from the temporary worktree. `src/git/transaction.rs:42` emits the expected-ID update. | WIRED, CR-08 revalidation fails |
| Config and report | `src/git/config.rs` supplies live conflict records. `src/init/apply.rs:291` returns those records while leaving the preview-time key entries in place. `src/init/report.rs:475` and `:623` render those entries. | WIRED, WR-20 stale output on late refusal |
| Manifest, schema, docs and harness | The proposal round-trips through the manifest parser. The same checkout is consumed by `wsx check` and guards in the disposable flows. The init.v1 schema pin and contract tests pass. | WIRED, FLOWING. The refusal documentation has the CR-06 and CR-07 gaps. |
| Commit evidence | The init run ID comes from the OS. Commit provenance reads the commit's own message and compares the whole run line. | WIRED, FLOWING |

GSD artifact and key-link checks ran on all 23 phase plans and both quick plans.

| Scope | Artifacts | Links | Notes |
| --- | --- | --- | --- |
| 12-01, 12-03 to 12-19, 12-23 | All passed | All verified | The checks establish presence and wiring. |
| 12-02 | 3/4 | 2/2 | The literal diagnostic is constructed in `src/init/mod.rs`. The candidate-selection test passes. |
| 12-20 | 6/7 | 6/6 | The missed docs phrase predated the revised verdict wording. |
| 12-21 | 8/9 | 4/5 | The missed checks refer to the historical HEAD reflog helper. D-34 uses commit-message evidence. |
| 12-22 | 4/10 | 1/4 | The missed reflog checks were superseded by D-34. The external fix for #120 changed holder precedence and its documentation, replacing the earlier moved-shape phrasing. CR-07 covers the remaining settlement defect. |
| 261221-g11 | 4/4 | 0/3 | The links have no declared patterns. Source inspection found the live random run ID, remote-default check and protected-branch advice. |
| 261221-ic8 | 2/3 | 3/3 | The missed ledger pattern is the historical `open: 35` snapshot. Four fresh findings bring the count to 39. WR-19, IN-32 and IN-33 still show as fixed. |

### Behavioral evidence

| Check | Result |
| --- | --- |
| Current host `scripts/check.sh all` | Formatting and Clippy passed. Run `f05ff78b-d73c-4ef3-a0e5-0d0c4354051f` recorded 622 named nextest passes before the 900-second wall limit. |
| Current host `scripts/check.sh test -E` | Run `bf123386-bfb9-4778-aee7-34057471d54b` completed the remaining 1,355 nextest cases and exited 0. |
| Independent nextest inventory comparison | The union of named `(binary id, test name)` PASS entries in `/tmp/wsx-phase12-regression.kC81Yy` and `/tmp/wsx-phase12-inventory.bPfwzE/remaining.log` equals all 1,977 runnable entries in the pinned nextest inventory. The comparison returned `1977 passed, 0 remaining`. Nextest config skips 27 entries. |
| Dependency, unused dependency and TDD gates | `scripts/check.sh deps` and `cargo machete` passed. The TDD evidence gate passed 1/1. |
| Recorded pinned-container and host gates | The fix-round evidence records 1,977 passing and 27 skipped on both at `8d375fc`. Everything outside `.planning/` is byte-identical at the verified head. The pinned container's workflow completed with Docker exit 0 and `check.sh: all OK`. Its outer wrapper timed out after the gate completed. [Fix-round evidence](../../quick-batches/261222-pfr/EVIDENCE.md) |
| Historical real-repository snapshots | The before and after files compare byte for byte in the three original and three gap-closure evidence directories. Recorded exits are gsd-core 1, gsd-pi undeclared 1 and gsd-pi declared 0. [Captured evidence](12-INIT04-EVIDENCE.md) |

The existing rollback test checks a tracked manifest with a stable workspace ref. The existing post-commit switch test uses a destination with a commit. The symbolic-ref test begins with the alias already in place. The late-config test checks the refusal records and the value on disk, leaving report consistency unasserted. Those passed cases do not exercise the cases identified in this review. The init and contract suites contain active assertions over refs, config, index and file bytes, and no disabled Phase 12 test was found. The full test suite remains green within its measured coverage. The four findings are static.

### Operator decisions and prohibition checks

The 2026-12-22 sign-offs are recorded in [12-UAT.md](12-UAT.md), which records 11 passes. The prior two overrides retain the limits of that decision.

- UAT 3 and 10 accept the 12-08 race sample. All 320 counted trials had one manifest commit and one key set. The temporary-worktree loser can exit 6 without unsafe writes. R-1 remains tracked in #117.
- UAT 4 and 11 accept the 12-15 holder-window sample. All 66 measured in-window refusals wrote zero keys. These trials preceded the fix round, and their coverage is sampled.
- UAT 5 and 9 confirm the prior judgment-tier verdicts, including the D-36 caveat that an explicit `wsx.protectedBranches` list can omit the remote default. The earlier verdicts carry only within their original scope. The three new blockers are outside that sign-off.
- UAT 6 accepts the pre-release in-place init.v1 edits. The fix round leaves the schema and exit classes unchanged. The documented immutability boundary is first release.

The current D-34 holder naming path still requires this run's exact commit-message line for any commit it attributes to itself, and the linked copy controls pass. CR-07 is a loss of structured settlement before that naming logic can complete. D-36's cached remote-default refusal and explicit protected-list caveat are verified in the model and harness. No plan declares a test-tier prohibition.

### Decision coverage

The GSD decision-coverage check found 34 of 35 decisions. Its known soft miss is D-36, which quick 261221-g11 implements outside the phase-plan lookup. The verification traced that decision to the remote-default refusal, protected-list guidance and per-run random line. D-12, D-26 and D-28 still govern the apply gaps above.

### Anti-patterns and review findings

| ID | Severity | Evidence |
| --- | --- | --- |
| CR-06 | BLOCKER | [Rollback ownership](../../../src/init/apply.rs#L818) can remain unknown, while [refusal advice](../../../src/init/report.rs#L347) can direct removal of the current checkout's tracked manifest. |
| CR-07 | BLOCKER | [Holder settlement](../../../src/init/apply.rs#L677) can return a generic Git failure after the verified workspace commit exists. The holder object read precedes both the workspace verdict and attribution to the report. |
| CR-08 | BLOCKER | [Temporary publication](../../../src/init/apply.rs#L941) uses an expected object ID and checks worktree occupancy after locking. [Ref type is checked earlier](../../../src/model/mod.rs#L1166) and is absent from the publication check. The alias target is preserved by the no-deref update. |
| WR-20 | WARNING | [Late config refusal](../../../src/init/apply.rs#L288) still uses correct conflict records and leaves config untouched. The per-key projection reuses the earlier state and value. The planned pre-commit and preview conflict guarantees still hold. |
| R-1 / #117 | WARNING | The accepted temporary-path race can yield exit 6. The earlier concurrency trials and decision remain recorded. |
| Schema wording | WARNING | The older schema pin comments still describe immutability at pin time. The published docs and UAT place it at first release. The schema pin contract remains green. |

No unresolved debt marker or stub was found in the changed implementation. The three blockers are on changed code paths and trace to current must-haves. Phases 13–15 cover status and doctor, the release gate, and repository cutover. They do not schedule these init corrections.

### Probe execution

No phase-declared probe or conventional `scripts/*/tests/probe-*.sh` was found. The operator workspaces were checked using the captured evidence files.

### Human verification required

The prior UAT decisions stand as recorded. No additional operator decision is needed to classify the current implementation gaps.

### Gaps summary

INIT-03 requires safe ref publication, preservation of existing work through recovery, and a result that accounts for a committed manifest. CR-06, CR-07 and CR-08 prevent verification of those guarantees. WR-20 remains open in the review ledger. The report records all three blockers in its frontmatter for gap planning.

---

_Verified 2026-12-23T18:12:04Z by Codex._
