# Phase 6 plan set: adversarial review round 2 (2026-11-19)

Lanes: agy (gemini-3.8-flash-high), codex (gpt-6.1-sol, high), pi (deepseek-flash). All three returned; none dropped.
Target: HEAD 1fad131..50714d3 snapshot (round-1 fixes folded). pi re-checked each round-1 fix and found every one holds.
Every finding below was checked by the orchestrator against the plans, the code, or a scratch git 2.56.1 run.

## Confirmed blocking

1. **Shallow clones hide a personal commit from the range** (codex 1). 06-CONTEXT.md D-06 keeps "shallow boundaries included"; 06-02-PLAN.md:33. Scratch run: a depth-1 clone of a remote holding A (clean), B (adds .planning/secret), C (removes it): `rev-list C ^origin/develop` returns 1 commit and diff-tree lists only `code`; the full repository returns 2. The push is allowed while the pushed branch's real history carries B. Owner decision (D-06).
2. **Graft refusal fires before stdin** (pi 3). 06-04-PLAN.md:188 checks grafts "before stdin is read", so a delete (D-10) and the workspace branch to the push remote are refused too, unlike NoBaseRemote (06-04:129-131). Tied to item 1's decision on scope.

## Confirmed major

3. **Contract harness cannot drive pre-push** (agy 1). tests/harness/contract.rs:567-568 runs every case as `[name, "--json"]` with no stdin; 06-01-PLAN.md:296 adds pass/problems cases that need operands and a stdin line, without saying how the harness gains them.
4. **no_base_remote_refuses fixture cannot reach the guard** (codex 2). Fixture::build sets wsx.baseRemote (tests/harness/fixture.rs:263-267) and 06-04's steps never unset it; branches_from_develop already calls develop_checkout (tests/harness/guard.rs:65-66), so the explicit extra call duplicates the worktree.
5. **06-06 dropped 05-09's doctored-copy controls** (pi 2). 06-06 cites 05-09's shape but contains no doctored-copy step, so its list-identity and survivor checks are never shown to bite.
6. **The diff.relative scenario cannot discriminate** (pi 1). pi measured that git runs the hook at the worktree root, so the "push from sub/" scenario exits 1 with or without --no-relative. (Not re-run by the orchestrator.)
7. **RESEARCH still contradicts the plans** (codex 3, pi 6): the data-flow diagram parses stdin before discover and resolve (06-RESEARCH.md:200 vs 06-01:219-222), and the layout block names src/guard/input.rs and src/git/reads.rs (06-RESEARCH.md:224-226) where the plans use src/git/push.rs and src/git/range.rs; 06-VALIDATION:65-68 inherits the dead filter.

## Confirmed minor

8. 06-01:312's exit-codes row says pre-push never exits 3, but until 06-03 a discover NotARepo exits 3 (src/exit.rs:154) (pi 4).
9. 06-01:251-252 says every non-zero run prints the bypass hint; a usage error exits 2 from parse() without it (src/cli/mod.rs:34-49) (pi 5).
10. pre_push_never_prints_the_url's control ("the URL is in the argv") cannot hold for the usage case, which passes no operand (agy 3).
11. Outside any repository, the D-04 fallback's git config --local fails, so pre-push exits 6 with the WSX_SKIP hint (agy 4); decide and document.

## Suspected / disputed

- agy 2: the operand literal contradiction is not in the plan text (06-01:175-176 uses bare names, and the usage rule adds the brackets). Disputed.
- codex 4: graft check/use race (a graft created between the check and the range read). Speculation; cheap mitigation is to run range children with grafts disabled, if git allows it (unmeasured).
- agy 5, agy 6, pi S1-S4: speculation (no clean-push control without origin, IF-02 masking count, mutation filter, per-ref deadlines, list/unviable identity, remote-name normalisation).
