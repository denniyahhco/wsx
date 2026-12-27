---
phase: 13
phase_name: "Status and doctor"
project: "wsx"
generated: "2026-12-27"
counts:
  decisions: 6
  lessons: 7
  patterns: 6
  surprises: 5
missing_artifacts: []
---

# Phase 13 Learnings: Status and doctor

Not merged when this was written. Commits are on `workspace/denniyahh`.

## Decisions

### Status and doctor resolve the model once and share check's judgement

The caller resolves the model and passes it into check's evaluation, and doctor reports what check finds. Neither command has rules of its own for divergence, hooks or landed branches.

**Rationale:** Two readers of the same fact drift apart. `status_landed_agrees_with_rm` and the hook classification tests hold them to one answer.
**Source:** [13-12-SUMMARY.md](13-12-SUMMARY.md), [13-08-SUMMARY.md](13-08-SUMMARY.md), [13-03-SUMMARY.md](13-03-SUMMARY.md), [13-10-SUMMARY.md](13-10-SUMMARY.md)

---

### Diagnosis commands never fetch, also in a partial clone

Every git child of status and doctor runs with lazy fetching off. What cannot be judged is reported as not judged, with a reason such as `missing_objects`.

**Rationale:** In a partial clone an ordinary read makes git download objects, so a read-only command changed the repository and failed offline.
**Source:** [13-CONTEXT.md](13-CONTEXT.md) D-29, [13-REVIEW-DISPOSITION.md](13-REVIEW-DISPOSITION.md) CR-01 (223e06b)

---

### Doctor reports a hook event that git has turned off

`hook.<event>.enabled=false` is a problem with exit 1, whichever scope sets it. The installer still leaves the key alone.

**Rationale:** The registration was intact and doctor said healthy while no hook ran.
**Source:** [13-CONTEXT.md](13-CONTEXT.md) D-33, D-37 (b850f5f, d1c6b45)

---

### Say "not configured" only when wsx could read what decides it

A partial clone that lacks the inferred workspace branch's tree gets `partial_clone_trees_missing`, exit 6, and the command that fetches the tree. This amends Phase 4's D-16.

**Rationale:** The manifest may be in the missing tree. Exit 3 sent the user to `wsx init`, which failed there too.
**Source:** [13-CONTEXT.md](13-CONTEXT.md) D-39, D-42 (bfe5314, ca2f81a)

---

### Only command lines are for pasting

Command lines are indented and nothing else is. Sentences may name a branch or path and are not safe to paste. A step to do by hand is a sentence.

**Rationale:** Quoting each name cannot make a sentence inert in a shell, so the promise covers only the lines that can keep it.
**Source:** [13-CONTEXT.md](13-CONTEXT.md) D-38, D-40, issue #143 (b31f3dd, afd411d, 84de829)

---

### A name reaches a printed command only through its own type

`shell_word` and `shell_path` return a `ShellWord`, which cannot be built from a string. A name with no safe form gives no command, and the step is said in words.

**Rationale:** A source test for one fallback shape missed the others. A fallback that does not compile needs no pattern list.
**Source:** [13-CONTEXT.md](13-CONTEXT.md) D-36, D-41 (6f111c4)

---

## Lessons

### Shell quoting does not stop git from reading a name as an option

A remote named `--upload-pack=x` stays an option inside single quotes.

**Context:** Found in plan 13-10 and noted as outside its scope. It became #140 and led to four more fixes.
**Source:** [13-10-SUMMARY.md](13-10-SUMMARY.md), [13-REVIEW-DISPOSITION.md](13-REVIEW-DISPOSITION.md)

---

### A fix to printed output breaks another printer

Four fixes brought a new defect in a printed line: the hook steps could remove a working hook (87c3ace), init printed a raw name (7890d96), the by-hand line ran in zsh (c5fe9a0), and init and cut escaped the tab before a command (bfe5314).

**Context:** Each was caught by the next review or verification, not by the tests of the fix. Each printer had its own tests and none covered all of them.
**Source:** [13-REVIEW-DISPOSITION.md](13-REVIEW-DISPOSITION.md)

---

### `#` does not make a pasted line inert

Interactive zsh has no comments by default, so it runs a `#` line and any `$(...)` on it.

**Context:** The paste tests used sh and bash only.
**Source:** [13-CONTEXT.md](13-CONTEXT.md) D-38, [13-VERIFICATION.md](13-VERIFICATION.md)

---

### A fix can change an exit code nobody decided on

The refusal added for configured treeless clones also reached unconfigured ones and moved them from exit 3 to exit 6, against a locked decision.

