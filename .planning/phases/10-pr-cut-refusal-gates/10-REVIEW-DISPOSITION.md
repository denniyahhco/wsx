---
phase: 10
review: 10-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: open
    title: "The holder check misses a PR branch held by `rebase --update-refs` in another worktree"
  - id: WR-02
    severity: warning
    disposition: open
    title: "The `--allow-incomplete` blank check accepts vertical tab and Unicode whitespace"
  - id: IN-01
    severity: info
    disposition: open
    title: "The Gate A refusal still tells the user to declare paths when the real cause is being behind"
  - id: IN-02
    severity: info
    disposition: open
    title: "`--force` prints its discard block before checks that can still refuse"
  - id: IN-03
    severity: info
    disposition: open
    title: "The `refused` schema leaves success-only members unconstrained"
  - id: IN-04
    severity: info
    disposition: open
    title: "The Gate A refusal reports `source_branch` and `source_tip` as null even though both were read"
  - id: IN-05
    severity: info
    disposition: open
    title: "`wsx check` still suggests only `only <path>` for an undeclared addition"
  - id: IN-06
    severity: info
    disposition: open
    title: "A forced cut whose backup name nests inside another branch's backup fails with a git error, not a refusal"
  - id: IN-07
    severity: info
    disposition: open
    title: "Gate B does not treat a file that replaces a base directory as a new path"
open: 9
total: 9
recorded: 2026-12-14T00:49:07.829Z
---

# Phase 10: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - |
| IN-06 | info | open | - |
| IN-07 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
