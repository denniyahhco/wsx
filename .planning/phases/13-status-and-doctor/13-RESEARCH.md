# Phase 13: Status and doctor - Research

**Researched:** 2026-12-24
**Domain:** Two read-only Rust CLI commands over an existing git model (repository-internal work, no new packages)
**Confidence:** HIGH for the code seams, contract edits and git behaviour; MEDIUM for timings (measured on a loaded host)

<user_constraints>
## User Constraints (from CONTEXT.md)

CONTEXT.md was gathered with `--auto`: every decision was selected by Claude, not the operator. Evidence against a decision is in "CONTEXT decisions the evidence contradicts" below.

### Locked Decisions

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

### Claude's Discretion

- Module layout, field names, human wording and column layout.
- How the read-only hook classification is exposed from `src/git/config.rs`.
- Which rules get property tests. At least: the version-to-diagnosis rule (monotonic in the version, and
  consistent with the spawn refusal), and matching cut records to branches by recorded source.

### Deferred Ideas (OUT OF SCOPE)

- Doctor checking that `wsx` resolves on the PATH Git hooks run with (11 D-03 documents the requirement)
- Doctor judging on-disk modes in `.git/hooks` or an absolute `core.hooksPath`
- Uncommitted changes per worktree in `status`
- A repair mode for doctor
- Agent-hook diagnosis, pending the 2026-11-15 amendment's scope

### Reviewed Todos (not folded)
- Re-verify Phases 1-3 and 03.1 before milestone audit: score 0.2, below the 0.4 fold threshold; milestone audit work
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| STAT-01 | `wsx status` shows the resolved integration, workspace, base remote and push remote; the workspace branch's ahead/behind against the integration branch; the divergence result; and each worktree with its branch and whether it has been cut and landed | Pattern 1 (one resolved model), Pattern 4 (cut index), Pattern 5 (history policy), Pattern 6 (landed reuse and cost), Pitfalls 1-7 |
| STAT-02 | `wsx doctor` reports missing or non-executable hooks, an unfetched base ref, undeclared divergence, and Git compatibility for each affected command or flag variant, using the runtime requirements and reporting the full detected version and the applicable minimum or range. It diagnoses the separate Git 2.54 config-hook capability for installation. It reads no GSD or agent config | Pattern 2 (version probe and table), Pattern 3 (lock-free hook read), Pattern 1 (check without a second resolve), Pitfalls 8-10 |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

- Gate every change with `scripts/check.sh all` (fmt, clippy, test). `scripts/check-in-container.sh` runs the same gate in the CI image.
- Gate one test with `scripts/check.sh test -E 'test(=module::name)'`, one test per command chained with `&&`. A combined filter skips a wrong name and still passes.
- For a shipping-evidence validator, mutate individual fields in a passing fixture and show that each one affects the verdict.
- `std::env::set_var` and `remove_var` are banned by `clippy.toml`; scope environment with `Command::env`.
- No new dependency without a justification and a clean `scripts/check.sh deps`. This phase needs none.
- The tool never prompts and never resolves a conflict for the user.
- Never run `cargo init` or `cargo new` here. Never `include.path` the tracked `.gitconfig`.
- The container mounts the checkout read-only: tests write only under `CARGO_TARGET_TMPDIR`.
- `bin/wsx` and `tests/sandbox.sh` (Python 0.1.0) are frozen.
- Commit subjects are `type(13-MM): ...`, because the PR cut replays only phase-scoped commits. No develop-bound script goes under `scripts/workspace/`.
- Operator rules: add a property test for each new invariant, use a failing control for each guard claim, make the smallest change that satisfies the request.

## Summary

Almost everything both commands report already exists behind another command. The work is mostly opening four seams without a second copy of any rule: `check::run` hides the model it resolved, the git version check keeps only a refusal, the hook classification is reachable only under the config lock, and the landed check sits in a private module. No package is needed.

Three CONTEXT decisions do not hold as written. In a shallow clone the landed check fails with exit 6, so status does not "work in a shallow repo" (D-03 against D-07), and git's own ahead/behind count there is wrong: a depth-1 fetch gave `4 1` where the full history gives `3 3`. A listing of `refs/wsx/cut/` omits corrupt and dangling records, so D-09's failure would not happen without an extra step. The `prunable` flag misses a locked worktree whose directory is gone (D-05).

The landed check is the only expensive part. It took 17 git children per branch, and one step re-reads every integration commit since the merge base for each branch. That step gives the same result for branches with the same merge base and can be shared within a run.

**Primary recommendation:** Split `check::run` so one resolved model feeds everything, add a non-refusing version probe that the refusal itself uses, add a lock-free `classify_hooks` beside `classify_workspace_keys`, and settle the shallow-history policy (Open Question 1) before writing the status schema.

## CONTEXT decisions the evidence contradicts

