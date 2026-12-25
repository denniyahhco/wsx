# Memory Recall (MemPalace)

_Wing: wsx · Mode: augment · Transport: mcp_

Background for planning, distilled from palace drawers. Verify each against the source before relying on it.

## Prior decisions
- An unsupported Git runs only `git --version`, exits 6 with `git_too_old` and changes nothing; the result is cached per helper. Phase 13 owns the runtime and capability diagnoses. — 10.1-LEARNINGS.md, drawer_wsx_decisions_b7de1f1e0aec5b1f8e373bd6
- Doctor must use the same runtime policy as the refusal, not a second global 2.54 cutoff; keep all existing doctor checks and a healthy control. — 10.1-04-PLAN.md, drawer_wsx_planning_931e809323bd5ec4612f9c9d
- A cut record is stale when `refs/heads/NAME` does not exist; `wsx cut` deletes stale same-name or nested records just before publishing. — 09-13-PLAN.md, drawer_wsx_planning_af73a4f29ea3ecab5c859468
- Repo-model refs are read through `git for-each-ref`, never by name. — kg fact, valid_from 2026-11-17
- The guard reads ranges and trees through the git binary so grafts and shallow history match git. — kg fact 06 D-06, valid_from 2026-11-19
- Every git child is killed after 10 s and fails with GitTimedOut. — kg fact D-39, valid_from 2026-11-18. Relevant to a landed check over many worktrees.

## Patterns
- `Git::classify_workspace_keys` already reads and classifies config without a lock; the hook records can follow it. — 12-04-PLAN.md, drawer_wsx_planning_3f1009394f5ac09e3986ecd2
- A new command needs a `COMMANDS` row, schema file, `SCHEMA_PINS` entry and IF-02 no-agent-files runs; the last was missed at first in 11-01. — 11-01-SUMMARY.md, drawer_wsx_milestones_7a44723c0f3039efab730ad3
- Version refusals are pinned by a fake Git that logs every invocation, with a vendor suffix. — 11-01-PLAN.md, drawer_wsx_planning_358d5b4269aeeeee605f016d

## Surprises / gotchas
- Test with the caller's Git environment set: with `GIT_INDEX_FILE` set, init reported success on a wrong index. — 12-LEARNINGS.md, drawer_wsx_milestones_8cf7b6b32e74118064f7103f
- The pinned image and the host both run a recent Git, so 2.53 and 2.54 are covered by fixtures only, not real binaries. — 04-10-PLAN.md, drawer_wsx_planning_e2296db95d32e00e679608b5
