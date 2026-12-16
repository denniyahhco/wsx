---
phase: 11-commit-guard-and-hook-installation
verified: 2026-12-16T19:55:54Z
status: gaps_found
score: 14/16 must-haves verified
covered_files:
  - .planning/phases/11-commit-guard-and-hook-installation/11-01-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-01-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-02-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-02-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-03-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-03-SUMMARY.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-04-PLAN.md
  - .planning/phases/11-commit-guard-and-hook-installation/11-04-SUMMARY.md
  - README.md
  - docs/exit-codes.md
  - docs/guard.md
  - docs/json/README.md
  - docs/json/install-hooks.v1.schema.json
  - docs/json/pre-commit.v1.schema.json
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/exit.rs
  - src/git/config.rs
  - src/git/mod.rs
  - src/git/refs.rs
  - src/git/replay.rs
  - src/git/worktrees.rs
  - src/guard/mod.rs
  - src/guard/pre_commit.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/hooks.rs
  - tests/harness/install_hooks.rs
  - tests/harness/main.rs
  - tests/harness/oracle.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
covered_digest: "v4:sha256:c36050a856cfe3f521190620f32bf5ceca2fc54fa364d5dc3ecdc9eb22d8da79"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "SC1 / 11-01: A second `wsx install-hooks` run changes nothing and `--uninstall` removes only wsx's entries (an exact registration reinstalls unchanged and can be uninstalled as a unit), from anywhere in the repository"
    status: failed
    reason: >-
      CR-01, reproduced against target/debug/wsx built from HEAD 263f151 (code identical to 9d93505).
      From a subdirectory of the main worktree, wsx misreads its own exact registration as four
      `other_origin` conflicts. Reinstall and `--uninstall` both exit 1, and the advice tells the user
      to `git config --unset-all` wsx's own correct records. The same commands succeed at the worktree
      root. 11-01's plan action requires common-config selection "including from a subdirectory", the
      goal says "in any repo", and no test runs the installer from a subdirectory.
    artifacts:
      - path: src/git/config.rs
        issue: "reserved_hook_records runs `git config --show-origin` in the invoking cwd and resolves the relative origin `file:.git/config` with is_own_file(origin, cwd, ...). From <root>/sub/deep that resolves to a path that does not exist, so every record gets own=false (lines ~605-665; register_hooks line 566)"
      - path: src/cli/mod.rs
        issue: "install_hooks_here passes the raw canonical cwd to register_hooks (line ~1004)"
      - path: tests/harness/install_hooks.rs
        issue: "No scenario runs install, reinstall or --uninstall from a nested subdirectory of the main worktree"
    missing:
      - "Resolve relative config origins against the directory Git resolves them from, for example run the classifying read at the worktree toplevel (the git dir for a bare repository), as Repo::read_config already does"
      - "Regression scenario in install_hooks::registration_respects_exact_keys_and_origins: install, reinstall and --uninstall from a nested subdirectory of WORK, asserting installed, already_installed and uninstalled, and shown to fail on the current code"
      - "After the fix, correct the 11-01 and 11-03 SUMMARY `requirements-completed` lists, which still claim HOOK-01 although REQUIREMENTS.md keeps it Pending"
human_verification:
  - test: "Provision a Husky 9.1.7 release (husky-9.1.7.tgz checked against the npm registry's dist.integrity, with its sha512sum recorded as husky-9.1.7.tgz.sha512 beside it) through an authorized route, then run WSX_PHASE11_HUSKY_DIR=<dir> scripts/check.sh test -E 'test(=contract::installed_hooks_coexist_with_relative_husky_hooks)'"
    expected: "Exit 0, with both the Husky user markers and the wsx markers present for refused and clean commits and pushes through the dispatch that the real Husky initializer generates"
    why_human: "11-04 makes this a required lane ('A network-free fixture pass alone leaves phase verification open'). It needs a package acquisition that no executor or verifier is authorized to make. The fixture lane passes (exit 0, re-run by the verifier). WINDOWS.md row 10 (unrun-verify) tracks it"
  - test: "Decide whether the Git 2.55.0 floor lane's provenance is acceptable: the devcontainer-feature build from mcr.microsoft.com/devcontainers/rust:2.0.13-1-bookworm (sha256 ed0fff62...), not the Phase 10.1 signed-release build"
    expected: "Operator accepts it, or a lane is rerun with the 10.1 signed-release build"
    why_human: "The verifier confirmed target/gsd/11-04/git255-lane: git-identity.log reports 'git version 2.55.0', all 11 selectors exit 0 at 9d93505, and src/ and tests/ are unchanged since then. Whether this provenance is acceptable is a policy call"
  - test: "Decide whether GUARD-05 ('refuses any commit made directly on the integration branch') covers merge commits. Either register pre-merge-commit (which would need checking against wsx's own landing flow) or record the exclusion in CONTEXT and docs/guard.md § Limits (WR-01)"
    expected: "A recorded decision. Today `git merge --no-ff feat` on a protected main creates a merge commit with no wsx check (reproduced, exit 0)"
    why_human: "The requirement text and SC4 ('while staged') read as `git commit`; whether merges belong in scope is a design choice the verifier cannot make"
