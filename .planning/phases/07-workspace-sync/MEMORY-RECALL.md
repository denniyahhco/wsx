# Memory Recall (MemPalace)

_Wing: wsx · Mode: augment · Transport: mcp_

Hits scored against a nonsense-query control (cosine distance 0.82): relevant hits 0.36–0.52.

## Prior decisions
- `Repo::siblings` opens every other worktree only through gix `main_repo()` / `worktrees()`, never through a hook's environment; sorted by canonical worktree path then git dir — drawer_wsx_milestones_249f553743efd60c1137c174 (03-08-SUMMARY)
- `with_removal_disabled` skips the `--local-env-vars` removal; it exists only for the leak control (an unscrubbed child) — drawer_wsx_milestones_f4ea481b8635d36634385c42 (03-08-SUMMARY)
- 05 D-01/D-02: `check` compares tips two-dot and reads the workspace branch from the model, not `HEAD`; it fails until the workspace syncs a shared-file change — drawer_wsx_decisions_9a110cdbfaa2cb06c90c196f
- KG (filed 2026-11-24): sync records last merged in `refs/wsx/synced/<branch>` (TOFU); fetches the integration branch only, failed fetch exits 6; refusals exit 1 with the oracle merge message

## Patterns
- Hook-environment tests: install the hook in the common hooks dir, run the commit through `testing::git_in_env` with hermetic env plus a sibling path; a partial commit exports a temporary `next-index-<pid>.lock` as `GIT_INDEX_FILE`, a main-worktree commit leaves `GIT_DIR` unset with a relative index — drawer_wsx_planning_5b5de88b472c64425e1ce87e (03-08-PLAN)
- Enabling a scenario's Rust side: every non-zero-exit case pins `.rust_stderr` (and `.oracle_stderr` when judged against a non-zero oracle exit), enforced by `rust_reason_rule`/`reason_rule` in `tests/harness/scenario.rs` via `registry::every_scenario_is_well_formed`; record a recorded oracle side from a real run when it differs — drawer_wsx_planning_c9aa8200170104d76a714300, drawer_wsx_planning_e6da71cea675e098bf169214 (05-04, 05-01 PLANs)
- RED evidence per task: `target/gsd/<plan>-red-evidence.json` checked by `gsd_run check tdd-red-evidence ... --pick verdict` printing `RED_EVIDENCE_OK` — drawer_wsx_planning_c9aa8200170104d76a714300

## Surprises / gotchas
- Fixture steps that set up state must assert git's view of it and return Err naming what is missing, so a broken fixture can't pass silently — drawer_wsx_planning_c9aa8200170104d76a714300 (05-04-PLAN)
