# wsx sync

`wsx sync` brings the integration branch into the workspace branch. It never prompts, never
resolves a conflict and never force-moves a branch. Exit codes are in
[exit-codes.md](exit-codes.md), and the `--json` object in
[json/sync.v1.schema.json](json/sync.v1.schema.json).

`sync` and both forms of `new` require Git 2.55 or newer. By default `new` runs
`sync` first and uses its result. `new --no-sync` starts at the current workspace
tip and leaves the integration tracking ref in place.

## What it does

1. **Fetch.** With a base remote, sync fetches only the integration branch from it, into its
   tracking ref (`refs/remotes/<base-remote>/<integration>`). Without a base remote it fetches
   nothing and merges the local integration tip. The fetch passes `--no-tags`, so it creates no
   tag, and `--refmap=`, so a fetch refspec in the remote's configuration moves no other ref.
2. **Fast-forward.** A local integration branch is fast-forwarded to the fetched tip only when the
   fetched tip descends from it and no worktree has it checked out. One with commits the fetched
   tip lacks is left alone and reported diverged, whether or not a worktree has it checked out;
   one that is only behind but checked out, or being rebased, in a worktree is left stale. sync
   says which, also when it refuses afterwards.
3. **Merge.** sync merges the fetched tip, by its commit id, into the workspace branch in the
   worktree that has the workspace branch checked out, whichever worktree you run it from. The
   merge is always a merge commit with the message `chore: sync <integration> into <workspace
   branch>`.
4. **Record.** sync writes the record ref `refs/wsx/synced/<workspace branch>` (below) after a
   merge it verified, or after a run that found the workspace branch already up to date.

## What sync reads, and when

sync checks the workspace worktree before the fetch, so a refusal there costs no network. It reads
the worktree list, the workspace worktree's state and the record again after the fetch, and judges
the record as it is then. The local fast-forward reads the worktree list again right before it
moves anything. After the fast-forward sync reads the worktree list, the workspace worktree's
state and the workspace tip once more, immediately before the merge; that tip is the one it merges
on, and the workspace worktree's `HEAD` is its very last read before `git merge` starts.

