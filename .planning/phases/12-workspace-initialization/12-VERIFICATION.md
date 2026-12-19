---
phase: 12-workspace-initialization
verified: 2026-12-19T03:21:00Z
status: gaps_found
score: 83/88 must-haves verified (3/4 roadmap success criteria, 80/84 plan truths)
covered_files:
  - .planning/phases/12-workspace-initialization/12-01-PLAN.md
  - .planning/phases/12-workspace-initialization/12-01-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-02-PLAN.md
  - .planning/phases/12-workspace-initialization/12-02-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-03-PLAN.md
  - .planning/phases/12-workspace-initialization/12-03-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-04-PLAN.md
  - .planning/phases/12-workspace-initialization/12-04-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-05-PLAN.md
  - .planning/phases/12-workspace-initialization/12-05-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-06-PLAN.md
  - .planning/phases/12-workspace-initialization/12-06-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-07-PLAN.md
  - .planning/phases/12-workspace-initialization/12-07-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-08-PLAN.md
  - .planning/phases/12-workspace-initialization/12-08-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-09-PLAN.md
  - .planning/phases/12-workspace-initialization/12-09-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-10-PLAN.md
  - .planning/phases/12-workspace-initialization/12-10-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-11-PLAN.md
  - .planning/phases/12-workspace-initialization/12-11-SUMMARY.md
  - .planning/phases/12-workspace-initialization/12-INIT04-EVIDENCE.md
  - README.md
  - docs/exit-codes.md
  - docs/init.md
  - docs/json/README.md
  - docs/json/init.v1.schema.json
  - docs/legacy-wsx.md
  - scripts/workspace/init-evidence.sh
  - src/check/mod.rs
  - src/check/report.rs
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/mod.rs
  - src/cut/report.rs
  - src/git/commit.rs
  - src/git/config.rs
  - src/git/mod.rs
  - src/git/temp_worktree.rs
  - src/git/testing.rs
  - src/git/trees.rs
  - src/git/worktrees.rs
  - src/init/apply.rs
  - src/init/mod.rs
  - src/init/presets.rs
  - src/init/propose.rs
  - src/init/report.rs
  - src/main.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/fixture.rs
  - tests/harness/init.rs
  - tests/harness/init_flows.rs
  - tests/harness/init_scenarios.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
