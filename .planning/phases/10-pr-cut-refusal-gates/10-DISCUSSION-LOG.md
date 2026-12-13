# Phase 10: PR cut refusal gates - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-13
**Phase:** 10-pr-cut-refusal-gates
**Areas discussed:** Re-cut and --force, Fidelity and --allow-incomplete, Personal-path audit, Divergence check first

Questions were asked through DevFlow's `devflow_ask`. "Owner" is the operator's answer; "Jev"
is DevFlow's auto-answer model answering in the operator's place.

---

## Todo folding

| Option | Selected |
|--------|----------|
| Fold neither | ✓ (Jev) |
| Fold the Dependabot re-check | |
| Fold the Phases 1-3 re-verify | |
| Fold both | |

## Area selection

| Option | Selected |
|--------|----------|
| All four areas | ✓ (Jev) |
| Re-cut and --force / Fidelity / Audit / Divergence (single) | |

## Re-cut and --force

| Question | Options | Answer |
|----------|---------|--------|
| Permitted re-cut: what happens to the old PR tip? | Replace, no backup; Replace and back up; You decide | Replace, no backup (Owner) |
| How strict is "recorded result, no commits added since"? | Exact match only; Exact + --force overrides unknown version; You decide | Exact match only (Jev) |
| Backup naming and retention | One timestamped ref per force, never pruned; One ref per PR branch, overwritten; You decide | One timestamped ref per force (Jev) |
| PR branch checked out in a worktree | Refuse even with --force; Refuse unless --force; You decide | Refuse even with --force (Jev) |
| More or next? | Next area; More questions | Next area (Owner) |

## Fidelity and --allow-incomplete

| Question | Options | Answer |
|----------|---------|--------|
| Left-out commit whose change is already on the base | Not a gap; A gap; You decide | Free text (Owner): "Choose accounted. Report each omitted commit whose entire non-personal change is proven present in the current fetched base. Treat partial, reverted, or uncertain changes as gaps requiring --allow-incomplete with a reason. Favor a trial replay against the fetched base over relying solely on historical patch IDs, and have research validate the proof method, including a reverted-change control." |
| Where the --allow-incomplete reason is kept | Report, JSON and record; Report and JSON only; You decide | Report, JSON and record (Jev) |
| Is check 2 overridable? | Never; --allow-incomplete overrides; You decide | Never (Owner) |
| More or next? | Next area; More questions | Next area (Owner) |

## Personal-path audit

| Question | Options | Answer |
|----------|---------|--------|
| How does a cut with an audit hit end? | Refusal, exit 1, no override; Internal error class; You decide | Refusal, no override (Jev) |
| More or next? | Next area; More questions | Next area (Jev) |

## Divergence check first

| Question | Options | Answer |
|----------|---------|--------|
| Which base does the check compare against? | Before the fetch, same as wsx check; After the fetch; You decide | Before the fetch (Jev) |
| Which problems refuse, and an override? | Any check failure, no override; Only undeclared paths; You decide | Any check failure, no override (Jev) |

## Wrap-up

| Question | Options | Answer |
|----------|---------|--------|
| Explore more or write context? | I'm ready for context; Explore more gray areas | Ready for context (Owner) |

## Claude's Discretion

Audit read options, gate order within the requirements, refusal kind and JSON field names, the
fidelity check on unscoped cuts, and where the `--force` discard list is printed.

## Deferred Ideas

GUARD-04 (own phase). Both matched todos stay pending.

## Plan-phase decisions after research (2026-12-13)

| Question | Answer |
|----------|--------|
| Research first? | Research first (Jev) |
| Challenge 1: divergence gate breaks land/scoped-on-workspace flows (A literal / B explained / C fork point) | Owner: investigate explicit trusted classification of new shared paths first, then decide |
| Challenge 2: check 2 vs upstream rename (A refuse / B rename-explained) | B (Jev), later confirmed by the owner with "verified upstream rename provenance" |
| Contract for new shared paths (manifest `shared` / local config / recorded approval / literal) | Manifest `shared` (Jev); owner approved versioned declarations, no init/migrate seeding |
| `wsx check` accepts `shared` additions? | Yes (Jev) |
| Pre-declare / self-authorization | Owner: no-predeclare-strict; exclude declarations introduced anywhere in the cut range |
| Late declaration and landed declarations (V1/V2 × keep/direct-only) | V1 + direct-only (Owner) |

## Execution approvals (2026-12-13)

- The operator approved the recorded manifest contract (manifest-shared), including standing shared declarations, the shared and modified overlap rule, direct workspace authorization and no automatic seeding.
- The operator approved the recorded UTC backup ref format (iso-basic-at), collision suffixes, atomic publication and deliberate deletion by the user.
- The operator approved defensive fixture substitution for plans 10-03 and 10-11, with synthetic inputs at the actual validation boundaries, failing and passing controls, normal CLI refusal checks and explicit coverage limits. Relay the confirmed contract and backup selections to the corresponding execution checkpoints.
