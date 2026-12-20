---
phase: 12-workspace-initialization
plan: "18"
subsystem: init
tags: [rust, init, presets, if02, source-scan, proc-macro2, tdd]

requires:
  - phase: 12-workspace-initialization
    provides: "the presets module and --preset agents (12-05), the IF-02 source scan (Phase 5)"
provides:
  - "--preset agents proposes .claude and .codex when the workspace adds them and the integration branch lacks them (D-30)"
  - "the IF-02 source scan's one allowance: b\".claude\" and b\".codex\" as direct elements of the top-level AGENTS constant in init/presets.rs"
  - "IF-02 reworded to forbid contents and settings, with the preset's names as path data"
affects: [phase-12-verification, if02, agent-hooks-amendment]

actuals:
  tokens: 4873
  tasks: 2
  commits: 4
plan_head_before: 7e541c23916688011f135071f0689480e99702dd
plan_head_after: dfd93f52d56063ee67c684e85aa53095a3a46304

tech-stack:
  added: []
  patterns:
    - "A source-scan allowance is matched by file, top-level constant, element position and exact source text, never by decoded value"

key-files:
  created: []
  modified:
    - src/init/presets.rs
    - tests/if02_scan.rs
    - tests/harness/init.rs
    - docs/init.md
    - .planning/REQUIREMENTS.md

key-decisions:
  - "[auto] The allowance applies only to a top-level const AGENTS in init/presets.rs, not one nested in a module; stricter than the plan's wording, pinned by a seventh control (allowance-nested)"
  - "[auto] Task 2 went in as two docs(12-18) commits, REQUIREMENTS.md apart from docs/init.md, so the PR cut can drop the planning file and still replay the shipped doc"
  - "[auto] Added unit test init::presets::tests::agents_list_is_in_byte_order to pin the must-have that AGENTS is in byte order; the [_; 14] type already pins its length"

patterns-established:
  - "Allowance by source text: an allowed literal must be one whole comma-separated element written exactly as listed, so escapes, concat!, longer values and other places stay findings"

requirements-completed: [INIT-02]

coverage:
  - id: D1
    description: "--preset agents proposes only .claude, only .codex, only AGENTS.md and leaves .claude-notes/x.md unclassified; with .claude on the integration branch it proposes only .codex, only AGENTS.md"
    requirement: INIT-02
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::agents_preset_proposes_agent_directories"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::preset_proposes_only_absent_names"
        status: pass
    human_judgment: false
  - id: D2
    description: "The IF-02 scan allows b\".claude\" and b\".codex\" only as direct elements of the top-level AGENTS constant in init/presets.rs; seven planted controls are each exactly one finding; the real src/ is clean"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "tests/if02_scan.rs#agents_preset_allowance_is_narrow"
        status: pass
      - kind: unit
        ref: "tests/if02_scan.rs#real_tree_reads_no_agent_file"
        status: pass
      - kind: unit
        ref: "tests/if02_scan.rs#each_forbidden_name_trips_the_scan"
        status: pass
    human_judgment: false
  - id: D3
    description: "AGENTS holds 14 names in byte order, and docs/init.md publishes the same list"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/presets.rs#init::presets::tests::agents_list_is_in_byte_order"
        status: pass
    human_judgment: true
    rationale: "No test compares docs/init.md's list to the constant; equality was checked by reading both at authoring time"
  - id: D4
    description: "IF-02 in REQUIREMENTS.md forbids reading contents and settings, names the agents preset's list as path data and the scan's one allowance; the 2026-11-15 amendment is untouched"
    requirement: INIT-02
    verification:
      - kind: other
        ref: "grep -c 'agents preset' .planning/REQUIREMENTS.md (1); grep -c '2026-11-15' .planning/REQUIREMENTS.md (3)"
        status: pass
    human_judgment: true
    rationale: "Requirement wording is judged by the operator against D-30"

duration: 24min
completed: 2026-12-20
status: complete
---

# Phase 12 Plan 18: Agent Directories in the Agents Preset Summary

**`--preset agents` now proposes `.claude` and `.codex` (D-30). IF-02's source scan gains its one allowance: those two exact byte-string literals as direct elements of the top-level `AGENTS` constant in `init/presets.rs`. Seven planted controls stay findings, and IF-02 is reworded to forbid contents and settings rather than names.**

## Performance

- **Duration:** 24 min
- **Started:** 2026-12-20T05:12:20Z
- **Completed:** 2026-12-20T05:36:27Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments

- `AGENTS` is `[&[u8]; 14]` in byte order with `b".claude"` and `b".codex"` as plain literals. The module doc cites D-30 in place of D-22.
- The scan marks a literal allowed only when all four hold: the file is `init/presets.rs`, the literal sits in the bracket group after a top-level `const AGENTS ... =`, it is a whole comma-separated element, and its source text is exactly `b".claude"` or `b".codex"`. `file_findings` skips allowed pieces only.
- The harness test runs the full preview path. It covers the proposal, the `.claude-notes` adjacency case, and the D-07 shared-name control after `origin/develop` gains `.claude/commands/x.md`.
- IF-02 and docs/init.md now describe the names as path data. The docs paragraph explaining their absence is replaced.

## Task Commits

1. **Task 1 RED:** `508693f` test(12-18): add failing tests for the agent directories preset
2. **Task 1 GREEN:** `8db79bc` feat(12-18): propose .claude and .codex in the agents preset
3. **Task 2:** `a0bb512` docs(12-18): reword IF-02 to forbid contents, not preset names
4. **Task 2:** `dfd93f5` docs(12-18): publish .claude and .codex in the agents preset list

