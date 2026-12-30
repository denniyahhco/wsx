# Phase 14 DevFlow handoff

## Trial provenance

- WSX candidate `4d8ccb0fd11568a8753aac245fd475526208615c`. Build log `wsx-build.log`.
- Candidate executable `/var/tmp/agents-1000/wsx-phase14-candidate.aEhA0wKv/target/debug/wsx`, `wsx 0.1.0-alpha.2`, SHA-256 `584476150c2d7022f4ccc5c9ec2ade3ca14d44367d27d7694123327e1715e4c9`.
- DevFlow `/var/home/denniyahh/.cargo/bin/devflow`, `devflow 4.0.0-alpha.4 (9878cc5a78543b23fe675e5ca1097a0e75d34c81, clean)`, SHA-256 `24cdc979f949dc39a4acce2087caf7cf9affea6359b4ffb49e249b9f15ec9385`.
- Git `/usr/bin/git`, `git version 2.98.0`, helpers `/usr/libexec/git-core`.
- The independent CI image probes resolved `/usr/local/bin/git` through both the normal and fixed test PATHs. The cached DevFlow CI image reported Git 2.55.0 (`devflow-ci-git-probe.log`, image digest `sha256:4b356e56d256b8e835c7e08b2aef302cc92b7c459e5705ac36a6e6d090955f00`). The cached WSX CI image reported Git 2.56.1 (`wsx-ci-git-probe.log`, image digest `sha256:b7d424781c0e8b5b2897f0c57cb69a15675cc2bbd260be24dce6e0672914830e`).
- Raw evidence directory `/var/home/denniyahh/Github/wsx/target/gsd/phase-14/run-ng8x5_n9`. See `tracer.json` and `lifecycle.json`.
- Each trial used a disposable DevFlow snapshot, a separate local origin and synthetic settings.
- The fixture used a service-manager double and synthetic Codex observer. DevFlow's start command, runner, Git and WSX binaries were real. This trial covers runner path handling.

## Stock launch and WSX integration

- Fresh stock start exited 0. The runner exited 0 and the observer committed in `feature/phase-77` at `.worktrees/phase-77`.
- After WSX created `feature/phase-77` at `.worktrees/feature/phase-77`, stock start exited 1 and reported the existing branch as leftover work. The refusal and unchanged refs are in `tracer.json: stock_over_wsx`.
- Runner outcome `adapted_runner_uses_wsx_path`. The recorded start-state substitutions are in `tracer.json: adapted.state_delta` when the adapter ran.
- The adapted runner used WSX's returned worktree and branch. The observer committed `.planning/phases/77-trial/77-01-PLAN.md` and resolved `git version 2.98.0` and `wsx 0.1.0-alpha.2` with the same binary hashes as the trial.
- The independent path and branch checks rejected deliberately wrong values.

## Lifecycle results

Fixture readiness applies to these observed states. Phase 14 still has compatibility, file-preservation and release checks to complete.

| Case | Expected caller behavior | Observed result | Receipt |
| --- | --- | --- | --- |
| `sync` | sync the workspace from local origin | `command` exit 0, `up_to_date` | `lifecycle.json: sync` |
| `new` | use the WSX-provisioned branch and worktree | `command` exit 0, `created` | `lifecycle.json: new` |
| `update` | merge workspace into a started branch and preserve its work | `command` exit 0, `merged` | `lifecycle.json: update` |
| `land` | merge the phase into the workspace | `command` exit 0, `merged` | `lifecycle.json: land` |
| `rm` | refuse removal after land until integration contains the work | `command` exit 1, `not_landed` | `lifecycle.json: rm` |
| `reattach` | attach the same branch and preserve its work after a refused start | `command` exit 0, `attached` | `lifecycle.json: reattach` |
| `active_sibling` | sync, create, update and remove without disturbing sibling | `sibling` exit 0, `created`, `sync` exit 0, `up_to_date`, `new` exit 0, `created`, `update` exit 0, `up_to_date`, `rm` exit 0, `removed` | `lifecycle.json: active_sibling` |
| `safe_cleanup` | remove a merged branch whose change is in integration | `land` exit 0, `merged`, `sync` exit 0, `merged`, `command` exit 0, `removed` | `lifecycle.json: safe_cleanup` |
| `unique_work_refused` | preserve a unique unmerged commit | `command` exit 1, `not_merged` | `lifecycle.json: unique_work_refused` |
| `forced_discard` | discard a distinct fixture's unmerged work only with --force | `before_force` exit 1, `not_merged`, `command` exit 0, `removed` | `lifecycle.json: forced_discard` |

The active sibling fixture used a live synthetic process and checked its edit and branch tip.

## Base, setup and chain results

Full command, outcome and ref evidence is in `states.json` in the trial evidence directory.

