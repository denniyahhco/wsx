# Phase 10: PR cut refusal gates - Pattern Map

**Mapped:** 2026-12-13
**Files analyzed:** 30 (6 new, 24 modified)
**Analogs found:** 28 / 30 (2 partial: fork-point/introduction scan, backup stamp formatting)

Line numbers are from `feature/phase-10` at `53df2e7`. Every analog path below is git-tracked
(`git ls-files` checked: 33/33). D-11..D-18 govern over D-07, D-09 and D-10: there is **no
`check::run` call in the cut**. PRCUT-09 is Gate A (before the fetch) plus Gate B (after the
replay), both reading `shared` entries.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `src/cut/mod.rs` (M) | orchestrator | request-response, gate sequence | itself: `run` L225-533, `preflight_branch` L658-676 | exact |
| `src/cut/record.rs` (M) | model / codec | transform (encode/parse) | itself: `encode` L34-59, `parse` L92-159 | exact |
| `src/cut/report.rs` (M) | presenter | transform (human + JSON) | itself: `message` L159-257, `json` L302-396, doc test L404-476 | exact |
| `src/cut/backup.rs` (NEW) | utility | transform (stamp, free name) | `src/git/staleness.rs::epoch_seconds` L119; `TempWorktree::create` free-name loop `src/cut/mod.rs` L852-877; `lies_inside` L678-682 | partial (no date formatter exists) |
| `src/cut/preflight.rs` (NEW, optional split) | service | request-response (ref + blob reads) | `preflight_branch` `src/cut/mod.rs` L658-676; `holders` `src/worktree/rm.rs` L318-334 | role-match |
| `src/cut/audit.rs` (NEW, optional split) | service | batch read | `check_ref` `src/guard/mod.rs` L348-353 | exact |
| `src/cut/fidelity.rs` (NEW, optional split) | service | batch read + set diff | `own_merge_paths` `src/cut/mod.rs` L609-636 | exact |
| `src/cut/shared.rs` (NEW, Gate A/B + authorization) | service | batch read + classify | `check::evaluate`/`undeclared` `src/check/mod.rs` L235-282; `Repo::first_parent_line` `src/git/patches.rs` L35-45 | partial (fork point and introduction scan are new) |
| `src/git/transaction.rs` (M) | plumbing | ref write | itself: `RefUpdate` L23-53 | exact |
| `src/git/merge.rs` (M, `trial_pick`) | plumbing | git read | `Repo::merge_tree` L475-514 | exact |
| `src/git/merge.rs` or `replay.rs` (M, base-side rename read) | plumbing | git read | `Repo::renames_and_copies` `src/git/replay.rs` L150-177 + `parse_path_moves` L316-339 | exact |
| `src/git/worktrees.rs` (M, bisect read) | plumbing | file read | `Repo::rebasing_branch` L319-335, `REBASE_HEAD_NAMES` L403 | exact |
| `src/model/manifest.rs` (M) | parser | transform | itself: `EntryKind` L19-25, `keyword` L228-244, `overlap` L201-205 | exact |
| `src/model/mod.rs` (M) | model | predicate | `Model::is_modified` L943-948 | exact |
| `src/check/mod.rs` (M, DIV-01/02) | service | pure evaluate | itself: `undeclared` L264-276, `judge_entry` L291-312, `distinct_entries` L276-283 | exact |
| `src/cli/commands.rs` (M) | config | data table | `CommandSpec` for `Rm`/`Cut` L117-135 | exact |
| `src/cli/mod.rs` (M) | controller | request-response | `run_cut` L551-630, dispatch L73-81 | exact |
| `docs/json/cut.v2.schema.json` (NEW) | contract | config | `docs/json/rm.v2.schema.json` (precedent commit `6a05545`) | exact |
| `docs/json/README.md` (M) | doc | — | row L17-18; precedent `6a05545` | exact |
| `docs/cut.md` (M) | doc | — | itself: usage L8-12, record L61-89, refusal table L96-106, limits L123-146 | exact |
| `tests/harness/action.rs` (M) | test model | — | `Action::Cut` L42-48, Display L162-178 | exact |
| `tests/harness/rust.rs` (M) | test adapter | — | `wsx_argv` L59-73; argv table L307-340 | exact |
| `tests/harness/oracle.rs` (M) | test adapter | — | `Action::Cut { allow_dirty: true, .. }` → `not_implemented` L280-285 | exact |
| `tests/harness/fixture.rs` (M) | test fixture | — | `ManifestKind` L74-87, `with_manifest_entry` L144-147, `write_devflow_files` L371-387 | exact |
| `tests/harness/outcome.rs` (M, backup name) | test matcher | — | `{id}` placeholder `LinePiece::AnyId` L1440-1480; `compare_refs` L1332-1358 | role-match |
| `tests/harness/cut.rs` (M) | test scenarios | — | `existing_pr_branch_with_extra_commits` L1141-1189, `scoped_and_unscoped_commits` L1312-1369, `modified_path_listed` L1958-1983, registry L2107-2128 | exact |
| `tests/harness/contract.rs` (M) | contract tests | — | `SCHEMA_PINS` L5513-5523; cut helpers L37-192; `a_refused_cut_still_sweeps_leftovers` L1463 | exact |
| `tests/harness/check.rs` (M, DIV-01 `shared`) | test scenarios | — | `stale_only` L557-575 | exact |
| `tests/cli.rs` (M) | CLI tests | — | `CUT_USAGE` L220, `assert_cut_scope_usage` L267-274 | exact |
| `.planning/REQUIREMENTS.md`, `.planning/ROADMAP.md` (M, D-18) | doc | — | CONF-01 L74, PRCUT-09 L120, DIV-01 L124; ROADMAP Phase 10 L513-525 (SC4 ~L522) | n/a (text) |

