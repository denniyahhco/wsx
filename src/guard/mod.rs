//! The pre-push guard (GUARD-01, GUARD-02): git runs `wsx pre-push <remote>
//! <url>` as a pre-push hook, and the guard refuses the push when a ref it
//! updates would carry a personal path to the remote.
//!
//! Read order: the repository model first (`model::resolve`, which refuses
//! replace refs before any object is read); a repository that is not
//! configured is let through with stdin unread (D-16), and a missing
//! integration ref is held until a checked update needs it (D-10, D-11). Then
//! stdin, the ref lines git hands the hook, parsed by `Repo::push_updates`;
//! then, per update in git's order, the exemption (a delete, or the workspace
//! branch pushed to its push remote at a saved push URL, D-09 and D-10). A
//! push with a checked update then refuses what leaves its range unbounded or
//! unreadable: the held error, grafts or a shallow history (D-06), no base
//! remote, and a remote old value this repository lacks, all old values tested
//! in one read (D-11). A configured repository with grafts or a shallow history
//! refuses a push with a checked ref. Then, per
//! checked update, the pushed tip's tree, then every commit the push would
//! add (GUARD-01 b): the commits
//! reachable from the tip and from neither the remote ref's old value nor the
//! model's integration tip, never a remote's workspace refs (D-08), each
//! diffed against its first parent through git with no rename detection
//! (D-06, D-07). The guard reads objects only, never the working tree or the
//! index, and it writes nothing. `decide` is pure: every judgement is made over
//! the model and the paths read.

pub mod pre_commit;
pub mod report;

use std::collections::BTreeSet;
use std::io::Read;

use crate::git::{self, Git, HistoryUse, MODE_TREE, ObjectId, PushUpdate, Repo};
use crate::model::{self, Model, RepoModel};

/// What one guard run found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// `WSX_SKIP=1` was set, so the guard read nothing and checked nothing
    /// (D-03): the one named bypass.
    Skipped,
    /// Local config does not configure the repository for wsx, so nothing
    /// was checked (D-16).
    NotConfigured,
    /// The repository is configured and every update was judged.
    Checked(Report),
}

/// The judgement of every update of one push.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The model's push remote, which the cannot-read line names.
    pub push_remote: Option<Vec<u8>>,
    /// The integration branch the model resolved, when it did.
    pub integration: Option<model::Integration>,
    /// Every update, in the order git listed it.
    pub refs: Vec<RefReport>,
    /// Whether the push remote's saved push URLs were needed and could not
    /// be read, so the workspace branch was checked like any other ref
    /// (D-09).
    pub push_urls_unread: bool,
}

impl Report {
    /// Whether the push is refused: some ref has a hit.
    pub fn refuses(&self) -> bool {
        self.refs.iter().any(|judged| !judged.hits.is_empty())
    }
}

/// The judgement of one update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefReport {
    /// The full name of the ref the push updates on the remote.
    pub remote_ref: Vec<u8>,
    /// What the push sets it to; `None` for a delete.
    pub new: Option<ObjectId>,
    /// What the remote holds there; `None` when it lacks the ref.
    pub old: Option<ObjectId>,
    /// The commit `new` peels to, for a checked ref; else `None`.
    pub tip: Option<ObjectId>,
    /// Whether the ref was checked, and if not, why.
    pub status: RefStatus,
    /// Every personal path the ref would carry, in the order found.
    pub hits: Vec<Hit>,
}

/// How the guard treated one update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefStatus {
    /// A delete: nothing is pushed, so nothing is read (D-10).
    Deleted,
    /// The workspace branch pushed to its push remote at a saved push URL,
    /// which carries personal paths by design (D-09).
    Workspace,
    /// Checked against the personal paths.
    Checked,
}

impl RefStatus {
    /// The status's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            RefStatus::Deleted => "deleted",
            RefStatus::Workspace => "workspace",
            RefStatus::Checked => "checked",
        }
    }
}

/// One personal path a ref would carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The path from the tree root, raw bytes.
    pub path: Vec<u8>,
    /// `None` for the pushed tip's tree (GUARD-01 a); the commit that
    /// touched the path for a hit in the pushed range (b).
    pub commit: Option<ObjectId>,
}

