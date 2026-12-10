## CONFIRMED

**1. Fail-open: the workspace exemption is granted to the integration branch when the integration ref is missing.** *(defect — bypasses a refusal the guard otherwise makes)*

`src/guard/mod.rs:140` holds only the "integration ref missing" error, then rebuilds the exemption inputs from config alone at `src/guard/mod.rs:151-161` → `model::destination` (`src/model/mod.rs:497-508`). `destination` reads `wsx.sourceBranch` and `wsx.pushRemote` and validates only that the value is a branch *name*. It skips the two checks `build` makes before it trusts that name: `WorkspaceBranchMissing` (`src/model/mod.rs:668-670`) and `WorkspaceIsIntegration` (both the `wsx.baseRef` rung at `:677-684` and the resolved integration at `:686-691`). The exemption match itself is pure name equality (`src/guard/mod.rs:396-413`), so `refs/heads/<wsx.sourceBranch>` is exempt with nothing read.

Reproduced (git 2.56.1, full clone, no exotic git features):

```
git config wsx.sourceBranch develop      # the integration branch: build refuses this as workspace_is_integration, exit 4
git config wsx.baseRemote origin         # wsx.baseRef deliberately unset
git update-ref -d refs/remotes/origin/develop; git update-ref -d refs/remotes/origin/HEAD
# develop's tree holds .planning3/l.md and .wsx.conf
git push origin develop
  → wsx pre-push: no personal path in 0 checked refs        (exit 0)
  → e310256..252ad7f  develop -> develop                    (the leak landed)
```

The same repo with `refs/remotes/origin/develop` present refuses with exit 4, and with `wsx.baseRef=develop` set it refuses even without the ref — that variant is exactly the unit test `workspace_branch_equal_to_a_missing_base_ref_refuses_the_push` (`src/guard/mod.rs:765`). So the refusal is proven for the configured rung and fails open for the inferred one: the guard's only fail-open path it is possible to reach, and it lands on the branch that matters most. The JSON says `"outcome":"checked"` with `"integration":null`, i.e. the report claims a checked push that checked nothing.

**2. The remedy the guard prints for a missing integration ref cannot work in the clone shape that produces it.** *(defect — wrong fix text, `src/model/mod.rs:279-284` and `docs/guard.md:61`)*

A single-branch clone (`git clone --single-branch`, or `--depth 1`; the default for `actions/checkout` and most CI) has `remote.origin.fetch = +refs/heads/<one>:refs/remotes/origin/<one>`. `git fetch origin` therefore never creates `refs/remotes/origin/develop`, and the guard refuses every push with exit 4 forever.

```
git clone --single-branch --branch workspace/dev file://…/origin.git sh
git config wsx.sourceBranch workspace/dev (etc.)
git push → "wsx.baseRef = develop, but refs/remotes/origin/develop does not exist … If the branch exists there, fetch it: git fetch origin"  (exit 4)
git fetch origin                                   # prints nothing: nothing to fetch
git push → byte-identical refusal                  (exit 4)
```

Same result for `--depth 1 --branch workspace/dev`. The working remedy (`git fetch origin develop:refs/remotes/origin/develop`, or `git remote set-branches --add`) is never mentioned. Note also that in `--depth 1` clones this error precedes, and hides, the documented `shallow_repository` refusal — the shallow path itself works correctly when the integration ref exists (`src/git/range.rs:185`, verified: exit 5, `git fetch --unshallow` fixes it).

**3. A push whose range is large is refused by the fixed 10 s per-child deadline, with no remedy but `WSX_SKIP`.** *(defect — `src/git/spawn.rs:36` `CHILD_DEADLINE = 10s`, used by the range children at `src/git/range.rs:103` and `:130`)*

`commit_paths` diffs every commit of the range in a single `diff-tree --stdin` child, one wall clock for the whole range:

```
range 19 999 commits → wsx exit 0, 2.81 s (diff-tree alone 2.57 s)
range 89 999 commits → wsx exit 6, 11.03 s, stderr:
  "wsx pre-push: git --no-replace-objects … diff-tree --stdin … ran past wsx's limit of 10s for one git child and was stopped"
```

Measured on this host, warm cache, local disk; on a network home or with AV scanning the same cliff arrives at a fraction of that count. A reachable trigger that is not a 90k-commit branch: the range is `^<old> ^<base-remote>/<integration>`, so a stale `refs/remotes/<base>/<integration>` or a force-push over a distant old value inflates it to "everything the branch has that integration doesn't". The failure is not actionable from the message — `git fetch` or `git fetch --unshallow` do not help; only `WSX_SKIP=1` does.

