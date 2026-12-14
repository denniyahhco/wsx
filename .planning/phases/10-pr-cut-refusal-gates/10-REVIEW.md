---
phase: 10-pr-cut-refusal-gates
reviewed: 2026-12-14T00:47:31Z
depth: deep
files_reviewed: 31
files_reviewed_list:
  - docs/cut.md
  - docs/json/README.md
  - docs/json/cut.v2.schema.json
  - src/check/mod.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/backup.rs
  - src/cut/mod.rs
  - src/cut/record.rs
  - src/cut/report.rs
  - src/cut/shared.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/range.rs
  - src/git/replay.rs
  - src/git/transaction.rs
  - src/git/worktrees.rs
  - src/model/manifest.rs
  - src/model/mod.rs
  - src/sync/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/check.rs
  - tests/harness/contract.rs
  - tests/harness/cut.rs
  - tests/harness/fixture.rs
  - tests/harness/oracle.rs
  - tests/harness/outcome.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/scenario.rs
findings:
  critical: 0
  warning: 2
  info: 7
  total: 9
  necessity: 0
status: issues_found
---

# Phase 10: Code Review Report

**Reviewed:** 2026-12-14T00:47:31Z
**Depth:** deep
**Files Reviewed:** 31
**Status:** issues_found

## Summary

The review covered the Phase 10 diff from `ac88de9` to `14e92f3` on `feature/phase-10`: Gate A,
Gate B (`src/cut/shared.rs`), fidelity checks 1 and 2, the personal-path audit, `--force` with
backup refs, `--allow-incomplete`, the holder check (D-04), the `wsx-cut 1` record additions,
the `shared` manifest keyword, and the cut v2 JSON schema. The review traced each call chain
from `cut::run` into `git/range.rs`, `git/merge.rs`, `git/replay.rs`, `git/transaction.rs` and
`git/worktrees.rs`.

Git 2.56.1 was used to confirm four assumptions the code relies on:

- `option no-deref` + `update` replaces a symbolic ref and leaves its target alone.
- `rev-list --first-parent W ^S` excludes every commit reachable from S through any parent.
  Without this, `outside_source` in Gate B would be wrong.
- `git branch -f` refuses a branch listed in another worktree's `rebase-merge/update-refs`.
- Git's own `update-refs` step checks the old value, so a branch moved during the rebase keeps
  its new value.

No finding is a blocker. The publish transaction does its compare-and-swap correctly, aborts by
drop, and reads the refs back after a lost reply. Gate B's fork-point and cut-range rules match
D-13 V1 with direct-only declarations. A `wsx land` merge declaration never authorizes, because
`first_parent_changes` passes `--no-merges`. Check 1's trial pick and check 2's rename linkage
match D-05 and D-15. There are two Warnings:

- The D-04 holder check misses a branch held by `rebase --update-refs`, which git's
  `branch -f` refuses.
- The `--allow-incomplete` blank check accepts some whitespace-only reasons, which D-06 says
  are a usage error.

The Info items are diagnostic, JSON-contract and edge-case gaps.

Not verified: this review did not run `scripts/check.sh all`. The test suite's pass state comes
from the phase artifacts, not from this review.

Necessity: the rubric was read. Every candidate guard either crosses a trust boundary (refs,
hooks, config, files another process can change) or is a test seam, so there are no necessity
findings.

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: The holder check misses a PR branch held by `rebase --update-refs` in another worktree

**File:** `src/cut/mod.rs:1318-1333` (with `src/git/worktrees.rs:319-335`)
**Issue:** `pr_branch_holder` claims to see holders "the way git's own `branch -f` refusal sees
it (D-04)". It checks three things:

- a worktree's HEAD branch;
- `rebase-merge/head-name` and `rebase-apply/head-name` (`rebasing_branch`);
- `BISECT_START`.

Git also refuses `branch -f` for a branch listed in `rebase-merge/update-refs`, which an
in-progress `git rebase --update-refs` (or an `update-ref` todo line) writes for every branch in
the rebased stack.

