---
phase: 11-commit-guard-and-hook-installation
plan: "04"
subsystem: guard
tags: [install-hooks, pre-commit, pre-push, git-config-hooks, husky, runtime-path, cut-replay, git-2.55]
status: complete

requires:
  - phase: 11-01
    provides: wsx install-hooks and wsx pre-commit, pinned schemas, the Git 2.55 floor before effects
  - phase: 11-02
    provides: default protected set, personal-path rule, selected-index read, refusal kinds remote_default_invalid, head_not_a_branch, cut_record_invalid
  - phase: 11-03
    provides: exact registration ownership and config-lock serialization
provides:
  - One real installed registration proven beside global traditional hooks through ordinary commit, push and wsx cut, with zero replay pre-commit runs and an observed publication transaction
  - Real Git PATH failure and recovery for both installed hooks
  - Relative .husky/_ coexistence from a linked worktree (network-free fixture lane; actual-Husky lane implemented, gated and not run)
  - User documentation of the installed guard contract (docs/guard.md, docs/exit-codes.md, README)
affects: [phase-11-verification, 12, 13]

actuals:
  tokens: 12300
  tasks: 3
  commits: 4
plan_head_before: 16019dac17ce7b72b6433fd99a7eb6a4889cef5c
plan_head_after: 9d93505282c372f2fada925f3fa31878c1d7df37

tech-stack:
  added: []
  patterns:
    - "Observing wsx on the fixture PATH: logs event, argc, pre-push operands and the complete raw input, then execs the built binary with the same argv and input so git sees its real exit"
    - "Append-only observation logs read in increments (ObservedLog::take), cleared only immediately before the step whose zero count is claimed"
    - "Lanes inside the pinned CI image: swap the image's /usr/local Git for another real Git tree and run one exact selector per command, recording identity and each original exit"

key-files:
  created: []
  modified:
    - tests/harness/contract.rs
    - docs/guard.md
    - docs/exit-codes.md
    - README.md

key-decisions:
  - "No production change: all three behaviors already held after 11-01 to 11-03, so the signal was shown by one production mutation (no --no-verify on the replay commit) and three test-input counterexamples, each reverted"
  - "The Git 2.55.0 lane used the real Git 2.55.0 shipped in the digest-identified mcr.microsoft.com/devcontainers/rust:2.0.13-1-bookworm image, copied into the pinned CI image; this is not the 10.1 signed-release build, and its fingerprint differs"
  - "The actual Husky 9.1.7 lane is implemented behind WSX_PHASE11_HUSKY_DIR (tarball, recorded SHA-512, metadata, unmodified bin.js init) but was not run: no authorized provisioning route exists and no package was downloaded"
  - "wsx pre-commit does not read WSX_SKIP; the commit bypass documented is git commit --no-verify"

patterns-established:
  - "Installed-hook scenarios share side_and_scratch and assert_ordinary_operations, so every hook-family variant runs the same refused and clean commit and push"

requirements-completed: [GUARD-04, GUARD-05, HOOK-01, HOOK-02, HOOK-03]

