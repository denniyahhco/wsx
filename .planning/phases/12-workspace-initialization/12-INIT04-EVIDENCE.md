# Phase 12 INIT-04 evidence: read-only previews of the real workspaces

Workspace-only record (D-18). It lives under `.planning/` on the workspace branch and never reaches a
PR; nothing here is copied into `tests/`. Produced by `scripts/workspace/init-evidence.sh`
(workspace-only, stripped by the PR cut).

- **Date:** 2026-12-19 (UTC; 2026-12-18 local)
- **Binary:** `/var/home/denniyahh/Github/wsx/target/debug/wsx`, run by absolute path (Research
  Pitfall 7), `--version` prints `wsx 0.0.0`; built with `cargo build` from
  `feature/phase-12-scope` at `e44d11d`.
- **Raw outputs:** `evidence/<run>/`: `run.txt` (binary, version, flags), `candidates.txt`,
  `init-json.{stdout,stderr,exit}`, `init-human.{stdout,stderr,exit}`, `before.snapshot`,
  `after.snapshot`, `verdict.txt`.

## Procedure

For each run the script snapshots the repository, runs `wsx init --json FLAGS` and then
`wsx init FLAGS` from the workspace worktree, snapshots again and compares the two snapshot files with
`cmp`. `--apply` is refused by the script. Every git read passes `--no-optional-locks`.

A snapshot holds:

- `git for-each-ref --format='%(objectname) %(refname) %(symref)'` (every ref);
- `git config --local --list -z`, the sha256 of `<common>/config` and of every `config.worktree`;
- `git worktree list --porcelain -z`;
- for every worktree in that list: the index file's path and sha256, and the size and sha256 of
  `git ls-files -s -z` and of `git status --porcelain=v2 --ignored --untracked-files=all -z`;
- whether `<common>/wsx/init` exists, and every `*.lock` file under the common directory.