## Pattern Assignments

### `src/cut/mod.rs` (orchestrator, gate sequence)

**Analog:** itself. Every new gate follows the existing early-return shape.

**Refusal early-return** (L319-325, L357-360): every gate returns `Ok(Ok(report.refuse(...)))`,
never an `Err`. Errors are git/IO failures only.
```rust
if !renames.is_empty() {
    return Ok(Ok(report.refuse(Refusal::PersonalRename {
        commit: commit.id,
        renames,
    })));
}
```

**`Request` gains fields** (L47-54). Add `force: bool`, `allow_incomplete: Option<Vec<u8>>`,
`now: SystemTime` (Research Pattern 6: clock passed in so unit tests fix it; no runtime flag).
Unit-test constructor to update: `tests::cut` L968-978.

**`Refusal` + `kind()`** (L168-222). New variants go here; `kind()` may map several variants
to one name (precedent: `NothingToReplay | AlreadyInWorkspace => "nothing_to_replay"`,
`PrBranchBlocked | PrBranchHasUpstreamConfig => "pr_branch_blocked"`, L213-215).

**Gate insertion points in `run`:**
- Gate A (`shared` classification, D-12): after `protected_name_problem` (L251-256) and
  `Report::new` (L257). Research §Challenge 1 puts it before `sweep_leftovers` (L258) so it
  writes nothing, but SC4 only requires "before any replay" and `fetched: false`.
  `a_refused_cut_still_sweeps_leftovers` (contract L1463) pins that the sweep runs for a
  `pr_branch_exists` refusal, so keep the sweep before the PR preflight.
- PR preflight (D-01..D-04): replaces `preflight_branch` call L270-272. The upstream-config
  check L273-275 becomes create-only (D-17), so move it inside the "PR absent" branch.
- Fidelity check 1 (D-05): after selection (L379-382), before `TempWorktree::create` (L385).
- Audit (D-08), Gate B (D-13), check 2 (D-15): after `let Some(tip) = tip` (L443-446), before
  `write_replay_blob` (L448). `temp` is dropped on early return (`Drop for TempWorktree`
  L906-912), so refusing here removes the worktree.
- `--force` discard list: `repo.range_commits(git, &old_tip, &[tip.clone()])` before publish.

**Publish transaction** (L464-514). Today two `Create`s; generalise to `Create`/`Update` by
the preflight result, plus `Create` of the backup ref under `--force`:
```rust
let updates = [
    RefUpdate::Create { name: pr_ref.clone(), new: tip.clone() },
    RefUpdate::Create { name: record_ref.clone(), new: record.clone() },
];
report.stale_records_removed = remove_stale_records(repo, git, &cwd, record_ref)?;
#[cfg(test)]
tests::inject(tests::Stage::BeforePublish);
match repo.prepare_ref_transaction(git, &cwd, Some(RECORD_REASON), &updates) {
    Ok(transaction) => {
        // A prepared hook may have changed the effective branch config.
        if git.branch_has_merge_config(worktree, pr_branch)? {   // -> create only (D-17)
            return Ok(Ok(report.refuse(Refusal::PrBranchHasUpstreamConfig)));
        }
        if let Err(error) = transaction.commit() { /* lost-reply recovery L486-503 */ }
    }
    Err(error) => { /* L507-512: PR ref appeared -> PrBranchExists { appeared_during_cut } */ }
}
```
After `prepare`, also re-check holders (D-04), as rm does with `require_still_held`
(`src/worktree/rm.rs` L340-357). Lost-reply recovery (L486-503) must compare the PR ref to the
new tip, the record to the new record and (with `--force`) the backup to the old tip
(Research Pattern 6). `RECORD_REASON` L43 reads "create"; a re-cut needs its own reason text.

**Stale-record transaction** (`remove_stale_records` L536-581) is the analog for
`Verify`/`VerifyAbsent` around absent names and for `lies_inside` nesting (L548-550).

**Unit-test pattern** (L914-1123): `cut_fixture` (L949-966), thread-local `Stage` hook
(L925-947) for race injection, `publish_before_cut` (L1029-1042). Add a `Stage` after the
strip if the audit gets a unit-level injection (Research Code Examples). Note: `cut_fixture`
writes `only notes` and root files `first`, `second`; under Gate B these refuse unless the
fixture's `.wsx.conf` also declares them `shared` (Research: 2 unit tests fail closed).

---

### `src/cut/record.rs` (codec, transform)

**Analog:** itself.

