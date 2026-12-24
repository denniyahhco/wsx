---
phase: "12"
slug: workspace-initialization
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-22"
---

# Phase 12 — Security

The level 1 audit uses the threat registers of the 23 Phase 12 plans and quick tasks 261221-g11 and 261221-ic8. The blocking threshold is high. No threat at or above high is open. Two medium threats are open and do not block.

The audit read source and confirmed that the named tests exist. It ran no tests. The full gate (`scripts/check.sh all`: 1968 passed, 27 skipped) ran separately on the same source on 2026-12-22.

---

## Trust Boundaries

| Boundary | Plans |
|---|---|
| argv (branches, remotes, paths, `--manifest` file, acceptance flag) to init | 12-01, 02, 03, 05, 12, 16, 17 |
| Repository objects, tree names, commit messages and remote-tracking refs to init | 12-01, 05, 13, 16, 17, 21, 22, 23, g11 |
| init to refs, config, index and working tree | 12-01, 04, 06, 07, 14 |
| User hooks, signing and concurrent actors to init's commit and undo | 12-06, 07, 08, 14, 15, 20, 21, 22, 23 |
| Global and included config, and other `wsx` runs' leftovers, to init | 12-04, 08, ic8 |
| init's `next`, refusals and advice to the user's shell and devflow | 12-02, 13, 20, 21, 22, 23, ic8 |
| init to shared branches, and the installed guard to pushes and commits | 12-09, 12, 15, 23, g11 |
| wsx source to agent files (IF-02) | 12-18 |
| Evidence runs and planning files to real repositories and public docs | 12-10, 11, 19 |
| OS random source to init | g11 |

---

## Threat Register

- **Category:** STRIDE letters.
- **Paths:** `apply`, `mod`, `report`, `propose` and `presets` are files in `src/init/`. `model` is `src/model/mod.rs`. `h:` is `tests/harness/init.rs`. A bare `:N` is a line in the last file named or in the component's own file.

