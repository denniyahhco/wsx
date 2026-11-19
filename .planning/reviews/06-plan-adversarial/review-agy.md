## CONFIRMED

### Finding 1: `parse_commit_paths` algorithm injects phantom paths into every commit and contradicts empty commit behavior
- **File & Line:** [.planning/phases/06-pre-push-guard/06-02-PLAN.md:113-115](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-02-PLAN.md#L113-L115)
- **Quoted Text:**
  > "stdout ends in NUL; tokens split on NUL; the first token is ids[0]; a token equal to the next expected id starts that commit and is also kept as a path of the commit before it (so a path that spells the next id is still judged); every other token is a path of the current commit, raw; output that ends before every id started is an Err naming the first missing id."
- **Failure Scenario:**
  `git diff-tree --stdin --always -z -r --root --no-renames --no-relative --no-ext-diff --no-textconv --name-only --diff-merges=first-parent` outputs `<commit-id>\0` at the boundary of *every* commit in the stream, regardless of whether that commit touched files or was empty.
  When commit $i$ is empty (or indeed for any commit $i$ followed by commit $i+1$), the subsequent token in the NUL-delimited stream is `<commit_{i+1}-id>`.
  Under this plan's parsing rule ("a token equal to the next expected id starts that commit *and is also kept as a path of the commit before it*"):
  1. The hex ID of commit $i+1$ will be added to commit $i$'s list of paths.
  2. This directly contradicts Truth 37 ([06-02-PLAN.md:37](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-02-PLAN.md#L37): `"Edge (GUARD-02 empty): an empty commit in the range has no path"`) and Task 1 behavior line 161 ([06-02-PLAN.md:161](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-02-PLAN.md#L161): `commit_paths_keeps_an_empty_commit: a commit made with --allow-empty is present with no path`). The test asserting that an empty commit has no paths will fail.
  3. Every commit in every pushed range (except the final one) has the hex hash of the succeeding commit recorded as a modified file path.
  4. The premise of the rule is false in git plumbing: in real git, if a commit actually modified a file whose filename is `<commit_{i+1}-id>`, `diff-tree -z --name-only` outputs *two* separate NUL-separated tokens (`<commit_{i+1}-id>\0<commit_{i+1}-id>\0`): the first is the file path; the second is the commit boundary. Conflating a single commit header token as both a path and a boundary breaks the stream parser on real repositories.
- **Severity:** Blocker

---

### Finding 2: `guard_env::relative_work_tree_refusal` triggers git fatal error before hook execution
- **File & Line:** [.planning/phases/06-pre-push-guard/06-03-PLAN.md:147-149](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L147-L149), [.planning/phases/06-pre-push-guard/06-03-PLAN.md:27](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L27)
- **Quoted Text:**
  > "Triggers (each an ActionEnvFn or fixture step): ... GIT_DIR = the absolute work/.git with GIT_WORK_TREE = .. and the push run from checkout work/d (the fixture writes an untracked work/d/keep.txt so the directory exists)"
  and line 27:
  > "guard_env::relative_work_tree_refusal (GIT_WORK_TREE=.. from a subdirectory) ... exit 5 with the refusal's text when configured, and exit 0 naming the not-configured verdict when wsx.sourceBranch is unset"
- **Failure Scenario:**
  Git pre-push hooks are executed with working directory set to the worktree root (`work`).
  When `Case::action_env` exports `GIT_WORK_TREE=..`, git passes `GIT_WORK_TREE=..` to the pre-push hook.
  Inside `run_pre_push`, discovery fails with `Error::RelativeRepoEnv` because `refuse_relative_repo_env` ([src/git/repo.rs:472-475](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/src/git/repo.rs#L472-L475)) detects that `repo.workdir()` (`work/..`) does not equal `cwd` (`work`).
  Then, D-04's fallback executes:
  `Git::local_config_is_set` invokes `git config --local -z --get-all wsx.sourceBranch` with `cwd = work` and `own_worktree = work`.
  Because `own_worktree == cwd`, `Git::run_without_var` retains the hook's process environment, including `GIT_WORK_TREE=..`.
  If `GIT_DIR` is relative (`GIT_DIR=../.git` as stated in lines 27 and 148), `git config --local` in `work` fails immediately with exit 128: `fatal: not a git repository: '../.git'`, or `fatal: --local can only be used inside a git repository`.
  This trips D-04's third state ([06-03-PLAN.md:131](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L131)): the process exits 6 (`git_failed`), NOT exit 5 when configured, and NOT exit 0 when unconfigured!
  Furthermore, if `git push` itself is launched from `work` with `GIT_DIR=../.git`, git terminates before executing the hook, which fails the test adapter check ([06-01-PLAN.md:276](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L276)).
- **Severity:** Blocker

---

### Finding 3: False assumption that git push redirects hook stdout to stderr breaks `guard_env` counterpart assertions
- **File & Line:** [.planning/phases/06-pre-push-guard/06-03-PLAN.md:165-166](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L165-L166), [.planning/phases/06-pre-push-guard/06-03-PLAN.md:211](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L211)
- **Quoted Text:**
  > "each unconfigured case pins 'not configured for wsx', the verdict, which reaches git push's stderr because git sends a hook's stdout there."
  and line 211:
  > "Role::Counterpart the same trigger with wsx.sourceBranch unset exits 0 with 'not configured for wsx'; shared rust_only controls"
- **Failure Scenario:**
  In `src/cli/mod.rs`, when `--json` is not passed, `sinks.verdict` emits the verdict string via `stdout_line("the verdict", line)` to `stdout`.
  Line 165 asserts that the verdict reaches `git push`'s stderr "because git sends a hook's stdout there".
  This claim is factually false: git pre-push hooks inherit git push's standard streams without redirection; hook stdout is written to `git push`'s stdout, and hook stderr is written to `git push`'s stderr.
  In `tests/harness/scenario.rs:612-620`, the harness checks `case.rust_stderr` against `run.run.stderr` (capturing the `git push` child process's stderr). Because `wsx pre-push` prints the unconfigured verdict to stdout, `run.run.stderr` will not contain the string `"not configured for wsx"`.
  All six `Role::Counterpart` unconfigured discover refusal scenarios will fail in CI with a `Field::Stderr` mismatch.
- **Severity:** Major

---

### Finding 4: `06-RESEARCH.md` User Constraints and Architecture Diagram contradict `.planning/REQUIREMENTS.md` GUARD-01
- **File & Line:** [.planning/phases/06-pre-push-guard/06-RESEARCH.md:60](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-RESEARCH.md#L60), [06-RESEARCH.md:210](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-RESEARCH.md#L210), [06-RESEARCH.md:340](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-RESEARCH.md#L340) vs [.planning/REQUIREMENTS.md:131](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/REQUIREMENTS.md#L131) and [.planning/phases/06-pre-push-guard/06-CONTEXT.md:72](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-CONTEXT.md#L72)
- **Quoted Text:**
  - `06-RESEARCH.md:60`:
    > "- **D-09:** The workspace-branch exemption matches on the remote ref: `refs/heads/<workspace branch>`. The local ref name is ignored, since git allows `HEAD` or any refspec source."
  - `06-RESEARCH.md:210`:
    > `remote ref == refs/heads/<workspace_branch> ──▶ skip              (D-09)`
  - `06-RESEARCH.md:340`:
    > "2. **The workspace branch pushed to the base remote.** D-09 exempts `refs/heads/<workspace branch>` on any remote, as GUARD-01 words it, so in a fork layout `git push upstream workspace/dev` passes with every personal path. It follows from the requirement text; raise it with the owner only if it should become a separate requirement."
  - `.planning/REQUIREMENTS.md:131`:
    > "- [ ] **GUARD-01**: The pre-push guard reads the real pushed refs from stdin (config-based hooks give every hook the full list). For each updated ref other than the workspace branch pushed to the push remote (`wsx.pushRemote`), both checks must pass. The workspace branch pushed anywhere else (the base remote in a fork layout, or a URL that names no remote) is checked like any other ref:"
- **Failure Scenario:**
  `06-RESEARCH.md` states in line 340 that GUARD-01 exempts the workspace branch on any destination remote, and records this un-amended rule in its locked User Constraints section (line 60) and central ASCII architecture diagram (line 210).
  In reality, `.planning/REQUIREMENTS.md` GUARD-01 specifically requires checking the workspace branch when pushed anywhere other than `wsx.pushRemote`.
  Although `06-CONTEXT.md:72` and `06-RESEARCH.md:341` note an owner decision amending D-09, `06-RESEARCH.md` was never reconciled: lines 60 and 210 retain the vulnerable rule. An agent or developer following the canonical research architecture diagram at line 210 would implement an unconditional exemption, allowing personal planning paths to leak when pushing the workspace branch to `upstream`.
- **Severity:** Major

---

### Finding 5: Self-contradiction in `06-01-PLAN.md` on handling empty stdin lines
- **File & Line:** [.planning/phases/06-pre-push-guard/06-01-PLAN.md:52](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L52) vs [.planning/phases/06-pre-push-guard/06-01-PLAN.md:186](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L186)
- **Quoted Text:**
  - `06-01-PLAN.md:52`:
    > "Edge (GUARD-01 invalid stdin): a trailing byte after the last LF, an empty line, a line with 3 or 5 fields, an oid that is not lowercase hex or has the wrong length are each refused with kind push_input_invalid and exit 6; the line is named in the error"
  - `06-01-PLAN.md:186`:
    > "Input ends in LF (an empty input is Ok(vec![])); split on LF; drop the trailing empty slice after the last LF; every non-empty line must have exactly four space-separated fields, split from the right so the local-ref field may contain spaces: local_ref, local_oid, remote_ref, remote_oid."
- **Failure Scenario:**
  Line 52 requires that an empty line in stdin be refused with error kind `push_input_invalid` and exit 6.
  Line 186 specifies the parsing rule: "every non-empty line must have exactly four space-separated fields", indicating that empty lines are ignored. Furthermore, the unit test list in line 277 (`git::push::tests`) omits a test asserting rejection of an empty line.
  An implementation following line 186 will ignore empty lines (such as `\n\n`), silently accepting malformed stdin rather than failing closed.
- **Severity:** Minor

---

### Finding 6: Syntax error in acceptance criteria of `06-02-PLAN.md` Task 1
- **File & Line:** [.planning/phases/06-pre-push-guard/06-02-PLAN.md:181](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-02-PLAN.md#L181)
- **Quoted Text:**
  > "- rg -q -- '--diff-merges=first-parent' src/git/range.rs and rg -q -- '--no-renames' src/git/range.rs (new file)"
- **Failure Scenario:**
  The acceptance criterion joins two `rg` invocations with English `"and"` rather than a shell boolean operator (`&&`) or separate bullet entries. If executed by verification tooling, it fails as an invalid command.
- **Severity:** Minor

---

## SUSPECTED

### Finding 7: URL heuristic in `run_pre_push` misclassifies local remotes whose name equals their URL
- **File & Line:** [.planning/phases/06-pre-push-guard/06-01-PLAN.md:160-162](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L160-L162), [06-01-PLAN.md:180](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L180)
- **Quoted Text:**
  > "So the CLI hands the guard the first operand only when it differs from the second, a URL push hands it None, and None never matches (fail closed)."
  and line 180:
  > "remote = (operands[0] != operands[1]).then(|| operands[0].as_encoded_bytes());"
- **Failure Scenario (Speculation):**
  Git's `pre-push` hook contract passes `<remote-name>` and `<remote-location>`, providing the location for both arguments only when pushing directly to an unconfigured URL.
  If a repository defines a local remote whose name equals its path (e.g., `git remote add mirror mirror`), git passes `mirror` as both operand 0 and operand 1.
  The condition `operands[0] != operands[1]` evaluates to `false`, causing the CLI to set `remote = None` (classifying it as a URL push).
  If the user pushes `workspace/dev` to `mirror` (configured as `wsx.pushRemote`), `exempt` evaluates `remote` as `None`, fails to match `model.push_remote`, and refuses the push.
- **Severity:** Minor

---

### Finding 8: Unbounded stdout buffering and child process timeout risk during large range walks
- **File & Line:** [.planning/phases/06-pre-push-guard/06-02-PLAN.md:107-111](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review/snapshot/.planning/phases/06-pre-push-guard/06-02-PLAN.md#L107-L111)
- **Quoted Text:**
  > "pub fn commit_paths(&self, git: &Git, ids: &[ObjectId]) -> Result<Vec<(ObjectId, Vec<Vec<u8>>)>, Error>: no id spawns no child; otherwise each id and LF on stdin through run_with_input, and the stream parsed by fn parse_commit_paths"
- **Failure Scenario (Speculation):**
  When pushing a branch with thousands of commits, `range_commits` passes the full list of commit IDs to `git diff-tree --stdin` in a single invocation via `Git::run_with_input`.
  `Git::run_with_input` enforces a 10-second child deadline and buffers the entire child stdout into a `Vec<u8>` in memory.
  A large commit range or a merge of a deep repository tree can exceed the 10-second deadline or exhaust memory, triggering `Error::GitFailed` with timeout, refusing the push.
- **Severity:** Major
