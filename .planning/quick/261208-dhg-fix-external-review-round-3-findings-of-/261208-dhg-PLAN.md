---
phase: quick-261208-dhg
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - src/git/spawn.rs
  - src/sync/mod.rs
  - src/git/mod.rs
  - src/git/merge.rs
  - src/model/mod.rs
  - docs/sync.md
autonomous: true
requirements: [GH-37, GH-38, GH-39, GH-40, GH-41]

must_haves:
  truths:
    - "GH-37: every git child sync::run spawns, model::resolve's and the abort in another worktree included, has GIT_NO_REPLACE_OBJECTS=1 in its environment, set by one Git adapter applied once at the top of sync::run"
    - "GH-37: a commit replace ref of the workspace tip written during the fetch leaves no staged file after the abort of a conflict in another worktree; a blob replace ref of the recorded commit still refuses integration_rewritten; a blob replace ref of the fetched tip still fast-forwards"
    - "GH-37: a replace ref present before the run is still refused by model::resolve (refuse_replace_refs reads the stores and the process environment, not the helper's snapshot)"
    - "GH-38: in another worktree, a failed pending_operation read is merge_not_aborted only when own is true; when own is false (untracked exit 2, a cherry-pick beside, a refused start) it is worktree_state_unreadable naming the worktree"
    - "GH-39: a workspace branch that is a symbolic-ref cycle (self or two refs) is symbolic_ref, exit 5, Repoint advice; a symbolic workspace branch is symbolic_ref even when wsx.baseRef names a missing branch, configured or inferred"
    - "GH-40: with sub/ an untracked nested repository, sub/dir a dangling symlink the outer repository ignores, and a merge adding sub/dir/f and block, untracked_overwrites reports exactly [block]"
    - "GH-41: the own-path timing test fails with the intended assertion when its injection moves to the first git-dir read"
    - "scripts/check.sh all exits 0 and docs/sync.md states each changed behaviour"
  artifacts:
    - path: src/git/spawn.rs
      provides: "Git::with_replace_objects_off, setting GIT_NO_REPLACE_OBJECTS=1 on every child after the local-env scrub"
    - path: src/sync/mod.rs
      provides: "adapter applied at sync::run entry; symbolic check before every resolve error; failed_merge mapping keyed on own; the new tests"
    - path: src/git/merge.rs
      provides: "symbolic_target with --no-recurse; untracked_overwrites that skips a blocker the outer repository ignores"
    - path: src/model/mod.rs
      provides: "model::workspace_branch: the configured or single inferred workspace branch"
    - path: src/git/mod.rs
      provides: "WorktreeStateUnreadable Display that holds for every not-own case"
    - path: docs/sync.md
      provides: "Replace refs limit, symbolic_ref, worktree_state_unreadable and untracked rows matching the code"
  key_links:
    - from: src/sync/mod.rs
      to: src/git/spawn.rs
      via: "sync::run shadows its git with git.with_replace_objects_off() before model::resolve"
    - from: src/sync/mod.rs
      to: src/model/mod.rs
      via: "the resolve-error arm names the workspace branch through workspace_branch_of or model::workspace_branch"
    - from: src/git/merge.rs
      to: src/sync/mod.rs
      via: "failed_merge calls untracked_overwrites; refuse_symbolic calls symbolic_target"
---

<objective>
Fix the five findings of external review round 3 of e824ff3 (phase 07.1), GitHub issues #37-#41,
already filed with `## Attribution`. Per finding: a test that fails first, committed alone
(`test(07.1): ... (#N)`), then the fix (`fix(07.1): ... (#N)`). The exception is #41, which only
changes a test and lands as one `test(07.1): ... (#41)` commit. Then the docs, the full gate and
the graph update.

Shape: tracer-first does not apply. These are independent defect fixes on a proven
architecture, and each finding's RED run is its own end-to-end proof. Order: Task 1 #37, Task 2
#38 and #41 (both in failed_merge), Task 3 #39, Task 4 #40, Task 5 docs and gate.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@CLAUDE.md
@AGENTS.md
@docs/sync.md
@.planning/quick/261208-b5m-fix-external-review-round-2-findings-of-/261208-b5m-PLAN.md

Worktree pin: `cd /var/home/denniyahh/Github/wsx/.worktrees/phase-07.1`. Run
`git rev-parse --abbrev-ref HEAD` before every commit; it must print `feature/phase-07.1`.

