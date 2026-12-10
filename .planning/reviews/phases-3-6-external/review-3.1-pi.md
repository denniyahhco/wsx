## CONFIRMED

**1. `range_walk` refuses a `hidden` id that exists but is not a commit, where git succeeds — and the doc claims the opposite.**
`src/git/reads.rs:100-113`: every tip *and every hidden id* is peeled before the empty-tips shortcut, so any id that does not peel to a commit is a hard `Error::Gix`. The doc says "an id that does not peel is refused even with no tips, **as git refuses it**" (`reads.rs:101`). Git only refuses the *missing-object* case. Measured (git 2.5x, fresh repo, `a.txt` on `main`, branch `feat` one commit ahead):

- `git rev-list feat --not <oid of main:a.txt>` → exit 0 (blob silently hides nothing)
- `git rev-list --not <oid of main:a.txt>` → exit 0, empty output
- `git rev-list feat --not <oid of HEAD^{tree}>` → exit 0
- `git rev-list --not <missing oid>` → exit 128 `fatal: bad object`

wsx returns `peel <hex> to a commit: …` for all four. `ahead_behind` (`reads.rs:89-92`) therefore turns git's silent no-op into a hard error whenever a caller hands it a ref whose object is a tree/blob/tag-of-blob — a legal ref shape that `for-each-ref %(objectname)` reports as-is. The new test only pins the missing-object case (`reads.rs:1116-1153`), so the general claim at `reads.rs:101` is untested and false. Impact is fail-closed (no wrong data), and reachable only once phase 13 calls `range_walk` (still `expect(dead_code, reason = "first caller in phase 13")`, `reads.rs:103`).

**2. `to_gix`'s kind check refuses an id git *does* accept, with a message that misnames it.**
`src/git/mod.rs:102-120` refuses a 40-hex id in a SHA-256 repository: "an id of another hash kind is refused here too, as git refuses it". In a SHA-256 repo a 40-hex string is a *valid abbreviation*, not a SHA-1 id. Measured in a `--object-format=sha256` repo:

- `git rev-parse --verify "$(git rev-parse HEAD | cut -c1-40)^{commit}"` → exit 0, prints the full 64-hex id
- `git cat-file -t <first 40 hex>` → `commit`, exit 0
- `git diff-tree -r <first 40 hex> HEAD` → exit 0

wsx answers `read object id <40hex>: a sha1 id in a sha256 repository` — a refusal git does not make and a factually wrong diagnosis. The pinning tests (`src/git/refs.rs:601-623`, `src/git/reads.rs:940-958`) only use a 40-hex id taken from an unrelated SHA-1 repository, which is the one case where git also refuses, so the false half of the claim is never exercised. Today every `ObjectId` comes from git output in the same repo (`from_hex` call sites in `merge.rs`, `push.rs`, `refs.rs`, `sync/mod.rs:563`), so this is latent; it becomes live the first time a 40-hex value reaches `to_gix` from anywhere else (CLI value, `.wsx.conf`, a reflog subject).

**3. The object-store tests stopped reading a ref, so they no longer test "reads like git".**
`src/git/repo.rs:3253-3269` now passes the *already resolved* id in `REV_VAR`, and the child (`repo.rs:3565-3585`) only calls `peel_commit` on it. `the_repository_object_store_reads_like_git` (`repo.rs:3303-3310`) therefore asserts that wsx returns the id it was handed (peel of a commit id is itself) while the git side runs `cat-file -t` on that same id. Before phase 3.1 the child resolved `HEAD`, so a hook-environment ref-read regression could fail this test; now it can only fail on wrong-repository discovery or a missing object. The same loss applies to the `GIT_NAMESPACE` control (`repo.rs:3551-3557`): namespaces do not partition objects, so passing an id makes both sides agree regardless of namespace handling.

**4. The new suite-list self-check cannot see a module it is meant to catch.**
`src/git/testing.rs:1564-1608`: `fs::read_dir` (`testing.rs:1571`) is not recursive, and call detection is the literal substring `"rerun_scrubbed() {"`. A module in a subdirectory (`src/git/foo/bar.rs`), or one that calls `let skip = testing::rerun_scrubbed(); if skip {…}`, is not reported, so the `assert_eq!(callers, listed, …)` still passes while that module silently never gets the `GIT_DIR`/`GIT_INDEX_FILE` hook-environment run that `DISCOVERING_SUITES` exists for. Latent only: `src/git` and `src/model` contain no subdirectories today (checked). A mention of the string in a comment, conversely, fails the test loudly — the safe direction.

## SUSPECTED

**5. `merge_base`'s own doc concedes it may disagree with git, and nothing bounds the damage.** `src/git/reads.rs:56-62` says gix's pick on a criss-cross history "equals `git merge-base`'s on one such history, which shows gix can match git there, not that it always does", and the only pin is that one fixture. If phase 13 uses it to bound a push range the way `range_commits` is used now (`src/guard/mod.rs:333`), a wrong base changes the set of commits the guard scans for personal paths — the one place a read divergence becomes data leaving the machine. This is speculation about phase 13; what is certain is that the caveat is documented and untested beyond one shape.

**6. Third-party error text is pinned as behaviour.** `src/git/refs.rs:695-720` and `:738-757` assert exact gix-hash strings (`"A hash sized 4 hexadecimal characters is invalid"`). A gix reword breaks the suite with no behaviour change; the refusal itself is already covered, so the message assertion buys nothing.

**What I checked and found sound** (so it is not re-reported): the `deny.toml` feature ban bites — `cargo deny --offline check bans` passes on the tree as shipped and fails (`bans FAILED`, exit 2) with `"mailmap"` added to gix's features in a scratch copy; limit: installed cargo-deny 0.22.3, not the pinned 0.20.2. The clippy revspec ban is self-checking by construction (`#[expect]` + `-D warnings` in `scripts/check.sh`), and gix 0.90.0's only paths into `gix_revision::spec::parse` are the four banned ones plus the mailmap feature; I verified that by reading the vendored sources, not by running clippy. `to_gix`'s `debug_assert` rationale is accurate (`gix-odb-0.87.0/src/store_impls/loose/find.rs:12,82`). I found no data-corruption or personal-file-push path in this phase — it adds no writes; `peel_commit` (`refs.rs:159`) and `tree_diff` (`reads.rs:141`) are on the guard's path (`guard/mod.rs:327`, `check/mod.rs:123`, `worktree/landed.rs:370`) and agreed with git on every commit/tag/tree/blob case I ran.
