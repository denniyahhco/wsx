# The commit and push guards

wsx has two git hooks. `wsx pre-commit` refuses a direct commit on a protected branch, and a
commit that would put a personal path on a branch that must not carry one. `wsx pre-push` stops
a push that would carry a personal path (a path the workspace manifest declares workspace-only)
to a branch other people read. `wsx install-hooks` registers both. Exit codes are in
[exit-codes.md](exit-codes.md), and the `--json` objects in
[json/pre-commit.v1.schema.json](json/pre-commit.v1.schema.json),
[json/pre-push.v1.schema.json](json/pre-push.v1.schema.json) and
[json/install-hooks.v1.schema.json](json/install-hooks.v1.schema.json).

## Installing the hooks

```sh
wsx install-hooks              # register both hooks
wsx install-hooks --uninstall  # remove them
```

Both forms need Git 2.55 or newer. With an older Git they print the full version Git reports,
vendor suffix included (for example `git 2.54.0.vendor.1 is too old: wsx needs git 2.55 or
newer`), and exit 6 with the kind `git_too_old`. `git --version` is then the only Git command
they ran, and nothing was locked or written.

### What gets registered

The installer writes four records to the repository's own config file, the common
`.git/config` that every worktree of the clone shares:

```ini
[hook "wsx-pre-commit"]
	command = wsx pre-commit
	event = pre-commit
[hook "wsx-pre-push"]
	command = wsx pre-push
	event = pre-push
```

