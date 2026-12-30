# Phase 13: Status and doctor - Context

**Gathered:** 2026-12-24
**Status:** Ready for planning
**Mode:** `--auto`. Every decision below was selected by Claude, not by the operator, and can be challenged at plan review.

<domain>
## Phase Boundary

Two read-only commands. `wsx status` shows a repository's resolved wsx state: branches, remotes,
ahead/behind, the divergence result, and every worktree with its cut and landed state (STAT-01).
`wsx doctor` diagnoses repository-level problems: hook registration, hook file modes, an unfetched
base ref, undeclared divergence and Git compatibility (STAT-02). Both take `--json` under the IF-01
contract. Neither writes, fetches, prompts, repairs, or reads GSD, devflow or agent files.

</domain>

<decisions>
## Implementation Decisions

### Status: what it reports
- **D-01:** `status` resolves the model as `wsx check` does (05 D-04): a configured repo, or an
  unconfigured one with exactly one candidate workspace branch, reported as `configured: false`.
  Otherwise it exits with the existing class and kind. The model is resolved before any other repo read.
- **D-02:** The divergence result and staleness come from `check::run`, never a second evaluation. JSON
  carries the same problem objects as `check`; the human report gives the count and points to
  `wsx check`.
- **D-03:** Ahead/behind compares the workspace tip with the integration tip as last fetched, counted by
  the `git` binary, not gix `ahead_behind`. gix ignores grafts and the shallow file where git honours
  them (STATE obligation from 04 D-32, which leaves refuse-or-use-git to the calling phase; 07 D-14 chose
  git for ancestry). Status therefore works in a shallow or grafted repo and matches git's own answer.
  The gix helpers marked "first caller in phase 13" are removed if nothing else calls them.
- **D-04:** `status` exits 0 whenever it could report, divergence included. `check` and `doctor` are the
  commands whose exit code judges the repo. — **Reversibility:** costly — an orchestrator will branch on
  this exit code once IF-01 is released.

### Status: worktrees, cut and landed
- **D-05:** Every worktree git lists is shown, the main one and detached, locked and prunable ones
  included. A prunable worktree is reported as such and does not fail the run.
- **D-06:** Whether wsx made a branch is read from `refs/wsx/new/<branch>` only. A branch with no record
  is shown as unrecorded with landed state null (not judged), never guessed from its name.
- **D-07:** "Landed" means what `wsx rm` means: the branch's own non-personal changes are on the
  integration ref, judged by `worktree::landed::check` with the record as the fork. The method name
  (`no_changes`, `content`, `squash`, `commits`, `merge`) is reported, so a new branch with no work reads
  as "no changes" and not as landed work. Whether the workspace tip contains the branch (what `wsx land`
  does) is a separate `merged` field, because "landed" alone is easily read as that.
- **D-08:** "Cut" is found by reading the records under `refs/wsx/cut/` and matching their recorded
  `source`, never a `-pr` name. Each match gives the PR branch and whether the source has moved since the
  recorded source tip. A source may have several cuts, all listed. A worktree holding a PR branch wsx cut
  shows its source instead.
- **D-09:** A cut record that cannot be read fails the run with the existing `cut_record_invalid` (exit 5),
  as the commit guard does. Reporting the branch as "not cut" would be false.

### Doctor: which findings are problems
- **D-10:** Doctor collects every problem in one run, in a fixed order: Git compatibility, hook
  registration, base ref, then divergence in `check`'s order. Exit 0 with none, 1 with any.
- **D-11:** Divergence is every problem `wsx check` reports, same kinds and same judgement, so a clean
  `doctor` implies a clean `check`. This includes stale declarations, which STAT-02 does not name.
- **D-12:** Non-executable hook files are DIV-03's finding (`hook_not_executable`): the mode committed at the
  workspace tip, under a tracked `core.hooksPath`. Doctor adds no on-disk rule. A hooks path that check
  cannot judge is noted in JSON and is not a problem.
- **D-13:** Hook registration reuses `install-hooks`' classification of the four `hook.wsx-*` records.
  Absent is a missing-hooks problem whose fix is `wsx install-hooks`. Partial, repeated, customized or
  foreign-origin records are a separate conflict problem naming each key, scope and origin, never its
  value. Doctor's read takes no config lock and creates no file.
