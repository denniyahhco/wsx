# Phase 11 — Commit guard and hook installation pattern map

- **Mapped** 2026-12-16
- **Source** `2cf81fbd3247a214c5c119d5ac561710bf404816`
- **Files classified** 16
- **Analogs found** 16 of 16, including five partial matches

The new Rust module paths are proposed. Use the current binary and direct Rust contract harness. The Phase 11 context and research supply the policy and transaction contracts where the analogs cover only part of the behavior.

## File Classification

| New or modified file | Role | Data flow | Closest tracked analog or extension point | Match |
|---|---|---|---|---|
| `src/cli/commands.rs` | config | transform | Existing `Check`, `PrePush`, and `New` specs in the same file | exact |
| `src/cli/mod.rs` | controller | request-response | Existing `run_pre_push` and `pre_push_here` in the same file | exact |
| `src/guard/pre_commit.rs` | service | event-driven | `src/guard/mod.rs` | role-match |
| `src/model/mod.rs` | model | transform | Existing manifest-independent `destination` and integration ladder in the same file | role-match |
| `src/git/worktrees.rs` | utility | request-response | `src/git/replay.rs` cached diff and byte parser | role-match |
| `src/git/hooks.rs` | service | file-I/O | `src/git/config.rs` live reads and `src/cut/mod.rs` lock ownership | role-match |
| `src/git/config.rs` | utility | request-response | Existing origin-aware config read in the same file | role-match |
| `src/git/spawn.rs` | utility | request-response | Existing cached `ensure_version` and `Git::from_process` in the same file | exact |
| `tests/cli.rs` | test | request-response | Existing vendor-version tracer in the same file | exact |
| `tests/harness/contract.rs` | test | event-driven | Existing ordinary-commit and cut replay controls in the same file | exact |
| `docs/guard.md` | documentation | transform | Existing refusal and recovery tables in the same file | exact |
| `README.md` | documentation | transform | Existing Rust runtime requirements in the same file | exact |
| `docs/json/pre-commit.v1.schema.json` | config | transform | `docs/json/pre-push.v1.schema.json` | exact |
| `docs/json/install-hooks.v1.schema.json` | config | transform | `docs/json/pre-push.v1.schema.json` | exact |
| `docs/json/README.md` | documentation | transform | Existing schema index and pin policy in the same file | exact |
| `docs/exit-codes.md` | documentation | transform | Existing exit classes and kind table in the same file | exact |

Register any chosen internal modules alongside the existing `mod` declarations in `src/guard/mod.rs:26` and `src/git/mod.rs:19–36`. A shared cut-record helper may touch `src/cut/record.rs` and its caller in `src/cut/mod.rs`. Change `src/exit.rs` only if a new error type or kind needs explicit classification. These edits depend on the implementation layout.

## Pattern Assignments

### CLI dispatch, output and floor

Use the `CommandSpec` table in `src/cli/commands.rs:46–104`. `Check` supplies the zero-operand shape, `New` supplies the single boolean flag shape, and `PrePush` preserves Git's two operands. The parser and dispatcher in `src/cli/mod.rs:46–108,141–249` generate usage from that table. `pre-commit` needs no operands and `install-hooks` needs the `--uninstall` flag. Git supplies the existing `pre-push` arguments and stdin unchanged.

`src/cli/mod.rs:877–894` establishes the current hook boundary and sensitive input handling. The final lines are the adapter shape to reuse for pre-commit, with a different policy call.

```rust
let git = Git::from_process(&repo);
let (remote, url) = (remote.as_bytes(), url.as_bytes());
let remote = (remote != url).then_some(remote);
guard::run(&repo, &git, remote, url, &mut std::io::stdin().lock())
```

Use `src/cli/mod.rs:293–350,843–870` for stdout and stderr routing and a single JSON envelope. Ordinary guard refusals carry a typed verdict and `ExitClass::Problems`. Errors return the corresponding class and failure envelope through `src/exit.rs:8–38,62–86`. Keep the existing pre-push discovery and `WSX_SKIP` behavior on its own path. Choose any pre-commit bypass policy explicitly before documenting it.

`src/git/spawn.rs:478–525` caches the version check per Git helper and retains the full reported version in `Error::GitTooOld`. Make the cached gate callable before the installer creates its lock or candidate. The first normal child in `Git::run` calls `self.ensure_version(worktree)?` before preparing the command. Extend `tests/cli.rs:115–176` for both installer modes. Its tracer prints a vendor-suffixed version, asserts exit 6 and `git_too_old`, and requires `assert_eq!(calls, "--version\n", "{arguments:?}");`. Compare config, worktree and hook state as well, including absence of transient installer paths on return.

### Pre-commit policy, records and selected index

