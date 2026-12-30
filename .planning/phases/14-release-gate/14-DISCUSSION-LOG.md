# Phase 14: Release gate - Discussion Log

> Audit trail. The planning inputs are in 14-CONTEXT.md.

**Date:** 2026-12-30
**Mode:** `14 --auto`
**Areas selected:** DevFlow trial, ignored-file preservation, release evidence

| Area | Options considered | Auto selection and reason |
| --- | --- | --- |
| DevFlow trial | Per-operation results or a single end-to-end verdict | [auto] Record each operation independently so one incompatibility cannot block evidence on another. |
| Ignored-file preservation | Adoption gate on observed loss or acceptance based on existing docs | [auto] Block adoption of affected operations on demonstrated loss. Byte checks and controls give the operator evidence for the policy decision. |
| Release evidence | Final-tip provenance or reuse of historical results | [auto] Use final-tip results with exact tool versions, complete mutation accounting and the existing scenario expectations. This makes the result reproducible. |
| Pending audit refresh | Carry operator timing forward or reopen earlier phases now | [auto] Carry the 0.9 match into the handoff. The refresh remains due after the last shared-file change and before audit, per the earlier operator decision. |

Named-base support, DevFlow fallback policy, ignored-file behavior changes and cutover stay at their existing decision boundaries.
