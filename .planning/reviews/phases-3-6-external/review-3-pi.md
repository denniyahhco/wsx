I read the phase-3 code as it stands now (`src/git/{mod,reads,repo,spawn}.rs`, current versions), checked gix 0.90's own source for what it actually honours, and ran git 2.56.1 on scratch repos in `/tmp` (removed afterwards). Nothing under the snapshot was modified.

## CONFIRMED

**1. `GIT_GRAFT_FILE` with a relative value is resolved against the wrong directory — `src/git/repo.rs:160` and `src/git/repo.rs:717-722`.**

`graft_file_in` turns the variable straight into a `PathBuf` and stats it, so the lookup is relative to **wsx's process cwd**. Git resolves the same value against the worktree root (git has already `chdir`'d there), and so do wsx's own git children, which `spawn.rs:238-247` starts with `current_dir(worktree)`. The doc comment at `repo.rs:719-722` asserts the opposite ("relative to the current directory, where git runs the hook and the guard its children").

Reproduction (3-commit repo, graft at the worktree root naming the middle commit):

```
$ git rev-list --count HEAD                       # 3
$ cd sub && GIT_GRAFT_FILE=relgraft git rev-list --count HEAD
2                                                 # git read root/relgraft
```

wsx from the same `sub` directory stats `sub/relgraft`, gets `NotFound`, returns `None` (`repo.rs:723-724`), and both graft refusals (`src/guard/mod.rs:214`, `src/sync/mod.rs:272`) are skipped for a repository where git is rewriting parents. The direction is fail-safe for the *range* (the range children override `GIT_GRAFT_FILE` to a nonexistent path, `src/git/range.rs:205-208`), but the user is told a graft-using repository is clean, and the two halves of the tool disagree about which file exists. Note `is_shallow` avoids this class entirely by asking git (`range.rs:185-192`); grafts are the one path resolved by hand. Every `GIT_GRAFT_FILE` test uses an absolute path (`repo.rs:3702-3730`), so the relative case is untested.

**2. A completed git child can be reported as timed out, because the deadline fires before the exit status is read — `src/git/spawn.rs:183-196`.**

`collect` waits for EOF on the two pipes with `recv_timeout` and returns `GitTimedOut` (`spawn.rs:178-182`) if either is still open at the deadline. Git inheriting the pipe is not the same as git exiting: a hook, credential helper or `ssh` that leaves a descendant holding stdout keeps the pipe open after git exits 0. Then `timed_out` kills a child that has already exited, `child.wait()` reaps it, and the exit status is discarded — never inspected. So a mutating child that succeeded is reported as a failure, and the caller (later phases) sees "did not happen" for a change that did happen; the user's natural response is to run the command again.

I verified the mechanism generically (`sh -c 'sleep 3 & echo hi' | cat` takes 3 s from a parent that exited immediately). Scope of the trigger: this needs a descendant that outlives git. Mutating children were given longer limits later (`MERGE_DEADLINE`, 600 s, `merge.rs:924-930`), so the window is 10 minutes for commit/merge/worktree-add and 10 s for the remaining `CHILD_DEADLINE` children — which are reads and run no hooks. That is why I rank this below finding 1 rather than above it.

## SUSPECTED

**3. The env scrub's rule ("everything except `git rev-parse --local-env-vars`") leaves pathspec mode variables in place — `src/git/spawn.rs:458-473`, with the consumers at `src/git/patches.rs:490`.**

The list git prints on this host is exactly the 15 repo-locating names; it does not include `GIT_LITERAL_PATHSPECS`, `GIT_GLOB_PATHSPECS`, `GIT_NOGLOB_PATHSPECS` or `GIT_ICASE_PATHSPECS`, so a hook or a user shell that exports them reaches every child aimed at wsx's own worktree. wsx's safety rests on exact path sets, and its children pass raw paths after `--` without `:(literal)` magic (`patches.rs:490`, `staleness.rs:54`, `merge.rs:838`). I confirmed the underlying hazard without any env var: in a repo holding both `a*b` and `axb`, `git ls-files -- 'a*b'` lists both files, and `GIT_LITERAL_PATHSPECS=1` lists only `a*b`. Whether an inherited `GIT_GLOB_PATHSPECS`/`GIT_ICASE_PATHSPECS` can widen a path-limited *write* in the current call graph I did not run; the mechanism and the missing scrub are established, the end-to-end consequence is not.

**4. `refuse_relative_repo_env` runs before `apply_implicit_worktree`, so it compares the cwd against gix's worktree rather than git's — `src/git/repo.rs:49-59`, refusal at `repo.rs:497-525`.**

The two corrections are ordered the wrong way for the `GIT_DIR`-set cases: the worktree is compared while it is still gix's answer, then replaced with git's. For a linked worktree of a bare repo reached with `GIT_DIR=<bare>/worktrees/wt` from `wt/d` with a relative `GIT_INDEX_FILE`, gix anchors the index at the cwd and git anchors it at the cwd too (the implicit worktree git picks — the code's own table, `repo.rs:530-535`), so both agree, yet the check sees gix's `wt` against cwd `wt/d` and refuses. I did not run this (it needs gix's worktree answer for that shape, which I took from the code's measured table); the reasoning is exact, the reproduction is not.

**5. `open_gix_within` (10 s, `repo.rs:61-101`) bounds repository opening twice over — speculation about trigger only.** gix reads config, `packed-refs` and loose replace refs during the probe *and* again on the real open, and both are inside the same 10 s. On a network-backed checkout or a repository with an unusually large `packed-refs`, wsx would refuse with `OpenTimedOut` while git opens the same repository. I have no measurement of an open exceeding 10 s; the duplicate read is certain, the failure is not.

## Checked and could not break

`GIT_CEILING_DIRECTORIES` handling (`repo.rs:281-323`) matches git in the cases the doc omits — I predicted a gap for a ceiling between the start and the repository root, measured git (it refuses) and read gix's `find_ceiling_height`, which stops after the same directory, so gix refuses too; `GIT_WORK_TREE` in `REPO_PATH_VARS` (`repo.rs:484`) looks like a false refusal because git anchors it at the cwd, but wsx's children would re-anchor it at the worktree root, so the refusal is right for a reason the comment does not give; git exports neither `GIT_COMMON_DIR` nor `GIT_OBJECT_DIRECTORY` to a pre-push or a linked-worktree pre-commit hook (measured), so the object-store refusals do not block wsx's own hook use; `main_repo()`/`worktrees()` do switch env overrides off (gix `repository/worktree.rs:111-124`), as `siblings()` claims.
