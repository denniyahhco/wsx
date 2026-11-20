---
phase: 06
phase_name: "Pre-push guard"
project: "wsx"
generated: "2026-11-20"
counts:
  decisions: 8
  lessons: 6
  patterns: 6
  surprises: 5
missing_artifacts: []
---

# Phase 06 Learnings: Pre-push guard

## Decisions

### Discover refusals fall back to a local-config read (D-04)
On a `Repo::discover` refusal inside the hook, the guard reads only `wsx.sourceBranch` with `git config --local` (GIT_CONFIG removed): set means refuse with the discover reason plus the bypass; unset means exit 0.

**Rationale:** Owner chose this over refusing in every repository; it fails closed in configured repos (CONF-07) without blocking pushes in unrelated repos. A failed fallback read refuses (exit 6), never reads as unconfigured.
**Source:** 06-CONTEXT.md, 06-03-SUMMARY.md

---

### Range, tip and per-commit paths are read through the git binary, not gix (D-06/D-07)
The guard uses `git rev-list`, `git diff-tree --stdin --raw -z --no-renames` and `ls-tree --full-tree` with `--no-relative`, `--no-ext-diff`; renames appear as delete plus add and merges diff against the first parent.

**Rationale:** The guard then sees history exactly as git does; options that can hide or rewrite a path are turned off. gix `range_walk`/`tree_diff` are not used.
**Source:** 06-CONTEXT.md, 06-02-SUMMARY.md

---

### Grafts and shallow repos are refused for checked refs only
A configured repo with grafts (`info/grafts`, GIT_GRAFT_FILE) or shallow history refuses a checked ref (exit 5); a delete and the workspace push still pass. Range children run with GIT_GRAFT_FILE and GIT_SHALLOW_FILE pointing at nonexistent paths, so a file written after the check cannot shorten the range.

**Rationale:** A graft or shallow boundary hides a commit carrying a personal path from the range (reproduced on git 2.56.1); owner decision replaced the first call that grafts need no refusal.
**Source:** 06-CONTEXT.md, 06-04-SUMMARY.md

---

### The workspace-branch exemption is bound to the push remote and a saved push URL (D-09)
The exemption needs the exact workspace ref, git's first hook argument equal to `wsx.pushRemote`, and git's second argument among the saved push URLs (`git remote get-url --push --all` with config-scoped env removed). A push to the base remote or an unsaved URL is checked like any ref.

**Rationale:** Owner decision replaced exempting the workspace branch on every remote. Verified through real pushes that one-off `-c`/GIT_CONFIG_COUNT URLs and a one-off pushRemote do not move the exemption.
**Source:** 06-CONTEXT.md, 06-01-SUMMARY.md, 06-03-SUMMARY.md

---

### Range bounds are the remote old value and the base-remote integration tip (D-08)
The range is `<local-oid> ^<remote-oid> ^<base-remote>/<integration>`, each exclusion only when non-zero, never bounded by remote workspace refs or a local branch; a missing base remote refuses a checked ref (exit 4) rather than bound locally.

**Rationale:** Remote workspace refs would hide leaked commits; a local bound is not what the remote holds.
**Source:** 06-CONTEXT.md, 06-02-SUMMARY.md, 06-04-SUMMARY.md

---

### WSX_SKIP=1 is read first and only the exact value skips (D-03)
Read before any repo read, so it also bypasses D-04 refusals; exits 0 with one stderr line. Every non-zero pre-push run past parsing ends with the bypass hint; docs/guard.md names `--no-verify` as disabling every hook.

**Rationale:** GUARD-03 needs a documented escape that cannot be triggered by accident.
**Source:** 06-CONTEXT.md, 06-01-SUMMARY.md, 06-05-SUMMARY.md

---

### pre-push is a COMMANDS entry under IF-01/IF-02 with a pinned v1 schema and reused exit classes (D-01/D-02)
`wsx pre-push <remote> <url> [--json]`: leak refusal 1, fail-closed refusals take their cause's class (4/5/6), not-configured exits 0 (not 3). `pre-push.v1.schema.json` is pinned in SCHEMA_PINS; the push URL never reaches stdout, stderr or JSON.

**Rationale:** The command name is what Phase 11's install-hooks writes into users' git config and the schema pin is permanent (costly to reverse); the guard must never block pushes in an unrelated repo.
**Source:** 06-CONTEXT.md, 06-01-SUMMARY.md, 06-05-SUMMARY.md

