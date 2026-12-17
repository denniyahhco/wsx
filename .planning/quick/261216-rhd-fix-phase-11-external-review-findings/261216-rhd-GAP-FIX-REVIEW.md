---
status: issues_found
reviewed_head: 10f7a00decc03626594b74e05f5dbc904a84dad2
implementation: cff613af16ae1444a6ebe6c0d7d022e2b846ee5a
---

# Phase 11 gap-fix review

## Medium — Owner-execute umask prevents hook installation and removal

`Candidate::create` requests mode 0700 for its new directory at `src/git/config.rs:919`. The process umask can remove the owner's directory search permission. With umask 0177 the directory is created with mode 0600, and opening the candidate inside it fails with permission denied. This affects operations that change registration. The previous implementation created a sibling file and did not need search permission on a new directory.

In a disposable repository, `wsx install-hooks` returned exit 6 with umask 0177 and preserved the config bytes. Repeating the same invocation with umask 0077 succeeded. The same control on `wsx install-hooks --uninstall` also failed with 0177 and succeeded with 0077. Those masks differ only in the owner's execute bit. A native Git config write succeeded with 0177.

Establish mode 0700 on the exclusively created candidate directory before opening files inside it. Preserve cleanup on permission-setting failures and keep the process umask intact. Exercise install and uninstall with the restrictive mask through the CLI.

## Scope

Reviewed the private publication source and cleanup, cut-ref diagnostic classification, documentation, and regression tests changed in `cff613a`. The source, tests and docs at the reviewed head match the implementation commit.

The transaction and cut-record contract tests both passed in this review. These cover the two earlier findings. The full pinned suite was not rerun.

## Resolution

Commit `8fd939c` repairs the regression introduced by Dennis Kim's `cff613a`. The earlier installer transaction test used the inherited process umask and missed owner search being masked. WSX now sets mode `0700` immediately after creating the private candidate directory. A cleanup guard is already in place if setting permissions fails.

The new CLI test failed on the pre-fix code. On the repaired code, install and uninstall both passed under umask `0177`, preserving config mode and unrelated entries and leaving no lock or candidate behind. Three focused tests passed. The pinned gate exited 0 with 1,839 tests passed and 27 skipped. The dependency gate, cargo-machete and diff checks passed. Logs are under `target/gsd/phase-11-external-review/` with the `umask-` prefix.
