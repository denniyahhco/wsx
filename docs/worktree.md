# The worktree lifecycle: wsx new, update, land and rm

Four commands take a branch from start to finish beside the workspace branch, each in its own
worktree. `wsx new` makes the branch and its worktree from the workspace tip, `wsx update` merges
the workspace branch into it, `wsx land` merges it back into the workspace branch, and `wsx rm`
removes it once its work is safe. None of them prompts, pushes or resolves a conflict, and none
fetches or moves the integration branch except through the `wsx sync` that `wsx new` runs. Exit codes
are in [exit-codes.md](exit-codes.md); each command's `--json` object is described by its schema
in [json/](json/README.md).

Every command takes the branch name as given and refuses, as a usage error (exit 2), a name git
would refuse as a branch name. Each reads the branch only as `refs/heads/<branch>`, never through
git's name resolution, so a tag or a remote-tracking ref of the same name is never taken for it.
The workspace branch and the integration branch are refused by name (`protected_branch`) by every
command. A refusal exits 1; with `--json` its kind is the payload's `refusal.kind`, its printed
fix, when it has one, is `refusal.fix`, and the object carries no `error` key. Paths in printed
commands are quoted as a shell needs them; when wsx cannot quote one safely it says in prose what
to run instead.

## wsx new

    wsx new [--no-sync] <branch> [--json]

Schema: [json/new.v1.schema.json](json/new.v1.schema.json).

1. **Sync.** Unless `--no-sync` is given, `wsx new` first runs `wsx sync` (see
   [sync.md](sync.md)), before every refusal, the `protected_branch` and `stale_record` ones
   included. A sync refusal, or a failed fetch, is a warning: new goes on from the
   workspace tip as it stands, and the JSON payload's `sync` member says what sync did. Any other
   sync error stops new.
2. **Checks.** The workspace tip must track at least one file under a personal path the
   workspace's `.wsx.conf` declares (an `only` line), besides `.wsx.conf` itself and the worktree
   directory; otherwise the branch would not have been made from the workspace branch. Nothing
   may already exist at the worktree's path.
3. **Worktree.** The worktree goes at `<wsx.worktreeDir>/<branch>` under the main worktree's root,
   with the branch name as given, so `feature/x` nests as `.worktrees/feature/x`. A new branch
   starts at the workspace tip; an existing branch with no worktree is attached to a new one.
4. **Record.** new writes the record `refs/wsx/new/<branch>` (below) where none exists. It
   prepares the record before it adds the worktree and commits it after, so new
   creates nothing when the record cannot be written: exit 6, with git's message naming the ref in
   the way. A kept record of a deleted branch, such as `refs/wsx/new/feature` in the way of
   `refs/wsx/new/feature/x`, is removed with `wsx rm <that branch>`.

A re-run on a branch that already has a worktree reports that worktree and changes nothing else,
except that a branch with no commits since its record is fast-forwarded to the workspace tip in
its own worktree. A recorded branch whose tip is not its record is reported as `started` and left
as it is, even when the workspace branch already contains it (after `wsx land`). A branch without
a record is fast-forwarded when the workspace tip contains it. The fast-forward also moves the
record to the workspace tip, or writes it there for a branch that had none.

| `outcome` | Meaning |
|---|---|
| `created` | A new branch and its worktree, at the workspace tip |
| `attached` | An existing branch, given a new worktree |
| `existing` | The branch already had a worktree; `branch_state` is `up_to_date`, `fast_forwarded`, `started` (it has commits since its record and was left as is) or `not_fast_forwarded` |

| `refusal.kind` | Meaning | Fix wsx prints |
|---|---|---|
| `no_personal_path` | The workspace tip tracks no file under a declared personal path, so the branch was not made from it | With none declared, add an `only` line to `.wsx.conf` and commit a file under it; otherwise, commit a file under one of the declared paths the message names |
| `protected_branch` | The name is the workspace or the integration branch, which wsx new never makes or records | Choose another branch name |
| `stale_record` | `refs/wsx/new/<branch>` exists but no branch `<branch>` does, and new writes nothing over it | `wsx rm <branch>`, which removes the stale record |
| `worktree_path_exists` | Something already exists where the worktree would go, and new never builds into an existing path | Move it aside, or, when it is an empty directory, `rmdir <path>` |

