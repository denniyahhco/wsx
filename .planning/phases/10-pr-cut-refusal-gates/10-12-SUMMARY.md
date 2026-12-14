---
phase: 10-pr-cut-refusal-gates
plan: 12
subsystem: docs
tags: [cut, docs, refusals, json-schema, doc-test, phase-gate]

requires:
  - phase: 10-pr-cut-refusal-gates
    provides: "10-01..10-11: shared entries, Gate A/B, the audit, re-cut and --force with backups, --allow-incomplete, check 1 and check 2, the cut.v2 schema"
provides:
  - "docs/cut.md documents every Phase 10 gate, flag, record line and limit"
  - "cut_doc_names_every_refusal_kind reads cut.v2 and lists all sixteen refusal kinds through Rust variants"
  - "The Phase 10 gate on the final tree: check.sh all, check.sh deps and check-in-container.sh each exit 0"
affects: [phase-10-verification, docs/cut.md, cut.v2 consumers]

actuals:
  tokens: 6043
  tasks: 3
  commits: 4
plan_head_before: 80c6c06699433ff5a1f11f12976124da25b2fe9b
plan_head_after: a2a7576e66380fefc30199fb77cde66d8003ed67

tech-stack:
  added: []
  patterns:
    - "The guide's refusal table carries one row per cut.v2 kind; the doc test fails if any kind lacks a backticked mention"

key-files:
  created: []
  modified:
    - docs/cut.md
    - src/cut/report.rs

key-decisions:
  - "docs/cut.md lists five --force reasons (no_record, commits_on_top, rewritten, other_source, malformed_record), taken from Existing::forcible in src/cut/mod.rs; the plan's 'four reasons' wording was not followed"
  - "The refusal table is ordered roughly by when cut checks each refusal, and the guide does not claim a strict order"
  - "The directory-rename case under check 2 is in Limits as reasoned behavior, the way 10-11 flagged it. No test covers it"

patterns-established:
  - "A docs plan's doc test gets its own test(NN-MM) RED commit before the docs commit, even when the plan has one commit"

requirements-completed: ["PRCUT-04", "PRCUT-05", "PRCUT-08", "PRCUT-09"]

coverage:
  - id: D1
    description: "The doc test reads docs/json/cut.v2.schema.json, lists all sixteen Refusal kinds, and finds each in docs/cut.md"
    requirement: "PRCUT-08"
    verification:
      - kind: unit
        ref: "src/cut/report.rs#cut::report::tests::cut_doc_names_every_refusal_kind"
        status: pass
      - kind: unit
        ref: "src/cut/report.rs#cut::report::tests::cut_doc_describes_upstream_configuration_under_its_shared_kind"
        status: pass
    human_judgment: false
  - id: D2
    description: "docs/cut.md explains shared declarations, re-cut and --force (backup ref and its deletion), --allow-incomplete, the reason/left-out/landed record lines and the check 1 and check 2 limits"
    requirement: "PRCUT-09"
    verification:
      - kind: other
        ref: "plan 10-12 Task 2 <verify> grep chain (exit 0)"
        status: pass
    human_judgment: true
    rationale: "The greps prove the required phrases and headings exist. Whether the prose is accurate and readable is a reader's judgment"
  - id: D3
    description: "Phase gate on the final tree a2a7576: scripts/check.sh all, scripts/check.sh deps, scripts/check-in-container.sh"
    verification:
      - kind: integration
        ref: "scripts/check.sh all (exit 0, 1809 passed, 27 skipped, last line '==> check.sh: all OK')"
        status: pass
      - kind: other
        ref: "scripts/check.sh deps (exit 0)"
        status: pass
      - kind: integration
        ref: "scripts/check-in-container.sh (exit 0, 1809 passed, 27 skipped)"
        status: pass
    human_judgment: false

duration: 40min
completed: 2026-12-14
status: complete
---

# Phase 10 Plan 12: Cut guide and phase gate Summary

**docs/cut.md now documents all sixteen cut.v2 refusal kinds, shared-path declarations, re-cut and `--force` with `refs/wsx/backup/<pr-branch>@<stamp>` backups, `--allow-incomplete`, and the new record lines. The doc test checks the guide against cut.v2, and the phase gate is green on the host and in the pinned container.**

## Performance

- **Duration:** 40 min
- **Started:** 2026-12-13T23:51:24Z
- **Completed:** 2026-12-14T00:31:45Z
- **Tasks:** 3
- **Files modified:** 2

