# External review verification: phases 3–6 (branch feature/phases-3-8-pr)

Snapshot: /tmp/claude-1000/s/546041922322/scratchpad/rev38/snap (current code). The two reproductions I ran used the snapshot's own debug binary (`target/debug/wsx`, left there by the 6-pi lane) with git 2.56.1, in a scratch copy that is now deleted.

## Lanes
| Phase | codex | pi |
|---|---|---|
| 3 | returned | returned |
| 3.1 | returned | returned |
| 4 | DROPPED (the provider's content filter refused it; review-4-codex.md is empty) | returned |
| 5 | returned | returned |
| 6 | returned | returned |

Counts after merging duplicates: 1 critical, 3 major, 33 minor, 10 unclear, 5 false positives.

## Confirmed

### Critical
- **C1 | src/guard/mod.rs:140-161, src/model/mod.rs:497-508** (6-pi-1). The guard lets the integration branch through unchecked when its ref is missing.
  - **How:** when the integration ref is missing, the guard rebuilds the exemption from `model::destination`. That function skips `build`'s `WorkspaceIsIntegration` and `WorkspaceBranchMissing` checks (model/mod.rs:668-691).
  - **Trigger:** `wsx.sourceBranch=develop`, `wsx.baseRef` unset, and `refs/remotes/origin/develop` and `origin/HEAD` both absent. `integration()` then raises `NoIntegrationBranch` at line 685, before the equality check at line 686. `is_missing_integration` holds that error, and `refs/heads/develop` is exempted on name equality.
  - **Reproduced, with controls:**
    - (a) With sourceBranch=workspace/dev, the develop push is refused (exit 1).
    - (b) With sourceBranch=develop and origin/develop present, it is refused as workspace_is_integration.
    - (c) With both refs deleted, the guard reports "no personal path in 0 checked refs" and the push puts `.planning3/l.md` on the remote's develop.

### Major
- **M1 | src/git/spawn.rs:247-258, src/git/spawn.rs:361** (3-codex-1). With `GIT_WORK_TREE` set to another repo and `GIT_DIR` unset, wsx's git children read the other repo.
  - **How:** children get the raw process environment and `GIT_DIR` is never pinned. gix opens repo A's git dir, and git itself agrees (`rev-parse --git-dir` gives A's `.git`). Every git child, though, runs in repo B and discovers B's `.git`.
  - **Reproduced (read only):** `wsx check` run from A, whose config sets sourceBranch, reported "wsx.sourceBranch is not set", which is B's config. The control run without the variable read A.
  - **Test gap:** the phase 3 test never spawns a child from the overridden worktree.
  - **Not run:** a mutating command such as a sync merge would target B's repository, which would make this critical.
- **M2 | src/check/mod.rs:123** (5-pi-1, 5-pi-6). A workspace branch that is only behind integration is reported as having undeclared changes.
  - **How:** the check diffs the integration tip against the workspace tip directly, not from their merge-base. Files added on integration come out as `undeclared_deleted`, and files integration removed come out as `undeclared_added`.
  - **Effect:** following the printed hints ("declare: modified X", "declare: only Y") gives exit 0 on a branch that has not merged integration. Running `wsx sync` then turns those lines into stale declarations.
  - **Evidence:** `undeclared()` at mod.rs:249-260 makes that mapping, and report.rs:45-54 never suggests sync. I checked this in the code; the reviewer reproduced it and I did not re-run it.
  - **Test gap:** no harness case has integration moving ahead with a tree change. In tests/harness/check.rs, the fixture where develop gains a file merges first, and the staleness fixture moves develop with `--allow-empty`.
  - **Constraint:** the comment at line 122 cites D-01, so a fix may touch a locked decision.
- **M3 | src/check/hooks.rs:106, :136** (5-pi-5, 5-codex-2). Every file under `core.hooksPath` is judged as a hook, but git only runs files named after hooks.
  - **Effect:** a sourced `hooks/lib/common.sh` or a committed `*.sample` at mode 100644 makes a clean repo exit 1 with a demand for `chmod +x`. No manifest line can exempt it.
  - **Also:** a gitlink there is told to "commit it with mode 100755", which a submodule cannot be.
  - **Evidence:** the doc comment at lines 90-94 states this rule deliberately; it still diverges from git. I checked this in the code and did not re-run it.

