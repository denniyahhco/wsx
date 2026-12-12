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
