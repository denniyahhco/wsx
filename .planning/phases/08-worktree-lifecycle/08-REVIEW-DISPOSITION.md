---
phase: 08
review: 08-REVIEW.md
titles: json
findings:
  - id: WR-09
    severity: warning
    disposition: open
    title: "An update that brings back a land merge together with a non-own edit to an own path makes a genuinely squash-landed branch refuse (new, pre-existing behaviour)"
  - id: WR-07
    severity: warning
    disposition: open
    title: "The update-merge rule also changes the unrecorded and fallback-fork paths, which the plan says are unchanged (carried forward, still holds)"
  - id: WR-08
    severity: warning
    disposition: open
    title: "A branch made with git and landed is removed as `no_changes` after `wsx new` writes its record at the tip (carried forward, still holds)"
  - id: WR-01
    severity: warning
    disposition: open
    title: "`wsx update` reports an untracked file blocking a fast-forward as exit 6 (carried forward, still holds)"
  - id: WR-02
    severity: warning
    disposition: open
    title: "`wsx rm` on a worktree whose directory is gone fails with exit 6, not `stale_worktree` (carried forward, still holds)"
  - id: WR-03
    severity: warning
    disposition: open
    title: "Workspace commits reached by a hand fast-forward still count as the branch's own (carried forward; path 1 holds)"
  - id: WR-04
    severity: warning
    disposition: open
    title: "The pre-push guard turns off when the only inferred workspace branch has a record (carried forward, still holds)"
  - id: WR-05
    severity: warning
    disposition: open
    title: "`rm --force` prints commit subjects to stderr without quoting (carried forward, still holds)"
  - id: WR-06
    severity: warning
    disposition: open
    title: "A kill or failed record compare-and-swap between the fast-forward and the record move leaves a record that no re-run repairs (carried forward, still holds)"
  - id: IN-07
    severity: info
    disposition: open
    title: "The positive controls never reach `squash_base` (new)"
  - id: IN-06
    severity: info
    disposition: open
    title: "`check`'s doc comment has an unwrapped 122-character line (new)"
  - id: IN-01
    severity: info
    disposition: open
    title: "Four copies of the run/report/exit code path in the CLI (carried forward, still holds)"
  - id: IN-02
    severity: info
    disposition: open
    title: "A not-landed verdict with no fork gives an empty path list (carried forward, still holds)"
  - id: IN-03
    severity: info
    disposition: open
    title: "The `checked_out_elsewhere` message claims a check the code does not make (carried forward, still holds)"
  - id: IN-04
    severity: info
    disposition: open
    title: "Refusal fix text differs from the docs and the other commands (carried forward, still holds)"
  - id: CR-02
    severity: critical
    disposition: open
    title: "The squash step's base can be a land merge that already holds the branch's own commits, so a half-landed branch is removed"
  - id: IN-05
    severity: info
    disposition: open
    title: "The started-branch record controls assert `contains`, so they pass while `rm` also names a workspace file as the branch's own (new)"
  - id: CR-01
    severity: critical
    disposition: open
    title: "`wsx rm` from inside the branch's worktree removes the worktree, then fails and keeps the branch and record"
open: 18
total: 18
recorded: 2026-12-09T21:00:20.087Z
---

# Phase 08: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-09 | warning | open | - |
| WR-07 | warning | open | - |
| WR-08 | warning | open | - |
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| WR-06 | warning | open | - |
| IN-07 | info | open | - |
| IN-06 | info | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| CR-02 | critical | open | - (not in the current review) |
| IN-05 | info | open | - (not in the current review) |
| CR-01 | critical | open | - (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
