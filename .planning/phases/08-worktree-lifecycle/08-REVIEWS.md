---
phase: 8
reviewers: [codex gpt-6.2-sol high, pi deepseek-flash]
reviewed_commit: fb4d86cd1cb54f5d7dc706f237d1867e9c43aee0
lens: challenge
source: external-review skill run by the driving agent (not /gsd-review), raw outputs copied verbatim below
---

# Phase 8 cross-AI review


Lanes: codex gpt-6.2-sol high (done, 7 min); pi deepseek-flash (done, 28 min). agy not run (operator chose codex + deepseek).
Raw: review-codex.md, review-pi.md in this directory.

## Confirmed by me against source
- own_commits uses --no-merges (src/git/patches.rs:80-90) -> changes made in a merge commit (update conflict resolution) are invisible to rm's landed check. Both lanes reproduced independently.
- git patch-id --stable erases whitespace: '  - one' and ' - one' give the same id (measured, control with different text differs). Both lanes.
- Landed::Commits returned by .all() over an empty unlanded list (src/worktree/landed.rs ~117-126) -> vacuous 'commits' verdict.

## Reported with reproduction by the lane, not re-run by me
- codex: manual git merge --ff-only of workspace after land -> rm removes no_changes.
- codex: assume-unchanged / skip-worktree edits deleted without --force.
- pi: uninitialised submodule dir contents deleted without --force; initialised submodule blocks rm even with --force.
- codex: integration ref not re-checked before removal (race); branch-ref lock -> worktree removed, refs kept (exit 6); stale record parent -> new leaves branch+worktree without record.
- pi: prunable worktree -> rm exit 6 raw io error instead of named refusal.
- codex: contract mismatches (new on workspace refuses before sync; checked_out_elsewhere with worktree null).
- codex: e2e squash tests take the content early return, so a broken squash matcher stays green.
- pi: update_no_gsd_repo scenario cannot fail.


## Codex review (verbatim)

## CONFIRMED

1. **`rm` deletes unlanded changes made while resolving an `update` conflict.** Run `wsx new --no-sync feature/x`. Commit different edits to the same personal file on `feature/x` and `workspace/dev`. Run `wsx update feature/x`. In the feature worktree, resolve the conflict using the workspace’s version, stage a new non-personal file `merge-only.txt`, and run `git merge --continue`. Run `wsx land feature/x`, then `wsx rm feature/x` without changing integration. I reproduced exit 0 with `landed: no_changes` and verified that the worktree, branch, and record were gone. Putting the same file in an ordinary commit immediately after the merge produced `not_landed`. The check excludes merge commits before collecting own paths, contrary to D-16 and the documented meaning of `no_changes`. [patches.rs:83](src/git/patches.rs:83), [landed.rs:93](src/worktree/landed.rs:93), [D-16](.planning/phases/08-worktree-lifecycle/08-CONTEXT.md:98), [rm schema:67](docs/json/rm.v1.schema.json:67)

2. **A manual fast-forward erases ownership of a change still present at the branch tip.** Run `wsx new --no-sync feature/x`, commit `own.txt` in its worktree, then run `wsx land feature/x`. In the feature worktree run `git merge --ff-only workspace/dev`. Run `wsx rm feature/x`. I reproduced `removed / no_changes` with `own.txt` still at the feature tip before removal and absent from `origin/develop`. Skipping the manual fast-forward produced `not_landed`. Once the workspace land merge is on the feature’s first-parent line, `absorbed.whole` excludes every commit reachable from it, including the feature’s original commit. [landed.rs:94](src/worktree/landed.rs:94), [landed.rs:227](src/worktree/landed.rs:227)

3. **A patch to `ab` authorizes removing a change to `a b`.** Run `wsx new --no-sync feature/x`, commit a new file named `a b` with one line, and run `wsx land feature/x`. On upstream `develop`, independently commit `ab` with the same line and file mode, then fetch and run `wsx rm feature/x`. I reproduced `removed / squash` while `origin/develop` lacked `a b`. Using `ac` upstream produced `not_landed`. `git patch-id --stable` normalizes whitespace in the diff header, and the squash check accepts the hash without checking that the integration commit touched the same paths. [patches.rs:233](src/git/patches.rs:233), [landed.rs:110](src/worktree/landed.rs:110)

4. **Git index flags let `rm` delete unsaved tracked edits without `--force`.** Immediately after `wsx new --no-sync feature/x`, run `git update-index --assume-unchanged shared.txt` in the feature worktree, edit `shared.txt`, and run `wsx rm feature/x`. I reproduced deletion with both `--assume-unchanged` and `--skip-worktree` on Git 2.56.1. The same edit with neither flag produced `dirty_worktree`. Both the status probe and Git’s unforced worktree removal missed the edit, violating the dirty-worktree guarantee. [rm.rs:321](src/worktree/rm.rs:321), [worktrees.rs:189](src/git/worktrees.rs:189), [docs/worktree.md:133](docs/worktree.md:133)