/// Runs the guard for a push to `remote` at `url`, reading git's ref lines
/// from `input`. `remote` is `None` for a push to a URL, which git names by
/// its URL; `url` is only compared with the push remote's saved push URLs,
/// never printed (D-09).
pub fn run(
    repo: &Repo,
    git: &Git,
    remote: Option<&[u8]>,
    url: &[u8],
    input: &mut dyn Read,
) -> Result<Outcome, model::Error> {
    let model = match model::resolve(repo, git) {
        Ok(RepoModel::Configured(model)) => Ok(model),
        Ok(RepoModel::NotConfigured { .. }) => return Ok(Outcome::NotConfigured),
        // D-10 with D-11: resolve needs the integration ref before stdin is
        // read, but only a checked ref needs it, as its range's bound. A
        // delete and the workspace branch pushed to its push remote read no
        // range, so that one error is held until the first checked update;
        // every other resolve error still refuses before stdin.
        Err(err) if err.is_missing_integration() => Err(err),
        Err(err) => return Err(err),
    };
    let mut stdin = Vec::new();
    input
        .read_to_end(&mut stdin)
        .map_err(|source| git::Error::Io {
            what: "read the pushed refs from stdin".to_owned(),
            source,
        })?;
    let updates = repo.push_updates(&stdin)?;
    let destination = match model.as_ref().ok() {
        Some(model) => Some(model::Destination {
            workspace_branch: model.workspace_branch.clone(),
            push_remote: model.push_remote.clone(),
        }),
        None => model::destination(repo, git)?,
    };
    let Some(destination) = destination else {
        // wsx.sourceBranch is gone since resolve read it, so `model` is the
        // held error, and it stands.
        return model.map(|_| Outcome::NotConfigured);
    };
    if let Err(held) = &model
        && let Some(integration_ref) = held.missing_rung(&destination.workspace_branch)
    {
        return Err(model::Error::WorkspaceIsIntegration {
            branch: destination.workspace_branch,
            integration_ref,
        });
    }
    let mut saved: Option<bool> = None;
    let mut push_urls_unread = false;
    let mut url_saved = || {
        *saved.get_or_insert_with(|| {
            let Some(push_remote) = destination.push_remote.as_deref() else {
                return false;
            };
            match repo.push_urls(git, push_remote) {
                Ok(urls) => url_is_saved(url, &urls),
                Err(_) => {
                    push_urls_unread = true;
                    false
                }
            }
        })
    };
    let statuses: Vec<Option<RefStatus>> = updates
        .iter()
        .map(|update| {
            exempt(
                &destination.workspace_branch,
                destination.push_remote.as_deref(),
                remote,
                update,
                &mut url_saved,
            )
        })
        .collect();
    let checked: Vec<&PushUpdate> = updates
        .iter()
        .zip(&statuses)
        .filter(|(_, status)| status.is_none())
        .map(|(update, _)| update)
        .collect();
    let (integration, refs) = if checked.is_empty() {
        let refs = updates
            .into_iter()
            .zip(statuses)
            .map(|(update, status)| unread(update, status.unwrap_or(RefStatus::Deleted)))
            .collect();
        (model.ok().map(|model| model.integration.clone()), refs)
    } else {
        // The first checked update raises the held missing integration ref.
        let model = model?;
        // D-06 as amended: a graft rewrites parent links and a shallow file
        // cuts history, so git would leave commits out of the range while the
        // pushed ref still carries them. --no-replace-objects does not turn
        // grafts off. Only a checked ref reads a range, so the checks wait for
        // one: a delete and the workspace branch pushed to its push remote
        // pass in such a repository. The range children also ignore a graft
        // or shallow file written after these checks (`Repo::range_commits`).
        if let Some(path) = repo.graft_file()? {
            return Err(git::Error::GraftsPresent {
                path,
                during: HistoryUse::Push,
            }
            .into());
        }
        if repo.is_shallow(git)? {
            return Err(git::Error::ShallowRepository {
                during: HistoryUse::Push,
            }
            .into());
        }
        refuse_unbounded(&model)?;
        refuse_unfetched(repo, git, remote, &checked)?;
        let refs = updates
            .into_iter()
            .zip(statuses)
            .map(|(update, status)| match (status, &update.new) {
                (None, Some(new)) => {
                    let new = new.clone();
                    check_ref(repo, git, &model, update, &new)
                }
                (status, _) => Ok(unread(update, status.unwrap_or(RefStatus::Deleted))),
            })
            .collect::<Result<Vec<RefReport>, model::Error>>()?;
        (Some(model.integration.clone()), refs)
    };
    Ok(Outcome::Checked(Report {
        workspace_branch: destination.workspace_branch,
        push_remote: destination.push_remote,
        integration,
        refs,
        push_urls_unread,
    }))
}

