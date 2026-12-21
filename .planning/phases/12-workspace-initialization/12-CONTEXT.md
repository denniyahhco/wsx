# Phase 12: Workspace initialization - Context

**Gathered:** 2026-12-18
**Status:** Ready for planning
**Mode:** `--auto` (every choice below is the recommended option, picked without questions; see 12-DISCUSSION-LOG.md)

<domain>
## Phase Boundary

`wsx init` sets up an existing workspace branch that has no manifest yet. Without an apply flag it
is a read-only preview: it lists every difference between the selected workspace branch and the
integration branch, shows the proposed `.wsx.conf` and the branch and remote settings it would
write, and names every path still unclassified. With an explicit apply it commits a new
`.wsx.conf` on the workspace branch and sets `wsx.sourceBranch`, bare `wsx.baseRef`,
`wsx.baseRemote` and `wsx.pushRemote` in local config, after revalidating everything (INIT-01..04).

Not in this phase: converting or cleaning up Python 0.1.0 projects (owner decision 2026-12-18,
done by hand per `.planning/LEGACY-WSX.md`), repository cutovers (Phase 15), status and doctor
(Phase 13), hook installation (already `wsx install-hooks`, Phase 11), and any `shared` entry
(Phase 10 D-11).

</domain>

<decisions>
## Implementation Decisions

### Command surface: preview and apply
- **D-01:** `wsx init` with no apply flag is the preview. `--dry-run` is accepted and means the same
  thing explicitly. `--apply` is the only way to write. `--apply` with `--dry-run` is a usage
  error (exit 2). The preview writes nothing at all: no ref, config, index, working file, lock or
  temporary worktree. — **Reversibility:** costly — the flag names become part of the CLI and the
  `--json` contract devflow drives; nothing is released yet, so renaming before Phase 14 is cheap.
- **D-02:** Settings come from flags `--workspace <branch>`, `--base-ref <branch>`,
  `--base-remote <remote>`, `--push-remote <remote>`. Without a flag, init uses the existing
  resolution rules unchanged: an already-set local `wsx.*` key, else CONF-05 inference
  (the only `workspace/*` or `personal/*` branch), CONF-03's integration chain and CONF-04's
  `origin` defaults. The preview shows each of the four settings with its source
  (`flag`, `config`, `inferred`, `default`). Zero or several workspace candidates stop the run
  with the existing `workspace_candidates`/`not_configured` error (exit 3) listing them and
  naming `--workspace`. gsd-core needs `--workspace personal/workspace` because
  `personal/workspace-backup` also qualifies.
- **D-03:** `--base-ref` must be a bare branch name. When the value starts with `<remote>/` for a
  configured remote, and `<remote>/<value>` does not exist while `<remote>/<rest>` does, init
  refuses with a usage error that suggests the bare name. Other values keep the model's literal
  meaning (an `origin/develop` branch is a branch literally named that).
- **D-04:** The comparison target is the same integration ref `wsx check` reads. Init never
  fetches; the preview says which ref and commit it compared and, when the remote-tracking ref is
  missing, fails with the existing `base_ref_missing`/`no_integration_branch` errors.

### Classification
- **D-05:** The difference set is exactly what `wsx check` would judge for this workspace and
  integration pair, computed by the same code (`check::unclassified_additions` and the modified
  and deleted shared-file logic), so a manifest init accepts is one `wsx check` passes.
  Built-in personal paths (`.wsx.conf`, the worktree directory) need no entry.
- **D-06:** An added path is classified `only`; a modified or deleted shared path is classified
  `modified`. `--only <path>` and `--modified <path>` (repeatable) declare entries; each value is
  normalized and encoded through the existing `normalize_path`/`encode_path`, and the final
  manifest bytes must re-parse through `manifest::parse` to the same entries before any write.
- **D-07:** Safety rule: an `only` entry (from a flag, a preset or an edited proposal) may not cover
  any path that exists on the integration branch. Such a declaration is refused with the paths it
  would hide, because declaring a shared file personal would drop it from every PR. A `modified`
  entry must name a path that exists on the integration branch.
- **D-08:** Every declaration must cover at least one path in the difference set; an entry that
  covers nothing, an entry redundant with another, or an `only`/`modified` overlap is refused
  as an invalid declaration, matching `wsx check`'s stale and redundant rules (Phase 5 D-05).
