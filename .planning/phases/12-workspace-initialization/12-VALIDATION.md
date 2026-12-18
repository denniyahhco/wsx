---
phase: "12"
slug: "workspace-initialization"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-18"
---

# Phase 12 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Seeded from
> 12-RESEARCH.md §Validation Architecture; the planner fills the per-task map.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo-nextest (unit tests in `src/`, `tests/harness`, `tests/cli.rs`, `tests/if02_scan.rs`) |
| **Config file** | `scripts/check.sh` (always `--no-tests=fail`) |
| **Quick run command** | `scripts/check.sh test -E 'test(=<module>::<name>)'` (one test per command, chained with `&&`) |
| **Full suite command** | `scripts/check.sh all` |
| **Estimated runtime** | ~300 seconds (full suite) |

---

## Sampling Rate

- **After every task commit:** the named tests the task touches, one command each
- **After every plan wave:** `scripts/check.sh all`
- **Before `/gsd-verify-work`:** `scripts/check.sh all` and `scripts/check-in-container.sh all` green
- **Max feedback latency:** 60 seconds per named test

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| (filled by planner from the requirement map below) | | | | | | | | | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Requirement Map (from research)

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest over unit tests in `src/` and the `tests/harness` integration target (`wsx::harness`), plus `tests/cli.rs`, `tests/if02_scan.rs` |
| Config file | `scripts/check.sh` (always `--no-tests=fail`) |
| Quick run command | `scripts/check.sh test -E 'test(=<module>::<name>)'` (one test per command) |
| Full suite command | `scripts/check.sh all` |

