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

Handled in e92904b to 554d20b, one row per finding in 13-REVIEW-DISPOSITION.md, "Second external review round".

## Third review: the fixes of the second

Reviewed commit: b103152, the diff ae6ca26..b103152. Date: 2026-12-28. Lens: challenge.

| Lane | Model | Result |
|---|---|---|
| claude | Claude Fable 5.2, medium | returned (same model family as the author): no blocker |
| codex | GPT-6.3 Astra, medium | returned: three blockers claimed |
| agy | Gemini 4 Neon, high | DROPPED: account quota reached (429) |

The driving session's own runs confirmed RR-01, RR-03, RR-04 and RR-07 as fixed. TR-01 to TR-03 were run on b103152 and on d943f96, the code before the fix rounds: both give the same verdicts, so none is a regression.

| ID | Severity | Finding | Lane | Check |
|---|---|---|---|---|
| TR-01 | blocker | Both parents rename one file to different names, and the old name has a custom merge driver. git asks for the driver by the old name, which wsx never looks up, so a hand-made resolution can read as "landed (merge)" and rm removes the branch | codex; claude has a directory-rename form of it | reproduced |
| TR-02 | warning (claimed as blocker) | A submodule both parents moved is not counted when the merge keeps the first parent's commit, against D-47 and docs/worktree.md. In the run the verdict was "landed (squash)", since the branch's net change had landed and was then replaced, so no unlanded work was lost | codex | reproduced, lower severity |
| TR-03 | older, blocker | One commit on the integration branch vouches for several commits of the branch with the same patch: the same edit in two alike places of a file, only one of them landed, reads as "landed (commits)" and rm removes the branch (src/worktree/landed.rs). From Phase 8 | codex | reproduced |
| TR-04 | warning | In a partial clone, rm's fetch of missing blobs runs under the 10 s limit of a git child and a timeout is dropped, so rm fails for a large merge and the fetch may go on after wsx has ended | claude | traced in source |
| TR-05 | warning | Status can print an annotated tag's id as a worktree's tip and the commit's id for the same branch elsewhere | codex | traced in source |
| TR-06 | minor | The walk over merge bases skips a pair when a later base is already known, so some blobs may not be fetched; rm then fails | claude | traced in source |
| TR-07 | minor | Init's advice: a worktree directory that was only moved is called gone and to be pruned, a rebase or bisect that holds the branch is not named, and this repository's own worktree can be called "not that worktree" | claude | traced in source |
| TR-08 | minor | Tests: the case for the driver's text holds an id the driver never writes; the local integration branch in status's agreement check is not guarded | claude, codex | source read |

Accepted: a `TMPDIR` that points into the repository makes status write its scratch directory there. The user chose the place; docs/status.md is to say so.

## Status of the third review

TR-01, TR-02 and TR-04 to TR-08 handled in b1ab6ed to 4388547, see 13-REVIEW-DISPOSITION.md, "Third external review round". TR-03 is issue #146 and waits for the operator.

## Fourth review: the fixes of the third

Reviewed commit: f19cb56, the diff c328e35..f19cb56. Date: 2026-12-28. Lens: challenge.

| Lane | Model | Result |
|---|---|---|
| claude | Claude Fable 5.2, medium | returned (same model family as the author): no blocker in the change, one in older code |
| codex | GPT-6.3 Astra, medium | returned: two blockers claimed |
| agy | Gemini 4 Neon, high | DROPPED: account quota reached (429) |

The driving session's own run confirmed TR-01 as fixed.

Severity here takes into account that `wsx rm` refuses a branch the workspace branch does not contain, so a wrong "landed" removes a branch whose commits are still on the workspace branch.