- **D-09:** Presets are opt-in and only ever propose `only` entries: `--preset agents` for agent
  directories and root agent instruction files, `--preset gsd` for `.planning` and the top-level
  `.gsd*` names. A preset entry is proposed only for names present in the difference set and
  absent from the integration branch (D-07); `.gsd*` expands to one literal entry per matching
  top-level name, because the manifest has no globs. Presets match path names only and never
  read file contents, so IF-02 holds. The exact agents list is fixed in code and documented in
  `docs/init.md`; research derives it from the gsd-core, gsd-pi, devflow and wsx workspaces.
  — **Reversibility:** costly — preset names and contents are scripted by callers once released.
- **D-10:** Edited proposal: `--manifest <file>` reads a complete proposed manifest (the preview's
  proposal, saved and edited by the user; `--json` carries the proposal bytes and the human
  preview prints them). It is mutually exclusive with `--only`, `--modified` and `--preset`
  (usage error), so there are no merge rules. The file is parsed with `manifest::parse`, any
  `shared` line is refused (INIT-02: init emits no `shared` lines), and D-05..D-08 apply.
  Init never opens an editor or prompts.
- **D-11:** Unclassified paths or any invalid declaration block all writes. The preview still
  reports the full picture (every unclassified path, every invalid declaration with its reason)
  instead of stopping at the first problem.

### Apply: revalidation and write order
- **D-12:** `--apply` recomputes the whole preview from scratch (settings, integration commit,
  difference set, classification, manifest bytes) and refuses on any problem. There is no saved
  preview state to go stale. The workspace tip read during revalidation is the expected old value
  of the ref update, so a concurrent change to the workspace branch makes the apply refuse
  instead of committing on top of something it did not check.
- **D-13:** Write order is manifest commit first, then config. Setting `wsx.sourceBranch` before the
  manifest exists would make the repo configured with a missing manifest, which fails closed
  everywhere (CONF-07). The config write reuses the Phase 11 pattern in `Repo::register_hooks`
  (exclusive `config.lock`, candidate copy edited with `git config --file <candidate>
  --no-includes`, rename while holding the lock). A key already set to the same value is left
  alone; a key set to a different value refuses before anything is written, naming the key,
  its value, scope and origin.
- **D-14:** The commit goes through the `git` binary so hooks and signing apply. When the
  workspace branch is checked out in a worktree, init writes `.wsx.conf` there and commits only
  that path, leaving every other staged and working change as it was; an existing `.wsx.conf`
  in that worktree (tracked, untracked or ignored) refuses. When the branch is not checked out,
  init commits in a temporary worktree, as `wsx cut` does, and removes it. A branch checked out
  in more than one worktree keeps the existing refusal. Research validates the exact git
  invocation that preserves the index (for example add plus `commit --only`) and how a hook
  that changes or rejects the commit is reported. The commit message is fixed and documented.
- **D-15:** Idempotence. If the workspace tip already has `.wsx.conf`, init never writes the
  manifest. If that manifest parses and all four keys already match, init reports
  `already_initialized` and exits 0 with no writes. If it parses and some keys are unset (for
  example an apply interrupted after the commit), `--apply` writes only the missing keys under
  D-13's rules and says so. An unparsable existing manifest (including a Python 0.1.0
  copy-sync `.wsx.conf`) refuses and points to `.planning/LEGACY-WSX.md`'s published
  counterpart in docs. Init never creates a second commit for the same manifest.

### Output contract
- **D-16:** New `docs/json/init.v1.schema.json`, joined to the IF-01 contract test, plus
  `docs/init.md` and rows in `docs/exit-codes.md`. Exit codes: preview fully classified 0;
  preview with unclassified paths or invalid declarations 1 (outcome names it); apply success,
  missing-keys completion and `already_initialized` 0; apply refusal 1 with a `refusal.kind`
  (unclassified paths, invalid declaration, existing manifest invalid, config conflict, locked
  config, workspace moved); bad flags 2; existing classes 3-6 unchanged.
- **D-17:** The preview output (human and JSON) lists the four settings with sources, the
  integration ref and commit compared, every differing path with its status (added, modified,
  deleted) and classification or `unclassified`, the proposed manifest bytes, and the next
  command to run. Paths are shown with the existing `shell_path` quoting.

### Verification (INIT-04)
- **D-18:** Read-only previews of the gsd-core and gsd-pi personal workspaces are recorded as
  phase evidence under `.planning/phases/12-workspace-initialization/` (workspace-only, never in a
  PR), each with before and after snapshots of refs (`git for-each-ref`), local config, the index
  (`git ls-files -s` plus the index file checksum) and working files (`git status --porcelain=v2
  --ignored --untracked-files=all`), and the exact flags used (gsd-core: `--workspace
  personal/workspace --base-remote upstream --base-ref next --push-remote origin`; gsd-pi:
  integration `origin/main`). The snapshots must be identical. The evidence never goes into
  tracked test fixtures.
