# wsx cut

`wsx cut` replays selected commits from the checked-out branch onto the integration tip and
creates or replaces a local PR branch. The source branch, index and working files stay as
they were. A new branch has no upstream. Push it separately when it is ready for review.
When cut would create the branch and the name already has upstream configuration, cut refuses
and preserves that configuration. A re-cut of an existing branch leaves its configuration alone.

```text
wsx cut [--scope <scope>] [--allow-incomplete <reason>] [--allow-dirty] [--force] [<pr-branch>] [--json]
```

See [exit codes](exit-codes.md) and the [cut JSON schema](json/cut.v2.schema.json).

## What it does

1. **Name the PR branch.** Use the supplied name or append `-pr` to the checked-out branch
   name. Choose a name distinct from the source, workspace and integration branches.
2. **Check the manifest (Gate A).** Refuse with `unclassified_path` when the workspace tip
   adds paths over the local integration tip that no built-in, `only` or `shared` entry
   classifies. This runs before the leftover sweep and the fetch.
3. **Check the PR branch.** Sweep abandoned cut worktrees and refuse a detached source. Then
   refuse when a worktree holds the PR branch, when the name nests with another local branch,
   when the branch's cut record has a version this wsx does not read, or when the branch
   exists and is not the exact recorded result of an earlier cut of this source. `--force`
   gets past only the last of these (see [Re-cutting and --force](#re-cutting-and---force)).
   A cut that would create the branch refuses when the name has upstream configuration.
   Last, check the source for tracked changes and an operation in progress.
4. **Find the base.** With a base remote, fetch only the integration branch into its
   tracking ref. Otherwise use the local integration tip.
5. **Select commits.** Without a scope, select commits outside both the integration and
   workspace histories. With `--scope <scope>`, search outside integration history,
   including commits already landed in the workspace. Match lowercase conventional
   commit types with the literal scope or a numbered subdivision. For example,
   `--scope 07` matches `feat(07): add file` and `fix(07-2)!: change file`. An empty
   subject cannot match a scope. An unscoped replay can carry an empty message.
6. **Check what a scoped cut leaves out (check 1).** Refuse with `incomplete_cut` when the
   scope leaves out a commit whose change is not already on the fetched base, unless
   `--allow-incomplete <reason>` is given (see
   [Leaving commits out with --allow-incomplete](#leaving-commits-out-with---allow-incomplete)).
7. **Replay.** Cherry-pick in a detached temporary worktree. Drop empty and personal-only
   changes, unstage the personal paths from a mixed commit, and skip a pick whose staged
   tree already matches the current replay tip. Replay preserves the source author,
   author date and message, subject to Git's message encoding behavior. Git uses the
   configured committer identity and signing settings. The report lists replayed changes
   to paths declared `modified` so you can review them.
8. **Audit the replay.** Refuse with `personal_path_leak` when any replayed commit changes a
   personal path.
9. **Authorize new paths (Gate B).** Refuse with `unauthorized_path` when the PR tip adds a
   non-personal path over the fetched base that no trusted `shared` entry covers (see
   [Declaring shared paths](#declaring-shared-paths)).
10. **Account for every changed path (check 2).** Refuse with `unexplained_path` when the
    PR tip differs from the fetched base at a non-personal path that no replayed commit
    touched and that is not the base's rename of a path one touched.
11. **Publish.** Write the PR branch and its cut record together in one ref transaction,
    with the backup ref of a forced cut. A cut that creates the branch requires both refs
    to be absent, so a competing cut that creates the same PR branch first keeps its branch
    and record. A re-cut or forced cut requires both refs to still hold the values it read.
    Just before committing the transaction, cut checks again that no worktree holds the
    branch and, for a create, that the name has no upstream configuration.

Gate A, Gate B, the audit and check 2 have no override. `--force` and
`--allow-incomplete` each get past one refusal only.

## What cut reads, and when

Cut resolves the workspace configuration and reads the source branch and tip with
replacement objects disabled. An attached source supplies the default PR name. Cut checks
the requested name and runs Gate A, then sweeps abandoned cut worktrees before any fetch.
It refuses a detached source, a PR branch a worktree holds, or a name nested with another
local branch. It reads an existing PR branch and its cut record to decide between a re-cut
and a refusal. It checks the source's tracked changes and any operation in progress before
fetching.
`--allow-dirty` replays only committed changes and reports the tracked changes and operation
it found. Untracked files alone do not prevent a cut.

After fetching, cut walks commits parents first. It skips integration and workspace merges
with no shared changes of their own. It refuses unsupported merges and merges whose resolutions
change shared paths. It also checks for detected moves and copies from personal paths to shared
paths before opening the temporary worktree.

The detached replay worktree lives under `<git common dir>/wsx/cut/` and holds a per-worktree
owner lock. In the narrow case where a changed personal path is absent from the base and Git
stages an unexpected shared path, cut retries the pick with rename detection disabled.
Ordinary picks use Git's configured merge drivers and recorded conflict resolutions.

Cut removes its worktree on completion, including ordinary refusals and replay failures. An
interruption can leave a worktree behind. The next cut sweeps abandoned worktrees under the
cut directory and reports the count in `leftovers_removed`. The sweep skips worktrees whose
owner still holds the lock and preserves other worktree registrations.

## Declaring shared paths

A cut publishes a new path only when a `shared` entry in `.wsx.conf` authorizes it. Each
entry is one line:

```text
shared <path>
```

A `shared` path follows the same quoting and prefix rules as `only` and `modified`: it is
relative, has no empty, `.` or `..` components, uses Git's C-style quoting for unusual
bytes, and covers the path itself and everything under it. A `shared` entry may not overlap
an `only` entry, and the manifest is refused with both lines named if it does. It may
overlap a `modified` entry. A personal path stays personal: a built-in personal path is
never shared, even under a `shared` entry.

`wsx init` and `wsx migrate` write no `shared` entries. A manifest without them fails
closed: it authorizes nothing, so a cut whose PR tip adds a new non-personal path refuses
with `unauthorized_path`.

An entry authorizes a PR path only when all of these hold:

- the entry is in the manifest at the workspace tip;
- it covers the path;
- it was added by a commit made directly on the workspace branch, on its first-parent line
  and not a merge, whose own manifest has the entry and whose first parent's does not;
- that commit is outside the cut range, which is the source's commits since it forked from
  the workspace branch plus every selected commit.

Declare a root before the work that adds files under it. A declaration committed on the
workspace branch after the source forked still counts. A declaration that arrived through
a landed feature does not, because it is inside a source's history rather than made
directly on the workspace branch: remove the line and add it again in a commit on the
workspace branch.

`wsx check` accepts additions that a `shared` entry covers, and never reports a `shared`
entry as stale.

## Re-cutting and --force

Cut the same source to the same PR branch again to refresh it. When the branch is exactly
the PR tip its cut record names, and that record names this source, cut replaces the
branch and its record in one transaction. The verdict reads “replaced” and reports the old
and new tips, the JSON `replaced_tip` holds the old tip, and no backup is written.

Cut refuses with `pr_branch_exists` when replacing the branch would lose work or the branch
is not this source's cut. `refusal.existing` names the reason:

- `no_record`: the branch has no cut record.
- `commits_on_top`: commits were added on top of the recorded cut.
- `rewritten`: the branch was rewritten since the recorded cut, or the recorded tip's
  objects are gone.
- `other_source`: the record names another source branch, in `refusal.recorded_source`.
- `malformed_record`: the record does not parse, with the line in `refusal.record_line`
  when one is at fault.

`--force` replaces the branch for these five reasons. In the same transaction it writes a
backup ref at the old tip:

```text
refs/wsx/backup/<pr-branch>@YYYYMMDDTHHMMSSZ
```

The stamp is the cut's time in UTC. When the name is taken, cut appends `-2`, `-3` and so
on. Before publishing, a forced cut prints the commits it discards from the PR branch, the
ones reachable from the old tip and not from the new one, and reports them in the JSON
`discarded`. The verdict names the backup, which is also in the JSON `backup_ref`. wsx never
prunes a backup. Delete one when you no longer need it:

```text
git update-ref -d refs/wsx/backup/<pr-branch>@<stamp>
```

`--force` never gets past a worktree that holds the branch (`pr_branch_checked_out`) or a
cut record with a version this wsx does not read (`unknown_record_version`), and it gets past
no other refusal. On an exact match, `--force` makes an ordinary re-cut with no backup.

Upstream configuration refuses only a cut that creates the branch. `git push -u` writes
that configuration in the normal cut, push, review and re-cut flow, so a re-cut or forced
cut moves the existing branch and leaves its `branch.<pr-branch>.*` settings alone.

## Leaving commits out with --allow-incomplete

A scoped cut selects only the commits its scope matches. Check 1 looks at every other
commit on the source outside the workspace and integration histories that changes a
non-personal path. Cut trial-picks each one onto the fetched base. A commit whose trial has
no conflict and changes no non-personal path is already landed: it is recorded as
`landed` and listed in the JSON `landed`. Any other commit is a gap, and the cut refuses
with `incomplete_cut` naming each one. An unscoped cut selects the whole range, so it has
no gaps.

`--allow-incomplete <reason>` cuts without the gaps. The reason must contain a character
other than whitespace and cannot start with `-`. Otherwise the cut fails with a usage error,
exit 2. The reason appears:

- on stderr, one `wsx cut: left out <commit> <subject>: <reason>` line per gap;
- in the JSON, as `incomplete_reason` beside the gaps in `left_out`;
- in the cut record, as the `reason` line and one `left-out` line per gap.

When the cut has no gaps, the reason is neither printed nor recorded. `--allow-incomplete`
gets past `incomplete_cut` only.

## The record

`refs/wsx/cut/<pr-branch>` points to a blob. The first line is `wsx-cut 1`, followed by
the source branch, its tip, the PR tip, the integration base, the optional scope and the
optional `--allow-incomplete` reason. The remaining lines map each selected source commit to
its replayed commit or record why it was skipped, then list each commit left out and each
commit proven landed. Branch and scope bytes use Git's C-style quoting where needed.

```text
wsx-cut 1
source <branch>
source-tip <commit>
pr-tip <commit>
base <commit>
scope <scope>
reason <reason>
pick <source-commit> <pr-commit>
drop <source-commit>
applied <source-commit>
left-out <source-commit>
landed <source-commit>
```

`scope` is omitted for an unscoped cut, and `reason` is omitted unless the cut left
commits out. `drop` denotes a personal-only or empty change, and `applied` denotes a change
already present at that point in the replay. The `pick`, `drop` and `applied` lines come in
replay order. The `left-out` lines follow in check 1's order, then the `landed` lines (see
[Leaving commits out with --allow-incomplete](#leaving-commits-out-with---allow-incomplete)).
A record's existence identifies its PR branch for workspace candidate selection regardless of
the blob version.

`wsx status` lists every record with its source, whether the PR branch is gone and whether the source
has moved since the cut (see [status.md](status.md#cuts)).

A record is stale when its PR branch is gone. After replay, cut removes stale records whose
names are equal to, contained by, or contain the requested record name. The deletions run in
their own ref transaction immediately before publication and are listed in
`stale_records_removed`. If publication then fails, those stale records stay deleted.
Each published ref, including a backup, has a reflog entry identifying the cut.

## Refusals

A refusal exits 1. With `--json`, its kind is `refusal.kind` and the response uses the
refusal payload. A refused cut can still have swept abandoned worktrees or fetched the base.

| `refusal.kind` | Message or meaning | Way past it |
|---|---|---|
| `unclassified_path` | “the workspace branch adds paths no .wsx.conf entry classifies: <paths>”. The workspace tip adds paths over the local integration tip that no built-in, `only` or `shared` entry covers, the same additions `wsx check` reports. Cut checks this first, before any fetch. If the workspace branch is behind the integration tip, the message adds “run wsx sync first”, because a path upstream deleted can look like an addition. | Declare each path as `only <path>` to keep it personal or `shared <path>` to publish it (see [Declaring shared paths](#declaring-shared-paths)), or run `wsx sync` when the message says the branch is behind. |
| `detached_source` | “source is not a checked-out branch” | Switch to the intended source branch and retry. |
| `pr_branch_checked_out` | “PR branch <name> is checked out in <worktree>”. A worktree has the branch checked out, is rebasing or bisecting it, or a prunable worktree entry still lists it. Cut checks this before the fetch and again just before publishing. | Switch that worktree to another branch, finish or abort its rebase or bisect, or prune the stale entry with `git worktree prune`. `--force` does not get past this refusal. |
| `dirty_source` | “source has tracked changes” or an operation is in progress. | Commit or stash the tracked changes and finish or abort the operation. Use `--allow-dirty` if the committed snapshot is what you intend to cut. |
| `nothing_to_replay` | “nothing to replay” or “the branch's commits are already in the workspace branch”. The report can include dropped and already-applied counts. | Check the scope and source branch. Use the matching `--scope` for commits already landed in the workspace. |
| `pr_branch_exists` | The branch exists and is not the exact result of an earlier cut of this source, so a re-cut would lose work. The reasons, in `refusal.existing`: no cut record (`no_record`), commits on top of the recorded cut (`commits_on_top`), rewritten since the recorded cut or its recorded tip is gone (`rewritten`), cut from another source branch (`other_source`), or a malformed cut record (`malformed_record`, with `refusal.record_line` when a line is at fault). These five messages end “use --force to replace it, keeping its commits under refs/wsx/backup/”. The branch can also appear while a creating cut runs (`appeared_during_cut`) or change while a replacing cut runs (`changed_during_cut`). If Git loses the publication reply, cut requires the expected branch tip, the exact cut record and any backup to report success. | Check the existing branch before replacing it. `--force` replaces it for the first five reasons and keeps the old tip under a backup ref (see [Re-cutting and --force](#re-cutting-and---force)). For `appeared_during_cut` and `changed_during_cut`, inspect the branch and cut again. |
| `pr_branch_blocked` | “PR branch <name> is blocked by branch <blocker>”. Git cannot use both nested names. When cut would create the branch, a name with existing upstream configuration is also blocked (“has upstream configuration”), including settings visible through Git includes or worktree, global, and system configuration. A re-cut or a forced cut moves an existing branch and leaves its upstream configuration alone. | Choose a PR branch name without that collision or configuration. |
| `unknown_record_version` | “the cut record of <name> has version <version>, which this wsx does not read”. The version is in `refusal.record_version`. | Upgrade wsx to a version that reads that record. `--force` does not get past this refusal. |
| `unsupported_merge` | “cannot replay merge <commit>”. The merge has more than two parents or its second parent is outside the integration and workspace histories. | Prepare a source branch with ordinary commits for the changes you want to replay. |
| `merge_resolution_changes` | “cannot replay merge <commit>”. The report names shared paths the resolution changed. | Put those resolution changes in ordinary commits on a source branch you can cut. |
| `personal_rename` | “cannot replay <commit>”. The report names a detected rename or copy from a personal path to a shared path. | Keep the personal path personal and commit the intended shared change separately. |
| `incomplete_cut` | “the scoped cut leaves out commits whose change is not on <base>: <commit> <subject>, …”. A scoped cut would leave out source commits whose change is neither replayed nor already on the fetched base, so the PR would miss code its picks may need. The commits are in `refusal.commits`. | Widen the scope to include them, land them upstream first, or pass `--allow-incomplete <reason>` to cut without them (see [Leaving commits out with --allow-incomplete](#leaving-commits-out-with---allow-incomplete)). |
| `unresolved_conflict` | “cannot replay <commit>”. The report lists unresolved paths and includes Git's diagnostic. | Prepare a source that applies to the integration tip after resolving the conflict, then retry. |
| `personal_path_leak` | “the replayed commits carry personal paths: <commit> <path>, …; nothing was published”. After replay, an audit of every replayed commit found a change to a personal path, for example from a hook or merge driver in the replay worktree. Each commit and path is in `refusal.leaks`. | Find what put the personal path into the replayed commit and fix it, then cut again. No flag overrides this refusal. |
| `unauthorized_path` | “the PR adds paths no trusted shared entry authorizes: <paths>”. The PR tip adds non-personal paths over the fetched base that no trusted `shared` entry covers. A manifest with no `shared` entries authorizes nothing. | Declare each root as `shared <path>` in a commit made directly on the workspace branch before the work that adds it, then cut again (see [Declaring shared paths](#declaring-shared-paths)). No flag overrides this refusal. |
| `unexplained_path` | “the PR changes paths no replayed commit explains: <paths>; nothing was published”. The PR tip differs from the fetched base at non-personal paths that no replayed commit touched and that are not the base's rename of a path one touched. | Rebase the source onto the integration branch and cut again. See [Limits](#limits) for the rename cases that refuse. No flag overrides this refusal. |

## Failures

A failure with `--json` carries `error.kind`, `error.message` and `error.exit_code`.
The exit classes are shared with the other commands. Human-readable Git diagnostics
escape terminal control characters. The JSON string retains the diagnostic text, so
consumers should escape it if they display it in a terminal after decoding.

| Exit | Meaning and fix |
|---|---|
| 2 | Usage error. Check the flags and pass a valid, distinct PR branch name. |
| 3 | Workspace configuration could not be resolved. Configure a workspace branch and check the repository setup. |
| 4 | Invalid repository configuration, including `no_such_remote`. Correct the named setting or configure the intended remote. |
| 5 | Repository state was refused. Follow the diagnostic for the reported state. |
| 6 | Git or the operating system failed. The diagnostic identifies version, fetch, pick and commit failures. Cut requires Git 2.55 or newer and refuses an older Git before repository changes. |

## Limits

- The default rename and copy detection uses Git's similarity threshold. A personal file
  mostly rewritten while moved to a shared path can go undetected. Review the resulting branch
  before pushing it.
- Git can re-encode a commit message that has an encoding header when it makes the replayed
  commit. The text can be retained while its bytes change.
- A cut record is a blob and keeps no commit alive. `git reflog show` prints no entries
  for the blob ref, and `git fast-export --all` skips it, so a history rewrite through
  fast-export and import loses these records.
- During replay, cut disables the `prepare-commit-msg`, `post-commit`, `post-checkout`
  and `post-index-change` hook events for both hooks directories and configured
  hooks. Git 2.55 provides the event-level controls required during replay.
  Commit signing follows the repository's Git configuration. The final
  publication still runs `reference-transaction` hooks.
- Smudge filters and sparse checkout apply in the temporary worktree. A pick uses the
  attributes already in that checkout, initially from the integration base. An attribute
  added by a commit being cut cannot affect the picks before it.
- A cut killed after taking its lock and before adding its worktree can leave a bare
  `PID-N.lock` under the cut directory. The sweep leaves that file alone to avoid
  interfering with a cut that may be starting. You can remove an abandoned bare lock
  after confirming its owner is gone.
- Check 2 finds an upstream rename with Git's rename similarity, 50% by default. If the base
  renamed a file a replayed commit touched and rewrote it past that threshold, check 2 cannot
  link the two and refuses with `unexplained_path`. Rebase the source onto the integration
  branch and cut again. Git's merge can also place a file a pick adds under a directory the
  base renamed; no file was renamed, so check 2 refuses that cut too.
- Check 1's trial picks use no rename detection. A left-out commit whose file was renamed
  upstream after the commit landed does not prove landed, so it counts as a gap.
