---
phase: "06"
slug: "pre-push-guard"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-11-20"
---

# Phase 06 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| git -> wsx pre-push | the two hook arguments and the stdin ref lines; a refspec source the user typed reaches the local-ref field | 06-01 |
| pushed commits -> the guard | tree paths are bytes anyone with commit access wrote | 06-01 |
| guard output -> terminal and logs | ref names and paths printed in prose; the URL may carry credentials | 06-01 |
| pushed history -> the guard's range read | commit paths, merges and renames written by anyone with commit access | 06-02 |
| repository state -> git children | grafts, shallow files, replace refs and config such as diff.relative change what git prints | 06-02 |
| the push's environment -> the guard | variables the user or a tool exported (GIT_NAMESPACE, GIT_OBJECT_DIRECTORY, GIT_CONFIG, GIT_CONFIG_COUNT) reach the hook | 06-03 |
| local config -> the configured decision | wsx.sourceBranch in the repository's own config file is the one switch (CONF-07) | 06-03 |
| the remote's state -> the guard | the old value git reports may name a commit the checkout never fetched | 06-04 |
| the object store -> the guard | an object can be missing (partial clone, corruption, deletion) | 06-04 |
| repository state -> the range | a graft file rewrites parent links; a shallow file cuts history at its boundary; a missing base remote leaves no shared bound | 06-04 |
| wsx -> an orchestrator | the JSON object and exit code devflow will branch on | 06-05 |
| docs -> users | the documented bypasses decide how people get past a refusal | 06-05 |
| the test suite -> the guard's correctness claim | a suite that never observes one decision direction cannot tell a broken guard from a working one | 06-06 |
| checkout configuration -> the guard's range read | .gitmodules in the worktree or index, and local config, can change what git diff-tree prints; the guard must judge every change the pushed commits make, whatever that config says | 06-07 |
| the test suite -> the guard's correctness claim | a mutation result older than the code it describes cannot stand as SC5 evidence | 06-07 |