---

# Phase 11: Commit guard and hook installation verification report

**Phase goal:** One command arms wsx's commit and push guards in any repo next to the user's existing hooks, and a commit that puts personal paths on a shared or PR branch, or lands directly on a protected branch, is refused while still staged.
**Verified:** 2026-12-16T19:55:54Z, HEAD 263f151 (src/ and tests/ identical to 5f6cad7 and 9d93505)
**Status:** gaps_found
**Re-verification:** No. This is the initial verification.

## Goal achievement

### Observable truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: install registers both config hooks and writes no tracked or hook file. A second run changes nothing, and `--uninstall` removes only wsx's entries. Concurrency is safe, and the floor applies before writes | ✗ FAILED | At the worktree root and in linked worktrees, every part holds (the 11-03 selectors pass). From `<root>/sub/deep`, reinstall and `--uninstall` both exit 1 with four `other_origin` conflicts on wsx's own records (verifier reproduction, CR-01). Reinstall also fails right after a successful install from that subdirectory |
| 2 | SC2: with a global `core.hooksPath` hook, and with Husky in a variant, a real commit and push run both hooks. Appended args are tolerated and refusals are attributed to wsx | ? UNCERTAIN | Global hooks: `contract::installed_hooks_coexist_during_commit_push_and_cut` exit 0. Relative `.husky/_` fixture: exit 0. The actual Husky 9.1.7 lane, which 11-04 makes required, was never run (human item 1) |
| 3 | SC3: personal paths are refused on integration, `main` and a branch with a cut record, and allowed on the workspace and a real `wsx new` branch. A PR-like name is judged by its record | ✓ VERIFIED | `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches` exit 0. It covers the branch before and after the cut, a real `wsx new feature/new-x` and `rec/*` near matches |
| 4 | SC4: a direct commit on integration or the remote default is refused while staged and names `git switch -c <branch>`. `wsx.protectedBranches` replaces the list, and an empty value allows `main` | ✓ VERIFIED | `contract::pre_commit_protects_exact_branches` and `contract::installed_hook_refuses_a_protected_commit` exit 0. A verifier commit from a subdirectory on protected `main` was refused (exit 1), HEAD did not move, and the file stayed staged. The merge-commit scope is human item 3 |
| 5 | SC5: making either check always pass or always refuse fails at least one scenario | ✓ VERIFIED | The verifier ran 4 mutations of `src/guard/pre_commit.rs` in a scratch copy. Each selector exited 100 on its behavioral assertion (table below), and the unmutated scratch baseline exited 0 |
| 6 | 11-01: only the Git process's runtime PATH selects `wsx`, and pre-push still gets its operands and rows | ✓ VERIFIED | The coexist test asserts identical operands and full ref streams for both families (wsx argc 3), exit 0 |
| 7 | 11-01/HOOK-03: on Git below 2.55, both installer forms fail before effects and report the full suffixed version | ✓ VERIFIED | `git_compatibility_refuses_before_effects` exit 0. 11-01 mutations A, B and C show the call-log and before/after controls bite |
| 8 | 11-01: both new commands conform to the versioned result and error contract | ✓ VERIFIED | `contract::every_command_output_matches_its_schema` and `contract::every_command_has_a_pinned_schema` exit 0 |
| 9 | 11-02: the guard reads Git's selected index (temporary commit index, both sides of a rename), and unreadable or corrupt input refuses | ✓ VERIFIED | `contract::pre_commit_checks_gits_selected_index` exit 0. `Repo::commit_staged_paths` keeps `GIT_INDEX_FILE` (src/git/worktrees.rs:298-306) |
| 10 | 11-02: the protected message wins when both rules apply, and a retry after switching re-evaluates the destination | ✓ VERIFIED | Under the protected-always-allow mutation, the personal selector failed at the precedence assertion (`personal_paths` != `protected_branch`, contract.rs:2026). So the assertion is live |
| 11 | 11-03: conflicts are attributed by key, scope and origin, and user hooks, policy and other files are preserved | ✓ VERIFIED | `install_hooks::registration_respects_exact_keys_and_origins` exit 0 (from root and linked worktrees only, see truth 1) |
| 12 | 11-03: linked-worktree installers and native `git config` writers contend for the same lock in both directions | ✓ VERIFIED | `install_hooks::registration_serializes_and_rolls_back` exit 0 |
| 13 | 11-03: races and failed candidate edits leave a complete registration or none | ✓ VERIFIED | Same selector, exit 0. 11-03 mutations T2-M1 to T2-M4 recorded |
| 14 | 11-04: with no `wsx` on Git's PATH the operation is refused and staging kept, and restoring PATH allows it | ✓ VERIFIED | `contract::installed_hooks_require_wsx_on_git_path` exit 0 |
| 15 | 11-04: real installed-hook cut replays at least one commit with zero pre-commit invocations, while ordinary commits and publication run hooks | ✓ VERIFIED | `contract::installed_hooks_coexist_during_commit_push_and_cut` and `contract::cut_runs_no_replay_hooks_defined_in_configuration` exit 0. `--no-verify` is present in src/git/replay.rs:323 |
| 16 | 11-04: users can identify the registration, diagnose collisions and PATH, and recover from either refusal (docs) | ✓ VERIFIED | docs/guard.md covers the installer, ownership, both remediation choices, the lock, PATH, the floor, protected and personal rules, and bypasses. The README links to it. Caveats: the collision advice is wrong in the CR-01 case, and the "only them" claim is contradicted by WR-04 |

