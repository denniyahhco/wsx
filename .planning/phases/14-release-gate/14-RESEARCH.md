# Phase 14: Release gate - Research

**Researched:** 2026-12-30
**Domain:** WSX CLI integration, Rust release evidence and Git compatibility
**Confidence:** High for the checked source contracts and observed tool resolution. The DevFlow trial and release gates still need execution.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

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

### Deferred Ideas (out of scope)

Named-base support, a WSX requirement versus a fallback in DevFlow, and policy changes for ignored-file overwrites require operator decisions. Phase 15 owns cutover. The evidence report can proceed while those decisions are pending.
</user_constraints>

## Summary

Start with a real DevFlow run and a real Rust WSX executable in a disposable clone with a local origin. Use the stock DevFlow entry point to measure what it can accept today. Its current start path computes its own worktree and refuses an already-existing phase branch when the computed path is absent. The launch path subsequently uses the run's recorded worktree. An isolated adapter or fixture that supplies the WSX result to that seam can test downstream launch behavior. Its result cannot establish stock CLI compatibility. [VERIFIED: ../devflow/crates/devflow-cli/src/phase_worktree.rs:23-50; ../devflow/crates/devflow-cli/src/commands.rs:1413-1427,1525-1534] The path expressions are `format!("phase-{padded}", padded = phase.padded())` in DevFlow and `<wsx.worktreeDir>/<branch>` in the WSX contract. [VERIFIED: ../devflow/crates/devflow-core/src/worktree.rs:36-44; docs/worktree.md:31-39]

Run release checks alongside the trial once it has started. Bind the final results to the candidate revision, actual tool paths, exact commands and captured exits. Git compatibility includes the fixed environment used by fixtures. A parent shell with Git 2.55.0 prepended cannot change fixtures that set `PATH` to `/usr/local/bin:/usr/bin:/bin`. [VERIFIED: tests/harness/env.rs:27-32,152-163; src/git/testing.rs:415-429]

## Architectural Responsibility Map

| Capability | Primary owner | Evidence boundary |
| --- | --- | --- |
| Checkout, fetch, worktree and branch operations | WSX CLI and its Git subprocess | Actual JSON, exit, refs, file bytes and worktree inventory. [VERIFIED: docs/worktree.md:3-18; docs/sync.md:12-27] |
| Run, settings, step reporting and approvals | DevFlow | Actual launch and run state from the disposable checkout. Keep its policy and accounting in DevFlow. [VERIFIED: .planning/ROADMAP.md:736-742] |
| Compatibility and release verdict | WSX repository checks and phase verification | Provenance-carrying evidence on the milestone tip. [VERIFIED: .planning/ROADMAP.md:720-735] |

## Project Constraints (from AGENTS.md)

- Use the cheapest discriminating check first. Capture failing controls and vary only the relevant condition. Add property coverage for new or changed invariants and use assertions at a public boundary. Use the project's Rust verification and schedule heavy builds through buildq.
- Work from the documented integration branch on a feature branch for code changes. Keep workspace-only planning artifacts on the workspace workflow. Phase-scoped Conventional Commits make code changes replayable, and only authorized feature publication proceeds. [VERIFIED: AGENTS.md:1-13; CONTRIBUTING.md:209-213]
- Put new ignore lines at the top of `.gitignore`. Keep portable scripts outside `scripts/workspace/`. Preserve the frozen Python oracle-era code and shell oracle. [VERIFIED: AGENTS.md:7-13; CLAUDE.md:6-7; .planning/REQUIREMENTS.md:190-192]
- Run `scripts/check.sh all` for code changes and `scripts/check.sh deps` as a separate release check. A nextest selector must match a real test, and subprocess environment changes belong on child commands. [VERIFIED: CLAUDE.md:15-18,28-37; scripts/check.sh:182-219,241-251]
- Use read-only graph discovery first and verify symbols against source. The configured GSD graph reported build commit `9e96bc8` and stale status. The branch Graphify report was refreshed at `ed245ad` during discovery and guided source lookup.

<phase_requirements>
## Phase Requirements