### Minor
Phase 3
- src/git/spawn.rs:252, :480-500 (3-codex-2): the git version verdict is cached per helper, but `Command::new("git")` looks git up on PATH after changing directory. A relative PATH entry can therefore run a different git from the one that was checked.
- src/git/repo.rs:303-306 (3-codex-3): every absolute ceiling entry is canonicalised. Git skips symlink resolution for entries after an empty one, so wsx refuses with `not_a_repo` where git opens the repo. Fails closed.
- src/git/reads.rs:69 (3-codex-5): the gix `merge_base` can cross a shallow boundary when the parent object is present. It has no caller outside tests (sync uses git, per 07 D-14).
- src/git/repo.rs:717-722 (3-pi-1): a relative `GIT_GRAFT_FILE` is resolved against wsx's working directory, while git resolves it against the worktree root, so the graft refusal is skipped. The range children override `GIT_GRAFT_FILE` (range.rs:113-118), so the range itself stays correct; only the diagnostic is wrong.
- src/git/spawn.rs:183-202 (3-pi-2): wsx waits for the pipes to close before checking the exit status. A descendant that keeps stdout open makes a child that exited 0 report `GitTimedOut`, and the real exit status is discarded.

Phase 3.1
- gix-0.90.0/src/object/peel.rs:30,70, reached via src/git/refs.rs:167 (3.1-codex-1): gix's `expect("valid tag")` panics on a malformed stored tag object instead of returning an error. The process aborts, which fails closed.
- src/git/reads.rs:109-113 (3.1-codex-2, 3.1-pi-1): hidden ids are peeled to commits before the empty-tips return, so a tree or blob id is refused where git exits 0. The doc at line 101 overclaims. This is dead code until phase 13.
- src/git/mod.rs:108-119 (3.1-pi-2): a 40-hex value in a SHA-256 repo is refused as "a sha1 id", but git accepts it as an abbreviation. Latent: every id today comes from git output.
- src/git/repo.rs:3253-3264 (3.1-pi-3): the object-store test now passes an already resolved id in `REV_VAR`. It no longer exercises a ref read, and its `GIT_NAMESPACE` control cannot fail on namespace handling.
- src/git/testing.rs:1570-1588 (3.1-codex-3, 3.1-pi-4): the suite inventory is a non-recursive `read_dir` with a substring match on `rerun_scrubbed() {`. A comment can satisfy it, and a module in a subdirectory or a call written another way is missed. Latent: there are no subdirectories today.
- src/git/refs.rs:402, src/git/reads.rs:815 (3.1-codex-4): `assert_ne!(code(), Some(0))` accepts a git killed by a signal (code `None`) as a refusal.
- src/git/refs.rs:696-755 (3.1-pi-6): the tests pin gix-hash's exact error text, so they break if gix rewords it.

Phase 4
- src/model/mod.rs:728-734, :889-891, src/check/mod.rs:225 (4-pi-1, 5-pi-3): `wsx.worktreeDir` is checked for path syntax only. A value naming a tracked shared directory silences the check for that subtree with no diagnostic. The guard and landed treat that directory as personal, which fails closed for pushes.
- src/model/mod.rs:640-641, :668 (4-pi-2): a local symbolic `refs/heads/<workspace>` is followed silently, as documented. The model then names one branch but uses another branch's tip. It needs a hand-made symref.
- src/git/objects.rs:111 and its stdout buffering, src/model/manifest.rs:157 (4-pi-5): the manifest blob is read whole and copied again before the 64 KiB limit is applied.
- src/model/mod.rs:278-284 (4-pi-6, 6-pi-2): the remedy "git fetch <remote>" cannot create `refs/remotes/<r>/<branch>` in a bare, mirror, `--single-branch` or `--depth 1` clone, so the same refusal repeats. In a depth-1 clone it also hides the shallow refusal.
- src/model/manifest.rs:412-420 (4-pi-7): `property_runs_its_configured_cases` fails when `PROPTEST_CASES` is exported. The reviewer reproduced this; I did not re-run it.

Phase 5
- src/check/report.rs:45, src/check/mod.rs:290-297, :328-334 (5-pi-2): with `modified planning` declared, a new `planning/a.md` is reported as `undeclared_added`. Its hint, "declare: only planning/a.md", is then refused by the parser as an overlap (manifest.rs:117; the "modified a / only a/b" case is pinned at line 931).
- src/check/report.rs:99-102 (5-pi-4): the header "differs from ... in ways .wsx.conf does not declare" is printed even when the only problems are hook problems and the trees are identical.
- src/git/trees.rs:58, :211 (5-codex-1): the lookup format asks for `%(objecttype)`, which needs the blob itself. In a blobless clone that answer comes back `missing`, so a carried `only` path is hidden and the `stale_only` problem is lost.
- src/git/staleness.rs:27-36 (5-codex-3): the reflog read has no `--no-mailmap`, so a FIFO set as `mailmap.file` stalls it until the child deadline. Contrived.
- src/git/staleness.rs:65-80 (5-codex-4): the mtime of `FETCH_HEAD` is reported as "last fetch". Git truncates that file before a fetch that can still fail, so a failed fetch looks fresh.
- tests/harness/check.rs:1065-1075 (5-codex-5): `remote_unreachable` asserts only the verdict and a stderr substring. A regression that tries the remote and ignores the failure would still pass.
- src/check/hooks.rs:66-67 (5-pi suspected 1): `core.hooksPath=././hooks` comes out as "not checked". A diagnostic is printed, but the exit code does not change.
- src/check/hooks.rs:73-77 (5-codex suspected): a hooks directory that is a symlink comes out as NotChecked, with a diagnostic and exit 0. The reviewer's claim about the push outcome is unverified.

