---
phase: 06
review: 06-REVIEW.md
titles: json
findings:
  - id: IN-01
    severity: info
    disposition: open
    title: "The D-07 pin checks that the flag is present, not that it wins"
  - id: IN-02
    severity: info
    disposition: open
    title: "The refusal assertion pins one hit, not both commits"
  - id: IN-03
    severity: info
    disposition: open
    title: "The test covers only an untracked `.gitmodules` in the primary worktree"
  - id: WR-01
    severity: warning
    disposition: open
    title: "Range diff hides gitlink changes when submodule ignore config is set"
  - id: WR-02
    severity: warning
    disposition: open
    title: "The documented fix for a hit (\"Remove the path from the branch\") is itself refused"
  - id: WR-03
    severity: warning
    disposition: open
    title: "With `--json`, a hit refusal does not end stderr with the bypass hint"
  - id: WR-04
    severity: warning
    disposition: open
    title: "An update whose status is `None` would be reported as `Deleted` (fail-open)"
  - id: IN-04
    severity: info
    disposition: open
    title: "A one-off push URL from `GIT_CONFIG_GLOBAL` or `GIT_CONFIG_SYSTEM` counts as \"saved\""
open: 8
total: 8
recorded: 2026-11-20T18:30:15.547Z
---

# Phase 06: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| WR-01 | warning | open | - (not in the current review) |
| WR-02 | warning | open | - (not in the current review) |
| WR-03 | warning | open | - (not in the current review) |
| WR-04 | warning | open | - (not in the current review) |
| IN-04 | info | open | - (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
