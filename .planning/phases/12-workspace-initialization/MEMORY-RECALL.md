# Memory Recall (MemPalace)

_Wing: wsx · Mode: augment · Transport: mcp_

## Prior decisions
- wsx.* keys are read from local repo config only; a global value cannot make a repo configured (Phase 4 D-01). Init's config conflict check (D-13) should therefore judge the local file; a key set at another scope is information, not configuration — kg fact, valid_from 2026-11-01
- A workspace-branch fallback match names the branch but the repo stays not configured; a missing or invalid inferred manifest is `NotConfigured { inferred: Err(ManifestMissing|ManifestInvalid) }`, and `require` says "Run wsx init" (Phase 4 D-15/D-16) — kg fact 2026-11-01; drawer_wsx_planning_c1ce1abe7d1750e96799a9cf (04-08-PLAN)
- Fixture presets already write `wsx.baseRef/baseRemote/pushRemote` for devflow and fork layouts (04-02 `fixture::devflow_layout_matches_the_preset`) — reuse for the INIT-04 gsd-core/gsd-pi shaped fixtures — drawer_wsx_milestones_ee429be8342b1305efe16100
- Cut temporary worktrees live under `<common-dir>/wsx/cut/*`; cleanup is `git worktree remove --force` only, read-only commands never prune (Phase 9 D-19, D-28). Init's temp worktree (D-14) should use its own directory and the same cleanup rule — kg facts 2026-12-10
- Replay children in the temporary worktree run with hooks silenced; publish transactions are not silenced so reference-transaction hooks still see them (09-11). Init differs: its commit must run hooks (D-14), only checkout hooks are silenced — drawer_wsx_planning_d577dd004f3b4f51c1b31417
- Publish is one `prepare_ref_transaction` with a cwd that outlives the temp worktree (main worktree or common dir) — drawer_wsx_planning_3149350ab71c117fdba3f873 (09-03)
- IF-02 scan: MUST NOT add an allowlist or exception entry (Phase 5 D-14) — drawer_wsx_planning_a41ed405e67755132f7ef97c (05-05). Matches D-22.

## Patterns
- Check's rules: Added declared iff an only entry covers it; Modified/TypeChanged/Deleted declared iff a modified entry's path equals it; built-ins first, entries under a built-in are `redundant_builtin`; staleness of only entries comes from `Repo::lookup_paths`, never a pathspec built from a manifest entry — drawer_wsx_planning_2cab4a292c42e4de00e5ecec, drawer_wsx_planning_248cef84f5b83dd5a98632db (05-04)
- Check's human lines (`undeclared workspace-only path: P (declare: only E)` etc.) are the house style for init's unclassified report — drawer_wsx_planning_a9c6bacaec5e4740cd716ff9 (05-01)
- Config writes: shared common-config lock, candidate copy, rollback; mutation tests proved lock-name and partial-snapshot properties (11-03, 11-05) — drawer_wsx_milestones_9894714d82884a9c1729f1fc, drawer_wsx_planning_18ef03236e34665a516ba788

## Surprises / gotchas
- Phase 11 mutation testing caught a candidate copied onto the target after the first edit (partial snapshot visible) and a non-git lock name; init's four-key write must keep both properties — 11-03-SUMMARY
- `GIT_CONFIG` must be dropped for the config child only (D-38) — kg fact 2026-11-17

## Gap-closure recall (2026-12-19, for /gsd-plan-phase 12 --gaps)

- CR-03 (init commits on a protected branch): Phase 11-02 defines the default protected set as the integration branch plus the base remote's cached default when `wsx.protectedBranches` is unset, read by value presence. Init's refusal should reuse that set, not a second definition — drawer_wsx_milestones_b0d1371a44846604b2b71cb3 (11-02-SUMMARY)
- CR-02 (a failing hook that edits `.wsx.conf` breaks the undo): 12-07 already pins `init::rejecting_hook_leaves_no_trace` and `init::rewriting_hook_blocks_the_config_write`; the undo removes only init's own staged `.wsx.conf` and the file it wrote, and only while the branch is unmoved (D-26). The gap is a hook that edits the file *and* rejects — extend the 12-07 tests, not a new fixture — drawer_wsx_planning_c7933ab5991d33beaec658b2 (12-07-PLAN)
- WR-05 / holder race: D-28 amends D-12 on the holder path — a commit whose parent is not the revalidated tip refuses `workspace_moved` naming the commit and the `git reset`/`git revert` recovery; a branch checked out after the ref transaction is prepared refuses `workspace_checked_out` — drawer_wsx_planning_c7933ab5991d33beaec658b2, drawer_wsx_planning_425bfc9bd493617083f5abc5 (12-08-PLAN)
- CR-01 (`integration_merged` forced true): check compares tip to tip, two-dot (Phase 5 D-01); "integration merged" must come from an actual ancestry read, never assumed — drawer_wsx_decisions_9a110cdbfaa2cb06c90c196f (05-CONTEXT)
- D-29/D-31 reruns: D-15 idempotence — an existing tip manifest is never rewritten; a second `--apply` reports `already_initialized` exit 0 with ref, reflog, config and index bytes unchanged. D-29 and D-31 narrow this for declaration flags and missing keys; keep the byte-unchanged control — drawer_wsx_decisions_7ace0180bcd7f77e192c9c43 (12-CONTEXT), drawer_wsx_planning_425bfc9bd493617083f5abc5
- D-30 reverses the recalled IF-02 "no allowlist or exception entry" rule (Phase 5 D-14, D-22) for exactly the agents preset constant; the scan's new allowance must be one narrow entry with a failing control
- WR-01 (`keys_missing` names no next command): the house style for actionable refusals names the literal `git config --local wsx.<key> <value>` command (07.1-02 `WorkspaceIsIntegration` Display) — drawer_wsx_planning_d72673c294f96944bade82f3

## Gap-closure recall (2026-12-23)

- The holder path already checks HEAD around the commit and shares leftover rendering between `commit_failed` and `holder_switched`. Keep the two refusal paths consistent — 12-15-SUMMARY, drawer_wsx_milestones_403962de9a5599aea5d94ae6.
- The prepared ref transaction already protects the expected tip and supports abort when the branch becomes occupied. Keep those controls when adding the ref-kind check — 12-08-SUMMARY, drawer_wsx_milestones_176d65626090c78f7c89ceb8.
- The palace's 2026-12-20 holder attribution fact still names reflog proof. The current CONTEXT.md supersedes it with D-34's exact per-run commit-message line.