---

### TDD gate override for plan 06-07 kept as `fix`, history not rewritten
The operator chose to keep the `fix(06-07)` GREEN commit and treat `tdd.review-checkpoint`'s "missing: GREEN" as advisory for that plan.

**Rationale:** The plan prescribed `fix`; RED precedes it with RED_EVIDENCE_OK, and GSD's convention has no GREEN type for a bug-fix TDD plan.
**Source:** deferred-items.md

---

## Lessons

### A gitlink hidden by submodule ignore config evaded the range read
`ignore = all` in the checkout's `.gitmodules` made `diff-tree` print no record for a gitlink added then removed at `.planning`; verification scored 5/6 until 06-07 added `--ignore-submodules=none` to PATHS_ARGS.

**Context:** Found by verification as WR-01; reproduced at RED with an untracked `.gitmodules` (wsx exit 0 against 1), so the committed-.gitmodules fallback was not needed.
**Source:** 06-07-SUMMARY.md, 06-VERIFICATION.md

---

### cargo-mutants 27.1.0 drops executable bits in its build copy
The unmutated baseline failed on `guard::fork_layout::oracle` (exit 126) and no mutant ran; the mutation pass excludes `::oracle` cases (28 of 172 tests).

**Context:** Oracle cases run devflow scripts only, never wsx, so they cannot catch a mutant in the mutated files. Logged open in deferred-items.md; fix options are setting modes from the git index in the harness or a later cargo-mutants.
**Source:** 06-06-SUMMARY.md, deferred-items.md

---

### A scratch-clone control commit races git auto maintenance
The freshness control's `rm -rf` failed "Directory not empty" because detached auto maintenance wrote commit-graphs; the block passes with `maintenance.auto=false` via GIT_CONFIG_COUNT.

**Context:** Reproduced twice, also with hooks off. Future plans copying this control should add `-c maintenance.auto=false`.
**Source:** 06-06-SUMMARY.md, deferred-items.md

---

### Mutation pass found a real test gap beyond the plan's three mutants
The first pass (head 3a8958a) missed `guard/mod.rs:141:21` (`is_missing_integration()` guard to true); a new direct test `missing_manifest_object_refuses_a_delete` killed it. The final pass: 105 listed, 82 caught, 1 missed (an allowlisted equivalent), 22 unviable.

**Context:** The one equivalent mutant (`no_history_files` defaults) was shown equivalent by measurement: git 2.56.1 reads no graft or shallow file under an empty variable, as under a nonexistent path.
**Source:** 06-06-SUMMARY.md

---

### Review-found defects remain open after the phase
06-REVIEW-DISPOSITION.md records 8 findings, all `open`: WR-01..WR-04 (including that the documented fix for a hit is itself refused, a `--json` hit refusal not ending stderr with the bypass hint, and a `None` status reported as `Deleted`) and IN-01..IN-04 (D-07 pin checks presence not precedence; one-hit assertion; untracked-only .gitmodules coverage; global/system one-off URL counted as saved). WR-01 is the one 06-07 fixed.

**Context:** The disposition table shows WR-02..WR-04 and IN-04 "not in the current review"; no row is triaged to fixed, skipped or deferred.
**Source:** 06-REVIEW-DISPOSITION.md, 06-REVIEW.md

---

### GSD tooling defects surfaced during execution
`state.advance-plan` left STATE.md "Plan: 6 of 6" with 7 plans done; the execute-phase post-merge gate sniffed `cargo test` (`workflow.test_command` unset), which fails four gate_controls cases on nextest version resolution (0.9.152 against expected 0.9.148); 06-03's supplied root-pin guard always halted `pin-unbound`.

**Context:** Bypasses: gate taken as `scripts/check.sh all` (1053 passing); root pin checked with the placeholder arm restored. Fix options for the first two stay open.
**Source:** deferred-items.md, 06-03-SUMMARY.md

---

## Patterns

### Real `git push --dry-run` through a recording wrapper hook as the Rust harness adapter
One push per action with forced refspecs through a config-based hook (`hook.wsxguard.command`, GIT_CONFIG_COUNT pairs or local config); the exit a scenario judges is wsx's recorded one.