| ID | Description | Research support |
| --- | --- | --- |
| REL-03 | Format, Clippy and dependency checks pass. Path matcher, scope and personal-path commit classification, and guard range mutants have no unexplained survivor. | Existing release scripts and a complete, scoped cargo-mutants run with source and test controls. [VERIFIED: .planning/REQUIREMENTS.md:192-192] |
| Roadmap criterion 3 | Enable every Rust scenario side and preserve fixed oracle mismatch checks. | Registry report plus a complete scenario run and inventory comparison. [VERIFIED: .planning/ROADMAP.md:727-728] |
| Roadmap criterion 4 | Produce `14-DEVFLOW.md` with tested delegation and specific blockers. | Trial receipts and per-case comparison of the merged Phase 56 behavior. [VERIFIED: .planning/ROADMAP.md:728-742] |
</phase_requirements>

## Standard Stack and Environment Availability

| Tool | Observed during research | Planning use |
| --- | --- | --- |
| Host Git | `/usr/bin/git`, `git version 2.98.0` in both the inherited environment and `/usr/local/bin:/usr/bin:/bin`. [VERIFIED: command -v git; git version --build-options under both PATHs] | Current host lane. Reprobe at execution. |
| Git 2.55.0 | Prior evidence used the executable and exec helpers from the digest-identified DevFlow bookworm image and overlaid them in an ephemeral container. Only selectors ran there. [VERIFIED: .planning/phases/11-commit-guard-and-hook-installation/11-04-SUMMARY.md:168-181] | Retrieve and remeasure that full tree or a verified upstream build. Run the full suite in the floor lane. Availability and digest still pending. |
| WSX CI image | `FROM mcr.microsoft.com/devcontainers/rust:2.1.7-1-trixie`. [VERIFIED: .devcontainer/Dockerfile:1-14; .github/workflows/ci.yml:49-72] | Probe Git path, build and digest in the exact image and then use the same image for checks. |
| DevFlow CI image | `"image": "mcr.microsoft.com/devcontainers/rust:2.0.13-1-bookworm"`. [VERIFIED: ../devflow/.devcontainer/devcontainer.json:7-16; ../devflow/.github/workflows/ci.yml:45-54] | Probe its actual Git. Phase 11's historical floor result is a lead for this image. |
| Rust test/scanner | Repository binaries reported nextest `0.9.148` and deny `0.20.2`. The ambient binaries reported `0.9.155` and `0.22.3`. [VERIFIED: scripts/install-tools.sh:39-42; .tools/bin/cargo-nextest --version; .tools/bin/cargo-deny --version] | Use repository check wrappers. For the mutator child, place pinned tool bin first and verify `cargo nextest --version` in that environment. |
| Mutation runner | `cargo-mutants 27.1.0` via installed cargo subcommand binary. [VERIFIED: cargo-mutants mutants --version] | No installation required for this host. Record tool version and execution environment again with the result. |
| DevFlow binary | `devflow 4.0.0-alpha.4 (9878cc5a78543b23fe675e5ca1097a0e75d34c81, clean)`, matching local DevFlow checkout. `176b0ad01e9c7006a14e63bc0453f3c2c3458d5a` is the merged PR #665 ancestor. [VERIFIED: devflow --version; git show -s 176b0ad and git merge-base --is-ancestor in ../devflow] | Use installed binary after recording identity and clone the matching revision. |
| WSX binary | `wsx 0.1.0-alpha.2` resolves to `wsx-56e1a82`, same bytes as the present release binary. The suffix identifies an existing ancestor, and `git diff 56e1a82..ed245ad -- src` is empty. The executable does not itself attest the depicted revision. [VERIFIED: wsx --version, realpath, SHA-256 comparison, git rev-parse and git diff] | Capture the operator-installed binary's identity if trialing it. For final evidence build from the candidate and stage the binary separately. |
| Container engine | Podman resolves but `podman --version` failed in this sandbox when chmod was denied for `/run/user/1000/libpod`. [VERIFIED: command -v podman; podman --version] | Use the normal pinned runner on the host or CI. An unrun image lane remains pending. |

