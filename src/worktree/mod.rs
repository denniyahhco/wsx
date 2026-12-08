//! The worktree lifecycle (WTREE-01..06): `wsx new` creates a branch and
//! its worktree from the workspace tip and records it under
//! `model::NEW_RECORD_PREFIX`; `wsx update` merges the workspace branch
//! into a started branch in its worktree; `wsx land` merges a finished
//! branch back into the workspace branch. Each command is one file holding its run,
//! report and outcome; `report` renders them all. What they share is here.

pub mod land;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "first caller: wsx rm, plan 08-10")
)]
mod landed;
pub mod new;
pub mod report;
pub mod update;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::model::{Model, NEW_RECORD_PREFIX};

/// The ref recording that wsx made `branch` (D-04): `refs/wsx/new/`
/// followed by the branch bytes exactly as given, so slashes nest.
pub fn record_ref(branch: &[u8]) -> Vec<u8> {
    [NEW_RECORD_PREFIX, branch].concat()
}

/// Where `branch`'s worktree lives: `<main_root>/<wsx.worktreeDir>/<branch>`,
/// the branch exactly as given, so `feature/x` nests (D-08, D-29). The
/// worktree directory is resolved from the main worktree's root, whichever
/// worktree wsx runs in.
pub fn worktree_path(main_root: &Path, model: &Model, branch: &[u8]) -> PathBuf {
    main_root
        .join(OsStr::from_bytes(&model.worktree_dir))
        .join(OsStr::from_bytes(branch))
}

/// Whether `branch` is the workspace or the integration branch, which wsx
/// never makes or records as a branch of its own: a record would drop the
/// workspace branch from inference (D-05).
pub fn is_protected(model: &Model, branch: &[u8]) -> bool {
    branch == model.workspace_branch.as_slice() || branch == model.integration.branch.as_slice()
}
