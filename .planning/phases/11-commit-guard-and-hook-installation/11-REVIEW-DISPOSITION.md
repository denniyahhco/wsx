---
phase: 11
review: 11-REVIEW.md
titles: json
findings:
  - id: WR-02
    severity: warning
    disposition: open
    title: "The `cut_record_invalid` recovery advises `wsx cut --force`, which cut refuses for an unknown record version"
  - id: WR-03
    severity: warning
    disposition: open
    title: "A signal while the installer holds the config lock leaves a stale `config.lock`"
  - id: WR-04
    severity: warning
    disposition: fixed
    title: "The installer claims `hook.wsx-pre-commit.<x>`, a different hook name, contradicting \"only them\""
  - id: IN-01
    severity: info
    disposition: open
    title: "The personal-path refusal wording treats an impossible `None` rule as \"is main\""
  - id: IN-02
    severity: info
    disposition: open
    title: "The same constant is defined in two modules"
  - id: IN-03
    severity: info
    disposition: open
    title: "Any bad `read_blobs` output is reported as \"not a blob\""
  - id: IN-04
    severity: info
    disposition: open
    title: "The conflict advice cannot fix `command`-scope records"
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "The installer misreads its own registration as a conflict when run from a worktree subdirectory"
  - id: WR-01
    severity: warning
    disposition: skipped
    title: "The protected-branch guard does not cover `git merge` (and other non-`git commit` commits), and the docs do not say so"
open: 6
total: 9
recorded: 2026-12-16T23:29:30.838Z
---

# Phase 11: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-02 | warning | open | - (not in the current review) |
| WR-03 | warning | open | - (not in the current review) |
| WR-04 | warning | fixed | 8026d21 and c5f9cea, with passing exact ownership regressions (not in the current review) |
| IN-01 | info | open | - (not in the current review) |
| IN-02 | info | open | - (not in the current review) |
| IN-03 | info | open | - (not in the current review) |
| IN-04 | info | open | - (not in the current review) |
| CR-01 | critical | fixed | 0f12916 and nested registration regression (not in the current review) |
| WR-01 | warning | skipped | Dennis, DevFlow 18f9db2eb9a9bda9. Ordinary commit scope documented (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
