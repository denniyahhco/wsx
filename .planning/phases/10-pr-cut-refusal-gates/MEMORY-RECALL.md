# Memory Recall (MemPalace)

_Wing: wsx · Mode: augment · Transport: mcp_

## Prior decisions
- Phase 10 D-01..D-10 as first filed (pre-amendment); D-09/D-10 are now superseded by D-11..D-18 in 10-CONTEXT.md — drawers `drawer_wsx_decisions_18255bff…`, `…45a91198…` (filed 2026-12-13)
- KG facts (valid_from 2026-12-13): recorded re-cut replaces with no backup and `--force` keeps a timestamped `refs/wsx/backup` ref; left-out commit is accounted for only when proven present in the fetched base; "cut runs wsx check verdict first, pre-fetch" — this last fact is superseded by D-11..D-13 (manifest `shared` gates)

## Patterns
- Replay children silence `prepare-commit-msg`, `post-commit`, `post-checkout`, `post-index-change` with both `core.hooksPath=/dev/null` and `hook.<event>.enabled=false`; the fetch, history reads and both ref transactions stay unsilenced so `reference-transaction` hooks still see the publish — `09-11-PLAN.md` (drawer `drawer_wsx_planning_d577dd00…`)
- Landed checks judge content against the local integration ref, then squash patch-id, then per-commit patch-ids (plumbing only, no fetch) — `08-09-SUMMARY.md`

## Surprises / gotchas
- A user's `reference-transaction` hook inside the temp worktree can rewrite the temp HEAD; the PRCUT-04 audit must read git's `base..tip`, not wsx's pick list (10-RESEARCH.md, this phase)
- `target/nextest/default/junit.xml` is overwritten by every run, so RED evidence must be saved to its own file under `target/gsd/` — `04-13-PLAN.md`