/// Refuses a push with a checked ref whose range the guard cannot bound
/// (finding 6, D-11): with no base remote the integration branch is a local
/// one, so `<base-remote>/<integration>` does not exist, and bounding the
/// range by the local branch would leave commits only on it unchecked, while
/// an unbounded range is the whole-history fallback D-11 rejected. The error
/// is `model::Error::NoBaseRemote`, raised before the first checked update's
/// peel.
fn refuse_unbounded(model: &Model) -> Result<(), model::Error> {
    if model.base_remote.is_none() {
        return Err(model::Error::NoBaseRemote {
            full_ref: model.integration.full_ref.clone(),
        });
    }
    Ok(())
}

/// Refuses a push over a remote commit this repository does not have (D-11):
/// the old values of the `checked` updates that have one go to one
/// `Repo::objects_present` child before any range read, and the first absent
/// one, in stdin order, is `git::Error::RemoteObjectMissing` naming that
/// update's remote ref and `remote` (`None` for a push to a URL, so the fix
/// never prints the URL). Without the old value git cannot list the range,
/// and judging the whole history instead was rejected (D-11).
fn refuse_unfetched(
    repo: &Repo,
    git: &Git,
    remote: Option<&[u8]>,
    checked: &[&PushUpdate],
) -> Result<(), model::Error> {
    let with_old: Vec<(&PushUpdate, ObjectId)> = checked
        .iter()
        .filter_map(|update| update.old.clone().map(|old| (*update, old)))
        .collect();
    let ids: Vec<ObjectId> = with_old.iter().map(|(_, old)| old.clone()).collect();
    let present = repo.objects_present(git, &ids)?;
    match with_old
        .into_iter()
        .zip(present)
        .find(|(_, present)| !present)
    {
        Some(((update, old), _)) => Err(git::Error::RemoteObjectMissing {
            remote_ref: update.remote_ref.clone(),
            id: old,
            remote: remote.map(<[u8]>::to_vec),
        }
        .into()),
        None => Ok(()),
    }
}

/// The report of an update the guard reads nothing for.
fn unread(update: PushUpdate, status: RefStatus) -> RefReport {
    RefReport {
        remote_ref: update.remote_ref,
        new: update.new,
        old: update.old,
        tip: None,
        status,
        hits: Vec::new(),
    }
}

/// The report of an update checked against the personal paths: `new`
/// peeled to its commit (an annotated tag included, D-10; an object that
/// peels to none is `git::Error::PushedNotACommit`), then the paths of
/// that commit's tree (GUARD-01 a), then the paths each commit of the pushed
/// range changes (GUARD-01 b), bounded by the remote's old value when it has
/// one and by the integration tip.
fn check_ref(
    repo: &Repo,
    git: &Git,
    model: &Model,
    update: PushUpdate,
    new: &ObjectId,
) -> Result<RefReport, model::Error> {
    let tip = repo
        .peel_commit(new)
        .map_err(|err| git::Error::PushedNotACommit {
            remote_ref: update.remote_ref.clone(),
            id: new.clone(),
            reason: format!("{err:#}"),
        })?;
    let entries = repo.list_tree(git, &tip)?;
    let tip_paths = judged_paths(
        entries
            .into_iter()
            .map(|entry| (entry.path, entry.mode == MODE_TREE))
            .collect(),
    );
    let ids = repo.range_commits(git, &tip, &bounds(&update, &model.integration.tip))?;
    let range: Vec<(ObjectId, Vec<Vec<u8>>)> = repo
        .commit_paths(git, &ids)?
        .into_iter()
        .map(|(commit, entries)| (commit, judged_paths(entries)))
        .collect();
    let hits = decide(model, &tip_paths, &range);
    Ok(RefReport {
        remote_ref: update.remote_ref,
        new: update.new,
        old: update.old,
        tip: Some(tip),
        status: RefStatus::Checked,
        hits,
    })
}

