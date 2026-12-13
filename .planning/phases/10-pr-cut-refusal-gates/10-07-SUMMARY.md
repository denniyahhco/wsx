---
phase: 10-pr-cut-refusal-gates
plan: 07
subsystem: cut
tags: [rust, pr-cut, force, backup-ref, ref-transaction, harness, tdd]
requires:
  - phase: 10-pr-cut-refusal-gates (plan 10-06)
    provides: "Existing, Publish, RefUpdate::Update, the PR preflight, pr_branch_holder and the lost-reply recovery the forced publish extends"
  - phase: 10-pr-cut-refusal-gates (plan 10-03)
    provides: "cut JSON v2 members replaced_tip, backup_ref and discarded, already in docs/json/cut.v2.schema.json"
provides:
  - "src/cut/backup.rs: BACKUP_PREFIX (b\"refs/wsx/backup/\"), stamp(SystemTime) -> YYYYMMDDTHHMMSSZ, backup_name(pr, stamp, taken)"
  - "--force on wsx cut (cut spec flags [ALLOW_DIRTY_FLAG, FORCE_FLAG]); Request.force and Request.now"
  - "Publish::Force { old_tip, old_record: Option<ObjectId> } and FORCE_REASON: one transaction updating the PR branch, updating or creating the record, creating the backup at the old tip"
  - "Existing::forcible for the five forcible refusals; their messages end with the --force hint"
  - "report::discard_block and print_diagnostics; the verdict line 'wsx cut: backup B holds the old tip T'"
  - "Harness: {stamp} placeholder in RefExpect names (compare_refs, with_rust_refs)"
affects: [10-08, 10-12, docs/cut.md, pr-cut --force scenarios]
actuals:
  tokens: 11625
  tasks: 2
  commits: 4
plan_head_before: 05f077fa9fcb68c6601bbc169ee06f8fcacdabf3
plan_head_after: 5c432a985906af23d3b86ed3cd16b56707faefa9
tech-stack:
  added: []
  patterns:
    - "A forced replace is a third Publish variant: the preflight returns it instead of a forcible refusal, and the publish transaction is built from it"
    - "What --force discards is read after every gate and printed before the transaction; the report carries it only on success"
    - "A clock-stamped ref name is pinned in harness scenarios with {stamp}"
key-files:
  created:
    - src/cut/backup.rs
  modified:
    - src/cut/mod.rs
    - src/cut/report.rs
    - src/cli/commands.rs
    - src/cli/mod.rs
    - tests/cli.rs
    - tests/harness/contract.rs
    - tests/harness/outcome.rs
    - tests/harness/cut.rs
key-decisions:
  - "backup_name returns the plain name at once when it lies inside a taken ref: the suffix adds no '/', so no suffix gets out, and the transaction's create refuses it (the planned unbounded loop would hang)"
  - "A lost reply of a forced publish with nothing moved (branch at its old tip, record at its old value or absent, backup absent) is the commit's own git failure, mirroring 10-06; otherwise changed_during_cut"
  - "An empty discard set prints no block; the backup ref is still written"
  - "report.discarded is set only when the forced cut publishes, so a refused or failed forced cut reports discarded []"
  - "The discard block's ordering is pinned against a failed transaction (git wrapper exits 61 on FORCE_REASON), because a block printed after the transaction inside cut::run would still precede the verdict"
patterns-established:
  - "Force contract tests share backup_refs, is_backup_stamp, force_discard_fixture and force_discard_block"
  - "assert_checked_out_with runs the holder assertion with any cut arguments"