**When to use:** Any scenario that must prove behaviour under git's real hook environment, stdin and arguments.
**Source:** 06-01-SUMMARY.md

---

### Parse a NUL-framed git stream that mixes headers and paths by position
Each path follows its own ':'-led raw record; no token is compared with an id, so an empty commit, a file named like a commit id and a name-only shape are handled.

**When to use:** Reading `diff-tree --raw -z` or any stream where a path could look like a header.
**Source:** 06-02-SUMMARY.md

---

### Direct `#[test]` for checks no scenario can drive
When the harness observer reads every tip blob or a case needs a subdirectory cwd or a missing object, build the fixture like `run_case` with no observer; controls on git's own output go in the same test (live setting, flag, clean branch).

**When to use:** Guard checks the shared scenario machinery would abort or cannot express.
**Source:** 06-02-SUMMARY.md, 06-06-SUMMARY.md, 06-07-SUMMARY.md

---

### Oracle record per new scenario with a Parity or `fixed:` class
Each scenario records what the devflow oracle does; where the oracle passes something the guard must refuse, the scenario is `fixed:` and expects the refusal. Every scenario carries the shared known-positive and clean controls.

**When to use:** Porting a guard whose predecessor is the reference but is known to let some pushes through.
**Source:** 06-02-SUMMARY.md, 06-04-SUMMARY.md

---

### Negative control by reverting a mutation by hand, and in-test controls for checkers
Each plan breaks the behaviour once (for example `url_is_saved` always true, `bounds` without the integration tip, grafts checked before stdin) and shows the named tests fail, then reverts; the doc check carries its own control (the doc without the --no-verify sentence fails).

**When to use:** Any new test or check that could pass for the wrong reason.
**Source:** 06-01-SUMMARY.md, 06-02-SUMMARY.md, 06-04-SUMMARY.md, 06-05-SUMMARY.md

---

### Settle exemptions first, then run fail-closed refusals only for a checked ref
`guard::run` resolves every update's exemption before any refusal, then, only when an update is checked, raises the missing integration ref, grafts, shallow, no base remote and an unfetched old value in that order; deletes and workspace pushes pass in a grafted or shallow repo.

**When to use:** Fail-closed guards that must not block pushes the policy exempts.
**Source:** 06-04-SUMMARY.md, STATE.md

---

## Surprises

### The oracle passes pushes the contract requires refusing
The oracle passed workspace/dev pushed to a fork's base remote and an empty `.planning` tree (git log lists no path for an empty tree), rename-out of a personal path, the `-s ours` merge and the annotated tag.

**Impact:** Those scenarios are `fixed:` cases expecting a refusal rather than Parity ones.
**Source:** 06-01-SUMMARY.md, 06-02-SUMMARY.md, 06-04-SUMMARY.md

---

### Untracked .gitmodules was enough to reproduce the submodule-ignore miss
The plan expected it might need a committed `.gitmodules` from a linked worktree; the untracked one in the develop checkout reproduced the miss at RED.

**Impact:** The RED fallback path was not needed.
**Source:** 06-07-SUMMARY.md

---

### A graft or shallow file written after the check could still shorten the range
This shaped the design: the range children run with GIT_GRAFT_FILE and GIT_SHALLOW_FILE set to nonexistent paths, and the 06-06 equivalent-mutant measurement showed an empty value behaves the same.

**Impact:** The refusal check alone was not enough; the children are made immune as well.
**Source:** 06-04-SUMMARY.md, 06-06-SUMMARY.md

---

### Plan 07's SC5 re-measure cost 31 minutes
The fresh cargo-mutants pass at the fixed head took 31 min of a 40 min plan; the saved 06-06 checks refused the stale result with a freshness error, and the allowlisted mutant's line moved from :202:9 to :206:9 with the body unchanged.

**Impact:** The mutation pass dominates plan time; each source edit to range.rs forces a full re-pass and an allowlist line update.
**Source:** 06-07-SUMMARY.md

---

### Plan 06 took 50 min for two tasks against 10-27 min for plans 01-05
Plan 06 (mutation pass and phase gate) took 50 min and touched one test file; plan 05 took 10 min.

**Impact:** Mutation-pass plans are the long tail of the phase's timing (STATE.md velocity rows).
**Source:** 06-06-SUMMARY.md, STATE.md