5. **The ref checks leave both a removal race and partial failures.** After creating and landing a feature locally, commit its change upstream and fetch. I rewound `origin/develop` to the pre-change commit immediately before the `git worktree remove` child ran. `rm` still returned `removed / content`. Rewinding before `rm` started produced `not_landed`. The deletion checks the feature and record OIDs individually and never revalidates the integration or workspace OID. Separately, holding `refs/heads/feature/x.lock` made `rm` exit 6 after deleting the worktree, with both refs intact. In the other direction, a stale `refs/wsx/new/feature` made `wsx new --no-sync feature/x` exit 6 after creating its branch and worktree, without its record. [rm.rs:171](src/worktree/rm.rs:171), [rm.rs:268](src/worktree/rm.rs:268), [new.rs:258](src/worktree/new.rs:258)

6. **Two observable contract mismatches.** `wsx new workspace/dev` refuses before sync and returns `sync: null`, even when upstream has advanced. D-07 and the user docs put sync first. `wsx rm --json feature/x` with `feature/x` checked out in the main worktree returns `checked_out_elsewhere` with `worktree: null`. The schema describes that null as meaning no worktree holds the branch. I reproduced both outputs. [new.rs:227](src/worktree/new.rs:227), [D-07](.planning/phases/08-worktree-lifecycle/08-CONTEXT.md:58), [docs/worktree.md:26](docs/worktree.md:26), [rm.rs:209](src/worktree/rm.rs:209), [rm schema:245](docs/json/rm.v1.schema.json:245)

7. **The end-to-end squash scenario cannot catch a broken squash matcher.** `rm_after_squash_merge` explicitly puts identical file content on integration, and the land/update/land contract test asserts `landed: content`. Both take the early return before patch IDs are computed. Removing squash matching would leave those assertions green. An end-to-end D-22 case needs a later upstream edit that defeats content equality, plus a counterpart with the squash commit omitted. [worktree.rs:554](tests/harness/worktree.rs:554), [contract.rs:5383](tests/harness/contract.rs:5383), [landed.rs:106](src/worktree/landed.rs:106)

## SUSPECTED

- **A concurrent checkout may make `update` or `land` merge into the wrong branch.** After holder validation, another Git process can switch that worktree to a different clean branch. The merge child operates on the worktree’s current `HEAD`, and verification reads the intended ref only after the child exits. That ordering could mutate the other branch and then report `merge_unverified`. I verified the call order in code. The interleaving is untested. [sync/mod.rs:638](src/sync/mod.rs:638), [sync/mod.rs:962](src/sync/mod.rs:962), [merge.rs:546](src/git/merge.rs:546)


## DeepSeek review (verbatim)

Scratch repos are cleaned up (I created only `target/review-tmp/r*`, now removed; nothing outside `target/` was written).

## CONFIRMED

**Scope note for 1–3:** the `not_merged` gate (`src/worktree/rm.rs:237`) requires the branch tip to be an ancestor of the workspace tip, so in each case the change also survives in the workspace branch. What is violated is the stated invariant and the reported verdict, not repository-wide data loss.

### 1. A change the branch made in a merge commit is invisible to the landed check, so `rm` removes it unforced claiming `landed: commits`

`own_commits` only returns non-merge commits (`src/git/patches.rs:83-90`, `--no-merges`), and `paths` is derived from those alone (`src/worktree/landed.rs:97-102`). A conflict resolution committed by `wsx update` lives in the update merge — the very workflow D-11/documented at `docs/worktree.md:87` prescribes.

Sequence (reproduced with the built binary):
`wsx new feat` → commit c1 (`a.txt` line 2 → `A2feat`) → PR squash-merged to `develop` with identical content → a sibling lands `a.txt` line 2 → `A2ws` on `ws` → `wsx update feat` conflicts → resolve to `A2feat A2ws`, `git merge --continue` → `wsx land feat` → `wsx rm feat`.
Result: exit 0, `"landed":"commits"`, branch+record+worktree removed, `origin/develop` still holds `A2feat` and never sees `A2feat A2ws`.

Negative control (same content, same integration state): abort the update merge instead and commit `A2feat A2ws` as an ordinary commit → `rm` refuses `not_landed` naming `a.txt`. So the cause is merge-commit blindness, not the content.

### 2. `git patch-id` ignores whitespace, so a whitespace-significant change that means something else on `develop` counts as landed

`src/git/patches.rs:182-204` and `:211-224` build every comparison from `git patch-id --stable`; `src/worktree/landed.rs:110-116` lets a patch-id match override the content difference found at `:106-108` (D-22). The test `src/worktree/landed.rs:782` codifies this (`A 2` vs `A2` = `squash`).

Measured: two *different* YAML edits — `- one` → `  - one` and `- one` → ` - one` (different nesting) — produce the same patch-id `9080d793…`; the trees differ.