**4. `self_test`'s clean control cannot fail, and its comment claims otherwise.** *(defect — `tests/harness/guard.rs:213-216`, comment at `:203-206`)*

The control is `push_from(WORK, "workspace/dev")` where, by its own comment, "the remote already holds that commit". git runs the hook for an up-to-date push with **empty stdin** — verified directly with a recording hook: `git push origin HEAD:refs/heads/main` on an up-to-date ref invokes the hook with no ref lines. The guard then prints `no personal path in 0 checked refs` and exits 0. Delete the workspace exemption from `exempt`, or the whole check, and this control still passes; it observes nothing about "the personal-path policy skips a workspace branch". The real exemption coverage lives in `guard_env.rs`'s `workspace_branch_ahead_is_exempt` (which asserts one commit ahead *and* `0 checked refs`); the harness's flagship self-test control is the weak one, and it is the control every other scenario in that module inherits via `with_controls`.

**5. The push that removes a leaked personal path is refused, and the message says it "would carry" the path.** *(decision — deliberate and oracle-backed, but it blocks the remediation)*

`decide` (`src/guard/mod.rs:423-441`) filters every path a range commit *touches*, and a delete is a touched path, so a removal is a hit; `src/guard/report.rs:82` then prints "would carry personal paths". Reproduced with a branch whose tip tree is completely clean:

```
git ls-tree -r --name-only feature/transient  →  base.txt
wsx pre-push … → refs/heads/feature/transient would carry personal paths:
                   .planning/t.md (touched by commit 11071f3…)   # the removal
                   .planning/t.md (touched by commit f86b2f0…)   # the add
                 → exit 1
```

`add_then_remove_in_one_range` (`tests/harness/guard.rs:1054-1067`) and `rename_out_of_personal_path` assert exactly this, and the old oracle agreed, so it is intended. What the intent does not account for: a developer who accidentally committed `.planning` into a PR branch cannot push the commit that removes it — the guard's own fix ("remove the path from the branch") is unavailable, and the only way out is the bypass hint. For a guard whose stated job is "no push *carries* a personal path", refusing a push that carries nothing is the one case where the tool actively prevents the state it wants.

## SUSPECTED

- **A configured clone without a local workspace branch refuses every push, and this refusal is missing from the guard's documented table.** `build` requires `refs/heads/<wsx.sourceBranch>` (`src/model/mod.rs:668-670`), so `git clone -b develop` + wsx config ⇒ every push exits 4 `workspace_branch_missing`, including pushes of branches that cannot carry personal paths (reproduced). `docs/guard.md:52-66` lists eleven refusals and not this one; the message's remedy (`git fetch origin workspace/dev`) does work, so this is a documentation gap plus a prerequisite nobody documents.
- **Stale integration tip ⇒ over-checking, not under-checking.** `bounds` (`src/guard/mod.rs:301-309`) excludes the *remote-tracking* ref, so an unfetched integration branch makes already-pushed history part of the range and can surface finding 3's deadline on much smaller branches. Fail-closed, but the cost lands on the user.
- **Byte-exact path comparison and macOS normalization.** `covers` (`src/model/manifest.rs:315-319`) and `judged_paths` compare raw bytes, and `manifest.rs:1180-1183` asserts NFC ≠ NFD as intended. A manifest path that a case-insensitive/normalizing filesystem stores in a different form than the tree records would not be flagged. I did not test this; it is speculation about a workflow (non-ASCII personal paths authored on macOS) I did not reproduce.

Negative results worth stating: the destination check itself survives real git — I verified that git's `$2` equals `git remote get-url --push --all` under `insteadOf` rewriting, a saved `pushurl`, several pushurls, and `$1 == $2` for a URL push, so the byte comparison neither over- nor under-exempts there; and this phase cannot lose or corrupt user data — the guard spawns only read commands (`src/git/spawn.rs`), reads objects and never the index or working tree, and aborts before git opens a connection.

Cleanup: my fixture trees and probe repos (`rev38/fix`, `rev38/hookprobe`, 411 MB) are removed; nothing in the checkout was edited. I left the `target/` build I had to recreate after it disappeared mid-review (79 MB binary + deps); delete it if the snapshot should stay clean.

## Needs my decision

Finding 1 is a leak in the guard's own promise and is a ~10-line fix (`destination` must apply `build`'s `WorkspaceIsIntegration` and `WorkspaceBranchMissing` checks, plus a harness case for the inferred-integration variant): fix now, or file it and ship phase 6 as is?
