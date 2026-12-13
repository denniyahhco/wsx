//! Gate B (D-13): every non-personal path the replayed PR tip adds over the
//! fetched base needs a `shared` entry that authorizes it. The decision is
//! made by the pure functions below; `unauthorized_paths` does the git reads.

use crate::git::{Error, Git, ObjectId, Repo};
use crate::model::Model;

/// The non-personal paths the PR tip `tip` adds over the fetched base `base`
/// that no shared entry authorizes, in diff order. Empty means Gate B passes.
#[expect(
    clippy::too_many_arguments,
    reason = "the three tips, the cut's two commit lists and the reads they need are \
              Gate B's whole input; a struct would only rename them"
)]
pub(super) fn unauthorized_paths(
    repo: &Repo,
    git: &Git,
    model: &Model,
    _source_tip: &ObjectId,
    base: &ObjectId,
    tip: &ObjectId,
    _selected: &[ObjectId],
    _picks: &[ObjectId],
) -> Result<Vec<Vec<u8>>, Error> {
    let new = new_paths(repo, git, model, base, tip)?;
    Ok(new
        .into_iter()
        .filter(|path| !model.is_shared(path))
        .collect())
}

/// The paths that differ between `base` and `tip`, that `base` holds no
/// entry at and that are not personal, in diff order.
fn new_paths(
    repo: &Repo,
    git: &Git,
    model: &Model,
    base: &ObjectId,
    tip: &ObjectId,
) -> Result<Vec<Vec<u8>>, Error> {
    let changed = repo.differing_tree_paths(git, base, tip)?;
    let lookups: Vec<&[u8]> = changed.iter().map(Vec::as_slice).collect();
    let at_base = repo.lookup_paths(git, base, &lookups)?;
    Ok(changed
        .iter()
        .zip(at_base)
        .filter(|(path, entry)| entry.is_none() && !model.is_personal(path))
        .map(|(path, _)| path.clone())
        .collect())
}
