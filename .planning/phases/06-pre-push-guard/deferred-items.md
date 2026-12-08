## Deferred Items

- cargo-mutants 27.1.0 drops the executable bit when it copies the tree into its build directory
  status: resolved
  **Moved (2026-12-08):** tracked as GitHub issue #45 (harness sets copied modes from the index).
  **What:** in the copy, `tests/oracle/check-workspace-divergence.sh` and `tests/oracle/hooks/pre-push` lose their mode bits (0700 in the checkout, 0600 in the copy), so the harness's oracle copy (`tests/harness/oracle.rs` `copy_tree`, `fs::copy`) carries the lost bit on and the pre-push hook exits 126 "Permission denied". Found by 06-06's first pass: the unmutated baseline failed on `guard::fork_layout::oracle` and no mutant was tested; the same test passes in the checkout.
  **Bypass (06-06):** the pass's nextest filter excludes `::oracle` cases (`& !test(/::oracle$/)`, 28 of 172 tests). An oracle case runs devflow's scripts only and never wsx, so it cannot catch a mutant in the files the pass mutates.
  **Fix options:** the harness sets each copied oracle file's mode from the git index (`provenance.rs` already reads it), or a later cargo-mutants keeps modes.

- 06-06's freshness-control block races git's auto maintenance in its scratch clone
  status: resolved
  **Moved (2026-12-08):** tracked as GitHub issue #43, scheduled into phase 8 (operator's decision).
  **What:** the control commit in `target/gsd/06-06-fresh-control` starts git's detached auto maintenance, which writes `.git/objects/info/commit-graphs/` while the block's `rm -rf` runs, so the removal fails "Directory not empty" and the block exits 1 "left behind" before it judges the control. Reproduced twice (once with hooks disabled too); with `maintenance.auto=false` alone the block exits 0 and the clone is gone.
  **Bypass (06-06):** the block ran unchanged with `GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=maintenance.auto GIT_CONFIG_VALUE_0=false` in its environment.
  **Fix:** a later plan that copies this control adds `-c maintenance.auto=false` to the clone's commit.

- GSD tooling (not this phase's subject): after 06-07, `state.advance-plan` left STATE.md "Plan: 6 of 6" although 7 plans and 7 summaries exist (ROADMAP correctly shows 7/7). Not hand-corrected; the Status line ("Phase complete — ready for verification") is right.
  status: resolved
  **Closed (2026-12-08):** GSD tooling, outside wsx's scope. Not filed upstream: it was not re-run on the current GSD release; file it if it recurs.

- GSD tooling (not this phase's subject): the execute-phase post-merge test gate sniffs `cargo test` because `workflow.test_command` is unset, and under `cargo test` four `tests/gate_controls.rs` cases fail on nextest version resolution (`coverage_runs_cargo_llvm_cov_with_setup_disabled`, `repo_tools_dir_wins_over_a_shadowing_nextest`, `repo_tools_nextest_wins_when_cargo_home_bin_is_on_path`, `stale_cargo_home_nextest_hint_installs_into_cargo_home`: "cargo-nextest run as 'cargo nextest' reports 'cargo-nextest 0.9.152', expected 0.9.148"). The same cases pass under `scripts/check.sh all` (1053 run, 1053 passed) at the 06-07 head; 06-07 touched none of their files.
  status: resolved
  **Fixed (2026-12-08):** `workflow.test_command` set to `scripts/check.sh all` with `gsd-tools config-set`.
  **Bypass (06-07 run):** the post-merge gate was taken as `scripts/check.sh all`, the repo's canonical gate.
  **Fix options:** set `workflow.test_command` to `scripts/check.sh all`; separately decide whether `gate_controls` should hold under bare `cargo test`.

- TDD gate override for 06-07 (operator decision, 2026-11-20)
  status: resolved
  **Closed (2026-12-08):** the current GSD gate accepts a `fix` commit as GREEN (upstream #5274), so this override no longer applies.
  **What:** `tdd.review-checkpoint` blocks 06-07 with "missing: GREEN" because its GREEN commit is `fix(06-07): read gitlink changes whatever the submodule ignore config` (6bf2767), not `feat(06-07): ...`. The plan prescribed `fix`; the RED commit `test(06-07)` (d63cf95) precedes it and the executor recorded RED_EVIDENCE_OK.
  **Decision:** the operator chose to keep `fix` and treat the gate as advisory for this plan; history was not rewritten. GSD's convention has no GREEN type for a bug-fix TDD plan.
