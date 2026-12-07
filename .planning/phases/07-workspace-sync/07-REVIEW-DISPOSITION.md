---
phase: 07
review: 07-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: open
    title: "A failure after a committed merge is reported as `git_failed`, which the docs say means \"nothing was merged\""
  - id: WR-03
    severity: warning
    disposition: open
    title: "A workspace branch checked out in two worktrees is merged in the first one and moved under the second"
  - id: WR-04
    severity: warning
    disposition: open
    title: "A `git am` session is reported as a rebase, and the printed fix fails"
  - id: WR-05
    severity: warning
    disposition: open
    title: "A failed probe around this run's merge in another worktree still surfaces as a raw `git_failed`, with no mid-merge advice"
  - id: IN-01
    severity: info
    disposition: open
    title: "`docs/sync.md` says a `dirty_worktree` refusal fetched nothing, but two of its three sites run after the fetch"
  - id: IN-02
    severity: info
    disposition: open
    title: "Human output drops a diverged or stale local integration branch on refusals before the merge"
  - id: IN-03
    severity: info
    disposition: open
    title: "The JSON `fix` for a merge left in wsx's own worktree is a command that fails as given"
  - id: IN-04
    severity: info
    disposition: open
    title: "`sync::run` is about 200 lines; `failed_merge` needs a `too_many_arguments` exemption"
  - id: IN-05
    severity: info
    disposition: open
    title: "The `io` row in `docs/sync.md` names only the lock, but `Error::Io` has other sources"
  - id: IN-06
    severity: info
    disposition: open
    title: "The failed-abort message repeats \"git merge --abort\" three times and puts git's multi-line stderr inside one sentence"
  - id: WR-02
    severity: warning
    disposition: open
    title: "A failing `git merge --abort` in another worktree surfaces as a raw `git_failed`, without the `merge_not_aborted` recovery advice"
open: 11
total: 11
recorded: 2026-12-07T06:57:39.670Z
---

# Phase 07: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-01 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - |
| IN-06 | info | open | - |
| WR-02 | warning | open | - (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