**Encode** (L34-59): fixed header, optional `scope`, then one line per entry, C-quoted text via
`c_quote`:
```rust
if let Some(scope) = scope {
    writeln!(text, "scope {}", String::from_utf8_lossy(&c_quote(scope)))
        .expect("writing to a String");
}
for entry in entries {
    match entry {
        Entry::Pick(pick) => writeln!(text, "pick {} {}", pick.source, pick.commit),
        Entry::Drop(id) => writeln!(text, "drop {id}"),
        Entry::Applied(id) => writeln!(text, "applied {id}"),
    }
    .expect("writing to a String");
}
```
Add `Entry::LeftOut(ObjectId)` / `Entry::Landed(ObjectId)` (Research Pitfall 7: keyword
`left-out`, hyphenated, because `parse` splits keyword and value on the first space) and an
optional `reason <c-quoted>` line. `Entry::skipped` (L19-25) supplies report kind words.

**Parse position rules** (L125-148): `scope` accepted only `if line == 6`; any unknown keyword
is `Malformed(line)`. A `reason` line needs an equally fixed position (line 6 with no scope,
line 7 after `scope`). Keep version `1` (D-06 confirmed by Research: never released).

**Remove** the three `cfg_attr(not(test), expect(dead_code, reason = "read by wsx cut --force in
phase 10"))` attributes (L63-66, L78-81, L88-91) once `parse` is called from the preflight.

**Tests** (L161-235): `a_written_record_parses_back` round-trip, `parse_refuses_*`. Add a v1
record without the new lines parsing unchanged, and a proptest per rust-verification skill
(proptest config pattern: `src/model/manifest.rs` L334-347).

---

### `src/cut/report.rs` (presenter, transform)

**Analog:** itself.

**Human message per refusal** (L159-257): one `match` arm per variant, paths always through
`quoted()` (L15-17), joined with `", "`:
```rust
Refusal::UnresolvedConflict { commit, subject, paths, .. } => format!(
    "cannot replay {commit} {}: unresolved conflict in {}",
    quoted(subject),
    paths.iter().map(|path| quoted(path)).collect::<Vec<_>>().join(", "),
),
```
Reason text (`--allow-incomplete`) goes through `safe_diagnostic` (L20-30) for display.

**Verdict lines** (`cut_verdict` L125-157): extra lines appended with
`write!(verdict, "\n{PREFIX}...")`. Precedent for listed items: `modified` (L144-147) and
`removed stale cut record` (L148-155). Use the same for old/new tips, backup ref, left-out
commits with reason, discarded commits. "created" in the verdict needs a "replaced" variant
for re-cut/force.

**JSON payload** (L302-396): refusal object always carries `kind, message, commit, paths,
renames, aborted, fix` (L327-335); new fields must be added to the refusal object and/or the
top-level list and to `cut.v2.schema.json` in the same commit. Helpers: `id`, `id_list`,
`byte_list`, `maybe_bytes`, `maybe_id` (L289-299, L339-340).

**Doc test** (L404-476): repoint `CUT_SCHEMA` (L405) to `cut.v2.schema.json`; add each new
variant to the `kinds` array (L410-447), so `docs/cut.md` and the v2 `kind` enum must list it.

---

### `src/cut/backup.rs` (NEW utility, transform)

**Analogs:** `epoch_seconds` (`src/git/staleness.rs` L119-124) for whole seconds; the
free-name loop in `TempWorktree::create` (`src/cut/mod.rs` L852-877); `lies_inside`
(`src/cut/mod.rs` L678-682) for the nested-name skip.

```rust
pub(crate) fn epoch_seconds(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_secs()).map_or(i64::MIN, |secs| -secs),
    }
}
```
```rust
for index in 0_u64.. {
    let path = root.join(format!("{pid}-{index}"));
    match path.symlink_metadata() {
        Ok(_) => continue,
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        ...
    }
```
No date formatter exists in `src/` (grep for `civil`/`%Y` empty): implement days-from-civil
by hand. Format and vectors are fixed by Research Pattern 6: `refs/wsx/backup/<pr>@<YYYYMMDDTHHMMSSZ>`,
collisions `-2`, `-3`, ...; vectors `0 -> 19700101T000000Z`, `951782400 -> 20000229T000000Z`,
`1797163200 -> 20261213T120000Z`, `4107542399 -> 21000228T235959Z`. Existing refs come from
one `repo.list_refs(git, &[b"refs/wsx/backup/".to_vec()])` (pattern: `remove_stale_records`
L544). Add a `BACKUP_PREFIX` constant beside `CUT_RECORD_PREFIX` (`src/model/mod.rs` L551-553),
which documents the prefix with its trailing slash.

---

### `src/cut/preflight.rs` (NEW optional split; or inline in `mod.rs`)

**Analogs:** `preflight_branch` (`src/cut/mod.rs` L658-676), `read_ref`
(`src/sync/mod.rs` L230-240), rm's `holders` (`src/worktree/rm.rs` L318-334).

```rust
fn preflight_branch(repo: &Repo, git: &Git, pr_ref: &[u8]) -> Result<Option<Refusal>, Error> {
    if read_ref(repo, git, pr_ref)?.is_some() {
        return Ok(Some(Refusal::PrBranchExists { appeared_during_cut: false }));
    }
    for record in repo.list_refs(git, &[b"refs/heads/".to_vec()])? {
        if lies_inside(&record.name, pr_ref) || lies_inside(pr_ref, &record.name) { ... }
    }
    Ok(None)
}
```
Read PR ref and record ref together with one `repo.list_refs(git, &[pr_ref, record_ref])`
(pattern: lost-reply read L486). Record blob: `repo.read_blobs(git, &[id])`
(`src/git/trees.rs` L145) then `record::parse`. Pruned recorded tip: check
`repo.objects_present` (`src/git/range.rs` L160) before `repo.is_ancestor`
(`src/git/merge.rs` L81-106, exits 128 on a missing object; Research Pitfall 2).

