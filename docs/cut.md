# wsx cut

`wsx cut` replays selected commits from the checked-out branch onto the integration tip and
creates a local PR branch. The source branch, index and working files stay as they were.
The new branch has no upstream. Push it separately when it is ready for review.
If the name already has upstream configuration, cut refuses and preserves that configuration.

```text
wsx cut [--scope <scope>] [--allow-dirty] [<pr-branch>] [--json]
```

See [exit codes](exit-codes.md) and the [cut JSON schema](json/cut.v1.schema.json).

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
| `detached_source` | “source is not a checked-out branch” | Switch to the intended source branch and retry. |
| `dirty_source` | “source has tracked changes” or an operation is in progress. | Commit or stash the tracked changes and finish or abort the operation. Use `--allow-dirty` if the committed snapshot is what you intend to cut. |
| `nothing_to_replay` | “nothing to replay” or “the branch's commits are already in the workspace branch”. The report can include dropped and already-applied counts. | Check the scope and source branch. Use the matching `--scope` for commits already landed in the workspace. |
| `pr_branch_exists` | “PR branch <name> already exists” or “appeared while the cut ran”. If Git loses the publication reply, cut requires both the expected branch tip and the exact cut record to report success. | Check the existing branch and cut record before reusing the result, or choose a new PR branch name. |
| `pr_branch_blocked` | “PR branch <name> is blocked by branch <blocker>”. Git cannot use both nested names. A name with existing upstream configuration is also blocked, including settings visible through Git includes or worktree, global, and system configuration. | Choose a PR branch name without that collision or configuration. |
| `unsupported_merge` | “cannot replay merge <commit>”. The merge has more than two parents or its second parent is outside the integration and workspace histories. | Prepare a source branch with ordinary commits for the changes you want to replay. |
| `merge_resolution_changes` | “cannot replay merge <commit>”. The report names shared paths the resolution changed. | Put those resolution changes in ordinary commits on a source branch you can cut. |
| `personal_rename` | “cannot replay <commit>”. The report names a detected rename or copy from a personal path to a shared path. | Keep the personal path personal and commit the intended shared change separately. |
| `unresolved_conflict` | “cannot replay <commit>”. The report lists unresolved paths and includes Git's diagnostic. | Prepare a source that applies to the integration tip after resolving the conflict, then retry. |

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
