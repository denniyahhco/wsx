# Phase 6 plan set: adversarial review round 3 (2026-11-19, final under tier A)

Lanes: agy (gemini-3.8-flash-high), codex (gpt-6.2-sol, high). pi (deepseek-flash) SKIPPED (DeepSeek peak hours, 20:55 EST).
agy hit its 30 min print timeout while a background `cargo nextest list` ran; its review is complete (both closing sections present).
Target: HEAD 95e5296 snapshot. Both lanes confirm every round-2 fix holds except as noted below.
Orchestrator checks on git 2.56.1 are marked "measured".

## Confirmed critical

1. **A one-off push URL defeats the workspace exemption** (codex 1). `git -c remote.origin.pushurl=<other> push origin` hands the hook `origin <other>` and lands the ref in the other repository (measured); the D-09 exemption compares only the name. Owner decision (D-09).
2. **The shallow race is accepted on a false premise** (codex 2, agy 6). 06-04 says git has no shallow switch; `GIT_SHALLOW_FILE` pointed at an absent path restores the full range under a shallow marker (measured: 3 commits vs 2). Fix: set it on the range children beside `GIT_GRAFT_FILE`.

## Confirmed major

3. A missing integration ref fails model resolution before stdin, so a delete exits 4 against D-10 (codex 3; cites src/model/mod.rs:531, not re-run).
4. 06-06's freshness check omits `tests/`, so a mutation result survives a later test change (codex 4, codex ran the checker).
5. 06-05 asks contract failure cases to assert `kind`, which 06-01's `JsonCase`/`json_case_failure` cannot express (agy 2).
6. 06-CONTEXT.md D-06 still says "shallow boundaries included" before the shallow refusal (agy 3).
7. `GIT_GRAFT_FILE=` (empty) makes git read no grafts (measured: 3 commits under an info/grafts that gives 1), but 06-04's `graft_file` refuses any set value (agy 4).

## Confirmed minor

8. 06-02's NUL grammar does not say the final terminator yields no token (agy 1, labelled critical by agy; the plan says stdout ends in NUL, so this is a wording gap).
9. 06-RESEARCH.md:114 places discover routing in `guard`; 06-03 puts it in `src/cli/mod.rs` (agy 5).
10. 06-RESEARCH.md:391-392 and 06-VALIDATION.md:69 still describe the missing-manifest case on the pushed tip as a scenario (codex 5).

## Suspected / disputed

- None beyond the above.
