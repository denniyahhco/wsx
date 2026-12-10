## CONFIRMED

All reproductions ran the repo's own binary (built from this snapshot, git 2.56.1) on throwaway fixtures; scratch trees are deleted.

**1. The check diffs the two tips, so an integration branch that merely moved ahead is reported as workspace deletions — with advice that silences it.**
`src/check/mod.rs:123` diffs `integration.tip → workspace.tip` (two-dot). Anything added on integration since the workspace branched has no counterpart in the workspace tree, so `ChangeKind::Deleted` → `ProblemKind::UndeclaredDeleted` (`src/check/mod.rs:257-259`), and a file integration deleted becomes `UndeclaredAdded` (`:251-253`).

Repro (origin/develop gains `shared.md`; workspace simply has not merged yet; `git diff --no-renames origin/develop...workspace/dev` is empty):
```
$ wsx check
  undeclared deletion of a shared file: shared.md (restore it, or declare: modified shared.md)
exit=1
```
Then develop deletes `src.txt`:
```
  undeclared workspace-only path: src.txt (declare: only src.txt)
```
Following both hints (`only src.txt`, `modified shared.md`) yields **exit 0 — "every difference … is declared"** on a branch that has not merged develop at all. Running the tool's own remedy afterwards (`wsx sync`, exit 0) then flips it back to exit 1 with `stale declaration: modified shared.md`. So the check's advice produces a false green, and the report never mentions `wsx sync`, the actual fix. `src/check/report.rs:45,51-54`.

**2. `undeclared_added`'s only advice is a manifest line the parser then refuses.**
`src/check/report.rs:45` offers only `declare: only <path>`. With manifest `modified planning` and a workspace-side new `planning/a.md`, `declared_only` (exact/`only`-only, `src/check/mod.rs:328-336`) fires, while `judge_entry`'s stale test treats `modified planning` as covering that change (`:290-297`) — one path is simultaneously "declared" and "undeclared":
```
$ printf 'modified planning\n' > .wsx.conf    # workspace adds planning/a.md
  undeclared workspace-only path: planning/a.md (declare: only planning/a.md)   exit=1
$ printf 'modified planning\nonly planning/a.md\n' > .wsx.conf   # follow the hint
wsx check: .wsx.conf at the tip of m: line 2: this line overlaps line 1: modified planning;
           a path cannot be both only and modified: only planning/a.md            exit=4
```
For an added *shared* file the correct advice is the `undeclared_modified` wording ("move it to the integration branch, or declare: modified"), which exists at `src/check/report.rs:47-50` and is not used here.

**3. `wsx.worktreeDir` naming a tracked directory turns the check off for that subtree — reported as "every difference is declared".**
`src/check/mod.rs:225` (and `:158`) skips every change covered by a built-in, and `builtins()` includes `worktree_dir` (`src/model/mod.rs:889-891`). `worktree_dir()` validates only path syntax (`src/model/mod.rs:728-734`); nothing refuses a value that is a tracked, shared path.
```
$ # workspace adds planning/notes.md, undeclared
 undeclared workspace-only path: planning/notes.md                              exit=1
$ git config wsx.worktreeDir planning
wsx check: every difference between wt and refs/remotes/origin/develop is declared   exit=0
```
One local config key exempts any subtree from DIV-01 with no diagnostic at all (contrast `core.hooksPath` not checked, which does print one, `src/check/report.rs:82-87`).

**4. With identical trees, the human output claims divergence whenever a hook problem is the only problem.**
`src/check/report.rs:99-102` prints the "differs from … in ways .wsx.conf does not declare" header for *any* non-empty `problems`, including group 2 (`HookNotExecutable`). Repro on two tips with identical trees (`git diff --name-status` empty), `core.hooksPath=hooks`, `hooks/common.sh` 100644:
```
wsx check: hooks/ws differs from refs/remotes/origin/develop in ways .wsx.conf does not declare:
  hook not committed executable: hooks/common.sh (committed 100644; commit it with mode 100755)
```
The JSON for the same run shows `workspace.tip == integration.tip`. A user reads that the branches diverge when they do not.

**5. Every non-directory under `core.hooksPath` is judged a hook, so a committed hooks directory can never pass if it holds anything else.**
`src/check/hooks.rs:106` (`entry.mode != MODE_TREE && below(dir, …)`) and `:131-137` (`mode => "committed {mode:06o}; commit it with mode 100755"`). git only executes files named after a hook; git's own `hooks/` ships `*.sample` as 100644, and a sourced `common.sh` in a committed hooks directory is legitimate and deliberately non-executable. Repro (identical trees) gave exit 1 demanding `chmod +x` on `hooks/common.sh`, with no declaration able to exempt it. The detail is also unfixable for a gitlink: a 160000 entry gets "commit it with mode 100755" (`src/check/hooks.rs:136`, pinned by the test at `:447`), which a submodule cannot be.

**6. The harness never exercises integration moving ahead with a real tree change, which is why finding 1 is green.**
The only "develop gains a file" fixture first *merges* develop into the workspace (`tests/harness/check.rs:516-531`), and the staleness fixture moves develop with `--allow-empty` (`tests/harness/check.rs:993-1007`, so "its tree stays the preset's"). Both make the two-dot diff agree with the three-dot one; no scenario covers the behind-develop branch, so `undeclared_deleted`/`undeclared_added` are only ever produced by workspace-side edits.

## SUSPECTED

- **`core.hooksPath` values git accepts are silently skipped.** `hooks::normalise` (`src/check/hooks.rs:78-93`) strips exactly one `./` and then refuses any `.` component. `core.hooksPath=././hooks` (valid for git) reproduced: `wsx check: core.hooksPath ././hooks is not checked: it is not a relative path inside the repository`, i.e. DIV-03 does not run. Not silent — the diagnostic is printed — but the exit code is unaffected, so CI cannot tell "no hooks" from "hooks unexamined". Whether that is intended for this class of value I could not confirm from the code.
- **Speculation:** `carried_only_paths` (`src/check/mod.rs:163-169`) zips the requested `paths` with the answers positionally. `lookup_paths` does check the answer count and treats `<request> missing` by echoing the request, so a misalignment needs git to answer in a different order than requested; I found no such case, and the pairing is only asserted indirectly by the `stale_only` fixture.