- **D-19:** The disposable-repository checks are named Rust tests in the harness: fixtures shaped
  like gsd-core (fork layout) and gsd-pi, a preview with no changes, an apply, then `wsx check`
  passing, `wsx install-hooks`, a refused push of a personal path and an allowed clean push to a
  local bare remote. Each refusal has an active control where the opposite outcome is shown.
  Idempotence, the concurrent-move refusal, the config conflict and the preserved staged and
  working changes each get their own test with a failing control.

### Amendments after research (2026-12-18, [auto])
Taken in the `--auto` plan-phase run from `12-RESEARCH.md` §Decisions research challenges. Each is the
research's recommended, reversible option; where an amendment differs from a decision above, the
amendment governs. C2 and C4 were flagged for the operator: both are recorded here as [auto] and
reported in the run summary so the operator can reverse them.

- **D-21:** (C1, amends D-06/D-09.) `--only`, `--modified` and `--preset` become repeatable through a
  new per-flag repeatable marker in `CommandSpec`; every existing command keeps "each flag at most
  once". A path starting with `-` can only be declared through `--manifest`, documented in `docs/init.md`.
- **D-22:** (C2, amends D-09. [auto] reason: IF-02's source scan forbids `.claude`/`.codex` literals and
  none of the four inspected workspaces commits either.) The agents preset contains neither `.claude`
  nor `.codex`, and no code builds those names at run time to pass the scan. Users declare them with
  `--only`. Adding them needs an operator ruling on an IF-02 allowlist.
- **D-23:** (C3, amends D-05/D-08.) Init's guarantee covers check's divergence groups. Hook-mode
  problems (`hook_not_executable`) are reported by the preview as non-blocking information. D-08's
  nesting and covers-nothing rules are stricter than `wsx check`; `docs/init.md` says an edited
  manifest `wsx check` would accept can still be refused by init.
- **D-24:** (C4, amends D-18. [auto] reason: a not-ready preview is still a valid read-only record.) When
  the integration branch is not merged into the workspace branch, the preview names a plain
  `git merge <base-remote>/<integration>` as the next step (`wsx sync` cannot run before init).
  The gsd-core INIT-04 evidence records its preview as exit 1 with that guidance. Whether to merge
  gsd-core's workspace before Phase 15 stays the operator's call.
- **D-25:** (C5, amends D-07.) Each `modified` entry must equal the path of a modified, type-changed or
  deleted change, exactly as check's `declared_modified` requires.
- **D-26:** (C6, amends D-14.) Apply refuses when the holder worktree has an operation in progress
  (merge, rebase, cherry-pick, revert, bisect). After the commit, apply verifies it (parents equal the
  revalidated tip, the tree diff is exactly an added `.wsx.conf`, its bytes equal the proposal);
  on mismatch it reports `hook_changed_commit` and writes no config. A rejected commit undoes only
  init's own staging and file, and only while the branch has not moved.
- **D-27:** (C7, amends D-15.) The manual Python migration checklist is published under `docs/`
  (`docs/legacy-wsx.md` or a section of `docs/init.md`), and the `existing_manifest_invalid`
  refusal points there.

- **D-28:** (Amends D-12 on the holder path only. [auto] reason: in the checked-out worktree the commit
  is made by `git commit --only`, which moves the branch itself and takes no expected old value, so D-12's
  "refuse instead of committing on top" cannot be guaranteed there without desynchronizing the holder's
  index; the temp-worktree path keeps D-12 exactly.) Apply re-checks the tip immediately before
  `commit --only`. A move inside the remaining window is detected afterwards (the new commit's parent
  is not the revalidated tip), reported as `workspace_moved`, and no config is written; the commit
  stays on the branch. A rerun judges that tip like any other existing manifest (D-15). `docs/init.md`
  documents the window and the recovery (`git reset` or `git revert` of init's commit). Flagged for the
  operator, who may instead require a route whose ref update expects the revalidated tip.

### Operator decisions after verification (2026-12-19)
- **D-29:** (Operator. Amends D-15 and the D-26 rerun note.) A rerun on a tip that already has a
  parsable `.wsx.conf` stays stateless, but it no longer accepts that manifest silently when the
  run's declarations disagree with it. When declaration flags (`--only`, `--modified`, `--preset`
  or `--manifest`) are given and the proposal they produce differs from the tip's manifest, the
  preview is `not_ready` and apply refuses, both exit 1, and the report shows the difference
  between the two. When they are equal, the rerun completes the keys as before. This covers a
  manifest a hook rewrote (`hook_changed_commit`) and one edited by hand. A rerun with no
  declaration flags is governed by D-31.
