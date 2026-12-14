---
phase: 10-pr-cut-refusal-gates
reviewed: 2026-12-14T17:50:05Z
depth: deep
files_reviewed: 17
files_reviewed_list:
  - src/cli/commands.rs
  - src/cli/mod.rs
  - src/check/mod.rs
  - src/cut/backup.rs
  - src/cut/mod.rs
  - src/cut/record.rs
  - src/cut/report.rs
  - src/cut/shared.rs
  - src/git/merge.rs
  - src/git/patches.rs
  - src/git/range.rs
  - src/git/replay.rs
  - src/model/manifest.rs
  - tests/cli.rs
  - tests/harness/contract.rs
  - docs/cut.md
  - docs/json/cut.v2.schema.json
findings:
  critical: 0
  warning: 3
  info: 2
  total: 5
  necessity: 1
status: issues_found
---

# Phase 10: Code Review Report

**Reviewed:** 2026-12-14T17:50:05Z
**Depth:** deep
**Files Reviewed:** 17
**Status:** issues_found

## Summary

Codex reviewed the forced publication, scoped cut, manifest and reporting paths at
`7b4991f` against `ac88de9`. This review adds two reproducible warnings to the three
findings retained below. Both errors leave the existing branch at its original tip.

The checks used the locked debug build, Git 2.56.1 and isolated local repositories.
Clippy with warnings denied, Cargo Machete and the project dependency gate passed.
The dependency gate warned about duplicate hashbrown versions. The full suite was
outside this review run.

## Warnings from the Phase 10 review

### WR-04: Large discard lists exceed the process argument limit

`src/cut/report.rs:110` asks for every discarded subject at once. The helper at
`src/git/patches.rs:207` appends one argument per ID to a single Git invocation.
A forced cut with 45,000 commits unique to the old branch exited 6 with
`Argument list too long` before publication. Controls with 100 discarded commits
on either side succeeded. The threshold varies by system and environment.

