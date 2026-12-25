# Phase 13: Status and doctor - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-24
**Phase:** 13-Status and doctor
**Mode:** `--auto`: Claude selected the recommended option in every area; the operator was not asked.
**Areas discussed:** Status exit code and divergence, Ahead/behind in shallow or grafted repos, Meaning of cut and landed, Which doctor findings are problems, Git compatibility diagnosis, Human output

---

## Status exit code and divergence

| Option | Description | Selected |
|--------|-------------|----------|
| Exit 0 whenever it reports; reuse `check` | `check` and `doctor` judge | ✓ |
| Exit 1 on divergence | Duplicates `check` |  |

**Choice:** [auto] Exit 0 whenever it reports; reuse `check` (recommended default)
**Notes:** Recorded as D-02, D-04.

---

## Ahead/behind in shallow or grafted repos

| Option | Description | Selected |
|--------|-------------|----------|
| Count with the git binary | Matches git; no refusal | ✓ |
| gix, refusing grafts and shallow | Status unusable in a shallow clone |  |

**Choice:** [auto] Count with the git binary (recommended default)
**Notes:** Recorded as D-03.

---

## Meaning of cut and landed

| Option | Description | Selected |
|--------|-------------|----------|
| Records plus the `wsx rm` landed check, `merged` separate | One definition of landed | ✓ |
| Merged into the workspace branch counts as landed | Contradicts `wsx rm` |  |
| Fail or skip on an unreadable cut record | Fail chosen; skipping would report "not cut" |  |

**Choice:** [auto] Records plus the `wsx rm` landed check, `merged` separate (recommended default)
**Notes:** Recorded as D-05..D-09.

---

## Which doctor findings are problems

| Option | Description | Selected |
|--------|-------------|----------|
| All `check` problems, registration state, missing base ref; other errors keep their codes | One classification | ✓ |
| Only undeclared paths | A clean doctor could hide a failing check |  |
| Turn every configuration error into a finding | Second classification of the same errors |  |

**Choice:** [auto] All `check` problems, registration state, missing base ref; other errors keep their codes (recommended default)
**Notes:** Recorded as D-10..D-17.

---

## Git compatibility diagnosis

| Option | Description | Selected |
|--------|-------------|----------|
| Floor and capability as separate problems, other checks skipped | Keeps the 10.1 version-probe-only rule | ✓ |
| Exit 6 `git_too_old` as other commands | Cannot diagnose the capability separately |  |

**Choice:** [auto] Floor and capability as separate problems, other checks skipped (recommended default)
**Notes:** Recorded as D-18..D-20.

---

## Human output

| Option | Description | Selected |
|--------|-------------|----------|
| Status report on stdout | The report is the result | ✓ |
| Verdict only on stdout, report on stderr | Current README wording; poor for piping |  |

**Choice:** [auto] Status report on stdout (recommended default)
**Notes:** Recorded as D-21, D-22.

---

## Claude's Discretion

Module layout, field names, wording, and which rules get property tests.

## Deferred Ideas

PATH check for hooks, on-disk hook modes, per-worktree dirty state, a doctor repair mode, agent-hook diagnosis.
