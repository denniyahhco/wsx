---
phase: 11-commit-guard-and-hook-installation
plan: "03"
subsystem: cli
tags: [install-hooks, git-config, config-lock, linked-worktrees, rollback, conflict-ownership]
status: complete

requires:
  - phase: 11-01
    provides: wsx install-hooks transaction (common-dir read, exclusive <target>.lock, origin-aware classifying read, private candidate edited by git, one lock-to-target rename)
provides:
  - Black-box ownership matrix for the four reserved hook records across every config origin git reads in the invoking worktree
  - Proof that wsx and native git config writers serialize on the same common-config lock in both directions, from linked worktrees
  - Rollback and race evidence for wsx install-hooks: no partial snapshot, no lost native edit, no foreign lock touched, no owned leftovers
affects: [11-04]

actuals:
  tokens: 17000
  tasks: 2
  commits: 2
plan_head_before: 89942f1f3508f576f1398ae73f9fb7e4be590456
plan_head_after: a51ed69eee16fa0892c425488e0eb3033c59eac7

tech-stack:
  added: []
  patterns:
    - "Scoped fixture git wrapper for wsx children: per-child variables hold the common-dir read or the second candidate edit at a file barrier, or fail an edit or the classifying read; never a production switch"
    - "Native-writer barrier: the common config replaced by a FIFO while wsx is held after discovery, so git's section writer holds its real lock while blocked opening the file"
    - "Config evidence without values: file state compared as dev, inode, mode and an FNV hash; every non-wsx value under a reserved name carries FOREIGN-VALUE and both wsx streams are checked for it"

key-files:
  created:
    - tests/harness/install_hooks.rs
  modified:
    - tests/harness/main.rs

key-decisions:
  - "No production change: both task behaviors already held after 11-01, so RED was shown by six in-place mutations of src/git/config.rs, each reverted with git diff --quiet src/ confirmed"
  - "Collision scope is the invoking worktree's effective config: a conditional include or config.worktree record refuses only from the worktree that sees it, and a sibling makes its no-op"
  - "A malformed include fails at wsx's first repository read (rev-parse --git-common-dir), so read-error versus no-match discrimination of the classifying read itself is proven with the wrapper (exit 1 with a message, exit 1 with output)"

patterns-established:
  - "Lane helpers for config-lock tests: hold wsx between candidate edits, read reserved records with one git config call per snapshot, require the whole registration or none"

requirements-completed: [HOOK-01]

coverage:
  - id: D1
    description: "Exact registration ownership: absent/exact/partial/altered/empty/valueless/duplicate/extra-event/enabled/parallel for both verbs, case normalization, other-origin conflicts (include, global, system, both command forms, config.worktree, conditional include), no-op and conflict keep config bytes, inode and mode, no value printed"
    requirement: "HOOK-01"
    verification:
      - kind: integration
        ref: "tests/harness/install_hooks.rs#install_hooks::registration_respects_exact_keys_and_origins"
        status: pass
    human_judgment: false
  - id: D2
    description: "Locking both directions from linked worktrees (plain and symlinked common config), WSX races in winner/loser order, rollback of a failed second candidate edit for both verbs, foreign lock kept, failed classifying read is git_failed"
    requirement: "HOOK-01"
    verification:
      - kind: integration
        ref: "tests/harness/install_hooks.rs#install_hooks::registration_serializes_and_rolls_back"
        status: pass
    human_judgment: false
  - id: D3
    description: "Behaviour on real Git 2.55.0 and in the pinned container lane"
    verification: []
    human_judgment: true
    rationale: "Only the host lane (Git 2.56.1) ran for this plan; the 2.55.0 and container lanes belong to 11-04's runtime lanes and are unverified here"

duration: 14min
completed: 2026-12-16
---

# Phase 11 Plan 03: Registration Ownership and Config Locking Summary

**Two black-box tests pin `wsx install-hooks` ownership of the four reserved records across every config origin, and show wsx and real `git config` writers serialize on the same common-config lock in both directions with complete-or-none snapshots and clean rollback.**

## Performance

