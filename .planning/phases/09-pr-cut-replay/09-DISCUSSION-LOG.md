# Phase 9: PR cut replay - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-10
**Phase:** 09-pr-cut-replay
**Areas discussed:** none in depth; the owner delegated all of them ("you decide")

---

## Todos

| Option | Description | Selected |
|--------|-------------|----------|
| Neither | Both keyword-only matches go to Deferred | |
| Dependabot re-check | Fold into phase 9 | |
| Re-verify phases 1-3 | Fold into phase 9 | |

**User's choice:** "verify if we really need to do either of these and if not discard"
**Notes:** Both were verified as still needed: main has no dependabot.yml yet, and the milestone
audit is still ahead. Both were kept pending, not folded and not discarded.

## Gray area selection

| Option | Description | Selected |
|--------|-------------|----------|
| Cut record layout | refs/wsx/ names and format (one-way) | |
| Command shape | source, --scope matching, existing target before PRCUT-08 | |
| Awkward commits | empty picks, personal-only, signing failure, merge edges | |
| Fetch, failure, cleanup | fetch failure, #47, temp worktree, prune, concurrency | |

**User's choice:** "you decide"
**Notes:** Claude decided all four areas (CONTEXT.md D-01..D-23). D-01 is one-way and is flagged
for owner confirmation at plan review. Superseded for D-01 by the review below.

## D-01 review (2026-12-10, after the first commit of this context)

| Option | Description | Selected |
|--------|-------------|----------|
| Record commit | `refs/wsx/cut/<pr-branch>` → a wsx-made commit, parents PR tip and source tip, mapping in its tree (Claude's first call) | |
| Versioned blob | Same ref name → a blob starting `wsx-cut 1`, with stale-record and unknown-version rules | ✓ |

**User's choice:** "y" to the versioned blob, after asking for a review, for the tests to be run first, and for a second check for drawbacks.
**Notes:** Measured on git 2.56.1 in throwaway repos. For the blob: atomic with the branch in one
`update-ref --stdin` transaction; invisible to `log --all`; works with fsck, gc, repack, pack-refs,
commit-graph and bundle; a mirror push carries only names and ids. Against the record commit: fails
with no user identity, shows in `log --all`, and makes the source history reachable from the record.
Against the blob (accepted): keeps no commit alive; `git reflog show` prints nothing and entries expire
as unreachable; `fast-export --all` skips it. A stale record `a` blocks a record `a/b` in either
design, hence the stale-record rule. Not checked: third-party GUIs; wsx's gix reads (a research item).

## Claude's Discretion

D-02..D-23. D-01 is the owner's after review.

## Deferred Ideas

PRCUT-04/05/08/09 (phase 10); GUARD-04.
