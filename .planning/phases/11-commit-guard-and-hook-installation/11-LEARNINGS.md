---
phase: 11
phase_name: "Commit guard and hook installation"
project: "wsx"
generated: "2026-12-16"
counts:
  decisions: 4
  lessons: 5
  patterns: 4
  surprises: 3
missing_artifacts:
  - "11-UAT.md"
---

# Phase 11 Learnings — Commit guard and hook installation

## Decisions

### Own two exact hook subsections in common Git config

WSX registers the command and event for each hook as one four-record transaction. The installer classifies the invoking worktree's effective config by scope and origin. It treats exact install and absent uninstall as no-ops and refuses conflicting registrations. A dotted subsection such as `wsx-pre-commit.lint` belongs to a different hook.

**Rationale:** A single transaction keeps both hooks consistent across linked worktrees. Exact ownership preserves user hooks and prevents the installer from overwriting records it cannot claim.

**Source:** [11-01-SUMMARY.md](11-01-SUMMARY.md), [11-03-SUMMARY.md](11-03-SUMMARY.md), [11-05-SUMMARY.md](11-05-SUMMARY.md)

### Check protected branches before personal paths

By default, the guard protects the integration branch and the base remote's cached default. An explicit branch list replaces those defaults, and one explicitly empty assignment disables branch protection. A valueless key is invalid. With a configured source branch, the personal-path rule applies to integration, `main`, and branches with exact cut records. The protected refusal takes precedence when both rules apply.

**Rationale:** The base remote determines the shared default independently of the push remote. Checking branch protection first gives a single refusal and a way to retry the commit on a work branch.

**Source:** [11-01-PLAN.md](11-01-PLAN.md), [11-02-PLAN.md](11-02-PLAN.md), [11-02-SUMMARY.md](11-02-SUMMARY.md)

### Use exact local ref reads for guard decisions

Only an absent integration ref permits fallback to the next candidate. A broken integration ref or invalid cut record fails the guard. The cut record establishes cut identity regardless of the branch tip, and ref and object probes disable lazy fetching.

**Rationale:** Corrupt local state could otherwise change which branches are guarded. Commit-time policy can make this decision from local metadata.

**Source:** [11-02-SUMMARY.md](11-02-SUMMARY.md), [11-VERIFICATION.md](11-VERIFICATION.md)

### Keep the native lock held while editing a private candidate

The installer holds Git's common-config lock, edits a private candidate on the same filesystem, checks the open lock's identity, and atomically renames the completed candidate over the live config.

**Rationale:** Native writers and WSX must contend on one lock. A private candidate preserves that lock's inode through edits and leaves the previous config intact if an edit fails.

**Source:** [11-03-SUMMARY.md](11-03-SUMMARY.md), [11-VERIFICATION.md](11-VERIFICATION.md)

## Lessons

### Read the index Git selected for the commit

Run the staged-path read at the owning worktree root with Git's inherited `GIT_INDEX_FILE`, and inspect both sides of renames. Dropping the selected index made a path-limited commit see an unrelated personal path staged in the persistent index. Collapsing a rename to its destination let a personal source path escape classification.

**Context:** The linked-worktree selector observed a temporary `next-index-<pid>.lock`. Each mutation failed on its own staged-path assertion.

**Source:** [11-02-SUMMARY.md](11-02-SUMMARY.md)

### Test hook exits and parent Git behavior separately

Call `wsx pre-commit` directly to assert its specific invalid-config exit. Use ordinary `git commit` to check the parent process's refusal, diagnostic, HEAD and staging behavior.

**Context:** The ordinary commit returns 1 for the invalid-config refusal that WSX reports as exit 4. A refused `git commit -a` retains the worktree edit and discards Git's temporary staging. Explicit staging persists, so the user guidance directs people to `git status`.

**Source:** [11-01-PLAN.md](11-01-PLAN.md), [11-04-PLAN.md](11-04-PLAN.md)

### Cover repository-wide contracts when adding CLI commands

A passing installed-hook selector missed four IF-02 registry failures. The two new commands needed enabled no-agent-files scenarios in the harness as well as pinned JSON schemas and output checks.

**Context:** The first full gate exposed missing coverage for both `pre-commit` and `install-hooks` after the end-to-end install test had already passed.

**Source:** [11-01-SUMMARY.md](11-01-SUMMARY.md)

### Isolate mutation builds and preserve a committed baseline

