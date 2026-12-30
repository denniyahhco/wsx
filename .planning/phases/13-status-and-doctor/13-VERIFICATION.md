---
phase: 13-status-and-doctor
verified: 2026-12-30T03:33:21Z
verified_head: a7cee517a839df02f9a71d92d16c837bf6dc7a8a
status: passed
score: 90/90 must-haves verified
covered_files:
  - .planning/phases/04-repo-model/04-CONTEXT.md
  - .planning/phases/13-status-and-doctor/13-01-PLAN.md
  - .planning/phases/13-status-and-doctor/13-01-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-02-PLAN.md
  - .planning/phases/13-status-and-doctor/13-02-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-03-PLAN.md
  - .planning/phases/13-status-and-doctor/13-03-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-04-PLAN.md
  - .planning/phases/13-status-and-doctor/13-04-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-05-PLAN.md
  - .planning/phases/13-status-and-doctor/13-05-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-06-PLAN.md
  - .planning/phases/13-status-and-doctor/13-06-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-07-PLAN.md
  - .planning/phases/13-status-and-doctor/13-07-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-08-PLAN.md
  - .planning/phases/13-status-and-doctor/13-08-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-09-PLAN.md
  - .planning/phases/13-status-and-doctor/13-09-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-10-PLAN.md
  - .planning/phases/13-status-and-doctor/13-10-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-11-PLAN.md
  - .planning/phases/13-status-and-doctor/13-11-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-12-PLAN.md
  - .planning/phases/13-status-and-doctor/13-12-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-13-PLAN.md
  - .planning/phases/13-status-and-doctor/13-13-SUMMARY.md
  - .planning/phases/13-status-and-doctor/13-CONTEXT.md
  - .planning/phases/13-status-and-doctor/13-EXTERNAL-REVIEW.md
  - .planning/phases/13-status-and-doctor/13-REVIEW-DISPOSITION.md
  - .planning/phases/13-status-and-doctor/13-REVIEW.md
  - .planning/phases/13-status-and-doctor/13-SECURITY.md
  - .planning/phases/13-status-and-doctor/13-VALIDATION.md
  - Cargo.lock
  - Cargo.toml
  - README.md
  - docs/cut.md
  - docs/exit-codes.md
  - docs/guard.md
  - docs/init.md
  - docs/json/README.md
  - docs/json/doctor.v1.schema.json
  - docs/json/status.v1.schema.json
  - docs/status.md
  - docs/sync.md
  - docs/worktree.md
  - rust-toolchain.toml
  - scripts/check.sh
  - src/check/mod.rs
  - src/check/report.rs
  - src/check/staleness.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/record.rs
  - src/cut/report.rs
  - src/doctor/mod.rs
  - src/doctor/report.rs
  - src/exit.rs
  - src/git/config.rs
  - src/git/files.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/objects.rs
  - src/git/patches.rs
  - src/git/quote.rs
  - src/git/range.rs
  - src/git/reads.rs
  - src/git/refs.rs
  - src/git/remerge.rs
  - src/git/repo.rs
  - src/git/spawn.rs
  - src/git/testing.rs
  - src/git/trees.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/guard/pre_commit.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/report.rs
  - src/main.rs
  - src/model/mod.rs
  - src/status/mod.rs
  - src/status/report.rs
  - src/sync/mod.rs
  - src/sync/report.rs
  - src/worktree/landed.rs
  - src/worktree/mod.rs
  - src/worktree/new.rs
  - src/worktree/report.rs
  - src/worktree/rm.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/doctor.rs
  - tests/harness/hooks.rs
  - tests/harness/if02_runtime.rs
  - tests/harness/init.rs
  - tests/harness/install_hooks.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/status.rs
covered_digest: "v5:sha256:1b2661556d4a25ad227b3ae33bc0c1416f2d48d8760f3186a45e949fc00f5186"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 89/90
  gaps_closed:
    - "D-49 (#146): a previous integration copy no longer vouches for a separate arrival at the same combined change in the verified histories."
  gaps_remaining: []
  regressions: []
operator_confirmed:
  - "The check of doctor with a real Git older than 2.55 (operator, 2026-12-25)"
  - "The verdicts on the 16 prohibitions (operator, 2026-12-25)"
  - "01.4: exit 6 with partial_clone_trees_missing stays, pre-push stays at exit 0 (operator, 2026-12-27, D-42)"
  - "The second step of a clone -n or bare treeless clone is left to issue #142, and a run against Git 2.55.0 moves to Phase 14 (operator, 2026-12-27)"
  - "The D-49 follow-up requires distinct integration copies for distinct arrivals, accepts documented WR-02, and reopens the check in Phase 13 for demonstrated work loss or an ordinary-workflow false landed verdict (operator, 2026-12-28)."
decision_coverage:
  honored: null
  total: null
  not_honored: []
  warning: "The decision coverage query could not parse the D-49 follow-up bullet. The decision was checked against implementation and tests."
advisory:
  - finding: "Pasting the whole output of doctor or install-hooks into an interactive zsh still runs shell syntax in a hostile origin, from the by-hand sentence and the record lines"
    category: security
    reason: "Accepted by D-40 (issue #143): sentences are not for pasting. The indented lines alone are safe"
    evidence_status: "reproduced by the verifier with zsh 5.9.2 at 427c448, not repeated at c861d12"
  - finding: "In a treeless clone -n that is not configured, the missing .wsx.conf blob gives exit 3, not_configured, and init then fails with manifest_unreadable. docs/status.md and 13-SECURITY.md say the error is manifest_unreadable, which holds only in a configured clone"
    category: other
    reason: "The behaviour is left to issue #142 by the operator. The wording is not, and it is unchanged at c861d12"
    evidence_status: "reproduced by the verifier at 427c448; at c861d12 only the text was read"
  - finding: "wsx init in a treeless clone that lacks the integration trees fails with exit 6, kind gix, and no command"
    category: other
    reason: "D-39 names check, status and doctor only. The refusal those three give would resolve it"
    evidence_status: "reproduced by the verifier at c861d12"
  - finding: "The source test of D-41 does not see a command pushed onto a string in pieces from a name that never went through shell_word"
    category: other
    reason: "Its comment and 13-REVIEW-DISPOSITION.md say so. No such shape is known in src"
    evidence_status: "stated by the author; the shape was tried by mutation at 21ff06d"
  - finding: "13-SECURITY.md is behind on the landed check: T-13-32 still calls TR-03 (issue #146) open, and no row covers unlanded work read as landed by patch-id"
    category: security
    reason: "#146 is fixed in 9ce63e6 for the commits step. A row for the patch-id cause, with this report's gap and #148 in it, resolves it"
    evidence_status: "read in 13-SECURITY.md at c861d12"
  - finding: "When another repository or a link to itself is at the path of a deleted worktree, init names git worktree repair for a moved one only, not git worktree remove, nor unlock for a locked one"
    category: other
    reason: "The sentence is true but stops short; docs/init.md has the steps, and they work. It is an odd state"
    evidence_status: "reproduced by the verifier at c861d12"
  - finding: "wsx land refuses a branch the workspace branch already contains with not_from_workspace once the integration branch has merged it, where docs/worktree.md says up_to_date"
    category: other
    reason: "Not part of this phase: land was not changed. It wants an issue of its own"
    evidence_status: "reproduced by the verifier at c861d12"
---

# Phase 13: Status and doctor Verification Report

**Phase Goal:** A person or an orchestrator can see a repo's whole wsx state and its repo-level problems without parsing prose
**Verified:** 2026-12-30T03:33:21Z at `a7cee517a839df02f9a71d92d16c837bf6dc7a8a`
**Status:** passed
**Re-verification:** Yes, after the sole gap at `c861d12` (89/90).

The three roadmap criteria and both requirements, STAT-01 and STAT-02, are verified. The D-49 gap is closed in the reported histories, and the #154 hook diagnosis follows the installed Git in the exercised configurations. No human verification remains for Phase 13.

Earlier reports recorded `human_needed` (71/71) at `da20ac0`, `gaps_found` (74/75) at `c8a1478` for D-36, `passed` (75/75) at `582aa54`, `passed` (80/80) at `21ff06d`, `human_needed` (79/80) at `de0dfa3` for 01.4, `passed` (81/81) at `427c448` and `gaps_found` (89/90) at `c861d12`. In the retained evidence, “observed again” refers to `7890d96` and plain “observed” to the first verification at `81e6e90`.

## Goal Achievement

### Current re-verification at `a7cee517`

The source comparison from `c861d12` covers `src/worktree/landed.rs`, `docs/worktree.md`, `src/git/config.rs` and `src/git/remerge.rs`. The status and doctor entry points, schemas and command-contract tests retain their previous wiring. Both recorded full gates ran against the source now at `a7cee517`, and a clean diff against HEAD for the implementation and tests confirms what was inspected.