Holder predicate (D-04, Research Pattern 7). rm's version:
```rust
for entry in worktrees {
    if entry.branch.as_deref() == Some(full_ref)
        || sync::is_rebasing(repo, git, entry, full_ref)?
    {
        holders.push(entry);
    }
}
sync::refuse_stale_holders(repo, &holders)?;
```
Differences for the cut: a prunable entry on the branch is a holder (refuse, not
`StaleWorktree` error); add a bisect check. `sync::is_rebasing` (`src/sync/mod.rs` L735-746)
skips prunable and missing directories by design, so the prunable case must come from
`entry.branch` alone. `WorktreeEntry` fields: `src/git/worktrees.rs` L20-32.

---

### `src/cut/audit.rs` (NEW optional split, PRCUT-04)

**Analog:** guard's range read, `src/guard/mod.rs` L348-353, reused unchanged:
```rust
let ids = repo.range_commits(git, &tip, &bounds(&update, &model.integration.tip))?;
let range: Vec<(ObjectId, Vec<Vec<u8>>)> = repo
    .commit_paths(git, &ids)?
    .into_iter()
    .map(|(commit, entries)| (commit, judged_paths(entries)))
    .collect();
```
For the cut: `range_commits(git, &tip, std::slice::from_ref(&base))`, filter with
`model.is_personal`. `commit_paths` uses `PATHS_ARGS` (`src/git/range.rs` L52-69: `-z`,
`--no-renames`, `--no-relative`, `--no-ext-diff`, `--no-textconv`), which is 06 D-07. Audit
git's `base..tip`, never wsx's pick list (Research: a hook rewrote the base commit).
`judged_paths` is `pub` in `crate::guard` (L381).

---

### `src/cut/fidelity.rs` (NEW optional split, D-05 check 1 and D-15 check 2)

**Analog:** `own_merge_paths` (`src/cut/mod.rs` L609-636): merge-tree, then tree diff, then
personal filter, then set logic over `BTreeSet`:
```rust
let AutomaticMerge { tree, conflicted_paths } = repo.merge_tree(git, first, second)?;
let mut own = repo.differing_tree_paths(git, &tree, merge)?;
own.retain(|path| !model.is_personal(path));
let conflicts: BTreeSet<_> = conflicted_paths.into_iter().collect();
```
Check 1 (D-05): left-out set from `repo.replay_range(git, &source_tip, &[&model.workspace_tip,
&base])` (the unscoped bounds already built at L295) minus selected, non-merge, with a
non-personal `changed_paths`. Per commit: `trial_pick` (below); accounted iff no non-personal
conflicted path and `differing_tree_paths(base, tree)` has no non-personal path.
Check 2 (D-15): `changed = differing_tree_paths(base, tip)`; `touched` = union of `changed`
already computed per selected commit in the selection loop (L343, stored in `selected`
L368); `explained = touched ∪ renamed_to`; refuse `changed − explained` (non-personal).

---

### `src/cut/shared.rs` (NEW, Gate A, Gate B, authorization; D-11..D-13)

**Analogs:** `check::undeclared` for the classification shape; `first_parent_line` for the
trusted line; `read_blobs` + `manifest::parse` for historical manifests.

Classification shape (`src/check/mod.rs` L264-276):
```rust
fn undeclared(model: &Model, change: &TreeChange) -> Option<ProblemKind> {
    match change.kind {
        ChangeKind::Added => {
            (!declared_only(model, &change.path)).then_some(ProblemKind::UndeclaredAdded)
        }
        ...
```
Gate A input is the same read `check::run` uses: `repo.tree_diff(&model.integration.tip,
&model.workspace_tip)` (`src/check/mod.rs` L127), `Added` entries only, skipping builtins
(L243-245). A path passes when `model.is_personal(path)` or `model.is_shared(path)`.

Trusted first-parent line (`src/git/patches.rs` L35-45):
```rust
pub fn first_parent_line(&self, git: &Git, tip: &ObjectId, not: &ObjectId)
    -> Result<Vec<ObjectId>, Error> {
    self.rev_list(git, &["--first-parent"], tip, std::slice::from_ref(not))
}
```
`rev_list` (L376-389) is private; a `rev-list --full-history W -- .wsx.conf` read and a
`--parents` read are new `pub(crate)` siblings using `rev_list_args` (L455-462) +
`history_read`. Historical manifest blobs: `repo.lookup_paths(git, &commit, &[MANIFEST_NAME])`
(`src/git/trees.rs` L97-102) then `repo.read_blobs`; a parse failure introduces nothing (fail
closed). Research §Strict fork-point rule validation steps 1-8 and Implementation notes give
the algorithm. **D-13 direct-only (D2-b)**: count only introductions by non-merge commits on
the first-parent line `T`; this was not prototyped and needs the control in Research
(landed-feature entry refuses; same entry committed directly passes).

