---
status: issues_found
reviewed_head: 85e2b2c
diff_base: c7f7adc
---

# Phase 11 remediation review

Reviewed the installer, guard, Git adapters, diagnostics, documentation and regression tests changed by 53673e7. Two findings remain.

## High — Publication can still consume a replacement lock

At src/git/config.rs:910 the rename resolves the source pathname again after the device and inode check. If a stale-lock cleanup overlaps a live installer and another writer takes the lock in that interval, WSX can publish that writer's file over the common config. The open descriptor pins the original inode but does not bind rename to it. The transaction regression substitutes the lock before the ownership check and covers that earlier case only. This finding follows from the code and syscall ordering. Publish from a private installer-owned candidate so a replacement at the public lock path cannot supply the published bytes. Keep the public lock for coordination and qualify the guarantees when a live lock is removed.

## Medium — Git tracing changes the public error classification

At src/guard/pre_commit.rs:202 the broken-ref case compares the entire stderr buffer. The missing-object case also requires a diagnostic at the start of stderr. Git can prefix either diagnostic with trace output. In an isolated repository, the normal pre-commit JSON entry point returned exit 5 and cut_record_invalid for a broken cut ref. Changing only GIT_TRACE to 1 produced exit 6 and git_failed for the same ref. Consumers lose both the record classification and recovery guidance when enabling debugging. Match the expected diagnostic line for the specific Git command and exit status. Cover tracing enabled and disabled alongside the existing unrelated Git failure control.

The full suite was not rerun during this review.
