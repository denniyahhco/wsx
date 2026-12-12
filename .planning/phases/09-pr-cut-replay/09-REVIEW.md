---
phase: 09-pr-cut-replay
reviewed: 2026-12-12T16:56:00Z
reviewed_commit: d2f31993cbda66f41567ece6ec8766c63d7b9810
depth: deep
files_reviewed: 27
files_reviewed_list:
  - docs/cut.md
  - docs/json/README.md
  - docs/json/cut.v1.schema.json
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/cut/mod.rs
  - src/cut/record.rs
  - src/cut/report.rs
  - src/cut/scope.rs
  - src/git/merge.rs
  - src/git/mod.rs
  - src/git/replay.rs
  - src/git/spawn.rs
  - src/git/testing.rs
  - src/git/worktrees.rs
  - src/main.rs
  - src/model/mod.rs
  - tests/cli.rs
  - tests/harness/action.rs
  - tests/harness/contract.rs
  - tests/harness/cut.rs
  - tests/harness/oracle.rs
  - tests/harness/outcome.rs
  - tests/harness/registry.rs
  - tests/harness/rust.rs
  - tests/harness/scenario.rs
  - tests/harness/signing.rs
findings:
  critical: 5
  warning: 3
  info: 0
  total: 8
  necessity: 0
status: issues_found
---

# Phase 09 Code Review Report

The deep review followed `wsx cut` from CLI parsing through model resolution, history selection, replay, cleanup, ref transactions and the JSON contract. The GSD scope resolver reported `degraded` because it fell back to the phase range. The 27 listed paths exactly match the non-planning diff from `dd60c4799bd842b58cad373e77eba050156dd8fe` to the reviewed commit.

## Summary

The cut can report failure after publishing, delete a record after its branch becomes live, and run a configuration-defined reference-transaction hook in the replay worktree. Empty commit messages can stop replay, and Git diagnostics can send unescaped control bytes to the terminal. Findings come from source inspection and existing fixture evidence.

The existing host and pinned-image gates each recorded 1,704 passes and 28 skips on `96d8fd9d1a6fbfc060b9c655cd5542eb3cf8db91`. The reviewed commit has identical non-planning contents. The original 09-12 disclosure scenario, its RED artifact and oracle comparison remain unverified under the approved scope. Configuration-defined hook silencing on Git 2.54 and 2.55 remains unverified. The operator recorded a separate phase to raise the Git minimum to 2.56.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: A committed cut can report failure or a competing branch

**Severity:** BLOCKER

**File:** `src/cut/mod.rs:474-489`

