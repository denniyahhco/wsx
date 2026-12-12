---
phase: "09"
slug: "pr-cut-replay"
status: verified
threats_open: 0
asvs_level: 1
register_authored_at_plan_time: true
created: "2026-12-12"
---

# Phase 09 Security

The audit checks the planned mitigations at ASVS level 1 using source, fixture results, and the final host and pinned-image runs.
D-26 verification covers the defensive controls recorded in 09-12. The original disclosure case remains unverified.
Configuration-defined hook behavior on Git 2.54 and 2.55 remains unverified. The operator chose a separate phase to raise the minimum.

## Trust Boundaries

| Boundary | Data or state |
|---|---|
| CLI and repository metadata | Branch names, scope, refs, paths and cut records |
| Temporary replay worktree | Selected changes, Git hook and merge settings, personal paths |
| Replay and publication | Shared branch ref, cut record and cleanup state |
| Documentation and supported Git | User-visible guarantees and tested version coverage |

## Threat Register

| Threat ID | Category | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|
| T-09-01 | Repudiation | medium | mitigate | Blob comparator and mismatch controls See [09-01](09-01-SUMMARY.md). | closed |
| T-09-02 | Tampering | low | mitigate | Object-type checks in the observer See [09-01](09-01-SUMMARY.md). | closed |
| T-09-SC | Tampering | high | mitigate | Phase dependency manifests unchanged and the exact dependency gate passed. See [09-16](09-16-SUMMARY.md). | closed |
| T-09-03 | Elevation of privilege | medium | accept | Recorded branch candidate-selection boundary See [09-02](09-02-SUMMARY.md). | closed |
| T-09-04 | Denial of service | medium | mitigate | Replay worktree isolation and stale-holder control See [09-02](09-02-SUMMARY.md). | closed |
| T-09-06 | Tampering | high | mitigate | Exact PR branch validation See [09-03](09-03-SUMMARY.md). | closed |
| T-09-07 | Tampering | high | mitigate | Combined ref publication and failure controls See [09-03](09-03-SUMMARY.md). | closed |
| T-09-08 | Tampering | medium | mitigate | Repository history and object-resolution guards See [09-03](09-03-SUMMARY.md). | closed |
| T-09-09 | Information disclosure | high | transfer | Transferred to the personal-path strip in 09-06 See [09-03](09-03-SUMMARY.md). | closed |
| T-09-10 | Tampering | medium | mitigate | Byte quoting for printed paths and refs See [09-03](09-03-SUMMARY.md). | closed |
| T-09-11 | Denial of service | low | mitigate | Cleanup guard and leftover sweep in 09-14 See [09-03](09-03-SUMMARY.md). | closed |
| T-09-45 | Tampering | high | mitigate | Protected target and source refusal tests See [09-04](09-04-SUMMARY.md). | closed |
| T-09-12 | Tampering | low | mitigate | Default PR name validated as an exact branch See [09-04](09-04-SUMMARY.md). | closed |
| T-09-13 | Information disclosure | high | mitigate | Committed-tree replay and dirty-source fixture See [09-05](09-05-SUMMARY.md). | closed |
| T-09-14 | Tampering | high | mitigate | Checkout, index and merge-state preservation controls See [09-05](09-05-SUMMARY.md). | closed |
| T-09-15 | Information disclosure | high | mitigate | Personal-path stripping and tree assertions See [09-06](09-06-SUMMARY.md). | closed |
| T-09-16 | Tampering | high | mitigate | Literal pathspec handling See [09-06](09-06-SUMMARY.md). | closed |
| T-09-17 | Tampering | medium | mitigate | Empty reset input control See [09-06](09-06-SUMMARY.md). | closed |
| T-09-18 | Information disclosure | high | transfer | Transferred to the scoped D-26 check in 09-12 See [09-06](09-06-SUMMARY.md). | closed |
| T-09-19 | Tampering | high | mitigate | Merge classification and resolution controls See [09-07](09-07-SUMMARY.md). | closed |
| T-09-20 | Denial of service | low | accept | Bounded Git history reads See [09-07](09-07-SUMMARY.md). | closed |
| T-09-21 | Tampering | medium | mitigate | Scope parsing and refusal checks See [09-08](09-08-SUMMARY.md). | closed |
| T-09-22 | Information disclosure | medium | mitigate | Literal scope matching and test controls See [09-08](09-08-SUMMARY.md). | closed |
| T-09-23 | Spoofing | low | accept | Git signing contract and signed replay test See [09-09](09-09-SUMMARY.md). | closed |
| T-09-24 | Repudiation | medium | mitigate | Scenario expectation controls See [09-09](09-09-SUMMARY.md). | closed |
| T-09-25 | Denial of service | low | mitigate | Model resolution before fetch See [09-09](09-09-SUMMARY.md). | closed |
| T-09-26 | Information disclosure | high | mitigate | Personal-move refusal controls See [09-10](09-10-SUMMARY.md). | closed |
| T-09-27 | Information disclosure | medium | accept | Similarity limit recorded in docs/cut.md See [09-10](09-10-SUMMARY.md). | closed |
| T-09-28 | Tampering | medium | mitigate | External diff disabled during detection See [09-10](09-10-SUMMARY.md). | closed |
| T-09-29 | Tampering | high | mitigate | Five replay hook tests green on Git 2.56.0 and 2.56.1 See [09-11](09-11-SUMMARY.md). | closed |
| T-09-30 | Elevation of privilege | medium | mitigate | Publication reference-transaction hook control See [09-11](09-11-SUMMARY.md). | closed |
| T-09-31 | Tampering | medium | transfer | Transferred to the minimum-Git decision in 09-17 See [09-11](09-11-SUMMARY.md). | closed |
| T-09-32 | Information disclosure | high | mitigate | D-26 guard, benign mixed refusal and failing control. Original disclosure case remains unverified under the recorded evidence substitution. See [09-12](09-12-SUMMARY.md). | closed |
| T-09-33 | Tampering | low | accept | Git owns merge-driver and recorded-resolution behavior See [09-12](09-12-SUMMARY.md). | closed |
| T-09-34 | Tampering | high | mitigate | Expected-ID record deletion and live-record preservation control See [09-13](09-13-SUMMARY.md). | closed |
| T-09-35 | Tampering | medium | mitigate | Version and malformed-line parser tests See [09-13](09-13-SUMMARY.md). | closed |
| T-09-36 | Repudiation | low | mitigate | Deletion report and reflog evidence See [09-13](09-13-SUMMARY.md). | closed |
| T-09-37 | Denial of service | medium | mitigate | Live-owner lock control See [09-14](09-14-SUMMARY.md). | closed |
| T-09-38 | Tampering | high | mitigate | Cut-directory sweep and unrelated-worktree negative control See [09-14](09-14-SUMMARY.md). | closed |
| T-09-39 | Tampering | low | accept | Git common-directory write-access boundary See [09-14](09-14-SUMMARY.md). | closed |
| T-09-40 | Tampering | high | mitigate | Failure, panic and interrupt fixture controls See [09-15](09-15-SUMMARY.md). | closed |
| T-09-41 | Tampering | high | mitigate | Ref transaction and winner preservation checks See [09-15](09-15-SUMMARY.md). | closed |
| T-09-42 | Elevation of privilege | medium | mitigate | Test-only failure injection and production build See [09-15](09-15-SUMMARY.md). | closed |
| T-09-43 | Repudiation | medium | mitigate | Refusal documentation contract and failing fixture See [09-16](09-16-SUMMARY.md). | closed |
| T-09-44 | Information disclosure | medium | mitigate | Similarity limit and later cut audit documented See [09-16](09-16-SUMMARY.md). | closed |
| T-09-46 | Tampering | high | mitigate | Minimum-version choice recorded without obtaining a Git binary See [09-17](09-17-SUMMARY.md). | closed |
| T-09-47 | Repudiation | medium | mitigate | DevFlow answer, scope record and version-acceptance test See [09-17](09-17-SUMMARY.md). | closed |

## Accepted Risks Log

| Threat | Recorded scope | Source |
|---|---|---|
| T-09-03 | Recorded branch candidate-selection boundary | [Planned disposition](09-02-PLAN.md) |
| T-09-20 | Bounded Git history reads | [Planned disposition](09-07-PLAN.md) |
| T-09-23 | Git signing contract and signed replay test | [Planned disposition](09-09-PLAN.md) |
| T-09-27 | Similarity limit recorded in docs/cut.md | [Planned disposition](09-10-PLAN.md) |
| T-09-33 | Git owns merge-driver and recorded-resolution behavior | [Planned disposition](09-12-PLAN.md) |
| T-09-39 | Git common-directory write-access boundary | [Planned disposition](09-14-PLAN.md) |

## Security Audit Trail

| Audit date | Registered | Closed within the recorded scope | Open at the configured threshold |
|---|---|---|---|
| 2026-12-12 | 47 | 47 | 0 |

## Sign-Off

- [x] All registered threats have a disposition.
- [x] The planned accepted risks and the two verification limits are recorded.
- [x] No registered threat is open at the configured threshold within the recorded validation scope.