requirements-completed: []
coverage:
  - id: D1
    description: "wsx cut --force replaces an existing PR branch that refuses for a forcible reason and writes refs/wsx/backup/<pr>@<YYYYMMDDTHHMMSSZ> at the old tip in the same transaction as the PR branch and record (D-02, D-03)"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_force_replaces_a_branch_and_keeps_a_backup"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_force_writes_the_backup_in_the_publish_transaction"
        status: pass
    human_judgment: false
  - id: D2
    description: "Before the publish, --force prints each commit reachable from the old tip and not from the new replay; the report and JSON repeat them with the backup ref and the replaced tip, and the verdict names the backup"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_force_lists_the_commits_it_discards"
        status: pass
    human_judgment: false
  - id: D3
    description: "--force never gets past a holder or an unknown record version, and on the exact recorded result it is the D-01 replace with no backup"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_a_pr_branch_checked_out_elsewhere_even_with_force"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_unknown_record_version_even_with_force"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_force_on_the_recorded_result_writes_no_backup"
        status: pass
    human_judgment: false
  - id: D4
    description: "Backup stamp is UTC basic ISO 8601 from the system clock; a taken name gets -2, -3, ...; a nested name is skipped"
    requirement: "PRCUT-08"
    verification:
      - kind: unit
        ref: "src/cut/backup.rs#cut::backup::tests::stamp_matches_utc_vectors"
        status: pass
      - kind: unit
        ref: "src/cut/backup.rs#cut::backup::tests::a_taken_name_gets_the_next_suffix"
        status: pass
      - kind: unit
        ref: "src/cut/backup.rs#cut::backup::tests::a_nested_name_is_skipped"
        status: pass
      - kind: unit
        ref: "src/cut/backup.rs#cut::backup::tests::a_name_inside_a_taken_ref_is_left_to_the_transaction"
        status: pass
    human_judgment: false
  - id: D5
    description: "The five forcible refusals end with the --force hint; both harness pins carry it byte for byte; the cut usage line shows [--force]; {stamp} matches clock-stamped ref names"
    requirement: "PRCUT-08"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_refuses_an_existing_pr_branch"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::existing_pr_branch_with_extra_commits::rust"
        status: pass
      - kind: integration
        ref: "tests/harness/cut.rs#cut::recut_replaces_the_recorded_result::rust"
        status: pass
      - kind: integration
        ref: "tests/cli.rs#cut_with_two_names_exits_with_usage"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_with_an_invalid_name_is_a_usage_error_before_the_repository_is_read"
        status: pass
      - kind: integration
        ref: "tests/harness/outcome.rs#outcome::rust_refs_match_a_stamped_ref_name"
        status: pass
    human_judgment: false
duration: 53min
completed: 2026-12-13
status: complete
---

# Phase 10 Plan 07: wsx cut --force with an atomic backup ref Summary

**`wsx cut --force` now replaces an existing PR branch that refuses as `no_record`, `commits_on_top`, `rewritten`, `other_source` or `malformed_record`. One `update-ref` transaction (`FORCE_REASON`) moves the branch, updates or creates its record, and creates `refs/wsx/backup/<pr-branch>@<YYYYMMDDTHHMMSSZ>[-N]` at the old tip. Before the transaction it prints every commit it discards. The report, the JSON and the verdict name the discarded commits, the backup ref and the replaced tip. A holder or an unknown record version still refuses with `--force`, and `--force` on the exact recorded result is the plain D-01 replace, which writes no backup.**

## Performance

- **Duration:** 53 min
- **Started:** 2026-12-13T20:48:41Z
- **Completed:** 2026-12-13T21:41:32Z
- **Tasks:** 2 (both TDD; Task 1 a tracer)
- **Files modified:** 9 (1 created)

## Working tree

- `git rev-parse --show-toplevel`: `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`
- `git rev-parse --abbrev-ref HEAD`: `feature/phase-10`
- I ran the orchestrator's root-pin guard (`gsd-root-pin.sh`, exit 0) before the first edit and before every commit. Every commit went through `git -C /var/home/denniyahh/Github/wsx/.worktrees/phase-10` with normal hooks, and gitleaks found no leaks.
- The 10-01 precondition was met. 10-CONTEXT.md records that the owner chose `iso-basic-at` for 10-01 Task 2, and that D-02, D-04, D-06, D-08 and the malformed-record settlement are kept, with nothing overruled.

## Accomplishments