| Decision | What the evidence shows | Recommended amendment |
|----------|------------------------|-----------------------|
| D-03 with D-07: "Status therefore works in a shallow or grafted repo" | False for landed state. In a depth-1 clone with one recorded, merged branch, `wsx rm` (the same check) exits 6: `git --no-replace-objects merge-base ... exited 255: error: Could not read ...`. It is conditional: a depth-2 clone whose walk stayed above the boundary worked. [VERIFIED: scratch repo, git 2.56.1] | In a shallow repo, report `landed` and `merged` as null with a reason and do not run the check |
| D-03: "matches git's own answer" | It does, but git's answer is not the true one there. After `fetch --depth 1` git said `4 1`; after `--unshallow` it said `3 3`. With a graft git said `0 0` while the real history is `3 0`. [VERIFIED: scratch repo] | Keep the count, and add a field saying the history is shallow or grafted |
| D-09: a cut record that cannot be read fails the run | A listing does not see it. `for-each-ref` exits 0, warns `ignoring broken ref` for corrupt or empty ref files, and says nothing at all for a dangling symbolic ref. [VERIFIED: scratch repo] | Keep the decision; add the loose-name sweep in Pattern 4 |
| D-05: "A prunable worktree is reported as such" | A locked worktree whose directory is gone is listed `locked`, never `prunable`. [VERIFIED: scratch repo; src/git/worktrees.rs:28-31] | Also test `worktree_dir_exists` and report a missing directory separately from git's flag |
| D-02: divergence comes from `check::run` | `run` resolves the model and drops it, and `Report` has no remotes or manifest. Calling it plus `model::resolve` reads the refs twice, so the two halves can describe different tips. [VERIFIED: src/check/mod.rs:123-155] | Read as "the evaluation in `check::run`", split per Pattern 1 |

D-08's "shows its source instead" is not contradicted, but the two facts are independent: a branch can hold a cut record and also be the source of another cut. Report both fields rather than one in place of the other.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Argument parsing, dispatch, stream choice, exit code | CLI (`src/cli`) | `src/exit.rs` | Every command goes through `COMMANDS`, `Sinks` and `exit::classify` |
| Status assembly | New `src/status` module | `src/check`, `src/worktree/landed.rs`, `src/cut/record.rs` | It joins existing answers and judges nothing itself |
| Doctor findings, order and skips | New `src/doctor` module | `src/check`, `src/git` | Pure rules over inputs that others read |
| Git version and requirements table | Git layer (`src/git/spawn.rs`) | Doctor | D-19: one table for the refusal and the diagnosis |
| Hook registration classification | Git layer (`src/git/config.rs`) | Doctor | The rule already lives there |
| Cut-record reading | `src/cut/record.rs` | `src/guard/pre_commit.rs`, status | The guard already has the strict read; status needs the same one |
| JSON contract | `docs/json/*.schema.json` | `tests/harness/contract.rs` | Pinned blobs |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| gix | `=0.90.0` | Discovery and tree diff, already used by `check` | Already pinned [VERIFIED: Cargo.toml:25] |
| git binary | 2.55 or newer (2.56.1 on this host) | Ahead/behind, landed check, config, refs, worktree list | `const MIN_GIT_VERSION: (u32, u32) = (2, 55);` [VERIFIED: src/git/spawn.rs:28] |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| proptest | existing dev-dependency | Version rule and cut matching properties | In `#[cfg(test)]` modules, as in `src/json.rs` |
| tempfile | `3.27.0`, existing dev-dependency | Scratch trees | Tests only [VERIFIED: Cargo.toml:37] |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `git rev-list --left-right --count A...B` | gix `ahead_behind` | Rejected by D-03: gix ignores grafts and the shallow file |
| A directory sweep for broken cut refs | gix loose-ref iteration | gix-ref 0.69.1 yields an error for unparsable content and silently skips bad names. The repo reads model refs through git, so the sweep plus `exact_ref` keeps one reader |

**Installation:** none.

## Package Legitimacy Audit

No external packages are installed in this phase, so the gate was not run.

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Architecture Patterns

### System Architecture Diagram

```text
wsx status                                  wsx doctor
    |                                           |
Repo::discover (gix, no git child)          Repo::discover (gix, no git child)
    |                                           |
    |                                   git --version  (probe, never refuses)
    |                                           |
    |                               below 2.55 or unreadable? --yes--> compatibility problems,
    |                                           | no                   all other checks skipped, exit 1
    |                                   hook records (no lock)
    |                                           |
model::resolve -> require()             model::resolve -> require()
    | error -> its own exit                     | missing integration ref -> problem,
    |                                           |   divergence and hook modes skipped
    |                                           | other error -> its own exit
    +--> check::run_on(model) <-----------------+
    |        divergence, staleness, hook modes  +--> ordered problems -> exit 0 or 1
    |
    +--> history state (is_shallow, graft_file)
    +--> rev-list --left-right --count
    +--> cut index: list refs/wsx/cut/ + loose-name sweep + parse
    +--> worktree list --> per entry: refs/wsx/new/<branch>, cut index,
                           is_ancestor (merged), landed::check with shared patch-ids
    |
human report on stdout, or JSON on stdout and human on stderr; exit 0
```

### Recommended Project Structure

```text
src/
├── status/mod.rs        # run(repo, git) -> Report; pure matching rules
├── status/report.rs     # human lines and JSON fields
├── doctor/mod.rs        # run(repo, git) -> Report; findings, order, skips
├── doctor/report.rs     # human lines and JSON fields
├── check/mod.rs         # split: run = resolve + run_on
├── git/spawn.rs         # version probe and requirements table
├── git/config.rs        # classify_hooks (no lock)
├── cut/record.rs        # shared strict read, field access
└── worktree/landed.rs   # pub(crate), shared integration patch-ids
docs/json/{status,doctor}.v1.schema.json
docs/status.md           # user document for both commands (name is the planner's)
```

### Pattern 1: One resolved model per run