## wsx update

    wsx update <branch> [--json]

Schema: [json/update.v1.schema.json](json/update.v1.schema.json).

update merges the workspace branch into a started branch, in the branch's own worktree, wherever
wsx runs from. A branch that already contains the workspace tip is up to date; one with no commits
since its record (without a record: one the workspace tip contains) is fast-forwarded (`git merge
--ff-only`); otherwise the merge commit has the message `chore: sync <workspace branch> into
<branch>`. A recorded branch whose tip is not its record is a started branch: update merges the
workspace tip into it with `--no-ff` and that message even when the workspace branch already
contains it, and that merge commit is the branch's own until `wsx land` merges it, so `wsx rm`
refuses `not_merged` until then. A fast-forward also moves the record to the workspace tip;
update never writes a record where there was none.

| `outcome` | Meaning |
|---|---|
| `merged` | The workspace tip was merged into the branch |
| `fast_forwarded` | The branch had no commits since its record (without a record: none the workspace branch lacks) and now sits at the workspace tip |
| `up_to_date` | The branch already contained the workspace tip |

| `refusal.kind` | Meaning | Fix wsx prints |
|---|---|---|
| `no_such_branch` | No `refs/heads/<branch>` | None: there is nothing to update |
| `protected_branch` | The workspace or the integration branch | Give the name of a branch made with wsx new |
| `not_checked_out` | No worktree holds the branch, so there is nowhere to merge, or it left the branch just before the merge; nothing was merged | `wsx new <branch>`, which attaches it |
| `dirty_worktree` | The branch's worktree has uncommitted changes to tracked files, or is in the middle of a merge, rebase, cherry-pick, revert or git am; nothing was merged | Commit or stash them there; finish or abort the operation |
| `merge_conflict` | The merge conflicts; it is left in progress in the branch's worktree, and wsx resolves nothing | `cd <worktree> && git merge --continue` once resolved, or `git merge --abort` there |
| `merge_not_committed` | A hook or a signer stopped the merge commit; left in progress there | Fix what stopped it, then `cd <worktree> && git merge --continue` |
| `untracked_would_be_overwritten` | The merge would overwrite untracked files; git changed nothing | Move or remove them, then run wsx update again |

update reads the branch's worktree again just before its merge, and again just after its merge or
fast-forward child; a fast-forward is checked after its child only. When the worktree
had another branch checked out when git finished, update fails with `merge_unverified` (exit 6),
naming that branch: git may have merged there, and wsx undid nothing. A wsx new re-run checks its
fast-forward the same way.

## wsx land

    wsx land <branch> [--json]

Schema: [json/land.v1.schema.json](json/land.v1.schema.json).

land merges a finished branch into the workspace branch, in the worktree holding the workspace
branch, with a `--no-ff` merge whose message is `chore: land <branch> into <workspace branch>`.
It first proves the branch came from the workspace branch, by ancestry only: some merge base of
the branch and the workspace tip must not be on the integration branch. A branch the workspace
tip already contains is up to date.

| `outcome` | Meaning |
|---|---|
| `merged` | The branch was merged into the workspace branch |
| `up_to_date` | The workspace tip already contained the branch |

