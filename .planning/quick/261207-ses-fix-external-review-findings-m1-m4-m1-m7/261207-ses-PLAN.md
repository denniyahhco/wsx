---
phase: quick-261207-ses
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - src/sync/mod.rs
  - src/sync/report.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/model/mod.rs
  - src/guard/mod.rs
  - src/exit.rs
  - docs/sync.md
  - docs/exit-codes.md
autonomous: true
requirements: [M1, M2, M3, M4, m1, m2, m3, m4, m5, m6, m7]

must_haves:
  truths:
    - "M1: running the exact override sync printed after a rollback to the recorded tip unblocks sync; after any successful sync the record's newest reflog entry is sync's own, so an interrupted merge after an override is carried into the rewrite check again; and syncs that follow with the integration branch unchanged stay up to date"
    - "M2: with wsx.sourceBranch equal to wsx.baseRef and the integration tracking ref absent, the pre-push guard refuses the push of that branch with workspace_is_integration (exit 4)"
    - "M3: every merge_not_aborted message says truthfully whether wsx ran git merge --abort"
    - "M4: sync aborts, or reports as its own, only a merge its own git merge child is proven to have started; a user's merge of the same tip that sync's merge refused beside keeps MERGE_HEAD and its staged resolution"
    - "m1: a replace ref written mid-run does not change what sync's merge merges"
    - "m2: a dangling symbolic workspace branch is refused by sync as symbolic_ref (exit 5), not workspace_branch_missing"
    - "m3: the symbolic_ref advice for the workspace branch never deletes it; run as printed on a symref whose target holds a commit, it leaves a regular workspace branch at that commit"
    - "m4: the untracked-files refusal claims only what git left unchanged"
    - "m5: sync refuses a workspace branch that another worktree is rebasing, and a stale second holder gets stale_worktree (git worktree prune), not checked_out_twice"
    - "m6: an untracked nested repository is listed in the untracked refusal only when git would refuse the merge because of it"
    - "m7: i18n.logOutputEncoding does not change the reflog subject sync reads, so carry-over stays on under it"
    - "scripts/check.sh all exits 0, and docs/sync.md and docs/exit-codes.md agree with every Display string and exit code this plan changes"
  artifacts:
    - path: src/sync/mod.rs
      provides: "carried_record, record write after every successful run, failed_merge ownership proof, holder_checks, dangling workspace symref mapping, and the new tests"
    - path: src/git/merge.rs
      provides: "newest_log_subject with --encoding=none, merge child with replace refs disabled, collides limited to nested repositories git would refuse"
    - path: src/git/mod.rs
      provides: "MergeNotAborted and SymbolicRef Display strings true for each path"
    - path: src/sync/report.rs
      provides: "integration_rewritten override that appends a reflog entry when the record already holds the tip; untracked refusal wording"
    - path: src/model/mod.rs
      provides: "configured branch names compared before the integration tip is resolved"
    - path: src/guard/mod.rs
      provides: "guard test proving the refusal when the tracking ref is absent"
    - path: docs/sync.md
      provides: "record, refusal and failure rows matching the new behaviour and wording"
  key_links:
    - from: src/sync/mod.rs
      to: src/git/merge.rs
      via: "carried_record reads newest_log_subject and newest_sync_merge; the record write after a successful run goes through update_ref_logged or a reflog append"
    - from: src/sync/report.rs
      to: src/sync/mod.rs
      via: "IntegrationRewritten override command chosen by comparing Report.previous_record with the tip"
    - from: src/guard/mod.rs
      to: src/model/mod.rs
      via: "guard::run holds only is_missing_integration errors; WorkspaceIsIntegration raised in build before integration() resolves the tip"
    - from: src/sync/mod.rs
      to: src/git/mod.rs
      via: "failed_merge and abort_and_verify construct MergeNotAborted; refuse_symbolic constructs SymbolicRef"
---

<objective>
Fix all eleven findings of the external review (agy + codex) of commit a3b7715, each as its own
RED then GREEN cycle with one commit per finding, docs kept in agreement with the code.

