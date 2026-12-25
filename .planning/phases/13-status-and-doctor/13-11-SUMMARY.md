---
phase: 13-status-and-doctor
plan: "11"
subsystem: docs
tags: [status, doctor, documentation, json-schema, exit-codes, phase-gate, tdd]
requires:
  - phase: 13-status-and-doctor
    provides: wsx status with cuts, merged and landed state (13-06, 13-08); wsx doctor with every diagnosis (13-09, 13-10); one minimum-version table (13-07)
provides:
  - docs/status.md, the user document for both commands
  - contract::status_document_names_every_schema_value, which ties the document to both schemas
  - status and doctor in docs/json/README.md, docs/exit-codes.md and README.md
  - 13-VALIDATION.md with a result for every row
affects: [status, doctor, docs]
actuals:
  tokens: 15220
  tasks: 3
  commits: 4
commits: 4
plan_head_before: 4a3127521a03b727fc3c9b9b594f3ed12d860d5f
plan_head_after: 87ca02d4ecb2981c2da1c0960c46f6a900bb77dd
tech-stack:
  added: []
  patterns: [A document held to a schema by collecting every field and value name from it]
key-files:
  created:
    - docs/status.md
  modified:
    - docs/json/README.md
    - docs/exit-codes.md
    - docs/guard.md
    - docs/worktree.md
    - docs/cut.md
    - README.md
    - tests/harness/contract.rs
    - .planning/phases/13-status-and-doctor/13-VALIDATION.md
key-decisions:
  - "[auto] The document test collects names from both schemas into one set, because doctor's divergence kinds are explained once, in the status part."
  - "[auto] The doctor exception for base_ref_missing is a paragraph below the kind table in docs/exit-codes.md, because a test reads that table's class cell as a class name."
requirements-completed: [STAT-01, STAT-02]
coverage:
  - id: D1
    description: docs/status.md names every field and value of status.v1 and doctor.v1, and a value added to or dropped from a schema fails the suite
    requirement: STAT-01
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#status_document_names_every_schema_value"
        status: pass
    human_judgment: false
  - id: D2
    description: The JSON and exit-code documents list both commands with their stream and exit rules
    requirement: STAT-02
    verification:
      - kind: other
        ref: "the grep command of 13-11-PLAN.md Task 1"
        status: pass
      - kind: unit
        ref: "src/exit.rs#exit_codes_doc_lists_every_class_and_kind"
        status: pass
    human_judgment: false
  - id: D3
    description: The document explains the fields, reasons, fixes and limits correctly and readably
    requirement: STAT-01
    verification: []
    human_judgment: true
    rationale: The test checks that each name is present, not that its explanation is right or clear
  - id: D4
    description: The full suite passes on the host and in the pinned container
    requirement: STAT-02
    verification:
      - kind: other
        ref: "scripts/check.sh all"
        status: pass
      - kind: other
        ref: "scripts/check.sh deps"
        status: pass
      - kind: other
        ref: "scripts/check-in-container.sh"
        status: pass
    human_judgment: false
  - id: D5
    description: On a real Git older than 2.55 doctor exits 1 with two requirements and four skipped checks, and status exits 6
    requirement: STAT-02
    verification:
      - kind: manual_procedural
        ref: "wsx doctor and wsx status with Git 2.53.0, then 2.47.3, first on PATH"
        status: pass
    human_judgment: false
duration: 20min
completed: 2026-12-25
status: complete
---

# Phase 13 Plan 11: Documentation and phase gate Summary

**`docs/status.md` explains every line, field, reason and fix of `wsx status` and `wsx doctor`, a test fails when either schema has a name it lacks, and the whole phase passes on the host and in the pinned container.**

## Performance

- **Duration:** 20 min, most of it two host suites and one container suite
- **Started:** 2026-12-25T06:16Z
- **Completed:** 2026-12-25T06:36Z
- **Tasks:** 3
- **Files modified:** 9

## Accomplishments

- One page covers both commands, including that status does not list a branch no worktree holds, even one `wsx new` made.
- `docs/json/README.md` says status prints its whole report on stdout. `docs/exit-codes.md` says status exits 0 with divergence and doctor exits 1 for a problem, a skipped check or a missing base ref.
- README says every command refuses an older Git except doctor, which reports it.
- The manual check on a real older Git is done, with two versions that were already on this machine.

