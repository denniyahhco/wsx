---
status: verified
reviewed_head: cff613af16ae1444a6ebe6c0d7d022e2b846ee5a
---

# Phase 11 gap-fix local review

Reviewed the staged follow-up against the two findings at `607f52b`.

- Publication uses a candidate under an owner-only directory on the common config filesystem. The public lock is kept open for identity checks and remains in place during publication. The last ownership check refuses a detected replacement before rename. If ownership changes after that check, the public lock path cannot supply the bytes renamed over the config. Live-lock removal can still break writer coordination.
- The classifier accepts recognized ref diagnostics as lines of stderr for the expected Git subcommand option and exit status. The exact-ref reader runs Git in the C locale. The guard preserves a synthetic unrelated ref or blob read error as a Git failure.
- The original implementation failed both added controls. The installer published the public lock inode, and an otherwise identical broken-ref call exited 6 with tracing enabled. The repaired transaction asserts a different config inode, and the broken-ref and missing-object controls require exit 5 with tracing either way. The latter also verifies record-removal guidance. An earlier replacement case verifies that a detected replacement and the live config survive refusal.
- No additional findings in the changed code on this local review.

## Verification

- The focused native run passed four cases. The actual Husky 9.1.7 lane passed separately.
- The stock Git 2.55.0 image produced the expected broken-ref and missing-object diagnostic lines with tracing both on and off. The WSX scenarios ran against Git 2.56.x.
- The pinned project gate passed formatting, Clippy and 1,838 tests, with 27 skipped. The outer timeout returned 124 after the success marker was written. Docker independently recorded container exit 0.
- The dependency gate and cargo-machete passed. The code review covers the staged source committed in `cff613a`.

Logs are under `target/gsd/phase-11-external-review/` with the `gap-fix-` prefix. The gap fixes are local on `feature/phase-11` and tracked under [WSX #95](https://github.com/denniyahhco/wsx/issues/95). Publication and a fresh independent external review are pending.