- **Duration:** about 14 min of execution (2026-12-16T18:32:07Z to 18:46Z), after context reading
- **Tasks:** 2 of 2
- **Files modified:** 2 (one created)

## Accomplishments

- `install_hooks::registration_respects_exact_keys_and_origins` covers the ownership matrix for both verbs. Install and uninstall each run twice. A third-party hook, Git's event-level `hook.pre-commit.enabled`, a case-distinct `hook.WSX-pre-commit` subsection and native edits made after installation all survive.
- `install_hooks::registration_serializes_and_rolls_back` covers both lock-contention directions from linked worktrees, three WSX races, rollback of a failed edit for both verbs, a foreign lock and a symlinked common config.
- No production code changed. Six mutations of `src/git/config.rs` showed that each assertion family fails for its intended reason.

## Task Commits

1. **Task 1: Verify exact registration ownership and conflict handling**: `b98237b` (test). No production change. RED shown by mutation.
2. **Task 2: Prove linked-worktree locking, race outcomes and rollback**: `a51ed69` (test). No production change. RED shown by mutation.

## Ownership matrix (Task 1)

| State | Install | Uninstall |
|---|---|---|
| Absent | `installed`, then `already_installed` (bytes, inode and mode unchanged) from `work` and from a linked worktree | `not_installed`, config unchanged |
| Exact, any case of the outer section or variable (`[HOOK "wsx-pre-commit"] COMMAND = ...`) | `already_installed`, unchanged | `uninstalled`, other records kept |
| One record, three records | refused, every present record `partial` | same |
| Altered command, empty event, valueless event | refused, that key `foreign` | same |
| Duplicate exact event | refused, `repeated` | same |
| Extra event, `.enabled`, `.parallel` | refused, `foreign` | same |

Every refusal exits 1 with `refusal.kind conflict` and `lock null`. It names each key with scope `local` and origin `file:.git/config`, plus the advice `git config --unset-all <key>` and `then run wsx install-hooks[ --uninstall] again`. The config file state is unchanged and no lock or candidate is left.

**Other origins.** Each was run from an absent and from an installed registration, with both verbs. Every case refused with exactly one record:

| Source | Invoking worktree | Scope / origin reported | Conflict |
|---|---|---|---|
| Relative `include.path = wsx-extra.inc` | `work` | `local` / `file:.git/wsx-extra.inc` | `other_origin` |
| Global `$HOME/.gitconfig` | `work` | `global` / `file:<home>/.gitconfig` | `other_origin` |
| System (`GIT_CONFIG_SYSTEM`, `GIT_CONFIG_NOSYSTEM` removed for that child) | `work` | `system` / `file:<path>` | `other_origin` |
| `GIT_CONFIG_COUNT`/`KEY_0`/`VALUE_0` | `work` | `command` / `command line:` | `other_origin` |
| `GIT_CONFIG_PARAMETERS` with a foreign `enabled` value | `work` | `command` / `command line:` | `foreign` |
| `config.worktree` of `wtconf` (`extensions.worktreeConfig`) | `wtconf` | `worktree` / `file:<common>/worktrees/wtconf/config.worktree` | `other_origin` |
| `includeIf.onbranch:wt/trigger.path` with a foreign value | `trigger` | `local` / `file:<common>/wsx-cond.inc` | `foreign` |

For the two worktree-dependent sources, the ordinary `sibling` worktree made its no-op (`already_installed` or `not_installed`) and left the config unchanged. Every origin file kept its bytes, inode and mode. Neither stream of any run contained `FOREIGN-VALUE`.

**Read errors.** A malformed included file makes both verbs exit 6 (`git_failed`), with the file named and nothing left behind. The failure comes from wsx's first repository read (`git rev-parse --git-common-dir`), because every git process reads the include. The classifying read's own discrimination is therefore covered by the wrapper in Task 2.

## Lock paths, effective scope and lanes (Task 2)

