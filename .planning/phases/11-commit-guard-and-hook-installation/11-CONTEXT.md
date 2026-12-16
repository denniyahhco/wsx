# Phase 11 — Commit guard and hook installation

**Gathered:** 2026-12-16
**Status:** Ready for planning

<domain>
## Phase Boundary

Install WSX pre-commit and pre-push as repository Git config hooks alongside existing user hooks. Refuse staged personal paths on shared and recorded PR branches as specified by GUARD-04. Refuse direct commits to protected branches per GUARD-05 while leaving changes staged. The common Git 2.55 minimum applies before the installer writes config.

During validation, Dennis confirmed through DevFlow that GUARD-05 covers ordinary `git commit`. Automatic merge commits created by `git merge` are outside Phase 11 scope. A real Git fixture confirmed that the same protected branch refuses an ordinary commit and accepts an automatic merge commit. The guard guide documents the event boundary.

</domain>

<decisions>
## Implementation Decisions

### Installed hooks and cut replay

- **D-01:** Use real Git 2.55 or later to install the hooks through `wsx install-hooks`. Drive ordinary `git commit` and `git push` and assert the expected WSX refusals. In the same scenario, run `wsx cut`, prove it replayed at least one commit, and observe zero invocations of the installed pre-commit guard during replay. Use the ordinary commit as the active control for the invocation observation. Retain the roadmap's coexistence checks for user hooks.

### Registration ownership

- **D-02:** Install both hooks when their registrations are absent. An exact, complete registration makes reinstall a successful no-op. Uninstall removes the exact registration and succeeds without changes if both registrations are absent. If the reserved registrations are partial or customized, either operation refuses without changing config, identifies the conflicting keys, and explains how to resolve them. Preserve concurrent unrelated config edits as required by HOOK-01.

### Executable lookup

- **D-03:** Register plain `wsx` commands that resolve through Git's runtime `PATH` and tolerate Git's appended arguments. Document the requirement for terminal, IDE, and CI Git processes. Exercise a real Git operation with `wsx` missing from the hook's `PATH` and assert that the hook failure stops the operation.

### Commit refusal precedence

- **D-04:** When both guards apply, report the protected-branch refusal first. Name the branch, confirm that the changes remain staged, and show `git switch -c <branch>`. On a subsequent commit, evaluate the applicable guards on the destination branch. Cover the overlap and exercise each guard independently, including controls where the other rule cannot cause the expected refusal.

</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` — Phase 11 scope and success criteria.
- `.planning/REQUIREMENTS.md` — GUARD-04, GUARD-05, HOOK-01, HOOK-02, and HOOK-03.
- `.planning/phases/09-pr-cut-replay/09-CONTEXT.md` — Cut records and the scope of replay hook suppression.
- `.planning/phases/10.1-git-compatibility-by-command/10.1-VERIFICATION.md` — Evidence for the Git 2.55 minimum and replay controls.
- `docs/guard.md` — Existing pre-push contract.
- `docs/cut.md` — Existing replay contract.

</canonical_refs>

<code_context>
## Existing Code Insights

- `src/guard/` implements the current pre-push command.
- `src/model/mod.rs` resolves personal paths and defines the namespaces for `wsx new` and `wsx cut` records.
- `src/git/replay.rs` scopes hook suppression to replay children.

</code_context>

<deferred>
## Deferred Work

- Refresh stale verification before milestone audit. Phase 10 UAT 12 and 54 remain deferred for milestone close.
- Stacked rebase holder detection remains tracked in WSX issue #82.

</deferred>