Gate B new-path set: `differing_tree_paths(base, tip)` then `lookup_paths(base, ...)` to keep
paths absent on base (Research Implementation notes).

---

### `src/git/transaction.rs` (plumbing, ref write)

**Analog:** itself, `RefUpdate` L23-53:
```rust
pub enum RefUpdate {
    Verify { name: Vec<u8>, old: ObjectId },
    VerifyAbsent { name: Vec<u8> },
    Delete { name: Vec<u8>, old: ObjectId },
    Create { name: Vec<u8>, new: ObjectId },
}
impl RefUpdate {
    fn lines(&self) -> Vec<u8> {
        let (command, name, id) = match self {
            RefUpdate::Verify { name, old } => ("verify", name, Some(old)),
            ...
            RefUpdate::Create { name, new } => ("create", name, Some(new)),
        };
        let mut lines = format!("option no-deref\n{command} ").into_bytes();
        lines.extend_from_slice(name);
        if let Some(id) = id { lines.extend_from_slice(format!(" {id}").as_bytes()); }
        lines.push(b'\n');
        lines
    }
}
```
`Update { name, new, old }` emits two ids (`update <name> <new> <old>`), so the
`(command, name, Option<id>)` tuple must widen. No unit test of `lines()` exists today; Wave 0
asks for one. Integration-test pattern: `committing_a_prepared_transaction_applies_every_update`
(L410-441) with `repo_with_x` (L265-288) and `value` (L299-309); add a stale-old control like
`a_create_inside_an_existing_ref_name_fails_prepare` (L444-461, asserts `Some(128)`).

---

### `src/git/merge.rs` (plumbing, `trial_pick`)

**Analog:** `Repo::merge_tree` L475-514, copy wholesale and add `-X no-renames` and
`--merge-base=<parent>`:
```rust
let args = vec![
    "merge-tree".into(), "--write-tree".into(), "--no-messages".into(),
    "-z".into(), "--name-only".into(),
    first.to_string().into(), second.to_string().into(),
];
let (argv, output) =
    self.history_read_with(git, args, MERGE_DEADLINE, &[(LOCALE_VAR, OsStr::new("C"))])?;
let conflicted = match output.status.code() {
    Some(0) => false,
    Some(1) => true,
    status => return Err(Error::GitFailed { argv, status, stderr: output.stderr }),
};
let parsed = nul_fields(&output.stdout).and_then(|mut fields| { ... });
```
Tests: `merge_tree_returns_the_clean_merge_tree` (L2347-2368),
`merge_tree_preserves_a_conflicted_path_with_a_newline` (L2370-2390) with helpers `diverged`,
`source_and_clone`, `commit_file`. Add the landed / reverted / partial / superseded controls
from Research Pattern 4 (reverted must be a gap).

### Base-side rename read (Challenge 2 option B)

**Analog:** `Repo::renames_and_copies` (`src/git/replay.rs` L150-177) + `parse_path_moves`
(L316-339). Same argv family; differences: two tree-ish operands (`<S^> <base>`), drop `-C`,
`--find-copies-harder` and `--root`, add `--no-textconv --no-relative`; keep `-M -l0 -z
--name-status`. Keep only `action == "rename"` entries:
```rust
let action = match status {
    [b'R', score @ ..] if similarity_score(score) => "rename",
    [b'C', score @ ..] if similarity_score(score) => "copy",
    b"A" | b"D" | b"M" | b"T" => continue,
    _ => return None,
};
```
Test analog: `detects_renames_and_copies_with_raw_paths` (`src/git/replay.rs` L501). The
contract test `cut_follows_an_upstream_rename_of_a_shared_file` (contract L2732-2748) stays
unchanged and green.

---

### `src/git/worktrees.rs` (plumbing, bisect read for D-04)

**Analog:** `Repo::rebasing_branch` L319-335:
```rust
pub fn rebasing_branch(&self, git: &Git, worktree: &Path) -> Result<Option<Vec<u8>>, Error> {
    let git_dir = self.worktree_git_dir(git, worktree)?;
    for name in REBASE_HEAD_NAMES {
        let path = git_dir.join(name);
        match std::fs::read(&path) {
            Ok(mut content) => {
                if content.last() == Some(&b'\n') { content.pop(); }
                return Ok(Some(content));
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(source) => return Err(io_error("read", &path, source)),
        }
    }
    Ok(None)
}
```
A `bisecting_branch` reads `BISECT_START` (short name) and the caller compares
`refs/heads/` + content (Research A5). Test analog: `rebasing_branch_reports_a_head_name_it_cannot_read`
(L1027-1039). No bisect read exists anywhere in `src/` today.

---

### `src/model/manifest.rs` (parser)

**Analog:** itself.