Use existing dependencies and tools. The trial can place a candidate Rust binary named `wsx` in a scratch PATH. The repository installer currently calls `link_or_copy "$REPO/bin/wsx" "$BIN/wsx"`, with `BIN="$HOME/.local/bin"`. Treat installer conversion as Phase 15. [VERIFIED: install.sh:34-38,85-94; .planning/ROADMAP.md:746-757]

## Architecture Patterns

### Trial sequence and controls

1. Use the current disposable clone revision and local bare origin. Separate HOME, XDG configuration and state, hooks, Git configuration and agent execution from the operator session. Use test-shaped planning files and settings. Capture `command -v`, resolved executable, version, checksum, Git exec path, repository HEAD, and clean state for both CLIs and agent processes. Seed an ignored, untracked file only after testing that the intended Git would ignore it.
2. Run a normal DevFlow fake-agent launch first as positive control. Reuse the repository's capture observer/event stream pattern. A synthetic agent can record its working directory, symbolic branch and WSX/Git resolution then report completion to the real driver. Its normal fixture helper links `/usr/bin/git` and `/usr/bin/sh` into its stub directory. Select the actual lane binary explicitly when adapting that pattern. [VERIFIED: ../devflow/crates/devflow-cli/tests/common/mod.rs:720-759; ../devflow/crates/devflow-cli/tests/auto_chain_flag_e2e.rs:173-187]
3. Exercise WSX with JSON through `sync → new → update → land → rm`. Read the returned `"branch"` and `"worktree"` keys from `new` and use those exact identities. Check JSON against each matching versioned schema, and use `git worktree list --porcelain` and full ref reads beside it. Test a stock DevFlow launch after the WSX fork, then try a disposable adapter at the worktree-return seam if stock launch refuses. Capture whether the real runner and fake agent consume the returned identity as a separate observation. [VERIFIED: docs/json/new.v1.schema.json:69-104; ../devflow/crates/devflow-cli/src/phase_worktree.rs:23-50]
4. Create isolated cases for reattachment, sibling work in progress, normal removal after landing, and forced discard. `land` updates the workspace. The safe removal contract says "merged into the workspace branch, and every non-personal change of its own on the integration branch." Test the landed-but-not-integrated refusal, then a fixture with demonstrably integrated content. Verify refs, records, live siblings and bytes survive refusal. Reserve force for a separate synthetic fixture. The current rm schema reference is `json/rm.v2.schema.json`. [VERIFIED: docs/worktree.md:102-142]
5. For each base row compare the intended caller decision with the WSX result and its side effects. Preserve separate fixtures for missing vs origin-only, equal vs ahead vs diverged, behind vs checked-out vs stale holder, and offline with a locally reproducible fetch failure. WSX sync's source contract can report the local branch stale or diverged while still merging the fetched tip into the workspace. Capture integration/tracking/workspace refs before and after. `new` defaults to attempting sync, and can continue after a sync refusal or fetch failure, exposing that result in `sync`. Run `new --no-sync` for independent fixtures whose sync control was already recorded. [VERIFIED: docs/sync.md:8-27; docs/worktree.md:20-37]
6. Start with a true unmerged DevFlow named-base chain as the comparator. Check the second phase's fork and both directions of workspace visibility. Since `land` is a merge into the workspace, proving the first phase is an ancestor of the second alone cannot prove isolation. Record if that route changes the workspace even when it reproduces ancestry. [VERIFIED: docs/worktree.md:20-37,102-117; DevFlow PR #665 summary]

### Ignored settings, phase-56 replay and handoff