- **D-14:** An integration ref that does not exist locally (`Error::is_missing_integration`) is a problem
  naming the ref tried and the fetch command, not an exit-4 failure. An old but present ref is never a
  problem: 05 D-13 sets no staleness threshold.
- **D-15:** Every other error that stops the model (invalid manifest, bad key, no workspace branch, a
  refused repository) keeps its existing exit code and `error.kind`. Doctor adds no second classification.
- **D-16:** A check that could not run because of another problem is reported as skipped with the reason,
  in both outputs. A run with skipped checks never reads as healthy.
- **D-17:** A healthy repo has no problem lines and an empty `problems` list. The one-line verdict every
  command prints stays; "reports nothing" in the roadmap is read as no findings, not empty stdout.

### Doctor: Git compatibility
- **D-18:** Two separate diagnoses: the Git 2.55 runtime floor, which affects every Git-backed command, and
  the Git 2.54 config-hook capability, which affects `install-hooks`. Git 2.54 yields only the first, 2.53
  yields both, 2.55 or later yields neither. Each carries the full detected version, vendor suffix
  included, the required version and the commands affected.
- **D-19:** The requirements live in one table next to `MIN_GIT_VERSION`, used by both the spawn refusal and
  doctor, so the two cannot disagree and a later per-command minimum is one more row.
- **D-20:** Below the floor, doctor runs only `git --version`, keeping 10.1's rule that an unsupported Git
  runs nothing else. It reports the compatibility problems with exit 1 and the remaining checks as
  skipped. `status` keeps the ordinary `git_too_old` refusal (exit 6). A version that cannot be parsed
  is reported as found and fails both requirements.

### Output and contract
- **D-21:** `status` prints its human report on stdout, since the report is the result; with `--json` it goes
  to stderr as for other commands. This follows 05 D-08 and needs `docs/json/README.md`'s "the verdict
  line goes to stdout and nothing else does" amended. `doctor` keeps the usual split: findings on stderr,
  verdict on stdout.
- **D-22:** Both join the `COMMANDS` table at schema version 1 with pinned schemas
  (`docs/json/status.v1.schema.json`, `docs/json/doctor.v1.schema.json`), rows in `docs/exit-codes.md` and
  a user document. Field names are the planner's, within these semantics. — **Reversibility:** costly —
  after the first release any field change needs a new schema version.

### Amended after research (2026-12-24)
Selected by Claude under `--auto` from `13-RESEARCH.md`'s measurements. Where one differs from a decision
above, this one governs.

- **D-23:** [auto] (Amends D-02.) The model is resolved once per run. `check::run` is split so its evaluation
  takes that model, and status and doctor use the same evaluation. Reason: resolving twice could describe
  two different tips in one report.
- **D-24:** [auto] (Amends D-03 and D-07.) `status` exits 0 in a shallow repository. The ahead/behind count is
  given as git counts it, with a marker saying the history is shallow, and `landed` and `merged` are null with
  the reason; the landed check is not run. A grafted repository carries the same kind of marker. Reason: in a
  depth-1 clone the landed check exits 6, and git's count there differs from the full history's.
- **D-25:** [auto] (Amends D-05.) A worktree whose directory is missing is reported as missing apart from
  git's `prunable` flag, because git never marks a locked worktree prunable.
- **D-26:** [auto] (Extends D-09.) Broken cut records are also looked for among the loose ref files, since
  `git for-each-ref` leaves corrupt and dangling refs out. Each one is `cut_record_invalid`, exit 5.
- **D-27:** [auto] (Amends D-08.) A branch can be both a recorded PR branch and the source of another cut. Both
  facts are reported, not one in place of the other. A record whose PR branch is gone is listed and marked.
- **D-28:** [auto] (Amends D-06 and D-07.) `merged` is null wherever `landed` is null, so the pair is judged
  together. A landed check that times out marks that branch as not judged, with the reason; any other error
  still fails the run.

### Amended after code review (2026-12-25)
Selected by Claude under `--auto` from `13-REVIEW.md`. These govern over the decisions above.