Issue bodies: `issues/1.md`..`5.md` in this task directory (1=#37 ... 5=#41), or `gh issue view N`.
Reviewer reports (read-only, main checkout):
/var/home/denniyahh/Github/wsx/.planning/reviews/07.1-external/round3-e824ff3/review-agy.md, review-codex.md.

Code locations, confirmed at e824ff3:
- src/git/spawn.rs: `child` 247, `struct Git` 277-293, `Git::new` 297, `for_repo` 310,
  `with_own_worktree` 333, `base_command` 375 (also used by `ensure_version` and `removal_list`),
  `command` 424-437 (the local-env scrub). `run`, `run_without_var(s)`, `run_output_within`,
  `run_with_input` and `run_setting_vars` all build their child through `command`.
- src/sync/mod.rs: `run` 240 (resolve arm 242-255, `refuse_symbolic` of the workspace ref 303),
  `carried_record` 512 (`newest_log_subject` 520), `workspace_branch_of` 714, `refuse_symbolic`
  733, `failed_merge` 974 (`unread` 986-996, `own` 997-1003, pending `map_err` 1006-1015),
  `abort_and_verify` 1092. Tests: `open` ~1158, `workspace_repo` 1171, `advance_source` 1208,
  `symref` 1216, `refused` 1262, `dangling_symbolic_workspace_branch_is_refused` 1350,
  `symbolic_workspace_branch_advice_keeps_the_branch` 1374, `refused_as_symbolic` 1471, `linked`
  1678, `side_branch` 1741, `stops` 1752, `exited` 2192, `mid_merge_of_side` 2206, `pending_in`
  2260, `own_merge_aborted_elsewhere_before_its_judgement_is_git_failure` 2419,
  `judged_from_w2_through` 2473, `at_occurrence` and `counted` ~2590-2620,
  `failed_read_elsewhere_is_merge_not_aborted` 2625,
  `pending_operation_read_failure_beside_a_refused_merge_is_unreadable_state` 2678,
  `advanced_with_sibling` ~3222, `during_fetch` 3495, `wrapper_ran` 3526, `git_in` 3531,
  `synced` 3536, `replace_tip_during_fetch` 3653, `interrupted_sync` 4731, `rewrite_source`
  4830, `interrupted_sync_then_a_rewrite_is_refused` 4856.
- src/git/merge.rs: `symbolic_target` 327, `newest_log_subject` 171, `merge_abort` 499,
  `untracked_overwrites` 516, `collides` 616, `on_disk` 633, `update_ref_argv` 666; tests:
  `symbolic_target_sees_a_dangling_symbolic_ref` 1433, collides tests 1835-1856,
  `nested_repository` 2646, `untracked_overwrites_lists_a_nested_repository_in_the_way` 2673.
- src/git/mod.rs: `WorktreeStateUnreadable` 256-259, its Display 591-603, test
  `worktree_state_unreadable_names_git_status` 1090.
- src/git/refs.rs: `refuse_replace_refs` 227 (filesystem stores plus `std::env::var_os`).
- src/model/mod.rs: `resolve` 439, `destination` ~488, `workspace_patterns` ~515, `candidates`
  532, `build` 630; test `replace_ref_with_replace_objects_off_fails_closed` 6566.
- docs/sync.md: untracked row 111, `symbolic_ref` row 125, `merge_not_aborted` row 128,
  `worktree_state_unreadable` row 129, Replace refs limit 159-163.

Measured by the planner on git 2.56.1 (scratch repositories):
- `git rev-parse --local-env-vars` lists `GIT_NO_REPLACE_OBJECTS`. A pair in the helper's
  snapshot is therefore stripped from every child aimed at another worktree, `merge --abort`
  there included. The variable must be set after the scrub, not added to the snapshot.
- `git symbolic-ref refs/heads/x refs/heads/x` succeeds (exit 0), and a two-ref cycle can be
  made with two `git symbolic-ref` calls. On either cycle, `git symbolic-ref -q` exits 128 ("No
  such ref"), while `git symbolic-ref --no-recurse -q` prints the immediate target and exits 0.
  With `--no-recurse`, a regular ref and a missing ref both exit 1. `git for-each-ref` skips
  cycles silently.
- #40 setup (`git init sub`, `ln -s nowhere sub/dir`, `/sub/dir` in `.git/info/exclude`,
  untracked `block`, the merge adds `sub/dir/f` and `block`). `ls-files --others
  --exclude-standard` lists `block` and `sub/`. `git merge` names only `block`, and after
  `rm block` it merges (exit 0) and replaces the symlink with a directory. `git check-ignore -q
  -- sub/dir` exits 0. `git check-ignore -q -- sub/dir/f` exits 128 ("beyond a symbolic link"),
  so the query must name the blocker, never the written path. `git --literal-pathspecs
  check-ignore` exits 128 ("magic not supported"), so do not add that flag.
- model::resolve's refusal: `refuse_replace_refs` checks for replace refs on disk and reads
  `GIT_REPLACE_REF_BASE` from wsx's own process environment. The helper's env never reaches it,
  so setting the variable on children cannot weaken it.
  `model::tests::replace_ref_with_replace_objects_off_fails_closed` already proves a refusal
  with `GIT_NO_REPLACE_OBJECTS=1` set in the process itself. It is a gate neighbour below.
</context>

<conventions>
These apply to every task.

- Logs and scratch files go in `target/quick-261208-dhg/` (target/ is gitignored). Keep a list
  of every path you create and remove them at the end, from the list.
- RED: write the finding's tests and run each alone:
  `scripts/check.sh test -E 'test(=<module>::tests::<name>)' > target/quick-261208-dhg/red-<name>.log 2>&1`
  (`<module>`: `sync`, `git::merge`, `git::spawn`, `git`, `model`). It counts only when the exit
  code is non-zero AND `rg -F -q '<expected text>' <log>` finds the expected text given below. A
  compile error or a panic elsewhere is not a RED. Tests compile against the existing API. The RED
  log is the finding's negative control; the SUMMARY quotes the matched line.
- If a test passes before the fix (the finding does not reproduce), record the probe and its
  output, keep the test as a guard, make no fix commit, and report it as not reproduced.
- Commit gating: `<t1> && <t2> && ... && git commit ...`, one one-test command per name, never
  `test(=a) | test(=b)`. Stage explicit paths. Read `git diff --staged` before each commit.
  Subjects are at most 72 characters. Test commit body: `Refs #N`. Fix commit body:
  `Closes #N`. The trailer names the executor's exact model, for example
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (the bash guard enforces it).
- Tests: `if testing::rerun_scrubbed() { return; }` first. Use `Scratch` fixtures. Set env only
  on children (set_var is banned). One scenario per test. Names describe behaviour, never
  issue numbers or review rounds.
- If a change breaks an existing test that pins the old behaviour, stop and report the conflict.
  Do not rewrite the pinned expectation silently. Updating a Display unit test for a Display this
  plan changes is expected and is not a conflict.
- Never touch bin/wsx or tests/sandbox.sh. Add no dependency.
</conventions>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1: One replace-refs-off mechanism for every sync git child (#37)</name>
  <files>src/git/spawn.rs, src/sync/mod.rs</files>
  <read_first>src/git/spawn.rs 245-440; src/sync/mod.rs 238-256, 3490-3540, 3650-3730, 4725-4770; src/git/testing.rs 440-490</read_first>
  <behavior>
    - every_sync_git_child_runs_with_replace_objects_off: workspace_repo, then `synced` once (writes the record and its reflog entry). The source's develop then commits `notes/todo.md` = `theirs`, which conflicts with the workspace's. Add `linked` w2 (`-b other`, `origin/develop`) and run sync from w2 through a recording fake git. Its body records only children wsx spawned: when the marker `SYNC_CHILD_RECORDED` is unset, append `${GIT_NO_REPLACE_OBJECTS-unset}<TAB>$*` to a log; then export the marker and exec the real git, so git's own nested git calls (upload-pack, hooks) are not recorded. Assert the outcome is `Refused(MergeConflict { aborted: true, .. })`. Assert the log has at least one argv starting `merge --abort`, one starting `log -g` and one starting `update-ref` (proof that the scenario reached all three). Assert every recorded line's value is `1`; on failure, panic "git children without GIT_NO_REPLACE_OBJECTS=1: <argv list>". Running from w2 makes the abort a child aimed at another worktree, so this test also fails if the variable were put in the snapshot, where the scrub strips it.
    - replace_ref_of_the_workspace_tip_written_during_the_fetch_does_not_change_the_abort: the same conflicting advance and w2. `replace_tip_during_fetch(.., "poisoned.txt", b"poisoned\n")` plants `refs/replace/<workspace tip>` during the fetch. Sync from w2 is `MergeConflict { aborted: true, .. }`; `wrapper_ran`; the replace ref still names the replacement; `pending_in(work)` is None. `git ls-files -- poisoned.txt` in work (an index read, so no replacement applies) prints nothing, else panic "the abort staged poisoned.txt".
    - replace_ref_of_the_record_written_during_the_fetch_does_not_hide_the_rewrite: `interrupted_sync` gives (t0, t1), then `t2 = rewrite_source(t0)`. Make a blob in work with `hash-object -w`. `during_fetch` plants `update-ref refs/replace/<t0> <blob>` through `git_in(work)`. `synced` is `Refused(IntegrationRewritten { recorded: t1, tip: t2 })` (assert_eq on the outcome); `wrapper_ran`; the replace ref names the blob.
    - replace_ref_of_the_fetched_tip_written_during_the_fetch_does_not_stop_the_fast_forward: workspace_repo, `advance_source`, t1 = the source's develop tip, and a blob made in work. `during_fetch` plants `update-ref refs/replace/<t1> <blob>`. `synced` succeeds; the local status is `FastForwarded`; `refs/heads/develop` is t1; `wrapper_ran`.
  </behavior>
  <action>
Design (operator decision recorded in #37: one structural mechanism, not per command). Add
`Git::with_replace_objects_off(&self) -> Git` in src/git/spawn.rs. It returns a helper with the
same snapshot, own worktree, removal switch and deadline, and the cached version check and
`--local-env-vars` list carried over (clone the OnceLocks: both depend only on the snapshot's
PATH, which is unchanged, so no extra `--version` child runs). It also sets a flag that makes
every child it builds carry `GIT_NO_REPLACE_OBJECTS=1` via `Command::env`, applied AFTER the
scrub: in `base_command`, and in `command`'s scrubbed branch. This is the measured
`--local-env-vars` trap; a snapshot entry would be stripped. Then every child gets it, the
version and list queries included. The flag is off in `Git::new`, so no other caller changes.
Document the field and method: why the variable is set after the scrub, and that git passes it
to the hooks its children run. Existing per-command `--no-replace-objects` flags stay: they
still protect callers that are not sync.

In src/sync/mod.rs, the first statement of `run` is
`let git = &git.with_replace_objects_off();`. Everything after it uses this helper, so
`model::resolve`, the fetch, `failed_merge`, `merge_abort`, `newest_log_subject`, `update_ref*`
and the record writes all inherit it, whatever helper the caller passed. Update `run`'s doc comment.

Steps:
1. Write the four tests (behavior above) beside `replace_ref_written_during_the_fetch_*` and
   reuse `during_fetch`/`replace_tip_during_fetch`/`git_in`/`wrapper_ran`. Write the recording
   body as a local helper over `testing::fake_git`. RED each alone. Expected text: enumeration
   "git children without GIT_NO_REPLACE_OBJECTS=1"; abort "the abort staged poisoned.txt";
   rewrite "Merged" (the left side of the failed assert_eq); fast-forward "update-ref" (the
   `synced` panic names git's failing argv). If the rewrite or fast-forward test fails with
   different text, read the log and write the true text into the SUMMARY before committing. Do
   not commit a RED you have not understood.
   Commit: `test(07.1): pin replace refs off for every sync git child (#37)`.
2. Implement the design. Gate the four new tests, then the neighbours, each alone:
   `model::tests::replace_ref_with_replace_objects_off_fails_closed`,
   `sync::tests::replace_ref_written_during_the_fetch_does_not_change_the_merge`,
   `sync::tests::replace_ref_written_during_the_fetch_does_not_dirty_the_worktree`,
   `sync::tests::replace_ref_written_during_the_fetch_does_not_hide_an_untracked_file`,
   `sync::tests::interrupted_sync_then_a_rewrite_is_refused`,
   `git::spawn::tests::sibling_target_removes_local_env_vars`,
   `git::spawn::tests::version_is_checked_once_per_helper`.
   Commit: `fix(07.1): run every sync git child with replace refs off (#37)`.
  </action>
  <verify>
    <automated>scripts/check.sh test -E 'test(=sync::tests::every_sync_git_child_runs_with_replace_objects_off)' && scripts/check.sh test -E 'test(=sync::tests::replace_ref_of_the_workspace_tip_written_during_the_fetch_does_not_change_the_abort)' && scripts/check.sh test -E 'test(=sync::tests::replace_ref_of_the_record_written_during_the_fetch_does_not_hide_the_rewrite)' && scripts/check.sh test -E 'test(=sync::tests::replace_ref_of_the_fetched_tip_written_during_the_fetch_does_not_stop_the_fast_forward)' && scripts/check.sh test -E 'test(=model::tests::replace_ref_with_replace_objects_off_fails_closed)'</automated>
  </verify>
  <done>Four RED logs carry their expected text. All four tests and the seven neighbours pass after the fix. Two commits exist, test then fix, naming #37.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: A failed pending read is unreadable state unless the merge is sync's (#38), and the own-path timing test (#41)</name>
  <files>src/sync/mod.rs, src/git/mod.rs</files>
  <read_first>src/sync/mod.rs 940-1080, 2186-2262, 2419-2470, 2586-2715; src/git/mod.rs 245-260, 588-604, 1088-1115</read_first>
  <behavior>
    - pending_operation_read_failure_after_an_untracked_refusal_elsewhere_is_unreadable_state: workspace_repo plus `linked` w2, with no merge in work. Call `failed_merge` from w2 on work with `exited(2)`, `elsewhere = true`, a tip other than workspace/dev's, and a fake git from `at_occurrence("rev-parse --absolute-git-dir", count, 1, fail)`. `own` short-circuits at `merge_head` (None), so the only git-dir read is pending_operation's. Expect kind `worktree_state_unreadable`, exit 6; the message starts "wsx could not read the state of the worktree <work>" and does not contain "merge --abort"; `counted(&count, 1)`.
    - pending_operation_read_failure_beside_a_cherry_pick_elsewhere_is_unreadable_state: `side_branch`, then in work `stops(["cherry-pick", "side"])` (a conflict leaves CHERRY_PICK_HEAD), then w2. Call `failed_merge` from w2 with `exited(128)`, whose stderr is git's "You have not concluded your cherry-pick" line. Use the same injection and assertions; also assert CHERRY_PICK_HEAD still names side's tip afterwards.
    - merge_proven_own_stays_own_when_replaced_before_its_judgement (#41; replaces the timing claim of own_merge_aborted_elsewhere_before_its_judgement_is_git_failure): `mid_merge_of_side`, `elsewhere = false`. The injection at the 2nd `rev-parse --absolute-git-dir` read (pending_operation's) runs, with the repo variables unset as today, `<real git> -C work merge --abort` and then `<real git> -C work merge --no-edit -m 'user merge' <side tip>`, which conflicts again. Expect `Ok(Refused(MergeConflict { aborted: false, paths }))` with non-empty paths; MERGE_HEAD is side's tip; MERGE_MSG's first line is `user merge`; `counted(&count, 2)`.
  </behavior>
  <action>
#38 design. In `failed_merge`, the pending `map_err` becomes: when `elsewhere && !own`,
`Error::WorktreeStateUnreadable { worktree: holder, problem }`; otherwise `unread(err)`
(MergeNotAborted elsewhere, git's own error in wsx's worktree). `refused_to_start` implies
`!own`, so the #33 case is covered. Decision: wsx's own worktree keeps git's error as today,
because the defect is the false merge_not_aborted, which arises only elsewhere. The
`merge_head`/`merge_message_head` read failures inside the `own` computation keep `unread`
unchanged.

The Display must hold for every not-own case, not only "git refused to start". In
src/git/mod.rs change it to: "wsx could not read the state of the worktree <w>: <problem>; sync
could not prove a merge there its own, so wsx changed nothing in that worktree; check it:" plus
the `git -C <w> status` line (or the existing unquotable fallback). Update the variant's doc,
`failed_merge`'s doc (940-972) and `worktree_state_unreadable_names_git_status` to match. Keep
the prefix and keep "merge --abort" out of the text: the #33 test asserts both.

#41 decision, verified by reading `failed_merge`: when the injected action is a full `merge
--abort`, pending_operation returns None on both timings. `own` is then never consulted, both
paths run the same children and return the same GitFailed, and no assertion can tell them
apart. So the injected action must leave a merge pending: it restarts a merge of the same tip
under the user's message. On the own path (injection at read 2) the proof already holds, so the
judgement is MergeConflict. With the injection moved to read 1, MERGE_MSG is the user's when
read, own is false, and the result is `OperationInProgress { operation: Merge }`.
Keep the old test's scenario too: a merge gone before its judgement is git's failure,
whoever owns it. Rename it to `merge_gone_before_its_judgement_is_git_failure` and fix its
comment so it no longer claims the own path.

Steps:
1. #38 RED: write the two #38 tests and run each alone. Expected text: `merge_not_aborted`
   (the left side of the kind assert_eq). Commit:
   `test(07.1): pin unreadable state beside a merge not sync's (#38)`.
2. #38 fix as designed. Gate both new tests,
   `sync::tests::pending_operation_read_failure_beside_a_refused_merge_is_unreadable_state`,
   `sync::tests::pending_operation_read_failure_elsewhere_is_merge_not_aborted` (the own case
   must still be merge_not_aborted: the must-still-trip control),
   `sync::tests::merge_head_read_failure_elsewhere_is_merge_not_aborted` and
   `git::tests::worktree_state_unreadable_names_git_status`. Commit:
   `fix(07.1): unreadable state when the merge is not sync's (#38)`.
3. #41: add the new test and do the rename. Run the new test: it must pass. Negative control:
   record `sha256sum src/sync/mod.rs`, change only the new test's occurrence 2 to 1, and run it
   alone into `target/quick-261208-dhg/nc-41.log`. The exit must be non-zero and
   `rg -F 'OperationInProgress' target/quick-261208-dhg/nc-41.log` must match. Restore
   occurrence 2, confirm the sha256 matches the recorded one, and run the test again (pass).
   Gate the new and renamed tests, then commit:
   `test(07.1): pin the own-path timing of a replaced merge (#41)` with body `Closes #41`.
  </action>
  <verify>
    <automated>scripts/check.sh test -E 'test(=sync::tests::pending_operation_read_failure_after_an_untracked_refusal_elsewhere_is_unreadable_state)' && scripts/check.sh test -E 'test(=sync::tests::pending_operation_read_failure_beside_a_cherry_pick_elsewhere_is_unreadable_state)' && scripts/check.sh test -E 'test(=sync::tests::pending_operation_read_failure_elsewhere_is_merge_not_aborted)' && scripts/check.sh test -E 'test(=sync::tests::merge_proven_own_stays_own_when_replaced_before_its_judgement)' && scripts/check.sh test -E 'test(=sync::tests::merge_gone_before_its_judgement_is_git_failure)'</automated>
  </verify>
  <done>#38: the RED logs show merge_not_aborted, then green after the fix, with the own-case control still merge_not_aborted. #41: nc-41.log shows the OperationInProgress failure with the injection at read 1, the restored file's sha256 matches, and the test passes. Three commits.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 3: Symbolic workspace branch: cycles, and refused before other resolve errors (#39)</name>
  <files>src/git/merge.rs, src/sync/mod.rs, src/model/mod.rs</files>
  <read_first>src/git/merge.rs 320-350; src/sync/mod.rs 238-256, 710-755, 1340-1480; src/model/mod.rs 439-550</read_first>
  <behavior>
    - symbolic_workspace_branch_to_itself_is_refused: `git symbolic-ref refs/heads/workspace/dev refs/heads/workspace/dev` (the `symref` helper cannot be used: its `-q` check exits 128 on a cycle). Fixture check: `symbolic-ref --no-recurse -q` prints the ref itself. Sync gives kind `symbolic_ref`, exit 5, and the message ends with "\tgit update-ref --no-deref refs/heads/workspace/dev <commit>" (Repoint).
    - symbolic_workspace_branch_in_a_two_ref_cycle_is_refused: `symbolic-ref refs/heads/a refs/heads/workspace/dev`, then `symbolic-ref refs/heads/workspace/dev refs/heads/a`. Same assertions.
    - symbolic_workspace_branch_is_refused_before_a_missing_base_ref: create `refs/heads/ws-target` at workspace/dev's tip, `symref(workspace/dev -> refs/heads/ws-target)`, then `git config --local wsx.baseRef nope`. Expect `refused_as_symbolic` with the Keep advice, as `symbolic_workspace_branch_advice_keeps_the_branch` asserts it.
    - inferred_symbolic_workspace_branch_is_refused_before_a_missing_base_ref: the same, after `git config --local --unset wsx.sourceBranch`, so workspace/dev is the one inferred candidate. Expect `refused_as_symbolic`.
  </behavior>
  <action>
Design.
(a) `Repo::symbolic_target` runs `git symbolic-ref --no-recurse -q <name>`, so it prints the
immediate target. A cycle (measured: exit 0 with --no-recurse) then reaches `refuse_symbolic`'s
Repoint branch, because `read_ref` finds nothing for a ref inside a cycle. Update its doc: the
target is the ref `name` points at directly, not the end of a chain.
(b) `sync::run` takes its model from
`model::resolve(repo, git, &recorded).and_then(RepoModel::require)` in ONE match, so the
inferred case's errors from `require` also pass through the check. On Err it names the
workspace branch: `workspace_branch_of(&err)`, otherwise the new
`model::workspace_branch(repo, git, &recorded) -> Result<Option<Vec<u8>>, model::Error>`. That
function returns the configured `wsx.sourceBranch` when it is a valid branch name, else the
single inferred candidate from `workspace_patterns(None)` and `candidates`, else None. Its read
failing is treated as None, so the original error stands. With a branch,
`refuse_symbolic(repo, git, &branch_ref(&branch), true)?` runs, then the original error is
returned. Update `run`'s comment and `workspace_branch_of`'s doc.
Consequence: a symbolic workspace branch now wins over every resolve error raised after the
branch is known (integration, remotes, replace refs, worktreeDir). It stays exit 5, as replace
refusals already are.

Steps:
1. RED all four tests, each alone. Expected text: the cycle tests `git_failed`; the baseRef
   tests `base_ref_missing`. If the inferred test's RED shows another kind, record the true one.
   Commit: `test(07.1): pin symbolic workspace cycles and resolve errors (#39)`.
2. Implement (a) and (b). Gate the four tests,
   `git::merge::tests::symbolic_target_sees_a_dangling_symbolic_ref`,
   `sync::tests::dangling_symbolic_workspace_branch_is_refused`,
   `sync::tests::symbolic_workspace_branch_advice_keeps_the_branch`,
   `sync::tests::symbolic_workspace_branch_to_a_blob_is_refused`,
   `sync::tests::workspace_branch_without_a_manifest_is_not_a_symbolic_ref`,
   `sync::tests::missing_workspace_branch_is_not_a_symbolic_ref` (regular-branch controls,
   which must keep their own kinds). Commit:
   `fix(07.1): refuse a symbolic workspace branch before other errors (#39)`.
  </action>
  <verify>
    <automated>scripts/check.sh test -E 'test(=sync::tests::symbolic_workspace_branch_to_itself_is_refused)' && scripts/check.sh test -E 'test(=sync::tests::symbolic_workspace_branch_in_a_two_ref_cycle_is_refused)' && scripts/check.sh test -E 'test(=sync::tests::symbolic_workspace_branch_is_refused_before_a_missing_base_ref)' && scripts/check.sh test -E 'test(=sync::tests::inferred_symbolic_workspace_branch_is_refused_before_a_missing_base_ref)' && scripts/check.sh test -E 'test(=sync::tests::missing_workspace_branch_is_not_a_symbolic_ref)'</automated>
  </verify>
  <done>Four RED logs show git_failed or base_ref_missing as expected. After the fix, all four pass with symbolic_ref and exit 5, and the regular-branch controls keep their kinds. Two commits naming #39.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 4: An ignored blocker inside an untracked nested repository is not in the way (#40)</name>
  <files>src/git/merge.rs</files>
  <read_first>src/git/merge.rs 500-660, 1830-1860, 2640-2700</read_first>
  <behavior>
    - untracked_overwrites_skips_an_ignored_symlink_inside_a_nested_repository: use `sides(.., &[("a.txt", "a\n")], adds(.., &["sub/dir/f", "block"]), None)`; write an untracked `block`; `git init -q sub`; symlink `sub/dir` -> `nowhere` (dangling); append `/sub/dir` to `.git/info/exclude`. Fixture checks: `ls-files --others --exclude-standard -z` is exactly `block\0sub/\0`, and `git check-ignore -q -- sub/dir` exits 0. Assert `in_the_way(..)` == `[b"block"]`.
  </behavior>
  <action>
Design. `on_disk` becomes a blocker finder that returns the prefix of the written path where
the lstat walk stopped as in the way (the symlink, file or unreadable component, or the whole
path when it is present). A nested-repository collision is in the way only when that blocker
is NOT ignored by the outer repository. The check is one `git check-ignore -q -- <blocker>`
child in the worktree through `run_output_within`: exit 0 means ignored, 1 means not, anything
else is `Error::GitFailed`. Measured: the query must name the blocker, because a path beyond
the symlink exits 128, and `--literal-pathspecs` is refused. This matches git, which treats an
ignored path as expendable, so the merge named only `block`. `collides` takes a fallible
closure (`FnMut(&[u8]) -> Result<bool, Error>`), returns `Result<bool, Error>` and calls it only
on the nested path, as today. `untracked_overwrites` becomes a loop so `?` works. The four
collides unit tests adapt their closures to `Ok(..)`. Update the docs of `untracked_overwrites`,
`collides` and the blocker finder.

Steps:
1. RED the test alone. Expected text: `sub/` (the extra entry in the failed assert_eq). Commit:
   `test(07.1): pin an ignored blocker inside a nested repository (#40)`.
2. Implement. Gate the test, the four `git::merge::tests::collides_*`,
   `git::merge::tests::untracked_overwrites_lists_a_nested_repository_in_the_way`,
   `git::merge::tests::untracked_overwrites_skips_a_nested_repository_out_of_the_way`,
   `git::merge::tests::untracked_overwrites_skips_an_ignored_file`,
   `sync::tests::dangling_symlink_in_an_untracked_nested_repository_is_refused` and
   `sync::tests::symlinked_directory_in_an_untracked_nested_repository_is_refused`. The last
   two have no ignore rule and must still list the repository: the must-still-trip controls.
   Commit: `fix(07.1): skip a blocker the outer repository ignores (#40)`.
  </action>
  <verify>
    <automated>scripts/check.sh test -E 'test(=git::merge::tests::untracked_overwrites_skips_an_ignored_symlink_inside_a_nested_repository)' && scripts/check.sh test -E 'test(=sync::tests::dangling_symlink_in_an_untracked_nested_repository_is_refused)' && scripts/check.sh test -E 'test(=git::merge::tests::untracked_overwrites_lists_a_nested_repository_in_the_way)'</automated>
  </verify>
  <done>The RED log shows `sub/` reported. After the fix, only `block` is reported, and the unignored symlink controls still list `sub/`. Two commits naming #40.</done>
</task>

<task type="auto">
  <name>Task 5: docs/sync.md wording, full gate, graph update</name>
  <files>docs/sync.md</files>
  <read_first>docs/sync.md 105-130, 155-166</read_first>
  <action>
Edit docs/sync.md so each changed behaviour is stated as the code now does it:
- Replace refs limit (159-163): sync refuses a repository with replace refs before it starts,
  and runs every git child it spawns with `GIT_NO_REPLACE_OBJECTS=1` in that child's
  environment (its merge and history reads also pass `--no-replace-objects`). A replace ref
  written during the run therefore changes nothing sync merges, records, aborts or refuses. git
  passes the variable on to the hooks those children run.
- `worktree_state_unreadable` row (129): in another worktree, after sync's merge failed and
  sync could not prove a merge there its own (git refused to start it beside a merge in
  progress, refused it for untracked files, or found another operation such as a cherry-pick),
  wsx could not read that worktree's state and changed nothing there. Quote the new Display
  from Task 2 verbatim, plus `git -C <worktree> status`.
- `symbolic_ref` row (125): a symbolic-ref cycle on the workspace branch (to itself or through
  another ref) is refused with the Repoint advice. A symbolic workspace branch is refused
  before any other failure to resolve the workspace, such as `wsx.baseRef` naming a missing
  branch. The target named is the ref the branch points at directly.
- Untracked row (111): inside an untracked nested repository, a symlink or file on a written
  path that the outer repository ignores is not in the way, since git replaces it.
Then `rg -F` each new Display string in docs/sync.md to prove the quote matches the code. Commit
`docs(07.1): state the round 3 sync fixes (#37 #38 #39 #40)`, body `Refs #37 #38 #39 #40`.
Then run the gate and the graph update. Remove every path on the scratch list, and confirm each
is gone and no process you started is alive.
  </action>
  <verify>
    <automated>scripts/check.sh all && graphify update .</automated>
  </verify>
  <done>docs/sync.md states all four behaviours, with quotes matching the code. `scripts/check.sh all` exits 0. `graphify update .` exits 0 (graphify-out/ is untracked; do not commit it). Scratch paths are removed.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| repository on disk -> wsx | refs, replace refs, symbolic refs, ignore rules and worktree state written by the user or by a concurrent process |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-07.1-R3-01 | Tampering | sync git children (#37) | high | mitigate | GIT_NO_REPLACE_OBJECTS=1 on every child after the scrub; enumeration test plus three effect tests |
| T-07.1-R3-02 | Repudiation | failed_merge report (#38) | medium | mitigate | merge_not_aborted only for a proven-own merge; two not-own tests plus the own control |
| T-07.1-R3-03 | Tampering | workspace symref (#39) | low | mitigate | --no-recurse target read; symbolic check before every resolve error; four tests |
| T-07.1-R3-04 | Denial of service | untracked refusal (#40) | low | mitigate | ignored blocker skipped via check-ignore on the blocker; unignored controls still refuse |
| T-07.1-R3-SC | Tampering | dependencies | low | accept | no dependency added |
</threat_model>

<verification>
- Every finding has its RED log, or the nc-41.log for #41, with the expected text matched by `rg -F`.
- `git log --format=%s e824ff3..HEAD` shows, in order: test/fix #37, test/fix #38, test #41,
  test/fix #39, test/fix #40, and the docs commit. Every subject is `type(07.1): ...` and at
  most 72 characters.
- bin/wsx, tests/sandbox.sh, Cargo.toml and Cargo.lock are unchanged
  (`git diff --quiet e824ff3 -- bin/wsx tests/sandbox.sh Cargo.toml Cargo.lock`).
- `scripts/check.sh all` exits 0.
</verification>

<success_criteria>
The SUMMARY, per finding (#37-#41), gives: the issue number, the test name(s), the fix commit
(for #41, the test commit), and the negative-control result: the command, its exit code and the
matched assertion line from the pre-fix RED log (for #41, from nc-41.log with the injection at
read 1). It also gives the `scripts/check.sh all` result, any finding that did not reproduce
(with its probe), and the scratch paths removed.
</success_criteria>

<output>
Create `.planning/quick/261208-dhg-fix-external-review-round-3-findings-of-/261208-dhg-SUMMARY.md` when done.
</output>
