# Phase 09 external review

PR #78 head `a961cb7eab77a555ed364e334e49dc66df033ad4` was reviewed on 2026-12-12. The completed DeepSeek Flash lane inspected the public source archive, changed-file list, and final repair diff. It exercised no tests. The broader DeepSeek run timed out, Gemini and Claude reached their quotas, and the alternate DeepSeek Pro alias was rejected by the gateway.

## Disposition

No blocking regression was identified within the completed review's scope. The reviewed head passed the full native gate with 1,713 tests passed and 28 skipped. GitHub's Test, Format, Clippy, and advisory dependency checks also passed for that head.

| Finding | Evidence on the reviewed head | Disposition |
|---|---|---|
| JSON preserves Git diagnostic text | `src/cli/mod.rs:608–618` escapes terminal diagnostics and passes the original message to the JSON serializer. `docs/cut.md` describes the JSON message as Git's text. | The terminal fix satisfies the Phase 09 contract. Consumers that display decoded JSON need their own terminal escaping. |
| A mismatched cut record shares the competing-branch refusal | `src/cut/mod.rs:483–512` verifies both output refs and refuses when either differs. `tests/harness/contract.rs:1751` covers the matching branch and foreign record. | Retain the conservative refusal and the live branch's record. More specific guidance belongs with Phase 10's existing-target behavior. |
| The raw history parser treats a missing separator as an empty message | `src/git/replay.rs:49–77` parses commit and parent IDs. The parser trusts remaining raw headers from Git. | Valid empty messages are verified. The review identified a malformed-output coverage gap and supplied no example from supported Git that silently loses a message. |
| A scoped cut omits commits without a matching subject | `docs/cut.md:20–24` documents selection by subject. `tests/harness/contract.rs:1831` verifies traversal past an empty-message commit. | Expected in Phase 09. Phase 10 covers refusals when scoped selection would omit code. |
| The refusal schema guard checks kind strings | `src/cut/report.rs:395–470` checks the documented kinds. `src/cut/mod.rs:215` maps pre-existing upstream configuration to `pr_branch_blocked`. | No schema violation was found. The guard has limited coverage for variants sharing an existing kind. |
| Effective upstream configuration includes other Git scopes | `src/git/config.rs:224–241` reads effective config because includes and worktree config can supply the setting. | Intentional for the no-upstream guarantee. More explicit documentation would help operators diagnose inherited configuration. |

The review also identified untested recovery branches involving a substituted branch tip or symref, and no dedicated worker racing branch creation after the stale-record transaction prepares. These are evidence limits. The available controls cover loss of acknowledgment, a foreign record, a competing publication, branch creation before stale-record transaction preparation, and failed cleanup after successful publication.

## Published gap-fix follow-up

Claude Opus and DeepSeek Flash independently reviewed the public delta from `a961cb7` to PR #78 head `7f3783b88b928bba47e3edf5e5d24e79e1dc4354`. Both completed static inspections and found no blocking defect. The delta preserves valid empty and signed records, rejects malformed message lines following single-line headers, tests lost acknowledgment for a wrong branch tip and a symbolic branch, and verifies the absence lock with the same creation succeeding after commit.

The follow-up checked the claims outside both review snapshots. `src/cut/scope.rs:5–14` rejects an empty subject, and `tests/harness/contract.rs:1884` covers scoped traversal past an empty message. `src/git/config.rs:224–241` uses the effective Git config lookup. A scratch repository using the same arguments returned settings from an include and the worktree, global, and system scopes.

The guide states the required branch-tip and record-ID matches after a lost reply. DeepSeek suggested also stating that both refs must be direct. That is a nonblocking clarification because the implementation requires direct refs at `src/cut/mod.rs:492–498` and the new branch fixture exercises the symbolic case. A signed empty-message end-to-end fixture and malformed output whose missing separator follows an extended header were outside the verified behavior of the delta.

The exact PR head passed the full native suite with 1,718 tests passed and 28 skipped. Formatting, Clippy, dependency auditing, and the unused-dependency check passed. The earlier cut review covers the preceding PR head.
