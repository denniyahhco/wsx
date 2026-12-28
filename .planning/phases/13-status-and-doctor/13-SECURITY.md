---
phase: "13"
slug: status-and-doctor
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-25"
---

# Phase 13 — Security

The level 1 audit uses the threat registers of the 13 Phase 13 plans. The blocking threshold is high. The first audit, at 6dfd72e, found T-13-03 open. It was fixed, and the audit at 74e8571 found every mitigated threat closed.

The audit read source and confirmed that the named tests exist. It ran no tests. The full gate ran separately.

## Threat Register

| ID | Plans | Category | Component | Severity | Disposition | Status | Evidence |
|---|---|---|---|---|---|---|---|
| T-13-01 | 13-01 | Tampering | control bytes in names printed by `status::report::human` | medium | mitigate | CLOSED | src/status/report.rs; status_quotes_control_bytes_in_a_remote_name |
| T-13-02 | 13-01 | Spoofing | replace refs changing what status reads | high | mitigate | CLOSED | object_settings in src/git/spawn.rs; status_git_children_run_with_replace_refs_off |
| T-13-03 | 13-01 | Tampering | a read-only command that writes or fetches | high | mitigate | CLOSED | GIT_NO_LAZY_FETCH on every child of both commands (src/git/spawn.rs:452-460); status_and_doctor_fetch_nothing_in_a_partial_clone, status_and_doctor_git_children_have_lazy_fetching_off. Open at first audit, closed by 223e06b |
| T-13-04 | 13-01 | Repudiation | a count from an incomplete or rewritten history read as the full one | medium | mitigate | CLOSED | history marker; status_marks_shallow_and_grafted_history |
| T-13-SC | 13-01, 02, 03, 04, 05, 06, 07, 08, 09, 10, 12, 13 | Tampering | cargo dependencies | high | mitigate | CLOSED | Cargo.toml, Cargo.lock and deny.toml unchanged |
| T-13-05 | 13-02 | Elevation of privilege | an unsupported Git running repository commands | high | mitigate | CLOSED | ensure_version; requirements_are_monotonic, git_compatibility_refuses_before_effects |
| T-13-06 | 13-02 | Spoofing | a version string crafted to parse as newer | low | accept | CLOSED | accepted, see below |
| T-13-07 | 13-03 | Information disclosure | a foreign hook record's value, which may hold a secret | high | mitigate | CLOSED | hook types hold no value; doctor_reports_hook_registration |
| T-13-08 | 13-03 | Denial of service | a diagnostic that takes the config lock | medium | mitigate | CLOSED | hooks_classify_without_locking |
| T-13-09 | 13-04 | Repudiation | a hidden broken record reported as "not cut" | high | mitigate | CLOSED | every_broken_record_fails_the_read |
| T-13-10 | 13-04 | Tampering | a symlink or odd name under `refs/wsx/cut` | medium | mitigate | CLOSED | a_leftover_lock_file_is_no_record, status_refuses_a_symlinked_cut_record_directory |
| T-13-11 | 13-04 | Elevation of privilege | the moved read weakening the commit guard | high | mitigate | CLOSED | pre_commit_refuses_personal_paths_on_shared_and_cut_branches |
| T-13-12 | 13-05 | Tampering | patches of one range used to judge a branch of another | high | mitigate | CLOSED | sharing_gives_each_branch_its_own_verdict |
| T-13-13 | 13-06 | Repudiation | a broken record reported as "not cut" | high | mitigate | CLOSED | status_refuses_each_broken_cut_record, status_refuses_a_branch_ref_it_cannot_read |
| T-13-14 | 13-06 | Tampering | control bytes in a worktree path, branch or recorded source | medium | mitigate | CLOSED | status_quotes_control_bytes_in_a_path_and_a_source |
| T-13-15 | 13-06 | Denial of service | a child started in a worktree directory that is gone | medium | mitigate | CLOSED | status_lists_every_worktree, status_reports_a_worktree_it_may_not_read |
| T-13-16 | 13-07 | Tampering | a kept read losing coverage with the deleted tests | low | mitigate | CLOSED | kept tests in src/git/reads.rs; 13-07-SUMMARY.md |
| T-13-17 | 13-08 | Repudiation | a verdict guessed from incomplete history or a failed check | high | mitigate | CLOSED | status_landed_agrees_with_rm, status_in_a_shallow_repo |
| T-13-18 | 13-08 | Denial of service | one branch whose check never ends | medium | mitigate | CLOSED | a_timed_out_check_marks_only_its_branch |
| T-13-19 | 13-09 | Elevation of privilege | an unsupported Git running repository commands under doctor or status | high | mitigate | CLOSED | doctor_separates_the_git_diagnoses |
| T-13-23 | 13-10 | Elevation of privilege | a crafted remote name running as shell in the pasted `fix` | high | mitigate | CLOSED | the_fetch_command_quotes_the_remote, the_printed_steps_resolve_a_hook_conflict; the residual of issue #140 is fixed in 7890d96 and bdaaa76 (D-36) |
| T-13-24 | 13-11 | Information disclosure | real paths, branch names or remotes pasted from a working repository into docs | medium | mitigate | CLOSED | docs/status.md uses neutral names |
| T-13-25 | 13-12 | Repudiation | malformed or truncated output read as "level" | medium | mitigate | CLOSED | left_right_counts_round_trip |
| T-13-26 | 13-12 | Spoofing | a replace ref or a lazy fetch changing the count | high | mitigate | CLOSED | ahead_behind_counts_ignore_a_replace_ref |
| T-13-20 | 13-13 | Information disclosure | a foreign hook record's value in output | high | mitigate | CLOSED | doctor_reports_hook_registration |
| T-13-21 | 13-13 | Repudiation | a partial run read as healthy | high | mitigate | CLOSED | a_skipped_check_never_reads_as_healthy |
| T-13-22 | 13-13 | Tampering | control bytes in the version text, a key, an origin or a path | medium | mitigate | CLOSED | the_outputs_follow_the_report |
| T-13-27 | 13-11 | Repudiation | doctor saying healthy while git skips a wsx hook because its event is turned off (`hook_event_disabled`) | high | mitigate | CLOSED | D-33, b850f5f: `hook_events_off` in src/git/config.rs; an_event_is_off_as_git_resolves_it, event_values_are_judged_as_git_judges_them, an_event_is_called_off_only_from_the_floor |
| T-13-28 | 13-11 | Repudiation | the event read in a bare repository missing a value given through git's environment for one command | high | mitigate | CLOSED | D-37, d1c6b45: `command_config` in src/git/spawn.rs gives the event read `GIT_CONFIG_PARAMETERS` and `GIT_CONFIG_COUNT` only; a_bare_repository_reads_a_one_command_event_value, doctor_reads_a_one_command_event_value_in_a_bare_repository |
| T-13-29 | 13-11 | Elevation of privilege | a step by hand printed as a `#` line, which interactive zsh runs, with a crafted origin on it | high | mitigate | CLOSED | D-38, b31f3dd, afd411d: `ConflictSteps` in src/doctor/report.rs; only commands are indented, a record's line included; no_line_is_a_comment_and_the_block_holds_only_commands, hook_conflict_steps_by_hand_come_first, the_printed_steps_resolve_a_hook_conflict. Residual, seen by the verifier: the whole output pasted into zsh, sentences included, still runs shell syntax from a crafted origin; D-40 accepts it, and only command lines are for pasting |
| T-13-30 | 13-11 | Tampering | a command with a `<placeholder>` pasted unfilled, which a shell reads as redirections | low | accept | CLOSED | accepted, see below; documented in 84de829 |
| T-13-31 | 13-11 | Elevation of privilege | the landed check's re-merge running a merge driver, filter or monitor the user or the branch configured, or writing in the repository | high | mitigate | CLOSED | ER-01, ER-11, 307206e: scratch git dir in src/git/remerge.rs; no_configured_driver_runs_and_its_path_counts, no_configured_filter_runs, a_branch_with_a_merge_is_judged_with_nothing_run_and_nothing_written. Refined by RR-02, D-46, 6d2cf2f: in a partial clone rm, not status, first has git fetch the missing objects into the repository; no ref moves and no driver runs; since da8ff5f with the limit of sync's fetch and its error told (TR-04). A `TMPDIR` inside the repository puts the scratch git dir there, which docs/status.md says |
| T-13-32 | 13-11 | Repudiation | a re-merge that failed with exit 0, or that does not show what the merge itself changed, read as landed, so rm removes unlanded work | high | mitigate | CLOSED | ER-02, 307206e: `run_reporting_errors` in src/git/spawn.rs and `named_paths`; a_child_that_could_not_do_its_work_gives_no_answer, an_unwritable_object_directory_makes_no_branch_landed. Not closed by 307206e alone: a resolution equal to the stand-in driver's text "wsx" was still read as landed (RR-01). Nor by e92904b, where that text is the judged merge's id: a file both sides renamed and a submodule left at the first parent's commit still got past it (TR-01, TR-02). Closed since b1ab6ed, D-48: `both_changed` in src/git/remerge.rs counts them by the trees; a_merge_result_git_does_not_show_is_not_landed, a_path_both_parents_changed_counts_whatever_the_merge_holds, a_resolution_like_the_stand_ins_text_is_not_landed. TR-03 (issue #146), unlanded work read as landed by patch-id, is another cause and open |
| T-13-33 | 13-11 | Repudiation | doctor saying healthy where `WSX_SKIP=1` turns the push guard off | medium | mitigate | CLOSED | D-43, c24d62f: `guard_bypassed` in src/cli/mod.rs, shared with pre-push; doctor_reports_a_push_guard_turned_off_by_wsx_skip |
| T-13-34 | 13-11 | Spoofing | bidirectional or invisible format characters in relayed text changing how a line reads in the terminal | medium | mitigate | CLOSED | ER-14, 41a1bfe: `is_format` in src/git/quote.rs; format_characters_are_escaped, escaped_text_is_inert_and_stays_as_it_is, a_relayed_line_is_never_indented. JSON carries the raw text |