**Score:** 14/16 truths verified (0 present but behavior-unverified, 1 failed, 1 uncertain)

### Decision mutations (verifier-run, SC5)

These ran in a scratch copy of the tracked tree (`/var/tmp`, separate target dir). The worktree source was not touched, and the scratch copy was removed afterwards.

| Mutation | Selector | Exit | Failing assertion |
|---|---|---|---|
| Baseline (unmutated scratch) | `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches` | 0 | n/a |
| Protected always-allow (`if false && protected_set…`) | `contract::pre_commit_protects_exact_branches` | 100 | contract.rs:1525 "develop … is not a protected branch …" Some(0) != Some(1) |
| same | `contract::installed_hook_refuses_a_protected_commit` | 100 | contract.rs:1183 "trunk is not a protected branch" Some(0) != Some(1) |
| same | `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches` | 100 | contract.rs:2026 `personal_paths` != `protected_branch` (precedence) |
| Protected always-refuse (`if true \|\| …`) | `contract::pre_commit_protects_exact_branches` | 100 | contract.rs:1420 "forkmain is a protected branch" (clean control refused) |
| Personal always-allow (`filter(false && …)`) | `contract::pre_commit_refuses_personal_paths_on_shared_and_cut_branches` | 100 | contract.rs:1818 "develop … carries no personal path" Some(0) != Some(1) |
| Personal always-refuse (`filter(true \|\| …)`) | same | 100 | contract.rs:1420 "clean develop … must not carry personal paths" (clean control refused) |

### Required artifacts

| Artifact | Expected | Status | Details |
|---|---|---|---|
| `src/cli/commands.rs` | pre-commit and install-hooks entries | ✓ VERIFIED | `CommandId::PreCommit` and `InstallHooks` are dispatched in src/cli/mod.rs:65-66 |
| `src/git/config.rs` | registration and atomic update | ⚠️ DEFECTIVE | Substantive and wired, but has the CR-01 origin-resolution defect |
| `src/guard/pre_commit.rs` | protected-first decision and personal paths | ✓ VERIFIED | Reached from `pre_commit_here` (src/cli/mod.rs:941-948) |
| `src/model/mod.rs` | protected set and policy identities | ✓ VERIFIED | `protected_set` is used by the guard at pre_commit.rs:96 |
| `src/git/worktrees.rs` | selected-index read | ✓ VERIFIED | `commit_staged_paths` |
| `tests/harness/contract.rs`, `tests/harness/install_hooks.rs`, `tests/cli.rs` | tracers, matrix, version gate | ✓ VERIFIED | All named selectors run and pass |
| `docs/json/pre-commit.v1.schema.json`, `docs/json/install-hooks.v1.schema.json` | pinned schemas | ✓ VERIFIED | Pinned schema gate passes |
| `docs/guard.md`, `docs/exit-codes.md`, `README.md` | user contract | ✓ VERIFIED | Present and linked (WR-04 doc mismatch noted) |

