---
phase: 09
phase_name: "PR cut replay"
project: "wsx"
generated: "2026-12-12"
counts:
  decisions: 1
  lessons: 3
  patterns: 2
  surprises: 2
missing_artifacts:
  - "09-UAT.md"
---

# Phase 09 Learnings

## Decisions

### Raise the supported minimum to Git 2.56 in a separate phase

The operator approved moving the minimum to Git 2.56. The replay-hook tests have evidence on host Git 2.56.1 and pinned-image Git 2.56.0. Phase 09 retains the existing 2.54 minimum until the follow-up ships.

**Rationale:** The phase verified the hook behavior on 2.56. The minimum-version change also affects the CLI contract, contributor documentation, and fixtures.
**Source:** [09-17-SUMMARY.md](09-17-SUMMARY.md), [09-16-SUMMARY.md](09-16-SUMMARY.md)

## Lessons

### The publication verdict must survive cleanup failure and a lost acknowledgment

When the commit reply is missing, compare both exact output refs and their expected object IDs. A matching branch tip alone does not resolve the outcome. After confirmed publication, report worktree cleanup errors without changing the publication verdict.

**Context:** Passing suites preceded verification gaps in these paths. The repair exercised acknowledgment loss, cleanup failure, and a competing cut.
**Source:** [09-15-SUMMARY.md](09-15-SUMMARY.md), [09-VERIFICATION.md](09-VERIFICATION.md)

### Confine terminal escaping to the diagnostic boundary

Keep useful line structure and escape control bytes when rendering Git diagnostics for humans. Preserve the formatting of structured configuration messages.

**Context:** The full fork-layout case caught tab escaping in a configuration message after focused Git-error tests passed.
**Source:** [09-VERIFICATION.md](09-VERIFICATION.md), [repair summary](../../quick/261212-h1t-the-operator-requested-repairs-for-all-f/261212-h1t-SUMMARY.md)

### Check the environment when ownership fixtures fail

A sandbox can forbid user namespaces that the native host and pinned image support. Record the sandbox failure separately and use the native and pinned-image suite results for the repair.

**Context:** The ownership fixtures failed in the sandbox and passed in the native and pinned-image runs.
**Source:** [repair summary](../../quick/261212-h1t-the-operator-requested-repairs-for-all-f/261212-h1t-SUMMARY.md), [09-VALIDATION.md](09-VALIDATION.md)

## Patterns

### Put stale-record liveness checks inside the delete transaction

Verify the branch namespace and the expected record object in the same transaction. A before-transaction absence read cannot protect against branch creation. Include coverage for a blocking child ref when the parent name cannot itself be locked.

**When to use:** Removing a stale cut record whose associated branch is absent.
**Source:** [09-VERIFICATION.md](09-VERIFICATION.md), [repair summary](../../quick/261212-h1t-the-operator-requested-repairs-for-all-f/261212-h1t-SUMMARY.md)

### Check tracking configuration for absent as well as live branches

Check effective branch configuration before creating a ref and repeat the check after transaction preparation. Refuse an output name that would acquire an upstream from existing configuration, preserving that configuration.

**When to use:** Creating an output ref with a no-upstream guarantee.
**Source:** [09-VERIFICATION.md](09-VERIFICATION.md), [repair summary](../../quick/261212-h1t-the-operator-requested-repairs-for-all-f/261212-h1t-SUMMARY.md)

## Surprises

### Git can omit the message separator for an empty commit message

A valid file-changing commit can have an empty message. The history parser and replay command must both support it.

**Impact:** The repair has separate controls for scoped traversal and empty-message preservation during replay.
**Source:** [09-VERIFICATION.md](09-VERIFICATION.md), [repair summary](../../quick/261212-h1t-the-operator-requested-repairs-for-all-f/261212-h1t-SUMMARY.md)

### Creation fixtures need to check the entire object ID

The last digit can be zero on a real object ID. A reference-transaction fixture must distinguish the full all-zero sentinel from a nonzero object ID ending in zero.

**Impact:** A native run exposed the faulty fixture. The corrected fixture and both full suites passed on the final repair commit.
**Source:** [repair summary](../../quick/261212-h1t-the-operator-requested-repairs-for-all-f/261212-h1t-SUMMARY.md)
