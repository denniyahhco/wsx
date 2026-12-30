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
| Option-like names | D-36 | fixed | #140, fix 7890d96, regression fix bdaaa76. `shell_word` and `shell_path` have no form for a name that starts with `-`, and every caller leaves the command out and says the step in prose when there is no form. 7890d96 alone left `wsx init` printing `git merge` with such a name unquoted; see below |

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
other than 2.56.1.

### Regression from 7890d96, fixed in bdaaa76

The claim made here at 7890d96, that `wsx sync`, `new`, `rm` and `init` were covered through
`shell_word`'s rule and its property test, was wrong for init. Its `integration_not_merged`
refusal built `git merge <target>` from a prose helper that fell back to display quoting when
`shell_word` had no form, so once a name starting with `-` had none, a base remote named
`-x;touch${IFS}PWNED;` was printed bare and pasting the line made the file. The `git switch`
hint of `holder_switched` had the same fallback. The property covered what `shell_word`
returns, not what a caller prints when it returns nothing. Attribution is in a comment on #140.

Fixed in bdaaa76: both commands take their argument from `shell_word` and are left out without
one, with the step said in words. Prose keeps its quoting through `prose_word` and
`prose_path`, which no command is built from.

Every caller of `shell_word`, `shell_path` and `command_word` in `src`, and what it prints
with no form:

| Caller | With no form |
|--------|--------------|
| init: `integration_not_merged` message and advice, `holder_switched` advice (fixed) | no `git merge` or `git switch`; "by hand" |
| init: preview `next` (`merge_command`, `apply_command`), the base ref hint, the declare suggestion, the holder inspection | null, or no hint; prose |
| sync: `not_checked_out`, `integration_rewritten`, the two aborted merges | no command line and a null `fix`; prose |
| new, update, land, rm (`worktree/report.rs`) | no command line and a null `fix`; prose |
| doctor and the installer: `git fetch`, `--remove-section` | null `fix`; a step by hand |
| git errors: symbolic ref, blocked record, foreign owner, merge left behind | "by hand", or prose naming the worktree |
| git error for a missing remote object, and the model errors through `command_word` | the fixed placeholder (`<remote>`, `<branch>`, `<ref>`) or "by hand" for a name starting with `-`; never the name |
| cut: the personal-path list | prose only, quoted by `prose_path` |

Guards, each seen failing with its guard taken out: a source test that refuses an `unwrap_or`
after `shell_word` or `shell_path` anywhere in `src`, which also caught the `git switch` hint;
properties over the printed text of init's two refusals, sync's refusals and the model errors,
for arbitrary names, that no command holds the name unless it is single-quoted where needed
and its word does not start with `-`; a harness test that pastes every line `wsx init` prints
for a dash-led and a shell-syntax remote into `sh`.

Not verified for this fix: the reports of new, update, land, rm, doctor and the git errors have
no output-level property of their own; they are covered by the source test and their existing
"no shell word" example tests. A sentence that names a remote or branch through plain display
quoting (`c_quote`), as sync's and the model's prose does, still holds shell syntax unquoted;
only command lines are safe to paste whole. The verifier reproduced a sentence in doctor, and one in init for a
name that needs C-quoting, that runs the name's shell syntax when pasted; that is issue #143. It was so before 7890d96.

At bdaaa76 `scripts/check.sh all` and one run of `AGENTS_LOCAL_HEAVY=1
scripts/check-in-container.sh` each exited 0 with 2092 tests passed and 27 skipped. A first host
run lost its log to a full disk quota on the temporary volume and was repeated.