*Data Crossing column names the plan that declared the boundary.*

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-06-01 | Tampering | stdin ref lines reaching a git argv | high | mitigate | push_updates validates both ids as exact-length lowercase hex and the remote ref with check_full_ref_name; the local-ref field is dropped; only peel_commit and list_tree take a validated ObjectId, never text from stdin [06-01] | closed |
| T-06-02 | Information disclosure | the remote URL (second hook argument, and the first for a push to a URL) | medium | mitigate | the URL is never printed or put in JSON (prohibition); contract::pre_push_never_prints_the_url checks stdout and stderr of the pass, problems and three-operand usage runs, of a problems run with the URL as both operands and of a problems run at an unsaved URL, each holding the URL in its argv; the first operand reaches the guard only when it differs from the URL; the URL reaches the guard only for the byte comparison with the saved push URLs and is held in no Report field; the cannot-read line names the remote, never a URL or git's stderr; the payload has no remote or URL member [06-01] | closed |
| T-06-03 | Tampering | terminal escapes in a printed path or ref | medium | mitigate | every path and ref in prose goes through git::c_quote; quoted_newline_name and quoted_non_utf8_name pin the quoted line [06-01] | closed |
| T-06-04 | Elevation of privilege | a push let through on an error in a configured repo | high | mitigate | every Err from resolve, parse, peel or list_tree is a non-zero exit via exit::classify; only WSX_SKIP exactly 1 skips, with a control for 0, true and " 1" [06-01] | closed |
| T-06-05 | Spoofing | a workspace-branch look-alike ref, or the workspace branch on a remote other than the push remote, exempted | high | mitigate | the exemption needs exact byte equality of the remote ref with refs/heads/<workspace branch> and of git's first argument with the push remote and of its second with one of that remote's saved push URLs, None (a URL push) never matching (D-09); unit tests cover devX, dev/x, refs/tags, another remote, a URL, an unsaved URL and no push remote; workspace_branch_to_the_base_remote_is_checked refuses it through a real push to a fork's base remote [06-01] | closed |
| T-06-32 | Spoofing | a one-off push URL (git -c remote.<push>.pushurl=<other>, or the same through GIT_CONFIG_COUNT) sending the workspace branch to another repository under the push remote's name | high | mitigate | the exemption also needs git's second argument among the saved push URLs, read by git remote get-url --push --all with GIT_CONFIG_PARAMETERS and GIT_CONFIG_COUNT removed (D-09): push_urls_ignore_config_parameters and push_urls_ignore_config_count, each with its live-override control; the model's push remote ignores command-scoped config (read_config's scope filter; command_line_parameters_key_is_not_read); 06-03 Task 3 refuses the -c, GIT_CONFIG_COUNT and one-off wsx.pushRemote forms through real pushes [06-01] | closed |
| T-06-SC | Tampering | package installs | high | mitigate | no dependency change in this plan; every gate runs with --locked (L1: no commit touches Cargo.toml or Cargo.lock since the phase began) [06-01] | closed |
| T-06-06 | Information disclosure | a file moved out of a personal path under a clean name | high | mitigate | --no-renames in PATHS_ARGS (both sides listed); rename_out_of_personal_path refuses it; paths_args_pin_the_d07_flags rejects -M, -C, --find-renames and --find-copies in PATHS_ARGS [06-02] | closed |
| T-06-25 | Information disclosure | a commit header misread as a path, or a path misread as a header, in the diff-tree stream | high | mitigate | raw -z framing read by position: every path follows its own ':'-led record (finding 1); commit_paths_keeps_an_empty_commit, commit_paths_judges_a_file_named_like_the_next_commit, and parse_refuses_a_path_without_its_record as the opposite control [06-02] | closed |
| T-06-26 | Information disclosure | an empty personal tree carrying a personal name | low | mitigate | -t in PATHS_ARGS and judged_paths (06-01); commit_paths_marks_an_empty_tree and empty_personal_tree_in_the_range_is_refused [06-02] | closed |
| T-06-07 | Information disclosure | a merge's conflict resolution adding a personal file | high | mitigate | --diff-merges=first-parent; commit_paths_lists_a_merge_against_its_first_parent with the no-flag control [06-02] | closed |
| T-06-08 | Spoofing | gix reading history differently from git under grafts or shallow | medium | mitigate | the range is read by git (D-06); range_commits_honours_a_shallow_boundary_as_git_does here, and 06-04 Task 3's refusals and graft-free, shallow-free range children after it (L1: the named test is absent; the same property is held by range_commits_fails_below_a_shallow_boundary and shallow_refused) [06-02] | closed |
| T-06-09 | Tampering | argument injection into rev-list or diff-tree | medium | mitigate | only validated hex ids after --end-of-options, and ids for diff-tree on stdin; no ref name or path on argv [06-02] | closed |
| T-06-10 | Information disclosure | history carrying personal content under a clean tip | high | mitigate | the range is bounded by the old value and the integration tip only, never remote workspace refs (D-08); range_not_bounded_by_workspace_refs [06-02] | closed |
| T-06-11 | Denial of service | a hung git child in the hook | low | mitigate | Git::run's 10 s deadline per child (04-18) [06-02] | closed |
| T-06-12 | Denial of service | a discover refusal blocking pushes in unrelated repositories | medium | mitigate | the D-04 branch exits 0 when wsx.sourceBranch is unset; six unconfigured counterparts prove it through git push, each pinning the not-configured verdict on stdout [06-03] | closed |
| T-06-13 | Elevation of privilege | an environment making a configured repository read as unconfigured (GIT_CONFIG, -c, GIT_CONFIG_COUNT) | high | mitigate | --local plus run_without_var(GIT_CONFIG); local_config_is_set_ignores_git_config_env and _ignores_command_line_config [06-03] | closed |
| T-06-14 | Elevation of privilege | a failing fallback read treated as unconfigured (fail open) | high | mitigate | any read failure refuses with its own class (orchestrator item 1); unreadable_config_after_a_discover_refusal_refuses [06-03] | closed |
| T-06-15 | Tampering | WSX_SKIP set by accident to a truthy value | low | mitigate | only the exact value 1 skips; the skip prints that it skipped; WSX_SKIP=0 counterpart refuses [06-03] | closed |
| T-06-16 | Elevation of privilege | a forced push over unfetched commits judged with a wrong or empty range | high | mitigate | presence check before rev-list refuses (D-11); unfetched_remote_object_refuses [06-04] | closed |
| T-06-17 | Information disclosure | the fix line echoing a URL with credentials | medium | mitigate | the remote is named only when it differs from the URL argument; a placeholder otherwise; remote_object_missing_names_the_fetch, and contract::pre_push_to_a_url_fetch_fix_names_no_url through the CLI with a credentialed URL as both operands [06-04] | closed |
| T-06-18 | Elevation of privilege | an internal read error letting the push through | high | mitigate | every read error is a non-zero exit; injected_internal_error_refuses (a range commit's tree gone, the observer's reads intact) and the direct missing_manifest_object_refuses test with its exit-0 control [06-04] | closed |
| T-06-19 | Tampering | a lazy fetch from a promisor remote during the hook | low | mitigate | --no-lazy-fetch on the presence child; a missing object refuses [06-04] | closed |
| T-06-27 | Information disclosure | a graft hiding a commit that carries a personal path from the range while the real commit reaches the remote | high | mitigate | graft_file at the first checked update; GraftsPresent refuses (class 5); grafts_refused through info/grafts and GIT_GRAFT_FILE, with the unconfigured counterpart and the clean control; the range children run with GIT_GRAFT_FILE naming a path that cannot exist, so a graft written after the check changes nothing (range_commits_ignores_a_graft_file, commit_paths_ignores_a_graft_file); graft_file reads what git reads, so an empty GIT_GRAFT_FILE or one naming no file is no graft file and one naming a file is (the three graft-variable repo tests; grafts_refused's empty-variable counterpart) [06-04] | closed |
| T-06-29 | Information disclosure | a shallow boundary hiding a commit that carries a personal path from the range while the pushed ref still carries it | high | mitigate | is_shallow at the first checked update; ShallowRepository refuses (class 5) with git fetch --unshallow; shallow_refused from a real depth-1 clone, with the full-clone content control; the range children run with GIT_SHALLOW_FILE naming a path that cannot exist, so a shallow file written after the check changes nothing (range_commits_ignores_a_shallow_file, commit_paths_ignores_a_shallow_file), and a read below a real boundary fails closed (range_commits_fails_below_a_shallow_boundary) [06-04] | closed |
| T-06-31 | Denial of service | grafts or a shallow history blocking the delete that removes a leaked ref, or the user's own workspace push | medium | mitigate | both checks run only for a checked ref, never before stdin; grafted_repo_passes_a_delete, grafted_repo_passes_the_workspace_branch and shallow_refused's two exit-0 counterparts [06-04] | closed |
| T-06-28 | Information disclosure | commits only on a local integration branch left out of the range when there is no base remote | medium | mitigate | NoBaseRemote refuses a push with a checked ref (class 4); no_base_remote_refuses with its workspace-branch counterpart [06-04] | closed |
| T-06-33 | Denial of service | a missing integration ref blocking the delete that removes a leaked ref, or the user's own workspace push | medium | mitigate | resolve's BaseRefMissing and NoIntegrationBranch are held until the first checked update (D-10, D-11); missing_base_ref_refuses's delete and workspace counterparts exit 0 while its subject still exits 4 [06-04] | closed |
| T-06-20 | Repudiation | an outcome whose object drifts from the pinned schema | medium | mitigate | every outcome validated against the v1 schema; the pin test; strictness mutations (L1: every_command_output_matches_its_schema and the SCHEMA_PINS blob pin in tests/harness/contract.rs) [06-05] | closed |
| T-06-21 | Information disclosure | agent-file contents changing guard output (IF-02) | medium | mitigate | the A/B/C runtime comparison covers pre-push [06-05] | closed |
| T-06-22 | Elevation of privilege | users bypassing the guard without knowing what they skip | low | accept | docs/guard.md names both bypasses and what each skips; the refusal names WSX_SKIP=1 [06-05] | closed |
| T-06-23 | Repudiation | a guard that always passes or always refuses still passing the suite | high | mitigate | the three SC5 mutants must be generated and caught; the identity check proves the pass tested what it listed; doctored copies show the identity and survivor checks each fail on a planted fault with their own message; a scratch-clone commit that changes only a test shows the freshness check rejects a result older than the suite [06-06] | closed |
| T-06-24 | Tampering | host tools skewing the gate | medium | mitigate | the phase gate runs in the pinned image; the pinned nextest is first on PATH for the mutation pass [06-06] | closed |
| T-06-34 | Information Disclosure | src/git/range.rs PATHS_ARGS (the range diff) | medium | mitigate | --ignore-submodules=none in PATHS_ARGS, required by paths_args_pin_the_d07_flags through D07_FLAGS; guard::ignored_gitlink_at_a_personal_path_is_refused refuses the add-then-remove of a gitlink at .planning, with the setting shown live and the flag shown restoring the record in the same test [06-07] | closed |
| T-06-35 | Tampering | the other reads a checked ref gets (ls-tree tip listing, rev-list range, cat-file presence) under submodule ignore config | low | accept | measured at planning with git 2.56.1: ls-tree lists the gitlink and rev-list counts every commit with the setting live, and cat-file reads no diff; the container gate runs the new test on the pinned image's git [06-07] | closed |
| T-06-36 | Repudiation | 06-06's mutation result standing as SC5 evidence after this fix | medium | mitigate | the saved 06-06 checks must refuse the 06-06 result once Task 1 lands; a fresh pass at the new head must pass the same checks and catch the three SC5 mutants [06-07] | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-06-01 | T-06-22 | docs/guard.md names both bypasses and what each skips; the refusal names WSX_SKIP=1 | plan 06-05 disposition | 2026-11-20 |
| AR-06-02 | T-06-35 | measured at planning with git 2.56.1: ls-tree lists the gitlink and rev-list counts every commit with the setting live, and cat-file reads no diff; the container gate runs the new test on the pinned image's git | plan 06-07 disposition | 2026-11-20 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-11-20 | 36 | 36 | 0 | Claude (orchestrator, L1 grep: every named test or symbol searched in src/tests/scripts; short-circuit, no auditor spawned: threats_open 0, plan-time register, ASVS 1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-11-20