`src/guard/mod.rs:24–45,64–68` models a guard as a read-only adapter returning a typed decision, with the CLI responsible for output. The existing pre-push service reads committed history and serves as the service shape. For Phase 11, read the exact local HEAD with `Repo::head_branch` (`src/git/worktrees.rs:375–396,415–416`) and use validated `refs/heads/` short names. Detached HEAD yields `None`. Unborn symbolic HEAD is still a named branch.

Apply D-04 before resolving the personal manifest or reading the index. `src/model/mod.rs:495–537` shows how to resolve branch policy inputs without the full model. `src/model/mod.rs:763–803,821–841,883–910` validates bare branch names and locates integration rungs by exact ref. The remote HEAD rung only runs after the initial rungs fail. GUARD-05 needs a separate cached default lookup even when integration resolves first. Use the base remote and require a target under its own remote-tracking prefix, with a split base/push fixture. `ConfigRead::values` (`src/git/config.rs:28–38`) retains repeated and empty values, allowing explicit empty replacement to be distinguished from an unset key. Finalize the list grammar and unconfigured-repo treatment in the plan.

For GUARD-04, `src/model/mod.rs:546–575` supplies the record namespaces. `src/cut/record.rs:48–51,104–128` builds the exact ref and parses the versioned blob. Existing cut preflight reads the exact ref and validates the record (`src/cut/mod.rs:1227–1229,1259–1284`). Its core lookup is reusable.

```rust
let refs = repo.list_refs(git, &[pr_ref.to_vec(), record_ref.to_vec()])?;
let exact = |name: &[u8]| refs.iter().find(|reference| reference.name == name);
```

The recorded-tip comparison at `src/cut/mod.rs:1290–1310` governs replacement safety. Branch identity for GUARD-04 continues after a clean commit advances the PR branch. Cover the same branch name before the record exists, after cut, and after the follow-up commit. Define the diagnostic for an invalid exact record and use actual `wsx new` and workspace fixtures for the allowed cases.

`src/model/mod.rs:59–76,914–940` provides the workspace-tip manifest and personal-path matcher. `src/model/manifest.rs:346–351` distinguishes descendants from adjacent names. Match bytes throughout and apply the existing quoting at the reporting boundary (`src/cli/mod.rs:135–139`).

```rust
path.strip_prefix(entry)
    .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/"))
```

`src/git/replay.rs:245–257,390–417` has the closest staged-path parser. Reuse the NUL-framed status/path validation and no-renames semantics with a regular Git child. Replay's `diff-index … HEAD` and `replay_child` are specific to replay. The commit adapter needs an unborn-compatible cached diff and the owning worktree's original `GIT_INDEX_FILE`. `src/git/spawn.rs:257–264,340–371` preserves that variable at the canonical owning worktree root. Use `src/git/testing.rs:850–867` for the actual path-limited linked-worktree commit shape. On a guarded branch exercise both directions where persistent staging and Git's selected index disagree. Include add, delete, rename source and destination, and unusual path bytes. Test read and parse failures as failures.

### Config registration, origin checks and lock ownership

`src/git/config.rs:46–105,267–368` is the read pattern. `git config` supplies `scope NUL origin NUL key [LF value] NUL`, including duplicate values, and `is_own_file` resolves relative file origins against the command cwd. The existing `read_config` deliberately filters outside origins for `wsx.*`. The installer needs those outside origins to detect conflicts. Query the reserved names in the invoking repo while holding the common-config lock, and reuse the byte framing and `GIT_CONFIG` removal. Keep Git's live config path for effective reads, including relative includes. Keep errors separate from an empty match.

```rust
let cwd = self.worktree().unwrap_or(self.git_dir());
let output = git.run_without_var(cwd, READ_ARGS, "GIT_CONFIG")?;
let nothing_matched =
    output.status.code() == Some(1) && output.stderr.is_empty() && output.stdout.is_empty();
```

`scripts/setup-repo.sh:44–48,175–188` supplies the friendly name and `.command`/`.event` shape for a single contributor hook. The Phase 11 installer needs a separate transaction for both WSX registrations. Use the proposed `hook.wsx-pre-commit.*` and `hook.wsx-pre-push.*` keys and plain `wsx pre-commit`/`wsx pre-push` values. Decide ownership from all records and origins. Absent and exact complete states are the two permissible inputs. Preserve user's other hooks and event settings. Give conflicts and lock contention actionable diagnostics without exposing config values or remote URLs.

`src/cut/mod.rs:1442–1492,1516–1521,1563–1567` demonstrates same-directory lock naming, exclusive creation, ownership checks and cleanup after a failure. The native config lock protocol is a new implementation. Cut's additional `try_lock` is for ownership of a temporary worktree. Use Git-compatible exclusive creation of the lock for the resolved common config target and hold it across authoritative read and candidate publication. Have Git edit the private candidate and publish the complete result once, preserving mode and cleaning up owned scratch paths. Use the research transaction pattern for symlinks, lock release and candidate failure. Keep the no-op path free of config replacement. Prove each with native Git contention in a linked worktree, a failure after a candidate edit, and before/after config snapshots.