covered_digest: "v4:sha256:a106533578be1b57d3c87a02c4f824b99d0f20a0f267a830dcd6c064f630a766"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "Roadmap SC3 / 12-06 prohibition: apply moves no ref other than refs/heads/<workspace> and never writes a shared branch (PROJECT.md: Never write shared branches)"
    status: failed
    reason: "CR-03 confirmed. resolve_init accepts any local branch as the workspace branch and apply never consults model::protected_set. With origin/HEAD -> main (so main is in wsx's own protected set) and integration develop, 'wsx init --workspace main --apply' exited 0 and committed 'chore(wsx): add workspace manifest' on main, then wrote wsx.sourceBranch=main. The temporary-worktree path runs hooks on a detached HEAD and publishes with update-ref, so the Phase 11 pre-commit protected-branch refusal never applies. Only the integration branch itself is refused (control: --workspace develop exits 4)."
    artifacts:
      - path: "src/model/mod.rs"
        issue: "resolve_init (line 1056) validates the name and rejects workspace == integration, but never checks protected_set (line 1216)"
      - path: "src/init/apply.rs"
        issue: "commit_manifest (line 226) publishes on refs/heads/<workspace> with no protected-branch check"
    missing:
      - "Refuse a workspace branch in model::protected_set (and wsx.protectedBranches) before any write, in preview and apply, with an error naming the branch and wsx.protectedBranches"
      - "Harness test: --workspace main (base remote default main) refuses with nothing written; control --workspace workspace/dev applies"
  - truth: "12-02: When the integration branch is not merged into the workspace branch, the preview's next step is a plain git merge <base-remote>/<integration> and the human report says so (D-24)"
    status: failed
    reason: "CR-01 confirmed. src/init/mod.rs:722 computes integration_merged = !undeclared || is_ancestor(...).unwrap_or(true), so once every difference is declared the field is true by construction, and next prefers apply over merge (line 735). Repro: origin/develop not an ancestor of workspace/dev; 'wsx init --json --only notes --modified up.txt --modified a.txt' gave outcome ready, integration_merged true, exit 0, next 'wsx init --apply ...'. Applying committed 'modified a.txt' and 'modified up.txt' (upstream's changes); after 'git merge origin/develop', 'wsx check' exits 1 with two stale declarations. The existing-manifest branch hard-codes integration_merged: true (line 649) and is_ancestor errors are swallowed as merged."
    artifacts:
      - path: "src/init/mod.rs"
        issue: "integration_merged short-circuits on !undeclared (line 722-725), hard-coded true at line 649; ready ignores merge state; next chain checks ready first"
      - path: "src/init/report.rs"
        issue: "integration_merged is published in init.v1 JSON as a fact devflow consumes, but is not one"
    missing:
      - "Always compute ancestry and propagate errors; put merge guidance ahead of apply (or make unmerged block readiness)"
      - "Harness test with all upstream paths declared on an unmerged workspace (failing control for current code)"
  - truth: "12-07: A hook that rejects the commit leaves no trace: init removes only its own staged .wsx.conf and the file it wrote, only while the branch is unmoved, and refuses commit_failed with git's message; no config is written (D-26)"
    status: failed
    reason: "CR-02 confirmed. On the holder path, a pre-commit hook that edits .wsx.conf and exits non-zero (the common fixer-hook shape) makes 'git rm --cached' (no -f) refuse, and the ? at src/init/apply.rs:433 turns that into model::Error::Git: exit 6 git_failed, the hook's stderr ('fixer-failed') never shown, and 'git status' shows 'AM .wsx.conf'. A rerun then refuses worktree_manifest_exists. Control: a hook that fails without touching the file gives commit_failed, exit 1, nothing left (also covered by tests/harness/init.rs rejecting_hook_leaves_no_trace, which only uses the non-modifying hook)."
    artifacts:
      - path: "src/init/apply.rs"
        issue: "repo.unstage_path(...)? at line 433 masks the refusal; no blob-id check allows a forced removal of init's own entry"
      - path: "src/git/commit.rs"
        issue: "UNSTAGE_ARGS (line 40) has no force variant"
    missing:
      - "Undo init's own entry even when the hook modified the work-tree file (check staged blob == hash(proposal), then force-remove), and report undo failure as manifest_left: true instead of ?"
      - "Harness test with a hook that modifies .wsx.conf then fails"
  - truth: "12-01: The preview names each of the four settings with its value and source, the integration ref and commit it compared, the proposed manifest bytes and the next command (D-17)"
    status: partial
    reason: "WR-01 confirmed in code: on a tip with a manifest, next is CHECK_NEXT only when check finds problems (src/init/mod.rs:633-634), so a keys_missing preview (D-15's interrupted-apply case) names no next command although the fix is always 'wsx init --apply'. Warning-level; listed so the gap plan picks it up with CR-01's next-chain rework."
    artifacts:
      - path: "src/init/mod.rs"
        issue: "next is None for Outcome::KeysMissing with no check problems"
    missing:
      - "Set next to the apply command for KeysMissing; keep wsx check for already_initialized"
---

# Phase 12: Workspace initialization Verification Report

**Phase Goal:** Set up an existing workspace branch with a reviewed manifest and explicit Git settings using `wsx init`
**Verified:** 2026-12-19T03:21:00Z
**Status:** gaps_found
**Re-verification:** No, initial verification

## Verdict

The bulk of the phase is real and wired: preview, classification, presets, `--manifest`, both apply paths, the locked
key writer, idempotence, docs, schema, the INIT-04 evidence and the disposable end-to-end flows all exist and the full
gate passes (`scripts/check.sh all` exit 0, 1906 passed, 27 skipped, re-run by this verifier). But all three critical
review findings reproduce against the current binary, and each falsifies a declared must-have:

- **CR-03 defeats the phase goal and a PROJECT non-negotiable.** `wsx init --workspace main --apply` commits on a branch in
  wsx's own protected set. The goal is to set up a *workspace* branch; the tool will set up any branch, including
  `main`, bypassing the Phase 11 commit guard.
