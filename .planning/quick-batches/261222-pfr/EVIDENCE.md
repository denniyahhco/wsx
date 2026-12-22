# Phase 12 external review fix round

The agy and DeepSeek review targeted `a8fa778fc76db6a06c8472dbe506d20a63da074d`.
The seven tasks in the review handoff ran serially on `feature/phase-12`. The
execution baseline binary was rebuilt with `cargo build --locked --offline`.
The holder tests inject at named execution points and use Git to confirm the
ref, commit, index and file state. The configuration and CLI tests run the
built binary in disposable repositories.

| Item | Issue | Fix | Failing baseline and regression |
| --- | --- | --- | --- |
| A. Rollback ownership | #119 | `7c15207`, `ea4422c` | The switched checkout lost its staged entry for an already tracked manifest. The regression checks the branch, tip, index, bytes, status and recovery advice after a pre-commit switch and after a rejected commit. |
| B. Holder attribution | #120 | `cd26d1f` | A competing matching commit gave `applied` on the original parent and `workspace_moved` on the moved parent. Both now refuse `holder_switched`, name the proven holder commit and leave keys untouched. |
| C. Config publication | #121 | `7800f7e` | A hook changing a previously satisfied key went undetected, including with all keys initially satisfied. A hook-supplied matching key was reported as still needing a write. The regressions verify the conflict, preserved commit and config, and `keep` versus `written` states. |
| D. Integration name | #122 | `60c5941` | Init persisted `-topic` with an explicit protected list. The regression verifies refusal without mutation, then applies and reruns with a valid fallback name. |
| E. Symbolic workspace | #123 | `16c4eee` | Preview accepted a symbolic workspace ref and apply replaced it. The regression verifies preservation on preview and apply and accepts a direct ref at the same tip. |
| F. Shared guidance | #124 | `8336977` | Exact and directory `shared` coverage suggested `--only`. The regression checks both formats and retains advice for an uncovered addition. |
| G. Empty remote flags | #125 | `8df3f10` | Both empty flags incorrectly blamed local config. The regression checks both flags, valid remotes and actual empty config with the original exit class and error kind. |

## Targeted checks

Each selector was run separately with `scripts/check.sh test -E 'test(=PATH)'`.

- `init::apply::tests::holder_rollback_preserves_a_checkout_tracking_the_same_manifest`
- `init::apply::tests::holder_switch_before_commit_refuses`
- `init::apply::tests::restaged_manifest_is_left_and_named`
- `init::apply::tests::switch_and_foreign_move_names_the_holder_commit`
- `init::apply::tests::switch_and_foreign_manifest_on_original_tip_names_holder_commit`
- `init::apply::tests::switch_and_foreign_manifest_on_moved_tip_names_holder_commit`
- `init::apply::tests::holder_switch_after_the_commit_writes_the_keys`
- `init::apply::tests::move_then_switch_after_the_commit_names_init_commit`
- `init::apply::tests::reset_then_switch_to_a_copied_manifest_names_no_commit`
- `init::init_rechecks_kept_config_after_commit`
- `init::init_reports_config_supplied_by_a_hook_as_kept`
- `init::locked_config_then_rerun_completes_keys`
- `init::interrupted_apply_completes_missing_keys`
- `init::init_rejects_an_invalid_inferred_integration_before_writing`
- `init::init_preserves_a_symbolic_workspace_ref`
- `init::init_does_not_suggest_only_for_shared_additions`
- `init::init_distinguishes_empty_remote_flags_from_empty_config`
- `init::run_line_dropped_by_a_message_hook_names_no_commit`
- `init::config_conflict_refuses_before_writing`
- `init::existing_manifest_problems_are_reported_not_blocking`
- `contract::init_doc_names_every_refusal_kind`

## Remaining evidence

Git does not expose an atomic check of holder HEAD, index and file ownership
around every cleanup step. The regression exercises switches completed before
the rollback reads HEAD. Concurrent changes during those reads and cleanup
remain unproved. Commit attribution tests exercise the two explicit publication
orderings above. The separate transaction diagnostic priority observation and
the temporary-worktree race in #117 remain open. The init.v1 schema and exit
classes are unchanged.

The existing GSD Phase 12 verification report predates these source changes.
`verification.status` reports `stale`. The quick-batch checks do not
replace phase verification.

## Full gates

The verified source and user documentation match `8d375fc`. The commits
afterward record planning and verification evidence.

- Host `scripts/check.sh all`, nextest run `45eea903-372f-4f29-b692-6c0bf1bbecf3`.
  Formatting and Clippy passed. Tests finished with 1,977 passed and 27 skipped.
  The first host invocation reached its six-minute limit before finishing.
- Pinned `scripts/check-in-container.sh all`, image
  `mcr.microsoft.com/devcontainers/rust:2.1.7-1-trixie`, nextest run
  `89825105-4131-46d1-85b3-0f9f13f443a7`. Formatting and Clippy passed. Tests
  finished with 1,977 passed and 27 skipped. The outer timeout returned 124.
  The gate printed `check.sh: all OK` and Docker independently reported exit 0
  for the same container.
- `scripts/check.sh deps` passed with pinned cargo-deny 0.20.2 and reported
  the existing duplicate `hashbrown` versions. `cargo machete` and
  `scripts/assert-image-parity.sh` passed.
