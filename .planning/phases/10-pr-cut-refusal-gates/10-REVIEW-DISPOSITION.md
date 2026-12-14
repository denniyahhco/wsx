---
phase: 10
review: 10-REVIEW.md
titles: json
findings:
  - id: WR-03
    severity: warning
    disposition: open
    title: "Impossible-state guard: the non-UTF-8 byte fallback in the D-06 blank check can never be true"
  - id: IN-08
    severity: info
    disposition: open
    title: "Reasons made only of invisible non-`White_Space` characters still pass D-06"
  - id: IN-09
    severity: info
    disposition: open
    title: "`audit_lists_leaks_by_commit_then_byte_order` copies the body of `audit_refuses_synthetic_personal_path`, and half of its \"truth\" was already pinned"
  - id: WR-01
    severity: warning
    disposition: deferred
    title: "The holder check misses a PR branch held by `rebase --update-refs` in another worktree"
  - id: WR-02
    severity: warning
    disposition: fixed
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
open: 10
total: 12
recorded: 2026-12-14T17:06:43.391Z
---

# Phase 10: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-03 | warning | open | - |
| IN-08 | info | open | - |
| IN-09 | info | open | - |
| WR-01 | warning | deferred | Deferred follow-up: denniyahhco/wsx#82 (https://github.com/denniyahhco/wsx/issues/82). Operator sign-off 2026-12-14: stacked `rebase --update-refs` holder handling is deferred and Phase 10 signed off. Committed D-04 (10-CONTEXT.md line 53) does not include stacked holders and stays unchanged; the phase verifier verified 84/84 must-haves and Validate reported pass. Consequence: a pending rebase ref update can fail; existing safeguards (exact recorded tip for replace, `--force` backup, compare-and-swap update-refs) preserve branch work (not in the current review) |
| WR-02 | warning | fixed | 6a3d8dc fix(10-10), Fixes #81: blank means every char is Unicode whitespace; non-UTF-8 falls back to bytes with ASCII whitespace plus VT (not in the current review) |
| IN-01 | info | open | - (not in the current review) |
| IN-02 | info | open | - (not in the current review) |
| IN-03 | info | open | - (not in the current review) |
| IN-04 | info | open | - (not in the current review) |
| IN-05 | info | open | - (not in the current review) |
| IN-06 | info | open | - (not in the current review) |
| IN-07 | info | open | - (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