Working tree (recorded before the first commit): `git rev-parse --show-toplevel` = `/var/home/denniyahh/Github/wsx/.worktrees/phase-10`, `git rev-parse --abbrev-ref HEAD` = `feature/phase-10`.

## Accomplishments

- `CUT_SCHEMA` reads `docs/json/cut.v2.schema.json`. `cut_doc_names_every_refusal_kind` builds one value of every `Refusal` variant. Its 16 kinds equal the schema enum, and each kind appears backticked in docs/cut.md.
- The refusal table in docs/cut.md has 16 kind rows, up from 9. Each new row quotes the message from report.rs and says how to get past the refusal. Where no flag overrides a refusal, the row says so. `pr_branch_exists` lists all seven `existing` reasons and `--force`. `pr_branch_blocked` says upstream configuration blocks only a cut that creates the branch.
- docs/cut.md has the current usage line (`--allow-incomplete <reason>`, `--force`) and the cut.v2 schema link. Its intro now says only a first cut refuses on upstream config, which resolves 10-06's note on line 6. It has a "What it does" list of all 11 steps in `run()` order and three new sections: "Declaring shared paths", "Re-cutting and --force" and "Leaving commits out with --allow-incomplete".
- The record section adds the `reason`, `left-out` and `landed` lines in `encode`'s order. Limits drops the advice to use a new branch name. It adds check 2's 50% rename-similarity threshold, the directory-rename case 10-11 flagged, and the lack of rename detection in check 1's trial picks.

## Task Commits

1. **Task 1 RED: pin every cut.v2 refusal kind**: `689a00f` (test)
2. **Task 1: list the Phase 10 refusal kinds against cut.v2**: `c80c2fc` (docs)
3. **Task 2: document the Phase 10 cut gates and flags**: `4c6a2e1` (docs)
4. **Task 3 (fix found during the gate): place Gate A after naming and rewrap**: `a2a7576` (docs)

**Plan metadata:** recorded in the final `docs(10-12)` commit.

## TDD Gate Compliance

**RED (Task 1):** target `cut::report::tests::cut_doc_names_every_refusal_kind`. The record is `.gsd/tdd-evidence/10-12/red.json` (gitignored), and the report is `target/nextest/default/junit.xml`. `gsd_run check tdd-red-evidence .gsd/tdd-evidence/10-12/red.json --raw --pick verdict` printed **RED_EVIDENCE_OK**. Nextest exited 100. Failing output:

```text
thread 'cut::report::tests::cut_doc_names_every_refusal_kind' panicked at src/cut/report.rs:741:9:
assertion `left == right` failed: docs/cut.md is missing refusal kinds
  left: ["incomplete_cut", "personal_path_leak", "pr_branch_checked_out", "unauthorized_path", "unclassified_path", "unexplained_path", "unknown_record_version"]
 right: []
```

Semantic assessment: the target compiled and ran. Its schema-equality assertion passed, so the 16 variant kinds equal the cut.v2 enum. The test then failed on the planned doc assertion, naming exactly the seven kinds docs/cut.md lacked. This is not a build, load or fixture fault.

**GREEN (Task 1, `c80c2fc`):** both tests in the `<verify>` loop passed, one per command (`1 test run: 1 passed, 1835 skipped` each). The tracer gate ran in interactive mode with `end-of-phase` and an automated-only `<verify>`. It re-ran the verify, which exited 0, and continued with no checkpoint.

The GREEN commit is `docs(10-12)`, not `feat`/`fix`, because the change is to documentation and the plan names that subject. The gate scanner in tdd.md looks for `feat|fix` and will find none for 10-12. This is expected for a docs plan, not a skipped GREEN.

## Verify gate results

