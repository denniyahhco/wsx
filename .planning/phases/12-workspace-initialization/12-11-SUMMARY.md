---
phase: 12-workspace-initialization
plan: "11"
subsystem: evidence
tags: [init, evidence, read-only, git, gate]
requires:
  - phase: 12-10
    provides: "docs/init.md and the init.v1 contract the previews are read against"
  - phase: 12-09
    provides: "disposable end-to-end init flows; the two-candidate refusal this evidence no longer reproduces"
provides:
  - "scripts/workspace/init-evidence.sh: snapshot, preview (--json and human), snapshot, cmp for one real repository; workspace-only"
  - "INIT-04 evidence for gsd-core and gsd-pi: three preview runs, every snapshot verdict identical"
  - "Phase 12 gate record: check.sh all, check.sh deps and check-in-container.sh all exit 0"
affects: [phase-12-verification, phase-15]
actuals:
  tokens: 397260   # chars/4 over the added lines; about 99% is the recorded raw preview output (gsd-core's 3338-path JSON and stderr), the script and record are about 4000
  tasks: 2
  commits: 2
plan_head_before: e44d11d0d260ed28daf14f6f23c5d1ac7f17b675
plan_head_after: c94c3dd7d6b08d8cf219ff6cec7aeba2a1c26b16
tech-stack:
  added: []
  patterns:
    - "Read-only evidence snapshots store large per-worktree listings as size plus sha256 and compare the raw streams in a removed temp dir, so the committed record stays small without losing byte sensitivity"
key-files:
  created:
    - scripts/workspace/init-evidence.sh
    - .planning/phases/12-workspace-initialization/12-INIT04-EVIDENCE.md
    - .planning/phases/12-workspace-initialization/evidence/gsd-core/
    - .planning/phases/12-workspace-initialization/evidence/gsd-pi/
    - .planning/phases/12-workspace-initialization/evidence/gsd-pi-declared/
  modified: []
key-decisions:
  - "[auto] Snapshots store ls-files -s -z and status --porcelain=v2 --ignored --untracked-files=all -z per worktree as size and sha256, not raw: raw they total about 60 MB across six snapshots and list every ignored file name of the operator's checkouts; the script still diffs the raw streams before its verdict"
  - "[auto] gsd-pi's declared run uses the exact added paths the preview listed (--only scratch/README.md --only scripts/ci-mac.sh), not research's --only scratch, as the plan says to use what the preview lists now"
requirements-completed: [INIT-04]
coverage:
  - id: D1
    description: "gsd-core read-only preview with D-18's flags: exit 1, integration refs/remotes/upstream/next at db7e1eeb4, 3338 unclassified differences, next 'git merge upstream/next' (D-24), snapshot verdict identical across 5 worktrees"
    requirement: INIT-04
    verification:
      - kind: other
        ref: "cmp -s evidence/gsd-core/before.snapshot evidence/gsd-core/after.snapshot (equal); evidence/gsd-core/init-json.exit and init-human.exit = 1; jq .next = 'git merge upstream/next'"
        status: pass
    human_judgment: false
  - id: D2
    description: "gsd-pi read-only previews: undeclared exit 1 listing scratch/README.md and scripts/ci-mac.sh, declared exit 0 with both as only entries; snapshot verdicts identical"
    requirement: INIT-04
    verification:
      - kind: other
        ref: "bash -c 'for d in .planning/phases/12-workspace-initialization/evidence/*/; do test -s $d/before.snapshot && cmp -s $d/before.snapshot $d/after.snapshot || exit 1; done' (exit 0); grep -c '^Snapshot verdict: identical$' 12-INIT04-EVIDENCE.md (3)"
        status: pass
    human_judgment: false
  - id: D3
    description: "The snapshot detects writes and never writes itself: disposable-repo controls (update-ref, git add, git config) each give 'differs', a stale-stat index stays identical, and removing --no-optional-locks makes it differ"
    requirement: INIT-04
    verification:
      - kind: manual_procedural
        ref: "scratch control runs of init-evidence.sh with the wsx call replaced by a mutation (recorded in 12-INIT04-EVIDENCE.md, Procedure)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Evidence stays workspace-only: script under scripts/workspace/, record under .planning/, no real-workspace name in tests/"
    requirement: INIT-04
    verification:
      - kind: other
        ref: "git grep -l -e gsd-core-personal-workspace -e gsd-pi-personal-workspace -- tests (exit 1, no match; mutation control with a comment in tests/cli.rs prints the file)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Phase gate: scripts/check.sh all, scripts/check.sh deps and scripts/check-in-container.sh all exit 0 (1906 tests run, 1906 passed, 27 skipped, locally and in the pinned image)"
    verification:
      - kind: integration
        ref: "scripts/check.sh all"
        status: pass
      - kind: other
        ref: "scripts/check.sh deps"
        status: pass
      - kind: integration
        ref: "scripts/check-in-container.sh all"
        status: pass
    human_judgment: false