- **CR-01 defeats D-24 and makes init produce a manifest `wsx check` rejects after the very merge it should have asked for.**
- **CR-02 defeats D-26's "leaves no trace" on a common hook shape and blocks reruns.**

None of the three is covered by a later phase (13 status/doctor, 14 release gate, 15 cutover), so none is deferred.

## Goal Achievement

### Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|-------------------|--------|----------|
| 1 | No manifest: `wsx init` defaults to a read-only preview; `--dry-run` lists every difference and shows the proposed manifest and branch and remote settings | VERIFIED | Repro preview listed modified/added/deleted paths, four settings with sources, compared ref and commit, proposal bytes. INIT-04 snapshots `cmp`-identical (re-checked). Preview tests green in the full suite. Caveat: the reported `integration_merged` fact is wrong in some cases (gap 2), which does not stop the listing itself. |
| 2 | Classify with `--only`, `--modified`, edited proposal, presets; no `shared` lines; round trip through encoder/parser; unclassified or invalid blocks all writes | VERIFIED | `src/init/propose.rs` (`judge`, `from_manifest`, property test `accepted_proposal_passes_check_evaluate`), `src/init/presets.rs` (`expand`); artifact and key-link checks pass for 12-01/03/05; suite green. |
| 3 | Only explicit apply commits a new `.wsx.conf` on the workspace branch and sets the four keys; revalidate; preserve existing manifests and unrelated changes; repeat never overwrites or duplicates | **FAILED** | Apply does all the listed mechanics (12-06/07/08 tests green, `apply_preserves_staged_and_working_changes`, `second_apply_is_already_initialized`), but nothing restricts "the workspace branch" to a non-shared branch: CR-03 reproduced (gap 1). CR-02 also breaks D-26's undo and blocks the rerun (gap 3). |
| 4 | Read-only previews recorded for gsd-core and gsd-pi with no ref/config/index/working-file change; disposable repos show the committed manifest works with `wsx check` and the guards (refused personal push, allowed clean push) | VERIFIED | `12-INIT04-EVIDENCE.md` + `evidence/*/`: `cmp before.snapshot after.snapshot` identical for gsd-core, gsd-pi, gsd-pi-declared (re-run here). `tests/harness/init_flows.rs` `fork_layout_end_to_end`, `single_remote_end_to_end`, `apply_commit_is_signed` pass in the full run. Info: snapshot omits reflogs (IN-07). |

### Plan Truths

84 plan truths across 12-01..12-11. Artifact checks (`verify.artifacts`) pass 27/28 and key links (`verify.key-links`) 29/29. The one
artifact miss (12-02, `src/cli/mod.rs` lacks the literal "wsx init --workspace") is a location deviation: the message lives in
`init::candidates_message`, and a two-candidate repro printed it with exit 3, kind `workspace_candidates`.

| Plan | Truth | Status | Evidence |
|------|-------|--------|----------|
| 12-02 | Unmerged integration: next step is a plain `git merge` (D-24) | **FAILED** | CR-01 repro: ready, `integration_merged: true`, next = apply, on an unmerged workspace |
| 12-07 | A rejecting hook leaves no trace; `commit_failed` with git's message (D-26) | **FAILED** | CR-02 repro: exit 6 `git_failed`, `AM .wsx.conf` left, hook stderr lost |
| 12-01 | Preview names ... the next command (D-17) | PARTIAL | WR-01: `keys_missing` preview has no `next` |
| 12-08 | Two racing applies end with at most one accepted commit and one key write (`verification: backstop`) | ? insufficient_spec | Only per-window injection tests (`moved_workspace_refuses_publish`, `verify_commit_tells_a_race_from_a_rewrite`); no concurrent-run test. Backstop truth: presence + wiring cannot count. Not scored as verified. |
| remaining 80 | All other 12-01..12-11 truths | VERIFIED | Backed by named tests in the green full run and the artifact/key-link checks. Relied on the suite, not re-run one by one. |

**Score:** 83/88 (3/4 roadmap SCs, 80/84 plan truths; 0 present-but-behavior-unverified)

### Prohibitions (all `verification: judgment`, all `status: unresolved` in the plans)