Use a committed baseline and separate build output for scratch controls. If a target directory is shared, rebuild the candidate and confirm the tested revision before recording the passing result.

**Context:** One in-place revert discarded uncommitted code that was recovered from backup. A later scratch control left a stale binary in a shared Cargo target directory, producing a failure against the old selector until WSX was rebuilt.

**Source:** [11-02-SUMMARY.md](11-02-SUMMARY.md), [11-05-SUMMARY.md](11-05-SUMMARY.md)

### Record runtime provenance and the revision each run covers

The accepted compatibility evidence used a fingerprinted stock Git 2.55.0 build from a digest-identified image. The network-free dispatcher exercised relative hook paths, and a later run verified genuine Husky 9.1.7 using the checked release tarball and its unmodified initializer.

**Context:** Plan 04 left actual Husky open. The verifier recorded its closure and identified the earlier revisions covered by stock Git 2.55.0 selectors. The final remediation selectors ran on Git 2.56.x.

**Source:** [11-04-SUMMARY.md](11-04-SUMMARY.md), [11-VERIFICATION.md](11-VERIFICATION.md)

## Patterns

### Observe ordinary hooks, replay, and publication on one installation

First show both hook families running on ordinary Git operations and check the complete push operands and ref stream. Clear only the observation logs before replay, then assert zero pre-commit invocations and a committed reference transaction for the cut branch and record.

**When to use:** When testing suppression during replay while ordinary operations and publication still use their hooks. Removing replay suppression produced two observed invocations even though the cut succeeded.

**Source:** [11-04-PLAN.md](11-04-PLAN.md), [11-04-SUMMARY.md](11-04-SUMMARY.md)

### Drive lock contention in both directions with barriers

Pause one writer after it has obtained the native lock and run the other from a linked worktree. Observe complete config snapshots, the lock's identity, refusal and retry. Inject a failed second candidate edit to test rollback after an earlier edit has succeeded.

**When to use:** When a tool edits a file shared with another writer and must preserve atomic visibility and ownership on failure.

**Source:** [11-03-PLAN.md](11-03-PLAN.md), [11-03-SUMMARY.md](11-03-SUMMARY.md)

### Change only the boundary condition in a regression control

Keep the same user-hook command and event while changing its subsection from standalone to dotted. Verify fresh install, reinstall and uninstall with native hook enumeration and config identity checks. Exercise both events independently so the first failure cannot mask the second.

**When to use:** When checking whether a namespaced config query recognizes exact ownership. The rename-only control isolated the dotted-name defect from hook contents.

**Source:** [11-05-PLAN.md](11-05-PLAN.md), [11-05-SUMMARY.md](11-05-SUMMARY.md)

### Assert the side effect directly before matching diagnostics

Count fetch traffic on a promisor fixture before asserting refusal text, and remove the fetch fence as a control. Compare complete hook marker logs so a missing dispatch fails the marker assertion.

**When to use:** When a mutation can alter both side effects and diagnostics, or leave an observation log empty. The control should fail at the assertion that establishes the behavior in question.

**Source:** [11-02-SUMMARY.md](11-02-SUMMARY.md), [11-04-SUMMARY.md](11-04-SUMMARY.md)

## Surprises

### A malformed include failed before the ownership query

Git read included config during `rev-parse --git-common-dir`, so the malformed-include fixture stopped at repository discovery.

**Impact:** The fixture established end-to-end refusal. A test-only wrapper was needed to reach the ownership query's own exit-1 cases with either a diagnostic or unexpected output.

**Source:** [11-03-SUMMARY.md](11-03-SUMMARY.md)

### Git's hook PATH can shadow a fixture wrapper

Git prepended its exec path when starting hooks. That resolved the real Git before the wrapper a staged-read failure fixture expected to call.

**Impact:** The observing WSX shim explicitly applies the fixture prefix before launching the real binary, making the injected failure reach the intended Git child.

**Source:** [11-02-SUMMARY.md](11-02-SUMMARY.md)

### Tracing changed how an absent registration was classified

Ordinary Git and Trace2 output interfered with the installer's ownership lookup when no matching records existed.

**Impact:** WSX disables tracing for the lookup child while preserving Git error diagnostics. The follow-up control verified absent uninstall and fresh install with tracing enabled in the caller.

**Source:** [11-VERIFICATION.md](11-VERIFICATION.md)