coverage:
  - id: D1
    description: "Installed registration beside global traditional pre-commit, pre-push and reference-transaction hooks: refused protected commit and unsafe push attributable to wsx with HEAD, staging and remote unchanged; recovery commit, clean source commit and clean push land; identical operands and full ref streams for both families; wsx cut replays two commits with zero pre-commit runs and publishes PR branch and record in one committed transaction"
    requirement: "HOOK-02"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::installed_hooks_coexist_during_commit_push_and_cut"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_runs_no_replay_hooks_defined_in_configuration"
        status: pass
      - kind: integration
        ref: "tests/harness/contract.rs#contract::cut_publish_still_runs_the_reference_transaction_hook"
        status: pass
    human_judgment: false
  - id: D2
    description: "Runtime PATH: with wsx removed from a known-only PATH holding the same git and shell, a clean commit and push fail at program lookup with nothing moved; the restored PATH commits and pushes under the same registration"
    requirement: "HOOK-02"
    verification:
      - kind: integration
        ref: "tests/harness/contract.rs#contract::installed_hooks_require_wsx_on_git_path"
        status: pass
    human_judgment: false
  - id: D3
    description: "Relative .husky/_ hooks path from a linked worktree runs the user's Husky scripts and the installed guard on refused and clean commits and pushes (network-free fixture dispatch)"
    requirement: "HOOK-01"
    verification:
      - kind: integration
        ref: "env -u WSX_PHASE11_HUSKY_DIR scripts/check.sh test -E 'test(=contract::installed_hooks_coexist_with_relative_husky_hooks)'"
        status: pass
    human_judgment: false
  - id: D4
    description: "Actual Husky 9.1.7 initializer-generated .husky/_ dispatch with both marker families on real commit and push"
    requirement: "HOOK-01"
    verification:
      - kind: integration
        ref: "WSX_PHASE11_HUSKY_DIR=<verified release> scripts/check.sh test -E 'test(=contract::installed_hooks_coexist_with_relative_husky_hooks)'"
        status: unknown
    human_judgment: true
    rationale: "Required lane not run: no authorized route provisioned a Husky 9.1.7 release on this host. Phase verification stays open until the operator provisions it and the selector passes."
  - id: D5
    description: "User documentation agrees with the observed verdicts and outcomes (installer, ownership, collisions, lock, PATH, Git floor, protected and personal rules, staging after refusal, replay and publication, bypasses, exit classes)"
    verification:
      - kind: other
        ref: "git diff --check -- README.md docs/guard.md docs/exit-codes.md; guard::report::tests::guard_doc_names_both_bypasses; exit::tests::exit_codes_doc_lists_every_class_and_kind"
        status: pass
    human_judgment: true
    rationale: "Prose accuracy against behavior needs a reviewer; the automated checks only pin bypass sentences and the kind table"
  - id: D6
    description: "Exact selectors on real Git 2.55.0 (floor) inside the pinned CI image"
    requirement: "HOOK-03"
    verification:
      - kind: integration
        ref: "target/gsd/11-04/git255-lane/results.tsv (11 selectors, each exit 0)"
        status: pass
    human_judgment: true
    rationale: "The 2.55.0 binary is the devcontainer-feature build in the bookworm image (sha256 ed0fff62...), not the Phase 10.1 signed-release build; the verifier decides whether this provenance satisfies the required floor lane"

duration: 42min
completed: 2026-12-16
---

# Phase 11 Plan 04: Installed Hooks Coexistence and Guard Contract Summary

**One real `wsx install-hooks` registration is proven beside the user's own hooks through ordinary `git commit`, `git push` and `wsx cut` (zero replay pre-commit runs, publication observed), the runtime PATH failure and recovery are shown on real Git, relative `.husky/_` coexistence runs from a linked worktree, and the guard contract is documented. The actual-Husky lane is implemented but not run.**

## Performance

- **Duration:** 42 min (2026-12-16T18:52:49Z to 19:35Z)
- **Tasks:** 3 of 3
- **Files modified:** 4

## Accomplishments

- `contract::installed_hooks_coexist_during_commit_push_and_cut` uses one installation made by the real installer. It sits beside a global `core.hooksPath` with marker `pre-commit` and `pre-push` hooks and a `reference-transaction` observer.
  - A clean commit on the cut source runs both pre-commit families. This is the active control.
  - A shared change staged on the protected `develop` is refused by wsx (`wsx pre-commit: ... is a protected branch ...`, `git switch -c <branch>`). HEAD and the index are unchanged, and both families ran.
  - The `git switch -c feature/clean` recovery keeps the staging, and its commit lands.
  - An unsafe push of `feature/leak` is refused by wsx, and the scratch remote gains no ref. A clean push of `feature/clean` reaches the intended ref and tree.
  - Both pre-push families logged identical operands (`scratch <url>`) and the same complete ref stream. The wsx argc is 3 (event, remote, URL) and the user argc is 2.
  - Only the observation logs are then cleared, and `wsx cut` runs with the same PATH and registration. It replays two commits. Each is a new commit with the expected parent chain onto the fetched base and the expected content, and none carries a personal path. The record blob equals the expected `wsx-cut 1` text with both picks.
  - During the cut the wsx log and the user log stay empty. One committed reference transaction updates both `refs/heads/feature/topic-pr` and `refs/wsx/cut/feature/topic-pr` to the published IDs.