The verdicts below are the LLM's own and are not authoritative. Every one except the violated one is flagged **unverified-prohibition, human review recommended**.

| Plan | Prohibition | LLM verdict |
|------|-------------|-------------|
| 12-06 | Apply moves no ref other than the workspace ref, **never writes a shared branch**, no config before the verified commit | **VIOLATED** (CR-03, gap 1) |
| 12-01 | Preview never writes or contacts a remote | holds (INIT-04 snapshots identical; preview tests) |
| 12-01 | No path classified without an explicit declaration | holds (classification only from declarations/presets/manifest) |
| 12-02 | Never fetches/pushes; no existing error text rewritten | holds (D-04 test; `wsx check` message asserted unchanged) |
| 12-03 | No `shared` entry; no declaration hiding an integration file | holds (`shared_entry`, `hides_shared_path`) |
| 12-04 | No config write without the lock; none on conflict | holds (`write_workspace_keys` under `OwnedLock::acquire`) |
| 12-05 | Presets read names only; no editor or prompt | holds for presets. WR-04: `--manifest` on a FIFO blocks |
| 12-07 | Apply never discards or overwrites user staged/working/untracked changes or an existing `.wsx.conf` | holds narrowly. CR-02 leaves init's *own* file staged, it does not discard user work |
| 12-08 | No second manifest commit; no override of a user key | holds (`second_apply_is_already_initialized`, conflict tests) |
| 12-09 | Disposable checks never copy real workspace files | holds (fixtures are synthetic) |
| 12-10 | Published docs carry no personal path, host or private detail | not checked by this verifier |
| 12-11 | Evidence run never writes real repos | holds (identical snapshots; reflogs not covered, IN-07) |

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| src/init/{mod,apply,propose,presets,report}.rs | VERIFIED | exist, substantive, wired from `src/cli/mod.rs` (`init::run`) |
| src/git/{commit,temp_worktree,config}.rs | VERIFIED | used by init and by cut (`TempWorktree::create`) |
| src/model/mod.rs `resolve_init` | VERIFIED (defect) | wired; missing protected-branch refusal (gap 1) |
| docs/init.md, docs/legacy-wsx.md, docs/json/init.v1.schema.json | VERIFIED | schema pinned; contract test `init_doc_names_every_refusal_kind` |
| tests/harness/init.rs, init_flows.rs, init_scenarios.rs | VERIFIED | registered in `tests/harness/main.rs` |
| scripts/workspace/init-evidence.sh, 12-INIT04-EVIDENCE.md | VERIFIED | workspace-only; verdicts identical |

### Key Link Verification

29/29 declared links verified by `gsd-tools query verify.key-links` (exit 0 for all 11 plans). The missing link is undeclared: `init/apply` to `model::protected_set`, which the commit guard uses (`src/guard/pre_commit.rs:96`) and init does not.

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real | Status |
|----------|------|--------|------|--------|
| init.v1 `integration_merged` | ancestry of integration tip in workspace tip | `is_ancestor` only when undeclared paths exist, else literal `true`, and literal `true` on the existing-manifest branch | No | STATIC (gap 2) |
| init.v1 `differences`/`proposal` | tree diff + candidate model | `repo.tree_diff`, `check::evaluate` | Yes | FLOWING |
| init.v1 `keys` | config classification | `Git::classify_workspace_keys` | Yes | FLOWING (WR-06: conflict records not serialized) |

### Behavioral Spot-Checks

Disposable repos under the session scratchpad with an isolated `GIT_CONFIG_GLOBAL` (no hooks, no signing); built `target/debug/wsx`.

| Behavior | Result | Status |
|----------|--------|--------|
| CR-01: unmerged, all differences declared | `outcome: ready`, `integration_merged: true`, exit 0, next = apply | FAIL |
| CR-01 control: same repo, upstream paths undeclared | `integration_merged: false`, next `git merge origin/develop` | PASS (shows the short-circuit) |
| CR-01 impact: apply, then merge, then `wsx check` | check 0 before merge; after merge exit 1, two "stale declaration" problems | FAIL |
| CR-03: `--workspace main --apply`, origin/HEAD -> main | exit 0, commit on `main`, `wsx.sourceBranch=main` | FAIL |
| CR-03 control: `--workspace develop` (the integration branch) | refused, exit 4, develop unmoved | PASS |
| CR-02: holder path, hook edits `.wsx.conf` then fails | exit 6 `git_failed`, `AM .wsx.conf`, hook stderr lost | FAIL |
| CR-02 control: hook fails without editing | `commit_failed`, exit 1, nothing left | PASS |
| Two workspace candidates | exit 3, `workspace_candidates`, names `wsx init --workspace <branch>` | PASS |
| Full gate `bash scripts/check.sh all` | exit 0; 1906 passed, 27 skipped | PASS |

