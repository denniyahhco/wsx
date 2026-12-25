---
phase: 13-status-and-doctor
verified: 2026-12-25T22:19:59Z
verified_head: de0dfa3eeca53d0350b5de51ae2371760fae730b
status: human_needed
score: 79/80 must-haves verified
covered_files:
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
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/record.rs
  - src/cut/report.rs
  - src/doctor/mod.rs
  - src/doctor/report.rs
  - src/exit.rs
  - src/git/config.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/patches.rs
  - src/git/quote.rs
  - src/git/range.rs
  - src/git/reads.rs
  - src/git/refs.rs
  - src/git/repo.rs
  - src/git/spawn.rs
  - src/git/testing.rs
  - src/git/worktrees.rs
  - src/guard/pre_commit.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/report.rs
  - src/main.rs
  - src/model/mod.rs
  - src/status/mod.rs
  - src/status/report.rs
  - src/sync/report.rs
  - src/worktree/landed.rs
  - src/worktree/mod.rs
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
covered_digest: "v4:sha256:ff486e1ceae2c44b5cc16e112322a3339430df8d7946b39b7a2a9be10f8c4382"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 80/80
  gaps_closed: []
  gaps_remaining: []
  regressions:
    - "01.4, uncertain: in a treeless clone that is not configured, a missing workspace tree gives exit 6 where it gave exit 3 (bfe5314)"
operator_confirmed:
  - "The check of doctor with a real Git older than 2.55 (operator, 2026-12-25)"
  - "The verdicts on the 16 prohibitions (operator, 2026-12-25)"
decision_coverage:
  honored: 28
  total: 41
  not_honored: [D-29, D-30, D-31, D-32, D-33, D-34, D-35, D-36, D-37, D-38, D-39, D-40, D-41]
advisory:
  - finding: "Pasting the whole output of doctor or install-hooks into an interactive zsh still runs shell syntax in a hostile origin, from the by-hand sentence and the record lines"
    category: security
    reason: "Accepted by D-40 (issue #143): sentences are not for pasting. The indented lines alone are safe"
    evidence_status: "reproduced by the verifier with zsh 5.9.2"
  - finding: "The new property over init's next command does not cover a flag value with no shell form next to a path that has one (src/init/mod.rs, next_command at 1280)"
    category: security
    reason: "The shipped code gives no command there. With the display-quoted value put in, every test but the 25 gate-script tests passed and init printed $(...) in double quotes. The test uses one name for the flags and the path, so the path's own refusal hides it; two names resolve it"
    evidence_status: "reproduced by the verifier by mutation"
  - finding: "wsx init and wsx cut print the new treeless-clone command with a literal backslash and t in front, so that pasted it runs tgit and fails"
    category: other
    reason: "safe_diagnostic (src/cut/report.rs:26) escapes the tab, for Error::Git only (src/cli/mod.rs:781 and 957). check, status and doctor, which D-39 names, print it right. Letting a tab through, or another indent, resolves it"
    evidence_status: "reproduced by the verifier"
  - finding: "The source test of D-41 does not see a command pushed onto a string in pieces from a name that never went through shell_word"
    category: other
    reason: "Its comment and 13-REVIEW-DISPOSITION.md say so. No such shape is known in src"
    evidence_status: "stated by the author; the shape was tried by mutation at 21ff06d"
  - finding: "13-SECURITY.md:58 says a new file --auto is written; an existing --auto is emptied as well"
    category: other
    reason: "The rest of the corrected wording matches what sh and zsh did. The acceptance and the low severity hold"
    evidence_status: "reproduced by the verifier"
human_verification:
  - test: "Decide which rule holds when a treeless clone that is not configured lacks the tree of its inferred workspace branch: D-39 (exit 6, partial_clone_trees_missing) or phase 4's D-16 (exit 3, not_configured, run wsx init)"
    expected: "Either D-16 is amended for this case and the comment on RepoModel::require follows, or require wraps the new error as it wraps manifest_unreadable"
    why_human: "bfe5314 changed the result from 3 to 6 without a decision on record. Both rules are the operator's, and neither names this case"
---

# Phase 13: Status and doctor Verification Report

