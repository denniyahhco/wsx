# Phase 6: Pre-push guard - Context

**Gathered:** 2026-11-19
**Status:** Ready for planning

<domain>
## Phase Boundary

The Rust pre-push guard: invoked by a config-based `pre-push` hook, it reads the pushed refs from
stdin and refuses any push that would put a personal path (CONF-02) on any branch other than the
workspace branch. It checks the pushed tip's tree and every commit in the range (GUARD-01), reads
path names as raw NUL-separated, repo-relative bytes (GUARD-02), and fails closed once the repo is
configured (GUARD-03). The guard's Rust side is enabled in the guard scenarios (`tests/harness/guard.rs`).

Not in this phase: `wsx install-hooks` and the pre-commit guard (GUARD-04, Phase 11). Tests wire their
own config-based hook.

</domain>

<decisions>
## Implementation Decisions

The owner answered "you decide" for every area and for todo folding (2026-11-19). Every decision
below is Claude's call under that answer, except D-04 and D-11, which the owner chose explicitly after
an impact review the same day. None reverses a locked decision from an earlier phase; the
owner can challenge any of them at plan review.

### Hook entry point
- **D-01:** The hook runs `wsx pre-push <remote-name> <remote-url>` (git's two pre-push arguments) and
  reads git's `<local-ref> SP <local-oid> SP <remote-ref> SP <remote-oid> LF` lines from stdin. It is
  a `COMMANDS` entry (`src/cli/commands.rs`) like `check`, so it joins IF-01 (`--json` with a
  pinned v1 schema, documented exit codes) and IF-02 (no-GSD run plus devflow parity control) with no
  exceptions. — **Reversibility:** costly — the command name is what Phase 11's `install-hooks`
  writes into users' git config, and the schema pin is permanent once published (05 D-10).
- **D-02:** Exit codes reuse `ExitClass` (`src/exit.rs`): a push refused for personal paths is
  `Problems` (1); a fail-closed refusal takes the class of its cause (`InvalidConfig` 4, `Refused` 5,
  `GitFailed` 6). A not-configured repo exits 0 (04 D-16, D-21), not `NotConfigured` 3 as `check`
  does, because the guard must never block pushes in an unrelated repo.
- **D-03:** `WSX_SKIP=1` is read first, before any repo read, so it also bypasses the refusals in
  D-04. It exits 0 and prints one stderr line saying the guard was skipped. Only the exact value
  `1` skips. The docs say `--no-verify` disables every hook at once (GUARD-03).

### Refusals before the model exists
- **D-04:** (Owner decision 2026-11-19, replacing Claude's first call to refuse in every repository.)
  On a `Repo::discover` refusal (the environment refusals of phases 3 and 4: `ObjectStoreEnv`,
  `RefsNamespace`, `ReplaceBaseSet`, and the rest), the guard reads only `wsx.sourceBranch` from local
  config through the git binary, without gix discovery. If it is set, the repo is configured and the
  push is refused with the discover refusal's reason and fix, plus the `WSX_SKIP=1` bypass. If it is
  not set, the guard exits 0, as in any not-configured repo (04 D-16). Reason: fail closed in configured
  repos (CONF-07) without blocking pushes in unrelated repos. Each discover refusal needs a scenario
  proving that this config read answers correctly with that variable set, configured and not.
  This closes the STATE.md Phase 6 obligation. — **Reversibility:** reversible
- **D-05:** Research must confirm which variables git exports to a pre-push hook (`GIT_DIR` and any
  others) and that none of them trips a discover refusal. The SC1 scenarios through a real
  `git push` are the proof: a clean push must exit 0.

### Grafts and shallow repos (04 D-32 obligation)
- **D-06:** The guard reads the range, the per-commit diffs and the tip tree through the git binary
  (`Git::run`, as 04 D-23 does for the model's inputs), not through gix's `range_walk` or `tree_diff`.
  The guard then sees history exactly as git does; a grafted or shallow repo is refused (below). (Owner decision
  2026-11-19, replacing Claude's first call that grafts need no refusal.) A configured repo with a
  graft file (`info/grafts` in the common git dir, or one named by `GIT_GRAFT_FILE`) refuses the push
  with the reason and the fix (convert or remove the grafts), like Phase 4's replace-ref refusal: a
  graft can hide a commit carrying a personal path from the range while the real commit still reaches
  the remote (adversarial review 2026-11-19, reproduced on git 2.56.1). A shallow configured repo
  (`git rev-parse --is-shallow-repository` is true) is refused the same way, with the fix
  `git fetch --unshallow`: a shallow boundary hides a commit carrying a personal path from the range
  (review round 2, reproduced on git 2.56.1: a depth-1 clone's range shows 1 commit of the real 2).
  Both refusals apply only to refs that read a range: a delete and the workspace branch pushed to the
  push remote still pass, as for the missing base remote (owner decision 2026-11-19). The range
  children run with `GIT_GRAFT_FILE` set to a path that does not exist, which makes git read no
  grafts (measured on git 2.56.1: 3 commits with it, 2 under the graft), so a graft written after
  the check cannot hide a commit. An unconfigured repo exits 0.
  Every git child gets the 10 s timeout (04-18). — **Reversibility:** reversible
- **D-07:** The git reads use `-z` output with options that turn off the behaviour that can hide or
  rewrite a path: `--no-relative` (defeats `diff.relative`, GUARD-02), `--no-ext-diff`, no textconv,
  `--full-tree` for the tree listing. Renames are not detected (no `-M`/`-C`), so a rename appears as
  a delete of the old path plus an add of the new one and is caught in both directions. Merges are
  diffed against their first parent only. Research picks the exact plumbing commands.

### Range and ref edge cases
- **D-08:** The range for an updated ref is `<local-oid> ^<remote-oid> ^<base-remote>/<integration>`,
  each exclusion only when non-zero. It is never bounded by remote workspace refs (GUARD-01).
- **D-09:** (Owner decision 2026-11-19, replacing Claude's first call to exempt the workspace branch on
  every remote.) The workspace-branch exemption needs both the remote ref `refs/heads/<workspace branch>`
  and the destination: git's first hook argument must equal the model's push remote (`wsx.pushRemote`).
  A push of the workspace branch to any other remote, including the base remote in a fork layout, or to
  a URL that names no remote, is checked like any other ref. The local ref name is ignored, since git
  allows `HEAD` or any refspec source. Reason: the exemption lets the workspace branch reach the user's
  own remote; on the shared base remote it is the leak the guard exists to stop. (Owner decision
  2026-11-19, review round 3.) The name alone is not enough: `git -c remote.<name>.pushurl=<other> push <name>`
  hands the hook the push remote's name and the other URL, and the ref lands in the other repository
  (measured on git 2.56.1). The exemption therefore also needs git's second hook argument to equal one of
  the push remote's saved push URLs, read by `git remote get-url --push --all <wsx.pushRemote>` with
  command-scoped config dropped (`GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_COUNT` removed from the child).
  Measured: that read returns the saved URL under a one-off `-c` or `GIT_CONFIG_COUNT` override, applies a
  saved `pushInsteadOf` exactly as the hook argument does, and lists every saved `pushurl` (git runs the hook
  once per URL). The model's own reads of `wsx.pushRemote` for this decision drop command-scoped config the
  same way. Any mismatch, or a failed read, means the ref is checked. — **Reversibility:** reversible
- **D-10:** A delete (zero local oid) passes with nothing to check. A tag or any other ref is
  checked like a branch after peeling to a commit; a pushed object that does not peel to a commit
  refuses, failing closed.
- **D-11:** A remote old oid that is not in the local object store refuses the push as an
  unreadable range (required by GUARD-03 and ROADMAP SC4). A missing `<base-remote>/<integration>`
  ref also refuses (owner decision 2026-11-19), naming the fix `git fetch <base-remote>`. Rejected:
  falling back to the whole history, which lets nothing through but can refuse a clean branch for a
  personal path long gone from the integration branch, and is slow on large repos.

### Claude's Discretion
- **D-12:** The refusal report lists every refused ref, each offending path, and for range hits the
  commit that touched it, on stderr and in `--json`. It lists everything rather than stopping at the
  first hit.
- **D-13:** The guard takes its model from `model::resolve`/`require` before any other repo read
  (STATE.md read-order line). An invalid manifest fails closed (04 D-12).
- Module layout, the JSON payload's shape beyond D-12, and the plumbing commands are left to
  research and planning.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Requirements and roadmap
- `.planning/REQUIREMENTS.md` — GUARD-01..03, CONF-02 (personal paths), CONF-07 (configured, fail closed), IF-01, IF-02
- `.planning/ROADMAP.md` § Phase 6 — the five success criteria, including the always-pass/always-refuse mutation check (SC5)
- `.planning/reviews/m1-ws-adversarial/SUMMARY.md` — the two oracle push-guard bypasses that become `fixed:` scenarios (SC2)

### Prior decisions
- `.planning/phases/04-repo-model/04-CONTEXT.md` — D-12 (invalid manifest fails closed), D-15/D-16/D-21 (not configured, guard exits 0), D-22 (replace refs), D-23..D-28 (inputs through the git binary)
- `.planning/phases/05-divergence-check-and-command-contract/05-CONTEXT.md` — exit-code and `--json` contract, schema pinning (D-10), IF-02 scenario rule (D-15)
- `.planning/STATE.md` § Blockers/Concerns — Phase 6 obligations (discover refusals, D-16/D-21 guard behaviour, grafts/shallow D-32, read order)

### Oracle
- `bin/wsx` and the vendored oracle — reference only, frozen; the guard scenarios record its behaviour

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `tests/harness/guard.rs`: guard scenarios already recorded against the oracle (quoted names, new branch without own commits, merge resolution, fork layout, no-GSD), with Rust sides marked "not enabled until phase 6".
- `src/exit.rs` `ExitClass`, `exit::classify`: exit codes 0-6 and the error-to-class mapping.
- `src/cli/commands.rs` `COMMANDS`: command table; a new entry pulls in IF-01/IF-02 tests.
- `src/git/spawn.rs` `Git::run` / `run_with_input`: git-binary reads with timeouts.
- `src/model`: `model::resolve` / `require` give configured state, workspace branch, integration ref and personal paths.

### Established Patterns
- Inputs through the git binary, NUL-framed (04 D-23, 05 decisions on tree paths).
- Every scenario has a refused known-positive and a passing clean control; `rust_stderr` must be pinned when a Rust side is enabled (STATE.md).
- `src/git/repo.rs` already handles a hook's `GIT_DIR` and `GIT_INDEX_FILE`.

### Integration Points
- A config-based `pre-push` hook in test fixtures calls `wsx pre-push`; Phase 11 installs it for real.

</code_context>

<specifics>
## Specific Ideas

No specific requirements beyond the success criteria. Standard approaches are fine.

</specifics>

<deferred>
## Deferred Ideas

None. The discussion stayed within the phase scope.

### Reviewed Todos (not folded)
- Replace oracle-observed exit 128 under IF-01: belongs to the phases that enable sync (7) and cut (9), per the todo itself.
- Shell-quote the path in ForeignOwner's printed fix command: a git-adapter fix unrelated to the guard.
- Re-verify Phases 1-3 before milestone audit; Re-check Dependabot after first merge to main; GSD tdd.review-checkpoint commit types: matched on keywords only, not guard work.

</deferred>

---

*Phase: 06-pre-push-guard*
*Context gathered: 2026-11-19*
