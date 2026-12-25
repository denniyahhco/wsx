//! The worktree lifecycle (WTREE-01..06): `wsx new` creates a branch and
//! its worktree from the workspace tip and records it under
//! `model::NEW_RECORD_PREFIX`; `wsx update` merges the workspace branch
//! into a started branch in its worktree; `wsx land` merges a finished
//! branch back into the workspace branch; `wsx rm` removes a landed branch
//! with its worktree and record. Each command is one file holding its run,
//! report and outcome; `report` renders them all. What they share is here.

pub mod land;
pub(crate) mod landed;
pub mod new;
pub mod report;
pub mod rm;
pub mod update;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::git::{self, Git, ObjectId, Repo};
use crate::model::{Model, NEW_RECORD_PREFIX};

/// The reflog reason of a record moved, or first written, at the workspace
/// commit its branch was fast-forwarded to (D-30).
pub(crate) const RECORD_MOVE_REASON: &str =
    "wsx: move the record to the workspace commit the branch was fast-forwarded to";

/// The ref recording that wsx made `branch` (D-04): `refs/wsx/new/`
/// followed by the branch bytes exactly as given, so slashes nest.
pub fn record_ref(branch: &[u8]) -> Vec<u8> {
    [NEW_RECORD_PREFIX, branch].concat()
}

/// Moves `branch`'s record from `from`, the value read, to `to`, the
/// workspace tip the branch was fast-forwarded to, with
/// `RECORD_MOVE_REASON` in its reflog (D-30): a record another writer moved
/// since it was read is left alone and the child's refusal is the error.
/// Only for a branch whose tip, read before the fast-forward, equals
/// `from`: a branch with commits since its record keeps it, or `wsx rm`'s
/// landed check would stop counting them as the branch's own.
pub(crate) fn advance_record(
    repo: &Repo,
    git: &Git,
    branch: &[u8],
    from: &ObjectId,
    to: &ObjectId,
) -> Result<(), git::Error> {
    repo.update_ref_logged(git, &record_ref(branch), to, Some(from), RECORD_MOVE_REASON)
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