At 7890d96 `scripts/check.sh all`, `scripts/check.sh deps` and two full runs of
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh` each exited 0, the test runs with 2086 tests
passed and 27 skipped. CI was not run.

## Operator decisions D-37 to D-41

The fourth round, of 2026-12-25: the findings W1 to W5 of the read-only review of the third
round (#141), and issues #142 and #143. They are not in `13-REVIEW.md`, so the counts above do
not include them.

| Item | Decision | Disposition | Source |
|------|----------|-------------|--------|
| W1: in a bare repository doctor said healthy with an event turned off for one command | D-37 | fixed | #141, fix d1c6b45, test 576f85b. A bare repository has no worktree of its own, so every child there lost git's local environment, `GIT_CONFIG_PARAMETERS` and `GIT_CONFIG_COUNT` with it. The event read alone now gets those two back from wsx's own environment; every other read is scrubbed as before. `fix` stays null. The unit helper builds its `Git` as production does |
| W2: a step by hand printed as a `#` line, which interactive zsh runs | D-38 | fixed | #141, fix b31f3dd. Doctor and `wsx install-hooks` print each step by hand as a sentence with the program's prefix, and only commands in the indented block. No line starts with `#`. The JSON never carried the steps |
| W3: the source test missed the fallback shapes in use | D-41 | fixed | #141, fix 6f111c4. `shell_word` and `shell_path` return a `ShellWord`, which no string converts to, so a fallback to another form of the name does not compile; a placeholder has one named constructor. The source test reads every fallback branch for a command around a value |
| W4: the output check let a display-quoted name through | D-41 | fixed | #141, fix 6f111c4 |
| W5: no dash-led-name test for the lifecycle reports and the git errors | D-41 | fixed | #141, test in 6f111c4: a property for each has `/bin/sh` read every printed command back |
| A treeless clone fails with a raw object error | D-39 | fixed | #142, fix 0bc0510. Kind `partial_clone_trees_missing`, exit 6, with the cause and `git ls-tree -r -t <integration ref> >/dev/null`. wsx still fetches nothing |
| Sentences and placeholder commands are not for pasting | D-40 | documented | #143, 84de829: one paragraph in docs/init.md, guard.md, status.md and sync.md. No code change; the placeholder commands are as they were |

Each behavior test failed first for its reason: doctor exited 0 in the bare repository with the
event off, in both environment forms; a `# by hand:` line and a `#` comment were printed; the
output check passed `git merge "zq\"qz"`; check exited 6 with the kind `gix` in the treeless
clone. The floor needed no fix: below git 2.55.0 doctor runs `git --version` and nothing else,
and `an_event_is_called_off_only_from_the_floor` now says so for the event claim.

Mutations of shipped code for W3, each put in and taken out again: a raw fallback after
`.map(..)`, a `map_or_else` default (two sites), a `None` arm and a next-statement fallback each
fail the source test and the property of that report; a string fallback after
`.and_then(shell_word)` does not compile; the display form in place of `shell_word`, and a
display-quoted word in `worktree/report.rs`, pass the source test and fail the property. Using
the prose word in the branch where a shell word exists is seen by neither: there the two forms
are the same text.

What an interactive `zsh -f -i` showed: the old `# by hand` line with `$(touch MARKER)` in the
origin made the file; the blocks doctor and the installer print now did not. In a scratch
treeless clone the printed `git ls-tree` command, pasted, let check, status and doctor read the
repository again, and the harness test repeats that.

Not verified: a Git other than 2.56.1; a treeless clone whose promisor remote is unreachable
when the command is pasted; zsh beyond that one run, which no test repeats. Still a limit: in a
bare repository doctor does not see a hook record (`hook.wsx-pre-*`) given for one command;
D-37 covers the two event keys.

At 576f85b `scripts/check.sh all`, `scripts/check.sh deps` and one run of
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh` each exited 0, the test runs with 2100 tests
passed and 27 skipped. A first run of `all` at 84de829 failed one test, which 576f85b fixes: four
event tests discovered the repository without scrubbing the runner's `GIT_DIR`. CI was not run.

### After the verification of the fourth round

An independent verifier passed the round and found four things, each by running. A and C are
fixed, B is tests only, D is a correction of the records.

| Item | Disposition | Source |
|------|-------------|--------|
| A: doctor indented the lines of the conflicting records as it indents commands, and a record's line holds a raw origin; docs/guard.md said only the indented lines are commands | fixed | #141, fix afd411d. A record's line starts with the program's name, as the installer's already did. The property reads every indented line of the report back through `/bin/sh`, with a record for each hostile section, and the harness test compares every indented line of both printers with the block |
| B: no test failed when init's `next` command or its `--base-ref` hint printed a raw name | tests added | #141, test 75d25f4. Shipped code was right. `no_next_command_holds_an_unsafe_value` and `the_base_ref_hint_holds_no_unsafe_name`, the second over real repositories with a remote of that name. The source test also reads the `else` of an `if let` and finds a word made a string whose fallback is another form of the name |
| C: with the workspace tip's own tree missing, the refusal was `manifest_unreadable` with no command | fixed | #142, fix bfe5314. The same `partial_clone_trees_missing`, with the command for `refs/heads/<workspace branch>`, when the tip is there, its tree is not, the clone is partial and git confirms the tree's id is missing. No new kind and no schema change |
| D: T-13-30 worded inexactly; the residual of T-13-29 not recorded | corrected | 13-SECURITY.md, this commit |

What failed first: the property, on an indented record line, and the harness test with the
indent put back; the workspace-tree test, with the kind `manifest_unreadable`. For B, with the
raw name put in at each site the new test of that site failed (`sh` refused the line or read
other words); with an `if let ... else` fallback and with a `to_string()` fallback written into
`merge_command`, the source test failed. Each mutation was taken out again.

What `sh` and zsh did with `git remote set-head <remote> --auto`, run with git as a function:
with no file named `remote` both stopped with "no such file or directory", git did not run and
nothing was written; with one, `git remote set-head` ran without arguments and its output went
into a new file named `--auto`.

By hand, in a scratch treeless clone made with `clone -n` and in a bare one: check, status and
doctor gave the new refusal for `refs/heads/workspace/dev`.

Limits that remain:

- The source test does not see a command pushed onto a string piece by piece from a name that
  never went through `shell_word`; the output properties of each report are the guard there.
- After the printed command has fetched the workspace tip's trees, a clone that also lacks the
  `.wsx.conf` blob (`clone -n`, bare) fails next with `manifest_unreadable`, which names no
  command. That is the behavior D-09 fixed for a `blob:none` clone and was not changed;
  docs/status.md gives the command.
- In a repository that is not configured, where the workspace branch is inferred, the new
  refusal was not run.
- The whole output pasted into zsh, sentences included, still runs shell syntax from a crafted
  origin, as the verifier saw; D-40 accepts it. This round did not run that again.

At bfe5314 `scripts/check.sh all`, `scripts/check.sh deps` and one run of
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh` each exited 0, the test runs with 2103 tests
passed and 27 skipped. CI was not run.

