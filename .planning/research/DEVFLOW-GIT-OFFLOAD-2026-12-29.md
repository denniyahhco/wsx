# What DevFlow's Phase 56 means for wsx (2026-12-29)

**From:** a DevFlow session, at the operator's request. **Status:** input for planning; nothing here is decided.
**Written, not committed:** the wsx checkout had another session's uncommitted work when this was added.
**DevFlow side:** `~/Github/devflow/.planning/spikes/002-wsx-git-offload/README.md` (spike 002, not run), DevFlow
issues #658, #659, #661.

## Why this is here

DevFlow's Phase 56 built `devflow init`, `doctor`, `start --base` and base-currency checks in DevFlow's own Rust.
Three external review rounds each found about ten new faults, nearly all in base choice, keeping the base current
with origin, and the git commands DevFlow prints. That is repo work, which wsx PROJECT.md (2026-10-19) gives to wsx:
"devflow drives wsx through its JSON interface for repo operations instead of reimplementing them".

The operator asked for a feasibility analysis of handing that work to wsx, and for the behaviour DevFlow already
built to be considered for a move into wsx instead of being thrown away. The recommendation recorded on the DevFlow
side (not yet accepted): a DevFlow phase of its own after wsx Phases 14 and 15, requiring wsx with no fallback path.

Today's wsx roadmap stops short of this. Phase 15 criterion 3 replaces DevFlow's shell scripts and says "devflow's
own Rust code is unchanged"; REQUIREMENTS.md lists "`devflow start` → `wsx new`, Ship → `wsx land`" as DevFlow's
roadmap, gated on wsx M1. So this is input for what follows M1, and for a few things worth settling before it.

## 1. What DevFlow would need from wsx

Each is a question for wsx planning. None was tested; wsx was not run against the DevFlow repository.

