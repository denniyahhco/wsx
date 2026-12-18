# Phase 12: Workspace initialization - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-18
**Phase:** 12-workspace-initialization
**Mode:** --auto (recommended option selected for every question; no questions asked)
**Areas discussed:** Command surface: preview and apply, Branch and remote selection, Classification and presets, Edited proposal, Apply mechanics, Idempotence, Output contract, INIT-04 verification

---

## Command surface: preview and apply

| Option | Selected |
|--------|----------|
| Preview by default, `--apply` to write, `--dry-run` explicit alias | ✓ |
| Separate `wsx init preview` / `wsx init apply` subcommands |  |
| Write by default with `--dry-run` opt-out |  |

**User's choice:** [auto] Preview by default, `--apply` to write, `--dry-run` explicit alias (recommended default)
**Notes:** Requirement says default is read-only preview; a flag keeps one command and one schema.

---

## Branch and remote selection

| Option | Selected |
|--------|----------|
| Flags, else existing config/inference/defaults, each shown with its source | ✓ |
| Require all four flags always |  |
| Infer only, no flags |  |

**User's choice:** [auto] Flags, else existing config/inference/defaults, each shown with its source (recommended default)
**Notes:** Reuses CONF-03..05 so init and later commands agree.

---

## Classification and presets

| Option | Selected |
|--------|----------|
| `only` for additions, `modified` for shared changes; presets propose `only` only where absent on integration; check-equivalent stale/redundant rules | ✓ |
| Presets declare their directories unconditionally |  |
| Auto-classify everything as `only` |  |

**User's choice:** [auto] `only` for additions, `modified` for shared changes; presets propose `only` only where absent on integration; check-equivalent stale/redundant rules (recommended default)
**Notes:** An `only` covering a shared path would silently drop it from PRs (Core Value).

---

## Edited proposal

| Option | Selected |
|--------|----------|
| `--manifest <file>` exclusive with flags and presets | ✓ |
| Merge file with flags |  |
| Open $EDITOR |  |

**User's choice:** [auto] `--manifest <file>` exclusive with flags and presets (recommended default)
**Notes:** No merge rules; never interactive.

---

## Apply mechanics

| Option | Selected |
|--------|----------|
| Recompute under expected-old tip; manifest commit first, then locked config write; commit via git in the checked-out worktree or a temp worktree | ✓ |
| Config first, then commit |  |
| Plumbing commit-tree without hooks |  |

**User's choice:** [auto] Recompute under expected-old tip; manifest commit first, then locked config write; commit via git in the checked-out worktree or a temp worktree (recommended default)
**Notes:** Config first would leave a configured repo without a manifest (fails closed); git binary keeps hooks and signing.

---

## Idempotence

| Option | Selected |
|--------|----------|
| Never rewrite an existing manifest; exit 0 when fully initialized; complete missing keys only | ✓ |
| Refuse any rerun |  |
| Overwrite when different |  |

**User's choice:** [auto] Never rewrite an existing manifest; exit 0 when fully initialized; complete missing keys only (recommended default)
**Notes:** Recovers an interrupted apply without a duplicate commit.

---

## Output contract

| Option | Selected |
|--------|----------|
| init.v1 schema; preview exit 1 when unclassified, 0 when ready | ✓ |
| Preview always exits 0 |  |

**User's choice:** [auto] init.v1 schema; preview exit 1 when unclassified, 0 when ready (recommended default)
**Notes:** Lets devflow tell ready from not-ready by exit code.

---

## INIT-04 verification

| Option | Selected |
|--------|----------|
| Real-repo previews as phase evidence with before/after snapshots; disposable checks as named Rust tests | ✓ |
| Commit real-repo previews as test fixtures |  |

**User's choice:** [auto] Real-repo previews as phase evidence with before/after snapshots; disposable checks as named Rust tests (recommended default)
**Notes:** Keeps personal repo listings out of PRs; tests stay hermetic.

---

## Claude's Discretion

Agents preset list within D-09, commit message text, report layout, schema field names, temp worktree naming, module split.

## Todos

[auto] "Re-verify Phases 1-3 and 03.1 before milestone audit" (score 0.9) reviewed, not folded: milestone-audit scope, owner-deferred. Deviation from the auto rule of folding every todo scoring 0.4 or more; folding it would expand Phase 12's scope.

## Deferred Ideas

Fetch before preview; running install-hooks from init; shared entries; Python manifest conversion.