End-to-end: `wsx new feat` → indent `f.yaml`'s item two spaces, commit → `develop` gets the same line indented one space → `wsx land feat` → `wsx rm feat` exits 0 with `"landed":"squash"`, while `feat:f.yaml` and `origin/develop:f.yaml` differ. Same holds for Python/Makefile indentation. `docs/worktree.md:180` and `docs/json/rm.v1.schema.json:67` describe `squash`/`commits` as patch-id matches without saying whitespace is erased.

### 3. `landed: "commits"` is decided by a vacuous `.all()`, contradicting what the field is documented to mean

`src/worktree/landed.rs:117-126`: when `unlanded` is empty, `patch_ids(...).iter().all(...)` is true, so `Landed::Commits` is returned having compared **zero** patch-ids and ignoring the non-empty `differing`. `docs/worktree.md:180` and `docs/json/rm.v1.schema.json:67` define `commits` as "each of the branch's own commits not on the integration branch matches an integration commit's patch-id on those paths".

Reproduced: `wsx new feat` → c1 → `develop` merges `feat` with a merge commit (so c1 is on the ref) → a later `develop` commit rewrites the same line → `wsx sync` → `wsx rm feat`: exit 0, `"landed":"commits"`, `feat:f.yaml`/`a.txt` content nowhere on `origin/develop`. The honest verdict there is `content`… no: it is neither `content` nor a patch-id match — the code has no honest answer and reports the strongest one.

### 4. A prunable worktree makes `rm` die with exit 6 and a raw io error where sync/update/land give a named refusal with a fix

`rm`'s own `holders` (`src/worktree/rm.rs:283-298`) has none of `sole_holder_of`'s guards (`src/sync/mod.rs:665-693`: `prunable` / missing directory → `Error::StaleWorktree` with `git worktree prune` advice). So `dirt()` (`src/worktree/rm.rs:224`) runs `pending_operation` → `worktree_git_dir` against a vanished path.

Reproduced: landed branch, `rm -rf .worktrees/feat`, `wsx rm feat` → `{"error":{"kind":"io","message":"canonicalize …/.worktrees/feat: No such file or directory","exit_code":6}}`, branch kept. After `git worktree prune` the same command succeeds. `docs/worktree.md:133-143` lists the worktree checks and omits this state.

### 5. Submodules: initialized → `rm` is impossible even with `--force`; uninitialized → files inside the submodule directory are deleted without `--force`

`src/git/worktrees.rs:361-377` passes `--ignore-submodules=untracked`, and `src/worktree/rm.rs:270` passes `--force` to `git worktree remove` only when `dirty` — which is never true in these cases.

- Initialized submodule in the branch's worktree: `wsx rm feat` and `wsx rm --force feat` both exit 6, `fatal: working trees containing submodules cannot be moved or removed`, while `git worktree remove <path>` (no `--force`) succeeds by hand. `--force` therefore cannot reach the one git flag that would finish the job, and `src/git/worktrees.rs:131-146` names only locked and main-worktree refusals.
- Submodule declared but not initialized: measured `git worktree remove` **succeeds** and deletes files placed in the empty submodule directory, because neither `git status --untracked-files=no --ignore-submodules=untracked` nor `git ls-files --others` reports them. `wsx rm` reaches that same call for such a worktree (dirt check says clean), so untracked content there goes without `--force` and without a dirty refusal.

For reference: full suite in this archive = 1467 passed / 8 failed; the 3 `provenance` failures I diagnosed need a `.git` (`fatal: not a git repository`), the 5 `gate_controls` failures I did not diagnose; none touch phase-8 code.

## SUSPECTED

- **Partial failure with no report of it** (`src/worktree/rm.rs:270-276`): the worktree is removed before the branch/record CAS deletes. If a ref moved in between, the run fails *after* the worktree is gone. `docs/worktree.md:142-143` documents only "the run fails with git's error", not that the worktree is already deleted. Not reproduced (needs a concurrent writer); the ordering is plain in the code.
- **`rm`'s worktree path is a TOCTOU** (`src/worktree/rm.rs:265-270`): the path removed is the one from `worktree_list`, with no re-check that it still holds the same branch. If another process removes it and adds a different branch there in the window, wsx removes that branch's worktree (git's own clean check still protects dirty content). Narrow; not reproduced.
- **`update_no_gsd_repo` cannot fail for its stated claim** (`tests/harness/worktree.rs`, scenario `update_no_gsd_repo`): both cases expect only `no_change(0)` — exit 0 and nothing moved — with no `rust_stderr`, so a `wsx update` that does nothing at all passes both. `land_no_gsd_repo` and `rm_no_gsd_repo` do assert stderr. Verified in code only; I did not run a stubbed binary through the harness.
- **Sync's dirty gate shares finding 5's blindness** (`src/sync/mod.rs:644-650` → `tracked_changes`, `--ignore-submodules=untracked`), so a workspace worktree whose only local work is untracked content inside a submodule is reported clean. Same root cause as finding 5; not separately reproduced.