| Threat ID | Category | Component | Severity | Disposition | Evidence | Status |
|-----------|----------|-----------|----------|-------------|----------|--------|
| 12-01/T-12-01 | S | path display | medium | mitigate | `src/init/propose.rs:339` and `src/init/report.rs:134, 188` print `--manifest` bytes raw. WR-03, tracked in #117 | open (below high) |
| 12-01/T-12-02 | T | preview writes nothing | high | mitigate | mod:805-1053; `preview_writes_nothing` h:395 | closed |
| 12-01/T-12-03 | T | manifest encoding | high | mitigate | propose:147-157, 316-325; `proposal_round_trips` :1152 | closed |
| 12-01/T-12-04 | I | hidden shared file | high | mitigate | propose:368-383; mod:1009 | closed |
| 12-01/T-12-05 | D | large diffs | low | accept | cap of 20 plus total, mod:32, 991 | closed |
| 12-02/T-12-06 | T | merge guidance | medium | mitigate | `next` holds (mod:1192); `src/init/mod.rs:595-597` and `src/init/report.rs:434` print a `git merge` command with display quoting. Tracked in #118 | open (below high) |
| 12-02/T-12-07 | S | base-ref prefix probe | low | mitigate | mod:1111-1142; h:523 | closed |
| 12-03/T-12-08 | I | `only` hides shared file | high | mitigate | propose:361-383; :875, :1039 | closed |
| 12-03/T-12-09 | D | oversized proposal | low | mitigate | `src/model/manifest.rs:181`; propose:728 | closed |
| 12-04/T-12-10 | T | `write_workspace_keys` | high | mitigate | `src/git/config.rs:631-683`, 1165-1305; :3102 | closed |
| 12-04/T-12-11 | E | included or global key | medium | mitigate | config.rs:1108-1118; :3039 | closed |
| 12-04/T-12-12 | D | sweep across roots | medium | mitigate | `src/git/temp_worktree.rs:44-124`; :351 | closed (note 1) |
| 12-04/T-12-27 | T | commit argv | high | mitigate | `src/git/commit.rs:24-54`; no forbidden argv there; :305 | closed |
| 12-05/T-12-13 | T | `from_manifest` | high | mitigate | propose:174-195, 361-366; :907 | closed |
| 12-05/T-12-14 | I | presets reading files | medium | mitigate | presets:88-111; `tests/if02_scan.rs:640` | closed |
| 12-06/T-12-15 | T | ref publication | high | mitigate | apply:925-973; :1291 | closed |
| 12-06/T-12-16 | T | hook-modified commit | high | mitigate | apply:886-917 before publish | closed |
| 12-06/T-12-17 | R | config before manifest | medium | mitigate | `write_keys` runs last in `commit_manifest`; h:3137 | closed |
| 12-07/T-12-18 | T | holder index and tree | high | mitigate | commit.rs:30-38; h:1498 | closed |
| 12-07/T-12-19 | T | existing `.wsx.conf` | high | mitigate | apply:448-512; h:1638 | closed |
| 12-07/T-12-20 | T | hook rewrite | high | mitigate | apply:670-715; h:1887 | closed |
| 12-07/T-12-28 | R | race or rewrite report | medium | mitigate | apply:886-917; :3229 | closed |
| 12-08/T-12-21 | T | ref race | high | mitigate | apply:499-506; :1199, :1242, :1351 | closed |
| 12-08/T-12-30 | T | post-prepare recheck | high | mitigate | apply:951-963; :1291 | closed |
| 12-08/T-12-22 | E | non-local key | medium | mitigate | apply:228-255; h:2959 | closed |
| 12-09/T-12-23 | I | push after init | high | mitigate | `init_flows.rs:248-292`, 325, 430 | closed |
| 12-09/T-12-29 | I | commit after init | high | mitigate | `fork_layout_end_to_end`, init_flows.rs:325 | closed |
| 12-10/T-12-24 | I | `docs/legacy-wsx.md` | medium | mitigate | no owner or host text found; gitleaks hook, `scripts/setup-repo.sh:47` | closed |
| 12-11/T-12-25 | T | real repositories | high | mitigate | `init-evidence.sh` refuses `--apply`, uses `--no-optional-locks` and `cmp` | closed |
| 12-11/T-12-26 | I | evidence files | medium | mitigate | `cut-pr-branch.sh:161` and `only scripts/workspace` in `.workspace-divergence` | closed |
| 12-12/T-12-31 | E | protected branch | high | mitigate | model:1167, 1266; model:1760; h:3816 | closed |
| 12-12/T-12-32 | T | `wsx.protectedBranches` | medium | mitigate | model:1314-1335; `docs/exit-codes.md:38` | closed |
| 12-12/T-12-33 | D | HEAD names no branch | low | accept | model:1406-1431; exit-codes.md:63 | closed |
| 12-13/T-12-34 | T | unmerged integration | high | mitigate | mod:1009; apply:214; h:737 | closed |
| 12-13/T-12-35 | R | ancestry read failure | medium | mitigate | mod:840-841 uses `?`; no `unwrap_or(true)` in src/init | closed |
| 12-13/T-12-36 | D | no next step | low | mitigate | mod:916-932; h:2752 | closed |
| 12-14/T-12-37 | T | removal of init's index entry (was a forced unstage until #135) | high | mitigate | apply:932; src/git/commit.rs:278, :660; residual entry windows accepted as R-12-13 | closed |
| 12-14/T-12-38 | T | file removal | high | mitigate | apply:986; h:1896; residual window accepted as R-12-12 | closed |
| 12-14/T-12-39 | R | undo hides hook message | medium | mitigate | `undo` returns `Option<Leftover>`; h:1792 | closed |
| 12-15/T-12-40 | T | switch before commit | high | mitigate | apply:569-591; :1419 | closed |
| 12-15/T-12-41 | R | wrong-branch report | medium | mitigate | apply:696-711; :1480 | closed |
| 12-15/T-12-42 | E | key write after stray commit | high | mitigate | apply:684 is the only holder route to `write_keys`; :1567 | closed |
| 12-15/T-12-52 | E | holder window | high | accept | operator decision D-32; docs/init.md:212-230; 12-12 names the exception | closed |
| 12-16/T-12-43 | T | rewritten manifest | high | mitigate | apply:197-202; propose:244; h:2467 | closed |
| 12-16/T-12-44 | R | difference not visible | medium | mitigate | report:299, 560; `contract.rs:3913` | closed |
| 12-17/T-12-45 | S | foreign manifest adopted | high | mitigate | apply:203-207, before config checks; h:2157 | closed |
| 12-17/T-12-46 | R | manifest origin | medium | mitigate | report:251; h:2246 | closed |
| 12-17/T-12-47 | T | config shapes answer | low | mitigate | `src/git/reads.rs:187-231`, gix only; :735 | closed |
| 12-18/T-12-48 | I | IF-02 allowance | medium | mitigate | `agents_preset_allowance_is_narrow`, if02_scan.rs:1005 | closed |
| 12-18/T-12-49 | T | preset hides shared dir | medium | mitigate | presets:104-110; h:1009 | closed |
| 12-19/T-12-50 | T | preview on real repos | high | mitigate | script as T-12-25; three gap-closure snapshots compare equal | closed |
| 12-19/T-12-51 | I | snapshot contents | low | mitigate | `digest()` stores size and sha256 for listings | closed |
| 12-20/T-12-53 | R | wrong commit named | high | mitigate | apply:670-715; :1669, :1750, :1834, :2880; h:3183 | closed |
| 12-20/T-12-54 | T | revert advice | high | mitigate | report:412-430; :1834 | closed |
| 12-20/T-12-55 | E | key write after switch | medium | mitigate | apply:684; :1567, :1603 | closed |
| 12-20/T-12-56 | R | step order | medium | mitigate | HEAD step precedes changed step; :3044 | closed |
| 12-20/T-12-57 | R | hook commit misattributed | medium | mitigate | apply:771-790; :2934 | closed |
| 12-20/T-12-58 | R | second writer named | low | accept | narrowed by D-34: the run line is now required | closed |
| 12-21/T-12-59 | R | copied commit named | high | mitigate | reflog count replaced by the run line, apply:731; :1945, :2084; h:3244 | closed (superseded) |
| 12-21/T-12-60 | T | reset advice | high | mitigate | report:329-337, no `git reset` there | closed |
| 12-21/T-12-61 | S | same-message actor | low | accept | now needs this run's random id; see T-12-78 | closed (superseded) |
| 12-21/T-12-62 | D | commit hidden by no reflog | low | accept | reflogs no longer used; see T-12-77 | closed (superseded) |
| 12-21/T-12-63 | R | false causes in messages | medium | mitigate | :2650, :2701, :2741 | closed |
| 12-21/T-12-64 | T | null commit misread | medium | mitigate | report:649; `init.v1.schema.json:373`, 451; report:814 | closed |
| 12-21/T-12-65 | T | `head_log` parsing | low | mitigate | function removed by D-34 | closed (superseded) |
| 12-21/T-12-66 | R | `applied` names a copy | low | accept | apply:684 | closed (note 2) |
| 12-22/T-12-67 | S | older reflog entry | high | mitigate | D-34 run line; :2006; h:3669 | closed (superseded) |
| 12-22/T-12-68 | R | loose match | high | mitigate | exact line equality, apply:731-739; :2606 | closed (superseded) |
| 12-22/T-12-69 | T | `GIT_REFLOG_ACTION` leak | low | mitigate | variable absent from src and tests | closed (superseded) |
| 12-22/T-12-70 | S | hook cherry-pick | low | accept | see T-12-78 | closed (superseded) |
| 12-22/T-12-71 | D | own commit unnamed | low | accept | see T-12-77 | closed (superseded) |
| 12-22/T-12-72 | S | run value repeats | low | accept | mitigated by T-12-85 | closed (superseded) |
| 12-22/T-12-73 | I | pid in reflog | low | accept | no longer written | closed (superseded) |
| 12-22/T-12-74 | R | docs overclaim | low | mitigate | docs/init.md:218-223 | closed |
| 12-23/T-12-75 | S | re-committed copy | high | mitigate | apply:731; h:3364, h:3418 | closed |
| 12-23/T-12-76 | T | replace ref | medium | mitigate | commit.rs `commit_message`; merge.rs:460-486; :577 | closed |
| 12-23/T-12-77 | D | hook drops the line | low | accept | h:3560; docs/init.md:248-249, 260 | closed |
| 12-23/T-12-78 | S | hook copies init's commit | low | accept | D-34; docs/init.md:258 | closed |
| 12-23/T-12-79 | S | run id collision | low | accept | now mitigated by T-12-85 | closed (superseded) |
| 12-23/T-12-80 | I | pid and time in message | low | accept | id is now 128 random bits | closed (superseded) |
| 12-23/T-12-81 | E | default branch, no cached HEAD | high | mitigate | model:1272-1289; :1814; h:3933 | closed |
| 12-23/T-12-82 | D | pushed workspace refused | low | accept | D-35; docs/init.md:76-81 | closed |
| g11/T-12-83 | E | dangling HEAD | high | mitigate | model:1278-1283; :1909; h:4067 | closed |
| g11/T-12-84 | T | refusal advice | medium | mitigate | model:567-570; :1862 | closed |
| g11/T-12-85 | S | `run_id` | medium | mitigate | apply:92-103; :2337 | closed |
| g11/T-12-86 | D | no `/dev/urandom` | low | accept | apply:323; docs/init.md:236-238 | closed |
| g11/T-12-87 | T | HEAD read race | low | accept | model:1266-1283 | closed (note 3) |
| ic8/T-12-88 | E | set-head command | medium | mitigate | model:571; :2759 | closed |
| ic8/T-12-89 | T | refusal prose | low | mitigate | model:543-547; :2832 | closed |
| ic8/T-12-90 | T | random read order | low | mitigate | apply:323 precedes the sweep at :325; :2375 | closed |
| T-12-SC (23 rows) | T | dependencies | high, low in 12-22 and 12-23 | mitigate; accept in 12-22 and 12-23 | `Cargo.toml`, `Cargo.lock` and `deny.toml` have no change since before the first 12-01 commit | closed |

