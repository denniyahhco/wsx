---
phase: 09-pr-cut-replay
plan: 08
subsystem: cli
tags: [git, cut, scope, replay, tdd]
status: complete
requires: ["09-07"]
provides:
  - "wsx cut --scope accepts one literal byte scope and selects matching commits above the base"
  - "The result and version 1 cut record preserve the requested scope"
affects: ["09-09", "10"]
actuals:
  tokens: 7756
  tasks: 1
  commits: 2
tech-stack:
  added: []
  patterns:
    - "The CLI command table describes flags that consume one argument"
    - "The replay history read retains subject bytes before literal scope matching"
key-files:
  created:
    - src/cut/scope.rs
  modified:
    - src/cli/commands.rs
    - src/cli/mod.rs
    - src/cut/mod.rs
    - src/cut/record.rs
    - src/git/replay.rs
    - tests/cli.rs
    - tests/harness/contract.rs
    - tests/harness/registry.rs
key-decisions:
  - "Use Git's NUL-separated raw log format through the existing history fence because a custom percent-s format can still re-encode declared non-UTF-8 subjects with --encoding=none."
requirements-completed: ["PRCUT-01"]
coverage:
  - id: D1
    description: "Cut selects only literal scopes and numeric subdivisions in parent-before-child order, including matching pre-fork workspace commits."
    requirement: "PRCUT-01"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_with_scope_replays_only_commits_of_that_scope"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_with_scope_takes_commits_made_on_the_workspace_branch"
        status: pass
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_with_scope_matching_nothing_refuses"
        status: pass
      - kind: unit
        ref: "src/cut/scope.rs#cut::scope::tests::matches_the_scope_and_its_numbered_form"
        status: pass
    human_judgment: false
  - id: D2
    description: "Scope selection, JSON and the cut record retain a raw non-UTF-8 scope despite Git log output encoding."
    requirement: "PRCUT-01"
    verification:
      - kind: e2e
        ref: "tests/harness/contract.rs#contract::cut_with_scope_matches_raw_commit_bytes_despite_log_encoding"
        status: pass
    human_judgment: false
  - id: D3
    description: "The CLI rejects missing, repeated and invalid scope values with exit 2 and exact usage."
    requirement: "PRCUT-01"
    verification:
      - kind: e2e
        ref: "tests/cli.rs#cut_with_scope_and_no_value_exits_with_usage"
        status: pass
      - kind: e2e
        ref: "tests/cli.rs#cut_with_scope_followed_by_a_flag_exits_with_usage"
        status: pass
      - kind: e2e
        ref: "tests/cli.rs#cut_with_scope_twice_exits_with_usage"
        status: pass
      - kind: e2e
        ref: "tests/cli.rs#cut_with_an_empty_scope_exits_with_usage"
        status: pass
      - kind: e2e
        ref: "tests/cli.rs#cut_with_a_parenthesis_in_the_scope_exits_with_usage"
        status: pass
    human_judgment: false
duration: 21min
completed: 2026-12-11
plan_head_before: 2f16e2614d6d4c456e4cda8ecd73b4b5a396ba77
plan_head_after: 770ebbad90db1f15f41feb0d1aa12ead49a2162d
---

# Phase 9 Plan 08 Summary

`wsx cut --scope` replays commits whose literal Conventional Commit subject matches the requested scope or a numeric subdivision, including matching workspace commits made before the source fork.

Working tree `/var/home/denniyahh/Github/wsx/.worktrees/phase-09` on `feature/phase-09`. Started at `2026-12-12T01:04:52Z` and finished implementation verification at `2026-12-12T01:26:04Z`.

## Task commits

| Task | Commits |
| --- | --- |
| Scope grammar and scoped replay | `326157d` RED, `770ebba` GREEN |

## Accomplishments

- Added the `--scope <scope>` value flag to the command table. Usage validation happens before repository discovery, and the exact usage line lists the value flag first.
- The scoped walk excludes the base tip, includes matching workspace history, and sends all merges through the existing classification. The unscoped walk still excludes both the workspace and base histories.
- The result exposes the scope as a JSON byte value. The cut record puts its C-quoted scope line after the base and before the first replay entry.

## TDD Gate Compliance

The planned contract test reached the binary exit assertion. The previous binary treated the unknown flag and value as extra operands and returned 2 where scoped replay required 0. Nextest exited 100 and GSD accepted `RED_EVIDENCE_OK`. Fmt and clippy passed before the signed RED commit.

After implementation, replacing ASCII digit validation with a nonempty-suffix check made the `7-abc` row fail with nextest exit 100. The original scope module was restored byte for byte and the test passed.

## Verification

- All 16 named gates passed, including replay order, workspace inclusion, a no-match refusal, six pure matcher checks, usage and schema validation.
- Direct binary checks confirmed `--scope=7` and a DEL byte produce usage errors with exit 2.
- The encoding control set Git's commit encoding to ISO-8859-1 and its log output encoding to UTF-8. Vanilla Git log converted the scope byte, while `wsx cut` selected the original byte, reported it as hex and C-quoted it in the cut record.
- The full host `scripts/check.sh all` exited 0 with `==> check.sh: all OK`. Nextest reported 1,632 passed and 34 skipped. The committed GREEN diff matched the tested binary diff fingerprint recorded in `target/gsd/09-08-green.sha256`.
- CI image parity, `cargo machete --with-metadata` and pinned `scripts/check.sh deps` passed. Cargo-deny reported the existing duplicate `hashbrown` warning. Graphify refreshed the active branch graph. RED and GREEN both have verified SSH signatures.

## Advisory self-review

The plan proposed a custom Git format with `--encoding=none`. A local Git 2.56.1 control and an actual cut refusal showed that format still converted the declared ISO-8859-1 message. The existing history fence now runs one NUL-separated raw log read instead. It uses the same topological walk and retains the subject bytes. The new contract test passed on that path. Both named tests and the full host gate covered the implementation.

The pinned schema, dependencies and CI files are unchanged. Gitleaks reported no staged leaks on the implementation commits. Branch, history and ref observations came from local fixtures. The existing D-30 and D-31 message expansions remain for 09-09.

## Self-Check: PASSED

The created scope module is present, both task commits are on the phase branch, and the verified source diff is committed.

## Next plan

Ready for 09-09.
