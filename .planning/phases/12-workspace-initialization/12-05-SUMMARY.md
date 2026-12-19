---
phase: 12-workspace-initialization
plan: "05"
subsystem: init
tags: [rust, init, manifest, cli, tdd]
requires:
  - phase: 12-02
    provides: "init preview with next-command rendering and the unmerged-integration guidance"
  - phase: 12-03
    provides: "propose::judge with shared_entry, redundant, overlap and the D-05 property"
provides:
  - "src/init/presets.rs: Preset {Agents, Gsd} (name, parse), PRESETS, the twelve-name AGENTS list, expand over added top-level names with one integration lookup"
  - "--preset NAME (repeatable; agents, gsd), joined to the --only declarations before propose::build"
  - "propose::from_manifest, Proposal.refused, InvalidKind::Unparsable (unparsable)"
  - "--manifest FILE, exclusive with --only, --modified and --preset; Request.presets, Request.manifest, Report.manifest_file"
affects: [12-10, 12-11, init, docs/init.md]
actuals:
  tokens: 9277
  tasks: 2
  commits: 4
plan_head_before: 5f7ae59c11704ab06e3dd22ebf6d35551087422e
plan_head_after: 1070bd0bf902ce230ddc565b4b97cb40c9aac800
tech-stack:
  added: []
  patterns:
    - "Presets read tree names only: first components of Added changes from the diff, one NUL-framed lookup_paths on the integration tip, no blob read"
    - "An edited manifest is parsed line by line for reporting and as a whole for readiness"
key-files:
  created:
    - src/init/presets.rs
  modified:
    - src/init/mod.rs
    - src/init/propose.rs
    - src/init/report.rs
    - src/cli/commands.rs
    - src/cli/mod.rs
    - tests/cli.rs
    - tests/harness/init.rs
key-decisions:
  - "[auto] Request gains presets: Vec<Preset> beside the planned manifest field, so run_init's validated presets reach init::run; Report gains manifest_file for the human report"
  - "[auto] With --manifest and an unmerged integration branch, next is still the plain git merge (D-24); only the init command is dropped"
  - "[auto] With --manifest, the human report lists each unclassified path as the manifest line to add (only or modified plus encode_path), so a path starting with - gets a line too"
  - "[auto] unparsable entries follow the per-entry kinds and precede too_large and round_trip; a refused line suppresses the round_trip the whole-file parse would add"
  - "[auto] The --manifest file is read only after the exclusivity check passes, and presets::expand skips the lookup when no added name matches"
patterns-established:
  - "Guard tests that pass on a stub are proved by a recorded temporary mutation"
requirements-completed: [INIT-02]
coverage:
  - id: D1
    description: "D-09, D-07: the agents and gsd presets propose only absent top-level names the workspace adds under, sorted by bytes, with one integration lookup"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/presets.rs#init::presets::tests::presets_skip_names_on_integration"
        status: pass
      - kind: unit
        ref: "src/init/presets.rs#init::presets::tests::presets_match_top_level_names_only"
        status: pass
      - kind: integration
        ref: "tests/harness/init.rs#init::preset_proposes_only_absent_names"
        status: pass
    human_judgment: false
  - id: D2
    description: "D-21: --preset is repeatable, a repeated or unknown name is exit 2 listing agents and gsd, and next repeats --preset values in argv order"
    requirement: INIT-02
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::preset_proposes_only_absent_names"
        status: pass
    human_judgment: false
  - id: D3
    description: "D-22, IF-02: presets hold neither forbidden agent directory, read no file contents, and the source scan stays green"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "tests/if02_scan.rs#real_tree_reads_no_agent_file"
        status: pass
    human_judgment: false
  - id: D4
    description: "D-10, D-11: from_manifest judges each line alone, refuses shared lines, reports every bad line with its number, and keeps the file bytes verbatim"
    requirement: INIT-02
    verification:
      - kind: unit
        ref: "src/init/propose.rs#init::propose::tests::manifest_file_lines_are_judged_one_by_one"
        status: pass
    human_judgment: false
  - id: D5
    description: "An edited proposal round-trips to ready through --manifest, a -notes path is classified only, and a short file names no next command but the lines to add"
    requirement: INIT-02
    verification:
      - kind: integration
        ref: "tests/harness/init.rs#init::edited_manifest_round_trips_to_ready"
        status: pass
    human_judgment: false
  - id: D6
    description: "--manifest with --only, --modified or --preset, and an unreadable file, are usage errors (exit 2) before any repository read"
    requirement: INIT-02
    verification:
      - kind: integration
        ref: "tests/cli.rs#init_manifest_excludes_declaration_flags"
        status: pass
    human_judgment: false
