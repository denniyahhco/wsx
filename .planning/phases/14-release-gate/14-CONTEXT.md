# Phase 14: Release gate - Context

**Gathered:** 2026-12-30
**Status:** Ready for planning

<domain>
## Phase Boundary

Exercise DevFlow against the installed WSX CLI in a disposable repository first. Deliver a per-operation handoff and complete the REL-03, oracle and Git compatibility evidence on the milestone tip. The report can establish a blocked operation. Phase 15 owns cutover and retirement. DevFlow's Rust adoption belongs to its own phase.
</domain>

<decisions>
## Implementation Decisions

### DevFlow trial and handoff

- **D-01:** [auto] Use a disposable DevFlow clone with local origin, synthetic settings and both plain and initialized workspace fixtures. Record the actual revisions, Git versions and WSX path used by the DevFlow process and its agent. This makes results reproducible without touching operator settings.
- **D-02:** [auto] Start with `sync → new → update → land → rm` and prove a DevFlow run uses the branch and worktree path returned by WSX. Record the first incompatibility, then exercise each remaining operation independently. Grade reattachment, active siblings, safe cleanup and forced discard on separate fixtures so one blocked step cannot hide the next.
- **D-03:** [auto] Write one result row per base state and setup or lifecycle operation in `14-DEVFLOW.md`. Capture expected caller action, actual JSON and exit, resulting refs and paths, and an evidence or blocker reference. Flag indistinguishable responses and test unmerged-chain ancestry and isolation explicitly. This lets Phase 15 consume results operation by operation.
- **D-04:** [auto] Reconcile the research note against DevFlow Phase 56 PR #665 through round four. Replay the reproduced #658, #659 and #661 cases and cross-reference overlapping #662 findings. Give each spike asset a covered, port or drop disposition with rationale, owner and test reference. Use the existing WSX harness for applicable regressions and prove a failing direction.

### Ignored-file preservation

- **D-05:** [auto] Use the documented overwrite behavior as the trial baseline. Capture pre/post bytes, refs and refusals for ignored untracked `devflow.toml` and a generic settings file, with an overwrite control and a noncolliding control. Cover fast-forward and diverged merges for `sync`, `update` and `land`, plus detached switching and add-then-delete replay where applicable. A demonstrated silent loss blocks adoption of the affected operation and goes to the operator before changing the policy.

### Release evidence

- **D-06:** [auto] Use the existing Rust check scripts and scenario registry. Verify formatting, clippy and cargo-deny on the milestone tip. Require zero disabled Rust sides, all Rust sides meeting their recorded expectations, and each `fixed:` oracle side demonstrating its recorded mismatch. This preserves the oracle as a safety floor and keeps existing expectations auditable.
- **D-07:** [auto] Record the enumerated and executed mutants for the path matcher, both commit classifiers and the guard range logic. Retain baseline and outcome evidence. Give each equivalent survivor an individual explanation. Fail on missing scope, timeouts or unexplained survivors so an incomplete run cannot certify the gate.
- **D-08:** [auto] Record Git 2.55.0, the pinned CI Git and current Git as provenance-backed matrix rows. Record actual executable paths and versions, including intentional substitutions in tests that change `PATH`. Run the suite against real Git 2.55.0 and repeat checks affected by subsequent changes on the final tip. Show separately which Git DevFlow CI uses.

### The agent's discretion

Choose fixture layout, log names, and build scheduling within the existing repo tools. Start the DevFlow trial first and run independent release checks alongside it where resources permit.

### Folded Todos

- **Re-verify Phases 1–3 and 03.1 before milestone audit** (match 0.9). Carry the existing operator timing into the release handoff. Record where the current Phase 14 evidence overlaps those phases and keep the full refresh queued for after the last shared-file change and before milestone audit. The todo is still pending.
</decisions>

<canonical_refs>
## Canonical References

**Downstream agents must read these before planning or implementing.**

### Scope and trial
- `.planning/ROADMAP.md` sections 14 and 15
- `.planning/REQUIREMENTS.md` REL-03 and the milestone cutover requirements
- `.planning/PROJECT.md` oracle, compatibility and DevFlow boundary
- `.planning/research/DEVFLOW-GIT-OFFLOAD-2026-12-29.md` historical inputs and reproduced cases
- `../devflow/.planning/spikes/002-wsx-git-offload/README.md` spike inputs and asset inventory
- DevFlow PR #665 and issues #658, #659, #661 and #662 from the DevFlow repository linked in the roadmap
- `docs/sync.md`, `docs/worktree.md`, `docs/init.md`, `docs/status.md`, and `docs/exit-codes.md` for the published CLI contract

### Release checks
- `CLAUDE.md` and `CONTRIBUTING.md` for verification and build rules
- `.planning/phases/02-oracle-harness/02-CONTEXT.md` for oracle outcomes and scenario registration
- `.planning/phases/07-workspace-sync/07-10-SUMMARY.md` for prior mutation provenance and controls
- `.github/workflows/ci.yml`, `.devcontainer/devcontainer.json` and `scripts/install-tools.sh` for pinned tools
- `.planning/todos/pending/2026-11-04-re-verify-phases-1-3-before-milestone-audit.md` for the final refresh timing
</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable assets
- `tests/harness/registry.rs` enumerates scenarios and reports disabled Rust sides through `rust_sides_not_enabled`.
- `tests/harness/scenario.rs` compares parity and fixed outcomes. `tests/oracle/` holds the frozen shell oracle.
- `scripts/check.sh` runs the repo checks. `scripts/check-in-container.sh` runs them in the pinned image.

### Established patterns
- Use stable CLI assertions and an independently failing control for regression claims. Record expected vs actual JSON, exit status, refs, and file bytes where relevant.
- Consult the current branch graph for mutation target relationships and confirm the target symbols against the source.

### Integration points
- DevFlow consumes WSX JSON and its returned worktree path. Its settings, GSD policy, run accounting, review base, gates and wait stay in DevFlow.
- Phase 15 consumes `14-DEVFLOW.md` and rechecks affected rows on the installed build before adoption.
</code_context>

<specifics>
## Specific Ideas

Use `.worktrees/feature/phase-N` vs `.worktrees/phase-N` as the path control. Exercise printed recovery commands in their printed order, and include real directory entries in ignore probes.
</specifics>

<deferred>
## Deferred Ideas

Named-base support, a WSX requirement versus a fallback in DevFlow, and policy changes for ignored-file overwrites require operator decisions. Phase 15 owns cutover. The evidence report can proceed while those decisions are pending.
</deferred>
