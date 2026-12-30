# wsx init

`wsx init` sets up a workspace branch that has no `.wsx.conf` yet. It proposes the manifest that
declares the branch's personal paths and the four settings wsx reads, and with `--apply` it commits
the manifest on the workspace branch and writes the settings to local config. It never prompts,
never opens an editor and never fetches. Exit codes are in [exit-codes.md](exit-codes.md), and the
`--json` object in [json/init.v1.schema.json](json/init.v1.schema.json).

init requires Git 2.55 or newer, as every Git-backed command does. With an older Git it exits 6
(`git_too_old`) after running only `git --version`.

## What it does

`wsx init` alone is a preview. `wsx init --dry-run` is the same preview, asked for explicitly.
Neither writes anything: no ref, config, index entry, working file, lock or temporary worktree.
`--apply` is the only way to write, and `--apply` with `--dry-run` is a usage error (exit 2).
`--accept-existing-manifest` accepts a `.wsx.conf` already on the workspace tip that this run did
not write, so a run without declaration flags may complete its keys ([Running it
again](#running-it-again)).

The preview shows:

- the four settings, each with its source;
- the integration ref and commit it compared, and the workspace tip;
- every path the two branches differ at, with its status (added, modified or deleted; a path whose
  type changed is shown as modified) and its classification: `only`, `modified`, built-in, or
  unclassified with the flag that would declare it;
- every declaration init cannot accept, and why;
- what applying would do with each of the four keys: write it, keep it, a conflict, or not write
  it because the setting resolves to nothing;
- the proposed `.wsx.conf`, byte for byte (with `--json`, the `proposal` member);
- the next command to run.

Hook-mode problems `wsx check` would report, and a config lock the read happened to see, are listed
under "information (does not block init)". They never change the outcome.

## Settings

| Setting | Key | Flag |
|---|---|---|
| Workspace branch | `wsx.sourceBranch` | `--workspace <branch>` |
| Integration branch | `wsx.baseRef` | `--base-ref <branch>` |
| Base remote | `wsx.baseRemote` | `--base-remote <remote>` |
| Push remote | `wsx.pushRemote` | `--push-remote <remote>` |

Without a flag, init resolves each setting by the rules every other command uses. The preview shows
each one with its source:

- `flag`: given on the command line.
- `config`: the key is already set.
- `inferred`: the workspace branch, when exactly one local `workspace/*` or `personal/*` branch
  exists; the integration branch, from the chain `develop`, then `next`, then the base remote's
  default branch.
- `default`: a remote that defaults to `origin`.
- `none`: a remote that resolves to nothing, with no flag, no key and no `origin`. init never writes
  that key, and it never counts as missing.

With no workspace branch candidate, or several, init exits 3, lists the candidates and names
`--workspace`: `wsx init --workspace <branch>`.

init refuses a workspace branch the commit guard protects, with `workspace_protected` (exit 4),
in the preview and with `--apply`, before anything is written. The protected branches are the
ones [guard.md](guard.md#protected-branches) describes: the integration branch and the base
remote's default branch, or the `wsx.protectedBranches` list when it is set, read with the base
remote init resolves. Membership is exact (`main-notes` beside a protected `main` is not refused),
and one empty `wsx.protectedBranches` assignment turns the refusal off. The integration branch
itself keeps its own error, `workspace_is_integration`.

init also refuses with `workspace_may_be_default` (exit 4), in the preview and with `--apply`,
before anything is written, when `wsx.protectedBranches` is unset and the base remote's default
branch is unknown, in two cases. In the first, the workspace branch exists on the base remote while
`refs/remotes/<remote>/HEAD` is missing or names no existing branch (operator decision D-35). In
the second, that HEAD names `refs/remotes/<remote>/<workspace branch>`, which does not exist: the
one positive sign that the branch is the remote's default (operator decision D-36). Either way the
branch may be the remote's shared default branch, which init cannot rule out. Run
`git remote set-head <remote> --auto` to record the default branch, or set `wsx.protectedBranches`
to list the remote's default branch, then run init again. That list replaces the default protected
branches ([guard.md](guard.md#protected-branches)), so it must name every branch to protect: a
value that omits the default branch leaves it unprotected for init and the commit guard. A
workspace branch that is neither on the base remote nor named by its HEAD is unaffected, and one
already pushed there needs that command once. The commit guard's protected set is unchanged and
still guesses no branch.

Only the command lines wsx prints are meant to be pasted. A sentence that names a branch, a remote
or a path is not: it can still hold shell syntax from that name. A command with a `<placeholder>`
in it, such as `git remote set-head <remote> --auto`, has to be filled in first: pasted as it is,
a shell reads `<` and `>` as redirections.

`--base-ref` takes a bare branch name, such as `next`, never `upstream/next`. When the value starts
with a configured remote and a slash, the ref it names does not exist and that remote's branch does,
init refuses with a usage error that suggests the bare name:

    --base-ref takes a bare branch name: <ref> does not exist, but refs/remotes/<remote>/<branch> does; use --base-remote <remote> --base-ref <branch>

Any other value keeps its literal meaning: a branch literally named `origin/develop` is that branch.

init is offline. It compares with the integration ref as it is now, the same ref `wsx check` reads
(`refs/remotes/<base-remote>/<integration>`, or the local branch when there is no base remote), and
it never fetches. Run `git fetch <base-remote>` first for an up-to-date comparison. A missing ref
fails with `base_ref_missing` or `no_integration_branch` (exit 4).

## Classification

The difference set is exactly what `wsx check` judges for the same workspace and integration
branches, computed by the same code, so a manifest init accepts is one `wsx check` passes. The
built-in personal paths, `.wsx.conf` and the worktree directory (`wsx.worktreeDir`), need no entry.

- An added path is declared `only`. `--only <path>` declares the path, or a directory above it, as
  workspace-only. An `only` entry must not cover any path the integration branch has: declaring a
  shared file personal would drop it from every PR. Such an entry is refused as `hides_shared_path`
  with the paths it would hide (the first 20, and how many in all).
- A modified, type-changed or deleted shared path is declared `modified`. `--modified <path>` must
  name exactly that path, never a directory above it (`not_a_changed_path`).
- `--only`, `--modified` and `--preset` can each be given more than once; every other flag at most
  once. Each value is normalized as a manifest path, and one no manifest line can hold is a usage
  error naming the flag.
- Every entry must cover at least one path the branches differ at (`covers_nothing`). An exact
  repeat, or an `only` entry inside another `only` entry, is `redundant`. An entry a built-in path
  already covers is `redundant_builtin`. A `modified` entry inside or around an `only` entry is
  `overlap`.
- init reports every problem at once, every unclassified path and every invalid declaration, rather
  than stopping at the first. Any of them blocks every write.

init is stricter than `wsx check` on nesting and on entries that cover nothing. `wsx check` judges a
manifest already committed and tolerates some entries init will not write, so an edited manifest
that `wsx check` would accept can still be refused by init. Hook-mode problems, such as
`hook_not_executable`, are information only: the preview reports them and they never block.

The proposal lists the `only` entries first, then the `modified` ones, each group sorted by path
bytes, one line per entry: the keyword, one space and the path as the manifest encodes it. Its bytes
must read back as the same entries (`round_trip`) and fit the manifest limit of 64 KiB
(`too_large`). init never writes a `shared` entry.

## Presets

`--preset agents` and `--preset gsd` propose `only` entries for well-known top-level names. A preset
proposes a name only when the workspace branch adds a path under it and the integration branch has
no such name, so a preset never hides a shared path. Presets match path names only and never read a
file's contents. A preset entry joins the `--only` declarations and is judged with them: one that
repeats an explicit `--only` is `redundant`.

`agents` proposes these names:

- `.agents`, `.bg-shell`, `.claude`, `.codex`, `.cursor`, `.gemini`, `.mcp.json`, `.omx`,
  `.opencode`
- `AGENTS.md`, `CLAUDE.local.md`, `CLAUDE.md`, `GEMINI.md`, `skills-lock.json`

`gsd` proposes `.planning` and each top-level name starting with `.gsd`, one literal entry per
matching name, because the manifest has no globs.

The agents preset matches these names as paths, `.claude` and `.codex` included, and wsx never
reads inside them (IF-02): it takes each name from the tree diff and asks the integration branch
only whether that name exists there. A name matches only as the whole first component of a path, so
`.claude-notes` is not proposed.

## Edited proposal

`--manifest <file>` reads a complete proposed manifest instead of building one: save the preview's
proposal, edit it, and pass it back. It cannot be combined with `--only`, `--modified` or
`--preset` (usage error, exit 2), so there are no merge rules. Each line of the file is parsed on
its own, so every line that does not parse is reported (`unparsable`, with its line number), and
every other rule above applies to its entries. A `shared` line is refused (`shared_entry`). The
file's bytes are committed verbatim, comments and order included.

`--manifest` is the only way to declare a path that starts with `-`, since no flag value can carry
one. When the file leaves paths unclassified, the preview lists the lines to add to it.

## Apply

`wsx init --apply` recomputes the whole preview from scratch: the settings, the integration commit,
the difference set, the classification and the manifest bytes. Nothing is saved from an earlier
preview to go stale. Before writing anything it refuses, in this order: unclassified paths, invalid
declarations, a config record that blocks a key init would write (any scope, named with its scope
and origin), and the config's lock file while a key is to be written. A key already set to the same
value is left alone.

The manifest commit comes first and the keys after it, because a repository with `wsx.sourceBranch`
set and no manifest fails closed everywhere. The commit goes through `git`, so your hooks and commit
signing apply, and its message is always:

    chore(wsx): add workspace manifest

    Written by wsx init: the workspace's personal paths.

    Wsx-Init-Run: <id>

where `<id>` is unique to each run, as the paragraph on how init names its own commit explains.

How init commits depends on where the workspace branch is:

- **Checked out in a worktree (the holder path).** init refuses when that worktree is in the middle
  of a merge, rebase, cherry-pick, revert, am or bisect, or already has a `.wsx.conf` of its own,
  untracked, ignored or only staged. Otherwise it writes `.wsx.conf` there, stages that one path and
  commits it with `git commit --only`, so every other staged change, unstaged edit and untracked
  file stays as it was.
- **Checked out nowhere (the temporary path).** init commits in a detached temporary worktree under
  `<git common dir>/wsx/init`, then prepares one ref update that expects the tip the preview read.
  While Git holds the prepared lock, init checks that the exact workspace ref is still direct at
  that tip and that no worktree holds the branch. It commits the ref update only after both checks
  pass and removes the temporary worktree.
- **Checked out in more than one worktree.** init refuses with `checked_out_twice` (exit 5), as every
  command does.

init stages and commits in the standard index of the worktree it commits in. If you run it with
`GIT_INDEX_FILE` naming another index, that index is neither used nor changed when init commits the
manifest, so it does not gain the `.wsx.conf` entry. Add the file to that index before you commit
from it again, or that commit removes the manifest.

After the commit, init verifies it: its only parent is the tip it revalidated, it adds `.wsx.conf`
and nothing else, and the file holds exactly the proposal. Only then does it write the keys, with
the config locked (`config.lock`) while it does. Under the lock, init checks every resolved key,
including those that matched at preview. If a competing value appears, the manifest commit stays
published and init writes no config keys. A matching value supplied meanwhile is reported as
`keep`. When all keys still match and no publication is needed, init checks them without taking
the lock. A commit that fails verification is `hook_changed_commit`, and no key is written.

On the holder path there is a short window that no expected old value covers.
`git commit --only` moves the branch itself and takes no expected old value, so init re-checks the tip just
before its commit, and a move by another writer in the short window after that check is caught only
after the commit. init then refuses with `workspace_moved`, writes no key, and leaves its commit on
top of the other writer's commit. To recover, undo init's commit with `git reset` (while it is
unpublished) or `git revert`, or run init again with the same flags: their proposal matches that
commit's manifest, so the rerun completes the keys (a rerun without declaration flags needs
`--accept-existing-manifest`, as [Running it again](#running-it-again) describes).

On the temporary path, a missing or moved ref refuses with `workspace_moved` before publication.
A symbolic workspace ref refuses with `symbolic_ref` (exit 5) and names the alias and its target.
Both refs, existing work and config are preserved. If publication loses Git's acknowledgement,
init proceeds to the config keys only when a fresh exact read confirms that the workspace ref
directly holds the intended new commit. Otherwise it reports the publication error and leaves
config untouched. The ref update may already have committed in that case.

The same window covers a branch switch in the holder worktree. init reads the worktree's HEAD just
before its commit. A switch to another branch, or a detached HEAD, before that read refuses
`holder_switched` with nothing committed. That refusal and a rejected commit both use the holder's
[rollback and recovery procedure](#recovering-after-holder-rollback).
After the commit, init checks the workspace branch's commit and the holder's HEAD. An ordinary
switch after git committed on the workspace branch leaves the verified commit there and init writes
the keys. A switch to a proven unborn branch also reports `applied` (exit 0) when the workspace
commit verifies and the config checks pass. An unborn holder has no competing commit, so init uses
the workspace evidence for `workspace_moved`, `holder_switched` and `hook_changed_commit` as well.
If the workspace branch holds the proposal on a moved parent, init reports
`workspace_moved` and names that commit only when its message carries this run's `Wsx-Init-Run` line.
If a competing writer published a matching manifest on the workspace branch while this run's commit
is provable on the switched holder, init reports `holder_switched` and leaves the keys untouched.
A switch after the first read and before `git commit --only` reads
HEAD, or during the commit a switch to a branch at the workspace tip's own commit, commits
`.wsx.conf` on the branch switched to, which may be a shared one. A commit there that is init's is
named in `holder_switched` with that branch, even when a hook also changed the workspace branch, and
no key is written. To recover, remove that commit from that branch (`git revert`, or `git reset`
while it is unpublished), switch the worktree back to the workspace branch, and run init again.
Closing this window would need a ref update that expects
the revalidated tip, which the holder path does not use (operator decision D-32).

### Recovering when init cannot confirm the holder after a commit

Before staging and again before committing, init requires the holder's immediate HEAD to name the
direct workspace branch. A holder already using a live alias therefore refuses before staging.

After Git commits, init samples the immediate holder HEAD and the state of its branch twice. A branch must be absent
in both samples to count as unborn. For a detached HEAD, init compares the commit IDs. These
reads can detect a change between samples and take no lock. A symbolic branch alias can resolve
to a missing branch while the alias still exists. Use the command init prints to inspect the
immediate target with `symbolic-ref -q --no-recurse HEAD`. Its `env -u` prefix clears inherited
Git repository overrides so the command inspects the holder.

When the holder's branch is an alias, the read fails, or the observations disagree, init refuses
with `holder_switched` (exit 1) and `refusal.committed` is `true` because Git already committed.
The message explains what init could verify about the workspace and leaves all config keys
untouched. If the workspace commit verifies and its message has this run's exact `Wsx-Init-Run`
line, both `commit` and `refusal.commit` identify it. A matching workspace manifest without that
proof is reported without a commit ID. Both fields are also null when no workspace commit verifies.

Inspect the holder's immediate HEAD and the workspace tip. Once the holder read problem is resolved,
if the workspace tip still contains the intended manifest, rerun init with all the original flags,
including `--workspace`, `--base-ref`, `--base-remote` and `--push-remote`: no key was written, so
init resolves each setting again. A rerun without declaration flags needs
`--accept-existing-manifest` as described in [Running it again](#running-it-again).

### How init attributes commits

init names a commit as its own, in `holder_switched`, `workspace_moved` or `hook_changed_commit`,
only when its message carries this run's `Wsx-Init-Run` line.
Every manifest commit init makes, on either path, ends with the line `Wsx-Init-Run: <id>`
(operator decision D-34), where `<id>` is 32 lowercase hex digits, the 128 bits init reads from
`/dev/urandom` once per apply (operator decision D-36, amending D-34's id). When that read fails or
comes up short, init stops with error kind `io` (exit 6) before it commits or writes anything, and
it never falls back to a fixed id. init reads the message from the commit object after the commit, with
replace refs, grafts and the shallow file ignored, and a commit is this run's only when one of its
lines is exactly that line: another run's id, a prefix of it, or a line that only starts with it
does not count. init sets no environment variable for git and reads no reflog to name a commit. A
commit's shape alone is never enough, because another branch can hold a byte-identical manifest
commit. A HEAD commit in `holder_switched` must also add exactly `.wsx.conf` holding the proposal to
its one parent.

A copy made before the run, and an earlier run's commit, cannot carry this run's line, whatever a
hook does with it (cherry-pick, `commit -C`, amend, `am`), so neither is ever named. init names no
holder-path commit, and keeps the refusal's kind, when the commit's message does not carry the line
(a commit-msg or prepare-commit-msg hook that drops it) or when reading the commit fails. Reflogs
play no part: with no reflogs at all init still names its own commit, and an expired or unreadable
reflog changes nothing. When no commit is named, the refusal says that init cannot attribute the
commit to itself, or cannot tell which commit is its own; look for the commit with `git reflog` in
that worktree, or with `git log` on the worktree's branches.

Proving the commit this way has consequences, which operator decision D-34 accepts:

- the manifest commit on the workspace branch carries the extra `Wsx-Init-Run` line;
- a hook that copies or amends init's own commit from this run gets that commit named, since it
  carries this run's line and change;
- a commit-msg or prepare-commit-msg hook that drops the line makes init name no commit;
- with no reflogs at all, init names its commit.

### Recovering after holder rollback

After a rejected commit (`commit_failed`) or a switch caught before the commit
(`holder_switched` with `committed: false`), init checks that the workspace ref still directly
names the revalidated tip and that the current checkout does not track `.wsx.conf`. init
writes the blob it stages itself, and Git adds the entry only where the path has none, so init
knows its own entry and does not replace a file another process staged there first. It removes an
index entry only while it is an ordinary file holding that blob. Git compares the blob and removes
the entry under one index lock, and init reads the index again afterwards, so an entry with other
content that another process or a hook staged stays, and init reports it. init removes a regular
file only if the bytes match the proposal or the file still has the identity init created,
including after a hook edits it in place.

Some changes still go undetected:

- The checks of the branch, the checkout and the file are separate from the removal after them.
- An entry identical to init's counts as init's when it is staged over init's own, or when the Git
  that stages init's is stopped before it finishes. With an empty manifest that includes an
  intent-to-add entry. init's entry also stays init's with a skip-worktree or assume-unchanged
  flag, or with its executable bit changed between the check and the removal.
- After init checks that the path is free, an intent-to-add entry or a merge conflict another
  process records there is replaced when init stages its own.
- An entry staged after init's last read of the index is not reported. If another Git holds the
  index lock when init stages its entry, that Git can still stage `.wsx.conf` after init removed
  the file.

The same rollback runs when staging fails, or a step fails between staging and the commit's result,
such as a Git read. init then reports that step's own error (exit 6), and prints a warning with the
inspection commands below when anything may remain. An entry init cannot
read, or cannot confirm as its own, stays with the file.

A commit that runs past init's time limit, for example in a hook that hangs, is stopped and handled
the same way. Before you rerun init:

1. Stop any hook that is still running. init stops only Git, so the hook can still change the
   worktree or its index, even after the rollback.
2. Check for a leftover `index.lock`. If Git refuses to remove init's index entry because a stopped
   Git's lock remains, the entry and the file stay, and the warning carries Git's message about the
   lock. Remove the lock once no hook or Git process is using it.
3. Look for the commit. Git may already have made it, and init has not checked it for changes a hook
   made. Inspect the tip of the workspace branch by name (`git show refs/heads/<workspace branch>`),
   and the branch the holder worktree is on now. If the worktree switched branches while init ran,
   the commit can be on another branch, or on none if HEAD was detached, even when the worktree has
   switched back since. `git reflog` in that worktree can help find it when reflogs are on, and its
   message has a `Wsx-Init-Run` line unless a hook or the message cleanup settings dropped it. Once
   you are sure a commit there is init's, undo it on that other branch: move any `.wsx.conf` in the
   worktree aside first, because switching branches can overwrite an ignored file, then use
   `git revert <commit>`, or `git reset --soft HEAD^` while the commit is that branch's unpublished
   tip. A commit that is on no branch needs no undoing. Then switch the worktree back to the
   workspace branch. Steps 4 and 5 cover the workspace branch itself.
4. If the workspace tip has no manifest, move any leftover `.wsx.conf` away and unstage it once you
   have confirmed it is init's, then run init again.
5. If the workspace tip adds only the intended `.wsx.conf`, rerun `wsx init --apply` with all the
   original flags, including `--workspace`, `--base-ref`, `--base-remote` and `--push-remote`, to
   write the missing keys. If the original run had no declaration flags, add
   `--accept-existing-manifest`, as [Running it again](#running-it-again) describes.

When rollback finishes with nothing left behind, a commit rejection gives hook or signing retry
guidance. A pre-commit switch gives guidance to return the holder to the workspace branch and
retry. When work may remain, the refusal describes the evidence it found.

- The previous direct workspace tip could not be confirmed. A different tip, a missing ref,
  or a symbolic ref resolving to the same commit can all cause this result.
- A rollback step failed. The diagnostic identifies the failed step, and the file or index entry
  may remain.
- The holder's HEAD tracks the manifest. Rollback left the manifest path and index untouched.
- The index holds an entry init cannot confirm as its own: another blob or mode, an entry staged
  again after the removal, or any entry when Git exited without staging init's, or never
  started. Init left that entry and the working file as found.
- A different or non-regular file remains after the index check and cleanup.

In each of these cases, run the inspection commands printed for the holder where init attempted
the commit. The `env -u` prefix clears Git repository overrides inherited from the caller or hook.
The index reads in these commands use the holder's standard index, the only one init stages in.
For a linked holder at `/srv/worktrees/team's wsx`, the same three reads can run from any checkout
or subdirectory.

```sh
(
    holder_git() {
        env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE -u GIT_COMMON_DIR \
            -u GIT_OBJECT_DIRECTORY -u GIT_ALTERNATE_OBJECT_DIRECTORIES -u GIT_NAMESPACE \
            -u GIT_IMPLICIT_WORK_TREE -u GIT_GRAFT_FILE -u GIT_NO_REPLACE_OBJECTS \
            -u GIT_REPLACE_REF_BASE -u GIT_SHALLOW_FILE -u GIT_PREFIX -u GIT_CONFIG \
            -u GIT_CONFIG_PARAMETERS -u GIT_CONFIG_COUNT git -C '/srv/worktrees/team'\''s wsx' "$@"
    }
    holder_git --no-optional-locks status --short --branch
    holder_git ls-files --stage -- .wsx.conf
    holder_git ls-tree HEAD -- .wsx.conf
)
```

If the last command succeeds with empty output, the committed HEAD does not track `.wsx.conf`.
If it fails, tracked status is unresolved.
For a location that cannot be shell-quoted, such as a path with a newline, init displays the
C-quoted path for identification and describes the same checks in prose. Use those checks to
establish the state of the file and index before deciding how to prepare for a retry.

## Running it again

init never writes a second manifest. When the workspace tip already has a `.wsx.conf` that parses:

- with all four keys holding their values (or resolving to nothing), the preview and `--apply` both
  report `already_initialized` and exit 0, writing nothing;
- with some key unset, for example after an apply interrupted between its commit and its keys, the
  preview reports `keys_missing` (exit 0) and names `wsx init --apply` with the run's own flags as the
  next command, and `--apply` writes only the missing keys and reports `keys_completed` (exit 0),
  provided the run's declarations match the manifest or, with none, the run accepts it (below).

A rerun that gives declaration flags (`--only`, `--modified`, `--preset` or `--manifest`) builds the
proposal they produce and compares it with the tip's manifest (operator decision D-29). The two are
compared as sets of entries: comments, line order and a trailing `/` on a path do not count, while
a different keyword on the same path (`only notes` against `modified notes`) does, and declarations
that produce no entry differ from a manifest that has entries. When they differ, the preview is
`not_ready` and `--apply` refuses with `manifest_differs`, both exit 1, writing nothing; the JSON
member `manifest_difference` lists the entries only the tip's manifest has (`tip_only`) and those
only the run's declarations have (`proposal_only`), and the human report prints each with its
side. Only the user can say which side is right, so no init command is named next: rerun with
declarations that match the tip's manifest, change the manifest with a commit of your own, or
rerun without declaration flags. When they are equal, the rerun behaves as above. A rerun with no
declaration flag is not compared; it is described below.

A rerun with no declaration flag cannot tell whether the tip's manifest is the one you intended: a
hook, a hand edit or another tool may have written it (operator decision D-31). When some key is
unset, the preview still reports `keys_missing` (exit 0), but it warns on stderr that this run did
not write the manifest, names the commit that added `.wsx.conf` (found by following the workspace
branch's first parents, so a merge that brought it is the commit named), lists the manifest's
entries or says it has none, and names `wsx init --apply --accept-existing-manifest`, with the run's
value flags, as the next command. The JSON member `unconfirmed_manifest` holds that commit as
`commit`, which is null when a shallow clone ends before it; the member is null whenever no warning
is given. While the integration branch is unmerged, the next command stays the merge and the warning
ends with the acceptance command to run after it.

`--apply` without the flag then refuses with `existing_manifest_unconfirmed` (exit 1), writes
nothing and repeats the warning, with `refusal.commit` naming the same commit. With
`--accept-existing-manifest` it writes only the missing keys and reports `keys_completed`. init
never prompts: the flag is the acceptance, a plain switch that is not bound to a commit id. Resuming
an interrupted apply therefore needs either its original declaration flags, whose proposal matches
the manifest and needs no flag, or `--accept-existing-manifest`. A manifest with no entries needs
the acceptance too. With every key set, the run is `already_initialized` as above: no warning,
`unconfirmed_manifest` null, and the flag changes nothing. The flag with `--only`, `--modified`,
`--preset` or `--manifest` is a usage error (exit 2), because declarations are compared with the
manifest instead, and so is the flag on a workspace tip without a `.wsx.conf`, which has nothing to
accept.

Paths the tip's manifest leaves unclassified are listed, with `wsx check` as the next command, but
never block. An integration branch
the workspace branch has not merged is reported too (`integration_merged` false) and blocks nothing
here, since init writes no manifest on this path, but the next command on every outcome is then the
merge.

A key set to another value makes the preview of an initialized workspace `not_ready` and its apply
refuse with `config_conflict`, both exit 1. A remote setting that resolves to nothing is never
written and never counts as missing.

A `.wsx.conf` this wsx cannot read, such as a Python wsx 0.1.0 copy-sync file, refuses with
`existing_manifest_invalid` in the preview and the apply. Moving such a project to Rust wsx is a
manual job: [legacy-wsx.md](legacy-wsx.md) is the checklist.

## Next steps

When the integration branch is not merged into the workspace branch, the preview says so and names a
plain merge as the next step, because `wsx sync` cannot run before init has written its keys:

    git -C <workspace worktree> merge refs/remotes/<base-remote>/<integration>

The command names the worktree the workspace branch is checked out in, so it merges into that branch
from any directory, and the integration branch by its full ref (`refs/heads/<integration>` without a
base remote), which no other branch or tag can take over. When no worktree holds the branch, or more
than one does, there is no command: check the branch out first and merge there. When a rebase or a
bisect there holds the branch, the text says so: git checks the branch out nowhere else until it has
ended. There is no command either when the directory of that worktree is missing, or git does not
find the worktree there. For one that was moved the text names `git worktree repair`, which takes its
new path; for one that was deleted `git worktree remove` with its old path, which drops its entry so
that git checks the branch out elsewhere, but keeps a locked one until `git worktree unlock`. It does
not name `git worktree prune`, which would also drop the entry, staged changes included, of every other
worktree that was only moved. What was staged in the deleted worktree is in that entry and goes with it:
`git --git-dir=<common git dir>/worktrees/<name> diff --cached --name-only` lists it first.

When what is at the path has no `.git` file, the text names `git worktree repair`, which writes the file
again, for the case that it is still the worktree; anything else there has to be moved away first.
`git worktree repair` does this for every worktree of the repository, so a directory made at the old
path of another worktree that was moved gets a `.git` file too: move such a directory away as well.

When the shell exports `GIT_DIR` or `GIT_WORK_TREE`, git takes the repository or worktree from them and
not from `-C`, so the printed merge would run there: unset both before pasting it.

On a workspace branch without a manifest, an unmerged integration makes the preview `not_ready` even
with every difference declared, and `--apply` refuses with `integration_not_merged` until it is
merged: a manifest written before the merge would record the integration branch's own changes as the
workspace's `modified` entries. init reads the ancestry every time; a failing read is a git error
(exit 6), never taken as merged. When no shell quoting carries the merged ref or the
worktree's path, neither the preview nor the refusal prints the command: they say to
merge it by hand.

A ready preview names the `--apply` command with the same flags. After an apply, run `wsx check` to
confirm the workspace passes the divergence check, then `wsx install-hooks` to install the commit and
push guards ([guard.md](guard.md)).

## Refusals

A refusal exits 1; with `--json` its kind is the payload's `refusal.kind`, and the object carries no
`error` key. A preview refuses only for `existing_manifest_invalid`; the others come from
`--apply`. The messages below are quoted from wsx, with the names filled in. `refusal.committed` is
true or false for `holder_switched` and `workspace_moved`, and null for every other kind. Either kind
with a null `refusal.commit` and `committed` true means git made init's commit, but init cannot
name it.

| `refusal.kind` | What init left behind | Fix init prints |
|---|---|---|
| `integration_not_merged` | Nothing written: "the workspace branch has not merged <integration>; merge it first (git -C <workspace worktree> merge <integration ref>), then run init again; nothing was written". Checked first, on a workspace tip without a manifest | "git -C <workspace worktree> merge <integration ref>, then run init again" |
| `unclassified_paths` | Nothing written: "<n> path(s) the workspace branch changes are not declared; declare each as the differences above suggest and run again"; `refusal.paths` lists them | Add the suggested `--only` or `--modified` flags (the preview's next command), or lines to the `--manifest` file, and run again |
| `invalid_declaration` | Nothing written: "<n> declaration(s) cannot be accepted, as listed above; correct them and run again"; the `invalid` member lists each with its kind (below) | Correct or drop each declaration and run again |
| `existing_manifest_invalid` | Nothing written: "the workspace tip's .wsx.conf is not a manifest this wsx reads (<problem>); see docs/legacy-wsx.md to convert it" | Follow [legacy-wsx.md](legacy-wsx.md): replace the file with a manifest wsx reads, or start from a workspace branch without it |
| `manifest_differs` | Nothing written: "this run's declarations differ from the workspace tip's .wsx.conf, as listed above; nothing was written". Checked first, on a workspace tip with a manifest, when the run gives declaration flags; `refusal.paths` lists every path only one side has an entry for, and `manifest_difference` lists the entries | "rerun with declarations that match the tip's .wsx.conf, or change .wsx.conf with a commit of your own, or rerun without declaration flags to judge the tip's .wsx.conf alone" |
| `existing_manifest_unconfirmed` | Nothing written: "the workspace tip's .wsx.conf, added by <commit>, was not written by this run, so init cannot confirm it is the manifest you intended; nothing was written; to resume an interrupted apply, rerun with its original declaration flags or with --accept-existing-manifest", after the warning naming the commit and listing the manifest's entries. On a workspace tip with a manifest and some key unset, when the run gives no declaration flag and no `--accept-existing-manifest`; checked after `manifest_differs` and before `config_conflict` and `config_locked`; `refusal.commit` names the commit that added `.wsx.conf` | "inspect <commit> and its .wsx.conf (git show <commit>); if it is the manifest you intend, accept it with wsx init --apply --accept-existing-manifest (with this run's other flags), or rerun with the original declaration flags; resuming an interrupted apply needs one of the two" |
| `config_conflict` | Nothing written, or, when the conflict appeared after the commit, the commit on the branch and no key: "<n> config record(s) block the wsx keys init writes; unset or correct each and run again"; each record with its key, value, scope and origin | Unset or correct each record (`git config --unset`, with its scope), then run again; a rerun after a commit completes the keys |
| `config_locked` | Nothing written, or, when the lock appeared after the commit, the commit on the branch and no key: "the config lock <lock> exists: another git process is changing the config, or a crashed one left the lock; remove it once no git runs and run again" | Remove the lock once no git runs and run again; a rerun after a commit completes the keys |
| `workspace_moved` | Temporary path, and the holder path when the move is caught before the commit (`committed` false): nothing published, "the workspace branch moved from <tip> while init ran; nothing was published, run init again". Holder path after the commit (`committed` true): init's own commit can already sit on top of the other writer's commit, with no key written. init names it only when its message carries this run's `Wsx-Init-Run` line: "the workspace branch moved from <tip> while init committed, so init's commit <commit> sits on another writer's commit; no wsx key was written". Otherwise, after git committed, `refusal.commit` is null: "after git committed, the workspace branch moved from <tip> to a commit that adds only .wsx.conf, with this run's proposal, on top of another commit; init has no record that this run made it, so init names no commit; no wsx key was written" | Temporary path: run init again. Holder path: "undo <commit> with git reset or git revert, or run init again with the same flags, whose declarations then match that commit's .wsx.conf, so it writes the keys". Holder path with no commit named: "find init's commit (chore(wsx): add workspace manifest) in the workspace branch's reflog or history (git reflog or git log on that branch); when the branch still holds it, revert it (git revert) and run init again, or run init again with the same flags, which writes the keys when the tip's .wsx.conf matches this run's declarations (a rerun without declaration flags needs --accept-existing-manifest)"; no `git reset`, which could drop commits that are not init's |
| `workspace_checked_out` | Nothing published: the branch was checked out in a worktree while init committed in its temporary worktree: "the workspace branch is checked out in <worktree>; this wsx commits the manifest only on a workspace branch no worktree holds" | Run init again, which then commits in that worktree |
| `holder_switched` | The worktree holding the workspace branch switched to another branch, or detached its HEAD, while init committed there; no key was written. Before the commit (`committed` false), init reports the holder's immediate branch, alias, or detached HEAD and that nothing was committed. The message also reports anything rollback preserved or could not verify, as for `commit_failed`. After the commit (`committed` true), inside the window described above: git committed on the other branch, and when that branch's tip adds exactly `.wsx.conf` holding the proposal to its one parent and its message carries this run's `Wsx-Init-Run` line, "the worktree <worktree> switched from <workspace branch> to <branch> while init committed, so init's commit <commit> is on <branch>, not on <workspace branch>; no wsx key was written". Otherwise, after git committed, the workspace branch does not contain init's commit and `refusal.commit` is null. When the worktree is on the workspace branch: "after git committed, the worktree <worktree> is on <workspace branch>, which does not contain init's commit, and init cannot tell which commit is its own (look for it with git reflog in that worktree); no wsx key was written". When it is on another branch or a detached HEAD: "after git committed, the worktree <worktree> is on <branch>, not <workspace branch>; <workspace branch> does not contain init's commit, and init cannot tell which commit is its own (look for it with git reflog in that worktree); no wsx key was written". A verified workspace commit can settle as `applied` after a switch to an ordinary or proven unborn branch. When init cannot confirm the holder state, `committed` is true and both commit fields identify only a verified workspace commit with this run's exact line | For an unreadable or uncertain holder after Git committed, [inspect the holder and workspace tip before resuming](#recovering-when-init-cannot-confirm-the-holder-after-a-commit). Before the commit, when rollback leaves anything to inspect, check the holder's branch or detached status, index, and whether HEAD tracks `.wsx.conf` as described in [holder rollback](#recovering-after-holder-rollback). When nothing is left behind, switch the holder back to the workspace branch and rerun init. After the commit: "inspect <commit> on <branch> and remove it (git revert, or git reset while it is unpublished), switch <worktree> back to <workspace branch> (git switch <branch name>), then run init again". With no commit named, on the workspace branch: "find init's commit with git reflog in <worktree>, remove it from any branch that still holds it (git revert, or git reset while it is unpublished), then run init again". With no commit named, on another branch or a detached HEAD: "find init's commit with git reflog in <worktree>, remove it from any branch that still holds it (git revert, or git reset while it is unpublished), switch <worktree> back to <workspace branch> (git switch <branch name>), then run init again" |
| `operation_in_progress` | Nothing written: "the worktree holding the workspace branch is in the middle of git <operation>; finish or abort it and run again; nothing was written" | Finish it (`git <operation> --continue`) or abort it (`git <operation> --abort`; for bisect, `git bisect reset`), then run again |
| `worktree_manifest_exists` | Nothing written: "<path> already exists in the worktree holding the workspace branch (untracked, ignored or staged); init never overwrites it: move it away, unstage it if it is staged, and run again; nothing was written" | Move the file away, and unstage it (`git rm --cached .wsx.conf`) if it is staged, then run again |
| `commit_failed` | Git rejected the manifest commit. The message gives bounded Git output and says whether rollback completed or found an unconfirmed direct tip, a failed check, a tracked manifest, an index entry init cannot confirm as its own, or a different or non-regular file. | If work may remain, inspect the holder's branch or detached status, index, and whether HEAD tracks `.wsx.conf` as described in [holder rollback](#recovering-after-holder-rollback). When nothing is left behind, fix or bypass the hook or signing setup and rerun init. |
| `hook_changed_commit` | A hook changed init's commit. Holder path: the commit stays on the branch and no key was written: "the manifest commit <commit> is not the workspace tip plus .wsx.conf alone, so a hook changed it; the commit is on the workspace branch and no wsx key was written". init names the commit only when it adds `.wsx.conf` to its one parent and its message carries this run's `Wsx-Init-Run` line, on the tip or on another writer's commit. When the workspace branch moved from the tip to a commit init cannot attribute to itself, `refusal.commit` is null: "after git committed, the workspace branch moved from the tip init revalidated to a commit init cannot attribute to itself, so init names no commit; no wsx key was written". Temporary path: "...so a hook changed it; nothing was published" | Holder path: "inspect <commit> and revert it (git revert, or git reset while it is unpublished), then run init again; a rerun without reverting it writes the keys only when the commit's .wsx.conf matches this run's declarations, and a rerun without declaration flags needs --accept-existing-manifest", so inspect or revert it first. Holder path with no commit named: "find init's commit (chore(wsx): add workspace manifest) in the workspace branch's reflog or history (git reflog or git log on that branch); when the branch still holds it, revert it (git revert) and run init again, or run init again with the same flags, which writes the keys when the tip's .wsx.conf matches this run's declarations (a rerun without declaration flags needs --accept-existing-manifest)"; no `git reset`, which could drop commits that are not init's. Temporary path: "make the hook leave init's commit as it is, then run init again" |

Each invalid declaration carries its own kind, its entry (or none, for the proposal as a whole) and a
detail quoted below. An entry is reported under the first kind that applies, in the order
`shared_entry`, `hides_shared_path`, `not_a_changed_path`, `overlap`, `redundant`,
`redundant_builtin`, `covers_nothing`.

| `invalid.kind` | Meaning | Detail init prints |
|---|---|---|
| `hides_shared_path` | An `only` entry covers paths the integration branch has | "<line> would hide <n> shared paths the integration branch carries", then the first 20 |
| `not_a_changed_path` | A `modified` entry is not exactly a path the workspace branch modifies, retypes or deletes | "<line> names no path the workspace branch changes or deletes; declare the changed file itself" |
| `covers_nothing` | An `only` entry covers no path the branches differ at | "<line> covers no path the branches differ at" |
| `redundant` | An exact repeat, or an `only` entry inside another `only` entry | "<line> is redundant with line <n>: <other line>" |
| `redundant_builtin` | A built-in personal path already covers the entry | The divergence check's own detail |
| `overlap` | A `modified` entry inside or around an `only` entry | "<line> overlaps line <n>: <other line>; a path cannot be both only and modified" |
| `shared_entry` | A `shared` line in a `--manifest` file | "<line> is a shared entry, which init never writes" |
| `too_large` | The proposal is over the 64 KiB manifest limit | "the proposed manifest is too large: <problem>" |
| `unparsable` | A line of a `--manifest` file that does not parse | "line <n>: <problem>" |
| `round_trip` | The proposal does not read back as its entries | "the proposed manifest does not parse: <problem>", or "the proposed manifest does not read back as the declared paths" |

## Exit codes

| Code | When |
|---|---|
| 0 | Preview `ready` or `keys_missing`; `applied`, `keys_completed` or `already_initialized` |
| 1 | Preview `not_ready` (an unmerged integration branch, unclassified paths, invalid declarations or a conflicting key), or a refusal |
| 2 | Usage: a flag repeated that takes one value, `--apply` with `--dry-run`, `--manifest` with a declaration flag, a path no manifest line can hold, an unknown preset, a remote-prefixed `--base-ref` |
| 3 to 6 | As for every command: not configured (no single workspace branch), invalid configuration, a refused repository state, git failed ([exit-codes.md](exit-codes.md)) |