- **D-29:** [auto] (Amends D-28.) Status and doctor run every git child with lazy fetching off. A branch whose
  landed state needs objects a partial clone does not hold is marked not judged, with its own reason
  `missing_objects`; the run still exits 0. Reason: status fetched from the remote in a `blob:none` clone (CR-01).
  `wsx rm` is unchanged.
- **D-30:** [auto] (Amends D-05 and D-25.) A worktree in the middle of a rebase names the branch being rebased, as
  `wsx rm` does, with a marker. A worktree directory wsx may not read is reported as unknown, not as missing, and
  does not fail the run. Reason: WR-07, WR-08.
- **D-31:** [auto] (Extends D-09.) A branch that a worktree or cut record names and git's listing omits is asked for
  by its exact ref. Only a confirmed absence reads as unborn or gone. Reason: WR-05.
- **D-32:** [auto] (Refines D-29 and D-30, from the re-review of the fixes.) `missing_objects` says that the clone does
  not hold objects the check needs, and that this can be a partial clone or damage; it never promises that a fetch
  helps. A worktree in the middle of a bisect names its branch, as one in a rebase does. Printed hook advice never
  removes a working registration before every step the reader must do by hand. In a treeless clone (`tree:0`) status,
  doctor and check may still exit 6; that is documented, not changed.
- **D-33:** (Operator, 2026-12-25; extends D-10 and D-13.) Doctor reports a Git event that is turned off
  (`hook.pre-commit.enabled` or `hook.pre-push.enabled` false in effect) as a problem, exit 1, because wsx's hook
  for it does not run. `wsx install-hooks` still neither reports nor changes these keys.
- **D-34:** (Operator, 2026-12-25.) An unconfigured repository is not a doctor problem and keeps exit 0, but the
  verdict line no longer says "healthy": it says no problems were found and that the repository is not configured.
- **D-35:** (Operator, 2026-12-25; refines D-32.) When resolving a hook conflict needs a step by hand, doctor and the
  installer print only that step and to run `wsx doctor` again. No removal command follows it.
- **D-36:** (Operator, 2026-12-25.) Issue #140 is fixed in this phase: no suggested command holds a name git would
  read as an option.
- **D-37:** (Operator, 2026-12-25; completes D-33.) Doctor's read of the two event keys sees what git itself would
  see where doctor runs, in a bare repository too: a value given for one command through git's environment
  (`GIT_CONFIG_COUNT`, `GIT_CONFIG_PARAMETERS`) counts there as it already does in a worktree. The fix field stays
  null for such a value. Git's docs name `hook.<event>.enabled` from 2.55.0 and not in 2.54.0, so doctor makes the
  claim only at or above the 2.55 floor.
- **D-38:** (Operator, 2026-12-25; refines D-35.) A step to do by hand is printed as a plain sentence outside the
  block of commands, never as a `#` line: interactive zsh runs such a line. No line meant for pasting holds a name
  in display quoting.