### Real Git scenarios and test routing

Use `tests/harness/contract.rs:830–939` for the ordinary-hook control, marker log, asserted replay count and final reference-transaction control. The core replay assertion is small.

```rust
let (object, _) = contract.cut(CUT_PR, 0);
assert_eq!(object["replayed"].as_array().unwrap().len(), 2);
let events = fs::read_to_string(log).unwrap();
assert!(events.is_empty(), "hooks ran during replay:\n{events}");
```

`tests/harness/guard.rs:538–571` proves a locally configured push hook through the existing guard. Use the public installer for the Phase 11 fixture and place a WSX logging shim on the fixture's `PATH`. Drive actual `git commit` and `git push`. Observe WSX's own refusal, user hook marker calls, the full push ref stream, and the unchanged destination. Include global `core.hooksPath` and a Husky variant. Use the same installed configuration and PATH for cut, require a replayed commit and published branch/record, and pair zero replay invocations with an ordinary commit that invokes the shim. Keep the existing publication-hook assertion. `src/git/replay.rs:311–329,419–431` is the replay boundary to exercise before considering any replay change.

`tests/harness/env.rs:143–184` gives each child a private HOME/config and controlled PATH. Give Git an explicit fixture PATH without the shim for the executable-missing control. Check that no other `wsx` is reachable there. Build pre-commit cases where the protected check and personal check fail independently, one overlap case that records branch-first refusal and unchanged staging, and one follow-up attempt after switching. Force always-pass and always-refuse for each of the two rules independently and record the failing selectors. Preserve HEAD/staging snapshots and assertion messages so an unrelated failure cannot satisfy a control.

`scripts/check.sh:38–46,182–200` owns nextest routing. Run exact selectors individually through `scripts/check.sh test -E 'test(=<selector>)'` and use `scripts/check.sh all` for the full gate. `.github/workflows/ci.yml:53–72` shows the pinned-image test entry. The Phase 10.1 verification records real Git 2.55.0 and 2.56.1 executables and active hook controls (`.planning/phases/10.1-git-compatibility-by-command/10.1-VERIFICATION.md:18–23,41–43`). Repeat the new installed-hook scenario on an actual floor executable and a current supported Git. The synthetic vendor wrapper covers early refusal only. Ensure harness child PATH selects the intended executable and record its identity.

### Schemas and user documentation

- `docs/json/pre-push.v1.schema.json` and `docs/json/README.md:26–62,70–82` supply the output envelope, outcome/error split, raw byte representation and immutable versioning. Give both commands v1 schemas, add their schema cases and blob pins to `tests/harness/contract.rs:6556–6572,6707–6805,6844–6884,6984–7031`, and list them in `docs/json/README.md:9–24`.
- Extend the behavior/refusal/recovery form in `docs/guard.md:1–9,48–63` with both guard rules, registration identity, uninstall/conflict recovery, protected-list syntax, and PATH guidance for terminal, IDE and CI Git. Link it from the Rust section in `README.md:235–250`. The earlier README automation section describes Python 0.1.0. Update `docs/exit-codes.md:13–38` for the new command outcomes and any new kinds. `docs/cut.md:270–284` already describes the replay/publication hook boundary and is an optional explanatory cross-reference.

## Shared Patterns

- Keep byte slices through Git refs, paths and config values. Convert through the existing quote or JSON byte representation only for output.
- Treat ordinary Git refusal as a policy result and propagate discovery, unreadable input, and parse failures with their own diagnostics. Pre-commit policy reads the selected index and branch metadata. The installer writes only the common config transaction.
- Use child-scoped environment, argv arrays and bounded Git helpers. Runtime PATH decides which WSX executes. Git continues to own traditional and configured hook dispatch.

## No Analog Found

| Behavior | Role and data flow | Use |
|---|---|---|
| Native-compatible common Git config publication | service, file-I/O | Use the Phase 11 research transaction. Existing code provides origin reads and temporary-worktree lock ownership. |
| A branch-wide pre-commit decision independent of workspace manifest loading and integration rung precedence | service, event-driven | Add the protected-branch decision using the existing ref and config primitives. |
| Public installer, active WSX and user hooks, and zero installed guard invocations during replay in one scenario | test, event-driven | Compose the existing hook, replay and hermetic fixtures and retain both ordinary-operation controls and the publication check. |

## Metadata

The parent supplied relationships from the current Graphify report for `2cf81fbd`. Source excerpts were checked against the checkout and analog paths against `git ls-files`. Search scope covered CLI, guard, model, Git adapters, cut, test harness, project gates and user documentation. This map records source patterns and prior fixture evidence. Phase 11 implementation and runtime verification are pending.