**Phase Goal:** A person or an orchestrator can see a repo's whole wsx state and its repo-level problems without parsing prose
**Verified:** at `de0dfa3`; the code is that of `bfe5314`, because `de0dfa3` changes only two planning records
**Status:** human_needed
**Re-verification:** Yes, the fourth. Earlier reports: `human_needed`, 71/71, at `da20ac0`; `gaps_found`, 74/75, at `c8a1478`, for D-36; `passed`, 75/75, at `582aa54`; `passed`, 80/80, at `21ff06d`

The three success criteria hold, and so do D-33 to D-41. The follow-up fixes do what they claim, with one side effect that the operator has to judge: in a treeless clone that is not configured, a missing workspace tree now gives exit 6 where phase 4's D-16 gave exit 3. Five advisories are open; none of them blocks.

"Observed at `de0dfa3`" is this run, which judged the diff `140ecf2..de0dfa3` with the binary built from this checkout, Git 2.56.1 and scratch repositories, and with a binary of `140ecf2` as the control. "Observed at `21ff06d`" is the run before it. "Observed again" is from `7890d96`, "observed at `bdaaa76`" from the run after it, and plain "observed" from the first verification at `81e6e90`. This run took the follow-up fixes in full, and a short run each of SC1 to SC3 and D-33 to D-40. The other rows keep their earlier evidence. Their tests passed in the host log and the container log at `bfe5314`, 2103 passed and 27 skipped in each.

## Goal Achievement

### The follow-up fixes, `140ecf2..de0dfa3`

| Subject | Result | What the verifier saw at `de0dfa3` |
|---|---|---|
| Indented lines are commands (afd411d) | Holds | Doctor and `wsx install-hooks` with one and with three conflicting records, the origin holding `$(touch PWNED)`, backquotes and `;touch P4`, as a relative include, an absolute one and a global one, and with a backslash, a newline, a non-ASCII letter and a leading dash in the name. Every indented line was a command: `git config --file '<path>' --remove-section ...`, `wsx install-hooks` or `wsx doctor`. `grep '^  '` of the output pasted into `zsh -f -i` made no file, and stand-ins for git and wsx got the path as one argument, in bash too. Control: doctor of `140ecf2` made `PWNED` and `P3` the same way |
| `docs/guard.md` on the indent | Holds | "nothing else is indented", and each record and sentence starts with the program's name, as printed |
| Init's `--apply` command and `--base-ref` hint (75d25f4) | Holds | The two mutations that survived at `21ff06d`, each alone: `no_next_command_holds_an_unsafe_value` and `the_base_ref_hint_holds_no_unsafe_name` fail. `next_command`, the sibling, is covered in part, advisory 2 |
| The source test (75d25f4) | Holds | It names all three mutated places: an `if let ... else` in sync, and `to_string()` fallbacks in doctor and init. At `21ff06d` it named none of them |
| Workspace tree missing in a treeless clone (bfe5314) | Holds | After `git clone -n`, in a bare clone, and after a fetch moved the branch: check, status and doctor each exit 6 with `partial_clone_trees_missing`, no transfer in git's trace, object files unchanged. The printed command fetched the trees. Where the branch had only moved, that was the whole repair. In the other two `.wsx.conf` was missing next, and then the integration trees |
| Other manifest failures | Unchanged | Manifest missing, a directory, a symlink, or invalid: exit 4 with the same kinds as at `140ecf2`, and missing or invalid also in a treeless clone. Blob or root tree lost from a full clone, and the tip commit lost from a treeless one: exit 6, `manifest_unreadable` |
| `docs/status.md` on the missing blob | Accurate, configured | `manifest_unreadable`, no command, and the documented `git cat-file -p` line repaired it. In a repository that is not configured the same state is `not_configured`, exit 3 |
| Workspace branch names with `;`, `$(...)` and both quotes | Holds | Single-quoted in the command; pasted, no file was made. A non-ASCII name gets a sentence and no command |
| Not configured, workspace tree missing | **Changed, open** | See below |

**The open question.** A repository without `wsx.sourceBranch`, cloned with `--filter=tree:0 -n`, with `workspace/dev` as the one candidate and its tree missing:

