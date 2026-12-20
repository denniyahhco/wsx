---
phase: 12
review: 12-REVIEW.md
titles: json
findings:
  - id: WR-10
    severity: warning
    disposition: fixed
    title: "`is_init_commit` names a commit by content shape alone, so another branch's identical manifest commit is called init's and its revert or reset is advised"
  - id: WR-11
    severity: warning
    disposition: fixed
    title: "The no-commit verdicts state causes and locations the code never checked; three are false in reproducible cases"
  - id: WR-12
    severity: warning
    disposition: fixed
    title: "The `committed` distinction exists only in prose; JSON consumers cannot tell \"nothing was committed\" from \"a commit landed somewhere unknown\""
  - id: IN-13
    severity: info
    disposition: fixed
    title: "docs say init reads the holder's HEAD only when the workspace branch did not receive init's commit"
  - id: IN-14
    severity: info
    disposition: open
    title: "The refusal variants admit states no code path builds, and message() and advice() disagree on one of them"
  - id: IN-15
    severity: info
    disposition: open
    title: "Already-defended-elsewhere: `commit != tip` in `is_init_commit`"
  - id: IN-16
    severity: info
    disposition: open
    title: "`applied` after a post-commit holder switch says nothing about the switch"
  - id: CR-04
    severity: critical
    disposition: fixed
    title: "`holder_switched` after a successful commit names the wrong commit and tells the user to revert it on another branch"
  - id: WR-02
    severity: warning
    disposition: open
    title: "The suggested next command repeats invalid declarations, so it still fails"
  - id: WR-03
    severity: warning
    disposition: open
    title: "Terminal control bytes reach stderr raw from `--manifest` lines and hook stderr"
  - id: WR-04
    severity: warning
    disposition: open
    title: "`--manifest` is read whole with no size limit, and a FIFO blocks"
  - id: WR-06
    severity: warning
    disposition: open
    title: "The preview's JSON drops the conflicting config records and every record's conflict reason"
  - id: WR-07
    severity: warning
    disposition: open
    title: "The protected-branch refusal disappears when the base remote has no cached HEAD; `--workspace main` commits on `main`"
  - id: WR-08
    severity: warning
    disposition: open
    title: "The merge command names `<remote>/<branch>` by short name, which a local branch or tag of that name overrides"
  - id: WR-09
    severity: warning
    disposition: open
    title: "On the holder path, error exits between staging and the commit's verdict skip the undo and leave `.wsx.conf` staged"
  - id: IN-01
    severity: info
    disposition: open
    title: "`config_conflict` can be raised with zero records"
  - id: IN-02
    severity: info
    disposition: open
    title: "Dead conditions"
  - id: IN-03
    severity: info
    disposition: open
    title: "init reimplements check's classification instead of calling it"
  - id: IN-04
    severity: info
    disposition: open
    title: "`apply` drops the preview's `wsx check` next step on `already_initialized`"
  - id: IN-05
    severity: info
    disposition: open
    title: "The usage error quotes an already C-quoted value"
  - id: IN-08
    severity: info
    disposition: open
    title: "The exit-code tables omit this round's outcomes and usage errors"
  - id: IN-09
    severity: info
    disposition: open
    title: "`Report.proposal` is documented as \"when there is no manifest yet\""
  - id: IN-10
    severity: info
    disposition: open
    title: "`AGENTS` is `pub(crate)`, so the IF-02 allowance's names can reach any module"
  - id: IN-11
    severity: info
    disposition: open
    title: "The acceptance command is offered on outcomes where it cannot succeed, and the merge on outcomes it cannot fix"
  - id: IN-12
    severity: info
    disposition: open
    title: "The `holder_switched` refusal carries its branch and worktree only in prose"
  - id: CR-01
    severity: critical
    disposition: fixed
  - id: CR-02
    severity: critical
    disposition: fixed
  - id: CR-03
    severity: critical
    disposition: fixed
  - id: WR-01
    severity: warning
    disposition: fixed
  - id: WR-05
    severity: warning
    disposition: fixed
  - id: IN-06
    severity: info
    disposition: open
  - id: IN-07
    severity: info
    disposition: open
open: 22
total: 32
recorded: 2026-12-20T15:02:39.330Z
---

# Phase 12: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-10 | warning | fixed | #107, fix commit 3a0f02c (12-21) |
| WR-11 | warning | fixed | #108, fix commit e99c3ea (12-21); item 1's rewritten commit on another writer's commit is named again by its reflog entry; the no-commit messages no longer claim a location |
| WR-12 | warning | fixed | #109, fix commit b88bc4d (12-21) |
| IN-13 | info | fixed | docs commit 49a3938 (12-21), with WR-11's docs change |
| IN-14 | info | open | - |
| IN-15 | info | open | - |
| IN-16 | info | open | - |
| CR-04 | critical | fixed | #106, fix commits 6701a4d and b1e5744 (12-20) (not in the current review) |
| WR-02 | warning | open | - (not in the current review) |
| WR-03 | warning | open | - (not in the current review) |
| WR-04 | warning | open | - (not in the current review) |
| WR-06 | warning | open | - (not in the current review) |
| WR-07 | warning | open | - (not in the current review) |
| WR-08 | warning | open | - (not in the current review) |
| WR-09 | warning | open | - (not in the current review) |
| IN-01 | info | open | - (not in the current review) |
| IN-02 | info | open | - (not in the current review) |
| IN-03 | info | open | - (not in the current review) |
| IN-04 | info | open | - (not in the current review) |
| IN-05 | info | open | - (not in the current review) |
| IN-08 | info | open | - (not in the current review) |
| IN-09 | info | open | - (not in the current review) |
| IN-10 | info | open | - (not in the current review) |
| IN-11 | info | open | - (not in the current review) |
| IN-12 | info | open | - (not in the current review) |
| CR-01 | critical | fixed | #102, fix commit 7150048 (12-13); not reported by the 2026-12-20 re-review (not in the current review) |
| CR-02 | critical | fixed | #104, fix commit 2812f4f (12-14); not reported by the 2026-12-20 re-review (not in the current review) |
| CR-03 | critical | fixed | #101, fix commit 30c8935 (12-12); re-review WR-07: the refusal depends on a cached origin/HEAD (not in the current review) |
| WR-01 | warning | fixed | #103, fix commit 7836f8e (12-13); not reported by the 2026-12-20 re-review (not in the current review) |
| WR-05 | warning | fixed | #105, fix commits 7dd6dd9 and cb5d8d6 (12-15); a switch after the commit lands is CR-04 (not in the current review) |
| IN-06 | info | open | previous review; file outside the 2026-12-20 re-review scope (not in the current review) |
| IN-07 | info | open | previous review; file outside the 2026-12-20 re-review scope (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
