---
status: complete
quick_id: 261212-h1t
repair: 2e7a3a44b75e99d359250f7e504f1f14b74aad47
---

# Phase 09 cut verification repairs

The local signed repair resolves the five findings in the Phase 09 verification at `7ba041b`. It confirms ambiguous publication against both direct refs, preserves success after a worktree cleanup error, checks branch absence in stale-record deletion, preserves empty messages, escapes terminal controls in Git diagnostics, and refuses target names with pre-existing merge configuration. The existing JSON refusal kind `pr_branch_blocked` covers that configuration. The Git minimum follow-up stays in 09-17.

## Verification

- Baseline fixtures reproduced the five findings before production changes. The missing-reply fixture ran separately after fixing its relay to close stdin after forwarding `commit`.
- The revised focused run passed 19 tests. It includes a genuine competitor, a same-tip mismatched record, and the existing fork-layout diagnostic.
- Dependency audit and unused-dependency checks passed. The repair changes no dependency inputs.
- The full native host and pinned-image gates each passed 1,713 tests with 28 skipped against the signed repair. Both gates also passed formatting and Clippy. Their logs, exit files, and tested-commit records are under `target/gsd/`.

## Advisory self-review

The initial host run caught a compatibility regression when the generic renderer escaped the formatting of an existing configuration diagnostic. The revised code escapes Git errors and preserves existing configuration guidance. The focused rerun passed the existing diagnostic contract. Gitleaks reported no leaks. The native rerun exposed a test-only selector that missed a new object ID ending in zero. The hook fixture now considers the complete ID. The focused run passed again after that correction. The native host run used the project gate outside the sandbox after a namespace probe passed. The sandbox denied the ownership fixtures.

## Operator decision

The commit hook required an attributed issue. DevFlow question `18f091d646b110fb` asked how to close out the local commit. Denniyahh authorized one attributed GitHub issue and the normal local signed commits. Issue [#77](https://github.com/denniyahhco/wsx/issues/77) records the gaps and their attribution.
