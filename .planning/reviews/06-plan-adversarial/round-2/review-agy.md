## CONFIRMED

### 1. Blocker: Contract test loops hardcode zero-operand execution without stdin, breaking all PrePush cases
- **File & Line:** [.planning/phases/06-pre-push-guard/06-01-PLAN.md:296, 314](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L296-L314) vs [tests/harness/contract.rs:558-578, 1005-1035](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/tests/harness/contract.rs#L558-L578)
- **Quoted Text:**
  - `06-01-PLAN.md:296`: `contract::every_command_prints_one_json_object and contract::every_command_output_matches_its_schema gain a PrePush arm: pass (stdin one line pushing the develop tip to refs/heads/feature/clean as a new ref, exit 0, one checked ref, no hit), problems (the workspace tip to refs/heads/feature/leak, exit 1), usage (pre-push --json with no operand, exit 2, failure kind usage), not_configured (wsx.sourceBranch unset, exit 0, outcome not_configured)`
  - `06-01-PLAN.md:314`: `the argv for pre-push is name, "origin", the URL git remote get-url origin prints in work, then --json; the coverage test's CommandSpec literal gains operands: &[].`
  - `tests/harness/contract.rs:567-568`:
    ```rust
    for case in &cases {
        let output = case.wsx(&[spec.name, "--json"]);
    ```
  - `tests/harness/contract.rs:1029-1031`:
    ```rust
    let mut args = vec![spec.name, "--json"];
    args.extend(case.extra);
    let output = case.contract.wsx(&args);
    ```
- **Failure Scenario:**
  `case.wsx()` in `tests/harness/contract.rs:102-107` executes `command(...).args(args).output()`, which connects stdin to an unpiped empty stream. Both `every_command_prints_one_json_object` and `every_command_output_matches_its_schema` loop over `COMMANDS` using uniform per-command execution loops:
  1. If `pre-push` is run through the existing loop (`case.wsx(&[spec.name, "--json"])`), it passes zero positional operands and exits 2 (`UsageErrorKind::Operands`) on every case, making `pass`, `problems`, and `not_configured` unreachable.
  2. If the runner loop is modified to inject the positional operands `[name, "origin", url, "--json"]` per line 314, it cannot execute the `usage` case ("pre-push --json with no operand, exit 2").
  3. Because `Contract` and `SchemaCase` only store fixture metadata and extra CLI flags without stdin buffers, running `pre-push` without piping stdin feeds it EOF. An EOF on stdin causes `pre-push` to process zero updates and exit 0. It is impossible to produce or validate exit 1 (`problems`) in either contract test without refactoring both test harnesses and their underlying case structs to support per-case stdin buffers and variable positional argument lists.
- **Severity:** Blocker

---

### 2. Major: Contradictory operand syntax in `CommandSpec` and usage line generation
- **File & Line:** [.planning/phases/06-pre-push-guard/06-01-PLAN.md:170-183](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L170-L183)
- **Quoted Text:**
  - Lines 170-174:
    ```rust
    CommandSpec {
        id: CommandId::PrePush,
        name: "pre-push",
        operands: &["<remote>", "<url>"],
        schema_version: 1,
    }
    ```
  - Lines 175-176: `check's is &[], pre-push's is &["remote", "url"]. CommandId::PrePush; the entry is { id: PrePush, name: "pre-push", schema_version: 1, operands: &["remote", "url"] }, after check.`
  - Lines 181-183: `Usage lines: "usage: wsx <name>" then " <operand>" per operand, then " [--json]", so "usage: wsx check [--json]" is unchanged and pre-push's is "usage: wsx pre-push <remote> <url> [--json]".`
- **Failure Scenario:**
  The plan specifies two conflicting string literals for `CommandSpec.operands`: line 170 specifies angle-bracketed strings `&["<remote>", "<url>"]`, while line 176 specifies bare names `&["remote", "url"]`. Line 181 dictates that usage lines format by appending `" <operand>"` verbatim for each entry. If line 176 is followed, usage output renders as `"usage: wsx pre-push remote url [--json]"`, contradicting line 183 (`"usage: wsx pre-push <remote> <url> [--json]"`). If line 170 is followed, it contradicts the literal definition in line 176.
- **Severity:** Major

---

### 3. Major: Non-falsifiable URL assertion and missing negative control for the usage case
- **File & Line:** [.planning/phases/06-pre-push-guard/06-01-PLAN.md:294, 296](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/.planning/phases/06-pre-push-guard/06-01-PLAN.md#L294-L296)
- **Quoted Text:**
  `contract::pre_push_never_prints_the_url: for the pass, problems and usage cases, and for the problems case run with the URL as both operands (as git passes a push to a URL), neither stdout nor stderr contains the URL passed as the second operand (control: the URL is non-empty and is in the argv the test passed)`
- **Failure Scenario:**
  Line 296 defines the `usage` case as `usage (pre-push --json with no operand, exit 2, failure kind usage)`. When `pre-push` is executed with zero operands, no URL operand exists in `argv`. Asserting that output does not contain "the URL passed as the second operand" cannot execute for the usage case because there is no second operand. The accompanying negative control ("control: the URL is non-empty and is in the argv the test passed") fails immediately when evaluated against the usage invocation.
- **Severity:** Major

---

### 4. Minor: `Repo::discover` failure outside a git repository triggers `GitFailed` (exit 6) with an irrelevant bypass hint
- **File & Line:** [.planning/phases/06-pre-push-guard/06-03-PLAN.md:127-135](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/.planning/phases/06-pre-push-guard/06-03-PLAN.md#L127-L135) and [.planning/phases/06-pre-push-guard/06-05-PLAN.md:124](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/.planning/phases/06-pre-push-guard/06-05-PLAN.md#L124)
- **Quoted Text:**
  - `06-03-PLAN.md:131-135`: `Then match local_config_is_set(&cwd, model::SOURCE_BRANCH): Ok(false) is Outcome::NotConfigured (exit 0, its verdict); Ok(true) is the error model::Error::Git(discover), exiting with its class (D-02); Err(read) prints "wsx pre-push: <discover>" as a diagnostic, then refuses with model::Error::Git(read). Every refusal ends with BYPASS_HINT as 06-01 set up. No arm names a git::Error variant.`
  - `06-05-PLAN.md:124`: `that running wsx pre-push outside a repository exits 6;`
- **Failure Scenario:**
  When `wsx pre-push <remote> <url>` is run outside a git repository, `Repo::discover` returns `Err(Error::NotARepo)`. Because the D-04 fallback arm explicitly forbids matching on `git::Error` variants ("No arm names a git::Error variant"), it invokes `Git::local_config_is_set`. That executes `git config --local -z --get-all wsx.sourceBranch` in `cwd`. Outside a git repository, `git config --local` exits 128 (`fatal: --local can only be used inside a git repository`). `local_config_is_set` maps exit 128 to `Error::GitFailed`, causing `wsx pre-push` to route into the `Err(read)` third-state path. Stderr receives both the discovery failure and the `git config` failure, exiting 6 (`git_failed`) and printing `BYPASS_HINT`, instructing a user who ran the command outside a git tree that they can bypass the guard using `WSX_SKIP=1`.
- **Severity:** Minor

---

## SUSPECTED

### 5. Major: `guard::no_base_remote_refuses` lacks negative control for successful feature branch pushes in repos without `origin`
- **File & Line:** [.planning/phases/06-pre-push-guard/06-04-PLAN.md:34, 174-175, 253](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/.planning/phases/06-pre-push-guard/06-04-PLAN.md#L34)
- **Quoted Text:**
  `guard::no_base_remote_refuses: devflow layout; the steps run develop_checkout, branches_from_develop and 06-01's workspace_one_ahead (before the rename, since it counts against origin/workspace/dev), then git remote rename origin mine and git config --local wsx.pushRemote mine in work, and fail unless git config --get remote.origin.url and git config --get wsx.baseRemote each exit 1 there; the subject pushes feature/clean to mine from the develop checkout (push_to) and exits 4 with stderr containing "no base remote is set"; Role::Counterpart pushes workspace/dev from work to mine and exits 0 (the push remote's exemption reads no range, so it needs no bound); shared controls`
- **Failure Scenario (Speculation):**
  When a repository defines no remote named `origin` and `wsx.baseRemote` is unset, `guard::run` permanently blocks *all* checked pushes with exit 4 (`NoBaseRemote`), even if pushing clean feature branches to a valid configured `wsx.pushRemote`. In `guard::no_base_remote_refuses`, `shared controls` via `with_controls` execute `clean_control()` against a pristine `RepoConfig::devflow()` fixture where `origin` still exists. The counterpart only pushes `workspace/dev` (exempt from range bounds). There is no test or negative control proving that configuring `git config --local wsx.baseRemote mine` actually permits a clean feature branch push to succeed in a repository lacking an `origin` remote.
- **Severity:** Major

### 6. Minor: `if02_runtime.rs` state assertions do not verify workspace tip masking for `pre-push --json`
- **File & Line:** [.planning/phases/06-pre-push-guard/06-05-PLAN.md:123](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/.planning/phases/06-pre-push-guard/06-05-PLAN.md#L123) and [tests/harness/if02_runtime.rs:494-501](file:///tmp/claude-1000/-var-home-denniyahh-Github-wsx/cae9132c-228d-4f69-9a25-54564526e5c5/scratchpad/review2/snapshot/tests/harness/if02_runtime.rs#L494-L501)
- **Quoted Text:**
  `tests/harness/if02_runtime.rs: Runtime::observe takes the child's stdin (empty for check); the compared commands gain pre-push origin <the runtime fixture's origin URL>, with and without --json, each fed one line pushing the develop tip to refs/heads/feature/clean as a new ref. The state test then requires pre-push's stdout, stderr and exit to match across A, B and C as it does check's`
- **Failure Scenario (Speculation):**
  In `tests/harness/if02_runtime.rs:494-501`, `check_output_does_not_depend_on_agent_files` asserts that for `check --json` (command index 1), `json.masked == 1` because check prints `workspace.tip`. For `pre-push`, `by_command[3]` tests `pre-push --json` pushing `develop` tip to `refs/heads/feature/clean`. Because the workspace tip is not touched during a clean develop push, `json.masked` will be 0. The plan does not specify the expected masking count or assert masking bounds for index 3, leaving the test open to unverified masking assumptions.
- **Severity:** Minor

---

*Note: All scratch probe directories, files, and temporary artifacts created during this review turn were verified deleted, with zero untracked modifications remaining.*
