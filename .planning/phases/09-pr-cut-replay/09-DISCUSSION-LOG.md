# Phase 9: PR cut replay - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-10
**Phase:** 09-pr-cut-replay
**Areas discussed:** none in depth; the owner delegated all of them ("you decide")

---

## Todos

| Option | Description | Selected |
|--------|-------------|----------|
| Neither | Both keyword-only matches go to Deferred | |
| Dependabot re-check | Fold into phase 9 | |
| Re-verify phases 1-3 | Fold into phase 9 | |

**User's choice:** "verify if we really need to do either of these and if not discard"
**Notes:** Both were verified as still needed: main has no dependabot.yml yet, and the milestone
audit is still ahead. Both were kept pending, not folded and not discarded.

## Gray area selection

| Option | Description | Selected |
|--------|-------------|----------|
| Cut record layout | refs/wsx/ names and format (one-way) | |
| Command shape | source, --scope matching, existing target before PRCUT-08 | |
| Awkward commits | empty picks, personal-only, signing failure, merge edges | |
| Fetch, failure, cleanup | fetch failure, #47, temp worktree, prune, concurrency | |

**User's choice:** "you decide"
**Notes:** Claude decided all four areas (CONTEXT.md D-01..D-23). D-01 is one-way and is flagged
for owner confirmation at plan review.

## Claude's Discretion

D-01..D-23 (all areas).

## Deferred Ideas

PRCUT-04/05/08/09 (phase 10); GUARD-04.