### After the verification of the follow-up fixes

| Item | Disposition | Source |
|------|-------------|--------|
| `wsx init` and `wsx cut` printed the treeless repair command as `\tgit ls-tree ...`, which a shell runs as `tgit` | fixed | #142, fix 8509d68. New with bfe5314: both escape the controls of a git-layer error's message, the tab with them. A tab that starts a line of such a message now stays; raw git output elsewhere is escaped as before. The harness test of the missing workspace tree runs init, cut, sync, new, update, land, rm and pre-push there and requires the command on a tab-led line, the one it pastes afterwards |
| The property for init's `next` command used one name for the flag values and the path | tests | #141, test c8cedc1. The two are generated apart. With a raw flag value in `next_command` the property fails; before, it did not |
| T-13-30 did not say an existing `--auto` is emptied | corrected | 13-SECURITY.md, this commit. Run in `sh` and zsh: with a file named `remote` there, an existing `--auto` came out empty; with none it was left as it was |

Decided by the operator on 2026-12-27 (D-42, which amends Phase 4's D-16): in a treeless clone with
no `wsx.sourceBranch`, where the tree of the inferred workspace branch is missing, commands keep exit
6 with `partial_clone_trees_missing`, as since bfe5314. The harness test
`a_treeless_clone_that_is_not_configured_is_refused_until_its_trees_are_there` pins it; with that
error read as "not configured" in `RepoModel::require` the test fails. The test of a hook event
turned off also makes a real commit and push with the key given for one command, beside the local
and global cases it already had.

Not covered: `wsx pre-commit` in that harness clone, where HEAD is detached and it reads no
model.

At c8cedc1 `scripts/check.sh all`, `scripts/check.sh deps` and one run of
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh` each exited 0, the test runs with 2103 tests
passed and 27 skipped. CI was not run.

### Relayed text on command lines (#143)

| Item | Disposition | Source |
|------|-------------|--------|
| `safe_message` kept the tab that starts a line also when git, a path or a system error brought it, so init and cut printed that line as a command; the other commands printed the text with no escaping at all | fixed | #143, fix 6a86382. `git::Error`'s `Display` escapes what it relays, with the white space that starts a line, and keeps line breaks; `safe_message` is gone. init's proposal, invalid declarations and commit refusal, the `git said:` blocks, new's fast-forward reason, rm's commit lines and check's staleness reason do it where they print |
| No test failed when a tab in the middle of a line got through | test added | same commit, `a_tab_is_escaped_anywhere_and_line_breaks_stay` and the property `a_relayed_line_is_never_indented` over every git error that relays text |
| No test ran every command against relayed text | test added | same commit, `every_command_indents_only_the_commands_wsx_wrote`, driven by `COMMANDS`: each indented line has to read back through `sh` as the words expected in its case |

What failed first: the harness test on the code of 6ff8276, for all 13 commands with git's error
text and for 12 with a directory's name (install-hooks prints no path there).

JSON: `error.message` keeps the text as it came, as docs/cut.md says. The `git said:` lines in the
`refusal.message` of sync, update and land now have their controls escaped.

Mutations: each escaping taken out alone failed a test. Ten of the places that hand a nested error
on in its raw form (seven in src/sync/mod.rs, one each in src/guard/mod.rs, src/check/mod.rs and
src/status/mod.rs), and the message of new's failed sync, can lose it with no test failing: JSON
would then hold the escaped text, and no printed line changes.

Limit: two spaces are read as a command's indent only in the output of doctor and install-hooks.
Elsewhere they start a list row or a line of a `git said:` block.

At 6a86382's content `scripts/check.sh all` and `scripts/check.sh deps` each exited 0, with 2113
tests passed and 27 skipped. The container gate and CI were not run.

### External review round (#144, #145)

The findings are those of 13-EXTERNAL-REVIEW.md. "Failed before" means the new test, run on the
source of d943f96, failed as said.

| ID | Disposition | Commit | Evidence |
|----|-------------|--------|----------|
| ER-01 | fixed | 307206e | The configured driver ran under `wsx status`. The re-merge now runs in a scratch git dir with a configuration of wsx's own (src/git/remerge.rs); `a_branch_with_a_merge_is_judged_with_nothing_run_and_nothing_written` failed before. The stand-in driver's text could be a resolution's, see RR-01 below |
| ER-02 | fixed | 307206e | With `.git/objects` unwritable, status said landed and rm removed the branch. The re-merge writes only in the scratch dir, an error git prints there is a failure with exit 0 too, and git has to name each commit it answers for; `an_unwritable_object_directory_makes_no_branch_landed` failed before |
| ER-03 | fixed | 21779fc | `0b0` was read as no boolean. git now reads the value, one child per value and a second when it is none; `event_values_are_judged_as_git_judges_them` failed before |
| ER-04 | fixed | ebc0c59, e43a011 | The printed listing has `--full-tree`; the treeless tests paste it from a subdirectory and failed before |
| ER-05 | fixed | ebc0c59 | The refusal names the workspace ref when the integration tip's trees are all there. A tree only the `core.hooksPath` check needs got the raw git error and gets the same refusal now; that test failed before |
| ER-06 | fixed | c24d62f | Doctor with `WSX_SKIP=1` exited 0; it now reports `guard_bypassed` and exits 1. `doctor_reports_a_push_guard_turned_off_by_wsx_skip` failed before |
| ER-07 | fixed | 070c666 | A FIFO as `BISECT_START` blocked the read. Ref files are opened without waiting, judged by the open file and read up to 64 KiB; `a_fifo_in_place_of_a_paused_branch_is_refused_at_once` failed before. The packed-refs check and status's look at a worktree's `.git` had the same open |
| ER-08 | fixed | 38bd668 | Status exited 0 and said the source had moved; it now exits 6 with `git_bad_output`, the ref and the id. The new case of `status_refuses_a_branch_ref_it_cannot_read` failed before |
| ER-09 | fixed | b395782 | Holds: in a bare repository with `GIT_GRAFT_FILE` set, status said grafted beside counts that were not. `a_bare_repository_is_grafted_only_when_its_counts_are` failed before |
| ER-10 | fixed | d2ba8d5 | Holds: the printed `git config --worktree --remove-section` exits 128. `another_worktrees_config_is_not_this_ones` failed before; such a record is now a step in words |
| ER-11 | fixed | 307206e | Whatever a stopped re-merge leaves is in the scratch dir, which wsx removes. No earlier leftover was reproduced |
| ER-12 | fixed | 754a7b4 | The property `no_printed_command_holds_an_unsafe_name` of `wsx worktree` failed before without its exception. `every_command_indents_only_the_commands_wsx_wrote` had none |
| ER-13 | not a defect | none | The callers of the two `warn` functions pass errors of git children, of files and of init's leftover sentence; none holds a command line, and escaping twice changes nothing, which `escaped_text_is_inert_and_stays_as_it_is` now checks |
| ER-14 | fixed | 41a1bfe | U+202E and the like reached the terminal. `format_characters_are_escaped` and the property failed before; JSON keeps the raw text |
| ER-15 | test added | 307206e | The test of ER-01 compares the repository before and after |
| ER-16 | fixed (test) | 1df7a80 | Holds: the property built the suggestion itself. It now calls the function `classify` uses, for both flags, and fails with the raw path there |
| ER-17 | fixed | b395782 | Holds: a commit made before the worktree listing gave two tips. `status_names_one_tip_for_a_branch_that_moves` failed before. Status reads again until the tips agree, at most three times, then exits 6 with `git_bad_output`; two listings alike passed for agreement until RR-06 below |
| ER-18 | fixed | f994ca0 | `a_blob_that_is_not_there_hides_no_stale_declaration` and `lookup_paths_finds_an_entry_whose_blob_is_not_here` failed before. The other callers (cut's shared and record reads, init) misread the same way and are fixed with it: a manifest that is named but not there is refused instead of absent |
| ER-19 | fixed | 1df7a80, 30bc53a | `the_merge_acts_on_the_workspace_branch_wherever_it_is` failed before. `next` is `git -C <worktree> merge ...`, and null, with a sentence, when no worktree that is there holds the branch |

Merge drivers: `git check-attr` gives each path that differs between the parents its `merge`
attribute, from the worktree's attributes and from the merge's tree. A path whose driver is not
git's text or union merge gets a driver in the scratch configuration that always conflicts and
leaves a text of wsx's own. The path counts as changed by the merge when the merge holds another
text. This section first said that it always does; with 307206e it did not, since a resolution could
be that text, "wsx", and the branch was then judged landed (RR-01). Since e92904b the text is the id
of the judged merge, which no file in it can hold. That still left two cases out: a rename on both
sides, whose driver git asks for under the old name, and a submodule left at the first parent's
commit (TR-01, TR-02). Since b1ab6ed the paths both parents changed are counted by a rule of wsx's own
as well (D-48), and the stand-in driver covers a file only one side renamed. Filters do not run, since the scratch configuration defines none.

The other git children of status, doctor and check: `core.fsmonitor` started a program under
`diff-tree` and `check-attr`, and is off for them. The two `diff-tree --stdin` reads skipped a
commit they could not read with exit 0; they now have to name each one. No wrong verdict from that
was reproduced, so those tests guard and did not fail before. An error on stderr with exit 0 counts
as a failure only for the re-merge, since git also reports errors it works around.

Not proven red: the property of ER-03 passed on the old code by chance of its cases; the final form
of the ER-05 test was not run on the old code, its hook check was.

Mutations: 28, each a fix taken out or weakened, in a copy of the tree; each fails a test. One, the
check that the worktree of ER-19 is there, first passed; 30bc53a added its case.

Limits:

- A `.gitattributes` blob missing in a partial clone reads as no driver.
- A driver literally named `set` or `unspecified` is taken for the attribute's state.
- status, and rm for its check, need a writable temporary directory: without one the re-merge is
  an error. A wsx that is itself killed leaves its scratch dir there.
- One FIFO in place of a ref file fails the whole status run with exit 6, not one line of it. gix
  and git's own reads, the message sync reads of a merge and the config file install-hooks
  rewrites are not covered.
- sync and pre-push still refuse on `GIT_GRAFT_FILE` in a bare repository, where git ignores it.
- An absent path costs check and status one more git child per directory level.
- rustix has its `fs` feature on now; no crate was added and Cargo.lock is unchanged.

Gates: the first `scripts/check.sh all`, at 30bc53a, failed one test,
`discovering_suites_are_the_modules_that_rerun_scrubbed`: the new module was not on its list, which
cffa3c2 mends. At cffa3c2 `scripts/check.sh all`, `scripts/check.sh deps` and one run of
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh all` each exited 0, the test runs with 2141 tests
passed and 27 skipped. CI was not run, and nobody else had reviewed these changes then;
the second review is below.

### Second external review round (#144)

The findings are RR-01 to RR-11 of 13-EXTERNAL-REVIEW.md, "Second review". "Failed before" means the
new test, run on the source of ae6ca26, failed as said.

| ID | Disposition | Commit | Evidence |
|----|-------------|--------|----------|
| RR-01 | fixed | e92904b | A resolution that read "wsx" was judged landed by merge, and rm would have removed the branch. The driver now writes the id of the judged merge. `a_resolution_like_the_stand_ins_text_is_not_landed` (status and rm), `a_driver_path_counts_after_a_merge_of_merge_bases` and the property `a_driver_path_counts_whatever_the_merge_holds` failed before. b1ab6ed replaced the property with `a_path_both_parents_changed_counts_whatever_the_merge_holds` (TR-01, TR-08) |
| RR-02 | fixed | 6d2cf2f | rm exited 6 in a `blob:none` clone. Where lazy fetching is on, git first compares each merge base and the second parent with the first parent in the repository, one batch of blobs per comparison (D-46). `rm_in_a_partial_clone_judges_a_merge_whose_blobs_are_not_there` and `a_partial_clone_that_may_fetch_gets_the_blobs_at_once` failed before; the first also holds that status answers `missing_objects` and that rm moves no ref |
| RR-03 | fixed | 34a63b6 | With `wsx.boolean = bad` in a config file every boolean failed. The value is now the default of a key `/dev/null` lacks. `a_boolean_is_read_apart_from_the_users_configuration` failed before |
| RR-04 | fixed | e1ac23c | With a relative `TMPDIR` status exited 6. `a_relative_temporary_directory_changes_no_verdict` failed before; it covers an empty `TMPDIR` too, which now means `/tmp` |
| RR-05 | fixed | e1ac23c | A relative alternate beside a quoted one was not found. New cases of `the_answer_is_the_same_wherever_the_objects_are` failed before; `alternates_are_read_one_by_one` is a table of git's quoting rules |
| RR-06 | fixed | 7fec5ba | Status exited 0 with two tips. `status_takes_no_repeated_listing_for_agreement` failed before; it also holds that a local integration ref with an annotated tag is still reported |
| RR-07 | fixed | e8d5b56 | The suggestion named `origin/develop`; it names `refs/remotes/origin/develop`, or `refs/heads/<branch>` without a remote. `the_merge_acts_on_the_workspace_branch_wherever_it_is` pastes it beside a branch and a tag named `origin/develop`, and failed before |
| RR-08 | fixed | e8d5b56 | The command is given only when git, asked at the path, answers with a git dir of this repository and the workspace branch. The same test covers another clone there and a `.git` that leads nowhere. Its run on the old code stopped earlier, so the mutation that takes the check out is the evidence |
| RR-09 | documented | 554d20b | docs/worktree.md states the limit (D-47); `a_submodule_both_parents_moved_counts` pins it. The behaviour is unchanged, so the test passed before. It did not hold for a merge that kept the first parent's commit until b1ab6ed (TR-02) |
| RR-10 | fixed, tests added | df0166a, 554d20b | `is_format` left out U+0600 to U+0605 and other Cf characters; `format_characters_are_escaped` and the property failed before. The property now looks for each hidden character it put in, by the regex engine's own table. Tests for `merge=binary`, `-merge`, an object directory with a colon and a quote in its name, and the rename settings; the behaviour held, so those passed before |
| RR-11 | fixed | e8d5b56 | Holds: `git switch` and `git worktree add` exit 128 while the entry of the missing worktree is there. The text says to run `git worktree prune` first, and to unlock a locked one before; failed before |

Mutations: 23, each a fix taken out or weakened, in a copy of the tree. 22 failed a test at once. The
one that read a comment in the list of alternates as a path passed; `alternates_are_read_one_by_one`
was added for it and fails with it.

What a user can notice: init's `next` and refusal name the full ref; a base remote whose name starts
with `-` gets a quoted command now, since a full ref is never read as an option; `next` is null
where the worktree's path holds something else.

Limits:

- The check that the worktree is there compares its git dir and its branch. No test covers a
  worktree of this repository at the path that is on another branch, since git's own list would
  have to change between two reads.
- rm in a partial clone asks the remote for blobs of every file that differs between the parents, also
  ones the re-merge would not read. When the remote cannot be reached the re-merge fails and rm exits
  with a git error; until da8ff5f that error did not name the fetch, whose limit was 10 s (TR-04).
- The unassigned code points in U+2060 to U+206F and U+E0000 to U+E007F are escaped too. The list is
  that of Unicode 17 and does not follow a later version by itself.

Gates, at 554d20b: `scripts/check.sh all`, `scripts/check.sh deps` and
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh all` each exited 0, the test runs with 2152 tests
passed and 27 skipped. CI was not run, and nobody else had reviewed these changes then; the third
review is below.

### Third external review round (#144)

The findings are TR-01 to TR-08 of 13-EXTERNAL-REVIEW.md, "Third review". "Failed before" means the
new test, run on the source of c328e35, failed as said.

| ID | Disposition | Commit | Evidence |
|----|-------------|--------|----------|
| TR-01 | fixed | b1ab6ed | A resolution equal to git's text merge of a file both sides renamed was judged landed by merge. `both_changed` in src/git/remerge.rs reads the paths from the trees (D-48). `a_merge_result_git_does_not_show_is_not_landed` (status and rm), `a_path_both_parents_removed_counts_beside_added_ones` and the property `a_path_both_parents_changed_counts_whatever_the_merge_holds` failed before |
| TR-02 | fixed | b1ab6ed | A merge that kept the first parent's submodule commit had no path of its own. `a_submodule_counts_against_any_of_several_merge_bases` failed before; the submodule case of the status and rm test was not reached on the old code, and fails when the rule is taken out |
| TR-03 | left open | none | Issue #146, waits for the operator |
| TR-04 | fixed, one part not done | da8ff5f | The fetch has `FETCH_DEADLINE`, 120 s, and no terminal prompt, as sync's fetch, and its error is returned when the re-merge fails. `a_slow_or_failing_fetch_of_the_blobs_is_told` failed before on the error; the limit is covered by a mutation. The process group is not stopped: sync's fetch does not do that either, since a child in a group of its own could not ask on the ssh terminal (D-19, at `FETCH_DEADLINE`) |
| TR-05 | fixed | e4f2ff2 | The worktree's tip was the tag's id. `status_takes_no_repeated_listing_for_agreement` failed before |
| TR-06 | fixed | da8ff5f | Each pair of bases is walked once. `every_pair_of_merge_bases_is_walked` failed before |
| TR-07 | fixed | cad9519 | A missing directory is called missing, with `git worktree repair` for a moved one and `git worktree prune` for a deleted one; a rebase or bisect that holds the branch is named; a worktree of this repository that left the branch is no longer called another one. `the_merge_acts_on_the_workspace_branch_wherever_it_is` failed before, at the first of these; the repair is run in it |
| TR-08 | fixed (tests) | b1ab6ed, e4f2ff2, 4388547 | The text cases hold a parent's id, and one shape, a file only one side renamed, rests on the stand-in driver alone: the property fails when the driver writes a parent's id. The agreement test moves a local integration branch too and fails without that condition |

The directory-rename form of TR-01 (one side renames the directory, the other the file in it): the old
name is gone on both sides and counts when the driver is on it. For a driver on the new name alone, a
path the merge holds that neither parent has counts too. If the merge does not hold it, the re-merge
shows the difference.

A path both sides removed counts only when each side also added a file, since git can take it for
renamed on both sides only then. `a_lock_file_resolved_in_an_update_merge_is_landed_with_the_branch`
has a `-merge` lock file changed on both sides, and one removed on both, and stays landed after a merge,
a squash and a rebase; it passed before too.

The submodule run of the third review still reads "landed (squash)", which is right: the branch's
whole change is one the integration branch took and then replaced. The new test adds a file, so that
only the merge rule is left to answer.

Mutations: 17, in a copy of the tree. 16 failed a test at once. The one that names a rebase or bisect
of any branch passed; a bisect of another branch was added to the init test, which fails with it.

What a user can notice: rm refuses, and status says `not_landed` for, a branch as in TR-01 and TR-02;
init's texts; the error of a failed fetch in rm.

Limits:

- After a rebase of such a branch has landed and the integration branch has edited any of the branch's
  own paths again, that one or another, the branch reads as not landed, as for every merge with a change
  of its own.
- A file both sides removed counts beside any added files, related or not.
- At the limit only the git child is stopped, so the fetch it started can go on, as with sync's.
- The other reads of the landed check that may fetch in a partial clone keep the 10 s limit.
- That a worktree left the branch between git's list and wsx's look is not tested.

Gates, at 4388547: `scripts/check.sh all`, `scripts/check.sh deps` and
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh all` each exited 0, the test runs with 2158 tests
passed and 27 skipped. CI was not run, and nobody else has reviewed these changes.

### Fourth external review round (#144, #146, #147)

"Failed before" as above, on the source of 3d6feab.

| ID | Disposition | Commit | Evidence |
|----|-------------|--------|----------|
| TR-03, #146 | fixed (D-49) | 9ce63e6 | `a_landed_commit_vouches_for_one_alike_commit` and `a_commit_of_the_branch_itself_vouches_for_no_other` failed before. Property: `each_commit_needs_an_integration_commit_of_its_own` |
| FR-01, #147 | fixed (D-50) | 9ce63e6 | `an_ignored_submodule_change_is_not_landed` failed before; `a_submodule_both_parents_moved_counts` covers the merge reads |
| FR-02 | fixed | deb6b5d | `the_advice_for_a_deleted_worktree_keeps_a_moved_one` follows the advice and finds the moved worktree's staged file. The same advice in other commands is #149 |
| FR-03 | no change | none | did not hold up |
| FR-04 | documented | 9ce63e6 | docs/worktree.md, D-51 |
| FR-05 | documented | deb6b5d | docs/init.md, D-51 |
| FR-06 | fixed | 9ce63e6, deb6b5d | `a_failed_fetch_hides_no_other_failure`; a worktree without `.git` has a text of its own |
| FR-07 | one part tested | 9ce63e6 | `the_fetch_of_the_blobs_never_prompts`. The value of 120 s stays unpinned: a test would have to wait that long, and one with a shorter local limit already fails when the fetch gets that one |
| FR-08 | fixed | 2b5e9f1 | the limit above is reworded |

Where in its file a change was made is not compared; that limit is #148, pinned by
`the_same_edit_in_an_alike_place_reads_as_landed`.

### Fifth external review round (#144, #146)

"Failed before" as above, on the source of 2b5e9f1.

| ID | Disposition | Commit | Evidence |
|----|-------------|--------|----------|
| VR-01 | fixed | 315af8c | `a_change_made_again_after_a_merge_is_not_landed_by_the_first` failed before |
| VR-02 | fixed | 315af8c | `commits_without_a_patch_are_judged` failed before |
| VR-03 | fixed | 315af8c | `the_copy_of_a_merged_commit_vouches_for_no_other` failed before; the property has landed commits too |
| VR-04 | fixed | 315af8c | `a_patch_without_an_id_is_a_failure` failed before |
| VR-05 | text and docs | 574fa44 | The texts say that what was staged there goes with it; docs/init.md has the command that lists it |
| VR-06 | fixed | 574fa44 | Only a path with nothing there is called missing, and anything without `.git` is to be moved away unless it is the worktree. The init test has a file and a directory at the path |
| VR-07 | documented | 574fa44 | docs/init.md; git has no repair for one worktree alone |
| VR-08 | documented | 315af8c | docs/worktree.md; it only refuses more, and the copies cannot be told apart |
| VR-09 | fixed | 315af8c | `a_failed_fetch_hides_no_other_failure` has a failing look now |
| VR-10 | left open | none | Issue #150 |
| VR-11 | fixed, one part not done | 315af8c | Both controls added. The flag changes nothing in the scratch repository, which has no `.gitmodules`, and in the reads that only fetch; it is there so that every read has it |
| VR-12 | accepted | none | git's own repair does nothing there; the text changes no state |

Mutations of both rounds: 14, in a copy of the tree. Each fails a test. The one for the flag in `raw_changes`
passed at first; the case of a merge that keeps the first parent's submodule was added.

Not tested: a worktree directory that may not be read, which is now left to git's answer.

Gates, at 574fa44: `scripts/check.sh all`, `scripts/check.sh deps` and
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh all` each exited 0, the test runs with 2170 tests
passed and 27 skipped.

### Sixth external review round (#144, #146)

"Failed before" as above, on the source of f8dc1aa.

| ID | Disposition | Commit | Evidence |
|----|-------------|--------|----------|
| WR-01 | fixed | 7466ac3 | `a_change_made_again_after_its_copy_was_reverted_is_not_landed` failed before. Both steps use one rule, `vouched`, which the property tests |
| WR-02 | accepted by the operator (2026-12-28) | none | Documented in `docs/worktree.md`. It needs a squash of some of the branch's commits, its revert on both sides, and a later commit with exactly that sum. The commits stay on the workspace branch |
| WR-03 | fixed | 9985739 | The init test has a locked one, and failed before |
| WR-04 | fixed | 9985739 | The init test has a link to itself. A directory without permission takes the same way and is not tested, since the container runs as root |
| WR-05 | fixed | 7466ac3 | Copies are a set of commits |
| WR-06 | reworded | 7466ac3 | The comment says what is checked. The user sees one of two true errors |
| WR-07 | documented | 7466ac3 | docs/worktree.md; the verdict is right, and it was the answer before 307206e |
| WR-08 | fixed | 7466ac3 | `a_batch_without_a_patch_asks_for_no_id`; docs/worktree.md reworded |

After this, the squash of a change the branch made, took back and made again reads as not landed once
the integration branch has gone on (docs/worktree.md).

Gates, at 9985739: `scripts/check.sh all`, `scripts/check.sh deps` and
`AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh all` each exited 0, the test runs with 2172 tests
passed and 27 skipped. A first run of `check.sh all` on the same tree ended with exit 110 after all
tests had passed, with its log cut off in the closing summary; the cause was not found.