## Accepted Risks

| ID | Risk | Reason | Accepted |
|---|---|---|---|
| T-13-06 | A Git binary can report a false version | Whoever controls PATH controls the binary. The text is only parsed and shown | [auto] In 13-02-PLAN.md by Claude, 2026-12-24; not reviewed by the operator |
| T-13-30 | `git remote set-head <remote> --auto`, pasted as printed, reads from a file named `remote` and writes to one named `--auto`. With no file named `remote` in the directory, `sh` and zsh stop there: git does not run and nothing is written. With one, `git remote set-head` runs with no arguments and its output goes into a file `--auto`, which is made if it is not there and emptied first if it is | The placeholder stands where a name has no safe form or is not known; the name itself is never in the command. docs/init.md, guard.md, status.md and sync.md say to fill it in first | Operator decision D-40, 2026-12-25 (issue #143) |

## Known limits

- In a partial clone, a local object that is really lost also reads as `missing_objects`. The verdict is null with a reason, never a wrong answer.
- A sentence that names a branch, a remote or a path can hold live shell syntax from the name; only command lines are meant to be pasted, and a command with a `<placeholder>` only once filled in. The four command docs state this (issue #143, D-40, 84de829).
- In a treeless clone `wsx check`, `wsx status` and `wsx doctor` refuse with `partial_clone_trees_missing`, exit 6, when a tree they read is not there, the integration tip's after a plain `git fetch` or the workspace tip's own, and name the git command that fetches the trees; they fetch nothing themselves (issue #142, D-39, 0bc0510, bfe5314). When `.wsx.conf` itself is left out the error is still `manifest_unreadable`, with no command.
- In a bare repository doctor does not see a hook record (`hook.wsx-pre-*`) given through git's environment for one command; the two event keys it does see (D-37).

Resolved after the audit, by operator decisions of 2026-12-25: doctor reports a disabled `hook.pre-commit` or `hook.pre-push` event as a problem (WR-01, D-33, b850f5f), and no suggested command holds a name git reads as an option (issue #140, D-36). The verifier checked both by running the binary; the threat register was not re-audited for these changes. T-13-27 to T-13-30 were added with the fourth fix round (D-37 to D-41) by the agent that made the fixes, which ran the named tests; no independent audit has read them.

T-13-31 to T-13-34 were added with the external review round (#144, #145; D-43, D-44) by the agent that made the fixes, Claude Opus 5.6, which ran the named tests; no independent audit has read them. The second external review found T-13-32 open (RR-01); the same agent corrected T-13-31 and T-13-32 with the second round, and again with the third, which found T-13-32 still open (TR-01). T-13-SC was read before that round: Cargo.toml now turns on the `fs` feature of rustix, with Cargo.lock unchanged and `scripts/check.sh deps` clean.

## Security Audit 2026-12-25

| Metric | Count |
|---|---|
| Threats found | 31 |
| Closed | 31 |
| Open | 0 |