Kind and keyword table (L19-25, L228-244):
```rust
fn keyword(text: &[u8]) -> Result<(EntryKind, &[u8]), Problem> {
    for (word, kind) in [
        (&b"only"[..], EntryKind::Only),
        (b"modified", EntryKind::Modified),
    ] { ... }
    Err(Problem::UnknownKind)
}
```
Overlap (L201-205), to narrow so `shared` vs `modified` may overlap and only `only` vs other
kinds refuses (Research candidate (a)):
```rust
entries.iter().find(|entry| {
    entry.kind != *kind && (covers(&entry.path, path) || covers(path, &entry.path))
})
```
Messages hard-code two kinds and must change: `Problem::UnknownKind` Display (L95-97,
`expected a comment or an "only <path>" or "modified <path>" line`) and `Problem::Overlap`
Display (L114-121, `a path cannot be both only and modified`). The overlap tests (L867-944)
assert the rendered string exactly, so new tests follow `assert_overlap`, for example
`only a\nshared a\n`. Rule tests follow `modified_line_follows_the_same_rules` (L748-750).
Round-trip proptest `any_git_path_round_trips` (L399-410) runs only on `only`; extend it to
`shared`.

---

### `src/model/mod.rs` (model predicate)

**Analog:** `Model::is_modified` L943-948:
```rust
pub fn is_modified(&self, path: &[u8]) -> bool {
    self.manifest.entries.iter()
        .any(|entry| entry.kind == EntryKind::Modified && covers(&entry.path, path))
}
```
`is_shared` must also return false when `is_personal` is true ("personal always wins", D-11).
Test analog: the `modified` model test around L5150-5176 (`model_with_manifest`).
`personal_paths` (L922-933) filters `EntryKind::Only` and needs no change.

---

### `src/check/mod.rs` (DIV-01 accepts `shared`; DIV-02 for `shared`)

**Analog:** itself. These sites match `EntryKind` exhaustively and fail to compile once
`Shared` exists: `judge_entry` (L300-307), `redundant_detail` (L317-321), test `kind_word`
(L391-396). These sites compare against `Only` with `==` and need a review:
`distinct_entries` (L280, `seen.insert((entry.kind == EntryKind::Only, ...))` folds `Shared`
into `Modified`), `carried_only_paths` (L167).

DIV-01 change point (`undeclared` L264-276): `ChangeKind::Added` passes when an `only` entry
or a `shared` entry covers the path. Unit-test pattern: `judge(&[(EntryKind::Modified,
b"README.md")], &changes, &none())` (L517-528) with `model_of` (L360-385).

**Schema consequence:** a new problem kind (for example a stale `shared` file entry, Research
§candidate (a) DIV-02 proposal) adds an enum value to `docs/json/check.v1.schema.json`
(`stale_only`/`stale_modified` at L208-209), which requires a `check.v2` plus a pin. Accepting
`shared` adds without a new kind needs no schema change. The planner settles this (D-14).

---

### `src/cli/commands.rs` (data table)

**Analog:** `Rm` and `Cut` entries L117-135:
```rust
CommandSpec {
    id: CommandId::Cut,
    name: "cut",
    schema_version: 1,                       // -> 2 (D-16)
    operands: &[],
    optional_operand: Some("pr-branch"),
    value_flags: &[(SCOPE_FLAG, "scope")],   // + (ALLOW_INCOMPLETE_FLAG, "reason")
    flags: &[ALLOW_DIRTY_FLAG],              // + FORCE_FLAG (already defined L33 for rm)
},
```
Flag constant pattern: L29-39 (`pub const SCOPE_FLAG: &str = "--scope";` with a doc line).
The usage line derives from this table, so `CUT_USAGE` in `tests/cli.rs` L220 and
`tests/harness/contract.rs` L43 change with it.

### `src/cli/mod.rs` (controller)

**Analog:** `run_cut` L551-630 and dispatch L73-81.
Dispatch reads flags and values like this:
```rust
(CommandId::Cut, [] | [_]) => run_cut(
    spec, &sinks,
    operands.first().map(OsString::as_os_str),
    flags.contains(&ALLOW_DIRTY_FLAG),
    values.iter().find_map(|(flag, value)| (*flag == SCOPE_FLAG).then_some(value.as_os_str())),
),
```
Empty or whitespace reason is a usage error before the repository is read, in the same way as
the scope check (L558-569):
```rust
if let Some(scope) = scope
    && (scope.is_empty() || scope.as_bytes().iter().any(|byte| byte.is_ascii_control() || ...))
{
    return usage_error(&Usage {
        problem: format!("invalid scope '{}'", shown(scope)),
        json_for: sinks.json.then_some(spec),
    });
}
```
`cut_here` (L623-650) builds `cut::Request`; add the new fields there. Value parsing refuses a
value that starts with `-` and `--flag=value` (L168-181, Research Pitfall 6). Document this or
accept it.

---

### `docs/json/cut.v2.schema.json` (NEW contract)

**Analog:** the `rm` v1→v2 precedent, commit `6a05545`. That commit changed:
`docs/json/README.md` (table row), the new `rm.v2.schema.json` (a copy of v1 with every
`"schema_version": {"const": 1}` changed to `2` and the enum extended), `src/cli/commands.rs`
(`schema_version: 2`), and `tests/harness/contract.rs` (pin row plus array length, and the
envelope assertion `json!(2)`). For cut: copy `docs/json/cut.v1.schema.json`. Change the
`schema_version` `const` occurrences at L76, L237 and L371, add
the new kinds to `$defs.refusal.properties.kind.enum` (L164-175) and add the new fields to
`$defs.refusal` (L152-201, `additionalProperties: false`) and/or `$defs.cut`. Do not edit
`cut.v1.schema.json` (pin `b0c38fbcb54a27c3861d88df4404ecfcafca7f80`).