Purpose: phase 07.1 shipped a rewrite override that can deadlock (M1), a pre-push guard bypass
(M2, against the project's core value), a merge-not-aborted message that lies (M3), a sync that can
abort the user's own merge (M4) and seven smaller defects. The operator ordered all fixed in this
round.

Output: code fixes in src/, tests that failed before each fix on the intended assertion, updated
docs/sync.md (and docs/exit-codes.md where a kind or class changes), eleven GitHub issues with
attribution, eleven `fix(07.1): ... (#N)` commits, and the SUMMARY.

Shape: tracer-first does not apply; these are independent defect fixes on a proven architecture,
and each finding's failing test is its own end-to-end proof. Tasks are grouped by code area, as the
orchestrator set: Task 1 record and reflog (m7, M1), Task 2 merge path (M3, M4, m1, m4, m6),
Task 3 model, guard and worktrees (M2, m2, m3, m5).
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
@docs/exit-codes.md

Operator note: the planning prompt's operator note is the task spec. Its finding text is restated
per task below; where this plan and the note differ, the note wins.

Code locations, confirmed at a3b7715:
- src/sync/mod.rs: run 236-484 (record write 445-462), carried_record 487-502, holder_checks
  548-597, holder_of 599-622, refuse_symbolic 638, merge 724-755, verified_merge 764-805,
  failed_merge 860-946, abort_and_verify 949-991. Test fixtures: interrupted_sync 3784,
  reject_second_record_write 3759, rolled_back_to_an_ancestor 3984, rewrite_source 3883,
  mid_merge_of_side 1775, classify_from 1797, during_fetch 2690, on_ref_transaction 2853,
  untracked_against 2220, untouched 2229, integration_branch_being_rebased_is_not_moved 1599.
- src/git/merge.rs: update_ref_logged 122, newest_log_subject 144-173, newest_sync_merge 232-269
  (has --encoding=none), history_read 278 (NO_REPLACE_OBJECTS argv prefix), merge_in 378-415,
  untracked_overwrites 487, merged_tree 516, collides 569-575, merge_argv 579.
- src/git/mod.rs: SymbolicRef Display 483-499, MergeNotAborted Display 519-531; display tests
  near 779 and 954.
- src/model/mod.rs: build 627-672 (WorkspaceBranchMissing 633, integration() 638, equality 639),
  integration() 769-810 (BaseRefMissing 803).
- src/guard/mod.rs: run 125-204 (held error 133-142); tests 746-790.
- src/sync/report.rs: IntegrationRewritten lines 111-135, untracked refusal 181-196.
- src/git/spawn.rs: MIN_GIT_VERSION is (2, 54).
- One-test gate (prior phase, verbatim form): scripts/check.sh test -E 'test(=module::name)',
  one name per command; check.sh always sets --no-tests=fail.
</context>

<conventions>
These apply to every task.

- Issues first (operator rule, enforced by the commit hook): before fixing a finding, file one
  GitHub issue for it with `gh issue create --label bug --title "fix: <finding in one line>"
  --body-file <file>`. The body states the defect and has a `## Attribution` section: the commit
  that introduced it (`git log -S'<symbol>'`, `git blame -L` on the cited lines), who or what made
  it (the agent named by that commit's trailers, or the operator), and why it got through (which
  07.1 plan, review or check should have caught it). Write "unknown" for what the evidence does not
  settle; never guess. Body files go in a scratch directory under target/quick-261207-ses/
  (gitignored); keep a list of every path you create there and remove them at the end.
- RED: write the finding's test, run it alone with the one-test gate, and record in the SUMMARY the
  command and the failing assertion text. It must fail on the intended assertion, not on a compile
  error or a panic elsewhere; when a test needs a new API to compile, write the RED against the
  existing API (for example err.to_string()) first. A test that passes before the fix is a guard,
  not a RED: say so, and record a hand mutation of the fix that turns it red, then restore it.
- GREEN: fix, rerun the finding's tests and the listed neighbours green, update docs for that
  finding in the same commit.
- Commit per finding, gated on the exit code of its named tests: `<tests> && git commit`. Subject
  `fix(07.1): <imperative description> (#N)`, at most 72 characters, issue number in the subject.
  Trailer `Co-Authored-By:` naming the exact model and version running this executor. Stage
  explicit paths and read `git diff --staged` before committing.
- Tests follow the existing patterns: Scratch fixtures, `if testing::rerun_scrubbed() { return; }`
  first, environment only on the child via Command::env (set_var is banned), one scenario per
  test, names that describe behaviour (never finding ids or review rounds).
- Never change bin/wsx or tests/sandbox.sh (the frozen Python 0.1.0). Add no dependency; if
  Cargo.toml changes anyway, `scripts/check.sh deps` must pass.
- Any printed command that interpolates a name or message uses the existing shell_word or
  shell_path quoting, and prints no command when quoting cannot carry the bytes, as today.
- Every new or changed Display string is quoted in docs/sync.md exactly where the docs quote wsx;
  a new error kind gets its docs/exit-codes.md row in the same commit (exit tests enforce this).
</conventions>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1: Record and reflog: reflog subject encoding (m7), then the rewrite override deadlock (M1)</name>
  <files>src/git/merge.rs, src/sync/mod.rs, src/sync/report.rs, docs/sync.md</files>
  <read_first>src/sync/mod.rs lines 425-507 and 3755-4080; src/git/merge.rs lines 100-175 and 222-269; src/sync/report.rs lines 105-145 and 725-775; docs/sync.md lines 46-88</read_first>
  <behavior>
    - newest_log_subject_ignores_the_log_output_encoding: with i18n.logOutputEncoding=UTF-16 in the fixture's local config, newest_log_subject returns exactly the reason bytes update_ref_logged wrote
    - printed_override_unblocks_a_rollback_to_the_recorded_tip: interrupted_sync leaves record T0 (sync-written) and merge M1 of T1 unrecorded; the source rolls back to T0; sync refuses integration_rewritten {recorded T1, tip T0}; the test runs the exact override command the refusal printed; the next sync is UpToDate and the one after it is UpToDate too
    - sync_after_an_override_restores_the_carry_over: rolled_back_to_an_ancestor, run the printed override, sync is UpToDate and afterwards the record's newest reflog entry is sync's own; then an interrupted run merges T2 (from T0) with its record write rejected, the source is rewritten to T2' that descends from T0 but not from T2, and sync refuses integration_rewritten {recorded T2, tip T2'}
    - syncs_after_an_override_stay_unblocked: rolled_back_to_an_ancestor, run the printed override, sync UpToDate, sync again UpToDate (guard test: passes before the fix; it fails on a fix that marks the record sync-written but still counts merge M1)
  </behavior>
  <action>
