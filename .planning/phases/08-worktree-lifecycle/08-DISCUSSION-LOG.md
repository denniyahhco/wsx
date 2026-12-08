# Phase 8: Worktree lifecycle - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-08
**Phase:** 08-worktree-lifecycle
**Mode:** --auto (recommended option taken for every question; no owner answers)
**Areas discussed:** Record format, new's sync/personal-path/re-run behaviour, land origin proof, rm landed check and fetch, command contract

---

[auto] Selected all gray areas: Record format, wsx new behaviour, update/land, wsx rm, command contract.
[auto] Todos: 2 matched by keyword (0.9, 0.6); not folded — judged out of scope despite the >=0.4 auto rule.

## Record format
| Option | Selected |
|---|---|
| `refs/wsx/new/<branch>` → fork commit, reflog | ✓ |
| One ref holding a blob listing branches | |
| Branch config keys (`branch.<b>.wsxOrigin`) | |

## WTREE-02 personal-path check
| Option | Selected |
|---|---|
| Declared `only` paths only (built-ins don't count) | ✓ (flagged for plan review) |
| Any resolved personal path incl. `.wsx.conf` (literal) | |

## Sync failure inside new
| Option | Selected |
|---|---|
| Refusal or fetch failure reported, new continues | ✓ |
| Only refusals continue; fetch failure stops | |

## land origin proof
| Option | Selected |
|---|---|
| Ancestry only, as WTREE-06 states | ✓ |
| Also require a refs/wsx/new record | |

## rm: unrecorded branch / fetch
| Option | Selected |
|---|---|
| Refuse unrecorded (--force overrides); no fetch, hint to sync | ✓ |
| Fetch integration first like sync | |

## Owner-scoped (not discussed): #42, #43, #44 in scope per owner decision 2026-12-08.

## Claude's Discretion
Merge messages, model-first read order, shell_word for printed commands, harness record expectation.

## Deferred Ideas
cut records (phase 9), GUARD-04, #47.
