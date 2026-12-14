---
phase: quick-261214-hw0
plan: 01
status: complete
---

# Stream commit subjects for forced cuts

Commit `bd792cf` fixes [WSX #83](https://github.com/denniyahhco/wsx/issues/83).
The Git log reader streams commit IDs on stdin, checks full IDs in request
order, and returns the same abbreviated IDs and subjects to its callers.

- The forced-cut contract test failed against the old implementation when
  its Git wrapper required stdin. The same test passed with the fix.
- A disposable repository reproduced the original argument-limit error. The
  rebuilt binary then reported all 45,000 distinct subjects with their
  correct commit IDs, in order, and backed up the original tip. Controls
  with 100 commits passed before and after that run.
- The host `scripts/check.sh all` completed with exit 0 and 1,820 tests passed,
  27 skipped. The sandbox run hit namespace restrictions. Dependency checks
  and Cargo Machete passed. Logs are under `target/gsd/10-issue-83-*.log`.
- [WSX #84](https://github.com/denniyahhco/wsx/issues/84) is a deferred Phase 10
  follow-up alongside [WSX #82](https://github.com/denniyahhco/wsx/issues/82).