- Task 1 `<verify>` 1, the two doc tests one per command: exit 0.
- Task 1 `<verify>` 2: 16 kind rows (baseline 9) and 1 cut.v2 link (baseline 0). Exit 0.
- Task 2 `<verify>` 1, the grep chain: exit 0. `different output branch name` 0 (baseline 1). `git update-ref -d refs/wsx/backup/` ≥1. `shared <path>` ≥1. `--allow-incomplete` ≥2. `--force` ≥2. Exactly one `## Declaring shared paths`.
- Task 2 `<verify>` 2, the doc tests: exit 0.
- Task 3. Final run on `a2a7576`, the tree this SUMMARY describes:
  - `scripts/check.sh all`: **exit 0**. `1809 tests run: 1809 passed, 27 skipped`. Last line `==> check.sh: all OK`. Log `target/gsd/10-12-all.log`.
  - `scripts/check.sh deps`: **exit 0**. `advisories ok, bans ok, licenses ok, sources ok`, then `==> check.sh: deps OK`. Log `target/gsd/10-12-deps.log`.
  - `scripts/check-in-container.sh`: **exit 0**. Image `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie`. `1809 tests run: 1809 passed, 27 skipped`. Last line `==> check.sh: all OK`. Log `target/gsd/10-12-container.log`.
  - Before `a2a7576`, the same three gates also exited 0 on `4c6a2e1`. The first `deps` run exited 1 because of a tool version mismatch, covered under Deviations.

## Files Created/Modified

- `docs/cut.md`: the user guide for every Phase 10 gate, flag, record line and limit. Its refusal table has 16 rows.
- `src/cut/report.rs`: `CUT_SCHEMA` points at cut.v2, and the doc test lists all 16 variants.

## Decisions Made

- I documented five `--force` reasons rather than the plan's "four". The plan says to take behavior from the code, and `Existing::forcible` has five.
- `wsx init` and `wsx migrate` are not Rust commands yet. The guide states D-11's contract, that they write no `shared` entries, as a rule.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The pinned cargo-deny was missing from this worktree's `.tools/bin`**
- **Found during:** Task 3 (`scripts/check.sh deps`)
- **Issue:** `check.sh deps` exited 1 with `cargo-deny run as 'cargo deny' reports 'cargo-deny 0.22.3', expected 0.20.2`. The worktree's `.tools/bin` had only cargo-nextest, so cargo found a newer global cargo-deny. This was a tooling mismatch, not a policy finding.
- **Fix:** I copied the main checkout's existing `/var/home/denniyahh/Github/wsx/.tools/bin/cargo-deny` into this worktree's gitignored `.tools/bin`, after confirming it reports `cargo-deny 0.20.2`, which matches `CARGO_DENY_VERSION`. There was no download or install.
- **Files modified:** none tracked. `.tools/` is gitignored.
- **Verification:** `check.sh deps` exited 0 before and after `a2a7576`.

**2. [Rule 1 - Bug] Gate A was described as running "before anything else"**
- **Found during:** a proofread after Task 2, before the final gate
- **Issue:** step 2 of "What it does" said Gate A runs before anything else. In fact the PR-name checks run first, and Gate A runs before the leftover sweep and the fetch. Two lines were also past the guide's width.
- **Fix:** corrected the wording and rewrapped the two lines.
- **Files modified:** docs/cut.md
- **Verification:** the doc tests passed, and all three gates re-ran on the final tree and exited 0.
- **Committed in:** `a2a7576`

**3. [Process] Task 1 has a separate RED commit.** The plan named one `docs(10-12)` commit. With TDD mode on, the failing doc test went in first as `test(10-12)` (`689a00f`), then the docs commit.

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug) and 1 process split.
**Impact on plan:** no change in scope. None of the three touched production code.

## Issues Encountered

None beyond the deviations above. No manual corrections were made to GSD output.

## Doc follow-ups from earlier plans

- 10-06 (line 6 should say upstream config blocks only a first cut): done, in the intro, the `pr_branch_blocked` row and the re-cut section.
- 10-10 (old usage line): done.
- 10-11 (`unexplained_path` undocumented, and the directory-rename case): done, in the table row and Limits. The directory-rename case is still reasoned, not measured. No test makes Git place an added file under a directory the base renamed.
- Nothing left over.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- All 12 plans of phase 10 have summaries. The phase is ready for verification and code review.
- To avoid a repeat of deviation 1, the phase-worktree setup could copy the pinned cargo-deny along with cargo-nextest. This is an operator choice. I filed no issue.

---
*Phase: 10-pr-cut-refusal-gates*
*Completed: 2026-12-14*

## Self-Check: PASSED

- FOUND docs/cut.md, src/cut/report.rs
- FOUND commits 689a00f, c80c2fc, 4c6a2e1, a2a7576 (ancestors of HEAD)
- docs/json/cut.v1.schema.json and cut.v2.schema.json unchanged since 80c6c06, as the plan's prohibition requires