| Fixture group | Cases to capture | Controls |
| --- | --- | --- |
| Merge and switching | #658.1, #659.1, #661.1 and #661.3 plus each applicable WSX sync/update/land cell. For sync and land call the ancestry case fast-forward eligible and record the merge path actually taken. The WSX docs specify a merge commit and `--no-ff` respectively. [VERIFIED: docs/sync.md:18-26,144-151; docs/worktree.md:102-112] | Hash both synthetic files before and after, compare trackedness/index and exact refs, and save output/status. Use raw Git overwrite as a known control, adjacent noncolliding file as preservation control, and the unignored case as a refusal control. For replay, verify the intermediate add/remove history even when both tips omit the file. |
| Ref and recovery advice | #658.3–8, #658.17, #659.2–4 and #659.9, #661.2, #661.5–6 and #661.13–15. Link WR-83/84/85/86/87 from #662 as applicable. [CITED: https://github.com/denniyahhco/devflow/issues/658; https://github.com/denniyahhco/devflow/issues/659; https://github.com/denniyahhco/devflow/issues/661; https://github.com/denniyahhco/devflow/issues/662] | Observe the shadow or extra configured ref would otherwise select or move the wrong target, and compare full namespaces before and after. Execute printed shell commands in order and in their specified directory in disposable clones, then check the new result. Report prose or unresolved placeholders as such. |
| Setup, ignore rules and concurrent writes | #658.2 and #658.9–12, #659.5–7, #661.4 and #661.7. [CITED: https://github.com/denniyahhco/devflow/issues/658; https://github.com/denniyahhco/devflow/issues/659; https://github.com/denniyahhco/devflow/issues/661] | Create real and nested ignore-probe paths including whitelist directories and non-ASCII bytes. For the init race, probe the planned write target, an edit made by the commit hook, and preservation of an unrelated settings file. Use a hook-free control to attribute timing. |
| Cases outside WSX responsibility | DevFlow-only settings parsing, run accounting, gates, and wait can be recorded as DevFlow-owned with a specific applicability reason. Use each issue's evidence classification to distinguish reproduced binary cases, Git-only reproductions and read-only findings. [VERIFIED: .planning/ROADMAP.md:739-742; DevFlow issues #658–#662 case labels] | Include an indexed ledger of every issue item with reproduction provenance, result or blocker, and ownership. Keep the spike's asset inventory distinct from the item-level replay. |

PR #665 reports four review rounds. DevFlow marks #661 items 2, 13 and 14 fixed there, corresponding to no extra fetch writes and preserving the chosen base in start advice. It calls out open loss cases in #661 items 1 and 3. Inspect the merged implementation and replay both corrected and open case shapes. Keep findings tied to the distinct DevFlow and WSX revisions. [CITED: https://github.com/denniyahhco/devflow/pull/665; https://github.com/denniyahhco/devflow/issues/661; https://github.com/denniyahhco/devflow/issues/662]

Use one handoff row per operation/state/case, with expected caller behavior, observed exit/JSON/ref and byte deltas, reproduction reference, and readiness or exact blocker. Include one covered/port/drop row for each spike asset, with rationale, owner and test reference. An ignored-byte loss is an adoption blocker for that operation under D-05. A DevFlow blocker can coexist with a passing WSX release gate. [VERIFIED: .planning/phases/14-release-gate/14-CONTEXT.md:15-33; .planning/ROADMAP.md:723-742]

### Release evidence

