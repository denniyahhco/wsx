# Moving a Python wsx 0.1.0 project to Rust wsx

This is an operator checklist for the one or two older projects. The owner will
handle them manually. Phase 12 covers native workspace initialization only.
There is no planned converter or automatic cleanup. The work PC projects have
not been inspected. Check which items apply to each clone.

**Pause automatic sync before replacing the binary.** Python `wsx sync`
copies files in both directions. Rust `wsx sync` merges the integration branch
into the workspace branch. An old scheduled command could now create a merge.

## 1. Preserve every copy

List worktrees with `git worktree list --porcelain`. In each worktree, run
these read-only checks and record the output privately.

```sh
git status --short --ignored --untracked-files=all
git rev-parse --absolute-git-dir
git rev-parse --git-common-dir
git config --show-origin --show-scope --get-regexp '^(wsx\.|core\.(excludesfile|hookspath)|extensions\.worktreeconfig$)'
```

- Back up the source worktree, each development worktree's personal files
  (including ignored files), conflict copies ending in `.wsx-remote`, and
  the `wsx/` directory inside each worktree's Git directory including `base.json` and backups.
  Keep copies outside the repository. A branch backup alone misses local edits.
- Compare each copy with the source and the committed workspace version.
  Reconcile differences by content. Preserve any unresolved variants separately.
  Verify that you can restore the backups before removing anything.
- Keep worktrees and their Git metadata until you have accounted for every
  edit. Rust `wsx rm` does not copy personal files back to the source.

## 2. Retire old integrations

Pause commits and pushes while replacing guards. Back up hook files and
preserve unrelated commands, especially in shared or user-wide settings.

- Check the common Git directory's `hooks/pre-commit`, `hooks/pre-push` and
  `hooks/post-merge` for `# wsx-managed git hook shim`. Check the effective
  `core.hooksPath` separately. Retire calls to `wsx hook`.
- Check `~/.config/husky/init.sh`, `~/.config/fish/functions/git.fish` and
  `~/.config/fish/completions/wsx.fish` under the configured XDG directory.
  The old Fish wrapper reroutes Git worktree removal through Python wsx.
- Check `~/.claude/settings.local.json` and `~/.copilot/hooks/wsx-session.json`
  for session hooks. Check aliases, scheduled jobs and scripts for `setup`,
  `pull`, `push`, `resolve`, `guard`, `hook` and changed `sync` or `rm` semantics.
  Verify which executable runs with `type -a wsx`. The old installer could
  symlink `~/.local/bin/wsx` to the Python checkout.

## 3. Reconcile ignores and configure the workspace

- Inspect each worktree's `core.excludesFile`. Restore the previous setting
  or inherited ignore rules only where wsx pointed it at the common Git
  directory's `info/exclude.wsx-*`. Check what becomes visible before staging.
  Keep `extensions.worktreeConfig` if any worktree uses it. Never clear it
  globally as a shortcut. Retain old exclude files until no worktree uses them.
- Preserve the old `.wsx.conf` outside the repo. Prepare a manifest-free
  workspace branch for initialization. Check both the working copy and the
  committed tree. Rust reads the manifest from the workspace branch tip.
- Set `wsx.sourceBranch` explicitly for the old default `personal-workspace`.
  Automatic discovery looks for `personal/*` or `workspace/*`. Use a bare
  `wsx.baseRef` such as `next`, with separate `wsx.baseRemote` and
  `wsx.pushRemote` settings such as `upstream` and `origin`.
- Review each path individually. Commit only intended personal files on the
  workspace branch. Keep secrets and machine-local runtime state out of Git.

| Old rule | Decision for the new workspace |
|---|---|
| `sync` | Use `only` for a tracked personal path. Changes travel through commits. |
| `pull` | Use `only` if appropriate. Arrange any one-way refresh separately. |
| `lww` | Reconcile versions manually. There is no newest-file-wins behavior. Keep live databases outside Git. |
| `skip` | Choose an appropriate local or project ignore rule for untracked files. Ignore rules do not untrack files or override a manifest prefix. |

Use `modified` for an intentional workspace change to an existing shared file.
Declare personal directories explicitly, including agent configuration and
planning files. Avoid broad entries that also cover shared paths.

## 4. Verify before resuming work

Once Phase 12 ships, inspect `wsx init --dry-run` before applying anything.
Resolve every unclassified path. Confirm the branch, remotes and manifest.
After initialization, inspect the workspace commit, run `wsx check` and
install the new guards with `wsx install-hooks`. In a disposable clone with
a local test remote, verify that a personal-path push is refused and a clean
PR branch pushes successfully. Keep backups until the result is verified.

The separate wsx and DevFlow shell cutovers remain in Phase 15. Keep their
`.workspace-divergence` files while existing tooling still reads them.

Evidence for the old behavior lives in the frozen [Python CLI](../bin/wsx),
[installer](../install.sh) and [Fish wrapper](../shell/fish/functions/git.fish)
at commit `77d5f8a`. The [requirements](REQUIREMENTS.md) define Rust behavior.
