---
phase: "14"
slug: release-gate
status: verified
threats_open: 0
asvs_level: 1
register_authored_at_plan_time: true
created: "2026-12-30"
---

# Phase 14 Security

## Trust Boundaries

| Boundary | Data crossing |
| --- | --- |
| Primary workspace to disposable DevFlow Git fixtures | Exact source identity, local refs, and synthetic settings |
| Disposable execution to evidence | Command argv and exits, resolved executable paths, refs, and fixture bytes |
| Evidence to release readiness | Candidate identity, tool and test inventories, artifact fingerprints, and typed outcomes |
| Release readiness to DevFlow adoption | Per-operation findings and operator-owned policy decisions |

## Threat Register

| Threat | Category | Component | Severity | Disposition | Observed control | Status |
| --- | --- | --- | --- | --- | --- | --- |
| T-14-01 | T/I | Disposable execution | high | mitigate | 14-01-SUMMARY.md records the disposable source clones, local origin, synthetic tools and live-sibling/ref preservation controls. | Closed |
| T-14-02 | S/R | Runner evidence | high | mitigate | The actual runner and observer recorded cwd, branch, Git, and WSX identity. Wrong path and branch controls failed in 14-01. | Closed |
| T-14-03 | T | Fixture classification | high | mitigate | 14-02-SUMMARY.md records independently asserted state, setup and chain preconditions, exits and refs. | Closed |
| T-14-04 | T/R | Ignored-file preservation | high | mitigate | 14-02 byte-preservation and refusal controls distinguish the collisions. The handoff blocks affected operations from adoption. | Closed |
| T-14-05 | E | Printed recovery | high | mitigate | 14-03-SUMMARY.md records execution under disposable local origins and checks that only the intended branch advanced. | Closed |
| T-14-06 | T/R | Regression acceptance | high | mitigate | The isolated ref assertion rejected a deliberately wrong expectation. Seven named harness sides passed, and original oracle expectations were retained. | Closed |
| T-14-07 | T/R | Scenario coverage | high | mitigate | 14-04 and 14-06 reconcile nextest inventories and JUnit with the exact scenario IDs. Restoring the skip marker fails the zero-disabled gate. | Closed |
| T-14-08 | S/R | Git compatibility | high | mitigate | All final Git lanes record actual traced executable identities, including replaced PATH. The floor control rejects 2.56.1. | Closed |
| T-14-09 | T/R | Mutation inventory and provenance | high | mitigate | 14-05 matches exact listed and executed identities and verifies the genuine baseline plus 11 independent failing controls. | Closed |
| T-14-10 | R | Survivor disposition | high | mitigate | The only equivalent survivor has an individual reproduction on all three Git versions. Final measurements have zero unexplained survivors or timeouts. | Closed |
| T-14-11 | T/R | Final evidence | high | mitigate | The final validator matches the independently pinned candidate, checks artifact digests and rejects 31 altered receipts. | Closed |
| T-14-12 | E | DevFlow adoption | high | mitigate | 14-DEVFLOW.md retains the file-loss, named-base, and fallback decisions for the operator. The trial does not adopt the operations. | Closed |
| T-14-SC | T | Supply chain | high | mitigate | Plans use the existing locked dependencies and verify pinned tooling, image identity, and dependency audit. No package or behavior was added to the production dependency surface. | Closed |

No risks were accepted. The DevFlow file-loss and compatibility findings remain in the handoff as adoption blockers. The planned control is to surface those findings before adoption.

## Security Audit Trail

| Date | Threats | Closed | Open | Verification |
| --- | --- | --- | --- | --- |
| 2026-12-30 | 13 | 13 | 0 | GSD ASVS level 1, verified against the plan register, six summaries, and candidate evidence in 14-RELEASE-GATES.md. |
