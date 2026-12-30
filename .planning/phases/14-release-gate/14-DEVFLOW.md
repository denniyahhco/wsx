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

## DevFlow review replay and adoption disposition

Trial candidate `4d8ccb0fd11568a8753aac245fd475526208615c`. DevFlow PR #665 merged at `176b0ad01e9c7006a14e63bc0453f3c2c3458d5a` from reviewed head `405e1607ff7eeaec3844c725c00e003188f131e4`.

The merged DevFlow start fetch adds `--refmap=` and `--no-tags`, and its retry advice retains the selected base. The recorded recovery cases execute the actual emitted Git commands in the disposable repositories. DevFlow's settings-dependent init, doctor, discard and run-specific policies remain DevFlow responsibilities.

### Operation disposition

| Operation | Readiness | Evidence and next decision |
| --- | --- | --- |
| `wsx new` | stock integration blocked | Stock DevFlow refuses the WSX-created branch. The adapted real runner consumed the returned worktree. See `tracer.json`. |
| `wsx sync` | blocked | Ignored-file loss in both histories. Decide protection before adopting this operation where settings can collide. See `loss.json`. |
| `wsx update` | blocked | Ignored-file loss in both histories. The ordinary unignored fast-forward collision preserves the file and reports `git_failed`. See `loss.json`. |
| `wsx land` | blocked | Ignored-file loss in both histories. Landing then starting another branch also exposes the parent to the workspace and subsequent sibling. See `loss.json` and `states.json`. |
| `wsx rm` | observed safe on fixture | Safe cleanup succeeded after the change was in integration. Unique work was refused. Forced discard was measured separately. See `lifecycle.json`. |
| `wsx init`, `doctor`, `check` | observed for workspace setup | The manifest apply, read-only setup diagnostics and concurrent settings edit safeguards were exercised. Generated DevFlow paths and named-base setup remain DevFlow-specific. See `states.json` and `review-probes/init_concurrent.json`. |

### Review-item ledger

