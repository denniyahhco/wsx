---
phase: 10
review: 10-REVIEW.md
titles: json
findings:
  - id: WR-04
    severity: warning
    disposition: fixed
    title: "Large discard lists exceed the process argument limit"
  - id: WR-05
    severity: warning
    disposition: deferred
    title: "A valid branch name can exceed the backup lock filename limit"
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
total: 14
recorded: 2026-12-14T17:50:05Z
---

# Phase 10: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-05 | warning | deferred | Deferred alongside WR-01 per operator direction. The failure is limited to long ref components and preserves the branch. [WSX #84](https://github.com/denniyahhco/wsx/issues/84) |
| WR-04 | warning | fixed | `bd792cf` streams commit IDs on stdin. The 45,000-commit case passed with correct subject order and backup. [WSX #83](https://github.com/denniyahhco/wsx/issues/83) |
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

## Checkpoint evidence (quick 261213-rv5, 2026-12-13)

- WR-02 / D-06: four new CLI tests (`\x0b`, U+3000, U+00A0, mixed) failed before 6a3d8dc (exit 3, log `target/gsd/261213-rv5-red.log`) and pass after it (`target/gsd/261213-rv5-green.log`). Unchanged controls pass before and after: `"real reason"`, `"\u{3000}ok\u{3000}"` and non-UTF-8 `b"\xffx"` exit 3, and the existing `""` and `" \t "` cases exit 2.
- 10-03 leak-order backstop: `cut::tests::audit_lists_leaks_by_commit_then_byte_order` (8a8e9d3) passes only synthetic candidates to the production audit (approved c0170bb fixture scope) and pins newer commit first, then diff-tree byte order inside a commit. Swapping the expected order made it fail.
- 10-09 multi-entry order backstop: `contract::cut_json_lists_incomplete_commits_in_order`, `contract::cut_record_lists_left_out_commits_in_order` and `contract::cut_record_lists_landed_commits_in_order` (a3bdf4b) use ordinary local CLI fixtures and pin `replay_range` order for two omitted and two landed commits. Swapping the expected JSON arrays made them fail; the record-line lists were not swapped separately.
- Full suite on a3bdf4b: `scripts/check.sh all` exit 0, 1820 run, 1820 passed, 27 skipped.
- WR-01 (2026-12-14): deferred, not open. The 2026-12-13 round left it for an operator decision without changing D-04; at Phase 10 sign-off on 2026-12-14 the operator deferred it to denniyahhco/wsx#82 (https://github.com/denniyahhco/wsx/issues/82). See the table row. D-04 and production code unchanged.

## Re-review notes (incremental review 05dffd8, 2026-12-14)

- The incremental re-review of the rv5 commits (6a3d8dc, 8a8e9d3, a3bdf4b) reported three findings under fresh ids WR-03, IN-08 and IN-09; the reviewer's draft reused WR-01, IN-01 and IN-02 and was renumbered before commit so the WR-01 deferral row is not overwritten.
- WR-03 is left `open` for the operator. Checked against `src/cli/mod.rs:594-601`: the non-UTF-8 arm is unreachable (every byte it accepts is ASCII, and an all-ASCII string is valid UTF-8), so every non-UTF-8 reason is accepted. That is consistent with the comment's stated rule (only ASCII whitespace and VT count as blank), so no input gets a wrong verdict today; the arm is dead code. Production code unchanged in this sign-off.