- **backup.rs:**
  - `stamp` takes whole UTC seconds from `epoch_seconds(now)` and uses the days-from-civil inverse (Hinnant's `civil_from_days`, no crate).
  - `backup_name` builds `refs/wsx/backup/<pr>@<stamp>`. While that name is taken or has a taken ref inside it, it tries `-2`, `-3` and so on.
  - `taken` is `list_refs(BACKUP_PREFIX)`.
- **Preflight (D-02):** a forcible refusal becomes `Publish::Force { old_tip, old_record }` when `request.force` is set. `old_record` is the record ref's id when the ref exists and `None` otherwise. The holder check, the nested-name blocker and `unknown_record_version` all run on paths that never reach the forcible branch. On an exact match the result is still `Publish::Replace`.
- **Forced transaction (D-03):**
  - `update refs/heads/<pr> NEW OLD_TIP`
  - `update refs/wsx/cut/<pr> NEW OLD` (or `create`)
  - `create <backup> OLD_TIP`
  - All three go in one `prepare_ref_transaction` call. Upstream config is checked only on a create (D-17), as before.
- **Recovery:**
  - Lost reply: success only when all three refs are direct refs at their new values. Nothing moved is the git failure itself. Anything else is `changed_during_cut`.
  - Failed prepare: `changed_during_cut` when the branch or record no longer holds its read value. Otherwise it is the git failure.
- **Discards:** `range_commits(old_tip, [new_tip])` runs after Gate B and before the record blob. Before `prepare_ref_transaction`, stderr gets `wsx cut: --force discards N commit(s) from PR:` and then one `wsx cut:   FULL_ID SUBJECT` line per commit (subject through `quoted`). `report.discarded`, `backup_ref` and `replaced_tip` are set on success.
- **Verdict:** `wsx cut: replaced ...`, then `... moved from OLD to NEW`, then `wsx cut: backup B holds the old tip OLD`.
- **Hint:** the five forcible messages end with `; use --force to replace it, keeping its commits under refs/wsx/backup/`. `appeared_during_cut`, `changed_during_cut`, holders and unknown versions do not.
- **CLI:** the usage line is `usage: wsx cut [--scope <scope>] [--allow-dirty] [--force] [<pr-branch>] [--json]`, rendered from the CommandSpec and pinned byte-identically in `tests/cli.rs` and `tests/harness/contract.rs`.
- **Harness:**
  - `{stamp}` in a `RefExpect` name matches 8 digits, `T`, 6 digits, `Z`, then an optional `-N`. `compare_refs` resolves it against the first got name it matches that no earlier entry took. `with_rust_refs` uses it to replace a listed entry.
  - Both existing-branch pins carry the hint.

## Task Commits

1. **Task 1 (tracer): `--force` replaces a hand-made PR branch and keeps a backup**
   - RED `c0023d1` test(10-07): pin wsx cut --force with a backup ref
   - GREEN `e6493fd` feat(10-07): add wsx cut --force with an atomic backup ref
2. **Task 2: discard reporting, atomicity, and refusals even with `--force`**
   - RED `6915a8a` test(10-07): pin force reporting and its refusals
   - GREEN `5c432a9` feat(10-07): report what --force discards and keeps

**Plan metadata:** the docs(10-07) commit that carries this file.

## TDD Gate Compliance

| Task | RED | GREEN | REFACTOR |
|------|-----|-------|----------|
| 1 | `c0023d1` | `e6493fd` (descends from RED) | none needed |
| 2 | `6915a8a` | `5c432a9` (descends from RED) | none needed |

**RED 1:** the target was `contract::cut_force_replaces_a_branch_and_keeps_a_backup`. Evidence is in `target/gsd/10-07-red-evidence.json`, and the verdict was **`RED_EVIDENCE_OK`**. Nextest exited 100. wsx exited 2 with `cut takes [<pr-branch>] besides --json, got 2 arguments`, because `--force` was not a cut flag and was read as a second operand. The exit assertion at contract.rs:564 failed with left `Some(2)`, right `Some(0)`. Semantic assessment: the fixture and the hand-made branch were set up, so this is the planned assertion. It is not a compile, fixture, setup or timeout fault. `cut_with_two_names_exits_with_usage` and the contract usage test were also red at this commit, because both CUT_USAGE pins already expected `[--force]`.

**Mutation 1 (planned), killed:** I dropped the backup `Create` from the forced updates. The RED test then exited **100** at contract.rs:3816 with left `0`, right `1`: no backup ref (`target/gsd/10-07-mutation1.log`). I restored the file and checked it by sha256.

**Tracer feedback gate:** the run was interactive, `end-of-phase`, with automated-only verify. Both Task 1 verify commands were re-run on the committed tree and exited 0: "Tracer verified end-to-end — expanding".

**RED 2:** the target was `contract::cut_force_lists_the_commits_it_discards`. Evidence is in `target/gsd/10-07-red-evidence-2.json`, and the verdict was **`RED_EVIDENCE_OK`**. Nextest exited 100. The wrapped forced cut exited 6 with `git_failed` as expected, but its stderr had only the wrapper's failure line and no discard block. The assertion "the block precedes the publish transaction" at contract.rs:3923 failed. Semantic assessment: every fixture step succeeded (first cut, two reviewer commits, the source amend) and the transaction was reached, so this is the planned failure, since Task 1 computes no discards. Also red at this commit, as planned: `cut_refuses_an_existing_pr_branch` (suffix), `outcome::rust_refs_match_a_stamped_ref_name` (left `[RefSet]`) and `cut_refuses_a_record_ref_that_names_no_blob` (its assertion now expects the hint). Four guard tests passed at RED, because Task 1 already provided their behavior: `cut_force_writes_the_backup_in_the_publish_transaction`, the two "even with force" refusals, and `cut_force_on_the_recorded_result_writes_no_backup`.

**Mutation 2 (planned), killed:** I printed the discard block after the transaction. `contract::cut_force_lists_the_commits_it_discards` then exited **100** on the ordering assertion, because the failed-transaction run printed no block (`target/gsd/10-07-mutation2.log`). I restored the file and checked it by sha256.

## Verify Gates

- Task 1: `test "$(gsd_run check tdd-red-evidence target/gsd/10-07-red-evidence.json --raw --pick verdict)" = RED_EVIDENCE_OK` exited 0. The loop over the seven named tests, one per command, exited 0. The two extra backup unit tests also pass alone.
- Task 2: the RED evidence check for `-2` exited 0. The loop over the nine named tests exited 0, and so did `contract::cut_refuses_a_record_ref_that_names_no_blob` and `contract::cut_force_replaces_a_branch_and_keeps_a_backup`.
- **Final gate:** `scripts/check.sh all > target/gsd/10-07-all.log 2>&1` **exited 0**. The last line is `==> check.sh: all OK`, and nextest reported `1786 tests run: 1786 passed (4 slow), 28 skipped`. It ran on the tree committed as `5c432a9`, and sha256 checks showed no edit between the run and the commit.
- Wide discovery run, not a gate: `scripts/check.sh test -E 'test(/cut/)'` gave 234/234 after Task 1.
- Acceptance checks:
  - `src/cut/backup.rs` holds `b"refs/wsx/backup/"` (`grep -c` = 1).
  - `git diff --exit-code 05f077f -- docs/json/cut.v2.schema.json bin/wsx tests/sandbox.sh tests/oracle Cargo.toml Cargo.lock` exited 0.
  - Both CUT_USAGE lines are byte-identical and contain `[--allow-dirty] [--force] [<pr-branch>]`.
  - The forced PR update, record update or create, and backup create are one `updates` vector passed to the single `prepare_ref_transaction` call in `run`.
  - Both cut.rs pins end with `keeping its commits under refs/wsx/backup/\n`, and their hint sits unbroken on one source line.
- Known-failing tests between commits: only the two RED commits (`c0023d1`, `6915a8a`), each red by design until its GREEN.

## Files Created/Modified

- `src/cut/backup.rs` (new): `BACKUP_PREFIX`, `stamp`, `civil_from_days`, `backup_name`, and five unit tests.
- `src/cut/mod.rs`:
  - `mod backup`, `FORCE_REASON`, `Request.force` and `Request.now`, `Publish::Force`, `Existing::forcible`.
  - The forcible branch of `preflight`, the forced transaction, the discard read and print, the forced lost-reply and failed-prepare recovery, the report fields and the order doc.
- `src/cut/report.rs`: `FORCE_HINT`, `discard_block`, `print_diagnostics`, the backup verdict line and the hint in `existing_message`.
- `src/cli/commands.rs`: the cut spec takes `FORCE_FLAG`.
- `src/cli/mod.rs`: `--force` is passed through `run_cut` and `cut_here`, which sets `now: SystemTime::now()`.
- `tests/cli.rs`: CUT_USAGE.
- `tests/harness/contract.rs`:
  - CUT_USAGE.
  - Seven tests: `cut_force_replaces_a_branch_and_keeps_a_backup`, `cut_force_lists_the_commits_it_discards`, `cut_force_writes_the_backup_in_the_publish_transaction`, `cut_force_on_the_recorded_result_writes_no_backup`, `cut_refuses_a_pr_branch_checked_out_elsewhere_even_with_force`, `cut_refuses_an_unknown_record_version_even_with_force`, and the hint assertion in `cut_refuses_an_existing_pr_branch`.
  - Helpers: `assert_checked_out_with`, `backup_refs`, `is_backup_stamp`, `force_discard_fixture` and `force_discard_block`.
- `tests/harness/outcome.rs`: `{stamp}` matching (`ref_name_matches`, `is_stamp_with_counter`) in `compare_refs` and `with_rust_refs`, the RefExpect doc, and `rust_refs_match_a_stamped_ref_name`.
- `tests/harness/cut.rs`: the two rust_stderr pins re-copied from runs, with the hint.

## Decisions Made

See key-decisions in the frontmatter. In short:
- A name inside a taken ref is left for the transaction to refuse.
- After a lost reply, nothing moved means a git failure.
- An empty discard set prints no block.
- `discarded` is set only on success.
- The ordering is pinned against a failed transaction.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] `backup_name`'s counter loop could never end**
- **Found during:** Task 1 GREEN
- **Issue:** the plan's loop skips a name that "lies inside" a taken ref. The suffix `-N` adds no `/`, so a name inside a taken ref stays inside it for every N. For example, PR branch `x@S/y` with backup `refs/wsx/backup/x@S` taken, or any hand-made `refs/wsx/backup/feature` with a `feature/*` PR. The loop would run forever and hang `wsx cut --force`.
- **Fix:** `backup_name` returns the plain name at once in that case, and the transaction's `create` refuses it (a git failure, nothing written). It applies the skip-and-suffix loop only to equal names and names with a taken ref inside them. I added `a_name_inside_a_taken_ref_is_left_to_the_transaction` and `a_free_name_is_the_plain_name`, which the plan does not list.
- **Files modified:** src/cut/backup.rs
- **Commit:** e6493fd