| `refusal.kind` | Meaning | Fix wsx prints |
|---|---|---|
| `no_such_branch` | No `refs/heads/<branch>` | None: there is nothing to land |
| `protected_branch` | The workspace or the integration branch | Give the name of a branch made from the workspace branch |
| `not_from_workspace` | The branch shares no commit with the workspace branch that is not on the integration branch, so nothing shows it was made from the workspace branch; nothing was merged | None: land merges only such a branch |
| `not_checked_out` | No worktree holds the workspace branch, or it left the branch just before the merge; nothing was merged | Check the workspace branch out in a worktree, then run wsx land again |
| `dirty_worktree` | The workspace worktree has uncommitted changes to tracked files, or an operation in progress; nothing was merged | Commit or stash them there; finish or abort the operation |
| `merge_conflict` | Run from the workspace worktree, the merge is left in progress there; run from another, wsx aborted it there and nothing was merged | Here: resolve, then `git merge --continue`, or `git merge --abort`. From another worktree: `cd <worktree> && wsx land <branch>` |
| `merge_not_committed` | A hook or a signer stopped the merge commit; left in progress, or aborted, as for a conflict | Fix what stopped it, then as for a conflict |
| `untracked_would_be_overwritten` | The merge would overwrite untracked files; git changed nothing | Move or remove them, then run wsx land again |

land reads the workspace worktree again just before its merge and just after it. When the worktree
had another branch checked out when git finished, land fails with `merge_unverified` (exit 6),
naming that branch: git may have merged there, and wsx undid nothing.

## wsx rm

    wsx rm [--force] <branch> [--json]

Schema: [json/rm.v2.schema.json](json/rm.v2.schema.json).

rm removes a branch wsx new made, with its worktree and its record, once its work is safe: merged
into the workspace branch, and every non-personal change of its own on the integration branch.
It checks, in this order, and stops at the first refusal, having removed nothing:

1. the workspace and integration branches are refused (`protected_branch`);
2. the branch and its record, each by exact name: a record whose branch is gone is deleted
   (`record_removed`, exit 0); with neither, `no_such_branch`; a branch with no record is
   refused as `unrecorded`;
3. the worktrees holding the branch: one registered but whose directory is gone fails with
   error kind stale_worktree (exit 5) naming `git worktree prune`, as `wsx sync` does; the main
   worktree, or more than one, is refused as `checked_out_elsewhere`, the payload's `worktree`
   naming the first holder in git's listing order (the main worktree when it holds the branch);
   a locked one as `locked_worktree`; one holding work as
   `dirty_worktree` (tracked changes, an operation in progress, or untracked files). Work
   includes files marked assume-unchanged or skip-worktree, which git status does not show
   (each counts while it is on disk, edited or not), and anything in a submodule's directory,
   an initialised submodule included; `--force` removes them;
4. a branch the workspace tip does not contain is refused as `not_merged`;
5. the landed check (below): a branch whose own changes are not all on the integration branch is
   refused as `not_landed`.

Then rm takes one ref transaction (`git update-ref --stdin`, prepared and held) that keeps the
integration ref, the workspace ref, the branch and the record locked at the values its checks read,
from its last check until its commit. While it holds them, rm counts the ignored files in the
worktree, re-reads git's worktree list, removes the worktree with `git worktree remove`, and then
commits the transaction, which deletes the branch and the record together. All of it runs in the
main worktree, so rm works when run from inside the branch's own worktree. A ref moved before the
transaction, a lock another writer holds, or any failure before the commit changes nothing: the
transaction aborts, the worktree stays, and the run fails with git's error (exit 6). A worktree
switched to another branch meanwhile fails with error kind
worktree_changed (exit 6), and nothing is removed; run wsx rm again.

| `outcome` | Meaning |
|---|---|
| `removed` | The branch, its worktree when it had one, and its record are gone; `landed` says how the landed check found its changes |
| `record_removed` | No branch of that name existed; its stale record is gone |

