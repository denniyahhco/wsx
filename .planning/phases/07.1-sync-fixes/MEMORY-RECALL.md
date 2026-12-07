# Memory Recall (MemPalace)

_Wing: wsx · Mode: augment · Transport: mcp_

Topic hits scored 0.30–0.40 cosine distance; a nonsense-query control scored 0.82–0.85, so the hits below are real matches.

## Prior decisions
- Phase 7 D-08: every new sync refusal and conflict exits 1 and is told apart by JSON `error.kind`. Operator 2026-12-07 chose exit 5 error `checked_out_twice` for #8 (an error, like `stale_worktree`, not a refusal); plans must say why #8 is an error under D-08, not a refusal. — drawer 07-CONTEXT.md
- Phase 7 D-06: a local integration branch checked out nowhere that cannot be fast-forwarded is left alone and reported diverged; never force-moved (bears on #12, #14). — drawer 07-CONTEXT.md
- 07-04: record ref `refs/wsx/synced/<workspace branch>` written by CAS update-ref; never written for a refusal (bears on #7, #11). — drawer 07-04-PLAN.md
- 06 D-09: the pre-push guard's workspace-branch exemption matches the remote ref `refs/heads/<workspace branch>`. With workspace == integration branch, that exemption would cover pushes to the integration branch, which supports the model-wide refusal chosen for #16. — kg 2026-11-19
- 06 D-04: on a `Repo::discover` refusal the guard reads wsx.sourceBranch via git; refuses if set, exits 0 if not. A new model error for #16 must keep the guard failing closed (verify which path a model error takes). — kg 2026-11-19
- Phase 4 D-15/D-16: a workspace-branch fallback match names the branch but the repo stays not configured (guard exits 0). Decide whether the #16 check applies to an inferred (fallback) workspace branch or only a configured one. — kg 2026-11-01
- D-22: chained or symbolic replacement ref stops the model repo-wide; the error blames the ref. 06 D-06: the guard reads ranges through the git binary so grafts and shallow match git (bears on #15). — kg 2026-11-02, 2026-11-19
- D-29: repo-model refs are read through `git for-each-ref` only, never by name (bears on #17 symbolic ref). — kg 2026-11-17

## Patterns
- 07-05 `git::worktrees::tests::pending_operation_names_each_marker` covers the seven in-progress markers (rebase-merge, rebase-apply, sequencer...) — the test #9 must adjust. — drawer 07-05-PLAN.md
- 04-13 linked-worktree `refs/replace` handling: `Repo::refuse_replace_refs` checks the private git dir too. — drawer 04-13-SUMMARY.md

## Surprises / gotchas
- None recalled beyond the above.