- `contract::installed_hooks_require_wsx_on_git_path` covers the runtime PATH:
  - The PATH without the wsx entry (`/usr/local/bin:/usr/bin:/bin`) resolves the same git, sh, version and exec path as the PATH with it, and `command -v wsx` finds nothing.
  - A clean-eligible commit fails with `wsx: command not found`. HEAD, the index and the staged path are unchanged, and wsx was never called.
  - With PATH restored, the same staging commits through the guard. A clean push fails the same way and then lands, with the full pre-push log.
  - The registration is identical across all attempts.
- `contract::installed_hooks_coexist_with_relative_husky_hooks` sets `core.hooksPath = .husky/_` and runs all the ordinary operations above from the linked side worktree. The user's `.husky/pre-commit` and `.husky/pre-push` and the wsx guard all run.
  - Its built-in counterexample removes `.husky/_/pre-commit`. The user's marker then disappears while wsx's stays.
  - With `WSX_PHASE11_HUSKY_DIR` set, it also checks a Husky 9.1.7 release and runs the release's unmodified `bin.js init`. The release is `husky-9.1.7.tgz` plus a SHA-512 recorded at provisioning; the test checks that digest, then name, version, `bin` and the files it needs. After init it checks `core.hooksPath`, both executable stubs, and a generated `h` byte-identical to the release's `husky` file. It then runs the same operations.
- Docs: `docs/guard.md` now covers both guards. `docs/exit-codes.md` gives the pre-commit and install-hooks outcomes per class. The README's Rust section links to the guard docs.

## Task Commits

1. **Task 1: ordinary hooks, actual replay and publication in one installed scenario**: `51239b7` (test). No production change. RED was shown by mutation (below).
2. **Task 2: runtime PATH failure and relative Husky coexistence**: `327e202` (test), then `4206f28` (test: compare whole pre-push logs, so a missing user dispatch fails on the marker assertion instead of an index panic). `327e202` also moved Task 1's setup into the shared `side_and_scratch` and `assert_ordinary_operations`.
3. **Task 3: document the installed guard contract and run the phase gates**: `9d93505` (docs).

## RED evidence (mutations and counterexamples)

Each mutation was applied to a clean, committed tree, run as one exact selector, and reverted with a path-scoped `git checkout --`. `git diff --quiet src/ tests/` was confirmed after every revert. JUnit reports and records are in `.gsd/tdd-evidence/11-04/`, which git ignores. Every record classified `RED_EVIDENCE_OK`.

| Control | Selector | Exit | Failing assertion |
|---|---|---|---|
| Production: `--no-verify` removed from `Repo::commit_like` (src/git/replay.rs), on the final test | `contract::installed_hooks_coexist_during_commit_push_and_cut` | 100 | `wsx ran during the cut`: `["wsx pre-commit argc=1", "wsx pre-commit argc=1"]`, one per replayed commit. The cut itself succeeded. |
| Test input: commit attempt keeps the wsx PATH entry | `contract::installed_hooks_require_wsx_on_git_path` | 100 | `committed without wsx` (exit Some(0)) |
| Test input: `.husky/_/pre-push` stub removed | `contract::installed_hooks_coexist_with_relative_husky_hooks` | 100 | `fixture dispatch`: user pre-push log `[]` against the expected four lines |
| Test input: observing wsx removed from its PATH entry after install | same | 100 | `protected commit: no "is a protected branch, so wsx refuses direct commits on it" in wsx pre-commit: line 1: wsx: command not found` |

Semantic assessment: each target ran and failed on the assertion its control was meant to break. None failed through a build, fixture or unrelated fault. All selectors pass on the unmutated candidate. `src/git/replay.rs` hook policy is unchanged: the real evidence found no defect.

## Verification and lanes

Candidate revision for every lane: `9d93505282c372f2fada925f3fa31878c1d7df37`. Logs are in `target/gsd/11-04/`, which git ignores.

