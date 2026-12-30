# wsx status and wsx doctor

Two read-only commands. `wsx status` says what state a repository is in: its branches and remotes,
how far they have moved apart, and what became of the branch in every worktree. `wsx doctor` says
what is wrong with the setup and how to fix it. Neither fetches, takes a lock or prompts, and neither
leaves a change behind, so everything they say about a remote is as of the last fetch. While
`status` judges a branch that holds a merge, git makes that merge again in a scratch repository under
`$TMPDIR` (`/tmp` by default), which wsx removes; the repository's own directories are only read,
unless `TMPDIR` names a directory inside the repository, which puts the scratch repository there. No
merge driver, filter or file system monitor of yours runs.

    wsx status [--json]
    wsx doctor [--json]

With `--json` each prints one object, described by
[json/status.v1.schema.json](json/status.v1.schema.json) and
[json/doctor.v1.schema.json](json/doctor.v1.schema.json). The envelope, the failure object and the
stream rules are in [json/README.md](json/README.md), and the exit codes in
[exit-codes.md](exit-codes.md). A path, branch, ref or remote that is not valid UTF-8 is an object
with one field, `hex`, instead of a string.

## wsx status

```text
$ wsx status
workspace branch: workspace/dev at 2f433cb81908d5b8337c723b464e01e56bf5cea1
integration branch: refs/remotes/origin/develop at a556987e36ab2667127b32a60c361cbd7b9a6f7b
base remote: origin
push remote: origin
commits: 7 ahead of refs/remotes/origin/develop, 0 behind
integration ref refs/remotes/origin/develop: last moved 0s ago (reflog); last fetch 0s ago (FETCH_HEAD)
divergence: 1 problem; run wsx check
worktrees:
  /tmp/project: workspace/dev (main, not recorded)
    not judged: wsx has no record of the branch
  /tmp/project/.worktrees/feature/login: feature/login (made by wsx)
    merged, landed (content)
    cut to feature/login-pr
  /tmp/project/.worktrees/feature/search: feature/search (made by wsx)
    not merged, not landed
    cut to review/search, source moved since the cut
  /tmp/spike: spike (not recorded)
    not judged: wsx has no record of the branch
cuts of branches in no worktree:
  feature/export: cut to feature/export-pr
```

The report is the result, so it goes to stdout, or to stderr with `--json`. The exit code is 0
whenever wsx could report, with divergence too: `wsx check` is the command whose exit code judges
the repository. A run that cannot report exits 2 to 6 with the kind in
[exit-codes.md](exit-codes.md).

### Branches, remotes and counts