| Need | Where DevFlow uses it | wsx today (from the docs) |
|---|---|---|
| Fork a branch from a named branch, not only the workspace tip (run chaining: phase N+1 starts on phase N's unmerged branch) | `devflow start --base <branch>` | `wsx new` starts at the workspace tip only. Alternative: `wsx land` N, then `wsx new` |
| A worktree path and branch name the caller chooses, or a stable rule the caller can compute | `.worktrees/phase-N` on `feature/phase-N` | `<wsx.worktreeDir>/<branch>`, so `.worktrees/feature/phase-N` |
| Every state `start` must tell apart, as JSON: base missing, base only at origin, behind, ahead, diverged, checked out elsewhere, holder gone, offline | `preflight.rs` | `wsx sync`/`new` refusal kinds and outcomes; coverage of these states not compared |
| Safe to call while an agent run holds another worktree | every DevFlow verb | `sync.lock` exists; behaviour for `new`/`update`/`rm` beside a running agent not checked |
| A repository with no workspace branch (plain `develop`, planning files committed there) | `devflow init` supports it | `wsx new` refuses (`no_personal_path`); needs `wsx init` first. Decide whether DevFlow requires the workspace model |
| Attach to a branch that already exists (a resumed or re-started run) | `start` after a refused start | `wsx new` attaches an existing branch |
| Git floor | DevFlow has none | 2.55; DevFlow's CI image not checked |
| `wsx` on PATH for DevFlow and for every agent it launches | — | required already for hooks |

## 2. One gap found in wsx's documented behaviour

`docs/sync.md` ("Ignored files"): "An ignored file the merge brings is overwritten silently, like any git merge;
only untracked files that are not ignored refuse the merge." `update` and `land` merge the same way.

In DevFlow this exact behaviour was the largest class of work-losing findings, because `devflow.toml` is an
ignored, untracked file in every checkout and some branches track their own copy. A merge, a fast-forward, a
rebase or a branch switch that brings a tracked `devflow.toml` replaces the operator's settings without a word.
Once DevFlow calls `wsx sync`, `update` and `land`, the same loss would happen inside wsx. What DevFlow learned:

- `git checkout --no-overwrite-ignore` and `git merge --no-overwrite-ignore` protect a fast-forward. A merge of
  diverged branches with the flag still replaced the ignored file (git 2.56.1, reproduced). The flag is not enough.
- A rebase can delete the file even when neither tip tracks it: replaying a commit that added it and one that
  removed it does so (#661 item 1, reproduced with git).
- `git switch <name>` from a detached HEAD creates the branch from `origin/<name>` and replaces the file
  (#661 item 3, reproduced).
- DevFlow's answer (decision B) is to ask, before the operation, whether the incoming tree or any replayed commit
  has the path and the checkout has it untracked, and to refuse or say so first.

wsx's core value is "never lose work while moving it"; an ignored file a person edits (settings, local config) is
work. Worth a decision in wsx: keep the documented behaviour, or check declared or ignored paths before a merge.
No `no-overwrite-ignore` or `no-guess` appears under `src/` (text search only).

## 3. Behaviour and tests DevFlow built that wsx could take

Compare each with wsx before DevFlow deletes it. wsx's oracle harness already treats DevFlow's shell scripts as a
floor; these Rust tests can serve the same way. Paths are in `~/Github/devflow` on `feature/phase-56` (`26f5c44`).

| DevFlow asset | Where | For wsx |
|---|---|---|
| Check for a command that would replace an untracked file | `crates/devflow-cli/src/setup.rs` `settings_aside`, `place_to_join` | Section 2; generalise beyond `devflow.toml` |
| Base-currency state table and its property test | `preflight.rs`; `setup.rs` `a_merge_is_named_exactly_when_the_base_is_behind` | Port as `sync` scenarios; check every state has a wsx outcome |
| Symbolic tracking-ref guard | `preflight.rs` `tracking_ref_kind` | wsx refuses `symbolic_ref` and fetches with `--refmap=`; add the second-fetch-rule case (#661 item 2) as a scenario |
| Names git reads as something else: `@`, a tag named like a branch or like `origin/<branch>`, a name ending in U+00A0 | `preflight.rs`, `tests/bare_revision_scan.rs` | wsx reads only `refs/heads/<name>` and bans revspecs; port the cases to confirm |
| "Is this path ignored under the base's rules", asked of git in a scratch repository, with a property test against git | `setup.rs`, `init.rs` `a_path_is_covered_exactly_when_git_would_ignore_it` | Candidate for `wsx doctor`. Known fault: the scratch repository does not create the probed directories, so whitelist rules (`*` with `!*/`) answer wrongly (#661 item 4) |
| Compare before a file edited during the tool's own commit is replaced | `init.rs` `replace_settings` | Does `wsx init --apply` have the same window (a post-commit hook editing the file)? |
| The reproduced review cases | `56-EXTERNAL-REVIEW.md`, `56-EXTERNAL-REVIEW-2.md`, issue #661 | Run each against wsx; each one wsx fails becomes a wsx scenario |

Stays with DevFlow: `devflow.toml`, GSD planning-file checks, a run's commit accounting, gates, `wait --json`.

## 4. Lessons that apply to wsx's own review rounds

wsx Phase 13 took six rounds; DevFlow Phase 56 took three and still left twelve findings open. The same shapes
recurred in both (wsx RR-07 and DevFlow #658 item 5 are the same fault).

- **A printed command is a program.** Every fix wsx prints should be run by a test, exactly as printed and in the
  printed order, in each state that prints it. DevFlow's test ran only backticked `git ...` text, so prose advice
  ("check it out in a worktree of its own and merge ...") was never run and was wrong twice.
- **Acting beats advising.** The faults clustered where DevFlow told the operator what to run. wsx's design
  (do it under a lock, verify, refuse otherwise) avoids the class; keep new wsx commands on that side.
- **Check the path, not the tips.** Checks that read only the two branch tips missed what a rebase replays.
- **Fixture bias hides faults.** Tests whose fixture always put the file in the remote tip, or always built
  `main` from `origin/develop`, could not see the failing state. Enumerate the states, then build fixtures.
- **A fix round regresses.** Each DevFlow fix round introduced new findings (five of the twelve in #661 came from
  the round-2 fixes). Review each fix delta, and stop when findings are rare and none is on the ordinary path.

## 5. Suggested shape of the joint path

1. wsx Phase 14 and 15 as planned. During Phase 15's DevFlow cutover, note every place DevFlow's Rust still does
   what a wsx command does.
2. Before or with Phase 15: decide section 2 (ignored-file overwrite), since DevFlow's cutover exposes it.
3. After M1, a short wsx phase for what DevFlow needs: the base for `wsx new` (or the `land`-then-`new` answer),
   the worktree path rule, and the scenarios from section 3.
4. Then DevFlow's phase: `start`, `cleanup`, `discard`, the base part of `init` and `doctor` call wsx; the
   matching DevFlow code is deleted only after its row in section 3 has a verdict.
5. DevFlow spike 002 is the trial that tests steps 3 and 4 on a throwaway phase.

## Open decisions (operator)

1. Does DevFlow require wsx, or keep its own git path as a fallback? Recommended: require.
2. Chaining: a base for `wsx new`, or `land` then `new`.
3. Ignored-file overwrite in `sync`, `update` and `land`: keep as documented, or check first.
4. Whether DevFlow fixes #661, #656, #657 and #653 before the move or leaves them for the move to remove.

## Not checked

wsx was not run for any of this. Section 1's "wsx today" column and section 2 come from wsx's docs and a text
search of `src/` at `b514dcf`. The DevFlow cases marked reproduced were run with DevFlow's Phase 56 build or
with git 2.56.1 in throwaway repositories.
