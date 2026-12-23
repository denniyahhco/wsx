# Phase 12 external review fix evidence

The consolidated review of ec8aa7f..c5efeae supplied the findings. The fix round started from 053d246, which had the same code. Commit a3d9b5b addresses #129 and #130 and adds the lock-release assertions for #128.

| Finding | Failing control | Result on the fix |
| --- | --- | --- |
| Live symbolic holder before staging | The new CLI case on 053d246 advanced the workspace tip while refusing | The same case refuses with `committed: false`, preserves both refs, index, and config, leaves no manifest file, and applies after switching to the direct workspace branch |
| Alternate index during uncertain rollback | The new CLI case on 053d246 failed on the missing index distinction in the guidance | Both real index cases pass. The staged entry remains only in the index used by init. The diagnostic identifies the standard index and explains inspection of the original alternate index. The linked-holder case and generated rollback guidance checks pass |
| Recovery after Git committed | The existing dangling-alias fixture with the added guidance assertion failed on 053d246 | The fixture names the verified commit in both JSON fields, preserves config, and states that a rerun without declaration flags needs `--accept-existing-manifest`. The ordinary and unborn post-commit controls pass |
| Prepared ref lock | The controlled read proves the real ref lock is present while prepared | Post-prepare read failures and symbolic refusals now assert the lock is gone, along with the existing ref, config and worktree assertions. Both lost-reply branches assert lock release following the real update |
| Live symbolic holder introduced after staging | Restoring only the final recursive HEAD read in an isolated build made the workspace tip advance. The targeted case failed with nextest exit 100 | An injected Git fixture creates a real alias after staging. The fix refuses before commit, preserves the workspace tip and alias, removes init's staged file, and leaves config unchanged. The pinned CI image passed this selector (run 6c3ed4ba-3af9-4067-b71c-50e3e68a7852) |

Saved logs are in `.gsd/tdd-evidence/261223-pe1/`. The baseline nextest exit was 100 for the three CLI failures. The independent GSD code reviewer checked the implementation and test signal and identified the last pre-commit test gap. The branch-local code graph was refreshed. Formatting, Clippy, the pinned cargo-deny dependency audit, cargo-machete, and image parity passed.

WR-22 still records the controlled late publication observations. The unlocked, multi-command kind-and-tip read after a lost reply was not shown to produce an incorrect result in an actual apply.


## Full verification

The final code passed `scripts/check-in-container.sh all` in the pinned CI image.
Nextest run 42340b41-8838-4c50-9d7c-a1929c8f9d7d recorded 1,998 passes and 27 skips and the gate ended
with `check.sh: all OK`.

The sandboxed host gate reported `Summary [1172.970s] 1997 tests run: 1921 passed (2 slow), 76 failed, 27 skipped`. Its ownership fixtures
could not map subordinate UIDs in the sandbox. Starting the focused host rerun before
the first run finished also replaced its shared test binary, causing later launch
errors. Focused host reruns with UID-map access passed 11 of 12
cases. The pinned full run used a separate build volume and is the final gate.
