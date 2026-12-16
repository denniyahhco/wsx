---
phase: 11-commit-guard-and-hook-installation
reviewed: 2026-12-16T23:28:49Z
depth: deep
files_reviewed: 2
files_reviewed_list:
  - src/git/config.rs
  - tests/harness/install_hooks.rs
findings:
  critical: 0
  warning: 0
  info: 0
  total: 0
  necessity: 0
status: clean
---

# Phase 11 Code Review Report

- **Reviewed** 2026-12-16T23:28:49Z at `5a736931a0fefbf9127b60fc4122bb9e2c14a7de`
- **Implementation revision** `c5f9cea5ebe9064db9f482f5e4280b3e0134aa2a`
- **Depth** Deep incremental
- **Files reviewed** Two
- **Status** Clean within the reviewed delta

## Summary

GSD's evaluation-scope resolver used the degraded prior-review range from
`99b1e4869b9327d232df3b4a299ab4cf221d5ab6`. I checked the range against Git and
confirmed that its two source and test paths match the 11-05 changes. Both paths
match the implementation revision and the SHA-256 digests recorded by the pinned
CI run, which recorded 1,838 passes, 27 baseline skips and exit 0.

The public installer calls `Git::register_hooks`, which acquires the common
config lock before calling `reserved_hook_records`. The anchored selector
requires one variable component after either exact reserved subsection. Git's
scope and origin still reach the existing conflict classification for every
selected key. Publication still edits the four explicit keys in a private copy.

A fresh run of `install_hooks::registration_respects_exact_keys_and_origins`
passed one test on Git 2.56.1 (Nextest run
`1400e8bd-6a9f-48be-a93a-941a8d247807`). The test snapshots all local config
rows via native Git, checks both dotted hook names via the Git hook list, and
verifies file identity on each no-op. This evidence is independent of the
installer's regular expression. The retained pre-commit and pre-push RED logs
each show one test running, failing on the expected dotted case and exiting
100. The pre-push scratch diff removed the preceding pre-commit scenarios and
restored the previous selector. The seed fixture also records both old refusals
and the passing rename-only controls for reinstall and uninstall.

In an independent scratch repository with both dotted user hooks present,
`hook.wsx-pre-commit.future-1` alone produced a foreign conflict from both
installer actions with no config change. Removing that variable let install,
reinstall, uninstall and repeated uninstall reach their expected outcomes. Git
listed both dotted user hooks throughout.

## Narrative Findings (AI reviewer)

No new findings in the reviewed delta.

## Prior review findings

The full prior review is preserved at `99b1e4869b9327d232df3b4a299ab4cf221d5ab6`.
The table keeps its finding titles and records the new evidence for WR-04.
The disposition ledger owns the status of the other findings.

| ID | Title | Evidence or prior disposition |
|---|---|---|
| CR-01 | The installer misreads its own registration as a conflict when run from a worktree subdirectory | Fixed by `0f12916`. The exact nested-worktree regression passed at the 11-05 implementation revision. |
| WR-01 | The protected-branch guard does not cover `git merge` (and other non-`git commit` commits), and the docs do not say so | Skipped under Dennis's ordinary-commit scope decision, DevFlow `18f9db2eb9a9bda9`. |
| WR-02 | The `cut_record_invalid` recovery advises `wsx cut --force`, which cut refuses for an unknown record version | Prior finding. |
| WR-03 | A signal while the installer holds the config lock leaves a stale `config.lock` | Prior finding. |
| WR-04 | The installer claims `hook.wsx-pre-commit.<x>`, a different hook name, contradicting "only them" | Fixed by `8026d21`. The pre-commit and pre-push lifecycle cases fail independently with the old selector and pass with the exact selector. The independent CLI check confirmed both event names and preserved reserved-name conflicts. |
| IN-01 | The personal-path refusal wording treats an impossible `None` rule as "is main" | Prior finding. |
| IN-02 | The same constant is defined in two modules | Prior finding. |
| IN-03 | Any bad `read_blobs` output is reported as "not a blob" | Prior finding. |
| IN-04 | The conflict advice cannot fix `command`-scope records | Prior finding. |

_Reviewed by Codex (gsd-code-reviewer)_