### `tests/harness/contract.rs` (pins, usage, new contract tests)

**Pins** (L5513-5523):
```rust
const SCHEMA_PINS: [(&str, u32, &str); 9] = [   // -> 10
    ...
    ("rm", 2, "90b4fffbecbbdf44faa55571c5b342eead6f260c"),
    ("cut", 1, "b0c38fbcb54a27c3861d88df4404ecfcafca7f80"),
    // + ("cut", 2, "<git hash-object docs/json/cut.v2.schema.json>")
];
```
Contract helpers to reuse: `cut_fixture` (L49-56), `add_cut_source` (L58-68), `cut_commit`
(L421-427), `Contract::cut`/`cut_with_args` (L89-101), `cut_publishes_nothing` (L147-150),
`cut_temp_is_empty` (L132-145), `CUT_RECORD` (L40). Record-writing helper for the
unknown-version test: `write_cut_record` (`tests/harness/cut.rs` L39-57). Template for a
refused cut that pins the kind:
```rust
let (object, diagnostic) = contract.cut(CUT_PR, 1);
assert_eq!(object["refusal"]["kind"], "pr_branch_exists");
```
Under Gate B, fixtures that add new paths outside declared roots fail closed (Research lists
`.planningX/file`, `empty-message.txt` and others). Declare those roots per test and leave the
`contract()` preset alone.

---

### `tests/harness/action.rs`, `rust.rs`, `oracle.rs` (harness adapters)

**`Action::Cut`** (`action.rs` L42-48): add `force: bool` and `allow_incomplete: Option<String>`;
Display (L162-178) gains ` with --force` and ` with --allow-incomplete <reason>`, written the
same way as `allow_dirty` (L172-174).

**`wsx_argv`** (`rust.rs` L59-73), written the same way as `--allow-dirty`:
```rust
if *allow_dirty {
    push("--allow-dirty");
}
```
The argv table test (L307-340) needs rows for the new flags. Every existing `Action::Cut { .. }`
literal in `tests/harness/*.rs` gains the two fields (`topic_cut` L417-429, `phase_cut`
L432-443, `fork_phase_cut` L1406, `no_gsd_topic_cut` L1594, `rust_only_no_gsd_cut` L1807).

**Oracle** (`oracle.rs` L280-285): the new flags map to `not_implemented`:
```rust
Action::Cut { allow_dirty: true, .. } => not_implemented(
    action,
    "cut-pr-branch.sh refuses dirty trees without an override",
),
```
The catch-all arm (L286-298) destructures `allow_dirty: false`. Add `force: false,
allow_incomplete: None` to it, so the oracle path stays exhaustive.

---

### `tests/harness/fixture.rs` (`shared` per case)

**Analog:** `ManifestKind` (L74-87) and `with_manifest_entry` (L144-147):
```rust
pub enum ManifestKind { Only, Modified }
impl ManifestKind {
    fn keyword(&self) -> &'static [u8] {
        match self { ManifestKind::Only => b"only", ManifestKind::Modified => b"modified" }
    }
}
```
**Trap:** `write_devflow_files` (L371-387) appends `extra` to both `.wsx.conf` **and**
`.workspace-divergence`. The oracle's `check-workspace-divergence.sh` refuses unknown kinds
(L43-46: `unknown line kind '$KIND'`), so a `Shared` entry must go to `.wsx.conf` only. The
oracle cut script ignores non-`only` kinds (`tests/oracle/cut-pr-branch.sh` L120-126), so cut
scenarios with oracle sides are safe either way. Do not change the presets (Research: preset
text and fixture hashes are pinned, for example `signing::sync_merge_signed::oracle`).

### `tests/harness/outcome.rs` (backup ref name)