`gsd-tools verify.artifacts`: 6/6, 4/4, 2/2 and 4/4 passed.

### Key link verification

`gsd-tools verify.key-links` reported most links "Target not referenced in source". It searches for literal path strings, which Rust module paths don't contain. Each link was checked by hand:

| From | To | Via | Status | Details |
|---|---|---|---|---|
| src/cli/mod.rs | src/git/config.rs | install/uninstall share one transaction after the floor | ✓ WIRED | `install_hooks_here` calls `git.register_hooks(&cwd, change)`. The floor comes first, shown by the call log in `git_compatibility_refuses_before_effects` |
| src/cli/mod.rs | src/guard | PATH dispatch runs the pre-commit decision | ✓ WIRED | `run_pre_commit` calls `pre_commit_here`, which calls `guard::pre_commit::run` |
| src/cli/commands.rs | tests/harness/contract.rs | exhaustive schema gates | ✓ WIRED | Schema selectors pass |
| src/guard | src/model | protected and personal applicability | ✓ WIRED | `model::protected_set` and `model::resolve` |
| src/guard | src/git/worktrees.rs | selected index | ✓ WIRED | `repo.commit_staged_paths` |
| src/guard | src/cut/record.rs | exact record identity | ✓ WIRED | `record::record_ref` and `repo.exact_ref` (pre_commit.rs:164-170) |
| src/git/config.rs | tests/harness/install_hooks.rs | black-box ownership and publication | ✓ WIRED | Selectors pass |
| tests/harness/contract.rs | src/cli/mod.rs and src/git/replay.rs | installed commands, replay suppression | ✓ WIRED | Coexist selector passes. The 11-04 `--no-verify` removal mutation was recorded as caught |

### Behavioral spot-checks

| Behavior | Command | Result | Status |
|---|---|---|---|
| 12 named selectors and the Husky fixture lane (`env -u WSX_PHASE11_HUSKY_DIR`) | `scripts/check.sh test -E 'test(=<name>)'`, one per command | Each exit 0, "1 test run: 1 passed" | ✓ PASS |
| Full gate | the orchestrator's `scripts/check.sh all` log, /tmp/gsd11-orch/gate.log | "1837 passed, 27 skipped", "==> check.sh: all OK", TEST_EXIT=0. Code unchanged since that run | ✓ PASS (log inspected, not rerun) |
| Install, reinstall and uninstall from a subdirectory | built binary in a scratch repo | root install 0, root reinstall 0, subdir reinstall 1, subdir uninstall 1, root uninstall 0, subdir install 0, subdir reinstall 1 | ✗ FAIL (CR-01) |
| Protected commit from a subdirectory | `git commit` in sub/deep on protected main | exit 1, HEAD unchanged, path still staged | ✓ PASS |
| Sibling hook `hook.wsx-pre-commit.lint` | `wsx install-hooks` | exit 1, two `foreign` conflicts | ⚠️ WR-04 confirmed |
| Merge commit on protected main | `git merge --no-ff feat` | exit 0, merge commit created, no wsx check | ⚠️ WR-01 confirmed (human item 3) |
| Git 2.55.0 lane evidence | target/gsd/11-04/git255-lane | identity 2.55.0 (ed0fff62…), 11/11 selectors 0, head 9d93505 | ✓ PASS (provenance is human item 2) |

### Probe execution

No probes are declared and none exist under `scripts/*/tests/probe-*.sh`. This step does not apply.

### Requirements coverage