duration: 13min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 11: INIT-04 Real-Workspace Evidence Summary

**Read-only `wsx init` previews of gsd-core and gsd-pi, recorded with byte-identical before and after snapshots (refs, local config, every worktree's index and status, worktree list, locks), plus a green phase gate locally and in the pinned container**

## Performance

- **Duration:** 13 min
- **Started:** 2026-12-19T02:47:31Z
- **Completed:** 2026-12-19T03:00:14Z
- **Tasks:** 2
- **Files modified:** 35 (1 script, 1 record, 33 raw evidence files)

## Accomplishments

- gsd-core (`--workspace personal/workspace --base-remote upstream --base-ref next --push-remote origin`): exit 1, 3338 unclassified differences against `refs/remotes/upstream/next` at `db7e1eeb4`, next step `git merge upstream/next`; 5 worktrees snapshotted, verdict identical.
- gsd-pi: exit 1 undeclared (`scratch/README.md`, `scripts/ci-mac.sh` added against `origin/main` at `6a310619`), exit 0 with both declared `only`; verdicts identical.
- No run created `<common>/wsx/init` or any `*.lock`: the preview takes no lock.
- Phase gate: all three commands exit 0, 1906 tests passed (27 skipped) locally and in `mcr.microsoft.com/devcontainers/rust:2.1.7-1-trixie`.

## Task Commits

1. **Task 1: Record read-only previews of gsd-core and gsd-pi** - `f7d7c91` (docs)
2. **Task 2: Run the phase gate locally and in the pinned container** - `c94c3dd` (docs)

## Files Created/Modified

- `scripts/workspace/init-evidence.sh` - workspace-only evidence tool: snapshot, `wsx init --json` and `wsx init`, snapshot, `cmp`; refuses `--apply`
- `.planning/phases/12-workspace-initialization/12-INIT04-EVIDENCE.md` - the INIT-04 record and Phase gate table
- `.planning/phases/12-workspace-initialization/evidence/{gsd-core,gsd-pi,gsd-pi-declared}/` - run metadata, outputs, exit codes, snapshots, verdicts

## Decisions Made

- [auto] Per-worktree listings go into the snapshot as size and sha256 (about 60 MB raw, and they would publish ignored file names); the raw streams are still compared before the verdict.
- [auto] gsd-pi was declared with the exact paths its preview listed, not research's `--only scratch`.

## Deviations from Plan

**1. [Rule 2 - Missing Critical] Snapshot stores digests of the two large per-worktree listings**
- **Found during:** Task 1
- **Issue:** The plan's snapshot inlined `ls-files -s -z` and `status --ignored --untracked-files=all -z` per worktree; measured at 7.5 MB per gsd-core snapshot and 11 MB per gsd-pi snapshot, they would commit about 60 MB and every ignored file name of the operator's checkouts to a pushed branch (T-12-26).
- **Fix:** The snapshot holds each listing's size and sha256; the raw streams are written to a temp dir and `diff -r`'d before the verdict, then removed.
- **Files modified:** scripts/workspace/init-evidence.sh
- **Verification:** failing controls (ref, index and config writes each give `differs`; removing `--no-optional-locks` gives `differs` on a stale-stat index)
- **Committed in:** f7d7c91

---

**Total deviations:** 1 auto-fixed (1 missing critical)
**Impact on plan:** Byte sensitivity unchanged; the committed evidence is 1.7 MB instead of about 60 MB.

## Issues Encountered

- D-02's premise is stale: gsd-core now has one workspace candidate (`personal/workspace-backup` is gone), so `--workspace` was passed as D-18 records but did not disambiguate; recorded in the evidence. The two-candidate refusal stays covered by 12-09.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 12 plans are all executed; ready for phase verification.
- Operator decision (not blocking this plan): gsd-core's workspace must merge `upstream/next` (1262 commits behind) before `wsx init` can be ready there.

## Self-Check: PASSED

- FOUND: scripts/workspace/init-evidence.sh, 12-INIT04-EVIDENCE.md, evidence/gsd-core, evidence/gsd-pi, evidence/gsd-pi-declared
- FOUND: f7d7c91, c94c3dd (ancestors of HEAD)

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*