Phase 6
- src/guard/mod.rs:340, :359-366 (6-codex-1): the range always excludes `<base>/<integration>`, whatever remote the push goes to, so history already on the integration branch is not rechecked when pushed to another remote. This follows D-08, and that data is already on the integration branch.
- src/git/config.rs:148-155 (6-codex-3): saved push URLs are split on LF, so a saved URL that contains a newline exempts each of its fragments. Contrived.
- src/git/push.rs:51 (6-codex-4): a refspec source containing a newline (`HEAD@{1 day\nago}`) splits into a malformed line, and the push is refused with exit 6. Fails closed.
- src/git/spawn.rs:36 with src/git/range.rs:130-145 (6-pi-3): one 10 s deadline covers the whole `diff-tree --stdin` child. The reviewer measured a push of about 90k commits refused with exit 6. The only way past it is `WSX_SKIP`.
- tests/harness/guard.rs:203-216 (6-pi-4): the `self_test` clean control pushes a ref the remote already has. Git then passes empty stdin, so the control cannot observe the exemption its comment claims. The exemption is pinned separately by `workspace_branch_ahead_is_exempt` (tests/harness/guard.rs:246).
- docs/guard.md:52-66 (6-pi suspected 1): the `workspace_branch_missing` refusal is missing from the guard's documented refusal table.

## Suspected / unclear
- src/model/mod.rs:109-117, src/guard/mod.rs:134 (4-pi-3): when the workspace branch can be inferred but has no `.wsx.conf`, the guard reports NotConfigured, exits 0 and checks nothing, built-in paths included. This is D-16 as written, so it is the operator's call rather than a code defect.
- src/model/mod.rs:614, src/guard/mod.rs:396-413 (4-pi-4): the base and push remotes both default to `origin`. In a plain clone, pushing the workspace branch to the shared repo is therefore exempt, personal files included. This is D-02/D-04/D-09 as written, so it is the operator's call.
- src/guard/mod.rs:406 (6-codex-2): a symbolic `workspace/dev -> main` on the remote is invisible to the hook. The mechanism comes from reading git's source and was not reproduced; it needs control of the remote's ref store.
- src/git/spawn.rs:463-473 (3-pi-3): `GIT_*_PATHSPECS` variables reach the children. The patches children use `--literal-pathspecs` (patches.rs:278, :321), but `check-ignore -- <path>` (merge.rs:835-839) and some others do not. No end-to-end harm was shown.
- src/git/repo.rs:57-58 (3-pi-4): `refuse_relative_repo_env` runs before `apply_implicit_worktree`, so it may wrongly refuse a `GIT_DIR` pointing into a linked worktree of a bare repo. Not run.
- src/git/repo.rs:72-94 (3-pi-5): gix opens the repo twice within one 10 s budget. Nothing measured shows a timeout.
- src/sync/mod.rs:1042 (3-codex suspected): a `git switch` racing between the branch check and the merge. Only the order of the calls was verified.
- src/git/refs.rs:169, :223 (3.1-codex-5): a replace ref deleted concurrently while a peel still uses a cached replacement. Unverified.
- src/git/reads.rs:56-62 (3.1-pi-5): the gix merge-base on criss-cross histories is pinned by a single fixture. It has no caller yet.
- src/model/manifest.rs:315-319 (6-pi suspected 3): paths are compared byte for byte, so NFC and NFD forms on macOS would not match. Not tested.

## False positives
- 3-codex-4 (merge.rs:589): `merge_child` reads the inherited `GIT_CONFIG_COUNT` and `GIT_CONFIG_PARAMETERS` (via `git.inherited_var`) and appends to them (merge.rs:589-608), so command-scoped signing config survives the merge.
- 6-codex-5 (guard.rs:1498): the range children run at the worktree root, where `diff.relative` has no effect. Removing `--no-relative` is also caught by the argv unit test at range.rs:910-914.
- 5-pi suspected 2 (check/mod.rs:163-169): `parse_lookup` checks the answer count (trees.rs:198), and batch answers come back in request order, so the zip cannot misalign.
- 6-pi-5 (guard/mod.rs:423-441): refusing a push whose range deletes a personal path is intended, and tests pin it (`add_then_remove_in_one_range`). It is a design choice, not a defect.
- 6-pi suspected 2 (guard/mod.rs:359-366): a stale integration tip only widens the range, which fails closed by design (D-08).