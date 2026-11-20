# The pre-push guard

`wsx pre-push` is a git pre-push hook. It stops a push that would carry a personal path (a path
the workspace manifest declares workspace-only) to a branch other people read. Git runs it with
the remote's name and URL as arguments and one line per pushed ref on stdin; it exits 0 to let the
push go and non-zero to stop it. Exit codes are in [exit-codes.md](exit-codes.md), and the
`--json` object in [json/pre-push.v1.schema.json](json/pre-push.v1.schema.json).

## What it checks

For every pushed ref that is checked, the guard reads:

- the pushed tip's tree, every path in it;
- every commit in `<tip> ^<old> ^<base-remote>/<integration>`: the commits the push adds that the
  remote ref did not hold and the integration branch does not contain. Each exclusion applies only
  when it exists (a new ref has no old value). The range is never bounded by remote copies of the
  workspace branch.

Each commit is diffed against its first parent, so a merge is judged by what it adds to the
branch it lands on. Renames are not detected: a rename is a delete of the old path and an add of
the new one, so a path renamed into or out of a personal path is caught either way. Paths are
compared as raw bytes, never as quoted text, and the reads turn off `diff.relative`, external
diff drivers, textconv and submodule ignore settings (`submodule.<name>.ignore` in `.gitmodules`
or config), which could otherwise hide or rewrite a path.

A tag or any other ref is checked like a branch, after peeling it to a commit. The report lists
every refused ref and every hit, not only the first: a hit in the tip's tree, and for a hit in the
range the commit that touched the path.

## What passes unchecked

- A repository that is not configured for wsx (no `wsx.sourceBranch` in its local config): the
  guard prints that it checked nothing and exits 0, so it never blocks pushes in an unrelated
  repository.
- A delete, even when the integration ref is missing.
- The workspace branch pushed to the push remote at one of its saved push URLs. The push remote is
  the remote `wsx.pushRemote` names, else `origin` when the repository defines it.

The workspace branch is checked like any other ref when it is pushed anywhere else: to another
remote, a fork's base remote included; to a URL (git then names no remote); or to the push
remote's name with a one-off URL (`git -c remote.<name>.pushurl=...`, or `GIT_CONFIG_COUNT`).
On a shared remote the workspace branch is exactly the leak the guard exists to stop.

A branch `wsx new` makes from the workspace branch carries the workspace branch's personal
paths, so the guard refuses it by design. The branch to push for review is the PR branch
`wsx cut` makes, which carries none.

## Refusals

In a configured repository the guard fails closed: when it cannot read what a push would carry,
it stops the push and says why and how to fix it.

| Refusal | Exit | Fix |
|---------|------|-----|
| A pushed ref carries a personal path | 1 | Remove the path from the branch, or push the PR branch `wsx cut` makes |
| A repository wsx refuses to open (a refs namespace, an object-store or relative-repo variable, replace refs, and the other refusals in [exit-codes.md](exit-codes.md)) | 5 | The message names the setting or file and how to clear it |
| The remote's old value is a commit this repository does not have | 6 | `git fetch <remote>`, then push again |
| A graft file (`info/grafts`, or the file `GIT_GRAFT_FILE` names) | 5 | Remove the grafts, or turn them into real history |
| A shallow repository | 5 | `git fetch --unshallow` |
| No base remote (`wsx.baseRemote` is unset and the repository defines no `origin`) | 4 | Set `wsx.baseRemote` |
| The integration ref `<base-remote>/<integration>` is missing | 4 | `git fetch <base-remote>` |
| A pushed object that does not peel to a commit | 6 | Push a commit, or a tag of one |
| A stdin line that is not one of git's pre-push lines | 6 | Run the guard from `git push`, which writes them |

A repository wsx refuses to open is refused only when `wsx.sourceBranch` is set; the guard reads
that one key with `git config --local` instead of opening the repository, and without it the
push passes as not configured. Grafts, a shallow history, a missing base remote and a missing
integration ref each refuse only a push with a checked ref: a delete, and the workspace branch
pushed to the push remote, still pass in such a repository, since neither reads a range.

Run outside any repository, `wsx pre-push` exits 6 with the bypass hint. It fails closed there
because wsx cannot tell whether the directory belongs to a configured repository: the
`git config --local` read that decides it cannot run.

## Bypasses

Every refusal past argument parsing ends with one line naming the bypass.

WSX_SKIP=1 bypasses the guard for one push; only the value 1 does, and the guard says it skipped.
It is read before any repository read, so it also gets past every refusal above.

git push --no-verify disables every pre-push hook at once, this guard included.