duration: 17min
completed: 2026-12-19
status: complete
---

# Phase 12 Plan 05: Presets and edited manifests Summary

**`wsx init --preset agents|gsd` proposes `only` entries for added top-level agent and GSD names the integration branch lacks, and `--manifest FILE` passes an edited proposal back, judged line by line and proposed byte for byte.**

## Performance

- **Duration:** 17 min
- **Started:** 2026-12-19T00:52:25Z
- **Completed:** 2026-12-19T01:09:30Z
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments

- `src/init/presets.rs`: `Preset { Agents, Gsd }`, the fixed `AGENTS` list (`.agents`, `.bg-shell`, `.cursor`, `.gemini`, `.mcp.json`, `.omx`, `.opencode`, `AGENTS.md`, `CLAUDE.local.md`, `CLAUDE.md`, `GEMINI.md`, `skills-lock.json`), and `expand`. `expand` takes the first component of each Added change, keeps the names a chosen preset lists (`.planning` or `.gsd*` for gsd), asks the integration tip once through `Repo::lookup_paths`, and drops the names it holds.
- Preset names join the `--only` declarations before `propose::build`. A collision with an explicit flag is judged as `redundant` or `overlap`, not merged silently.
- `--preset` is repeatable. An unknown name (`unknown preset NAME; presets: agents, gsd`) or a repeated name (`--preset NAME is given more than once`) is exit 2 before any repository read. `next` repeats `--preset` values in argv order.
- `propose::from_manifest` splits the file at LF and parses each line alone. Entries keep file order and line numbers, refused lines become `unparsable` with `line N: MESSAGE`, `bytes` is the file verbatim, and `parsed` is the whole-file parse, which readiness needs. `judge` is unchanged for entries, so `shared` lines get `shared_entry` and the D-07, D-08 and D-25 rules apply.
- `--manifest FILE` is exclusive with `--only`, `--modified` and `--preset` (`--manifest cannot be combined with FLAG`). The file is read with `std::fs::read` only after that check, and a read error is a usage error naming the path. Nothing opens an editor or prompts.
- With `--manifest`, a not-ready preview names no init command. The human report says `add these lines to FILE (flags cannot be combined with --manifest):` and lists one manifest line per unclassified path.

## Task Commits

1. **Task 1 RED:** `c61b78e` test(12-05): add failing tests for the agents and gsd presets
2. **Task 1 GREEN:** `ef6170c` feat(12-05): propose agent and GSD names with --preset
3. **Task 2 RED:** `5d44198` test(12-05): add failing tests for an edited proposal via --manifest
4. **Task 2 GREEN:** `1070bd0` feat(12-05): accept an edited proposal with --manifest

## TDD Gate Compliance

Each task has a RED commit followed by its GREEN commit. Each RED record is under `.gsd/tdd-evidence/12-05/` (git-ignored). Each came from its own `scripts/check.sh test -E 'test(=NAME)'` run that exited 100 on a fresh `target/nextest/default/junit.xml`, and each gave `RED_EVIDENCE_OK` from `check tdd-red-evidence`.

| Record | Failure | Semantic assessment |
|--------|---------|---------------------|
| `red-presets_skip_names_on_integration.json` | `left: []`, `right: [".cursor", "AGENTS.md"]` | The target ran and failed on its first assertion: the stub `expand` proposed nothing. |
| `red-preset_proposes_only_absent_names.json` | exit `Some(2)` against `Some(1)`, stderr `init takes no argument but --json, got --preset` | The binary ran. The parser did not know `--preset`. |
| `red-manifest_file_lines_are_judged_one_by_one.json` | entries `[]` against a, shared b, -dash | The target ran. The stub `from_manifest` gave no entries. |
| `red-edited_manifest_round_trips_to_ready.json` | exit 2 against 0 for the `--manifest` run | The `--preset gsd` preview passed, and the parser refused `--manifest`. |
| `red-init_manifest_excludes_declaration_flags.json` | exit 2 as expected, but the problem was `got --manifest`, not `--manifest cannot be combined with --only` | The target failed on its message assertion. The exit-code-only shape would have passed falsely, so the test asserts the exact problem text. |

