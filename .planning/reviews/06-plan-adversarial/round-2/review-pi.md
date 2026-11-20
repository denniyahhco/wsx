Temp working tree removed; no tracked file touched (the snapshot has no `.git`; all runs were in `scratchpad/rev2work`, now deleted).

# Round-1 fixes: what actually holds

Verified against code/runs, in brief — these are **not** re-reported: raw `diff-tree --stdin --always -z --raw` framing (round-1 #1) is correct on git 2.56.1 (headers are bare id tokens, `:`-led records carry one path each); grafts are now refused in CONTEXT D-06 (`06-CONTEXT.md:60-65`, `06-RESEARCH.md:49`), so #2 is folded; the observer-before-adapter problem (#3) is real (`tests/harness/scenario.rs:822-825`) and the two cases moved to direct `#[test]s` — and `read_tree` uses `ls-tree -r` **without** `-t` (`tests/harness/outcome.rs:509`), so the empty-tree scenario passes the observer; hook **stdout**→push stdout, stderr→push stderr measured, so #4's `rust_stdout` fix is sound; one push per action (#5), the no-base-remote refusal (#6), the D-09 text in RESEARCH (#7), empty trees via `LIST_ARGS`' `-t` (`src/git/trees.rs:71-79`, measured) (#8) all hold. `cat-file --batch-check='%(objectname)'` prints a bare id for a present object and `<id> missing` for an absent one (measured), so 06-04's presence parser is writable. A forced `--dry-run` push over an unfetched remote commit does hand the hook the unfetched old id (measured), so 06-04's lynchpin is real.

## CONFIRMED

### 1. The `diff.relative` scenario cannot fail; the premise it states is false on git 2.56.1 — major

- `.planning/phases/06-pre-push-guard/06-02-PLAN.md:226` — "the push runs from the develop checkout's subdirectory sub/ (an untracked sub/keep.txt the fixture writes); wsx exits 1 naming .planning/r.md"
- `.planning/phases/06-pre-push-guard/06-02-PLAN.md:129` — "cwd for both: self.worktree().unwrap_or(self.git_dir())"
- `.planning/phases/06-pre-push-guard/06-02-PLAN.md:32` — "not that --no-relative is what makes it so … pinned by paths_args_pin_the_d07_flags and a source check, not by a behavioural control"

Failure scenario: `git push` chdirs to the **worktree root** before running the hook — measured on git 2.56.1: pushing from `work/sub` with a config-based hook prints `HOOK PWD=…/work`. So wsx never sees `sub/` as its cwd in this scenario (or in any real push), and `commit_paths` runs its child at `self.worktree()` anyway. The scenario therefore exits 1 whether or not `--no-relative` is in `PATHS_ARGS`, i.e. it is a green test that discriminates nothing, and ROADMAP SC2's diff.relative clause ("or one hidden by `diff.relative`, is refused") ends the phase with no behavioural evidence — only the grep at `06-02-PLAN.md:202`. The stated control (`git log --name-only` from `sub/`) would have to be a raw child in the unit test, not the guard's read, so it proves git's behaviour, never the guard's.

### 2. 06-06 dropped the negative controls 05-09 required for the mutation gate — major

- `.planning/phases/06-pre-push-guard/06-06-PLAN.md:248-249` — "The pass follows 05-09's proven shape (.planning/phases/05-…/05-09-PLAN.md lines 104-123)"
- `.planning/phases/05-divergence-check-and-command-contract/05-09-PLAN.md:117` (action step 4) — "Doctored copies … delete the last line of caught.txt in one … the third block with O at each of the first two must exit 1 printing \"tested mutants differ from the listed ones\"; the second block with O at the third must exit 1 printing \"unexplained survivors above\""
- `.planning/phases/06-pre-push-guard/06-06-PLAN.md:279` — the survivor check, with no doctored-copy requirement anywhere in 06-06

Failure scenario: SC5 is the phase's only mechanical proof, and its two self-referential checks (identity of `--list` vs caught+missed+unviable+timeout, and the survivor allowlist) are never shown to bite. A `cargo mutants --list` invocation that silently prints nothing for one file, or an allowlist comparison that degenerates (empty `cut -f1` output, a `while` subshell that swallows the first mismatch), produces a clean exit 0 and a SUMMARY claiming "always pass / always refuse caught". 05-09 closed exactly this with doctored copies; 06-06 cites that plan as its shape and leaves the controls out, which is the "clean first time, no negative control" shape this repo's rules single out.

### 3. The graft refusal is placed before stdin, so it contradicts D-10 and swallows every exempt push — major

- `.planning/phases/06-pre-push-guard/06-CONTEXT.md:83-84` — "**D-10:** A delete (zero local oid) passes with nothing to check."
- `.planning/phases/06-pre-push-guard/06-04-PLAN.md:188` — "guard::run: right after model::resolve answers Configured and **before stdin is read**, repo.graft_file()? Some(path) is Err(GraftsPresent { path })"
- `.planning/phases/06-pre-push-guard/06-04-PLAN.md:134` — "a configured one refuses every push while it has grafts, as D-06 words it"
- contrast `.planning/phases/06-pre-push-guard/06-04-PLAN.md:129-131` — "Only a push with a checked ref refuses: a delete, or the workspace branch to the push remote, reads no range and needs no bound."

Failure scenario: grafts only affect the **range** read, yet the check fires before stdin, so in a repo with a stale `info/grafts` a user cannot push the workspace branch to their own remote, cannot push an unrelated clean branch, and — the case that matters — cannot *delete* the ref that leaked, which is the recovery path the phase documents (`docs/guard.md`, GUARD-03's "reason and the fix"). D-10 states the delete passes "with nothing to check"; 06-04 makes it refuse with no path forward except editing git internals. The plans also now disagree about which refusals are ref-scoped: NoBaseRemote is deliberately per-checked-ref, GraftsPresent is per-push, and 06-05's docs/guard.md outline (`06-05-PLAN.md:124`) documents both in the same list without distinguishing them.

### 4. `docs/exit-codes.md` row written in 06-01 states a fact the same commit makes false — minor

- `.planning/phases/06-pre-push-guard/06-01-PLAN.md:312` — "3 says pre-push never exits 3 (an unconfigured repository passes)"
- `.planning/phases/06-pre-push-guard/06-01-PLAN.md:186` — "Repo::discover (an Err refuses with its class here; 06-03 replaces this branch with the D-04 fallback)"
- `src/exit.rs:154` — `git::Error::NotARepo { .. } => (ExitClass::NotConfigured, "not_a_repo")`

Failure scenario: at the commit 06-01 ships, `wsx pre-push` outside any repository (and any `discover` refusal that classifies as 3) exits **3**, which the new documentation row says never happens. Nothing fails, because the exit-codes test checks rows, not prose — the wrong sentence survives until 06-03 changes the behaviour to 6 and 06-05 re-documents it. A user reading exit 3 docs for a wave-3 checkout gets the opposite of the truth.

### 5. "Every non-zero run prints the bypass hint" is unachievable for the usage path, and untested — minor

- `.planning/phases/06-pre-push-guard/06-01-PLAN.md:251-252` — "the CLI prints it as the last diagnostic of every run that exits non-zero, before the verdict"
- `src/cli/mod.rs:34-49` — `match parse(&args) { … Err(usage) => usage_error(&usage) }`; `fn usage_error` at `src/cli/mod.rs:118` never calls `run_pre_push`
- `.planning/phases/06-pre-push-guard/06-01-PLAN.md:389` — the usage tests pin only the message, the usage lines and the JSON kind

Failure scenario: `wsx pre-push` with zero operands (the commonest human mistake) exits 2 and prints no `WSX_SKIP=1` hint, because the rejection happens in `parse`, before any command code; the contract sentence is therefore either false or unenforced, and `contract::pre_push_refusal_names_the_bypass`'s controls (`06-01-PLAN.md:351`) cover only the exit-0 cases, never the exit-2 one.

### 6. RESEARCH and VALIDATION still point the executor at modules the plans do not create — minor

- `.planning/phases/06-pre-push-guard/06-RESEARCH.md:224` — "src/guard/input.rs    # ref-line grammar"; `:226` — "src/git/reads.rs      # + range_commits(), commit_paths()"
- `.planning/phases/06-pre-push-guard/06-RESEARCH.md:380` — "unit in `src/guard/input.rs` | `-E 'test(=guard::input::tests::<name>)'`"
- `.planning/phases/06-pre-push-guard/06-VALIDATION.md:65,68` — "From 06-RESEARCH.md § Validation Architecture (planner maps these to tasks)" / "Ref-line grammar unit tests in the guard input module"
- against `.planning/phases/06-pre-push-guard/06-01-PLAN.md:140-141` — "The stdin grammar lives in src/git/push.rs, not src/guard/input.rs as research suggested" and `06-02-PLAN.md:100` "src/git/range.rs, declared mod range"

Failure scenario: 06-01-PLAN.md:136 tells the executor to read RESEARCH 192-311 as source of truth and 06-02 to read from it, so the "recommended layout" is read as instruction while contradicting the pinned contract in the same document set; and VALIDATION (the file `gsd-validate-phase` consumes) carries a wave-0 test filter that can never match anything (`guard::input::tests::*`), so a validation run keyed on it registers a coverage gap for tests that exist under another name — or, with `--no-tests=fail`, simply fails. Round 1 fixed the same staleness for D-09 in this file and missed the adjacent layout block.

## SUSPECTED

### S1. The mutation pass's test filter can manufacture dishonest "equivalent" entries — speculation, minor

`06-06-PLAN.md:277` filters mutation runs to `test(/^guard(_env)?::/) | test(/^git::(push|range)::/) | test(/^contract::/) | test(/^exit::/)`, excluding `model::tests`, `scenario::` and `registry::`. A mutant in `src/guard/mod.rs` killed only by, say, `registry::every_scenario_is_well_formed` or `model::tests` will be reported *missed*, and `06-06-PLAN.md:274` offers "when it is equivalent (no input can tell it apart)" as the escape. That write-up would be false. What would settle it: run the same pass unfiltered once and diff `missed.txt`.

### S2. Per-ref child deadline multiplies — speculation, minor

`06-02-PLAN.md:129` keeps `Git::run`'s 10 s deadline, and the guard spawns `rev-list` + `diff-tree` per checked ref. A `git push --all` / `--mirror` over N refs can therefore burn ~20N s before refusing, inside a hook users wait on. Round 1 measured the single-range case only; nobody has timed a multi-ref push. What would settle it: time the harness's `two_refs_one_leaking_refuses` fixture with an artificially large range.

### S3. The `--list`/`unviable` identity check may fail on every run — speculation, minor

`06-06-PLAN.md:279` requires `cmp` equality between `cargo mutants --list` output and `caught+missed+unviable+timeout`. If cargo-mutants' `--list` omits mutants it classifies unviable (which is what `unviable.txt` exists to record), the comparison can never be equal and the phase gate fails after a two-hour pass. 05-09 used the same construction, so this can only hold if that phase's pass produced zero unviable mutants. What would settle it: `cargo mutants --list` vs `mutants.out/unviable.txt` on any crate with a known unviable mutant.

### S4. `exempt` compares bytes with a remote name git may normalise — speculation, minor

`06-01-PLAN.md:232-234` requires byte equality between git's first hook argument and `model.push_remote`. Every measurement in the plans uses an explicit `git push origin …` with `hook.*` config. Pushes that name the remote through URL-rewrite (`url.<base>.insteadOf`), `remote.pushDefault` or a `branch.<name>.remote` other than the pushed one were never run; any divergence fails closed (guarded, refused), which is safe but would refuse the workspace branch on the user's own remote. What would settle it: one push with `insteadOf` rewriting the configured remote's URL and one with `remote.pushDefault`.