**What:** Split `check::run` into `run` (resolve, then call) and `run_on(repo, git, configured, &model)`. `wsx check` keeps calling `run`. Status and doctor resolve first, then call `run_on`.

**Why:** `run` starts with `let resolved = model::resolve(repo, git)?;` and returns a `Report` of `configured, workspace_branch, workspace_tip, integration, staleness, integration_merged, hooks, problems` [VERIFIED: src/check/mod.rs:123-155]. Status also needs `base_remote`, `push_remote` and the manifest, which are fields of `Model` [VERIFIED: src/model/mod.rs:122-138], and `landed::check` takes `&Model`.

`staleness_line` and `staleness_json` in `src/check/report.rs` are private; `problem_line`, `problem_json` and `hooks_json` are already `pub(crate)` [VERIFIED: src/check/report.rs:40,125,197,236,256]. `problem_line` returns its line with no indent or command prefix, so doctor can print it as is.

### Pattern 2: Version probe that the refusal is built on (D-18 to D-20)

**What:** The check is `fn ensure_version(&self, worktree: &Path)`, private, and caches `Ok(())` or the reported text; on success the version is thrown away [VERIFIED: src/git/spawn.rs:503-528]. Change the cached value to the reported text plus the parsed pair, expose it as a method that does not judge, and make `ensure_version` apply the table's floor to it.

**Why it satisfies D-20:** `ensure_version` runs `--version` through `base_command`, not the scrubbing path, so no other child runs first. The CLI test already pins this for other commands: `assert_eq!(calls, "--version\n", ...)` [VERIFIED: tests/cli.rs:188]. `Repo::discover` spawns no git child, by the same test.

**Rules to keep:**
- `parse_git_version` returns `None` for output it cannot read, and `reported_version` keeps the vendor suffix [VERIFIED: src/git/spawn.rs:65-82]. `None` fails both requirements (D-20).
- A git that cannot be started, or a `--version` that fails or times out, is not a version problem. It keeps its existing error and exit 6 (D-15).
- Table rows: 2.55 for every Git-backed command, 2.54 for config hooks and `install-hooks`.

### Pattern 3: Lock-free hook classification (D-13)

**What:** Add `classify_hooks(&self, cwd)` beside `classify_workspace_keys`, which already reads "with no lock taken and nothing written" [VERIFIED: src/git/config.rs:681-705]. The body is `common_dir(cwd)?.join("config")`, then `reserved_hook_records`, then `classify_registration`, the same calls `register_hooks` makes after it takes the lock [VERIFIED: src/git/config.rs:581-608].

**Is an unlocked read safe?** Yes. The installer publishes by renaming a finished copy over the config, so a reader sees the old file or the new one.

**Mapping:** `RegistrationState::Absent` is the missing-hooks problem, `Exact` is healthy, `Conflict(Vec<HookRecord>)` is the conflict problem. Conflict names are `"foreign"`, `"other_origin"`, `"repeated"`, `"partial"` [VERIFIED: src/git/config.rs:484-494]. `HookRecord` carries `scope`, `origin`, `key` and `conflict`, never the value [VERIFIED: src/git/config.rs:498-508]. `conflict_reason` and `HOOK_NAMES` are private in `src/cli/mod.rs` (lines 1311, 1229) and should be shared, not copied.

**Scope note:** the result is for the worktree doctor runs in. `docs/guard.md` already states this rule for the installer; the doctor document should repeat it.

### Pattern 4: Cut index keyed by recorded source (D-08, D-09)

A record's ref name is the PR branch; its `source` line is the source branch's short name, C-quoted, because `cut` strips `refs/heads/` before encoding [VERIFIED: src/cut/mod.rs:435-440; src/cut/record.rs:57-69]. The header is `wsx-cut 1`, then `source`, `source-tip`, `pr-tip`, `base` [VERIFIED: src/cut/record.rs:66-69].

1. List `refs/wsx/cut/` (`CUT_RECORD_PREFIX` is `b"refs/wsx/cut/"` [VERIFIED: src/model/mod.rs:772]). A listed record with a `symref` is `CutRecordProblem::Symbolic`.
2. Sweep the loose files under `<common dir>/refs/wsx/cut/`. For each valid ref name absent from the listing, call `Repo::exact_ref`. It reports what the listing hides: `Symbolic` for a dangling symbolic ref, an error for corrupt text, `Absent` for a ref deleted meanwhile. `check_full_ref_name` skips `.lock` files and bad names. A packed record needs no sweep, since packed-refs holds no symbolic refs.
3. Read each blob and call `record::parse`. Map failures as the guard's `cut_recorded` does, to `CutRecordInvalid` with `Symbolic`, `Unreadable`, `Missing`, `NotABlob`, `UnknownVersion` or `Malformed` [VERIFIED: src/guard/pre_commit.rs:164-192]. Move that function's body and its `invalid_record_ref` helper into `cut::record` and let both callers use it. Use `read_blob` per record; the batch `read_blobs` fails as a whole when one object is not a blob.
4. Match `record.source` with a worktree's branch after stripping `refs/heads/`, byte for byte.

**Stale records:** a record is stale when `refs/heads/<PR branch>` is gone. `wsx cut` removes only stale records that block the name it is about to use [VERIFIED: src/cut/mod.rs:1093-1140], so others stay for good. List such a cut with a flag saying its PR branch is gone. Deleting the PR branch after a merge is normal, so this is neither an error nor "not cut".