Follow the conventions block; file the issues for m7 and M1 first.

m7 (finding: newest_log_subject at src/git/merge.rs 144-166 lacks --encoding=none, so
i18n.logOutputEncoding silently disables carry-over; match newest_sync_merge). Add the test in the
git::merge tests module. RED expectation: git re-encodes the whole formatted output, %gs included,
into the configured log output encoding, so the UTF-16 bytes differ from the reason. If the test
passes at a3b7715 anyway, record the probe and its output in the SUMMARY, still add the flag for
parity, and report m7 as not reproduced rather than as fixed. Fix: add --encoding=none to the
newest_log_subject argv, as newest_sync_merge has it, and update its doc comment. Commit.

M1 (finding: (a) record T0 written by sync; sync merges T1 and the record write fails; integration
rolls back to T0; sync refuses integration_rewritten and prints git update-ref <record> <T0>, which
writes the value already held, so git appends no reflog entry and every later sync refuses again.
(b) after an override, a successful sync whose tip equals the record skips the write, so the newest
reflog subject stays the override's and carry-over stays off). Required: the printed override
unblocks sync in case (a), and after any successful sync the record is judged sync-written.

Add the three sync tests in behavior. Each override step runs the command the refusal printed, not
a hand-written equivalent: take it from the IntegrationRewritten rendering in src/sync/report.rs
(it returns the command beside the lines) and run it with sh -c in the workspace worktree with the
scratch environment. Record RED for the first two (expected: refused again after the printed
override; merged instead of refused because carry-over is off). The third is a guard test.

A third requirement follows from the two the operator stated, and the third test pins it: once the
record is sync-written at T0 again, merge M1 is still on the workspace branch past T0, so a
carry-over that searches every sync merge past the record would carry T1 and refuse again. The
carry-over must not count sync merges that were already on the workspace branch when sync last
wrote or marked the record.

Choose the mechanism and state it in the SUMMARY. Measured by the planner on git 2.56.1 in a
scratch repository: git update-ref to the value the ref already holds appends no reflog entry, with
or without -m; git reflog write <ref> <old> <new> <message> appends one without moving the ref.
Unverified: that git reflog write exists at MIN_GIT_VERSION 2.54. Check it in the pinned container
(scripts/check-in-container.sh runs that image) and in git's release notes before relying on it. If
it is absent at 2.54, do not raise MIN_GIT_VERSION: pick a mechanism that works on 2.54, or stop
and report the choice to the operator.

Suggested mechanism, which meets all three requirements:
1. Sync's own reflog entry names its bound: the workspace tip at the write (the merge commit
   after Merged, the fresh tip after UpToDate), for example the reason followed by " at <hex>".
   carried_record turns carry-over on only for an entry in that form, and searches sync merges
   past both the record and the bound (another ^<bound> on the newest_sync_merge rev-list). An
   entry with the bare reason and no bound, which 07.1 runs wrote, keeps today's behaviour. A bound
   that no longer names a commit also keeps today's behaviour: that only refuses more.
2. After every successful run sync makes its own bounded entry the newest. If the record moves, use
   update_ref_logged with the bounded reason. If the record already holds the tip and the newest
   entry is not sync's bounded entry, append one with git reflog write <record> <tip> <tip>
   <reason>. A failed append is record_not_written, as a failed write is today.
