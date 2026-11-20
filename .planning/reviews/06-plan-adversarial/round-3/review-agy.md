# Phase 6 Plan Set Review (Round 3)

## Round 2 Fixes Audit

1. **Shallow repos refused like grafts**: Refusal logic is specified in [.planning/phases/06-pre-push-guard/06-04-PLAN.md](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L221-L243) and [.planning/phases/06-pre-push-guard/06-05-PLAN.md](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-05-PLAN.md#L95). However, [.planning/phases/06-pre-push-guard/06-CONTEXT.md](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-CONTEXT.md#L60) retains an unmerged Round 1 sentence asserting history is read with "shallow boundaries included" and no refusal is needed.
2. **Both refusals apply only to refs that read a range (after stdin)**: Holds. In [06-04-PLAN.md:240-243](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L240-L243), checks occur at the first checked update after parsing `push_updates`; delete-only or exempt pushes bypass both checks.
3. **Range children run with `GIT_GRAFT_FILE` pointed at a nonexistent path**: Holds. In [06-04-PLAN.md:235-238](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L235-L238), `run_setting_var` sets `GIT_GRAFT_FILE` to `<common_dir>/HEAD/wsx-no-grafts`.
4. **Contract harness gains per-case operands/stdin**: Holds in [06-01-PLAN.md:317](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L317) (`CaseInput`, `JsonCase`). Breaks in [06-05-PLAN.md:95](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-05-PLAN.md#L95) where failure cases are demanded to assert `kind`, which `JsonCase` and `json_case_failure` do not support.
5. **`no_base_remote` fixture**: Holds. Specified in [06-04-PLAN.md:202-208](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L202-L208) and tested in [06-05-PLAN.md:95](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-05-PLAN.md#L95).
6. **`06-06` doctored-copy controls**: Holds. [06-06-PLAN.md:90, 99-100, 104](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-06-PLAN.md#L90-L104) specify `drop`, `swap`, and `survivor` controls.
7. **`diff.relative` check replaced by direct run from a subdirectory**: Holds. [06-02-PLAN.md:32, 233, 237](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-02-PLAN.md#L32-L237) specify direct `#[test]` `guard::diff_relative_cannot_hide_a_path_from_a_subdirectory` in a subdirectory.
8. **RESEARCH/VALIDATION drift**: Architectural responsibility table in [06-RESEARCH.md:114](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-RESEARCH.md#L114) still places discover-refusal routing in `guard` matching on `RepoModel`, contradicting [06-03-PLAN.md:12, 127-135](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L12-L135).

---

## Findings

### Finding 1: `parse_commit_paths` specification in 06-02 rejects valid git output on trailing NUL delimiter
- **Classification:** CRITICAL (the plan cannot be executed as written)
- **Target:** [.planning/phases/06-pre-push-guard/06-02-PLAN.md:120-126](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-02-PLAN.md#L120-L126)
- **Quoted Text:**
  > "The parser reads by position, never by content: stdout ends in NUL; tokens split on NUL; a token that begins with ':' is a record and the next token is its path, raw, whatever bytes it holds (a file named with a commit id, or beginning with ':', is still a path); any other token must equal the next expected id and starts that commit. A record before the first header, a record with no path after it, a status of R or C, or a token that is neither a record, a record's path nor the next id is an Err naming it; output that ends before every id started is an Err naming the first missing id."
- **Proof:**
  Git plumbing (`git diff-tree -z`) emits a trailing NUL after the final path token (`<id>\0:100644 100644 ... M\0path\0`). Splitting `stdout` on NUL (`stdout.split(|&b| b == 0)`) leaves a trailing empty slice `b""` at the end of the token stream. 
  Under the specified grammar:
  - `b""` does not begin with `:`.
  - `b""` is not preceded by an unconsumed record token.
  - `b""` does not equal the next expected commit ID (all IDs are consumed, or `b""` is not 40-hex).
  - Rule: *"a token that is neither a record, a record's path nor the next id is an Err naming it"*.
  
  Implemented strictly as specified ("reads by position, never by content... tokens split on NUL"), `parse_commit_paths` will fail every non-empty diff stream with `Error::GitBadOutput`. The specification omits handling of the terminal delimiter.

---

### Finding 2: `every_command_prints_one_json_object` in 06-05 demands kind assertions that `JsonCase` cannot perform
- **Classification:** MAJOR
- **Target:** [.planning/phases/06-pre-push-guard/06-05-PLAN.md:95](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-05-PLAN.md#L95) vs [.planning/phases/06-pre-push-guard/06-01-PLAN.md:317](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L317) and [tests/harness/contract.rs:560-579](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/tests/harness/contract.rs#L560-L579)
- **Quoted Text (06-05-PLAN.md:95):**
  > "The PrePush arms of every_command_prints_one_json_object and every_command_output_matches_its_schema gain, beside 06-01's pass, problems, usage, not_configured and skipped cases: ... GIT_NAMESPACE=wsx-test with the key set (exit 5, kind refs_namespace); stdin "garbage\n" (exit 6, kind push_input_invalid); a line whose old id is forty a's, absent from the store (exit 6, kind remote_object_missing); a line whose new id is the develop tip's tree (exit 6, kind pushed_not_a_commit); ... Each failure case asserts its kind as well as its exit."
- **Quoted Text (06-01-PLAN.md:317):**
  > "every_command_prints_one_json_object's cases become JsonCase { contract, input, exit } (check's three keep CaseInput::default() and get exits 0, 1 and 3), each judged by fn json_case_failure(spec: &CommandSpec, case: &JsonCase) -> Option<String>, which runs the case and returns the first failed check's text: the exit differing from case.exit ("expected exit E, got C"), not exactly one object, a wrong envelope, error missing for exit 2 to 6 or present for 0 and 1, or error.exit_code differing; the test asserts None for every case."
- **Proof:**
  In `06-01-PLAN.md:317`, `JsonCase` has only three fields: `contract: Contract`, `input: CaseInput`, and `exit: i32`. `json_case_failure` only checks envelope existence, object count, and that `error.exit_code` matches `case.exit`. It does not have an expected `kind` field and performs no kind validation.
  Furthermore, `every_command_output_matches_its_schema` validates against `docs/json/pre-push.v1.schema.json`, where `failure.kind` is an unconstrained string (`"type": "string"`), as acknowledged in line 95 itself (*"the failure object's kind is a free string in the v1 schema"*).
  Therefore, neither test in `contract.rs` asserts the `kind` of failure cases. An implementer executing 06-05 Task 1 cannot assert kind as written without altering `JsonCase` and `json_case_failure` across all commands (including `check`).

---

### Finding 3: Direct contradiction on shallow repository handling within 06-CONTEXT.md
- **Classification:** MAJOR
- **Target:** [.planning/phases/06-pre-push-guard/06-CONTEXT.md:60](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-CONTEXT.md#L60) vs [.planning/phases/06-pre-push-guard/06-CONTEXT.md:65-68](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-CONTEXT.md#L65-L68)
- **Quoted Text (06-CONTEXT.md:60):**
  > "The guard then sees history exactly as git does, shallow boundaries included. (Owner decision 2026-11-19, replacing Claude's first call that grafts need no refusal.)"
- **Quoted Text (06-CONTEXT.md:65-68):**
  > "A shallow configured repo (`git rev-parse --is-shallow-repository` is true) is refused the same way, with the fix `git fetch --unshallow`: a shallow boundary hides a commit carrying a personal path from the range, while git push pushes all objects needed to complete the ref at the remote (git-push(1) § Shallow repositories). Both refusals apply only to refs that read a range"
- **Proof:**
  Line 60 explicitly states that history is read with "shallow boundaries included" without refusal. Lines 65-68 directly contradict line 60 by stating that a shallow configured repository is refused outright with `git fetch --unshallow`. Line 60 is an unedited artifact from Round 1 that contradicts the Round 2 decision and the rest of the plan set (`06-04-PLAN.md:221-229`, `06-05-PLAN.md:95`).

---

### Finding 4: `GIT_GRAFT_FILE=""` falsely triggers `GraftsPresent` refusal on clean pushes
- **Classification:** MAJOR
- **Target:** [.planning/phases/06-pre-push-guard/06-04-PLAN.md:209-215](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L209-L215)
- **Quoted Text:**
  > "impl Repo { pub fn graft_file(&self) -> Result<Option<PathBuf>, Error> }: when GIT_GRAFT_FILE is present in the process environment (std::env::var_os, as repo.rs reads GIT_DIR), Some(its value as a path), whatever the value, since git then reads that file in place of info/grafts; otherwise common_dir()/info/grafts through std::fs::symlink_metadata: Ok is Some(that path), NotFound is None, any other error is Error::Io naming the path. Existence alone refuses: an empty or unreadable graft file still says the repository uses grafts, and failing closed costs one removal."
- **Proof:**
  In POSIX shells and CI wrappers, environment variables are frequently exported or cleared as empty strings (`export GIT_GRAFT_FILE=""` or `GIT_GRAFT_FILE=`).
  When git runs with `GIT_GRAFT_FILE=""`, git attempts to open `""`, which returns `ENOENT`; git loads no grafts and ignores `.git/info/grafts`.
  However, in Rust `std::env::var_os("GIT_GRAFT_FILE")` returns `Some(OsString::from(""))`.
  `Repo::graft_file` returns `Some(PathBuf::from(""))` because "existence alone refuses... whatever the value".
  In `guard::run` ([06-04-PLAN.md:241](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L241)), this immediately raises `Err(GraftsPresent { path: "" })` and aborts with exit 5, falsely refusing a clean push in an un-grafted repository.

---

### Finding 5: `06-RESEARCH.md` Architectural Responsibility Map contradicts `06-03-PLAN.md` on D-04 discover refusal routing
- **Classification:** MINOR
- **Target:** [.planning/phases/06-pre-push-guard/06-RESEARCH.md:114, 327](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-RESEARCH.md#L114) vs [.planning/phases/06-pre-push-guard/06-03-PLAN.md:12, 127-135](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L12-L135)
- **Quoted Text (06-RESEARCH.md:114):**
  > "| Configured / not configured / discover-refused routing | guard module | git adapter (fallback config read) | D-02, D-04: the guard matches on `RepoModel` itself (the `require` doc says so) |"
- **Quoted Text (06-03-PLAN.md:127-135):**
  > "- src/cli/mod.rs, run_pre_push, after the WSX_SKIP check: on Ok(repo) as 06-01; on Err(discover): build the fallback helper as Git::new(std::env::vars_os().collect()).with_own_worktree(the canonical current directory)... Then match local_config_is_set(&cwd, model::SOURCE_BRANCH): Ok(false) is Outcome::NotConfigured (exit 0, its verdict); Ok(true) is the error model::Error::Git(discover), exiting with its class (D-02); Err(read) prints "wsx pre-push: <discover>" as a diagnostic, then refuses with model::Error::Git(read)."
- **Proof:**
  When `Repo::discover` fails, no `Repo` or `RepoModel` exists ([src/model/mod.rs:82-92](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/src/model/mod.rs#L82-L92)). Discover-refused routing cannot be performed by the `guard` module matching on `RepoModel`. In `06-03-PLAN.md`, this routing is placed entirely in `src/cli/mod.rs` (`run_pre_push`) before `guard::run` is ever called. `06-RESEARCH.md` contains stale architectural mapping stating that `guard` owns discover routing.

---

### Finding 6: TOCTOU race window between `Repo::is_shallow` check and `Repo::range_commits`
- **Classification:** MINOR (SUSPECTED / SPECULATION)
- **Target:** [.planning/phases/06-pre-push-guard/06-04-PLAN.md:235-243, 383-388](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/r3/snap/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L235-L388)
- **Proof:**
  While graft injection is hermetically locked out in child processes by forcing `GIT_GRAFT_FILE="<HEAD>/wsx-no-grafts"` during `range_commits` and `commit_paths`, git provides no environment variable to override or disable `.git/shallow`.
  The guard relies on point-in-time check `Repo::is_shallow` prior to invoking `range_commits`. If a concurrent process creates or updates `.git/shallow` during git push negotiation, `range_commits` will silently truncate commit traversal at the shallow boundary without triggering the refusal. Threat register entry `T-06-30` explicitly accepts this as an operator race, but the asymmetry remains: grafts have child-level enforcement, while shallow boundaries do not.

---

## CONFIRMED
- **Finding 1 (CRITICAL):** `parse_commit_paths` NUL-splitting specification in `06-02-PLAN.md:120-126` treats the final path's terminating `\0` as an illegal token, failing all non-empty diff output streams.
- **Finding 2 (MAJOR):** `every_command_prints_one_json_object` in `06-05-PLAN.md:95` mandates kind assertions that `JsonCase` and `json_case_failure` from `06-01-PLAN.md:317` cannot perform.
- **Finding 3 (MAJOR):** Unmerged Round 1 text in `06-CONTEXT.md:60` directly contradicts the shallow repository refusal rules in `06-CONTEXT.md:65-68`.
- **Finding 4 (MAJOR):** `Repo::graft_file` in `06-04-PLAN.md:209-215` treats `GIT_GRAFT_FILE=""` as an active graft file, falsely refusing clean pushes.
- **Finding 5 (MINOR):** `06-RESEARCH.md:114` Architectural Responsibility Map places discover refusal routing in `guard` matching on `RepoModel`, contradicting its actual placement in `src/cli/mod.rs` in `06-03-PLAN.md:12, 127-135`.

---

## SUSPECTED
- **Finding 6 (MINOR):** TOCTOU race window between `Repo::is_shallow` and `Repo::range_commits` allows concurrent shallow boundary mutation to truncate range traversals without child-level isolation.