Guard: `presets_match_top_level_names_only` passes on the stub, because the stub proposes nothing. To prove the guard, the `ChangeKind::Added` filter was removed from `expand`. The test then failed (`left: ["AGENTS.md"]`, `right: []` for a modified `AGENTS.md`), and the file was restored byte-identical before the commit.

## Verification

- Task 1: all four commands exit 0, each run separately: `presets_skip_names_on_integration`, `presets_match_top_level_names_only`, `init::preset_proposes_only_absent_names` and `real_tree_reads_no_agent_file`.
- Task 1 acceptance: `awk '/const AGENTS/,/\];$/' src/init/presets.rs | grep -c 'b"CLAUDE.md"'` prints `1`.
- Task 2: all three commands exit 0, each run separately: `manifest_file_lines_are_judged_one_by_one`, `init::edited_manifest_round_trips_to_ready` and `init_manifest_excludes_declaration_flags`.
- `scripts/check.sh all` exits 0 after each GREEN commit (fmt, clippy `-D warnings`, 1879 tests run, 1879 passed, 27 skipped).

## Files Created/Modified

- `src/init/presets.rs`: preset names, the agents list, `expand` and its unit tests
- `src/init/mod.rs`: `Request.presets`, `Request.manifest`, `Report.manifest_file`, preset expansion, the `from_manifest` branch, `next` for `--manifest`
- `src/init/propose.rs`: `from_manifest`, `Proposal.refused`, `InvalidKind::Unparsable`, `judge`'s `unparsable` entries
- `src/init/report.rs`: the lines to add to the `--manifest` file
- `src/cli/commands.rs`: `PRESET_FLAG` (repeatable) and `MANIFEST_FLAG` in the Init spec
- `src/cli/mod.rs`: `run_init` checks the preset names, the `--manifest` exclusivity and the file read
- `tests/harness/init.rs`: `preset_proposes_only_absent_names`, `edited_manifest_round_trips_to_ready`
- `tests/cli.rs`: `init_manifest_excludes_declaration_flags`

## Decisions Made

See key-decisions in the frontmatter. Every one is tagged `[auto]`, can be reversed, and is limited to unreleased init behaviour.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Request carries the presets**
- **Found during:** Task 1
- **Issue:** The plan extended `Request` only with `manifest`, but `init::run` needs the validated presets to call `expand` after the tree diff.
- **Fix:** Added `Request.presets: Vec<Preset>`, filled by `run_init`.
- **Files modified:** src/init/mod.rs, src/cli/mod.rs
- **Committed in:** ef6170c

**2. [Rule 2 - Missing functionality] Report carries the manifest path**
- **Found during:** Task 2
- **Issue:** The human report must name FILE when lines are missing, and `Report` had no path.
- **Fix:** Added `Report.manifest_file`, set from `Request.manifest`.
- **Files modified:** src/init/mod.rs, src/init/report.rs
- **Committed in:** 1070bd0

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 missing functionality).
**Impact on plan:** Both are internal fields that the planned behaviour needs. They change no JSON schema and no scope.

## Issues Encountered

None.

## Known Stubs

None. The doc comment on `AGENTS` says the list is the one `docs/init.md` publishes. That file does not exist yet, and 12-10 lists it in its `files_modified`.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

Every declaration source D-09 and D-10 name now feeds the same judgement: flags, presets and an edited manifest. `docs/init.md` (12-10) has to publish the twelve agents names, the `.gsd*` expansion, the `--manifest` exclusivity and the rule that a `-`-leading path can only be declared through `--manifest`.

## Self-Check: PASSED

- FOUND: src/init/presets.rs
- FOUND commits on this branch: c61b78e, ef6170c, 5d44198, 1070bd0

---
*Phase: 12-workspace-initialization*
*Completed: 2026-12-19*
