# Phase 6: Pre-push guard - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-11-19
**Phase:** 06-pre-push-guard
**Areas discussed:** Hook entry point, Refusals before model, Grafts and shallow, Range edge cases (all delegated)

---

## Area selection

| Option | Description | Selected |
|--------|-------------|----------|
| Hook entry point | Command shape, COMMANDS/IF-01 membership | |
| Refusals before model | Discover-time env refusals: block or exit 0 | |
| Grafts and shallow | Read through git, or refuse such repos | |
| Range edge cases | Deletes, tags, exemption match, missing base ref | |

**User's choice:** "you decide" (free text) — all areas decided by Claude, see CONTEXT.md D-01..D-13.

## Todos

| Option | Description | Selected |
|--------|-------------|----------|
| Exit 128 under IF-01 | Replace oracle-observed exit 128 | |
| Shell-quote ForeignOwner | Quote path in fix command | |
| None | Leave all pending | |

**User's choice:** "you decide" — none folded (reasons in CONTEXT.md deferred section).

## Claude's Discretion

All of D-01..D-13. Main alternatives rejected: a hook-only internal command outside IF-01 (D-01);
exit 0 on discover refusals (D-04, a fail-open path); refusing shallow/grafted repos (D-06, reading
through git makes it unnecessary); falling back to an old-value-only range when the base ref is
missing (D-11).

## Owner decisions after impact review (2026-11-19)

**Discover refusals (D-04)**

| Option | Description | Selected |
|--------|-------------|----------|
| Refuse everywhere | Every push blocked machine-wide while the variable is set | |
| Exit 0 | Silent fail-open in configured repos | |
| Read wsx.sourceBranch via git first | Refuse only when configured, else exit 0 | ✓ |

**Missing base ref (D-11)**

| Option | Description | Selected |
|--------|-------------|----------|
| Refuse with fetch fix | Rare friction, clear fix | ✓ |
| Fall back to whole history | Can falsely refuse clean branches, slow | |

**User's choice:** "recommended options".

## Deferred Ideas

None.