- **Baseline and oracle.** The registry selector emits `Rust side not enabled (<N>):` and passes when the header accurately reflects its input, even for a positive count. Require the observed zero header separately, a nonempty registry, and actual completion of both sides where relevant. Nextest reports this selector's success output with `success-output = "final"`. Force a nonempty filter and check the inventory/list against completed scenario sides. The `fixed:` oracle test is green when the oracle differs from the desired Rust outcome in the recorded way. The mismatch with the desired outcome, not a red nextest run, is the required signal. Preserve the recorded expectations and the frozen scripts. [VERIFIED: tests/harness/registry.rs:130-193; .config/nextest.toml:14-19; tests/harness/scenario.rs:572-580,629-679]
- **Mutation scope.** Enumerate `covers` in `src/model/manifest.rs`; `matches` in `src/cut/scope.rs`; the `let drop = personal.len() == changed.len();` and adjacent personal-rename/mixed selection in `src/cut/mod.rs`; the `bounds`, `range_commits`, `decide` path through `src/guard/mod.rs` and `src/git/range.rs`. Confirm exact selected functions or line ranges on the candidate and record a nonempty inventory for each required cluster. Inspect generated diffs for missing critical branches and require stable-boundary controls where a high-risk behavior has no generated mutant. [VERIFIED: src/model/manifest.rs:346-351; src/cut/scope.rs:3-33; src/cut/mod.rs:560-591; src/guard/mod.rs:335-375,429-449; src/git/range.rs:105-131]
- **Mutation accounting.** Use the installed runner with identical selection in listing and execution, a real baseline, nextest and a dedicated output directory. Match stable mutant identities across `mutants.json` and `outcomes.json` rather than relying on totals alone. Keep caught, missed, unviable and timeouts distinct. Require no inexplicable survivors or timeouts. Require a per-identity equivalence argument if a viable mutant survives. Inspect runner version and output before writing the verifier. A false count, missing ID, same-count identity swap, altered invocation, unexpected exit and stale source change should fail independently. Rerun affected checks after repairs. [VERIFIED: .planning/phases/07-workspace-sync/07-10-SUMMARY.md:85-103,122-137] [CITED: https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/book/src/mutants-out.md; https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/book/src/exit-codes.md]
- **Git lanes.** Record the outer parent resolution, `PATH=/usr/local/bin:/usr/bin:/bin` resolution, Git exec helpers used for transport/hooks, and explicit fixture substitutions. The existing harness floor test only checks at least 2.55 and prints the actual Git. Assert the floor lane observed exactly 2.55.0. Scan PATH overrides and discriminate intentional fake version/refusal tests, shims that forward to a selected real Git, and unexpected fallback. Reconfirm Git oracles and Rust both use the correct genuine lane executable for real fixtures. Defend against hooks prepending their exec path by recording that path and the delegated Git inside the relevant hooks. [VERIFIED: tests/harness/hermeticity.rs:589-613; tests/harness/env.rs:27-32,152-163; src/git/testing.rs:415-429; .planning/phases/11-commit-guard-and-hook-installation/11-04-SUMMARY.md:168-181]
- **Artifact identity.** Store the SHA and clean source tree fingerprint before and after jobs, image digest, binary/env/command provenance, exact exits, timestamps and per-test controls. A matching planning-only diff can preserve measured source evidence only when a cheap comparison establishes no tested input changed and the gate explicitly allows it. Track the older phase refresh for after the last shared-file change; the release jobs can supply overlap evidence now. [VERIFIED: .planning/todos/pending/2026-11-04-re-verify-phases-1-3-before-milestone-audit.md:13-23; .planning/phases/07-workspace-sync/07-10-SUMMARY.md:122-130]

## Don't Hand-Roll

| Problem | Use |
| --- | --- |
| Parsing CLI results | Versioned WSX JSON schemas and full ref snapshots. [VERIFIED: docs/worktree.md:3-18; docs/json/new.v1.schema.json:69-104] |
| Proving regression signal | Existing scenario registry and independent expected outcomes, with property tests for changed invariants. [VERIFIED: tests/harness/registry.rs:178-193; tests/harness/scenario.rs:629-679] |
| Counting mutants | cargo-mutants `--list --json` and `outcomes.json`, tied to one tested source tree. [CITED: https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/book/src/list.md; https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/book/src/mutants-out.md] |
| Starting a test agent | DevFlow's fake-agent observer pattern in the actual runner and a bounded local fixture. [VERIFIED: ../devflow/crates/devflow-cli/tests/common/mod.rs:720-759; ../devflow/crates/devflow-cli/tests/auto_chain_flag_e2e.rs:173-204] |

## Validation Architecture