Reproduced on git 2.56.1: with `topic` stopped mid-rebase under `--update-refs` and `pr` in the
stack, `git branch -f pr main` fails with "cannot force update the branch 'pr' used by worktree
at ...". wsx would see no holder and replace `pr`. Git's `update-refs` step does check the old
value, so the cut's branch is not overwritten. Instead the user's rebase ends with "Failed to
update the following refs with --update-refs: refs/heads/pr" and leaves the stack half-updated.

This breaks the D-04 contract and the guide's claim that cut refuses a worktree "rebasing" the
branch (`docs/cut.md`, `pr_branch_checked_out` row). It also misses PRCUT-06's intent not to
disturb another checkout's operation.
**Fix:** In `pr_branch_holder`, also treat a worktree as holding `pr_ref` when its
`rebase-merge/update-refs` lists `pr_ref`. The file's lines come in groups of three: ref, then
old id, then new id. Add a `Repo::rebase_update_refs(git, worktree)` beside `rebasing_branch`:

```rust
// in pr_branch_holder, for a non-prunable entry whose directory exists:
|| repo.rebase_update_refs(git, &entry.path)?.iter().any(|name| name == pr_ref)
```

Run it for attached entries too: git checks update-refs whatever HEAD is. Add a
`cut_refuses_a_pr_branch_in_a_rebase_update_refs_stack` contract with a control that has the
same stack but no `--update-refs`.

### WR-02: The `--allow-incomplete` blank check accepts vertical tab and Unicode whitespace

**File:** `src/cli/mod.rs:592-599`
**Issue:** D-06 says "An empty or whitespace-only reason is a usage error (exit 2)", and
`docs/cut.md` says "The reason must contain a character other than whitespace". The check uses
`u8::is_ascii_whitespace`, which excludes U+000B (vertical tab) by definition and does not
consider any non-ASCII whitespace. A reason of `"\v"`, `"\u{a0}"` or `"\u{3000}"` therefore
passes. It is then recorded in the cut record's `reason` line and printed beside each left-out
commit as an empty-looking or escaped string (`\u{b}`). The record then fails to say why the
commits were left out, which is the reason D-06 requires one. `tests/cli.rs` covers only `""`
and `" \t "`.
**Fix:** Decide on Unicode whitespace for valid UTF-8 and fall back to a byte check that
includes VT:

```rust
let blank = match reason.to_str() {
    Some(text) => text.chars().all(char::is_whitespace),
    None => reason.as_bytes().iter().all(|b| b.is_ascii_whitespace() || *b == b'\x0b'),
};
```

Add `tests/cli.rs` cases for `"\x0b"` and `"\u{3000}"`.

## Info

### IN-01: The Gate A refusal still tells the user to declare paths when the real cause is being behind

**File:** `src/cut/report.rs:330-349`
**Issue:** When `behind` is true, the message is "...declare each as only <path> to keep it
personal or shared <path> to publish it; the workspace branch is behind ...: run wsx sync
first". In the Pitfall 3 case (`cut_suggests_sync_when_the_workspace_is_behind_the_integration_ref`),
the listed `README.md` is a file upstream deleted. Following the first half of the advice and
writing `only README.md` would turn a shared file personal. The sync hint is also the last
clause, after the advice that does harm.
**Fix:** When `behind`, lead with the sync instruction and drop or soften the declare advice.
For example: "...: <paths>; the workspace branch is behind <ref>: run wsx sync first, then
declare any path still listed".

### IN-02: `--force` prints its discard block before checks that can still refuse

**File:** `src/cut/mod.rs:743-750, 838-851`
**Issue:** `report::print_diagnostics(&discard_block)` writes "--force discards N commits from
..." to stderr before `prepare_ref_transaction`. After that write, the cut can still refuse:

- with `pr_branch_checked_out` (holder appeared after prepare);
- with `pr_branch_exists` / `changed_during_cut` (prepare or commit lost the race);
- with a git failure.

The user then sees a discard announcement followed by a refusal, and nothing was discarded.
D-03 requires printing before publishing, but it does not require printing before the last
check.
**Fix:** Print the block after the post-prepare holder and upstream rechecks and just before
`transaction.commit()`. Or reword it as "--force will discard ...".

### IN-03: The `refused` schema leaves success-only members unconstrained