- **Lock.** `<common>/config.lock` for a plain config. For a symlinked config it is `<target>.lock`, here `shared-config/config.lock` beside the target. wsx and git resolve the same path.
- **WSX wins (plain and symlinked, install then uninstall).** A wrapped run in `lane-a` is held at the `edit2` barrier after the wrapper logged `edit 1 changed the candidate`.
  - During the hold, the live config is unchanged and a single `git config --get-regexp` read from `lane-b` shows the old complete state.
  - `git config --local wsx-native.<action> kept` from `lane-b` exits non-zero with `could not lock config file`. wsx's lock keeps its inode.
  - After release, wsx publishes and the lock is gone. The mode stays 0640 and no candidate is left. The native retry exits 0 and both native edits survive.
  - In the symlinked lane, `<common>/config` is still a symlink to the same target afterwards.
- **Native wins.** wsx is held at the `discover` barrier, after git answered `rev-parse --git-common-dir`. The config is then replaced by a FIFO (mode 0640), and `git config --file <common>/config --rename-section wsx-probe wsx-probe-renamed` runs from outside the repository. That writer creates `config.lock` and blocks opening the FIFO.
  - Once released, wsx refuses with exit 1, `refusal.kind locked` and `refusal.lock = <common>/config.lock`. The refusal says another git process is changing the config and to run `wsx install-hooks` again once it finishes. It arrived well under the 5 s bound.
  - The native lock keeps its inode and git is still waiting.
  - Fed the original bytes, git exits 0 and publishes a regular file with mode 0640 and the renamed section.
  - A fresh wsx install succeeds and keeps `wsx-probe-renamed.section-key`.
- **WSX races (`lane-a` wins, `lane-b` loses).**

  | Case | Winner | Loser | Loser's retry |
  |---|---|---|---|
  | Uninstall first | `uninstalled` | `locked` | `installed` |
  | Install first | `installed` | `locked` | `uninstalled` |
  | Duplicate install | `installed` | `locked` | `already_installed`, config identity unchanged |

  In every case the loser leaves the winner's lock alone, and every snapshot is the whole registration or none.
- **Rollback.** `WSX_TEST_FAIL=edit2` made the second candidate edit fail after the first had changed the candidate, once for uninstall from installed and once for install from absent.
  - Both runs exit 6 with `git_failed` and the wrapper's message.
  - The live config keeps its bytes, inode and mode, and the registration is unchanged.
  - The hidden `.git/hooks/pre-commit`, the tracked `.githooks/pre-commit`, `lane-a`'s `config.worktree` and `work`'s status are unchanged.
  - No `config.lock` and no `*.wsx-candidate-*` are left.
- **Foreign lock.** The test writes its own `config.lock`. Both verbs refuse as `locked`, and the lock keeps its inode and bytes. Once the test (its holder) removes it, the retry installs.
- **Classifying read.** The wrapper makes the read exit 1 in two ways: with a message (`stderr`), or with a record and no message (`output`). Both runs exit 6 with `git_failed`. The config is unchanged, the registration stays installed and nothing is left.

## RED evidence (mutations, host lane)

Each mutation was applied in place to `src/git/config.rs` with src/ clean at HEAD. Each was reverted with a path-scoped `git checkout -- src/git/config.rs`, and `git diff --quiet src/` was confirmed after every revert. JUnit reports and records are in `.gsd/tdd-evidence/11-03/`, which git ignores. Every record classified `RED_EVIDENCE_OK`.

| Mutation | Selector | Exit | Failing assertion |
|---|---|---|---|
| T1-A: drop the other-origin check (`if false && (scope != local \|\| !own)`) | `install_hooks::registration_respects_exact_keys_and_origins` | 100 | `Include (installed false, Install): the blocking records`: got `partial`, expected `other_origin` |
| T1-B: no duplicate counting (`seen[at] = 1`) | same | 100 | `duplicate exact event (Install)`: exit Some(0) "already registered", expected 1 |
| T2-M1: copy the candidate onto the target after its first edit | `install_hooks::registration_serializes_and_rolls_back` | 100 | `plain Install: a snapshot that is neither the whole registration nor none` (one record visible) |
| T2-M2: lock `<target>.wsx-lock` instead of git's `<target>.lock` | same | 100 | `plain Install: no lock is held` (fails at the direct lock observation, before the native-writer assertion) |
| T2-M3: candidate kept on drop | same | 100 | `plain Install`: leftovers `["config.wsx-candidate-..."]` |
| T2-M4: publish the partial candidate when an edit fails | same | 100 | `failed Uninstall: the live config`: size, hash and mode differ (bytes not printed) |

