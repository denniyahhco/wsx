---
phase: 06
review: 06-REVIEW.md
titles: json
findings:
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
  - id: IN-01
    severity: info
    disposition: open
    title: "`push_urls_unread` is missing from the JSON object"
  - id: IN-02
    severity: info
    disposition: open
    title: "Unused `$defs/nullable_bytes` in the pre-push schema"
  - id: IN-03
    severity: info
    disposition: open
    title: "Unreachable `(CommandId::PrePush, _)` arm duplicates `parse()`'s count check"
  - id: IN-04
    severity: info
    disposition: open
    title: "A one-off push URL from `GIT_CONFIG_GLOBAL` or `GIT_CONFIG_SYSTEM` counts as \"saved\""
open: 8
total: 8
recorded: 2026-11-20T13:55:09.969Z
---

# Phase 06: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