| Lane | Git (resolved, exec-path, sha256) | What ran | Result |
|---|---|---|---|
| Host | `/usr/bin/git` 2.56.1, `/usr/libexec/git-core`, `97b262a6...a423433`; rustc 1.99.1, nextest 0.9.148 | `scripts/check.sh all` | exit 0: 1837 passed, 27 skipped (384 s) |
| Host | same | the three new selectors, the two replay/publication controls, `contract::every_command_output_matches_its_schema`, `guard::report::tests::guard_doc_names_both_bypasses`, `exit::tests::exit_codes_doc_lists_every_class_and_kind`, `git diff --check -- README.md docs/guard.md docs/exit-codes.md` | each exit 0 |
| Pinned CI image `mcr.microsoft.com/devcontainers/rust:2.1.3-1-trixie` (image `sha256:269f7cd0...`) | `/usr/local/bin/git` 2.56.0, `/usr/local/libexec/git-core`, `413d8497...0090112` | `scripts/check-in-container.sh all` | exit 0: 1837 passed, 27 skipped (549 s) |
| Image parity | n/a | `scripts/assert-image-parity.sh` | exit 0, 4 job images match |
| Git 2.55.0 floor, inside the pinned CI image | `/usr/local/bin/git` 2.55.0 (`no commit associated with this build`, libcurl 7.88.1, OpenSSL 3.0.20, zlib 1.2.13), `/usr/local/libexec/git-core`, git, upload-pack and receive-pack all `ed0fff62c12b907f23517b7031d21fecb922db48e480b5b6445f1b63e6cd605c` | 11 exact selectors, one per command: the 3 new ones, `cut_runs_no_replay_hooks_defined_in_configuration`, `cut_publish_still_runs_the_reference_transaction_hook`, `installed_hook_refuses_a_protected_commit`, the three 11-02 pre-commit selectors and both 11-03 `install_hooks::` selectors | each exit 0, `1 test run: 1 passed` |
| Actual Husky 9.1.7 | n/a | not run | unavailable (see below) |

**Git 2.55.0 provenance.** The binary is the Git 2.55.0 tree from the locally present, digest-identified `mcr.microsoft.com/devcontainers/rust:2.0.13-1-bookworm` image (`sha256:4b356e56d256b8e835c7e08b2aef302cc92b7c459e5705ac36a6e6d090955f00`). The devcontainers git feature built it from the release source. `target/gsd/11-04/lane255.sh` copied it into a throwaway pinned-image container over the image's `/usr/local` Git, with the checkout read-only and the same target and registry volumes as `check-in-container.sh`. It recorded `git version --build-options`, the exec path and the fingerprints under `PATH=/usr/local/bin:/usr/bin:/bin`, the harness's hermetic PATH, then ran each selector. This is a real Git 2.55.0, not a version wrapper. It is not the Phase 10.1 signed-release build: the fingerprints differ (`4dd386d3...` and `f89b460c...` there). I also downloaded `git-2.55.0.tar.xz` from kernel.org into scratch. Its SHA-256 matched the 10.1-recorded `457fdb04...505357`, but I did not build it: the pinned image lacks zlib headers, and installing them would be a package install the executor rules do not allow. The tarball was deleted.

**Local heavy-run bypass.** The bash guard routes `scripts/check-in-container.sh` to `mac-run`. `ssh mac` failed (`Could not resolve hostname`), and OPERATIONS.md lists the Mac runner as retired. The pinned-image lane and the 2.55.0 lane therefore ran locally with `AGENTS_LOCAL_HEAVY=1`.

**Unavailable required lane: actual Husky.** No Husky 9.1.7 distribution exists on the host. The npm cache, home and `/opt` have none, and the repository documents no authorized provisioning route. No package was downloaded or installed. The gated selector fails closed: with `WSX_PHASE11_HUSKY_DIR` naming an empty directory it exits 100 with `the Husky lane needs .../husky-9.1.7.tgz.sha512 from the authorized provisioning` (`target/gsd/11-04/husky-unavailable.log`). Recovery: the operator provisions `husky-9.1.7.tgz` from the npm registry into a scratch directory and checks it against the registry's `dist.integrity`. They record its `sha512sum` as `husky-9.1.7.tgz.sha512` beside it, then run `WSX_PHASE11_HUSKY_DIR=<dir> scripts/check.sh test -E 'test(=contract::installed_hooks_coexist_with_relative_husky_hooks)'`. The test uses `node` from `WSX_PHASE11_NODE` or the caller's PATH; the host has node v26.15.0. **Phase verification stays open until this lane passes.** The gap is recorded in `.planning/WINDOWS.md` as `unrun-verify`.