| `refusal.kind` | Meaning | Way past it |
|---|---|---|
| `no_such_branch` | Neither `refs/heads/<branch>` nor `refs/wsx/new/<branch>` exists | None: there is nothing to remove |
| `protected_branch` | The workspace or the integration branch; refused even with `--force` | None |
| `unrecorded` | The branch has no record, so wsx did not make it; rm removes only branches wsx new made | `--force`, which removes it without a record |
| `checked_out_elsewhere` | The main worktree holds the branch, or more than one worktree does; refused even with `--force` | Switch each worktree but the one wsx new made to another branch, then run wsx rm again |
| `locked_worktree` | The branch's worktree is locked; refused even with `--force`, since removing it takes `git worktree remove -f -f`, which wsx never runs | `git worktree unlock <path>`, then run wsx rm again |
| `dirty_worktree` | The branch's worktree holds uncommitted changes, untracked files, files marked assume-unchanged or skip-worktree, anything in a submodule's directory, or an operation in progress; `refusal.paths` lists the paths | Commit, stash or remove them there, or `--force` to discard them |
| `not_merged` | The workspace tip does not contain the branch, so removing it would lose its work | `wsx land <branch>`, then run wsx rm again; or `--force` |
| `not_landed` | Some of the branch's own changes are not on the integration branch as last fetched; `refusal.paths` lists them | If the pull request was merged recently, `wsx sync`, then run wsx rm again; or `--force` |

### The landed check

