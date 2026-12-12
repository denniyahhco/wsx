---
status: complete
verification: passed
phase: "09"
reviewed_head: a961cb7eab77a555ed364e334e49dc66df033ad4
repair_commit: 1b4a07061b9278fd0d1dc3acf522665453f242ee
---

# Phase 09 external-review gap fixes

The parser rejects message-shaped continuation lines outside extended headers if Git's raw output has no message separator. It preserves valid empty messages, including empty messages on signed entries.

New controls check lost-acknowledgment recovery when the branch points to a different commit or is symbolic, and confirm that a prepared absence check holds until the stale-record deletion commits. The documentation guard covers upstream configuration under the shared refusal kind.

The cut guide explains empty subjects during scoped selection, recovery from a lost publication reply, inherited upstream configuration, and the terminal rendering boundary for JSON consumers. The existing JSON schema and refusal kinds remain the contract. Incomplete-scope refusal and richer existing-target behavior belong to Phase 10. The minimum-version change belongs to Phase 10.1.

## Verification

| Check | Result | Evidence under `target/gsd/` |
|---|---|---|
| Malformed-output baseline | Expected parser assertion failed | `09-external-raw-red.log` |
| Safeguard negative controls | Four expected failures with the relevant conditions removed. The original source and test conditions were restored. | `09-external-guards-red.log` |
| Focused checks | 15 passed | `09-external-focused.log` |
| Fresh native gate | 1,718 passed, 28 skipped, exit 0. Dependency audit and cargo-machete passed. | `09-external-host-fresh.log` |
| Mac-hosted pinned-image gate | 1,718 passed, 28 skipped, exit 0 | `09-external-pinned.log` |
| Graphify | Refreshed successfully | `09-external-graphify.log` |

The first native run reused fixture binaries pointing at a removed temporary PR checkout. A checkout-specific target directory removed that variable. Both completed full gates tested the binary diff committed as `1b4a070`.
