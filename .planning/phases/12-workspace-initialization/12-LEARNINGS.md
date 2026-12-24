---
phase: 12
phase_name: "Workspace initialization"
project: "wsx"
generated: "2026-12-24"
counts:
  decisions: 6
  lessons: 8
  patterns: 6
  surprises: 5
missing_artifacts: []
---

# Phase 12 Learnings — Workspace initialization

PR #131 merged into develop as `77282dd`. Some commits cited from the fix rounds exist only on the feature branch.

## Decisions

### Commit the manifest before writing the config keys

`wsx init --apply` commits `.wsx.conf` first and writes the four `wsx.*` keys last, under Git's config lock. A rerun after an interruption completes only the missing keys. It needs the original declaration flags or `--accept-existing-manifest`, because init cannot otherwise tell its own manifest from one a hook or a person changed.

**Rationale:** Keys without a manifest make every other command fail closed. A manifest without keys leaves the repository unconfigured and can be completed later.

**Source:** [12-CONTEXT.md](12-CONTEXT.md) D-13, D-15, D-29, D-31, [12-06-SUMMARY.md](12-06-SUMMARY.md), [12-17-SUMMARY.md](12-17-SUMMARY.md)

### Prove a commit is init's by a random line in its own message

Each manifest commit ends with `Wsx-Init-Run: <id>`, where the id is 128 bits from `/dev/urandom`. init names a commit as its own only when the message, read past replace refs, holds this run's exact line. A failed random read stops the run before any write.

**Rationale:** The proof has to live in the object it describes. Content shape, reflog position and an inherited environment variable each let a copied commit pass. If a hook drops the line, init names no commit, which is the safe failure.

**Source:** [12-CONTEXT.md](12-CONTEXT.md) D-34, D-36, [12-23-SUMMARY.md](12-23-SUMMARY.md), #112 (`6a59bd3`), #115 (`cc4e93c`)

### Refuse when the default branch cannot be ruled out

With `wsx.protectedBranches` unset, init refuses a workspace branch in two cases: the base remote has no usable cached HEAD and also has that branch, or its cached HEAD names that branch even though the target ref is missing. The commit guard's own protected set still guesses nothing.

**Rationale:** "Default unknown" had been treated as "nothing to protect", so `--workspace main` committed on `main`. The narrow rule does not block every pushed workspace branch, and one `git remote set-head` clears it.

**Source:** [12-CONTEXT.md](12-CONTEXT.md) D-35, D-36, #113 (`5dba42e`), #114 (`28b460c`)

### Stage by creation patch and unstage by deletion patch

init writes its blob with `git hash-object -w`, stages that id with a creation patch through `git apply --cached`, and removes it with a binary deletion patch. It then reads the index again and reports any entry still there.

**Rationale:** Git refuses the creation patch when an ordinary entry exists, and it compares and removes under one index lock. `git add` followed by a check and `git rm --cached` could replace or remove another writer's entry.

**Source:** [261224-idx EVIDENCE.md](../../quick-batches/261224-idx/EVIDENCE.md), #135 (`13cf408`)

### Accept the remaining rollback windows by name and keep the issue open

The operator accepted the remaining file, branch and index-entry windows as overrides for must-haves 12-07.5 and 12-14.5 and as documented exceptions to two prohibitions. #136 stays open, and `docs/init.md` lists the windows.

**Rationale:** They need another process to act at one moment while a failed run rolls back, and a fix adds failure cases of its own. The record says this accepts known gaps and does not claim the must-haves hold.

**Source:** [12-VERIFICATION.md](12-VERIFICATION.md), [12-UAT.md](12-UAT.md) item 12, #136

### Freeze a JSON schema at its first release

`init.v1` was edited in place several times during the phase, with its pin updated each time. The operator accepted this, and `docs/json/README.md` now says a schema becomes immutable on its first release.

**Rationale:** Nobody can depend on an unreleased version, so a bump for each gap plan would publish versions nobody used. The pin test still makes every edit deliberate.

**Source:** [12-13-SUMMARY.md](12-13-SUMMARY.md), [12-21-SUMMARY.md](12-21-SUMMARY.md), [12-UAT.md](12-UAT.md) item 6

## Lessons

### Replace a proof that keeps failing instead of tightening it