3. The override command in src/sync/report.rs: when Report.previous_record differs from the tip,
   it stays git update-ref <record> <tip>. When they are equal (the refusal came from the
   carry-over), print a command that appends a non-sync entry without moving the record, for
   example git reflog write <record> <tip> <tip> with a quoted override message.
Check reject_second_record_write and on_ref_transaction: they count reference-transaction prepares
that name the record, so a reflog append that runs that hook changes their counts.

Keep these existing tests green, or keep their intent if one must change and say so in the
SUMMARY: interrupted_sync_then_a_rewrite_is_refused, interrupted_sync_then_an_ordinary_advance_merges,
override_after_an_interrupted_sync_merges, override_to_an_ancestor_unblocks_sync,
override_to_an_ancestor_then_an_advance_merges,
override_written_with_the_sync_reason_is_still_carried, record_without_a_log_is_judged_as_stored,
record_write_failure_after_a_merge_is_record_not_written,
record_write_failure_when_up_to_date_is_record_not_written, and the report tests
rewrite_refusal_names_both_commits_and_the_override and
rewrite_refusal_without_a_shell_word_prints_no_command. The carried_record and record-write doc
comments must state the mechanism.

Docs: in docs/sync.md, rewrite "The record" section (lines 58-77): the two override forms, the
bound, and that every successful sync makes the record sync's own again. Update the
integration_rewritten row (line 88) and the record_not_written row (line 111) if the append can fail
there. Commit.