| | `140ecf2` | `de0dfa3` |
|---|---|---|
| check, status, doctor, sync, new, rm | exit 3, `not_configured`, "Run wsx init" | exit 6, `partial_clone_trees_missing`, with the command |
| init | exit 6, `manifest_unreadable` | exit 6, `partial_clone_trees_missing` |
| pre-push | exit 0, `not_configured` | the same |

Phase 4's D-16 says that a manifest wsx cannot read on an inferred branch reads as "not configured, run `wsx init`". The comment on `RepoModel::require` (`src/model/mod.rs`) says it for an unreadable one, and `require` does not wrap the new error. D-39 asks for exit 6 from check, status and doctor when the shared tree read lacks an object, and says nothing about this read or this state. In favour of the new result: "Run wsx init" was no way out, because init failed too, and with only the integration trees missing the exit was 6 before as well. Against it: after the printed command the next run is back at exit 3, for the missing blob. 13-REVIEW-DISPOSITION.md says that the case was not run, and no test has it.

**Mutations of this run**, in a clone in the scratch directory; the control passed, 160 tests. Beside those above: `next_command` with the display-quoted flag value passed 2078 tests; doctor's record lines indented again failed the property and `the_printed_steps_resolve_a_hook_conflict`; the new branch in `src/model/mod.rs` disabled failed `a_treeless_clone_without_the_workspace_tree_is_refused_the_same_way`.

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
| T-13-29 | Accurate and mitigated, read again at `de0dfa3`. The row now gives the residual: the whole output pasted into zsh, sentences included, still runs, and D-40 accepts it. Seen again |
| T-13-30 | Validly accepted by D-40, read again at `de0dfa3`. As the row says, without a file `remote` sh and zsh stop and write nothing, and with one `git remote set-head` runs without arguments and its output goes to `--auto`. The row says "a new file"; an existing one is emptied too, advisory 5 |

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

SC rows are the roadmap's success criteria. The others are plan truths, numbered plan.item, shortened, and read with the amendments D-23 to D-41. The D rows are the operator decisions.