| ID | Severity | Finding | Lane | Check |
|---|---|---|---|---|
| FR-01 | older, high | With `submodule.<name>.ignore = all` the landed check does not see a submodule change: status says "no changes of its own" and rm removes the branch. The new rule for submodules has the same gap. From Phase 8 (src/git/patches.rs, src/git/remerge.rs) | claude | reproduced |
| FR-02 | high | Init's advice for a deleted worktree is `git worktree prune`, which also drops the records, index included, of any other worktree that was only moved. `git worktree remove <path>` drops just the one | codex | reproduced, the alternative too |
| FR-03 | not confirmed | An update merge hides a rename resolution (claimed as blocker) | codex | run as described: "not landed", rm refuses |
| FR-04 | minor | A binary file or symlink both sides changed is not counted when the merge keeps the first parent's version. As in TR-02 the net change had landed | claude | reproduced for a binary file |
| FR-05 | minor | With `GIT_DIR` and `GIT_WORK_TREE` exported in the shell, the pasted `git -C <worktree> merge` acts on the caller's worktree | codex | source read |
| FR-06 | minor | A failed fetch hides a later error of another kind; a worktree without its `.git` file is called missing | claude | source read |
| FR-07 | minor | Tests: nothing pins the 120 s limit or the prompt suppression where rm uses them | claude, codex | source read |
| FR-08 | minor | The disposition words the limit for rebase landings too narrowly; docs/worktree.md is right | claude | source read |

## Status of the fourth review

Handled in 9ce63e6 and deb6b5d with #146, see 13-REVIEW-DISPOSITION.md, "Fourth external review round".

## Fifth review: the fixes of the fourth, #146 and #147

Reviewed commit: 2b5e9f1, the diff 3d6feab..deb6b5d. Date: 2026-12-28. Lens: challenge.

| Lane | Model | Result |
|---|---|---|
| claude | Claude Fable 5.2, medium | returned (same model family as the author), read only |
| codex | GPT-6.3 Astra, medium | returned |
| agy | Gemini 4 Neon, high | returned |

"Reproduced" means a test of the driving session failed on 2b5e9f1, or the lane's own run where that is said.

| ID | Severity | Finding | Lane | Check |
|---|---|---|---|---|
| VR-01 | blocker | The squash step still takes a commit the branch holds itself: a change made, taken back, merged and made again reads as "landed (squash)" and rm removes the branch. Needs two merge bases, no alike places | codex, agy; claude suspected it | reproduced |
| VR-02 | blocker | A commit with nothing to judge, personal or empty, makes `git patch-id` print nothing and the check exit 6. From 307206e, in this phase | agy | reproduced |
| VR-03 | high | A commit that landed by a rebase and by a merge as well leaves a copy that vouches for another alike commit | claude | reproduced |
| VR-04 | warning | A patch that `git patch-id` gives no id for is dropped, so the rest can read as landed. Only with a git that fails that way | codex | reproduced with a stand-in git |
| VR-05 | warning (claimed as blocker) | `git worktree remove` drops the index of the deleted worktree, the last list of what was staged there. `prune` did too | codex | reproduced by the lane |
| VR-06 | warning | The text for a worktree without `.git` is also given for another directory at that path, where the repair writes a `.git` file; a plain file there is called missing, and `remove` fails | claude, codex, agy | reproduced |
| VR-07 | warning | `git worktree repair` also writes into a directory made at the old path of another, moved worktree | codex | reproduced by the lane |
| VR-08 | warning | A rebase that drops one of two alike commits leaves one copy, so the branch reads as not landed after a later edit; so can a copy taken in through an update when two merge bases cross | codex, claude | reproduced by the lane; the second suspected |
| VR-09 | minor | When the look for the missing object fails, the fetch's error hides another | claude, codex, agy | reproduced |
| VR-10 | older, warning | Other children of the landed check may fetch in a partial clone with the user's prompt setting | agy | reproduced by the lane |
| VR-11 | minor | Tests: no control that the fetch failed or that the prompt setting arrives; the submodule flag is untested where it changes nothing | claude, agy | source read |
| VR-12 | minor | With `--separate-git-dir` and the main worktree's `.git` gone, init's repair does nothing | agy | reproduced by the lane |

## Status of the fifth review

Handled in 315af8c and 574fa44, see 13-REVIEW-DISPOSITION.md, "Fifth external review round".

## Sixth review: the fixes of the fifth

Reviewed commit: f8dc1aa, the diff 2b5e9f1..574fa44. Date: 2026-12-28. Lens: challenge.

| Lane | Model | Result |
|---|---|---|
| claude | Claude Fable 5.2, medium | returned (same model family as the author), read only |
| codex | GPT-6.3 Astra, medium | returned |
| agy | Gemini 4 Neon, high | returned |

