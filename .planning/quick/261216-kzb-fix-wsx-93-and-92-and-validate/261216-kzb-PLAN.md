---
quick_id: 261216-kzb
phase: quick
plan: 261216-kzb
type: execute
wave: 1
depends_on: []
files_modified:
  - src/git/config.rs
  - tests/harness/install_hooks.rs
  - tests/harness/contract.rs
autonomous: true
requirements: [HOOK-01, HOOK-02, HOOK-03]
must_haves:
  truths:
    - A normal main-worktree subdirectory supports install, no-op reinstall and uninstall.
    - The canonical common config and Git-native lock govern edits, and foreign origins still block writes.
    - The registry Husky 9.1.7 tarball passes its integrity and initializer checks and both hook marker families are retained.
  artifacts:
    - path: tests/harness/install_hooks.rs
      provides: Real Git regression and root and foreign-origin controls
    - path: tests/harness/contract.rs
      provides: Actual Husky manifest and coexistence checks
  key_links:
    - from: src/git/config.rs
      to: tests/harness/install_hooks.rs
      via: wsx install-hooks through the built binary
---

<objective>
Resolve WSX #93 and #92 within the rejected Validate result's repair scope. Leave the merge-created commits and stock Git 2.55.0 provenance decisions open. Keep the work local.
</objective>

<context>
@.planning/STATE.md
@.planning/phases/11-commit-guard-and-hook-installation/11-CONTEXT.md
@.planning/phases/11-commit-guard-and-hook-installation/11-VERIFICATION.md
@.planning/phases/11-commit-guard-and-hook-installation/11-04-SUMMARY.md
</context>

<tasks>
<task type="tracer" tdd="true">
  <name>Fix nested registration origin attribution for #93</name>
  <files>src/git/config.rs, tests/harness/install_hooks.rs</files>
  <behavior>
    Root installation and reinstallation succeed. A nested main-worktree invocation installs, reinstalls without rewriting config, and uninstalls. A genuine foreign origin blocks install and uninstall without a write.
  </behavior>
  <action>Add and run the real Git scenario against the original installer first. Preserve its raw result and original exit, and confirm that the nested assertion fails on wsx's own Git origin. Resolve relative origin paths at Git's actual config resolution base. Keep the existing common-directory discovery, canonical lock target, Git version guard and lock-before-read order. Keep canonical identity checks for all origins and D-02's exact-record ownership. Reference #93 in the fix commit.</action>
  <verify>
    <automated>scripts/check.sh test -E 'test(=install_hooks::registration_from_nested_main_worktree)'</automated>
    <automated>scripts/check.sh test -E 'test(=install_hooks::registration_respects_exact_keys_and_origins)'</automated>
    <automated>scripts/check.sh test -E 'test(=install_hooks::registration_serializes_and_rolls_back)'</automated>
  </verify>
  <done>The original installer fails the nested regression. The fix passes the exact regression, existing origin and transaction selectors and phase compatibility controls.</done>
</task>

<task type="auto" tdd="true">
  <name>Validate the registry Husky manifest for #92</name>
  <files>tests/harness/contract.rs</files>
  <behavior>
    The actual npm release declares its initializer in bin.husky. Running the unmodified initializer exercises ordinary commit and push with both user and wsx hook markers.
  </behavior>
  <action>Use the operator-provisioned release and SHA-512 sidecar. Retain actual-husky-failing-control.log and its original exit as the baseline, after confirming the failure is the manifest check and predates init. Assert the release's bin.husky value. Retain digest, manifest identity, initializer and generated dispatcher checks and the user-stub removal control. Retain raw actual-runtime results and both marker families before fixture cleanup. Reference #92 in the fix commit.</action>
  <verify>
    <automated>WSX_PHASE11_HUSKY_DIR="${WSX_PHASE11_HUSKY_DIR:?set the operator-provisioned release directory}" scripts/check.sh test -E 'test(=contract::installed_hooks_coexist_with_relative_husky_hooks)'</automated>
    <automated>env -u WSX_PHASE11_HUSKY_DIR scripts/check.sh test -E 'test(=contract::installed_hooks_coexist_with_relative_husky_hooks)'</automated>
  </verify>
  <done>Both exact lanes exercise coexistence. The retained actual-runtime evidence includes original exit and user and wsx hook markers.</done>
</task>
</tasks>

<verification>
Run affected exact selectors individually on the final candidate. Use the 11-04 evidence protocol for the installed-hook selectors, current supported Git and available real Git 2.55.0 evidence, keeping the pending provenance decision visible. Run the full project gate, dependency gate, cargo machete, image parity and pinned-image full gate through the documented route. Record original exits, actual runtime identities, unavailable evidence and relevant controls. Run a shallow advisory check after the wave for doc accuracy, leaked data, CI and build correctness, and external-state claims. Record drift in the working output and continue.
</verification>

<output>
Write the quick summary with both local fix commits and scoped validation evidence. Record both pending operator decisions without resolving them. Keep Phase 11 and its requirements open and leave ROADMAP.md alone.
</output>
