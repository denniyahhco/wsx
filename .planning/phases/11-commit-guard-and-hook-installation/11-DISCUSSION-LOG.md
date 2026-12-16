# Phase 11 — Commit guard and hook installation discussion

> Discussion record. The decisions for planning are in 11-CONTEXT.md.

**Date:** 2026-12-16

The operator delegated the four discussion answers and then said “proceed.” The assistant proposed the choices below, and the operator authorized recording them.

| Area | Options considered | Decision |
|---|---|---|
| Installed hooks and replay | Require an installed-hook replay scenario or rely on existing replay tests | Require the real Git scenario with active invocation controls. |
| Reserved hook config | Refuse partial or customized registrations or reconcile them automatically | Refuse and identify conflicts. Keep exact installs and absent uninstalls idempotent. |
| Executable lookup | Resolve from Git's runtime `PATH` or pin the executable at install time | Use Git's runtime `PATH`, document its requirements, and verify operation failure when the binary is missing. |
| Refusal precedence | Report both refusals together or lead with the branch refusal | Lead with the protected branch and recovery command. Verify both guards independently and when they overlap. |

The existing milestone-close verification deferral covers the matched pending todo. Phase 10 UAT 12 and 54 and WSX issue #82 retain their recorded follow-up scope.
