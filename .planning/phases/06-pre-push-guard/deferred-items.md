## Deferred Items

- cargo-mutants 27.1.0 drops the executable bit when it copies the tree into its build directory
  status: open
  **What:** in the copy, `tests/oracle/check-workspace-divergence.sh` and `tests/oracle/hooks/pre-push` lose their mode bits (0700 in the checkout, 0600 in the copy), so the harness's oracle copy (`tests/harness/oracle.rs` `copy_tree`, `fs::copy`) carries the lost bit on and the pre-push hook exits 126 "Permission denied". Found by 06-06's first pass: the unmutated baseline failed on `guard::fork_layout::oracle` and no mutant was tested; the same test passes in the checkout.
  **Bypass (06-06):** the pass's nextest filter excludes `::oracle` cases (`& !test(/::oracle$/)`, 28 of 172 tests). An oracle case runs devflow's scripts only and never wsx, so it cannot catch a mutant in the files the pass mutates.
  **Fix options:** the harness sets each copied oracle file's mode from the git index (`provenance.rs` already reads it), or a later cargo-mutants keeps modes.

- 06-06's freshness-control block races git's auto maintenance in its scratch clone
  status: open
  **What:** the control commit in `target/gsd/06-06-fresh-control` starts git's detached auto maintenance, which writes `.git/objects/info/commit-graphs/` while the block's `rm -rf` runs, so the removal fails "Directory not empty" and the block exits 1 "left behind" before it judges the control. Reproduced twice (once with hooks disabled too); with `maintenance.auto=false` alone the block exits 0 and the clone is gone.
  **Bypass (06-06):** the block ran unchanged with `GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=maintenance.auto GIT_CONFIG_VALUE_0=false` in its environment.
  **Fix:** a later plan that copies this control adds `-c maintenance.auto=false` to the clone's commit.

- GSD tooling (not this phase's subject): after 06-07, `state.advance-plan` left STATE.md "Plan: 6 of 6" although 7 plans and 7 summaries exist (ROADMAP correctly shows 7/7). Not hand-corrected; the Status line ("Phase complete — ready for verification") is right.
