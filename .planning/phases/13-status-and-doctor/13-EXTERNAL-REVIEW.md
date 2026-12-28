# Phase 13 external review

Reviewed commit: 6efa79b, code, tests and docs against origin/develop (f882f01). Date: 2026-12-27.
Lens: challenge. Each lane read a `git archive` snapshot and changed no tracked file in it.

| Lane | Model | Result |
|---|---|---|
| claude | Claude Fable 5.2, medium | returned (same model family as the author) |
| codex | GPT-6.3 Astra, medium | returned |
| agy | Gemini 4 Neon, high | returned |

## Findings

Severity is the driving session's, after checking. "Reproduced" means run against a real repository with the wsx debug build of this commit and git 2.56.1.

| ID | Severity | Finding | Lane | Check |
|---|---|---|---|---|
| ER-01 | blocker | `wsx status` runs a merge driver the user configured: its landed check runs `git diff-tree --remerge-diff`, and git runs `merge.<name>.driver` for it. Breaks the read-only promise (src/git/patches.rs, `remerge_paths`) | codex | reproduced through `wsx status` |
| ER-02 | blocker | When `.git/objects` cannot be written, that same git child prints an error, exits 0 and lists nothing, so unlanded merge edits read as landed. `status` says "landed (content)"; `wsx rm` removes the branch without `--force`. The commits stay on the workspace branch | agy | reproduced for both commands |
| ER-03 | blocker | `hook.pre-push.enabled=0b0` turns the hook off in git 2.56.1, and `wsx doctor` says healthy, exit 0: `config_bool` knows no binary numbers (src/git/config.rs) | codex | reproduced |
| ER-04 | warning | The printed treeless repair, `git ls-tree -r -t <ref>`, reads only the current directory's part of the tree, so from a subdirectory it repairs nothing. It needs `--full-tree` | codex | git behaviour reproduced |
| ER-05 | warning | `trees_missing` always names the integration ref, also when the missing tree is the workspace branch's (src/check/mod.rs) | codex, agy | traced in source |
| ER-06 | warning | `wsx doctor` says healthy with `WSX_SKIP=1` in its environment, where every push skips the guard | claude | reproduced |
| ER-07 | warning | A FIFO in place of a worktree's `BISECT_START` or rebase `head-name` hangs `wsx status` with no limit (src/git/worktrees.rs, `read_line`) | codex | reproduced for `BISECT_START` |
| ER-08 | warning | Status reports a cut's source as moved when its branch ref holds a well-formed id of a missing object | codex | traced in source |
| ER-09 | warning | `history.grafted` can disagree with the ahead and behind counts: wsx reads GIT_GRAFT_FILE itself, and git children in a bare repository do not get it | agy | not checked here |
| ER-10 | warning | A hook record that comes from another worktree's included `config.worktree` gets a `git config --worktree` fix that fails (`is_worktree_file`) | agy | not checked here |
| ER-11 | warning | A re-merge stopped by the time limit may leave git's temporary object directory behind | claude | suspected |
| ER-12 | minor | `wsx new` prints `wsx rm <branch>` and `rmdir <path>` with no indent, against the documented rule; its property test skips them for that reason | agy | source read; the round for #143 had seen the first |
| ER-13 | minor | Warnings of cut and init escape an error's text twice, which would break a command of wsx's own in it | claude | suspected |
| ER-14 | minor | Bidirectional format characters in relayed text reach the terminal | claude | traced in source |
| ER-15 | minor | No status test asserts "nothing written" on a branch that has a merge, the one path that writes | claude | ER-01 and ER-02 passed the suite |
| ER-16 | minor | Init's property test builds the quoted suggestion itself, so it does not test the code that does | codex | reported, not mutated |
| ER-17 | minor | A commit made during the run can give one status report two tips for the workspace branch | claude | suspected |
| ER-18 | older, warning | In a `blob:none` clone, `check` and `doctor` miss a stale `only` declaration when the blob is not local (`carried_only_paths`) | agy | reproduced for `check` in a bare clone |
| ER-19 | older, warning | `wsx init` suggests `git merge origin/develop` without naming a worktree, so pasting it can merge into the branch that is checked out there | codex | reproduced |

ER-01 and ER-02 share one cause: the landed check trusts a git child that runs user code and reports a failure only on stderr. ER-02 for `rm` dates from Phase 8.

## Status of the first review

Handled in 307206e to cffa3c2, one row per finding in 13-REVIEW-DISPOSITION.md, "External review round".

## Second review: the fixes of the first

Reviewed commit: f0a0da1, the diff d943f96..f0a0da1. Date: 2026-12-28. Lens: challenge.

| Lane | Model | Result |
|---|---|---|
| claude | Claude Fable 5.2, medium | returned (same model family as the author) |
| codex | GPT-6.3 Astra, medium | returned |
| agy | Gemini 4 Neon, high | DROPPED: account quota reached (429) |

The driving session's own runs confirmed ER-01, ER-02, ER-03, ER-06, ER-07, ER-18 and ER-19 as fixed.

| ID | Severity | Finding | Lane | Check |
|---|---|---|---|---|
| RR-01 | blocker | The stand-in merge driver writes the fixed text `wsx`. A merge that resolves a custom-driver path to exactly that text is not seen as changed: status says "landed (merge)" and `wsx rm` removes the branch without `--force` (src/git/remerge.rs) | codex | reproduced |
| RR-02 | warning | In a partial clone `wsx rm` may still let git fetch, but the re-merge in the scratch repository cannot, so rm fails there where it worked before, with `--force` too. docs/worktree.md says rm never fetches | claude, codex | traced in source |
| RR-03 | warning | A `wsx.boolean` key in the user's configuration with no boolean value makes doctor exit 6 when it reads a hook event's value (src/git/config.rs) | codex | reproduced |
| RR-04 | warning | With a relative `TMPDIR`, status exits 6 and rm fails for a branch with a merge | claude | reproduced |
| RR-05 | warning | One quoted entry in `GIT_ALTERNATE_OBJECT_DIRECTORIES` leaves a relative one beside it unresolved for the scratch child | codex | traced in source |
| RR-06 | warning | Status accepts tips that disagree when two ref listings in a row are the same | codex | traced in source |
| RR-07 | warning | Init suggests `merge origin/develop`, which a local branch or tag of that name takes over | codex | reproduced; older than the round |
| RR-08 | warning | Init trusts any directory at a worktree's recorded path, also when another repository is there now | codex | traced in source |
| RR-09 | warning | A submodule both parents moved, which git fast-forwards in the checkout, conflicts in the scratch repository, so a landed branch can read as not landed | claude | git behaviour reproduced |
| RR-10 | minor | Tests: no case for `merge=binary` or `-merge`, a quoted object directory or copied rename settings; the format-character property checks fewer characters than the code escapes, and U+1D173 is escaped by neither | claude, codex | source read |
| RR-11 | minor | Init's "by hand" advice does not mention `git worktree prune` when the holder's directory is gone | claude | suspected |

Not taken up: zero-width joiners in names are shown escaped (display only, no command is changed), and init's preview JSON gives a null `next` with no reason (the schema allows null and `integration_merged` is false).

## Status of the second review

Open: RR-01 to RR-11 go into one more fix pass under issue #144.
