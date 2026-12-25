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
    disposition: fixed
    title: "Doctor says healthy while Git skips both wsx hooks"
  - id: WR-02
    severity: warning
    disposition: fixed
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
open: 0
total: 14
recorded: 2026-12-25T07:28:55Z
---

# Phase 13: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | fixed | #141, tests 22435e5, fix 223e06b (D-29) |
| WR-01 | warning | fixed | #141, fix b850f5f (D-33): doctor reports an event git has turned off as `hook_event_disabled`, exit 1 |
| WR-02 | warning | fixed | #141, notices in 6c98b7d, verdict in 01e6682 (D-34): an unconfigured repository keeps exit 0 and is no longer called healthy |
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

WR-01 and the second half of WR-02 waited for the operator, who decided them on 2026-12-25 (D-33,
D-34); see the last section. `scripts/check.sh all` at f364c30 exited 0 with 2066 tests passed and
27 skipped. CI was not run.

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

## Operator decisions D-33 to D-36

The four decisions of 2026-12-25. The first three are listed with their attribution in a third
comment on #141; D-36 is issue #140.

| Item | Decision | Disposition | Source |
|------|----------|-------------|--------|
| WR-01 | D-33 | fixed | #141, fix b850f5f. Doctor reads `hook.pre-commit.enabled` and `hook.pre-push.enabled` over every scope the worktree sees, without the config lock, and reports an event that is off as `hook_event_disabled` after the registration, with the key, scope, origin and a fix. `wsx install-hooks` is unchanged. doctor.v1 was edited in place and re-pinned |
| WR-02 | D-34 | fixed | #141, fix 01e6682. The verdict of an unconfigured repository is "no problems found; this repository is not configured for wsx", exit 0. The JSON is unchanged: it has no field that states health, and `configured` is false |
| Hook advice | D-35 | fixed | #141, fix c5fe9a0, test a9c5991. With a step to do by hand, doctor and the installer print only such steps and `wsx doctor`. Before, pasting the block removed three of the repository's own records while an included file held the fourth, a registration git ran |
| Option-like names | D-36 | fixed | #140, fix 7890d96. `shell_word` and `shell_path` have no form for a name that starts with `-`, and the model errors say the fix in prose for such a remote or branch |

What git 2.56.1 showed for D-33, with `git hook list` and real commits and pushes: the event is off
when the last record of the key that holds a boolean is false, over system, global, local, worktree
and command scope, in a bare repository too. False is `false`, `no`, `off`, an empty value or an
integer equal to zero (`0`, `00`, `-0`, `0k`, `0x0`), in any case. Git skips a value that is no
boolean (`maybe`, `0 `, an integer past C's `int`), so an earlier record decides. The variable
matches in any case and the event name only as written: `[hook "PRE-COMMIT"]` turns nothing off.
`hook.enabled`, `hook.<event>.jobs` and `hook.<event>.parallel` turn nothing off. A record with no
value makes git stop with an error, so doctor does not report it. `hook.wsx-pre-*.enabled` was
already a registration conflict.

Each new test failed first for its reason: doctor exited 0 with the event off; the verdict said
healthy; pasting the printed block removed a registration git ran; `git fetch '--upload-pack=x'`
was printed. Each guard has a control that fails when the guard is taken out.

Not verified: doctor in a bare repository as a whole run (the read itself is tested there); a Git
other than 2.56.1; a remote or branch named with `-` in the reports of `wsx sync`, `new`, `rm`
and `init`, which go through the same `shell_word` rule and its property test but have no test
of their own for such a name.

At 7890d96 `scripts/check.sh all`, `scripts/check.sh deps` and two full runs of
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh` each exited 0, the test runs with 2086 tests
passed and 27 skipped. CI was not run.