/// The commits the range of `update` excludes: the remote ref's old value,
/// when the remote has the ref, then the integration tip (D-08).
fn bounds(update: &PushUpdate, integration_tip: &ObjectId) -> Vec<ObjectId> {
    update
        .old
        .iter()
        .chain([integration_tip])
        .cloned()
        .collect()
}

/// The paths of a tree listing the guard judges, in input order: every
/// entry that is not a tree (the bool), and every tree under which no other
/// entry of the list lies. A personal directory with files is reported
/// through its files; an empty tree, which git's index cannot record but
/// `git mktree` can, is reported itself.
pub fn judged_paths(entries: Vec<(Vec<u8>, bool)>) -> Vec<Vec<u8>> {
    let parents: BTreeSet<Vec<u8>> = entries
        .iter()
        .flat_map(|(path, _)| {
            path.iter()
                .enumerate()
                .filter(|(_, byte)| **byte == b'/')
                .map(|(at, _)| path[..at].to_vec())
        })
        .collect();
    entries
        .into_iter()
        .filter(|(path, tree)| !tree || !parents.contains(path))
        .map(|(path, _)| path)
        .collect()
}

/// Whether `update` is let through unread: `Deleted` for a delete, whatever its
/// destination (D-10); `Workspace` when the remote ref is exactly
/// `refs/heads/<workspace_branch>`, git's remote is the push remote, byte for
/// byte, and `url_saved` says git's URL is one of its saved push URLs (D-09).
/// `url_saved` is asked only once the ref and the remote match. A push to a
/// URL (`remote` `None`) and a model with no push remote exempt nothing.
fn exempt(
    workspace_branch: &[u8],
    push_remote: Option<&[u8]>,
    remote: Option<&[u8]>,
    update: &PushUpdate,
    url_saved: &mut dyn FnMut() -> bool,
) -> Option<RefStatus> {
    if update.new.is_none() {
        return Some(RefStatus::Deleted);
    }
    let workspace_ref = [b"refs/heads/".as_slice(), workspace_branch].concat();
    let to_push_remote = matches!(
        (remote, push_remote),
        (Some(remote), Some(push_remote)) if remote == push_remote
    );
    (update.remote_ref == workspace_ref && to_push_remote && url_saved())
        .then_some(RefStatus::Workspace)
}

/// Whether `url` is one of `saved`, byte for byte, nothing normalised.
fn url_is_saved(url: &[u8], saved: &[Vec<u8>]) -> bool {
    saved.iter().any(|candidate| candidate == url)
}