## Task Commits

1. **Task 1: both commands in the contract documents** - `170845c` (docs)
2. **Task 2, RED: the document test** - `f4fa42f` (test)
3. **Task 2, GREEN: docs/status.md and its links** - `1639dff` (docs)
4. **Task 3: the gate in 13-VALIDATION.md** - `87ca02d` (docs)

## TDD evidence

| Record under `.gsd/tdd-evidence/13-11/` | Why it failed |
|---|---|
| `red-status_document_names_every_schema_value.json` | `docs/status.md` did not exist, so the assertion listed every name of both schemas. The check that the schemas still hold the known values passed before it. Verdict `RED_EVIDENCE_OK`. |

GREEN is a `docs` commit, as the plan names it, because it changes no code.

| Control | Result |
|---|---|
| In the test: each name cut in turn from a copy of the document | exactly that name is reported |
| `a_new_reason` added to `not_judged` in status.v1, then restored | exit 100, `["a_new_reason"]` not named in the document |
| `timed_out` dropped from status.v1, then restored | exit 100, `["timed_out"]` in neither schema |

## Phase gate

All on `1639dfff6d5fcdf44131337ad51a99dcbefcc9a7`. The commits after it change planning files only.

| Command | Exit | Result |
|---|---|---|
| `scripts/check.sh all` | 0 | 2050 passed, 27 skipped |
| `scripts/check.sh deps` | 0 | advisories, bans, licenses and sources ok |
| `scripts/check-in-container.sh` | 0 | 2050 passed, 27 skipped, image `rust:2.1.7-1-trixie` |
| the flag check on 13-VALIDATION.md | 0 | both flags true, no pending row |

- Each of the 46 tests named in 13-VALIDATION.md has a PASS line in both logs.
- `Cargo.toml` and `Cargo.lock` are unchanged since `33c69bf`, before the phase's first code commit.
- Task 1's tree also passed `scripts/check.sh all`: exit 0, 2049 passed, 27 skipped.

### This repository, against git

`wsx status --json` exited 0, `wsx check --json` 1 and `wsx doctor --json` 1.

| Reported | git's own answer |
|---|---|
| `workspace/denniyahh` at `1639dff` | `git rev-parse refs/heads/workspace/denniyahh`: equal |
| `refs/remotes/origin/develop` at `f882f01` | `git rev-parse` of that ref: equal |
| 1777 ahead, 0 behind | `git rev-list --left-right --count`: `1777 0` |
| one worktree, not recorded, no cuts | `git worktree list`: one; no ref under `refs/wsx` |
| neither shallow nor grafted | `--is-shallow-repository`: false |
| registration `exact` | the four `hook.wsx-*` records in `.git/config` |

Status output, with the 39 objects of `problems` left out:

```json
{"command":"status","schema_version":1,"configured":true,
 "workspace":{"branch":"workspace/denniyahh","tip":"1639dfff6d5fcdf44131337ad51a99dcbefcc9a7"},
 "integration":{"branch":"develop","ref":"refs/remotes/origin/develop","tip":"f882f011e16ceccbf37d15f32ba44478f5c933bc"},
 "staleness":{"applies":true,"reason":null,"ref_moved_at":1798156285,"ref_moved_age_seconds":23983,"ref_moved_reason":null,"fetched_at":1798156285,"fetched_age_seconds":23983,"fetched_reason":null},
 "hooks":{"path":"~/.config/git/hooks","checked":false,"reason":"it is an absolute path, outside the commits wsx reads"},
 "base_remote":"origin","push_remote":"origin","ahead":1777,"behind":0,"history":{"shallow":false,"grafted":false},
 "worktrees":[{"path":"<this checkout>","main":true,"branch":"workspace/denniyahh","tip":"1639dfff6d5fcdf44131337ad51a99dcbefcc9a7","locked":false,"prunable":false,"missing":false,"recorded":false,"merged":null,"landed":null,"not_judged":"unrecorded","cuts":[],"cut_from":null}],
 "cuts":[]}
```

Doctor output, with the same 39 left out:

```json
{"command":"doctor","schema_version":1,"configured":true,"git":{"version":"2.56.1"},"registration":"exact",
 "hooks":{"path":"~/.config/git/hooks","checked":false,"reason":"it is an absolute path, outside the commits wsx reads"},
 "skipped":[]}
```

