# PR #131 review fix round

Findings came from the external review of 3edeb6a. Fix commit 24726c2 and docs commit de4a443 on `feature/phase-12` were replayed onto `feature/phase-12-pr` as 99415f7 and 73f067c.

| Finding | Failing control | Result on the fix |
| --- | --- | --- |
| #132, alternate index | `alternate_index_does_not_hide_a_staged_manifest` and `rollback_leftover_is_in_the_standard_index` failed on 0fbb22d | Both pass. `apply_leaves_an_alternate_index_alone` covers held and unheld branches, with and without the variable |
| #133 (WR-09), exits after staging | `failed_read_after_staging_undoes_the_staging` and `timed_out_commit_undoes_only_an_uncommitted_manifest` failed on 0fbb22d | Both pass. A test that kills Git in its pre-commit hook shows the stale index lock and the preserved entry and file |

`unread_staging_keeps_what_init_cannot_prove` guards against over-removal and passes without the fix. `failed_add_that_staged_is_undone` was added after the first external review and was not run against the old code. `staged_entry_is_owned_only_on_proof` is the property test for the ownership rule. The timeout is injected; no test waits for the real deadline.

## Decisions

- [auto] Drop `GIT_INDEX_FILE` for init's apply rather than refuse when it is set. Schema and exit classes stay as they are.
- [auto] Report leftovers after an error as a stderr warning, because exit 6 has no refusal payload.
- [auto] Keep `wsx new` and `wsx cut` out of this round. Their version of #132 is #134.

## External review

Claude Fable 5.2 and Codex GPT-6.3 Astra reviewed 49149fe and then 99415f7. The first round's fixable findings are in 24726c2. Remaining ownership windows are #135. The docs commit after 99415f7 has not been reviewed.

## Full verification

`scripts/check-in-container.sh all` ran in the pinned image on this host because the mac was unreachable.

- PR cut 73f067c: 2001 tests run: 2001 passed (2 slow), 27 skipped
- Feature branch de4a443: 2005 tests run: 2005 passed, 27 skipped

`12-VERIFICATION.md` was refreshed at df16b0e and reported gaps from #135. The next section records their fix, and that report is stale for it.

## Rollback ownership (#135)

The first version (ce0f12e) predicted the blob with `git hash-object` and still staged with `git add`. External review of its PR cut ba364c8 reproduced two holes in it: the prediction is wrong when attributes are only in the index, and `git add` replaces an entry staged after the preflight. The version below replaces it.

- init writes its blob with `git hash-object -w` and stages that id with a creation patch through `git apply --cached`, which Git refuses when a stage-0 entry exists.
- An entry is init's only with that blob, mode 100644 and stage 0.
- `git apply --cached` with a binary deletion patch compares the blob and removes the entry under one index lock. Replace refs and lazy fetches are off for both patches.
- init reads the index again after the removal and reports any entry as a leftover.

Failing controls, each run by putting one defect back:

| Defect put back | Tests that failed |
| --- | --- |
| Replace an existing entry when staging | `entry_staged_before_init_stages_is_kept`, `index_patches_touch_only_the_expected_entry` |
| Drop the warning about an entry left behind | `entry_staged_before_init_stages_is_kept` |
| Claim an entry after Git found the index locked | `entry_staged_before_init_stages_is_kept` |
| Claim an entry after Git refused init's | `entry_staged_before_init_stages_is_kept` |
| Take any entry as init's | `staged_entry_is_owned_only_on_proof`, `restaged_manifest_is_left_and_named`, `rollback_keeps_an_entry_changed_in_any_window` |
| Remove without comparing | `index_patches_touch_only_the_expected_entry`, `rollback_keeps_an_entry_changed_in_any_window`, `failed_undo_step_is_reported` |
| Skip the read after the removal | `rollback_keeps_an_entry_changed_in_any_window`, `failed_undo_step_is_reported` |
| Ignore a failed removal | `failed_undo_step_is_reported` |
| Honour replace refs | `unstage_blob_ignores_replace_refs` |

`evidence/issue-135-repro.sh` cases `after_add_hook`, `between_check_and_rm`, `readd_hook` and `mode` now keep the other entry and name it. `control` still leaves nothing.

The windows that remain are listed under "Recovering after holder rollback" in docs/init.md.

### Review and tests

| PR cut | Lanes | Result |
| --- | --- | --- |
| ba364c8 | Claude Fable 5.2, GPT-6.3 Astra, Gemini 4 Carbon | Blocking: predicted blob, entry replaced by `git add`, replace refs. Fixed in a47698b |
| a47698b | Claude, Codex | Blocking: identical entry claimed after a locked index. Fixed in e4cc62e |
| e4cc62e | Claude, Codex | Blocking: identical entry claimed when Git never started. Fixed in aa62312 |
| aa62312 | Claude, Codex | Nothing blocking. The recovery command in docs/init.md was corrected after it |

`scripts/check.sh all` on this host: 2008 passed on aa62312 and 2012 passed on the feature branch, 27 skipped each.

Left open, all low: no test injects a real spawn failure through the rollback, and the warning test checks the line before it is written to stderr.
