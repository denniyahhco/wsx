## CONFIRMED

1. **Blocker — grafts hide history that the destination branch still receives.**  
   `.planning/phases/06-pre-push-guard/06-CONTEXT.md:60–61`: “grafts and shallow boundaries included, so no refusal of grafted or shallow repos is needed.”

   Reproduced with the exact planned plumbing on Git 2.56.1: commit B adds `.planning/secret`; C removes it; the remote workspace branch already contains both. A local `.git/info/grafts` entry making C’s parent the clean integration commit causes the planned `rev-list` to return only C, and `diff-tree` reports no paths. **The real push succeeds, and the remote feature branch reaches B and its secret.** Removing the graft exposes both personal-path changes. Matching Git’s local traversal does not establish GUARD-01’s safety outcome.

2. **Major — the missing-manifest scenario fails before invoking the guard.**  
   `.planning/phases/06-pre-push-guard/06-04-PLAN.md:173`: “whose loose file is then deleted … pushing feature/clean … exits 6”.

   The fixture mutation precedes `observe(&fixture, None)` in `tests/harness/scenario.rs:816–825`. That observer reads every ref tip’s tree and every blob through `tests/harness/outcome.rs:289–295` and `:508–535`. Consequently, deleting the workspace tip’s manifest blob aborts the initial observation; the adapter never runs. Verified that the observer’s blob-read command succeeds before deletion and exits 128 afterward. This scenario cannot provide its promised GUARD-03 evidence.

3. **Major — the non-commit scenario’s fallback cannot catch its actual failure.**  
   `.planning/phases/06-pre-push-guard/06-02-PLAN.md:245`: “If git push refuses the tree tag before running the hook … drive that one case instead as a #[test]”.

   A `t-tree` ref points directly to a tree, but the initial observer feeds every ref object to `read_commit`, which executes `git cat-file commit <id>` (`tests/harness/outcome.rs:289–295`, `:461–462`). Verified: a commit ID succeeds; a tree ID exits 128. Failure therefore occurs **before the push adapter**, so the specified “hook never ran” fallback is unreachable. Route this case directly or explicitly extend the observer.

4. **Major — filtering directory entries permits personal paths in pushed trees.**  
   `.planning/phases/06-pre-push-guard/06-01-PLAN.md:215–216`: “whose mode is not MODE_TREE … a git tree always holds one”.

   That assertion is false. `git mktree` accepts an empty subtree named `.planning`. In a reproduced commit, the existing `ls-tree -r -t -z --full-tree` lists that personal directory, but the planned filter discards it; the planned recursive `diff-tree` also reports no `.planning` path. A real push succeeds and the remote retains `.planning`. Both planned checks miss this valid Git tree shape.

5. **Minor — the range parser manufactures personal-path hits from commit headers.**  
   `.planning/phases/06-pre-push-guard/06-02-PLAN.md:113–115`: a token matching the next commit ID “is also kept as a path of the commit before it”.

   This happens for ordinary headers, without any filename collision. Reproduced with two commits changing only `code`: applying the specified parser inserts the older commit’s hash into the newer commit’s path list. A valid manifest declaring `only <that-hash>` therefore refuses this clean push and falsely attributes a personal-path change. The collision test requires conservative handling but omits the opposite control: genuine headers must not become filenames.

## SUSPECTED

None included.

Temporary experiment directories were removed; no tracked files were modified or background processes left running.