The 39 problems are 30 `undeclared_modified` and 9 `undeclared_added`, equal objects in all three commands. They are this milestone's own work that is not on `develop` yet, so nothing here is surprising.

### The manual check on a real older Git

Both were already on this machine; nothing was downloaded or installed.

| Git | Where | `wsx doctor` | `wsx status` |
|---|---|---|---|
| 2.53.0 | a Git another tool keeps in the user cache | exit 1, 2.55 and 2.54 requirements, four checks skipped | exit 6 |
| 2.47.3 | Debian's `/usr/bin/git` in the pinned image | the same | exit 6 |

## Where the example lines come from

Every example in `docs/status.md` is copied from one run of the built binary with Git 2.56.1 (the older-Git one with 2.53.0) in a scratch repository, mounted at `/tmp` so that no real path appears. In outline:

1. `develop` pushed to a bare `origin.git`; `workspace/dev` made from it with `notes/plan.md`; `wsx init --workspace workspace/dev --base-ref develop --push-remote origin --only notes --apply`.
2. `wsx install-hooks`, `wsx doctor` (exit 0, the healthy line), `wsx install-hooks --uninstall`.
3. `wsx new --no-sync` for `feature/login` and `feature/search`, one commit each. `wsx cut` and `wsx land` for login; `wsx cut review/search` for search, then one more commit.
4. The login PR branch squash-merged on `origin`, then `wsx sync`.
5. `feature/export` made, cut and its worktree removed. `feature/idle` made and its worktree removed: status shows it nowhere. A `spike` worktree made by hand, and an undeclared edit of `README.md`.
6. `wsx status` (exit 0) and `wsx doctor` (exit 1): the two main examples. `wsx doctor` with 2.53.0 first on PATH (exit 1).
7. `refs/remotes/origin/develop` deleted: `wsx doctor` (exit 1), the skipped-check example.
8. A worktree on the PR branch, a detached one, `spike` locked, two directories removed: `wsx status` (exit 0), the later-report example.
9. A depth-1 clone: `wsx status` (exit 0), the shallow line.
10. `review/search` deleted: `wsx status`, the cuts at the end. A record pointing at a commit: `wsx status` exits 5 `cut_record_invalid`.

## Decisions Made

- [auto] One set of names for both schemas, because doctor's divergence kinds are explained once.
- [auto] The doctor exception is a paragraph below the kind table. `tests/harness/init.rs` reads the table's class cell as a class name.

## Deviations from Plan

**1. The container gate ran on this host.** The operator's command guard sends it to another machine through `mac-run`. That machine's name did not resolve, twice, so it ran here with `AGENTS_LOCAL_HEAVY=1`, the way out the guard itself names for this case.

**2. Two additions to `docs/exit-codes.md`:** class 5 names status's unreadable cut record, and the introduction links to `docs/status.md`.

**3. 13-VALIDATION.md has more than its status column changed:** the File Exists column, the runtime, the sentence on W0 tests and the manual row said things that were no longer true. `status: draft` and `Approval: pending` are left for the phase's verification.

**Total deviations:** 3, none changing behaviour.
**Impact on plan:** None on scope. No shipped code changed.

## Issues Encountered

- 13-10 found that the model's own message prints `git fetch '--upload-pack=...'` for a remote named like an option. It is still there, in check and in doctor's `detail`, and is not filed as an issue.

## Not verified

- **The meaning of each entry in the document.** The test proves that each name is there. The text was checked by hand against the code and the runs above.
- **A real Git 2.54, or one with a vendor suffix.** The automated tests cover both with a stand-in.
- **The grafted marker** was not run by hand; `contract::status_marks_shallow_and_grafted_history` covers it. That `merged` and `landed` ignore grafts in status is from reading the code, with a unit test of the ancestry read alone.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Every plan of the phase has a summary. The phase is ready for verification and code review.

## Self-Check: PASSED

- `docs/status.md`, 13-VALIDATION.md and the RED record exist.
- `170845c`, `f4fa42f`, `1639dff` and `87ca02d` are ancestors of HEAD.
- The three gates exited 0 on `1639dff`, and the flag check exited 0.
