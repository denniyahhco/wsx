---
phase: 12-workspace-initialization
review: 12-REVIEW.md
created: 2026-12-19T03:14:07.714Z
---

# Phase 12: Review disposition

Every finding starts `open`. Update a row when the finding is fixed, accepted or rejected.

| ID | Severity | Finding | Disposition | Note |
|----|----------|---------|-------------|------|
| CR-01 | critical | `integration_merged` is forced true when nothing is undeclared; an unmerged workspace previews `ready` | fixed | #102, fix commit 7150048 (12-13) |
| CR-02 | critical | A failing hook that touched `.wsx.conf` makes the undo fail; D-26's `commit_failed` becomes exit 6 and the staged file is left | fixed | #104, fix commit 2812f4f (12-14) |
| CR-03 | critical | init commits on a protected or shared branch named by `--workspace`, bypassing the commit guard | fixed | #101, fix commit 30c8935 (12-12) |
| WR-01 | warning | A `keys_missing` preview names no next command | fixed | #103, fix commit 7836f8e (12-13) |
| WR-02 | warning | The suggested next command repeats invalid declarations, so it still fails | open | |
| WR-03 | warning | Terminal control bytes reach stderr raw from `--manifest` lines and hook stderr | open | |
| WR-04 | warning | `--manifest` is read whole with no size limit, and a FIFO blocks | open | |
| WR-05 | warning | The holder path never checks that the holder is still on the workspace branch before `commit --only` | fixed | #105, fix commit 7dd6dd9 (12-15); after-commit read cb5d8d6; the window stays open by D-32 |
| WR-06 | warning | The preview's JSON drops the conflicting config records and every record's conflict reason | open | |
| IN-01 | info | `config_conflict` can be raised with zero records | open | |
| IN-02 | info | Dead conditions | open | |
| IN-03 | info | init reimplements check's classification instead of calling it | open | |
| IN-04 | info | `apply` drops the preview's `wsx check` next step on `already_initialized` | open | |
| IN-05 | info | The usage error quotes an already C-quoted value | open | |
| IN-06 | info | `docs/legacy-wsx.md` links to files CLAUDE.md says are deleted at cutover | open | |
| IN-07 | info | The evidence snapshot misses HEAD symrefs and reflogs | open | |
