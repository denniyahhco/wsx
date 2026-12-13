# wsx cut

`wsx cut` replays selected commits from the checked-out branch onto the integration tip and
creates a local PR branch. The source branch, index and working files stay as they were.
The new branch has no upstream. Push it separately when it is ready for review.
When cut would create the branch and the name already has upstream configuration, cut refuses
and preserves that configuration. A re-cut of an existing branch leaves its configuration alone.

```text
wsx cut [--scope <scope>] [--allow-incomplete <reason>] [--allow-dirty] [--force] [<pr-branch>] [--json]
```

See [exit codes](exit-codes.md) and the [cut JSON schema](json/cut.v2.schema.json).

## What it does

1. **Name the PR branch.** Use the supplied name or append `-pr` to the checked-out branch
   name. Choose a name distinct from the source, workspace and integration branches.
2. **Find the base.** With a base remote, fetch only the integration branch into its
   tracking ref. Otherwise use the local integration tip.
3. **Select commits.** Without a scope, select commits outside both the integration and
   workspace histories. With `--scope <scope>`, search outside integration history,
   including commits already landed in the workspace. Match lowercase conventional
   commit types with the literal scope or a numbered subdivision. For example,
   `--scope 07` matches `feat(07): add file` and `fix(07-2)!: change file`. An empty
   subject cannot match a scope. An unscoped replay can carry an empty message.
4. **Replay.** Cherry-pick in a detached temporary worktree. Drop empty and personal-only
   changes, unstage the personal paths from a mixed commit, and skip a pick whose staged
   tree already matches the current replay tip. Replay preserves the source author,
   author date and message, subject to Git's message encoding behavior. Git uses the
   configured committer identity and signing settings. The report lists replayed changes
   to paths declared `modified` so you can review them.
5. **Publish.** After replay succeeds, create the PR branch and its cut record together
   in one ref transaction. The transaction requires both refs to be absent. A competing
   cut that creates the same PR branch first keeps its branch and record.

## What cut reads, and when

Cut resolves the workspace configuration and reads the source branch and tip with
replacement objects disabled. An attached source supplies the default PR name. Cut checks
the requested name, then sweeps abandoned cut worktrees before any fetch. It refuses a
detached source or a PR name that is already taken or nested with another local branch.
It checks the source's tracked changes and any operation in progress before fetching.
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

## The record

`refs/wsx/cut/<pr-branch>` points to a blob. The first line is `wsx-cut 1`, followed by
the source branch, its tip, the PR tip, the integration base and the optional scope. The
remaining lines map each selected source commit to its replayed commit or record why it was
skipped. Branch and scope bytes use Git's C-style quoting where needed.

```text
wsx-cut 1
source <branch>
source-tip <commit>
pr-tip <commit>
base <commit>
scope <scope>
pick <source-commit> <pr-commit>
drop <source-commit>
applied <source-commit>
```

`scope` is omitted for an unscoped cut. `drop` denotes a personal-only or empty change,
and `applied` denotes a change already present at that point in the replay. A record's
existence identifies its PR branch for workspace candidate selection regardless of
the blob version.

A record is stale when its PR branch is gone. After replay, cut removes stale records whose
names are equal to, contained by, or contain the requested record name. The deletions run in
their own ref transaction immediately before publication and are listed in
`stale_records_removed`. If publication then fails, those stale records stay deleted.
Both newly published refs have a reflog entry identifying the cut.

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
| 6 | Git or the operating system failed. The diagnostic identifies the failure, including Git's own text for fetch, pick and commit failures. Fix the reported problem and retry. |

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
  and `post-index-change` hook events. The final publication still runs
  `reference-transaction` hooks. Replay hook silencing is verified on Git 2.56.1. On
  Git 2.54 and 2.55 a hook defined in configuration for one of the four events may
  still run. Git 2.54 remains the oldest version wsx accepts.
- Smudge filters and sparse checkout apply in the temporary worktree. A pick uses the
  attributes already in that checkout, initially from the integration base. An attribute
  added by a commit being cut cannot affect the picks before it.
- A cut killed after taking its lock and before adding its worktree can leave a bare
  `PID-N.lock` under the cut directory. The sweep leaves that file alone to avoid
  interfering with a cut that may be starting. You can remove an abandoned bare lock
  after confirming its owner is gone.
- Cut creates a new local branch without an upstream. To make another cut, give it a
  different output branch name.