**D-49 (#146).** Status calls `landed::check_sharing` and removal calls `landed::check`, which delegates to the same implementation. The squash check counts the union of matching individual commits and separate arrivals at the combined patch, using the eligible workspace base for each historical commit. Arrivals that carry a matching parent reuse its count. Only distinct matching integration commits outside the branch can satisfy the count. The old three-commit failure and the safe no-repeat control are covered by the named test `a_state_reached_again_is_not_landed_by_its_first_copy`, with and without a workspace update. The distinct-count property independently consumes eligible integration commits one at a time.

The verifier reran the six disposable CLI histories in `wsx-phase13-repro.9ye1UpVS/reproduce.py` with Git 2.98.0. The nearby and far context cases, absorbed sibling and clean update all gave `not_landed`; unforced removal exited 1 and preserved the worktree. The temporary edit and revert case also refused after its squash had landed and the integration branch had moved on. Removing only the temporary edit and revert gave `squash`, exit 0 and successful removal. The two reviewed implementations before the historical-base fix had shown false landed verdicts for a separate arrival and for an ordinary shared-path update, as recorded in the external review.

**#154.** Doctor reads the real config records in precedence order. Explicit booleans retain the previous parsing path. For a relevant valueless record the installed Git lists an inert hook in a private scratch repository at most once per report. The probe uses a clean Git environment and the caller's Git search path. A recognized missing-value result keeps the preceding deciding record and its provenance. The controlled success means the implicit value is true. An unexpected Git failure is returned as an error. The scratch directory uses the same creation and cleanup as the landed re-merge.

| Disposable CLI control with Git 2.98.0 | Git hook list | Doctor | Repository and scratch |
|---|---|---|---|
| Explicit `enabled = false` | Exit 0, event disabled | Exit 1 with `hook_event_disabled` | Snapshot equal with `config.lock` held, scratch empty afterward |
| Add only a valueless `enabled` afterward | Exit 0, event enabled | Exit 1 for existing diagnostics, no `hook_event_disabled` | Same |
| Also add one unrelated malformed hook command before the event | Exit 128 | Exit 1 for existing diagnostics, no `hook_event_disabled` | Same |

The previous host gate recorded the failing control in `an_event_is_off_as_git_resolves_it` (Git returned 0 where the old test expected 128). The revised named test passed here. The recorded Git 2.56.1 CLI control uses the same malformed-command fixture and gives doctor exit 1 with the earlier explicit disable retained. Git 2.98.0 permits the valueless event in the isolated probe. The amended test covers both the presence and absence of a real hook and adds an unrelated malformed record after checking the normal case.

| Gate evidence read during re-verification | Result |
|---|---|
| `scripts/check.sh all` with pinned Cargo, host run `a4e0f83b-14f3-4496-8caa-9adfa0e041d1` | Exit 0, 2,176 passed, 27 skipped |
| `AGENTS_LOCAL_HEAVY=1 scripts/check-in-container.sh all` under the pinned CI image | Exit 0, 2,176 passed, 27 skipped |
| `cargo machete` and offline `cargo deny --locked check` with a scratch copy of the existing advisory cache | Both exit 0. Deny reports the existing duplicate `hashbrown` warning |

Both full logs under `wsx-154-isolated-gates.qURsLMcS` end in `check.sh: all OK`. Each includes the behavioral and JSON contract tests for both commands. Earlier incomplete or failed gates remain historical. The two-file diff of the #154 commit generated the approved digest `bcc98e3c905fc2286173466f1e2fdf0f20f9369285bb616f543237695b3bd665`. The external review record attributes the completed final #154 and historical-base D-49 reviews to Claude Fable 5.2 and Gemini 4 Neon via Agy.

The operator accepted WR-02 as a documented individual-commit limit. Issue #153 tracks the reproduced conservative refusal with the temporary edit and revert, #151 tracks the deliberate ours-strategy history, and #148 tracks matching an edit in an alike location. The Git 2.55.0 matrix remains a Phase 14 check. The doctor capability probe requires writable `TMPDIR` when reached and recognizes the tested Git output forms. The new probe leaves the input repository and normal scratch directory unchanged in the exercised cases. A `TMPDIR` pointing inside the input repository has the same temporary-file caveat already documented for status. Custom Git launchers and Git versions beyond the exercised cases remain outside this evidence.

### Historical evidence at `c861d12` for `427c448..c861d12`

Read: the code of `src/worktree/landed.rs`, `src/git/patches.rs` and `src/git/remerge.rs`, the diffs of doctor and status, and the changed parts of the documents. Of the other source files most of the diff was read, not all of it, and of the tests only a few; those were judged by running them. Everything below was run with the binary built from `c861d12` in a scratch copy, Git 2.56.1, a git configuration of its own and scratch repositories. The controls are binaries of `f8dc1aa` (before the two commits no external lane has read) and `427c448`.

**The gap, D-49.** The branch changes two lines, then takes one of them back. The integration branch gets both commits by a rebase. The branch then changes that line again:

| Branch | Integration branch | `status` | `wsx rm` |
|---|---|---|---|
| c0: lines 2 and 7. c1: line 2 back. c2: line 2 again | copies of c0 and c1, line 2 is `a2` | `landed (squash)` | exit 0, branch removed without `--force` |
| Control: the same without c2 | the same | `landed (content)` | exit 0 |
| Control: c2 writes another value | the same | `not landed` | exit 1, `not_landed` |
| Control: c0 changes line 2 only, so c2 has the patch of c0 | the same | `not landed`; at `f8dc1aa` and `427c448` `landed (squash)` | exit 1; there exit 0 |

c2 is on no integration commit. The combined change of the branch equals the patch of c0, one commit of the branch has that patch, and one copy of it is there, so `vouched` says yes. The last control shows that 7466ac3 closes the case where the later commit has the very same patch, which is WR-01, and only that one. The same wrong answer came from five more histories, each at all three binaries:

- a branch of two commits, squashed and reverted upstream, reverted on the branch with `git revert`, and brought back with `git revert` of the reverts;
- the same, made again by hand in two commits, and in one;
- one commit with both changes, copied and reverted upstream, taken back on the branch and made again in two commits;
- a change copied and reverted upstream, taken back on the branch, and made again inside an update merge.

As a unit test on the suite's own fixture, in the scratch copy, the first history fails with `("squash", [])` for `("not_landed", ["a.txt"])`, after its control passes.

How much it matters: rm refuses a branch the workspace branch does not contain, so the commits stay there; what is lost is the warning that they have not landed. When the revert comes to the branch through `wsx sync` and `wsx update`, the answer is right, and so it is when the second attempt changes anything else. It is a gap and not an advisory because WR-01, the same history with one commit, was a blocker and was fixed, because a branch of several commits is the usual one, and because no document says it.

13-REVIEW-DISPOSITION.md accepts WR-02, "a squash of some of the branch's commits, its revert on both sides, and a later commit with exactly that sum". That is the commits step; the verifier reproduced it, with a control. The first history above needs no squash and no revert by anyone but the branch. The acceptance is not recorded as the operator's, and docs/worktree.md states neither.

**What a search found.** 300 random histories of one file (commits, partial picks and squashes, upstream reverts, updates, merges), checked with `git blame` for a line of the branch whose commit was never delivered: 27 read as `squash`, and the oracle flagged four of them. Two are the case above. In the third every change had been copied twice, so the count was met. In the fourth the integration branch still held the value when it was made again and only changed it later, so its answer can be defended. No wrong answer came from `content`, `merge` or `commits`. Alike places in one file were left out, since #148 covers them.

| Subject | Result | What the verifier saw at `c861d12` |
|---|---|---|
| Ordinary landings | Hold | 150 random branches landed whole by squash, rebase or merge, half after an update merge, then up to three later upstream edits: all read as landed. By hand also: a branch that mixed personal paths in, two merge rounds, a personal commit after a merge, a binary file |
| 7466ac3, the count | Holds for alike commits | `a_change_made_again_after_its_copy_was_reverted_is_not_landed` fails with the count taken out. The documented refusal is there: a change made, taken back and made again, squashed, then edited upstream, is `not landed`; before the edit it is `content` |
| 9985739, init | Holds | See the next table. With `unlock` taken out of the text, `the_advice_for_a_deleted_worktree_keeps_a_moved_one` fails. At `f8dc1aa` the text has no `unlock`, and a link to itself and an unreadable directory give exit 6 |
| Other ways to a wrong "landed" | None found | Not landed, as they should be: another binary file, `-diff` attribute, whitespace, mode only, mode with an edit of which only the edit landed, link target, one of two commits, an edit made in a merge, an octopus merge, a file both sides renamed with a driver on the old name (TR-01), a submodule with `ignore = all` (`content` at `427c448`), and changes made again after a merge, a copy with a merge, and a synced revert |
| #148, the documented limit | As stated | One edit in an alike place reads as `squash` |
| Status and doctor are read-only (D-44) | Holds | 13 programs configured: merge driver, clean and smudge filter, external diff, textconv, file system monitor, pager, editor, ssh, credential helper, gpg. Both commands, with and without `--json`, in the main and the linked worktree, on a branch with a resolved merge: none ran, no file, mode or time changed, nothing left in `TMPDIR`. Control: plain git ran the driver, the filter and the monitor, and wrote |
| An object directory that cannot be written (ER-02) | Holds | `not landed` |
| D-43, `WSX_SKIP` | Holds | `1`: one `guard_bypassed`, exit 1, and `wsx pre-push` lets a personal path through. `0`, empty, `true`, `01`, `1 ` and `2`: healthy, and pre-push refuses. Also reported below the Git floor, where only `git --version` ran |
| ER-03, booleans | Holds | 27 values of `hook.pre-push.enabled`, `0b0`, `0B0`, `0k`, `+0`, `0o0`, `0 ` and a look-alike among them: doctor agrees with `git hook list` on each. A last value that is no boolean leaves the one before it in force |
| ER-04, ER-07, ER-18 | Hold | The printed `git ls-tree --full-tree` repairs a treeless clone from a subdirectory. A FIFO as `BISECT_START` does not stop status, 0.1 s. A bare `blob:none` clone reports `stale_only` as the full one does |
| D-46 | Holds | `wsx rm` in a `blob:none` clone, on a branch with an update merge, removes the landed branch |

**Init's advice, followed as written.** The workspace branch is held by another worktree, and a second worktree was moved with a file staged in it. In every row the integration branch ended merged and the moved worktree kept its staged file.

| What is at the holder's path | Text | Steps |
|---|---|---|
| The worktree | One command | Pasted from `/`, it merges into the workspace branch |
| Nothing: deleted, and deleted while locked | `remove`; with `unlock` first when locked | Work; without `unlock` git refuses |
| Nothing: moved | `repair` with the new path | Works, and init then prints the command for the new path |
| The worktree without `.git` | `repair` | Works |
| A file or a directory, locked or not | Move it away; then `repair`, or `remove`, with `unlock` when locked | Work, for a moved worktree too |
| Another repository, or a link to itself, locked or not | "git does not find it"; names `repair` for a moved one | True but short for a deleted one, advisory 6; the steps of docs/init.md work |
| The worktree, unreadable | "git does not find it" | Exit 1 with the text; the merge works once it can be read |

**Two slips of this run**, both corrected. A first round of mutations stopped when the scratch disk quota was full, and its exits were link errors; it was thrown away and run again. The mutation of init's text was first run against a test that does not have the case, and passed.

**The issues.** #144 to #147 are still open on GitHub though their fixes are in; #148, #149 and #150 are open and are not fixed here, as the records say.

### After the operator's decision, `5b4b620..427c448`

As seen at `427c448`. Where a later commit changed something, the section above replaces it.

**The decision.** The question was whether a treeless clone that is not configured, with the tree of its inferred workspace branch missing, exits 6 or 3. The operator chose exit 6 on 2026-12-27. It is recorded as D-42 in 13-CONTEXT.md and as an amendment of D-16 in 04-CONTEXT.md. The verifier has it from those records and from the session that started this run, and checked only that the code agrees with it.

| Subject | Result | What the verifier saw at `427c448` |
|---|---|---|
| D-42, the refusal | Holds | `git clone -n --filter=tree:0`, a local `workspace/dev`, no `wsx.*` keys: check, status, doctor, sync, new, rm, init, cut, update and land each exit 6 with `partial_clone_trees_missing` and leave the object files unchanged. The same three reads in a bare clone with remote refs. `wsx pre-push` exits 0, with a ref to push and with none |
| D-42, the command | Holds | `git ls-tree -r -t refs/heads/workspace/dev >/dev/null` exits 0 and fetches the trees |
| D-42, what follows, only the tree missing (a fetch moved the branch) | Holds | With a manifest the inferred model is used: check and status exit 0. Without one: exit 3, `not_configured` |
| D-42, what follows, after `clone -n` | Holds, wording incomplete | Without a manifest: exit 3. With one, its blob is missing too, and the result is also exit 3, `not_configured`, "Run wsx init"; init then exits 6, `manifest_unreadable`. The documented `git cat-file -p` line brings the blob, the next refusal names the integration trees, and after that command check exits 0. The operator left this second step to #142. See advisory 2 |
| `RepoModel::require` and its comment | Agree | The comment says the error passes through, and it does |
| Init and cut print the command (8509d68) | Holds | The line starts with a real tab; pasted with its tab into sh, bash and `zsh -f` it exits 0 and fetches the trees. Control: the line of `5b4b620` ends in `tgit: command not found`. A branch name with `;`, `$(...)` and a quote is single-quoted, and pasting made no file |
| `safe_message` on hostile text | Holds as asked | ESC, CR, BEL and U+009B are escaped, and so is each tab that does not start a line, the second of two leading tabs included. Seen with a stand-in git and with a directory name; a property over random control characters passed in a scratch clone. A tab that starts a line of such text now stays, advisory 4 |
| The property over init's `next` command (c8cedc1) | Holds | With the raw flag value put into `next_command`, and with the display-quoted value as fallback, `no_next_command_holds_an_unsafe_value` fails. The property of `5b4b620` passes with the second mutation |
| The test of D-42 (ca2f81a) | Holds | With `PartialCloneTreesMissing` mapped to `NotConfigured` in `require`, `a_treeless_clone_that_is_not_configured_is_refused_until_its_trees_are_there` fails with exit 3 for check. The older treeless test passes with that mutation, so the new one is needed |
| `doctor_reports_a_hook_event_git_turned_off` | Holds | It commits and pushes with the event off locally, globally and for one command, and compares which hooks ran. The verifier did the same by hand: in all six cases only the other hook ran, the commit and push went through, and doctor reported the event with the right scope |

**Mutations of this run**, in a clone in the scratch directory; the controls passed. Beside those above: init and cut escaping the leading tab again fails `a_treeless_clone_without_the_workspace_tree_is_refused_the_same_way`. `safe_message` returning its text unchanged fails `cut_repair_escapes_control_characters_in_generic_git_diagnostics`. In that run of the whole suite three more tests failed because the scratch disk quota ran out; the two harness tests among them passed alone with the same mutation, and the third is a gate-script control that builds the crate. `safe_message` keeping every tab passed that test and the 87 and 159 tests that match `cut::` and `init`, advisory 5.

### The follow-up fixes, `140ecf2..de0dfa3`

As seen at `de0dfa3`. Where a later commit changed something, the section above replaces it.

| Subject | Result | What the verifier saw at `de0dfa3` |
|---|---|---|
| Indented lines are commands (afd411d) | Holds | Doctor and `wsx install-hooks` with one and with three conflicting records, the origin holding `$(touch PWNED)`, backquotes and `;touch P4`, as a relative include, an absolute one and a global one, and with a backslash, a newline, a non-ASCII letter and a leading dash in the name. Every indented line was a command: `git config --file '<path>' --remove-section ...`, `wsx install-hooks` or `wsx doctor`. `grep '^  '` of the output pasted into `zsh -f -i` made no file, and stand-ins for git and wsx got the path as one argument, in bash too. Control: doctor of `140ecf2` made `PWNED` and `P3` the same way |
| `docs/guard.md` on the indent | Holds | "nothing else is indented", and each record and sentence starts with the program's name, as printed |
| Init's `--apply` command and `--base-ref` hint (75d25f4) | Holds | The two mutations that survived at `21ff06d`, each alone: `no_next_command_holds_an_unsafe_value` and `the_base_ref_hint_holds_no_unsafe_name` fail. `next_command`, the sibling, was covered in part; it is covered in full since `c8cedc1` |
| The source test (75d25f4) | Holds | It names all three mutated places: an `if let ... else` in sync, and `to_string()` fallbacks in doctor and init. At `21ff06d` it named none of them |
| Workspace tree missing in a treeless clone (bfe5314) | Holds | After `git clone -n`, in a bare clone, and after a fetch moved the branch: check, status and doctor each exit 6 with `partial_clone_trees_missing`, no transfer in git's trace, object files unchanged. The printed command fetched the trees. Where the branch had only moved, that was the whole repair. In the other two `.wsx.conf` was missing next, and then the integration trees |
| Other manifest failures | Unchanged | Manifest missing, a directory, a symlink, or invalid: exit 4 with the same kinds as at `140ecf2`, and missing or invalid also in a treeless clone. Blob or root tree lost from a full clone, and the tip commit lost from a treeless one: exit 6, `manifest_unreadable` |
| `docs/status.md` on the missing blob | Accurate, configured | `manifest_unreadable`, no command, and the documented `git cat-file -p` line repaired it. In a repository that is not configured the same state is `not_configured`, exit 3 |
| Workspace branch names with `;`, `$(...)` and both quotes | Holds | Single-quoted in the command; pasted, no file was made. A non-ASCII name gets a sentence and no command |
| Not configured, workspace tree missing | Changed, decided since | See below |

**The question that was open**, decided on 2026-12-27 as D-42. A repository without `wsx.sourceBranch`, cloned with `--filter=tree:0 -n`, with `workspace/dev` as the one candidate and its tree missing:

| | `140ecf2` | `de0dfa3` |
|---|---|---|
| check, status, doctor, sync, new, rm | exit 3, `not_configured`, "Run wsx init" | exit 6, `partial_clone_trees_missing`, with the command |
| init | exit 6, `manifest_unreadable` | exit 6, `partial_clone_trees_missing` |
| pre-push | exit 0, `not_configured` | the same |

Phase 4's D-16 says that a manifest wsx cannot read on an inferred branch reads as "not configured, run `wsx init`". The comment on `RepoModel::require` (`src/model/mod.rs`) says it for an unreadable one, and `require` does not wrap the new error. D-39 asks for exit 6 from check, status and doctor when the shared tree read lacks an object, and says nothing about this read or this state. In favour of the new result: "Run wsx init" was no way out, because init failed too, and with only the integration trees missing the exit was 6 before as well. Against it: after the printed command the next run is back at exit 3, for the missing blob. At `de0dfa3` no test had the case; since `ca2f81a` one does.

**Mutations at `de0dfa3`**, in a clone in the scratch directory; the control passed, 160 tests. Beside those above: `next_command` with the display-quoted flag value passed 2078 tests; doctor's record lines indented again failed the property and `the_printed_steps_resolve_a_hook_conflict`; the new branch in `src/model/mod.rs` disabled failed `a_treeless_clone_without_the_workspace_tree_is_refused_the_same_way`.

### The fourth fix round, D-37 to D-41

As seen at `21ff06d`. Where the follow-up fixes changed something, the section above replaces it.

| Decision | Result | What the verifier saw at `21ff06d` |
|---|---|---|
| D-37, an event turned off for one command in a bare repository | Holds | `hook.pre-push.enabled=false` through `GIT_CONFIG_COUNT`, through `GIT_CONFIG_PARAMETERS` and through `git -c`: exit 1, scope `command`, `fix` null, while `git hook list` said `event-disabled`. Without the value, or with `true`: exit 0. The binary of `921d3db` said healthy, exit 0, for the first two |
| D-37, the scrubbing | Not weakened | A wrapper around git logged each child's environment: once the scrub applies, only the event read had `GIT_CONFIG_COUNT`, and no child had the caller's `GIT_INDEX_FILE`. `GIT_WORK_TREE`, `GIT_INDEX_FILE` and `GIT_CONFIG` naming another repository, whose events were off, changed nothing. `GIT_DIR` moves the whole diagnosis to the repository it names, as git does; the output is the same as at `921d3db` in all four cases |
| D-38, a step by hand | Holds | No line of doctor or `wsx install-hooks` starts with `#`. With an origin holding `$(touch PWNED)` the by-hand step is a sentence and the block is `wsx doctor` alone; where a command can name the file, the path is single-quoted. Pasted into `zsh -f -i` and `bash -i` on a terminal, no block made a file. Control: the block printed at `921d3db` made both files in zsh |
| D-39, a treeless clone | Holds | Real `--filter=tree:0` clone over `file://`, remote advanced, plain fetch: check, status and doctor each exit 6 with `partial_clone_trees_missing`, no transfer in git's trace, object files unchanged. The printed `git ls-tree` command repaired all three. Refs with `;`, `$(...)`, both quotes or a dash-led remote are single-quoted under `refs/remotes/`; a non-ASCII name gets no command; a base ref that starts with `-` is refused earlier with exit 4. A tree lost from a full clone keeps the kind `gix` |
| D-40, one contract | Holds | The paragraph is the same, byte for byte, in `docs/init.md`, `guard.md`, `status.md` and `sync.md`. `guard.md` added a sentence that did not fit doctor's output, fixed since |
| D-41, stronger tests | Holds | Nine mutations, table below. One does not compile; tests caught six; two survived, in two places no test covered; tests cover them since `75d25f4` |

**Pasting everything.** The whole output, sentences included, is not safe in zsh. Doctor's output with one by-hand step made `PWNED` and `P3`, and so did that sentence alone. This is what D-40 accepts and documents. It was the same at `921d3db`.

**Mutations for D-41**, in a clone in the scratch directory. The control without a mutation passed (155 tests that match the names involved).

| Mutation | Caught by |
|---|---|
| doctor `git fetch`: `unwrap_or_else` to the quoted name | Does not compile, E0308 |
| doctor `git fetch`: `map_or_else` to the quoted name, through `to_string()` | `the_fetch_command_quotes_the_remote`, `no_suggested_command_names_a_remote_like_an_option` |
| git error `RecordBlocked`: the command written in two pieces in the `None` arm | `git::tests::no_printed_command_holds_an_unsafe_name` (property) |
| sync `git switch`: `if let ... else` with the quoted name | `sync::report::tests::no_printed_command_holds_an_unsafe_name` (property) and one example test |
| init holder inspection: the quoted path through `to_string()` | `uncertain_rollback_advice_is_inspection_only` |
| init preview `git merge`: the quoted name through `to_string()` | `unmerged_integration_prints_no_raw_remote_in_a_command` |
| doctor `--file`: the quoted path | `no_line_is_a_comment_and_the_block_holds_only_commands` (property), `conflict_steps_are_commands_or_steps_by_hand` |
| init `next:` command: the quoted value | **Nothing.** 2075 tests passed |
| init `--base-ref` hint: the quoted remote | **Nothing**, in the same run |

The mutations were built in groups, each in a different file or function, so a failing test points at one of them; the last two ran alone against every test but the 25 gate-script ones. The source test caught none of the eight that compile. Its own controls show that it finds the shapes in use, which is what D-41 asks.

### Threats T-13-27 to T-13-30

| Threat | Verdict |
|---|---|
| T-13-27 | Accurate and mitigated. Each event off gives exit 1 and never "healthy" |
| T-13-28 | Accurate and mitigated. Only the two variables are given back, and only to the event read |
| T-13-29 | Accurate and mitigated, read again at `de0dfa3`. The row now gives the residual: the whole output pasted into zsh, sentences included, still runs, and D-40 accepts it. Seen again, and once more at `427c448`: the whole output made `PWNED` in zsh, its indented lines made nothing |
| T-13-30 | Accurate and validly accepted by D-40, read again at `427c448`. As the row says, without a file `remote` sh and zsh stop, git does not run and an existing `--auto` keeps its content; with one, `git remote set-head` runs without arguments and its output goes to `--auto`, which is made, or emptied first if it is there |

The register's own note that no independent audit has read these four rows was true when written. The verdicts here are a check of the four, not an audit of the register.

### The operator's decisions of 2026-12-25, D-33 to D-36

At `21ff06d` a short run of each gave the same results: both events, their printed `fix`, and the installer leaving the key alone; the unconfigured verdict; the by-hand block changing no record when pasted; and no command for a dash-led remote in doctor and `wsx init --apply`. The table is from the earlier runs. Since D-38 the step by hand of D-35 is a sentence, not a `# by hand:` line.

| Decision | Result | What the verifier saw |
|---|---|---|
| D-33, an event turned off | Holds | Control: healthy, exit 0. Each of `hook.pre-commit.enabled` and `hook.pre-push.enabled` false: exit 1, one `hook_event_disabled` naming key, scope and origin, while `git hook list` said `event-disabled`. Both off: 2 problems. Also reported from the global config and from the command scope (`GIT_CONFIG_COUNT`), the latter with a fix by hand. Running the printed `fix` made doctor healthy, for a global record too. `wsx install-hooks` changed nothing and did not mention the key. Doctor worked with `config.lock` held and left every file unchanged |
| D-34, unconfigured | Holds | `no problems found; this repository is not configured for wsx`, exit 0, `configured: false`, no "healthy". Configured control: "healthy, no problems found". With an event off as well: 1 problem, exit 1 |
| D-35, a step by hand | Holds | With one of the four records in an included file, doctor and the installer printed only the `# by hand:` line and `wsx doctor`. Pasting them left all hook records as they were, and `git hook list` still showed both hooks. After the step was done by hand, doctor printed the commands; pasting those ended healthy. Control without a step by hand: the commands are printed at once and work |
| D-36, a name read as an option | Holds since `bdaaa76` | See below |

### D-36, checked again

All with the binary rebuilt at `bdaaa76`, in scratch repositories. "Pasted" means that every printed line, and each command taken out of its sentence, was run with `sh` in an empty directory. A raw `git merge -x;touch${IFS}PWNED;/develop` line as the control made the file.

| Case | Printed | Pasted |
|---|---|---|
| `init --apply` refusing, remote `--upload-pack=x` | No `git merge`; "merge '--upload-pack=x/develop' into the workspace branch by hand", the same in `--json`, `next` null | Nothing ran |
| The same, remote `-x;touch${IFS}PWNED;` | No `git merge`; the name single-quoted in the sentence | Nothing ran |
| The same, remote `x;touch${IFS}PWNED;` | `git merge 'x;touch${IFS}PWNED;/develop'` | Nothing ran |
| Control, remote `fork` | `git merge fork/develop` | As expected |
| `holder_switched`, reached with HEAD on an alias of the workspace branch `w;touch${IFS}PWNED;` | `git switch 'w;touch${IFS}PWNED;'` | Nothing ran |
| The same, branch `w'q`, and a branch with a non-ASCII letter | `git switch 'w'\''q'`; no command for the second | Nothing ran |
| doctor, check, status and sync with a dash-led and a shell-syntax remote | Only placeholders for the first; single-quoted `git fetch` and `git remote set-head` for the second; doctor's `fix` null and quoted | No command line ran anything |
| rm, land and sync hints with a shell-syntax branch and worktree path | `wsx land`, `git worktree unlock` and `git switch`, each single-quoted | No command line ran anything |

**Search for another place.** The verifier listed every string literal in `src` that puts a value next to a `git`, `wsx` or `cd` command, and read where the value comes from. Each name in a command comes from `shell_word`, `shell_path` or a fixed placeholder; the rest are commit ids, wsx's own keys and flags, and constants. None carries a raw remote or branch name. The source test `no_caller_falls_back_from_a_shell_word` finds an `unwrap_or` in the same statement; it would not see a `match` whose `None` arm prints the name, but the reading found none. (Since D-41 it does.)

**Do the sentences break D-36?** No. D-36 is about a suggested command. A sentence such as "none of refs/remotes/-x;touch${IFS}PWNED;/develop names an integration branch" suggests none, and next to it wsx either prints a safe command or says to do the step by hand. It is recorded as an advisory, because a reader who pastes the whole sentence does run the name.

### Observable Truths

SC rows are the roadmap's success criteria. The others are plan truths, numbered plan.item, shortened, and read with the amendments D-23 to D-51. The D rows are the operator decisions.

| # | Truth | Status | Evidence |
|---|---|---|---|
| SC1 | `wsx status` shows the resolved branches and remotes, ahead/behind, the divergence result, and each worktree with its branch and whether it was cut and landed, from `refs/wsx/` records | ✓ VERIFIED | Observed again in this repository: 1805 ahead and 0 behind, equal to `git rev-list --left-right --count`; 43 problems, equal to `wsx check`. In a scratch repository: a recorded branch went from not landed to `landed (content)` after an upstream squash, and the counts went to 2 and 1 as git's did. A cut to `zz/unrelated` was shown as a cut; `feature/three-pr`, with no cut record, was not. At `21ff06d` in a scratch repository: counts 3 and 0, then 3 and 1 after an upstream squash, as git counts; the branch went to `landed (content)`. The cut display was not repeated. At `de0dfa3`: 5 and 0, then 5 and 1 after an upstream squash, and `landed (content)`. At `427c448`: 1 and 0, then 1 and 1, as git counts, and `landed (content)`; a cut was shown, then as `PR branch gone, source moved since the cut`. At `c861d12` in a scratch repository: 4 ahead and 1 behind as git counts, the same problems as `wsx check`, and each worktree with its branch and landed answer; `status_matches_cuts_by_recorded_source` for the cuts. The D-49 re-verification at `a7cee517` confirmed refusal for separate arrivals with and without an update and a successful landed control |
| SC2 | `wsx doctor` reports missing hooks, non-executable hook files, an unfetched base ref and undeclared divergence; the two Git diagnoses are separate, with full version and requirement; a healthy repo reports nothing; no GSD or agent config is read | ✓ VERIFIED | Observed again: missing hooks, a 100644 hook file, an undeclared path and an unfetched base ref were each reported with exit 1, and each went away when its cause was fixed. Stand-ins for Git: 2.53.0 gives two requirements, 2.54.1.vendor.3 one (suffix kept). From the first run: 2.55.0 and 2.100.0 give none. Healthy: only the verdict line, exit 0, empty `problems` and `skipped`. Stdout was the same with unreadable, malformed `.planning`, `.claude`, `.codex` and `AGENTS.md` present. Observed again at `21ff06d`: missing hooks, a 100644 hook file, an undeclared path, a missing base ref, and a stand-in Git 2.53.0 with two requirements; the same five again at `de0dfa3` and at `427c448`, with a healthy run between them. At `c861d12`: hooks not registered, undeclared changes, a missing base ref with its fetch command, and Git 2.53 named against both requirements, in one run each | The final host and container logs pass the diagnostic tests. The direct #154 check held `config.lock` and confirmed the implicit-event verdict and cleanup.
| SC3 | Both `--json` outputs pass the command contract test | ✓ VERIFIED | Run by the verifier at `7890d96`, and the first two again at `bdaaa76`, each 1 passed: `contract::every_command_output_matches_its_schema`, `contract::schema_files_match_their_pins`, `contract::every_command_prints_one_json_object`. Both commands have cases in both every-command matches. At `21ff06d` the three tests passed again, and every status and doctor output of 20 runs, errors included, validated against `docs/json` with a separate validator. At `de0dfa3` the three passed again, and so did the validation of each status, doctor and check output tried, the new refusal included. At `427c448` the three passed again. At `c861d12`: `status_document_names_every_schema_value` and `doctor_divergence_equals_check`, run by the verifier | Both full gates at `a7cee517` passed `contract::every_command_output_matches_its_schema`, `contract::every_command_prints_one_json_object` and `contract::schema_files_match_their_pins`.
| 01.1 | Branches, remotes, tips and `configured` as resolved | ✓ VERIFIED | Observed, with a separate push remote too; `status_reports_the_resolved_model` |
| 01.2 | Counts equal git's, read by git | ✓ VERIFIED | Observed twice; `status_reports_the_resolved_model` |
| 01.3 | One evaluation on one model per run | ✓ VERIFIED | `check::run_on` in `src/status/mod.rs`; `status_and_doctor_resolve_the_model_once` |
| 01.4 | Exit 0 with divergence; resolve failures keep class and kind, but for the case D-42 decides | ✓ VERIFIED | Observed: status 0, check 1, again at `427c448`; a bad `wsx.baseRef` gives exit 4 `not_a_branch_name` from check, status and doctor. The one failure that changed class at `bfe5314`, from 3 to 6 in a treeless clone that is not configured, is the operator's decision of 2026-12-27 (D-42); `a_treeless_clone_that_is_not_configured_is_refused_until_its_trees_are_there`, run by the verifier |
| 01.5 | Shallow or grafted: exit 0 and marked | ✓ VERIFIED | Shallow observed; `status_marks_shallow_and_grafted_history` |
| 01.6 | Report on stdout, on stderr with `--json` | ✓ VERIFIED | Observed; `status_prints_its_report_on_stdout` |
| 01.7 | In COMMANDS with a pinned schema; runs without agent files | ✓ VERIFIED | SC3 tests; `status::status_no_gsd_repo::rust` |
| 02.1 | One requirements table feeds the refusal | ✓ VERIFIED | `RUNTIME_FLOOR` in `src/git/spawn.rs`; `requirements_are_monotonic` |
| 02.2 | 2.53 misses both, 2.54 one, 2.55 none | ✓ VERIFIED | Observed; `each_git_version_has_its_own_diagnoses` |
| 02.3 | Integer (major, minor) comparison, suffix kept | ✓ VERIFIED | Observed with 2.100.0 and a vendor suffix |
| 02.4 | Unreadable version keeps its text and misses both | ✓ VERIFIED | Observed with `weird` |
| 02.5 | One `--version` child; the probe refuses nothing | ✓ VERIFIED | Observed: 1 call below the floor; `version_probe_reports_without_refusing` |
| 02.6 | Floor unmet exactly when the spawn refuses; monotonic | ✓ VERIFIED | `requirements_are_monotonic` (property) |
| 03.1 | Classified without the config lock, by the installer's rule | ✓ VERIFIED | `classify_hooks`; `hooks_classify_as_the_installer_judges` |
| 03.2 | Each state matches what the installer would do | ✓ VERIFIED | `hooks_classify_as_the_installer_judges` |
| 03.3 | Works while `config.lock` is held, changes nothing | ✓ VERIFIED | Observed; `hooks_classify_without_locking` |
| 03.4 | A conflict names key, scope, origin and reason, no value | ✓ VERIFIED | Observed: the planted value appears 0 times in either output |
| 04.1 | One strict record read for guard and status | ✓ VERIFIED | `record::read_record`; `every_broken_record_fails_the_read` |
| 04.2 | Records git's listing hides are found | ✓ VERIFIED | Observed: git ignored the broken ref, status exited 5 naming it |
| 04.3 | No directory reads empty; byte order | ✓ VERIFIED | `intact_records_are_read_in_name_order` |
| 04.4 | A leftover `.lock` file is no record | ✓ VERIFIED | `a_leftover_lock_file_is_no_record` |
| 04.5 | Commit guard decisions unchanged | ✓ VERIFIED | `pre_commit_refuses_personal_paths_on_shared_and_cut_branches` |
| 05.1 | Integration patches read once per merge base | ✓ VERIFIED | `branches_with_one_merge_base_read_the_integration_once` |
| 05.2 | Sharing never changes a verdict | ✓ VERIFIED | `sharing_gives_each_branch_its_own_verdict` |
| 06.1 | Every worktree git lists, main first | ✓ VERIFIED | Observed; `status_lists_every_worktree` |
| 06.2 | A gone directory is `missing` (null when unreadable, D-30); the run goes on | ✓ VERIFIED | Observed; `status_lists_every_worktree`, `status_reports_a_worktree_it_may_not_read` |
| 06.3 | Recorded only from `refs/wsx/new/` | ✓ VERIFIED | Observed |
| 06.4 | Every cut listed with existence and moved flags | ✓ VERIFIED | Observed: `PR branch gone, source moved since the cut` |
| 06.5 | Cuts match by exact recorded source | ✓ VERIFIED | Observed; `cuts_match_exactly_their_source` (property) |
| 06.6 | PR branch and source at once; several cuts | ✓ VERIFIED | `status_matches_cuts_by_recorded_source` |
| 06.7 | A broken record: exit 5, no partial report | ✓ VERIFIED | Observed, control exit 0 after removing it; `status_refuses_each_broken_cut_record` |
| 06.8 | Main worktree only: one entry, empty `cuts` | ✓ VERIFIED | Observed in this repository |
| 07.1 | No gix ahead/behind walk left | ✓ VERIFIED | The only counter in `src` is `count_ahead_behind` in `src/git/range.rs` |
| 07.2 | The kept reads keep behaviour and tests | ✓ VERIFIED | `merge_base_matches_git` |
| 08.1 | Same landed method as `wsx rm` | ✓ VERIFIED | `status_landed_agrees_with_rm`, run by the verifier |
| 08.2 | `merged` is a separate field | ✓ VERIFIED | Observed: merged with `not_landed`, and not merged with `content` |
| 08.3 | Both null with one reason when not judged | ✓ VERIFIED | Observed for `no_branch` and `unrecorded`; `status_lists_every_worktree` for unborn |
| 08.4 | Shallow: `shallow_history`, no landed check | ✓ VERIFIED | Observed; `status_in_a_shallow_repo` |
| 08.5 | A timeout marks only its branch; other failures fail the run | ✓ VERIFIED | `a_timed_out_check_marks_only_its_branch`, `another_check_failure_fails_the_run`. Both inject the error; no real git timeout was run |
| 08.6 | One judgement per branch; shared patches | ✓ VERIFIED | `integration_patches_are_read_once` |
| 09.1 | Healthy: one stdout line, empty arrays; since D-34 only a configured repository is called healthy | ✓ VERIFIED | Observed; `doctor_is_quiet_when_healthy`, run by the verifier. Since fix 6c98b7d, check's notices also go to stderr when they apply |
| 09.2 | Problem or skipped check: exit 1, right streams | ✓ VERIFIED | Observed |
| 09.3 | Version diagnoses as D-18 and D-20 say | ✓ VERIFIED | Observed; `doctor_separates_the_git_diagnoses` |
| 09.4 | Below the floor doctor exits 1 after `--version`; status exits 6 | ✓ VERIFIED | Observed with a real Git 2.53.0 |
| 09.5 | In COMMANDS with a pinned schema; no agent files needed | ✓ VERIFIED | SC3 tests; `doctor::doctor_no_gsd_repo::rust` |
| 10.1 | `base_ref_missing` with refs tried and fetch command; dependents skipped | ✓ VERIFIED | Observed; the printed fetch made doctor healthy |
| 10.2 | An old but present ref is no problem | ✓ VERIFIED | `doctor_reports_a_missing_base_ref`; `src/doctor/mod.rs` reads no age |
| 10.3 | Other errors keep check's code and kind | ✓ VERIFIED | Observed for a bad key; `doctor_keeps_every_other_error` |
| 10.4 | Each conflict names key, scope and origin, never the value | ✓ VERIFIED | Observed for `foreign`; `doctor_reports_hook_registration` for the rest |
| 10.5 | Works under `config.lock`; changes nothing | ✓ VERIFIED | Observed: the repository snapshot was equal before and after, and a control write was seen |
| 10.6 | Divergence objects equal check's for every kind | ✓ VERIFIED | `doctor_divergence_equals_check`, run by the verifier |
| 10.7 | Output independent of agent files | ✓ VERIFIED | Observed; `if02_runtime::check_output_does_not_depend_on_agent_files` |
| 11.1 | A user document covers both commands | ✓ VERIFIED | `docs/status.md` read in full |
| 11.2 | Every schema field and value is named in it | ✓ VERIFIED | `status_document_names_every_schema_value`, run again by the verifier |
| 11.3 | JSON and exit-code documents state the stream and exit rules | ✓ VERIFIED | `docs/exit-codes.md` 21-22 and 92-94, `docs/json/README.md` 23-31 |
| 11.4 | README names doctor as the exception on an older Git | ✓ VERIFIED | `README.md` 241 |
| 11.5 | Limits are stated | ✓ VERIFIED | Shallow, grafted, unreadable record and last-fetch limits are in `docs/status.md` |
| 11.6 | Full suite green on host and in the container | ✓ VERIFIED | Log of the host at this code: 2172 passed, 27 skipped, `all OK`, read by the verifier. The container and `deps` runs, each exit 0, are the orchestrator's statement. Not rerun by the verifier |
| 12.1 | Evaluation takes a model resolved elsewhere | ✓ VERIFIED | `run_on` in `src/check/mod.rs` |
| 12.2 | `wsx check` output unchanged | ✓ VERIFIED | The diff of `src/check` only moves strings into shared helpers; check's own tests pass. Not compared with a pre-phase binary |
| 12.3 | Counts equal git's, with grafts and shallow files | ✓ VERIFIED | `ahead_behind_counts_match_git` |
| 12.4 | git's answer is read strictly | ✓ VERIFIED | `left_right_counts_round_trip` (property) |
| 13.1 | Absent and conflict never appear together | ✓ VERIFIED | Observed both apart; one `match` in `assemble` |
| 13.2 | Doctor's divergence is check's own | ✓ VERIFIED | `doctor_divergence_equals_check` |
| 13.3 | One fixed order | ✓ VERIFIED | `problems_keep_one_fixed_order` (property) |
| 13.4 | Below the floor only `--version`; four checks skipped | ✓ VERIFIED | Observed; `an_unsupported_git_runs_nothing_else` |
| 13.5 | Healthy exactly when nothing found and nothing skipped | ✓ VERIFIED | `a_skipped_check_never_reads_as_healthy` (property) |
| 13.6 | Each Git problem comes from the one table | ✓ VERIFIED | Observed; `finding_json` reads the requirement row |
| D-33 | Doctor reports an event Git has turned off, exit 1; the installer neither reports nor changes the key | ✓ VERIFIED | Observed again; `doctor_reports_a_hook_event_git_turned_off`, `event_values_are_judged_as_git_judges_them`, `an_event_that_is_off_is_never_healthy` (property), run by the verifier | #154 passed the named test and the live Git control at `a7cee517`.
| D-34 | An unconfigured repository keeps exit 0 and is not called healthy | ✓ VERIFIED | Observed again; `the_outputs_follow_the_report` (property), run by the verifier |
| D-35 | With a step by hand, only that step and `wsx doctor` are printed | ✓ VERIFIED | Observed again, by pasting; `steps_by_hand_come_alone_and_no_step_twice` (property), run by the verifier |
| D-36 | No suggested command holds a name git would read as an option (#140) | ✓ VERIFIED | Observed at `bdaaa76`, table above; `unmerged_integration_prints_no_raw_remote_in_a_command` (pastes init's lines), `no_caller_falls_back_from_a_shell_word`, `no_printed_command_holds_an_unsafe_name` (property, in init, model and sync), `no_suggested_command_names_a_remote_like_an_option`, run by the verifier |
| D-37 | In a bare repository doctor's event read sees a value given for one command, with a null `fix`, and makes the claim only from the 2.55 floor | ✓ VERIFIED | Observed at `21ff06d`; `doctor_reads_a_one_command_event_value_in_a_bare_repository`, `a_bare_repository_reads_a_one_command_event_value`, `an_event_is_called_off_only_from_the_floor`, run by the verifier. Git's own documentation of the key was not checked |
| D-38 | A step by hand is a sentence outside the block, never a `#` line, and no line meant for pasting holds a display-quoted name | ✓ VERIFIED | Observed at `21ff06d` by pasting into zsh; `no_line_is_a_comment_and_the_block_holds_only_commands` (property), `hook_conflict_steps_by_hand_come_first`, run by the verifier again at `de0dfa3`, where every indented line is a safe command |
| D-39 | A partial clone without the trees is refused with its own kind, exit 6, the cause and one git command; wsx fetches nothing (#142) | ✓ VERIFIED | Observed at `21ff06d`; `a_treeless_clone_is_refused_with_the_command_that_fetches_the_trees`, run by the verifier. At `de0dfa3` also for the workspace tip's tree; `a_treeless_clone_without_the_workspace_tree_is_refused_the_same_way` |
| D-40 | The docs of init, guard, sync and status state one paste contract (#143) | ✓ VERIFIED | The four paragraphs have one checksum |
| D-41 | The source test covers the fallback shapes in use, the output check finds a display-quoted name, each report has a dash-led test, and the security register has the new rows | ✓ VERIFIED | Mutations above; `no_caller_falls_back_from_a_shell_word`, `a_display_quoted_name_in_a_command_is_found` and the two new properties, run by the verifier. More shapes and both init sites are covered since `75d25f4`. Since `c8cedc1` the property over `next_command` covers a flag value apart from the path. See advisory 6 |
| D-42 | In a treeless clone that is not configured, a missing tree of the inferred workspace branch gives exit 6, `partial_clone_trees_missing`; `pre-push` exits 0; after the command, exit 3 without a manifest and the inferred model with one | ✓ VERIFIED | Observed at `427c448`, first table; `a_treeless_clone_that_is_not_configured_is_refused_until_its_trees_are_there`, run by the verifier, fails without the behaviour. After `clone -n` the missing blob comes in between, which the operator left to #142 (advisory 2) |
| D-43 | Doctor reports `WSX_SKIP=1`, and no other value, exit 1 | ✓ VERIFIED | Observed at `c861d12`, seven values against pre-push itself; `doctor_reports_a_push_guard_turned_off_by_wsx_skip` |
| D-44 | The re-merge runs no configured program and writes nothing in the repository; a git child that could not do its work is a failure | ✓ VERIFIED | Observed at `c861d12` with a control; `no_configured_driver_runs_and_its_path_counts`, `a_branch_with_a_merge_is_judged_with_nothing_run_and_nothing_written`, `an_unwritable_object_directory_makes_no_branch_landed` |
| D-45 | The findings of the external review are fixed as far as they hold up, with those of #145 | ✓ VERIFIED | ER-01 to ER-04, ER-06, ER-07, ER-18 and ER-19 observed at `c861d12`; the rest by the disposition and the suite, not run apart |
| D-46 | In a partial clone rm may let git fetch what its check needs, before the scratch run; the docs say it fetches no refs | ✓ VERIFIED | Observed at `c861d12` in a `blob:none` clone; `a_failed_fetch_hides_no_other_failure`, `the_fetch_of_the_blobs_never_prompts`; docs/worktree.md. The prompt of other children is #150 |
| D-47 | A submodule both sides moved counts as changed in the merge | ✓ VERIFIED | `a_submodule_both_parents_moved_counts`, run by the verifier; docs/worktree.md |
| D-48 | A path both parents changed counts when it is a submodule or a driver applies, whatever the re-merge prints | ✓ VERIFIED | Observed at `c861d12` for a file both sides renamed; `a_merge_result_git_does_not_show_is_not_landed`, `a_path_both_parents_changed_counts_whatever_the_merge_holds` (property) |
| D-49 | Separate arrivals at the combined patch and matching individual commits need distinct integration copies, excluding commits already on the branch | ✓ VERIFIED | At `a7cee517`, the original three-commit regression, the distinct-arrival and same-path update regressions, the independent distinct-copy property, and the six CLI cases pass with their expected verdicts. `docs/worktree.md` records the accepted WR-02 limit. |
| D-50 | No setting hides a submodule's change from the check | ✓ VERIFIED | Observed at `c861d12` with `ignore = all` in `.gitmodules`, control `content` at `427c448`; `an_ignored_submodule_change_is_not_landed` |
| D-51 | Init names `git worktree remove`, not `prune`, and has advice for a worktree without `.git`; FR-04 and FR-05 are documented | ✓ VERIFIED | Observed at `c861d12`, second table; `the_advice_for_a_deleted_worktree_keeps_a_moved_one`; docs/init.md and docs/worktree.md |

**Score:** 90/90 truths verified (0 present, behavior-unverified).

### Advisory (New Scope)

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | Pasting the whole output of doctor or `wsx install-hooks` into zsh runs shell syntax in a hostile origin | security | Accepted and documented by D-40 (issue #143). The indented lines alone are safe |
| 2 | In a treeless `clone -n` that is not configured, the missing `.wsx.conf` blob gives exit 3, `not_configured`, and init then exits 6, `manifest_unreadable`. `docs/status.md` and `13-SECURITY.md` give `manifest_unreadable` for it | other | The operator left the behaviour to #142. Only the wording is open, and it is unchanged |
| 3 | `wsx init` in a treeless clone that lacks the integration trees: exit 6, kind `gix`, no command | other | D-39 names check, status and doctor. Seen again at `c861d12` |
| 4 | The source test does not see a command pushed in pieces from a name that never went through `shell_word` | other | Stated in its comment and in 13-REVIEW-DISPOSITION.md. No such shape is known in `src` |
| 5 | 13-SECURITY.md still calls TR-03 (#146) open, and omits the alike-location limit | security | D-49 passed re-verification, and `docs/worktree.md` documents the landed limits. The older audit wording remains open. |
| 6 | With another repository or a link to itself at the path of a deleted worktree, init's text names only `git worktree repair` | other | True, but short; docs/init.md has the steps |
| 7 | `wsx land` refuses a branch the workspace branch already contains, `not_from_workspace`, once the integration branch has merged it; docs/worktree.md says `up_to_date` | other | Outside this phase, land was not changed. No issue exists that the verifier knows of |

Two advisories of the last report are resolved: `safe_message` is gone since 6a86382, and with it both the leading tab in text that is not wsx's own and the tab no test held; `a_relayed_line_is_never_indented` and `escaped_text_is_inert_and_stays_as_it_is` (property) pass. The hostile directory name of that report was not tried again.

### Prohibitions

**Confirmed by the operator on 2026-12-25** (13-CONTEXT.md, "Accepted by the operator"), on the verdicts of the first verification. The confirmation is the operator's, not this run's. The changes after it touch some of them, and nothing seen since speaks against those. At `21ff06d` a treeless clone was not fetched into, the missing base ref was not fetched, and `doctor_reports_hook_registration` passed. At `bdaaa76`: doctor left every file unchanged, did not fetch the missing base ref, printed no planted hook value, and did not call a run with skipped checks healthy.

| Plan | Must not | Verdict and evidence |
|---|---|---|
| 13-01 | Status never writes, locks, fetches or prompts | Holds. Snapshot unchanged, with a control write seen. 0 fetches in a `blob:none` clone, where plain `git show` did fetch. Git keeps temporary objects in `.git/objects` while a merge is judged; that is documented |
| 13-01 | A shallow or grafted count is never shown as complete | Holds. Shallow observed, both tested |
| 13-02 | Only `git --version` runs below the floor | Holds. One call observed |
| 13-03 | A foreign record's value is never returned, printed or logged | Holds. The planted value did not appear |
| 13-04 | An unreadable cut record is never treated as none | Holds. Exit 5 observed |
| 13-05 | Patches of one merge base never judge another | Holds by test |
| 13-06 | Nothing is inferred from a branch name | Holds. Observed both ways |
| 13-06 | A branch is never "not cut" beside an unreadable record | Holds. Exit 5 observed |
| 13-07 | No second ahead/behind count remains | Holds by search of `src` |
| 13-08 | No branch is called landed or merged without a judgement | Holds. Nulls with a reason observed |
| 13-09 | Doctor never repairs, writes to the inspected repository, locks, fetches or prompts | Holds. The current #154 CLI control held `config.lock`, compared the input repository snapshot, and verified cleanup of the private probe in external `TMPDIR`. |
| 13-10 | Doctor never prints a hook record's value | Holds. Both outputs checked |
| 13-10 | Doctor never runs the fetch it recommends | Holds. The ref was still missing after doctor ran |
| 13-11 | The documentation describes nothing the binary lacks | Holds for what was compared with real output |
| 13-12 | Output that is no pair of counts is never read as one | Holds by property test |
| 13-13 | A run with a skipped check never reads as healthy | Holds. Verdict, exit code and JSON observed |

### Required Artifacts and Key Links

`verify.artifacts` and `verify.key-links` passed on all 13 plans at `a7cee517` (24 of 24 artifacts, 27 of 27 links). Both commands dispatch through `src/cli/mod.rs`. The landed verdict comes from the shared check and doctor passes the resolved Git configuration to `hook_events_off`.

### Data-Flow Trace (Level 4)

| Output | Source | Status |
|---|---|---|
| status branches, remotes, tips | `model::resolve` | ✓ FLOWING |
| status counts | `count_ahead_behind`, a git child | ✓ FLOWING |
| status worktrees, cuts, landed | `worktree_list`, `record::read_all`, `landed::check_sharing` | ✓ FLOWING |
| status and doctor `problems` | `check::run_on` | ✓ FLOWING |
| doctor `git`, `registration`, hook event findings | `Git::version`, `Git::classify_hooks`, `Git::hook_events_off` and, for a valueless setting, the installed Git hook parser in an isolated scratch repository | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Result | Status |
|---|---|---|
| Doctor healthy, then each of: no hooks, a foreign record, a 100644 hook file, an undeclared change, no base ref | Exit 0, then exit 1 with the right kind each time | ✓ PASS |
| Follow the steps doctor prints for a partial registration | Ends registered, no conflict left | ✓ PASS |
| Status in a `blob:none` clone with a recorded branch | Exit 0, `missing_objects`, 0 fetches, object count unchanged | ✓ PASS |
| Repository snapshot around both commands | Unchanged; the control write was seen | ✓ PASS |
| Six contract tests, one per command | 1 passed each | ✓ PASS |
| At `7890d96`: 17 named tests, one per command | 1 passed each | ✓ PASS |
| At `bdaaa76`: 12 named tests, one per command, eight of them for D-36 | 1 passed each | ✓ PASS |
| At `bdaaa76`: `wsx init --apply` refusing with a remote named `--upload-pack=x`, and `-x;touch${IFS}PWNED;` | No command printed, nothing ran when pasted; at `7890d96` the second made the file | ✓ PASS |
| At `bdaaa76`: this repository | 1807 ahead and 0 behind, as git counts; 49 problems in status, check and doctor alike | ✓ PASS |
| At `21ff06d`: 23 named tests, one per command | 1 passed each | ✓ PASS |
| At `de0dfa3`: 14 named tests, one per command, the three new ones among them | 1 passed each | ✓ PASS |
| At `de0dfa3`: indented lines pasted into zsh, treeless clones, init mutations | As in the first table | ✓ PASS |
| At `427c448`: 20 named tests, one per command, the new one among them | 1 passed each | ✓ PASS |
| At `427c448`: treeless clones, init and cut pasted, hostile text, real commits and pushes with an event off, a 100644 hook file, D-34, D-36 to D-39 | As in the first table; the last ones as before | ✓ PASS |
| At `c861d12`: 38 named tests, one per command | 1 passed each | ✓ PASS |
| At `c861d12`: histories, read-only snapshot, doctor values, init's steps | See the historical `c861d12` section | Historical D-49 failure, other checks passed |
| At `a7cee517`: D-49 targeted unit tests and property | Ran each separately with the host test binary and `--exact`. Original repeated arrival, separate alike commit and arrival, earlier arrival across update, and distinct-copy property each passed | ✓ PASS |
| At `a7cee517`: Git hook-event parsing and re-merge | `an_event_is_off_as_git_resolves_it`, `event_values_are_judged_as_git_judges_them` and `no_configured_driver_runs_and_its_path_counts` each passed with `--exact` | ✓ PASS |
| At `a7cee517`: CLI checks | D-49 history fixture and #154 malformed-command control on Git 2.98.0, detailed above | ✓ PASS |
| At `21ff06d`: D-37 in a bare repository, D-38 pasted into zsh, D-39 in a treeless clone | As in the tables above | ✓ PASS |

Probes: none declared and none under `scripts/`.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|---|---|---|---|
| STAT-01 | 13-01, 04 to 09, 11, 12 | ✓ SATISFIED | SC1 and SC3, shared landed method and verified D-49 closure. |
| STAT-02 | 13-02, 03, 09 to 13 | ✓ SATISFIED | SC2 and SC3, current #154 CLI and named-test results. |

REQUIREMENTS.md maps only these two IDs to Phase 13, and plans claim both. None is orphaned.

### Decision Coverage

The current automated gate returned a nonblocking parse warning for the D-49 follow-up bullet, so its counts are unavailable. The verifier checked that decision directly against the current patch, the tests, `docs/worktree.md` and the recorded operator approval. At `c861d12` the gate detected 28 of 51 decisions and missed D-29 to D-51. The retained evidence covers D-29 to D-32 through lazy fetching and `missing_objects`, rebase and bisect markers, exact-ref reads and hook step order.

### Test Quality Audit

| Tests | Requirement | Skipped | Circular | Assertion level | Verdict |
|---|---|---|---|---|---|
| `contract::status_*`, `status::tests::*` | STAT-01 | 0 | No: compared with git and with `wsx rm` | Behavioral | Adequate |
| `landed::tests::*`, `remerge::tests::*` | D-44 to D-50 | 0 | No. Histories built with Git, expected verdicts asserted directly | Behavioral | Repeated changes with different patches, separate arrivals and updates have explicit cases. The property checks injective counting. |
| `contract::doctor_*`, `doctor::tests::*`, `doctor_separates_the_git_diagnoses`, `an_event_is_off_as_git_resolves_it` | STAT-02 | 0 | No. Compared with `wsx check`, real Git hook listings, and fixed expected versions | Behavioral | Covers the reported #154 regression, including empty registration and unrelated malformed config. |

The ignored tests in `src` are child halves that other tests run again. No requirement depends on one alone.

### Anti-Patterns Found

No `TBD`, `FIXME`, `XXX`, `TODO` or `HACK` in the files the phase changed, nor in the files changed since `921d3db`, as of `21ff06d`; the diff since adds none, up to `c861d12`. `Cargo.lock` is unchanged; `Cargo.toml` turns on the `fs` feature of rustix.

| Where | Finding | Severity |
|---|---|---|
| `src/worktree/landed.rs`, `vouched` | The earlier squash-counting blocker is closed by the distinct-arrival count and historical bases. The four changed implementation and documentation files have no untracked debt markers or stub implementations. | Closed |
| `docs/status.md` | The error kind is wrong for a clone that is not configured (advisory 2) | ⚠️ Warning |

### Historical verification limits

- At `c861d12`: the whole suite, the container gate and `deps`, which the orchestrator ran; ER-05, ER-08 to ER-17 one by one; an sha256 repository; a slow remote or a password prompt (#150); FR-05; the hostile names and zsh pasting of D-36 to D-41, for which one source test ran; the prohibitions of the first report, apart from what the read-only run covers; a repair for the gap, none was tried.
- At `c861d12` a cut in `wsx status` was checked by its contract test only.
- The two commits 7466ac3 and 9985739 still have no external review; this run is by the same model family as their author.
- A real Git 2.54 or 2.55, any Git other than 2.56.1 in this run, and a real git timeout inside the landed check. The operator accepted the first and last on 2026-12-25, and moved a run against 2.55.0 to Phase 14; ROADMAP.md has it there.
- Git's documentation of `hook.<event>.enabled` for 2.54 and 2.55, which D-37 cites.
- `wsx check` against a pre-phase binary.
- zsh older or newer than 5.9.2, zsh with a user's own configuration, and fish.
- macOS: the usual host was unreachable, so every run was on Linux.
- This repository's own status and doctor output at `21ff06d`, `de0dfa3`, `427c448` or `c861d12`; the binary ran only in scratch repositories.
- Known limit, seen again: in a bare repository doctor says healthy when a hook record (`hook.wsx-pre-*`) is turned off for one command, though git skips that hook. `docs/status.md` and `13-SECURITY.md` state it.
- The full gate at `427c448` was read from its logs, not run again.
- At `427c448` the JSON outputs were checked by the contract tests only, not with a separate validator.
- `wsx pre-commit` where it would need the missing tree. In the clone it read no model: on `develop` it refused as on any protected branch.
- A treeless clone whose remote cannot be reached when the command is pasted.
- That the decision of 2026-12-27 is the operator's: taken from the records and the starting session.
- D-37 through `git -c` and the environment log of its scrubbing were not repeated since `21ff06d`; that code did not change. At `427c448` the value given through `GIT_CONFIG_COUNT` was, with the same result.
- At `c861d12`, CI had not run on the commit. The current section records local host and pinned-container results.

### Human Verification Required

None remains. The operator settled 01.4 on 2026-12-27. An unconfigured treeless clone with its workspace tree missing keeps exit 6 (D-42).

The operator settled the four items of the first report on 2026-12-25:

1. WR-01: decided as D-33, verified above.
2. WR-02: decided as D-34, verified above.
3. The check with a real old Git: confirmed by the operator.
4. The 16 prohibitions: confirmed by the operator.

### Gaps Summary

D-49 was the only phase gap. The revised squash check counts repeated arrivals separately, which preserves the worktree on unforced removal in the reproduced failure histories. The #154 follow-up restored the doctor diagnostic on the Git versions and configurations exercised. The current evidence supports passing Phase 13 with the documented limits and tracked follow-ups above.

---

_Verified at `a7cee517` on 2026-12-30T03:33:21Z._