- **D-39:** (Operator, 2026-12-25; issue #142.) When the shared tree read fails because a partial clone lacks the
  object, check, status and doctor refuse with an error kind of their own, exit 6, that names the cause and the one
  git command that fetches the trees. wsx still fetches nothing itself (D-29).
- **D-40:** (Operator, 2026-12-25; issue #143.) The docs of init, guard, sync and status state one contract: only
  command lines are for pasting, sentences are not, and a command with a `<placeholder>` is to be filled in first.
- **D-41:** (Operator, 2026-12-25.) The tests of D-36 are strengthened: the source test covers every fallback shape
  in use, the output check catches a display-quoted name in a command, and each report that prints a command has a
  test with a dash-led name. 13-SECURITY.md gains rows for the disabled-event check, the bare-repository read, the
  by-hand step and placeholder commands.
- **D-42:** (Operator, 2026-12-27; amends Phase 4's D-16, extends D-39.) In a treeless clone that is not configured,
  a missing tree of the inferred workspace branch keeps exit 6 with `partial_clone_trees_missing`; `pre-push` keeps
  exit 0. A test pins both, and what follows the printed command: exit 3 without a manifest, the inferred model with one.
- **D-43:** (Operator, 2026-12-28; extends D-33; issue #144.) Doctor reports `WSX_SKIP=1` in its own environment as a
  problem, exit 1: every push from there skips the guard. Only the value `1` counts, as for `wsx pre-push`.
- **D-44:** [auto] (Issue #144, ER-01, ER-02, ER-11.) The landed check's re-merge runs no program the user configured
  and writes nothing in the repository, and a git child that reports it could not do its work is a failure even when
  it exits 0. This holds for every command that uses the check, `wsx rm` included. Reason: a read-only command must
  be one, and an empty answer from a failed read says "landed"; the change can only refuse more.
- **D-45:** (Operator, 2026-12-28.) The external review's findings are fixed in this phase as far as they hold up,
  with the two older ones of issue #145. One that does not hold up is recorded with the evidence, not changed.
- **D-46:** [auto] (Keeps D-29's last sentence, refines D-44.) In a partial clone `wsx rm` may let git fetch missing
  objects for its landed check, as before; its re-merge gets them the same way, in the repository and before the scratch
  run. The docs say that rm fetches no refs. Reason: with fetching off, rm would fail in most `blob:none` clones.
- **D-47:** [auto] (Refines D-44.) A submodule both sides of a merge moved counts as changed in that merge, so the branch
  can read as not landed and `--force` is needed. Documented, not changed. Reason: it only refuses more, and git's own
  answer depends on what is checked out in the submodule.
- **D-48:** [auto] (Refines D-44, corrects D-47.) A path that both parents of a merge changed against a merge base, to
  different content, counts as changed in that merge when it is a submodule or when any driver but git's text or union
  merge applies to it, by a rule of wsx's own and not by what the re-merge prints. A path both sides removed or renamed
  counts under its old name. Reason: TR-01 and TR-02 got past the stand-in driver; the rule can only refuse more.
- **D-49:** (Operator, 2026-12-28; extends D-16 as amended by D-22; issue #146.) The landed check's commits step needs, for
  each commit of the branch, an integration commit of its own with the same patch, and a commit the branch holds itself
  vouches for none. The squash step follows the same rule for the branch's combined change (VR-01, WR-01). Where in its file a change was made is still not compared: the same edit in an alike place reads as
  landed, which docs/worktree.md states. Closing that is issue #148, to be decided at or after the release gate.
- **D-49 follow-up** (Operator, 2026-12-28, #146): require a distinct integration copy of the combined patch every
  time the branch reaches its final shared content. This can conservatively refuse a branch after a later integration
  edit. Accept WR-02 as a documented limit of the individual-commit check. Reopen the landed check in this phase
  only for demonstrated work loss or a false landed verdict in an ordinary workflow. Revisit #148 at the release gate.
- **D-50:** (Operator, 2026-12-28; issue #147.) Every `diff-tree` read of the landed check overrides
  `submodule.<name>.ignore`, so no setting hides a submodule's change from it.
- **D-51:** [auto] (Issue #144, FR-02, FR-04 to FR-06.) For a deleted worktree init names `git worktree remove`, not
  `prune`, and a worktree without its `.git` file has advice of its own. A binary file or symlink kept from the first
  parent (FR-04) and exported `GIT_DIR` or `GIT_WORK_TREE` around the pasted merge (FR-05) are documented, not changed.
  Reason: FR-04 loses no unlanded change, and a pasted command cannot undo what the shell exports without getting long.
- **Accepted by the operator, 2026-12-27:** the second step of a `clone -n` or bare treeless clone (the missing
  `.wsx.conf` blob) is left to #142; pasting the whole output into zsh and a hook record given for one command in a
  bare repository stay as documented; a run against Git 2.55.0 moves to Phase 14.
- **Accepted by the operator, 2026-12-25:** the old-Git check and the 16 prohibitions of 13-VERIFICATION.md are
  confirmed. A real Git 2.54 and a real git timeout stay untested. The measurement of odd ref entries is dropped. The
  treeless-clone limit is tracked in an issue.

### Claude's Discretion
- Module layout, field names, human wording and column layout.
- How the read-only hook classification is exposed from `src/git/config.rs`.
- Which rules get property tests. At least: the version-to-diagnosis rule (monotonic in the version, and
  consistent with the spawn refusal), and matching cut records to branches by recorded source.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Scope and requirements
- `.planning/ROADMAP.md` — Phase 13 goal and success criteria
- `.planning/REQUIREMENTS.md` — STAT-01, STAT-02; also CONF-02, CONF-07, WTREE-05, DIV-01..04, HOOK-01, HOOK-03, IF-01, IF-02 and the 2026-11-15 Boundary amendment
- `.planning/STATE.md` — Blockers/Concerns: model resolved first, gix against grafts and shallow history

### Earlier decisions this phase builds on
- `.planning/phases/05-divergence-check-and-command-contract/05-CONTEXT.md` — D-04, D-06..D-15: unconfigured repos, exit codes, JSON, staleness, IF-02
- `.planning/phases/08-worktree-lifecycle/08-CONTEXT.md` — D-04..D-06, D-14..D-16, D-22, D-30: branch records and the landed check
- `.planning/phases/09-pr-cut-replay/09-CONTEXT.md` — cut record layout and stale records (D-24)
- `.planning/phases/10.1-git-compatibility-by-command/10.1-CONTEXT.md` — D-04, D-05: version diagnostics and the 2.54 capability
- `.planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md` — D-02, D-03: registration ownership
- `.planning/phases/04-repo-model/04-CONTEXT.md` — D-32: gix graft and shallow divergence

### Contracts and user docs to extend
- `docs/json/README.md` — envelope, stdout and stderr rule, versioning
- `docs/exit-codes.md` — classes and kinds
- `docs/worktree.md` — landed check and the branch record
- `docs/cut.md` — cut records
- `docs/guard.md` — hook registration, PATH requirement, Git version text
- `README.md` — Rust runtime requirements; its Commands table describes the frozen Python tool

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src/check/mod.rs` `run` and `src/check/report.rs` `problem_json`, `problem_line`, `hooks_json`: divergence, hook modes and staleness, already rendered
- `src/worktree/landed.rs` `check`: landed verdict; `pub(crate)` in a private module, so it needs exposing
- `src/git/worktrees.rs` `worktree_list`: path, branch, prunable, locked
- `src/cut/record.rs` `parse`: cut records; the fields are `pub(super)`
- `src/git/config.rs` `HOOK_RECORDS`, `classify_registration`: today reached only through `register_hooks`, which takes the config lock
- `src/git/spawn.rs` `MIN_GIT_VERSION`, `parse_git_version`, `reported_version`: the version check is private and refuses before any other child
- `src/model/mod.rs` `is_missing_integration`, `NEW_RECORD_PREFIX`, `CUT_RECORD_PREFIX`

### Established Patterns
- One module per command with `run` returning a report, plus a `report` file giving `Human` and JSON fields
- `src/exit.rs` maps every error variant with an exhaustive match
- Printed fix commands quote names with `shell_word`; displayed names use `c_quote`
- Commands missing from the oracle use `rust_only` harness scenarios with a failing control
- Version refusals are tested with a fake `git` answering `--version`

### Integration Points
- `src/cli/commands.rs` `COMMANDS` and the dispatcher in `src/cli/mod.rs`
- `SCHEMA_PINS` in `tests/harness/contract.rs`
- `tests/if02_scan.rs` and `tests/harness/if02_runtime.rs`, which must cover the new commands

</code_context>

<specifics>
## Specific Ideas

- Fixtures must separate the two Git diagnoses: 2.54 (floor only), 2.53 (both) and 2.55 (neither), one with
  a vendor suffix.
- Name-independence needs controls: a branch named like a PR branch with no cut record is not shown as cut,
  and a cut whose PR branch has an unrelated name is.

</specifics>

<deferred>
## Deferred Ideas

- Doctor checking that `wsx` resolves on the PATH Git hooks run with (11 D-03 documents the requirement)
- Doctor judging on-disk modes in `.git/hooks` or an absolute `core.hooksPath`
- Uncommitted changes per worktree in `status`
- A repair mode for doctor
- Agent-hook diagnosis, pending the 2026-11-15 amendment's scope

### Reviewed Todos (not folded)
- Re-verify Phases 1-3 and 03.1 before milestone audit: score 0.2, below the 0.4 fold threshold; milestone audit work

</deferred>

---

*Phase: 13-Status and doctor*
*Context gathered: 2026-12-24*
