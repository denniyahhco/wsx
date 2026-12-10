## CONFIRMED

**1. `wsx.worktreeDir` silently makes an arbitrary tracked directory personal, with only path-syntax validation**
`src/model/mod.rs:728` (`worktree_dir`) runs the value through `manifest::normalize_path` and stops there; `src/model/mod.rs:889` (`builtins`) then puts it in the personal list unconditionally, and `src/check/mod.rs:223` skips every change under a built-in.

Reproduction (scratch clone, `origin/develop` holds `src/app.rs`, `workspace/dev` modifies it; exit codes observed):
```
wsx check --json                     -> problems: [{"kind":"undeclared_modified","path":"src/app.rs"}], exit 1
git config --local wsx.worktreeDir src
wsx check --json                     -> "every difference ... is declared", problems: [], exit 0
```
One config word (`src`, `docs`, `lib` — all plausible) turns real source into "personal": `check` goes quiet, `personal_paths()` hands the same tree to the guard (`src/guard/mod.rs:426`) and to `landed::check` (`src/worktree/landed.rs:112`). Nothing anywhere compares the worktree dir with the integration branch's tree — `carried_only_paths` (`src/check/mod.rs:151`) explicitly *excludes* built-ins from that test, so the safety net that would catch a mis-set value is switched off for exactly the paths this value controls.

**2. A symbolic `refs/heads/<workspace>` is followed silently, so the model reports one branch name with another branch's tip**
`src/model/mod.rs:668` takes the `for-each-ref` record by exact name and never looks at `workspace.symref`; `src/model/mod.rs:641` states this is deliberate. Current `WorkspaceIsIntegration` (`src/model/mod.rs:679-695`) compares *names* only.

Reproduction: `git branch develop origin/develop; git symbolic-ref refs/heads/workspace/dev refs/heads/develop`, then add `.wsx.conf` to `develop`:
```
wsx check --json -> workspace {"branch":"workspace/dev","tip":"3e67df1…"}, problems: [], exit 0
git rev-parse refs/heads/workspace/dev refs/heads/develop -> 3e67df1… 3e67df1…
```
The model claims the workspace branch is `workspace/dev` while `workspace_tip`, the manifest and the personal list are `develop`'s; the integration-branch equality check cannot fire. Labelled: this needs a hand-written symref (git never makes a local one), so reachability is low — but the state is accepted without a word and `sync`/`land`/`new` act on the target branch.

**3. The push guard fails open when a workspace branch is inferable but its `.wsx.conf` is missing**
`src/model/mod.rs:109-117` (`require`) maps `ManifestMissing` to `NotConfigured`, and `src/guard/mod.rs:134` matches `RepoModel::NotConfigured { .. }` and returns `NotConfigured` (exit 0), discarding the reason the model still holds in `inferred`.

Reproduction (fresh clone, one branch `workspace/dev`, no `wsx.*` key, commit adding `.worktrees/feature/secret.txt` — a *built-in* personal path):
```
wsx pre-push origin <url>  -> "not configured for wsx ... so nothing was checked", exit 0
wsx check                  -> "this repository is not configured ... workspace/dev has no .wsx.conf", exit 3
```
`check` inferred the branch and knew why it failed; the hook lets the push through with nothing checked, not even the built-ins. This is D-16's decision at the model boundary, but the information needed to tell "no workspace branch" from "inferable branch with a broken manifest" is present in `RepoModel::NotConfigured { inferred }` and the guard is the one place that ignores it.

**4. With both remotes defaulting to `origin` (a plain clone), the guard approves pushing personal files to the repository that also hosts `develop`**
`src/model/mod.rs:36` / `:614` make `origin` the default for both `baseRemote` and `pushRemote`; `src/guard/mod.rs:398-412` exempts a push whose remote is the push remote and whose ref is exactly `refs/heads/<workspace>`, with no notion of whether that remote is private.

Reproduction (clone of the repo that holds `develop`; `workspace/dev` = manifest `only notes` + `notes/secret.txt`; `wsx.baseRemote=origin`, `wsx.pushRemote=origin`):
```
wsx pre-push origin <configured origin url>  -> "no personal path in 0 checked refs", exit 0
git push origin refs/heads/workspace/dev:refs/heads/workspace/dev
git -C <shared repo> ls-tree -r --name-only workspace/dev -> .wsx.conf, notes/secret.txt
```
The tool's own definition of personal says that file must not reach a shared branch, and the exemption (a documented, intended one) assumes the push remote is the owner's own. The model has the only signal that would catch this — `base_remote == push_remote` — and neither the model nor the guard uses it.

## SUSPECTED

**5. `.wsx.conf` is read whole before the 64 KiB limit is applied (speculation about size, confirmed by code path).** `src/git/objects.rs:303` buffers all of `cat-file --batch`'s stdout, then `:111` copies the blob again (`data: rest[..size].to_vec()`), and only `src/model/manifest.rs:157` checks the size. A multi-GB manifest arriving through a merge (the case the limit cites, T-04-10) costs about twice its size in RSS before being refused; as a pre-push hook that is an OOM-kill rather than a clean refusal. Anything before `parse` could read `%(objectsize)` and refuse without the bytes; nothing does.

**6. The "fetch it" advice cannot create the ref wsx needs in a mirror/bare/redirected-refspec repo.** `src/model/mod.rs:281` and `:298` tell the user to run `git fetch <remote>` when `refs/remotes/<base>/<branch>` is absent, but that ref only appears if the remote's fetch refspec maps branches under `refs/remotes/<remote>/`. Measured in a `git clone --bare` (refspec `+refs/heads/*:refs/heads/*`): `wsx check` reports `wsx.baseRef = develop, but refs/remotes/origin/develop does not exist … git fetch origin`, and fetching leaves the same error. The rung-only resolution is phase 4's (`local_develop_does_not_redirect_a_remote_base`); the unfollowable advice line is later — flagging it because the current message is what a user acts on.

**7. The suite is not hermetic against proptest's own environment knob.** `src/model/manifest.rs:413` fails when `PROPTEST_CASES` is exported: `PROPTEST_CASES=10 cargo nextest run -E 'test(=model::manifest::tests::property_runs_its_configured_cases)'` fails with "ran 10 cases, below 2048". A developer with that variable set globally gets a red `scripts/check.sh test` for reasons unrelated to the change (the other property tests silently run fewer cases instead). Passing the count explicitly and not reading the variable would need `Config::cases` to be authoritative, which proptest does not guarantee.

All scratch repositories, the temporary build directory and the `~/.gitconfig` remote entry I created for these probes have been removed; the snapshot is otherwise untouched.