- **D-30:** (Operator, decided 2026-12-19. Reverses D-22 and amends IF-02.) The agents preset
  includes the two agent directories D-22 left out. IF-02's intent is that wsx reads no agent or
  GSD file contents or settings; a preset name is only a path. So: (1) IF-02's wording in
  REQUIREMENTS.md is revised to say it forbids reading contents and settings, and that the agents
  preset's name list is path data; (2) `tests/if02_scan.rs` gains one narrow, explicit allowance
  for those two literals in the agents preset constant in `src/init/presets.rs` and nowhere else,
  with a control showing the same literal elsewhere in `src/` is still a finding; (3) the constant,
  `docs/init.md` and the preset tests are updated to match. No other IF-02 exception is granted
  here; the 2026-11-15 agent-hook amendment stays pending on its own scope. Moving the names into
  an embedded data file was rejected: it would pass through a blind spot of the scan.
- **D-31:** (Operator. Replaces D-29's flagless assumption; amends D-15.) When the workspace tip
  already has a parsable `.wsx.conf`, some `wsx.*` key is missing, and the run gives no declaration
  flags, init cannot confirm the manifest is the one the user intended. The preview then warns that
  this manifest was not written by this run, names the commit that added it, prints its entries, and
  gives the apply command with `--accept-existing-manifest` as the next step. Apply without that
  flag refuses with exit 1, writes nothing and repeats the warning (a new refusal kind in
  `init.v1`); with the flag it writes the missing keys. The tool never prompts: the flag is the
  acceptance. With declaration flags D-29 applies unchanged, and a matching proposal needs no
  acceptance. `already_initialized` (all keys set) is unaffected. The flag is a plain boolean, not
  bound to a commit id. Resuming an interrupted apply therefore needs either the original flags or
  this flag, and the refusal message says so.
- **D-32:** (Operator, decided 2026-12-19. Confirms D-28; extends it to the holder switch.) The
  window on the holder path stays and is flagged, not closed. Between init's last HEAD and tip check
  and `git commit --only`, another actor switching the holder worktree's branch can make init's
  commit land on that branch (git 2.56.1 refuses with exit 128 when the branches are at different
  commits once the commit has started; a switch that completes first, or to a branch at the same
  commit, lets it land). Init detects this afterwards, refuses `holder_switched` naming the commit,
  writes no config, and `docs/init.md` documents the window and the recovery. The operator judged a
  milliseconds-wide window that needs a concurrent actor in the same worktree negligible, and
  declined the expected-old route (commit in a temporary worktree, `update-ref` from the revalidated
  tip, then restore `.wsx.conf` into the holder), which would have reversed D-28 and replaced
  12-07's holder commit. 12-12's protected-branch prohibition names this window as its one exception.
- **D-33:** (Operator, decided 2026-12-20. Closes CR-05, #110. Replaces 12-21's `[auto]` choice
  not to pin `GIT_REFLOG_ACTION`.) init proves its holder-path commit with a per-run reflog
  action, not an entry count. Its one `git commit --only` child runs with `GIT_REFLOG_ACTION`
  set to a value no earlier run can have logged (`wsx init <pid hex>-<nanos hex>`).
  `made_by_this_run` accepts a commit only when a HEAD reflog entry names it with exactly the
  subject `<that action>: <first line of MESSAGE>` (no prefix match, since `reset` entries
  append text after the action). The pre-commit count read is dropped. Because no older entry in
  any log can carry the value, git's fallback to the current branch's reflog when HEAD has none
  can no longer select a copied commit. Every naming that D-28, D-32 and 12-20/12-21 require
  stays. With no usable reflog, or a commit-msg hook that changes the subject, init still names
  no commit (fail-safe).
  Accepted consequences: init's commit shows in the reflog as `wsx init <id>: chore(wsx): ...`
  instead of `commit: ...`; hooks inherit the variable; a caller's `GIT_REFLOG_ACTION` is
  overridden for that one child; and a hook that cherry-picks init's commit to another branch
  during the run gets that copy named, since it carries init's change from this run.
  Rejected: (1) the verifier's `git reflog exists HEAD` check plus anchoring to the first read.
  `reflog exists` succeeds on an empty log file, and a scratch build with full-tail anchoring
  still named the copy when the HEAD log was empty and a hook expired it. (2) Naming no commit
  on the holder path, which contradicts D-32 and 12-15 truth 2 and broke 10 tests in a scratch
  build. Required test: `branch_log_read_as_head_log_names_no_commit` (keeps `other`'s reflog,
  removes HEAD's and the workspace branch's) fails at c10131c and passes with the fix. A scratch
  prototype passed `scripts/check.sh all` (1954 tests).
- **D-34:** (Operator, decided 2026-12-21. Closes IN-22, #112. Replaces D-33's mechanism; D-33's
  goal stands.) init proves its commit by a line in the commit's own message, not by the reflog.
  The manifest commit's message ends with `Wsx-Init-Run: <id>`, where `<id>` is unique to the
  run (`<pid hex>-<nanos hex>`). `made_by_this_run` accepts a commit only when its message, read
  from the commit object, has exactly that line for this run. init no longer sets
  `GIT_REFLOG_ACTION` and no longer reads a reflog to name a commit: `head_log`, the reflog
  action and their tests go. Both commit paths write the line (the holder's `git commit --only`
  and the temporary worktree's commit), so the message is the same either way.
  Why: hooks inherit `GIT_REFLOG_ACTION`, so a hook's `cherry-pick`, `commit --amend`,
  `commit -C` or `am` of any commit with init's subject logged this run's exact entry, and init
  named a copy made before the run as its own (IN-22, reproduced through the binary at 4de1bfb).
  A copy made before the run cannot carry this run's line, whatever a hook does with it.
  Accepted consequences: the manifest commit on the workspace branch carries the extra line; a
  hook that copies or amends init's own commit from this run gets that commit named, since it
  carries this run's change; a commit-msg or prepare-commit-msg hook that drops the line makes
  init name no commit (fail-safe); with no reflogs at all init now names its commit, where D-33
  named none. Required tests: a real post-commit hook that cherry-picks a pre-run copy names no
  commit and fails at 4de1bfb; a hook that cherry-picks an earlier run's commit names none; the
  CR-05 and WR-10 tests keep passing. Scratch evidence: every earlier repro correct, 1955 of
  1959 tests passing with the 4 failures being the 3 reflog-design tests and the error-kind
  count for D-35.
- **D-35:** (Operator, decided 2026-12-21. Closes WR-07, #113. Extends 12-12's protected-branch
  refusal.) init refuses when all three hold: `wsx.protectedBranches` is unset, the base remote
  has no cached HEAD (`remote_default` is none), and `refs/remotes/<base>/<workspace branch>`
  exists. The branch may then be the remote's shared default, which init cannot rule out. It is
  a new refusal kind with its own message, which names `git remote set-head <remote> --auto`
  and `wsx.protectedBranches`; preview and apply both refuse, with no commit and no key. The
  commit guard's `protected_set` is unchanged: it still guesses no branch. A workspace branch
  that is not on the base remote is unaffected. Accepted consequence: a workspace branch
  already pushed to the base remote, in a repository with no cached HEAD, needs that one
  command before init runs. Rejected: refusing every workspace name that exists on the base
  remote, which would block each pushed workspace branch. Scratch evidence: the repro commits
  on `main` at 4de1bfb and refuses with the rule; with the HEAD cached nothing changes.
- **D-36:** (Operator, decided 2026-12-21. Closes WR-17, #114, and WR-18. Widens D-35; amends
  D-34's id.) (1) init's D-35 refusal also fires when `wsx.protectedBranches` is unset and
  `refs/remotes/<base>/HEAD` is symbolic and names `refs/remotes/<base>/<workspace branch>`,
  whether or not that target exists. A cached HEAD naming the workspace branch is the one
  positive sign that it is the remote's default. `protected_set` stays unchanged. Required test:
  `set-head origin main`, then `branch -r -d origin/main`, then `--workspace main` refuses with
  nothing written; this fails at 7f9d0a9. (2) WR-18: the refusal's advice says that
  `wsx.protectedBranches` must list the remote's default branch, not just be set. (3) IN-23: the
  `Wsx-Init-Run` id becomes random (128 bits from the OS) instead of pid plus wall-clock
  nanoseconds, because with D-34 it sits in a pushed commit. A failed random read fails the run
  before any commit; it does not fall back to a constant.

### Claude's Discretion
- Exact agents preset list (within D-09's rules), the commit message text, the human report
  layout, schema field names, temporary worktree naming, and the module split (likely
  `src/init/` beside `src/check/`).

### Process steps and multi-rule decisions
- **D-20 [informational]:** The pending todo "Re-verify Phases 1-3 and 03.1 before milestone audit"
  scored 0.9 on keyword match but is a milestone-audit task the owner deferred to after the last
  phase that touches shared files. [auto] Reviewed, not folded: folding it would add scope to
  Phase 12.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Scope and requirements
- `.planning/ROADMAP.md` §Phase 12 — goal and the four success criteria
- `.planning/REQUIREMENTS.md` — INIT-01..04; CONF-01..07 (manifest format, built-ins, resolution
  chains, configured-repo rule); DIV-01; IF-01, IF-02
- `.planning/PROJECT.md` §Key Decisions — "Phase 12 covers only native workspace initialization"
  (2026-12-18), never write shared branches, non-interactive
- `.planning/LEGACY-WSX.md` — manual Python migration checklist; what init must not do

### Prior phase decisions that bind init
- `.planning/phases/10-pr-cut-refusal-gates/10-CONTEXT.md` — D-11 (`shared` entry; init writes none),
  D-12 Gate A uses the same classification as check
- `.planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md` — D-02 config ownership,
  exact/absent/conflict classification and lock pattern
- `.planning/phases/05-divergence-check-and-command-contract/05-CONTEXT.md` — check's problem groups,
  JSON and exit-code contract
- `.planning/phases/10.1-git-compatibility-by-command/10.1-CONTEXT.md` — per-command Git minimums

### User-facing contract
- `docs/exit-codes.md` — classes and kinds init must join
- `docs/json/README.md` and `docs/json/*.schema.json` — schema conventions
- `docs/guard.md`, `docs/cut.md` — style for a command's refusal reference

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `src/model/manifest.rs`: `parse`, `normalize_path`, `encode_path`, `covers`, `EntryKind` —
  the round-trip INIT-02 requires.
- `src/check/`: the difference set and `unclassified_additions`; init's proposal must be judged by
  it (D-05).
- `src/model/mod.rs`: `SOURCE_BRANCH`, `BASE_REF`, `BASE_REMOTE`, `PUSH_REMOTE` keys and `resolve`
  with its inference and error messages (several already say "Run wsx init").
- `src/git/config.rs` `Repo::register_hooks`: locked candidate-and-rename config write (D-13).
- `src/git/worktrees.rs` and `src/cut/mod.rs`: temporary worktree creation and cleanup (D-14).
- `src/git/transaction.rs` / `merge.rs` `update_ref`: expected-old ref updates (D-12).

### Established Patterns
- Commands are `CommandId` variants in `src/cli/commands.rs` with a report module and a versioned
  schema; the contract test pins every command's JSON.
- History changes go through the `git` binary; gix reads objects by id; refs and config are read
  through git (PROJECT Key Decisions).
- `std::env::set_var` is banned; env goes to children via `Command::env`.
- Harness scenarios: `rust_only` cases with explicit expectations and positive/negative controls.

### Integration Points
- New `CommandId::Init` and flags in `src/cli`; new `src/init/` module; docs and schema; harness
  scenarios under `tests/harness`.

</code_context>

<specifics>
## Specific Ideas

- gsd-core: branches `personal/workspace` and `personal/workspace-backup`, remotes `upstream`
  (open-gsd, base `next`) and `origin` (fork, push). gsd-pi: `personal/workspace`, remote `origin`
  with default branch `main`. Both currently have no manifest and undeclared divergence.
- The error text "Run wsx init" already appears in the model's not-configured messages; init is
  where those point.

</specifics>

<deferred>
## Deferred Ideas

- Fetching before the preview: init stays offline; the user runs `git fetch` (or `wsx sync`) first.
- Running `wsx install-hooks` from init: kept separate; init's next-step text names it.
- Writing `shared` entries or seeding them: forbidden by Phase 10 D-11.
- Converting Python 0.1.0 manifests: out of scope (owner, 2026-12-18).

### Reviewed Todos (not folded)
- Re-verify Phases 1-3 and 03.1 before milestone audit — milestone-audit work, deferred by the owner
  to after the last phase that edits shared files (D-20).

</deferred>

---

*Phase: 12-workspace-initialization*
*Context gathered: 2026-12-18*
