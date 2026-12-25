---
phase: 13
review: 13-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "`wsx status` fetches from the remote in a partial clone, and fails offline"
  - id: WR-01
    severity: warning
    disposition: open
    title: "Doctor says healthy while Git skips both wsx hooks"
  - id: WR-02
    severity: warning
    disposition: open
    title: "Doctor says healthy in an unconfigured repository, where the push guard checks nothing"
  - id: WR-03
    severity: warning
    disposition: fixed
    title: "Doctor gives the wrong fix when the workspace is only behind"
  - id: WR-04
    severity: warning
    disposition: fixed
    title: "The fix doctor prints for a hook conflict leads to a second refusal"
  - id: WR-05
    severity: warning
    disposition: fixed
    title: "A corrupt branch ref is reported as \"no commit yet\" or \"gone\""
  - id: WR-06
    severity: warning
    disposition: fixed
    title: "A worktree created during the run is reported with false facts"
  - id: WR-07
    severity: warning
    disposition: fixed
    title: "Status says no branch is checked out in a worktree that is mid-rebase"
  - id: WR-08
    severity: warning
    disposition: fixed
    title: "One worktree wsx may not read makes the whole report fail"
  - id: WR-09
    severity: warning
    disposition: fixed
    title: "No test covers the no-fetch and one-resolve promises"
  - id: IN-01
    severity: info
    disposition: fixed
    title: "The landed check writes temporarily into `.git/objects`"
  - id: IN-02
    severity: info
    disposition: fixed
    title: "A new branch with no work reads \"landed (no changes)\""
  - id: IN-03
    severity: info
    disposition: fixed
    title: "In a bare repository doctor does not see one-off hook config that install-hooks sees"
  - id: IN-04
    severity: info
    disposition: fixed
    title: "A broken cut record behind a symlinked directory would read as not cut"
open: 2
total: 14
recorded: 2026-12-25T07:28:55Z
---

# Phase 13: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | fixed | #141, tests 22435e5, fix 223e06b (D-29) |
| WR-01 | warning | open | waits for the operator; no code changed |
| WR-02 | warning | open | #141, notice half fixed in 6c98b7d: doctor prints check's two notices. Whether an unconfigured repository is a problem, with exit 1, waits for the operator |
| WR-03 | warning | fixed | #141, fix 6c98b7d |
| WR-04 | warning | fixed | #141, fix 87c3ace |
| WR-05 | warning | fixed | #141, fix 37b0748 (D-31). A worktree on a corrupt branch read as no branch, not as no commit yet, because git's worktree listing names none; it now exits 6 too |
| WR-06 | warning | fixed | #141, fix 37b0748 |
| WR-07 | warning | fixed | #141, fix 74edbd4 (D-30) |
| WR-08 | warning | fixed | #141, fix 74edbd4 (D-30) |
| WR-09 | warning | fixed | #141, no-fetch tests 22435e5 and 223e06b, one-resolve test f364c30 |
| IN-01 | info | fixed | #141, wording only, 5f4eb9e; the check itself is unchanged |
| IN-02 | info | fixed | #141, fix 5f4eb9e; the JSON value stays `no_changes` |
| IN-03 | info | fixed | #141, documented in 5f4eb9e; the behavior is unchanged |
| IN-04 | info | fixed | #141, fix 5f4eb9e |

Dispositions: `open` (recorded, not yet triaged, or waiting for the operator), `fixed`, `skipped`, `deferred`.

WR-01 and the second half of WR-02 are open for the operator to decide. `scripts/check.sh all` at
f364c30 exited 0 with 2066 tests passed and 27 skipped. CI was not run.

## Container gate and re-review of the fixes

The findings of the second round, listed with their attribution in a comment on #141. They are not in
`13-REVIEW.md`, so the counts above do not include them.

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| A | gate failure | fixed | #141, fix 5f4f738, test only. `doctor_separates_the_git_diagnoses` failed because `.git/objects/maintenance.lock` went away between its two inventories. The fixture's own `git commit` had started `git maintenance run --auto --detach`, as its trace shows; wsx ran only `git --version`. The fixture now turns automatic maintenance off, and the comparison names the paths that differ. `git_compatibility_refuses_before_effects` shares the fixture and the fix |
| N1 | warning | fixed | #141, fix 48dc6c8 (D-32). An intact registration in the repository's own config is also left out of the steps, so pasting them never removes it |
| N2 | warning | fixed | #141, wording only, a54ea8e (D-32) |
| N3 | warning | fixed | #141, fix a54ea8e |
| N4 | info | fixed | #141, documented in a54ea8e and 81e6e90; the behavior is unchanged (D-32) |
| N5 | info | fixed | #141, fix a54ea8e (D-32), test 81e6e90 |
| N6 | info | fixed | #141, fix a54ea8e, test 81e6e90 |
| N7 | info | fixed | #141, fix a54ea8e: the git directory found there must be one of this repository's, which costs no further git child |
| N8 | info | fixed | #141, fix 48dc6c8 |

At 81e6e90 `scripts/check.sh all` and two full runs of `scripts/check-in-container.sh` each exited 0 with
2075 tests passed and 27 skipped. CI was not run.