## TDD Evidence

- **RED, harness:** `scripts/check.sh test -E 'test(=init::agents_preset_proposes_agent_directories)'` exited 100. The proposal was `"only AGENTS.md\n"`, not `"only .claude\nonly .codex\nonly AGENTS.md\n"` (tests/harness/init.rs:1032). The record `.gsd/tdd-evidence/12-18/t1a-red.json` classified `RED_EVIDENCE_OK` (`target_test_failed`, JUnit). Semantic assessment: a valid RED. The preview ran and returned exit 1 as asserted, then failed on the planned proposal assertion. There was no build, fixture or setup fault.
- **RED, scan:** `scripts/check.sh test -E 'test(=agents_preset_allowance_is_narrow)'` exited 100. The allowed constant produced two findings, `b".claude"` and `b".codex"`, at tests/if02_scan.rs:917. `t1b-red.json` classified `RED_EVIDENCE_OK`. Semantic assessment: a valid RED. The test failed on its first planned assertion, with no allowance in place yet.
- **GREEN:** after `8db79bc`, each verify command passed when run separately: `init::agents_preset_proposes_agent_directories`, `agents_preset_allowance_is_narrow`, `real_tree_reads_no_agent_file`, `each_forbidden_name_trips_the_scan`, `init::preset_proposes_only_absent_names`, and the new `init::presets::tests::agents_list_is_in_byte_order`. Every command exited 0 with 1 test run.
- **Planted controls (each exactly one finding, naming `init/<file>: literal <source>`):** `OTHER` const holding `b".claude"` in presets.rs; a function using `b".codex"` in presets.rs; `AGENTS` in `init/other.rs`; `AGENTS` nested in `mod nested` in presets.rs; `b"\x2eclaude"` inside `AGENTS`; `b".claude/settings.json"` inside `AGENTS`; `concat!(".cla", "ude").as_bytes()` inside `AGENTS`.
- **Mutation controls (each reverted, file byte-identical afterwards):**
  - M1 renamed the allowance's file, and `real_tree_reads_no_agent_file` failed with two findings.
  - M2 passed the allowance into nested groups, and `agents_preset_allowance_is_narrow` failed.
  - M3 matched by substring instead of exact source, and the same test failed.
  - M4 allowed every literal element of `AGENTS`, and the test failed on `allowance-escaped`.
- **Gate compliance:** `8db79bc` feat descends from `508693f` test. No violations.

## Files Created/Modified

- `src/init/presets.rs`: the two names, the D-30 module doc, and the byte-order unit test
- `tests/if02_scan.rs`: `Allowance`/`ALLOWANCE`, `Piece.allowed`, `allowed_group`, `collect_elements`, `push_piece`, the module doc, and `agents_preset_allowance_is_narrow`
- `tests/harness/init.rs`: `init::agents_preset_proposes_agent_directories`
- `.planning/REQUIREMENTS.md`: IF-02 reworded. The amendment and the traceability row are unchanged.
- `docs/init.md`: the agents list and the replacement paragraph

## Decisions Made

- The allowance is restricted to a top-level `const AGENTS`. A nested one is a finding, and the seventh control pins this. [auto] This is stricter than the plan required and is reversible.
- Task 2 went in as two docs commits, so the PR cut can strip the planning file and still replay docs/init.md. [auto]
- A byte-order unit test pins the must-have "14 names in byte order". [auto]

## Deviations from Plan

### Auto-added

**1. [Rule 2 - Missing Critical] Seventh scan control and byte-order unit test**
- **Found during:** Task 1
- **Issue:** The plan's six controls do not cover an `AGENTS` constant nested in a module of presets.rs, and no test pinned the list's byte order.
- **Fix:** Added control `allowance-nested` and `init::presets::tests::agents_list_is_in_byte_order`.
- **Files modified:** tests/if02_scan.rs, src/init/presets.rs
- **Verification:** both pass. Mutation M2 shows the nested control is load-bearing.
- **Committed in:** 508693f, 8db79bc

**2. [Rule 3 - Blocking] concat! control written as `concat!(".cla", "ude").as_bytes()`**
- **Found during:** Task 1
- **Issue:** The plan writes the control as `concat!(".cla", "ude")`. A `&str` element in a `&[u8]` array would not compile in real code, so a `concat!` element as written would never appear there.
- **Fix:** The element is `concat!(".cla", "ude").as_bytes()`. The scan only tokenises, so the finding is the same `concat!` value.
- **Committed in:** 508693f

---

**Total deviations:** 2 (1 missing-critical addition, 1 fixture spelling). **Impact:** stricter controls only, with no scope change.

## Issues Encountered

None.

## Known Stubs

None.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

- D-30 is implemented. The 2026-11-15 agent-hook amendment still has no allowance and remains pending on its own scope.
- `scripts/check.sh all` exited 0 on the tree committed as `dfd93f5`: 1934 tests passed, 27 skipped.

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-20*

## Self-Check: PASSED

- FOUND: src/init/presets.rs, tests/if02_scan.rs, tests/harness/init.rs, docs/init.md, .planning/REQUIREMENTS.md
- FOUND commits: 508693f, 8db79bc, a0bb512, dfd93f5
- Acceptance: `AGENTS: [&[u8]; 14]` count 1; `There is no allowlist` count 0; `D-30` in presets.rs 3; `agents preset` in REQUIREMENTS.md 1; `on purpose` in docs/init.md 0; `2026-11-15` in REQUIREMENTS.md 3
