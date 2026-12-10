## CONFIRMED

1. **Malformed Git objects can panic instead of returning an adapter error.** `peel_commit` calls gix’s tag peeler, which does `target_id().expect("valid tag")`. A stored tag object with an invalid `object` header therefore unwinds past the `map_err`. The new tree-by-ID path has the same problem when gix encounters a commit with an invalid tree header. [refs.rs:167](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/refs.rs:167), [reads.rs:181](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/reads.rs:181)

2. **The empty-tip range walk rejects valid Git inputs.** On Git 2.56.1, `git rev-list --not "$(git rev-parse 'HEAD^{tree}')"` exited 0 with empty output. A missing object exited 128 with `fatal: bad object`. Phase 3.1 now peels hidden IDs to commits before checking for empty tips, so the existing tree produces an error too. The adapter currently has no production caller. [reads.rs:103](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/reads.rs:103)

3. **A comment can satisfy the test that inventories discovery helpers.** The test searches raw source for `rerun_scrubbed() {`. In an in-memory check, removing every invocation from `refs.rs` dropped the module from the inventory, and adding a single comment containing the literal restored it. [testing.rs:1588](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/testing.rs:1588)

4. **The Git refusal tests accept a killed Git process as evidence of refusal.** Both helpers assert `status.code() != Some(0)`. On Unix, a signal produces `None`, which passes. The tests can therefore remain green without Git ever rejecting the object for the claimed reason. [refs.rs:402](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/refs.rs:402), [reads.rs:815](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/reads.rs:815)

## SUSPECTED

5. **A concurrent replace-ref deletion could make pre-push inspect the wrong commit.** If gix opens while an annotated tag has a replacement, and another Git process deletes that ref before the model checks the ref store, `peel_commit` can still follow the cached replacement. Pre-push then checks the tree and range of the returned commit while Git pushes the original tag. If those tags point to different commits, personal files could escape inspection. The push outcome remains unverified end to end. [refs.rs:169](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/refs.rs:169), [refs.rs:223](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/git/refs.rs:223), [guard/mod.rs:326](/tmp/claude-1000/s/546041922322/scratchpad/rev38/snap/src/guard/mod.rs:326)