/// The personal paths among `tip`'s, in order, with no commit; then each
/// range commit in order, its personal paths in order, with that commit.
/// Nothing is sorted or deduplicated (D-12).
pub fn decide(model: &Model, tip: &[Vec<u8>], range: &[(ObjectId, Vec<Vec<u8>>)]) -> Vec<Hit> {
    let tip_hits = tip
        .iter()
        .filter(|path| model.is_personal(path))
        .map(|path| Hit {
            path: path.clone(),
            commit: None,
        });
    let range_hits = range.iter().flat_map(|(commit, paths)| {
        paths
            .iter()
            .filter(|path| model.is_personal(path))
            .map(|path| Hit {
                path: path.clone(),
                commit: Some(commit.clone()),
            })
    });
    tip_hits.chain(range_hits).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::testing::{self, Scratch};
    use crate::model::Integration;
    use crate::model::manifest::{Entry, EntryKind, Manifest};

    /// A model whose manifest declares one `only` entry per path in `only`,
    /// with base and push remote `origin`.
    fn model_with(only: &[&[u8]]) -> Model {
        Model {
            workspace_branch: b"workspace/dev".to_vec(),
            workspace_tip: ObjectId::for_test("1111111111111111111111111111111111111111"),
            integration: Integration {
                branch: b"develop".to_vec(),
                full_ref: b"refs/remotes/origin/develop".to_vec(),
                tip: ObjectId::for_test("2222222222222222222222222222222222222222"),
            },
            base_remote: Some(b"origin".to_vec()),
            push_remote: Some(b"origin".to_vec()),
            worktree_dir: b".worktrees".to_vec(),
            manifest: Manifest {
                entries: only
                    .iter()
                    .enumerate()
                    .map(|(index, path)| Entry {
                        kind: EntryKind::Only,
                        path: path.to_vec(),
                        line: index + 1,
                        text: [b"only ".as_slice(), path].concat(),
                    })
                    .collect(),
            },
        }
    }

    /// An id of 40 `digit`s.
    fn id(digit: char) -> ObjectId {
        ObjectId::for_test(&digit.to_string().repeat(40))
    }

    /// An update of `remote_ref` to a commit.
    fn update(remote_ref: &[u8]) -> PushUpdate {
        PushUpdate {
            remote_ref: remote_ref.to_vec(),
            new: Some(id('a')),
            old: None,
        }
    }

    /// `exempt` for the workspace branch of `model_with`, with `push_remote`
    /// and git's `remote`, the URL answered as saved.
    fn exempt_saved(
        push_remote: Option<&[u8]>,
        remote: Option<&[u8]>,
        update: &PushUpdate,
    ) -> Option<RefStatus> {
        exempt(b"workspace/dev", push_remote, remote, update, &mut || true)
    }

    /// Paths as owned bytes.
    fn paths(list: &[&[u8]]) -> Vec<Vec<u8>> {
        list.iter().map(|path| path.to_vec()).collect()
    }

    /// A hit on `path`, from `commit` or the tip.
    fn hit(path: &[u8], commit: Option<ObjectId>) -> Hit {
        Hit {
            path: path.to_vec(),
            commit,
        }
    }

    #[test]
    fn decide_lists_tip_hits_then_range_hits_in_order() {
        let model = model_with(&[b"notes", b"scratch"]);
        let tip = paths(&[b"scratch/b", b"code.rs", b"notes/a"]);
        let range = vec![
            (id('b'), paths(&[b"notes/c", b"code.rs"])),
            (id('c'), paths(&[b"scratch/d", b".wsx.conf"])),
        ];
        assert_eq!(
            decide(&model, &tip, &range),
            [
                hit(b"scratch/b", None),
                hit(b"notes/a", None),
                hit(b"notes/c", Some(id('b'))),
                hit(b"scratch/d", Some(id('c'))),
                hit(b".wsx.conf", Some(id('c'))),
            ]
        );
    }

    #[test]
    fn decide_keeps_a_path_found_twice() {
        let model = model_with(&[b"notes"]);
        let tip = paths(&[b"notes/x"]);
        let range = vec![(id('b'), paths(&[b"notes/x"]))];
        assert_eq!(
            decide(&model, &tip, &range),
            [hit(b"notes/x", None), hit(b"notes/x", Some(id('b')))]
        );
    }

    #[test]
    fn decide_matches_paths_byte_for_byte() {
        let model = model_with(&[b"notes"]);
        let tip = paths(&[b"notes/x", b"Notes/x", b"notesX/y"]);
        assert_eq!(decide(&model, &tip, &[]), [hit(b"notes/x", None)]);
    }

    #[test]
    fn a_delete_is_exempt() {
        let delete = PushUpdate {
            remote_ref: b"refs/heads/feature/x".to_vec(),
            new: None,
            old: Some(id('a')),
        };
        let mut asked = 0;
        let status = exempt(
            b"workspace/dev",
            Some(b"origin"),
            Some(b"upstream"),
            &delete,
            &mut || {
                asked += 1;
                true
            },
        );
        assert_eq!((status, asked), (Some(RefStatus::Deleted), 0));
    }

    #[test]
    fn only_the_workspace_branch_remote_ref_is_exempt() {
        let origin: Option<&[u8]> = Some(b"origin");
        assert_eq!(
            exempt_saved(origin, origin, &update(b"refs/heads/workspace/dev")),
            Some(RefStatus::Workspace)
        );
        for other in [
            b"refs/heads/workspace/devX".as_slice(),
            b"refs/heads/workspace/dev/x",
            b"refs/tags/workspace/dev",
        ] {
            assert_eq!(
                exempt_saved(origin, origin, &update(other)),
                None,
                "{}",
                other.escape_ascii()
            );
        }
    }

    #[test]
    fn workspace_branch_on_another_remote_is_checked() {
        let workspace = update(b"refs/heads/workspace/dev");
        let push: Option<&[u8]> = Some(b"origin");
        assert_eq!(exempt_saved(push, Some(b"upstream"), &workspace), None);
        assert_eq!(
            exempt_saved(push, Some(b"origin"), &workspace),
            Some(RefStatus::Workspace)
        );
    }

    #[test]
    fn workspace_branch_pushed_to_a_url_is_checked() {
        let workspace = update(b"refs/heads/workspace/dev");
        assert_eq!(exempt_saved(Some(b"origin"), None, &workspace), None);
        assert_eq!(
            exempt_saved(Some(b"origin"), Some(b"origin"), &workspace),
            Some(RefStatus::Workspace)
        );
    }

    #[test]
    fn no_push_remote_exempts_nothing() {
        let workspace = update(b"refs/heads/workspace/dev");
        assert_eq!(exempt_saved(None, Some(b"origin"), &workspace), None);
    }

    #[test]
    fn workspace_branch_to_an_unsaved_url_is_checked() {
        let workspace = update(b"refs/heads/workspace/dev");
        let origin: Option<&[u8]> = Some(b"origin");
        assert_eq!(
            exempt(b"workspace/dev", origin, origin, &workspace, &mut || false),
            None
        );
        assert_eq!(
            exempt(b"workspace/dev", origin, origin, &workspace, &mut || true),
            Some(RefStatus::Workspace)
        );
    }

    #[test]
    fn push_urls_are_read_only_for_the_workspace_branch() {
        let origin: Option<&[u8]> = Some(b"origin");
        let workspace = update(b"refs/heads/workspace/dev");
        let delete = PushUpdate {
            new: None,
            ..update(b"refs/heads/workspace/dev")
        };
        let asked = std::cell::Cell::new(0);
        let mut count = || {
            asked.set(asked.get() + 1);
            true
        };
        let feature = update(b"refs/heads/feature/x");
        exempt(b"workspace/dev", origin, origin, &feature, &mut count);
        exempt(b"workspace/dev", origin, origin, &delete, &mut count);
        exempt(
            b"workspace/dev",
            origin,
            Some(b"upstream"),
            &workspace,
            &mut count,
        );
        exempt(b"workspace/dev", origin, None, &workspace, &mut count);
        assert_eq!(
            asked.get(),
            0,
            "asked before the ref and the remote matched"
        );
        exempt(b"workspace/dev", origin, origin, &workspace, &mut count);
        assert_eq!(asked.get(), 1, "the workspace ref on the push remote");
    }

    #[test]
    fn url_is_saved_matches_a_saved_url_exactly() {
        let saved = paths(&[b"/srv/a.git", b"/srv/b.git"]);
        assert!(url_is_saved(b"/srv/a.git", &saved));
        assert!(url_is_saved(b"/srv/b.git", &saved));
        assert!(!url_is_saved(b"/srv/a.git/", &saved));
        assert!(!url_is_saved(b"/srv/c.git", &saved));
    }

    /// A checked ref of `remote_ref` with `hits`.
    fn checked(remote_ref: &[u8], hits: Vec<Hit>) -> RefReport {
        RefReport {
            remote_ref: remote_ref.to_vec(),
            new: Some(id('a')),
            old: None,
            tip: Some(id('a')),
            status: RefStatus::Checked,
            hits,
        }
    }

    /// A report of `refs` for `model_with`'s model.
    fn report_of(refs: Vec<RefReport>) -> Report {
        let model = model_with(&[]);
        Report {
            workspace_branch: model.workspace_branch,
            push_remote: model.push_remote,
            integration: Some(model.integration),
            refs,
            push_urls_unread: false,
        }
    }

    #[test]
    fn report_refuses_only_with_a_hit() {
        let clean = report_of(vec![checked(b"refs/heads/a", Vec::new())]);
        assert!(!clean.refuses());
        let refused = report_of(vec![
            checked(b"refs/heads/a", Vec::new()),
            checked(b"refs/heads/b", vec![hit(b"notes/x", None)]),
        ]);
        assert!(refused.refuses());
    }

    #[test]
    fn judged_paths_drops_a_tree_with_an_entry_under_it() {
        let entries = vec![(b"notes".to_vec(), true), (b"notes/x".to_vec(), false)];
        assert_eq!(judged_paths(entries), paths(&[b"notes/x"]));
    }

    #[test]
    fn judged_paths_keeps_an_empty_tree() {
        let entries = vec![(b"code".to_vec(), false), (b"notes".to_vec(), true)];
        assert_eq!(judged_paths(entries), paths(&[b"code", b"notes"]));
    }

    #[test]
    fn judged_paths_keeps_a_tree_beside_a_longer_name() {
        let entries = vec![
            (b"notes".to_vec(), true),
            (b"notesX".to_vec(), true),
            (b"notesX/y".to_vec(), false),
        ];
        assert_eq!(judged_paths(entries), paths(&[b"notes", b"notesX/y"]));
    }

    /// The repository at `work`, with the environment of its scratch.
    fn opened(work: &std::path::Path) -> (Repo, Git) {
        let repo = Repo::discover(work).expect("discover the fixture");
        let env = testing::scratch_env_of(work).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(env, &repo);
        (repo, git)
    }

    #[test]
    fn workspace_branch_equal_to_the_integration_branch_refuses_the_push() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("guard-workspace-is-integration").expect("create scratch");
        let work = testing::develop_as_workspace(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let (repo, git) = opened(&work);
        match run(&repo, &git, Some(b"origin"), b"", &mut std::io::empty()) {
            Err(err) => assert_eq!(
                crate::exit::classify(&err).kind,
                "workspace_is_integration",
                "{err}"
            ),
            Ok(outcome) => panic!("guard: expected Err(workspace_is_integration), got {outcome:?}"),
        }
    }

    /// With `wsx.baseRef` naming the workspace branch and its tracking ref
    /// gone, the push of that branch to the push remote is still refused.
    #[test]
    fn workspace_branch_equal_to_a_missing_base_ref_refuses_the_push() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("guard-workspace-is-missing-base-ref").expect("create scratch");
        let work = testing::develop_as_workspace(&scratch).unwrap_or_else(|err| panic!("{err}"));
        for args in [
            &["config", "--local", "wsx.baseRef", "develop"][..],
            &["config", "--local", "wsx.pushRemote", "origin"],
            &["update-ref", "-d", "refs/remotes/origin/develop"],
        ] {
            testing::git_ok(&scratch, &work, args).unwrap_or_else(|err| panic!("{err}"));
        }
        let tip = testing::object_id(&scratch, &work, "refs/heads/develop")
            .unwrap_or_else(|err| panic!("{err}"));
        let line = format!(
            "refs/heads/develop {tip} refs/heads/develop {}\n",
            "0".repeat(40)
        );
        let url = testing::git_ok(&scratch, &work, ["config", "remote.origin.url"])
            .unwrap_or_else(|err| panic!("{err}"));
        let url = url.strip_suffix(b"\n").unwrap_or(&url);
        let (repo, git) = opened(&work);
        match run(&repo, &git, Some(b"origin"), url, &mut line.as_bytes()) {
            Err(err) => {
                let classified = crate::exit::classify(&err);
                assert_eq!(classified.kind, "workspace_is_integration", "{err}");
                assert_eq!(classified.class.code(), 4, "{err}");
            }
            Ok(outcome) => panic!("guard: expected Err(workspace_is_integration), got {outcome:?}"),
        }
    }

    /// An inferred workspace branch equal to the integration branch leaves
    /// the repository not configured, which the guard passes.
    #[test]
    fn inferred_workspace_branch_equal_to_the_integration_branch_is_not_configured() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch =
            Scratch::new("guard-inferred-workspace-is-integration").expect("create scratch");
        let work = testing::develop_as_workspace(&scratch).unwrap_or_else(|err| panic!("{err}"));
        for args in [
            &["config", "--local", "--unset", "wsx.sourceBranch"][..],
            &["branch", "workspace/dev", "develop"],
            &[
                "update-ref",
                "refs/remotes/origin/workspace/dev",
                "refs/heads/workspace/dev",
            ],
            &["config", "--local", "wsx.baseRef", "workspace/dev"],
        ] {
            testing::git_ok(&scratch, &work, args).unwrap_or_else(|err| panic!("{err}"));
        }
        let (repo, git) = opened(&work);
        match run(&repo, &git, Some(b"origin"), b"", &mut std::io::empty()) {
            Ok(Outcome::NotConfigured) => {}
            other => panic!("guard: expected Ok(NotConfigured), got {other:?}"),
        }
    }
}
