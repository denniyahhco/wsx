---
phase: "09"
reviewed_head: a961cb7eab77a555ed364e334e49dc66df033ad4
---

# Phase 09 external-review gap fixes

1. Reject malformed separator-less raw history with message-shaped lines outside an extended header. Keep valid empty messages, including signed records. Demonstrate a failing parser control before changing the code.
2. Exercise a different branch tip and a symbolic branch in lost-acknowledgment recovery. Prove a prepared absence check excludes a concurrent writer, then show that the same creation succeeds once the transaction releases the lock.
3. Describe empty subjects in scoped selection, existing ref or record conflicts, inherited tracking config, and the distinction between terminal diagnostics and JSON text. Check the shared-kind upstream refusal in the documentation guard.
4. Run focused red and green controls and the project checks. Refresh the graph and the Phase 09 verification fingerprint. Record the disposition in the quick summary.

The review found no breach of the current JSON schema or of the existing-target refusal contract. Preserve both. Leave richer re-cut behavior and incomplete-scope policy to Phase 10, and the minimum-version change to Phase 10.1.