| Requirement | Evidence or check | Existing entry point |
| --- | --- | --- |
| Trial starts first and proves actual path use | Stock DevFlow run control + WSX result consumed via real runner, cwd/ref and side-effect receipts. Deliberately wrong path/ref fails an independent assertion. Compare unmodified CLI to any disposable adapter. | Existing DevFlow fake-agent harness and its normal start flow. New trial receipts required. |
| Repo and tool identity | `git rev-parse HEAD`, `git status --porcelain`, executable resolution, checksums, versions, `git --exec-path`, container digest. Probe both standard and fixed PATH, and assert exact floor. | `scripts/check.sh test -E 'test(=hermeticity::hermetic_git_is_at_least_2_55)'` covers the fixed environment. Exact floor and wrapper receipts still required. [VERIFIED: tests/harness/hermeticity.rs:589-605] |
| Oracle gate | `scripts/check.sh test -E 'test(=registry::rust_sides_not_enabled)'` with exact zero in captured output. Execute full suite and cross-check every required scenario side and fixed verdict. Change one copied receipt to positive and prove the final gate fails. | Selector and output override exist. [VERIFIED: tests/harness/registry.rs:148-176; .config/nextest.toml:14-19] |
| Formatting, lint and dependency gate | `scripts/check.sh all` and `scripts/check.sh deps` with exact observed commands and status. `scripts/assert-image-parity.sh` and `scripts/check-in-container.sh all` for pinned lane. | Existing checks. [VERIFIED: CLAUDE.md:14-23; scripts/check.sh:160-219,241-251] |
| Mutation gate | Scope inventory via `cargo mutants --list --json` using documented selectors, once verified against the candidate. Save baseline and complete `--test-tool nextest` outputs. Falsify identity/count, allowlist, timeout and stale-input acceptance on separate copies. | Existing runner and Phase 07 evidence pattern. [CITED: https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/book/src/list.md; https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/book/src/mutants-out.md] [VERIFIED: .planning/phases/07-workspace-sync/07-10-SUMMARY.md:122-137] |
| Git suite | Run full `scripts/check.sh test` under actual 2.55.0 and current Git, and pinned container suite with default pinned Git. Prove each job's fixture paths with a measured receipt. | Existing wrappers and isolated containers. Fresh evidence required. [VERIFIED: .planning/ROADMAP.md:731-735; scripts/check.sh:182-200] |

Sample named checks only after the build is available. Schedule full jobs through buildq and report their actual exits. Containers or child phases that cannot establish the prescribed executable remain blocked with their precise reason. Wave 0 needs the disposable trial fixture and new candidate-specific provenance, plus scenario regressions for applicable failures learned during the trial. The gate stays pending until those checks actually run.

## Security Domain

The primary control here is containment of Git writes, hooks and shell advice in synthetic checkouts. Authentication, browser sessions and cryptographic changes are outside this phase. Verify executable and fixture identity, use a local origin and a child-specific environment, and bind every recommendation on ignored-file safety to actual bytes and refs. The operator controls adoption where data-loss behavior or a public interface decision is involved. [VERIFIED: .planning/ROADMAP.md:736-742; .planning/phases/14-release-gate/14-CONTEXT.md:25-33]

## Assumptions and Pending Measurements

- The exact Git version and digest in each current CI image, availability of the historical floor image locally, and full test results remain measurements to take during execution. The local container runtime probe failed before supplying image information.
- Source predicts an existing-branch gap before a stock DevFlow launch from the WSX-created worktree. Validate it with a passing normal start and the actual installed pair. Trial setup, loss cases and the code seam are unexecuted.
- Operator decisions around named bases, fallback policy and handling an observed overwrite belong at the affected adoption boundary. Phase 14 can produce its evidence within the locked scope by recording those decisions as due before an affected operation is adopted.

## Sources

- Local WSX checkout at `ed245ad`, current source/contracts, untracked tool binaries and prior phase evidence as cited.
- DevFlow checkout at `9878cc5a78543b23fe675e5ca1097a0e75d34c81` plus [merged PR #665](https://github.com/denniyahhco/devflow/pull/665), [#658](https://github.com/denniyahhco/devflow/issues/658), [#659](https://github.com/denniyahhco/devflow/issues/659), [#661](https://github.com/denniyahhco/devflow/issues/661), and [#662](https://github.com/denniyahhco/devflow/issues/662).
- Context7 retrieved [cargo-mutants 27.1.0 docs](https://github.com/sourcefrog/cargo-mutants/tree/v27.1.0/book/src) and [Nextest test listing documentation](https://nexte.st/docs/machine-readable/list/).