| ID | Severity | Finding | Lane | Check |
|---|---|---|---|---|
| WR-01 | blocker | A change that landed as a copy, was reverted on the integration branch, taken back on the branch and made again reads as "landed (squash)" | claude, codex, agy | reproduced |
| WR-02 | limit | The same in the commits step, when the copy was a squash of two commits whose sum is the later commit's patch, beside another rebased commit | agy | reproduced by the lane |
| WR-03 | warning | The text for something else at a locked worktree's path leaves out `git worktree unlock`, so `remove` fails | claude, codex, agy | reproduced |
| WR-04 | warning | A worktree directory that may not be read, or a link to itself, makes init exit 6. From 574fa44 | agy | reproduced with the link |
| WR-05 | minor | A `git patch-id` that names one commit twice counts as two copies | codex | reproduced by the lane with a stand-in git |
| WR-06 | minor | Any id in an error that is not here lets the fetch's error replace it | codex | reproduced by the lane with a stand-in git |
| WR-07 | minor | A merged branch with a later personal commit reads as "commits" | claude | pinned by a test |
| WR-08 | minor | No test asks for a batch without any patch; the docs overstate when copies are needed | codex | source read |

## Status of the sixth review

Handled in 7466ac3 and 9985739, see 13-REVIEW-DISPOSITION.md, "Sixth external review round". No lane has
reviewed those two commits.

### D-49 follow-up, first review of the proposed counting rule

Claude Fable 5.2 at medium effort reviewed the six-file patch from the parent
of `574fa44` through the first D-49 revision. Patch SHA-256
`92bf5ef0a630ad6f894b38af3822e389e94255605faec1dcdbe74280cd71a031`.
The DeepSeek Flash high-effort lane through the configured LiteLLM connection
hit its output limit on both attempts and returned no review.

Claude found that one integration copy could satisfy both an earlier commit
with the combined patch and a separate later commit reaching the final state.
A disposable repository reproduced `landed (squash)` and `wsx rm` exit 0
after the content control passed. The first revision took the maximum of the
two counts. The revised rule counts the union of the qualifying commits and
includes a regression for the separate-commit case. The review predates that
revision. The other history Claude proposed, involving a workspace change on
a shared path during an update merge, is unverified.

### D-49 follow-up, review of the distinct-copy revision

Claude Fable 5.2 at medium effort reviewed patch SHA-256
`1486ebdbf656605eeccc0ed1fc7c4a53ef590ff6110a7519ddc21478989320cb`.
Claude confirmed the distinct-copy arithmetic and identified another history:
a workspace edit on a shared path brought in via `wsx update` hides an earlier
arrival at the same patch. This reproduced with the normal CLI, including
`wsx status` reporting squash and `wsx rm` removing the disposable worktree.
The latest revision compares across the workspace bases in effect at each
commit. Both CLI reproductions now report `not_landed` and refuse removal.
The deliberate merge using the ours strategy also reproduced and is tracked in #151.
It is outside the agreed Phase 13 gate for ordinary workflows.

DeepSeek Flash was sent this revision at high effort through LiteLLM. It
returned only tool-call markup on its first attempt and reached its output
limit on its retry. Neither response constitutes a completed review.

### D-49 follow-up, review of the historical-base revision

Claude Fable 5.2 (medium) and Gemini 4 Neon via Agy (high) completed reviews of
the approved six-file patch, SHA-256
`8c43071b53a8dcbf48b6cfecf7ef22663368c4da4712f231bfb335951a2d6856`.
The operator replaced the deferred DeepSeek lane with Agy before dispatch.

Both reviewers identified a false refusal after a branch temporarily changes
an unrelated line of a file, reverts that edit, and lands as one squash. This
reproduced through `wsx status` and unforced `wsx rm` after a later integration
edit. The verdict was `not_landed`, removal exited 1, and the worktree remained.
Omitting only the temporary edit and revert gave `squash` and successful
removal. [auto] Track the safe refusal in #153 because the operator's D-49
stopping rule reopens Phase 13 for false landed verdicts and work loss.

The proposed nearby-context, absorbed-sibling-change, and clean-update false
landing histories did not reproduce in the disposable CLI fixtures. The first
fixture verified that the context edit was present after update. The other two
verified an update merge and used separate files for independent changes.
All three reported `not_landed` and refused removal with the worktree present.
This evidence is limited to those histories. Agy's init advice and error
classification observations remain unverified.