**2. [Interpretation] After a lost reply of a forced publish, nothing moved is the git failure**
- The plan's context says "otherwise PrBranchExists with existing changed_during_cut". I kept 10-06's rule for the case where nothing moved: branch at its old tip, record at its old value (or still absent), backup absent. That case returns the commit's own error, so the cut does not claim the branch changed. No test drives a forced lost reply; see Known gaps.
- **Commit:** e6493fd

**3. [Interpretation] The ordering assertion uses a failed transaction**
- A block printed after the transaction but still inside `cut::run` comes before the verdict, so "block before verdict" alone would not kill the planned mutation. `cut_force_lists_the_commits_it_discards` first runs the forced cut with a git wrapper that exits 61 on `FORCE_REASON`, and requires the block to be on stderr. It then checks the successful run's block-before-verdict order and the backup verdict line. Mutation 2 shows the first check catches the mutation.
- **Commit:** 6915a8a

**4. [Interpretation] Empty discards print nothing, and `discarded` is set only on success**
- When the old tip is an ancestor of the new replay, a forced cut discards nothing, so no `discards 0 commits` header is printed. The backup is still written. A forced cut that refuses or fails reports `discarded: []`, because nothing was discarded.
- **Commit:** 5c432a9

**5. [Test adjustment] `cut_refuses_a_record_ref_that_names_no_blob` asserted `ends_with("is not a cut record")`**
- The hint now follows that text, so the assertion is `contains("is not a cut record;")`. Its behavior check is unchanged.
- **Commit:** 6915a8a

