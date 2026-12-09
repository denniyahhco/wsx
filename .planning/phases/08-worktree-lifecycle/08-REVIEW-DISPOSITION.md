---
phase: 08
review: 08-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: open
    title: "`wsx rm` from inside the branch's worktree removes the worktree, then fails and keeps the branch and record"
  - id: WR-01
    severity: warning
    disposition: open
    title: "`wsx update` reports an untracked file blocking a fast-forward as exit 6 `git_failed`, not the documented refusal"
  - id: WR-02
    severity: warning
    disposition: open
    title: "`wsx rm` on a worktree whose directory is gone fails with exit 6, not `stale_worktree` with a fix"
  - id: WR-03
    severity: warning
    disposition: open
    title: "The landed check counts a workspace commit reached by a fast-forward as the branch's own, so `rm` refuses wrongly and `--force` lists it as discarded"
  - id: WR-04
    severity: warning
    disposition: open
    title: "The pre-push guard turns off when the only inferred workspace branch has a record"
  - id: WR-05
    severity: warning
    disposition: open
    title: "`rm --force` prints commit subjects to stderr without quoting, so control bytes reach the terminal"
  - id: IN-01
    severity: info
    disposition: open
    title: "Four copies of the run/report/exit code path in the CLI"
  - id: IN-02
    severity: info
    disposition: open
    title: "A not-landed verdict with no fork gives an empty path list and a `wsx sync` fix that cannot help"
  - id: IN-03
    severity: info
    disposition: open
    title: "The `checked_out_elsewhere` message claims a check the code does not make"
  - id: IN-04
    severity: info
    disposition: open
    title: "Refusal fix text differs from the docs and from the other commands"
open: 10
total: 10
recorded: 2026-12-09T00:22:35.884Z
---

# Phase 08: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | open | - |
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
