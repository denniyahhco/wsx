# Phase 11 — Commit guard and hook installation research

**Researched:** 2026-12-16

**Domain:** Git config hooks, repository-local config transactions, and staged commit policy

**Confidence:** HIGH on current WSX seams and the Git 2.56.1 observations. MEDIUM on the proposed transaction and Git-floor integration until the Phase 11 fixtures run.

<user_constraints>

## User Constraints (from CONTEXT.md)

### Locked Decisions

### Installed hooks and cut replay

- **D-01.** Use real Git 2.55 or later to install the hooks through `wsx install-hooks`. Drive ordinary `git commit` and `git push` and assert the expected WSX refusals. In the same scenario, run `wsx cut`, prove it replayed at least one commit, and observe zero invocations of the installed pre-commit guard during replay. Use the ordinary commit as the active control for the invocation observation. Retain the roadmap's coexistence checks for user hooks.

### Registration ownership

- **D-02.** Install both hooks when their registrations are absent. An exact, complete registration makes reinstall a successful no-op. Uninstall removes the exact registration and succeeds without changes if both registrations are absent. If the reserved registrations are partial or customized, either operation refuses without changing config, identifies the conflicting keys, and explains how to resolve them. Preserve concurrent unrelated config edits as required by HOOK-01.

### Executable lookup

- **D-03.** Register plain `wsx` commands that resolve through Git's runtime `PATH` and tolerate Git's appended arguments. Document the requirement for terminal, IDE, and CI Git processes. Exercise a real Git operation with `wsx` missing from the hook's `PATH` and assert that the hook failure stops the operation.

### Commit refusal precedence

- **D-04.** When both guards apply, report the protected-branch refusal first. Name the branch, confirm that the changes remain staged, and show `git switch -c <branch>`. On a subsequent commit, evaluate the applicable guards on the destination branch. Cover the overlap and exercise each guard independently, including controls where the other rule cannot cause the expected refusal.

### Agent Discretion

CONTEXT.md contains no corresponding section. The recommendations below identify choices still available to the planner.

### Deferred Work (OUT OF SCOPE)

- Refresh stale verification before milestone audit. Phase 10 UAT 12 and 54 remain deferred for milestone close.
- Stacked rebase holder detection remains tracked in WSX issue #82.

[VERIFIED: .planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md:13-58]

</user_constraints>

## Project Constraints (from AGENTS.md)

- Keep implementation in the Rust binary and its existing test harness. The frozen Python implementation is reference material. Git runs history-changing operations and WSX neither pushes nor prompts. The documented milestone target is Linux x86_64 with Git 2.55 or newer. Scope environment to child commands. [VERIFIED: CONTRIBUTING.md:3-15,136-151] [VERIFIED: CLAUDE.md:6-24,40-53]
- On the workspace branch, use phase-scoped commit subjects `type(NN-MM): ...`, put new ignore lines at the top of `.gitignore`, and place scripts intended for develop outside `scripts/workspace/`. [VERIFIED: AGENTS.md:1-15]
- Under the supplied operator instructions, use current scoped verification, fail proving controls for regression and guard claims, preserve unrelated work, use reversible choices, keep secrets out of command inputs and logs, bound probes, and clean scratch state. Follow GSD and Rust verification, use current-branch Graphify for relationships and find-docs for library and CLI behavior. Track attributable defects and log manual GSD corrections if they arise. Use the documented branch and publication procedure if closeout is authorized. Any future issue needs attribution, priority, and estimate. Commits require the exact model trailer and gate evidence. Optional plan reviews and external publication follow the operator authorization rules. [VERIFIED: operator-supplied AGENTS.md, Operating rules, Work and verification, Git and release gates, Workflow routing]
- Add behavioral RED controls, stable-boundary assertions and reason-specific failures. Run `scripts/check.sh all` and obtain independent review of the implementation and test signal. If dependency inputs change, the project also requires `scripts/check.sh deps`. The checked-in config policy is copied by `scripts/setup-repo.sh`. Its allowlist is an existing contributor setup concern. [VERIFIED: CONTRIBUTING.md:63-85,153-181] [VERIFIED: CLAUDE.md:16-24,43-51]

## Summary