| Base state | Expected DevFlow action | DevFlow start | WSX sync |
| --- | --- | --- | --- |
| `missing` | Refuse until a usable base exists | exit 1, no observer | `4 / base_ref_missing` |
| `origin_only` | Create the exact local base from the fetched ref before starting | exit 1, no observer | `0 / up_to_date` |
| `equal` | Start from the current local base | exit 0, observer ran | `0 / up_to_date / up_to_date` |
| `behind` | Fast-forward the unheld local base, then start | exit 0, observer ran | `0 / merged / fast_forwarded` |
| `ahead` | Start while preserving local-only commits | exit 0, observer ran | `0 / up_to_date / diverged` |
| `diverged` | Refuse until the caller reconciles the two tips | exit 1, no observer | `0 / merged / diverged` |
| `held_elsewhere` | Refuse until the holder can advance its base | exit 1, no observer | `0 / merged / stale_checked_out` |
| `stale_holder` | Refuse or require stale holder metadata recovery before advancing | exit 1, no observer | `0 / merged / stale_checked_out` |
| `offline` | Identify fetch failure and distinguish a cached local-base start | exit 0, observer ran | `6 / git_failed` |

The normalized WSX verdict does not distinguish these caller states.

- `held_elsewhere`, `stale_holder`
- Without a cached tracking ref, a base present only at live origin returned the same `base_ref_missing` as an absent base. See `states-uncached-origin-control.json`.

The local-integration field also reports `diverged` for ahead and truly divergent local bases. WSX's top-level outcome reflects what it did to workspace, and DevFlow starts from the ahead base while refusing the truly divergent base.

### Setup

| Context and command | WSX result |
| --- | --- |
| `plain/init_preview` | exit 3, `workspace_candidates` |
| `plain/init_apply` | exit 3, `workspace_candidates` |
| `plain/doctor` | exit 3, `workspace_candidates` |
| `plain/check` | exit 3, `workspace_candidates` |
| `initialized/init_preview` | exit 0, `already_initialized` |
| `initialized/init_apply` | exit 0, `already_initialized` |
| `initialized/doctor` | exit 1, `hooks_not_installed` |
| `initialized/check` | exit 0, `configured=True` |
| `applyable_workspace/init_apply` | exit 0, `applied` |

### Unmerged chaining

- Stock `devflow start --base feature/phase-76` started its dependent from the unmerged parent. The workspace and the sibling forked from it did not contain the parent commit or file.
- WSX `land` followed by `new` preserved the parent ancestry. It exposed the parent to both the workspace and the subsequent sibling fork. Named-base support and adoption policy remain with the operator.
- The changed-state control deliberately judged the equal fixture as behind. The independent ref comparison rejected that expectation.

## Ignored settings and loss controls

Raw file bytes, trackedness, ignore rules, Git refs and executable results are in `loss.json`.

| Case | Exit | Observed outcome | Missing or changed settings | Adoption effect |
| --- | --- | --- | --- | --- |
| `sync_fast_forward` | 0 | `merged` | `devflow.toml`, `generic-settings.toml` | Operator decision required |
| `sync_diverged` | 0 | `merged` | `devflow.toml`, `generic-settings.toml` | Operator decision required |
| `update_fast_forward` | 0 | `fast_forwarded` | `devflow.toml`, `generic-settings.toml` | Operator decision required |
| `update_diverged` | 0 | `merged` | `devflow.toml`, `generic-settings.toml` | Operator decision required |
| `land_fast_forward` | 0 | `merged` | `devflow.toml`, `generic-settings.toml` | Operator decision required |
| `land_diverged` | 0 | `merged` | `devflow.toml`, `generic-settings.toml` | Operator decision required |
| `sync_unignored_refusal` | 1 | `untracked_would_be_overwritten` | none | Bytes preserved in this fixture |
| `update_unignored_refusal` | 6 | `git_failed` | none | Bytes preserved in this fixture |
| `land_unignored_refusal` | 1 | `untracked_would_be_overwritten` | none | Bytes preserved in this fixture |
| `raw_git_overwrite` | 0 | `blocked_silent_loss` | `devflow.toml`, `generic-settings.toml` | Raw Git control |
| `detached_switch` | 0 | `blocked_silent_loss` | `devflow.toml`, `generic-settings.toml` | Raw Git control |
| `add_then_delete_replay` | 0 | `blocked_silent_loss` | `devflow.toml`, `generic-settings.toml` | Raw Git control |

Adoption of `land`, `sync`, `update` is blocked for workflows that expose ignored local settings to these collisions, pending the operator's policy decision.

- Check and retain a copy of local settings before exposure to these merge paths. For unignored collisions, WSX refused and preserved the bytes. The fast-forward `update` refusal surfaced Git's untracked-file message under `git_failed` (exit 6). `sync` and `land` returned `untracked_would_be_overwritten` (exit 1).
- Each fixture kept its noncolliding witness. The raw Git merge control replaced both colliding ignored files, the detached switch replaced them, and the add-then-delete replay removed them. The latter two are raw Git trajectories outside these WSX merge paths.
- A fast-forward eligible history describes commit ancestry. The receipt shows WSX `land` creates a merge commit in both histories.

## Pending measurements

- Issue replay and spike-asset dispositions are in later Phase 14 plans.
- The operator owns adoption policy, including mandatory WSX, ignored settings and unmerged chaining.
