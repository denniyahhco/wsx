---
phase: quick
plan: 261216-rhd
---

# Fix Phase 11 external review findings

Track the confirmed findings in [WSX #95](https://github.com/denniyahhco/wsx/issues/95).

1. Keep the lock owner-only when writing config. Check the file identity before publication and preserve a replacement lock. Extend the installed command's transaction controls.
2. Preserve Git runtime errors during cut-record inspection and keep repair guidance for recognized record defects. Test both failure paths through the installed pre-commit hook.
3. Correct retry, unborn-branch and detached-HEAD guidance. Verify the first-commit recovery leaves the working file intact. Describe locking in terms of the common config.
4. Run the project gates and inspect the staged diff before recording the local commits.
