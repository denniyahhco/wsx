## CONFIRMED

All items below were verified by reading the named lines, or by a git 2.56.1 run in a temp directory (since removed). No tracked file was modified.

---

### 1. RESEARCH.md still specifies the *pre-amendment* D-09 exemption — the exact leak the phase exists to close
**Severity: blocker** (it is the security-boundary rule, in the document the plans are ordered to read)

- `06-RESEARCH.md:60` — "**D-09:** The workspace-branch exemption matches on the remote ref: `refs/heads/<workspace branch>`. The local ref name is ignored, since git allows `HEAD` or any refspec source."
- `06-RESEARCH.md:210` (data flow) — "`remote ref == refs/heads/<workspace_branch> ──▶ skip              (D-09)`" — no destination check.
- `06-RESEARCH.md:341` — same file, later section: "the workspace branch is exempt only when git's first hook argument is the push remote (`wsx.pushRemote`); pushed to any other remote, the base remote included, or to a URL, it is checked".
- `06-CONTEXT.md:72-78` — the amended D-09 ("needs both the remote ref … and the destination").
- `06-01-PLAN.md:178` tells the implementer to read exactly this: "06-RESEARCH.md lines 138-164 (hook protocol table, D-05 probe) … 192-311 (data flow, layout, patterns …)" — line 210 is inside 192-311.