sync aborts only a merge it started. A stopped merge is sync's only when sync's own `git merge` did
not refuse to start, its `MERGE_HEAD` names the tip sync merged, and the first line of its
`MERGE_MSG` is exactly sync's message. A merge that refuses to start beside a pending one writes
nothing and exits 128 saying so; sync runs it with `LC_ALL=C`, so that refusal reads the same in
every locale, and a merge you started yourself is not taken as sync's, whatever its message. Any
other merge in progress there is yours, and sync refuses it as `dirty_worktree` ("is in the middle
of a merge") without touching it. It records only a merge whose parents are exactly the tip it
merged on and the integration tip; any other result is `merge_unverified`, with no record written
and nothing undone.

One sync runs at a time per repository. sync takes an OS lock on
`<git common dir>/wsx/sync.lock` without waiting and holds it to the end of the run; the lock is
released when its holder exits or is killed. A second `wsx sync` on the same repository refuses at
once with `sync_in_progress`. The lock does not stop your own git commands: the checks after the
fetch, and the merge verification (`merge_unverified`, no record written), cover a branch that
moves under sync.

## The record

`refs/wsx/synced/<workspace branch>` holds the integration commit sync last merged into the
workspace branch, or found it already up to date with. It is local: a fresh clone has none.

The record is trust on first use. With no record, sync cannot tell whether the integration branch
was rewritten; it merges, prints

    no earlier sync of <workspace branch> was recorded, so <integration> could not be checked for a rewrite this time; recorded <tip> in refs/wsx/synced/<workspace branch>

and judges every later run against that record.

When the fetched tip does not descend from the recorded commit, the integration branch was
rewritten, and sync refuses (`integration_rewritten`) before anything moves: merging would bring a
second lineage into the workspace branch, which later PR cuts would replay. The manual override
is the command sync prints. When the record names another commit, it records the new tip:

    git update-ref refs/wsx/synced/<workspace branch> <tip>

When the record already holds the tip (the refusal came from the carry-over below), writing the
value it holds would change nothing, so the override adds a reflog entry of your own instead,
without moving the record:

    git reflog write refs/wsx/synced/<workspace branch> <tip> <tip> wsx-sync-override

Run it only if the workspace branch should take the new history anyway: the next sync then merges
the rewritten branch, and the old lineage stays in the workspace branch beside the new one. There
is no `--accept-rewrite` flag; a recovery command is deferred (WSYNC-05).

The rewrite check also counts a sync merge already on the workspace branch that was never
recorded, such as one from a sync that was killed or failed after its merge, or one the old sync
script made. It does so only when a record exists and the record's newest reflog entry is sync's
own: sync creates the record's reflog when it writes the record. Every run that merges, or finds
the workspace branch up to date, leaves sync's own entry newest: it writes the record with it, or,
when the record already holds the tip, adds the entry unless the newest one is sync's already.
Sync's entry names its bound, the workspace branch's tip at that run (the merge commit after a
merge), as `wsx sync: record the merged integration commit at <commit>`. A record written by
either override above, a record written before wsx kept its reflog, or one whose reflog git has
expired is judged as written. A record not rewritten for `gc.reflogExpire` (90 days by default)
can have its reflog expired by `git gc`, so it loses this carry-over until sync next writes it.
It finds the newest merge on the workspace branch, past the recorded commit and past the bound,
whose subject is exactly the sync message; when that merge's integration parent descends from the
recorded commit, the fetched tip is judged against that parent instead of the record. A merge
already on the workspace branch when sync last wrote or marked the record is never counted. An
entry written before the bound existed, or a bound that no longer names a commit, searches past
the recorded commit alone.

## Refusals

A refusal exits 1; with `--json` its kind is the payload's `refusal.kind` and the object carries
no `error` key. The messages below are quoted from wsx, with the names filled in.

Only the command lines wsx prints are meant to be pasted. A sentence that names a branch, a remote
or a path is not: it can still hold shell syntax from that name. A command with a `<placeholder>`
in it, such as `git remote set-head <remote> --auto`, has to be filled in first: pasted as it is,
a shell reads `<` and `>` as redirections.

| `refusal.kind` | What wsx left behind | Fix wsx prints |
|---|---|---|
| `not_checked_out` | Nothing merged: "`<workspace>` is not checked out in any worktree, so there is nowhere to merge `<integration>` into", or it left the branch just before the merge | "Check it out in a worktree, then run wsx sync again:" `git switch <workspace>` |
| `dirty_worktree` | Nothing merged; the refusal can come before the fetch, or at the re-checks after the fetch and after the local fast-forward, and then says what was fetched: "`<workspace>` has uncommitted changes in `<worktree>`:", or the worktree "is in the middle of a" merge, rebase, cherry-pick or revert, or is in the middle of git am | "Commit or stash them there, then run wsx sync again"; for an operation, finish it with `git <op> --continue` or undo it with `git <op> --abort`, then run wsx sync again; for git am, `git am --continue` or `git am --abort` |
| `integration_rewritten` | Nothing merged: "`<integration>` was rewritten: its tip `<tip>` does not descend from `<recorded>`, the integration commit wsx sync last merged into `<workspace>`." | "If `<workspace>` should take the new history anyway, record the new tip, then run wsx sync again:" `git update-ref refs/wsx/synced/<workspace> <tip>`; when the record already holds the tip, "add a reflog entry of your own to the record" and `git reflog write refs/wsx/synced/<workspace> <tip> <tip> wsx-sync-override` |
| `merge_conflict` | Run from the workspace worktree: the merge is left in progress there. Run from another worktree: "wsx aborted the merge there, so no checkout is left mid-merge; nothing was merged." | In the workspace worktree: "resolve the files, then run git merge --continue, or undo the merge with git merge --abort." From another: "To resolve the conflicts, run the sync in that worktree:" `cd <worktree> && wsx sync` |
| `merge_not_committed` | "git did not commit the merge of `<integration>` into `<workspace>`", with git's output: a hook or a signer stopped the commit. Left in progress in the workspace worktree; aborted in another | In the workspace worktree: "fix what stopped the commit, then run git merge --continue, or undo the merge with git merge --abort." From another: "Fix what stopped the commit, then run the sync in that worktree:" `cd <worktree> && wsx sync` |
| `untracked_would_be_overwritten` | Nothing merged: git left the untracked files as they were and did not move the workspace branch, but the fetch and the local fast-forward may already have run: "merging `<integration>` into `<workspace>` in `<worktree>` would overwrite untracked files:", with the paths and git's output; an untracked nested repository is listed as its directory, ending in `/`, only when the merge writes that directory's own path, or a path under it that is already there or lies under a symlink or a file there that the outer repository does not ignore: git replaces an ignored one, so it is not in the way | "Move or remove them, then run wsx sync again; git left them as they were and did not move `<workspace>`, so nothing was merged." |
| `sync_in_progress` | Nothing read past the lock: "another wsx sync is running in this repository and holds the lock on `<git common dir>/wsx/sync.lock`" | "run wsx sync again once it has finished" |

## Failures

A failure carries `error.kind` and the exit code of its class.

| `error.kind` | Exit | Meaning and fix |
|---|---|---|
| `workspace_is_integration` | 4 | The workspace branch is also the integration branch; wsx check and wsx sync refuse it; the pre-push guard refuses it when `wsx.sourceBranch` names it, whether or not the integration ref exists, and an inferred one leaves the repository not configured, which the guard passes: "Name another workspace branch or another integration branch:" `git config --local wsx.sourceBranch <branch>` or `git config --local wsx.baseRef <branch>` |
| `stale_worktree` | 5 | A worktree holding the workspace branch is missing but still registered, checked before `checked_out_twice`, so a stale second holder gets this kind; the message names `git worktree prune` |
| `checked_out_twice` | 5 | The workspace branch is held by more than one worktree: checked out (git allows it only by force), or being rebased in a detached worktree. A merge in one would move it under the others; nothing merged: "switch all but one of them to another branch" |
| `grafts_present` | 5 | A graft file; remove the grafts, or turn them into real history |
| `shallow_repository` | 5 | A shallow history; `git fetch --unshallow` |
| `symbolic_ref` | 5 | The workspace branch, the record or the local integration branch is a symbolic ref, dangling or not, so moving it would move its target; the workspace branch is refused so whatever its target holds, a blob or a commit without `.wsx.conf` included, and so is one in a symbolic-ref cycle, to itself or through another ref. A symbolic workspace branch is refused before any other failure to resolve the workspace, such as `wsx.baseRef` naming a missing branch, whether the branch is configured or inferred. The target named is the ref the branch points at directly, not the end of a chain. For the record or the local integration branch: "Remove it, then run wsx sync again:" `git update-ref --no-deref -d <ref>`. The workspace branch is never deleted: "Make it a regular branch at the commit it points at, then run wsx sync again:" `git update-ref --no-deref <workspace ref> '<target>^{commit}'`, which also turns a target that is an annotated tag into its commit, or, when its target is dangling or does not peel to a commit, "It points at no commit; point it at a commit you choose, then run wsx sync again:" `git update-ref --no-deref <workspace ref> <commit>` |
| `record_blocked` | 5 | A kept record of a deleted branch whose name lies inside or around this record's name: "Delete it, then run wsx sync again:" `git update-ref --no-deref -d <kept record>` |
| `git_failed`, `git_timed_out` | 6 | A git child failed or ran past its deadline (the fetch's is 120 s): the fetch, the merge refused for a reason other than untracked files, or a read or write around them. A failure after sync's merge has its own kind (`merge_unverified`, `merge_not_aborted`, `record_not_written`). In the workspace worktree, a failure while sync judges a stopped merge leaves that merge in progress there, as `merge_conflict` does. From another worktree, a failed listing of the unmerged paths of sync's own stopped merge is reported after wsx ran git merge --abort there and proved it clean |
| `merge_not_aborted` | 6 | A merge sync stopped in another worktree may still be in progress there. Either wsx ran the abort and it did not prove clean, or a check around it failed: "wsx ran git merge --abort in `<worktree>`, but `<what was found>`, so that worktree may still be mid-merge; check it:"; or wsx could not read a merge there that sync may have started, and ran no abort: "wsx did not run git merge --abort in `<worktree>`, because it could not read what the merge left, so that worktree may still be mid-merge; check it:". Both end `git -C <worktree> status` |
| `worktree_state_unreadable` | 6 | sync's merge failed in another worktree and sync could not prove a merge there its own (git refused to start it beside a merge in progress, refused it for untracked files, or found another operation such as a cherry-pick), and wsx could not then read that worktree's state; it changed nothing there: "wsx could not read the state of the worktree `<worktree>`: `<problem>`; sync could not prove a merge there its own, so wsx changed nothing in that worktree; check it:" `git -C <worktree> status` |
| `merge_timed_out` | 6 | `git merge` ran past wsx's limit of 600 s and was stopped. When the workspace branch is proven unmoved, the worktree may hold a half-made merge with no `MERGE_HEAD`: "to undo the merge run:" `git -C <worktree> reset --merge`. Otherwise the merge may have committed before a hook that runs after the commit was stopped; wsx wrote no record and undid nothing: "Check that worktree's branch and its last commits, then run wsx sync again to record the merge:" `git -C <worktree> log --oneline --graph -3` |
| `merge_unverified` | 6 | `git merge` exited 0 but the workspace branch does not hold the merge sync made, or what the merge left could not be read, or the worktree had another branch checked out when git finished, which the message names; a local fast-forward that ran first is named in the message; "wsx wrote no sync record and undid nothing; check that worktree's branch and its last commits:" `git -C <worktree> log --oneline --graph -3` |
| `record_not_written` | 6 | sync merged, or found the workspace branch already up to date, but could not write the record or add its own reflog entry to it: "The merge stands; run wsx sync again to record it.", or "Nothing was merged; run wsx sync again to record it."; when sync fast-forwarded the local integration branch first, the message also says "wsx also fast-forwarded `<branch>` to `<tip>`." |
| `io` | 6 | The sync lock cannot be opened or taken on this filesystem (sync never runs unlocked), or a worktree's directory cannot be read while sync checks it |

## Limits

- **`-c` settings.** A `git -c` identity or other `-c` setting (`git -c user.email=... wsx sync`)
  does not reach a merge made in another worktree: git drops `GIT_CONFIG_PARAMETERS` and
  `GIT_CONFIG_COUNT` for a command aimed at another worktree, so that merge uses the repository's
  configured identity. Run sync from the workspace worktree to keep them.
- **Ignored files.** An ignored file the merge brings is overwritten silently, like any git merge;
  only untracked files that are not ignored refuse the merge.
- **Prompts.** The fetch sets only `GIT_TERMINAL_PROMPT=0`, so a GUI askpass or an ssh tty prompt
  can still appear. wsx stops waiting at the 120 s fetch deadline, and a credential helper or
  ssh the fetch started, or an askpass window, can keep running after that.
- **Merge settings.** The merge always uses the ort strategy, and ignores
  `branch.<workspace branch>.mergeOptions` (from config files, `GIT_CONFIG_COUNT` or `git -c`)
  and `pull.twohead`.
- **The message.** The merge message is the one wsx passes to git; a commit-msg hook may change
  it, and wsx does not check. A merge whose subject a hook changed is not found by the rewrite
  check's search for unrecorded sync merges.
- **Whose merge.** A prepare-commit-msg hook that rewrites `MERGE_MSG` makes sync's own stopped
  merge count as yours: sync then aborts nothing and refuses it as `dirty_worktree`. sync knows
  git's refusal to start by its C-locale text, measured on git 2.56.1; a git that words it
  differently leaves only the `MERGE_HEAD` and `MERGE_MSG` checks, under which your own merge of
  the same tip with sync's exact message would be taken as sync's.
- **Locale.** The merge runs with `LC_ALL=C`: git's output that sync shows is in English, and the
  merge's hooks inherit that locale.
- **Replace refs.** sync refuses a repository with replace refs before it starts, and runs every
  git child it spawns with `GIT_NO_REPLACE_OBJECTS=1` in that child's environment, in every
  worktree (its merge and history reads also pass `--no-replace-objects`). A replace ref written
  during the run therefore changes nothing sync merges, records, aborts or refuses. git passes
  the variable on to the hooks those children run.
- **Signing and hooks.** wsx skips no hook and overrides no signing setting. A signer
  (`commit.gpgsign`) or hook that stops the merge's commit is `merge_not_committed`: aborted in
  another worktree, left in place in the workspace worktree.