---

**Total deviations:** 5 (1 bug fix, 3 interpretations, 1 test adjustment). **Impact on plan:** behavior is as planned, and `--force` can no longer hang on a nested backup name.

## Issues Encountered

- `commit_lines` prints abbreviated ids, so the first GREEN run listed short ids. `discard_block` now takes each full id from `discarded`, as `skipped_commits` does.
- RED evidence lives under the gitignored `target/gsd/`, as the plan directs, as in 10-04 through 10-06.
- A one-off shell mistake (`source` on a markdown reference) left a background shell that I killed. No repository state was involved.

## Known gaps

- No test drives a lost acknowledgment of a forced publish. The recovery code mirrors the tested replace path. A `CUT_WITHOUT_ACK` wrapper on `FORCE_REASON` would cover it in 10-08 or later.
- `docs/cut.md` does not describe `--force`, the backup namespace or the hint. 10-12 owns docs/cut.md.

## Known Stubs

None added. The 10-03 stubs remain: refusal `fix` is null for every kind (WINDOWS.md entries 7 and 8).

## Threat Flags

None new. These threats are mitigated as registered:
- T-10-21: the backup is created in the same transaction, and the failed-transaction test shows nothing is written.
- T-10-22: the `-N` loop skips taken and nested names, and a name inside a taken ref is refused by the create, never overwritten.
- T-10-23: holder and unknown-version refusals are evaluated before `--force` applies, with "even with force" tests.
- T-10-SC: no dependency change.

## User Setup Required

None.

## Next Phase Readiness

Ready for 10-08:
- `--force` is on the CLI.
- `{stamp}` lets scenarios pin `refs/wsx/backup/<pr>@{stamp}`.
- The two existing-branch pins already carry the hint.
- PRCUT-08 stays open until 10-08 and 10-12, which also declare it, finish.

## Self-Check: PASSED

- All 9 created or modified files exist on disk, and so do both RED evidence files, both mutation logs and the gate log.
- Commits c0023d1, e6493fd, 6915a8a and 5c432a9 are ancestors of HEAD.
- `git rev-list --count 05f077f..HEAD` = 4.
- `target/gsd/10-07-red-evidence.json` and `-2.json` each classify `RED_EVIDENCE_OK`.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-13*