| # | Truth | Status | Evidence |
|---|---|---|---|
| SC1 | `wsx status` shows the resolved branches and remotes, ahead/behind, the divergence result, and each worktree with its branch and whether it was cut and landed, from `refs/wsx/` records | ✓ VERIFIED | Observed again in this repository: 1805 ahead and 0 behind, equal to `git rev-list --left-right --count`; 43 problems, equal to `wsx check`. In a scratch repository: a recorded branch went from not landed to `landed (content)` after an upstream squash, and the counts went to 2 and 1 as git's did. A cut to `zz/unrelated` was shown as a cut; `feature/three-pr`, with no cut record, was not. At `21ff06d` in a scratch repository: counts 3 and 0, then 3 and 1 after an upstream squash, as git counts; the branch went to `landed (content)`. The cut display was not repeated. At `de0dfa3`: 5 and 0, then 5 and 1 after an upstream squash, and `landed (content)`. |
| SC2 | `wsx doctor` reports missing hooks, non-executable hook files, an unfetched base ref and undeclared divergence; the two Git diagnoses are separate, with full version and requirement; a healthy repo reports nothing; no GSD or agent config is read | ✓ VERIFIED | Observed again: missing hooks, a 100644 hook file, an undeclared path and an unfetched base ref were each reported with exit 1, and each went away when its cause was fixed. Stand-ins for Git: 2.53.0 gives two requirements, 2.54.1.vendor.3 one (suffix kept). From the first run: 2.55.0 and 2.100.0 give none. Healthy: only the verdict line, exit 0, empty `problems` and `skipped`. Stdout was the same with unreadable, malformed `.planning`, `.claude`, `.codex` and `AGENTS.md` present. Observed again at `21ff06d`: missing hooks, a 100644 hook file, an undeclared path, a missing base ref, and a stand-in Git 2.53.0 with two requirements; the same five again at `de0dfa3`. |
| SC3 | Both `--json` outputs pass the command contract test | ✓ VERIFIED | Run by the verifier at `7890d96`, and the first two again at `bdaaa76`, each 1 passed: `contract::every_command_output_matches_its_schema`, `contract::schema_files_match_their_pins`, `contract::every_command_prints_one_json_object`. Both commands have cases in both every-command matches. At `21ff06d` the three tests passed again, and every status and doctor output of 20 runs, errors included, validated against `docs/json` with a separate validator. At `de0dfa3` the three passed again, and so did the validation of each status, doctor and check output tried, the new refusal included. |
| 01.1 | Branches, remotes, tips and `configured` as resolved | ✓ VERIFIED | Observed, with a separate push remote too; `status_reports_the_resolved_model` |
| 01.2 | Counts equal git's, read by git | ✓ VERIFIED | Observed twice; `status_reports_the_resolved_model` |
| 01.3 | One evaluation on one model per run | ✓ VERIFIED | `check::run_on` in `src/status/mod.rs`; `status_and_doctor_resolve_the_model_once` |
| 01.4 | Exit 0 with divergence; resolve failures keep class and kind | ? UNCERTAIN | Observed: status 0, check 1; a bad `wsx.baseRef` gives exit 4 `not_a_branch_name` from check, status and doctor. One failure changed class at `bfe5314`, from 3 to 6, in a treeless clone that is not configured. Whether D-39 allows it is the operator's to say |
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
| 11.6 | Full suite green on host and in the container | ✓ VERIFIED | Logs at `576f85b`: 2100 passed, 27 skipped, once on the host and once in the container, each ending `all OK`; `deps` OK. Not rerun by the verifier |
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
| D-33 | Doctor reports an event Git has turned off, exit 1; the installer neither reports nor changes the key | ✓ VERIFIED | Observed again; `doctor_reports_a_hook_event_git_turned_off`, `event_values_are_judged_as_git_judges_them`, `an_event_that_is_off_is_never_healthy` (property), run by the verifier |
| D-34 | An unconfigured repository keeps exit 0 and is not called healthy | ✓ VERIFIED | Observed again; `the_outputs_follow_the_report` (property), run by the verifier |
| D-35 | With a step by hand, only that step and `wsx doctor` are printed | ✓ VERIFIED | Observed again, by pasting; `steps_by_hand_come_alone_and_no_step_twice` (property), run by the verifier |
| D-36 | No suggested command holds a name git would read as an option (#140) | ✓ VERIFIED | Observed at `bdaaa76`, table above; `unmerged_integration_prints_no_raw_remote_in_a_command` (pastes init's lines), `no_caller_falls_back_from_a_shell_word`, `no_printed_command_holds_an_unsafe_name` (property, in init, model and sync), `no_suggested_command_names_a_remote_like_an_option`, run by the verifier |
| D-37 | In a bare repository doctor's event read sees a value given for one command, with a null `fix`, and makes the claim only from the 2.55 floor | ✓ VERIFIED | Observed at `21ff06d`; `doctor_reads_a_one_command_event_value_in_a_bare_repository`, `a_bare_repository_reads_a_one_command_event_value`, `an_event_is_called_off_only_from_the_floor`, run by the verifier. Git's own documentation of the key was not checked |
| D-38 | A step by hand is a sentence outside the block, never a `#` line, and no line meant for pasting holds a display-quoted name | ✓ VERIFIED | Observed at `21ff06d` by pasting into zsh; `no_line_is_a_comment_and_the_block_holds_only_commands` (property), `hook_conflict_steps_by_hand_come_first`, run by the verifier again at `de0dfa3`, where every indented line is a safe command |
| D-39 | A partial clone without the trees is refused with its own kind, exit 6, the cause and one git command; wsx fetches nothing (#142) | ✓ VERIFIED | Observed at `21ff06d`; `a_treeless_clone_is_refused_with_the_command_that_fetches_the_trees`, run by the verifier. At `de0dfa3` also for the workspace tip's tree; `a_treeless_clone_without_the_workspace_tree_is_refused_the_same_way` |
| D-40 | The docs of init, guard, sync and status state one paste contract (#143) | ✓ VERIFIED | The four paragraphs have one checksum |
| D-41 | The source test covers the fallback shapes in use, the output check finds a display-quoted name, each report has a dash-led test, and the security register has the new rows | ✓ VERIFIED | Mutations above; `no_caller_falls_back_from_a_shell_word`, `a_display_quoted_name_in_a_command_is_found` and the two new properties, run by the verifier. More shapes and both init sites are covered since `75d25f4`. See advisories 2 and 4 |

**Score:** 79/80 truths verified (0 present, behavior-unverified; 01.4 waits for the operator)

### Advisory (New Scope)

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | Pasting the whole output of doctor or `wsx install-hooks` into zsh runs shell syntax in a hostile origin | security | Accepted and documented by D-40 (issue #143). The indented lines alone are safe |
| 2 | `next_command` (`src/init/mod.rs:1280`) with a flag value that has no shell form and a path that has one is not tested. With `shell_path(value)?` replaced by the display-quoted value, 2078 tests passed (all but the 25 gate-script ones), and init printed `next: wsx init --workspace "caf\303\251$(touch${IFS}PWNED)" ... --only mine/a` | security | The shipped code gives `next` null there. `no_next_command_holds_an_unsafe_value` (1321) uses one name for the flags and the path, so the path's refusal hides it. A second name resolves it |
| 3 | `wsx init` and `wsx cut` print the treeless command as `\tgit ls-tree ...`, with a backslash and a `t`. Pasted: `tgit: command not found` | other | `safe_diagnostic` (`src/cut/report.rs:26`) escapes the tab, for git errors only (`src/cli/mod.rs:781`, `957`). Since `bfe5314` both commands reach this message. check, status, doctor, sync, new, rm, update and land print a real tab |
| 4 | The source test does not see a command pushed in pieces from a name that never went through `shell_word` | other | Stated in its comment and in 13-REVIEW-DISPOSITION.md. No such shape is known in `src` |
| 5 | `13-SECURITY.md:58` says that output goes into "a new file `--auto`"; an existing `--auto` is emptied as well | other | Wording. The acceptance stands |

Of the six advisories at `21ff06d`, those on `docs/guard.md`, on the workspace tree and on the two init places are resolved. The one on the source test is narrowed to number 4, and the one on T-13-30 to number 5. The one on whole-output paste is number 1.

The two advisories resolved in `582aa54`, on the comment of `prose_word` and on the placeholder in `docs/status.md`, stay resolved. The third of that report, issue #143, is now advisory 1.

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
| 13-09 | Doctor never repairs, writes, locks, fetches or prompts | Holds. Snapshot unchanged |
| 13-10 | Doctor never prints a hook record's value | Holds. Both outputs checked |
| 13-10 | Doctor never runs the fetch it recommends | Holds. The ref was still missing after doctor ran |
| 13-11 | The documentation describes nothing the binary lacks | Holds for what was compared with real output |
| 13-12 | Output that is no pair of counts is never read as one | Holds by property test |
| 13-13 | A run with a skipped check never reads as healthy | Holds. Verdict, exit code and JSON observed |

### Required Artifacts and Key Links

`verify.artifacts` and `verify.key-links` exited 0 for all 13 plans: every artifact exists with its expected content (24 of 24) and every link is wired (27 of 27). Status and doctor are reached from the dispatcher in `src/cli/mod.rs`.

### Data-Flow Trace (Level 4)

| Output | Source | Status |
|---|---|---|
| status branches, remotes, tips | `model::resolve` | ✓ FLOWING |
| status counts | `count_ahead_behind`, a git child | ✓ FLOWING |
| status worktrees, cuts, landed | `worktree_list`, `record::read_all`, `landed::check_sharing` | ✓ FLOWING |
| status and doctor `problems` | `check::run_on` | ✓ FLOWING |
| doctor `git`, `registration` | `Git::version`, `Git::classify_hooks` | ✓ FLOWING |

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
| At `21ff06d`: D-37 in a bare repository, D-38 pasted into zsh, D-39 in a treeless clone | As in the tables above | ✓ PASS |

Probes: none declared and none under `scripts/`.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|---|---|---|---|
| STAT-01 | 13-01, 04 to 12 | ✓ SATISFIED | SC1, SC3 |
| STAT-02 | 13-02, 03, 09 to 13 | ✓ SATISFIED | SC2, SC3, D-33 to D-41 |

REQUIREMENTS.md maps only these two IDs to Phase 13, and plans claim both. None is orphaned.

### Decision Coverage

28 of 41 decisions were found by the gate. It misses D-29 to D-41, which were written after the plans. D-33 to D-41 are in the code and documents, as above. D-29 to D-32 are in the code: lazy fetching off and `missing_objects` (observed), rebase and bisect markers, exact-ref reads, and the order of the hook steps.

### Test Quality Audit

| Tests | Requirement | Skipped | Circular | Assertion level | Verdict |
|---|---|---|---|---|---|
| `contract::status_*`, `status::tests::*` | STAT-01 | 0 | No: compared with git and with `wsx rm` | Behavioral | Adequate |
| `contract::doctor_*`, `doctor::tests::*`, `doctor_separates_the_git_diagnoses` | STAT-02 | 0 | No: compared with `wsx check` and fixed versions | Behavioral | Adequate |

The ignored tests in `src` are child halves that other tests run again. No requirement depends on one alone.

### Anti-Patterns Found

No `TBD`, `FIXME`, `XXX`, `TODO` or `HACK` in the files the phase changed, nor in the files changed since `921d3db`, as of `21ff06d`; the diff since adds none. `Cargo.toml` and `Cargo.lock` are unchanged.

| Where | Finding | Severity |
|---|---|---|
| `src/init/mod.rs:1321` | The property misses one combination (advisory 2) | ⚠️ Warning |
| `src/cut/report.rs:26` | Escapes the tab in front of a command (advisory 3) | ⚠️ Warning |

### Not checked

- A real Git 2.54, any Git other than 2.56.1 in this run, and a real git timeout inside the landed check. The operator accepted the first and last.
- Git's documentation of `hook.<event>.enabled` for 2.54 and 2.55, which D-37 cites.
- `wsx check` against a pre-phase binary.
- A real commit or push with an event off. The verifier used `git hook list`.
- zsh older or newer than 5.9.2, zsh with a user's own configuration, and fish.
- macOS: the usual host was unreachable, so every run was on Linux.
- This repository's own status and doctor output at `21ff06d` or `de0dfa3`; the binary ran only in scratch repositories.
- Known limit, seen again: in a bare repository doctor says healthy when a hook record (`hook.wsx-pre-*`) is turned off for one command, though git skips that hook. `docs/status.md` and `13-SECURITY.md` state it.
- The full gate at `bfe5314` was read from its logs, not run again. Mutations left out the 25 gate-script tests.
- D-37 through `git -c` and the environment log of its scrubbing were not repeated at `de0dfa3`; that code did not change.
- CI has not run on this commit, as 13-REVIEW-DISPOSITION.md also says.

### Human Verification Required

**1. Not configured, treeless, workspace tree missing: exit 6 or exit 3?**

- **Test:** Read "The open question" above and choose. The state: `git clone -n --filter=tree:0`, a local `workspace/dev`, no `wsx.*` keys, then `wsx check`.
- **Expected:** Either keep exit 6, amend D-16 for this case and correct the comment on `RepoModel::require`; or let `require` wrap the new error, so that it is exit 3 again. The verifier would keep exit 6, because it names a command that helps where "Run wsx init" did not. Either way a test should hold the choice.
- **Why human:** Both rules are operator decisions, and neither names this case.

The operator settled the four items of the first report on 2026-12-25:

1. WR-01: decided as D-33, verified above.
2. WR-02: decided as D-34, verified above.
3. The check with a real old Git: confirmed by the operator.
4. The 16 prohibitions: confirmed by the operator.

### Gaps Summary

No gaps. The follow-up fixes resolve what they set out to, and one question is left for the operator: the exit code of a treeless clone that is not configured (01.4). The push guard is not affected. Advisory 3 is a small defect that `bfe5314` brought to init and cut, and advisory 2 a missing test case; the names in every printed command stay safely quoted.

---

_Verified: 2026-12-25T22:19:59Z_
_Verifier: Claude (gsd-verifier)_