**Source moved:** compare the branch tip id with `source_tip` and walk nothing. A record is a blob and keeps no commit alive, so the recorded commit may be pruned. A source branch deleted and made again under the same name reads as moved.

`Record`'s fields are `pub(super)` [VERIFIED: src/cut/record.rs:93-102]. Widen only `source`, `source_tip` and `pr_tip`, or add accessors.

### Pattern 5: One stated history policy

| Read | Grafts | Shallow file | Effect |
|------|--------|--------------|--------|
| `model::resolve`, `tree_diff`, `lookup_paths`, `list_tree` | follow no parent | follow no parent | `wsx check` gave a normal result in depth-1, depth-2 and grafted repos |
| `integration_merged` in `check::run` | ignored | hidden | `.unwrap_or(true)`, so it never fails the run [VERIFIED: src/check/mod.rs:135-139] |
| `is_ancestor` (`merged`) and every `landed::check` child | ignored | hidden, fails when a walk reaches the boundary | exit 6 [VERIFIED: src/git/merge.rs:454-486; src/git/range.rs:252-262] |
| `git rev-list --count` run plainly | honoured | honoured | never fails, can be wrong |

`sync` already refuses a shallow repo (exit 5). Use the existing detectors: `Repo::is_shallow(git)` [VERIFIED: src/git/range.rs:243-250] and `Repo::graft_file()` [VERIFIED: src/git/repo.rs:160-165].