T-12-SC appears in 12-01 to 12-19, 12-22, 12-23, g11 and ic8, so the register holds 113 rows: 90 numbered threats and 23 T-12-SC rows.

### Gap execution audit at c5efeae

The level 1 source audit found zero open threats at the high blocking threshold for plans 12-31 through 12-33. The six new numbered threats and three shared supply-chain rows are closed. The register now has 122 rows with 120 closed and two existing medium threats open.

| Threat | Evidence | Disposition |
| --- | --- | --- |
| 12-31/T-12-91 | Rollback checks the direct workspace tip, tracked manifest, staged blob, and regular-file ownership before cleanup. | Closed |
| 12-31/T-12-92 | Both early refusals give inspection-only guidance scoped to the holder. Linked-holder and quoting controls cover the rendered commands. | Closed |
| 12-32/T-12-93 | Settlement observes immediate HEAD and confirms exact branch state or detached commit in a second sample. Disagreement refuses before config publication. | Closed |
| 12-32/T-12-94 | Uncertain settlement uses bounded diagnostics and names a verified workspace commit only when the run line proves attribution. | Closed |
| 12-33/T-12-95 | The prepared transaction requires the exact direct old tip and aborts on disagreement before commit. | Closed |
| 12-33/T-12-96 | Config publication follows acknowledgement or a fresh exact direct new-tip check. Refusal and error paths retain temporary-worktree cleanup. | Closed |
| 12-31 to 12-33/T-12-SC (3 rows) | The active commands use pinned tools and locked dependencies. The gap fix leaves the dependency and toolchain inputs unchanged. | Closed |