These are Git config hooks (`hook.<name>.command` and `hook.<name>.event`). The installer writes
no hook file and no tracked file, and leaves every other hook alone: a script in `.git/hooks`, a
`core.hooksPath` directory (global, local or relative, such as Husky's `.husky/_`), and other
`hook.<name>` registrations. Git runs all of them for the event. One failing hook does not stop
Git from running the rest, and any failure stops the commit or push. Every wsx refusal starts
with `wsx pre-commit:` or `wsx pre-push:`, so its source is clear.

`wsx doctor` reports a registration that is missing or in conflict, and an event Git has turned
off, and changes nothing (see [status.md](status.md#wsx-doctor)).

wsx owns the names `hook.wsx-pre-commit` and `hook.wsx-pre-push`, and only them:

- Install when none of the four records exists registers all four. When exactly the four
  exist, it prints that they are already registered and changes nothing. Both exit 0.
- `--uninstall` removes exactly the four records. When none exists, it changes nothing. Both
  exit 0.
- Anything else under the two names is a conflict, and both forms refuse with exit 1 and
  change nothing. That covers part of the registration, another command or event, a repeated
  record, an extra key such as `hook.wsx-pre-commit.enabled`, and any of the four set outside
  the repository's own config file (a global, system, included, worktree or command-line
  config). The refusal names each key with its scope and origin, never its value. You have two
  choices:
  - Let wsx own the names: run the commands the refusal ends with, in order. They take every
    record under the two names out of each file that has one, with
    `git config --local --remove-section hook.wsx-pre-commit` for example, and then run the same
    `wsx install-hooks` command again. Removing only the listed records is not always enough: the
    rest of the registration is then a partial one, which is a conflict too. When your repository's
    own config holds exactly the four records, they stay, and only the others go. A record in
    `config.worktree` goes with `--worktree`, and one in another file with `--file`; a sentence
    before the commands says when that is your global or system config, because the removal then
    holds for every repository that reads it. What no command can do, such as removing a record
    set with `git -c` or one in an included file git names by a relative path, is printed as a
    sentence that starts `by hand,`, and then the only command is `wsx doctor`: no removal is
    printed yet, so pasting the commands cannot take out a registration that works. Do each step
    by hand and run `wsx doctor` again; it then prints the commands, if any are still needed.
    The indented lines are the commands, and nothing else is indented: each conflicting record and
    each sentence starts with the program's name. A sentence is not for pasting, and none is
    printed as a `#` comment: an interactive zsh runs such a line.
  - Keep your own hook: rename its section, for example
    `git config --rename-section hook.wsx-pre-commit hook.my-pre-commit`, then run the
    command again.
- Conflicts are judged in the config of the worktree you run the command from. A
  `config.worktree` record or a conditional include that only another worktree sees does not
  refuse there. Run the installer from that worktree to find it.

Git's own settings for an event, such as `hook.pre-commit.enabled`, are your policy for every
hook of that event. They are not under wsx's names: the installer neither reports nor changes
them. If you turn an event off there, Git does not run wsx's hook for it either, and
`wsx doctor` reports that as a problem with the key, its scope and its origin (see
[status.md](status.md#a-hook-event-git-has-turned-off)).

### The config lock

The installer locates the repository's common config and takes Git's `<config>.lock` beside
that file, or beside the target of a symlinked config. It classifies the invoking worktree's
effective config while holding the lock, edits a copy in an owner-only directory beside the
target, and renames that copy over the common config. A concurrent Git writer to the common config fails with
`could not lock config file` and can run again once the lock is released. Edits that finished
before the installer took the lock are preserved. Other config files have their own locks.
A failed edit leaves the common config as it was.

If the lock already exists, the installer refuses with exit 1 (`refusal.kind` `locked`), names
the lock file and changes nothing. Retry the same command after the Git writer or WSX installer
finishes. Before removing a stale lock, check for active Git writers and WSX installers in
the repository. If the installer detects a replaced lock before publication, it aborts and
leaves the replacement and common config in place. Removing a live lock breaks coordination
and can cause overlapping edits to be lost.

### Git must find `wsx` on its PATH

The registration runs the plain command `wsx`, so Git finds it through the PATH of the Git
process that runs the hook. That process is your terminal's Git, your IDE's Git or your CI
job's Git, and each can have a different PATH. Use Git 2.55 or newer and put `wsx` on the PATH
of every Git that commits or pushes in the repository. Older Git versions without configured
hook support can skip both guards. IDEs started from a desktop launcher often do not read
your shell's startup files.

When Git cannot find `wsx`, the hook fails with the shell's message, for example
`wsx pre-commit: line 1: wsx: command not found`. Git then refuses the commit or push. HEAD,
the staged changes and the remote are unchanged. Fix the PATH and run the same command again.

## The pre-commit guard

Git runs `wsx pre-commit` with no arguments before it records a commit. The guard judges the
branch HEAD names and the paths staged in the index Git selected for this commit, read when the
hook starts. For `git commit <paths>` or `git commit -a` that is Git's temporary index, not your
persistent staging. It exits 0 to let the commit go and 1 to refuse it. On a detached HEAD no
branch rule applies. The guard still reads the config and refuses an invalid
`wsx.protectedBranches` setting.

### Protected branches

A direct commit on a protected branch is refused, whatever is staged. With
`wsx.protectedBranches` unset, the protected branches are:

- the integration branch: `wsx.baseRef`, else the integration branch wsx finds for the
  repository (`develop`, `next`, then the base remote's default branch). The guard skips absent
  refs and refuses if Git cannot read a ref it needs;
- the base remote's default branch, read from the cached `refs/remotes/<base-remote>/HEAD`
  separately from the integration branch. This never fetches. When that ref is absent or names
  a branch that does not exist, only the integration branch is protected. When it does not
  name a branch of the base remote, the commit is refused with exit 5 (`remote_default_invalid`)
  and the fix: `git remote set-head <remote> --auto`. The push remote's default branch is not
  protected.

`wsx.protectedBranches` in the repository's own config replaces both defaults. Repeat the key,
once per bare local branch name:

```ini
[wsx]
	protectedBranches = main
	protectedBranches = release
```

One explicit empty assignment, `protectedBranches =`, protects no branch. A valueless
`protectedBranches` line (Git's boolean form), two empty assignments, an empty assignment mixed
with names, and an invalid branch name are refused with exit 4 (`protected_branches_invalid` or
`not_a_branch_name`), and so is the commit.

The refusal names the branch, says nothing was committed and that your changes are preserved,
and shows the recovery:

```sh
git switch -c <branch>
git commit
```

`git switch -c` keeps the staged changes, and the next commit is judged on the new branch.

### Personal paths on shared branches

Once the repository is configured for wsx (`wsx.sourceBranch` is set in its own config), the
guard also refuses a commit that stages a personal path on:

- the integration branch;
- `main`;
- a PR branch `wsx cut` made, which is any branch with a cut record at
  `refs/wsx/cut/<branch>`, even after later commits move its tip.

The workspace branch and ordinary work branches, those `wsx new` makes included, accept
personal paths. Without `wsx.sourceBranch` this rule is off, and only the protected-branch rule
applies.

Every staged change counts, a deletion included, and a staged rename counts as both its old
and its new path. Paths are compared as raw bytes. The refusal lists each personal path and shows how to leave one out
(`git restore --staged -- <path>`) or where to commit it instead (your workspace branch).
Before the first commit on an unborn branch, use `git rm --cached -- <path>` to remove the entry
from the index while keeping the working file.

When both rules apply, only the protected-branch refusal is reported. After
`git switch -c <branch>`, the next commit is judged on the new branch, so a personal path is
refused there too only if that branch must not carry one.

### Your changes after a refusal

A refused commit changes nothing. Changes you staged with `git add` stay staged. With
`git commit -a` or `git commit <paths>`, Git stages into a temporary index and discards it when
the hook refuses, so those changes are back to unstaged in your working tree. `git status` shows
what is staged in either case.

### When the guard cannot decide

The guard refuses rather than guesses:

| Refusal | Exit | Fix |
|---------|------|-----|
| A cut record with a broken ref, symbolic ref, missing object, wrong object type, malformed data or unknown version (`cut_record_invalid`) | 5 | The message shows `git cat-file -p <record>`, `git update-ref -d --no-deref <record>` if the branch is not a PR branch, or `wsx cut --force <branch>` to cut it again |
| HEAD names something other than a local branch (`head_not_a_branch`) | 5 | `git switch <branch>` |
| The base remote's cached HEAD has an invalid value (`remote_default_invalid`) | 5 | `git remote set-head <remote> --auto` |
| An invalid `wsx.protectedBranches` | 4 | See [Protected branches](#protected-branches) |
| A Git read failed while checking an integration ref, the cached remote HEAD, a cut record or staged paths | 6 | The message identifies the Git failure |

When the personal rule applies and the workspace model or manifest cannot be resolved, the commit is refused
with that error's code.

Only the command lines wsx prints are meant to be pasted. A sentence that names a branch, a remote
or a path is not: it can still hold shell syntax from that name. A command with a `<placeholder>`
in it, such as `git remote set-head <remote> --auto`, has to be filled in first: pasted as it is,
a shell reads `<` and `>` as redirections.

### Limits

The installation registers a `pre-commit` hook for ordinary `git commit`.
An automatic merge commit created by `git merge` uses Git's separate
`pre-merge-commit` event, which WSX does not register.

The guard judges the index when Git starts it. A hook that runs later and changes the staging
can add a path the guard never saw. The pre-push guard still checks everything a push carries.

### Cut replay

`wsx cut` replays commits with `git commit --no-verify`, so neither wsx's pre-commit guard nor
your pre-commit and commit-msg hooks run during replay. It also turns off the replay's
`prepare-commit-msg`, `post-commit`, `post-checkout` and `post-index-change` hooks (see
[cut.md](cut.md#limits)). Only the cut's own Git commands are affected. Your ordinary commits
and pushes, and the cut's final publication, which runs `reference-transaction` hooks, keep
every hook. The test suite checks this with one installed registration: ordinary commits run the
guard, the cut replays two commits with no pre-commit run, and the PR branch and its record are
published in one committed reference transaction.

## The pre-push guard

Git runs `wsx pre-push` with the remote's name and URL as arguments and one line per pushed ref
on stdin; it exits 0 to let the push go and non-zero to stop it.

### What it checks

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

### What passes unchecked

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

### Refusals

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

Every pre-push refusal past argument parsing ends with one line naming the bypass.

WSX_SKIP=1 bypasses the guard for one push; only the value 1 does, and the guard says it skipped.
It is read before any repository read, so it also gets past every pre-push refusal above.
`wsx pre-commit` does not read `WSX_SKIP`. Left set, it turns the guard off for every push, so
`wsx doctor` reports it as a problem.

git push --no-verify disables every pre-push hook at once, this guard included.

For a commit, Git's own bypass is `git commit --no-verify`. It skips every pre-commit and
commit-msg hook for that commit, yours included, not only wsx's.