**Failure:** RESEARCH contradicts itself across 80 lines, and the stale half is the one the plans are pointed at. Any later reader (Phase 11's `install-hooks` line, Phase 13 `status`, GUARD-04) who takes D-09 from RESEARCH writes the exemption on the remote ref alone. That is precisely the fork-layout leak in `REQUIREMENTS.md:135` ("in it pushing the workspace branch to the base remote must refuse") and in `06-CONTEXT.md:75-77`. The plans implement the amendment; the spec they cite does not. A review of the *plan set* cannot catch a later phase that re-reads the source.

---

### 2. The range bound is a **local** branch when no remote is named `origin`, so the range silently narrows below GUARD-01
**Severity: major** (fail-open path, no scenario)

- `REQUIREMENTS.md:133` (GUARD-01b) — "The range is bounded by the remote ref's old value and `<base-remote>/<integration>`".
- `06-02-PLAN.md:118-119` — "exclusions = old (when Some) then `model.integration.tip`".
- `src/model/mod.rs:479-483` `default_remote` returns `None` when `origin` is not defined; `src/model/mod.rs:593-597` `rung_prefix(None) => BRANCH_PREFIX` (`refs/heads/`); `src/model/mod.rs:639-641` — "with no base remote, the local `develop`, then the local `next`".
- Every fixture preset sets a base remote: `tests/harness/fixture.rs:112-141` (`devflow`: base `origin`; `no_gsd` delegates; `with_remotes("upstream","origin")`). No scenario in 06-01 … 06-06 builds a configured repo without one.

**Failure (by inspection; the end-to-end run was not executed):** a configured repo (`wsx.sourceBranch` set, `.wsx.conf` at the workspace tip) whose remotes are `upstream` only, or which is pushed to a URL — a case the phase itself supports (`06-01-PLAN.md:45`, "a push to a URL … is checked"). `base_remote` is `None`, so `integration.tip` is `refs/heads/develop`. Put an add-then-remove of `.planning/a.md` on local `develop`, build `feature/x` on it and push: the exclusions remove those two commits from `rev-list`, the tip tree is clean, and the guard exits 0 while the pushed objects carry the personal blob to the shared branch. That is SC1's own known-positive shape (`ROADMAP.md:284`, "a range that adds and then removes a personal file"), defeated by the bound. The plan never records that it substitutes a local ref for GUARD-01's `<base-remote>/<integration>`, and no scenario pins the no-base-remote behaviour either way.

---

### 3. The real-push adapter runs **one `git push` per update** into **one record file** — a two-ref action reports only the last push's exit
**Severity: major** (false-green generator in the phase's primary evidence)

- `06-01-PLAN.md:289` — "write an executable /bin/sh wrapper … that runs the built WSX with `"pre-push"` and `"$@"`, **writes its exit code to a record file beside it** … Spawn `git push --dry-run <remote> +<local_ref>:<remote_ref>` **per update** … Return `ActionRun` with **the** recorded exit".
- `tests/harness/action.rs:45-52` — `PrePush { updates: Vec<PushUpdate> }`, N updates in one action; `tests/harness/action.rs:78-84` — one stdin line per update.
- `REQUIREMENTS.md:131` (GUARD-01) — "reads the real pushed refs from stdin (config-based hooks give every hook the full list)"; `06-CONTEXT.md:96` (D-12) — "lists every refused ref".

**Failure:** any scenario carrying two updates (the type allows it; `git push origin a b` is the normal form) spawns two pushes writing the same record file; the second overwrites the first. An expected exit of 1 with the leak on the first ref is reported as 0 when the second ref is clean — the scenario passes with the leak present. It also means D-12's multi-ref report and GUARD-01's "full list" clause can never be observed through a real push: `06-05-PLAN.md` Task 1's two-ref case is a direct CLI invocation with hand-written stdin, and every registered scenario uses exactly one `PushUpdate` (checked: `tests/harness/guard.rs`, `provenance.rs:341-344`).

---

### 4. GUARD-02's `diff.relative` clause cannot fail: the plumbing read ignores `diff.relative` with or without `--no-relative`
**Severity: minor** (criterion not falsifiable; the flag is unpinned)

Verified on git 2.56.1 in a scratch repo (`-c diff.relative=true`, run from `sub/`):
`git log --name-only` printed **no paths** (control live), `git diff-tree -r --name-only` printed **all paths**, and adding `--no-relative` changed nothing.

- `06-02-PLAN.md:30` — "SC2: `guard::diff_relative_cannot_hide_a_path::rust` refuses (exit 1) an add-then-remove pushed from a subdirectory with `diff.relative=true`".
- `06-02-PLAN.md:181` — the only grep pins are `--diff-merges=first-parent` and `--no-renames`; **`--no-relative` is never pinned**.
- `06-RESEARCH.md:187` already says so — "all paths, both times: the plumbing command ignores the config key".

**Failure:** delete `--no-relative` from `PATHS_ARGS` and both the scenario and `commit_paths_ignores_diff_relative` stay green; no test distinguishes the mitigated form from the unmitigated one. The mitigation in `06-02-PLAN.md`'s threat table (T-06-? "path hidden by `diff.relative`") has no control that bites. A `git log --name-only` read, which does honour it, would pass the same tests.

---

### 5. Every clean control is a branch `wsx new` never produces, and the phase's docs never say a `wsx new` branch is unpushable by design
**Severity: major** (the first push after Phase 11's install is refused, with a report naming commits the user did not make on that branch)

- `tests/harness/guard.rs:12-14` — "fixture rules: feature branches are made from `develop` in the integration checkout `work/.worktrees/develop`, **never from `workspace/dev`**".
- `REQUIREMENTS.md:91` (WTREE-01) — "`wsx new <branch>` … creates the branch and its worktree **from the workspace branch**".
- `06-02-PLAN.md:30` — `range_not_bounded_by_workspace_refs` **expects exit 1** for a branch whose history carries the workspace commits.
- `06-05-PLAN.md` Task 2 (docs/guard.md contents) enumerates tips, ranges, the exemption, fail-closed, both bypasses — and never states this consequence.

**Failure:** after `REL-01` installs the hook, `git push` of a branch made by `wsx new` is always refused, because the range contains the workspace branch's `.planning` commits. The refusal lists paths under commit ids the user never touched on that branch, which reads as a false positive; the only pushable artefact is the `wsx cut` PR branch (`REQUIREMENTS.md:107`, PRCUT-01), which no phase-6 scenario models. The guard is right; the phase ships it without the one sentence that makes the refusal legible, and with clean controls that are all in the shape `wsx new` does not create.

---

## SUSPECTED

### S1. A 10 s per-child deadline over the whole range can refuse a legitimate push on a large repo
**Severity: major if hit — speculation on the timing, confirmed on the mechanism**

`src/git/spawn.rs:36` `const CHILD_DEADLINE: Duration = Duration::from_secs(10)`; `06-02-PLAN.md:119` "`Git::run`'s 10 s deadline applies (04-18)". The deadline covers one `git diff-tree --stdin` child for *every* commit in the range plus the `rev-list` and `cat-file` children, on a machine with a cold object cache or a network-mounted `.git`. Overrun is `Error::GitTimedOut` → `git_failed` → the push is refused. I did not measure a large range; no plan measures it (`06-VALIDATION.md` "Estimated runtime: not measured at planning"), and the only relief is `WSX_SKIP=1`, which also disables every check. A race in which a slow disk turns into a blocked push is plausible; what would confirm it is one timed run of the four children in a repo with a long range.

### S2. `Report::refuses` may not be where SC5's mutation lands, because the exit decision is in the CLI
**Severity: minor — speculation**

`06-01-PLAN.md:206-209` makes `Report::refuses()` "the CLI's Problems-or-Success decision and 06-06's always-pass and always-refuse mutation target". `06-06-PLAN.md` then hard-requires the literal mutants `'Report::refuses -> bool with true'`, `'… with false'` and `'decide -> Vec<Hit> with vec![]'` to exist in `cargo mutants --list`. If review reshapes `refuses` (e.g. inlined into `run_pre_push`, or made a `match` on `hits.is_empty()`), cargo-mutants emits a different mutator name and the gate aborts; `06-06-PLAN.md:52-56` does provide the escape ("stop and report … that choice is the operator's"), so this is a known risk, but it is priced as free when it is not.

### S3. The stale D-04 / hook-environment facts rest on one git minor version
**Severity: minor — speculation**

`06-RESEARCH.md:330` (A1) — "Config-based hooks exist in every git ≥ 2.54 … only 2.56.0 and 2.56.1 were run", while `06-RESEARCH.md:346-347` reports "git 2.56.1 host, 2.56.0 image". `REQUIREMENTS.md:143` (HOOK-01) sets the floor at 2.54 on the strength of `research/WORKSPACE-MODE.md` R2, not a run. Phase 6 itself only ever exercises 2.56.x (`06-06-PLAN.md` Task 2 container gate). A user on 2.54/2.55 is outside every scenario the phase runs, so the "hook.wsxguard.command / .event supplied as GIT_CONFIG_COUNT pairs" adapter (and Phase 11's install) is untested exactly where the floor says it must work.