| Field | Meaning |
|---|---|
| `configured` | Whether the repository's own config names the workspace branch (`wsx.sourceBranch`). When false, wsx found exactly one candidate branch and reports on that one |
| `workspace` | The workspace branch: its `branch` name and the commit at its `tip` |
| `integration` | The integration branch: its `branch` name, the full `ref` wsx reads, and that ref's `tip` |
| `base_remote` | The remote the integration branch is read from; null (`none` in the report) without one |
| `push_remote` | The remote PR branches are pushed to; null without one |
| `ahead` | The commits the workspace tip has and the integration tip lacks |
| `behind` | The commits the integration tip has and the workspace tip lacks |
| `history` | What makes the two counts differ from the full history's: `shallow` and `grafted`, each true or false |
| `staleness` | How old the integration ref is (below) |
| `hooks` | What the check made of `core.hooksPath` (below) |
| `problems` | What `wsx check` reports (see [Divergence](#divergence)) |
| `worktrees` | Every worktree (see [Worktrees](#worktrees)) |
| `cuts` | Every cut (see [Cuts](#cuts)) |

`ahead` and `behind` are the numbers git itself gives for the two tips. In a shallow repository git
counts only the commits that are there, and in one with a graft file it follows the grafts, so the
numbers can differ from the full history's. The report says so beside them:

```text
commits: 1 ahead of refs/remotes/origin/develop, 1 behind (the history is shallow, so only the commits present are counted)
```

`staleness` holds times and no judgement: an old integration ref is never a problem. `applies` is
false when the integration branch is a local one, which is not fetched, and `reason` then says so.
Times are in seconds since 1970, ages in seconds.

| Field | Meaning |
|---|---|
| `ref_moved_at`, `ref_moved_age_seconds` | When the integration ref last moved, from its reflog, and how long ago |
| `ref_moved_reason` | Why that time is not known, else null |
| `fetched_at`, `fetched_age_seconds` | When git last fetched, from `FETCH_HEAD`, and how long ago |
| `fetched_reason` | Why that time is not known, else null |

`hooks` says whether the check judged the hook files under `core.hooksPath`. When `checked` is true,
`path` is the directory it judged. When it is false, `reason` says why (no path is set, or the path
is outside the commits wsx reads) and `path` is the value, or null for none. A path that is not
checked is no problem.

### Divergence

The report gives the number of problems and points to `wsx check`, which lists them. The JSON
`problems` are the objects `wsx check --json` gives: a `kind`, a `path` and a `detail`, which is
null for a kind that needs none. Declarations are entries of `.wsx.conf` on the workspace branch.

| `kind` | Meaning | Fix |
|---|---|---|
| `undeclared_added` | Only the workspace branch has the path, and no entry covers it | Declare it `only <path>`, or `shared <path>` to publish it (see [cut.md](cut.md#declaring-shared-paths)) |
| `undeclared_modified` | The workspace branch changes a shared file | Move the change to the integration branch, or declare `modified <path>` |
| `undeclared_deleted` | The workspace branch deletes a shared file | Restore it, or declare `modified <path>` |
| `stale_only` | An `only` entry's path is on the integration branch | Remove the entry, or take the path off the integration branch |
| `stale_modified` | A `modified` entry's path is the same on both branches | Remove the entry |
| `redundant_builtin` | wsx already treats the path as personal; `detail` names what covers it | Remove the entry |
| `hook_not_executable` | A hook file under a tracked `core.hooksPath` is not executable at the workspace tip; `detail` says what it is | Commit it executable |

When the workspace branch has not merged the integration tip, a difference can be a change made
there. Run `wsx sync` first.

### Worktrees

`worktrees` lists every worktree git lists, the main one first. **A branch no worktree holds is not
listed, even one `wsx new` made.** It appears only under `cuts`, if a record there names it.

| Field | In the report | Meaning |
|---|---|---|
| `path` | first on the line | The worktree's directory |
| `main` | `main` | Whether it is the main worktree |
| `branch` | after the path | The branch checked out there, or that a rebase or bisect there started on; null (`no branch`) for a detached or bare worktree |
| `rebasing` | `rebasing` | Whether a rebase there is rewriting the branch. git detaches HEAD meanwhile; `tip` is the branch before the rebase |
| `bisecting` | `bisecting` | Whether a bisect there started on the branch. HEAD is on the commit under test meanwhile; `tip` is the branch's own |
| `tip` | | The branch's commit; null without a branch or before its first commit |
| `locked` | `locked` | Whether the worktree is locked |
| `prunable` | `prunable` | Whether git would prune it, which it never does with a locked one |
| `missing` | `directory missing` | Whether its directory is gone, prunable or not; null (`directory not readable`) when wsx cannot tell |
| `missing_reason` | | Why wsx cannot tell, such as `Permission denied`, else null |
| `recorded` | `made by wsx` or `not recorded` | Whether `wsx new` recorded the branch |
| `merged` | `merged` or `not merged` | Whether the workspace branch contains the branch; null when not judged |
| `landed` | `landed (<method>)`, `no changes of its own` or `not landed` | Whether its changes are on the integration branch; null when not judged |
| `not_judged` | `not judged: <reason>` | Why `merged` and `landed` are null, else null |
| `cuts` | `cut to <branch>` | The PR branches cut from the branch, each the `pr_branch` of an entry of the top-level `cuts` |
| `cut_from` | `cut from <branch>` | The source the branch was cut from, when it is a PR branch `wsx cut` made |

A directory that is missing or that wsx may not read never fails the run. This is part of a report on the same repository later on:

```text
  /tmp/look: no branch
    not judged: no branch is checked out
  /tmp/pr: feature/login-pr (not recorded)
    not judged: wsx has no record of the branch
    cut from feature/login
  /tmp/project/.worktrees/feature/search: feature/search (prunable, directory missing, made by wsx)
    not merged, not landed
    cut to review/search, source moved since the cut
  /tmp/spike: spike (locked, directory missing, not recorded)
    not judged: wsx has no record of the branch
```

`recorded` comes from the record `refs/wsx/new/<branch>` (see
[worktree.md](worktree.md#the-record)), never from the branch's name. A record git cannot read shows
as not recorded, which is how `wsx rm` treats it.

### Merged and landed

`merged` and `landed` are the two questions `wsx rm` asks before it removes a branch. They are
separate: a branch can be landed by its pull request and never merged with `wsx land`, or the other
way round. `landed` is judged against the integration branch as last fetched, so after a recent
merge run `wsx sync` first. It is one of:

| `landed` | Meaning |
|---|---|
| `no_changes` | The branch has no non-personal change of its own, so there was nothing to land |
| `content` | Every path it changed is the same on the integration branch |
| `squash` | Its combined change is one integration commit |
| `merge` | Its own commits are on the integration branch |
| `commits` | Each of its commits matches an integration commit, as after a rebase merge |
| `not_landed` | Some of its changes are not there |

The exact rules are in [worktree.md](worktree.md#the-landed-check). Both fields are null together
when the branch was not judged, and `not_judged` gives the reason:

| `not_judged` | Meaning |
|---|---|
| `no_branch` | No branch is checked out there |
| `unborn` | The branch has no commit yet |
| `unrecorded` | wsx has no record of the branch, so it does not know where it started |
| `shallow_history` | The repository is shallow, and the missing commits could change either answer |
| `timed_out` | A git command of the check, or the one that asks which branch a detached worktree holds, ran into wsx's time limit; other branches are still judged |
| `missing_objects` | The repository is a partial clone and an object the check needs is not in it: the clone left it out, or it is damaged. `status` fetches nothing and cannot tell which; other branches are still judged |
| `worktree_unreadable` | git lists no branch there, and wsx may not read the worktree to see whether a rebase or bisect detached it from one, or the directory has no `.git` or holds another repository; the report says `branch not known` |

In a treeless clone (`--filter=tree:0`) `status`, `doctor` and `wsx check` can refuse instead,
with the error kind `partial_clone_trees_missing` and exit 6: they compare the trees of the two
branches, which such a clone can lack after a plain `git fetch`, and read them without fetching.
The message names the object that is not there and the one git command that fetches the trees of
the ref that lacks one, which git runs and wsx does not: the integration ref, or, when the
missing tree is the workspace branch's (in a bare clone, after `git clone -n`, or after a fetch
moved the branch), `refs/heads/<workspace branch>`. When both lack trees, the second run names the
other. The refusal is the same in a
clone that is not configured for wsx: until the tree is there, wsx cannot tell whether `.wsx.conf`
is in it. A treeless clone leaves files out too: when `.wsx.conf` itself is not there, the error is `manifest_unreadable`,
which names no command; `git cat-file -p <workspace branch>:.wsx.conf >/dev/null` fetches it.

```text
$ wsx status
wsx status: this repository is a partial clone that does not hold a tree wsx has to read (tree of 2e17...: An object with id afdb... could not be found), and wsx fetches nothing itself.
Fetch the trees of refs/remotes/origin/develop with git, then run this again:
	git ls-tree --full-tree -r -t refs/remotes/origin/develop >/dev/null
```

A null is not a "no". Neither check reads grafts, so in a grafted repository the counts can follow a
history that `merged` and `landed` do not.

### Cuts

`cuts` lists every record under `refs/wsx/cut/` (see [cut.md](cut.md#the-record)), whether or not a
worktree holds either branch. A cut belongs to the branch its record names as the source, whatever
the PR branch is called. A branch can have several cuts, and can itself be a PR branch.

| Field | In the report | Meaning |
|---|---|---|
| `pr_branch` | `cut to <branch>` | The PR branch |
| `pr_branch_exists` | `PR branch gone` when false | Whether that branch still exists |
| `source` | the branch the line is under | The branch it was cut from |
| `source_tip` | | The source's tip when it was cut |
| `source_exists` | `branch gone` when false | Whether the source still exists |
| `source_moved` | `source moved since the cut` when true | Whether the source's tip is another commit now; null when the source is gone |

The report shows a cut under its source's worktree, and one whose source is in no worktree at the
end:

```text
cuts of branches in no worktree:
  feature/export: cut to feature/export-pr
  feature/search: cut to review/search, PR branch gone, source moved since the cut
```

A cut record wsx cannot read stops the run with exit 5 and the kind `cut_record_invalid`, because
leaving the cut out would be a wrong answer. The message shows how to inspect and remove the record.
A symbolic link to a directory below `refs/wsx/cut/` stops it in the same way, since git would leave
out a broken record behind it without saying so.

A branch ref git cannot read stops the run too, with exit 6 and the kind `git_failed` or
`git_bad_output`, when a worktree is on the branch or a cut record names it. "Gone" and "no commit
yet" are said only of a branch that is really not there. For a branch a cut record names, a ref
to a commit that is not in the repository is refused in the same way, not reported as moved.

## wsx doctor

```text
$ wsx doctor
wsx doctor: hook.wsx-pre-commit and hook.wsx-pre-push are not registered; run wsx install-hooks
wsx doctor: undeclared change to a shared file: README.md (move it to the integration branch, or declare: modified README.md)
wsx doctor: 2 problems
```

Doctor collects every problem in one run, in this order:

1. the Git version;
2. the registration of wsx's two hooks;
3. a hook event Git has turned off;
4. the push guard turned off with `WSX_SKIP=1`;
5. the integration ref;
6. what `wsx check` reports, in its order, so a clean doctor means a clean check.

Each problem is a line on stderr with its fix, and the verdict goes to stdout, or to stderr with
`--json`. A healthy repository prints only `wsx doctor: healthy, no problems found`, and before it
the notices `wsx check` prints, when they apply: that `wsx.sourceBranch` is not set, and that
`core.hooksPath` was not judged. A notice is not a problem and does not change the exit code. A
repository that is not configured for wsx is not called healthy, because the guards check nothing
there: with no problem its verdict is
`wsx doctor: no problems found; this repository is not configured for wsx`, still with exit 0, and
the object says so only through `configured`, which is false. When
the workspace branch has not merged the integration tip, check's advice to run `wsx sync` first
comes before the differences.

| Exit | When |
|---|---|
| 0 | No problem, and every check ran; also in a repository that is not configured |
| 1 | A problem was found or a check was skipped |
| 2 to 6 | Doctor could not diagnose: a usage error, no single workspace branch, an invalid setting or manifest, a refused repository, or a git failure, with the code and kind `wsx check` gives ([exit-codes.md](exit-codes.md)) |

| Field | Meaning |
|---|---|
| `configured` | As for status; null when a problem kept it from being read |
| `git` | The installed Git: its `version` as Git prints it, vendor suffix included |
| `registration` | The hook registration: `absent`, `exact` (registered) or `conflict`; null when it was not read |
| `hooks` | As for status, about `core.hooksPath`; null when it was not read |
| `problems` | The problems, in the order above |
| `skipped` | The checks that did not run |

### Problems

| `kind` | Meaning | Fix | Fields |
|---|---|---|---|
| `git_runtime` | Git is older than 2.55 | Install a newer Git | `found`, `required`, `affects` |
| `git_config_hooks` | Git is older than 2.54 | Install a newer Git; 2.55 meets both | `found`, `required`, `affects` |
| `hooks_not_installed` | Neither wsx hook is registered | `wsx install-hooks` | `fix`, that command |
| `hooks_conflict` | Records under wsx's hook names are not its registration | The steps doctor prints, in order. When one has to be done by hand, they are only those steps and `wsx doctor` again. Otherwise they are commands: they remove both sections where they are set, then run `wsx install-hooks` (see [guard.md](guard.md#what-gets-registered)) | `records` |
| `hook_event_disabled` | Git has every hook of the event turned off, so it skips wsx's hook too | The command in `fix`, or by hand when it is null | `event`, `key`, `scope`, `origin`, `fix` |
| `guard_bypassed` | `WSX_SKIP=1` is set where doctor runs, so `wsx pre-push` checks nothing there; no other value does that, and `wsx pre-commit` does not read it | Take the variable out of the environment where it was set | `detail`, both in words |
| `base_ref_missing` | The integration ref is not in this repository | Fetch it with the command in `fix`, or correct `wsx.baseRef` | `tried`, `remote`, `fix`, `detail` |

Every other `kind` is one of the seven in [Divergence](#divergence), with the same `path` and
`detail`.

In `base_ref_missing`, `tried` lists the full name of every ref looked for, `remote` is the base
remote or null, and `detail` is the whole message. `fix` is null without a remote, or when the
remote's name cannot safely go in a command: one no shell quoting carries, or one that starts
with `-`, which git would read as an option. For such a name `detail` says what to do in words
and holds no command with the name in it. The other commands follow the same rule: where a
name has no safe form, the command is left out or holds a placeholder such as `<remote>`, and the
step is said in words. Doctor never runs the fetch. A ref that is there but old is no problem.

Only the command lines wsx prints are meant to be pasted. A sentence that names a branch, a remote
or a path is not: it can still hold shell syntax from that name. A command with a `<placeholder>`
in it, such as `git remote set-head <remote> --auto`, has to be filled in first: pasted as it is,
a shell reads `<` and `>` as redirections.

Each of the `records` of a `hooks_conflict` gives the `key`, its `scope` and `origin` as git reports
them, and why it is a `conflict`. Neither output ever holds the record's value.

| `conflict` | Meaning |
|---|---|
| `foreign` | Not one of wsx's four records, or one with another value |
| `other_origin` | One of the four, set outside the repository's own config file |
| `repeated` | One of the four, set more than once |
| `partial` | One of the four, while another is missing |

`scope` is `system`, `global`, `local`, `worktree`, `command`, `submodule` or `unknown`.

### A hook event Git has turned off

Git skips every hook of an event while `hook.<event>.enabled` is false, wsx's included. Doctor
reads the two keys that matter to wsx, `hook.pre-commit.enabled` and `hook.pre-push.enabled`, over
every config the worktree it runs in sees, as git does: the last record that holds a boolean
decides. A `hook_event_disabled` problem gives the `event` (`pre-commit` or `pre-push`), the
`key`, and the `scope` and `origin` of the deciding record.

```text
$ wsx doctor
wsx doctor: Git runs no pre-push hook here, so wsx's does not run: hook.pre-push.enabled is off (local, file:.git/config); to turn the event on, run git config --local --replace-all hook.pre-push.enabled true, then wsx doctor again
wsx doctor: 1 problem
```

A value is off when git reads it as false: `false`, `no`, `off`, an empty value or a zero, in any
case. Doctor has git read it, since which forms of a number it takes, such as `0b0`, depends on how
git was built. Git ignores a value that is no boolean, and so does doctor. The event name is matched as
written: git does not read `[hook "PRE-PUSH"]` as this key, and neither does doctor.

`fix` sets the key to true where git reads it after the deciding record: in the repository's own
config for a record there or in a global or system file, which is left as it is, and with
`--worktree` for a record in the worktree's `config.worktree`. It is null for a record in an
included file or one given for one command only, with `git -c` or `GIT_CONFIG_COUNT`; change
that by hand. Doctor never runs the command, and `wsx install-hooks` neither reports nor changes
these keys.

A record with no value (`enabled` alone on its line) is not reported: git stops with an error on
it, so no commit or push goes through unchecked.

In a bare repository doctor reads an event key set for one command only as it does in a worktree,
and reports it with a null `fix`. It does not see a hook record (`hook.wsx-pre-*`) set that way
there; `wsx install-hooks` run in the same way does, and refuses it.

Git documents `hook.<event>.enabled` from 2.55.0. Below 2.55 doctor reads no config, so it never
says an event is off on a Git that does not have the key.

### The two Git requirements

| `kind` | `required` | `affects` |
|---|---|---|
| `git_runtime` | 2.55 | every Git-backed command |
| `git_config_hooks` | 2.54 | `wsx install-hooks`, because older versions do not run hooks named in the config |

Git 2.54 misses the first and 2.53 misses both. `found` is the version as Git prints it, and one wsx
cannot read misses both. Below 2.55 doctor runs `git --version` and nothing else, and it is the only
Git-backed command that reports the old version instead of refusing with exit 6:

```text
$ wsx doctor
wsx doctor: Git 2.55 or newer is required for every Git-backed command; found 2.53.0
wsx doctor: Git 2.54 or newer is required for wsx install-hooks; found 2.53.0
wsx doctor: hook_registration was not checked: wsx runs only git --version on a Git older than 2.55
wsx doctor: base_ref was not checked: wsx runs only git --version on a Git older than 2.55
wsx doctor: divergence was not checked: wsx runs only git --version on a Git older than 2.55
wsx doctor: hook_modes was not checked: wsx runs only git --version on a Git older than 2.55
wsx doctor: 2 problems, 4 checks skipped
```

### Skipped checks

Each entry of `skipped` has the `check`, the kind of the problem it was `blocked_by`, and a
`reason`.

| `check` | What it covers | Blocked by |
|---|---|---|
| `hook_registration` | wsx's hook records | `git_runtime` |
| `base_ref` | Whether the integration ref exists | `git_runtime` |
| `divergence` | Undeclared differences and stale entries | `git_runtime`, `base_ref_missing` |
| `hook_modes` | `hook_not_executable` | `git_runtime`, `base_ref_missing` |

A run with a skipped check exits 1 and never reads as healthy, because nothing is known about what
it did not look at. Fix the problem that blocked it and run doctor again:

```text
$ wsx doctor
wsx doctor: hook.wsx-pre-commit and hook.wsx-pre-push are not registered; run wsx install-hooks
wsx doctor: wsx.baseRef = develop, but refs/remotes/origin/develop does not exist, and wsx does not fall back to another branch.
wsx.baseRef is a bare branch name resolved on the base remote (wsx.baseRemote, default origin), so origin/develop means a branch literally named that.
If the branch exists there, fetch it:
  git fetch origin
wsx doctor: divergence was not checked: it needs the integration ref, which does not exist here
wsx doctor: hook_modes was not checked: it needs the integration ref, which does not exist here
wsx doctor: 2 problems, 2 checks skipped
```