Stream IDs on stdin or use bounded batches. Check that the subjects stay paired
with their original IDs across a batch boundary. [WSX #83](https://github.com/denniyahhco/wsx/issues/83)

### WR-05: A valid branch name can exceed the backup lock filename limit

`src/cut/backup.rs:59` adds 17 bytes to the final component. Git's files backend
needs five more bytes for `.lock`. On a filesystem with a 255-byte limit, a
234-byte component produced exit 6 and `File name too long` with no backup.
Two 233-byte controls succeeded and created backups. Collision suffixes need
additional space.

Account for the final candidate including any suffix. Give the user an actionable
refusal when Git cannot lock that name, preserving the D-03 naming contract.
[WSX #84](https://github.com/denniyahhco/wsx/issues/84)

## Earlier incremental review at cadb47e

Finding IDs continue the phase ledger (10-REVIEW-DISPOSITION.md already holds WR-01, WR-02 and IN-01..IN-07 from the 0b72b8c review), so this report starts at WR-03 and IN-08.

This is an incremental re-review of `git diff 0b72b8c..HEAD` over four files, at `feature/phase-10`
`cadb47e`. Three commits are in scope:

- `6a3d8dc` fix(10-10): the WR-02 fix for Unicode-whitespace `--allow-incomplete` reasons, plus
  seven CLI tests.
- `8a8e9d3` test(10-03): `audit_lists_leaks_by_commit_then_byte_order`.
- `a3bdf4b` test(10-09): three contract tests that pin the order of the `incomplete_cut` commits,
  the `left_out` entries and the `landed` entries.

The review traced the following:

- the reason from `run_cut` (`src/cli/mod.rs:594-607`) through `cut::Request`, the record writer
  (`src/cut/record.rs:74-75`, C-quoted) and the stderr writer (`src/cut/report.rs:84-89`,
  `safe_diagnostic`);
- the gap and landed lists from `left_out` (`src/cut/mod.rs:991-1025`) through the record
  entries (`:729-739`) and back into `report.left_out` and `report.landed` (`:966-967`);
- the audit order from `audit` (`src/cut/mod.rs:1065-1083`) through the
  `CANDIDATE` test seam (`:1597-1599`).

The WR-02 fix works for every UTF-8 input: a reason passes only if it contains a char that is
not Unicode `White_Space`. Previous finding WR-02 is closed. The non-UTF-8 fallback arm,
however, can never return true (WR-03 below). That arm is the exact snippet the previous
review proposed, so the earlier report introduced the defect.

What was checked:

- The six new tests (3 contract tests, the audit test, and the non-UTF-8 and mixed-whitespace
  CLI tests) were run one at a time with `scripts/check.sh test -E 'test(=...)'`. All exited 0.
- A scratch copy (since deleted) printed the fixture SHAs of the two-gap and two-landed tests.
  In both, the parent-first ids are in descending lexical order (`e5ff0e8…` then `3de5109…`;
  `b834562…` then `6da7c4b…`). The order tests therefore fail if the list is reversed and fail
  if it is sorted by ascending id. The pinned order is real, not a coincidence of how the ids
  sort.

Not verified:

- `scripts/check.sh all` was not run (fmt and clippy were not checked).
- No test outside the six named above was run.

Previous WR-01 (the holder check misses `rebase --update-refs`) is deferred to
denniyahhco/wsx#82 and is not raised again.

Necessity: the rubric was read. One necessity finding (WR-03). It does not rest on a trust
boundary: `to_str()` remains the guard on the untrusted argv bytes. The inner byte scan can
never be true, whatever bytes arrive.

## Narrative Findings (AI reviewer)

## Warnings

### WR-03: Impossible-state guard: the non-UTF-8 byte fallback in the D-06 blank check can never be true

**File:** `src/cli/mod.rs:590-601`
**Category:** necessity
**Issue:** The `None` arm runs only when `reason.to_str()` returns `None`, which on Unix means
the bytes are not valid UTF-8. Every byte its predicate accepts is below `0x80`
(`is_ascii_whitespace`, or `0x0b`). Any sequence made only of bytes below `0x80` is valid
UTF-8, so `to_str()` would have returned `Some` for it. Any input that reaches the arm therefore
holds at least one byte `>= 0x80`, and `.all(...)` returns false. The empty reason is valid
UTF-8 and takes the `Some` arm. The arm is equivalent to `None => false`.

The scan is not harmless, because its comment and the commit message describe behaviour that
does not exist:

- The comment (lines 591-593) says "a reason that is not UTF-8 falls back to its bytes, where
  ASCII whitespace and vertical tab count as blank".
- The `6a3d8dc` message says "a non-UTF-8 reason as blank when every byte is ASCII whitespace
  or vertical tab".
- `10-REVIEW-DISPOSITION.md` repeats the claim.

In fact every non-UTF-8 reason is accepted. That includes a Latin-1 no-break space (`b"\xa0"`)
and a truncated U+3000 padded with spaces (`b" \xe3\x80 "`), both of which a reader of the
comment would expect to be refused.

No test can tell the scan apart from `false`. The test
`cut_with_a_non_utf8_allow_incomplete_reason_is_not_a_usage_error` (`tests/cli.rs:392-396`)
passes with either. A test that would fail can only be written for `None => true`.

The previous review (0b72b8c, WR-02 Fix) proposed this snippet verbatim. The fix copied it.
**Fix:** Make the arm say what it does, or choose a real non-UTF-8 policy and pin it with a
test. The minimal change:

```rust
// D-06: a reason must say something. One starting with `-` is already
// refused by the parser, which takes it for a flag. A UTF-8 reason is blank
// when every char is Unicode whitespace. A non-UTF-8 reason always holds a
// byte >= 0x80, which is not whitespace in any reading, so it is never blank.
if let Some(reason) = allow_incomplete
    && reason.to_str().is_some_and(|text| text.chars().all(char::is_whitespace))
{
```

If non-UTF-8 reasons should be judged by their content, decode them lossily first:
`String::from_utf8_lossy(reason.as_bytes()).chars().all(|c| c.is_whitespace())`. Note that
U+FFFD is not whitespace, so this also accepts every non-UTF-8 reason, and that is the
argument for the minimal change. Correct the disposition row for WR-02 to match.

## Info

### IN-08: Reasons made only of invisible non-`White_Space` characters still pass D-06

**File:** `src/cli/mod.rs:594-601`
**Issue:** `char::is_whitespace` follows the Unicode `White_Space` property. It excludes
characters that render as nothing, such as:

- U+200B ZERO WIDTH SPACE, U+2060 WORD JOINER and U+FEFF BOM, which are common copy-paste
  debris;
- U+3164 HANGUL FILLER and U+2800 BRAILLE PATTERN BLANK;
- the C0 separators `\x1c`-`\x1f`, which Python's `str.isspace()` counts as whitespace.

`wsx cut --scope 7 --allow-incomplete $'\u200b'` therefore passes the check. Stderr then shows
`left out <commit> <subject>: ` with nothing visible after the colon (`safe_diagnostic` escapes
only `Cc` characters). The JSON shows `"incomplete_reason": "\u200b"`. This has the same effect
WR-02 was raised for: the record does not say why the commits were left out.

D-06 and `docs/cut.md:183` ("a character other than whitespace") are met literally, so this is
judgment, not a contract break.
**Fix:** Optionally, treat a reason as blank when every char is whitespace or is in the
`Cf`/`Cc` categories. Without a Unicode-category crate, use an explicit list:

```rust
let blank = |c: char| c.is_whitespace() || c.is_control()
    || matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{3164}' | '\u{2800}');
```

Add one `tests/cli.rs` case for `"\u{200b}"`. Alternatively, record in `docs/cut.md` that only
Unicode `White_Space` counts as blank.

### IN-09: `audit_lists_leaks_by_commit_then_byte_order` copies the body of `audit_refuses_synthetic_personal_path`, and half of its "truth" was already pinned

**File:** `src/cut/mod.rs:1886-1926` (copy of `:1845-1884`)
**Issue:** Lines 1895-1925 repeat lines 1850-1883 line for line. Only the scratch name, the
fixture paths and the expected message differ: the discover / `Git::for_repo` / `cut` /
`report::human` / kind match / publication-state / no-worktree sequence is the same. The
older test already pins "newer commit first" (`ids[1]` before `ids[0]` at
`:1876-1880`). The new test adds only within-commit order (`notes/a.md` before `notes/b.md`).
Git emits tree order whatever order the fixture writes the files in, so listing `b` before `a`
in the fixture tells git nothing. The case catches only a reordering on wsx's side, and that is
fine. Any change to the shared sequence (for example a new publication-state field) must now be
made in both copies.
**Fix:** Extract a helper and keep each test to its fixture and expected line:

```rust
/// Runs a cut over the synthetic candidate `ids[last]` and returns its
/// human diagnostics, asserting a personal_path_leak refusal that
/// published nothing and left no cut worktree.
fn audit_refusal(scratch: &Scratch, work: &Path, candidate: &ObjectId) -> Vec<String> { ... }
```

---

_Reviewed: 2026-12-14T17:04:22Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