**Issue:** The branch and blob record are already committed when `temp.finish()?` can return a filesystem or Git error. For example, an owner-lock unlink failure at `src/cut/mod.rs:849-852` makes the CLI report an error and omit the published IDs. The transaction acknowledgment also arrives after Git runs the committed hook. A timeout or other loss of the acknowledgment can therefore enter the `pr_branch_exists` branch on line 478 even though this invocation published both refs. The failure path checks only that the branch exists. [Git transaction completion](https://github.com/git/git/blob/v2.56.0/refs.c#L2590-L2615), [Git update-ref acknowledgment](https://github.com/git/git/blob/v2.56.0/builtin/update-ref.c#L600-L615)

**Fix:** Distinguish prepare failure from errors after sending commit. After a commit acknowledgment error, reconcile both exact refs with the intended tip and record before choosing the verdict. Report a cleanup warning after confirmed publication and retain the IDs and success status. Add controls for a delayed acknowledgment, a cleanup failure, and a genuine competing publication.

### CR-02: Stale-record deletion can remove a live branch's record

**Severity:** BLOCKER

**File:** `src/cut/mod.rs:511-528`

**Issue:** The branch-absence check is a plain read. The deletion transaction locks only the record and checks its old object ID. A concurrent writer can make the corresponding branch live while leaving that ID unchanged, and the cleanup will still delete the record. A PR branch under a workspace candidate prefix then loses the exclusion used by `src/model/mod.rs:583-598`. The live-record fixture at `tests/harness/contract.rs:1666-1677` uses a live record whose name is unrelated to the output ref, so it bypasses the liveness check entirely.

**Fix:** Verify that the exact branch ref is absent in the same transaction that deletes its record by expected ID. On a mismatch, refresh the ref observations and preserve records now associated with a live branch. Keep the two-transaction structure for nested record names. [Git update-ref absence verification](https://git-scm.com/docs/git-update-ref)

### CR-03: Configuration-defined reference hooks run during temporary replay

**Severity:** BLOCKER

**File:** `src/git/replay.rs:245-260`, `src/git/replay.rs:358-364`

**Issue:** `commit_like` updates the temporary worktree's detached `HEAD` through a Git reference transaction. The replay configuration disables the hooks directory and four named events, leaving the configuration-defined `reference-transaction` event active. On Git 2.56 a configured hook can run for the temporary ref update and reject the replay before PR publication. The configuration fixture at `tests/harness/contract.rs:511-535` installs only the four listed events. The publication fixture at lines 539-561 uses a directory hook and checks for the expected pair of published refs. [Git HEAD update](https://github.com/git/git/blob/v2.56.0/sequencer.c#L1188-L1222), [Git hook event configuration](https://git-scm.com/docs/git-config)

**Fix:** Disable the reference-transaction event on temporary replay children and retain configured hooks on the real ref transactions. Extend the benign hook log fixture to verify that configured hooks observe publication and receive no temporary replay transactions.

### CR-04: A valid empty commit message can abort the cut

**Severity:** BLOCKER

**File:** `src/git/replay.rs:49-78`, `src/git/replay.rs:245-260`

**Issue:** A commit that changes files can validly have an empty message. Git's raw pretty printer trims the empty body and finishes with one newline. The parser requires a double newline, so an empty-message commit can abort the history walk before scoped selection can skip it. Preserving the message also requires the replay commit child to accept an empty message. Its current options leave Git's empty-message check active. [Git 2.56 raw pretty printer](https://github.com/git/git/blob/v2.56.0/pretty.c#L2208-L2230), [Git 2.56 commit message check](https://github.com/git/git/blob/v2.56.0/builtin/commit.c#L1774-L1787)

**Fix:** Accept the valid empty-body representation while validating the commit headers. Pass `--allow-empty-message` to `commit_like` while retaining the staged-tree check. Cover both scoped selection past an empty subject and an unscoped replay that preserves an empty message.

### CR-05: Raw Git diagnostics reach the terminal

**Severity:** BLOCKER

**File:** `src/cut/report.rs:81-89`, `src/cli/mod.rs:608-612`

**Issue:** The conflict path applies lossy UTF-8 conversion and indentation to Git stderr, which preserves terminal control bytes. Git's cherry-pick error includes the source commit subject. The cut therefore bypasses its own quoting of that subject when printing the Git diagnostic. The generic failure path also sends the raw display text from `src/git/mod.rs:420-436` to stderr. Terminal interpretation can alter the visible diagnostic. [Git cherry-pick diagnostic](https://github.com/git/git/blob/v2.56.0/sequencer.c#L2360-L2367)

**Fix:** Escape control bytes when rendering child output for stderr. Retain readable line breaks and quote unsafe bytes within each line. Route conflict diagnostics, Git failures and sweep diagnostics through the same safe rendering path.

## Warnings

### WR-01: The redirect guard lacks a check on the final staged result

**Severity:** WARNING

**File:** `src/cut/mod.rs:360-365`, `src/cut/mod.rs:392-430`, `src/cut/mod.rs:533-546`

**Issue:** The guard computes personal-path presence against the original base before replay, though 09-12 defines it against the current replay `HEAD`. Its predicate compares staged path names only. After retry and strip, the commit decision checks unmerged paths and whether the index changed. That leaves the final shared changes without an independent attribution check. The existing defensive controls establish the documented benign retry behavior. The original disclosure case remains unverified.

**Fix:** Evaluate the guard against the current replay parent. Validate the final staged change against a replay derived from the policy-filtered source change, or refuse ambiguous shared results. Preserve the existing control for ordinary upstream shared-file renames.

### WR-02: The runner-environment gate omits the new cut unit tests

**Severity:** WARNING

**File:** `src/git/testing.rs:1479-1496`, `src/git/testing.rs:1558-1569`

**Issue:** The gate explicitly re-executes a registry of suites under inherited Git environment variables. The discovery check only scans `src/git` and `src/model`. The new `cut::tests` suite calls both `rerun_scrubbed` and `Repo::discover` at `src/cut/mod.rs:946-957` and `src/cut/mod.rs:979-985`. Both the registry and its consistency check miss the new suite, leaving its panic and publication tests unprobed under the hook runner environment.

**Fix:** Include `cut::tests::` in the registry and scan `src/cut` for the consistency check. Require the suite to run at least one test under the decoy environment, as for the other registered suites.

### WR-03: The cut guide overstates the absence of an upstream

**Severity:** WARNING

**File:** `docs/cut.md:3-5`, `docs/cut.md:141-142`

**Issue:** The guide guarantees that the created branch has no upstream. The ref-only publication at `src/cut/mod.rs:461-476` leaves pre-existing Git configuration for that name in effect. Git derives an upstream from `branch.<name>.remote` and `branch.<name>.merge`, even if those settings predate ref creation. [Git branch configuration](https://git-scm.com/docs/git-config)

**Fix:** State that `wsx cut` creates a local branch without setting an upstream. Document that existing Git branch configuration still applies.
