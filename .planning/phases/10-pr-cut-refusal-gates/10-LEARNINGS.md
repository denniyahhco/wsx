---
phase: 10
phase_name: "PR cut refusal gates"
project: "wsx"
generated: "2026-12-14"
counts:
  decisions: 3
  lessons: 3
  patterns: 2
  surprises: 2
missing_artifacts: []
---

# Phase 10 Learnings

## Decisions

### Authorize new shared paths from workspace history

The operator chose explicit `shared <path>` declarations. The early gate checks the workspace tip against local integration. The later gate requires a declaration introduced directly on the workspace first-parent line, outside the cut range, for a path new on the replayed tip. Personal paths stay personal, and init and migrate leave declarations to the user.

**Rationale:** Authorization lives in versioned workspace history and cannot be supplied by the feature being cut.
**Source:** [10-CONTEXT.md](10-CONTEXT.md), [10-01-SUMMARY.md](10-01-SUMMARY.md), [10-05-SUMMARY.md](10-05-SUMMARY.md)

### Keep a forced cut's backup in the publication transaction

A normal re-cut requires an exact match to the recorded source and PR tip. A forced replacement keeps the old tip under the operator-approved UTC-stamped backup ref. The PR ref, its record, and the backup update together.

**Rationale:** The backup must exist whenever a forced replacement succeeds. A refused or aborted transaction leaves the old PR tip in place.
**Source:** [10-CONTEXT.md](10-CONTEXT.md), [10-06-SUMMARY.md](10-06-SUMMARY.md), [10-07-SUMMARY.md](10-07-SUMMARY.md)

### Keep the fidelity exception specific

A scoped omission is accounted for only when a trial against the fetched base proves the complete non-personal change is already present. An incomplete cut requires a reason. The separate path-fidelity gate allows only verified upstream rename provenance and has no flag override.

**Rationale:** A reverted or partial change can still leave a gap. Current base content and checked rename provenance supply the evidence the two gates need.
**Source:** [10-CONTEXT.md](10-CONTEXT.md), [10-09-SUMMARY.md](10-09-SUMMARY.md), [10-10-SUMMARY.md](10-10-SUMMARY.md), [10-11-SUMMARY.md](10-11-SUMMARY.md)

## Lessons

### Refresh verification when a closeout fix changes covered inputs

Operator sign-off and a passed Validate run preceded the large-discard fix. Phase 10 reopened verification on the changed inputs and matched the host and pinned-image test results to the original sign-off suite before recording a fresh GSD verdict.

**Context:** Completion metadata can outlive the exact verification evidence. Use the phase-directory `verification.status` result and the retained full-suite exit status.
**Source:** [10-VERIFICATION.md](10-VERIFICATION.md), [10-REVIEW-DISPOSITION.md](10-REVIEW-DISPOSITION.md)

### Preserve sign-off scope when closing review findings

The operator deferred stacked rebase holder handling and long backup ref components to tracked issues. UAT preserved the three deferred checks and the report preserved the agreed boundary for the defensive audit fixture.

**Context:** Keep decisions, reviewed behavior, and follow-up work visible in the disposition and UAT so a later pass can see what the sign-off covered.
**Source:** [10-UAT.md](10-UAT.md), [10-REVIEW-DISPOSITION.md](10-REVIEW-DISPOSITION.md), [10-VERIFICATION.md](10-VERIFICATION.md)

### Prove a failing control isolates the intended guard

The initial holder control attempted an operation Git itself refused while the transaction was prepared. The revised fixture established the intended holder state and checked the post-prepare guard with a control that removed the guard.

**Context:** A test that fails during fixture setup cannot establish what the production guard does.
**Source:** [10-06-SUMMARY.md](10-06-SUMMARY.md)

## Patterns

### Run admission checks before crossing the publication boundary

Check workspace additions before fetching. Check replay output before preparing the ref updates. Recheck mutable conditions such as worktree holders at the transaction boundary. Assert the target and record refs are absent or unchanged after a refusal.

**When to use:** Multi-stage Git operations that inspect history and propose ref updates.
**Source:** [10-04-SUMMARY.md](10-04-SUMMARY.md), [10-06-SUMMARY.md](10-06-SUMMARY.md), [10-VERIFICATION.md](10-VERIFICATION.md)

### Pin each version of a public output schema

Keep the committed v1 schema and pin, add the v2 schema with its own pin, and validate real command responses. Use the existing record-version contract separately for stored cut records.

**When to use:** A CLI change adds public JSON fields while old artifacts or consumers still exist.
**Source:** [10-03-SUMMARY.md](10-03-SUMMARY.md), [10-10-SUMMARY.md](10-10-SUMMARY.md)

## Surprises

### Large Git histories can exceed the process argument limit

The forced-cut report hit the argument limit when it passed each discarded commit ID on the command line. The existing history reader could feed IDs on stdin. Checking returned full IDs in order preserved the association between each commit and its subject.

**Impact:** The regression control requires stdin, and the recorded 45,000-commit case checked the report order and backup behavior.
**Source:** [10-REVIEW-DISPOSITION.md](10-REVIEW-DISPOSITION.md), [quick-task summary](../../quick/261214-hw0-stream-commit-subjects-for-forced-cuts/261214-hw0-SUMMARY.md)

### Normal Git configuration can differ between branch creation and re-cut

A normal feature push sets upstream configuration. The create-only refusal still catches a leftover configuration for a missing PR branch. An existing PR branch can keep its upstream configuration across an otherwise permitted re-cut.

**Impact:** The integration test creates the upstream configuration through the normal flow before exercising the re-cut.
**Source:** [10-CONTEXT.md](10-CONTEXT.md), [10-06-SUMMARY.md](10-06-SUMMARY.md)