The pinned container exited 0 with 2,176 tests passed and 27 skipped. The
first host gate exited 100 with 2,167 passed, 9 failed, and 27 skipped. It
already had eight failures when the recursive Cargo version-probe child was
terminated to let nextest finish. A focused rerun under `buildq run` with
pinned Cargo first on PATH passed all 25 gate-control tests (#43 in
`denniyahhco/agent-hooks`). The remaining two failures shared the same Git
assertion. A bare Git-only control confirmed that a valueless
`hook.pre-push.enabled` after `enabled = false` fails with exit 128 on Git
2.56.1 and enables the hook with exit 0 on Git 2.98.0 (#154). A configured
disposable repository confirmed that `wsx doctor` nonetheless emits
`hook_event_disabled` on Git 2.98.0. The full host rerun with pinned Git and
Cargo first on PATH exited 100 with 2,174 passed, 2 failed, and 27 skipped.
Both remaining failures trace to the same hook assertion: the scrubbed
fixture sets `PATH=/usr/local/bin:/usr/bin:/bin` and still runs system Git
2.98.0. All gate-control tests passed. The six-file review digest still
matches the patch tested by the gates.

### Git hook compatibility follow-up (#154)

Claude Fable 5.2 and Gemini 4 Neon completed review of the first #154 patch
(`ca5bf44f70a2a2bab9eae9e3489de6630aebf1c4532642f26fa5da081d96e347`).
Both pointed out that the hook listing can return an empty-list diagnostic and
that exit 128 by itself does not identify a valueless event. A bare-repository
control with user and system configuration disabled reproduced exit 1 with no
registered hooks on Git 2.98.0 and the missing-value error with exit 128 on
Git 2.56.1. The revision handles the empty-list diagnostic, checks the
missing-value diagnostic before preserving the previous record, and avoids
repeating the probe for the same event. The regression covers the bare
repository with and without a registered hook. Final gates and review of this
revision remain pending.

Claude and Agy completed the revised review
(`a341b4ce832da30b68cf7f7947ad4919ccda46649a67191d4e906d526c689b44`).
Their live-configuration finding reproduced with the reviewed binary in a
disposable configured repository. The tracked `pre-push` event had explicit
false followed by a valueless record in all cases. Changing an unrelated
`hook.commit-msg.enabled = true` to a valueless entry made Git 2.56.1 fail
on that earlier entry and doctor exit 6 (`git_failed`) instead of returning
its normal report with exit 1. Git 2.98.0 accepted both forms. Changing an
unrelated `hook.extra.command = :` to a valueless entry made Git reject it
on both versions and made doctor exit 6. Restoring the unrelated value
restored the normal doctor report. The revised full host and pinned image
gates also stopped in Clippy on an unnecessary borrow in the test fixture.

The isolated-probe patch fixes that lint and uses a private Git directory
with a single inert hook registration. In the same malformed-command CLI
fixture, Git's live `hook list` still exited 128 on both versions. Doctor
returned its normal report with exit 1 on both: Git 2.56.1 retained the
previous explicit disable diagnostic, and Git 2.98.0 did not report the
event disabled. The focused hook regression and Clippy passed on the
host. The operator approved the two-file patch
`bcc98e3c905fc2286173466f1e2fdf0f20f9369285bb616f543237695b3bd665`
for Claude and Agy, and both reviews were dispatched.

Both reviewers completed the isolated-probe review with exit 0. Their
inspection matched the disposable CLI control for Git 2.56.1 and 2.98.0,
and they found no demonstrated change to remerge behavior. Source inspection
confirmed that Git children clear the inherited environment before applying
the supplied snapshot. Both reviewers noted that a needed probe requires
writable scratch space and recognizes controlled Git output shapes. Custom
Git launcher environments and the minimum Git version remain outside the
two verified CLI controls. The Git version matrix is tracked in Phase 14.
The full host and pinned-container gates for the reviewed patch each exited 0
with 2,176 tests passed and 27 skipped. The focused ordering property passed
separately on the host. The two-file diff still matched the review digest
after both gates exited.