### Probe Execution

Step 7c: no `scripts/*/tests/probe-*.sh` declared by the phase. The INIT-04 evidence script is workspace-only and was not re-run here because it reads the operator's real repositories. Its recorded snapshots were re-compared with `cmp` instead, and all three were identical.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|-------------|-------------|--------|----------|
| INIT-01 | 12-01, 12-02 | SATISFIED (with gap 2 on D-24 guidance) | SC1 verified; merge guidance wrong when everything is declared |
| INIT-02 | 12-01, 12-03, 12-05, 12-10 | SATISFIED | SC2 verified |
| INIT-03 | 12-04, 12-06, 12-07, 12-08, 12-10 | **BLOCKED** | gaps 1 and 3 |
| INIT-04 | 12-09, 12-11 | SATISFIED | SC4 verified |

All four IDs are claimed by plans, and REQUIREMENTS.md maps no other ID to Phase 12, so none is orphaned. REQUIREMENTS.md already marks INIT-01..04 `[x] Complete`. INIT-03 should not stay Complete until gaps 1 and 3 close.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| src/init/mod.rs | 722-725, 649 | value forced `true` / `unwrap_or(true)` swallowing an error | Blocker | gap 2 |
| src/init/apply.rs | 433 | `?` on the undo path masks the refusal | Blocker | gap 3 |
| src/init/mod.rs | 742 | dead `!ready &&` (IN-02) | Info | none |
| src/init/report.rs, propose.rs | 168-174, 273 | raw control bytes to stderr (WR-03) | Warning | terminal injection from `--manifest` / hook output |
| src/cli/mod.rs | 776 | unbounded `fs::read` of `--manifest` (WR-04) | Warning | OOM on /dev/zero, blocks on FIFO |

There are no TBD, FIXME, XXX, TODO, HACK, `todo!` or `unimplemented!` markers in the phase's init, commit or temp-worktree sources, init tests or evidence script.

### Review Warnings Not Raised to Gaps

WR-02 (the next command repeats invalid flags), WR-05 (the holder's HEAD symref is not re-checked before `commit --only`), WR-06 (JSON drops the conflict records) and IN-01..07 are open in 12-REVIEW-DISPOSITION.md. They are real, but none falsifies a must-have as written, so they stay review items. WR-05 sits next to gap 1: a branch switch inside the window can put init's commit on a shared branch. Fix both together.

### Human Verification Required

These do not change the status. They are recorded for the end-of-phase checkpoint:

1. **12-08 race (backstop truth):** run two `wsx init --apply` processes against one repo, on both the holder and temporary paths. Expected: at most one manifest commit that init accepts, and one key write. A human is needed because only per-window injection tests exist.
2. **Unresolved judgment prohibitions (11 not violated):** confirm or reject the LLM verdicts in the Prohibitions table. In particular, grep the published docs (12-10) for personal paths and hosts.

### Gaps Summary

The gaps share one root, the guarantees around *which* branch init writes and *what state* it reports:

- **Branch safety (gap 1, and WR-05 next to it):** init must refuse protected or shared branches as the workspace branch, the same way the guard does.
- **Truthful merge state (gap 2, gap 4 / WR-01):** compute `integration_merged` honestly and rebuild the `next` chain so merge comes before apply and `keys_missing` names apply.
- **Clean undo (gap 3):** force-remove init's own index entry after a hook edit, and never let an undo error hide the `commit_failed` refusal.

Each needs a failing-control harness test. The current suite is green with all three defects present, which shows that no existing test covers these paths.

---

_Verified: 2026-12-19T03:21:00Z_
_Verifier: Claude (gsd-verifier)_