**Analog:** the `{id}` placeholder in blob lines (`LinePiece::AnyId`, L1440-1480). Ref-set
comparison is exact by name (`compare_refs` L1332-1358), so a timestamped backup name needs
either a name placeholder there or a fixed clock. The binary has no clock flag (09 D-21), so
the harness takes the placeholder. Assert the backup's tip with `Tip::SameAs(<tag on old
tip>)` (L104, compared at L1417-1431).

---

### `tests/harness/cut.rs` (scenarios)

**Scenario shape to copy:** `existing_pr_branch_with_extra_commits` (L1141-1189): `fixed(case,
expected, recorded, defect)` plus `.rust_stderr(...)` plus `.control(Role::Counterpart, ...)`
plus `.harn06(CaseKind::...)`. Its `rust_stderr` (L1174) changes to the D-02 "no record"
message. Fixture steps to reuse: `phase_with_existing_pr` (L1106-1130), `write_cut_record`
(L39-57), `advance_and_fetch` (L403-414), `commit_files` (L389-400).

**Per-case manifest:** `modified_path_listed` (L1958-1962):
```rust
let case = Case {
    config: RepoConfig::devflow().with_manifest_entry(ManifestKind::Modified, b"README.md"),
    ..topic_cut(topic_changes_modified_readme)
};
```
**Record expectations:** `topic_cut_record_with` (L1642-1659) and `phase_cut_record`
(L255-274) build `Tip::Blob` lines with `{ref:...}`; extend them with `reason ...`,
`left-out ...` and `landed ...` lines.

**Enable PRCUT-05** (registry L2107-2128):
```rust
scoped_and_unscoped_commits: oracle, rust = "Rust side not enabled until phase 10";
// -> scoped_and_unscoped_commits: oracle, rust_enabled;
```
`rust_enabled` requires a `rust_stderr` on refusing cases (see the `scenarios!` doc,
`tests/harness/scenario.rs` L700-705). New Rust-only scenarios register `name: rust_only,
rust_enabled;` with `OracleSide::NotImplemented { why }` (pattern: `stale_nested_record`
L1671-1693). Pinned hashes in `rust_stderr` (`c41b033…` L1248, `392ff83…` L2100) move when
that case's fixture changes (Research: `conflict_leaves_partial_pr_branch` needs a declaration
and a new pin).

### `tests/harness/check.rs` (DIV-01 with `shared`)

**Analog:** `stale_only` (L557-575): `check_in_work(RepoConfig::devflow().with_manifest_entry(...),
steps).expect(verdict(N))` with `KnownPositive`/`Clean` controls. A `shared` case is
Rust-only, because the oracle check rejects the keyword (see the fixture trap).

### `tests/cli.rs` (usage)

**Analog:** `assert_cut_scope_usage` (L267-274) and `cut_with_an_empty_scope_exits_with_usage`
(L298-300). An empty or whitespace `--allow-incomplete` reason is exit 2 with `CUT_USAGE` on
stderr and nothing on stdout. Update `CUT_USAGE` (L220).

---

### `docs/cut.md`

**Analog:** itself. Sections to change: usage block and schema link (L8-12, point it to v2),
create-only upstream sentence (L6, D-17), publish step 5 (L32-34: `update` with the old value,
backup), the record section (L61-89: new lines), the refusal table (L96-106: one row per new
kind, which the doc test enforces), and limits (L123-146: rename similarity threshold for
check 2, how to delete `refs/wsx/backup/...` with `git update-ref -d`; drop L145-146 "give it a
different output branch name"). `cut_doc_describes_upstream_configuration_under_its_shared_kind`
(report.rs L478-487) requires the `pr_branch_blocked` row to keep the words "upstream
configuration".

## Shared Patterns

### Refusal versus error
**Source:** `src/cut/mod.rs` L151-158, L168-222; `src/cli/mod.rs` L597-606
**Apply to:** every new gate
Refusals are `Outcome::Refused(Refusal)` and exit 1 through `report.refuses()` →
`ExitClass::Problems`. Git or IO failures are `Err(model::Error)`, classified by `exit::classify`.
Never turn a git failure into a refusal, except for the documented race recovery (L486-512).

### Raw-byte git reads
**Source:** `src/git/merge.rs` `differing_tree_paths` L518-554; `src/git/range.rs` `PATHS_ARGS`
L52-69
**Apply to:** audit, check 2, Gate B, trial pick, rename read
Always `-z`, `--no-renames` (except the explicit `-M` read), `--no-relative`,
`--ignore-submodules=none`, run through `history_read`/`history_read_with` (no replace refs,
graft and shallow files fenced), `LOCALE_VAR=C`. Parse with `nul_fields`. Never porcelain
`git diff`/`git log` for path sets.

### Path display
**Source:** `src/cut/report.rs` `quoted` L15-17, `safe_diagnostic` L20-30
**Apply to:** every human message naming a path, ref, subject or reason

### Personal filter
**Source:** `Model::is_personal` (`src/model/mod.rs` L936-940), used at `src/cut/mod.rs` L346,
L354, L406
**Apply to:** check 1, check 2, audit, Gate A, Gate B. Personal always wins over `shared`.

### Atomic ref publication
**Source:** `Repo::prepare_ref_transaction` (`src/git/transaction.rs` L87-146)
**Apply to:** PR update, record update, backup create. These go in one transaction. Do not set
`-c` options or env on the child (09 D-25 keeps `reference-transaction` hooks running).

### Test gating
**Source:** `CLAUDE.md`. Gate each test with one `scripts/check.sh test -E 'test(=module::name)'`
command, chained with `&&`. Unit tests that spawn git start with
`if testing::rerun_scrubbed() { return; }` (for example `src/git/transaction.rs` L324-326).

## No Analog Found

| File / piece | Role | Data Flow | Reason |
|---|---|---|---|
| Fork-point and `shared` introduction scan (`src/cut/shared.rs`) | service | batch history read | No first-parent "introduced by" manifest walk exists. Build it from `first_parent_line`, `rev_list_args`, `lookup_paths`, `read_blobs` and `manifest::parse`, following Research §Strict fork-point rule validation. Direct-only (D2-b) was not prototyped. |
| UTC stamp formatting (`src/cut/backup.rs`) | utility | transform | No calendar code in `src/`. Use days-from-civil arithmetic with Research Pattern 6's vectors as unit tests. |

## Metadata

**Analog search scope:** `src/cut`, `src/git`, `src/model`, `src/check`, `src/cli`,
`src/guard`, `src/sync`, `src/worktree`, `tests/harness`, `tests/cli.rs`, `tests/oracle`,
`docs/`, `docs/json/`, commit `6a05545`
**Files scanned:** about 35
**Pattern extraction date:** 2026-12-13