The semantic assessment: each target ran and failed on the assertion its mutation was meant to break. None failed through a build, fixture or unrelated fault. Both selectors pass on the unmutated tree.

## Verification

| Command | Revision | Exit |
|---|---|---|
| `scripts/check.sh test -E 'test(=install_hooks::registration_respects_exact_keys_and_origins)'` | a51ed69 | 0 (0.87 s) |
| `scripts/check.sh test -E 'test(=install_hooks::registration_serializes_and_rolls_back)'` | a51ed69 | 0 (5.6 s) |
| `scripts/check.sh all` (fmt, clippy, test: 1834 passed, 27 skipped, 221 s) | a51ed69 | 0 |

- **Lane:** host, not the container. rustc 1.99.1 (58cf8f9c3 2026-10-13), cargo-nextest 0.9.148, Git `/usr/bin/git` 2.56.1 (`--exec-path` `/usr/libexec/git-core`). Real Git 2.55.0 and the container lane were not run and are unverified for this plan.
- **Graph:** `graphify-out/graph.json` was rebuilt at 1797446490 (after a51ed69's commit time 1797446482) and contains the new test nodes.
- **Process hygiene:** every child the tests start (wsx, native git, the FIFO writer) runs in its own process group and is killed and reaped on drop. Barriers have an 8 s wrapper limit and a 20 s test watchdog. No `harness-install_hooks-*` tree remained after the runs.

## TDD Gate Compliance

- RED commits: `b98237b` and `a51ed69` (`test(11-03)`). There is no GREEN (`feat`/`fix`) commit, because 11-01 had already implemented the behaviors and both selectors passed on first run. Per the plan ("When code from 11-01 already passes, force only the targeted disposition ... and require the expected failing assertion"), RED was shown by the six mutations above rather than by a failing committed test. The phase-end TDD review will flag the missing GREEN commit as advisory.

## Deviations from Plan

1. **[Scope] No production change.** `src/git/config.rs` is listed in `files_modified` but was not changed: no named fixture produced a behavior-specific RED against the 11-01 code.
2. **[Rule 3 - Test design] Read-error discrimination moved to the wrapper.** The malformed include cannot reach the classifying read, because `rev-parse` fails first. Task 2's wrapper therefore drives the read's two exit-1 failure shapes, and the malformed include stays in Task 1 as an end-to-end "never absent" control.
3. **[Process] Mutations ran in place, not in a scratch build.** src/ was clean at HEAD before every mutation, and each revert was confirmed with `git diff --quiet src/`. No uncommitted work was at risk: both test files were committed before the mutations.
4. **[Note] T2-M2 fails at the lock-existence check.** That check sits before the native-writer refusal assertion in the same lane, so that later assertion was not reached under this mutation. The native-writer refusal is still exercised in the passing runs, and the native-wins lane separately checks the lock path wsx refuses on.

**Total deviations:** 1 rule-3 test-design change, plus scope and process notes. **Impact:** no production change and no scope creep. Evidence is concentrated in two exact selectors.

## Issues Encountered

- A Bash hook required the `Co-Authored-By` trailer on scratch experiment commits too. I added it there.

## Known Stubs

None.

## Threat Flags

None. The plan adds tests only. T-11-07 and T-11-08 are exercised as planned, and T-11-09's retry and remediation diagnostic is asserted in the native-wins and foreign-lock lanes.

## User Setup Required

None.

## Next Phase Readiness

11-04 can rely on `install-hooks` ownership and locking as pinned here. The real Git 2.55.0 and container lanes remain open for 11-04's runtime verification.

## Self-Check: PASSED

- Files present: tests/harness/install_hooks.rs, tests/harness/main.rs
- Commits present on HEAD: b98237b, a51ed69
- `scripts/check.sh all` exit 0 on a51ed69

---
*Phase: 11-commit-guard-and-hook-installation*
*Completed: 2026-12-16*
