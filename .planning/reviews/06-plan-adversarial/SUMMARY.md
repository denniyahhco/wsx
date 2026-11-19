# Phase 6 plan set: adversarial review (2026-11-19)

Lanes: agy (gemini-3.8-flash-high), codex (gpt-6.1-sol, high), pi (deepseek-flash). All three returned; none dropped.
Target: HEAD cbe9580 snapshot, .planning/phases/06-pre-push-guard (06-01..06-06 PLAN, CONTEXT, RESEARCH, VALIDATION).
Every finding below was checked by the orchestrator against the plan text, the code, or a scratch git 2.56.1 run.

## Confirmed blocking defects

1. **Range parser turns every commit header into a path** (agy 1, codex 5). 06-02-PLAN.md:113-115 keeps a token equal to the next expected id "also as a path of the commit before it". Scratch run: `diff-tree --stdin --always -z` emits each header as its own token (`<empty-id>|<next-id>|code|`), so every commit but the last gains the next commit's id as a path; `commit_paths_keeps_an_empty_commit` (06-02:161) cannot pass, and a manifest entry spelling a commit id refuses a clean push.
2. **Grafts let personal history onto a non-workspace branch** (codex 1). 06-CONTEXT.md D-06 says grafts need no refusal. Scratch run: with `.git/info/grafts` hiding B (adds `.planning/secret`), `rev-list` returns 1 commit instead of 2, the push succeeds, and the remote `feature/x` has B in its history. Fixing it reverses D-06 (an owner question).
3. **Two GUARD-03 scenarios fail before the guard runs** (codex 2, 3). `run_case` calls `observe` before the adapter (tests/harness/scenario.rs:816-825); `observe` runs `cat-file commit` on every ref tip (outcome.rs:289-295) and `cat-file blob` on every tree blob (outcome.rs:508-535). So `missing_manifest_object_refuses` (06-04:173) and the tree-tag case of `non_commit_object_refuses` (06-02:245) abort in the observer; 06-02's "hook never ran" fallback is unreachable.

## Confirmed major

4. **Hook stdout goes to git push's stdout, not stderr** (agy 3). 06-03-PLAN.md:165 says the not-configured verdict "reaches git push's stderr because git sends a hook's stdout there". Scratch run with a config-based pre-push hook: the hook's stdout appeared on git push's stdout. The six unconfigured counterpart pins on stderr would fail.
5. **The real-push adapter keeps one exit per action** (pi 3). 06-01-PLAN.md:289 spawns `git push` per update and returns "the recorded exit" from one record file; a two-update action reports only the last push, and no real push ever hands the hook more than one ref line (GUARD-01 "full list", D-12).
6. **With no base remote the range is bounded by local `develop`** (pi 2). src/model/mod.rs:479-483 and :639-641; GUARD-01 says `<base-remote>/<integration>`. Unpushed commits on local develop are excluded from the range check. No scenario covers a configured repo without a base remote. (By reading; not run end to end.)
7. **06-RESEARCH.md still states the old D-09 rule** (agy 4, pi 1) at lines 60 and 210 (the data-flow diagram 06-01 tells the executor to read, lines 192-311), contradicting the owner's amendment and RESEARCH:341.

## Confirmed minor

8. **An empty `.planning` subtree passes both checks** (codex 4). 06-01-PLAN.md:215-216 drops tree entries because "a git tree always holds one". Scratch run: `git mktree` builds a commit whose `ls-tree -r -t` lists `040000 tree … .planning` and whose `diff-tree -r` lists nothing. Only a path name, no content.
9. **`--no-relative` has no control** (pi 4). RESEARCH:187 records that diff-tree ignores `diff.relative` either way; 06-02:181 pins only `--diff-merges=first-parent` and `--no-renames`, so the SC2 diff.relative scenario cannot fail.
10. 06-02-PLAN.md:181 joins two rg checks with the word "and" (agy 6).

## Suspected / disputed

- agy 2 (relative_work_tree trips git): premise is a relative GIT_DIR; 06-03:147-148 uses an absolute one. Disputed; not run.
- agy 5 (empty-line contradiction in 06-01): the quoted text is not in 06-01; not found.
- agy 7: a remote whose name equals its URL is treated as a URL push and loses the exemption (fails closed). Speculation, minor.
- agy 8, pi S1: the 10 s child deadline (D-06, 04-18) can refuse a long range. Mechanism confirmed in src/git/spawn.rs:36; timing not measured.
- pi S2: 06-06 hard-codes cargo-mutants mutant names; a reshaped `Report::refuses` aborts the gate (06-06 has the stop-and-report escape).
- pi S3: config-based hooks only run on git 2.56.x; the 2.54 floor is unmeasured (also RESEARCH A1).

## Residual risks and test gaps

- pi 5: the guard refuses every branch `wsx new` makes from the workspace branch (tests/harness/guard.rs:12-14 states it; WTREE-01 creates branches from the workspace branch). By design the pushable branch is the `wsx cut` PR branch, but docs/guard.md (06-05) never says so.