"Is this commit init's?" took four mechanisms. Content shape accepted an identical commit on another branch (#107). A reflog count read the wrong branch's log (#110). A per-run reflog action was inherited by hooks (#112). The line in the commit message ended the series.

**Context:** Each fix closed the reported case and kept inferring identity from something outside the commit. After the second failure of one proof, ask what evidence a copy made earlier could not carry.

**Source:** [12-21-SUMMARY.md](12-21-SUMMARY.md) (`3a0f02c`), [12-22-SUMMARY.md](12-22-SUMMARY.md) (`c5d6589`), [12-23-SUMMARY.md](12-23-SUMMARY.md) (`6a59bd3`)

### Weigh an accepted risk again when its data moves

The run id began as process id plus clock time in a local reflog, where a collision was an accepted low risk. D-34 moved the same id into a commit that gets pushed, and the acceptance was carried over without a new look.

**Context:** #115 names this as the missed safeguard. When a mechanism is replaced, recheck each threat row that was accepted because of where the old data lived.

**Source:** [12-SECURITY.md](12-SECURITY.md) T-12-72, T-12-79, T-12-85, #115

### Try to reproduce a window before proposing to defer it

#135 was filed from source reading, with none of its cases reproduced. A short script then reproduced the restaging windows, and verification dropped to 196 of 199.

**Context:** A wrapper around `git`, or a hook, that acts at the exact step makes a narrow race deterministic. It shows what the tool does in the window, not how often the window is hit.

**Source:** [issue-135-repro.sh](evidence/issue-135-repro.sh), [12-VERIFICATION.md](12-VERIFICATION.md), #135

### Test the applied path with the caller's Git environment set

With `GIT_INDEX_FILE` set, init reported `applied` while the standard index showed the new manifest as a staged deletion. The earlier fix, #130, only explained which index the recovery commands read, and its regression test pinned the wrong behavior as expected.

**Context:** `git worktree add` fills the caller's alternate index too, so `wsx new` and `wsx cut` have the same defect (#134). When advice needs a caveat about an ambient variable, first check whether the command should honor that variable at all.

**Source:** [261223-pe1 EVIDENCE.md](../../quick-batches/261223-pe1/EVIDENCE.md), [261224-idx EVIDENCE.md](../../quick-batches/261224-idx/EVIDENCE.md), #130 (`a3d9b5b`), #132 (`24726c2`)

### Review recovery advice as if it were code that deletes things

Several serious findings were in the printed advice. It told the user to revert another branch's commit (#106), or to unstage and delete a manifest the current branch tracks (#127). Two messages printed a command with shell syntax left live in a remote or branch name (#116, and #118, still open).

**Context:** Advice is safe only if it follows from what the run read. Where ownership is unproven, print read-only inspection commands. Quote pasteable commands with the shell quoter and prose with the display quoter.

**Source:** [12-20-SUMMARY.md](12-20-SUMMARY.md) (`b1e5744`), [12-31-SUMMARY.md](12-31-SUMMARY.md) (`274221d`), [261221-ic8 SUMMARY](../../quick/261221-ic8-fix-116-wr-19-set-head-remote-quoting-in/261221-ic8-SUMMARY.md) (`71117de`), #118

### Combine hook behaviors in the fixtures

Separate tests covered a hook that rejects the commit and a hook that rewrites the file. A formatter does both at once, and that case broke the undo: the user saw a Git error instead of the hook's message, and the next run refused over init's own leftover file.

**Context:** The later holder findings follow the same shape: a switch combined with another writer's commit (#120), and a switch to a branch with no commits (#126). List the pairs of events when single events already pass.

**Source:** [12-14-PLAN.md](12-14-PLAN.md), [12-14-SUMMARY.md](12-14-SUMMARY.md) (`2812f4f`), [12-32-SUMMARY.md](12-32-SUMMARY.md) (`382b9f4`)

### Leave the source and build directory alone while a gate runs

A test that reads source files failed because the next task's file was written while the gate ran. In a later round, a focused rerun started before the full run ended and replaced the shared test binary, which caused launch errors.

**Context:** Both looked like product failures. Run a parallel check in a separate checkout or build volume. Do not pipe a gate through `tail` either: that hid a Clippy failure in 12-01.

**Source:** [12-04-SUMMARY.md](12-04-SUMMARY.md), [261223-pe1 EVIDENCE.md](../../quick-batches/261223-pe1/EVIDENCE.md), [12-01-SUMMARY.md](12-01-SUMMARY.md) (`47ea8d3`)

### Reserve a commit scope before a fix round uses it

The external review round committed under scopes `12-24` to `12-30` without plans of those numbers. The next gap plans had already been drafted with some of them and had to become 12-31 to 12-33. The last two rounds used `12-34` and `12-35`, which also have no plan or summary.

**Context:** The PR cut replays only phase-scoped commits, so fix rounds need a scope. Tools and readers that look for a plan behind each scope find none, so the evidence file has to say what the scope covers.

**Source:** [261222-pfr EVIDENCE.md](../../quick-batches/261222-pfr/EVIDENCE.md), [12-VERIFICATION.md](12-VERIFICATION.md), `ec8aa7f`

## Patterns

### Judge a proposal with the consumer's own function

init builds a candidate model from its proposal and passes it to `check::evaluate`. A property test asserts that whatever init accepts, `wsx check` passes, and dropping one init rule makes it fail.

**When to use:** When one command writes a file that another command validates. A second copy of the rules drifts. Also assert a minimum share of accepted cases, so the property cannot pass by rejecting nearly everything.

**Source:** [12-01-PLAN.md](12-01-PLAN.md), [12-03-SUMMARY.md](12-03-SUMMARY.md)

### Check a ref's kind while the prepared transaction holds its lock

Prepare the ref transaction, read the exact ref, and commit only if it is still direct and at the expected commit. If the reply to the commit is lost, write config only after a fresh direct read shows the intended new tip.

**When to use:** When publishing with an expected old value. An object id check alone passes for a ref that became symbolic but resolves to the same commit, and the update then replaces the alias.

**Source:** [12-33-SUMMARY.md](12-33-SUMMARY.md), #128 (`2188703`)

### Return rollback results as evidence, never as an error

The undo returns an optional leftover that says what it could not confirm. No step uses `?`, so the original hook message or Git error always reaches the user. Each kind of leftover has its own wording and is preserved.

**When to use:** For cleanup after a failure. Run the same rollback from every exit after the first write, including failed reads and timeouts (#133).

**Source:** [12-14-SUMMARY.md](12-14-SUMMARY.md), [12-31-SUMMARY.md](12-31-SUMMARY.md), [261224-idx EVIDENCE.md](../../quick-batches/261224-idx/EVIDENCE.md)

### Put each old defect back, one at a time

The #135 evidence lists nine defects, each restored alone, with the tests that then failed. Earlier plans did the same for each condition of a guard.

**When to use:** For guards with several conditions, and for tests that are green from the start. In quick task 261221-ic8, the ordering test had passed even with the random read moved below the cleanup, and only this kind of control showed it.

**Source:** [261224-idx EVIDENCE.md](../../quick-batches/261224-idx/EVIDENCE.md), [12-23-SUMMARY.md](12-23-SUMMARY.md), [12-VALIDATION.md](12-VALIDATION.md) (`3312383`)

### Prove a read-only run with snapshots that have their own controls

The evidence script records refs, config, worktrees and index checksums before and after, reads with `--no-optional-locks`, and refuses `--apply`. It was first run on a disposable repository with a ref, index and config change, and each gave `differs`.

**When to use:** Before running a new tool on real repositories. Store large listings as size and checksum. The raw ones came to about 60 MB and would have pushed every ignored file name.

**Source:** [12-11-SUMMARY.md](12-11-SUMMARY.md) (`f7d7c91`), [12-INIT04-EVIDENCE.md](12-INIT04-EVIDENCE.md)

### Allow one literal in one place when a source scan needs an exception

The IF-02 scan permits two agent directory names only in the top-level `AGENTS` constant of `src/init/presets.rs`. Controls show that the same literals elsewhere, or in a nested constant, are still findings.

**When to use:** When a policy scan blocks a legitimate use. Moving the names to a data file or building them at run time would pass the scan by hiding from it. Reversing the earlier rule was the operator's decision.

**Source:** [12-CONTEXT.md](12-CONTEXT.md) D-30, [12-18-SUMMARY.md](12-18-SUMMARY.md) (`508693f`)

## Surprises

### Git reads another branch's reflog when HEAD has none

`git log -g HEAD` falls back to the current branch's reflog when HEAD has no log. `git reflog exists HEAD` does not guard against this, because it succeeds on an empty log file.

**Impact:** Two reads around a commit could come from different logs, so init named a copied commit as its own (CR-05). The verifier's suggested check was tried in a scratch build and still failed.

**Source:** [12-CONTEXT.md](12-CONTEXT.md) D-33, [12-22-PLAN.md](12-22-PLAN.md), #110

### The first atomic index fix still had two holes

Predicting the blob with `git hash-object` gave the wrong id when attributes existed only in the index, and `git add` replaced an entry staged after the preflight.

**Impact:** External review rejected `ce0f12e`. Two more rounds then found cases where init claimed an identical entry although Git had staged nothing (`48eeff2`, `9bfcf90`). `git apply --cached` still replaces intent-to-add and conflict entries, which is one of the accepted windows.

**Source:** [261224-idx EVIDENCE.md](../../quick-batches/261224-idx/EVIDENCE.md), [12-VERIFICATION.md](12-VERIFICATION.md)

### An inode does not identify a file

A hook that deletes init's file and creates another can get the same inode back, so device and inode alone could match the hook's file.

**Impact:** The identity check also compares birth time where the file system records it. The check and the unlink are still separate steps, which is the file window in #136.

**Source:** [12-14-SUMMARY.md](12-14-SUMMARY.md) (`2812f4f`), #136

### The fixture could not build the layout the phase was for

With any integration branch other than `develop`, the harness left the bare remote's HEAD on an unborn branch, so the workspace branch started with no parent.

**Impact:** The fork-shaped tests would have run on a repository no user has. The fixture now points the remote's HEAD at the integration branch and has its own test (#100).

**Source:** [12-09-SUMMARY.md](12-09-SUMMARY.md) (`701dd0d`)

### The real workspaces no longer matched the plan

gsd-core had one workspace candidate, not the two D-02 describes, and it was 1262 commits behind its integration branch. Its preview was `not_ready`, with 3338 unclassified paths.

**Impact:** The merge has to come before init there, and `wsx sync` cannot do it on an uninitialized workspace. Phase 15 needs fresh previews, since these date from 2026-12-20.

**Source:** [12-INIT04-EVIDENCE.md](12-INIT04-EVIDENCE.md), [12-11-SUMMARY.md](12-11-SUMMARY.md)