| Requirement | Source plan | Status | Evidence |
|---|---|---|---|
| GUARD-04 | 11-02, 11-04 | ✓ SATISFIED | Truths 3, 9 and 10, plus the personal mutations |
| GUARD-05 | 11-01, 11-02, 11-04 | ✓ SATISFIED for `git commit` | Truths 4 and 5. Merge scope is human item 3 |
| HOOK-01 | 11-01, 11-03, 11-04 | ✗ BLOCKED | CR-01 breaks idempotent reinstall and uninstall from a subdirectory, and the actual Husky lane is open. REQUIREMENTS.md keeps it Pending, which is correct. The 11-01 and 11-03 SUMMARY `requirements-completed` lists still claim HOOK-01 |
| HOOK-02 | 11-01, 11-04 | ✓ SATISFIED | Truths 2 (global part), 6 and 14 |
| HOOK-03 | 11-01, 11-04 | ✓ SATISFIED | Truth 7 |

No requirement is orphaned. REQUIREMENTS.md maps exactly these five IDs to Phase 11, and every one appears in a plan's `requirements`.

### Anti-patterns found

| File | Line | Pattern | Severity | Impact |
|---|---|---|---|---|
| (phase diff 7fdadd1b..HEAD) | n/a | TBD/FIXME/XXX/TODO/HACK/todo!/unimplemented! | n/a | None found |
| src/git/config.rs | ~605-665 | Relative origin resolved against the invoking cwd | 🛑 Blocker | CR-01, truth 1 |
| src/git/config.rs | 429 | Reserved regex `^hook\.wsx-pre-(commit\|push)\.` matches dotted sibling hook names | ⚠️ Warning | WR-04: refuses a different user hook and contradicts "only them" in docs/guard.md. Reproduced |
| docs/guard.md | 188 | Limits omits merge, am and sequencer commits | ⚠️ Warning | WR-01, human item 3. Reproduced |
| src/model/mod.rs | 392-412 | `cut_record_invalid` recovery suggests `wsx cut --force` for an unknown version | ⚠️ Warning | WR-02: unreachable recovery advice. Code-read only, not reproduced |
| src/git/config.rs | 816-891 | No signal cleanup for the held `config.lock` | ⚠️ Warning | WR-03: a Ctrl-C during install can leave a stale lock. Code-read only |
| .planning/…/11-01-SUMMARY.md, 11-03-SUMMARY.md | frontmatter | `requirements-completed` includes HOOK-01 | ℹ️ Info | Overstates completion. REQUIREMENTS.md is correct |

IN-01 to IN-04 from 11-REVIEW.md are info-level and don't affect any must-have.

### Human verification required

1. **Actual Husky 9.1.7 lane.** Provision the release by an authorized route and run `WSX_PHASE11_HUSKY_DIR=<dir> scripts/check.sh test -E 'test(=contract::installed_hooks_coexist_with_relative_husky_hooks)'`. Expected: exit 0 with both marker families. 11-04 makes this lane required.
2. **Git 2.55.0 provenance.** Accept the bookworm devcontainer build (`ed0fff62…`) as the floor lane, or rerun with the 10.1 signed-release build.
3. **Merge-commit scope (WR-01).** Decide whether GUARD-05 covers `git merge` commits on protected branches. Today they pass unchecked. Record the decision in CONTEXT and docs.

### Gaps summary

One root cause blocks the goal. `wsx install-hooks` classifies ownership with `git config --show-origin` output resolved against the invoking directory, but Git prints the main worktree's config origin relative to the worktree root. Run from any subdirectory of a normal checkout, the installer treats its own correct registration as foreign. Reinstall stops being idempotent, `--uninstall` cannot run, and the diagnostic tells the user to delete wsx's records by hand. Linked worktrees and bare repositories are not affected (absolute origins), and the commit guard itself works from subdirectories. The defect contradicts SC1 ("a second run changes nothing", "`--uninstall` removes only WSX's entries"), the 11-01 plan's explicit subdirectory requirement and the goal's "in any repo". No test runs the installer from a subdirectory, which is why the green suite missed it. The fix and regression test are small (see `gaps` and 11-REVIEW.md CR-01).

Separately, HOOK-01 cannot close until the operator provisions the actual Husky lane (human item 1). The process defect in 11-01 (96e5d36 broke four IF-02 registry tests, fixed in 531a201 before any push) left no residue: the full gate is green.

---

_Verified: 2026-12-16T19:55:54Z_
_Verifier: Claude (gsd-verifier)_