Recommended: one `history` field with `complete`, `shallow` or `grafted` (names are the planner's). Shallow gives null `landed` and `merged` with a reason. Grafted still computes both, as `wsx rm` would, and the field explains why they can disagree with ahead/behind: with a graft, git called the workspace tip an ancestor of the integration tip, and with the graft ignored it did not.

Do not detect shallowness by catching the failure. It appears only when a walk reaches the boundary, so the same repo would change its answer as branches grow.

### Pattern 6: Landed check over many worktrees

Measured on `wsx rm` refusing `not_landed`, debug build, 4 CPUs at load average 16 to 24, so treat times as pessimistic:

| Integration commits since fork | Not-landed branch | Squash-landed | Landed by content |
|---|---|---|---|
| 207 | 0.7 to 1.1 s | 0.7 s | 0.55 s |
| 3,007 | 2.2 to 4.9 s | 3.9 s | 0.64 s |

Each figure is the whole `rm` run: 27 to 33 git processes, of which 17 are the landed check and 1 the merged check for a simple not-landed branch. The count rises with each update merge, own merge and absorbed entry.

At 3,007 commits, `integration_patch_ids` took about 496 ms of 807 ms total child time. It diffs every non-merge integration commit since the merge base, with no path filter, and holds the diff texts in memory [VERIFIED: src/worktree/landed.rs:184-199]. Its result depends only on the integration tip and that merge base. Share it across branches in one run, keyed by the merge base. Twenty unlanded branches at that size would otherwise cost roughly 45 to 100 s by linear extrapolation [ASSUMED].

Other savings: judge each branch once even when two worktrees hold it, and skip branches with no record (D-06). Do not add threads; the cache removes the dominant cost first.

Every child has a 10 s limit (`CHILD_DEADLINE` [VERIFIED: src/git/spawn.rs:35]). A larger repo can hit it in the integration diff, and one `git_timed_out` would fail the whole status with exit 6. See Open Question 2.

### Every place a new command must be edited

| # | Place | Edit | Enforced by |
|---|-------|------|-------------|
| 1 | `src/cli/commands.rs` `CommandId` (10-33) and `COMMANDS` (125-245) | `Status`, `Doctor` and two specs at version 1 with no operands or flags. This file must name no other crate module; tests include it by path | compile, contract tests |
| 2 | `src/cli/mod.rs` `run` (67-128) | Two dispatch arms and run functions | exhaustive match |
| 3 | `src/cli/mod.rs` `Sinks` (323-357), module doc (18-20) | A multi-line report on stdout for status. `verdict` writes one line | D-21 |
| 4 | `src/main.rs` (10-20) | `mod status;`, `mod doctor;` | compile |
| 5 | `src/worktree/mod.rs:10` | `mod landed;` becomes `pub(crate)` | compile |
| 6 | `docs/json/status.v1.schema.json`, `doctor.v1.schema.json` | New; copy the envelope and `$defs` of `check.v1` | `coverage_gaps` |
| 7 | `tests/harness/contract.rs:10708` `SCHEMA_PINS` | Two rows, and the array length `13` becomes `15`. Blob from `git hash-object --no-filters <file>` | `every_command_has_a_pinned_schema` |
| 8 | `contract.rs:9598` `every_command_prints_one_json_object` | Match arms: success, problems (doctor), failure | exhaustive match |
| 9 | `contract.rs:10130` `every_command_output_matches_its_schema` | Match arms covering every shape and enum value | exhaustive match |
| 10 | `tests/harness/action.rs` `Action` (32), `checkout` (~96), `Display` (~204) | `Status` and `Doctor` variants | exhaustive matches |
| 11 | `tests/harness/rust.rs` `command_word` (31-45), `wsx_argv` (49-114), argv test (~414) | Both words, no arguments | exhaustive matches |
| 12 | `tests/harness/registry.rs` `action_name` (42-56) | Two arms. Leave `ORACLE_ACTIONS` alone: devflow has neither command | exhaustive match |
| 13 | `tests/harness/oracle.rs` (~337) | `not_implemented` arms, as for `InstallHooks` | exhaustive match |
| 14 | A scenario module | One no-GSD scenario per command, `rust_only, rust_enabled`, tagged `CaseKind::NoGsd`, with a devflow-layout `Counterpart` expecting the same exit. A new module also goes in `harness_modules!` (`main.rs:63-73`) and must register a scenario | `every_command_runs_in_a_repo_without_agent_files` |
| 15 | `tests/harness/if02_runtime.rs` (485-490, 531-579) | `status`, `status --json`, `doctor`, `doctor --json` in the `commands` array, whose length is `4`. The masked-tip assertion allows exactly one tip per JSON run; status can print it more than once (workspace tip and main worktree) | manual: nothing fails if this is skipped |
| 16 | `tests/cli.rs:199-210` | Add `["status", "--json"]` to the refused list. Doctor needs its own test: exit 1, no `git_too_old`, calls exactly `--version` | manual |
| 17 | `docs/json/README.md` | Two table rows; amend "the verdict line goes to stdout and nothing else does" | D-21, manual |
| 18 | `docs/exit-codes.md` | Class table text for status and doctor. No new error kind is needed, so no Kinds row | `src/exit.rs` doc test covers kinds |
| 19 | `README.md` Requirements | "With an older Git, WSX ... exits 6" needs the doctor exception | manual |
| 20 | User document, links from `docs/guard.md`, `worktree.md`, `cut.md` | D-22 | manual |

`tests/if02_scan.rs` needs no edit: it scans all of `src/`. It fails on string literals such as `.claude` or `ROADMAP.md` in the new modules. `tests/harness/coverage.rs` needs none either; it only proves that spawned binaries count towards coverage.

A scenario case that expects a non-zero exit must pin `rust_stderr` [VERIFIED: tests/harness/scenario.rs:495-501]. For doctor's no-GSD scenario, register the four records in a fixture step so both layouts expect exit 0. Consider adding `Action::Doctor` to `is_guard` (`scenario.rs:404-406`), which then demands a known-positive and a clean control.

### gix helpers left dead by D-03

Marked `reason = "first caller in phase 13"` in `src/git/reads.rs` [VERIFIED: src/git/reads.rs:21,86,103,254,310]: `AheadBehind`, `ahead_behind`, `range_walk`, `commit_ids`, `render_ids`. No other code calls them.

Removing them touches only `src/git/reads.rs`:
- the module doc (lines 2-5), and the `BTreeSet` import at line 11, used only by `range_walk`;
- the test helpers `git_ahead_behind`, `git_ids` and `hex`, which only the tests below call, with the test module's own `BTreeSet` import;
- nine tests to delete: `ahead_behind_matches_git`, `ahead_behind_changes_with_the_pair`, `range_walk_matches_git`, `range_walk_changes_with_the_hidden_tip`, `range_walk_with_every_tip_hidden_is_empty`, `range_walk_without_tips_is_empty`, `range_walk_without_tips_refuses_a_missing_hidden_id`, `range_walk_hides_an_annotated_tag_like_git`, `range_walk_from_an_annotated_tag_matches_git`;
- four tests to trim, because they also cover `merge_base` or repeated reads: `a_commit_with_itself_is_its_own_merge_base_and_level`, `parent_and_child_share_the_parent_as_merge_base`, `merge_base_and_ahead_behind_peel_an_annotated_tag_like_git`, `repeated_reads_return_equal_values`.

There is no re-export to drop: `src/git/mod.rs:51` exports only `ChangeKind` and `TreeChange`. Keep `commit_id` (used by `merge_base` and `path_added_by`) and gix's `revision` feature.

`merge_base` is also uncalled outside tests, but its reason is `"no caller in phase 7: ..."`, so D-03 does not cover it. `src/git/repo.rs:1334` uses it in `sha256_repo_opens`. Leave it.

### Anti-Patterns to Avoid

- **Resolving the model twice in one run:** the two reads can see different tips.
- **Guessing "cut" from a `-pr` name, or "made by wsx" from a path or prefix:** D-06 and D-08 forbid it.
- **Catching every landed error as "unknown":** corruption would read as a normal state. Degrade only on named conditions.
- **Printing a hook record's value:** it may hold anything the user wrote.
- **Building JSON from the human lines, or the reverse:** both come from the same report value.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Divergence, stale declarations, hook modes | A second evaluation | `check::run_on` after the split | D-02, D-11 |
| Landed state | A patch-id or ancestry shortcut | `worktree::landed::check` | It handles squash, rebase, update merges and carried conflict resolutions |
| Version parsing | A new parser | `parse_git_version`, `reported_version` | Vendor suffixes are already tested |
| Hook classification | String checks on `git config` output | `classify_registration` | Origin, repeat and partial rules |
| Cut record reading | A lenient reader | `exact_ref`, `read_blob`, `record::parse` | The guard's fail-closed mapping |
| Worktree listing | Parsing `git worktree list` again | `worktree_list` | NUL-framed and tested |
| Byte values in JSON, quoted names and commands | Lossy strings | `json::bytes`, `c_quote`, `shell_word` | Paths and names are bytes |

**Key insight:** each of these rules is already a guard elsewhere. A second copy in a diagnostic command is where a clean `doctor` and a failing `check` would start to disagree.

## Common Pitfalls

### Pitfall 1: Status fails in a shallow clone
**What goes wrong:** exit 6 with a raw git message as soon as one recorded branch's walk reaches the boundary.
**Why it happens:** `history_read` hides the shallow file on purpose, so `rm` fails closed.
**How to avoid:** read `is_shallow` once, before any per-branch work (Pattern 5).
**Warning signs:** a test that uses only depth 2, or no recorded branch, passes.

### Pitfall 2: A broken cut record reads as "not cut"
**What goes wrong:** `for-each-ref` exits 0 and leaves the record out.
**How to avoid:** the sweep in Pattern 4. Test corrupt text, an empty file, a dangling symbolic ref and a missing object as separate cases.
**Warning signs:** the only D-09 test uses a malformed blob, which the listing does show.

### Pitfall 3: The same gap for `refs/wsx/new/`
**What goes wrong:** `sync::read_ref` uses the listing, so a corrupt record reads as unrecorded.
**How to avoid:** either accept it, as `wsx rm` does today, or use `exact_ref` per branch at three children each. CONTEXT decides nothing here; state the choice in the plan.

### Pitfall 4: Missing worktree directories
**What goes wrong:** a child started in a directory that is gone fails the run, and a locked entry is not flagged prunable.
**How to avoid:** run every per-branch child in the current worktree, as `history_read` does. Call `worktree_dir_exists` [VERIFIED: src/sync/mod.rs:749-758] before anything that needs the entry's directory.

### Pitfall 5: Worktrees with no usable branch
**What goes wrong:** `WorktreeEntry.branch` is `None` for detached and bare entries alike, and an entry with a corrupt HEAD also has no branch line. An unborn branch (`worktree add --orphan`) has a name and no ref.
**How to avoid:** treat "no ref" as no tip, with null landed state. A rebase in progress shows as detached; `sync::is_rebasing` can name the branch, but D-05 asks only that the worktree be listed.

### Pitfall 6: "Landed" read as "merged"
**How to avoid:** print them as separate facts, and print `no_changes` as "no changes". The five method names are `no_changes`, `content`, `squash`, `merge`, `commits` [VERIFIED: docs/worktree.md:208-214].

### Pitfall 7: Status exits 0 with divergence
**What goes wrong:** a caller copies `run_check`, which maps problems to exit 1.
**How to avoid:** test a diverged repo: status 0, check 1, doctor 1 (D-04).

### Pitfall 8: Doctor runs a second git child below the floor
**How to avoid:** return right after the probe. Assert the fake git's log is exactly `--version` at 2.53 and 2.54.

### Pitfall 9: A fetch hint for a local integration branch
**What goes wrong:** `BaseRefMissing` and `NoIntegrationBranch` carry `remote: Option<Vec<u8>>`; for `BaseRefMissing`, "`None` for a local integration branch" [VERIFIED: src/model/mod.rs:228-240]. A fetch command is wrong there.
**How to avoid:** print the fetch only when `remote` is set. `NoIntegrationBranch` names several tried refs; list them all.

### Pitfall 10: Hook modes vanish with the base ref
**What goes wrong:** `check_hooks` needs the model, so a missing base ref skips the hook-mode check as well as divergence.
**How to avoid:** list both as skipped (D-16). Hook registration needs no model and still runs.

## Code Examples

Shapes for the seams. Names not quoted elsewhere in this file are proposals.

### Requirements table and probe

```rust
// src/git/spawn.rs: one table for the refusal and doctor (D-19).
pub struct GitRequirement {
    pub minimum: (u32, u32),
    pub commands: &'static str,
}
pub const RUNTIME_FLOOR: GitRequirement =
    GitRequirement { minimum: MIN_GIT_VERSION, commands: "every Git-backed command" };
pub const CONFIG_HOOKS: GitRequirement =
    GitRequirement { minimum: (2, 54), commands: "install-hooks" };

pub struct GitVersion { pub reported: String, pub parsed: Option<(u32, u32)> }

impl GitVersion {
    /// An unreadable version meets nothing (D-20).
    pub fn meets(&self, need: &GitRequirement) -> bool {
        self.parsed.is_some_and(|version| version >= need.minimum)
    }
}
```

### Lock-free hook read

```rust
// src/git/config.rs, beside classify_workspace_keys.
pub fn classify_hooks(&self, cwd: &Path) -> Result<RegistrationState, Error> {
    let config = self.common_dir(cwd)?.join("config");
    let records = self.reserved_hook_records(cwd, &config)?;
    Ok(classify_registration(&records))
}
```

### Ahead/behind

```text
git --no-replace-objects rev-list --left-right --count <workspace tip>...<integration tip>
stdout: "3\t0\n"   (ahead, tab, behind)
```

Pass object ids, never names. Parse strictly: two decimal numbers, one tab, one newline; anything else is `GitBadOutput`. On a grafted repo git may print deprecation hints on stderr with exit 0.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| gix `ahead_behind` planned for phase 13 | git binary | D-03 | Five helpers removed |
| One global Git minimum | Runtime floor plus a separate config-hook capability | Phase 10.1, D-18 | Two diagnoses, one table |
| "The verdict line goes to stdout and nothing else does" | Status prints its report there | D-21 | `docs/json/README.md` amended |

**Deprecated/outdated:** git calls `info/grafts` deprecated and says it will be removed. The Commands table in `README.md` describes the frozen Python tool's `status` and `doctor`, not these.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Landed cost grows linearly with the number of worktrees, giving 45 to 100 s for 20 unlanded branches at 3,000 integration commits | Pattern 6 | Only the size of the benefit from sharing; the repeated work itself is in the source |
| A2 | Unlocked config reads are safe because Git and wsx both publish by rename. wsx's rename is in the source; Git's own behaviour was not tested here | Pattern 3 | A torn read would show as a false problem in one run |
| A3 | No consumer depends on `landed` being non-null in a shallow repo | Pattern 5 | A schema change before the first release |

## Open Questions (RESOLVED)

1. **What does status report in a shallow repository?** RESOLVED by D-24.
   - What we know: D-03's "works" and D-07's landed check conflict. `sync` refuses such a repo with exit 5.
   - What's unclear: whether the operator prefers null landed state or a refusal like sync's.
   - Recommendation: exit 0, the count as git gives it, a `shallow` marker, null `landed` and `merged` with a reason. This keeps D-03 and D-04 and amends D-07. Settle it first, because it shapes the schema.

2. **Does one timed-out landed check fail the whole status?** RESOLVED by D-28.
   - What we know: each child has a 10 s limit, and D-04 says status exits 0 "whenever it could report".
   - Recommendation: report that branch as not judged, with the reason, for `GitTimedOut` only. Every other error still fails the run. Record it as a decision.

3. **Is `merged` given for unrecorded branches?** RESOLVED by D-28 (null, as `landed`).
   - What we know: D-06 makes `landed` null for them and does not mention `merged`. It costs one child per branch.
   - Recommendation: null for both, so the pair is judged or not judged together.

4. **Where do the property tests go?** RESOLVED by the plans: `src` test modules.
   - What we know: the operator's general convention is `tests/*_properties.rs` run by a `property-tests` job. This repo has neither that file pattern nor that job; its property tests are in `src` test modules with `PROPERTY_CASES: u32 = 2048`, because a binary crate exposes nothing to `tests/`.
   - Recommendation: follow the repo. `scripts/check.sh test` runs them.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| git | everything | yes | 2.56.1 | none |
| Rust toolchain | build | yes; `cargo build --locked --offline` succeeded | pinned by `rust-toolchain.toml` | none |
| cargo-nextest | `scripts/check.sh test` | yes, on PATH; version not compared with the pin | pinned in `scripts/install-tools.sh` | container gate |
| git 2.53, 2.54, 2.55 binaries | compatibility fixtures | not looked for | none | fake git answering `--version` (`testing::fake_git`, or the script in `tests/cli.rs:144-157`) |

**Missing dependencies with no fallback:** none found.
**Missing dependencies with fallback:** old Git versions, covered by fixtures only.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | cargo-nextest, plus proptest in `src` test modules |
| Config file | `.config/nextest.toml` |
| Quick run command | `scripts/check.sh test -E 'test(=<module>::<name>)'` |
| Full suite command | `scripts/check.sh all` |

### Phase Requirements → Test Map

Test names are proposals. "Wave 0" means the test does not exist yet.

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| STAT-01 | Branches, remotes and ahead/behind equal git's own answers in a diverged repo | contract | `scripts/check.sh test -E 'test(=contract::status_reports_the_resolved_model)'` | Wave 0 |
| STAT-01 | Diverged repo: status 0, check 1, doctor 1 | contract | `... 'test(=contract::status_exits_zero_with_divergence)'` | Wave 0 |
| STAT-01 | Cut by record: unrelated PR name is cut, `-pr` name without a record is not | contract | `... 'test(=contract::status_matches_cuts_by_recorded_source)'` | Wave 0 |
| STAT-01 | Stale record listed with its PR branch gone | contract | `... 'test(=contract::status_lists_a_cut_whose_pr_branch_is_gone)'` | Wave 0 |
| STAT-01 | Corrupt, empty, dangling, symbolic, missing and malformed records each exit 5 `cut_record_invalid`; control: intact record exits 0 | contract | `... 'test(=contract::status_refuses_each_broken_cut_record)'` | Wave 0 |
| STAT-01 | Each landed method, not landed, and unrecorded; same verdict as `wsx rm` | contract | `... 'test(=contract::status_landed_agrees_with_rm)'` | Wave 0 |
| STAT-01 | Prunable, locked-missing, detached and unborn worktrees all listed, exit 0 | contract | `... 'test(=contract::status_lists_every_worktree)'` | Wave 0 |
| STAT-01 | Depth-1 repo with a recorded merged branch does not exit 6; control: full clone gives a verdict | contract | `... 'test(=contract::status_in_a_shallow_repo)'` | Wave 0 |
| STAT-01 | Matching rule: a branch gets exactly the records whose source equals it, for any byte names | property | `... 'test(=status::tests::cuts_match_exactly_their_source)'` | Wave 0 |
| STAT-01 | Integration patch-ids are read once for branches sharing a merge base | unit (`counting_git`) | `... 'test(=status::tests::integration_patches_are_read_once)'` | Wave 0 |
| STAT-02 | 2.53 gives two problems, 2.54 one, 2.55 none; vendor suffix kept; calls are only `--version` below the floor | CLI | `... 'test(=doctor_separates_the_git_diagnoses)'` | Wave 0 |
| STAT-02 | A higher version never adds a problem, and the floor problem appears exactly when `ensure_version` refuses | property | `... 'test(=git::spawn::tests::requirements_are_monotonic)'` | Wave 0 |
| STAT-02 | Absent, partial, repeated, foreign and other-origin records; value never printed; no lock taken and config unchanged with `config.lock` present | contract | `... 'test(=contract::doctor_reports_hook_registration)'` | Wave 0 |
| STAT-02 | Missing base ref is a problem, with divergence and hook modes skipped | contract | `... 'test(=contract::doctor_reports_a_missing_base_ref)'` | Wave 0 |
| STAT-02 | Doctor's divergence list equals `check --json`'s for every kind | contract | `... 'test(=contract::doctor_divergence_equals_check)'` | Wave 0 |
| STAT-02 | Healthy repo: exit 0, empty `problems`, nothing skipped, one verdict line | contract | `... 'test(=contract::doctor_is_quiet_when_healthy)'` | Wave 0 |
| STAT-01, STAT-02 | Schema, pin and envelope | contract | `... 'test(=contract::every_command_output_matches_its_schema)'` | exists, needs arms |
| STAT-01, STAT-02 | Runs with no agent files | harness | `... 'test(=registry::every_command_runs_in_a_repo_without_agent_files)'` | exists, needs scenarios |
| STAT-01, STAT-02 | Output independent of agent files | harness | `... 'test(=if02_runtime::check_output_does_not_depend_on_agent_files)'` | exists, needs commands |

A read-only assertion (every ref, config and worktree file unchanged) belongs in both commands' scenarios; `no_change(0)` provides it. The test-binary prefix nextest expects should be confirmed with one named run before the plan's commands are fixed.

### Sampling Rate

- **Per task commit:** the task's named tests, one per command, chained with `&&`
- **Per wave merge:** `scripts/check.sh all`
- **Phase gate:** full suite green, plus `scripts/check-in-container.sh`, before `/gsd-verify-work`

### Wave 0 Gaps

- [ ] `Action::Status` and `Action::Doctor` with their exhaustive-match arms
- [ ] Contract fixtures: recorded branch per landed method, cut record writer, broken-record variants, depth-1 clone with a recorded branch
- [ ] `COMMANDS` entries, schemas and pins must land in one commit with their dispatch arms, since the contract tests fail on any partial state
- [ ] No framework install needed

### Suggested order

1. Seams with no output change: `run_on`, version probe and table, `classify_hooks`, shared cut-record read, `landed` visibility and shared patch-ids. Existing tests are the control.
2. Doctor, complete with schema, contract arms and docs.
3. Status, complete with schema, contract arms and docs.
4. gix helper removal in its own commit.

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | none |
| V3 Session Management | no | none |
| V4 Access Control | no | Repository ownership is judged by `Repo::discover` (`foreign_owner`), unchanged |
| V5 Input Validation | yes | `record::parse`, `parse_git_version`, strict parse of the ahead/behind line, `ObjectId::from_hex` |
| V6 Cryptography | no | none |

### Known Threat Patterns for a git-reading CLI

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Control bytes in branch names, paths or record text reaching the terminal | Tampering | `c_quote` for every displayed name |
| A printed fix command carrying shell syntax from a branch or remote name | Elevation of privilege | `shell_word`, prose when it cannot quote |
| Secrets in a foreign hook record's value | Information disclosure | Print key, scope and origin only (D-13) |
| Option injection through a branch name | Tampering | Full ref names and object ids only |
| Replace refs altering what is read | Spoofing | Model resolved first; `--no-replace-objects` on every history child |
| A diagnostic that writes, fetches or takes a lock | Tampering | No `register_hooks` call, `--no-lazy-fetch` reads, unchanged-repository assertion |
| A hidden broken record reported as "not cut" | Repudiation | Pattern 4's sweep, exit 5 |

## Sources

### Primary (HIGH confidence)

- Source read this session: `src/cli/mod.rs`, `src/cli/commands.rs`, `src/check/mod.rs`, `src/check/report.rs`, `src/model/mod.rs`, `src/worktree/landed.rs`, `src/worktree/rm.rs`, `src/sync/mod.rs`, `src/cut/mod.rs`, `src/cut/record.rs`, `src/guard/pre_commit.rs`, `src/git/{spawn,config,refs,reads,range,merge,patches,trees,worktrees,repo}.rs`, `src/exit.rs`
- Tests: `tests/cli.rs`, `tests/if02_scan.rs`, `tests/harness/{contract,registry,scenario,rust,hooks,if02_runtime,coverage}.rs` (contract.rs in the parts cited)
- Docs: `docs/json/README.md`, `docs/exit-codes.md`, `docs/worktree.md`, `docs/guard.md`, `README.md`
- Scratch repositories on git 2.56.1 with a debug build of this checkout: depth-1 and depth-2 clones, grafts, eight cut-ref shapes, odd worktrees, landed-check timing. All removed afterwards.

### Secondary (MEDIUM confidence)

- gix-ref 0.69.1 source in the local cargo registry (`store/file/loose/iter.rs`, `overlay_iter.rs`): read, not run
- `MEMORY-RECALL.md` in this phase directory

### Tertiary (LOW confidence)

- None. No web source was used; every question was about this repository or local git behaviour.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - nothing new is added
- Architecture: HIGH - each seam was read in the source, and each has an existing caller
- Pitfalls: HIGH for git behaviour reproduced in scratch repositories; MEDIUM for cost figures

**Research date:** 2026-12-24
**Valid until:** 2027-01-23, or until `src/check`, `src/git` or `tests/harness/contract.rs` changes; cited line numbers move with any edit