`wsx status` runs this check, removing nothing, for each branch wsx made that a worktree holds, and
shows the answer (see [status.md](status.md#merged-and-landed)).

The check reads only local refs: the integration branch is `<base-remote>/<integration>` as last
fetched. rm fetches no refs, so an integration ref that is behind can only make rm refuse, never
remove work that has not landed; the `not_landed` refusal says to run `wsx sync`, which fetches. In
a partial clone git may fetch the objects the check reads that the clone left out, for a merge of the
branch's own in up to 120 seconds a step, as for `wsx sync`'s fetch; `wsx status`
fetches nothing there and says that objects are missing.

It judges the branch's own changes since its fork from the workspace branch: the record's target
when it is an ancestor of the branch, else the merge base of the integration tip and the branch.
What `wsx update` merged in from the workspace branch is not the branch's own, so another
feature that reached the branch that way never keeps it from being removed, and is never listed
as discarded. An update merge absorbs only what that merge brought in, so a change of the
branch's own that the workspace branch already held, through `wsx land`, stays the branch's own
and is still judged. A change the branch made in a merge commit of its own, such as a conflict
resolved in `wsx update`'s merge, is its own too: the paths where that merge differs from git's
automatic re-merge of its parents (for a merge of more than two branches, every path it changed
against its first parent). git makes that merge in a scratch repository outside yours, so no merge
driver or filter of yours runs. Two kinds of path both sides changed, to different content, count as
changed in the merge whatever it holds and whatever git's re-merge says: a submodule, also when git
in your worktree took the commit that is ahead, and a path such a driver, `merge=binary` or `-merge`
applies to. One that both sides renamed counts under its old name, and so does one that both sides
removed while each added some file; one the merge holds under a name neither side has counts under
that name. A branch with such a merge can be refused as `not_landed` after it has landed by a
rebase and the integration branch has gone on, and needs `--force`. A workspace merge the branch
reached by a
fast-forward made outside wsx absorbs only its first-parent side, so what its other parents brought
in, the branch's own landed commits or another feature's, stays the branch's own and can only make
rm refuse. Personal paths are left out. Then, in order:

| `landed` | When |
|---|---|
| `no_changes` | The branch changed no non-personal path of its own |
| `content` | Every such path is identical at the integration tip |
| `squash` | The combined change to those paths since the squash base matches an integration commit's patch-id: a squash merge, even when a later integration commit edits the same lines. The squash base is the newest commit the branch absorbed from the workspace branch that holds none of its own commits, else its fork |
| `merge` | Every one of the branch's own commits is on the integration branch: a merge-landed branch, even when a later integration commit edits one of its paths, as for a squash |
| `commits` | Each of the branch's own commits not on the integration branch matches an integration commit's patch-id on those paths, a different one for each: a rebase merge |

A patch-id match counts only when the diff text is the same on those paths too,
whitespace and file names included, apart from hunk positions: a change that landed with
different whitespace or under a differently spelled path is not landed.

A commit the branch holds itself, which a merge put on the integration branch, matches nothing for
`squash` and `commits`. When several commits of the branch have the same patch, and not all of them
landed by a merge, either step needs as many other commits with it on the integration branch: one of
them may be the copy of an earlier commit whose change was taken back since. A rebase that drops one
of two alike commits leaves only one there, and so does the squash of a change the branch made, took
back and made again. Such a branch can be refused as `not_landed` once the integration branch has gone
on, and needs `--force`. `commits` is also the answer when the only commits left change nothing but
personal paths.

The squash check also counts how many times the branch's own commits or merge
resolutions reached the final content on the shared paths. Each arrival needs a
distinct integration copy of the combined patch. A single older copy covers one arrival even when the branch uses several commits to take a
change back and make it again.

The individual-commit check has a known limit. If part of a branch was squashed
on the integration branch, both branches reverted that change, and a later branch
commit recreates exactly the squash patch, the earlier squash can count for that
later commit. If the other commits pass the check, `wsx status` can report
`landed (commits)` and `wsx rm` can remove the branch without `--force`. Its
commits stay on the workspace branch.

The place in the file is not compared, since other changes move it. So `squash` and `commits` say that
the same edit, with the same lines around it, is on the integration branch, not that it was made in
the same place: when a file has several alike places and someone else made that very edit in another
one, the branch reads as landed. `wsx rm` then removes it without `--force`, and its commits stay on
the workspace branch.

A submodule's change counts whatever `submodule.<name>.ignore` says. When both sides of a merge changed
a binary file or a symbolic link and the merge kept the first parent's version, the merge itself does
not count as a change of the branch, whose other commits are still judged.

Anything else is `not_landed`, with the own paths whose content differs at the integration tip.

### --force

`--force` overrides the `unrecorded`, `dirty_worktree`, `not_merged` and `not_landed` refusals,
and no other. It removes the worktree with `git worktree remove --force` only when the worktree
was dirty; it never removes a locked worktree. What it discards is listed in `discarded`, and on
stderr one line per path and per commit (its abbreviated id and subject) under a heading saying
they were discarded:

- `discarded.paths`: the dirty paths and, when the branch has not landed, its own paths not on the
  integration branch, sorted by bytes, without duplicates;
- `discarded.commits`: the commits not on the workspace branch (`git rev-list <branch> --not
  <workspace>`), or, when the branch is merged but not landed, its own commits not on the
  integration branch; newest first, as git rev-list lists them.

Both lists are empty, and nothing is printed for them, when nothing was discarded. A branch
`--force` removes without a record has `record` null; one it removes without its changes landed
has `landed` null.

### Ignored files

`git worktree remove` deletes the ignored files in the worktree (build output, caches) without
asking. rm counts them first and reports the count: `ignored_removed` in JSON, and "with the N
ignored paths in it" in the verdict, followed by the first three in git's order and how many more
there are, as in "with the 5 ignored paths in it (.env, target/, build.log, and 2 more)". An
ignored directory counts once.

## The record

`refs/wsx/new/<branch>` holds the branch's fork from the workspace branch: the workspace tip for a
branch wsx new created, the merge base of the branch and the workspace tip for one it attached, and
the workspace tip it was last fast-forwarded to while it had no commits of its own. When wsx update
or a wsx new re-run fast-forwards a branch with no commits since its record, wsx moves the record to
the workspace tip, so what the fast-forward brought in is never counted as the branch's own. A
branch with commits of its own keeps its record, and wsx never fast-forwards it. The move is in the
record's reflog. The record is how wsx tells a branch it made from one made by hand; the name alone
never does. It is local: a fresh clone has none.

- With `wsx.sourceBranch` unset, `wsx check`, `wsx sync` and every other command that infers the
  workspace branch skip a recorded branch as a candidate, so a branch made with wsx new under
  `workspace/` never makes the workspace branch ambiguous. A record whose branch is gone changes
  no candidate.
- With `wsx.sourceBranch` set, that key alone names the workspace branch and no record is read,
  so records change nothing for any command, the pre-push guard included.
- `wsx rm` acts only on a recorded branch unless `--force`, and deletes the record last.
- A record whose branch is gone blocks `wsx new <branch>` (`stale_record`); `wsx rm <branch>`
  removes it.
