# Exit codes

Every wsx command exits with one of seven codes. A code names a class of outcome, not a
particular error, and means the same thing for every command, so a caller can tell "found
problems" from "could not run" from "fix your setup" by the code alone. The error's kind names
the particular error within its class; with `--json` it is the `error.kind` field.

For pre-commit, pre-push and install-hooks, what each refusal means and how to get past it is in
[guard.md](guard.md).
For sync, what each refusal means and how to get past it is in [sync.md](sync.md).
For init, what each refusal means and how to get past it is in [init.md](init.md).
For new, update, land and rm, what each refusal means and how to get past it is in
[worktree.md](worktree.md).
For status and doctor, what each field, problem and skipped check means is in
[status.md](status.md).

## Classes

| Code | Class | Meaning |
|------|-------|---------|
| 0 | success | The command ran; for `check`, no problems; for `wsx status`, the repository was reported, whatever the report says, divergence included (`wsx check` is the command whose exit code judges the repository); for `wsx doctor`, no problem and no skipped check; for pre-commit, the commit may go on (outcome `allowed`, including a detached HEAD); for install-hooks, the registration is in the asked state (installed, already installed, uninstalled or not installed); for init, outcome `ready`, `keys_missing`, `applied`, `keys_completed` or `already_initialized`; for pre-push, no personal path, or the repository is not configured; for sync, merged or already up to date; for new, update, land and rm, the outcomes their schemas list for exit 0 (created, attached or existing; merged, fast-forwarded or up to date; merged or up to date; removed or record removed) |
| 1 | problems | The command ran and found problems (`check`: divergence, stale declaration, hook mode; `wsx doctor`: any problem it finds, a missing base ref included, or any check it had to skip; pre-commit: a direct commit on a protected branch (outcome `protected_branch`) or a staged personal path on a branch that must not carry one (outcome `personal_paths`); install-hooks: outcome `refused` with `refusal.kind` `conflict` (records under the reserved hook names) or `locked` (the config lock exists); init: outcome `not_ready` (unclassified paths, invalid declarations or a conflicting key) or `refused` with a `refusal.kind`; pre-push: a personal path in a pushed ref; sync, new, update, land and rm: a refusal or a conflict, whose kind is the JSON payload's refusal.kind (exit 1 carries no error key)) |
| 2 | usage | Arguments the command line does not accept |
| 3 | not_configured | The command needs a workspace branch and none is configured or inferable; pre-push never exits 3: an unconfigured repository passes (0) and a run outside any repository fails closed (6); pre-commit exits 3 outside any repository; install-hooks exits 6 there, because its first repository read is a git child |
| 4 | invalid_config | Invalid configuration: `wsx.*` keys, the manifest, a missing remote or base ref, an empty integration chain, a workspace branch that is also the integration branch, a workspace branch the commit guard protects |
| 5 | refused | Repository refused: an unsupported state wsx will not read (reftable, the object-store, relative-repo and implicit-worktree environment refusals, a stale worktree, a workspace branch checked out in more than one worktree, a refs namespace, replace refs; for pre-push and sync, grafts or a shallow history; for sync, a symbolic workspace branch, record or local integration branch, or a kept record blocking the record's name; for pre-commit, a base remote's cached HEAD that names no branch of that remote, a HEAD that names no local branch, or a cut record it cannot read; for status, any cut record it cannot read) |
| 6 | git_failed | Git failed: a git child failed, timed out or gave empty or bad output, an object is missing, or gix or the operating system failed |

## Kinds

| Kind | Class |
|------|-------|
| `usage` | usage |
| `not_a_repo` | not_configured |
| `workspace_candidates` | not_configured |
| `not_configured` | not_configured |
| `key_repeated` | invalid_config |
| `key_empty` | invalid_config |
| `not_a_branch_name` | invalid_config |
| `protected_branches_invalid` | invalid_config |
| `no_such_remote` | invalid_config |
| `base_ref_missing` | invalid_config |
| `no_integration_branch` | invalid_config |
| `integration_ref_symbolic` | invalid_config |
| `workspace_branch_missing` | invalid_config |
| `workspace_is_integration` | invalid_config |
| `workspace_protected` | invalid_config |
| `workspace_may_be_default` | invalid_config |
| `manifest_missing` | invalid_config |
| `manifest_not_a_blob` | invalid_config |
| `manifest_invalid` | invalid_config |
| `worktree_dir_invalid` | invalid_config |
| `no_base_remote` | invalid_config |
| `manifest_unreadable` | the class of the read that failed: refused for a replace-ref refusal, else git_failed |
| `foreign_owner` | refused |
| `reftable` | refused |
| `relative_repo_env` | refused |
| `object_store_env` | refused |
| `refs_namespace` | refused |
| `implicit_work_tree` | refused |
| `stale_worktree` | refused |
| `checked_out_twice` | refused |
| `symbolic_ref` | refused |
| `record_blocked` | refused |
| `remote_default_invalid` | refused |
| `head_not_a_branch` | refused |
| `cut_record_invalid` | refused |
| `replace_refs_present` | refused |
| `replace_base_set` | refused |
| `replace_refs_unreadable` | refused |
| `grafts_present` | refused |
| `shallow_repository` | refused |
| `git_too_old` | git_failed |
| `git_failed` | git_failed |
| `git_timed_out` | git_failed |
| `open_timed_out` | git_failed |
| `git_empty_output` | git_failed |
| `git_bad_output` | git_failed |
| `io` | git_failed |
| `gix` | git_failed |
| `object_missing` | git_failed |
| `push_input_invalid` | git_failed |
| `pushed_not_a_commit` | git_failed |
| `remote_object_missing` | git_failed |
| `partial_clone_trees_missing` | git_failed |
| `merge_not_aborted` | git_failed |
| `worktree_state_unreadable` | git_failed |
| `merge_unverified` | git_failed |
| `worktree_changed` | git_failed |
| `record_not_written` | git_failed |
| `merge_timed_out` | git_failed |

`wsx doctor` does not fail with `base_ref_missing` or `no_integration_branch`. It reports the missing
ref as a problem of kind `base_ref_missing` and exits 1. It reports an old Git the same way, where
every other Git-backed command fails with `git_too_old`. Every other kind ends doctor with the exit
code above.

A replace-ref refusal keeps its own kind and class 5 wherever it is reported, including when it
leaves a repository not configured. A new error kind gets its row here in the same commit as the
variant that introduces it.