WR-21 records the same-worktree alternate-index caveat. WR-22 records that late ref-state observations use test doubles, while the preflight fixture exercises a real alias. Holder ref confirmation remains a sampled read. The recorded UAT acceptance applies to its original sampled scenarios.

### Open threats

- **T-12-01 (medium):** a `--manifest` path holding an ESC byte reached stderr raw. The auditor reproduced it. Tracked as WR-03 in #117.
- **T-12-06 (medium):** with an integration branch named `dé$(touch${IFS}PWNED)`, the apply refusal printed `git merge "d\303\251$(touch${IFS}PWNED)"`. Running that line in `sh` created the file. Reproduced twice through the binary. Tracked in #118.

### Notes

1. **T-12-12:** the plan says the sweep touches registered worktrees only. The code also deletes unregistered directories directly under its own root. The owner lock and per-root limit still apply.
2. **T-12-66:** see the accepted-risk entry for the corrected trigger.
3. **T-12-87:** see the accepted-risk entry for the corrected direction.
4. **Superseded:** D-34 replaced the reflog mechanism with the `Wsx-Init-Run` line, and D-36 made its id random. The superseded rows are judged against the current mechanism.

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-12-01 | T-12-52 | Operator decision D-32: a milliseconds-wide holder window that needs a concurrent actor. It is detected afterwards, no key is written, and recovery is documented. | operator (D-32) | 2026-12-20 |
| R-12-02 | T-12-05 | Output is linear in the diff, and hidden lists are capped at 20. | plan disposition | with the plan |
| R-12-03 | T-12-33 | Same exit-5 failure and same fix as the guard. | plan disposition | with the plan |
| R-12-04 | T-12-58 | Needs a racing second writer, and since D-34 also this run's line. | plan disposition | with the plan |
| R-12-05 | T-12-66 | The branch holds exactly the intended manifest and the keys written are correct. The plan says a second writer is needed; IN-18 records that a post-commit hook alone can trigger it. | plan disposition | with the plan |
| R-12-06 | T-12-77 | Fail-safe: init names no commit and gives advice. Replaces T-12-62 and T-12-71. | operator (D-34) | 2026-12-21 |
| R-12-07 | T-12-78 | The copy carries this run's change and must pass the shape checks. Replaces T-12-61 and T-12-70. | operator (D-34) | 2026-12-21 |
| R-12-08 | T-12-82 | One `git remote set-head` clears the refusal. | operator (D-35) | 2026-12-21 |
| R-12-09 | T-12-86 | Fails closed before any write. | plan disposition | with the plan |
| R-12-10 | T-12-87 | The operator deferred IN-29. The plan's claim that the race can only add a refusal is wrong for one order: a fetch between the two HEAD reads can remove the refusal for `--workspace main`. | operator (deferred IN-29 to the backlog, before this correction) | 2026-12-21 |
| R-12-11 | T-12-SC (12-22, 12-23) | No dependency was added. | plan disposition | with the plan |
| R-12-12 | T-12-38 | Residual after the mitigation: init checks that `.wsx.conf` is its own file and then unlinks the path, so a different file another process moves there in between is deleted without a report. It needs a concurrent actor during the rollback of a failed run. Tracked in #136, `12-UAT.md` item 12. | operator | 2026-12-24 |
| R-12-13 | T-12-37 | Residual after the mitigation: init's entry is removed if its executable bit changes between the check and the removal, an identical entry counts as init's, and an intent-to-add or conflict entry recorded just before init stages is replaced and then lost. A replaced conflict entry's blobs stay in the object store until Git prunes them. Tracked in #136, `12-UAT.md` item 12. | operator | 2026-12-24 |

T-12-72, T-12-73, T-12-79 and T-12-80 need no acceptance any more: D-34 and D-36 removed their causes.

The two concurrency backstops (12-08 and 12-15) rest on sampled evidence the operator accepted in `12-UAT.md`, not on exhaustive proof. The exit-6 loser (R-1) is tracked in #117.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-22 | 113 | 111 | 2 (both medium, below high) | gsd-security-auditor |
| 2026-12-23 | 122 | 120 | 2 (both medium, below high) | gsd-security-auditor, c5efeae |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-22 by the audit; this is not an operator sign-off
