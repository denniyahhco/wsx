# Memory Recall (MemPalace)

_Wing: wsx · Mode: augment · Transport: mcp_

The palace is supplementary here (augment). Its copy of `09-CONTEXT.md` predates the owner's
confirmation of D-01 and the amendments D-24 to D-31; the file on disk governs.

## Prior decisions
- Sync kept oracle parity while also writing `refs/wsx/synced/<branch>` by making the record a Rust-side-only ref expectation (`Case::rust_refs`, `with_rust_refs`, `Tip::SameAs`). The cut record (D-23) follows the same route. — drawer_wsx_planning_f5a5a104d5e4cefe3af0a2d3 (07-01-PLAN.md, filed 2026-11-24)
- Phase 8 left `wsx cut`'s records (source tip, PR branch, replay mapping, WTREE-05's cut half) and #47 (cut exit 128) to phase 9. — drawer_wsx_decisions_aab39334aeea97c37c462d24 (08 context)
- A missing `<base-remote>/<integration>` ref is exit 4 naming the fetch; no base remote is exit 4 naming `wsx.baseRemote`. — drawer_wsx_milestones_fbd7b66d951794004f030b9a

- Git-layer reads (merge_base, ahead_behind, range_walk, tree_diff) take `git::ObjectId`, never revspec strings (Phase 03.1 D-01). — kg fact, valid_from 2026-11-03
- Remotes are `wsx.baseRemote` and `wsx.pushRemote`, default origin when unset; the integration chain uses base-remote tracking refs only and never guesses main (Phase 4 D-02, D-05, D-06, D-08, D-09). — kg facts, valid_from 2026-11-01

## Patterns
- Wave 0 of a phase adds the comparator expectations the scenarios need before any scenario is enabled, each with a negative-control test (07-01). — drawer_wsx_planning_f5a5a104d5e4cefe3af0a2d3
- A `Class::Regression` case with `OracleSide::Recorded` must expect a refusal and carry both controls; `registry::rust_sides_not_enabled` lists the Rust sides still disabled. — drawer_wsx_planning_456a6ed8e53a54dd08584722
- Landed detection classifies merges fail-safe: a merge of any other branch absorbs nothing (08-09). — drawer_wsx_planning_4fa1cb8777ca27bdb0bd00d9

## Surprises / gotchas
- The harness observer runs before the adapter and reads every blob of the workspace tip's tree, so a case that needs a missing or unusual object had to be a direct `#[test]` instead of `run_case` (06-04). Relevant to the blob-pointing cut record ref. — drawer_wsx_planning_ce03d1ab7481a251b2947ff3 (filed 2026-11-20)