Then run scripts/check.sh all and gate on its exit code.
  </action>
  <verify>
    <automated>for t in git::merge::tests::newest_log_subject_ignores_the_log_output_encoding sync::tests::printed_override_unblocks_a_rollback_to_the_recorded_tip sync::tests::sync_after_an_override_restores_the_carry_over sync::tests::syncs_after_an_override_stay_unblocked sync::tests::interrupted_sync_then_a_rewrite_is_refused sync::tests::override_to_an_ancestor_unblocks_sync sync::tests::override_written_with_the_sync_reason_is_still_carried sync::tests::record_without_a_log_is_judged_as_stored sync::report::tests::rewrite_refusal_names_both_commits_and_the_override; do scripts/check.sh test -E "test(=$t)" || exit 1; done && scripts/check.sh all</automated>
  </verify>
  <done>Two issues filed with Attribution; m7 and M1 each committed as fix(07.1): ... (#N) with RED recorded (or m7 recorded as not reproduced, with its probe); the SUMMARY states the M1 mechanism and whether git reflog write exists at 2.54; the four new tests and the listed neighbours pass; scripts/check.sh all exits 0.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: Merge path: abort message (M3), merge ownership (M4), replace refs (m1), untracked wording (m4), nested repositories (m6)</name>
  <files>src/git/mod.rs, src/sync/mod.rs, src/git/merge.rs, src/sync/report.rs, src/exit.rs, docs/sync.md</files>
  <read_first>src/sync/mod.rs lines 724-991 and 1762-2130, 2150-2335, 2690-2735; src/git/mod.rs lines 515-532 and 945-975; src/git/merge.rs lines 370-420 and 480-600; src/sync/report.rs lines 180-196 and 1140-1215; docs/sync.md lines 28-45 and 84-133</read_first>
  <behavior>
    - M3: the merge_not_aborted tests that fail before the abort (merge_head_read_failure_elsewhere_is_merge_not_aborted, pending_operation_read_failure_elsewhere_is_merge_not_aborted, unmerged_listing_failure_elsewhere_is_merge_not_aborted) assert on err.to_string() that wsx says it did not run git merge --abort and never says it ran it; the tests where the abort ran (failed_abort_elsewhere_is_merge_not_aborted, failed_check_after_the_abort_is_merge_not_aborted, abort_that_leaves_another_tip_is_merge_not_aborted) assert on err.to_string() that it ran it
    - merge_refused_beside_a_user_merge_of_the_tip_is_left_alone: the user's own merge of tip is in progress in the workspace worktree (a sibling of the worktree sync runs from), with a resolved, staged path; sync's real git merge refuses to start beside it; the outcome is Refused(OperationInProgress Merge), MERGE_HEAD still names tip, and the staged resolution is still in the index
    - replace_ref_written_during_the_fetch_does_not_change_the_merge: a replace ref of tip with another commit, written by the during_fetch wrapper, does not change the tree sync merges; the test reads the result with replace refs off
    - m4: the untracked refusal sentence claims only what git left unchanged (untracked_refusal_lists_the_paths_and_git_said updated to the new sentence; a sync test keeps proving each claim through untouched)
    - untracked_nested_repository_holding_no_written_path_is_not_listed: the merge brings a.txt, which collides with an untracked a.txt so git exits 2, and sub/new.txt, where sub/ is an untracked nested repository with no new.txt; the listing is exactly a.txt
    - untracked_nested_repository_holding_no_written_path_is_merged_into: the premise test. With only sub/new.txt incoming and sub/ a nested repository without it, git does not refuse and sync merges
  </behavior>
  <action>
Follow the conventions block; file the issues for M3, M4, m1, m4 and m6 first. Do M3 before M4:
both change the same failed_merge test cluster.

M3 (finding: the MergeNotAborted Display at src/git/mod.rs 519-531 always says wsx ran git merge
--abort in X, but the read and listing paths in failed_merge, src/sync/mod.rs 871-909, did not run
it, which prints a message that contradicts itself). Make the message true on each path. Suggested:
give MergeNotAborted a field saying whether the abort ran, so Display words the two cases apart;
keep the closing advice, git -C <worktree> status, on both. Update every constructor (failed_merge,
abort_and_verify, src/exit.rs near 374, and the src/git/mod.rs display tests near 954). RED: the
changed assertions on err.to_string(). Docs: the merge_not_aborted row at docs/sync.md:108 quotes
both forms. Commit.

M4 (finding: failed_merge treats a matching MERGE_HEAD as proof that sync started the merge. If the
user starts a manual merge of the same tip in the workspace worktree just before sync's git merge,
which then refuses to start, sync aborts the user's merge and discards the staged resolution.
docs/sync.md:35 promises sync aborts only a merge it started). Prove ownership from what sync's own
git merge child did, not from MERGE_HEAD alone. Fail-safe default: when ownership is not proven,
the merge is the user's. Refuse it as operation_in_progress, abort nothing, and leave the user's
worktree untouched in both worktrees. Do not parse git's stderr: it is locale-dependent.

Suggested evidence: git writes MERGE_MSG only once its merge has started, with the -m message
first. That holds for a conflict, a refusing pre-merge-commit hook and a failing signer. A merge
that refuses to start beside a pending one writes nothing. So the merge is sync's when MERGE_HEAD
names tip and MERGE_MSG's first line is exactly merge_message. This comes from the planner's
reading of git's merge code and is unverified; the own-merge tests below confirm it or refute it.
Leftover, which the docs must state: a hand-made merge of the same tip that uses sync's exact
message is taken as sync's. A prepare-commit-msg hook that rewrites MERGE_MSG makes sync's own
stopped merge count as the user's, which aborts nothing. A failed read of the evidence in another
worktree is merge_not_aborted, worded as in M3.

The existing fixtures make the "own" merge by hand (mid_merge_of_side runs git merge --no-edit
side), so under the new rule they are the user's. Change them so an "own" merge is made the way
sync's merge makes it, keep a_merge_wsx_did_not_start_is_never_aborted as the user's-merge control,
and rename own_merge_is_judged_by_merge_head_not_by_exit_code to
own_merge_is_judged_by_what_its_merge_left_not_by_exit_code. These must pass after the fix:
own_conflict_elsewhere_is_aborted, the hook-refused and failing-signer tests in both the sibling
and the own worktree, and own_merge_aborted_elsewhere_before_its_judgement_is_git_failure. Update
the failed_merge doc comment and docs/sync.md line 35 (how sync knows the merge is its own) and
Limits. Commit.

m1 (finding: a replace ref installed mid-run is honoured by git merge but not by the ancestry
checks at src/git/merge.rs ~280 and ~410 and src/sync/mod.rs ~781, so sync can record content it
never merged). Run the merge child with replace refs disabled. Suggested: the NO_REPLACE_OBJECTS
argv prefix history_read already uses, put in front of the merge argv. git exports it to the
merge's hooks, which the docs Limits must say. Apply the same prefix to the merged_tree child, so
the untracked listing models the same merge. An environment variable may be dropped for a child
aimed at a sibling worktree (merge_in's doc comment: git's --local-env-vars). If you use one, prove
it reaches a merge run from a sibling worktree. Write the replace ref through the during_fetch
wrapper, after the up-front replace-ref refusal. RED: the merged tree holds the replacement's
content. Commit.

m4 (finding: the untracked-file refusal, src/sync/report.rs ~190 and docs/sync.md:91, says git
changed nothing, but git wrote ORIG_HEAD). Make the claim true, for example that git changed no
file in the worktree and did not move the workspace branch. Each claim the sentence makes must be
checked by a test: untouched already checks the file and the branch. RED: the updated report test
asserting the new sentence. Update docs/sync.md:91 to the same words. Commit.

m6 (finding: collides, src/git/merge.rs 569-575, blames an untracked nested repository sub/ that
holds no colliding path; list it only when git would refuse it). First measure git: the premise
test shows git writes sub/new.txt into a nested repository that lacks it. If the premise test
fails because git refuses that merge, record its output in the SUMMARY, report m6 as not
reproduced, leave collides unchanged, keep neither m6 test, and drop both m6 names from the verify
loop (say so in the SUMMARY). Otherwise, suggested rule: a
nested-repository entry, ending in "/", collides when the merge writes the directory's own path as
a file, or when a path the merge writes under it already exists on disk (lstat in the worktree).
untracked_file_in_a_nested_repository_is_refused must stay green. RED: the listing includes sub/.
Update docs/sync.md:91, which says when a nested repository is listed. Commit.

Then run scripts/check.sh all and gate on its exit code.
  </action>
  <verify>
    <automated>for t in sync::tests::merge_head_read_failure_elsewhere_is_merge_not_aborted sync::tests::pending_operation_read_failure_elsewhere_is_merge_not_aborted sync::tests::unmerged_listing_failure_elsewhere_is_merge_not_aborted sync::tests::failed_abort_elsewhere_is_merge_not_aborted sync::tests::failed_check_after_the_abort_is_merge_not_aborted sync::tests::abort_that_leaves_another_tip_is_merge_not_aborted sync::tests::merge_refused_beside_a_user_merge_of_the_tip_is_left_alone sync::tests::a_merge_wsx_did_not_start_is_never_aborted sync::tests::own_conflict_elsewhere_is_aborted sync::tests::own_merge_is_judged_by_what_its_merge_left_not_by_exit_code sync::tests::hook_refused_merge_is_aborted_in_sibling sync::tests::failing_signer_merge_is_aborted_in_sibling sync::tests::replace_ref_written_during_the_fetch_does_not_change_the_merge sync::report::tests::untracked_refusal_lists_the_paths_and_git_said sync::tests::untracked_nested_repository_holding_no_written_path_is_not_listed sync::tests::untracked_nested_repository_holding_no_written_path_is_merged_into sync::tests::untracked_file_in_a_nested_repository_is_refused; do scripts/check.sh test -E "test(=$t)" || exit 1; done && ! rg -q 'git refused before changing anything' docs/sync.md && scripts/check.sh all # rg gate [HEAD=present EXPECT==absent @a3b7715]</automated>
  </verify>
  <done>Five issues filed with Attribution; M3, M4, m1, m4 and m6 each committed as fix(07.1): ... (#N) with RED recorded in the SUMMARY (the m6 premise test recorded as a premise, the M4 own-merge evidence stated); the listed tests pass; the untracked sentence no longer claims git changed nothing; scripts/check.sh all exits 0.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 3: Model, guard and worktrees: guard bypass (M2), dangling workspace symref (m2), symref advice (m3), second holders (m5)</name>
  <files>src/model/mod.rs, src/guard/mod.rs, src/sync/mod.rs, src/git/mod.rs, src/exit.rs, docs/sync.md, docs/exit-codes.md</files>
  <read_first>src/model/mod.rs lines 603-672 and 769-812 and 3449-3530; src/guard/mod.rs lines 120-145 and 736-790; src/sync/mod.rs lines 236-292, 540-650, 1169-1240, 1440-1600; src/git/mod.rs lines 465-500 and 775-800; docs/sync.md lines 98-106</read_first>
  <behavior>
    - workspace_branch_equal_to_a_missing_base_ref_is_an_error (model): develop_as_workspace, wsx.baseRef=develop, refs/remotes/origin/develop deleted; resolve gives workspace_is_integration, not base_ref_missing
    - workspace_branch_equal_to_a_missing_base_ref_refuses_the_push (guard): the same fixture with the push remote configured; guard::run on a stdin line pushing refs/heads/develop to origin returns Err with kind workspace_is_integration and exit class 4 (before the fix the push passes as the exempt workspace push)
    - dangling_symbolic_workspace_branch_is_refused: refs/heads/workspace/dev is a symbolic ref to a missing ref; sync fails with kind symbolic_ref, class refused (exit 5)
    - symbolic_workspace_branch_advice_keeps_the_branch: refs/heads/workspace/dev is a symbolic ref to a branch that holds a commit; sync refuses symbolic_ref; the test runs the advice exactly as printed; the workspace branch is then a regular ref at that commit and the next sync does not refuse symbolic_ref
    - workspace_branch_rebased_in_another_worktree_is_checked_out_twice: one worktree has the workspace branch checked out and another, detached, is mid-rebase of it; sync fails checked_out_twice naming both
    - stale_second_holder_is_stale_worktree: a live holder plus a second holder whose directory is gone (or git marks prunable); sync fails stale_worktree naming the stale one and git worktree prune
  </behavior>
  <action>
Follow the conventions block; file the issues for M2, m2, m3 and m5 first. Do m2 before m3: both
produce SymbolicRef for the workspace branch.

M2 (finding: with wsx.sourceBranch equal to wsx.baseRef and the integration tracking ref absent,
model::build at src/model/mod.rs ~639 returns BaseRefMissing before the equality check. guard::run,
src/guard/mod.rs 133-204, holds that error and exempts a push of that branch to its push remote).
Compare the configured branch names before integration() resolves the tip. When wsx.baseRef is
set and equals the workspace branch, raise WorkspaceIsIntegration with the full ref the rung would
read, before any ref lookup can fail. The guard then refuses before stdin, because only
is_missing_integration errors are held. These must stay green:
inferred_workspace_branch_equal_to_the_integration_branch_is_not_configured (guard and model) and
workspace_branch_equal_to_the_integration_branch_refuses_the_push. The fixture needs a configured
push remote so the exemption would apply (see no_push_remote_exempts_nothing and the PUSH_REMOTE
key in src/model/mod.rs). RED: the guard test gets Ok where it expects workspace_is_integration.
Update the build doc comment and docs/sync.md:100: the guard refuses it whether or not the
integration ref exists. Commit.

m2 (finding: a dangling symbolic workspace ref gets workspace_branch_missing, exit 4, from model
resolution at src/model/mod.rs ~633, instead of symbolic_ref, exit 5, from src/sync/mod.rs ~290).
Fix it in sync so check and the guard keep their behaviour: when model::resolve fails with
WorkspaceBranchMissing, sync checks refs/heads/<branch> with refuse_symbolic, after the lock, as
the non-dangling case is checked now. A symbolic ref becomes SymbolicRef; anything else returns the
original error. RED: kind workspace_branch_missing where symbolic_ref is expected. docs/sync.md:105
and docs/exit-codes.md:20 already name a symbolic workspace branch; adjust them only if the wording
needs it. Commit.

m3 (finding: the symbolic_ref advice for the workspace ref, git update-ref --no-deref -d
refs/heads/<ws>, at src/git/mod.rs 483-499 and docs/sync.md:105, deletes the workspace branch).
Give advice that leaves a usable workspace branch. SymbolicRef needs to know that the ref is the
workspace branch: add a field, and update src/exit.rs near 358 and the display tests near 779. The
advice that keeps the branch is git update-ref --no-deref refs/heads/<ws> <target>: update-ref
resolves the target name to its commit, and --no-deref replaces the symbolic ref with a regular
one. Verify that against git in the test. A dangling target has no commit to keep. For it, the
advice tells the user to point the branch at a commit they choose, and does not delete the branch.
The record and the local integration branch keep today's delete advice. RED: after the printed
advice runs, the workspace branch no longer exists. Update docs/sync.md:105 for both advice forms.
Commit.

m5 (finding: in checked_out_twice and holder_of, src/sync/mod.rs 542-621, a detached worktree
mid-rebase of the workspace branch, read through rebasing_branch from rebase-merge/head-name, is
ignored, so sync can merge into a branch another worktree is rebasing. A prunable or missing second
holder should get stale_worktree advice (git worktree prune), not checked_out_twice; these are
review items IN-02 and IN-03). In holder_checks, count as holders the entries on the branch and
the detached entries that are not prunable, whose directory exists and that are rebasing the
branch. If any holder is prunable or its directory is gone, return StaleWorktree for it first.
Then more than one live holder is CheckedOutTwice. Update the holder_checks doc comment, which
says a detached entry never counts. Reach the two-holder states with git worktree add --force, and
reuse the rebasing fixture from integration_branch_being_rebased_is_not_moved. Two REDs: sync
merges, or refuses with some other kind, where checked_out_twice is expected; and checked_out_twice
where stale_worktree is expected. Update docs/sync.md:101-102. Commit.

Then run scripts/check.sh all and gate on its exit code. Run graphify update . (graphify-out is
gitignored, nothing to commit). Remove every scratch path on your list. Write the SUMMARY.
  </action>
  <verify>
    <automated>for t in model::tests::workspace_branch_equal_to_a_missing_base_ref_is_an_error guard::tests::workspace_branch_equal_to_a_missing_base_ref_refuses_the_push guard::tests::workspace_branch_equal_to_the_integration_branch_refuses_the_push guard::tests::inferred_workspace_branch_equal_to_the_integration_branch_is_not_configured sync::tests::dangling_symbolic_workspace_branch_is_refused sync::tests::symbolic_workspace_branch_is_refused sync::tests::symbolic_workspace_branch_advice_keeps_the_branch git::tests::symbolic_ref_names_the_target_and_the_fix sync::tests::workspace_branch_rebased_in_another_worktree_is_checked_out_twice sync::tests::stale_second_holder_is_stale_worktree sync::tests::workspace_branch_checked_out_twice_is_an_error sync::tests::missing_holder_is_stale_worktree exit::tests::exit_codes_doc_lists_every_class_and_kind; do scripts/check.sh test -E "test(=$t)" || exit 1; done && scripts/check.sh all</automated>
  </verify>
  <done>Four issues filed with Attribution; M2, m2, m3 and m5 each committed as fix(07.1): ... (#N) with RED recorded; the listed tests pass; scripts/check.sh all exits 0; the scratch directory is gone; the SUMMARY is written.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| user-writable refs → sync | The record ref, its reflog, replace refs and symbolic refs are writable by the user or any tool, mid-run included |
| user worktree state → sync | MERGE_HEAD, MERGE_MSG, rebase state and worktree registrations can change between sync's checks and its merge |
| git config → guard / sync | wsx.sourceBranch, wsx.baseRef and i18n.* settings change what the guard and sync read |
| printed advice → user's shell | Commands wsx prints are pasted into a shell |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-07.1-22 | Elevation of privilege | guard::run with sourceBranch == baseRef, tracking ref absent (M2) | high | mitigate | Task 3: equality raised in model::build before integration() resolves; guard test asserts workspace_is_integration and exit 4 |
| T-07.1-23 | Tampering | failed_merge aborting a user's merge (M4) | high | mitigate | Task 2: ownership from sync's own merge child; when not proven, refuse and abort nothing; test asserts MERGE_HEAD and the staged resolution survive |
| T-07.1-24 | Denial of service | rewrite override deadlock (M1) | medium | mitigate | Task 1: printed override appends a non-sync entry when the record already holds the tip; the carry-over is bounded; three tests run the printed command |
| T-07.1-25 | Spoofing | a user write judged sync-written, or a sync write judged the user's (M1, m7) | medium | mitigate | Task 1: carry-over only on sync's bounded entry; --encoding=none; a user write with sync's exact reason is still carried (existing test kept) |
| T-07.1-26 | Tampering | replace ref written mid-run (m1) | medium | mitigate | Task 2: merge and merged_tree children run with replace refs off; test reads the result with replace refs off |
| T-07.1-27 | Tampering | merge into a branch another worktree is rebasing (m5) | medium | mitigate | Task 3: rebasing detached holders counted; checked_out_twice refusal |
| T-07.1-28 | Tampering | symbolic_ref advice deleting the workspace branch (m3) | medium | mitigate | Task 3: advice that replaces the symref with a regular ref; test runs the printed advice |
| T-07.1-29 | Tampering | printed commands carrying ref names and messages | low | mitigate | Conventions: every interpolated value goes through shell_word or shell_path; no command printed when quoting cannot carry it |
| T-07.1-30 | Repudiation | messages that misstate what wsx did (M3, m4, m6) | low | mitigate | Task 2: each claim asserted on err.to_string() or the rendered report and checked against the repository state |
| T-07.1-SC | Tampering | npm/pip/cargo installs | high | mitigate | No package installs planned; any Cargo.toml change must pass scripts/check.sh deps (cargo-deny) |
</threat_model>

<verification>
- `scripts/check.sh all` exits 0 at the final commit, gated on its exit code.
- Every new test was run alone with the one-test gate before its fix and failed on its intended
  assertion. Guard and premise tests are named as such, each with its hand mutation or premise
  evidence recorded.
- `test "$(git log --format=%s a3b7715..HEAD | rg -c '^fix\(07\.1\): .*\(#[0-9]+\)$')" -ge 11` # [HEAD=absent EXPECT>=11 @a3b7715]
- Each referenced issue has an Attribution section (`gh issue view <N> --json body`).
- docs/sync.md quotes every changed Display string verbatim; docs/exit-codes.md matches the kind
  table (exit::tests::exit_codes_doc_lists_every_class_and_kind).
</verification>

<success_criteria>
- All eleven findings fixed, or m7 recorded as not reproduced with the flag added for parity, each
  with its RED evidence and its own commit naming an attributed issue.
- The M1 mechanism, and whether git reflog write exists at git 2.54, stated in the SUMMARY.
- The M4 ownership evidence stated in the SUMMARY, with its remaining case written in docs/sync.md Limits.
- No change to bin/wsx or tests/sandbox.sh, no new dependency, no set_var.
- Scratch paths removed and confirmed gone.
</success_criteria>

<output>
Create `.planning/quick/261207-ses-fix-external-review-findings-m1-m4-m1-m7/261207-ses-SUMMARY.md` when done. One section per finding:
issue number, RED command and failing assertion text, fix commit, docs changed. Also the M1
mechanism, the m7 reproduction status, the negative controls for the guard tests, the final
scripts/check.sh all exit code, and the scratch cleanup.
</output>