**Review.** The implementation is unchanged in this plan. I reviewed the test signal against CONTRIBUTING's acceptance bar: four controls each fail on their intended assertion, assertions sit at the real Git process boundary, and no test greps implementation text. Independent external review of the phase is not done here and remains for the phase gate and PR.

## Decisions Made

- Observation logs are cleared only immediately before `wsx cut`. Ordinary steps are compared by increments, so each step's exact hook lines are asserted without resetting state.
- The unsafe push history (`feature/leak`) and the scratch remote are made before any hook exists, so the setup itself cannot trigger or mask a hook.
- The Husky lane takes the release tarball plus a recorded digest, not an unpacked directory. The test extracts and runs exactly the fingerprinted artifact. A digest recorded at provisioning is the reference, because the test must not touch the network.

## Deviations from Plan

1. **[Scope] No production change.** `files_modified` lists only tests and docs, and no defect was found. The Task 1 and Task 2 commits are `test(11-04)` with RED shown by mutation, as in 11-03. The phase-end TDD review will flag the missing GREEN commit as advisory.
2. **[Rule 1 - Test] Push assertions hardened** (`4206f28`). The first dispatch counterexample failed through an index panic (`user_lines[0]` on an empty log). The assertions now compare whole logs, and the rerun fails on the marker assertion.
3. **[Lane] Git 2.55.0 from the bookworm devcontainer image**, not the 10.1 signed-release build. See the provenance note.
4. **[Lane] Actual Husky not run**, so the required lane is unavailable. See above.
5. **[Docs] `docs/guard.md` retitled "The commit and push guards".** Its pre-push sections moved one heading level down. The Bypasses section now says `wsx pre-commit` does not read `WSX_SKIP` and gives `git commit --no-verify` as Git's commit bypass. Verified in `src/cli/mod.rs`: only pre-push reads `WSX_SKIP`.

**Total deviations:** 1 rule-1 test fix, 2 lane deviations, plus scope and docs notes. **Impact:** no scope creep. One required lane (actual Husky) remains open for the verifier.

## Issues Encountered

- `scripts/check-in-container.sh` was blocked by the host guard. I used the documented `AGENTS_LOCAL_HEAVY=1` bypass because the Mac was unreachable.
- A scratch probe commit needed the Co-Authored-By trailer to pass the Bash hook.

## Known Stubs

None. The actual-Husky branch of the test is implemented and runs when its input is provided. It is not a stub, but it is unverified.

## Threat Flags

None. The tests add fixture-only scripts under scenario TempDirs. T-11-10: real Git resolves the plain `wsx`, and the operation fails without it. T-11-11: the same configuration counts active ordinary and zero replay invocations. T-11-12: only fixture-owned operands and local scratch payloads are logged. T-11-SC: nothing was installed, and the Husky lane needs a pre-provisioned, digest-checked artifact.

## User Setup Required

To close the phase's actual-Husky lane, the operator must provision a Husky 9.1.7 release as described above.

## Next Phase Readiness

All four plans of phase 11 are complete. Phase verification can proceed. Every required lane except actual Husky has evidence. For the Git 2.55.0 lane, the verifier must decide whether the devcontainer-image build is acceptable provenance.

## Self-Check: PASSED

- Files present: tests/harness/contract.rs, docs/guard.md, docs/exit-codes.md, README.md
- Commits on HEAD: 51239b7, 327e202, 4206f28, 9d93505
- `scripts/check.sh all` exit 0 and `scripts/check-in-container.sh all` exit 0 on 9d93505

---
*Phase: 11-commit-guard-and-hook-installation*
*Completed: 2026-12-16*