Keep three responsibilities isolated in the implementation. Git selects and executes hooks. WSX installs its four repo-level registration values as one transaction and performs two read-only commit decisions. The current dispatcher, pre-push entry point, byte-oriented model, and replay boundary give the planner most of the necessary primitives. [VERIFIED: src/cli/commands.rs:67-86] [VERIFIED: src/cli/mod.rs:829-894] [VERIFIED: src/model/mod.rs:914-940] [VERIFIED: src/git/replay.rs:311-329] [CITED: https://git-scm.com/docs/git-hook]

The native Git writer holds a lock while it reads and replaces the config. Apply the same transaction boundary to both registrations and prove it against a native writer in a linked worktree. For commit policy, evaluate the exact branch's protected rules first. Resolve the authoritative workspace manifest and read Git's selected index only when the personal-path decision needs them. A Git path-limited commit can have different contents from persistent staging. [CITED: https://github.com/git/git/blob/v2.55.0/config.c#L2847-L2863] [VERIFIED: src/model/mod.rs:59-76] [VERIFIED: Git 2.56.1 scratch observations below]

**Primary recommendation**

Plan a registration transaction with installer-level failure and race controls, a separate pre-commit policy with independent guard controls, and a real-Git end-to-end scenario that connects both installed hooks, user hooks and existing cut replay. [VERIFIED: .planning/ROADMAP.md:591-607]

## Architectural Responsibility Map

| Capability | Primary tier | Secondary tier | Rationale |
|---|---|---|---|
| Registration and conflict detection | WSX Git adapter | Git config CLI and filesystem | Git interprets effective origins and edits a private candidate. The adapter owns the single locked publication. [CITED: https://git-scm.com/docs/git-config/2.55.0] |
| Hook selection, argv and stdin | Git runtime | WSX CLI | Git starts the commands through runtime PATH and supplies each event protocol. [CITED: https://git-scm.com/docs/git-hook] [CITED: https://git-scm.com/docs/githooks] |
| Protected branch and staged paths | WSX guard and model | Git refs and selected index | Reuse the exact branch, integration and byte-path readers. Keep refusal rendering at the CLI. [VERIFIED: src/git/worktrees.rs:375-396] [VERIFIED: src/model/mod.rs:821-841,914-940] |
| Replay suppression and publication | Existing cut workflow | Git children | Replay commits use `"--no-verify"`. Publication is tested independently. [VERIFIED: src/git/replay.rs:311-329] [VERIFIED: tests/harness/contract.rs:916-939] |

<phase_requirements>

## Phase Requirements

| ID | Description | Research support |
|---|---|---|
| GUARD-04 | Refuse staged personal paths on integration, main and recorded PR branches. Workspace and WSX-created work branches accept them. | Commit-selected index, workspace-tip policy, byte matching, exact record lookup and a same-name record/replay fixture. [VERIFIED: .planning/REQUIREMENTS.md:138] |
| GUARD-05 | Refuse direct commits on the integration branch or remote default. Replace defaults from the configured list, with an empty value disabling protection. Keep the changes staged and give the new-branch command. | Independent remote HEAD resolution, refusal precedence and controls that distinguish this rule from GUARD-04. [VERIFIED: .planning/REQUIREMENTS.md:139] |
| HOOK-01 | Install/uninstall only the repo-level registrations, coexist with user hooks and preserve concurrent config edits. | Common-config transaction, origin-aware ownership and linked-worktree races. [VERIFIED: .planning/REQUIREMENTS.md:143] |
| HOOK-02 | Use plain invocations and prove coexistence and WSX attribution in ordinary Git operations. | Exact argv, per-hook stdin and nonzero controls. [VERIFIED: .planning/REQUIREMENTS.md:144] |
| HOOK-03 | Refuse unsupported Git before repository changes and report full version and required floor. | Reuse the common version gate and extend the vendor-suffix and no-side-effect fixture. [VERIFIED: .planning/REQUIREMENTS.md:145] |

</phase_requirements>

## Standard Stack

| Component | Version or contract | Use |
|---|---|---|
| Git CLI | `MIN_GIT_VERSION: (u32, u32) = (2, 55)`. Git 2.54.0 documents config hooks, and the runtime floor is 2.55. | Hook dispatch, config reads and candidate edits, refs and cached diffs. [VERIFIED: src/git/spawn.rs:26-28] [VERIFIED: .planning/REQUIREMENTS.md:143-145] [CITED: https://github.com/git/git/blob/v2.54.0/Documentation/git-hook.adoc] |
| Rust standard library | `channel = "1.99.1"`. | Existing Unix byte/path types, exclusive file creation and same-directory rename. [VERIFIED: rust-toolchain.toml:17-20] [CITED: https://doc.rust-lang.org/std/fs/struct.OpenOptions.html#method.create_new] [CITED: https://doc.rust-lang.org/std/fs/fn.rename.html] |
| Existing repository reader | `gix = { version = "=0.90.0", default-features = false, features = ["sha1", "sha256", "revision"] }`. | Keep existing repository discovery and object reads. [VERIFIED: Cargo.toml:11-25] |
| Existing test infrastructure | `tempfile = "3.27.0"`, `proptest = { version = "1.12.0", default-features = false, features = ["std"] }`. Observed nextest version is 0.9.154. | Reuse hermetic fixture creation and stable-boundary tests. Add parser properties only where they cover a new invariant. [VERIFIED: Cargo.toml:31-44] [VERIFIED: local `cargo nextest --version`] |

Use the repository's current dependencies. This approach requires no new package installation or package legitimacy audit. [VERIFIED: CONTRIBUTING.md:136-151] [CITED: https://doc.rust-lang.org/std/fs/]

## Architecture Patterns

```mermaid
flowchart TD
    I[Installer invocation] --> V[Existing Git version check]
    V --> L[Acquire common config lock]
    L --> O[Read reserved registration values and origins]
    O -->|conflict| X[Diagnostic and abort]
    O -->|already in requested state| N[Success without config replacement]
    O -->|change needed| C[Edit private candidate with Git config]
    C -->|all operations succeed| W[Publish whole registration by rename]
    C -->|failure| X
    A[Ordinary git commit or push] --> G[Git resolves configured and traditional hooks]
    G --> B[Pre-commit exact branch policy]
    B -->|protected| R[Refuse with branch and switch guidance]
    B -->|personal-path check applies| P[Compare Git-selected staged paths against manifest]
    P --> R
    P --> S[Allow operation when clean]
    B --> S
    G --> H[Existing pre-push remote args and ref stream]
    D[WSX cut] --> T[Replay commits and publish through existing boundary]
```

### Installer transaction

1. **Use fixed names and full-state classification.** Propose `hook.wsx-pre-commit.command = wsx pre-commit`, `hook.wsx-pre-commit.event = pre-commit`, `hook.wsx-pre-push.command = wsx pre-push` and `hook.wsx-pre-push.event = pre-push`. These are proposed new values. Git reserves actual event names for event settings, so use the WSX-prefixed friendly names. A valid installed state has exactly one expected value for each expected key, from the common file itself. Treat additional records under the two reserved names, including `.enabled`, `.parallel`, duplicate exact values, extra events, partial pairs and any included, command, global or worktree origin, as conflicts. Report key names and appropriate origins, without config values that may carry secrets. Git's command precedence and aggregated events make effective last-value checks insufficient. [VERIFIED: .planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md:20-26] [CITED: https://git-scm.com/docs/git-hook#_configuration] [CITED: https://git-scm.com/docs/git-config/2.55.0#_files]
2. **Use the common repo config and Git's own lock name.** The model already derives the common config via `self.common_dir().join("config")` and canonicalizes its effective origin. Check the cached floor before creating any lock or candidate file. Resolve the config target and ensure the path uses Git-compatible locking for a symlink. Acquire its appended `.lock` with exclusive creation before taking the bytes or making the authoritative comparison. Keep the logical config path for Git's effective reads so relative includes retain their original meaning. A normal native lock collision can give a clean refusal with an actionable retry. [VERIFIED: src/git/config.rs:73-105] [VERIFIED: src/git/spawn.rs:478-525] [CITED: https://github.com/git/git/blob/v2.55.0/lockfile.c#L153-L174] [CITED: https://git-scm.com/docs/git-config/2.55.0#_includes]
3. **Use Git for syntax, then one publication.** Use a private candidate on the target filesystem. Copy the current bytes and invoke `git config --file <candidate> --no-includes` for only the four expected key operations. Keep candidate bytes private while editing and preserve the target's mode when publishing. Under the common lock, use Git's NUL-delimited origin/scope read in the real repository, with the existing `GIT_CONFIG` treatment, to classify effective keys. Git edits the candidate only. Once the full candidate is ready, publish with a single same-filesystem rename while holding the lock. A copy to the lock file and rename from lock to target is one option that avoids unlinking a lock pathname after a successful commit. If staging directly into the lock pathname, account for Git's additional candidate lock and for re-opening the path after Git replaces its inode. An owned-lock cleanup guard must release only its own lock on ordinary failure. Recognize SIGKILL and filesystem failure separately from normal rollback, and document recovery for a stale lock without deleting another process's file. [VERIFIED: src/git/config.rs:46-105] [CITED: https://git-scm.com/docs/git-config/2.55.0#_options] [CITED: https://github.com/git/git/blob/v2.55.0/config.c#L2956-L2960] [CITED: https://github.com/git/git/blob/v2.55.0/config.c#L3036-L3049] [CITED: https://doc.rust-lang.org/std/fs/fn.rename.html]
4. **Scope effective reads to what Git can resolve.** Local config is shared. Conditional includes and worktree config are evaluated in the invocation context. Preserve origin distinctions. Use a linked worktree and relative include fixtures, including an enabled worktree-config collision, and decide explicitly whether to inventory other existing worktrees for effective collisions. A repo-config lock serializes changes to that file by Git and WSX. Separate source files and future Git invocations can independently change hook configuration or disable an event. A disabled event is distinct from custom ownership of a WSX friendly name. Use a diagnostic for any installation-time event-disabled check the planner chooses and preserve the user's event policy. [CITED: https://git-scm.com/docs/git-config/2.55.0#_files] [CITED: https://git-scm.com/docs/gitrepository-layout] [CITED: https://git-scm.com/docs/git-hook#_configuration]

### Commit decision order

1. Find the owning worktree and exact symbolic HEAD with `Repo::head_branch`, whose Git argv is `["symbolic-ref", "-q", "HEAD"]`. A detached HEAD has no target branch for either rule. An unborn symbolic branch still has a branch name. Validate the local-head prefix before using the short name. [VERIFIED: src/git/worktrees.rs:375-396,415-416] [CITED: https://git-scm.com/docs/git-symbolic-ref]
2. Resolve protected-branch identity independently of loading the personal manifest. Reuse the existing local-own-config scope and integration-ladder semantics. Read the base remote's cached symbolic HEAD separately even when an explicit integration override, `"develop"` or `"next"` resolves first. Accept an exact remote-tracking target under the selected base remote. The existing model explicitly uses the local cached default and avoids a network request. A missing or dangling remote HEAD leaves the integration branch as the known default protection candidate. A split upstream/fork fixture with separate `wsx.baseRemote` and `wsx.pushRemote` should show which remote supplies the default. [VERIFIED: src/git/config.rs:46-60] [VERIFIED: src/model/mod.rs:25-36,763-801,821-841,883-910]
3. Propose one bare branch name per repeated `wsx.protectedBranches` key in the repo's own config. Treat a single explicit empty value as an empty replacement set and reject ambiguous mixed empty and nonempty input unless a documented list grammar defines it. Validate branch names with the existing helper. Configuring this key affects only the protected-branch decision. Its empty value lets a **clean** `main` commit through. The personal-path guard still applies to `main`. Emit the D-04 diagnostic before reading the staged paths or evaluating the personal manifest. [VERIFIED: .planning/REQUIREMENTS.md:138-139] [VERIFIED: .planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md:28-30] [VERIFIED: src/model/mod.rs:767-776] [ASSUMED A1: override list syntax and malformed-value policy]
4. For GUARD-04, use exact equality for integration and `main`, and the exact cut-record namespace keyed by the branch's short name. The current record constants are `b"refs/wsx/new/"` and `b"refs/wsx/cut/"`. Cut already filters `list_refs` to exact equality, reads the record blob and parses it. Reuse this identity convention through a shared helper if useful. Recommend treating an exact malformed cut record as a diagnostic failure, and a valid cut record as evidence even after a clean follow-up commit advances the PR tip. Keep originally cut OID equality as a safety check for replacing branches in `cut`. Recognize a branch for GUARD-04 through its record identity after subsequent commits. On ordinary non-target branches use the default allow path. Workspace and real `wsx new` cases should exercise that path. A branch named like a cut without a cut record remains outside the personal-path restriction. [VERIFIED: src/model/mod.rs:546-580] [VERIFIED: src/cut/record.rs:48-51,91-147] [VERIFIED: src/cut/mod.rs:1224-1284,1289-1310] [VERIFIED: .planning/REQUIREMENTS.md:138] [ASSUMED A2: failure classification for malformed cut metadata]
5. Reuse the workspace-tip manifest and `Model::is_personal` semantics. Manifest terms `"only"`, `"modified"`, and `"shared"` are defined in the parser. Personal paths cover the root manifest `b".wsx.conf"`, the resolved worktree directory and only entries. The match is exact bytes or a literal `b"/"` path-component boundary. Reuse C-quoting before output, and keep raw bytes through reads and comparison. [VERIFIED: src/model/mod.rs:38-46,59-76,914-940] [VERIFIED: src/model/manifest.rs:24-42,346-351] [VERIFIED: src/cli/mod.rs:135-139]
6. Read the index Git selected from the owning worktree through `Git::from_process`, which preserves `GIT_INDEX_FILE` on own-worktree Git children. Existing replay `staged_paths` and `parse_staged_paths` are reusable precedents, but that read is coupled to replay hook silencing and explicit `"HEAD"`. Extract the byte parser or a normal-child adapter while preserving replay semantics. Consider forcing config-independent diff flags. With renames disabled, a staged move has independent source and destination changes. This covers staged deletion/type changes as well as additions, and supports bounding the selected path set with no worktree walk. Do not infer that failed read or parse means an empty index. [VERIFIED: src/git/spawn.rs:257-264,340-371] [VERIFIED: src/git/replay.rs:245-257,390-416] [CITED: https://git-scm.com/docs/git-diff]

### CLI and replay

- Add the installer and pre-commit entry points through the existing command table, formatter and exit classes. Extend usage, JSON schemas/pins, no-prompt tests and the old-Git refusal matrix. The pre-push spec already names `"pre-push"` with `&["remote", "url"]` and its handler reads stdin without logging either operand. Git supplies zero pre-commit arguments and exactly two pre-push arguments in ordinary operations. Preserve the command's existing operand validation. The project usage table should expose the new commands naturally. [VERIFIED: src/cli/commands.rs:8-26,46-86] [VERIFIED: src/cli/mod.rs:41-108,829-894] [VERIFIED: tests/harness/contract.rs:6840-6952] [CITED: https://git-scm.com/docs/githooks#_pre_push]
- Keep the existing replay mechanism. The actual replay commit uses `"--no-verify"`, while the replay config explicitly contains `("core.hooksPath", "/dev/null")`, `("hook.post-checkout.enabled", "false")`, `("hook.post-index-change.enabled", "false")`, `("hook.prepare-commit-msg.enabled", "false")` and `("hook.post-commit.enabled", "false")`. Test the installer interaction first, and change the replay suppression only if new evidence establishes a gap. For the active control use a fixture-only WSX PATH shim that logs the first argv word and execs the built WSX. Run `wsx cut` with the same PATH and hook registration. Check a real replayed OID and published branch/cut record, a positive ordinary pre-commit log, and zero pre-commit invocations during replay. Preserve the reference-transaction publication hook control. [VERIFIED: src/git/replay.rs:311-329,419-431] [VERIFIED: tests/harness/contract.rs:852-939] [CITED: https://git-scm.com/docs/githooks#_pre_commit]

## Don't Hand-Roll

| Problem | Use |
|---|---|
| Config syntax, includes and parsed ownership | Reuse the existing config adapter's byte-safe origin/scope approach and let Git edit the explicit candidate file. A sequence of direct local writes lacks a single publication boundary. [VERIFIED: src/git/config.rs:46-105] [CITED: https://github.com/git/git/blob/v2.55.0/config.c#L2847-L2863] |
| Branch names and ref patterns | Reuse the existing exact-ref, remote fallback and record helpers. [VERIFIED: src/model/mod.rs:572-575,767-801,821-841] [VERIFIED: src/cut/record.rs:48-51] |
| Manifest grammar and path prefixes | Reuse current model and literal matcher. [VERIFIED: src/model/mod.rs:914-940] [VERIFIED: src/model/manifest.rs:346-351] |
| Hook chaining, argv and stdin | Register two simple commands and let Git run the chain. Existing `wsx pre-push` handles the transport protocol. [VERIFIED: src/cli/mod.rs:829-894] [CITED: https://git-scm.com/docs/git-hook] |

## Runtime State Inventory

The installer changes existing runtime config ownership. Use this inventory for installation and uninstall fixtures. [VERIFIED: .planning/REQUIREMENTS.md:143-145]

| Category | Items | Plan action |
|---|---|---|
| Stored data | Current cut and new records under `b"refs/wsx/cut/"` and `b"refs/wsx/new/"`. [VERIFIED: src/model/mod.rs:546-553] | Read records in place. Keep existing records after install/uninstall. |
| Live service config | Common local config, effective includes, worktree and global config, and traditional hooks are Git runtime state. [CITED: https://git-scm.com/docs/git-config/2.55.0#_files] [CITED: https://git-scm.com/docs/git-hook] | Change only the exact two registrations under one lock. Use fixtures for user-config preservation and event ordering. |
| OS-registered state | Git hook launch depends on process PATH. No OS inventory was performed. [VERIFIED: Git 2.56.1 scratch observations below] | Document PATH requirements and test Git with and without WSX on PATH. |
| Secrets/env vars | Existing Git children intentionally preserve own-worktree `GIT_INDEX_FILE` and `GIT_DIR`. Config and push operands may contain user data. [VERIFIED: src/git/spawn.rs:257-264] [VERIFIED: src/cli/mod.rs:829-834] | Keep config bytes and remote args out of diagnostics. Scope scratch environment per child. |
| Installed artifacts | The built WSX binary is selected by runtime PATH. Phase 11 changes the Rust CLI. [VERIFIED: CLAUDE.md:9-12] [VERIFIED: .planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md:24-26] | Document terminal, IDE and CI visibility. Drive fixtures through the built binary and plain config values. |

## Common Pitfalls

| Failure mode | Verification that exposes it |
|---|---|
| Both rules refuse, but the wrong refusal wins | Stage a personal path on a protected branch, assert the branch message and exact unchanged staged state, then switch and attempt another commit. Use clean protected content and a personal commit with protection disabled to isolate each guard. [VERIFIED: .planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md:28-30] |
| Guard checks the persistent index or worktree | On an independently applicable branch, compare staged-only personal content, unstaged-only personal changes, a clean path-limited commit with personal content in persistent staging, and a path-limited personal commit with only shared content in persistent staging. Assert what Git actually committed on controls. [VERIFIED: Git 2.56.1 scratch observations below] |
| Hook coexistence passes with a dormant user hook | Use executable marker controls for each traditional event and a separate Husky-style `core.hooksPath` variant. Use a real existing Husky fixture if available or a fixture with the same `.husky/_` dispatch shape and disclose the distinction. Assert both markers and WSX's diagnostic in each refusal, with no destination update. Test inherited global config and relative hook paths in a linked worktree. [VERIFIED: .planning/ROADMAP.md:597-599] [CITED: https://git-scm.com/docs/git-config/2.55.0#Documentation/git-config.txt-corehooksPath] |
| Registration is partly visible or loses a native edit | Deliberately fail the second candidate edit after the first succeeds. Assert raw config equality, no inherited lock removed and no residual owned lock. Use deterministic barriers around acquisition/snapshot/publication and a real `git config --local` writer. Verify the competitor either succeeds and survives or refuses cleanly and succeeds on retry. Observe config with one reader call per snapshot. [CITED: https://github.com/git/git/blob/v2.55.0/config.c#L2847-L2863] [VERIFIED: Git 2.56.1 scratch observations below] |
| Late hooks change the index after WSX checks | Interpret the commit guard against Git's index at hook invocation. Git can reread an index modified by pre-commit hooks and the traditional hook generally follows configured ones. Keep existing hook ordering and the publication-side push guard. [CITED: https://git-scm.com/docs/git-hook#_subcommands] [CITED: https://github.com/git/git/blob/v2.55.0/builtin/commit.c#L1024-L1039] |

## Code Examples

Candidate invocation for the independently read-only pre-commit index query. Keep a root worktree cwd and inherit Git's selected index. The format follows the existing status/path parser. Validate exact output in both supported lanes before reuse. [VERIFIED: src/git/replay.rs:245-257,390-416] [CITED: https://git-scm.com/docs/git-diff]

```sh
git diff --cached --name-status -z --no-renames --no-ext-diff --no-textconv --no-relative --ignore-submodules=none --
```

For config inspection, query the live origin at the original path. Use `--file` and `--no-includes` only for the private candidate. Reuse the no-match discrimination in the current config adapter so a parse error with exit 1 remains a failure. [VERIFIED: src/git/config.rs:46-105] [CITED: https://git-scm.com/docs/git-config/2.55.0]

```sh
git config -z --show-scope --show-origin --get-regexp '^hook\.wsx-pre-(commit|push)\.'
git config --file "$candidate" --no-includes hook.wsx-pre-commit.command 'wsx pre-commit'
```

## Git 2.56.1 Scratch Observations

Executed in fresh repositories under `/tmp` with a private HOME/global config and a scratch bare remote. The named marker exited 1 and appended its own diagnostic. In both operations a traditional hook ran afterward. The push had identical full ref rows for both hooks, and the remote ref did not advance. Git found the named marker as a plain program command through PATH. With the marker directory removed, the commit failed. In a separate lock probe, the resolved config target lock blocked real `git config --local`, preserving live config bytes while Git edited the candidate. The next native write succeeded after the candidate became visible. [VERIFIED: local Git 2.56.1 scratch checks]

```text
git version 2.56.1
refused by named-commit
partial_rc=1 persistent_index=staged
named-commit argc=1
selected-index=<scratch>/repo/.git/next-index-<pid>.lock
tracked
traditional-commit argc=0
refused by named-push
push_rc=1 remote_unchanged=yes
named-push argc=3
remote=origin url-type=remote
refs/heads/main <oid> refs/heads/main <oid>
traditional-push argc=2 remote=origin url-type=remote
refs/heads/main <oid> refs/heads/main <oid>
named named-commit: line 1: named: command not found
missing_PATH_rc=1 traditional_invocations=1
lock_contender_rc=255 message=error: could not lock config file .git/config: File exists
shared_config_mode=640 symlink=yes staged=yes competitor=yes
```

Named marker argc includes its own marker operand. Git supplied zero additional arguments for the commit, and `origin` plus the scratch remote URL for the push. Git 2.55.0 upstream hook code appends event arguments and accumulates normal child exits while continuing to the next hook. A hook process start failure follows a separate path. These observations do not certify a Phase 11 installer yet. Phase 10.1 recorded active-hook and cut replay results on Git 2.55.0 and 2.56.1 for earlier code and selectors. [CITED: https://github.com/git/git/blob/v2.55.0/hook.c#L570-L619] [VERIFIED: .planning/phases/10.1-git-compatibility-by-command/10.1-VERIFICATION.md:18-29]

## State of the Art

| Existing approach | Phase 11 application |
|---|---|
| The contributor setup script sets `"hook.$HOOK_NAME.command"` and `"hook.$HOOK_NAME.event"` separately for its own gitleaks registration. | Reuse the Git configuration mechanism. Give the two WSX registrations one publication and leave contributor setup separate. [VERIFIED: scripts/setup-repo.sh:175-188] [VERIFIED: .planning/REQUIREMENTS.md:143] |
| Phase 10.1 set the Git runtime floor for supported replay and verified earlier selectors. | Extend its floor and active-hook evidence with the new installer command and a real installed-hook interaction. [VERIFIED: .planning/phases/10.1-git-compatibility-by-command/10.1-VERIFICATION.md:18-29] [VERIFIED: .planning/ROADMAP.md:595-607] |

## Assumptions Log

| ID | Unlocked recommendation | Risk if changed |
|---|---|---|
| A1 | Define repeated bare local values and a single empty value for `wsx.protectedBranches`. Base remote supplies the default branch. Decide how a valid but unconfigured repo applies GUARD-05 and what GUARD-04 reports if the manifest is unavailable on an otherwise guarded branch. [ASSUMED] | A CLI/config compatibility choice. Keep existing pre-push behavior for repository model status. |
| A2 | Exact cut ref plus valid blob establishes cut identity, and report an invalid exact record as an error. Continue guarding after a clean commit advances the PR tip. [ASSUMED] | Record corruption handling and user diagnostic become part of the command contract. |
| A3 | Probe effective reserved collisions in the invoking worktree under its current config. [ASSUMED] | Another worktree's override can affect its runtime hook invocation. At minimum document the scope and test normal shared inheritance and conflict when invoked from the overriding worktree. |

## Open Question Resolutions

1. **Protected branch grammar and identity resolved.** Only the common repo's own config supplies repeated bare branch names. A single explicit empty assignment `protectedBranches =` disables direct-commit protection. A valueless key is Git's boolean form and is invalid here, as are duplicate empties, mixed empty/nonempty records and invalid branch names. The protected rule still uses an explicit list or known defaults in an unconfigured repo. The personal rule activates once `wsx.sourceBranch` configures the repository and uses the workspace-tip manifest only when applicable. The selected base remote supplies the cached default independently of the integration ladder and push remote. Exact-record absence permits an ordinary branch. Present but broken, symbolic, unreadable or malformed cut data refuses. [VERIFIED: local Git 2.56.1 scratch probe distinguished valueless NUL records from empty assignments with a LF separator. `git show-ref --exists` returned 2 for absent/descendant-only refs, 1 for broken ref text, and 0 for dangling symbolic refs and direct refs with a missing object. `for-each-ref` omitted dangling and malformed refs.]
2. **Registration ownership scope resolved.** Inspect effective reserved names in the invoking worktree while the common config is locked. Global, command, worktree and effective included records can occupy those names and cause a refusal. Invocation in a different worktree can resolve different overlays. Do not inventory unrelated worktrees or change Git's independent event-wide enable settings. Preserve those policies, and document the shared registration and invoking-worktree collision scope.
3. **Required runtime lanes resolved.** Run the installed commit/push/cut scenario with actual Git 2.55.0 and the normal supported Git. Use the old-version wrapper only for refusal and suffix evidence. Actual Husky v9.1.7 initializer-generated `.husky/_` dispatch with both marker families on real commit and push is a required verification lane alongside the network-free relative-path fixture. The genuine lane invokes the release's `bin.js init` in a scratch linked worktree. If approved provisioning cannot supply a required runtime, phase verification remains open. Phase 11 runtime outcomes remain pending. [VERIFIED: .planning/phases/10.1-git-compatibility-by-command/10.1-VERIFICATION.md:18-29] [CITED: https://github.com/typicode/husky/blob/v9.1.7/bin.js] [CITED: https://github.com/typicode/husky/blob/v9.1.7/index.js]

## Environment Availability

| Dependency | Available evidence | Planner action |
|---|---|---|
| Git | Local scratch ran Git 2.56.1. Phase 10.1 recorded real Git 2.55.0 evidence. [VERIFIED: local `git --version`] [VERIFIED: .planning/phases/10.1-git-compatibility-by-command/10.1-VERIFICATION.md:18-29] | Exercise new end-to-end selectors on the current lane and on a real floor executable via the existing matrix/CI approach. A synthetic version wrapper proves refusal formatting and early exit where used. |
| Rust/nextest | Local Cargo and rustc 1.99.1, cargo-nextest 0.9.154. [VERIFIED: local tool version commands] | Use the pinned toolchain and project gates. |
| Pinned container | Docker CLI present. `docker version --format '{{.Server.Version}}'` reported `permission denied while trying to connect to the docker API at unix:///run/user/1000/docker.sock` in this research session. | Use host checks during local iteration, and get CI-parity evidence from the documented host or CI lane. [VERIFIED: CONTRIBUTING.md:87-115] |

## Validation Architecture

Nyquist is enabled by `"nyquist_validation": true`. Follow nextest's exact named-test gate. For clean/refused operations assert exit status, cause in the diagnostics, record/ref or commit outcome and byte-safe index state as appropriate. Keep a no-WSX-control for PATH and a positive invocation control for any zero-invocation replay claim. [VERIFIED: .planning/config.json:20-25] [VERIFIED: scripts/check.sh:41-44,187-200] [VERIFIED: CONTRIBUTING.md:153-181]

| Property | Value |
|---|---|
| Framework | Rust test targets via cargo-nextest and hermetic `tests/harness/main.rs` fixtures. [VERIFIED: tests/harness/main.rs:1-28] |
| Quick run | `scripts/check.sh test -E 'test(=<fully qualified selector>)'`. Discover and record exact selectors once the tests are present. [VERIFIED: CONTRIBUTING.md:87-102] |
| Full gate | `scripts/check.sh all`. Recorded per-wave checks and final pinned-image CI parity where available. [VERIFIED: CONTRIBUTING.md:87-125] |
| Wave 0 | Extend the existing integration fixtures and CLI version table. No framework installation. Use a fixture-local PATH bin and child-only environment. Add only the hooks and transaction controls needed for the requirement signals. [VERIFIED: tests/harness/env.rs:153-184] [VERIFIED: tests/cli.rs:115-176] |

| Requirements | Behavior and required counterfactuals | Existing anchor |
|---|---|---|
| GUARD-04 | Via real commits, integration and `main` with protected checking disabled, and a real cut record. Include the same branch name before the record, after cut, and after a clean commit moves its tip. Use a descendant path and adjacent-name negative, workspace, actual `wsx new`, clean PR, staged-only vs unstaged-only, odd bytes and path-limited commits in both directions. Test deletion, rename pair, linked worktree and unborn forms of an applicable branch. Force guard always-pass and always-refuse independently and record the intended failing selectors. | Existing staged parser test `staged_paths_preserve_a_newline` and fixture patterns in `tests/harness/contract.rs`. Phase 11 scenarios to add. [VERIFIED: src/git/replay.rs:700-711] [VERIFIED: tests/harness/contract.rs:852-913] |
| GUARD-05 | Stage only shared content on integration and on a distinct base remote default. Test custom replacement, single empty list and both guards on one commit. Require branch-first guidance and a follow-up commit decision after switching. Assert HEAD and index/tree effects, including a pre-staged refusal. Force this guard always-pass and always-refuse independently. | Existing exact symbolic HEAD and model tests. Add real commit cases. [VERIFIED: src/git/worktrees.rs:375-396] [VERIFIED: src/model/mod.rs:821-910] |
| HOOK-01 | Absent, installed, duplicate, disabled, partial and customized states. No-op compares bytes and identity or mtime where useful. Uninstall preserves unrelated keys and later edits. Read config snapshots during controlled concurrent install/uninstall and native edits from another worktree. Inject a candidate-stage failure and keep foreign locks intact. Include relative includes, get-all duplicate rows, equivalent outer key casing, worktree/global overrides and file mode. | Harness fixture plus native config operations. The current pre-push test hand-registers one hook. [VERIFIED: tests/harness/guard.rs:538-571] |
| HOOK-02, D-01 | Real installer, real ordinary commit and push with marker/attribution and full push ref stream. Both successful and refused controls. Global traditional and Husky-style variants. Missing WSX executable stops an ordinary commit. Installed-hook replay test logs a positive normal commit and zero replay-pre-commit calls, requires at least one replay and exercises publication. | Prior replay tests and active control, labeled as precedents. [VERIFIED: tests/harness/contract.rs:830-939] [VERIFIED: .planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md:16-18] |
| HOOK-03 | With old Git for both install and uninstall, capture full reported suffix, required minimum, and only a `"--version"` Git call. Snapshot no config, lock, hook-file or worktree changes. Test capability with supported real Git separately. | Existing version-tracer asserts exit `6` and JSON `"git_too_old"`. [VERIFIED: tests/cli.rs:115-176] |

## Security Domain

Project config records `"security_enforcement": true` and `"security_asvs_level": 1`. Use ASVS 5.0 as a vocabulary reference for the local CLI scope. Map V1 encoding and V2 validation to byte-safe path and ref handling. Map V5 file handling and V13 configuration to the common-file transaction, V8 authorization to the local branch policy, and V16 to refusal diagnostics. The Phase 11 scope has no new authentication (V6), session management (V7), or cryptography (V11) component. [VERIFIED: .planning/config.json:48-50] [VERIFIED: .planning/REQUIREMENTS.md:138-145] [CITED: https://github.com/OWASP/ASVS/tree/v5.0.0/5.0/en]

| Boundary | Threat | Defensive control and evidence |
|---|---|---|
| Config parsed across scopes | Tampering or silent override | Classify all records and origins under reserved names, refuse ambiguous ownership, preserve external keys, keep the Git lock until publication, and test a native contender. [CITED: https://git-scm.com/docs/git-hook#_configuration] [CITED: https://github.com/git/git/blob/v2.55.0/config.c#L2847-L2863] |
| Paths, argv, config, refs | Misclassification or diagnostic leakage | Use argv arrays, raw byte matching, safe rendering and fixed hook values. Keep URLs and unrelated raw config out of logs. Propagate failed reads. [VERIFIED: src/model/manifest.rs:346-351] [VERIFIED: src/cli/mod.rs:135-139,829-834] |
| Replay versus the user's Git operation | Leakage of hook suppression or missed installed protection | Observe the actual installed guard's invocation, keep suppression scoped to replay children, and verify publication hooks and ordinary operations remain active. [VERIFIED: src/git/replay.rs:311-329,419-456] [VERIFIED: tests/harness/contract.rs:889-939] |
| Local branch policy | Unexpected denial or missed refusal | Separate the protected branch and personal paths in the fixture and prove both decisions independently. Git gives control of local hook execution to the local Git process. Retain the independent push guard. [VERIFIED: .planning/REQUIREMENTS.md:138-145] [CITED: https://git-scm.com/docs/githooks] |

## Sources and Metadata

- Current source snapshot `2cf81fbd3247a214c5c119d5ac561710bf404816`. The matching `graphify-out/GRAPH_REPORT.md` records `Built from commit: 2cf81fbd`. Its pre-push, manifest, and replay results led to source reads. The GSD graph resolver points to an older graph and its relationships were treated as advisory. [VERIFIED: live Git HEAD, graphify-out/GRAPH_REPORT.md:14, GSD `graphify status`]
- Git official docs and tagged 2.55.0 source ground hook scheduling, argument and index behavior, config origins and lock compatibility. Context7 was unavailable as an MCP tool and its installed CLI returned `fetch failed` in this session. The research-plan selected Context7 and Firecrawl. Official public Git sources were available through the web fallback. [CITED: https://git-scm.com/docs/git-hook] [CITED: https://git-scm.com/docs/githooks] [CITED: https://git-scm.com/docs/git-config/2.55.0] [CITED: https://github.com/git/git/tree/v2.55.0]
- Husky's docs describe its use of `core.hooksPath` and the v9.1.7 installer provides a fixture reference for its generated dispatch directory. [CITED: https://typicode.github.io/husky/] [CITED: https://github.com/typicode/husky/blob/v9.1.7/index.js]
- Historical R2 used Git 2.56.0 and the Phase 10.1 verification used real Git 2.55.0 and 2.56.1. The new Git-only probe used 2.56.1. Source confidence is HIGH for existing Rust contracts and exact-runtime evidence, MEDIUM for upstream-documented behavior pending the new end-to-end fixtures. Recheck the supported Git lanes when implementing the installer. [VERIFIED: .planning/research/WORKSPACE-MODE.md:34-58] [VERIFIED: .planning/phases/10.1-git-compatibility-by-command/10.1-VERIFICATION.md:18-35] [VERIFIED: local Git 2.56.1 scratch checks]
