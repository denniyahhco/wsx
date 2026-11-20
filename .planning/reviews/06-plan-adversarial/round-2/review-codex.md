## CONFIRMED

1. **Blocker — shallow history hides a leak that the remote still exposes.**  
   **File:** `.planning/phases/06-pre-push-guard/06-02-PLAN.md:33`  
   **Quote:** “shallow boundaries apply as git applies them”; line 172 tests agreement with the shallow clone’s own `rev-list`.

   **Failure scenario:** A adds clean code, B adds `.planning/secret`, C removes it. The remote already holds A–B–C on the workspace branch. Clone C at depth 1, fetch integration A separately, and push C as a new feature branch. On Git 2.56.1, the exact planned `rev-list` and `diff-tree` commands returned only C and clean paths. The actual push succeeded; the remote’s new feature branch included B and its secret. Running the same reads in the full repository exposed `.planning/secret`.

   This contradicts GUARD-01(b). Comparing two shallow-aware reads validates the omission. Refuse an incomplete relevant range or obtain complete history before allowing the push.

2. **Major — the replacement no-base-remote scenario cannot reach its guard assertion.**  
   **File:** `.planning/phases/06-pre-push-guard/06-04-PLAN.md:253`  
   **Quote:** “run develop_checkout, branches_from_develop … then git remote rename origin mine … fail unless … wsx.baseRemote … exit 1”.

   **Failure scenario:** There are two independent fixture failures:

   - `branches_from_develop` already calls `develop_checkout` (`tests/harness/guard.rs:65–66`), so the preceding explicit call creates the same worktree twice.
   - `Fixture::build` explicitly sets `wsx.baseRemote` (`tests/harness/fixture.rs:263–267`). The prescribed steps never unset it. A scratch run confirmed that renaming `origin` to `mine` leaves this key equal to `origin`, with exit 0.

   Remove the duplicate setup and explicitly unset the key. Otherwise round 1’s missing-bound fix has no executable regression proof. The contract case at `06-05-PLAN.md:94` inherits this fixture prescription.

3. **Minor — the designated research reference still reverses the required read order.**  
   **File:** `.planning/phases/06-pre-push-guard/06-RESEARCH.md:200`  
   **Quote:** “parse ref lines … (malformed → refuse)”, before discovery at line 201 and model resolution at line 206.

   **Contradiction:** `06-01-PLAN.md:219–222` requires model resolution first and leaves stdin unread when unconfigured. That same plan explicitly designates research lines 192–311 as source material at line 136.

   **Failure scenario:** An unconfigured repository receiving malformed stdin passes under the plan contract but refuses under the research algorithm; a reader holding stdin open can also block the research algorithm unnecessarily. Correct the diagram so the executor receives one ordering contract.

## SUSPECTED

4. **Major — speculation: the graft fix has a check/use race.**  
   **File:** `.planning/phases/06-pre-push-guard/06-04-PLAN.md:187–188`  
   **Quote:** “right after model::resolve … repo.graft_file()? … Err(GraftsPresent)”.

   **Failure scenario:** Another process creates `info/grafts` after that existence check but before the later `rev-list`/`diff-tree` children. Those children still honor grafts (`06-04-PLAN.md:136–137`), reopening the history omission the check supposedly closes.

   Confirm with a barrier that creates the graft between the check and range read. The planned implementation does not exist yet, so this interleaving remains unverified. Make the reads themselves immune to graft changes.

All experiment directories were removed; no tracked files were modified or processes left running.