| ID | Original evidence | WSX/DevFlow outcome | Meaning | Receipt |
| --- | --- | --- | --- | --- |
| `658.01` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `blocked_policy` | Raw Git switches replace both files. WSX does not switch an existing caller checkout and its merge collision separately blocks adoption. | `review-probes/loss_detached.json` |
| `658.02` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | WSX init applied its manifest while preserving the concurrent hook edit to DevFlow settings. | `review-probes/init_concurrent.json` |
| `658.03` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | Current DevFlow prints a confined branch move in place of resetting the checkout. | `review-probes/exact_drop_recovery.json` |
| `658.04` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | The implicit fetch moved only FETCH_HEAD. WSX advanced exact local and tracking refs. | `review-probes/fetch_narrow.json` |
| `658.05` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | A tag won the short-name lookup, but WSX used the exact integration ref and merged the new tip. | `review-probes/shadowed_refs.json` |
| `658.06` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | Raw Git treated @ as HEAD. The WSX contrast preserved exact literal branch and workspace refs. | `review-probes/literal_at.json` |
| `658.07` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | Ran the printed WSX reattachment command and recovered the exact branch tip. | `review-probes/workspace_removal.json` |
| `658.08` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | Cached origin-only can sync in WSX while DevFlow needs a local branch. A missing or uncached origin-only tracking ref needs an explicit prerequisite fetch. | `review-probes/base_missing.json` |
| `658.09` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `blocked_scope` | WSX initialization writes .wsx.conf and WSX config. It does not add rules to the GSD-owned .gsd/.gitignore. | `review-probes/scope_gsd_ignore_newline.json` |
| `658.10` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `blocked_scope` | The real ignore and doctor probes are retained. Classification of generated DevFlow and GSD files belongs to the DevFlow setup policy. | `review-probes/directory_probes.json` |
| `658.11` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `blocked_scope` | The real ignore and doctor probes are retained. Classification of generated DevFlow and GSD files belongs to the DevFlow setup policy. | `review-probes/directory_probes.json` |
| `658.12` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | The configured repository produced the same WSX doctor result from both worktrees. | `review-probes/linked_doctor.json` |
| `658.13` | [devflow only](https://github.com/denniyahhco/devflow/issues/658) | `blocked_scope` | The deleted-base notice belongs to DevFlow's per-run accounting and does not pass through WSX's request/result interface. | `review-probes/scope_deleted_base_notice.json` |
| `658.14` | [devflow only](https://github.com/denniyahhco/devflow/issues/658) | `blocked_scope` | The changed-reviewers approval shortcut belongs to DevFlow's gate and wait contracts. | `review-probes/scope_changed_reviewers.json` |
| `658.15` | [devflow only](https://github.com/denniyahhco/devflow/issues/658) | `blocked_scope` | The workflow_aborted event and its stage are DevFlow wait accounting. | `review-probes/scope_wait_aborted.json` |
| `658.16` | [source review](https://github.com/denniyahhco/devflow/issues/658) | `blocked_scope` | WSX new uses a dedicated linked worktree. It has no equivalent of a failed DevFlow --no-worktree start restoring the primary checkout. | `review-probes/scope_start_rollback.json` |
| `658.17` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/658) | `observed` | WSX preserved the Unicode suffix while identifying the checked-out stale branch. | `review-probes/literal_unicode.json` |
| `659.01` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/659) | `blocked_policy` | All six WSX merges replaced both ignored settings files with success exits. | `review-probes/loss_merge.json` |
| `659.02` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/659) | `observed` | The printed Git merge exited successfully without restoring any planning files. Workspace declaration setup does not restore DevFlow planning history. | `review-probes/planning_merge_noop.json` |
| `659.03` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/659) | `observed` | WSX refused the symbolic tracking ref without moving any refs; a direct ref synced safely. | `review-probes/symbolic_tracking.json` |
| `659.04` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/659) | `observed` | Raw Git treated @ as HEAD. The WSX contrast preserved exact literal branch and workspace refs. | `review-probes/literal_at.json` |
| `659.05` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/659) | `blocked_scope` | The real ignore and doctor probes are retained. Classification of generated DevFlow and GSD files belongs to the DevFlow setup policy. | `review-probes/directory_probes.json` |
| `659.06` | [source review](https://github.com/denniyahhco/devflow/issues/659) | `blocked_scope` | The real ignore and doctor probes are retained. Classification of generated DevFlow and GSD files belongs to the DevFlow setup policy. | `review-probes/directory_probes.json` |
| `659.07` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/659) | `blocked_scope` | The real ignore and doctor probes are retained. Classification of generated DevFlow and GSD files belongs to the DevFlow setup policy. | `review-probes/directory_probes.json` |
| `659.08` | [devflow only](https://github.com/denniyahhco/devflow/issues/659) | `blocked_scope` | The missing finish/resume stage belongs to DevFlow wait event serialization. | `review-probes/scope_wait_stage.json` |
| `659.09` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/659) | `observed` | Executed both current printed holder recovery paths in their actual worktrees. The receipt retains each command exit and resulting ref. | `review-probes/held_recovery.json` |
| `659.10` | [source review](https://github.com/denniyahhco/devflow/issues/659) | `blocked_scope` | The diagnosed verb label is from DevFlow's private git_read helper. No WSX caller consumes that error. | `review-probes/scope_git_reader_verb.json` |
| `661.01` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/661) | `blocked_scope` | Raw Git removed both settings during replay. These WSX verbs merge tip trees and do not replay intermediate commits. | `review-probes/loss_replay.json` |
| `661.02` | [raw git reproduction](https://github.com/denniyahhco/devflow/issues/661) | `observed` | Removing only --refmap= moved the symbolic destination's local target. Removing only --no-tags fetched a tag. Current WSX and merged DevFlow preserved both. | `review-probes/fetch_isolation.json` |
| `661.03` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `blocked_policy` | Raw Git switches replace both files. WSX does not switch an existing caller checkout and its merge collision separately blocks adoption. | `review-probes/loss_detached.json` |
| `661.04` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `blocked_scope` | The real ignore and doctor probes are retained. Classification of generated DevFlow and GSD files belongs to the DevFlow setup policy. | `review-probes/directory_probes.json` |
| `661.05` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `blocked_scope` | Selection of a branch based on committed GSD planning files is DevFlow setup policy. WSX resolves the workspace declaration setup. | `review-probes/planning_origin_only.json` |
| `661.06` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `observed` | The printed Git merge exited successfully without restoring any planning files. Workspace declaration setup does not restore DevFlow planning history. | `review-probes/planning_merge_noop.json` |
| `661.07` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `observed` | WSX init refused and the staged rename and refs remained unchanged. | `review-probes/staged_rename.json` |
| `661.08` | [source review](https://github.com/denniyahhco/devflow/issues/661) | `observed` | Raw Git treated @ as HEAD. The WSX contrast preserved exact literal branch and workspace refs. | `review-probes/literal_at.json` |
| `661.09` | [source review](https://github.com/denniyahhco/devflow/issues/661) | `observed` | Raw Git treated @ as HEAD. The WSX contrast preserved exact literal branch and workspace refs. | `review-probes/literal_at.json` |
| `661.10` | [source review](https://github.com/denniyahhco/devflow/issues/661) | `blocked_scope` | DevFlow discard interprets per-checkout devflow.toml and its run's recorded base. WSX rm does not interpret that file. | `review-probes/scope_discard_settings.json` |
| `661.11` | [source review](https://github.com/denniyahhco/devflow/issues/661) | `observed` | WSX refused the symbolic tracking ref without moving any refs; a direct ref synced safely. | `review-probes/symbolic_tracking.json` |
| `661.12` | [source review](https://github.com/denniyahhco/devflow/issues/661) | `blocked_scope` | Selection of a branch based on committed GSD planning files is DevFlow setup policy. WSX resolves the workspace declaration setup. | `review-probes/planning_origin_only.json` |
| `661.13` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `observed` | Removing only --refmap= moved the symbolic destination's local target. Removing only --no-tags fetched a tag. Current WSX and merged DevFlow preserved both. | `review-probes/fetch_isolation.json` |
| `661.14` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `661.15` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/661) | `observed` | The implicit fetch moved only FETCH_HEAD. WSX advanced exact local and tracking refs. | `review-probes/fetch_narrow.json` |
| `662.WR-83` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/662) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `662.WR-84` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/662) | `observed` | The printed Git merge exited successfully without restoring any planning files. Workspace declaration setup does not restore DevFlow planning history. | `review-probes/planning_merge_noop.json` |
| `662.WR-85` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/662) | `observed` | Removing only --refmap= moved the symbolic destination's local target. Removing only --no-tags fetched a tag. Current WSX and merged DevFlow preserved both. | `review-probes/fetch_isolation.json` |
| `662.WR-86` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/662) | `observed` | WSX refused the symbolic tracking ref without moving any refs; a direct ref synced safely. | `review-probes/symbolic_tracking.json` |
| `662.WR-87` | [binary reproduction](https://github.com/denniyahhco/devflow/issues/662) | `observed` | The implicit fetch moved only FETCH_HEAD. WSX advanced exact local and tracking refs. | `review-probes/fetch_narrow.json` |
| `662.IN-90` | [source review](https://github.com/denniyahhco/devflow/issues/662) | `blocked_scope` | This issue attaches a doc comment to the wrong internal DevFlow test. | `review-probes/scope_comment.json` |
| `665.r4.first.01` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `665.r4.first.02` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `blocked_scope` | The merged retry change removed an obsolete DevFlow init command. Resolving DevFlow settings and choosing its GSD base stay in DevFlow. | `review-probes/scope_init_retry.json` |
| `665.r4.first.03` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `665.r4.first.04` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `665.r4.first.05` | [raw git reproduction](https://github.com/denniyahhco/devflow/pull/665) | `observed` | Removing only --refmap= moved the symbolic destination's local target. Removing only --no-tags fetched a tag. Current WSX and merged DevFlow preserved both. | `review-probes/fetch_isolation.json` |
| `665.r4.first.06` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `665.r4.second.01` | [raw git reproduction](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The emitted full recovery chain fetched and fast-forwarded only the intended branch. | `review-probes/printed_fetch.json` |
| `665.r4.second.02` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The implicit fetch moved only FETCH_HEAD. WSX advanced exact local and tracking refs. | `review-probes/fetch_narrow.json` |
| `665.r4.second.03` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `665.r4.second.04` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `blocked_scope` | The review's Git 2.48–2.49 assertion lies below WSX's 2.55 floor and was not verified by the author. The measured trial used the actual lane Git. | `review-probes/scope_old_git.json` |
| `665.r4.second.05` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The merged refusal warned about settings and preserved the selected base after the actual retry. | `review-probes/preserve_named_base.json` |
| `665.r4.third.01` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The emitted full recovery chain fetched and fast-forwarded only the intended branch. | `review-probes/printed_fetch.json` |
| `665.r4.third.02` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `blocked_scope` | The missing --base hint is in DevFlow's OPERATIONS.md. | `review-probes/scope_operations_doc.json` |
| `665.r4.open.01` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `blocked_scope` | The merged retry change removed an obsolete DevFlow init command. Resolving DevFlow settings and choosing its GSD base stay in DevFlow. | `review-probes/scope_init_retry.json` |
| `665.r4.open.02` | [source review](https://github.com/denniyahhco/devflow/pull/665) | `blocked_scope` | DevFlow discard interprets per-checkout devflow.toml and its run's recorded base. WSX rm does not interpret that file. | `review-probes/scope_discard_settings.json` |
| `665.r4.open.03` | [raw git reproduction](https://github.com/denniyahhco/devflow/pull/665) | `observed` | The scratch submodule tracking refs stayed unchanged in both tested Git configurations. | `review-probes/scope_submodule.json` |

### Spike assets

| Asset | Disposition | Owner | Rationale | Receipt |
| --- | --- | --- | --- | --- |
| `settings_overwrite_check` | port | WSX | Adoption requires a decision on protecting generic ignored settings before merging. | `review-probes/loss_merge.json` |
| `checkout_overwrite_guards` | drop | DevFlow | WSX's scoped merge commands do not switch or rebase the caller's checkout. | `review-probes/loss_detached.json` |
| `base_currency_table` | port | WSX | Cached origin-only and holder cases are measured, but distinct caller actions still share a result. | `review-probes/base_missing.json` |
| `symbolic_tracking_guard` | covered | WSX | An exact symbolic tracking destination is refused and the caller's ref stays put. | `review-probes/symbolic_tracking.json` |
| `ambiguous_branch_names` | covered | WSX | Exact branch/remote lookups and a literal-name control cover shadowed refs. | `review-probes/shadowed_refs.json` |
| `real_directory_ignore_probe` | drop | DevFlow | The meaning of generated DevFlow paths and settings remains a DevFlow setup obligation. | `review-probes/directory_probes.json` |
| `bare_revision_scan` | covered | WSX | WSX has a bare-revision ban and measured CLI checks for a tag shadow. | `review-probes/shadowed_refs.json` |
| `reproduced_review_cases` | covered | WSX and DevFlow | The numbered findings are attached to measured evidence or a case-specific blocker. | `replay.json` |
| `concurrent_settings_compare` | covered | WSX | WSX commits its declaration and leaves DevFlow settings edits made by its hook in place. | `review-probes/init_concurrent.json` |

The release gate checks remain separate from these measured operation dispositions.

## Final candidate applicability

The operator's Phase 14 branch selected final candidate `220440c013b8af296edf5b8a03b8703eca06229d`. The trial validator compares production CLI inputs with `4d8ccb0fd11568a8753aac245fd475526208615c`. The tracked trial fixture generators and case inventory also match. The integration changes release test tooling and its fixtures, so Plan 14-06 repeats the release suites while retaining the observed trial rows. The original DevFlow binary, Git executable and disposable fixture observations remain tied to their recorded trial revision and hashes.

Git 2.55.0 was measured in DevFlow's pinned Test image, and Git 2.56.1 was measured in its Ubuntu-hosted Service job. The measured CI revision and the trial DevFlow revision have identical CI workflow bytes. [DevFlow Test job](https://github.com/denniyahhco/devflow/actions/runs/52818323874/job/163497376382) and [DevFlow Service job](https://github.com/denniyahhco/devflow/actions/runs/52818323874/job/163497376490).

## Pending measurements

- The operator owns adoption policy, including mandatory WSX, ignored settings and unmerged chaining.