**File:** `docs/json/cut.v2.schema.json` (the `refused` definition's `replaced_tip`,
`backup_ref`, `discarded`, `left_out`, `landed` and `incomplete_reason`)
**Issue:** The refused variant pins `pr_tip` and `record` to `null` and `replayed`, `dropped`,
`already_applied`, `skipped_merges` and `modified_changes` to `maxItems: 0`. The six Phase 10
success-only members use the same types as the `cut` variant. Their own description says
`replaced_tip` is "null when ... refused before publishing", and the code never sets any of them
on a refusal. A consumer that validates against v2 cannot rely on that, and a regression that
leaked them into a refusal would still validate.
**Fix:** Before the v2 pin is published, constrain them in `refused` the way the older members
are: `{"type": "null"}` for `replaced_tip`, `backup_ref` and `incomplete_reason`, and
`"maxItems": 0` for `discarded`, `left_out` and `landed`. A committed schema never changes, so
do this before v2 leaves the branch, or record it for v3.

### IN-04: The Gate A refusal reports `source_branch` and `source_tip` as null even though both were read

**File:** `src/cut/mod.rs:434-471`
**Issue:** `source` and `source_tip` are resolved at lines 438-448. Gate A then returns at line
470, before line 476 copies them into the report. An `unclassified_path` refusal in JSON
therefore says `"source_branch": null, "source_tip": null` for an attached source. That matches
a detached refusal, so a consumer cannot tell the two apart. The schema allows null, so this is
a fidelity gap rather than a contract break.
**Fix:** Set `report.source_branch` and `report.source_tip` right after `Report::new`, before
Gate A.

### IN-05: `wsx check` still suggests only `only <path>` for an undeclared addition

**File:** `src/check/mod.rs:264-279` (hint text in `src/check/report.rs:45`, outside this
phase's file list)
**Issue:** D-14 makes a `shared` entry an equal way to classify an added path, and
`unclassified_additions` accepts it. The `wsx check` hint still prints "(declare: only <path>)",
which is pinned in `tests/harness/check.rs` (`UNDECLARED_SRC_WSX`). For a path meant to be
published, that hint is the wrong choice: it makes the path personal, and Gate B then refuses
it. Cut's own Gate A message does offer both keywords.
**Fix:** Change the hint to "(declare: only <path> or shared <path>)" and update the
`UNDECLARED_SRC_WSX` expectation.

### IN-06: A forced cut whose backup name nests inside another branch's backup fails with a git error, not a refusal

**File:** `src/cut/backup.rs:58-62`, `src/cut/mod.rs:904-934`
**Issue:** `backup_name` returns the plain name when it nests inside a taken ref, "and the
transaction's `create` refuses it". For PR branch `x@<stamp>/y` with an existing
`refs/wsx/backup/x@<stamp>`, prepare fails. The `Err` arm sees the branch and record unchanged
and returns `Err(error)`, which is exit 6 `git_failed`. `--force` can then never succeed for
that branch until an unrelated backup is deleted, and `docs/cut.md` mentions only the
`-2`/`-3` suffixes. The names involved are contrived, so this is Info.
**Fix:** In `docs/cut.md`, document that a backup name nesting inside an existing backup ref
fails. Or detect the case before publishing and refuse with a named reason.

### IN-07: Gate B does not treat a file that replaces a base directory as a new path

**File:** `src/cut/shared.rs:95-111`
**Issue:** `new_paths` keeps a differing path only when `lookup_paths(base, path)` is `None`.
`lookup_paths` returns tree entries (lines 171-172 match `MODE_TREE`). So a PR that replaces the
base directory `docs/` with a file `docs` publishes `docs` without any `shared` entry, because
the path exists at base as a tree. Check 2 passes too when a pick touched `docs`. Whether that
counts as "new" under D-13 is a judgment call, since the root name already exists upstream. The
rule is not documented either way.
**Fix:** Count a path as new unless the base holds a non-tree entry at it:
`entry.is_none_or(|e| e.mode == MODE_TREE)`. Or document that a type change at an existing name
is not an addition.

---

_Reviewed: 2026-12-14T00:47:31Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