### Phase Requirements -> Test Map
All test names are proposals; every row is a Wave 0 gap. Each refusal test pairs with an active control showing the opposite outcome (D-19).

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| INIT-01 | Preview writes nothing (refs, config, index bytes, status, no `wsx/init` dir) | harness | `scripts/check.sh test -E 'test(=init::preview_writes_nothing)'` | ❌ Wave 0 |
| INIT-01 | Preview lists every A/M/D path with status and the integration ref+commit | harness | `... -E 'test(=init::preview_lists_every_difference)'` | ❌ Wave 0 |
| INIT-01 | Settings show sources flag/config/inferred/default | unit (`src/model`) | `... -E 'test(=model::tests::init_settings_report_their_sources)'` | ❌ Wave 0 |
| INIT-01 | Two candidates -> `workspace_candidates` exit 3; `--workspace` control passes | harness | `... -E 'test(=init::two_candidates_need_workspace_flag)'` | ❌ Wave 0 |
| INIT-01 | `--base-ref upstream/next` suggests `next`; literal branch control | unit | `... -E 'test(=init::tests::remote_prefixed_base_ref_is_a_usage_error)'` | ❌ Wave 0 |
| INIT-01 | `--apply --dry-run` exit 2 | cli | `... -E 'test(=init::apply_with_dry_run_is_a_usage_error)'` | ❌ Wave 0 |
| INIT-02 | Repeated `--only`/`--modified`/`--preset` accepted for init only; other commands still refuse repeats | cli | `... -E 'test(=init::value_flags_repeat_only_for_init)'` | ❌ Wave 0 |
| INIT-02 | Proposal bytes round-trip (proptest over git paths incl. newline, non-UTF-8, edge spaces) | unit proptest | `... -E 'test(=init::propose::tests::proposal_round_trips)'` | ❌ Wave 0 |
| INIT-02 | Accepted proposal == `check::evaluate` empty (same function), mutated entry -> problem | unit | `... -E 'test(=init::tests::accepted_proposal_passes_check_evaluate)'` | ❌ Wave 0 |
| INIT-02 | `only` covering an integration path refused with hidden paths (D-07) | unit | `... -E 'test(=init::tests::only_hiding_a_shared_path_is_refused)'` | ❌ Wave 0 |
| INIT-02 | `modified dir` refused; exact file path accepted (C5) | unit | `... -E 'test(=init::tests::modified_must_equal_a_changed_path)'` | ❌ Wave 0 |
| INIT-02 | Redundant/covers-nothing/overlap/`shared` declarations refused (D-08, D-10) | unit | `... -E 'test(=init::tests::invalid_declarations_are_all_reported)'` | ❌ Wave 0 |
| INIT-02 | Presets propose only names in diff and absent on integration; `.gsd*` literal expansion | unit | `... -E 'test(=init::presets::tests::presets_skip_names_on_integration)'` | ❌ Wave 0 |
| INIT-02 | Preset source holds no IF-02 literal | existing | `... -E 'test(=real_tree_reads_no_agent_file)'` (existing scan, tests/if02_scan.rs:549) | ✅ |
| INIT-02 | Unclassified path blocks `--apply` (no ref/config change); classified control applies | harness | `... -E 'test(=init::unclassified_path_blocks_apply)'` | ❌ Wave 0 |
| INIT-02 | Over-64-KiB proposal refused before writes | unit | `... -E 'test(=init::propose::tests::oversized_proposal_is_invalid)'` | ❌ Wave 0 |
| INIT-03 | Apply in holder commits only `.wsx.conf`; staged and unstaged changes preserved byte for byte | harness | `... -E 'test(=init::apply_preserves_staged_and_working_changes)'` | ❌ Wave 0 |
| INIT-03 | Apply with branch not checked out uses temp worktree, removes it, branch moved by expected-old update | harness | `... -E 'test(=init::apply_without_checkout_uses_a_temp_worktree)'` | ❌ Wave 0 |
| INIT-03 | Workspace moved between revalidation and publish -> `workspace moved` refusal, branch untouched | unit (inject hook like cut's `tests::inject`) | `... -E 'test(=init::tests::moved_workspace_refuses_publish)'` | ❌ Wave 0 |
| INIT-03 | Rejecting pre-commit hook: refusal with hook stderr; own staging undone; user staging intact | harness | `... -E 'test(=init::rejecting_hook_leaves_no_trace)'` | ❌ Wave 0 |
| INIT-03 | Rewriting pre-commit hook: `hook_changed_commit`, no config written | harness | `... -E 'test(=init::rewriting_hook_blocks_the_config_write)'` | ❌ Wave 0 |
| INIT-03 | Merge in progress in holder refuses; clean control applies | harness | `... -E 'test(=init::operation_in_progress_refuses_apply)'` | ❌ Wave 0 |
| INIT-03 | Existing `.wsx.conf` in worktree (tracked/untracked/ignored/index-only) refuses | harness | `... -E 'test(=init::existing_worktree_manifest_refuses)'` | ❌ Wave 0 |
| INIT-03 | Config conflict refuses naming key, value, scope, origin; equal value kept | harness | `... -E 'test(=init::config_conflict_refuses_before_writing)'` | ❌ Wave 0 |
| INIT-03 | `config.lock` present -> `locked` after commit; rerun completes keys only | harness | `... -E 'test(=init::locked_config_then_rerun_completes_keys)'` | ❌ Wave 0 |
| INIT-03 | Second apply: `already_initialized`, exit 0, no new commit (ref and reflog unchanged) | harness | `... -E 'test(=init::second_apply_is_already_initialized)'` | ❌ Wave 0 |
| INIT-03 | Unparsable existing manifest (Python-style) refuses and names the docs page | harness | `... -E 'test(=init::legacy_manifest_refuses)'` | ❌ Wave 0 |
| INIT-03 | Signed fixture: init commit is signed (`RepoConfig::with_signing`) | harness | `... -E 'test(=init::apply_commit_is_signed)'` | ❌ Wave 0 |
| INIT-04 | gsd-core-shaped fork fixture: apply, `wsx check` exit 0, `install-hooks`, personal push refused, clean push allowed to local bare remote | harness | `... -E 'test(=init::fork_layout_end_to_end)'` | ❌ Wave 0 |
| INIT-04 | gsd-pi-shaped fixture: same chain | harness | `... -E 'test(=init::single_remote_end_to_end)'` | ❌ Wave 0 |
| INIT-04 | Preview with no differences exits 0 with an empty proposal | harness | `... -E 'test(=init::preview_with_no_differences)'` | ❌ Wave 0 |
| INIT-04 | Real-repo read-only evidence (gsd-core, gsd-pi) | manual-only (evidence files) | snapshot procedure above | n/a: personal repos must not enter tests (D-18) |
| IF-01 | init.v1 schema pinned; every-command and schema contract cases | harness contract | `... -E 'test(=contract::every_command_prints_one_json_object)'` and the schema-coverage tests | ✅ (needs init cases) |

### Sampling Rate
- **Per task commit:** the named tests the task touches, one command each.
- **Per wave merge:** `scripts/check.sh all`.
- **Phase gate:** `scripts/check.sh all` green, plus `scripts/check-in-container.sh all` for CI parity, before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `tests/harness/init.rs` scenario module, added to `harness_modules!` in `tests/harness/main.rs`.
- [ ] Fixture support for a workspace branch with no `.wsx.conf` and no `wsx.*` keys: `Fixture::new` always writes all four keys and both layouts commit a manifest [VERIFIED: tests/harness/fixture.rs:268-271 sets `wsx.sourceBranch`, `wsx.baseRef`, `wsx.baseRemote`, `wsx.pushRemote`]. Add a builder (for example `RepoConfig::uninitialized()`) that skips both.
- [ ] Fork-layout fixture with two bare remotes is available through `RepoConfig::with_remotes(base, push)` [VERIFIED: fixture.rs:141-146]; confirm it can also leave the fork's own `next` on the push remote to reproduce Pitfall 8.
- [ ] Contract: `init_cases("every")`, `init_cases("schema")`, `SCHEMA_PINS` entry, `docs/json/README.md` row.
- [ ] Test-only injection point in apply between revalidation and publish (pattern: `tests::inject(tests::Stage::BeforePublish)` in src/cut/mod.rs:836-837).

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Read-only previews of gsd-core and gsd-pi with identical before/after snapshots | INIT-04 | Personal repositories must not enter tracked tests (D-18) | Snapshot refs, local config, index and status; run `wsx init` with the D-18 flags; snapshot again; diff must be empty; store under the phase directory |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