**Context:** All tests passed. The verifier found it by running both builds side by side.
**Source:** [13-VERIFICATION.md](13-VERIFICATION.md) 01.4 (bfe5314)

---

### A treeless clone goes missing in steps

After the trees are fetched, the `.wsx.conf` blob can be missing next, and that error names no command.

**Context:** The treeless tests start from a clone that has the blob. The remainder is in #142.
**Source:** [13-VERIFICATION.md](13-VERIFICATION.md), [13-REVIEW-DISPOSITION.md](13-REVIEW-DISPOSITION.md)

---

### A test helper that builds its own git setup hides production's

The unit helper for the hook-event read did not drop git's local environment as the real spawn does in a bare repository, so the test passed and the binary was wrong.

**Context:** Fixed by building the helper's `Git` the way production does.
**Source:** [13-REVIEW-DISPOSITION.md](13-REVIEW-DISPOSITION.md) W1 (d1c6b45)

---

### Plan tests can miss the threat they are listed under

Plans 13-01, 13-06, 13-10, 13-12 and 13-13 each added a guard test or fix that the plan did not name, because the planned tests passed with the mitigation removed.

**Context:** Executors found this by mutating the mitigation.
**Source:** the deviations sections of those summaries

---

## Patterns

### Verdict and exit code from one function

The exit class and the printed verdict both read `Report::healthy`, so they cannot disagree.

**When to use:** any command whose text and exit code state the same fact.
**Source:** [13-09-SUMMARY.md](13-09-SUMMARY.md)

---

### Pass the reader into the rules

`assemble` gets a reader it calls only at or above the Git floor, so property tests cover the decision to stop as well as the findings.

**When to use:** checks that depend on an earlier check having passed.
**Source:** [13-13-SUMMARY.md](13-13-SUMMARY.md)

---

### The diagnosis uses the writer's own rule

`classify_hooks` calls the installer's reader and rule, without its lock.

**When to use:** a read-only command that predicts what a writing command will do.
**Source:** [13-03-SUMMARY.md](13-03-SUMMARY.md)

---

### Hold the document to the schema

A test collects every field and value name from the schemas and requires each in `docs/status.md`.

**When to use:** user docs for a versioned JSON contract. It proves presence, not meaning.
**Source:** [13-11-SUMMARY.md](13-11-SUMMARY.md)

---

### Paste the printed command

The harness takes the command from the output, runs it in `sh`, and requires the next wsx run to succeed.

**When to use:** every refusal that prints a repair command.
**Source:** [13-VERIFICATION.md](13-VERIFICATION.md), `tests/harness/contract.rs`

---

### Mutate in a scratch clone during verification

The verifier put raw names back into printed commands in a scratch clone and reported which tests noticed.

**When to use:** when a round claims its tests guard an invariant.
**Source:** [13-VERIFICATION.md](13-VERIFICATION.md)

---

## Surprises

### Git's own background maintenance failed a wsx test

`doctor_separates_the_git_diagnoses` failed twice in the container because the fixture's commit had started detached maintenance, whose lock file came and went between two listings.

**Impact:** The fixture now turns automatic maintenance off. The comparison was not loosened.
**Source:** [13-REVIEW-DISPOSITION.md](13-REVIEW-DISPOSITION.md) A (5f4f738)

---

### A shallow clone sometimes gives a landed verdict

Research measured exit 6 in a depth-1 clone. The plan's clone gave a verdict instead, so the outcome depends on the history.

**Impact:** Supports reporting shallow repositories as not judged.
**Source:** [13-08-SUMMARY.md](13-08-SUMMARY.md)

---

### A bare repository has no worktree of its own for git's environment

The plan assumed the git dir was the helper's own worktree there. Using it would have broken a relative `GIT_DIR`.

**Impact:** The helper stayed as it was, which later caused the missed one-command hook setting (D-37).
**Source:** [13-13-SUMMARY.md](13-13-SUMMARY.md)

---

### Pasting an unfilled placeholder can empty a file

`git remote set-head <remote> --auto` makes the shell redirect into a file named `--auto` when a file named `remote` exists.

**Impact:** Accepted and documented as T-13-30.
**Source:** [13-SECURITY.md](13-SECURITY.md)

---

### The fixes took longer than the plans

The 13 plans finished at 01:38 on 2026-12-25. The fix commits run from 01:59 that day to 17:24, in several rounds, and the phase was marked complete in between and then changed again.

**Impact:** All 21 of the phase's `fix` commits have scope 13-11, the last plan, and 7 came after the phase was marked complete.
**Source:** commit history, [13-VERIFICATION.md](13-VERIFICATION.md)