[auto] The two per-worktree listings are stored as size and sha256, not raw: raw they come to about
7.5 MB per gsd-core snapshot and 11 MB per gsd-pi snapshot (the gsd-pi main checkout's ignored files),
about 60 MB across the six snapshots, and they would put every ignored file name of the operator's
checkouts into a pushed branch. Any changed byte still changes the digest, and the script also
compares the raw streams themselves (`diff -r` over a temporary directory it removes) before it
prints the verdict.

Failing controls, run on a disposable repository before the real runs (the wsx call replaced by a
mutation, script otherwise unchanged): no mutation gives `identical`; `git update-ref`, `git add` and
`git config wsx.baseRef main` each give `differs: after.snapshot` and exit 1. With a stale-stat index
the snapshot stays `identical`, and the same run with `--no-optional-locks` removed from the
script's git wrapper gives `differs`, so the snapshot itself never refreshes an index.

## gsd-core

- **Repository:** `~/Github/gsd-core` (common dir `~/Github/gsd-core/.git`), preview run from
  `~/Github/gsd-core-personal-workspace` on `personal/workspace`.
- **Flags:** `--workspace personal/workspace --base-remote upstream --base-ref next --push-remote origin`
- **Workspace candidates** (`git for-each-ref refs/heads/personal refs/heads/workspace`):
  `0bbe5248381ac4b2e542d741cb60d576b5d15355 refs/heads/personal/workspace`, one only. D-02's second
  candidate `personal/workspace-backup` no longer exists, so `--workspace` was passed as D-18
  records the flags but was not needed to disambiguate; the two-candidate refusal stays covered by
  12-09's disposable fork fixture.
- **Exit codes:** `init --json` 1, `init` 1.
- **Outcome:** `not_ready` ("not ready: 3338 unclassified, 0 invalid, 0 conflicting keys").
- **Integration:** `refs/remotes/upstream/next` at `db7e1eeb4cd2fbd128792761b96345d8ed91af92`;
  workspace tip `0bbe5248381ac4b2e542d741cb60d576b5d15355`.
- **Differences:** 3338, all unclassified. `integration_merged` is `false`: `upstream/next` is not an
  ancestor of `personal/workspace` (1262 commits behind, 156 ahead).
- **next:** `git merge upstream/next` (D-24), with the line "personal/workspace has not merged
  refs/remotes/upstream/next; wsx sync cannot run before init, so merge it first".
- **Worktrees snapshotted:** 5 (the main checkout on `next`, the workspace worktree and three review
  or regression worktrees).

Snapshot verdict: identical

Matches the research expectation (exit 1, integration at db7e1eeb4, about 3338 paths, merge guidance).
Whether to merge `upstream/next` into gsd-core's workspace before initializing it is the operator's
call.

## gsd-pi, undeclared

- **Repository:** `~/Github/gsd-pi` (common dir `~/Github/gsd-pi/.git`), preview run from
  `~/Github/gsd-pi-personal-workspace` on `personal/workspace`.
- **Flags:** none.
- **Workspace candidates:** `ee370987633c52157fcb9eb69f8afc5d7bae2560 refs/heads/personal/workspace`.
- **Settings resolved:** base ref `main` (inferred), base remote `origin` (default), push remote
  `origin` (default), workspace branch `personal/workspace` (inferred).
- **Exit codes:** `init --json` 1, `init` 1.
- **Outcome:** `not_ready` ("not ready: 2 unclassified, 0 invalid, 0 conflicting keys").
- **Integration:** `refs/remotes/origin/main` at `6a310619c187a3d940adc29e282c7d39246739b1`;
  workspace tip `ee370987633c52157fcb9eb69f8afc5d7bae2560`; `integration_merged` `true`.
- **Differences:** 2: `added scratch/README.md`, `added scripts/ci-mac.sh`, both unclassified.
- **next:** `wsx init --only scratch/README.md --only scripts/ci-mac.sh`
- **Worktrees snapshotted:** 2.

Snapshot verdict: identical

## gsd-pi, declared

- **Flags:** `--only scratch/README.md --only scripts/ci-mac.sh`, the two paths the undeclared preview
  listed (its suggested next command).
- **Exit codes:** `init --json` 0, `init` 0.
- **Outcome:** `ready` ("every difference between personal/workspace and refs/remotes/origin/main is
  classified").
- **Integration:** `refs/remotes/origin/main` at `6a310619c187a3d940adc29e282c7d39246739b1`.
- **Differences:** 2, both classified `only`. Proposed `.wsx.conf`:
  `only scratch/README.md` and `only scripts/ci-mac.sh`.
- **next:** `wsx init --apply --only scratch/README.md --only scripts/ci-mac.sh` (not run).

Snapshot verdict: identical

Research listed the declaring flags as `--only scratch --only scripts/ci-mac.sh`; this run declares
the exact added path `scratch/README.md`, as the plan says to use what the preview lists now. Both
forms classify the same single added file; the directory form would also cover later additions under
`scratch/`, which the operator can choose at apply time.

## Concurrency

No run created `<common>/wsx/init` or any `*.lock` file under either common directory: both are part
of every snapshot and every verdict is `identical`. The preview takes no lock (INIT-04).

## Phase gate

Run 2026-12-19 on `feature/phase-12-scope` at `f7d7c91`, each command separately under bash, the exit
code taken from the command itself (no pipeline):

| Command | Exit | nextest |
|---------|------|---------|
| `scripts/check.sh all` | 0 | 1906 tests run: 1906 passed, 27 skipped |
| `scripts/check.sh deps` | 0 | not a test run; cargo-deny: advisories ok, bans ok, licenses ok, sources ok |
| `scripts/check-in-container.sh all` | 0 | 1906 tests run: 1906 passed, 27 skipped (image `mcr.microsoft.com/devcontainers/rust:2.1.7-1-trixie`) |

Compiler reported by both gate runs: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`.
